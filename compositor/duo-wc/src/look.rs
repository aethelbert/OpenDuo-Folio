//! Folio's look: one radius for every rounded corner, and the interface's colours.
//!
//! The owner picks the colours in Settings > Appearance (duo-settings colourprefs.py writes
//! `$XDG_CONFIG_HOME/duo-folio/colours.json`; Folio's own GTK screens read the same file). duo-wc
//! looks at the file at most every [`CHECK_EVERY`] ([`refresh`]) and draws with what it holds
//! from then on; a role the file lacks or gets wrong keeps the default's colour: [`Palette::MICA`],
//! the design the owner chose on 2026-12-12 (Fluent's structure in modern paper's colours: warm
//! mica, cards, ink, one accent: the Fluent board's blue, vermilion at first; a file that says Mica
//! with the vermilion reads as the blue). [`Palette::MICA_DARK`] is its dark theme, which Settings'
//! Dark and Light switch to and from; Night stays a preset. Text on the accent's fills is white or
//! black, whichever reads better ([`on`]). The Journal's paper and the keyboard's Paper theme keep
//! their own colours: paper is paper.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, RwLock};
use std::time::{Duration, Instant, SystemTime};

use serde_json::Value;

/// A colour, 0..1 per channel.
pub type Rgb = [f32; 3];

/// Every rounded corner, in logical px (the owner: "all 8px"). What was square on purpose (the
/// apps' windows, the multitasking cards, the glass over a whole panel) stays square, and a
/// shape smaller than two corners (a slider's track, a dot) rounds to its half.
pub const CORNER: f64 = 8.0;

/// How often the colours file is looked at.
pub const CHECK_EVERY: Duration = Duration::from_secs(2);

/// The interface's colours, by role.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Palette {
    /// The deepest: the keyboard's ground, the drawer's shadow (OLED black on Night, mica on Mica).
    pub background: Rgb,
    /// The glass of the shade, the dock and the drawer; the slabs.
    pub surface: Rgb,
    /// Cards, tiles that are off, buttons.
    pub raised: Rgb,
    /// Text and symbolic icons.
    pub text: Rgb,
    /// Secondary text.
    pub muted: Rgb,
    /// On, in progress (Night's Tide).
    pub accent: Rgb,
    /// Needs you, the pen (Night's Amber).
    pub attention: Rgb,
}

/// The roles, as the file names them.
pub const ROLES: [&str; 7] = ["background", "surface", "raised", "text", "muted", "accent", "attention"];

/// A colour from `0xRRGGBB`.
pub const fn rgb(hex: u32) -> Rgb {
    [((hex >> 16) & 0xff) as f32 / 255.0, ((hex >> 8) & 0xff) as f32 / 255.0, (hex & 0xff) as f32 / 255.0]
}

/// White: text on a deep fill ([`on`]).
pub const WHITE: Rgb = [1.0, 1.0, 1.0];
/// Black: text on a light fill ([`on`]).
pub const BLACK: Rgb = [0.0, 0.0, 0.0];

/// Mica's first accent (vermilion): a file that says Mica with it was written with the old
/// default, which the owner never chose, so it reads as Mica's blue.
const OLD_MICA_ACCENT: Rgb = rgb(0xC43D18);

impl Palette {
    /// The design chosen on 2026-12-12 (the canvas's E, "Fluent x modern paper"), the default:
    /// a warm mica ground, paper glass, white cards, ink text, the Fluent board's blue for what
    /// is on (#005FB8, Windows 11's light accent; the owner: "it should be that blue").
    pub const MICA: Palette = Palette {
        background: rgb(0xEEEAE6),
        surface: rgb(0xFAF8F4),
        raised: rgb(0xFFFDFA),
        text: rgb(0x141414),
        muted: rgb(0x6B665E),
        accent: rgb(0x005FB8),
        attention: rgb(0xB7791F),
    };

    /// Mica's dark theme, a preset (Settings' Dark brings it, Light Mica again): Windows 11's
    /// dark Mica, a neutral ground with layers a step lighter, white text, Fluent's dark accent.
    /// duo-wc reads it from the file like any other colours; it is named here for the tests.
    #[cfg_attr(not(test), allow(dead_code))]
    pub const MICA_DARK: Palette = Palette {
        background: rgb(0x202020),
        surface: rgb(0x2B2B2B),
        raised: rgb(0x323232),
        text: rgb(0xFFFFFF),
        muted: rgb(0xA8A8A8),
        accent: rgb(0x60CDFF),
        attention: rgb(0xE0A33A),
    };

    /// The mockups' Night (Folio's first colours), a preset.
    pub const NIGHT: Palette = Palette {
        background: rgb(0x050810),
        surface: rgb(0x1B2440),
        raised: rgb(0x263152),
        text: rgb(0xEEF1F7),
        muted: rgb(0xA3ADC2),
        accent: rgb(0x2E7D74),
        attention: rgb(0xE0A33A),
    };

    /// Whether the ground is light (dark text and icons on it).
    pub fn is_light(&self) -> bool {
        let [r, g, b] = self.background;
        0.299 * r + 0.587 * g + 0.114 * b > 0.5
    }

    /// The text colour as bytes: the tint of the symbolic icons.
    pub fn tint(&self) -> [u8; 3] {
        self.text.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8)
    }

    fn role_mut(&mut self, role: &str) -> Option<&mut Rgb> {
        Some(match role {
            "background" => &mut self.background,
            "surface" => &mut self.surface,
            "raised" => &mut self.raised,
            "text" => &mut self.text,
            "muted" => &mut self.muted,
            "accent" => &mut self.accent,
            "attention" => &mut self.attention,
            _ => return None,
        })
    }
}

impl Default for Palette {
    fn default() -> Self {
        Palette::MICA
    }
}

/// `c` with an opacity (straight RGBA, as [`crate::fx`] takes colours).
pub fn rgba(c: Rgb, alpha: f32) -> [f32; 4] {
    [c[0], c[1], c[2], alpha]
}

/// The accent now, opaque RGBA.
pub fn accent() -> [f32; 4] {
    rgba(palette().accent, 1.0)
}

/// `a` towards `b` by `t` (0: `a`, 1: `b`).
pub fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

/// WCAG's relative luminance.
fn luminance(c: Rgb) -> f32 {
    let linear = |v: f32| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
    0.2126 * linear(c[0]) + 0.7152 * linear(c[1]) + 0.0722 * linear(c[2])
}

/// WCAG's contrast ratio of two colours (1 to 21).
pub fn contrast(a: Rgb, b: Rgb) -> f32 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// Text and symbols on a fill of `fill` (the accent, the attention colour): white or black,
/// whichever reads better. Fluent's text on the accent: white on Mica's blue, black on Mica
/// dark's light blue (the palette's own text would be dark on the one, white on the other).
pub fn on(fill: Rgb) -> Rgb {
    if contrast(fill, WHITE) >= contrast(fill, BLACK) {
        WHITE
    } else {
        BLACK
    }
}

/// `#RRGGBB` (the `#` may be left out) as a colour.
pub fn hex(s: &str) -> Option<Rgb> {
    let s = s.trim();
    let s = s.strip_prefix('#').unwrap_or(s);
    if s.len() != 6 || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    u32::from_str_radix(s, 16).ok().map(rgb)
}

/// The colours a file's JSON holds: `{"surface": "#1B2440", ...}` (see [`ROLES`]; Settings'
/// `preset` only for Mica's old accent). Anything missing or wrong: the default's.
pub fn parse(json: &str) -> Palette {
    let mut p = Palette::MICA;
    let Ok(Value::Object(map)) = serde_json::from_str::<Value>(json) else {
        return p;
    };
    for role in ROLES {
        if let (Some(value), Some(slot)) =
            (map.get(role).and_then(Value::as_str).and_then(hex), p.role_mut(role))
        {
            *slot = value;
        }
    }
    if map.get("preset").and_then(Value::as_str) == Some("mica") && p.accent == OLD_MICA_ACCENT {
        p.accent = Palette::MICA.accent;
    }
    p
}

/// The colours file.
pub fn path() -> PathBuf {
    crate::dockprefs::config_home().join("duo-folio").join("colours.json")
}

/// The colours `path` holds (the default without a file).
pub fn read_from(path: &Path) -> Palette {
    std::fs::read_to_string(path).map(|t| parse(&t)).unwrap_or(Palette::MICA)
}

static CURRENT: RwLock<Palette> = RwLock::new(Palette::MICA);
/// When the file was last looked at, and its time then.
static SEEN: Mutex<(Option<Instant>, Option<SystemTime>)> = Mutex::new((None, None));

/// The colours now.
pub fn palette() -> Palette {
    *CURRENT.read().unwrap_or_else(|e| e.into_inner())
}

/// Look at the colours file again if [`CHECK_EVERY`] has passed: true when the colours changed
/// (what was drawn with the old ones has to be made again).
pub fn refresh(now: Instant) -> bool {
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    if seen.0.is_some_and(|t| now.saturating_duration_since(t) < CHECK_EVERY) {
        return false;
    }
    let first = seen.0.is_none();
    seen.0 = Some(now);
    let file = path();
    let mtime = std::fs::metadata(&file).and_then(|m| m.modified()).ok();
    if !first && mtime == seen.1 {
        return false;
    }
    seen.1 = mtime;
    let new = read_from(&file);
    let mut current = CURRENT.write().unwrap_or_else(|e| e.into_inner());
    if *current == new {
        return false;
    }
    *current = new;
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_colours() {
        assert_eq!(hex("#2E7D74"), Some(rgb(0x2E7D74)));
        assert_eq!(hex("2e7d74"), Some(rgb(0x2E7D74)));
        assert_eq!(hex(" #FFFFFF "), Some([1.0, 1.0, 1.0]));
        assert_eq!(hex("#FFF"), None);
        assert_eq!(hex("#GG0000"), None);
        assert_eq!(hex(""), None);
    }

    #[test]
    fn a_file_sets_the_roles_it_names() {
        let p = parse(r##"{"preset": "plum", "accent": "#9C6ADE", "surface": "#261B33"}"##);
        assert_eq!(p.accent, rgb(0x9C6ADE));
        assert_eq!(p.surface, rgb(0x261B33));
        // the rest stays the default's
        assert_eq!(p.text, Palette::MICA.text);
        assert_eq!(p.attention, Palette::MICA.attention);
    }

    #[test]
    fn a_wrong_file_or_role_keeps_the_default() {
        assert_eq!(parse("not json"), Palette::MICA);
        assert_eq!(parse("[1, 2]"), Palette::MICA);
        let p = parse(r##"{"accent": "teal", "text": 12, "raised": "#000000"}"##);
        assert_eq!(p.accent, Palette::MICA.accent);
        assert_eq!(p.text, Palette::MICA.text);
        assert_eq!(p.raised, [0.0, 0.0, 0.0]);
    }

    #[test]
    fn every_role_can_be_set() {
        let json = format!(
            "{{{}}}",
            ROLES.iter().map(|r| format!("\"{r}\": \"#010203\"")).collect::<Vec<_>>().join(", ")
        );
        let p = parse(&json);
        let c = rgb(0x010203);
        assert_eq!(
            p,
            Palette { background: c, surface: c, raised: c, text: c, muted: c, accent: c, attention: c }
        );
    }

    #[test]
    fn the_icons_take_the_text_colour() {
        assert_eq!(Palette::NIGHT.tint(), [0xEE, 0xF1, 0xF7]);
        assert_eq!(Palette::MICA.tint(), [0x14, 0x14, 0x14]);
    }

    #[test]
    fn mixing() {
        assert_eq!(mix([0.0, 0.0, 0.0], [1.0, 1.0, 1.0], 0.25), [0.25, 0.25, 0.25]);
        assert_eq!(mix(Palette::NIGHT.accent, [1.0; 3], 0.0), Palette::NIGHT.accent);
    }

    #[test]
    fn no_file_is_the_new_design() {
        // the owner, 2026-12-12: "apply this new design" (the canvas's E, Fluent x modern paper)
        assert_eq!(read_from(Path::new("/nonexistent/colours.json")), Palette::MICA);
        assert_eq!(Palette::default(), Palette::MICA);
    }

    #[test]
    fn mica_is_light_and_night_is_dark() {
        assert!(Palette::MICA.is_light());
        assert!(!Palette::MICA_DARK.is_light());
        assert!(!Palette::NIGHT.is_light());
    }

    #[test]
    fn mica_is_blue() {
        // the owner, 2026-12-12: "It's default to red, it should be that blue we discussed" (the
        // Fluent board's accent); Mica dark takes Fluent's dark accent
        assert_eq!(Palette::MICA.accent, rgb(0x005FB8));
        assert_eq!(Palette::MICA_DARK.accent, rgb(0x60CDFF));
        assert_eq!(Palette::MICA_DARK.background, rgb(0x202020));
    }

    #[test]
    fn the_old_red_default_reads_as_the_blue() {
        let old = r##"{"preset": "mica", "background": "#EEEAE6", "surface": "#FAF8F4",
            "raised": "#FFFDFA", "text": "#141414", "muted": "#6B665E", "accent": "#C43D18",
            "attention": "#B7791F"}"##;
        assert_eq!(parse(old), Palette::MICA);
        // the red chosen by hand stays
        let mine = old.replace("\"mica\"", "\"custom\"");
        assert_eq!(parse(&mine).accent, rgb(0xC43D18));
    }

    #[test]
    fn text_on_a_fill_reads() {
        // white on Mica's blue, black on Mica dark's light blue (Fluent's text on the accent)
        assert_eq!(on(Palette::MICA.accent), WHITE);
        assert_eq!(on(Palette::MICA_DARK.accent), BLACK);
        assert_eq!(on(Palette::NIGHT.accent), WHITE);
        assert_eq!(on(Palette::MICA_DARK.attention), BLACK);
        for fill in [Palette::MICA.accent, Palette::MICA_DARK.accent, Palette::NIGHT.accent, rgb(0xC43D18)] {
            assert!(contrast(on(fill), fill) >= 4.5, "{fill:?}");
        }
    }
}
