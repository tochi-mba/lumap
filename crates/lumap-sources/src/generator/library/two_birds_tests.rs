//! Tests of *Two birds on a wire* ([`super`]).

use super::*;
use crate::generator::helpers::{render_tuned, Tuning};
use crate::generator::{render_live, render_sized, GeneratorSource};
use crate::FrameSource;
use lumap_core::project::SourceKind;

const KIND: GeneratorKind = GeneratorKind::TwoBirds;
const WHITE: [f32; 4] = [1.0; 4];
/// A wide, a tall and a square picture.
const SHAPES: [(u32, u32); 3] = [(341, 192), (120, 213), (256, 256)];

/// When an evening of `minutes` has its last shuffle behind it, in seconds.
fn over_at(minutes: f64) -> f64 {
    slots_in(minutes) as f64 * SLOT
}

/// How far apart the birds stand `t` seconds into an evening, in bird sizes.
fn gap(c: &Canvas, t: f64, minutes: f64) -> f64 {
    let place = Place::on(c, &evening(t, minutes));
    (place.x[SHY] - place.x[BOLD]) / place.size
}

/// The light of a whole picture, its reds added up.
fn light(f: &Frame) -> f64 {
    f.rgba.chunks_exact(4).map(|p| f64::from(p[0])).sum()
}

fn quiet(t: f64, (w, h): (u32, u32), minutes: f64) -> Frame {
    draw_over(t, Canvas::new(w, h), WHITE, AudioPulse::QUIET, minutes)
}

#[test]
fn the_gap_only_ever_closes_until_they_touch_and_stay() {
    for (w, h) in SHAPES {
        let c = Canvas::new(w, h);
        for minutes in [2.0, MINUTES, 120.0] {
            let end = over_at(minutes);
            assert!((end - minutes * 60.0).abs() < SLOT, "{minutes} minutes");
            assert!(gap(&c, 0.0, minutes) > 5.0, "far apart to start with");
            let half_way = gap(&c, 0.5 * end, minutes);
            assert!(half_way > TOUCH + 1.0 && half_way < gap(&c, 0.0, minutes) - 1.0);
            let mut last = gap(&c, 0.0, minutes);
            let looks = 4000;
            for i in 1..=looks {
                let now = gap(&c, 1.2 * end * f64::from(i) / f64::from(looks), minutes);
                assert!(
                    now <= last + 1e-9,
                    "{minutes} minutes, {i}: {last} to {now}"
                );
                assert!(now >= TOUCH - 1e-9, "never through each other");
                last = now;
            }
            assert!((last - TOUCH).abs() < 1e-9, "they touch: {last}");
            assert!(gap(&c, end - 0.7 * SLOT, minutes) > TOUCH, "and not before");
        }
    }
}

#[test]
fn both_pairs_of_feet_stay_on_the_wire_while_it_sags() {
    for (w, h) in SHAPES {
        let c = Canvas::new(w, h);
        let mut middle = Vec::new();
        for share in [0.0, 0.5, 1.0, 1.1] {
            // At 1.0 they touch; just after it they have settled, and the wire hangs lower.
            let t = share * over_at(2.0);
            let place = Place::on(&c, &evening(t, 2.0));
            let f = quiet(t, (w, h), 2.0);
            // The lowest light in the column of each foot is the wire: nothing of a bird hangs
            // under it there, and no foot is above it with nothing to stand on.
            for (x, y) in place.feet(BOLD).into_iter().chain(place.feet(SHY)) {
                let column = ((x + 0.5 * c.ax) / c.px) as i64;
                let foot = (y + 0.5 * c.ay) / c.px;
                let lowest = (0..i64::from(h))
                    .rev()
                    .find(|&row| f.pixel(column, row)[0] > 20)
                    .unwrap();
                let off = (lowest as f64 + 0.5 - foot).abs();
                assert!(off <= 3.0, "{w}x{h} at {share}: {off} pixels off the wire");
            }
            middle.push(place.wire(0.0));
        }
        assert!(middle.windows(2).all(|p| p[1] > p[0]), "{middle:?}");
    }
}

#[test]
fn never_two_things_at_once_and_every_pose_is_seen() {
    for minutes in [2.0, MINUTES] {
        let slots = slots_in(minutes);
        for i in 0..(slots * 16) {
            let t = i as f64 * SLOT / 16.0;
            let (e, next) = (evening(t, minutes), evening(t + 0.1, minutes));
            let posing = e.pose.iter().filter(|p| **p != REST).count();
            let moving = (0..2).filter(|&w| e.gone[w] != next.gone[w]).count();
            assert!(posing + moving <= 1, "{minutes} minutes, {t} s: {e:?}");
        }
        // The one who has just shuffled looks somewhere else.
        for k in 0..SHUFFLES - 1 {
            let after = act(shuffle_slot(k, slots) + 1, slots);
            assert_eq!(after, Some((mover(k), AWAY)));
        }
    }
    let slots = slots_in(MINUTES);
    for who in [BOLD, SHY] {
        for what in [AT_OTHER, AWAY, LOOK_UP, PREEN] {
            assert!(
                (0..slots).any(|n| act(n, slots) == Some((who, what))),
                "{who} never does {what:?}"
            );
        }
    }
    let pauses = (0..slots).filter(|n| act(*n, slots).is_none()).count() as i64;
    assert!(pauses > slots / 4, "long pauses: {pauses} of {slots}");
}

#[test]
fn one_falls_asleep_on_the_other_only_once_they_touch_and_the_twig_comes_after() {
    let end = over_at(MINUTES);
    for t in [0.0, 0.5 * end, end] {
        let e = evening(t, MINUTES);
        assert_eq!((e.settled, e.asleep, e.twig), (0.0, 0.0, 0.0), "{t}");
        assert!(e.pose[SHY].eye > 0.2);
    }
    let asleep = evening(end + 2.5 * SLOT, MINUTES);
    assert_eq!(
        (asleep.settled, asleep.asleep, asleep.twig),
        (1.0, 1.0, 0.0)
    );
    assert!(asleep.pose[SHY].eye < 1e-9 && asleep.pose[BOLD].eye > 0.9);
    // Hours later nothing has come apart, and the sleeper has not stirred.
    for t in [end + 6.0 * SLOT, end + 4000.0, 40_000.0] {
        let e = evening(t, MINUTES);
        assert_eq!((e.settled, e.asleep, e.twig), (1.0, 1.0, 1.0), "{t}");
        assert_eq!(e.pose[SHY], asleep.pose[SHY]);
    }
    // The twig is in the picture.
    let c = Canvas::new(256, 256);
    let e = evening(end + 6.0 * SLOT, MINUTES);
    let drawn = |twig: f64| {
        let e = Evening { twig, ..e };
        let mut layer = c.layer();
        draw_bird(&mut layer, &c, &Place::on(&c, &e), &e, BOLD, 0.0, 0.0);
        layer
    };
    assert_ne!(drawn(1.0), drawn(0.0));
}

#[test]
fn with_music_both_bob_and_the_shy_one_is_late() {
    let at = |beat_phase: f32, bass: f32| AudioPulse {
        env: bass,
        bass,
        beat_phase,
        beat_hit: 0.0,
    };
    assert_eq!(bob(AudioPulse::QUIET, 0.0), [0.0, 0.0], "only the evening");
    // Where in the beat each is lowest.
    let lowest = |who: usize| {
        (0..100)
            .map(|i| i as f32 / 100.0)
            .max_by(|a, b| bob(at(*a, 0.5), 0.0)[who].total_cmp(&bob(at(*b, 0.5), 0.0)[who]))
            .unwrap()
    };
    assert_eq!((lowest(BOLD), lowest(SHY)), (0.0, 0.12));
    // The beat coming round is no jump.
    let (before, after) = (bob(at(0.999, 0.5), 0.0), bob(at(0.0, 0.5), 0.0));
    assert!((0..2).all(|w| (before[w] - after[w]).abs() < 1e-3));
    let on = render_live(KIND, 5.0, WHITE, 256, 256, at(0.0, 0.5));
    let off = render_live(KIND, 5.0, WHITE, 256, 256, at(0.5, 0.5));
    assert_ne!(on, off, "it is seen");
}

/// How much light (0 to 1, as the eye counts it) each of 64 places of a picture gives.
fn places(f: &Frame) -> Vec<f64> {
    let mut lit = vec![0.0; 64];
    let mut seen = vec![0.0; 64];
    for y in 0..f.height {
        for x in 0..f.width {
            let i = (y * 8 / f.height * 8 + x * 8 / f.width) as usize;
            let p = f.pixel(i64::from(x), i64::from(y));
            lit[i] += (f64::from(p[0]) / 255.0).powf(2.2);
            seen[i] += 1.0;
        }
    }
    lit.iter().zip(&seen).map(|(l, n)| l / n).collect()
}

#[test]
fn a_beat_changes_no_place_by_enough_to_be_a_flash() {
    // A flash is a tenth of full light. Over a whole beat, at the loudest, no place of the
    // picture changes by half of that, so no tempo can make one.
    for t in [5.0, over_at(MINUTES) + 50.0] {
        let beat = |i: u8| AudioPulse {
            env: 1.0,
            bass: 1.0,
            beat_phase: f32::from(i) / 16.0,
            beat_hit: if i == 0 { 1.0 } else { 0.0 },
        };
        let seen: Vec<Vec<f64>> = (0..16)
            .map(|i| places(&render_live(KIND, t, WHITE, 64, 64, beat(i))))
            .collect();
        for place in 0..64 {
            let each = seen.iter().map(|s| s[place]);
            let (low, high) = (
                each.clone().fold(f64::MAX, f64::min),
                each.fold(0.0, f64::max),
            );
            assert!(high - low < 0.05, "place {place} at {t} s: {low} to {high}");
        }
    }
}

#[test]
fn nothing_is_near_white_and_nearly_all_of_it_is_black() {
    let end = over_at(MINUTES);
    for (w, h) in SHAPES {
        for t in [0.0, 5.0, 0.5 * end, end, end + 60.0] {
            let f = quiet(t, (w, h), MINUTES);
            let brightest = f.rgba.chunks_exact(4).map(|p| p[0]).max().unwrap();
            assert!(brightest <= 220, "{w}x{h} at {t} s: {brightest}");
            assert!(brightest > 50, "{w}x{h} at {t} s: {brightest}");
            let black = f
                .rgba
                .chunks_exact(4)
                .filter(|p| p[..3] == [0, 0, 0])
                .count();
            let share = black as f64 / f64::from(w * h);
            assert!(share > 0.85, "{w}x{h} at {t} s: {share} black");
        }
    }
}

#[test]
fn it_comes_up_softly_and_nothing_ever_pops() {
    let size = (128, 128);
    let (first, up) = (light(&quiet(0.0, size, 2.0)), light(&quiet(4.0, size, 2.0)));
    assert!(first > 0.0 && first < 0.6 * up, "{first} to {up}");
    // The whole of a short evening and what comes after it, a thirtieth of a second at a time
    // round the moments where one thing gives way to the next.
    for slot in 0..=slots_in(2.0) + 6 {
        for part in [0.0, 0.1, 0.4, 0.7] {
            let t = (slot as f64 + part) * SLOT;
            let (a, b) = (
                light(&quiet(t, size, 2.0)),
                light(&quiet(t + 1.0 / 30.0, size, 2.0)),
            );
            assert!((b / a - 1.0).abs() < 0.05, "at {t} s: {a} to {b}");
        }
    }
}

#[test]
fn the_same_moment_is_the_same_picture_at_any_shape() {
    let beat = AudioPulse {
        env: 0.7,
        bass: 0.4,
        beat_phase: 0.2,
        beat_hit: 0.5,
    };
    for (w, h) in [(2, 2), (24, 24), (88, 46), (640, 90), (90, 640)] {
        for t in [-3.0, 0.0, 77.7, 1801.0] {
            let f = render_live(KIND, t, WHITE, w, h, beat);
            assert_eq!((f.width, f.height), (w, h));
            assert_eq!(f, render_live(KIND, t, WHITE, w, h, beat));
            assert!(w == 2 || light(&f) > 0.0, "{w}x{h} at {t} s");
        }
    }
}

/// The look as a show sets it: its dial, and how often Start again was pressed.
fn set_to(dial: Option<f32>, restart_token: u32) -> SourceKind {
    SourceKind::Generator {
        pattern: KIND,
        speed: 1.0,
        color: WHITE,
        audio_reactive: false,
        beats_per_cycle: None,
        dial,
        restart_token,
        own: lumap_core::project::LookTuning::default(),
    }
}

#[test]
fn start_again_puts_them_far_apart() {
    let mut g = GeneratorSource::new(KIND, 1.0, WHITE);
    let late = g.frame(2000.0).unwrap();
    assert_eq!(*late, render_sized(KIND, 2000.0, WHITE, 256, 256));
    FrameSource::configure(&mut g, &set_to(None, 1));
    assert_eq!(
        *g.frame(2010.0).unwrap(),
        render_sized(KIND, 0.0, WHITE, 256, 256)
    );
    assert_eq!(
        *g.frame(2015.0).unwrap(),
        render_sized(KIND, 5.0, WHITE, 256, 256),
        "and the evening runs on from there"
    );
}

#[test]
fn the_dial_sets_how_long_the_evening_lasts() {
    let size = (128, 128);
    let at = |t: f64, dial: Option<f32>| {
        let tuning = Tuning { dial, hour: None };
        render_tuned(KIND, t, WHITE, 128, 128, AudioPulse::QUIET, tuning)
    };
    let usual = Some(KIND.dial().unwrap().default);
    for t in [0.0, 900.0, over_at(MINUTES) + 60.0] {
        assert_eq!(at(t, None), quiet(t, size, MINUTES), "{t} s");
        assert_eq!(at(t, usual), at(t, None), "unset is half an hour, at {t} s");
    }
    // A quarter of an hour in, the shortest evening is over and the longest has hardly begun.
    assert_eq!(at(900.0, Some(0.0)), quiet(900.0, size, 2.0));
    assert_eq!(at(900.0, Some(1.0)), quiet(900.0, size, 120.0));
    assert_ne!(at(900.0, Some(0.0)), at(900.0, None));
    assert_ne!(at(900.0, Some(1.0)), at(900.0, None));
}

/// How often a place's light, given picture by picture, comes up by a tenth of full light or
/// more from its last dip: what `flash_tests.rs` counts as the rising half of a flash.
fn rises(lit: impl Iterator<Item = f64>) -> usize {
    let (mut low, mut high, mut up, mut count) = (f64::MAX, 0.0_f64, false, 0);
    for v in lit {
        if up {
            high = high.max(v);
            if high - v >= 0.1 {
                (up, low) = (false, v);
            }
        } else {
            low = low.min(v);
            if v - low >= 0.1 {
                (up, high) = (true, v);
                count += 1;
            }
        }
    }
    count
}

#[test]
fn the_dial_dragged_mid_evening_holds_their_beginning_and_never_flickers() {
    // How many pictures one pass from end to end takes: one slow drag, and a shaken slider.
    for pass in [30.0, 4.0] {
        let mut g = GeneratorSource::new(KIND, 1.0, WHITE);
        g.size = (32, 32);
        let mut seen = vec![g.frame(600.0).unwrap()];
        let mut dial = 0.0;
        // One second of it, ten minutes into the show, a step at every picture.
        for i in 0..=30_u8 {
            let along = (f64::from(i) / pass) % 2.0;
            dial = (1.0 - (along - 1.0).abs()) as f32;
            FrameSource::configure(&mut g, &set_to(Some(dial), 0));
            seen.push(g.frame(600.0 + f64::from(i) / 30.0).unwrap());
        }
        let lit: Vec<Vec<f64>> = seen.iter().map(|f| places(f)).collect();
        for place in 0..64 {
            let n = rises(lit.iter().map(|l| l[place]));
            assert!(n <= 3, "{pass}: place {place} comes up {n} times a second");
        }
        // The birds wait at their dim beginning for the hand to stop, the same at any length.
        let beginning = quiet(0.0, (32, 32), MINUTES);
        assert_ne!(*seen[0], beginning, "they were well into their evening");
        for (i, f) in seen[1..].iter().enumerate() {
            assert_eq!(**f, beginning, "{pass}: step {i}");
        }
        // Let go, the evening runs from there, as long as the dial was left at.
        let minutes = KIND.dial().unwrap().value(Some(dial));
        assert_eq!(
            *g.frame(601.0 + 900.0).unwrap(),
            quiet(900.0, (32, 32), minutes)
        );
    }
}

#[test]
fn a_rise_is_counted_once_and_small_ones_not_at_all() {
    let count = |lit: &[f64]| rises(lit.iter().copied());
    assert_eq!(count(&[0.0, 0.2, 0.0, 0.2, 0.0, 0.2]), 3);
    assert_eq!(count(&[0.0, 0.06, 0.12, 0.3, 0.25, 0.3]), 1);
    assert_eq!(count(&[0.3, 0.0, 0.05, 0.0, 0.09]), 0);
}
