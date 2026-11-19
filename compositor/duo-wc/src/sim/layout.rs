//! Where the two panels sit in the simulator's window.
//!
//! The window shows the two panels as they are on the device: two upright
//! portrait panels side by side, DSI-1 on the left, the hinge gap between
//! them, a bezel around both. Everything is drawn at one window scale (the
//! panels at their 1344x1892 pixels times the scale), so the window fits the
//! desktop it runs on. A point in the window maps back to a panel and a
//! position on it as fractions (0..=1), the form the touch path takes
//! ([`crate::input::touch_down`]).

/// One panel's pixels, portrait (the Duo 2's 1344x1892 AMOLEDs).
pub const PANEL: (i32, i32) = (1344, 1892);

/// The bezel around the two panels, in window pixels at any scale.
pub const BEZEL: i32 = 24;

/// A point of the window on a panel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hit {
    /// 0 = DSI-1 (left), 1 = DSI-2 (right).
    pub panel: usize,
    /// Across the panel, 0 at its left edge, 1 at its right.
    pub fx: f64,
    /// Down the panel, 0 at its top, 1 at its bottom.
    pub fy: f64,
}

/// The panels' places in the window.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WindowLayout {
    panel: (i32, i32),
    gap: i32,
    scale: f64,
}

impl WindowLayout {
    /// Panels of `panel` pixels, `gap` pixels apart (both at the panels'
    /// own resolution), drawn at `scale`.
    pub fn new(panel: (i32, i32), gap: i32, scale: f64) -> Self {
        Self { panel, gap, scale }
    }

    /// The largest scale at which the panels, the gap and the bezel fit a
    /// window of `window` pixels (a window the desktop resized).
    pub fn fit(window: (i32, i32), panel: (i32, i32), gap: i32) -> Self {
        let room_w = f64::from(window.0 - 2 * BEZEL).max(1.0);
        let room_h = f64::from(window.1 - 2 * BEZEL).max(1.0);
        let scale = (room_w / f64::from(2 * panel.0 + gap)).min(room_h / f64::from(panel.1));
        Self::new(panel, gap, scale)
    }

    /// The scale the panels are drawn at.
    pub fn scale(&self) -> f64 {
        self.scale
    }

    /// The window size that holds the panels, the gap and the bezel.
    pub fn window_size(&self) -> (i32, i32) {
        let w = f64::from(2 * self.panel.0 + self.gap) * self.scale;
        let h = f64::from(self.panel.1) * self.scale;
        (2 * BEZEL + w.round() as i32, 2 * BEZEL + h.round() as i32)
    }

    /// Panel `index`'s rectangle in the window: x, y, width, height.
    pub fn panel_rect(&self, index: usize) -> (f64, f64, f64, f64) {
        let (w, h) = (f64::from(self.panel.0) * self.scale, f64::from(self.panel.1) * self.scale);
        let gap = f64::from(self.gap) * self.scale;
        let x = f64::from(BEZEL) + if index == 0 { 0.0 } else { w + gap };
        (x, f64::from(BEZEL), w, h)
    }

    /// The panel and the place on it under a window point; `None` on the
    /// bezel or in the hinge gap.
    pub fn hit(&self, pos: (f64, f64)) -> Option<Hit> {
        (0..2).find_map(|panel| {
            let (x, y, w, h) = self.panel_rect(panel);
            let (fx, fy) = ((pos.0 - x) / w, (pos.1 - y) / h);
            ((0.0..=1.0).contains(&fx) && (0.0..=1.0).contains(&fy)).then_some(Hit { panel, fx, fy })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panels_side_by_side() {
        let l = WindowLayout::new(PANEL, 40, 0.5);
        let b = BEZEL as f64;
        assert_eq!(l.panel_rect(0), (b, b, 672.0, 946.0));
        assert_eq!(l.panel_rect(1), (b + 672.0 + 20.0, b, 672.0, 946.0));
        assert_eq!(l.window_size(), (2 * BEZEL + 672 + 20 + 672, 2 * BEZEL + 946));
    }

    #[test]
    fn hit_maps_to_fractions() {
        let l = WindowLayout::new(PANEL, 40, 0.5);
        let (x, y, w, h) = l.panel_rect(1);
        assert_eq!(l.hit((x + w / 2.0, y + h / 2.0)), Some(Hit { panel: 1, fx: 0.5, fy: 0.5 }));
        let (x0, _, w0, _) = l.panel_rect(0);
        assert_eq!(l.hit((x0 + w0 + 10.0, y + 10.0)), None, "the hinge gap");
        assert_eq!(l.hit((2.0, 2.0)), None, "the bezel");
    }

    #[test]
    fn hit_follows_window_size() {
        let l = WindowLayout::fit((1000, 700), PANEL, 40);
        let (w, h) = l.window_size();
        assert!(w <= 1000 && h <= 700, "{w}x{h} does not fit 1000x700");
        for panel in 0..2 {
            let (x, y, pw, ph) = l.panel_rect(panel);
            let hit = l.hit((x + pw / 2.0, y + ph / 2.0)).expect("a panel");
            assert_eq!(hit.panel, panel);
            assert!((hit.fx - 0.5).abs() < 1e-9 && (hit.fy - 0.5).abs() < 1e-9, "{hit:?}");
        }
    }
}
