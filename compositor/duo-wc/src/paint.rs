//! Drawing what duo-wc's own Folio surfaces describe (the keyboard, the dock, the app drawer):
//! rounded boxes through the box shader ([`crate::fx::Gfx`]), text through
//! [`crate::glyphs`], and images (the apps' icons) from premultiplied BGRA pixels. Text and
//! image bitmaps are cached by what they show; a list of [`Item`]s becomes render elements,
//! front first.

use std::collections::HashMap;

use smithay::backend::allocator::Fourcc;
use smithay::backend::renderer::element::memory::{MemoryRenderBuffer, MemoryRenderBufferRenderElement};
use smithay::backend::renderer::element::Kind as ElementKind;
use smithay::backend::renderer::gles::GlesRenderer;
use smithay::utils::{Logical, Physical, Point, Rectangle, Size, Transform};

use crate::lineicons::Glyph;
use crate::look::Theme;
use crate::material::{Described, Skin};
use crate::overview::Rect;
use crate::render::Element;

/// A colour, 0..1.
pub type Rgb = [f32; 3];

/// Something to draw.
#[derive(Debug, Clone, PartialEq)]
pub enum Item {
    /// A rounded box; `edge`: a border of that width and colour; `skin`: what it is, which the
    /// theme makes its own ([`crate::material`]).
    Box { rect: Rect, radius: f64, fill: Rgb, alpha: f32, edge: Option<(f64, Rgb)>, skin: Skin },
    /// Text centred in `rect`, `size` px high.
    Text { rect: Rect, text: String, size: f64, colour: Rgb },
    /// An image given with [`Painter::set_image`], drawn into `rect`.
    Image { rect: Rect, key: String },
    /// Text from the left edge of `rect`, centred on its height, `size` px high.
    Label { rect: Rect, text: String, size: f64, colour: Rgb },
    /// A [`Item::Label`] in the theme's display type ([`crate::glyphs::display`]).
    Heading { rect: Rect, text: String, size: f64, colour: Rgb },
    /// Text in the theme's display type centred in `rect`.
    Title { rect: Rect, text: String, size: f64, colour: Rgb },
    /// A soft shadow under a box at `rect` with corners of `radius`, `soft` px wide.
    Shadow { rect: Rect, radius: f64, soft: f64, alpha: f32 },
}

impl Item {
    /// Where it is.
    pub fn rect_mut(&mut self) -> &mut Rect {
        match self {
            Item::Box { rect, .. }
            | Item::Text { rect, .. }
            | Item::Image { rect, .. }
            | Item::Label { rect, .. }
            | Item::Heading { rect, .. }
            | Item::Title { rect, .. }
            | Item::Shadow { rect, .. } => rect,
        }
    }

    /// Grown or shrunk to `s` of its size about `centre`.
    pub fn scale(&mut self, centre: (f64, f64), s: f64) {
        let r = self.rect_mut();
        *r = grown(*r, centre, s);
        match self {
            Item::Box { radius, edge, .. } => {
                *radius *= s;
                if let Some((w, _)) = edge {
                    *w *= s;
                }
            }
            Item::Text { size, .. }
            | Item::Label { size, .. }
            | Item::Heading { size, .. }
            | Item::Title { size, .. } => *size *= s,
            Item::Shadow { radius, soft, .. } => {
                *radius *= s;
                *soft *= s;
            }
            Item::Image { .. } => {}
        }
    }
}

/// `r` grown or shrunk to `s` of its size about `centre`.
pub fn grown(r: Rect, centre: (f64, f64), s: f64) -> Rect {
    Rect::new(centre.0 + (r.x - centre.0) * s, centre.1 + (r.y - centre.1) * s, r.w * s, r.h * s)
}

/// A label drawn: its text, its height (physical px), its colour, in the display type or not.
type TextKey = (String, u32, [u8; 3], bool);

/// The painter: the box shader and the caches.
#[derive(Default)]
pub struct Painter {
    gfx: crate::fx::Gfx,
    /// The type loaded: the theme's, its text and its display face.
    fonts: Option<(Theme, crate::glyphs::Type, crate::glyphs::Type)>,
    texts: HashMap<TextKey, (MemoryRenderBuffer, (i32, i32))>,
    images: HashMap<String, (MemoryRenderBuffer, (i32, i32))>,
}

/// The line icons a view asks for ([`crate::lineicons`]), `px` square, made once it is known which.
pub struct Wanted {
    px: u32,
    asked: std::cell::RefCell<Vec<(String, Glyph, [u8; 3])>>,
}

impl Wanted {
    /// Icons `size` logical px square at `scale`.
    pub fn new(size: f64, scale: f64) -> Self {
        Wanted { px: (size * scale).round().max(1.0) as u32, asked: Default::default() }
    }

    /// The key `g` in `colour` is drawn with.
    pub fn key(&self, g: Glyph, colour: Rgb) -> String {
        let rgb = colour.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8);
        let key = crate::lineicons::key(g, self.px, rgb);
        self.asked.borrow_mut().push((key.clone(), g, rgb));
        key
    }
}

impl Painter {
    /// Make the icons asked for that are not there yet.
    pub fn make(&mut self, wanted: Wanted) {
        let px = wanted.px;
        for (key, g, rgb) in wanted.asked.into_inner() {
            if !self.has_image(&key) {
                if let Some(pixels) = crate::lineicons::render(g, px, rgb) {
                    self.set_image(&key, &pixels, (px as i32, px as i32));
                }
            }
        }
    }

    /// Keep an image (premultiplied BGRA, `size` pixels) under `key`.
    pub fn set_image(&mut self, key: &str, pixels: &[u8], size: (i32, i32)) {
        if pixels.len() != size.0.max(0) as usize * size.1.max(0) as usize * 4 {
            return;
        }
        let buffer =
            MemoryRenderBuffer::from_slice(pixels, Fourcc::Argb8888, size, 1, Transform::Normal, None);
        self.images.insert(key.to_owned(), (buffer, size));
    }

    /// Whether an image is kept under `key`.
    pub fn has_image(&self, key: &str) -> bool {
        self.images.contains_key(key)
    }

    /// Forget every image (the icons' size or shape changed).
    pub fn forget_images(&mut self) {
        self.images.clear();
    }

    /// How many font faces are loaded (0 before the first text).
    pub fn faces(&self) -> usize {
        self.fonts.as_ref().map(|(_, text, _)| text.fonts.faces()).unwrap_or(0)
    }

    /// The render elements for `items` at `scale`, front first; text and images only inside
    /// `clip` when given (output-local logical px). `prefix` keeps the boxes' shader state
    /// apart per surface and output.
    pub fn elements(
        &mut self,
        renderer: &mut GlesRenderer,
        prefix: &str,
        items: &[Item],
        scale: f64,
        clip: Option<Rect>,
    ) -> Vec<Element> {
        self.elements_alpha(renderer, prefix, items, scale, clip, 1.0)
    }

    /// [`Painter::elements`], all of them shown at `alpha` (a drawer fading in).
    pub fn elements_alpha(
        &mut self,
        renderer: &mut GlesRenderer,
        prefix: &str,
        items: &[Item],
        scale: f64,
        clip: Option<Rect>,
        fade: f32,
    ) -> Vec<Element> {
        let fade = fade.clamp(0.0, 1.0);
        let (theme, ui) = (crate::look::theme(), crate::look::palette());
        let written = |i: &Item| {
            matches!(i, Item::Text { .. } | Item::Label { .. } | Item::Heading { .. } | Item::Title { .. })
        };
        if self.fonts.as_ref().is_none_or(|(t, ..)| *t != theme) && items.iter().any(written) {
            self.texts.clear();
            self.fonts = Some((theme, crate::glyphs::text(theme), crate::glyphs::display(theme)));
        }
        let mut out = Vec::new();
        for (n, item) in items.iter().enumerate() {
            match item {
                Item::Box { rect, radius, fill, alpha, edge, skin } => {
                    let (rect, radius, fill, edge, skin) = (*rect, *radius, *fill, *edge, *skin);
                    let alpha = *alpha * fade;
                    let mut made = crate::material::make(
                        theme,
                        &ui,
                        Described { skin, rect, radius, fill, alpha, edge },
                    );
                    made.face.edge = made.face.edge.map(|c| c * fade);
                    for (u, under) in made.under.into_iter().enumerate() {
                        // a list's rows end at its clip, and what they throw would not
                        if clip.is_some_and(|c| !c.contains_rect(under.rect)) {
                            continue;
                        }
                        out.push(self.gfx.rounded(renderer, &format!("{prefix}/{n}/{u}"), under, scale));
                    }
                    out.push(self.gfx.rounded(renderer, &format!("{prefix}/{n}"), made.face, scale));
                }
                Item::Shadow { rect, radius, soft, alpha } => {
                    let share = crate::material::shadow(theme);
                    if share <= 0.0 {
                        continue;
                    }
                    let radius = crate::look::round(theme, *radius);
                    let opacity = (*alpha * share).min(0.6) * fade;
                    let shadow = crate::fx::RoundedBox::shadow(*rect, radius, *soft, opacity);
                    out.push(self.gfx.rounded(renderer, &format!("{prefix}/{n}"), shadow, scale));
                }
                Item::Text { rect, text, size, colour }
                | Item::Label { rect, text, size, colour }
                | Item::Heading { rect, text, size, colour }
                | Item::Title { rect, text, size, colour } => {
                    let display = matches!(item, Item::Heading { .. } | Item::Title { .. });
                    let Some((_, body, large)) = self.fonts.as_ref() else {
                        continue;
                    };
                    let face = if display { large } else { body };
                    let px = (size * face.size * scale).round().max(1.0) as u32;
                    // a label from the rect's left edge, other text centred
                    let left = matches!(item, Item::Label { .. } | Item::Heading { .. });
                    // engraved, the light in its cut first: what is drawn later lies over it
                    let cut = crate::material::engraved(theme, *colour);
                    let passes = cut.into_iter().chain([(0.0, *colour, 1.0)]);
                    for (by, colour, share) in passes {
                        let c8 = colour.map(|c| (c * 255.0) as u8);
                        let key = (text.clone(), px, c8, display);
                        if !self.texts.contains_key(&key) {
                            if self.texts.len() > 800 {
                                self.texts.clear();
                            }
                            let Some((pixels, w, h)) = face.fonts.render(text, px as f32, colour) else {
                                continue;
                            };
                            let buffer = MemoryRenderBuffer::from_slice(
                                &pixels,
                                Fourcc::Argb8888,
                                (w, h),
                                1,
                                Transform::Normal,
                                None,
                            );
                            self.texts.insert(key.clone(), (buffer, (w, h)));
                        }
                        let Some((buffer, size_px)) = self.texts.get(&key) else {
                            continue;
                        };
                        let (cx, cy) = rect.center();
                        let x = if left { rect.x * scale } else { cx * scale - size_px.0 as f64 / 2.0 };
                        let y = cy * scale - size_px.1 as f64 / 2.0 + by * scale / 2.0;
                        let drawn = (x.round(), y.round(), size_px.0 as f64, size_px.1 as f64);
                        if let Some(e) = bitmap(renderer, buffer, *size_px, drawn, scale, clip, fade * share)
                        {
                            out.push(e);
                        }
                    }
                }
                Item::Image { rect, key } => {
                    let Some((buffer, size_px)) = self.images.get(key) else {
                        continue;
                    };
                    let drawn =
                        ((rect.x * scale).round(), (rect.y * scale).round(), rect.w * scale, rect.h * scale);
                    if let Some(e) = bitmap(renderer, buffer, *size_px, drawn, scale, clip, fade) {
                        out.push(e);
                    }
                }
            }
        }
        out.reverse(); // the renderer's order: front first
        out
    }
}

/// A bitmap of `size_px` drawn at `drawn` (physical x, y, w, h), only inside `clip`
/// (logical) when given, at `fade` (1: as it is).
fn bitmap(
    renderer: &mut GlesRenderer,
    buffer: &MemoryRenderBuffer,
    size_px: (i32, i32),
    drawn: (f64, f64, f64, f64),
    scale: f64,
    clip: Option<Rect>,
    fade: f32,
) -> Option<Element> {
    let (x, y, w, h) = drawn;
    let (mut x0, mut y0, mut x1, mut y1) = (x, y, x + w, y + h);
    if let Some(c) = clip {
        x0 = x0.max(c.x * scale);
        y0 = y0.max(c.y * scale);
        x1 = x1.min((c.x + c.w) * scale);
        y1 = y1.min((c.y + c.h) * scale);
    }
    if x1 - x0 < 0.5 || y1 - y0 < 0.5 || w <= 0.0 || h <= 0.0 {
        return None;
    }
    // the part of the buffer that shows, in its own pixels
    let (sx, sy) = (size_px.0 as f64 / w, size_px.1 as f64 / h);
    let src = Rectangle::<f64, Logical>::new(
        ((x0 - x).max(0.0) * sx, (y0 - y).max(0.0) * sy).into(),
        ((x1 - x0) * sx, (y1 - y0) * sy).into(),
    );
    let location: Point<f64, Physical> = (x0.round(), y0.round()).into();
    let size =
        Size::<i32, Logical>::from((((x1 - x0) / scale).round() as i32, ((y1 - y0) / scale).round() as i32));
    MemoryRenderBufferRenderElement::from_buffer(
        renderer,
        location,
        buffer,
        (fade < 1.0).then_some(fade),
        Some(src),
        Some(size),
        ElementKind::Unspecified,
    )
    .ok()
    .map(Element::Icon)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_item_grows_about_a_point_with_everything_it_has() {
        // the shade's sheet grows out of the clock: its corner there stays where it is
        let at = (100.0, 50.0);
        let mut b = Item::Box {
            rect: Rect::new(60.0, 50.0, 40.0, 20.0),
            radius: 8.0,
            fill: [0.0; 3],
            alpha: 1.0,
            edge: Some((2.0, [0.0; 3])),
            skin: Skin::Plain,
        };
        b.scale(at, 0.5);
        let Item::Box { rect, radius, edge, .. } = b else { unreachable!() };
        assert_eq!(rect, Rect::new(80.0, 50.0, 20.0, 10.0));
        assert_eq!((radius, edge.unwrap().0), (4.0, 1.0));
        let mut h = Item::Heading {
            rect: Rect::new(100.0, 50.0, 10.0, 10.0),
            text: "Sunday".into(),
            size: 24.0,
            colour: [0.0; 3],
        };
        h.scale(at, 0.5);
        assert!(matches!(h, Item::Heading { size, .. } if size == 12.0));
        let mut s =
            Item::Shadow { rect: Rect::new(0.0, 0.0, 10.0, 10.0), radius: 8.0, soft: 20.0, alpha: 0.2 };
        s.scale(at, 0.5);
        assert!(matches!(s, Item::Shadow { radius, soft, .. } if (radius, soft) == (4.0, 10.0)));
    }
}
