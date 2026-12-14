//! Folio's on-screen keyboard, the live part: duo-wc draws it, takes its
//! touches and types its keys into the seat itself, so a key goes to the app
//! in the same turn of the event loop as the finger (no client between).
//! The layout ([`crate::fkmodel`]), where it goes ([`crate::fkplace`]) and
//! what it shows ([`crate::fkview`]) are pure; its text is
//! [`crate::glyphs`]'.
//!
//! - **When.** While Folio claims the keyboard and asks duo-wc to draw it
//!   (`claim_keyboard` with `draw`; the claim lapses unless renewed, which
//!   gives the phone its stock keyboard back), a text field wants a keyboard
//!   ([`DuoWc::text_input_output`]: not put away for that app, not locked),
//!   no overview, no drawer open on the panel, not laptop mode.
//! - **Room.** Docked, it takes its height off the bottom of the screen
//!   (the apps shrink above it, as above a bar). Stacked it takes none: the
//!   window typed in goes up to the upper panel meanwhile, and back after.
//! - **Keys.** A key lights up the moment the finger is down; a letter types
//!   when the finger lifts (held, its hint), Backspace, Space and Return go
//!   down and up with the finger. The labels are what the seat's layout in
//!   force types there.
//! - **The shell.** Each key down is an event (`keyboard_key`: Folio plays
//!   the haptic); the word being typed is one (`keyboard_words`), which Folio
//!   answers with suggestions (`set_keyboard_suggestions`); a suggestion
//!   tapped replaces the word here.

use std::collections::HashMap;

use smithay::backend::input::KeyState;
use smithay::backend::renderer::gles::GlesRenderer;
use smithay::input::keyboard::Keycode;
use smithay::output::Output;
use smithay::reexports::calloop::timer::{TimeoutAction, Timer};
use smithay::utils::{Logical, Point};
use tracing::{debug, info};

use crate::fkmodel::{self, Key, Kind, Page};
use crate::fkplace::{self, Context, Mode, Panel, Surface, Tweak};
use crate::fkview::{self, Adjust, Button, Hit, Item, View};
use crate::render::Element;
use crate::state::DuoWc;

/// A finger on the keyboard.
#[derive(Debug, Clone)]
enum Touch {
    /// On a key (its view's panel, the key).
    Key { key: Key, held: bool, down: u32 },
    /// On a button, a suggestion, beside the menu, the ground: acts when lifted.
    Tap(Hit),
    /// Dragging a handle: where it started (screen-local).
    Handle { output: String, name: &'static str, start: (f64, f64), at: (f64, f64) },
}

/// The keyboard's state.
pub struct Osk {
    /// Folio asked duo-wc to draw it (with its claim).
    pub draw: bool,
    settings: fkplace::Settings,
    typist: fkmodel::Typist,
    words: fkmodel::Words,
    suggestions: Vec<String>,
    menu: bool,
    adjust: Adjust,
    touches: HashMap<u32, Touch>,
    surfaces: Vec<Surface>,
    rooms: Vec<(String, f64)>,
    ctx: Context,
    views: HashMap<String, Vec<View>>,
    dirty: bool,
    drag_base: Option<Tweak>,
    /// Stacked: the window typed in, moved up, and where it goes back to.
    moved: Option<(u64, crate::snap::Target)>,
    painter: crate::paint::Painter,
    board: Option<(String, crate::laptop::Board)>,
    drawn: HashMap<String, usize>,
    /// The blur under it (crate::blur).
    pub blur: crate::blur::Blur,
    /// The settings file's time when last read or written (another writer: Settings).
    settings_mtime: Option<std::time::SystemTime>,
}

impl Default for Osk {
    fn default() -> Self {
        Osk {
            draw: false,
            settings: fkplace::load(),
            typist: Default::default(),
            words: Default::default(),
            suggestions: Vec::new(),
            menu: false,
            adjust: Adjust::No,
            touches: HashMap::new(),
            surfaces: Vec::new(),
            rooms: Vec::new(),
            ctx: Context::Tall,
            views: HashMap::new(),
            dirty: true,
            drag_base: None,
            moved: None,
            painter: Default::default(),
            board: None,
            drawn: HashMap::new(),
            blur: Default::default(),
            settings_mtime: fkplace::mtime(),
        }
    }
}

/// What a US keyboard types at `code` (when the seat's layout cannot be read).
fn us(code: u32, shifted: bool) -> String {
    use crate::laptop::code::*;
    let (plain, shift) = match code {
        N1 => ("1", "!"),
        N2 => ("2", "@"),
        N3 => ("3", "#"),
        N4 => ("4", "$"),
        N5 => ("5", "%"),
        N6 => ("6", "^"),
        N7 => ("7", "&"),
        N8 => ("8", "*"),
        N9 => ("9", "("),
        N0 => ("0", ")"),
        MINUS => ("-", "_"),
        EQUAL => ("=", "+"),
        LEFTBRACE => ("[", "{"),
        RIGHTBRACE => ("]", "}"),
        SEMICOLON => (";", ":"),
        APOSTROPHE => ("'", "\""),
        GRAVE => ("`", "~"),
        BACKSLASH => ("\\", "|"),
        COMMA => (",", "<"),
        DOT => (".", ">"),
        SLASH => ("/", "?"),
        _ => {
            let letters = "qwertyuiop..asdfghjkl.....zxcvbnm";
            let i = code.wrapping_sub(Q) as usize;
            let c = letters.chars().nth(i).filter(|c| c.is_alphabetic());
            return c
                .map(|c| if shifted { c.to_ascii_uppercase().to_string() } else { c.to_string() })
                .unwrap_or_default();
        }
    };
    if shifted { shift } else { plain }.to_owned()
}

/// The handle strip of `name` among the panels' ([`DuoWc::osk_navs`]).
fn nav_on(navs: &[(String, (fkplace::Nav, f64))], name: &str) -> (fkplace::Nav, f64) {
    navs.iter().find(|(n, _)| n == name).map(|(_, v)| *v).unwrap_or((fkplace::Nav::Bottom, fkplace::NAV_H))
}

impl Osk {
    /// Where to blur under the keyboard on `output` and how much, when its
    /// theme asks for it.
    pub fn blur_area(&self, output: &str) -> Option<(crate::overview::Rect, f64)> {
        let theme = &self.settings.theme;
        if !theme.blur || !crate::look::theme().glass() {
            return None;
        }
        let view = self.views.get(output)?.first()?;
        Some((view.ground, theme.blur_strength))
    }

    /// What `output` shows of the keyboard, front first.
    pub fn elements(&mut self, renderer: &mut GlesRenderer, output: &Output) -> Vec<Element> {
        let name = output.name();
        let Some(views) = self.views.get(&name) else {
            return Vec::new();
        };
        let items: Vec<Item> = views.iter().flat_map(|v| v.items.iter().cloned()).collect();
        let scale = output.current_scale().fractional_scale();
        let out = self.painter.elements(renderer, &format!("osk/{name}"), &items, scale, None);
        if self.drawn.get(&name) != Some(&out.len()) {
            let fonts = self.painter.faces();
            tracing::trace!(
                output = name,
                items = items.len(),
                elements = out.len(),
                fonts,
                "Folio's keyboard drawn"
            );
            self.drawn.insert(name.clone(), out.len());
        }
        out
    }
}

impl DuoWc {
    /// The interface's colours changed: the keyboard is drawn again in them.
    pub fn osk_restyle(&mut self) {
        self.osk.dirty = true;
    }

    /// Folio claims the keyboard and (`draw`) asks duo-wc to draw it.
    pub fn set_osk_draw(&mut self, draw: bool) {
        if self.osk.draw != draw {
            info!(draw, "Folio's keyboard: drawn by duo-wc");
            self.osk.draw = draw;
            self.osk.dirty = true;
        }
    }

    /// The panel typed on, when the keyboard is to show.
    fn osk_wanted(&self) -> Option<String> {
        if !self.osk.draw || !self.keyboard_claim.held(std::time::Instant::now()) {
            return None;
        }
        if self.overview_there()
            || self.lock.locked
            || self.laptop_on()
            || self.ambient.is_some()
            || self.carry.drag.is_some()
        {
            return None;
        }
        // the drawer's search field (crate::dockstate) wants it on the drawer's panel
        if let Some(output) = self.dock_typing_output() {
            return Some(output);
        }
        let output = self.text_input_output()?;
        let now = std::time::Instant::now();
        let drawer =
            self.outputs.iter().any(|o| crate::drawer::with(|d| d.interactive_on(&o.name(), now)).is_some());
        (!drawer).then_some(output)
    }

    /// The phone's lit panels (global logical px).
    fn osk_panels(&self) -> Vec<Panel> {
        self.outputs
            .iter()
            .filter(|o| o.name().starts_with("DSI") && self.is_lit(&o.name()) && self.pose.in_use(&o.name()))
            .filter_map(|o| {
                let g = self.space.output_geometry(o)?;
                Some(Panel {
                    name: o.name(),
                    x: g.loc.x as f64,
                    y: g.loc.y as f64,
                    w: g.size.w as f64,
                    h: g.size.h as f64,
                })
            })
            .collect()
    }

    /// The room the keyboard takes at the bottom of `output` (logical px).
    pub fn osk_room(&self, output: &str) -> i32 {
        self.osk.rooms.iter().find(|(o, _)| o == output).map(|(_, r)| r.round() as i32).unwrap_or(0)
    }

    /// Where the keyboard is on `output` (on the panel), while it is there.
    pub fn osk_rect(&self, output: &str) -> Option<crate::overview::Rect> {
        self.osk.views.get(output)?.first().map(|v| v.ground)
    }

    /// Keep the settings (and know the file's time, so a change by another
    /// writer, the Settings app, is told from our own).
    fn osk_save(&mut self) {
        fkplace::save(&self.osk.settings);
        self.osk.settings_mtime = fkplace::mtime();
    }

    /// The keyboard's handle strip on each panel: on the edge the handle is on
    /// (crate::handle), and how deep.
    fn osk_navs(&self, panels: &[Panel]) -> Vec<(String, (fkplace::Nav, f64))> {
        panels
            .iter()
            .map(|p| {
                let nav = match self.home_edge(&p.name) {
                    crate::gesture::Edge::Bottom => fkplace::Nav::Bottom,
                    crate::gesture::Edge::Left => fkplace::Nav::Left,
                    crate::gesture::Edge::Right => fkplace::Nav::Right,
                    crate::gesture::Edge::Top => fkplace::Nav::None,
                };
                // where Folio's taskbar shows, the keyboard sits above it (crate::taskbar)
                let strip = self.taskbar_shows(&p.name).then(|| self.taskbar_depth(&p.name));
                (p.name.clone(), (nav, crate::taskbar::nav_depth(strip)))
            })
            .collect()
    }

    /// Where the keyboard's top would be for an app typed in on `output`
    /// (global logical px), where it takes room from the app: not stacked
    /// (it has the lower panel), not floating, not in laptop mode (no
    /// keyboard of ours). For the room Android makes (crate::androidkbd).
    pub fn osk_top_over(&self, output: &str) -> Option<f64> {
        if self.laptop_on() {
            return None;
        }
        let panels = self.osk_panels();
        let ctx = fkplace::context(&panels);
        let navs = self.osk_navs(&panels);
        let nav_of = |name: &str| nav_on(&navs, name);
        let (_, rooms) = fkplace::surfaces_clear(
            &panels,
            Some(output),
            self.osk.settings.mode(ctx),
            &self.osk.settings.tweak(ctx),
            nav_of,
        );
        let (on, room) = rooms.into_iter().find(|(o, _)| o == output)?;
        let panel = panels.iter().find(|p| p.name == on)?;
        Some(panel.y + panel.h - room)
    }

    /// Whether Folio's keyboard is the one drawn (claimed by Folio).
    pub fn osk_ours(&self) -> bool {
        self.osk.draw && self.keyboard_claim.held(std::time::Instant::now())
    }

    /// Whether its size is being changed by a finger now.
    pub fn osk_adjusting(&self) -> bool {
        self.osk.adjust != Adjust::No
    }

    /// Once per turn of the event loop: where the keyboard is (or that it is
    /// not), the apps' room, its picture.
    pub fn osk_update(&mut self) {
        let wanted = self.osk_wanted();
        if wanted.is_some() && self.osk.surfaces.is_empty() {
            // coming up: the settings again if the Settings app changed them
            let now = fkplace::mtime();
            if now != self.osk.settings_mtime {
                self.osk.settings = fkplace::load();
                self.osk.settings_mtime = now;
                self.osk.dirty = true;
            }
        }
        let panels = if wanted.is_some() { self.osk_panels() } else { Vec::new() };
        let ctx = if panels.is_empty() { self.osk.ctx } else { fkplace::context(&panels) };
        let mode = self.osk.settings.mode(ctx);
        let tweak = self.osk.settings.tweak(ctx);
        let navs = self.osk_navs(&panels);
        let nav_of = |name: &str| nav_on(&navs, name);
        let (surfaces, rooms) = fkplace::surfaces_clear(&panels, wanted.as_deref(), mode, &tweak, nav_of);
        let was_shown = !self.osk.surfaces.is_empty();
        let shown = !surfaces.is_empty();
        if surfaces != self.osk.surfaces || ctx != self.osk.ctx {
            self.osk.surfaces = surfaces;
            self.osk.ctx = ctx;
            self.osk.dirty = true;
        }
        // While resizing or moving, the apps keep their room until the end
        // (an app laid out again at every move of the finger).
        // typed into the drawer's search (crate::dockstate): over the apps, which keep their room
        // typed into an Android app: Android makes the room itself (crate::androidkbd)
        let rooms = if self.dock_typing() || self.android_typing() { Vec::new() } else { rooms };
        // Multitasking, until it has gone: the windows keep their size (window_zone). As it closed
        // the app asked for the keyboard a moment later: they were laid out without it, then
        // with it again, under the cards flying back.
        if self.osk.adjust == Adjust::No && rooms != self.osk.rooms && !self.overview_there() {
            self.osk.rooms = rooms;
            self.place_all();
        }
        if shown != was_shown {
            if !shown {
                self.osk_let_go_all();
                self.osk.menu = false;
                self.osk.adjust = Adjust::No;
                self.osk.words = Default::default();
                self.osk.suggestions.clear();
                self.osk_words_changed();
            }
            debug!(shown, "Folio's keyboard");
        }
        // (not for the drawer's search: no window is typed in)
        let stacked_up = shown && ctx == Context::Stacked && mode != Mode::Float && !self.dock_typing();
        self.osk_stacked(stacked_up, &panels);
        if std::mem::take(&mut self.osk.blur.catch_up) {
            // a blur held back (blurred a moment ago): drawn again once the wait is over
            let timer = Timer::from_duration(crate::blur::MIN_GAP);
            let _ = self.loop_handle.insert_source(timer, |_, _, state: &mut DuoWc| {
                state.queue_redraw_all();
                TimeoutAction::Drop
            });
        }
        if self.osk.dirty {
            self.osk.dirty = false;
            self.osk_build_views();
            self.queue_redraw_all();
        }
    }

    /// Whether the window `id` spans both panels but for the keyboard, which holds it on the
    /// upper one for now.
    pub fn osk_holds_span(&self, id: u64) -> bool {
        matches!(&self.osk.moved, Some((moved, crate::snap::Target::Span)) if *moved == id)
    }

    /// Stacked, the window typed in goes up to the upper panel while the
    /// keyboard is on the lower one (only that window: moving another would
    /// take the keyboard focus from it), and back after.
    fn osk_stacked(&mut self, up: bool, panels: &[Panel]) {
        use crate::snap::Target;
        if self.carry.drag.is_some() {
            // a window carried (the keyboard hides meanwhile): nothing moves under the finger
            return;
        }
        if self.taskview.open {
            // the overview hides the keyboard: the window typed in goes back after it (moving
            // it now activates it, which closed the overview the moment it opened)
            return;
        }
        if up && self.osk.moved.is_none() {
            let (Some(lower), Some(upper)) = (
                panels.iter().max_by(|a, b| a.y.total_cmp(&b.y)).map(|p| p.name.clone()),
                panels.iter().min_by(|a, b| a.y.total_cmp(&b.y)).map(|p| p.name.clone()),
            ) else {
                return;
            };
            let Some(id) = self.text_input_window() else {
                return;
            };
            let Some(window) = self.window_by_id(id) else {
                return;
            };
            let back = match &*crate::state::window_data(&window).placement.borrow() {
                crate::state::Placement::Span => Target::Span,
                crate::state::Placement::Output(o) if *o == lower => Target::Panel(lower.clone()),
                _ => return,
            };
            self.apply_target(&window, Some(&Target::Panel(upper)));
            self.osk.moved = Some((id, back));
        } else if !up {
            if let Some((id, back)) = self.osk.moved.take() {
                // back where it was, unless it went home meanwhile (it stays set aside)
                if let Some(window) =
                    self.window_by_id(id).filter(|w| !*crate::state::window_data(w).minimized.borrow())
                {
                    self.apply_target(&window, Some(&back));
                }
            }
        }
    }

    fn osk_label(&mut self) -> HashMap<(u32, bool), String> {
        let names = self.kbd.names();
        let key = format!("{}|{}|{}|{}", names.model, names.layout, names.variant, names.options);
        if self.osk.board.as_ref().map(|(k, _)| k != &key).unwrap_or(true) {
            self.osk.board = crate::laptop::Board::compile(&names, &self.kbd.list).map(|b| (key, b));
        }
        let group = self.keyboard_active();
        let mut out = HashMap::new();
        let caps = self.osk.board.as_ref().and_then(|(_, b)| b.group(group)).map(|g| g.caps.clone());
        for code in crate::laptop::char_codes() {
            for shifted in [false, true] {
                let text = caps
                    .as_ref()
                    .and_then(|c| c.get(&code))
                    .map(|cap| {
                        if shifted && !cap.shift.is_empty() {
                            cap.shift.clone()
                        } else if shifted {
                            cap.base.to_uppercase()
                        } else {
                            cap.base.clone()
                        }
                    })
                    .filter(|t| !t.is_empty())
                    .unwrap_or_else(|| us(code, shifted));
                out.insert((code, shifted), text);
            }
        }
        out
    }

    fn osk_build_views(&mut self) {
        let labels = self.osk_label();
        let label = |code: u32, shifted: bool| labels.get(&(code, shifted)).cloned().unwrap_or_default();
        let numbers = self.osk.settings.numbers(self.osk.ctx);
        let ctrl_row = self.osk.settings.ctrl_row(self.osk.ctx);
        let page = self.osk.typist.page;
        let opts = fkmodel::Opts { numbers, fnkeys: self.osk.typist.fnkeys, ctrl_row };
        let rows = fkmodel::rows(page, opts);
        let split = fkmodel::split_rows(page, opts);
        let theme = self.osk.settings.theme.clone();
        let palette = fkview::palette(&theme);
        let t = &self.osk.typist;
        let mods = [
            t.latch(fkmodel::Modifier::Ctrl),
            t.latch(fkmodel::Modifier::Alt),
            t.latch(fkmodel::Modifier::Super),
        ];
        let pressed: Vec<String> = self
            .osk
            .touches
            .values()
            .filter_map(|t| if let Touch::Key { key, .. } = t { Some(key.id.clone()) } else { None })
            .collect();
        let offered = fkplace::modes(self.osk.ctx);
        let st = fkview::State {
            pressed: &pressed,
            shift: self.osk.typist.shift,
            caps: self.osk.typist.caps,
            mods,
            fnkeys: self.osk.typist.fnkeys,
            page,
            menu: self.osk.menu,
            adjust: self.osk.adjust,
            suggestions: &self.osk.suggestions,
            numbers,
            ctrl_row,
            theme: &theme,
            mode: self.osk.settings.mode(self.osk.ctx),
            offered: &offered,
            label: &label,
        };
        let mut views: HashMap<String, Vec<View>> = HashMap::new();
        for s in &self.osk.surfaces {
            views.entry(s.output.clone()).or_default().push(fkview::view(s, &rows, &split, &st, &palette));
        }
        let parts: Vec<(String, usize)> =
            views.iter().map(|(o, v)| (o.clone(), v.iter().map(|v| v.items.len()).sum())).collect();
        tracing::trace!(?parts, surfaces = ?self.osk.surfaces.iter().map(|s| (s.output.clone(), s.x, s.y, s.w, s.h)).collect::<Vec<_>>(), "Folio's keyboard laid out");
        self.osk.views = views;
    }

    // -- touches ------------------------------------------------------------------

    fn osk_hit(&self, output: &str, at: (f64, f64)) -> Option<Hit> {
        self.osk.views.get(output)?.iter().find_map(|v| v.hit(at.0, at.1))
    }

    fn osk_local(&self, output: &str, at: Point<f64, Logical>) -> Option<(f64, f64)> {
        let o = self.output_by_name(output)?;
        let g = self.space.output_geometry(&o)?;
        Some((at.x - g.loc.x as f64, at.y - g.loc.y as f64))
    }

    /// Whether the keyboard's put-away button is under (global) `at` on `output`.
    pub fn osk_button_at(&self, output: &str, at: Point<f64, Logical>) -> bool {
        self.osk_local(output, at).and_then(|l| self.osk_hit(output, l)) == Some(Hit::Button(Button::Hide))
    }

    /// Whether the keyboard is under (global) `at` on `output`.
    pub fn osk_takes(&self, output: &str, at: Point<f64, Logical>) -> bool {
        self.osk_local(output, at).and_then(|l| self.osk_hit(output, l)).is_some()
    }

    /// A finger (or the pen's tip) down at `at` (global): the keyboard's if
    /// it is there.
    pub fn osk_touch_down(&mut self, slot: u32, output: &str, at: Point<f64, Logical>, time: u32) -> bool {
        let Some(local) = self.osk_local(output, at) else {
            return false;
        };
        let Some(hit) = self.osk_hit(output, local) else {
            return false;
        };
        match hit {
            Hit::Key(i) => {
                let Some(key) = self.osk.views.get(output).and_then(|vs| {
                    vs.iter().find_map(|v| {
                        v.hit(local.0, local.1).and_then(|_| v.laid.get(i)).map(|l| l.key.clone())
                    })
                }) else {
                    return true;
                };
                let events = self.osk.typist.press(&key);
                self.osk_type(&events, time);
                self.osk_feel(&key);
                if key.hint.is_some() {
                    self.osk_arm_hold(slot, key.id.clone(), time);
                }
                self.osk.touches.insert(slot, Touch::Key { key, held: false, down: time });
            }
            Hit::Handle(name) => {
                self.osk.drag_base = Some(self.osk.settings.tweak(self.osk.ctx));
                if self.osk.adjust == Adjust::No && name == "move" {
                    // a floating keyboard's grab bar or toolbar: moved at once
                    self.osk.adjust = Adjust::Move;
                    self.osk.touches.insert(
                        slot,
                        Touch::Handle { output: output.to_owned(), name, start: local, at: local },
                    );
                    self.osk_tap_move_once(slot);
                    return true;
                }
                self.osk
                    .touches
                    .insert(slot, Touch::Handle { output: output.to_owned(), name, start: local, at: local });
            }
            other => {
                self.osk.touches.insert(slot, Touch::Tap(other));
            }
        }
        self.osk.dirty = true;
        self.osk_update();
        true
    }

    /// A floating keyboard moved by its bar: the move mode only while the
    /// finger is down (marked so the lift ends it).
    fn osk_tap_move_once(&mut self, slot: u32) {
        if let Some(Touch::Handle { name, .. }) = self.osk.touches.get_mut(&slot) {
            *name = "move-once";
        }
        self.osk.dirty = true;
        self.osk_update();
    }

    /// A finger moves (`fx`, `fy`: the fraction of its device's range); true
    /// when it is the keyboard's.
    pub fn osk_touch_motion(&mut self, slot: u32, fx: f64, fy: f64) -> bool {
        let Some(touch) = self.osk.touches.get(&slot).cloned() else {
            return false;
        };
        if let Touch::Handle { output, name, start, .. } = touch {
            let Some(at) = crate::input::touch_location(self, &output, |w| fx * w as f64, |h| fy * h as f64)
            else {
                return true;
            };
            let Some(local) = self.osk_local(&output, at) else {
                return true;
            };
            if let Some(Touch::Handle { at, .. }) = self.osk.touches.get_mut(&slot) {
                *at = local;
            }
            self.osk_drag(&output, name, (local.0 - start.0, local.1 - start.1), false);
        }
        true
    }

    fn osk_drag(&mut self, output: &str, name: &'static str, d: (f64, f64), done: bool) {
        let Some(base) = self.osk.drag_base else {
            return;
        };
        let Some(panel) = self.osk_panels().into_iter().find(|p| p.name == output) else {
            return;
        };
        let name = if name == "move-once" { "move" } else { name };
        let mode = self.osk.settings.mode(self.osk.ctx);
        let size = (panel.w, panel.h);
        let panels = self.osk_panels();
        let (ctx, right) = (self.osk.ctx, fkplace::on_right(&panels, output));
        let strip = nav_on(&self.osk_navs(&panels), output);
        let nav = if strip.0 == fkplace::Nav::Bottom { strip.1 } else { 0.0 };
        // as it is on this screen, dragged there, and back
        let mut t = fkplace::as_on(&base, ctx, mode, right, panel.w);
        if mode == fkplace::Mode::Float {
            t = fkplace::floated(&t, size, strip);
        }
        t = fkplace::drag(&t, ctx, mode, name, d, size, nav);
        if mode == fkplace::Mode::Float {
            t = fkplace::floated(&t, size, strip);
        }
        self.osk.settings.set_tweak(ctx, fkplace::as_on(&t, ctx, mode, right, panel.w));
        if done {
            self.osk.drag_base = None;
            self.osk_save();
        }
        self.osk_update();
    }

    /// A finger lifts; true when it was the keyboard's.
    pub fn osk_touch_up(&mut self, slot: u32, time: u32) -> bool {
        let Some(touch) = self.osk.touches.remove(&slot) else {
            return false;
        };
        self.touch_slots.remove(&slot);
        match touch {
            Touch::Key { key, held, .. } => {
                let shortcut = self.osk.typist.any_mod();
                let before = (self.osk.typist.page, self.osk.typist.shift, self.osk.typist.caps);
                let events = self.osk.typist.release(&key, held, time as u64);
                self.osk_type(&events, time);
                if shortcut {
                    // Ctrl+C and the like are not text: no word being typed after one
                    self.osk.words = Default::default();
                    self.osk_words_changed();
                } else if !held {
                    self.osk_track(&key);
                }
                if before != (self.osk.typist.page, self.osk.typist.shift, self.osk.typist.caps) {
                    self.osk.dirty = true;
                }
            }
            Touch::Handle { output, name, start, at } => {
                self.osk_drag(&output, name, (at.0 - start.0, at.1 - start.1), true);
                if name == "move-once" {
                    self.osk.adjust = Adjust::No;
                    self.osk.rooms.clear();
                }
            }
            Touch::Tap(hit) => self.osk_tap_hit(hit, time),
        }
        self.osk.dirty = true;
        self.osk_update();
        true
    }

    /// Every finger on the keyboard let go (a touch cancelled, the keyboard gone).
    pub fn osk_touch_cancel(&mut self) {
        self.osk_let_go_all();
        self.osk.dirty = true;
    }

    fn osk_let_go_all(&mut self) {
        let time = crate::turnlog::monotonic_now().as_millis() as u32;
        let touches: Vec<Touch> = self.osk.touches.drain().map(|(_, t)| t).collect();
        for t in touches {
            if let Touch::Key { key, .. } = t {
                if matches!(key.kind, Kind::Backspace | Kind::Space | Kind::Enter) {
                    self.osk_type(&[(key.code, false)], time);
                }
            }
        }
    }

    fn osk_tap_hit(&mut self, hit: Hit, time: u32) {
        let ctx = self.osk.ctx;
        match hit {
            Hit::Button(Button::Hide) => {
                self.osk.menu = false;
                if self.dock_typing() {
                    // the drawer's search lets the keyboard go (the app under it keeps its own)
                    self.dock_stop_typing();
                } else {
                    self.put_keyboard_away();
                }
            }
            Hit::Button(Button::Menu) => self.osk.menu = true,
            Hit::Button(Button::Close) | Hit::Beside => self.osk.menu = false,
            Hit::Button(Button::Mode(m)) => {
                self.osk.menu = false;
                self.osk.settings.set_mode(ctx, m);
                self.osk_save();
            }
            Hit::Button(Button::Resize) => {
                self.osk.menu = false;
                self.osk.adjust = Adjust::Resize;
            }
            Hit::Button(Button::Move) => {
                self.osk.menu = false;
                self.osk.adjust = Adjust::Move;
            }
            Hit::Button(Button::Numbers) => {
                self.osk.menu = false;
                let on = !self.osk.settings.numbers(ctx);
                self.osk.settings.set_numbers(ctx, on);
                self.osk_save();
            }
            Hit::Button(Button::CtrlRow) => {
                let on = !self.osk.settings.ctrl_row(ctx);
                self.osk.settings.set_ctrl_row(ctx, on);
                self.osk_save();
            }
            Hit::Button(Button::Theme) => {
                let t = &mut self.osk.settings.theme;
                t.preset = t.preset.next();
                // Glass is the see-through one: over the blur
                t.blur = t.preset == fkplace::Preset::Glass || (t.blur && t.preset != fkplace::Preset::Night);
                self.osk_save();
            }
            Hit::Button(Button::Blur) => {
                self.osk.settings.theme.blur = !self.osk.settings.theme.blur;
                self.osk_save();
            }
            Hit::Button(Button::Done) => {
                self.osk.adjust = Adjust::No;
                self.osk_save();
            }
            Hit::Button(Button::Reset) => {
                self.osk.settings.reset(ctx);
                self.osk_save();
            }
            Hit::Suggest(i) => {
                if let Some(word) = self.osk.suggestions.get(i).cloned() {
                    let labels = self.osk_label();
                    let events = fkmodel::replace_word(&self.osk.words.current, &word, |c, s| {
                        labels.get(&(c, s)).cloned().unwrap_or_default()
                    });
                    self.osk_type(&events, time);
                    self.osk.words.previous = word.to_lowercase();
                    self.osk.words.current.clear();
                    if self.osk.typist.shift && !self.osk.typist.caps {
                        self.osk.typist.shift = false;
                    }
                    self.osk_feel_kind("suggestion");
                    self.osk_words_changed();
                }
            }
            _ => {}
        }
    }

    fn osk_type(&mut self, events: &[(u32, bool)], time: u32) {
        if self.dock_typing() {
            // into the drawer's search field, not an app
            let labels = self.osk_label();
            self.dock_keys(events, &|code, shift| labels.get(&(code, shift)).cloned());
            return;
        }
        for &(code, pressed) in events {
            let state = if pressed { KeyState::Pressed } else { KeyState::Released };
            crate::input::key_input(self, Keycode::new(code + 8), state, time);
        }
    }

    /// The word being typed follows the key that typed (for the suggestions).
    fn osk_track(&mut self, key: &Key) {
        if self.dock_typing() {
            return; // the drawer's search: no suggestions
        }
        if self.osk_sensitive() {
            self.osk_words_changed();
            return;
        }
        match key.kind {
            Kind::Char => {
                let shift = key.shifted || (self.osk.typist.shift && self.osk.typist.page == Page::Letters);
                let labels = self.osk_label();
                let text = labels.get(&(key.code, shift)).cloned().unwrap_or_default();
                self.osk.words.typed(&text);
            }
            Kind::Space | Kind::Enter => self.osk.words.typed(" "),
            Kind::Backspace => self.osk.words.backspace(),
            _ => return,
        }
        self.osk_words_changed();
    }

    /// The field typed in is a password, a PIN or marked sensitive; or an
    /// Android app's, which does not say (it may be one).
    fn osk_sensitive(&self) -> bool {
        self.android_typing()
            || self
                .keyboard_focus_client()
                .and_then(|c| self.textspy.enabled_of(&c))
                .is_some_and(|s| s.sensitive)
    }

    fn osk_words_changed(&mut self) {
        if self.osk_sensitive() {
            // nothing of a password is kept or told, no suggestions for it
            self.osk.words = Default::default();
            self.set_osk_suggestions(Vec::new());
            return;
        }
        let ev = serde_json::json!({
            "event": "keyboard_words",
            "previous": self.osk.words.previous,
            "current": self.osk.words.current,
        });
        crate::ipc::broadcast_trusted(self, &ev);
    }

    /// Folio's suggestions for the word being typed (up to three).
    pub fn set_osk_suggestions(&mut self, words: Vec<String>) {
        let words: Vec<String> = words.into_iter().take(3).collect();
        if words != self.osk.suggestions {
            self.osk.suggestions = words;
            self.osk.dirty = true;
        }
    }

    fn osk_feel(&mut self, key: &Key) {
        let kind = match key.kind {
            Kind::Char => "char",
            Kind::Backspace => "backspace",
            Kind::Space => "space",
            Kind::Enter => "enter",
            _ => "special",
        };
        self.osk_feel_kind(kind);
    }

    /// A key down: Folio plays the haptic (feedbackd's button-pressed).
    fn osk_feel_kind(&mut self, kind: &str) {
        // the shell's alone: when keys go down is what is typed, near enough
        crate::ipc::broadcast_trusted(self, &serde_json::json!({ "event": "keyboard_key", "kind": kind }));
    }

    /// A key with a hint held [`fkmodel::HINT_HOLD_MS`]: its hint typed.
    fn osk_arm_hold(&mut self, slot: u32, id: String, down: u32) {
        let timer = Timer::from_duration(std::time::Duration::from_millis(fkmodel::HINT_HOLD_MS));
        let _ = self.loop_handle.insert_source(timer, move |_, _, state: &mut DuoWc| {
            let key = match state.osk.touches.get(&slot) {
                Some(Touch::Key { key, held: false, down: d, .. }) if key.id == id && *d == down => {
                    key.clone()
                }
                _ => return TimeoutAction::Drop,
            };
            let events = state.osk.typist.hold(&key);
            let time = crate::turnlog::monotonic_now().as_millis() as u32;
            state.osk_type(&events, time);
            if let Some(Touch::Key { held, .. }) = state.osk.touches.get_mut(&slot) {
                *held = true;
            }
            state.osk_feel_kind("hold");
            state.osk.dirty = true;
            state.osk_update();
            TimeoutAction::Drop
        });
    }
}
