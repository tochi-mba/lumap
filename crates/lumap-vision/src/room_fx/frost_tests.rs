#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::*;
use crate::image::Gray;
use crate::room_fx::wonder_kit::fixture::{bare, lit, reads_the_room, room};
use crate::room_fx::{Lamp, Lamps};

#[test]
fn the_frost_reads_the_room() {
    reads_the_room(Frost::new, 30);
}

#[test]
fn corners_and_shadows_freeze_first_then_edges_then_the_open_wall() {
    let fields = room(0);
    let frost = Frost::new(&fields, 2);
    let at = |x: u32, y: u32| frost.reach[(y * 160 + x) as usize];
    // The corner where the shelf meets its upright edge, then the middle of the shelf, then
    // open wall far from everything.
    let corner = fields.anchors.corners[0].at;
    let corner = at(corner[0] as u32, corner[1] as u32);
    let shelf = at(45, 30);
    let open = at(150, 10);
    assert!(corner < shelf, "{corner} then {shelf}");
    assert!(shelf < open, "{shelf} then {open}");
    // Inside the shadow beside the box, the frost needs no growing at all.
    assert_eq!(at(132, 55), 0.0);
    // A bare wall has nowhere cold: the frost never gets going.
    let blank = bare();
    let mut none = Frost::new(&blank, 2);
    let mut out = Rgba::default();
    for _ in 0..20 {
        none.render(
            &mut out,
            &blank,
            &Drive {
                dt: 1.0,
                ..Drive::default()
            },
        );
    }
    assert_eq!(lit(&out), 0);
}

#[test]
fn it_grows_holds_and_thaws_back_to_rime() {
    let fields = room(1);
    let mut frost = Frost::new(&fields, 3);
    let mut out = Rgba::default();
    let second = Drive {
        dt: 1.0,
        ..Drive::default()
    };
    // The frost by itself, without the times it all freezes at once.
    let most = 90.0 * 0.5;
    let grown = |t: f32| Frost::scheduled(t, 1.8, most);
    assert!(grown(5.0) < grown(20.0) && grown(20.0) < grown(GROW));
    assert_eq!(grown(GROW + HOLD * 0.5), most);
    assert!(grown(GROW + HOLD + THAW + 1.0) < 2.0, "a rime stays");
    // And with them: it is thick and thin by turns, never gone and never more than its most.
    let mut counts = Vec::new();
    for _ in 0..240 {
        frost.render(&mut out, &fields, &second);
        counts.push(lit(&out));
        let grown = frost.grown();
        assert!((0.0..=90.0).contains(&grown), "{grown}");
    }
    let (least, most) = (counts.iter().min().unwrap(), counts.iter().max().unwrap());
    assert!(*least > 0 && least * 2 < *most, "{least} to {most}");
}

#[test]
fn warmth_and_hands_keep_it_off_and_a_trigger_freezes_it_at_once() {
    let fields = room(0);
    let corner = fields.anchors.corners[0].at;
    let (cx, cy) = (corner[0] as u32, corner[1] as u32);
    let run = |drive: &Drive<'_>| {
        let mut frost = Frost::new(&fields, 3);
        let mut out = Rgba::default();
        for _ in 0..30 {
            frost.render(&mut out, &fields, drive);
        }
        out
    };
    let cold = run(&Drive {
        dt: 1.0,
        ..Drive::default()
    });
    assert!(cold.get(cx, cy)[3] > 0, "the corner has frozen");
    let warm = run(&Drive {
        dt: 1.0,
        lamps: Lamps::one(corner, [1.0; 3]),
        ..Drive::default()
    });
    assert!(
        warm.get(cx, cy)[3] < 20,
        "the controller keeps it warm: {}",
        warm.get(cx, cy)[3]
    );
    let hand = Gray::from_fn(160, 90, |_, _| 255);
    let held = run(&Drive {
        dt: 1.0,
        people: Some(&hand),
        ..Drive::default()
    });
    assert_eq!(lit(&held), 0, "a hand over it all melts it all");
    let mut frost = Frost::new(&fields, 3);
    let mut out = Rgba::default();
    frost.render(&mut out, &fields, &Drive::default());
    let before = frost.grown();
    let pulled = Drive {
        trigger: 1.0,
        ..Drive::default()
    };
    frost.render(&mut out, &fields, &pulled);
    // Within two seconds.
    for _ in 0..20 {
        let tenth = Drive {
            dt: 0.1,
            ..Drive::default()
        };
        frost.render(&mut out, &fields, &tenth);
    }
    assert!(
        frost.grown() > before * 5.0,
        "{} after {}",
        frost.grown(),
        before
    );
}

#[test]
fn every_controller_keeps_a_patch_of_its_own_warm() {
    let f = room(0);
    let at = [[45.0f32, 30.0], [115.0, 40.0]];
    let grown = |lamps: Lamps| {
        let mut frost = Frost::new(&f, 2);
        let mut out = Rgba::default();
        for _ in 0..35 {
            let drive = Drive {
                lamps,
                dt: 1.0,
                ..Drive::default()
            };
            frost.render(&mut out, &f, &drive);
        }
        at.map(|p| out.get(p[0] as u32, p[1] as u32)[3])
    };
    assert!(grown(Lamps::default()).iter().all(|a| *a > 0));
    let two = at.iter().enumerate().map(|(i, pos)| Lamp {
        number: i as u8,
        pos: *pos,
        ..Lamp::default()
    });
    let cooled = grown(two.collect());
    assert!(cooled.iter().all(|&a| a < 20), "{cooled:?}");
}

#[test]
fn frost_never_bleeds_inside_solid_unreached_tv_rectangle() {
    let tv = Gray::from_fn(160, 90, |x, y| {
        if (55..105).contains(&x) && (25..65).contains(&y) {
            255
        } else {
            0
        }
    });
    let f = crate::room_fx::nature::fixture::fields((160, 90), None, None, Some(&tv), &[]);
    let mut frost = Frost::new(&f, 7);
    let mut out = Rgba::default();
    for _ in 0..40 {
        frost.render(
            &mut out,
            &f,
            &Drive {
                dt: 1.0,
                intensity: 1.0,
                ..Drive::default()
            },
        );
    }
    assert!(lit(&out) > 50, "frost renders around the TV bezel");
    for y in 25..65 {
        for x in 55..105 {
            assert_eq!(
                out.get(x, y),
                [0, 0, 0, 0],
                "bleed inside unreached TV at ({x}, {y})"
            );
        }
    }
}
