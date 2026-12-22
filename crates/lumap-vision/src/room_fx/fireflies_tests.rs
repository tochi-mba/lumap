#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::*;
use crate::image::Gray;
use crate::room_features::FeatureKind;
use crate::room_fx::nature::fixture::{clear_is_black, feature, fields, lit};
use crate::room_fx::nature::person_at;
use crate::room_fx::Lamps;

const DT: f32 = 1.0 / 30.0;

/// A 160 by 90 wall with one ledge from x 16 to 144 at y 54.9: 22 perches 6 px apart.
fn ledge_wall() -> RoomFields {
    fields(
        (160, 90),
        None,
        None,
        None,
        &[feature(FeatureKind::Ledge, 0.1, 0.6, 0.9, 0.62)],
    )
}

#[test]
fn fireflies_perch_on_the_ledge_and_come_to_flash_together() {
    let f = ledge_wall();
    let people = Gray::new(160, 90);
    let drive = Drive::quiet(&f, &people, 1.0);
    let mut swarm = Fireflies::new(&f, 21);
    assert_eq!(swarm.perches().len(), 22);
    // On the ledge, each a little out of line.
    let off: Vec<f32> = swarm.perches().iter().map(|p| 53.4 - p[1]).collect();
    assert!(off.iter().all(|d| (-0.001..=3.001).contains(d)), "{off:?}");
    assert!(off.iter().any(|d| (d - off[0]).abs() > 0.5), "{off:?}");
    // 260 clocks started at random barely agree.
    assert!(swarm.order() < 0.3, "{}", swarm.order());
    for _ in 0..300 {
        swarm.step(&drive, DT);
    }
    assert_eq!(swarm.active(), FLIES);
    assert!(swarm.perched() >= 8, "{}", swarm.perched());
    for (p, perched) in swarm.positions() {
        if perched {
            assert!(swarm.perches().contains(&p), "{p:?} is no perch");
        }
    }
    for _ in 0..300 {
        swarm.step(&drive, DT);
    }
    // Twenty seconds of coupling well past the critical strength: they flash as one.
    assert!(swarm.order() > 0.8, "{}", swarm.order());
    let mut out = Rgba::default();
    swarm.render(&mut out, [0.8, 1.0, 0.3, 1.0], &drive);
    assert!(lit(&out) > 0 && clear_is_black(&out));
}

#[test]
fn the_flash_runs_across_the_room_and_a_ring_of_light_sets_them_all_blazing() {
    let f = ledge_wall();
    let people = Gray::new(160, 90);
    let drive = Drive::quiet(&f, &people, 1.0);
    let mut swarm = Fireflies::new(&f, 25);
    swarm.centre = [0.0, 45.0];
    let at = |x: f32| Fly {
        p: [x, 45.0],
        v: [0.0; 2],
        phase: 0.0,
        omega: 0.0,
        slot: NONE,
        perched: false,
        rest: 0.0,
        scared: 0.0,
    };
    // Two clocks that agree: the near one flashes now, the far one later.
    assert!(swarm.flash(&at(1.0)).0 > 0.9);
    assert!(swarm.flash(&at(159.0)).0 < 0.1);
    // No ring for the first fifteen seconds, one by the twenty-third.
    let ring = |s: &Fireflies| s.flies.iter().map(|f| s.flash(f).1).fold(0.0, f32::max);
    for _ in 0..14 * 30 {
        swarm.step(&drive, DT);
        assert_eq!(ring(&swarm), 0.0);
    }
    let mut most = 0.0f32;
    for _ in 0..9 * 30 {
        swarm.step(&drive, DT);
        most = most.max(ring(&swarm));
    }
    assert!(most > 0.7, "{most}");
}

#[test]
fn a_shadow_over_the_ledge_scatters_them() {
    let f = ledge_wall();
    let nobody = Gray::new(160, 90);
    let mut swarm = Fireflies::new(&f, 22);
    for _ in 0..300 {
        swarm.step(&Drive::quiet(&f, &nobody, 1.0), DT);
    }
    assert!(swarm.perched() > 0);
    // Someone stands in front of the whole ledge, rows 44 to 65.
    let shadow = Gray::from_fn(160, 90, |_, y| if (44..66).contains(&y) { 255 } else { 0 });
    let drive = Drive::quiet(&f, &shadow, 1.0);
    swarm.step(&drive, DT);
    assert_eq!(swarm.perched(), 0, "every perch is in the shadow");
    for _ in 0..30 {
        swarm.step(&drive, DT);
        assert_eq!(swarm.perched(), 0);
    }
    let inside = swarm
        .positions()
        .filter(|(p, _)| person_at(&shadow, *p))
        .count();
    assert!(inside <= FLIES / 10, "{inside} still in the shadow");
}

#[test]
fn half_the_swarm_circles_the_lantern() {
    let f = ledge_wall();
    let people = Gray::new(160, 90);
    let drive = Drive {
        lamps: Lamps::one([80.0, 30.0], [1.0, 0.2, 0.2]),
        ..Drive::quiet(&f, &people, 1.0)
    };
    let mut swarm = Fireflies::new(&f, 23);
    for _ in 0..150 {
        swarm.step(&drive, DT);
    }
    let (sum, n) = swarm
        .positions()
        .step_by(2)
        .fold((0.0, 0.0), |(s, n), (p, _)| {
            (s + (p[0] - 80.0).hypot(p[1] - 30.0), n + 1.0)
        });
    assert!(sum / n < 45.0, "{}", sum / n);
}

#[test]
fn two_lanterns_share_the_half_that_circles() {
    let f = ledge_wall();
    let people = Gray::new(160, 90);
    let at = |x: f32| Lamp {
        pos: [x, 30.0],
        ..Lamp::default()
    };
    let drive = Drive {
        lamps: [at(40.0), at(120.0)].into_iter().collect(),
        ..Drive::quiet(&f, &people, 1.0)
    };
    let mut swarm = Fireflies::new(&f, 23);
    for _ in 0..150 {
        swarm.step(&drive, DT);
    }
    let near = |x: f32| {
        swarm
            .positions()
            .step_by(2)
            .filter(|(p, _)| (p[0] - x).hypot(p[1] - 30.0) < 45.0)
            .count()
    };
    let (left, right) = (near(40.0), near(120.0));
    assert!(left > FLIES / 8 && right > FLIES / 8, "{left} and {right}");
}

#[test]
fn the_hash_keeps_work_small_and_nothing_grows_once_it_is_running() {
    let f = fields((640, 360), None, None, None, &[]);
    // No ledge, corner or edge: they perch on a line across the lower wall.
    let mut swarm = Fireflies::new(&f, 24);
    assert!(swarm.perches().iter().all(|p| p[1] == 270.0));
    let people = Gray::from_fn(640, 360, |x, _| if x < 100 { 255 } else { 0 });
    let drive = Drive {
        lamps: Lamps::one([320.0, 120.0], [0.0; 3]),
        beat: 1.0,
        audio: 1.0,
        ..Drive::quiet(&f, &people, 1.0)
    };
    swarm.step(&drive, DT);
    // Spread over 27 by 15 cells, each sees a few dozen others, not all 260.
    assert!(swarm.work() < FLIES * FLIES / 4, "{}", swarm.work());
    let mut out = Rgba::default();
    for _ in 0..60 {
        swarm.step(&drive, DT);
        swarm.render(&mut out, [1.0; 4], &drive);
    }
    let caps = swarm.capacities();
    let frame_cap = out.data.capacity();
    for i in 0..300 {
        let d = Drive {
            intensity: if i < 150 { 1.0 } else { 0.0 },
            ..drive
        };
        swarm.step(&d, DT);
        swarm.render(&mut out, [1.0; 4], &d);
        assert!(swarm.work() <= FLIES * FLIES);
    }
    assert_eq!(swarm.capacities(), caps, "no buffer grew");
    assert_eq!(out.data.capacity(), frame_cap);
    // At intensity 0 three in ten fly.
    assert_eq!(swarm.active(), 78);
    swarm.step(&drive, f32::NAN);
    assert_eq!(swarm.work(), 0);
}

/// How far round the lantern the half that circles it goes in a second (the middle one of
/// them, in radians), six seconds after the swarm's clock stood at `clock`.
fn circling_pace(clock: f64) -> f32 {
    let f = ledge_wall();
    let people = Gray::new(160, 90);
    let lamp = [80.0f32, 30.0];
    let drive = Drive {
        lamps: Lamps::one(lamp, [1.0, 0.2, 0.2]),
        ..Drive::quiet(&f, &people, 1.0)
    };
    let mut swarm = Fireflies::new(&f, 23);
    swarm.set_clock(clock);
    for _ in 0..180 {
        swarm.step(&drive, DT);
    }
    let angles = |s: &Fireflies| -> Vec<f32> {
        s.positions()
            .step_by(2)
            .map(|(p, _)| (p[1] - lamp[1]).atan2(p[0] - lamp[0]))
            .collect()
    };
    let mut was = angles(&swarm);
    let mut gone = vec![0.0f32; was.len()];
    for _ in 0..30 {
        swarm.step(&drive, DT);
        let now = angles(&swarm);
        for ((g, a), b) in gone.iter_mut().zip(&was).zip(&now) {
            *g += (b - a + std::f32::consts::PI).rem_euclid(TAU) - std::f32::consts::PI;
        }
        was = now;
    }
    gone.sort_by(f32::total_cmp);
    gone[gone.len() / 2]
}

#[test]
fn after_thirty_days_they_circle_the_lantern_as_fast_as_at_ten_seconds() {
    let (early, late) = (circling_pace(4.0), circling_pace(30.0 * 86_400.0));
    // 1.2 radians a second, the pace the circle turns at. (An f32 clock had stopped by now,
    // and the half that circles hung still.)
    assert!((early - 1.2).abs() < 0.15, "{early} rad/s at 10 s");
    assert!((late - 1.2).abs() < 0.15, "{late} rad/s after 30 days");
}

/// What a second of flying adds to the speed of 260 fireflies with nowhere to go (scared off
/// their perches), too far apart to see each other over an even wall, so that only their
/// wandering moves them: its spread (variance, in pixels a second squared) across and down.
fn wander_in_a_second(rate: usize) -> [f64; 2] {
    let f = fields((840, 560), None, None, None, &[]);
    let people = Gray::new(840, 560);
    let drive = Drive::quiet(&f, &people, 1.0);
    let mut sum = [0.0f64; 2];
    for seed in 0..8 {
        let mut swarm = Fireflies::new(&f, seed);
        for (i, fly) in swarm.flies.iter_mut().enumerate() {
            fly.p = [40.0 + 40.0 * (i % 20) as f32, 30.0 + 40.0 * (i / 20) as f32];
            fly.v = [0.0; 2];
        }
        for _ in 0..rate {
            // Kept scared, they look for no perch.
            for fly in &mut swarm.flies {
                fly.scared = SCARED;
            }
            swarm.step(&drive, 1.0 / rate as f32);
        }
        for fly in &swarm.flies {
            sum[0] += f64::from(fly.v[0] * fly.v[0]);
            sum[1] += f64::from(fly.v[1] * fly.v[1]);
        }
    }
    sum.map(|s| s / (8 * FLIES) as f64)
}

#[test]
fn wandering_is_the_same_in_a_second_at_any_frame_rate_and_goes_both_ways() {
    // Across at 30 a second it is what it always was: pushes of up to 20 either way, 30 of
    // them, each for a thirtieth of a second: 20 * 20 / 3 / 30 = 4.44. (Before, it was half
    // that at 60, and nothing down.)
    for rate in [30, 60, 144] {
        for (axis, got) in wander_in_a_second(rate).into_iter().enumerate() {
            assert!(
                (got - 4.44).abs() < 0.6,
                "{got} at {rate} frames a second, axis {axis}"
            );
        }
    }
}
