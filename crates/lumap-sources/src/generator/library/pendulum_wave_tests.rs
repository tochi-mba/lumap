//! Tests of the pendulum wave ([`super`]), on the pictures it draws.

use super::super::super::{render_live, render_sized, size_for, GeneratorSource};
use super::*;
use crate::FrameSource;
use lumap_core::project::{GeneratorKind, PHOTOSAFE_FLASHES_PER_SECOND};

const KIND: GeneratorKind = GeneratorKind::PendulumWave;
const WHITE: [f32; 4] = [1.0; 4];
/// The music at its loudest, on a beat.
const LOUD: AudioPulse = AudioPulse {
    env: 1.0,
    bass: 1.0,
    beat_phase: 0.0,
    beat_hit: 1.0,
};

/// Where the weights' pixels are on a picture with one set, across and down from the point the
/// strings leave from, in the square measure. A string is far dimmer than what counts here.
fn weights(f: &Frame) -> Vec<(f64, f64)> {
    let c = Canvas::new(f.width, f.height);
    let mut lit = Vec::new();
    for y in 0..f.height {
        for x in 0..f.width {
            let p = f.pixel(i64::from(x), i64::from(y));
            if p[..3].iter().any(|v| *v > 60) {
                let (u, v) = c.uv(x, y);
                lit.push(((u - 0.5) * c.ax, v * c.ay));
            }
        }
    }
    lit
}

/// How far the weights' pixels are from the one straight line that fits them best through the
/// point they hang from, at most.
fn off_the_line(f: &Frame) -> f64 {
    let lit = weights(f);
    assert!(!lit.is_empty());
    let (sx, sy) = lit
        .iter()
        .fold((0.0_f64, 0.0_f64), |(sx, sy), (x, y)| (sx + x, sy + y));
    let long = f64::hypot(sx, sy);
    lit.iter()
        .map(|(x, y)| ((x * sy - y * sx) / long).abs())
        .fold(0.0, f64::max)
}

#[test]
fn all_the_weights_are_in_one_line_at_the_start_and_every_half_minute() {
    for t in [0.0, 30.0, 60.0] {
        let off = off_the_line(&render_sized(KIND, t, WHITE, 256, 256));
        assert!(off < SIZE + 0.005, "{off} off the line at {t} s");
    }
    for t in [2.0, 7.5, 15.0, 28.0] {
        let off = off_the_line(&render_sized(KIND, t, WHITE, 256, 256));
        assert!(off > 0.08, "only {off} off the line at {t} s");
    }
}

#[test]
fn a_string_is_as_long_as_the_square_of_its_swing_time() {
    // In line at the start: the nearest and the furthest lit pixels are the outer edges of the
    // shortest and the longest weight, which make 23 swings and 12 in the same time.
    let f = render_sized(KIND, 0.0, WHITE, 256, 256);
    let far = |(x, y): &(f64, f64)| x.hypot(*y);
    let lit = weights(&f);
    let nearest = lit.iter().map(far).fold(f64::INFINITY, f64::min);
    let furthest = lit.iter().map(far).fold(0.0, f64::max);
    let set = set(1.0 - SIZE - MARGIN, WEIGHTS);
    let ratio = (furthest - set[0].size) / (nearest + set[WEIGHTS - 1].size);
    let real = (23.0_f64 / 12.0).powi(2);
    assert!((ratio - real).abs() < 0.12, "{ratio}, a real one {real}");
}

#[test]
fn a_round_comes_back_to_the_very_picture_it_started_with() {
    for t in [0.0, 1.7, 7.5, 29.99] {
        let a = render_sized(KIND, t, WHITE, 128, 128);
        let b = render_sized(KIND, t + 30.0, WHITE, 128, 128);
        let apart = a.rgba.iter().zip(&b.rgba).map(|(p, q)| p.abs_diff(*q));
        assert!(apart.max() <= Some(1), "{t} s and a round later");
    }
}

#[test]
fn a_shelf_has_three_sets_and_each_lines_up_ten_seconds_after_the_one_before() {
    let (w, h) = size_for(KIND, Some(4.0));
    assert_eq!((w, h), (512, 128));
    // One set's third of the shelf at a time.
    let third = |t: f64, k: u32| {
        let f = render_sized(KIND, t, WHITE, w, h);
        let (from, wide) = (k * w / 3, w / 3);
        Frame::from_fn(wide, h, move |x, y| {
            f.pixel(i64::from(from + x), i64::from(y))
        })
    };
    for k in 0..3 {
        for now in 0..3 {
            let off = off_the_line(&third(f64::from(now) * 10.0, k));
            if now == k {
                assert!(off < SIZE + 0.015, "set {k}: {off}");
            } else {
                assert!(off > 0.08, "set {k} at {now}0 s: {off}");
            }
        }
    }
}

#[test]
fn it_draws_at_every_shape_mostly_black_and_never_white() {
    for (w, h) in [(256, 256), (181, 362), (128, 512), (341, 192), (512, 128)] {
        for t in [0.0, 2.0, 7.5, 15.0] {
            for pulse in [AudioPulse::QUIET, LOUD] {
                let f = render_live(KIND, t, WHITE, w, h, pulse);
                assert_eq!((f.width, f.height), (w, h));
                let count = |is: fn(&[u8]) -> bool| {
                    f.rgba.chunks_exact(4).filter(|p| is(p)).count() as f64 / f64::from(w * h)
                };
                let black = count(|p| p[..3] == [0, 0, 0]);
                assert!(black > 0.85, "{black} black on {w}x{h} at {t} s");
                assert!(count(|p| p[..3].iter().any(|v| *v > 180)) > 0.0003);
                // Every weight is a colour: never near white, whatever the music does.
                assert_eq!(count(|p| p[..3].iter().all(|v| *v > 130)), 0.0);
                // The weights stay off the sides and the bottom.
                for y in 0..i64::from(h) {
                    assert_eq!(f.pixel(0, y), [0, 0, 0, 255]);
                    assert_eq!(f.pixel(i64::from(w) - 1, y), [0, 0, 0, 255]);
                }
                for x in 0..i64::from(w) {
                    assert_eq!(f.pixel(x, i64::from(h) - 1), [0, 0, 0, 255]);
                }
            }
        }
    }
    // As small as a picture gets it still draws.
    assert_eq!(render_sized(KIND, 1.0, WHITE, 2, 2).width, 2);
}

#[test]
fn the_dial_hangs_six_to_eighteen_weights_and_every_number_meets_again() {
    let drawn = |dial: f32, t: f64| {
        draw(
            t,
            Canvas::new(256, 256),
            WHITE,
            AudioPulse::QUIET,
            Some(dial),
        )
    };
    assert_eq!(
        drawn(0.5, 2.0),
        render_sized(KIND, 2.0, WHITE, 256, 256),
        "twelve, as it comes"
    );
    // More weights on more strings light more of the picture.
    let lit = |dial: f32| {
        let f = drawn(dial, 3.0);
        f.rgba
            .chunks_exact(4)
            .filter(|p| p[..3] != [0, 0, 0])
            .count()
    };
    assert!(lit(0.0) < lit(0.5), "{} and {}", lit(0.0), lit(0.5));
    assert!(lit(0.5) < lit(1.0), "{} and {}", lit(0.5), lit(1.0));
    // Six are back in line after half a minute; eighteen take 29 swings of the shortest.
    for (dial, round) in [(0.0, 30.0), (1.0, 30.0 * 29.0 / 23.0)] {
        assert!(off_the_line(&drawn(dial, round)) < SIZE + 0.005);
        assert!(off_the_line(&drawn(dial, round - 2.0)) > 0.08);
    }
}

#[test]
fn the_same_moment_and_music_draw_the_same_picture() {
    for pulse in [AudioPulse::QUIET, LOUD] {
        assert_eq!(
            render_live(KIND, 4.2, WHITE, 96, 64, pulse),
            render_live(KIND, 4.2, WHITE, 96, 64, pulse)
        );
    }
}

#[test]
fn a_weight_rings_as_it_passes_the_middle_and_a_beat_alone_does_nothing() {
    // The longest weight hangs straight a quarter of a swing in, its middle at `down`.
    let t = 30.0 / 12.0 / 4.0;
    let down = ((1.0 - SIZE - MARGIN) * 256.0) as i64;
    let blue = |pulse| render_live(KIND, t, WHITE, 256, 256, pulse).pixel(128, down)[2];
    let (quiet, loud) = (blue(AudioPulse::QUIET), blue(LOUD));
    assert!(loud > quiet + 20, "{loud} with music, {quiet} without");
    let beat = AudioPulse {
        beat_hit: 1.0,
        ..AudioPulse::QUIET
    };
    assert_eq!(blue(beat), quiet);
    // At the ends of the swing, where they stand still, the music changes nothing.
    assert_eq!(
        render_live(KIND, 0.0, WHITE, 128, 128, LOUD),
        render_sized(KIND, 0.0, WHITE, 128, 128)
    );
    // Told of the music as softly as the show tells it, it still answers in full.
    assert_eq!(blue(LOUD.softened()), loud);
}

/// How much light a byte of colour gives, 0 to 1 (WCAG's relative luminance), for each byte.
fn light() -> [f64; 256] {
    std::array::from_fn(|i| {
        let v = i as f64 / 255.0;
        if v <= 0.040_45 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    })
}

/// Watches every pixel for four seconds at 60 pictures a second and counts the times one gets
/// brighter by a tenth of full light: all of them, and those that are the fourth of their pixel
/// within one second.
fn rises(mut draw: impl FnMut(f64) -> Frame) -> (usize, usize) {
    const RATE: i64 = 60;
    let light = light();
    // For each pixel: what it is measured from, whether it is up, and its last three rises.
    let mut seen: Vec<(f64, bool, [i64; 3])> = Vec::new();
    let (mut all, mut crowded) = (0, 0);
    for i in 0..4 * RATE {
        let f = draw(i as f64 / RATE as f64);
        seen.resize(f.rgba.len() / 4, (1.0, true, [-RATE; 3]));
        for (p, (mark, up, last)) in f.rgba.chunks_exact(4).zip(&mut seen) {
            let v = 0.2126 * light[usize::from(p[0])]
                + 0.7152 * light[usize::from(p[1])]
                + 0.0722 * light[usize::from(p[2])];
            if *up {
                *mark = mark.max(v);
                if *mark - v >= 0.1 {
                    (*mark, *up) = (v, false);
                }
            } else {
                *mark = mark.min(v);
                if v - *mark >= 0.1 {
                    (*mark, *up) = (v, true);
                    all += 1;
                    crowded += usize::from(i - last[2] < RATE);
                    *last = [i, last[0], last[1]];
                }
            }
        }
    }
    (all, crowded)
}

#[test]
fn no_place_brightens_more_than_three_times_a_second_at_any_speed() {
    assert_eq!(PHOTOSAFE_FLASHES_PER_SECOND, 3.0);
    // The fastest weight is held to one swing a second, so that a place it passes twice a swing
    // is never lit up a fourth time within a second.
    let fastest = f64::from(KIND.fastest_safe_speed());
    for count in 6..=18 {
        let swings = set(1.0, count)[count - 1].swings / round(count) * fastest;
        assert!(swings < 1.0 + 1e-3, "{count} weights: {swings} a second");
    }
    // As it comes, and with the most weights.
    for dial in [None, Some(1.0)] {
        let mut g = GeneratorSource::new(KIND, 10.0, WHITE)
            .with_audio_reactive(true)
            .with_dial(dial, 0);
        g.size = (160, 160);
        g.set_audio_pulse(LOUD);
        let (all, crowded) = rises(|t| (*g.frame(t).unwrap()).clone());
        assert!(all > 1000, "the count sees the weights go by: {all}");
        assert_eq!(crowded, 0, "of {all} with the dial at {dial:?}");
    }
    // Drawn faster than it is held to, it would: the count can tell.
    let (_, crowded) = rises(|t| render_sized(KIND, t * 2.5, WHITE, 160, 160));
    assert!(crowded > 100, "{crowded}");
}
