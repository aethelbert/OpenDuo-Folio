//! Where Folio's on-screen keyboard goes, in which mode, and how its handles
//! change it (pure).
//!
//! - **Full**: along the bottom of the screen typed on, ten keys across
//!   (stacked: the lower screen, the whole of it at first).
//! - **Split**: where two thumbs have room, the Samesung Universe Fold's split
//!   ([`crate::fkmodel::split_rows`]): on a wide screen (one screen on its
//!   side, the lower of stacked screens) one keyboard across the width, its
//!   two blocks against the left and right edges, its background between
//!   them; side by side the keyboard spans both screens as on the Fold's
//!   inner screen, the left block against the left screen's left edge, the
//!   right block against the right screen's right edge, the hinge between.
//! - **Float**: a compact keyboard over the app, moved by its grab bar and
//!   toolbar, sized from its corner.
//! - **Resize** (Full, Split): the top edge sets the height, the bottom edge
//!   lifts it off the bottom, the left and right edges pull it in, Split's
//!   inner edges set the blocks' width; a finger between the edges moves the
//!   whole keyboard. **Move**: that alone: a docked keyboard goes up and
//!   sideways keeping its size; a floating one anywhere.
//!
//! Side by side a keyboard on one screen keeps to that screen's outer edge,
//! the left one's left and the right one's right ([`as_on`]); stacked it
//! covers the whole lower screen, its keys as high as they were made (the
//! owner, 2026-12-13, both).
//!
//! Docked at the bottom it keeps a strip under its keys for the handle (the
//! swipe-up cue), as the Fold does. The mode is kept for each way the phone
//! is held, and each type's adjustments and rows there apart from the other
//! types' ([`Settings`], `~/.config/duo-folio/keyboard.json`).

use serde::{Deserialize, Serialize};

/// The keyboard's mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    /// Along the bottom, ten keys across.
    Full,
    /// Two blocks for two thumbs.
    Split,
    /// Compact, over the app.
    Float,
}

/// How the phone is held.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Context {
    /// One screen upright.
    Tall,
    /// One screen on its side.
    Wide,
    /// Two screens side by side.
    Book,
    /// Two screens one above the other.
    Stacked,
}

/// A screen (output-global logical px).
#[derive(Debug, Clone, PartialEq)]
pub struct Panel {
    /// Its output's name.
    pub name: String,
    /// Where.
    pub x: f64,
    /// Where.
    pub y: f64,
    /// How big.
    pub w: f64,
    /// How big.
    pub h: f64,
}

/// The least height (share of the screen's).
pub const MIN_HEIGHT: f64 = 0.22;
/// ... and in px: with every row on (numbers or F-keys, the Linux row) a key is still one a
/// finger hits, not a sliver.
pub const MIN_KEYS_H: f64 = 200.0;
/// Full keeps at least this share of the width.
pub const MIN_WIDTH_SHARE: f64 = 0.45;
/// The bottom edge lifts it at most this share of the screen.
pub const MAX_LIFT: f64 = 0.5;
/// A floating keyboard's least width (px).
pub const FLOAT_MIN_W: f64 = 260.0;
/// A floating keyboard's keys: this high for its width.
pub const FLOAT_ASPECT: f64 = 0.62;
/// A floating keyboard's grab bar under its keys (px).
pub const GRAB_H: f64 = 22.0;
/// A new floating keyboard's distance from the bottom (px).
pub const FLOAT_GAP: f64 = 24.0;
/// ... and side by side from the screen's outer edge.
pub const FLOAT_EDGE: f64 = 12.0;
/// The strip under a keyboard docked at the bottom (px): the swipe from the
/// edge starts there. Where Folio's taskbar shows, the strip is the taskbar's
/// depth and the keyboard sits above it ([`surfaces_clear`]).
pub const NAV_H: f64 = 14.0;

/// The adjustments of one type of keyboard, the phone held one way (side by side a keyboard on one
/// screen's as on the left one: [`as_on`]).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tweak {
    /// Share of the screen's height.
    pub height: f64,
    /// Lifted off the bottom (px).
    pub bottom: f64,
    /// Pulled in from the left (px).
    pub left: f64,
    /// Pulled in from the right (px).
    pub right: f64,
    /// Split: a block's share of the width (of the screen side by side).
    pub half: f64,
    /// Float: where (px, the screen's own; negative: low in the middle).
    pub fx: f64,
    /// Float: where.
    pub fy: f64,
    /// Float: how wide (0: the default).
    pub fw: f64,
    /// Its number row, where its menu set it (none: as [`Settings::numbers`]).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub numbers: Option<bool>,
    /// Its Linux row (none: as [`Settings::ctrl_row`]).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ctrl_row: Option<bool>,
}

impl Default for Tweak {
    fn default() -> Self {
        Tweak {
            height: 0.42,
            bottom: 0.0,
            left: 0.0,
            right: 0.0,
            half: 0.36,
            fx: -1.0,
            fy: -1.0,
            fw: 0.0,
            numbers: None,
            ctrl_row: None,
        }
    }
}

/// Whether `output` is the right one of two screens side by side.
pub fn on_right(panels: &[Panel], output: &str) -> bool {
    context(panels) == Context::Book
        && panels.iter().take(2).max_by(|a, b| a.x.total_cmp(&b.x)).is_some_and(|p| p.name == output)
}

/// The adjustments `t` as they are on this screen, `pw` wide, the right one of two side by side or
/// not (`right`): a keyboard on one screen is the same on the other, the other way round, so it
/// keeps to the outer edge. Its own inverse (a change on the right screen goes back through it).
pub fn as_on(t: &Tweak, ctx: Context, mode: Mode, right: bool, pw: f64) -> Tweak {
    let mut n = *t;
    if ctx != Context::Book || mode == Mode::Split {
        return n;
    }
    if right {
        (n.left, n.right) = (t.right, t.left);
        if t.fx >= 0.0 {
            n.fx = pw - float_size(t, pw).0 - t.fx;
        }
    }
    if mode == Mode::Float && t.fx < 0.0 {
        n.fx = if right { pw - float_size(t, pw).0 - FLOAT_EDGE } else { FLOAT_EDGE };
    }
    n
}

/// How the phone is held, from its lit panels.
pub fn context(panels: &[Panel]) -> Context {
    match panels {
        [a, b, ..] => {
            if (b.y - a.y).abs() > (b.x - a.x).abs() {
                Context::Stacked
            } else {
                Context::Book
            }
        }
        [one] if one.w > one.h => Context::Wide,
        _ => Context::Tall,
    }
}

/// The modes offered: no Split on one upright screen.
pub fn modes(ctx: Context) -> Vec<Mode> {
    if ctx == Context::Tall {
        vec![Mode::Full, Mode::Float]
    } else {
        vec![Mode::Full, Mode::Split, Mode::Float]
    }
}

/// The adjustments a way of holding starts with: stacked the whole lower
/// screen (the owner's), a block a third of a wide screen, three quarters of
/// a screen side by side (the Fold's proportions).
pub fn default_tweak(ctx: Context) -> Tweak {
    let base = Tweak::default();
    match ctx {
        Context::Stacked => Tweak { height: 1.0, ..base },
        Context::Wide => Tweak { height: 0.62, ..base },
        Context::Book => Tweak { height: 0.42, half: 0.74, ..base },
        Context::Tall => base,
    }
}

fn half_range(ctx: Context) -> (f64, f64) {
    if ctx == Context::Book {
        (0.5, 1.0)
    } else {
        (0.25, 0.48)
    }
}

fn clamp(v: f64, lo: f64, hi: f64) -> f64 {
    v.max(lo).min(hi.max(lo))
}

/// Which part of the keyboard a surface is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    /// The whole keyboard, ten keys across.
    All,
    /// Both blocks, at its two ends.
    Split,
    /// The left block (side by side: the left screen's part).
    Left,
    /// The right block.
    Right,
}

/// The keyboard, or its part on one screen (the screen's own logical px).
#[derive(Debug, Clone, PartialEq)]
pub struct Surface {
    /// The screen.
    pub output: String,
    /// Where (screen-local).
    pub x: f64,
    /// Where.
    pub y: f64,
    /// How big.
    pub w: f64,
    /// How big.
    pub h: f64,
    /// Which part.
    pub part: Part,
    /// A split block's width.
    pub block_w: f64,
    /// Floating over the app.
    pub floating: bool,
    /// The handle's strip at the bottom of the background (0: none).
    pub nav: f64,
    /// The handle's strip down the background's left or right side (stacked: the absolute
    /// bottom is a side), (left, right); see-through, as `nav`.
    pub side_nav: (f64, f64),
    /// The keys' distance from the background's left and right edges.
    pub inset: (f64, f64),
    /// The keys lifted this far above the handle's strip.
    pub lift: f64,
    /// ... and this far below the background's top (stacked: it covers the whole screen).
    pub gap: f64,
    /// Its toolbar has the put-away button.
    pub hide: bool,
    /// Its toolbar has the menu.
    pub menu: bool,
}

/// A floating keyboard's size on a screen `panel_w` wide.
pub fn float_size(t: &Tweak, panel_w: f64) -> (f64, f64) {
    let w = if t.fw > 0.0 { t.fw } else { (panel_w * 0.9).min(380.0) };
    let w = clamp(w, FLOAT_MIN_W.min(panel_w), panel_w);
    (w, (w * FLOAT_ASPECT).round() + crate::fkmodel::BAR_H + GRAB_H)
}

/// The least height on a screen `panel_h` high (share of it).
fn least(panel_h: f64) -> f64 {
    MIN_HEIGHT.max(MIN_KEYS_H / panel_h).min(1.0)
}

fn height(t: &Tweak, panel_h: f64, bottom: f64) -> f64 {
    (panel_h * clamp(t.height, least(panel_h), 1.0)).round().min(panel_h - bottom).max(1.0)
}

/// `t` with a floating keyboard where it goes on a screen `pw` x `ph`: all of it clear of the
/// strip `(edge, depth)` (Folio's taskbar covered its last rows), low in the middle at first.
pub fn floated(t: &Tweak, (pw, ph): (f64, f64), (edge, depth): (Nav, f64)) -> Tweak {
    let (left, right) = side_room(edge, depth);
    let bottom = if edge == Nav::Bottom { depth } else { 0.0 };
    let (room_w, room_h) = (pw - left - right, ph - bottom);
    let (w, h) = float_size(t, room_w);
    let x = if t.fx >= 0.0 { t.fx } else { left + ((room_w - w) / 2.0).round() };
    let y = if t.fy >= 0.0 { t.fy } else { room_h - h - FLOAT_GAP };
    Tweak {
        fx: clamp(x, left, left + room_w - w),
        fy: clamp(y, 0.0, room_h - h),
        fw: if t.fw > 0.0 { w } else { t.fw },
        ..*t
    }
}

/// The keyboard's surfaces over the lit `panels`, typing on `focus`, and the
/// room it takes at each screen's bottom (the apps shrink above it; stacked
/// none: the window typed in goes up instead).
#[cfg(test)]
pub fn surfaces(
    panels: &[Panel],
    focus: Option<&str>,
    mode: Mode,
    t: &Tweak,
) -> (Vec<Surface>, Vec<(String, f64)>) {
    surfaces_with(panels, focus, mode, t, |_| Nav::Bottom)
}

/// Where a screen's handle is (crate::handle), as far as the keyboard goes:
/// its strip is on that edge (the bottom; a side: room down that side so the
/// keys stay clear of the edge's swipe; none at the top).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Nav {
    /// At the bottom: the strip under the keys.
    Bottom,
    /// Down the left side.
    Left,
    /// Down the right side.
    Right,
    /// None at the keyboard's edges.
    None,
}

/// The strip `depth` deep down a side, (left, right).
fn side_room(nav: Nav, depth: f64) -> (f64, f64) {
    match nav {
        Nav::Left => (depth, 0.0),
        Nav::Right => (0.0, depth),
        Nav::Bottom | Nav::None => (0.0, 0.0),
    }
}

fn nav_room(nav: Nav, depth: f64, inset: (f64, f64)) -> (f64, (f64, f64)) {
    match nav {
        Nav::Bottom => (depth, inset),
        Nav::Left => (0.0, (inset.0 + depth, inset.1)),
        Nav::Right => (0.0, (inset.0, inset.1 + depth)),
        Nav::None => (0.0, inset),
    }
}

/// [`surfaces`], each screen's handle where `nav` says.
#[cfg(test)]
pub fn surfaces_with(
    panels: &[Panel],
    focus: Option<&str>,
    mode: Mode,
    t: &Tweak,
    nav_of: impl Fn(&str) -> Nav,
) -> (Vec<Surface>, Vec<(String, f64)>) {
    surfaces_clear(panels, focus, mode, t, |name| (nav_of(name), NAV_H))
}

/// [`surfaces`], each screen's strip where `nav_of` says and how deep: Folio's taskbar's depth
/// where it shows, so the keyboard sits above it (the owner, 2026-12-12: "The keyboard needs to
/// be above the dock in portrait and landscape views"), else [`NAV_H`].
pub fn surfaces_clear(
    panels: &[Panel],
    focus: Option<&str>,
    mode: Mode,
    t: &Tweak,
    nav_of: impl Fn(&str) -> (Nav, f64),
) -> (Vec<Surface>, Vec<(String, f64)>) {
    let Some(first) = panels.first() else {
        return (Vec::new(), Vec::new());
    };
    let ctx = context(panels);
    let mode = if modes(ctx).contains(&mode) { mode } else { Mode::Full };
    let two = &panels[..panels.len().min(2)];
    let here = match ctx {
        Context::Stacked => two.iter().max_by(|a, b| a.y.total_cmp(&b.y)).unwrap_or(first),
        Context::Book => two.iter().find(|p| Some(p.name.as_str()) == focus).unwrap_or(first),
        _ => first,
    };
    let room = |out: &[Surface]| {
        if ctx == Context::Stacked || mode == Mode::Float {
            Vec::new()
        } else {
            out.iter().map(|s| (s.output.clone(), here_h(panels, &s.output) - s.y)).collect()
        }
    };
    if mode == Mode::Float {
        let strip = nav_of(&here.name);
        let t = as_on(t, ctx, mode, on_right(panels, &here.name), here.w);
        let t = floated(&t, (here.w, here.h), strip);
        let (left, right) = side_room(strip.0, strip.1);
        let (w, h) = float_size(&t, here.w - left - right);
        let s = Surface {
            output: here.name.clone(),
            x: t.fx,
            y: t.fy,
            w,
            h,
            part: Part::All,
            block_w: 0.0,
            floating: true,
            nav: 0.0,
            side_nav: (0.0, 0.0),
            inset: (0.0, 0.0),
            lift: 0.0,
            gap: 0.0,
            hide: true,
            menu: true,
        };
        return (vec![s], Vec::new());
    }
    // The background always reaches the screen's bottom and sides; the lift
    // and the indents move the keys inside it (the app never shows under them).
    let lift = clamp(t.bottom.round(), 0.0, 10_000.0);
    let (lo, hi) = half_range(ctx);
    let out = if mode == Mode::Split && ctx == Context::Book {
        let mut pair = two.to_vec();
        pair.sort_by(|a, b| a.x.total_cmp(&b.x));
        pair.iter()
            .enumerate()
            .map(|(i, p)| {
                let left = i == 0;
                let inset = if left { (t.left.round(), 0.0) } else { (0.0, t.right.round()) };
                let (edge, depth) = nav_of(&p.name);
                let (nav, inset) = nav_room(edge, depth, inset);
                let side_nav = side_room(edge, depth);
                let content = height(t, p.h, nav + lift);
                let h = content + nav + lift;
                let room_w = p.w - inset.0 - inset.1;
                Surface {
                    output: p.name.clone(),
                    x: 0.0,
                    y: p.h - h,
                    w: p.w,
                    h,
                    part: if left { Part::Left } else { Part::Right },
                    block_w: (p.w * clamp(t.half, lo, hi)).round().min(room_w).max(40.0),
                    floating: false,
                    nav,
                    side_nav,
                    inset,
                    lift,
                    gap: 0.0,
                    hide: left,
                    menu: !left,
                }
            })
            .collect()
    } else {
        let (edge, depth) = nav_of(&here.name);
        let t = &as_on(t, ctx, mode, on_right(panels, &here.name), here.w);
        let (nav, inset) = nav_room(edge, depth, (t.left.round(), t.right.round()));
        let side_nav = side_room(edge, depth);
        let content = height(t, here.h, nav + lift);
        // stacked the screen is the keyboard's, whatever its keys leave of it
        let gap = if ctx == Context::Stacked { here.h - content - nav - lift } else { 0.0 };
        let h = content + nav + lift + gap;
        let room_w = (here.w - inset.0 - inset.1).max(1.0);
        let split = mode == Mode::Split;
        vec![Surface {
            output: here.name.clone(),
            x: 0.0,
            y: here.h - h,
            w: here.w,
            h,
            part: if split { Part::Split } else { Part::All },
            block_w: if split {
                (here.w * clamp(t.half, lo, hi)).round().min((room_w / 2.0).floor())
            } else {
                0.0
            },
            floating: false,
            nav,
            side_nav,
            inset,
            lift,
            gap,
            hide: true,
            menu: true,
        }]
    };
    let rooms = room(&out);
    (out, rooms)
}

fn here_h(panels: &[Panel], name: &str) -> f64 {
    panels.iter().find(|p| p.name == name).map(|p| p.h).unwrap_or(0.0)
}

/// `t` (as it is on this screen: [`as_on`]) after the handle `handle` was dragged by (dx, dy) (px,
/// down and right +), within limits, on a screen `panel` (w, h) held as `ctx`, the strip under the
/// keys `nav` high.
pub fn drag(
    t: &Tweak,
    ctx: Context,
    mode: Mode,
    handle: &str,
    (dx, dy): (f64, f64),
    (pw, ph): (f64, f64),
    nav: f64,
) -> Tweak {
    let mut n = *t;
    let room = pw * (1.0 - MIN_WIDTH_SHARE);
    let (lo, hi) = half_range(ctx);
    // how high its keys are now, and how far up they may go without getting smaller
    let keys = clamp(t.height, least(ph), 1.0).min((ph - nav - t.bottom) / ph);
    let up = (ph * (1.0 - keys) - nav).max(0.0);
    let stacked = ctx == Context::Stacked && mode != Mode::Float;
    match handle {
        // stacked the screen is all the keyboard's: its edges are a frame's, each on its own
        "top" if stacked => {
            n.height = clamp(keys - dy / ph, least(ph), (ph - nav - t.bottom) / ph);
        }
        "bottom" if stacked => {
            let top = t.bottom + keys * ph;
            n.bottom = clamp(t.bottom - dy, 0.0, top - least(ph) * ph);
            n.height = (top - n.bottom) / ph;
        }
        "top" => n.height = clamp((ph * t.height - dy) / ph, least(ph), 1.0),
        "bottom" => n.bottom = clamp(t.bottom - dy, 0.0, ph * MAX_LIFT),
        "left" => n.left = clamp(t.left + dx, 0.0, (room - t.right).max(0.0)),
        "right" => n.right = clamp(t.right - dx, 0.0, (room - t.left).max(0.0)),
        "inner-left" => n.half = clamp((pw * t.half + dx) / pw, lo, hi),
        "inner-right" => n.half = clamp((pw * t.half - dx) / pw, lo, hi),
        "move" if mode == Mode::Float => {
            let (w, h) = float_size(t, pw);
            let x = if t.fx >= 0.0 { t.fx } else { (pw - w) / 2.0 };
            let y = if t.fy >= 0.0 { t.fy } else { ph - h - FLOAT_GAP };
            n.fx = clamp(x + dx, 0.0, pw - w);
            n.fy = clamp(y + dy, 0.0, (ph - h).max(0.0));
        }
        "move" => {
            let shift = clamp(dx, -t.left, t.right);
            n.height = keys;
            n.bottom = clamp(t.bottom - dy, 0.0, if stacked { up } else { up.min(ph * MAX_LIFT) });
            n.left = t.left + shift;
            n.right = t.right - shift;
        }
        "corner" => {
            let (w, _) = float_size(t, pw);
            n.fw = clamp(w + dx, FLOAT_MIN_W.min(pw), pw);
        }
        _ => {}
    }
    n
}

/// One way of holding: its mode, and each mode's adjustments.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    /// The mode.
    pub mode: Mode,
    /// The adjustments made, by the mode they were made in.
    #[serde(default)]
    pub tweaks: std::collections::HashMap<Mode, Tweak>,
    /// Before version 3: one for every mode.
    #[serde(default, skip_serializing)]
    tweak: Option<Tweak>,
}

impl Entry {
    fn new(mode: Mode) -> Entry {
        Entry { mode, tweaks: Default::default(), tweak: None }
    }

    /// Version 2's one adjustment for every mode goes to the mode it was seen in, where the
    /// floating keyboard was to that one; what it was measured from has changed (2026-12-13): side
    /// by side the outer edge, stacked the whole screen.
    fn split_by_mode(&mut self, ctx: Context) {
        let Some(t) = self.tweak.take() else {
            return;
        };
        let d = default_tweak(ctx);
        let docked = match (ctx, self.mode) {
            (Context::Stacked, _) => Tweak { half: t.half, ..d },
            (Context::Book, Mode::Full) => Tweak { left: 0.0, right: t.left + t.right, ..t },
            // its blocks against the outer edges again (pulled in for another type, likely)
            (Context::Book, _) => Tweak { left: 0.0, right: 0.0, ..t },
            _ => t,
        };
        if self.mode != Mode::Float {
            let docked = Tweak { fx: d.fx, fy: d.fy, fw: d.fw, ..docked };
            self.tweaks.entry(self.mode).or_insert(docked);
        }
        let fx = if ctx == Context::Book { d.fx } else { t.fx };
        self.tweaks.entry(Mode::Float).or_insert(Tweak { fx, fy: t.fy, fw: t.fw, ..d });
    }
}

/// The mode and adjustments for each way of holding the phone, and the
/// number row.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    /// This file's version (3: adjustments for each mode; 2: the Fold's layout; 1,
    /// none: duo-folio's own keyboard, whose block widths meant something else).
    #[serde(default)]
    pub v: u32,
    /// The number row over the letters (the Settings app's; a type's own: [`Tweak::numbers`]).
    #[serde(default = "yes")]
    pub numbers: bool,
    /// The Linux row under the space bar (Esc, Ctrl, Super, Alt, Fn).
    #[serde(default = "yes")]
    pub ctrl_row: bool,
    /// Its look.
    #[serde(default)]
    pub theme: Theme,
    /// By way of holding.
    #[serde(default)]
    pub contexts: std::collections::HashMap<Context, Entry>,
}

/// A theme's starting point.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Preset {
    /// Folio's dark keys on OLED black (as before).
    #[default]
    Night,
    /// Light, the Journal's paper.
    Paper,
    /// See-through, over the blurred app (Folio's Affluent-like glass).
    Glass,
}

impl Preset {
    /// The next one (the menu's Theme chip cycles them).
    pub fn next(self) -> Preset {
        match self {
            Preset::Night => Preset::Paper,
            Preset::Paper => Preset::Glass,
            Preset::Glass => Preset::Night,
        }
    }
}

/// The keyboard's look: a preset, its colours changed where set, the blur.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Theme {
    /// The starting point.
    pub preset: Preset,
    /// The keys' colour, `#rrggbb` (none: the preset's).
    pub key: Option<String>,
    /// The accent (a pressed key, a mode in force), `#rrggbb`.
    pub accent: Option<String>,
    /// The keys' opacity, 0.3 .. 1.
    pub key_alpha: f64,
    /// What is behind the keyboard blurred under it.
    pub blur: bool,
    /// How much, 0 .. 1.
    pub blur_strength: f64,
    /// The background's opacity over the blur, 0 .. 1.
    pub tint: f64,
}

impl Default for Theme {
    fn default() -> Self {
        Theme {
            preset: Preset::Night,
            key: None,
            accent: None,
            key_alpha: 1.0,
            blur: false,
            blur_strength: 0.5,
            tint: 0.6,
        }
    }
}

/// A `#rrggbb` colour as straight RGB.
pub fn parse_colour(text: &str) -> Option<[f32; 3]> {
    let h = text.trim().strip_prefix('#')?;
    if h.len() != 6 {
        return None;
    }
    let v = u32::from_str_radix(h, 16).ok()?;
    Some([((v >> 16) & 0xff) as f32 / 255.0, ((v >> 8) & 0xff) as f32 / 255.0, (v & 0xff) as f32 / 255.0])
}

fn yes() -> bool {
    true
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            v: 3,
            numbers: true,
            ctrl_row: true,
            theme: Theme::default(),
            contexts: Default::default(),
        }
    }
}

impl Settings {
    /// From the file's text: a broken one is no harm (the defaults); an
    /// older one keeps its modes, heights and lifts.
    pub fn parse(text: &str) -> Settings {
        let Ok(mut s) = serde_json::from_str::<Settings>(text) else {
            return Settings::default();
        };
        for (ctx, e) in s.contexts.iter_mut() {
            if s.v < 2 {
                let d = default_tweak(*ctx);
                e.tweak = e.tweak.map(|t| Tweak { height: t.height, bottom: t.bottom, ..d });
            }
            e.split_by_mode(*ctx);
        }
        s.v = s.v.max(3);
        let t = &mut s.theme;
        t.key_alpha = clamp(t.key_alpha, 0.3, 1.0);
        t.blur_strength = clamp(t.blur_strength, 0.0, 1.0);
        t.tint = clamp(t.tint, 0.0, 1.0);
        for (ctx, e) in s.contexts.iter_mut() {
            if !modes(*ctx).contains(&e.mode) {
                e.mode = Mode::Full;
            }
        }
        s
    }

    /// The mode for `ctx`.
    pub fn mode(&self, ctx: Context) -> Mode {
        self.contexts.get(&ctx).map_or(Mode::Full, |e| e.mode)
    }

    /// The adjustments of the mode in force for `ctx`.
    pub fn tweak(&self, ctx: Context) -> Tweak {
        self.contexts
            .get(&ctx)
            .and_then(|e| e.tweaks.get(&e.mode).copied())
            .unwrap_or_else(|| default_tweak(ctx))
    }

    /// A mode for `ctx` (one it offers), with the adjustments it had.
    pub fn set_mode(&mut self, ctx: Context, mode: Mode) {
        if modes(ctx).contains(&mode) {
            self.entry(ctx).mode = mode;
        }
    }

    /// Adjustments for the mode in force for `ctx`, the other modes' left as they are.
    pub fn set_tweak(&mut self, ctx: Context, tweak: Tweak) {
        let e = self.entry(ctx);
        e.tweaks.insert(e.mode, tweak);
    }

    /// That mode's adjustments as they start.
    pub fn reset(&mut self, ctx: Context) {
        let e = self.entry(ctx);
        e.tweaks.remove(&e.mode);
    }

    /// Whether the mode in force for `ctx` has the number row.
    pub fn numbers(&self, ctx: Context) -> bool {
        self.tweak(ctx).numbers.unwrap_or(self.numbers)
    }

    /// The number row of the mode in force for `ctx`.
    pub fn set_numbers(&mut self, ctx: Context, on: bool) {
        self.set_tweak(ctx, Tweak { numbers: Some(on), ..self.tweak(ctx) });
    }

    /// Whether it has the Linux row.
    pub fn ctrl_row(&self, ctx: Context) -> bool {
        self.tweak(ctx).ctrl_row.unwrap_or(self.ctrl_row)
    }

    /// Its Linux row.
    pub fn set_ctrl_row(&mut self, ctx: Context, on: bool) {
        self.set_tweak(ctx, Tweak { ctrl_row: Some(on), ..self.tweak(ctx) });
    }

    fn entry(&mut self, ctx: Context) -> &mut Entry {
        self.contexts.entry(ctx).or_insert_with(|| Entry::new(Mode::Full))
    }
}

/// The settings file: `$XDG_CONFIG_HOME/duo-folio/keyboard.json`.
pub fn settings_path() -> Option<std::path::PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config")))?;
    Some(base.join("duo-folio/keyboard.json"))
}

/// When the settings file last changed (None: no file).
pub fn mtime() -> Option<std::time::SystemTime> {
    settings_path().and_then(|p| std::fs::metadata(p).ok()).and_then(|m| m.modified().ok())
}

/// The settings as kept (the defaults without a file).
pub fn load() -> Settings {
    settings_path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .map(|t| Settings::parse(&t))
        .unwrap_or_default()
}

/// Keep the settings (written whole, then renamed into place).
pub fn save(settings: &Settings) {
    let Some(path) = settings_path() else {
        return;
    };
    let Ok(text) = serde_json::to_string(settings) else {
        return;
    };
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let tmp = path.with_extension("json.tmp");
    if std::fs::write(&tmp, text).is_ok() {
        let _ = std::fs::rename(&tmp, &path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(name: &str, x: f64, y: f64, w: f64, h: f64) -> Panel {
        Panel { name: name.into(), x, y, w, h }
    }

    fn tall() -> Vec<Panel> {
        vec![p("DSI-1", 0.0, 0.0, 538.0, 757.0)]
    }
    fn wide() -> Vec<Panel> {
        vec![p("DSI-1", 0.0, 0.0, 757.0, 538.0)]
    }
    fn book() -> Vec<Panel> {
        vec![p("DSI-1", 0.0, 0.0, 538.0, 757.0), p("DSI-2", 564.0, 0.0, 538.0, 757.0)]
    }
    fn stacked() -> Vec<Panel> {
        vec![p("DSI-1", 0.0, 538.0, 757.0, 538.0), p("DSI-2", 0.0, 0.0, 757.0, 538.0)]
    }

    #[test]
    fn how_the_phone_is_held() {
        assert_eq!(context(&tall()), Context::Tall);
        assert_eq!(context(&wide()), Context::Wide);
        assert_eq!(context(&book()), Context::Book);
        assert_eq!(context(&stacked()), Context::Stacked);
        assert_eq!(modes(Context::Tall), vec![Mode::Full, Mode::Float]);
    }

    #[test]
    fn full_along_the_bottom_with_the_handle_strip() {
        let t = Tweak { height: 0.4, left: 10.0, right: 30.0, ..Tweak::default() };
        let (s, room) = surfaces(&tall(), Some("DSI-1"), Mode::Full, &t);
        assert_eq!(s.len(), 1);
        // the background across the whole screen, the keys indented inside it
        assert_eq!((s[0].x, s[0].w, s[0].inset), (0.0, 538.0, (10.0, 30.0)));
        assert_eq!(s[0].h, (757.0f64 * 0.4).round() + NAV_H);
        assert_eq!(s[0].y + s[0].h, 757.0);
        assert_eq!(s[0].nav, NAV_H);
        assert_eq!(room, vec![("DSI-1".to_string(), s[0].h)]);
        // lifted: the keys go up, the background still reaches the bottom
        let (s, room) = surfaces(&tall(), None, Mode::Full, &Tweak { bottom: 40.0, ..t });
        assert_eq!((s[0].lift, s[0].y + s[0].h), (40.0, 757.0));
        assert_eq!(room[0].1, s[0].h);
    }

    #[test]
    fn stacked_the_handle_strip_goes_down_the_right_side() {
        let t = default_tweak(Context::Stacked);
        let (s, _) = surfaces_with(&stacked(), Some("DSI-2"), Mode::Split, &t, |_| Nav::Right);
        assert_eq!((s[0].nav, s[0].inset), (0.0, (0.0, NAV_H)));
        assert_eq!(s[0].y + s[0].h, 538.0); // still to the bottom
    }

    #[test]
    fn the_keyboard_sits_above_the_taskbar_held_either_way() {
        // the owner, 2026-12-12: "The keyboard needs to be above the dock in portrait and
        // landscape views": the taskbar stays, the keyboard keeps clear of it
        use crate::taskbar::THICK;
        let t = default_tweak(Context::Stacked);
        // stacked: the taskbar down the right side (the absolute bottom); keys and ground stop short
        let (s, _) = surfaces_clear(&stacked(), Some("DSI-2"), Mode::Split, &t, |_| (Nav::Right, THICK));
        assert_eq!((s[0].nav, s[0].side_nav), (0.0, (0.0, THICK)));
        assert_eq!(s[0].inset.1, t.right.round() + THICK);
        assert_eq!(s[0].y + s[0].h, 538.0);
        // side by side: the taskbar along the bottom, the keys above it, the apps' room above both
        let t = default_tweak(Context::Book);
        let (s, room) = surfaces_clear(&book(), Some("DSI-1"), Mode::Full, &t, |_| (Nav::Bottom, THICK));
        assert_eq!(s[0].nav, THICK);
        assert_eq!(s[0].y + s[0].h, 757.0);
        assert_eq!(room, vec![("DSI-1".to_string(), s[0].h)]);
        // without the taskbar, the plain swipe strip
        let (s, _) = surfaces_with(&book(), Some("DSI-1"), Mode::Full, &t, |_| Nav::Bottom);
        assert_eq!(s[0].nav, NAV_H);
    }

    #[test]
    fn stacked_is_the_lower_screen_and_reserves_nothing() {
        let (s, room) = surfaces(&stacked(), Some("DSI-2"), Mode::Split, &default_tweak(Context::Stacked));
        assert_eq!((s[0].output.as_str(), s[0].part), ("DSI-1", Part::Split));
        assert!(room.is_empty());
    }

    #[test]
    fn a_wide_screen_splits_into_two_blocks_a_third_each() {
        let (s, room) = surfaces(&wide(), None, Mode::Split, &default_tweak(Context::Wide));
        let s = &s[0];
        assert_eq!((s.x, s.w, s.part), (0.0, 757.0, Part::Split));
        assert_eq!(s.y + s.h, 538.0);
        assert_eq!(s.block_w, (757.0f64 * 0.36).round());
        assert!(s.w - 2.0 * s.block_w > 200.0); // the background between them
        assert_eq!(room.len(), 1);
    }

    #[test]
    fn side_by_side_one_keyboard_over_both_screens_blocks_at_the_outer_edges() {
        let (s, room) = surfaces(&book(), Some("DSI-2"), Mode::Split, &default_tweak(Context::Book));
        let parts: Vec<_> = s.iter().map(|s| (s.output.as_str(), s.part, s.w)).collect();
        assert_eq!(parts, vec![("DSI-1", Part::Left, 538.0), ("DSI-2", Part::Right, 538.0)]);
        assert_eq!(s[0].block_w, (538.0f64 * 0.74).round());
        assert!(s[0].hide && !s[0].menu && s[1].menu);
        assert_eq!(room.len(), 2);
        let (s, _) = surfaces(&book(), Some("DSI-2"), Mode::Full, &default_tweak(Context::Book));
        assert_eq!(s[0].output, "DSI-2"); // Full: the screen typed on
    }

    #[test]
    fn side_by_side_it_keeps_to_the_outer_edge_of_the_screen_typed_on() {
        // the owner, 2026-12-13: "the keyboard should align to the left on the left screen and the
        // right on the right screen": made narrower on one screen, it is the same on the other,
        // the other way round
        let t = Tweak { left: 8.0, right: 150.0, ..default_tweak(Context::Book) };
        let on = |focus, mode, t: &Tweak| surfaces(&book(), Some(focus), mode, t).0.remove(0);
        assert_eq!(on("DSI-1", Mode::Full, &t).inset, (8.0, 150.0));
        assert_eq!(on("DSI-2", Mode::Full, &t).inset, (150.0, 8.0));
        // split over both screens it has no other way round
        let (s, _) = surfaces(&book(), Some("DSI-2"), Mode::Split, &t);
        assert_eq!((s[0].inset.0, s[1].inset.1), (8.0, 150.0));
        // floating: near the outer edge at first, and as far from it on either screen once moved
        let d = default_tweak(Context::Book);
        let (l, r) = (on("DSI-1", Mode::Float, &d), on("DSI-2", Mode::Float, &d));
        assert_eq!((l.x, r.x + r.w), (FLOAT_EDGE, 538.0 - FLOAT_EDGE));
        let moved = Tweak { fx: 60.0, fy: 90.0, fw: 300.0, ..d };
        assert_eq!(on("DSI-1", Mode::Float, &moved).x, 60.0);
        assert_eq!(on("DSI-2", Mode::Float, &moved).x, 538.0 - 300.0 - 60.0);
        // a change made on the right screen comes back as the left screen's
        let seen = as_on(&moved, Context::Book, Mode::Float, true, 538.0);
        assert_eq!(as_on(&seen, Context::Book, Mode::Float, true, 538.0), moved);
        // one screen, stacked: nothing to mirror
        assert_eq!(as_on(&t, Context::Stacked, Mode::Full, true, 757.0), t);
        assert!(on_right(&book(), "DSI-2") && !on_right(&book(), "DSI-1"));
        assert!(!on_right(&stacked(), "DSI-2") && !on_right(&tall(), "DSI-1"));
    }

    #[test]
    fn stacked_it_covers_the_whole_lower_screen_however_small_its_keys() {
        // the owner, 2026-12-13: "In portrait dual screen, keyboard should take up the entire
        // bottom display"
        for mode in [Mode::Full, Mode::Split] {
            for t in [
                default_tweak(Context::Stacked),
                Tweak { height: 0.5, bottom: 60.0, ..default_tweak(Context::Stacked) },
            ] {
                let (s, _) = surfaces(&stacked(), None, mode, &t);
                assert_eq!((s[0].y, s[0].h), (0.0, 538.0), "{mode:?} {t:?}");
                let keys = s[0].h - s[0].gap - s[0].lift - s[0].nav;
                assert!((keys - (538.0 * t.height).min(538.0 - s[0].nav)).abs() <= 1.0, "{mode:?} {t:?}");
            }
        }
        // anywhere else the app is above it
        assert_eq!(surfaces(&tall(), None, Mode::Full, &Tweak::default()).0[0].gap, 0.0);
    }

    #[test]
    fn floating_where_it_was_left() {
        let t = Tweak { fx: 40.0, fy: 100.0, fw: 360.0, ..Tweak::default() };
        let (s, room) = surfaces(&tall(), None, Mode::Float, &t);
        assert!(s[0].floating && room.is_empty());
        assert_eq!((s[0].x, s[0].y, s[0].w), (40.0, 100.0, 360.0));
        let (s, _) = surfaces(&tall(), None, Mode::Float, &Tweak { fx: 900.0, fy: -300.0, fw: 360.0, ..t });
        assert!(s[0].x + s[0].w <= 538.0 && s[0].y >= 0.0);
    }

    #[test]
    fn floating_it_stays_clear_of_the_taskbar() {
        use crate::taskbar::THICK;
        let t = default_tweak(Context::Book);
        let (s, _) = surfaces_clear(&book(), None, Mode::Float, &t, |_| (Nav::Bottom, THICK));
        assert_eq!(s[0].y + s[0].h, 757.0 - THICK - FLOAT_GAP);
        // dragged under it: kept where it shows, so the next drag starts there
        let far = Tweak { fx: 9999.0, fy: 9999.0, fw: 400.0, ..t };
        let kept = floated(&far, (757.0, 538.0), (Nav::Right, THICK));
        assert_eq!((kept.fx + 400.0, kept.fw), (757.0 - THICK, 400.0));
        let (s, _) = surfaces_clear(&stacked(), None, Mode::Float, &kept, |_| (Nav::Right, THICK));
        assert_eq!((s[0].x, s[0].y), (kept.fx, kept.fy));
        // the strip on the left: its place counts from the screen's edge all the same
        let (s, _) = surfaces_clear(&stacked(), None, Mode::Float, &t, |_| (Nav::Left, THICK));
        assert!(s[0].x >= THICK);
    }

    #[test]
    fn the_handles() {
        let t = Tweak::default();
        let c = Context::Tall;
        let n = drag(&t, c, Mode::Full, "top", (0.0, -100.0), (538.0, 757.0), 0.0);
        assert!((n.height - (757.0 * 0.42 + 100.0) / 757.0).abs() < 1e-9);
        assert_eq!(drag(&t, c, Mode::Full, "bottom", (0.0, -40.0), (538.0, 757.0), 0.0).bottom, 40.0);
        let n = drag(&Tweak { right: 40.0, ..t }, c, Mode::Full, "move", (25.0, -30.0), (538.0, 757.0), 0.0);
        assert_eq!((n.bottom, n.left, n.right), (30.0, 25.0, 15.0));
        let n = drag(&t, Context::Wide, Mode::Split, "inner-left", (75.7, 0.0), (757.0, 538.0), 0.0);
        assert!((n.half - 0.46).abs() < 1e-9);
        let n = drag(
            &Tweak { fx: 40.0, fy: 100.0, fw: 300.0, ..t },
            c,
            Mode::Float,
            "move",
            (10.0, 20.0),
            (538.0, 757.0),
            0.0,
        );
        assert_eq!((n.fx, n.fy), (50.0, 120.0));
        let low = |size: (f64, f64)| drag(&t, c, Mode::Full, "top", (0.0, 2000.0), size, 0.0).height;
        assert_eq!(low((538.0, 757.0)), MIN_KEYS_H / 757.0);
        assert_eq!(low((800.0, 1200.0)), MIN_HEIGHT);
    }

    #[test]
    fn moved_it_keeps_its_size() {
        let size = (757.0, 538.0);
        let c = Context::Stacked;
        let small = Tweak { height: 0.5, left: 100.0, right: 60.0, ..default_tweak(c) };
        let n = drag(&small, c, Mode::Full, "move", (30.0, -100.0), size, 0.0);
        assert_eq!((n.height, n.bottom, n.left, n.right), (0.5, 100.0, 130.0, 30.0));
        // up to the top, down to the bottom, side to side: never smaller, never off the screen
        let n = drag(&small, c, Mode::Full, "move", (-900.0, -900.0), size, 0.0);
        assert_eq!((n.height, n.bottom, n.left, n.right), (0.5, 269.0, 0.0, 160.0));
        let t = default_tweak(Context::Book);
        let n = drag(&t, Context::Book, Mode::Full, "move", (0.0, -900.0), (538.0, 757.0), 64.0);
        assert!(n.bottom + 64.0 + 757.0 * n.height <= 757.0 && n.height == t.height);
        // stacked its edges are a frame's: the bottom one leaves the top one where it is
        let n = drag(&default_tweak(c), c, Mode::Full, "bottom", (0.0, -100.0), size, 0.0);
        assert_eq!((n.bottom, (n.height * 538.0).round()), (100.0, 438.0));
        let n = drag(&n, c, Mode::Full, "top", (0.0, 50.0), size, 0.0);
        assert_eq!((n.bottom, (n.height * 538.0).round()), (100.0, 388.0));
    }

    #[test]
    fn each_type_keeps_its_own_adjustments() {
        // the owner, 2026-12-13: "Different keyboard types, split, single, etc. shouldn't impact
        // other keyboard layouts when customising"
        let c = Context::Wide;
        let mut s = Settings::default();
        s.set_tweak(c, Tweak { height: 0.5, ..default_tweak(c) });
        s.set_mode(c, Mode::Split);
        assert_eq!(s.tweak(c), default_tweak(c));
        s.set_tweak(c, Tweak { half: 0.3, ..default_tweak(c) });
        s.set_mode(c, Mode::Full);
        assert_eq!((s.tweak(c).height, s.tweak(c).half), (0.5, default_tweak(c).half));
        // kept so in the file, and set back one at a time
        let mut s = Settings::parse(&serde_json::to_string(&s).unwrap());
        s.reset(c);
        assert_eq!(s.tweak(c), default_tweak(c));
        s.set_mode(c, Mode::Split);
        assert_eq!(s.tweak(c).half, 0.3);
        // its rows too, the others' as the Settings app says
        s.set_numbers(c, false);
        assert!(!s.numbers(c) && s.ctrl_row(c) && s.numbers);
        s.set_mode(c, Mode::Full);
        s.set_ctrl_row(c, false);
        assert!(s.numbers(c) && !s.ctrl_row(c));
        let mut s = Settings::parse(&serde_json::to_string(&s).unwrap());
        assert!(!s.ctrl_row(c));
        s.reset(c);
        assert!(s.ctrl_row(c));
    }

    #[test]
    fn a_file_with_one_adjustment_for_every_type_gives_it_to_the_one_in_force() {
        let old = r#"{"v":2,"contexts":{
            "wide":{"mode":"split","tweak":{"height":0.5,"half":0.3,"fx":40.0,"fy":50.0,"fw":300.0}},
            "stacked":{"mode":"full","tweak":{"height":0.59,"left":50.0}},
            "book":{"mode":"full","tweak":{"height":0.5,"left":60.0,"right":40.0,"fx":99.0}}}}"#;
        let mut s = Settings::parse(old);
        assert_eq!(s.v, 3);
        assert_eq!((s.tweak(Context::Wide).height, s.tweak(Context::Wide).half), (0.5, 0.3));
        s.set_mode(Context::Wide, Mode::Full);
        assert_eq!(s.tweak(Context::Wide), default_tweak(Context::Wide));
        // where the floating one was is the floating one's
        s.set_mode(Context::Wide, Mode::Float);
        let f = s.tweak(Context::Wide);
        assert_eq!((f.fx, f.fy, f.fw, f.height), (40.0, 50.0, 300.0, default_tweak(Context::Wide).height));
        // stacked the whole lower screen again; side by side against the outer edge
        assert_eq!(s.tweak(Context::Stacked), default_tweak(Context::Stacked));
        let b = s.tweak(Context::Book);
        assert_eq!((b.height, b.left, b.right), (0.5, 0.0, 100.0));
        s.set_mode(Context::Book, Mode::Float);
        assert_eq!(s.tweak(Context::Book).fx, -1.0);
        let split = r#"{"v":2,"contexts":{"book":{"mode":"split","tweak":{"left":131.2,"half":0.7}}}}"#;
        let b = Settings::parse(split).tweak(Context::Book);
        assert_eq!((b.left, b.right, b.half), (0.0, 0.0, 0.7));
    }

    #[test]
    fn kept_and_an_old_file_keeps_its_modes_not_its_widths() {
        let mut s = Settings::default();
        assert!(s.numbers);
        s.set_mode(Context::Wide, Mode::Split);
        s.numbers = false;
        let again = Settings::parse(&serde_json::to_string(&s).unwrap());
        assert_eq!((again.mode(Context::Wide), again.numbers), (Mode::Split, false));
        let old = r#"{"contexts": {"stacked": {"mode": "split", "tweak": {"height": 0.59, "bottom": 0, "left": 0.0, "right": 0.0, "half": 0.45, "fx": -1.0, "fy": -1.0, "fw": 0.0}}}}"#;
        let s = Settings::parse(old);
        assert_eq!(s.mode(Context::Stacked), Mode::Split);
        assert_eq!(s.tweak(Context::Stacked), default_tweak(Context::Stacked));
        assert!(s.numbers);
        assert_eq!(Settings::parse("{nonsense"), Settings::default());
        let themed = r##"{"v":2,"theme":{"preset":"glass","key":"#336699","blur":true,"tint":7}}"##;
        let t = Settings::parse(themed).theme;
        assert_eq!((t.preset, t.blur, t.tint, t.key_alpha), (Preset::Glass, true, 1.0, 1.0));
        assert_eq!(parse_colour(t.key.as_deref().unwrap()), Some([0.2, 0.4, 0.6]));
        assert!(Settings::parse("{}").ctrl_row);
        let tall_split = r#"{"v":2,"contexts":{"tall":{"mode":"split","tweak":{}}}}"#;
        assert_eq!(Settings::parse(tall_split).mode(Context::Tall), Mode::Full);
    }
}
