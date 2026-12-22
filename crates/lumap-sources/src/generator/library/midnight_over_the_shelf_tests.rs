//! Tests of *Midnight over the shelf* ([`super`]).

use super::super::super::{render_live, render_sized, GeneratorSource};
use super::*;
use crate::timepiece::DEFAULT_SUN;
use crate::FrameSource;

const KIND: GeneratorKind = GeneratorKind::MidnightOverTheShelf;
const WHITE: [f32; 4] = [1.0; 4];
/// The fastest its clock ever runs by its speed (`flashing.rs` in `lumap-core`).
const FASTEST: f64 = 1.5;

/// The March equinox at `seconds` since midnight.
fn at(seconds: f64) -> ShowHour {
    ShowHour {
        seconds: seconds.rem_euclid(DAY),
        date: (2026, 3, 20),
        sun: DEFAULT_SUN,
    }
}

/// The rockets at `t` with the dial at `dial`, told `seconds` since midnight.
fn drawn(t: f64, side: u32, dial: Option<f32>, seconds: f64) -> Frame {
    let c = Canvas::new(side, side);
    light(t, c, WHITE, AudioPulse::QUIET, dial, Some(at(seconds)))
}

fn brightest(f: &Frame) -> u8 {
    let parts = f.rgba.chunks_exact(4).flat_map(|p| p[..3].iter().copied());
    parts.max().unwrap()
}

fn black_share(f: &Frame) -> f64 {
    let black = |p: &&[u8]| p[..3] == [0, 0, 0];
    f.rgba.chunks_exact(4).filter(black).count() as f64 / f64::from(f.width * f.height)
}

#[test]
fn at_twelve_twelve_rockets_go_up() {
    // The clock runs from twelve, and what is counted is the picture: a rocket passing a band
    // a little above the bottom edge, where no burst reaches and no wash is this bright.
    let (mut launches, mut passing) = (0, false);
    for i in 0..420 {
        let t = f64::from(i) / 20.0;
        let f = drawn(t, 128, None, 12.0 * HOUR + t);
        let lit = (105..113).any(|y| (0..128).any(|x| f.pixel(x, y)[0] > 80));
        launches += u32::from(lit && !passing);
        passing = lit;
    }
    assert_eq!(launches, 12);
}

#[test]
fn the_source_the_show_runs_draws_for_its_dial_and_the_hour() {
    // Ten seconds into the strike of twelve, and with the dial moved, through the real source.
    let noon = at(12.0 * HOUR + 10.0);
    let mut source = GeneratorSource::new(KIND, 1.0, WHITE);
    source.set_hour(Some(noon));
    let c = Canvas::new(256, 256);
    let quiet = AudioPulse::QUIET;
    assert_eq!(
        *source.frame(10.0).unwrap(),
        light(10.0, c, WHITE, quiet, None, Some(noon))
    );
    let mut fast = GeneratorSource::new(KIND, 1.0, WHITE).with_dial(Some(0.0), 0);
    let often = fast.frame(4.0).unwrap();
    assert_eq!(*often, light(4.0, c, WHITE, quiet, Some(0.0), None));
    assert_ne!(*often, render_sized(KIND, 4.0, WHITE, 256, 256));
}

#[test]
fn it_strikes_the_hour_as_a_clock_does() {
    for (hour, times) in [(0, 12), (1, 1), (11, 11), (12, 12), (13, 1), (23, 11)] {
        assert_eq!(strokes(hour), times, "{hour}");
        // Every rocket of the strike is seen once, and none after it.
        let mut seen = std::collections::BTreeSet::new();
        for i in 0..2400 {
            let s = hour as f64 * HOUR + f64::from(i) * 0.05;
            let up = in_the_air(0.0, 8.0, Some(s));
            seen.extend(up.iter().filter(|r| r.train > 0).map(|r| (r.train, r.nth)));
        }
        assert_eq!(seen.len() as i64, times, "{hour}");
    }
}

#[test]
fn from_eleven_they_come_faster_every_ten_minutes_until_the_finale() {
    let every = |clock: f64| pace(clock, 8.0).every;
    let gaps: Vec<f64> = (0..6)
        .map(|m| every(23.0 * HOUR + 300.0 + 600.0 * f64::from(m)))
        .collect();
    assert!(gaps[0] < 8.0, "{gaps:?}");
    assert!(gaps.windows(2).all(|g| g[1] < g[0]), "{gaps:?}");
    assert_eq!(every(60.0), FINALE_EVERY);
    assert!(FINALE_EVERY < gaps[5]);
    // Two minutes of it, and then as before.
    assert_eq!(every(LEAD + FINALE - 1.0), FINALE_EVERY);
    assert_eq!(every(LEAD + FINALE + 1.0), 8.0);
    assert_eq!(every(15.5 * HOUR), 8.0);
    // Every distance is a whole or a half second of the look's clock: a beat of the song.
    for gap in gaps {
        assert_eq!((gap * 2.0).fract(), 0.0);
    }
}

#[test]
fn the_pace_changes_only_while_its_rockets_are_dark() {
    // An hour before midnight to a quarter past it, in fiftieths of a second.
    let mut before = pace(22.9 * HOUR, 8.0);
    for i in 1..243_000 {
        let now = pace(22.9 * HOUR + f64::from(i) * 0.02, 8.0);
        assert!((now.light - before.light).abs() < 0.02, "{i}: a cut");
        if now.every != before.every {
            assert!(now.light < 0.01 && before.light < 0.01, "{i}: a jump");
        }
        before = now;
    }
}

#[test]
fn never_more_than_two_bursts_start_in_any_second() {
    // From before eleven to after midnight, the dial at its least and the look at its fastest.
    for speed in [1.0, FASTEST] {
        let step = 0.02;
        let mut starts: Vec<f64> = Vec::new();
        for i in 0..200_000 {
            let clock = f64::from(i) * step;
            let up = in_the_air(clock * speed + 0.0137, 2.0, Some(22.98 * HOUR + clock));
            for r in up {
                let ran = if r.train == 0 { step * speed } else { step };
                if (0.0..ran).contains(&r.age) && r.light > 0.02 {
                    starts.push(clock);
                }
            }
        }
        assert!(starts.len() > 1000, "{}", starts.len());
        for three in starts.windows(3) {
            assert!(three[2] - three[0] >= 1.0, "{three:?} at speed {speed}");
        }
    }
}

#[test]
fn a_wash_comes_up_softly_and_is_never_over_a_quarter_of_full_light() {
    assert_eq!(wash(0.0), 0.0);
    assert_eq!(wash(LIFE), 0.0);
    let ages = || (0..320).map(|i| f64::from(i) * 0.01);
    assert!(ages().all(|age| (0.0..=0.25).contains(&wash(age))));
    // At least a fifth of a second from dark to its brightest, even at its fastest.
    let full = ages().find(|age| wash(*age) >= WASH - 1e-12).unwrap();
    assert!(full / FASTEST >= 0.2 - 1e-9, "{full}");
}

#[test]
fn no_place_on_the_wall_brightens_more_than_three_times_a_second_in_the_finale() {
    // Four seconds of the finale at the look's fastest: how bright each of 8 by 8 places is.
    const RATE: usize = 30;
    let mut places = vec![Vec::new(); 64];
    for i in 0..4 * RATE {
        let clock = i as f64 / RATE as f64;
        let f = drawn(200.0 + FASTEST * clock, 64, Some(0.0), 60.0 + clock);
        for (n, place) in places.iter_mut().enumerate() {
            let (left, top) = ((n % 8 * 8) as i64, (n / 8 * 8) as i64);
            let mut sum = 0.0;
            for y in top..top + 8 {
                for x in left..left + 8 {
                    let p = f.pixel(x, y);
                    sum += f64::from(p[0].max(p[1]).max(p[2])) / 255.0;
                }
            }
            place.push(sum / 64.0);
        }
    }
    let mut all = 0;
    for place in &places {
        // A rise is a tenth of full light up from the lowest since the last fall as big.
        let (mut low, mut high, mut rising) = (place[0], place[0], false);
        let mut rises: Vec<usize> = Vec::new();
        for (i, &v) in place.iter().enumerate() {
            if rising {
                high = high.max(v);
                if high - v >= 0.1 {
                    (rising, low) = (false, v);
                }
            } else {
                low = low.min(v);
                if v - low >= 0.1 {
                    (rising, high) = (true, v);
                    rises.push(i);
                }
            }
        }
        all += rises.len();
        for four in rises.windows(4) {
            assert!(four[3] - four[0] >= RATE, "{four:?}");
        }
    }
    assert!(all > 4, "the finale does light the wall: {all}");
}

#[test]
fn nothing_is_pure_white_and_most_of_the_wall_stays_dark() {
    let quiet = render_sized(KIND, 0.0, WHITE, 256, 256);
    assert!(brightest(&quiet) > 100, "a burst mid-bloom to start with");
    assert!(black_share(&quiet) > 0.4, "{}", black_share(&quiet));
    for i in 0..40 {
        let t = f64::from(i) * 0.37;
        // The finale, with the loudest music there is.
        let loud = AudioPulse {
            env: 1.0,
            bass: 1.0,
            beat_phase: 0.0,
            beat_hit: 1.0,
        };
        let c = Canvas::new(128, 128);
        let f = light(100.0 + t, c, WHITE, loud, None, Some(at(40.0 + t)));
        assert!(brightest(&f) <= 230, "{} at {t} s", brightest(&f));
        let bright = |p: &&[u8]| p[..3].iter().any(|part| *part > 128);
        let share = f.rgba.chunks_exact(4).filter(bright).count() as f64 / f64::from(128 * 128);
        assert!(share < 0.2, "{share} of the wall is bright at {t} s");
    }
    // Between two rockets there is nothing at all.
    assert_eq!(brightest(&render_sized(KIND, 4.0, WHITE, 64, 64)), 0);
}

#[test]
fn it_is_drawn_on_any_shape_the_same_each_time_and_ends_in_black() {
    for (w, h) in [(256, 256), (362, 91), (120, 300), (2, 2)] {
        for t in [0.0, 5.8, 7.5] {
            let c = Canvas::new(w, h);
            let show = |seconds| light(t, c, WHITE, AudioPulse::QUIET, None, Some(at(seconds)));
            for seconds in [40_000.0, 23.7 * HOUR, 43_210.0, 60.0] {
                let f = show(seconds);
                assert_eq!((f.width, f.height), (w, h));
                assert_eq!(f, show(seconds), "{w}x{h} at {t} s");
                let (right, bottom) = (i64::from(w) - 1, i64::from(h) - 1);
                let dark = |x, y| f.pixel(x, y)[..3] == [0, 0, 0];
                assert!((0..=right).all(|x| dark(x, 0) && dark(x, bottom)));
                assert!((0..=bottom).all(|y| dark(0, y) && dark(right, y)));
            }
        }
        if w > 2 {
            let f = render_sized(KIND, 0.0, WHITE, w, h);
            assert!(brightest(&f) > 100, "{w}x{h}: {}", brightest(&f));
        }
    }
}

#[test]
fn a_clock_held_on_the_hour_still_has_its_steady_rockets() {
    // A clock that stands still strikes nothing, and the wall does not go dark for it.
    for t in [0.0, 6.2, 7.6, 31.9] {
        assert_eq!(
            drawn(t, 64, None, 12.0 * HOUR),
            render_sized(KIND, t, WHITE, 64, 64),
            "{t}"
        );
    }
    assert_eq!(in_the_air(0.0, 8.0, Some(12.0 * HOUR)).len(), 1);
}

#[test]
fn the_song_brightens_the_sparks_and_the_bursts_fall_on_its_beats() {
    let loud = AudioPulse {
        bass: 1.0,
        ..AudioPulse::QUIET
    };
    let sum = |f: &Frame| -> u64 { f.rgba.iter().map(|b| u64::from(*b)).sum() };
    let still = render_sized(KIND, 0.0, WHITE, 96, 96);
    assert!(sum(&render_live(KIND, 0.0, WHITE, 96, 96, loud)) > sum(&still));
    // A beat is half a second of the look's clock, and every burst is on one.
    let (seconds, beats) = KIND.cycle().unwrap();
    let beat = seconds / beats;
    for every in [2.0, 8.0, 60.0] {
        for i in 0..200 {
            let t = f64::from(i) * 0.7;
            for r in in_the_air(t, every, None) {
                let burst = (t - r.age) / beat;
                assert!((burst - burst.round()).abs() < 1e-6, "{burst}");
            }
        }
    }
}
