//! What the power key does with another press: with volume down held a screenshot, as on Android
//! ([`Chord`]), and pressed twice what the owner chose, one thing for the phone open and another
//! for the phone shut ([`Twice`]; the owner, 2026-12-13: "Default while device is shut should be
//! flashlight on/off. Default while device is open should be camera").
//!
//! - **The screenshot** is taken as the second of the two keys goes down ([`crate::shotcard`]), not
//!   after a hold: the power key held with volume down for many seconds is the PMIC's hardware
//!   reset. Either key may come first. A volume-down press waits [`WAIT_MS`] for the power key
//!   before it counts as one, or every screenshot would turn the volume down (Android does the
//!   same). On a dark phone there is nothing to take and both keys are themselves.
//! - **A double press on a lit, open phone** holds the first press back for
//!   [`crate::power::DOUBLE_PRESS_MS`]: the screen neither goes off and on again on the way to the
//!   camera nor locks. With nothing chosen for it there is no wait. Shut or dark, the first press
//!   acts at once, as it always did.

use std::time::Duration;

use serde_json::json;
use smithay::reexports::calloop::timer::{TimeoutAction, Timer};
use tracing::{debug, info, warn};

use crate::shadeinfo::Switch;
use crate::state::DuoWc;

/// How long after the power key volume down may follow.
pub const POWER_FIRST_MS: u32 = 600;
/// How long after volume down the power key may follow.
pub const VOLUME_FIRST_MS: u32 = 400;
/// How long a volume-down press waits for the power key before it turns the volume down.
pub const WAIT_MS: u64 = 150;

/// Where the volume-down key is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Down {
    #[default]
    Up,
    /// Down since then (the event's clock), not told yet.
    Waiting(u32),
    /// Down since then, and the volume goes down.
    Told(u32),
    /// Half of a screenshot.
    Taken,
}

/// What the volume is told.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tell {
    Nothing,
    Press,
    Release,
    /// A press and its release.
    Tap,
}

/// What a volume-down press is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OnVolume {
    /// The power key is down: a screenshot.
    Shot,
    /// Ask again ([`Chord::waited`]) after [`WAIT_MS`], with this.
    Wait(u64),
    /// The volume's.
    Press,
}

/// The power key and volume down, pressed together.
#[derive(Debug, Clone, Default)]
pub struct Chord {
    down: Down,
    presses: u64,
}

impl Chord {
    /// Volume down went down at `time`; `power`: since when the power key is down, if it is (and
    /// has done nothing yet); `lit`: there is something to take a picture of.
    pub fn volume_down(&mut self, time: u32, power: Option<u32>, lit: bool) -> OnVolume {
        self.presses += 1;
        if !lit {
            self.down = Down::Told(time);
            return OnVolume::Press;
        }
        if power.is_some_and(|since| time.wrapping_sub(since) <= POWER_FIRST_MS) {
            self.down = Down::Taken;
            return OnVolume::Shot;
        }
        self.down = Down::Waiting(time);
        OnVolume::Wait(self.presses)
    }

    /// The wait of press `n` is over: whether the volume is told of it now.
    pub fn waited(&mut self, n: u64) -> bool {
        match self.down {
            Down::Waiting(since) if n == self.presses => {
                self.down = Down::Told(since);
                true
            }
            _ => false,
        }
    }

    /// Volume down came up.
    pub fn volume_up(&mut self) -> Tell {
        match std::mem::take(&mut self.down) {
            Down::Waiting(_) => Tell::Tap,
            Down::Told(_) => Tell::Release,
            Down::Up | Down::Taken => Tell::Nothing,
        }
    }

    /// The power key went down at `time`: a screenshot (and what the volume is told: it stops
    /// going down), or None.
    pub fn power_down(&mut self, time: u32, lit: bool) -> Option<Tell> {
        let (since, tell) = match self.down {
            Down::Waiting(since) => (since, Tell::Nothing),
            Down::Told(since) => (since, Tell::Release),
            Down::Up | Down::Taken => return None,
        };
        if !lit || time.wrapping_sub(since) > VOLUME_FIRST_MS {
            return None;
        }
        self.down = Down::Taken;
        Some(tell)
    }
}

/// Something a double press does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Twice {
    Nothing,
    /// The rear LED on or off.
    Torch,
    /// The camera app.
    Camera,
    Screenshot,
    /// Do not disturb on or off.
    Dnd,
    /// What plays, on or paused.
    Play,
    /// Multitasking.
    Tasks,
    /// The app drawer.
    Apps,
    /// An app, by its desktop file's name ("org.gnome.Nautilus.desktop").
    App(String),
}

/// The longest app name taken.
const APP_LEN: usize = 200;

impl Twice {
    /// From the config's word: `off`, `torch`, `camera`, `screenshot`, `dnd`, `play`, `tasks`,
    /// `apps`, or `app:NAME.desktop`.
    pub fn parse(word: &str) -> Option<Twice> {
        Some(match word {
            "off" => Twice::Nothing,
            "torch" => Twice::Torch,
            "camera" => Twice::Camera,
            "screenshot" => Twice::Screenshot,
            "dnd" => Twice::Dnd,
            "play" => Twice::Play,
            "tasks" => Twice::Tasks,
            "apps" => Twice::Apps,
            _ => {
                let app = word.strip_prefix("app:")?;
                let plain = app.chars().all(|c| c.is_ascii_alphanumeric() || "._-+@".contains(c));
                if !plain || !app.ends_with(".desktop") || app.len() > APP_LEN || app.starts_with('.') {
                    return None;
                }
                Twice::App(app.to_owned())
            }
        })
    }

    /// [`Twice::parse`]'s word.
    pub fn word(&self) -> String {
        match self {
            Twice::Nothing => "off".into(),
            Twice::Torch => "torch".into(),
            Twice::Camera => "camera".into(),
            Twice::Screenshot => "screenshot".into(),
            Twice::Dnd => "dnd".into(),
            Twice::Play => "play".into(),
            Twice::Tasks => "tasks".into(),
            Twice::Apps => "apps".into(),
            Twice::App(app) => format!("app:{app}"),
        }
    }

    /// Whether it is of use on a phone that is shut: nothing that needs a screen.
    pub fn works_shut(&self) -> bool {
        matches!(self, Twice::Nothing | Twice::Torch | Twice::Dnd | Twice::Play)
    }
}

/// The owner's two choices (`power_twice_open`, `power_twice_shut`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choices {
    pub open: Twice,
    pub shut: Twice,
}

impl Default for Choices {
    fn default() -> Self {
        Choices { open: Twice::Camera, shut: Twice::Torch }
    }
}

impl Choices {
    /// What a double press does with the phone folded `posture`.
    pub fn of(&self, posture: Option<&str>) -> &Twice {
        if crate::ambient::is_closed(posture) {
            &self.shut
        } else {
            &self.open
        }
    }

    /// For `get_state`.
    pub fn summary(&self) -> serde_json::Value {
        json!({ "open": self.open.word(), "shut": self.shut.word() })
    }
}

/// The camera apps, the first that is there (GNOME's, the older one, the phones').
pub const CAMERAS: [&str; 4] = [
    "org.gnome.Snapshot.desktop",
    "org.gnome.Cheese.desktop",
    "org.postmarketos.Megapixels.desktop",
    "me.gapixels.Megapixels.desktop",
];

impl DuoWc {
    /// The panel in use, where what the keys bring comes: the active one, or the one that shows.
    pub(crate) fn keys_panel(&self) -> String {
        let active = self.active_output().map(|o| o.name());
        let shown = |name: &String| crate::extout::is_panel(name) && self.panel_shows(name);
        active
            .clone()
            .filter(shown)
            .or_else(|| self.space.outputs().map(|o| o.name()).find(shown))
            .or(active)
            .unwrap_or_default()
    }

    /// Whether there is a lit screen to take a picture of.
    pub fn shot_possible(&self) -> bool {
        !self.screen_dark() && self.ambient.is_none()
    }

    /// Volume down, pressed or let go at `time`. -> whether it was looked after here.
    pub(crate) fn volume_down_key(&mut self, pressed: bool, time: u32) -> bool {
        if !pressed {
            match self.chord.volume_up() {
                Tell::Nothing => {}
                Tell::Release => crate::input::tell_volume(self, "down", false),
                Tell::Press | Tell::Tap => {
                    crate::input::tell_volume(self, "down", true);
                    crate::input::tell_volume(self, "down", false);
                }
            }
            return true;
        }
        let (power, lit) = (self.power_key.held_since(), self.shot_possible());
        match self.chord.volume_down(time, power, lit) {
            OnVolume::Press => crate::input::tell_volume(self, "down", true),
            OnVolume::Shot => {
                self.power_key.take();
                self.shot_take("power and volume down");
            }
            OnVolume::Wait(n) => {
                let wait = Timer::from_duration(Duration::from_millis(WAIT_MS));
                let inserted = self.loop_handle.insert_source(wait, move |_, _, state: &mut DuoWc| {
                    if state.chord.waited(n) {
                        crate::input::tell_volume(state, "down", true);
                    }
                    TimeoutAction::Drop
                });
                if inserted.is_err() && self.chord.waited(n) {
                    crate::input::tell_volume(self, "down", true);
                }
            }
        }
        true
    }

    /// The power key went down at `time`: whether it was the second half of a screenshot.
    pub(crate) fn power_key_chord(&mut self, time: u32) -> bool {
        let lit = self.shot_possible();
        let Some(tell) = self.chord.power_down(time, lit) else {
            return false;
        };
        if tell == Tell::Release {
            crate::input::tell_volume(self, "down", false);
        }
        self.power_key.take();
        self.shot_take("volume down and power");
        true
    }

    /// A short press came up: it acts now, or once it is sure that no second one follows.
    pub(crate) fn power_key_short(&mut self) {
        let waits = self.shot_possible()
            && !crate::ambient::is_closed(self.posture.as_deref())
            && self.power_twice.open != Twice::Nothing
            && self.ring.ring() == crate::power::Ring::Off;
        if !waits {
            self.power_key_pressed();
            return;
        }
        let press = self.power_key.generation;
        let wait = Timer::from_duration(Duration::from_millis(crate::power::DOUBLE_PRESS_MS as u64));
        let inserted = self.loop_handle.insert_source(wait, move |_, _, state: &mut DuoWc| {
            if state.power_key.generation == press {
                state.power_key_pressed();
            }
            TimeoutAction::Drop
        });
        if inserted.is_err() {
            self.power_key_pressed();
        }
    }

    /// The power key pressed twice: what the owner chose for the phone as it is folded.
    pub fn power_key_double(&mut self) {
        let shut = crate::ambient::is_closed(self.posture.as_deref());
        let what = self.power_twice.of(self.posture.as_deref()).clone();
        info!(what = what.word(), shut, "power key pressed twice");
        if what == Twice::Nothing {
            // a press like any other
            self.power_key_pressed();
            return;
        }
        if shut {
            // the glance, so the hand sees that something happened
            if self.ambient.is_none() {
                self.ambient_start(crate::ambient::Kind::Glance);
            }
        } else {
            self.ambient_end("power key twice");
            if self.screen_dark() {
                self.wake("power key twice");
            }
            self.note_activity();
        }
        self.feel("tap");
        let output = self.keys_panel();
        match what {
            Twice::Nothing => {}
            Twice::Torch => self.shade_flip(Switch::TorchOver),
            Twice::Dnd => self.shade_flip(Switch::DndOver),
            Twice::Play => self.shade_flip(Switch::PlayOver),
            Twice::Screenshot => self.shot_take("power key twice"),
            Twice::Camera => {
                let there = CAMERAS.iter().find(|id| self.dock_has_app(id));
                match there {
                    Some(id) => self.power_twice_app(id, &output),
                    None => {
                        info!("no camera app");
                        crate::ipc::broadcast_trusted(self, &json!({ "event": "no_camera" }));
                    }
                }
            }
            Twice::App(id) if self.dock_has_app(&id) => self.power_twice_app(&id, &output),
            Twice::App(id) => warn!(id, "the app for the power key is not there"),
            Twice::Tasks | Twice::Apps if self.lock.locked => {
                debug!("locked: not now");
            }
            Twice::Tasks => {
                self.taskview.summoned = Some(output);
                self.dock_vanish("multitasking from the power key");
                self.overview_open("power key twice");
            }
            Twice::Apps => self.drawer_open(&output),
        }
    }

    /// An app from the power key: a lock without a PIN gives way to it (whoever has the phone in
    /// hand could swipe it away), with one it waits behind the lock screen.
    fn power_twice_app(&mut self, id: &str, output: &str) {
        if self.lock.locked && !crate::lock::policy_has_pin() {
            self.force_unlock();
        }
        self.overview_close("an app from the power key");
        self.shade_close("an app from the power key");
        self.dock_launch(id, output);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_keys_take_a_screenshot_whichever_comes_first() {
        // power, then volume: the volume hears nothing of it
        let mut c = Chord::default();
        assert_eq!(c.volume_down(1200, Some(1000), true), OnVolume::Shot);
        assert_eq!(c.volume_up(), Tell::Nothing);
        // volume, then power, within the wait
        let OnVolume::Wait(n) = c.volume_down(5000, None, true) else { panic!("it waits") };
        assert_eq!(c.power_down(5060, true), Some(Tell::Nothing));
        assert!(!c.waited(n), "it is the screenshot's now");
        assert_eq!(c.volume_up(), Tell::Nothing);
        // a little later: the volume has begun to go down, and stops
        let OnVolume::Wait(n) = c.volume_down(9000, None, true) else { panic!("it waits") };
        assert!(c.waited(n));
        assert_eq!(c.power_down(9300, true), Some(Tell::Release));
        assert_eq!(c.volume_up(), Tell::Nothing, "told already");
    }

    #[test]
    fn volume_down_alone_is_the_volumes() {
        let mut c = Chord::default();
        // a tap shorter than the wait is not lost
        let OnVolume::Wait(n) = c.volume_down(1000, None, true) else { panic!("it waits") };
        assert_eq!(c.volume_up(), Tell::Tap);
        assert!(!c.waited(n), "told at its release");
        // held
        let OnVolume::Wait(n) = c.volume_down(2000, None, true) else { panic!("it waits") };
        assert!(c.waited(n));
        assert!(!c.waited(n), "once");
        assert_eq!(c.volume_up(), Tell::Release);
        // a wait from an earlier press says nothing of this one
        let OnVolume::Wait(old) = c.volume_down(3000, None, true) else { panic!("it waits") };
        c.volume_up();
        c.volume_down(3050, None, true);
        assert!(!c.waited(old));
        // held for a while, then the power key: the screen goes off, as ever
        let OnVolume::Wait(n) = c.volume_down(5000, None, true) else { panic!("it waits") };
        assert!(c.waited(n));
        assert_eq!(c.power_down(7000, true), None);
        assert_eq!(c.volume_up(), Tell::Release);
    }

    #[test]
    fn in_the_dark_both_keys_are_themselves() {
        let mut c = Chord::default();
        assert_eq!(c.volume_down(1100, Some(1000), false), OnVolume::Press);
        assert_eq!(c.power_down(1150, false), None);
        assert_eq!(c.volume_up(), Tell::Release);
        // the power key long down (its menu is near): no screenshot either
        assert!(matches!(c.volume_down(9000, Some(8000), true), OnVolume::Wait(_)));
        // across the wrap of the clock
        assert_eq!(c.volume_down(20, Some(u32::MAX - 20), true), OnVolume::Shot);
    }

    #[test]
    fn the_owners_defaults() {
        let c = Choices::default();
        assert_eq!(c.of(Some("closed")), &Twice::Torch);
        for open in [Some("open_dpm"), Some("read"), Some("peek_left"), None] {
            assert_eq!(c.of(open), &Twice::Camera, "{open:?}");
        }
        assert_eq!(c.summary(), json!({ "open": "camera", "shut": "torch" }));
    }

    #[test]
    fn every_choice_has_a_word_and_comes_back_from_it() {
        use Twice::*;
        let app = App("org.gnome.Nautilus.desktop".into());
        for t in [Nothing, Torch, Camera, Screenshot, Dnd, Play, Tasks, Apps, app] {
            assert_eq!(Twice::parse(&t.word()), Some(t.clone()), "{t:?}");
        }
        for bad in ["", "Torch", "app:", "app:x", "app:../x.desktop", "app:a b.desktop", "app:.desktop"] {
            assert_eq!(Twice::parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_shut_phone_is_offered_nothing_that_needs_a_screen() {
        for t in [Twice::Camera, Twice::Screenshot, Twice::Tasks, Twice::Apps, Twice::App("a.desktop".into())]
        {
            assert!(!t.works_shut(), "{t:?}");
        }
        for t in [Twice::Nothing, Twice::Torch, Twice::Dnd, Twice::Play] {
            assert!(t.works_shut(), "{t:?}");
        }
    }
}
