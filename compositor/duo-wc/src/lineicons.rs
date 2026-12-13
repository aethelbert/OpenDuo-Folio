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
    /// Bluetooth.
    Bluetooth,
    /// Airplane mode.
    Plane,
    /// Do not disturb: a moon.
    Moon,
    /// The flashlight.
    Torch,
    /// Automatic rotation: two arrows going round.
    Rotate,
    /// The pen.
    Pen,
    /// Brightness.
    Sun,
    /// The dark mode: a disc, half of it dark.
    Dark,
    /// Dismiss.
    Cross,
    /// Play.
    Play,
    /// Pause.
    Pause,
    /// What plays: two notes.
    Music,
    /// A notification whose app gives no icon: a bell.
    Bell,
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
            Glyph::Bluetooth => "bluetooth".into(),
            Glyph::Plane => "plane".into(),
            Glyph::Moon => "moon".into(),
            Glyph::Torch => "torch".into(),
            Glyph::Rotate => "rotate".into(),
            Glyph::Pen => "pen".into(),
            Glyph::Sun => "sun".into(),
            Glyph::Dark => "dark".into(),
            Glyph::Cross => "cross".into(),
            Glyph::Play => "play".into(),
            Glyph::Pause => "pause".into(),
            Glyph::Music => "music".into(),
            Glyph::Bell => "bell".into(),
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
        Glyph::Bluetooth => r#"<path d="M7.5 8l9 8-4.5 4V4l4.5 4-9 8"/>"#.to_owned(),
        Glyph::Plane => {
            r#"<path d="M12 3.5v17M12 9.5l8.5 5M12 9.5l-8.5 5M9 20.5l3-1.5 3 1.5"/>"#.to_owned()
        }
        Glyph::Moon => {
            r#"<path d="M19 14.5A7.8 7.8 0 1 1 9.5 5a6.2 6.2 0 0 0 9.5 9.5z"/>"#.to_owned()
        }
        Glyph::Torch => r#"<path d="M8 4h8v3.5l-2 3V20h-4v-9.500l-2-3z"/>"#.to_owned(),
        Glyph::Rotate => {
            r#"<path d="M5 12a7 7 0 0 1 12-5l2 2M19 5v4h-4M19 12a7 7 0 0 1-12 5l-2-2M5 19v-4h4"/>"#.to_owned()
        }
        Glyph::Pen => r#"<path d="M5 19l1-4L16.5 4.5l3 3L9 18z"/>"#.to_owned(),
        Glyph::Dark => concat!(
            r#"<circle cx="12" cy="12" r="7.6"/>"#,
            r#"<path d="M12 4.4a7.6 7.6 0 0 1 0 15.2z" fill="black"/>"#
        )
        .to_owned(),
        Glyph::Sun => concat!(
            r#"<circle cx="12" cy="12" r="3.8"/><path d="M12 3v2M12 19v2M3 12h2M19 12h2"/>"#,
            r#"<path d="M5.6 5.6L7 7M17 17l1.4 1.4M5.6 18.4L7 17M17 7l1.4-1.4"/>"#
        )
        .to_owned(),
        Glyph::Cross => r#"<path d="M7 7l10 10M17 7L7 17"/>"#.to_owned(),
        Glyph::Play => r#"<path d="M8.5 5.5v13l10-6.5z"/>"#.to_owned(),
        Glyph::Pause => r#"<path d="M9 6v12M15 6v12"/>"#.to_owned(),
        Glyph::Music => concat!(
            r#"<path d="M9 17.5V6l9.5-2v11.5"/><circle cx="6.8" cy="17.5" r="2.2"/>"#,
            r#"<circle cx="16.3" cy="15.5" r="2.2"/>"#
        )
        .to_owned(),
        Glyph::Bell => {
            r#"<path d="M5 17h14l-1.6-2.4V10.500a5.4 5.4 0 0 0-10.8 0v4.1zM10.2 19.8a2 2 0 0 0 3.6 0"/>"#.to_owned()
        }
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

    const ALL: [Glyph; 20] = [
        Glyph::Launcher,
        Glyph::Tasks,
        Glyph::Wifi,
        Glyph::Signal,
        Glyph::Battery(0),
        Glyph::Battery(64),
        Glyph::Battery(100),
        Glyph::Bluetooth,
        Glyph::Plane,
        Glyph::Moon,
        Glyph::Torch,
        Glyph::Rotate,
        Glyph::Pen,
        Glyph::Sun,
        Glyph::Dark,
        Glyph::Cross,
        Glyph::Play,
        Glyph::Pause,
        Glyph::Music,
        Glyph::Bell,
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
