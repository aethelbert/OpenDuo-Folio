//! Folio's own line icons (the owner, 2026-12-12: "Fix the icons so they're theme appropriate
//! too"): the glyphs of the taskbar and the shade drawn as thin strokes on a 24 px grid, in the
//! design's manner (1.6 px lines, round ends, 8 px corners scaled down), tinted with the
//! interface's text colour, or the colour that reads on an app's own. Drawn by duo-wc from the
//! SVG here (resvg): no icon theme, so they match whatever colours the owner picks.
//!
//! Pure but for [`render`] (premultiplied BGRA, as [`crate::paint::Painter::set_image`] takes).

use resvg::tiny_skia;

/// A glyph.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Glyph {
    /// The app drawer: two leaves side by side (the Duo itself, open).
    Launcher,
    /// Multitasking: two cards, one behind the other.
    Tasks,
    /// Wi-Fi joined.
    Wifi,
    /// The mobile network: four bars.
    Signal,
    /// The battery, filled to its percent (0..=100).
    Battery(u8),
}

impl Glyph {
    /// A name for the painter's image key.
    pub fn name(self) -> String {
        match self {
            Glyph::Launcher => "launcher".into(),
            Glyph::Tasks => "tasks".into(),
            Glyph::Wifi => "wifi".into(),
            Glyph::Signal => "signal".into(),
            Glyph::Battery(p) => format!("battery{}", p.min(100)),
        }
    }
}

/// The stroke every glyph is drawn with (on the 24 px grid).
pub const STROKE: f64 = 1.6;

/// The glyph as SVG, black strokes on nothing (tinted after).
pub fn svg(g: Glyph) -> String {
    let body = match g {
        // four dots, as the canvas's 3 draws its launcher
        Glyph::Launcher => concat!(
            r#"<g fill="black" stroke="none"><circle cx="7" cy="7" r="2.8"/><circle cx="17" cy="7" r="2.8"/>"#,
            r#"<circle cx="7" cy="17" r="2.8"/><circle cx="17" cy="17" r="2.8"/></g>"#
        )
        .to_owned(),
        Glyph::Tasks => concat!(
            r#"<rect x="3.2" y="8.2" width="12.6" height="12.6" rx="1.8"/>"#,
            r#"<path d="M8.2 4.2h10.8a1.8 1.8 0 0 1 1.8 1.8v10.8"/>"#
        )
        .to_owned(),
        Glyph::Wifi => concat!(
            r#"<path d="M2.6 9.4a13.4 13.4 0 0 1 18.8 0"/>"#,
            r#"<path d="M5.8 12.8a8.8 8.8 0 0 1 12.4 0"/>"#,
            r#"<path d="M9 16.2a4.2 4.2 0 0 1 6 0"/>"#,
            r#"<circle cx="12" cy="19.4" r="1.1" fill="black" stroke="none"/>"#
        )
        .to_owned(),
        Glyph::Signal => concat!(
            r#"<path d="M5 19v-3"/><path d="M9.6 19v-6"/>"#,
            r#"<path d="M14.2 19v-9"/><path d="M18.8 19v-12"/>"#
        )
        .to_owned(),
        Glyph::Battery(p) => {
            let inner = 13.6 * (p.min(100) as f64) / 100.0;
            let level = if inner >= 0.6 {
                format!(
                    r#"<rect x="4.6" y="9.4" width="{inner:.2}" height="5.2" rx="0.8" fill="black" stroke="none"/>"#
                )
            } else {
                String::new()
            };
            format!(
                r#"<rect x="2.8" y="7.6" width="17.2" height="8.8" rx="2.2"/><path d="M21.6 10.6v2.8"/>{level}"#
            )
        }
    };
    format!(
        concat!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" "#,
            r#"fill="none" stroke="black" stroke-width="{}" stroke-linecap="round" "#,
            r#"stroke-linejoin="round">{}</svg>"#
        ),
        STROKE, body
    )
}

/// The painter's key for `g` drawn `px` square in `rgb`.
pub fn key(g: Glyph, px: u32, rgb: [u8; 3]) -> String {
    format!("line/{}/{px}/{:02x}{:02x}{:02x}", g.name(), rgb[0], rgb[1], rgb[2])
}

/// `g` drawn `px` square in `rgb`: premultiplied BGRA, or None when it cannot be drawn.
pub fn render(g: Glyph, px: u32, rgb: [u8; 3]) -> Option<Vec<u8>> {
    let side = px.max(1);
    let tree = resvg::usvg::Tree::from_str(&svg(g), &resvg::usvg::Options::default()).ok()?;
    let mut canvas = tiny_skia::Pixmap::new(side, side)?;
    let scale = side as f32 / 24.0;
    resvg::render(&tree, tiny_skia::Transform::from_scale(scale, scale), &mut canvas.as_mut());
    let mut data = canvas.take();
    for p in data.chunks_exact_mut(4) {
        p.swap(0, 2); // RGBA to BGRA, both premultiplied
    }
    crate::appicons::tint(&mut data, rgb);
    Some(data)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Glyph; 7] = [
        Glyph::Launcher,
        Glyph::Tasks,
        Glyph::Wifi,
        Glyph::Signal,
        Glyph::Battery(0),
        Glyph::Battery(64),
        Glyph::Battery(100),
    ];

    #[test]
    fn every_glyph_draws_in_its_colour() {
        for g in ALL {
            let px = render(g, 48, [0xC4, 0x3D, 0x18]).unwrap_or_else(|| panic!("{g:?} not drawn"));
            assert_eq!(px.len(), 48 * 48 * 4);
            // something is drawn, and every opaque pixel is the colour (BGRA)
            let solid: Vec<&[u8]> = px.chunks_exact(4).filter(|p| p[3] == 255).collect();
            assert!(!solid.is_empty(), "{g:?} is empty");
            assert!(solid.iter().all(|p| (p[2], p[1], p[0]) == (0xC4, 0x3D, 0x18)), "{g:?}");
        }
    }

    #[test]
    fn a_fuller_battery_has_more_ink() {
        let ink = |p: u8| {
            render(Glyph::Battery(p), 48, [0, 0, 0]).unwrap().chunks_exact(4).filter(|c| c[3] > 128).count()
        };
        assert!(ink(10) < ink(50) && ink(50) < ink(100));
        assert_eq!(Glyph::Battery(140).name(), "battery100");
    }

    #[test]
    fn keys_tell_colours_and_sizes_apart() {
        let a = key(Glyph::Tasks, 60, [0x14, 0x14, 0x14]);
        assert_eq!(a, "line/tasks/60/141414");
        assert_ne!(a, key(Glyph::Tasks, 60, [0xFF, 0xFF, 0xFF]));
        assert_ne!(a, key(Glyph::Tasks, 48, [0x14, 0x14, 0x14]));
    }
}
