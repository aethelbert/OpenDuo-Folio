//! The device's absolute bottom, its hardware bottom ([`absolute_bottom`]: its bottom held side
//! by side), whichever way the phone is held: along the bottom of both panels side by side, down
//! their right edge stacked as the owner holds it. Folio's taskbar runs along it (crate::taskbar,
//! which took the handle's place on 2026-12-12), the home swipe starts there (crate::input's
//! edge roles) and the app drawer comes in from it and goes back towards it (crate::dockstate);
//! held stacked or one screen sideways the swipe there always brings the drawer, never back
//! (the owner, 2026-11-21).
//!
//! The windows keep clear of its strip ([`room_for`], [`DuoWc::handle_room`]), as KDE's panel
//! keeps a maximized window clear of it.

use crate::gesture::Edge;
use crate::overview::Rect;

/// Whether another of `others` lies right across `edge` of `r` (that edge
/// faces the hinge, not the device's outside).
pub fn faces_hinge(r: Rect, edge: Edge, others: &[Rect]) -> bool {
    const NEAR: f64 = 40.0;
    others.iter().any(|o| {
        let overlap_x = o.x < r.x + r.w - 1.0 && o.x + o.w > r.x + 1.0;
        let overlap_y = o.y < r.y + r.h - 1.0 && o.y + o.h > r.y + 1.0;
        *o != r
            && match edge {
                Edge::Bottom => overlap_x && (o.y - (r.y + r.h)).abs() < NEAR,
                Edge::Top => overlap_x && (r.y - (o.y + o.h)).abs() < NEAR,
                Edge::Right => overlap_y && (o.x - (r.x + r.w)).abs() < NEAR,
                Edge::Left => overlap_y && (r.x - (o.x + o.w)).abs() < NEAR,
            }
    })
}

/// The absolute bottom of a panel turned `rotation`: the phone's hardware
/// bottom (stacked as the owner holds it, the right; one screen sideways, a
/// side; upright the bottom, upside down its own bottom too: the top keeps
/// the shade).
pub fn absolute_bottom(rotation: crate::rotation::Rotation) -> Edge {
    match crate::gesture::hardware_bottom(rotation) {
        Edge::Top => Edge::Bottom,
        e => e,
    }
}

/// Whether the swipe from the absolute bottom of the panel at `r` always
/// opens the app drawer, over an app too: held stacked or one screen sideways
/// (the panel wider than tall: its absolute bottom is a side), "it should
/// always show the app drawer"; upright, over an app it carries the app
/// (home, the other screen) as before. Held still, both open the overview.
pub fn bottom_opens_drawer(r: Rect) -> bool {
    r.w > r.h
}

/// The strip kept clear for the taskbar along `edge` (the absolute bottom) of
/// the panel at `r`, with the other lit panels at `others`: the taskbar's
/// `depth` beside a window, none where that edge faces the hinge.
pub fn room_for(r: Rect, edge: Edge, others: &[Rect], depth: f64) -> f64 {
    if faces_hinge(r, edge, others) {
        0.0
    } else {
        depth
    }
}

/// A window area `zone` ((x, y, w, h), output-local) of an output of `size`
/// kept clear of a `room` px strip along its `edge`.
pub fn clear_of(zone: (i32, i32, i32, i32), size: (i32, i32), edge: Edge, room: i32) -> (i32, i32, i32, i32) {
    let (mut x, mut y, mut w, mut h) = zone;
    match edge {
        Edge::Bottom => h = h.min(size.1 - room - y).max(0),
        Edge::Right => w = w.min(size.0 - room - x).max(0),
        Edge::Top => {
            if y < room {
                h = (h - (room - y)).max(0);
                y = room;
            }
        }
        Edge::Left => {
            if x < room {
                w = (w - (room - x)).max(0);
                x = room;
            }
        }
    }
    (x, y, w, h)
}

impl crate::state::DuoWc {
    /// The edge of `output` at its absolute bottom ([`absolute_bottom`]): where
    /// the handle is, the home swipe starts and the app drawer comes in from (a
    /// panel's own bottom on an external display).
    pub fn home_edge(&self, output: &str) -> Edge {
        if !output.starts_with("DSI") {
            return Edge::Bottom;
        }
        let rotation = self
            .output_by_name(output)
            .map(|o| crate::rotation::Rotation::from_transform(o.current_transform()))
            .unwrap_or_default();
        absolute_bottom(rotation)
    }

    /// The other lit panels' places, and `output`'s.
    fn handle_rects(&self, output: &str) -> (Option<Rect>, Vec<Rect>) {
        let mut mine = None;
        let mut all = Vec::new();
        for o in self
            .outputs
            .iter()
            .filter(|o| o.name().starts_with("DSI") && self.is_lit(&o.name()) && self.pose.in_use(&o.name()))
        {
            let Some(g) = self.space.output_geometry(o) else {
                continue;
            };
            let r = Rect::new(g.loc.x as f64, g.loc.y as f64, g.size.w as f64, g.size.h as f64);
            if o.name() == output {
                mine = Some(r);
            }
            all.push(r);
        }
        (mine, all)
    }

    /// Once per turn of the event loop: the strips kept clear for the taskbar
    /// ([`room_for`]) while Folio is the shell (not on a panel while its
    /// keyboard is up there); the windows placed again when they change.
    pub fn handle_update(&mut self) {
        let names: Vec<String> =
            self.outputs.iter().map(|o| o.name()).filter(|n| n.starts_with("DSI")).collect();
        let depth = self.taskbar_window_depth();
        let rooms: Vec<(String, i32)> = names
            .iter()
            .filter_map(|n| {
                let (mine, all) = self.handle_rects(n);
                let edge = self.home_edge(n);
                let wanted = self.taskbar_room(n);
                let room = mine.filter(|_| wanted).map(|r| room_for(r, edge, &all, depth)).unwrap_or(0.0);
                (room > 0.0).then(|| (n.clone(), room.round() as i32))
            })
            .collect();
        if rooms != self.handle_rooms {
            self.handle_rooms = rooms;
            self.place_all();
        }
    }

    /// Whether the swipe from `output`'s absolute bottom always opens the drawer
    /// ([`bottom_opens_drawer`]).
    pub fn bottom_swipe_opens_drawer(&self, output: &str) -> bool {
        self.handle_rects(output).0.is_some_and(bottom_opens_drawer)
    }

    /// The strip kept clear for the taskbar along the absolute bottom of
    /// `output` (logical px; 0: none), by the windows; what is drawn there may be deeper
    /// ([`crate::thinbar`]).
    pub fn handle_room(&self, output: &str) -> i32 {
        self.handle_rooms.iter().find(|(o, _)| o == output).map(|(_, r)| *r).unwrap_or(0)
    }

    /// Whether Folio is the shell (its layer surfaces are there).
    pub fn folio_shell(&self) -> bool {
        self.outputs.iter().any(|o| {
            smithay::desktop::layer_map_for_output(o)
                .layers()
                .any(|l| l.namespace().starts_with("duo-folio-"))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_drawer_and_its_swipe_are_at_the_absolute_bottom() {
        use crate::rotation::Rotation;
        // the phone's hardware bottom, whichever way it is held: stacked as the owner holds it
        // (turned 270) and one screen sideways, a side
        assert_eq!(absolute_bottom(Rotation::R270), Edge::Right);
        assert_eq!(absolute_bottom(Rotation::R90), Edge::Left);
        // upright the bottom (upside down too: the top keeps the shade)
        assert_eq!(absolute_bottom(Rotation::R0), Edge::Bottom);
        assert_eq!(absolute_bottom(Rotation::R180), Edge::Bottom);
    }

    #[test]
    fn held_sideways_the_bottom_swipe_always_opens_the_drawer() {
        // stacked or one screen held sideways: the drawer, over an app too
        assert!(bottom_opens_drawer(Rect::new(0.0, 538.0, 757.0, 538.0)));
        // upright (side by side, one screen): the swipe over an app carries it, as before
        assert!(!bottom_opens_drawer(Rect::new(0.0, 0.0, 538.0, 757.0)));
    }

    #[test]
    fn the_windows_keep_clear_of_the_taskbar_on_its_edge() {
        let bar = crate::taskbar::THICK;
        let upper = Rect::new(0.0, 0.0, 757.0, 538.0);
        let lower = Rect::new(0.0, 538.0, 757.0, 538.0);
        // stacked: the absolute bottom is each panel's right side, kept clear on both
        assert_eq!(room_for(lower, Edge::Right, &[upper, lower], bar), bar);
        assert_eq!(room_for(upper, Edge::Right, &[upper, lower], bar), bar);
        // a bottom that faces the hinge has none
        assert_eq!(room_for(upper, Edge::Bottom, &[upper, lower], bar), 0.0);
        // side by side, one screen: at the bottom
        let left = Rect::new(0.0, 0.0, 538.0, 757.0);
        let right = Rect::new(538.0, 0.0, 538.0, 757.0);
        assert_eq!(room_for(left, Edge::Bottom, &[left, right], bar), bar);
        assert_eq!(room_for(right, Edge::Bottom, &[left, right], bar), bar);
        // the strip off the window's area on that edge
        let zone = (0, 0, 757, 538);
        assert_eq!(clear_of(zone, (757, 538), Edge::Right, 40), (0, 0, 717, 538));
        assert_eq!(clear_of(zone, (757, 538), Edge::Left, 40), (40, 0, 717, 538));
        assert_eq!(clear_of(zone, (757, 538), Edge::Bottom, 40), (0, 0, 757, 498));
        assert_eq!(clear_of((0, 48, 538, 709), (538, 757), Edge::Bottom, 40), (0, 48, 538, 669));
    }
}
