//! What Folio's on-screen keyboard shows, and where a finger hits it (pure):
//! a list of rounded boxes and texts for the renderer ([`crate::fkstate`]
//! draws them with [`crate::fx`]'s box shader and [`crate::glyphs`]), and
//! the touch areas, in the screen's own logical px.
//!
//! As the Fold's keyboard: keys with their letter and, small in a corner, the
//! sign they type when held; Shift, the page key, Backspace and Return
//! without a cap; the toolbar over the keys (the suggestions, the menu); the
//! Linux row under the space bar (Esc, Ctrl, Super, Alt, Fn: a modifier for
//! one key lit, a locked one filled). A docked keyboard's background reaches
//! the screen's bottom and sides; the keys sit inside it at their indents and
//! lift, and the strip at the bottom has the handle and the put-away button.
//! The menu offers the modes, Resize, Move, the number row, the Linux row,
//! the theme and the blur. Resize shows the frame of the keys with a handle
//! on each side (Split: the blocks' inner edges too; floating: its corner);
//! Move lets a drag anywhere move them. The colours are the theme's
//! ([`palette`]).

use crate::fkmodel::{self, Key, Kind, Laid, Latch, Modifier, Page, BAR_H};
use crate::fkplace::{parse_colour, Mode, Part, Preset, Surface, Theme, GRAB_H};
use crate::material::Skin;
use crate::overview::Rect;

/// Straight RGB.
pub type Rgb = [f32; 3];

const fn rgb(hex: u32) -> Rgb {
    [((hex >> 16) & 0xff) as f32 / 255.0, ((hex >> 8) & 0xff) as f32 / 255.0, (hex & 0xff) as f32 / 255.0]
}

/// The keyboard's colours (from its theme).
#[derive(Debug, Clone, PartialEq)]
pub struct Palette {
    /// The background.
    pub ground: Rgb,
    /// The background's opacity (less over a blur).
    pub ground_alpha: f32,
    /// A key's cap.
    pub key: Rgb,
    /// A key's opacity.
    pub key_alpha: f32,
    /// A button, the Linux row's caps.
    pub special: Rgb,
    /// Pressed, the mode in force, a locked modifier.
    pub accent: Rgb,
    /// Shift or a modifier on for one key, the frame of Resize and Move.
    pub accent_light: Rgb,
    /// Text.
    pub text: Rgb,
    /// Hints, the handle, a second suggestion.
    pub dim: Rgb,
}

/// Folio's tokens (shell/duo-folio/duofolio/tokens.py).
mod tokens {
    use super::{rgb, Rgb};
    pub const NIGHT: Rgb = rgb(0x0F1526);
    pub const PAPER: Rgb = rgb(0xF3EFE6);
    pub const WRITING: Rgb = rgb(0xF7F4EC);
    pub const DOTS: Rgb = rgb(0xD9D1BF);
    pub const INK: Rgb = rgb(0x1E2B4F);
    pub const TIDE_LIGHT: Rgb = rgb(0x4FC3B5);
    pub const PAPER_DIM: Rgb = rgb(0x8C8573);
    pub const WHITE: Rgb = rgb(0xFFFFFF);
}

/// The preset drawn where the interface's theme has `glass` or not: without it Glass is the
/// interface's own ground and keys.
fn drawn(preset: Preset, glass: bool) -> Preset {
    match preset {
        Preset::Glass if !glass => Preset::Night,
        other => other,
    }
}

/// The colours of `theme`: its preset's (Night and Glass in the interface's colours,
/// [`crate::look`]; Paper keeps the paper's, with the interface's accent), its own key and
/// accent colours, its keys' opacity; over a blur the background as see-through as its tint.
pub fn palette(theme: &Theme) -> Palette {
    use tokens::*;
    let ui = crate::look::palette();
    let night = ui == crate::look::Palette::NIGHT;
    // the accent's light shade: Folio's own on Night, else the accent towards white
    let light = if ui.accent == crate::look::Palette::NIGHT.accent {
        TIDE_LIGHT
    } else {
        crate::look::mix(ui.accent, WHITE, 0.35)
    };
    let glass = crate::look::theme().glass();
    let mut p = match drawn(theme.preset, glass) {
        Preset::Night => Palette {
            ground: ui.background,
            ground_alpha: 1.0,
            key: ui.raised,
            key_alpha: 1.0,
            special: ui.surface,
            accent: ui.accent,
            accent_light: light,
            text: ui.text,
            dim: ui.muted,
        },
        Preset::Paper => Palette {
            ground: PAPER,
            ground_alpha: 1.0,
            key: WRITING,
            key_alpha: 1.0,
            special: DOTS,
            accent: ui.accent,
            accent_light: ui.accent,
            text: INK,
            dim: PAPER_DIM,
        },
        Preset::Glass => Palette {
            ground: if night { NIGHT } else { crate::look::mix(ui.background, ui.surface, 0.4) },
            ground_alpha: 0.55,
            key: WHITE,
            key_alpha: 0.14,
            special: WHITE,
            accent: ui.accent,
            accent_light: light,
            text: ui.text,
            dim: ui.muted,
        },
    };
    if let Some(c) = theme.key.as_deref().and_then(parse_colour) {
        p.key = c;
    }
    if let Some(c) = theme.accent.as_deref().and_then(parse_colour) {
        p.accent = c;
        p.accent_light = c;
    }
    p.key_alpha = (p.key_alpha * theme.key_alpha as f32).clamp(0.05, 1.0);
    if theme.blur && glass {
        p.ground_alpha = p.ground_alpha.min(theme.tint as f32);
    }
    p
}

const GAP: f64 = 6.0; // between key caps
const RADIUS: f64 = crate::look::CORNER;
const BUTTON_W: f64 = 56.0;
const CHIP_W: f64 = 96.0;
const CHIP_MIN: f64 = 66.0;
const HANDLE: f64 = 44.0;
const NARROW: f64 = 320.0;

/// Something to draw (shared with the dock: [`crate::paint`]).
pub use crate::paint::Item;

/// How wide `text` is drawn at `size` (a guess without fonts).
fn wide(text: &str, size: f64) -> f64 {
    crate::glyphs::width(text, size).unwrap_or_else(|| text.chars().count() as f64 * size * 0.55)
}

/// The size `text` is drawn at to be whole in `room`: `size`, smaller where a key is narrow.
fn fitting(text: &str, size: f64, room: f64) -> f64 {
    let w = wide(text, size);
    if w <= room {
        size
    } else {
        // as the painter rounds the size, so this rounds it down
        (size * room / w * 2.0).floor() / 2.0
    }
}

/// A button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    /// Put the keyboard away.
    Hide,
    /// Open the menu.
    Menu,
    /// Close the menu.
    Close,
    /// A mode.
    Mode(Mode),
    /// The resize frame.
    Resize,
    /// Moving.
    Move,
    /// The number row on or off.
    Numbers,
    /// The Linux row on or off.
    CtrlRow,
    /// The next theme preset.
    Theme,
    /// The blur on or off.
    Blur,
    /// Resizing or moving done.
    Done,
    /// The adjustments as they started.
    Reset,
}

/// What a finger hits.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Hit {
    /// A key (its index in [`View::laid`]).
    Key(usize),
    /// A button.
    Button(Button),
    /// A suggestion.
    Suggest(usize),
    /// A handle (fkplace::drag's names: top, bottom, left, right,
    /// inner-left, inner-right, corner, move).
    Handle(&'static str),
    /// Beside the open menu's chips: it closes, nothing is typed.
    Beside,
    /// The keyboard's ground: nothing.
    Ground,
}

/// What the keyboard is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Adjust {
    /// Typing.
    #[default]
    No,
    /// The resize frame.
    Resize,
    /// Moving.
    Move,
}

/// The keyboard's state, as far as the picture goes.
pub struct State<'a> {
    /// The ids of the keys under a finger.
    pub pressed: &'a [String],
    /// Shift on (once).
    pub shift: bool,
    /// Caps lock.
    pub caps: bool,
    /// Ctrl, Alt, Super.
    pub mods: [Latch; 3],
    /// The function keys on.
    pub fnkeys: bool,
    /// The page.
    pub page: Page,
    /// The menu is open.
    pub menu: bool,
    /// Resizing, moving.
    pub adjust: Adjust,
    /// The suggestions (up to three).
    pub suggestions: &'a [String],
    /// The number row is on.
    pub numbers: bool,
    /// The Linux row is on.
    pub ctrl_row: bool,
    /// The theme (its preset's name on the Theme chip, the Blur chip lit).
    pub theme: &'a Theme,
    /// The mode in force.
    pub mode: Mode,
    /// The modes offered.
    pub offered: &'a [Mode],
    /// What a character key shows: (code, shifted) -> its character.
    pub label: &'a dyn Fn(u32, bool) -> String,
}

impl State<'_> {
    fn latch(&self, m: Modifier) -> Latch {
        match m {
            Modifier::Ctrl => self.mods[0],
            Modifier::Alt => self.mods[1],
            Modifier::Super => self.mods[2],
        }
    }
}

/// A part of the keyboard laid out: what to draw and where it is touched.
#[derive(Debug, Clone, Default)]
pub struct View {
    /// Front last (drawn in order).
    pub items: Vec<Item>,
    /// Touch areas, the first that holds the point wins.
    pub hits: Vec<(Rect, Hit)>,
    /// The keys.
    pub laid: Vec<Laid>,
    /// The background (the blur goes under it).
    pub ground: Rect,
}

impl View {
    /// What the point (screen-local) hits; None: outside the keyboard.
    pub fn hit(&self, x: f64, y: f64) -> Option<Hit> {
        self.hits.iter().find(|(r, _)| r.contains(x, y)).map(|(_, h)| *h)
    }
}

fn mode_name(m: Mode) -> &'static str {
    match m {
        Mode::Full => "Full",
        Mode::Split => "Split",
        Mode::Float => "Float",
    }
}

/// What a key shows: its character, or its sign.
pub fn key_label(key: &Key, st: &State) -> String {
    if let Some(cap) = key.cap {
        return cap.into();
    }
    match key.kind {
        Kind::Char => {
            let shift = key.shifted || (st.shift && st.page == Page::Letters);
            let text = (st.label)(key.code, shift);
            if text.is_empty() {
                (st.label)(key.code, false)
            } else {
                text
            }
        }
        Kind::Shift => "⇧".into(),
        Kind::Backspace => "⌫".into(),
        Kind::Enter => "⏎".into(),
        Kind::Page(Page::Symbols) => "!#1".into(),
        Kind::Page(Page::Letters) => "ABC".into(),
        _ => String::new(),
    }
}

/// The rectangle the keys and the toolbar take inside `s`'s background.
pub fn content(s: &Surface) -> Rect {
    Rect::new(s.x + s.inset.0, s.y + s.gap, s.w - s.inset.0 - s.inset.1, s.h - s.gap - s.nav - s.lift)
}

/// Whether the keys fill their whole screen: nowhere to move them to before they are smaller.
pub fn fills(s: &Surface) -> bool {
    !s.floating && s.y + s.gap < 1.0 && s.lift < 1.0 && s.inset == s.side_nav
}

/// The keyboard part `s` with `rows` (the whole keyboard's) and `split`
/// (the page split for two thumbs), in state `st`, coloured `p`.
pub fn view(
    s: &Surface,
    rows: &[Vec<Key>],
    split: &(Vec<Vec<Key>>, Vec<Vec<Key>>),
    st: &State,
    p: &Palette,
) -> View {
    let mut v = View::default();
    let whole = Rect::new(s.x, s.y, s.w, s.h);
    // the handle's strip under a docked keyboard stays see-through: the handle is drawn over
    // nothing (no ground, no blur: the owner found the glass there slow)
    let ground = Rect::new(
        s.x + s.side_nav.0,
        s.y,
        (s.w - s.side_nav.0 - s.side_nav.1).max(0.0),
        (s.h - s.nav).max(0.0),
    );
    v.ground = ground;
    let c = content(s);
    let (x0, y0, w) = (c.x, c.y, c.w);
    v.items.push(Item::Box {
        rect: ground,
        radius: if s.floating { RADIUS } else { 0.0 },
        fill: p.ground,
        alpha: p.ground_alpha,
        edge: None,
        skin: if s.floating { Skin::Sheet } else { Skin::Bar },
    });
    let grab = if s.floating { GRAB_H } else { 0.0 };
    let keys_top = y0 + BAR_H;
    let keys_h = c.h - BAR_H - grab;
    let (left_rows, right_rows) = split;
    v.laid = match s.part {
        Part::All => fkmodel::lay_out(rows, w, keys_top, keys_h)
            .into_iter()
            .map(|k| Laid { x: k.x + x0, ..k })
            .collect(),
        Part::Split => {
            fkmodel::lay_out_split(left_rows, right_rows, (x0, x0 + w), s.block_w, keys_top, keys_h)
        }
        Part::Left => fkmodel::lay_out_split(left_rows, &[], (x0, x0 + w), s.block_w, keys_top, keys_h),
        Part::Right => fkmodel::lay_out_split(&[], right_rows, (x0, x0 + w), s.block_w, keys_top, keys_h),
    };
    // Side by side: each screen's rows as high as the longer block's.
    if matches!(s.part, Part::Left | Part::Right) {
        let model = fkmodel::lay_out_split(left_rows, right_rows, (x0, x0 + w), s.block_w, keys_top, keys_h);
        for k in v.laid.iter_mut() {
            if let Some(m) = model.iter().find(|m| m.key.id == k.key.id) {
                k.y = m.y;
                k.h = m.h;
            }
        }
    }

    // -- the keys --
    for laid in &v.laid {
        let key = &laid.key;
        let cap = Rect::new(laid.x + GAP / 2.0, laid.y + GAP / 2.0, laid.w - GAP, laid.h - GAP);
        let pressed = st.pressed.contains(&key.id);
        let latch = match key.kind {
            Kind::Mod(m) => st.latch(m),
            Kind::Fn if st.fnkeys => Latch::Locked,
            Kind::Shift if st.caps => Latch::Locked,
            Kind::Shift if st.shift => Latch::Once,
            _ => Latch::Off,
        };
        let linux = matches!(key.kind, Kind::Mod(_) | Kind::Fn | Kind::Plain);
        if pressed || latch == Latch::Locked {
            v.items.push(Item::Box {
                rect: cap,
                radius: RADIUS,
                fill: p.accent,
                alpha: 1.0,
                edge: None,
                skin: Skin::On,
            });
        } else if !key.bare {
            let fill = if linux { p.special } else { p.key };
            v.items.push(Item::Box {
                rect: cap,
                radius: RADIUS,
                fill,
                alpha: p.key_alpha,
                edge: None,
                skin: Skin::Button,
            });
        }
        let text = key_label(key, st);
        if !text.is_empty() {
            let one = text.chars().count() == 1 && key.kind == Kind::Char;
            let size = if one {
                (laid.h * 0.42).clamp(14.0, 26.0)
            } else if linux {
                (laid.h * 0.36).clamp(11.0, 15.0)
            } else {
                (laid.h * 0.32).clamp(12.0, 20.0)
            };
            let size = fitting(&text, size, cap.w - 2.0);
            let colour = if latch == Latch::Once {
                p.accent_light
            } else if pressed || latch == Latch::Locked {
                crate::look::on(p.accent)
            } else {
                p.text
            };
            v.items.push(Item::Text { rect: cap, text, size, colour });
        }
        if let (Some((code, shifted)), Page::Letters) = (key.hint, st.page) {
            let hint = (st.label)(code, shifted);
            if !hint.is_empty() {
                let size = (laid.h * 0.2).clamp(8.0, 12.0);
                let corner = Rect::new(cap.x + cap.w - size * 1.4 - 2.0, cap.y + 2.0, size * 1.4, size * 1.4);
                v.items.push(Item::Text { rect: corner, text: hint, size, colour: p.dim });
            }
        }
    }

    // -- the toolbar and the menu --
    let bar_h = BAR_H - 8.0;
    let mut bar: Vec<(Rect, Button)> = Vec::new();
    let mut chip_rows = 0;
    if st.adjust == Adjust::No && !st.menu {
        let (mut left, mut right) = (x0 + 6.0, x0 + w - 6.0);
        if s.hide {
            bar.push((Rect::new(left, y0 + 4.0, BUTTON_W, bar_h), Button::Hide));
            left += BUTTON_W + 8.0;
        }
        if s.menu {
            bar.push((Rect::new(right - BUTTON_W, y0 + 4.0, BUTTON_W, bar_h), Button::Menu));
            right -= BUTTON_W + 8.0;
        }
        if !st.suggestions.is_empty() && (s.menu || s.part == Part::All) && right > left {
            let slot = (right - left) / st.suggestions.len() as f64;
            for (i, word) in st.suggestions.iter().enumerate() {
                let r = Rect::new(left + i as f64 * slot, y0 + 4.0, slot - 6.0, bar_h);
                v.items.push(Item::Text {
                    rect: r,
                    text: crate::dockview::cut(word, r.w, 15.0),
                    size: 15.0,
                    colour: if i == 0 { p.text } else { p.dim },
                });
                v.hits.push((r, Hit::Suggest(i)));
            }
        }
    } else if st.menu {
        let mut chips: Vec<Button> = st.offered.iter().map(|m| Button::Mode(*m)).collect();
        chips.extend([
            Button::Resize,
            Button::Move,
            Button::Numbers,
            Button::CtrlRow,
            Button::Theme,
            Button::Blur,
        ]);
        bar.push((Rect::new(x0 + w - BUTTON_W - 6.0, y0 + 4.0, BUTTON_W, bar_h), Button::Close));
        if w < NARROW {
            let cw = (w - 24.0 - 8.0) / 2.0;
            for (i, chip) in chips.iter().enumerate() {
                let r = Rect::new(
                    x0 + 12.0 + (i % 2) as f64 * (cw + 8.0),
                    y0 + BAR_H + 6.0 + (i / 2) as f64 * (bar_h + 8.0),
                    cw,
                    bar_h,
                );
                bar.push((r, *chip));
            }
            chip_rows = chips.len().div_ceil(2) + 1;
        } else {
            // as many in the toolbar as fit, the rest in rows over the keys
            let room = w - BUTTON_W - 18.0;
            let per_row = (((room + 6.0) / (CHIP_MIN + 6.0)).floor() as usize).clamp(1, chips.len());
            let cw = ((room - 6.0 * (per_row as f64 - 1.0)) / per_row as f64).min(84.0);
            for (i, chip) in chips.iter().enumerate() {
                let (row, col) = (i / per_row, i % per_row);
                let y = y0 + 4.0 + row as f64 * (bar_h + 8.0);
                bar.push((Rect::new(x0 + 6.0 + col as f64 * (cw + 6.0), y, cw, bar_h), *chip));
            }
            chip_rows = chips.len().div_ceil(per_row);
        }
    }
    if st.menu && chip_rows > 1 {
        // the chips over the keys: the keys dimmed under them
        v.items.push(Item::Box {
            rect: Rect::new(x0, keys_top, w, keys_h),
            radius: 0.0,
            fill: p.ground,
            alpha: 0.88,
            edge: None,
            skin: Skin::Plain,
        });
    }
    for (r, b) in &bar {
        let on = *b == Button::Mode(st.mode)
            || (*b == Button::Numbers && st.numbers)
            || (*b == Button::CtrlRow && st.ctrl_row)
            || (*b == Button::Blur && st.theme.blur);
        let fill = if on { p.accent } else { p.special };
        // as see-through as the keys (Glass: white at a fifth, the text readable on it)
        let alpha = if on { 1.0 } else { (p.key_alpha * 1.6).min(1.0) };
        let skin = if on { Skin::On } else { Skin::Button };
        v.items.push(Item::Box { rect: *r, radius: RADIUS, fill, alpha, edge: None, skin });
        let text = match b {
            Button::Hide => "⌄".to_string(),
            Button::Menu => "⋯".into(),
            Button::Close => "✕".into(),
            Button::Mode(m) => mode_name(*m).into(),
            Button::Resize => "Resize".into(),
            Button::Move => "Move".into(),
            Button::Numbers => "123".into(),
            Button::CtrlRow => "Ctrl".into(),
            Button::Theme => match st.theme.preset {
                Preset::Night => "Night".into(),
                Preset::Paper => "Paper".into(),
                Preset::Glass => "Glass".into(),
            },
            Button::Blur => "Blur".into(),
            Button::Done => "Done".into(),
            Button::Reset => "Reset".into(),
        };
        let size = if text.chars().count() == 1 { 17.0 } else { 13.0 };
        let size = fitting(&text, size, r.w - 4.0);
        let colour = if on { crate::look::on(p.accent) } else { p.text };
        v.items.push(Item::Text { rect: *r, text, size, colour });
        v.hits.push((*r, Hit::Button(*b)));
    }

    // -- a floating keyboard's grab bar --
    if s.floating {
        let g = Rect::new(s.x, s.y + s.h - GRAB_H, s.w, GRAB_H);
        v.items.push(Item::Box {
            rect: Rect::new(s.x + s.w / 2.0 - 30.0, g.y + g.h / 2.0 - 2.5, 60.0, 5.0),
            radius: 2.5,
            fill: p.dim,
            alpha: 1.0,
            edge: None,
            skin: Skin::Plain,
        });
        if st.adjust == Adjust::No {
            v.hits.push((g, Hit::Handle("move")));
        }
    }

    // -- resizing, moving: over the keys' area --
    if st.adjust != Adjust::No {
        v.hits.clear();
        v.items.push(Item::Box {
            rect: whole,
            radius: 0.0,
            fill: p.ground,
            alpha: 0.72,
            edge: None,
            skin: Skin::Plain,
        });
        v.items.push(Item::Box {
            rect: c.inset(2.0),
            radius: RADIUS,
            fill: p.ground,
            alpha: 0.0,
            edge: Some((2.0, p.accent_light)),
            skin: Skin::Plain,
        });
        let by = c.y + c.h / 2.0 - BAR_H / 2.0;
        let bw = CHIP_W.min((w - 24.0) / 2.0);
        let moving = st.adjust == Adjust::Move;
        let buttons = if moving {
            vec![(Rect::new(x0 + w / 2.0 - bw / 2.0, by, bw, BAR_H), Button::Done)]
        } else {
            vec![
                (Rect::new(x0 + w / 2.0 - bw - 4.0, by, bw, BAR_H), Button::Reset),
                (Rect::new(x0 + w / 2.0 + 4.0, by, bw, BAR_H), Button::Done),
            ]
        };
        let hint = match (moving, s.floating) {
            (true, _) if fills(s) => "It fills the screen: make it smaller first (Resize)",
            (true, _) => "✥  Drag to move the keyboard",
            (_, true) => "✥  Drag the corner to resize, the rest to move",
            _ if fills(s) => "Drag an edge in, then move it by its middle",
            _ => "✥  Drag the edges to resize, the middle to move",
        };
        v.items.push(Item::Text {
            rect: Rect::new(x0, by - 34.0, w, 28.0),
            text: hint.into(),
            size: fitting(hint, 13.0, w - 8.0),
            colour: p.text,
        });
        for (r, b) in &buttons {
            let fill = if *b == Button::Done { p.accent } else { p.special };
            let alpha = if *b == Button::Done { 1.0 } else { (p.key_alpha * 1.6).min(1.0) };
            let skin = if *b == Button::Done { Skin::On } else { Skin::Button };
            v.items.push(Item::Box { rect: *r, radius: RADIUS, fill, alpha, edge: None, skin });
            let text = match (b, moving) {
                (Button::Done, true) => "Done",
                (Button::Done, false) => "OK",
                _ => "Reset",
            };
            let colour = if *b == Button::Done { crate::look::on(p.accent) } else { p.text };
            v.items.push(Item::Text { rect: *r, text: text.into(), size: 13.0, colour });
            v.hits.push((*r, Hit::Button(*b)));
        }
        if moving {
            v.hits.push((whole, Hit::Handle("move")));
        } else {
            for (name, r, bar) in handles(s) {
                v.items.push(Item::Box {
                    rect: bar,
                    radius: 3.0,
                    fill: p.accent_light,
                    alpha: 1.0,
                    edge: None,
                    skin: Skin::Plain,
                });
                v.hits.push((r, Hit::Handle(name)));
            }
            // between them it moves
            v.hits.push((whole, Hit::Handle("move")));
        }
    }

    // -- the rest: the menu open (beside its chips), the keys, a floating toolbar --
    if st.adjust == Adjust::No {
        if st.menu {
            v.hits.push((whole, Hit::Beside));
        } else {
            for (i, laid) in v.laid.iter().enumerate() {
                v.hits.push((Rect::new(laid.x, laid.y, laid.w, laid.h), Hit::Key(i)));
            }
            if s.floating {
                v.hits.push((Rect::new(s.x, s.y, s.w, BAR_H), Hit::Handle("move")));
            }
        }
        v.hits.push((whole, Hit::Ground));
    }
    v
}

/// The resize handles of `s`: (name, where a finger takes it, the bar drawn),
/// on the edges of its keys' area.
pub fn handles(s: &Surface) -> Vec<(&'static str, Rect, Rect)> {
    if s.floating {
        let (x0, y0, w, h) = (s.x, s.y, s.w, s.h);
        let r = Rect::new(x0 + w - HANDLE, y0 + h - HANDLE - GRAB_H, HANDLE, HANDLE);
        return vec![("corner", r, Rect::new(x0 + w - 26.0, y0 + h - GRAB_H - 26.0, 18.0, 18.0))];
    }
    let c = content(s);
    let (x0, y0, w, h) = (c.x, c.y, c.w, c.h);
    let side = HANDLE / 2.0 + 6.0;
    let mid = y0 + h / 2.0 - HANDLE;
    let vbar = |x: f64| Rect::new(x, y0 + h / 2.0 - 30.0, 6.0, 60.0);
    let mut out = vec![
        (
            "top",
            Rect::new(x0 + w / 2.0 - 60.0, y0, 120.0, side),
            Rect::new(x0 + w / 2.0 - 40.0, y0 + 6.0, 80.0, 6.0),
        ),
        (
            "bottom",
            Rect::new(x0 + w / 2.0 - 60.0, y0 + h - side, 120.0, side),
            Rect::new(x0 + w / 2.0 - 40.0, y0 + h - 12.0, 80.0, 6.0),
        ),
    ];
    let edge_l = ("left", Rect::new(x0, mid, side, HANDLE * 2.0), vbar(x0 + 6.0));
    let edge_r = ("right", Rect::new(x0 + w - side, mid, side, HANDLE * 2.0), vbar(x0 + w - 12.0));
    let inner_l = |x: f64| ("inner-left", Rect::new(x, mid, side, HANDLE * 2.0), vbar(x + side / 2.0 - 3.0));
    let inner_r =
        |x: f64| ("inner-right", Rect::new(x - side, mid, side, HANDLE * 2.0), vbar(x - side / 2.0 - 3.0));
    match s.part {
        Part::All => out.extend([edge_l, edge_r]),
        Part::Split => out.extend([edge_l, inner_l(x0 + s.block_w), inner_r(x0 + w - s.block_w), edge_r]),
        Part::Left => out.extend([edge_l, inner_l(x0 + s.block_w)]),
        Part::Right => out.extend([inner_r(x0 + w - s.block_w), edge_r]),
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fkmodel::{rows, split_rows, Opts};
    use crate::fkplace::{default_tweak, surfaces, Context, Nav, Panel, Tweak};

    fn us(code: u32, shifted: bool) -> String {
        let s = match code {
            16 => "q",
            25 => "p",
            30 => "a",
            2 => "1",
            _ => "x",
        };
        if shifted && code == 2 {
            "!".into()
        } else if shifted {
            s.to_uppercase()
        } else {
            s.into()
        }
    }

    fn opts() -> Opts {
        Opts { numbers: true, fnkeys: false, ctrl_row: false }
    }

    fn state<'a>(
        pressed: &'a [String],
        adjust: Adjust,
        menu: bool,
        theme: &'a Theme,
        label: &'a dyn Fn(u32, bool) -> String,
    ) -> State<'a> {
        State {
            pressed,
            shift: false,
            caps: false,
            mods: [Latch::Off; 3],
            fnkeys: false,
            page: Page::Letters,
            menu,
            adjust,
            suggestions: &[],
            numbers: true,
            ctrl_row: false,
            theme,
            mode: Mode::Split,
            offered: &[Mode::Full, Mode::Split, Mode::Float],
            label,
        }
    }

    fn stacked() -> Vec<Panel> {
        vec![
            Panel { name: "DSI-1".into(), x: 0.0, y: 538.0, w: 757.0, h: 538.0 },
            Panel { name: "DSI-2".into(), x: 0.0, y: 0.0, w: 757.0, h: 538.0 },
        ]
    }

    fn wide_split(t: Tweak) -> Surface {
        surfaces(&stacked(), None, Mode::Split, &t).0.remove(0)
    }

    fn base() -> Tweak {
        Tweak { height: 0.6, ..default_tweak(Context::Stacked) }
    }

    fn render(s: &Surface, st: &State, o: Opts) -> View {
        view(s, &rows(Page::Letters, o), &split_rows(Page::Letters, o), st, &palette(st.theme))
    }

    #[test]
    fn no_glass_where_the_theme_has_none() {
        assert_eq!(drawn(Preset::Glass, false), Preset::Night);
        assert_eq!(drawn(Preset::Glass, true), Preset::Glass);
        assert_eq!(drawn(Preset::Paper, false), Preset::Paper, "chosen for itself");
    }

    #[test]
    fn the_split_keyboard_its_keys_and_its_hints() {
        let s = wide_split(base());
        let theme = Theme::default();
        let v = render(&s, &state(&[], Adjust::No, false, &theme, &us), opts());
        let q = v.laid.iter().position(|k| k.key.code == 16).unwrap();
        let (qx, qy) = (v.laid[q].x + 5.0, v.laid[q].y + 5.0);
        assert_eq!(v.hit(qx, qy), Some(Hit::Key(q)));
        assert!(v.items.iter().any(|i| matches!(i, Item::Text { text, .. } if text == "!")), "the hint on A");
        assert_eq!(v.hit(s.x + s.w / 2.0, s.y + s.h / 2.0), Some(Hit::Ground));
        // the put-away button in the toolbar; the handle's strip takes no touch of the keyboard's
        assert!(v.hits.iter().any(|(r, h)| *h == Hit::Button(Button::Hide) && r.y < s.y + s.h - s.nav));
        assert_ne!(v.hit(s.x + s.w - 20.0, s.y + s.h - 4.0), Some(Hit::Button(Button::Hide)));
        assert!(v.laid.iter().all(|k| k.y + k.h <= s.y + s.h - s.nav + 1e-9));
    }

    #[test]
    fn the_handle_strip_at_a_side_is_see_through_too() {
        // stacked: the handle runs down the right side (the absolute bottom); no ground there
        let (s, _) = crate::fkplace::surfaces_with(&stacked(), None, Mode::Full, &base(), |_| {
            crate::fkplace::Nav::Right
        });
        let s = &s[0];
        let theme = Theme::default();
        let v = render(s, &state(&[], Adjust::No, false, &theme, &us), opts());
        assert_eq!(v.ground.x + v.ground.w, s.x + s.w - crate::fkplace::NAV_H);
        assert_eq!(v.ground.y + v.ground.h, s.y + s.h);
    }

    #[test]
    fn lifted_and_indented_the_background_still_covers_to_the_edges() {
        let s = wide_split(Tweak { bottom: 37.0, left: 30.0, right: 20.0, ..base() });
        let theme = Theme::default();
        let v = render(&s, &state(&[], Adjust::No, false, &theme, &us), opts());
        // the background: the whole width, down to the handle's strip (see-through)
        assert_eq!((v.ground.x, v.ground.w, v.ground.y + v.ground.h), (0.0, 757.0, 538.0 - s.nav));
        assert!(matches!(v.items[0], Item::Box { rect, alpha, .. } if rect == v.ground && alpha == 1.0));
        // the keys inside it, indented and lifted
        let q = v.laid.iter().find(|k| k.key.code == 16).unwrap();
        let p = v.laid.iter().find(|k| k.key.code == 25).unwrap();
        assert!((q.x - 30.0).abs() < 1e-9 && (p.x + p.w - (757.0 - 20.0)).abs() < 1e-9);
        let bottom = v.laid.iter().map(|k| k.y + k.h).fold(0.0, f64::max);
        assert!((bottom - (538.0 - s.nav - 37.0)).abs() < 1e-6);
        // under the lift: the ground, not the app
        assert_eq!(v.hit(300.0, 538.0 - s.nav - 10.0), Some(Hit::Ground));
    }

    #[test]
    fn the_menu_wraps_resize_and_move() {
        let s = wide_split(base());
        let theme = Theme::default();
        let v = render(&s, &state(&[], Adjust::No, true, &theme, &us), opts());
        let chips: Vec<Hit> = v.hits.iter().map(|(_, h)| *h).collect();
        for b in [
            Button::Mode(Mode::Full),
            Button::Mode(Mode::Split),
            Button::Resize,
            Button::Move,
            Button::Numbers,
            Button::CtrlRow,
            Button::Theme,
            Button::Blur,
            Button::Close,
        ] {
            assert!(chips.contains(&Hit::Button(b)), "{b:?}");
        }
        assert!(v.hits.iter().all(|(r, _)| r.x >= 0.0 && r.x + r.w <= 757.0 + 1e-9), "the chips fit");
        let v = render(&s, &state(&[], Adjust::Resize, false, &theme, &us), opts());
        let names: Vec<_> =
            v.hits.iter().filter_map(|(_, h)| if let Hit::Handle(n) = h { Some(*n) } else { None }).collect();
        assert_eq!(names, vec!["top", "bottom", "left", "inner-left", "inner-right", "right", "move"]);
        // the owner, 2026-12-13: "Add an ability to 'move' the entire keyboard during customisation
        // too": by its middle, the edges and the buttons still their own
        assert_eq!(v.hit(s.x + 150.0, s.y + 60.0), Some(Hit::Handle("move")));
        assert_eq!(v.hit(s.x + 757.0 / 2.0, content(&s).y + 4.0), Some(Hit::Handle("top")));
        let v = render(&s, &state(&[], Adjust::Move, false, &theme, &us), opts());
        assert_eq!(v.hit(s.x + 30.0, s.y + 60.0), Some(Hit::Handle("move")));
    }

    #[test]
    fn a_pressed_key_and_a_locked_ctrl_light_up() {
        let s = wide_split(base());
        let theme = Theme::default();
        let pressed = vec!["k16".to_string()];
        let mut st = state(&pressed, Adjust::No, false, &theme, &us);
        st.mods = [Latch::Locked, Latch::Once, Latch::Off];
        st.ctrl_row = true;
        let o = Opts { ctrl_row: true, ..opts() };
        let v = render(&s, &st, o);
        let p = palette(&theme);
        let lit = |id: &str| {
            let k = v.laid.iter().find(|k| k.key.id == id).unwrap();
            v.items.iter().any(
                |i| matches!(i, Item::Box { rect, fill, .. } if *fill == p.accent && rect.contains(k.x + 5.0, k.y + 5.0)),
            )
        };
        assert!(lit("k16") && lit("ctrl") && !lit("alt"));
        assert!(v.items.iter().any(
            |i| matches!(i, Item::Text { text, colour, .. } if text == "Alt" && *colour == p.accent_light)
        ));
    }

    #[test]
    fn text_on_the_accent_follows_its_lightness() {
        // a light accent (Affluent dark's) takes dark text, a deep one (Affluent's) white
        let s = wide_split(base());
        for (accent, want) in [("#60CDFF", crate::look::BLACK), ("#005FB8", crate::look::WHITE)] {
            let theme = Theme { accent: Some(accent.into()), ..Theme::default() };
            let v = render(&s, &state(&[], Adjust::Move, false, &theme, &us), opts());
            assert!(
                v.items.iter().any(
                    |i| matches!(i, Item::Text { text, colour, .. } if text == "Done" && *colour == want)
                ),
                "{accent}"
            );
        }
    }

    #[test]
    fn glass_menu_chips_stay_see_through() {
        let s = wide_split(base());
        let theme = Theme { preset: Preset::Glass, blur: true, ..Theme::default() };
        let v = render(&s, &state(&[], Adjust::No, true, &theme, &us), opts());
        let resize = v.hits.iter().find(|(_, h)| *h == Hit::Button(Button::Resize)).unwrap().0;
        let chip = v.items.iter().find(|i| matches!(i, Item::Box { rect, .. } if *rect == resize)).unwrap();
        assert!(matches!(chip, Item::Box { alpha, .. } if *alpha < 0.5), "{chip:?}");
    }

    #[test]
    fn themes() {
        // the default theme is the interface's colours (Affluent's light ground at first), Paper paper's
        let night = palette(&Theme::default());
        let paper = palette(&Theme { preset: Preset::Paper, ..Theme::default() });
        assert_eq!(night.ground, crate::look::palette().background);
        assert!(paper.ground[0] > 0.9);
        let glass = palette(&Theme { preset: Preset::Glass, blur: true, tint: 0.3, ..Theme::default() });
        assert!(glass.ground_alpha <= 0.3 && glass.key_alpha < 0.5);
        let mine = palette(&Theme {
            key: Some("#336699".into()),
            accent: Some("#ff0000".into()),
            key_alpha: 0.5,
            ..Theme::default()
        });
        assert_eq!((mine.key, mine.accent, mine.key_alpha), ([0.2, 0.4, 0.6], [1.0, 0.0, 0.0], 0.5));
    }

    #[test]
    fn side_by_side_the_right_screen_has_the_right_block_at_its_edge() {
        let panels = vec![
            Panel { name: "DSI-1".into(), x: 0.0, y: 0.0, w: 538.0, h: 757.0 },
            Panel { name: "DSI-2".into(), x: 564.0, y: 0.0, w: 538.0, h: 757.0 },
        ];
        let (s, _) = surfaces(&panels, Some("DSI-1"), Mode::Split, &default_tweak(Context::Book));
        let theme = Theme::default();
        let st = state(&[], Adjust::No, false, &theme, &us);
        let right = render(&s[1], &st, opts());
        let left = render(&s[0], &st, opts());
        let p = right.laid.iter().find(|k| k.key.code == 25).unwrap();
        assert!((p.x + p.w - 538.0).abs() < 1e-9);
        assert!(right.laid.iter().all(|k| k.key.code != 16));
        assert_eq!(left.laid[0].h, right.laid[0].h); // one key size on both screens
    }

    /// Every way the phone is held: its panels, where the taskbar is there.
    fn held() -> Vec<(Context, Vec<Panel>, Nav)> {
        let p = |name: &str, x: f64, y: f64, w: f64, h: f64| Panel { name: name.into(), x, y, w, h };
        vec![
            (Context::Tall, vec![p("DSI-1", 0.0, 0.0, 538.0, 757.0)], Nav::Bottom),
            (Context::Wide, vec![p("DSI-1", 0.0, 0.0, 757.0, 538.0)], Nav::Right),
            (Context::Wide, vec![p("DSI-1", 0.0, 0.0, 757.0, 538.0)], Nav::Left),
            (
                Context::Book,
                vec![p("DSI-1", 0.0, 0.0, 538.0, 757.0), p("DSI-2", 564.0, 0.0, 538.0, 757.0)],
                Nav::Bottom,
            ),
            (Context::Stacked, stacked(), Nav::Right),
            (Context::Stacked, stacked(), Nav::Left),
        ]
    }

    /// As it starts, as the owner had it (2026-12-13), and as far as its handles go.
    fn adjusted(ctx: Context, (w, h): (f64, f64)) -> Vec<Tweak> {
        let t = default_tweak(ctx);
        let pull = |mode, name, by| crate::fkplace::drag(&t, ctx, mode, name, by, (w, h), 0.0);
        let mut all = vec![
            t,
            Tweak { height: 0.68, bottom: 63.8, half: 0.36, ..t },
            Tweak { height: 0.42, left: 131.2, half: 0.74, ..t },
            Tweak { left: 100.0, right: 140.0, ..t },
            Tweak { fx: 0.0, fy: 0.0, fw: 1.0, ..t },
            Tweak { fx: 9999.0, fy: 9999.0, fw: 9999.0, ..t },
        ];
        for mode in [Mode::Full, Mode::Split] {
            for (name, by) in [
                ("top", (0.0, 9999.0)),
                ("top", (0.0, -9999.0)),
                ("bottom", (0.0, -9999.0)),
                ("left", (9999.0, 0.0)),
                ("right", (-9999.0, 0.0)),
                ("inner-left", (9999.0, 0.0)),
                ("inner-left", (-9999.0, 0.0)),
            ] {
                all.push(pull(mode, name, by));
            }
        }
        all
    }

    #[test]
    fn no_key_is_cut_off_however_the_phone_is_held() {
        // the owner, 2026-12-13: "keyboard in portrait has cut off keys". Every key whole, clear
        // of the taskbar and of its neighbours, its name inside it
        let theme = Theme::default();
        let words = ["internationally".to_string(), "international".to_string(), "internet".to_string()];
        let mut wrong = std::collections::BTreeSet::new();
        for (ctx, panels, nav) in held() {
            let size = (panels[0].w, panels[0].h);
            for (mode, t) in crate::fkplace::modes(ctx)
                .into_iter()
                .flat_map(|m| adjusted(ctx, size).into_iter().map(move |t| (m, t)))
            {
                for depth in [crate::fkplace::NAV_H, crate::taskbar::THICK] {
                    let at = |_: &str| (nav, depth);
                    let (parts, _) = crate::fkplace::surfaces_clear(&panels, Some("DSI-1"), mode, &t, at);
                    for (bits, page) in (0..8).flat_map(|b| [(b, Page::Letters), (b, Page::Symbols)]) {
                        let o = Opts { numbers: bits & 1 > 0, fnkeys: bits & 2 > 0, ctrl_row: bits & 4 > 0 };
                        let doing = [
                            (Adjust::No, false),
                            (Adjust::No, true),
                            (Adjust::Resize, false),
                            (Adjust::Move, false),
                        ];
                        for (s, (adjust, menu)) in parts.iter().flat_map(|s| doing.map(|d| (s, d))) {
                            let mut st = state(&[], adjust, menu, &theme, &us);
                            (st.page, st.fnkeys, st.ctrl_row) = (page, o.fnkeys, o.ctrl_row);
                            st.suggestions = &words;
                            let v = view(s, &rows(page, o), &split_rows(page, o), &st, &palette(&theme));
                            // what the taskbar leaves of the screen
                            let room = match nav {
                                Nav::Left => Rect::new(depth, 0.0, size.0 - depth, size.1),
                                Nav::Right => Rect::new(0.0, 0.0, size.0 - depth, size.1),
                                _ => Rect::new(0.0, 0.0, size.0, size.1 - depth),
                            };
                            let within = |r: Rect| {
                                r.x >= room.x - 1e-6
                                    && r.y >= room.y - 1e-6
                                    && r.x + r.w <= room.x + room.w + 1e-6
                                    && r.y + r.h <= room.y + room.h + 1e-6
                            };
                            let c = content(s);
                            let at = format!("{ctx:?} {mode:?} {:?} {nav:?}", s.part);
                            let rect = |k: &Laid| Rect::new(k.x, k.y, k.w, k.h);
                            for k in &v.laid {
                                let r = rect(k);
                                if !within(r) || r.x < c.x - 1e-6 || r.x + r.w > c.x + c.w + 1e-6 {
                                    wrong.insert(format!("{at}: {} cut off", k.key.id));
                                }
                                if r.w - GAP < 8.0 || r.h - GAP < 8.0 {
                                    wrong.insert(format!("{at}: {} {:.0}x{:.0}", k.key.id, r.w, r.h));
                                }
                            }
                            for (i, a) in v.laid.iter().enumerate() {
                                for b in &v.laid[i + 1..] {
                                    if rect(a).intersect(rect(b)).is_some_and(|x| x.w > 1e-6 && x.h > 1e-6) {
                                        wrong.insert(format!("{at}: {} over {}", a.key.id, b.key.id));
                                    }
                                }
                            }
                            for (r, hit) in &v.hits {
                                if matches!(hit, Hit::Button(_) | Hit::Suggest(_)) && !within(*r) {
                                    wrong.insert(format!("{at}: {hit:?} cut off"));
                                }
                            }
                            for item in &v.items {
                                if let Item::Text { rect, text, size, .. } = item {
                                    if wide(text, *size) > rect.w + 1e-6 {
                                        wrong.insert(format!("{at}: {text:?} wider than its place"));
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        let all: Vec<_> = wrong.iter().take(60).cloned().collect();
        assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), all.join("\n"));
    }
}
