//! What Folio's dock, its app drawer and an icon's menu draw, and where they take touches
//! (pure: items for [`crate::paint`], hit areas, output-local logical px). Folio's Night
//! tokens: the dock and the drawer in Slab, buttons and the search field in Raised, secondary
//! things in Mist, text in Text.

use crate::apps::App;
use crate::dockmodel::Slot;
use crate::drawermodel::{self, Layout, Space};
use crate::look::{palette as pal, CORNER};
use crate::overview::Rect;
use crate::paint::Item;

/// The dock's glass: how much Slab over the blur behind it.
pub const GLASS: f32 = 0.62;
/// The drawer's glass (a little more: its labels sit on it).
pub const SHEET_GLASS: f32 = 0.74;
/// The dock's icons (logical px).
pub const DOCK_ICON: f64 = 40.0;
/// A label's text size.
pub const LABEL: f64 = 12.0;

/// What a touch is on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Hit {
    /// An app's icon (desktop ID, or an app_id).
    App(String),
    /// The drawer button.
    Drawer,
    /// The drawer's search field.
    Search,
    /// The drawer's window, away from an icon (it scrolls).
    Window,
    /// The dock's strip, away from an icon.
    Strip,
    /// The menu: pin to the dock.
    MenuPin(String),
    /// The menu: unpin.
    MenuUnpin(String),
    /// The menu: hide from the drawer.
    MenuHide(String),
    /// Nothing of the dock's or the drawer's.
    Outside,
}

/// The dock on `output`: its items and its hit areas (front first). `placed`: the slots'
/// places ([`crate::dockmodel::place`]); `strip`: its background pieces; `icon_key`: the
/// painter's image for an app.
pub fn dock(
    placed: &[(usize, String, Rect)],
    slots: &[Slot],
    strip: &[(String, Rect)],
    output: &str,
    icon_key: &dyn Fn(&str) -> String,
) -> (Vec<Item>, Vec<(Rect, Hit)>) {
    let mut items = Vec::new();
    let mut hits = Vec::new();
    let mut vertical = false;
    for (_, r) in strip.iter().filter(|(o, _)| o == output) {
        vertical = r.h > r.w;
        // glass: Slab over the blur of what is behind (crate::dockstate), as the keyboard's Glass
        items.push(Item::Box { rect: *r, radius: CORNER, fill: pal().surface, alpha: GLASS, edge: None });
    }
    for (i, _, r) in placed.iter().filter(|(_, o, _)| o == output) {
        let (cx, cy) = r.center();
        let icon = Rect::new(cx - DOCK_ICON / 2.0, cy - DOCK_ICON / 2.0, DOCK_ICON, DOCK_ICON);
        match slots.get(*i) {
            Some(Slot::App { id, open, .. }) => {
                items.push(Item::Image { rect: icon, key: icon_key(id) });
                if *open {
                    let dot = if vertical {
                        Rect::new(icon.x + icon.w + 3.0, cy - 3.0, 6.0, 6.0)
                    } else {
                        Rect::new(cx - 3.0, icon.y + icon.h + 3.0, 6.0, 6.0)
                    };
                    items.push(Item::Box {
                        rect: dot,
                        radius: 3.0,
                        fill: pal().muted,
                        alpha: 1.0,
                        edge: None,
                    });
                }
                hits.push((*r, Hit::App(id.clone())));
            }
            Some(Slot::Divider) => {
                let line = if vertical {
                    Rect::new(r.x + 14.0, cy - 1.0, r.w - 28.0, 2.0)
                } else {
                    Rect::new(cx - 1.0, r.y + 14.0, 2.0, r.h - 28.0)
                };
                items.push(Item::Box { rect: line, radius: 1.0, fill: pal().muted, alpha: 0.5, edge: None });
            }
            Some(Slot::Drawer) => {
                items.push(Item::Box {
                    rect: icon,
                    radius: CORNER,
                    fill: pal().raised,
                    alpha: 1.0,
                    edge: None,
                });
                // a 3 x 3 grid of dots: the apps
                for row in 0..3 {
                    for col in 0..3 {
                        let d =
                            Rect::new(cx - 13.0 + col as f64 * 10.0, cy - 13.0 + row as f64 * 10.0, 6.0, 6.0);
                        items.push(Item::Box {
                            rect: d,
                            radius: 1.5,
                            fill: pal().muted,
                            alpha: 1.0,
                            edge: None,
                        });
                    }
                }
                hits.push((*r, Hit::Drawer));
            }
            None => {}
        }
    }
    for (_, r) in strip.iter().filter(|(o, _)| o == output) {
        hits.push((*r, Hit::Strip));
    }
    (items, hits)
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
    /// The icons and labels (clipped to `clip`).
    pub grid: Vec<Item>,
    /// Where the grid shows (output-local).
    pub clip: Rect,
    /// Hit areas, front first.
    pub hits: Vec<(Rect, Hit)>,
}

/// What the drawer shows: the apps (in order), scrolled by `scroll`, the search text, the
/// labels on or off.
#[derive(Debug, Clone, Copy)]
pub struct Shown<'a> {
    /// The apps found.
    pub apps: &'a [&'a App],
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
    let Shown { apps, scroll, query, labels } = shown;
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
    let shadow = Rect::new(window.x, window.y + 6.0, window.w, window.h);
    v.frame.push(Item::Box {
        rect: shadow,
        radius: drawermodel::RADIUS,
        fill: pal().background,
        alpha: 0.2,
        edge: None,
    });
    v.frame.push(Item::Box {
        rect: window,
        radius: drawermodel::RADIUS,
        fill: pal().surface,
        alpha: SHEET_GLASS,
        edge: None,
    });
    let search = loc(l.search);
    if shows(&search) {
        v.frame.push(Item::Box { rect: search, radius: CORNER, fill: pal().raised, alpha: 1.0, edge: None });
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
        for (i, cell) in drawermodel::cells(l, apps.len(), scroll) {
            let cell = loc(cell);
            if !shows(&cell) {
                continue;
            }
            let app = apps[i];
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

/// An icon's menu by `at` (the icon, output-local) on a panel of `panel` size: Pin to dock or
/// Unpin, and in the drawer Hide.
pub fn menu(
    at: Rect,
    panel: (f64, f64),
    app: &str,
    pinned: bool,
    in_drawer: bool,
) -> (Vec<Item>, Vec<(Rect, Hit)>) {
    let mut rows = vec![if pinned {
        ("Unpin", Hit::MenuUnpin(app.to_owned()))
    } else {
        ("Pin to dock", Hit::MenuPin(app.to_owned()))
    }];
    if in_drawer {
        rows.push(("Hide", Hit::MenuHide(app.to_owned())));
    }
    let (card_w, row_h) = (168.0, 48.0);
    let card_h = rows.len() as f64 * row_h + 8.0;
    let (mut x, mut y);
    if at.x + at.w > panel.0 - 100.0 {
        // an icon at the right edge (the stacked dock): beside it
        x = at.x - card_w - 8.0;
        y = at.y + at.h / 2.0 - card_h / 2.0;
    } else {
        x = at.x + at.w / 2.0 - card_w / 2.0;
        y = at.y - card_h - 8.0;
        if y < 8.0 {
            y = at.y + at.h + 8.0;
        }
    }
    x = x.clamp(8.0, (panel.0 - card_w - 8.0).max(8.0));
    y = y.clamp(8.0, (panel.1 - card_h - 8.0).max(8.0));
    let card = Rect::new(x, y, card_w, card_h);
    let mut items = vec![
        Item::Box {
            rect: Rect::new(x, y + 4.0, card_w, card_h),
            radius: CORNER,
            fill: pal().background,
            alpha: 0.35,
            edge: None,
        },
        Item::Box { rect: card, radius: CORNER, fill: pal().raised, alpha: 1.0, edge: None },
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

/// `name` cut with an ellipsis to about `width` px of `size` px text.
pub fn cut(name: &str, width: f64, size: f64) -> String {
    // an average glyph is about 0.55 of the text's size wide
    let budget = (width / (size * 0.55)).floor().max(2.0) as usize;
    if name.chars().count() <= budget {
        return name.to_owned();
    }
    let kept: String = name.chars().take(budget - 1).collect();
    format!("{}…", kept.trim_end())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dockmodel::{self, Panel};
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

    type Placed = (Vec<(usize, String, Rect)>, Vec<(String, Rect)>);

    fn side_dock(slots: &[Slot]) -> Placed {
        let panels = [
            Panel { name: "DSI-1".into(), rect: Rect::new(0.0, 0.0, 538.0, 757.0), edge: Edge::Bottom },
            Panel { name: "DSI-2".into(), rect: Rect::new(538.0, 0.0, 538.0, 757.0), edge: Edge::Bottom },
        ];
        (dockmodel::place(&panels, 26.0, slots), dockmodel::strip(&panels, 26.0, slots))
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

    #[test]
    fn long_names_are_cut() {
        let long = "A Very Long Application Name That Goes On And On";
        let cut_name = cut(long, 80.0, LABEL);
        assert!(cut_name.ends_with('…'), "{cut_name}");
        assert!(cut_name.chars().count() < long.chars().count());
        assert_eq!(cut("Files", 80.0, LABEL), "Files");
        // and in the drawer's labels
        let s = drawermodel::space(&[("DSI-1".into(), Rect::new(0.0, 0.0, 538.0, 757.0))], 26.0);
        let l = drawermodel::layout(&s, "DSI-1", Grid { columns: 4, rows: 6 }, 48.0, true, Edge::Bottom);
        let a = app("a.desktop", long);
        let v = drawer(&s, &l, Shown { apps: &[&a], scroll: 0.0, query: "", labels: true }, "DSI-1", &key);
        let label = texts(&v.grid).pop().unwrap();
        assert!(label.ends_with('…'));
        assert!(label.chars().count() as f64 * LABEL * 0.55 <= l.cell.0 + LABEL);
    }

    #[test]
    fn labels_off_draws_no_text() {
        let s = drawermodel::space(&[("DSI-1".into(), Rect::new(0.0, 0.0, 538.0, 757.0))], 26.0);
        let l = drawermodel::layout(&s, "DSI-1", Grid { columns: 4, rows: 6 }, 48.0, false, Edge::Bottom);
        let (a, b) = (app("a.desktop", "Alpha"), app("b.desktop", "Beta"));
        let v =
            drawer(&s, &l, Shown { apps: &[&a, &b], scroll: 0.0, query: "", labels: false }, "DSI-1", &key);
        assert!(texts(&v.grid).is_empty());
        assert_eq!(v.grid.iter().filter(|i| matches!(i, Item::Image { .. })).count(), 2);
        // the search field says what it is for, or what is typed
        assert_eq!(texts(&v.frame), vec!["Search apps".to_owned()]);
        let typed =
            drawer(&s, &l, Shown { apps: &[&a], scroll: 0.0, query: "al", labels: false }, "DSI-1", &key);
        assert_eq!(texts(&typed.frame), vec!["al".to_owned()]);
    }

    #[test]
    fn menu_offers_unpin_for_pinned() {
        let at = Rect::new(400.0, 600.0, 52.0, 60.0);
        let (_, hits) = menu(at, (538.0, 757.0), "a.desktop", true, false);
        let kinds: Vec<Hit> = hits.iter().map(|(_, h)| h.clone()).collect();
        assert_eq!(kinds, vec![Hit::MenuUnpin("a.desktop".into())]);
        let (items, hits) = menu(at, (538.0, 757.0), "a.desktop", false, true);
        let kinds: Vec<Hit> = hits.iter().map(|(_, h)| h.clone()).collect();
        assert_eq!(kinds, vec![Hit::MenuPin("a.desktop".into()), Hit::MenuHide("a.desktop".into())]);
        assert_eq!(texts(&items), vec!["Pin to dock".to_owned(), "Hide".to_owned()]);
        // on the panel, whatever the icon's place
        for (r, _) in &hits {
            assert!(r.x >= 0.0 && r.y >= 0.0 && r.x + r.w <= 538.0 && r.y + r.h <= 757.0, "{r:?}");
        }
    }

    #[test]
    fn hits_are_where_the_icons_are() {
        let slots = vec![Slot::App { id: "a.desktop".into(), open: false, pinned: true }, Slot::Drawer];
        let (placed, strip) = side_dock(&slots);
        let (_, hits) = dock(&placed, &slots, &strip, "DSI-1", &key);
        let (_, _, r) = placed.iter().find(|(i, o, _)| *i == 0 && o == "DSI-1").unwrap();
        let (cx, cy) = r.center();
        assert_eq!(hit(&hits, cx, cy), Hit::App("a.desktop".into()));
        assert_eq!(hit(&hits, 10.0, 10.0), Hit::Outside);
        let (_, hits2) = dock(&placed, &slots, &strip, "DSI-2", &key);
        let (_, _, r2) = placed.iter().find(|(i, _, _)| *i == 1).unwrap();
        let (cx, cy) = r2.center();
        assert_eq!(hit(&hits2, cx, cy), Hit::Drawer);
        // the drawer: an icon's cell, the search field, the window around them
        let s = drawermodel::space(&[("DSI-1".into(), Rect::new(0.0, 0.0, 538.0, 757.0))], 26.0);
        let l = drawermodel::layout(&s, "DSI-1", Grid { columns: 4, rows: 6 }, 48.0, true, Edge::Bottom);
        let a = app("a.desktop", "Alpha");
        let v = drawer(&s, &l, Shown { apps: &[&a], scroll: 0.0, query: "", labels: true }, "DSI-1", &key);
        let (_, cell) = drawermodel::cells(&l, 1, 0.0)[0];
        assert_eq!(hit(&v.hits, cell.x + cell.w / 2.0, cell.y + 20.0), Hit::App("a.desktop".into()));
        assert_eq!(hit(&v.hits, l.search.x + 5.0, l.search.y + 5.0), Hit::Search);
        assert_eq!(hit(&v.hits, l.window.x + 2.0, l.window.y + l.window.h - 2.0), Hit::Window);
        assert_eq!(hit(&v.hits, 1.0, 1.0), Hit::Outside);
    }

    #[test]
    fn open_apps_get_a_dot() {
        let shut = vec![Slot::App { id: "a.desktop".into(), open: false, pinned: true }, Slot::Drawer];
        let open = vec![Slot::App { id: "a.desktop".into(), open: true, pinned: true }, Slot::Drawer];
        let mist_boxes = |slots: &Vec<Slot>| {
            let (placed, strip) = side_dock(slots);
            let (items, _) = dock(&placed, slots, &strip, "DSI-1", &key);
            items.iter().filter(|i| matches!(i, Item::Box { fill, .. } if *fill == pal().muted)).count()
        };
        assert_eq!(mist_boxes(&open), mist_boxes(&shut) + 1);
    }
}
