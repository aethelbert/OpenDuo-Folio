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

use super::layout::{WindowLayout, PANEL};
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
        WinitEvent::Focus(_) | WinitEvent::Input(_) => {}
    }
}
