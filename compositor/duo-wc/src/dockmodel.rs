//! Folio's dock: which icons it shows and where (pure).
//!
//! The dock is one strip along the device's hardware bottom ([`crate::handle::home_edge`]):
//! stacked as the owner holds the phone, down the right edge of both panels; side by side,
//! along the bottom. Over two panels it is centred on the hinge and an icon never sits under
//! it: the first half of the icons end at the first panel's hinge side, the rest start at the
//! second's, as if the screen went on under the hinge. With one panel in use it is centred on
//! that panel's edge. In reading order: the pinned apps, a divider, the open apps (most recent
//! first, those already pinned not again), the drawer button last. When they do not all fit,
//! the oldest open apps go first; pinned apps and the drawer button always show.

use crate::gesture::Edge;
use crate::overview::Rect;

/// A panel as the dock sees it (global logical px).
#[derive(Debug, Clone, PartialEq)]
pub struct Panel {
    /// Its output.
    pub name: String,
    /// Where it is.
    pub rect: Rect,
    /// Its edge at the device's hardware bottom.
    pub edge: Edge,
}

/// One place in the dock.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Slot {
    /// An app: `open` with a window, `pinned` by the owner.
    App {
        /// Its desktop ID (or an open window's app_id when no app matched).
        id: String,
        /// It has a window.
        open: bool,
        /// Pinned.
        pinned: bool,
    },
    /// Between the pinned and the other open apps.
    Divider,
    /// The app drawer's button.
    Drawer,
}

/// The strip's depth (logical px).
pub const THICK: f64 = 60.0;
/// The strip's distance from the edge (the handle's strip stays clear).
pub const FROM_EDGE: f64 = 22.0;
/// An icon's place along the strip.
pub const PITCH: f64 = 52.0;
/// The divider's place along the strip.
pub const DIVIDER: f64 = 14.0;
/// The strip's padding at its ends.
pub const PAD: f64 = 10.0;
/// Room kept free at a panel's outer end.
const END: f64 = 24.0;
/// Room kept free on each side of the hinge.
const HINGE: f64 = 6.0;

/// The dock's slots: pinned (installed only), the divider, the open apps not pinned (most
/// recent first, once each), the drawer; at most `room` places (the oldest open apps go).
pub fn items(pinned: &[String], open: &[String], installed: &dyn Fn(&str) -> bool, room: usize) -> Vec<Slot> {
    let mut pins: Vec<&String> = Vec::new();
    for id in pinned {
        if installed(id) && !pins.contains(&id) {
            pins.push(id);
        }
    }
    let mut others: Vec<&String> = Vec::new();
    for id in open {
        if !pins.contains(&id) && !others.contains(&id) {
            others.push(id);
        }
    }
    let room = room.max(1);
    let pin_take = pins.len().min(room - 1);
    let budget = room - 1 - pin_take;
    // the divider takes a place of its own
    let open_take = if others.is_empty() || budget < 2 { 0 } else { others.len().min(budget - 1) };
    let mut out: Vec<Slot> = pins[..pin_take]
        .iter()
        .map(|id| Slot::App { id: (*id).clone(), open: open.contains(id), pinned: true })
        .collect();
    if open_take > 0 {
        out.push(Slot::Divider);
        out.extend(others[..open_take].iter().map(|id| Slot::App {
            id: (*id).clone(),
            open: true,
            pinned: false,
        }));
    }
    out.push(Slot::Drawer);
    out
}

/// A slot's length along the strip.
fn length(slot: &Slot) -> f64 {
    if *slot == Slot::Divider {
        DIVIDER
    } else {
        PITCH
    }
}

/// A panel's edge as a span along the strip's direction (global px).
fn extent(p: &Panel) -> (f64, f64) {
    if p.edge.is_side() {
        (p.rect.y, p.rect.y + p.rect.h)
    } else {
        (p.rect.x, p.rect.x + p.rect.w)
    }
}

/// The panels the strip runs along: two whose edges are in one line across the hinge (in
/// reading order), else the first one.
fn line(panels: &[Panel]) -> Vec<&Panel> {
    if let [a, b] = panels {
        let across = if a.edge.is_side() {
            (a.rect.x - b.rect.x).abs() < 1.0 && (a.rect.y - b.rect.y).abs() > 1.0
        } else {
            (a.rect.y - b.rect.y).abs() < 1.0 && (a.rect.x - b.rect.x).abs() > 1.0
        };
        if a.edge == b.edge && across {
            return if extent(a).0 <= extent(b).0 { vec![a, b] } else { vec![b, a] };
        }
    }
    panels.iter().take(1).collect()
}

/// The output-local rectangle of the strip's span `from..from + len` (global, along) on `p`.
fn local(p: &Panel, from: f64, len: f64) -> Rect {
    let r = p.rect;
    match p.edge {
        Edge::Bottom => Rect::new(from - r.x, r.h - FROM_EDGE - THICK, len, THICK),
        Edge::Top => Rect::new(from - r.x, FROM_EDGE, len, THICK),
        Edge::Right => Rect::new(r.w - FROM_EDGE - THICK, from - r.y, THICK, len),
        Edge::Left => Rect::new(FROM_EDGE, from - r.y, THICK, len),
    }
}

/// Where the slots go along the strip: (index, panel, from, length) and the background
/// pieces (panel, from, length), in global px along the edge.
type Spans<'a> = (Vec<(usize, &'a Panel, f64, f64)>, Vec<(&'a Panel, f64, f64)>);

fn spans<'a>(panels: &'a [Panel], slots: &[Slot]) -> Spans<'a> {
    let line = line(panels);
    let mut placed = Vec::new();
    let mut pieces = Vec::new();
    match line.as_slice() {
        [first, second] => {
            // the first half (by count) ends at the first panel's hinge side
            let k = slots.len().div_ceil(2);
            let ahead: f64 = slots[..k].iter().map(length).sum();
            let hinge = extent(first).1;
            let mut at = hinge - HINGE - ahead;
            if k > 0 {
                pieces.push((*first, at - PAD, hinge - (at - PAD)));
            }
            for (i, slot) in slots[..k].iter().enumerate() {
                placed.push((i, *first, at, length(slot)));
                at += length(slot);
            }
            let start = extent(second).0;
            let mut at = start + HINGE;
            for (i, slot) in slots.iter().enumerate().skip(k) {
                placed.push((i, *second, at, length(slot)));
                at += length(slot);
            }
            if k < slots.len() {
                pieces.push((*second, start, at + PAD - start));
            }
        }
        [only] => {
            let total: f64 = slots.iter().map(length).sum();
            let (lo, hi) = extent(only);
            let mut at = (lo + hi) / 2.0 - total / 2.0;
            pieces.push((*only, at - PAD, total + 2.0 * PAD));
            for (i, slot) in slots.iter().enumerate() {
                placed.push((i, *only, at, length(slot)));
                at += length(slot);
            }
        }
        _ => {}
    }
    (placed, pieces)
}

/// How many slots fit along the panels' edges.
pub fn room(panels: &[Panel], gap: f64) -> usize {
    let _ = gap; // the icons stop short of the hinge on each side: its width takes none of them
    let fits = |len: f64| ((len.max(0.0)) / PITCH).floor() as usize;
    match line(panels).as_slice() {
        [a, b] => [a, b].iter().map(|p| fits(extent(p).1 - extent(p).0 - END - HINGE - PAD)).sum(),
        [only] => fits(extent(only).1 - extent(only).0 - 2.0 * (END + PAD)),
        _ => 0,
    }
}

/// Where each slot goes: (its index, the output, its output-local rectangle).
pub fn place(panels: &[Panel], gap: f64, slots: &[Slot]) -> Vec<(usize, String, Rect)> {
    let _ = gap;
    spans(panels, slots)
        .0
        .into_iter()
        .map(|(i, p, from, len)| (i, p.name.clone(), local(p, from, len)))
        .collect()
}

/// The strip's background, a piece per output (output-local).
pub fn strip(panels: &[Panel], gap: f64, slots: &[Slot]) -> Vec<(String, Rect)> {
    let _ = gap;
    spans(panels, slots).1.into_iter().map(|(p, from, len)| (p.name.clone(), local(p, from, len))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(id: &str, open: bool, pinned: bool) -> Slot {
        Slot::App { id: id.into(), open, pinned }
    }

    fn ids(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    fn panel(name: &str, x: f64, y: f64, w: f64, h: f64, edge: Edge) -> Panel {
        Panel { name: name.into(), rect: Rect::new(x, y, w, h), edge }
    }

    fn all(_: &str) -> bool {
        true
    }

    #[test]
    fn pinned_divider_open_then_drawer() {
        let s = items(&ids(&["a", "b"]), &ids(&["c", "d"]), &all, 20);
        assert_eq!(
            s,
            vec![
                app("a", false, true),
                app("b", false, true),
                Slot::Divider,
                app("c", true, false),
                app("d", true, false),
                Slot::Drawer
            ]
        );
        // nothing open: no divider
        assert_eq!(items(&ids(&["a"]), &[], &all, 20), vec![app("a", false, true), Slot::Drawer]);
    }

    #[test]
    fn open_already_pinned_is_not_twice() {
        let s = items(&ids(&["a"]), &ids(&["a", "c", "c"]), &all, 20);
        assert_eq!(s, vec![app("a", true, true), Slot::Divider, app("c", true, false), Slot::Drawer]);
        // only pinned apps are open: no divider
        assert_eq!(items(&ids(&["a"]), &ids(&["a"]), &all, 20), vec![app("a", true, true), Slot::Drawer]);
    }

    #[test]
    fn full_dock_drops_the_oldest_open() {
        // room 5: a, divider, c, d, drawer (e, the oldest, goes)
        let s = items(&ids(&["a"]), &ids(&["c", "d", "e"]), &all, 5);
        assert_eq!(
            s,
            vec![
                app("a", false, true),
                Slot::Divider,
                app("c", true, false),
                app("d", true, false),
                Slot::Drawer
            ]
        );
        // room for the pinned and the drawer only: no divider, no open apps
        let s = items(&ids(&["a", "b"]), &ids(&["c"]), &all, 3);
        assert_eq!(s, vec![app("a", false, true), app("b", false, true), Slot::Drawer]);
        // too many pinned: the drawer button still shows
        let s = items(&ids(&["a", "b", "c"]), &[], &all, 2);
        assert_eq!(s, vec![app("a", false, true), Slot::Drawer]);
    }

    #[test]
    fn an_uninstalled_pinned_app_has_no_slot() {
        let s = items(&ids(&["gone", "a"]), &[], &|id: &str| id != "gone", 20);
        assert_eq!(s, vec![app("a", false, true), Slot::Drawer]);
    }

    #[test]
    fn stacked_strip_runs_down_the_right_edge_and_skips_the_hinge() {
        // stacked as the owner holds it: the right edges are the hardware bottom
        let upper = panel("DSI-2", 0.0, 0.0, 757.0, 538.0, Edge::Right);
        let lower = panel("DSI-1", 0.0, 538.0, 757.0, 538.0, Edge::Right);
        let panels = [lower, upper];
        let slots = items(&ids(&["a", "b", "c"]), &ids(&["d"]), &all, 20); // 6 places
        let placed = place(&panels, 26.0, &slots);
        assert_eq!(placed.len(), slots.len());
        for (_, _, r) in &placed {
            assert_eq!(r.x, 757.0 - FROM_EDGE - THICK);
            assert!(r.y >= 0.0 && r.y + r.h <= 538.0, "{r:?} stays on its panel");
        }
        // reading order: the first slots on the upper panel, ending near the hinge
        let on = |name: &str| placed.iter().filter(|(_, o, _)| o == name).count();
        assert!(on("DSI-2") >= 2 && on("DSI-1") >= 2);
        let last_up = placed
            .iter()
            .filter(|(_, o, _)| o == "DSI-2")
            .map(|(i, _, r)| (*i, r.y + r.h))
            .max_by_key(|x| x.0)
            .unwrap();
        let first_down = placed
            .iter()
            .filter(|(_, o, _)| o == "DSI-1")
            .map(|(i, _, r)| (*i, r.y))
            .min_by_key(|x| x.0)
            .unwrap();
        assert!(last_up.0 < first_down.0);
        assert!(
            538.0 - last_up.1 <= HINGE + 0.5 && first_down.1 <= HINGE + 0.5,
            "{last_up:?} {first_down:?}"
        );
        // the background: a piece on each panel, reaching the hinge side
        let bg = strip(&panels, 26.0, &slots);
        assert_eq!(bg.len(), 2);
        assert!(bg.iter().all(|(_, r)| r.x == 757.0 - FROM_EDGE - THICK && r.w == THICK));
        // the drawer button is the last, at the bottom of the lower panel's part
        let (_, out, _) = placed.iter().find(|(i, _, _)| *i == slots.len() - 1).unwrap();
        assert_eq!(out, "DSI-1");
    }

    #[test]
    fn side_by_side_along_the_bottom() {
        let left = panel("DSI-1", 0.0, 0.0, 538.0, 757.0, Edge::Bottom);
        let right = panel("DSI-2", 538.0, 0.0, 538.0, 757.0, Edge::Bottom);
        let slots = items(&ids(&["a", "b"]), &[], &all, 20);
        let placed = place(&[left, right], 26.0, &slots);
        assert!(placed.iter().all(|(_, _, r)| r.y == 757.0 - FROM_EDGE - THICK && r.h == THICK));
        // a in the left panel, the drawer in the right
        assert_eq!(placed[0].1, "DSI-1");
        assert_eq!(placed[2].1, "DSI-2");
        assert!(
            room(
                &[
                    panel("DSI-1", 0.0, 0.0, 538.0, 757.0, Edge::Bottom),
                    panel("DSI-2", 538.0, 0.0, 538.0, 757.0, Edge::Bottom)
                ],
                26.0
            ) >= 16
        );
    }

    #[test]
    fn one_panel_centred() {
        let only = panel("DSI-1", 0.0, 0.0, 538.0, 757.0, Edge::Bottom);
        let slots = items(&ids(&["a"]), &[], &all, 20);
        let placed = place(std::slice::from_ref(&only), 26.0, &slots);
        let lo = placed.iter().map(|(_, _, r)| r.x).fold(f64::MAX, f64::min);
        let hi = placed.iter().map(|(_, _, r)| r.x + r.w).fold(0.0, f64::max);
        assert!(((lo + hi) / 2.0 - 269.0).abs() < 0.5, "centred: {lo}..{hi}");
        assert_eq!(strip(std::slice::from_ref(&only), 26.0, &slots).len(), 1);
        assert!(room(std::slice::from_ref(&only), 26.0) >= 8);
        assert!(place(&[], 26.0, &slots).is_empty());
    }
}
