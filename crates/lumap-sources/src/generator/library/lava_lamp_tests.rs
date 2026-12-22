//! Tests of the lava lamp ([`super`]).

use super::super::super::helpers::{render_tuned, Tuning};
use super::super::super::{render_live, render_sized, GeneratorSource};
use super::*;
use crate::FrameSource;
use lumap_core::project::{GeneratorKind, SourceKind};

const WHITE: [f32; 4] = [1.0; 4];
/// The speed the look comes at.
const SPEED: f64 = 0.6;
/// A door, a round or square surface and a shelf, small.
const SHAPES: [(u32, u32); 3] = [(90, 180), (128, 128), (170, 96)];

fn lamp(t: f64, (w, h): (u32, u32)) -> Frame {
    render_sized(GeneratorKind::LavaLamp, t, WHITE, w, h)
}

/// Which pixels are wax, row by row: the dimmest wax is well over this red, and the brightest
/// halo well under it.
fn waxen(f: &Frame) -> Vec<bool> {
    f.rgba.chunks_exact(4).map(|p| p[0] > 70).collect()
}

fn share(wax: &[bool]) -> f64 {
    wax.iter().filter(|w| **w).count() as f64 / wax.len() as f64
}

/// How many separate pieces of wax there are in a picture `wide` pixels across.
fn pieces(mut wax: Vec<bool>, wide: usize) -> usize {
    let mut n = 0;
    while let Some(first) = wax.iter().position(|w| *w) {
        n += 1;
        let mut next = vec![first];
        while let Some(i) = next.pop() {
            if !std::mem::take(&mut wax[i]) {
                continue;
            }
            if i % wide > 0 {
                next.push(i - 1);
            }
            if i % wide + 1 < wide {
                next.push(i + 1);
            }
            if i >= wide {
                next.push(i - wide);
            }
            if i + wide < wax.len() {
                next.push(i + wide);
            }
        }
    }
    n
}

#[test]
fn the_wax_keeps_its_area_for_ten_minutes_and_never_touches_the_glass() {
    for (w, h) in SHAPES {
        let c = Canvas::new(w, h);
        let glass = Lamp::at(0.0, (c.ax, c.ay), WAX, 0.0);
        let mut shares = Vec::new();
        for i in 0..120 {
            let t = f64::from(i) * 5.0 * SPEED;
            let f = lamp(t, (w, h));
            shares.push(share(&waxen(&f)));
            for y in 0..h {
                for x in 0..w {
                    let (u, v) = c.uv(x, y);
                    let (px, py) = c.sq(u, v);
                    let outermost = x == 0 || y == 0 || x == w - 1 || y == h - 1;
                    if outermost || glass.inside(px, py) <= GLASS.0 {
                        let p = f.pixel(i64::from(x), i64::from(y));
                        assert_eq!(p, [0, 0, 0, 255], "{x},{y} of {w}x{h} at {t} s");
                    }
                }
            }
        }
        let mean = shares.iter().sum::<f64>() / shares.len() as f64;
        assert!(mean > 0.1, "{w}x{h}: {mean} of it is wax");
        for s in shares {
            assert!((s / mean - 1.0).abs() <= 0.1, "{w}x{h}: {s}, mean {mean}");
        }
    }
}

#[test]
fn blobs_join_and_part() {
    for shape in SHAPES {
        let counts: Vec<usize> = (0..60)
            .map(|i| {
                let f = lamp(f64::from(i) * 5.0, shape);
                pieces(waxen(&f), shape.0 as usize)
            })
            .collect();
        assert!(counts.windows(2).any(|n| n[1] < n[0]), "{shape:?} join");
        assert!(counts.windows(2).any(|n| n[1] > n[0]), "{shape:?} part");
    }
}

#[test]
fn it_is_never_white_and_the_water_is_black() {
    let loud = AudioPulse {
        env: 1.0,
        bass: 1.0,
        beat_phase: 0.0,
        // The height of a beat's glow.
        beat_hit: 0.5,
    };
    for (w, h) in SHAPES {
        for pulse in [AudioPulse::QUIET, loud] {
            for t in [0.0, 17.0, 60.0, 141.0] {
                let f = render_live(GeneratorKind::LavaLamp, t, WHITE, w, h, pulse);
                let pixels = || f.rgba.chunks_exact(4);
                let most = |i: usize| pixels().map(|p| p[i]).max().unwrap_or(0);
                // Orange at its hottest: never full, and far from white.
                assert!((130..=245).contains(&most(0)), "red {}", most(0));
                assert!(most(1) < 125 && most(2) < 110, "{} {}", most(1), most(2));
                let black = pixels().filter(|p| p[..3] == [0, 0, 0]).count();
                assert!(
                    black * 5 > pixels().count() * 2,
                    "{w}x{h} at {t} s: {black}"
                );
            }
        }
    }
}

#[test]
fn it_is_hot_below_and_cool_above() {
    let f = lamp(0.0, (90, 180));
    // The most green of any wax in the bottom fifth and in the top fifth.
    let green = |rows: std::ops::Range<usize>| {
        f.rgba[rows.start * 90 * 4..rows.end * 90 * 4]
            .chunks_exact(4)
            .map(|p| p[1])
            .max()
            .unwrap_or(0)
    };
    let (below, above) = (green(144..180), green(0..36));
    assert!(below > 70 && above > 5 && above < 40, "{below} {above}");
}

/// How much light a pixel gives, 0 to 1 (relative luminance).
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

#[test]
fn no_place_brightens_more_than_three_times_a_second_at_the_fastest_speed() {
    /// Half of what counts as a flash, so there is room to spare.
    const STEP: f64 = 0.05;
    const RATE: usize = 30;
    // The last is fine enough for the wax's own soft edge to show, not only the pixels'.
    for (w, h) in [(32, 32), (23, 46), (46, 23), (16, 64), (32, 128)] {
        let n = (w * h) as usize;
        // For each pixel: the last dip or peak, whether it is rising, and when it rose.
        let mut turn = vec![0.0; n];
        let mut rising = vec![true; n];
        let mut rose = vec![Vec::<usize>::new(); n];
        for frame in 0..RATE * 20 {
            let t = frame as f64 / RATE as f64;
            // Music with as many beats a second as a look is ever told.
            let pulse = AudioPulse {
                env: 0.7,
                bass: 0.5,
                beat_phase: 0.0,
                beat_hit: (-(t * 3.0).fract() / 3.0 / 0.15).exp() as f32,
            };
            let f = render_live(GeneratorKind::LavaLamp, t * 10.0, WHITE, w, h, pulse);
            for (i, p) in f.rgba.chunks_exact(4).enumerate() {
                let v = light(p);
                if frame == 0 {
                    turn[i] = v;
                } else if rising[i] {
                    turn[i] = v.max(turn[i]);
                    if turn[i] - v >= STEP {
                        (rising[i], turn[i]) = (false, v);
                    }
                } else {
                    turn[i] = v.min(turn[i]);
                    if v - turn[i] >= STEP {
                        (rising[i], turn[i]) = (true, v);
                        rose[i].push(frame);
                    }
                }
            }
        }
        assert!(rose.iter().any(|r| !r.is_empty()), "wax passes at {w}x{h}");
        for (i, r) in rose.iter().enumerate() {
            let too_many = r.windows(4).any(|four| four[3] - four[0] < RATE);
            assert!(!too_many, "pixel {i} of {w}x{h} rises at {r:?}");
        }
    }
}

#[test]
fn the_wax_swells_with_the_bass_and_glows_on_the_beat_without_a_jump() {
    let at = |bass, beat_hit| {
        let pulse = AudioPulse {
            env: 0.7,
            bass,
            beat_phase: 0.0,
            beat_hit,
        };
        render_live(GeneratorKind::LavaLamp, 4.0, WHITE, 96, 96, pulse)
    };
    let red = |f: &Frame| f.rgba.chunks_exact(4).map(|p| p[0]).max().unwrap_or(0);
    let quiet = lamp(4.0, (96, 96));
    let loud = at(1.0, 0.0);
    assert!(share(&waxen(&loud)) > 1.05 * share(&waxen(&quiet)));
    assert!(red(&loud) > red(&quiet), "and glows");
    // A beat as it is heard: whole, then dying away, a frame every sixtieth of a second.
    let after: Vec<u8> = (0..30)
        .map(|k| red(&at(0.5, (-f64::from(k) / 60.0 / 0.15).exp() as f32)))
        .collect();
    let top = after.iter().position(|r| Some(r) == after.iter().max());
    let top = top.unwrap_or(0);
    assert!((3..12).contains(&top), "it grows for a tenth of a second");
    assert_eq!(after[0], red(&at(0.5, 0.0)), "nothing jumps on the beat");
    assert!(after[top] > after[0] + 6, "{after:?}");
    for (k, pair) in after.windows(2).enumerate() {
        if k < top {
            assert!(pair[1] >= pair[0] && pair[1] - pair[0] <= 8, "{after:?}");
        } else {
            assert!(pair[1] <= pair[0], "one glow a beat: {after:?}");
        }
    }
}

#[test]
fn more_wax_covers_more_and_the_amount_is_held_in_range() {
    for (w, h) in SHAPES {
        let c = Canvas::new(w, h);
        let of = |amount| wax(9.0, c, WHITE, AudioPulse::QUIET, amount);
        let covers = |amount| share(&waxen(&of(amount)));
        assert!(covers(0.0) > 0.03, "{w}x{h}: never empty");
        assert!(covers(0.0) < covers(0.5) && covers(0.5) < covers(1.0));
        assert_eq!(of(7.0), of(1.0));
        assert_eq!(of(0.5), lamp(9.0, (w, h)), "what the look comes with");
    }
}

#[test]
fn it_draws_the_same_picture_twice_at_any_size() {
    for size in [(2, 2), (3, 200), (200, 3), (64, 16), (16, 64), (96, 54)] {
        for t in [-40.0, 0.0, 1e6] {
            let f = lamp(t, size);
            assert_eq!((f.width, f.height), size);
            assert!(f.is_consistent());
            assert_eq!(f, lamp(t, size), "{size:?} at {t} s");
        }
    }
    for size in [(64, 16), (16, 64), (96, 54), (54, 54)] {
        assert!(share(&waxen(&lamp(3.0, size))) > 0.05, "{size:?} is lit");
    }
}

#[test]
fn the_dial_sets_how_much_wax_and_its_default_is_the_lamp_as_it_comes() {
    let kind = GeneratorKind::LavaLamp;
    let default = kind.dial().map(|d| d.default);
    assert!(default.is_some());
    let at = |dial, pulse| {
        let set = Tuning { dial, hour: None };
        render_tuned(kind, 9.0, WHITE, 90, 180, pulse, set)
    };
    let loud = AudioPulse {
        env: 0.7,
        bass: 0.5,
        beat_phase: 0.0,
        beat_hit: 0.5,
    };
    for pulse in [AudioPulse::QUIET, loud] {
        let none = render_live(kind, 9.0, WHITE, 90, 180, pulse);
        assert_eq!(at(default, pulse), none);
        assert_ne!(at(Some(0.6), pulse), none, "another setting differs");
        let covers = |dial| share(&waxen(&at(Some(dial), pulse)));
        assert!(covers(0.0) < covers(0.5) && covers(0.5) < covers(1.0));
    }
}

/// The light of each of 8 by 8 places of a picture, row by row.
fn places(f: &Frame) -> Vec<f64> {
    let (w, h) = (f.width as usize, f.height as usize);
    let (mut lit, mut n) = (vec![0.0_f64; 64], vec![0.0_f64; 64]);
    for (i, p) in f.rgba.chunks_exact(4).enumerate() {
        let place = (i / w) * 8 / h * 8 + (i % w) * 8 / w;
        lit[place] += light(p);
        n[place] += 1.0;
    }
    lit.iter().zip(n).map(|(l, n)| l / n).collect()
}

#[test]
fn the_dial_dragged_end_to_end_in_a_second_is_one_soft_rise() {
    /// What counts as a flash in `flash_tests.rs`.
    const FLASH: f64 = 0.1;
    const RATE: u32 = 30;
    let look = |speed, dial| SourceKind::Generator {
        pattern: GeneratorKind::LavaLamp,
        speed,
        color: WHITE,
        audio_reactive: false,
        beats_per_cycle: None,
        dial: Some(dial),
        restart_token: 0,
    };
    for (size, speed) in [((32, 32), 0.6), ((23, 46), 0.6), ((46, 23), 10.0)] {
        // Minutes into the show, up in a second and down again in the next.
        let mut g = GeneratorSource::new(GeneratorKind::LavaLamp, speed, WHITE);
        g.size = size;
        let mut seen: Vec<Vec<f64>> = Vec::new();
        for i in 0..=2 * RATE {
            let up = f64::from(i) / f64::from(RATE);
            let dial = up.min(2.0 - up) as f32;
            FrameSource::configure(&mut g, &look(speed, dial));
            let f = g.frame(200.0 + up);
            seen.extend(f.map(|f| places(&f)));
        }
        assert_eq!(seen.len(), 2 * RATE as usize + 1);
        let total = |lit: &[f64]| lit.iter().sum::<f64>();
        let (first, full) = (total(&seen[0]), total(&seen[RATE as usize]));
        assert!(full > 1.3 * first, "it was dragged: {first} to {full}");
        for place in 0..64 {
            let (mut low, mut high) = (seen[0][place], seen[0][place]);
            let (mut rising, mut rises) = (false, 0);
            for pair in seen.windows(2) {
                let (was, v) = (pair[0][place], pair[1][place]);
                assert!(
                    (v - was).abs() < 0.6 * FLASH,
                    "{size:?}: place {place} jumps from {was} to {v}"
                );
                (low, high) = (low.min(v), high.max(v));
                if !rising && v - low >= FLASH {
                    (rising, high) = (true, v);
                    rises += 1;
                } else if rising && high - v >= FLASH {
                    (rising, low) = (false, v);
                }
            }
            assert!(rises <= 1, "{size:?}: place {place} rises {rises} times");
        }
    }
}
