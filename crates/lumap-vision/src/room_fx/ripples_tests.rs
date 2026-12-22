#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::*;
use crate::image::Gray;
use crate::room_features::FeatureKind;
use crate::room_fields::Field;
use crate::room_fx::nature::fixture::{clear_is_black, feature, fields, lit};
use crate::room_fx::Lamps;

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
    let tank = AcousticRipples::new(&f, 1);
    assert_eq!(tank.grid(), (240, 135));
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
    for _ in 0..500 {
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
        loud.energy_in(WHOLE) < 0.25 * cells,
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
        run(&mut tank, &Drive::quiet(f, &people, 0.0), 60);
        energies.push((
            tank.energy_in(left),
            tank.energy_in([81.0, 0.0, 120.0, 60.0]),
        ));
    }
    let (walled_left, walled_right) = energies[0];
    let (open_left, open_right) = energies[1];
    assert_eq!(walled_right, 0.0, "nothing gets through the wall");
    assert!(open_right > 0.0, "the open wall lets it through");
    // 180 steps at half a cell a step: the wave has gone 90 cells, off the open wall; off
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
        // 24 steps: on flat wall the front is 12 cells out, over relief 6.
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
        lit(&out) < 160 * 90,
        "still water between the crests stays clear"
    );
    // A step that is not a number takes no steps.
    tank.step(&drive, f32::NAN);
    assert_eq!(tank.steps_taken(), 0);
}

/// How many times in two seconds the water by a lamp swells up through level, from when
/// the tank's clock stood at `clock`.
fn hums_in_two_seconds(clock: f64) -> usize {
    let f = fields((120, 60), None, None, None, &[]);
    let people = Gray::new(120, 60);
    let lamp = [60.0, 30.0];
    let drive = Drive {
        lamps: Lamps::one(lamp, [1.0; 3]),
        ..Drive::quiet(&f, &people, 0.0)
    };
    let mut tank = AcousticRipples::new(&f, 3);
    tank.set_clock(clock);
    let (mut was, mut ups) = (0.0f32, 0);
    // Ten steps for the hum to take hold, then two seconds of them.
    for n in 0..190 {
        tank.step(&drive, 1.0 / 90.0);
        assert_eq!(tank.steps_taken(), 1);
        let now = tank.height_at(lamp);
        if n >= 10 && was <= 0.0 && now > 0.0 {
            ups += 1;
        }
        was = now;
    }
    ups
}

#[test]
fn a_lamp_hums_twice_a_second_at_ten_seconds_and_after_thirty_days() {
    // Two swells a second. (An f32 clock had stopped by the third day, and the water by
    // the lamp stood still.)
    assert_eq!(hums_in_two_seconds(10.0), 4);
    assert_eq!(hums_in_two_seconds(30.0 * 86_400.0), 4);
}

#[test]
fn someone_standing_still_in_a_noisy_camera_leaves_the_water_still() {
    use crate::room_fx::steady_mask::noisy_person;
    let f = fields((160, 90), None, None, None, &[]);
    // The energy in the water, on average over the fourth second someone has stood in it.
    let settled = |noisy: bool| {
        let mut tank = AcousticRipples::new(&f, 3);
        let mut sum = 0.0;
        for frame in 0..120u64 {
            let people = noisy_person(160, 90, if noisy { frame } else { 0 });
            tank.step(&Drive::quiet(&f, &people, 0.0), DT);
            if frame >= 90 {
                sum += tank.energy_in(WHOLE);
            }
        }
        sum / 30.0
    };
    let (clean, noisy) = (settled(false), settled(true));
    // What is left of the splash of stepping in (about 35 by then), and next to nothing on
    // top for the camera's noise along their outline: read raw, it made over 500.
    assert!(
        noisy < clean * 1.3,
        "{noisy} in a noisy camera, {clean} in a clean one"
    );
}
