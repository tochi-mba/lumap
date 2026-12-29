//! Made-up voices, strings and noises, and the note each should be heard as.

use super::*;
use std::f32::consts::TAU;

const SR: u32 = 48_000;

/// How loud each overtone near `f` is for an open "ah".
fn ah(f: f32) -> f32 {
    [
        (730.0, 90.0, 1.0),
        (1090.0, 110.0, 0.5),
        (2440.0, 170.0, 0.25),
    ]
    .iter()
    .map(|(at, wide, much)| much / (1.0 + ((f - at) / wide).powi(2)))
    .sum::<f32>()
        + 0.05
}

/// A sung note with a vibrato of a third of a semitone, `loud` at its peak.
fn voice(hz: f32, seconds: f32, loud: f32) -> Vec<f32> {
    let n = (seconds * SR as f32) as usize;
    let mut turn = 0.0_f32;
    let raw: Vec<f32> = (0..n)
        .map(|i| {
            let t = i as f32 / SR as f32;
            turn += hz * (0.33 / 12.0 * (TAU * 5.5 * t).sin()).exp2() / SR as f32;
            (1..=20)
                .map(|k| k as f32)
                .filter(|k| k * hz < 5000.0)
                .map(|k| ah(k * hz) / k.sqrt() * (TAU * (turn * k).fract()).sin())
                .sum()
        })
        .collect();
    let peak = raw.iter().fold(1e-6_f32, |m, v| m.max(v.abs()));
    raw.iter().map(|v| v / peak * loud).collect()
}

/// A plucked string: a burst of noise going round a loop that dulls it.
fn string(hz: f32, seconds: f32) -> Vec<f32> {
    let mut ring = noise((SR as f32 / hz) as usize, 0.8, 5);
    let len = ring.len();
    (0..(seconds * SR as f32) as usize)
        .map(|i| {
            let (a, b) = (ring[i % len], ring[(i + 1) % len]);
            ring[i % len] = 0.498 * (a + b);
            0.4 * a
        })
        .collect()
}

/// White noise, the same every time.
fn noise(n: usize, loud: f32, seed: u32) -> Vec<f32> {
    let mut state = seed | 1;
    (0..n)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            loud * (state as f32 / u32::MAX as f32 * 2.0 - 1.0)
        })
        .collect()
}

/// What is heard each 10 ms.
fn heard(sound: &[f32]) -> Vec<Option<i32>> {
    let mut finder = NoteFinder::new(SR);
    sound
        .chunks(480)
        .map(|c| {
            finder.push(c);
            finder.note().map(|n| n.key)
        })
        .collect()
}

/// The keys heard one after another, without the pauses.
fn keys(log: &[Option<i32>]) -> Vec<i32> {
    let mut out: Vec<i32> = log.iter().copied().flatten().collect();
    out.dedup();
    out
}

#[test]
#[allow(
    clippy::unwrap_used,
    reason = "The fixture requires this detection to succeed."
)]
fn every_voice_is_heard_as_its_own_note_soon_and_without_flicker() {
    // From a bass to a high whistle; one of them between two keys.
    for hz in [
        82.4, 98.0, 130.8, 196.0, 261.6, 329.6, 392.0, 453.0, 523.3, 932.3, 1396.9,
    ] {
        let log = heard(&voice(hz, 1.2, 0.2));
        let want = key_of(hz);
        let first = log.iter().position(Option::is_some).unwrap();
        assert!(first <= 16, "{hz} Hz is heard after {first} hundredths");
        let keys = keys(&log);
        assert_eq!(keys.len(), 1, "{hz} Hz is one note: {keys:?}");
        assert!((keys[0] as f32 - want).abs() < 1.0, "{hz} Hz is {keys:?}");
        assert!(log.last().unwrap().is_some(), "{hz} Hz is held to its end");
    }
}

#[test]
fn a_whistle_and_a_guitar_are_heard_too() {
    let whistle: Vec<f32> = (0..SR)
        .map(|i| 0.05 * (TAU * (1046.5 * i as f32 / SR as f32).fract()).sin())
        .collect();
    assert_eq!(keys(&heard(&whistle)), [84]);
    for (hz, key) in [
        (110.0, 45),
        (146.8, 50),
        (196.0, 55),
        (246.9, 59),
        (329.6, 64),
    ] {
        let keys = keys(&heard(&string(hz, 0.7)));
        assert!(
            !keys.is_empty() && keys.iter().all(|k| (k - key).abs() <= 1),
            "{hz} Hz is {keys:?}"
        );
    }
}

#[test]
fn a_tune_is_heard_note_by_note() {
    let tune: Vec<f32> = [261.6, 293.7, 329.6, 349.2, 392.0]
        .iter()
        .flat_map(|hz| voice(*hz, 0.45, 0.2))
        .collect();
    assert_eq!(keys(&heard(&tune)), [60, 62, 64, 65, 67]);
}

#[test]
fn noise_silence_and_a_fan_are_no_note() {
    assert!(heard(&noise(SR as usize * 2, 0.2, 9))
        .iter()
        .all(Option::is_none));
    assert!(heard(&vec![0.0; SR as usize]).iter().all(Option::is_none));
    // A fan hums all the time: it may be taken for a note as it starts, and is the room after
    // that. A voice over it is still heard.
    let mut fan: Vec<f32> = noise(SR as usize * 8, 0.01, 3);
    for (i, v) in fan.iter_mut().enumerate() {
        let t = i as f32 / SR as f32;
        *v += 0.004 * (TAU * (120.0 * t).fract()).sin();
    }
    let mut both = fan.clone();
    let log = heard(&fan);
    assert!(log[400..].iter().all(Option::is_none), "a fan is the room");
    let from = SR as usize * 6;
    for (v, s) in both[from..].iter_mut().zip(voice(329.6, 1.5, 0.2)) {
        *v += s;
    }
    assert_eq!(keys(&heard(&both)[600..]), [64]);
}

#[test]
#[allow(
    clippy::unwrap_used,
    reason = "The fixture requires this detection to succeed."
)]
fn a_note_ends_soon_after_the_sound_and_says_how_loud_it_was() {
    let mut finder = NoteFinder::new(SR);
    finder.push(&voice(220.0, 0.8, 0.02));
    let soft = finder.note().unwrap();
    let mut finder = NoteFinder::new(SR);
    finder.push(&voice(220.0, 0.8, 0.5));
    let loud = finder.note().unwrap();
    assert!(loud.loud > soft.loud + 0.2, "{loud:?} {soft:?}");
    assert!((loud.hz - 220.0).abs() < 6.0);
    finder.push(&vec![0.0; SR as usize / 2]);
    assert_eq!(finder.note(), None);
    // Not a number is no sound.
    finder.push(&[f32::NAN, f32::INFINITY]);
    finder.silence();
    assert_eq!(finder.note(), None);
}

#[test]
fn notes_have_the_names_musicians_give_them() {
    let name = |key| {
        Note {
            key,
            ..Note::default()
        }
        .name()
    };
    assert_eq!(
        [name(69), name(60), name(73), name(40)],
        ["A4", "C4", "C#5", "E2"]
    );
}
