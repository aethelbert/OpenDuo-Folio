//! The simulator's window: the winit backend, the two simulated panels as
//! duo-wc outputs, and the window's events.

use anyhow::{anyhow, Context as _, Result};
use smithay::backend::renderer::gles::GlesRenderer;
use smithay::backend::winit::{self, WinitEvent};
use smithay::output::{Mode as OutputMode, Output, PhysicalProperties, Subpixel};
use smithay::reexports::calloop::LoopHandle;
use smithay::reexports::winit::dpi::LogicalSize;
use smithay::reexports::winit::window::Window as WinitWindowAttributes;
use smithay::utils::Transform;
use std::sync::atomic::Ordering;
use tracing::info;

use smithay::backend::input::KeyState;
use smithay::backend::input::{
    AbsolutePositionEvent as _, ButtonState, Event, InputEvent, KeyboardKeyEvent as _,
    PointerButtonEvent as _,
};
use smithay::backend::winit::WinitInput;
use smithay::input::keyboard::Keycode;

use super::layout::{WindowLayout, PANEL};
use super::touchmap::TouchOp;

/// The left mouse button (evdev BTN_LEFT).
const BTN_LEFT: u32 = 0x110;
/// evdev KEY_F12 and KEY_POWER, and the xkb keycodes' offset from evdev's.
const KEY_F12: u32 = 88;
const KEY_POWER: u32 = 116;
const XKB_OFFSET: u32 = 8;
use super::Sim;
use crate::state::DuoWc;

/// The two panels' output names, left to right, as on the phone.
pub const PANEL_NAMES: [&str; 2] = ["DSI-1", "DSI-2"];

/// The window scale when none is given.
pub const DEFAULT_SCALE: f64 = 0.5;

/// The hinge gap in panel pixels: duo-wc's gap is in logical pixels
/// ([`crate::layout::HINGE_GAP_PX`]), the panels' pixels are that times the
/// output scale.
pub fn gap_px(output_scale: f64) -> i32 {
    (f64::from(crate::layout::HINGE_GAP_PX) * output_scale).round() as i32
}

/// Open the window and make the two panels' outputs. The caller maps them
/// as it maps the phone's (`lib.rs`).
pub fn init(
    state: &mut DuoWc,
    loop_handle: &LoopHandle<'static, DuoWc>,
    scale: Option<f64>,
) -> Result<Vec<Output>> {
    let layout = WindowLayout::new(PANEL, gap_px(state.scale), scale.unwrap_or(DEFAULT_SCALE));
    let (w, h) = layout.window_size();
    let attributes = WinitWindowAttributes::default_attributes()
        .with_title("duo-wc simulator")
        .with_inner_size(LogicalSize::new(f64::from(w), f64::from(h)));
    let (backend, winit_loop) = winit::init_from_attributes::<GlesRenderer>(attributes)
        .map_err(|e| anyhow!("the simulator window: {e}"))?;
    info!(window = ?(w, h), scale = layout.scale(), "simulator window open");

    let outputs: Vec<Output> = PANEL_NAMES.iter().map(|name| panel_output(name, state.scale)).collect();
    state.sim = Some(Sim::new(backend, layout));

    loop_handle
        .insert_source(winit_loop, |event, _, state| {
            state.events_dirty = true;
            on_event(state, event);
        })
        .map_err(|e| anyhow!("failed to insert the winit source: {e}"))
        .context("the simulator window")?;
    Ok(outputs)
}

/// One simulated panel: the phone's mode and scale, upright.
fn panel_output(name: &str, scale: f64) -> Output {
    let output = Output::new(
        name.to_owned(),
        PhysicalProperties {
            // 1344x1892 at about 401 dpi.
            size: (85, 120).into(),
            subpixel: Subpixel::Unknown,
            make: "duo-wc".into(),
            model: "simulated panel".into(),
            serial_number: "Unknown".into(),
        },
    );
    let mode = OutputMode { size: PANEL.into(), refresh: 60_000 };
    output.change_current_state(
        Some(mode),
        Some(Transform::Normal),
        Some(crate::backend::output_scale(scale)),
        None,
    );
    output.set_preferred(mode);
    output
}

fn on_event(state: &mut DuoWc, event: WinitEvent) {
    match event {
        WinitEvent::Resized { size, .. } => {
            if let Some(sim) = state.sim.as_mut() {
                sim.layout = WindowLayout::fit((size.w, size.h), PANEL, gap_px(state.scale));
                sim.backend.window().request_redraw();
            }
        }
        WinitEvent::CloseRequested => {
            info!("simulator window closed");
            state.running.store(false, Ordering::SeqCst);
        }
        WinitEvent::Redraw => super::draw::frame(state),
        WinitEvent::Focus(true) => {}
        WinitEvent::Focus(false) => {
            // The desktop sends no releases for keys held while the window
            // loses focus (Alt+Tab): release them here, or they stay held in
            // duo-wc's seat (and repeat in the client).
            let time = state.sim.as_ref().map_or(0, |sim| sim.last_time);
            let held = state.seat.get_keyboard().map(|k| k.pressed_keys()).unwrap_or_default();
            for key in keys_to_release(held) {
                crate::input::key_input(state, key, KeyState::Released, time);
            }
            let ops = state.sim.as_mut().map(|sim| sim.touch.leave()).unwrap_or_default();
            deliver(state, ops, time);
        }
        WinitEvent::Input(event) => input(state, event),
    }
}

/// Mouse and keyboard from the window: the left button is a finger
/// ([`super::touchmap`]), keys go to the seat as a plugged keyboard's do.
fn input(state: &mut DuoWc, event: InputEvent<WinitInput>) {
    match event {
        InputEvent::PointerMotionAbsolute { event } => {
            let Some(sim) = state.sim.as_mut() else {
                return;
            };
            let size = sim.backend.window_size();
            let pos = (event.x_transformed(size.w), event.y_transformed(size.h));
            sim.cursor = Some(pos);
            sim.last_time = Event::time_msec(&event);
            let hit = sim.layout.hit(pos);
            let ops = sim.touch.motion(hit);
            deliver(state, ops, Event::time_msec(&event));
        }
        InputEvent::PointerButton { event } if event.button_code() == BTN_LEFT => {
            let Some(sim) = state.sim.as_mut() else {
                return;
            };
            let ops = match event.state() {
                ButtonState::Pressed => {
                    let hit = sim.cursor.and_then(|pos| sim.layout.hit(pos));
                    sim.touch.press(hit)
                }
                ButtonState::Released => sim.touch.release(),
            };
            deliver(state, ops, Event::time_msec(&event));
        }
        InputEvent::Keyboard { event } => {
            let time = Event::time_msec(&event);
            if let Some(sim) = state.sim.as_mut() {
                sim.last_time = time;
            }
            crate::input::key_input(state, sim_key(event.key_code()), event.state(), time);
        }
        _ => {}
    }
}

/// The simulator's keys: F12 is the phone's power key (held for a second, a
/// long press), everything else as it is.
fn sim_key(key: Keycode) -> Keycode {
    if key.raw() == KEY_F12 + XKB_OFFSET {
        Keycode::new(KEY_POWER + XKB_OFFSET)
    } else {
        key
    }
}

/// The keys still held when the window loses focus, in a fixed order.
fn keys_to_release(held: std::collections::HashSet<Keycode>) -> Vec<Keycode> {
    let mut keys: Vec<Keycode> = held.into_iter().collect();
    keys.sort_by_key(|k| k.raw());
    keys
}

/// Hand the finger's events to duo-wc's touch path.
fn deliver(state: &mut DuoWc, ops: Vec<TouchOp>, time: u32) {
    if ops.is_empty() {
        return;
    }
    for op in ops {
        match op {
            TouchOp::Down { panel, slot, fx, fy } => {
                let name = PANEL_NAMES.get(panel).map(|n| (*n).to_owned());
                crate::input::touch_down(state, name, slot, time, fx, fy);
            }
            TouchOp::Motion { slot, fx, fy } => crate::input::touch_motion(state, slot, time, fx, fy),
            TouchOp::Up { slot } => crate::input::touch_up(state, slot, time),
        }
    }
    crate::input::touch_frame(state);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn f12_is_the_power_key() {
        // xkb codes: evdev + 8. F12 = 88, KEY_POWER = 116.
        assert_eq!(sim_key(Keycode::new(88 + 8)), Keycode::new(116 + 8));
        assert_eq!(sim_key(Keycode::new(30 + 8)), Keycode::new(30 + 8), "A stays A");
    }

    #[test]
    fn focus_loss_releases_every_held_key() {
        let held = [Keycode::new(64), Keycode::new(37), Keycode::new(38)].into_iter().collect();
        assert_eq!(keys_to_release(held), vec![Keycode::new(37), Keycode::new(38), Keycode::new(64)]);
    }
}
