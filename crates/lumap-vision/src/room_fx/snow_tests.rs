#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::*;
use crate::image::Gray;
use crate::room_features::FeatureKind;
use crate::room_fx::nature::fixture::{clear_is_black, feature, fields, lit};
use crate::room_fx::Lamps;

const DT: f32 = 1.0 / 30.0;
const TINT: [f32; 4] = [0.82, 0.92, 1.0, 1.0];

/// A 240 by 180 wall with one ledge from x 60 to 180 at about y 90.
fn ledge_wall() -> RoomFields {
    let ledge = feature(FeatureKind::Ledge, 0.25, 0.5, 0.75, 0.52);
    fields((240, 180), None, None, None, &[ledge])
}

#[test]
fn drifts_grow_on_the_ledge_and_a_gust_takes_them_off() {
    let f = ledge_wall();
    let people = Gray::new(240, 180);
    let drive = Drive::quiet(&f, &people, 1.0);
    let mut snow = Snowfall::new(&f, 3);
    assert_eq!(snow.ledges.len(), 1, "a real ledge: no ground is made up");
    let first = snow.settled();
    for _ in 0..360 {
        snow.step(&drive, DT);
    }
    let before = snow.settled();
    assert!(before > first * 1.2, "{first} to {before}");
    for (top, deep) in snow.drifts() {
        assert!((59.0..=181.0).contains(&top[0]), "{top:?}");
        assert!(deep >= 0.0 && (80.0..95.0).contains(&top[1]), "{top:?}");
    }
    // The first gust comes within 22 seconds, and leaves less than there was.
    let (mut least, mut smoke) = (before, 0);
    for _ in 0..420 {
        snow.step(&drive, DT);
        least = least.min(snow.settled());
        smoke = smoke.max(snow.motes());
    }
    assert!(least < 0.7 * before, "{before} to {least}");
    assert!(smoke > 5, "it smokes off: {smoke}");
}

#[test]
fn a_bare_wall_has_a_snowy_ground_and_the_same_seed_the_same_picture() {
    let f = fields((240, 180), None, None, None, &[]);
    let people = Gray::new(240, 180);
    let drive = Drive::quiet(&f, &people, 0.75);
    let picture = || {
        let mut snow = Snowfall::new(&f, 5);
        let mut out = Rgba::default();
        for _ in 0..30 {
            snow.step(&drive, DT);
            snow.render(&mut out, TINT, &drive);
        }
        assert!(snow.drifts().all(|(top, _)| top[1] > 130.0));
        out
    };
    let out = picture();
    assert_eq!(out, picture());
    assert!(lit(&out) > 0 && clear_is_black(&out));
    assert!(out.get(120, 171)[3] > 0, "the ground is lit");
}

#[test]
fn snow_lies_on_shoulders_and_is_shed_when_they_go() {
    let f = fields((240, 180), None, None, None, &[]);
    let block = |from: u32| {
        Gray::from_fn(240, 180, move |x, y| {
            if (from..from + 90).contains(&x) && y >= 60 {
                255
            } else {
                0
            }
        })
    };
    let (here, gone) = (block(40), Gray::new(240, 180));
    let mut snow = Snowfall::new(&f, 7);
    for _ in 0..150 {
        snow.step(&Drive::quiet(&f, &here, 1.0), DT);
    }
    assert!(snow.on_people() > 60.0, "{}", snow.on_people());
    let mut out = Rgba::default();
    snow.render(&mut out, TINT, &Drive::quiet(&f, &here, 1.0));
    assert!((58..60).any(|y| out.get(85, y)[3] > 60), "a white shoulder");
    let before = snow.motes();
    snow.step(&Drive::quiet(&f, &gone, 1.0), DT);
    assert_eq!(snow.on_people(), 0.0);
    assert!(snow.motes() > before + 10, "it falls off them");
}

#[test]
fn a_beat_makes_the_drifts_hop() {
    let f = ledge_wall();
    let people = Gray::new(240, 180);
    let mut snow = Snowfall::new(&f, 3);
    snow.step(&Drive::quiet(&f, &people, 1.0), DT);
    let quiet = snow.motes();
    // Half reactive, as a show is unless told otherwise.
    let beat = Drive {
        raw_beat: 1.0,
        beat: 0.5,
        ..Drive::quiet(&f, &people, 1.0)
    };
    snow.step(&beat, DT);
    assert!(snow.motes() > quiet, "{quiet} to {}", snow.motes());
}

#[test]
fn each_lamp_melts_the_drift_by_it_in_its_own_colour_and_a_pull_is_a_blast() {
    let f = ledge_wall();
    let people = Gray::new(240, 180);
    let lamps = |trigger: f32| -> Lamps {
        [
            (0, [75.0, 84.0], [1.0, 0.0, 0.0]),
            (1, [165.0, 84.0], [0.0, 1.0, 0.0]),
        ]
        .into_iter()
        .map(|(number, pos, rgb)| Lamp {
            number,
            pos,
            rgb,
            trigger: if number == 1 { trigger } else { 0.0 },
            held: 0.0,
            shake: 0.0,
        })
        .collect()
    };
    let with = |trigger: f32| Drive {
        lamps: lamps(trigger),
        ..Drive::quiet(&f, &people, 1.0)
    };
    let mut snow = Snowfall::new(&f, 3);
    for _ in 0..120 {
        snow.step(&with(0.0), DT);
    }
    let deep = |snow: &Snowfall, x: f32| {
        let near = |(top, d): ([f32; 2], f32)| ((top[0] - x).abs() < 1.0).then_some(d);
        snow.drifts().find_map(near).unwrap()
    };
    let middle = deep(&snow, 120.0);
    assert!(deep(&snow, 75.0) < middle && deep(&snow, 165.0) < middle);
    let mut out = Rgba::default();
    snow.render(&mut out, TINT, &with(0.0));
    let (red, green) = (out.get(75, 78), out.get(165, 78));
    assert!(red[3] > 0 && red[0] > red[1], "{red:?}");
    assert!(green[3] > 0 && green[1] > green[0], "{green:?}");
    assert_eq!(snow.take_touches(), 0);
    snow.step(&with(1.0), DT);
    assert_eq!(snow.take_touches(), 0b10, "only the one that was pulled");
    snow.step(&with(1.0), DT);
    assert_eq!(snow.take_touches(), 0, "held is not pulled again");
}

#[test]
fn nothing_grows_once_it_is_running_and_odd_time_is_no_time() {
    let f = ledge_wall();
    let people = Gray::from_fn(240, 180, |x, y| if x < 60 && y > 80 { 255 } else { 0 });
    let mut snow = Snowfall::new(&f, 9);
    let mut out = Rgba::default();
    let mut caps = None;
    for i in 0..400 {
        let drive = Drive {
            beat: if i % 15 < 2 { 1.0 } else { 0.0 },
            lamps: Lamps::one([100.0, 60.0], [0.2, 0.4, 1.0]),
            ..Drive::quiet(&f, &people, 1.0)
        };
        snow.step(&drive, DT);
        snow.render(&mut out, TINT, &drive);
        assert!(snow.motes() <= MOTES);
        if i > 5 {
            assert_eq!(*caps.get_or_insert(snow.capacities()), snow.capacities());
        }
    }
    let settled = snow.settled();
    for dt in [f32::NAN, 0.0, -1.0] {
        snow.step(&Drive::quiet(&f, &people, 1.0), dt);
    }
    assert_eq!(snow.settled(), settled);
    let tiny = fields((1, 1), None, None, None, &[]);
    let one = Gray::new(1, 1);
    let mut small = Snowfall::new(&tiny, 1);
    small.step(&Drive::quiet(&tiny, &one, 1.0), DT);
    small.render(&mut out, TINT, &Drive::quiet(&tiny, &one, 1.0));
}
