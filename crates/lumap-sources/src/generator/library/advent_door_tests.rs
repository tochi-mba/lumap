//! The door that counts to Christmas: how many shutters are open on a day, that every number
//! can be read, that nothing cuts at the hour or at midnight, and that nothing flashes,
//! whatever the music does.

use super::super::super::helpers::{render_tuned, Tuning};
use super::super::super::{render_live, render_sized};
use super::*;

const WHITE: [f32; 4] = [1.0; 4];
const KIND: GeneratorKind = GeneratorKind::AdventDoor;
/// Half past six in the evening, in seconds.
const EVENING: f64 = 18.5 * 3600.0;

/// `seconds` after midnight on a day of 2026.
fn on(month: u32, day: u32, seconds: f64) -> ShowHour {
    ShowHour {
        date: (2026, month, day),
        ..ShowHour::UNTOLD.with_seconds(seconds)
    }
}

/// The door as the show draws it: told the hour.
fn told(t: f64, (w, h): (u32, u32), hour: ShowHour) -> Frame {
    let tuning = Tuning {
        dial: None,
        hour: Some(hour),
    };
    render_tuned(KIND, t, WHITE, w, h, AudioPulse::QUIET, tuning)
}

/// Whether a pixel has a number's cream on it: neither paint has any blue to speak of.
fn cream(p: [u8; 4]) -> bool {
    p[2] > 100
}

/// The place each pixel of a picture is in, row by row.
fn places(w: u32, h: u32) -> Vec<Option<usize>> {
    let c = Canvas::new(w, h);
    let grid = Grid::of(&c);
    (0..h)
        .flat_map(|y| (0..w).map(move |x| (x, y)))
        .map(|(x, y)| {
            let (u, v) = c.uv(x, y);
            grid.cell(u * c.ax, v * c.ay)
        })
        .collect()
}

/// The days whose shutters are open in a picture: their numbers are gone from it.
fn open_days(f: &Frame) -> Vec<u32> {
    let shut = told(30.0, (f.width, f.height), on(11, 5, EVENING));
    let mut all = [0u32; SHUTTERS];
    let mut gone = [0u32; SHUTTERS];
    let pixels = shut.rgba.chunks_exact(4).zip(f.rgba.chunks_exact(4));
    for ((was, now), cell) in pixels.zip(places(f.width, f.height)) {
        let Some(cell) = cell else {
            continue;
        };
        if cream([was[0], was[1], was[2], was[3]]) {
            all[cell] += 1;
            if now[1] + 20 < was[1] {
                gone[cell] += 1;
            }
        }
    }
    let mut days: Vec<u32> = (0..SHUTTERS)
        .filter(|&cell| {
            assert!(all[cell] > 0, "shutter {} has a number", number(cell));
            gone[cell] * 2 > all[cell]
        })
        .map(number)
        .collect();
    days.sort_unstable();
    days
}

#[test]
fn as_many_are_open_as_days_have_come() {
    for size in [(181, 362), (341, 192), (256, 256)] {
        for day in [1, 15, 24] {
            let f = told(30.0, size, on(12, day, EVENING));
            let expected: Vec<u32> = (1..=day).collect();
            assert_eq!(open_days(&f), expected, "{day} December at {size:?}");
        }
        for (month, day) in [(11, 30), (12, 25), (12, 31), (1, 1), (7, 12)] {
            let f = told(30.0, size, on(month, day, EVENING));
            assert_eq!(open_days(&f), Vec::<u32>::new(), "{day}/{month}, {size:?}");
        }
    }
    // Today's opens a few seconds in: before that it is the days gone by alone.
    let size = (181, 362);
    let early = told(2.0, size, on(12, 15, EVENING));
    assert_eq!(open_days(&early).len(), 14);
    // Told nothing it is the fifteenth.
    let untold = render_sized(KIND, 30.0, WHITE, 181, 362);
    assert_eq!(open_days(&untold).len(), 15);
}

#[test]
fn every_shutter_has_its_own_number_big_enough_to_read() {
    let mut numbers: Vec<u32> = (0..SHUTTERS).map(number).collect();
    numbers.sort_unstable();
    assert_eq!(numbers, (1..=24).collect::<Vec<u32>>());
    for (w, h, grid) in [
        (181, 362, (4, 6)),
        (341, 192, (8, 3)),
        (256, 256, (6, 4)),
        (90, 720, (2, 12)),
    ] {
        let c = Canvas::new(w, h);
        let g = Grid::of(&c);
        assert_eq!((g.cols, g.rows), grid, "{w}x{h}");
        assert_eq!(g.cols * g.rows, SHUTTERS);
        // A stroke of a number is a tenth of a shutter wide: three pixels or more.
        assert!(0.1 * g.shutter().0 / c.px >= 3.0, "{w}x{h}");
        // And the number covers a good part of its shutter, on every one.
        let f = told(30.0, (w, h), on(11, 5, EVENING));
        let (mut lit, mut all) = ([0u32; SHUTTERS], [0u32; SHUTTERS]);
        for (p, cell) in f.rgba.chunks_exact(4).zip(places(w, h)) {
            if let Some(cell) = cell {
                all[cell] += 1;
                lit[cell] += u32::from(cream([p[0], p[1], p[2], p[3]]));
            }
        }
        for (cell, (lit, all)) in lit.into_iter().zip(all).enumerate() {
            let share = f64::from(lit) / f64::from(all);
            assert!(
                (0.05..0.45).contains(&share),
                "{} at {w}x{h}: {share}",
                number(cell)
            );
        }
    }
}

#[test]
fn it_draws_at_any_shape_the_same_each_time_with_black_between_and_no_white() {
    for (w, h) in [(341, 192), (181, 362), (256, 256), (900, 90), (2, 2)] {
        for t in [0.0, 3.0, 6.0, 30.0] {
            for day in [1, 24, 25] {
                for dial in [0.0, 1.0] {
                    let tuning = Tuning {
                        dial: Some(dial),
                        hour: Some(on(12, day, EVENING)),
                    };
                    let draw = || render_tuned(KIND, t, WHITE, w, h, AudioPulse::QUIET, tuning);
                    let f = draw();
                    assert_eq!((f.width, f.height), (w, h));
                    assert_eq!(f, draw(), "{w}x{h} at {t} s");
                    if w < 10 {
                        continue;
                    }
                    let parts = || f.rgba.chunks_exact(4).flat_map(|p| p[..3].iter().copied());
                    let brightest = parts().max().unwrap();
                    // It starts dim, but not black.
                    let least = if t > 0.0 { 60 } else { 8 };
                    assert!(
                        (least..=235).contains(&brightest),
                        "{brightest} at {w}x{h}, {t} s"
                    );
                    let mean = parts().map(f64::from).sum::<f64>() / f64::from(3 * w * h);
                    assert!(mean < 120.0, "{mean} at {w}x{h}, {t} s, the {day}th");
                    let black = f.rgba.chunks_exact(4).filter(|p| p[..3] == [0; 3]).count();
                    let share = black as f64 / f64::from(w * h);
                    assert!((0.05..0.6).contains(&share), "{share} black at {w}x{h}");
                    for (x, y) in [(0, 0), (w - 1, 0), (0, h - 1), (w / 2, 0), (0, h / 2)] {
                        let p = f.pixel(i64::from(x), i64::from(y));
                        assert_eq!(p[..3], [0, 0, 0], "the border at {x},{y} of {w}x{h}");
                    }
                }
            }
        }
    }
}

/// How bright each pixel is, 0 to 255.
fn lum(f: &Frame) -> Vec<f64> {
    f.rgba
        .chunks_exact(4)
        .map(|p| (f64::from(p[0]) + f64::from(p[1]) + f64::from(p[2])) / 3.0)
        .collect()
}

/// Pictures a second in the counts below.
const RATE: usize = 30;

/// The most times any one pixel gets brighter in any one second of `frames`: by 12 of 255 or
/// more, after it had got darker by as much.
fn most_rises(frames: &[Frame]) -> usize {
    const STEP: f64 = 12.0;
    let lit: Vec<Vec<f64>> = frames.iter().map(lum).collect();
    let mut worst = 0;
    for i in 0..lit[0].len() {
        let (mut low, mut high, mut rising) = (lit[0][i], lit[0][i], false);
        let mut rises = Vec::new();
        for (n, picture) in lit.iter().enumerate() {
            let v = picture[i];
            if rising {
                high = high.max(v);
                if high - v >= STEP {
                    (rising, low) = (false, v);
                }
            } else {
                low = low.min(v);
                if v - low >= STEP {
                    (rising, high) = (true, v);
                    rises.push(n);
                }
            }
        }
        for from in &rises {
            let within = rises.iter().filter(|n| (*from..from + RATE).contains(n));
            worst = worst.max(within.count());
        }
    }
    worst
}

/// What the music is doing at picture `i`.
type Music = fn(usize) -> AudioPulse;

/// A loud song at 210 beats a minute, the fastest lumap hears.
fn fast_song(i: usize) -> AudioPulse {
    let phase = (i as f64 / RATE as f64 * 210.0 / 60.0).fract();
    AudioPulse {
        env: 0.8,
        bass: 0.6,
        beat_phase: phase as f32,
        beat_hit: (-phase * 60.0 / 210.0 / 0.14).exp() as f32,
    }
}

/// No song: loud on a beat, loud off it, and nothing, two pictures of each.
fn wild(i: usize) -> AudioPulse {
    let level = if i / 2 % 3 == 2 { 0.0 } else { 1.0 };
    AudioPulse {
        env: level,
        bass: level,
        beat_phase: 0.0,
        beat_hit: if i / 2 % 3 == 0 { 1.0 } else { 0.0 },
    }
}

/// `seconds` of the look from `begin` on its own clock at `speed`, on the 15th from `from`
/// seconds after midnight.
fn run(speed: f64, begin: f64, from: f64, seconds: usize, music: Music) -> Vec<Frame> {
    (0..seconds * RATE)
        .map(|i| {
            let now = i as f64 / RATE as f64;
            let tuning = Tuning {
                dial: None,
                hour: Some(on(12, 15, from + now)),
            };
            render_tuned(KIND, begin + now * speed, WHITE, 60, 120, music(i), tuning)
        })
        .collect()
}

#[test]
fn no_place_gets_brighter_more_than_twice_a_second() {
    // The rule is three; the look is drawn to keep one in hand.
    let six = 18.0 * 3600.0;
    let songs: [(&str, Music); 3] = [
        ("silence", |_| AudioPulse::QUIET),
        ("a fast song", fast_song),
        ("nonsense", wild),
    ];
    for speed in [1.0, 4.0, 10.0] {
        for (name, music) in songs {
            // Started in the middle of an hour, and at every stage of the striking of one.
            for from in [EVENING, six, six + 1.0, six + 2.0, six + 3.6, six + 7.0] {
                let n = most_rises(&run(speed, 0.0, from, 3, music));
                assert!(
                    (1..=2).contains(&n),
                    "{n} at speed {speed} from {from}, {name}"
                );
            }
        }
        let striking = most_rises(&run(speed, 60.0, six - 1.0, 11, wild));
        assert!(
            (1..=2).contains(&striking),
            "{striking} as the hour strikes"
        );
    }
}

#[test]
fn no_music_makes_the_open_scenes_flash() {
    // Minutes in, nothing else moves at speed 0: whatever the pulse does is not one rise.
    for music in [fast_song as Music, wild] {
        let frames = run(0.0, 300.0, EVENING, 3, music);
        assert!(frames.windows(2).any(|w| w[0] != w[1]), "it does answer");
        assert_eq!(most_rises(&frames), 0);
    }
}

#[test]
fn dragging_the_lamp_from_end_to_end_does_not_flash() {
    // Minutes in, right across in a second and back in the next.
    let frames: Vec<Frame> = (0..2 * RATE)
        .map(|i| {
            let at = i as f32 / RATE as f32;
            let tuning = Tuning {
                dial: Some(if at < 1.0 { at } else { 2.0 - at }),
                hour: Some(on(12, 24, EVENING)),
            };
            let t = 200.0 + f64::from(at);
            render_tuned(KIND, t, WHITE, 60, 120, AudioPulse::QUIET, tuning)
        })
        .collect();
    assert!(most_rises(&frames) <= 1);
    // It does change the light: warmer is less blue.
    let blue = |f: &Frame| -> u64 { f.rgba.chunks_exact(4).map(|p| u64::from(p[2])).sum() };
    assert!(blue(&frames[0]) > blue(&frames[RATE]) + blue(&frames[RATE]) / 5);
}

/// The most a pixel changes from one picture to the next.
fn step(a: &Frame, b: &Frame) -> f64 {
    let sum: f64 = lum(a).iter().zip(lum(b)).map(|(x, y)| (x - y).abs()).sum();
    sum / f64::from(a.width * a.height)
}

#[test]
fn nothing_cuts_at_the_hour_or_at_midnight() {
    let size = (90, 180);
    // Just before an hour and just after it.
    let hour = 18.0 * 3600.0;
    let before = told(300.0, size, on(12, 15, hour - 0.01));
    assert!(step(&before, &told(300.0, size, on(12, 15, hour + 0.01))) < 1.0);
    // Midnight, as it starts, between two of the days and as it ends.
    for ((m0, d0), (m1, d1)) in [
        ((11, 30), (12, 1)),
        ((12, 14), (12, 15)),
        ((12, 24), (12, 25)),
    ] {
        let last = told(300.0, size, on(m0, d0, 86_399.99));
        let next = told(300.0, size, on(m1, d1, 0.01));
        let apart = step(&last, &next);
        assert!(apart < 1.5, "{apart} from {d0}/{m0} to {d1}/{m1}");
        // Before the first no shutter stands off, so none lights up as the first begins.
        if d1 == 1 {
            let (was, now) = (lum(&last), lum(&next));
            let most = was.iter().zip(&now).map(|(a, b)| b - a).fold(0.0, f64::max);
            assert!(most < 40.0, "{most} as December begins");
        }
    }
    // The hour does shut it and open it again.
    let knocking = told(300.0, size, on(12, 15, hour + 3.5));
    assert_eq!(open_days(&knocking).len(), 14);
    let opened = told(300.0, size, on(12, 15, hour + 10.0));
    assert_eq!(open_days(&opened).len(), 15);
}

#[test]
fn it_comes_up_softly_and_the_open_scenes_swell_on_the_beat() {
    let sum = |f: &Frame| lum(f).iter().sum::<f64>();
    let start = render_sized(KIND, 0.0, WHITE, 90, 180);
    let up = render_sized(KIND, 1.6, WHITE, 90, 180);
    assert!(sum(&start) > 0.0 && sum(&start) < 0.1 * sum(&up));
    let between = AudioPulse {
        env: 0.8,
        bass: 0.6,
        beat_phase: 0.5,
        beat_hit: 0.0,
    };
    let on_beat = AudioPulse {
        beat_phase: 0.0,
        beat_hit: 1.0,
        ..between
    };
    let live = |t, pulse| render_live(KIND, t, WHITE, 90, 180, pulse);
    assert!(sum(&live(30.0, on_beat)) > 1.02 * sum(&live(30.0, between)));
    // Not while it is starting, when today's is still knocking.
    assert_eq!(live(3.0, on_beat), live(3.0, between));
}

#[test]
fn a_size_drawn_before_is_not_worked_out_again() {
    let mut kept = Vec::new();
    let c = Canvas::new(37, 53);
    let first = kept_in(&mut kept, &c);
    assert_eq!((first.w, first.h, first.grid), (37, 53, Grid::of(&c)));
    let other = kept_in(&mut kept, &Canvas::new(53, 37));
    assert_eq!((other.w, other.h), (53, 37));
    assert!(Arc::ptr_eq(&first, &kept_in(&mut kept, &c)));
    // Many sizes one after another: only the last few are kept.
    for i in 0..12 {
        let _ = kept_in(&mut kept, &Canvas::new(38 + i, 53));
        assert!(kept.len() <= KEPT);
    }
    assert!(!Arc::ptr_eq(&first, &kept_in(&mut kept, &c)));
}
