//! What Folio's notification shade draws, and where it takes touches (pure; output-local
//! logical px): a paper sheet that floats out of the taskbar's clock over one panel, whatever
//! is on the rest of it and on the other panel staying as it is (the canvas's "B: Out of the
//! clock", built as drawn: the owner, 2026-12-13, "Build B"). From the top: the date and Clear
//! all, the notifications (and what plays), brightness, and the switches in one row.

use crate::dockview::cut;
use crate::gesture::Edge;
use crate::lineicons::Glyph;
use crate::look::{mix, palette as pal, Rgb, Theme, CORNER};
use crate::material::Skin;
use crate::overview::Rect;
use crate::paint::Item;
use crate::shademodel::{self, Note, Readings, Setting};

/// The sheet's size beside a strip down the panel's side, and above one along its bottom.
pub const SIZE_SIDE: (f64, f64) = (396.0, 522.0);
/// (See [`SIZE_SIDE`].)
pub const SIZE_UPRIGHT: (f64, f64) = (430.0, 600.0);
/// It floats this far from the strip and the panel's edges.
pub const GAP: f64 = 8.0;
/// Its side margins.
pub const PAD: f64 = 16.0;
/// What a finger taps is at least this big.
pub const TARGET: f64 = 44.0;
/// Between its parts.
const SPACE: f64 = 10.0;
/// A switch's or the slider's picture.
pub const GLYPH: f64 = 22.0;
/// A notification's icon.
pub const NOTE_ICON: f64 = 28.0;
/// A notification's text starts here.
const TEXT_X: f64 = NOTE_ICON + 12.0;

/// What a touch is on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Hit {
    /// One of the switches.
    Setting(String),
    /// A notification (opens it).
    Note(u32),
    /// A notification's cross.
    Dismiss(u32),
    /// Clear all.
    Clear,
    /// The brightness slider.
    Brightness,
    /// The sun beside it: automatic brightness.
    Auto,
    /// Play or pause.
    PlayPause,
    /// Anywhere else on the sheet (nothing).
    Body,
}

/// What the sheet shows.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct View {
    /// The sheet, its head and its foot, back to front.
    pub items: Vec<Item>,
    /// The notifications, scrolled (clipped to `list_clip`, in front of `items`).
    pub list: Vec<Item>,
    /// Where the list shows.
    pub list_clip: Rect,
    /// The list's whole height (scrolling: up to `list_height - list_clip.h`).
    pub list_height: f64,
    /// Each notification's top, as scrolled (in sight or not).
    pub tops: Vec<(u32, f64)>,
    /// Hit areas, front first.
    pub hits: Vec<(Rect, Hit)>,
}

impl View {
    /// How far the list scrolls.
    pub fn max_scroll(&self) -> f64 {
        (self.list_height - self.list_clip.h).max(0.0)
    }
}

/// What the view is made from.
#[derive(Debug, Clone, Copy)]
pub struct Input<'a> {
    /// The readings.
    pub readings: &'a Readings,
    /// The notifications, newest first.
    pub notes: &'a [Note],
    /// The date ("Sunday 13 December").
    pub date: &'a str,
}

/// The painter's images for what the sheet shows.
pub struct Keys<'a> {
    /// A notification's icon, by its name or path.
    pub icon: &'a dyn Fn(&str) -> String,
    /// A line icon in a colour.
    pub glyph: &'a dyn Fn(Glyph, Rgb) -> String,
}

/// Where the sheet floats on a panel of `size` whose taskbar is `strip` deep along `edge` (0: it
/// does not show): in the corner by the clock, at the strip's far end (the top of one down a
/// side, the right of one across), smaller where the panel is.
pub fn place(edge: Edge, strip: f64, size: (f64, f64)) -> Rect {
    let (pw, ph) = size;
    let side = matches!(edge, Edge::Left | Edge::Right);
    let (sw, sh) = if side { (strip, 0.0) } else { (0.0, strip) };
    let want = if side { SIZE_SIDE } else { SIZE_UPRIGHT };
    let (w, h) = (want.0.min(pw - sw - 2.0 * GAP), want.1.min(ph - sh - 2.0 * GAP));
    let x = if edge == Edge::Left { strip + GAP } else { pw - sw - GAP - w };
    let y = match edge {
        Edge::Bottom => ph - strip - GAP - h,
        Edge::Top => strip + GAP,
        Edge::Left | Edge::Right => GAP,
    };
    Rect::new(x, y, w, h)
}

/// The point it grows out of and goes back to: its side by the strip, where the clock is.
pub fn origin(edge: Edge, sheet: Rect) -> (f64, f64) {
    let (right, bottom) = (sheet.x + sheet.w, sheet.y + sheet.h);
    match edge {
        Edge::Right => (right, sheet.y + TARGET),
        Edge::Left => (sheet.x, sheet.y + TARGET),
        Edge::Bottom => (right - TARGET, bottom),
        Edge::Top => (right - TARGET, sheet.y),
    }
}

/// How far a finger that went (`dx`, `dy`) pushes the sheet away: up, where it was pulled down
/// from, or into the strip along `edge`, where it came out of.
pub fn pushed(edge: Edge, dx: f64, dy: f64) -> f64 {
    let into = match edge {
        Edge::Bottom => dy,
        Edge::Top => -dy,
        Edge::Right => dx,
        Edge::Left => -dx,
    };
    into.max(-dy).max(0.0)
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

/// A hairline's colour on `ground`.
fn hairline(ground: Rgb) -> Rgb {
    mix(ground, pal().text, 0.09)
}

/// A box with a hairline: what it is, where, its colour, how much of it shows.
fn raised(skin: Skin, rect: Rect, fill: Rgb, alpha: f32) -> Item {
    Item::Box { rect, radius: CORNER, fill, alpha, edge: Some((1.0, hairline(fill))), skin }
}

/// The title bar of a sheet at `sheet` with its head `TARGET` high, for a theme whose windows have
/// one, and how far below the sheet's top its head is.
fn title_bar(theme: Theme, sheet: Rect) -> (Option<Rect>, f64) {
    match theme {
        Theme::Classic => (Some(Rect::new(sheet.x + 3.0, sheet.y + 3.0, sheet.w - 6.0, TARGET + 6.0)), 6.0),
        _ => (None, 14.0),
    }
}

/// The sheet at `sheet`, its list scrolled by `scroll`.
pub fn view(input: Input, sheet: Rect, scroll: f64, keys: &Keys) -> View {
    let mut v = View::default();
    v.items.push(Item::Shadow { rect: sheet, radius: CORNER, soft: 22.0, alpha: 0.26 });
    v.items.push(raised(Skin::Sheet, sheet, pal().surface, 1.0));
    let inner = Rect::new(sheet.x + PAD, sheet.y, sheet.w - 2.0 * PAD, sheet.h);
    // the head: the date, Clear all
    let theme = crate::look::theme();
    let (bar, down) = title_bar(theme, sheet);
    let top = sheet.y + down;
    let mut ink = pal().text;
    if let Some(rect) = bar {
        let (fill, on) = crate::material::title(theme, &pal());
        ink = on;
        v.items.push(Item::Box { rect, radius: 0.0, fill, alpha: 1.0, edge: None, skin: Skin::Plain });
    }
    let clear = Rect::new(inner.x + inner.w - 88.0, top, 88.0, TARGET);
    v.items.push(Item::Heading {
        rect: Rect::new(inner.x, top, inner.w - clear.w - SPACE, TARGET),
        text: input.date.to_owned(),
        size: 24.0,
        colour: ink,
    });
    if !input.notes.is_empty() {
        v.items.push(raised(Skin::Button, clear, pal().raised, 1.0));
        v.items.push(Item::Text { rect: clear, text: "Clear all".into(), size: 14.0, colour: pal().text });
        v.hits.push((clear, Hit::Clear));
    }
    // the foot: the switches, brightness above them
    let switches = Rect::new(inner.x, sheet.y + sheet.h - PAD - TARGET, inner.w, TARGET);
    let slider = Rect::new(inner.x, switches.y - SPACE - TARGET, inner.w, TARGET);
    foot(&mut v, input.readings, slider, switches, keys);
    let list_top = top + TARGET + SPACE;
    v.list_clip = Rect::new(inner.x, list_top, inner.w, (slider.y - SPACE - list_top).max(0.0));
    list(&mut v, input, scroll, keys);
    v.hits.push((sheet, Hit::Body));
    v
}

/// The notifications from the top of `v.list_clip`, then what plays.
fn list(v: &mut View, input: Input, scroll: f64, keys: &Keys) {
    let clip = v.list_clip;
    let top = clip.y - scroll;
    let mut y = top;
    let mut hits: Vec<(Rect, Hit)> = Vec::new();
    let text_w = clip.w - TEXT_X - TARGET;
    let line = |y: f64| Item::Box {
        rect: Rect::new(clip.x, y, clip.w, 1.0),
        radius: 0.0,
        fill: hairline(pal().surface),
        alpha: 1.0,
        edge: None,
        skin: Skin::Plain,
    };
    if input.notes.is_empty() {
        v.list.push(Item::Heading {
            rect: Rect::new(clip.x, y + 12.0, clip.w, 32.0),
            text: "Nothing waiting.".into(),
            size: 22.0,
            colour: pal().muted,
        });
        y += 56.0;
    }
    for n in input.notes {
        v.tops.push((n.id, y));
        let icon = Rect::new(clip.x, y + 10.0, NOTE_ICON, NOTE_ICON);
        v.list.push(match &n.icon {
            Some(name) => Item::Image { rect: icon, key: (keys.icon)(name) },
            None => Item::Image { rect: centred(icon, GLYPH), key: (keys.glyph)(Glyph::Bell, pal().text) },
        });
        let mut at = y + 9.0;
        let about = format!("{} · {}", cut(&n.app, text_w - 60.0, 13.0), n.time);
        for (text, size, h, colour) in [
            (&n.summary, 15.0, 20.0, pal().text),
            (&n.body, 14.0, 19.0, mix(pal().text, pal().muted, 0.35)),
            (&about, 13.0, 18.0, pal().muted),
        ] {
            if !text.is_empty() {
                v.list.push(Item::Label {
                    rect: Rect::new(clip.x + TEXT_X, at, text_w, h),
                    text: cut(text, text_w, size),
                    size,
                    colour,
                });
                at += h;
            }
        }
        let h = at + 10.0 - y;
        let cross = Rect::new(clip.x + clip.w - TARGET + 12.0, y + 2.0, TARGET, TARGET);
        v.list
            .push(Item::Image { rect: centred(cross, GLYPH), key: (keys.glyph)(Glyph::Cross, pal().muted) });
        v.list.push(line(y + h - 1.0));
        hits.push((cross, Hit::Dismiss(n.id)));
        hits.push((Rect::new(clip.x, y, clip.w, h), Hit::Note(n.id)));
        y += h;
    }
    if let Some(p) = &input.readings.player {
        let row = Rect::new(clip.x, y, clip.w, 64.0);
        let icon = Rect::new(row.x, y + 18.0, NOTE_ICON, NOTE_ICON);
        v.list.push(Item::Image { rect: centred(icon, GLYPH), key: (keys.glyph)(Glyph::Music, pal().text) });
        let play = Rect::new(row.x + row.w - TARGET, y + SPACE, TARGET, TARGET);
        let w = row.w - TEXT_X - TARGET - 12.0;
        v.list.push(Item::Label {
            rect: Rect::new(row.x + TEXT_X, y + 13.0, w, 20.0),
            text: cut(&p.title, w, 15.0),
            size: 15.0,
            colour: pal().text,
        });
        let track = Rect::new(row.x + TEXT_X, y + 43.0, w, 4.0);
        let done = Rect::new(track.x, track.y, track.w * p.progress.clamp(0.0, 1.0), track.h);
        for (rect, fill) in [(track, mix(pal().surface, pal().text, 0.16)), (done, pal().accent)] {
            v.list.push(Item::Box { rect, radius: 2.0, fill, alpha: 1.0, edge: None, skin: Skin::Plain });
        }
        v.list.push(raised(Skin::Button, play, pal().raised, 1.0));
        let glyph = if p.playing { Glyph::Pause } else { Glyph::Play };
        v.list.push(Item::Image { rect: centred(play, GLYPH), key: (keys.glyph)(glyph, pal().text) });
        hits.push((play, Hit::PlayPause));
        y += row.h;
    }
    v.list_height = y - top;
    // the list's touches only where it shows
    v.hits.extend(hits.into_iter().filter_map(|(r, hit)| within(r, clip).map(|r| (r, hit))));
}

/// The dark mode's switch: beside brightness, as the rest of the screen's light.
pub const DARK: &str = "dark";

/// A switch at `rect`: its ground and its picture.
fn switch(v: &mut View, rect: Rect, s: &Setting, keys: &Keys) {
    let fill = if s.on { pal().accent } else { pal().raised };
    // on the accent: white or black, whichever reads
    let colour = match (s.available, s.on) {
        (false, _) => mix(pal().raised, pal().muted, 0.5),
        (true, true) => crate::look::on(fill),
        (true, false) => pal().text,
    };
    let skin = if s.on && s.available { Skin::On } else { Skin::Button };
    v.items.push(raised(skin, rect, fill, if s.available { 1.0 } else { 0.45 }));
    v.items.push(Item::Image { rect: centred(rect, GLYPH), key: (keys.glyph)(s.glyph, colour) });
}

/// Brightness and the dark mode in `light`, the switches in `row`.
fn foot(v: &mut View, r: &Readings, light: Rect, row: Rect, keys: &Keys) {
    let dark = Rect::new(light.x + light.w - TARGET, light.y, TARGET, light.h);
    // what is drawn is dark or not: the tool that switches it changes the colours themselves
    let is_dark = Setting { key: DARK, glyph: Glyph::Dark, on: !pal().is_light(), available: true };
    switch(v, dark, &is_dark, keys);
    v.hits.push((dark, Hit::Setting(DARK.into())));
    let slider = Rect::new(light.x, light.y, light.w - TARGET - 6.0, light.h);
    let dim = if r.brightness.is_some() { 1.0 } else { 0.45 };
    v.items.push(raised(Skin::Card, slider, pal().raised, dim));
    // the sun: in the accent while the light sensor sets the brightness
    let sun = Rect::new(slider.x, slider.y, TARGET, TARGET);
    let auto = if r.auto_brightness == Some(true) { pal().accent } else { pal().text };
    v.items.push(Item::Image { rect: centred(sun, GLYPH), key: (keys.glyph)(Glyph::Sun, auto) });
    if r.auto_brightness.is_some() {
        v.hits.push((sun, Hit::Auto));
    }
    let (x0, x1) = (slider.x + TARGET + 6.0, slider.x + slider.w - 18.0);
    let track = Rect::new(x0, slider.y + slider.h / 2.0 - 3.0, (x1 - x0).max(10.0), 6.0);
    let share = r.brightness.unwrap_or(50).clamp(1, 100) as f64 / 100.0;
    let done = Rect::new(track.x, track.y, track.w * share, track.h);
    for (rect, fill) in [(track, mix(pal().raised, pal().text, 0.16)), (done, pal().accent)] {
        v.items.push(Item::Box { rect, radius: 3.0, fill, alpha: dim, edge: None, skin: Skin::Plain });
    }
    let knob = centred(Rect::new(track.x + done.w, track.y, 0.0, track.h), 16.0);
    v.items.push(Item::Box {
        rect: knob,
        radius: 8.0,
        fill: pal().accent,
        alpha: dim,
        edge: None,
        skin: Skin::Knob,
    });
    if r.brightness.is_some() {
        v.hits.push((Rect::new(track.x, slider.y, track.w, slider.h), Hit::Brightness));
    }
    let all = shademodel::settings(r);
    let gap = 6.0;
    let w = (row.w - (all.len() as f64 - 1.0) * gap) / all.len() as f64;
    for (i, s) in all.iter().enumerate() {
        let rect = Rect::new(row.x + i as f64 * (w + gap), row.y, w, row.h);
        switch(v, rect, s, keys);
        if s.available {
            // up to its neighbours and the sheet's foot: narrower than a finger otherwise
            let touch = Rect::new(rect.x - gap / 2.0, rect.y - 4.0, rect.w + gap, rect.h + 4.0 + PAD);
            v.hits.push((touch, Hit::Setting(s.key.into())));
        }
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

/// The front-most hit at `(x, y)`; off the sheet None.
pub fn hit(hits: &[(Rect, Hit)], x: f64, y: f64) -> Option<Hit> {
    hits.iter().find(|(r, _)| r.contains(x, y)).map(|(_, h)| h.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shademodel::Player;
    use crate::taskbar::THICK;

    /// The panel stacked as the owner holds it, and the sheet there.
    const STACKED: (f64, f64) = (757.0, 538.0);
    /// Side by side.
    const UPRIGHT: (f64, f64) = (538.0, 757.0);

    fn sheets() -> [Rect; 2] {
        [place(Edge::Right, THICK, STACKED), place(Edge::Bottom, THICK, UPRIGHT)]
    }

    fn draw(r: &Readings, notes: &[Note], sheet: Rect, scroll: f64) -> View {
        let icon = |name: &str| format!("icon/{name}");
        let glyph = |g: Glyph, c: Rgb| format!("glyph/{}/{c:?}", g.name());
        let input = Input { readings: r, notes, date: "Sunday 13 December" };
        view(input, sheet, scroll, &Keys { icon: &icon, glyph: &glyph })
    }

    fn note(id: u32) -> Note {
        Note {
            id,
            app: "Messages".into(),
            summary: "Marta".into(),
            body: "Still on for lunch at one?".into(),
            time: "10:12".into(),
            icon: Some("chat".into()),
        }
    }

    fn full() -> Readings {
        Readings {
            wifi: Some(true),
            bluetooth: Some(false),
            torch: Some(false),
            rotate_auto: Some(true),
            brightness: Some(62),
            auto_brightness: Some(true),
            mobile: crate::shademodel::Mobile { present: true, locked: false, data_on: true },
            player: Some(Player { bus: "b".into(), title: "Nocturne".into(), playing: true, progress: 0.4 }),
            ..Readings::default()
        }
    }

    fn texts(items: &[Item]) -> Vec<String> {
        items
            .iter()
            .filter_map(|i| match i {
                Item::Text { text, .. } | Item::Label { text, .. } | Item::Heading { text, .. } => {
                    Some(text.clone())
                }
                _ => None,
            })
            .collect()
    }

    fn at(v: &View, want: &Hit) -> Rect {
        v.hits.iter().find(|(_, h)| h == want).unwrap_or_else(|| panic!("{want:?} in {:?}", v.hits)).0
    }

    #[test]
    fn only_a_window_of_the_nineties_has_a_title_bar() {
        let sheet = Rect::new(10.0, 20.0, 400.0, 600.0);
        for theme in Theme::ALL {
            let (bar, down) = title_bar(theme, sheet);
            assert_eq!(bar.is_some(), theme == Theme::Classic, "{theme:?}");
            let head = Rect::new(sheet.x + PAD, sheet.y + down, 100.0, TARGET);
            assert!(sheet.contains_rect(head));
            // the head's middle is the bar's
            if let Some(bar) = bar {
                assert_eq!(bar.center().1, head.center().1);
                assert!(sheet.inset(2.0).contains_rect(bar), "inside the slab's edges");
            }
        }
    }

    #[test]
    fn dark_is_beside_brightness_on_a_button_of_its_own() {
        for sheet in sheets() {
            let v = draw(&full(), &[], sheet, 0.0);
            let dark = at(&v, &Hit::Setting(DARK.into()));
            let light = at(&v, &Hit::Brightness);
            let wifi = at(&v, &Hit::Setting("wifi".into()));
            assert!(dark.x >= light.x + light.w, "right of the slider");
            assert!(dark.w >= TARGET && dark.h >= TARGET);
            assert!(dark.y + dark.h <= wifi.y, "above the switches");
            assert!(dark.x + dark.w <= sheet.x + sheet.w);
            assert!(light.w > 200.0, "the slider keeps its length");
        }
    }

    #[test]
    fn it_floats_beside_the_clock_clear_of_the_taskbar() {
        // the canvas's B: stacked beside the strip down the right, at the top by the clock; side
        // by side above the strip along the bottom, at the right by the clock
        let [stacked, upright] = sheets();
        assert_eq!(stacked, Rect::new(757.0 - 72.0 - 396.0, 8.0, 396.0, 522.0));
        assert_eq!(upright, Rect::new(538.0 - 8.0 - 430.0, 757.0 - 72.0 - 600.0, 430.0, 600.0));
        // turned the other ways it keeps to the strip's far end, by the clock there
        assert_eq!(place(Edge::Left, THICK, STACKED).x, 72.0);
        assert_eq!(place(Edge::Top, THICK, UPRIGHT).y, 72.0);
        // under a fullscreen window there is no strip to keep clear of
        assert_eq!(place(Edge::Right, 0.0, STACKED).x + 396.0, 757.0 - GAP);
        // a small panel: all of it on there, never wider or higher
        let small = place(Edge::Bottom, THICK, (360.0, 500.0));
        assert_eq!((small.x, small.y), (GAP, GAP));
        assert_eq!((small.w, small.h), (360.0 - 2.0 * GAP, 500.0 - THICK - 2.0 * GAP));
    }

    #[test]
    fn it_grows_out_of_the_clock_s_side() {
        let [stacked, upright] = sheets();
        let (x, y) = origin(Edge::Right, stacked);
        assert_eq!(x, stacked.x + stacked.w, "from the strip down the right");
        assert!(y < stacked.y + 60.0, "at the top, where the clock is");
        let (x, y) = origin(Edge::Bottom, upright);
        assert_eq!(y, upright.y + upright.h, "from the strip along the bottom");
        assert!(x > upright.x + upright.w - 60.0, "at the right, where the clock is");
    }

    #[test]
    fn a_finger_pushes_it_up_or_back_into_the_strip() {
        assert_eq!(pushed(Edge::Right, 0.0, -50.0), 50.0);
        assert_eq!(pushed(Edge::Right, 40.0, 5.0), 40.0);
        assert_eq!(pushed(Edge::Bottom, 3.0, 40.0), 40.0);
        assert_eq!(pushed(Edge::Right, -40.0, 30.0), 0.0, "away from both: it stays");
    }

    #[test]
    fn everything_drawn_is_on_the_sheet_and_the_foot_clear_of_the_list() {
        let notes: Vec<Note> = (0..9).map(note).collect();
        for sheet in sheets() {
            let v = draw(&full(), &notes, sheet, 0.0);
            let on = |r: &Rect| {
                r.x >= sheet.x - 0.5
                    && r.x + r.w <= sheet.x + sheet.w + 0.5
                    && r.y >= sheet.y - 0.5
                    && r.y + r.h <= sheet.y + sheet.h + 0.5
            };
            for mut i in v.items.clone() {
                if !matches!(i, Item::Shadow { .. }) {
                    assert!(on(i.rect_mut()), "{i:?} on {sheet:?}");
                }
            }
            assert!(on(&v.list_clip) && v.hits.iter().all(|(r, _)| on(r)));
            let clip = v.list_clip;
            let slider = at(&v, &Hit::Brightness);
            let clear = at(&v, &Hit::Clear);
            assert!(clear.y + clear.h <= clip.y && clip.y + clip.h <= slider.y);
            assert!(slider.y + slider.h <= at(&v, &Hit::Setting("wifi".into())).y);
        }
    }

    #[test]
    fn it_shows_the_date_the_notifications_and_every_switch() {
        for sheet in sheets() {
            let v = draw(&full(), &[note(7), note(8)], sheet, 0.0);
            let heading = v.items.iter().find(|i| matches!(i, Item::Heading { .. })).unwrap();
            assert!(matches!(heading, Item::Heading { text, .. } if text == "Sunday 13 December"));
            let words = texts(&v.list);
            for want in ["Marta", "Still on for lunch at one?", "Messages · 10:12", "Nocturne"] {
                assert!(words.iter().any(|t| t == want), "{want} in {words:?}");
            }
            for want in [Hit::Note(7), Hit::Dismiss(8), Hit::Auto, Hit::PlayPause] {
                at(&v, &want);
            }
            // the switches side by side in one row, in order
            let row: Vec<Rect> =
                shademodel::settings(&full()).iter().map(|s| at(&v, &Hit::Setting(s.key.into()))).collect();
            assert_eq!(row.len(), 8);
            assert!(row.windows(2).all(|w| w[0].y == w[1].y && w[0].x + w[0].w <= w[1].x + 1e-6));
        }
    }

    #[test]
    fn a_finger_has_room_on_everything_it_taps() {
        for sheet in sheets() {
            let v = draw(&full(), &[note(7)], sheet, 0.0);
            for (r, h) in &v.hits {
                let least = if matches!(h, Hit::Setting(_)) { 42.0 } else { TARGET };
                // the cross reaches past the list's side to the sheet's margin: cut there
                let w = if matches!(h, Hit::Dismiss(_)) { r.w + 12.0 } else { r.w };
                assert!(w >= least && r.h >= TARGET - 1e-6, "{h:?} is {} x {}", r.w, r.h);
            }
        }
    }

    #[test]
    fn four_notifications_fit_stacked_as_drawn() {
        let [stacked, _] = sheets();
        let notes: Vec<Note> = (0..4).map(note).collect();
        let v = draw(&Readings::default(), &notes, stacked, 0.0);
        assert_eq!(v.max_scroll(), 0.0, "{} in {}", v.list_height, v.list_clip.h);
    }

    #[test]
    fn many_scroll_and_take_touches_only_where_they_show() {
        let notes: Vec<Note> = (0..12).map(note).collect();
        for sheet in sheets() {
            let v = draw(&full(), &notes, sheet, 0.0);
            assert!(v.max_scroll() > 0.0);
            let end = draw(&full(), &notes, sheet, v.max_scroll());
            let clip = end.list_clip;
            let play = at(&end, &Hit::PlayPause);
            assert!(play.h >= TARGET - 1e-6, "what plays is in reach at the end");
            for (r, h) in v.hits.iter().chain(&end.hits) {
                if matches!(h, Hit::Note(_) | Hit::Dismiss(_) | Hit::PlayPause) {
                    assert!(r.y >= clip.y - 0.5 && r.y + r.h <= clip.y + clip.h + 0.5, "{h:?} {r:?}");
                }
            }
        }
    }

    #[test]
    fn nothing_waiting_says_so_with_nothing_to_clear() {
        let v = draw(&Readings::default(), &[], sheets()[0], 0.0);
        assert_eq!(texts(&v.list), ["Nothing waiting."]);
        assert!(!v.hits.iter().any(|(_, h)| *h == Hit::Clear));
        assert!(!v.hits.iter().any(|(_, h)| matches!(h, Hit::Brightness | Hit::Auto)), "not known yet");
    }

    #[test]
    fn a_notification_with_no_icon_gets_a_bell() {
        let v = draw(&Readings::default(), &[Note { icon: None, ..note(3) }], sheets()[0], 0.0);
        assert!(v.list.iter().any(|i| matches!(i, Item::Image { key, .. } if key.contains("bell"))));
    }

    #[test]
    fn the_cross_wins_over_its_notification() {
        let v = draw(&Readings::default(), &[note(3)], sheets()[0], 0.0);
        let (x, y) = at(&v, &Hit::Dismiss(3)).center();
        assert_eq!(hit(&v.hits, x, y), Some(Hit::Dismiss(3)));
        let row = at(&v, &Hit::Note(3));
        assert_eq!(hit(&v.hits, row.x + 60.0, row.y + 30.0), Some(Hit::Note(3)));
        assert_eq!(hit(&v.hits, 5.0, 300.0), None, "off the sheet");
    }

    #[test]
    fn every_rounded_corner_is_the_one_radius() {
        for sheet in sheets() {
            let v = draw(&full(), &[note(7)], sheet, 0.0);
            for i in v.items.iter().chain(&v.list) {
                if let Item::Box { rect, radius, .. } = i {
                    let small = rect.w.min(rect.h);
                    let ok = *radius == 0.0
                        || *radius == CORNER
                        || (small < 2.0 * CORNER && *radius <= small / 2.0);
                    assert!(ok, "radius {radius} on {rect:?}");
                }
            }
        }
    }

    #[test]
    fn what_is_on_is_the_accent_and_its_picture_reads_on_it() {
        let v = draw(&full(), &[], sheets()[0], 0.0);
        let wifi = at(&v, &Hit::Setting("wifi".into())).center().0;
        let mut on = v.items.iter().filter_map(|i| match i {
            Item::Box { rect, fill, .. } if rect.h == TARGET && rect.contains(wifi, rect.y + 1.0) => {
                Some(*fill)
            }
            _ => None,
        });
        assert_eq!(on.next_back(), Some(pal().accent));
        let white = format!("glyph/wifi/{:?}", crate::look::on(pal().accent));
        assert!(v.items.iter().any(|i| matches!(i, Item::Image { key, .. } if *key == white)));
        // the sun in the accent: the light sensor sets the brightness
        let sun = format!("glyph/sun/{:?}", pal().accent);
        assert!(v.items.iter().any(|i| matches!(i, Item::Image { key, .. } if *key == sun)));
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
