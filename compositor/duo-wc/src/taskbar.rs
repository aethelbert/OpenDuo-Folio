//! Folio's taskbar (the owner, 2026-12-12: "The taskbar is a good idea we should retain" and
//! "apply this new design", the canvas's E): a strip along the device's absolute bottom, where
//! the handle was ([`crate::handle::absolute_bottom`]: the right edge of both panels stacked as
//! the owner holds them, the bottom of both side by side).
//!
//! - **The start panel** (the lower one stacked, the left one side by side) holds the app
//!   drawer's button, multitasking's, a divider and the apps: the favourites (the drawer's,
//!   `dock.json`'s `pinned`) and then whatever else runs, each with a line on its outer side
//!   while it runs (longer and in the accent while it has the keyboard).
//! - **The end panel** holds the status at its far end (stacked the top, side by side the right):
//!   the network, the battery, the time and a dot while notifications wait. A tap brings the
//!   shade down.
//! - One panel holds both.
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
/// How far along the strip a finger goes to move the apps to the other panel (the Surface
/// Duo's dock: "how you can swipe the icons from one side to the other").
pub const SLIDE_MIN: f64 = 56.0;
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
    /// Both (one panel, or the apps moved over to the status' panel).
    Both,
    /// Nothing but the glass and a grip (the apps moved over to the other panel): the drawer's
    /// swipe and the slide that brings them back still start here.
    Bare,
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

/// [`parts`], with the apps on `apps_on` where the owner or a window put them (the Surface
/// Duo's dock): moved over to the status' panel, that one holds both and the other is bare.
/// The status stays at the device's far end.
pub fn parts_with(panels: &[(String, Rect)], apps_on: Option<&str>) -> Vec<(String, Part)> {
    let base = parts(panels);
    let moved = apps_on.is_some_and(|on| base.iter().any(|(n, p)| n == on && *p == Part::End));
    if !moved {
        return base;
    }
    base.into_iter()
        .map(|(n, p)| match p {
            Part::End => (n, Part::Both),
            Part::Start => (n, Part::Bare),
            other => (n, other),
        })
        .collect()
}

/// Whether the apps leave their panel for the other one as the windows change (the Surface
/// Duo's dock, "the way the icons move when a window is opened"): a window opened under them
/// (`had`, `has`: their panel had one, has one now) while the other panel is free (`other_has`).
/// Put back by hand, or both panels taken, they stay.
pub fn follow(had: bool, has: bool, other_has: bool) -> bool {
    !had && has && !other_has
}

/// Where a slide along the strip on `from` sends the apps (`delta`: the finger's travel, global
/// logical px): the panel that lies that way along the device, or `from` itself at the end.
/// None with one panel (or `from` not among `panels`).
pub fn slide_to(panels: &[(String, Rect)], from: &str, delta: (f64, f64)) -> Option<String> {
    if panels.len() < 2 {
        return None;
    }
    let (_, here) = panels.iter().find(|(n, _)| n == from)?;
    let (a, b) = (&panels[0].1, &panels[1].1);
    let side_by_side = (a.x - b.x).abs() > (a.y - b.y).abs();
    let along = if side_by_side { delta.0 } else { delta.1 };
    let centre = |r: &Rect| if side_by_side { r.x + r.w / 2.0 } else { r.y + r.h / 2.0 };
    let c = centre(here);
    let ahead = panels
        .iter()
        .filter(|(n, r)| n != from && (centre(r) - c) * along > 0.0)
        .min_by(|x, y| (centre(&x.1) - c).abs().total_cmp(&(centre(&y.1) - c).abs()));
    Some(ahead.map(|(n, _)| n.clone()).unwrap_or_else(|| from.to_owned()))
}

/// What a finger held on the strip is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Move {
    /// Not clear yet.
    Holding,
    /// In from the strip: the app drawer's swipe (as from the edge).
    Swipe,
    /// Along the strip: the apps go to the other panel.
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

/// The strip on a panel of `size` with its absolute bottom at `edge`, holding `part`: what it
/// draws (back to front) and where it takes touches. `app_key` names an app's icon image,
/// `glyph_key` a glyph's.
#[allow(clippy::too_many_arguments)] // the strip, what it holds, how it looks, its images
pub fn view(
    edge: Edge,
    size: (f64, f64),
    part: Part,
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
    if part == Part::Bare {
        // a grip in the middle: the apps went to the other panel, a slide brings them back
        let (cx, cy) = s.center();
        let rect = if across(edge) {
            Rect::new(cx - 20.0, cy - 2.0, 40.0, 4.0)
        } else {
            Rect::new(cx - 2.0, cy - 20.0, 4.0, 40.0)
        };
        items.push(Item::Box { rect, radius: 2.0, fill: look.dim, alpha: 0.6, edge: None });
        return (items, hits);
    }
    if holds_apps(part) {
        // the room the buttons and apps have, and as many apps as fit in it
        let (lo, hi) = match (part, across(edge)) {
            (Part::Both, true) => (MARGIN, status_at(edge, size) - MARGIN),
            (Part::Both, false) => (status_at(edge, size) + status_len(edge) + MARGIN, len - MARGIN),
            _ => (MARGIN, len - MARGIN),
        };
        let room = (hi - lo).max(0.0);
        let fit = ((room - cluster_len(0) - DIVIDER) / SLOT).floor().max(0.0) as usize;
        let shown = &apps[..apps.len().min(fit)];
        let total = cluster_len(shown.len());
        // centred on the strip when it fits there, else in its room
        let mut a = ((len - total) / 2.0).clamp(lo, (hi - total).max(lo));
        for (glyph, hit) in [(Glyph::Launcher, Hit::Launcher), (Glyph::Tasks, Hit::Tasks)] {
            let slot = run(edge, size, a, SLOT);
            if hit == Hit::Launcher && status.drawer {
                items.push(plate(slot, PLATE));
            }
            items.push(image(centred(slot, GLYPH), glyph_key(glyph)));
            hits.push((slot, hit));
            a += SLOT;
        }
        if !shown.is_empty() {
            let gap = run(edge, size, a, DIVIDER);
            let (cx, cy) = gap.center();
            let line = if across(edge) {
                Rect::new(cx - 0.5, cy - 11.0, 1.0, 22.0)
            } else {
                Rect::new(cx - 11.0, cy - 0.5, 22.0, 1.0)
            };
            items.push(Item::Box { rect: line, radius: 0.0, fill: look.dim, alpha: 0.5, edge: None });
            a += DIVIDER;
        }
        for app in shown {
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
            hits.push((slot, Hit::App(app.id.clone())));
            a += SLOT;
        }
    }
    if holds_status(part) {
        let at = status_at(edge, size);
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
    /// The panel the apps are on, where a window or the owner's slide put them (None: the
    /// start panel, [`parts`]).
    pub apps_on: Option<String>,
    /// Which panels had a window when last looked at ([`follow`]).
    pub occupied: Vec<(String, bool)>,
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

    /// The panel holding the apps now: where they were put, else the start panel.
    fn taskbar_apps_panel(&self, panels: &[(String, Rect)]) -> Option<String> {
        self.taskbar.apps_on.clone().filter(|n| panels.iter().any(|(p, _)| p == n)).or_else(|| {
            parts(panels).into_iter().find(|(_, p)| matches!(p, Part::Start | Part::Both)).map(|(n, _)| n)
        })
    }

    /// The apps follow the windows as the Surface Duo's dock did: a window opened under them
    /// while the other panel is free sends them over there ([`follow`]).
    fn taskbar_follow(&mut self, panels: &[(String, Rect)]) {
        let occupied: Vec<(String, bool)> =
            panels.iter().map(|(n, _)| (n.clone(), self.taskbar_window_on(n))).collect();
        if occupied == self.taskbar.occupied {
            return;
        }
        let had = |n: &str| self.taskbar.occupied.iter().any(|(o, b)| o == n && *b);
        let has = |n: &str| occupied.iter().any(|(o, b)| o == n && *b);
        if let Some(holder) = self.taskbar_apps_panel(panels) {
            if let Some((other, _)) = panels.iter().find(|(n, _)| *n != holder) {
                if follow(had(&holder), has(&holder), has(other)) {
                    tracing::info!(from = holder, to = other, "taskbar: the apps make way for a window");
                    self.taskbar.apps_on = Some(other.clone());
                    self.queue_redraw_all();
                }
            }
        }
        self.taskbar.occupied = occupied;
    }

    /// A slide along the strip on `output` (`delta`: the finger's travel, global): the apps go
    /// the way it went ([`slide_to`]).
    pub fn taskbar_slide(&mut self, output: &str, delta: (f64, f64)) {
        let panels = self.taskbar_panels();
        let Some(to) = slide_to(&panels, output, delta) else {
            return;
        };
        if self.taskbar_apps_panel(&panels).as_deref() == Some(to.as_str()) {
            return;
        }
        tracing::info!(output, to, "taskbar: the apps slid over");
        self.feel("tap");
        self.taskbar.apps_on = Some(to);
        self.queue_redraw_all();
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
        self.taskbar_follow(&panels);
        let apps_on = self.taskbar.apps_on.clone();
        let Some(part) =
            parts_with(&panels, apps_on.as_deref()).into_iter().find(|(n, _)| n == output).map(|(_, p)| p)
        else {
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
        let apps = if holds_apps(part) { self.taskbar_apps() } else { Vec::new() };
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
        let ids: Vec<String> = apps.iter().map(|a| a.id.clone()).collect();
        let app_key = self.dock_want_icons(&ids, icon_px);
        let (items, hits) =
            view(edge, (rect.w, rect.h), part, &apps, &status, &look, &|id| app_key(id), &|g| {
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

    #[test]
    fn the_apps_go_where_they_are_put_and_the_status_stays_at_the_far_end() {
        let both = stacked();
        // nothing said, or the start panel said: as before
        assert_eq!(parts_with(&both, None), parts(&both));
        assert_eq!(parts_with(&both, Some("DSI-1")), parts(&both));
        // moved up: the upper panel holds the apps and the status, the lower one bare glass
        let moved = parts_with(&both, Some("DSI-2"));
        assert!(moved.contains(&("DSI-2".into(), Part::Both)), "{moved:?}");
        assert!(moved.contains(&("DSI-1".into(), Part::Bare)), "{moved:?}");
        // a panel that is not there: as before; one panel: both
        assert_eq!(parts_with(&both, Some("HDMI-A-1")), parts(&both));
        assert_eq!(parts_with(&both[..1], Some("DSI-1")), vec![("DSI-2".into(), Part::Both)]);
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
    fn a_slide_along_the_strip_sends_the_apps_the_way_it_went() {
        let both = stacked();
        // stacked: down the strip (towards the lower panel) from either panel, or up
        assert_eq!(slide_to(&both, "DSI-2", (0.0, 80.0)), Some("DSI-1".to_string()));
        assert_eq!(slide_to(&both, "DSI-1", (0.0, 80.0)), Some("DSI-1".to_string()));
        assert_eq!(slide_to(&both, "DSI-1", (0.0, -80.0)), Some("DSI-2".to_string()));
        assert_eq!(slide_to(&both, "DSI-2", (0.0, -80.0)), Some("DSI-2".to_string()));
        // side by side: along the bottom
        let sbs = side_by_side();
        assert_eq!(slide_to(&sbs, "DSI-1", (90.0, 0.0)), Some("DSI-2".to_string()));
        assert_eq!(slide_to(&sbs, "DSI-2", (-90.0, 0.0)), Some("DSI-1".to_string()));
        // one panel, or one not there: nowhere to go
        assert_eq!(slide_to(&sbs[..1], "DSI-1", (90.0, 0.0)), None);
        assert_eq!(slide_to(&sbs, "HDMI-A-1", (90.0, 0.0)), None);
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
    fn the_bare_strip_is_glass_with_a_grip_and_takes_no_taps() {
        let (ak, gk) = keys();
        let look = look(None, &Palette::MICA);
        let (items, hits) = view(Edge::Right, (757.0, 538.0), Part::Bare, &[], &status(), &look, &ak, &gk);
        assert!(hits.is_empty());
        assert!(images(&items).is_empty());
        let s = strip(Edge::Right, (757.0, 538.0));
        // the grip: a short pill along the strip, in its middle
        let grip = items.iter().find_map(|i| match i {
            Item::Box { rect, radius, .. } if *radius > 0.0 => Some(*rect),
            _ => None,
        });
        let g = grip.expect("a grip");
        assert!(g.h > g.w && s.contains(g.center().0, g.center().1), "{g:?}");
        assert!((g.center().1 - 269.0).abs() < 1.0);
        assert!(glyphs(Part::Bare, &status()).is_empty());
    }

    #[test]
    fn the_open_drawer_and_shade_light_their_buttons() {
        let (ak, gk) = keys();
        let look = look(None, &Palette::MICA);
        let plates = |st: &Status| {
            let (items, hits) = view(Edge::Right, (757.0, 538.0), Part::Both, &[], st, &look, &ak, &gk);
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
        let (items, hits) = view(Edge::Right, (757.0, 538.0), Part::Start, &apps, &status(), &look, &ak, &gk);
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
        let (items, hits) = view(Edge::Right, (757.0, 538.0), Part::End, &[], &status(), &look, &ak, &gk);
        assert_eq!(hits.len(), 1);
        let (r, h) = &hits[0];
        assert_eq!(*h, Hit::Status);
        assert!(r.y <= MARGIN + 0.01, "at the top: {r:?}");
        assert!(items.iter().any(|i| matches!(i, Item::Text { text, .. } if text == "10:24")));
        let shown: Vec<String> = images(&items).into_iter().map(|(k, _)| k).collect();
        assert_eq!(shown, vec!["glyph/battery80".to_string(), "glyph/wifi".to_string()]);
        // across (side by side): the status at the right end
        let (_, hits) = view(Edge::Bottom, (538.0, 757.0), Part::End, &[], &status(), &look, &ak, &gk);
        let r = hits[0].0;
        assert!((r.x + r.w - (538.0 - MARGIN)).abs() < 0.01, "{r:?}");
    }

    #[test]
    fn one_panel_holds_both_without_overlap_and_drops_apps_that_do_not_fit() {
        let (ak, gk) = keys();
        let many: Vec<AppItem> = (0..30).map(|i| app(&format!("a{i}"), false, false)).collect();
        let look = look(None, &Palette::MICA);
        let (_, hits) = view(Edge::Bottom, (538.0, 757.0), Part::Both, &many, &status(), &look, &ak, &gk);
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
