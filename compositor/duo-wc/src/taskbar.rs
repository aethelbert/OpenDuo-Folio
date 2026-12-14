//! Folio's taskbar (the owner, 2026-12-12: "The taskbar is a good idea we should retain" and
//! "apply this new design", the canvas's E): a strip along the device's absolute bottom, where
//! the handle was ([`crate::handle::absolute_bottom`]: the right edge of both panels stacked as
//! the owner holds them, the bottom of both side by side).
//!
//! - **The row**: the app drawer's button, multitasking's, a divider and the apps (the
//!   favourites, the drawer's `dock.json` `pinned`, then whatever else is open), in order
//!   from the start panel (the lower one stacked, the left one side by side) to the end one. It
//!   is split along both strips as the canvas's 3 splits it (the owner, 2026-12-12: "by default
//!   the dock should split the apps like we see in mockup 3 (but only 1 app launcher icon). the
//!   states should be 6-0, 3-3 (or half) and 0-6"): the buttons with half the apps on the start
//!   strip by default ([`Split`]), or everything on one, the buttons too (2026-12-13: "swiping
//!   to the side should bring the app launcher button and multitasking button"). A finger along
//!   the strips moves it across the hinge with it, and it settles at the nearest of the three
//!   ([`along`], [`settle`]); a window opening on one panel while the other is free sends all of
//!   it there ([`follow_split`]). A strip it left is bare but for a grip.
//! - **An open app** has a dot under its icon, drawn out and in the accent while it has the
//!   keyboard ([`dot`]; the owner, 2026-12-13: the open applications show by a dot
//!   underneath, much as Doors 11 and Doors 10X have it). A row too
//!   full drops the favourites that are not open first ([`make_room`]).
//! - **The end panel** holds the status at its far end (stacked the top, side by side the right):
//!   the time, the battery, the network and, past a thin line, the icons of up to three apps
//!   whose notifications wait (the canvas's "B: Out of the clock", the owner, 2026-12-13; as
//!   many as the row leaves room for, a dot where it leaves none). A tap brings the shade out
//!   of it and puts it away again ([`crate::shadestate`]).
//! - One panel holds both, the apps that fit between them.
//!
//! The strip is the paper glass of the interface's colours on the home screen and the app's
//! own colour beside an app (sampled as the handle's was, crate::tint), its glyphs dark or light
//! to read on it ([`crate::lineicons`]). A tap is a button's; a swipe in from the strip is still
//! the app drawer's (crate::input holds a finger there as at the edge); held still, multitasking.
//! Windows keep clear of it and Folio's keyboard sits above it ([`nav_depth`]); hidden locked and
//! under a fullscreen window. Multitasking leaves it there ([`crate::deck`]).
//!
//! Beside an app, and wherever it is pushed towards the edge, it is a thin line ([`crate::thinbar`]).

use std::collections::HashMap;
use std::time::{Duration, Instant};

use smithay::backend::renderer::gles::GlesRenderer;
use smithay::reexports::calloop::timer::{TimeoutAction, Timer};
use smithay::utils::{Logical, Point};

use crate::gesture::Edge;
use crate::lineicons::Glyph;
use crate::look::{Palette, Rgb, Theme};
use crate::material::Skin;
use crate::overview::Rect;
use crate::paint::Item;
use crate::render::Element;

/// How deep the strip is (logical px), kept clear of the windows: the canvas's 3 (the owner,
/// 2026-12-12: "increase the taskbar size. Make the taskbar like 3"), about a tenth of a panel.
pub const THICK: f64 = 64.0;
/// A button's or an app's length along the strip, where there is room ([`Track::slot`]).
pub const SLOT: f64 = 52.0;
/// The least it is given to hold more apps: the buttons and six apps beside the status.
pub const SLOT_MIN: f64 = 43.0;
/// An app's icon.
pub const ICON: f64 = 34.0;
/// The dot under an open app's icon.
pub const DOT: f64 = 5.0;
/// The focused app's, drawn out.
pub const DOT_LONG: f64 = 15.0;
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
/// A waiting app's icon beside the clock.
pub const WAIT_ICON: f64 = 18.0;
/// Between two of them.
pub const WAIT_GAP: f64 = 6.0;
/// The gap with the thin line before them.
pub const WAIT_LINE: f64 = 8.0;
/// The time's text size.
pub const CLOCK_TEXT: f64 = 15.0;
/// AM or PM under the time (a strip down a side), and the line it takes.
const HALF_TEXT: f64 = 11.0;
const HALF_LINE: f64 = 13.0;
/// How far along the strip a finger goes before it moves the apps (the Surface Duo's dock: "how
/// you can swipe the icons from one side to the other"); from there they follow it.
pub const SLIDE_MIN: f64 = 24.0;
/// How fast a finger leaves the strip (logical px a second along it) for the apps to go on to
/// the next rest the way it went, as Android's pages do, rather than back to the nearest.
pub const FLING_MIN: f64 = 350.0;
/// How the row moves to its rest. A unit is one thing over, which moves a group of them a few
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
    /// The thin line's grip: the dock comes out ([`crate::thinbar`]).
    Line,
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

/// Where the row rests along the two strips: all on the start panel's (6-0), half the apps on
/// each with the buttons at the start (3-3, the default: the canvas's 3), all on the end
/// panel's, the buttons too (0-6).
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
    /// How much of a row with `n` apps it puts over on the end panel's strip: the apps, counted
    /// from the row's end, then the two buttons as one more.
    pub fn over(self, n: usize) -> usize {
        match self {
            Split::Start => 0,
            Split::Half => n / 2,
            Split::End => n + 1,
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
    /// How much longer the waiting apps' icons make it. What is on this strip makes room for them
    /// as far as its margin; past that they give way ([`waiting_fit`]), so it holds as many apps
    /// with notifications as without.
    pub waiting: f64,
}

impl Track {
    /// The room the row has where it is all on one strip: the smaller of the two, the status
    /// and the margins taken off.
    fn room(&self) -> f64 {
        (self.start - 2.0 * MARGIN).min(self.end - 3.0 * MARGIN - self.status)
    }

    /// How many apps the row holds: as many as fit with the buttons on either strip alone (at
    /// either end of the swipe it is all on one).
    pub fn holds(&self) -> usize {
        (((self.room() - DIVIDER) / SLOT_MIN).floor() - 2.0).max(0.0) as usize
    }

    /// The slots' length with `n` apps, the same at every rest (so the row moves as one):
    /// [`SLOT`], narrower when it would not fit on one strip.
    pub fn slot(&self, n: usize) -> f64 {
        let line = if n > 0 { DIVIDER } else { 0.0 };
        ((self.room() - line) / (n + 2) as f64).clamp(SLOT_MIN, SLOT)
    }
}

/// Where things are along a [`Track`] (from the start panel's outer end).
#[derive(Debug, Clone, PartialEq)]
pub struct Along {
    /// The app drawer's button's slot (multitasking's follows it, then the divider).
    pub buttons: f64,
    /// Each app's slot.
    pub apps: Vec<f64>,
}

/// The rest with `k` of the row over on the end strip ([`Split::over`]): what is on each strip
/// centred on it where it fits (the end's clear of the status), in order along the device.
fn rest(track: &Track, n: usize, k: usize) -> Along {
    let slot = track.slot(n);
    // a strip's things from its first slot's start: the buttons (or not), then `m` apps
    let len = |buttons: bool, m: usize| {
        let head = if buttons { 2.0 * slot + if m > 0 { DIVIDER } else { 0.0 } } else { 0.0 };
        head + m as f64 * slot
    };
    let on_start =
        |total: f64| ((track.start - total) / 2.0).clamp(MARGIN, (track.start - MARGIN - total).max(MARGIN));
    let base = track.start + track.gap;
    let on_end = |total: f64| {
        let hi = track.end - 2.0 * MARGIN - track.status - track.waiting;
        base + ((track.end - total) / 2.0).clamp(MARGIN, (hi - total).max(MARGIN))
    };
    let run = |from: f64, m: usize| (0..m).map(move |i| from + i as f64 * slot);
    if k > n {
        let at = on_end(len(true, n));
        return Along { buttons: at, apps: run(at + 2.0 * slot + DIVIDER, n).collect() };
    }
    let at = on_start(len(true, n - k));
    let mut apps: Vec<f64> = run(at + 2.0 * slot + DIVIDER, n - k).collect();
    apps.extend(run(on_end(len(false, k)), k));
    Along { buttons: at, apps }
}

/// The rests' shares of the row on the end strip, in order along the device (each once: with one
/// app, all on the start and half are the same).
fn anchors(n: usize) -> Vec<usize> {
    let mut all = [Split::Start, Split::Half, Split::End].map(|s| s.over(n)).to_vec();
    all.dedup();
    all
}

/// How far what goes over between the rests with `a` and `b` (a < b) of the row on the end strip
/// travels along the device (it moves as one).
fn span(track: &Track, n: usize, a: usize, b: usize) -> f64 {
    let (from, to) = (rest(track, n, a), rest(track, n, b));
    if b > n {
        to.buttons - from.buttons
    } else {
        to.apps[n - b] - from.apps[n - b]
    }
}

/// Where things are with `p` of the row over on the end strip: at a rest's share, that rest;
/// between two, each thing on its way from the one to the other (what goes over crosses the
/// hinge together, the rest makes room).
pub fn along(track: &Track, n: usize, p: f64) -> Along {
    let p = p.clamp(0.0, Split::End.over(n) as f64);
    let anchors = anchors(n);
    let Some(w) = anchors.windows(2).find(|w| p <= w[1] as f64) else {
        return rest(track, n, 0);
    };
    let (a, b) = (rest(track, n, w[0]), rest(track, n, w[1]));
    let t = (p - w[0] as f64) / (w[1] - w[0]) as f64;
    let lerp = |x: f64, y: f64| x + (y - x) * t;
    Along {
        buttons: lerp(a.buttons, b.buttons),
        apps: a.apps.iter().zip(&b.apps).map(|(x, y)| lerp(*x, *y)).collect(),
    }
}

/// Where `p` (how much of the row is over on the end strip) goes when a finger moves `travel` px
/// along the device (towards the end: positive): what goes over moves with it, one for one, on
/// through a rest into the next stretch, and stops at the ends.
pub fn advance(track: &Track, n: usize, p: f64, travel: f64) -> f64 {
    let anchors = anchors(n);
    let mut p = p.clamp(0.0, Split::End.over(n) as f64);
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
        // how much of the row a pixel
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
    /// A slot's length.
    pub slot: f64,
    /// The app drawer's button.
    pub launcher: Option<f64>,
    /// Multitasking's.
    pub tasks: Option<f64>,
    /// The divider's gap.
    pub divider: Option<f64>,
    /// The apps: their index in the list, their slot.
    pub apps: Vec<(usize, f64)>,
    /// The status.
    pub status: Option<f64>,
    /// How much the grip of a strip left bare shows.
    pub grip: f32,
}

/// Whether the strip along `edge` of a panel at `here` runs away from the other panel at
/// `other`: its run grows from the hinge to the panel's outer end.
pub fn runs_outward(edge: Edge, here: Rect, other: Rect) -> bool {
    let (hx, hy) = here.center();
    let (ox, oy) = other.center();
    let towards = if across(edge) { ox - hx } else { oy - hy };
    towards < 0.0
}

/// The two strips with `p` of a row with `n` apps over on the end one: (start, end). `outward`:
/// whether each strip's run goes away from the hinge ([`runs_outward`]). What is crossing the
/// hinge is on both.
pub fn split_layouts(track: &Track, n: usize, p: f64, outward: (bool, bool)) -> (Layout, Layout) {
    let at = along(track, n, p);
    let slot = track.slot(n);
    let base = track.start + track.gap;
    let on_start =
        |d: f64, len: f64| (d < track.start).then_some(if outward.0 { track.start - d - len } else { d });
    let on_end = |d: f64, len: f64| {
        (d + len > base).then_some(if outward.1 { d - base } else { track.end - (d - base) - len })
    };
    let (tasks, line) = (at.buttons + slot, at.buttons + 2.0 * slot);
    let start = Layout {
        slot,
        launcher: on_start(at.buttons, slot),
        tasks: on_start(tasks, slot),
        divider: on_start(line, DIVIDER).filter(|_| n > 0),
        apps: at.apps.iter().enumerate().filter_map(|(i, d)| Some((i, on_start(*d, slot)?))).collect(),
        status: None,
        // the buttons are the last to leave: it comes as they go
        grip: ((at.buttons - track.start) / 24.0).clamp(0.0, 1.0) as f32,
    };
    let end = Layout {
        slot,
        launcher: on_end(at.buttons, slot),
        tasks: on_end(tasks, slot),
        divider: on_end(line, DIVIDER).filter(|_| n > 0),
        apps: at.apps.iter().enumerate().filter_map(|(i, d)| Some((i, on_end(*d, slot)?))).collect(),
        status: Some(if outward.1 { track.end - MARGIN - track.status } else { MARGIN }),
        grip: 0.0,
    };
    (start, end)
}

/// One panel's strip holding `part` with `n` apps: the buttons then the apps that fit, centred on
/// the strip, the status at its far end.
pub fn layout_one(edge: Edge, size: (f64, f64), part: Part, n: usize) -> Layout {
    let len = length(edge, size);
    let mut out = Layout { slot: SLOT, ..Layout::default() };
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
            out.divider = Some(a);
            a += DIVIDER;
        }
        out.apps = (0..shown).map(|i| (i, a + i as f64 * SLOT)).collect();
    }
    if holds_status(part) {
        out.status = Some(status_at(edge, size));
    }
    out
}

/// Where a row with `n` apps rests after a finger let it go with `p` of it on the end strip,
/// leaving at `speed` (px a second along the device, towards the end positive): flung
/// ([`FLING_MIN`]), the next rest the way it went; else the nearest (the default one of two that
/// are the same).
pub fn settle(p: f64, n: usize, speed: f64) -> Split {
    let over = |s: &Split| s.over(n) as f64;
    let flung = if speed >= FLING_MIN {
        [Split::Half, Split::End].into_iter().find(|s| over(s) > p + 1e-9)
    } else if speed <= -FLING_MIN {
        [Split::Half, Split::Start].into_iter().find(|s| over(s) < p - 1e-9)
    } else {
        None
    };
    flung.unwrap_or_else(|| {
        [Split::Half, Split::Start, Split::End]
            .into_iter()
            .min_by(|a, b| (over(a) - p).abs().total_cmp(&(over(b) - p).abs()))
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

/// Where the row goes as the windows change (the Surface Duo's dock): a window opened on one panel
/// while the other is free sends all of it to the free one; both panels free again, a row a window
/// moved (`by_window`) comes back to half each. `had`, `has`: whether (start, end) had a window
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
    /// The images of the apps whose notifications wait, the newest first.
    pub waiting: Vec<String>,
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
    /// An open app's dot, the divider.
    pub dim: Rgb,
    /// The focused app's dot, the dot for waiting notifications.
    pub accent: Rgb,
}

/// The colours on the interface's glass (`tint` None: the home screen) or beside an app of
/// colour `tint`: dark glyphs on a light app, light ones on a dark one. Where the theme's bar is
/// made of something it stays that beside an app too.
pub fn look(tint: Option<[u8; 3]>, p: &Palette, theme: Theme) -> Look {
    match tint.filter(|_| theme.bar_takes_tint()) {
        None => Look {
            fill: p.surface,
            alpha: if theme.glass() { 0.94 } else { 1.0 },
            hairline: match theme {
                Theme::Classic | Theme::Skeuomorphic => None, // its rim is the edge
                Theme::Ink => Some(p.text),
                _ => Some(crate::look::mix(p.surface, p.text, 0.12)),
            },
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
    /// Along the strip: the row moves with the finger.
    Slide,
    /// Out towards the edge: the dock is pushed away ([`crate::thinbar`]).
    Away,
}

/// A finger down on the strip along `edge` at `start`, now at `at` (output-local or global, the
/// same for both): inwards is the drawer's swipe as from the edge, along is a slide; at an angle it
/// is the one it leans to ([`crate::gesture::leans_in`]), never neither.
pub fn classify(edge: Edge, start: (f64, f64), at: (f64, f64)) -> Move {
    let (inwards, along) = crate::gesture::travel_from(edge, start, at);
    let leans_out = crate::gesture::leans_in(-inwards, along);
    if -inwards >= crate::gesture::BACKWARDS_MAX && leans_out {
        return Move::Away;
    }
    let leans_in = crate::gesture::leans_in(inwards, along);
    if inwards >= crate::gesture::HOME_SWIPE_MIN && leans_in {
        return Move::Swipe;
    }
    if along >= SLIDE_MIN && !leans_in && !leans_out {
        return Move::Slide;
    }
    Move::Holding
}

/// Whether a finger that went along the strip from `start` has gone in since, off the strip and
/// further in than along: a thumb's arc, the swipe in after all.
pub fn turned_in(edge: Edge, start: (f64, f64), at: (f64, f64)) -> bool {
    let (inwards, along) = crate::gesture::travel_from(edge, start, at);
    inwards > THICK && inwards >= along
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
/// strip's own depth where the strip shows (`strip`; the keyboard above it, held either way), else
/// the keyboard's own swipe strip.
pub fn nav_depth(strip: Option<f64>) -> f64 {
    strip.unwrap_or(crate::fkplace::NAV_H)
}

/// Whether the strip runs across the panel (along its bottom or top).
pub(crate) fn across(edge: Edge) -> bool {
    matches!(edge, Edge::Bottom | Edge::Top)
}

/// The strip's length.
pub(crate) fn length(edge: Edge, size: (f64, f64)) -> f64 {
    if across(edge) {
        size.0
    } else {
        size.1
    }
}

/// The strip along `edge` of a panel of `size`, `deep` px of it (output-local).
pub fn strip(edge: Edge, size: (f64, f64), deep: f64) -> Rect {
    run_in(edge, size, 0.0, length(edge, size), deep)
}

/// The part of the whole dock's strip from `a` to `a + len` along it (output-local).
fn run(edge: Edge, size: (f64, f64), a: f64, len: f64) -> Rect {
    run_in(edge, size, a, len, THICK)
}

/// The same of a strip `deep` px deep.
pub(crate) fn run_in(edge: Edge, size: (f64, f64), a: f64, len: f64, deep: f64) -> Rect {
    let (w, h) = size;
    match edge {
        Edge::Bottom => Rect::new(a, h - deep, len, deep),
        Edge::Top => Rect::new(a, 0.0, len, deep),
        Edge::Right => Rect::new(w - deep, a, deep, len),
        Edge::Left => Rect::new(0.0, a, deep, len),
    }
}

/// A square of side `s` centred in `r`.
pub(crate) fn centred(r: Rect, s: f64) -> Rect {
    let (cx, cy) = r.center();
    Rect::new(cx - s / 2.0, cy - s / 2.0, s, s)
}

/// An app's icon on a strip with slots `step` long: down a side, where the dots come between the
/// icons, a little smaller in a tight row.
fn icon_size(edge: Edge, step: f64) -> f64 {
    if across(edge) {
        ICON
    } else {
        ICON.min(step - 13.0)
    }
}

/// The mark under an open app's `icon`: a dot, the focused one's drawn out, as Doors 11 has
/// them. Under the icon down a side too.
fn dot(icon: Rect, focused: bool) -> Rect {
    let long = if focused { DOT_LONG } else { DOT };
    Rect::new(icon.center().0 - long / 2.0, icon.y + icon.h + 2.5, long, DOT)
}

/// The apps of a row that holds `holds`: an open one before a favourite that is not (the last of
/// those go), then the ones used last (`recent`, the last first).
fn make_room(mut apps: Vec<AppItem>, holds: usize, recent: &[String]) -> Vec<AppItem> {
    let age = |a: &AppItem| recent.iter().position(|r| *r == a.id).unwrap_or(recent.len());
    while apps.len() > holds {
        let idle = apps.iter().rposition(|a| !a.running);
        let oldest = || (0..apps.len()).max_by_key(|i| age(&apps[*i]));
        let Some(out) = idle.or_else(oldest) else {
            break;
        };
        apps.remove(out);
    }
    apps
}

/// The status' length along a strip on `edge`.
fn status_len(edge: Edge) -> f64 {
    if across(edge) {
        STATUS_ACROSS
    } else {
        STATUS_DOWN
    }
}

/// A piece of the status.
enum Piece {
    Glyph(Glyph),
    Clock,
}

/// The time in two: "5:55" and "PM"; on 24 hours the second is empty.
pub(crate) fn clock_halves(clock: &str) -> (&str, &str) {
    clock.split_once(' ').unwrap_or((clock, ""))
}

/// How long the time is along the strip: AM or PM goes after it across, under it down a side.
fn clock_len(edge: Edge, clock: &str) -> f64 {
    match (across(edge), clock_halves(clock).1.is_empty()) {
        (true, true) => 48.0,
        (true, false) => 74.0,
        (false, true) => 22.0,
        (false, false) => 22.0 + HALF_LINE,
    }
}

/// The status' pieces from the strip's far end inwards, each with the length it takes: the time,
/// the battery, the network.
fn pieces(edge: Edge, status: &Status) -> Vec<(f64, Piece)> {
    let link = match status.link {
        Link::Wifi => Some(Glyph::Wifi),
        Link::Mobile => Some(Glyph::Signal),
        Link::None => None,
    };
    let gap = if across(edge) { 10.0 } else { 8.0 };
    let clock = clock_len(edge, &status.clock);
    let mut out = vec![(clock + if across(edge) { 8.0 } else { 10.0 }, Piece::Clock)];
    out.extend(status.battery.map(|p| (GLYPH + gap, Piece::Glyph(battery_glyph(p)))));
    out.extend(link.map(|g| (GLYPH + gap - if across(edge) { 4.0 } else { 0.0 }, Piece::Glyph(g))));
    out
}

/// How far from the strip's far end's margin the status' pieces reach.
fn pieces_len(edge: Edge, status: &Status) -> f64 {
    4.0 + pieces(edge, status).iter().map(|(l, _)| l).sum::<f64>()
}

/// The length of `n` waiting apps' icons with their line.
fn waiting_len(n: usize) -> f64 {
    match n {
        0 => 0.0,
        n => WAIT_LINE + n as f64 * (WAIT_ICON + WAIT_GAP) - WAIT_GAP,
    }
}

/// How much longer than [`status_len`] `n` waiting apps' icons make the status along `edge`
/// ([`Track::waiting`]).
fn waiting_extra(edge: Edge, status: &Status, n: usize) -> f64 {
    (pieces_len(edge, status) + waiting_len(n) - status_len(edge)).max(0.0)
}

/// How many of `n` waiting apps' icons go between the status' pieces and what `layout` has
/// nearest to them, clear of it by [`WAIT_GAP`].
fn waiting_fit(edge: Edge, size: (f64, f64), layout: &Layout, status: &Status, n: usize) -> usize {
    let Some(at) = layout.status else {
        return 0;
    };
    let things = || {
        let buttons = layout.launcher.iter().chain(&layout.tasks).copied();
        buttons.chain(layout.apps.iter().map(|(_, a)| *a))
    };
    let used = pieces_len(edge, status);
    let room = if across(edge) {
        let near = things().map(|a| a + layout.slot).fold(0.0, f64::max);
        at + status_len(edge) - used - near
    } else {
        things().fold(length(edge, size), f64::min) - at - used
    };
    (0..=n).rev().find(|n| waiting_len(*n) + WAIT_GAP <= room + 1e-6).unwrap_or(0)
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

/// The glyphs a strip showing `layout` draws with `status`.
pub fn glyphs(layout: &Layout, status: &Status) -> Vec<Glyph> {
    let mut out = Vec::new();
    out.extend(layout.launcher.map(|_| Glyph::Launcher));
    out.extend(layout.tasks.map(|_| Glyph::Tasks));
    if layout.status.is_some() {
        match status.link {
            Link::Wifi => out.push(Glyph::Wifi),
            Link::Mobile => out.push(Glyph::Signal),
            Link::None => {}
        }
        out.extend(status.battery.map(battery_glyph));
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

/// The strip itself, `deep` px of it along `edge` of a panel of `size`, what is on it drawn over it;
/// `over`: how much of the shadow of one out over an app shows ([`crate::thinbar`]).
pub fn ground(edge: Edge, size: (f64, f64), deep: f64, look: &Look, over: f32) -> Vec<Item> {
    let mut items = Vec::new();
    let s = strip(edge, size, deep);
    if over > 0.0 {
        items.push(Item::Shadow { rect: s, radius: 0.0, soft: 28.0, alpha: 0.34 * over });
    }
    items.push(Item::Box {
        rect: s,
        radius: 0.0,
        fill: look.fill,
        alpha: look.alpha,
        edge: None,
        skin: Skin::Bar,
    });
    if let Some(line) = look.hairline {
        let inner = match edge {
            Edge::Bottom => Rect::new(s.x, s.y, s.w, 1.0),
            Edge::Top => Rect::new(s.x, s.y + s.h - 1.0, s.w, 1.0),
            Edge::Right => Rect::new(s.x, s.y, 1.0, s.h),
            Edge::Left => Rect::new(s.x + s.w - 1.0, s.y, 1.0, s.h),
        };
        items.push(Item::Box {
            rect: inner,
            radius: 0.0,
            fill: line,
            alpha: 1.0,
            edge: None,
            skin: Skin::Plain,
        });
    }
    items
}

/// What is on the strip of a panel of `size` with its absolute bottom at `edge`, showing `layout`
/// (with `apps` the list its indices point into): what it draws (back to front) and where it takes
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
    let len = length(edge, size);
    let step = layout.slot;
    // a touch is taken where most of a thing shows (one crossing the hinge: where more of it is)
    let here = |a: f64| (0.0..=len).contains(&(a + step / 2.0));
    if layout.grip > 0.0 {
        // a strip left bare: a short pill to bring the row back by
        let slot = run(edge, size, len / 2.0 - 18.0, 36.0);
        let (cx, cy) = slot.center();
        let pill = if across(edge) {
            Rect::new(cx - 18.0, cy - 2.0, 36.0, 4.0)
        } else {
            Rect::new(cx - 2.0, cy - 18.0, 4.0, 36.0)
        };
        items.push(Item::Box {
            rect: pill,
            radius: 2.0,
            fill: look.dim,
            alpha: 0.6 * layout.grip,
            edge: None,
            skin: Skin::Plain,
        });
    }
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
        Item::Box { rect, radius: 8.0, fill: plate_fill, alpha: 1.0, edge: None, skin: Skin::Card }
    };
    for (at, glyph, hit) in
        [(layout.launcher, Glyph::Launcher, Hit::Launcher), (layout.tasks, Glyph::Tasks, Hit::Tasks)]
    {
        let Some(a) = at else {
            continue;
        };
        let slot = run(edge, size, a, step);
        if hit == Hit::Launcher && status.drawer {
            items.push(plate(slot, PLATE.min(step)));
        }
        items.push(image(centred(slot, GLYPH), glyph_key(glyph)));
        if here(a) {
            hits.push((slot, hit));
        }
    }
    if let Some(a) = layout.divider {
        let gap = run(edge, size, a, DIVIDER);
        let (cx, cy) = gap.center();
        let line = if across(edge) {
            Rect::new(cx - 0.5, cy - 11.0, 1.0, 22.0)
        } else {
            Rect::new(cx - 11.0, cy - 0.5, 22.0, 1.0)
        };
        items.push(Item::Box {
            rect: line,
            radius: 0.0,
            fill: look.dim,
            alpha: 0.5,
            edge: None,
            skin: Skin::Plain,
        });
    }
    for &(i, a) in &layout.apps {
        let Some(app) = apps.get(i) else {
            continue;
        };
        let slot = run(edge, size, a, step);
        let icon = centred(slot, icon_size(edge, step));
        items.push(image(icon, app_key(&app.id)));
        if app.running {
            items.push(Item::Box {
                rect: dot(icon, app.focused),
                radius: DOT / 2.0,
                fill: if app.focused { look.accent } else { look.dim },
                alpha: 1.0,
                edge: None,
                skin: Skin::Plain,
            });
        }
        if here(a) {
            hits.push((slot, Hit::App(app.id.clone())));
        }
    }
    if let Some(at) = layout.status {
        let icons = waiting_fit(edge, size, layout, status, status.waiting.len());
        let long = status_len(edge).max(pieces_len(edge, status) + waiting_len(icons) + 4.0);
        // from the far end inwards: `d` px from it, `len` long
        let from_end = |d: f64, len: f64| {
            let a = if across(edge) { at + status_len(edge) - d - len } else { at + d };
            run(edge, size, a, len)
        };
        let whole = from_end(0.0, long);
        if status.shade {
            items.push(plate(whole, long - 4.0));
        }
        hits.push((whole, Hit::Status));
        let mut d = 4.0;
        for (step, piece) in pieces(edge, status) {
            match piece {
                Piece::Glyph(g) => {
                    items.push(image(centred(from_end(d, GLYPH), GLYPH), glyph_key(g)));
                }
                Piece::Clock => {
                    let long = clock_len(edge, &status.clock);
                    let mut text = |d: f64, len: f64, text: &str, size: f64| {
                        let (rect, text) = (from_end(d, len), text.to_owned());
                        items.push(Item::Text { rect, text, size, colour: look.fg });
                    };
                    match clock_halves(&status.clock) {
                        (hm, half) if !across(edge) && !half.is_empty() => {
                            text(d, long - HALF_LINE, hm, CLOCK_TEXT);
                            text(d + long - HALF_LINE, HALF_LINE, half, HALF_TEXT);
                        }
                        _ => text(d, long, &status.clock, CLOCK_TEXT),
                    }
                }
            }
            d += step;
        }
        if icons > 0 {
            let (cx, cy) = from_end(d - 2.0, WAIT_LINE).center();
            let line = if across(edge) {
                Rect::new(cx - 0.5, cy - 9.0, 1.0, 18.0)
            } else {
                Rect::new(cx - 9.0, cy - 0.5, 18.0, 1.0)
            };
            items.push(Item::Box {
                rect: line,
                radius: 0.0,
                fill: look.dim,
                alpha: 0.5,
                edge: None,
                skin: Skin::Plain,
            });
            d += WAIT_LINE;
            for key in &status.waiting[..icons] {
                items.push(image(centred(from_end(d, WAIT_ICON), WAIT_ICON), key.clone()));
                d += WAIT_ICON + WAIT_GAP;
            }
        } else if !status.waiting.is_empty() {
            let rect = centred(from_end(d, 8.0), 7.0);
            items.push(Item::Box {
                rect,
                radius: 3.5,
                fill: look.accent,
                alpha: 1.0,
                edge: None,
                skin: Skin::Plain,
            });
        }
    }
    (items, hits)
}

/// A strip as it is drawn now.
#[derive(Debug, Clone, Default)]
pub struct Strip {
    /// The strip itself ([`ground`]).
    pub ground: Vec<Item>,
    /// The dock's things ([`view`]), and how much they show.
    pub dock: (Vec<Item>, f32),
    /// The thin line's ([`crate::thinbar::line`]), the same.
    pub line: (Vec<Item>, f32),
}

/// The render elements of `strip` on `output` at `scale`, front first.
pub fn elements(
    painter: &mut crate::paint::Painter,
    renderer: &mut GlesRenderer,
    output: &str,
    strip: &Strip,
    scale: f64,
) -> Vec<Element> {
    let mut out = Vec::new();
    for (name, items, shows) in [
        ("dock", &strip.dock.0, strip.dock.1),
        ("line", &strip.line.0, strip.line.1),
        ("ground", &strip.ground, 1.0),
    ] {
        if !items.is_empty() && shows > 0.0 {
            let key = format!("taskbar/{output}/{name}");
            out.extend(painter.elements_alpha(renderer, &key, items, scale, None, shows));
        }
    }
    out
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
    /// Where the row rests along the two strips.
    pub split: Split,
    /// A window put it there (both panels free again, it comes back to half each).
    pub by_window: bool,
    /// How much longer the waiting apps' icons make the status ([`Track::waiting`]): the apps
    /// beside it make room on a spring.
    pub waiting: Option<crate::spring::Spring>,
    /// On its way to its rest: how much of it is over on the end strip ([`Split::over`]).
    pub moving: Option<crate::spring::Spring>,
    /// A finger moving them.
    pub drag: Option<Drag>,
    /// How many apps the two strips held at the last frame.
    pub count: usize,
    /// The two strips as one track at the last frame (None: one panel).
    pub track: Option<Track>,
    /// Which panels had a window when last looked at ([`follow_split`]).
    pub occupied: Vec<(String, bool)>,
    /// How each panel's strip is between the thin line and the dock ([`crate::thinbar`]).
    pub opening: HashMap<String, crate::thinbar::Opening>,
    /// The panel whose dock is out of the line over its app.
    pub out_over: Option<String>,
    /// A finger pushing the dock away.
    pub push: Option<crate::thinbar::Push>,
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
    /// How much of the row was on the end strip then ([`Split::over`]).
    pub from: f64,
    /// And now.
    pub p: f64,
    /// When it last moved and how far along the device it had gone then.
    pub last: (Instant, f64),
    /// Its speed, px a second along the device towards the end.
    pub speed: f64,
    /// The touch it was before it went along the strip.
    pub held: crate::state::HeldTouch,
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
        let blocked = self.lock.locked || self.ambient.is_some() || self.handle_room(output) <= 0;
        if blocked {
            return false;
        }
        let fullscreen =
            self.output_by_name(output).is_some_and(|o| crate::render::fullscreen_in_front(&self.space, &o));
        strip_shows(blocked, self.taskbar_room(output), fullscreen)
    }

    /// Whether a window (not minimised) is on `output`, spanned ones on both.
    pub(crate) fn taskbar_window_on(&self, output: &str) -> bool {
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

    /// How much of the row is over on the end strip now ([`Split::over`]; between two rests' while
    /// it moves).
    fn taskbar_p(&self, now: Instant) -> f64 {
        let n = self.taskbar.count;
        let p = match (&self.taskbar.drag, self.taskbar.moving) {
            (Some(d), _) => d.p,
            (None, Some(s)) if !s.done(now) => s.value(now),
            _ => self.taskbar.split.over(n) as f64,
        };
        p.clamp(0.0, Split::End.over(n) as f64)
    }

    /// Whether the row is on its way to its rest (another frame wanted).
    pub fn taskbar_animating(&self) -> bool {
        let now = Instant::now();
        [self.taskbar.moving, self.taskbar.waiting].into_iter().flatten().any(|s| !s.done(now))
            || self.taskbar.opening.values().any(|o| o.moving(now))
    }

    /// [`Track::waiting`] now, on its way to `want`.
    fn taskbar_make_room(&mut self, want: f64, now: Instant) -> f64 {
        use crate::spring::{Params, Spring};
        let Some(s) = self.taskbar.waiting.as_mut() else {
            self.taskbar.waiting = Some(Spring::at(want, now, Params::SNAPPY));
            return want;
        };
        if (s.to - want).abs() > 0.5 {
            s.retarget(want, now);
            self.queue_redraw_all();
        }
        self.taskbar.waiting.map_or(want, |s| s.value(now))
    }

    /// The row to the rest `to` on a spring, from where it is (carried on at `speed`, px a
    /// second along the device towards the end).
    fn taskbar_move_to(&mut self, to: Split, speed: f64, by_window: bool) {
        let now = Instant::now();
        let from = self.taskbar_p(now);
        self.taskbar.drag = None;
        self.taskbar.split = to;
        self.taskbar.by_window = by_window;
        let n = self.taskbar.count;
        let target = to.over(n) as f64;
        // the finger's speed in apps a second, where they are
        const DT: f64 = 1.0 / 60.0;
        let velocity = self.taskbar.track.map_or(0.0, |t| (advance(&t, n, from, speed * DT) - from) / DT);
        self.taskbar.moving = Some(crate::spring::Spring::moving(from, velocity, target, now, MOVE));
        self.queue_redraw_all();
    }

    /// A finger held on a strip (`held`) went along it (from `at`, global): from now on the row
    /// moves with it ([`towards_end`], [`advance`]). False on one panel alone: there is no other
    /// strip to move it to.
    pub fn taskbar_drag_start(
        &mut self,
        slot: u32,
        held: &crate::state::HeldTouch,
        at: Point<f64, Logical>,
    ) -> bool {
        if self.taskbar_panels().len() < 2 {
            return false;
        }
        let output = held.output.as_str();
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
            held: held.clone(),
        });
        tracing::info!(output, from, "taskbar: a finger moves the apps");
        true
    }

    /// The touch the finger moving the apps was, if at `at` (global) it has gone in off the strip
    /// ([`turned_in`]).
    pub fn taskbar_drag_turned_in(
        &self,
        slot: u32,
        at: Point<f64, Logical>,
    ) -> Option<crate::state::HeldTouch> {
        let d = self.taskbar.drag.as_ref().filter(|d| d.slot == slot)?;
        turned_in(d.held.held.edge, (d.held.start.x, d.held.start.y), (at.x, at.y)).then(|| d.held.clone())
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

    /// The apps on the strip: the favourites, then the other open ones in the order they came
    /// (one brought to the front keeps its place); with the open ones' IDs, the last used first.
    fn taskbar_apps(&self) -> (Vec<AppItem>, Vec<String>) {
        let list = self.dock_app_list();
        let ids_of = |w: &smithay::desktop::Window| {
            let id = crate::state::app_id_and_title(w).0.unwrap_or_default();
            crate::apps::match_window(&list, &id)
        };
        let focused = self.focused_window().and_then(|w| ids_of(&w));
        let mut open: Vec<(u64, String)> = Vec::new();
        for w in self.space.elements().rev() {
            if let Some(id) = ids_of(w) {
                let came = crate::state::window_data(w).id;
                match open.iter_mut().find(|(_, o)| *o == id) {
                    Some(o) => o.0 = o.0.min(came),
                    None => open.push((came, id)),
                }
            }
        }
        let recent: Vec<String> = open.iter().map(|(_, id)| id.clone()).collect();
        open.sort();
        let item = |id: &String| AppItem {
            id: id.clone(),
            running: recent.contains(id),
            focused: focused.as_ref() == Some(id),
        };
        let pinned = self.dock_favourites();
        let others = open.iter().map(|(_, id)| id).filter(|id| !pinned.contains(id));
        (pinned.iter().chain(others).map(item).collect(), recent)
    }

    /// The status now (the waiting apps' images aside: the strip that shows them has them made).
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
            crate::shadestate::clock()
        } else {
            self.taskbar.clock.clone()
        };
        Status {
            clock,
            battery: r.battery,
            link,
            waiting: Vec::new(),
            drawer: self.dock_up(),
            shade: self.shade_open(),
        }
    }

    /// The clock's timer: a frame when the minute turns ([`clock_wait`]).
    fn taskbar_tick(&mut self) {
        if self.taskbar.ticking {
            return;
        }
        self.taskbar.ticking = true;
        self.taskbar.clock = crate::shadestate::clock();
        let wait = || clock_wait(std::time::UNIX_EPOCH.elapsed().unwrap_or_default());
        let inserted = self.loop_handle.insert_source(Timer::from_duration(wait()), move |_, _, state| {
            let now = crate::shadestate::clock();
            if now != state.taskbar.clock {
                state.taskbar.clock = now;
                if !state.taskbar.hits.is_empty() {
                    state.queue_redraw_all();
                }
            }
            TimeoutAction::ToDuration(wait())
        });
        if let Err(err) = inserted {
            tracing::warn!(?err, "taskbar: no clock");
        }
    }

    /// The image of `g` drawn `px` square in `rgb`, made when it is not there yet: its key.
    fn taskbar_glyph(&mut self, g: Glyph, px: u32, rgb: [u8; 3]) -> String {
        let key = crate::lineicons::key(g, px, rgb);
        if !self.dock_has_image(&key) {
            if let Some(pixels) = crate::lineicons::render(g, px, rgb) {
                self.dock_set_image(&key, &pixels, (px as i32, px as i32));
            }
        }
        key
    }

    /// What the strip draws on `output` this frame (nothing where it does not show): the images it
    /// needs made or asked for, its touch areas kept.
    pub fn taskbar_plan(&mut self, output: &str) -> Strip {
        self.taskbar.hits.remove(output);
        if !self.taskbar_shows(output) {
            return Strip::default();
        }
        let panels = self.taskbar_panels();
        let Some(part) = parts(&panels).into_iter().find(|(n, _)| n == output).map(|(_, p)| p) else {
            return Strip::default();
        };
        let Some(&(_, rect)) = panels.iter().find(|(n, _)| n == output) else {
            return Strip::default();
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
        let (mut apps, recent) = self.taskbar_apps();
        let mut status = self.taskbar_status();
        let waiting = self.shade_waiting();
        let (open, over) = self.taskbar_opening(output, now);
        // two panels: the apps along both strips as split now; one, or out over an app: all that
        // fit on it
        let all = apps.clone();
        let mut layout = match Self::taskbar_ends(&panels) {
            Some(((start, srect), (end, erect))) => {
                let (sedge, eedge) = (self.home_edge(&start), self.home_edge(&end));
                let icons = waiting_extra(eedge, &status, waiting.len());
                let track = Track {
                    start: length(sedge, (srect.w, srect.h)),
                    gap: crate::layout::HINGE_GAP_PX as f64 / scale,
                    end: length(eedge, (erect.w, erect.h)),
                    status: status_len(eedge),
                    waiting: self.taskbar_make_room(icons, now),
                };
                apps = make_room(apps, track.holds(), &recent);
                self.taskbar.count = apps.len();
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
                let fits = layout_one(edge, (rect.w, rect.h), part, apps.len()).apps.len();
                apps = make_room(apps, fits, &recent);
                layout_one(edge, (rect.w, rect.h), part, apps.len())
            }
        };
        if over {
            let fits = layout_one(edge, (rect.w, rect.h), Part::Both, all.len()).apps.len();
            apps = make_room(all, fits, &recent);
            layout = layout_one(edge, (rect.w, rect.h), Part::Both, apps.len());
        }
        // the app's colour beside the strip while an app is on the panel
        let app_here = self.taskbar_window_on(output);
        let tint =
            app_here.then(|| self.handle_tints.iter().find(|(o, _)| o == output).map(|(_, c)| *c)).flatten();
        let look = look(tint, &crate::look::palette(), crate::look::theme());
        let size = (rect.w, rect.h);
        let mut strip = Strip::default();
        let (dock_shows, line_shows) = crate::thinbar::shows(open);
        let mut line_hits = Vec::new();
        if line_shows > 0.0 {
            let (items, hits) =
                self.taskbar_line(edge, size, holds_status(part), &status, &waiting, &look, scale);
            strip.line = (items, line_shows);
            line_hits = hits;
        }
        // a line in the app's colour is told from the app by a hairline
        let hairline = look.hairline.or((open < 1.0).then(|| crate::look::mix(look.fill, look.fg, 0.1)));
        let shadow = if over { open as f32 } else { 0.0 };
        let deep = crate::thinbar::depth(open);
        strip.ground = ground(edge, size, deep, &Look { hairline, ..look }, shadow);
        if dock_shows <= 0.0 {
            self.taskbar.hits.insert(output.to_owned(), line_hits);
            return strip;
        }
        let fg = bytes(look.fg);
        let glyph_px = (GLYPH * scale).round().max(1.0) as u32;
        for g in glyphs(&layout, &status) {
            self.taskbar_glyph(g, glyph_px, fg);
        }
        if layout.status.is_some() {
            let px = (WAIT_ICON * scale).round().max(1.0) as u32;
            status.waiting = waiting
                .iter()
                .map(|icon| match icon {
                    Some(name) => self.shade_want_waiting(name, px, fg),
                    None => self.taskbar_glyph(Glyph::Bell, px, fg),
                })
                .collect();
        }
        let icon_px = (icon_size(edge, layout.slot) * scale).round().max(1.0) as u32;
        let ids: Vec<String> =
            layout.apps.iter().filter_map(|(i, _)| apps.get(*i)).map(|a| a.id.clone()).collect();
        let app_key = self.dock_want_icons(&ids, icon_px);
        let (mut items, mut hits) =
            view(edge, size, &layout, &apps, &status, &look, &|id| app_key(id), &|g| {
                crate::lineicons::key(g, glyph_px, fg)
            });
        // its things go out with its edge
        let (dx, dy) = crate::thinbar::shifted(edge, open);
        let by = |r: &mut Rect| *r = Rect::new(r.x + dx, r.y + dy, r.w, r.h);
        items.iter_mut().for_each(|i| by(i.rect_mut()));
        hits.iter_mut().for_each(|(r, _)| by(r));
        strip.dock = (items, dock_shows);
        self.taskbar.hits.insert(output.to_owned(), if open > 0.5 { hits } else { line_hits });
        strip
    }

    /// The thin line's things on a panel of `size` ([`crate::thinbar::line`]), their images made.
    #[allow(clippy::too_many_arguments)] // the line, what it holds, how it looks
    fn taskbar_line(
        &mut self,
        edge: Edge,
        size: (f64, f64),
        has_status: bool,
        status: &Status,
        waiting: &[Option<String>],
        look: &Look,
        scale: f64,
    ) -> (Vec<Item>, Vec<(Rect, Hit)>) {
        let fg = bytes(look.fg);
        let px = |s: f64| (s * scale).round().max(1.0) as u32;
        let (glyph, wait) = (px(crate::thinbar::PICTURES.0), px(crate::thinbar::PICTURES.1));
        let mut icons = Vec::new();
        if has_status {
            for g in crate::thinbar::glyphs(edge, status) {
                self.taskbar_glyph(g, glyph, fg);
            }
            for icon in waiting {
                icons.push(match icon {
                    Some(name) => self.shade_want_waiting(name, wait, fg),
                    None => self.taskbar_glyph(Glyph::Bell, wait, fg),
                });
            }
        }
        let status = has_status.then_some((status, icons.as_slice()));
        crate::thinbar::line(edge, size, status, look, &|g| crate::lineicons::key(g, glyph, fg))
    }

    /// What the strip has at `at` (global logical px) on `output`, where it shows.
    pub fn taskbar_at(&self, output: &str, at: Point<f64, Logical>) -> Option<Hit> {
        let hits = self.taskbar.hits.get(output)?;
        let o = self.output_by_name(output)?;
        let g = self.space.output_geometry(&o)?;
        let (x, y) = (at.x - g.loc.x as f64, at.y - g.loc.y as f64);
        let deep = crate::thinbar::depth(self.taskbar_open_now(output));
        if !strip(self.home_edge(output), (g.size.w as f64, g.size.h as f64), deep).contains(x, y) {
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
        let deep = crate::thinbar::depth(self.taskbar_open_now(output));
        strip(self.home_edge(output), (g.size.w as f64, g.size.h as f64), deep)
            .contains(at.x - g.loc.x as f64, at.y - g.loc.y as f64)
    }

    /// A tap on the strip.
    pub fn taskbar_tap(&mut self, output: &str, hit: Hit) {
        tracing::info!(output, ?hit, "taskbar tap");
        if hit == Hit::Line {
            self.shade_close("the taskbar");
            return self.taskbar_out(output);
        }
        self.feel("tap");
        self.taskbar_back_in("something on it picked");
        if hit != Hit::Status {
            self.shade_close("the taskbar");
        }
        // multitasking goes for whatever was asked for; its own button puts it away again
        let was_open = self.taskview.open;
        self.overview_close("the taskbar");
        match hit {
            Hit::Launcher => {
                if self.dock_up() {
                    self.dock_hide("the taskbar's button");
                } else {
                    self.drawer_open(output);
                }
            }
            Hit::Tasks if was_open => {}
            Hit::Tasks => {
                // on the screen whose button it was (side by side it is on one: overview::folio_mode)
                self.taskview.summoned = Some(output.to_owned());
                self.dock_vanish("multitasking from the taskbar");
                self.overview_open("taskbar");
            }
            Hit::App(id) => self.dock_launch(&id, output),
            Hit::Status => {
                if self.shade_on(output) {
                    self.shade_close("the taskbar's status");
                } else {
                    self.shade_open_now(output);
                }
            }
            Hit::Line => {}
        }
        self.queue_redraw_all();
    }
}

/// How long the clock waits at `now` (since the epoch): to just after the minute turns, as Folio's
/// large clock does, at most 5 s (a phone that slept is soon right again).
fn clock_wait(now: Duration) -> Duration {
    let into = Duration::new(now.as_secs() % 60, now.subsec_nanos());
    (Duration::from_secs(60) - into + Duration::from_millis(20)).min(Duration::from_secs(5))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(id: &str, running: bool, focused: bool) -> AppItem {
        AppItem { id: id.into(), running, focused }
    }

    fn status() -> Status {
        Status { clock: "10:24".into(), battery: Some(76), link: Link::Wifi, ..Status::default() }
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
        Track { start: 538.0, gap: 26.0, end: 538.0, status: STATUS_DOWN, waiting: 0.0 }
    }

    #[test]
    fn the_clock_wakes_as_the_minute_turns() {
        let at =
            |s: u64, ms: u64| clock_wait(Duration::from_secs(1_765_600_020 + s) + Duration::from_millis(ms));
        assert_eq!(at(0, 0), Duration::from_secs(5));
        assert_eq!(at(57, 500), Duration::from_millis(2520));
        assert_eq!(at(59, 990), Duration::from_millis(30));
        assert_eq!(at(60, 10), Duration::from_secs(5));
    }

    #[test]
    fn by_default_the_apps_split_half_and_half_with_one_launcher() {
        // the owner, 2026-12-12: "by default the dock should split the apps like we see in mockup
        // 3 (but only 1 app launcher icon). the states should be 6-0, 3-3 (or half) and 0-6"
        assert_eq!(Split::default(), Split::Half);
        assert_eq!([Split::Start, Split::Half, Split::End].map(|s| s.over(6)), [0, 3, 7]);
        assert_eq!(Split::Half.over(5), 2, "odd: the start keeps the one over");
        let t = track_stacked();
        let (start, end) = split_layouts(&t, 6, Split::Half.over(6) as f64, (true, false));
        assert!(start.launcher.is_some() && start.tasks.is_some());
        assert!(end.launcher.is_none() && end.tasks.is_none(), "one launcher");
        assert_eq!(start.apps.iter().map(|(i, _)| *i).collect::<Vec<_>>(), vec![0, 1, 2]);
        assert_eq!(end.apps.iter().map(|(i, _)| *i).collect::<Vec<_>>(), vec![3, 4, 5]);
        assert!(end.status.is_some() && start.status.is_none());
        // all here, all there
        let (start, end) = split_layouts(&t, 6, 0.0, (true, false));
        assert_eq!((start.apps.len(), end.apps.len()), (6, 0));
        assert!(start.divider.is_some());
        assert_eq!((start.grip, end.grip), (0.0, 0.0));
    }

    #[test]
    fn the_launcher_and_multitasking_go_to_the_side_with_the_apps() {
        // the owner, 2026-12-13: "swiping to the side should bring the app launcher button and
        // multitasking button"
        let t = track_stacked();
        let (start, end) = split_layouts(&t, 6, Split::End.over(6) as f64, (true, false));
        assert_eq!((start.apps.len(), end.apps.len()), (0, 6));
        assert!(start.launcher.is_none() && start.tasks.is_none() && start.divider.is_none());
        let (launcher, tasks) = (end.launcher.unwrap(), end.tasks.unwrap());
        // the same order along the device: the launcher nearest the hinge (down), then up to the time
        assert!(launcher > tasks && end.apps.iter().all(|(_, a)| *a < tasks), "{end:?}");
        assert!(end.divider.is_some() && end.status.is_some());
        // the strip they left is bare but for a grip to bring them back by
        assert_eq!((start.grip, end.grip), (1.0, 0.0));
        // with no apps at all the buttons still go over, and come back
        assert_eq!([Split::Start, Split::Half, Split::End].map(|s| s.over(0)), [0, 0, 1]);
        let (start, end) = split_layouts(&t, 0, 1.0, (true, false));
        assert!(start.launcher.is_none() && end.launcher.is_some() && end.divider.is_none());
        assert_eq!(settle(0.2, 0, FLING_MIN), Split::End);
        assert_eq!(settle(1.0, 0, -FLING_MIN), Split::Half, "back by the default rest");
        // on their way over the hinge a button is on both strips, taken on the one it is more on
        let both = (0..=700).map(|s| split_layouts(&t, 6, s as f64 / 100.0, (true, false)));
        assert!(both.into_iter().any(|(a, b)| a.launcher.is_some() && b.launcher.is_some()));
    }

    #[test]
    fn the_bare_strip_has_a_grip_and_takes_no_taps() {
        let (ak, gk) = keys();
        let look = look(None, &Palette::AFFLUENT, Theme::Affluent);
        let bare = Layout { grip: 1.0, ..Layout::default() };
        let (items, hits) = view(Edge::Right, (757.0, 538.0), &bare, &[], &status(), &look, &ak, &gk);
        assert!(hits.is_empty() && images(&items).is_empty());
        let s = strip(Edge::Right, (757.0, 538.0), THICK);
        let grip = items.iter().find_map(|i| match i {
            Item::Box { rect, radius, .. } if *radius > 0.0 => Some(*rect),
            _ => None,
        });
        let g = grip.expect("a grip");
        assert!(g.h > g.w && s.contains(g.center().0, g.center().1) && (g.center().1 - 269.0).abs() < 1.0);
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
        assert!((at(p).buttons - at(3.0).buttons - 100.0).abs() < 1e-6, "the buttons with them");
        assert_eq!(advance(&t, 6, 3.0, 5000.0), 7.0);
        assert_eq!(advance(&t, 6, 3.0, -5000.0), 0.0);
        assert!(advance(&t, 0, 0.0, 300.0) > 0.0, "the buttons alone");
        // a whole sweep: everything only ever goes the finger's way, smoothly, and the apps
        // going over are on both strips as they cross the hinge
        let mut last = at(0.0);
        let mut over_the_hinge = false;
        for step in 1..=700 {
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
        let t = Track { start: 538.0, gap: 26.0, end: 538.0, status: STATUS_ACROSS, waiting: 0.0 };
        let (start, end) = split_layouts(&t, 6, 3.0, (false, true));
        assert!(start.launcher.unwrap() < start.apps[0].1);
        assert!((end.status.unwrap() - (538.0 - MARGIN - STATUS_ACROSS)).abs() < 1e-9);
    }

    #[test]
    fn either_strip_alone_holds_the_buttons_and_six_apps() {
        // all of them, the buttons too, go to one strip at either end of the swipe
        for (status, outward) in [(STATUS_DOWN, (true, false)), (STATUS_ACROSS, (false, true))] {
            let t = Track { start: 538.0, gap: 26.0, end: 538.0, status, waiting: 0.0 };
            let n = t.holds();
            assert!(n >= 6, "6-0 and 0-6: {n}");
            let slot = t.slot(n);
            assert!((SLOT_MIN..=SLOT).contains(&slot) && slot >= ICON + 8.0);
            assert_eq!(t.slot(4), SLOT, "room to spare: as wide as ever");
            for split in [Split::Start, Split::Half, Split::End] {
                let (start, end) = split_layouts(&t, n, split.over(n) as f64, outward);
                for l in [&start, &end] {
                    let mut at: Vec<f64> = l.apps.iter().map(|(_, a)| *a).collect();
                    at.extend(l.launcher.iter().chain(&l.tasks));
                    at.sort_by(f64::total_cmp);
                    assert!(at.windows(2).all(|w| w[1] - w[0] >= slot - 1e-9), "no overlap: {at:?}");
                    for a in &at {
                        assert!(*a >= MARGIN - 1e-9 && *a + slot <= 538.0 - MARGIN + 1e-9, "{a}");
                        if let Some(s) = l.status {
                            assert!(*a >= s + status + MARGIN - 1e-9 || *a + slot <= s - MARGIN + 1e-9);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_fling_carries_the_apps_on_to_the_next_rest() {
        // let go slowly: the nearest rest
        assert_eq!(settle(3.0, 6, 0.0), Split::Half);
        assert_eq!(settle(3.4, 6, 0.0), Split::Half);
        assert_eq!(settle(5.6, 6, 0.0), Split::End);
        assert_eq!(settle(1.4, 6, -100.0), Split::Start);
        assert_eq!(settle(3.3, 6, 100.0), Split::Half, "too slow to be a fling");
        // flung (as Android's pages): the next rest the way it went, however little it moved
        assert_eq!(settle(3.3, 6, FLING_MIN), Split::End);
        assert_eq!(settle(3.0, 6, FLING_MIN), Split::End, "a flick from a rest");
        assert_eq!(settle(2.8, 6, -FLING_MIN), Split::Start);
        assert_eq!(settle(5.0, 6, -900.0), Split::Half, "one rest at a time");
        assert_eq!(settle(7.0, 6, 900.0), Split::End, "nowhere further");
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
        use crate::gesture::HOME_SWIPE_MIN as SWIPE_MIN;
        // stacked: the strip down the right edge; inwards is to the left, along is up and down
        let start = (740.0, 300.0);
        assert_eq!(classify(Edge::Right, start, (738.0, 310.0)), Move::Holding);
        assert_eq!(classify(Edge::Right, start, (740.0 - SWIPE_MIN, 305.0)), Move::Swipe);
        assert_eq!(classify(Edge::Right, start, (736.0, 300.0 + SLIDE_MIN)), Move::Slide);
        assert_eq!(classify(Edge::Right, start, (736.0, 300.0 - SLIDE_MIN)), Move::Slide);
        // at an angle it is always one of the two: a thumb's swipe in runs so (until 2026-12-13 a
        // finger at about 45 degrees was neither, however far it went)
        assert_eq!(classify(Edge::Right, start, (690.0, 350.0)), Move::Swipe);
        for degrees in 0..=90 {
            let (s, c) = (degrees as f64).to_radians().sin_cos();
            let at = (start.0 - 60.0 * c, start.1 - 60.0 * s);
            assert_ne!(classify(Edge::Right, start, at), Move::Holding, "{degrees} degrees off straight in");
        }
        // out towards the edge it is pushed away (until 2026-12-14 that did nothing), along it or
        // at an angle the row still slides
        assert_eq!(classify(Edge::Right, (720.0, 300.0), (733.0, 303.0)), Move::Away);
        assert_eq!(classify(Edge::Right, (720.0, 300.0), (750.0, 320.0)), Move::Away);
        assert_eq!(classify(Edge::Right, (720.0, 300.0), (735.0, 330.0)), Move::Slide);
        assert_eq!(classify(Edge::Right, (720.0, 300.0), (729.0, 300.0)), Move::Holding);
        assert_eq!(classify(Edge::Bottom, (200.0, 720.0), (202.0, 735.0)), Move::Away);
        // side by side: the strip along the bottom
        assert_eq!(classify(Edge::Bottom, (200.0, 740.0), (200.0 + SLIDE_MIN, 738.0)), Move::Slide);
        assert_eq!(classify(Edge::Bottom, (200.0, 740.0), (205.0, 740.0 - SWIPE_MIN)), Move::Swipe);
        // a slide whose finger then goes in, off the strip, is the swipe after all
        assert!(!turned_in(Edge::Right, start, (700.0, 240.0)));
        assert!(turned_in(Edge::Right, start, (740.0 - THICK - 1.0, 240.0)));
        assert!(!turned_in(Edge::Right, start, (740.0 - THICK - 1.0, 100.0)), "far along it");
        // a tap is a finger that stayed put: never far enough to be a swipe
        const { assert!(TAP_SLOP < crate::gesture::HOME_SWIPE_MIN) };
        assert!(is_tap(start, (745.0, 306.0)));
        assert!(!is_tap(start, (740.0, 330.0)));
    }

    #[test]
    fn the_open_drawer_and_shade_light_their_buttons() {
        let (ak, gk) = keys();
        let look = look(None, &Palette::AFFLUENT, Theme::Affluent);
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
        assert_eq!(nav_depth(Some(THICK)), THICK);
        assert_eq!(nav_depth(None), crate::fkplace::NAV_H);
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
        assert_eq!(strip(Edge::Right, (757.0, 538.0), THICK), Rect::new(757.0 - THICK, 0.0, THICK, 538.0));
        assert_eq!(strip(Edge::Bottom, (538.0, 757.0), THICK), Rect::new(0.0, 757.0 - THICK, 538.0, THICK));
    }

    #[test]
    fn the_start_holds_the_buttons_then_the_apps_centred_on_the_strip() {
        let (ak, gk) = keys();
        let apps = [app("files", true, true), app("firefox", true, false), app("foot", false, false)];
        let look = look(None, &Palette::AFFLUENT, Theme::Affluent);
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
        let s = strip(Edge::Right, (757.0, 538.0), THICK);
        for (r, _) in &hits {
            assert!(r.x >= s.x && r.x + r.w <= s.x + s.w + 0.01, "{r:?}");
        }
        assert!(hits.windows(2).all(|w| w[0].0.y < w[1].0.y));
        let top = hits[0].0.y;
        let bottom = hits.last().map(|(r, _)| r.y + r.h).unwrap_or(0.0);
        assert!(((top + bottom) / 2.0 - 269.0).abs() < 1.0, "centred: {top} {bottom}");
        // no status on the start panel
        assert!(!order.contains(&Hit::Status));
        // under the open ones' icons a dot, the focused one's drawn out in the accent
        let marks = marks(&items);
        let icons = images(&items);
        let open: Vec<&Rect> = marks.iter().map(|(r, _)| r).collect();
        assert_eq!(open.len(), 2);
        assert_eq!((open[0].w, open[0].h), (DOT_LONG, DOT));
        assert_eq!((open[1].w, open[1].h), (DOT, DOT));
        assert_eq!((marks[0].1, marks[1].1), (look.accent, look.dim));
        for (mark, app) in open.iter().zip(["app/files", "app/firefox"]) {
            let icon = icons.iter().find(|(k, _)| k == app).unwrap().1;
            // under it down the side too, in its middle, nearer to it than to the next one
            assert!(mark.y > icon.y + icon.h && mark.y - icon.y - icon.h < 5.0, "{mark:?} {icon:?}");
            assert!((mark.center().0 - icon.center().0).abs() < 0.01);
        }
    }

    /// The marks of the open apps among `items`, with their colours.
    fn marks(items: &[Item]) -> Vec<(Rect, Rgb)> {
        let mark = |i: &Item| match i {
            Item::Box { rect, radius, fill, .. } if *radius == DOT / 2.0 => Some((*rect, *fill)),
            _ => None,
        };
        items.iter().filter_map(mark).collect()
    }

    #[test]
    fn a_dot_is_plainly_its_own_icon_s_where_the_row_is_tight() {
        // on the phone with six apps, 2026-12-13: half-way between two icons it was either's
        for step in [SLOT_MIN, 46.0, SLOT] {
            let slot = Rect::new(0.0, 0.0, THICK, step);
            let icon = centred(slot, icon_size(Edge::Right, step));
            let mark = dot(icon, false);
            let (own, other) = (mark.y - icon.y - icon.h, icon.y + step - mark.y - mark.h);
            assert!(own >= 1.5 && other >= 2.0 * own, "{step}: {own} {other}");
        }
        // across the bottom it is below them all: the icons keep their size
        assert_eq!(icon_size(Edge::Bottom, SLOT_MIN), ICON);
        assert_eq!(icon_size(Edge::Right, SLOT), ICON);
    }

    #[test]
    fn every_open_app_has_its_place_before_a_favourite_that_is_not() {
        // the owner, 2026-12-13: "taskbar should show currently open applications"
        let ids = |apps: Vec<AppItem>| apps.into_iter().map(|a| a.id).collect::<Vec<_>>();
        let row = || {
            vec![
                app("files", true, false),
                app("firefox", false, false),
                app("foot", false, false),
                app("clocks", true, false),
                app("maps", true, true),
            ]
        };
        let recent = ["maps".to_owned(), "files".to_owned(), "clocks".to_owned()];
        let make_room = |apps, holds| make_room(apps, holds, &recent);
        assert_eq!(ids(make_room(row(), 5)), ["files", "firefox", "foot", "clocks", "maps"]);
        // the last favourites that are not open make way
        assert_eq!(ids(make_room(row(), 4)), ["files", "firefox", "clocks", "maps"]);
        assert_eq!(ids(make_room(row(), 3)), ["files", "clocks", "maps"]);
        // more open than it holds: the ones used last
        assert_eq!(ids(make_room(row(), 2)), ["files", "maps"]);
        assert_eq!(ids(make_room(row(), 0)), [""; 0]);
    }

    #[test]
    fn the_end_holds_the_status_at_the_device_s_top() {
        let (ak, gk) = keys();
        let look = look(None, &Palette::AFFLUENT, Theme::Affluent);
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
        assert_eq!(dots(&items), 0, "nothing waits");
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

    /// The dots for waiting notifications among `items`.
    fn dots(items: &[Item]) -> usize {
        items.iter().filter(|i| matches!(i, Item::Box { radius, .. } if *radius == 3.5)).count()
    }

    #[test]
    fn am_and_pm_go_after_the_time_across_and_under_it_down_a_side() {
        let (ak, gk) = keys();
        let look = look(None, &Palette::AFFLUENT, Theme::Affluent);
        let s = Status { clock: "12:55 PM".into(), ..status() };
        let texts = |edge, size| -> Vec<(String, Rect)> {
            let (items, _) =
                view(edge, size, &layout_one(edge, size, Part::End, 0), &[], &s, &look, &ak, &gk);
            let text = |i: &Item| match i {
                Item::Text { rect, text, .. } => Some((text.clone(), *rect)),
                _ => None,
            };
            let texts: Vec<_> = items.iter().filter_map(text).collect();
            // the battery and the network stay clear of it
            for (key, r) in images(&items) {
                for (text, t) in &texts {
                    let apart = r.x + r.w <= t.x || t.x + t.w <= r.x || r.y + r.h <= t.y || t.y + t.h <= r.y;
                    assert!(apart, "{key} on {text}: {r:?} {t:?}");
                }
            }
            texts
        };
        let across = texts(Edge::Bottom, (538.0, 757.0));
        assert_eq!(across.len(), 1);
        assert_eq!(across[0].0, "12:55 PM");
        assert!(across[0].1.w >= 70.0 && across[0].1.x + across[0].1.w <= 538.0);
        let down = texts(Edge::Right, (757.0, 538.0));
        assert_eq!(down.iter().map(|(t, _)| t.as_str()).collect::<Vec<_>>(), ["12:55", "PM"]);
        assert!(down[1].1.y >= down[0].1.y + down[0].1.h - 1e-9, "{down:?}");
        // what it is longer than a status on 24 hours is kept free of apps
        assert!(waiting_extra(Edge::Bottom, &s, 0) > 0.0);
        assert_eq!(waiting_extra(Edge::Bottom, &status(), 0), 0.0);
        assert_eq!(waiting_extra(Edge::Right, &s, 0), 0.0, "it fits");
    }

    /// The status with `n` apps' notifications waiting.
    fn with_waiting(n: usize) -> Status {
        Status { waiting: (0..n).map(|i| format!("waiting/{i}")).collect(), ..status() }
    }

    #[test]
    fn waiting_apps_show_past_a_line_beside_the_clock_the_newest_first() {
        let (ak, gk) = keys();
        let look = look(None, &Palette::AFFLUENT, Theme::Affluent);
        let s = Status { shade: true, ..with_waiting(3) };
        for (edge, size) in [(Edge::Right, (757.0, 538.0)), (Edge::Bottom, (538.0, 757.0))] {
            let (items, hits) =
                view(edge, size, &layout_one(edge, size, Part::End, 0), &[], &s, &look, &ak, &gk);
            // from the far end (the top, or the right) inwards: the time, the battery, the
            // network, the line, the icons
            let at = |r: &Rect| if edge == Edge::Right { r.center().1 } else { size.0 - r.center().0 };
            let clock = items.iter().find_map(|i| match i {
                Item::Text { rect, .. } => Some(at(rect)),
                _ => None,
            });
            let mut order: Vec<(f64, String)> =
                images(&items).iter().map(|(k, r)| (at(r), k.clone())).collect();
            order.sort_by(|a, b| a.0.total_cmp(&b.0));
            assert!(clock.unwrap() < order[0].0);
            let keys: Vec<&str> = order.iter().map(|(_, k)| k.as_str()).collect();
            assert_eq!(keys, ["glyph/battery80", "glyph/wifi", "waiting/0", "waiting/1", "waiting/2"]);
            assert_eq!(dots(&items), 0, "the icons say it");
            // a tap on them is the status', and the lit plate is behind all of it
            let (status_at, _) = hits.iter().find(|(_, h)| *h == Hit::Status).unwrap();
            let plate = items.iter().find_map(|i| match i {
                Item::Box { rect, radius, .. } if *radius == 8.0 => Some(*rect),
                _ => None,
            });
            for (key, r) in images(&items) {
                for around in [status_at, &plate.unwrap()] {
                    let (x, y) = (r.x, r.y);
                    assert!(around.contains(x, y) && around.contains(x + r.w - 0.1, y + r.h - 0.1), "{key}");
                }
            }
        }
    }

    #[test]
    fn the_icons_never_lie_on_the_row_and_half_of_it_leaves_room_for_three() {
        let (ak, gk) = keys();
        let look = look(None, &Palette::AFFLUENT, Theme::Affluent);
        let s = with_waiting(3);
        for (edge, size, status, outward) in [
            (Edge::Right, (757.0, 538.0), STATUS_DOWN, (true, false)),
            (Edge::Bottom, (538.0, 757.0), STATUS_ACROSS, (false, true)),
        ] {
            let waiting = waiting_extra(edge, &s, 3);
            let t = Track { start: 538.0, gap: 26.0, end: 538.0, status, waiting };
            assert_eq!(t.holds(), Track { waiting: 0.0, ..t }.holds(), "as many apps as without");
            for n in 0..=t.holds() {
                let apps: Vec<AppItem> = (0..n).map(|i| app(&format!("a{i}"), false, false)).collect();
                let icons_at = |p: f64| {
                    let (_, end) = split_layouts(&t, n, p, outward);
                    let (items, hits) = view(edge, size, &end, &apps, &s, &look, &ak, &gk);
                    let icons: Vec<Rect> = images(&items)
                        .into_iter()
                        .filter(|(k, _)| k.starts_with("waiting"))
                        .map(|(_, r)| r)
                        .collect();
                    for (r, _) in hits.iter().filter(|(_, h)| *h != Hit::Status) {
                        for i in &icons {
                            let gap = WAIT_GAP - 0.01;
                            let apart = r.x + r.w + gap <= i.x
                                || i.x + i.w + gap <= r.x
                                || r.y + r.h + gap <= i.y
                                || i.y + i.h + gap <= r.y;
                            assert!(apart, "{n} apps, {p} over: {i:?} on {r:?}");
                        }
                    }
                    // something always says that they wait
                    assert!(!icons.is_empty() || dots(&items) == 1);
                    icons.len()
                };
                assert_eq!(icons_at(Split::Start.over(n) as f64), 3);
                assert_eq!(icons_at(Split::Half.over(n) as f64), 3, "{n} apps on {edge:?}");
                // all of it here: it goes over as far as the margin for them
                let all_here = icons_at(Split::End.over(n) as f64);
                assert!(n > 4 || all_here >= 2, "{n} apps, all here: {all_here}");
                for step in 0..=20 {
                    icons_at(Split::End.over(n) as f64 * step as f64 / 20.0);
                }
            }
        }
    }

    #[test]
    fn a_dot_says_it_where_there_is_no_room_for_an_icon() {
        let (ak, gk) = keys();
        let look = look(None, &Palette::AFFLUENT, Theme::Affluent);
        let size = (538.0, 757.0);
        let many: Vec<AppItem> = (0..30).map(|i| app(&format!("a{i}"), false, false)).collect();
        // an app right up against the status
        let mut layout = layout_one(Edge::Bottom, size, Part::Both, many.len());
        let last = layout.status.unwrap() - SLOT;
        layout.apps = vec![(0, last)];
        let (items, _) = view(Edge::Bottom, size, &layout, &many, &with_waiting(2), &look, &ak, &gk);
        assert_eq!(dots(&items), 1);
        assert!(!images(&items).iter().any(|(k, _)| k.starts_with("waiting")));
    }

    #[test]
    fn one_panel_holds_both_without_overlap_and_drops_apps_that_do_not_fit() {
        let (ak, gk) = keys();
        let many: Vec<AppItem> = (0..30).map(|i| app(&format!("a{i}"), false, false)).collect();
        let look = look(None, &Palette::AFFLUENT, Theme::Affluent);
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
    fn a_bar_made_of_something_stays_that_beside_an_app() {
        let app = Some([0x10, 0x20, 0x40]);
        for theme in Theme::ALL {
            let beside = look(app, &Palette::AFFLUENT, theme);
            let own = beside == look(None, &Palette::AFFLUENT, theme);
            assert_eq!(own, !matches!(theme, Theme::Affluent | Theme::Metronome), "{theme:?}");
            assert!(theme == Theme::Affluent || beside.alpha == 1.0, "only glass is seen through");
        }
    }

    #[test]
    fn beside_an_app_the_strip_takes_its_colour_and_reads_on_it() {
        let dark = look(Some([0x10, 0x20, 0x40]), &Palette::AFFLUENT, Theme::Affluent);
        assert_eq!(dark.fg, crate::look::rgb(0xFFFFFF));
        assert_eq!(dark.alpha, 1.0);
        assert!(dark.hairline.is_none());
        let light = look(Some([0xF0, 0xF0, 0xF0]), &Palette::AFFLUENT, Theme::Affluent);
        assert_eq!(light.fg, crate::look::rgb(0x141414));
        // home: the interface's glass with a hairline
        let home = look(None, &Palette::AFFLUENT, Theme::Affluent);
        assert_eq!(home.fill, Palette::AFFLUENT.surface);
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
        let strip = |part| layout_one(Edge::Right, (757.0, 538.0), part, 2);
        assert_eq!(glyphs(&strip(Part::Start), &s), vec![Glyph::Launcher, Glyph::Tasks]);
        assert_eq!(glyphs(&strip(Part::End), &s), vec![Glyph::Wifi, Glyph::Battery(80)]);
        let quiet = Status { link: Link::None, battery: None, ..s };
        assert_eq!(glyphs(&strip(Part::Both), &quiet), vec![Glyph::Launcher, Glyph::Tasks]);
    }
}
