#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::*;
use crate::room_fx::wonder_kit::fixture::{bare, reads_the_room, room};

#[test]
fn the_window_light_reads_the_room() {
    reads_the_room(WindowLight::new, 20);
}

/// The first frame of the window light on `fields`: the low sun from the upper left.
fn first(fields: &RoomFields) -> Rgba {
    let mut sun = WindowLight::new(fields, 5);
    let mut out = Rgba::default();
    sun.render(&mut out, fields, &Drive::default());
    out
}

#[test]
fn the_box_throws_its_shadow_away_from_the_sun() {
    let fields = room(0);
    let out = first(&fields);
    // Down and to the right of the box (it stands from x 100 to 129, rows 40 to 69), just outside
    // the 6 px unreached stripe beside it, and up and to the left of it, both in the patch.
    let shadowed = out.get(138, 66)[3];
    let sunny = out.get(95, 45)[3];
    assert!(
        sunny > 0 && shadowed > 0,
        "{sunny} and {shadowed}: both in the patch"
    );
    assert!(
        f32::from(sunny) > 2.0 * f32::from(shadowed),
        "{sunny} then {shadowed}"
    );
    assert_eq!(
        out.get(132, 60),
        [0, 0, 0, 0],
        "zero bleed inside the unreached shadow stripe"
    );
    // On a bare wall the same place is in full sun.
    let open = first(&bare());
    assert!(
        open.get(138, 66)[3] > 2 * shadowed,
        "{}",
        open.get(138, 66)[3]
    );
}

#[test]
fn the_sun_crosses_the_sky_and_climbs_on_the_way() {
    let fields = room(1);
    let mut sun = WindowLight::new(&fields, 5);
    let (dir, low) = sun.sun();
    assert!(
        dir[0] < 0.0 && dir[1] < 0.0,
        "from up and to the left: {dir:?}"
    );
    let mut out = Rgba::default();
    let second = Drive {
        dt: 1.0,
        ..Drive::default()
    };
    let mut highest = low;
    for _ in 0..300 {
        sun.render(&mut out, &fields, &second);
        highest = highest.max(sun.sun().1);
    }
    let (dir, late) = sun.sun();
    assert!(
        dir[0] > 0.0 && dir[1] < 0.0,
        "now from up and to the right: {dir:?}"
    );
    assert!(
        highest > low + 0.3,
        "higher on the way over: {highest} after {low}"
    );
    assert!((late - low).abs() < 0.01, "as low at the far end");
}

#[test]
fn somebody_goes_by_outside_by_itself_and_on_a_trigger() {
    let fields = bare();
    let mut sun = WindowLight::new(&fields, 5);
    let mut out = Rgba::default();
    let step = |trigger: f32| Drive {
        trigger,
        dt: 0.1,
        ..Drive::default()
    };
    let mut gone_by = 0;
    let mut was = false;
    for _ in 0..900 {
        sun.render(&mut out, &fields, &step(0.0));
        gone_by += u32::from(sun.passing() && !was);
        was = sun.passing();
    }
    assert!(
        (2..=7).contains(&gone_by),
        "{gone_by} in a minute and a half"
    );
    let mut sun = WindowLight::new(&fields, 5);
    sun.render(&mut out, &fields, &step(1.0));
    assert!(sun.passing());
    // Half way across it stands in the light: less of it falls on the wall than without.
    let light = |out: &Rgba| -> u64 { out.data.chunks_exact(4).map(|p| u64::from(p[3])).sum() };
    let mut empty = WindowLight::new(&fields, 5);
    let mut plain = Rgba::default();
    for _ in 0..45 {
        sun.render(&mut out, &fields, &step(0.0));
        empty.render(&mut plain, &fields, &step(0.0));
    }
    assert!(light(&out) < light(&plain));
}

#[test]
fn window_light_never_bleeds_inside_solid_unreached_tv_rectangle() {
    use crate::image::Gray;
    use crate::room_fx::nature::fixture::fields;

    let tv = Gray::from_fn(160, 90, |x, y| {
        if (70..115).contains(&x) && (30..65).contains(&y) {
            255
        } else {
            0
        }
    });
    let f = fields((160, 90), None, None, Some(&tv), &[]);
    let out = first(&f);
    assert!(
        out.data.chunks_exact(4).filter(|p| p[3] > 0).count() > 200,
        "sun patch renders outside the TV"
    );
    for y in 30..65 {
        for x in 70..115 {
            assert_eq!(
                out.get(x, y),
                [0, 0, 0, 0],
                "bleed inside unreached TV at ({x}, {y})"
            );
        }
    }
}
