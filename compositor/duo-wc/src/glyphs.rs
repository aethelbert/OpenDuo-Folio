//! Text, for Folio's on-screen keyboard ([`crate::fkstate`]): a line of text
//! rasterised with the phone's own TrueType fonts (fontdue, pure Rust) into
//! a premultiplied ARGB8888 picture, at the panel's physical pixel size.
//! The theme's face first ([`text`], [`display`]); a character it has not
//! got (⇧ ⌫ ⏎ ⌄ ⋯ ✕ ✥) from Inter or DejaVu Sans. Without the fonts there is no text, and nothing else is
//! lost (the keys still type).

use std::sync::{Arc, Mutex};

use fontdue::{Font, FontSettings};

use crate::look::Theme;

/// The files of a theme's text (its first), then what has the characters it lacks: Inter, and
/// DejaVu Sans for the keyboard's signs.
fn text_files(theme: Theme) -> [&'static str; 3] {
    [
        match theme {
            // The font of the original is not free to ship: Open Sans, by the same designer, is
            // the nearest there is in Debian
            Theme::Affluent | Theme::Metronome => OPEN_SANS,
            Theme::Skeuomorphic => "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
            Theme::Neumorphic => "/usr/share/fonts/truetype/manrope/Manrope-Medium.ttf",
            Theme::Currier => INTER,
            Theme::Classic => "/usr/share/fonts/truetype/dejavu/DejaVuSansCondensed.ttf",
            Theme::Ink => "/usr/share/fonts/truetype/jetbrains-mono/JetBrainsMono-Medium.ttf",
        },
        INTER,
        DEJAVU,
    ]
}

/// The files of a theme's display type (the date, "No open apps"): the text's family, heavier or
/// lighter; only the Currier booklet has a book face for it (the owner, 2026-12-13, of the serif
/// everywhere: "nice, but a bit jarring").
fn display_files(theme: Theme) -> [&'static str; 3] {
    [
        match theme {
            Theme::Affluent => "/usr/share/fonts/truetype/open-sans/OpenSans-Semibold.ttf",
            Theme::Skeuomorphic => "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf",
            Theme::Neumorphic => "/usr/share/fonts/truetype/manrope/Manrope-Bold.ttf",
            Theme::Currier => "/usr/share/fonts/opentype/ebgaramond/EBGaramond12-Regular.otf",
            Theme::Classic => "/usr/share/fonts/truetype/dejavu/DejaVuSansCondensed-Bold.ttf",
            Theme::Metronome => "/usr/share/fonts/truetype/open-sans/OpenSans-Light.ttf",
            Theme::Ink => "/usr/share/fonts/truetype/jetbrains-mono/JetBrainsMono-Bold.ttf",
        },
        INTER,
        DEJAVU,
    ]
}

const OPEN_SANS: &str = "/usr/share/fonts/truetype/open-sans/OpenSans-Regular.ttf";
const INTER: &str = "/usr/share/fonts/opentype/inter/Inter-Medium.otf";
const DEJAVU: &str = "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf";

/// A type, loaded.
pub struct Type {
    /// Its faces.
    pub fonts: Fonts,
    /// How large it is set where the design says 1: the faces differ in how large they look.
    pub size: f64,
}

/// The theme's text.
pub fn text(theme: Theme) -> Type {
    let size = match theme {
        Theme::Ink => 0.92, // wide: a fixed pitch
        Theme::Classic => 0.95,
        _ => 1.0,
    };
    Type { fonts: Fonts::load(&text_files(theme)), size }
}

/// The theme's display type.
pub fn display(theme: Theme) -> Type {
    let size = match theme {
        Theme::Currier => 1.0,   // a book face looks small for its size; the sizes are its own
        Theme::Metronome => 1.0, // large and light
        Theme::Ink => 0.72,
        Theme::Classic => 0.78,
        _ => 0.82,
    };
    Type { fonts: Fonts::load(&display_files(theme)), size }
}

/// How wide `text` is in the theme's text at `size` logical px; None without fonts.
pub fn width(text: &str, size: f64) -> Option<f64> {
    width_in(&self::text(crate::look::theme()), text, size)
}

/// How wide `text` is in the theme's display type at `size` logical px; None without fonts.
pub fn display_width(text: &str, size: f64) -> Option<f64> {
    width_in(&display(crate::look::theme()), text, size)
}

/// How far into its width the ink of `c` begins in the theme's display type, as a share of the
/// size; None without fonts.
pub fn display_lead(c: char) -> Option<f64> {
    const PX: f32 = 200.0;
    let face = display(crate::look::theme());
    Some(face.fonts.face_for(c)?.metrics(c, PX).xmin as f64 / PX as f64 * face.size)
}

fn width_in(face: &Type, text: &str, size: f64) -> Option<f64> {
    let px = (size * face.size) as f32;
    let mut w = 0.0;
    for c in text.chars() {
        w += face.fonts.face_for(c)?.metrics(c, px).advance_width as f64;
    }
    Some(w)
}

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
    // the simulator on another distribution: Debian's font packages unpacked somewhere
    #[cfg(feature = "windowed")]
    let path = &format!("{}{path}", std::env::var("DUO_SIM_FONTS").unwrap_or_default());
    Font::from_bytes(std::fs::read(path).ok()?, FontSettings::default()).ok()
}

/// Read every face off the main thread as duo-wc starts: each took up to 90 ms at the first text
/// that wanted it, in the middle of a drawer or of multitasking coming in.
pub fn read_ahead() {
    crate::look::refresh(std::time::Instant::now());
    let _ = std::thread::Builder::new().name("duo-wc-fonts".into()).spawn(|| {
        let started = std::time::Instant::now();
        let theme = crate::look::theme();
        text(theme);
        display(theme);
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
