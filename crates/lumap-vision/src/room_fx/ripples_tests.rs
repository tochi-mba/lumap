#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::*;
use crate::image::Gray;
use crate::room_features::FeatureKind;
use crate::room_fields::Field;
use crate::room_fx::nature::fixture::{clear_is_black, feature, fields, lit};
use crate::room_fx::{Lamp, Lamps};

const DT: f32 = 1.0 / 30.0;
const WHOLE: [f32; 4] = [0.0, 0.0, 1e6, 1e6];

fn run(tank: &mut AcousticRipples, drive: &Drive<'_>, frames: usize) {
    for _ in 0..frames {
        tank.step(drive, DT);
    }
}

#[test]
fn the_tank_is_sized_to_the_frame_and_still_water_is_clear() {
    let f = fields((640, 360), None, None, None, &[]);
    let mut tank = AcousticRipples::new(&f, 1);
    assert_eq!(tank.grid(), (320, 180));
    let small = fields((96, 54), None, None, None, &[]);
    assert_eq!(AcousticRipples::new(&small, 1).grid(), (96, 54));
    let people = Gray::new(640, 360);
    let mut out = Rgba::default();
    tank.render(&mut out, [1.0; 4], &Drive::quiet(&f, &people, 1.0));
    assert_eq!((out.width, out.height), (640, 360));
    assert_eq!(lit(&out), 0, "no wave: nothing drawn");
}

#[test]
fn a_wave_never_grows_and_the_forced_tank_stays_bounded() {
    let f = fields((96, 54), None, None, None, &[]);
    let people = Gray::new(96, 54);
    // Intensity 0: no raindrops, only the one drop.
    let quiet = Drive::quiet(&f, &people, 0.0);
    let mut tank = AcousticRipples::new(&f, 2);
    tank.drop_at([48.5, 27.5], 1.0);
    let start = tank.peak();
    assert!(start > 0.9 && start <= 1.0, "{start}");
    // Thirteen seconds: before the first big moment.
    for _ in 0..390 {
        tank.step(&quiet, DT);
        assert!(tank.peak() <= start * 1.2, "{}", tank.peak());
    }
    assert!(tank.energy_in(WHOLE) < 1.0, "{}", tank.energy_in(WHOLE));
    // Everything driving it at once, for 500 frames: it stays a number, well inside its clamp.
    let shadow = Gray::from_fn(96, 54, |x, _| if x < 20 { 255 } else { 0 });
    let mut loud = AcousticRipples::new(&f, 3);
    for i in 0..500 {
        let moving = if i % 20 < 10 { &shadow } else { &people };
        let drive = Drive {
            lamps: Lamps::one([60.0, 30.0], [0.0; 3]),
            trigger: 1.0,
            audio: 1.0,
            beat: if i % 15 < 2 { 1.0 } else { 0.0 },
            ..Drive::quiet(&f, moving, 1.0)
        };
        loud.step(&drive, DT);
        assert!(loud.is_sane());
        assert_eq!(loud.steps_taken(), 3);
    }
    let cells = 96.0 * 54.0;
    assert!(
        loud.energy_in(WHOLE) < 0.6 * cells,
        "{}",
        loud.energy_in(WHOLE)
    );
}

#[test]
fn waves_reflect_off_the_room_s_edges() {
    // An upright edge at x 80 across a 120 by 60 wall (one cell a pixel).
    let edges = Gray::from_fn(120, 60, |x, _| if x == 80 { 255 } else { 0 });
    let walled = fields((120, 60), Some(&edges), None, None, &[]);
    let open = fields((120, 60), None, None, None, &[]);
    let people = Gray::new(120, 60);
    let left = [0.0, 0.0, 80.0, 60.0];
    let mut energies = Vec::new();
    for f in [&walled, &open] {
        let mut tank = AcousticRipples::new(f, 4);
        tank.drop_at([40.0, 30.0], 1.0);
        run(&mut tank, &Drive::quiet(f, &people, 0.0), 45);
        energies.push((
            tank.energy_in(left),
            tank.energy_in([81.0, 0.0, 120.0, 60.0]),
        ));
    }
    let (walled_left, walled_right) = energies[0];
    let (open_left, open_right) = energies[1];
    assert_eq!(walled_right, 0.0, "nothing gets through the wall");
    assert!(open_right > 0.0, "the open wall lets it through");
    // 135 steps at 0.63 of a cell a step: the wave has gone 85 cells, off the open wall; off
    // the edge it came back.
    assert!(
        walled_left > 1.5 * open_left,
        "{walled_left} vs {open_left}"
    );
    // A level ledge is a wall too.
    let ledge = fields(
        (120, 60),
        None,
        None,
        None,
        &[feature(FeatureKind::Ledge, 0.0, 0.5, 1.0, 0.52)],
    );
    let mut tank = AcousticRipples::new(&ledge, 5);
    tank.drop_at([60.0, 15.0], 1.0);
    run(&mut tank, &Drive::quiet(&ledge, &people, 0.0), 30);
    assert!(tank.energy_in([0.0, 0.0, 120.0, 30.0]) > 0.0);
    assert_eq!(tank.energy_in([0.0, 32.0, 120.0, 60.0]), 0.0);
}

#[test]
fn waves_die_in_the_shadows_and_slow_over_relief() {
    let all = Gray::from_fn(120, 60, |_, _| 255);
    let shadowed = fields((120, 60), None, None, Some(&all), &[]);
    let open = fields((120, 60), None, None, None, &[]);
    let people = Gray::new(120, 60);
    let mut energy = Vec::new();
    for f in [&shadowed, &open] {
        let mut tank = AcousticRipples::new(f, 6);
        tank.drop_at([60.0, 30.0], 1.0);
        run(&mut tank, &Drive::quiet(f, &people, 0.0), 30);
        energy.push(tank.energy_in(WHOLE));
    }
    assert!(energy[1] > 0.0);
    assert!(energy[0] < 0.1 * energy[1], "{energy:?}");
    // Over relief the wave runs slower: after the same time its front is nearer the drop.
    let proud = Field::filled(120, 60, 1.0);
    let raised = fields((120, 60), None, Some(&proud), None, &[]);
    let ring = |f: &RoomFields| {
        let mut tank = AcousticRipples::new(f, 7);
        tank.drop_at([60.0, 30.0], 1.0);
        run(&mut tank, &Drive::quiet(f, &people, 0.0), 8);
        // 24 steps: on flat wall the front is 15 cells out, over relief 8.
        tank.energy_in([69.0, 25.0, 80.0, 35.0])
    };
    assert!(
        ring(&raised) < ring(&open),
        "{} vs {}",
        ring(&raised),
        ring(&open)
    );
}

#[test]
fn the_tank_draws_its_crests_and_allocates_nothing_once_running() {
    let f = fields((160, 90), None, None, None, &[]);
    let people = Gray::from_fn(160, 90, |x, _| if x < 30 { 255 } else { 0 });
    let drive = Drive {
        lamps: Lamps::one([100.0, 45.0], [0.0; 3]),
        trigger: 1.0,
        beat: 1.0,
        ..Drive::quiet(&f, &people, 1.0)
    };
    let mut tank = AcousticRipples::new(&f, 8);
    let mut out = Rgba::default();
    for _ in 0..30 {
        tank.step(&drive, DT);
        tank.render(&mut out, [0.4, 0.8, 1.0, 1.0], &drive);
    }
    let caps = tank.capacities();
    let frame_cap = out.data.capacity();
    for _ in 0..200 {
        tank.step(&drive, DT);
        tank.render(&mut out, [0.4, 0.8, 1.0, 1.0], &drive);
        assert!(tank.steps_taken() <= MAX_STEPS);
    }
    assert_eq!(tank.capacities(), caps, "no buffer grew");
    assert_eq!(out.data.capacity(), frame_cap);
    assert!(lit(&out) > 0 && clear_is_black(&out));
    assert!(
        out.data.chunks_exact(4).filter(|p| p[3] > 16).count() < 160 * 90,
        "still water between the crests stays clear"
    );
    // A step that is not a number takes no steps.
    tank.step(&drive, f32::NAN);
    assert_eq!(tank.steps_taken(), 0);
}

/// How many pixels are bright enough to see across a room.
fn bright(out: &Rgba) -> usize {
    out.data.chunks_exact(4).filter(|p| p[3] > 60).count()
}

#[test]
fn drops_in_a_silent_room_are_seen() {
    // It was black: a drop fell under what was drawn the moment it spread.
    let f = fields((320, 180), None, None, None, &[]);
    let people = Gray::new(320, 180);
    let drive = Drive::quiet(&f, &people, 0.75);
    let mut tank = AcousticRipples::new(&f, 3);
    let mut out = Rgba::default();
    for _ in 0..90 {
        tank.step(&drive, DT);
        tank.render(&mut out, [0.2, 0.65, 1.0, 1.0], &drive);
    }
    assert!(bright(&out) > 320 * 180 / 100, "{}", bright(&out));
    assert!(clear_is_black(&out));
}

#[test]
fn an_edge_a_wave_strikes_flares_and_cools() {
    let edges = Gray::from_fn(120, 60, |x, _| if x == 80 { 255 } else { 0 });
    let f = fields((120, 60), Some(&edges), None, None, &[]);
    let people = Gray::new(120, 60);
    let still = Drive::quiet(&f, &people, 0.0);
    let mut tank = AcousticRipples::new(&f, 4);
    tank.drop_at([62.0, 30.0], 2.0);
    let mut most = 0.0f32;
    for _ in 0..20 {
        tank.step(&still, DT);
        most = most.max(tank.struck());
    }
    assert!(most > 0.1, "{most}");
    run(&mut tank, &still, 240);
    assert!(tank.struck() < 0.3 * most, "{} of {most}", tank.struck());
}

#[test]
fn each_lamp_stirs_its_own_colour_and_feels_the_others_splash() {
    let f = fields((160, 90), None, None, None, &[]);
    let people = Gray::new(160, 90);
    let with = |trigger: f32| Drive {
        lamps: [
            (0, 40.0, [1.0, 0.0, 0.0], trigger),
            (1, 120.0, [0.0, 0.0, 1.0], 0.0),
        ]
        .into_iter()
        .map(|(number, x, rgb, trigger)| Lamp {
            number,
            pos: [x, 45.0],
            rgb,
            trigger,
            held: 0.0,
            shake: 0.0,
        })
        .collect(),
        ..Drive::quiet(&f, &people, 0.0)
    };
    let mut tank = AcousticRipples::new(&f, 5);
    run(&mut tank, &with(0.0), 20);
    let left = tank.energy_of([20.0, 25.0, 60.0, 65.0]);
    let right = tank.energy_of([100.0, 25.0, 140.0, 65.0]);
    assert!(left[0] > 4.0 * left[2], "red round the red one: {left:?}");
    assert!(right[2] > 4.0 * right[0], "{right:?}");
    assert_eq!(tank.take_touches(), 0);
    tank.step(&with(1.0), DT);
    assert_eq!(tank.take_touches(), 0b01, "its own splash at once");
    // Eighty cells at 57 a second: the other feels it a second and a half later.
    run(&mut tank, &with(1.0), 30);
    assert_eq!(tank.take_touches(), 0, "not there yet");
    run(&mut tank, &with(1.0), 20);
    assert_eq!(tank.take_touches(), 0b10);
}

#[test]
fn a_beat_drops_water_at_the_default_reaction() {
    let f = fields((160, 90), None, None, None, &[]);
    let people = Gray::new(160, 90);
    let mut tank = AcousticRipples::new(&f, 6);
    let beat = Drive {
        raw_beat: 1.0,
        beat: 0.5,
        ..Drive::quiet(&f, &people, 0.0)
    };
    tank.step(&beat, DT);
    assert!(tank.peak() > 0.5, "{}", tank.peak());
}
