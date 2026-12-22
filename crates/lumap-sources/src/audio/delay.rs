//! How late a speaker is: the sound that is played to find out, and finding it again in what a
//! microphone heard. Pure: nothing here plays, records or opens anything.
//!
//! The sound is five short rising chirps at uneven gaps ([`test_signal`]). Each place in the
//! recording is compared with the chirp's own shape, and since no two gaps are alike, only the
//! true delay has all five fall together. An echo comes after the sound itself, so the first
//! good match counts, not the loudest. When fewer than [`ENOUGH`] chirps are heard there is no
//! answer: a wrong delay is worse than none.
//!
//! What is measured is the whole way from the player to the microphone's samples, so a
//! microphone that is late itself is part of the answer.

use std::collections::BTreeMap;
use std::f64::consts::TAU;

/// The most a sound output or a projector is allowed for, in seconds. Bluetooth speakers are
/// about 0.03 to 0.25 s late.
pub const LONGEST: f64 = 0.5;

/// When each chirp starts, in seconds of the test sound. No two gaps are alike.
pub const STARTS: [f64; 5] = [0.3, 0.83, 1.47, 2.18, 2.76];
/// How long a chirp lasts, in seconds.
const CHIRP: f64 = 0.08;
/// The pitch a chirp rises from and to, in Hz: small speakers and laptop microphones pass both.
const PITCH: (f64, f64) = (1000.0, 4000.0);

/// The recording is thinned to about this rate before it is searched: enough for [`PITCH`].
const WORK_RATE: u32 = 12_000;
/// The delays looked at, in seconds: a little under none, so that none is found as none, and a
/// little over [`LONGEST`].
const LOOKED_AT: (f64, f64) = (-0.02, 0.6);
/// How well a stretch must match the chirp to be one, 0 to 1. Noise alone matches by about 0.05
/// and almost never by 0.2 (worked out for white noise; not yet tried with a real microphone).
const MATCH: f64 = 0.3;
/// The first match this good, compared with the best, is the sound itself; what follows is echo.
/// Worked out: it lets an echo be about 1.7 times as strong as the sound. Not yet tried in a
/// real room.
const FIRST: f64 = 0.6;
/// How far a chirp may be from where the five fall together, in seconds: they agree within
/// 15 ms.
const NEAR: f64 = 0.0075;
/// How many of the five chirps must be heard for an answer.
pub const ENOUGH: usize = 3;

/// How late the sound was found to be.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Measured {
    /// The delay in seconds: the middle one of the chirps heard. A hair under 0 is possible.
    pub seconds: f64,
    /// How many of the five chirps were heard.
    pub heard: usize,
    /// How sure this is, 0 to 1: how well the chirps heard match, times the share heard.
    pub confidence: f64,
}

/// Why there is no answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unsure {
    /// The recording ends before the last chirp could have been heard, or its rate is too low
    /// to hold a chirp.
    TooShort,
    /// Too few chirps stood out: the speaker is off, or the room is too loud.
    NotHeard {
        /// How many did.
        heard: usize,
    },
}

/// How long the cues wait for a sound output, in seconds, for
/// [`Jukebox::set_delay`](crate::jukebox::Jukebox::set_delay): how late `output` is heard, less
/// how late the projector is seen (so it is negative when the projector is the slower one).
/// `outputs` is thousandths of a second by output name, the empty name being the default
/// output; an output nobody measured is not late.
#[must_use]
pub fn light_waits(outputs: &BTreeMap<String, u32>, output: &str, projector_ms: u32) -> f64 {
    let seconds = |ms: u32| (f64::from(ms) / 1000.0).min(LONGEST);
    seconds(outputs.get(output).copied().unwrap_or(0)) - seconds(projector_ms)
}

/// The test sound at `rate` samples a second, mono, its loudest sample at most `level`.
#[must_use]
pub fn test_signal(rate: u32, level: f32) -> Vec<f32> {
    let rate = f64::from(rate);
    let shape = chirp(rate);
    let at = |seconds: f64| (seconds * rate).round() as usize;
    let mut out = vec![0.0; at(STARTS[STARTS.len() - 1]) + shape.len()];
    for start in STARTS {
        for (sample, value) in out[at(start)..].iter_mut().zip(&shape) {
            *sample = *value as f32 * level;
        }
    }
    out
}

/// Finds the delay in `heard`, mono samples at `rate` of which the first was taken `lead`
/// seconds before the test sound was started.
pub fn measure(heard: &[f32], rate: u32, lead: f64) -> Result<Measured, Unsure> {
    let every = (rate / WORK_RATE).max(1) as usize;
    let fs = f64::from(rate) / every as f64;
    let last = lead + STARTS[STARTS.len() - 1] + LOOKED_AT.1 + CHIRP;
    let long_enough = (heard.len() / every) as f64 >= last * fs + 2.0;
    if fs < 2.0 * PITCH.1 || !(lead >= 0.0 && long_enough) {
        return Err(Unsure::TooShort);
    }
    let room = without_rumble(&thinned(heard, every));
    let shape = without_rumble(&chirp(fs));
    let scores = STARTS.map(|start| {
        let first = ((lead + start + LOOKED_AT.0) * fs).round() as usize;
        let count = ((LOOKED_AT.1 - LOOKED_AT.0) * fs) as usize;
        matches(&room[first..first + count + shape.len()], &shape)
    });
    let together = fall_together(&scores, fs);
    let mut found: Vec<(f64, f64)> = scores
        .iter()
        .filter_map(|score| first_near(score, together, fs))
        .collect();
    if found.len() < ENOUGH {
        return Err(Unsure::NotHeard { heard: found.len() });
    }
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    let sure: f64 = found.iter().map(|(_, score)| score).sum();
    Ok(Measured {
        seconds: found[found.len() / 2].0 + LOOKED_AT.0,
        heard: found.len(),
        confidence: sure / STARTS.len() as f64,
    })
}

/// One chirp at `rate`, swelling and fading so that it never clicks.
fn chirp(rate: f64) -> Vec<f64> {
    (0..(CHIRP * rate) as usize)
        .map(|i| {
            let t = i as f64 / rate;
            let swell = 0.5 - 0.5 * (TAU * t / CHIRP).cos();
            let turns = PITCH.0 * t + (PITCH.1 - PITCH.0) * t * t / (2.0 * CHIRP);
            swell * (TAU * turns).sin()
        })
        .collect()
}

/// Every `every` samples made one, their mean. A sample that is no number is silence.
fn thinned(samples: &[f32], every: usize) -> Vec<f64> {
    let number = |v: &f32| if v.is_finite() { f64::from(*v) } else { 0.0 };
    samples
        .chunks_exact(every)
        .map(|some| some.iter().map(number).sum::<f64>() / every as f64)
        .collect()
}

/// How much each sample differs from the one before: mains hum and rumble all but vanish. Done
/// to the chirp and the recording alike, so they still match.
fn without_rumble(samples: &[f64]) -> Vec<f64> {
    samples.windows(2).map(|w| w[1] - w[0]).collect()
}

/// How well `room` matches `shape` from each of its samples on, 0 to 1, whatever the loudness
/// and whichever way round the speaker is wired.
fn matches(room: &[f64], shape: &[f64]) -> Vec<f64> {
    let own: f64 = shape.iter().map(|v| v * v).sum();
    room.windows(shape.len())
        .map(|part| {
            let (mut same, mut energy) = (0.0, 0.0);
            for (a, b) in part.iter().zip(shape) {
                same += a * b;
                energy += a * a;
            }
            if energy > 1e-12 {
                same.abs() / (energy * own).sqrt()
            } else {
                0.0
            }
        })
        .collect()
}

/// Where the chirps fall together first, in seconds from the start of the search. Told in
/// thousandths of a second, each chirp's best match counting for 2 of them either side, so
/// that chirps a hair apart still fall together.
fn fall_together(scores: &[Vec<f64>; 5], fs: f64) -> f64 {
    let slots = ((LOOKED_AT.1 - LOOKED_AT.0) * 1000.0) as usize + 1;
    let mut sums = vec![0.0; slots];
    for score in scores {
        let mut best = vec![0.0_f64; slots];
        for (i, &value) in score.iter().enumerate() {
            let slot = ((i as f64 / fs * 1000.0) as usize).min(slots - 1);
            best[slot] = best[slot].max(value);
        }
        for (slot, sum) in sums.iter_mut().enumerate() {
            let around = &best[slot.saturating_sub(2)..(slot + 3).min(slots)];
            *sum += around.iter().copied().fold(0.0, f64::max);
        }
    }
    let most = sums.iter().copied().fold(0.0, f64::max);
    let first = sums.iter().position(|&sum| sum >= FIRST * most);
    // The first slot that sees a match is 2 before it.
    (first.unwrap_or(0) + 2) as f64 / 1000.0
}

/// A chirp's first good match within [`NEAR`] of `together`, as its time from the start of the
/// search and how good its best match there is. `None` when nothing there matches well enough.
fn first_near(score: &[f64], together: f64, fs: f64) -> Option<(f64, f64)> {
    let from = ((together - NEAR).max(0.0) * fs) as usize;
    let to = (((together + NEAR) * fs) as usize).min(score.len());
    let near = score.get(from..to)?;
    let best = near.iter().copied().fold(0.0, f64::max);
    if best < MATCH {
        return None;
    }
    let mut at = near.iter().position(|&value| value >= FIRST * best)?;
    // Up to the top of that match.
    while near.get(at + 1).is_some_and(|next| *next > near[at]) {
        at += 1;
    }
    Some(((from + at) as f64 / fs, best))
}

#[cfg(test)]
#[path = "delay_tests.rs"]
mod tests;
