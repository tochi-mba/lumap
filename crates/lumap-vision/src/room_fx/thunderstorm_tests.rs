#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::*;
use crate::room_fx::wonder_kit::fixture::{lit, reads_the_room, room};
use crate::room_fx::{Lamp, Lamps};

#[test]
fn the_thunderstorm_reads_the_room() {
    reads_the_room(Thunderstorm::new, 20);
}

/// A storm on `fields` struck by a trigger, then `frames` frames of a twentieth of a second.
fn struck(fields: &RoomFields, seed: u32, frames: u32) -> (Thunderstorm, Rgba) {
    let mut storm = Thunderstorm::new(fields, seed);
    let mut out = Rgba::default();
    let step = |trigger: f32| Drive {
        trigger,
        dt: 0.05,
        ..Drive::default()
    };
    storm.render(&mut out, fields, &step(0.0));
    storm.render(&mut out, fields, &step(1.0));
    for _ in 0..frames {
        storm.render(&mut out, fields, &step(0.0));
    }
    (storm, out)
}

#[test]
fn the_flash_runs_from_the_front_of_the_room_to_the_back() {
    let f = room(0);
    // A twentieth of a second in: the box (standing off the wall) is lit, the bare wall not.
    let (storm, early) = struck(&f, 3, 1);
    assert!(storm.striking());
    let (box_middle, wall) = ((115, 55), (150, 12));
    assert!(early.get(box_middle.0, box_middle.1)[3] > 0);
    assert_eq!(
        early.get(wall.0, wall.1)[3],
        0,
        "the back of the room is still dark"
    );
    // Three tenths of a second in, the flash has reached the wall.
    let (_, late) = struck(&f, 3, 6);
    assert!(late.get(wall.0, wall.1)[3] > 0);
}

#[test]
fn the_box_throws_a_hard_shadow_across_the_wall() {
    let f = room(0);
    for seed in [1, 2, 3, 4] {
        // The flash has reached the wall either side of the box.
        let (_, out) = struck(&f, seed, 6);
        let sum = |xs: std::ops::Range<u32>| -> u32 {
            xs.flat_map(|x| (45..69).map(move |y| (x, y)))
                .map(|(x, y)| u32::from(out.get(x, y)[3]))
                .sum()
        };
        let (left, right) = (sum(90..99), sum(131..140));
        let (hi, lo) = (left.max(right), left.min(right).max(1));
        assert!(
            hi * 4 > lo * 5,
            "seed {seed}: {left} left of it, {right} right of it"
        );
    }
}

#[test]
fn the_edges_stay_burnt_in_violet_and_then_the_room_goes_dark() {
    let f = room(1);
    let (storm, out) = struck(&f, 2, 30);
    assert!(storm.striking());
    // The shelf's line (row 66, x 80 to 149): violet, more blue than red.
    let px = out.get(100, 66);
    assert!(px[3] > 30, "{px:?}");
    assert!(px[2] > px[0], "{px:?}");
    // Away from every edge, nothing.
    assert_eq!(out.get(130, 10)[3], 0);
    // After the strike only moonlight is left on the edges.
    let (storm, out) = struck(&f, 2, 100);
    assert!(!storm.striking());
    assert!(out.get(100, 66)[3] < 20);
    assert!(lit(&out) > 0);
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
fn lightning_strikes_the_controllers_one_after_another() {
    let f = room(0);
    let at = [[60.0, 60.0], [20.0, 70.0]];
    let mut storm = Thunderstorm::new(&f, 3);
    let mut out = Rgba::default();
    let mut hits = Vec::new();
    // Two strikes, each set off by a trigger nobody has located.
    for trigger in [0.0, 1.0, 0.0, 1.0] {
        let drive = |trigger: f32| Drive {
            trigger,
            lamps: lamps(&at, None),
            dt: 0.05,
            ..Drive::default()
        };
        storm.render(&mut out, &f, &drive(trigger));
        if trigger > 0.5 {
            hits.push(storm.strike.unwrap().hit.unwrap());
            // The bolt comes down on it: lit just above the controller.
            let p = hits[hits.len() - 1];
            let above = (p[0] as u32 - 4..p[0] as u32 + 4).any(|x| out.get(x, 50)[3] > 60);
            assert!(above, "a bolt above {p:?}");
            for _ in 0..100 {
                storm.render(&mut out, &f, &drive(0.0));
            }
            assert!(!storm.striking());
        }
    }
    assert_eq!(hits, at);
    // One whose trigger was just pulled is struck before its turn.
    let pulled = Drive {
        trigger: 1.0,
        lamps: lamps(&at, Some(1)),
        dt: 0.05,
        ..Drive::default()
    };
    storm.render(&mut out, &f, &pulled);
    assert_eq!(storm.strike.unwrap().hit, Some(at[1]));
}
