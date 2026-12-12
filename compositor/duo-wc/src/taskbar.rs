//! Folio's taskbar (the owner, 2026-12-12: "The taskbar is a good idea we should retain" and
//! "apply this new design", the canvas's E): a strip along the device's absolute bottom, where
//! the handle was ([`crate::handle::absolute_bottom`]: the right edge of both panels stacked as
//! the owner holds them, the bottom of both side by side).
//!
//! - **The start panel** (the lower one stacked, the left one side by side, as held: the left)
//!   holds the app drawer's button and multitasking's at its outer end, then a divider.
//! - **The apps** (the favourites, the drawer's `dock.json` `pinned`, then whatever else runs,
//!   each with a line on its outer side while it runs, longer and in the accent while it has the
//!   keyboard) are one row along both strips, split as the canvas's 3 splits them (the owner,
//!   2026-12-12: "by default the dock should split the apps like we see in mockup 3 (but only 1
//!   app launcher icon). the states should be 6-0, 3-3 (or half) and 0-6"): half on each strip
//!   by default ([`Split`]); a finger along the strips moves them across with it, one at a time
//!   over the hinge, and they settle at the nearest of the three ([`along`], [`settle`]); a window
//!   opening on one panel while the other is free sends them all there ([`follow_split`]).
//! - **The end panel** holds the status at its far end (stacked the top, side by side the right):
//!   the network, the battery, the time and a dot while notifications wait. A tap brings the
//!   shade down.
//! - One panel holds both, the apps that fit between them.
//!
//! The strip is the paper glass of the interface's colours on the home screen and the app's
//! own colour beside an app (sampled as the handle's was, crate::tint), its glyphs dark or light
//! to read on it ([`crate::lineicons`]). A tap is a button's; a swipe in from the strip is still
//! the app drawer's (crate::input holds a finger there as at the edge); held still, multitasking.
//! Windows keep clear of it ([`THICK`]) and Folio's keyboard sits above it ([`nav_depth`]);
//! hidden locked, in multitasking and under a fullscreen window.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use smithay::backend::renderer::gles::GlesRenderer;
use smithay::reexports::calloop::timer::{TimeoutAction, Timer};
use smithay::utils::{Logical, Point};

use crate::gesture::Edge;
use crate::lineicons::Glyph;
use crate::look::{Palette, Rgb};
use crate::overview::Rect;
use crate::paint::Item;
use crate::render::Element;

/// How deep the strip is (logical px), kept clear of the windows: the canvas's 3 (the owner,
/// 2026-12-12: "increase the taskbar size. Make the taskbar like 3"), about a tenth of a panel.
pub const THICK: f64 = 64.0;
/// A button's or an app's length along the strip.
pub const SLOT: f64 = 52.0;
/// An app's icon.
pub const ICON: f64 = 34.0;
/// A glyph (the buttons', the status').
pub const GLYPH: f64 = 24.0;
/// The lit plate behind a button whose surface is open (the drawer, the shade).
pub const PLATE: f64 = 46.0;
/// The clusters keep this far from the strip's ends.
pub const MARGIN: f64 = 12.0;
/// The gap with a line between the buttons and the apps.
pub const DIVIDER: f64 = 13.0;
/// The status' length along a strip across the panel (bottom, top).
pub const STATUS_ACROSS: f64 = 140.0;
/// The status' length along a strip down the panel (a side).
pub const STATUS_DOWN: f64 = 116.0;
/// The time's text size.
pub const CLOCK_TEXT: f64 = 15.0;
/// How far along the strip a finger goes before it moves the apps (the Surface Duo's dock: "how
/// you can swipe the icons from one side to the other"); from there they follow it.
pub const SLIDE_MIN: f64 = 24.0;
/// How fast a finger leaves the strip (logical px a second along it) for the apps to go on to
/// the next rest the way it went, as Android's pages do, rather than back to the nearest.
pub const FLING_MIN: f64 = 350.0;
/// How the apps move to their rest. A unit is one app across, which moves a group of them a few
/// hundred pixels (the whole way over the hinge for one): they rest within a quarter pixel.
const MOVE: crate::spring::Params = crate::spring::Params { px: 500.0, ..crate::spring::Params::SNAPPY };
/// How far a finger may wander and still tap a button.
pub const TAP_SLOP: f64 = 16.0;

/// What a touch on the strip is on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Hit {
    /// The app drawer's button.
    Launcher,
    /// Multitasking's.
    Tasks,
    /// An app (its desktop ID).
    App(String),
    /// The status: the shade.
    Status,
}

/// What a panel's strip holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    /// The buttons and the apps.
    Start,
    /// The status.
    End,
    /// Both (one panel).
    Both,
}

/// Where the apps rest along the two strips: all on the start panel's (6-0), half on each
/// (3-3, the default: the canvas's 3), all on the end panel's (0-6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Split {
    /// All on the start panel's strip.
    Start,
    /// Half on each (the start keeps the one over).
    #[default]
    Half,
    /// All on the end panel's strip.
    End,
}

impl Split {
    /// How many of `n` apps it puts on the end panel's strip.
    pub fn on_end(self, n: usize) -> usize {
        match self {
            Split::Start => 0,
            Split::Half => n / 2,
            Split::End => n,
        }
    }
}

/// The two strips as one track along the device (logical px from the start panel's outer
/// end): the start strip, the hinge, the end strip.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Track {
    /// The start strip's length.
    pub start: f64,
    /// The hinge between the strips.
    pub gap: f64,
    /// The end strip's length.
    pub end: f64,
    /// The status' length on the end strip.
    pub status: f64,
}

impl Track {
    /// How many apps it holds: as many as fit on either strip alone (at either rest at the
    /// ends all of them are on one).
    pub fn holds(&self) -> usize {
        let on_start = (self.start - 2.0 * MARGIN - cluster_len(0) - DIVIDER) / SLOT;
        let on_end = (self.end - 3.0 * MARGIN - self.status) / SLOT;
        on_start.min(on_end).floor().max(0.0) as usize
    }
}

/// Where things are along a [`Track`] (from the start panel's outer end).
#[derive(Debug, Clone, PartialEq)]
pub struct Along {
    /// The app drawer's button's slot (multitasking's follows it).
    pub buttons: f64,
    /// The divider's gap, and how much of it shows.
    pub divider: (f64, f32),
    /// Each app's slot.
    pub apps: Vec<f64>,
}

/// The rest with `k` of `n` apps on the end strip: on each strip its apps centred where they fit
/// (the buttons with the start's apps, the end's apps clear of the status), in order along the
/// device.
fn rest(track: &Track, n: usize, k: usize) -> Along {
    let k = k.min(n);
    let m = n - k;
    let total = cluster_len(m);
    let d0 = ((track.start - total) / 2.0).clamp(MARGIN, (track.start - MARGIN - total).max(MARGIN));
    let mut apps: Vec<f64> = (0..m).map(|i| d0 + 2.0 * SLOT + DIVIDER + i as f64 * SLOT).collect();
    // the end strip from its hinge end, up to the status at its far end
    let hi = track.end - 2.0 * MARGIN - track.status;
    let total_end = k as f64 * SLOT;
    let e0 = ((track.end - total_end) / 2.0).clamp(MARGIN, (hi - total_end).max(MARGIN));
    let base = track.start + track.gap;
    apps.extend((0..k).map(|j| base + e0 + j as f64 * SLOT));
    Along { buttons: d0, divider: (d0 + 2.0 * SLOT, if m > 0 { 1.0 } else { 0.0 }), apps }
}

/// The rests' counts of apps on the end strip, in order along the device (each count once: with
/// one app, all on the start and half are the same).
fn anchors(n: usize) -> Vec<usize> {
    let mut all = [Split::Start, Split::Half, Split::End].map(|s| s.on_end(n)).to_vec();
    all.dedup();
    all
}

/// How far the apps going over between the rests with `a` and `b` (a < b) on the end strip travel
/// along the device (they move as one).
fn span(track: &Track, n: usize, a: usize, b: usize) -> f64 {
    let first = n - b;
    rest(track, n, b).apps[first] - rest(track, n, a).apps[first]
}

/// Where things are with `p` of `n` apps on the end strip: at a rest's count, that rest; between
/// two, each thing on its way from the one to the other (the apps going over cross the hinge
/// together, the others make room).
pub fn along(track: &Track, n: usize, p: f64) -> Along {
    let p = p.clamp(0.0, n as f64);
    let anchors = anchors(n);
    let Some(w) = anchors.windows(2).find(|w| p <= w[1] as f64) else {
        return rest(track, n, anchors.last().copied().unwrap_or(0));
    };
    let (a, b) = (rest(track, n, w[0]), rest(track, n, w[1]));
    let t = (p - w[0] as f64) / (w[1] - w[0]) as f64;
    let lerp = |x: f64, y: f64| x + (y - x) * t;
    Along {
        buttons: lerp(a.buttons, b.buttons),
        divider: (lerp(a.divider.0, b.divider.0), a.divider.1 + (b.divider.1 - a.divider.1) * t as f32),
        apps: a.apps.iter().zip(&b.apps).map(|(x, y)| lerp(*x, *y)).collect(),
    }
}

/// Where `p` (of `n` apps on the end strip) goes when a finger moves `travel` px along the device
/// (towards the end: positive): the apps going over move with it, one for one, on through a rest
/// into the next stretch, and stop at the ends.
pub fn advance(track: &Track, n: usize, p: f64, travel: f64) -> f64 {
    let anchors = anchors(n);
    let mut p = p.clamp(0.0, n as f64);
    let mut left = travel;
    while left.abs() > 1e-9 {
        let stretch = if left > 0.0 {
            anchors.windows(2).find(|w| p < w[1] as f64)
        } else {
            anchors.windows(2).rev().find(|w| p > w[0] as f64)
        };
        let Some(w) = stretch else {
            break;
        };
        let (a, b) = (w[0] as f64, w[1] as f64);
        // apps a pixel
        let rate = (b - a) / span(track, n, w[0], w[1]).max(1.0);
        let to = p + left * rate;
        if to > b {
            left -= (b - p) / rate;
            p = b;
        } else if to < a {
            left -= (a - p) / rate;
            p = a;
        } else {
            p = to;
            left = 0.0;
        }
    }
    p
}

/// What a strip shows where, each slot's start along the strip's own run (output-local: down a
/// side, across from the left; see [`strip`]).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Layout {
    /// The app drawer's button.
    pub launcher: Option<f64>,
    /// Multitasking's.
    pub tasks: Option<f64>,
    /// The divider's gap, and how much of it shows.
    pub divider: Option<(f64, f32)>,
    /// The apps: their index in the list, their slot.
    pub apps: Vec<(usize, f64)>,
    /// The status.
    pub status: Option<f64>,
}

/// Whether the strip along `edge` of a panel at `here` runs away from the other panel at
/// `other`: its run grows from the hinge to the panel's outer end.
pub fn runs_outward(edge: Edge, here: Rect, other: Rect) -> bool {
    let (hx, hy) = here.center();
    let (ox, oy) = other.center();
    let towards = if across(edge) { ox - hx } else { oy - hy };
    towards < 0.0
}

/// The two strips with `p` of `n` apps on the end one: (start, end). `outward`: whether each
/// strip's run goes away from the hinge ([`runs_outward`]). An app crossing the hinge is on both.
pub fn split_layouts(track: &Track, n: usize, p: f64, outward: (bool, bool)) -> (Layout, Layout) {
    let at = along(track, n, p);
    let on_start = |d: f64, len: f64| if outward.0 { track.start - d - len } else { d };
    let on_end = |d: f64, len: f64| {
        let e = d - track.start - track.gap;
        if outward.1 {
            e
        } else {
            track.end - e - len
        }
    };
    let mut start = Layout {
        launcher: Some(on_start(at.buttons, SLOT)),
        tasks: Some(on_start(at.buttons + SLOT, SLOT)),
        divider: (at.divider.1 > 0.0).then(|| (on_start(at.divider.0, DIVIDER), at.divider.1)),
        ..Layout::default()
    };
    let mut end = Layout {
        status: Some(if outward.1 { track.end - MARGIN - track.status } else { MARGIN }),
        ..Layout::default()
    };
    for (i, d) in at.apps.iter().enumerate() {
        if *d < track.start {
            start.apps.push((i, on_start(*d, SLOT)));
        }
        if *d + SLOT > track.start + track.gap {
            end.apps.push((i, on_end(*d, SLOT)));
        }
    }
    (start, end)
}

/// One panel's strip holding `part` with `n` apps: the buttons then the apps that fit, centred on
/// the strip, the status at its far end.
pub fn layout_one(edge: Edge, size: (f64, f64), part: Part, n: usize) -> Layout {
    let len = length(edge, size);
    let mut out = Layout::default();
    if holds_apps(part) {
        let (lo, hi) = match (part, across(edge)) {
            (Part::Both, true) => (MARGIN, status_at(edge, size) - MARGIN),
            (Part::Both, false) => (status_at(edge, size) + status_len(edge) + MARGIN, len - MARGIN),
            _ => (MARGIN, len - MARGIN),
        };
        let room = (hi - lo).max(0.0);
        let fit = ((room - cluster_len(0) - DIVIDER) / SLOT).floor().max(0.0) as usize;
        let shown = n.min(fit);
        let total = cluster_len(shown);
        // centred on the strip when it fits there, else in its room
        let mut a = ((len - total) / 2.0).clamp(lo, (hi - total).max(lo));
        out.launcher = Some(a);
        out.tasks = Some(a + SLOT);
        a += 2.0 * SLOT;
        if shown > 0 {
            out.divider = Some((a, 1.0));
            a += DIVIDER;
        }
        out.apps = (0..shown).map(|i| (i, a + i as f64 * SLOT)).collect();
    }
    if holds_status(part) {
        out.status = Some(status_at(edge, size));
    }
    out
}

/// Where the apps rest after a finger let them go with `p` of `n` on the end strip, leaving at
/// `speed` (px a second along the device, towards the end positive): flung ([`FLING_MIN`]), the
/// next rest the way it went; else the nearest.
pub fn settle(p: f64, n: usize, speed: f64) -> Split {
    let rests = [Split::Start, Split::Half, Split::End];
    let count = |s: &Split| s.on_end(n) as f64;
    let flung = if speed >= FLING_MIN {
        rests.iter().find(|s| count(s) > p + 1e-9)
    } else if speed <= -FLING_MIN {
        rests.iter().rev().find(|s| count(s) < p - 1e-9)
    } else {
        None
    };
    flung.copied().unwrap_or_else(|| {
        rests
            .into_iter()
            .min_by(|a, b| (count(a) - p).abs().total_cmp(&(count(b) - p).abs()))
            .unwrap_or_default()
    })
}

/// How far `delta` (global logical px) goes along the device from the start panel towards the
/// end one (negative: back); 0 with one panel.
pub fn towards_end(panels: &[(String, Rect)], delta: (f64, f64)) -> f64 {
    let roles = parts(panels);
    let rect = |part: Part| {
        let (name, _) = roles.iter().find(|(_, p)| *p == part)?;
        panels.iter().find(|(n, _)| n == name).map(|(_, r)| *r)
    };
    let (Some(s), Some(e)) = (rect(Part::Start), rect(Part::End)) else {
        return 0.0;
    };
    let ((sx, sy), (ex, ey)) = (s.center(), e.center());
    if (ex - sx).abs() > (ey - sy).abs() {
        delta.0 * (ex - sx).signum()
    } else {
        delta.1 * (ey - sy).signum()
    }
}

/// Where the apps go as the windows change (the Surface Duo's dock): a window opened on one panel
/// while the other is free sends them all to the free one; both panels free again, apps a window
/// moved (`by_window`) come back to half each. `had`, `has`: whether (start, end) had a window
/// and has one now. None: they stay.
pub fn follow_split(had: (bool, bool), has: (bool, bool), by_window: bool) -> Option<Split> {
    if follow(had.0, has.0, has.1) {
        return Some(Split::End);
    }
    if follow(had.1, has.1, has.0) {
        return Some(Split::Start);
    }
    (by_window && !has.0 && !has.1 && (had.0 || had.1)).then_some(Split::Half)
}

/// An app on the strip.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppItem {
    /// Its desktop ID.
    pub id: String,
    /// It has a window.
    pub running: bool,
    /// Its window has the keyboard.
    pub focused: bool,
}

/// How the phone is connected.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Link {
    /// Not at all (or not known).
    #[default]
    None,
    /// A Wi-Fi network joined.
    Wifi,
    /// The mobile network.
    Mobile,
}

/// What the status shows.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Status {
    /// The local time ("14:05").
    pub clock: String,
    /// The battery, percent.
    pub battery: Option<u32>,
    /// The connection.
    pub link: Link,
    /// Notifications wait.
    pub unread: bool,
    /// The app drawer is up (its button lit).
    pub drawer: bool,
    /// The shade is down (the status lit).
    pub shade: bool,
}

/// The strip's colours.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Look {
    /// Its ground.
    pub fill: Rgb,
    /// How opaque.
    pub alpha: f32,
    /// A hairline along its inner side (on the glass).
    pub hairline: Option<Rgb>,
    /// Glyphs and text.
    pub fg: Rgb,
    /// A running app's line, the divider.
    pub dim: Rgb,
    /// The focused app's line, the waiting dot.
    pub accent: Rgb,
}

/// The colours on the interface's glass (`tint` None: the home screen) or beside an app of
/// colour `tint`: dark glyphs on a light app, light ones on a dark one.
pub fn look(tint: Option<[u8; 3]>, p: &Palette) -> Look {
    match tint {
        None => Look {
            fill: p.surface,
            alpha: 0.94,
            hairline: Some(crate::look::mix(p.surface, p.text, 0.12)),
            fg: p.text,
            dim: p.muted,
            accent: p.accent,
        },
        Some([r, g, b]) => {
            let fill = [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0];
            let light = 0.299 * fill[0] + 0.587 * fill[1] + 0.114 * fill[2] > 0.55;
            let fg = if light { crate::look::rgb(0x141414) } else { crate::look::rgb(0xFFFFFF) };
            Look { fill, alpha: 1.0, hairline: None, fg, dim: crate::look::mix(fill, fg, 0.55), accent: fg }
        }
    }
}

/// Which part each panel's strip holds (`panels`: name, global rectangle): one panel both;
/// two, the start on the lower one stacked or the left one side by side, the end on the other.
pub fn parts(panels: &[(String, Rect)]) -> Vec<(String, Part)> {
    match panels {
        [] => Vec::new(),
        [(name, _)] => vec![(name.clone(), Part::Both)],
        [(a, ra), (b, rb), ..] => {
            let side_by_side = (ra.x - rb.x).abs() > (ra.y - rb.y).abs();
            let a_starts = if side_by_side { ra.x < rb.x } else { ra.y > rb.y };
            let (start, end) = if a_starts { (a, b) } else { (b, a) };
            vec![(start.clone(), Part::Start), (end.clone(), Part::End)]
        }
    }
}

/// Whether the apps leave their panel for the other one as the windows change (the Surface
/// Duo's dock, "the way the icons move when a window is opened"): a window opened under them
/// (`had`, `has`: their panel had one, has one now) while the other panel is free (`other_has`).
/// Put back by hand, or both panels taken, they stay.
pub fn follow(had: bool, has: bool, other_has: bool) -> bool {
    !had && has && !other_has
}

/// What a finger held on the strip is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Move {
    /// Not clear yet.
    Holding,
    /// In from the strip: the app drawer's swipe (as from the edge).
    Swipe,
    /// Along the strip: the apps move with the finger.
    Slide,
    /// Out past the edge: not the strip's.
    Release,
}

/// A finger down on the strip along `edge` at `start`, now at `at` (output-local or global, the
/// same for both): inwards is the drawer's swipe as from the edge, along is a slide.
pub fn classify(edge: Edge, start: (f64, f64), at: (f64, f64)) -> Move {
    let (dx, dy) = (at.0 - start.0, at.1 - start.1);
    let (inwards, along) = match edge {
        Edge::Bottom => (-dy, dx.abs()),
        Edge::Top => (dy, dx.abs()),
        Edge::Left => (dx, dy.abs()),
        Edge::Right => (-dx, dy.abs()),
    };
    if inwards < -crate::gesture::BACKWARDS_MAX {
        return Move::Release;
    }
    if inwards >= crate::gesture::SWIPE_MIN && inwards >= along * 1.5 {
        return Move::Swipe;
    }
    if along >= SLIDE_MIN && along >= inwards.max(0.0) * 1.5 {
        return Move::Slide;
    }
    Move::Holding
}

/// Whether a finger lifted at `at` after going down at `start` tapped (it stayed put).
pub fn is_tap(start: (f64, f64), at: (f64, f64)) -> bool {
    (at.0 - start.0).hypot(at.1 - start.1) <= TAP_SLOP
}

/// Whether a swipe in from the absolute bottom over a window carries the window (to the other
/// panel, onto the hinge to span, home): upright always (`sideways` false); held sideways
/// (stacked: crate::handle::bottom_opens_drawer) when it starts on the strip (`on_strip`), but
/// not from the launcher button (`from`), whose swipe always brings the drawer. The owner,
/// 2026-12-12: "I should be able to 'grab' windows by swiping from the dock area".
pub fn swipe_grabs(sideways: bool, on_strip: bool, from: Option<&Hit>) -> bool {
    !sideways || (on_strip && from != Some(&Hit::Launcher))
}

/// Whether the strip shows on a panel: not while something covers everything (`blocked`: locked,
/// multitasking, the glance), where no room is kept for it, or under a fullscreen window. Folio's
/// keyboard does not hide it: the keyboard sits above it ([`nav_depth`]).
pub fn strip_shows(blocked: bool, room: bool, fullscreen: bool) -> bool {
    !blocked && room && !fullscreen
}

/// How deep the strip Folio's keyboard leaves clear at its panel's absolute bottom is: the
/// strip's own depth where the strip shows (the keyboard above it, held either way), else the
/// keyboard's own swipe strip.
pub fn nav_depth(strip_here: bool) -> f64 {
    if strip_here {
        THICK
    } else {
        crate::fkplace::NAV_H
    }
}

/// Whether the strip runs across the panel (along its bottom or top).
fn across(edge: Edge) -> bool {
    matches!(edge, Edge::Bottom | Edge::Top)
}

/// The strip's length.
fn length(edge: Edge, size: (f64, f64)) -> f64 {
    if across(edge) {
        size.0
    } else {
        size.1
    }
}

/// The strip along `edge` of a panel of `size` (output-local).
pub fn strip(edge: Edge, size: (f64, f64)) -> Rect {
    run(edge, size, 0.0, length(edge, size))
}

/// The part of the strip from `a` to `a + len` along it (output-local).
fn run(edge: Edge, size: (f64, f64), a: f64, len: f64) -> Rect {
    let (w, h) = size;
    match edge {
        Edge::Bottom => Rect::new(a, h - THICK, len, THICK),
        Edge::Top => Rect::new(a, 0.0, len, THICK),
        Edge::Right => Rect::new(w - THICK, a, THICK, len),
        Edge::Left => Rect::new(0.0, a, THICK, len),
    }
}

/// A square of side `s` centred in `r`.
fn centred(r: Rect, s: f64) -> Rect {
    let (cx, cy) = r.center();
    Rect::new(cx - s / 2.0, cy - s / 2.0, s, s)
}

/// A running app's line on the outer side of its slot, `len` long.
fn indicator(edge: Edge, slot: Rect, len: f64) -> Rect {
    let (cx, cy) = slot.center();
    match edge {
        Edge::Bottom => Rect::new(cx - len / 2.0, slot.y + slot.h - 5.0, len, 3.0),
        Edge::Top => Rect::new(cx - len / 2.0, slot.y + 2.0, len, 3.0),
        Edge::Right => Rect::new(slot.x + slot.w - 5.0, cy - len / 2.0, 3.0, len),
        Edge::Left => Rect::new(slot.x + 2.0, cy - len / 2.0, 3.0, len),
    }
}

/// The status' length along a strip on `edge`.
fn status_len(edge: Edge) -> f64 {
    if across(edge) {
        STATUS_ACROSS
    } else {
        STATUS_DOWN
    }
}

/// The buttons' and `n` apps' length along the strip.
fn cluster_len(n: usize) -> f64 {
    2.0 * SLOT + if n > 0 { DIVIDER + n as f64 * SLOT } else { 0.0 }
}

/// Where the status goes along the strip: its far end (the right across, the top down a side).
fn status_at(edge: Edge, size: (f64, f64)) -> f64 {
    if across(edge) {
        length(edge, size) - MARGIN - status_len(edge)
    } else {
        MARGIN
    }
}

/// The glyphs a strip holding `part` draws with `status`.
pub fn glyphs(part: Part, status: &Status) -> Vec<Glyph> {
    let mut out = Vec::new();
    if holds_apps(part) {
        out.extend([Glyph::Launcher, Glyph::Tasks]);
    }
    if holds_status(part) {
        match status.link {
            Link::Wifi => out.push(Glyph::Wifi),
            Link::Mobile => out.push(Glyph::Signal),
            Link::None => {}
        }
        if let Some(p) = status.battery {
            out.push(battery_glyph(p));
        }
    }
    out
}

/// Whether a strip holding `part` has the buttons and the apps.
fn holds_apps(part: Part) -> bool {
    matches!(part, Part::Start | Part::Both)
}

/// Whether a strip holding `part` has the status.
fn holds_status(part: Part) -> bool {
    matches!(part, Part::End | Part::Both)
}

/// The battery's glyph, its level in tens (fewer pictures to keep).
pub fn battery_glyph(percent: u32) -> Glyph {
    Glyph::Battery(((percent.min(100) + 5) / 10 * 10) as u8)
}

/// The strip on a panel of `size` with its absolute bottom at `edge`, showing `layout` (with
/// `apps` the list its indices point into): what it draws (back to front) and where it takes
/// touches. `app_key` names an app's icon image, `glyph_key` a glyph's.
#[allow(clippy::too_many_arguments)] // the strip, what it holds, how it looks, its images
pub fn view(
    edge: Edge,
    size: (f64, f64),
    layout: &Layout,
    apps: &[AppItem],
    status: &Status,
    look: &Look,
    app_key: &dyn Fn(&str) -> String,
    glyph_key: &dyn Fn(Glyph) -> String,
) -> (Vec<Item>, Vec<(Rect, Hit)>) {
    let mut items = Vec::new();
    let mut hits = Vec::new();
    let s = strip(edge, size);
    items.push(Item::Box { rect: s, radius: 0.0, fill: look.fill, alpha: look.alpha, edge: None });
    if let Some(line) = look.hairline {
        let inner = match edge {
            Edge::Bottom => Rect::new(s.x, s.y, s.w, 1.0),
            Edge::Top => Rect::new(s.x, s.y + s.h - 1.0, s.w, 1.0),
            Edge::Right => Rect::new(s.x, s.y, 1.0, s.h),
            Edge::Left => Rect::new(s.x + s.w - 1.0, s.y, 1.0, s.h),
        };
        items.push(Item::Box { rect: inner, radius: 0.0, fill: line, alpha: 1.0, edge: None });
    }
    let len = length(edge, size);
    let image = |rect: Rect, key: String| Item::Image { rect, key };
    // the lit plate behind a button whose surface is open, as the canvas's 3 lights its buttons
    let plate_fill = crate::look::mix(look.fill, look.fg, 0.12);
    let plate = |slot: Rect, long: f64| {
        let (cx, cy) = slot.center();
        let rect = if across(edge) {
            Rect::new(cx - long / 2.0, cy - PLATE / 2.0, long, PLATE)
        } else {
            Rect::new(cx - PLATE / 2.0, cy - long / 2.0, PLATE, long)
        };
        Item::Box { rect, radius: 8.0, fill: plate_fill, alpha: 1.0, edge: None }
    };
    for (at, glyph, hit) in
        [(layout.launcher, Glyph::Launcher, Hit::Launcher), (layout.tasks, Glyph::Tasks, Hit::Tasks)]
    {
        let Some(a) = at else {
            continue;
        };
        let slot = run(edge, size, a, SLOT);
        if hit == Hit::Launcher && status.drawer {
            items.push(plate(slot, PLATE));
        }
        items.push(image(centred(slot, GLYPH), glyph_key(glyph)));
        hits.push((slot, hit));
    }
    if let Some((a, shows)) = layout.divider {
        let gap = run(edge, size, a, DIVIDER);
        let (cx, cy) = gap.center();
        let line = if across(edge) {
            Rect::new(cx - 0.5, cy - 11.0, 1.0, 22.0)
        } else {
            Rect::new(cx - 11.0, cy - 0.5, 22.0, 1.0)
        };
        items.push(Item::Box { rect: line, radius: 0.0, fill: look.dim, alpha: 0.5 * shows, edge: None });
    }
    for &(i, a) in &layout.apps {
        let Some(app) = apps.get(i) else {
            continue;
        };
        let slot = run(edge, size, a, SLOT);
        items.push(image(centred(slot, ICON), app_key(&app.id)));
        if app.running {
            let (long, colour) = if app.focused { (18.0, look.accent) } else { (8.0, look.dim) };
            items.push(Item::Box {
                rect: indicator(edge, slot, long),
                radius: 1.5,
                fill: colour,
                alpha: 1.0,
                edge: None,
            });
        }
        // taken where most of it shows (one crossing the hinge: on the side it is more on)
        let middle = a + SLOT / 2.0;
        if (0.0..=len).contains(&middle) {
            hits.push((slot, Hit::App(app.id.clone())));
        }
    }
    if let Some(at) = layout.status {
        let whole = run(edge, size, at, status_len(edge));
        if status.shade {
            items.push(plate(whole, status_len(edge) - 4.0));
        }
        hits.push((whole, Hit::Status));
        let link = match status.link {
            Link::Wifi => Some(Glyph::Wifi),
            Link::Mobile => Some(Glyph::Signal),
            Link::None => None,
        };
        let battery = status.battery.map(battery_glyph);
        // the pieces in order along the strip: (length, what)
        enum Piece {
            Glyph(Glyph),
            Clock,
            Dot,
        }
        let clock_len = if across(edge) { 48.0 } else { 22.0 };
        let mut pieces: Vec<(f64, Piece)> = Vec::new();
        if across(edge) {
            pieces.extend(link.map(|g| (GLYPH + 6.0, Piece::Glyph(g))));
            pieces.extend(battery.map(|g| (GLYPH + 10.0, Piece::Glyph(g))));
            pieces.push((clock_len + 8.0, Piece::Clock));
        } else {
            pieces.push((clock_len + 10.0, Piece::Clock));
            pieces.extend(battery.map(|g| (GLYPH + 8.0, Piece::Glyph(g))));
            pieces.extend(link.map(|g| (GLYPH + 8.0, Piece::Glyph(g))));
        }
        if status.unread {
            pieces.push((10.0, Piece::Dot));
        }
        let used: f64 = pieces.iter().map(|(l, _)| l).sum();
        // right-aligned across, from the top down a side (inside the lit plate's ends)
        let mut a = if across(edge) { at + status_len(edge) - used - 4.0 } else { at + 4.0 };
        for (step, piece) in pieces {
            match piece {
                Piece::Glyph(g) => {
                    let slot = run(edge, size, a, GLYPH);
                    items.push(image(centred(slot, GLYPH), glyph_key(g)));
                }
                Piece::Clock => {
                    let rect = run(edge, size, a, clock_len);
                    items.push(Item::Text {
                        rect,
                        text: status.clock.clone(),
                        size: CLOCK_TEXT,
                        colour: look.fg,
                    });
                }
                Piece::Dot => {
                    let rect = centred(run(edge, size, a, 8.0), 7.0);
                    items.push(Item::Box { rect, radius: 3.5, fill: look.accent, alpha: 1.0, edge: None });
                }
            }
            a += step;
        }
    }
    (items, hits)
}

/// The render elements of a strip's `items` on `output` at `scale`, front first.
pub fn elements(
    painter: &mut crate::paint::Painter,
    renderer: &mut GlesRenderer,
    output: &str,
    items: &[Item],
    scale: f64,
) -> Vec<Element> {
    if items.is_empty() {
        return Vec::new();
    }
    painter.elements(renderer, &format!("taskbar/{output}"), items, scale, None)
}

/// The taskbar's state between frames.
#[derive(Default)]
pub struct Bar {
    /// Where each output's strip took touches at its last frame (output-local).
    pub hits: HashMap<String, Vec<(Rect, Hit)>>,
    /// The time shown.
    pub clock: String,
    /// The clock's timer runs.
    pub ticking: bool,
    /// The drawer's settings and apps last looked at.
    pub refreshed: Option<Instant>,
    /// Where the apps rest along the two strips.
    pub split: Split,
    /// A window put them there (both panels free again, they come back to half each).
    pub by_window: bool,
    /// On their way to their rest: how many apps are on the end strip.
    pub moving: Option<crate::spring::Spring>,
    /// A finger moving them.
    pub drag: Option<Drag>,
    /// How many apps the two strips held at the last frame.
    pub count: usize,
    /// The two strips as one track at the last frame (None: one panel).
    pub track: Option<Track>,
    /// Which panels had a window when last looked at ([`follow_split`]).
    pub occupied: Vec<(String, bool)>,
}

/// A finger moving the apps along the strips.
#[derive(Debug, Clone)]
pub struct Drag {
    /// Its touch slot.
    pub slot: u32,
    /// The panel it is on.
    pub output: String,
    /// Where it was when it took the apps (global).
    pub start: (f64, f64),
    /// How many apps were on the end strip then.
    pub from: f64,
    /// And now.
    pub p: f64,
    /// When it last moved and how far along the device it had gone then.
    pub last: (Instant, f64),
    /// Its speed, px a second along the device towards the end.
    pub speed: f64,
}

/// A colour as bytes.
fn bytes(c: Rgb) -> [u8; 3] {
    c.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8)
}

impl crate::state::DuoWc {
    /// The panels the strip runs along (lit, in use): name, global rectangle.
    fn taskbar_panels(&self) -> Vec<(String, Rect)> {
        self.outputs
            .iter()
            .filter(|o| o.name().starts_with("DSI") && self.is_lit(&o.name()) && self.pose.in_use(&o.name()))
            .filter_map(|o| {
                let g = self.space.output_geometry(o)?;
                Some((o.name(), Rect::new(g.loc.x as f64, g.loc.y as f64, g.size.w as f64, g.size.h as f64)))
            })
            .collect()
    }

    /// Whether `output` keeps room for the strip (Folio the shell, a panel in use; Folio's
    /// keyboard sits above it): what the windows are kept clear of.
    pub fn taskbar_room(&self, output: &str) -> bool {
        self.folio_shell()
            && !self.laptop_on()
            && output.starts_with("DSI")
            && self.is_lit(output)
            && self.pose.in_use(output)
    }

    /// Whether the strip shows on `output` now.
    pub fn taskbar_shows(&self, output: &str) -> bool {
        let blocked =
            self.lock.locked || self.taskview.open || self.ambient.is_some() || self.handle_room(output) <= 0;
        if blocked {
            return false;
        }
        let fullscreen =
            self.output_by_name(output).is_some_and(|o| crate::render::fullscreen_in_front(&self.space, &o));
        strip_shows(blocked, self.taskbar_room(output), fullscreen)
    }

    /// Whether a window (not minimised) is on `output`, spanned ones on both.
    fn taskbar_window_on(&self, output: &str) -> bool {
        self.space.elements().any(|w| {
            !*crate::state::window_data(w).minimized.borrow()
                && match &*crate::state::window_data(w).placement.borrow() {
                    crate::state::Placement::Span => true,
                    crate::state::Placement::Output(o) => o == output,
                }
        })
    }

    /// The start and end panels with two panels in use: (start, end).
    fn taskbar_ends(panels: &[(String, Rect)]) -> Option<((String, Rect), (String, Rect))> {
        let roles = parts(panels);
        let find = |part: Part| {
            let (name, _) = roles.iter().find(|(_, p)| *p == part)?;
            panels.iter().find(|(n, _)| n == name).cloned()
        };
        Some((find(Part::Start)?, find(Part::End)?))
    }

    /// The apps follow the windows as the Surface Duo's dock did ([`follow_split`]).
    fn taskbar_follow(&mut self, panels: &[(String, Rect)]) {
        let occupied: Vec<(String, bool)> =
            panels.iter().map(|(n, _)| (n.clone(), self.taskbar_window_on(n))).collect();
        if occupied == self.taskbar.occupied {
            return;
        }
        if let Some(((start, _), (end, _))) = Self::taskbar_ends(panels) {
            let had = |n: &str| self.taskbar.occupied.iter().any(|(o, b)| o == n && *b);
            let has = |n: &str| occupied.iter().any(|(o, b)| o == n && *b);
            let to = follow_split((had(&start), had(&end)), (has(&start), has(&end)), self.taskbar.by_window);
            if let Some(to) = to.filter(|t| *t != self.taskbar.split && self.taskbar.drag.is_none()) {
                tracing::info!(?to, "taskbar: the apps make way for the windows");
                self.taskbar_move_to(to, 0.0, to != Split::Half);
            }
        }
        self.taskbar.occupied = occupied;
    }

    /// How many apps are on the end strip now (between two whole numbers while they move).
    fn taskbar_p(&self, now: Instant) -> f64 {
        let n = self.taskbar.count;
        let p = match (&self.taskbar.drag, self.taskbar.moving) {
            (Some(d), _) => d.p,
            (None, Some(s)) if !s.done(now) => s.value(now),
            _ => self.taskbar.split.on_end(n) as f64,
        };
        p.clamp(0.0, n as f64)
    }

    /// Whether the apps are on their way to their rest (another frame wanted).
    pub fn taskbar_animating(&self) -> bool {
        let now = Instant::now();
        self.taskbar.moving.is_some_and(|s| !s.done(now))
    }

    /// The apps to the rest `to` on a spring, from where they are (carried on at `speed`, px a
    /// second along the device towards the end).
    fn taskbar_move_to(&mut self, to: Split, speed: f64, by_window: bool) {
        let now = Instant::now();
        let from = self.taskbar_p(now);
        self.taskbar.drag = None;
        self.taskbar.split = to;
        self.taskbar.by_window = by_window;
        let n = self.taskbar.count;
        let target = to.on_end(n) as f64;
        // the finger's speed in apps a second, where they are
        const DT: f64 = 1.0 / 60.0;
        let velocity = self.taskbar.track.map_or(0.0, |t| (advance(&t, n, from, speed * DT) - from) / DT);
        self.taskbar.moving = Some(crate::spring::Spring::moving(from, velocity, target, now, MOVE));
        self.queue_redraw_all();
    }

    /// A finger on `output`'s strip went along it (from `at`, global): from now on the apps move
    /// with it ([`towards_end`], one app across per [`SLOT`]).
    pub fn taskbar_drag_start(&mut self, slot: u32, output: &str, at: Point<f64, Logical>) {
        if self.taskbar_panels().len() < 2 {
            return;
        }
        let now = Instant::now();
        let from = self.taskbar_p(now);
        self.taskbar.moving = None;
        self.taskbar.drag = Some(Drag {
            slot,
            output: output.to_owned(),
            start: (at.x, at.y),
            from,
            p: from,
            last: (now, 0.0),
            speed: 0.0,
        });
        tracing::info!(output, from, "taskbar: a finger moves the apps");
    }

    /// The panel a finger moving the apps is on, if `slot` is that finger.
    pub fn taskbar_drag_output(&self, slot: u32) -> Option<String> {
        self.taskbar.drag.as_ref().filter(|d| d.slot == slot).map(|d| d.output.clone())
    }

    /// The finger moving the apps is at `at` (global).
    pub fn taskbar_drag_motion(&mut self, slot: u32, at: Point<f64, Logical>) {
        let panels = self.taskbar_panels();
        let (n, track) = (self.taskbar.count, self.taskbar.track);
        let Some(d) = self.taskbar.drag.as_mut().filter(|d| d.slot == slot) else {
            return;
        };
        let Some(track) = track else {
            return;
        };
        let travel = towards_end(&panels, (at.x - d.start.0, at.y - d.start.1));
        let now = Instant::now();
        let dt = now.saturating_duration_since(d.last.0).as_secs_f64();
        if dt > 0.004 {
            let v = (travel - d.last.1) / dt;
            d.speed = 0.6 * v + 0.4 * d.speed;
            d.last = (now, travel);
        }
        // the apps going over stay under the finger
        d.p = advance(&track, n, d.from, travel);
        self.queue_redraw_all();
    }

    /// The finger moving the apps lifted: flung, they go on to the next rest; else to the nearest
    /// ([`settle`]). False if `slot` was not that finger.
    pub fn taskbar_drag_end(&mut self, slot: u32) -> bool {
        let Some(d) = self.taskbar.drag.clone().filter(|d| d.slot == slot) else {
            return false;
        };
        // held still before it lifted: no fling
        let still = Instant::now().saturating_duration_since(d.last.0) > Duration::from_millis(80);
        let speed = if still { 0.0 } else { d.speed };
        let to = settle(d.p, self.taskbar.count, speed);
        tracing::info!(output = d.output, p = d.p, speed, ?to, "taskbar: the apps let go");
        if to != self.taskbar.split {
            self.feel("tap");
        }
        self.taskbar_move_to(to, speed, false);
        true
    }

    /// The touches were cancelled: apps a finger was moving settle where they are nearest.
    pub fn taskbar_drag_cancel(&mut self) {
        if let Some(d) = self.taskbar.drag.clone() {
            self.taskbar_move_to(settle(d.p, self.taskbar.count, 0.0), 0.0, false);
        }
    }

    /// The apps on the strip: the favourites, then the other running ones.
    fn taskbar_apps(&self) -> Vec<AppItem> {
        let list = self.dock_app_list();
        let ids_of = |w: &smithay::desktop::Window| {
            let id = crate::state::app_id_and_title(w).0.unwrap_or_default();
            crate::apps::match_window(&list, &id)
        };
        let focused = self.focused_window().and_then(|w| ids_of(&w));
        let mut running: Vec<String> = Vec::new();
        for w in self.space.elements() {
            if let Some(id) = ids_of(w) {
                if !running.contains(&id) {
                    running.push(id);
                }
            }
        }
        let item = |id: &str| AppItem {
            id: id.to_owned(),
            running: running.iter().any(|r| r == id),
            focused: focused.as_deref() == Some(id),
        };
        let pinned = self.dock_favourites();
        let mut out: Vec<AppItem> = pinned.iter().map(|id| item(id)).collect();
        out.extend(running.iter().filter(|r| !pinned.contains(r)).map(|r| item(r)));
        out
    }

    /// The status now.
    fn taskbar_status(&self) -> Status {
        let r = self.shade_readings();
        let link = if !r.wifi_name.is_empty() {
            Link::Wifi
        } else if r.mobile.present && r.mobile.data_on {
            Link::Mobile
        } else {
            Link::None
        };
        let clock = if self.taskbar.clock.is_empty() {
            crate::shadestate::clock(None).0
        } else {
            self.taskbar.clock.clone()
        };
        Status {
            clock,
            battery: r.battery,
            link,
            unread: self.shade_has_notes(),
            drawer: self.dock_up(),
            shade: self.shade_open(),
        }
    }

    /// The clock's timer: a frame when the minute turns.
    fn taskbar_tick(&mut self) {
        if self.taskbar.ticking {
            return;
        }
        self.taskbar.ticking = true;
        self.taskbar.clock = crate::shadestate::clock(None).0;
        let every = Duration::from_secs(5);
        let inserted = self.loop_handle.insert_source(Timer::from_duration(every), move |_, _, state| {
            let now = crate::shadestate::clock(None).0;
            if now != state.taskbar.clock {
                state.taskbar.clock = now;
                if !state.taskbar.hits.is_empty() {
                    state.queue_redraw_all();
                }
            }
            TimeoutAction::ToDuration(every)
        });
        if let Err(err) = inserted {
            tracing::warn!(?err, "taskbar: no clock");
        }
    }

    /// What the strip draws on `output` this frame (none where it does not show): the images it
    /// needs made or asked for, its touch areas kept.
    pub fn taskbar_plan(&mut self, output: &str) -> Vec<Item> {
        self.taskbar.hits.remove(output);
        if !self.taskbar_shows(output) {
            return Vec::new();
        }
        let panels = self.taskbar_panels();
        let Some(part) = parts(&panels).into_iter().find(|(n, _)| n == output).map(|(_, p)| p) else {
            return Vec::new();
        };
        let Some(&(_, rect)) = panels.iter().find(|(n, _)| n == output) else {
            return Vec::new();
        };
        self.taskbar_tick();
        self.shade_readings_start();
        let now = Instant::now();
        if self.taskbar.refreshed.is_none_or(|t| now.saturating_duration_since(t) >= Duration::from_secs(2)) {
            self.taskbar.refreshed = Some(now);
            self.dock_refresh_now();
        }
        let scale = self.output_by_name(output).map(|o| o.current_scale().fractional_scale()).unwrap_or(1.0);
        let edge = self.home_edge(output);
        let apps = self.taskbar_apps();
        // two panels: the apps along both strips as split now; one: all that fit on it
        let layout = match Self::taskbar_ends(&panels) {
            Some(((start, srect), (end, erect))) => {
                let (sedge, eedge) = (self.home_edge(&start), self.home_edge(&end));
                let track = Track {
                    start: length(sedge, (srect.w, srect.h)),
                    gap: crate::layout::HINGE_GAP_PX as f64 / scale,
                    end: length(eedge, (erect.w, erect.h)),
                    status: status_len(eedge),
                };
                self.taskbar.count = apps.len().min(track.holds());
                self.taskbar.track = Some(track);
                self.taskbar_follow(&panels);
                let p = self.taskbar_p(now);
                let outward = (runs_outward(sedge, srect, erect), runs_outward(eedge, erect, srect));
                let (on_start, on_end) = split_layouts(&track, self.taskbar.count, p, outward);
                if *output == start {
                    on_start
                } else {
                    on_end
                }
            }
            None => {
                self.taskbar.track = None;
                layout_one(edge, (rect.w, rect.h), part, apps.len())
            }
        };
        let status = self.taskbar_status();
        // the app's colour beside the strip while an app is on the panel
        let app_here = self.taskbar_window_on(output);
        let tint =
            app_here.then(|| self.handle_tints.iter().find(|(o, _)| o == output).map(|(_, c)| *c)).flatten();
        let look = look(tint, &crate::look::palette());
        let fg = bytes(look.fg);
        let glyph_px = (GLYPH * scale).round().max(1.0) as u32;
        for g in glyphs(part, &status) {
            let key = crate::lineicons::key(g, glyph_px, fg);
            if !self.dock_has_image(&key) {
                if let Some(pixels) = crate::lineicons::render(g, glyph_px, fg) {
                    self.dock_set_image(&key, &pixels, (glyph_px as i32, glyph_px as i32));
                }
            }
        }
        let icon_px = (ICON * scale).round().max(1.0) as u32;
        let ids: Vec<String> =
            layout.apps.iter().filter_map(|(i, _)| apps.get(*i)).map(|a| a.id.clone()).collect();
        let app_key = self.dock_want_icons(&ids, icon_px);
        let (items, hits) =
            view(edge, (rect.w, rect.h), &layout, &apps, &status, &look, &|id| app_key(id), &|g| {
                crate::lineicons::key(g, glyph_px, fg)
            });
        self.taskbar.hits.insert(output.to_owned(), hits);
        items
    }

    /// What the strip has at `at` (global logical px) on `output`, where it shows.
    pub fn taskbar_at(&self, output: &str, at: Point<f64, Logical>) -> Option<Hit> {
        let hits = self.taskbar.hits.get(output)?;
        let o = self.output_by_name(output)?;
        let g = self.space.output_geometry(&o)?;
        let (x, y) = (at.x - g.loc.x as f64, at.y - g.loc.y as f64);
        let edge = self.home_edge(output);
        if !strip(edge, (g.size.w as f64, g.size.h as f64)).contains(x, y) {
            return None;
        }
        hits.iter().find(|(r, _)| r.contains(x, y)).map(|(_, h)| h.clone())
    }

    /// Whether `at` (global) is on the strip of `output` (a button or not).
    pub fn taskbar_strip_at(&self, output: &str, at: Point<f64, Logical>) -> bool {
        if !self.taskbar.hits.contains_key(output) {
            return false;
        }
        let Some(o) = self.output_by_name(output) else {
            return false;
        };
        let Some(g) = self.space.output_geometry(&o) else {
            return false;
        };
        strip(self.home_edge(output), (g.size.w as f64, g.size.h as f64))
            .contains(at.x - g.loc.x as f64, at.y - g.loc.y as f64)
    }

    /// A tap on the strip.
    pub fn taskbar_tap(&mut self, output: &str, hit: Hit) {
        tracing::info!(output, ?hit, "taskbar tap");
        self.feel("tap");
        match hit {
            Hit::Launcher => {
                if self.dock_up() {
                    self.dock_hide("the taskbar's button");
                } else {
                    self.drawer_open(output);
                }
            }
            Hit::Tasks => {
                self.dock_vanish("multitasking from the taskbar");
                self.overview_open("taskbar");
            }
            Hit::App(id) => self.dock_launch(&id, output),
            Hit::Status => {
                if self.shade_open() {
                    self.shade_close("the taskbar's status");
                } else {
                    self.shade_open_now(output);
                }
            }
        }
        self.queue_redraw_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(id: &str, running: bool, focused: bool) -> AppItem {
        AppItem { id: id.into(), running, focused }
    }

    fn status() -> Status {
        Status {
            clock: "10:24".into(),
            battery: Some(76),
            link: Link::Wifi,
            unread: true,
            ..Status::default()
        }
    }

    fn stacked() -> [(String, Rect); 2] {
        // stacked as the owner holds it: DSI-2 above, DSI-1 below
        [
            ("DSI-2".to_string(), Rect::new(0.0, 0.0, 757.0, 538.0)),
            ("DSI-1".to_string(), Rect::new(0.0, 552.0, 757.0, 538.0)),
        ]
    }

    fn side_by_side() -> [(String, Rect); 2] {
        [
            ("DSI-1".to_string(), Rect::new(0.0, 0.0, 538.0, 757.0)),
            ("DSI-2".to_string(), Rect::new(552.0, 0.0, 538.0, 757.0)),
        ]
    }

    fn track_stacked() -> Track {
        // the owner's stacked phone: two 538 px strips down the right edges, the hinge between
        Track { start: 538.0, gap: 26.0, end: 538.0, status: STATUS_DOWN }
    }

    #[test]
    fn by_default_the_apps_split_half_and_half_with_one_launcher() {
        // the owner, 2026-12-12: "by default the dock should split the apps like we see in mockup
        // 3 (but only 1 app launcher icon). the states should be 6-0, 3-3 (or half) and 0-6"
        assert_eq!(Split::default(), Split::Half);
        assert_eq!([Split::Start, Split::Half, Split::End].map(|s| s.on_end(6)), [0, 3, 6]);
        assert_eq!(Split::Half.on_end(5), 2, "odd: the start keeps the one over");
        let t = track_stacked();
        let (start, end) = split_layouts(&t, 6, Split::Half.on_end(6) as f64, (true, false));
        assert!(start.launcher.is_some() && start.tasks.is_some());
        assert!(end.launcher.is_none() && end.tasks.is_none(), "one launcher");
        assert_eq!(start.apps.iter().map(|(i, _)| *i).collect::<Vec<_>>(), vec![0, 1, 2]);
        assert_eq!(end.apps.iter().map(|(i, _)| *i).collect::<Vec<_>>(), vec![3, 4, 5]);
        assert!(end.status.is_some() && start.status.is_none());
        // all here, all there
        let (start, end) = split_layouts(&t, 6, 0.0, (true, false));
        assert_eq!((start.apps.len(), end.apps.len()), (6, 0));
        assert!(start.divider.is_some());
        let (start, end) = split_layouts(&t, 6, 6.0, (true, false));
        assert_eq!((start.apps.len(), end.apps.len()), (0, 6));
        assert!(start.divider.is_none() && start.launcher.is_some(), "the buttons stay");
    }

    #[test]
    fn a_finger_scrolls_the_apps_across_and_they_keep_under_it() {
        // "Swiping left and right naturally scrolling the icons across": the apps going over move
        // with the finger, one for one, and the others make room
        let t = track_stacked();
        let at = |p: f64| along(&t, 6, p);
        let p = advance(&t, 6, 3.0, 100.0);
        assert!(p > 3.0 && p < 6.0);
        assert!((at(p).apps[0] - at(3.0).apps[0] - 100.0).abs() < 1e-6, "under the finger");
        assert!((at(p).apps[2] - at(3.0).apps[2] - 100.0).abs() < 1e-6, "all three going over");
        assert!(at(p).apps[3] - at(3.0).apps[3] < 100.0, "the others make room");
        assert!((advance(&t, 6, p, -100.0) - 3.0).abs() < 1e-9, "and back the same way");
        // through a rest into the next stretch, still under the finger; stopped at the ends
        let whole = at(3.0).apps[3] - at(0.0).apps[3];
        assert!((advance(&t, 6, 0.0, whole) - 3.0).abs() < 1e-9);
        let past = advance(&t, 6, 2.0, 0.5 * whole);
        assert!(past > 3.0 && past < 6.0, "{past}");
        assert_eq!(advance(&t, 6, 3.0, 5000.0), 6.0);
        assert_eq!(advance(&t, 6, 3.0, -5000.0), 0.0);
        assert_eq!(advance(&t, 0, 0.0, 300.0), 0.0, "nothing to move");
        // a whole sweep: everything only ever goes the finger's way, smoothly, and the apps
        // going over are on both strips as they cross the hinge
        let mut last = at(0.0);
        let mut over_the_hinge = false;
        for step in 1..=600 {
            let p = step as f64 / 100.0;
            let now = at(p);
            for (a, b) in last.apps.iter().zip(&now.apps) {
                assert!(*b >= *a - 1e-9, "backwards at {p}");
                assert!(*b - *a < 6.0, "a jump at {p}: {a} -> {b}");
            }
            assert!(now.buttons >= last.buttons - 1e-9);
            let (start, end) = split_layouts(&t, 6, p, (true, false));
            over_the_hinge |= start.apps.iter().any(|(i, _)| end.apps.iter().any(|(j, _)| i == j));
            last = now;
        }
        assert!(over_the_hinge);
    }

    #[test]
    fn stacked_the_launcher_starts_the_lower_strip_s_outer_end_and_the_time_ends_the_upper() {
        // as held (the strip at the bottom, the lower panel on the left): the launcher first on the
        // left, the apps towards the hinge, the time at the far right (the canvas's 3)
        let both = stacked();
        let (upper, lower) = (both[0].1, both[1].1);
        assert!(runs_outward(Edge::Right, lower, upper), "the lower strip runs down, away");
        assert!(!runs_outward(Edge::Right, upper, lower));
        let t = track_stacked();
        let (start, end) = split_layouts(&t, 6, 3.0, (true, false));
        let (launcher, tasks) = (start.launcher.unwrap(), start.tasks.unwrap());
        assert!(launcher > tasks && start.apps.iter().all(|(_, a)| *a < tasks), "{start:?}");
        assert!(end.status.unwrap() <= MARGIN + 1e-9, "the time at the upper panel's top");
        assert!(end.apps.iter().all(|(_, a)| *a > end.status.unwrap() + STATUS_DOWN));
        // side by side: the launcher at the left of the left strip, the time at the right end
        let sbs = side_by_side();
        assert!(!runs_outward(Edge::Bottom, sbs[0].1, sbs[1].1));
        assert!(runs_outward(Edge::Bottom, sbs[1].1, sbs[0].1));
        let t = Track { start: 538.0, gap: 26.0, end: 538.0, status: STATUS_ACROSS };
        let (start, end) = split_layouts(&t, 6, 3.0, (false, true));
        assert!(start.launcher.unwrap() < start.apps[0].1);
        assert!((end.status.unwrap() - (538.0 - MARGIN - STATUS_ACROSS)).abs() < 1e-9);
    }

    #[test]
    fn the_strips_hold_as_many_apps_as_fit_on_either_alone() {
        // all of them go to one strip at either end of the swipe
        let t = track_stacked();
        let n = t.holds();
        assert_eq!(n, 7);
        for p in [0.0, n as f64] {
            let (start, end) = split_layouts(&t, n, p, (true, false));
            for (_, a) in start.apps.iter().chain(&end.apps) {
                assert!(*a >= MARGIN - 1e-9 && *a + SLOT <= 538.0 - MARGIN + 1e-9, "{a}");
            }
            if let Some(s) = end.status {
                assert!(end.apps.iter().all(|(_, a)| *a >= s + STATUS_DOWN + MARGIN - 1e-9));
            }
        }
    }

    #[test]
    fn a_fling_carries_the_apps_on_to_the_next_rest() {
        // let go slowly: the nearest rest
        assert_eq!(settle(3.0, 6, 0.0), Split::Half);
        assert_eq!(settle(3.4, 6, 0.0), Split::Half);
        assert_eq!(settle(4.6, 6, 0.0), Split::End);
        assert_eq!(settle(1.4, 6, -100.0), Split::Start);
        assert_eq!(settle(3.3, 6, 100.0), Split::Half, "too slow to be a fling");
        // flung (as Android's pages): the next rest the way it went, however little it moved
        assert_eq!(settle(3.3, 6, FLING_MIN), Split::End);
        assert_eq!(settle(3.0, 6, FLING_MIN), Split::End, "a flick from a rest");
        assert_eq!(settle(2.8, 6, -FLING_MIN), Split::Start);
        assert_eq!(settle(5.0, 6, -900.0), Split::Half, "one rest at a time");
        assert_eq!(settle(6.0, 6, 900.0), Split::End, "nowhere further");
        // the way the finger goes along the device
        let both = stacked();
        assert_eq!(towards_end(&both, (0.0, -80.0)), 80.0, "stacked: up is towards the end");
        assert_eq!(towards_end(&both, (0.0, 80.0)), -80.0);
        assert_eq!(towards_end(&side_by_side(), (90.0, 3.0)), 90.0);
        assert_eq!(towards_end(&both[..1], (0.0, 80.0)), 0.0, "one panel: nowhere to go");
    }

    #[test]
    fn the_apps_make_way_for_a_window_and_come_back_when_both_are_free() {
        // (start, end) had a window, has one now, a window moved them last
        let none = (false, false);
        assert_eq!(follow_split(none, (true, false), false), Some(Split::End));
        assert_eq!(follow_split(none, (false, true), false), Some(Split::Start));
        assert_eq!(follow_split((true, false), none, true), Some(Split::Half), "closed: back");
        assert_eq!(follow_split((true, false), none, false), None, "put there by hand: stays");
        assert_eq!(follow_split((true, false), (true, true), true), None, "both taken: stay");
        assert_eq!(follow_split((true, true), (true, true), false), None);
    }

    #[test]
    fn a_window_opening_under_the_apps_sends_them_to_the_free_screen() {
        // follow(their panel had a window, has one now, the other panel has one now)
        assert!(follow(false, true, false), "opened under them, the other free: they go");
        assert!(!follow(false, true, true), "both taken (spanned, or one each): they stay");
        assert!(!follow(true, true, false), "already there (put back by hand): they stay");
        assert!(!follow(false, false, true), "opened on the other panel: they stay");
        assert!(!follow(true, false, false), "closed: they stay");
    }

    #[test]
    fn on_the_strip_along_is_a_slide_and_inwards_still_the_drawer() {
        use crate::gesture::SWIPE_MIN;
        // stacked: the strip down the right edge; inwards is to the left, along is up and down
        let start = (740.0, 300.0);
        assert_eq!(classify(Edge::Right, start, (738.0, 310.0)), Move::Holding);
        assert_eq!(classify(Edge::Right, start, (740.0 - SWIPE_MIN, 305.0)), Move::Swipe);
        assert_eq!(classify(Edge::Right, start, (736.0, 300.0 + SLIDE_MIN)), Move::Slide);
        assert_eq!(classify(Edge::Right, start, (736.0, 300.0 - SLIDE_MIN)), Move::Slide);
        // diagonal: neither yet
        assert_eq!(classify(Edge::Right, start, (690.0, 350.0)), Move::Holding);
        // side by side: the strip along the bottom
        assert_eq!(classify(Edge::Bottom, (200.0, 740.0), (200.0 + SLIDE_MIN, 738.0)), Move::Slide);
        assert_eq!(classify(Edge::Bottom, (200.0, 740.0), (205.0, 740.0 - SWIPE_MIN)), Move::Swipe);
        // a tap is a finger that stayed put
        assert!(is_tap(start, (745.0, 306.0)));
        assert!(!is_tap(start, (740.0, 330.0)));
    }

    #[test]
    fn the_open_drawer_and_shade_light_their_buttons() {
        let (ak, gk) = keys();
        let look = look(None, &Palette::MICA);
        let plates = |st: &Status| {
            let (items, hits) = view(
                Edge::Right,
                (757.0, 538.0),
                &layout_one(Edge::Right, (757.0, 538.0), Part::Both, 0),
                &[],
                st,
                &look,
                &ak,
                &gk,
            );
            let at = |h: Hit| hits.iter().find(|(_, x)| *x == h).map(|(r, _)| *r).unwrap();
            let (launcher, status) = (at(Hit::Launcher), at(Hit::Status));
            let lit = |slot: Rect| {
                items.iter().any(|i| match i {
                    Item::Box { rect, radius, .. } => {
                        *radius >= 6.0 && slot.contains(rect.center().0, rect.center().1)
                    }
                    _ => false,
                })
            };
            (lit(launcher), lit(status))
        };
        assert_eq!(plates(&status()), (false, false));
        assert_eq!(plates(&Status { drawer: true, ..status() }), (true, false));
        assert_eq!(plates(&Status { shade: true, ..status() }), (false, true));
    }

    #[test]
    fn a_swipe_from_the_strip_grabs_the_window_but_the_launcher_s_brings_the_drawer() {
        // the owner, 2026-12-12: "I should be able to 'grab' windows by swiping from the dock
        // area" (and earlier: the swipe for the app launcher stays). Held stacked, a swipe in
        // from the strip over a window carries it; from the launcher button, the drawer.
        assert!(swipe_grabs(true, true, None));
        assert!(swipe_grabs(true, true, Some(&Hit::Status)));
        assert!(swipe_grabs(true, true, Some(&Hit::App("org.gnome.Nautilus.desktop".into()))));
        assert!(!swipe_grabs(true, true, Some(&Hit::Launcher)));
        // held sideways from beside the strip (none shown): the drawer, as before
        assert!(!swipe_grabs(true, false, None));
        // upright: over a window it carries, as before
        assert!(swipe_grabs(false, false, None));
        assert!(swipe_grabs(false, true, None));
    }

    #[test]
    fn the_strip_stays_under_folio_s_keyboard_which_keeps_above_it() {
        // the owner, 2026-12-12: "The keyboard needs to be above the dock": the keyboard does not
        // hide the strip (crate::fkplace keeps the keys clear of it, `nav_depth`)
        assert!(strip_shows(false, true, false));
        assert!(!strip_shows(true, true, false), "locked, multitasking, the glance");
        assert!(!strip_shows(false, false, false), "no room kept");
        assert!(!strip_shows(false, true, true), "a fullscreen window");
        assert_eq!(nav_depth(true), THICK);
        assert_eq!(nav_depth(false), crate::fkplace::NAV_H);
    }

    #[test]
    fn the_strip_is_as_deep_as_the_launcher_and_taskbars_board_s() {
        // the canvas's 3: a strip about a tenth of the panel deep, buttons and icons to match
        const { assert!(THICK >= 60.0) };
        const { assert!(ICON >= 32.0 && SLOT >= ICON + 16.0) };
    }

    fn keys() -> (impl Fn(&str) -> String, impl Fn(Glyph) -> String) {
        (|id: &str| format!("app/{id}"), |g: Glyph| format!("glyph/{}", g.name()))
    }

    fn images(items: &[Item]) -> Vec<(String, Rect)> {
        items
            .iter()
            .filter_map(|i| match i {
                Item::Image { rect, key } => Some((key.clone(), *rect)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn stacked_the_lower_panel_starts_and_the_upper_ends() {
        // stacked as the owner holds it: DSI-2 above, DSI-1 below
        let upper = ("DSI-2".to_string(), Rect::new(0.0, 0.0, 757.0, 538.0));
        let lower = ("DSI-1".to_string(), Rect::new(0.0, 552.0, 757.0, 538.0));
        let p = parts(&[upper.clone(), lower.clone()]);
        assert!(p.contains(&("DSI-1".into(), Part::Start)));
        assert!(p.contains(&("DSI-2".into(), Part::End)));
        // side by side: the left one starts
        let left = ("DSI-1".to_string(), Rect::new(0.0, 0.0, 538.0, 757.0));
        let right = ("DSI-2".to_string(), Rect::new(552.0, 0.0, 538.0, 757.0));
        assert_eq!(parts(&[right, left]), vec![("DSI-1".into(), Part::Start), ("DSI-2".into(), Part::End)]);
        assert_eq!(parts(&[upper]), vec![("DSI-2".into(), Part::Both)]);
        assert!(parts(&[]).is_empty());
    }

    #[test]
    fn the_strip_runs_down_the_right_edge_stacked() {
        // the absolute bottom of a stacked panel is its right edge (as held)
        assert_eq!(strip(Edge::Right, (757.0, 538.0)), Rect::new(757.0 - THICK, 0.0, THICK, 538.0));
        assert_eq!(strip(Edge::Bottom, (538.0, 757.0)), Rect::new(0.0, 757.0 - THICK, 538.0, THICK));
    }

    #[test]
    fn the_start_holds_the_buttons_then_the_apps_centred_on_the_strip() {
        let (ak, gk) = keys();
        let apps = [app("files", true, true), app("firefox", true, false), app("foot", false, false)];
        let look = look(None, &Palette::MICA);
        let (items, hits) = view(
            Edge::Right,
            (757.0, 538.0),
            &layout_one(Edge::Right, (757.0, 538.0), Part::Start, apps.len()),
            &apps,
            &status(),
            &look,
            &ak,
            &gk,
        );
        let order: Vec<Hit> = hits.iter().map(|(_, h)| h.clone()).collect();
        assert_eq!(
            order,
            vec![
                Hit::Launcher,
                Hit::Tasks,
                Hit::App("files".into()),
                Hit::App("firefox".into()),
                Hit::App("foot".into())
            ]
        );
        // all on the strip, down it in order, centred along it
        let s = strip(Edge::Right, (757.0, 538.0));
        for (r, _) in &hits {
            assert!(r.x >= s.x && r.x + r.w <= s.x + s.w + 0.01, "{r:?}");
        }
        assert!(hits.windows(2).all(|w| w[0].0.y < w[1].0.y));
        let top = hits[0].0.y;
        let bottom = hits.last().map(|(r, _)| r.y + r.h).unwrap_or(0.0);
        assert!(((top + bottom) / 2.0 - 269.0).abs() < 1.0, "centred: {top} {bottom}");
        // no status on the start panel
        assert!(!order.contains(&Hit::Status));
        // the running ones have their line, the focused one's longer
        let lines: Vec<Rect> = items
            .iter()
            .filter_map(|i| match i {
                Item::Box { rect, radius, .. } if *radius == 1.5 => Some(*rect),
                _ => None,
            })
            .collect();
        assert_eq!(lines.len(), 2);
        assert!(lines[0].h > lines[1].h);
        // on the outer side (towards the screen's edge)
        assert!(lines.iter().all(|r| r.x > s.x + THICK / 2.0));
    }

    #[test]
    fn the_end_holds_the_status_at_the_device_s_top() {
        let (ak, gk) = keys();
        let look = look(None, &Palette::MICA);
        let (items, hits) = view(
            Edge::Right,
            (757.0, 538.0),
            &layout_one(Edge::Right, (757.0, 538.0), Part::End, 0),
            &[],
            &status(),
            &look,
            &ak,
            &gk,
        );
        assert_eq!(hits.len(), 1);
        let (r, h) = &hits[0];
        assert_eq!(*h, Hit::Status);
        assert!(r.y <= MARGIN + 0.01, "at the top: {r:?}");
        assert!(items.iter().any(|i| matches!(i, Item::Text { text, .. } if text == "10:24")));
        let shown: Vec<String> = images(&items).into_iter().map(|(k, _)| k).collect();
        assert_eq!(shown, vec!["glyph/battery80".to_string(), "glyph/wifi".to_string()]);
        // across (side by side): the status at the right end
        let (_, hits) = view(
            Edge::Bottom,
            (538.0, 757.0),
            &layout_one(Edge::Bottom, (538.0, 757.0), Part::End, 0),
            &[],
            &status(),
            &look,
            &ak,
            &gk,
        );
        let r = hits[0].0;
        assert!((r.x + r.w - (538.0 - MARGIN)).abs() < 0.01, "{r:?}");
    }

    #[test]
    fn one_panel_holds_both_without_overlap_and_drops_apps_that_do_not_fit() {
        let (ak, gk) = keys();
        let many: Vec<AppItem> = (0..30).map(|i| app(&format!("a{i}"), false, false)).collect();
        let look = look(None, &Palette::MICA);
        let (_, hits) = view(
            Edge::Bottom,
            (538.0, 757.0),
            &layout_one(Edge::Bottom, (538.0, 757.0), Part::Both, many.len()),
            &many,
            &status(),
            &look,
            &ak,
            &gk,
        );
        let status_r = hits.iter().find(|(_, h)| *h == Hit::Status).map(|(r, _)| *r).unwrap();
        let apps: Vec<Rect> =
            hits.iter().filter(|(_, h)| matches!(h, Hit::App(_))).map(|(r, _)| *r).collect();
        assert!(!apps.is_empty() && apps.len() < 30);
        assert!(hits.iter().filter(|(_, h)| *h != Hit::Status).all(|(r, _)| r.x + r.w <= status_r.x));
        assert!(hits.iter().all(|(r, _)| r.x >= 0.0 && r.x + r.w <= 538.0));
    }

    #[test]
    fn beside_an_app_the_strip_takes_its_colour_and_reads_on_it() {
        let dark = look(Some([0x10, 0x20, 0x40]), &Palette::MICA);
        assert_eq!(dark.fg, crate::look::rgb(0xFFFFFF));
        assert_eq!(dark.alpha, 1.0);
        assert!(dark.hairline.is_none());
        let light = look(Some([0xF0, 0xF0, 0xF0]), &Palette::MICA);
        assert_eq!(light.fg, crate::look::rgb(0x141414));
        // home: the interface's glass with a hairline
        let home = look(None, &Palette::MICA);
        assert_eq!(home.fill, Palette::MICA.surface);
        assert!(home.hairline.is_some());
    }

    #[test]
    fn the_battery_is_drawn_in_tens() {
        assert_eq!(battery_glyph(76), Glyph::Battery(80));
        assert_eq!(battery_glyph(4), Glyph::Battery(0));
        assert_eq!(battery_glyph(100), Glyph::Battery(100));
        assert_eq!(battery_glyph(250), Glyph::Battery(100));
    }

    #[test]
    fn the_glyphs_wanted() {
        let s = status();
        assert_eq!(glyphs(Part::Start, &s), vec![Glyph::Launcher, Glyph::Tasks]);
        assert_eq!(glyphs(Part::End, &s), vec![Glyph::Wifi, Glyph::Battery(80)]);
        let quiet = Status { link: Link::None, battery: None, ..s };
        assert_eq!(glyphs(Part::Both, &quiet), vec![Glyph::Launcher, Glyph::Tasks]);
    }
}
