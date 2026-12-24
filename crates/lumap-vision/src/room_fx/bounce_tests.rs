#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::super::portals::tests::scan;
use super::super::{Lamp, Lamps};
use super::*;
use crate::image::Gray;

const W: u32 = 320;
const H: u32 = 180;
const DT: f64 = 1.0 / 30.0;

fn shelves() -> Gray {
    Gray::from_fn(W, H, |x, y| {
        if (y == 90 && (40..180).contains(&x)) || (y == 130 && (180..300).contains(&x)) {
            255
        } else {
            0
        }
    })
}

fn made() -> (RoomFields, Bounce) {
    let (solids, none) = (shelves(), Gray::new(W, H));
    let fields = scan(W, H, &solids, &none, &none);
    let bounce = Bounce::new(&fields, Some(&solids), 5);
    (fields, bounce)
}

fn drive(i: u32) -> Drive<'static> {
    Drive {
        color: [1.0, 0.45, 0.6, 1.0],
        intensity: 1.0,
        t: f64::from(i) * DT,
        dt: DT,
        ..Drive::default()
    }
}

#[test]
fn balls_never_lie_down_and_light_the_shelf_they_strike() {
    let (fields, mut bounce) = made();
    let mut out = Rgba::default();
    let (mut low, mut edge) = (0usize, 0u32);
    for i in 0..900 {
        bounce.render(&mut out, &fields, &drive(i));
        let n = bounce.positions().count();
        assert_eq!(n, 14);
        if i > 300 {
            low += bounce.positions().filter(|p| p[1] > 0.9 * H as f32).count();
        }
        let on = (40..180).filter(|x| out.get(*x, 90)[3] > 90).count() as u32;
        edge = edge.max(on);
    }
    assert!(low < 599 * 14 / 3, "{low} on the floor");
    assert!(edge > 25, "a strike lights the shelf: {edge}");
    // Not all of one colour.
    let colours: Vec<_> = bounce.colours([1.0, 0.45, 0.6]).collect();
    let far = |a: [f32; 3], b: [f32; 3]| (0..3).map(|c| (a[c] - b[c]).abs()).sum::<f32>();
    assert!(colours.iter().any(|c| far(*c, colours[0]) > 0.5));
}

#[test]
fn the_same_room_gives_the_same_picture() {
    let (fields, mut a) = made();
    let (_, mut b) = made();
    let (mut x, mut y) = (Rgba::default(), Rgba::default());
    for i in 0..60 {
        a.render(&mut x, &fields, &drive(i));
        b.render(&mut y, &fields, &drive(i));
    }
    assert_eq!(x.data, y.data);
}

#[test]
fn they_wind_together_and_burst_within_twenty_two_seconds() {
    let (fields, mut bounce) = made();
    let mut out = Rgba::default();
    let mut wound = None;
    let mut closest = f32::MAX;
    for i in 0..660 {
        bounce.render(&mut out, &fields, &drive(i));
        if bounce.winding() {
            wound = Some(i);
            let mean = bounce
                .positions()
                .fold([0.0; 2], |m, p| [m[0] + p[0] / 14.0, m[1] + p[1] / 14.0]);
            let wide = bounce
                .positions()
                .map(|p| (p[0] - mean[0]).hypot(p[1] - mean[1]))
                .sum::<f32>()
                / 14.0;
            closest = closest.min(wide);
        }
    }
    assert!(wound.is_some(), "no burst came");
    assert!(closest < 0.3 * H as f32, "{closest}");
}

#[test]
fn a_lamp_lends_its_colour_to_what_it_knocks_and_feels_it() {
    let (fields, mut bounce) = made();
    let mut out = Rgba::default();
    let green = [0.0, 1.0, 0.0];
    let lamps: Lamps = [(3u8, 90.0f32), (6, 230.0)]
        .into_iter()
        .map(|(number, x)| Lamp {
            number,
            pos: [x, 60.0],
            rgb: green,
            ..Lamp::default()
        })
        .collect();
    let mut struck = 0;
    let mut lent = 0;
    for i in 0..450 {
        bounce.render(&mut out, &fields, &Drive { lamps, ..drive(i) });
        struck |= bounce.take_strikes();
        lent = lent.max(
            bounce
                .colours([1.0, 0.45, 0.6])
                .filter(|c| *c == green)
                .count(),
        );
    }
    assert_eq!(struck, (1 << 3) | (1 << 6));
    assert!(lent > 1, "{lent}");
    assert_eq!(bounce.take_strikes(), 0);
}

#[test]
fn an_empty_room_and_no_scan_still_have_light_and_odd_input_breaks_nothing() {
    let none = Gray::new(W, H);
    let fields = scan(W, H, &none, &none, &none);
    let mut bounce = Bounce::new(&fields, None, 5);
    let mut out = Rgba::default();
    for i in 0..60 {
        bounce.render(&mut out, &fields, &drive(i));
    }
    assert!(out.data.chunks_exact(4).filter(|p| p[3] > 60).count() > 400);
    let odd = Drive {
        dt: f64::NAN,
        audio: f32::NAN,
        raw_beat: f32::INFINITY,
        ..drive(0)
    };
    bounce.render(&mut out, &fields, &odd);
    let dark = RoomFields::default();
    Bounce::new(&dark, None, 1).render(&mut out, &dark, &drive(1));
}
