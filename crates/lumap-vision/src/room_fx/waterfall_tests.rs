#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::*;
use crate::image::Gray;
use crate::room_features::FeatureKind;
use crate::room_fx::nature::fixture::{clear_is_black, feature, fields, lit};
use crate::room_fx::Lamp;

const DT: f32 = 1.0 / 30.0;

/// A 120 by 80 wall with one ledge from x 30 to 90 at y 40.8 (cells 3 px wide: 20 of them).
fn ledge_wall() -> RoomFields {
    fields(
        (120, 80),
        None,
        None,
        None,
        &[feature(FeatureKind::Ledge, 0.25, 0.5, 0.75, 0.52)],
    )
}

#[test]
fn water_pools_on_a_level_ledge_and_spills_off_its_ends() {
    let f = ledge_wall();
    let people = Gray::new(120, 80);
    let drive = Drive::quiet(&f, &people, 1.0);
    let mut fall = Waterfall::new(&f, 3);
    assert_eq!(fall.pools(), 1);
    assert_eq!(fall.pooled(), 0.0);
    for _ in 0..300 {
        fall.step(&drive, DT);
    }
    // 150 drops a second land on it (300 square pixels): the ends pour that off only once
    // they are over 5 px deep, so the pool stands well over a pixel deep, never over full.
    let full = 20.0 * CELL_PX * CAPACITY;
    assert!(fall.pooled() > 60.0, "{}", fall.pooled());
    assert!(fall.pooled() <= full + 0.01, "{}", fall.pooled());
    assert!(fall.spilled() > 0);
    // Water poured off an end is beside the ledge and below it.
    let off_the_ends = fall
        .drops()
        .filter(|(p, k)| *k == DropKind::Spill && p[1] > 45.0 && (p[0] < 30.0 || p[0] > 90.0))
        .count();
    assert!(off_the_ends > 0);
    let mut out = Rgba::default();
    fall.render(&mut out, [0.3, 0.6, 1.0, 1.0], &drive);
    assert_eq!((out.width, out.height), (120, 80));
    assert!(out.get(60, 39)[3] > 0, "the pool stands on the ledge");
    assert!(lit(&out) > 0 && clear_is_black(&out));
}

#[test]
fn rain_bounces_off_people_instead_of_passing_through() {
    let f = fields((120, 80), None, None, None, &[]);
    assert_eq!(Waterfall::new(&f, 1).pools(), 0, "no ledge: no pool");
    // Someone's shoulders across the wall, rows 50 to 61.
    let people = Gray::from_fn(120, 80, |_, y| if (50..62).contains(&y) { 255 } else { 0 });
    let drive = Drive::quiet(&f, &people, 1.0);
    let mut fall = Waterfall::new(&f, 1);
    let mut seen = 0;
    for _ in 0..150 {
        fall.step(&drive, DT);
        // Never more than 7 px a frame: no drop jumps the 12 px band.
        let through = fall
            .drops()
            .filter(|(p, _)| p[1] > 64.0 && (10.0..110.0).contains(&p[0]))
            .count();
        assert_eq!(through, 0);
        seen += fall.drops().count();
    }
    assert!(seen > 0);
}

#[test]
fn the_fountain_runs_and_nothing_grows_once_it_is_running() {
    let f = ledge_wall();
    let people = Gray::from_fn(120, 80, |x, y| {
        if (40..60).contains(&x) && (60..70).contains(&y) {
            255
        } else {
            0
        }
    });
    let drive = Drive {
        lamps: [
            Lamp {
                pos: [90.0, 75.0],
                rgb: [1.0, 0.0, 0.5],
                trigger: 1.0,
                ..Lamp::default()
            },
            Lamp {
                pos: [20.0, 75.0],
                ..Lamp::default()
            },
        ]
        .into_iter()
        .collect(),
        trigger: 1.0,
        audio: 1.0,
        beat: 1.0,
        ..Drive::quiet(&f, &people, 1.0)
    };
    let mut fall = Waterfall::new(&f, 9);
    let mut out = Rgba::default();
    for _ in 0..60 {
        fall.step(&drive, DT);
        fall.render(&mut out, [1.0; 4], &drive);
    }
    let caps = fall.capacities();
    let frame_cap = out.data.capacity();
    for _ in 0..300 {
        fall.step(&drive, DT);
        fall.render(&mut out, [1.0; 4], &drive);
        assert!(fall.drops().count() <= DROPS);
    }
    assert_eq!(fall.capacities(), caps, "no buffer grew");
    assert_eq!(out.data.capacity(), frame_cap);
    assert!(fall.drops().any(|(_, k)| k == DropKind::Fountain));
    let pooled = fall.pooled();
    assert!(pooled.is_finite() && pooled <= 20.0 * CELL_PX * CAPACITY + 0.01);
    // A step that is not a number, or none, changes nothing.
    let before = fall.drops().count();
    fall.step(&drive, f32::NAN);
    fall.step(&drive, 0.0);
    assert_eq!(fall.drops().count(), before);
}
