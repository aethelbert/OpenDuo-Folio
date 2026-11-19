//! Drawers: the shell's surfaces that an edge swipe pulls in with the finger
//! (Folio's app menu from the bottom edge, its shade from the top edge).
//!
//! The shell maps one full-panel layer surface per drawer and panel, kept
//! ready; while a drawer is closed the compositor neither draws it nor gives
//! it touches. A swipe from its edge drags it: it is drawn translated so its
//! leading edge sits under the finger, every frame, without asking the shell.
//! On the lift it settles open or closed on a spring ([`settles_open`]); the
//! shell hears `{"event":"drawer",...}` and closes an open one with
//! `set_drawer`. Pure: no Smithay types.

use std::cell::RefCell;
use std::collections::HashMap;
use std::time::Instant;

use crate::gesture::Edge;
use crate::spring::{Params, Spring};

/// The app menu's layer namespace (pulled up from the bottom edge).
pub const APPS: &str = "duo-folio-apps";
/// The shade's layer namespace (pulled down from the top edge).
pub const SHADE: &str = "duo-folio-shade";
/// Every drawer namespace.
pub const NAMESPACES: &[&str] = &[APPS, SHADE];

/// Past this share of the panel a lifted drawer opens.
pub const OPEN_SHARE: f64 = 0.35;
/// A fling faster than this (panel heights per second) decides by itself.
pub const FLING: f64 = 1.2;

/// The spring runs in thousandths of the panel (its rest thresholds are in px).
const UNITS: f64 = 1000.0;

/// How a drawer moves when let go: quick, a hint of overshoot.
const SETTLE: Params = Params::SNAPPY;

/// The drawer a swipe from `edge` pulls in.
pub fn for_edge(edge: Edge) -> Option<&'static str> {
    match edge {
        Edge::Bottom => Some(APPS),
        Edge::Top => Some(SHADE),
        Edge::Left | Edge::Right => None,
    }
}

/// The drawer's short name on the event stream and in `set_drawer`.
pub fn short_name(namespace: &str) -> Option<&'static str> {
    match namespace {
        APPS => Some("apps"),
        SHADE => Some("shade"),
        _ => None,
    }
}

/// The namespace for a short name.
pub fn namespace(short: &str) -> Option<&'static str> {
    match short {
        "apps" => Some(APPS),
        "shade" => Some(SHADE),
        _ => None,
    }
}

/// Whether a drawer let go at `shown` (0 closed .. 1 open) moving at
/// `velocity` (shown per second, + opening) opens.
pub fn settles_open(shown: f64, velocity: f64) -> bool {
    if velocity >= FLING {
        return true;
    }
    if velocity <= -FLING {
        return false;
    }
    shown >= OPEN_SHARE
}

/// How far down (+) or up (-) the drawer is drawn from its open place, in
/// logical px, at `shown` on a panel `panel_h` high.
pub fn translation(namespace: &str, shown: f64, panel_h: f64) -> f64 {
    let away = (1.0 - shown.clamp(0.0, 1.0)) * panel_h;
    if namespace == SHADE {
        -away
    } else {
        away
    }
}

/// One drawer on one panel.
#[derive(Debug, Clone)]
pub struct Drawer {
    spring: Spring,
    dragging: bool,
    last: (f64, Instant),
    velocity: f64,
}

impl Drawer {
    /// A drag starts (closed, under the finger).
    pub fn begin(now: Instant) -> Self {
        Drawer { spring: Spring::at(0.0, now, SETTLE), dragging: true, last: (0.0, now), velocity: 0.0 }
    }

    /// A finger takes the drawer where it is (an open one pushed back from
    /// the opposite edge): it holds still until the finger moves.
    pub fn grab(&mut self, now: Instant) {
        let shown = self.shown(now).min(1.0);
        self.dragging = true;
        self.velocity = 0.0;
        self.last = (shown, now);
        self.spring.set(shown * UNITS, now);
    }

    /// The finger is at `shown`.
    pub fn drag(&mut self, shown: f64, now: Instant) {
        let shown = shown.clamp(0.0, 1.0);
        let dt = now.saturating_duration_since(self.last.1).as_secs_f64();
        if dt > 0.0 {
            // A smoothed speed, so one jittery event does not decide a fling.
            let v = (shown - self.last.0) / dt;
            self.velocity = 0.6 * v + 0.4 * self.velocity;
        }
        self.last = (shown, now);
        self.dragging = true;
        self.spring.set(shown * UNITS, now);
    }

    /// The finger lifts: settles open or closed; whether it opens.
    pub fn release(&mut self, now: Instant) -> bool {
        let shown = self.shown(now);
        let open = settles_open(shown, self.velocity);
        self.dragging = false;
        let to = if open { UNITS } else { 0.0 };
        self.spring = Spring::moving(shown * UNITS, self.velocity * UNITS, to, now, SETTLE);
        open
    }

    /// Opened or closed by the shell, from wherever it is.
    pub fn set_open(&mut self, open: bool, now: Instant) {
        self.dragging = false;
        self.spring.retarget(if open { UNITS } else { 0.0 }, now);
    }

    /// Where it is now (0 closed .. 1 open).
    pub fn shown(&self, now: Instant) -> f64 {
        (self.spring.value(now) / UNITS).clamp(0.0, 1.05)
    }

    /// Whether it is drawn at all.
    pub fn visible(&self, now: Instant) -> bool {
        self.dragging || self.opening() || !self.spring.done(now)
    }

    /// Whether it takes touches: open and settled.
    pub fn interactive(&self, now: Instant) -> bool {
        !self.dragging && self.opening() && self.spring.done(now)
    }

    /// Whether it is moving by itself (the next frame must be drawn).
    pub fn animating(&self, now: Instant) -> bool {
        !self.dragging && !self.spring.done(now)
    }

    /// Where it is going (open: true); false while a finger holds it.
    pub fn opening(&self) -> bool {
        !self.dragging && self.spring.to >= UNITS
    }
}

/// How far a touch inside an open drawer moves before it is decided.
pub const INSIDE_DECIDE: f64 = 14.0;

/// What a touch that went down inside an open drawer is, so far.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Inside {
    /// Not decided yet (held back from the shell).
    Holding,
    /// It pushes the drawer closed: this far along the closing direction.
    Close(f64),
    /// Anything else (a scroll, a tap that slid): the shell's after all.
    Release,
}

/// The closing direction of a drawer on screen: +1 down (the app menu goes
/// back down), -1 up (the shade goes back up).
pub fn closing_sign(namespace: &str) -> f64 {
    if namespace == SHADE {
        -1.0
    } else {
        1.0
    }
}

/// Classify a touch inside an open drawer that went down at `start` and is
/// now at `at` (logical px, y down). Pure.
pub fn inside(namespace: &str, start: (f64, f64), at: (f64, f64)) -> Inside {
    let along = (at.1 - start.1) * closing_sign(namespace);
    let across = (at.0 - start.0).abs();
    if along >= INSIDE_DECIDE && along > 1.5 * across {
        Inside::Close(along)
    } else if along.abs().max(across) >= INSIDE_DECIDE {
        Inside::Release
    } else {
        Inside::Holding
    }
}

/// Every drawer, by (panel, namespace).
#[derive(Debug, Default)]
pub struct Drawers {
    map: HashMap<(String, &'static str), Drawer>,
    /// Whether the shell's content is at its closing end (the app list at its
    /// top): only then a drag inside closes the drawer. Unset: yes.
    closable: HashMap<(String, &'static str), bool>,
    /// Touches that went down inside an open drawer, by touch slot.
    pub inside: HashMap<u32, InsideTouch>,
}

/// A touch inside an open drawer, held until it is decided ([`inside`]).
#[derive(Debug, Clone)]
pub struct InsideTouch {
    /// The panel.
    pub output: String,
    /// The drawer.
    pub namespace: &'static str,
    /// Where it went down (global logical px).
    pub start: (f64, f64),
    /// When it went down (the input event's time).
    pub start_time: u32,
    /// The panel's height (logical px).
    pub panel_h: f64,
    /// It became a close drag.
    pub dragging: bool,
    /// The other panels whose drawer moves with this one (a linked shade).
    pub partners: Vec<String>,
}

impl Drawers {
    /// The drawer of `namespace` on `output`, if it was ever moved.
    pub fn get(&self, output: &str, namespace: &str) -> Option<&Drawer> {
        self.map.iter().find(|((o, n), _)| o == output && *n == namespace).map(|(_, d)| d)
    }

    /// The same, to change it.
    pub fn get_mut(&mut self, output: &str, namespace: &str) -> Option<&mut Drawer> {
        self.map.iter_mut().find(|((o, n), _)| o == output && *n == namespace).map(|(_, d)| d)
    }

    /// A drag starts.
    pub fn begin(&mut self, output: &str, namespace: &'static str, now: Instant) {
        self.map.insert((output.to_owned(), namespace), Drawer::begin(now));
    }

    /// Any drawer moving by itself.
    pub fn animating(&self, now: Instant) -> bool {
        self.map.values().any(|d| d.animating(now))
    }

    /// Any drawer on `output` open or opening (the shade's swipe-up closes it).
    pub fn open_on(&self, output: &str, now: Instant) -> Option<&'static str> {
        self.map.iter().find(|((o, _), d)| o == output && d.visible(now) && d.opening()).map(|((_, n), _)| *n)
    }

    /// The shell says whether its content is at the closing end.
    pub fn set_closable(&mut self, output: &str, namespace: &'static str, closable: bool) {
        self.closable.insert((output.to_owned(), namespace), closable);
    }

    /// Whether a drag inside may close the drawer now.
    pub fn closable(&self, output: &str, namespace: &str) -> bool {
        self.closable
            .iter()
            .find(|((o, n), _)| o == output && *n == namespace)
            .map(|(_, c)| *c)
            .unwrap_or(true)
    }

    /// The drawer open and settled on `output` (it covers the panel).
    pub fn interactive_on(&self, output: &str, now: Instant) -> Option<&'static str> {
        self.map.iter().find(|((o, _), d)| o == output && d.interactive(now)).map(|((_, n), _)| *n)
    }

    /// A panel went away: its drawers too.
    pub fn forget(&mut self, output: &str) {
        self.map.retain(|(o, _), _| o != output);
        self.closable.retain(|(o, _), _| o != output);
    }
}

thread_local! {
    /// The compositor's drawers (one event loop thread), as crate::tablet keeps the pen.
    static DRAWERS: RefCell<Drawers> = RefCell::new(Drawers::default());
}

/// The compositor's drawers, to read or change.
pub fn with<R>(f: impl FnOnce(&mut Drawers) -> R) -> R {
    DRAWERS.with(|d| f(&mut d.borrow_mut()))
}

/// Whether a drawer is moving by itself (the next frame must be drawn).
pub fn animating_now() -> bool {
    with(|d| d.animating(Instant::now()))
}

/// How a layer surface of `namespace` on `output` is drawn: `Some(0.0)` as
/// it is (not a drawer), `Some(dy)` translated (a drawer that shows), `None`
/// not at all (a closed drawer).
pub fn draw_offset(output: &str, namespace: &str, panel_h: f64) -> Option<f64> {
    if !NAMESPACES.contains(&namespace) {
        return Some(0.0);
    }
    let now = Instant::now();
    with(|d| match d.get(output, namespace) {
        Some(drawer) if drawer.visible(now) => Some(translation(namespace, drawer.shown(now), panel_h)),
        _ => None,
    })
}

/// Whether a layer surface of `namespace` on `output` takes touches (a
/// drawer only while open and settled).
pub fn takes_touch(output: &str, namespace: &str) -> bool {
    if !NAMESPACES.contains(&namespace) {
        return true;
    }
    let now = Instant::now();
    with(|d| d.get(output, namespace).map(|drawer| drawer.interactive(now)).unwrap_or(false))
}

/// The event the shell hears: `{"event":"drawer","name":..,"output":..,"state":..}`.
pub fn event(output: &str, namespace: &str, state: &str) -> serde_json::Value {
    serde_json::json!({
        "event": "drawer",
        "name": short_name(namespace).unwrap_or(""),
        "output": output,
        "state": state,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn edges_and_names() {
        assert_eq!(for_edge(Edge::Bottom), Some(APPS));
        assert_eq!(for_edge(Edge::Top), Some(SHADE));
        assert_eq!(for_edge(Edge::Left), None);
        assert_eq!(for_edge(Edge::Right), None);
        assert_eq!(short_name(APPS), Some("apps"));
        assert_eq!(short_name(SHADE), Some("shade"));
        assert_eq!(short_name("duo-dock"), None);
        assert_eq!(namespace("apps"), Some(APPS));
        assert_eq!(namespace("shade"), Some(SHADE));
        assert_eq!(namespace("dock"), None);
    }

    #[test]
    fn settle_rule() {
        assert!(!settles_open(0.2, 0.0)); // short and slow: back
        assert!(settles_open(0.5, 0.0)); // past the share: open
        assert!(settles_open(0.1, 2.0)); // a short flick up: open
        assert!(!settles_open(0.8, -2.0)); // flung back: closed
        assert!(settles_open(OPEN_SHARE + 0.01, 0.0));
    }

    #[test]
    fn translation_puts_the_leading_edge_under_the_finger() {
        // the app menu comes up from the bottom: at 0 it is a whole panel down
        assert_eq!(translation(APPS, 0.0, 800.0), 800.0);
        assert_eq!(translation(APPS, 0.25, 800.0), 600.0); // finger 200 px up: its top at 600
        assert_eq!(translation(APPS, 1.0, 800.0), 0.0);
        // the shade comes down from the top
        assert_eq!(translation(SHADE, 0.0, 800.0), -800.0);
        assert_eq!(translation(SHADE, 0.5, 800.0), -400.0);
        assert_eq!(translation(SHADE, 1.0, 800.0), 0.0);
        // out of range is clamped
        assert_eq!(translation(APPS, 1.4, 800.0), 0.0);
        assert_eq!(translation(SHADE, -0.3, 800.0), -800.0);
    }

    #[test]
    fn a_drag_follows_the_finger_exactly() {
        let t0 = Instant::now();
        let mut d = Drawer::begin(t0);
        assert!(d.visible(t0) && !d.interactive(t0) && !d.animating(t0));
        d.drag(0.3, t0 + Duration::from_millis(16));
        assert_eq!(d.shown(t0 + Duration::from_millis(16)), 0.3);
        d.drag(0.6, t0 + Duration::from_millis(32));
        assert_eq!(d.shown(t0 + Duration::from_millis(40)), 0.6); // no lag, no easing
    }

    #[test]
    fn released_past_the_share_settles_open_and_takes_touches() {
        let t0 = Instant::now();
        let mut d = Drawer::begin(t0);
        d.drag(0.3, t0 + Duration::from_millis(100));
        d.drag(0.5, t0 + Duration::from_millis(300));
        let t1 = t0 + Duration::from_millis(300);
        assert!(d.release(t1));
        assert!(d.opening() && d.animating(t1) && !d.interactive(t1));
        let later = t1 + Duration::from_secs(2);
        assert!((d.shown(later) - 1.0).abs() < 1e-3);
        assert!(!d.animating(later) && d.interactive(later) && d.visible(later));
    }

    #[test]
    fn a_quick_flick_opens_a_slow_short_one_does_not() {
        let t0 = Instant::now();
        let mut flick = Drawer::begin(t0);
        flick.drag(0.05, t0 + Duration::from_millis(10));
        flick.drag(0.2, t0 + Duration::from_millis(60)); // 3 panel heights a second
        assert!(flick.release(t0 + Duration::from_millis(60)));
        let mut slow = Drawer::begin(t0);
        slow.drag(0.1, t0 + Duration::from_millis(400));
        slow.drag(0.2, t0 + Duration::from_millis(900));
        let t1 = t0 + Duration::from_millis(900);
        assert!(!slow.release(t1));
        let later = t1 + Duration::from_secs(2);
        assert!(!slow.visible(later) && !slow.animating(later));
    }

    #[test]
    fn the_shell_closes_an_open_drawer_with_the_same_spring() {
        let t0 = Instant::now();
        let mut d = Drawer::begin(t0);
        d.drag(0.9, t0 + Duration::from_millis(200));
        d.release(t0 + Duration::from_millis(200));
        let open = t0 + Duration::from_secs(2);
        d.set_open(false, open);
        assert!(!d.opening() && d.animating(open) && !d.interactive(open));
        let closed = open + Duration::from_secs(2);
        assert!(!d.visible(closed));
    }

    #[test]
    fn other_layers_draw_and_take_touches_as_before() {
        assert_eq!(draw_offset("DSI-9", "duo-dock", 800.0), Some(0.0));
        assert!(takes_touch("DSI-9", "duo-dock"));
        // a drawer never moved is closed: not drawn, not touched
        assert_eq!(draw_offset("DSI-9", APPS, 800.0), None);
        assert!(!takes_touch("DSI-9", SHADE));
        let e = event("DSI-1", APPS, "open");
        assert_eq!(e["event"], "drawer");
        assert_eq!(e["name"], "apps");
        assert_eq!(e["state"], "open");
    }

    #[test]
    fn an_open_drawer_grabbed_from_the_other_edge_closes_with_the_finger() {
        let t0 = Instant::now();
        let mut d = Drawer::begin(t0);
        d.drag(0.9, t0 + Duration::from_millis(200));
        d.release(t0 + Duration::from_millis(200));
        let open = t0 + Duration::from_secs(2);
        d.grab(open);
        assert!(!d.interactive(open) && d.visible(open) && !d.animating(open));
        assert!((d.shown(open) - 1.0).abs() < 1e-3); // no jump when grabbed
        d.drag(0.8, open + Duration::from_millis(50));
        d.drag(0.55, open + Duration::from_millis(120)); // pushed back fast
        let t1 = open + Duration::from_millis(120);
        assert!(!d.release(t1));
        assert!(!d.visible(t1 + Duration::from_secs(2)));
    }

    #[test]
    fn a_touch_inside_closes_only_when_it_goes_the_closing_way() {
        // the app menu closes downwards, the shade upwards
        assert_eq!(inside(APPS, (100.0, 300.0), (102.0, 305.0)), Inside::Holding);
        assert_eq!(inside(APPS, (100.0, 300.0), (104.0, 330.0)), Inside::Close(30.0));
        assert_eq!(inside(APPS, (100.0, 300.0), (100.0, 280.0)), Inside::Release); // a scroll
        assert_eq!(inside(APPS, (100.0, 300.0), (130.0, 316.0)), Inside::Release); // sideways
        assert_eq!(inside(SHADE, (100.0, 300.0), (100.0, 270.0)), Inside::Close(30.0));
        assert_eq!(inside(SHADE, (100.0, 300.0), (100.0, 330.0)), Inside::Release);
    }

    #[test]
    fn drawers_by_panel() {
        let t0 = Instant::now();
        let mut all = Drawers::default();
        all.begin("DSI-1", APPS, t0);
        assert!(all.get("DSI-1", APPS).is_some());
        assert!(all.get("DSI-2", APPS).is_none());
        assert_eq!(all.open_on("DSI-1", t0), None); // dragging up, not yet released open
        all.get_mut("DSI-1", APPS).unwrap().drag(0.8, t0 + Duration::from_millis(100));
        all.get_mut("DSI-1", APPS).unwrap().release(t0 + Duration::from_millis(100));
        assert_eq!(all.open_on("DSI-1", t0 + Duration::from_millis(150)), Some(APPS));
        all.forget("DSI-1");
        assert!(all.get("DSI-1", APPS).is_none());
    }
}
