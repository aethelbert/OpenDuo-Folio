//! Folio's on-screen keyboard: its keys, how they are laid out, what they
//! type (pure). duo-wc draws it and takes its touches ([`crate::fkstate`]).
//!
//! The split layout is Samesung's keyboard on a Samesung Universe Fold, which the owner
//! showed as the right one (measured from their photo): each half is a block
//! 5.5 keys wide, the left one against the left edge, the right one against
//! the right edge. Left: the number row 1-5, Q-T, A-G in by half a key, Shift
//! (no cap) Z-V under S-G, then the page key (no cap), comma and a space bar.
//! Right: 6-0 and Y-P against the right edge, H-L in by half a key, B-M and
//! Backspace (no cap), then a space bar that reaches half a key further in,
//! dot and Return (no cap). The whole keyboard (one screen upright) is the
//! usual ten keys across. A letter key shows a second sign in its corner
//! (its hint): held, it types that.

use crate::laptop::code::*;

/// The keyboard's toolbar over the keys (logical px): suggestions, the menu.
pub const BAR_H: f64 = 40.0;
/// A whole row is this many key units wide.
pub const ROW_UNITS: f64 = 10.0;
/// A split block is this many key units wide.
pub const BLOCK_UNITS: f64 = 5.5;
/// Held this long (ms), a key with a hint types the hint.
pub const HINT_HOLD_MS: u64 = 380;

/// Which page of keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Letters,
    Symbols,
}

/// What a key is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Char,
    Shift,
    Backspace,
    Enter,
    Space,
    /// The page key: to the symbols, or back to the letters.
    Page(Page),
    /// Ctrl, Alt or Super: tapped, the next key; twice, locked; held, a chord.
    Mod(Modifier),
    /// The function keys on or off (the number row turns into F1-F12).
    Fn,
    /// A key that goes down and up with the finger (Esc, F1-F12).
    Plain,
    /// Room in a row, no key.
    Gap,
}

/// A modifier of the Linux row.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Modifier {
    Ctrl,
    Alt,
    Super,
}

impl Modifier {
    /// Its evdev code (the left one's).
    pub fn code(self) -> u32 {
        match self {
            Modifier::Ctrl => LEFTCTRL,
            Modifier::Alt => LEFTALT,
            Modifier::Super => LEFTMETA,
        }
    }

    const ALL: [Modifier; 3] = [Modifier::Ctrl, Modifier::Alt, Modifier::Super];
}

/// A modifier's state: off, for the next key, locked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Latch {
    #[default]
    Off,
    Once,
    Locked,
}

/// What rows a keyboard has besides its letters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Opts {
    /// The number row over the letters.
    pub numbers: bool,
    /// The number row is F1-F12 (shown even when the number row is off).
    pub fnkeys: bool,
    /// The Linux row under the space bar (Esc, Ctrl, Super, Alt, Fn).
    pub ctrl_row: bool,
}

impl Default for Opts {
    fn default() -> Self {
        Opts { numbers: true, fnkeys: false, ctrl_row: true }
    }
}

/// A key.
#[derive(Debug, Clone, PartialEq)]
pub struct Key {
    /// Its own name (a pressed key is known by it).
    pub id: String,
    pub kind: Kind,
    /// The evdev code it types (a character key, Backspace, Return, Space).
    pub code: u32,
    /// Typed with Shift held (the symbols page's !, @, # ...).
    pub shifted: bool,
    /// How wide, in key units.
    pub units: f64,
    /// Its hint, typed when it is held: (code, shifted).
    pub hint: Option<(u32, bool)>,
    /// Drawn without a cap: its sign alone (the Fold's Shift, page key,
    /// Backspace and Return).
    pub bare: bool,
    /// What it shows when that is fixed (Esc, Ctrl, F1 ...).
    pub cap: Option<&'static str>,
}

impl Key {
    fn new(id: impl Into<String>, kind: Kind, code: u32, units: f64) -> Self {
        Key { id: id.into(), kind, code, shifted: false, units, hint: None, bare: false, cap: None }
    }

    fn ch(id: impl Into<String>, code: u32) -> Self {
        Key::new(id, Kind::Char, code, 1.0)
    }

    fn sign(code: u32, shifted: bool) -> Self {
        Key { shifted, ..Key::ch(format!("k{code}{}", if shifted { "s" } else { "" }), code) }
    }

    fn gap(id: &str, units: f64) -> Self {
        Key::new(format!("gap-{id}"), Kind::Gap, 0, units)
    }

    fn bare(self) -> Self {
        Key { bare: true, ..self }
    }

    fn hinted(self, hint: Option<(u32, bool)>) -> Self {
        Key { hint, ..self }
    }
}

/// The hint of a letter key (Samesung's, where the US layout types it).
pub fn hint_of(code: u32) -> Option<(u32, bool)> {
    let h = |code, shifted| Some((code, shifted));
    match code {
        Q => h(EQUAL, true),       // +
        R => h(EQUAL, false),      // =
        T => h(SLASH, false),      // /
        Y => h(MINUS, true),       // _
        U => h(COMMA, true),       // <
        I => h(DOT, true),         // >
        O => h(LEFTBRACE, false),  // [
        P => h(RIGHTBRACE, false), // ]
        A => h(N1, true),          // !
        S => h(N2, true),          // @
        D => h(N3, true),          // #
        F => h(N4, true),          // $
        G => h(N5, true),          // %
        H => h(N7, true),          // &
        J => h(N8, true),          // *
        K => h(N9, true),          // (
        L => h(N0, true),          // )
        Z => h(MINUS, false),      // -
        X => h(APOSTROPHE, false), // '
        C => h(APOSTROPHE, true),  // "
        V => h(SEMICOLON, true),   // :
        B => h(SEMICOLON, false),  // ;
        N => h(SLASH, true),       // ?
        M => h(N1, true),          // !
        _ => None,
    }
}

fn letters(codes: &[u32]) -> Vec<Key> {
    codes.iter().map(|&c| Key::ch(format!("k{c}"), c).hinted(hint_of(c))).collect()
}

fn digits(range: std::ops::Range<usize>, shifted: bool) -> Vec<Key> {
    DIGITS[range].iter().map(|&c| Key::sign(c, shifted)).collect()
}

/// 1 .. 0.
const DIGITS: [u32; 10] = [N1, N2, N3, N4, N5, N6, N7, N8, N9, N0];
const ROW_Q: [u32; 10] = [Q, W, E, R, T, Y, U, I, O, P];
const ROW_A: [u32; 9] = [A, S, D, F, G, H, J, K, L];
const ROW_Z: [u32; 7] = [Z, X, C, V, B, N, M];

fn shift(id: &str, units: f64) -> Key {
    Key::new(id, Kind::Shift, LEFTSHIFT, units).bare()
}

fn page_key(id: &str, to: Page, units: f64) -> Key {
    Key::new(id, Kind::Page(to), 0, units).bare()
}

fn backspace(units: f64) -> Key {
    Key::new("backspace", Kind::Backspace, BACKSPACE, units).bare()
}

fn enter(units: f64) -> Key {
    Key::new("enter", Kind::Enter, ENTER, units).bare()
}

fn space(id: &str, units: f64) -> Key {
    Key::new(id, Kind::Space, SPACE, units)
}

fn comma() -> Key {
    Key::ch("comma", COMMA)
}

fn dot() -> Key {
    Key::ch("dot", DOT)
}

/// The symbols page's signs, row by row (US places: + = / _ < > [ ] { } ...).
fn sign_rows() -> (Vec<Key>, Vec<Key>) {
    let a = [
        (EQUAL, true),
        (EQUAL, false),
        (SLASH, false),
        (MINUS, true),
        (COMMA, true),
        (DOT, true),
        (LEFTBRACE, false),
        (RIGHTBRACE, false),
        (LEFTBRACE, true),
        (RIGHTBRACE, true),
    ];
    let b = [
        (MINUS, false),
        (APOSTROPHE, false),
        (APOSTROPHE, true),
        (SEMICOLON, true),
        (SEMICOLON, false),
        (SLASH, true),
        (BACKSLASH, false),
        (GRAVE, true),
    ];
    let make = |v: &[(u32, bool)]| v.iter().map(|&(c, s)| Key::sign(c, s)).collect::<Vec<_>>();
    (make(&a), make(&b))
}

/// The keys of a page, row by row (top first), the whole keyboard: the
/// number row over the letters when asked (the symbols page has its digits
/// already), F1-F12 instead with Fn, the Linux row under the space bar.
pub fn rows(page: Page, opts: Opts) -> Vec<Vec<Key>> {
    let mut out = page_rows(page, opts.numbers && !opts.fnkeys);
    if opts.fnkeys {
        out.insert(0, fkeys(0..12, ROW_UNITS / 12.0));
    }
    if opts.ctrl_row {
        out.push(ctrl_row());
    }
    out
}

fn page_rows(page: Page, numbers: bool) -> Vec<Vec<Key>> {
    match page {
        Page::Symbols => {
            let (signs, more) = sign_rows();
            vec![
                digits(0..10, false),
                signs,
                digits(0..10, true),
                [shift_less_gap(), more, vec![backspace(1.5)]].concat(),
                vec![
                    page_key("letters", Page::Letters, 1.5),
                    comma(),
                    space("space", 5.0),
                    dot(),
                    enter(1.5),
                ],
            ]
        }
        Page::Letters => {
            let mut out = Vec::new();
            if numbers {
                out.push(digits(0..10, false));
            }
            out.push(letters(&ROW_Q));
            out.push(letters(&ROW_A));
            out.push([vec![shift("shift", 1.5)], letters(&ROW_Z), vec![backspace(1.5)]].concat());
            out.push(vec![
                page_key("symbols", Page::Symbols, 1.5),
                comma(),
                space("space", 5.0),
                dot(),
                enter(1.5),
            ]);
            out
        }
    }
}

fn shift_less_gap() -> Vec<Key> {
    vec![Key::gap("sym", 0.5)]
}

const F_CODES: [u32; 12] = [F1, F2, F3, F4, F5, F6, F7, F8, F9, F10, F11, F12];
const F_NAMES: [&str; 12] = ["F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "F12"];

fn fkeys(range: std::ops::Range<usize>, units: f64) -> Vec<Key> {
    range
        .map(|i| Key {
            cap: Some(F_NAMES[i]),
            ..Key::new(F_NAMES[i].to_lowercase(), Kind::Plain, F_CODES[i], units)
        })
        .collect()
}

fn named(id: &str, kind: Kind, code: u32, cap: &'static str, units: f64) -> Key {
    Key { cap: Some(cap), ..Key::new(id, kind, code, units) }
}

fn esc(units: f64) -> Key {
    named("esc", Kind::Plain, ESC, "Esc", units)
}

fn modkey(id: &str, m: Modifier, units: f64) -> Key {
    let cap = match m {
        Modifier::Ctrl => "Ctrl",
        Modifier::Alt => "Alt",
        Modifier::Super => "Super",
    };
    named(id, Kind::Mod(m), m.code(), cap, units)
}

fn fn_key(units: f64) -> Key {
    named("fn", Kind::Fn, 0, "Fn", units)
}

/// The Linux row of the whole keyboard: Esc Ctrl Super Alt ... Alt Ctrl Fn, as wide as the
/// others ([`ROW_UNITS`]: a wider row is cut off at both edges of the screen).
fn ctrl_row() -> Vec<Key> {
    let u = 1.2;
    vec![
        esc(u),
        modkey("ctrl", Modifier::Ctrl, u),
        modkey("super", Modifier::Super, u),
        modkey("alt", Modifier::Alt, u),
        Key::gap("ctrl-row", ROW_UNITS - 7.0 * u),
        modkey("alt-r", Modifier::Alt, u),
        modkey("ctrl-r", Modifier::Ctrl, u),
        fn_key(u),
    ]
}

/// A row's height, in rows: the Linux row is lower.
pub fn row_weight(row: &[Key]) -> f64 {
    if row.iter().any(|k| matches!(k.kind, Kind::Mod(_) | Kind::Fn) || k.id == "esc") {
        0.7
    } else {
        1.0
    }
}

/// A page split for two thumbs, the Fold's way (see the module): (left rows,
/// right rows), each row from its block's left edge; F1-F6 and F7-F12 over
/// them with Fn, the Linux row's halves under them.
pub fn split_rows(page: Page, opts: Opts) -> (Vec<Vec<Key>>, Vec<Vec<Key>>) {
    let (mut left, mut right) = split_page(page, opts.numbers && !opts.fnkeys);
    if opts.fnkeys {
        left.insert(0, fkeys(0..6, BLOCK_UNITS / 6.0));
        right.insert(0, fkeys(6..12, BLOCK_UNITS / 6.0));
    }
    if opts.ctrl_row {
        let u = BLOCK_UNITS / 4.0;
        left.push(vec![
            esc(u),
            modkey("ctrl", Modifier::Ctrl, u),
            modkey("super", Modifier::Super, u),
            modkey("alt", Modifier::Alt, u),
        ]);
        right.push(vec![
            Key::gap("r-ctrl", u),
            modkey("alt-r", Modifier::Alt, u),
            modkey("ctrl-r", Modifier::Ctrl, u),
            fn_key(u),
        ]);
    }
    (left, right)
}

fn split_page(page: Page, numbers: bool) -> (Vec<Vec<Key>>, Vec<Vec<Key>>) {
    match page {
        Page::Symbols => {
            let (signs, more) = sign_rows();
            let left = vec![
                digits(0..5, false),
                signs[..5].to_vec(),
                digits(0..5, true),
                [vec![Key::gap("l3", 0.5)], more[..4].to_vec()].concat(),
                vec![
                    Key::gap("l4", 0.25),
                    page_key("letters", Page::Letters, 1.25),
                    comma(),
                    space("space", 3.0),
                ],
            ];
            let right = vec![
                [vec![Key::gap("r0", 0.5)], digits(5..10, false)].concat(),
                [vec![Key::gap("r1", 0.5)], signs[5..].to_vec()].concat(),
                [vec![Key::gap("r2", 0.5)], digits(5..10, true)].concat(),
                [vec![Key::gap("r3", 0.5)], more[4..].to_vec(), vec![backspace(1.0)]].concat(),
                vec![space("space-r", 2.75), dot(), enter(1.75)],
            ];
            (left, right)
        }
        Page::Letters => {
            let mut left = vec![
                letters(&ROW_Q[..5]),
                [vec![Key::gap("l2", 0.5)], letters(&ROW_A[..5])].concat(),
                [vec![Key::gap("l3", 0.5), shift("shift", 1.0)], letters(&ROW_Z[..4])].concat(),
                vec![
                    Key::gap("l4", 0.25),
                    page_key("symbols", Page::Symbols, 1.25),
                    comma(),
                    space("space", 3.0),
                ],
            ];
            let mut right = vec![
                [vec![Key::gap("r1", 0.5)], letters(&ROW_Q[5..])].concat(),
                [vec![Key::gap("r2", 1.0)], letters(&ROW_A[5..]), vec![Key::gap("r2e", 0.5)]].concat(),
                [vec![Key::gap("r3", 1.0)], letters(&ROW_Z[4..]), vec![backspace(1.5)]].concat(),
                vec![space("space-r", 2.75), dot(), enter(1.75)],
            ];
            if numbers {
                left.insert(0, digits(0..5, false));
                right.insert(0, [vec![Key::gap("r0", 0.5)], digits(5..10, false)].concat());
            }
            (left, right)
        }
    }
}

/// A key where it is (keyboard-local logical px).
#[derive(Debug, Clone, PartialEq)]
pub struct Laid {
    pub key: Key,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Laid {
    #[cfg(test)]
    pub fn contains(&self, x: f64, y: f64) -> bool {
        self.x <= x && x < self.x + self.w && self.y <= y && y < self.y + self.h
    }
}

/// The keys of a whole keyboard `width` x `keys_h` starting at `top` (under
/// the toolbar), each row centred.
pub fn lay_out(rows: &[Vec<Key>], width: f64, top: f64, keys_h: f64) -> Vec<Laid> {
    let tops = row_tops(rows, top, keys_h);
    let unit = width / ROW_UNITS;
    let mut out = Vec::new();
    for (row, (y, row_h)) in rows.iter().zip(tops) {
        let total: f64 = row.iter().map(|k| k.units).sum();
        let mut x = (width - total * unit) / 2.0;
        for key in row {
            if key.kind != Kind::Gap {
                out.push(Laid { key: key.clone(), x, y, w: key.units * unit, h: row_h });
            }
            x += key.units * unit;
        }
    }
    out
}

/// Each row's top and height, the rows sharing `keys_h` by their weights.
fn row_tops(rows: &[Vec<Key>], top: f64, keys_h: f64) -> Vec<(f64, f64)> {
    let total: f64 = rows.iter().map(|r| row_weight(r)).sum::<f64>().max(1.0);
    let mut y = top;
    rows.iter()
        .map(|r| {
            let h = keys_h * row_weight(r) / total;
            let out = (y, h);
            y += h;
            out
        })
        .collect()
}

/// A split keyboard: the left block from `left_x`, the right block ending at
/// `right_end`, each `block_w` wide; one key size on both.
pub fn lay_out_split(
    left: &[Vec<Key>],
    right: &[Vec<Key>],
    (left_x, right_end): (f64, f64),
    block_w: f64,
    top: f64,
    keys_h: f64,
) -> Vec<Laid> {
    // both blocks' rows the same heights (the longer block's weights)
    let model = if left.len() >= right.len() { left } else { right };
    let tops = row_tops(model, top, keys_h);
    let unit = block_w / BLOCK_UNITS;
    let mut out = Vec::new();
    for (rows, x0) in [(left, left_x), (right, right_end - block_w)] {
        for (row, &(y, row_h)) in rows.iter().zip(&tops) {
            let mut x = x0;
            for key in row {
                if key.kind != Kind::Gap {
                    out.push(Laid { key: key.clone(), x, y, w: key.units * unit, h: row_h });
                }
                x += key.units * unit;
            }
        }
    }
    out
}

/// The key under (x, y).
#[cfg(test)]
pub fn key_at(laid: &[Laid], x: f64, y: f64) -> Option<usize> {
    laid.iter().position(|k| k.contains(x, y))
}

/// Shift tapped twice within this long (ms) stays on (caps lock).
pub const DOUBLE_TAP_MS: u64 = 400;

/// A key event for the seat: (evdev code, pressed).
pub type KeyEvent = (u32, bool);

/// What the keys type, and the keyboard's own state: the page, Shift. Shift
/// tapped once capitalises the next letter; twice quickly it stays on until
/// tapped again. A character key types when the finger lifts (a key held
/// types its hint instead); Backspace, Space and Return go down and up with
/// the finger (the app repeats a held Backspace).
///
/// Ctrl, Alt and Super work as Shift does (tapped: the next key; twice: locked)
/// and as a held key does (held while another finger types: that key with it).
/// Fn turns the number row into F1-F12.
#[derive(Debug, Clone)]
pub struct Typist {
    pub page: Page,
    pub shift: bool,
    pub caps: bool,
    /// The function keys are on.
    pub fnkeys: bool,
    last_shift: Option<u64>,
    latch: std::collections::HashMap<Modifier, (Latch, u64)>,
    /// Modifiers under a finger, and whether a key was typed with them.
    held: std::collections::HashMap<Modifier, bool>,
    /// The modifiers a down-and-up key went down with (let go with it).
    down_with: std::collections::HashMap<String, Vec<u32>>,
}

impl Default for Typist {
    fn default() -> Self {
        Typist {
            page: Page::Letters,
            shift: false,
            caps: false,
            fnkeys: false,
            last_shift: None,
            latch: Default::default(),
            held: Default::default(),
            down_with: Default::default(),
        }
    }
}

impl Typist {
    /// A modifier's state (held counts as locked, for the picture).
    pub fn latch(&self, m: Modifier) -> Latch {
        if self.held.contains_key(&m) {
            return Latch::Locked;
        }
        self.latch.get(&m).map(|(l, _)| *l).unwrap_or_default()
    }

    /// Whether a modifier is in force (a key typed now goes with it): a
    /// shortcut, not text.
    pub fn any_mod(&self) -> bool {
        Modifier::ALL.iter().any(|m| self.latch(*m) != Latch::Off)
    }

    /// The modifiers in force, their codes; the held ones count as used.
    fn take_mods(&mut self) -> Vec<u32> {
        let mods: Vec<u32> =
            Modifier::ALL.iter().filter(|m| self.latch(**m) != Latch::Off).map(|m| m.code()).collect();
        for used in self.held.values_mut() {
            *used = true;
        }
        mods
    }

    /// A key typed: the modifiers for one key go off.
    fn spend_once(&mut self) {
        for (l, _) in self.latch.values_mut() {
            if *l == Latch::Once {
                *l = Latch::Off;
            }
        }
    }

    fn with_shift(&mut self, code: u32, shifted: bool) -> Vec<KeyEvent> {
        let shift = shifted || (self.shift && self.page == Page::Letters);
        let mods = self.take_mods();
        let mut out: Vec<KeyEvent> = mods.iter().map(|&m| (m, true)).collect();
        if shift {
            out.push((LEFTSHIFT, true));
        }
        out.push((code, true));
        out.push((code, false));
        if shift {
            out.push((LEFTSHIFT, false));
        }
        out.extend(mods.iter().rev().map(|&m| (m, false)));
        self.spend_once();
        out
    }

    /// A finger goes down on `key`.
    pub fn press(&mut self, key: &Key) -> Vec<KeyEvent> {
        match key.kind {
            Kind::Backspace | Kind::Space | Kind::Enter | Kind::Plain => {
                let mods = self.take_mods();
                let mut out: Vec<KeyEvent> = mods.iter().map(|&m| (m, true)).collect();
                out.push((key.code, true));
                self.down_with.insert(key.id.clone(), mods);
                out
            }
            Kind::Mod(m) => {
                self.held.insert(m, false);
                Vec::new()
            }
            _ => Vec::new(),
        }
    }

    /// The finger lifts from `key`; `held`: it typed the hint already.
    pub fn release(&mut self, key: &Key, held: bool, now: u64) -> Vec<KeyEvent> {
        match key.kind {
            Kind::Backspace | Kind::Space | Kind::Enter | Kind::Plain => {
                let mods = self.down_with.remove(&key.id).unwrap_or_default();
                let mut out = vec![(key.code, false)];
                out.extend(mods.iter().rev().map(|&m| (m, false)));
                self.spend_once();
                out
            }
            Kind::Mod(m) => {
                let chord = self.held.remove(&m).unwrap_or(false);
                if !chord {
                    let (state, last) = self.latch.get(&m).copied().unwrap_or_default();
                    let quick = now.saturating_sub(last) < DOUBLE_TAP_MS;
                    let next = match state {
                        Latch::Off => Latch::Once,
                        Latch::Once if quick => Latch::Locked,
                        _ => Latch::Off,
                    };
                    self.latch.insert(m, (next, now));
                }
                Vec::new()
            }
            Kind::Fn => {
                self.fnkeys = !self.fnkeys;
                Vec::new()
            }
            Kind::Shift => {
                let quick = self.last_shift.is_some_and(|t| now.saturating_sub(t) < DOUBLE_TAP_MS);
                if self.shift && !self.caps && quick {
                    self.caps = true;
                } else if self.shift {
                    self.shift = false;
                    self.caps = false;
                } else {
                    self.shift = true;
                }
                self.last_shift = Some(now);
                Vec::new()
            }
            Kind::Page(to) => {
                self.page = to;
                Vec::new()
            }
            Kind::Char if !held => {
                let out = self.with_shift(key.code, key.shifted);
                if self.shift && !self.caps && self.page == Page::Letters {
                    self.shift = false;
                }
                out
            }
            _ => Vec::new(),
        }
    }

    /// `key` held: its hint typed.
    pub fn hold(&mut self, key: &Key) -> Vec<KeyEvent> {
        match key.hint {
            Some((code, shifted)) => {
                let out = self.with_shift(code, shifted);
                if self.shift && !self.caps {
                    self.shift = false;
                }
                out
            }
            None => Vec::new(),
        }
    }
}

/// The key events that put `word` (and a space) in place of the `current`
/// word: as many Backspaces, then its letters by the keys that type them
/// (`lookup(code, shifted)`: what the layout types there); a capital first
/// letter the owner typed is kept.
pub fn replace_word(current: &str, word: &str, lookup: impl Fn(u32, bool) -> String) -> Vec<KeyEvent> {
    let mut word = word.to_owned();
    if current.chars().next().is_some_and(char::is_uppercase) {
        let mut c = word.chars();
        word = c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default();
    }
    let mut out = Vec::new();
    for _ in current.chars() {
        out.extend([(BACKSPACE, true), (BACKSPACE, false)]);
    }
    for ch in word.chars() {
        let found = crate::laptop::char_codes()
            .flat_map(|code| [(code, false), (code, true)])
            .find(|&(code, shifted)| lookup(code, shifted) == ch.to_string());
        if let Some((code, shifted)) = found {
            if shifted {
                out.push((LEFTSHIFT, true));
            }
            out.extend([(code, true), (code, false)]);
            if shifted {
                out.push((LEFTSHIFT, false));
            }
        }
    }
    out.extend([(SPACE, true), (SPACE, false)]);
    out
}

/// The word being typed and the one before it, from what the keys typed.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Words {
    pub previous: String,
    pub current: String,
}

impl Words {
    pub fn typed(&mut self, text: &str) {
        for ch in text.chars() {
            if ch.is_alphabetic() || (ch == '\'' && !self.current.is_empty()) {
                self.current.push(ch);
            } else {
                if !self.current.is_empty() {
                    self.previous = self.current.to_lowercase();
                }
                self.current.clear();
            }
        }
    }

    pub fn backspace(&mut self) {
        self.current.pop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The number row, no Fn, no Linux row (the letters as the Fold has them).
    fn nums() -> Opts {
        Opts { numbers: true, fnkeys: false, ctrl_row: false }
    }

    fn plain() -> Opts {
        Opts { numbers: false, fnkeys: false, ctrl_row: false }
    }

    fn visible(row: &[Key]) -> Vec<&Key> {
        row.iter().filter(|k| k.kind != Kind::Gap).collect()
    }

    fn codes(row: &[Key]) -> Vec<u32> {
        visible(row).iter().map(|k| k.code).collect()
    }

    #[test]
    fn the_split_letters_as_the_fold_has_them() {
        let (left, right) = split_rows(Page::Letters, nums());
        assert_eq!(codes(&left[0]), vec![N1, N2, N3, N4, N5]);
        assert_eq!(codes(&right[0]), vec![N6, N7, N8, N9, N0]);
        assert_eq!(codes(&left[1]), vec![Q, W, E, R, T]);
        assert_eq!(codes(&right[1]), vec![Y, U, I, O, P]);
        assert_eq!(codes(&left[2]), vec![A, S, D, F, G]);
        assert_eq!(codes(&right[2]), vec![H, J, K, L]);
        assert_eq!(visible(&left[3])[0].kind, Kind::Shift);
        assert_eq!(codes(&left[3])[1..], [Z, X, C, V]);
        assert_eq!(codes(&right[3])[..3], [B, N, M]);
        assert_eq!(visible(&right[3])[3].kind, Kind::Backspace);
        let kinds = |row: &[Key]| visible(row).iter().map(|k| k.kind).collect::<Vec<_>>();
        assert_eq!(kinds(&left[4]), vec![Kind::Page(Page::Symbols), Kind::Char, Kind::Space]);
        assert_eq!(kinds(&right[4]), vec![Kind::Space, Kind::Char, Kind::Enter]);
        // Shift, the page key, Backspace and Return have no cap; the letters do
        assert!(left[3].iter().any(|k| k.kind == Kind::Shift && k.bare));
        assert!(!visible(&left[1])[0].bare);
        // every row of a block is as wide as the block
        for row in left.iter().chain(&right) {
            let w: f64 = row.iter().map(|k| k.units).sum();
            assert!(w <= BLOCK_UNITS + 1e-9, "{row:?}");
        }
    }

    #[test]
    fn the_halves_against_the_edges_rows_in_as_on_the_fold() {
        let (left, right) = split_rows(Page::Letters, nums());
        let laid = lay_out_split(&left, &right, (8.0, 749.0), 275.0, BAR_H, 300.0);
        let at = |code| laid.iter().find(|k| k.key.code == code).unwrap();
        let unit = 275.0 / BLOCK_UNITS;
        assert!((at(Q).x - 8.0).abs() < 1e-9); // against the left edge
        assert!((at(P).x + at(P).w - 749.0).abs() < 1e-9); // against the right edge
        assert!((at(A).x - at(Q).x - unit / 2.0).abs() < 1e-9); // A in by half a key
        assert!((at(Z).x - at(S).x).abs() < 1e-9); // Z under S
        assert!((at(H).x - at(Y).x - unit / 2.0).abs() < 1e-9); // H in by half a key
        assert!((at(B).x - at(H).x).abs() < 1e-9); // B under H
        let space_r = laid.iter().find(|k| k.key.id == "space-r").unwrap();
        assert!(space_r.x < at(Y).x); // the right space bar reaches further in
        assert!(laid.iter().all(|k| k.x + k.w <= 8.0 + 275.0 + 1e-9 || k.x >= 749.0 - 275.0 - 1e-9));
        assert!(laid.iter().all(|k| k.y >= BAR_H));
    }

    #[test]
    fn the_whole_keyboard_ten_across_the_number_row_when_asked() {
        let page = rows(Page::Letters, nums());
        assert_eq!(codes(&page[0]), DIGITS.to_vec());
        assert_eq!(codes(&page[1]), ROW_Q.to_vec());
        assert_eq!(rows(Page::Letters, plain()).len(), 4);
        let laid = lay_out(&page, 538.0, BAR_H, 260.0);
        let q = laid.iter().find(|k| k.key.code == Q).unwrap();
        let p = laid.iter().find(|k| k.key.code == P).unwrap();
        assert!(q.x.abs() < 1e-9 && (p.x + p.w - 538.0).abs() < 1e-9);
        assert_eq!(key_at(&laid, q.x + 2.0, q.y + 2.0), laid.iter().position(|k| k.key.code == Q));
        assert_eq!(key_at(&laid, 5.0, 5.0), None); // the toolbar
    }

    #[test]
    fn ids_are_their_own() {
        for (numbers, fnkeys, ctrl_row) in [(false, false, false), (true, false, true), (true, true, true)] {
            for page in [Page::Letters, Page::Symbols] {
                let (l, r) = split_rows(page, Opts { numbers, fnkeys, ctrl_row });
                let ids: Vec<&String> = l.iter().chain(&r).flatten().map(|k| &k.id).collect();
                let unique: std::collections::HashSet<_> = ids.iter().collect();
                assert_eq!(ids.len(), unique.len(), "{page:?} {numbers}");
            }
        }
    }

    #[test]
    fn shift_once_then_caps() {
        let (left, _) = split_rows(Page::Letters, plain());
        let shift = left[2].iter().find(|k| k.kind == Kind::Shift).unwrap().clone();
        let a = left[1].iter().find(|k| k.code == A).unwrap().clone();
        let mut t = Typist::default();
        t.release(&shift, false, 1000);
        assert!(t.shift && !t.caps);
        assert_eq!(
            t.release(&a, false, 2000),
            vec![(LEFTSHIFT, true), (A, true), (A, false), (LEFTSHIFT, false)]
        );
        assert!(!t.shift); // once
        t.release(&shift, false, 3000);
        t.release(&shift, false, 3200);
        assert!(t.caps);
        t.release(&a, false, 4000);
        assert!(t.shift && t.caps); // stays
    }

    #[test]
    fn a_letter_types_on_lift_and_held_its_hint() {
        let mut t = Typist::default();
        let a = letters(&[A]).remove(0);
        assert!(t.press(&a).is_empty());
        assert_eq!(t.hold(&a), vec![(LEFTSHIFT, true), (N1, true), (N1, false), (LEFTSHIFT, false)]); // !
        assert!(t.release(&a, true, 0).is_empty());
        assert_eq!(t.release(&a, false, 0), vec![(A, true), (A, false)]);
        let bs = backspace(1.5);
        assert_eq!(t.press(&bs), vec![(BACKSPACE, true)]);
        assert_eq!(t.release(&bs, false, 0), vec![(BACKSPACE, false)]);
    }

    #[test]
    fn a_suggestion_replaces_the_word() {
        let lookup = |code: u32, shifted: bool| {
            let base = match code {
                H => "h",
                E => "e",
                L => "l",
                O => "o",
                _ => "",
            };
            if shifted {
                base.to_uppercase()
            } else {
                base.to_owned()
            }
        };
        let ev = replace_word("Hel", "hello", lookup);
        assert_eq!(&ev[..6], &[(BACKSPACE, true), (BACKSPACE, false)].repeat(3)[..]);
        assert_eq!(&ev[6..10], &[(LEFTSHIFT, true), (H, true), (H, false), (LEFTSHIFT, false)]);
        assert_eq!(ev[ev.len() - 2..], [(SPACE, true), (SPACE, false)]);
        let mut w = Words::default();
        w.typed("the qu");
        assert_eq!((w.previous.as_str(), w.current.as_str()), ("the", "qu"));
        w.backspace();
        assert_eq!(w.current, "q");
    }

    #[test]
    fn the_linux_row_under_the_space_bar() {
        let (left, right) = split_rows(Page::Letters, Opts::default());
        let kinds = |row: &[Key]| visible(row).iter().map(|k| (k.kind, k.cap)).collect::<Vec<_>>();
        assert_eq!(
            kinds(left.last().unwrap()),
            vec![
                (Kind::Plain, Some("Esc")),
                (Kind::Mod(Modifier::Ctrl), Some("Ctrl")),
                (Kind::Mod(Modifier::Super), Some("Super")),
                (Kind::Mod(Modifier::Alt), Some("Alt")),
            ]
        );
        assert_eq!(
            kinds(right.last().unwrap()),
            vec![
                (Kind::Mod(Modifier::Alt), Some("Alt")),
                (Kind::Mod(Modifier::Ctrl), Some("Ctrl")),
                (Kind::Fn, Some("Fn")),
            ]
        );
        let whole = rows(Page::Letters, Opts::default());
        assert_eq!(visible(whole.last().unwrap()).len(), 7);
        // a lower row than the others
        let laid = lay_out(&whole, 538.0, BAR_H, 300.0);
        let esc = laid.iter().find(|k| k.key.id == "esc").unwrap();
        let q = laid.iter().find(|k| k.key.code == Q).unwrap();
        assert!((esc.h / q.h - 0.7).abs() < 1e-9);
        assert!((esc.y + esc.h - (BAR_H + 300.0)).abs() < 1e-9); // the bottom row
    }

    #[test]
    fn fn_turns_the_number_row_into_f1_to_f12() {
        let opts = Opts { fnkeys: true, ..Opts::default() };
        let (left, right) = split_rows(Page::Letters, opts);
        assert_eq!(codes(&left[0]), vec![F1, F2, F3, F4, F5, F6]);
        assert_eq!(codes(&right[0]), vec![F7, F8, F9, F10, F11, F12]);
        assert_eq!(codes(&left[1]), vec![Q, W, E, R, T]); // no number row besides
        let whole = rows(Page::Letters, Opts { numbers: false, fnkeys: true, ctrl_row: false });
        assert_eq!(codes(&whole[0]).len(), 12); // even with the number row off
        let mut t = Typist::default();
        t.release(&fn_key(1.0), false, 0);
        assert!(t.fnkeys);
        let f5 = fkeys(4..5, 1.0).remove(0);
        assert_eq!(t.press(&f5), vec![(F5, true)]);
        assert_eq!(t.release(&f5, false, 0), vec![(F5, false)]);
    }

    #[test]
    fn ctrl_tapped_once_goes_with_the_next_key_only() {
        let mut t = Typist::default();
        let ctrl = modkey("ctrl", Modifier::Ctrl, 1.0);
        let c = letters(&[C]).remove(0);
        t.press(&ctrl);
        t.release(&ctrl, false, 1000);
        assert_eq!(t.latch(Modifier::Ctrl), Latch::Once);
        assert!(t.any_mod());
        assert_eq!(
            t.release(&c, false, 2000),
            vec![(LEFTCTRL, true), (C, true), (C, false), (LEFTCTRL, false)]
        );
        assert_eq!(t.latch(Modifier::Ctrl), Latch::Off);
        assert_eq!(t.release(&c, false, 2100), vec![(C, true), (C, false)]);
    }

    #[test]
    fn a_modifier_tapped_twice_stays_and_held_it_is_a_chord() {
        let mut t = Typist::default();
        let alt = modkey("alt", Modifier::Alt, 1.0);
        let sup = modkey("super", Modifier::Super, 1.0);
        let tab = Key::new("bs", Kind::Backspace, BACKSPACE, 1.0);
        t.press(&alt);
        t.release(&alt, false, 1000);
        t.press(&alt);
        t.release(&alt, false, 1200);
        assert_eq!(t.latch(Modifier::Alt), Latch::Locked);
        assert_eq!(t.press(&tab), vec![(LEFTALT, true), (BACKSPACE, true)]);
        assert_eq!(t.release(&tab, false, 1300), vec![(BACKSPACE, false), (LEFTALT, false)]);
        assert_eq!(t.latch(Modifier::Alt), Latch::Locked); // still
        t.press(&alt);
        t.release(&alt, false, 3000);
        assert_eq!(t.latch(Modifier::Alt), Latch::Off);
        // Super held by one finger while another types: Super with it, then nothing latched
        t.press(&sup);
        let a = letters(&[A]).remove(0);
        assert_eq!(
            t.release(&a, false, 4000),
            vec![(LEFTMETA, true), (A, true), (A, false), (LEFTMETA, false)]
        );
        t.release(&sup, false, 4100);
        assert_eq!(t.latch(Modifier::Super), Latch::Off);
    }
}
