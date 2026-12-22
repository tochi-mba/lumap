//! What makes the look a candle (wax, a dark wick, a flame) on a surface of any shape, and that
//! nobody in its light is flashed at, however fast it runs and whatever the music does.

#![allow(clippy::unwrap_used)]

use super::super::super::{render_live, render_sized, GeneratorSource};
use super::*;
use crate::FrameSource;
use lumap_core::project::GeneratorKind;

const WHITE: [f32; 4] = [1.0; 4];
const KIND: GeneratorKind = GeneratorKind::Candle;
/// A square, a door twice as tall as it is wide and a shelf four times as wide as it is tall,
/// each with a short side of 128.
const SHAPES: [(u32, u32); 3] = [(128, 128), (128, 256), (512, 128)];
/// The two ends of what music does to a look that breathes with it.
const BETWEEN: AudioPulse = AudioPulse {
    env: 1.0,
    bass: 1.0,
    beat_phase: 0.5,
    beat_hit: 0.0,
};
const ON_BEAT: AudioPulse = AudioPulse {
    env: 1.0,
    bass: 1.0,
    beat_phase: 0.0,
    beat_hit: 1.0,
};

/// The pixel at a point of the square measure, `(0, 0)` the middle of the picture.
fn at(f: &Frame, x: f64, y: f64) -> [u8; 4] {
    let short = f64::from(f.width.min(f.height));
    let pixel = |p: f64, side: u32| (p * short + 0.5 * f64::from(side)).floor() as i64;
    f.pixel(pixel(x, f.width), pixel(y, f.height))
}

/// How much light a pixel gives, 0 to 1 (WCAG's relative luminance).
fn light(p: &[u8]) -> f64 {
    let part = |c: u8| {
        let c = f64::from(c) / 255.0;
        if c <= 0.040_45 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * part(p[0]) + 0.7152 * part(p[1]) + 0.0722 * part(p[2])
}

/// The most times a place gets brighter by a tenth of full light in any `rate` pictures running.
fn most_rises(lit: &[f64], rate: usize) -> usize {
    let (mut low, mut high, mut risen) = (lit[0], lit[0], false);
    let mut rises = Vec::new();
    for (i, &v) in lit.iter().enumerate() {
        if risen {
            high = high.max(v);
            if high - v >= 0.1 {
                (risen, low) = (false, v);
            }
        } else {
            low = low.min(v);
            if v - low >= 0.1 {
                (risen, high) = (true, v);
                rises.push(i);
            }
        }
    }
    rises
        .iter()
        .map(|from| {
            rises
                .iter()
                .filter(|r| (*from..from + rate).contains(r))
                .count()
        })
        .max()
        .unwrap_or(0)
}

#[test]
fn a_candle_wavers_but_never_goes_out() {
    for i in 0..500 {
        let (tall, lean, burn) = flicker(f64::from(i) * 0.137);
        assert!((0.41..0.49).contains(&tall), "{tall}");
        assert!(lean.abs() < 0.03, "{lean}");
        assert!((0.90..=1.0).contains(&burn), "{burn}");
    }
}

#[test]
fn the_flame_stands_on_a_dark_wick_and_narrows_to_its_tip() {
    for t in [0.0, 3.0, 41.7] {
        let f = render_sized(KIND, t, WHITE, 256, 256);
        // Half way up the wick, inside the flame: dark, with flame on both sides of it and above.
        let wick = at(&f, 0.005, 0.19);
        assert!(wick[0] < 60, "the wick at {t} s: {wick:?}");
        for (x, y) in [(-0.03, 0.19), (0.035, 0.19), (0.0, 0.12)] {
            let flame = at(&f, x, y);
            assert!(flame[0] > 200, "flame at {x},{y}, {t} s: {flame:?}");
        }
        let across = |y: f64| {
            (-60..60)
                .filter(|i| at(&f, f64::from(*i) / 256.0, y)[1] > 150)
                .count()
        };
        let (belly, tip) = (across(0.10), across(-0.10));
        assert!(
            belly > tip && tip >= 1,
            "{belly} across, {tip} near the tip"
        );
    }
}

#[test]
fn it_is_a_whole_candle_of_the_same_shape_on_any_surface() {
    for (w, h) in SHAPES {
        let f = render_sized(KIND, 2.0, WHITE, w, h);
        // The same candle in the middle of each: flame, wick and wax where they are on a square.
        let square = render_sized(KIND, 2.0, WHITE, 128, 128);
        for y in -60..36 {
            for x in -60..60 {
                let (x, y) = (f64::from(x) / 128.0, f64::from(y) / 128.0);
                let (a, b) = (at(&f, x, y), at(&square, x, y));
                assert!(
                    (0..3).all(|i| a[i].abs_diff(b[i]) <= 1),
                    "{x},{y} on {w}x{h}: {a:?}, {b:?} on a square"
                );
            }
        }
        // Wax under the flame, lit by it: dimmer than the flame, as wide as a candle and no wider.
        let wax = (-60..60)
            .filter(|x| at(&f, f64::from(*x) / 128.0, 0.30)[0] > 30)
            .count();
        assert!((18..=24).contains(&wax), "{wax} of 128 on {w}x{h}");
        assert!(at(&f, 0.0, 0.30)[0] < at(&f, 0.0, 0.10)[0]);
        // It reaches down nearly to the edge, and nothing of it is cut off by one.
        let low = 0.5 * f64::from(h) / f64::from(w.min(h));
        assert!(
            at(&f, 0.0, low - 0.15)[0] > 15,
            "wax near the foot on {w}x{h}"
        );
        let (right, bottom) = (i64::from(w) - 1, i64::from(h) - 1);
        let dark = |x, y| f.pixel(x, y) == [0, 0, 0, 255];
        assert!(
            (0..=right).all(|x| dark(x, 0) && dark(x, bottom)),
            "{w}x{h}"
        );
        assert!(
            (0..=bottom).all(|y| dark(0, y) && dark(right, y)),
            "{w}x{h}"
        );
        // The light round it ends well before the sides, not only on the last pixel.
        for y in 0..=bottom {
            for x in 0..=right {
                let off = (x as f64 + 0.5 - 0.5 * f64::from(w)) / f64::from(w.min(h));
                assert!(off.abs() < 0.38 || dark(x, y), "{x},{y} of {w}x{h}");
            }
        }
    }
}

#[test]
fn nothing_of_it_is_pure_white() {
    for i in 0..60 {
        let f = render_sized(KIND, f64::from(i) * 1.3, WHITE, 96, 96);
        let palest = f.rgba.chunks_exact(4).map(|p| p[2]).max().unwrap();
        assert!(palest < 230, "{palest} at {i}");
    }
}

#[test]
fn the_music_breathes_in_the_halo_and_changes_no_point_by_half_a_flash() {
    for t in [0.0, 4.0, 9.3] {
        let between = render_live(KIND, t, WHITE, 96, 96, BETWEEN);
        let beat = render_live(KIND, t, WHITE, 96, 96, ON_BEAT);
        // The dark beside the flame.
        let (dim, full) = (at(&between, 0.13, 0.05), at(&beat, 0.13, 0.05));
        assert!(full[0] > dim[0] + 8, "{dim:?} to {full:?}");
        for (a, b) in between.rgba.chunks_exact(4).zip(beat.rgba.chunks_exact(4)) {
            let change = (light(a) - light(b)).abs();
            assert!(change < 0.05, "{change} at {t} s: {a:?} to {b:?}");
        }
    }
}

#[test]
fn a_rise_is_counted_when_it_is_a_tenth_and_only_then() {
    let small = [0.2, 0.28, 0.2, 0.28, 0.2, 0.28];
    assert_eq!(most_rises(&small, 6), 0);
    let big = [0.2, 0.35, 0.2, 0.35, 0.2, 0.35];
    assert_eq!(most_rises(&big, 6), 3);
    assert_eq!(most_rises(&big, 2), 1, "one in any two pictures");
}

#[test]
fn at_speed_ten_with_the_wildest_music_no_point_rises_more_than_twice_a_second() {
    const RATE: usize = 30;
    const SECONDS: usize = 8;
    const SIDE: u32 = 48;
    for speed in [10.0, -10.0] {
        for from in [0.0, 300.0] {
            let mut g = GeneratorSource::new(KIND, speed, WHITE).with_audio_reactive(true);
            g.size = (SIDE, SIDE);
            let mut lit = vec![Vec::new(); (SIDE * SIDE) as usize];
            for i in 0..RATE * SECONDS {
                // A beat and no beat on every other picture: worse than any song.
                g.set_audio_pulse(if i % 2 == 0 { ON_BEAT } else { BETWEEN });
                let f = g.frame(from + i as f64 / RATE as f64).unwrap();
                assert_eq!((f.width, f.height), (SIDE, SIDE));
                for (point, p) in lit.iter_mut().zip(f.rgba.chunks_exact(4)) {
                    point.push(light(p));
                }
            }
            let worst = lit.iter().map(|l| most_rises(l, RATE)).max().unwrap();
            // The rule allows three; one less is kept in hand.
            assert!(
                worst <= 2,
                "{worst} a second at speed {speed}, from {from} s"
            );
        }
    }
}
