#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::*;
use crate::room_fx::wonder_kit::fixture::{bare, reads_the_room, room};
use crate::room_fx::{Lamp, Lamps};

#[test]
fn the_black_hole_reads_the_room() {
    reads_the_room(BlackHole::new, 30);
}

#[test]
fn it_opens_in_the_emptiest_stretch_of_wall() {
    let f = room(0);
    let hole = BlackHole::new(&f, 1);
    let at = hole.at();
    let empty = f.edge_dt.sample(at[0], at[1]);
    // The middle of the picture is nearer an edge than where it opens.
    assert!(empty > 20.0, "{empty} from the nearest edge at {at:?}");
    assert!(empty > f.edge_dt.sample(80.0, 45.0));
    // On a bare wall it opens in the middle.
    assert_eq!(BlackHole::new(&bare(), 1).at(), [80.0, 45.0]);
}

/// The pixels lit off the real edges and away from the hole's disc, after a trigger and
/// `seconds` of swelling.
fn ghosts(fields: &RoomFields, seconds: u32) -> usize {
    let mut hole = BlackHole::new(fields, 1);
    let mut out = Rgba::default();
    let step = |trigger: f32| Drive {
        trigger,
        dt: 0.1,
        ..Drive::default()
    };
    hole.render(&mut out, fields, &step(0.0));
    hole.render(&mut out, fields, &step(1.0));
    for _ in 0..seconds * 10 {
        hole.render(&mut out, fields, &step(0.0));
    }
    assert!(hole.pull() > RESTING * 2.0, "swelling: {}", hole.pull());
    let c = hole.at();
    (0..160u32)
        .flat_map(|x| (0..90u32).map(move |y| (x, y)))
        .filter(|&(x, y)| {
            let far = (x as f32 + 0.5 - c[0]).hypot(y as f32 + 0.5 - c[1]) > 20.0;
            far && fields.edge_dt.get(x, y) > 2.0 && out.get(x, y)[3] > 30
        })
        .count()
}

#[test]
fn as_it_swells_the_ghosts_of_the_rooms_edges_are_drawn_in() {
    // Six seconds into a swell there is far more to see than on a bare wall, where only the
    // disc and the stars falling in are: the ghosts of the edges, off the real ones.
    let (with, without) = (ghosts(&room(0), 6), ghosts(&bare(), 6));
    assert!(with > without + 200, "{with} against {without}");
}

#[test]
fn it_collapses_and_springs_back_and_a_controller_drags_it() {
    let f = room(1);
    let mut hole = BlackHole::new(&f, 1);
    let mut out = Rgba::default();
    let mut most = 0.0f32;
    for _ in 0..210 {
        hole.render(
            &mut out,
            &f,
            &Drive {
                dt: 0.1,
                ..Drive::default()
            },
        );
        most = most.max(hole.pull());
    }
    // The first swell came nine and a half seconds in, is just over, and the next is not due.
    assert!(most > 0.6, "{most}");
    assert!(
        hole.pull() < RESTING + 0.05 && hole.pull() > 0.0,
        "{}",
        hole.pull()
    );
    let start = hole.at();
    let lamp = [20.0, 20.0];
    for _ in 0..30 {
        hole.render(
            &mut out,
            &f,
            &Drive {
                dt: 0.1,
                lamps: Lamps::one(lamp, [1.0; 3]),
                ..Drive::default()
            },
        );
    }
    let now = hole.at();
    let before = (start[0] - lamp[0]).hypot(start[1] - lamp[1]);
    let after = (now[0] - lamp[0]).hypot(now[1] - lamp[1]);
    assert!(
        after < before * 0.2,
        "{after} from the controller, was {before}"
    );
}

/// A controller, its light bar red for an even number and blue for an odd one.
fn lamp(number: u8, pos: [f32; 2], trigger: f32) -> Lamp {
    let rgb = if number.is_multiple_of(2) {
        [1.0, 0.0, 0.0]
    } else {
        [0.0, 0.0, 1.0]
    };
    Lamp {
        number,
        pos,
        rgb,
        trigger,
        ..Lamp::default()
    }
}

/// `frames` frames of a twentieth of a second with these controllers in the picture.
fn go(hole: &mut BlackHole, f: &RoomFields, lamps: &[Lamp], frames: u32) -> Rgba {
    let mut out = Rgba::default();
    for _ in 0..frames {
        let drive = Drive {
            dt: 0.05,
            lamps: lamps.iter().copied().collect(),
            ..Drive::default()
        };
        hole.render(&mut out, f, &drive);
    }
    out
}

/// The pull of the hole of controller `number`.
fn pull_of(hole: &BlackHole, number: u8) -> f32 {
    let mut all = hole.holes();
    all.find(|(n, _, _)| *n == Some(number)).unwrap().2
}

#[test]
fn every_controller_has_a_hole_of_its_own_and_never_more_than_the_cap() {
    let f = room(0);
    let mut hole = BlackHole::new(&f, 1);
    let (a, b) = (lamp(2, [30.0, 60.0], 0.0), lamp(5, [140.0, 20.0], 0.0));
    // The second listed first: the holes still go by number.
    go(&mut hole, &f, &[b, a], 80);
    let all: Vec<_> = hole.holes().collect();
    assert_eq!(all.len(), 2);
    assert_eq!((all[0].0, all[1].0), (Some(2), Some(5)));
    for ((_, at, _), l) in all.iter().zip([a, b]) {
        assert!((at[0] - l.pos[0]).hypot(at[1] - l.pos[1]) < 2.0, "{at:?}");
    }
    // Two more, and a fifth and sixth who find no hole left.
    let crowd = [
        a,
        b,
        lamp(0, [80.0, 80.0], 0.0),
        lamp(1, [80.0, 8.0], 0.0),
        lamp(3, [10.0, 10.0], 0.0),
        lamp(4, [150.0, 80.0], 0.0),
    ];
    for _ in 0..40 {
        go(&mut hole, &f, &crowd, 1);
        assert!(hole.holes().count() <= MOST_HOLES);
    }
    let mut numbers: Vec<_> = hole.holes().filter_map(|(n, _, _)| n).collect();
    numbers.sort_unstable();
    assert_eq!(numbers, [0, 1, 2, 5], "nobody lost the hole they had");
}

#[test]
fn a_hole_leans_to_the_colour_of_its_controllers_light_bar() {
    let f = bare();
    let mut hole = BlackHole::new(&f, 1);
    let at = [[40.0, 45.0], [120.0, 45.0]];
    let out = go(
        &mut hole,
        &f,
        &[lamp(0, at[0], 0.0), lamp(1, at[1], 0.0)],
        100,
    );
    // All the light round each: more red round the red one, more blue round the blue one.
    let sum = |c: [f32; 2], channel: usize| -> u32 {
        let (x, y) = (c[0] as u32, c[1] as u32);
        (x - 15..x + 15)
            .flat_map(|x| (y - 15..y + 15).map(move |y| (x, y)))
            .map(|(x, y)| u32::from(out.get(x, y)[channel]))
            .sum()
    };
    assert!(2 * sum(at[0], 0) > 3 * sum(at[0], 2));
    assert!(2 * sum(at[1], 2) > 3 * sum(at[0], 2));
}

#[test]
fn a_trigger_swells_only_the_hole_of_its_own_controller() {
    let f = room(0);
    let mut hole = BlackHole::new(&f, 1);
    let calm = [lamp(0, [30.0, 60.0], 0.0), lamp(1, [140.0, 20.0], 0.0)];
    go(&mut hole, &f, &calm, 60);
    let pulled = [calm[0], lamp(1, calm[1].pos, 1.0)];
    go(&mut hole, &f, &pulled, 1);
    // Five seconds on: the first swell by itself would only have come at nine and a half.
    go(&mut hole, &f, &calm, 100);
    assert!(pull_of(&hole, 1) > RESTING * 2.0, "{}", pull_of(&hole, 1));
    assert!(pull_of(&hole, 0) < RESTING + 0.05, "{}", pull_of(&hole, 0));
}

#[test]
fn two_brought_close_merge_once_and_part_once() {
    let f = room(0);
    let mut hole = BlackHole::new(&f, 1);
    let pair = |gap: f32| {
        [
            lamp(0, [80.0 - gap * 0.5, 45.0], 0.0),
            lamp(1, [80.0 + gap * 0.5, 45.0], 0.0),
        ]
    };
    go(&mut hole, &f, &pair(70.0), 80);
    assert_eq!(hole.holes().count(), 2);
    // How often the number of holes changes over `frames` with the controllers `gap` apart,
    // shaking by `shake`.
    let mut changes = |gap: f32, shake: f32, frames: u32| {
        let (mut n, mut last) = (0, hole.holes().count());
        for i in 0..frames {
            let off = if i % 20 < 10 { shake } else { -shake };
            go(&mut hole, &f, &pair(gap + off), 1);
            let now = hole.holes().count();
            n += u32::from(now != last);
            last = now;
        }
        (n, last)
    };
    // A quarter of the short side is 22.5 pixels, and 0.4 of it 36.
    assert_eq!(changes(15.0, 0.0, 200), (1, 1), "merged, once");
    // Shaken about between the two distances: still one.
    assert_eq!(changes(26.0, 6.0, 200), (0, 1));
    assert_eq!(changes(60.0, 0.0, 200), (1, 2), "parted, once");
    assert_eq!(changes(30.0, 5.0, 200), (0, 2), "and still two");
}

#[test]
fn a_controller_that_leaves_takes_its_hole_and_the_last_one_goes_home() {
    let f = room(0);
    let mut hole = BlackHole::new(&f, 1);
    let (a, b) = (lamp(0, [30.0, 60.0], 0.0), lamp(1, [140.0, 20.0], 0.0));
    go(&mut hole, &f, &[a, b], 80);
    go(&mut hole, &f, &[b], 10);
    assert_eq!(hole.holes().count(), 2, "still closing");
    go(&mut hole, &f, &[b], 20);
    let left: Vec<_> = hole.holes().map(|(n, _, _)| n).collect();
    assert_eq!(left, [Some(1)]);
    go(&mut hole, &f, &[], 200);
    let left: Vec<_> = hole.holes().collect();
    assert_eq!((left.len(), left[0].0), (1, None));
    let home = BlackHole::new(&f, 1).at();
    assert!((left[0].1[0] - home[0]).hypot(left[0].1[1] - home[1]) < 1.0);
}

#[test]
fn with_no_controller_in_the_picture_there_is_one_hole_at_home_as_ever() {
    let f = room(1);
    let (mut none, mut outside) = (BlackHole::new(&f, 1), BlackHole::new(&f, 1));
    let away = lamp(3, [-40.0, 20.0], 0.0);
    for _ in 0..30 {
        let a = go(&mut none, &f, &[], 1);
        let b = go(&mut outside, &f, &[away], 1);
        assert_eq!(a.data, b.data);
        assert_eq!(none.holes().count(), 1);
        assert_eq!(none.at(), BlackHole::new(&f, 1).at());
        assert!((none.pull() - RESTING).abs() < 0.031);
    }
}
