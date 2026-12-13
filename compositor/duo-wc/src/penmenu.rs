//! The pen's menu (the owner, 2026-12-13: "a hover menu with the pen when the user clicks the
//! button on the side ... a radial menu with pen type, colour, eraser, lasso, screenshot and
//! annotate, undo stroke and stroke width"): a ring that opens round the pen's point, over
//! whatever app is there.
//!
//! - **Opening.** The side button, with the pen over a panel ([`crate::tablet`]). Held, the pen
//!   can go straight to an entry and let go there (the way one's hand learns: every entry is
//!   always in the same place); clicked, the ring stays, and the tip, a finger or the button
//!   picks. In the middle: the pen as it is now; a tap there closes, or goes back.
//! - **What is there** is the same everywhere; what the app under it cannot follow is faint and
//!   does nothing ([`Can`]): the Journal and a screenshot drawn on follow all of it, another
//!   drawing app the eraser (it is shown the pen's eraser end) and undo (Ctrl+Z). Elsewhere the
//!   pen is the one for screenshots, set here and used with the screenshot.
//! - **The pen itself** is [`crate::pentool`]; a change is told to every subscriber
//!   (`{"event":"pen_tool", ...}`), undo to the Journal (`{"event":"pen_undo", ...}`).
//!
//! The first half of the file is where things are (pure, tested), the second the live part.

use std::time::{Duration, Instant};

use smithay::backend::renderer::gles::GlesRenderer;
use smithay::output::Output;
use smithay::reexports::calloop::timer::{TimeoutAction, Timer};
use smithay::utils::{Logical, Point};
use tracing::{debug, info, warn};

use crate::lineicons::Glyph;
use crate::look::{mix, Palette, Rgb};
use crate::material::Skin;
use crate::overview::Rect;
use crate::paint::{Item, Painter};
use crate::pentool::{Change, For, Kind, Pen, Pens, Tool, INKS, WIDTHS};
use crate::render::Element;
use crate::spring::{Params, Spring};
use crate::state::DuoWc;

/// The entries lie this far from the middle (logical px).
pub const RING: f64 = 92.0;
/// An entry's size.
pub const PETAL: f64 = 58.0;
/// An ink's.
const DROP: f64 = 42.0;
/// The middle's radius.
pub const CENTRE: f64 = 34.0;
/// The sheet's radius.
pub const SHEET: f64 = 132.0;
/// The sheet stays this far inside the panel.
const MARGIN: f64 = 8.0;
/// An entry's icon.
pub const GLYPH: f64 = 22.0;
/// The button let go this far from where it was pressed picks what is there.
const FLICK: f64 = 26.0;
/// A tap in the middle this soon after the ring came does not close it (the tip that comes with
/// the button: the habit of a right click).
const SETTLING: Duration = Duration::from_millis(350);
/// Left alone this long with the pen away, it goes.
const ALONE: Duration = Duration::from_secs(8);
const SETTLE: Params = Params::SNAPPY.shares();

/// Folio's Journal, as its surfaces are called: the home screen's page, and the notebook.
pub const JOURNAL: [&str; 2] = ["duo-folio-home", "org.duo2os.Journal"];
/// Apps that have the side button for themselves: the pen's test shows it, the games play with it.
pub const OWN_BUTTON: [&str; 2] = ["org.duo2os.PenTest", "org.duo2os.Nibfair"];

/// Which ring is there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ring {
    Main,
    Kinds,
    Inks,
    Widths,
}

/// An entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Petal {
    /// Opens another ring.
    Open(Ring),
    Undo,
    Capture,
    Lasso,
    Eraser,
    Kind(Kind),
    Ink(usize),
    Width(usize),
}

/// What the app under the menu can follow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Can {
    /// The pen's kind, ink and width.
    pub pen: bool,
    pub lasso: bool,
    pub erase: bool,
    pub undo: bool,
    pub capture: bool,
    /// Which pen that is.
    pub which: For,
    /// The pen writes here: an entry picked, the ring goes (elsewhere it stays, to be followed by
    /// the screenshot).
    pub writes: bool,
}

impl Can {
    /// A screenshot being drawn on.
    pub const SHOT: Can = Can {
        pen: true,
        lasso: true,
        erase: true,
        undo: true,
        capture: false,
        which: For::Shot,
        writes: true,
    };

    /// Over `app` (its id; a layer's namespace), a drawing app or not.
    pub fn over(app: Option<&str>, drawing: bool) -> Can {
        if app.is_some_and(|a| JOURNAL.contains(&a)) {
            return Can {
                pen: true,
                lasso: true,
                erase: true,
                undo: true,
                capture: true,
                which: For::Page,
                writes: true,
            };
        }
        Can {
            // another drawing app has pens of its own; elsewhere this is the screenshot's pen
            pen: !drawing,
            lasso: false,
            erase: drawing,
            undo: drawing,
            capture: true,
            which: if drawing { For::Page } else { For::Shot },
            writes: drawing,
        }
    }

    /// Whether `petal` does something here.
    pub fn has(&self, petal: Petal) -> bool {
        match petal {
            Petal::Open(_) | Petal::Kind(_) | Petal::Ink(_) | Petal::Width(_) => self.pen,
            Petal::Undo => self.undo,
            Petal::Capture => self.capture,
            Petal::Lasso => self.lasso,
            Petal::Eraser => self.erase,
        }
    }
}

/// The entries of `ring`, from the top, clockwise. The main ring is the same whatever the app.
pub fn petals(ring: Ring, which: For) -> Vec<Petal> {
    match ring {
        Ring::Main => vec![
            Petal::Open(Ring::Kinds),
            Petal::Open(Ring::Inks),
            Petal::Open(Ring::Widths),
            Petal::Undo,
            Petal::Capture,
            Petal::Lasso,
            Petal::Eraser,
        ],
        Ring::Kinds => Kind::ALL.into_iter().map(Petal::Kind).collect(),
        // white is for pictures: on a page it would not be seen
        Ring::Inks => (0..INKS.len())
            .filter(|&i| which == For::Shot || INKS[i].name != "white")
            .map(Petal::Ink)
            .collect(),
        Ring::Widths => (0..WIDTHS.len()).map(Petal::Width).collect(),
    }
}

/// Where the middle goes for a pen at `at` on a panel of `size`: there, or as near as the ring
/// fits whole.
pub fn centred(at: (f64, f64), size: (f64, f64)) -> (f64, f64) {
    let fit = |v: f64, whole: f64| {
        let room = SHEET + MARGIN;
        if whole <= 2.0 * room {
            whole / 2.0
        } else {
            v.clamp(room, whole - room)
        }
    };
    (fit(at.0, size.0), fit(at.1, size.1))
}

/// Where entry `i` of `n` is, round `centre`.
pub fn place(i: usize, n: usize, centre: (f64, f64)) -> (f64, f64) {
    let turn = std::f64::consts::TAU * i as f64 / n.max(1) as f64;
    (centre.0 + RING * turn.sin(), centre.1 - RING * turn.cos())
}

/// What a point is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spot {
    Middle,
    /// An entry (its whole slice of the ring: nothing to aim at).
    Petal(usize),
    Beside,
}

/// What is at `at` in a ring of `n` round `centre`. `flick`: the pen went there with the button
/// held, and the slice has no end.
pub fn spot(at: (f64, f64), n: usize, centre: (f64, f64), flick: bool) -> Spot {
    let (dx, dy) = (at.0 - centre.0, at.1 - centre.1);
    let d = dx.hypot(dy);
    if d <= CENTRE {
        return Spot::Middle;
    }
    if n == 0 || (!flick && d > SHEET + MARGIN) {
        return Spot::Beside;
    }
    let turn = dx.atan2(-dy).rem_euclid(std::f64::consts::TAU) / std::f64::consts::TAU;
    Spot::Petal((turn * n as f64).round() as usize % n)
}

/// What the menu shows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Input {
    pub ring: Ring,
    pub can: Can,
    pub pen: Pen,
    pub over: Option<Spot>,
}

/// Whether `petal` is what the pen is set to.
pub fn chosen(petal: Petal, pen: Pen) -> bool {
    match petal {
        Petal::Lasso => pen.tool == Tool::Lasso,
        Petal::Eraser => pen.tool == Tool::Eraser,
        Petal::Kind(k) => pen.kind == k,
        Petal::Ink(i) => pen.ink == i,
        Petal::Width(w) => pen.width == w,
        Petal::Open(_) | Petal::Undo | Petal::Capture => false,
    }
}

fn glyph_of(kind: Kind) -> Glyph {
    match kind {
        Kind::Pen => Glyph::Pen,
        Kind::Pencil => Glyph::Pencil,
        Kind::Marker => Glyph::Marker,
    }
}

/// An entry's name.
pub fn label(petal: Petal) -> &'static str {
    match petal {
        Petal::Open(Ring::Kinds) => "Pen type",
        Petal::Open(Ring::Inks) => "Colour",
        Petal::Open(Ring::Widths) => "Width",
        Petal::Open(Ring::Main) => "Back",
        Petal::Undo => "Undo",
        Petal::Capture => "Screenshot",
        Petal::Lasso => "Lasso",
        Petal::Eraser => "Eraser",
        Petal::Kind(k) => k.label(),
        Petal::Ink(i) => INKS[i].label,
        Petal::Width(w) => WIDTHS[w].0,
    }
}

/// An ink as it is seen where it is written: on dark paper the darkest is the paper's own text
/// colour (Folio's `tokens.ink_shown`); on a picture every ink is itself.
pub fn ink_shown(ink: Rgb, which: For, p: &Palette) -> Rgb {
    let dark = ink[0] + ink[1] + ink[2] < 0.75;
    if which == For::Page && !p.is_light() && dark {
        p.text
    } else {
        ink
    }
}

/// A box of `size` round `at`.
fn round_box(at: (f64, f64), w: f64, h: f64) -> Rect {
    Rect::new(at.0 - w / 2.0, at.1 - h / 2.0, w, h)
}

/// The menu round `centre`, back to front. `glyph` gives the key of an icon in a colour.
pub fn view(
    input: &Input,
    centre: (f64, f64),
    p: &Palette,
    glyph: &dyn Fn(Glyph, Rgb) -> String,
) -> Vec<Item> {
    let mut v = Vec::new();
    let sheet = round_box(centre, 2.0 * SHEET, 2.0 * SHEET);
    v.push(Item::Shadow { rect: sheet, radius: SHEET, soft: 26.0, alpha: 0.28 });
    let boxed = |rect: Rect, skin: Skin, fill: Rgb, alpha: f32| Item::Box {
        radius: rect.h / 2.0,
        rect,
        fill,
        alpha,
        edge: None,
        skin,
    };
    v.push(boxed(sheet, Skin::Sheet, p.surface, 1.0));
    let all = petals(input.ring, input.can.which);
    let ink = ink_shown(input.pen.colour().rgb(), input.can.which, p);
    for (i, &petal) in all.iter().enumerate() {
        let at = place(i, all.len(), centre);
        let (has, on) = (input.can.has(petal), chosen(petal, input.pen));
        let over = has && input.over == Some(Spot::Petal(i));
        if let Petal::Ink(n) = petal {
            let colour = ink_shown(INKS[n].rgb(), input.can.which, p);
            if on || over {
                let ring = round_box(at, DROP + 14.0, DROP + 14.0);
                v.push(boxed(
                    ring,
                    Skin::Plain,
                    if on { p.accent } else { mix(p.surface, p.text, 0.3) },
                    1.0,
                ));
                v.push(boxed(round_box(at, DROP + 8.0, DROP + 8.0), Skin::Plain, p.surface, 1.0));
            }
            let rect = round_box(at, DROP, DROP);
            v.push(Item::Box {
                radius: DROP / 2.0,
                rect,
                fill: colour,
                alpha: 1.0,
                // an ink of the sheet's own colour is seen by its edge
                edge: (crate::look::contrast(colour, p.surface) < 1.6)
                    .then(|| (1.2, mix(p.surface, p.text, 0.45))),
                skin: Skin::Plain,
            });
            continue;
        }
        let (skin, fill) = match (on, over) {
            (true, _) => (Skin::On, p.accent),
            (_, true) => (Skin::Button, mix(p.raised, p.accent, 0.22)),
            _ => (Skin::Button, p.raised),
        };
        if has {
            v.push(boxed(round_box(at, PETAL, PETAL), skin, fill, 1.0));
        }
        let colour = match (has, on) {
            (false, _) => mix(p.surface, p.text, 0.3),
            (_, true) => crate::look::on(p.accent),
            _ => p.text,
        };
        let icon_at = (at.0, at.1 - 7.0);
        let mut icon = |g: Glyph| {
            v.push(Item::Image { rect: round_box(icon_at, GLYPH, GLYPH), key: glyph(g, colour) });
        };
        match petal {
            Petal::Open(Ring::Kinds) => icon(glyph_of(input.pen.kind)),
            Petal::Kind(k) => icon(glyph_of(k)),
            Petal::Open(Ring::Widths) => icon(Glyph::Widths),
            Petal::Undo => icon(Glyph::Undo),
            Petal::Capture => icon(Glyph::Capture),
            Petal::Lasso => icon(Glyph::Lasso),
            Petal::Eraser => icon(Glyph::Eraser),
            Petal::Open(_) => {
                let fill = if has { ink } else { colour };
                let edge = has && crate::look::contrast(ink, p.raised) < 1.6;
                v.push(Item::Box {
                    rect: round_box(icon_at, 19.0, 19.0),
                    radius: 9.5,
                    fill,
                    alpha: 1.0,
                    edge: edge.then(|| (1.2, mix(p.raised, p.text, 0.45))),
                    skin: Skin::Plain,
                });
            }
            Petal::Width(w) => {
                // the line as wide as it writes, on a panel 538 px wide
                let line = (Pen { width: w, ..input.pen }.line() * 538.0).clamp(1.2, 20.0);
                v.push(boxed(round_box(icon_at, 30.0, line), Skin::Plain, colour, 1.0));
            }
            Petal::Ink(_) => {}
        }
        let text = label(petal).to_owned();
        let below = round_box((at.0, at.1 + 14.5), PETAL, 12.0);
        v.push(Item::Text { rect: below, text, size: 9.5, colour });
    }
    // the middle: the pen as it is, the way back, or the name of the ink pointed at
    let middle = round_box(centre, 2.0 * CENTRE - 10.0, 2.0 * CENTRE - 10.0);
    let pointed = match input.over {
        Some(Spot::Petal(i)) => all.get(i).copied(),
        _ => None,
    };
    if input.ring == Ring::Main {
        v.push(Item::Box {
            rect: middle,
            radius: middle.h / 2.0,
            fill: ink,
            alpha: 1.0,
            edge: (crate::look::contrast(ink, p.surface) < 1.6).then(|| (1.2, mix(p.surface, p.text, 0.45))),
            skin: Skin::Plain,
        });
        let g = match input.pen.tool {
            Tool::Draw => glyph_of(input.pen.kind),
            Tool::Eraser => Glyph::Eraser,
            Tool::Lasso => Glyph::Lasso,
        };
        let key = glyph(g, crate::look::on(ink));
        v.push(Item::Image { rect: round_box(centre, GLYPH, GLYPH), key });
    } else {
        let over = input.over == Some(Spot::Middle);
        let fill = if over { mix(p.raised, p.accent, 0.22) } else { p.raised };
        v.push(boxed(middle, Skin::Button, fill, 1.0));
        match pointed {
            Some(Petal::Ink(n)) => v.push(Item::Text {
                rect: middle,
                text: INKS[n].label.to_owned(),
                size: 11.5,
                colour: p.text,
            }),
            _ => {
                v.push(Item::Image { rect: round_box(centre, GLYPH, GLYPH), key: glyph(Glyph::Back, p.text) })
            }
        }
    }
    v
}

// -- the live part ------------------------------------------------------------------------------

/// The ring while it is there.
#[derive(Debug, Clone)]
struct Open {
    output: String,
    /// Its middle, on the panel.
    centre: (f64, f64),
    ring: Ring,
    can: Can,
    /// The app under it.
    app: Option<String>,
    /// Where the pen was when it opened (global: what Ctrl+Z is for).
    at: Point<f64, Logical>,
    since: Instant,
    /// The pen's button brought it (a screenshot from here is the pen's to draw on).
    by_pen: bool,
    /// The side button is still down from opening it, pressed here (on the panel).
    held: Option<(f64, f64)>,
    /// That press was in the middle of a ring already there: let go there, it is a tap on it.
    again: bool,
    /// Where the pen or the finger is now.
    over: Option<(f64, f64)>,
    /// The finger (or the tip) on it.
    slot: Option<u32>,
}

/// The menu's state.
pub struct PenMenu {
    painter: Painter,
    /// 0 away .. 1 there.
    come: Spring,
    open: Option<Open>,
    /// What is drawn: its panel, its middle, its parts (it fades out after `open` is gone).
    shown: Option<(String, (f64, f64), Vec<Item>)>,
    /// Counts the times the pen left it ([`ALONE`]).
    left: u64,
}

impl Default for PenMenu {
    fn default() -> Self {
        PenMenu {
            painter: Painter::default(),
            come: Spring::at(0.0, Instant::now(), SETTLE),
            open: None,
            shown: None,
            left: 0,
        }
    }
}

impl PenMenu {
    /// The panel it is on.
    pub fn on(&self) -> Option<&str> {
        self.open.as_ref().map(|o| o.output.as_str())
    }

    /// For `get_state`.
    pub fn summary(&self) -> serde_json::Value {
        match &self.open {
            None => serde_json::Value::Null,
            Some(o) => serde_json::json!({
                "output": o.output,
                "x": o.centre.0,
                "y": o.centre.1,
                "ring": format!("{:?}", o.ring).to_lowercase(),
                "app": o.app,
            }),
        }
    }

    /// The menu on `output`, put in front of `elements`.
    pub fn put_in_front(
        &mut self,
        renderer: &mut GlesRenderer,
        output: &Output,
        elements: &mut Vec<Element>,
    ) {
        let name = output.name();
        let Some((_, centre, items)) = self.shown.as_ref().filter(|(panel, ..)| *panel == name) else {
            return;
        };
        let come = self.come.value(Instant::now()).clamp(0.0, 1.0);
        let mut items = items.clone();
        let grown = 0.72 + 0.28 * come;
        items.iter_mut().for_each(|i| i.scale(*centre, grown));
        let scale = output.current_scale().fractional_scale();
        let key = format!("penmenu/{name}");
        let front = self.painter.elements_alpha(renderer, &key, &items, scale, None, come as f32);
        elements.splice(0..0, front);
    }
}

impl DuoWc {
    /// Whether the menu may be on `output`: a panel that shows its apps, unlocked.
    fn pen_menu_allowed(&self, output: &str) -> bool {
        self.panel_shows(output)
            && self.ambient.is_none()
            && !self.lock.locked
            && !self.laptop_takes(output)
            && !self.trackpad_takes(output)
            && !self.taskview.open
    }

    /// Whether the menu is on `output` (every touch there is its).
    pub fn pen_menu_on(&self, output: &str) -> bool {
        self.penmenu.on() == Some(output)
    }

    fn pen_menu_local(&self, output: &str, at: Point<f64, Logical>) -> Option<(f64, f64)> {
        let g = self.output_by_name(output).and_then(|o| self.space.output_geometry(&o))?;
        Some((at.x - g.loc.x as f64, at.y - g.loc.y as f64))
    }

    fn pen_menu_redraw(&mut self, output: &str) {
        if let Some(o) = self.output_by_name(output) {
            self.queue_redraw_output(&o);
        }
    }

    /// Open the menu round `at` (global) on `output`; `held`: by the side button, still down.
    /// -> whether it opened.
    pub fn pen_menu_open(&mut self, output: &str, at: Point<f64, Logical>, held: bool) -> bool {
        if !self.pen_menu_allowed(output) {
            debug!(output, "no pen menu now");
            return false;
        }
        let Some(local) = self.pen_menu_local(output, at) else {
            return false;
        };
        let Some(size) = self.output_by_name(output).and_then(|o| self.space.output_geometry(&o)) else {
            return false;
        };
        // one still there is not what the app under it is judged by
        if self.penmenu.on() == Some(output) {
            self.penmenu.open = None;
        } else {
            self.pen_menu_gone("another panel");
        }
        let (app, can) = if self.annotate_on(output) {
            (None, Can::SHOT)
        } else {
            let (app, drawing) = crate::tablet::app_at(self, output, at);
            let can = Can::over(app.as_deref(), drawing);
            (app, can)
        };
        info!(output, app = app.as_deref().unwrap_or("-"), ?can, "pen menu");
        let now = Instant::now();
        self.penmenu.come.set(0.0, now);
        self.penmenu.come.retarget(1.0, now);
        self.penmenu.left += 1;
        self.penmenu.open = Some(Open {
            output: output.to_owned(),
            centre: centred(local, (size.size.w as f64, size.size.h as f64)),
            ring: Ring::Main,
            can,
            app,
            at,
            since: now,
            by_pen: held,
            held: held.then_some(local),
            again: false,
            over: held.then_some(local),
            slot: None,
        });
        self.pen_menu_redraw(output);
        true
    }

    /// Put the menu away.
    pub fn pen_menu_close(&mut self, why: &str) {
        if let Some(open) = self.penmenu.open.take() {
            debug!(why, "pen menu closed");
            if let Some(slot) = open.slot {
                self.touch_slots.remove(&slot);
            }
            self.penmenu.come.retarget(0.0, Instant::now());
            self.pen_menu_redraw(&open.output);
        }
    }

    /// Gone at once, not fading (what is behind it is about to be pictured, or the panel is dark).
    pub fn pen_menu_gone(&mut self, why: &str) {
        self.pen_menu_close(why);
        self.penmenu.come.set(0.0, Instant::now());
        if let Some((panel, ..)) = self.penmenu.shown.take() {
            self.pen_menu_redraw(&panel);
        }
    }

    /// The side button went down with the pen at `at` over `output`.
    pub fn pen_menu_press(&mut self, output: &str, at: Point<f64, Logical>) {
        let Some((x, y)) = self.pen_menu_local(output, at) else {
            return;
        };
        let spot = self.penmenu.open.as_ref().filter(|o| o.output == output).map(|o| {
            let n = petals(o.ring, o.can.which).len();
            spot((x, y), n, o.centre, false)
        });
        match spot {
            // there already: the button picks, as the tip does; beside it the ring comes along
            Some(Spot::Beside) | None => {
                self.pen_menu_open(output, at, true);
            }
            // in its middle: the start of a move to an entry, as on the way in, or a tap
            Some(Spot::Middle) => {
                if let Some(open) = self.penmenu.open.as_mut() {
                    (open.held, open.over, open.again) = (Some((x, y)), Some((x, y)), true);
                }
            }
            Some(spot) => self.pen_menu_act(spot),
        }
    }

    /// The side button was let go: gone to an entry with it held, that entry is picked.
    pub fn pen_menu_release(&mut self) {
        let Some(open) = self.penmenu.open.as_mut() else {
            return;
        };
        let (Some(from), Some(over), again) = (open.held.take(), open.over, open.again) else {
            return;
        };
        open.again = false;
        if (over.0 - from.0).hypot(over.1 - from.1) < FLICK {
            if again {
                self.pen_menu_act(Spot::Middle);
            }
            return;
        }
        let ring = open.ring;
        let n = petals(ring, open.can.which).len();
        if let spot @ Spot::Petal(i) = spot(over, n, open.centre, true) {
            let undo = petals(ring, open.can.which).get(i) == Some(&Petal::Undo);
            self.pen_menu_act(spot);
            // undone in one move: done, and the ring with it (tapped, it stays for the next one)
            if undo {
                self.pen_menu_close("undone in one move");
            }
        }
    }

    /// The pen points at `at` over `output` (None: it went away).
    pub fn pen_menu_hover(&mut self, output: &str, at: Option<Point<f64, Logical>>) {
        let local = at.and_then(|at| self.pen_menu_local(output, at));
        let Some(open) = self.penmenu.open.as_mut().filter(|o| o.output == output) else {
            return;
        };
        open.over = local;
        if local.is_some() {
            return;
        }
        open.held = None;
        self.penmenu.left += 1;
        let left = self.penmenu.left;
        let _ =
            self.loop_handle.insert_source(Timer::from_duration(ALONE), move |_, _, state: &mut DuoWc| {
                let alone = state.penmenu.open.as_ref().is_some_and(|o| o.over.is_none() && o.slot.is_none());
                if alone && state.penmenu.left == left {
                    state.pen_menu_close("left alone");
                }
                TimeoutAction::Drop
            });
    }

    /// Act on what was picked.
    fn pen_menu_act(&mut self, spot: Spot) {
        let Some(open) = self.penmenu.open.as_mut() else {
            return;
        };
        let (output, which) = (open.output.clone(), open.can.which);
        let petal = match spot {
            Spot::Beside => {
                self.pen_menu_close("a tap beside it");
                return;
            }
            Spot::Middle if open.ring != Ring::Main => {
                open.ring = Ring::Main;
                self.pen_menu_redraw(&output);
                return;
            }
            Spot::Middle => {
                if open.since.elapsed() > SETTLING {
                    self.pen_menu_close("a tap in its middle");
                }
                return;
            }
            Spot::Petal(i) => match petals(open.ring, which).get(i).copied() {
                Some(petal) if open.can.has(petal) => petal,
                _ => return,
            },
        };
        let writes = open.can.writes;
        debug!(?petal, "pen menu: picked");
        let pen = self.pens.of(which);
        let toggled = |t: Tool| Some(if pen.tool == t { Tool::Draw } else { t }.name().to_owned());
        let drawn = Some(Tool::Draw.name().to_owned());
        let change = match petal {
            Petal::Open(ring) => {
                open.ring = ring;
                self.pen_menu_redraw(&output);
                return;
            }
            Petal::Undo => {
                // it stays: one often undoes more than one
                let (app, at) = (open.app.clone(), open.at);
                self.pen_undo(&output, app, at);
                return;
            }
            Petal::Capture => {
                let by_pen = open.by_pen;
                self.pen_menu_gone("a screenshot");
                self.annotate_start(&output, by_pen);
                return;
            }
            Petal::Lasso => Change { tool: toggled(Tool::Lasso), ..Change::default() },
            Petal::Eraser => Change { tool: toggled(Tool::Eraser), ..Change::default() },
            Petal::Kind(k) => Change { tool: drawn, kind: Some(k.name().to_owned()), ..Change::default() },
            Petal::Ink(i) => Change { tool: drawn, ink: Some(INKS[i].name.to_owned()), ..Change::default() },
            Petal::Width(w) => Change { tool: drawn, width: Some(w), ..Change::default() },
        };
        if let Err(err) = self.pen_change(which, &change) {
            warn!(err, "pen menu");
        }
        if writes {
            self.pen_menu_close("picked");
        } else if let Some(open) = self.penmenu.open.as_mut() {
            open.ring = Ring::Main;
            self.pen_menu_redraw(&output);
        }
    }

    /// Change a pen (the menu, `set_pen_tool`): kept, and told to who follows it.
    pub fn pen_change(&mut self, which: For, change: &Change) -> Result<(), String> {
        let before = self.pens;
        self.pens.change(which, change)?;
        if self.pens == before {
            return Ok(());
        }
        let after = self.pens;
        info!(?which, pen = ?after.of(which), "the pen");
        // what it does is not kept, so a change of that alone writes nothing
        if after.text() != before.text() {
            if let Err(err) = after.save(&crate::pentool::path()) {
                warn!(%err, "the pen could not be saved");
            }
        }
        if which == For::Page {
            let mut event = after.page.json();
            event["event"] = "pen_tool".into();
            crate::ipc::broadcast(self, &event);
            crate::tablet::shown_as(self, after.page.tool == Tool::Eraser);
        }
        self.events_dirty = true;
        self.queue_redraw_all();
        Ok(())
    }

    /// Undo the last stroke where the menu is: the picture drawn on, the Journal, or another
    /// drawing app's Ctrl+Z.
    fn pen_undo(&mut self, output: &str, app: Option<String>, at: Point<f64, Logical>) {
        if self.annotate_on(output) {
            self.annotate_undo();
            return;
        }
        let Some(app) = app else {
            return;
        };
        if JOURNAL.contains(&app.as_str()) {
            let event = serde_json::json!({ "event": "pen_undo", "app": app, "output": output });
            crate::ipc::broadcast(self, &event);
            return;
        }
        let Some((window, _)) = self.window_under(at) else {
            return;
        };
        self.focus_by_touch(output, Some(&window), true);
        crate::input::chord(self, smithay::input::keyboard::Keysym::z);
    }

    // -- fingers, and the tip (a finger here) ----------------------------------------------------

    /// A finger (or the tip) down on the menu's panel.
    pub fn pen_menu_touch_down(&mut self, slot: u32, output: &str, at: Point<f64, Logical>) -> bool {
        if !self.pen_menu_on(output) {
            return false;
        }
        let local = self.pen_menu_local(output, at);
        let Some(open) = self.penmenu.open.as_mut() else {
            return false;
        };
        // one finger at a time; another is swallowed, not the app's
        if open.slot.is_none() {
            open.slot = Some(slot);
            open.over = local;
        }
        self.touch_slots.insert(slot, crate::state::TouchSlot::held(output, at, 0));
        self.pen_menu_redraw(output);
        true
    }

    /// Whether this finger is the menu's.
    pub fn pen_menu_touching(&self, slot: u32) -> bool {
        self.penmenu.open.as_ref().is_some_and(|o| o.slot == Some(slot))
    }

    pub fn pen_menu_touch_motion(&mut self, slot: u32, at: Point<f64, Logical>) {
        let Some(output) =
            self.penmenu.open.as_ref().filter(|o| o.slot == Some(slot)).map(|o| o.output.clone())
        else {
            return;
        };
        let local = self.pen_menu_local(&output, at);
        if let Some(open) = self.penmenu.open.as_mut() {
            open.over = local.or(open.over);
        }
        self.pen_menu_redraw(&output);
    }

    /// It lifts: what is under it is picked.
    pub fn pen_menu_touch_up(&mut self, slot: u32) -> bool {
        let Some(open) = self.penmenu.open.as_mut().filter(|o| o.slot == Some(slot)) else {
            return false;
        };
        open.slot = None;
        self.touch_slots.remove(&slot);
        let n = petals(open.ring, open.can.which).len();
        if let Some(over) = open.over {
            let spot = spot(over, n, open.centre, false);
            self.pen_menu_act(spot);
        }
        true
    }

    pub fn pen_menu_touch_cancel(&mut self) {
        if let Some(slot) = self.penmenu.open.as_mut().and_then(|o| o.slot.take()) {
            self.touch_slots.remove(&slot);
        }
    }

    // -- frames ----------------------------------------------------------------------------------

    /// Bring what is drawn up to date (each turn of the loop).
    pub fn pen_menu_update(&mut self) {
        let Some(open) = self.penmenu.open.clone() else {
            if self.penmenu.shown.is_some() && self.penmenu.come.done(Instant::now()) {
                if let Some((panel, ..)) = self.penmenu.shown.take() {
                    self.pen_menu_redraw(&panel);
                }
            }
            return;
        };
        if !self.pen_menu_allowed(&open.output) {
            self.pen_menu_gone("not now");
            return;
        }
        let Some(output) = self.output_by_name(&open.output) else {
            return;
        };
        let scale = output.current_scale().fractional_scale();
        let px = (GLYPH * scale).round().max(1.0) as u32;
        let wanted: std::cell::RefCell<Vec<(String, Glyph, [u8; 3])>> = Default::default();
        let glyph = |g: Glyph, colour: Rgb| {
            let rgb = colour.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8);
            let key = crate::lineicons::key(g, px, rgb);
            wanted.borrow_mut().push((key.clone(), g, rgb));
            key
        };
        let n = petals(open.ring, open.can.which).len();
        let input = Input {
            ring: open.ring,
            can: open.can,
            pen: self.pens.of(open.can.which),
            over: open.over.map(|at| spot(at, n, open.centre, open.held.is_some())),
        };
        let items = view(&input, open.centre, &crate::look::palette(), &glyph);
        for (key, g, rgb) in wanted.into_inner() {
            if !self.penmenu.painter.has_image(&key) {
                if let Some(pixels) = crate::lineicons::render(g, px, rgb) {
                    self.penmenu.painter.set_image(&key, &pixels, (px as i32, px as i32));
                }
            }
        }
        let new = Some((open.output.clone(), open.centre, items));
        if self.penmenu.shown != new {
            self.penmenu.shown = new;
            self.queue_redraw_output(&output);
        }
    }

    /// The interface's colours changed.
    pub fn pen_menu_restyle(&mut self) {
        self.penmenu.painter.forget_images();
    }

    /// Whether the menu is coming or going (the next frame draws again).
    pub fn pen_menu_animating(&self) -> bool {
        self.penmenu.shown.is_some() && !self.penmenu.come.done(Instant::now())
    }

    /// The pens as the file has them (at the start).
    pub fn pens_load(&mut self) {
        self.pens = Pens::load(&crate::pentool::path());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PANEL: (f64, f64) = (538.0, 757.0);

    fn rings() -> Vec<Vec<Petal>> {
        [Ring::Main, Ring::Kinds, Ring::Inks, Ring::Widths]
            .into_iter()
            .flat_map(|r| [petals(r, For::Page), petals(r, For::Shot)])
            .collect()
    }

    #[test]
    fn the_ring_is_whole_wherever_the_pen_is() {
        for at in [(0.0, 0.0), (538.0, 757.0), (3.0, 400.0), (269.0, 378.0), (530.0, 2.0)] {
            for size in [PANEL, (757.0, 538.0)] {
                let c = centred(at, size);
                assert!(c.0 - SHEET >= 0.0 && c.0 + SHEET <= size.0, "{at:?} {size:?}");
                assert!(c.1 - SHEET >= 0.0 && c.1 + SHEET <= size.1, "{at:?} {size:?}");
            }
        }
        assert_eq!(centred((269.0, 378.0), PANEL), (269.0, 378.0), "round the pen where it fits");
    }

    #[test]
    fn the_entries_do_not_touch_each_other_the_middle_or_the_edge() {
        for ring in rings() {
            let n = ring.len();
            for i in 0..n {
                let (x, y) = place(i, n, (0.0, 0.0));
                let size = if matches!(ring[i], Petal::Ink(_)) { DROP } else { PETAL };
                assert!(x.hypot(y) + size / 2.0 < SHEET, "{:?} sticks out", ring[i]);
                assert!(x.hypot(y) - size / 2.0 > CENTRE - 5.0, "{:?} over the middle", ring[i]);
                for j in 0..i {
                    let (a, b) = place(j, n, (0.0, 0.0));
                    assert!((x - a).hypot(y - b) > size + 6.0, "{:?} and {:?}", ring[i], ring[j]);
                }
            }
        }
    }

    #[test]
    fn every_entry_is_picked_where_it_is_drawn() {
        let c = (200.0, 300.0);
        for ring in rings() {
            let n = ring.len();
            for (i, petal) in ring.iter().enumerate() {
                assert_eq!(spot(place(i, n, c), n, c, false), Spot::Petal(i), "{petal:?}");
            }
        }
        assert_eq!(spot((205.0, 310.0), 7, c, false), Spot::Middle);
        assert_eq!(spot((200.0, 300.0 - SHEET - 40.0), 7, c, false), Spot::Beside);
    }

    #[test]
    fn with_the_button_held_a_slice_has_no_end() {
        let c = (200.0, 300.0);
        assert_eq!(spot((200.0, 10.0), 7, c, true), Spot::Petal(0), "straight up, far away");
        assert_eq!(spot((10.0, 300.0), 4, c, true), Spot::Petal(3));
        assert_eq!(spot((200.0, 299.0), 7, c, true), Spot::Middle);
    }

    #[test]
    fn the_main_ring_is_the_same_everywhere_and_has_all_that_was_asked_for() {
        let here = petals(Ring::Main, For::Page);
        assert_eq!(here, petals(Ring::Main, For::Shot));
        for p in [
            Petal::Open(Ring::Kinds),
            Petal::Open(Ring::Inks),
            Petal::Open(Ring::Widths),
            Petal::Eraser,
            Petal::Lasso,
            Petal::Undo,
            Petal::Capture,
        ] {
            assert!(here.contains(&p), "{p:?}");
        }
    }

    #[test]
    fn what_an_app_cannot_follow_is_faint() {
        let journal = Can::over(Some("duo-folio-home"), true);
        let notebook = Can::over(Some("org.duo2os.Journal"), true);
        let rnote = Can::over(Some("com.github.flxzt.rnote"), true);
        let mail = Can::over(Some("org.gnome.Geary"), false);
        for p in petals(Ring::Main, For::Page) {
            assert!(journal.has(p) && notebook.has(p), "{p:?}");
            assert!(p == Petal::Capture || Can::SHOT.has(p), "{p:?}");
        }
        assert!(!Can::SHOT.has(Petal::Capture), "a picture of a picture");
        assert!(rnote.has(Petal::Eraser) && rnote.has(Petal::Undo) && rnote.has(Petal::Capture));
        assert!(!rnote.has(Petal::Lasso) && !rnote.has(Petal::Open(Ring::Inks)));
        assert!(mail.has(Petal::Capture) && mail.has(Petal::Open(Ring::Inks)));
        assert!(!mail.has(Petal::Undo) && !mail.has(Petal::Eraser));
        assert_eq!((mail.which, mail.writes), (For::Shot, false), "the screenshot's pen");
        assert_eq!((journal.which, journal.writes), (For::Page, true));
        assert_eq!(Can::over(None, false).which, For::Shot);
    }

    #[test]
    fn white_is_for_pictures() {
        let white = INKS.iter().position(|i| i.name == "white").unwrap();
        assert!(!petals(Ring::Inks, For::Page).contains(&Petal::Ink(white)));
        assert!(petals(Ring::Inks, For::Shot).contains(&Petal::Ink(white)));
    }

    #[test]
    fn everything_drawn_is_on_the_sheet() {
        let c = (200.0, 300.0);
        let sheet = round_box(c, 2.0 * SHEET, 2.0 * SHEET);
        let name = |g: Glyph, _: Rgb| g.name();
        for ring in [Ring::Main, Ring::Kinds, Ring::Inks, Ring::Widths] {
            for can in [Can::SHOT, Can::over(Some("duo-folio-home"), true), Can::over(None, false)] {
                for over in [None, Some(Spot::Middle), Some(Spot::Petal(1))] {
                    let input = Input { ring, can, pen: Pen::PAGE, over };
                    for p in [Palette::AFFLUENT, Palette::AFFLUENT_DARK] {
                        let mut items = view(&input, c, &p, &name);
                        assert!(items.len() > 4);
                        for i in items.iter_mut().skip(2) {
                            let r = *i.rect_mut();
                            assert!(sheet.contains_rect(r), "{ring:?} {i:?}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn the_pen_in_hand_is_marked() {
        let pen = Pen { tool: Tool::Eraser, kind: Kind::Marker, ink: 4, width: 2 };
        assert!(chosen(Petal::Eraser, pen) && !chosen(Petal::Lasso, pen));
        assert!(chosen(Petal::Kind(Kind::Marker), pen) && chosen(Petal::Ink(4), pen));
        assert!(chosen(Petal::Width(2), pen) && !chosen(Petal::Width(1), pen));
        let night = Palette::AFFLUENT_DARK;
        assert_eq!(ink_shown(INKS[0].rgb(), For::Page, &night), night.text, "read on dark paper");
        assert_eq!(ink_shown(INKS[0].rgb(), For::Shot, &night), INKS[0].rgb());
        assert_eq!(ink_shown(INKS[5].rgb(), For::Page, &night), INKS[5].rgb());
    }
}
