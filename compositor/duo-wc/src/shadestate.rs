//! Folio's notification shade, the live part: a sheet that floats out of the taskbar's clock
//! over one panel (the canvas's "B: Out of the clock", the owner, 2026-12-13). duo-wc brings it,
//! draws it, takes its touches and flips its switches itself; what it shows is
//! [`crate::shademodel`] and [`crate::shadeview`], the phone's readings [`crate::shadeinfo`]
//! (read by duo-wc), the notifications OpenDuo's notification service sends
//! (`set_notifications`).
//!
//! - **Coming and going.** A tap on the clock brings it beside the clock and puts it away. A
//!   swipe down from the top edge (Folio, unlocked) brings it on that panel with the finger and
//!   lets it settle open or closed on the drawers' rules ([`crate::drawer::settles_open`]). It
//!   grows from the clock and fades in, as the floating drawer does.
//! - **Touches** on its panel are its own while it is up, but for the taskbar's: a switch flips
//!   (shown at once, read back after; held, Settings), the brightness slider follows the finger
//!   (the sun beside it: automatic), the notifications scroll, a tap opens one, its cross
//!   dismisses it, Clear all, play/pause. A tap beside it, a push up or back towards the clock,
//!   or back puts it away. **The other panel stays its apps'**: one writes on there with the
//!   sheet open.
//! - **Events** to trusted subscribers only (notification text is not for apps):
//!   `{"event":"shade_action","action":"open"|"dismiss"|"clear"|"pen"|"sim", ...}`; the
//!   notification service and Folio act on them.

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use smithay::backend::renderer::gles::GlesRenderer;
use smithay::output::Output;
use smithay::reexports::calloop::timer::{TimeoutAction, Timer};
use smithay::utils::{Logical, Point};
use tracing::info;

use crate::appicons::{IconKey, IconWorker};
use crate::dockprefs::Shape;
use crate::gesture::Edge;
use crate::lineicons::Glyph;
use crate::look::Rgb;
use crate::overview::Rect;
use crate::paint::{grown, Item, Painter};
use crate::render::Element;
use crate::shadeinfo::{Info, Switch};
use crate::shademodel::{self, Note, Readings};
use crate::shadeview::{self, Hit, Input, Keys, View};
use crate::spring::{Params, Spring};
use crate::state::DuoWc;

/// A finger that moved this far is not a tap.
const SLOP: f64 = 10.0;
/// How it settles: a share of the way (0 away, 1 there), at rest only when there.
const SETTLE: Params = Params::SNAPPY.shares();
/// A finger brings it all the way, or puts it away, over this far (logical px).
const PULL: f64 = 300.0;
/// This far there it takes taps (it stands where it will to within a pixel or two).
const LIVE: f64 = 0.9;
/// Duo Settings' desktop ID.
const SETTINGS: &str = "org.duo2os.Settings.desktop";
/// The brightness goes to the helper at most this often while the finger moves.
const BRIGHTNESS_EVERY: Duration = Duration::from_millis(120);

/// A finger on the shade's panel.
#[derive(Debug, Clone)]
struct Touch {
    output: String,
    down: Instant,
    start: (f64, f64),
    at: (f64, f64),
    hit: Option<Hit>,
    /// It went down beside the sheet.
    beside: bool,
    moved: bool,
    /// Scrolling the notifications: the scroll when it started.
    scrolling: Option<f64>,
    /// Pushing the sheet away: how far it was there when it started.
    closing: Option<f64>,
    /// On the brightness slider.
    slider: bool,
}

/// The sheet as it is drawn now.
struct Sheet {
    view: View,
    /// Where it floats (output-local).
    at: Rect,
    /// The strip's edge, which it grows out of.
    edge: Edge,
    /// The list it was built from ([`Shade::notes_gen`]).
    gen: u64,
    /// How far it has grown, about where, and how much of it shows.
    grown: f64,
    from: (f64, f64),
    shows: f64,
    /// It takes taps.
    live: bool,
}

/// The shade's state.
pub struct Shade {
    /// The readings thread.
    info: Option<Info>,
    readings: Readings,
    notes: Vec<Note>,
    /// Bumped whenever the list changes: a view built from an older one keeps the notification
    /// under the finger where it was ([`anchored`]).
    notes_gen: u64,
    pub(crate) painter: Painter,
    icons: Option<IconWorker>,
    pending: HashSet<IconKey>,
    /// 0 away .. 1 there.
    open: Spring,
    /// Following the finger: its value now, and the samples.
    pulled: Option<f64>,
    samples: Vec<(Instant, f64)>,
    /// The panel it is on.
    panel: String,
    scroll: f64,
    touches: HashMap<u32, Touch>,
    sheet: Option<Sheet>,
    last_brightness: Option<Instant>,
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
            panel: String::new(),
            scroll: 0.0,
            touches: HashMap::new(),
            sheet: None,
            last_brightness: None,
        }
    }
}

/// The shell's surfaces the shade steps aside for (they need the user now): duo-wc's
/// question, the SIM PIN, Folio's power menu, the question about a display plugged in.
pub fn yields_to(namespace: &str) -> bool {
    matches!(namespace, "duo-confirm" | "duo-sim-pin" | "duo-display-prompt")
}

/// The list's scroll that keeps a card where it was when the list changed: it was at
/// `old_top`, is at `new_top` now (both at `scroll`), within 0 .. `max`.
pub fn anchored(scroll: f64, old_top: f64, new_top: f64, max: f64) -> f64 {
    (scroll + new_top - old_top).clamp(0.0, max.max(0.0))
}

/// `r` cut to `clip` (less than a pixel of it left: None; a hairline is whole or not there).
pub fn cut(r: Rect, clip: Rect) -> Option<Rect> {
    let top = r.y.max(clip.y);
    let bottom = (r.y + r.h).min(clip.y + clip.h);
    if top == r.y && bottom == r.y + r.h {
        return Some(r);
    }
    (bottom - top >= 1.0).then(|| Rect::new(r.x, top, r.w, bottom - top))
}

/// What a finger that went (`dx`, `dy`) from where it went down on the sheet's panel does: scroll
/// the list (it started on it, `scroll` of `max` down, and there is more that way), or push the
/// sheet away ([`shadeview::pushed`], most of the way it went), or nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Drag {
    /// The list goes with the finger.
    Scroll,
    /// The sheet does.
    Push,
    /// Neither.
    Nothing,
}

/// (See [`Drag`].)
pub fn drags(edge: Edge, on_list: bool, scroll: f64, max: f64, dx: f64, dy: f64) -> Drag {
    let more = (dy < 0.0 && scroll < max) || (dy > 0.0 && scroll > 0.0);
    if on_list && more && dy.abs() >= dx.abs() {
        Drag::Scroll
    } else if shadeview::pushed(edge, dx, dy) > 0.5 * dx.hypot(dy) {
        Drag::Push
    } else {
        Drag::Nothing
    }
}

/// The shadow of a sheet that `shows` this much (0 .. 1) held back until its paper is nearly solid:
/// it lies under the sheet too, and through half-faded paper it turned all of it grey.
fn held_back(items: &mut [Item], shows: f32) {
    for item in items {
        if let Item::Shadow { alpha, .. } = item {
            *alpha *= shows.powi(3);
        }
    }
}

unsafe extern "C" {
    /// Not in the `libc` crate for Linux.
    fn tzset();
}

/// Now, as `format` (strftime's words) says it, in the time zone as it is set now: `localtime_r`
/// keeps the one the program started with, so `tzset` looks again (a stat of /etc/localtime).
pub fn now_as(format: &str) -> String {
    // SAFETY: localtime_r and strftime write into the buffers given, sized here
    unsafe {
        tzset();
        let now = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&now, &mut tm).is_null() {
            return String::new();
        }
        let mut buf = [0u8; 64];
        let c = std::ffi::CString::new(format).unwrap_or_default();
        let n = libc::strftime(buf.as_mut_ptr() as *mut libc::c_char, buf.len(), c.as_ptr(), &tm);
        String::from_utf8_lossy(&buf[..n]).into_owned()
    }
}

/// Whether the time is written on 12 hours with AM or PM ([`crate::ipc::Request::SetClock`]).
static TWELVE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// How [`clock`] writes the time: on 12 hours with AM or PM, or on 24.
fn clock_format(twelve: bool) -> &'static str {
    if twelve {
        "%-I:%M %p"
    } else {
        "%H:%M"
    }
}

/// The local time ("14:05", or "2:05 PM").
pub fn clock() -> String {
    now_as(clock_format(TWELVE.load(std::sync::atomic::Ordering::Relaxed)))
}

impl DuoWc {
    /// The owner's 12 or 24 hours (the shell says which, as Settings has it): the taskbar's time
    /// is written that way from now on.
    pub fn set_clock_hours(&mut self, hours: u8) {
        let twelve = hours == 12;
        if TWELVE.swap(twelve, std::sync::atomic::Ordering::Relaxed) != twelve {
            info!(hours, "the clock");
            self.taskbar.clock = clock();
            self.queue_redraw_all();
        }
    }
}

/// The date ("Sunday 13 December").
pub fn date() -> String {
    now_as("%A %-d %B")
}

impl Shade {
    /// Whether fingers write in the Journal (Folio's setting, the shade's switch).
    pub fn finger_writes(&self) -> bool {
        self.readings.finger_writes
    }

    fn value(&self, now: Instant) -> f64 {
        self.pulled.unwrap_or_else(|| self.open.value(now)).clamp(0.0, 1.0)
    }

    /// Whether it is there (or coming).
    pub fn up(&self) -> bool {
        self.pulled.is_some() || self.open.to > 0.5
    }

    fn animating(&self, now: Instant) -> bool {
        self.pulled.is_some() || !self.open.done(now)
    }

    /// The sheet on `output`, put in front of `elements` (front first).
    pub fn put_in_front(
        &mut self,
        renderer: &mut GlesRenderer,
        output: &Output,
        elements: &mut Vec<Element>,
    ) {
        let name = output.name();
        let Some(s) = self.sheet.as_ref().filter(|_| self.panel == name) else {
            return;
        };
        let scale = output.current_scale().fractional_scale();
        let clip = grown(s.view.list_clip, s.from, s.grown);
        let grow = |items: &[Item]| -> Vec<Item> {
            let mut items = items.to_vec();
            items.iter_mut().for_each(|i| i.scale(s.from, s.grown));
            items
        };
        let (mut list, mut items) = (grow(&s.view.list), grow(&s.view.items));
        let shows = s.shows as f32;
        held_back(&mut items, shows);
        // the painter cuts the list's text and images at its edges; its boxes are cut here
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
        let mut front = self.painter.elements_alpha(
            renderer,
            &format!("shade/{name}/list"),
            &list,
            scale,
            Some(clip),
            shows,
        );
        let sheet = format!("shade/{name}/sheet");
        front.extend(self.painter.elements_alpha(renderer, &sheet, &items, scale, None, shows));
        elements.splice(0..0, front);
    }
}

impl DuoWc {
    /// The panel `output` as the sheet sees it, lit and in use: the edge its taskbar is along,
    /// how deep that is there now, its size.
    pub(crate) fn shade_place(&self, output: &str) -> Option<(Edge, f64, (f64, f64))> {
        if !output.starts_with("DSI") || !self.is_lit(output) || !self.pose.in_use(output) {
            return None;
        }
        let g = self.output_by_name(output).and_then(|o| self.space.output_geometry(&o))?;
        let strip = if self.taskbar_shows(output) { self.taskbar_depth(output) } else { 0.0 };
        Some((self.home_edge(output), strip, (g.size.w as f64, g.size.h as f64)))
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
                    state.shade.pending.remove(&key);
                    let size = (key.size_px as i32, key.size_px as i32);
                    // in a colour: beside the taskbar's clock; as it is: on the sheet
                    if let Some(rgb) = key.tint {
                        state.dock_set_image(&waiting_key(&key.app, key.size_px, rgb), &pixels, size);
                    } else {
                        state.shade.painter.set_image(&note_key(&key.app), &pixels, size);
                    }
                    let locked = state.lock.locked && key.tint.is_none();
                    if state.shade.up() || locked || (key.tint.is_some() && !state.taskbar.hits.is_empty()) {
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

    /// The apps with notifications waiting, for the taskbar ([`shademodel::waiting`]).
    pub fn shade_waiting(&self) -> Vec<Option<String>> {
        shademodel::waiting(&self.shade.notes)
    }

    /// The painter's key (the dock's painter draws the taskbar) for a waiting app's icon, `px`
    /// square in `rgb`; asked for when it is not there yet.
    pub fn shade_want_waiting(&mut self, icon: &str, px: u32, rgb: [u8; 3]) -> String {
        let name = waiting_key(icon, px, rgb);
        if !self.dock_has_image(&name) {
            self.shade_want_icon(icon, px, Some(rgb));
        }
        name
    }

    /// What is waiting, newest first, and how often it has changed (the lock screen shows it too:
    /// crate::lockscene).
    pub fn shade_notes(&self) -> (&[Note], u64) {
        (&self.shade.notes, self.shade.notes_gen)
    }

    /// The painter's key for the icon of something waiting, `px` square; asked for when it is not
    /// there yet.
    pub fn shade_want_note(&mut self, icon: &str, px: u32) -> String {
        self.shade_start();
        if !self.shade.painter.has_image(&note_key(icon)) {
            self.shade_want_icon(icon, px, None);
        }
        note_key(icon)
    }

    /// The line icons asked for, made in the shade's painter.
    pub fn shade_make(&mut self, icons: crate::paint::Wanted) {
        self.shade.painter.make(icons);
    }

    /// Ask the icon thread for `icon`, once.
    fn shade_want_icon(&mut self, icon: &str, px: u32, tint: Option<[u8; 3]>) {
        let key = IconKey { app: icon.to_owned(), size_px: px, shape: Shape::App, tint };
        if let Some(worker) = self.shade.icons.as_ref().filter(|_| !self.shade.pending.contains(&key)) {
            worker.request_outside(key.clone(), icon.to_owned());
            self.shade.pending.insert(key);
        }
    }

    /// The notification service's list (`set_notifications`).
    pub fn set_shade_notes(&mut self, notes: &serde_json::Value) {
        let waiting = self.shade_waiting();
        self.shade.notes = shademodel::parse_notes(notes);
        self.shade.notes_gen += 1;
        // the taskbar shows whose they are
        let bar = !self.taskbar.hits.is_empty() && waiting != self.shade_waiting();
        if self.shade.up() || bar {
            self.queue_redraw_all();
        }
    }

    /// Whether the shade is there (or coming).
    pub fn shade_open(&self) -> bool {
        self.shade.up()
    }

    /// Whether it is on `output`.
    pub fn shade_on(&self, output: &str) -> bool {
        self.shade.up() && self.shade.panel == output
    }

    /// The shade comes on `output`: the readings read now, the drawer away.
    fn shade_begin(&mut self, output: &str) {
        self.shade_start();
        self.shade.samples.clear();
        if !self.shade_on(output) {
            if self.shade.panel != output {
                // from the other panel: it comes anew here
                self.shade.sheet = None;
                self.shade.touches.clear();
                self.shade.open = Spring::at(0.0, Instant::now(), SETTLE);
            }
            self.shade.panel = output.to_owned();
            self.shade.scroll = 0.0;
        }
        if let Some(info) = &self.shade.info {
            info.now(true);
        }
        self.dock_hide("the shade comes");
    }

    /// Bring the shade on `output` without a finger (a tap on the taskbar's clock).
    pub fn shade_open_now(&mut self, output: &str) {
        if !self.shade_allowed() || self.shade_place(output).is_none() {
            return;
        }
        self.shade_begin(output);
        let now = Instant::now();
        let from = self.shade.value(now);
        self.shade.pulled = None;
        self.shade.open = Spring::new(from, 1.0, now, SETTLE);
        info!(output, "shade opens");
        self.queue_redraw_all();
    }

    /// A finger pulls the shade in from the top edge of `output`, `travel` from it.
    pub fn shade_pull(&mut self, output: &str, travel: f64) {
        if !self.shade_allowed() || self.shade_place(output).is_none() {
            return;
        }
        if self.shade.pulled.is_none() {
            self.shade_begin(output);
        }
        self.shade_drag((travel / PULL).clamp(0.0, 1.0));
    }

    /// The finger has the sheet `share` of the way there.
    fn shade_drag(&mut self, share: f64) {
        self.shade.pulled = Some(share);
        self.shade.samples.push((Instant::now(), share));
        self.queue_redraw_all();
    }

    /// The finger that had the sheet let go: it settles open or closed.
    pub fn shade_release(&mut self) {
        let now = Instant::now();
        let Some(share) = self.shade.pulled.take() else {
            return;
        };
        let speed = crate::dockstate::velocity(&self.shade.samples);
        let open = crate::drawer::settles_open(share, speed);
        self.shade.open = Spring::moving(share, speed, if open { 1.0 } else { 0.0 }, now, SETTLE);
        info!(output = self.shade.panel, open, "shade let go");
        self.queue_redraw_all();
    }

    /// Put it away.
    pub fn shade_close(&mut self, why: &str) {
        if !self.shade.up() {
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
            if self.shade.sheet.take().is_some() {
                self.queue_redraw_all();
            }
            return;
        }
        // what needs the user now comes first: a call ringing, a question, the SIM PIN, the
        // power menu (drawn under the sheet, they would be out of sight and reach)
        let wanted_in_front = self.ring.rings()
            || self.outputs.iter().any(|o| {
                smithay::desktop::layer_map_for_output(o).layers().any(|l| yields_to(l.namespace()))
            });
        if wanted_in_front {
            self.shade_close("something needs the user");
        }
        let panel = self.shade.panel.clone();
        let place = self.shade_place(&panel).filter(|_| self.shade_allowed());
        let Some((edge, strip, size)) = place else {
            self.shade_close("not now");
            self.shade.open = Spring::at(0.0, now, SETTLE);
            self.shade.sheet = None;
            return;
        };
        let at = shadeview::place(edge, strip, size);
        let scale = self.output_by_name(&panel).map_or(1.0, |o| o.current_scale().fractional_scale());
        let glyph_px = (shadeview::GLYPH * scale).round().max(1.0) as u32;
        let today = date();
        // the images the view asks for (Fn closures: borrowed per call)
        let icons: std::cell::RefCell<HashSet<String>> = Default::default();
        let glyphs: std::cell::RefCell<HashMap<String, (Glyph, [u8; 3])>> = Default::default();
        let build = |scroll: f64| {
            let input = Input { readings: &self.shade.readings, notes: &self.shade.notes, date: &today };
            let keys = Keys {
                icon: &|name: &str| {
                    icons.borrow_mut().insert(name.to_owned());
                    note_key(name)
                },
                glyph: &|g: Glyph, colour: Rgb| {
                    let rgb = colour.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8);
                    let key = crate::lineicons::key(g, glyph_px, rgb);
                    glyphs.borrow_mut().insert(key.clone(), (g, rgb));
                    key
                },
            };
            shadeview::view(input, at, scroll, &keys)
        };
        let mut scroll = self.shade.scroll;
        let mut view = build(scroll);
        // the list changed since the last view: the notification that was first in sight stays
        // where it was; and the scroll never past the list's end (a list cleared)
        let max = view.max_scroll();
        let mut want = scroll.clamp(0.0, max);
        if let Some(old) = self.shade.sheet.as_ref().filter(|s| s.gen != self.shade.notes_gen) {
            let first = old.view.tops.iter().find(|(_, top)| *top >= old.view.list_clip.y - 0.5);
            let now_top = first.and_then(|(id, _)| view.tops.iter().find(|(i, _)| i == id));
            // at the list's top a new one comes into sight
            if let (Some((_, old_top)), Some((_, top)), true) = (first, now_top, scroll > 0.0) {
                want = anchored(scroll, *old_top, *top, max);
            }
        }
        if (want - scroll).abs() > 0.5 {
            scroll = want;
            view = build(scroll);
        }
        let (grown, shows) = crate::drawermodel::float_look(self.shade.value(now));
        let (icons, glyphs) = (icons.into_inner(), glyphs.into_inner());
        self.shade.scroll = scroll;
        self.shade.sheet = Some(Sheet {
            view,
            at,
            edge,
            gen: self.shade.notes_gen,
            grown,
            from: shadeview::origin(edge, at),
            shows,
            live: self.shade.value(now) >= LIVE,
        });
        for (key, (g, rgb)) in glyphs {
            if !self.shade.painter.has_image(&key) {
                if let Some(pixels) = crate::lineicons::render(g, glyph_px, rgb) {
                    self.shade.painter.set_image(&key, &pixels, (glyph_px as i32, glyph_px as i32));
                }
            }
        }
        let note_px = (shadeview::NOTE_ICON * scale).round().max(1.0) as u32;
        for icon in icons {
            if !self.shade.painter.has_image(&note_key(&icon)) {
                self.shade_want_icon(&icon, note_px, None);
            }
        }
    }

    /// Whether a touch at `at` (global) on `output` is the shade's: anywhere on its panel but the
    /// taskbar (its clock puts the sheet away again).
    pub fn shade_takes(&self, output: &str, at: Point<f64, Logical>) -> bool {
        self.shade_on(output) && self.shade.sheet.is_some() && !self.taskbar_strip_at(output, at)
    }

    /// Whether this finger is the shade's.
    pub fn shade_touching(&self, slot: u32) -> bool {
        self.shade.touches.contains_key(&slot)
    }

    fn shade_local(&self, output: &str, at: Point<f64, Logical>) -> Option<(f64, f64)> {
        let g = self.output_by_name(output).and_then(|o| self.space.output_geometry(&o))?;
        Some((at.x - g.loc.x as f64, at.y - g.loc.y as f64))
    }

    /// A finger down on the shade's panel.
    pub fn shade_touch_down(&mut self, slot: u32, output: &str, at: Point<f64, Logical>) -> bool {
        if !self.shade_takes(output, at) {
            return false;
        }
        let (Some((x, y)), Some(sheet)) = (self.shade_local(output, at), &self.shade.sheet) else {
            return false;
        };
        let down = Instant::now();
        let hit = sheet.live.then(|| shadeview::hit(&sheet.view.hits, x, y)).flatten();
        let slider = hit == Some(Hit::Brightness);
        let switch = matches!(hit, Some(Hit::Setting(_)));
        let touch = Touch {
            output: output.to_owned(),
            down,
            start: (x, y),
            at: (x, y),
            hit,
            beside: !sheet.at.contains(x, y),
            moved: false,
            scrolling: None,
            closing: None,
            slider,
        };
        self.shade.touches.insert(slot, touch);
        if slider {
            self.shade_slide(x, true);
        }
        if switch {
            // held: Settings, where the rest of it is
            let hold = Timer::from_duration(Duration::from_millis(crate::gesture::HOLD_MS));
            let _ = self.loop_handle.insert_source(hold, move |_, _, state: &mut DuoWc| {
                state.shade_hold(slot, down);
                TimeoutAction::Drop
            });
        }
        self.touch_slots.insert(slot, crate::state::TouchSlot::held(output, at, 0));
        true
    }

    /// A finger held still on a switch since `down`: Settings.
    fn shade_hold(&mut self, slot: u32, down: Instant) {
        let held = self.shade.touches.get(&slot).filter(|t| t.down == down && !t.moved);
        let Some(mut t) = held.cloned() else {
            return;
        };
        let output = t.output.clone();
        self.feel("tap");
        self.shade_close("a switch held: Settings");
        // its lift is nobody's
        t.moved = true;
        self.shade.touches.insert(slot, t);
        self.dock_launch(SETTINGS, &output);
    }

    /// The slider under the finger at `x`.
    fn shade_slide(&mut self, x: f64, force: bool) {
        let Some(track) = self.shade.sheet.as_ref().and_then(|s| shadeview::slider_track(&s.view)) else {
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

    /// A finger on the shade's panel moved.
    pub fn shade_touch_motion(&mut self, slot: u32, at: Point<f64, Logical>) {
        let Some(mut t) = self.shade.touches.get(&slot).cloned() else {
            return;
        };
        let (Some((x, y)), Some(sheet)) = (self.shade_local(&t.output, at), &self.shade.sheet) else {
            return;
        };
        let (dx, dy) = (x - t.start.0, y - t.start.1);
        let (edge, max) = (sheet.edge, sheet.view.max_scroll());
        let on_list = sheet.view.list_clip.contains(t.start.0, t.start.1);
        t.at = (x, y);
        if t.slider {
            self.shade_slide(x, false);
        } else if !t.moved && dx.hypot(dy) > SLOP {
            t.moved = true;
            match drags(edge, on_list, self.shade.scroll, max, dx, dy) {
                Drag::Scroll => t.scrolling = Some(self.shade.scroll),
                Drag::Push => {
                    t.closing = Some(self.shade.value(Instant::now()));
                    self.shade.samples.clear();
                }
                Drag::Nothing => {}
            }
        }
        if let Some(from) = t.scrolling {
            self.shade.scroll = (from - dy).clamp(0.0, max);
        }
        if let Some(from) = t.closing {
            self.shade_drag((from - shadeview::pushed(edge, dx, dy) / PULL).clamp(0.0, 1.0));
        }
        self.shade.touches.insert(slot, t);
        self.queue_redraw_all();
    }

    /// A finger on the shade's panel lifted.
    pub fn shade_touch_up(&mut self, slot: u32) -> bool {
        let Some(t) = self.shade.touches.remove(&slot) else {
            return false;
        };
        self.touch_slots.remove(&slot);
        if t.slider {
            self.shade_slide(t.at.0, true);
            return true;
        }
        if t.closing.is_some() {
            self.shade_release();
            return true;
        }
        if t.moved {
            return true;
        }
        if t.beside {
            self.shade_close("a tap beside it");
            return true;
        }
        let output = t.output;
        let mut tell = |action: &str, id: Option<u32>| {
            let mut event = serde_json::json!({"event": "shade_action", "action": action, "output": output});
            if let Some(id) = id {
                event["id"] = id.into();
            }
            crate::ipc::broadcast_trusted(self, &event);
        };
        match t.hit {
            Some(Hit::Note(id)) => {
                tell("open", Some(id));
                self.shade_close("a notification opened");
            }
            Some(Hit::Dismiss(id)) => {
                tell("dismiss", Some(id));
                self.shade.notes.retain(|n| n.id != id);
                self.shade.notes_gen += 1;
            }
            Some(Hit::Clear) => {
                tell("clear", None);
                self.shade.notes.clear();
                self.shade.notes_gen += 1;
            }
            Some(Hit::Setting(key)) => self.shade_switch(&key, &output),
            Some(Hit::Auto) => self.shade_switch("auto", &output),
            Some(Hit::PlayPause) => {
                if let (Some(p), Some(info)) = (self.shade.readings.player.as_mut(), &self.shade.info) {
                    p.playing = !p.playing;
                    info.flip(Switch::PlayPause(p.bus.clone()), None);
                }
            }
            Some(Hit::Brightness | Hit::Body) | None => {}
        }
        self.queue_redraw_all();
        true
    }

    /// Flip a switch: shown at once, read back after.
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
            // the colours say what it is, and change when the tool has written them
            shadeview::DARK => crate::look::palette().is_light(),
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
        self.shade_flip(Switch::Toggle(key.to_owned(), on));
    }

    /// Flip `switch`, on the readings thread.
    pub(crate) fn shade_flip(&mut self, switch: Switch) {
        self.shade_readings_start();
        // some of the helper's words need a grant (the helper redeems it from its standard input;
        // without one it would ask the user, behind the shade)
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
        for slot in self.shade.touches.drain().map(|(slot, _)| slot).collect::<Vec<u32>>() {
            self.touch_slots.remove(&slot);
        }
        // a push the cancel cut short settles (it froze part-way, taking every touch)
        self.shade_release();
    }

    /// The interface's colours changed: what the shade drew is made again, its icons tinted
    /// anew.
    pub fn shade_restyle(&mut self) {
        self.shade.sheet = None;
        self.shade.painter.forget_images();
        self.shade.pending.clear();
    }

    /// Whether the shade is moving (the next frame draws again).
    pub fn shade_animating(&self) -> bool {
        self.shade.animating(Instant::now())
    }
}

/// The painter's key for a notification's icon.
pub(crate) fn note_key(icon: &str) -> String {
    format!("shade/{icon}")
}

/// The dock painter's key for a waiting app's icon beside the clock.
fn waiting_key(icon: &str, px: u32, rgb: [u8; 3]) -> String {
    format!("waiting/{icon}/{px}/{rgb:?}")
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
        for ns in ["duo-confirm", "duo-sim-pin", "duo-display-prompt"] {
            assert!(yields_to(ns), "{ns}");
        }
        for ns in ["duo-banner", "duo-volume", "duo-overview-labels", "duo-folio-home", "duo-taskbar"] {
            assert!(!yields_to(ns), "{ns}");
        }
    }

    #[test]
    fn the_list_keeps_the_notification_under_the_finger() {
        // one was at 300, a new one above pushed it to 420: scrolled along
        assert_eq!(anchored(80.0, 300.0, 420.0, 500.0), 200.0);
        // cleared below: back within the list
        assert_eq!(anchored(400.0, 300.0, 300.0, 0.0), 0.0);
        assert_eq!(anchored(-5.0, 0.0, 0.0, 100.0), 0.0);
    }

    #[test]
    fn nothing_asked_for_draws_nothing() {
        let shade = Shade::default();
        assert!(!shade.up());
        assert!(shade.sheet.is_none());
    }

    #[test]
    fn the_list_scrolls_before_the_sheet_goes() {
        let drag = |scroll, dx, dy| drags(Edge::Right, true, scroll, 200.0, dx, dy);
        assert_eq!(drag(0.0, 2.0, -30.0), Drag::Scroll, "more below");
        assert_eq!(drag(200.0, 2.0, -30.0), Drag::Push, "at its end: up and away");
        assert_eq!(drag(80.0, 2.0, 30.0), Drag::Scroll, "back up the list");
        assert_eq!(drag(80.0, 40.0, 5.0), Drag::Push, "back into the strip by the clock");
        assert_eq!(drag(0.0, 2.0, 30.0), Drag::Nothing, "stacked, down is nowhere");
        assert_eq!(drags(Edge::Right, false, 0.0, 200.0, 0.0, -30.0), Drag::Push, "off the list");
        assert_eq!(drags(Edge::Bottom, true, 0.0, 0.0, 0.0, 30.0), Drag::Push, "side by side, down");
    }

    #[test]
    fn the_clock_and_the_date_as_drawn() {
        let time = now_as(clock_format(false));
        assert!(time.len() == 5 && time.as_bytes()[2] == b':', "{time}");
        let time = now_as(clock_format(true));
        let (hm, half) = time.split_once(' ').unwrap();
        assert!(half == "AM" || half == "PM", "{time}");
        let hour = hm.split_once(':').unwrap().0;
        assert!(!hour.starts_with('0') && (1..=12).contains(&hour.parse::<u32>().unwrap()), "{time}");
        let date = date();
        let words: Vec<&str> = date.split(' ').collect();
        assert!(words.len() == 3 && words[0].ends_with("day"), "{date}");
        assert!(words[1].parse::<u32>().is_ok_and(|d| (1..=31).contains(&d)), "{date}");
    }

    #[test]
    fn a_half_faded_sheet_is_not_greyed_by_its_shadow() {
        // on the phone (2026-12-13): pulled half-way, the whole sheet was grey
        let shadow = |shows: f32| {
            let rect = Rect::new(0.0, 0.0, 10.0, 10.0);
            let mut items = [Item::Shadow { rect, radius: 8.0, soft: 22.0, alpha: 0.26 }];
            held_back(&mut items, shows);
            match items[0] {
                // the painter fades it once more
                Item::Shadow { alpha, .. } => alpha * shows,
                _ => unreachable!(),
            }
        };
        assert!(shadow(0.5) < 0.02, "{}", shadow(0.5));
        assert_eq!(shadow(1.0), 0.26);
    }

    #[test]
    fn rows_are_cut_at_the_list() {
        let clip = Rect::new(0.0, 100.0, 300.0, 200.0);
        assert_eq!(cut(Rect::new(10.0, 80.0, 280.0, 60.0), clip), Some(Rect::new(10.0, 100.0, 280.0, 40.0)));
        assert_eq!(cut(Rect::new(10.0, 20.0, 280.0, 60.0), clip), None);
        // a hairline is one, however small the sheet still is; half of one at the edge is not
        let line = Rect::new(10.0, 150.0, 280.0, 0.93);
        assert_eq!(cut(line, clip), Some(line));
        assert_eq!(cut(Rect::new(10.0, 99.6, 280.0, 1.0), clip), None);
        assert_eq!(cut(Rect::new(10.0, 280.0, 280.0, 60.0), clip), Some(Rect::new(10.0, 280.0, 280.0, 20.0)));
    }
}
