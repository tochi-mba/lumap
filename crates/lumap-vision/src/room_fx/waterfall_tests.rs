#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::*;
use crate::image::Gray;
use crate::room_features::FeatureKind;
use crate::room_fx::nature::fixture::{clear_is_black, feature, fields, lit};
use crate::room_fx::{Lamp, Lamps};

const DT: f32 = 1.0 / 30.0;
const TINT: [f32; 4] = [0.2, 0.65, 1.0, 1.0];

/// A 240 by 180 wall with one ledge from x 60 to 180 at about y 91.
fn ledge_wall() -> RoomFields {
    let ledge = feature(FeatureKind::Ledge, 0.25, 0.5, 0.75, 0.52);
    fields((240, 180), None, None, None, &[ledge])
}

/// The light in the box from `(x0, y0)` up to `(x1, y1)`.
fn light_in(out: &Rgba, [x0, y0, x1, y1]: [u32; 4]) -> u64 {
    let mut sum = 0;
    for y in y0..y1 {
        for x in x0..x1 {
            sum += u64::from(out.get(x, y)[3]);
        }
    }
    sum
}

#[test]
fn water_stands_on_a_level_ledge_and_falls_off_it() {
    let f = ledge_wall();
    let people = Gray::new(240, 180);
    let drive = Drive::quiet(&f, &people, 1.0);
    let mut fall = Waterfall::new(&f, 3);
    assert_eq!(fall.pools(), 1);
    let mut out = Rgba::default();
    for _ in 0..90 {
        fall.step(&drive, DT);
        fall.render(&mut out, TINT, &drive);
    }
    assert!(fall.pooled() > 60.0, "{}", fall.pooled());
    assert_eq!((out.width, out.height), (240, 180));
    assert!(out.get(120, 90)[3] > 60, "the pool stands on the ledge");
    // It always runs off the ends, and reaches the bottom.
    assert!(light_in(&out, [60, 100, 66, 175]) > 2000);
    assert!(light_in(&out, [174, 100, 180, 175]) > 2000);
    assert!(clear_is_black(&out));
    assert!(lit(&out) < 240 * 180, "between the falls the wall is dark");
}

#[test]
fn a_wall_with_no_ledge_makes_steps_of_its_own() {
    let f = fields((240, 180), None, None, None, &[]);
    let people = Gray::new(240, 180);
    let drive = Drive::quiet(&f, &people, 0.75);
    let picture = || {
        let mut fall = Waterfall::new(&f, 1);
        assert_eq!(fall.pools(), 4);
        let mut out = Rgba::default();
        for _ in 0..60 {
            fall.step(&drive, DT);
            fall.render(&mut out, TINT, &drive);
        }
        out
    };
    let out = picture();
    assert!(lit(&out) > 240 * 180 / 20 && clear_is_black(&out));
    assert_eq!(out, picture(), "the same seed, the same picture");
}

#[test]
fn a_flood_comes_down_now_and_then() {
    let f = ledge_wall();
    let people = Gray::new(240, 180);
    let drive = Drive::quiet(&f, &people, 0.75);
    let mut fall = Waterfall::new(&f, 3);
    let mut before = 0.0f32;
    // The first comes 17 to 24 seconds in.
    for _ in 0..480 {
        fall.step(&drive, DT);
        before = before.max(fall.running());
    }
    let mut most = 0.0f32;
    for _ in 0..360 {
        fall.step(&drive, DT);
        most = most.max(fall.running());
    }
    assert!(before < 0.6 && most > before + 0.2, "{before} then {most}");
}

#[test]
fn people_keep_the_wall_under_them_dry() {
    let f = ledge_wall();
    // Someone's shoulders under the ledge's left end, rows 120 to 131.
    let people = Gray::from_fn(240, 180, |x, y| {
        if (50..90).contains(&x) && (120..132).contains(&y) {
            255
        } else {
            0
        }
    });
    let nobody = Gray::new(240, 180);
    let under = [56, 136, 84, 172];
    let run = |people: &Gray| {
        let drive = Drive::quiet(&f, people, 1.0);
        let mut fall = Waterfall::new(&f, 1);
        let mut out = Rgba::default();
        for _ in 0..60 {
            fall.step(&drive, DT);
            fall.render(&mut out, TINT, &drive);
        }
        light_in(&out, under)
    };
    let (dry, wet) = (run(&people), run(&nobody));
    assert!(dry * 4 < wet, "{dry} under them, {wet} without");
}

#[test]
fn a_beat_sends_white_water_down_at_the_default_reaction() {
    let f = ledge_wall();
    let people = Gray::new(240, 180);
    let quiet = Drive::quiet(&f, &people, 0.75);
    let beat = Drive {
        raw_beat: 1.0,
        beat: 0.5,
        ..quiet
    };
    let mut fall = Waterfall::new(&f, 3);
    assert_eq!(fall.white_water(0.0), 0.0);
    fall.step(&beat, DT);
    assert!(fall.white_water(0.0) > 0.5);
    assert!(fall.white_water(90.0) < 0.01, "not half way yet");
    for _ in 0..13 {
        fall.step(&quiet, DT);
    }
    assert!(fall.white_water(90.0) > 0.4 && fall.white_water(0.0) < 0.01);
}

#[test]
fn water_parts_round_each_lamp_and_carries_its_colour_down() {
    let f = ledge_wall();
    let people = Gray::new(240, 180);
    let with = |trigger: f32| Drive {
        lamps: [
            (0, [95.0, 125.0], [1.0, 0.0, 0.0]),
            (1, [150.0, 125.0], [0.0, 1.0, 0.0]),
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
        .collect::<Lamps>(),
        ..Drive::quiet(&f, &people, 1.0)
    };
    let mut fall = Waterfall::new(&f, 3);
    let mut out = Rgba::default();
    for _ in 0..90 {
        fall.step(&with(0.0), DT);
        fall.render(&mut out, TINT, &with(0.0));
    }
    let bend = Bend::over(&with(0.0), 95.5, 91.0, 180.0, 0.5);
    assert!(
        bend.any() && bend.at(95.5, 125.0, 0.5).is_none(),
        "dry on it"
    );
    let beside = bend.at(104.0, 125.0, 0.5).unwrap();
    assert!(
        (95.0..104.0).contains(&beside.x),
        "it came round: {}",
        beside.x
    );
    // Below each lamp the water is its colour.
    let sum = |x0: u32, x1: u32| {
        let mut sum = [0u32; 3];
        for (x, y) in (x0..x1).flat_map(|x| (140..165).map(move |y| (x, y))) {
            let px = out.get(x, y);
            for c in 0..3 {
                sum[c] += u32::from(px[c]) * u32::from(px[3]) / 255;
            }
        }
        sum
    };
    let (red, green) = (sum(82, 108), sum(137, 163));
    assert!(red[0] > red[1] && red[0] > red[2], "{red:?}");
    assert!(green[1] > green[0] && green[1] > green[2], "{green:?}");
    assert_eq!(fall.take_touches(), 0);
    let fountain = |fall: &Waterfall| {
        let up = fall.drops().filter(|(_, k)| *k == DropKind::Fountain);
        up.count()
    };
    let few = fountain(&fall);
    fall.step(&with(1.0), DT);
    assert!(fountain(&fall) > few + 40, "a pull is a burst");
    assert_eq!(fall.take_touches(), 0b10, "felt by the one that was pulled");
}

#[test]
fn nothing_grows_once_it_is_running_and_odd_time_is_no_time() {
    let f = ledge_wall();
    let people = Gray::from_fn(240, 180, |x, y| {
        if (80..120).contains(&x) && (120..150).contains(&y) {
            255
        } else {
            0
        }
    });
    let drive = Drive {
        lamps: Lamps::one([150.0, 140.0], [1.0, 0.0, 0.5]),
        audio: 1.0,
        beat: 1.0,
        ..Drive::quiet(&f, &people, 1.0)
    };
    let mut fall = Waterfall::new(&f, 9);
    let mut out = Rgba::default();
    let mut caps = None;
    for i in 0..400 {
        fall.step(&drive, DT);
        fall.render(&mut out, [1.0; 4], &drive);
        assert!(fall.drops().count() <= DROPS);
        assert!(fall.pooled().is_finite() && fall.running() <= 1.2);
        if i > 5 {
            assert_eq!(*caps.get_or_insert(fall.capacities()), fall.capacities());
        }
    }
    let before = (fall.drops().count(), fall.time);
    for dt in [f32::NAN, 0.0, -1.0] {
        fall.step(&drive, dt);
    }
    assert_eq!((fall.drops().count(), fall.time), before);
    let tiny = fields((1, 1), None, None, None, &[]);
    let one = Gray::new(1, 1);
    let quiet = Drive::quiet(&tiny, &one, 1.0);
    let mut small = Waterfall::new(&tiny, 1);
    small.step(&quiet, DT);
    small.render(&mut out, TINT, &quiet);
}

#[test]
fn waterfall_clips_cleanly_inside_solid_unreached_tv_and_merges_broken_rails() {
    let tv = Gray::from_fn(240, 180, |x, y| {
        if (90..150).contains(&x) && (95..145).contains(&y) {
            255
        } else {
            0
        }
    });
    // Two adjacent rail segments on the same shelf above the TV should merge into one pool.
    let left = feature(FeatureKind::Ledge, 0.25, 0.30, 0.48, 0.31);
    let right = feature(FeatureKind::Ledge, 0.495, 0.305, 0.75, 0.315);
    // A rail sitting strictly inside the solid unreached TV interior must be ignored.
    let inside = feature(FeatureKind::Ledge, 0.40, 0.66, 0.60, 0.67);
    let f = fields((240, 180), None, None, Some(&tv), &[left, right, inside]);
    let people = Gray::new(240, 180);
    let drive = Drive::quiet(&f, &people, 1.0);
    let mut fall = Waterfall::new(&f, 3);
    assert_eq!(
        fall.pools(),
        1,
        "broken shelf merges into one pool and TV interior rail is ignored"
    );
    let mut out = Rgba::default();
    for _ in 0..90 {
        fall.step(&drive, DT);
        fall.render(&mut out, TINT, &drive);
    }
    assert!(lit(&out) > 200, "water renders outside the TV");
    for y in 95..145 {
        for x in 90..150 {
            assert_eq!(
                out.get(x, y),
                [0, 0, 0, 0],
                "bleed inside unreached TV at ({x}, {y})"
            );
        }
    }
}
