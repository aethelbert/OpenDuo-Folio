// SPDX-License-Identifier: GPL-3.0-or-later
//! The parts the profile ([`crate::chain`]) is made of. Nothing here allocates once it is made:
//! it runs in PipeWire's realtime thread.

use std::f64::consts::PI;

/// Decibels to a factor.
pub fn gain(db: f64) -> f64 {
    10f64.powf(db / 20.0)
}

/// A factor to decibels (silence: -200).
pub fn db(gain: f64) -> f64 {
    20.0 * gain.max(1e-10).log10()
}

/// The share a one-pole follower goes per sample to get 63 % there in `ms`.
pub fn pace(ms: f64, rate: f64) -> f64 {
    1.0 - (-1.0 / (ms * 0.001 * rate)).exp()
}

/// A second-order section (the Audio EQ Cookbook's shapes), transposed direct form II.
#[derive(Debug, Clone, Copy, Default)]
pub struct Biquad {
    b: [f64; 3],
    a: [f64; 2],
    z: [f64; 2],
}

impl Biquad {
    fn new(b: [f64; 3], a: [f64; 3]) -> Self {
        Biquad { b: b.map(|v| v / a[0]), a: [a[1] / a[0], a[2] / a[0]], z: [0.0; 2] }
    }

    /// `(cos w, alpha)` at `hz`, which is kept well inside what `rate` can carry.
    fn at(hz: f64, q: f64, rate: f64) -> (f64, f64) {
        let w = 2.0 * PI * hz.min(rate * 0.45) / rate;
        (w.cos(), w.sin() / (2.0 * q))
    }

    pub fn lowpass(hz: f64, q: f64, rate: f64) -> Self {
        let (c, al) = Self::at(hz, q, rate);
        Self::new([(1.0 - c) / 2.0, 1.0 - c, (1.0 - c) / 2.0], [1.0 + al, -2.0 * c, 1.0 - al])
    }

    pub fn highpass(hz: f64, q: f64, rate: f64) -> Self {
        let (c, al) = Self::at(hz, q, rate);
        Self::new([(1.0 + c) / 2.0, -(1.0 + c), (1.0 + c) / 2.0], [1.0 + al, -2.0 * c, 1.0 - al])
    }

    pub fn allpass(hz: f64, q: f64, rate: f64) -> Self {
        let (c, al) = Self::at(hz, q, rate);
        Self::new([1.0 - al, -2.0 * c, 1.0 + al], [1.0 + al, -2.0 * c, 1.0 - al])
    }

    /// A bell of `db` at `hz`.
    pub fn bell(hz: f64, q: f64, db: f64, rate: f64) -> Self {
        let (c, al) = Self::at(hz, q, rate);
        let a = gain(db / 2.0);
        Self::new([1.0 + al * a, -2.0 * c, 1.0 - al * a], [1.0 + al / a, -2.0 * c, 1.0 - al / a])
    }

    /// Everything from about `hz` up, `db` louder.
    pub fn highshelf(hz: f64, q: f64, db: f64, rate: f64) -> Self {
        let (c, al) = Self::at(hz, q, rate);
        let a = gain(db / 2.0);
        let s = 2.0 * a.sqrt() * al;
        Self::new(
            [
                a * ((a + 1.0) + (a - 1.0) * c + s),
                -2.0 * a * ((a - 1.0) + (a + 1.0) * c),
                a * ((a + 1.0) + (a - 1.0) * c - s),
            ],
            [(a + 1.0) - (a - 1.0) * c + s, 2.0 * ((a - 1.0) - (a + 1.0) * c), (a + 1.0) - (a - 1.0) * c - s],
        )
    }

    pub fn run(&mut self, x: f64) -> f64 {
        let y = self.b[0] * x + self.z[0];
        self.z[0] = self.b[1] * x - self.a[0] * y + self.z[1];
        self.z[1] = self.b[2] * x - self.a[1] * y;
        y
    }

    /// Forget what faded below hearing: such tiny numbers are slow to count with.
    pub fn settle(&mut self) {
        for z in &mut self.z {
            if z.abs() < 1e-15 {
                *z = 0.0;
            }
        }
    }
}

/// Two second-order sections in a row: a fourth-order filter.
#[derive(Debug, Clone, Copy, Default)]
pub struct Steep(Biquad, Biquad);

impl Steep {
    /// Butterworth: flat up to its corner.
    pub fn highpass(hz: f64, rate: f64) -> Self {
        Steep(Biquad::highpass(hz, 0.5412, rate), Biquad::highpass(hz, 1.3066, rate))
    }

    /// Linkwitz-Riley: the two halves add up to the whole again (in an all-pass's phase).
    pub fn split(hz: f64, rate: f64) -> (Self, Self) {
        let q = std::f64::consts::FRAC_1_SQRT_2;
        let (low, high) = (Biquad::lowpass(hz, q, rate), Biquad::highpass(hz, q, rate));
        (Steep(low, low), Steep(high, high))
    }

    pub fn run(&mut self, x: f64) -> f64 {
        self.1.run(self.0.run(x))
    }

    pub fn settle(&mut self) {
        self.0.settle();
        self.1.settle();
    }
}

/// One band's compressor: what is loud in it is held back, what is quiet comes up by `makeup`.
#[derive(Debug, Clone, Copy)]
pub struct Compressor {
    threshold: f64,
    slope: f64,
    makeup: f64,
    attack: f64,
    release: f64,
    envelope: f64,
    gain: f64,
    step: f64,
    count: u32,
}

/// The gain is worked out every so many samples, and goes there in a straight line.
const EVERY: u32 = 16;
/// The bend around the threshold is this wide (dB).
const KNEE: f64 = 8.0;

impl Compressor {
    /// Above `threshold` dB only 1/`ratio` of a rise gets through; `attack` and `release` in ms.
    pub fn new(threshold: f64, ratio: f64, makeup: f64, attack: f64, release: f64, rate: f64) -> Self {
        Compressor {
            threshold,
            slope: 1.0 - 1.0 / ratio,
            makeup,
            attack: pace(attack, rate),
            release: pace(release, rate),
            envelope: 0.0,
            gain: gain(makeup),
            step: 0.0,
            count: 0,
        }
    }

    /// What a steady level of `level` dB is changed by (dB).
    pub fn curve(&self, level: f64) -> f64 {
        let over = level - self.threshold;
        let held = if over <= -KNEE / 2.0 {
            0.0
        } else if over < KNEE / 2.0 {
            (over + KNEE / 2.0).powi(2) / (2.0 * KNEE)
        } else {
            over
        };
        self.makeup - self.slope * held
    }

    /// The factor for a sample as loud as `level` (the louder side's: both get the same, so the
    /// picture between the speakers stays where it is).
    pub fn run(&mut self, level: f64) -> f64 {
        let pace = if level > self.envelope { self.attack } else { self.release };
        self.envelope += (level - self.envelope) * pace;
        if self.count == 0 {
            self.count = EVERY;
            self.step = (gain(self.curve(db(self.envelope))) - self.gain) / f64::from(EVERY);
        }
        self.count -= 1;
        self.gain += self.step;
        self.gain
    }
}

/// Never louder than its ceiling. It knows what comes a few milliseconds ahead and turns down in
/// time, without a step.
///
/// Every sample says which gain it needs; the smallest of the last `n` is held, then averaged
/// over `n`. All the averaged ones have seen the sample that leaves the delay now, so the average
/// is never more than that sample needs.
#[derive(Debug, Clone)]
pub struct Limiter {
    ceiling: f64,
    release: f64,
    held: f64,
    /// The sound on its way.
    delay: Vec<[f64; 2]>,
    /// The smallest needed gain of the last `n`: (when, gain), smallest first.
    least: Vec<(u64, f64)>,
    first: usize,
    count: usize,
    /// The last `n` held gains, and their sum.
    last: Vec<f64>,
    sum: f64,
    now: u64,
}

impl Limiter {
    /// `ceiling` in dB, `ahead` and `release` in ms.
    pub fn new(ceiling: f64, ahead: f64, release: f64, rate: f64) -> Self {
        let n = ((ahead * 0.001 * rate).round() as usize).max(1);
        Limiter {
            ceiling: gain(ceiling),
            release: pace(release, rate),
            held: 1.0,
            delay: vec![[0.0; 2]; n],
            least: vec![(0, 1.0); n + 1],
            first: 0,
            count: 0,
            last: vec![1.0; n],
            sum: n as f64,
            now: 0,
        }
    }

    pub fn run(&mut self, x: [f64; 2]) -> [f64; 2] {
        let (n, room) = (self.delay.len(), self.least.len());
        let peak = x[0].abs().max(x[1].abs());
        let needs = if peak > self.ceiling { self.ceiling / peak } else { 1.0 };
        // the smallest of the last n: later ones that need less drop out
        while self.count > 0 && self.least[(self.first + self.count - 1) % room].1 >= needs {
            self.count -= 1;
        }
        self.least[(self.first + self.count) % room] = (self.now, needs);
        self.count += 1;
        while self.least[self.first].0 + n as u64 <= self.now {
            self.first = (self.first + 1) % room;
            self.count -= 1;
        }
        let least = self.least[self.first].1;
        self.held = least.min(self.held + (1.0 - self.held) * self.release);

        let at = (self.now % n as u64) as usize;
        self.sum += self.held - self.last[at];
        self.last[at] = self.held;
        self.delay[at] = x;
        self.now += 1;
        // the oldest one still there: the next to be written over
        let out = self.delay[(self.now % n as u64) as usize];
        let g = self.sum / n as f64;
        // (the sum's rounding is the only thing left to catch here)
        out.map(|v| (v * g).clamp(-self.ceiling, self.ceiling))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f64 = 48000.0;

    /// How loud `f` makes a sine of `hz` (dB against what goes in).
    fn response(hz: f64, mut f: impl FnMut(f64) -> f64) -> f64 {
        let (mut sum, n) = (0.0, 48000);
        for i in 0..2 * n {
            let y = f((2.0 * PI * hz * f64::from(i) / RATE).sin());
            if i >= n {
                sum += y * y;
            }
        }
        db((sum / f64::from(n) * 2.0).sqrt())
    }

    fn near(a: f64, b: f64, by: f64) {
        assert!((a - b).abs() <= by, "{a} is not {b} (within {by})");
    }

    #[test]
    fn a_bell_and_a_shelf_do_what_they_say() {
        let mut bell = Biquad::bell(400.0, 0.8, 5.0, RATE);
        near(response(400.0, |x| bell.run(x)), 5.0, 0.05);
        let mut shelf = Biquad::highshelf(6000.0, 0.7, 3.0, RATE);
        near(response(18000.0, |x| shelf.run(x)), 3.0, 0.2);
        let mut shelf = Biquad::highshelf(6000.0, 0.7, 3.0, RATE);
        near(response(200.0, |x| shelf.run(x)), 0.0, 0.1);
    }

    #[test]
    fn the_steep_highpass_is_flat_above_and_steep_below() {
        let of = |hz| {
            let mut f = Steep::highpass(150.0, RATE);
            response(hz, |x| f.run(x))
        };
        near(of(150.0), -3.0, 0.1);
        near(of(600.0), 0.0, 0.1);
        assert!(of(50.0) < -35.0);
    }

    #[test]
    fn a_split_adds_up_to_the_whole() {
        for hz in [60.0, 300.0, 500.0, 800.0, 5000.0] {
            let (mut low, mut high) = Steep::split(500.0, RATE);
            near(response(hz, |x| low.run(x) + high.run(x)), 0.0, 0.05);
        }
    }

    #[test]
    fn the_compressor_holds_back_what_is_loud_and_lifts_what_is_quiet() {
        let c = Compressor::new(-24.0, 2.0, 6.0, 5.0, 100.0, RATE);
        near(c.curve(-60.0), 6.0, 1e-9);
        near(c.curve(-4.0), 6.0 - 10.0, 1e-9);
        let mut last = f64::MIN;
        for level in -80..=0 {
            let out = f64::from(level) + c.curve(f64::from(level));
            assert!(out > last, "louder in is louder out ({level})");
            last = out;
        }
    }

    /// A noise of its own, the same every time.
    fn noise(seed: &mut u32) -> f64 {
        *seed ^= *seed << 13;
        *seed ^= *seed >> 17;
        *seed ^= *seed << 5;
        f64::from(*seed) / f64::from(u32::MAX) * 2.0 - 1.0
    }

    #[test]
    fn nothing_gets_past_the_limiter_and_it_need_not_cut() {
        let mut l = Limiter::new(-1.0, 4.0, 80.0, RATE);
        let (ceiling, mut seed) = (gain(-1.0), 7);
        let mut sent = std::collections::VecDeque::from(vec![[0.0; 2]; 191]);
        for i in 0..200_000 {
            // bursts, single clicks, quiet stretches
            let loud = if i % 9000 < 3000 { 5.0 } else { 0.05 };
            let click = if i % 7001 == 0 { 20.0 } else { 0.0 };
            let x = [noise(&mut seed) * loud + click, noise(&mut seed) * loud * 0.5];
            sent.push_back(x);
            let y = l.run(x);
            assert!(y[0].abs() <= ceiling && y[1].abs() <= ceiling, "at {i}: {y:?}");
            // the gain alone does it: both sides get the same one, and it is a smooth one
            let was = sent.pop_front().unwrap_or_default();
            if was[0].abs() > 1e-3 && was[1].abs() > 1e-3 {
                near(y[0] / was[0], y[1] / was[1], 1e-9);
            }
        }
    }

    #[test]
    fn what_is_quiet_passes_the_limiter_as_it_is() {
        let mut l = Limiter::new(-1.0, 4.0, 80.0, RATE);
        near(response(440.0, |x| l.run([x * 0.5, 0.0])[0]), db(0.5), 1e-6);
    }
}
