//! The status bar takes the colour of the app open under it (Folio): once a second duo-wc
//! samples a thin strip just below the bar on each lit panel that has an app in front (the app's
//! own header, [`crate::screenshot::capture_strips`], its dominant colour), and tells the shell
//! when it changes. The handle's strip along the absolute bottom takes the colour of the window
//! beside it the same way (the owner: "as the top notification bar does"; drawn by duo-wc,
//! crate::handle), sampled in the same render. The shell is told: `{"event":"top_colour","output":..,"rgb":[r,g,b]}`, or `"rgb":null` when
//! no app is in front there (the home: the bar goes back to its own colours). Only where Folio's
//! bar is mapped; never while the overview, a drawer or a carried window is on the panel (the
//! strip would be that), then the last colour stays.

use std::cell::RefCell;
use std::collections::HashMap;
use std::time::{Duration, Instant};

use smithay::reexports::calloop::timer::{TimeoutAction, Timer};
use smithay::utils::Rectangle;

use crate::state::DuoWc;

/// How often the strip is sampled.
pub const EVERY: Duration = Duration::from_millis(1000);
/// Folio's status bar.
const BAR: &str = "duo-folio-bar";

thread_local! {
    /// The colour each panel's shell was last told, by panel.
    static TOLD: RefCell<HashMap<String, Option<[u8; 3]>>> = RefCell::new(HashMap::new());
}

/// Whether a newly sampled colour is worth telling (pure): an app came or went, or a channel
/// moved by more than a little (no flicker from a gradient or a blinking cursor).
pub fn changed(before: Option<[u8; 3]>, now: Option<[u8; 3]>) -> bool {
    match (before, now) {
        (None, None) => false,
        (Some(a), Some(b)) => a.iter().zip(b.iter()).any(|(x, y)| x.abs_diff(*y) > 6),
        _ => true,
    }
}

/// Start sampling (once, at start-up).
pub fn start(state: &mut DuoWc) {
    let inserted = state.loop_handle.insert_source(Timer::from_duration(EVERY), |_, _, state: &mut DuoWc| {
        state.sample_top_colours();
        TimeoutAction::ToDuration(EVERY)
    });
    if let Err(err) = inserted {
        tracing::warn!(?err, "failed to start the status bar's tint sampler");
    }
}

/// Where to sample the window beside the handle's strip along `edge` of a panel of `size`
/// (physical px, the panel's upright frame) at `scale`: 4 px just inside the window's area,
/// over the middle 80 % of the edge; `room`: how deep the strip is (logical px). (x, y, w, h)
pub fn handle_sample(
    edge: crate::gesture::Edge,
    size: (i32, i32),
    room: f64,
    scale: f64,
) -> (i32, i32, i32, i32) {
    use crate::gesture::Edge;
    let (w, h) = size;
    let inside = ((room + 3.0) * scale).round() as i32 + 4;
    match edge {
        Edge::Right => (w - inside, h / 10, 4, h - 2 * (h / 10)),
        Edge::Left => (inside - 4, h / 10, 4, h - 2 * (h / 10)),
        Edge::Bottom => (w / 10, h - inside, w - 2 * (w / 10), 4),
        Edge::Top => (w / 10, inside - 4, w - 2 * (w / 10), 4),
    }
}

impl DuoWc {
    /// Sample every lit Folio panel: the status bar's strip (the shell is told what changed)
    /// and the strip beside the handle (duo-wc draws the handle's strip in that colour).
    pub fn sample_top_colours(&mut self) {
        let names: Vec<String> = self.outputs.iter().map(|o| o.name()).collect();
        let mut handle_changed = false;
        for name in names {
            if !self.is_lit(&name) {
                continue;
            }
            let bar = self.layer_shown(&name, &[BAR]);
            let handle = name.starts_with("DSI") && self.handle_room(&name) > 0;
            if !bar && !handle {
                continue;
            }
            let Some(output) = self.output_by_name(&name) else {
                continue;
            };
            let now = Instant::now();
            let busy = self.overview_there()
                || self.carry.drag.is_some()
                || self.dock_up()
                || self.shade_on(&name)
                || self.taskbar_over_app(&name)
                || crate::drawer::with(|d| d.get(&name, crate::drawer::APPS).is_some_and(|x| x.visible(now)))
                || crate::drawer::with(|d| {
                    d.get(&name, crate::drawer::SHADE).is_some_and(|x| x.visible(now))
                });
            if busy || self.lock.locked {
                continue;
            }
            let app = self.topmost_on(&output).is_some();
            let (top, side) = if app { self.sample_strips(&output, bar, handle) } else { (None, None) };
            if bar {
                let before = TOLD.with(|t| t.borrow().get(&name).copied().flatten());
                let first = TOLD.with(|t| !t.borrow().contains_key(&name));
                if first || changed(before, top) {
                    TOLD.with(|t| t.borrow_mut().insert(name.clone(), top));
                    crate::ipc::broadcast(
                        self,
                        &serde_json::json!({ "event": "top_colour", "output": name, "rgb": top }),
                    );
                }
            }
            if handle {
                let before = self.handle_tints.iter().find(|(o, _)| *o == name).map(|(_, c)| *c);
                if changed(before, side) {
                    self.handle_tints.retain(|(o, _)| *o != name);
                    if let Some(c) = side {
                        self.handle_tints.push((name.clone(), c));
                    }
                    handle_changed = true;
                }
            }
        }
        if handle_changed {
            self.queue_redraw_all();
        }
    }

    /// The dominant colours of the strips wanted on `output` (one render of its scene): `top`,
    /// 4 px high just below the bar over the middle 80 % of the panel (the top of the app in
    /// front); `handle`, the window beside the handle's strip ([`handle_sample`]).
    fn sample_strips(
        &mut self,
        output: &smithay::output::Output,
        top: bool,
        handle: bool,
    ) -> (Option<[u8; 3]>, Option<[u8; 3]>) {
        let Some(mode) = output.current_mode() else {
            return (None, None);
        };
        let size = output.current_transform().transform_size(mode.size);
        let scale = output.current_scale().fractional_scale();
        let mut rects: Vec<Rectangle<i32, smithay::utils::Buffer>> = Vec::new();
        let mut top_at = None;
        if top {
            let y = ((self.top_inset(output) + 3.0) * scale).round() as i32;
            if y + 4 <= size.h {
                let x = size.w / 10;
                top_at = Some(rects.len());
                rects.push(Rectangle::new((x, y).into(), (size.w - 2 * x, 4).into()));
            }
        }
        let mut side_at = None;
        if handle {
            let room = self.handle_room(&output.name()) as f64;
            let edge = self.home_edge(&output.name());
            let (x, y, w, h) = handle_sample(edge, (size.w, size.h), room, scale);
            if x >= 0 && y >= 0 && w > 0 && h > 0 && x + w <= size.w && y + h <= size.h {
                side_at = Some(rects.len());
                rects.push(Rectangle::new((x, y).into(), (w, h).into()));
            }
        }
        if rects.is_empty() {
            return (None, None);
        }
        let Ok(elements) = self.shown_elements(output) else {
            return (None, None);
        };
        let Some(device) = self.tty.device.as_mut() else {
            return (None, None);
        };
        let Ok(pixels) = crate::screenshot::capture_strips(&mut device.renderer, output, &elements, &rects)
        else {
            return (None, None);
        };
        let colour = |i: Option<usize>| {
            i.and_then(|i| pixels.get(i)).and_then(|p| crate::screenshot::dominant_colour(p))
        };
        (colour(top_at), colour(side_at))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_real_change_is_told() {
        assert!(!changed(None, None));
        assert!(changed(None, Some([1, 2, 3])));
        assert!(changed(Some([1, 2, 3]), None));
        assert!(!changed(Some([100, 100, 100]), Some([104, 98, 100])));
        assert!(changed(Some([100, 100, 100]), Some([100, 120, 100])));
    }

    #[test]
    fn the_handle_s_colour_is_the_window_beside_its_strip() {
        use crate::gesture::Edge;
        // stacked (the absolute bottom at the right): a thin strip just inside the window, left
        // of the handle's strip, down the middle of the panel; physical px at scale 2.5
        let deep = crate::taskbar::THICK;
        let (x, y, w, h) = handle_sample(Edge::Right, (1892, 1344), deep, 2.5);
        let room = (deep * 2.5).round() as i32;
        assert!(x + w <= 1892 - room && x >= 1892 - room - 20, "{x} {w}");
        assert!(y >= 100 && y + h <= 1344 - 100);
        // at the bottom: above the strip, across the middle
        let (x, y, w, h) = handle_sample(Edge::Bottom, (1344, 1892), deep, 2.5);
        assert!(y + h <= 1892 - room && y >= 1892 - room - 20);
        assert!(x >= 100 && x + w <= 1344 - 100);
        // beside the thin dock (crate::thinbar) nearer the edge
        let (x, _, w, _) = handle_sample(Edge::Right, (1892, 1344), 20.0, 2.5);
        assert!(x + w <= 1892 - 50 && x >= 1892 - 50 - 20, "{x} {w}");
    }
}
