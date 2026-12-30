#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::*;
use crate::image::Gray;
use crate::room_features::FeatureKind;
use crate::room_fx::nature::fixture::{clear_is_black, feature, fields, lit};
use crate::room_fx::{Lamp, Lamps};

const DT: f32 = 1.0 / 30.0;

/// A 120 by 80 wall with an unreached patch from x 50 to 69 and y 50 down to the floor (its
/// rim: 78 pixels), and clutter kept dark from x 36 to 84 and y 8 to 28 above it.
fn shadowed_wall() -> RoomFields {
    let shadow = Gray::from_fn(120, 80, |x, y| {
        if (50..70).contains(&x) && y >= 50 {
            255
        } else {
            0
        }
    });
    fields(
        (120, 80),
        None,
        None,
        Some(&shadow),
        &[feature(FeatureKind::Clutter, 0.3, 0.1, 0.7, 0.35)],
    )
}

#[test]
fn vines_sprout_on_the_rims_of_the_unreached_patches() {
    let f = shadowed_wall();
    let vines = ShadowVines::new(&f, 4);
    // Every other pixel of the 78-pixel rim.
    assert_eq!(vines.seeds().len(), 39);
    for s in vines.seeds() {
        assert_eq!(
            f.unreached_edges.get(s[0] as u32, s[1] as u32),
            1.0,
            "{s:?}"
        );
    }
    let people = Gray::new(120, 80);
    let drive = Drive::quiet(&f, &people, 1.0);
    let mut vines = vines;
    for _ in 0..20 {
        vines.step(&drive, DT);
    }
    assert!(vines.tip_count() > 0);
    // The first segments start on the rim.
    let (a, _) = vines.segments().next().unwrap();
    assert!(vines.seeds().contains(&a), "{a:?}");
}

#[test]
fn vines_grow_but_never_into_the_clutter() {
    let f = shadowed_wall();
    let people = Gray::new(120, 80);
    let mut vines = ShadowVines::new(&f, 11);
    for i in 0..600 {
        let drive = Drive {
            beat: if i % 15 < 2 { 1.0 } else { 0.0 },
            ..Drive::quiet(&f, &people, 1.0)
        };
        vines.step(&drive, DT);
    }
    assert!(vines.segments().count() > 50);
    for (a, b) in vines.segments() {
        for p in [a, b] {
            assert!(f.clutter_keep.sample(p[0], p[1]) >= 0.5, "{p:?}");
            assert!((0.0..120.0).contains(&p[0]) && (0.0..80.0).contains(&p[1]));
        }
    }
    let mut out = Rgba::default();
    vines.render(
        &mut out,
        [0.2, 1.0, 0.6, 1.0],
        &Drive::quiet(&f, &people, 1.0),
    );
    assert!(lit(&out) > 0 && clear_is_black(&out));
}

#[test]
fn vines_creep_along_the_room_s_edges() {
    // One upright edge at x 60 and nothing else: it is where they sprout, and they climb it.
    let edges = Gray::from_fn(120, 80, |x, _| if x == 60 { 255 } else { 0 });
    let f = fields((120, 80), Some(&edges), None, None, &[]);
    let people = Gray::new(120, 80);
    let drive = Drive::quiet(&f, &people, 1.0);
    let mut vines = ShadowVines::new(&f, 2);
    assert!(vines.seeds().iter().all(|s| s[0] == 60.5));
    for _ in 0..120 {
        vines.step(&drive, DT);
    }
    let (sum, n) = vines.segments().fold((0.0, 0usize), |(s, n), (_, b)| {
        (s + (b[0] - 60.5).abs(), n + 1)
    });
    assert!(n > 0);
    assert!(sum / (n as f32) < 10.0, "{}", sum / n as f32);
    // A wall with nothing at all sprouts from the floor.
    let bare = fields((120, 80), None, None, None, &[]);
    let floor = ShadowVines::new(&bare, 2);
    assert_eq!(floor.seeds().len(), 8);
    assert!(floor.seeds().iter().all(|s| s[1] == 79.5));
}

#[test]
fn people_shed_pollen_and_nothing_grows_once_it_is_running() {
    let f = shadowed_wall();
    let people = Gray::from_fn(120, 80, |_, y| if y >= 40 { 255 } else { 0 });
    let mut vines = ShadowVines::new(&f, 5);
    let mut out = Rgba::default();
    let (fr, pr) = (&f, &people);
    let drive_at = move |i: i32| Drive {
        beat: if i % 10 < 2 { 1.0 } else { 0.0 },
        lamps: Lamps::one([20.0, 20.0], [0.0; 3]),
        ..Drive::quiet(fr, pr, 1.0)
    };
    for i in 0..100 {
        vines.step(&drive_at(i), DT);
        vines.render(&mut out, [1.0; 4], &drive_at(i));
    }
    let caps = vines.capacities();
    let frame_cap = out.data.capacity();
    for i in 100..500 {
        vines.step(&drive_at(i), DT);
        vines.render(&mut out, [1.0; 4], &drive_at(i));
        assert!(vines.tip_count() <= TIPS);
        assert!(vines.segments().count() <= SEGMENTS);
        assert!(vines.spores().0 <= SPORES);
    }
    assert_eq!(vines.capacities(), caps, "no buffer grew");
    assert_eq!(out.data.capacity(), frame_cap);
    assert!(
        vines.spores().1 > 0,
        "people brushing the vines shed pollen"
    );
}

#[test]
fn shoots_end_in_flowers_that_do_not_crowd() {
    let f = fields((240, 180), None, None, None, &[]);
    let people = Gray::new(240, 180);
    let drive = Drive::quiet(&f, &people, 0.75);
    let picture = || {
        let mut vines = ShadowVines::new(&f, 3);
        let mut out = Rgba::default();
        for _ in 0..240 {
            vines.step(&drive, DT);
            vines.render(&mut out, [0.1, 1.0, 0.65, 1.0], &drive);
        }
        let places: Vec<[f32; 2]> = vines.flowers().map(|(p, _)| p).collect();
        assert!(places.len() >= 10, "{}", places.len());
        for (i, a) in places.iter().enumerate() {
            for b in &places[..i] {
                assert!((a[0] - b[0]).hypot(a[1] - b[1]) >= 5.0, "{a:?} on {b:?}");
            }
        }
        out
    };
    let out = picture();
    assert_eq!(out, picture(), "the same seed, the same plant");
    // Pink flowers on a green plant.
    let count = |is: fn(&[u8]) -> bool| {
        let lit = out.data.chunks_exact(4).filter(|p| p[3] > 80);
        lit.filter(|p| is(p)).count()
    };
    assert!(count(|p| p[0] > 150 && p[1] < 120) > 20);
    assert!(count(|p| p[1] > 120 && p[0] < 100) > 20);
}

#[test]
fn a_wave_of_bloom_goes_through_the_flowers_now_and_then() {
    let f = fields((240, 180), None, None, None, &[]);
    let people = Gray::new(240, 180);
    let drive = Drive::quiet(&f, &people, 0.75);
    let mut vines = ShadowVines::new(&f, 3);
    let burst = |vines: &ShadowVines| vines.flowers.iter().filter(|f| f.burst > 0.0).count();
    for _ in 0..440 {
        vines.step(&drive, DT);
    }
    assert_eq!(burst(&vines), 0, "not before 15 seconds");
    for _ in 0..300 {
        vines.step(&drive, DT);
    }
    assert!(burst(&vines) > 8, "{}", burst(&vines));
}

#[test]
fn a_beat_runs_up_the_stems_and_shakes_pollen_at_the_default_reaction() {
    let f = fields((240, 180), None, None, None, &[]);
    let people = Gray::new(240, 180);
    let quiet = Drive::quiet(&f, &people, 0.75);
    let mut vines = ShadowVines::new(&f, 3);
    for _ in 0..200 {
        vines.step(&quiet, DT);
    }
    let shed = vines.spores().1;
    let beat = Drive {
        raw_beat: 1.0,
        beat: 0.5,
        ..quiet
    };
    vines.step(&beat, DT);
    assert!(vines.spores().1 >= shed + 6);
    assert!(vines.beat_at.0 > 0.0 && vines.beat_at.1 > 0.5);
}

#[test]
fn it_flowers_for_each_lamp_and_a_pull_bursts_only_those() {
    let f = fields((240, 180), None, None, None, &[]);
    let people = Gray::new(240, 180);
    let with = |trigger: f32| Drive {
        lamps: [
            (0, [60.0, 110.0], [1.0, 0.0, 0.0]),
            (1, [180.0, 110.0], [0.0, 0.0, 1.0]),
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
        .collect(),
        ..Drive::quiet(&f, &people, 1.0)
    };
    let mut vines = ShadowVines::new(&f, 3);
    for _ in 0..360 {
        vines.step(&with(0.0), DT);
    }
    let of = |vines: &ShadowVines, n: u8| vines.flowers().filter(|(_, l)| *l == Some(n)).count();
    assert!(of(&vines, 0) > 1 && of(&vines, 1) > 1);
    let red = vines.flowers.iter().find(|f| f.lamp == 0).unwrap();
    let tone = red.tone.unwrap();
    assert!(tone[0] > tone[2]);
    assert_eq!(vines.take_touches(), 0);
    vines.step(&with(1.0), DT);
    assert_eq!(vines.take_touches(), 0b10);
    for f in &vines.flowers {
        assert_eq!(f.burst > 0.0, f.lamp == 1, "only the pulled one's");
    }
}

#[test]
fn vines_never_bleed_inside_solid_unreached_tv_rectangle() {
    let tv = Gray::from_fn(240, 180, |x, y| {
        if (80..160).contains(&x) && (60..120).contains(&y) {
            255
        } else {
            0
        }
    });
    let f = fields((240, 180), None, None, Some(&tv), &[]);
    let people = Gray::new(240, 180);
    let drive = Drive::quiet(&f, &people, 1.0);
    let mut vines = ShadowVines::new(&f, 7);
    let mut out = Rgba::default();
    for _ in 0..180 {
        vines.step(&drive, DT);
        vines.render(&mut out, [0.2, 1.0, 0.6, 1.0], &drive);
    }
    assert!(lit(&out) > 100, "vines render around the TV rim");
    for y in 60..120 {
        for x in 80..160 {
            assert_eq!(
                out.get(x, y),
                [0, 0, 0, 0],
                "bleed inside unreached TV at ({x}, {y})"
            );
        }
    }
}
