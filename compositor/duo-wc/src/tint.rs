//! The status bar takes the colour of the app open under it (Folio): once a second duo-wc
//! samples a thin strip just below the bar on each lit panel that has an app in front (the app's
//! own header, [`crate::screenshot::capture_strip`], its dominant colour), and tells the shell
//! when it changes: `{"event":"top_colour","output":..,"rgb":[r,g,b]}`, or `"rgb":null` when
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

impl DuoWc {
    /// Sample every lit Folio panel and tell the shell what changed.
    pub fn sample_top_colours(&mut self) {
        let names: Vec<String> = self.outputs.iter().map(|o| o.name()).collect();
        for name in names {
            if !self.is_lit(&name) || !self.layer_shown(&name, &[BAR]) {
                continue;
            }
            let Some(output) = self.output_by_name(&name) else {
                continue;
            };
            let now = Instant::now();
            let busy = self.taskview.open
                || self.carry.drag.is_some()
                || crate::drawer::with(|d| d.get(&name, crate::drawer::APPS).is_some_and(|x| x.visible(now)))
                || crate::drawer::with(|d| {
                    d.get(&name, crate::drawer::SHADE).is_some_and(|x| x.visible(now))
                });
            if busy || self.lock.locked {
                continue;
            }
            let colour = if self.topmost_on(&output).is_some() { self.sample_strip(&output) } else { None };
            let before = TOLD.with(|t| t.borrow().get(&name).copied().flatten());
            let first = TOLD.with(|t| !t.borrow().contains_key(&name));
            if first || changed(before, colour) {
                TOLD.with(|t| t.borrow_mut().insert(name.clone(), colour));
                crate::ipc::broadcast(
                    self,
                    &serde_json::json!({ "event": "top_colour", "output": name, "rgb": colour }),
                );
            }
        }
    }

    /// The dominant colour of a strip 4 px high just below the bar, over the middle 80 % of
    /// the panel: the top of the app in front.
    fn sample_strip(&mut self, output: &smithay::output::Output) -> Option<[u8; 3]> {
        let mode = output.current_mode()?;
        let size = output.current_transform().transform_size(mode.size);
        let scale = output.current_scale().fractional_scale();
        let y = ((self.top_inset(output) + 3.0) * scale).round() as i32;
        if y + 4 > size.h {
            return None;
        }
        let x = size.w / 10;
        let strip = Rectangle::new((x, y).into(), (size.w - 2 * x, 4).into());
        let elements = self.shown_elements(output).ok()?;
        let device = self.tty.device.as_mut()?;
        let pixels = crate::screenshot::capture_strip(&mut device.renderer, output, &elements, strip).ok()?;
        crate::screenshot::dominant_colour(&pixels)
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
}
