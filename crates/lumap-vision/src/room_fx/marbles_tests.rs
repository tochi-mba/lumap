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
        if (y == 70 && (30..180).contains(&x)) || (y == 120 && (150..290).contains(&x)) {
            255
        } else {
            0
        }
    })
}

fn made(solids: &Gray) -> (RoomFields, MarbleRun) {
    let none = Gray::new(W, H);
    let fields = scan(W, H, solids, &none, &none);
    let run = MarbleRun::new(&fields, Some(solids), 5);
    (fields, run)
}

fn drive(i: u32) -> Drive<'static> {
    Drive {
        color: [0.3, 1.0, 0.8, 1.0],
        intensity: 1.0,
        t: f64::from(i) * DT,
        dt: DT,
        ..Drive::default()
    }
}

#[test]
fn a_rolling_marble_lights_the_ledge_under_it() {
    let (fields, mut run) = made(&shelves());
    assert!(!run.drew_its_own_run());
    let mut out = Rgba::default();
    let mut most = 0;
    for i in 0..300 {
        run.render(&mut out, &fields, &drive(i));
        assert!(run.positions().count() <= 48);
        let lit = (30..180).filter(|x| out.get(*x, 70)[3] > 100).count();
        most = most.max(lit);
    }
    assert!(most > 25, "{most} px of the ledge");
    assert!(run.positions().count() > 4);
}

#[test]
fn a_cascade_comes_within_twenty_five_seconds() {
    let (fields, mut run) = made(&shelves());
    let mut out = Rgba::default();
    let mut most = 0;
    for i in 0..750 {
        run.render(&mut out, &fields, &drive(i));
        most = most.max(run.positions().count());
    }
    assert!((1..=2).contains(&run.cascades()), "{}", run.cascades());
    assert!(most > 18, "{most}");
}

#[test]
fn a_bare_wall_gets_a_run_of_light_of_its_own() {
    let (fields, mut run) = made(&Gray::new(W, H));
    assert!(run.drew_its_own_run());
    let mut out = Rgba::default();
    for i in 0..60 {
        run.render(&mut out, &fields, &drive(i));
    }
    assert!(out.data.chunks_exact(4).filter(|p| p[3] > 30).count() > 600);
    let dark = RoomFields::default();
    MarbleRun::new(&dark, None, 1).render(&mut out, &dark, &drive(1));
}

#[test]
fn each_lamp_shoots_marbles_of_its_colour_and_a_handful_at_its_trigger() {
    let (fields, mut run) = made(&shelves());
    let mut out = Rgba::default();
    let of =
        |run: &MarbleRun, c: [f32; 3]| run.colours([0.3, 1.0, 0.8]).filter(|v| *v == c).count();
    let (red, blue) = ([1.0, 0.0, 0.0], [0.0, 0.0, 1.0]);
    let mut struck = 0;
    for i in 0..150 {
        let lamp = |number, x, rgb, trigger| Lamp {
            number,
            pos: [x, 90.0],
            rgb,
            trigger,
            held: 0.0,
            shake: 0.0,
        };
        let pull = if i == 100 { 1.0 } else { 0.0 };
        let lamps: Lamps = [lamp(0, 60.0, red, 0.0), lamp(5, 250.0, blue, pull)]
            .into_iter()
            .collect();
        let before = of(&run, blue);
        run.render(&mut out, &fields, &Drive { lamps, ..drive(i) });
        struck |= run.take_strikes();
        if i == 99 {
            assert!(of(&run, red) >= 1 && of(&run, blue) >= 1);
            assert_eq!(struck, 0);
        }
        if i == 100 {
            assert!(of(&run, blue) > before, "the first of the handful");
        }
    }
    assert_eq!(struck, 1 << 5);
    assert!(of(&run, blue) >= 4, "{}", of(&run, blue));
}
