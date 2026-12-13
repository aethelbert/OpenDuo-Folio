//! Folio's multitasking, the pure part: where its cards are and how they move.
//!
//! The owner, 2026-12-13: "Fix multitasking - it feels janky still." The frames were on time (90
//! a second, measured); what jumped was the motion: cards flew on a fixed curve and the tint and
//! the glass came and went at once, a card swiped away hopped back to its place before it went,
//! scrolling stopped dead. Here everything is on a spring ([`crate::spring`]) that can be given
//! a new end halfway:
//!
//! - **In and out** ([`Deck::progress`]): one way from the windows in their places (0) to the
//!   cards in theirs (1), the tint and the glass with it, and back the same way. What was on the
//!   screen shrinks into its card; the other cards come up where they belong ([`flight`]).
//! - **The column** ([`spread`]): one screen shows one card in its middle with the next ones
//!   peeking in; stacked, each screen holds one whole card, so none rests across the hinge. It
//!   follows the finger, goes on with its speed, gives a little past its ends and comes to rest
//!   on a card ([`rest`]).
//! - **Swiped to a side** ([`thrown`]) a card leaves with the finger's speed and the others close
//!   up behind it; a card whose app does not go comes back.
//!
//! Positions along the column are logical px with the hinge cut out: each panel's area
//! continues where the one before it ends ([`thumb`]).

use std::collections::HashMap;
use std::time::Instant;

use crate::overview::{Drag, Rect, GAP, LABEL, TAP_SLOP};
use crate::spring::{Params, Spring};

/// A window for the deck: its id and its size (logical px).
pub type Sized = (u64, f64, f64);

/// A card's share of its panel's width.
pub const WIDTH_SHARE: f64 = 0.78;
/// A card's share of the area's height with its label: one screen (the next cards peek in), and
/// stacked (a screen each).
pub const HEIGHT_SHARE: f64 = 0.8;
/// Stacked: see [`HEIGHT_SHARE`].
pub const STACK_SHARE: f64 = 0.86;
/// How small a card that was not on the screen starts as it comes up.
pub const POP: f64 = 0.92;

/// In and out: a share of the way, no overshoot (about 300 ms).
const FLIGHT: Params = Params { omega: 22.0, zeta: 1.0, px: crate::spring::SHARE_PX };
/// The column coming to rest on a card.
const REST: Params = Params { omega: 13.0, zeta: 1.0, px: 1.0 };
/// The cards closing up.
const GLIDE: Params = Params { omega: 18.0, zeta: 0.9, px: 1.0 };
/// A card leaving to a side.
const AWAY: Params = Params { omega: 14.0, zeta: 1.0, px: 1.0 };
/// The message that nothing is open, coming up.
const FADE: Params = Params { omega: 16.0, zeta: 1.0, px: crate::spring::SHARE_PX };

/// A finger this fast along the column (px a second) goes on to another card at least.
pub const FLICK: f64 = 300.0;
/// A finger this fast across it throws the card away, however short its way.
pub const THROW: f64 = 500.0;
/// A slow swipe closes from this far (or this share of the card's width).
const THROW_FAR: f64 = 90.0;
const THROW_SHARE: f64 = 0.35;
/// A quick tap may wander this far: a finger that comes down rolling is still a tap.
const QUICK_SLOP: f64 = 24.0;
const QUICK_MS: u64 = 250;
/// How much of the finger's way past an end the column goes.
const GIVE: f64 = 0.35;

/// A card's place in the column.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    /// Its window.
    pub id: u64,
    /// Where its label's top is along the column.
    pub at: f64,
    /// Its picture's width.
    pub w: f64,
    /// Its picture's height.
    pub h: f64,
    /// How much its window is scaled down.
    pub scale: f64,
}

/// The column: its cards' places and where its scroll comes to rest, in order.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Spread {
    /// The cards.
    pub places: Vec<Place>,
    /// The scrolls at which it rests (never empty once spread).
    pub rests: Vec<f64>,
}

impl Spread {
    /// The furthest it scrolls.
    pub fn max(&self) -> f64 {
        self.rests.last().copied().unwrap_or(0.0)
    }
}

/// The column of `windows` over `areas` (one panel, or two stacked ones, the upper first), its
/// first `skip` cells left free.
pub fn spread(areas: &[Rect], windows: &[Sized], skip: usize) -> Spread {
    let Some(first) = areas.first() else {
        return Spread { places: Vec::new(), rests: vec![0.0] };
    };
    let low = areas.iter().map(|a| a.h).fold(f64::INFINITY, f64::min);
    let view: f64 = areas.iter().map(|a| a.h).sum();
    let share = if areas.len() > 1 { STACK_SHARE } else { HEIGHT_SHARE };
    let card = |(id, w, h): &Sized| {
        let (w, h) = (w.max(1.0), h.max(1.0));
        let scale = (first.w * WIDTH_SHARE / w).min((low * share - LABEL) / h).max(0.01);
        Place { id: *id, at: 0.0, w: w * scale, h: h * scale, scale }
    };
    let mut places: Vec<Place> = windows.iter().map(card).collect();
    let mut rests = Vec::new();
    if areas.len() > 1 {
        // a screen each, in its middle
        let cell = view / areas.len() as f64;
        for (k, p) in places.iter_mut().enumerate() {
            p.at = (k + skip) as f64 * cell + (cell - LABEL - p.h) / 2.0;
        }
        rests.extend((0..=(places.len() + skip).saturating_sub(areas.len())).map(|k| k as f64 * cell));
    } else {
        let mut at = places.first().map(|p| (view - LABEL - p.h) / 2.0).unwrap_or(0.0);
        for p in places.iter_mut() {
            p.at = at;
            rests.push(at + (LABEL + p.h) / 2.0 - view / 2.0);
            at += LABEL + p.h + GAP;
        }
        if rests.is_empty() {
            rests.push(0.0);
        }
    }
    Spread { places, rests }
}

/// A card's picture on area `i`, `along` the column (scroll taken off) and `across` px aside.
pub fn thumb(areas: &[Rect], i: usize, place: &Place, along: f64, across: f64) -> Rect {
    let before: f64 = areas.iter().take(i).map(|a| a.h).sum();
    let area = areas.get(i).copied().unwrap_or_default();
    Rect::new(area.x + (area.w - place.w) / 2.0 + across, area.y + along - before + LABEL, place.w, place.h)
}

/// Where the column rests when let go at `at` going `speed` (px a second): the nearest rest to
/// where it was heading; flicked ([`FLICK`]), the next card at least.
pub fn rest(rests: &[f64], at: f64, speed: f64) -> f64 {
    // a fling's way on, as far as it would roll
    const ROLL: f64 = 0.25;
    let nearest = |x: f64| rests.iter().copied().min_by(|a, b| (a - x).abs().total_cmp(&(b - x).abs()));
    let Some(to) = nearest(at + speed * ROLL) else {
        return 0.0;
    };
    let next = if speed >= FLICK {
        rests.iter().copied().find(|r| *r > at + 0.5).filter(|r| *r > to)
    } else if speed <= -FLICK {
        rests.iter().rev().copied().find(|r| *r < at - 0.5).filter(|r| *r < to)
    } else {
        None
    };
    next.unwrap_or(to)
}

/// The scroll shown for the finger's `raw` one: past an end (0, `max`) it gives a little.
pub fn soft(raw: f64, max: f64) -> f64 {
    let inside = raw.clamp(0.0, max.max(0.0));
    inside + (raw - inside) * GIVE
}

/// The finger's scroll that shows `shown` ([`soft`] back).
pub fn raw(shown: f64, max: f64) -> f64 {
    let inside = shown.clamp(0.0, max.max(0.0));
    inside + (shown - inside) / GIVE
}

/// Whether a finger that went `far` at most and stayed `ms` tapped.
pub fn tapped(far: f64, ms: u64) -> bool {
    far < TAP_SLOP || (far < QUICK_SLOP && ms <= QUICK_MS)
}

/// What a finger `(dx, dy)` from where it went down does on a card.
pub fn classify(dx: f64, dy: f64) -> Drag {
    if dx.hypot(dy) < TAP_SLOP {
        Drag::Pending
    } else if dy.abs() >= dx.abs() {
        Drag::Scroll
    } else {
        Drag::Dismiss
    }
}

/// Whether a card let go `dx` px aside at `speed` (px a second) goes: 1 to the right, -1 to the
/// left; None: it comes back.
pub fn thrown(dx: f64, speed: f64, card_w: f64) -> Option<f64> {
    let way = dx.signum();
    let on = speed * way;
    let far = dx.abs() >= THROW_FAR.min(card_w * THROW_SHARE) && on > -THROW / 2.0;
    let fast = dx.abs() >= TAP_SLOP && on >= THROW;
    (far || fast).then_some(way)
}

/// Whether letting go of the background closes multitasking: always, unless the finger scrolled.
pub fn background_closes(drag: Drag, scrolled: f64) -> bool {
    drag != Drag::Scroll || scrolled.abs() < TAP_SLOP
}

/// A card `p` of the way in (0: multitasking away, 1: there) with its picture's place `place`:
/// from its window's own place where that shows (`window`), else coming up where it belongs.
/// With how much of it shows.
pub fn flight(window: Option<Rect>, place: Rect, p: f64) -> (Rect, f32) {
    let mix = |a: f64, b: f64| a + (b - a) * p;
    match window {
        Some(w) => {
            (Rect::new(mix(w.x, place.x), mix(w.y, place.y), mix(w.w, place.w), mix(w.h, place.h)), 1.0)
        }
        None => (crate::paint::grown(place, place.center(), mix(POP, 1.0)), p as f32),
    }
}

/// The windows' order in the column: what is on the screens first (`shown`, the upper screen's
/// before the lower one's), then the rest by `recent`.
pub fn order(recent: &[u64], shown: &[u64]) -> Vec<u64> {
    let first = shown.iter().filter(|id| recent.contains(id));
    let rest = recent.iter().filter(|id| !shown.contains(id));
    first.chain(rest).copied().collect()
}

/// A card on its way.
#[derive(Debug, Clone, Copy)]
struct Motion {
    /// Its label's top along the column.
    along: Spring,
    /// How far it is aside from its place.
    across: Spring,
}

/// The cards as they are now.
#[derive(Debug, Clone)]
pub struct Deck {
    spread: Spread,
    cards: HashMap<u64, Motion>,
    scroll: Spring,
    shown: Spring,
    bare: Option<Spring>,
}

impl Deck {
    /// Multitasking coming in.
    pub fn new(now: Instant) -> Deck {
        Deck {
            spread: Spread { places: Vec::new(), rests: vec![0.0] },
            cards: HashMap::new(),
            scroll: Spring::at(0.0, now, REST),
            shown: Spring::new(0.0, 1.0, now, FLIGHT),
            bare: None,
        }
    }

    /// The column as last arranged.
    pub fn spread(&self) -> &Spread {
        &self.spread
    }

    /// The column is `spread` now: a card that has another place glides there, a new one is in
    /// its place, the scroll stays within it.
    pub fn arrange(&mut self, spread: Spread, now: Instant) {
        for p in &spread.places {
            match self.cards.get_mut(&p.id) {
                Some(m) if (m.along.to - p.at).abs() > 0.5 => {
                    if self.spread.places.iter().any(|q| q.id == p.id) {
                        m.along.retarget(p.at, now);
                    } else {
                        // it was out of the column (it comes back): the others make room
                        m.along = Spring::at(p.at, now, GLIDE);
                    }
                }
                Some(_) => {}
                None => {
                    let at = Spring::at(p.at, now, GLIDE);
                    self.cards.insert(p.id, Motion { along: at, across: Spring::at(0.0, now, GLIDE) });
                }
            }
        }
        let max = spread.max();
        if self.scroll.to > max + 0.5 {
            self.scroll = Spring::new(self.scroll.value(now), max, now, REST);
        }
        let empty = if spread.places.is_empty() { 1.0 } else { 0.0 };
        match self.bare.as_mut() {
            Some(b) => b.retarget(empty, now),
            None => self.bare = Some(Spring::at(empty, now, FADE)),
        }
        self.spread = spread;
    }

    /// The card of `id` is no more.
    pub fn forget(&mut self, id: u64) {
        self.cards.remove(&id);
    }

    /// The cards it keeps (a card on its way out too).
    pub fn ids(&self) -> Vec<u64> {
        self.cards.keys().copied().collect()
    }

    /// It goes.
    pub fn leave(&mut self, now: Instant) {
        self.shown.retarget(0.0, now);
    }

    /// It comes (back).
    pub fn come(&mut self, now: Instant) {
        self.shown.retarget(1.0, now);
    }

    /// No flight: it is where it was going.
    pub fn at_once(&mut self, now: Instant) {
        self.shown.set(self.shown.to, now);
    }

    /// How far it is in (0 away, 1 there).
    pub fn progress(&self, now: Instant) -> f64 {
        self.shown.value(now).clamp(0.0, 1.0)
    }

    /// Whether it is coming in or going.
    pub fn moving(&self, now: Instant) -> bool {
        !self.shown.done(now)
    }

    /// Whether it has gone.
    pub fn over(&self, now: Instant) -> bool {
        self.shown.to < 0.5 && self.shown.done(now)
    }

    /// Whether anything of it moves (the next frame draws again).
    pub fn animating(&self, now: Instant) -> bool {
        self.moving(now)
            || !self.scroll.done(now)
            || self.bare.is_some_and(|b| !b.done(now))
            || self.cards.values().any(|m| !m.along.done(now) || !m.across.done(now))
    }

    /// Where a card's label's top is along the column (the scroll not taken off).
    pub fn along(&self, id: u64, now: Instant) -> Option<f64> {
        self.cards.get(&id).map(|m| m.along.value(now))
    }

    /// How far a card is aside.
    pub fn across(&self, id: u64, now: Instant) -> f64 {
        self.cards.get(&id).map(|m| m.across.value(now)).unwrap_or(0.0)
    }

    /// A finger has the card `dx` px aside.
    pub fn aside(&mut self, id: u64, dx: f64, now: Instant) {
        if let Some(m) = self.cards.get_mut(&id) {
            m.across = Spring::at(dx, now, GLIDE);
        }
    }

    /// A card let go leaves to a side (`way`: 1 right, -1 left) of a panel `panel_w` wide.
    pub fn throw(&mut self, id: u64, way: f64, speed: f64, panel_w: f64, now: Instant) {
        if let Some(m) = self.cards.get_mut(&id) {
            let from = m.across.value(now);
            // out of sight, with room to spare: it passes the edge still fast
            let to = way * panel_w * 1.4;
            m.across = Spring::moving(from, speed, to, now, AWAY);
        }
    }

    /// A card comes back to its place (let go short, or its app did not go).
    pub fn back(&mut self, id: u64, now: Instant) {
        if let Some(m) = self.cards.get_mut(&id) {
            m.across = Spring::new(m.across.value(now), 0.0, now, GLIDE);
        }
    }

    /// How far the column is scrolled.
    pub fn scroll(&self, now: Instant) -> f64 {
        self.scroll.value(now)
    }

    /// A finger came down: the column stops where it is (returned).
    pub fn catch(&mut self, now: Instant) -> f64 {
        let at = self.scroll.value(now);
        self.scroll.set(at, now);
        at
    }

    /// How far the column still has to go to its rest.
    pub fn to_go(&self, now: Instant) -> f64 {
        (self.scroll.to - self.scroll.value(now)).abs()
    }

    /// A finger has the column at `raw` ([`soft`] past the ends).
    pub fn pull(&mut self, raw: f64) {
        self.scroll.set(soft(raw, self.spread.max()), Instant::now());
    }

    /// The finger let the column go at `speed` (px a second, further positive): on to its rest.
    pub fn let_go(&mut self, speed: f64, now: Instant) {
        let at = self.scroll.value(now);
        self.scroll = Spring::moving(at, speed, rest(&self.spread.rests, at, speed), now, REST);
    }

    /// How much the message that nothing is open shows.
    pub fn bare(&self, now: Instant) -> f64 {
        self.bare.map(|b| b.value(now).clamp(0.0, 1.0)).unwrap_or(0.0)
    }
}

/// The same for two stacked screens ([`order`]), with how many cells the column leaves free at
/// its start: an app alone on the lower screen has its card there (nothing crosses the hinge),
/// another app's on the upper one, or none when it is the only one.
pub fn stacked_order(recent: &[u64], upper: &[u64], lower: &[u64]) -> (Vec<u64>, usize) {
    if !upper.is_empty() || lower.is_empty() {
        return (order(recent, &[upper, lower].concat()), 0);
    }
    match recent.iter().find(|id| !lower.contains(id)) {
        Some(other) => (order(recent, &[&[*other], lower].concat()), 0),
        None => (order(recent, lower), 1),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn ms(t: Instant, n: u64) -> Instant {
        t + Duration::from_millis(n)
    }

    /// One screen side by side, the taskbar along its bottom taken off.
    fn one() -> Vec<Rect> {
        vec![Rect::new(0.0, 0.0, 538.0, 693.0)]
    }

    /// Two stacked ones, the taskbar down their right taken off (panel coordinates).
    fn stack() -> Vec<Rect> {
        vec![Rect::new(0.0, 0.0, 693.0, 538.0), Rect::new(0.0, 0.0, 693.0, 538.0)]
    }

    fn book(n: u64) -> Vec<Sized> {
        (1..=n).map(|i| (i, 538.0, 693.0)).collect()
    }

    fn wide(n: u64) -> Vec<Sized> {
        (1..=n).map(|i| (i, 693.0, 538.0)).collect()
    }

    #[test]
    fn on_one_screen_a_card_rests_in_the_middle_and_the_next_peeks_in() {
        let s = spread(&one(), &book(3), 0);
        assert_eq!(s.places.len(), 3);
        assert_eq!(s.rests.len(), 3);
        assert_eq!(s.rests[0], 0.0);
        for (k, p) in s.places.iter().enumerate() {
            let r = thumb(&one(), 0, p, p.at - s.rests[k], 0.0);
            // the card with its label in the middle of the area, and whole on it
            let middle = (r.y - LABEL + r.y + r.h) / 2.0;
            assert!((middle - 693.0 / 2.0).abs() < 1.0, "card {k}: {r:?}");
            assert!((r.x + r.w / 2.0 - 269.0).abs() < 0.5);
            assert!(r.w <= 538.0 * WIDTH_SHARE + 0.5);
        }
        // resting on the first, the second one's label shows below it
        assert!(s.places[1].at < 693.0 - LABEL, "{:?}", s.places[1]);
    }

    #[test]
    fn stacked_every_card_rests_whole_on_a_screen() {
        let areas = stack();
        for n in 1..=5 {
            let s = spread(&areas, &wide(n), 0);
            // two cards need no scrolling, each more one more step
            assert_eq!(s.rests.len(), (n as usize).saturating_sub(2) + 1, "{n} cards");
            for scroll in &s.rests {
                for p in &s.places {
                    let top = p.at - scroll;
                    let bottom = top + LABEL + p.h;
                    let across = top < 538.0 - 0.5 && bottom > 538.0 + 0.5;
                    assert!(!across, "a card across the hinge at {scroll}: {p:?}");
                }
            }
        }
    }

    #[test]
    fn stacked_a_card_scrolled_across_the_hinge_goes_on_from_screen_to_screen() {
        let areas = stack();
        let s = spread(&areas, &wide(2), 0);
        let p = &s.places[1];
        // half-way: what the upper screen misses the lower one shows
        let along = 400.0;
        let (up, low) = (thumb(&areas, 0, p, along, 0.0), thumb(&areas, 1, p, along, 0.0));
        assert!((up.y - low.y - 538.0).abs() < 1e-9);
        assert_eq!((up.x, up.w, up.h), (low.x, low.w, low.h));
    }

    #[test]
    fn an_app_alone_on_the_lower_screen_keeps_it() {
        let areas = stack();
        let s = spread(&areas, &wide(1), 1);
        assert_eq!(s.rests, vec![0.0]);
        let r = thumb(&areas, 1, &s.places[0], s.places[0].at, 0.0);
        assert!(r.y >= 0.0 && r.y + r.h <= 538.0, "{r:?}");
    }

    #[test]
    fn what_is_on_the_screens_comes_first() {
        // the window used last is on the other screen: this screen's own stays in its middle
        assert_eq!(order(&[4, 3, 2, 1], &[2]), vec![2, 4, 3, 1]);
        assert_eq!(order(&[4, 3, 2, 1], &[3, 1]), vec![3, 1, 4, 2]);
        assert_eq!(order(&[2, 1], &[]), vec![2, 1]);
        // one that is not there any more does not come back
        assert_eq!(order(&[2, 1], &[9, 1]), vec![1, 2]);
    }

    #[test]
    fn stacked_each_screen_s_app_has_its_card_there() {
        assert_eq!(stacked_order(&[4, 3, 2, 1], &[2], &[3]), (vec![2, 3, 4, 1], 0));
        // home above: the app below keeps the lower screen, the last one beside it goes above
        assert_eq!(stacked_order(&[3, 2, 1], &[], &[3]), (vec![2, 3, 1], 0));
        assert_eq!(stacked_order(&[3], &[], &[3]), (vec![3], 1));
        assert_eq!(stacked_order(&[3, 2], &[3], &[]), (vec![3, 2], 0));
        assert_eq!(stacked_order(&[3, 2], &[], &[]), (vec![3, 2], 0));
    }

    #[test]
    fn with_animations_off_it_is_there_at_once() {
        let t0 = Instant::now();
        let mut d = Deck::new(t0);
        d.at_once(t0);
        assert!(d.progress(t0) == 1.0 && !d.moving(t0));
        d.leave(t0);
        d.at_once(t0);
        assert!(d.over(t0));
    }

    #[test]
    fn let_go_the_column_rests_on_a_card() {
        let rests = [0.0, 500.0, 1000.0, 1500.0];
        assert_eq!(rest(&rests, 180.0, 0.0), 0.0);
        assert_eq!(rest(&rests, 320.0, 0.0), 500.0);
        // flicked, however short: the next one the way it went, and back
        assert_eq!(rest(&rests, 40.0, 700.0), 500.0);
        assert_eq!(rest(&rests, 460.0, -700.0), 0.0);
        // a hard one goes further, never past the ends
        assert_eq!(rest(&rests, 100.0, 6000.0), 1500.0);
        assert_eq!(rest(&rests, 1480.0, 900.0), 1500.0);
        assert_eq!(rest(&rests, 20.0, -900.0), 0.0);
        assert_eq!(rest(&[], 20.0, -900.0), 0.0);
    }

    #[test]
    fn past_its_ends_it_gives_a_little() {
        assert_eq!(soft(300.0, 1000.0), 300.0);
        assert!(soft(-100.0, 1000.0) < 0.0 && soft(-100.0, 1000.0) > -50.0);
        assert!(soft(1100.0, 1000.0) > 1000.0 && soft(1100.0, 1000.0) < 1050.0);
        for x in [-200.0, 0.0, 400.0, 1000.0, 1300.0] {
            assert!((raw(soft(x, 1000.0), 1000.0) - x).abs() < 1e-9, "{x}");
        }
    }

    #[test]
    fn a_finger_that_rolls_a_little_still_taps() {
        // on the phone, 2026-12-13: three taps on the background in a row moved a little more
        // than the slop and did nothing
        assert!(tapped(5.0, 900));
        assert!(tapped(18.0, 120));
        assert!(!tapped(18.0, 900));
        assert!(!tapped(60.0, 100));
    }

    #[test]
    fn the_background_closes_it_unless_the_column_scrolled() {
        assert!(background_closes(Drag::Pending, 0.0));
        // nothing to scroll (one card, none): a finger that drew a line still closes it
        assert!(background_closes(Drag::Scroll, 0.0));
        assert!(background_closes(Drag::Dismiss, 0.0));
        assert!(!background_closes(Drag::Scroll, 80.0));
    }

    #[test]
    fn along_the_column_scrolls_across_it_takes_the_card() {
        assert_eq!(classify(4.0, 5.0), Drag::Pending);
        assert_eq!(classify(4.0, 30.0), Drag::Scroll);
        assert_eq!(classify(-30.0, 8.0), Drag::Dismiss);
    }

    #[test]
    fn a_card_is_thrown_by_its_speed_or_its_way() {
        assert_eq!(thrown(120.0, 0.0, 420.0), Some(1.0));
        assert_eq!(thrown(-120.0, 0.0, 420.0), Some(-1.0));
        assert_eq!(thrown(30.0, 0.0, 420.0), None);
        // a short quick flick throws it
        assert_eq!(thrown(30.0, 900.0, 420.0), Some(1.0));
        assert_eq!(thrown(-30.0, -900.0, 420.0), Some(-1.0));
        // taken back: the finger turned round before it let go
        assert_eq!(thrown(150.0, -600.0, 420.0), None);
    }

    #[test]
    fn a_window_on_the_screen_shrinks_into_its_card_the_others_come_up_in_place() {
        let window = Rect::new(0.0, 0.0, 538.0, 693.0);
        let place = Rect::new(60.0, 100.0, 418.0, 538.0);
        assert_eq!(flight(Some(window), place, 0.0), (window, 1.0));
        assert_eq!(flight(Some(window), place, 1.0), (place, 1.0));
        let (r, a) = flight(None, place, 0.0);
        assert_eq!(a, 0.0);
        assert!((r.w - place.w * POP).abs() < 1e-9 && r.center() == place.center());
        let (r, a) = flight(None, place, 1.0);
        assert!(a == 1.0 && (r.w - place.w).abs() < 1e-9);
        // half-way it is half-way: no window jumps to its card
        let (r, _) = flight(Some(window), place, 0.5);
        assert!((r.w - 478.0).abs() < 1e-9);
    }

    #[test]
    fn it_comes_in_and_goes_the_same_way_without_a_jump() {
        let t0 = Instant::now();
        let mut d = Deck::new(t0);
        d.arrange(spread(&one(), &book(2), 0), t0);
        assert_eq!(d.progress(t0), 0.0);
        assert!(d.progress(ms(t0, 150)) > 0.7);
        assert!(d.progress(ms(t0, 400)) > 0.99 && !d.over(ms(t0, 400)));
        // left half-way in, it turns round where it is
        let before = d.progress(ms(t0, 80));
        d.leave(ms(t0, 80));
        assert!((d.progress(ms(t0, 80)) - before).abs() < 1e-9);
        assert!(!d.over(ms(t0, 90)));
        assert!(d.over(ms(t0, 900)));
        // and it can be called back
        d.come(ms(t0, 100));
        assert!(d.progress(ms(t0, 900)) > 0.99);
        assert!(!d.moving(ms(t0, 2500)), "at rest no frames are drawn");
    }

    #[test]
    fn a_card_thrown_away_goes_on_with_its_speed_and_the_others_close_up() {
        let t0 = Instant::now();
        let mut d = Deck::new(t0);
        let all = book(3);
        d.arrange(spread(&one(), &all, 0), t0);
        let t = ms(t0, 1000);
        let second = d.along(2, t).unwrap();
        d.aside(1, 60.0, t);
        assert_eq!(d.across(1, t), 60.0);
        d.throw(1, 1.0, 1500.0, 538.0, t);
        // it starts where the finger left it, on at its speed, never back
        assert!((d.across(1, t) - 60.0).abs() < 1e-9);
        let mut last = 60.0;
        for n in (0..300).step_by(11) {
            let x = d.across(1, ms(t, n));
            assert!(x >= last - 1e-9, "back at {n} ms: {x} after {last}");
            last = x;
        }
        assert!(d.across(1, ms(t, 300)) > 538.0, "off the screen");
        // the others glide up into its room
        d.arrange(spread(&one(), &all[1..], 0), t);
        assert!((d.along(2, t).unwrap() - second).abs() < 1e-9, "no hop");
        assert!((d.along(2, ms(t, 900)).unwrap() - d.spread().places[0].at).abs() < 0.5);
        // its app did not go: it comes back from where it is
        d.back(1, ms(t, 2500));
        d.arrange(spread(&one(), &all, 0), ms(t, 2500));
        assert!(d.across(1, ms(t, 2500)) > 500.0);
        assert!(d.across(1, ms(t, 3500)).abs() < 0.5);
    }

    #[test]
    fn the_column_goes_on_with_the_finger_s_speed() {
        let t0 = Instant::now();
        let mut d = Deck::new(t0);
        d.arrange(spread(&one(), &book(4), 0), t0);
        let t = ms(t0, 1000);
        d.pull(100.0);
        assert_eq!(d.scroll(t), 100.0);
        d.let_go(900.0, t);
        assert!((d.scroll(t) - 100.0).abs() < 1e-9);
        assert!(d.scroll(ms(t, 11)) > 107.0, "on at about its speed: {}", d.scroll(ms(t, 11)));
        let rest = d.spread().rests[1];
        assert!((d.scroll(ms(t, 1500)) - rest).abs() < 0.5);
        // caught on its way it stops under the finger
        let held = d.catch(ms(t, 60));
        assert!((d.scroll(ms(t, 500)) - held).abs() < 1e-9);
    }

    #[test]
    fn fewer_cards_bring_the_scroll_back_within_the_column() {
        let t0 = Instant::now();
        let mut d = Deck::new(t0);
        d.arrange(spread(&one(), &book(3), 0), t0);
        let end = d.spread().max();
        d.pull(end);
        d.arrange(spread(&one(), &book(2), 0), ms(t0, 100));
        let max = d.spread().max();
        assert!(max < end);
        assert!((d.scroll(ms(t0, 1500)) - max).abs() < 0.5);
    }

    #[test]
    fn nothing_open_says_so() {
        let t0 = Instant::now();
        let mut d = Deck::new(t0);
        d.arrange(spread(&one(), &[], 0), t0);
        // opened with nothing: there from the start (it comes in with everything else)
        assert_eq!(d.bare(t0), 1.0);
        // the last card closed: it comes up
        let mut d = Deck::new(t0);
        d.arrange(spread(&one(), &book(1), 0), t0);
        assert_eq!(d.bare(t0), 0.0);
        d.arrange(spread(&one(), &[], 0), ms(t0, 500));
        assert!(d.bare(ms(t0, 500)) < 0.01);
        assert!(d.bare(ms(t0, 1200)) > 0.99);
    }
}
