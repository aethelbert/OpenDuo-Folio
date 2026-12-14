//! Folio's multitasking, live: [`crate::deck`]'s column given the windows, drawn and touched.
//!
//! Side by side it is on the screen it was summoned on, stacked on both as one column
//! ([`overview::folio_mode`]). From its opening until it has gone again ([`Folio`]) its panels
//! show it in place of the windows: the windows shrink into their cards and grow back out of
//! them on one spring, the veil and the glass with it, so it can be turned round half-way. It is
//! closed for everyone else at once (`taskview.open`): while it goes the touches are the apps'.
//!
//! On it: a tap on a card opens the app, a swipe to a side closes it, a held card is carried to
//! a screen, a half or the hinge (shared with the classic overview), along the column it scrolls.
//! Letting go of the background closes it ([`deck::background_closes`]), so does a touch on the
//! other screen, a swipe in from the taskbar and the taskbar's button. The taskbar stays.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use smithay::backend::renderer::gles::GlesRenderer;
use smithay::desktop::Window;
use smithay::output::Output;
use smithay::utils::{Logical, Point};
use tracing::info;

use super::{CardTouch, Gfx, Look, Plan, PlannedCard, FRAME};
use crate::deck::{self, Deck, Place};
use crate::icons::Icon;
use crate::material::Skin;
use crate::overview::{self, Card, Drag, FolioMode, Hit, Rect, LABEL};
use crate::paint::{Item, Painter};
use crate::render::Element;
use crate::spring::{Params, RectSpring};
use crate::state::{window_data, DuoWc};

/// How strong the glass behind the cards is (the drawer's is 0.5; it was 0.6, the owner,
/// 2026-12-13: "a bit strong").
pub const BLUR: f64 = 0.2;
/// The app's icon on a card's label, and the label's text.
const ICON: f64 = 20.0;
const TITLE: f64 = 14.0;
/// What it says with nothing open.
const NOTHING: &str = "No open apps";
/// The app thrown away is asked to close when its card is out of sight: asked at once it was
/// gone, and its picture with it, before the card had left.
const CLOSE_AFTER: Duration = Duration::from_millis(200);
/// A column still this far from its rest was caught on its way: that touch opens no card.
const CAUGHT: f64 = 24.0;

/// Folio's multitasking from its opening until it has gone.
pub struct Folio {
    /// Its cards' springs.
    pub deck: Deck,
    /// The panels it is on.
    mode: FolioMode,
    /// The screen it was asked for on (the message that nothing is open goes there).
    asked: Option<String>,
    /// Its windows, in the column's order.
    order: Vec<u64>,
    /// The column's cells left free at its start ([`deck::stacked_order`]).
    skip: usize,
    /// Cards thrown away, with their places: their windows are closing.
    thrown: HashMap<u64, Place>,
    /// Each window's label.
    named: HashMap<u64, Named>,
    /// The picture a window had as it opened, and the one a carried card has as it goes (global).
    came_from: Option<(u64, Rect)>,
    left_from: Option<(u64, Rect)>,
}

/// A card's label, and what it was made from.
struct Named {
    app_id: String,
    title: String,
    /// The app's icon image, the text.
    label: (String, String),
}

impl Folio {
    /// The panels it is on, in the column's order.
    fn panels(&self) -> Vec<String> {
        names(&self.mode)
    }
}

fn names(mode: &FolioMode) -> Vec<String> {
    match mode {
        FolioMode::One(name) => vec![name.clone()],
        FolioMode::Stack { upper, lower } => vec![upper.clone(), lower.clone()],
    }
}

/// How far it is in on a panel, and its message there.
pub struct Veil {
    /// How much of the veil and the glass shows.
    pub share: f32,
    /// Where the message that nothing is open goes, and how much of it shows.
    message: Option<(Rect, f32)>,
}

/// A finger's way on it.
#[derive(Debug, Clone)]
pub struct Way {
    down: Instant,
    /// The furthest it was from where it went down.
    far: f64,
    /// Where it was when it took the column or the card: they move from there, not by the slop.
    from: (f64, f64),
    /// The column's scroll as it went down ([`deck::raw`]).
    scroll: f64,
    /// It caught the column on its way.
    caught: bool,
    /// Where it was along what it moves (px), for its speed.
    samples: Vec<(Instant, f64)>,
}

impl Way {
    /// Its speed now (px a second); none once it has rested.
    fn speed(&self, now: Instant) -> f64 {
        match self.samples.last() {
            Some((t, _)) if now.saturating_duration_since(*t) < Duration::from_millis(60) => {
                crate::dockstate::velocity(&self.samples)
            }
            _ => 0.0,
        }
    }
}

/// Its elements on a panel, front to back.
pub(super) fn elements(
    renderer: &mut GlesRenderer,
    gfx: &mut Gfx,
    painter: &mut Painter,
    (plan, veil): (&Plan, &Veil),
    output: &Output,
    look: Look,
) -> Vec<Element> {
    let scale = output.current_scale().fractional_scale();
    let name = output.name();
    let (ui, theme) = (crate::look::palette(), crate::look::theme());
    let (ground, ink) = crate::material::title(theme, &ui);
    let mut out = Vec::new();
    // where the carried card ends: what it would go to is behind it, over the others
    let mut behind_carried = None;
    for planned in &plan.cards {
        if !planned.dragged && behind_carried.is_none() {
            behind_carried = Some(out.len());
        }
        let id = window_data(&planned.window).id;
        let thumb = planned.card.thumb;
        if planned.stuck {
            out.extend(gfx.icon(renderer, Icon::Force, planned.card.force_button(), scale));
        }
        // its title strip, one piece with the picture under it (what is behind is busy: the home
        // screen's large clock ran into a bare title)
        let share = planned.label.as_ref().map(|l| l.2).unwrap_or(0.0);
        let whole = Rect::new(thumb.x, thumb.y - LABEL, thumb.w, thumb.h + LABEL);
        if let Some((icon, title, share)) = planned.label.as_ref().filter(|l| l.2 > 0.01) {
            let band = Rect::new(thumb.x, thumb.y - LABEL, thumb.w, LABEL);
            let at = band.x + ICON + 14.0;
            let text = Rect::new(at, band.y, (band.x + band.w - at - 8.0).max(0.0), band.h);
            let items = [
                Item::Box {
                    rect: band,
                    radius: 0.0,
                    fill: ground,
                    alpha: 1.0,
                    edge: None,
                    skin: Skin::Plain,
                },
                Item::Image {
                    rect: Rect::new(band.x + 7.0, band.y + (band.h - ICON) / 2.0, ICON, ICON),
                    key: icon.clone(),
                },
                Item::Label {
                    rect: text,
                    text: crate::dockview::cut(title, text.w, TITLE),
                    size: TITLE,
                    colour: ink,
                },
            ];
            out.extend(painter.elements_alpha(
                renderer,
                &format!("ov/{name}/{id}"),
                &items,
                scale,
                Some(band),
                *share,
            ));
        }
        if planned.lifted {
            out.push(gfx.fx.rounded(
                renderer,
                &format!("{name}/frame/{id}"),
                crate::fx::RoundedBox {
                    rect: if planned.label.is_some() { whole } else { thumb }.inset(-FRAME),
                    radius: 0.0,
                    fill: [0.0; 4],
                    edge: look.accent,
                    border: FRAME,
                    soft: 0.0,
                    invert: false,
                    finish: Default::default(),
                },
                scale,
            ));
        }
        out.extend(crate::fx::window_in(renderer, &planned.window, thumb, scale, planned.alpha));
        if planned.alpha >= 1.0 {
            out.push(gfx.solid(format!("{name}/thumb/{id}"), super::phys(thumb, scale), look.placeholder));
        }
        // on the light veil it is the shadow that lifts a card off the home screen
        let top = LABEL * share.min(1.0) as f64;
        let card = Rect::new(thumb.x, thumb.y - top, thumb.w, thumb.h + top);
        out.push(gfx.fx.rounded(
            renderer,
            &format!("{name}/shadow/{id}"),
            crate::fx::RoundedBox::shadow(
                card,
                0.0,
                18.0,
                0.22 * planned.alpha * veil.share * crate::material::shadow(theme),
            ),
            scale,
        ));
        // a theme without shadows has an edge of its own round a card
        if crate::material::shadow(theme) <= 0.0 {
            let frame = crate::material::make(
                theme,
                &ui,
                crate::material::Described {
                    skin: Skin::Sheet,
                    rect: card.inset(-2.0),
                    radius: 0.0,
                    fill: ui.surface,
                    alpha: planned.alpha * veil.share,
                    edge: None,
                },
            );
            out.push(gfx.fx.rounded(renderer, &format!("{name}/edge/{id}"), frame.face, scale));
        }
    }
    let at = behind_carried.unwrap_or(out.len());
    super::drop_marks(renderer, gfx, (plan, look), &name, scale, &mut out, at);

    if let Some((rect, share)) = veil.message.filter(|m| m.1 > 0.01) {
        let message = Item::Title { rect, text: NOTHING.to_owned(), size: 26.0, colour: ui.text };
        out.extend(painter.elements_alpha(
            renderer,
            &format!("ov/{name}/nothing"),
            &[message],
            scale,
            None,
            share,
        ));
    }

    // the veil: its id goes by its strength (a solid's colour alone is no damage)
    let step = (veil.share * 200.0).round();
    let colour = look.background.map(|c| c * step / 200.0);
    out.push(gfx.solid(format!("{name}/veil/{step}"), super::phys(plan.area(), scale), colour));
    out
}

impl DuoWc {
    /// The part of a panel its cards have: less a bar at the top and the taskbar's strip (panel
    /// frame).
    pub(super) fn deck_area(&self, output: &Output) -> Rect {
        let Some(g) = self.space.output_geometry(output) else {
            return Rect::default();
        };
        let name = output.name();
        let top = self.top_inset(output).round() as i32;
        // (a screen with no app has the whole dock, deeper than a window's room)
        let room = match self.handle_room(&name) {
            0 => 0,
            room => room.max(self.taskbar_depth(&name).round() as i32),
        };
        let (x, y, w, h) = crate::handle::clear_of(
            (0, top, g.size.w, (g.size.h - top).max(0)),
            (g.size.w, g.size.h),
            self.home_edge(&name),
            room,
        );
        Rect::new(x as f64, y as f64, w as f64, h as f64)
    }

    fn deck_areas(&self, panels: &[String]) -> Vec<Rect> {
        panels.iter().filter_map(|n| self.output_by_name(n)).map(|o| self.deck_area(&o)).collect()
    }

    /// What a panel shows without it, front first: its front window, or the two of a split.
    fn deck_shown(&self, output: &Output) -> Vec<Window> {
        let Some(front) = self.topmost_on(output) else {
            return Vec::new();
        };
        let mut out = vec![front];
        if let Some((split, _)) = self.front_split(output) {
            let other = self.space.elements().rev().find(|w| **w != out[0] && split.has(window_data(w).id));
            out.extend(other.cloned());
        }
        out
    }

    /// Its windows, the last used first (one without a picture yet has no card yet).
    fn deck_recent(&self) -> Vec<Window> {
        let there = |w: &&Window| !self.is_accessory(w) && !window_data(w).unseen.get();
        self.space.elements().rev().filter(there).cloned().collect()
    }

    /// It opens: with `came_from`, from the picture a finger had of a window.
    pub(super) fn deck_open(&mut self, came_from: Option<(u64, Rect)>) {
        let now = Instant::now();
        let Some(mode) = self.folio_mode() else {
            return;
        };
        let asked = self.taskview.summoned.clone();
        let going = self.taskview.folio.as_mut().filter(|f| f.mode == mode && f.deck.progress(now) > 0.1);
        if let Some(f) = going {
            // called back while it went: round from where it is
            f.deck.come(now);
            f.asked = asked;
            f.came_from = came_from;
            f.left_from = None;
        } else {
            let ids = |w: Vec<Window>| w.iter().map(|w| window_data(w).id).collect::<Vec<u64>>();
            let recent = ids(self.deck_recent());
            let shown =
                |n: &String| self.output_by_name(n).map(|o| ids(self.deck_shown(&o))).unwrap_or_default();
            let (order, skip) = match &mode {
                FolioMode::One(name) => (deck::order(&recent, &shown(name)), 0),
                FolioMode::Stack { upper, lower } => {
                    deck::stacked_order(&recent, &shown(upper), &shown(lower))
                }
            };
            self.taskview.folio = Some(Folio {
                deck: Deck::new(now),
                mode: mode.clone(),
                asked,
                order,
                skip,
                thrown: HashMap::new(),
                named: HashMap::new(),
                came_from,
                left_from: None,
            });
        }
        self.deck_still(now);
        self.overview_tick();
        self.overview_timing_start("multitasking in", names(&mode));
        self.queue_redraw_all();
    }

    /// Animations switched off: it is there, or gone, at once.
    fn deck_still(&mut self, now: Instant) {
        if !self.carry.animate {
            if let Some(f) = self.taskview.folio.as_mut() {
                f.deck.at_once(now);
            }
        }
    }

    /// It goes: closed for everyone at once, drawn until its windows are back in their places.
    pub(super) fn deck_leave(&mut self) {
        let now = Instant::now();
        self.taskview.open = false;
        self.taskview.summoned = None;
        self.taskview.touches.clear();
        self.overview_landing_forget();
        let mut panels = Vec::new();
        if let Some(f) = self.taskview.folio.as_mut() {
            f.deck.leave(now);
            f.came_from = None;
            panels = f.panels();
        }
        self.deck_still(now);
        self.events_dirty = true;
        self.refresh_keyboard_focus();
        self.overview_timing_start("multitasking out", panels);
        self.queue_redraw_all();
    }

    /// Before a frame and before a touch: the column as the windows are now; gone, it is
    /// forgotten and the windows are drawn again.
    pub fn overview_tick(&mut self) {
        let now = Instant::now();
        let Some(f) = self.taskview.folio.as_ref() else {
            return;
        };
        if !self.taskview.open {
            if f.deck.over(now) || self.lock.locked || self.ambient.is_some() {
                self.taskview.folio = None;
                self.taskview.gfx.solids.clear();
                self.taskview.gfx.fx.forget("");
                // what was flying under it is in its place by now
                self.carry.anims.clear();
                self.queue_redraw_all();
            }
            return;
        }
        // (the phone turned: the other form)
        let Some(mode) = self.folio_mode() else {
            return;
        };
        let areas = self.deck_areas(&names(&mode));
        let Some(first) = areas.first().copied() else {
            return;
        };
        let windows = self.deck_recent();
        let sizes: HashMap<u64, (f64, f64)> = windows
            .iter()
            .map(|w| {
                let (id, w, h) = self.card_size(w, (first.w, first.h));
                (id, (w, h))
            })
            .collect();
        let stuck: Vec<u64> = sizes.keys().copied().filter(|id| self.close_stuck(*id)).collect();
        let named = self.deck_names(&windows);
        let Some(f) = self.taskview.folio.as_mut() else {
            return;
        };
        f.mode = mode;
        f.named.extend(named);
        for w in windows.iter().rev() {
            let id = window_data(w).id;
            if !f.order.contains(&id) {
                f.order.insert(0, id);
            }
        }
        f.order.retain(|id| sizes.contains_key(id));
        f.thrown.retain(|id, _| sizes.contains_key(id));
        for id in stuck {
            // asked to close and no answer: it comes back, and may be forced
            if f.thrown.remove(&id).is_some() {
                f.deck.back(id, now);
            }
        }
        for id in f.deck.ids() {
            if !sizes.contains_key(&id) {
                f.deck.forget(id);
            }
        }
        let column: Vec<deck::Sized> = f
            .order
            .iter()
            .filter(|id| !f.thrown.contains_key(id))
            .filter_map(|id| sizes.get(id).map(|(w, h)| (*id, *w, *h)))
            .collect();
        f.deck.arrange(deck::spread(&areas, &column, f.skip), now);
    }

    /// The labels of windows that are new or changed their title (the app's icon asked for).
    fn deck_names(&mut self, windows: &[Window]) -> Vec<(u64, Named)> {
        let known = |id: u64, app_id: &str, title: &str| {
            let named = self.taskview.folio.as_ref().and_then(|f| f.named.get(&id));
            named.is_some_and(|n| n.app_id == app_id && n.title == title)
        };
        let new: Vec<(u64, String, String)> = windows
            .iter()
            .map(|w| {
                let (app_id, title) = crate::state::app_id_and_title(w);
                (window_data(w).id, app_id.unwrap_or_default(), title.unwrap_or_default())
            })
            .filter(|(id, app_id, title)| !known(*id, app_id, title))
            .collect();
        if new.is_empty() {
            return Vec::new();
        }
        let list = self.dock_app_list();
        let scale = self.outputs.first().map(|o| o.current_scale().fractional_scale()).unwrap_or(1.0);
        let px = (ICON * scale).round().max(1.0) as u32;
        new.into_iter()
            .map(|(id, app_id, title)| {
                let app = crate::apps::match_window(&list, &app_id).unwrap_or_else(|| app_id.clone());
                let name = list.iter().find(|a| a.id == app).map(|a| a.name.as_str());
                let text = [title.as_str(), name.unwrap_or_default(), app_id.as_str()];
                let text = text.into_iter().find(|t| !t.is_empty()).unwrap_or_default().to_owned();
                let icon = self.dock_want_icons(std::slice::from_ref(&app), px)(&app);
                (id, Named { app_id, title, label: (icon, text) })
            })
            .collect()
    }

    /// The label of a card a finger has (the classic overview's have none there).
    pub(super) fn deck_label(&self, id: u64) -> Option<(String, String, f32)> {
        let (icon, title) = self.taskview.folio.as_ref()?.named.get(&id)?.label.clone();
        Some((icon, title, 1.0))
    }

    /// Its cards on a panel where they are now, with their windows (for the touches).
    pub(super) fn deck_cards(&self, output: &Output) -> (Rect, Vec<(Window, Card)>) {
        let area = self.deck_area(output);
        let Some(f) = self.taskview.folio.as_ref() else {
            return (area, Vec::new());
        };
        let panels = f.panels();
        let Some(i) = panels.iter().position(|n| *n == output.name()) else {
            return (area, Vec::new());
        };
        let (now, areas) = (Instant::now(), self.deck_areas(&panels));
        let scroll = f.deck.scroll(now);
        let nowhere = Rect::new(-1.0e6, -1.0e6, 0.0, 0.0);
        let cards = f
            .deck
            .spread()
            .places
            .iter()
            .filter_map(|p| {
                let window = self.window_by_id(p.id)?;
                let along = f.deck.along(p.id, now)? - scroll;
                let thumb = deck::thumb(&areas, i, p, along, f.deck.across(p.id, now));
                let label = Rect::new(thumb.x, thumb.y - LABEL, thumb.w, LABEL);
                let mut card = Card {
                    id: p.id,
                    thumb,
                    label,
                    scale: p.scale,
                    close: nowhere,
                    move_to: None,
                    force: None,
                };
                card.force = self.close_stuck(p.id).then(|| card.force_button());
                (label.overlaps(area) || thumb.overlaps(area)).then_some((window, card))
            })
            .collect();
        (area, cards)
    }

    /// What it draws on a panel this frame.
    pub(super) fn deck_plan(&self, output: &Output) -> Option<Plan> {
        let f = self.taskview.folio.as_ref()?;
        if self.lock.locked || self.ambient.is_some() {
            return None;
        }
        let panels = f.panels();
        let i = panels.iter().position(|n| *n == output.name())?;
        let g = self.space.output_geometry(output)?;
        let (gx, gy) = (g.loc.x as f64, g.loc.y as f64);
        let panel = Rect::new(0.0, 0.0, g.size.w as f64, g.size.h as f64);
        let areas = self.deck_areas(&panels);
        let now = Instant::now();
        let p = f.deck.progress(now);
        let leaving = !self.taskview.open;
        let scroll = f.deck.scroll(now);
        let shown = self.deck_shown(output);
        let window_at = |w: &Window| self.window_rect(w).map(|r| r.offset(-gx, -gy));
        let landing = self.overview_landing_card();
        let carried = |id: u64| {
            // (picked up again while it goes: crate::windrag draws it)
            self.carry.drag.as_ref().is_some_and(|d| window_data(&d.window).id == id)
                || self.taskview.touches.values().any(|t| t.hit == Hit::Card(id) && t.drag.carries())
                || landing == Some(id)
        };
        let label_share = ((p - 0.5) / 0.5).clamp(0.0, 1.0) as f32;
        let mut planned: Vec<PlannedCard> = Vec::new();
        for id in f.order.iter().copied().filter(|id| !carried(*id)) {
            let Some(window) = self.window_by_id(id) else {
                continue;
            };
            let thrown = f.thrown.get(&id);
            let Some(place) = thrown.or_else(|| f.deck.spread().places.iter().find(|q| q.id == id)) else {
                continue;
            };
            let across = f.deck.across(id, now);
            let along = f.deck.along(id, now).unwrap_or(place.at) - scroll;
            let mut at = deck::thumb(&areas, i, place, along, across);
            let mut from = shown.contains(&window).then(|| window_at(&window)).flatten();
            let fits = |r: &Option<(u64, Rect)>| r.filter(|r| r.0 == id).map(|r| r.1.offset(-gx, -gy));
            if leaving {
                at = fits(&f.left_from).unwrap_or(at);
            } else if from.is_some() {
                from = fits(&f.came_from).or(from);
            }
            let front = from.is_some();
            let (rect, mut alpha) = deck::flight(from, at, p);
            if across.abs() > 0.5 {
                alpha *= overview::dismiss_alpha(across, place.w);
            }
            if alpha > 0.985 {
                alpha = 1.0;
            }
            // with its label and its shadow
            if alpha < 0.01 || !rect.inset(-LABEL).overlaps(panel) {
                continue;
            }
            let stuck = self.close_stuck(id);
            let (icon, title) = f.named.get(&id).map(|n| n.label.clone()).unwrap_or_default();
            let title = if stuck { format!("{title} is not answering") } else { title };
            let card = Card { id, thumb: rect, label: rect, ..Card::default() };
            planned.push(PlannedCard {
                window,
                card,
                offset: (0.0, 0.0),
                alpha,
                move_dir: None,
                front,
                dragged: thrown.is_some() || across.abs() > 0.5,
                lifted: false,
                settled: true,
                closing: false,
                stuck: stuck && p > 0.95,
                label: Some((icon, title, label_share * alpha)),
            });
        }
        if leaving {
            // a window that came as it went (it closed for it): it comes up in its place
            for window in shown.iter().filter(|w| !f.order.contains(&window_data(w).id)) {
                if window_data(window).unseen.get() {
                    continue;
                }
                let Some(to) = window_at(window) else {
                    continue;
                };
                let (rect, alpha) = deck::flight(None, to, 1.0 - p);
                planned.push(PlannedCard {
                    window: window.clone(),
                    card: Card { id: window_data(window).id, thumb: rect, label: rect, ..Card::default() },
                    offset: (0.0, 0.0),
                    alpha: if alpha > 0.985 { 1.0 } else { alpha },
                    move_dir: None,
                    front: true,
                    dragged: false,
                    lifted: false,
                    settled: true,
                    closing: false,
                    stuck: false,
                    label: None,
                });
            }
        }
        // what a finger throws is over the others, and what comes from or goes to its window
        planned.sort_by_key(|c| (!c.dragged, !c.front));
        let (preview, pad) = self.overview_carried(Rect::new(gx, gy, panel.w, panel.h), &mut planned);
        let asked = f.asked.as_ref().and_then(|n| panels.iter().position(|q| q == n)).unwrap_or(0);
        let bare = f.deck.bare(now) * p;
        let message = (asked == i).then(|| (areas.get(i).copied().unwrap_or(panel), bare as f32));
        Some(Plan {
            top: 0.0,
            panel: (panel.w, panel.h),
            cards: planned,
            preview,
            pad,
            folio: Some(Veil { share: p as f32, message }),
        })
    }

    /// A finger comes down on it at `at` (global): the column stops under it.
    pub(super) fn deck_caught(&mut self, at: Point<f64, Logical>) -> Way {
        let now = Instant::now();
        let mut way =
            Way { down: now, far: 0.0, from: (at.x, at.y), scroll: 0.0, caught: false, samples: Vec::new() };
        if let Some(f) = self.taskview.folio.as_mut() {
            way.caught = f.deck.to_go(now) > CAUGHT;
            way.scroll = deck::raw(f.deck.catch(now), f.deck.spread().max());
        }
        way
    }

    /// A finger on it moved: it scrolls the column or takes its card aside. False: it carries a
    /// card (what follows is the shared overview's).
    pub(super) fn deck_touch_moved(&mut self, touch: &mut CardTouch) -> bool {
        let now = Instant::now();
        let (dx, dy) = touch.delta();
        touch.way.far = touch.way.far.max(dx.hypot(dy));
        if touch.drag == Drag::Pending && matches!(touch.hit, Hit::Card(_) | Hit::Empty) {
            match deck::classify(dx, dy) {
                Drag::Pending => {}
                // the background only scrolls
                Drag::Dismiss if touch.hit == Hit::Empty => {}
                drag => {
                    touch.drag = drag;
                    touch.way.from = touch.at;
                }
            }
        }
        let Some(f) = self.taskview.folio.as_mut() else {
            return false;
        };
        match (touch.drag, touch.hit) {
            (Drag::Scroll, _) => {
                touch.way.samples.push((now, touch.at.1));
                f.deck.pull(touch.way.scroll - (touch.at.1 - touch.way.from.1));
            }
            (Drag::Dismiss, Hit::Card(id)) => {
                touch.way.samples.push((now, touch.at.0));
                f.deck.aside(id, touch.at.0 - touch.way.from.0, now);
            }
            (Drag::Pending, _) => {}
            _ => return false,
        }
        true
    }

    /// A held card is picked up: it rises under the finger from where it is.
    pub(super) fn deck_lift(&mut self, slot: u32) {
        if self.taskview.folio.is_none() {
            return;
        }
        let Some(mut touch) = self.taskview.touches.get(&slot).cloned() else {
            return;
        };
        if let Some((card, grip)) = touch.card {
            let r = (touch.at.0 - grip.0, touch.at.1 - grip.1, card.thumb.w, card.thumb.h);
            touch.ghost = Some(RectSpring::new(r, r, Instant::now(), Params::SNAPPY));
            self.retarget_card(&mut touch);
        }
        self.feel("tap");
        self.taskview.touches.insert(slot, touch);
    }

    /// Its touches were cancelled: what they had goes back.
    pub fn overview_touches_cancelled(&mut self) {
        let now = Instant::now();
        let touches: Vec<CardTouch> = self.taskview.touches.drain().map(|(_, t)| t).collect();
        if let Some(f) = self.taskview.folio.as_mut() {
            for t in touches {
                if let (Drag::Dismiss, Hit::Card(id)) = (t.drag, t.hit) {
                    f.deck.back(id, now);
                }
            }
            f.deck.let_go(0.0, now);
        }
    }

    /// A finger let go of it.
    pub(super) fn deck_release(&mut self, touch: CardTouch) {
        let now = Instant::now();
        let Some(output) = self.output_by_name(&touch.output) else {
            return;
        };
        let speed = touch.way.speed(now);
        let ms = now.saturating_duration_since(touch.way.down).as_millis() as u64;
        let tapped = !touch.drag.carries() && deck::tapped(touch.way.far, ms);
        // the column goes on from where the finger left it (caught and not moved: to a rest)
        let scrolls = touch.drag == Drag::Scroll && !tapped;
        let mut room = 0.0;
        if let Some(f) = self.taskview.folio.as_mut() {
            f.deck.let_go(if scrolls { -speed } else { 0.0 }, now);
            room = f.deck.spread().max();
        }
        self.queue_redraw_all();
        match touch.hit {
            Hit::Empty => {
                let scrolled = if room > 0.5 && !tapped { touch.at.1 - touch.way.from.1 } else { 0.0 };
                if deck::background_closes(touch.drag, scrolled) {
                    self.overview_close("the background");
                }
            }
            Hit::Force(id) => {
                let window = self.window_by_id(id).filter(|_| touch.way.far < overview::BUTTON / 2.0);
                if let Some(window) = window {
                    self.ask_force_close(&window, &output);
                }
            }
            Hit::Card(id) => {
                let Some(window) = self.window_by_id(id) else {
                    return;
                };
                if tapped {
                    if let Some(f) = self.taskview.folio.as_mut() {
                        f.deck.back(id, now);
                    }
                    if !touch.way.caught {
                        self.overview_switch_to(&window, &output);
                    }
                    return;
                }
                match touch.drag {
                    Drag::Dismiss => self.deck_let_go(id, &touch, speed, &output),
                    Drag::Carry | Drag::Lifted => self.deck_drop(&window, touch),
                    Drag::Pending | Drag::Scroll => {}
                }
            }
            Hit::Close(_) | Hit::Move(_) => {}
        }
    }

    /// A card taken aside is let go at `speed`: away (its app is asked to close once it is out
    /// of sight), or back.
    fn deck_let_go(&mut self, id: u64, touch: &CardTouch, speed: f64, output: &Output) {
        let now = Instant::now();
        let width = self.space.output_geometry(output).map(|g| g.size.w as f64).unwrap_or(0.0);
        let Some(f) = self.taskview.folio.as_mut() else {
            return;
        };
        let place = f.deck.spread().places.iter().find(|p| p.id == id).copied();
        let dx = touch.at.0 - touch.way.from.0;
        let (Some(place), true) = (place, self.taskview.open) else {
            f.deck.back(id, now);
            return;
        };
        let Some(way) = deck::thrown(dx, speed, place.w) else {
            f.deck.back(id, now);
            return;
        };
        info!(id, speed, "multitasking: a card thrown away");
        f.deck.throw(id, way, speed, width, now);
        f.thrown.insert(id, place);
        self.overview_tick();
        self.feel("close");
        let timer = smithay::reexports::calloop::timer::Timer::from_duration(CLOSE_AFTER);
        let _ = self.loop_handle.insert_source(timer, move |_, _, state: &mut DuoWc| {
            if let Some(window) = state.window_by_id(id) {
                state.close_window(&window);
            }
            smithay::reexports::calloop::timer::TimeoutAction::Drop
        });
    }

    /// A carried card is let go: to its target from where it is (multitasking closes on it), or
    /// back to its place.
    fn deck_drop(&mut self, window: &Window, touch: CardTouch) {
        let moved = touch.delta().0.hypot(touch.delta().1) >= overview::TAP_SLOP;
        let target = if moved { self.overview_target(&touch).map(|(t, _)| t) } else { None };
        let Some(target) = target else {
            self.overview_landing_open(touch);
            return;
        };
        let from = touch.ghost.map(|g| g.value(Instant::now()));
        self.overview_drop(window, Some(target));
        if let (Some((x, y, w, h)), Some(f)) = (from, self.taskview.folio.as_mut()) {
            f.left_from = Some((window_data(window).id, Rect::new(x, y, w, h)));
        }
    }

    /// Whether a touch on `output` is beside it: it is open on the other screen only (Folio, side
    /// by side). It goes then, and the touch is that screen's.
    pub fn overview_beside(&self, output: &str) -> bool {
        let on = self.taskview.folio.as_ref().filter(|_| self.taskview.open);
        on.is_some_and(|f| output.starts_with("DSI") && !f.panels().iter().any(|n| n == output))
    }
}
