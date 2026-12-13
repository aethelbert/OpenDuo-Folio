//! The power key held: Lock, Screenshot, Restart, Power off, as four round buttons on a sheet that
//! floats in the middle of the panel in use, the rest of the phone dimmed behind it (the owner,
//! 2026-12-13, of the list it replaces: "Fix the power menu. It looks awful").
//!
//! - It is drawn here, in front of everything, so it comes whatever the app or the shell is
//!   doing, in the theme's own material ([`crate::material`]).
//! - A finger beside the sheet, on either panel, puts it away, as do Escape and the power key (the
//!   screen goes off). A finger that slides off a button before it lifts does nothing.
//! - **On a locked phone** only Restart and Power off are there, as on Android.
//! - Restart and Power off are the phone's helper's, with a grant from here
//!   ([`crate::shadeinfo::Switch::Power`]). Folio is told first (`{"event":"power_action"}`) and
//!   has [`GRACE`] to put the Journal's ink on the disk. Lock is the shell's lock screen
//!   (the same event).
//!
//! The first half of the file is where things are (pure, tested), the second the live part.

use std::time::{Duration, Instant};

use smithay::backend::renderer::gles::GlesRenderer;
use smithay::output::Output;
use smithay::reexports::calloop::timer::{TimeoutAction, Timer};
use smithay::utils::{Logical, Point};
use tracing::{info, warn};

use crate::lineicons::Glyph;
use crate::look::{mix, Palette};
use crate::material::Skin;
use crate::overview::Rect;
use crate::paint::{Item, Painter, Wanted};
use crate::render::Element;
use crate::spring::{Params, Spring};
use crate::state::DuoWc;

/// A round button.
const ROUND: f64 = 72.0;
/// A button with its word, and how far apart they are.
const CELL: (f64, f64) = (116.0, 108.0);
const PAD: f64 = 20.0;
const RADIUS: f64 = 30.0;
const ICON: f64 = 28.0;
const WORD: f64 = 13.5;
/// How dark the phone gets behind it.
const DIM: f32 = 0.42;
/// The shell's time to write what it has, before the phone goes off.
const GRACE: Duration = Duration::from_millis(500);
/// "Restarting" that has not happened by now did not work.
const GIVEN_UP: Duration = Duration::from_secs(25);

/// A button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    Lock,
    Screenshot,
    Restart,
    PowerOff,
}

impl Act {
    fn word(self) -> &'static str {
        match self {
            Act::Lock => "Lock",
            Act::Screenshot => "Screenshot",
            Act::Restart => "Restart",
            Act::PowerOff => "Power off",
        }
    }

    fn glyph(self) -> Glyph {
        match self {
            Act::Lock => Glyph::Lock,
            Act::Screenshot => Glyph::Frame,
            Act::Restart => Glyph::Restart,
            Act::PowerOff => Glyph::Power,
        }
    }

    /// What it says while it is being done (what takes a while).
    fn doing(self) -> &'static str {
        match self {
            Act::Restart => "Restarting",
            Act::PowerOff => "Turning off",
            _ => "",
        }
    }
}

/// The buttons there are: `locked`, the phone is; `can_lock`, it has a lock screen.
pub fn acts(locked: bool, can_lock: bool) -> Vec<Act> {
    let all = [Act::Lock, Act::Screenshot, Act::Restart, Act::PowerOff];
    all.into_iter()
        .filter(|a| match a {
            Act::Lock => can_lock && !locked,
            Act::Screenshot => !locked,
            _ => true,
        })
        .collect()
}

/// The sheet on a panel of `size`, and each button's cell: two by two, or fewer in a row.
pub fn layout(size: (f64, f64), n: usize) -> (Rect, Vec<Rect>) {
    let columns = if n == 4 { 2 } else { n.max(1) };
    let rows = n.div_ceil(columns).max(1);
    let (w, h) = (columns as f64 * CELL.0 + 2.0 * PAD, rows as f64 * CELL.1 + 2.0 * PAD);
    let sheet = Rect::new((size.0 - w) / 2.0, (size.1 - h) / 2.0, w, h);
    let cell = |i: usize| {
        let (x, y) = ((i % columns) as f64, (i / columns) as f64);
        Rect::new(sheet.x + PAD + x * CELL.0, sheet.y + PAD + y * CELL.1, CELL.0, CELL.1)
    };
    (sheet, (0..n).map(cell).collect())
}

/// The round part of a button in its cell.
fn round(cell: Rect) -> Rect {
    Rect::new(cell.x + (cell.w - ROUND) / 2.0, cell.y + 4.0, ROUND, ROUND)
}

/// The sheet, back to front; `doing`: what was chosen and takes a while.
fn view(
    size: (f64, f64),
    acts: &[Act],
    pressed: Option<Act>,
    doing: Option<Act>,
    p: &Palette,
    icons: &Wanted,
) -> Vec<Item> {
    let (sheet, cells) = layout(size, acts.len());
    let ground = |rect: Rect| {
        [
            Item::Shadow { rect, radius: RADIUS, soft: 34.0, alpha: 0.4 },
            Item::Box { rect, radius: RADIUS, fill: p.surface, alpha: 1.0, edge: None, skin: Skin::Sheet },
        ]
    };
    let icon = |at: Rect| {
        let (x, y) = at.center();
        Rect::new(x - ICON / 2.0, y - ICON / 2.0, ICON, ICON)
    };
    if let Some(act) = doing {
        let cell = Rect::new((size.0 - CELL.0) / 2.0, (size.1 - CELL.1) / 2.0, CELL.0, CELL.1);
        let mut v = ground(cell.inset(-PAD)).to_vec();
        v.push(Item::Image { rect: icon(round(cell)), key: icons.key(act.glyph(), p.accent) });
        let word = Rect::new(cell.x, cell.y + ROUND + 8.0, cell.w, 24.0);
        v.push(Item::Text { rect: word, text: act.doing().into(), size: WORD, colour: p.text });
        return v;
    }
    let mut v = ground(sheet).to_vec();
    for (act, cell) in acts.iter().zip(cells) {
        // the one that cannot be taken back is marked, not shouted
        let off = *act == Act::PowerOff;
        let fill = if off { p.accent } else { mix(p.raised, p.text, 0.07) };
        let fill = if pressed == Some(*act) { mix(fill, p.text, 0.2) } else { fill };
        let colour = if off { crate::look::on(p.accent) } else { p.text };
        let button = round(cell);
        v.push(Item::Box {
            rect: button,
            radius: ROUND / 2.0,
            fill,
            alpha: 1.0,
            edge: None,
            skin: if off { Skin::On } else { Skin::Button },
        });
        v.push(Item::Image { rect: icon(button), key: icons.key(act.glyph(), colour) });
        let word = Rect::new(cell.x, button.y + ROUND + 6.0, cell.w, 22.0);
        v.push(Item::Text { rect: word, text: act.word().into(), size: WORD, colour: p.text });
    }
    v
}

struct Open {
    output: String,
    acts: Vec<Act>,
    /// The finger that presses, and on what (none: beside, or slid off).
    finger: Option<(u32, Option<Act>)>,
    doing: Option<Act>,
}

/// The menu's state.
pub struct PowerMenu {
    painter: Painter,
    /// 0 away .. 1 there.
    come: Spring,
    open: Option<Open>,
    /// What is drawn: its panel, that panel's size, its parts (it fades after `open` is gone).
    shown: Option<(String, (f64, f64), Vec<Item>)>,
}

impl Default for PowerMenu {
    fn default() -> Self {
        PowerMenu {
            painter: Painter::default(),
            come: Spring::at(0.0, Instant::now(), Params::SNAPPY.shares()),
            open: None,
            shown: None,
        }
    }
}

impl PowerMenu {
    /// For `get_state`.
    pub fn summary(&self) -> serde_json::Value {
        let Some(open) = &self.open else {
            return serde_json::Value::Null;
        };
        let size = self.shown.as_ref().map_or((0.0, 0.0), |(_, size, _)| *size);
        let cells = layout(size, open.acts.len()).1;
        let buttons: serde_json::Map<String, serde_json::Value> = open
            .acts
            .iter()
            .zip(cells)
            .map(|(act, cell)| {
                (act.word().to_lowercase(), serde_json::json!([cell.center().0, cell.center().1]))
            })
            .collect();
        serde_json::json!({ "output": open.output, "buttons": buttons })
    }

    /// The dimmed phone, and on its panel the menu, put in front of `elements`.
    pub fn put_in_front(
        &mut self,
        renderer: &mut GlesRenderer,
        output: &Output,
        size: Option<(f64, f64)>,
        elements: &mut Vec<Element>,
    ) {
        let (Some((panel, its, items)), Some((w, h))) = (self.shown.as_ref(), size) else {
            return;
        };
        let name = output.name();
        let come = self.come.value(Instant::now()).clamp(0.0, 1.0);
        let scale = output.current_scale().fractional_scale();
        let mut front = Vec::new();
        if *panel == name {
            let mut items = items.clone();
            let centre = (its.0 / 2.0, its.1 / 2.0);
            items.iter_mut().for_each(|i| i.scale(centre, 0.86 + 0.14 * come));
            let key = format!("powermenu/{name}");
            front = self.painter.elements_alpha(renderer, &key, &items, scale, None, come as f32);
        }
        let dim = Item::Box {
            rect: Rect::new(0.0, 0.0, w, h),
            radius: 0.0,
            fill: [0.0; 3],
            alpha: DIM,
            edge: None,
            skin: Skin::Plain,
        };
        let key = format!("powermenu/{name}/dim");
        front.extend(self.painter.elements_alpha(renderer, &key, &[dim], scale, None, come as f32));
        elements.splice(0..0, front);
    }
}

impl DuoWc {
    /// The power key was held: the menu on `output`.
    pub fn power_menu_open(&mut self, output: &str) {
        if self.powermenu.open.is_some() || !self.panel_shows(output) || self.ambient.is_some() {
            return;
        }
        info!(output, locked = self.lock.locked, "the power menu");
        self.note_activity();
        self.pen_menu_gone("the power menu");
        self.powermenu.open = Some(Open {
            output: output.to_owned(),
            acts: acts(self.lock.locked, self.lock.is_enabled()),
            finger: None,
            doing: None,
        });
        let now = Instant::now();
        self.powermenu.come.retarget(1.0, now);
        self.feel("overview");
        self.events_dirty = true;
        self.queue_redraw_all();
    }

    /// Whether it is there (every touch is its).
    pub fn power_menu_up(&self) -> bool {
        self.powermenu.open.is_some()
    }

    /// Put it away.
    pub fn power_menu_close(&mut self, why: &str) {
        let Some(open) = self.powermenu.open.take() else {
            return;
        };
        info!(why, "the power menu goes");
        if let Some((slot, _)) = open.finger {
            self.touch_slots.remove(&slot);
        }
        self.powermenu.come.retarget(0.0, Instant::now());
        self.events_dirty = true;
        self.queue_redraw_all();
    }

    /// Gone at once, not fading (a picture is about to be taken, the screen is dark).
    pub fn power_menu_gone(&mut self, why: &str) {
        self.power_menu_close(why);
        self.powermenu.come.set(0.0, Instant::now());
        if self.powermenu.shown.take().is_some() {
            self.queue_redraw_all();
        }
    }

    fn power_menu_act(&mut self, act: Act) {
        info!(?act, "the power menu");
        self.feel("tap");
        let how = match act {
            Act::Screenshot => {
                self.shot_take("the power menu");
                return;
            }
            Act::Lock => {
                self.power_menu_close("lock");
                crate::ipc::broadcast_trusted(
                    self,
                    &serde_json::json!({ "event": "power_action", "action": "lock" }),
                );
                return;
            }
            Act::Restart => "reboot",
            Act::PowerOff => "poweroff",
        };
        if let Some(open) = self.powermenu.open.as_mut() {
            open.doing = Some(act);
        }
        self.queue_redraw_all();
        crate::ipc::broadcast_trusted(self, &serde_json::json!({ "event": "power_action", "action": how }));
        let go = Timer::from_duration(GRACE);
        let inserted = self.loop_handle.insert_source(go, move |_, _, state: &mut DuoWc| {
            state.shade_flip(crate::shadeinfo::Switch::Power(how));
            TimeoutAction::Drop
        });
        if let Err(err) = inserted {
            warn!(?err, "no timer: at once");
            self.shade_flip(crate::shadeinfo::Switch::Power(how));
        }
        let _ = self.loop_handle.insert_source(Timer::from_duration(GIVEN_UP), |_, _, state: &mut DuoWc| {
            if state.powermenu.open.as_ref().is_some_and(|o| o.doing.is_some()) {
                warn!("the phone is still on");
                state.power_menu_close("it did not work");
            }
            TimeoutAction::Drop
        });
    }

    // -- fingers ---------------------------------------------------------------------------------

    /// The button at `at` (global) on `output`.
    fn power_menu_button(&self, output: &str, at: Point<f64, Logical>) -> Option<Act> {
        let open = self.powermenu.open.as_ref().filter(|o| o.output == output && o.doing.is_none())?;
        let g = self.output_by_name(output).and_then(|o| self.space.output_geometry(&o))?;
        let (x, y) = (at.x - g.loc.x as f64, at.y - g.loc.y as f64);
        let cells = layout((g.size.w as f64, g.size.h as f64), open.acts.len()).1;
        open.acts.iter().zip(cells).find(|(_, cell)| cell.contains(x, y)).map(|(act, _)| *act)
    }

    /// Whether `at` (global) on `output` is on the sheet.
    fn power_menu_sheet(&self, output: &str, at: Point<f64, Logical>) -> bool {
        let Some(open) = self.powermenu.open.as_ref().filter(|o| o.output == output) else {
            return false;
        };
        self.output_by_name(output).and_then(|o| self.space.output_geometry(&o)).is_some_and(|g| {
            let (x, y) = (at.x - g.loc.x as f64, at.y - g.loc.y as f64);
            layout((g.size.w as f64, g.size.h as f64), open.acts.len()).0.contains(x, y)
        })
    }

    /// A finger (or the pen's tip) down anywhere while it is there.
    pub fn power_menu_touch_down(&mut self, slot: u32, output: &str, at: Point<f64, Logical>) -> bool {
        if !self.power_menu_up() {
            return false;
        }
        self.touch_slots.insert(slot, crate::state::TouchSlot::held(output, at, 0));
        let act = self.power_menu_button(output, at);
        let beside = act.is_none() && !self.power_menu_sheet(output, at);
        let Some(open) = self.powermenu.open.as_mut() else {
            return true;
        };
        if open.doing.is_some() || open.finger.is_some() {
            return true;
        }
        if beside {
            self.power_menu_close("a touch beside it");
            return true;
        }
        open.finger = Some((slot, act));
        self.queue_redraw_all();
        true
    }

    /// Whether this finger is the menu's.
    pub fn power_menu_touching(&self, slot: u32) -> bool {
        self.powermenu.open.as_ref().and_then(|o| o.finger).is_some_and(|(s, _)| s == slot)
    }

    pub fn power_menu_touch_motion(&mut self, slot: u32, output: &str, at: Point<f64, Logical>) {
        if !self.power_menu_touching(slot) {
            return;
        }
        let over = self.power_menu_button(output, at);
        if let Some((_, act)) = self.powermenu.open.as_mut().and_then(|o| o.finger.as_mut()) {
            if act.is_some() && *act != over {
                *act = None;
                self.queue_redraw_all();
            }
        }
    }

    pub fn power_menu_touch_up(&mut self, slot: u32) -> bool {
        if !self.power_menu_touching(slot) {
            return false;
        }
        self.touch_slots.remove(&slot);
        let act = self.powermenu.open.as_mut().and_then(|o| o.finger.take()).and_then(|(_, act)| act);
        if let Some(act) = act {
            self.power_menu_act(act);
        }
        self.queue_redraw_all();
        true
    }

    pub fn power_menu_touch_cancel(&mut self) {
        if let Some((slot, _)) = self.powermenu.open.as_mut().and_then(|o| o.finger.take()) {
            self.touch_slots.remove(&slot);
            self.queue_redraw_all();
        }
    }

    // -- frames ----------------------------------------------------------------------------------

    /// Bring what is drawn up to date (each turn of the loop).
    pub fn power_menu_update(&mut self) {
        let now = Instant::now();
        let Some(open) = self.powermenu.open.as_mut() else {
            if self.powermenu.shown.is_some() && self.powermenu.come.done(now) {
                self.powermenu.shown = None;
                self.queue_redraw_all();
            }
            return;
        };
        // locked (or let in) since it came
        if open.doing.is_none() && open.finger.is_none() {
            open.acts = acts(self.lock.locked, self.lock.is_enabled());
        }
        let name = open.output.clone();
        let place = self
            .output_by_name(&name)
            .filter(|_| self.is_lit(&name) && self.ambient.is_none())
            .and_then(|o| Some((o.current_scale().fractional_scale(), self.space.output_geometry(&o)?.size)));
        let Some((scale, size)) = place else {
            self.power_menu_gone("the screen went");
            return;
        };
        let size = (size.w as f64, size.h as f64);
        let icons = Wanted::new(ICON, scale);
        let Some(open) = self.powermenu.open.as_ref() else {
            return;
        };
        let pressed = open.finger.and_then(|(_, act)| act);
        let items = view(size, &open.acts, pressed, open.doing, &crate::look::palette(), &icons);
        self.powermenu.painter.make(icons);
        let new = Some((name, size, items));
        if self.powermenu.shown != new {
            self.powermenu.shown = new;
            self.queue_redraw_all();
        }
    }

    /// The interface's colours changed.
    pub fn power_menu_restyle(&mut self) {
        self.powermenu.painter.forget_images();
    }

    /// Whether it is coming or going (the next frame draws again).
    pub fn power_menu_animating(&self) -> bool {
        self.powermenu.shown.is_some() && !self.powermenu.come.done(Instant::now())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PANELS: [(f64, f64); 2] = [(538.0, 757.0), (757.0, 538.0)];

    #[test]
    fn four_buttons_two_by_two_in_the_middle() {
        for size in PANELS {
            let (sheet, cells) = layout(size, 4);
            assert_eq!(sheet.center(), (size.0 / 2.0, size.1 / 2.0));
            assert_eq!(cells.len(), 4);
            assert!(cells[0].y == cells[1].y && cells[2].y == cells[3].y && cells[2].y > cells[0].y);
            for (i, a) in cells.iter().enumerate() {
                assert!(sheet.contains_rect(*a) && a.contains_rect(round(*a)));
                for b in &cells[i + 1..] {
                    assert!(a.x + a.w <= b.x || b.x + b.w <= a.x || a.y + a.h <= b.y || b.y + b.h <= a.y);
                }
            }
        }
    }

    #[test]
    fn a_locked_phone_can_only_go_off() {
        assert_eq!(acts(true, true), [Act::Restart, Act::PowerOff]);
        assert_eq!(acts(false, true), [Act::Lock, Act::Screenshot, Act::Restart, Act::PowerOff]);
        // no lock screen to lock with
        assert_eq!(acts(false, false), [Act::Screenshot, Act::Restart, Act::PowerOff]);
        // fewer are one row, and fit the narrow panel
        for n in [2, 3] {
            let (sheet, cells) = layout(PANELS[0], n);
            assert!(cells.iter().all(|c| c.y == cells[0].y) && sheet.x > 0.0);
        }
    }

    #[test]
    fn everything_drawn_is_on_the_sheet() {
        for p in [Palette::AFFLUENT, Palette::AFFLUENT_DARK] {
            for doing in [None, Some(Act::Restart)] {
                let icons = Wanted::new(ICON, 2.5);
                let all = acts(false, true);
                let mut items = view(PANELS[0], &all, Some(Act::Lock), doing, &p, &icons);
                let ground = *items[1].rect_mut();
                assert!(items.iter_mut().all(|i| ground.contains_rect(*i.rect_mut())));
                let words: Vec<String> = items
                    .iter()
                    .filter_map(|i| if let Item::Text { text, .. } = i { Some(text.clone()) } else { None })
                    .collect();
                match doing {
                    None => assert_eq!(words, ["Lock", "Screenshot", "Restart", "Power off"]),
                    Some(_) => assert_eq!(words, ["Restarting"]),
                }
            }
        }
    }
}
