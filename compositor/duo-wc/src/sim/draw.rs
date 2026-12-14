//! Drawing the simulator's window: each lit panel's picture, built by the
//! same code as on the phone ([`crate::render::elements`]), rendered off
//! screen at the panel's own size and transform (as the phone scans it out),
//! then placed into the window at its rectangle. A dark panel is black.

use anyhow::{anyhow, Result};
use smithay::backend::allocator::Fourcc;
use smithay::backend::renderer::damage::OutputDamageTracker;
use smithay::backend::renderer::gles::{GlesRenderer, GlesTexture};
use smithay::backend::renderer::{Bind, Color32F, Frame as _, Offscreen, Renderer as _};
use smithay::output::Output;
use smithay::utils::{Rectangle, Size, Transform};
use tracing::warn;

use super::layout::PANEL;
use super::window::PANEL_NAMES;
use crate::render::Ambient;
use crate::state::DuoWc;

/// The device around the panels: near black, so the panels' own dark
/// background stands out from it.
const BEZEL_COLOUR: Color32F = Color32F::new(0.012, 0.012, 0.016, 1.0);

/// Render both panels and present the window; then the panels' clients get
/// their frame callbacks.
pub fn frame(state: &mut DuoWc) {
    if state.sim.is_none() {
        return;
    }
    state.carry_tick();
    state.overview_tick();
    let mut animating = state.overview_animating()
        || state.carry_animating()
        || crate::drawer::animating_now()
        || state.dock_animating()
        || state.shade_animating()
        || state.pen_menu_animating()
        || state.shot_animating()
        || state.power_menu_animating()
        || state.lock_scene_animating()
        || state.backtab.animating()
        || state.taskbar_animating();
    let x11_popups = state.x11_overlays();
    let outputs: Vec<Option<Output>> = PANEL_NAMES.iter().map(|n| state.output_by_name(n)).collect();

    for (index, output) in outputs.iter().enumerate() {
        let Some(output) = output else {
            continue;
        };
        let name = output.name();
        if !state.sim.as_ref().is_some_and(|sim| sim.is_lit(&name)) {
            if let Some(sim) = state.sim.as_mut() {
                sim.pictures[index] = None;
            }
            continue;
        }
        let carry = state.carry_plan(output);
        let plan = state.overview_plan(output);
        let split = state.split_plan(output);
        let ambient = state.ambient_for(&name);
        let locked =
            if ambient != Ambient::Off { None } else { state.lock.locked.then(|| state.lock_front(output)) };
        let taskbar = state.taskbar_plan(&name);
        // (the plan may have set the dock moving: the line opening, the row making room)
        animating |= state.taskbar_animating();
        let size = state.space.output_geometry(output).map(|g| g.size);
        let Some(sim) = state.sim.as_mut() else {
            return;
        };
        let renderer = sim.backend.renderer();
        // what Folio draws, in the phone's order (crate::backend)
        let scale = output.current_scale().fractional_scale();
        let mut osk = crate::taskbar::elements(&mut state.dock.painter, renderer, &name, &taskbar, scale);
        osk.extend(state.osk.elements(renderer, output));
        osk.extend(state.dock.elements(renderer, output));
        let cards_glass = plan.as_ref().and_then(|p| p.glass());
        let overview = plan.as_ref().map(|plan| (&mut state.taskview.gfx, &mut state.dock.painter, plan));
        let split = split.as_ref().map(|plan| (&mut state.split_gfx, plan));
        let carry = carry.as_ref().map(|plan| (&mut state.carry.gfx, plan));
        let mut behind = crate::render::Behind::default();
        let mut elements = crate::render::elements(
            renderer,
            &state.space,
            output,
            overview,
            split,
            locked,
            ambient,
            carry,
            None,
            &x11_popups,
            osk,
            &mut behind,
        );
        let osk_glass = state.osk.blur_area(&name).map(|(r, s)| crate::blur::Glass::plain(r, s));
        let dock_glass = state.dock.blur_area(&name);
        crate::render::put_glass(
            renderer,
            output,
            size,
            &mut elements,
            behind,
            [
                (&mut state.taskview.gfx.blur, cards_glass),
                (&mut state.osk.blur, osk_glass),
                (&mut state.dock.blur, dock_glass),
            ],
        );
        let size = size.map(|s| (s.w as f64, s.h as f64));
        if ambient == Ambient::Off {
            let (locked, painter) = (state.lock.locked, &mut state.shade.painter);
            state.lockscene.put(painter, renderer, output, locked, &mut elements);
        }
        if !state.lock.locked && ambient == Ambient::Off {
            state.shade.put_in_front(renderer, output, &mut elements);
            state.annotate.put_in_front(renderer, output, size, &mut elements);
            state.penmenu.put_in_front(renderer, output, &mut elements);
            state.backtab.put_in_front(&mut state.shade.painter, renderer, output, size, &mut elements);
        }
        if ambient == Ambient::Off {
            state.shot.put_in_front(renderer, output, size, &mut elements);
            state.powermenu.put_in_front(renderer, output, size, &mut elements);
        }
        if sim.wanted.as_deref() == Some(name.as_str()) {
            sim.taken = Some(crate::screenshot::capture(renderer, output, &elements));
        }
        tracing::debug!(output = name, elements = elements.len(), geometry = ?state.space.output_geometry(output), "simulator: panel picture");
        let clear = if ambient == Ambient::Off { crate::backend::BACKGROUND } else { [0.0, 0.0, 0.0, 1.0] };
        match picture(renderer, sim.pictures[index].take(), output, &elements, clear) {
            Ok(texture) => sim.pictures[index] = Some(texture),
            Err(err) => warn!(output = name, ?err, "simulator: a panel's picture failed"),
        }
    }

    if let Err(err) = present(state) {
        warn!(?err, "simulator: presenting the window failed");
    }
    for output in outputs.iter().flatten() {
        if state.sim.as_ref().is_some_and(|sim| sim.is_lit(&output.name())) {
            let held = crate::render::send_frames(state, output);
            state.blockers_cleared(held);
        }
    }
    if animating {
        if let Some(sim) = state.sim.as_ref() {
            sim.request_redraw();
        }
    }
}

/// What a panel shows, upright (RGBA): a screenshot in the simulator.
pub fn capture(state: &mut DuoWc, output: &str) -> Result<(i32, i32, Vec<u8>)> {
    if let Some(sim) = state.sim.as_mut() {
        sim.wanted = Some(output.to_owned());
    }
    frame(state);
    let sim = state.sim.as_mut().ok_or_else(|| anyhow!("no simulator"))?;
    sim.wanted = None;
    sim.taken.take().unwrap_or_else(|| Err(anyhow!("{output} is dark")))
}

/// One panel's picture, into `texture` (made when there is none yet).
fn picture(
    renderer: &mut GlesRenderer,
    texture: Option<GlesTexture>,
    output: &Output,
    elements: &[crate::render::Element],
    clear: [f32; 4],
) -> Result<GlesTexture> {
    let mut texture = match texture {
        Some(texture) => texture,
        None => Offscreen::<GlesTexture>::create_buffer(renderer, Fourcc::Abgr8888, Size::from(PANEL))
            .map_err(|e| anyhow!("no off-screen buffer: {e:?}"))?,
    };
    {
        let mut target = renderer.bind(&mut texture).map_err(|e| anyhow!("bind: {e:?}"))?;
        let mut tracker = OutputDamageTracker::from_output(output);
        tracker
            .render_output(renderer, &mut target, 0, elements, clear)
            .map_err(|e| anyhow!("render: {e:?}"))?;
    }
    Ok(texture)
}

/// The window: the bezel, each panel's picture at its rectangle (black when
/// dark).
fn present(state: &mut DuoWc) -> Result<()> {
    let Some(sim) = state.sim.as_mut() else {
        return Ok(());
    };
    let size = sim.backend.window_size();
    let layout = sim.layout;
    let pictures = sim.pictures.clone();
    {
        let (renderer, mut framebuffer) = sim.backend.bind().map_err(|e| anyhow!("bind: {e:?}"))?;
        // Winit's framebuffer is upside down for GL, as in Smithay's own
        // winit examples.
        let mut frame =
            renderer.render(&mut framebuffer, size, Transform::Flipped180).map_err(|e| anyhow!("{e}"))?;
        frame.clear(BEZEL_COLOUR, &[Rectangle::from_size(size)])?;
        for (index, picture) in pictures.iter().enumerate() {
            let (x, y, w, h) = layout.panel_rect(index);
            let dest = Rectangle::new(
                (x.round() as i32, y.round() as i32).into(),
                (w.round() as i32, h.round() as i32).into(),
            );
            match picture {
                Some(texture) => smithay::backend::renderer::Frame::render_texture_from_to(
                    &mut frame,
                    texture,
                    Rectangle::from_size((f64::from(PANEL.0), f64::from(PANEL.1)).into()),
                    dest,
                    // Damage and opaque regions are relative to `dest`.
                    &[Rectangle::from_size(dest.size)],
                    &[Rectangle::from_size(dest.size)],
                    Transform::Normal,
                    1.0,
                )?,
                None => frame.clear(Color32F::new(0.0, 0.0, 0.0, 1.0), &[dest])?,
            }
        }
        let _ = frame.finish().map_err(|e| anyhow!("{e}"))?;
    }
    sim.backend.submit(None).map_err(|e| anyhow!("submit: {e:?}"))?;
    Ok(())
}
