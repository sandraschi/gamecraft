//! Procedural sound: every effect is computed from formulas, so the repo carries no
//! audio files and the same build always sounds the same.
//!
//! Effects are mono `f32` buffers at [`SAMPLE_RATE`]; [`wav_bytes`] wraps one in a
//! 16-bit PCM WAV that Bevy's WAV decoder plays. The module has no Bevy dependency, so
//! `cargo test` checks the waveforms (non-silent, never clipping, bit-identical on every
//! run, the ambient bed loops without a click) on a machine with no sound card.

#![allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]

use std::f32::consts::{PI, TAU};

/// Samples per second of every effect.
pub const SAMPLE_RATE: u32 = 22_050;

/// Hand-rolled xorshift noise in `[-1, 1)`, so no random crate is needed.
struct Noise(u32);

impl Noise {
    fn new(seed: u32) -> Self {
        Self(seed | 1)
    }

    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 as f32 / u32::MAX as f32) * 2.0 - 1.0
    }
}

fn samples_for(seconds: f32) -> usize {
    (seconds * SAMPLE_RATE as f32) as usize
}

/// One-pole low-pass step: `coeff` near 0 is dark, near 1 is bright.
fn smooth(prev: f32, input: f32, coeff: f32) -> f32 {
    prev + coeff * (input - prev)
}

/// Scale so the loudest sample sits at `peak`.
fn normalise(samples: &mut [f32], peak: f32) {
    let loudest = samples.iter().fold(0.0_f32, |m, s| m.max(s.abs()));
    if loudest > 0.0 {
        let gain = peak / loudest;
        for s in samples {
            *s *= gain;
        }
    }
}

/// Wrap mono samples as a 16-bit PCM WAV file.
#[must_use]
pub fn wav_bytes(samples: &[f32]) -> Vec<u8> {
    let data_len = u32::try_from(samples.len() * 2).unwrap_or(u32::MAX);
    let mut out = Vec::with_capacity(44 + samples.len() * 2);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16_u32.to_le_bytes());
    out.extend_from_slice(&1_u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1_u16.to_le_bytes()); // mono
    out.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    out.extend_from_slice(&(SAMPLE_RATE * 2).to_le_bytes());
    out.extend_from_slice(&2_u16.to_le_bytes());
    out.extend_from_slice(&16_u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for s in samples {
        let v = (s.clamp(-1.0, 1.0) * 32_767.0) as i16;
        out.extend_from_slice(&v.to_le_bytes());
    }
    out
}

/// Evening wind and wing rustle, 8 s, built to loop: the sines complete whole cycles
/// and the end of the noise is cross-faded into the start.
#[must_use]
pub fn ambient() -> Vec<f32> {
    let seconds = 8.0;
    let fade = samples_for(0.5);
    let len = samples_for(seconds);
    let mut noise = Noise::new(0xA11C_E5ED);
    let mut poles = [0.0_f32; 3];
    let mut body = Vec::with_capacity(len + fade);
    for i in 0..len + fade {
        let t = i as f32 / SAMPLE_RATE as f32;
        let mut breeze = noise.next();
        for pole in &mut poles {
            *pole = smooth(*pole, breeze, 0.04);
            breeze = *pole;
        }
        let wing = 0.6 + 0.4 * (TAU * t * 0.25).sin();
        let gust = 0.7 + 0.3 * (TAU * t * 0.625).sin();
        let bed = breeze * 7.0 * wing * gust;
        let pad = 0.06 * (TAU * 110.0 * t).sin() + 0.04 * (TAU * 165.0 * t).sin();
        body.push(bed + pad);
    }
    let mut looped: Vec<f32> = body[..len].to_vec();
    for i in 0..fade {
        let a = i as f32 / fade as f32;
        looped[i] = body[i] * a + body[len + i] * (1.0 - a);
    }
    normalise(&mut looped, 0.45);
    looped
}

/// A hawk's cry: a falling sweep with a flutter, 0.5 s.
#[must_use]
pub fn screech() -> Vec<f32> {
    let len = samples_for(0.5);
    let mut noise = Noise::new(0x5C4E_EC11);
    let mut phase = 0.0;
    let mut out = Vec::with_capacity(len);
    for i in 0..len {
        let t = i as f32 / SAMPLE_RATE as f32;
        let freq = 2200.0 + 1200.0 * (-5.0 * t).exp() + 60.0 * (TAU * 28.0 * t).sin();
        phase += TAU * freq / SAMPLE_RATE as f32;
        let env = (1.0 - (-t * 300.0).exp()) * (-t * 5.0).exp();
        out.push(env * (0.7 * phase.sin() + 0.25 * (2.0 * phase).sin() + 0.12 * noise.next()));
    }
    normalise(&mut out, 0.7);
    out
}

/// The flare: a rising whoosh of noise with a falling sparkle, 0.9 s.
#[must_use]
pub fn flare() -> Vec<f32> {
    let seconds = 0.9;
    let len = samples_for(seconds);
    let mut noise = Noise::new(0xF1A5_E001);
    let mut low = 0.0;
    let mut phase = 0.0;
    let mut out = Vec::with_capacity(len);
    for i in 0..len {
        let t = i as f32 / SAMPLE_RATE as f32;
        let progress = t / seconds;
        low = smooth(low, noise.next(), 0.02 + 0.5 * progress);
        let env = (PI * progress).sin().powi(2);
        let freq = 1800.0 - 1200.0 * progress;
        phase += TAU * freq / SAMPLE_RATE as f32;
        out.push(env * (low * 2.5 + 0.12 * phase.sin()));
    }
    normalise(&mut out, 0.7);
    out
}

/// A rising four-note chime for a win, 2.2 s.
#[must_use]
pub fn win_chime() -> Vec<f32> {
    let len = samples_for(2.2);
    let notes = [
        (523.25_f32, 0.0_f32),
        (659.25, 0.18),
        (783.99, 0.36),
        (1046.5, 0.54),
    ];
    let mut out = vec![0.0_f32; len];
    for (freq, start) in notes {
        let first = samples_for(start);
        for (k, slot) in out.iter_mut().enumerate().skip(first) {
            let t = (k - first) as f32 / SAMPLE_RATE as f32;
            let env = (1.0 - (-t * 200.0).exp()) * (-t * 3.5).exp();
            *slot += env * ((TAU * freq * t).sin() + 0.3 * (TAU * 2.0 * freq * t).sin());
        }
    }
    normalise(&mut out, 0.75);
    out
}

/// A low falling tone for a loss, 1.4 s.
#[must_use]
pub fn loss_tone() -> Vec<f32> {
    let seconds = 1.4;
    let len = samples_for(seconds);
    let mut phase = 0.0;
    let mut out = Vec::with_capacity(len);
    for i in 0..len {
        let t = i as f32 / SAMPLE_RATE as f32;
        let freq = 196.0 - 49.0 * (t / seconds);
        phase += TAU * freq / SAMPLE_RATE as f32;
        let env = (1.0 - (-t * 40.0).exp()) * (-t * 2.2).exp();
        out.push(env * (phase.sin() + 0.4 * (0.5 * phase).sin()));
    }
    normalise(&mut out, 0.7);
    out
}

/// A short rising blip for one maze step, 70 ms.
#[must_use]
pub fn blip() -> Vec<f32> {
    let len = samples_for(0.07);
    let mut phase = 0.0;
    let mut out = Vec::with_capacity(len);
    for i in 0..len {
        let progress = i as f32 / len as f32;
        phase += TAU * (520.0 + 400.0 * progress) / SAMPLE_RATE as f32;
        out.push((1.0 - progress).powi(2) * phase.sin());
    }
    normalise(&mut out, 0.5);
    out
}

/// A dull thump for walking into a wall, 110 ms.
#[must_use]
pub fn bump() -> Vec<f32> {
    let len = samples_for(0.11);
    let mut phase = 0.0;
    let mut out = Vec::with_capacity(len);
    for i in 0..len {
        let progress = i as f32 / len as f32;
        phase += TAU * (110.0 - 40.0 * progress) / SAMPLE_RATE as f32;
        out.push((1.0 - progress).powi(2) * phase.sin());
    }
    normalise(&mut out, 0.6);
    out
}

/// Add one struck tone to `out`: `partials` are (frequency ratio, loudness, decay per second).
fn strike(out: &mut [f32], start: f32, freq: f32, partials: &[(f32, f32, f32)]) {
    let first = samples_for(start);
    for (k, slot) in out.iter_mut().enumerate().skip(first) {
        let t = (k - first) as f32 / SAMPLE_RATE as f32;
        let attack = 1.0 - (-t * 900.0).exp();
        for (ratio, loud, decay) in partials {
            *slot += attack * loud * (-t * decay).exp() * (TAU * freq * ratio * t).sin();
        }
    }
}

/// A looping bed: `voice` gets the sample index, and the last half second is cross-faded
/// into the first. Steady tones in `voice` must complete whole cycles in `seconds`.
fn bed(seconds: f32, mut voice: impl FnMut(usize) -> f32) -> Vec<f32> {
    let fade = samples_for(0.5);
    let len = samples_for(seconds);
    let body: Vec<f32> = (0..len + fade).map(&mut voice).collect();
    let mut looped = body[..len].to_vec();
    for i in 0..fade {
        let a = i as f32 / fade as f32;
        looped[i] = body[i] * a + body[len + i] * (1.0 - a);
    }
    normalise(&mut looped, 0.45);
    looped
}

/// The tower clock's tick (`high`) or tock: a dry wooden click, 60 ms.
#[must_use]
pub fn tick(high: bool) -> Vec<f32> {
    let mut noise = Noise::new(0x71C4_70C5);
    let mut out = vec![0.0; samples_for(0.06)];
    let freq = if high { 1500.0 } else { 1080.0 };
    strike(&mut out, 0.0, freq, &[(1.0, 1.0, 90.0), (2.7, 0.4, 140.0)]);
    for (i, s) in out.iter_mut().enumerate() {
        *s += 0.5 * noise.next() * (-(i as f32) / 40.0).exp();
    }
    normalise(&mut out, 0.5);
    out
}

/// A clutch lever: a heavy iron clunk and its short ring, 320 ms.
#[must_use]
pub fn clutch() -> Vec<f32> {
    let mut noise = Noise::new(0xC1A7_C400);
    let mut low = 0.0;
    let mut out = vec![0.0; samples_for(0.32)];
    strike(&mut out, 0.0, 95.0, &[(1.0, 1.0, 22.0)]);
    let iron = [(1.0, 0.35, 16.0), (1.52, 0.25, 20.0), (2.43, 0.15, 26.0)];
    strike(&mut out, 0.05, 640.0, &iron);
    for (i, s) in out.iter_mut().enumerate() {
        low = smooth(low, noise.next(), 0.3);
        *s += 0.8 * low * (-(i as f32) / 260.0).exp();
    }
    normalise(&mut out, 0.7);
    out
}

/// The clock unwinding: a ratchet that runs down in pitch and pace, 0.75 s.
#[must_use]
pub fn unwind() -> Vec<f32> {
    let mut out = vec![0.0; samples_for(0.75)];
    let mut at = 0.0;
    for k in 0..9_u8 {
        let k = f32::from(k);
        let click = [(1.0, 1.0, 70.0), (2.3, 0.4, 110.0)];
        strike(&mut out, at, 1250.0 - 95.0 * k, &click);
        at += 0.04 + 0.009 * k;
    }
    normalise(&mut out, 0.6);
    out
}

/// The tower bell for a finished floor: a minor-third church bell in A, 3.2 s.
#[must_use]
pub fn tower_bell() -> Vec<f32> {
    let mut out = vec![0.0; samples_for(3.2)];
    let bell = [
        (0.5, 0.5, 0.9),
        (1.0, 0.8, 1.3),
        (1.19, 0.55, 1.6),
        (1.5, 0.35, 2.0),
        (2.0, 0.6, 2.4),
        (2.74, 0.25, 4.0),
        (4.1, 0.12, 7.0),
    ];
    strike(&mut out, 0.0, 440.0, &bell);
    fade_out(&mut out, 0.3);
    normalise(&mut out, 0.75);
    out
}

/// A shrine waking: a singing bowl with a slow beat, 3 s.
#[must_use]
pub fn bowl() -> Vec<f32> {
    let mut out = vec![0.0; samples_for(3.0)];
    let bowl = [
        (1.0, 1.0, 1.1),
        (1.004, 0.7, 1.1),
        (2.71, 0.35, 1.9),
        (5.15, 0.12, 3.6),
    ];
    strike(&mut out, 0.0, 396.0, &bowl);
    fade_out(&mut out, 0.3);
    normalise(&mut out, 0.65);
    out
}

/// A charm set down: one plucked koto string (Karplus and Strong's averaging loop), 0.9 s.
#[must_use]
pub fn pluck() -> Vec<f32> {
    let mut noise = Noise::new(0x0C07_0C07);
    // a soft finger, not a plectrum: the noise that fills the string is darkened first
    let mut finger = 0.0;
    let mut string: Vec<f32> = (0..SAMPLE_RATE as usize / 440)
        .map(|_| {
            finger = smooth(finger, noise.next(), 0.25);
            finger
        })
        .collect();
    let rest = string.iter().sum::<f32>() / string.len() as f32;
    for s in &mut string {
        *s -= rest;
    }
    let len = samples_for(0.9);
    let mut out = Vec::with_capacity(len);
    for i in 0..len {
        let k = i % string.len();
        let next = string[(k + 1) % string.len()];
        out.push(string[k]);
        string[k] = 0.4985 * (string[k] + next);
    }
    for (i, s) in out.iter_mut().take(60).enumerate() {
        *s *= i as f32 / 60.0;
    }
    fade_out(&mut out, 0.2);
    normalise(&mut out, 0.6);
    out
}

/// A train leaving: a two-tone whistle with breath in it, 0.9 s.
#[must_use]
pub fn whistle() -> Vec<f32> {
    let seconds = 0.9;
    let mut noise = Noise::new(0x5711_EA11);
    let mut breath = 0.0;
    let len = samples_for(seconds);
    let mut out = Vec::with_capacity(len);
    for i in 0..len {
        let t = i as f32 / SAMPLE_RATE as f32;
        let env = (1.0 - (-t * 30.0).exp()) * (1.0 - (-(seconds - t) * 14.0).exp());
        let wobble = 0.12 * (TAU * 6.0 * t).sin();
        let tone = (TAU * 587.33 * t + wobble).sin() + 0.8 * (TAU * 739.99 * t + wobble).sin();
        breath = smooth(breath, noise.next(), 0.35);
        out.push(env * (tone + 0.35 * breath));
    }
    normalise(&mut out, 0.55);
    out
}

/// A train arriving: the station gong, two soft falling notes, 1.8 s.
#[must_use]
pub fn gong() -> Vec<f32> {
    let mut out = vec![0.0; samples_for(1.8)];
    let bar = [(1.0, 1.0, 3.2), (2.0, 0.25, 5.0), (3.9, 0.08, 9.0)];
    strike(&mut out, 0.0, 659.25, &bar);
    strike(&mut out, 0.42, 523.25, &bar);
    fade_out(&mut out, 0.2);
    normalise(&mut out, 0.6);
    out
}

/// Wheels over a rail joint, or a passing loop laid: two quick iron knocks, 0.22 s.
#[must_use]
pub fn clack() -> Vec<f32> {
    let mut out = vec![0.0; samples_for(0.22)];
    let knock = [(1.0, 1.0, 45.0), (3.4, 0.35, 60.0), (5.8, 0.2, 80.0)];
    strike(&mut out, 0.0, 210.0, &knock);
    strike(&mut out, 0.085, 185.0, &knock);
    normalise(&mut out, 0.6);
    out
}

/// Spring bed: a small river, 8 s, loops. Bright water noise with bubbles rising in it.
#[must_use]
pub fn stream() -> Vec<f32> {
    let mut noise = Noise::new(0x0A7E_12D0);
    let (mut slow, mut fast, mut phase, mut age, mut pitch) = (0.0, 0.0, 0.0, 1.0_f32, 600.0);
    let mut next_bubble = 0;
    bed(8.0, |i| {
        let t = i as f32 / SAMPLE_RATE as f32;
        let white = noise.next();
        fast = smooth(fast, white, 0.11);
        slow = smooth(slow, white, 0.02);
        if i == next_bubble {
            age = 0.0;
            pitch = 620.0 + 380.0 * noise.next();
            next_bubble = i + samples_for(0.12 + 0.08 * noise.next());
        }
        age += 1.0 / SAMPLE_RATE as f32;
        phase += TAU * pitch * (1.0 + 5.0 * age) / SAMPLE_RATE as f32;
        let bubble = (1.0 - (-age * 400.0).exp()) * (-age * 30.0).exp() * phase.sin();
        (fast - slow) * (0.8 + 0.2 * (TAU * 0.375 * t).sin()) + 0.4 * bubble
    })
}

/// Summer night bed: crickets over still air, 8 s, loops.
#[must_use]
pub fn crickets() -> Vec<f32> {
    let mut noise = Noise::new(0xC41C_4E75);
    let mut air = 0.0;
    bed(8.0, |i| {
        let t = i as f32 / SAMPLE_RATE as f32;
        air = smooth(air, noise.next(), 0.03);
        // three wing strokes per chirp, two chirps a second; a second cricket answers
        let chirp = |t: f32, freq: f32| {
            let beat = (t * 2.0).fract();
            let stroke = (TAU * 15.0 * t).sin().max(0.0);
            if beat < 0.4 {
                stroke * (PI * beat / 0.4).sin() * (TAU * freq * t).sin()
            } else {
                0.0
            }
        };
        chirp(t, 3900.0) + 0.45 * chirp(t + 0.25, 4300.0) + 1.2 * air
    })
}

/// Winter bed: a blizzard that swells and whines, 8 s, loops.
#[must_use]
pub fn blizzard() -> Vec<f32> {
    let mut noise = Noise::new(0xB112_2A8D);
    let (mut low, mut band) = (0.0_f32, 0.0_f32);
    bed(8.0, |i| {
        let t = i as f32 / SAMPLE_RATE as f32;
        let swell = 0.5 + 0.3 * (TAU * 0.125 * t).sin() + 0.2 * (TAU * 0.375 * t).sin();
        // a resonant filter whose centre follows the gusts makes the whine
        let tune = TAU * (260.0 + 420.0 * swell) / SAMPLE_RATE as f32;
        let high = noise.next() - low - 0.12 * band;
        band += tune * high;
        low += tune * band;
        band * (0.35 + 0.65 * swell)
    })
}

/// Rolling stock at a distance: soft wheel beats over a low rumble, 4 s, loops.
#[must_use]
pub fn rolling() -> Vec<f32> {
    let mut noise = Noise::new(0x4A11_4A11);
    let mut rumble = [0.0_f32; 2];
    bed(4.0, |i| {
        let t = i as f32 / SAMPLE_RATE as f32;
        let mut air = noise.next();
        for pole in &mut rumble {
            *pole = smooth(*pole, air, 0.05);
            air = *pole;
        }
        let knock = |at: f32| {
            let age = (t * 2.0 + at).fract() * 0.5;
            (-age * 55.0).exp() * (TAU * 170.0 * age).sin()
        };
        0.7 * air + 0.5 * knock(0.0) + 0.4 * knock(0.78)
    })
}

/// Fade the last `seconds` to silence, so a cut-off ring does not click.
fn fade_out(samples: &mut [f32], seconds: f32) {
    let fade = samples_for(seconds).min(samples.len());
    let first = samples.len() - fade;
    for (k, s) in samples[first..].iter_mut().enumerate() {
        *s *= 1.0 - (k + 1) as f32 / fade as f32;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn effects() -> Vec<(&'static str, Vec<f32>)> {
        vec![
            ("ambient", ambient()),
            ("screech", screech()),
            ("flare", flare()),
            ("win_chime", win_chime()),
            ("loss_tone", loss_tone()),
            ("blip", blip()),
            ("bump", bump()),
            ("tick", tick(true)),
            ("tock", tick(false)),
            ("clutch", clutch()),
            ("unwind", unwind()),
            ("tower_bell", tower_bell()),
            ("bowl", bowl()),
            ("pluck", pluck()),
            ("whistle", whistle()),
            ("gong", gong()),
            ("clack", clack()),
            ("stream", stream()),
            ("crickets", crickets()),
            ("blizzard", blizzard()),
            ("rolling", rolling()),
        ]
    }

    #[test]
    fn every_effect_is_audible_and_never_clips() {
        for (name, samples) in effects() {
            assert!(!samples.is_empty(), "{name} is empty");
            assert!(samples.iter().all(|s| s.is_finite()), "{name} has NaN");
            let peak = samples.iter().fold(0.0_f32, |m, s| m.max(s.abs()));
            assert!(peak > 0.3, "{name} is nearly silent (peak {peak})");
            assert!(peak <= 0.95, "{name} is too hot (peak {peak})");
        }
    }

    #[test]
    fn effects_are_deterministic() {
        assert_eq!(ambient(), ambient());
        assert_eq!(screech(), screech());
        assert_eq!(wav_bytes(&flare()), wav_bytes(&flare()));
    }

    #[test]
    fn effects_have_sensible_lengths() {
        let secs = |s: &[f32]| s.len() as f32 / SAMPLE_RATE as f32;
        assert!((secs(&ambient()) - 8.0).abs() < 0.01);
        assert!(secs(&blip()) < 0.1);
        assert!(secs(&win_chime()) > 2.0);
    }

    #[test]
    fn beds_loop_without_a_click() {
        for bed in [ambient(), stream(), crickets(), blizzard(), rolling()] {
            let seam = (bed[0] - bed[bed.len() - 1]).abs();
            let busiest = bed
                .windows(2)
                .fold(0.0_f32, |m, w| m.max((w[1] - w[0]).abs()));
            assert!(
                seam <= busiest,
                "loop seam jumps {seam}, louder than the bed's own steps {busiest}"
            );
        }
    }

    #[test]
    fn effects_end_quietly() {
        for (name, samples) in effects() {
            if ["ambient", "stream", "crickets", "blizzard", "rolling"].contains(&name) {
                continue;
            }
            let last = samples.last().map_or(0.0, |s| s.abs());
            assert!(last < 0.05, "{name} is cut off at {last}");
        }
    }

    #[test]
    fn wav_header_describes_the_data() {
        let samples = blip();
        let wav = wav_bytes(&samples);
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(&wav[8..16], b"WAVEfmt ");
        assert_eq!(
            u32::from_le_bytes([wav[24], wav[25], wav[26], wav[27]]),
            SAMPLE_RATE
        );
        let data_len = u32::from_le_bytes([wav[40], wav[41], wav[42], wav[43]]) as usize;
        assert_eq!(data_len, samples.len() * 2);
        assert_eq!(wav.len(), 44 + data_len);
    }
}
