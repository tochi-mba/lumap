#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::*;
use crate::room_fields::{Field, Layers};

/// Fields of a drawn scan.
pub(crate) fn scan(w: u32, h: u32, edges: &Gray, steps: &Gray, unreached: &Gray) -> RoomFields {
    RoomFields::compute(&Layers {
        size: (w, h),
        edges,
        off_wall: &Field::new(w, h),
        steps,
        unreached,
        features: &[],
        photo: &Rgba::default(),
        blur: None,
        projector_per_px: 1.0,
        reach: None,
    })
}

/// A 160 by 90 frame with a cast shadow from x 60 to 99 and y 30 to 59.
fn shadowed() -> RoomFields {
    let shadow = Gray::from_fn(160, 90, |x, y| {
        if (60..100).contains(&x) && (30..60).contains(&y) {
            255
        } else {
            0
        }
    });
    scan(160, 90, &Gray::new(160, 90), &Gray::new(160, 90), &shadow)
}

fn lit(out: &Rgba) -> impl Iterator<Item = (u32, u32)> + '_ {
    (0..out.height)
        .flat_map(move |y| (0..out.width).map(move |x| (x, y)))
        .filter(|(x, y)| out.get(*x, *y)[3] > 0)
}

fn drive(i: u32) -> Drive<'static> {
    Drive {
        color: [0.8, 0.6, 1.0, 1.0],
        intensity: 1.0,
        t: f64::from(i) / 30.0,
        dt: 1.0 / 30.0,
        ..Drive::default()
    }
}

#[test]
fn the_glow_is_on_the_rim_of_the_cast_shadow_and_leaks_into_it() {
    let fields = shadowed();
    let mut portals = ShadowPortals::new(&fields, 4);
    assert_eq!(portals.rims(), Rims::Shadows);
    let reach = ShadowPortals::reach(90);
    assert!((reach - 6.3).abs() < 1e-3);
    let mut out = Rgba::default();
    // The first frame, no time gone: no embers and no gate yet, only the rim and its bloom.
    portals.render(&mut out, &fields, &Drive::default());
    assert_eq!(portals.ember_count(), 0);
    assert_eq!(portals.gates().count(), 0);
    let bright = lit(&out)
        .filter(|(x, y)| out.get(*x, *y)[3] > 60)
        .inspect(|(x, y)| {
            let d = fields.unreached_dt.get(*x, *y);
            assert!(d < reach, "({x}, {y}) is {d} px from the rim");
        })
        .count();
    assert!(bright > 100, "the rim is drawn ({bright} px)");
    // Far out on the wall is true black.
    assert_eq!(out.get(10, 10), [0, 0, 0, 0]);
    let outside: u32 = (35..55).map(|y| u32::from(out.get(59, y)[3])).sum();
    let inside: u32 = (30..60)
        .flat_map(|y| (60..100).map(move |x| (x, y)))
        .map(|(x, y)| u32::from(out.get(x, y)[3]))
        .sum();
    assert!(outside > 1000, "outer rim glows brightly: {outside}");
    assert_eq!(inside, 0, "zero bleed inside solid unreached rectangle");
}

#[test]
fn embers_rise_off_the_rim_and_burn_out() {
    let fields = shadowed();
    let mut portals = ShadowPortals::new(&fields, 4);
    // A frame of 160 by 90 holds 520 * 14400 / 230400, about 33 embers.
    assert_eq!(portals.ember_room(), 33);
    let mut out = Rgba::default();
    // Until the first gate opens they come from the rim alone.
    for i in 0..45 {
        portals.render(&mut out, &fields, &drive(i));
        assert!(portals.ember_count() <= portals.ember_room());
        for [x, y] in portals.embers() {
            // Off the rim (x 60 to 99, y 30 to 59) and only ever up.
            assert!((59.0..101.0).contains(&x), "x {x}");
            assert!(y <= 60.0, "y {y}");
        }
    }
    assert!(portals.ember_count() > 5, "{}", portals.ember_count());
    assert!(portals.embers().any(|[_, y]| y < 27.0));
}

#[test]
fn a_gate_opens_soon_and_again_and_shuts_between() {
    let fields = shadowed();
    let mut portals = ShadowPortals::new(&fields, 4);
    let mut out = Rgba::default();
    let mut opened = 0;
    let mut was = false;
    for i in 0..900 {
        portals.render(&mut out, &fields, &drive(i));
        let now = portals.gates().count() == 1;
        opened += usize::from(now && !was);
        was = now;
        if let Some((at, r)) = portals.gates().next() {
            assert!(at[0] >= r - 0.1 && at[0] <= 160.0 - r + 0.1, "{at:?} {r}");
            assert!(at[1] >= r - 0.1 && at[1] <= 90.0 - r + 0.1, "{at:?} {r}");
        }
    }
    assert!((2..=3).contains(&opened), "{opened} in half a minute");
}

#[test]
fn steps_or_edges_stand_in_and_a_bare_wall_has_gates() {
    let mut line = Gray::new(160, 90);
    for x in 0..160 {
        line.set(x, 60, 255);
    }
    let none = Gray::new(160, 90);
    let mut out = Rgba::default();
    let stepped = scan(160, 90, &none, &line, &none);
    let mut portals = ShadowPortals::new(&stepped, 1);
    assert_eq!(portals.rims(), Rims::Steps);
    portals.render(&mut out, &stepped, &Drive::default());
    assert!(out.get(40, 60)[3] > 0);
    let edged = scan(160, 90, &line, &none, &none);
    assert_eq!(ShadowPortals::new(&edged, 1).rims(), Rims::Edges);
    // A bare wall: gates, always, from the first second on.
    let bare = scan(160, 90, &none, &none, &none);
    let mut portals = ShadowPortals::new(&bare, 1);
    assert_eq!(portals.rims(), Rims::Nothing);
    let mut dark = 0;
    for i in 0..900 {
        portals.render(&mut out, &bare, &drive(i));
        dark += usize::from(i > 30 && lit(&out).count() < 60);
    }
    assert!(dark < 30, "dark for {dark} frames");
    // A frame of nothing draws nothing.
    let mut empty = ShadowPortals::new(&RoomFields::default(), 1);
    empty.render(&mut out, &RoomFields::default(), &Drive::default());
    assert!(out.data.is_empty());
}

#[test]
fn the_borders_of_people_s_shadows_burn_and_shed_embers() {
    let none = Gray::new(160, 90);
    let bare = scan(160, 90, &none, &none, &none);
    let person = Gray::from_fn(160, 90, |x, y| {
        if (60..100).contains(&x) && (20..90).contains(&y) {
            255
        } else {
            0
        }
    });
    let mut portals = ShadowPortals::new(&bare, 1);
    let mut out = Rgba::default();
    let watched = Drive {
        people: Some(&person),
        ..Drive::default()
    };
    portals.render(&mut out, &bare, &watched);
    assert!(out.get(60, 50)[3] > 150, "the border of the shadow burns");
    assert!(out.get(80, 55)[3] < 20, "not its middle");
    let later = Drive {
        dt: 0.5,
        intensity: 1.0,
        ..watched
    };
    portals.render(&mut out, &bare, &later);
    assert!(portals.ember_count() > 0);
}

#[test]
fn every_lamp_holds_a_gate_of_its_colour_open_and_feels_it_blow() {
    let fields = shadowed();
    let mut portals = ShadowPortals::new(&fields, 4);
    let mut out = Rgba::default();
    for i in 0..30 {
        let lamp = |number, x, rgb, trigger| super::super::Lamp {
            number,
            pos: [x, 45.0],
            rgb,
            trigger,
            held: 0.0,
            shake: 0.0,
        };
        let pull = if i == 20 { 1.0 } else { 0.0 };
        let lamps = [
            lamp(1, 25.0, [1.0, 0.0, 0.0], 0.0),
            lamp(4, 135.0, [0.0, 0.0, 1.0], pull),
        ];
        let d = Drive {
            lamps: lamps.into_iter().collect(),
            ..drive(i)
        };
        portals.render(&mut out, &fields, &d);
        assert_eq!(portals.take_strikes(), if i == 20 { 1 << 4 } else { 0 });
    }
    let sum = |from: u32, c: usize| -> u64 {
        let at = (30..60).flat_map(|y| (from..from + 30).map(move |x| (x, y)));
        at.map(|(x, y)| u64::from(out.get(x, y)[c]) * u64::from(out.get(x, y)[3]))
            .sum()
    };
    assert!(sum(10, 0) > 2 * sum(10, 2), "red round the first");
    assert!(sum(120, 2) > 2 * sum(120, 0), "blue round the second");
}

#[test]
fn portals_never_bleed_inside_solid_unreached_tv_with_gates_and_embers() {
    let fields = shadowed();
    let mut portals = ShadowPortals::new(&fields, 4);
    let mut out = Rgba::default();
    for i in 0..120 {
        portals.render(&mut out, &fields, &drive(i));
        for y in 30..60 {
            for x in 60..100 {
                assert_eq!(
                    out.get(x, y),
                    [0, 0, 0, 0],
                    "bleed inside unreached TV at ({x}, {y}) on frame {i}"
                );
            }
        }
    }
}
