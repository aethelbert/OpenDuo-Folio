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
/// The finished picture only inside the rounded window over it (a drawer's glass has the drawer's
/// corners): `area` is where the picture is drawn, `shape` the window, both physical px of the
/// output, `radius` its corners'.
const CORNERS_SRC: &str = r#"#version 100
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
uniform vec4 area;
uniform vec4 shape;
uniform float radius;
float box(vec2 p, vec2 b, float r) {
    vec2 q = abs(p) - b + vec2(r);
    return min(max(q.x, q.y), 0.0) + length(max(q, 0.0)) - r;
}
void main() {
    vec2 p = area.xy + v_coords * area.zw;
    vec2 half_size = shape.zw * 0.5;
    float r = min(radius, min(half_size.x, half_size.y));
    float d = box(p - shape.xy - half_size, half_size, max(r, 0.0));
    gl_FragColor = texture2D(tex, v_coords) * clamp(0.5 - d, 0.0, 1.0) * alpha;
}
"#;

/// A glass to draw on an output (output-local logical px).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Glass {
    /// What is blurred: the part of the output behind it.
    pub area: Rect,
    /// Where the picture is drawn, from `area` (a sheet sliding carries its picture along).
    pub shift: (f64, f64),
    /// How strong the blur is (0..1).
    pub strength: f64,
    /// The rounded window it is under, in `area`'s frame (moved by `shift` with it), and its
    /// corner radius: the picture only inside it. None: all of the area.
    pub shape: Option<(Rect, f64)>,
    /// How much of it shows.
    pub alpha: f32,
}

impl Glass {
    /// Square glass over all of `area`, where it is.
    pub fn plain(area: Rect, strength: f64) -> Glass {
        Glass { area, shift: (0.0, 0.0), strength, shape: None, alpha: 1.0 }
    }
}

/// What makes one look of a picture: the picture, its cut (relative to where it is drawn) and
/// its alpha. A look new to the damage tracker gets an id of its own.
type LookKey = (Id, Option<[i32; 5]>, u32);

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

/// The shaders, kept with the renderer they were compiled for: every [`Blur`] draws with them.
/// None: that one did not compile.
#[derive(Clone)]
struct Programs {
    blur: Option<GlesTexProgram>,
    /// Cuts the picture to a rounded window; without it the glass is square.
    corners: Option<GlesTexProgram>,
}

fn programs(renderer: &mut GlesRenderer) -> Programs {
    if let Some(p) = renderer.egl_context().user_data().get::<Programs>() {
        return p.clone();
    }
    let blur = renderer.compile_custom_texture_shader(
        SRC,
        &[UniformName::new("region", UniformType::_4f), UniformName::new("step", UniformType::_2f)],
    );
    let corners = renderer.compile_custom_texture_shader(
        CORNERS_SRC,
        &[
            UniformName::new("area", UniformType::_4f),
            UniformName::new("shape", UniformType::_4f),
            UniformName::new("radius", UniformType::_1f),
        ],
    );
    let programs = Programs {
        blur: blur.inspect_err(|err| warn!(?err, "the blur shader did not compile: no blur")).ok(),
        corners: corners
            .inspect_err(|err| warn!(?err, "the glass corners shader did not compile: square glass"))
            .ok(),
    };
    renderer.egl_context().user_data().insert_if_missing(|| programs.clone());
    programs
}

/// Compile the shaders and blur a few pixels, as the renderer starts: the first glass after a
/// restart came 80 ms late (the owner's "janky", 2026-12-13: the first frame of multitasking).
pub fn warm(renderer: &mut GlesRenderer) {
    let started = Instant::now();
    if let Some(program) = programs(renderer).blur {
        if let Err(err) =
            Blur::default().make(renderer, &program, (16, 16).into(), 1.0, &[], (0, 0, 16, 16), 50)
        {
            warn!(?err, "the first blur failed");
        }
    }
    tracing::info!(ms = started.elapsed().as_millis() as u64, "the blur is ready");
}

/// The blur's last pictures.
#[derive(Default)]
pub struct Blur {
    /// Per output: the look drawn last and its id.
    looks: Vec<(String, LookKey, Id)>,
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
    /// The blurred picture of what `behind` (the output's elements behind the
    /// keyboard, front first) shows within `rect` (output-local logical), as
    /// an element to go just behind the keyboard; `strength` 0 .. 1.
    pub fn element(
        &mut self,
        renderer: &mut GlesRenderer,
        output: &str,
        phys_size: Size<i32, Physical>,
        scale: f64,
        behind: &[Element],
        glass: Glass,
    ) -> Option<Element> {
        let Glass { area: rect, shift, strength, shape, alpha } = glass;
        let Programs { blur, corners } = programs(renderer);
        let program = blur?;
        let corners = corners.filter(|_| shape.is_some_and(|(_, radius)| radius > 0.0));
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
        let at = ((r.0 as f64 + shift.0 * scale).round(), (r.1 as f64 + shift.1 * scale).round());
        let drawn = (rect.w.round() as i32, rect.h.round() as i32);
        let area = [at.0 as f32, at.1 as f32, drawn.0 as f32 * scale as f32, drawn.1 as f32 * scale as f32];
        // the window over it, where it is drawn (physical px)
        let cut = corners.as_ref().and(shape).map(|(s, radius)| {
            let x = ((s.x + shift.0) * scale) as f32;
            let y = ((s.y + shift.1) * scale) as f32;
            ([x, y, (s.w * scale) as f32, (s.h * scale) as f32], (radius * scale) as f32)
        });
        let key: LookKey = (
            made.id.clone(),
            cut.map(|(s, radius)| {
                [
                    (s[0] - area[0]).round() as i32,
                    (s[1] - area[1]).round() as i32,
                    s[2] as i32,
                    s[3] as i32,
                    radius as i32,
                ]
            }),
            (alpha.clamp(0.0, 1.0) * 1000.0).round() as u32,
        );
        let (tex, size) = (made.tex.clone(), made.size);
        let id = match self.looks.iter().find(|(o, k, _)| o == output && *k == key) {
            Some((_, _, id)) => id.clone(),
            None => {
                let id = Id::new();
                self.looks.retain(|(o, _, _)| o != output);
                self.looks.push((output.to_owned(), key, id.clone()));
                id
            }
        };
        let element = TextureRenderElement::from_static_texture(
            id,
            renderer.context_id(),
            at,
            tex,
            1,
            Transform::Normal,
            (alpha < 1.0).then_some(alpha.max(0.0)),
            Some(Rectangle::from_size((size.0 as f64, size.1 as f64).into())),
            Some(Size::<i32, Logical>::from(drawn)),
            None,
            Kind::Unspecified,
        );
        match (corners, cut) {
            (Some(program), Some((s, radius))) => Some(Element::Rotate(TextureShaderElement::new(
                element,
                program,
                vec![
                    Uniform::new("area", (area[0], area[1], area[2], area[3])),
                    Uniform::new("shape", (s[0], s[1], s[2], s[3])),
                    Uniform::new("radius", radius),
                ],
            ))),
            _ => Some(Element::Mirror(element)),
        }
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
