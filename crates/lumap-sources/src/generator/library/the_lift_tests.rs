//! Tests of the lift ([`super`]).

use super::super::super::GeneratorSource;
use super::*;
use crate::FrameSource;

const WHITE: [f32; 4] = [1.0; 4];
/// A door, a square panel and a wide wall.
const SHAPES: [(u32, u32); 3] = [(120, 240), (160, 160), (240, 120)];

fn drawn(t: f64, (w, h): (u32, u32)) -> Frame {
    render_sized(GeneratorKind::TheLift, t, WHITE, w, h)
}

/// The brightest part of a pixel.
fn peak(p: &[u8]) -> u8 {
    p[0].max(p[1]).max(p[2])
}

/// How far apart two pictures are: the mean change of a part of a pixel, in 8-bit steps.
fn apart(a: &Frame, b: &Frame) -> f64 {
    assert_eq!((a.width, a.height), (b.width, b.height));
    let sum: u64 = a
        .rgba
        .iter()
        .zip(&b.rgba)
        .map(|(p, q)| u64::from(p.abs_diff(*q)))
        .sum();
    sum as f64 / a.rgba.len() as f64
}

/// The first stop of the stranger, and when its doors begin to part.
fn first_visit() -> f64 {
    let stop = (0..ROUND)
        .map(Stop::nth)
        .find(|s| s.floor == Floor::Stranger)
        .unwrap();
    stop.from + OPENS
}

#[test]
fn it_starts_shut_and_opens_every_30_to_60_seconds() {
    assert_eq!(moment(0.0).open, 0.0);
    let mut last = Stop::nth(-1).from;
    for n in 0..300 {
        let stop = Stop::nth(n);
        assert!((30.0..=60.0).contains(&(stop.from - last)), "stop {n}");
        last = stop.from;
        // Shut when it begins, open through its stay, shut again well before its turn is over.
        let parts = stop.from + OPENS;
        assert_eq!(moment(stop.from).open, 0.0);
        assert_eq!(moment(parts + SLIDE + 0.01).open, 1.0);
        assert_eq!(moment(parts + stop.stay() - 0.01).open, 1.0);
        assert_eq!(moment(stop.leaves() + 0.01).open, 0.0);
        assert!(stop.leaves() < (n + 1) as f64 * EVERY, "stop {n}");
        let stay = if stop.floor == Floor::Stranger {
            8.0
        } else {
            12.0
        };
        assert_eq!(stop.stay(), stay);
    }
}

#[test]
fn every_floor_comes_up_within_one_round_and_never_twice_running() {
    for round in -3..40 {
        let floors: Vec<Floor> = (0..ROUND)
            .map(|turn| Stop::nth(round * ROUND + turn).floor)
            .collect();
        for i in 0..FLOORS.len() {
            let times = floors.iter().filter(|f| **f == Floor::Place(i)).count();
            assert_eq!(times, 2, "floor {i} in round {round}");
        }
        let visits = floors.iter().filter(|f| **f == Floor::Stranger).count();
        assert_eq!(visits, 1, "round {round}");
    }
    for n in -20..400 {
        assert_ne!(Stop::nth(n).floor, Stop::nth(n + 1).floor, "stop {n}");
    }
}

#[test]
fn the_real_source_opens_on_five_different_pictures_in_a_round() {
    let mut source = GeneratorSource::new(GeneratorKind::TheLift, 1.0, WHITE);
    let mut seen: Vec<(Floor, std::sync::Arc<Frame>)> = Vec::new();
    for n in 0..ROUND {
        let stop = Stop::nth(n);
        let frame = source.frame(stop.from + OPENS + 5.0).unwrap();
        if seen.iter().all(|(floor, _)| *floor != stop.floor) {
            for (floor, other) in &seen {
                let by = apart(&frame, other);
                assert!(by > 5.0, "{floor:?} and {:?}: {by}", stop.floor);
            }
            seen.push((stop.floor, frame));
        }
    }
    assert_eq!(seen.len(), 5);
}

#[test]
fn shut_the_halves_meet_with_no_gap() {
    // Just before the light comes, on a door: metal from side to side, darker only on the two
    // pixels along the crack, and lit even there.
    let f = drawn(Stop::nth(0).from - 0.5, (256, 512));
    let row = 300;
    let lit: Vec<u8> = (20..236).map(|x| f.pixel(x, row)[0]).collect();
    assert!(lit.iter().all(|v| *v > 20), "{lit:?}");
    let dark = lit.iter().filter(|v| **v < 52).count();
    assert!((1..=4).contains(&dark), "{dark} dark pixels: {lit:?}");
    // The shutter of a goods lift reaches the floor.
    let f = drawn(Stop::nth(0).from - 0.5, (512, 256));
    let bottom = (0.96 * 256.0) as i64;
    assert!((60..bottom).all(|y| f.pixel(256, y)[0] > 20));
}

#[test]
fn shut_half_open_and_open_are_three_pictures() {
    let parts = Stop::nth(0).from + OPENS;
    for size in SHAPES {
        let shut = drawn(parts - 0.01, size);
        let half = drawn(parts + 0.5 * SLIDE, size);
        let open = drawn(parts + SLIDE + 1.0, size);
        assert!(apart(&shut, &half) > 3.0, "{size:?}");
        assert!(apart(&half, &open) > 3.0, "{size:?}");
        // Half open, the outer part of the doors is still metal and as it was.
        let (w, h) = (i64::from(size.0), i64::from(size.1));
        let kept = if size.0 > size.1 {
            (w / 2, h / 4)
        } else {
            (w / 8, h / 2)
        };
        let (a, b) = (shut.pixel(kept.0, kept.1), half.pixel(kept.0, kept.1));
        assert!(
            a[0] > 20 && b[0] > 20 && a[0].abs_diff(b[0]) < 30,
            "{size:?}: {a:?} {b:?}"
        );
    }
}

#[test]
fn the_stranger_is_dark_against_the_hall_and_presses_the_button() {
    let parts = first_visit();
    // A door twice as tall as wide, and a narrow one, where the button is nearest the edge.
    for size in [(256, 512), (205, 512)] {
        let c = Canvas::new(size.0, size.1);
        let door = Doorway::on(&c);
        // A point in the stranger's own measure, on the picture.
        let at = |f: &Frame, x: f64, y: f64| {
            let (px, py) = (
                door.middle() + x * door.person(),
                door.bottom - y * door.person(),
            );
            f.pixel((px / c.px) as i64, (py / c.px) as i64)
        };
        let before = drawn(parts + 3.8, size);
        assert!(at(&before, 0.0, 0.4)[0] < 25, "the coat");
        assert!(at(&before, 0.0, 0.65)[0] < 25, "the head");
        assert!(at(&before, 0.18, 0.65)[0] > 90, "the hall beside it");
        // The hall is dim: nothing in the doorway passes half of full light by more than a hair.
        let below = ((door.top + 0.05) / c.px) as usize * size.0 as usize;
        let most = before.rgba.chunks_exact(4).skip(below).map(peak).max();
        assert!(most.unwrap() < 135, "{size:?}: {most:?}");
        let after = drawn(parts + 7.0, size);
        let button = Stranger::BUTTON;
        assert!(
            at(&after, button.0, button.1)[0] > at(&before, button.0, button.1)[0] + 40,
            "the button lights on {size:?}"
        );
    }
}

#[test]
fn nothing_is_white_and_no_large_part_is_bright() {
    let loud = AudioPulse {
        env: 1.0,
        bass: 1.0,
        beat_phase: 0.0,
        beat_hit: 1.0,
    };
    for size in SHAPES {
        let c = Canvas::new(size.0, size.1);
        for n in 0..ROUND {
            let from = Stop::nth(n).from;
            for into in [-1.0, 1.5, OPENS + 1.2, OPENS + 5.0, OPENS + 7.5] {
                for pulse in [AudioPulse::QUIET, loud] {
                    let f = draw(from + into, c, WHITE, pulse);
                    let most = f.rgba.chunks_exact(4).map(peak);
                    assert!(most.max().unwrap() <= 236, "stop {n} at {into}, {size:?}");
                    let pixels = f64::from(size.0 * size.1);
                    let bright = f
                        .rgba
                        .chunks_exact(4)
                        .filter(|p| p[0].min(p[1]).min(p[2]) > 200)
                        .count();
                    assert!(
                        (bright as f64) < 0.05 * pixels,
                        "stop {n} at {into}, {size:?}: {bright} near white"
                    );
                }
            }
        }
    }
}

#[test]
fn it_is_the_same_picture_twice_lights_every_shape_and_leaves_its_corners_black() {
    for size in SHAPES {
        for t in [0.0, Stop::nth(0).from + OPENS + 3.0, first_visit() + 3.0] {
            let f = drawn(t, size);
            assert_eq!(f, drawn(t, size), "{size:?} at {t}");
            assert_eq!((f.width, f.height), size);
            assert!(f.rgba.chunks_exact(4).any(|p| p[0] > 60), "{size:?} at {t}");
            let right = i64::from(size.0) - 1;
            for x in [0, right] {
                assert_eq!(f.pixel(x, 0), [0, 0, 0, 255], "{size:?} at {t}");
            }
        }
    }
    // Down to the smallest canvas there is.
    for size in [(2, 2), (2, 64), (64, 2)] {
        for t in [-100.0, 0.0, Stop::nth(1).from + OPENS + 3.0, 1.0e6] {
            assert!(drawn(t, size).is_consistent());
        }
    }
}

#[test]
fn nothing_jumps_where_one_part_of_a_stop_ends_and_the_next_begins() {
    let mut last = moment(-60.0);
    for i in 1..40_000 {
        let now = moment(f64::from(i) * 0.02 - 60.0);
        assert!((now.needle - last.needle).abs() < 0.01, "{last:?} {now:?}");
        assert!((now.open - last.open).abs() < 0.02, "{last:?} {now:?}");
        // What is behind the doors only changes while nobody sees it.
        assert!(now.floor == last.floor || (now.open, last.open) == (0.0, 0.0));
        last = now;
    }
    // In the pictures: the light coming and going, the doors parting and shut, a new turn.
    for n in [0, 1] {
        let stop = Stop::nth(n);
        for seam in [
            stop.from,
            stop.from + RUN,
            stop.from + OPENS,
            stop.leaves(),
            (n + 1) as f64 * EVERY,
        ] {
            let by = apart(
                &drawn(seam - 0.01, (120, 240)),
                &drawn(seam + 0.01, (120, 240)),
            );
            assert!(by < 0.5, "{by} at {seam}");
        }
    }
}

/// How often the light of one place rises by a twentieth or more in any one second, given its
/// light at `rate` pictures a second.
fn most_rises(lit: &[f64], rate: usize) -> usize {
    let (mut low, mut high, mut rising) = (lit[0], lit[0], false);
    let mut rises = Vec::new();
    for (i, &v) in lit.iter().enumerate() {
        if rising {
            high = high.max(v);
            if high - v >= 0.05 {
                (rising, low) = (false, v);
            }
        } else {
            low = low.min(v);
            if v - low >= 0.05 {
                (rising, high) = (true, v);
                rises.push(i);
            }
        }
    }
    let from = |i: &usize| rises.iter().filter(|r| (*i..i + rate).contains(r)).count();
    rises.iter().map(from).max().unwrap_or(0)
}

#[test]
fn at_speed_ten_no_place_gets_brighter_more_than_three_times_a_second() {
    const RATE: usize = 30;
    const PLACES: usize = 16;
    // The count itself sees a flicker of five a second.
    let flicker: Vec<f64> = (0..60).map(|i| f64::from(u8::from(i % 6 < 3))).collect();
    assert_eq!(most_rises(&flicker, RATE), 5);
    let visit = (0..ROUND)
        .find(|n| Stop::nth(*n).floor == Floor::Stranger)
        .unwrap();
    for (w, h) in [(64, 128), (128, 64)] {
        for n in [0, 1, 2, 3, visit] {
            let stop = Stop::nth(n);
            // From a second before the stop to a second after it, as the wall sees it.
            let frames = ((stop.leaves() - stop.from) / 10.0 * RATE as f64) as usize + 2 * RATE;
            let mut lit = vec![Vec::new(); PLACES * PLACES];
            for i in 0..frames {
                let f = drawn(stop.from - 10.0 + i as f64 * 10.0 / RATE as f64, (w, h));
                let (bw, bh) = (w as usize / PLACES, h as usize / PLACES);
                let mut sums = vec![0.0; PLACES * PLACES];
                for (at, p) in f.rgba.chunks_exact(4).enumerate() {
                    let (x, y) = (at % w as usize, at / w as usize);
                    sums[y / bh * PLACES + x / bw] += f64::from(peak(p));
                }
                for (place, sum) in lit.iter_mut().zip(sums) {
                    place.push(sum / (255.0 * (bw * bh) as f64));
                }
            }
            let worst = lit.iter().map(|l| most_rises(l, RATE)).max().unwrap();
            assert!(worst <= 3, "stop {n} on {w}x{h}: {worst} rises in a second");
        }
    }
}
