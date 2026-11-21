//! The handle: Folio's swipe-up cue, drawn by duo-wc at the device's
//! hardware bottom (its bottom held side by side; [`crate::gesture::hardware_bottom`]),
//! whichever way the phone is held: along the bottom of both panels side by
//! side, down their right edge stacked as the owner holds it. The home swipe
//! starts there too (crate::input's edge roles).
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

/// The pill: as long as the shell's was (tokens.px(112)), as thick (px(5)).
pub const PILL: (f64, f64) = (139.0, 6.0);
/// Its centre this far in from the edge (the middle of the shell's 20 px strip).
pub const INSET: f64 = 10.0;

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

/// Where the handle's pieces go: (output, output-local rectangle). `spanned`:
/// an app covers both panels; `gap`: the hinge's width (logical px).
pub fn pieces(panels: &[Panel], spanned: bool, gap: f64) -> Vec<(String, Rect)> {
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
    /// The edge of `output` at the device's hardware bottom: where the handle
    /// is and the home swipe starts (a panel's own bottom on an external
    /// display; upside down, its own bottom, the top keeping the shade).
    pub fn home_edge(&self, output: &str) -> Edge {
        if !output.starts_with("DSI") {
            return Edge::Bottom;
        }
        let rotation = self
            .output_by_name(output)
            .map(|o| crate::rotation::Rotation::from_transform(o.current_transform()))
            .unwrap_or_default();
        match crate::gesture::hardware_bottom(rotation) {
            Edge::Top => Edge::Bottom,
            e => e,
        }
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
    fn stacked_it_runs_down_the_right_edge_split_across_the_hinge() {
        // stacked as the owner holds it: both panels turned 270, their right edges the bottom held side by side
        let upper = panel("DSI-2", 0.0, 0.0, 757.0, 538.0, Edge::Right, true);
        let lower = panel("DSI-1", 0.0, 538.0, 757.0, 538.0, Edge::Right, true);
        let p = pieces(&[lower.clone(), upper.clone()], false, 26.0);
        assert_eq!(p.len(), 2);
        let (a, b) = (&p[0], &p[1]);
        assert_eq!((a.0.as_str(), b.0.as_str()), ("DSI-2", "DSI-1"));
        let half = (PILL.0 - 26.0) / 2.0;
        // the upper half ends at the hinge, the lower one starts there
        assert_eq!(a.1, Rect::new(757.0 - INSET - 3.0, 538.0 - half, 6.0, half));
        assert_eq!(b.1, Rect::new(757.0 - INSET - 3.0, 0.0, 6.0, half));
    }

    #[test]
    fn side_by_side_one_app_its_own_panel_both_split_at_the_bottom() {
        let left = panel("DSI-1", 0.0, 0.0, 538.0, 757.0, Edge::Bottom, true);
        let right = panel("DSI-2", 538.0, 0.0, 538.0, 757.0, Edge::Bottom, false);
        let p = pieces(&[left.clone(), right.clone()], false, 26.0);
        assert_eq!(p.len(), 1);
        assert_eq!(p[0].1, Rect::new(269.0 - PILL.0 / 2.0, 757.0 - INSET - 3.0, PILL.0, 6.0));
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
