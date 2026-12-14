//! The dock as a thin line (the owner, 2026-12-14: "Swiping down on the dock should minimise it
//! ... It should not disappear, just become thinner like we had discussed": the canvas's page "A
//! dock that hides").
//!
//! - **Beside an app** [`crate::taskbar`]'s strip is a line [`SLIM`] deep in the app's own colour
//!   with a grip, and at the status' end the time, the battery, the network and the waiting apps,
//!   small ([`line`]). The app has the rest. The home screen keeps the whole dock.
//! - **Out towards the edge** (down, side by side) a finger pushes the dock and it follows
//!   ([`pulled`]); let go, it is the line from then on: beside every app, or on the home screens
//!   where it was pushed there. `dock.json` keeps it (`thin_beside_apps`, `thin_at_home`; Duo
//!   Settings has the first as a switch).
//! - **A short swipe in from the line** (or a tap on its grip) brings the dock out: over the app,
//!   which does not move, whole on that screen (the row and the status); it goes when anything else
//!   is touched, something on it is picked, or it is pushed away. On the home screen it stays out.
//!   Going on past [`PAST`] the swipe is the one it was before: the window is carried, or the
//!   drawer comes.
//!
//! The first half is pure and tested, the second the live part.

use std::time::{Duration, Instant};

use smithay::utils::{Logical, Point};

use crate::gesture::Edge;
use crate::lineicons::Glyph;
use crate::material::Skin;
use crate::overview::Rect;
use crate::paint::Item;
use crate::spring::{Params, Spring};
use crate::taskbar::{across, centred, length, run_in, Hit, Link, Look, Status, THICK};

/// How deep the line is.
pub const SLIM: f64 = 20.0;
/// What the dock gives up as it goes.
const WAY: f64 = THICK - SLIM;
/// A finger that pushed the dock this far out means it.
pub const AWAY_MIN: f64 = 14.0;
/// ... or left it going out this fast (px a second).
const AWAY_FLING: f64 = 250.0;
/// Let go with this much of it out, the dock comes.
const OUT_SHARE: f64 = 0.35;
/// How far in from the line a swipe goes before it takes the window (the drawer, at home): past
/// the whole dock.
pub const PAST: f64 = 96.0;
/// The grip.
const GRIP: (f64, f64) = (44.0, 4.0);
/// How much of the line about its middle a tap brings the dock out by.
const GRIP_REACH: f64 = 140.0;
/// The small status: how far it keeps from the line's end (down a side, across), between two
/// things, and how large they are.
const END: (f64, f64) = (12.0, 14.0);
const GAP: f64 = 7.0;
const GLYPH: f64 = 14.0;
const WAITING: f64 = 13.0;
const TEXT: f64 = 12.0;
const TEXT_LINE: f64 = 13.0;
/// The time across.
const CLOCK: f64 = 34.0;

/// How deep the strip is with `t` of the dock out (0 the line, 1 the dock).
pub fn depth(t: f64) -> f64 {
    SLIM + WAY * t.clamp(0.0, 1.0)
}

/// Whether the dock rests as the line on a panel with an app on it (`app`) or at home, as the
/// owner has it for each.
pub fn rests_thin(app: bool, beside_apps: bool, at_home: bool) -> bool {
    if app {
        beside_apps
    } else {
        at_home
    }
}

/// How much of the dock is out under a finger that has gone `inwards` px since it took it with
/// `from` of it out (its inner edge keeps to the finger).
pub fn pulled(from: f64, inwards: f64) -> f64 {
    (from + inwards / WAY).clamp(0.0, 1.0)
}

/// Whether a dock let go `inwards` px from where the finger took it, going in at `speed` px a
/// second, goes.
pub fn goes_away(inwards: f64, speed: f64) -> bool {
    inwards < 0.0 && (inwards <= -AWAY_MIN && speed < AWAY_FLING || speed <= -AWAY_FLING)
}

/// Whether a finger from `start` ran off the glass at `edge` of a panel of `size` (panel
/// coordinates): a push away that had no room to be long enough for one.
pub fn ran_off(edge: Edge, size: (f64, f64), start: (f64, f64), at: (f64, f64)) -> bool {
    let (inwards, along) = crate::gesture::travel_from(edge, start, at);
    let left = match edge {
        Edge::Bottom => size.1 - at.1,
        Edge::Top => at.1,
        Edge::Right => size.0 - at.0,
        Edge::Left => at.0,
    };
    left <= 4.0 && inwards <= -6.0 && along <= -inwards
}

/// How much the dock's things show with `t` of it out, and how much the line's.
pub fn shows(t: f64) -> (f32, f32) {
    let whole = ((t - 0.3) / 0.5).clamp(0.0, 1.0);
    let line = (1.0 - t / 0.35).clamp(0.0, 1.0);
    (whole as f32, line as f32)
}

/// How far the dock's things have gone out with its edge, `t` of it out: (dx, dy).
pub fn shifted(edge: Edge, t: f64) -> (f64, f64) {
    let by = THICK - depth(t);
    match edge {
        Edge::Bottom => (0.0, by),
        Edge::Top => (0.0, -by),
        Edge::Right => (by, 0.0),
        Edge::Left => (-by, 0.0),
    }
}

/// The glyphs the line draws with `status`.
pub fn glyphs(edge: Edge, status: &Status) -> Vec<Glyph> {
    let battery = status.battery.map(|p| match crate::taskbar::battery_glyph(p) {
        Glyph::Battery(p) if !across(edge) => Glyph::BatteryUp(p),
        g => g,
    });
    let link = match status.link {
        Link::Wifi => Some(Glyph::Wifi),
        Link::Mobile => Some(Glyph::Signal),
        Link::None => None,
    };
    battery.into_iter().chain(link).collect()
}

/// The line along `edge` of a panel of `size`: the grip, and on the panel with the status that,
/// small, from the same end ([`crate::taskbar`]). What it draws (back to front) and where it takes
/// taps. `waiting`: the waiting apps' images; `glyph_key` names a glyph's.
pub fn line(
    edge: Edge,
    size: (f64, f64),
    status: Option<(&Status, &[String])>,
    look: &Look,
    glyph_key: &dyn Fn(Glyph) -> String,
) -> (Vec<Item>, Vec<(Rect, Hit)>) {
    let len = length(edge, size);
    let at = |a: f64, long: f64| run_in(edge, size, a, long, SLIM);
    let (cx, cy) = at(0.0, len).center();
    let (long, thin) = GRIP;
    let (w, h) = if across(edge) { (long, thin) } else { (thin, long) };
    let light = 0.299 * look.fill[0] + 0.587 * look.fill[1] + 0.114 * look.fill[2] > 0.55;
    let mut items = vec![Item::Box {
        rect: Rect::new(cx - w / 2.0, cy - h / 2.0, w, h),
        radius: thin / 2.0,
        fill: look.fg,
        alpha: if light { 0.45 } else { 0.55 },
        edge: None,
        skin: Skin::Plain,
    }];
    let mut hits = vec![(at((len - GRIP_REACH) / 2.0, GRIP_REACH), Hit::Line)];
    let Some((status, waiting)) = status else {
        return (items, hits);
    };
    // from the status' end inwards: `d` px from it, `long` along the line
    let from_end = |d: f64, long: f64| at(if across(edge) { len - d - long } else { d }, long);
    let mut d = if across(edge) { END.1 } else { END.0 };
    let (time, _) = crate::taskbar::clock_halves(&status.clock);
    if across(edge) {
        let rect = from_end(d, CLOCK);
        items.push(Item::Text { rect, text: time.to_owned(), size: TEXT, colour: look.fg });
        d += CLOCK + GAP;
    } else {
        // down a side the hours over the minutes
        for part in time.split(':') {
            let rect = from_end(d, TEXT_LINE);
            items.push(Item::Text { rect, text: part.to_owned(), size: TEXT, colour: look.fg });
            d += TEXT_LINE;
        }
        d += GAP;
    }
    for g in glyphs(edge, status) {
        items.push(Item::Image { rect: centred(from_end(d, GLYPH), GLYPH), key: glyph_key(g) });
        d += GLYPH + GAP;
    }
    for key in waiting.iter().take(3) {
        items.push(Item::Image { rect: centred(from_end(d, WAITING), WAITING), key: key.clone() });
        d += WAITING + GAP;
    }
    // (the taps go to what lies nearest the end first)
    hits.insert(0, (from_end(0.0, d), Hit::Status));
    (items, hits)
}

/// The size of the line's glyphs and of its waiting apps' icons.
pub const PICTURES: (f64, f64) = (GLYPH, WAITING);

/// How a strip is between the line and the dock.
#[derive(Debug, Clone, Copy)]
pub struct Opening {
    /// How much of the dock is out.
    open: Spring,
    /// The dock is there for the app's screen alone: whole, over the app.
    over: bool,
}

impl Opening {
    /// Whether it is on its way.
    pub fn moving(&self, now: Instant) -> bool {
        !self.open.done(now)
    }
}

/// A finger pushing the dock towards the edge.
#[derive(Debug, Clone)]
pub struct Push {
    slot: u32,
    output: String,
    /// How much of the dock was out when it took it.
    from: f64,
    /// How far in from where it went down (out: negative), and when that was.
    last: (Instant, f64),
    inwards: f64,
    speed: f64,
    held: crate::state::HeldTouch,
}

impl crate::state::DuoWc {
    /// How deep the strip on `output` is at rest (a dock brought out over an app aside): what the
    /// keyboard, the drawer and the shade keep clear of there.
    pub fn taskbar_depth(&self, output: &str) -> f64 {
        if self.taskbar_rests_thin(output) {
            SLIM
        } else {
            THICK
        }
    }

    /// How deep a strip the windows are kept clear of: the same with or without one there, so one
    /// that opens has its size at once.
    pub fn taskbar_window_depth(&self) -> f64 {
        if self.dock_thin().0 {
            SLIM
        } else {
            THICK
        }
    }

    /// The home screens' strip (they are laid out beside it and stay so under an app).
    pub fn taskbar_home_depth(&self) -> f64 {
        if self.dock_thin().1 {
            SLIM
        } else {
            THICK
        }
    }

    fn taskbar_rests_thin(&self, output: &str) -> bool {
        let (beside_apps, at_home) = self.dock_thin();
        rests_thin(self.taskbar_window_on(output), beside_apps, at_home)
    }

    /// How much of the dock a finger on it has out on `output` (none: no finger).
    fn taskbar_held_out(&self, output: &str) -> Option<f64> {
        if let Some(p) = self.taskbar.push.as_ref().filter(|p| p.output == output) {
            return Some(pulled(p.from, p.inwards));
        }
        let reach = self.swipes.values().find(|s| s.reach.is_some() && !s.done && s.output == output)?;
        Some(pulled(0.0, reach.swipe.travel()))
    }

    /// How much of the dock is out on `output`, going on to where it should be; and whether it is
    /// out over the app there, whole.
    pub(crate) fn taskbar_opening(&mut self, output: &str, now: Instant) -> (f64, bool) {
        let thin = self.taskbar_rests_thin(output);
        let app = self.taskbar_window_on(output);
        let out = self.taskbar.out_over.as_deref() == Some(output);
        let held = self.taskbar_held_out(output);
        let to = held.unwrap_or(if out || !thin { 1.0 } else { 0.0 });
        let opening = self
            .taskbar
            .opening
            .entry(output.to_owned())
            .or_insert_with(|| Opening { open: Spring::at(to, now, Params::SNAPPY.shares()), over: false });
        opening.open.retarget(to, now);
        let t = opening.open.value(now).clamp(0.0, 1.0);
        if !thin || !app || (t <= 0.0 && !out && held.is_none()) {
            opening.over = false;
        } else if out || held.is_some() {
            opening.over = true;
        }
        (t, opening.over)
    }

    /// How much of the dock is out on `output` now.
    pub(crate) fn taskbar_open_now(&self, output: &str) -> f64 {
        match self.taskbar.opening.get(output) {
            Some(o) => o.open.value(Instant::now()).clamp(0.0, 1.0),
            None if self.taskbar_rests_thin(output) => 0.0,
            None => 1.0,
        }
    }

    /// Whether the strip on `output` has the row the fingers move between the strips
    /// ([`crate::taskbar::split_layouts`]).
    pub fn taskbar_row_on(&self, output: &str) -> bool {
        self.taskbar_open_now(output) > 0.5 && !self.taskbar.opening.get(output).is_some_and(|o| o.over)
    }

    /// Whether `at` (global) is on a dock out over an app (the pen's tip is a finger there).
    pub fn taskbar_covers(&self, output: &str, at: Point<f64, Logical>) -> bool {
        self.taskbar.opening.get(output).is_some_and(|o| o.over) && self.taskbar_strip_at(output, at)
    }

    /// Whether the strip covers some of the app on `output`: its colour cannot be read beside it.
    pub fn taskbar_over_app(&self, output: &str) -> bool {
        self.taskbar_window_on(output) && self.taskbar_open_now(output) > 0.02 && self.dock_thin().0
    }

    /// A finger held on the strip (`held`) goes out: it pushes the dock from now on.
    pub fn taskbar_push_start(&mut self, slot: u32, held: &crate::state::HeldTouch, at: Point<f64, Logical>) {
        let from = self.taskbar_open_now(&held.output);
        self.taskbar.push = Some(Push {
            slot,
            output: held.output.clone(),
            from,
            last: (Instant::now(), 0.0),
            inwards: 0.0,
            speed: 0.0,
            held: held.clone(),
        });
        self.taskbar_push_motion(slot, at);
    }

    /// The panel of the dock `slot` pushes, if it does.
    pub fn taskbar_push_output(&self, slot: u32) -> Option<String> {
        self.taskbar.push.as_ref().filter(|p| p.slot == slot).map(|p| p.output.clone())
    }

    /// The touch the finger pushing the dock was, if at `at` (global) it has gone in after all.
    pub fn taskbar_push_turned(&self, slot: u32, at: Point<f64, Logical>) -> Option<crate::state::HeldTouch> {
        let held = &self.taskbar.push.as_ref().filter(|p| p.slot == slot)?.held;
        let to = crate::taskbar::classify(held.held.edge, (held.start.x, held.start.y), (at.x, at.y));
        (to == crate::taskbar::Move::Swipe).then(|| held.clone())
    }

    /// The finger pushing the dock is at `at` (global).
    pub fn taskbar_push_motion(&mut self, slot: u32, at: Point<f64, Logical>) {
        let Some(p) = self.taskbar.push.as_mut().filter(|p| p.slot == slot) else {
            return;
        };
        let start = (p.held.start.x, p.held.start.y);
        p.inwards = crate::gesture::travel_from(p.held.held.edge, start, (at.x, at.y)).0;
        let now = Instant::now();
        let dt = now.saturating_duration_since(p.last.0).as_secs_f64();
        if dt > 0.004 {
            p.speed = 0.6 * (p.inwards - p.last.1) / dt + 0.4 * p.speed;
            p.last = (now, p.inwards);
        }
        self.queue_redraw_all();
    }

    /// The finger pushing the dock lifted. False if `slot` was not that finger.
    pub fn taskbar_push_end(&mut self, slot: u32) -> bool {
        if self.taskbar.push.as_ref().is_none_or(|p| p.slot != slot) {
            return false;
        }
        if let Some(p) = self.taskbar.push.take() {
            let still = Instant::now().saturating_duration_since(p.last.0) > Duration::from_millis(80);
            if p.from > 0.0 && goes_away(p.inwards, if still { 0.0 } else { p.speed }) {
                self.taskbar_away(&p.output);
            }
        }
        self.queue_redraw_all();
        true
    }

    /// Whether a finger held on the dock (`held`, lifted) ran off the glass from it ([`ran_off`]).
    pub fn taskbar_ran_off(&self, held: &crate::state::HeldTouch) -> bool {
        if self.taskbar_open_now(&held.output) < 0.5 {
            return false;
        }
        let Some(g) = self.output_by_name(&held.output).and_then(|o| self.space.output_geometry(&o)) else {
            return false;
        };
        let on = |p: Point<f64, Logical>| (p.x - g.loc.x as f64, p.y - g.loc.y as f64);
        let size = (g.size.w as f64, g.size.h as f64);
        ran_off(held.held.edge, size, on(held.start), on(held.at))
    }

    /// The touches were cancelled: the dock goes back to where it was.
    pub fn taskbar_push_cancel(&mut self) {
        if self.taskbar.push.take().is_some() {
            self.queue_redraw_all();
        }
    }

    /// The dock pushed away on `output`: the line there, from now on.
    pub fn taskbar_away(&mut self, output: &str) {
        self.feel("tap");
        if self.taskbar.out_over.take().is_none_or(|o| o != output) {
            let (beside_apps, at_home) = self.dock_thin();
            let app = self.taskbar_window_on(output);
            self.dock_set_thin(if app { (true, at_home) } else { (beside_apps, true) });
        }
        tracing::info!(output, thin = ?self.dock_thin(), "the dock is put away");
        self.queue_redraw_all();
    }

    /// The dock out of the line on `output`: over the app there, or back for good at home.
    pub fn taskbar_out(&mut self, output: &str) {
        self.feel("tap");
        if self.taskbar_window_on(output) {
            self.taskbar.out_over = Some(output.to_owned());
        } else {
            self.dock_set_thin((self.dock_thin().0, false));
        }
        tracing::info!(output, over = ?self.taskbar.out_over, "the dock comes out");
        self.queue_redraw_all();
    }

    /// A dock out over an app goes (`why`).
    pub fn taskbar_back_in(&mut self, why: &str) {
        if let Some(output) = self.taskbar.out_over.take() {
            tracing::info!(output, why, "the dock goes back in");
            self.queue_redraw_all();
        }
    }

    /// Something went down at `at` (global) on `output`: a dock out over an app goes, unless it is
    /// what was touched. Whatever was touched has the touch.
    pub fn taskbar_touched(&mut self, output: &str, at: Point<f64, Logical>) {
        if self.taskbar.out_over.is_some() && !self.taskbar_covers(output, at) {
            self.taskbar_back_in("a touch beside it");
        }
    }

    /// Once per turn of the event loop: a dock out over an app goes with the app, and when there is
    /// no strip to come out of.
    pub fn taskbar_update(&mut self) {
        let Some(output) = self.taskbar.out_over.clone() else {
            return;
        };
        if !self.taskbar_window_on(&output) || !self.taskbar_shows(&output) {
            self.taskbar_back_in("nothing to be over");
        }
    }

    /// Whether a swipe in from the strip (`held`) brings the dock out of the line first.
    pub fn taskbar_swipe_reaches(&self, held: &crate::state::HeldTouch) -> bool {
        held.strip
            && self.taskbar_rests_thin(&held.output)
            && self.taskbar.out_over.as_deref() != Some(held.output.as_str())
            && !self.taskview.open
            && !self.dock_up()
            && !self.shade_open()
    }

    /// A swipe in from the line let go after `travel` px.
    pub fn taskbar_reach_end(&mut self, output: &str, travel: f64) {
        if pulled(0.0, travel) >= OUT_SHARE {
            self.taskbar_out(output);
        }
        self.queue_redraw_all();
    }

    /// For `get_state`.
    pub fn taskbar_summary(&self) -> serde_json::Value {
        let (beside_apps, at_home) = self.dock_thin();
        let deep: serde_json::Map<String, serde_json::Value> = self
            .outputs
            .iter()
            .map(|o| o.name())
            .filter(|n| self.taskbar_shows(n))
            .map(|n| {
                let deep = depth(self.taskbar_open_now(&n)).round();
                (n, serde_json::json!(deep))
            })
            .collect();
        serde_json::json!({
            "thin_beside_apps": beside_apps,
            "thin_at_home": at_home,
            "out_over": self.taskbar.out_over,
            "depth": deep,
        })
    }
}

/// `held` as if it had gone down where a swipe in from the line takes over ([`PAST`]): what it
/// carries starts under the finger.
pub fn from_past(held: &crate::state::HeldTouch) -> crate::state::HeldTouch {
    let by = PAST - crate::gesture::HOME_SWIPE_MIN;
    let (x, y) = match held.held.edge {
        Edge::Bottom => (0.0, -by),
        Edge::Top => (0.0, by),
        Edge::Left => (by, 0.0),
        Edge::Right => (-by, 0.0),
    };
    let mut held = held.clone();
    held.start += Point::from((x, y));
    held.held.start = (held.start.x, held.start.y);
    held
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::look::{Palette, Theme};

    const STACKED: (f64, f64) = (757.0, 538.0);
    const SIDE: (f64, f64) = (538.0, 757.0);

    fn status(clock: &str) -> Status {
        Status { clock: clock.into(), battery: Some(76), link: Link::Wifi, ..Status::default() }
    }

    fn look() -> Look {
        crate::taskbar::look(Some([245, 245, 245]), &Palette::AFFLUENT, Theme::Affluent)
    }

    fn texts(items: &[Item]) -> Vec<(String, Rect)> {
        let text = |i: &Item| match i {
            Item::Text { text, rect, .. } => Some((text.clone(), *rect)),
            _ => None,
        };
        items.iter().filter_map(text).collect()
    }

    fn pictures(items: &[Item]) -> Vec<(String, Rect)> {
        let picture = |i: &Item| match i {
            Item::Image { key, rect } => Some((key.clone(), *rect)),
            _ => None,
        };
        items.iter().filter_map(picture).collect()
    }

    #[test]
    fn beside_an_app_the_dock_is_a_line_and_it_never_goes_altogether() {
        // the canvas: "Each app gets 44 px more height"
        assert_eq!(depth(1.0) - depth(0.0), 44.0);
        assert_eq!((depth(0.0), depth(-0.3), depth(1.2)), (SLIM, SLIM, THICK));
        assert!(rests_thin(true, true, false) && !rests_thin(false, true, false));
        assert!(!rests_thin(true, false, true) && rests_thin(false, false, true));
    }

    #[test]
    fn the_dock_goes_out_under_the_finger_and_comes_back_with_it() {
        assert_eq!(pulled(1.0, -22.0), 0.5);
        assert_eq!(pulled(1.0, -80.0), 0.0);
        assert_eq!(pulled(1.0, 10.0), 1.0);
        assert_eq!(pulled(0.0, 22.0), 0.5);
        // let go: a push of a finger's breadth or a flick; one that came back leaves it
        assert!(goes_away(-AWAY_MIN, 0.0) && goes_away(-13.0, -400.0));
        assert!(!goes_away(-13.0, 0.0) && !goes_away(-30.0, 400.0) && !goes_away(5.0, -400.0));
    }

    #[test]
    fn a_push_off_the_glass_is_one_however_little_room_there_was() {
        // stacked: from 10 px beside the right edge, off it
        assert!(ran_off(Edge::Right, STACKED, (747.0, 200.0), (755.0, 202.0)));
        assert!(!ran_off(Edge::Right, STACKED, (747.0, 200.0), (749.0, 202.0)), "still on the glass");
        assert!(!ran_off(Edge::Right, STACKED, (755.0, 200.0), (756.0, 200.0)), "a tap at the edge");
        assert!(ran_off(Edge::Bottom, SIDE, (200.0, 745.0), (203.0, 756.0)));
        assert!(!ran_off(Edge::Bottom, SIDE, (200.0, 745.0), (260.0, 756.0)), "along it");
    }

    #[test]
    fn the_dock_s_things_and_the_line_s_are_never_both_plain() {
        assert_eq!(shows(0.0), (0.0, 1.0));
        assert_eq!(shows(1.0), (1.0, 0.0));
        for i in 0..=100 {
            let (whole, line) = shows(i as f64 / 100.0);
            assert!(whole * line < 0.05, "{i}: {whole} {line}");
        }
        // they go out with the dock's edge
        assert_eq!(shifted(Edge::Bottom, 0.0), (0.0, 44.0));
        assert_eq!(shifted(Edge::Right, 0.5), (22.0, 0.0));
        assert_eq!(shifted(Edge::Right, 1.0), (0.0, 0.0));
    }

    #[test]
    fn side_by_side_the_line_has_the_time_small_at_its_right_end() {
        let s = status("10:24");
        let waiting = ["wait/mail".to_owned()];
        let (items, hits) =
            line(Edge::Bottom, SIDE, Some((&s, &waiting)), &look(), &|g| format!("glyph/{}", g.name()));
        let strip = Rect::new(0.0, SIDE.1 - SLIM, SIDE.0, SLIM);
        let texts = texts(&items);
        assert_eq!(texts.len(), 1);
        assert_eq!(texts[0].0, "10:24");
        assert!((SIDE.0 - (texts[0].1.x + texts[0].1.w) - 14.0).abs() < 0.01);
        let pictures = pictures(&items);
        let keys: Vec<&str> = pictures.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(keys, ["glyph/battery80", "glyph/wifi", "wait/mail"]);
        assert!(pictures.windows(2).all(|w| w[1].1.x + w[1].1.w < w[0].1.x), "leftwards: {pictures:?}");
        for (_, r) in &pictures {
            assert!(strip.contains_rect(*r), "{r:?}");
        }
        // a tap on the status is the shade's, on the grip the dock's, beside them nobody's
        let at = |x: f64| hits.iter().find(|(r, _)| r.contains(x, SIDE.1 - 5.0)).map(|(_, h)| h.clone());
        assert_eq!(at(530.0), Some(Hit::Status));
        assert_eq!(at(269.0), Some(Hit::Line));
        assert_eq!(at(60.0), None);
    }

    #[test]
    fn stacked_the_line_has_the_hours_over_the_minutes_at_its_top() {
        for clock in ["10:24", "10:24 PM"] {
            let s = status(clock);
            let (items, hits) =
                line(Edge::Right, STACKED, Some((&s, &[])), &look(), &|g| format!("glyph/{}", g.name()));
            let strip = Rect::new(STACKED.0 - SLIM, 0.0, SLIM, STACKED.1);
            let texts = texts(&items);
            assert_eq!(texts.iter().map(|(t, _)| t.as_str()).collect::<Vec<_>>(), ["10", "24"]);
            assert!(texts[0].1.y >= 12.0 && texts[1].1.y > texts[0].1.y);
            let pictures = pictures(&items);
            let keys: Vec<&str> = pictures.iter().map(|(k, _)| k.as_str()).collect();
            assert_eq!(keys, ["glyph/batteryup80", "glyph/wifi"]);
            assert!(pictures.iter().all(|(_, r)| strip.contains_rect(*r)));
            assert!(hits.iter().all(|(r, _)| strip.contains_rect(*r)));
        }
    }

    #[test]
    fn the_panel_without_the_status_has_the_grip_alone() {
        let (items, hits) = line(Edge::Right, STACKED, None, &look(), &|g| g.name());
        assert_eq!(items.len(), 1);
        let Item::Box { rect, .. } = &items[0] else {
            panic!("a grip");
        };
        assert_eq!((rect.w, rect.h), (4.0, 44.0));
        assert_eq!(rect.center(), (STACKED.0 - SLIM / 2.0, 269.0));
        assert_eq!(hits.len(), 1);
    }

    #[test]
    fn a_swipe_that_goes_on_past_the_dock_takes_the_window_under_the_finger() {
        use crate::gesture::{Held, HOME_SWIPE_MIN};
        let start = Point::from((750.0, 200.0));
        let held = crate::state::HeldTouch {
            held: Held::with_role(Edge::Right, Edge::Bottom, (750.0, 200.0)),
            output: "DSI-1".into(),
            start,
            start_time: 0,
            at: start,
            strip: true,
        };
        let on = from_past(&held);
        // where it takes over it has gone as far as a swipe does that takes the window at once
        let at = (750.0 - PAST, 200.0);
        let (inwards, _) = crate::gesture::travel_from(Edge::Right, on.held.start, at);
        assert_eq!(inwards, HOME_SWIPE_MIN);
        assert_eq!((on.start.x, on.start.y), on.held.start);
        // the whole dock is out well before that
        const { assert!(PAST > THICK + 20.0) };
    }
}
