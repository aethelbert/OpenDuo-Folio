//! Rendering the scene to a file, so the screen can be read from a terminal.
//!
//! Not a screen capture protocol (`wlr-screencopy` is worth having later): it is
//! how a phone with nobody looking at it can be checked from a terminal.
//!
//! What it captures is one output's SCENE, rendered off-screen with the same
//! element list the display gets, not what the display engine scanned out. It
//! tells you whether clients are drawing and where; the DRM state
//! (`/sys/kernel/debug/dri/0/state`) tells you whether the panel got a frame.
//! A rotated output is captured upright, the way it reads with the device turned;
//! a dark output can be captured too (its scene, not the dark panel).

use std::path::Path;

use anyhow::{Context as _, Result};
use smithay::backend::allocator::Fourcc;
use smithay::backend::renderer::damage::OutputDamageTracker;
use smithay::backend::renderer::gles::{GlesRenderbuffer, GlesRenderer};
use smithay::backend::renderer::{Bind, ExportMem, Offscreen};
use smithay::output::Output;
use smithay::utils::{Buffer as BufferCoords, Rectangle, Size, Transform};

use crate::render::Element;

/// Render the scene off-screen and read it back: (width, height, RGBA
/// pixels). Done on duo-wc's loop (it needs the renderer: a few ms); the
/// PNG is written off it ([`write_png`] in a thread, ipc.rs), which took
/// ~4 s on the phone and held every client and every frame up meanwhile.
pub fn capture(
    renderer: &mut GlesRenderer,
    output: &Output,
    elements: &[Element],
) -> Result<(i32, i32, Vec<u8>)> {
    let mode = output.current_mode().context("the output has no mode")?;
    // The elements are laid out in the output's rotated frame; rendered into a
    // buffer of that size without a transform, the picture comes out upright.
    let size = output.current_transform().transform_size(mode.size);
    let scale = output.current_scale().fractional_scale();
    let buffer_size: Size<i32, BufferCoords> = (size.w, size.h).into();
    let mut target: GlesRenderbuffer = renderer
        .create_buffer(Fourcc::Abgr8888, buffer_size)
        .context("failed to create an off-screen buffer")?;
    let mut framebuffer = renderer.bind(&mut target).context("failed to bind the off-screen buffer")?;

    let mut damage = OutputDamageTracker::new(size, scale, Transform::Normal);
    damage
        .render_output(renderer, &mut framebuffer, 0, elements, crate::backend::BACKGROUND)
        .map_err(|err| anyhow::anyhow!("failed to render the scene: {err}"))?;

    let region = Rectangle::from_size(buffer_size);
    let mapping = renderer
        .copy_framebuffer(&framebuffer, region, Fourcc::Abgr8888)
        .map_err(|err| anyhow::anyhow!("failed to read the off-screen buffer: {err}"))?;
    let pixels = renderer
        .map_texture(&mapping)
        .map_err(|err| anyhow::anyhow!("failed to map the off-screen buffer: {err}"))?;

    tracing::debug!(bytes = pixels.len(), "read the off-screen buffer");

    Ok((size.w, size.h, pixels.to_vec()))
}

/// The colour most of a strip of RGBA `pixels` is (pure): colours bucketed to 4 bits a
/// channel, the fullest bucket's average. A title or an icon in the strip does not move it;
/// None for no pixels.
pub fn dominant_colour(pixels: &[u8]) -> Option<[u8; 3]> {
    let mut buckets: std::collections::HashMap<u16, (u32, [u32; 3])> = std::collections::HashMap::new();
    for px in pixels.chunks_exact(4) {
        let key = ((px[0] as u16 >> 4) << 8) | ((px[1] as u16 >> 4) << 4) | (px[2] as u16 >> 4);
        let entry = buckets.entry(key).or_insert((0, [0; 3]));
        entry.0 += 1;
        for c in 0..3 {
            entry.1[c] += px[c] as u32;
        }
    }
    let (count, sum) = buckets.into_values().max_by_key(|(n, _)| *n)?;
    Some([(sum[0] / count) as u8, (sum[1] / count) as u8, (sum[2] / count) as u8])
}

/// Strips of what `output` shows now (its scene rendered off screen once, each strip read
/// from it; an empty result for a strip that could not be read): RGBA rows, physical px in the
/// output's upright frame.
pub fn capture_strips(
    renderer: &mut GlesRenderer,
    output: &Output,
    elements: &[Element],
    strips: &[Rectangle<i32, BufferCoords>],
) -> Result<Vec<Vec<u8>>> {
    let mode = output.current_mode().context("the output has no mode")?;
    let size = output.current_transform().transform_size(mode.size);
    let scale = output.current_scale().fractional_scale();
    let buffer_size: Size<i32, BufferCoords> = (size.w, size.h).into();
    let mut target: GlesRenderbuffer = renderer
        .create_buffer(Fourcc::Abgr8888, buffer_size)
        .context("failed to create an off-screen buffer")?;
    let mut framebuffer = renderer.bind(&mut target).context("failed to bind the off-screen buffer")?;
    let mut damage = OutputDamageTracker::new(size, scale, Transform::Normal);
    damage
        .render_output(renderer, &mut framebuffer, 0, elements, crate::backend::BACKGROUND)
        .map_err(|err| anyhow::anyhow!("failed to render the scene: {err}"))?;
    let mut out = Vec::with_capacity(strips.len());
    for strip in strips {
        let pixels = renderer
            .copy_framebuffer(&framebuffer, *strip, Fourcc::Abgr8888)
            .ok()
            .and_then(|mapping| renderer.map_texture(&mapping).ok().map(|p| p.to_vec()))
            .unwrap_or_default();
        out.push(pixels);
    }
    Ok(out)
}

/// Write RGBA pixels out as a PNG (fast compression: the picture is for
/// looking at, not for keeping). Runs in any thread.
pub fn write_png(path: &Path, width: i32, height: i32, pixels: &[u8]) -> Result<()> {
    let file = std::fs::File::create(path).with_context(|| format!("failed to create {}", path.display()))?;
    encode_png(std::io::BufWriter::new(file), width, height, pixels)
}

/// RGBA pixels as a PNG's bytes.
pub fn png_bytes(width: i32, height: i32, pixels: &[u8]) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    encode_png(&mut out, width, height, pixels)?;
    Ok(out)
}

fn encode_png(to: impl std::io::Write, width: i32, height: i32, pixels: &[u8]) -> Result<()> {
    let mut encoder = png::Encoder::new(to, width as u32, height as u32);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_compression(png::Compression::Fast);
    let mut writer = encoder.write_header().context("failed to write the header")?;
    writer.write_image_data(pixels).context("failed to write the image")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_dominant_colour_ignores_a_little_text() {
        // 90 px of a header's dark blue, 10 px of white text
        let mut px = Vec::new();
        for i in 0..100 {
            let (r, g, b) = if i % 10 == 0 { (255, 255, 255) } else { (15, 21, 38) };
            px.extend_from_slice(&[r, g, b, 255]);
        }
        assert_eq!(dominant_colour(&px), Some([15, 21, 38]));
        assert_eq!(dominant_colour(&[]), None);
        // a light header: its own colour, averaged within the bucket
        let light: Vec<u8> = (0..50).flat_map(|i| [240 + (i % 3) as u8, 238, 230, 255]).collect();
        let c = dominant_colour(&light).unwrap();
        assert!((239..=242).contains(&c[0]) && c[1] == 238 && c[2] == 230);
    }
}
