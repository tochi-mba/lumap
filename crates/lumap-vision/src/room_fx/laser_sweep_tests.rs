#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::*;
use crate::image::Gray;
use crate::room_fx::nature::fixture::fields;
use crate::room_fx::wonder_kit::fixture::{bare, reads_the_room, room};
use crate::room_fx::{Lamp, Lamps};

#[test]
fn the_laser_sweep_reads_the_room() {
    reads_the_room(LaserSweep::new, 40);
}

/// The brightest column of row `y` in `out`.
fn brightest(out: &Rgba, y: u32) -> u32 {
    (0..out.width).max_by_key(|x| out.get(*x, y)[3]).unwrap()
}

#[test]
fn the_line_jogs_over_what_stands_off_the_wall() {
    // A block standing fully off the wall from x 60 to 100, rows 30 to 60; nothing else.
    let off = Field::from_fn(160, 90, |x, y| {
        if (60..100).contains(&x) && (30..60).contains(&y) {
            1.0
        } else {
            0.0
        }
    });
    let f = fields((160, 90), None, Some(&off), None, &[]);
    let mut sweep = LaserSweep::new(&f, 1);
    let mut out = Rgba::default();
    let step = Drive {
        dt: 0.1,
        ..Drive::default()
    };
    let mut checked = false;
    for _ in 0..70 {
        sweep.render(&mut out, &f, &step);
        if sweep.passes() > 0 {
            break;
        }
        let flat = brightest(&out, 10);
        if out.get(flat, 10)[3] > 0 && (75..95).contains(&flat) {
            // Over the block the sheet has already met it: the line there is well behind.
            let over = brightest(&out, 45);
            assert!(over + 8 < flat, "{over} on the block, {flat} on the wall");
            checked = true;
        }
    }
    assert!(checked, "the line crossed the block");
}

#[test]
fn edges_stay_outlined_behind_the_sheet_and_a_trigger_sends_a_new_pass() {
    let mut edges = Gray::new(160, 90);
    for y in 10..80 {
        edges.set(30, y, 255);
    }
    let f = fields((160, 90), Some(&edges), None, None, &[]);
    let mut sweep = LaserSweep::new(&f, 1);
    let mut out = Rgba::default();
    let step = Drive {
        dt: 0.1,
        ..Drive::default()
    };
    // Four seconds on, the sheet (28 px a second) is well past x 30.
    for _ in 0..40 {
        sweep.render(&mut out, &f, &step);
    }
    assert!(out.get(30, 50)[3] > 0, "the edge it passed stays lit");
    let early = out.get(30, 50)[3];
    let beside = out.get(12, 50)[3];
    assert!(beside < early / 3, "{beside}: the wall beside it does not");
    for _ in 0..25 {
        sweep.render(&mut out, &f, &step);
    }
    assert!(out.get(30, 50)[3] < early, "and fades");
    assert_eq!(sweep.passes(), 0);
    let pulled = Drive {
        trigger: 1.0,
        dt: 0.1,
        ..Drive::default()
    };
    sweep.render(&mut out, &f, &pulled);
    assert_eq!(sweep.passes(), 1);
    assert!(sweep.crossing(), "with a second sheet across it");
    // Two sweeps of the same room with the same seed draw the same frames.
    let r = room(0);
    let (mut a, mut b) = (LaserSweep::new(&r, 4), LaserSweep::new(&r, 4));
    let (mut oa, mut ob) = (Rgba::default(), Rgba::default());
    for _ in 0..20 {
        a.render(&mut oa, &r, &step);
        b.render(&mut ob, &r, &step);
    }
    assert_eq!(oa.data, ob.data);
}

/// Controllers at these places, numbered in order, one of them (if any) just pulled.
fn lamps(at: &[[f32; 2]], pulled: Option<usize>) -> Lamps {
    at.iter()
        .enumerate()
        .map(|(i, pos)| Lamp {
            number: i as u8,
            pos: *pos,
            rgb: [1.0, 0.0, 0.0],
            trigger: if pulled == Some(i) { 1.0 } else { 0.0 },
            ..Lamp::default()
        })
        .collect()
}

#[test]
fn every_controller_holds_a_line_of_its_own() {
    let f = bare();
    let mut sweep = LaserSweep::new(&f, 1);
    let mut out = Rgba::default();
    let drive = Drive {
        lamps: lamps(&[[50.0, 60.0], [120.0, 15.0]], None),
        ..Drive::default()
    };
    sweep.render(&mut out, &f, &drive);
    for x in [50u32, 120] {
        let column = (0..90).filter(|y| (x - 1..=x + 1).any(|x| out.get(x, *y)[3] > 0));
        assert_eq!(column.count(), 90, "a line from top to bottom at {x}");
    }
    // Midway between them there is next to nothing.
    assert!(out.get(85, 45)[3] < 12, "{:?}", out.get(85, 45));
}

#[test]
fn a_second_sheet_crosses_the_first_by_itself() {
    let f = room(0);
    let mut sweep = LaserSweep::new(&f, 2);
    let mut out = Rgba::default();
    let step = Drive {
        dt: 0.1,
        ..Drive::default()
    };
    let mut crossed = 0;
    let mut was = false;
    for _ in 0..600 {
        sweep.render(&mut out, &f, &step);
        crossed += u32::from(sweep.crossing() && !was);
        was = sweep.crossing();
    }
    assert!((2..=5).contains(&crossed), "{crossed} times in a minute");
}
