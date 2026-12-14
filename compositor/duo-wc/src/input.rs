//! Input: each touchscreen drives its own panel.
//!
//! duo2-touchd makes two multitouch devices, "Surface Duo 2 Touchscreen Left" and
//! "... Right", and a udev rule names their panel in `WL_OUTPUT` (DSI-1 / DSI-2),
//! which libinput hands back as the device's output name. Each device's range is
//! its own panel, so a touch is the device's normalised position on THAT output's
//! rectangle in the global space.
//!
//! The kernel's own HID devices for the same digitizer ("spi 045E:0C1D
//! Touchscreen", single touch, both panels folded into one coordinate space with no
//! panel id; and the "Stylus") cannot be mapped to a panel, so any touch or tablet
//! device without an output name is switched off in libinput and never reaches a
//! client.
//!
//! A rotated output (`set_rotation`) turns its touches with it
//! ([`crate::rotation::touch_to_local`]).
//!
//! **Dark panels.** A touch that goes down on a panel that shows no picture
//! never reaches a client, nor does the rest of that touch point (motion, up):
//! a panel that is off, and also one that is lit for the power rules but whose
//! picture is not on the glass yet (waking, held black for the other panel,
//! its first frame since it came on not flipped yet; [`crate::power::
//! touch_on_panel`]). A panel that goes dark under a finger cancels the touch
//! for the clients. With `touch_wake = on` a touch on a dark SCREEN (no panel
//! lit) wakes it; the waking touch itself is still not delivered. Off by
//! default: on a phone only the power key wakes.
//!
//! **Keys.** The power key (KEY_POWER, the PMIC's "pmic_pwrkey") is the
//! compositor's: a short press (under [`crate::power::LONG_PRESS_MS`]) switches
//! the screen off or on, held it brings the power menu ([`crate::powermenu`];
//! the PMIC's hardware reset lives much further on), twice does what the owner
//! chose and with volume down it takes a screenshot ([`crate::powerkeys`]),
//! and it never reaches a client. While a call rings aloud the
//! first short press silences it instead ([`crate::power::RingHold`]). Other keys are delivered while
//! anything is lit and dropped (press and its release) while the screen is dark.
//! Every delivered touch or key restarts the idle timer.
//!
//! **Volume keys** (KEY_VOLUMEUP from gpio-keys, KEY_VOLUMEDOWN from the PMIC's
//! "pmic_resin", KEY_MUTE from a plugged keyboard) are the shell's: never
//! delivered to a client, announced on the event stream instead, press and
//! release (the shell repeats while a key is held), with the panel for the
//! volume display: the active panel while anything is lit, none while the
//! screen is dark. As on a phone they work in the dark and do NOT wake the
//! screen (the shell changes the volume and shows nothing); while lit a press
//! restarts the idle timer.
//!
//! **Edge swipes** ([`crate::gesture`]). A touch that goes down in a lit
//! panel's bottom edge zone is held back until it is clear whether it is a
//! swipe up or not (delivered after all, from where it went down). A swipe is
//! never delivered: it is followed until it stops and holds (the task
//! overview opens) or lifts (announced on the event stream as `edge_swipe`
//! with its kind, `short` or `long`, for the shell's dock or app grid).
//!
//! **The task overview** ([`crate::taskview`]) takes the touches on its
//! panels below the status bar (not those on overlay surfaces, the dock).
//!
//! **A split's divider** ([`crate::tiling`]) takes a touch that goes down on
//! it while the pair is the front of its panel: the finger shares the room.
//!
//! **The pen** ([`crate::tablet`]): duo2-touchd's tablet devices, one per
//! panel like the touchscreens; a tablet-v2 tool for the clients that take
//! one, the tip as a touch point (through the touch path here, edge swipes
//! included) for the others.
//!
//! **The pen's top button** ([`crate::penbutton`]): a Surface pen paired over
//! Bluetooth is a key device; every key of it is the compositor's (never the
//! seat's), its three presses go to the event stream for the shell.
//!
//! **Laptop mode's keyboard panel** ([`crate::laptopmode`]) takes every touch
//! on it (its keys go into the seat through [`key_input`], like a plugged
//! keyboard's; its touchpad drives the pointer); on its desk panel a finger
//! on a window's title bar moves the window ([`crate::desk`]).
//!
//! A pointer exists only while something drives one: a plugged mouse
//! ([`crate::pointer`]), an external display's touchpad panel, laptop
//! mode's touchpad.

use anyhow::{anyhow, Result};
use smithay::backend::input::{Event, InputEvent, KeyState, KeyboardKeyEvent};
use smithay::backend::libinput::{LibinputInputBackend, LibinputSessionInterface};
use smithay::backend::session::libseat::LibSeatSession;
use smithay::input::keyboard::{FilterResult, Keysym, ModifiersState};
use smithay::input::touch::{DownEvent, MotionEvent, UpEvent};
use smithay::reexports::calloop::{self, EventSource, Poll, PostAction, Readiness, Token, TokenFactory};
use smithay::reexports::input::event::touch::{TouchEventPosition, TouchEventSlot};
use smithay::reexports::input::{self as libinput, DeviceCapability, Libinput, SendEventsMode};
use smithay::utils::{Logical, Point, SERIAL_COUNTER};
use std::os::fd::OwnedFd;
use std::time::{Duration, Instant};
use tracing::{debug, info, warn};

use crate::gesture::{Area, Held, Swipe, SwipeKind, Verdict};
use crate::power::PowerPress;
use crate::rotation::Rotation;
use crate::state::{DuoWc, HeldTouch, SwipeTouch, TouchSlot};

/// The evdev code of the power key (linux/input-event-codes.h).
const KEY_POWER: u32 = 116;
const KEY_ESC: u32 = 1;
/// The evdev codes of the volume keys.
const KEY_MUTE: u32 = 113;
const KEY_VOLUMEDOWN: u32 = 114;
const KEY_VOLUMEUP: u32 = 115;
/// xkb keycodes are evdev codes plus 8.
const XKB_OFFSET: u32 = 8;

/// Open libinput on the session's seat.
pub fn init(session: &LibSeatSession, seat_name: &str) -> Result<TimedInput> {
    let interface =
        SeatInterface { inner: LibinputSessionInterface::from(session.clone()), closer: LateCloser::new() };
    let mut context = Libinput::new_with_udev(interface);
    context
        .udev_assign_seat(seat_name)
        .map_err(|_| anyhow!("failed to assign the libinput seat {seat_name}"))?;
    Ok(TimedInput { inner: LibinputInputBackend::new(context) })
}

/// An open through the seat slower than this is logged (debug).
const SLOW_OPEN: Duration = Duration::from_millis(4);

/// libinput's way to the devices: the seat's (libseat), with the last close
/// of a device off the loop.
///
/// Closing the last descriptor of an evdev device waits in the kernel for an
/// RCU grace period (`evdev_release` -> `input_close_device` ->
/// `synchronize_rcu`), 15-24 ms measured on the phone, in whichever thread
/// closes it. libinput closes a device that went inside its dispatch, on the
/// loop: the pen's Bluetooth key device goes at every reconnect (each time
/// the pen comes near the screen), and every frame waited. Here the seat
/// still closes the device at once (seatd revokes it, the session forgets
/// it), but a duplicate of the descriptor keeps the file open, and the
/// [`LateCloser`]'s thread closes it: the wait is that thread's.
struct SeatInterface {
    inner: LibinputSessionInterface<LibSeatSession>,
    closer: LateCloser,
}

impl libinput::LibinputInterface for SeatInterface {
    fn open_restricted(&mut self, path: &std::path::Path, flags: i32) -> Result<OwnedFd, i32> {
        let started = Instant::now();
        let fd = self.inner.open_restricted(path, flags);
        let took = started.elapsed();
        if took > SLOW_OPEN {
            debug!(path = %path.display(), ms = took.as_secs_f64() * 1000.0, "a slow device open");
        }
        fd
    }

    fn close_restricted(&mut self, fd: OwnedFd) {
        let last = fd.try_clone().ok();
        self.inner.close_restricted(fd);
        if let Some(last) = last {
            self.closer.close(last);
        }
    }
}

/// Closes descriptors on a thread of its own ([`SeatInterface`]); in place
/// if that thread could not be started or has gone.
pub struct LateCloser {
    tx: Option<std::sync::mpsc::Sender<OwnedFd>>,
}

impl Default for LateCloser {
    fn default() -> Self {
        Self::new()
    }
}

impl LateCloser {
    pub fn new() -> Self {
        let (tx, rx) = std::sync::mpsc::channel::<OwnedFd>();
        let spawned = std::thread::Builder::new().name("fd-closer".into()).spawn(move || {
            for fd in rx {
                drop(fd);
            }
        });
        match spawned {
            Ok(_) => LateCloser { tx: Some(tx) },
            Err(err) => {
                warn!(?err, "no thread to close devices: they close on the loop");
                LateCloser { tx: None }
            }
        }
    }

    /// Close `fd` soon, not here.
    pub fn close(&self, fd: OwnedFd) {
        if let Some(tx) = &self.tx {
            if let Err(std::sync::mpsc::SendError(fd)) = tx.send(fd) {
                drop(fd);
            }
        }
    }
}

/// A turn of the input source that holds the loop longer than this is logged.
pub const SLOW_INPUT_TURN: Duration = Duration::from_millis(8);

/// What one turn of the input source did, and how long it held the loop:
/// libinput's own dispatch (reading the devices; udev hotplug, which opens a
/// new device through the seat and closes a gone one) and our handlers.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct InputTurn {
    pub events: u32,
    pub added: u32,
    pub removed: u32,
    pub handlers: Duration,
    pub total: Duration,
}

impl InputTurn {
    fn count<B: smithay::backend::input::InputBackend>(&mut self, event: &InputEvent<B>) {
        self.events += 1;
        match event {
            InputEvent::DeviceAdded { .. } => self.added += 1,
            InputEvent::DeviceRemoved { .. } => self.removed += 1,
            _ => {}
        }
    }

    /// The log line of a slow turn (over [`SLOW_INPUT_TURN`]), else None.
    pub fn slow(&self) -> Option<String> {
        if self.total <= SLOW_INPUT_TURN {
            return None;
        }
        let ms = |d: Duration| d.as_secs_f64() * 1000.0;
        Some(format!(
            "input turn held the loop {:.1} ms (libinput {:.1}, handlers {:.1}): {} events, devices +{} -{}",
            ms(self.total),
            ms(self.total.saturating_sub(self.handlers)),
            ms(self.handlers),
            self.events,
            self.added,
            self.removed,
        ))
    }
}

/// libinput as the loop's input source, each turn timed ([`InputTurn`]).
pub struct TimedInput {
    inner: LibinputInputBackend,
}

impl EventSource for TimedInput {
    type Event = InputEvent<LibinputInputBackend>;
    type Metadata = ();
    type Ret = ();
    type Error = std::io::Error;

    fn process_events<F>(
        &mut self,
        readiness: Readiness,
        token: Token,
        mut callback: F,
    ) -> std::io::Result<PostAction>
    where
        F: FnMut(Self::Event, &mut ()),
    {
        let started = Instant::now();
        let mut turn = InputTurn::default();
        let ret = self.inner.process_events(readiness, token, |event, meta| {
            turn.count(&event);
            let t = Instant::now();
            callback(event, meta);
            turn.handlers += t.elapsed();
        });
        turn.total = started.elapsed();
        if let Some(line) = turn.slow() {
            info!("{line}");
        }
        ret
    }

    fn register(&mut self, poll: &mut Poll, factory: &mut TokenFactory) -> calloop::Result<()> {
        self.inner.register(poll, factory)
    }

    fn reregister(&mut self, poll: &mut Poll, factory: &mut TokenFactory) -> calloop::Result<()> {
        self.inner.reregister(poll, factory)
    }

    fn unregister(&mut self, poll: &mut Poll) -> calloop::Result<()> {
        self.inner.unregister(poll)
    }
}

/// Forward an input event.
pub fn handle(state: &mut DuoWc, event: InputEvent<LibinputInputBackend>) {
    match event {
        InputEvent::DeviceAdded { mut device } => {
            device_added(&mut device);
            // A Surface pen's Bluetooth device (its top button): the
            // compositor's, nothing else's (crate::penbutton): never a
            // pointer, a tablet or a hardware keyboard of the seat.
            if crate::penbutton::device_added(&mut device) {
                return;
            }
            crate::tablet::device_added(state, &device);
            // A keyboard one can type on (a Bluetooth one): the on-screen
            // keyboard stays folded while it is there (crate::devicestate).
            let typing = crate::devicestate::is_typing_keyboard(
                device.has_capability(DeviceCapability::Keyboard),
                |key| device.keyboard_has_key(key).ok(),
            );
            state.device_state.device_added(device.sysname(), &device.name(), typing);
            // A mouse or a touchpad: the seat's pointer (crate::pointer).
            state.pointer_device_added(&device);
        }
        InputEvent::DeviceRemoved { device } => {
            crate::tablet::device_removed(state, &device);
            crate::penbutton::device_removed(&device);
            state.device_state.device_removed(device.sysname());
            state.pointer_device_removed(&device);
        }
        // A mouse or a touchpad (crate::pointer); only the devices taken as
        // one (never the digitizer's own HID collections).
        InputEvent::PointerMotion { event } => {
            if state.pointer.devices.contains(Event::device(&event).sysname()) {
                let delta = smithay::backend::input::PointerMotionEvent::delta(&event);
                state.pointer_motion(delta.x, delta.y, Event::time_msec(&event));
            }
        }
        InputEvent::PointerMotionAbsolute { event } => {
            if state.pointer.devices.contains(Event::device(&event).sysname()) {
                let fx =
                    smithay::backend::input::AbsolutePositionEvent::x_transformed(&event, 1_000_000) / 1e6;
                let fy =
                    smithay::backend::input::AbsolutePositionEvent::y_transformed(&event, 1_000_000) / 1e6;
                state.pointer_motion_absolute(fx, fy, Event::time_msec(&event));
            }
        }
        InputEvent::PointerButton { event } => {
            if state.pointer.devices.contains(Event::device(&event).sysname()) {
                let button = smithay::backend::input::PointerButtonEvent::button_code(&event);
                let pressed = smithay::backend::input::PointerButtonEvent::state(&event)
                    == smithay::backend::input::ButtonState::Pressed;
                state.pointer_button(button, pressed, Event::time_msec(&event));
            }
        }
        InputEvent::PointerAxis { event } => {
            if state.pointer.devices.contains(Event::device(&event).sysname()) {
                state.pointer_axis(crate::pointer::axis_frame(&event));
            }
        }
        InputEvent::TabletToolProximity { event } => crate::tablet::proximity(state, event),
        InputEvent::TabletToolAxis { event } => crate::tablet::axis(state, event),
        InputEvent::TabletToolTip { event } => crate::tablet::tip(state, event),
        InputEvent::TabletToolButton { event } => crate::tablet::button(state, event),
        InputEvent::Keyboard { event } => keyboard(state, event),
        InputEvent::TouchDown { event } => {
            let output = Event::device(&event).output_name().map(|o| o.into_owned());
            let (fx, fy) = (event.x_transformed(1_000_000) / 1e6, event.y_transformed(1_000_000) / 1e6);
            touch_down(state, output, event.seat_slot(), Event::time_msec(&event), fx, fy);
        }
        InputEvent::TouchMotion { event } => {
            let (fx, fy) = (event.x_transformed(1_000_000) / 1e6, event.y_transformed(1_000_000) / 1e6);
            touch_motion(state, event.seat_slot(), Event::time_msec(&event), fx, fy);
        }
        InputEvent::TouchUp { event } => touch_up(state, event.seat_slot(), Event::time_msec(&event)),
        InputEvent::TouchFrame { .. } => touch_frame(state),
        InputEvent::TouchCancel { .. } => {
            state.trackpad_cancel();
            state.laptop_touch_cancel();
            if state.desk.drag.as_ref().map(|d| d.touch.is_some()) == Some(true) {
                state.desk_drag_cancel();
            }
            state.cancel_all_touches();
            state.touch_slots.clear();
            state.pending_focus.clear();
            state.osk_keys.clear();
            state.osk_touch_cancel();
            state.dock_touch_cancel();
            state.shade_touch_cancel();
            state.pen_menu_touch_cancel();
            state.annotate_touch_cancel();
            state.shot_touch_cancel();
            state.power_menu_touch_cancel();
            state.lock_scene_touch_cancel();
            state.taskbar_drag_cancel();
            state.taskbar_push_cancel();
            state.held_touches.clear();
            crate::drawer::with(|d| d.inside.clear());
            let swipes: Vec<SwipeTouch> = state.swipes.drain().map(|(_, t)| t).collect();
            for touch in swipes {
                if let Some(timer) = touch.timer {
                    state.loop_handle.remove(timer);
                }
                if let (Some(ns), false) = (touch.drawer, touch.done) {
                    close_drawer(state, &touch.output, ns);
                }
                // Folio's drawer or shade pulled by this finger: they settle on their rules from
                // where it left them (never left half-way: the owner saw them stick)
                if touch.dock && !touch.done {
                    state.dock_release(&touch.output, touch.panel_h);
                }
                if touch.shade && !touch.done {
                    state.shade_release();
                }
            }
            state.overview_touches_cancelled();
            if state.divider.take().is_some() {
                state.queue_redraw_all();
            }
            state.carry.holds.clear();
            state.carry.ignored.clear();
            state.carry.back = None;
            state.tent_taps.clear();
            state.tent_double.reset();
            if let Some(drag) = state.carry.drag.as_mut() {
                // Back where it was.
                drag.target = None;
                state.drag_drop("touch cancelled");
            }
            // A window let go at the hinge: no finger picks it up again.
            state.landing_forget();
            state.queue_redraw_all();
        }
        _ => {}
    }
}

/// A touch point goes down on `output` (the device's panel; `None`: a device
/// with no panel), at `fx`, `fy`: the fraction (0..1) of the device's range.
/// Also the pen's tip for a client that takes no tablets ([`crate::tablet`]).
pub(crate) fn touch_down(
    state: &mut DuoWc,
    output: Option<String>,
    slot_id: u32,
    time: u32,
    fx: f64,
    fy: f64,
) {
    let Some(output) = output else {
        return;
    };
    // A finger on a panel: the mouse cursor goes away until the mouse moves
    // (not on the panel that is the display's touchpad, crate::trackpad).
    if !state.trackpad_takes(&output) && !state.laptop_takes(&output) {
        state.pointer_hide_for_touch();
    }
    let lit = state.is_lit(&output);
    let verdict =
        crate::power::touch_on_panel(state.panel_shows(&output), lit, state.screen_dark(), state.touch_wake);
    if verdict != crate::power::TouchOnPanel::Deliver {
        let wake = verdict == crate::power::TouchOnPanel::SwallowAndWake;
        if lit {
            // Lit for duo-wc but black on the glass (waking, or its
            // picture not up yet): nobody gets this finger, to its lift.
            info!(
                output,
                slot = slot_id,
                "touch on a panel whose picture is not on screen yet, not delivered"
            );
            if let Some(crtc) = state.tty.surfaces().iter().find(|s| s.name == output).map(|s| s.crtc) {
                state.queue_redraw(crtc);
            }
            #[cfg(feature = "windowed")]
            state.queue_redraw_all();
        } else {
            debug!(output, slot = slot_id, wake, "touch on a dark panel, not delivered");
        }
        if !lit && state.tent_tap_wanted(&output) {
            // A tent or a brochure: a double tap on the dark panel
            // makes it the one in use (pose::DoubleTap).
            let at = dark_point(state, &output, fx * 1_000_000.0, fy * 1_000_000.0);
            state.tent_taps.insert(slot_id, (output.clone(), time, at));
        }
        state.touch_slots.insert(slot_id, TouchSlot::held(&output, Point::default(), time));
        if wake {
            state.wake("touch");
        }
        return;
    }
    if state.ambient.is_some() {
        // The peek / glance screen: a hand holds a closed phone.
        debug!(output, slot = slot_id, "touch on the ambient screen, not delivered");
        state.touch_slots.insert(slot_id, TouchSlot::held(&output, Point::default(), time));
        return;
    }
    let Some(location) = touch_location(state, &output, |w| fx * w as f64, |h| fy * h as f64) else {
        return;
    };
    state.note_activity();
    // A dock out over an app (crate::thinbar) goes when anything else is touched, which has it.
    state.taskbar_touched(&output, location);
    // The power menu (crate::powermenu): every touch is its, on a locked phone too.
    if state.power_menu_touch_down(slot_id, &output, location) {
        return;
    }
    // A screenshot's card (crate::shotcard), where it is.
    if !state.lock.locked && state.shot_touch_down(slot_id, &output, location) {
        return;
    }
    // The panel is the display's touchpad: the finger drives the pointer.
    if state.trackpad_takes(&output) {
        state.trackpad_down(slot_id, (location.x, location.y), time);
        return;
    }
    // Laptop mode's keyboard panel: its keys and its touchpad, never an
    // app's (crate::laptopmode).
    if state.laptop_takes(&output) {
        state.laptop_touch_down(slot_id, location, time);
        return;
    }
    // A carried window crossing the hinge: this finger goes on with it.
    if state.drag_stitch(slot_id, &output, location, time)
        || state.overview_stitch(slot_id, &output, location, time)
        || drawer_stitch(state, slot_id, &output, location, time)
    {
        state.touch_slots.insert(slot_id, TouchSlot::held(&output, location, time));
        return;
    }
    // The pen's menu and a screenshot being drawn on (crate::penmenu, crate::annotate): every
    // touch on their panel is theirs, at its edges too.
    if !state.lock.locked
        && (state.pen_menu_touch_down(slot_id, &output, location)
            || state.annotate_touch_down(slot_id, &output, location))
    {
        return;
    }
    // Folio's notification shade (duo-wc's own): while it is there every touch on its panel is its
    // own but the taskbar's, and a back swipe from a side stays the edge's. The other panel's are
    // its apps' (one writes on there beside it).
    if !state.lock.locked && state.shade_takes(&output, location) {
        let roles = edge_roles(state, &output);
        let zone = state.edge_zone;
        let edge = output_area(state, &output)
            .and_then(|area| crate::gesture::edge_at_zone(area, location.x, location.y, roles.arms(), zone))
            .and_then(|edge| roles.of(edge));
        let to_edge = state.edge_swipe
            && matches!(
                edge,
                Some(crate::gesture::Edge::Top | crate::gesture::Edge::Left | crate::gesture::Edge::Right)
            );
        if !to_edge && state.shade_touch_down(slot_id, &output, location) {
            return;
        }
    }
    // Folio's keyboard's put-away button sits in the handle's strip, inside the
    // bottom edge's swipe zone: a finger on it is the button's (a swipe up from
    // anywhere else along the edge is still the edge's).
    if !state.lock.locked
        && state.osk_button_at(&output, location)
        && state.osk_touch_down(slot_id, &output, location, time)
    {
        state.touch_slots.insert(slot_id, TouchSlot::held(&output, location, time));
        return;
    }
    // Folio's dock and app drawer: their icons near an edge are theirs, not the edge's.
    if !state.lock.locked
        && state.dock_hits(&output, location)
        && state.dock_touch_down(slot_id, &output, location, time)
    {
        return;
    }
    // Folio's taskbar (crate::taskbar): a finger on it is held as at the absolute bottom, all
    // of it as deep as the strip is: a tap is a button's (at the lift), a swipe in still the
    // drawer's, held still multitasking.
    let on_taskbar = !state.lock.locked && state.taskbar_strip_at(&output, location);
    if (state.edge_swipe || on_taskbar) && !state.lock.locked {
        let roles = edge_roles(state, &output);
        let zone = state.edge_zone;
        let home = on_taskbar.then(|| state.home_edge(&output));
        if let Some((edge, role)) = home
            .or_else(|| {
                output_area(state, &output).and_then(|area| {
                    crate::gesture::edge_at_zone(area, location.x, location.y, roles.arms(), zone)
                })
            })
            .and_then(|edge| roles.of(edge).map(|role| (edge, role)))
        {
            debug!(output, slot = slot_id, edge = edge.name(), role = role.name(), "touch held at an edge");
            state.touch_slots.insert(slot_id, TouchSlot::held(&output, location, time));
            state.held_touches.insert(
                slot_id,
                HeldTouch {
                    held: Held::with_role(edge, role, (location.x, location.y)),
                    output,
                    start: location,
                    start_time: time,
                    at: location,
                    strip: on_taskbar,
                },
            );
            arm_held_expiry(state, slot_id, time);
            return;
        }
    }
    // Inside an open drawer whose content is at its closing end: held until it
    // is clear whether it pushes the drawer closed (crate::drawer::inside).
    let now = std::time::Instant::now();
    // Never while locked: the lock screen takes every touch (an open drawer is not drawn then).
    let inside = (!state.lock.locked)
        .then(|| crate::drawer::with(|d| d.interactive_on(&output, now).filter(|ns| d.closable(&output, ns))))
        .flatten();
    if let (Some(ns), Some(area)) = (inside, output_area(state, &output)) {
        let partners = drawer_partners(state, &output, ns, true);
        state.touch_slots.insert(slot_id, TouchSlot::held(&output, location, time));
        crate::drawer::with(|d| {
            d.inside.insert(
                slot_id,
                crate::drawer::InsideTouch {
                    output: output.clone(),
                    namespace: ns,
                    start: (location.x, location.y),
                    start_time: time,
                    panel_h: area.h,
                    dragging: false,
                    partners,
                },
            )
        });
        return;
    }
    // Folio's keyboard (duo-wc's own): its keys, its buttons, never an app's.
    if !state.lock.locked && state.osk_touch_down(slot_id, &output, location, time) {
        state.touch_slots.insert(slot_id, TouchSlot::held(&output, location, time));
        return;
    }
    // Folio's dock and app drawer (duo-wc's own): while up, every other touch is theirs.
    if !state.lock.locked && state.dock_touch_down(slot_id, &output, location, time) {
        return;
    }
    state.lock_scene_touch_down(slot_id, &output, location);
    begin_touch(state, slot_id, &output, location, time);
}

/// A touch point moves (`fx`, `fy` as in [`touch_down`]).
pub(crate) fn touch_motion(state: &mut DuoWc, slot_id: u32, time: u32, fx: f64, fy: f64) {
    // a finger taking the lock screen along (crate::lockscene): the lock client has it too
    if let Some(output) = state.lock_scene_finger(slot_id) {
        if let Some(at) = touch_location(state, &output, |w| fx * w as f64, |h| fy * h as f64) {
            state.lock_scene_touch_motion(at);
        }
    }
    if let Some(output) = state.taskbar_drag_output(slot_id) {
        // a finger moving the taskbar's apps across (crate::taskbar)
        let Some(at) = touch_location(state, &output, |w| fx * w as f64, |h| fy * h as f64) else {
            return;
        };
        let Some(held) = state.taskbar_drag_turned_in(slot_id, at) else {
            state.taskbar_drag_motion(slot_id, at);
            return;
        };
        // ... which went in off the strip: the swipe from there after all (below)
        state.taskbar_drag_cancel();
        state.held_touches.insert(slot_id, held);
    }
    if let Some(output) = state.taskbar_push_output(slot_id) {
        // a finger pushing the dock away (crate::thinbar); one that turns in swipes after all
        let Some(at) = touch_location(state, &output, |w| fx * w as f64, |h| fy * h as f64) else {
            return;
        };
        let Some(held) = state.taskbar_push_turned(slot_id, at) else {
            state.taskbar_push_motion(slot_id, at);
            return;
        };
        state.taskbar_push_cancel();
        state.held_touches.insert(slot_id, held);
    }
    if state.pen_menu_touching(slot_id)
        || state.annotate_touching(slot_id)
        || state.shot_touching(slot_id)
        || state.power_menu_touching(slot_id)
    {
        if let Some(output) = state.touch_slots.get(&slot_id).map(|s| s.output.clone()) {
            if let Some(at) = touch_location(state, &output, |w| fx * w as f64, |h| fy * h as f64) {
                state.pen_menu_touch_motion(slot_id, at);
                state.annotate_touch_motion(slot_id, at);
                state.shot_touch_motion(slot_id, at);
                state.power_menu_touch_motion(slot_id, &output, at);
            }
        }
        return;
    }
    if state.shade_touching(slot_id) {
        if let Some(output) = state.touch_slots.get(&slot_id).map(|s| s.output.clone()) {
            if let Some(at) = touch_location(state, &output, |w| fx * w as f64, |h| fy * h as f64) {
                state.shade_touch_motion(slot_id, at);
            }
        }
        return;
    }
    if state.dock.touching(slot_id) {
        if let Some(output) = state.touch_slots.get(&slot_id).map(|s| s.output.clone()) {
            if let Some(at) = touch_location(state, &output, |w| fx * w as f64, |h| fy * h as f64) {
                state.dock_touch_motion(slot_id, at);
            }
        }
        return;
    }
    if state.osk_touch_motion(slot_id, fx, fy) {
        return;
    }
    if state.laptop_on() {
        let keys = state.laptop.keys.clone();
        if let Some(at) = touch_location(state, &keys, |w| fx * w as f64, |h| fy * h as f64) {
            if state.laptop_touch_motion(slot_id, at, time) {
                return;
            }
        }
    }
    // A window of a desk carried by a finger (crate::desk).
    if state.desk.drag.as_ref().and_then(|d| d.touch) == Some(slot_id) {
        if let Some(output) = state.touch_slots.get(&slot_id).map(|s| s.output.clone()) {
            if let Some(at) = touch_location(state, &output, |w| fx * w as f64, |h| fy * h as f64) {
                if let Some(slot) = state.touch_slots.get_mut(&slot_id) {
                    slot.location = at;
                }
                state.desk_drag_motion((at.x, at.y));
            }
        }
        return;
    }
    if state.trackpad.pad.owns(slot_id) {
        if let Some(panel) = state.trackpad.panel.clone() {
            if let Some(at) = touch_location(state, &panel, |w| fx * w as f64, |h| fy * h as f64) {
                state.trackpad_motion(slot_id, (at.x, at.y), time);
            }
        }
        return;
    }
    if state.carry.ignored.contains(&slot_id) {
        return;
    }
    let carrying = state.carry.drag.as_ref().map(|d| d.slot == slot_id) == Some(true);
    if carrying {
        let Some(output) = state.touch_slots.get(&slot_id).map(|s| s.output.clone()) else {
            return;
        };
        if let Some(location) = touch_location(state, &output, |w| fx * w as f64, |h| fy * h as f64) {
            state.drag_motion(slot_id, location, &output);
            // A swipe up that carries the app is still a swipe: holding still opens the
            // overview (its hold timer starts again whenever it moves on).
            let restart = state.swipes.get_mut(&slot_id).is_some_and(|t| {
                let moved = t.swipe.moved(location.x, location.y) && !t.done;
                t.furthest = t.furthest.max(t.swipe.travel());
                moved
            });
            if restart {
                arm_hold(state, slot_id);
            }
        }
        return;
    }
    let claimed = state
        .taskview
        .touches
        .get(&slot_id)
        .map(|t| t.finger_output.clone())
        .or_else(|| state.swipes.get(&slot_id).map(|s| s.output.clone()))
        .or_else(|| state.divider.as_ref().filter(|d| d.slot == slot_id).map(|d| d.output.clone()));
    if let Some(output) = claimed {
        let Some(location) = touch_location(state, &output, |w| fx * w as f64, |h| fy * h as f64) else {
            return;
        };
        if state.overview_touch_motion(slot_id, location) || state.divider_touch_motion(slot_id, location) {
            return;
        }
        state.note_activity();
        if reach_moved(state, slot_id, location) {
            return;
        }
        let mut pulled = None;
        let mut dock = None;
        let mut shade = None;
        let restart = match state.swipes.get_mut(&slot_id) {
            Some(touch) => {
                let moved = touch.swipe.moved(location.x, location.y) && !touch.done;
                touch.furthest = touch.furthest.max(touch.swipe.travel());
                if touch.dock && !touch.done {
                    dock = Some((touch.output.clone(), touch.swipe.travel(), touch.panel_h));
                }
                if touch.shade && !touch.done {
                    shade = Some((touch.output.clone(), touch.swipe.travel()));
                }
                if let (Some(ns), false) = (touch.drawer, touch.done) {
                    let share = touch.swipe.travel() / touch.panel_h.max(1.0);
                    let shown = if touch.drawer_closing { 1.0 - share } else { share };
                    let panels: Vec<String> = std::iter::once(touch.output.clone())
                        .chain(touch.drawer_partners.iter().cloned())
                        .collect();
                    pulled = Some((panels, ns, shown));
                }
                moved && touch.swipe.role == crate::gesture::Edge::Bottom
            }
            None => false,
        };
        if let Some((output, travel, panel_h)) = dock {
            state.dock_pull(&output, travel, panel_h);
        }
        if let Some((output, travel)) = shade {
            state.shade_pull(&output, travel);
        }
        if let Some((panels, ns, shown)) = pulled {
            // The drawer follows the finger, this very frame (and its partners with it).
            drag_drawers(&panels, ns, shown);
            state.queue_redraw_all();
        }
        if restart {
            arm_hold(state, slot_id);
        }
        update_back_arrow(state, slot_id);
        return;
    }
    if let Some(touch) = crate::drawer::with(|d| d.inside.get(&slot_id).cloned()) {
        let Some(location) = touch_location(state, &touch.output, |w| fx * w as f64, |h| fy * h as f64)
        else {
            return;
        };
        state.note_activity();
        let panels: Vec<String> =
            std::iter::once(touch.output.clone()).chain(touch.partners.iter().cloned()).collect();
        let along = (location.y - touch.start.1) * crate::drawer::closing_sign(touch.namespace);
        if touch.dragging {
            drag_drawers(&panels, touch.namespace, 1.0 - along.max(0.0) / touch.panel_h.max(1.0));
            state.queue_redraw_all();
            return;
        }
        match crate::drawer::inside(touch.namespace, touch.start, (location.x, location.y)) {
            crate::drawer::Inside::Holding => return,
            crate::drawer::Inside::Close(_) => {
                // The finger pushes the drawer closed: it takes it where it is.
                let now = std::time::Instant::now();
                crate::drawer::with(|d| {
                    if let Some(t) = d.inside.get_mut(&slot_id) {
                        t.dragging = true;
                    }
                    for output in &panels {
                        if let Some(drawer) = d.get_mut(output, touch.namespace) {
                            drawer.grab(now);
                        }
                    }
                });
                drag_drawers(&panels, touch.namespace, 1.0 - along / touch.panel_h.max(1.0));
                state.queue_redraw_all();
                return;
            }
            crate::drawer::Inside::Release => {
                // A scroll or a slide: the shell's after all, from where it went down.
                crate::drawer::with(|d| d.inside.remove(&slot_id));
                let start = Point::from(touch.start);
                if begin_touch(state, slot_id, &touch.output, start, touch.start_time) {
                    return;
                }
                // ... and on to the motion below.
            }
        }
    }
    if let Some(held) = state.held_touches.get(&slot_id).cloned() {
        let Some(location) = touch_location(state, &held.output, |w| fx * w as f64, |h| fy * h as f64) else {
            return;
        };
        state.note_activity();
        // On Folio's taskbar along it is a slide (the apps go to the other panel), inwards the
        // drawer's swipe as from the edge.
        let verdict = if held.strip {
            match crate::taskbar::classify(
                held.held.edge,
                (held.start.x, held.start.y),
                (location.x, location.y),
            ) {
                crate::taskbar::Move::Holding => Verdict::Holding,
                crate::taskbar::Move::Swipe => Verdict::Swipe,
                crate::taskbar::Move::Away => {
                    state.held_touches.remove(&slot_id);
                    state.taskbar_push_start(slot_id, &held, location);
                    return;
                }
                crate::taskbar::Move::Slide => {
                    // the slot stays undelivered: the rest of it moves the apps along the strips
                    // (one panel alone has nowhere to move them: it may still turn into a swipe)
                    if state.taskbar_row_on(&held.output)
                        && state.taskbar_drag_start(slot_id, &held, location)
                    {
                        state.held_touches.remove(&slot_id);
                        return;
                    }
                    Verdict::Holding
                }
            }
        } else {
            held.held.moved(location.x, location.y)
        };
        match verdict {
            Verdict::Holding => {
                if let Some(h) = state.held_touches.get_mut(&slot_id) {
                    h.at = location;
                }
                return;
            }
            Verdict::Swipe => {
                state.held_touches.remove(&slot_id);
                if state.taskbar_swipe_reaches(&held) {
                    reach_begin(state, slot_id, &held, location);
                } else {
                    swipe_begin(state, slot_id, &held, location);
                }
                // The slot stays undelivered: the rest of it is the
                // compositor's.
                return;
            }
            Verdict::Release => {
                state.held_touches.remove(&slot_id);
                if !state.panel_shows(&held.output) {
                    return;
                }
                debug!(slot = slot_id, "edge touch released: not a swipe");
                // Folio's shade is down: the finger is its own (never the app's under it)
                if state.shade_open() && state.shade_touch_down(slot_id, &held.output, held.start) {
                    state.shade_touch_motion(slot_id, location);
                    return;
                }
                if held.at != held.start {
                    // Went on from where it was let go of before:
                    // nothing to do, the motion below takes it there.
                }
                if begin_touch(state, slot_id, &held.output, held.start, held.start_time) {
                    if !state.overview_touch_motion(slot_id, location) {
                        state.divider_touch_motion(slot_id, location);
                    }
                    return;
                }
                // ... and on to the motion below, from where it went down.
            }
        }
    }
    let output = match state.touch_slots.get(&slot_id) {
        Some(slot) if slot.delivered => slot.output.clone(),
        _ => return,
    };
    let Some(location) = touch_location(state, &output, |w| fx * w as f64, |h| fy * h as f64) else {
        return;
    };
    state.note_activity();
    state.touch_frame_delivered = true;
    if let Some(slot) = state.touch_slots.get_mut(&slot_id) {
        slot.location = location;
        slot.time = time;
    }
    if let Some(pending) = state.pending_focus.get_mut(&slot_id) {
        pending.tentative.moved(location.x, location.y);
    }
    state.top_hold_motion(slot_id, location);
    state.android_tap_motion(slot_id, location);
    let Some(touch) = state.seat.get_touch() else {
        return;
    };
    let location = state.client_touch_location(slot_id, location);
    touch.motion(state, None, &MotionEvent { slot: Some(slot_id).into(), location, time });
}

/// A touch held at an edge (`held`) is a swipe from it, the finger at `location`: what it takes
/// with it from now on.
fn swipe_begin(state: &mut DuoWc, slot_id: u32, held: &HeldTouch, location: Point<f64, Logical>) {
    debug!(output = held.output, edge = held.held.edge.name(), role = held.held.role.name(), "edge swipe");
    // What it does (home from the hardware bottom, whichever edge that is now).
    let edge = held.held.role;
    // The keyboard does not move yet: a swipe that
    // becomes the dock or the overview leaves it where it
    // is (moving it here woke the on-screen keyboard
    // under the opening overview); the app grid takes
    // the panel when the swipe is decided (swipe_finished).
    // The panel's depth along the swipe (its width for one from a side edge).
    let panel_h = output_area(state, &held.output)
        .map(|a| if held.held.edge.is_side() { a.w } else { a.h })
        .unwrap_or(0.0);
    let swipe = Swipe::new(&held.held, (location.x, location.y));
    // A drawer of the shell's on this panel's edge (Folio's app
    // menu, its shade): the swipe drags it with the finger.
    // An open drawer of the other edge (the shade, when the
    // swipe comes up from the bottom) is pushed back instead.
    let now = std::time::Instant::now();
    state.taskbar_back_in("a swipe");
    // Folio: the top edge pulls duo-wc's own shade (crate::shadestate), here rather than
    // on the other panel when it is there; a swipe in from the taskbar puts it away
    // (it brings the drawer, or takes the window, in front).
    let rust_shade = state.folio_shell() && edge == crate::gesture::Edge::Top && panel_h > 0.0;
    let shade_was_open = rust_shade && state.shade_on(&held.output);
    if rust_shade && !shade_was_open {
        state.shade_pull(&held.output, swipe.travel());
    } else if edge == crate::gesture::Edge::Bottom {
        state.shade_close("a swipe from the taskbar");
    }
    let open_now = crate::drawer::with(|d| d.open_on(&held.output, now));
    // A pull from the edge of a drawer that is open already: the
    // shell hears "again" (the shade's second pull: every setting).
    let again = open_now.filter(|ns| !rust_shade && crate::drawer::for_edge(edge) == Some(*ns));
    if let Some(ns) = again {
        crate::ipc::broadcast(state, &crate::drawer::event(&held.output, ns, "again"));
    }
    let open_other = open_now
        .filter(|_| again.is_none())
        .filter(|ns| crate::drawer::for_edge(edge).is_some_and(|mine| mine != *ns));
    let drawer_closing = open_other.is_some() && panel_h > 0.0;
    // Folio (its drawers are there): a swipe up over an app picks the app up (carry
    // it to the other panel, onto the hinge to span, up to go home); over the home
    // screen it pulls the app menu.
    let folio = state.folio_shell();
    // held sideways (stacked, one screen turned) from the taskbar it grabs the window
    // too, but from its launcher button it brings the drawer (crate::taskbar)
    let from = held.strip.then(|| state.taskbar_at(&held.output, held.start)).flatten();
    let grabs =
        crate::taskbar::swipe_grabs(state.bottom_swipe_opens_drawer(&held.output), held.strip, from.as_ref());
    // over Folio's multitasking it takes nothing: let go, multitasking goes
    // (swipe_finished)
    let over = state.taskview.open;
    let carry_window = (edge == crate::gesture::Edge::Bottom
        && !over
        && !drawer_closing
        && open_now.is_none()
        && folio
        && grabs)
        .then(|| state.output_by_name(&held.output).and_then(|o| state.topmost_on(&o)))
        .flatten();
    let drawer = open_other.filter(|_| drawer_closing && !rust_shade).or_else(|| {
        crate::drawer::for_edge(edge)
            .filter(|_| again.is_none() && carry_window.is_none() && !rust_shade)
            .filter(|ns| panel_h > 0.0 && state.layer_shown(&held.output, &[ns]))
    });
    let drawer_partners =
        drawer.map(|ns| drawer_partners(state, &held.output, ns, drawer_closing)).unwrap_or_default();
    // Folio's home screen (or held sideways, anywhere): the swipe pulls the drawer
    // (crate::dockstate)
    let dock_pull = folio
        && !over
        && edge == crate::gesture::Edge::Bottom
        && carry_window.is_none()
        && drawer.is_none()
        && open_now.is_none()
        && panel_h > 0.0;
    if dock_pull {
        state.dock_pull(&held.output, swipe.travel(), panel_h);
    } else if carry_window.is_some() {
        // not drawn while a window is carried (a short let-go brings it again)
        state.dock_hide("a window is carried");
    }
    state.swipes.insert(
        slot_id,
        SwipeTouch {
            swipe,
            output: held.output.clone(),
            panel_h,
            gen: 0,
            // A swipe down from the top is decided now:
            // the quick menu comes at once (a drawer follows instead).
            done: (edge == crate::gesture::Edge::Top && drawer.is_none() && !rust_shade)
                || again.is_some()
                || shade_was_open,
            timer: None,
            furthest: swipe.travel(),
            drawer,
            drawer_closing,
            drawer_partners: drawer_partners.clone(),
            carry: carry_window.is_some(),
            dock: dock_pull,
            shade: rust_shade && !shade_was_open,
            reach: None,
        },
    );
    if let Some(ns) = drawer {
        let share = swipe.travel() / panel_h;
        let shown = if drawer_closing { 1.0 - share } else { share };
        let panels: Vec<String> =
            std::iter::once(held.output.clone()).chain(drawer_partners.iter().cloned()).collect();
        crate::drawer::with(|d| {
            for output in &panels {
                if drawer_closing {
                    if let Some(open) = d.get_mut(output, ns) {
                        open.grab(now);
                    }
                } else {
                    d.begin(output, ns, now);
                }
            }
        });
        chain_drawers(state, &panels, ns);
        drag_drawers(&panels, ns, shown);
        if !drawer_closing {
            for output in &panels {
                crate::ipc::broadcast(state, &crate::drawer::event(output, ns, "opening"));
            }
        }
        state.queue_redraw_all();
    }
    if let Some(window) = &carry_window {
        // Picked up where the finger is: it shrinks under it (crate::windrag).
        let by = crate::windrag::SwipeCarry::new(held.held.edge, held.held.start);
        state.drag_begin_by(slot_id, window, location, &held.output, Some(by));
    }
    match edge {
        crate::gesture::Edge::Bottom => arm_hold(state, slot_id),
        crate::gesture::Edge::Top if drawer.is_some() || rust_shade => {}
        crate::gesture::Edge::Top => {
            if let Some(touch) = state.swipes.get(&slot_id).cloned() {
                swipe_finished(state, &touch, SwipeKind::Down);
            }
        }
        crate::gesture::Edge::Left | crate::gesture::Edge::Right => {
            update_back_arrow(state, slot_id);
        }
    }
}

/// A swipe in from the thin line the dock is beside an app (crate::thinbar): the dock comes out
/// with the finger, until it lifts or goes on past it ([`reach_moved`]).
fn reach_begin(state: &mut DuoWc, slot_id: u32, held: &HeldTouch, location: Point<f64, Logical>) {
    let panel_h = output_area(state, &held.output)
        .map(|a| if held.held.edge.is_side() { a.w } else { a.h })
        .unwrap_or(0.0);
    let swipe = Swipe::new(&held.held, (location.x, location.y));
    state.swipes.insert(
        slot_id,
        SwipeTouch {
            swipe,
            output: held.output.clone(),
            panel_h,
            gen: 0,
            done: false,
            timer: None,
            furthest: swipe.travel(),
            drawer: None,
            drawer_closing: false,
            drawer_partners: Vec::new(),
            carry: false,
            dock: false,
            shade: false,
            reach: Some(held.clone()),
        },
    );
    arm_hold(state, slot_id);
    state.queue_redraw_all();
    reach_moved(state, slot_id, location);
}

/// The finger bringing the dock out is at `location`: past the dock, the swipe is the one it would
/// have been, from there. True if it is that now.
fn reach_moved(state: &mut DuoWc, slot_id: u32, location: Point<f64, Logical>) -> bool {
    let reaching = state.swipes.get(&slot_id).filter(|t| !t.done).and_then(|t| t.reach.clone());
    let Some(held) = reaching else {
        return false;
    };
    let (inwards, _) =
        crate::gesture::travel_from(held.held.edge, (held.start.x, held.start.y), (location.x, location.y));
    if inwards < crate::thinbar::PAST {
        state.queue_redraw_all();
        return false;
    }
    if let Some(timer) = state.swipes.remove(&slot_id).and_then(|t| t.timer) {
        state.loop_handle.remove(timer);
    }
    swipe_begin(state, slot_id, &crate::thinbar::from_past(&held), location);
    true
}

/// A touch point lifts.
pub(crate) fn touch_up(state: &mut DuoWc, slot_id: u32, time: u32) {
    state.lock_scene_touch_up(slot_id);
    if state.taskbar_drag_end(slot_id) || state.taskbar_push_end(slot_id) {
        state.touch_slots.remove(&slot_id);
        return;
    }
    if state.pen_menu_touch_up(slot_id)
        || state.annotate_touch_up(slot_id)
        || state.shot_touch_up(slot_id)
        || state.power_menu_touch_up(slot_id)
        || state.shade_touch_up(slot_id)
    {
        return;
    }
    state.osk_keys.remove(&slot_id);
    if state.osk_touch_up(slot_id, time) {
        return;
    }
    if state.dock_touch_up(slot_id, time) {
        return;
    }
    if state.trackpad_up(slot_id, time) || state.laptop_touch_up(slot_id, time) {
        return;
    }
    if state.desk.drag.as_ref().and_then(|d| d.touch) == Some(slot_id) {
        let at = state.touch_slots.remove(&slot_id).map(|s| (s.location.x, s.location.y));
        if let Some(at) = at {
            state.desk_drag_end_at(at, time);
        } else {
            state.desk.drag = None;
        }
        return;
    }
    if let Some((output, down, at)) = state.tent_taps.remove(&slot_id) {
        if state.tent_tap_wanted(&output) {
            if state.tent_double.tap(&output, down, time, at) {
                info!(output, "double tap on the tent's dark panel: switching to it");
                state.touch_slots.remove(&slot_id);
                state.tent_switch(&output);
                return;
            }
            debug!(output, "a tap on the tent's dark panel (a second one switches)");
        }
    }
    if state.swipes.get(&slot_id).is_some_and(|t| t.carry) {
        // A swipe up that carried the app: home, or the carry's own drop.
        if let Some(touch) = state.swipes.remove(&slot_id) {
            if let Some(timer) = touch.timer {
                state.loop_handle.remove(timer);
            }
            state.touch_slots.remove(&slot_id);
            if !touch.done {
                let target =
                    state.carry.drag.as_ref().filter(|d| d.slot == slot_id).map(|d| d.target.clone());
                // A flick towards the other panel wins over home (drag_up moves it across).
                let flicked = state.carry_flicked_across().is_some();
                let home = !flicked
                    && target.as_ref().is_some_and(|t| {
                        crate::windrag::swipe_carry_goes_home(
                            t.as_ref(),
                            &touch.output,
                            touch.swipe.travel(),
                            touch.panel_h,
                            state.carry_inwards(),
                        )
                    });
                let dock = !home
                    && target.as_ref().is_some_and(|t| {
                        crate::windrag::swipe_carry_shows_dock(
                            t.as_ref(),
                            &touch.output,
                            touch.swipe.travel(),
                            touch.panel_h,
                            flicked,
                        )
                    });
                if home {
                    state.carry_home(&touch.output);
                } else {
                    state.drag_up(slot_id, time);
                }
                if dock {
                    state.dock_show(&touch.output);
                }
            }
        }
        return;
    }
    if state.drag_up(slot_id, time) {
        state.touch_slots.remove(&slot_id);
        return;
    }
    if state.overview_touch_up(slot_id, time) || state.divider_touch_up(slot_id) {
        state.touch_slots.remove(&slot_id);
        return;
    }
    if let Some(touch) = state.swipes.remove(&slot_id) {
        state.touch_slots.remove(&slot_id);
        if let Some(timer) = touch.timer {
            state.loop_handle.remove(timer);
        }
        if touch.reach.is_some() {
            if !touch.done {
                state.taskbar_reach_end(&touch.output, touch.swipe.travel());
            }
        } else if touch.swipe.role.is_side() {
            let back = touch.swipe.is_back(touch.furthest);
            state.carry.back = None;
            state.queue_redraw_all();
            if back {
                swipe_finished(state, &touch, SwipeKind::Back);
            } else {
                debug!(output = touch.output, "side swipe let go short: no back");
            }
        } else if let (Some(ns), false) = (touch.drawer, touch.done) {
            // Let go: the drawer settles open or closed on its spring.
            let panels: Vec<String> =
                std::iter::once(touch.output.clone()).chain(touch.drawer_partners.iter().cloned()).collect();
            if !drawer_order(state, &panels, ns).is_empty() {
                // A chain: the next panel may pick it up at the hinge (drawer_stitch).
                crate::drawer::with(|d| {
                    d.note_handoff(crate::drawer::Handoff {
                        output: touch.output.clone(),
                        namespace: ns,
                        panels: panels.clone(),
                        at: touch.swipe.at,
                        time,
                    })
                });
            }
            release_drawers(state, &panels, ns);
        } else if touch.shade && !touch.done {
            state.shade_release();
        } else if touch.dock && !touch.done {
            state.dock_release(&touch.output, touch.panel_h);
        } else if !touch.done {
            swipe_finished(state, &touch, touch.swipe.lifted(touch.panel_h));
        }
        return;
    }
    if let Some(touch) = crate::drawer::with(|d| d.inside.remove(&slot_id)) {
        if touch.dragging {
            state.touch_slots.remove(&slot_id);
            let panels: Vec<String> =
                std::iter::once(touch.output.clone()).chain(touch.partners.iter().cloned()).collect();
            release_drawers(state, &panels, touch.namespace);
            return;
        }
        // Lifted before anything was decided: a tap, delivered now.
        let start = Point::from(touch.start);
        if begin_touch(state, slot_id, &touch.output, start, touch.start_time) {
            if !state.overview_touch_up(slot_id, time) {
                state.divider_touch_up(slot_id);
            }
            state.touch_slots.remove(&slot_id);
            return;
        }
        // ... and on: the up below lifts it.
    }
    if let Some(held) = state.held_touches.remove(&slot_id) {
        // Ran off the glass from the dock's outer half: pushed away all the same.
        if held.strip && state.taskbar_ran_off(&held) {
            state.touch_slots.remove(&slot_id);
            state.taskbar_away(&held.output);
            return;
        }
        // Lifted before anything was decided: a tap at the edge. On Folio's taskbar its button's;
        // while Folio's shade is down it is the shade's, while its dock is up the dock's (a tap
        // beside it puts it away), never the app's under them.
        if held.held.lifted() == Verdict::Release {
            if let Some(hit) = state.taskbar_at(&held.output, held.start) {
                state.touch_slots.remove(&slot_id);
                // a finger that wandered along the strip without sliding far enough taps nothing
                if crate::taskbar::is_tap((held.start.x, held.start.y), (held.at.x, held.at.y)) {
                    state.taskbar_tap(&held.output, hit);
                }
                return;
            }
        }
        if held.held.lifted() == Verdict::Release
            && state.shade_open()
            && state.shade_touch_down(slot_id, &held.output, held.start)
        {
            state.shade_touch_up(slot_id);
            return;
        }
        if held.held.lifted() == Verdict::Release
            && state.dock_modal()
            && state.dock_touch_down(slot_id, &held.output, held.start, held.start_time)
        {
            state.dock_touch_up(slot_id, time);
            return;
        }
        if held.held.lifted() == Verdict::Release && state.panel_shows(&held.output) {
            debug!(slot = slot_id, "edge touch lifted: delivered as a tap");
            if begin_touch(state, slot_id, &held.output, held.start, held.start_time) {
                if !state.overview_touch_up(slot_id, time) {
                    state.divider_touch_up(slot_id);
                }
                state.touch_slots.remove(&slot_id);
                return;
            }
        }
    }
    let pending = state.pending_focus.remove(&slot_id);
    let slot = match state.touch_slots.remove(&slot_id) {
        Some(slot) if slot.delivered => slot,
        _ => return,
    };
    if let Some(pending) = pending {
        // A touch that would take the keyboard elsewhere while the
        // on-screen keyboard is up: only a tap does (oskguard).
        if pending.tentative.commits(time) {
            info!(output = pending.output, "a tap takes the keyboard there");
            state.focus_by_touch(&pending.output, pending.window.as_ref(), pending.on_window);
        } else {
            info!(output = pending.output, "not a tap (or amid typing): the keyboard stays");
        }
    }
    state.top_hold_up(slot_id, time);
    state.android_tap_up(slot_id, time);
    // A tap beside a text field: the on-screen keyboard may go away
    // (crate::oskleave).
    let moved = (slot.location.x - slot.start.x).hypot(slot.location.y - slot.start.y);
    if time.wrapping_sub(slot.down) <= crate::oskguard::TAP_MS && moved <= crate::oskguard::TAP_SLOP {
        if let Some((surface, _)) = &slot.surface {
            state.osk_tap(surface, slot.start);
        }
    }
    let Some(touch) = state.seat.get_touch() else {
        return;
    };
    debug!(slot = slot_id, "touch up");
    state.touch_frame_delivered = true;
    touch.up(state, &UpEvent { slot: Some(slot_id).into(), serial: SERIAL_COUNTER.next_serial(), time });
}

/// The end of a touch frame: the clients' frame, if anything went to them.
pub(crate) fn touch_frame(state: &mut DuoWc) {
    if !std::mem::take(&mut state.touch_frame_delivered) {
        return;
    }
    if let Some(touch) = state.seat.get_touch() {
        touch.frame(state);
    }
}

/// (Re)start a swipe's hold timer: if the finger is still down and has not
/// moved on when it fires, the overview opens.
fn arm_hold(state: &mut DuoWc, slot_id: u32) {
    state.swipe_gen += 1;
    let gen = state.swipe_gen;
    let Some(touch) = state.swipes.get_mut(&slot_id) else {
        return;
    };
    touch.gen = gen;
    let old = touch.timer.take();
    if let Some(old) = old {
        state.loop_handle.remove(old);
    }
    let timer = smithay::reexports::calloop::timer::Timer::from_duration(std::time::Duration::from_millis(
        crate::gesture::OVERVIEW_HOLD_MS,
    ));
    let inserted = state.loop_handle.insert_source(timer, move |_, _, state: &mut DuoWc| {
        state.events_dirty = true;
        if !state.carry_hold_opens_overview() {
            // The app is on its way to the other panel or a half: a finger that waits there looks
            // where it goes. Moving on starts the wait again.
            return smithay::reexports::calloop::timer::TimeoutAction::Drop;
        }
        let held = match state.swipes.get_mut(&slot_id) {
            Some(touch) if touch.gen == gen && !touch.done => {
                touch.done = true;
                touch.timer = None;
                Some(touch.clone())
            }
            _ => None,
        };
        if let Some(touch) = held {
            if touch.carry {
                // Held still while carrying the app: it goes back, the overview opens.
                state.taskview.came_from = state.carry_put_back("held still: the overview");
            }
            if let Some(ns) = touch.drawer {
                // Held still: the overview, and the drawer slides away.
                close_drawer(state, &touch.output, ns);
            }
            if touch.dock {
                // pulling Folio's drawer and held still: the overview instead, the drawer gone at
                // once (no slide away under the cards coming in)
                state.dock_vanish("held still: the overview");
            }
            swipe_finished(state, &touch, SwipeKind::Hold);
            // Folio side by side: on the screen it was summoned on (overview::folio_mode).
            state.taskview.summoned = Some(touch.output.clone());
            state.overview_open("swipe and hold");
        }
        smithay::reexports::calloop::timer::TimeoutAction::Drop
    });
    match inserted {
        Ok(token) => {
            if let Some(touch) = state.swipes.get_mut(&slot_id) {
                touch.timer = Some(token);
            }
        }
        Err(err) => warn!(?err, "failed to start the hold timer"),
    }
}

/// An edge swipe is over: tell the event stream what it was. A long one (the
/// app grid) closes the overview first, so the grid is not under it.
fn swipe_finished(state: &mut DuoWc, touch: &SwipeTouch, kind: SwipeKind) {
    let mut kind = kind;
    let mut to = None;
    let shade = state.layer_shown(&touch.output, SHADE_NAMESPACES);
    match kind {
        SwipeKind::Long if !shade => {
            // Home, or on a panel that shows home already, the app grid
            // (which takes the keyboard there).
            state.overview_close("home");
            let gone_home = state.output_by_name(&touch.output).map(|o| state.go_home(&o)).unwrap_or(false);
            if gone_home {
                kind = SwipeKind::Home;
            } else {
                state.active_output = Some(touch.output.clone());
            }
        }
        SwipeKind::Back if state.shade_on(&touch.output) => {
            // Folio's shade goes first (crate::shadestate); on the other panel back is its app's
            state.shade_close("back");
            to = Some("shade");
        }
        SwipeKind::Back if state.dock_modal() => {
            // Folio's drawer goes first, then its dock (crate::dockstate)
            state.dock_back();
            to = Some("dock");
        }
        SwipeKind::Back => to = Some(go_back(state, &touch.output)),
        // in from the taskbar with Folio's multitasking open: it goes (a long one goes home, above)
        SwipeKind::Short if state.taskview.folio.is_some() => {
            state.overview_close("a swipe from the taskbar")
        }
        _ => {}
    }
    info!(
        output = touch.output,
        edge = touch.swipe.role.name(),
        kind = kind.name(),
        travel = touch.swipe.travel(),
        shade,
        "edge swipe"
    );
    crate::ipc::broadcast(
        state,
        &serde_json::json!({
            "event": "edge_swipe",
            "edge": touch.swipe.role.name(),
            "output": touch.output,
            "kind": kind.name(),
            "travel": (touch.swipe.travel() * 10.0).round() / 10.0,
            "to": to,
        }),
    );
}

/// The shell's surfaces a bottom swipe closes instead of doing its own
/// thing (the quick menu, pulled down over the panel).
const SHADE_NAMESPACES: &[&str] = &["duo-quick"];

/// The shell's surfaces a back swipe closes (the quick menu, the app grid,
/// a question). The home screen's edit mode ends on a back on a panel with
/// no window (`to: none`).
const BACK_CLOSES: &[&str] = &["duo-quick", "duo-launcher", "duo-confirm", "duo-sim-pin"];

/// The other panels whose drawer of `namespace` moves with one on `output`:
/// the shade comes down over every lit panel that has one (closing: the
/// ones where it shows).
fn drawer_partners(state: &DuoWc, output: &str, namespace: &'static str, closing: bool) -> Vec<String> {
    let now = std::time::Instant::now();
    let names: Vec<String> = state.outputs.iter().map(|o| o.name()).collect();
    let others: Vec<String> = names
        .into_iter()
        .filter(|o| o != output && state.is_lit(o) && state.layer_shown(o, &[namespace]))
        .filter(|o| !closing || crate::drawer::with(|d| d.get(o, namespace).is_some_and(|x| x.visible(now))))
        .collect();
    if namespace == crate::drawer::SHADE {
        return others;
    }
    // The app menu: over stacked panels it covers both, one after the other
    // (crate::drawer::chain); side by side it stays on its own panel.
    let mut panels = vec![output.to_owned()];
    panels.extend(others);
    if drawer_order(state, &panels, namespace).is_empty() {
        return Vec::new();
    }
    panels.split_off(1)
}

/// A finger pulling a chained drawer (stacked panels, crate::drawer::chain)
/// crosses the hinge: the touch on the next panel goes on pulling it, the
/// drawer's leading edge under the finger, and nothing of it reaches a client.
/// Either the pulling finger is still down at its edge (it then counts no
/// more), or it let go there a moment ago (crate::stitch, as a carried window
/// crosses). True: this touch is the drawer's.
fn drawer_stitch(state: &mut DuoWc, slot_id: u32, output: &str, at: Point<f64, Logical>, time: u32) -> bool {
    use crate::stitch::Contact;
    if state.lock.locked {
        return false;
    }
    let Some((hinge, rects, names)) = state.stitch_frame() else {
        return false;
    };
    let Some(down_panel) = names.iter().position(|n| n == output) else {
        return false;
    };
    let down = Contact { panel: down_panel, at: (at.x, at.y), time };
    let cfg = state.carry.stitch;
    let live = state.swipes.iter().find_map(|(slot, t)| {
        let ns = t.drawer?;
        if t.done || !t.drawer_partners.iter().any(|p| p == output) {
            return None;
        }
        let panel = names.iter().position(|n| *n == t.output)?;
        let pulling = Contact { panel, at: t.swipe.at, time };
        let panels: Vec<String> =
            std::iter::once(t.output.clone()).chain(t.drawer_partners.iter().cloned()).collect();
        crate::stitch::continues(&hinge, &rects, &pulling, false, &down, &cfg).then_some((*slot, ns, panels))
    });
    let (ns, panels, from) = if let Some((slot, ns, panels)) = live {
        (ns, panels, Some(slot))
    } else {
        let Some(h) = crate::drawer::with(|d| d.handoff().cloned()) else {
            return false;
        };
        let Some(panel) = names.iter().position(|n| *n == h.output) else {
            return false;
        };
        let lift = Contact { panel, at: h.at, time: h.time };
        if !h.panels.iter().any(|p| p == output)
            || !crate::stitch::continues(&hinge, &rects, &lift, true, &down, &cfg)
        {
            return false;
        }
        (h.namespace, h.panels, None)
    };
    let Some(area) = output_area(state, output) else {
        return false;
    };
    if drawer_order(state, &panels, ns).is_empty() {
        return false;
    }
    match from {
        // The finger on the first panel counts no more (its lift does nothing).
        Some(slot) => {
            if let Some(t) = state.swipes.get_mut(&slot) {
                t.done = true;
            }
        }
        None => {
            crate::drawer::with(|d| d.take_handoff());
        }
    }
    let now = std::time::Instant::now();
    let partners: Vec<String> = panels.iter().filter(|p| *p != output).cloned().collect();
    let start = (at.x, crate::drawer::stitch_anchor(ns, area.y, area.h));
    crate::drawer::with(|d| {
        for p in &panels {
            if let Some(drawer) = d.get_mut(p, ns) {
                drawer.grab(now);
            }
        }
        d.inside.insert(
            slot_id,
            crate::drawer::InsideTouch {
                output: output.to_owned(),
                namespace: ns,
                start,
                start_time: time,
                panel_h: area.h,
                dragging: true,
                partners: partners.clone(),
            },
        );
    });
    let along = (at.y - start.1) * crate::drawer::closing_sign(ns);
    let order: Vec<String> = std::iter::once(output.to_owned()).chain(partners).collect();
    drag_drawers(&order, ns, 1.0 - along.max(0.0) / area.h.max(1.0));
    info!(to = output, drawer = ns, lifted = from.is_none(), "drawer pull crosses the hinge");
    state.queue_redraw_all();
    true
}

/// These panels' drawer of `namespace` in the order it covers them (stacked
/// panels: crate::drawer::chain), empty when they move together.
fn drawer_order(state: &DuoWc, panels: &[String], namespace: &str) -> Vec<String> {
    let at: Vec<(String, (f64, f64))> =
        panels.iter().filter_map(|p| output_area(state, p).map(|a| (p.clone(), (a.x, a.y)))).collect();
    crate::drawer::chain(namespace, &at)
}

/// These panels' drawer moves as a chain (stacked) or each by itself.
fn chain_drawers(state: &DuoWc, panels: &[String], namespace: &'static str) {
    let order = drawer_order(state, panels, namespace);
    crate::drawer::with(|d| {
        if order.is_empty() {
            for p in panels {
                d.set_chain(namespace, std::slice::from_ref(p));
            }
        } else {
            d.set_chain(namespace, &order);
        }
    });
}

/// The finger on `panels[0]` has its drawer at `shown`: these panels' drawer
/// follows (a chain: each its own stretch of it).
fn drag_drawers(panels: &[String], namespace: &'static str, shown: f64) {
    let now = std::time::Instant::now();
    if let Some(touched) = panels.first() {
        crate::drawer::with(|d| d.drag_chain(panels, touched, namespace, shown, now));
    }
}

/// Let go of these panels' drawer (the finger on `panels[0]`): the panel
/// under the finger decides, they all settle that way on their springs, and
/// the shell hears it.
fn release_drawers(state: &mut DuoWc, panels: &[String], namespace: &'static str) {
    let now = std::time::Instant::now();
    let Some(touched) = panels.first() else {
        return;
    };
    let open = crate::drawer::with(|d| d.release_chain(panels, touched, namespace, now));
    let word = if open { "open" } else { "closed" };
    for output in panels {
        info!(output, drawer = namespace, state = word, "drawer let go");
        crate::ipc::broadcast(state, &crate::drawer::event(output, namespace, word));
    }
    state.queue_redraw_all();
}

/// Held [`crate::power::POWER_MENU_MS`] with the key still down and a panel lit, the power
/// menu comes ([`crate::powermenu`]); the release then does nothing.
fn arm_power_menu(state: &mut DuoWc) {
    let generation = state.power_key.generation;
    let timer = smithay::reexports::calloop::timer::Timer::from_duration(std::time::Duration::from_millis(
        crate::power::POWER_MENU_MS,
    ));
    let inserted = state.loop_handle.insert_source(timer, move |_, _, state: &mut DuoWc| {
        if state.shot_possible() && state.power_key.menu_due(generation) {
            let output = state.keys_panel();
            state.power_menu_open(&output);
        }
        smithay::reexports::calloop::timer::TimeoutAction::Drop
    });
    if let Err(err) = inserted {
        warn!(?err, "failed to start the power menu timer");
    }
}

/// Close a drawer (crate::drawer) on its spring and tell the shell.
pub(crate) fn close_drawer(state: &mut DuoWc, output: &str, namespace: &'static str) {
    let now = std::time::Instant::now();
    let moved = crate::drawer::with(|d| match d.get_mut(output, namespace) {
        Some(drawer) => {
            drawer.set_open(false, now);
            true
        }
        None => false,
    });
    if moved {
        crate::ipc::broadcast(state, &crate::drawer::event(output, namespace, "closed"));
        state.queue_redraw_all();
    }
}

/// The evdev code of the Back key (XF86Back).
const KEY_BACK: u32 = 158;

/// A Back key to the app with the keyboard; whether there is a keyboard.
pub fn back_key(state: &mut DuoWc) -> bool {
    let Some(keyboard) = state.seat.get_keyboard() else {
        return false;
    };
    let time = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u32)
        .unwrap_or(0);
    let code = smithay::input::keyboard::Keycode::new(KEY_BACK + XKB_OFFSET);
    for (key_state, t) in [(KeyState::Pressed, time), (KeyState::Released, time.wrapping_add(1))] {
        keyboard.input::<(), _>(state, code, key_state, SERIAL_COUNTER.next_serial(), t, |_, _, _| {
            FilterResult::Forward
        });
    }
    true
}

/// Back on a panel: the overview closes if it is open; else a shell
/// surface there closes (the shell does it, told on the event stream);
/// else the panel's front window gets the keyboard and a Back key.
fn go_back(state: &mut DuoWc, output: &str) -> &'static str {
    if state.taskview.open {
        state.overview_close("back");
        return "overview";
    }
    let now = std::time::Instant::now();
    if let Some(ns) = crate::drawer::with(|d| d.open_on(output, now)) {
        close_drawer(state, output, ns);
        return "drawer";
    }
    if state.layer_shown(output, BACK_CLOSES) {
        return "shell";
    }
    let Some(window) = state.output_by_name(output).and_then(|o| state.topmost_on(&o)) else {
        return "none";
    };
    if state.is_lit(output) {
        state.active_output = Some(output.to_owned());
    }
    state.raise_window(&window, true);
    state.refresh_keyboard_focus();
    if !back_key(state) {
        return "none";
    }
    debug!(output, id = crate::state::window_data(&window).id, "Back key sent");
    "app"
}

/// Which edges of a panel are armed: the bottom and the top always, the
/// sides as `back_swipe` says (outer: only the edge away from the hinge;
/// panels one above the other, or one panel alone, have two outer sides).
/// What each edge of `output` does: home at the device's hardware bottom
/// (where the handle is: crate::gesture::hardware_bottom), the shade at the
/// top, back at the other sides as the back-swipe setting says, nothing at
/// an edge that faces the hinge (crate::gesture::roles).
fn edge_roles(state: &DuoWc, output: &str) -> crate::gesture::Roles {
    use crate::config::BackSwipe;
    let home = state.home_edge(output);
    let panels = state.snap_panels(u64::MAX);
    let rects: Vec<crate::overview::Rect> = panels.iter().map(|p| p.rect).collect();
    let facing = match (crate::snap::hinge(&rects), panels.iter().position(|p| p.name == output)) {
        (Some(h), Some(i)) => h.facing_side(i),
        _ => None,
    };
    // `both` and `outer` alike: never from the edge facing the hinge (crate::gesture::roles)
    let back = state.back_swipe != BackSwipe::Off;
    crate::gesture::roles(home, back, back, facing)
}

/// A held side or top touch that has not become a swipe in time is given to
/// the clients after all (a resting hand never becomes a back).
fn arm_held_expiry(state: &mut DuoWc, slot_id: u32, start_time: u32) {
    let Some(held) = state.held_touches.get(&slot_id) else {
        return;
    };
    if !held.held.expired(u64::MAX) {
        return;
    }
    let timer = smithay::reexports::calloop::timer::Timer::from_duration(std::time::Duration::from_millis(
        crate::gesture::SIDE_HOLD_MAX_MS,
    ));
    let _ = state.loop_handle.insert_source(timer, move |_, _, state: &mut DuoWc| {
        state.events_dirty = true;
        let still = state.held_touches.get(&slot_id).map(|h| h.start_time == start_time).unwrap_or(false);
        if still {
            if let Some(held) = state.held_touches.remove(&slot_id) {
                if state.shade_open() && state.shade_touch_down(slot_id, &held.output, held.start) {
                    // Folio's shade is down: the finger is its own (its lift goes there)
                } else if state.dock_modal()
                    && state.dock_touch_down(slot_id, &held.output, held.start, held.start_time)
                {
                    // Folio's dock is up: the finger is its own (its lift goes there)
                } else if state.panel_shows(&held.output) {
                    debug!(slot = slot_id, edge = held.held.edge.name(), "edge touch held still: delivered");
                    if !begin_touch(state, slot_id, &held.output, held.start, held.start_time)
                        && held.at != held.start
                    {
                        deliver_motion(state, slot_id, held.at, held.start_time);
                    }
                }
            }
        }
        smithay::reexports::calloop::timer::TimeoutAction::Drop
    });
}

/// A motion of a delivered touch point, sent by the compositor itself.
fn deliver_motion(state: &mut DuoWc, slot_id: u32, location: Point<f64, Logical>, time: u32) {
    if let Some(slot) = state.touch_slots.get_mut(&slot_id) {
        slot.location = location;
    }
    let Some(touch) = state.seat.get_touch() else {
        return;
    };
    let location = state.client_touch_location(slot_id, location);
    touch.motion(state, None, &MotionEvent { slot: Some(slot_id).into(), location, time });
    touch.frame(state);
}

/// The back arrow follows a side swipe.
fn update_back_arrow(state: &mut DuoWc, slot_id: u32) {
    let Some(touch) = state.swipes.get(&slot_id) else {
        return;
    };
    if !touch.swipe.role.is_side() {
        return;
    }
    let Some(area) = output_area(state, &touch.output) else {
        return;
    };
    let travel = touch.swipe.travel().max(0.0);
    state.carry.back = Some(crate::fx::BackArrow {
        output: touch.output.clone(),
        from_left: touch.swipe.edge == crate::gesture::Edge::Left,
        y: touch.swipe.at.1 - area.y,
        travel,
        armed: touch.swipe.is_back(touch.furthest),
    });
    state.queue_redraw_all();
}

/// A touch point starts where nothing held it back: on the overview if it is
/// open there, or on a split's divider (true: the compositor's), otherwise
/// for the clients.
fn begin_touch(
    state: &mut DuoWc,
    slot_id: u32,
    output: &str,
    location: Point<f64, Logical>,
    time: u32,
) -> bool {
    // Folio side by side: multitasking on the other screen goes, the finger is this one's app's
    if state.overview_beside(output) {
        state.overview_close("the other screen");
    }
    if let Some(out) = state.output_by_name(output) {
        if state.overview_takes(&out, location) {
            state.touch_slots.insert(slot_id, TouchSlot::held(output, location, time));
            state.overview_touch_down(slot_id, &out, location);
            return true;
        }
        if state.divider_takes(&out, location) {
            state.touch_slots.insert(slot_id, TouchSlot::held(output, location, time));
            state.divider_touch_down(slot_id, &out);
            return true;
        }
    }
    deliver_down(state, slot_id, output, location, time);
    false
}

/// A touch point goes down for the clients: the panel becomes the active one,
/// the window under it comes to the front and gets the keyboard.
fn deliver_down(state: &mut DuoWc, slot_id: u32, output: &str, location: Point<f64, Logical>, time: u32) {
    let serial = SERIAL_COUNTER.next_serial();
    state.touch_slots.insert(
        slot_id,
        TouchSlot {
            output: output.to_owned(),
            delivered: true,
            location,
            time,
            serial: Some(serial),
            window: None,
            start: location,
            down: time,
            surface: None,
        },
    );
    state.touch_frame_delivered = true;
    // Never where: the log is the user's to read, so any app's, and the places are a PIN.
    debug!(output, slot = slot_id, "touch down");

    let focus = state.surface_under(location);
    // Where the surface under the finger is now: its motion goes to the
    // client relative to where it is then (it may move under the finger).
    let anchor =
        focus.as_ref().and_then(|(surface, _)| state.surface_origin(surface).map(|o| (surface.clone(), o)));
    if let Some(slot) = state.touch_slots.get_mut(&slot_id) {
        slot.surface = anchor;
    }
    let root = focus.as_ref().map(|(surface, _)| {
        let mut root = surface.clone();
        while let Some(parent) = smithay::wayland::compositor::get_parent(&root) {
            root = parent;
        }
        root
    });
    let layer = root.as_ref().and_then(|root| state.layer_of_surface(root));
    let on_layer = layer.is_some();
    if layer.as_ref().map(|l| crate::state::OSK_NAMESPACES.contains(&l.namespace())) == Some(true) {
        // A key: typing goes on (a touch elsewhere now is the other hand).
        state.osk_keys.insert(slot_id);
        state.last_osk_touch = Some(time);
    }
    // A layer surface that takes no keyboard (a status bar, the dock, a
    // banner, the on-screen keyboard itself): touching it moves nothing,
    // neither the active panel nor the keyboard (a tap on the other panel's
    // bar used to take the on-screen keyboard there).
    let layer_wants_keyboard = layer.as_ref().map(|l| l.can_receive_keyboard_focus()).unwrap_or(false);
    // Touching a window (not a layer surface over it) says where its text
    // field is: in span the on-screen keyboard goes to the other panel.
    let on_window =
        !on_layer && root.as_ref().map(|root| state.window_for_surface(root).is_some()).unwrap_or(false);
    // The window touched comes to the front (with its split partner): the
    // one the surface under the finger belongs to (a popup: the window under
    // it). Not when the finger is on a layer surface (the dock, the bar, the
    // keyboard): the window below it was not touched, and raising it would
    // change the window list under the shell's finger (the dock rebuilt its
    // buttons mid-tap and lost the tap).
    let touched = match &root {
        _ if on_layer => None,
        None => None,
        Some(root) => state.window_for_surface(root).or_else(|| state.window_under(location).map(|(w, _)| w)),
    };
    if let Some(window) = &touched {
        let id = crate::state::window_data(window).id;
        state.carry.last_touch = Some((id, std::time::Instant::now()));
        if let Some(slot) = state.touch_slots.get_mut(&slot_id) {
            slot.window = Some(id);
        }
        // A window without a title bar of its own: held on its top, it lifts.
        if on_window && !state.taskview.open && state.on_top_strip(window, location) {
            state.top_hold_start(slot_id, window, location, time);
        }
        // An Android app's caption bar: a double tap there is full screen.
        if on_window && !state.taskview.open {
            state.android_tap_down(slot_id, window, location, time);
        }
    }
    if on_layer && !layer_wants_keyboard {
        // Nothing moves.
    } else if state.osk_output().is_some() && state.touch_moves_keyboard(output, touched.as_ref(), on_window)
    {
        // The on-screen keyboard is up and this touch would take the keyboard
        // to another window (or the field to the other panel): only if it is
        // a tap, decided when it lifts (crate::oskguard). It reaches the app
        // now either way.
        let typing = crate::oskguard::typing(time, state.last_osk_touch, !state.osk_keys.is_empty());
        debug!(output, slot = slot_id, typing, "touch would move the keyboard: decided on its lift");
        state.pending_focus.insert(
            slot_id,
            crate::state::PendingFocus {
                tentative: crate::oskguard::Tentative::new((location.x, location.y), time, typing),
                output: output.to_owned(),
                window: touched.clone(),
                on_window,
            },
        );
    } else {
        state.focus_by_touch(output, touched.as_ref(), on_window);
    }
    // Where it is for the client: a window shown scaled down takes it in
    // its own coordinates (crate::dialog), as the focus origin is.
    let client =
        focus.as_ref().map(|(surface, _)| state.client_location(surface, location)).unwrap_or(location);
    match &focus {
        None => debug!(output, "touch down on nothing"),
        Some((surface, _)) => debug!(output, target = state.describe_surface(surface), "touch goes to"),
    }

    let Some(touch) = state.seat.get_touch() else {
        return;
    };
    touch.down(state, focus, &DownEvent { slot: Some(slot_id).into(), location: client, serial, time });
}

/// An output's rectangle in the global space, for the edge test.
fn output_area(state: &DuoWc, name: &str) -> Option<Area> {
    let output = state.output_by_name(name)?;
    let g = state.space.output_geometry(&output)?;
    Some(Area { x: g.loc.x as f64, y: g.loc.y as f64, w: g.size.w as f64, h: g.size.h as f64 })
}

/// Decide what a new device is for.
fn device_added(device: &mut libinput::Device) {
    let name = device.name().into_owned();
    let output = device.output_name().map(|o| o.into_owned());
    let touch = device.has_capability(DeviceCapability::Touch);
    let tablet = device.has_capability(DeviceCapability::TabletTool);

    if (touch || tablet) && output.is_none() {
        // The kernel's whole-digitizer devices: no panel to map them to.
        match device.config_send_events_set_mode(SendEventsMode::DISABLED) {
            Ok(()) => info!(device = name, "ignoring a touch device with no output (WL_OUTPUT)"),
            Err(err) => warn!(device = name, ?err, "could not switch off an unmapped touch device"),
        }
        return;
    }
    info!(device = name, output = ?output, touch, tablet, "input device");
}

/// Where a touch on a dark panel is, in that panel's own (unrotated) frame
/// in logical px: for the tent's double tap, which only compares two such
/// points. `x`, `y` are the device position scaled to 0..1_000_000.
fn dark_point(state: &DuoWc, name: &str, x: f64, y: f64) -> (f64, f64) {
    let (w, h) = state
        .output_by_name(name)
        .and_then(|o| o.current_mode().map(|m| (m.size.w as f64, m.size.h as f64)))
        .unwrap_or((1344.0, 1892.0));
    let scale = state.scale.max(1.0);
    (x / 1_000_000.0 * w / scale, y / 1_000_000.0 * h / scale)
}

/// A touch position in the global space, on the output the device belongs to.
///
/// The device's range is the panel in its own, unrotated frame; the position is
/// taken as a fraction of it and turned with the output's rotation.
pub(crate) fn touch_location(
    state: &DuoWc,
    name: &str,
    x: impl Fn(u32) -> f64,
    y: impl Fn(u32) -> f64,
) -> Option<Point<f64, Logical>> {
    let Some(output) = state.output_by_name(name) else {
        debug!(output = name, "touch on an output that is not up");
        return None;
    };
    let geometry = state.space.output_geometry(&output)?;
    let mode = output.current_mode()?.size;
    if mode.w <= 0 || mode.h <= 0 {
        return None;
    }
    let normalised = (x(mode.w as u32) / mode.w as f64, y(mode.h as u32) / mode.h as f64);
    let local = crate::rotation::touch_to_local(
        normalised,
        Rotation::from_transform(output.current_transform()),
        mode,
        output.current_scale().fractional_scale(),
    );
    Some(geometry.loc.to_f64() + local)
}

fn keyboard(
    state: &mut DuoWc,
    event: <LibinputInputBackend as smithay::backend::input::InputBackend>::KeyboardKeyEvent,
) {
    // A Surface pen's top button: never the seat's (crate::penbutton).
    let device = Event::device(&event);
    if crate::penbutton::takes(device.sysname()) {
        crate::penbutton::key(state, device.sysname(), event.key_code().raw(), event.state());
        return;
    }
    key_input(state, event.key_code(), event.state(), event.time_msec());
}

/// One key of the seat (xkb keycode: evdev + 8): a plugged keyboard's, or
/// laptop mode's keyboard panel's (crate::laptopmode), through the same
/// rules (the power and volume keys, a dark screen, the compositor's keys).
/// The desktop simulator's power key ([`crate::sim`]): its presses and releases, as the PMIC
/// key gives them.
#[cfg(feature = "windowed")]
pub(crate) fn sim_power_key(state: &mut DuoWc, press: crate::ipc::SimPress) {
    use crate::ipc::SimPress;
    let down = crate::turnlog::monotonic_now().as_millis() as u32;
    let key = |code: u32| smithay::input::keyboard::Keycode::new(code + XKB_OFFSET);
    let mut does = |code: u32, pressed: bool, after: u32| {
        let what = if pressed { KeyState::Pressed } else { KeyState::Released };
        key_input(state, key(code), what, down.wrapping_add(after));
    };
    match press {
        SimPress::Short => {
            does(KEY_POWER, true, 0);
            does(KEY_POWER, false, 60);
        }
        SimPress::Long => {
            does(KEY_POWER, true, 0);
            does(KEY_POWER, false, crate::power::LONG_PRESS_MS);
        }
        SimPress::Double => {
            for (pressed, after) in [(true, 0), (false, 60), (true, 160), (false, 220)] {
                does(KEY_POWER, pressed, after);
            }
        }
        SimPress::Shot => {
            does(KEY_POWER, true, 0);
            does(KEY_VOLUMEDOWN, true, 40);
            does(KEY_VOLUMEDOWN, false, 200);
            does(KEY_POWER, false, 220);
        }
        // held until `up`: the menu comes by its own timer
        SimPress::Down => does(KEY_POWER, true, 0),
        SimPress::Up => does(KEY_POWER, false, 0),
    }
}

/// Ctrl and the key that types `sym` in the layout in force, pressed and let go in the app with
/// the keyboard (the pen menu's undo: Ctrl+Z is not where a US keyboard has it on every one).
pub(crate) fn chord(state: &mut DuoWc, sym: Keysym) {
    use crate::laptop::code::{LEFTCTRL, Z};
    use smithay::input::keyboard::Keycode;
    let Some(keyboard) = state.seat.get_keyboard() else {
        return;
    };
    let found = keyboard.with_xkb_state(state, |ctx| {
        let xkb = ctx.xkb().lock().ok()?;
        let layout = xkb.active_layout();
        (XKB_OFFSET + 1..256)
            .map(Keycode::new)
            .find(|&code| xkb.raw_syms_for_key_in_layout(code, layout).first() == Some(&sym))
    });
    let key = found.unwrap_or(Keycode::new(Z + XKB_OFFSET));
    let ctrl = Keycode::new(LEFTCTRL + XKB_OFFSET);
    let time = crate::turnlog::monotonic_now().as_millis() as u32;
    for (code, pressed) in [
        (ctrl, KeyState::Pressed),
        (key, KeyState::Pressed),
        (key, KeyState::Released),
        (ctrl, KeyState::Released),
    ] {
        key_input(state, code, pressed, time);
    }
}

pub(crate) fn key_input(
    state: &mut DuoWc,
    keycode: smithay::input::keyboard::Keycode,
    key_state: KeyState,
    time: u32,
) {
    let Some(keyboard) = state.seat.get_keyboard() else {
        return;
    };
    let serial = SERIAL_COUNTER.next_serial();
    let running = state.running.clone();
    let code = keycode.raw();

    if code == KEY_POWER + XKB_OFFSET {
        match key_state {
            KeyState::Pressed => {
                state.power_key.press(time);
                if !state.power_key_chord(time) {
                    arm_power_menu(state);
                }
            }
            KeyState::Released => match state.power_key.release(time) {
                PowerPress::Short => state.power_key_short(),
                PowerPress::Double => state.power_key_double(),
                PowerPress::Taken => debug!("power key let go after a screenshot"),
                PowerPress::Long => info!("power key held: ignored (long presses are not bound)"),
                PowerPress::Menu => debug!("power key let go after the power menu"),
                PowerPress::Stray => {}
            },
        }
        return;
    }
    if let Some(key) = code.checked_sub(XKB_OFFSET).and_then(volume_key) {
        let pressed = key_state == KeyState::Pressed;
        // volume down may be half of a screenshot (crate::powerkeys)
        if key != "down" || !state.volume_down_key(pressed, time) {
            tell_volume(state, key, pressed);
        }
        return;
    }
    // Escape puts the power menu away (a keyboard at hand).
    if key_state == KeyState::Pressed && code == KEY_ESC + XKB_OFFSET && state.power_menu_up() {
        state.power_menu_close("Escape");
        state.suppressed_keys.insert(code);
        return;
    }
    match key_state {
        KeyState::Pressed if state.screen_dark() || state.ambient.is_some() => {
            if state.ext_connected() && state.ambient.is_none() {
                // At a desk (an external display up): a key wakes the
                // screen, as on a computer (the key itself is not delivered).
                state.wake("key, external display");
            }
            debug!(code, "key on a dark screen, not delivered");
            state.suppressed_keys.insert(code);
            return;
        }
        KeyState::Pressed => state.note_activity(),
        KeyState::Released if state.suppressed_keys.remove(&code) => return,
        KeyState::Released => {}
    }

    let intercepted =
        keyboard.input::<(), _>(state, keycode, key_state, serial, time, |state, modifiers, handle| {
            if key_state == KeyState::Pressed
                && state.taskview.open
                && handle.modified_sym() == Keysym::Escape
            {
                state.overview_close("Escape");
                return FilterResult::Intercept(());
            }
            // The compositor's keys for windows and outputs (crate::extout):
            // Super + arrows, Super + Shift + left / right, Alt + Tab.
            if key_state == KeyState::Pressed
                && !state.lock.locked
                && state.desk_shortcut(
                    modifiers.logo,
                    modifiers.shift,
                    modifiers.alt,
                    handle.modified_sym().raw(),
                )
            {
                return FilterResult::Intercept(());
            }
            if key_state == KeyState::Pressed && is_quit(modifiers, handle.modified_sym()) {
                info!("quit combination pressed");
                running.store(false, std::sync::atomic::Ordering::SeqCst);
                return FilterResult::Intercept(());
            }
            FilterResult::Forward
        });
    // A key of the seat went to a client: the seat's keymap is the active one
    // (crate::keymapsync).
    if intercepted.is_none() && keyboard.current_focus().is_some() {
        state.keymap_sync.seat_key();
    }
    // A plugged keyboard may have switched the layout (xkb_options grp:...):
    // laptop mode's keys show the one in force.
    state.laptop_note_group();
}

/// A volume key for the shell, which changes the volume.
pub(crate) fn tell_volume(state: &mut DuoWc, key: &str, pressed: bool) {
    // The ambient screen counts as dark: the volume changes, nothing shows.
    let dark = state.screen_dark() || state.ambient.is_some();
    if pressed && !dark {
        state.note_activity();
    }
    let output = if dark { None } else { state.active_output().map(|o| o.name()) };
    debug!(key, pressed, dark, ?output, "volume key");
    crate::ipc::broadcast(state, &volume_key_event(key, pressed, output.as_deref()));
}

/// Ctrl+Alt+Backspace, the way out with a keyboard plugged in.
fn is_quit(modifiers: &ModifiersState, keysym: Keysym) -> bool {
    modifiers.ctrl && modifiers.alt && keysym == Keysym::BackSpace
}

/// A volume key by its evdev code: `up`, `down` or `mute`.
fn volume_key(evdev_code: u32) -> Option<&'static str> {
    match evdev_code {
        KEY_VOLUMEUP => Some("up"),
        KEY_VOLUMEDOWN => Some("down"),
        KEY_MUTE => Some("mute"),
        _ => None,
    }
}

/// The event-stream line for a volume key; `output` is the panel for the
/// volume display, none while the screen is dark (show nothing, wake nothing).
fn volume_key_event(key: &str, pressed: bool, output: Option<&str>) -> serde_json::Value {
    serde_json::json!({
        "event": "volume_key",
        "key": key,
        "state": if pressed { "pressed" } else { "released" },
        "output": output,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn volume_keys_by_evdev_code() {
        assert_eq!(volume_key(115), Some("up"));
        assert_eq!(volume_key(114), Some("down"));
        assert_eq!(volume_key(113), Some("mute"));
        assert_eq!(volume_key(KEY_POWER), None);
        // KEY_ENTER, KEY_PLAYPAUSE: not ours.
        assert_eq!(volume_key(28), None);
        assert_eq!(volume_key(164), None);
    }

    #[test]
    fn volume_key_events_name_the_panel_or_none() {
        let lit = volume_key_event("up", true, Some("DSI-2"));
        assert_eq!(lit["event"], "volume_key");
        assert_eq!(lit["key"], "up");
        assert_eq!(lit["state"], "pressed");
        assert_eq!(lit["output"], "DSI-2");
        let dark = volume_key_event("down", false, None);
        assert_eq!(dark["state"], "released");
        assert!(dark["output"].is_null());
    }

    #[test]
    fn the_late_closer_closes_off_the_caller() {
        use std::io::Read as _;
        let (mine, theirs) = std::os::unix::net::UnixStream::pair().unwrap();
        mine.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        let closer = LateCloser::new();
        closer.close(OwnedFd::from(theirs));
        // The other end closed: end of stream, not a timeout.
        let mut buf = [0u8; 1];
        assert_eq!((&mine).read(&mut buf).unwrap(), 0);
    }

    #[test]
    fn a_slow_input_turn_says_where_the_time_went() {
        let quick = InputTurn { events: 3, total: Duration::from_millis(2), ..Default::default() };
        assert_eq!(quick.slow(), None);
        let at_limit = InputTurn { total: SLOW_INPUT_TURN, ..Default::default() };
        assert_eq!(at_limit.slow(), None);
        let hotplug = InputTurn {
            events: 2,
            added: 1,
            removed: 1,
            handlers: Duration::from_micros(500),
            total: Duration::from_micros(30_500),
        };
        assert_eq!(
            hotplug.slow().as_deref(),
            Some("input turn held the loop 30.5 ms (libinput 30.0, handlers 0.5): 2 events, devices +1 -1")
        );
    }
}
