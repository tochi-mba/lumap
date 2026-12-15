#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::*;
use crate::image::Gray;
use crate::room_features::FeatureKind;
use crate::room_fx::nature::fixture::{clear_is_black, feature, fields, lit};
use crate::room_fx::Lamps;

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
