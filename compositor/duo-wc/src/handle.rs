//! The handle: Folio's swipe-up cue, drawn by duo-wc at the device's
//! absolute bottom, its hardware bottom ([`absolute_bottom`]: its bottom held
//! side by side), whichever way the phone is held: along the bottom of both
//! panels side by side, down their right edge stacked as the owner holds it.
//! The home swipe and the app drawer start there (crate::input's edge roles,
//! crate::dockstate): the drawer comes in from it and goes back towards it,
//! and held stacked or one screen sideways the swipe there always brings the
//! drawer, never back (the owner, 2026-11-21).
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

/// The strip kept clear for the handle along `edge` (the absolute bottom) of
/// the panel at `r`, with the other lit panels at `others`: [`ROOM`], none
/// where that edge faces the hinge.
pub fn room_for(r: Rect, edge: Edge, others: &[Rect]) -> f64 {
    if faces_hinge(r, edge, others) {
        0.0
    } else {
        ROOM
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

/// Where the handle's pieces go: (output, output-local rectangle). `spanned`:
/// an app covers both panels; `gap`: the hinge's width (logical px).
pub fn pieces(panels: &[Panel], spanned: bool, gap: f64) -> Vec<(String, Rect)> {
    let rects: Vec<Rect> = panels.iter().map(|p| p.rect).collect();
    // a panel whose handle edge faces the hinge has none: the other one's, for whatever is open
    let below: Vec<&Panel> = panels.iter().filter(|p| !faces_hinge(p.rect, p.edge, &rects)).collect();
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

/// The strip along `edge` of a panel of `size` (output-local): the whole
/// edge, [`ROOM`] deep.
pub fn strip_rect(edge: Edge, size: (f64, f64)) -> Rect {
    let (w, h) = size;
    match edge {
        Edge::Bottom => Rect::new(0.0, h - ROOM, w, ROOM),
        Edge::Top => Rect::new(0.0, 0.0, w, ROOM),
        Edge::Right => Rect::new(w - ROOM, 0.0, ROOM, h),
        Edge::Left => Rect::new(0.0, 0.0, ROOM, h),
    }
}

/// The pill's colour and opacity on a strip of the app's colour `rgb`: dark
/// on a light app, light on a dark one (as the status bar's text on the app's
/// colour); without one, the interface's muted colour.
pub fn pill_on(rgb: Option<[u8; 3]>) -> ([f32; 4], f32) {
    match rgb {
        Some([r, g, b]) => {
            let luma = (0.299 * r as f32 + 0.587 * g as f32 + 0.114 * b as f32) / 255.0;
            if luma > 0.55 {
                ([0.0, 0.0, 0.0, 1.0], 0.5)
            } else {
                ([1.0, 1.0, 1.0, 1.0], 0.7)
            }
        }
        None => (crate::look::rgba(crate::look::palette().muted, 1.0), 0.75),
    }
}

/// The handle's elements on an output, front first: its pieces there, then
/// its strip in the colour of the app beside it (`fill`, the strip and the
/// colour; none: see-through, what is behind the windows shows).
pub fn elements(
    gfx: &mut crate::fx::Gfx,
    renderer: &mut smithay::backend::renderer::gles::GlesRenderer,
    output: &str,
    rects: &[Rect],
    fill: Option<(Rect, [u8; 3])>,
    scale: f64,
) -> Vec<Element> {
    let (pill, alpha) = pill_on(fill.map(|(_, rgb)| rgb));
    let mut out: Vec<Element> = rects
        .iter()
        .enumerate()
        .map(|(i, r)| {
            gfx.rounded(
                renderer,
                &format!("handle/{output}/{i}"),
                crate::fx::RoundedBox {
                    rect: *r,
                    radius: PILL.1 / 2.0,
                    fill: crate::fx::premul(pill, alpha),
                    edge: [0.0; 4],
                    border: 0.0,
                    soft: 0.0,
                    invert: false,
                },
                scale,
            )
        })
        .collect();
    if let (Some((strip, rgb)), false) = (fill, rects.is_empty()) {
        let c = [rgb[0] as f32 / 255.0, rgb[1] as f32 / 255.0, rgb[2] as f32 / 255.0, 1.0];
        out.push(gfx.rounded(
            renderer,
            &format!("handle/{output}/strip"),
            crate::fx::RoundedBox {
                rect: strip,
                radius: 0.0,
                fill: c,
                edge: [0.0; 4],
                border: 0.0,
                soft: 0.0,
                invert: false,
            },
            scale,
        ));
    }
    out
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
                let edge = self.home_edge(n);
                let room = mine.filter(|_| folio).map(|r| room_for(r, edge, &all)).unwrap_or(0.0);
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

    /// The handle's strip on `output` and the colour of the app beside it
    /// (sampled once a second, crate::tint), while the handle shows there.
    pub fn handle_fill(&self, output: &str) -> Option<(Rect, [u8; 3])> {
        if self.handle_room(output) <= 0 {
            return None;
        }
        let rgb = self.handle_tints.iter().find(|(o, _)| o == output).map(|(_, c)| *c)?;
        let (mine, _) = self.handle_rects(output);
        let r = mine?;
        Some((strip_rect(self.home_edge(output), (r.w, r.h)), rgb))
    }

    /// The strip kept clear for the handle along the absolute bottom of
    /// `output` (logical px; 0: none).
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
    fn stacked_it_runs_down_the_absolute_bottom_split_across_the_hinge() {
        // stacked as the owner holds it: both panels turned 270, their right edges the
        // phone's hardware (absolute) bottom
        let upper = panel("DSI-2", 0.0, 0.0, 757.0, 538.0, Edge::Right, true);
        let lower = panel("DSI-1", 0.0, 538.0, 757.0, 538.0, Edge::Right, true);
        let p = pieces(&[lower.clone(), upper.clone()], false, 26.0);
        assert_eq!(p.len(), 2);
        let (a, b) = (&p[0], &p[1]);
        assert_eq!((a.0.as_str(), b.0.as_str()), ("DSI-2", "DSI-1"));
        let half = (PILL.0 - 26.0) / 2.0;
        // the upper half ends at the hinge, the lower one starts there
        assert_eq!(a.1, Rect::new(757.0 - INSET - PILL.1 / 2.0, 538.0 - half, PILL.1, half));
        assert_eq!(b.1, Rect::new(757.0 - INSET - PILL.1 / 2.0, 0.0, PILL.1, half));
        // an app on one of them: its own panel's edge
        let one = pieces(&[Panel { app: false, ..lower }, upper], false, 26.0);
        assert_eq!(one.len(), 1);
        assert_eq!(one[0].0, "DSI-2");
    }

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
    fn the_windows_keep_clear_of_its_strip_on_its_edge() {
        let upper = Rect::new(0.0, 0.0, 757.0, 538.0);
        let lower = Rect::new(0.0, 538.0, 757.0, 538.0);
        // stacked: the absolute bottom is each panel's right side, kept clear on both
        assert_eq!(room_for(lower, Edge::Right, &[upper, lower]), ROOM);
        assert_eq!(room_for(upper, Edge::Right, &[upper, lower]), ROOM);
        // a bottom that faces the hinge has none
        assert_eq!(room_for(upper, Edge::Bottom, &[upper, lower]), 0.0);
        // side by side, one screen: at the bottom
        let left = Rect::new(0.0, 0.0, 538.0, 757.0);
        let right = Rect::new(538.0, 0.0, 538.0, 757.0);
        assert_eq!(room_for(left, Edge::Bottom, &[left, right]), ROOM);
        assert_eq!(room_for(right, Edge::Bottom, &[left, right]), ROOM);
        // thin: the pill is a thin line in a narrow strip
        const { assert!(PILL.1 <= 4.0 && ROOM <= 16.0) };
        // the strip off the window's area on that edge
        let zone = (0, 0, 757, 538);
        assert_eq!(clear_of(zone, (757, 538), Edge::Right, 14), (0, 0, 743, 538));
        assert_eq!(clear_of(zone, (757, 538), Edge::Left, 14), (14, 0, 743, 538));
        assert_eq!(clear_of(zone, (757, 538), Edge::Bottom, 14), (0, 0, 757, 524));
        assert_eq!(clear_of((0, 48, 538, 709), (538, 757), Edge::Bottom, 14), (0, 48, 538, 695));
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
    fn its_strip_takes_the_apps_colour_the_pill_stays_seen() {
        // the strip along the absolute bottom, the whole edge, ROOM deep
        assert_eq!(strip_rect(Edge::Right, (757.0, 538.0)), Rect::new(757.0 - ROOM, 0.0, ROOM, 538.0));
        assert_eq!(strip_rect(Edge::Left, (757.0, 538.0)), Rect::new(0.0, 0.0, ROOM, 538.0));
        assert_eq!(strip_rect(Edge::Bottom, (538.0, 757.0)), Rect::new(0.0, 757.0 - ROOM, 538.0, ROOM));
        // the pill dark on a light app, light on a dark one, as the status bar's text
        let (dark, _) = pill_on(Some([0xF6, 0xF5, 0xF4]));
        let (light, _) = pill_on(Some([0x1E, 0x1E, 0x1E]));
        assert!(dark[0] < 0.5 && light[0] > 0.5, "{dark:?} {light:?}");
        // no app colour: the interface's muted colour
        let (none, alpha) = pill_on(None);
        assert_eq!([none[0], none[1], none[2]], crate::look::palette().muted);
        assert!(alpha > 0.0);
    }

    #[test]
    fn nothing_open_no_handle() {
        let one = panel("DSI-1", 0.0, 0.0, 538.0, 757.0, Edge::Bottom, false);
        assert!(pieces(&[one], false, 26.0).is_empty());
    }
}
