//! Folio's on-screen keyboard, the claim and the keys it may type (pure).
//! duo-wc draws the keyboard, takes its touches and types its keys itself
//! while Folio's claim asks it to (`claim_keyboard` with `draw`:
//! [`crate::fkstate`]); a shell that draws its own keyboard uses the
//! snapshot's `text_input` and `type_key` instead. Either way the keys go
//! into the seat as a hardware keyboard's: every app gets them, whatever
//! input method it speaks, in the seat's layout.

use std::time::{Duration, Instant};

use crate::laptop::code::*;

/// How long the shell's claim on the keyboard lasts unless renewed
/// (`set_keyboard`'s default): the shell renews it well before.
pub const CLAIM_TTL: Duration = Duration::from_secs(60);

/// The shell's claim that it draws the on-screen keyboard: while it holds,
/// the stock one (phosh-osk-stub, squeekboard) is hidden and told a keyboard
/// is there so it does not unfold. It lapses unless renewed, so a shell that
/// went away (Folio fell back to the classic shell) leaves the stock
/// keyboard to the phone again.
#[derive(Debug, Clone, Copy, Default)]
pub struct Claim {
    until: Option<Instant>,
}

impl Claim {
    /// Claimed (for `ttl` from `now`) or given up.
    pub fn set(&mut self, own: bool, ttl: Duration, now: Instant) {
        self.until = own.then(|| now + ttl);
    }

    /// Whether it holds at `now`.
    pub fn held(&self, now: Instant) -> bool {
        self.until.is_some_and(|u| now < u)
    }
}

/// Whether `type_key` may type this evdev code: the keys a keyboard types
/// (the character keys of every board, Shift, Backspace, Tab, Enter, Space,
/// Esc, Delete, Home, End, the arrows), never the power, volume or other
/// keys duo-wc acts on itself.
pub fn typable(code: u32) -> bool {
    crate::laptop::char_codes().any(|c| c == code)
        || [
            LEFTSHIFT, RIGHTSHIFT, BACKSPACE, TAB, ENTER, SPACE, ESC, DELETE, HOME, END, LEFT, RIGHT, UP,
            DOWN,
        ]
        .contains(&code)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn the_shell_s_claim_lapses_unless_renewed() {
        let t0 = Instant::now();
        let mut claim = Claim::default();
        assert!(!claim.held(t0));
        claim.set(true, Duration::from_secs(60), t0);
        assert!(claim.held(t0 + Duration::from_secs(59)));
        assert!(!claim.held(t0 + Duration::from_secs(61))); // the shell went away: the stock keyboard again
        claim.set(true, Duration::from_secs(60), t0 + Duration::from_secs(50));
        assert!(claim.held(t0 + Duration::from_secs(100)));
        claim.set(false, Duration::from_secs(60), t0 + Duration::from_secs(101));
        assert!(!claim.held(t0 + Duration::from_secs(102)));
    }
}
