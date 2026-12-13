//! What Folio's app drawer and an icon's menu draw, and where they take touches (pure: items
//! for [`crate::paint`], hit areas, output-local logical px), in the interface's colours
//! ([`crate::look`]): the drawer in Surface, the search field and the menu in Raised, text in
//! Text. (The file kept its name from the dock, which the owner removed on 2026-11-21: the
//! drawer's favourites took its place.)

use crate::apps::App;
use crate::drawermodel::{self, Layout, Space};
use crate::look::{palette as pal, CORNER};
use crate::material::Skin;
use crate::overview::Rect;
use crate::paint::Item;

/// The drawer's glass: how much Surface over the blur behind it.
pub const SHEET_GLASS: f32 = 0.74;

/// How opaque the drawer is in `theme` with the colours `p`: more in the dark, where a bright
/// window behind it turns the glass to mud.
fn sheet_alpha(theme: crate::look::Theme, p: &crate::look::Palette) -> f32 {
    match (theme.glass(), p.is_light()) {
        (false, _) => 1.0,
        (true, true) => SHEET_GLASS,
        (true, false) => 0.86,
    }
}
/// A label's text size.
pub const LABEL: f64 = 12.0;

/// What a touch is on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Hit {
    /// An app's icon (its desktop ID).
    App(String),
    /// The drawer's search field.
    Search,
    /// The drawer's window, away from an icon (it scrolls).
    Window,
    /// The menu: add to the favourites.
    MenuPin(String),
    /// The menu: take out of the favourites.
    MenuUnpin(String),
    /// The menu: hide from the drawer.
    MenuHide(String),
    /// Nothing of the drawer's.
    Outside,
}

/// Whether a rectangle shows on a panel of size `w` x `h` (its own coordinates).
fn on_panel(r: &Rect, w: f64, h: f64) -> bool {
    r.x < w && r.y < h && r.x + r.w > 0.0 && r.y + r.h > 0.0
}

/// The drawer on one output.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DrawerView {
    /// The window, its shadow, the search field (unclipped).
    pub frame: Vec<Item>,
    /// The icons and labels, the favourites' line (clipped to `clip`).
    pub grid: Vec<Item>,
    /// Where the grid shows (output-local).
    pub clip: Rect,
    /// Hit areas, front first.
    pub hits: Vec<(Rect, Hit)>,
}

/// What the drawer shows: its slots in order (an app, or a gap that ends the favourites' last
/// row), how many of them are the favourites' (whole rows: a line under them), scrolled by
/// `scroll`, the search text, the labels on or off.
#[derive(Debug, Clone, Copy)]
pub struct Shown<'a> {
    /// The slots.
    pub apps: &'a [Option<&'a App>],
    /// The favourites' slots at the start (with their row's gaps).
    pub favourites: usize,
    /// How far the grid is scrolled.
    pub scroll: f64,
    /// The search text.
    pub query: &'a str,
    /// Names under the icons.
    pub labels: bool,
}

/// The drawer on `output`.
pub fn drawer(
    space: &Space,
    l: &Layout,
    shown: Shown,
    output: &str,
    icon_key: &dyn Fn(&str) -> String,
) -> DrawerView {
    let Shown { apps, favourites, scroll, query, labels } = shown;
    let Some((_, dev, _)) = space.panels.iter().find(|(name, _, _)| name == output) else {
        return DrawerView::default();
    };
    let Some((_, _, window_part)) =
        drawermodel::to_local(space, l.window).into_iter().find(|(o, _, _)| o == output)
    else {
        return DrawerView::default();
    };
    let loc = |r: Rect| Rect::new(r.x - dev.x, r.y - dev.y, r.w, r.h);
    let shows = |r: &Rect| on_panel(r, dev.w, dev.h);
    let mut v = DrawerView::default();
    let window = loc(l.window);
    v.frame.push(Item::Shadow { rect: window, radius: drawermodel::RADIUS, soft: 22.0, alpha: 0.26 });
    v.frame.push(Item::Box {
        rect: window,
        radius: drawermodel::RADIUS,
        fill: pal().surface,
        alpha: sheet_alpha(crate::look::theme(), &pal()),
        edge: None,
        skin: Skin::Sheet,
    });
    let search = loc(l.search);
    if shows(&search) {
        v.frame.push(Item::Box {
            rect: search,
            radius: CORNER,
            fill: pal().raised,
            alpha: 1.0,
            edge: None,
            skin: Skin::Well,
        });
        let (text, colour) = if query.is_empty() {
            ("Search apps".to_owned(), pal().muted)
        } else {
            (query.to_owned(), pal().text)
        };
        v.frame.push(Item::Text { rect: search, text, size: 15.0, colour });
    }
    if let Some((_, _, clip)) =
        drawermodel::to_local(space, l.content).into_iter().find(|(o, _, _)| o == output)
    {
        v.clip = clip;
        let cells = drawermodel::cells(l, apps.len(), scroll);
        // the favourites' line: between their last row and the first of every app
        if favourites > 0 && favourites < apps.len() {
            if let Some((_, first)) = cells.iter().find(|(i, _)| *i == favourites) {
                let first = loc(*first);
                let line =
                    Rect::new(clip.x + 8.0, first.y - drawermodel::SPACING / 2.0 - 0.5, clip.w - 16.0, 1.0);
                v.grid.push(Item::Box {
                    rect: line,
                    radius: 0.0,
                    fill: pal().muted,
                    alpha: 0.35,
                    edge: None,
                    skin: Skin::Plain,
                });
            }
        }
        for (i, cell) in cells {
            let cell = loc(cell);
            if !shows(&cell) {
                continue;
            }
            let Some(app) = apps[i] else {
                continue;
            };
            let icon = Rect::new(cell.x + (cell.w - l.icon) / 2.0, cell.y + 8.0, l.icon, l.icon);
            v.grid.push(Item::Image { rect: icon, key: icon_key(&app.id) });
            if labels {
                let label = Rect::new(cell.x, icon.y + icon.h + 4.0, cell.w, 14.0);
                v.grid.push(Item::Text {
                    rect: label,
                    text: cut(&app.name, cell.w - 6.0, LABEL),
                    size: LABEL,
                    colour: pal().text,
                });
            }
            // the part of the cell inside the grid's clip takes the touch
            let x0 = cell.x.max(clip.x);
            let y0 = cell.y.max(clip.y);
            let x1 = (cell.x + cell.w).min(clip.x + clip.w);
            let y1 = (cell.y + cell.h).min(clip.y + clip.h);
            if x1 > x0 && y1 > y0 {
                v.hits.push((Rect::new(x0, y0, x1 - x0, y1 - y0), Hit::App(app.id.clone())));
            }
        }
    }
    if shows(&search) {
        v.hits.push((search, Hit::Search));
    }
    v.hits.push((window_part, Hit::Window));
    v
}

/// An icon's menu by `at` (the icon, output-local) on a panel of `panel` size: add to or take
/// out of the favourites (`favourite`: it is one), and hide.
pub fn menu(at: Rect, panel: (f64, f64), app: &str, favourite: bool) -> (Vec<Item>, Vec<(Rect, Hit)>) {
    let rows = vec![
        if favourite {
            ("Remove from favourites", Hit::MenuUnpin(app.to_owned()))
        } else {
            ("Add to favourites", Hit::MenuPin(app.to_owned()))
        },
        ("Hide", Hit::MenuHide(app.to_owned())),
    ];
    let (card_w, row_h) = (216.0, 48.0);
    let card_h = rows.len() as f64 * row_h + 8.0;
    let mut x = at.x + at.w / 2.0 - card_w / 2.0;
    let mut y = at.y - card_h - 8.0;
    if y < 8.0 {
        y = at.y + at.h + 8.0;
    }
    x = x.clamp(8.0, (panel.0 - card_w - 8.0).max(8.0));
    y = y.clamp(8.0, (panel.1 - card_h - 8.0).max(8.0));
    let card = Rect::new(x, y, card_w, card_h);
    let mut items = vec![
        Item::Shadow { rect: card, radius: CORNER, soft: 14.0, alpha: 0.24 },
        Item::Box {
            rect: card,
            radius: CORNER,
            fill: pal().raised,
            alpha: 1.0,
            edge: None,
            skin: Skin::Sheet,
        },
    ];
    let mut hits = Vec::new();
    for (n, (label, hit)) in rows.into_iter().enumerate() {
        let r = Rect::new(x, y + 4.0 + n as f64 * row_h, card_w, row_h);
        items.push(Item::Text { rect: r, text: label.to_owned(), size: 15.0, colour: pal().text });
        hits.push((r, hit));
    }
    (items, hits)
}

/// The front-most hit at `(x, y)`.
pub fn hit(hits: &[(Rect, Hit)], x: f64, y: f64) -> Hit {
    hits.iter().find(|(r, _)| r.contains(x, y)).map(|(_, h)| h.clone()).unwrap_or(Hit::Outside)
}

/// `name` cut with an ellipsis to `width` px of `size` px text in the theme's type (without its
/// fonts: by an average letter, about 0.55 of the text's size wide).
pub fn cut(name: &str, width: f64, size: f64) -> String {
    cut_by(name, width, |t| {
        crate::glyphs::width(t, size).unwrap_or_else(|| t.chars().count() as f64 * size * 0.55)
    })
}

/// `name` cut with an ellipsis to `width` as `measure` has it.
fn cut_by(name: &str, width: f64, measure: impl Fn(&str) -> f64) -> String {
    if measure(name) <= width {
        return name.to_owned();
    }
    let room = width - measure("…");
    let mut kept = String::new();
    let mut used = 0.0;
    for c in name.chars() {
        used += measure(c.encode_utf8(&mut [0; 4]));
        if used > room && !kept.is_empty() {
            break;
        }
        kept.push(c);
    }
    format!("{}…", kept.trim_end())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dockprefs::Grid;
    use crate::gesture::Edge;

    fn key(id: &str) -> String {
        format!("icon/{id}")
    }

    fn app(id: &str, name: &str) -> App {
        App {
            id: id.into(),
            path: "/x".into(),
            name: name.into(),
            icon: None,
            keywords: vec![],
            wm_class: None,
            exec: None,
        }
    }

    fn texts(items: &[Item]) -> Vec<String> {
        items
            .iter()
            .filter_map(|i| match i {
                Item::Text { text, .. } => Some(text.clone()),
                _ => None,
            })
            .collect()
    }

    fn one_panel(labels: bool) -> (Space, Layout) {
        let panel = Rect::new(0.0, 0.0, 538.0, 757.0);
        let s = drawermodel::space(&[("DSI-1".into(), panel)], 26.0);
        let l = drawermodel::sheet(panel, Edge::Bottom, Grid { columns: 4, rows: 6 }, 48.0, labels, 0.0);
        (s, l)
    }

    fn shown<'a>(apps: &'a [Option<&'a App>], favourites: usize, query: &'a str, labels: bool) -> Shown<'a> {
        Shown { apps, favourites, scroll: 0.0, query, labels }
    }

    #[test]
    fn a_name_is_cut_by_how_wide_it_is() {
        // an i is a third of an m: as many letters, one fits and the other does not
        let measure = |t: &str| t.chars().map(|c| if c == 'i' { 4.0 } else { 12.0 }).sum::<f64>();
        assert_eq!(cut_by("iiiiiiiiii", 60.0, measure), "iiiiiiiiii");
        assert_eq!(cut_by("mmmmmmmmmm", 60.0, measure), "mmmm…");
        assert!(measure(&cut_by("mmmmmmmmmm", 60.0, measure)) <= 60.0);
        assert_eq!(cut_by("mm", 5.0, measure), "m…", "never nothing at all");
    }

    #[test]
    fn long_names_are_cut() {
        let long = "A Very Long Application Name That Goes On And On";
        let cut_name = cut(long, 80.0, LABEL);
        assert!(cut_name.ends_with('…'), "{cut_name}");
        assert!(cut_name.chars().count() < long.chars().count());
        assert_eq!(cut("Files", 80.0, LABEL), "Files");
        // and in the drawer's labels
        let (s, l) = one_panel(true);
        let a = app("a.desktop", long);
        let v = drawer(&s, &l, shown(&[Some(&a)], 0, "", true), "DSI-1", &key);
        let label = texts(&v.grid).pop().unwrap();
        assert!(label.ends_with('…'));
        assert!(label.chars().count() as f64 * LABEL * 0.55 <= l.cell.0 + LABEL);
    }

    #[test]
    fn labels_off_draws_no_text() {
        let (s, l) = one_panel(false);
        let (a, b) = (app("a.desktop", "Alpha"), app("b.desktop", "Beta"));
        let v = drawer(&s, &l, shown(&[Some(&a), Some(&b)], 0, "", false), "DSI-1", &key);
        assert!(texts(&v.grid).is_empty());
        assert_eq!(v.grid.iter().filter(|i| matches!(i, Item::Image { .. })).count(), 2);
        // the search field says what it is for, or what is typed
        assert_eq!(texts(&v.frame), vec!["Search apps".to_owned()]);
        let typed = drawer(&s, &l, shown(&[Some(&a)], 0, "al", false), "DSI-1", &key);
        assert_eq!(texts(&typed.frame), vec!["al".to_owned()]);
    }

    #[test]
    fn favourites_come_first_with_a_line_under_them() {
        let (s, l) = one_panel(true);
        let (a, b, c) = (app("a.desktop", "Alpha"), app("b.desktop", "Beta"), app("c.desktop", "Gamma"));
        // one favourite, its row ended by gaps (four across), then every app
        let slots = [Some(&a), None, None, None, Some(&b), Some(&c)];
        let v = drawer(&s, &l, shown(&slots, 4, "", true), "DSI-1", &key);
        assert_eq!(v.grid.iter().filter(|i| matches!(i, Item::Image { .. })).count(), 3);
        let cells = drawermodel::cells(&l, slots.len(), 0.0);
        let row2 = cells[4].1;
        let line = v
            .grid
            .iter()
            .find_map(|i| match i {
                Item::Box { rect, .. } if rect.h <= 1.0 => Some(*rect),
                _ => None,
            })
            .expect("a line under the favourites");
        assert!(line.y < row2.y && line.y > cells[0].1.y + cells[0].1.h, "{line:?}");
        // the gaps take no touch; the favourite is first
        let apps: Vec<Hit> =
            v.hits.iter().filter(|(_, h)| matches!(h, Hit::App(_))).map(|(_, h)| h.clone()).collect();
        assert_eq!(
            apps,
            vec![Hit::App("a.desktop".into()), Hit::App("b.desktop".into()), Hit::App("c.desktop".into())]
        );
        // no favourites: no line
        let plain = drawer(&s, &l, shown(&[Some(&b), Some(&c)], 0, "", true), "DSI-1", &key);
        assert!(!plain.grid.iter().any(|i| matches!(i, Item::Box { .. })));
    }

    #[test]
    fn menu_adds_or_removes_a_favourite() {
        let at = Rect::new(400.0, 600.0, 52.0, 60.0);
        let (items, hits) = menu(at, (538.0, 757.0), "a.desktop", true);
        let kinds: Vec<Hit> = hits.iter().map(|(_, h)| h.clone()).collect();
        assert_eq!(kinds, vec![Hit::MenuUnpin("a.desktop".into()), Hit::MenuHide("a.desktop".into())]);
        assert_eq!(texts(&items), vec!["Remove from favourites".to_owned(), "Hide".to_owned()]);
        let (items, hits) = menu(at, (538.0, 757.0), "a.desktop", false);
        let kinds: Vec<Hit> = hits.iter().map(|(_, h)| h.clone()).collect();
        assert_eq!(kinds, vec![Hit::MenuPin("a.desktop".into()), Hit::MenuHide("a.desktop".into())]);
        assert_eq!(texts(&items), vec!["Add to favourites".to_owned(), "Hide".to_owned()]);
        // on the panel, whatever the icon's place
        for (r, _) in &hits {
            assert!(r.x >= 0.0 && r.y >= 0.0 && r.x + r.w <= 538.0 && r.y + r.h <= 757.0, "{r:?}");
        }
    }

    #[test]
    fn hits_are_where_the_icons_are() {
        let (s, l) = one_panel(true);
        let a = app("a.desktop", "Alpha");
        let v = drawer(&s, &l, shown(&[Some(&a)], 0, "", true), "DSI-1", &key);
        let (_, cell) = drawermodel::cells(&l, 1, 0.0)[0];
        assert_eq!(hit(&v.hits, cell.x + cell.w / 2.0, cell.y + 20.0), Hit::App("a.desktop".into()));
        assert_eq!(hit(&v.hits, l.search.x + 5.0, l.search.y + 5.0), Hit::Search);
        assert_eq!(hit(&v.hits, l.window.x + 2.0, l.window.y + l.window.h - 2.0), Hit::Window);
        assert_eq!(hit(&v.hits, 1.0, 1.0), Hit::Outside);
    }
}
