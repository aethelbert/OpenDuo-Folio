//! Folio's keyboard in Android apps: the rules (pure). The live half is in
//! [`crate::waydroid`], Android's half in `android/duo2-android-task
//! keyboard`.
//!
//! Waydroid says nothing to Wayland about text fields (no
//! `zwp_text_input_v3`), so Android typed with its own keyboard, a window of
//! its own ([`crate::android::IME_APP_ID`]). That window is the sign that a
//! field wants typing: it comes with the field and goes with it. So:
//!
//! - Android's stock keyboard stays the one chosen inside Android, but its
//!   window is not drawn here. Folio's keyboard is shown instead, and its
//!   keys reach the app as a plugged keyboard's do.
//! - Android makes the room itself, as for any keyboard of its own: its
//!   keyboard is sized to Folio's ([`room_px`]), to the pixel, so the app
//!   scrolls its field into sight and the one Android display keeps its size
//!   (shrinking the window would resize it: [`crate::android`]). Where
//!   Folio's takes nothing from the app (stacked, floating), neither does
//!   Android's: it then shows nothing at all, as with a plugged keyboard.
//! - Another keyboard chosen inside Android (Gee-board, ...) is left alone and
//!   drawn ([`Whose::Other`]); so is Android's until it is known to be the
//!   stock one, sized.

use std::time::{Duration, Instant};

/// The least height of Android's stock keyboard (Android px): smaller, its
/// emoji page overflows a table of its own and the keyboard crashes (tried on
/// the phone, 2026-12-13: 120 works, 60 does not).
pub const LEAST_PX: u32 = 120;

/// How long the room has to stay the same before Android is told (a turn
/// changes it panel by panel).
pub const SETTLE: Duration = Duration::from_millis(400);

/// Whose keyboard types in Android apps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Whose {
    /// Not known (Android not asked yet, or it did not answer): its own is drawn.
    Unknown = 0,
    /// Folio's: Android's stock keyboard is sized to it and not drawn.
    Folio = 1,
    /// Another one chosen inside Android.
    Other = 2,
}

impl Whose {
    /// From the helper's exit status (`duo2-android-task keyboard`).
    pub fn of_exit(code: Option<i32>) -> Whose {
        match code {
            Some(0) => Whose::Folio,
            Some(5) => Whose::Other,
            _ => Whose::Unknown,
        }
    }

    /// From its number (kept in an atomic, set by the helper's thread).
    pub fn from_u8(v: u8) -> Whose {
        match v {
            1 => Whose::Folio,
            2 => Whose::Other,
            _ => Whose::Unknown,
        }
    }
}

/// The height Android's keyboard is to have (Android px): what Folio's, its
/// top at `keyboard_top`, covers of the app's window, which ends at
/// `window_bottom` (logical px). 0: it covers nothing of it.
pub fn room_px(window_bottom: f64, keyboard_top: Option<f64>, scale: f64) -> u32 {
    let covered = keyboard_top.map_or(0.0, |top| window_bottom - top);
    if covered < 1.0 {
        return 0;
    }
    ((covered * scale).floor() as u32).max(LEAST_PX)
}

/// What to do about Android's keyboard's height now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// Android has it.
    Nothing,
    /// Not settled yet: look again after this long.
    Wait(Duration),
    /// Tell Android this height.
    Tell(u32),
}

/// When Android is told its keyboard's height.
#[derive(Debug, Default)]
pub struct Fitting {
    /// What Android was told last.
    told: Option<u32>,
    /// Another height, and since when it is wanted.
    wanted: Option<(u32, Instant)>,
}

impl Fitting {
    /// The height wanted now is `px`.
    pub fn step(&mut self, px: u32, now: Instant) -> Step {
        if self.told == Some(px) {
            self.wanted = None;
            return Step::Nothing;
        }
        let since = match self.wanted {
            Some((w, since)) if w == px => since,
            _ => {
                self.wanted = Some((px, now));
                now
            }
        };
        let waited = now.saturating_duration_since(since);
        if waited < SETTLE {
            return Step::Wait(SETTLE - waited);
        }
        self.wanted = None;
        self.told = Some(px);
        Step::Tell(px)
    }

    /// Tell it again though it did not change: an Android app opened, and
    /// another keyboard may have been chosen inside Android meanwhile (or
    /// Android started anew, or did not answer).
    pub fn ask_again(&mut self) {
        self.told = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn android_makes_the_room_folio_s_keyboard_covers() {
        // the panel 757 high, the keyboard's top at 440: 317 logical px at 2.5
        assert_eq!(room_px(757.0, Some(440.0), 2.5), 792);
        // the window ends above the taskbar: less of the keyboard is over it
        assert_eq!(room_px(693.0, Some(440.0), 2.5), 632);
    }

    #[test]
    fn no_room_where_the_keyboard_covers_none_of_the_app() {
        assert_eq!(room_px(757.0, None, 2.5), 0, "stacked or floating");
        assert_eq!(room_px(538.0, Some(538.0), 2.5), 0);
        assert_eq!(room_px(538.0, Some(600.0), 2.5), 0);
    }

    #[test]
    fn never_a_height_android_s_keyboard_crashes_at() {
        assert_eq!(room_px(757.0, Some(750.0), 2.5), LEAST_PX);
    }

    #[test]
    fn the_helper_s_answer() {
        assert_eq!(Whose::of_exit(Some(0)), Whose::Folio);
        assert_eq!(Whose::of_exit(Some(5)), Whose::Other);
        assert_eq!(Whose::of_exit(Some(3)), Whose::Unknown, "Android still starting");
        assert_eq!(Whose::of_exit(None), Whose::Unknown);
        for w in [Whose::Unknown, Whose::Folio, Whose::Other] {
            assert_eq!(Whose::from_u8(w as u8), w);
        }
    }

    #[test]
    fn android_is_told_once_the_room_settled_and_only_once() {
        let t = Instant::now();
        let ms = |n: u64| t + Duration::from_millis(n);
        let mut fit = Fitting::default();
        assert_eq!(fit.step(792, ms(0)), Step::Wait(SETTLE));
        assert_eq!(fit.step(500, ms(200)), Step::Wait(SETTLE), "it changed: waited for anew");
        assert_eq!(fit.step(500, ms(300)), Step::Wait(SETTLE - Duration::from_millis(100)));
        assert_eq!(fit.step(500, ms(600)), Step::Tell(500));
        assert_eq!(fit.step(500, ms(5000)), Step::Nothing);
        // back and forth within the wait: nothing to tell
        assert_eq!(fit.step(792, ms(6000)), Step::Wait(SETTLE));
        assert_eq!(fit.step(500, ms(6100)), Step::Nothing);
    }

    #[test]
    fn asked_again_when_an_app_opens() {
        // another keyboard may have been chosen inside Android meanwhile
        let t = Instant::now();
        let mut fit = Fitting::default();
        fit.step(500, t);
        assert_eq!(fit.step(500, t + SETTLE), Step::Tell(500));
        assert_eq!(fit.step(500, t + SETTLE * 2), Step::Nothing);
        fit.ask_again();
        // (settled first here too: the app opening may change the room)
        assert_eq!(fit.step(500, t + SETTLE * 3), Step::Wait(SETTLE));
        assert_eq!(fit.step(500, t + SETTLE * 4), Step::Tell(500));
        assert_eq!(fit.step(500, t + SETTLE * 5), Step::Nothing);
    }
}
