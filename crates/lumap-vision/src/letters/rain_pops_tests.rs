//! Regression tests for smooth per-letter fade-out on expiring resting words.

use super::super::face::dots;
use super::*;
use crate::room_fx::nature::fixture::fields;

#[test]
fn oldest_resting_letters_fade_out_one_by_one() {
    let room = Gray::from_fn(320, 180, |x, y| {
        if y == 120 && (20..300).contains(&x) {
            255
        } else {
            0
        }
    });
    let f = fields((320, 180), Some(&room), None, None, &[]);
    let mut rain = LetterRain::new(&f, Some(&room), "LISTENING", &dots, 7);
    let mut out = Rgba::default();
    // Wait until a full word stands on the ledge (avoiding the big-moment call).
    for i in 0..120 {
        rain.moments = BigMoments::new(99, 999.0, 999.0);
        rain.render(
            &mut out,
            &f,
            &Drive {
                t: f64::from(i) / 30.0,
                dt: 1.0 / 30.0,
                ..Drive::default()
            },
        );
    }
    let initial_home = rain.drops.iter().filter(|d| d.doing == Doing::Home).count();
    assert!(
        initial_home >= 9,
        "expected resting word, got {initial_home}"
    );

    // Force expiration of the standing word and step frame-by-frame.
    for w in &mut rain.standing {
        if w.whole >= 0.0 {
            w.whole = w.stands + 0.01;
        }
    }
    let mut max_delta = 0usize;
    let mut total_released = 0usize;
    for step in 0..60 {
        rain.moments = BigMoments::new(99, 999.0, 999.0);
        let before_home = rain.drops.iter().filter(|d| d.doing == Doing::Home).count();
        rain.render(
            &mut out,
            &f,
            &Drive {
                t: 4.0 + f64::from(step) / 30.0,
                dt: 1.0 / 30.0,
                ..Drive::default()
            },
        );
        let after_home = rain.drops.iter().filter(|d| d.doing == Doing::Home).count();
        let dropped = before_home.saturating_sub(after_home);
        assert!(
            dropped <= 1,
            "expected at most 1 resting letter to leave per frame, got {dropped} at step {step}"
        );
        max_delta = max_delta.max(dropped);
        total_released += dropped;
    }
    assert!(
        total_released >= 5,
        "expected expiring letters to release gradually, released {total_released}"
    );
    assert_eq!(max_delta, 1, "letters should depart one at a time");
}

fn wcag_luma(p: [u8; 4]) -> f64 {
    let part = |c: u8| {
        let c = f64::from(c) / 255.0;
        if c <= 0.040_45 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    let a = f64::from(p[3]) / 255.0;
    (0.2126 * part(p[0]) + 0.7152 * part(p[1]) + 0.0722 * part(p[2])) * a
}

fn worst_second_flashes(lit: &[f64], rate: usize) -> usize {
    if lit.is_empty() {
        return 0;
    }
    let (mut low, mut high) = (lit[0], lit[0]);
    let mut rising = None;
    let mut turns = Vec::new();
    for (i, &v) in lit.iter().enumerate() {
        (low, high) = (low.min(v), high.max(v));
        if rising != Some(true) && v - low >= 0.1 && low < 0.8 {
            (rising, high) = (Some(true), v);
            turns.push(i);
        } else if rising != Some(false) && high - v >= 0.1 && v < 0.8 {
            (rising, low) = (Some(false), v);
            turns.push(i);
        }
        match rising {
            Some(true) => low = v,
            Some(false) => high = v,
            None => {}
        }
    }
    let in_a_second = |i: &usize| turns.iter().filter(|t| (*i..i + rate).contains(t)).count();
    turns.iter().map(in_a_second).max().unwrap_or(0) / 2
}

#[test]
fn letters_full_drive_has_no_pure_white_and_stays_under_three_flashes() {
    const RATE: usize = 30;
    const SECONDS: usize = 3;
    const PLACES: usize = 8;
    const POINTS: usize = 4;
    let (w, h) = (160u32, 90u32);
    let room = Gray::from_fn(w, h, |x, y| {
        if y == 60 && (10..150).contains(&x) {
            255
        } else {
            0
        }
    });
    let f = fields((w, h), Some(&room), None, None, &[]);
    let mut rain = LetterRain::new(&f, Some(&room), "LISTENING LIGHT", &dots, 7);
    let mut out = Rgba::default();
    let mut grid = (0..PLACES * PLACES)
        .map(|_| Vec::with_capacity(RATE * SECONDS))
        .collect::<Vec<_>>();
    let mut lit_frames = 0usize;

    for frame in 0..RATE * SECONDS {
        let t = frame as f64 / RATE as f64;
        let beat = if (t * 8.0).fract() < 0.25 { 1.0 } else { 0.0 };
        rain.render(
            &mut out,
            &f,
            &Drive {
                color: [0.92, 0.88, 0.80, 1.0],
                intensity: 1.0,
                audio: 1.0,
                raw_beat: beat,
                t,
                dt: 1.0 / RATE as f64,
                ..Drive::default()
            },
        );
        let mut any_lit = false;
        for p in out.data.chunks_exact(4) {
            if p[3] > 0 {
                any_lit = true;
                assert_ne!(
                    (p[0], p[1], p[2]),
                    (255, 255, 255),
                    "pure white pixel found in letters at frame {frame}"
                );
            }
        }
        if any_lit {
            lit_frames += 1;
        }
        let across = PLACES * POINTS;
        let mut sample = vec![0.0; PLACES * PLACES];
        for sy in 0..across {
            for sx in 0..across {
                let px = (sx * w as usize / across) as u32;
                let py = (sy * h as usize / across) as u32;
                sample[sy / POINTS * PLACES + sx / POINTS] +=
                    wcag_luma(out.get(px, py)) / (POINTS * POINTS) as f64;
            }
        }
        for (slot, v) in grid.iter_mut().zip(sample) {
            slot.push(v);
        }
    }
    assert!(lit_frames > 0, "letters should render visible frames");
    let mut worst: Vec<usize> = grid
        .iter()
        .map(|series| worst_second_flashes(series, RATE))
        .collect();
    worst.sort_unstable_by_key(|n| std::cmp::Reverse(*n));
    let quarter = worst[worst.len() / 4];
    assert!(
        quarter <= 3,
        "letters flashed {quarter} times/s across 25% of frame"
    );
}
