//! A screenshot by the keys (power and volume down, [`crate::powerkeys`]), as Android does it (the
//! owner, 2026-12-13: "it should behave like it does on Android, but give the user the option to
//! annotate"): the lit screens flash, and a card floats in the corner with the picture on it.
//!
//! - **The picture** is of every lit panel, joined as they lie (the gap between them is left out:
//!   nothing is shown there). It is written to ~/Pictures/Screenshots and put in the clipboard at
//!   once, whatever happens to the card.
//! - **The card** is at the left, above the taskbar (and the keyboard), on the panel in use.
//!   Annotate (or the picture itself) opens it to be drawn on, on the panels it was taken from
//!   ([`crate::annotate`]): Done puts it in place of the plain one. Delete puts the file in the
//!   bin. Swiped aside, or left alone for [`STAY`], it goes; the file stays.
//! - **On a locked phone** the picture is taken and written, and no card comes: nothing to open
//!   there. (The shell's notification says so after the lock.)
//!
//! The first half of the file is where things are (pure, tested), the second the live part.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use smithay::backend::renderer::gles::GlesRenderer;
use smithay::output::Output;
use smithay::reexports::calloop::timer::{TimeoutAction, Timer};
use smithay::utils::{Logical, Point};
use tracing::{info, warn};

use crate::annotate::Shot;
use crate::gesture::Edge;
use crate::lineicons::Glyph;
use crate::look::{mix, Palette};
use crate::material::Skin;
use crate::overview::Rect;
use crate::paint::{Item, Painter, Wanted};
use crate::render::Element;
use crate::spring::{Params, Spring};
use crate::state::DuoWc;

/// How long the card stays when nobody touches it.
const STAY: Duration = Duration::from_secs(6);
/// The flash.
const FLASH: Duration = Duration::from_millis(260);
const FLASH_ALPHA: f64 = 0.55;
/// From the panel's edges.
const GAP: f64 = 14.0;
const PAD: f64 = 12.0;
const RADIUS: f64 = 20.0;
/// The picture on it: at most this big.
const THUMB: (f64, f64) = (172.0, 120.0);
const THUMB_RADIUS: f64 = 8.0;
/// The column beside it.
const COLUMN: f64 = 136.0;
const BUTTON: f64 = 38.0;
const ICON: f64 = 18.0;
const CROSS: f64 = 30.0;
/// A finger that went this far moves the card; let go this far aside, it goes.
const SLOP: f64 = 10.0;
const ASIDE: f64 = 64.0;

/// What a touch on the card does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Do {
    Annotate,
    Delete,
    Close,
}

/// The parts of a card at `at` with a picture of `thumb`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Layout {
    pub sheet: Rect,
    pub thumb: Rect,
    pub title: Rect,
    pub annotate: Rect,
    pub delete: Rect,
    pub close: Rect,
}

/// How big a picture of `size` (px) is on the card.
pub fn thumb_size(size: (i32, i32)) -> (f64, f64) {
    let (w, h) = (size.0.max(1) as f64, size.1.max(1) as f64);
    let k = (THUMB.0 / w).min(THUMB.1 / h);
    ((w * k).round().max(24.0), (h * k).round().max(24.0))
}

/// The card on a panel of `panel`: at its left, above what is along the bottom (`below`: the
/// taskbar, the keyboard) and beside a taskbar at the left.
pub fn layout(panel: (f64, f64), edge: Edge, strip: f64, below: f64, thumb: (f64, f64)) -> Layout {
    let (w, h) = (3.0 * PAD + thumb.0 + COLUMN, 2.0 * PAD + THUMB.1);
    let x = GAP + if edge == Edge::Left { strip } else { 0.0 };
    let under = below.max(if edge == Edge::Bottom { strip } else { 0.0 });
    let y = (panel.1 - under - GAP - h).max(GAP);
    let sheet = Rect::new(x, y, w.min(panel.0 - x - GAP), h);
    let column = Rect::new(x + 2.0 * PAD + thumb.0, y + PAD, sheet.w - 3.0 * PAD - thumb.0, THUMB.1);
    let buttons = column.y + column.h - 2.0 * BUTTON - 6.0;
    Layout {
        sheet,
        thumb: Rect::new(x + PAD, y + PAD + (THUMB.1 - thumb.1) / 2.0, thumb.0, thumb.1),
        title: Rect::new(column.x + 2.0, column.y, column.w - CROSS, CROSS),
        close: Rect::new(column.x + column.w - CROSS + 4.0, column.y, CROSS, CROSS),
        annotate: Rect::new(column.x, buttons, column.w, BUTTON),
        delete: Rect::new(column.x, buttons + BUTTON + 6.0, column.w, BUTTON),
    }
}

impl Layout {
    /// What a tap at (`x`, `y`) does.
    pub fn hit(&self, x: f64, y: f64) -> Option<Do> {
        if self.delete.contains(x, y) {
            return Some(Do::Delete);
        }
        // a finger is wider than the cross
        if self.close.inset(-6.0).contains(x, y) && !self.annotate.contains(x, y) {
            return Some(Do::Close);
        }
        (self.annotate.contains(x, y) || self.thumb.contains(x, y)).then_some(Do::Annotate)
    }
}

/// The card, back to front; `picture`: the key of its image.
fn view(l: &Layout, picture: &str, pressed: Option<Do>, p: &Palette, icons: &Wanted) -> Vec<Item> {
    let mut v = vec![
        Item::Shadow { rect: l.sheet, radius: RADIUS, soft: 24.0, alpha: 0.32 },
        Item::Box {
            rect: l.sheet,
            radius: RADIUS,
            fill: p.surface,
            alpha: 1.0,
            edge: None,
            skin: Skin::Sheet,
        },
        Item::Box {
            rect: l.thumb.inset(-1.0),
            radius: THUMB_RADIUS + 1.0,
            fill: mix(p.surface, p.text, 0.22),
            alpha: 1.0,
            edge: None,
            skin: Skin::Plain,
        },
        Item::Image { rect: l.thumb, key: picture.to_owned() },
        Item::Label { rect: l.title, text: "Screenshot".into(), size: 13.0, colour: p.text },
    ];
    if pressed == Some(Do::Close) {
        v.push(Item::Box {
            rect: l.close,
            radius: l.close.h / 2.0,
            fill: mix(p.surface, p.text, 0.16),
            alpha: 1.0,
            edge: None,
            skin: Skin::Plain,
        });
    }
    let centred = |r: Rect| {
        let (x, y) = r.center();
        Rect::new(x - ICON / 2.0, y - ICON / 2.0, ICON, ICON)
    };
    v.push(Item::Image { rect: centred(l.close), key: icons.key(Glyph::Cross, p.muted) });
    let buttons =
        [(Do::Annotate, l.annotate, Glyph::Pen, "Annotate"), (Do::Delete, l.delete, Glyph::Bin, "Delete")];
    for (what, rect, g, text) in buttons {
        let main = what == Do::Annotate;
        let fill = if main { p.accent } else { mix(p.raised, p.text, 0.07) };
        let fill = if pressed == Some(what) { mix(fill, p.text, 0.18) } else { fill };
        let colour = if main { crate::look::on(p.accent) } else { p.text };
        v.push(Item::Box {
            rect,
            radius: rect.h / 2.0,
            fill,
            alpha: 1.0,
            edge: None,
            skin: if main { Skin::On } else { Skin::Button },
        });
        let icon = Rect::new(rect.x + 14.0, rect.y + (rect.h - ICON) / 2.0, ICON, ICON);
        v.push(Item::Image { rect: icon, key: icons.key(g, colour) });
        let words = Rect::new(icon.x + ICON + 8.0, rect.y, rect.w - ICON - 30.0, rect.h);
        v.push(Item::Label { rect: words, text: text.to_owned(), size: 13.0, colour });
    }
    v
}

/// The panels' pictures small, joined as they lie: -> `size` px, premultiplied BGRA with round
/// corners of `radius` px.
fn thumbnail(parts: &[((i32, i32), &[u8])], across: bool, size: (i32, i32), radius: f64) -> Vec<u8> {
    let whole = crate::annotate::joined_size(parts.iter().map(|p| p.0), across);
    let (kx, ky) = (whole.0 as f64 / size.0 as f64, whole.1 as f64 / size.1 as f64);
    let pixel = |x: i32, y: i32| -> [u32; 3] {
        let (mut x, mut y) = (x, y);
        for ((w, h), px) in parts {
            if x < *w && y < *h {
                let i = (y as usize * *w as usize + x as usize) * 4;
                return [px[i] as u32, px[i + 1] as u32, px[i + 2] as u32];
            }
            if across {
                x -= w;
            } else {
                y -= h;
            }
            if x < 0 || y < 0 {
                break;
            }
        }
        [0; 3]
    };
    // enough looks at each square of the picture that small text does not flicker into dots
    const LOOKS: i32 = 4;
    let mut out = Vec::with_capacity((size.0 * size.1 * 4) as usize);
    for ty in 0..size.1 {
        for tx in 0..size.0 {
            let mut sum = [0u32; 3];
            for j in 0..LOOKS {
                for i in 0..LOOKS {
                    let at =
                        |t: i32, n: i32, k: f64| ((t as f64 + (n as f64 + 0.5) / LOOKS as f64) * k) as i32;
                    let c = pixel(at(tx, i, kx).min(whole.0 - 1), at(ty, j, ky).min(whole.1 - 1));
                    (0..3).for_each(|n| sum[n] += c[n]);
                }
            }
            let n = (LOOKS * LOOKS) as f64;
            let covered = corner(tx, ty, size, radius);
            let c = |v: u32| (v as f64 / n * covered).round() as u8;
            out.extend_from_slice(&[c(sum[2]), c(sum[1]), c(sum[0]), (255.0 * covered).round() as u8]);
        }
    }
    out
}

/// How much of the pixel a rounded box of `size` covers.
fn corner(x: i32, y: i32, size: (i32, i32), radius: f64) -> f64 {
    let (px, py) = (x as f64 + 0.5, y as f64 + 0.5);
    let dx = (radius - px).max(px - (size.0 as f64 - radius)).max(0.0);
    let dy = (radius - py).max(py - (size.1 as f64 - radius)).max(0.0);
    if dx == 0.0 || dy == 0.0 {
        return 1.0;
    }
    (radius + 0.5 - dx.hypot(dy)).clamp(0.0, 1.0)
}

/// How white the flash is `since` it began.
fn flash(since: Duration) -> f32 {
    let t = since.as_secs_f64() / FLASH.as_secs_f64();
    (FLASH_ALPHA * (1.0 - t.clamp(0.0, 1.0)).powi(2)) as f32
}

/// A finger on the card.
#[derive(Debug, Clone, Copy)]
struct Finger {
    slot: u32,
    from: (f64, f64),
    /// What it would do; none any more: it moved the card.
    does: Option<Do>,
    moved: bool,
}

struct Card {
    output: String,
    shots: Vec<Shot>,
    across: bool,
    path: PathBuf,
    /// The picture's image, and its size (logical px).
    picture: String,
    thumb: (f64, f64),
    layout: Layout,
    finger: Option<Finger>,
}

/// The card's state.
pub struct ShotCard {
    painter: Painter,
    card: Option<Card>,
    /// The card aside of its place (logical px; negative: to the left).
    aside: Spring,
    /// What is drawn: its panel and its parts (it slides out after `card` is gone).
    shown: Option<(String, f64, Vec<Item>)>,
    /// The panels that flash, since when.
    flash: Option<(Vec<String>, Instant)>,
    /// Counts the waits ([`STAY`]), and the pictures.
    waits: u64,
    pictures: u64,
}

impl Default for ShotCard {
    fn default() -> Self {
        ShotCard {
            painter: Painter::default(),
            card: None,
            aside: Spring::at(0.0, Instant::now(), Params::SNAPPY),
            shown: None,
            flash: None,
            waits: 0,
            pictures: 0,
        }
    }
}

impl ShotCard {
    /// For `get_state`.
    pub fn summary(&self) -> serde_json::Value {
        let Some(card) = &self.card else {
            return serde_json::Value::Null;
        };
        let at = |r: Rect| {
            let (x, y) = r.center();
            serde_json::json!([x.round(), y.round()])
        };
        serde_json::json!({
            "output": card.output,
            "outputs": card.shots.iter().map(|s| &s.output).collect::<Vec<_>>(),
            "annotate": at(card.layout.annotate),
            "delete": at(card.layout.delete),
            "close": at(card.layout.close),
        })
    }

    /// The flash and the card on `output`, put in front of `elements`.
    pub fn put_in_front(
        &mut self,
        renderer: &mut GlesRenderer,
        output: &Output,
        size: Option<(f64, f64)>,
        elements: &mut Vec<Element>,
    ) {
        let (name, now) = (output.name(), Instant::now());
        let scale = output.current_scale().fractional_scale();
        if let Some((_, width, items)) = self.shown.as_ref().filter(|(panel, ..)| *panel == name) {
            let by = self.aside.value(now);
            let mut items = items.clone();
            for i in &mut items {
                let r = i.rect_mut();
                *r = r.offset(by, 0.0);
            }
            let alpha = 1.0 - (by.abs() / width).clamp(0.0, 1.0);
            let key = format!("shotcard/{name}");
            let front = self.painter.elements_alpha(renderer, &key, &items, scale, None, alpha as f32);
            elements.splice(0..0, front);
        }
        let white = self.flash.as_ref().filter(|(on, _)| on.contains(&name)).map(|(_, at)| flash(now - *at));
        if let (Some(alpha), Some((w, h))) = (white.filter(|a| *a > 0.0), size) {
            let all = Item::Box {
                rect: Rect::new(0.0, 0.0, w, h),
                radius: 0.0,
                fill: [1.0; 3],
                alpha,
                edge: None,
                skin: Skin::Plain,
            };
            let key = format!("shotcard/{name}/flash");
            let front = self.painter.elements(renderer, &key, &[all], scale, None);
            elements.splice(0..0, front);
        }
    }
}

impl DuoWc {
    /// Take a picture of every lit panel, write it, and show it on a card.
    pub fn shot_take(&mut self, why: &str) {
        self.note_activity();
        if self.annotate_up() {
            self.annotate_end(true, "another screenshot");
        }
        self.pen_menu_gone("a screenshot");
        self.power_menu_gone("a screenshot");
        self.shot_gone();
        // as they lie: left to right, or top to bottom
        let mut panels: Vec<(i32, i32, String)> = self
            .space
            .outputs()
            .filter(|o| crate::extout::is_panel(&o.name()) && self.panel_shows(&o.name()))
            .filter_map(|o| self.space.output_geometry(o).map(|g| (g.loc.y, g.loc.x, o.name())))
            .collect();
        panels.sort();
        let names: Vec<String> = panels.into_iter().map(|(_, _, name)| name).collect();
        if names.is_empty() {
            return;
        }
        info!(why, ?names, locked = self.lock.locked, "screenshot");
        let shots = match self.take_shots(&names) {
            Ok(shots) => shots,
            Err(err) => {
                self.annotate_failed(&err.to_string());
                return;
            }
        };
        self.feel("screenshot");
        self.shot.flash = Some((names, Instant::now()));
        let across = self.shots_across(&shots);
        let parts = shots.iter().map(|s| (s.clone(), Vec::new())).collect();
        let quiet = !self.lock.locked;
        if let Some(path) = self.annotate_keep(parts, across, None, quiet) {
            if quiet {
                self.shot_card(shots, across, path);
            }
        }
        self.queue_redraw_all();
    }

    /// The card for a picture just taken.
    fn shot_card(&mut self, shots: Vec<Shot>, across: bool, path: PathBuf) {
        let front = self.keys_panel();
        let output = shots.iter().find(|s| s.output == front).or(shots.first());
        let Some(output) = output.map(|s| s.output.clone()) else {
            return;
        };
        let Some(o) = self.output_by_name(&output) else {
            return;
        };
        let scale = o.current_scale().fractional_scale();
        let size = crate::annotate::joined_size(shots.iter().map(|s| s.size), across);
        let thumb = thumb_size(size);
        let px = ((thumb.0 * scale).round() as i32, (thumb.1 * scale).round() as i32);
        let parts: Vec<_> = shots.iter().map(|s| (s.size, s.rgba.as_slice())).collect();
        let small = thumbnail(&parts, across, px, THUMB_RADIUS * scale);
        self.shot.pictures += 1;
        let picture = format!("shot/{}", self.shot.pictures);
        self.shot.painter.forget_images();
        self.shot.painter.set_image(&picture, &small, px);
        let Some(layout) = self.shot_layout(&output, thumb) else {
            return;
        };
        let now = Instant::now();
        self.shot.aside.set(-(layout.sheet.w + layout.sheet.x), now);
        self.shot.aside.retarget(0.0, now);
        self.shot.card = Some(Card { output, shots, across, path, picture, thumb, layout, finger: None });
        self.events_dirty = true;
        self.shot_wait();
    }

    /// Where the card is on `output` now.
    fn shot_layout(&self, output: &str, thumb: (f64, f64)) -> Option<Layout> {
        let (edge, strip, size) = self.shade_place(output)?;
        let keys = self.osk_rect(output).map_or(0.0, |r| (size.1 - r.y).max(0.0));
        Some(layout(size, edge, strip, keys, thumb))
    }

    /// Left alone from now on, it goes after [`STAY`].
    fn shot_wait(&mut self) {
        self.shot.waits += 1;
        let wait = self.shot.waits;
        let inserted =
            self.loop_handle.insert_source(Timer::from_duration(STAY), move |_, _, state: &mut DuoWc| {
                let touched = state.shot.card.as_ref().is_some_and(|c| c.finger.is_some());
                if state.shot.waits == wait && !touched {
                    state.shot_close(false);
                }
                TimeoutAction::Drop
            });
        if let Err(err) = inserted {
            warn!(?err, "the screenshot's card cannot wait");
            self.shot_close(false);
        }
    }

    /// The card goes: to the left, or on to the right.
    fn shot_close(&mut self, right: bool) {
        let Some(card) = self.shot.card.take() else {
            return;
        };
        if let Some(finger) = card.finger {
            self.touch_slots.remove(&finger.slot);
        }
        let away = card.layout.sheet.w + card.layout.sheet.x;
        self.shot.aside.retarget(if right { away } else { -away }, Instant::now());
        self.events_dirty = true;
        self.queue_redraw_all();
    }

    /// Gone at once (another picture is about to be taken, the panel is dark).
    pub fn shot_gone(&mut self) {
        if self.shot.card.is_some() {
            self.shot_close(false);
        }
        self.shot.flash = None;
        if self.shot.shown.take().is_some() {
            self.queue_redraw_all();
        }
    }

    /// The picture is in its file, or is not.
    pub(crate) fn shot_written(&mut self, path: &Path, ok: bool) {
        if !ok && self.shot.card.as_ref().is_some_and(|c| c.path == path) {
            self.shot_close(false);
        }
    }

    fn shot_act(&mut self, what: Do, by_pen: bool) {
        info!(?what, "the screenshot's card");
        self.feel("tap");
        match what {
            Do::Close => self.shot_close(false),
            Do::Delete => {
                if let Some(path) = self.shot.card.as_ref().map(|c| c.path.clone()) {
                    self.annotate_bin(path);
                }
                self.shot_close(false);
            }
            Do::Annotate => {
                let Some(card) = self.shot.card.take() else {
                    return;
                };
                self.shot_gone();
                // the keyboard, the shade and what else is there are on the picture, not over it
                self.annotate_open(card.shots, card.across, Some(card.path), by_pen);
            }
        }
    }

    // -- fingers ---------------------------------------------------------------------------------

    fn shot_local(&self, output: &str, at: Point<f64, Logical>) -> Option<(f64, f64)> {
        let g = self.output_by_name(output).and_then(|o| self.space.output_geometry(&o))?;
        Some((at.x - g.loc.x as f64, at.y - g.loc.y as f64))
    }

    /// Whether the card is at `at` (global) on `output`.
    pub fn shot_takes(&self, output: &str, at: Point<f64, Logical>) -> bool {
        let Some(card) = self.shot.card.as_ref().filter(|c| c.output == output) else {
            return false;
        };
        self.shot_local(output, at).is_some_and(|(x, y)| card.layout.sheet.contains(x, y))
    }

    pub fn shot_touch_down(&mut self, slot: u32, output: &str, at: Point<f64, Logical>) -> bool {
        if !self.shot_takes(output, at) {
            return false;
        }
        let Some((x, y)) = self.shot_local(output, at) else {
            return false;
        };
        self.touch_slots.insert(slot, crate::state::TouchSlot::held(output, at, 0));
        if let Some(card) = self.shot.card.as_mut().filter(|c| c.finger.is_none()) {
            card.finger = Some(Finger { slot, from: (x, y), does: card.layout.hit(x, y), moved: false });
        }
        self.queue_redraw_all();
        true
    }

    /// Whether this finger is the card's.
    pub fn shot_touching(&self, slot: u32) -> bool {
        self.shot.card.as_ref().and_then(|c| c.finger).is_some_and(|f| f.slot == slot)
    }

    pub fn shot_touch_motion(&mut self, slot: u32, at: Point<f64, Logical>) {
        let Some(output) =
            self.shot.card.as_ref().filter(|_| self.shot_touching(slot)).map(|c| c.output.clone())
        else {
            return;
        };
        let Some((x, y)) = self.shot_local(&output, at) else {
            return;
        };
        let Some(card) = self.shot.card.as_mut() else {
            return;
        };
        let Some(finger) = card.finger.as_mut() else {
            return;
        };
        let (dx, dy) = (x - finger.from.0, y - finger.from.1);
        if !finger.moved && dx.abs().max(dy.abs()) < SLOP {
            return;
        }
        finger.moved = true;
        finger.does = None;
        self.shot.aside.set(dx, Instant::now());
        self.queue_redraw_all();
    }

    pub fn shot_touch_up(&mut self, slot: u32) -> bool {
        if !self.shot_touching(slot) {
            return false;
        }
        self.touch_slots.remove(&slot);
        let Some(finger) = self.shot.card.as_mut().and_then(|c| c.finger.take()) else {
            return true;
        };
        if let Some(what) = finger.does {
            self.shot_act(what, slot == crate::tablet::PEN_TOUCH_SLOT);
            return true;
        }
        let now = Instant::now();
        let by = self.shot.aside.value(now);
        if finger.moved && by.abs() > ASIDE {
            self.shot_close(by > 0.0);
            return true;
        }
        self.shot.aside.retarget(0.0, now);
        self.shot_wait();
        self.queue_redraw_all();
        true
    }

    pub fn shot_touch_cancel(&mut self) {
        if let Some(finger) = self.shot.card.as_mut().and_then(|c| c.finger.take()) {
            self.touch_slots.remove(&finger.slot);
            self.shot.aside.retarget(0.0, Instant::now());
            self.shot_wait();
            self.queue_redraw_all();
        }
    }

    // -- frames ----------------------------------------------------------------------------------

    /// Bring what is drawn up to date (each turn of the loop).
    pub fn shot_update(&mut self) {
        let now = Instant::now();
        if self.shot.flash.as_ref().is_some_and(|(_, at)| now - *at >= FLASH) {
            self.shot.flash = None;
            self.queue_redraw_all();
        }
        let Some(card) = self.shot.card.as_ref() else {
            if self.shot.shown.is_some() && self.shot.aside.done(now) {
                self.shot.shown = None;
                self.queue_redraw_all();
            }
            return;
        };
        let (output, thumb) = (card.output.clone(), card.thumb);
        let place = self.shot_layout(&output, thumb);
        let Some(layout) = place.filter(|_| !self.lock.locked && self.ambient.is_none()) else {
            self.shot_gone();
            return;
        };
        let scale = self.output_by_name(&output).map_or(1.0, |o| o.current_scale().fractional_scale());
        let icons = Wanted::new(ICON, scale);
        let Some(card) = self.shot.card.as_mut() else {
            return;
        };
        card.layout = layout;
        let pressed = card.finger.and_then(|f| f.does);
        let items = view(&layout, &card.picture, pressed, &crate::look::palette(), &icons);
        self.shot.painter.make(icons);
        let new = Some((output, layout.sheet.w + layout.sheet.x, items));
        if self.shot.shown != new {
            self.shot.shown = new;
            self.queue_redraw_all();
        }
    }

    /// Whether the next frame draws again: the flash, or the card coming, going or pushed back.
    pub fn shot_animating(&self) -> bool {
        self.shot.flash.is_some() || (self.shot.shown.is_some() && !self.shot.aside.done(Instant::now()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIDE: (f64, f64) = (538.0, 757.0);
    const STACKED: (f64, f64) = (757.0, 538.0);

    #[test]
    fn it_floats_at_the_left_above_the_taskbar_and_the_keyboard() {
        let strip = crate::taskbar::THICK;
        let thumb = thumb_size((2688, 1892));
        let l = layout(SIDE, Edge::Bottom, strip, 0.0, thumb);
        assert_eq!(l.sheet.x, GAP);
        assert_eq!(l.sheet.y + l.sheet.h, SIDE.1 - strip - GAP);
        // the keyboard up: over it, not on its keys
        let keys = layout(SIDE, Edge::Bottom, strip, 330.0, thumb);
        assert_eq!(keys.sheet.y + keys.sheet.h, SIDE.1 - 330.0 - GAP);
        // stacked the strip is down the right side: nothing under the card
        let l = layout(STACKED, Edge::Right, strip, 0.0, thumb);
        assert_eq!((l.sheet.x, l.sheet.y + l.sheet.h), (GAP, STACKED.1 - GAP));
        // ... turned the other way it is at the left
        assert_eq!(layout(STACKED, Edge::Left, strip, 0.0, thumb).sheet.x, strip + GAP);
    }

    #[test]
    fn every_part_is_on_the_card_and_apart_from_the_others() {
        for size in [(1344, 1892), (2688, 1892), (1892, 1344), (1892, 2688)] {
            for panel in [SIDE, STACKED] {
                let thumb = thumb_size(size);
                assert!(thumb.0 <= THUMB.0 && thumb.1 <= THUMB.1, "{size:?}");
                let l = layout(panel, Edge::Bottom, 64.0, 0.0, thumb);
                let parts = [l.thumb, l.title, l.close, l.annotate, l.delete];
                let sheet = l.sheet;
                assert!(sheet.x + sheet.w <= panel.0 - GAP, "{size:?} on {panel:?}");
                for (i, a) in parts.iter().enumerate() {
                    assert!(sheet.contains_rect(*a), "{i} of {size:?}");
                    for b in &parts[i + 1..] {
                        let apart =
                            a.x + a.w <= b.x || b.x + b.w <= a.x || a.y + a.h <= b.y || b.y + b.h <= a.y;
                        assert!(apart, "{a:?} {b:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_tap_does_what_is_under_it() {
        let l = layout(SIDE, Edge::Bottom, 64.0, 0.0, thumb_size((2688, 1892)));
        let hit = |r: Rect| l.hit(r.center().0, r.center().1);
        assert_eq!(hit(l.annotate), Some(Do::Annotate));
        assert_eq!(hit(l.thumb), Some(Do::Annotate), "the picture itself, as on Android");
        assert_eq!(hit(l.delete), Some(Do::Delete));
        assert_eq!(hit(l.close), Some(Do::Close));
        assert_eq!(hit(l.title), None);
        // between the two buttons: neither, and never the bin by a hair
        assert_eq!(l.hit(l.delete.center().0, l.delete.y - 3.0), None);
    }

    #[test]
    fn everything_drawn_is_on_the_card() {
        let l = layout(STACKED, Edge::Right, 64.0, 0.0, thumb_size((1892, 2688)));
        for p in [Palette::AFFLUENT, Palette::AFFLUENT_DARK] {
            let mut items = view(&l, "shot/1", Some(Do::Annotate), &p, &Wanted::new(ICON, 2.5));
            for i in &mut items {
                assert!(l.sheet.contains_rect(*i.rect_mut()), "{i:?}");
            }
            let words: Vec<_> = items
                .iter()
                .filter_map(|i| if let Item::Label { text, .. } = i { Some(text.as_str()) } else { None })
                .collect();
            assert_eq!(words, ["Screenshot", "Annotate", "Delete"]);
        }
    }

    #[test]
    fn the_small_picture_is_both_panels_with_round_corners() {
        let (red, green) = ([200, 0, 0, 255].repeat(40 * 60), [0, 200, 0, 255].repeat(40 * 60));
        let parts = [((40, 60), red.as_slice()), ((40, 60), green.as_slice())];
        let px = thumbnail(&parts, true, (16, 12), 3.0);
        assert_eq!(px.len(), 16 * 12 * 4);
        let at = |x: usize, y: usize| <[u8; 4]>::try_from(&px[(y * 16 + x) * 4..][..4]).unwrap();
        assert_eq!(at(4, 6), [0, 0, 200, 255], "BGRA: the red one at the left");
        assert_eq!(at(12, 6), [0, 200, 0, 255]);
        assert!(at(0, 0)[3] < 60, "a corner");
        assert_eq!(at(8, 0)[3], 255, "an edge");
        // one above the other
        let px = thumbnail(&parts, false, (8, 24), 0.0);
        let at = |x: usize, y: usize| <[u8; 4]>::try_from(&px[(y * 8 + x) * 4..][..4]).unwrap();
        assert_eq!((at(4, 3)[2], at(4, 20)[1]), (200, 200));
    }

    #[test]
    fn the_flash_fades_and_ends() {
        assert!((flash(Duration::ZERO) as f64 - FLASH_ALPHA).abs() < 1e-6);
        assert!(flash(FLASH / 2) < flash(FLASH / 4));
        assert_eq!(flash(FLASH), 0.0);
        assert_eq!(flash(FLASH * 3), 0.0);
    }
}
