//! Text, for Folio's on-screen keyboard ([`crate::fkstate`]): a line of text
//! rasterised with the phone's own TrueType fonts (fontdue, pure Rust) into
//! a premultiplied ARGB8888 picture, at the panel's physical pixel size.
//! Inter (Folio's face since design E, 2026-12-12; Manrope before it, kept
//! as the next choice) first; a character it has not got (⇧ ⌫ ⏎ ⌄ ⋯ ✕ ✥)
//! from DejaVu Sans. Without the fonts there is no text, and nothing else is
//! lost (the keys still type).

use std::sync::{Arc, Mutex};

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

/// What was read for each path, kept: whoever asks first reads it, the others wait for it.
struct Kept<T> {
    all: Mutex<Vec<(String, Option<Arc<T>>)>>,
}

impl<T> Kept<T> {
    const fn new() -> Kept<T> {
        Kept { all: Mutex::new(Vec::new()) }
    }

    fn get(&self, path: &str, read: impl FnOnce(&str) -> Option<T>) -> Option<Arc<T>> {
        let mut all = self.all.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, face)) = all.iter().find(|(p, _)| p == path) {
            return face.clone();
        }
        let face = read(path).map(Arc::new);
        all.push((path.to_owned(), face.clone()));
        face
    }
}

static READ: Kept<Font> = Kept::new();

fn read(path: &str) -> Option<Font> {
    Font::from_bytes(std::fs::read(path).ok()?, FontSettings::default()).ok()
}

/// Read every face off the main thread as duo-wc starts: each took up to 90 ms at the first text
/// that wanted it, in the middle of a drawer or of multitasking coming in.
pub fn read_ahead() {
    let _ = std::thread::Builder::new().name("duo-wc-fonts".into()).spawn(|| {
        let started = std::time::Instant::now();
        Fonts::load(&FACES);
        Fonts::load(&SERIF);
        tracing::info!(ms = started.elapsed().as_millis() as u64, "the fonts are ready");
    });
}

/// The fonts that could be read.
pub struct Fonts {
    faces: Vec<Arc<Font>>,
}

impl Fonts {
    /// The faces in `paths` that read (none: no text).
    pub fn load(paths: &[&str]) -> Fonts {
        Fonts { faces: paths.iter().filter_map(|p| READ.get(p, read)).collect() }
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
        self.faces.iter().find(|f| f.lookup_glyph_index(c) != 0).or(self.faces.first()).map(|f| &**f)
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
    fn a_face_is_read_once_for_everyone() {
        // a face takes up to 90 ms to read on the phone, and Folio's taskbar, keyboard and shade
        // each read their own, at the first text they drew
        let kept = Kept::new();
        let reads = std::cell::Cell::new(0);
        let read = |there: bool| {
            reads.set(reads.get() + 1);
            there.then(|| "a face".to_owned())
        };
        let a = kept.get("inter", |_| read(true)).unwrap();
        let b = kept.get("inter", |_| read(true)).unwrap();
        assert!(Arc::ptr_eq(&a, &b));
        assert_eq!(reads.get(), 1);
        // one that is not there is not looked for again at every text
        assert!(kept.get("manrope", |_| read(false)).is_none());
        assert!(kept.get("manrope", |_| read(false)).is_none());
        assert_eq!(reads.get(), 2);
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
