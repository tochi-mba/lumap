#![allow(clippy::unwrap_used)]
//! Drawn walls whose true outline is known. The camera is 640 by 400 and sees two projector
//! pixels in each of its own, so an edge 10 of its pixels off is 20 on the wall.

use super::*;

const W: u32 = 640;
const H: u32 = 400;
/// A door leaf, in camera pixels, and the same in projector pixels.
const LEAF: [f64; 4] = [200.0, 120.0, 440.0, 280.0];

struct Room {
    corr: Correspondence,
    white: Gray,
    black: Gray,
    lens: Option<LensDistortion>,
}

fn straight(lens: Option<&LensDistortion>, p: Vec2) -> Vec2 {
    lens.map_or(p, |l| l.undistort(p))
}

impl Room {
    /// A flat wall whose brightness at a straightened camera point is `paint`.
    fn new(lens: Option<LensDistortion>, paint: impl Fn(Vec2) -> u8) -> Self {
        let at = |x: u32, y: u32| {
            straight(
                lens.as_ref(),
                Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5),
            )
        };
        let proj: Vec<[f32; 2]> = (0..H)
            .flat_map(|y| (0..W).map(move |x| (x, y)))
            .map(|(x, y)| {
                let p = at(x, y).scale(2.0);
                [p.x as f32, p.y as f32]
            })
            .collect();
        Self {
            corr: Correspondence {
                cam_w: W,
                cam_h: H,
                proj_w: 1600,
                proj_h: 900,
                confidence: vec![255; proj.len()],
                band: Vec::new(),
                proj,
            },
            white: Gray::from_fn(W, H, |x, y| paint(at(x, y))),
            black: Gray::new(W, H),
            lens,
        }
    }

    fn snap(&self, outline: &[Vec2]) -> Snapped {
        let seen = Seen {
            corr: &self.corr,
            white: &self.white,
            black: &self.black,
            lens: self.lens.as_ref(),
            error: &|_| 1.0,
        };
        snap(&seen, outline, None)
    }
}

fn within(p: Vec2, r: [f64; 4]) -> bool {
    p.x >= r[0] && p.x < r[2] && p.y >= r[1] && p.y < r[3]
}

fn grown(r: [f64; 4], by: f64) -> [f64; 4] {
    [r[0] - by, r[1] - by, r[2] + by, r[3] + by]
}

/// The corners of a camera box in projector pixels, from the top left.
fn corners(r: [f64; 4]) -> Vec<Vec2> {
    [(r[0], r[1]), (r[2], r[1]), (r[2], r[3]), (r[0], r[3])]
        .map(|(x, y)| Vec2::new(x, y).scale(2.0))
        .to_vec()
}

fn worst(a: &[Vec2], b: &[Vec2]) -> f64 {
    a.iter()
        .zip(b)
        .map(|(a, b)| a.distance(*b))
        .fold(0.0, f64::max)
}

/// A pale leaf on a grey wall.
fn leaf(p: Vec2) -> u8 {
    if within(p, LEAF) {
        200
    } else {
        100
    }
}

#[test]
fn a_right_outline_stays_though_a_stronger_frame_is_near() {
    // The leaf's own edge is faint. Its frame, 8 camera pixels out, is four times stronger.
    let room = Room::new(None, |p| {
        if within(p, LEAF) {
            150
        } else if within(p, grown(LEAF, 8.0)) {
            120
        } else {
            240
        }
    });
    let truth = corners(LEAF);
    let got = room.snap(&truth);
    assert_eq!(got.sides, vec![SideSnap::Right; 4]);
    assert_eq!(got.corners, truth, "not a hair");
}

#[test]
fn corners_5_9_and_19_px_off_go_to_the_edge_and_stay_there() {
    let room = Room::new(None, leaf);
    let truth = corners(LEAF);
    let ways = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
    for (off, out) in [(5.0, true), (9.0, true), (9.0, false), (19.0, true)] {
        // Out from the middle all round, or each its own way.
        let by = off / std::f64::consts::SQRT_2;
        let rough: Vec<Vec2> = truth
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let (x, y) = ways[if out { i } else { (i * 3) % 4 }];
                *p + Vec2::new(x, y).scale(by)
            })
            .collect();
        let got = room.snap(&rough);
        let left = worst(&got.corners, &truth);
        assert!(left < 2.0, "{off} px off, {out}: {left} left, {got:?}");
        let again = room.snap(&got.corners);
        assert_eq!(again.sides, vec![SideSnap::Right; 4], "a second press");
        assert_eq!(again.corners, got.corners);
    }
}

#[test]
fn a_plain_wall_moves_nothing() {
    let rough = corners(LEAF);
    let got = Room::new(None, |_| 120).snap(&rough);
    assert_eq!(got.sides, vec![SideSnap::Left(Kept::NoEdge); 4]);
    assert_eq!(got.corners, rough);
}

#[test]
fn a_side_without_an_edge_is_left_and_the_others_still_go() {
    // The leaf runs on up to the ceiling: there is no top edge.
    let room = Room::new(None, |p| {
        if p.y < LEAF[3] {
            leaf(Vec2::new(p.x, 200.0))
        } else {
            100
        }
    });
    let rough = corners([LEAF[0] - 5.0, LEAF[1], LEAF[2] + 5.0, LEAF[3] + 5.0]);
    let got = room.snap(&rough);
    assert_eq!(got.sides[0], SideSnap::Left(Kept::NoEdge));
    assert_eq!(got.sides[1..], [SideSnap::Moved; 3]);
    assert!(worst(&got.corners, &corners(LEAF)) < 2.0, "{got:?}");
}

#[test]
fn two_edges_as_likely_leave_the_side_alone() {
    // The top is drawn midway between two equal steps, 4 camera pixels from each.
    let room = Room::new(None, |p| {
        if !within(p, LEAF) {
            100
        } else if p.y < LEAF[1] + 8.0 {
            150
        } else {
            200
        }
    });
    let rough = corners([LEAF[0], LEAF[1] + 4.0, LEAF[2], LEAF[3]]);
    let got = room.snap(&rough);
    assert_eq!(got.sides[0], SideSnap::Left(Kept::TwoEdges));
    assert_eq!(got.corners, rough);
}

#[test]
fn a_side_that_would_jump_while_the_others_fit_is_left() {
    let room = Room::new(None, leaf);
    let rough = corners([LEAF[0], LEAF[1] - 5.0, LEAF[2], LEAF[3]]);
    let got = room.snap(&rough);
    assert_eq!(got.sides[0], SideSnap::Left(Kept::OthersFit));
    assert_eq!(got.corners, rough);
}

#[test]
fn a_side_outside_the_picture_is_left() {
    let door = [540.0, 120.0, 700.0, 280.0];
    let room = Room::new(None, |p| if within(p, door) { 200 } else { 100 });
    let rough = corners(door);
    let got = room.snap(&rough);
    assert_eq!(got.sides[1], SideSnap::Left(Kept::OutOfPicture));
    assert_eq!(got.corners[1..3], rough[1..3]);
}

#[test]
fn where_the_white_photo_is_burnt_out_the_black_one_is_read() {
    let mut room = Room::new(None, |_| 255);
    let rough = corners(grown(LEAF, 4.0));
    let got = room.snap(&rough);
    assert_eq!(got.sides, vec![SideSnap::Left(Kept::Burnt); 4]);
    assert_eq!(got.corners, rough);
    room.black = Room::new(None, |p| if within(p, LEAF) { 60 } else { 10 }).white;
    let got = room.snap(&rough);
    assert!(worst(&got.corners, &corners(LEAF)) < 2.0, "{got:?}");
}

#[test]
fn a_bent_lens_is_straightened_first() {
    let lens = LensDistortion {
        k1: -0.08,
        ..LensDistortion::identity(W, H)
    };
    let room = Room::new(Some(lens), leaf);
    let got = room.snap(&corners(grown(LEAF, 4.0)));
    assert!(worst(&got.corners, &corners(LEAF)) < 2.5, "{got:?}");
}

#[test]
fn too_few_readings_move_nothing() {
    let mut room = Room::new(None, leaf);
    room.corr.proj.fill([f32::NAN; 2]);
    let rough = corners(grown(LEAF, 4.0));
    let got = room.snap(&rough);
    assert_eq!(got.sides, vec![SideSnap::Left(Kept::Unread); 4]);
    assert_eq!(got.corners, rough);
    assert!(!got.moved());
}

#[test]
fn an_outline_of_five_corners_is_snapped_too() {
    let house = [
        (200.0, 160.0),
        (320.0, 100.0),
        (440.0, 160.0),
        (440.0, 280.0),
        (200.0, 280.0),
    ]
    .map(|(x, y)| Vec2::new(x, y));
    let room = Room::new(None, |p| if holds(&house, p) { 200 } else { 100 });
    let truth = house.map(|p| p.scale(2.0));
    let middle = Vec2::new(640.0, 400.0);
    let rough = truth.map(|p| middle + (p - middle).scale(1.04));
    let got = room.snap(&rough);
    assert_eq!(got.sides, vec![SideSnap::Moved; 5], "{got:?}");
    assert!(worst(&got.corners, &truth) < 3.0, "{got:?}");
}
