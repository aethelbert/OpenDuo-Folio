//! The back swipe as one sees it: a small tab in the theme ([`crate::material`]) that slides out of
//! the edge with the finger, turns the accent's colour once letting go goes back, and slips away
//! again (the owner, 2026-12-14, of the disc in a hollow square it replaces: "back swipe gesture
//! looks awful").
//!
//! - **It belongs to the edge**: it comes out of it, stops a little inside it ([`GAP`]) and gives
//!   on like rubber when the finger goes further ([`reach`]). Up and down it only leans after the
//!   finger ([`LEAN`]), so the thumb does not cover it.
//! - **Far enough** is felt and seen at once: the fill, a small swell on a spring, and a haptic. On
//!   the way back to the edge it turns plain again: then nothing is gone back to.
//! - **Let go** it returns into the edge on a spring, from where it is and as it is: nothing jumps
//!   or just vanishes.
//!
//! The first half is pure and tested, the second the live part.

use std::time::Instant;

use smithay::backend::renderer::gles::GlesRenderer;
use smithay::output::Output;

use crate::gesture::BACK_TRIGGER;
use crate::lineicons::Glyph;
use crate::look::{mix, on, CORNER};
use crate::material::Skin;
use crate::overview::Rect;
use crate::paint::{Item, Painter, Wanted};
use crate::render::Element;
use crate::spring::{Params, Spring};
use crate::state::DuoWc;

/// The tab.
pub const SIZE: (f64, f64) = (38.0, 56.0);
/// How far inside the edge it stops.
pub const GAP: f64 = 8.0;
/// The most it gives beyond that, however far the finger goes.
const GIVE: f64 = 14.0;
/// A swipe is one from about here on: the tab is still inside the edge then.
const FROM: f64 = 10.0;
/// How much of the finger's way up and down it follows.
const LEAN: f64 = 0.3;
/// The chevron.
const ICON: f64 = 24.0;
/// How much smaller it is until letting go goes back.
const WAITING: f64 = 0.92;
/// The turn to the accent, with a little swell.
const ARM: Params = Params { omega: 30.0, zeta: 0.6, px: 100.0 };
/// Back into the edge.
const LEAVE: Params = Params { omega: 24.0, zeta: 1.0, px: 1.0 };

/// How far out of the edge the tab's inner side is with the finger `travel` in: nothing at the
/// start, whole and [`GAP`] inside when letting go goes back, and a little on after that.
pub fn reach(travel: f64) -> f64 {
    let whole = GAP + SIZE.0;
    let way = (travel - FROM) / (BACK_TRIGGER - FROM);
    if way <= 0.0 {
        return 0.0;
    }
    if way < 1.0 {
        // close to the finger at first, slower as it arrives
        return whole * (1.0 - (1.0 - way).powf(1.5));
    }
    let on = travel - BACK_TRIGGER;
    whole + GIVE * on / (on + 90.0)
}

/// The tab reaching `reach` out of the edge, at `y` (its middle), `scale` of its size.
pub fn rect(reach: f64, left: bool, y: f64, scale: f64, panel: (f64, f64)) -> Rect {
    let (w, h) = SIZE;
    let half = h / 2.0 + GAP;
    let y = y.clamp(half.min(panel.1 / 2.0), (panel.1 - half).max(panel.1 / 2.0));
    let x = if left { reach - w } else { panel.0 - reach };
    let (sw, sh) = (w * scale, h * scale);
    Rect::new(x + (w - sw) / 2.0, y - sh / 2.0, sw, sh)
}

/// How much of the chevron shows with the tab `reach` out: none while there is hardly a tab.
pub fn chevron(reach: f64) -> f64 {
    ((reach - SIZE.0 * 0.45) / (SIZE.0 * 0.5)).clamp(0.0, 1.0)
}

/// The tab on a panel.
struct Tab {
    output: String,
    left: bool,
    /// Where the finger came in, and its height now.
    from: f64,
    y: f64,
    /// How far out it is with the finger on it.
    reach: f64,
    /// Letting go goes back.
    armed: bool,
    /// 0 plain, 1 the accent's.
    turn: Spring,
    /// Let go: its way back into the edge.
    leaving: Option<Spring>,
}

impl Tab {
    fn out(&self, now: Instant) -> f64 {
        self.leaving.map_or(self.reach, |l| l.value(now))
    }
}

/// The back swipe's tab, if there is one.
#[derive(Default)]
pub struct BackTab {
    tab: Option<Tab>,
}

impl BackTab {
    /// The finger is `travel` in from the edge of `output` at height `y`; `armed`: letting go goes
    /// back. Whether that just became so.
    pub fn follow(&mut self, output: &str, left: bool, y: f64, travel: f64, armed: bool) -> bool {
        let now = Instant::now();
        let same = |t: &Tab| t.output == output && t.left == left && t.leaving.is_none();
        if !self.tab.as_ref().is_some_and(same) {
            self.tab = Some(Tab {
                output: output.to_owned(),
                left,
                from: y,
                y,
                reach: 0.0,
                armed: false,
                turn: Spring::at(0.0, now, ARM),
                leaving: None,
            });
        }
        let Some(tab) = self.tab.as_mut() else {
            return false;
        };
        (tab.y, tab.reach) = (y, reach(travel));
        let turned = tab.armed != armed;
        if turned {
            tab.armed = armed;
            tab.turn.retarget(if armed { 1.0 } else { 0.0 }, now);
        }
        turned && armed
    }

    /// The finger is gone: it goes back into the edge.
    pub fn let_go(&mut self) {
        let now = Instant::now();
        if let Some(tab) = self.tab.as_mut().filter(|t| t.leaving.is_none()) {
            tab.leaving = Some(Spring::new(tab.reach, 0.0, now, LEAVE));
        }
    }

    /// Whether it moves by itself (the next frame draws again).
    pub fn animating(&mut self) -> bool {
        let now = Instant::now();
        if self.tab.as_ref().is_some_and(|t| t.leaving.is_some_and(|l| l.done(now))) {
            self.tab = None;
        }
        self.tab.as_ref().is_some_and(|t| t.leaving.is_some() || !t.turn.done(now))
    }

    /// Draw it in front of everything on `output`, `panel` logical px large.
    pub fn put_in_front(
        &self,
        painter: &mut Painter,
        renderer: &mut GlesRenderer,
        output: &Output,
        panel: Option<(f64, f64)>,
        elements: &mut Vec<Element>,
    ) {
        let (Some(tab), Some(panel)) = (self.tab.as_ref().filter(|t| t.output == output.name()), panel)
        else {
            return;
        };
        let (now, scale) = (Instant::now(), output.current_scale().fractional_scale());
        let out = tab.out(now);
        if out < 0.5 {
            return;
        }
        let turn = tab.turn.value(now);
        let share = turn.clamp(0.0, 1.0) as f32;
        let ui = crate::look::palette();
        let y = tab.from + (tab.y - tab.from) * LEAN;
        let r = rect(out, tab.left, y, WAITING + (1.0 - WAITING) * turn, panel);
        let fill = mix(ui.raised, ui.accent, share);
        let skin = if share > 0.5 { Skin::On } else { Skin::Button };
        let ground = [
            Item::Shadow { rect: r, radius: CORNER, soft: 14.0, alpha: 0.3 },
            Item::Box { rect: r, radius: CORNER, fill, alpha: 1.0, edge: None, skin },
        ];
        // the chevron in either colour, the one fading into the other
        let (cx, cy) = r.center();
        let at = Rect::new(cx - ICON / 2.0, cy - ICON / 2.0, ICON, ICON);
        let shows = chevron(out) as f32;
        let mut front = Vec::new();
        for (name, colour, alpha) in [("on", on(ui.accent), share), ("off", ui.text, 1.0 - share)] {
            let wanted = Wanted::new(ICON, scale);
            let key = wanted.key(Glyph::Back, colour);
            painter.make(wanted);
            if alpha * shows > 0.01 {
                let prefix = format!("back/{}/{name}", tab.output);
                let item = [Item::Image { rect: at, key }];
                front.extend(painter.elements_alpha(renderer, &prefix, &item, scale, None, alpha * shows));
            }
        }
        front.extend(painter.elements(renderer, &format!("back/{}", tab.output), &ground, scale, None));
        elements.splice(0..0, front);
    }
}

impl DuoWc {
    /// A side swipe's finger moved: the tab goes with it.
    pub fn back_tab_follow(&mut self, output: &str, left: bool, y: f64, travel: f64, armed: bool) {
        if self.backtab.follow(output, left, y, travel, armed) {
            self.feel("back");
        }
        self.queue_redraw_all();
    }

    /// ... and it lifted, or the touch was taken away.
    pub fn back_tab_let_go(&mut self) {
        self.backtab.let_go();
        self.queue_redraw_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PANEL: (f64, f64) = (538.0, 757.0);

    #[test]
    fn it_comes_out_of_the_edge_and_is_whole_when_letting_go_goes_back() {
        assert_eq!(reach(0.0), 0.0);
        assert_eq!(reach(FROM), 0.0, "still inside as the swipe is recognized");
        let hidden = rect(reach(FROM), true, 300.0, 1.0, PANEL);
        assert!(hidden.x + hidden.w <= 0.0);
        let whole = rect(reach(BACK_TRIGGER), true, 300.0, 1.0, PANEL);
        assert!((whole.x - GAP).abs() < 1e-9, "{whole:?}");
        let right = rect(reach(BACK_TRIGGER), false, 300.0, 1.0, PANEL);
        assert!((right.x + right.w - (PANEL.0 - GAP)).abs() < 1e-9, "{right:?}");
    }

    #[test]
    fn it_never_goes_back_while_the_finger_goes_on_and_gives_only_a_little() {
        let mut last = 0.0;
        for travel in (0..600).map(f64::from) {
            let r = reach(travel);
            assert!(r >= last && r - last < 2.5, "at {travel}: {last} then {r}");
            last = r;
        }
        assert!(last < GAP + SIZE.0 + GIVE);
    }

    #[test]
    fn it_stays_on_the_panel_up_and_down() {
        for y in [0.0, 5.0, 750.0, 757.0] {
            let r = rect(reach(200.0), true, y, 1.0, PANEL);
            assert!(r.y >= GAP - 1e-9 && r.y + r.h <= PANEL.1 - GAP + 1e-9, "{r:?}");
        }
    }

    #[test]
    fn the_chevron_waits_for_the_tab() {
        assert_eq!(chevron(reach(FROM + 2.0)), 0.0);
        assert_eq!(chevron(reach(BACK_TRIGGER)), 1.0);
    }

    #[test]
    fn far_enough_is_told_once_and_again_after_a_retreat() {
        let mut t = BackTab::default();
        assert!(!t.follow("DSI-1", true, 300.0, 30.0, false));
        assert!(t.follow("DSI-1", true, 300.0, 70.0, true));
        assert!(!t.follow("DSI-1", true, 300.0, 90.0, true));
        assert!(!t.follow("DSI-1", true, 300.0, 50.0, false));
        assert!(t.follow("DSI-1", true, 300.0, 80.0, true));
    }

    #[test]
    fn let_go_it_returns_from_where_it_is() {
        let mut t = BackTab::default();
        t.follow("DSI-1", true, 300.0, 70.0, true);
        let was = reach(70.0);
        t.let_go();
        let out = t.tab.as_ref().map(|t| t.out(Instant::now())).unwrap_or(0.0);
        assert!((out - was).abs() < 3.0, "{out} after {was}");
        assert!(t.animating());
        // a new swipe while it goes: a new tab
        assert!(!t.follow("DSI-1", true, 100.0, 20.0, false));
        assert!(t.tab.as_ref().is_some_and(|t| t.leaving.is_none() && t.from == 100.0));
    }
}
