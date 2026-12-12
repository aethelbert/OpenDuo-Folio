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
//! Windows keep clear of it ([`THICK`]); hidden on a panel while Folio's keyboard is up there,
//! locked, in multitasking and under a fullscreen window.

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

/// How deep the strip is (logical px), kept clear of the windows.
pub const THICK: f64 = 40.0;
/// A button's or an app's length along the strip.
pub const SLOT: f64 = 40.0;
/// An app's icon.
pub const ICON: f64 = 24.0;
/// A glyph (the buttons', the status').
pub const GLYPH: f64 = 20.0;
/// The clusters keep this far from the strip's ends.
pub const MARGIN: f64 = 8.0;
/// The gap with a line between the buttons and the apps.
pub const DIVIDER: f64 = 9.0;
/// The status' length along a strip across the panel (bottom, top).
pub const STATUS_ACROSS: f64 = 112.0;
/// The status' length along a strip down the panel (a side).
pub const STATUS_DOWN: f64 = 96.0;
/// The time's text size.
pub const CLOCK_TEXT: f64 = 12.5;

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
    if part != Part::End {
        out.extend([Glyph::Launcher, Glyph::Tasks]);
    }
    if part != Part::Start {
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
    if part != Part::End {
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
            items.push(image(centred(slot, GLYPH), glyph_key(glyph)));
            hits.push((slot, hit));
            a += SLOT;
        }
        if !shown.is_empty() {
            let gap = run(edge, size, a, DIVIDER);
            let (cx, cy) = gap.center();
            let line = if across(edge) {
                Rect::new(cx - 0.5, cy - 8.0, 1.0, 16.0)
            } else {
                Rect::new(cx - 8.0, cy - 0.5, 16.0, 1.0)
            };
            items.push(Item::Box { rect: line, radius: 0.0, fill: look.dim, alpha: 0.5, edge: None });
            a += DIVIDER;
        }
        for app in shown {
            let slot = run(edge, size, a, SLOT);
            items.push(image(centred(slot, ICON), app_key(&app.id)));
            if app.running {
                let (long, colour) = if app.focused { (14.0, look.accent) } else { (6.0, look.dim) };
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
    if part != Part::Start {
        let at = status_at(edge, size);
        let whole = run(edge, size, at, status_len(edge));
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
        let clock_len = if across(edge) { 40.0 } else { 18.0 };
        let mut pieces: Vec<(f64, Piece)> = Vec::new();
        if across(edge) {
            pieces.extend(link.map(|g| (GLYPH + 4.0, Piece::Glyph(g))));
            pieces.extend(battery.map(|g| (GLYPH + 8.0, Piece::Glyph(g))));
            pieces.push((clock_len + 6.0, Piece::Clock));
        } else {
            pieces.push((clock_len + 6.0, Piece::Clock));
            pieces.extend(battery.map(|g| (GLYPH + 6.0, Piece::Glyph(g))));
            pieces.extend(link.map(|g| (GLYPH + 6.0, Piece::Glyph(g))));
        }
        if status.unread {
            pieces.push((8.0, Piece::Dot));
        }
        let used: f64 = pieces.iter().map(|(l, _)| l).sum();
        // right-aligned across, from the top down a side
        let mut a = if across(edge) { at + status_len(edge) - used } else { at };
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

    /// Whether `output` keeps room for the strip (Folio the shell, a panel in use, its keyboard
    /// not up there): what the windows are kept clear of.
    pub fn taskbar_room(&self, output: &str) -> bool {
        self.folio_shell()
            && !self.laptop_on()
            && output.starts_with("DSI")
            && self.is_lit(output)
            && self.pose.in_use(output)
            && self.osk_room(output) == 0
    }

    /// Whether the strip shows on `output` now.
    pub fn taskbar_shows(&self, output: &str) -> bool {
        if self.lock.locked || self.taskview.open || self.ambient.is_some() || self.handle_room(output) <= 0 {
            return false;
        }
        let fullscreen =
            self.output_by_name(output).is_some_and(|o| crate::render::fullscreen_in_front(&self.space, &o));
        !fullscreen && self.taskbar_room(output)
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
        Status { clock, battery: r.battery, link, unread: self.shade_has_notes() }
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
        let apps = if part == Part::End { Vec::new() } else { self.taskbar_apps() };
        let status = self.taskbar_status();
        // the app's colour beside the strip while an app is on the panel
        let app_here = self.space.elements().any(|w| {
            !*crate::state::window_data(w).minimized.borrow()
                && match &*crate::state::window_data(w).placement.borrow() {
                    crate::state::Placement::Span => true,
                    crate::state::Placement::Output(o) => o == output,
                }
        });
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
        Status { clock: "10:24".into(), battery: Some(76), link: Link::Wifi, unread: true }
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
