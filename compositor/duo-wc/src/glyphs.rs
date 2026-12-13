//! Text, for Folio's on-screen keyboard ([`crate::fkstate`]): a line of text
//! rasterised with the phone's own TrueType fonts (fontdue, pure Rust) into
//! a premultiplied ARGB8888 picture, at the panel's physical pixel size.
//! Inter (Folio's face since design E, 2026-12-12; Manrope before it, kept
//! as the next choice) first; a character it has not got (⇧ ⌫ ⏎ ⌄ ⋯ ✕ ✥)
//! from DejaVu Sans. Without the fonts there is no text, and nothing else is
//! lost (the keys still type).

use fontdue::{Font, FontSettings};

/// The faces, in order of preference (Debian's fonts-inter, fonts-manrope,
/// fonts-dejavu-core); one that is not there is left out.
pub const FACES: [&str; 3] = [
    "/usr/share/fonts/opentype/inter/Inter-Medium.otf",
    "/usr/share/fonts/truetype/manrope/Manrope-Medium.ttf",
    "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
];

/// The display serif (the date on the shade's sheet, as Folio's screens set theirs), then
/// [`FACES`] for what it lacks (Debian's fonts-ebgaramond).
pub const SERIF: [&str; 3] = [
    "/usr/share/fonts/opentype/ebgaramond/EBGaramond12-Regular.otf",
    "/usr/share/fonts/opentype/inter/Inter-Medium.otf",
    "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
];

/// The fonts that could be read.
pub struct Fonts {
    faces: Vec<Font>,
}

impl Fonts {
    /// The faces in `paths` that read (none: no text).
    pub fn load(paths: &[&str]) -> Fonts {
        let faces = paths
            .iter()
            .filter_map(|p| std::fs::read(p).ok())
            .filter_map(|bytes| Font::from_bytes(bytes, FontSettings::default()).ok())
            .collect();
        Fonts { faces }
    }

    /// How many faces could be read.
    pub fn faces(&self) -> usize {
        self.faces.len()
    }

    /// Whether there is any face.
    #[cfg(test)]
    pub fn any(&self) -> bool {
        !self.faces.is_empty()
    }

    fn face_for(&self, c: char) -> Option<&Font> {
        self.faces.iter().find(|f| f.lookup_glyph_index(c) != 0).or(self.faces.first())
    }

    /// `text` in `colour` (straight RGB), `px` physical pixels high: its
    /// pixels (B, G, R, A premultiplied, as Wayland's ARGB8888 lies in
    /// memory) and its size. None for no text or no fonts.
    pub fn render(&self, text: &str, px: f32, colour: [f32; 3]) -> Option<(Vec<u8>, i32, i32)> {
        let main = self.faces.first()?;
        let line = main.horizontal_line_metrics(px)?;
        let (ascent, descent) = (line.ascent, line.descent);
        let mut pen = 0.0f32;
        let mut glyphs = Vec::new();
        for c in text.chars() {
            let face = self.face_for(c)?;
            let (m, bitmap) = face.rasterize(c, px);
            glyphs.push((pen, m, bitmap));
            pen += m.advance_width;
        }
        let w = pen.ceil() as i32 + 2;
        let h = (ascent - descent).ceil() as i32 + 2;
        if w <= 2 || h <= 2 {
            return None;
        }
        let mut out = vec![0u8; (w * h * 4) as usize];
        let baseline = 1.0 + ascent;
        let [r, g, b] = colour;
        for (x0, m, bitmap) in glyphs {
            let gx = (x0 + m.xmin as f32 + 1.0).round() as i32;
            let gy = (baseline - m.height as f32 - m.ymin as f32).round() as i32;
            for row in 0..m.height as i32 {
                for col in 0..m.width as i32 {
                    let (x, y) = (gx + col, gy + row);
                    if x < 0 || y < 0 || x >= w || y >= h {
                        continue;
                    }
                    let cover = bitmap[(row * m.width as i32 + col) as usize] as f32 / 255.0;
                    if cover <= 0.0 {
                        continue;
                    }
                    let i = ((y * w + x) * 4) as usize;
                    let a = (out[i + 3] as f32 / 255.0).max(cover);
                    out[i] = (b * a * 255.0).round() as u8;
                    out[i + 1] = (g * a * 255.0).round() as u8;
                    out[i + 2] = (r * a * 255.0).round() as u8;
                    out[i + 3] = (a * 255.0).round() as u8;
                }
            }
        }
        Some((out, w, h))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A font of the build machine, where there is one (the tests of the
    /// layout do not depend on it).
    fn some_font() -> Option<Fonts> {
        let found =
            ["/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", "/usr/share/fonts/TTF/DejaVuSans.ttf"]
                .into_iter()
                .find(|p| std::path::Path::new(p).exists())?;
        Some(Fonts::load(&[found]))
    }

    #[test]
    fn no_fonts_no_text() {
        let none = Fonts::load(&["/nonexistent.ttf"]);
        assert!(!none.any());
        assert!(none.render("q", 20.0, [1.0, 1.0, 1.0]).is_none());
    }

    #[test]
    fn a_letter_is_drawn_premultiplied() {
        let Some(fonts) = some_font() else {
            return;
        };
        let (px, w, h) = fonts.render("Wq", 30.0, [1.0, 0.0, 0.0]).unwrap();
        assert!(w > 20 && h >= 30);
        let opaque = px.chunks(4).filter(|p| p[3] == 255).count();
        assert!(opaque > 20, "ink drawn");
        assert!(px.chunks(4).all(|p| p[0] == 0 && p[1] == 0 && p[2] <= p[3]), "red, premultiplied");
    }
}
