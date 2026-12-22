//! The Anniversary look: a true heart on any surface, in its tint, and calm at any speed.

#![allow(clippy::unwrap_used)]

use super::super::super::{render_live, render_sized};
use super::*;
use crate::AudioPulse;
use lumap_core::project::GeneratorKind;

const WHITE: [f32; 4] = [1.0; 4];
/// The tint the look comes with.
const ROSE: [f32; 4] = [1.0, 0.35, 0.55, 1.0];
const GREY: [f32; 4] = [0.8, 0.8, 0.8, 1.0];
const RED: [f32; 4] = [1.0, 0.0, 0.0, 1.0];
/// The least of a tint the music leaves ([`AudioPulse::pump`]).
const PUMPED: f64 = 0.7;
/// Pictures a second.
const RATE: usize = 30;

/// How much light each pixel gives, 0 to 1 (WCAG's relative luminance), row by row.
fn lights(f: &Frame) -> Vec<f64> {
    let of = |b: u8| light(f64::from(b) / 255.0);
    f.rgba
        .chunks_exact(4)
        .map(|p| 0.2126 * of(p[0]) + 0.7152 * of(p[1]) + 0.0722 * of(p[2]))
        .collect()
}

/// Music at its most hostile: the loudest there is between beats on one picture, on a beat on
/// the next.
fn hostile(i: usize) -> AudioPulse {
    AudioPulse {
        env: 1.0,
        bass: 1.0,
        beat_phase: 0.5,
        beat_hit: (i % 2) as f32,
    }
}

/// The most times in any one second that one place brightens by a tenth of full light or more
/// from its last low, its light given picture by picture.
fn rises(lit: &[f64]) -> usize {
    let (mut low, mut high, mut up) = (lit[0], lit[0], false);
    let mut at = Vec::new();
    for (i, &v) in lit.iter().enumerate() {
        if up {
            high = high.max(v);
            if high - v >= 0.1 {
                (up, low) = (false, v);
            }
        } else {
            low = low.min(v);
            if v - low >= 0.1 {
                (up, high) = (true, v);
                at.push(i);
            }
        }
    }
    let in_a_second = |i: &usize| at.iter().filter(|t| (*i..i + RATE).contains(t)).count();
    at.iter().map(in_a_second).max().unwrap_or(0)
}

/// The most rises any place has in a second over `pictures`: every pixel by itself, then every
/// square of eight pixels a side, which is what `flash_tests.rs` calls a place.
fn worst(pictures: &[Frame]) -> (usize, usize) {
    let lit: Vec<Vec<f64>> = pictures.iter().map(lights).collect();
    let w = pictures[0].width as usize;
    let pixels = (0..lit[0].len())
        .map(|i| rises(&lit.iter().map(|l| l[i]).collect::<Vec<_>>()))
        .max()
        .unwrap();
    let across = w / 8;
    let mut places = 0;
    for place in 0..across * (pictures[0].height as usize / 8) {
        let corner = place / across * 8 * w + place % across * 8;
        let over_time: Vec<f64> = lit
            .iter()
            .map(|l| (0..64).map(|k| l[corner + k / 8 * w + k % 8]).sum::<f64>() / 64.0)
            .collect();
        places = places.max(rises(&over_time));
    }
    (pixels, places)
}

#[test]
fn the_rise_count_sees_a_flash_and_not_a_flicker() {
    let blink = |low: f64| -> Vec<f64> {
        (0..60)
            .map(|i| if i / 3 % 2 == 0 { low } else { 0.3 })
            .collect()
    };
    assert_eq!(rises(&blink(0.1)), 5, "five times a second");
    assert_eq!(rises(&blink(0.21)), 0, "under a tenth");
}

#[test]
fn no_place_brightens_more_than_twice_a_second_at_any_speed_with_any_music() {
    // Three a second are allowed; the look keeps one in hand.
    let seconds = 3;
    for (w, h) in [(64, 64), (32, 64), (128, 32)] {
        for tint in [WHITE, ROSE, GREY, RED] {
            for speed in [1.0, 10.0, -10.0] {
                let pictures: Vec<Frame> = (0..RATE * seconds)
                    .map(|i| {
                        let t = i as f64 / RATE as f64 * speed;
                        render_live(GeneratorKind::Hearts, t, tint, w, h, hostile(i))
                    })
                    .collect();
                let (pixels, places) = worst(&pictures);
                assert!(
                    pixels <= 2 && places <= 2,
                    "{w}x{h} {tint:?} at speed {speed}: {pixels} a pixel, {places} a place"
                );
            }
        }
    }
}

#[test]
fn dragging_the_tint_from_black_to_white_while_it_runs_does_not_flash() {
    for speed in [1.0, 10.0] {
        let pictures: Vec<Frame> = (0..RATE * 2)
            .map(|i| {
                // Twenty steps in the first second.
                let part = ((i * 20 / RATE) as f32 / 20.0).min(1.0);
                let t = 100.0 + i as f64 / RATE as f64 * speed;
                let tint = [part, part, part, 1.0];
                render_live(GeneratorKind::Hearts, t, tint, 64, 64, AudioPulse::QUIET)
            })
            .collect();
        let (pixels, places) = worst(&pictures);
        assert!(
            pixels <= 3 && places <= 3,
            "speed {speed}: {pixels}, {places}"
        );
    }
}

#[test]
fn a_third_heart_never_comes_within_a_second_and_the_beat_never_turns_an_edge_back() {
    // The furthest apart in height two points of a heart can be, at its tallest.
    let widest = SMALLEST + SIZES;
    let tallest = widest / HALF_WIDTH * (LOBE + POINT) * (1.0 + SWELL);
    let fastest = (SLOWEST + SPEEDS) * 10.0;
    let three = (2.0 * SPACING - tallest) / fastest;
    assert!(three > 1.0, "three hearts pass a place in {three} s");
    // How fast the beat moves the top or the point of the largest heart, and how fast the
    // slowest heart rises.
    let step = 1e-3;
    let swell = |t: f64| (TAU * BEATS * t).cos().mul_add(0.5, 0.5).powi(2) * SWELL;
    let beat = (0..1000)
        .map(|i| f64::from(i) * step)
        .map(|t| ((swell(t + step) - swell(t)) / step).abs())
        .fold(0.0, f64::max)
        * tallest
        / 2.0;
    assert!(beat < SLOWEST, "{beat} against {SLOWEST}");
    // And the widest heart, swaying, stays in the narrowest lane.
    assert!(widest + SWAY <= LANE / 2.0);
}

#[test]
fn the_music_is_never_a_tenth_of_full_light_whatever_the_tint() {
    let all = |c: [f64; 3]| whole(c.map(light));
    let spark = |c: [f64; 3]| all(glint(c, ink(c)));
    let steps = [0.0, 0.1, 0.35, 0.6, 0.8, 1.0];
    for r in steps {
        for g in steps {
            for b in steps {
                let low = [r * PUMPED, g * PUMPED, b * PUMPED];
                let (full, dipped) = (all(ink([r, g, b])), all(ink(low)));
                assert!(
                    (0.0..0.09).contains(&(full - dipped)),
                    "{r} {g} {b}: {dipped} to {full}"
                );
                assert!(full < 0.36, "{r} {g} {b}: {full}");
                let (bright, dimmed) = (spark([r, g, b]), spark(low));
                assert!(
                    (0.0..0.09).contains(&(bright - dimmed)),
                    "the glint of {r} {g} {b}: {dimmed} to {bright}"
                );
                assert!((full..0.5).contains(&bright), "{r} {g} {b}: {bright}");
            }
        }
    }
}

/// How many runs of lit pixels there are in part of a row, and how many pixels they are.
fn runs(f: &Frame, y: i64, from: i64, to: i64) -> (usize, usize) {
    let lit: Vec<bool> = (from..=to).map(|x| f.pixel(x, y)[0] > 90).collect();
    let starts = lit.windows(2).filter(|p| !p[0] && p[1]).count();
    (starts, lit.iter().filter(|l| **l).count())
}

#[test]
fn every_heart_has_two_round_lobes_and_one_point_on_a_door_a_square_and_a_shelf() {
    for (w, h) in [(256, 512), (256, 256), (1024, 256)] {
        let c = Canvas::new(w, h);
        for t in [0.0, 1.0, 2.6] {
            let f = render_sized(GeneratorKind::Hearts, t, WHITE, w, h);
            let field = Field::new(t, &c);
            let mut whole = 0;
            for heart in &field.hearts {
                let wide = HALF_WIDTH * heart.scale * 256.0;
                let high = (LOBE + POINT) / 2.0 * heart.scale * field.tall * 256.0;
                let (x, y) = (
                    f64::from(w) / 2.0 + heart.x * 256.0,
                    f64::from(h) / 2.0 + heart.y * 256.0,
                );
                // Clear of the soft edge along the top and the bottom.
                if y - high < 20.0 || y + high > f64::from(h) - 20.0 {
                    continue;
                }
                whole += 1;
                let (from, to) = ((x - wide - 2.0) as i64, (x + wide + 2.0) as i64);
                let row = |down: f64| runs(&f, (y + high * down) as i64, from, to);
                let what = format!("{w}x{h} at {t} s, the heart at {x:.0},{y:.0}");
                assert_eq!(row(-0.88).0, 2, "{what}: two lobes");
                for down in [-0.4, 0.0, 0.4, 0.8] {
                    assert_eq!(row(down).0, 1, "{what}: one body, {down}");
                }
                // It narrows all the way to its point.
                let widths = [-0.4, 0.0, 0.4, 0.7, 0.92].map(|d| row(d).1);
                assert!(widths.windows(2).all(|p| p[0] > p[1]), "{what}: {widths:?}");
                assert!(widths[4] * 6 < widths[0], "{what}: {widths:?}");
                // Its shape is not stretched, and it is a fifth of the short side or more.
                let ratio = widths[0] as f64 / (2.0 * high);
                assert!((0.85..1.2).contains(&ratio), "{what}: {ratio}");
                assert!(widths[0] >= 50, "{what}: {widths:?}");
                // Black on both sides of it: nothing touches it, and no side cuts it off.
                assert!(from >= 0 && to < i64::from(w), "{what}");
                assert_eq!(f.pixel(from, y as i64), [0, 0, 0, 255], "{what}");
                assert_eq!(f.pixel(to, y as i64), [0, 0, 0, 255], "{what}");
            }
            assert!(whole >= 2, "{w}x{h} at {t} s: {whole} whole hearts");
        }
    }
}

#[test]
fn a_heart_is_the_colour_it_is_tinted_and_never_white() {
    for (w, h) in [(256, 256), (512, 128)] {
        for t in [0.0, 1.0, 3.0] {
            let white = render_sized(GeneratorKind::Hearts, t, WHITE, w, h);
            assert!(
                white.rgba.chunks_exact(4).all(|p| p[1] <= 165),
                "a glint is not pure white"
            );
            // The glint, the only place redder than the fill's 160, is a spark: under a hundredth
            // of the picture.
            let bright = white.rgba.chunks_exact(4).filter(|p| p[0] > 170).count();
            assert!(bright * 100 < (w * h) as usize, "{bright} bright pixels");
            let blue = render_sized(GeneratorKind::Hearts, t, [0.1, 0.3, 1.0, 1.0], w, h);
            let lit: Vec<&[u8]> = blue.rgba.chunks_exact(4).filter(|p| p[2] > 40).collect();
            assert!(lit.len() > 500 && lit.iter().all(|p| p[2] > p[1] && p[1] >= p[0]));
        }
    }
}

#[test]
fn they_all_beat_together_and_rise() {
    let c = Canvas::new(256, 256);
    let on = Field::new(0.0, &c);
    let off = Field::new(0.5 / BEATS, &c);
    assert!((on.tall - 1.0 - SWELL).abs() < 1e-9 && (off.tall - 1.0).abs() < 1e-9);
    // The same heart, a tenth of a second on, is further up.
    let later = Field::new(0.1, &c);
    for lane in 0..on.lanes {
        assert!(later.from[lane].0 < on.from[lane].0, "lane {lane}");
    }
}
