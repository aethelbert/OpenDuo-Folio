// SPDX-License-Identifier: GPL-3.0-or-later
//! The profile: what happens to the sound between an app and the Surface Duo 2's two speakers.
//!
//! They are a phone's: membranes the size of a fingernail, and amplifiers without the stock
//! system's protection, which Linux therefore only lets have a small part of what they could give
//! (docs/hardware/audio.md). Measured on a phone (2026-12-14, `speaker-measure`): even from 800 Hz
//! to 3 kHz, 8 dB too much from 4 to 5 kHz, and below 800 Hz hardly there: 11 dB less at 500 Hz, 21
//! at 315, nothing one could hear at 200. So the sound is prepared for them:
//!
//! 1. **The bass one cannot hear is told by its overtones.** The ear takes 240, 320 and 400 Hz
//!    together for an 80 Hz tone, and those the speakers can play ([`Overtones`]).
//! 2. **What they cannot play is taken away** (a steep high-pass): it would only move the
//!    membrane and use up the room for the rest.
//! 3. **The tone** is evened out: warmth, less of the hard 4 to 5 kHz, a little air.
//! 4. **Three bands are each kept together** ([`Compressor`]), so quiet things are heard and one
//!    loud band does not push the others down.
//! 5. **What lasts is held under the ceiling, the tips of short hits are rounded off**
//!    ([`rounded`]): one hit must not turn everything else down.
//! 6. **A limiter** ([`Limiter`]) with its ceiling just below full scale: whatever comes in, no
//!    more than that goes out.

use crate::dsp::{gain, pace, Biquad, Compressor, Limiter, Steep};

/// What can be set while it plays.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Controls {
    /// How hard the limiter is driven (dB): louder, at some cost in life.
    pub drive: f64,
    /// How much of the bass's overtones is added (1: as tuned, 0: none).
    pub bass: f64,
}

impl Default for Controls {
    fn default() -> Self {
        Controls { drive: 9.0, bass: 1.0 }
    }
}

impl Controls {
    /// The most that can be asked for.
    pub const MOST: Controls = Controls { drive: 12.0, bass: 2.0 };

    fn kept(self) -> Self {
        let within = |v: f64, most: f64| if v.is_finite() { v.clamp(0.0, most) } else { 0.0 };
        Controls { drive: within(self.drive, Self::MOST.drive), bass: within(self.bass, Self::MOST.bass) }
    }
}

/// Below this the speakers give nothing worth the movement.
const FLOOR: f64 = 210.0;
/// The bass that is told by its overtones: from here ...
const BASS_FROM: f64 = 45.0;
/// ... to here.
const BASS_TO: f64 = 220.0;
/// How much of each overtone, from the second to the fifth.
const OVERTONES: [f64; 4] = [0.3, 0.5, 0.45, 0.25];
/// Where the bands meet.
const BANDS: (f64, f64) = (650.0, 3500.0);
/// The limiter's ceiling (dBFS).
pub const CEILING: f64 = -0.3;
/// How far ahead it looks (ms): the profile's whole delay.
pub const AHEAD: f64 = 4.0;

/// The overtones of the low bass. Its sine, made one high (by its own envelope), goes through
/// Chebyshev's polynomials: of a sine each makes exactly one overtone, and as loud as the bass
/// was, so a soft bass stays a soft one.
struct Overtones {
    /// (twice: what the speakers play themselves must not get overtones)
    low: [Steep; 2],
    from: Biquad,
    envelope: f64,
    attack: f64,
    release: f64,
    /// What is left: no direct current, nothing the bass note itself would add, no buzz.
    above: Steep,
    below: Biquad,
}

impl Overtones {
    fn new(rate: f64) -> Self {
        Overtones {
            low: [Steep::split(BASS_TO, rate).0; 2],
            from: Biquad::highpass(BASS_FROM, 0.7, rate),
            envelope: 0.0,
            attack: pace(2.0, rate),
            release: pace(60.0, rate),
            above: Steep::highpass(FLOOR * 0.9, rate),
            below: Biquad::lowpass(1000.0, 0.7, rate),
        }
    }

    fn run(&mut self, x: f64) -> f64 {
        let bass = self.low.iter_mut().fold(self.from.run(x), |x, f| f.run(x));
        let level = bass.abs();
        let pace = if level > self.envelope { self.attack } else { self.release };
        self.envelope += (level - self.envelope) * pace;
        let y = if self.envelope > 1e-5 {
            let s = (bass / self.envelope).clamp(-1.0, 1.0);
            let (s2, e) = (s * s, self.envelope);
            let second = 2.0 * s2 - 1.0;
            let third = s * (4.0 * s2 - 3.0);
            let fourth = 8.0 * s2 * s2 - 8.0 * s2 + 1.0;
            let fifth = s * (16.0 * s2 * s2 - 20.0 * s2 + 5.0);
            let [a, b, c, d] = OVERTONES;
            e * (a * second + b * third + c * fourth + d * fifth)
        } else {
            0.0
        };
        self.below.run(self.above.run(y))
    }

    fn settle(&mut self) {
        self.low.iter_mut().for_each(Steep::settle);
        self.from.settle();
        self.above.settle();
        self.below.settle();
    }
}

/// One side's filters.
struct Side {
    floor: Steep,
    tone: [Biquad; 3],
    low: (Steep, Steep),
    high: (Steep, Steep),
    /// The low band's phase, turned as the upper split turns the others'.
    turn: Biquad,
}

impl Side {
    fn new(rate: f64) -> Self {
        Side {
            floor: Steep::highpass(FLOOR, rate),
            tone: [
                Biquad::bell(480.0, 0.7, 7.0, rate),
                Biquad::bell(4500.0, 0.9, -4.5, rate),
                Biquad::highshelf(9000.0, 0.7, 2.5, rate),
            ],
            low: Steep::split(BANDS.0, rate),
            high: Steep::split(BANDS.1, rate),
            turn: Biquad::allpass(BANDS.1, std::f64::consts::FRAC_1_SQRT_2, rate),
        }
    }

    fn bands(&mut self, x: f64) -> [f64; 3] {
        let x = self.tone.iter_mut().fold(self.floor.run(x), |x, f| f.run(x));
        let (low, rest) = (self.low.0.run(x), self.low.1.run(x));
        [self.turn.run(low), self.high.0.run(rest), self.high.1.run(rest)]
    }

    fn settle(&mut self) {
        self.floor.settle();
        self.tone.iter_mut().for_each(Biquad::settle);
        for f in [&mut self.low.0, &mut self.low.1, &mut self.high.0, &mut self.high.1] {
            f.settle();
        }
        self.turn.settle();
    }
}

/// The most that is left above the ceiling for the limiter to turn down (dB).
const TIPS: f64 = 4.0;

/// The tips of short hits, rounded off: the limiter would turn everything down for them.
fn rounded(x: f64) -> f64 {
    let (top, most) = (gain(CEILING), gain(CEILING + TIPS));
    let over = x.abs() - top;
    if over <= 0.0 {
        return x;
    }
    (top + (most - top) * (over / (most - top)).tanh()).copysign(x)
}

/// The whole of it, both sides.
pub struct Profile {
    overtones: Overtones,
    sides: [Side; 2],
    bands: [Compressor; 3],
    /// Holds what lasts under the ceiling, so that only the tips of hits are left to be rounded.
    level: Compressor,
    limiter: Limiter,
    /// What is set, gone to slowly: a step would be heard.
    drive: f64,
    bass: f64,
    ease: f64,
}

impl Profile {
    pub fn new(rate: f64) -> Self {
        // a rate nobody plays at is not divided by
        let rate = if rate.is_finite() { rate.clamp(8000.0, 384_000.0) } else { 48000.0 };
        let set = Controls::default();
        Profile {
            overtones: Overtones::new(rate),
            sides: [Side::new(rate), Side::new(rate)],
            bands: [
                Compressor::new(-34.0, 2.6, 13.0, 10.0, 160.0, rate),
                Compressor::new(-34.0, 2.3, 11.0, 5.0, 110.0, rate),
                Compressor::new(-38.0, 2.2, 11.0, 2.0, 70.0, rate),
            ],
            level: Compressor::new(CEILING - 2.0, 20.0, 0.0, 4.0, 70.0, rate),
            limiter: Limiter::new(CEILING, AHEAD, 60.0, rate),
            drive: gain(set.drive),
            bass: set.bass,
            ease: pace(30.0, rate),
        }
    }

    /// One sample of either side.
    pub fn run(&mut self, x: [f64; 2], set: Controls) -> [f64; 2] {
        // (an app's broken number must not stay in the filters for good)
        let x = x.map(|v| if v.is_finite() { v.clamp(-8.0, 8.0) } else { 0.0 });
        self.bass += (set.bass - self.bass) * self.ease;
        self.drive += (set.drive - self.drive) * self.ease;
        let bass = self.overtones.run((x[0] + x[1]) * 0.5) * self.bass;
        let [l, r] = &mut self.sides;
        let (l, r) = (l.bands(x[0] + bass), r.bands(x[1] + bass));
        let mut out = [0.0; 2];
        for (n, band) in self.bands.iter_mut().enumerate() {
            let g = band.run(l[n].abs().max(r[n].abs()));
            out[0] += l[n] * g;
            out[1] += r[n] * g;
        }
        let out = out.map(|v| v * self.drive);
        let g = self.level.run(out[0].abs().max(out[1].abs()));
        self.limiter.run(out.map(|v| rounded(v * g)))
    }

    /// Whole stretches, as PipeWire asks for them. `get` and `put` are the sound's way in and out
    /// (a sample of both sides is taken before it is written: they may be the same memory).
    pub fn play(
        &mut self,
        count: usize,
        set: Controls,
        get: impl Fn(usize) -> [f32; 2],
        mut put: impl FnMut(usize, [f32; 2]),
    ) {
        let set = set.kept();
        let set = Controls { drive: gain(set.drive), ..set };
        for i in 0..count {
            put(i, self.run(get(i).map(f64::from), set).map(|v| v as f32));
        }
        self.overtones.settle();
        self.sides.iter_mut().for_each(Side::settle);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dsp::db;
    use std::f64::consts::PI;

    const RATE: f64 = 48000.0;

    /// Two seconds of `f` through the profile; the second one comes back.
    fn through(set: Controls, f: impl Fn(f64) -> [f64; 2]) -> Vec<[f64; 2]> {
        let mut p = Profile::new(RATE);
        let n = RATE as usize;
        let input: Vec<[f32; 2]> = (0..2 * n).map(|i| f(i as f64 / RATE).map(|v| v as f32)).collect();
        let mut out = vec![[0.0; 2]; 2 * n];
        for start in (0..2 * n).step_by(1024) {
            let count = 1024.min(2 * n - start);
            p.play(count, set, |i| input[start + i], |i, y| out[start + i] = y.map(f64::from));
        }
        out.split_off(n)
    }

    fn sine(hz: f64, level: f64) -> impl Fn(f64) -> [f64; 2] {
        move |t| [(2.0 * PI * hz * t).sin() * gain(level); 2]
    }

    /// How loud the tone `hz` is in the left side (dBFS of a sine).
    fn tone(sound: &[[f64; 2]], hz: f64) -> f64 {
        let (mut re, mut im) = (0.0, 0.0);
        for (i, s) in sound.iter().enumerate() {
            let w = 2.0 * PI * hz * i as f64 / RATE;
            re += s[0] * w.cos();
            im += s[0] * w.sin();
        }
        db(2.0 * re.hypot(im) / sound.len() as f64)
    }

    #[test]
    fn whatever_comes_in_no_more_than_the_ceiling_goes_out() {
        let most = Controls::MOST;
        let top = gain(CEILING) + 1e-6;
        for level in [-20.0, 0.0, 30.0] {
            for hz in [30.0, 90.0, 400.0, 3000.0, 15000.0] {
                for s in through(most, sine(hz, level)) {
                    assert!(s[0].abs() <= top && s[1].abs() <= top, "{hz} Hz at {level}: {s:?}");
                }
            }
        }
    }

    #[test]
    fn silence_stays_silent() {
        assert!(through(Controls::default(), |_| [0.0; 2]).iter().all(|s| *s == [0.0; 2]));
    }

    #[test]
    fn a_broken_number_is_not_kept() {
        let mut p = Profile::new(RATE);
        let set = Controls { drive: f64::NAN, bass: f64::INFINITY };
        p.play(4, set, |i| [[f32::NAN, f32::INFINITY, f32::MAX, -f32::MAX][i]; 2], |_, _| ());
        let mut last = [0.0; 2];
        p.play(48000, Controls::default(), |_| [0.0; 2], |_, y| last = y);
        assert_eq!(last, [0.0; 2]);
    }

    #[test]
    fn a_low_bass_is_told_by_its_overtones() {
        let without = through(Controls { bass: 0.0, ..Controls::default() }, sine(80.0, -12.0));
        let with = through(Controls::default(), sine(80.0, -12.0));
        for hz in [240.0, 320.0, 400.0] {
            let (a, b) = (tone(&without, hz), tone(&with, hz));
            assert!(b > a + 20.0 && b > -40.0, "{hz} Hz: {a} without, {b} with");
        }
        // the note itself is spared them
        assert!(tone(&with, 80.0) < -24.0, "{}", tone(&with, 80.0));
    }

    #[test]
    fn a_quiet_voice_comes_up_and_a_loud_one_is_not_torn() {
        let quiet = through(Controls::default(), sine(700.0, -40.0));
        assert!(tone(&quiet, 700.0) > -34.0, "{}", tone(&quiet, 700.0));
        let loud = through(Controls::default(), sine(700.0, -3.0));
        let (main, third) = (tone(&loud, 700.0), tone(&loud, 2100.0));
        assert!(main > -6.0 && third < main - 45.0, "{main}, its third {third}");
    }

    /// All that is in the sound besides the tones `hz` (dB against them).
    fn besides(sound: &[[f64; 2]], hz: &[f64]) -> f64 {
        let all = sound.iter().map(|s| s[0] * s[0]).sum::<f64>() / sound.len() as f64;
        let tones = hz.iter().map(|hz| gain(tone(sound, *hz)).powi(2) / 2.0).sum::<f64>();
        db(((all - tones).max(0.0) / tones).sqrt())
    }

    #[test]
    fn only_the_bass_gets_overtones() {
        // (330 Hz the speakers play themselves; soft, so that nothing else bends it)
        let soft = through(Controls { drive: 0.0, ..Controls::default() }, sine(330.0, -30.0));
        assert!(besides(&soft, &[330.0]) < -30.0, "{}", besides(&soft, &[330.0]));
    }

    #[test]
    fn music_comes_out_dense_and_loud() {
        // chords of its own, with a hit every quarter of a second
        let music = |t: f64| {
            let chord: f64 = [220.0, 440.0, 660.0, 1320.0, 2500.0, 5000.0]
                .iter()
                .map(|hz| (2.0 * PI * hz * t).sin())
                .sum();
            let since = t % 0.25;
            [chord * 0.05 + (2.0 * PI * 400.0 * since).sin() * (-since * 60.0).exp() * 0.5; 2]
        };
        let level = |s: &[[f64; 2]]| db((s.iter().map(|s| s[0] * s[0]).sum::<f64>() / s.len() as f64).sqrt());
        let out = through(Controls::default(), music);
        let top = db(out.iter().fold(0.0, |m: f64, s| m.max(s[0].abs())));
        assert!(level(&out) > -11.0 && top - level(&out) < 10.5, "{} dB, its top {top}", level(&out));
    }

    #[test]
    fn rounding_leaves_alone_what_is_under_the_ceiling() {
        let top = gain(CEILING);
        for x in [0.0, 0.3, -0.5, top, -top] {
            assert_eq!(rounded(x), x);
        }
        let mut last = top;
        for n in 1..200 {
            let y = rounded(top + f64::from(n) * 0.05);
            assert!(
                y >= last && y <= gain(CEILING + TIPS) && y == -rounded(-top - f64::from(n) * 0.05),
                "{n}: {y}"
            );
            last = y;
        }
    }

    #[test]
    fn left_stays_left() {
        let one = through(Controls::default(), |t| [(2.0 * PI * 1500.0 * t).sin() * 0.3, 0.0]);
        let (l, r) = one.iter().fold((0.0f64, 0.0f64), |m, s| (m.0.max(s[0].abs()), m.1.max(s[1].abs())));
        assert!(r < l * 0.001, "{l} left, {r} right");
    }

    #[test]
    fn other_rates_play_too() {
        for rate in [0.0, 8000.0, 44100.0, 96000.0, f64::NAN] {
            let mut p = Profile::new(rate);
            let mut top = 0.0f32;
            let f = |i: usize| [(i as f32 * 0.07).sin() * 0.9; 2];
            p.play(20000, Controls::default(), f, |_, y| top = top.max(y[0].abs()));
            assert!(top.is_finite() && top > 0.1 && f64::from(top) <= gain(CEILING) + 1e-6, "{rate}: {top}");
        }
    }
}
