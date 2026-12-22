//! Tests of *Midnight over the shelf* ([`super`]).

use super::super::super::{render_live, render_sized, GeneratorSource};
use super::*;
use crate::timepiece::DEFAULT_SUN;
use crate::{FrameSource, SongPlace};
use lumap_core::project::SourceKind;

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
    // However the dial is set, those by the look's clock are two seconds of it apart or more.
    for m in 0..1440 {
        let p = pace(f64::from(m) * 60.0, 2.0);
        assert!(p.finale.is_some() || p.every >= 2.0, "{m}: {p:?}");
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
fn a_second_round_every_change_of_pace_is_dark_wherever_the_dial_is() {
    // Every ten minutes from eleven to midnight, and the end of the finale: two bursts of
    // different paces are never lit within a second of each other.
    let changes = (1..=6).map(|tenth| 23.0 * HOUR + 600.0 * f64::from(tenth));
    for change in changes.chain([FINALE]) {
        for hundredth in -49..=49 {
            let clock = LEAD + change + f64::from(hundredth) * 0.01;
            for dial in 2..=60 {
                let p = pace(clock, f64::from(dial));
                assert_eq!(p.light, 0.0, "{clock} s, {dial} apart: {p:?}");
            }
        }
    }
}

/// When each burst starts over `secs` seconds with the look at `speed` and its dial at its
/// least, `clock` giving the seconds since midnight.
fn starts(secs: f64, speed: f64, clock: impl Fn(f64) -> f64) -> Vec<f64> {
    let step = 0.02;
    let (mut starts, mut seen) = (Vec::new(), std::collections::BTreeSet::new());
    for i in 0..(secs / step) as i64 {
        let now = i as f64 * step;
        for r in in_the_air(now * speed + 100.0137, 2.0, Some(clock(now))) {
            let ran = if r.train == 0 { step * speed } else { step };
            let new = (0.0..ran).contains(&r.age) && r.light > 0.02;
            if new && seen.insert((r.train, r.nth)) {
                starts.push(now);
            }
        }
    }
    starts
}

/// Fails if two bursts start less than a second apart (to a step of [`starts`]).
fn assert_a_second_apart(starts: &[f64], what: &str) {
    for two in starts.windows(2) {
        assert!(two[1] - two[0] > 0.97, "{two:?} {what}");
    }
}

#[test]
fn no_two_bursts_start_within_a_second() {
    // From before eleven to after midnight, the dial at its least, as fast as it goes.
    for speed in [1.0, FASTEST] {
        let all = starts(4000.0, speed, |now| 22.98 * HOUR + now);
        assert!(all.len() > 1000, "{}", all.len());
        assert_a_second_apart(&all, &format!("at speed {speed}"));
    }
    assert!((f64::from(KIND.fastest_safe_speed()) - FASTEST).abs() < 1e-6);
}

#[test]
fn a_clock_put_forward_or_back_an_hour_fires_no_volley() {
    // Two in the morning becomes three, three becomes two, and where the clocks change at
    // midnight: a minute before each to a minute after.
    for (from, to, strikes) in [
        (2.0, 3.0, 3),
        (3.0, 2.0, 2),
        (24.0, 1.0, 1),
        (24.0, 23.0, 11),
    ] {
        let clock = |now: f64| {
            if now < 60.0 {
                from * HOUR - 60.0 + now
            } else {
                to * HOUR + now - 60.0
            }
        };
        let what = format!("from {from} to {to}");
        assert_a_second_apart(&starts(120.0, FASTEST, clock), &what);
        let mut struck = std::collections::BTreeSet::new();
        for i in 0..1200 {
            let up = in_the_air(0.0, 8.0, Some(clock(f64::from(i) * 0.1)));
            struck.extend(up.iter().filter(|r| r.train > 0).map(|r| r.nth));
        }
        assert_eq!(struck.len(), strikes, "{what}");
    }
}

#[test]
fn no_song_brings_the_bursts_closer_together() {
    // A song of 210 beats a minute (the most the beat finder reports) and one far past it
    // starts half a second in, jumps and ends: in the finale, near midnight and in the day,
    // the pictures are those of a room with no song.
    for bpm in [210.0, 360.0] {
        for clock in [60.0, 23.95 * HOUR, 15.5 * HOUR] {
            let mut alone = GeneratorSource::new(KIND, 1.5, WHITE).with_dial(Some(0.0), 0);
            let mut held = GeneratorSource::new(KIND, 1.5, WHITE)
                .with_dial(Some(0.0), 0)
                .with_beats_per_cycle(Some(1.0));
            (alone.size, held.size) = ((32, 32), (32, 32));
            for i in 0..45 {
                let now = f64::from(i) / 15.0;
                let beats = now * bpm / 60.0 + if now > 1.5 { 77.3 } else { 0.0 };
                let playing = (0.5..2.5).contains(&now);
                held.set_song_place(playing.then_some(SongPlace { beats, bpm }));
                for g in [&mut alone, &mut held] {
                    g.set_hour(Some(at(clock + now)));
                }
                let (a, b) = (alone.frame(200.0 + now), held.frame(200.0 + now));
                assert_eq!(a.unwrap(), b.unwrap(), "{bpm} at {clock}, {now} s in");
            }
        }
    }
}

#[test]
fn a_wash_comes_up_softly_and_is_never_over_a_quarter_of_full_light() {
    assert_eq!(wash(0.0), 0.0);
    assert_eq!(wash(LIFE), 0.0);
    let ages = || (0..320).map(|i| f64::from(i) * 0.01);
    assert!(ages().all(|age| (0.0..=0.25).contains(&wash(age))));
    // A third of a second from dark to its brightest, even at its fastest.
    let full = ages().find(|age| wash(*age) >= WASH - 1e-12).unwrap();
    assert!(full / FASTEST >= 0.33, "{full}");
}

/// Pictures a second in the tests that count rises.
const RATE: usize = 30;

/// How bright each of 8 by 8 places of a 64 by 64 picture is.
fn places(f: &Frame) -> Vec<f64> {
    let mut lit = vec![0.0; 64];
    for y in 0..64 {
        for x in 0..64 {
            let p = f.pixel(x, y);
            let brightest = f64::from(p[0].max(p[1]).max(p[2]));
            lit[(y / 8 * 8 + x / 8) as usize] += brightest / 255.0 / 64.0;
        }
    }
    lit
}

/// How often the places of `pictures` brighten by `step` of full light or more: in all, and
/// the most one place does in any second.
fn rises(pictures: &[Vec<f64>], step: f64) -> (usize, usize) {
    let (mut all, mut most) = (0, 0);
    for place in 0..64 {
        // A rise is `step` up from the lowest since the last fall as big.
        let (mut low, mut high, mut rising) = (pictures[0][place], 0.0_f64, false);
        let mut at: Vec<usize> = Vec::new();
        for (i, v) in pictures.iter().map(|p| p[place]).enumerate() {
            if rising {
                high = high.max(v);
                if high - v >= step {
                    (rising, low) = (false, v);
                }
            } else {
                low = low.min(v);
                if v - low >= step {
                    (rising, high) = (true, v);
                    at.push(i);
                }
            }
        }
        all += at.len();
        for first in &at {
            let second = *first..*first + RATE;
            most = most.max(at.iter().filter(|&i| second.contains(i)).count());
        }
    }
    (all, most)
}

#[test]
fn no_place_on_the_wall_brightens_more_than_three_times_a_second_in_the_finale() {
    let pictures: Vec<_> = (0..8 * RATE)
        .map(|i| {
            let clock = i as f64 / RATE as f64;
            places(&drawn(200.0 + FASTEST * clock, 64, Some(0.0), 60.0 + clock))
        })
        .collect();
    let (all, most) = rises(&pictures, 0.1);
    assert!(all > 4, "the finale does light the wall: {all}");
    assert!(most <= 2, "{most} in a second");
}

#[test]
fn dragging_the_dial_end_to_end_in_a_second_flashes_nothing() {
    // Minutes into the show, by the way the app sets it, every frame or a few times a second,
    // in the day and in the finale, with a song it is asked to keep to.
    for (frames_a_step, clock) in [(1, None), (7, None), (1, Some(60.0))] {
        let look = |dial: f64| SourceKind::Generator {
            pattern: KIND,
            speed: 1.5,
            color: WHITE,
            audio_reactive: true,
            beats_per_cycle: Some(1.0),
            dial: Some(dial as f32),
            restart_token: 0,
        };
        let mut g = GeneratorSource::new(KIND, 1.5, WHITE).with_dial(Some(0.0), 0);
        g.size = (64, 64);
        let mut pictures = Vec::new();
        for i in 0..4 * RATE {
            let now = i as f64 / RATE as f64;
            // Up from the first second to the second.
            let moved = i.saturating_sub(RATE).min(RATE) / frames_a_step * frames_a_step;
            FrameSource::configure(&mut g, &look(moved as f64 / RATE as f64));
            g.set_song_place(Some(SongPlace {
                beats: now * 3.5,
                bpm: 210.0,
            }));
            g.set_hour(clock.map(|c| at(c + now)));
            pictures.push(places(&g.frame(200.0 + now).unwrap()));
        }
        // Half the step that counts as a flash.
        let (all, most) = rises(&pictures, 0.05);
        assert!(all > 0, "it lights the wall");
        assert!(most <= 2, "{most} in a second, {frames_a_step} {clock:?}");
    }
}

#[test]
fn it_starts_dim_and_comes_up_softly() {
    let first = render_sized(KIND, 0.0, WHITE, 64, 64);
    assert!(brightest(&first) > 4, "not an empty wall");
    let most = places(&first).into_iter().fold(0.0, f64::max);
    assert!(most < 0.15, "{most}");
}

#[test]
fn nothing_is_pure_white_and_most_of_the_wall_stays_dark() {
    let quiet = render_sized(KIND, 1.0, WHITE, 256, 256);
    assert!(brightest(&quiet) > 100, "a burst mid-bloom");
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
        // The heart of a burst, where sparks lie over each other, is near white: a speck.
        let white = |p: &&[u8]| p[..3].iter().all(|part| *part > 200);
        let share = f.rgba.chunks_exact(4).filter(white).count() as f64 / f64::from(128 * 128);
        assert!(share < 0.01, "{share} of the wall is near white at {t} s");
    }
    // Between two rockets there is nothing at all.
    assert_eq!(brightest(&render_sized(KIND, 4.0, WHITE, 64, 64)), 0);
}

#[test]
fn it_is_drawn_on_any_shape_the_same_each_time_and_ends_in_black() {
    for (w, h) in [(256, 256), (362, 91), (120, 300), (2, 2)] {
        for t in [0.0, 1.0, 8.2] {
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
            let f = render_sized(KIND, 1.0, WHITE, w, h);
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
fn the_song_brightens_the_sparks() {
    let loud = AudioPulse {
        bass: 1.0,
        ..AudioPulse::QUIET
    };
    let sum = |f: &Frame| -> u64 { f.rgba.iter().map(|b| u64::from(*b)).sum() };
    let still = render_sized(KIND, 1.0, WHITE, 96, 96);
    assert!(sum(&render_live(KIND, 1.0, WHITE, 96, 96, loud)) > sum(&still));
}
