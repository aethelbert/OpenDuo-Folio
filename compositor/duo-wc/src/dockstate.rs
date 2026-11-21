//! Folio's dock and app drawer, the live part: duo-wc shows them, draws them, takes their
//! touches and starts apps itself (no shell on the way). What they hold and where is pure:
//! [`crate::apps`], [`crate::appicons`], [`crate::dockprefs`], [`crate::dockmodel`],
//! [`crate::drawermodel`], [`crate::dockview`].
//!
//! - **Showing.** The edge swipe from the handle edge pulls the dock in with the finger (on
//!   the home screen; going on, the drawer window follows: [`DuoWc::dock_pull`],
//!   [`DuoWc::dock_release`]); over an app, a short carry let go with nothing targeted brings
//!   it on a spring ([`DuoWc::dock_show`]). Only when Folio is the shell, unlocked, without
//!   the overview, an ambient screen or laptop mode; a change of the panels' layout (a turn,
//!   a fold) puts it away.
//! - **Touches.** While it is up every touch is its own: a tap on an icon starts the app or
//!   brings its window forward, the drawer button opens the drawer, a touch held on an icon
//!   opens its menu (pin, unpin, hide), a pinned icon dragged along the dock moves, the drawer
//!   scrolls with the finger and rests on whole rows, and a tap anywhere else puts it away.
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
use crate::dockmodel::{self, Slot};
use crate::dockprefs::{self, Prefs};
use crate::dockview::{self, Hit, Shown};
use crate::drawermodel::{self, Edit, Layout, Space};
use crate::gesture::Edge;
use crate::look::{palette as pal, CORNER};
use crate::overview::Rect;
use crate::paint::{Item, Painter};
use crate::render::Element;
use crate::spring::{Params, Spring};
use crate::state::DuoWc;

/// The program that starts an app in the session's environment.
pub const LAUNCHER: &str = "/usr/local/lib/duo-wc/duo-wc-launch";
/// The icon theme (the session's: `org.gnome.desktop.interface icon-theme`).
const THEME: &str = "Adwaita";
/// The dock's depth from the edge: the swipe shows it fully at this travel.
const DOCK_DEPTH: f64 = dockmodel::FROM_EDGE + dockmodel::THICK;
/// Past the dock, this much more travel before the drawer starts to follow.
const DRAWER_AFTER: f64 = 24.0;
/// The drawer is fully open after this share of the panel's depth past that.
const DRAWER_SPAN: f64 = 0.5;
/// A finger that moved this far is not a tap.
const SLOP: f64 = 10.0;
/// How the dock and the drawer settle.
const SETTLE: Params = Params::SNAPPY;
/// The glass's blur strength (the keyboard's Glass default).
const GLASS_BLUR: f64 = 0.5;

/// One finger on the dock or the drawer.
#[derive(Debug, Clone)]
struct DockTouch {
    output: String,
    start: (f64, f64),
    at: (f64, f64),
    hit: Hit,
    moved: bool,
    /// Scrolling the drawer: the scroll when the finger went down.
    scrolling: Option<f64>,
    /// Moving a pinned icon along the dock.
    reorder: bool,
    samples: Vec<(Instant, f64)>,
    gen: u64,
    /// It caught the drawer's grid while a fling still moved it.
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
    pinned: bool,
    in_drawer: bool,
}

/// The drawer, open or opening.
#[derive(Debug, Clone)]
struct Drawer {
    /// The panel it opened from (side by side, its panel).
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

/// What one output shows (output-local).
#[derive(Default)]
struct View {
    dock: Vec<Item>,
    frame: Vec<Item>,
    grid: Vec<Item>,
    clip: Option<Rect>,
    menu: Vec<Item>,
    hits: Vec<(Rect, Hit)>,
}

/// The dock's state.
pub struct Dock {
    prefs: Prefs,
    prefs_mtime: Option<std::time::SystemTime>,
    apps: Option<Apps>,
    icons: Option<IconWorker>,
    pending: HashSet<IconKey>,
    painter: Painter,
    /// 0 hidden .. 1 shown.
    reveal: Spring,
    /// Pulled by the finger: its value now (and the samples of the pull).
    pulled: Option<f64>,
    pull_samples: Vec<(Instant, f64)>,
    drawer: Option<Drawer>,
    menu: Option<Menu>,
    touches: HashMap<u32, DockTouch>,
    gen: u64,
    views: HashMap<String, View>,
    /// The panels when it was shown: another layout puts it away.
    layout_key: String,
    /// The dock's slots now (for a drag along it).
    slots: Vec<Slot>,
    placed: Vec<(usize, String, Rect)>,
    /// The drawer's geometry now (for touches): the space, the layout, the apps' IDs shown.
    space: Option<Space>,
    layout: Option<Layout>,
    found: Vec<String>,
    /// The newest window when it came: a window opening later (a call, an app) puts it away.
    windows_seen: u64,
    /// The screen swiped on (its dock, its drawer).
    on: Option<String>,
    /// The glass behind the dock and the drawer (crate::blur), per output: where it rests and
    /// how far it is carried now.
    pub blur: crate::blur::Blur,
    blur_areas: HashMap<String, (Rect, (f64, f64))>,
    /// When the settings were last looked at while away.
    prefs_checked: Option<Instant>,
}

impl Default for Dock {
    fn default() -> Self {
        let now = Instant::now();
        Dock {
            prefs: Prefs::default(),
            prefs_mtime: None,
            apps: None,
            icons: None,
            pending: HashSet::new(),
            painter: Painter::default(),
            reveal: Spring::at(0.0, now, SETTLE),
            pulled: None,
            pull_samples: Vec::new(),
            drawer: None,
            menu: None,
            touches: HashMap::new(),
            gen: 0,
            views: HashMap::new(),
            layout_key: String::new(),
            slots: Vec::new(),
            placed: Vec::new(),
            space: None,
            layout: None,
            found: Vec::new(),
            windows_seen: 0,
            on: None,
            blur: Default::default(),
            blur_areas: HashMap::new(),
            prefs_checked: None,
        }
    }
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

/// What a finger's lift does on the dock or the drawer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lift {
    /// The drawer's grid comes to rest on a whole row (after a scroll, or a touch that only
    /// stopped a fling: never left with a row under the hinge).
    Rest,
    /// A tap on what is under the finger.
    Tap,
    /// Nothing (it moved: a menu's finger, a drag along the dock).
    Nothing,
}

/// What a lift does: `scrolling` the drawer's grid, `moved` past the slop, `stopped_fling` a
/// touch that caught the grid while it was still moving.
pub fn lift_action(scrolling: bool, moved: bool, stopped_fling: bool) -> Lift {
    if stopped_fling || (scrolling && moved) {
        Lift::Rest
    } else if moved {
        Lift::Nothing
    } else {
        Lift::Tap
    }
}

/// Whether a finger on the open drawer starts to carry it away: `toward` its edge (the dock's,
/// where it came in from) and `across` px from where it went down, `free` when the grid does not
/// scroll that way first (a grid scrolled down: a swipe down scrolls it back). Past the slop,
/// more towards the edge than across.
pub fn starts_closing(toward: f64, across: f64, free: bool) -> bool {
    free && toward > SLOP && toward > across.abs()
}

/// The directions a finger carries the open drawer away in, first tried first: back towards the
/// edge it came in from (the opening pull backwards), and, when that edge is a side (stacked
/// panels: the phone's hardware bottom), down as well (the owner: "swiping down on the app
/// drawer should close it").
pub fn carry_axes(edge: Edge) -> Vec<(f64, f64)> {
    let back = away(edge);
    if edge.is_side() {
        vec![back, (0.0, 1.0)]
    } else {
        vec![back]
    }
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

/// (drawer, dock) shown, 0..1, while a finger carries the drawer `toward` px towards its edge:
/// the opening pull backwards. The drawer goes first, at the finger (its sheet `depth` px
/// deep), then, after the same gap as on the way up, the dock (`dock_depth` px).
pub fn carried(toward: f64, depth: f64, dock_depth: f64) -> (f64, f64) {
    let t = toward.max(0.0);
    let drawer = (1.0 - t / depth.max(1.0)).clamp(0.0, 1.0);
    let dock = (1.0 - (t - depth - DRAWER_AFTER) / dock_depth.max(1.0)).clamp(0.0, 1.0);
    (drawer, dock)
}

/// Whether the dock stays when the finger that carried the drawer away lifts with the dock
/// `shown` (0..1): unless it went more than half away (`always`: it stays).
pub fn dock_stays_after_carry(shown: f64, always: bool) -> bool {
    always || shown > 0.5
}

/// Whether a shell surface in the overlay layer (drawn in front of the dock) puts the dock away
/// when it shows: a banner, the power menu, a question, the shade pulled down. The surfaces kept
/// mapped all the time (the ambient strips, the shade while closed) and the volume's passing
/// sign do not.
pub fn in_front(namespace: &str, shade_open: bool) -> bool {
    match namespace {
        "duo-ambient" | "osk" | "duo-volume" | "duo-overview-labels" => false,
        "duo-folio-shade" => shade_open,
        _ => true,
    }
}

/// A key for the panels' layout: a turn, a fold or a panel going dark changes it.
pub fn layout_key(panels: &[dockmodel::Panel]) -> String {
    panels.iter().map(|p| format!("{}:{:?}:{:?};", p.name, p.rect, p.edge)).collect()
}

/// The painter's key for an app's icon at a size and shape.
fn icon_key(app: &str, size_px: u32, shape: dockprefs::Shape) -> String {
    format!("{app}@{size_px}@{shape:?}")
}

/// Shift items and rectangles by (dx, dy).
fn shifted(items: &mut [Item], dx: f64, dy: f64) {
    for item in items {
        let r = match item {
            Item::Box { rect, .. }
            | Item::Text { rect, .. }
            | Item::Image { rect, .. }
            | Item::Label { rect, .. } => rect,
        };
        r.x += dx;
        r.y += dy;
    }
}

/// Which way the dock comes in from an edge: (dx, dy) per px of its absence.
fn away(edge: Edge) -> (f64, f64) {
    match edge {
        Edge::Bottom => (0.0, 1.0),
        Edge::Top => (0.0, -1.0),
        Edge::Right => (1.0, 0.0),
        Edge::Left => (-1.0, 0.0),
    }
}

impl Dock {
    fn reveal_now(&self, now: Instant) -> f64 {
        self.pulled.unwrap_or_else(|| self.reveal.value(now)).clamp(0.0, 1.0)
    }

    /// Settled hidden: forget the drawer (its search, its scroll, its panel), the menu and what
    /// was drawn, whatever put it away. True when there was something to forget.
    pub fn settle_hidden(&mut self, now: Instant) -> bool {
        if self.up() || self.animating(now) {
            return false;
        }
        let had = !self.views.is_empty() || self.drawer.is_some() || self.menu.is_some();
        self.views.clear();
        self.drawer = None;
        self.menu = None;
        had
    }

    /// Whether every touch is its own now: the drawer, a menu, a pull, or a dock shown by a
    /// swipe (an always-shown dock alone takes only the touches on it).
    pub fn modal(&self) -> bool {
        self.pulled.is_some()
            || self.menu.is_some()
            || self.drawer.as_ref().is_some_and(|d| d.pulled.is_some() || d.open.to > 0.5)
            || (!self.prefs.always && self.reveal.to > 0.5)
    }

    /// Where to blur behind the dock or the drawer on `output`: the area where it rests, how
    /// far it is carried now (it slides with the glass) and the strength.
    pub fn blur_area(&self, output: &str) -> Option<(Rect, (f64, f64), f64)> {
        self.blur_areas.get(output).map(|(r, shift)| (*r, *shift, GLASS_BLUR))
    }

    /// Whether it is up (or coming): its touches are its own.
    pub fn up(&self) -> bool {
        self.pulled.is_some() || self.reveal.to > 0.5 || self.drawer.as_ref().is_some_and(|d| d.open.to > 0.5)
    }

    /// Whether something of it is moving (the next frame draws again).
    pub fn animating(&self, now: Instant) -> bool {
        self.pulled.is_some()
            || !self.reveal.done(now)
            || self.drawer.as_ref().is_some_and(|d| {
                d.pulled.is_some() || !d.open.done(now) || d.scroll_spring.is_some_and(|s| !s.done(now))
            })
    }

    /// Whether this finger is the dock's.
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
        let space = self.space.as_ref()?;
        if space.stacked {
            return space.panels.last().map(|(name, _, _)| name.clone());
        }
        Some(d.on.clone())
    }

    /// What `output` shows of the dock, the drawer and the menu, front first.
    pub fn elements(&mut self, renderer: &mut GlesRenderer, output: &Output) -> Vec<Element> {
        let name = output.name();
        let Some(view) = self.views.get(&name) else {
            return Vec::new();
        };
        let scale = output.current_scale().fractional_scale();
        let mut out = self.painter.elements(renderer, &format!("dock/{name}/menu"), &view.menu, scale, None);
        out.extend(self.painter.elements(
            renderer,
            &format!("dock/{name}/grid"),
            &view.grid,
            scale,
            view.clip,
        ));
        out.extend(self.painter.elements(renderer, &format!("dock/{name}/frame"), &view.frame, scale, None));
        out.extend(self.painter.elements(renderer, &format!("dock/{name}/dock"), &view.dock, scale, None));
        out
    }
}

impl DuoWc {
    /// The panels the dock runs along (lit, in use), with their hardware-bottom edges.
    fn dock_panels(&self) -> Vec<dockmodel::Panel> {
        self.outputs
            .iter()
            .filter(|o| o.name().starts_with("DSI") && self.is_lit(&o.name()) && self.pose.in_use(&o.name()))
            .filter_map(|o| {
                let g = self.space.output_geometry(o)?;
                Some(dockmodel::Panel {
                    name: o.name(),
                    rect: Rect::new(g.loc.x as f64, g.loc.y as f64, g.size.w as f64, g.size.h as f64),
                    edge: self.home_edge(&o.name()),
                })
            })
            .collect()
    }

    /// The newest window's id (ids only grow).
    fn dock_newest_window(&self) -> u64 {
        self.space.elements().map(|w| crate::state::window_data(w).id).max().unwrap_or(0)
    }

    /// Whether a shell surface drawn in front of the dock shows ([`in_front`]).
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

    /// Whether the dock may show now.
    fn dock_allowed(&self) -> bool {
        self.folio_shell()
            && !self.lock.locked
            && !self.taskview.open
            && self.ambient.is_none()
            && !self.laptop_on()
    }

    /// The settings and the app list, read again when changed; the icon thread started.
    fn dock_refresh(&mut self) {
        let mtime = dockprefs::mtime();
        if self.dock.apps.as_ref().is_none_or(|a| a.stale()) {
            let lang = std::env::var("LANG").unwrap_or_default();
            self.dock.apps = Some(Apps::scan(&crate::apps::data_dirs(), &lang));
        }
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
        if self.dock.up() {
            self.queue_redraw_all();
        }
    }

    /// The dock comes in on a spring (a short carry let go over an app).
    pub fn dock_show(&mut self, output: &str) {
        if !self.dock_allowed() {
            return;
        }
        self.dock_refresh();
        let now = Instant::now();
        self.dock.pulled = None;
        self.dock.on = Some(output.to_owned());
        self.dock.reveal.retarget(1.0, now);
        self.dock.layout_key = layout_key(&self.dock_panels());
        self.dock.windows_seen = self.dock_newest_window();
        info!(output, "dock shown");
        self.queue_redraw_all();
    }

    /// The finger pulls the dock in from the edge (on the home screen), then the drawer:
    /// `travel` from the edge on a panel `panel_h` deep.
    pub fn dock_pull(&mut self, output: &str, travel: f64, panel_h: f64) {
        if !self.dock_allowed() {
            return;
        }
        let now = Instant::now();
        if self.dock.pulled.is_none() {
            self.dock.on = Some(output.to_owned());
            self.dock_refresh();
            self.dock.layout_key = layout_key(&self.dock_panels());
            self.dock.windows_seen = self.dock_newest_window();
            self.dock.pull_samples.clear();
        }
        let shown = if self.dock.prefs.always { 1.0 } else { (travel / DOCK_DEPTH).clamp(0.0, 1.0) };
        self.dock.pulled = Some(shown);
        self.dock.pull_samples.push((now, travel));
        let past = travel - DOCK_DEPTH - DRAWER_AFTER;
        if past > 0.0 {
            let open = (past / (panel_h * DRAWER_SPAN).max(1.0)).clamp(0.0, 1.0);
            let drawer = self.dock.drawer.get_or_insert_with(|| Drawer {
                on: output.to_owned(),
                open: Spring::at(0.0, now, SETTLE),
                pulled: None,
                scroll: 0.0,
                scroll_spring: None,
                query: String::new(),
                typing: false,
            });
            drawer.pulled = Some(open);
        } else if let Some(d) = self.dock.drawer.as_mut().filter(|d| d.pulled.is_some()) {
            d.pulled = Some(0.0);
        }
        self.queue_redraw_all();
    }

    /// The pulling finger lifted: the dock stays if it came far enough, the drawer settles
    /// open or closed on the drawers' rules ([`crate::drawer::settles_open`]).
    pub fn dock_release(&mut self, output: &str, panel_h: f64) {
        let now = Instant::now();
        let Some(reveal) = self.dock.pulled.take() else {
            return;
        };
        let speed = velocity(&self.dock.pull_samples);
        self.dock.pull_samples.clear();
        let mut drawer_open = false;
        if let Some(d) = self.dock.drawer.as_mut() {
            if let Some(open) = d.pulled.take() {
                let per_second = speed / (panel_h * DRAWER_SPAN).max(1.0);
                drawer_open = crate::drawer::settles_open(open, per_second);
                d.open = Spring::moving(open, per_second, if drawer_open { 1.0 } else { 0.0 }, now, SETTLE);
            }
        }
        let stays = drawer_open || reveal > 0.3 || speed > 300.0;
        self.dock.reveal =
            Spring::moving(reveal, speed / DOCK_DEPTH, if stays { 1.0 } else { 0.0 }, now, SETTLE);
        info!(output, dock = stays, drawer = drawer_open, "dock let go");
        self.queue_redraw_all();
    }

    /// Open the drawer from the dock's button.
    pub fn drawer_open(&mut self, output: &str) {
        let now = Instant::now();
        self.dock.menu = None;
        let d = self.dock.drawer.get_or_insert_with(|| Drawer {
            on: output.to_owned(),
            open: Spring::at(0.0, now, SETTLE),
            pulled: None,
            scroll: 0.0,
            scroll_spring: None,
            query: String::new(),
            typing: false,
        });
        if d.open.to < 0.5 && d.pulled.is_none() {
            // it was going: a new one (no old search or scroll)
            d.query.clear();
            d.scroll = 0.0;
            d.scroll_spring = None;
            d.typing = false;
        }
        d.on = output.to_owned();
        d.open.retarget(1.0, now);
        self.queue_redraw_all();
    }

    /// Close the drawer (the dock stays).
    pub fn drawer_close(&mut self, why: &str) {
        let now = Instant::now();
        if let Some(d) = self.dock.drawer.as_mut() {
            d.pulled = None;
            d.typing = false;
            d.open.retarget(0.0, now);
            debug!(why, "drawer closes");
        }
        self.dock.menu = None;
        self.queue_redraw_all();
    }

    /// Put the dock and the drawer away.
    pub fn dock_hide(&mut self, why: &str) {
        if !self.dock.up() && self.dock.views.is_empty() {
            return;
        }
        let now = Instant::now();
        self.dock.pulled = None;
        // always shown: only the drawer and the menu go (unless it may not show now)
        if !(self.dock.prefs.always && self.dock_allowed()) {
            self.dock.reveal.retarget(0.0, now);
        }
        self.drawer_close(why);
        self.dock.touches.clear();
        info!(why, "dock put away");
        self.queue_redraw_all();
    }

    /// A back swipe: the menu, then the drawer, then the dock goes.
    pub fn dock_back(&mut self) {
        if self.dock.menu.take().is_some() {
            self.queue_redraw_all();
        } else if self.dock.drawer.as_ref().is_some_and(|d| d.open.to > 0.5) {
            self.drawer_close("back");
        } else {
            self.dock_hide("back");
        }
    }

    /// Whether the dock or the drawer is up.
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
                let first = self.dock.found.first().cloned();
                let output = self.dock.drawer_output().unwrap_or_default();
                if let Some(app) = first {
                    self.dock_launch(&app, &output);
                }
            }
        }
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
            info!(app, "dock: the app's window forward");
            self.activate_window(&window);
            return;
        }
        let Some(path) = self.dock.apps.as_ref().and_then(|a| a.get(app)).map(|a| a.path.clone()) else {
            warn!(app, "dock: no such app");
            return;
        };
        self.launch_desktop_file(&path, output, app);
    }

    /// Start the app of a desktop file through [`LAUNCHER`] (the session's environment, `gio
    /// launch`), with an activation token and the launch hint for `output`; `what` for the log.
    pub fn launch_desktop_file(&mut self, path: &std::path::Path, output: &str, what: &str) {
        let token = self.activation_state.create_external_token(None).0.clone();
        self.launch_hint = Some(crate::state::LaunchHint {
            output: output.to_owned(),
            until: Instant::now() + Duration::from_secs(10),
        });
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

    /// Bring the dock's state up to date for the next frame (each turn of the loop).
    /// The interface's colours looked at again ([`crate::look::refresh`]): changed, what was
    /// drawn with the old ones is made again (the keyboard, the dock and the drawer, the shade,
    /// the tinted icons).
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
        self.queue_redraw_all();
    }

    pub fn dock_update(&mut self) {
        let now = Instant::now();
        // the settings (always shown?) looked at now and then while it is away
        if self.dock.prefs_checked.is_none_or(|t| now.duration_since(t) > Duration::from_secs(2)) {
            self.dock.prefs_checked = Some(now);
            if self.dock.prefs_mtime != dockprefs::mtime() && self.folio_shell() {
                self.dock_refresh();
            }
        }
        // always shown: up whenever it may be (after a lock, the overview, a turn)
        if self.dock.prefs.always
            && self.dock.reveal.to < 0.5
            && self.dock.pulled.is_none()
            && self.dock_allowed()
        {
            self.dock_refresh();
            self.dock.reveal.retarget(1.0, now);
            self.dock.layout_key = layout_key(&self.dock_panels());
            self.dock.windows_seen = self.dock_newest_window();
        }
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
        // the screens with a dock: every one always shown, else the one swiped on
        let dock_panels: Vec<dockmodel::Panel> = if prefs.always {
            panels.clone()
        } else {
            panels.iter().filter(|p| Some(&p.name) == self.dock.on.as_ref()).cloned().collect()
        };
        // the open apps, most recent first
        let mut open: Vec<String> = Vec::new();
        for w in self.space.elements().rev() {
            let Some(id) = crate::state::app_id_and_title(w).0.filter(|id| !id.is_empty()) else {
                continue;
            };
            let id = crate::apps::match_window(&apps.list, &id).unwrap_or(id);
            if !open.contains(&id) {
                open.push(id);
            }
        }
        let installed = |id: &str| apps.get(id).is_some();
        let room =
            dock_panels.iter().map(|p| dockmodel::room(std::slice::from_ref(p), 0.0)).min().unwrap_or(0);
        let slots = dockmodel::items(&prefs.pinned, &open, &installed, room);
        let mut placed = Vec::new();
        let mut strip = Vec::new();
        for p in &dock_panels {
            placed.extend(dockmodel::place(std::slice::from_ref(p), 0.0, &slots));
            strip.extend(dockmodel::strip(std::slice::from_ref(p), 0.0, &slots));
        }
        let reveal = self.dock.reveal_now(now);
        let off = (1.0 - reveal) * (DOCK_DEPTH + 8.0);

        // the icons needed now, at the panels' scale
        let dock_px = (dockview::DOCK_ICON * scale).round() as u32;
        let drawer_px = (prefs.icon_size.px() * scale).round() as u32;
        let shape = prefs.shape;
        let mut wanted: Vec<(String, u32)> = Vec::new();
        for slot in &slots {
            if let Slot::App { id, .. } = slot {
                wanted.push((id.clone(), dock_px));
            }
        }

        // the drawer: a sheet on the screen swiped on, from its dock edge
        let drawer_now = self.dock.drawer.as_ref().map(|d| {
            (
                d.pulled.unwrap_or_else(|| d.open.value(now)).clamp(0.0, 1.2),
                d.on.clone(),
                d.scroll,
                d.query.clone(),
            )
        });
        let mut found_ids = Vec::new();
        let mut sheet: Option<(String, Space, Layout, Edge)> = None;
        if let Some((_, on, _, query)) = &drawer_now {
            if let Some(p) = panels.iter().find(|p| p.name == *on) {
                let grid = if panels.len() == 2 && p.edge.is_side() { prefs.stacked } else { prefs.side };
                let top =
                    if self.layer_shown(&p.name, &["duo-folio-bar"]) { drawermodel::TOP_BAR } else { 0.0 };
                let local = Rect::new(0.0, 0.0, p.rect.w, p.rect.h);
                let l = drawermodel::sheet(local, p.edge, grid, prefs.icon_size.px(), prefs.labels, top);
                let space = drawermodel::space(&[(p.name.clone(), local)], 0.0);
                for i in drawermodel::search(&apps.list, &prefs.hidden, query) {
                    found_ids.push(apps.list[i].id.clone());
                    wanted.push((apps.list[i].id.clone(), drawer_px));
                }
                sheet = Some((p.name.clone(), space, l, p.edge));
            }
        }
        for (id, px) in &wanted {
            let key = IconKey { app: id.clone(), size_px: *px, shape, tint: None };
            if !self.dock.painter.has_image(&icon_key(id, *px, shape)) && !self.dock.pending.contains(&key) {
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
                        };
                    }
                }
            }
        };
        let mut views: HashMap<String, View> = HashMap::new();
        let mut blur_areas: HashMap<String, (Rect, (f64, f64))> = HashMap::new();
        for p in &panels {
            let mut view = View::default();
            let (ax, ay) = away(p.edge);
            // the dock makes way for the sheet coming in over it on its screen
            let sheet_here = match (&drawer_now, &sheet) {
                (Some((open_value, _, _, _)), Some((on, _, _, _))) if *on == p.name => open_value.min(1.0),
                _ => 0.0,
            };
            let off = off.max(sheet_here * (DOCK_DEPTH + 8.0));
            let (mut items, mut hits) =
                dockview::dock(&placed, &slots, &strip, &p.name, &|id: &str| icon_key(id, dock_px, shape));
            if sheet_here > 0.5 {
                hits.clear(); // gone under the sheet: its icons take no touch
            }
            placeholder(&mut items);
            shifted(&mut items, ax * off, ay * off);
            for (r, _) in hits.iter_mut() {
                r.x += ax * off;
                r.y += ay * off;
            }
            // the dock's glass: the strip, blurred where it will rest, carried with it
            if let Some((_, r)) = strip.iter().find(|(o, _)| *o == p.name) {
                blur_areas.insert(p.name.clone(), (*r, (ax * off, ay * off)));
            }
            view.dock = items;
            let dock_hits = hits;
            let mut drawer_hits = Vec::new();
            if let (Some((open_value, _, scroll, query)), Some((on, space, l, edge))) = (&drawer_now, &sheet)
            {
                if *on == p.name {
                    let shown_apps: Vec<&crate::apps::App> =
                        found_ids.iter().filter_map(|id| apps.get(id)).collect();
                    let v = dockview::drawer(
                        space,
                        l,
                        Shown { apps: &shown_apps, scroll: *scroll, query, labels: prefs.labels },
                        &p.name,
                        &|id: &str| icon_key(id, drawer_px, shape),
                    );
                    // the sheet slides in from the edge the swipe came from, over the content
                    let (sx, sy) = away(*edge);
                    let depth = if edge.is_side() { l.window.w } else { l.window.h };
                    let doff = (1.0 - open_value.min(1.0)) * (depth + drawermodel::SHEET_SIDE);
                    let (mut frame, mut grid) = (v.frame, v.grid);
                    placeholder(&mut grid);
                    shifted(&mut frame, sx * doff, sy * doff);
                    shifted(&mut grid, sx * doff, sy * doff);
                    view.frame = frame;
                    view.grid = grid;
                    view.clip =
                        Some(Rect::new(v.clip.x + sx * doff, v.clip.y + sy * doff, v.clip.w, v.clip.h));
                    // the sheet's glass replaces the dock's under it
                    blur_areas.insert(p.name.clone(), (l.window, (sx * doff, sy * doff)));
                    if *open_value > 0.9 {
                        drawer_hits = v.hits;
                    }
                }
            }
            if let Some(m) = self.dock.menu.as_ref().filter(|m| m.output == p.name) {
                let (items, hits) = dockview::menu(m.at, (p.rect.w, p.rect.h), &m.app, m.pinned, m.in_drawer);
                view.menu = items;
                view.hits.extend(hits);
            }
            view.hits.extend(drawer_hits);
            view.hits.extend(dock_hits);
            views.insert(p.name.clone(), view);
        }
        self.dock.views = views;
        self.dock.blur_areas = blur_areas;
        self.dock.slots = slots;
        self.dock.placed = placed;
        self.dock.space = sheet.as_ref().map(|(_, space, _, _)| space.clone());
        self.dock.layout = sheet.map(|(_, _, l, _)| l);
        self.dock.found = found_ids;
        if std::mem::take(&mut self.dock.blur.catch_up) {
            // a blur held back (made a moment ago): drawn again once the wait is over
            let timer = Timer::from_duration(crate::blur::MIN_GAP);
            let _ = self.loop_handle.insert_source(timer, |_, _, state: &mut DuoWc| {
                state.queue_redraw_all();
                TimeoutAction::Drop
            });
        }
    }

    /// Whether `at` on `output` is on the dock, the drawer or a menu (not beside them).
    pub fn dock_hits(&self, output: &str, at: Point<f64, Logical>) -> bool {
        self.dock_on_it(output, at)
    }

    fn dock_on_it(&self, output: &str, at: Point<f64, Logical>) -> bool {
        let origin = self.output_by_name(output).and_then(|o| self.space.output_geometry(&o)).map(|g| g.loc);
        let Some(origin) = origin else {
            return false;
        };
        let (x, y) = (at.x - origin.x as f64, at.y - origin.y as f64);
        self.dock.views.get(output).is_some_and(|v| dockview::hit(&v.hits, x, y) != Hit::Outside)
    }

    /// Whether a touch at `at` on `output` is the dock's (while it is up: every touch).
    pub fn dock_takes(&self, output: &str, at: Point<f64, Logical>) -> bool {
        !self.dock.views.is_empty() && (self.dock.modal() || self.dock_on_it(output, at))
    }

    /// Whether every touch is the dock's now (not an always-shown dock alone).
    pub fn dock_modal(&self) -> bool {
        self.dock.modal() && !self.dock.views.is_empty()
    }

    /// A finger down on the dock, the drawer or the menu (or beside them).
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
        let in_drawer = match hit {
            Hit::Window | Hit::Search => true,
            Hit::App(_) => self.dock_hit_in_drawer(output, x, y),
            _ => false,
        };
        let scrolling = match hit {
            Hit::Window | Hit::App(_) if in_drawer => self.dock.drawer.as_ref().map(|d| d.scroll),
            _ => None,
        };
        self.dock.touches.insert(
            slot,
            DockTouch {
                output: output.to_owned(),
                start: (x, y),
                at: (x, y),
                hit: hit.clone(),
                moved: false,
                scrolling,
                reorder: false,
                samples: vec![(Instant::now(), y)],
                gen,
                stopped_fling: false,
                in_drawer,
                closing: None,
                moves: vec![(Instant::now(), 0.0, 0.0)],
            },
        );
        let mut stopped_fling = false;
        if let Some(d) = self.dock.drawer.as_mut() {
            if scrolling.is_some() {
                let now = Instant::now();
                stopped_fling = d.scroll_spring.is_some_and(|s| !s.done(now));
                d.scroll_spring = None;
            }
        }
        if let Some(t) = self.dock.touches.get_mut(&slot) {
            t.stopped_fling = stopped_fling;
        }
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

    /// Whether an icon hit at (x, y) on `output` is in the drawer (not the dock).
    fn dock_hit_in_drawer(&self, output: &str, x: f64, y: f64) -> bool {
        let (Some(space), Some(l)) = (self.dock.space.as_ref(), self.dock.layout.as_ref()) else {
            return false;
        };
        drawermodel::to_device(space, output, x, y).is_some_and(|(dx, dy)| l.window.contains(dx, dy))
    }

    /// A finger held still on an icon: its menu.
    fn dock_hold(&mut self, slot: u32, gen: u64, app: &str) {
        let Some(t) = self.dock.touches.get(&slot).filter(|t| t.gen == gen && !t.moved && !t.reorder) else {
            return;
        };
        let (output, start) = (t.output.clone(), t.start);
        let in_drawer = self.dock_hit_in_drawer(&output, start.0, start.1);
        let at = self
            .dock
            .views
            .get(&output)
            .and_then(|v| {
                v.hits.iter().find(|(r, h)| *h == Hit::App(app.to_owned()) && r.contains(start.0, start.1))
            })
            .map(|(r, _)| *r)
            .unwrap_or(Rect::new(start.0 - 26.0, start.1 - 26.0, 52.0, 52.0));
        let pinned = self.dock.prefs.pinned.iter().any(|p| p == app);
        self.dock.menu = Some(Menu { output, at, app: app.to_owned(), pinned, in_drawer });
        // the finger that opened it lifts without a tap
        if let Some(t) = self.dock.touches.get_mut(&slot) {
            t.moved = true;
        }
        self.queue_redraw_all();
    }

    /// A finger on the dock moved.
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
        let mut reorder = t.reorder;
        let (dx, dy) = (x - t.start.0, y - t.start.1);
        let closing = t.closing.or_else(|| self.drawer_carry(&t, dx, dy));
        if let Some(carry) = closing {
            // the drawer follows the finger away, then the dock: the opening pull backwards
            let (drawer, dock) = carried(carry.along(dx, dy), carry.depth, DOCK_DEPTH);
            if let Some(d) = self.dock.drawer.as_mut() {
                d.pulled = Some(drawer);
                d.typing = false;
            }
            self.dock.menu = None;
            self.dock.pulled = Some(if self.dock.prefs.always { 1.0 } else { dock });
        } else if let (Some(start_scroll), Some(d), Some(l)) =
            (t.scrolling, self.dock.drawer.as_mut(), self.dock.layout.as_ref())
        {
            let max = drawermodel::max_scroll(l, self.dock.found.len());
            d.scroll = (start_scroll - (y - t.start.1)).clamp(0.0, max);
        } else if let Hit::App(app) = &t.hit {
            // a pinned icon dragged along the dock: it moves there
            if moved && self.dock.prefs.pinned.contains(app) && self.dock.menu.is_none() {
                reorder = true;
                self.dock_reorder(app, &t.output, x, y);
            }
        }
        if let Some(t) = self.dock.touches.get_mut(&slot) {
            t.at = (x, y);
            t.moved = moved;
            t.reorder = reorder;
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
        if !t.in_drawer || t.reorder || self.dock.menu.is_some() {
            return None;
        }
        let d = self.dock.drawer.as_ref().filter(|d| d.on == t.output && d.open.to > 0.5)?;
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
            // back towards its edge: the sheet at the finger; down off a side edge: half the
            // sheet's height takes it all the way (it slides out sideways meanwhile)
            let back = away(edge);
            let depth = if axis == back {
                (if edge.is_side() { l.window.w } else { l.window.h }) + drawermodel::SHEET_SIDE
            } else {
                l.window.h * 0.5
            };
            Some(Carry { axis, depth: depth.max(1.0) })
        })
    }

    /// The finger that carried the drawer away lifted (at `speed` px/s towards its edge, the
    /// sheet `depth` px deep), or went: the drawer settles open or away on the drawers' rules,
    /// the dock stays unless it was carried mostly away. Both move on from where the finger left
    /// them, on their springs: the opening backwards.
    fn drawer_let_go(&mut self, speed: f64, depth: f64) {
        let now = Instant::now();
        let mut drawer_stays = false;
        if let Some(d) = self.dock.drawer.as_mut() {
            if let Some(open) = d.pulled.take() {
                let per_second = -speed / depth.max(1.0);
                drawer_stays = crate::drawer::settles_open(open, per_second);
                d.open = Spring::moving(open, per_second, if drawer_stays { 1.0 } else { 0.0 }, now, SETTLE);
            }
        }
        if let Some(shown) = self.dock.pulled.take() {
            let stays = drawer_stays || dock_stays_after_carry(shown, self.dock.prefs.always);
            let per_second = if shown < 1.0 { -speed / DOCK_DEPTH } else { 0.0 };
            self.dock.reveal = Spring::moving(shown, per_second, if stays { 1.0 } else { 0.0 }, now, SETTLE);
        }
        info!(drawer = drawer_stays, speed, "drawer carried and let go");
        self.queue_redraw_all();
    }

    /// A pinned app moved along the dock to where the finger is.
    fn dock_reorder(&mut self, app: &str, output: &str, x: f64, y: f64) {
        let Some(from) = self.dock.prefs.pinned.iter().position(|p| p == app) else {
            return;
        };
        // the pinned slot nearest the finger
        let nearest = self
            .dock
            .placed
            .iter()
            .filter(|(i, o, _)| {
                o == output && matches!(self.dock.slots.get(*i), Some(Slot::App { pinned: true, .. }))
            })
            .min_by(|a, b| {
                let d = |r: &Rect| (r.center().0 - x).hypot(r.center().1 - y);
                d(&a.2).total_cmp(&d(&b.2))
            })
            .and_then(|(i, _, _)| match self.dock.slots.get(*i) {
                Some(Slot::App { id, .. }) => self.dock.prefs.pinned.iter().position(|p| p == id),
                _ => None,
            });
        if let Some(to) = nearest.filter(|to| *to != from) {
            let id = self.dock.prefs.pinned.remove(from);
            self.dock.prefs.pinned.insert(to, id);
        }
    }

    /// A finger on the dock lifted.
    pub fn dock_touch_up(&mut self, slot: u32, _time: u32) -> bool {
        let Some(t) = self.dock.touches.remove(&slot) else {
            return false;
        };
        self.touch_slots.remove(&slot);
        let now = Instant::now();
        if t.reorder {
            self.dock_save();
            return true;
        }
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
                d.scroll_spring = Some(Spring::moving(d.scroll, -speed, target, now, SETTLE));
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
            Hit::Drawer => {
                if self.dock.drawer.as_ref().is_some_and(|d| d.open.to > 0.5) {
                    self.drawer_close("the drawer button");
                } else {
                    self.drawer_open(&t.output);
                }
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
            Hit::Window | Hit::Strip => {
                if self.dock.menu.take().is_none() {
                    if let Some(d) = self.dock.drawer.as_mut() {
                        d.typing = false;
                    }
                }
            }
            Hit::Outside => {
                if self.dock.menu.take().is_some() {
                    // the menu goes first
                } else if self.dock.drawer.as_ref().is_some_and(|d| d.open.to > 0.5) {
                    self.drawer_close("a tap beside it");
                    self.dock_hide("a tap beside it");
                } else {
                    self.dock_hide("a tap beside it");
                }
            }
        }
        self.queue_redraw_all();
        true
    }

    /// Every finger on the dock went (a cancel).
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

    /// Write the settings the dock changed (pins, order, hidden apps).
    fn dock_save(&mut self) {
        if let Err(err) = dockprefs::save(&self.dock.prefs) {
            warn!(%err, "dock: cannot save its settings");
        }
        self.dock.prefs_mtime = dockprefs::mtime();
    }

    /// Whether the dock is moving (the next frame draws again).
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
    fn layout_change_hides() {
        let p = |rect: Rect, edge: Edge| dockmodel::Panel { name: "DSI-1".into(), rect, edge };
        let upright = [p(Rect::new(0.0, 0.0, 538.0, 757.0), Edge::Bottom)];
        let turned = [p(Rect::new(0.0, 0.0, 757.0, 538.0), Edge::Right)];
        assert_ne!(layout_key(&upright), layout_key(&turned));
        assert_eq!(layout_key(&upright), layout_key(&upright.clone()));
        // one panel going dark changes it too
        let both = [upright[0].clone(), dockmodel::Panel { name: "DSI-2".into(), ..upright[0].clone() }];
        assert_ne!(layout_key(&upright), layout_key(&both));
    }

    #[test]
    fn what_comes_in_front_puts_the_dock_away() {
        // a banner, the power menu, a question, the shade pulled down: in front
        for ns in ["duo-banner", "duo-folio-power", "duo-confirm", "duo-sim-pin", "duo-android-start"] {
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
    fn a_settled_hidden_dock_forgets_its_drawer() {
        // put away by a lock, the overview, an ambient screen: the next drawer starts afresh
        let now = Instant::now();
        let mut dock = Dock {
            drawer: Some(Drawer {
                on: "DSI-2".into(),
                open: Spring::at(0.0, now, SETTLE),
                pulled: None,
                scroll: 300.0,
                scroll_spring: None,
                query: "xyz".into(),
                typing: true,
            }),
            ..Dock::default()
        };
        assert!(dock.settle_hidden(now));
        assert!(dock.drawer.is_none() && dock.menu.is_none() && dock.views.is_empty());
        assert!(!dock.settle_hidden(now), "nothing left to forget");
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
        // moved without scrolling (a menu's finger, a drag): nothing
        assert_eq!(lift_action(false, true, false), Lift::Nothing);
    }

    #[test]
    fn a_swipe_towards_the_edge_carries_the_drawer() {
        // down (towards the dock's edge) past the slop, more than sideways: it goes
        assert!(starts_closing(SLOP + 1.0, 2.0, true));
        // not yet, or mostly sideways, or away from the edge: no
        assert!(!starts_closing(SLOP - 1.0, 0.0, true));
        assert!(!starts_closing(30.0, 40.0, true));
        assert!(!starts_closing(-30.0, 0.0, true));
        // a grid scrolled down: the swipe scrolls it back first
        assert!(!starts_closing(40.0, 0.0, false));
    }

    #[test]
    fn a_drawer_from_a_side_also_goes_on_a_swipe_down() {
        // up from the bottom: down carries it back; in from a side (stacked panels, the
        // hardware bottom): back towards that side, or down
        assert_eq!(carry_axes(Edge::Bottom), vec![(0.0, 1.0)]);
        assert_eq!(carry_axes(Edge::Top), vec![(0.0, -1.0)]);
        assert_eq!(carry_axes(Edge::Right), vec![(1.0, 0.0), (0.0, 1.0)]);
        assert_eq!(carry_axes(Edge::Left), vec![(-1.0, 0.0), (0.0, 1.0)]);
    }

    #[test]
    fn a_scrolled_grid_scrolls_before_it_goes() {
        // the grid scrolls up and down: down only at its top, up only at its end
        assert!(carry_free((0.0, 1.0), 0.0, 500.0));
        assert!(!carry_free((0.0, 1.0), 120.0, 500.0));
        assert!(carry_free((0.0, -1.0), 500.0, 500.0));
        assert!(!carry_free((0.0, -1.0), 0.0, 500.0));
        // sideways: always
        assert!(carry_free((1.0, 0.0), 120.0, 500.0));
    }

    #[test]
    fn the_drawer_goes_first_then_the_dock() {
        // the opening pull backwards: the drawer follows the finger, then the dock goes
        let depth = 600.0;
        assert_eq!(carried(0.0, depth, DOCK_DEPTH), (1.0, 1.0));
        assert_eq!(carried(-20.0, depth, DOCK_DEPTH), (1.0, 1.0));
        let (drawer, dock) = carried(300.0, depth, DOCK_DEPTH);
        assert!((drawer - 0.5).abs() < 1e-9 && dock == 1.0, "{drawer} {dock}");
        // the drawer gone, the dock waits the same gap as on the way up
        assert_eq!(carried(depth + DRAWER_AFTER, depth, DOCK_DEPTH), (0.0, 1.0));
        let (_, half) = carried(depth + DRAWER_AFTER + DOCK_DEPTH / 2.0, depth, DOCK_DEPTH);
        assert!((half - 0.5).abs() < 1e-9, "{half}");
        assert_eq!(carried(depth * 3.0, depth, DOCK_DEPTH), (0.0, 0.0));
    }

    #[test]
    fn a_carried_dock_stays_unless_mostly_gone() {
        assert!(dock_stays_after_carry(1.0, false));
        assert!(dock_stays_after_carry(0.6, false));
        assert!(!dock_stays_after_carry(0.4, false));
        // always shown: it stays
        assert!(dock_stays_after_carry(0.0, true));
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
