//! What the compositor draws itself besides the overview: rounded,
//! see-through rectangles (the snap preview of a carried window, the shadow
//! under it), the back arrow at a side edge, and the windows' own pictures
//! where an animation puts them (a window flying to where it was dropped,
//! opening, going home).
//!
//! The rounded rectangles are one small GLES pixel shader (a signed distance
//! to a rounded box: fill, border, soft edge for shadows), compiled once on
//! the first frame that needs it. If it does not compile, plain rectangles
//! are drawn instead (nothing is lost but the corners).

use std::collections::HashMap;

use smithay::backend::allocator::Fourcc;
use smithay::backend::renderer::element::memory::{MemoryRenderBuffer, MemoryRenderBufferRenderElement};
use smithay::backend::renderer::element::solid::SolidColorRenderElement;
use smithay::backend::renderer::element::surface::WaylandSurfaceRenderElement;
use smithay::backend::renderer::element::utils::{CropRenderElement, RescaleRenderElement};
use smithay::backend::renderer::element::{AsRenderElements, Id, Kind};
use smithay::backend::renderer::gles::element::PixelShaderElement;
use smithay::backend::renderer::gles::{GlesPixelProgram, GlesRenderer, Uniform, UniformName, UniformType};
use smithay::backend::renderer::utils::CommitCounter;
use smithay::desktop::Window;
use smithay::utils::{Logical, Physical, Point, Rectangle, Scale, Size, Transform};
use tracing::warn;

use crate::icons::Icon;
use crate::overview::{Dir, Rect};
use crate::render::Element;

/// The one accent colour (Adwaita's blue 3, #3584e4: the apps' accent too),
/// straight RGB; use [`premul`] for a see-through one.
pub const ACCENT: [f32; 4] = [0.208, 0.518, 0.894, 1.0];

/// A colour at `alpha`, premultiplied (what the renderer blends with).
pub fn premul(c: [f32; 4], alpha: f32) -> [f32; 4] {
    [c[0] * alpha, c[1] * alpha, c[2] * alpha, alpha]
}

/// The rounded box shader. `size` and `alpha` come from the renderer: `size` is the element's
/// area in LOGICAL px (smithay's PixelShaderElement hands its logical area over unscaled), so
/// `scale` (ours) turns it into physical px, the unit of `radius`, `border` and `soft` (and of
/// the one-pixel edge smoothing). Until 2026-11-21 the shader took `size` for physical px: every
/// radius, border and shadow came out `scale` times too large (2.5 x on the phone).
///
/// Its light ([`crate::material::Finish`]), in the order it is laid on: `shade` from the top to
/// the bottom, a band of `gloss` over the upper half, `grain` (a weave or a paper's), and the
/// rims: what lies outside the box moved away from the light is the rim towards it (`hi`), and
/// the other way round (`lo`), so they follow the corners. `rim` is their width in physical px,
/// `lean` where the light comes from, `melts` how they end.
const ROUNDED_SRC: &str = r#"
#ifdef GL_FRAGMENT_PRECISION_HIGH
precision highp float;
#else
precision mediump float;
#endif
varying vec2 v_coords;
uniform vec2 size;
uniform float alpha;
uniform vec4 fill;
uniform vec4 edge;
uniform float radius;
uniform float border;
uniform float soft;
uniform float invert;
uniform float scale;
uniform vec2 shade;
uniform float gloss;
uniform float grain;
uniform vec4 hi;
uniform vec4 lo;
uniform float rim;
uniform vec2 lean;
uniform float melts;
uniform float steps;
#if defined(DEBUG_FLAGS)
uniform float tint;
#endif

float box(vec2 p, vec2 b, float r) {
    vec2 q = abs(p) - b + vec2(r);
    return min(max(q.x, q.y), 0.0) + length(max(q, 0.0)) - r;
}

float hash(vec2 p) {
    return fract(sin(dot(p, vec2(12.9898, 78.233))) * 43758.5453);
}

// How much of the rim on the side `by` points away from is at `p`.
float side(vec2 p, vec2 by, vec2 b, float r) {
    float d = box(p - by * rim, b, r);
    if (melts > 0.5) {
        return smoothstep(-rim, rim, d);
    }
    float whole = clamp(d + 0.5, 0.0, 1.0);
    if (steps > 0.5) {
        return 0.45 * whole + 0.55 * clamp(box(p - by * rim * 0.5, b, r) + 0.5, 0.0, 1.0);
    }
    return whole;
}

vec4 lit(vec4 c, vec2 p, vec2 px, vec2 b, float r) {
    float add = mix(shade.x, shade.y, v_coords.y);
    add += gloss * (1.0 - smoothstep(0.48, 0.52, v_coords.y)) * (1.0 - 0.6 * v_coords.y);
    if (grain > 0.0) {
        // linen: threads both ways, each a px wide and a few long
        vec2 at = floor(v_coords * px / max(scale * 0.5, 1.0));
        add += grain * (hash(vec2(floor(at.x / 9.0), at.y)) + hash(vec2(at.x, floor(at.y / 9.0) + 7.0)) - 1.0);
    } else if (grain < 0.0) {
        vec2 at = floor(v_coords * px / max(scale * 0.5, 1.0));
        add -= grain * (hash(at) + hash(floor(at / 3.0) + 5.0) - 1.0);
    }
    c.rgb = clamp(c.rgb + vec3(add * c.a), 0.0, c.a);
    if (rim > 0.0) {
        c.rgb = mix(c.rgb, hi.rgb * c.a, hi.a * side(p, lean, b, r));
        c.rgb = mix(c.rgb, lo.rgb * c.a, lo.a * side(p, -lean, b, r));
    }
    return c;
}

void main() {
    vec2 px = size * (scale > 0.0 ? scale : 1.0);
    vec2 p = v_coords * px - px * 0.5;
    float r = min(radius, min(px.x, px.y) * 0.5 - soft);
    float d = box(p, px * 0.5 - vec2(soft), max(r, 0.0));
    float cover = soft > 0.5 ? 1.0 - smoothstep(-soft, soft, d) : clamp(0.5 - d, 0.0, 1.0);
    if (invert > 0.5) {
        // Only outside the rounded box (corner masks).
        gl_FragColor = fill * (1.0 - cover) * alpha;
        return;
    }
    vec4 f = fill;
    if (soft <= 0.5) {
        // the light falls inside the border
        f = lit(fill, p, px, px * 0.5 - vec2(border), max(r - border, 0.0));
    }
    float inner = clamp(0.5 - (d + border), 0.0, 1.0);
    vec4 c = border > 0.0 ? mix(edge, f, inner) : f;
    gl_FragColor = c * cover * alpha;
}
"#;

/// A rounded box to draw (output-local logical px).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoundedBox {
    /// Where.
    pub rect: Rect,
    /// Corner radius (logical px).
    pub radius: f64,
    /// Fill, premultiplied.
    pub fill: [f32; 4],
    /// Border colour, premultiplied, and its width (logical px; 0 = none).
    pub edge: [f32; 4],
    /// Border width.
    pub border: f64,
    /// A soft edge this wide (logical px): a shadow. 0 = crisp.
    pub soft: f64,
    /// Fill only OUTSIDE the rounded box, inside its rectangle (a corner
    /// mask in a background colour, rounding what is under it).
    pub invert: bool,
    /// The light on it ([`crate::material`]).
    pub finish: crate::material::Finish,
}

impl RoundedBox {
    /// A soft shadow around `rect` (grown by `soft`).
    pub fn shadow(rect: Rect, radius: f64, soft: f64, opacity: f32) -> Self {
        RoundedBox {
            rect: Rect::new(
                rect.x - soft,
                rect.y - soft + soft * 0.35,
                rect.w + 2.0 * soft,
                rect.h + 2.0 * soft,
            ),
            radius: radius + soft,
            fill: [0.0, 0.0, 0.0, opacity],
            edge: [0.0; 4],
            border: 0.0,
            soft,
            invert: false,
            finish: Default::default(),
        }
    }
}

/// The rounded-box shader, kept with the renderer it was compiled for (25 ms on the phone, and
/// the first card, the first drawer and the first shade each waited for their own); None: it did
/// not compile.
#[derive(Clone)]
struct Rounded(Option<GlesPixelProgram>);

/// The rounded-box shader, compiled at the first call (as the renderer starts: crate::backend).
pub fn rounded_program(renderer: &mut GlesRenderer) -> Option<GlesPixelProgram> {
    if let Some(Rounded(program)) = renderer.egl_context().user_data().get::<Rounded>() {
        return program.clone();
    }
    let program = renderer
        .compile_custom_pixel_shader(
            ROUNDED_SRC,
            &[
                UniformName::new("fill", UniformType::_4f),
                UniformName::new("edge", UniformType::_4f),
                UniformName::new("radius", UniformType::_1f),
                UniformName::new("border", UniformType::_1f),
                UniformName::new("soft", UniformType::_1f),
                UniformName::new("invert", UniformType::_1f),
                UniformName::new("scale", UniformType::_1f),
                UniformName::new("shade", UniformType::_2f),
                UniformName::new("gloss", UniformType::_1f),
                UniformName::new("grain", UniformType::_1f),
                UniformName::new("hi", UniformType::_4f),
                UniformName::new("lo", UniformType::_4f),
                UniformName::new("rim", UniformType::_1f),
                UniformName::new("lean", UniformType::_2f),
                UniformName::new("melts", UniformType::_1f),
                UniformName::new("steps", UniformType::_1f),
            ],
        )
        .inspect_err(|err| {
            warn!(?err, "the rounded-box shader did not compile: plain rectangles instead");
        })
        .ok();
    renderer.egl_context().user_data().insert_if_missing(|| Rounded(program.clone()));
    program
}

/// What the effects draw with, kept across frames.
#[derive(Default)]
pub struct Gfx {
    /// Elements by name, reused while what they show stays the same (so
    /// damage tracking sees nothing new).
    boxes: HashMap<String, (RoundedBox, PixelShaderElement)>,
    solids: HashMap<String, Id>,
    icons: HashMap<(Icon, i32), MemoryRenderBuffer>,
}

fn phys(r: Rect, scale: f64) -> Rectangle<i32, Physical> {
    let x0 = (r.x * scale).round() as i32;
    let y0 = (r.y * scale).round() as i32;
    let x1 = ((r.x + r.w) * scale).round() as i32;
    let y1 = ((r.y + r.h) * scale).round() as i32;
    Rectangle::new((x0, y0).into(), (x1 - x0, y1 - y0).into())
}

impl Gfx {
    /// A rounded box (the key keeps one element per thing drawn).
    pub fn rounded(&mut self, renderer: &mut GlesRenderer, key: &str, b: RoundedBox, scale: f64) -> Element {
        let Some(program) = rounded_program(renderer) else {
            let id = self.solids.entry(key.to_owned()).or_insert_with(Id::new).clone();
            return Element::Solid(SolidColorRenderElement::new(
                id,
                phys(b.rect, scale),
                CommitCounter::default(),
                b.fill,
                Kind::Unspecified,
            ));
        };
        let area: Rectangle<i32, Logical> = Rectangle::new(
            (b.rect.x.round() as i32, b.rect.y.round() as i32).into(),
            (b.rect.w.round().max(1.0) as i32, b.rect.h.round().max(1.0) as i32).into(),
        );
        let light = b.finish;
        let flag = |on: bool| if on { 1.0f32 } else { 0.0 };
        let uniforms = || {
            vec![
                Uniform::new("fill", (b.fill[0], b.fill[1], b.fill[2], b.fill[3])),
                Uniform::new("edge", (b.edge[0], b.edge[1], b.edge[2], b.edge[3])),
                Uniform::new("radius", (b.radius * scale) as f32),
                Uniform::new("border", (b.border * scale) as f32),
                Uniform::new("soft", (b.soft * scale) as f32),
                Uniform::new("invert", flag(b.invert)),
                Uniform::new("scale", scale as f32),
                Uniform::new("shade", (light.shade[0], light.shade[1])),
                Uniform::new("gloss", light.gloss),
                Uniform::new("grain", light.grain),
                Uniform::new("hi", (light.hi[0], light.hi[1], light.hi[2], light.hi[3])),
                Uniform::new("lo", (light.lo[0], light.lo[1], light.lo[2], light.lo[3])),
                Uniform::new("rim", (light.rim * scale) as f32),
                Uniform::new("lean", (flag(light.slanted), 1.0f32)),
                Uniform::new("melts", flag(light.melts)),
                Uniform::new("steps", flag(light.steps)),
            ]
        };
        match self.boxes.get_mut(key) {
            Some((last, element)) => {
                if *last != b {
                    element.resize(area, None);
                    element.update_uniforms(uniforms());
                    *last = b;
                }
                Element::Shader(element.clone())
            }
            None => {
                let element =
                    PixelShaderElement::new(program, area, None, 1.0, uniforms(), Kind::Unspecified);
                self.boxes.insert(key.to_owned(), (b, element.clone()));
                Element::Shader(element)
            }
        }
    }

    /// One of the compositor's round icons at `rect` (output-local logical).
    pub fn icon(
        &mut self,
        renderer: &mut GlesRenderer,
        icon: Icon,
        rect: Rect,
        scale: f64,
        alpha: f32,
    ) -> Option<Element> {
        let px = (rect.w * scale).round().max(1.0) as i32;
        let buffer = self.icons.entry((icon, px)).or_insert_with(|| {
            let pixels = crate::icons::draw(icon, px as usize);
            MemoryRenderBuffer::from_slice(&pixels, Fourcc::Argb8888, (px, px), 1, Transform::Normal, None)
        });
        let location: Point<f64, Physical> = (rect.x * scale, rect.y * scale).into();
        MemoryRenderBufferRenderElement::from_buffer(
            renderer,
            location.to_i32_round::<i32>().to_f64(),
            buffer,
            Some(alpha),
            Some(Rectangle::from_size((px as f64, px as f64).into())),
            Some(Size::from((rect.w.round() as i32, rect.h.round() as i32))),
            Kind::Unspecified,
        )
        .ok()
        .map(Element::Icon)
    }

    /// Forget the elements of things no longer drawn (keys starting with
    /// `prefix`).
    pub fn forget(&mut self, prefix: &str) {
        self.boxes.retain(|k, _| !k.starts_with(prefix));
        self.solids.retain(|k, _| !k.starts_with(prefix));
    }
}

/// A window's own surfaces (popups too) scaled into `rect` (output-local
/// logical) and cut to it, at `alpha`.
pub fn window_in(
    renderer: &mut GlesRenderer,
    window: &Window,
    rect: Rect,
    scale: f64,
    alpha: f32,
) -> Vec<Element> {
    let geometry = window.geometry();
    if geometry.size.w <= 0 || geometry.size.h <= 0 || rect.w < 1.0 || rect.h < 1.0 {
        return Vec::new();
    }
    let target = phys(rect, scale);
    let origin = target.loc;
    let location = origin - geometry.loc.to_physical_precise_round(scale);
    let sx = rect.w / geometry.size.w as f64;
    let sy = rect.h / geometry.size.h as f64;
    let surfaces: Vec<WaylandSurfaceRenderElement<GlesRenderer>> =
        AsRenderElements::<GlesRenderer>::render_elements(
            window,
            renderer,
            location,
            Scale::from(scale),
            alpha,
        );
    surfaces
        .into_iter()
        .filter_map(|surface| {
            let scaled = RescaleRenderElement::from_element(surface, origin, Scale { x: sx, y: sy });
            CropRenderElement::from_element(scaled, scale, target).map(Element::Thumb)
        })
        .collect()
}

/// The back arrow at a side edge while a swipe from it goes on.
#[derive(Debug, Clone, PartialEq)]
pub struct BackArrow {
    /// The panel.
    pub output: String,
    /// Which side (Left: from the left edge).
    pub from_left: bool,
    /// The finger's height on the panel (output-local logical y).
    pub y: f64,
    /// How far the swipe has come.
    pub travel: f64,
    /// Far enough: letting go goes back.
    pub armed: bool,
}

/// The size of the back arrow's disc.
const BACK_DISC: f64 = 44.0;

/// The back arrow's disc (output-local logical): it comes out of the edge
/// with the finger, at most a disc and a half in.
pub fn back_arrow_rect(arrow: &BackArrow, panel_w: f64) -> Rect {
    let reach = (arrow.travel * 0.45).min(BACK_DISC * 1.6);
    let size = BACK_DISC * (0.7 + 0.3 * (arrow.travel / crate::gesture::BACK_TRIGGER).min(1.0));
    let x = if arrow.from_left { reach - size * 0.5 } else { panel_w - reach - size * 0.5 };
    let x = x.clamp(2.0, (panel_w - size - 2.0).max(2.0));
    Rect::new(x, arrow.y - size / 2.0, size, size)
}

/// How the places a carried window can go are drawn: the span pad (faint,
/// brighter while it is the target) and the preview of where the window
/// would land. Alphas are the accent's.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ZoneStyle {
    /// The span pad's corner radius and edge width (logical px).
    pub radius: f64,
    pub border: f64,
    /// The span pad's fill and edge, waiting and targeted.
    pub fill: f32,
    pub fill_hot: f32,
    pub edge: f32,
    pub edge_hot: f32,
    /// The landing preview's corner radius, edge width, fill and edge.
    pub preview_radius: f64,
    pub preview_border: f64,
    pub preview_fill: f32,
    pub preview_edge: f32,
    /// At rest a neutral frosted panel (white) rather than the accent; the
    /// landing preview's hairline white too (Windows 11's snap zones).
    pub neutral: bool,
    /// A soft accent glow under a targeted pad (its opacity; 0: none).
    pub glow: f32,
    /// A soft shadow under the landing preview (its opacity; 0: none).
    pub preview_shadow: f32,
}

/// White, straight (the frosted panels' wash and hairlines).
pub const WHITE: [f32; 4] = [1.0, 1.0, 1.0, 1.0];

/// The classic shell's zones: rounded, a firm edge.
pub const ZONE_CLASSIC: ZoneStyle = ZoneStyle {
    radius: 14.0,
    border: 2.0,
    fill: 0.12,
    fill_hot: 0.30,
    edge: 0.55,
    edge_hot: 0.95,
    preview_radius: 18.0,
    preview_border: 2.5,
    preview_fill: 0.22,
    preview_edge: 0.85,
    neutral: false,
    glow: 0.0,
    preview_shadow: 0.0,
};

/// Folio's, after Windows 11's snap zones (Fluent): a quiet frosted panel at
/// rest (a white wash, a lighter hairline, 8 px corners) that lifts in the
/// accent with a soft glow when a window is over it; the landing preview an
/// accent-tinted panel with a white hairline on a soft shadow.
pub const ZONE_FOLIO: ZoneStyle = ZoneStyle {
    radius: 8.0,
    border: 1.0,
    fill: 0.08,
    fill_hot: 0.26,
    edge: 0.22,
    edge_hot: 0.90,
    preview_radius: 8.0,
    preview_border: 1.0,
    preview_fill: 0.18,
    preview_edge: 0.32,
    neutral: true,
    glow: 0.28,
    preview_shadow: 0.35,
};

/// The span pad's look (`style`, in `accent`) on one panel: the pad (`pad`, this panel's frame; it reaches
/// over the hinge, so only its part on the panel shows) with the two-panels
/// icon in the middle of that part. Front to back. `key` names the elements
/// (one set per panel and per user: the carry, the overview).
pub fn span_pad_elements(
    renderer: &mut GlesRenderer,
    gfx: &mut Gfx,
    key: &str,
    (pad, hot): (Rect, bool),
    panel: (f64, f64),
    scale: f64,
    (style, accent): (ZoneStyle, [f32; 4]),
) -> Vec<Element> {
    let mut out = Vec::new();
    let Some(part) = pad.intersect(Rect::new(0.0, 0.0, panel.0, panel.1)) else {
        return out;
    };
    let side = (part.w.min(part.h) - 8.0).clamp(0.0, 36.0);
    if side >= 12.0 {
        let (cx, cy) = part.center();
        let icon = Rect::new(cx - side / 2.0, cy - side / 2.0, side, side);
        if let Some(e) = gfx.icon(renderer, Icon::Span, icon, scale, if hot { 1.0 } else { 0.8 }) {
            out.push(e);
        }
    }
    // at rest a neutral frosted panel (Folio), targeted the accent
    let rest = if style.neutral { WHITE } else { accent };
    out.push(gfx.rounded(
        renderer,
        &format!("{key}/pad"),
        RoundedBox {
            rect: pad.inset(2.0),
            radius: style.radius,
            fill: if hot { premul(accent, style.fill_hot) } else { premul(rest, style.fill) },
            edge: if hot { premul(accent, style.edge_hot) } else { premul(rest, style.edge) },
            border: style.border,
            soft: 0.0,
            invert: false,
            finish: Default::default(),
        },
        scale,
    ));
    if hot && style.glow > 0.0 {
        // the soft accent glow under it (behind)
        let glow = pad.inset(2.0);
        out.push(gfx.rounded(
            renderer,
            &format!("{key}/glow"),
            RoundedBox {
                rect: Rect::new(glow.x - 10.0, glow.y - 10.0, glow.w + 20.0, glow.h + 20.0),
                radius: style.radius + 10.0,
                fill: premul(accent, style.glow),
                edge: [0.0; 4],
                border: 0.0,
                soft: 10.0,
                invert: false,
                finish: Default::default(),
            },
            scale,
        ));
    }
    out
}

/// The elements of the back arrow (front to back).
pub fn back_arrow_elements(
    renderer: &mut GlesRenderer,
    gfx: &mut Gfx,
    arrow: &BackArrow,
    panel_w: f64,
    scale: f64,
) -> Vec<Element> {
    let r = back_arrow_rect(arrow, panel_w);
    let mut out = Vec::new();
    let alpha = (arrow.travel / crate::gesture::BACK_TRIGGER).clamp(0.35, 1.0) as f32;
    if let Some(e) = gfx.icon(renderer, Icon::Arrow(Dir::Left), r, scale, alpha) {
        out.push(e);
    }
    let ring = Rect::new(r.x - 3.0, r.y - 3.0, r.w + 6.0, r.h + 6.0);
    let fill = if arrow.armed { premul(crate::look::accent(), 1.0) } else { [0.0, 0.0, 0.0, 0.0] };
    out.push(gfx.rounded(
        renderer,
        &format!("{}/back", arrow.output),
        RoundedBox {
            rect: ring,
            radius: crate::look::corner(),
            fill,
            edge: premul([1.0, 1.0, 1.0, 1.0], 0.25 * alpha),
            border: if arrow.armed { 0.0 } else { 1.5 },
            soft: 0.0,
            invert: false,
            finish: Default::default(),
        },
        scale,
    ));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn premultiplied_colours() {
        assert_eq!(premul([1.0, 0.5, 0.0, 1.0], 0.5), [0.5, 0.25, 0.0, 0.5]);
    }

    #[test]
    fn the_back_arrow_comes_out_with_the_finger_and_stays_on_the_panel() {
        let mut a =
            BackArrow { output: "DSI-1".into(), from_left: true, y: 300.0, travel: 10.0, armed: false };
        let near = back_arrow_rect(&a, 538.0);
        a.travel = 120.0;
        let far = back_arrow_rect(&a, 538.0);
        assert!(far.x > near.x && far.w > near.w);
        assert!(far.x + far.w < 538.0 / 2.0);
        assert!(near.x >= 2.0);
        a.from_left = false;
        let right = back_arrow_rect(&a, 538.0);
        assert!(right.x > 538.0 / 2.0 && right.x + right.w <= 536.0);
        assert!((right.y + right.h / 2.0 - 300.0).abs() < 1e-9);
        // A long way in: it stops.
        a.travel = 900.0;
        assert_eq!(
            back_arrow_rect(&a, 538.0).x,
            back_arrow_rect(&BackArrow { travel: 400.0, ..a.clone() }, 538.0).x
        );
    }

    #[test]
    fn a_shadow_grows_around_its_box() {
        let s = RoundedBox::shadow(Rect::new(10.0, 10.0, 100.0, 50.0), 12.0, 8.0, 0.4);
        assert!(s.rect.x < 10.0 && s.rect.w > 100.0 && s.soft == 8.0);
        assert_eq!(s.fill[3], 0.4);
    }
}
