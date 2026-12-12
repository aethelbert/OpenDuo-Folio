//! What Folio's notification shade draws on a panel, and where it takes touches (pure;
//! output-local logical px). Mockup board 9 as Folio's GTK shade had it, in the glass of the
//! dock and the drawer: the notes face (the time and date, the notifications, what plays) and the settings face (the gear, brightness, every setting as a tile).

use crate::look::{palette as pal, CORNER};
use crate::overview::Rect;
use crate::paint::Item;
use crate::shademodel::{self, Face, Note, Readings};

/// The glass: Slab over the blur behind.
pub const GLASS: f32 = 0.78;

/// The side margins.
pub const PAD: f64 = 20.0;
/// The header's band (the time, the date, the gear).
pub const HEAD: f64 = 72.0;

/// What a touch is on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Hit {
    /// A setting tile.
    Setting(String),
    /// A notification card (opens it).
    Note(u32),
    /// A card's ×.
    Dismiss(u32),
    /// A card's own button.
    Action(u32, String),
    /// Clear all.
    Clear,
    /// The gear: Settings.
    Gear,
    /// The brightness slider.
    Brightness,
    /// Automatic brightness.
    Auto,
    /// Play or pause.
    PlayPause,
    /// Below the cards or the tiles: closes the shade.
    Below,
    /// Anywhere else on the shade (nothing).
    Body,
}

/// What the shade shows on one panel.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct View {
    /// The glass, the header, or the brightness and the tiles (unclipped).
    pub items: Vec<Item>,
    /// The notes face's cards and the media card, scrolled (clipped to `list_clip`).
    pub list: Vec<Item>,
    /// Where the list shows.
    pub list_clip: Rect,
    /// The list's whole height (scrolling: up to `list_height - list_clip.h`).
    pub list_height: f64,
    /// Hit areas, front first.
    pub hits: Vec<(Rect, Hit)>,
}

/// What the view is made from.
#[derive(Debug, Clone, Copy)]
pub struct Input<'a> {
    /// The readings.
    pub readings: &'a Readings,
    /// The notifications, newest first.
    pub notes: &'a [Note],
    /// The time ("14:05").
    pub time: &'a str,
    /// The date line ("Sat 21 Nov · 88%").
    pub date: &'a str,
}

/// The shade on a panel of `size` showing `face`; `single`: the only panel lit (the notes face
/// offers the second pull); `show_time`: this panel shows the time; `scroll`: the list's;
/// `icon_key(name, tint)`: the painter's image for an icon.
pub fn view(
    input: Input,
    face: Face,
    size: (f64, f64),
    single: bool,
    show_time: bool,
    scroll: f64,
    icon_key: &dyn Fn(&str, Option<[u8; 3]>) -> String,
) -> View {
    let (w, h) = size;
    let mut v = View::default();
    // the glass over the whole panel
    v.items.push(Item::Box {
        rect: Rect::new(0.0, 0.0, w, h),
        radius: 0.0,
        fill: pal().surface,
        alpha: GLASS,
        edge: None,
    });
    // the header: the time (one panel), the date line, the gear on the settings face
    let mut x = PAD;
    if show_time {
        v.items.push(Item::Label {
            rect: Rect::new(PAD, 16.0, 140.0, 44.0),
            text: input.time.into(),
            size: 34.0,
            colour: pal().text,
        });
        x = PAD + 120.0;
    }
    match face {
        Face::Notes => v.items.push(Item::Label {
            rect: Rect::new(x, 26.0, (w - x - PAD).max(0.0), 26.0),
            text: crate::dockview::cut(input.date, w - x - PAD, 14.0),
            size: 14.0,
            colour: pal().muted,
        }),
        Face::Settings => {
            let gear = Rect::new(w - PAD - 44.0, 16.0, 44.0, 44.0);
            v.items.push(Item::Box {
                rect: gear,
                radius: CORNER,
                fill: pal().raised,
                alpha: 1.0,
                edge: None,
            });
            v.items.push(Item::Image {
                rect: centred(gear, 22.0),
                key: icon_key("preferences-system-symbolic", Some(pal().tint())),
            });
            v.hits.push((gear, Hit::Gear));
        }
    }
    match face {
        Face::Notes => notes_face(&mut v, input, (w, h), single, scroll, icon_key),
        Face::Settings => settings_face(&mut v, input.readings, (w, h), icon_key),
    }
    v.hits.push((Rect::new(0.0, 0.0, w, h), Hit::Body));
    v
}

/// A square of side `side` in the middle of `r`.
fn centred(r: Rect, side: f64) -> Rect {
    let (cx, cy) = r.center();
    Rect::new(cx - side / 2.0, cy - side / 2.0, side, side)
}

/// `r` cut to `clip`, or None when nothing is left.
fn within(r: Rect, clip: Rect) -> Option<Rect> {
    let x0 = r.x.max(clip.x);
    let y0 = r.y.max(clip.y);
    let x1 = (r.x + r.w).min(clip.x + clip.w);
    let y1 = (r.y + r.h).min(clip.y + clip.h);
    (x1 > x0 && y1 > y0).then(|| Rect::new(x0, y0, x1 - x0, y1 - y0))
}

fn notes_face(
    v: &mut View,
    input: Input,
    (w, h): (f64, f64),
    single: bool,
    scroll: f64,
    icon_key: &dyn Fn(&str, Option<[u8; 3]>) -> String,
) {
    // the heading and Clear all (every setting is a tile on the settings face: none here)
    let mut y = HEAD + 8.0;
    v.items.push(Item::Label {
        rect: Rect::new(PAD, y, 200.0, 24.0),
        text: "NOTIFICATIONS".into(),
        size: 12.0,
        colour: pal().muted,
    });
    if !input.notes.is_empty() {
        let clear = Rect::new(w - PAD - 96.0, y - 4.0, 96.0, 32.0);
        v.items.push(Item::Box { rect: clear, radius: CORNER, fill: pal().raised, alpha: 1.0, edge: None });
        v.items.push(Item::Text { rect: clear, text: "Clear all".into(), size: 13.0, colour: pal().text });
        v.hits.push((clear, Hit::Clear));
    }
    y += 36.0;
    // one panel: the second pull is offered at the bottom
    let footer = if single { 36.0 } else { 0.0 };
    if single {
        v.items.push(Item::Text {
            rect: Rect::new(0.0, h - 32.0, w, 20.0),
            text: "pull again for every setting".into(),
            size: 12.0,
            colour: pal().muted,
        });
    }
    let clip = Rect::new(PAD - 4.0, y, w - 2.0 * (PAD - 4.0), (h - y - footer - 8.0).max(0.0));
    v.list_clip = clip;
    let top = clip.y - scroll;
    let mut cy = top;
    let text_w = |inset: f64| (clip.w - inset - 12.0).max(10.0);
    if input.notes.is_empty() {
        v.list.push(Item::Label {
            rect: Rect::new(clip.x + 4.0, cy + 8.0, clip.w, 24.0),
            text: "No notifications".into(),
            size: 15.0,
            colour: pal().muted,
        });
        cy += 40.0;
    }
    let mut list_hits = Vec::new();
    for n in input.notes {
        let has_body = !n.body.is_empty();
        let card_h = 12.0
            + 18.0
            + 4.0
            + 22.0
            + if has_body { 20.0 } else { 0.0 }
            + if n.actions.is_empty() { 0.0 } else { 44.0 }
            + 12.0;
        let card = Rect::new(clip.x, cy, clip.w, card_h);
        v.list.push(Item::Box { rect: card, radius: CORNER, fill: pal().raised, alpha: 0.9, edge: None });
        if let Some(icon) = &n.icon {
            v.list.push(Item::Image {
                rect: Rect::new(card.x + 12.0, cy + 12.0, 28.0, 28.0),
                key: icon_key(icon, None),
            });
        }
        v.list.push(Item::Label {
            rect: Rect::new(card.x + 50.0, cy + 12.0, text_w(50.0 + 90.0), 18.0),
            text: crate::dockview::cut(&n.app, text_w(140.0), 12.0),
            size: 12.0,
            colour: pal().muted,
        });
        v.list.push(Item::Text {
            rect: Rect::new(card.x + card.w - 84.0, cy + 12.0, 44.0, 18.0),
            text: n.time.clone(),
            size: 12.0,
            colour: pal().muted,
        });
        let dismiss = Rect::new(card.x + card.w - 40.0, cy + 4.0, 36.0, 36.0);
        v.list.push(Item::Text { rect: dismiss, text: "×".into(), size: 20.0, colour: pal().muted });
        v.list.push(Item::Label {
            rect: Rect::new(card.x + 50.0, cy + 34.0, text_w(50.0), 22.0),
            text: crate::dockview::cut(&n.summary, text_w(50.0), 15.0),
            size: 15.0,
            colour: pal().text,
        });
        if has_body {
            v.list.push(Item::Label {
                rect: Rect::new(card.x + 50.0, cy + 56.0, text_w(50.0), 20.0),
                text: crate::dockview::cut(&n.body, text_w(50.0), 13.0),
                size: 13.0,
                colour: pal().muted,
            });
        }
        let mut hits = vec![(dismiss, Hit::Dismiss(n.id))];
        if !n.actions.is_empty() {
            let count = n.actions.len() as f64;
            let aw = ((card.w - 50.0 - 12.0 - (count - 1.0) * 8.0) / count).min(120.0);
            let ay = cy + card_h - 12.0 - 36.0;
            for (i, (key, label)) in n.actions.iter().enumerate() {
                let r = Rect::new(card.x + 50.0 + i as f64 * (aw + 8.0), ay, aw, 36.0);
                v.list.push(Item::Box {
                    rect: r,
                    radius: CORNER,
                    fill: pal().surface,
                    alpha: 1.0,
                    edge: None,
                });
                v.list.push(Item::Text {
                    rect: r,
                    text: crate::dockview::cut(label, aw - 12.0, 13.0),
                    size: 13.0,
                    colour: pal().text,
                });
                hits.push((r, Hit::Action(n.id, key.clone())));
            }
        }
        hits.push((card, Hit::Note(n.id)));
        list_hits.extend(hits);
        cy += card_h + 10.0;
    }
    if let Some(p) = &input.readings.player {
        let card = Rect::new(clip.x, cy, clip.w, 76.0);
        v.list.push(Item::Box { rect: card, radius: CORNER, fill: pal().raised, alpha: 0.9, edge: None });
        v.list.push(Item::Box {
            rect: Rect::new(card.x + 12.0, cy + 14.0, 48.0, 48.0),
            radius: CORNER,
            fill: pal().attention,
            alpha: 1.0,
            edge: None,
        });
        let tw = (card.w - 72.0 - 64.0).max(10.0);
        v.list.push(Item::Label {
            rect: Rect::new(card.x + 72.0, cy + 14.0, tw, 22.0),
            text: crate::dockview::cut(&p.title, tw, 15.0),
            size: 15.0,
            colour: pal().text,
        });
        let track = Rect::new(card.x + 72.0, cy + 48.0, tw, 4.0);
        v.list.push(Item::Box { rect: track, radius: 2.0, fill: pal().surface, alpha: 1.0, edge: None });
        let done = Rect::new(track.x, track.y, track.w * p.progress.clamp(0.0, 1.0), 4.0);
        v.list.push(Item::Box { rect: done, radius: 2.0, fill: pal().accent, alpha: 1.0, edge: None });
        let play = Rect::new(card.x + card.w - 56.0, cy + 16.0, 44.0, 44.0);
        v.list.push(Item::Box { rect: play, radius: CORNER, fill: pal().surface, alpha: 1.0, edge: None });
        let icon = if p.playing { "media-playback-pause-symbolic" } else { "media-playback-start-symbolic" };
        v.list.push(Item::Image { rect: centred(play, 22.0), key: icon_key(icon, Some(pal().tint())) });
        list_hits.push((play, Hit::PlayPause));
        cy += 76.0 + 10.0;
    }
    v.list_height = cy - top;
    // the list's touches only where it shows
    v.hits.extend(list_hits.into_iter().filter_map(|(r, hit)| within(r, clip).map(|r| (r, hit))));
    // below the cards: closes
    let end = (cy - 10.0).max(clip.y);
    if end < h {
        v.hits.push((Rect::new(0.0, end, w, h - end), Hit::Below));
    }
}

fn settings_face(
    v: &mut View,
    r: &Readings,
    (w, h): (f64, f64),
    icon_key: &dyn Fn(&str, Option<[u8; 3]>) -> String,
) {
    let mut y = HEAD + 8.0;
    // brightness: a slider and "auto"
    let row = Rect::new(PAD - 4.0, y, w - 2.0 * (PAD - 4.0), 56.0);
    let dim = if r.brightness.is_some() { 1.0 } else { 0.4 };
    v.items.push(Item::Box { rect: row, radius: CORNER, fill: pal().raised, alpha: dim, edge: None });
    v.items.push(Item::Image {
        rect: Rect::new(PAD + 8.0, y + 16.0, 24.0, 24.0),
        key: icon_key("display-brightness-symbolic", Some(pal().tint())),
    });
    v.items.push(Item::Label {
        rect: Rect::new(PAD + 40.0, y + 16.0, 100.0, 24.0),
        text: "Brightness".into(),
        size: 14.0,
        colour: pal().text,
    });
    let (x0, x1) = (PAD + 150.0, w - PAD - 88.0);
    let track = Rect::new(x0, y + 26.0, (x1 - x0).max(10.0), 4.0);
    let pct = r.brightness.unwrap_or(50).clamp(1, 100) as f64 / 100.0;
    v.items.push(Item::Box { rect: track, radius: 2.0, fill: pal().surface, alpha: 1.0, edge: None });
    v.items.push(Item::Box {
        rect: Rect::new(x0, track.y, track.w * pct, 4.0),
        radius: 2.0,
        fill: pal().accent,
        alpha: 1.0,
        edge: None,
    });
    v.items.push(Item::Box {
        rect: Rect::new(x0 + track.w * pct - 10.0, y + 18.0, 20.0, 20.0),
        radius: CORNER,
        fill: pal().text,
        alpha: 1.0,
        edge: None,
    });
    let auto = Rect::new(w - PAD - 76.0, y + 12.0, 64.0, 32.0);
    let auto_on = r.auto_brightness == Some(true);
    v.items.push(Item::Box {
        rect: auto,
        radius: CORNER,
        fill: if auto_on { pal().accent } else { pal().surface },
        alpha: 1.0,
        edge: None,
    });
    // on the accent: white or black, whichever reads (the palette's text may not)
    let colour = if auto_on { crate::look::on(pal().accent) } else { pal().text };
    v.items.push(Item::Text { rect: auto, text: "auto".into(), size: 13.0, colour });
    v.hits.push((auto, Hit::Auto));
    if r.brightness.is_some() {
        v.hits.push((Rect::new(x0, y, track.w, 56.0), Hit::Brightness));
    }
    y += 56.0 + 14.0;
    // every setting, a tile with what it is set to
    let cols = shademodel::columns(w, h) as usize;
    let tw = (w - 2.0 * (PAD - 4.0) - (cols as f64 - 1.0) * 10.0) / cols as f64;
    let th = 64.0;
    let tiles = shademodel::settings(r);
    for (i, t) in tiles.iter().enumerate() {
        let (col, row) = (i % cols, i / cols);
        let rect = Rect::new(PAD - 4.0 + col as f64 * (tw + 10.0), y + row as f64 * (th + 10.0), tw, th);
        let fill = if t.on {
            if t.accent {
                pal().attention
            } else {
                pal().accent
            }
        } else {
            pal().raised
        };
        let alpha = if t.available { 1.0 } else { 0.45 };
        v.items.push(Item::Box { rect, radius: CORNER, fill, alpha, edge: None });
        // on a fill of the accent or the attention colour: white or black, whichever reads
        let on_fill = crate::look::on(fill);
        v.items.push(Item::Label {
            rect: Rect::new(rect.x + 14.0, rect.y + 10.0, tw - 20.0, 22.0),
            text: crate::dockview::cut(t.title, tw - 24.0, 14.0),
            size: 14.0,
            colour: if t.on { on_fill } else { pal().text },
        });
        v.items.push(Item::Label {
            rect: Rect::new(rect.x + 14.0, rect.y + 34.0, tw - 20.0, 20.0),
            text: crate::dockview::cut(&t.subtitle, tw - 24.0, 12.0),
            size: 12.0,
            colour: if t.on { on_fill } else { pal().muted },
        });
        if t.available {
            v.hits.push((rect, Hit::Setting(t.key.into())));
        }
    }
    let rows = tiles.len().div_ceil(cols);
    let end = y + rows as f64 * (th + 10.0);
    if end < h {
        v.hits.push((Rect::new(0.0, end, w, h - end), Hit::Below));
    }
}

/// The brightness (1 .. 100) at `x` on the slider's track `rect`.
pub fn slider_value(rect: Rect, x: f64) -> u32 {
    (((x - rect.x) / rect.w.max(1.0)) * 100.0).round().clamp(1.0, 100.0) as u32
}

/// The slider's track in a view (to map a finger along it).
pub fn slider_track(view: &View) -> Option<Rect> {
    view.hits.iter().find(|(_, h)| *h == Hit::Brightness).map(|(r, _)| *r)
}

/// The front-most hit at `(x, y)`; outside the shade's panel nothing (None).
pub fn hit(hits: &[(Rect, Hit)], x: f64, y: f64) -> Option<Hit> {
    hits.iter().find(|(r, _)| r.contains(x, y)).map(|(_, h)| h.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shademodel::Player;

    fn key(name: &str, tint: Option<[u8; 3]>) -> String {
        format!("{name}{}", if tint.is_some() { "@tint" } else { "" })
    }

    fn note(id: u32, actions: usize) -> Note {
        Note {
            id,
            app: "Messages · Mira".into(),
            summary: "Dinner?".into(),
            body: "at eight".into(),
            time: "now".into(),
            icon: Some("chat".into()),
            actions: (0..actions).map(|i| (format!("k{i}"), format!("Do {i}"))).collect(),
        }
    }

    fn texts(items: &[Item]) -> Vec<String> {
        items
            .iter()
            .filter_map(|i| match i {
                Item::Text { text, .. } | Item::Label { text, .. } => Some(text.clone()),
                _ => None,
            })
            .collect()
    }

    fn input<'a>(r: &'a Readings, notes: &'a [Note]) -> Input<'a> {
        Input { readings: r, notes, time: "14:05", date: "Sat 21 Nov · 88%" }
    }

    #[test]
    fn notes_face_has_cards_and_clear() {
        let r = Readings { wifi: Some(true), ..Readings::default() };
        let notes = vec![note(7, 2)];
        let v = view(input(&r, &notes), Face::Notes, (538.0, 757.0), false, true, 0.0, &key);
        let hits: Vec<Hit> = v.hits.iter().map(|(_, h)| h.clone()).collect();
        for want in [Hit::Clear, Hit::Note(7), Hit::Dismiss(7), Hit::Action(7, "k1".into())] {
            assert!(hits.contains(&want), "{want:?} in {hits:?}");
        }
        let words = texts(&v.items);
        assert!(words.contains(&"14:05".to_owned()) && words.contains(&"Sat 21 Nov · 88%".to_owned()));
        assert!(words.contains(&"NOTIFICATIONS".to_owned()));
        assert!(texts(&v.list).contains(&"Dinner?".to_owned()));
        // one panel: the second pull is offered
        let one = view(input(&r, &notes), Face::Notes, (538.0, 757.0), true, true, 0.0, &key);
        assert!(texts(&one.items).iter().any(|t| t.contains("pull again")));
        assert!(!texts(&v.items).iter().any(|t| t.contains("pull again")));
    }

    #[test]
    fn the_notes_face_has_no_quick_icons() {
        // every setting is a tile on the settings face: the notes face does not repeat them
        let r =
            Readings { wifi: Some(true), bluetooth: Some(false), torch: Some(false), ..Readings::default() };
        let v = view(input(&r, &[note(7, 1)]), Face::Notes, (538.0, 757.0), false, true, 0.0, &key);
        assert!(!v.items.iter().any(|i| matches!(i, Item::Image { .. })), "{:?}", v.items);
        assert!(v.hits.iter().all(|(_, h)| matches!(
            h,
            Hit::Clear | Hit::Note(_) | Hit::Dismiss(_) | Hit::Action(..) | Hit::Below | Hit::Body
        )));
        // the heading comes right under the header
        let heading = v
            .items
            .iter()
            .find_map(|i| match i {
                Item::Label { rect, text, .. } if text == "NOTIFICATIONS" => Some(*rect),
                _ => None,
            })
            .unwrap();
        assert!(heading.y < HEAD + 20.0, "{heading:?}");
    }

    /// Every rounded box: Folio's one radius, or (smaller than two corners) at most its half.
    fn corners_are_one_radius(items: &[Item]) {
        for i in items {
            if let Item::Box { rect, radius, .. } = i {
                let small = rect.w.min(rect.h);
                let ok = *radius == 0.0
                    || *radius == crate::look::CORNER
                    || (small < 2.0 * crate::look::CORNER && *radius <= small / 2.0);
                assert!(ok, "radius {radius} on {rect:?}");
            }
        }
    }

    #[test]
    fn every_rounded_corner_is_the_one_radius() {
        let r = Readings {
            brightness: Some(40),
            auto_brightness: Some(true),
            wifi: Some(true),
            player: Some(Player {
                bus: "org.mpris.MediaPlayer2.x".into(),
                title: "Song".into(),
                playing: true,
                progress: 0.5,
            }),
            ..Readings::default()
        };
        let notes = vec![note(7, 2), note(8, 0)];
        for face in [Face::Notes, Face::Settings] {
            let v = view(input(&r, &notes), face, (538.0, 757.0), false, true, 0.0, &key);
            corners_are_one_radius(&v.items);
            corners_are_one_radius(&v.list);
        }
    }

    #[test]
    fn settings_face_has_brightness_and_tiles() {
        let r = Readings {
            brightness: Some(40),
            auto_brightness: Some(false),
            wifi: Some(false),
            bluetooth: Some(false),
            ..Readings::default()
        };
        let wide = view(input(&r, &[]), Face::Settings, (757.0, 538.0), false, false, 0.0, &key);
        let hits: Vec<Hit> = wide.hits.iter().map(|(_, h)| h.clone()).collect();
        for want in
            [Hit::Gear, Hit::Brightness, Hit::Auto, Hit::Setting("wifi".into()), Hit::Setting("pen".into())]
        {
            assert!(hits.contains(&want), "{want:?}");
        }
        // four across on a wide panel: the first four tiles share a row
        let tile = |k: &str| wide.hits.iter().find(|(_, h)| *h == Hit::Setting(k.into())).unwrap().0;
        assert_eq!(tile("wifi").y, tile("airplane").y);
        let tall = view(input(&r, &[]), Face::Settings, (538.0, 757.0), false, false, 0.0, &key);
        let tile2 = |k: &str| tall.hits.iter().find(|(_, h)| *h == Hit::Setting(k.into())).unwrap().0;
        assert_eq!(tile2("wifi").y, tile2("bluetooth").y);
        assert!(tile2("airplane").y > tile2("wifi").y, "two across on an upright panel");
        assert!(!texts(&wide.items).contains(&"14:05".to_owned()), "the time on one panel only");
    }

    #[test]
    fn text_on_the_accent_reads() {
        // what is on is filled with the accent (or the attention colour): its text white or
        // black, whichever reads on it (Mica's blue: white, not the palette's dark text)
        let r = Readings {
            brightness: Some(40),
            auto_brightness: Some(true),
            wifi: Some(true),
            ..Readings::default()
        };
        let v = view(input(&r, &[]), Face::Settings, (538.0, 757.0), false, false, 0.0, &key);
        let fills: Vec<(Rect, [f32; 3])> = v
            .items
            .iter()
            .filter_map(|i| match i {
                Item::Box { rect, fill, .. }
                    if (*fill == pal().accent || *fill == pal().attention) && rect.h > 20.0 =>
                {
                    Some((*rect, *fill))
                }
                _ => None,
            })
            .collect();
        assert!(fills.len() >= 2, "the Wi-Fi tile and auto: {fills:?}");
        let mut seen = 0;
        for i in &v.items {
            if let Item::Text { rect, colour, .. } | Item::Label { rect, colour, .. } = i {
                if let Some((_, fill)) = fills.iter().find(|(f, _)| f.contains(rect.x + 1.0, rect.y + 1.0)) {
                    assert_eq!(*colour, crate::look::on(*fill), "{i:?}");
                    seen += 1;
                }
            }
        }
        assert!(seen >= 3, "auto, the tile's title and what it is set to");
    }

    #[test]
    fn notes_scroll_clamps() {
        let r = Readings {
            player: Some(Player { bus: "b".into(), title: "Song".into(), playing: true, progress: 0.3 }),
            ..Readings::default()
        };
        let notes: Vec<Note> = (0..12).map(|i| note(i, 1)).collect();
        let v = view(input(&r, &notes), Face::Notes, (538.0, 757.0), false, true, 0.0, &key);
        assert!(v.list_height > v.list_clip.h, "twelve cards do not fit: it scrolls");
        // scrolled to the end: the media card's play button is reachable
        let end = view(
            input(&r, &notes),
            Face::Notes,
            (538.0, 757.0),
            false,
            true,
            v.list_height - v.list_clip.h,
            &key,
        );
        let (play, _) = end.hits.iter().find(|(_, h)| *h == Hit::PlayPause).unwrap();
        assert!(play.y + play.h <= end.list_clip.y + end.list_clip.h + 0.5);
        // nothing of the list takes a touch outside its clip
        for (r, h) in &v.hits {
            if matches!(h, Hit::Note(_) | Hit::Dismiss(_) | Hit::Action(..) | Hit::PlayPause) {
                assert!(
                    r.y >= v.list_clip.y - 0.5 && r.y + r.h <= v.list_clip.y + v.list_clip.h + 0.5,
                    "{h:?} {r:?}"
                );
            }
        }
    }

    #[test]
    fn empty_says_no_notifications() {
        let r = Readings::default();
        let v = view(input(&r, &[]), Face::Notes, (538.0, 757.0), false, true, 0.0, &key);
        assert!(texts(&v.list).contains(&"No notifications".to_owned()));
        assert!(v.hits.iter().any(|(_, h)| *h == Hit::Below));
    }

    #[test]
    fn hits_reach_dismiss_and_actions() {
        let r = Readings::default();
        let notes = vec![note(3, 3)];
        let v = view(input(&r, &notes), Face::Notes, (538.0, 757.0), false, true, 0.0, &key);
        let (dismiss, _) = v.hits.iter().find(|(_, h)| *h == Hit::Dismiss(3)).unwrap();
        let (cx, cy) = dismiss.center();
        assert_eq!(hit(&v.hits, cx, cy), Some(Hit::Dismiss(3)), "the × wins over the card");
        let (action, _) = v.hits.iter().find(|(_, h)| *h == Hit::Action(3, "k2".into())).unwrap();
        let (ax, ay) = action.center();
        assert_eq!(hit(&v.hits, ax, ay), Some(Hit::Action(3, "k2".into())));
        assert_eq!(hit(&v.hits, -5.0, -5.0), None);
    }

    #[test]
    fn slider_maps_x_to_percent() {
        let track = Rect::new(100.0, 0.0, 200.0, 40.0);
        assert_eq!(slider_value(track, 100.0), 1);
        assert_eq!(slider_value(track, 200.0), 50);
        assert_eq!(slider_value(track, 400.0), 100);
        assert_eq!(slider_value(track, -50.0), 1);
    }
}
