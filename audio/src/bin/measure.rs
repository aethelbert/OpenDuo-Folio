// SPDX-License-Identifier: GPL-3.0-or-later
//! How the speakers sound, in numbers (README.md, "Measuring"). Raw sound in and out, so
//! `aplay`, `arecord` and `ffmpeg` do the rest:
//!
//!   speaker-measure sweep DB   a sine rising from 80 Hz to 18 kHz on the left side, then on the
//!                              right (16 bit, 48 kHz, stereo)
//!   speaker-measure response   reads a recording of that (same format) and prints each third of
//!                              an octave's level on either side, against what was played.
//!                              Other sounds in the room hardly count, and the recording itself
//!                              goes nowhere.
//!   speaker-measure through    the profile, from stdin to stdout (32 bit float, 48 kHz, stereo)

use std::f64::consts::PI;
use std::io::{Read, Write};

use duo2_speakers::chain::{Controls, Profile};
use duo2_speakers::dsp::{db, gain};

const RATE: f64 = 48000.0;
/// Where the sweeps start, how long they are, and when all is over (seconds).
const STARTS: [f64; 2] = [0.5, 3.5];
const LONG: f64 = 2.5;
const ALL: f64 = 6.5;
const FROM: f64 = 80.0;
const TO: f64 = 18000.0;
/// The transform's length: the recording, with room after it.
const N: usize = 1 << 19;
/// What of the answer counts (ms around its peak): the speaker, not the room.
const BEFORE: f64 = 3.0;
const AFTER: f64 = 30.0;

type Complex = (f64, f64);

fn times(a: Complex, b: Complex) -> Complex {
    (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0)
}

/// The Fourier transform in place (a power of two long); `sign` 1 goes back, unscaled.
fn transform(x: &mut [Complex], sign: f64) {
    let n = x.len();
    let bits = n.trailing_zeros();
    for i in 0..n {
        let j = i.reverse_bits() >> (usize::BITS - bits);
        if i < j {
            x.swap(i, j);
        }
    }
    let mut size = 2;
    while size <= n {
        let w: Vec<Complex> = (0..size / 2)
            .map(|k| {
                let a = sign * 2.0 * PI * k as f64 / size as f64;
                (a.cos(), a.sin())
            })
            .collect();
        for block in x.chunks_mut(size) {
            let (low, high) = block.split_at_mut(size / 2);
            for ((a, b), w) in low.iter_mut().zip(high).zip(&w) {
                let t = times(*b, *w);
                (*a, *b) = ((a.0 + t.0, a.1 + t.1), (a.0 - t.0, a.1 - t.1));
            }
        }
        size *= 2;
    }
}

/// The sweep of one side, at full scale.
fn sweep(side: usize) -> Vec<f64> {
    let (start, octaves) = (STARTS[side], (TO / FROM).ln());
    (0..(ALL * RATE) as usize)
        .map(|i| {
            let t = i as f64 / RATE - start;
            if !(0.0..LONG).contains(&t) {
                return 0.0;
            }
            // its ends are faded: no click
            let fade = (t / 0.05).min((LONG - t) / 0.02).min(1.0);
            fade * (2.0 * PI * FROM * LONG / octaves * ((t / LONG * octaves).exp() - 1.0)).sin()
        })
        .collect()
}

fn spectrum(sound: impl Iterator<Item = f64>) -> Vec<Complex> {
    let mut x: Vec<Complex> = sound.map(|v| (v, 0.0)).collect();
    x.resize(N, (0.0, 0.0));
    transform(&mut x, -1.0);
    x
}

/// What the way from the sweep to the microphone does: its spectrum, and the same for a moment in
/// which nothing of the sweep is left (how sure the first is).
fn answer(heard: &[Complex], sent: &[Complex]) -> (Vec<Complex>, Vec<Complex>) {
    let most = sent.iter().map(|s| s.0 * s.0 + s.1 * s.1).fold(0.0, f64::max);
    let mut x: Vec<Complex> = heard
        .iter()
        .zip(sent)
        .map(|(h, s)| {
            let power = (s.0 * s.0 + s.1 * s.1 + most * 1e-5) * N as f64;
            let v = times(*h, (s.0, -s.1));
            (v.0 / power, v.1 / power)
        })
        .collect();
    transform(&mut x, 1.0);
    // within a second: the sound's way through the system
    let second = RATE as usize;
    let peak = (0..second).max_by(|a, b| x[*a].0.abs().total_cmp(&x[*b].0.abs())).unwrap_or(0);
    let part = |at: usize| {
        let (before, after) = ((BEFORE * RATE / 1000.0) as usize, (AFTER * RATE / 1000.0) as usize);
        let mut y = vec![(0.0, 0.0); N];
        for i in 0..before + after {
            let away = if i < before {
                (before - i) as f64 / before as f64
            } else {
                (i - before) as f64 / after as f64
            };
            y[i] = (x[(at + N + i - before) % N].0 * (0.5 + 0.5 * (PI * away).cos()), 0.0);
        }
        transform(&mut y, -1.0);
        y
    };
    (part(peak), part(peak + second * 3 / 4))
}

/// The level (dB) of a third of an octave around `hz`.
fn band(spectrum: &[Complex], hz: f64) -> f64 {
    let at = |f: f64| (f / RATE * N as f64) as usize;
    let (from, to) = (at(hz / 2f64.powf(1.0 / 6.0)), at(hz * 2f64.powf(1.0 / 6.0)));
    let sum: f64 = spectrum[from..to].iter().map(|s| s.0 * s.0 + s.1 * s.1).sum();
    db((sum / (to - from) as f64).sqrt())
}

fn response(heard: &[[f64; 2]]) {
    let heard = [0, 1].map(|m| spectrum(heard.iter().map(|s| s[m])));
    let sides = [0, 1].map(|side| {
        let sent = spectrum(sweep(side).into_iter());
        [0, 1].map(|m| answer(&heard[m], &sent))
    });
    println!("{:>6}  {:>13}  {:>13}   microphone 1 and 2", "Hz", "left", "right");
    for n in -10..=12 {
        let hz = 1000.0 * 2f64.powf(f64::from(n) / 3.0);
        let of = |side: usize, m: usize| {
            let (there, else_) = &sides[side][m];
            let (there, rest) = (band(there, hz), band(else_, hz));
            format!("{there:.1}{}", if there > rest + 10.0 { " " } else { "?" })
        };
        println!("{hz:>6.0}  {:>6} {:>6}  {:>6} {:>6}", of(0, 0), of(0, 1), of(1, 0), of(1, 1));
    }
}

fn main() -> std::io::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut out = std::io::stdout().lock();
    let read = || -> std::io::Result<Vec<u8>> {
        let mut bytes = Vec::new();
        std::io::stdin().lock().read_to_end(&mut bytes)?;
        Ok(bytes)
    };
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["sweep", level] if level.parse::<f64>().is_ok_and(|l| l <= 0.0) => {
            let level = gain(level.parse().unwrap_or(-40.0));
            let bytes: Vec<u8> = sweep(0)
                .into_iter()
                .zip(sweep(1))
                .flat_map(|(l, r)| [l, r])
                .flat_map(|v| ((v * level * 32767.0) as i16).to_le_bytes())
                .collect();
            out.write_all(&bytes)
        }
        ["response"] => {
            let sample = |b: &[u8]| f64::from(i16::from_le_bytes([b[0], b[1]])) / 32768.0;
            let heard: Vec<[f64; 2]> =
                read()?.as_chunks::<4>().0.iter().map(|b| [sample(&b[..2]), sample(&b[2..])]).collect();
            response(&heard);
            Ok(())
        }
        ["through"] => {
            let bytes = read()?;
            let sample = |b: &[u8]| f32::from_le_bytes([b[0], b[1], b[2], b[3]]);
            let sound: Vec<[f32; 2]> =
                bytes.as_chunks::<8>().0.iter().map(|b| [sample(&b[..4]), sample(&b[4..])]).collect();
            let mut played = Vec::with_capacity(bytes.len());
            Profile::new(RATE).play(
                sound.len(),
                Controls::default(),
                |i| sound[i],
                |_, y| played.extend(y.iter().flat_map(|v| v.to_le_bytes())),
            );
            out.write_all(&played)
        }
        _ => {
            eprintln!("speaker-measure sweep DB | response | through");
            std::process::exit(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The sweep as a microphone hears it: 37 ms late, through a filter, in a noisy room.
    #[test]
    fn the_room_does_not_count() {
        let mut filter = duo2_speakers::dsp::Biquad::bell(1000.0, 2.0, 12.0, RATE);
        let (late, mut seed) = (1776, 5u32);
        let sent = sweep(0);
        let heard: Vec<f64> = (0..sent.len() + late)
            .map(|i| {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let room = (f64::from(seed >> 8) / f64::from(1 << 24) - 0.5) * 0.1;
                let x = if i >= late { sent[i - late] } else { 0.0 };
                filter.run(x) * 0.1 + room
            })
            .collect();
        let (there, rest) = answer(&spectrum(heard.into_iter()), &spectrum(sent.into_iter()));
        for (hz, level) in [(200.0, -20.0), (1000.0, -8.4), (6000.0, -20.0)] {
            let got = band(&there, hz);
            assert!((got - level).abs() < 0.8, "{hz} Hz: {got}");
            assert!(band(&rest, hz) < got - 20.0);
        }
    }
}
