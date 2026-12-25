#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::*;
use crate::room_fx::wonder_kit::fixture::{bare, reads_the_room, room};
use crate::room_fx::{Lamp, Lamps};

#[test]
fn the_tide_reads_the_room() {
    // Fifteen seconds: the first flood is halfway up the wall.
    reads_the_room(Tide::new, 150);
}

#[test]
fn a_flood_covers_the_shelf_and_leaves_a_puddle_that_drains() {
    let fields = room(0);
    let mut tide = Tide::new(&fields, 3);
    assert_eq!(tide.puddles().len(), 1, "one shelf");
    assert_eq!(tide.level(), LOW);
    let mut out = Rgba::default();
    let mut highest = 0.0f32;
    let mut puddle_seen = false;
    let (mut over, mut drained) = (false, false);
    for i in 0..450 {
        let drive = Drive {
            intensity: 1.0,
            t: f64::from(i) * 0.1,
            dt: 0.1,
            ..Drive::default()
        };
        tide.render(&mut out, &fields, &drive);
        let level = tide.level();
        assert!((0.0..=1.0).contains(&level), "{level}");
        highest = highest.max(level);
        // The water is well below the shelf (row 30) and the shelf is still wet.
        let surface = 90.0 * (1.0 - level);
        if surface > 36.0 && tide.puddles()[0] > 0.5 {
            assert!(out.get(40, 29)[3] > 0, "a puddle stands on the shelf");
            puddle_seen = true;
        }
        over |= puddle_seen && !tide.flooding();
        drained |= over && tide.level() == LOW && tide.puddles()[0] == 0.0;
    }
    assert!(highest > 0.7, "the flood rose over the shelf: {highest}");
    assert!(puddle_seen);
    assert!(over, "the tide went out again");
    assert!(drained);
}

#[test]
fn the_surface_climbs_the_edges_it_meets() {
    // Low tide on a wall with an upright edge running into the water, and on a bare one.
    let mut edges = crate::image::Gray::new(160, 90);
    for y in 60..90 {
        edges.set(80, y, 255);
    }
    let with = crate::room_fx::nature::fixture::fields((160, 90), Some(&edges), None, None, &[]);
    let lit_column = |fields: &RoomFields, x: u32| {
        let mut tide = Tide::new(fields, 1);
        let mut out = Rgba::default();
        tide.render(&mut out, fields, &Drive::default());
        (0..90).filter(|y| out.get(x, *y)[3] > 128).count()
    };
    let bare_wall = bare();
    // On the edge the water stands higher than far from it, and higher than in the same
    // column of a bare wall.
    assert!(lit_column(&with, 80) > lit_column(&with, 20));
    assert!(lit_column(&with, 80) > lit_column(&bare_wall, 80));
    // A loud beat or a trigger starts a flood at once.
    let mut tide = Tide::new(&with, 1);
    let mut out = Rgba::default();
    let pulled = Drive {
        trigger: 1.0,
        dt: 0.1,
        ..Drive::default()
    };
    tide.render(&mut out, &with, &pulled);
    assert!(tide.flooding());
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
fn the_water_heaps_up_under_every_controller() {
    let wall = bare();
    let mut tide = Tide::new(&wall, 1);
    let mut out = Rgba::default();
    for _ in 0..40 {
        let drive = Drive {
            lamps: lamps(&[[30.0, 20.0], [130.0, 20.0]], None),
            dt: 0.1,
            ..Drive::default()
        };
        tide.render(&mut out, &wall, &drive);
    }
    let lit = |x: u32| (0..90).filter(|y| out.get(x, *y)[3] > 0).count();
    assert!(lit(30) > lit(80) + 5, "{} and {}", lit(30), lit(80));
    assert!(lit(130) > lit(80) + 5, "{} and {}", lit(130), lit(80));
}
