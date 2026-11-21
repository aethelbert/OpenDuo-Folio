//! The blur under Folio's keyboard (its Glass theme, or the blur turned on):
//! what is behind the keyboard, drawn into an offscreen texture, blurred by a
//! Gaussian in two passes (across, then down) at half resolution within the
//! keyboard's area only, and drawn under the keyboard's background (whose
//! tint shows it through).
//!
//! It is made again only when something behind the keyboard changed (an
//! element under its area is new or committed), and then at most every
//! [`MIN_GAP`]: a video behind it does not make the GPU blur every frame
//! (the picture catches up a moment later). If a shader does not compile
//! there is no blur, and nothing else is lost.

use std::time::{Duration, Instant};

use smithay::backend::allocator::Fourcc;
use smithay::backend::renderer::damage::OutputDamageTracker;
use smithay::backend::renderer::element::texture::TextureRenderElement;
use smithay::backend::renderer::element::{Element as _, Id, Kind};
use smithay::backend::renderer::gles::element::TextureShaderElement;
use smithay::backend::renderer::gles::{
    GlesRenderer, GlesTexProgram, GlesTexture, Uniform, UniformName, UniformType,
};
use smithay::backend::renderer::utils::CommitCounter;
use smithay::backend::renderer::{Bind, Offscreen, Renderer as _};
use smithay::utils::{Buffer as BufferCoords, Logical, Physical, Rectangle, Scale, Size, Transform};
use tracing::warn;

use crate::overview::Rect;
use crate::render::Element;

/// The blur is made again at most this often.
pub const MIN_GAP: Duration = Duration::from_millis(66);

/// One pass of a 9-tap Gaussian along `step`, reading `region` of the texture.
const SRC: &str = r#"#version 100
//_DEFINES_
#if defined(EXTERNAL)
#extension GL_OES_EGL_image_external : require
#endif
precision highp float;
#if defined(EXTERNAL)
uniform samplerExternalOES tex;
#else
uniform sampler2D tex;
#endif
uniform float alpha;
varying vec2 v_coords;
#if defined(DEBUG_FLAGS)
uniform float tint;
#endif
uniform vec4 region;
uniform vec2 step;
void main() {
    vec2 uv = region.xy + v_coords * region.zw;
    vec4 c = texture2D(tex, uv);
    c += (texture2D(tex, uv + step) + texture2D(tex, uv - step)) * 0.882;
    c += (texture2D(tex, uv + 2.0 * step) + texture2D(tex, uv - 2.0 * step)) * 0.607;
    c += (texture2D(tex, uv + 3.0 * step) + texture2D(tex, uv - 3.0 * step)) * 0.325;
    c += (texture2D(tex, uv + 4.0 * step) + texture2D(tex, uv - 4.0 * step)) * 0.135;
    gl_FragColor = vec4((c / 4.898).rgb, 1.0) * alpha;
}
"#;

/// A blurred picture made, and what it was made from.
struct Made {
    output: String,
    rect: (i32, i32, i32, i32),
    strength: u32,
    behind: Vec<(Id, CommitCounter)>,
    tex: GlesTexture,
    size: (i32, i32),
    id: Id,
    at: Instant,
}

/// The blur's shader and its last picture.
#[derive(Default)]
pub struct Blur {
    program: Option<GlesTexProgram>,
    failed: bool,
    made: Vec<Made>,
    /// A redraw is asked for when the wait between two blurs is over.
    pub catch_up: bool,
}

/// What a pass draws: `tex` (`tex_size`), its `region` (normalised), into a
/// `dst` texture this big, along `step`.
fn pass(
    renderer: &mut GlesRenderer,
    program: &GlesTexProgram,
    tex: &GlesTexture,
    tex_size: (i32, i32),
    region: [f32; 4],
    step: (f32, f32),
    dst: (i32, i32),
) -> anyhow::Result<GlesTexture> {
    let wanted: Size<i32, BufferCoords> = dst.into();
    let mut out = renderer.create_buffer(Fourcc::Abgr8888, wanted).map_err(|e| anyhow::anyhow!("{e}"))?;
    let inner = TextureRenderElement::from_static_texture(
        Id::new(),
        renderer.context_id(),
        (0.0, 0.0),
        tex.clone(),
        1,
        Transform::Normal,
        None,
        Some(Rectangle::from_size((tex_size.0 as f64, tex_size.1 as f64).into())),
        Some(Size::<i32, Logical>::from(dst)),
        None,
        Kind::Unspecified,
    );
    let element = TextureShaderElement::new(
        inner,
        program.clone(),
        vec![
            Uniform::new("region", (region[0], region[1], region[2], region[3])),
            Uniform::new("step", step),
        ],
    );
    {
        let mut target = renderer.bind(&mut out).map_err(|e| anyhow::anyhow!("{e}"))?;
        let mut damage = OutputDamageTracker::new(dst, 1.0, Transform::Normal);
        damage
            .render_output(renderer, &mut target, 0, &[Element::Rotate(element)], [0.0, 0.0, 0.0, 1.0])
            .map_err(|e| anyhow::anyhow!("{e:?}"))?;
    }
    Ok(out)
}

impl Blur {
    fn program(&mut self, renderer: &mut GlesRenderer) -> Option<GlesTexProgram> {
        if self.program.is_none() && !self.failed {
            match renderer.compile_custom_texture_shader(
                SRC,
                &[UniformName::new("region", UniformType::_4f), UniformName::new("step", UniformType::_2f)],
            ) {
                Ok(p) => self.program = Some(p),
                Err(err) => {
                    warn!(?err, "the blur shader did not compile: no blur under the keyboard");
                    self.failed = true;
                }
            }
        }
        self.program.clone()
    }

    /// The blurred picture of what `behind` (the output's elements behind the
    /// keyboard, front first) shows within `rect` (output-local logical), as
    /// an element to go just behind the keyboard; `strength` 0 .. 1.
    #[allow(clippy::too_many_arguments)] // one frame's inputs
    pub fn element(
        &mut self,
        renderer: &mut GlesRenderer,
        output: &str,
        phys_size: Size<i32, Physical>,
        scale: f64,
        behind: &[Element],
        rect: Rect,
        strength: f64,
        shift: (f64, f64),
    ) -> Option<Element> {
        let program = self.program(renderer)?;
        let r = (
            (rect.x * scale).round() as i32,
            (rect.y * scale).round() as i32,
            (rect.w * scale).round().max(2.0) as i32,
            (rect.h * scale).round().max(2.0) as i32,
        );
        let s = (strength.clamp(0.0, 1.0) * 100.0).round() as u32;
        let area: Rectangle<i32, Physical> = Rectangle::new((r.0, r.1).into(), (r.2, r.3).into());
        let scale_s = Scale::from(scale);
        let under: Vec<(Id, CommitCounter)> = behind
            .iter()
            .filter(|e| e.geometry(scale_s).overlaps(area))
            .map(|e| (e.id().clone(), e.current_commit()))
            .collect();
        let now = Instant::now();
        let fresh = self
            .made
            .iter()
            .position(|m| m.output == output && m.rect == r && m.strength == s && m.behind == under);
        let last = self.made.iter().position(|m| m.output == output);
        let use_old = match (fresh, last) {
            (Some(i), _) => Some(i),
            // changed, but blurred a moment ago: the old picture, a redraw later
            (None, Some(i)) if self.made[i].rect == r && now.duration_since(self.made[i].at) < MIN_GAP => {
                self.catch_up = true;
                Some(i)
            }
            _ => None,
        };
        let made = match use_old {
            Some(i) => &self.made[i],
            None => {
                match self.make(renderer, &program, phys_size, scale, behind, r, s) {
                    Ok((tex, size)) => {
                        self.made.retain(|m| m.output != output);
                        self.made.push(Made {
                            output: output.to_owned(),
                            rect: r,
                            strength: s,
                            behind: under,
                            tex,
                            size,
                            id: Id::new(),
                            at: now,
                        });
                    }
                    Err(err) => {
                        warn!(?err, "the keyboard's blur failed");
                        return None;
                    }
                }
                self.made.last()?
            }
        };
        let element = TextureRenderElement::from_static_texture(
            made.id.clone(),
            renderer.context_id(),
            ((r.0 as f64 + shift.0 * scale).round(), (r.1 as f64 + shift.1 * scale).round()),
            made.tex.clone(),
            1,
            Transform::Normal,
            None,
            Some(Rectangle::from_size((made.size.0 as f64, made.size.1 as f64).into())),
            Some(Size::<i32, Logical>::from((rect.w.round() as i32, rect.h.round() as i32))),
            None,
            Kind::Unspecified,
        );
        Some(Element::Mirror(element))
    }

    #[allow(clippy::too_many_arguments)] // one blur's inputs
    fn make(
        &mut self,
        renderer: &mut GlesRenderer,
        program: &GlesTexProgram,
        phys_size: Size<i32, Physical>,
        scale: f64,
        behind: &[Element],
        r: (i32, i32, i32, i32),
        strength: u32,
    ) -> anyhow::Result<(GlesTexture, (i32, i32))> {
        // what is behind, as the panel shows it
        let full: Size<i32, BufferCoords> = (phys_size.w, phys_size.h).into();
        let mut scene = renderer.create_buffer(Fourcc::Abgr8888, full).map_err(|e| anyhow::anyhow!("{e}"))?;
        {
            let mut target = renderer.bind(&mut scene).map_err(|e| anyhow::anyhow!("{e}"))?;
            let mut damage = OutputDamageTracker::new(phys_size, scale, Transform::Normal);
            damage
                .render_output(renderer, &mut target, 0, behind, crate::backend::BACKGROUND)
                .map_err(|e| anyhow::anyhow!("{e:?}"))?;
        }
        // across, then down, at half resolution within the keyboard's area
        let half = ((r.2 / 2).max(1), (r.3 / 2).max(1));
        let spacing = 1.0 + strength as f32 / 100.0 * 3.0;
        let (fw, fh) = (phys_size.w as f32, phys_size.h as f32);
        let region = [r.0 as f32 / fw, r.1 as f32 / fh, r.2 as f32 / fw, r.3 as f32 / fh];
        let across = pass(
            renderer,
            program,
            &scene,
            (phys_size.w, phys_size.h),
            region,
            (2.0 * spacing / fw, 0.0),
            half,
        )?;
        let down = pass(
            renderer,
            program,
            &across,
            half,
            [0.0, 0.0, 1.0, 1.0],
            (0.0, spacing / half.1 as f32),
            half,
        )?;
        Ok((down, half))
    }
}
