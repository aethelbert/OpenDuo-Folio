//! What Folio's on-screen keyboard shows, and where a finger hits it (pure):
//! a list of rounded boxes and texts for the renderer ([`crate::fkstate`]
//! draws them with [`crate::fx`]'s box shader and [`crate::glyphs`]), and
//! the touch areas, in the screen's own logical px.
//!
//! As the Fold's keyboard: dark keys with their letter and, small in a
//! corner, the sign they type when held; Shift, the page key, Backspace and
//! Return without a cap; the toolbar over the keys (the suggestions, the
//! menu); docked at the bottom, a strip under the keys with the handle and
//! the put-away button. The menu offers the modes, Resize, Move and the
//! number row. Resize shows the keyboard's frame with a handle on each side
//! (Split: the blocks' inner edges too; floating: its corner); Move lets a
//! drag anywhere move it.

use crate::fkmodel::{self, Key, Kind, Laid, Page, BAR_H};
use crate::fkplace::{Mode, Part, Surface, GRAB_H};
use crate::overview::Rect;

/// Straight RGB (Folio's tokens).
pub type Rgb = [f32; 3];

const fn rgb(hex: u32) -> Rgb {
    [((hex >> 16) & 0xff) as f32 / 255.0, ((hex >> 8) & 0xff) as f32 / 255.0, (hex & 0xff) as f32 / 255.0]
}

/// OLED black: the keyboard's ground.
pub const OFF: Rgb = rgb(0x050810);
/// A key's cap.
pub const RAISED: Rgb = rgb(0x263152);
/// A button, a capless key pressed.
pub const SLAB: Rgb = rgb(0x1B2440);
/// Pressed, the mode in force.
pub const TIDE: Rgb = rgb(0x2E7D74);
/// Shift on, the frame of Resize and Move.
pub const TIDE_LIGHT: Rgb = rgb(0x4FC3B5);
/// Text.
pub const TEXT: Rgb = rgb(0xEEF1F7);
/// Hints, the handle, a second suggestion.
pub const MIST: Rgb = rgb(0xA3ADC2);

const GAP: f64 = 6.0; // between key caps
const RADIUS: f64 = 5.0;
const BUTTON_W: f64 = 56.0;
const CHIP_W: f64 = 96.0;
const HANDLE: f64 = 44.0;
const NARROW: f64 = 320.0;
/// The handle's pill (the shell's: tokens.px(112) x tokens.px(5)).
const PILL: (f64, f64) = (139.0, 6.0);

/// Something to draw.
#[derive(Debug, Clone, PartialEq)]
pub enum Item {
    /// A rounded box; `edge`: a border of that width and colour, unfilled.
    Box { rect: Rect, radius: f64, fill: Rgb, alpha: f32, edge: Option<(f64, Rgb)> },
    /// Text centred in `rect`, `size` px high.
    Text { rect: Rect, text: String, size: f64, colour: Rgb },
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
    /// Shift on (once), and caps.
    pub shift: bool,
    /// Caps lock.
    pub caps: bool,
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
    /// The mode in force, and those offered.
    pub mode: Mode,
    /// The modes offered.
    pub offered: &'a [Mode],
    /// What a character key shows: (code, shifted) -> its character.
    pub label: &'a dyn Fn(u32, bool) -> String,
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
        Kind::Space => String::new(),
        Kind::Page(Page::Symbols) => "!#1".into(),
        Kind::Page(Page::Letters) => "ABC".into(),
        Kind::Gap => String::new(),
    }
}

/// The keyboard part `s` with `rows` (the whole keyboard's) and `split`
/// (the page split for two thumbs), in state `st`.
pub fn view(s: &Surface, rows: &[Vec<Key>], split: &(Vec<Vec<Key>>, Vec<Vec<Key>>), st: &State) -> View {
    let mut v = View::default();
    let (x0, y0, w, h) = (s.x, s.y, s.w, s.h);
    let whole = Rect::new(x0, y0, w, h);
    v.items.push(Item::Box {
        rect: whole,
        radius: if s.floating { 14.0 } else { 0.0 },
        fill: OFF,
        alpha: 1.0,
        edge: None,
    });
    let grab = if s.floating { GRAB_H } else { 0.0 };
    let keys_top = y0 + BAR_H;
    let keys_h = h - BAR_H - grab - s.nav;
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
    // the rows of the other block count for the row height: the same keys on both screens
    if matches!(s.part, Part::Left | Part::Right) {
        let n = left_rows.len().max(right_rows.len()).max(1) as f64;
        let row_h = keys_h / n;
        for k in v.laid.iter_mut() {
            let r = ((k.y - keys_top) / k.h).round();
            k.y = keys_top + r * row_h;
            k.h = row_h;
        }
    }

    // -- the keys --
    for laid in &v.laid {
        let key = &laid.key;
        let cap = Rect::new(laid.x + GAP / 2.0, laid.y + GAP / 2.0, laid.w - GAP, laid.h - GAP);
        let pressed = st.pressed.contains(&key.id);
        let caps_on = key.kind == Kind::Shift && st.caps;
        if !key.bare || pressed || caps_on {
            let fill = if pressed || caps_on {
                TIDE
            } else if key.bare {
                SLAB
            } else {
                RAISED
            };
            v.items.push(Item::Box { rect: cap, radius: RADIUS, fill, alpha: 1.0, edge: None });
        }
        let text = key_label(key, st);
        if !text.is_empty() {
            let one = text.chars().count() == 1 && key.kind == Kind::Char;
            let size =
                if one { (laid.h * 0.42).clamp(14.0, 26.0) } else { (laid.h * 0.32).clamp(12.0, 20.0) };
            let colour = if key.kind == Kind::Shift && st.shift && !st.caps { TIDE_LIGHT } else { TEXT };
            v.items.push(Item::Text { rect: cap, text, size, colour });
        }
        if let (Some((code, shifted)), Page::Letters) = (key.hint, st.page) {
            let hint = (st.label)(code, shifted);
            if !hint.is_empty() {
                let size = (laid.h * 0.2).clamp(8.0, 12.0);
                let corner = Rect::new(cap.x + cap.w - size * 1.4 - 2.0, cap.y + 2.0, size * 1.4, size * 1.4);
                v.items.push(Item::Text { rect: corner, text: hint, size, colour: MIST });
            }
        }
    }

    // -- the handle's strip: the handle, the put-away button (as the Fold) --
    let mut hide_in_strip = false;
    if s.nav > 0.0 {
        let strip = Rect::new(x0, y0 + h - s.nav, w, s.nav);
        // where the shell's own handle is, on each screen the keyboard covers
        v.items.push(Item::Box {
            rect: Rect::new(
                x0 + w / 2.0 - PILL.0 / 2.0,
                strip.y + strip.h / 2.0 - PILL.1 / 2.0,
                PILL.0,
                PILL.1,
            ),
            radius: 3.0,
            fill: MIST,
            alpha: 0.75,
            edge: None,
        });
        if s.hide {
            hide_in_strip = true;
            let r = Rect::new(x0 + w - 48.0, strip.y - 4.0, 44.0, strip.h + 4.0);
            let r = if matches!(s.part, Part::Left) {
                Rect::new(x0 + 4.0, strip.y - 4.0, 44.0, strip.h + 4.0)
            } else {
                r
            };
            v.items.push(Item::Text { rect: r, text: "⌄".into(), size: 18.0, colour: MIST });
            v.hits.push((r, Hit::Button(Button::Hide)));
        }
    }

    // -- the toolbar --
    let bar_h = BAR_H - 8.0;
    let mut bar: Vec<(Rect, Button)> = Vec::new();
    if st.adjust == Adjust::No && !st.menu {
        let (mut left, mut right) = (x0 + 6.0, x0 + w - 6.0);
        if s.hide && !hide_in_strip {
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
                    text: word.clone(),
                    size: 15.0,
                    colour: if i == 0 { TEXT } else { MIST },
                });
                v.hits.push((r, Hit::Suggest(i)));
            }
        }
    } else if st.menu {
        let mut chips: Vec<Button> = st.offered.iter().map(|m| Button::Mode(*m)).collect();
        chips.extend([Button::Resize, Button::Move, Button::Numbers]);
        bar.push((Rect::new(x0 + w - BUTTON_W - 6.0, y0 + 4.0, BUTTON_W, bar_h), Button::Close));
        if w < NARROW {
            let cw = (w - 24.0 - 8.0) / 2.0;
            for (i, c) in chips.iter().enumerate() {
                let r = Rect::new(
                    x0 + 12.0 + (i % 2) as f64 * (cw + 8.0),
                    y0 + BAR_H + 6.0 + (i / 2) as f64 * (bar_h + 8.0),
                    cw,
                    bar_h,
                );
                bar.push((r, *c));
            }
        } else {
            let room = w - BUTTON_W - 18.0;
            let n = chips.len() as f64;
            let cw = (84.0f64).min((room - 6.0 * (n - 1.0)) / n);
            for (i, c) in chips.iter().enumerate() {
                bar.push((Rect::new(x0 + 6.0 + i as f64 * (cw + 6.0), y0 + 4.0, cw, bar_h), *c));
            }
        }
    }
    if st.menu && w < NARROW {
        // the chips over the keys: the keys dimmed under them
        v.items.push(Item::Box {
            rect: Rect::new(x0, keys_top, w, keys_h),
            radius: 0.0,
            fill: OFF,
            alpha: 0.85,
            edge: None,
        });
    }
    for (r, b) in &bar {
        let current = *b == Button::Mode(st.mode) || (*b == Button::Numbers && st.numbers);
        let fill = if current { TIDE } else { SLAB };
        v.items.push(Item::Box { rect: *r, radius: r.h / 2.0, fill, alpha: 1.0, edge: None });
        let text = match b {
            Button::Hide => "⌄".to_string(),
            Button::Menu => "⋯".into(),
            Button::Close => "✕".into(),
            Button::Mode(m) => mode_name(*m).into(),
            Button::Resize => "Resize".into(),
            Button::Move => "Move".into(),
            Button::Numbers => "123".into(),
            Button::Done => "Done".into(),
            Button::Reset => "Reset".into(),
        };
        let size = if text.chars().count() == 1 { 17.0 } else { 13.0 };
        v.items.push(Item::Text { rect: *r, text, size, colour: TEXT });
        v.hits.push((*r, Hit::Button(*b)));
    }

    // -- a floating keyboard's grab bar --
    if s.floating {
        let g = Rect::new(x0, y0 + h - GRAB_H, w, GRAB_H);
        v.items.push(Item::Box {
            rect: Rect::new(x0 + w / 2.0 - 30.0, g.y + g.h / 2.0 - 2.5, 60.0, 5.0),
            radius: 2.5,
            fill: MIST,
            alpha: 1.0,
            edge: None,
        });
        if st.adjust == Adjust::No {
            v.hits.push((g, Hit::Handle("move")));
        }
    }

    // -- resizing, moving --
    match st.adjust {
        Adjust::No => {}
        Adjust::Resize | Adjust::Move => {
            v.hits.clear();
            v.items.push(Item::Box { rect: whole, radius: 0.0, fill: OFF, alpha: 0.72, edge: None });
            v.items.push(Item::Box {
                rect: whole.inset(2.0),
                radius: RADIUS,
                fill: OFF,
                alpha: 0.0,
                edge: Some((2.0, TIDE_LIGHT)),
            });
            let by = y0 + h / 2.0 - BAR_H / 2.0;
            let bw = CHIP_W.min((w - 24.0) / 2.0);
            let buttons = if st.adjust == Adjust::Move {
                vec![(Rect::new(x0 + w / 2.0 - bw / 2.0, by, bw, BAR_H), Button::Done)]
            } else {
                vec![
                    (Rect::new(x0 + w / 2.0 - bw - 4.0, by, bw, BAR_H), Button::Reset),
                    (Rect::new(x0 + w / 2.0 + 4.0, by, bw, BAR_H), Button::Done),
                ]
            };
            let hint = match (st.adjust, s.floating) {
                (Adjust::Move, _) => "✥  Drag to move the keyboard",
                (_, true) => "Drag the corner to resize",
                _ => "Drag the edges",
            };
            v.items.push(Item::Text {
                rect: Rect::new(x0, by - 34.0, w, 28.0),
                text: hint.into(),
                size: 13.0,
                colour: TEXT,
            });
            for (r, b) in &buttons {
                let fill = if *b == Button::Done { TIDE } else { SLAB };
                v.items.push(Item::Box { rect: *r, radius: r.h / 2.0, fill, alpha: 1.0, edge: None });
                let text = if *b == Button::Done {
                    if st.adjust == Adjust::Move {
                        "Done"
                    } else {
                        "OK"
                    }
                } else {
                    "Reset"
                };
                v.items.push(Item::Text { rect: *r, text: text.into(), size: 13.0, colour: TEXT });
                v.hits.push((*r, Hit::Button(*b)));
            }
            if st.adjust == Adjust::Resize {
                for (name, r, bar) in handles(s) {
                    v.items.push(Item::Box {
                        rect: bar,
                        radius: 3.0,
                        fill: TIDE_LIGHT,
                        alpha: 1.0,
                        edge: None,
                    });
                    v.hits.push((r, Hit::Handle(name)));
                }
            } else {
                v.hits.push((whole, Hit::Handle("move")));
            }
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
                v.hits.push((Rect::new(x0, y0, w, BAR_H), Hit::Handle("move")));
            }
        }
        v.hits.push((whole, Hit::Ground));
    }
    v
}

/// The resize handles of `s`: (name, where a finger takes it, the bar drawn).
pub fn handles(s: &Surface) -> Vec<(&'static str, Rect, Rect)> {
    let (x0, y0, w, h) = (s.x, s.y, s.w, s.h);
    if s.floating {
        let r = Rect::new(x0 + w - HANDLE, y0 + h - HANDLE - GRAB_H, HANDLE, HANDLE);
        return vec![("corner", r, Rect::new(x0 + w - 26.0, y0 + h - GRAB_H - 26.0, 18.0, 18.0))];
    }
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
    use crate::fkmodel::{rows, split_rows};
    use crate::fkplace::{default_tweak, surfaces, Context, Panel, Tweak};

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

    fn state<'a>(
        pressed: &'a [String],
        adjust: Adjust,
        menu: bool,
        label: &'a dyn Fn(u32, bool) -> String,
    ) -> State<'a> {
        State {
            pressed,
            shift: false,
            caps: false,
            page: Page::Letters,
            menu,
            adjust,
            suggestions: &[],
            numbers: true,
            mode: Mode::Split,
            offered: &[Mode::Full, Mode::Split, Mode::Float],
            label,
        }
    }

    fn wide_split() -> Surface {
        let panel = vec![
            Panel { name: "DSI-1".into(), x: 0.0, y: 538.0, w: 757.0, h: 538.0 },
            Panel { name: "DSI-2".into(), x: 0.0, y: 0.0, w: 757.0, h: 538.0 },
        ];
        let t = Tweak { height: 0.6, ..default_tweak(Context::Stacked) };
        surfaces(&panel, None, Mode::Split, &t).0.remove(0)
    }

    #[test]
    fn the_split_keyboard_its_keys_and_its_hints() {
        let s = wide_split();
        let label = us;
        let v = view(
            &s,
            &rows(Page::Letters, true),
            &split_rows(Page::Letters, true),
            &state(&[], Adjust::No, false, &label),
        );
        let q = v.laid.iter().position(|k| k.key.code == 16).unwrap();
        let (qx, qy) = (v.laid[q].x + 5.0, v.laid[q].y + 5.0);
        assert_eq!(v.hit(qx, qy), Some(Hit::Key(q)));
        assert!(v.items.iter().any(|i| matches!(i, Item::Text { text, .. } if text == "!")), "the hint on A");
        // the middle is ground: no key, nothing typed
        assert_eq!(v.hit(s.x + s.w / 2.0, s.y + s.h / 2.0), Some(Hit::Ground));
        // the put-away button in the handle's strip, as on the Fold
        assert_eq!(v.hit(s.x + s.w - 20.0, s.y + s.h - 8.0), Some(Hit::Button(Button::Hide)));
        assert!(v.laid.iter().all(|k| k.y + k.h <= s.y + s.h - s.nav + 1e-9));
    }

    #[test]
    fn the_menu_resize_and_move() {
        let s = wide_split();
        let label = us;
        let v = view(
            &s,
            &rows(Page::Letters, true),
            &split_rows(Page::Letters, true),
            &state(&[], Adjust::No, true, &label),
        );
        let chips: Vec<Hit> = v.hits.iter().map(|(_, h)| *h).collect();
        for b in [
            Button::Mode(Mode::Full),
            Button::Mode(Mode::Split),
            Button::Resize,
            Button::Move,
            Button::Numbers,
            Button::Close,
        ] {
            assert!(chips.contains(&Hit::Button(b)), "{b:?}");
        }
        assert_eq!(v.hit(s.x + s.w / 2.0, s.y + s.h - 60.0), Some(Hit::Beside));
        let v = view(
            &s,
            &rows(Page::Letters, true),
            &split_rows(Page::Letters, true),
            &state(&[], Adjust::Resize, false, &label),
        );
        let names: Vec<_> =
            v.hits.iter().filter_map(|(_, h)| if let Hit::Handle(n) = h { Some(*n) } else { None }).collect();
        assert_eq!(names, vec!["top", "bottom", "left", "inner-left", "inner-right", "right"]);
        let v = view(
            &s,
            &rows(Page::Letters, true),
            &split_rows(Page::Letters, true),
            &state(&[], Adjust::Move, false, &label),
        );
        assert_eq!(v.hit(s.x + 30.0, s.y + 60.0), Some(Hit::Handle("move")));
    }

    #[test]
    fn a_pressed_key_lights_up() {
        let s = wide_split();
        let label = us;
        let pressed = vec!["k16".to_string()];
        let v = view(
            &s,
            &rows(Page::Letters, true),
            &split_rows(Page::Letters, true),
            &state(&pressed, Adjust::No, false, &label),
        );
        let q = v.laid.iter().find(|k| k.key.code == 16).unwrap();
        assert!(v.items.iter().any(|i| matches!(i, Item::Box { rect, fill, .. } if *fill == TIDE && rect.contains(q.x + 5.0, q.y + 5.0))));
    }

    #[test]
    fn side_by_side_the_right_screen_has_the_right_block_at_its_edge() {
        let panels = vec![
            Panel { name: "DSI-1".into(), x: 0.0, y: 0.0, w: 538.0, h: 757.0 },
            Panel { name: "DSI-2".into(), x: 564.0, y: 0.0, w: 538.0, h: 757.0 },
        ];
        let (s, _) = surfaces(&panels, Some("DSI-1"), Mode::Split, &default_tweak(Context::Book));
        let label = us;
        let split = split_rows(Page::Letters, true);
        let right = view(&s[1], &rows(Page::Letters, true), &split, &state(&[], Adjust::No, false, &label));
        let left = view(&s[0], &rows(Page::Letters, true), &split, &state(&[], Adjust::No, false, &label));
        let p = right.laid.iter().find(|k| k.key.code == 25).unwrap();
        assert!((p.x + p.w - 538.0).abs() < 1e-9);
        assert!(right.laid.iter().all(|k| k.key.code != 16));
        assert_eq!(left.laid[0].h, right.laid[0].h); // one key size on both screens
    }
}
