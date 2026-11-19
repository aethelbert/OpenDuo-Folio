//! The mouse as a finger: the left button down on a panel is a touch on it,
//! held and moved it drags, let go it lifts. A drag that leaves the panel
//! (into the hinge gap or off the window) lifts there and touches down
//! again on the other panel when it gets there, as the two touchscreens of
//! the phone do; duo-wc stitches the two into one drag ([`crate::stitch`]).

use super::layout::Hit;

/// One touch event for duo-wc's touch path ([`crate::input`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TouchOp {
    /// A finger down on a panel.
    Down {
        /// 0 = DSI-1, 1 = DSI-2.
        panel: usize,
        /// The touch's slot.
        slot: u32,
        /// Across the panel, 0..=1.
        fx: f64,
        /// Down the panel, 0..=1.
        fy: f64,
    },
    /// The finger moved, still on its panel.
    Motion {
        /// The touch's slot.
        slot: u32,
        /// Across the panel, 0..=1.
        fx: f64,
        /// Down the panel, 0..=1.
        fy: f64,
    },
    /// The finger lifted.
    Up {
        /// The touch's slot.
        slot: u32,
    },
}

/// The mouse's left button as one finger.
#[derive(Debug, Default)]
pub struct TouchMap {
    /// The button is held.
    held: bool,
    /// The finger on a panel: its slot and panel.
    down: Option<(u32, usize)>,
    /// The slot the next touch gets (each touch a new one).
    next_slot: u32,
}

impl TouchMap {
    /// The button went down over `hit` (None: the bezel or the gap).
    pub fn press(&mut self, hit: Option<Hit>) -> Vec<TouchOp> {
        self.held = true;
        self.touch(hit)
    }

    /// The mouse moved to `hit`.
    pub fn motion(&mut self, hit: Option<Hit>) -> Vec<TouchOp> {
        if !self.held {
            return Vec::new();
        }
        self.touch(hit)
    }

    /// The button came up.
    pub fn release(&mut self) -> Vec<TouchOp> {
        self.held = false;
        self.lift()
    }

    /// The mouse left the window or the window lost focus: the finger lifts
    /// and the button counts as released.
    pub fn leave(&mut self) -> Vec<TouchOp> {
        self.release()
    }

    fn touch(&mut self, hit: Option<Hit>) -> Vec<TouchOp> {
        match (self.down, hit) {
            (Some((slot, panel)), Some(hit)) if hit.panel == panel => {
                vec![TouchOp::Motion { slot, fx: hit.fx, fy: hit.fy }]
            }
            (_, Some(hit)) => {
                let mut ops = self.lift();
                let slot = self.next_slot;
                self.next_slot = self.next_slot.wrapping_add(1);
                self.down = Some((slot, hit.panel));
                ops.push(TouchOp::Down { panel: hit.panel, slot, fx: hit.fx, fy: hit.fy });
                ops
            }
            (_, None) => self.lift(),
        }
    }

    fn lift(&mut self) -> Vec<TouchOp> {
        self.down.take().map(|(slot, _)| vec![TouchOp::Up { slot }]).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hit(panel: usize, fx: f64, fy: f64) -> Option<Hit> {
        Some(Hit { panel, fx, fy })
    }

    #[test]
    fn tap() {
        let mut map = TouchMap::default();
        let down = map.press(hit(0, 0.2, 0.3));
        let [TouchOp::Down { panel: 0, slot, fx, fy }] = down[..] else { panic!("{down:?}") };
        assert_eq!((fx, fy), (0.2, 0.3));
        assert_eq!(map.release(), vec![TouchOp::Up { slot }]);
    }

    #[test]
    fn drag_across_hinge() {
        let mut map = TouchMap::default();
        let [TouchOp::Down { panel: 0, slot: first, .. }] = map.press(hit(0, 0.9, 0.5))[..] else { panic!() };
        assert_eq!(map.motion(hit(0, 0.95, 0.5)), vec![TouchOp::Motion { slot: first, fx: 0.95, fy: 0.5 }]);
        assert_eq!(map.motion(None), vec![TouchOp::Up { slot: first }]);
        assert_eq!(map.motion(None), vec![], "nothing more over the gap");
        let ops = map.motion(hit(1, 0.05, 0.5));
        let [TouchOp::Down { panel: 1, slot: second, .. }] = ops[..] else { panic!("{ops:?}") };
        assert_ne!(first, second);
        assert_eq!(map.release(), vec![TouchOp::Up { slot: second }]);
    }

    #[test]
    fn leave_lifts_finger() {
        let mut map = TouchMap::default();
        let [TouchOp::Down { slot, .. }] = map.press(hit(1, 0.5, 0.5))[..] else { panic!() };
        assert_eq!(map.leave(), vec![TouchOp::Up { slot }]);
        assert_eq!(map.release(), vec![]);
        assert_eq!(map.motion(hit(1, 0.6, 0.5)), vec![], "the button is no longer held");
    }

    #[test]
    fn motion_without_press_is_nothing() {
        let mut map = TouchMap::default();
        assert_eq!(map.motion(hit(0, 0.5, 0.5)), vec![]);
        assert_eq!(map.press(None), vec![], "a press on the bezel touches nothing");
        assert_eq!(
            map.motion(hit(0, 0.5, 0.5)),
            vec![TouchOp::Down { panel: 0, slot: 0, fx: 0.5, fy: 0.5 }],
            "but dragging onto a panel does"
        );
    }
}
