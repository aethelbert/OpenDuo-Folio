//! What a locked phone shows: the clock, the date, what is waiting and how to get in, in the
//! theme of the rest ([`crate::look`], [`crate::material`]) and never quite still (the owner,
//! 2026-12-14, of the picture it replaces: "It's very static right now").
//!
//! - **It is drawn here**, not by the lock client: duo-shell's `duo-lock` still decides who gets
//!   in, and paints what it is asked with (the PIN's keys, the emergency button and its keypad, a
//!   call) on a clear surface in front of this. The ground is there from the first locked frame,
//!   also while no client is (after a restart), so nothing of the session ever shows through.
//! - **One display over both panels** ([`parts`]): the clock on the first lit panel in reading
//!   order, the way in on the other, with what is waiting beside it, or under the clock when the
//!   other panel is full of the PIN's keys. One panel lit has it all.
//! - **It arrives** whenever a panel lights up: the time rises, the line under it draws itself,
//!   then the date, the notifications one after the other, the hint. The line is the minute: it
//!   fills while the minute passes, and when it is full the digits that change roll.
//! - **It goes with the finger** on a lock without a PIN: a swipe up takes it along, one that is
//!   too short lets it fall back, one that unlocks sends it off the top while its ground fades
//!   over whatever was there.
//! - With a PIN a notification shows its app only (shell/duo-shell/duoshell/locknotes.py: a
//!   summary may hold a one-time code).
//!
//! The first half of the file is where things are and how they move (pure, tested), the second
//! the live part.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use smithay::backend::renderer::gles::GlesRenderer;
use smithay::output::Output;
use smithay::reexports::calloop::timer::{TimeoutAction, Timer};
use smithay::reexports::wayland_server::protocol::wl_surface::WlSurface;
use smithay::utils::{Logical, Point};

use crate::dockview::cut;
use crate::lineicons::Glyph;
use crate::look::{mix, Look, CORNER};
use crate::material::Skin;
use crate::overview::Rect;
use crate::paint::{Item, Painter, Wanted};
use crate::render::Element;
use crate::shademodel::Note;
use crate::shadeview::NOTE_ICON;
use crate::spring::{Params, Spring};
use crate::state::DuoWc;

/// The margins, as a share of the panel's short side.
const MARGIN: f64 = 0.09;
/// How high a digit stands, as a share of the size it is set in.
const DIGIT: f64 = 0.74;
/// AM or PM, as a share of the digits' size.
const HALF: f64 = 0.3;
/// The minute's line.
const LINE: f64 = 3.0;
/// The date.
const DATE: f64 = 20.0;
const DATE_H: f64 = 26.0;
const NOTE_H: f64 = 60.0;
const NOTE_GAP: f64 = 8.0;
/// The most notifications shown (the shell sends duo-lock as many).
const MAX_NOTES: usize = 4;
/// The hint waits this long, then goes up and back twice, this long each (seconds).
const NUDGE_AFTER: f64 = 1.2;
const NUDGE: f64 = 0.75;

/// What a panel shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Part {
    /// The time and the date.
    pub clock: bool,
    /// The way in: the hint, or the client's PIN keys; its emergency button.
    pub unlock: bool,
    /// What is waiting.
    pub notes: bool,
}

/// A panel as the lock screen sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    pub name: String,
    /// Its corner in the layout.
    pub at: (i32, i32),
    pub lit: bool,
    /// A display on the cable, not one of the phone's own.
    pub external: bool,
}

/// What each panel shows; `pin`: the lock has one.
pub fn parts(panels: &[Place], pin: bool) -> Vec<(String, Part)> {
    let own = |p: &&Place| !p.external;
    // the phone's own panels that are lit; none yet (the screens come on after the lock is
    // drawn): all of them; a display on the cable only when it is the only thing lit
    let mut count: Vec<&Place> = panels.iter().filter(own).filter(|p| p.lit).collect();
    if count.is_empty() {
        count = panels.iter().filter(|p| p.external && p.lit).collect();
    }
    if count.is_empty() {
        count = panels.iter().filter(own).collect();
    }
    let first = count.iter().min_by_key(|p| (p.at.1, p.at.0)).map(|p| p.name.clone());
    let one = count.len() == 1;
    panels
        .iter()
        .map(|p| {
            let counts = count.iter().any(|c| c.name == p.name);
            let part = if Some(&p.name) == first.as_ref() {
                // the keys of a PIN fill the panel they are on
                Part { clock: true, unlock: one, notes: one != pin }
            } else if p.external {
                Part { clock: true, unlock: false, notes: false }
            } else {
                Part { clock: false, unlock: true, notes: counts && !pin }
            };
            (p.name.clone(), part)
        })
        .collect()
}

/// The time's digits, and its AM or PM.
pub fn halves(clock: &str) -> (&str, &str) {
    clock.split_once(' ').unwrap_or((clock, ""))
}

/// Which characters of `to` are new since `from` (a time that got longer or shorter: all).
pub fn changed(from: &str, to: &str) -> Vec<bool> {
    let other = from.chars().count() != to.chars().count();
    let mut old = from.chars();
    to.chars().map(|c| old.next() != Some(c) || other).collect()
}

/// Whether a finger that went (`dx`, `dy`) on a panel `height` high unlocks a lock without a PIN:
/// duo-lock's rule (lockpad.py's `swipe_unlocks`), so that what is drawn goes where it decides.
pub fn unlocks(dx: f64, dy: f64, height: f64) -> bool {
    -dy >= (0.12 * height).max(90.0) && dx.abs() < -dy
}

/// Where a panel's things are.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Layout {
    /// How high the digits are set.
    pub size: f64,
    /// The time's characters, each in its cell (a digit's are all as wide: the time does not
    /// shift when it changes).
    pub digits: Vec<(char, Rect)>,
    /// AM or PM, and its size.
    pub half: Option<(String, Rect, f64)>,
    /// The minute's line, full.
    pub line: Option<Rect>,
    pub date: Option<Rect>,
    pub notes: Vec<Rect>,
    pub hint: Option<Rect>,
}

/// The display type, as far as the clock's layout asks.
pub struct Face<'a> {
    /// How wide a text is at a size.
    pub wide: &'a dyn Fn(&str, f64) -> f64,
    /// How far into its width a digit's ink begins, as a share of the size.
    pub lead: &'a dyn Fn(char) -> f64,
}

/// The layout of a panel `size` large that shows `part` of `clock` and `notes` notifications.
/// `wide`: how wide a text is in the display type at a size.
pub fn layout(size: (f64, f64), part: Part, pin: bool, clock: &str, notes: usize, face: &Face) -> Layout {
    let wide = face.wide;
    let (w, h) = size;
    let margin = w.min(h) * MARGIN;
    let inner = w - 2.0 * margin;
    let on_its_side = w > h;
    // the client's emergency button (emergencymodel.py), which the notifications end above
    let button = h * if on_its_side { 0.74 } else { 0.78 } - 18.0;
    let mut l = Layout::default();
    let (mut top, mut bottom) = (margin, if part.unlock { button - 10.0 } else { h - margin });
    if part.clock {
        let beside_keys = part.unlock && pin;
        let alone = !part.unlock && !part.notes;
        let wanted = if beside_keys {
            (h * 0.15).min(84.0)
        } else if alone {
            (h * 0.42).min(230.0)
        } else {
            (h * 0.28).min(150.0)
        };
        let (time, half) = halves(clock);
        // every digit as wide as the widest
        let widest = ('0'..='9').map(|d| wide(&d.to_string(), 1.0)).fold(0.0, f64::max);
        let cell = |c: char| if c.is_ascii_digit() { widest } else { wide(&c.to_string(), 1.0) };
        let mut whole: f64 = time.chars().map(cell).sum();
        if !half.is_empty() {
            whole += HALF * 0.35 + wide(half, HALF);
        }
        // the first digit's ink at the margin, where the line and the date begin, not its cell or
        // its width: a 1 stands far into both
        let into = time.chars().next().map_or(0.0, |c| {
            let (cell, own) = (cell(c), wide(&c.to_string(), 1.0));
            (cell - own) / 2.0 + (face.lead)(c)
        });
        l.size = wanted.min(inner / (whole - into).max(0.1));
        let high = l.size * DIGIT;
        let gaps = if beside_keys { (10.0, 8.0) } else { (18.0, 12.0) };
        let block = high + gaps.0 + LINE + gaps.1 + DATE_H;
        let mut y = match () {
            _ if beside_keys => margin * 0.6,
            _ if alone => h - margin - block,
            _ => margin,
        };
        let mut x = margin - into * l.size;
        for c in time.chars() {
            let across = cell(c) * l.size;
            l.digits.push((c, Rect::new(x, y, across, high)));
            x += across;
        }
        if !half.is_empty() {
            let size = l.size * HALF;
            let across = wide(half, size);
            let rect = Rect::new(x + size * 0.35, y + high - size * DIGIT, across, size * DIGIT);
            l.half = Some((half.to_owned(), rect, size));
        }
        y += high + gaps.0;
        l.line = Some(Rect::new(margin, y, inner, LINE));
        y += LINE + gaps.1;
        l.date = Some(Rect::new(margin, y, inner, DATE_H));
        top = y + DATE_H + 22.0;
    }
    if part.notes {
        bottom = bottom.max(top);
        let fit = ((bottom - top + NOTE_GAP) / (NOTE_H + NOTE_GAP)).floor() as usize;
        let n = notes.min(fit).min(MAX_NOTES);
        // upright they end above the button, level with the time beside them
        let up = part.clock || on_its_side;
        let from = if up { top } else { bottom + NOTE_GAP - n as f64 * (NOTE_H + NOTE_GAP) };
        for i in 0..n {
            l.notes.push(Rect::new(margin, from + i as f64 * (NOTE_H + NOTE_GAP), inner, NOTE_H));
        }
    }
    if part.unlock && !pin {
        l.hint = Some(Rect::new(w / 2.0 - 110.0, h * if on_its_side { 0.855 } else { 0.87 }, 220.0, 44.0));
    }
    l
}

/// What arrives as one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Piece {
    Clock,
    Line,
    Date,
    Note(usize),
    Hint,
    /// The lock client's surface: a PIN's keys.
    Keys,
    /// The lock client's surface: its emergency button alone, under the notifications.
    Button,
}

/// How far `piece` has arrived (0..1) this long after its panel lit up.
pub fn arrived(piece: Piece, since: Duration) -> f64 {
    let after = match piece {
        Piece::Clock => 0.0,
        Piece::Keys => 0.06,
        Piece::Line => 0.09,
        Piece::Date => 0.15,
        Piece::Note(i) => 0.2 + 0.04 * i as f64,
        // after the notifications above it, which rise past where it is
        Piece::Button => 0.3,
        Piece::Hint => 0.38,
    };
    // a spring let go without a push, all of it in one line: nothing here is caught halfway
    let t = (since.as_secs_f64() - after).max(0.0) * 14.0;
    if t > 12.0 {
        return 1.0;
    }
    1.0 - (1.0 + t) * (-t).exp()
}

/// How far above its place the hint is this long after it came (or was asked for again).
pub fn nudge(since: Duration) -> f64 {
    let t = (since.as_secs_f64() - NUDGE_AFTER) / NUDGE;
    if !(0.0..2.0).contains(&t) {
        return 0.0;
    }
    7.0 * (std::f64::consts::PI * t).sin().powi(2)
}

/// How much shows of what a finger has taken `pulled` px up a panel `height` high.
pub fn held_shows(pulled: f64, height: f64) -> f64 {
    1.0 - 0.95 * (pulled / (0.6 * height).max(1.0)).clamp(0.0, 1.0)
}

/// How far up it goes with a finger that went `up` px: with it, and hardly down.
pub fn follows(up: f64) -> f64 {
    if up >= 0.0 {
        up
    } else {
        (up * 0.12).max(-14.0)
    }
}

/// How far below its place a piece starts.
fn rise(piece: Piece) -> f64 {
    match piece {
        Piece::Clock => 44.0,
        Piece::Line => 0.0,
        Piece::Date => 24.0,
        Piece::Note(_) => 30.0,
        Piece::Hint => 14.0,
        Piece::Keys => 18.0,
        Piece::Button => 24.0,
    }
}

// -- what is drawn ---------------------------------------------------------------------------------

/// What a panel's scene was made from.
#[derive(Debug, Clone, PartialEq)]
struct Made {
    size: (f64, f64),
    scale: f64,
    part: Part,
    pin: bool,
    /// There is a lock client to let one in (the hint promises it).
    client: bool,
    clock: String,
    date: String,
    notes: u64,
    look: Look,
}

/// A panel's scene.
struct Scene {
    made: Made,
    line: Option<Rect>,
    /// The time's characters, and whether each came with the last minute.
    digits: Vec<(Item, bool)>,
    /// The ones that went then.
    gone: Vec<Item>,
    pieces: Vec<(Piece, Vec<Item>)>,
}

/// A panel.
struct Panel {
    scene: Scene,
    /// Since when it has been lit, and since when one can see it.
    lit: Option<Instant>,
    came: Option<Instant>,
}

/// A finger on a lock without a PIN.
struct Finger {
    slot: u32,
    output: String,
    /// How high the panel is.
    high: f64,
    from: (f64, f64),
    at: (f64, f64),
    /// Where it was lately, for its speed as it lifts.
    seen: Vec<(Instant, f64)>,
}

/// The lock client's surface on a panel, as it is drawn now.
pub struct Front {
    pub surface: Option<WlSurface>,
    /// How far below its place.
    pub down: f64,
    pub alpha: f32,
}

/// The lock screen.
pub struct LockScene {
    panels: HashMap<String, Panel>,
    /// The lock has a PIN. Said by whoever makes one ([`LockScene::new`]), there is no default: a
    /// start that comes up locked draws it before anyone locks, and what the notifications say is
    /// not to be seen then.
    pin: bool,
    /// When the minute last turned.
    turned: Option<Instant>,
    finger: Option<Finger>,
    /// How far up all of it is (px).
    pull: Option<Spring>,
    /// Sent off the top: the client is about to unlock.
    sent: Option<Instant>,
    /// The hint was asked for again (a tap).
    tapped: Option<Instant>,
    /// Let in: how far it has gone (0..1).
    leaving: Option<Spring>,
    /// The line's timer runs.
    ticking: bool,
    /// The look its client has taken up ([`crate::events`], `look`).
    told: Option<Look>,
}

/// The line moves on this often: about a pixel at a time.
const TICK: Duration = Duration::from_millis(100);
/// It falls back when the client has not unlocked by then.
const SENT: Duration = Duration::from_millis(900);
/// A panel that is lit counts as seen after this at the latest.
const SEEN: Duration = Duration::from_millis(600);
/// How long arriving takes, all of it.
const ARRIVED: Duration = Duration::from_millis(1500);
const LEAVE: Params = Params { omega: 13.0, zeta: 1.0, px: 400.0 };

/// The items of a panel that shows what `made` says, laid out as `l`.
fn scene(made: Made, l: &Layout, notes: &[Note], old: Option<Scene>, glyphs: &Wanted) -> Scene {
    let look = made.look.palette;
    let soft = |t: f32| mix(look.text, look.muted, t);
    let digits: Vec<Item> = l
        .digits
        .iter()
        .map(|(c, rect)| Item::Title { rect: *rect, text: c.to_string(), size: l.size, colour: look.text })
        .collect();
    let (now, _) = halves(&made.clock);
    let mut fresh = vec![false; digits.len()];
    let mut gone = Vec::new();
    // the digits that were in these places: not another size's or look's, nor a panel's without any
    let same = |o: &Made| o.size == made.size && o.look == made.look && o.part == made.part;
    if let Some(old) = old.filter(|o| same(&o.made)) {
        let (was, _) = halves(&old.made.clock);
        if was != now {
            fresh = changed(was, now);
            let all = was.chars().count() != now.chars().count();
            gone = old
                .digits
                .into_iter()
                .enumerate()
                .filter(|(i, _)| all || fresh[*i])
                .map(|(_, d)| d.0)
                .collect();
        } else {
            fresh = old.digits.iter().map(|d| d.1).collect();
            gone = old.gone;
        }
    }
    let mut pieces = Vec::new();
    if let Some((half, rect, size)) = &l.half {
        let colour = soft(0.5);
        pieces
            .push((Piece::Clock, vec![Item::Title { rect: *rect, text: half.clone(), size: *size, colour }]));
    }
    if let Some(rect) = l.date {
        let text = cut(&made.date, rect.w, DATE);
        pieces.push((Piece::Date, vec![Item::Label { rect, text, size: DATE, colour: soft(0.4) }]));
    }
    for (i, (rect, n)) in l.notes.iter().zip(notes).enumerate() {
        pieces.push((Piece::Note(i), card(*rect, n, made.pin, &made.look, glyphs)));
    }
    if let Some(rect) = l.hint {
        let up = Rect::new(rect.x + (rect.w - ICON) / 2.0, rect.y, ICON, ICON);
        let words = Rect::new(rect.x, rect.y + ICON + 2.0, rect.w, rect.h - ICON - 2.0);
        pieces.push((
            Piece::Hint,
            vec![
                Item::Image { rect: up, key: glyphs.key(Glyph::Up, look.muted) },
                Item::Text { rect: words, text: "Swipe up to unlock".into(), size: 14.0, colour: look.muted },
            ],
        ));
    }
    Scene { line: l.line, digits: digits.into_iter().zip(fresh).collect(), gone, pieces, made }
}

/// The line icons' size.
const ICON: f64 = 22.0;

/// Something waiting, on a card at `rect`; only whose it is on a lock with a PIN.
fn card(rect: Rect, n: &Note, pin: bool, look: &Look, glyphs: &Wanted) -> Vec<Item> {
    let p = look.palette;
    let mut items = vec![Item::Box {
        rect,
        radius: CORNER,
        fill: p.surface,
        alpha: 1.0,
        edge: Some((1.0, mix(p.surface, p.text, 0.09))),
        skin: Skin::Button,
    }];
    let icon = Rect::new(rect.x + 14.0, rect.y + (rect.h - NOTE_ICON) / 2.0, NOTE_ICON, NOTE_ICON);
    items.push(match &n.icon {
        Some(name) => Item::Image { rect: icon, key: crate::shadestate::note_key(name) },
        None => {
            let by = (NOTE_ICON - ICON) / 2.0;
            let rect = Rect::new(icon.x + by, icon.y + by, ICON, ICON);
            Item::Image { rect, key: glyphs.key(Glyph::Bell, p.text) }
        }
    });
    let x = icon.x + icon.w + 14.0;
    let when = 64.0;
    let wide = rect.x + rect.w - 14.0 - x;
    let label = |y: f64, h: f64, w: f64, text: &str, size: f64, colour| Item::Label {
        rect: Rect::new(x, rect.y + y, w, h),
        text: cut(text, w, size),
        size,
        colour,
    };
    if pin || n.summary.is_empty() {
        items.push(label(0.0, rect.h, wide - when, &n.app, 16.0, p.text));
    } else {
        items.push(label(9.0, 18.0, wide - when, &n.app, 13.0, p.muted));
        items.push(label(28.0, 22.0, wide, &n.summary, 16.0, p.text));
    }
    if !n.time.is_empty() {
        let y = if pin || n.summary.is_empty() { (rect.h - 18.0) / 2.0 } else { 9.0 };
        let across = crate::glyphs::width(&n.time, 13.0).unwrap_or(40.0).min(when);
        items.push(Item::Label {
            rect: Rect::new(rect.x + rect.w - 14.0 - across, rect.y + y, across, 18.0),
            text: n.time.clone(),
            size: 13.0,
            colour: p.muted,
        });
    }
    items
}

/// `items` moved `down` px.
fn moved(items: &[Item], down: f64) -> Vec<Item> {
    let mut items = items.to_vec();
    items.iter_mut().for_each(|i| i.rect_mut().y += down);
    items
}

impl LockScene {
    /// A lock screen that has drawn nothing yet, of a lock with or without a PIN.
    pub fn new(pin: bool) -> LockScene {
        LockScene {
            panels: HashMap::new(),
            pin,
            turned: None,
            finger: None,
            pull: None,
            sent: None,
            tapped: None,
            leaving: None,
            ticking: false,
            told: None,
        }
    }

    /// How far up all of it is, and how much of it shows, on a panel `high` px high.
    fn gone(&self, high: f64, now: Instant) -> (f64, f64) {
        let pulled = self.pull.map_or(0.0, |p| p.value(now));
        let left = self.leaving.map_or(0.0, |l| l.value(now).clamp(0.0, 1.0));
        (pulled + left * high * 0.22, held_shows(pulled, high) * (1.0 - 1.7 * left).max(0.0))
    }

    /// Draw it on `output`: behind what is there (the lock client's surface) while `locked`, in
    /// front of it all on its way out.
    pub fn put(
        &mut self,
        painter: &mut Painter,
        renderer: &mut GlesRenderer,
        output: &Output,
        locked: bool,
        elements: &mut Vec<Element>,
    ) {
        let name = output.name();
        let Some(panel) = self.panels.get(&name) else {
            return;
        };
        if !locked && self.leaving.is_none() {
            return;
        }
        let now = Instant::now();
        let scale = output.current_scale().fractional_scale();
        let (s, look) = (&panel.scene, &panel.scene.made.look.palette);
        let (w, h) = s.made.size;
        let mut all = Vec::new();
        if let Some(came) = panel.came {
            let since = now.saturating_duration_since(came);
            let (up, shows) = self.gone(h, now);
            let mut draw = |what: &str, items: &[Item], down: f64, alpha: f64| {
                if alpha > 0.004 {
                    let key = format!("lock/{name}/{what}");
                    let items = moved(items, down - up);
                    all.extend(painter.elements_alpha(
                        renderer,
                        &key,
                        &items,
                        scale,
                        None,
                        (alpha * shows) as f32,
                    ));
                }
            };
            // the time, its new digits on their way in and the old ones on their way out
            let a = arrived(Piece::Clock, since);
            let down = (1.0 - a) * rise(Piece::Clock);
            let turn = self.turned.map_or(1.0, |t| arrived(Piece::Clock, now.saturating_duration_since(t)));
            let part = |fresh: bool| -> Vec<Item> {
                s.digits.iter().filter(|d| d.1 == fresh).map(|d| d.0.clone()).collect()
            };
            let roll = s.digits.first().map_or(0.0, |(_, _)| s.digit_high() * 0.55);
            draw("digits", &part(false), down, a);
            draw("new", &part(true), down + (1.0 - turn) * roll, a * turn);
            if turn < 1.0 {
                draw("old", &s.gone, down - turn * roll, a * (1.0 - turn));
            }
            // the minute, filling
            if let Some(rect) = s.line {
                let a = arrived(Piece::Line, since);
                let bar = |share: f64, fill, alpha: f64| Item::Box {
                    rect: Rect::new(rect.x, rect.y, (rect.w * share).max(rect.h), rect.h),
                    radius: rect.h / 2.0,
                    fill,
                    alpha: alpha as f32,
                    edge: None,
                    skin: Skin::Plain,
                };
                let ms = std::time::UNIX_EPOCH.elapsed().unwrap_or_default().as_millis() % 60_000;
                let mut line = vec![bar(a, mix(look.background, look.text, 0.16), 1.0)];
                if turn < 1.0 {
                    line.push(bar(a, look.accent, 1.0 - turn));
                }
                line.push(bar(a * ms as f64 / 60_000.0, look.accent, 1.0));
                draw("line", &line, 0.0, a.min(1.0));
            }
            for (n, (piece, items)) in s.pieces.iter().enumerate() {
                let a = arrived(*piece, since);
                let mut down = (1.0 - a) * rise(*piece);
                if *piece == Piece::Hint {
                    let asked = self
                        .tapped
                        .map(|t| now.saturating_duration_since(t) + Duration::from_secs_f64(NUDGE_AFTER));
                    down -= nudge(since).max(asked.map_or(0.0, nudge));
                }
                draw(&format!("{n}"), items, down, a);
            }
        }
        // the ground: whole until the owner is in
        let left = self.leaving.map_or(0.0, |l| l.value(now).clamp(0.0, 1.0));
        let ground = Item::Box {
            rect: Rect::new(0.0, 0.0, w, h),
            radius: 0.0,
            fill: look.background,
            alpha: 1.0,
            edge: None,
            skin: Skin::Bar,
        };
        let alpha = if locked { 1.0 } else { 1.0 - left };
        let key = format!("lock/{name}/ground");
        all.extend(painter.elements_alpha(renderer, &key, &[ground], scale, None, alpha as f32));
        if locked {
            elements.extend(all);
        } else {
            elements.splice(0..0, all);
        }
    }
}

impl Scene {
    fn digit_high(&self) -> f64 {
        match self.digits.first() {
            Some((Item::Title { rect, .. }, _)) => rect.h,
            _ => 0.0,
        }
    }
}

// -- the live part ---------------------------------------------------------------------------------

impl DuoWc {
    /// What each panel shows while locked.
    fn lock_parts(&self) -> Vec<(String, Part)> {
        let places: Vec<Place> = self
            .outputs
            .iter()
            .filter_map(|o| {
                let (name, g) = (o.name(), self.space.output_geometry(o)?);
                let (lit, external) = (self.is_lit(&name), crate::extout::is_external(&name));
                Some(Place { name, at: (g.loc.x, g.loc.y), lit, external })
            })
            .collect();
        parts(&places, self.lockscene.pin)
    }

    /// What the lock client paints by (get_state's `lock`): duo-wc draws the rest, the panels the
    /// way in is on, the clock's, and the interface's colours.
    pub fn lock_summary(&self) -> serde_json::Value {
        let parts = self.lock_parts();
        let on = |which: fn(&Part) -> bool| -> Vec<&str> {
            parts.iter().filter(|(_, p)| which(p)).map(|(n, _)| n.as_str()).collect()
        };
        let p = crate::look::palette();
        let hex = |c: crate::look::Rgb| {
            let [r, g, b] = c.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
            format!("#{r:02X}{g:02X}{b:02X}")
        };
        serde_json::json!({
            "scene": true,
            "clock": on(|p| p.clock),
            "unlock": on(|p| p.unlock),
            "look": {
                "theme": crate::look::theme().name(),
                "corner": crate::look::corner(),
                "background": hex(p.background), "surface": hex(p.surface), "raised": hex(p.raised),
                "text": hex(p.text), "muted": hex(p.muted), "accent": hex(p.accent),
            },
        })
    }

    /// The phone is locked from now on.
    pub fn lock_scene_begin(&mut self) {
        let ticking = self.lockscene.ticking;
        self.lockscene = LockScene { ticking, ..LockScene::new(crate::lock::policy_has_pin()) };
        // there from the first locked frame
        self.lock_scene_update();
    }

    /// The owner is in: it leaves, over what was there.
    pub fn lock_scene_leave(&mut self) {
        let s = &mut self.lockscene;
        (s.finger, s.sent, s.tapped) = (None, None, None);
        if s.panels.values().any(|p| p.came.is_some()) {
            s.leaving = Some(Spring::new(0.0, 1.0, Instant::now(), LEAVE));
        } else {
            s.panels.clear();
        }
    }

    /// The lock client's surface on `output` as it is drawn now.
    pub fn lock_front(&self, output: &Output) -> Front {
        let surface = self.lock_surface(output);
        let panel = self.lockscene.panels.get(&output.name());
        let Some((panel, came)) = panel.and_then(|p| Some((p, p.came?))) else {
            return Front { surface, down: 0.0, alpha: 0.0 };
        };
        let now = Instant::now();
        let piece = if self.lockscene.pin { Piece::Keys } else { Piece::Button };
        let a = arrived(piece, now.saturating_duration_since(came));
        let (up, shows) = self.lockscene.gone(panel.scene.made.size.1, now);
        Front { surface, down: (1.0 - a) * rise(piece) - up, alpha: (a * shows) as f32 }
    }

    /// Whether something of it moves (the next frame draws again).
    pub fn lock_scene_animating(&self) -> bool {
        let now = Instant::now();
        let s = &self.lockscene;
        if s.panels.is_empty() {
            return false;
        }
        let lately =
            |t: Option<Instant>, for_: Duration| t.is_some_and(|t| now.saturating_duration_since(t) < for_);
        let nudging = Duration::from_secs_f64(NUDGE_AFTER + 2.0 * NUDGE);
        s.leaving.is_some_and(|l| !l.done(now))
            || s.pull.is_some_and(|p| !p.done(now))
            || lately(s.turned, ARRIVED)
            || lately(s.tapped, Duration::from_secs_f64(2.0 * NUDGE))
            || s.panels.values().any(|p| {
                let hint = p.scene.pieces.iter().any(|(piece, _)| *piece == Piece::Hint);
                lately(p.came, if hint { nudging } else { ARRIVED })
            })
    }

    /// Bring it up to date (each turn of the loop).
    pub fn lock_scene_update(&mut self) {
        let now = Instant::now();
        if !self.lock.locked {
            if self.lockscene.leaving.is_some_and(|l| l.done(now)) || self.ambient.is_some() {
                self.lockscene.leaving = None;
                self.lockscene.panels.clear();
                self.queue_redraw_all();
            }
            return;
        }
        let parts = self.lock_parts();
        let (clock, date) = (crate::shadestate::clock(), crate::shadestate::date());
        let mut changed = false;
        for (name, part) in &parts {
            changed |= self.lock_scene_panel(name, *part, &clock, &date, now);
        }
        self.lockscene.panels.retain(|n, _| parts.iter().any(|(name, _)| name == n));
        // the client's keys and buttons go with a theme that changes meanwhile (dark at sunset)
        let look = Look { theme: crate::look::theme(), palette: crate::look::palette() };
        if self.lockscene.told.replace(look).is_some_and(|told| told != look) {
            crate::ipc::broadcast(self, &serde_json::json!({ "event": "look" }));
        }
        // sent off the top, and the client did not let anyone in: back
        if self.lockscene.sent.is_some_and(|t| now.saturating_duration_since(t) > SENT) {
            self.lockscene.sent = None;
            if let Some(pull) = self.lockscene.pull.as_mut() {
                pull.retarget(0.0, now);
            }
            changed = true;
        }
        if changed {
            self.queue_redraw_all();
        }
        self.lock_scene_tick();
    }

    /// Make a panel's scene again if what it shows has changed; whether it has to be drawn again.
    fn lock_scene_panel(&mut self, name: &str, part: Part, clock: &str, date: &str, now: Instant) -> bool {
        let Some(output) = self.output_by_name(name) else {
            return false;
        };
        let Some(size) = self.space.output_geometry(&output).map(|g| (g.size.w as f64, g.size.h as f64))
        else {
            return false;
        };
        let made = Made {
            size,
            scale: output.current_scale().fractional_scale(),
            part,
            pin: self.lockscene.pin,
            client: self.lock_surface(&output).is_some(),
            clock: clock.to_owned(),
            date: date.to_owned(),
            notes: self.shade_notes().1,
            look: Look { theme: crate::look::theme(), palette: crate::look::palette() },
        };
        let mut changed = false;
        if self.lockscene.panels.get(name).is_none_or(|p| p.scene.made != made) {
            changed = true;
            let notes = self.shade_notes().0.to_vec();
            let wide = |t: &str, s: f64| {
                crate::glyphs::display_width(t, s).unwrap_or(t.chars().count() as f64 * 0.55 * s)
            };
            let face = Face { wide: &wide, lead: &|c| crate::glyphs::display_lead(c).unwrap_or(0.0) };
            let mut l = layout(size, part, made.pin, clock, notes.len(), &face);
            if !made.client {
                l.hint = None;
            }
            let icon_px = (NOTE_ICON * made.scale).round().max(1.0) as u32;
            for icon in notes.iter().take(l.notes.len()).filter_map(|n| n.icon.as_ref()) {
                self.shade_want_note(icon, icon_px);
            }
            let glyphs = Wanted::new(ICON, made.scale);
            let old = self.lockscene.panels.remove(name);
            let (lit, came, old) = old.map_or((None, None, None), |p| (p.lit, p.came, Some(p.scene)));
            if old.as_ref().is_some_and(|o| o.made.clock != made.clock) {
                self.lockscene.turned = Some(now);
            }
            let scene = scene(made, &l, &notes, old, &glyphs);
            self.shade_make(glyphs);
            self.lockscene.panels.insert(name.to_owned(), Panel { scene, lit, came });
        }
        // it arrives as the panel lights up
        let lit = self.is_lit(name) && self.ambient.is_none();
        let shows = lit && self.panel_shows(name);
        if let Some(panel) = self.lockscene.panels.get_mut(name) {
            if !lit {
                (panel.lit, panel.came) = (None, None);
            } else {
                let since = *panel.lit.get_or_insert(now);
                if panel.came.is_none() && (shows || now.saturating_duration_since(since) > SEEN) {
                    panel.came = Some(now);
                    changed = true;
                }
            }
        }
        changed
    }

    /// The minute's line moves on while a locked panel is lit.
    fn lock_scene_tick(&mut self) {
        let seen =
            |state: &DuoWc| state.lock.locked && state.lockscene.panels.values().any(|p| p.lit.is_some());
        if self.lockscene.ticking || !seen(self) {
            return;
        }
        let inserted =
            self.loop_handle.insert_source(Timer::from_duration(TICK), move |_, _, state: &mut DuoWc| {
                if !seen(state) {
                    state.lockscene.ticking = false;
                    return TimeoutAction::Drop;
                }
                let drawn = |p: &Panel| p.lit.is_some() && p.scene.line.is_some();
                let with_clock: Vec<Output> = state
                    .outputs
                    .iter()
                    .filter(|o| state.lockscene.panels.get(&o.name()).is_some_and(drawn))
                    .cloned()
                    .collect();
                for output in with_clock {
                    state.queue_redraw_output(&output);
                }
                TimeoutAction::ToDuration(TICK)
            });
        match inserted {
            Ok(_) => self.lockscene.ticking = true,
            Err(err) => tracing::warn!(?err, "lock screen: no timer"),
        }
    }

    // -- fingers -------------------------------------------------------------------------------------

    /// A finger down on a locked panel: without a PIN it takes the lock screen along. The client
    /// has the finger too, and decides.
    pub fn lock_scene_touch_down(&mut self, slot: u32, output: &str, at: Point<f64, Logical>) {
        let s = &self.lockscene;
        if !self.lock.locked || s.pin || s.finger.is_some() || s.sent.is_some() {
            return;
        }
        let Some(o) = self.output_by_name(output).filter(|o| self.lock_surface(o).is_some()) else {
            return;
        };
        let Some(high) = self.space.output_geometry(&o).map(|g| g.size.h as f64) else {
            return;
        };
        let at = (at.x, at.y);
        let seen = vec![(Instant::now(), at.1)];
        self.lockscene.finger = Some(Finger { slot, output: output.to_owned(), high, from: at, at, seen });
    }

    /// The panel of the finger that takes it along, if it is this one.
    pub fn lock_scene_finger(&self, slot: u32) -> Option<String> {
        self.lockscene.finger.as_ref().filter(|f| f.slot == slot).map(|f| f.output.clone())
    }

    /// It is at `at`.
    pub fn lock_scene_touch_motion(&mut self, at: Point<f64, Logical>) {
        let now = Instant::now();
        let Some(f) = self.lockscene.finger.as_mut() else {
            return;
        };
        f.at = (at.x, at.y);
        f.seen.retain(|(t, _)| now.saturating_duration_since(*t) < Duration::from_millis(80));
        f.seen.push((now, at.y));
        let up = follows(f.from.1 - f.at.1);
        self.lockscene.pull = Some(Spring::at(up, now, Params::SNAPPY));
        self.queue_redraw_all();
    }

    /// It lifted: off the top if that unlocks, else back.
    pub fn lock_scene_touch_up(&mut self, slot: u32) {
        if self.lock_scene_finger(slot).is_none() {
            return;
        }
        let now = Instant::now();
        let Some(f) = self.lockscene.finger.take() else {
            return;
        };
        let (dx, dy) = (f.at.0 - f.from.0, f.at.1 - f.from.1);
        let speed = match (f.seen.first(), f.seen.last()) {
            (Some(a), Some(b)) if b.0 > a.0 => (a.1 - b.1) / b.0.duration_since(a.0).as_secs_f64().max(0.008),
            _ => 0.0,
        };
        let up = follows(-dy);
        if unlocks(dx, dy, f.high) {
            self.lockscene.sent = Some(now);
            let far = (f.high * 0.6).max(up + 40.0);
            self.lockscene.pull =
                Some(Spring::moving(up, speed.clamp(0.0, 4000.0), far, now, Params::SMOOTH));
        } else {
            self.lockscene.pull =
                Some(Spring::moving(up, speed.clamp(-1500.0, 1500.0), 0.0, now, Params::SNAPPY));
            if dx.hypot(dy) < 12.0 {
                // a tap: how it is done
                self.lockscene.tapped = Some(now);
            }
        }
        self.queue_redraw_all();
    }

    /// The touches are gone (the screen switched, the session paused).
    pub fn lock_scene_touch_cancel(&mut self) {
        if self.lockscene.finger.take().is_some() {
            if let Some(pull) = self.lockscene.pull.as_mut() {
                pull.retarget(0.0, Instant::now());
            }
            self.queue_redraw_all();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STACKED: (f64, f64) = (757.0, 538.0);
    const BESIDE: (f64, f64) = (538.0, 757.0);

    fn place(name: &str, at: (i32, i32), lit: bool) -> Place {
        Place { name: name.into(), at, lit, external: !name.starts_with("DSI") }
    }

    fn part(parts: &[(String, Part)], name: &str) -> Part {
        parts.iter().find(|(n, _)| n == name).unwrap_or_else(|| panic!("no {name}")).1
    }

    fn wide(text: &str, size: f64) -> f64 {
        text.chars().map(|c| if c == ':' || c == ' ' { 0.28 } else { 0.58 }).sum::<f64>() * size
    }

    fn lead(c: char) -> f64 {
        if c == '1' {
            0.08
        } else {
            0.04
        }
    }

    const FACE: Face = Face { wide: &wide, lead: &lead };

    const CLOCK: Part = Part { clock: true, unlock: false, notes: false };
    const IN: Part = Part { clock: false, unlock: true, notes: true };
    const ALL: Part = Part { clock: true, unlock: true, notes: true };

    #[test]
    fn both_panels_are_one_lock_screen() {
        // stacked: the upper one first; side by side: the left one
        for at in [(0, 538), (538, 0)] {
            let p = parts(&[place("DSI-2", at, true), place("DSI-1", (0, 0), true)], false);
            assert_eq!(part(&p, "DSI-1"), CLOCK);
            assert_eq!(part(&p, "DSI-2"), IN);
        }
    }

    #[test]
    fn a_pins_keys_leave_the_notifications_under_the_clock() {
        let p = parts(&[place("DSI-1", (0, 0), true), place("DSI-2", (538, 0), true)], true);
        assert_eq!(part(&p, "DSI-1"), Part { clock: true, unlock: false, notes: true });
        assert_eq!(part(&p, "DSI-2"), Part { clock: false, unlock: true, notes: false });
    }

    #[test]
    fn one_lit_panel_has_it_all() {
        let panels = [place("DSI-1", (0, 0), false), place("DSI-2", (538, 0), true)];
        assert_eq!(part(&parts(&panels, false), "DSI-2"), ALL);
        // no room for them beside the keys
        assert_eq!(part(&parts(&panels, true), "DSI-2"), Part { notes: false, ..ALL });
        // a dark one can still let the owner in, whatever lights it
        assert!(part(&parts(&panels, true), "DSI-1").unlock);
    }

    #[test]
    fn while_none_is_lit_both_count() {
        let p = parts(&[place("DSI-1", (0, 0), false), place("DSI-2", (538, 0), false)], false);
        assert_eq!((part(&p, "DSI-1"), part(&p, "DSI-2")), (CLOCK, IN));
        assert!(parts(&[], false).is_empty());
    }

    #[test]
    fn a_display_on_the_cable_shows_the_time() {
        let cable = place("DP-1", (-1920, 0), true);
        let p = parts(&[cable.clone(), place("DSI-1", (0, 0), true), place("DSI-2", (538, 0), true)], false);
        assert_eq!((part(&p, "DP-1"), part(&p, "DSI-1"), part(&p, "DSI-2")), (CLOCK, CLOCK, IN));
        // alone lit, it is the way in too
        let p = parts(&[cable, place("DSI-1", (0, 0), false)], false);
        assert_eq!(part(&p, "DP-1"), ALL);
    }

    #[test]
    fn the_time_in_halves() {
        assert_eq!(halves("14:05"), ("14:05", ""));
        assert_eq!(halves("2:05 PM"), ("2:05", "PM"));
        assert_eq!(halves(""), ("", ""));
    }

    #[test]
    fn only_the_digits_that_change_roll() {
        assert_eq!(changed("10:24", "10:25"), [false, false, false, false, true]);
        assert_eq!(changed("10:59", "11:00"), [false, true, false, true, true]);
        assert_eq!(changed("9:59", "10:00"), [true; 5]);
        assert_eq!(changed("10:24", "10:24"), [false; 5]);
    }

    #[test]
    fn the_unlocking_swipe_is_the_lock_clients() {
        // lockpad.py: at least 90 px, or 12 % of the panel, up, and more up than sideways
        assert!(unlocks(0.0, -90.0, 538.0) && !unlocks(0.0, -89.0, 538.0));
        assert!(!unlocks(0.0, -100.0, 1000.0) && unlocks(0.0, -120.0, 1000.0));
        assert!(!unlocks(95.0, -95.0, 538.0) && unlocks(94.0, -95.0, 538.0));
        assert!(!unlocks(0.0, 200.0, 538.0));
    }

    #[test]
    fn everything_is_on_its_panel_and_nothing_on_something_else() {
        for size in [STACKED, BESIDE] {
            for (part, pin) in [
                (CLOCK, false),
                (IN, false),
                (ALL, false),
                (Part { clock: true, unlock: false, notes: true }, true),
                (Part { notes: false, ..ALL }, true),
            ] {
                for clock in ["10:24", "12:08 PM", "1:11 AM"] {
                    let l = layout(size, part, pin, clock, 9, &FACE);
                    let mut rects: Vec<Rect> = l.digits.iter().map(|(_, r)| *r).collect();
                    rects.extend(l.half.iter().map(|(_, r, _)| *r));
                    rects.extend(l.line.iter().chain(&l.date).chain(&l.notes).chain(&l.hint));
                    let panel = Rect::new(0.0, 0.0, size.0, size.1);
                    for (n, r) in rects.iter().enumerate() {
                        assert!(panel.contains_rect(*r), "{clock} {part:?} {r:?} on {size:?}");
                        for other in &rects[n + 1..] {
                            let apart = r.x + r.w <= other.x + 0.01
                                || other.x + other.w <= r.x + 0.01
                                || r.y + r.h <= other.y + 0.01
                                || other.y + other.h <= r.y + 0.01;
                            assert!(apart, "{clock} {part:?} on {size:?}: {r:?} over {other:?}");
                        }
                    }
                    assert_eq!(l.digits.is_empty(), !part.clock);
                    assert_eq!(l.line.is_some(), part.clock);
                    assert_eq!(l.hint.is_some(), part.unlock && !pin, "a PIN's keys say it themselves");
                    assert_eq!(l.notes.is_empty(), !part.notes);
                }
            }
        }
    }

    #[test]
    fn the_time_stays_put_as_it_changes() {
        let at = |clock: &str| layout(STACKED, CLOCK, false, clock, 0, &FACE).digits;
        let (a, b) = (at("10:24"), at("10:31"));
        for (x, y) in a.iter().zip(&b) {
            assert_eq!(x.1, y.1);
        }
    }

    #[test]
    fn the_time_begins_where_the_line_and_the_date_do() {
        // its ink, not the room around the first digit: a 1 stands far into its width
        for clock in ["10:24", "20:24", "9:41"] {
            let l = layout(BESIDE, CLOCK, false, clock, 0, &FACE);
            let (c, rect) = l.digits[0];
            let ink = rect.x + (rect.w - wide(&c.to_string(), l.size)) / 2.0 + lead(c) * l.size;
            let line = l.line.expect("a line");
            assert!((ink - line.x).abs() < 0.01, "{clock}: {ink} beside {line:?}");
            let last = l.digits.last().expect("a digit").1;
            assert!(last.x + last.w <= line.x + line.w + 0.01, "{clock}");
        }
    }

    #[test]
    fn the_clock_is_large_on_a_panel_of_its_own_and_makes_room_for_the_keys() {
        let alone = layout(STACKED, CLOCK, false, "10:24", 0, &FACE).size;
        let keys = layout(STACKED, Part { notes: false, ..ALL }, true, "10:24", 0, &FACE);
        assert!(alone > 150.0, "{alone}");
        assert!(keys.size < 90.0);
        // the PIN's dots are at 27 % of the panel, its keys from 36 % (lockclient.py, lockpad.py)
        let date = keys.date.expect("a date");
        assert!(date.y + date.h <= STACKED.1 * 0.30, "{date:?}");
    }

    #[test]
    fn as_many_notifications_as_fit_above_the_emergency_button() {
        for size in [STACKED, BESIDE] {
            let l = layout(size, IN, false, "10:24", 9, &FACE);
            assert!(l.notes.len() >= 3, "{size:?}: {}", l.notes.len());
            // the button is 36 px high around 74 % (on its side) or 78 % (emergencymodel.py)
            let button = size.1 * if size.0 > size.1 { 0.74 } else { 0.78 } - 18.0;
            assert!(l.notes.iter().all(|r| r.y + r.h <= button - 6.0), "{size:?}");
            let hint = l.hint.expect("a hint");
            assert!(hint.y >= button + 36.0 + 4.0, "{hint:?} under the button of {size:?}");
        }
        assert_eq!(layout(STACKED, IN, false, "10:24", 2, &FACE).notes.len(), 2);
    }

    const MS: Duration = Duration::from_millis(1);

    #[test]
    fn it_arrives_piece_by_piece_and_rests() {
        let order = [Piece::Clock, Piece::Line, Piece::Date, Piece::Note(0), Piece::Note(1), Piece::Hint];
        for p in order {
            assert_eq!(arrived(p, Duration::ZERO), 0.0, "{p:?}");
            assert_eq!(arrived(p, 1600 * MS), 1.0, "{p:?} rests");
        }
        let halfway = order.map(|p| arrived(p, 260 * MS));
        assert!(halfway.windows(2).all(|w| w[0] > w[1]), "{halfway:?}");
        assert!(halfway[0] > 0.7, "the time is there at once: {halfway:?}");
        // what lets one in is not waited for
        assert!(arrived(Piece::Keys, 300 * MS) > 0.8);
    }

    #[test]
    fn a_panel_the_clock_comes_to_shows_every_digit() {
        // the phone turned round: the same minute, the parts swapped between the panels
        let made = |part: Part| Made {
            size: STACKED,
            scale: 2.5,
            part,
            pin: false,
            client: true,
            clock: "10:24".into(),
            date: "Monday 14 December".into(),
            notes: 0,
            look: Look { theme: crate::look::theme(), palette: crate::look::palette() },
        };
        let show = |part: Part, old: Option<Scene>| {
            let l = layout(STACKED, part, false, "10:24", 0, &FACE);
            scene(made(part), &l, &[], old, &Wanted::new(ICON, 2.5))
        };
        let turned = show(CLOCK, Some(show(IN, None)));
        assert_eq!(turned.digits.len(), 5);
        assert!(turned.gone.is_empty());
        assert_eq!(show(CLOCK, Some(turned)).digits.len(), 5, "and the same again");
    }

    #[test]
    fn the_notifications_rise_clear_of_the_button_under_them() {
        let down = |p: Piece, t: u32| (1.0 - arrived(p, t * MS)) * rise(p);
        let l = layout(BESIDE, IN, false, "10:24", MAX_NOTES, &FACE);
        let button = BESIDE.1 * 0.78 - 18.0;
        for t in (0..1600).step_by(10) {
            for (i, r) in l.notes.iter().enumerate() {
                let bottom = r.y + r.h + down(Piece::Note(i), t);
                assert!(bottom < button + down(Piece::Button, t), "{t} ms, the {i}th");
            }
        }
    }

    #[test]
    fn the_hint_nudges_and_then_rests() {
        assert_eq!(nudge(Duration::ZERO), 0.0);
        let highest = (0..3000).step_by(10).map(|t| nudge(t * MS)).fold(0.0, f64::max);
        assert!((4.0..12.0).contains(&highest), "{highest}");
        assert!((3000..9000).step_by(50).all(|t| nudge(t * MS) == 0.0), "it does not go on for ever");
    }

    #[test]
    fn it_follows_the_finger_up_and_hardly_down() {
        assert_eq!(follows(80.0), 80.0);
        assert!((-4.0..0.0).contains(&follows(-30.0)) && follows(-900.0) == -14.0);
    }

    #[test]
    fn what_the_finger_takes_along_fades() {
        assert_eq!(held_shows(0.0, 538.0), 1.0);
        assert!(held_shows(120.0, 538.0) < 0.85);
        assert!(held_shows(5000.0, 538.0) >= 0.0);
        assert!(held_shows(60.0, 538.0) > held_shows(120.0, 538.0));
    }
}
