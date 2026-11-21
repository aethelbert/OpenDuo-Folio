//! Folio's app drawer: its window, its grid, its scrolling and its search (pure).
//!
//! The drawer is a window with a margin all round, never the whole display. **Stacked** it
//! spans both panels in a *device space* where the second panel sits after the first plus the
//! hinge's real width (whatever the compositor's own layout does with the gap), so spacing and
//! proportions run on across the hinge as on one screen; the rows are spaced at least the
//! hinge's width apart and placed so that at every resting scroll position the hinge falls
//! between two rows: no icon rests under it (while scrolling, rows pass under it as a spanned
//! app's content does). **Side by side** it sits on the panel it was opened from. The dock's
//! band along the handle edge stays clear.

use crate::apps::App;
use crate::dockprefs::Grid;
use crate::gesture::Edge;
use crate::overview::Rect;

/// Folio's status bar along the top of the screen (shell/duo-folio tokens.BAR_HEIGHT): the
/// drawer stays below it.
pub const TOP_BAR: f64 = 48.0;
/// The window's margin from the panels' edges (and the dock's band).
pub const MARGIN: f64 = 16.0;
/// The window never covers more than this share of either dimension.
pub const MAX_SHARE: f64 = 0.9;
/// The window's corner radius (Folio's one radius, [`crate::look::CORNER`]).
pub const RADIUS: f64 = crate::look::CORNER;
/// The search field's height.
pub const SEARCH_H: f64 = 44.0;
/// Padding inside the window.
pub const INNER: f64 = 16.0;
/// Row spacing on one panel.
pub const SPACING: f64 = 12.0;
/// The label's height (12 px text and its gap).
pub const LABEL_H: f64 = 22.0;

/// The panels in device space.
#[derive(Debug, Clone, PartialEq)]
pub struct Space {
    /// (output, its rectangle in device space, its rectangle in the global layout), in
    /// reading order.
    pub panels: Vec<(String, Rect, Rect)>,
    /// The hinge's width (logical px).
    pub gap: f64,
    /// Two panels one above the other.
    pub stacked: bool,
}

/// The device space of `panels` (output, global rectangle).
pub fn space(panels: &[(String, Rect)], gap: f64) -> Space {
    let mut ps = panels.to_vec();
    let stacked = ps.len() == 2 && (ps[0].1.x - ps[1].1.x).abs() < 1.0 && (ps[0].1.y - ps[1].1.y).abs() > 1.0;
    if stacked {
        ps.sort_by(|a, b| a.1.y.total_cmp(&b.1.y));
    } else {
        ps.sort_by(|a, b| a.1.x.total_cmp(&b.1.x));
    }
    let mut out: Vec<(String, Rect, Rect)> = Vec::new();
    for (name, global) in ps.into_iter().take(2) {
        let device = match out.first() {
            None => global,
            Some((_, first, _)) if stacked => Rect::new(first.x, first.y + first.h + gap, global.w, global.h),
            Some((_, first, _)) => Rect::new(first.x + first.w + gap, first.y, global.w, global.h),
        };
        out.push((name, device, global));
    }
    Space { panels: out, gap, stacked }
}

/// The part two rectangles share, if any.
fn overlap(a: Rect, b: Rect) -> Option<Rect> {
    let x0 = a.x.max(b.x);
    let y0 = a.y.max(b.y);
    let x1 = (a.x + a.w).min(b.x + b.w);
    let y1 = (a.y + a.h).min(b.y + b.h);
    (x1 > x0 && y1 > y0).then(|| Rect::new(x0, y0, x1 - x0, y1 - y0))
}

/// Where a device-space rectangle shows: (output, the rectangle in that output's
/// coordinates, the part of it on that output), for each output it touches.
pub fn to_local(space: &Space, r: Rect) -> Vec<(String, Rect, Rect)> {
    space
        .panels
        .iter()
        .filter_map(|(name, dev, _)| {
            let part = overlap(r, *dev)?;
            Some((
                name.clone(),
                Rect::new(r.x - dev.x, r.y - dev.y, r.w, r.h),
                Rect::new(part.x - dev.x, part.y - dev.y, part.w, part.h),
            ))
        })
        .collect()
}

/// A point of `output` (its own coordinates) in device space.
pub fn to_device(space: &Space, output: &str, x: f64, y: f64) -> Option<(f64, f64)> {
    let (_, dev, _) = space.panels.iter().find(|(name, _, _)| name == output)?;
    Some((dev.x + x, dev.y + y))
}

/// The drawer's window and grid (device px).
#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    /// The window.
    pub window: Rect,
    /// The search field.
    pub search: Rect,
    /// The grid's area (it scrolls inside it).
    pub content: Rect,
    /// Icons across.
    pub columns: u32,
    /// A cell (an icon and its label).
    pub cell: (f64, f64),
    /// From one row to the next.
    pub pitch: f64,
    /// The icon's side.
    pub icon: f64,
    /// Rows the window shows.
    pub rows: u32,
}

/// The drawer for a posture's `grid`: over both panels stacked, else on panel `on`; the
/// dock's band along `dock_edge` kept clear.
pub fn layout(space: &Space, on: &str, grid: Grid, icon: f64, labels: bool, dock_edge: Edge) -> Layout {
    let over_both = space.stacked && space.panels.len() == 2;
    let full = if over_both {
        let (a, b) = (space.panels[0].1, space.panels[1].1);
        Rect::new(a.x, a.y, a.w, b.y + b.h - a.y)
    } else {
        space
            .panels
            .iter()
            .find(|(name, _, _)| name == on)
            .or(space.panels.first())
            .map(|(_, dev, _)| *dev)
            .unwrap_or_default()
    };
    // the dock's band, then the margin
    let band = crate::dockmodel::FROM_EDGE + crate::dockmodel::THICK;
    let mut area = full;
    area.y += TOP_BAR;
    area.h -= TOP_BAR;
    match dock_edge {
        Edge::Right => area.w -= band,
        Edge::Left => {
            area.x += band;
            area.w -= band;
        }
        Edge::Bottom => area.h -= band,
        Edge::Top => {
            area.y += band;
            area.h -= band;
        }
    }
    let avail = Rect::new(area.x + MARGIN, area.y + MARGIN, area.w - 2.0 * MARGIN, area.h - 2.0 * MARGIN);
    let max_w = avail.w.min(full.w * MAX_SHARE);
    let max_h = avail.h.min(full.h * MAX_SHARE);

    // as many of the columns asked for as fit with at least 8 px between icons
    let fit = ((max_w - 2.0 * INNER) / (icon + 8.0)).floor().max(1.0) as u32;
    let columns = grid.columns.clamp(1, fit);
    let mut cell_w = icon * 1.7;
    if columns as f64 * cell_w + 2.0 * INNER > max_w {
        cell_w = (max_w - 2.0 * INNER) / columns as f64;
    }
    let cell_h = icon + 10.0 + if labels { LABEL_H } else { 0.0 };
    let spacing = if over_both { SPACING.max(space.gap + 8.0) } else { SPACING };
    let pitch = cell_h + spacing;
    let header = INNER + SEARCH_H + INNER;
    let window_w = columns as f64 * cell_w + 2.0 * INNER;
    let x = avail.x + (avail.w - window_w) / 2.0;
    let mut rows = grid.rows.max(1);
    let fits = |rows: u32| header + rows as f64 * pitch <= max_h;
    while rows > 1 && !fits(rows) {
        rows -= 1;
    }
    loop {
        let window_h = header + rows as f64 * pitch;
        let centred = avail.y + (avail.h - window_h) / 2.0;
        let mut y = centred;
        if over_both {
            // whole rows either side of the hinge: the hinge in the middle of a row gap
            let first = space.panels[0].1;
            let mid = first.y + first.h + space.gap / 2.0;
            let phase = |y: f64| (mid - (y + header + cell_h + spacing / 2.0)).rem_euclid(pitch);
            y += phase(y);
            if y - centred > pitch / 2.0 {
                y -= pitch;
            }
            let hinge = (first.y + first.h, first.y + first.h + space.gap);
            let ok = |y: f64| {
                let search = (y + INNER, y + INNER + SEARCH_H);
                y >= avail.y - 0.01
                    && y + window_h <= avail.y + avail.h + 0.01
                    && !(search.0 < hinge.1 && search.1 > hinge.0)
            };
            // the aligned position nearest the centre that fits
            let found =
                (0..8).flat_map(|n| [y + n as f64 * pitch, y - n as f64 * pitch]).find(|cand| ok(*cand));
            match found {
                Some(cand) => y = cand,
                None if rows > 1 => {
                    rows -= 1;
                    continue;
                }
                None => {}
            }
        }
        let window = Rect::new(x, y, window_w, window_h);
        return Layout {
            window,
            search: Rect::new(x + INNER, y + INNER, window_w - 2.0 * INNER, SEARCH_H),
            content: Rect::new(x + INNER, y + header, window_w - 2.0 * INNER, rows as f64 * pitch),
            columns,
            cell: (cell_w, cell_h),
            pitch,
            icon,
            rows,
        };
    }
}

/// The sheet's margin along its sides (its edge side meets the screen's edge).
pub const SHEET_SIDE: f64 = 8.0;
/// The sheet is at most this share of the screen deep (never the whole screen).
pub const SHEET_SHARE: f64 = 0.88;

/// The app drawer as a sheet on one screen (`panel`, its own coordinates), sliding in from
/// `edge` (the edge the swipe came from) over the content: from the bottom across the
/// screen's width, from a side (stacked, or one screen held sideways: the absolute bottom)
/// along the screen's height; the grid scrolls vertically in both. `top_inset`: the status
/// bar's band at the screen's top, kept clear.
pub fn sheet(panel: Rect, edge: Edge, grid: Grid, icon: f64, labels: bool, top_inset: f64) -> Layout {
    let cell_h = icon + 10.0 + if labels { LABEL_H } else { 0.0 };
    let pitch = cell_h + SPACING;
    let header = INNER + SEARCH_H + INNER;
    let fit_columns = |w: f64| ((w - 2.0 * INNER) / (icon + 8.0)).floor().max(1.0) as u32;
    let (window, columns, cell_w, rows) = if edge.is_side() {
        // along the height, as wide as its columns (at most SHEET_SHARE of the width)
        let max_w = panel.w * SHEET_SHARE;
        let columns = grid.columns.clamp(1, fit_columns(max_w));
        let cell_w = (icon * 1.7).min((max_w - 2.0 * INNER) / columns as f64);
        let w = columns as f64 * cell_w + 2.0 * INNER;
        let y = panel.y + top_inset + SHEET_SIDE;
        let h = panel.h - top_inset - 2.0 * SHEET_SIDE;
        let x = if edge == Edge::Right { panel.x + panel.w - w } else { panel.x };
        // as many rows as the height holds (the sheet runs the screen's height)
        let rows = ((h - header) / pitch).floor().max(1.0) as u32;
        (Rect::new(x, y, w, h), columns, cell_w, rows)
    } else {
        // across the width, as deep as its rows (at most SHEET_SHARE of the height)
        let w = panel.w - 2.0 * SHEET_SIDE;
        let columns = grid.columns.clamp(1, fit_columns(w));
        let cell_w = (w - 2.0 * INNER) / columns as f64;
        let max_h = (panel.h * SHEET_SHARE).min(panel.h - top_inset - SHEET_SIDE);
        let fits = ((max_h - header) / pitch).floor().max(1.0) as u32;
        let rows = grid.rows.clamp(1, fits);
        let h = header + rows as f64 * pitch;
        let y = if edge == Edge::Bottom { panel.y + panel.h - h } else { panel.y + top_inset };
        (Rect::new(panel.x + SHEET_SIDE, y, w, h), columns, cell_w, rows)
    };
    Layout {
        window,
        search: Rect::new(window.x + INNER, window.y + INNER, window.w - 2.0 * INNER, SEARCH_H),
        content: Rect::new(window.x + INNER, window.y + header, window.w - 2.0 * INNER, rows as f64 * pitch),
        columns,
        cell: (cell_w, cell_h),
        pitch,
        icon,
        rows,
    }
}

/// The cells shown at `scroll`: (app index, its rectangle, device px).
pub fn cells(l: &Layout, count: usize, scroll: f64) -> Vec<(usize, Rect)> {
    let columns = l.columns.max(1) as usize;
    let (top, bottom) = (l.content.y, l.content.y + l.content.h);
    (0..count)
        .filter_map(|i| {
            let (row, col) = (i / columns, i % columns);
            let r = Rect::new(
                l.content.x + col as f64 * l.cell.0,
                top + row as f64 * l.pitch - scroll,
                l.cell.0,
                l.cell.1,
            );
            (r.y + r.h > top && r.y < bottom).then_some((i, r))
        })
        .collect()
}

/// How far the grid scrolls at most.
pub fn max_scroll(l: &Layout, count: usize) -> f64 {
    let rows = count.div_ceil(l.columns.max(1) as usize);
    rows.saturating_sub(l.rows as usize) as f64 * l.pitch
}

/// Where a scroll comes to rest: a whole row, inside the range.
pub fn rest(l: &Layout, count: usize, scroll: f64) -> f64 {
    ((scroll / l.pitch).round() * l.pitch).clamp(0.0, max_scroll(l, count))
}

/// Lower case without accents (the Latin ones), for matching.
fn fold(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars().flat_map(char::to_lowercase) {
        let plain = match c {
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ă' | 'ą' => "a",
            'ç' | 'ć' | 'č' => "c",
            'ď' => "d",
            'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ė' | 'ę' | 'ě' => "e",
            'ì' | 'í' | 'î' | 'ï' | 'ī' | 'į' => "i",
            'ł' => "l",
            'ñ' | 'ń' | 'ň' => "n",
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' | 'ő' => "o",
            'ř' => "r",
            'ś' | 'š' | 'ş' => "s",
            'ß' => "ss",
            'ť' | 'ţ' => "t",
            'ù' | 'ú' | 'û' | 'ü' | 'ū' | 'ů' | 'ű' => "u",
            'ý' | 'ÿ' => "y",
            'ź' | 'ż' | 'ž' => "z",
            _ => {
                out.push(c);
                continue;
            }
        };
        out.push_str(plain);
    }
    out
}

/// The apps to show for `query` (indices into `apps`): with no query, all but the hidden
/// ones; with one, those whose name or keywords hold every word (case and accents aside),
/// hidden ones too.
pub fn search(apps: &[App], hidden: &[String], query: &str) -> Vec<usize> {
    let words: Vec<String> = query.split_whitespace().map(fold).collect();
    apps.iter()
        .enumerate()
        .filter(|(_, app)| {
            if words.is_empty() {
                return !hidden.contains(&app.id);
            }
            let name = fold(&app.name);
            let keys: Vec<String> = app.keywords.iter().map(|k| fold(k)).collect();
            words.iter().all(|w| name.contains(w.as_str()) || keys.iter().any(|k| k.contains(w.as_str())))
        })
        .map(|(i, _)| i)
        .collect()
}

/// What a batch of keys did to the search.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edit {
    /// Nothing.
    None,
    /// The text changed.
    Changed,
    /// Enter: open the first app found.
    Enter,
}

/// Apply the keyboard's key events (`(evdev code, pressed)`) to the search text; `label`
/// gives a key's text (shifted or not).
pub fn apply_keys(
    query: &mut String,
    events: &[(u32, bool)],
    label: &dyn Fn(u32, bool) -> Option<String>,
) -> Edit {
    use crate::laptop::code;
    let (mut shift, mut changed, mut enter) = (false, false, false);
    for &(key, pressed) in events {
        if key == code::LEFTSHIFT || key == code::RIGHTSHIFT {
            shift = pressed;
            continue;
        }
        if !pressed {
            continue;
        }
        match key {
            code::BACKSPACE => changed |= query.pop().is_some(),
            code::ENTER => enter = true,
            _ => {
                if let Some(text) = label(key, shift).filter(|t| !t.is_empty()) {
                    query.push_str(&text);
                    changed = true;
                }
            }
        }
    }
    if enter {
        Edit::Enter
    } else if changed {
        Edit::Changed
    } else {
        Edit::None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::laptop::code;

    fn stacked() -> Space {
        // as the owner holds it: DSI-2 above DSI-1, the layout's own gap off
        space(
            &[
                ("DSI-1".into(), Rect::new(0.0, 538.0, 757.0, 538.0)),
                ("DSI-2".into(), Rect::new(0.0, 0.0, 757.0, 538.0)),
            ],
            26.0,
        )
    }

    fn side() -> Space {
        space(
            &[
                ("DSI-1".into(), Rect::new(0.0, 0.0, 538.0, 757.0)),
                ("DSI-2".into(), Rect::new(538.0, 0.0, 538.0, 757.0)),
            ],
            26.0,
        )
    }

    fn app(name: &str, keywords: &[&str]) -> App {
        App {
            id: format!("{}.desktop", name.to_lowercase().replace(' ', "")),
            path: "/x.desktop".into(),
            name: name.into(),
            icon: None,
            keywords: keywords.iter().map(|k| k.to_string()).collect(),
            wm_class: None,
            exec: None,
        }
    }

    #[test]
    fn to_local_splits_across_the_hinge() {
        let s = stacked();
        assert!(s.stacked);
        assert_eq!(s.panels[0].0, "DSI-2");
        // the lower panel starts after the hinge in device space
        assert_eq!(s.panels[1].1, Rect::new(0.0, 564.0, 757.0, 538.0));
        let parts = to_local(&s, Rect::new(10.0, 500.0, 100.0, 100.0));
        assert_eq!(parts.len(), 2);
        assert_eq!(
            parts[0],
            ("DSI-2".into(), Rect::new(10.0, 500.0, 100.0, 100.0), Rect::new(10.0, 500.0, 100.0, 38.0))
        );
        assert_eq!(
            parts[1],
            ("DSI-1".into(), Rect::new(10.0, -64.0, 100.0, 100.0), Rect::new(10.0, 0.0, 100.0, 36.0))
        );
        // wholly under the hinge: nowhere
        assert!(to_local(&s, Rect::new(10.0, 540.0, 100.0, 20.0)).is_empty());
        assert_eq!(to_device(&s, "DSI-1", 5.0, 6.0), Some((5.0, 570.0)));
        assert_eq!(to_device(&s, "DSI-9", 5.0, 6.0), None);
        let sb = side();
        assert!(!sb.stacked);
        assert_eq!(sb.panels[1].1, Rect::new(564.0, 0.0, 538.0, 757.0));
    }

    #[test]
    fn stacked_rows_never_rest_under_the_hinge() {
        let s = stacked();
        for (grid, icon, labels) in [
            (Grid { columns: 5, rows: 8 }, 48.0, true),
            (Grid { columns: 4, rows: 3 }, 56.0, false),
            (Grid { columns: 8, rows: 12 }, 40.0, true),
        ] {
            let l = layout(&s, "DSI-1", grid, icon, labels, Edge::Right);
            let hinge = (538.0, 564.0);
            let under = |r: &Rect| r.y < hinge.1 && r.y + r.h > hinge.0;
            assert!(!under(&l.search), "{l:?}: the search field is not under the hinge");
            let count = 60;
            let max = max_scroll(&l, count);
            let mut at = 0.0;
            while at <= max {
                let r = rest(&l, count, at);
                for (_, cell) in cells(&l, count, r) {
                    assert!(!under(&cell), "at rest {r}: {cell:?} under the hinge ({l:?})");
                }
                at += 1.0;
            }
            // the dock's band on the right stays clear
            assert!(l.window.x + l.window.w <= 757.0 - crate::dockmodel::FROM_EDGE - crate::dockmodel::THICK);
        }
    }

    #[test]
    fn side_by_side_window_on_the_swiped_panel_with_margin() {
        let s = side();
        let l = layout(&s, "DSI-2", Grid { columns: 4, rows: 6 }, 48.0, true, Edge::Bottom);
        let panel = s.panels[1].1;
        assert!(l.window.x >= panel.x + MARGIN && l.window.x + l.window.w <= panel.x + panel.w - MARGIN);
        assert!(l.window.y >= MARGIN);
        assert!(l.window.y + l.window.h <= 757.0 - crate::dockmodel::FROM_EDGE - crate::dockmodel::THICK);
        assert!((l.window.x + l.window.w / 2.0 - (panel.x + panel.w / 2.0)).abs() < 1.0, "centred");
        assert_eq!(l.columns, 4);
    }

    #[test]
    fn a_sheet_from_the_bottom_meets_the_edge_across_the_screen() {
        // side by side: the screen's own bottom; it slides up from it, over the content
        let panel = Rect::new(0.0, 0.0, 538.0, 757.0);
        let l = sheet(panel, Edge::Bottom, Grid { columns: 4, rows: 6 }, 48.0, true, TOP_BAR);
        assert!((l.window.y + l.window.h - 757.0).abs() < 0.01, "meets the bottom edge: {l:?}");
        assert!(l.window.x <= SHEET_SIDE + 0.01 && l.window.x + l.window.w >= 538.0 - SHEET_SIDE - 0.01);
        assert!(l.window.y >= TOP_BAR, "below the bar");
        assert!(l.window.h <= 757.0 * SHEET_SHARE + 0.01, "not the whole screen");
        assert!(l.content.y > l.search.y, "the search above the grid");
        assert_eq!(l.columns, 4);
    }

    #[test]
    fn a_sheet_from_the_right_edge_runs_the_height_and_scrolls_down() {
        // stacked, or one screen held sideways: from the absolute bottom (the right edge)
        let panel = Rect::new(0.0, 0.0, 757.0, 538.0);
        let l = sheet(panel, Edge::Right, Grid { columns: 5, rows: 8 }, 48.0, true, 0.0);
        assert!((l.window.x + l.window.w - 757.0).abs() < 0.01, "meets the right edge: {l:?}");
        assert!(l.window.y <= SHEET_SIDE + 0.01 && l.window.y + l.window.h >= 538.0 - SHEET_SIDE - 0.01);
        assert!(l.window.w <= 757.0 * SHEET_SHARE + 0.01, "not the whole screen");
        // the rows that fit the height; more scroll
        assert!(l.rows >= 1 && l.content.y + l.content.h <= l.window.y + l.window.h + 0.01);
        assert!(max_scroll(&l, 60) > 0.0);
        // the left edge's sheet, likewise
        let left = sheet(panel, Edge::Left, Grid { columns: 5, rows: 8 }, 48.0, true, 0.0);
        assert!(left.window.x.abs() < 0.01);
    }

    #[test]
    fn the_status_bar_stays_clear() {
        // Folio's bar along the top (of the upper panel stacked, of both side by side)
        for (s, on, edge) in [(stacked(), "DSI-1", Edge::Right), (side(), "DSI-2", Edge::Bottom)] {
            for rows in [3, 8, 12] {
                let l = layout(&s, on, Grid { columns: 5, rows }, 48.0, true, edge);
                assert!(l.window.y >= TOP_BAR + MARGIN - 0.01, "{l:?}");
            }
        }
    }

    #[test]
    fn window_never_fills_the_display() {
        for (s, on, edge) in [(stacked(), "DSI-1", Edge::Right), (side(), "DSI-1", Edge::Bottom)] {
            let l = layout(&s, on, Grid { columns: 8, rows: 12 }, 56.0, true, edge);
            let (w, h) = if s.stacked { (757.0, 538.0 * 2.0 + 26.0) } else { (538.0, 757.0) };
            assert!(l.window.w <= w * MAX_SHARE + 0.5 && l.window.h <= h * MAX_SHARE + 0.5, "{l:?}");
            assert!(l.rows >= 1);
        }
    }

    #[test]
    fn scroll_clamps() {
        let l = layout(&side(), "DSI-1", Grid { columns: 4, rows: 6 }, 48.0, true, Edge::Bottom);
        let max = max_scroll(&l, 100);
        assert!(max > 0.0);
        assert_eq!(rest(&l, 100, -50.0), 0.0);
        assert_eq!(rest(&l, 100, 1e6), max);
        assert_eq!(rest(&l, 100, l.pitch * 2.4), l.pitch * 2.0);
        assert_eq!(max % l.pitch, 0.0, "rests on whole rows");
        // fewer apps than the window holds: no scrolling
        assert_eq!(max_scroll(&l, 3), 0.0);
        let shown = cells(&l, 3, 0.0);
        assert_eq!(shown.iter().map(|(i, _)| *i).collect::<Vec<_>>(), vec![0, 1, 2]);
    }

    #[test]
    fn search_matches_words_and_keywords() {
        let apps = vec![
            app("Text Editor", &["notepad"]),
            app("Télé", &[]),
            app("Files", &["folder"]),
            app("Secret", &[]),
        ];
        let hidden = vec!["secret.desktop".to_owned()];
        assert_eq!(search(&apps, &hidden, ""), vec![0, 1, 2]);
        assert_eq!(search(&apps, &hidden, "  "), vec![0, 1, 2]);
        assert_eq!(search(&apps, &hidden, "text ed"), vec![0]);
        assert_eq!(search(&apps, &hidden, "NOTE"), vec![0]);
        assert_eq!(search(&apps, &hidden, "tele"), vec![1]);
        assert_eq!(search(&apps, &hidden, "fold"), vec![2]);
        assert_eq!(search(&apps, &hidden, "secret"), vec![3]);
        assert!(search(&apps, &hidden, "zzz").is_empty());
    }

    #[test]
    fn keys_edit_the_query() {
        let label = |c: u32, shift: bool| match c {
            code::A => Some(if shift { "A" } else { "a" }.to_owned()),
            48 => Some(if shift { "B" } else { "b" }.to_owned()), // KEY_B
            code::SPACE => Some(" ".to_owned()),
            _ => None,
        };
        let mut q = String::new();
        assert_eq!(apply_keys(&mut q, &[(code::A, true), (code::A, false)], &label), Edit::Changed);
        let shifted_b = [(code::LEFTSHIFT, true), (48, true), (48, false), (code::LEFTSHIFT, false)];
        assert_eq!(apply_keys(&mut q, &shifted_b, &label), Edit::Changed);
        assert_eq!(q, "aB");
        assert_eq!(
            apply_keys(&mut q, &[(code::BACKSPACE, true), (code::BACKSPACE, false)], &label),
            Edit::Changed
        );
        assert_eq!(q, "a");
        assert_eq!(apply_keys(&mut q, &[(code::ENTER, true), (code::ENTER, false)], &label), Edit::Enter);
        assert_eq!(q, "a");
        assert_eq!(
            apply_keys(&mut q, &[(code::LEFTSHIFT, true), (code::LEFTSHIFT, false)], &label),
            Edit::None
        );
        let mut empty = String::new();
        assert_eq!(apply_keys(&mut empty, &[(code::BACKSPACE, true)], &label), Edit::None);
    }
}
