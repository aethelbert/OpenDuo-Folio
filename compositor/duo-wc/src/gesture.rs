//! Edge swipes: a finger that goes down at the very edge of a panel and moves
//! inwards belongs to the compositor (and the shell it tells), not to the
//! window under it. The phone conventions:
//!
//! - **bottom edge, up**: the dock (short), home (long), the task overview
//!   (stop and hold); see [`SwipeKind`];
//! - **top edge, down**: the quick menu (the shell's), decided as soon as it
//!   is a swipe, so the menu follows at once;
//! - **left or right edge, inwards**: **back** (the focused app gets
//!   KEY_BACK, XF86Back), on the lift if it went far enough
//!   ([`BACK_TRIGGER`]); the compositor draws an arrow that follows the
//!   finger meanwhile.
//!
//! duo-wc is the only one that sees the raw touch, so it decides. A touch that
//! goes down in an armed edge zone is HELD (nothing reaches a client yet) until
//! it is clear what it is:
//!
//! - it travels [`swipe_min`] inwards, mostly straight (from the absolute
//!   bottom at an angle too, [`leans_in`]): a **swipe**. The
//!   compositor announces it (`edge_swipe` on the control socket's event
//!   stream) and the touch point is never delivered;
//! - it goes sideways, outwards, or lifts before that: **not a swipe**. The
//!   held down is delivered where it happened (and the finger's current place
//!   after it), so a tap or a drag that started at the edge still works, only
//!   later;
//! - at a SIDE edge, it stays held at most [`SIDE_HOLD_MAX_MS`]: the outer
//!   edges are where the hand holding the phone rests (and their outermost
//!   millimetres read as the edge itself), so a finger that rests there and
//!   only later creeps inwards is delivered, never a back.
//!
//! Which edges are armed is the caller's ([`Arms`]: the side edges follow
//! the `back_swipe` setting, both / outer / off). Once a bottom touch is a
//! swipe, the compositor keeps following it ([`Swipe`]) until it is clear
//! which of three it is:
//!
//! - the finger **stops and holds** ([`HOLD_MS`] without moving more than
//!   [`HOLD_SLOP`]) while still down: the task overview opens (the
//!   compositor's own, [`crate::overview`]);
//! - it **lifts** after a short travel (under [`LONG_SWIPE_SHARE`] of the
//!   panel's height): `short`, the shell shows the dock;
//! - it lifts after a longer one: `long`, home (the panel's windows go
//!   aside); on a panel that already shows home, the shell's app grid.
//!
//! Positions are in the global logical space, and edges are a panel's edges
//! as it reads (a rotated panel's "bottom" is the edge at the bottom of the
//! rotated picture). Pure: no Smithay types.

/// How deep the edge zone is, in logical px (at scale 2.5: 50 physical px,
/// ~3 mm on the ~400 ppi panels).
pub const EDGE_ZONE: f64 = 20.0;

/// How far inwards a swipe must travel, in logical px.
pub const SWIPE_MIN: f64 = 48.0;

/// The same for one from the absolute bottom (home, the carry, the drawer): about 3 mm, just more
/// than a tap may wander ([`crate::taskbar::TAP_SLOP`]), so what it takes follows the finger nearly
/// at once. It was [`SWIPE_MIN`]'s 8 mm until 2026-12-13 (the owner: "hard to initiate").
pub const HOME_SWIPE_MIN: f64 = 20.0;

/// How far a swipe from the absolute bottom may lean: this much in for each px along the edge
/// (53 degrees off straight in), since a thumb's swipe, the phone held in both hands, is an arc.
pub const HOME_SWIPE_LEAN: f64 = 0.75;

/// Whether a finger `inwards` from the absolute bottom and `along` it goes in rather than along.
pub fn leans_in(inwards: f64, along: f64) -> bool {
    inwards >= along * HOME_SWIPE_LEAN
}

/// How far sideways (across the swipe) a held touch may wander before it is
/// not a swipe, in logical px.
pub const SIDEWAYS_MAX: f64 = 32.0;

/// How far outwards (back towards the edge) it may go before it is not one.
pub const BACKWARDS_MAX: f64 = 12.0;

/// An edge of a panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Edge {
    /// The bottom edge; a swipe from it goes up.
    Bottom,
    /// The top edge; a swipe from it goes down (the quick menu).
    Top,
    /// The left edge; a swipe from it goes right (back).
    Left,
    /// The right edge; a swipe from it goes left (back).
    Right,
}

impl Edge {
    /// The name on the control socket.
    pub fn name(self) -> &'static str {
        match self {
            Edge::Bottom => "bottom",
            Edge::Top => "top",
            Edge::Left => "left",
            Edge::Right => "right",
        }
    }

    /// A left or right edge (back).
    pub fn is_side(self) -> bool {
        matches!(self, Edge::Left | Edge::Right)
    }
}

/// Which edges of a panel are armed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Arms {
    /// The bottom edge (dock, home, overview).
    pub bottom: bool,
    /// The top edge (the quick menu).
    pub top: bool,
    /// The left edge (back).
    pub left: bool,
    /// The right edge (back).
    pub right: bool,
}

impl Arms {
    /// Every edge.
    pub const ALL: Arms = Arms { bottom: true, top: true, left: true, right: true };
}

/// The edge of a panel turned `rotation` that is the device's bottom held
/// side by side (both panels upright, unturned): the owner's "absolute
/// bottom", where the handle and the home swipe are whichever way the phone
/// is held. Turned 270 degrees (stacked, the phone turned counter-clockwise)
/// it is the right edge; turned 90, the left; upside down, the top.
pub fn hardware_bottom(rotation: crate::rotation::Rotation) -> Edge {
    use crate::rotation::Rotation;
    match rotation {
        Rotation::R0 => Edge::Bottom,
        Rotation::R90 => Edge::Left,
        Rotation::R180 => Edge::Top,
        Rotation::R270 => Edge::Right,
    }
}

/// What each edge of a panel does: its role, named by the edge that does it
/// on an upright panel (Bottom: home, the carry, the overview, the app menu;
/// Top: the shade; Left, Right: back), or nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Roles {
    /// The bottom edge's role.
    pub bottom: Option<Edge>,
    /// The top edge's role.
    pub top: Option<Edge>,
    /// The left edge's role.
    pub left: Option<Edge>,
    /// The right edge's role.
    pub right: Option<Edge>,
}

impl Roles {
    /// The role of a swipe from `edge`.
    pub fn of(&self, edge: Edge) -> Option<Edge> {
        match edge {
            Edge::Bottom => self.bottom,
            Edge::Top => self.top,
            Edge::Left => self.left,
            Edge::Right => self.right,
        }
    }

    /// The edges a touch is held at (any with a role).
    pub fn arms(&self) -> Arms {
        Arms {
            bottom: self.bottom.is_some(),
            top: self.top.is_some(),
            left: self.left.is_some(),
            right: self.right.is_some(),
        }
    }
}

/// The roles of a panel's edges: home at `home` (the device's hardware bottom,
/// [`hardware_bottom`]; the panel's own bottom when that would be its top,
/// which keeps the shade), the shade at the top, back at the other sides
/// (`back_left`, `back_right`: the back-swipe setting), nothing at a bottom
/// that is not home. An edge facing the hinge (`facing`) starts nothing, back
/// included: back is only ever from the device's own edges (the owner,
/// 2026-12-12: "never from the join between screens").
pub fn roles(home: Edge, back_left: bool, back_right: bool, facing: Option<crate::split::Side>) -> Roles {
    use crate::split::Side;
    let home = if home == Edge::Top { Edge::Bottom } else { home };
    let faces = |e: Edge| {
        matches!(
            (e, facing),
            (Edge::Bottom, Some(Side::Bottom))
                | (Edge::Top, Some(Side::Top))
                | (Edge::Left, Some(Side::Left))
                | (Edge::Right, Some(Side::Right))
        )
    };
    let role = |e: Edge| -> Option<Edge> {
        let r = if e == home {
            Some(Edge::Bottom)
        } else {
            match e {
                Edge::Top => Some(Edge::Top),
                Edge::Bottom => None,
                Edge::Left => back_left.then_some(Edge::Left),
                Edge::Right => back_right.then_some(Edge::Right),
            }
        };
        r.filter(|_| !faces(e))
    };
    Roles {
        bottom: role(Edge::Bottom),
        top: role(Edge::Top),
        left: role(Edge::Left),
        right: role(Edge::Right),
    }
}

/// Over stacked panels the top or bottom edge that faces the hinge starts
/// nothing: the shade comes from the top of the device and the app menu (and
/// the carry, and the overview) from its bottom, never from the middle
/// (`facing`: which side of this panel faces the hinge; crate::snap::Hinge).
pub fn hinge_disarmed(arms: Arms, facing: Option<crate::split::Side>) -> Arms {
    use crate::split::Side;
    match facing {
        Some(Side::Bottom) => Arms { bottom: false, ..arms },
        Some(Side::Top) => Arms { top: false, ..arms },
        _ => arms,
    }
}

/// How far inwards a held touch must travel to be a swipe from `edge`
/// (logical px): the side edges decide sooner, so the back arrow shows up
/// under the finger.
pub fn swipe_min(edge: Edge) -> f64 {
    match edge {
        Edge::Left | Edge::Right => SIDE_SWIPE_MIN,
        Edge::Bottom => HOME_SWIPE_MIN,
        Edge::Top => SWIPE_MIN,
    }
}

/// How far a side swipe must have come when it lifts to be a back.
pub const BACK_TRIGGER: f64 = 64.0;

/// A side swipe that comes back this far from the furthest it got, cancels.
pub const BACK_RETREAT: f64 = 28.0;

/// The side edges' swipe threshold.
pub const SIDE_SWIPE_MIN: f64 = 28.0;

/// A touch held at a side edge is delivered after this long if it has not
/// become a swipe: a resting hand never turns into a back.
pub const SIDE_HOLD_MAX_MS: u64 = 350;

/// How far across a side swipe (up or down) may wander.
const SIDE_SIDEWAYS_MAX: f64 = 56.0;

/// A rectangle in logical px: where the panel is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Area {
    /// Left.
    pub x: f64,
    /// Top.
    pub y: f64,
    /// Width.
    pub w: f64,
    /// Height.
    pub h: f64,
}

/// Which armed edge a touch going down at `(x, y)` on `area` starts at, if any.
/// The bottom and the top win in the corners (the dock and the quick menu
/// are the more common), the sides take the rest of their strips.
pub fn edge_at(area: Area, x: f64, y: f64, arms: Arms) -> Option<Edge> {
    edge_at_zone(area, x, y, arms, EDGE_ZONE)
}

/// [`edge_at`] with the strip's depth (logical px; duo-wc.conf `edge_zone`).
pub fn edge_at_zone(area: Area, x: f64, y: f64, arms: Arms, zone: f64) -> Option<Edge> {
    let inside = x >= area.x && x < area.x + area.w && y >= area.y && y < area.y + area.h;
    if !inside {
        return None;
    }
    let from_bottom = area.y + area.h - y;
    let from_top = y - area.y;
    let from_left = x - area.x;
    let from_right = area.x + area.w - x;
    if arms.bottom && from_bottom <= zone {
        return Some(Edge::Bottom);
    }
    if arms.top && from_top <= zone {
        return Some(Edge::Top);
    }
    if arms.left && from_left <= zone {
        return Some(Edge::Left);
    }
    if arms.right && from_right <= zone {
        return Some(Edge::Right);
    }
    None
}

/// How far `at` is inwards from `start` for a swipe from `edge`, and how far
/// across.
pub fn travel_from(edge: Edge, start: (f64, f64), at: (f64, f64)) -> (f64, f64) {
    let (dx, dy) = (at.0 - start.0, at.1 - start.1);
    match edge {
        Edge::Bottom => (-dy, dx.abs()),
        Edge::Top => (dy, dx.abs()),
        Edge::Left => (dx, dy.abs()),
        Edge::Right => (-dx, dy.abs()),
    }
}

/// How long a swiping finger must stand still to open the overview.
pub const HOLD_MS: u64 = 600;
/// How long a swipe up from the bottom holds still before multitasking opens (sooner than a
/// held menu's [`HOLD_MS`]: the owner found 600 ms "ever so slightly too long").
pub const OVERVIEW_HOLD_MS: u64 = 450;

/// How far a standing finger may wander and still be holding, in logical px.
pub const HOLD_SLOP: f64 = 10.0;

/// A swipe that travelled less than this share of the panel's height when it
/// lifted is `short` (the dock); more is `long` (the app grid).
pub const LONG_SWIPE_SHARE: f64 = 0.22;

/// What a finished edge swipe was.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwipeKind {
    /// Lifted after a short travel: the dock.
    Short,
    /// Lifted after a long one: the app grid.
    Long,
    /// Stopped and held: the task overview.
    Hold,
    /// A long one that sent the panel's windows home.
    Home,
    /// From the top: the quick menu.
    Down,
    /// From a side: back.
    Back,
}

impl SwipeKind {
    /// The name on the event stream.
    pub fn name(self) -> &'static str {
        match self {
            SwipeKind::Short => "short",
            SwipeKind::Long => "long",
            SwipeKind::Hold => "hold",
            SwipeKind::Home => "home",
            SwipeKind::Down => "down",
            SwipeKind::Back => "back",
        }
    }
}

/// A touch that is a swipe from an edge, followed until it lifts or holds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Swipe {
    /// The edge it started at.
    pub edge: Edge,
    /// What it does (the edge that does it upright: [`Roles`]).
    pub role: Edge,
    /// Where it went down.
    pub start: (f64, f64),
    /// Where it is now.
    pub at: (f64, f64),
    /// Where it last stood still: a hold counts from when it got here.
    pub anchor: (f64, f64),
}

impl Swipe {
    /// A held touch that turned out to be a swipe, now at `at`.
    pub fn new(held: &Held, at: (f64, f64)) -> Self {
        Swipe { edge: held.edge, role: held.role, start: held.start, at, anchor: at }
    }

    /// The finger moved to `(x, y)`. True when it left its anchor (moved more
    /// than [`HOLD_SLOP`]): the hold starts counting again from here.
    pub fn moved(&mut self, x: f64, y: f64) -> bool {
        self.at = (x, y);
        let (ax, ay) = self.anchor;
        if (x - ax).hypot(y - ay) > HOLD_SLOP {
            self.anchor = (x, y);
            return true;
        }
        false
    }

    /// How far it has come inwards from the edge.
    pub fn travel(&self) -> f64 {
        travel_from(self.edge, self.start, self.at).0
    }

    /// A side swipe lifted now: a back if it came far enough and is not
    /// on its way back to the edge (`furthest` is the most it travelled).
    pub fn is_back(&self, furthest: f64) -> bool {
        let travel = self.travel();
        travel >= BACK_TRIGGER && travel > furthest - BACK_RETREAT
    }

    /// What it was, lifted now on a panel `panel_h` high.
    pub fn lifted(&self, panel_h: f64) -> SwipeKind {
        if self.travel() >= panel_h * LONG_SWIPE_SHARE {
            SwipeKind::Long
        } else {
            SwipeKind::Short
        }
    }
}

/// What a held touch turned out to be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// Not clear yet: keep holding.
    Holding,
    /// A swipe from the edge.
    Swipe,
    /// Not a swipe: deliver it after all.
    Release,
}

/// A touch held at an edge until it is clear what it is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Held {
    /// The edge it started at.
    pub edge: Edge,
    /// What a swipe from it does ([`Roles`]).
    pub role: Edge,
    /// Where it went down.
    pub start: (f64, f64),
}

impl Held {
    /// A touch down at `start` on `edge`, doing what that edge does upright.
    pub fn new(edge: Edge, start: (f64, f64)) -> Self {
        Held { edge, role: edge, start }
    }

    /// A touch down at `start` on `edge`, doing `role`'s.
    pub fn with_role(edge: Edge, role: Edge, start: (f64, f64)) -> Self {
        Held { edge, role, start }
    }

    /// The finger moved to `(x, y)`.
    pub fn moved(&self, x: f64, y: f64) -> Verdict {
        let (inwards, sideways) = travel_from(self.edge, self.start, (x, y));
        // how sure it must be: by what it does (home from a side edge is no back)
        let sideways_max = if self.role.is_side() { SIDE_SIDEWAYS_MAX } else { SIDEWAYS_MAX };
        if self.role == Edge::Bottom && inwards >= HOME_SWIPE_MIN && leans_in(inwards, sideways) {
            return Verdict::Swipe;
        }
        if sideways > sideways_max || inwards < -BACKWARDS_MAX {
            return Verdict::Release;
        }
        if inwards >= swipe_min(self.role) && inwards >= sideways * 1.5 {
            return Verdict::Swipe;
        }
        Verdict::Holding
    }

    /// Held this long (ms) without becoming a swipe: a side or the top edge
    /// lets go ([`SIDE_HOLD_MAX_MS`]; a long press on the status bar, a
    /// fullscreen window's top), the bottom keeps holding.
    pub fn expired(&self, held_ms: u64) -> bool {
        self.role != Edge::Bottom && held_ms >= SIDE_HOLD_MAX_MS
    }

    /// The finger lifted before anything was decided: it was a tap (or a
    /// short drag), deliver it.
    pub fn lifted(&self) -> Verdict {
        Verdict::Release
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PANEL: Area = Area { x: 564.0, y: 0.0, w: 538.0, h: 757.0 };

    const BOTTOM: Arms = Arms { bottom: true, top: false, left: false, right: false };

    #[test]
    fn the_hardware_bottom_follows_the_turn() {
        use crate::rotation::Rotation;
        assert_eq!(hardware_bottom(Rotation::R0), Edge::Bottom);
        assert_eq!(hardware_bottom(Rotation::R270), Edge::Right); // stacked as the owner holds it
        assert_eq!(hardware_bottom(Rotation::R90), Edge::Left);
        assert_eq!(hardware_bottom(Rotation::R180), Edge::Top);
    }

    #[test]
    fn stacked_home_is_the_right_edge_back_the_left_the_bottom_nothing() {
        use crate::split::Side;
        // the lower panel: its top faces the hinge
        let r = roles(Edge::Right, true, true, Some(Side::Top));
        assert_eq!(r.of(Edge::Right), Some(Edge::Bottom));
        assert_eq!(r.of(Edge::Left), Some(Edge::Left));
        assert_eq!(r.of(Edge::Bottom), None);
        assert_eq!(r.of(Edge::Top), None);
        // the upper panel: the shade from its top, home from its right too
        let r = roles(Edge::Right, true, true, Some(Side::Bottom));
        assert_eq!(
            (r.of(Edge::Top), r.of(Edge::Right), r.of(Edge::Bottom)),
            (Some(Edge::Top), Some(Edge::Bottom), None)
        );
    }

    #[test]
    fn side_by_side_home_is_the_bottom_and_back_the_outer_side() {
        use crate::split::Side;
        let left_panel = roles(Edge::Bottom, true, true, Some(Side::Right));
        assert_eq!(left_panel.of(Edge::Bottom), Some(Edge::Bottom));
        assert_eq!(left_panel.of(Edge::Left), Some(Edge::Left));
        assert_eq!(left_panel.of(Edge::Right), None); // faces the hinge
                                                      // the owner, 2026-12-12: "a swipe back should only happen on the absolute screen edges,
                                                      // never from the join between screens": back_swipe = both is the outer sides too
                                                      // upside down: home keeps the bottom, the shade its top
        let r = roles(Edge::Top, true, true, None);
        assert_eq!((r.of(Edge::Bottom), r.of(Edge::Top)), (Some(Edge::Bottom), Some(Edge::Top)));
    }

    #[test]
    fn a_home_swipe_from_a_side_edge_is_judged_as_a_bottom_one() {
        // from the right edge, inwards is leftwards; it keeps holding like a bottom swipe
        let held = Held::with_role(Edge::Right, Edge::Bottom, (750.0, 300.0));
        assert!(!held.expired(5000));
        assert_eq!(held.moved(750.0 - SWIPE_MIN - 1.0, 302.0), Verdict::Swipe);
        let swipe = Swipe::new(&held, (650.0, 300.0));
        assert_eq!((swipe.travel(), swipe.role), (100.0, Edge::Bottom));
    }

    #[test]
    fn over_stacked_panels_the_edges_at_the_hinge_start_nothing() {
        use crate::split::Side;
        let all = Arms::ALL;
        // the upper panel: its bottom edge is the hinge
        let upper = hinge_disarmed(all, Some(Side::Bottom));
        assert!(!upper.bottom && upper.top && upper.left && upper.right);
        // the lower panel: its top edge is the hinge
        let lower = hinge_disarmed(all, Some(Side::Top));
        assert!(lower.bottom && !lower.top && lower.left && lower.right);
        // side by side, or one panel: the top and bottom edges as before
        assert_eq!(hinge_disarmed(all, Some(Side::Left)), all);
        assert_eq!(hinge_disarmed(all, None), all);
    }

    #[test]
    fn only_the_bottom_strip_is_an_edge_when_only_it_is_armed() {
        assert_eq!(edge_at(PANEL, 800.0, 750.0, BOTTOM), Some(Edge::Bottom));
        assert_eq!(edge_at(PANEL, 800.0, 757.0 - EDGE_ZONE, BOTTOM), Some(Edge::Bottom));
        assert_eq!(edge_at(PANEL, 800.0, 757.0 - EDGE_ZONE - 1.0, BOTTOM), None);
        assert_eq!(edge_at(PANEL, 800.0, 10.0, BOTTOM), None);
        // On the other panel's x: not this panel.
        assert_eq!(edge_at(PANEL, 100.0, 750.0, BOTTOM), None);
    }

    #[test]
    fn every_edge_when_all_are_armed_the_bottom_and_top_win_the_corners() {
        assert_eq!(edge_at(PANEL, 800.0, 5.0, Arms::ALL), Some(Edge::Top));
        assert_eq!(edge_at(PANEL, 566.0, 300.0, Arms::ALL), Some(Edge::Left));
        assert_eq!(edge_at(PANEL, 1100.0, 300.0, Arms::ALL), Some(Edge::Right));
        assert_eq!(edge_at(PANEL, 566.0, 750.0, Arms::ALL), Some(Edge::Bottom));
        assert_eq!(edge_at(PANEL, 1100.0, 3.0, Arms::ALL), Some(Edge::Top));
        assert_eq!(edge_at(PANEL, 800.0, 300.0, Arms::ALL), None);
        // Only the outer (right) side armed.
        let outer = Arms { right: true, ..Arms::ALL };
        let outer = Arms { left: false, ..outer };
        assert_eq!(edge_at(PANEL, 566.0, 300.0, outer), None);
        assert_eq!(edge_at_zone(PANEL, 600.0, 300.0, Arms::ALL, 40.0), Some(Edge::Left));
    }

    #[test]
    fn a_swipe_down_from_the_top_and_in_from_the_sides() {
        let top = Held::new(Edge::Top, (800.0, 4.0));
        assert_eq!(top.moved(800.0, 30.0), Verdict::Holding);
        assert_eq!(top.moved(805.0, 60.0), Verdict::Swipe);
        assert_eq!(top.moved(800.0, -20.0), Verdict::Release);
        let left = Held::new(Edge::Left, (566.0, 300.0));
        assert_eq!(left.moved(566.0 + SIDE_SWIPE_MIN, 310.0), Verdict::Swipe);
        assert_eq!(left.moved(580.0, 300.0 + SIDE_SIDEWAYS_MAX + 1.0), Verdict::Release);
        let right = Held::new(Edge::Right, (1100.0, 300.0));
        assert_eq!(right.moved(1100.0 - SIDE_SWIPE_MIN, 290.0), Verdict::Swipe);
        assert_eq!(right.moved(1110.0 + BACKWARDS_MAX, 300.0), Verdict::Release);
    }

    #[test]
    fn a_resting_thumb_at_a_side_is_let_go() {
        let left = Held::new(Edge::Left, (566.0, 300.0));
        assert!(!left.expired(SIDE_HOLD_MAX_MS - 1));
        assert!(left.expired(SIDE_HOLD_MAX_MS));
        // The bottom keeps holding (a slow swipe up is still a swipe), the
        // top does not.
        assert!(!Held::new(Edge::Bottom, (800.0, 750.0)).expired(5000));
        assert!(Held::new(Edge::Top, (800.0, 5.0)).expired(SIDE_HOLD_MAX_MS));
    }

    #[test]
    fn a_back_needs_the_distance_and_no_retreat() {
        let held = Held::new(Edge::Left, (566.0, 300.0));
        let mut swipe = Swipe::new(&held, (600.0, 300.0));
        assert!(!swipe.is_back(34.0));
        swipe.moved(566.0 + BACK_TRIGGER + 10.0, 300.0);
        assert!(swipe.is_back(BACK_TRIGGER + 10.0));
        // Went further, then came most of the way back: cancelled.
        assert!(!swipe.is_back(BACK_TRIGGER + 10.0 + BACK_RETREAT + 1.0));
        let right = Held::new(Edge::Right, (1100.0, 300.0));
        let mut r = Swipe::new(&right, (1060.0, 300.0));
        r.moved(1100.0 - BACK_TRIGGER, 300.0);
        assert!(r.is_back(BACK_TRIGGER));
        assert_eq!(Edge::Right.name(), "right");
    }

    #[test]
    fn straight_up_is_a_swipe() {
        let held = Held::new(Edge::Bottom, (800.0, 750.0));
        assert_eq!(held.moved(801.0, 740.0), Verdict::Holding);
        assert_eq!(held.moved(805.0, 750.0 - SWIPE_MIN), Verdict::Swipe);
        assert_eq!(held.moved(790.0, 600.0), Verdict::Swipe);
    }

    #[test]
    fn sideways_or_down_is_not() {
        let held = Held::new(Edge::Bottom, (800.0, 750.0));
        assert_eq!(held.moved(800.0 + SIDEWAYS_MAX + 1.0, 745.0), Verdict::Release);
        assert_eq!(held.moved(800.0, 750.0 + BACKWARDS_MAX + 1.0), Verdict::Release);
        // Not far enough up yet for how far it went sideways.
        assert_eq!(held.moved(831.0, 735.0), Verdict::Holding);
    }

    #[test]
    fn a_thumb_s_swipe_in_starts_soon_and_at_an_angle() {
        // the owner, 2026-12-13: "hard to initiate, and doesn't work properly in dual screen
        // portrait". From the right edge, as a thumb moves: in and up at once.
        let held = Held::with_role(Edge::Right, Edge::Bottom, (750.0, 300.0));
        assert_eq!(held.moved(750.0 - HOME_SWIPE_MIN, 300.0), Verdict::Swipe);
        assert_eq!(held.moved(720.0, 270.0), Verdict::Swipe);
        assert_eq!(held.moved(710.0, 250.0), Verdict::Swipe, "50 px along, 40 in");
        // mostly along the edge is still no swipe
        assert_eq!(held.moved(735.0, 340.0), Verdict::Release);
        // the shade's and the back swipe are as they were
        assert_eq!(Held::new(Edge::Top, (800.0, 4.0)).moved(800.0, 4.0 + HOME_SWIPE_MIN), Verdict::Holding);
    }

    #[test]
    fn a_swipe_holds_while_it_stands_still() {
        let held = Held::new(Edge::Bottom, (800.0, 750.0));
        let mut swipe = Swipe::new(&held, (800.0, 690.0));
        // Jitter within the slop keeps the anchor.
        assert!(!swipe.moved(803.0, 686.0));
        assert!(!swipe.moved(797.0, 694.0));
        // Moving on restarts the hold from the new place.
        assert!(swipe.moved(800.0, 600.0));
        assert_eq!(swipe.anchor, (800.0, 600.0));
        assert!(!swipe.moved(801.0, 605.0));
    }

    #[test]
    fn short_and_long_swipes() {
        let held = Held::new(Edge::Bottom, (800.0, 750.0));
        let mut swipe = Swipe::new(&held, (800.0, 700.0));
        assert_eq!(swipe.lifted(757.0), SwipeKind::Short);
        swipe.moved(800.0, 750.0 - 757.0 * LONG_SWIPE_SHARE - 1.0);
        assert_eq!(swipe.lifted(757.0), SwipeKind::Long);
        swipe.moved(800.0, 300.0);
        assert_eq!(swipe.travel(), 450.0);
        assert_eq!(swipe.lifted(757.0), SwipeKind::Long);
        assert_eq!(SwipeKind::Hold.name(), "hold");
    }

    #[test]
    fn a_tap_is_released() {
        let held = Held::new(Edge::Bottom, (800.0, 750.0));
        assert_eq!(held.lifted(), Verdict::Release);
    }

    #[test]
    fn multitasking_comes_a_little_sooner_than_a_held_menu() {
        // the owner: the swipe and hold took "ever so slightly too long"
        const { assert!(OVERVIEW_HOLD_MS < HOLD_MS && OVERVIEW_HOLD_MS >= 350) };
    }
}
