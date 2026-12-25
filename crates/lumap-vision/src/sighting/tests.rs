#![allow(clippy::unwrap_used)]

use super::*;
use crate::physics::rng::Rng;
use lumap_core::geom::Homography;

/// A made-up camera, 128 by 72, 15 pictures a second, in a made-up room.
#[derive(Clone)]
struct Room {
    /// The projection's corners in the picture, from its own top left clockwise; `None` for a
    /// camera that does not look at it.
    wall: Option<[Vec2; 4]>,
    /// What a light square adds, in levels.
    light: f64,
    /// What the room has without it.
    base: f64,
    /// How much of the projector's light comes back from everywhere else, in levels.
    thrown: f64,
    noise: f64,
    delay: f64,
    television: bool,
    lamp: bool,
    walker: bool,
    /// Something that hides this part of the projection (`0..=1`: left, top, right, bottom).
    hidden: Option<[f64; 4]>,
    /// The camera sends nothing between these seconds.
    stall: Option<(f64, f64)>,
    /// Which projector's patchwork.
    output: usize,
}

const WIDTH: u32 = 128;
const HEIGHT: u32 = 72;

/// One pixel of the made-up camera, as far as it is the same in every picture.
struct Place {
    x: f64,
    y: f64,
    /// The room's own light here.
    unlit: f64,
    /// How much each square of the patchwork throws here.
    shares: [f64; SQUARES],
    /// The square that lands here, if the projection does.
    square: Option<usize>,
    /// How much of that square's light the wall gives back here.
    paint: f64,
}

fn quad(l: f64, t: f64, r: f64, b: f64) -> [Vec2; 4] {
    [
        Vec2::new(l, t),
        Vec2::new(r, t),
        Vec2::new(r, b),
        Vec2::new(l, b),
    ]
}

impl Default for Room {
    fn default() -> Self {
        Self {
            wall: Some(quad(0.15, 0.15, 0.85, 0.85)),
            light: 90.0,
            base: 25.0,
            thrown: 0.0,
            noise: 3.0,
            delay: 0.3,
            television: false,
            lamp: false,
            walker: false,
            hidden: None,
            stall: None,
            output: 0,
        }
    }
}

impl Room {
    /// A camera that looks at the sofa, with the projector's light thrown back at it.
    fn sofa() -> Self {
        Self {
            wall: None,
            thrown: 60.0,
            ..Self::default()
        }
    }

    /// What of every pixel's light stays the same from picture to picture, in rows: worked out
    /// once for the room, as each picture then only has to add up what changes.
    fn places(&self) -> Vec<Place> {
        let map = self.wall.map(|w| Homography::unit_square_to(w).unwrap());
        (0..WIDTH * HEIGHT)
            .map(|i| {
                let x = (f64::from(i % WIDTH) + 0.5) / f64::from(WIDTH);
                let y = (f64::from(i / WIDTH) + 0.5) / f64::from(HEIGHT);
                // Nearer squares throw a little more: the swap shows faintly, one side against
                // the other.
                let shares = std::array::from_fn(|i| {
                    let (cx, cy) = (
                        ((i % COLS) as f64 + 0.5) / COLS as f64 - 0.5,
                        ((i / COLS) as f64 + 0.5) / ROWS as f64 - 0.5,
                    );
                    1.0 + 0.8 * (cx * (x - 0.5) + cy * (y - 0.5)) * 4.0
                });
                let square = map
                    .as_ref()
                    .and_then(|m| m.unmap(Vec2::new(x, y)))
                    .filter(|p| {
                        let inside = (0.0..1.0).contains(&p.x) && (0.0..1.0).contains(&p.y);
                        let hidden = self
                            .hidden
                            .is_some_and(|h| p.x > h[0] && p.x < h[2] && p.y > h[1] && p.y < h[3]);
                        inside && !hidden
                    })
                    .map(|p| (p.y * ROWS as f64) as usize * COLS + (p.x * COLS as f64) as usize);
                Place {
                    x,
                    y,
                    unlit: self.base * (0.7 + 0.3 * (x * 9.0).sin() * (y * 7.0).cos()),
                    shares,
                    square,
                    paint: 0.8 + 0.2 * (x * 23.0).sin(),
                }
            })
            .collect()
    }

    /// The light of the pixel at `place`, `at` seconds, beside its noise.
    fn pixel(&self, place: &Place, lit: &[f64; SQUARES], at: f64) -> f64 {
        let (x, y) = (place.x, place.y);
        let mut v = place.unlit;
        if self.thrown > 0.0 {
            let mut sum = 0.0;
            for (s, share) in lit.iter().zip(&place.shares) {
                sum += s * share;
            }
            v += self.thrown * sum / SQUARES as f64;
        }
        if let Some(square) = place.square {
            v += self.light * lit[square] * place.paint;
        }
        if self.television && (0.05..0.3).contains(&x) && (0.5..0.8).contains(&y) {
            let cut = (at * 0.7).floor() + (x * 20.0).floor() * 3.0;
            v += 60.0 + 55.0 * (cut * 12.9898).sin();
        }
        if self.lamp && (x - 0.8).hypot(y - 0.2) < 0.08 {
            v += 120.0;
        }
        if self.walker {
            let there = (at * 0.15).fract();
            if (x - there).abs() < 0.06 && y > 0.3 {
                v *= 0.3;
            }
        }
        v
    }

    /// What the judge says once it says anything, at most `seconds` after the start.
    fn judged(&self, seed: u64, seconds: f64) -> Option<(Sighting, f64)> {
        let patchwork = Patchwork::for_output(self.output);
        let mut judge = Judge::new(patchwork);
        let mut rng = Rng::new(seed);
        let places = self.places();
        let mut asked = 0.0;
        for n in 0..(seconds * 15.0) as u32 {
            let at = f64::from(n) / 15.0 + rng.range(0.0, 0.02);
            if self.stall.is_some_and(|(a, b)| at > a && at < b) {
                continue;
            }
            let mut lit = [0.0; SQUARES];
            for (i, l) in lit.iter_mut().enumerate() {
                // Before the patchwork arrives in the picture the wall is black.
                let shown = at >= self.delay;
                let s = state(at - self.delay) * patchwork.sign(i);
                *l = if shown { f64::midpoint(1.0, s) } else { 0.0 };
            }
            let mut rgba = Vec::with_capacity((WIDTH * HEIGHT * 4) as usize);
            for place in &places {
                let grain = rng.range(-1.0, 1.0) + rng.range(-1.0, 1.0);
                let v = self.pixel(place, &lit, at) + grain * self.noise;
                let v = v.round().clamp(0.0, 255.0) as u8;
                rgba.extend_from_slice(&[v, v, v, 255]);
            }
            judge.push((WIDTH, HEIGHT), &rgba, at);
            if at - asked >= 0.5 {
                asked = at;
                if let Some(said) = judge.verdict() {
                    return Some((said, at));
                }
            }
        }
        None
    }

    fn says(&self, seed: u64) -> Sighting {
        self.judged(seed, 11.0).unwrap().0
    }
}

#[test]
fn the_rhythm_never_changes_more_than_twice_in_a_second_and_is_half_light() {
    assert!(RHYTHM.iter().sum::<f64>().abs() < 1e-9);
    let swaps: Vec<f64> = (0..32)
        .filter(|i| (RHYTHM[i % 16] - RHYTHM[(i + 15) % 16]).abs() > 1.0)
        .map(|i| i as f64 * STEP)
        .collect();
    assert_eq!(swaps.len(), 16, "eight in a round");
    for from in &swaps {
        let in_a_second = swaps
            .iter()
            .filter(|t| **t >= *from && **t < from + 1.0)
            .count();
        assert!(in_a_second <= 2, "{in_a_second} changes from {from}");
    }
    // It is unlike itself at every delay, so only one fits.
    for late in 1..=8 {
        let same: f64 = (0..16).map(|i| RHYTHM[i] * RHYTHM[(i + late) % 16]).sum();
        assert!(same.abs() <= 4.0, "{late}: {same}");
    }
}

#[test]
fn a_swap_fades_and_the_total_light_stays_level() {
    assert!((state(0.2) - 1.0).abs() < 1e-9);
    assert!((state(3.0 * STEP + 0.05)).abs() < 1e-9, "half way");
    assert!((state(3.0 * STEP + 0.2) + 1.0).abs() < 1e-9);
    assert!((state(ROUND + 0.2) - state(0.2)).abs() < 1e-9);
    for output in 0..3 {
        let total = |s: f64| -> u64 {
            let g = Patchwork::for_output(output).render(s, 200, 60, 40);
            g.data.iter().map(|v| u64::from(*v)).sum()
        };
        assert_eq!(total(1.0), total(-1.0));
        assert_eq!(total(1.0), total(0.0));
    }
}

#[test]
fn every_patch_of_three_by_three_squares_is_the_only_one_of_its_kind() {
    let mut seen = std::collections::HashSet::new();
    for output in 0..3 {
        let p = Patchwork::for_output(output);
        assert_eq!(p.0.iter().filter(|l| **l).count(), SQUARES / 2);
        for (row, col) in (0..2).flat_map(|r| (0..4).map(move |c| (r, c))) {
            let patch: Vec<bool> = (0..9)
                .map(|i| p.0[(row + i / 3) * COLS + col + i % 3])
                .collect();
            let mut ways = std::collections::HashSet::new();
            let mut now = patch;
            for _ in 0..4 {
                now = (0..9).map(|i| now[(2 - i % 3) * 3 + i / 3]).collect();
                let flipped: Vec<bool> = (0..9).map(|i| now[i / 3 * 3 + 2 - i % 3]).collect();
                ways.insert(now.clone());
                ways.insert(flipped);
            }
            assert_eq!(ways.len(), 8, "a patch looks the same two ways up");
            for way in ways {
                assert!(seen.insert(way), "a patch comes twice");
            }
        }
    }
}

#[test]
fn a_camera_that_sees_the_whole_projection_says_so_with_its_delay() {
    for (seed, delay) in [(1, 0.1), (2, 0.7), (3, 1.5), (4, 2.9)] {
        for output in 0..3 {
            let room = Room {
                delay,
                output,
                ..Room::default()
            };
            let (said, after) = room.judged(seed, 11.0).unwrap();
            assert_eq!(said.answer, Answer::All, "{delay} {output}: {said:?}");
            assert!((said.delay.unwrap() - delay).abs() < 0.12, "{said:?}");
            assert_eq!(said.turn, Some(Turn::default()), "{said:?}");
            assert_eq!(said.advice(), None);
            assert!(after < ROUND + delay + 1.1, "told after {after} s");
            let corners = said.corners.unwrap();
            for (c, w) in corners.iter().zip(room.wall.unwrap()) {
                assert!(c.distance(w) < 0.05, "{corners:?}");
            }
        }
    }
}

#[test]
fn it_is_seen_from_the_side_in_daylight_and_with_a_room_full_of_life() {
    let side = [
        Vec2::new(0.15, 0.1),
        Vec2::new(0.85, 0.25),
        Vec2::new(0.8, 0.75),
        Vec2::new(0.2, 0.95),
    ];
    let rooms = [
        (
            "from the side",
            Room {
                wall: Some(side),
                ..Room::default()
            },
        ),
        (
            "daylight",
            Room {
                light: 4.0,
                base: 170.0,
                ..Room::default()
            },
        ),
        (
            "life",
            Room {
                television: true,
                lamp: true,
                thrown: 20.0,
                wall: Some(quad(0.35, 0.1, 0.95, 0.75)),
                ..Room::default()
            },
        ),
        (
            "small",
            Room {
                wall: Some(quad(0.35, 0.35, 0.65, 0.65)),
                ..Room::default()
            },
        ),
        (
            "a stall",
            Room {
                stall: Some((2.0, 3.0)),
                ..Room::default()
            },
        ),
    ];
    for (name, room) in rooms {
        let said = room.says(7);
        assert_eq!(said.answer, Answer::All, "{name}: {said:?}");
    }
    let walker = Room {
        walker: true,
        ..Room::default()
    }
    .says(8);
    assert!(walker.sees(), "{walker:?}");
}

#[test]
fn it_says_which_way_the_picture_is_turned() {
    let [a, b, c, d] = quad(0.2, 0.2, 0.8, 0.8);
    let upright = quad(0.36, 0.05, 0.64, 0.95);
    let ways = [
        (
            [c, d, a, b],
            Turn {
                quarters: 2,
                mirrored: false,
            },
        ),
        (
            [b, a, d, c],
            Turn {
                quarters: 0,
                mirrored: true,
            },
        ),
        (
            [upright[1], upright[2], upright[3], upright[0]],
            Turn {
                quarters: 1,
                mirrored: false,
            },
        ),
        (
            [upright[3], upright[0], upright[1], upright[2]],
            Turn {
                quarters: 3,
                mirrored: false,
            },
        ),
    ];
    for (wall, turn) in ways {
        let said = Room {
            wall: Some(wall),
            ..Room::default()
        }
        .says(11);
        assert_eq!(said.turn, Some(turn), "{said:?}");
        assert_eq!(said.answer, Answer::All, "{said:?}");
        let mirrored = said.advice().is_some_and(|a| a.contains("mirror"));
        assert_eq!(mirrored, turn.mirrored);
    }
}

#[test]
fn out_of_view_and_hidden_are_two_pieces_of_advice() {
    let left = Room {
        wall: Some(quad(-0.25, 0.2, 0.6, 0.85)),
        ..Room::default()
    }
    .says(21);
    assert_eq!(left.answer, Answer::Part, "{left:?}");
    assert_eq!(left.off, vec![Side::Left], "{left:?}");
    assert_eq!(left.advice().unwrap(), "Turn the camera to the left.");
    let squares = left.squares.unwrap();
    assert_eq!(squares[0], Square::OutOfView);
    assert_eq!(squares[COLS - 1], Square::Seen);

    let close = Room {
        wall: Some(quad(-0.2, -0.2, 1.2, 1.2)),
        ..Room::default()
    }
    .says(22);
    assert_eq!(close.answer, Answer::Part, "{close:?}");
    assert!(close.advice().unwrap().contains("Move the camera back"));

    let hidden = Room {
        hidden: Some([0.66, 0.5, 1.0, 1.0]),
        ..Room::default()
    }
    .says(23);
    assert_eq!(hidden.answer, Answer::Part, "{hidden:?}");
    assert!(hidden.off.is_empty(), "{hidden:?}");
    let advice = hidden.advice().unwrap();
    assert!(advice.contains("at the lower right"), "{advice}");
}

#[test]
fn the_sofa_a_lamp_and_a_television_are_not_the_projector() {
    let rooms = [
        ("light thrown back", Room::sofa()),
        (
            "a television",
            Room {
                television: true,
                lamp: true,
                ..Room::sofa()
            },
        ),
        (
            "somebody",
            Room {
                walker: true,
                thrown: 10.0,
                ..Room::sofa()
            },
        ),
        (
            "a dark room",
            Room {
                thrown: 0.0,
                base: 4.0,
                ..Room::sofa()
            },
        ),
    ];
    for (name, room) in rooms {
        let (said, after) = room.judged(31, 11.0).unwrap();
        assert!(!said.sees(), "{name}: {said:?}");
        assert!(after <= 10.5, "{name}: told after {after} s");
        assert!(said.advice().is_some());
    }
    assert_eq!(Room::sofa().says(32).answer, Answer::No);
}

/// A room with the projector's light somewhere behind the camera, its insides by chance.
fn elsewhere(rng: &mut Rng) -> Room {
    Room {
        wall: None,
        thrown: rng.range(0.0, 80.0),
        base: rng.range(2.0, 120.0),
        noise: rng.range(0.5, 8.0),
        delay: rng.range(0.0, 3.0),
        television: rng.unit() < 0.5,
        lamp: rng.unit() < 0.5,
        walker: rng.unit() < 0.4,
        output: (rng.unit() * 3.0) as usize,
        ..Room::default()
    }
}

/// Rooms number `runs` of the made-up ones: always the same rooms, whichever part asks.
fn never_a_false_yes(runs: std::ops::Range<u64>) {
    let mut rng = Rng::new(99);
    for run in 0..runs.end {
        let room = elsewhere(&mut rng);
        if !runs.contains(&run) {
            continue;
        }
        let said = room.says(run + 1000);
        assert!(!said.sees(), "run {run}: {said:?}");
    }
}

// Forty rooms, in parts that run beside each other.
#[test]
fn a_camera_turned_away_is_never_told_that_it_sees_the_wall_part_1() {
    never_a_false_yes(0..10);
}

#[test]
fn a_camera_turned_away_is_never_told_that_it_sees_the_wall_part_2() {
    never_a_false_yes(10..20);
}

#[test]
fn a_camera_turned_away_is_never_told_that_it_sees_the_wall_part_3() {
    never_a_false_yes(20..30);
}

#[test]
fn a_camera_turned_away_is_never_told_that_it_sees_the_wall_part_4() {
    never_a_false_yes(30..40);
}

#[test]
#[ignore = "ten thousand made-up rooms take an hour; run it after a change to the limits"]
fn ten_thousand_rooms_without_a_false_yes() {
    never_a_false_yes(0..10_000);
}

#[test]
fn doubt_is_never_called_no() {
    let says = |room: Room| room.says(41).answer;
    let glare = Room {
        base: 600.0,
        ..Room::default()
    };
    assert_eq!(says(glare), Answer::Unsure(Doubt::TooBright));
    let late = Room {
        stall: Some((3.0, 8.0)),
        ..Room::default()
    };
    assert_eq!(says(late), Answer::Unsure(Doubt::FewPictures));
    let grain = Room {
        wall: None,
        noise: 60.0,
        base: 120.0,
        ..Room::default()
    };
    assert_eq!(says(grain), Answer::Unsure(Doubt::Restless));
    // The same picture again and again, to the last bit.
    let mut judge = Judge::new(Patchwork::for_output(0));
    let still = vec![90; (WIDTH * HEIGHT * 4) as usize];
    for n in 0..200 {
        judge.push((WIDTH, HEIGHT), &still, f64::from(n) * 0.05);
    }
    let said = judge.verdict().unwrap();
    assert_eq!(said.answer, Answer::Unsure(Doubt::Stuck));
    assert_eq!(said.pill(), "Cannot tell");
    assert!(said.advice().unwrap().contains("again"));
}

#[test]
fn nothing_is_said_too_early() {
    assert!(Room::default().judged(51, 6.0).is_none());
    assert!(Room::sofa().judged(52, 9.0).is_none());
    assert!(Judge::new(Patchwork::for_output(0)).verdict().is_none());
}
