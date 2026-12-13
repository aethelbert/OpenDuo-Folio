//! The desktop simulator (feature `windowed`): duo-wc in a window on a Linux
//! desktop, the two panels side by side with the hinge between them, the
//! mouse as a finger. Not part of the phone build; not tested on a phone.

pub mod draw;
pub mod layout;
pub mod touchmap;
pub mod window;

use smithay::backend::renderer::gles::GlesRenderer;
use smithay::backend::winit::WinitGraphicsBackend;

/// The simulator's state, in [`crate::state::DuoWc::sim`].
pub struct Sim {
    /// The window and its renderer.
    pub backend: WinitGraphicsBackend<GlesRenderer>,
    /// Where the panels are in the window.
    pub layout: layout::WindowLayout,
    /// Which panels are lit.
    pub lit: Lit,
    /// Each panel's last picture, kept between frames.
    pub pictures: [Option<smithay::backend::renderer::gles::GlesTexture>; 2],
    /// The panel whose picture is wanted with the next frame ([`draw::capture`]).
    pub wanted: Option<String>,
    /// That picture: its size and RGBA.
    pub taken: Option<anyhow::Result<(i32, i32, Vec<u8>)>>,
    /// The mouse's left button as a finger.
    pub touch: touchmap::TouchMap,
    /// Where the mouse is in the window (physical pixels), once it moved.
    pub cursor: Option<(f64, f64)>,
    /// The time (ms) of the window's last input event.
    pub last_time: u32,
}

impl Sim {
    /// A simulator with both panels lit.
    pub fn new(backend: WinitGraphicsBackend<GlesRenderer>, layout: layout::WindowLayout) -> Self {
        Self {
            backend,
            layout,
            lit: Lit::default(),
            pictures: [None, None],
            wanted: None,
            taken: None,
            touch: touchmap::TouchMap::default(),
            cursor: None,
            last_time: 0,
        }
    }

    /// Light a panel or switch it off (it is then drawn black and takes no
    /// touches, as a dark panel on the phone).
    pub fn set_lit(&mut self, name: &str, on: bool) {
        self.lit.set_lit(name, on);
    }

    /// Whether a panel is lit.
    pub fn is_lit(&self, name: &str) -> bool {
        self.lit.is_lit(name)
    }

    /// Draw the window again soon (at the next turn of the loop).
    pub fn request_redraw(&self) {
        self.backend.window().request_redraw();
    }
}

/// Which of the two simulated panels are lit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lit([bool; 2]);

impl Default for Lit {
    fn default() -> Self {
        Self([true; 2])
    }
}

impl Lit {
    fn index(name: &str) -> Option<usize> {
        window::PANEL_NAMES.iter().position(|n| *n == name)
    }

    /// Light a panel or switch it off; another name is ignored.
    pub fn set_lit(&mut self, name: &str, on: bool) {
        if let Some(i) = Self::index(name) {
            self.0[i] = on;
        }
    }

    /// Whether a panel is lit (false for a name that is not a panel).
    pub fn is_lit(&self, name: &str) -> bool {
        Self::index(name).is_some_and(|i| self.0[i])
    }
}

impl crate::state::DuoWc {
    /// The simulator's side of [`crate::state::DuoWc::apply_power`]: the
    /// panels follow the power rules at once (no hardware to wait for).
    pub fn sim_apply_power(&mut self) {
        let Some(sim) = self.sim.as_ref() else {
            return;
        };
        let was_lit = window::PANEL_NAMES.iter().any(|n| sim.is_lit(n));
        let wanted: Vec<(&str, bool, bool)> =
            window::PANEL_NAMES.iter().map(|n| (*n, sim.is_lit(n), self.is_lit(n))).collect();
        let mut went_dark = Vec::new();
        for (name, current, on) in wanted {
            if current != on {
                tracing::info!(output = name, on, "panel power (simulator)");
                if let Some(sim) = self.sim.as_mut() {
                    sim.set_lit(name, on);
                }
                if !on {
                    went_dark.push(name.to_owned());
                }
            }
        }
        if !went_dark.is_empty() {
            self.cancel_touches_on(&went_dark);
        }
        let now_lit = self.sim.as_ref().is_some_and(|sim| window::PANEL_NAMES.iter().any(|n| sim.is_lit(n)));
        if now_lit && !was_lit {
            self.idle.activity(std::time::Instant::now());
        }
        if now_lit {
            self.arm_idle_timer();
        } else {
            self.disarm_idle_timer();
        }
        let active_dark = self.active_output().map(|o| !self.is_lit(&o.name())).unwrap_or(true);
        if active_dark {
            let lit = self.layout_order().into_iter().find(|o| self.is_lit(&o.name()));
            if let Some(lit) = lit {
                self.active_output = Some(lit.name());
                self.refresh_keyboard_focus();
            }
        }
        if let Some(sim) = self.sim.as_ref() {
            sim.request_redraw();
        }
    }
}

/// `get_outputs` in the simulator: the two panels, from the outputs (there
/// is no CRTC behind them).
pub fn outputs_report(state: &crate::state::DuoWc) -> serde_json::Value {
    let outputs: Vec<serde_json::Value> = window::PANEL_NAMES
        .iter()
        .filter_map(|name| state.output_by_name(name))
        .map(|output| {
            let name = output.name();
            let geometry = state.space.output_geometry(&output);
            let mode = output.current_mode();
            serde_json::json!({
                "name": name,
                "x": geometry.map(|g| g.loc.x),
                "y": geometry.map(|g| g.loc.y),
                "w": geometry.map(|g| g.size.w),
                "h": geometry.map(|g| g.size.h),
                "mode": mode.map(|m| serde_json::json!({ "w": m.size.w, "h": m.size.h, "refresh": m.refresh })),
                "scale": output.current_scale().fractional_scale(),
                "rotation": crate::rotation::Rotation::from_transform(output.current_transform()),
                "in_use": state.pose.in_use(&name),
                "external": false,
                "power": if state.sim.as_ref().is_some_and(|sim| sim.is_lit(&name)) { "on" } else { "off" },
                "simulated": true,
            })
        })
        .collect();
    serde_json::json!({ "outputs": outputs })
}

/// The power report after a power or pose change, in the simulator.
pub fn power_report(state: &crate::state::DuoWc) -> serde_json::Value {
    let outputs: serde_json::Map<String, serde_json::Value> = window::PANEL_NAMES
        .iter()
        .map(|name| {
            let on = state.sim.as_ref().is_some_and(|sim| sim.is_lit(name));
            ((*name).to_owned(), serde_json::json!(if on { "on" } else { "off" }))
        })
        .collect();
    serde_json::json!({ "power": outputs, "blanked": state.power.blanked() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panels_lit_until_switched_off() {
        let mut lit = Lit::default();
        assert!(lit.is_lit("DSI-1") && lit.is_lit("DSI-2"));
        lit.set_lit("DSI-2", false);
        assert!(lit.is_lit("DSI-1") && !lit.is_lit("DSI-2"));
        lit.set_lit("DSI-9", false);
        assert!(lit.is_lit("DSI-1") && !lit.is_lit("DSI-2"));
        assert!(!lit.is_lit("DSI-9"), "not a simulated panel");
    }
}
