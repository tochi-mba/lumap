//! Tests of *First dance* ([`super`]): the feet take turns and stay on the surface, the steps
//! are on the beat, and what a room sees of it is safe.

use super::super::super::{render_live, render_sized, GeneratorSource};
use super::*;
use crate::{FrameSource, SongPlace};
use lumap_core::project::SourceKind;
use std::collections::{BTreeMap, BTreeSet};

const KIND: GeneratorKind = GeneratorKind::FirstDance;
const WHITE: [f32; 4] = [1.0; 4];
/// Square, a wide wall, a door and the longest picture a look is given.
const SHAPES: [(u32, u32); 4] = [(128, 128), (171, 96), (96, 192), (256, 64)];
/// Pictures a second while the dial is dragged.
const RATE: usize = 30;

/// When beat `beat` is, at speed 1.
fn at(beat: f64) -> f64 {
    beat / BEATS_PER_SECOND
}

/// How many short sides long a shape is.
fn long((w, h): (u32, u32)) -> f64 {
    f64::from(w.max(h)) / f64::from(w.min(h))
}

/// The brightest red, green or blue in a picture.
fn brightest(f: &Frame) -> u8 {
    let parts = f.rgba.chunks_exact(4).flat_map(|p| p[..3].iter().copied());
    parts.max().unwrap()
}

/// The foot each half beat's landing was on, for one dancer, over the first `beats` beats.
fn landings(dance: &Dance, gold: bool, beats: u32) -> BTreeMap<i64, f64> {
    let mut feet = BTreeMap::new();
    for beat in 0..beats {
        for p in footprints(f64::from(beat), dance, 1.5) {
            if p.gold == gold {
                let kept = feet.insert((p.landed * 2.0).round() as i64, p.foot);
                assert!(kept.is_none_or(|foot| foot == p.foot), "{p:?}");
            }
        }
    }
    feet
}

#[test]
fn left_and_right_take_turns_from_the_first_step_to_the_last() {
    for (nth, dance) in DANCES.iter().enumerate() {
        for gold in [true, false] {
            let feet: Vec<f64> = landings(dance, gold, 90).into_values().collect();
            assert!(feet.len() > 88, "dance {nth}: {} steps", feet.len());
            for (step, pair) in feet.windows(2).enumerate() {
                assert_eq!(pair[0], -pair[1], "dance {nth}, step {step}, gold {gold}");
            }
        }
        // The two dancers step together, each on the other foot.
        let (one, other) = (landings(dance, true, 90), landings(dance, false, 90));
        assert_eq!(one.len(), other.len());
        assert!(one.iter().all(|(beat, foot)| other[beat] == -foot));
    }
}

#[test]
fn a_waltz_is_in_three_the_others_in_four_and_only_the_cha_cha_steps_between_beats() {
    for (dance, count, between) in [(0, 3.0, 0), (1, 4.0, 0), (2, 4.0, 2)] {
        let dance = &DANCES[dance];
        assert_eq!(dance.beats % count, 0.0);
        assert_eq!(WALK as f64 % count, 0.0, "the dance begins on a one");
        let off = dance.steps.iter().filter(|s| s.0.fract() != 0.0).count();
        assert_eq!(off, between);
        // A foot comes down on every beat.
        let on: BTreeSet<i64> = dance.steps.iter().map(|s| s.0.floor() as i64).collect();
        assert_eq!(on.len() as f64, dance.beats);
    }
}

#[test]
fn no_print_leaves_the_surface_and_there_are_never_more_than_24() {
    for shape in SHAPES {
        let long = long(shape);
        for dance in &DANCES {
            for half in 0..1200 {
                let beat = f64::from(half) * 0.5;
                let prints = footprints(beat, dance, long);
                assert!(!prints.is_empty(), "{beat}");
                assert!(prints.len() + paws(beat, long).len() <= 24, "{beat}");
                for p in prints {
                    for end in [-0.5 * SHOE, 0.5 * SHOE] {
                        let (x, y) = (p.at.0 + end * p.toes.0, p.at.1 + end * p.toes.1);
                        let inside = (0.5 * long - x.abs()).min(0.5 - y.abs());
                        // Clear of the edge that fades to black, too.
                        assert!(inside > 0.06, "{p:?} at beat {beat}, {shape:?}");
                    }
                }
            }
        }
    }
}

#[test]
fn they_start_at_the_two_ends_and_dance_face_to_face_in_the_middle() {
    let apart = |beat: f64, long: f64| {
        let prints = footprints(beat, &DANCES[0], long);
        // The last foot each put down.
        let last = |gold: bool| {
            let mine = prints.iter().filter(|p| p.gold == gold);
            *mine.max_by(|a, b| a.landed.total_cmp(&b.landed)).unwrap()
        };
        let (one, other) = (last(true), last(false));
        let gap = (one.at.0 - other.at.0).hypot(one.at.1 - other.at.1);
        let facing = one.toes.0 * other.toes.0 + one.toes.1 * other.toes.1;
        (gap, facing)
    };
    for shape in SHAPES {
        let long = long(shape);
        let start = apart(0.0, long).0;
        assert!(start > 0.55 * long, "{start} apart of {long}");
        for beat in [24.0, 40.0, 200.0, 1000.0] {
            let (gap, facing) = apart(beat, long);
            assert!((gap - 2.0 * APART).abs() < 1e-9, "{gap} at {beat}");
            assert!((facing + 1.0).abs() < 1e-9, "{facing} at {beat}");
        }
    }
}

#[test]
fn small_paws_run_straight_through_now_and_then_one_way_and_then_the_other() {
    let start = WALK as f64 + PAWS_AT;
    for quiet in [0.0, 30.0, start - 1.0, start + 11.0] {
        assert!(paws(quiet, 1.5).is_empty(), "{quiet}");
    }
    let run = |start: f64| {
        let first = paws(start, 1.5)[0];
        let last = *paws(start + PAW_GAP * (PAWS - 1) as f64, 1.5)
            .last()
            .unwrap();
        (first.1 .0, last.1 .0)
    };
    let (from, to) = run(start);
    assert!(from < -0.7 && to > 0.7, "{from} to {to}");
    let (from, to) = run(start + PAWS_EVERY);
    assert!(from > 0.7 && to < -0.7, "and back: {from} to {to}");
    // And in the picture, in a colour no footprint has.
    let f = render_sized(KIND, at(start + 4.0), WHITE, 256, 256);
    let copper = |p: &&[u8]| p[0] > 50 && u32::from(p[0]) * 10 > u32::from(p[1]) * 17;
    let seen = |f: &Frame| f.rgba.chunks_exact(4).filter(copper).count();
    assert!(seen(&f) > 30, "{}", seen(&f));
    assert_eq!(
        seen(&render_sized(KIND, at(start - 4.0), WHITE, 256, 256)),
        0
    );
}

#[test]
fn it_is_dark_with_a_few_coloured_prints_and_never_near_white() {
    for (w, h) in SHAPES {
        for beat in [0.0, 4.0, 23.5, 30.0, 148.0, 500.25] {
            let f = render_sized(KIND, at(beat), WHITE, w, h);
            assert_eq!((f.width, f.height), (w, h));
            let top = brightest(&f);
            assert!(top < 120, "{top} at beat {beat}, {w}x{h}");
            assert!(top > if beat > 3.0 { 90 } else { 50 }, "{top}");
            let black = |p: &&[u8]| p[..3] == [0, 0, 0];
            let dark = f.rgba.chunks_exact(4).filter(black).count();
            assert!(
                dark * 10 > f.rgba.len() / 4 * 7,
                "{dark} at {beat}, {w}x{h}"
            );
            // Gold is warm and silver is cool, and both are there.
            let warm = |p: &&[u8]| p[0] > p[2].saturating_add(20);
            let cool = |p: &&[u8]| p[2] > p[0].saturating_add(4);
            assert!(f.rgba.chunks_exact(4).filter(warm).count() > 5, "{beat}");
            assert!(f.rgba.chunks_exact(4).filter(cool).count() > 5, "{beat}");
            for x in 0..i64::from(w) {
                assert_eq!(f.pixel(x, 0)[..3], [0, 0, 0]);
                assert_eq!(f.pixel(x, i64::from(h) - 1)[..3], [0, 0, 0]);
            }
        }
    }
}

#[test]
fn the_same_moment_is_the_same_picture_and_a_beat_only_swells_it() {
    let beat = AudioPulse {
        env: 0.8,
        bass: 0.6,
        beat_phase: 0.0,
        beat_hit: 1.0,
    };
    let between = AudioPulse {
        beat_phase: 0.5,
        beat_hit: 0.0,
        ..beat
    };
    let t = at(50.0);
    let plain = render_sized(KIND, t, WHITE, 96, 64);
    assert_eq!(plain, render_sized(KIND, t, WHITE, 96, 64));
    assert_eq!(plain, render_live(KIND, t, WHITE, 96, 64, beat));
    let dipped = render_live(KIND, t, WHITE, 96, 64, between);
    assert!(brightest(&dipped) < brightest(&plain));
    assert!(f32::from(brightest(&dipped)) > 0.6 * f32::from(brightest(&plain)));
}

#[test]
fn it_shows_four_dim_prints_from_the_very_first_moment() {
    let waiting = footprints(0.0, &DANCES[0], 1.0);
    let still = waiting.iter().filter(|p| p.landed < 0.0).count();
    assert_eq!(still, 4, "two gold and two silver");
    assert_eq!(waiting.len(), 6, "and the first step of each");
    // As small as a look is ever drawn in the tests that refuse a blank one.
    let f = render_sized(KIND, 0.0, WHITE, 54, 30);
    let seen = f.rgba.chunks_exact(4).filter(|p| p[0] > 4).count();
    assert!(seen > 20, "{seen} pixels");
    assert!(brightest(&f) < 100, "{}", brightest(&f));
}

#[test]
fn on_a_song_each_step_is_on_a_beat_and_on_every_other_of_a_very_fast_one() {
    let round = 1.0 / BEATS_PER_SECOND;
    for (beats, bpm) in [(30.0, 120.0), (60.0, 200.0)] {
        let mut g = GeneratorSource::new(KIND, 1.0, WHITE).with_beats_per_cycle(Some(1.0));
        g.size = (96, 96);
        g.set_song_place(Some(SongPlace { beats, bpm }));
        // Whatever the clock says, the thirtieth step comes down now.
        assert_eq!(
            *g.frame(7.3).unwrap(),
            render_sized(KIND, 30.0 * round, WHITE, 96, 96),
            "{bpm} beats a minute"
        );
    }
    assert_eq!(KIND.cycle(), Some((round, 1.0)));
}

#[test]
fn start_again_goes_back_to_the_two_of_them_waiting() {
    let mut g = GeneratorSource::new(KIND, 1.0, WHITE);
    let dancing = g.frame(60.0).unwrap();
    assert_eq!(*dancing, render_sized(KIND, 60.0, WHITE, 256, 256));
    let mut again = lumap_core::looks::defaults_for(KIND);
    if let SourceKind::Generator { restart_token, .. } = &mut again {
        *restart_token = 1;
    }
    FrameSource::configure(&mut g, &again);
    assert_eq!(
        *g.frame(60.0).unwrap(),
        render_sized(KIND, 0.0, WHITE, 256, 256)
    );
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

/// The most light any one pixel of a picture gives. While this stays under a tenth of full
/// light, no place can rise by a tenth, let alone three times in a second.
fn most_light(f: &Frame) -> f64 {
    f.rgba.chunks_exact(4).map(light).fold(0.0, f64::max)
}

/// How much of a picture is lit at all. A flash counts when a quarter of the picture does it.
fn lit_share(f: &Frame) -> f64 {
    let lit = f.rgba.chunks_exact(4).filter(|p| p[..3] != [0, 0, 0]);
    lit.count() as f64 / f64::from(f.width * f.height)
}

/// The look as it comes, at `speed`, with its dial at `dial`.
fn set_to(speed: f32, dial: f32) -> SourceKind {
    let mut set = lumap_core::looks::defaults_for(KIND);
    if let SourceKind::Generator {
        speed: s, dial: d, ..
    } = &mut set
    {
        (*s, *d) = (speed, Some(dial));
    }
    set
}

#[test]
fn every_ink_on_top_of_the_others_is_under_a_tenth_of_full_light() {
    // The brightest red, green and blue of any print, and one step more for the dither.
    let part = |i: usize| (GOLD[i].max(SILVER[i]).max(COPPER[i]) * 255.0).ceil() as u8 + 1;
    let together = light(&[part(0), part(1), part(2)]);
    assert!(together < 0.1, "{together}");
}

#[test]
fn no_place_gives_a_tenth_of_full_light_at_any_speed_whatever_the_music_does() {
    // Nothing holds its speed: it is safe because of how it is drawn.
    assert_eq!(KIND.flashes_per_second(10.0), None);
    assert_eq!(
        (KIND.safe_speed(10.0), KIND.safe_speed(-10.0)),
        (10.0, -10.0)
    );
    for dial in [0.0, 0.5, 1.0] {
        let mut g = GeneratorSource::new(KIND, 10.0, WHITE)
            .with_audio_reactive(true)
            .with_dial(Some(dial), 0);
        g.size = (64, 64);
        let mut most = 0.0_f64;
        // Two minutes of the look at speed 10, the paws among them, and then back again.
        for i in 0..180_u32 {
            if i == 140 {
                g.configure(-10.0, WHITE);
            }
            // No beat ever sounded like this: every part of it jumps from picture to picture.
            g.set_audio_pulse(AudioPulse {
                env: (i % 2) as f32,
                bass: (i % 3) as f32 * 0.5,
                beat_phase: (i % 5) as f32 * 0.2,
                beat_hit: (i / 2 % 2) as f32,
            });
            let f = g.frame(f64::from(i) * 0.087).unwrap();
            let lit = most_light(&f);
            assert!(lit < 0.1, "{lit} in picture {i}, dial {dial}");
            most = most.max(lit);
            // Added to a lit picture it can be more: then what counts is that it is small.
            let share = lit_share(&f);
            assert!(share < 0.2, "{share} lit in picture {i}, dial {dial}");
        }
        assert!(most > 0.06, "and it can be seen: {most}, dial {dial}");
    }
}

#[test]
fn dragging_the_dance_from_end_to_end_while_it_runs_does_not_flash() {
    // Minutes in, a step of the dial every picture for a second: by itself, and held on a song
    // of three beats a second, where the steps stay on the song and only the dance changes.
    for (speed, song) in [(1.0, false), (10.0, false), (1.0, true)] {
        for (first, last) in [(0.0, 1.0), (1.0, 0.0)] {
            let mut g = GeneratorSource::new(KIND, speed, WHITE)
                .with_audio_reactive(true)
                .with_beats_per_cycle(Some(1.0))
                .with_dial(Some(first), 0);
            g.size = (64, 64);
            let mut shown = Vec::new();
            for i in 0..RATE * 3 {
                let t = 600.0 + i as f64 / RATE as f64;
                let moved = (i.saturating_sub(RATE) as f32 / RATE as f32).min(1.0);
                FrameSource::configure(&mut g, &set_to(speed, first + (last - first) * moved));
                if song {
                    g.set_song_place(Some(SongPlace {
                        beats: t * 3.0,
                        bpm: 180.0,
                    }));
                }
                let f = g.frame(t).unwrap();
                let lit = most_light(&f);
                assert!(
                    lit < 0.1,
                    "{lit} in picture {i}, speed {speed}, song {song}"
                );
                shown.push(f);
            }
            if !song {
                // By itself it waits at its beginning until the dial is still.
                let beginning = render_sized(KIND, 0.0, WHITE, 64, 64);
                assert!(shown[RATE + 1..=2 * RATE].iter().all(|f| **f == beginning));
                assert_ne!(**shown.last().unwrap(), beginning);
            }
        }
    }
}

#[test]
fn the_dial_chooses_the_dance() {
    let danced = |dial| {
        draw(
            at(41.0),
            Canvas::new(96, 96),
            WHITE,
            AudioPulse::QUIET,
            dial,
        )
    };
    let (waltz, slow, cha) = (danced(Some(0.0)), danced(Some(0.5)), danced(Some(1.0)));
    assert_eq!(waltz, danced(None));
    assert!(waltz != slow && slow != cha && waltz != cha);
    assert_eq!(chosen(Some(0.5)).beats, 4.0);
    assert_eq!(chosen(Some(1.0)).beats, 8.0);
    // They all walk up to each other the same way.
    let walked = |dial| {
        draw(
            at(12.0),
            Canvas::new(96, 96),
            WHITE,
            AudioPulse::QUIET,
            dial,
        )
    };
    assert_eq!(walked(Some(0.0)), walked(Some(1.0)));
}
