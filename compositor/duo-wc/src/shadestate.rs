//! Folio's notification shade, the live part: duo-wc pulls it down with the finger, draws it,
//! takes its touches and flips its switches itself; what it shows is [`crate::shademodel`] and
//! [`crate::shadeview`], the phone's readings [`crate::shadeinfo`] (read by duo-wc), the
//! notifications OpenDuo's notification service sends (`set_notifications`).
//!
//! - **Pulling.** A swipe down from the top edge (Folio, unlocked) brings it with the finger and
//!   lets it settle open or closed on the drawers' rules ([`crate::drawer::settles_open`]).
//!   Stacked it is one sheet over both panels (the upper panel's stretch, then the lower's:
//!   [`crate::shademodel::staged`]); side by side both panels come down together. A second pull
//!   on one panel turns its notes to every setting.
//! - **Faces.** Two panels: the notes on one, every setting on the other
//!   ([`crate::shademodel::face`]); one panel: the notes, a second pull for the settings.
//! - **Touches** while it is up are its own: a tile flips its switch (shown at
//!   once, read back after), the brightness slider follows the finger, the notes scroll, a card
//!   opens, × dismisses, its buttons act, Clear all, the gear opens Settings, play/pause; a tap
//!   below the cards, a swipe up, or back puts it away.
//! - **Events** to trusted subscribers only (notification text is not for apps):
//!   `{"event":"shade_action","action":"open"|"dismiss"|"action"|"clear"|"pen", ...}`; the
//!   notification service and Folio act on them.

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use smithay::backend::renderer::gles::GlesRenderer;
use smithay::output::Output;
use smithay::utils::{Logical, Physical, Point, Size};
use tracing::{debug, info};

use crate::appicons::{IconKey, IconWorker};
use crate::dockprefs::Shape;
use crate::overview::Rect;
use crate::paint::{Item, Painter};
use crate::render::Element;
use crate::shadeinfo::{Info, Switch};
use crate::shademodel::{self, Face, Note, Readings};
use crate::shadeview::{self, Hit, Input, View};
use crate::spring::{Params, Spring};
use crate::state::DuoWc;

/// A finger that moved this far is not a tap.
const SLOP: f64 = 10.0;
/// How it settles: the shade's coming down: a share of the way (0 away, 1 down), at rest only when there.
const SETTLE: Params = Params::SNAPPY.shares();
/// The glass's blur.
const GLASS_BLUR: f64 = 0.55;
/// The brightness goes to the helper at most this often while the finger moves.
const BRIGHTNESS_EVERY: Duration = Duration::from_millis(120);
/// The icons' sizes (logical px): the symbolic ones, the notifications' own.
const SYMBOLIC_PX: f64 = 24.0;
const NOTE_PX: f64 = 28.0;
/// Stacked, a pull let go of this near the hinge (a share of the upper panel) is picked up by a
/// finger on the lower panel's top this soon, this near the edge (px): one pull over both.
const HANDOFF_SHARE: f64 = 0.85;
const HANDOFF_TIME: Duration = Duration::from_millis(300);
const HANDOFF_ZONE: f64 = 90.0;

/// A finger on the shade.
#[derive(Debug, Clone)]
struct Touch {
    output: String,
    start: (f64, f64),
    at: (f64, f64),
    hit: Option<Hit>,
    moved: bool,
    /// Scrolling the notes: the scroll when the finger went down.
    scrolling: Option<f64>,
    /// Pushing the shade back up: the shade when it started.
    closing: Option<f64>,
    /// On the brightness slider.
    slider: bool,
    /// Pulling the shade on down (picked up at the hinge, stacked).
    pulling: bool,
    samples: Vec<(Instant, f64)>,
}

/// One panel's view and where it is drawn.
struct PanelView {
    view: View,
    /// The list it was built from ([`Shade::notes_gen`]).
    gen: u64,
    /// Drawn this far up (px): it slides down.
    lift: f64,
    /// It takes touches (fully down).
    live: bool,
    face: Face,
}

/// The shade's state.
pub struct Shade {
    /// The readings thread.
    info: Option<Info>,
    readings: Readings,
    notes: Vec<Note>,
    /// Bumped whenever the list changes: a view built from an older one keeps the card
    /// under the finger where it was ([`anchored`]).
    notes_gen: u64,
    painter: Painter,
    icons: Option<IconWorker>,
    pending: HashSet<IconKey>,
    /// 0 closed .. 1 open, over the whole chain.
    open: Spring,
    /// Following the finger: its value now, and the samples.
    pulled: Option<f64>,
    samples: Vec<(Instant, f64)>,
    /// The panels it covers, in order (stacked: upper first; side by side: left first).
    chain: Vec<String>,
    stacked: bool,
    /// One panel: its face (a second pull turns it to settings).
    single_face: Face,
    scroll: HashMap<String, f64>,
    touches: HashMap<u32, Touch>,
    views: HashMap<String, PanelView>,
    layout_key: String,
    last_brightness: Option<Instant>,
    /// Stacked: the upper panel let go of a pull at the hinge (when, the lower panel's name).
    handoff: Option<(Instant, String)>,
    /// The glass (crate::blur), and where per output: the panel, how far it is lifted.
    pub blur: crate::blur::Blur,
    blur_areas: HashMap<String, (Rect, (f64, f64))>,
}

impl Default for Shade {
    fn default() -> Self {
        Shade {
            info: None,
            readings: Readings::default(),
            notes: Vec::new(),
            notes_gen: 0,
            painter: Painter::default(),
            icons: None,
            pending: HashSet::new(),
            open: Spring::at(0.0, Instant::now(), SETTLE),
            pulled: None,
            samples: Vec::new(),
            chain: Vec::new(),
            stacked: false,
            single_face: Face::Notes,
            scroll: HashMap::new(),
            touches: HashMap::new(),
            views: HashMap::new(),
            layout_key: String::new(),
            last_brightness: None,
            handoff: None,
            blur: Default::default(),
            blur_areas: HashMap::new(),
        }
    }
}

/// How much of panel `index` the shade covers when it is `raw` of the way down: stacked, the
/// chain's stretch; otherwise every panel alike.
pub fn coverage(raw: f64, index: usize, of: usize, stacked: bool) -> f64 {
    if stacked {
        shademodel::staged(raw, index, of)
    } else {
        raw.clamp(0.0, 1.05)
    }
}

/// Whether the shade stays down after a finger pushed it up to `raw` at `speed` (per second, of
/// the chain) on panel `index` of `of`: judged on that panel's share, as a drawer.
pub fn stays_open_after_push(raw: f64, speed: f64, index: usize, of: usize, stacked: bool) -> bool {
    let (shown, speed) =
        if stacked { (coverage(raw, index, of, true), speed * of as f64) } else { (raw, speed) };
    crate::drawer::settles_open(shown, speed)
}

/// The shell's surfaces the shade steps aside for (they need the user now): duo-wc's
/// question, the SIM PIN, Folio's power menu, the question about a display plugged in.
pub fn yields_to(namespace: &str) -> bool {
    matches!(namespace, "duo-confirm" | "duo-sim-pin" | "duo-folio-power" | "duo-display-prompt")
}

/// The list's scroll that keeps a card where it was when the list changed: it was at
/// `old_top`, is at `new_top` now (both at `scroll`), within 0 .. `max`.
pub fn anchored(scroll: f64, old_top: f64, new_top: f64, max: f64) -> f64 {
    (scroll + new_top - old_top).clamp(0.0, max.max(0.0))
}

/// `r` cut to `clip` (nothing left: None).
pub fn cut(r: Rect, clip: Rect) -> Option<Rect> {
    let top = r.y.max(clip.y);
    let bottom = (r.y + r.h).min(clip.y + clip.h);
    (bottom - top >= 1.0).then(|| Rect::new(r.x, top, r.w, bottom - top))
}

/// Whether a finger that went down at `y` on panel `output` picks up the pull the upper panel
/// let go of at the hinge (`handoff`: when, onto which panel), at `now`.
pub fn picks_up(handoff: Option<&(Instant, String)>, output: &str, y: f64, now: Instant) -> bool {
    handoff.is_some_and(|(at, onto)| {
        onto == output && y < HANDOFF_ZONE && now.duration_since(*at) < HANDOFF_TIME
    })
}

/// Whether a lift on the shade only closes it (a tap below the cards).
pub fn closes(hit: Option<&Hit>) -> bool {
    matches!(hit, Some(Hit::Below))
}

/// The local time and the date line ("14:05", "Sat 21 Nov · 88%").
pub fn clock(battery: Option<u32>) -> (String, String) {
    let format = |fmt: &str| -> String {
        // SAFETY: localtime_r and strftime write into the buffers given, sized here
        unsafe {
            let now = libc::time(std::ptr::null_mut());
            let mut tm: libc::tm = std::mem::zeroed();
            if libc::localtime_r(&now, &mut tm).is_null() {
                return String::new();
            }
            let mut buf = [0u8; 64];
            let c = std::ffi::CString::new(fmt).unwrap_or_default();
            let n = libc::strftime(buf.as_mut_ptr() as *mut libc::c_char, buf.len(), c.as_ptr(), &tm);
            String::from_utf8_lossy(&buf[..n]).into_owned()
        }
    };
    let date = format("%a %-d %b");
    let date = match battery {
        Some(p) => format!("{date} · {p}%"),
        None => date,
    };
    (format("%H:%M"), date)
}

impl Shade {
    fn value(&self, now: Instant) -> f64 {
        self.pulled.unwrap_or_else(|| self.open.value(now)).clamp(0.0, 1.05)
    }

    /// Whether it is down (or coming): every touch is its own.
    pub fn up(&self) -> bool {
        self.pulled.is_some() || self.open.to > 0.5
    }

    fn animating(&self, now: Instant) -> bool {
        self.pulled.is_some() || !self.open.done(now)
    }

    /// Where to blur behind it on `output`: the panel, how far it is lifted, the strength.
    pub fn blur_area(&self, output: &str) -> Option<(Rect, (f64, f64), f64)> {
        self.blur_areas.get(output).map(|(r, shift)| (*r, *shift, GLASS_BLUR))
    }

    /// The shade and its glass on `output` (`phys`: its size), put in front of `elements`
    /// (front first): over everything else, the blurred picture of all of it.
    pub fn put_in_front(
        &mut self,
        renderer: &mut GlesRenderer,
        output: &Output,
        phys: Option<Size<i32, Physical>>,
        elements: &mut Vec<Element>,
    ) {
        let mut front = self.elements(renderer, output);
        if front.is_empty() {
            return;
        }
        let name = output.name();
        let scale = output.current_scale().fractional_scale();
        if let (Some((rect, shift, strength)), Some(phys)) = (self.blur_area(&name), phys) {
            // the sheet is square: its glass too, lifted with it
            let glass = crate::blur::Glass { shift, ..crate::blur::Glass::plain(rect, strength) };
            if let Some(picture) = self.blur.element(renderer, &name, phys, scale, elements, glass) {
                front.push(picture);
            }
        }
        elements.splice(0..0, front);
    }

    /// What `output` shows of the shade, front first.
    fn elements(&mut self, renderer: &mut GlesRenderer, output: &Output) -> Vec<Element> {
        let name = output.name();
        let Some(pv) = self.views.get(&name) else {
            return Vec::new();
        };
        let scale = output.current_scale().fractional_scale();
        let clip = Rect::new(
            pv.view.list_clip.x,
            pv.view.list_clip.y - pv.lift,
            pv.view.list_clip.w,
            pv.view.list_clip.h,
        );
        let mut list = pv.view.list.clone();
        let mut items = pv.view.items.clone();
        for item in list.iter_mut().chain(items.iter_mut()) {
            let r = match item {
                Item::Box { rect, .. }
                | Item::Text { rect, .. }
                | Item::Image { rect, .. }
                | Item::Label { rect, .. } => rect,
            };
            r.y -= pv.lift;
        }
        // the painter cuts the list's text and images at its edges; its boxes (the cards) are
        // cut here
        list.retain_mut(|i| match i {
            Item::Box { rect, radius, .. } => match cut(*rect, clip) {
                Some(r) => {
                    *radius = radius.min(r.h / 2.0);
                    *rect = r;
                    true
                }
                None => false,
            },
            _ => true,
        });
        let mut out =
            self.painter.elements(renderer, &format!("shade/{name}/list"), &list, scale, Some(clip));
        out.extend(self.painter.elements(renderer, &format!("shade/{name}/frame"), &items, scale, None));
        out
    }
}

impl DuoWc {
    /// The lit panels the shade covers, in order, and whether they are stacked.
    fn shade_panels(&self) -> (Vec<(String, Rect)>, bool) {
        let mut panels: Vec<(String, Rect)> = self
            .outputs
            .iter()
            .filter(|o| o.name().starts_with("DSI") && self.is_lit(&o.name()) && self.pose.in_use(&o.name()))
            .filter_map(|o| {
                let g = self.space.output_geometry(o)?;
                Some((o.name(), Rect::new(g.loc.x as f64, g.loc.y as f64, g.size.w as f64, g.size.h as f64)))
            })
            .collect();
        let stacked = panels.len() == 2
            && (panels[0].1.x - panels[1].1.x).abs() < 1.0
            && (panels[0].1.y - panels[1].1.y).abs() > 1.0;
        if stacked {
            panels.sort_by(|a, b| a.1.y.total_cmp(&b.1.y));
        } else {
            panels.sort_by(|a, b| a.1.x.total_cmp(&b.1.x));
        }
        (panels, stacked)
    }

    /// Whether the shade may come now.
    fn shade_allowed(&self) -> bool {
        self.folio_shell()
            && !self.lock.locked
            && !self.taskview.open
            && self.ambient.is_none()
            && !self.laptop_on()
    }

    /// The readings thread and the icon thread, started once.
    fn shade_start(&mut self) {
        if self.shade.info.is_none() {
            self.shade.info = Some(Info::new(&self.loop_handle, |state: &mut DuoWc, r| {
                // a finger on the slider: its value, not a reading from before it
                let sliding = state.shade.touches.values().any(|t| t.slider);
                let brightness = state.shade.readings.brightness;
                // what the taskbar shows of it (crate::taskbar): the battery, the network
                let old = &state.shade.readings;
                let status = (old.battery, &old.wifi_name, old.mobile.present, old.mobile.data_on)
                    != (r.battery, &r.wifi_name, r.mobile.present, r.mobile.data_on);
                state.shade.readings = r;
                if sliding {
                    state.shade.readings.brightness = brightness;
                }
                if state.shade.up() || (status && !state.taskbar.hits.is_empty()) {
                    state.queue_redraw_all();
                }
            }));
        }
        if self.shade.icons.is_none() {
            self.shade.icons =
                Some(IconWorker::new(&self.loop_handle, "Adwaita", |state: &mut DuoWc, key, pixels| {
                    let name = shade_icon_key(&key.app, key.tint);
                    state.shade.painter.set_image(&name, &pixels, (key.size_px as i32, key.size_px as i32));
                    state.shade.pending.remove(&key);
                    if state.shade.up() {
                        state.queue_redraw_all();
                    }
                }));
        }
    }

    /// The readings thread started (the taskbar shows the battery and the network).
    pub fn shade_readings_start(&mut self) {
        if self.shade.info.is_none() {
            self.shade_start();
        }
    }

    /// The phone's readings, as last read.
    pub fn shade_readings(&self) -> &crate::shademodel::Readings {
        &self.shade.readings
    }

    /// Whether notifications wait.
    pub fn shade_has_notes(&self) -> bool {
        !self.shade.notes.is_empty()
    }

    /// The notification service's list (`set_notifications`).
    pub fn set_shade_notes(&mut self, notes: &serde_json::Value) {
        self.shade.notes = shademodel::parse_notes(notes);
        self.shade.notes_gen += 1;
        if self.shade.up() {
            self.queue_redraw_all();
        }
    }

    /// Whether the shade is down (or coming).
    pub fn shade_open(&self) -> bool {
        self.shade.up()
    }

    /// The shade comes: the panels it covers, the readings read now, the dock away.
    fn shade_begin(&mut self) {
        self.shade_start();
        let (panels, stacked) = self.shade_panels();
        self.shade.chain = panels.iter().map(|(n, _)| n.clone()).collect();
        self.shade.stacked = stacked;
        self.shade.layout_key = format!("{panels:?}");
        self.shade.samples.clear();
        if !self.shade.up() {
            self.shade.single_face = Face::Notes;
            self.shade.scroll.clear();
        }
        if let Some(info) = &self.shade.info {
            info.now(true);
        }
        self.dock_hide("the shade comes");
    }

    /// Bring the shade down without a finger (`duoctl shade open`).
    pub fn shade_open_now(&mut self, output: &str) {
        if !self.shade_allowed() {
            return;
        }
        if !self.shade.up() {
            self.shade_begin();
        }
        let now = Instant::now();
        let from = self.shade.value(now);
        self.shade.pulled = None;
        self.shade.open = Spring::new(from, 1.0, now, SETTLE);
        info!(output, "shade brought down");
        self.queue_redraw_all();
    }

    /// The finger pulls the shade down from the top edge of `output`: `travel` on a panel
    /// `panel_h` high.
    pub fn shade_pull(&mut self, output: &str, travel: f64, panel_h: f64) {
        if !self.shade_allowed() {
            return;
        }
        let now = Instant::now();
        if self.shade.pulled.is_none() {
            self.shade_begin();
        }
        let share = (travel / panel_h.max(1.0)).clamp(0.0, 1.0);
        let raw = if self.shade.stacked {
            let index = self.shade.chain.iter().position(|n| n == output).unwrap_or(0);
            (index as f64 + share) / self.shade.chain.len().max(1) as f64
        } else {
            share
        };
        self.shade.pulled = Some(raw);
        self.shade.samples.push((now, raw));
        self.queue_redraw_all();
    }

    /// The pulling finger lifted: it settles open or closed.
    pub fn shade_release(&mut self, output: &str) {
        self.shade_settle(output, false);
    }

    /// The finger let go of the shade: pulled down (`pushed` false: judged on the whole chain)
    /// or pushed up (judged on the panel under the finger).
    fn shade_settle(&mut self, output: &str, pushed: bool) {
        let now = Instant::now();
        let Some(raw) = self.shade.pulled.take() else {
            return;
        };
        let speed = crate::dockstate::velocity(&self.shade.samples);
        let of = if self.shade.stacked { self.shade.chain.len().max(1) as f64 } else { 1.0 };
        let open = if pushed {
            let index = self.shade.chain.iter().position(|n| n == output).unwrap_or(0);
            stays_open_after_push(raw, speed, index, self.shade.chain.len().max(1), self.shade.stacked)
        } else {
            crate::drawer::settles_open(raw * of, speed * of)
        };
        // stacked, let go at the hinge: the lower panel may pick the pull up
        self.shade.handoff = (self.shade.stacked
            && self.shade.chain.first().is_some_and(|n| n == output)
            && raw * of >= HANDOFF_SHARE)
            .then(|| self.shade.chain.get(1).map(|lower| (now, lower.clone())))
            .flatten();
        self.shade.open = Spring::moving(raw, speed, if open { 1.0 } else { 0.0 }, now, SETTLE);
        info!(output, open, "shade let go");
        self.queue_redraw_all();
    }

    /// A second pull while it is down: one panel turns its notes to every setting.
    pub fn shade_again(&mut self, output: &str) {
        if self.shade.chain.len() < 2 {
            self.shade.single_face = match self.shade.single_face {
                Face::Notes => Face::Settings,
                Face::Settings => Face::Notes,
            };
            debug!(output, "shade: the second pull");
            self.queue_redraw_all();
        }
    }

    /// Put it away.
    pub fn shade_close(&mut self, why: &str) {
        if !self.shade.up() && self.shade.views.is_empty() {
            return;
        }
        let now = Instant::now();
        let from = self.shade.value(now);
        self.shade.pulled = None;
        self.shade.open = Spring::new(from, 0.0, now, SETTLE);
        self.shade.touches.clear();
        info!(why, "shade put away");
        self.queue_redraw_all();
    }

    /// Bring the shade up to date for the next frame (each turn of the loop).
    pub fn shade_update(&mut self) {
        let now = Instant::now();
        if let Some(info) = &self.shade.info {
            let lit = !self.screen_dark() && self.folio_shell() && !self.lock.locked;
            info.active.store(lit, std::sync::atomic::Ordering::Relaxed);
            info.shown.store(self.shade.up(), std::sync::atomic::Ordering::Relaxed);
        }
        if !self.shade.up() && !self.shade.animating(now) {
            if !self.shade.views.is_empty() {
                self.shade.views.clear();
                self.shade.blur_areas.clear();
                self.queue_redraw_all();
            }
            return;
        }
        // what needs the user now comes first: a call ringing, a question, the SIM PIN, the
        // power menu (drawn under the shade, they would be out of sight and reach)
        let wanted_in_front = self.ring.rings()
            || self.outputs.iter().any(|o| {
                smithay::desktop::layer_map_for_output(o).layers().any(|l| yields_to(l.namespace()))
            });
        if wanted_in_front && self.shade.up() {
            self.shade_close("something needs the user");
        }
        let (panels, stacked) = self.shade_panels();
        if !self.shade_allowed() || panels.is_empty() || format!("{panels:?}") != self.shade.layout_key {
            self.shade_close("not now");
            self.shade.views.clear();
            self.shade.blur_areas.clear();
            return;
        }
        let raw = self.shade.value(now);
        let (time, date) = clock(self.shade.readings.battery);
        let scale = panels
            .first()
            .and_then(|(n, _)| self.output_by_name(n))
            .map(|o| o.current_scale().fractional_scale())
            .unwrap_or(1.0);
        let names: Vec<String> = panels.iter().map(|(n, _)| n.clone()).collect();
        let two = names.len() == 2;
        // the icons the views ask for (a Fn closure: borrowed per call)
        let wanted: std::cell::RefCell<Vec<(String, Option<[u8; 3]>)>> = Default::default();
        let mut views = HashMap::new();
        let mut blur_areas = HashMap::new();
        for (index, (name, rect)) in panels.iter().enumerate() {
            let face = if two { shademodel::face(name, &names, stacked) } else { self.shade.single_face };
            let show_time = !two || face == Face::Settings;
            let cover = coverage(raw, index, names.len(), stacked).min(1.0);
            if cover <= 0.0 {
                continue;
            }
            let mut scroll = self.shade.scroll.get(name).copied().unwrap_or(0.0);
            let build = |scroll: f64| {
                let input = Input {
                    readings: &self.shade.readings,
                    notes: &self.shade.notes,
                    time: &time,
                    date: &date,
                };
                shadeview::view(
                    input,
                    face,
                    (rect.w, rect.h),
                    !two,
                    show_time,
                    scroll,
                    &|icon: &str, tint| {
                        wanted.borrow_mut().push((icon.to_owned(), tint));
                        shade_icon_key(icon, tint)
                    },
                )
            };
            let mut view = build(scroll);
            // the list changed since the last view: the card that was first in sight stays
            // where it was; and the scroll never past the list's end (a list cleared)
            let max = (view.list_height - view.list_clip.h).max(0.0);
            let mut want = scroll.clamp(0.0, max);
            if let Some(old) = self.shade.views.get(name).filter(|pv| pv.gen != self.shade.notes_gen) {
                let first = old.view.hits.iter().find_map(|(r, h)| match h {
                    Hit::Note(id) if r.y >= old.view.list_clip.y => Some((*id, r.y)),
                    _ => None,
                });
                if let Some((id, old_top)) = first {
                    let now_top = view
                        .hits
                        .iter()
                        .find_map(|(r, h)| matches!(h, Hit::Note(i) if *i == id).then_some(r.y));
                    if let Some(now_top) = now_top {
                        want = anchored(scroll, old_top, now_top, max);
                    }
                }
            }
            if (want - scroll).abs() > 0.5 {
                scroll = want;
                self.shade.scroll.insert(name.clone(), scroll);
                view = build(scroll);
            }
            let lift = (1.0 - cover) * rect.h;
            blur_areas.insert(name.clone(), (Rect::new(0.0, 0.0, rect.w, rect.h), (0.0, -lift)));
            views.insert(
                name.clone(),
                PanelView { view, gen: self.shade.notes_gen, lift, live: cover >= 0.98, face },
            );
        }
        for (icon, tint) in wanted.into_inner() {
            let px = ((if tint.is_some() { SYMBOLIC_PX } else { NOTE_PX }) * scale).round() as u32;
            let key = IconKey { app: icon.clone(), size_px: px, shape: Shape::App, tint };
            if !self.shade.painter.has_image(&shade_icon_key(&icon, tint))
                && !self.shade.pending.contains(&key)
            {
                if let Some(worker) = &self.shade.icons {
                    worker.request(key.clone(), Some(icon));
                    self.shade.pending.insert(key);
                }
            }
        }
        self.shade.views = views;
        self.shade.blur_areas = blur_areas;
        if std::mem::take(&mut self.shade.blur.catch_up) {
            let timer = smithay::reexports::calloop::timer::Timer::from_duration(crate::blur::MIN_GAP);
            let _ = self.loop_handle.insert_source(timer, |_, _, state: &mut DuoWc| {
                state.queue_redraw_all();
                smithay::reexports::calloop::timer::TimeoutAction::Drop
            });
        }
    }

    /// Whether every touch is the shade's now.
    pub fn shade_takes(&self, _output: &str, _at: Point<f64, Logical>) -> bool {
        self.shade.up() && !self.shade.views.is_empty()
    }

    /// Whether a finger down at `at` on `output` picks up the pull let go of at the hinge.
    pub fn shade_picks_up(&self, output: &str, at: Point<f64, Logical>) -> bool {
        self.shade_local(output, at)
            .is_some_and(|(_, y)| picks_up(self.shade.handoff.as_ref(), output, y, Instant::now()))
    }

    /// Whether this finger is the shade's.
    pub fn shade_touching(&self, slot: u32) -> bool {
        self.shade.touches.contains_key(&slot)
    }

    fn shade_local(&self, output: &str, at: Point<f64, Logical>) -> Option<(f64, f64)> {
        let g = self.output_by_name(output).and_then(|o| self.space.output_geometry(&o))?;
        Some((at.x - g.loc.x as f64, at.y - g.loc.y as f64))
    }

    /// A finger down on the shade.
    pub fn shade_touch_down(&mut self, slot: u32, output: &str, at: Point<f64, Logical>) -> bool {
        if !self.shade_takes(output, at) {
            return false;
        }
        let Some((x, y)) = self.shade_local(output, at) else {
            return false;
        };
        let now = Instant::now();
        let pulling = picks_up(self.shade.handoff.as_ref(), output, y, now);
        if pulling {
            self.shade.handoff = None;
            self.shade.pulled = Some(self.shade.value(now));
            self.shade.samples.clear();
        }
        let hit = (!pulling)
            .then(|| {
                self.shade
                    .views
                    .get(output)
                    .filter(|pv| pv.live)
                    .and_then(|pv| shadeview::hit(&pv.view.hits, x, y))
            })
            .flatten();
        let slider = hit == Some(Hit::Brightness);
        self.shade.touches.insert(
            slot,
            Touch {
                output: output.to_owned(),
                start: (x, y),
                at: (x, y),
                hit,
                moved: false,
                scrolling: None,
                closing: None,
                slider,
                pulling,
                samples: vec![(now, y)],
            },
        );
        if slider {
            self.shade_slide(output, x, true);
        }
        self.touch_slots.insert(slot, crate::state::TouchSlot::held(output, at, 0));
        true
    }

    /// The slider under the finger at `x`.
    fn shade_slide(&mut self, output: &str, x: f64, force: bool) {
        let Some(track) = self.shade.views.get(output).and_then(|pv| shadeview::slider_track(&pv.view))
        else {
            return;
        };
        let value = shadeview::slider_value(track, x);
        self.shade.readings.brightness = Some(value);
        let now = Instant::now();
        if force || self.shade.last_brightness.is_none_or(|t| now.duration_since(t) >= BRIGHTNESS_EVERY) {
            self.shade.last_brightness = Some(now);
            if let Some(info) = &self.shade.info {
                info.flip(Switch::Brightness(value), None);
            }
        }
        self.queue_redraw_all();
    }

    /// A finger on the shade moved.
    pub fn shade_touch_motion(&mut self, slot: u32, at: Point<f64, Logical>) {
        let Some(t) = self.shade.touches.get(&slot).cloned() else {
            return;
        };
        let Some((x, y)) = self.shade_local(&t.output, at) else {
            return;
        };
        let moved = t.moved || (x - t.start.0).hypot(y - t.start.1) > SLOP;
        let mut scrolling = t.scrolling;
        let mut closing = t.closing;
        if t.pulling {
            let h = self
                .output_by_name(&t.output)
                .and_then(|o| self.space.output_geometry(&o))
                .map(|g| g.size.h as f64)
                .unwrap_or(1.0);
            self.shade_pull(&t.output, y.max(0.0), h);
        } else if t.slider {
            self.shade_slide(&t.output, x, false);
        } else if moved && scrolling.is_none() && closing.is_none() {
            let pv = self.shade.views.get(&t.output);
            let in_list = pv
                .is_some_and(|pv| pv.face == Face::Notes && pv.view.list_clip.contains(t.start.0, t.start.1));
            let max = pv.map(|pv| (pv.view.list_height - pv.view.list_clip.h).max(0.0)).unwrap_or(0.0);
            let scroll = self.shade.scroll.get(&t.output).copied().unwrap_or(0.0);
            let up = t.start.1 - y;
            if in_list && max > 0.0 && ((up < 0.0 && scroll > 0.0) || (up > 0.0 && scroll < max)) {
                scrolling = Some(scroll);
            } else if up > 0.0 {
                // pushed up (the list at its top, or anywhere else): the shade goes up with it
                closing = Some(self.shade.value(Instant::now()));
                self.shade.samples.clear();
            }
        }
        if let Some(from) = scrolling {
            let pv = self.shade.views.get(&t.output);
            let max = pv.map(|pv| (pv.view.list_height - pv.view.list_clip.h).max(0.0)).unwrap_or(0.0);
            self.shade.scroll.insert(t.output.clone(), (from + (t.start.1 - y)).clamp(0.0, max));
        }
        if let Some(from) = closing {
            let h = self
                .output_by_name(&t.output)
                .and_then(|o| self.space.output_geometry(&o))
                .map(|g| g.size.h as f64)
                .unwrap_or(1.0);
            let of = if self.shade.stacked { self.shade.chain.len().max(1) as f64 } else { 1.0 };
            let raw = (from - (t.start.1 - y).max(0.0) / (h * of)).clamp(0.0, 1.0);
            self.shade.pulled = Some(raw);
            self.shade.samples.push((Instant::now(), raw));
        }
        if let Some(touch) = self.shade.touches.get_mut(&slot) {
            touch.at = (x, y);
            touch.moved = moved;
            touch.scrolling = scrolling;
            touch.closing = closing;
            touch.samples.push((Instant::now(), y));
        }
        self.queue_redraw_all();
    }

    /// A finger on the shade lifted.
    pub fn shade_touch_up(&mut self, slot: u32) -> bool {
        let Some(t) = self.shade.touches.remove(&slot) else {
            return false;
        };
        self.touch_slots.remove(&slot);
        if t.pulling {
            self.shade_release(&t.output.clone());
            return true;
        }
        if t.slider {
            let x = t.at.0;
            self.shade_slide(&t.output, x, true);
            return true;
        }
        if t.closing.is_some() {
            self.shade_settle(&t.output.clone(), true);
            return true;
        }
        if t.moved {
            return true;
        }
        if closes(t.hit.as_ref()) {
            self.shade_close("a tap below");
            return true;
        }
        let output = t.output.clone();
        match t.hit {
            Some(Hit::Setting(key)) => self.shade_switch(&key, &output),
            Some(Hit::Auto) => self.shade_switch("auto", &output),
            Some(Hit::PlayPause) => {
                if let (Some(p), Some(info)) = (self.shade.readings.player.as_mut(), &self.shade.info) {
                    p.playing = !p.playing;
                    info.flip(Switch::PlayPause(p.bus.clone()), None);
                }
            }
            Some(Hit::Note(id)) => {
                crate::ipc::broadcast_trusted(
                    self,
                    &serde_json::json!({"event": "shade_action", "action": "open", "id": id, "output": output}),
                );
                self.shade_close("a notification opened");
            }
            Some(Hit::Dismiss(id)) => {
                self.shade.notes.retain(|n| n.id != id);
                self.shade.notes_gen += 1;
                crate::ipc::broadcast_trusted(
                    self,
                    &serde_json::json!({"event": "shade_action", "action": "dismiss", "id": id}),
                );
            }
            Some(Hit::Action(id, key)) => {
                crate::ipc::broadcast_trusted(
                    self,
                    &serde_json::json!({"event": "shade_action", "action": "action", "id": id, "key": key, "output": output}),
                );
                self.shade_close("a notification's button");
            }
            Some(Hit::Clear) => {
                self.shade.notes.clear();
                self.shade.notes_gen += 1;
                crate::ipc::broadcast_trusted(
                    self,
                    &serde_json::json!({"event": "shade_action", "action": "clear"}),
                );
            }
            Some(Hit::Gear) => {
                self.shade_close("Settings");
                self.launch_desktop_file(
                    std::path::Path::new("/usr/share/applications/org.duo2os.Settings.desktop"),
                    &output,
                    "Settings",
                );
            }
            Some(Hit::Below) | Some(Hit::Brightness) | Some(Hit::Body) | None => {}
        }
        self.queue_redraw_all();
        true
    }

    /// Flip a quick icon's or a tile's switch: shown at once, read back after.
    fn shade_switch(&mut self, key: &str, output: &str) {
        if key == "data" && self.shade.readings.mobile.locked {
            // a locked SIM: its PIN first (Folio's dialog), over the panel
            crate::ipc::broadcast_trusted(
                self,
                &serde_json::json!({"event": "shade_action", "action": "sim", "output": output}),
            );
            self.shade_close("the SIM's PIN");
            return;
        }
        let r = &mut self.shade.readings;
        let on = match key {
            "wifi" => {
                let on = r.wifi != Some(true);
                r.wifi = Some(on);
                on
            }
            "bluetooth" => {
                let on = r.bluetooth != Some(true);
                r.bluetooth = Some(on);
                on
            }
            "dnd" => {
                r.dnd = !r.dnd;
                r.dnd
            }
            "airplane" => {
                r.airplane = !r.airplane;
                r.airplane
            }
            "torch" => {
                let on = r.torch != Some(true);
                r.torch = Some(on);
                on
            }
            "rotate" => {
                let on = r.rotate_auto != Some(true);
                r.rotate_auto = Some(on);
                on
            }
            "data" => {
                r.mobile.data_on = !r.mobile.data_on;
                r.mobile.data_on
            }
            "auto" => {
                let on = r.auto_brightness != Some(true);
                r.auto_brightness = Some(on);
                on
            }
            "pen" => {
                // Folio's own setting (its Journal): Folio switches it
                r.finger_writes = !r.finger_writes;
                let on = r.finger_writes;
                crate::ipc::broadcast_trusted(
                    self,
                    &serde_json::json!({"event": "shade_action", "action": "pen", "on": on}),
                );
                return;
            }
            _ => return,
        };
        // the radios' helper words need a grant (the helper redeems it from its standard input;
        // without one it would ask the user, behind the shade)
        let switch = Switch::Toggle(key.to_owned(), on);
        let token = crate::shadeinfo::grant_action(&switch).and_then(|action| {
            let token = crate::grants::random_token().ok()?;
            self.grants.grant(&action, token.clone(), Instant::now()).ok()?;
            Some(token)
        });
        if let Some(info) = &self.shade.info {
            info.flip(switch, token);
        }
    }

    /// Every finger on the shade went (a cancel).
    pub fn shade_touch_cancel(&mut self) {
        let slots: Vec<u32> = self.shade.touches.keys().copied().collect();
        for slot in slots {
            self.touch_slots.remove(&slot);
        }
        self.shade.touches.clear();
        // a pull or a push the cancel cut short settles (it froze part-way, taking every touch)
        if self.shade.pulled.is_some() {
            let output = self.shade.chain.first().cloned().unwrap_or_default();
            self.shade_settle(&output, false);
        }
    }

    /// The interface's colours changed: what the shade drew is made again, its icons tinted
    /// anew.
    pub fn shade_restyle(&mut self) {
        self.shade.views.clear();
        self.shade.painter.forget_images();
        self.shade.pending.clear();
    }

    /// Whether the shade is moving (the next frame draws again).
    pub fn shade_animating(&self) -> bool {
        self.shade.animating(Instant::now())
    }
}

/// The painter's key for an icon of the shade.
fn shade_icon_key(icon: &str, tint: Option<[u8; 3]>) -> String {
    format!("shade/{icon}@{tint:?}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shade_draws_until_it_is_all_the_way_open() {
        // on the phone (2026-12-12): a tap on the taskbar's clock, the frames stopped short
        let t0 = Instant::now();
        let open = Spring::new(0.0, 1.0, t0, SETTLE);
        for ms in 0..2000 {
            let now = t0 + std::time::Duration::from_millis(ms);
            if !open.done(now) {
                continue;
            }
            assert!(open.value(now) > 0.999, "the frames stop at {}", open.value(now));
            break;
        }
    }

    #[test]
    fn it_steps_aside_for_what_needs_the_user() {
        for ns in ["duo-confirm", "duo-sim-pin", "duo-folio-power", "duo-display-prompt"] {
            assert!(yields_to(ns), "{ns}");
        }
        for ns in ["duo-banner", "duo-volume", "duo-overview-labels", "duo-folio-home", "duo-taskbar"] {
            assert!(!yields_to(ns), "{ns}");
        }
    }

    #[test]
    fn the_list_keeps_the_card_under_the_finger() {
        // a card was at 300, a new one above pushed it to 420: scrolled along
        assert_eq!(anchored(80.0, 300.0, 420.0, 500.0), 200.0);
        // cleared below: back within the list
        assert_eq!(anchored(400.0, 300.0, 300.0, 0.0), 0.0);
        assert_eq!(anchored(-5.0, 0.0, 0.0, 100.0), 0.0);
    }

    #[test]
    fn no_contents_draws_nothing() {
        let shade = Shade::default();
        assert!(!shade.up());
        assert!(shade.views.is_empty());
        assert!(shade.blur_area("DSI-1").is_none());
    }

    #[test]
    fn a_tap_below_closes() {
        assert!(closes(Some(&Hit::Below)));
        assert!(!closes(Some(&Hit::Body)));
        assert!(!closes(None));
    }

    #[test]
    fn cards_are_cut_at_the_list() {
        let clip = Rect::new(0.0, 100.0, 300.0, 200.0);
        assert_eq!(cut(Rect::new(10.0, 80.0, 280.0, 60.0), clip), Some(Rect::new(10.0, 100.0, 280.0, 40.0)));
        assert_eq!(cut(Rect::new(10.0, 20.0, 280.0, 60.0), clip), None);
        assert_eq!(cut(Rect::new(10.0, 280.0, 280.0, 60.0), clip), Some(Rect::new(10.0, 280.0, 280.0, 20.0)));
    }

    #[test]
    fn the_lower_panel_picks_up_the_pull_at_the_hinge() {
        let now = Instant::now();
        let h = (now, "DSI-1".to_owned());
        assert!(picks_up(Some(&h), "DSI-1", 30.0, now + Duration::from_millis(100)));
        assert!(!picks_up(Some(&h), "DSI-2", 30.0, now), "only the lower panel");
        assert!(!picks_up(Some(&h), "DSI-1", 400.0, now), "only at its top");
        assert!(!picks_up(Some(&h), "DSI-1", 30.0, now + Duration::from_millis(900)), "only at once");
        assert!(!picks_up(None, "DSI-1", 30.0, now));
    }

    #[test]
    fn a_push_up_is_judged_on_the_panel_under_the_finger() {
        // stacked, pushed up on the lower panel: its share decides
        assert!(!stays_open_after_push(0.62, 0.0, 1, 2, true), "the lower panel mostly cleared");
        assert!(stays_open_after_push(0.9, 0.0, 1, 2, true), "barely pushed");
        assert!(!stays_open_after_push(0.9, -1.5, 1, 2, true), "flung up");
        // side by side, on its own
        assert!(!stays_open_after_push(0.3, 0.0, 0, 2, false));
        assert!(stays_open_after_push(0.7, 0.0, 0, 2, false));
    }

    #[test]
    fn stacked_it_comes_down_as_one_sheet() {
        assert_eq!(coverage(0.25, 0, 2, true), 0.5);
        assert_eq!(coverage(0.25, 1, 2, true), 0.0);
        assert_eq!(coverage(0.25, 1, 2, false), 0.25, "side by side together");
    }
}
