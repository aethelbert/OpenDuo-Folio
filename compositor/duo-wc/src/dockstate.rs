//! Folio's app drawer, the live part: duo-wc shows it, draws it, takes its touches and starts
//! apps itself (no shell on the way). What it holds and where is pure: [`crate::apps`],
//! [`crate::appicons`], [`crate::dockprefs`], [`crate::drawermodel`], [`crate::dockview`].
//! (Until 2026-11-21 a dock came first; the owner removed it: its pinned apps are the drawer's
//! favourites now, at the top of the grid. The files and the `dock_*` names stayed.)
//!
//! - **Showing.** The swipe up from the screen's bottom edge pulls the drawer in with the finger
//!   on the home screen ([`DuoWc::dock_pull`], [`DuoWc::dock_release`]); over an app, a short
//!   carry let go with nothing targeted opens it on a spring ([`DuoWc::dock_show`]). Only when
//!   Folio is the shell, unlocked, without the overview, an ambient screen or laptop mode; a
//!   change of the panels' layout (a turn, a fold) puts it away.
//! - **Touches.** While it is up every touch is its own: a tap on an icon starts the app or
//!   brings its window forward, a touch held on an icon opens its menu (add to or take out of
//!   the favourites, hide), the grid scrolls with the finger and rests on whole rows, a finger
//!   going down (back towards the edge it came in from) carries it away, and a tap beside it
//!   puts it away.
//! - **Starting an app**: `duo-wc-launch` (session environment, then `gio launch`), with an
//!   XDG activation token and duo-wc's launch hint for the panel touched.

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use smithay::backend::renderer::gles::GlesRenderer;
use smithay::output::Output;
use smithay::reexports::calloop::timer::{TimeoutAction, Timer};
use smithay::utils::{Logical, Point};
use tracing::{debug, info, warn};

use crate::appicons::{IconKey, IconWorker};
use crate::apps::Apps;
use crate::dockprefs::{self, Prefs};
use crate::dockview::{self, Hit, Shown};
use crate::drawermodel::{self, Edit, Layout, Space};
use crate::gesture::Edge;
use crate::look::{palette as pal, CORNER};
use crate::material::Skin;
use crate::overview::Rect;
use crate::paint::{Item, Painter};
use crate::render::Element;
use crate::spring::{Params, Spring};
use crate::state::DuoWc;

/// The program that starts an app in the session's environment.
pub const LAUNCHER: &str = "/usr/local/lib/duo-wc/duo-wc-launch";
/// The icon theme (the session's: `org.gnome.desktop.interface icon-theme`).
const THEME: &str = "Adwaita";
/// The drawer is fully open after this share of the panel's depth of travel.
const DRAWER_SPAN: f64 = 0.5;
/// A finger that moved this far is not a tap.
const SLOP: f64 = 10.0;
/// How the drawer settles.
/// The drawer's opening: a share of the way (0 closed, 1 open), at rest only when there.
const SETTLE: Params = Params::SNAPPY.shares();
/// Its list's fling, in pixels.
const SCROLL: Params = Params::SNAPPY;
/// The glass's blur strength (the keyboard's Glass default).
const GLASS_BLUR: f64 = 0.5;

/// A panel the drawer may open on (global logical px), with its bottom edge.
#[derive(Debug, Clone, PartialEq)]
pub struct Panel {
    /// Its output.
    pub name: String,
    /// Where it is.
    pub rect: Rect,
    /// The edge the drawer comes in from, the absolute bottom ([`DuoWc::home_edge`]).
    pub edge: Edge,
}

/// One finger on the drawer or the menu.
#[derive(Debug, Clone)]
struct DockTouch {
    output: String,
    start: (f64, f64),
    at: (f64, f64),
    hit: Hit,
    moved: bool,
    /// Scrolling the grid: the scroll when the finger went down.
    scrolling: Option<f64>,
    samples: Vec<(Instant, f64)>,
    gen: u64,
    /// It caught the grid while a fling still moved it.
    stopped_fling: bool,
    /// It went down on the open drawer (its grid, an icon in it, its search field).
    in_drawer: bool,
    /// Carrying the drawer away ([`starts_closing`]).
    closing: Option<Carry>,
    /// Where the finger is from where it went down, over time (the speed it is let go at).
    moves: Vec<(Instant, f64, f64)>,
}

/// A finger carrying the drawer away.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Carry {
    /// The direction it carries it ([`carry_axes`]).
    axis: (f64, f64),
    /// The finger's travel that takes it all the way.
    depth: f64,
}

impl Carry {
    /// How far the finger moved along the carry, `dx`, `dy` from where it went down.
    fn along(&self, dx: f64, dy: f64) -> f64 {
        dx * self.axis.0 + dy * self.axis.1
    }

    /// Its speed along the carry (px/s) from the finger's `moves`.
    fn speed(&self, moves: &[(Instant, f64, f64)]) -> f64 {
        let along: Vec<(Instant, f64)> = moves.iter().map(|(t, dx, dy)| (*t, self.along(*dx, *dy))).collect();
        velocity(&along)
    }
}

/// An icon's menu, open.
#[derive(Debug, Clone)]
struct Menu {
    output: String,
    at: Rect,
    app: String,
    favourite: bool,
}

/// The drawer, open or opening.
#[derive(Debug, Clone)]
struct Drawer {
    /// The panel it opened on.
    on: String,
    /// 0 closed .. 1 open.
    open: Spring,
    /// Following the finger: its value now.
    pulled: Option<f64>,
    scroll: f64,
    scroll_spring: Option<Spring>,
    query: String,
    typing: bool,
}

impl Drawer {
    fn new(on: &str, now: Instant) -> Self {
        Drawer {
            on: on.to_owned(),
            open: Spring::at(0.0, now, SETTLE),
            pulled: None,
            scroll: 0.0,
            scroll_spring: None,
            query: String::new(),
            typing: false,
        }
    }
}

/// What one output shows (output-local).
#[derive(Default)]
struct View {
    frame: Vec<Item>,
    grid: Vec<Item>,
    clip: Option<Rect>,
    /// How much of the drawer shows (floating, it fades in; none: all of it).
    alpha: Option<f32>,
    menu: Vec<Item>,
    hits: Vec<(Rect, Hit)>,
}

/// The drawer's state (the dock's, once).
#[derive(Default)]
pub struct Dock {
    prefs: Prefs,
    prefs_mtime: Option<std::time::SystemTime>,
    apps: Option<Apps>,
    icons: Option<IconWorker>,
    pending: HashSet<IconKey>,
    /// The drawer's pictures, and the taskbar's (crate::taskbar draws with it: the apps' icons).
    pub(crate) painter: Painter,
    /// The samples of the finger pulling the drawer in.
    pull_samples: Vec<(Instant, f64)>,
    drawer: Option<Drawer>,
    menu: Option<Menu>,
    touches: HashMap<u32, DockTouch>,
    gen: u64,
    views: HashMap<String, View>,
    /// The panels when it came: another layout puts it away.
    layout_key: String,
    /// The drawer's geometry now (for touches): the space, the layout, the slots shown (an
    /// app's ID or a gap) and how many of them are the favourites'.
    space: Option<Space>,
    layout: Option<Layout>,
    found: Vec<Option<String>>,
    favourites: usize,
    /// The newest window when it came: a window opening later (a call, an app) puts it away.
    windows_seen: u64,
    /// The glass behind the drawer (crate::blur), per output: where it rests and how far it is
    /// carried now.
    pub blur: crate::blur::Blur,
    blur_areas: HashMap<String, crate::blur::Glass>,
}

/// The speed of a pull (px per second) from its last samples.
pub fn velocity(samples: &[(Instant, f64)]) -> f64 {
    let Some(&(t1, x1)) = samples.last() else {
        return 0.0;
    };
    // the samples of the last 80 ms
    let Some(&(t0, x0)) =
        samples.iter().find(|(t, _)| t1.saturating_duration_since(*t) <= Duration::from_millis(80))
    else {
        return 0.0;
    };
    let dt = t1.saturating_duration_since(t0).as_secs_f64();
    if dt < 0.005 {
        return 0.0;
    }
    (x1 - x0) / dt
}

/// What a finger's lift does on the drawer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lift {
    /// The grid comes to rest on a whole row (after a scroll, or a touch that only stopped a
    /// fling).
    Rest,
    /// A tap on what is under the finger.
    Tap,
    /// Nothing (it moved: a menu's finger).
    Nothing,
}

/// What a lift does: `scrolling` the grid, `moved` past the slop, `stopped_fling` a touch that
/// caught the grid while it was still moving.
pub fn lift_action(scrolling: bool, moved: bool, stopped_fling: bool) -> Lift {
    if stopped_fling || (scrolling && moved) {
        Lift::Rest
    } else if moved {
        Lift::Nothing
    } else {
        Lift::Tap
    }
}

/// Whether a finger on the open drawer starts to carry it away: `toward` its edge and `across`
/// px from where it went down, `free` when the grid does not scroll that way first (a grid
/// scrolled down: a swipe down scrolls it back). Past the slop, more towards the edge than
/// across.
pub fn starts_closing(toward: f64, across: f64, free: bool) -> bool {
    free && toward > SLOP && toward > across.abs()
}

/// The direction a finger carries the open drawer away in: back towards the edge it came in
/// from, the absolute bottom (the owner: it closes "relative down towards the absolute bottom").
pub fn carry_axes(edge: Edge) -> Vec<(f64, f64)> {
    vec![away(edge)]
}

/// Whether the drawer's grid lets a carry along `axis` go first: the grid scrolls up and down
/// (`scroll` of `max`), so down only at its top and up only at its end; sideways always.
pub fn carry_free(axis: (f64, f64), scroll: f64, max: f64) -> bool {
    if axis.1 > 0.5 {
        scroll <= 0.5
    } else if axis.1 < -0.5 {
        scroll >= max - 0.5
    } else {
        true
    }
}

/// How open the drawer is (0..1) while a finger carries it `toward` px away: it follows the
/// finger (the finger's travel `depth` takes it all the way).
pub fn carried(toward: f64, depth: f64) -> f64 {
    (1.0 - toward.max(0.0) / depth.max(1.0)).clamp(0.0, 1.0)
}

/// The drawer's slots with no search: the `favourites` (installed and shown ones, in their
/// order) and their last row ended by gaps (`columns` across), then every other app of `all`
/// in its order. (The slots, how many are the favourites'.)
pub fn slots(favourites: &[String], all: &[String], columns: usize) -> (Vec<Option<String>>, usize) {
    let columns = columns.max(1);
    let mut out: Vec<Option<String>> =
        favourites.iter().filter(|f| all.contains(f)).map(|f| Some(f.clone())).collect();
    if out.is_empty() {
        return (all.iter().cloned().map(Some).collect(), 0);
    }
    while out.len() % columns != 0 {
        out.push(None);
    }
    let count = out.len();
    out.extend(all.iter().filter(|a| !favourites.contains(a)).cloned().map(Some));
    (out, count)
}

/// How far the sheet slides from fully in to just out of a panel of `size` through `edge`
/// (the sheet may sit along another side: stacked it runs the height at the right, coming up
/// from the bottom).
pub fn slide_depth(l: &Layout, edge: Edge, size: (f64, f64)) -> f64 {
    let w = &l.window;
    let d = match edge {
        Edge::Bottom => size.1 - w.y,
        Edge::Top => w.y + w.h,
        Edge::Right => size.0 - w.x,
        Edge::Left => w.x + w.w,
    };
    d.max(1.0)
}

/// Whether a shell surface in the overlay layer (drawn in front of the drawer) puts the drawer
/// away when it shows: a banner, the power menu, a question, the shade pulled down. The surfaces
/// kept mapped all the time (the ambient strips, the shade while closed) and the volume's
/// passing sign do not.
pub fn in_front(namespace: &str, shade_open: bool) -> bool {
    match namespace {
        "duo-ambient" | "osk" | "duo-volume" | "duo-overview-labels" => false,
        "duo-folio-shade" => shade_open,
        _ => true,
    }
}

/// `r` without a strip `room` deep along its `edge`.
pub fn off_strip(r: Rect, edge: Edge, room: f64) -> Rect {
    let room = room.clamp(0.0, r.w.min(r.h));
    match edge {
        Edge::Bottom => Rect::new(r.x, r.y, r.w, r.h - room),
        Edge::Top => Rect::new(r.x, r.y + room, r.w, r.h - room),
        Edge::Right => Rect::new(r.x, r.y, r.w - room, r.h),
        Edge::Left => Rect::new(r.x + room, r.y, r.w - room, r.h),
    }
}

/// A key for the panels' layout: a turn, a fold or a panel going dark changes it.
pub fn layout_key(panels: &[Panel]) -> String {
    panels.iter().map(|p| format!("{}:{:?}:{:?};", p.name, p.rect, p.edge)).collect()
}

/// The painter's key for an app's icon at a size and shape.
fn icon_key(app: &str, size_px: u32, shape: dockprefs::Shape) -> String {
    format!("{app}@{size_px}@{shape:?}")
}

/// Shift items and rectangles by (dx, dy).
fn shifted(items: &mut [Item], dx: f64, dy: f64) {
    for item in items {
        let r = item.rect_mut();
        r.x += dx;
        r.y += dy;
    }
}

/// The glass under the drawer's part `part` of a panel (output-local), the drawer's whole window
/// being `whole` there (past the panel, stacked): floating at `float` (its open value; the
/// picture stays, cut to the window as it grows and fading with it), or slid by `shift` (the
/// picture rides along); cut to the window's rounded corners either way.
fn drawer_glass(whole: Rect, part: Rect, float: Option<f64>, shift: (f64, f64)) -> crate::blur::Glass {
    match float {
        Some(open) => {
            let (s, alpha) = drawermodel::float_look(open);
            let (cx, cy) = whole.center();
            let shape = Rect::new(cx + (whole.x - cx) * s, cy + (whole.y - cy) * s, whole.w * s, whole.h * s);
            crate::blur::Glass {
                area: part,
                shift: (0.0, 0.0),
                strength: GLASS_BLUR,
                shape: Some((shape, crate::look::round(crate::look::theme(), drawermodel::RADIUS * s))),
                alpha: alpha as f32,
            }
        }
        None => crate::blur::Glass {
            area: part,
            shift,
            strength: GLASS_BLUR,
            shape: Some((whole, crate::look::round(crate::look::theme(), drawermodel::RADIUS))),
            alpha: 1.0,
        },
    }
}

/// `items` grown or shrunk to `s` of their size about `centre` (the floating drawer coming).
fn scaled(items: &mut [Item], centre: (f64, f64), s: f64) {
    if s != 1.0 {
        items.iter_mut().for_each(|i| i.scale(centre, s));
    }
}

/// Which way the drawer comes in from an edge: (dx, dy) per px of its absence.
fn away(edge: Edge) -> (f64, f64) {
    match edge {
        Edge::Bottom => (0.0, 1.0),
        Edge::Top => (0.0, -1.0),
        Edge::Right => (1.0, 0.0),
        Edge::Left => (-1.0, 0.0),
    }
}

impl Dock {
    /// Settled hidden: forget the drawer (its search, its scroll, its panel), the menu and what
    /// was drawn, whatever put it away. True when there was something to forget.
    pub fn settle_hidden(&mut self, now: Instant) -> bool {
        if self.up() || self.animating(now) {
            return false;
        }
        let had = !self.views.is_empty()
            || self.drawer.is_some()
            || self.menu.is_some()
            || !self.blur_areas.is_empty();
        self.views.clear();
        self.blur_areas.clear();
        self.drawer = None;
        self.menu = None;
        had
    }

    /// Whether every touch is its own now: the drawer up or pulled, or a menu.
    pub fn modal(&self) -> bool {
        self.menu.is_some() || self.drawer.as_ref().is_some_and(|d| d.pulled.is_some() || d.open.to > 0.5)
    }

    /// Where to blur behind the drawer on `output`: the area where it rests, how far it is
    /// carried now and the strength.
    pub fn blur_area(&self, output: &str) -> Option<crate::blur::Glass> {
        self.blur_areas.get(output).copied()
    }

    /// Whether it is up (or coming): its touches are its own.
    pub fn up(&self) -> bool {
        self.drawer.as_ref().is_some_and(|d| d.pulled.is_some() || d.open.to > 0.5)
    }

    /// Whether something of it is moving (the next frame draws again).
    pub fn animating(&self, now: Instant) -> bool {
        self.drawer.as_ref().is_some_and(|d| {
            d.pulled.is_some() || !d.open.done(now) || d.scroll_spring.is_some_and(|s| !s.done(now))
        })
    }

    /// Whether this finger is the drawer's.
    pub fn touching(&self, slot: u32) -> bool {
        self.touches.contains_key(&slot)
    }

    /// The search field takes the keyboard's keys.
    pub fn typing(&self) -> bool {
        self.drawer.as_ref().is_some_and(|d| d.typing && d.open.to > 0.5)
    }

    /// The panel the drawer is on (the keyboard goes there; stacked, the lower one).
    pub fn drawer_output(&self) -> Option<String> {
        let d = self.drawer.as_ref()?;
        match self.space.as_ref() {
            Some(space) if space.stacked => space.panels.last().map(|(name, _, _)| name.clone()),
            _ => Some(d.on.clone()),
        }
    }

    /// What `output` shows of the drawer and the menu, front first.
    pub fn elements(&mut self, renderer: &mut GlesRenderer, output: &Output) -> Vec<Element> {
        let name = output.name();
        let Some(view) = self.views.get(&name) else {
            return Vec::new();
        };
        let scale = output.current_scale().fractional_scale();
        let mut out = self.painter.elements(renderer, &format!("dock/{name}/menu"), &view.menu, scale, None);
        let alpha = view.alpha.unwrap_or(1.0);
        out.extend(self.painter.elements_alpha(
            renderer,
            &format!("dock/{name}/grid"),
            &view.grid,
            scale,
            view.clip,
            alpha,
        ));
        out.extend(self.painter.elements_alpha(
            renderer,
            &format!("dock/{name}/frame"),
            &view.frame,
            scale,
            None,
            alpha,
        ));
        out
    }
}

impl DuoWc {
    /// The panels the drawer may open on (lit, in use), with their bottom edges; the taskbar's
    /// strip taken off along them (the drawer comes out of the taskbar, as a start menu does).
    fn dock_panels(&self) -> Vec<Panel> {
        self.outputs
            .iter()
            .filter(|o| o.name().starts_with("DSI") && self.is_lit(&o.name()) && self.pose.in_use(&o.name()))
            .filter_map(|o| {
                let g = self.space.output_geometry(o)?;
                let edge = self.home_edge(&o.name());
                let full = Rect::new(g.loc.x as f64, g.loc.y as f64, g.size.w as f64, g.size.h as f64);
                let strip = self.handle_room(&o.name()) > 0;
                let room = if strip { self.taskbar_depth(&o.name()) } else { 0.0 };
                Some(Panel { name: o.name(), rect: off_strip(full, edge, room), edge })
            })
            .collect()
    }

    /// The newest window's id (ids only grow).
    fn dock_newest_window(&self) -> u64 {
        self.space.elements().map(|w| crate::state::window_data(w).id).max().unwrap_or(0)
    }

    /// Whether a shell surface drawn in front of the drawer shows ([`in_front`]).
    fn dock_covered(&self) -> bool {
        let now = Instant::now();
        self.shade_open()
            || self.outputs.iter().any(|o| {
                let shade_open = crate::drawer::with(|d| d.interactive_on(&o.name(), now)).is_some();
                smithay::desktop::layer_map_for_output(o).layers().any(|l| {
                    l.layer() == smithay::wayland::shell::wlr_layer::Layer::Overlay
                        && in_front(l.namespace(), shade_open)
                })
            })
    }

    /// The panels' scale (they share one).
    fn dock_scale(&self) -> f64 {
        self.outputs
            .iter()
            .find(|o| o.name().starts_with("DSI"))
            .map(|o| o.current_scale().fractional_scale())
            .unwrap_or(1.0)
    }

    /// Whether the drawer may show now.
    fn dock_allowed(&self) -> bool {
        self.folio_shell()
            && !self.lock.locked
            && !self.taskview.open
            && self.ambient.is_none()
            && !self.laptop_on()
    }

    /// The settings and the app list, read again when changed; the icon thread started (the
    /// taskbar's way in: crate::taskbar).
    pub fn dock_refresh_now(&mut self) {
        self.dock_refresh();
    }

    /// The apps installed (as last read).
    pub fn dock_app_list(&self) -> Vec<crate::apps::App> {
        self.dock.apps.as_ref().map(|a| a.list.clone()).unwrap_or_default()
    }

    /// The favourites shown (`dock.json`'s `pinned`, not hidden, installed).
    pub fn dock_favourites(&self) -> Vec<String> {
        let apps = self.dock.apps.as_ref();
        self.dock
            .prefs
            .pinned
            .iter()
            .filter(|id| !self.dock.prefs.hidden.contains(id) && apps.is_some_and(|a| a.get(id).is_some()))
            .cloned()
            .collect()
    }

    /// Whether the dock is a thin line beside an app, and on the home screens ([`crate::thinbar`]).
    pub fn dock_thin(&self) -> (bool, bool) {
        (self.dock.prefs.thin_beside_apps, self.dock.prefs.thin_at_home)
    }

    /// Keep another of them.
    pub fn dock_set_thin(&mut self, (beside_apps, at_home): (bool, bool)) {
        if self.dock_thin() != (beside_apps, at_home) {
            self.dock.prefs.thin_beside_apps = beside_apps;
            self.dock.prefs.thin_at_home = at_home;
            self.dock_save();
        }
    }

    /// Whether the drawer's painter (the taskbar draws with it too) keeps an image.
    pub fn dock_has_image(&self, key: &str) -> bool {
        self.dock.painter.has_image(key)
    }

    /// Keep an image in the drawer's painter.
    pub fn dock_set_image(&mut self, key: &str, pixels: &[u8], size: (i32, i32)) {
        self.dock.painter.set_image(key, pixels, size);
    }

    /// Ask for the icons of `ids` at `px` pixels (the drawer's shape) where not drawn or asked
    /// for yet; the image key of an app's icon at that size.
    pub fn dock_want_icons(&mut self, ids: &[String], px: u32) -> Box<dyn Fn(&str) -> String> {
        let shape = self.dock.prefs.shape;
        for id in ids {
            let key = IconKey { app: id.clone(), size_px: px, shape, tint: None };
            if self.dock.painter.has_image(&icon_key(id, px, shape)) || self.dock.pending.contains(&key) {
                continue;
            }
            let icon = self.dock.apps.as_ref().and_then(|a| a.get(id)).and_then(|a| a.icon.clone());
            if let Some(worker) = self.dock.icons.as_ref() {
                worker.request(key.clone(), icon);
                self.dock.pending.insert(key);
            }
        }
        Box::new(move |id: &str| icon_key(id, px, shape))
    }

    fn dock_apps_fresh(&mut self) {
        let lang = std::env::var("LANG").unwrap_or_default();
        Apps::freshen(&mut self.dock.apps, &crate::apps::data_dirs(), &lang);
    }

    /// The settings and the app list, read again when changed; the icon thread started.
    fn dock_refresh(&mut self) {
        let mtime = dockprefs::mtime();
        self.dock_apps_fresh();
        if self.dock.prefs_mtime != mtime || self.dock.prefs_mtime.is_none() {
            let apps = self.dock.apps.as_ref();
            let installed = |id: &str| apps.is_some_and(|a| a.get(id).is_some());
            let prefs = dockprefs::load(&installed);
            if (prefs.icon_size, prefs.shape) != (self.dock.prefs.icon_size, self.dock.prefs.shape) {
                self.dock.painter.forget_images();
                self.dock.pending.clear();
            }
            self.dock.prefs = prefs;
            self.dock.prefs_mtime = mtime;
        }
        if self.dock.icons.is_none() {
            self.dock.icons =
                Some(IconWorker::new(&self.loop_handle, THEME, |state: &mut DuoWc, key, pixels| {
                    state.dock_icon_ready(key, pixels)
                }));
        }
    }

    /// A finished icon from the icon thread.
    pub fn dock_icon_ready(&mut self, key: IconKey, pixels: Vec<u8>) {
        let name = icon_key(&key.app, key.size_px, key.shape);
        self.dock.painter.set_image(&name, &pixels, (key.size_px as i32, key.size_px as i32));
        self.dock.pending.remove(&key);
        if self.dock.up() || self.dock.animating(Instant::now()) || !self.taskbar.hits.is_empty() {
            self.queue_redraw_all();
        }
    }

    /// The drawer's first moment on `output`: the settings and the apps read, the layout and
    /// the newest window noted, a new drawer unless one is still there.
    fn drawer_start(&mut self, output: &str, now: Instant) {
        self.dock_refresh();
        self.dock.layout_key = layout_key(&self.dock_panels());
        self.dock.windows_seen = self.dock_newest_window();
        let fresh = self.dock.drawer.as_ref().is_none_or(|d| d.open.to < 0.5 && d.pulled.is_none());
        if fresh {
            // a new one (no old search or scroll)
            self.dock.drawer = Some(Drawer::new(output, now));
        }
        if let Some(d) = self.dock.drawer.as_mut() {
            d.on = output.to_owned();
        }
    }

    /// Open the drawer on `output` on a spring (a short carry over an app, `duoctl`).
    pub fn dock_show(&mut self, output: &str) {
        self.drawer_open(output);
    }

    /// The finger pulls the drawer in from the bottom edge: `travel` from the edge on a panel
    /// `panel_h` deep.
    pub fn dock_pull(&mut self, output: &str, travel: f64, panel_h: f64) {
        if !self.dock_allowed() {
            return;
        }
        let now = Instant::now();
        if self.dock.drawer.as_ref().is_none_or(|d| d.pulled.is_none()) {
            self.drawer_start(output, now);
            self.dock.pull_samples.clear();
            self.dock.menu = None;
        }
        let open = (travel / (panel_h * DRAWER_SPAN).max(1.0)).clamp(0.0, 1.0);
        if let Some(d) = self.dock.drawer.as_mut() {
            d.pulled = Some(open);
        }
        self.dock.pull_samples.push((now, travel));
        self.queue_redraw_all();
    }

    /// The pulling finger lifted: the drawer settles open or closed on the drawers' rules
    /// ([`crate::drawer::settles_open`]).
    pub fn dock_release(&mut self, output: &str, panel_h: f64) {
        let now = Instant::now();
        let speed = velocity(&self.dock.pull_samples);
        self.dock.pull_samples.clear();
        let Some(d) = self.dock.drawer.as_mut() else {
            return;
        };
        let Some(open) = d.pulled.take() else {
            return;
        };
        let per_second = speed / (panel_h * DRAWER_SPAN).max(1.0);
        let stays = crate::drawer::settles_open(open, per_second);
        d.open = Spring::moving(open, per_second, if stays { 1.0 } else { 0.0 }, now, SETTLE);
        info!(output, drawer = stays, "drawer let go");
        self.queue_redraw_all();
    }

    /// Open the drawer on `output`.
    pub fn drawer_open(&mut self, output: &str) {
        if !self.dock_allowed() {
            return;
        }
        let now = Instant::now();
        self.dock.menu = None;
        self.drawer_start(output, now);
        if let Some(d) = self.dock.drawer.as_mut() {
            d.open.retarget(1.0, now);
        }
        info!(output, "drawer opens");
        self.queue_redraw_all();
    }

    /// Close the drawer, on its spring.
    pub fn drawer_close(&mut self, why: &str) {
        let now = Instant::now();
        if let Some(d) = self.dock.drawer.as_mut() {
            if let Some(open) = d.pulled.take() {
                d.open = Spring::at(open, now, SETTLE);
            }
            d.typing = false;
            d.open.retarget(0.0, now);
            debug!(why, "drawer closes");
        }
        self.dock.menu = None;
        self.queue_redraw_all();
    }

    /// Put the drawer away (and forget its fingers).
    pub fn dock_hide(&mut self, why: &str) {
        if !self.dock.up() && self.dock.views.is_empty() {
            return;
        }
        self.drawer_close(why);
        self.dock.touches.clear();
        info!(why, "drawer put away");
        self.queue_redraw_all();
    }

    /// Take the drawer away at once, without its slide (the overview opening over it).
    pub fn dock_vanish(&mut self, why: &str) {
        self.dock_touch_cancel();
        self.dock.drawer = None;
        self.dock.menu = None;
        self.dock.views.clear();
        self.dock.blur_areas.clear();
        self.dock.pull_samples.clear();
        info!(why, "drawer gone");
        self.queue_redraw_all();
    }

    /// A back swipe: the menu, then the drawer goes.
    pub fn dock_back(&mut self) {
        if self.dock.menu.take().is_some() {
            self.queue_redraw_all();
        } else {
            self.dock_hide("back");
        }
    }

    /// Whether the drawer is up.
    pub fn dock_up(&self) -> bool {
        self.dock.up()
    }

    /// The search field takes the keyboard's keys.
    pub fn dock_typing(&self) -> bool {
        self.dock.typing()
    }

    /// The search field lets the keyboard go (its put-away button).
    pub fn dock_stop_typing(&mut self) {
        if let Some(d) = self.dock.drawer.as_mut() {
            d.typing = false;
        }
        self.queue_redraw_all();
    }

    /// The keyboard's keys, into the search field.
    pub fn dock_keys(&mut self, events: &[(u32, bool)], label: &dyn Fn(u32, bool) -> Option<String>) {
        let Some(d) = self.dock.drawer.as_mut() else {
            return;
        };
        match drawermodel::apply_keys(&mut d.query, events, label) {
            Edit::None => {}
            Edit::Changed => {
                d.scroll = 0.0;
                d.scroll_spring = None;
                self.queue_redraw_all();
            }
            Edit::Enter => {
                let first = self.dock.found.iter().flatten().next().cloned();
                let output = self.dock.drawer_output().unwrap_or_default();
                if let Some(app) = first {
                    self.dock_launch(&app, &output);
                }
            }
        }
    }

    /// Whether `app` (its desktop file's name) is there to launch, installed just now or not.
    pub fn dock_has_app(&mut self, app: &str) -> bool {
        self.dock_apps_fresh();
        self.dock.apps.as_ref().is_some_and(|a| a.get(app).is_some())
    }

    /// Start an app, or bring its window forward when it has one.
    pub fn dock_launch(&mut self, app: &str, output: &str) {
        self.dock_hide("an app was chosen");
        let apps = self.dock.apps.as_ref().map(|a| a.list.clone()).unwrap_or_default();
        // its most recent window (the space's front last)
        let window = self
            .space
            .elements()
            .rev()
            .find(|w| {
                let id = crate::state::app_id_and_title(w).0.unwrap_or_default();
                !id.is_empty() && (crate::apps::match_window(&apps, &id).as_deref() == Some(app) || id == app)
            })
            .cloned();
        if let Some(window) = window {
            info!(app, "drawer: the app's window forward");
            self.activate_window(&window);
            return;
        }
        let Some(path) = self.dock.apps.as_ref().and_then(|a| a.get(app)).map(|a| a.path.clone()) else {
            warn!(app, "drawer: no such app");
            return;
        };
        self.launch_desktop_file(&path, output, app);
    }

    /// Start the app of a desktop file through [`LAUNCHER`] (the session's environment, `gio
    /// launch`), with an activation token and the launch hint for `output`; `what` for the log.
    fn launch_desktop_file(&mut self, path: &std::path::Path, output: &str, what: &str) {
        let token = self.activation_state.create_external_token(None).0.clone();
        let since = Instant::now();
        self.launch_hint = Some(crate::state::LaunchHint {
            output: output.to_owned(),
            until: since + crate::state::launch_wait(what),
            since,
        });
        self.boost_start();
        let spawned = std::process::Command::new(LAUNCHER)
            .arg(path)
            .env("XDG_ACTIVATION_TOKEN", token.as_str())
            .env("DESKTOP_STARTUP_ID", token.as_str())
            .stdin(std::process::Stdio::null())
            .spawn();
        match spawned {
            Ok(mut child) => {
                info!(what, output, "starting");
                // reaped off the loop: gio launch exits once the app is started
                let _ = std::thread::Builder::new().name("duo-wc-launch".into()).spawn(move || {
                    let _ = child.wait();
                });
            }
            Err(err) => warn!(what, %err, "cannot start {LAUNCHER}"),
        }
    }

    /// The interface's colours looked at again ([`crate::look::refresh`]): changed, what was
    /// drawn with the old ones is made again (the keyboard, the drawer, the shade, the tinted
    /// icons).
    pub fn look_update(&mut self) {
        if !crate::look::refresh(Instant::now()) {
            return;
        }
        info!("the interface's colours changed");
        self.osk_restyle();
        self.dock.views.clear();
        self.dock.painter.forget_images();
        self.dock.pending.clear();
        self.shade_restyle();
        self.pen_menu_restyle();
        self.annotate_restyle();
        self.power_menu_restyle();
        self.queue_redraw_all();
    }

    /// Bring the drawer's state up to date for the next frame (each turn of the loop).
    pub fn dock_update(&mut self) {
        let now = Instant::now();
        if !self.dock.up() && !self.dock.animating(now) {
            if self.dock.settle_hidden(now) {
                self.queue_redraw_all();
            }
            return;
        }
        let panels = self.dock_panels();
        if !self.dock_allowed() || panels.is_empty() {
            self.dock_hide("not now");
            self.dock.views.clear();
            return;
        }
        if self.dock.up() && self.dock_newest_window() > self.dock.windows_seen {
            self.dock_hide("a window opened");
        }
        if self.dock.up() && self.dock_covered() {
            self.dock_hide("something came in front");
        }
        if layout_key(&panels) != self.dock.layout_key {
            self.dock_hide("the panels changed");
            self.dock.views.clear();
            self.dock.layout_key = layout_key(&panels);
            return;
        }
        // a drawer closed and settled: gone
        if self
            .dock
            .drawer
            .as_ref()
            .is_some_and(|d| d.pulled.is_none() && d.open.to < 0.5 && d.open.done(now))
        {
            self.dock.drawer = None;
        }
        if let Some(d) = self.dock.drawer.as_mut() {
            if let Some(s) = d.scroll_spring {
                d.scroll = s.value(now);
                if s.done(now) {
                    d.scroll_spring = None;
                }
            }
        }
        let scale = self.dock_scale();
        let apps = self.dock.apps.clone().unwrap_or_default();
        let prefs = self.dock.prefs.clone();
        let drawer_px = (prefs.icon_size.px() * scale).round() as u32;
        let shape = prefs.shape;

        // the drawer: a sheet on the screen swiped on, from its bottom edge
        let drawer_now = self.dock.drawer.as_ref().map(|d| {
            (
                d.pulled.unwrap_or_else(|| d.open.value(now)).clamp(0.0, 1.2),
                d.on.clone(),
                d.scroll,
                d.query.clone(),
            )
        });
        let mut found: Vec<Option<String>> = Vec::new();
        let mut favourites = 0;
        let mut sheet: Option<(String, Space, Layout, Edge)> = None;
        if let Some((_, on, _, query)) = &drawer_now {
            if let Some(p) = panels.iter().find(|p| p.name == *on) {
                // stacked (two panels turned wide): its own grid
                let stacked = panels.len() == 2 && p.rect.w > p.rect.h;
                let grid = if stacked { prefs.stacked } else { prefs.side };
                let bar = |name: &str| {
                    if self.layer_shown(name, &["duo-folio-bar"]) {
                        drawermodel::TOP_BAR
                    } else {
                        0.0
                    }
                };
                // along the absolute bottom, coming in from it; stacked, floating in the middle
                // of both panels and the hinge as one tall screen (drawermodel::float_sheet)
                let (space, l) = if stacked && p.edge.is_side() {
                    let gap = crate::layout::HINGE_GAP_PX as f64 / scale;
                    let both: Vec<(String, Rect)> = panels.iter().map(|q| (q.name.clone(), q.rect)).collect();
                    let space = drawermodel::space(&both, gap);
                    let l = drawermodel::float_sheet(&space, grid, prefs.icon_size.px(), prefs.labels);
                    (space, l)
                } else {
                    let local = Rect::new(0.0, 0.0, p.rect.w, p.rect.h);
                    let l = drawermodel::sheet(
                        local,
                        p.edge,
                        grid,
                        prefs.icon_size.px(),
                        prefs.labels,
                        bar(&p.name),
                    );
                    (drawermodel::space(&[(p.name.clone(), local)], 0.0), l)
                };
                let matched: Vec<String> = drawermodel::search(&apps.list, &prefs.hidden, query)
                    .into_iter()
                    .map(|i| apps.list[i].id.clone())
                    .collect();
                if query.trim().is_empty() {
                    let shown: Vec<String> =
                        prefs.pinned.iter().filter(|f| !prefs.hidden.contains(f)).cloned().collect();
                    (found, favourites) = slots(&shown, &matched, l.columns as usize);
                } else {
                    found = matched.into_iter().map(Some).collect();
                }
                sheet = Some((p.name.clone(), space, l, p.edge));
            }
        }
        for id in found.iter().flatten() {
            let key = IconKey { app: id.clone(), size_px: drawer_px, shape, tint: None };
            if !self.dock.painter.has_image(&icon_key(id, drawer_px, shape))
                && !self.dock.pending.contains(&key)
            {
                let icon = apps.get(id).and_then(|a| a.icon.clone());
                if let Some(worker) = self.dock.icons.as_ref() {
                    worker.request(key.clone(), icon);
                    self.dock.pending.insert(key);
                }
            }
        }

        let has = |key: &str| self.dock.painter.has_image(key);
        // an icon not drawn yet: a quiet rounded square in its place
        let placeholder = |items: &mut Vec<Item>| {
            for item in items.iter_mut() {
                if let Item::Image { rect, key } = item {
                    if !has(key) {
                        *item = Item::Box {
                            rect: *rect,
                            radius: CORNER,
                            fill: pal().raised,
                            alpha: 1.0,
                            edge: None,
                            skin: Skin::Plain,
                        };
                    }
                }
            }
        };
        let mut views: HashMap<String, View> = HashMap::new();
        let mut blur_areas: HashMap<String, crate::blur::Glass> = HashMap::new();
        for p in &panels {
            let mut view = View::default();
            if let (Some((open_value, _, scroll, query)), Some((_, space, l, edge))) = (&drawer_now, &sheet) {
                if space.panels.iter().any(|(n, _, _)| *n == p.name) {
                    let shown_apps: Vec<Option<&crate::apps::App>> =
                        found.iter().map(|id| id.as_ref().and_then(|id| apps.get(id))).collect();
                    let v = dockview::drawer(
                        space,
                        l,
                        Shown { apps: &shown_apps, favourites, scroll: *scroll, query, labels: prefs.labels },
                        &p.name,
                        &|id: &str| icon_key(id, drawer_px, shape),
                    );
                    let (mut frame, mut grid) = (v.frame, v.grid);
                    placeholder(&mut grid);
                    let mine =
                        drawermodel::to_local(space, l.window).into_iter().find(|(o, _, _)| *o == p.name);
                    if space.stacked {
                        // floating: it grows about its middle and fades in, where it is
                        let (s, alpha) = drawermodel::float_look(*open_value);
                        let centre = mine.as_ref().map(|(_, whole, _)| whole.center()).unwrap_or((0.0, 0.0));
                        scaled(&mut frame, centre, s);
                        scaled(&mut grid, centre, s);
                        let mut clip = vec![Item::Image { rect: v.clip, key: String::new() }];
                        scaled(&mut clip, centre, s);
                        if let Some(Item::Image { rect, .. }) = clip.first() {
                            view.clip = Some(*rect);
                        }
                        view.alpha = Some(alpha as f32);
                        if let Some((_, whole, part)) = mine {
                            blur_areas.insert(
                                p.name.clone(),
                                drawer_glass(whole, part, Some(*open_value), (0.0, 0.0)),
                            );
                        }
                    } else {
                        // the sheet slides in from the edge the swipe came from, over the content
                        let (sx, sy) = away(*edge);
                        let doff = (1.0 - open_value.min(1.0)) * slide_depth(l, *edge, (p.rect.w, p.rect.h));
                        shifted(&mut frame, sx * doff, sy * doff);
                        shifted(&mut grid, sx * doff, sy * doff);
                        view.clip =
                            Some(Rect::new(v.clip.x + sx * doff, v.clip.y + sy * doff, v.clip.w, v.clip.h));
                        // the glass under its part on this panel
                        if let Some((_, whole, part)) = mine {
                            blur_areas.insert(
                                p.name.clone(),
                                drawer_glass(whole, part, None, (sx * doff, sy * doff)),
                            );
                        }
                    }
                    view.frame = frame;
                    view.grid = grid;
                    if *open_value > 0.9 {
                        view.hits = v.hits;
                    }
                }
            }
            if let Some(m) = self.dock.menu.as_ref().filter(|m| m.output == p.name) {
                let (items, hits) = dockview::menu(m.at, (p.rect.w, p.rect.h), &m.app, m.favourite);
                view.menu = items;
                let mut all = hits;
                all.append(&mut view.hits);
                view.hits = all;
            }
            if !view.frame.is_empty() || !view.menu.is_empty() {
                views.insert(p.name.clone(), view);
            }
        }
        self.dock.views = views;
        self.dock.blur_areas = blur_areas;
        self.dock.space = sheet.as_ref().map(|(_, space, _, _)| space.clone());
        self.dock.layout = sheet.map(|(_, _, l, _)| l);
        self.dock.found = found;
        self.dock.favourites = favourites;
        if std::mem::take(&mut self.dock.blur.catch_up) {
            // a blur held back (made a moment ago): drawn again once the wait is over
            let timer = Timer::from_duration(crate::blur::MIN_GAP);
            let _ = self.loop_handle.insert_source(timer, |_, _, state: &mut DuoWc| {
                state.queue_redraw_all();
                TimeoutAction::Drop
            });
        }
    }

    /// Whether `at` on `output` is on the drawer or a menu (not beside them).
    pub fn dock_hits(&self, output: &str, at: Point<f64, Logical>) -> bool {
        let origin = self.output_by_name(output).and_then(|o| self.space.output_geometry(&o)).map(|g| g.loc);
        let Some(origin) = origin else {
            return false;
        };
        let (x, y) = (at.x - origin.x as f64, at.y - origin.y as f64);
        self.dock.views.get(output).is_some_and(|v| dockview::hit(&v.hits, x, y) != Hit::Outside)
    }

    /// Whether a touch at `at` on `output` is the drawer's (while it is up: every touch).
    pub fn dock_takes(&self, output: &str, at: Point<f64, Logical>) -> bool {
        !self.dock.views.is_empty() && (self.dock.modal() || self.dock_hits(output, at))
    }

    /// Whether every touch is the drawer's now.
    pub fn dock_modal(&self) -> bool {
        self.dock.modal() && !self.dock.views.is_empty()
    }

    /// A finger down on the drawer or the menu (or beside them).
    pub fn dock_touch_down(&mut self, slot: u32, output: &str, at: Point<f64, Logical>, _time: u32) -> bool {
        if !self.dock_takes(output, at) {
            return false;
        }
        let local = self.output_by_name(output).and_then(|o| self.space.output_geometry(&o)).map(|g| g.loc);
        let Some(origin) = local else {
            return false;
        };
        let (x, y) = (at.x - origin.x as f64, at.y - origin.y as f64);
        let hit = self.dock.views.get(output).map(|v| dockview::hit(&v.hits, x, y)).unwrap_or(Hit::Outside);
        self.dock.gen += 1;
        let gen = self.dock.gen;
        let in_drawer = matches!(hit, Hit::Window | Hit::Search | Hit::App(_));
        let scrolling = match hit {
            Hit::Window | Hit::App(_) => self.dock.drawer.as_ref().map(|d| d.scroll),
            _ => None,
        };
        let now = Instant::now();
        let mut stopped_fling = false;
        if let Some(d) = self.dock.drawer.as_mut() {
            if scrolling.is_some() {
                stopped_fling = d.scroll_spring.is_some_and(|s| !s.done(now));
                d.scroll_spring = None;
            }
        }
        self.dock.touches.insert(
            slot,
            DockTouch {
                output: output.to_owned(),
                start: (x, y),
                at: (x, y),
                hit: hit.clone(),
                moved: false,
                scrolling,
                samples: vec![(now, y)],
                gen,
                stopped_fling,
                in_drawer,
                closing: None,
                moves: vec![(now, 0.0, 0.0)],
            },
        );
        if let Hit::App(app) = hit {
            // held: the icon's menu
            let hold = Duration::from_millis(crate::gesture::HOLD_MS);
            let _ =
                self.loop_handle.insert_source(Timer::from_duration(hold), move |_, _, state: &mut DuoWc| {
                    state.dock_hold(slot, gen, &app);
                    TimeoutAction::Drop
                });
        }
        self.touch_slots.insert(slot, crate::state::TouchSlot::held(output, at, 0));
        true
    }

    /// A finger held still on an icon: its menu.
    fn dock_hold(&mut self, slot: u32, gen: u64, app: &str) {
        let Some(t) = self.dock.touches.get(&slot).filter(|t| t.gen == gen && !t.moved) else {
            return;
        };
        let (output, start) = (t.output.clone(), t.start);
        let at = self
            .dock
            .views
            .get(&output)
            .and_then(|v| {
                v.hits.iter().find(|(r, h)| *h == Hit::App(app.to_owned()) && r.contains(start.0, start.1))
            })
            .map(|(r, _)| *r)
            .unwrap_or(Rect::new(start.0 - 26.0, start.1 - 26.0, 52.0, 52.0));
        let favourite = self.dock.prefs.pinned.iter().any(|p| p == app);
        self.dock.menu = Some(Menu { output, at, app: app.to_owned(), favourite });
        // the finger that opened it lifts without a tap
        if let Some(t) = self.dock.touches.get_mut(&slot) {
            t.moved = true;
        }
        self.queue_redraw_all();
    }

    /// A finger on the drawer moved.
    pub fn dock_touch_motion(&mut self, slot: u32, at: Point<f64, Logical>) -> bool {
        let Some(t) = self.dock.touches.get(&slot).cloned() else {
            return false;
        };
        let local =
            self.output_by_name(&t.output).and_then(|o| self.space.output_geometry(&o)).map(|g| g.loc);
        let Some(origin) = local else {
            return true;
        };
        let (x, y) = (at.x - origin.x as f64, at.y - origin.y as f64);
        let moved = t.moved || (x - t.start.0).hypot(y - t.start.1) > SLOP;
        let (dx, dy) = (x - t.start.0, y - t.start.1);
        let closing = t.closing.or_else(|| self.drawer_carry(&t, dx, dy));
        if let Some(carry) = closing {
            // the drawer follows the finger away: the opening pull backwards
            if let Some(d) = self.dock.drawer.as_mut() {
                d.pulled = Some(carried(carry.along(dx, dy), carry.depth));
                d.typing = false;
            }
            self.dock.menu = None;
        } else if let (Some(start_scroll), Some(d), Some(l)) =
            (t.scrolling, self.dock.drawer.as_mut(), self.dock.layout.as_ref())
        {
            let max = drawermodel::max_scroll(l, self.dock.found.len());
            d.scroll = (start_scroll - (y - t.start.1)).clamp(0.0, max);
        }
        if let Some(t) = self.dock.touches.get_mut(&slot) {
            t.at = (x, y);
            t.moved = moved;
            t.closing = closing;
            t.samples.push((Instant::now(), y));
            t.moves.push((Instant::now(), dx, dy));
        }
        self.queue_redraw_all();
        true
    }

    /// The carry this finger starts on the open drawer, `dx`, `dy` from where it went down
    /// ([`carry_axes`], [`starts_closing`]), else None.
    fn drawer_carry(&self, t: &DockTouch, dx: f64, dy: f64) -> Option<Carry> {
        if !t.in_drawer || self.dock.menu.is_some() {
            return None;
        }
        let on_it = self.dock.space.as_ref().is_some_and(|s| s.panels.iter().any(|(n, _, _)| *n == t.output));
        let d = self.dock.drawer.as_ref().filter(|d| on_it && d.open.to > 0.5)?;
        if d.pulled.is_some() {
            return None;
        }
        let l = self.dock.layout.as_ref()?;
        let edge = self.home_edge(&t.output);
        let scroll = t.scrolling.unwrap_or(d.scroll);
        let max = drawermodel::max_scroll(l, self.dock.found.len());
        carry_axes(edge).into_iter().find_map(|axis| {
            let toward = dx * axis.0 + dy * axis.1;
            let across = dx * axis.1.abs() + dy * axis.0.abs();
            if !starts_closing(toward, across, carry_free(axis, scroll, max)) {
                return None;
            }
            // back towards its edge: the sheet follows the finger
            let panel = self
                .output_by_name(&t.output)
                .and_then(|o| self.space.output_geometry(&o))
                .map(|g| (g.size.w as f64, g.size.h as f64))
                .unwrap_or((l.window.x + l.window.w, l.window.y + l.window.h));
            let depth = slide_depth(l, edge, panel);
            Some(Carry { axis, depth: depth.max(1.0) })
        })
    }

    /// The finger that carried the drawer away lifted (at `speed` px/s along the carry, the
    /// carry `depth` px), or went: the drawer settles open or away on the drawers' rules, on
    /// its spring from where the finger left it.
    fn drawer_let_go(&mut self, speed: f64, depth: f64) {
        let now = Instant::now();
        let Some(d) = self.dock.drawer.as_mut() else {
            return;
        };
        let Some(open) = d.pulled.take() else {
            return;
        };
        let per_second = -speed / depth.max(1.0);
        let stays = crate::drawer::settles_open(open, per_second);
        d.open = Spring::moving(open, per_second, if stays { 1.0 } else { 0.0 }, now, SETTLE);
        info!(drawer = stays, speed, "drawer carried and let go");
        self.queue_redraw_all();
    }

    /// A finger on the drawer lifted.
    pub fn dock_touch_up(&mut self, slot: u32, _time: u32) -> bool {
        let Some(t) = self.dock.touches.remove(&slot) else {
            return false;
        };
        self.touch_slots.remove(&slot);
        let now = Instant::now();
        if let Some(carry) = t.closing {
            self.drawer_let_go(carry.speed(&t.moves), carry.depth);
            return true;
        }
        let lift = lift_action(t.scrolling.is_some(), t.moved, t.stopped_fling);
        if lift == Lift::Rest {
            // let go: on with its speed (none if it did not move), to rest on a whole row
            let speed = if t.moved { velocity(&t.samples) } else { 0.0 };
            if let (Some(d), Some(l)) = (self.dock.drawer.as_mut(), self.dock.layout.as_ref()) {
                let target = drawermodel::rest(l, self.dock.found.len(), d.scroll - speed * 0.3);
                d.scroll_spring = Some(Spring::moving(d.scroll, -speed, target, now, SCROLL));
            }
            self.queue_redraw_all();
            return true;
        }
        if lift == Lift::Nothing {
            return true;
        }
        match t.hit {
            Hit::App(app) => {
                self.dock.menu = None;
                self.dock_launch(&app, &t.output);
            }
            Hit::Search => {
                if let Some(d) = self.dock.drawer.as_mut() {
                    d.typing = true;
                }
            }
            Hit::MenuPin(app) => {
                if !self.dock.prefs.pinned.contains(&app) {
                    self.dock.prefs.pinned.push(app);
                }
                self.dock.menu = None;
                self.dock_save();
            }
            Hit::MenuUnpin(app) => {
                self.dock.prefs.pinned.retain(|p| *p != app);
                self.dock.menu = None;
                self.dock_save();
            }
            Hit::MenuHide(app) => {
                if !self.dock.prefs.hidden.contains(&app) {
                    self.dock.prefs.hidden.push(app);
                }
                self.dock.menu = None;
                self.dock_save();
            }
            Hit::Window => {
                if self.dock.menu.take().is_none() {
                    if let Some(d) = self.dock.drawer.as_mut() {
                        d.typing = false;
                    }
                }
            }
            Hit::Outside => {
                if self.dock.menu.take().is_none() {
                    self.dock_hide("a tap beside it");
                }
            }
        }
        self.queue_redraw_all();
        true
    }

    /// Every finger on the drawer went (a cancel).
    pub fn dock_touch_cancel(&mut self) {
        // a drawer being carried settles where the finger left it
        if let Some(carry) = self.dock.touches.values().find_map(|t| t.closing) {
            self.drawer_let_go(0.0, carry.depth);
        }
        let slots: Vec<u32> = self.dock.touches.keys().copied().collect();
        for slot in slots {
            self.touch_slots.remove(&slot);
        }
        self.dock.touches.clear();
    }

    /// Write the settings the drawer changed (favourites, hidden apps).
    fn dock_save(&mut self) {
        if let Err(err) = dockprefs::save(&self.dock.prefs) {
            warn!(%err, "drawer: cannot save its settings");
        }
        self.dock.prefs_mtime = dockprefs::mtime();
    }

    /// Whether the drawer is moving (the next frame draws again).
    pub fn dock_animating(&self) -> bool {
        self.dock.animating(Instant::now())
    }

    /// The panel the drawer's search types on (the keyboard goes there).
    pub fn dock_typing_output(&self) -> Option<String> {
        self.dock.typing().then(|| self.dock.drawer_output()).flatten()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_drawer_s_glass_has_its_rounded_corners() {
        // the owner, 2026-12-12: "When the drawer animations play, the windows go from rounded
        // corners to square corners" (the glass was a plain rectangle under the rounded window)
        let whole = Rect::new(40.0, 300.0, 600.0, 700.0); // on past this panel (stacked)
        let part = Rect::new(40.0, 300.0, 600.0, 238.0);
        // sliding: the picture rides along, cut to the window's own rounded shape
        let g = drawer_glass(whole, part, None, (0.0, 120.0));
        assert_eq!((g.area, g.shift, g.alpha), (part, (0.0, 120.0), 1.0));
        assert_eq!(g.shape, Some((whole, drawermodel::RADIUS)));
        // floating: the picture stays where it is, cut to the window as it grows, fading with it
        let (s, a) = drawermodel::float_look(0.5);
        let g = drawer_glass(whole, part, Some(0.5), (0.0, 0.0));
        assert_eq!((g.area, g.shift, g.alpha), (part, (0.0, 0.0), a as f32));
        let (shape, radius) = g.shape.expect("rounded");
        assert!((shape.w - whole.w * s).abs() < 1e-9 && (shape.h - whole.h * s).abs() < 1e-9);
        assert!((radius - drawermodel::RADIUS * s).abs() < 1e-9);
        let (c, w) = (shape.center(), whole.center());
        assert!((c.0 - w.0).abs() < 1e-9 && (c.1 - w.1).abs() < 1e-9, "about its middle");
    }

    #[test]
    fn a_floating_drawer_s_items_grow_about_its_middle() {
        let mut items = vec![
            Item::Box {
                rect: Rect::new(100.0, 100.0, 200.0, 100.0),
                radius: 10.0,
                fill: [0.0; 3],
                alpha: 1.0,
                edge: None,
                skin: Skin::Plain,
            },
            Item::Text {
                rect: Rect::new(150.0, 120.0, 100.0, 20.0),
                text: "Files".into(),
                size: 14.0,
                colour: [0.0; 3],
            },
        ];
        scaled(&mut items, (200.0, 150.0), 0.5);
        match &items[0] {
            Item::Box { rect, radius, .. } => {
                assert_eq!((rect.x, rect.y, rect.w, rect.h), (150.0, 125.0, 100.0, 50.0));
                assert_eq!(*radius, 5.0);
            }
            other => panic!("{other:?}"),
        }
        match &items[1] {
            Item::Text { rect, size, .. } => {
                assert_eq!((rect.x, rect.y, rect.w, rect.h), (175.0, 135.0, 50.0, 10.0));
                assert_eq!(*size, 7.0);
            }
            other => panic!("{other:?}"),
        }
        // at its full size, unchanged
        let before = items.clone();
        scaled(&mut items, (200.0, 150.0), 1.0);
        assert_eq!(items, before);
    }

    #[test]
    fn the_drawer_draws_until_it_is_all_the_way_open() {
        // on the phone (2026-12-12): opened from the taskbar, the frames stopped short
        let t0 = Instant::now();
        let open = Spring::new(0.0, 1.0, t0, SETTLE);
        let rest = (0..2000u64).find(|ms| open.done(t0 + std::time::Duration::from_millis(*ms))).unwrap();
        assert!(open.value(t0 + std::time::Duration::from_millis(rest)) > 0.999);
    }

    #[test]
    fn layout_change_hides() {
        let p = |rect: Rect, edge: Edge| Panel { name: "DSI-1".into(), rect, edge };
        let upright = [p(Rect::new(0.0, 0.0, 538.0, 757.0), Edge::Bottom)];
        let turned = [p(Rect::new(0.0, 0.0, 757.0, 538.0), Edge::Bottom)];
        assert_ne!(layout_key(&upright), layout_key(&turned));
        assert_eq!(layout_key(&upright), layout_key(&upright.clone()));
        // one panel going dark changes it too
        let both = [upright[0].clone(), Panel { name: "DSI-2".into(), ..upright[0].clone() }];
        assert_ne!(layout_key(&upright), layout_key(&both));
    }

    #[test]
    fn what_comes_in_front_puts_the_drawer_away() {
        // a banner, a question, the shade pulled down: in front
        for ns in ["duo-banner", "duo-confirm", "duo-sim-pin", "duo-android-start"] {
            assert!(in_front(ns, false), "{ns}");
        }
        assert!(in_front("duo-folio-shade", true));
        // kept mapped, or not in the way: not
        assert!(!in_front("duo-folio-shade", false));
        assert!(!in_front("duo-ambient", false));
        assert!(!in_front("osk", false));
        assert!(!in_front("duo-volume", false));
    }

    #[test]
    fn a_settled_hidden_drawer_is_forgotten() {
        // put away by a lock, the overview, an ambient screen: the next drawer starts afresh
        let now = Instant::now();
        let mut dock = Dock {
            drawer: Some(Drawer {
                scroll: 300.0,
                query: "xyz".into(),
                typing: true,
                ..Drawer::new("DSI-2", now)
            }),
            ..Dock::default()
        };
        dock.blur_areas.insert(
            "DSI-2".into(),
            crate::blur::Glass::plain(Rect::new(8.0, 60.0, 741.0, 470.0), GLASS_BLUR),
        );
        assert!(dock.settle_hidden(now));
        assert!(dock.drawer.is_none() && dock.menu.is_none() && dock.views.is_empty());
        // no glass left behind it (a sliver of blur stayed at the screen's bottom)
        assert!(dock.blur_area("DSI-2").is_none());
        assert!(!dock.settle_hidden(now), "nothing left to forget");
    }

    #[test]
    fn favourites_first_their_row_ended_then_every_other_app() {
        let all: Vec<String> = ["a", "b", "c", "d", "e"].iter().map(|s| s.to_string()).collect();
        let fav: Vec<String> = ["d", "gone", "b"].iter().map(|s| s.to_string()).collect();
        let (s, n) = slots(&fav, &all, 4);
        // the favourites in their order (an app not shown left out), gaps to the row's end
        assert_eq!(n, 4);
        let want: Vec<Option<String>> = vec![
            Some("d".into()),
            Some("b".into()),
            None,
            None,
            Some("a".into()),
            Some("c".into()),
            Some("e".into()),
        ];
        assert_eq!(s, want);
        // a full row: no gaps
        let (s, n) = slots(&fav[..1], &all, 1);
        assert_eq!((n, s.len()), (1, 5));
        // none: every app, nothing marked
        let (s, n) = slots(&[], &all, 4);
        assert_eq!((n, s.len()), (0, 5));
    }

    #[test]
    fn a_lift_after_scrolling_or_stopping_a_fling_only_rests() {
        assert_eq!(lift_action(true, true, false), Lift::Rest);
        // a touch that only stopped a fling: rests on a whole row, launches nothing
        assert_eq!(lift_action(true, false, true), Lift::Rest);
        assert_eq!(lift_action(false, false, true), Lift::Rest);
        // a plain tap
        assert_eq!(lift_action(true, false, false), Lift::Tap);
        assert_eq!(lift_action(false, false, false), Lift::Tap);
        // moved without scrolling (a menu's finger): nothing
        assert_eq!(lift_action(false, true, false), Lift::Nothing);
    }

    #[test]
    fn a_swipe_towards_the_edge_carries_the_drawer() {
        // down (towards its edge) past the slop, more than sideways: it goes
        assert!(starts_closing(SLOP + 1.0, 2.0, true));
        // not yet, or mostly sideways, or away from the edge: no
        assert!(!starts_closing(SLOP - 1.0, 0.0, true));
        assert!(!starts_closing(30.0, 40.0, true));
        assert!(!starts_closing(-30.0, 0.0, true));
        // a grid scrolled down: the swipe scrolls it back first
        assert!(!starts_closing(40.0, 0.0, false));
    }

    #[test]
    fn the_drawer_goes_back_towards_the_absolute_bottom_only() {
        // the owner: it closes "relative down towards the absolute bottom", the edge it came from
        assert_eq!(carry_axes(Edge::Bottom), vec![(0.0, 1.0)]);
        assert_eq!(carry_axes(Edge::Top), vec![(0.0, -1.0)]);
        assert_eq!(carry_axes(Edge::Right), vec![(1.0, 0.0)]);
        assert_eq!(carry_axes(Edge::Left), vec![(-1.0, 0.0)]);
    }

    #[test]
    fn a_scrolled_grid_scrolls_before_it_goes() {
        assert!(carry_free((0.0, 1.0), 0.0, 500.0));
        assert!(!carry_free((0.0, 1.0), 120.0, 500.0));
        assert!(carry_free((0.0, -1.0), 500.0, 500.0));
        assert!(!carry_free((0.0, -1.0), 0.0, 500.0));
        assert!(carry_free((1.0, 0.0), 120.0, 500.0));
    }

    #[test]
    fn a_sheet_slides_all_the_way_out_through_its_edge() {
        // stacked: the sheet runs the panel's height at the right (the absolute bottom) and
        // slides in from there
        let panel = Rect::new(0.0, 0.0, 757.0, 538.0);
        let l = drawermodel::sheet(panel, Edge::Right, crate::dockprefs::STACKED, 48.0, true, 0.0);
        let d = slide_depth(&l, Edge::Right, (757.0, 538.0));
        // shifted right that far its left side is at the panel's right edge: out of sight
        assert!((l.window.x + d - 757.0).abs() < 1e-9, "{d}");
        // a bottom sheet from the bottom: as deep as it is
        let b = drawermodel::sheet(panel, Edge::Bottom, crate::dockprefs::STACKED, 48.0, true, 0.0);
        assert!((slide_depth(&b, Edge::Bottom, (757.0, 538.0)) - b.window.h).abs() < 1e-9);
    }

    #[test]
    fn the_drawer_follows_the_finger_away() {
        let depth = 600.0;
        assert_eq!(carried(0.0, depth), 1.0);
        assert_eq!(carried(-20.0, depth), 1.0);
        assert!((carried(300.0, depth) - 0.5).abs() < 1e-9);
        assert_eq!(carried(depth * 3.0, depth), 0.0);
    }

    #[test]
    fn velocity_from_samples() {
        let t0 = Instant::now();
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        assert_eq!(velocity(&[]), 0.0);
        assert_eq!(velocity(&[(at(0), 5.0)]), 0.0);
        // 100 px in the last 50 ms: 2000 px/s (older samples do not count)
        let v = velocity(&[(at(0), 0.0), (at(200), 0.0), (at(250), 100.0)]);
        assert!((v - 2000.0).abs() < 1.0, "{v}");
        // moving back: negative
        assert!(velocity(&[(at(0), 100.0), (at(40), 60.0)]) < 0.0);
    }
}
