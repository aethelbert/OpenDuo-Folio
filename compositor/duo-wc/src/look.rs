//! Folio's look: the theme, and the interface's colours.
//!
//! The owner picks both in Settings > Appearance (duo-settings colourprefs.py writes
//! `$XDG_CONFIG_HOME/duo-folio/colours.json`; Folio's own GTK screens read the same file). duo-wc
//! looks at the file at most every [`CHECK_EVERY`] ([`refresh`]) and draws with what it holds from
//! then on.
//!
//! - The **colours** by role ([`Palette`]), as the file spells them out: the theme's for light or
//!   dark, with the owner's own over them. A role the file lacks or gets wrong keeps the
//!   default's, [`Palette::AFFLUENT`].
//! - The **theme** ([`Theme`]; the owner, 2026-12-13: seven, Affluent by default): how round
//!   the corners are ([`Theme::corner`]), what things are made of ([`crate::material`]), the type
//!   ([`crate::glyphs`]), whether the sheets are glass. What is drawn is described once, in the
//!   design's own units (8 px corners, [`CORNER`]); the painter makes it the theme's.
//!
//! Text on the accent's fills is white or black, whichever reads better ([`on`]).

use std::path::{Path, PathBuf};
use std::sync::{Mutex, RwLock};
use std::time::{Duration, Instant, SystemTime};

use serde_json::Value;

/// A colour, 0..1 per channel.
pub type Rgb = [f32; 3];

/// Every rounded corner as the design has it, in logical px (the owner: "all 8px"). What was
/// square on purpose (the apps' windows, the multitasking cards, the glass over a whole panel)
/// stays square, and a shape smaller than two corners (a slider's track, a dot) rounds to its
/// half. A theme rounds more or less: [`round`], where things are drawn.
pub const CORNER: f64 = 8.0;

/// What the interface looks like it is made of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Theme {
    /// After a certain design system that flows: flat layers, hairlines, a little glass (the
    /// default).
    #[default]
    Affluent,
    /// Things made of something: linen, glossy buttons with a bevelled edge, engraved labels.
    Skeuomorphic,
    /// Everything pushed out of, or pressed into, one soft ground.
    Neumorphic,
    /// After the Currier, a two-page booklet that never shipped: warm paper, ink, book type.
    Currier,
    /// Doors 95, as desktops were in the nineties: grey slabs, square, lit from the top left.
    Classic,
    /// The phones of live tiles: no edges, no shadows, flat colour, light type.
    Metronome,
    /// A technical pen on white paper: outlines, and black for what is on.
    Ink,
}

impl Theme {
    /// Every theme, in the order Settings shows them.
    pub const ALL: [Theme; 7] = [
        Theme::Affluent,
        Theme::Skeuomorphic,
        Theme::Neumorphic,
        Theme::Currier,
        Theme::Classic,
        Theme::Metronome,
        Theme::Ink,
    ];

    /// Its name in the file.
    pub fn name(self) -> &'static str {
        match self {
            Theme::Affluent => "affluent",
            Theme::Skeuomorphic => "skeuomorphic",
            Theme::Neumorphic => "neumorphic",
            Theme::Currier => "currier",
            Theme::Classic => "classic",
            Theme::Metronome => "metronome",
            Theme::Ink => "ink",
        }
    }

    /// The theme the file names.
    pub fn named(name: &str) -> Option<Theme> {
        Theme::ALL.into_iter().find(|t| t.name() == name)
    }

    /// What the design's 8 px corner is here.
    pub fn corner(self) -> f64 {
        match self {
            Theme::Affluent => CORNER,
            Theme::Skeuomorphic => 10.0,
            Theme::Neumorphic => 15.0,
            Theme::Currier => 5.0,
            Theme::Ink => 3.0,
            Theme::Classic | Theme::Metronome => 0.0,
        }
    }

    /// Whether sheets and bars let a blur of what is behind them through.
    pub fn glass(self) -> bool {
        self == Theme::Affluent
    }

    /// Whether the taskbar takes the colour of the app beside it. It belongs to a flat bar; a bar
    /// made of something keeps what it is made of.
    pub fn bar_takes_tint(self) -> bool {
        matches!(self, Theme::Affluent | Theme::Metronome)
    }
}

/// How often the colours file is looked at (a change is there before a finger has let go of the
/// switch).
pub const CHECK_EVERY: Duration = Duration::from_millis(300);

/// The interface's colours, by role.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Palette {
    /// The deepest: the keyboard's ground, the drawer's shadow (near black in the dark themes).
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

impl Palette {
    /// Affluent's light theme, the default: Doors 11's grounds and layers, its light accent (the
    /// owner, 2026-12-13, asked for more of it; the warm paper of the day before, Micah, is the
    /// Currier theme's now).
    pub const AFFLUENT: Palette = Palette {
        background: rgb(0xF3F3F3),
        surface: rgb(0xF9F9F9),
        raised: rgb(0xFFFFFF),
        text: rgb(0x1A1A1A),
        muted: rgb(0x5D5D5D),
        accent: rgb(0x005FB8),
        attention: rgb(0x9D5D00),
    };

    /// Affluent's dark theme.
    pub const AFFLUENT_DARK: Palette = Palette {
        background: rgb(0x202020),
        surface: rgb(0x2C2C2C),
        raised: rgb(0x3A3A3A),
        text: rgb(0xFFFFFF),
        muted: rgb(0xC5C5C5),
        accent: rgb(0x60CDFF),
        attention: rgb(0xFCE100),
    };

    /// The mockups' Night (Folio's first colours; some own shades go with it).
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
        Palette::AFFLUENT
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
/// whichever reads better. Affluent's text on the accent: white on the light theme's blue, black on
/// the dark one's light blue (the palette's own text would be dark on the one, white on the other).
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

/// The look a file's JSON holds: `{"theme": "affluent", "surface": "#F9F9F9", ...}` (see
/// [`ROLES`]). Anything missing or wrong: the default's. A file from before the themes that says
/// Micah, the default then, reads as the default now; one with colours of the owner's own keeps
/// them.
pub fn parse(json: &str) -> Look {
    let mut look = Look::default();
    let Ok(Value::Object(map)) = serde_json::from_str::<Value>(json) else {
        return look;
    };
    let word = |key: &str| map.get(key).and_then(Value::as_str);
    match (word("theme"), word("preset")) {
        (Some(theme), _) => look.theme = Theme::named(theme).unwrap_or_default(),
        (None, Some("mica")) => return look,
        (None, Some("mica-dark")) => return Look { palette: Palette::AFFLUENT_DARK, ..look },
        _ => {}
    }
    for role in ROLES {
        if let (Some(value), Some(slot)) = (word(role).and_then(hex), look.palette.role_mut(role)) {
            *slot = value;
        }
    }
    look
}

/// The colours file.
pub fn path() -> PathBuf {
    crate::dockprefs::config_home().join("duo-folio").join("colours.json")
}

/// The look `path` holds (the default without a file).
pub fn read_from(path: &Path) -> Look {
    std::fs::read_to_string(path).map(|t| parse(&t)).unwrap_or_default()
}

/// The theme and its colours.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Look {
    /// The theme.
    pub theme: Theme,
    /// The colours.
    pub palette: Palette,
}

static CURRENT: RwLock<Look> = RwLock::new(Look { theme: Theme::Affluent, palette: Palette::AFFLUENT });
/// When the file was last looked at, and its time then.
static SEEN: Mutex<(Option<Instant>, Option<SystemTime>)> = Mutex::new((None, None));

fn current() -> Look {
    *CURRENT.read().unwrap_or_else(|e| e.into_inner())
}

/// The colours now.
pub fn palette() -> Palette {
    current().palette
}

/// The theme now.
pub fn theme() -> Theme {
    current().theme
}

/// A corner the design has at `radius` px, as `theme` rounds it.
pub fn round(theme: Theme, radius: f64) -> f64 {
    radius * theme.corner() / CORNER
}

/// The design's corner as the theme now rounds it, for what is not drawn by the painter.
pub fn corner() -> f64 {
    round(theme(), CORNER)
}

/// Look at the colours file again if [`CHECK_EVERY`] has passed: true when the look changed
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
        let p = parse(r##"{"preset": "plum", "accent": "#9C6ADE", "surface": "#261B33"}"##).palette;
        assert_eq!(p.accent, rgb(0x9C6ADE));
        assert_eq!(p.surface, rgb(0x261B33));
        // the rest stays the default's
        assert_eq!(p.text, Palette::AFFLUENT.text);
        assert_eq!(p.attention, Palette::AFFLUENT.attention);
    }

    #[test]
    fn a_wrong_file_or_role_keeps_the_default() {
        assert_eq!(parse("not json"), Look::default());
        assert_eq!(parse("[1, 2]"), Look::default());
        assert_eq!(parse(r##"{"theme": "vaporwave"}"##), Look::default());
        let p = parse(r##"{"accent": "teal", "text": 12, "raised": "#000000"}"##).palette;
        assert_eq!(p.accent, Palette::AFFLUENT.accent);
        assert_eq!(p.text, Palette::AFFLUENT.text);
        assert_eq!(p.raised, [0.0, 0.0, 0.0]);
    }

    #[test]
    fn every_role_can_be_set() {
        let json = format!(
            "{{{}}}",
            ROLES.iter().map(|r| format!("\"{r}\": \"#010203\"")).collect::<Vec<_>>().join(", ")
        );
        let p = parse(&json).palette;
        let c = rgb(0x010203);
        assert_eq!(
            p,
            Palette { background: c, surface: c, raised: c, text: c, muted: c, accent: c, attention: c }
        );
    }

    #[test]
    fn the_icons_take_the_text_colour() {
        assert_eq!(Palette::NIGHT.tint(), [0xEE, 0xF1, 0xF7]);
        assert_eq!(Palette::AFFLUENT.tint(), [0x1A, 0x1A, 0x1A]);
    }

    #[test]
    fn mixing() {
        assert_eq!(mix([0.0, 0.0, 0.0], [1.0, 1.0, 1.0], 0.25), [0.25, 0.25, 0.25]);
        assert_eq!(mix(Palette::NIGHT.accent, [1.0; 3], 0.0), Palette::NIGHT.accent);
    }

    #[test]
    fn no_file_is_affluent() {
        // the owner, 2026-12-13: optional themes, this one by default
        assert_eq!(
            read_from(Path::new("/nonexistent/colours.json")),
            Look { theme: Theme::Affluent, palette: Palette::AFFLUENT }
        );
        assert!(
            Palette::AFFLUENT.is_light() && !Palette::AFFLUENT_DARK.is_light() && !Palette::NIGHT.is_light()
        );
        // the Affluent board's blue (the owner: "it should be that blue we discussed")
        assert_eq!(Palette::AFFLUENT.accent, rgb(0x005FB8));
        assert_eq!(Palette::AFFLUENT_DARK.accent, rgb(0x60CDFF));
    }

    #[test]
    fn the_file_names_the_theme() {
        for theme in Theme::ALL {
            assert_eq!(parse(&format!(r##"{{"theme": "{}"}}"##, theme.name())).theme, theme);
        }
    }

    #[test]
    fn a_file_from_before_the_themes() {
        // Micah was the default, not a choice: the default now, light or dark
        let old = |preset: &str, accent: &str| {
            format!(
                r##"{{"preset": "{preset}", "background": "#EEEAE6", "surface": "#FAF8F4",
                "raised": "#FFFDFA", "text": "#141414", "muted": "#6B665E", "accent": "{accent}",
                "attention": "#B7791F"}}"##
            )
        };
        assert_eq!(parse(&old("mica", "#005FB8")).palette, Palette::AFFLUENT);
        assert_eq!(parse(&old("mica", "#C43D18")).palette, Palette::AFFLUENT);
        assert_eq!(parse(&old("mica-dark", "#60CDFF")).palette, Palette::AFFLUENT_DARK);
        // a colour chosen by hand stays
        assert_eq!(parse(&old("custom", "#C43D18")).palette.accent, rgb(0xC43D18));
    }

    #[test]
    fn a_theme_rounds_its_own_way() {
        assert_eq!(round(Theme::Affluent, CORNER), 8.0);
        for square in [Theme::Classic, Theme::Metronome] {
            assert_eq!(round(square, CORNER), 0.0, "{square:?}");
            assert_eq!(round(square, 2.5), 0.0, "its dots too");
        }
        assert!(round(Theme::Neumorphic, CORNER) > 12.0);
        // what is square on purpose stays square
        assert!(Theme::ALL.iter().all(|t| round(*t, 0.0) == 0.0));
    }

    #[test]
    fn only_a_flat_bar_is_glass_or_takes_an_apps_colour() {
        let glass: Vec<Theme> = Theme::ALL.into_iter().filter(|t| t.glass()).collect();
        assert_eq!(glass, [Theme::Affluent]);
        let tinted: Vec<Theme> = Theme::ALL.into_iter().filter(|t| t.bar_takes_tint()).collect();
        assert_eq!(tinted, [Theme::Affluent, Theme::Metronome]);
    }

    #[test]
    fn text_on_a_fill_reads() {
        // white on the light theme's blue, black on the dark one's light blue (Affluent's text on the accent)
        assert_eq!(on(Palette::AFFLUENT.accent), WHITE);
        assert_eq!(on(Palette::AFFLUENT_DARK.accent), BLACK);
        assert_eq!(on(Palette::NIGHT.accent), WHITE);
        assert_eq!(on(Palette::AFFLUENT_DARK.attention), BLACK);
        for fill in
            [Palette::AFFLUENT.accent, Palette::AFFLUENT_DARK.accent, Palette::NIGHT.accent, rgb(0xC43D18)]
        {
            assert!(contrast(on(fill), fill) >= 4.5, "{fill:?}");
        }
    }
}
