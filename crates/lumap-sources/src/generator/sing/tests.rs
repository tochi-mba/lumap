use super::*;
use crate::generator::{render_sized, size_for, GeneratorSource};
use crate::room_note::{Note, Pluck};
use crate::FrameSource;
use lumap_core::project::GeneratorKind;

const WHITE: [f32; 4] = [1.0; 4];
const DOOR: (u32, u32) = (160, 352);
const TABLE: (u32, u32) = (240, 240);
const POSTER: (u32, u32) = (202, 286);

fn sung(key: i32, loud: f32) -> Told {
    Told {
        ear: Ear::Open,
        note: Some(Note {
            key,
            hz: 440.0,
            loud,
        }),
        ..Told::default()
    }
}

fn now(t: f64, told: &Told) -> Now<'_> {
    Now {
        t,
        speed: 1.0,
        told,
        pulse: AudioPulse::QUIET,
        bands: None,
    }
}

/// Runs `look` from `from` to `to` at 60 frames a second and gives its last picture.
fn run(look: &mut Sing, from: f64, to: f64, told: &Told) -> Frame {
    let frames = ((to - from) * 60.0) as u32;
    let mut last = None;
    for i in 0..=frames {
        last = Some(look.frame(&now(from + f64::from(i) / 60.0, told), WHITE));
    }
    last.unwrap()
}

fn light(f: &Frame) -> f64 {
    let sum: u64 = f
        .rgba
        .chunks_exact(4)
        .map(|p| u64::from(p[0]) + u64::from(p[1]) + u64::from(p[2]))
        .sum();
    sum as f64 / f64::from(f.width * f.height)
}

/// How much of the picture is black.
fn black(f: &Frame) -> f64 {
    let n = f.rgba.chunks_exact(4).filter(|p| p[..3] == [0; 3]).count();
    n as f64 / f64::from(f.width * f.height)
}

#[test]
fn every_note_has_a_figure_of_lines_on_every_shape() {
    for (size, round) in [(DOOR, false), (TABLE, true), (POSTER, false)] {
        let mut before: Option<Vec<[f32; 2]>> = None;
        for step in STEPS_TESTED {
            let mut look = Sing::new(size, round);
            look.turn(step, 0.0);
            let all = look.grains.len();
            look.send(0.0, all);
            let sand: Vec<&Grain> = look.grains.iter().filter(|g| !g.powder).collect();
            for g in &look.grains {
                assert!(look.plate.holds(g.to), "{size:?} {step}: {:?}", g.to);
                assert!(g.to.iter().chain(&g.over).all(|v| v.is_finite()));
            }
            // The lines run all over the plate, not in one corner of it.
            for quarter in 0..4 {
                let there = sand
                    .iter()
                    .filter(|g| {
                        (g.to[0] > 0.0) == (quarter % 2 == 1) && (g.to[1] > 0.0) == (quarter > 1)
                    })
                    .count();
                assert!(
                    there * 8 > sand.len(),
                    "{size:?} {step}: {there} in {quarter}"
                );
            }
            // And never so close that they run into a grey mesh.
            assert!(
                look.plate.gap > 0.055,
                "{size:?} {step}: {}",
                look.plate.gap
            );
            let spots: Vec<[f32; 2]> = look.grains.iter().map(|g| g.to).collect();
            if let Some(before) = &before {
                let moved = spots
                    .iter()
                    .zip(before)
                    .filter(|(a, b)| (a[0] - b[0]).hypot(a[1] - b[1]) > 0.02)
                    .count();
                assert!(moved * 2 > spots.len(), "{size:?} {step} is a new figure");
            }
            before = Some(spots);
        }
    }
}

/// Six notes over the whole range, and a semitone.
const STEPS_TESTED: [i32; 7] = [0, 10, 18, 26, 27, 35, 52];

#[test]
fn the_whole_voice_has_a_step_and_what_is_past_it_folds_in() {
    // 80 Hz to 1500 Hz.
    for key in 39..=90 {
        assert_eq!(step_of(key), key - 39, "one step to a semitone");
    }
    assert_eq!(step_of(103), step_of(91));
    assert_eq!(step_of(27), step_of(39));
}

#[test]
fn a_sung_note_brings_its_figure_and_holding_it_makes_it_sharp() {
    let mut look = Sing::new(DOOR, false);
    let told = sung(60, 0.6);
    run(&mut look, 0.0, 0.7, &told);
    assert_eq!(look.step(), step_of(60));
    let soft = look.sharp(0.7);
    run(&mut look, 0.7, 5.0, &told);
    assert!(look.sharp(5.0) > 0.9 && soft < 0.2, "{soft}");
    // Another note, another figure, within a frame or two.
    run(&mut look, 5.0, 5.05, &sung(64, 0.6));
    assert_eq!(look.step(), step_of(64));
}

#[test]
fn a_change_on_the_way_goes_on_from_where_the_grains_are() {
    let mut look = Sing::new(TABLE, true);
    run(&mut look, 0.0, 2.0, &sung(60, 0.5));
    // Half way to the next note a third one comes.
    run(&mut look, 2.0, 2.4, &sung(67, 0.5));
    let at = |l: &Sing, t| -> Vec<[f32; 2]> {
        l.grains
            .iter()
            .map(|g| l.place(g, t, l.sharp(t)).0)
            .collect()
    };
    let before = at(&look, 2.4);
    look.turn(step_of(72), 2.4);
    let after = at(&look, 2.4);
    for (a, b) in before.iter().zip(&after) {
        assert!((a[0] - b[0]).hypot(a[1] - b[1]) < 0.02, "{a:?} to {b:?}");
    }
}

#[test]
fn the_last_figure_settles_in_silence_and_then_the_melody_comes_back() {
    let mut look = Sing::new(POSTER, false);
    let singing = run(&mut look, 0.0, 3.0, &sung(62, 0.8));
    let quiet = Told {
        ear: Ear::Open,
        ..Told::default()
    };
    let settled = run(&mut look, 3.0, 23.0, &quiet);
    assert_eq!(look.step(), step_of(62), "the figure stays");
    let (sang, rests) = (light(&singing), light(&settled));
    assert!(
        rests < 0.8 * sang && rests > 0.2 * sang,
        "{rests} of {sang}"
    );
    let mut seen = std::collections::HashSet::new();
    for i in 0..40 {
        look.frame(&now(23.0 + f64::from(i), &quiet), WHITE);
        seen.insert(look.step());
    }
    assert!(seen.len() >= 3, "the melody plays: {seen:?}");
}

#[test]
fn without_a_microphone_it_plays_its_melody_and_the_music() {
    // A note that is told while the microphone is not open is no note.
    let mut stale = sung(80, 1.0);
    stale.ear = Ear::Off;
    let mut look = Sing::new(TABLE, false);
    let drawn = look.frame(&now(1.0, &stale), WHITE);
    assert_eq!(look.step(), step_of(hum(0)));
    assert_eq!(
        drawn,
        render(1.0, TABLE, WHITE),
        "as the picture in the library"
    );
    // With music, a beat brings a new figure, but never faster than it can be seen.
    let told = Told::default();
    let mut look = Sing::new((64, 64), false);
    let (mut changes, mut before) = (0, None);
    for i in 0..600 {
        let t = f64::from(i) / 60.0;
        let beat = (t * 4.0).fract() < 0.05;
        let pulse = AudioPulse {
            env: 0.5,
            beat_hit: if beat { 1.0 } else { 0.0 },
            ..AudioPulse::QUIET
        };
        look.frame(
            &Now {
                pulse,
                ..now(t, &told)
            },
            WHITE,
        );
        if before.is_some_and(|b| b != look.step()) {
            changes += 1;
        }
        before = Some(look.step());
    }
    assert!(
        (4..=8).contains(&changes),
        "{changes} figures in ten seconds"
    );
}

#[test]
fn it_goes_round_without_a_jump_and_a_slow_computer_draws_what_a_fast_one_does() {
    let (once, again) = (
        render(2.0, (96, 96), WHITE),
        render(2.0 + ROUND, (96, 96), WHITE),
    );
    let far = once
        .rgba
        .iter()
        .zip(&again.rgba)
        .map(|(a, b)| a.abs_diff(*b));
    assert!(far.max().unwrap() <= 1, "the same but for rounding");
    let told = Told::default();
    let to = 2.0 * HUMS + 3.0;
    let end = |rate: f64| {
        let mut look = Sing::new((96, 96), false);
        for i in 0..=(to * rate) as u32 {
            look.frame(&now(f64::from(i) / rate, &told), WHITE);
        }
        look.frame(&now(to + 0.01, &told), WHITE)
    };
    let (fast, slow) = (light(&end(60.0)), light(&end(15.0)));
    assert!((fast - slow).abs() < 0.05 * fast, "{fast} and {slow}");
}

#[test]
fn what_is_dark_is_black_and_the_light_hardly_changes_in_a_burst() {
    let mut look = Sing::new(DOOR, false);
    let still = run(&mut look, 0.0, 4.0, &sung(60, 0.4));
    assert!(black(&still) > 0.25, "{}", black(&still));
    let steady = light(&still);
    for i in 0..60 {
        let t = 4.0 + f64::from(i) / 60.0;
        let f = look.frame(&now(t, &sung(70, 0.4)), WHITE);
        let l = light(&f);
        assert!(
            l > 0.55 * steady && l < 1.9 * steady,
            "{l} at {t}, {steady} before"
        );
    }
    let none = look.frame(&now(5.1, &sung(70, 0.4)), [0.0, 0.0, 0.0, 1.0]);
    assert!((black(&none) - 1.0).abs() < 1e-9);
}

#[test]
fn a_pluck_bursts_from_the_pointer_in_its_colour_once() {
    let mut look = Sing::new(DOOR, false);
    let mut told = Told::default();
    run(&mut look, 0.0, 2.0, &told);
    told.pluck = Some(Pluck {
        count: 7,
        at: [0.5, 0.1],
        ink: [0.0, 0.0, 1.0],
    });
    run(&mut look, 2.0, 2.2, &told);
    let high = look.step();
    assert!(high > 40, "high on the door is a high note: {high}");
    let blue = look
        .grains
        .iter()
        .filter(|g| g.ink[2] > 0.85 && g.ink[0] < 0.15)
        .count();
    assert!(
        blue > look.grains.len() / 20,
        "{blue} grains took its colour"
    );
    let turned = look.turned;
    run(&mut look, 2.2, 3.0, &told);
    assert!((look.turned - turned).abs() < 1e-9, "one pull, one pluck");
}

#[test]
fn a_big_moment_throws_the_same_figure_up_once() {
    let mut look = Sing::new(TABLE, true);
    run(&mut look, 0.0, 3.0, &sung(60, 0.5));
    let told = Told {
        moment: Some(Instant::now()),
        ..sung(60, 0.5)
    };
    run(&mut look, 3.0, 3.1, &told);
    assert_eq!(look.step(), step_of(60));
    assert!(look.turned >= 3.0);
    let turned = look.turned;
    run(&mut look, 3.1, 4.0, &told);
    assert!((look.turned - turned).abs() < 1e-9);
}

#[test]
fn notes_that_run_never_change_the_figure_three_times_a_second() {
    let mut look = Sing::new((64, 64), false);
    let mut turns = Vec::new();
    for i in 0..600 {
        let t = f64::from(i) / 60.0;
        look.frame(&now(t, &sung(50 + i % 30, 1.0)), WHITE);
        if turns.last() != Some(&look.turned) {
            turns.push(look.turned);
        }
    }
    assert!(turns.len() > 10);
    assert!(turns
        .windows(2)
        .skip(1)
        .all(|w| w[1] - w[0] >= FASTEST - 1e-9));
}

#[test]
fn it_is_drawn_finely_where_it_is_shown_and_draws_into_the_same_bytes() {
    let kind = GeneratorKind::SingToTheDoor;
    assert_eq!(size_for(kind, Some(16.0 / 9.0)), (960, 540));
    let mut source = GeneratorSource::new(kind, 1.0, WHITE);
    source.set_place("sing-test-nobody-plucks", true);
    let first = source.frame(0.5).unwrap();
    assert_eq!((first.width, first.height), (256, 256));
    drop(first);
    // Two pictures are held at a time; after those no frame asks for new bytes.
    for i in 0..4 {
        source.frame(0.6 + f64::from(i) * 0.02);
    }
    let made = scratch::made();
    for i in 0..30 {
        source.frame(0.8 + f64::from(i) * 0.02);
    }
    assert_eq!(scratch::made(), made);
    // Round, its corners are dark; the library's picture is a rectangle's.
    let round = source.frame(3.0).unwrap();
    let corner = |f: &Frame| {
        (0..24)
            .flat_map(|i| (0..24).map(move |j| (i, j)))
            .map(|(x, y)| {
                f.pixel(x, y)[..3]
                    .iter()
                    .map(|v| u32::from(*v))
                    .sum::<u32>()
            })
            .sum::<u32>()
    };
    assert_eq!(corner(&round), 0);
    assert_ne!(*round, render_sized(kind, 3.0, WHITE, 256, 256));
}
