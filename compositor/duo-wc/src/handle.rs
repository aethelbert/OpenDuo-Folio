//! The handle: Folio's swipe-up cue, drawn by duo-wc at the bottom of the
//! screen as the phone is held, wherever its hardware bottom is (the owner,
//! 2026-11-21: held stacked or one screen sideways, the swipe from the
//! absolute bottom opens the app drawer; it is never back). Stacked, only the
//! lower panel's bottom: the upper one's faces the hinge. The home swipe and
//! the drawer start there too (crate::input's edge roles, crate::dockstate).
//!
//! The windows keep clear of its strip ([`ROOM`], [`DuoWc::handle_room`]), as
//! KDE's panel keeps a maximized window clear of it: the pill is drawn over
//! nothing but what is behind the windows, a plain rounded box (no glass, no
//! blur).
//!
//! As on the Surface Duo's Android: an app over both panels (spanned, or one
//! on each) gets one pill centred on the device's edge, split across the
//! hinge as if the display went on under it (each panel shows its half, the
//! hinge's width taken out of the middle); an app on one panel gets a pill
//! centred on that panel's edge. Nothing on the home screen, in the
//! overview, locked or under a fullscreen window.

use crate::gesture::Edge;
use crate::overview::Rect;
use crate::render::Element;

/// The pill: as long as the shell's was (tokens.px(112)), thin.
pub const PILL: (f64, f64) = (139.0, 4.0);
/// The strip at the bottom kept clear of the windows for it (logical px).
pub const ROOM: f64 = 14.0;
/// Its centre this far in from the edge (the middle of the strip).
pub const INSET: f64 = ROOM / 2.0;

/// A panel as the handle sees it (global logical px).
#[derive(Debug, Clone, PartialEq)]
pub struct Panel {
    /// Its output.
    pub name: String,
    /// Where it is.
    pub rect: Rect,
    /// Its edge at the device's hardware bottom.
    pub edge: Edge,
    /// An app is open on it (not set aside).
    pub app: bool,
}

/// The pill on `p`'s edge between `from` and `to` along it (global px),
/// output-local.
fn piece(p: &Panel, from: f64, to: f64) -> Rect {
    let r = p.rect;
    let (len, thick) = (to - from, PILL.1);
    match p.edge {
        Edge::Bottom => Rect::new(from - r.x, r.h - INSET - thick / 2.0, len, thick),
        Edge::Top => Rect::new(from - r.x, INSET - thick / 2.0, len, thick),
        Edge::Left => Rect::new(INSET - thick / 2.0, from - r.y, thick, len),
        Edge::Right => Rect::new(r.w - INSET - thick / 2.0, from - r.y, thick, len),
    }
}

/// The span of `p`'s edge (global px along it).
fn extent(p: &Panel) -> (f64, f64) {
    if p.edge.is_side() {
        (p.rect.y, p.rect.y + p.rect.h)
    } else {
        (p.rect.x, p.rect.x + p.rect.w)
    }
}

/// Whether another of `others` lies right below `r` (stacked: `r`'s bottom
/// faces the hinge, not the device's bottom).
pub fn faces_hinge(r: Rect, others: &[Rect]) -> bool {
    others.iter().any(|o| {
        *o != r && (o.y - (r.y + r.h)).abs() < 40.0 && o.x < r.x + r.w - 1.0 && o.x + o.w > r.x + 1.0
    })
}

/// Whether the swipe up from the bottom of the panel at `r` always opens the
/// app drawer, over an app too (the owner: held stacked or one screen
/// sideways, "it should always show the app drawer"); upright, over an app it
/// carries the app (home, the other screen) as before. Held still, both open
/// the overview.
pub fn bottom_opens_drawer(r: Rect) -> bool {
    r.w > r.h
}

/// The strip kept clear for the handle at the bottom of the panel at `r`,
/// with the other lit panels at `others`: [`ROOM`], none where its bottom
/// faces the hinge.
pub fn room_for(r: Rect, others: &[Rect]) -> f64 {
    if faces_hinge(r, others) {
        0.0
    } else {
        ROOM
    }
}

/// Where the handle's pieces go: (output, output-local rectangle). `spanned`:
/// an app covers both panels; `gap`: the hinge's width (logical px).
pub fn pieces(panels: &[Panel], spanned: bool, gap: f64) -> Vec<(String, Rect)> {
    let rects: Vec<Rect> = panels.iter().map(|p| p.rect).collect();
    // stacked: only the device's bottom (the lower panel), for whatever is open over either
    let below: Vec<&Panel> = panels.iter().filter(|p| !faces_hinge(p.rect, &rects)).collect();
    if below.len() < panels.len() {
        let any = spanned || panels.iter().any(|p| p.app);
        return below
            .iter()
            .filter(|_| any)
            .map(|p| {
                let (lo, hi) = extent(p);
                let mid = (lo + hi) / 2.0;
                (p.name.clone(), piece(p, mid - PILL.0 / 2.0, mid + PILL.0 / 2.0))
            })
            .collect();
    }
    let open: Vec<&Panel> = panels.iter().filter(|p| p.app || spanned).collect();
    if let [a, b] = panels {
        // the two panels' edges in one line across the hinge
        let across = if a.edge.is_side() {
            (a.rect.y - b.rect.y).abs() > 1.0 && (a.rect.x - b.rect.x).abs() < 1.0
        } else {
            (a.rect.x - b.rect.x).abs() > 1.0 && (a.rect.y - b.rect.y).abs() < 1.0
        };
        if a.edge == b.edge && across && (spanned || (a.app && b.app)) {
            let (first, second) = if extent(a).0 <= extent(b).0 { (a, b) } else { (b, a) };
            let half = ((PILL.0 - gap) / 2.0).max(PILL.0 * 0.25);
            let end = extent(first).1;
            let start = extent(second).0;
            return vec![
                (first.name.clone(), piece(first, end - half, end)),
                (second.name.clone(), piece(second, start, start + half)),
            ];
        }
    }
    open.iter()
        .map(|p| {
            let (lo, hi) = extent(p);
            let mid = (lo + hi) / 2.0;
            (p.name.clone(), piece(p, mid - PILL.0 / 2.0, mid + PILL.0 / 2.0))
        })
        .collect()
}

/// The handle's elements on an output: its pieces there, in the shell's
/// handle colour (Mist at three quarters).
pub fn elements(
    gfx: &mut crate::fx::Gfx,
    renderer: &mut smithay::backend::renderer::gles::GlesRenderer,
    output: &str,
    rects: &[Rect],
    scale: f64,
) -> Vec<Element> {
    let muted = crate::look::rgba(crate::look::palette().muted, 1.0);
    rects
        .iter()
        .enumerate()
        .map(|(i, r)| {
            gfx.rounded(
                renderer,
                &format!("handle/{output}/{i}"),
                crate::fx::RoundedBox {
                    rect: *r,
                    radius: PILL.1 / 2.0,
                    fill: crate::fx::premul(muted, 0.75),
                    edge: [0.0; 4],
                    border: 0.0,
                    soft: 0.0,
                    invert: false,
                },
                scale,
            )
        })
        .collect()
}

impl crate::state::DuoWc {
    /// The edge of `output` where the handle is and the home swipe and the
    /// app drawer start: its bottom as the phone is held, whichever way that
    /// is (side by side the hardware bottom too; stacked or one screen held
    /// sideways, where the hardware bottom is a side, the owner wanted the
    /// screen's bottom: a swipe from the absolute bottom opens the drawer).
    /// Stacked, the upper panel's bottom faces the hinge and does nothing
    /// (crate::gesture::roles' `facing`).
    pub fn home_edge(&self, _output: &str) -> Edge {
        Edge::Bottom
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

    /// Once per turn of the event loop: the strips kept clear for the handle
    /// ([`room_for`]) while Folio is the shell; the windows placed again when
    /// they change.
    pub fn handle_update(&mut self) {
        let folio = self.folio_shell() && !self.laptop_on();
        let names: Vec<String> =
            self.outputs.iter().map(|o| o.name()).filter(|n| n.starts_with("DSI")).collect();
        let rooms: Vec<(String, i32)> = names
            .iter()
            .filter_map(|n| {
                let (mine, all) = self.handle_rects(n);
                let room = mine.filter(|_| folio).map(|r| room_for(r, &all)).unwrap_or(0.0);
                (room > 0.0).then(|| (n.clone(), room.round() as i32))
            })
            .collect();
        if rooms != self.handle_rooms {
            self.handle_rooms = rooms;
            self.place_all();
        }
    }

    /// Whether the swipe up from `output`'s bottom always opens the drawer
    /// ([`bottom_opens_drawer`]).
    pub fn bottom_swipe_opens_drawer(&self, output: &str) -> bool {
        self.handle_rects(output).0.is_some_and(bottom_opens_drawer)
    }

    /// The strip kept clear for the handle at the bottom of `output`
    /// (logical px; 0: none).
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

    /// Where the handle goes on `output` (output-local), when Folio is the
    /// shell and the panel shows an app.
    pub fn handle_plan(&self, output: &str) -> Vec<Rect> {
        if self.lock.locked || self.taskview.open || self.ambient.is_some() {
            return Vec::new();
        }
        if !self.folio_shell() {
            return Vec::new();
        }
        let lit: Vec<smithay::output::Output> = self
            .outputs
            .iter()
            .filter(|o| o.name().starts_with("DSI") && self.is_lit(&o.name()) && self.pose.in_use(&o.name()))
            .cloned()
            .collect();
        let mut spanned = false;
        let mut with_app: Vec<String> = Vec::new();
        for w in self.space.elements() {
            if *crate::state::window_data(w).minimized.borrow() {
                continue;
            }
            match &*crate::state::window_data(w).placement.borrow() {
                crate::state::Placement::Span => spanned = true,
                crate::state::Placement::Output(o) => with_app.push(o.clone()),
            }
        }
        let panels: Vec<Panel> = lit
            .iter()
            .filter_map(|o| {
                let g = self.space.output_geometry(o)?;
                Some(Panel {
                    name: o.name(),
                    rect: Rect::new(g.loc.x as f64, g.loc.y as f64, g.size.w as f64, g.size.h as f64),
                    edge: self.home_edge(&o.name()),
                    app: with_app.contains(&o.name()),
                })
            })
            .collect();
        let scale = lit.first().map(|o| o.current_scale().fractional_scale()).unwrap_or(1.0);
        let gap = crate::layout::HINGE_GAP_PX as f64 / scale;
        let fullscreen =
            self.output_by_name(output).is_some_and(|o| crate::render::fullscreen_in_front(&self.space, &o));
        if fullscreen {
            return Vec::new();
        }
        pieces(&panels, spanned && panels.len() == 2, gap)
            .into_iter()
            .filter(|(o, _)| o == output)
            .map(|(_, r)| r)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn panel(name: &str, x: f64, y: f64, w: f64, h: f64, edge: Edge, app: bool) -> Panel {
        Panel { name: name.into(), rect: Rect::new(x, y, w, h), edge, app }
    }

    #[test]
    fn stacked_only_the_lower_panel_has_it_at_the_bottom() {
        // stacked: the upper panel's bottom faces the hinge; the device's bottom is the lower one's
        let upper = panel("DSI-2", 0.0, 0.0, 757.0, 538.0, Edge::Bottom, true);
        let lower = panel("DSI-1", 0.0, 538.0, 757.0, 538.0, Edge::Bottom, false);
        for (up_app, low_app, spanned) in [(true, false, false), (false, true, false), (false, false, true)] {
            let p = pieces(
                &[Panel { app: low_app, ..lower.clone() }, Panel { app: up_app, ..upper.clone() }],
                spanned,
                26.0,
            );
            assert_eq!(p.len(), 1, "{up_app} {low_app} {spanned}");
            assert_eq!(p[0].0, "DSI-1");
            assert_eq!(p[0].1, Rect::new(378.5 - PILL.0 / 2.0, 538.0 - INSET - PILL.1 / 2.0, PILL.0, PILL.1));
        }
        // nothing open: none
        assert!(pieces(&[lower.clone(), Panel { app: false, ..upper.clone() }], false, 26.0).is_empty());
    }

    #[test]
    fn held_sideways_the_bottom_swipe_always_opens_the_drawer() {
        // stacked or one screen held sideways: the drawer, over an app too
        assert!(bottom_opens_drawer(Rect::new(0.0, 538.0, 757.0, 538.0)));
        // upright (side by side, one screen): the swipe over an app carries it, as before
        assert!(!bottom_opens_drawer(Rect::new(0.0, 0.0, 538.0, 757.0)));
    }

    #[test]
    fn the_windows_keep_clear_of_its_strip_but_not_at_the_hinge() {
        let upper = Rect::new(0.0, 0.0, 757.0, 538.0);
        let lower = Rect::new(0.0, 538.0, 757.0, 538.0);
        assert_eq!(room_for(lower, &[upper, lower]), ROOM);
        assert_eq!(room_for(upper, &[upper, lower]), 0.0);
        // side by side, one screen: both have it
        let left = Rect::new(0.0, 0.0, 538.0, 757.0);
        let right = Rect::new(538.0, 0.0, 538.0, 757.0);
        assert_eq!(room_for(left, &[left, right]), ROOM);
        assert_eq!(room_for(right, &[left, right]), ROOM);
        assert_eq!(room_for(upper, &[upper]), ROOM);
        // thin: the pill is a thin line in a narrow strip
        const { assert!(PILL.1 <= 4.0 && ROOM <= 16.0) };
    }

    #[test]
    fn side_by_side_one_app_its_own_panel_both_split_at_the_bottom() {
        let left = panel("DSI-1", 0.0, 0.0, 538.0, 757.0, Edge::Bottom, true);
        let right = panel("DSI-2", 538.0, 0.0, 538.0, 757.0, Edge::Bottom, false);
        let p = pieces(&[left.clone(), right.clone()], false, 26.0);
        assert_eq!(p.len(), 1);
        assert_eq!(p[0].1, Rect::new(269.0 - PILL.0 / 2.0, 757.0 - INSET - PILL.1 / 2.0, PILL.0, PILL.1));
        let p = pieces(&[left, right], true, 26.0); // spanned
        assert_eq!(p.len(), 2);
        assert_eq!(p[0].1.x + p[0].1.w, 538.0); // to the left panel's inner edge
        assert_eq!(p[1].1.x, 0.0); // from the right panel's inner edge
    }

    #[test]
    fn nothing_open_no_handle() {
        let one = panel("DSI-1", 0.0, 0.0, 538.0, 757.0, Edge::Bottom, false);
        assert!(pieces(&[one], false, 26.0).is_empty());
    }
}
