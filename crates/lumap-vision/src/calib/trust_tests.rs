//! Drawn rooms with known faces, read through a squashed, leaning, shifted projector: what
//! [`judge`] calls known must be so, and what cannot be known must be called that.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::*;
use crate::calib::directions::{find_face_level_from_lines, find_room_up, PhotoLine};
use crate::depth::{add3, cross3, scale3};
use crate::homography::fit_fundamental_weighted;
use crate::lens::fit_two_view_rule;
use crate::scan_bench::room::Rng;

/// The scan's camera picture, and the projector's.
const CAM: (u32, u32) = (320, 180);
const PROJ: (u32, u32) = (1280, 720);
/// The photo the edges are read in is this many times finer than the scan's picture.
const PHOTO: f64 = 4.0;
/// The camera's true focal length, as a share of its picture's width.
const FOCAL: f64 = 0.7;

/// What is wrong with a room, or with what the photo says of it.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Fault {
    None,
    /// One wall leans, and is taken for upright.
    Leaning,
    /// The level edges on one face, any of them, are another thing's, turned by 12 to 25 degrees.
    WrongLevel,
    /// The level edges on all of one of the two walls are, turned by 5 to 25 degrees.
    WrongWall,
    /// The focal length is a guess, and about 15 % off.
    GuessedFocal,
}

/// What stands before the corner of a room, besides its two walls.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Third {
    /// Nothing: two faces are all there is.
    Nothing,
    /// A board, turned up to 34 degrees either way.
    Board,
    /// A board along the second wall, within 2 degrees.
    Along,
}

/// World: right, down, ahead; metres. A flat face, from its middle or its edge.
#[derive(Clone, Copy)]
struct Wall {
    on: [f64; 3],
    across: [f64; 3],
    down: [f64; 3],
    /// How far it reaches along `across`.
    from: f64,
    to: f64,
    /// How far it reaches up and down.
    half: f64,
}

impl Wall {
    fn normal(&self) -> [f64; 3] {
        cross3(self.across, self.down)
    }

    fn at(&self, along: f64, down: f64) -> [f64; 3] {
        add3(
            self.on,
            add3(scale3(self.across, along), scale3(self.down, down)),
        )
    }

    /// How many times `dir` it is from `from` to this face.
    fn reach(&self, from: [f64; 3], dir: [f64; 3]) -> Option<f64> {
        let n = self.normal();
        let t = dot3(n, sub3(self.on, from)) / dot3(n, dir);
        let d = sub3(add3(from, scale3(dir, t)), self.on);
        let along = dot3(d, self.across);
        let inside =
            along >= self.from && along <= self.to && dot3(d, self.down).abs() <= self.half;
        (t.is_finite() && t > 1e-6 && inside).then_some(t)
    }
}

/// The level direction turned by `angle` radians from straight across.
fn level(angle: f64) -> [f64; 3] {
    [angle.cos(), 0.0, -angle.sin()]
}

/// A view's right, down and ahead, looking from `at` to `to`.
fn axes(at: [f64; 3], to: [f64; 3], roll: f64) -> [[f64; 3]; 3] {
    let ahead = norm3(sub3(to, at));
    let right = norm3(cross3([0.0, 1.0, 0.0], ahead));
    let down = cross3(ahead, right);
    let (s, c) = roll.sin_cos();
    [
        add3(scale3(right, c), scale3(down, s)),
        sub3(scale3(down, c), scale3(right, s)),
        ahead,
    ]
}

fn into(axes: &[[f64; 3]; 3], v: [f64; 3]) -> [f64; 3] {
    axes.map(|a| dot3(a, v))
}

/// A scan of a drawn room, with what the photo's edges say of it.
struct Drawn {
    corr: Correspondence,
    camera: CameraIntrinsics,
    focal_error: f64,
    up: Option<Direction3>,
    faces: Vec<FaceSeen>,
    /// Which way each face truly faces, as the camera sees it.
    normals: Vec<[f64; 3]>,
    /// How far off the middle of each face truly is, along the camera's axis.
    depths: Vec<f64>,
}

impl Drawn {
    fn judged_with(&self, rule: Option<&TwoViewRule>, last_time: Option<[f64; 3]>) -> Trust {
        judge(&Scan {
            corr: &self.corr,
            lens: None,
            rule,
            camera: self.camera,
            focal_error: self.focal_error,
            up: self.up.as_ref(),
            faces: &self.faces,
            last_time,
        })
    }

    /// As a scan would be: with the rule its own readings give.
    fn judged(&self) -> Trust {
        self.judged_with(fit_two_view_rule(&self.corr, None).as_ref(), None)
    }

    /// How far apart the two faces that are nearest to parallel truly are, in degrees.
    fn least_apart_deg(&self) -> f64 {
        let mut least = 90.0_f64;
        for (i, a) in self.normals.iter().enumerate() {
            for b in &self.normals[..i] {
                let cos = dot3(norm3(*a), norm3(*b)).abs();
                least = least.min(cos.min(1.0).acos().to_degrees());
            }
        }
        least
    }

    /// The planes `infinity` gives, for the truth to be held against.
    fn planes(&self) -> Vec<Plane> {
        let rule = fit_two_view_rule(&self.corr, None).expect("a rule");
        planes(
            &Scan {
                corr: &self.corr,
                lens: None,
                rule: Some(&rule),
                camera: self.camera,
                focal_error: self.focal_error,
                up: self.up.as_ref(),
                faces: &self.faces,
                last_time: None,
            },
            &rule,
        )
    }

    /// The most any face is off the way it truly faces, in degrees.
    fn worst_face_deg(&self, infinity: [f64; 3]) -> f64 {
        let planes = self.planes();
        assert_eq!(planes.len(), self.normals.len());
        planes
            .iter()
            .zip(&self.normals)
            .map(|(p, n)| {
                let cos = dot3(norm3(sub3(p.q, infinity)), norm3(*n)).abs();
                cos.min(1.0).acos().to_degrees()
            })
            .fold(0.0, f64::max)
    }
}

/// `walls` as one scan reads them: half a pixel of noise, and one reading in twenty wrong.
/// `edges` is the way the level edges run that the photo shows on each face.
#[allow(clippy::too_many_lines)]
fn scan(rng: &mut Rng, walls: &[Wall], edges: &[[f64; 3]], away: f64, fault: Fault) -> Drawn {
    let at = [rng.between(-0.2, 0.2), rng.between(-0.3, 0.3), 0.0];
    let to = [walls[0].on[0], rng.between(-0.2, 0.2), away];
    let camera = axes(at, to, rng.between(-0.035, 0.035));
    let side = if rng.unit() < 0.5 { -1.0 } else { 1.0 };
    let beside = away * rng.between(0.05, 1.0 / 6.0);
    let beam_at = add3(at, [side * beside, beside * rng.between(-0.5, 0.5), 0.0]);
    let beam = axes(beam_at, to, 0.0);
    let (w, h) = (f64::from(PROJ.0), f64::from(PROJ.1));
    let focal_p = w / rng.between(0.7, 0.9);
    let (squash, lean) = (rng.between(0.85, 1.15), rng.between(-0.05, 0.05));
    let middle = [w * rng.between(0.44, 0.56), h * rng.between(0.44, 0.56)];
    let focal = FOCAL * f64::from(CAM.0);
    let mid = Vec2::new(f64::from(CAM.0) / 2.0, f64::from(CAM.1) / 2.0);
    let mut proj = Vec::new();
    let mut seen: Vec<Vec<f64>> = vec![Vec::new(); walls.len()];
    for y in 0..CAM.1 {
        for x in 0..CAM.0 {
            let ray = [
                (f64::from(x) + 0.5 - mid.x) / focal,
                (f64::from(y) + 0.5 - mid.y) / focal,
                1.0,
            ];
            let dir = add3(
                add3(scale3(camera[0], ray[0]), scale3(camera[1], ray[1])),
                camera[2],
            );
            let hit = walls
                .iter()
                .enumerate()
                .filter_map(|(i, f)| Some((f.reach(at, dir)?, i)))
                .min_by(|a, b| a.0.total_cmp(&b.0));
            let mut reading = [f32::NAN; 2];
            if let Some((t, i)) = hit {
                let v = into(&beam, sub3(add3(at, scale3(dir, t)), beam_at));
                let mut p = [
                    middle[0] + focal_p * (v[0] + lean * v[1]) / v[2],
                    middle[1] + focal_p * squash * v[1] / v[2],
                ];
                if v[2] > 0.0 && p[0] >= 0.0 && p[0] < w && p[1] >= 0.0 && p[1] < h {
                    let wrong = rng.unit() < 0.05;
                    for c in &mut p {
                        *c += 0.5 * rng.bell();
                        if wrong {
                            *c += rng.between(-90.0, 90.0);
                        }
                    }
                    reading = p.map(|c| c as f32);
                    seen[i].push(t);
                }
            }
            proj.push(reading);
        }
    }
    let corr = Correspondence {
        cam_w: CAM.0,
        cam_h: CAM.1,
        proj_w: PROJ.0,
        proj_h: PROJ.1,
        confidence: vec![255; proj.len()],
        band: Vec::new(),
        proj,
    };

    // What the photo's edges say, with the focal length lumap believes in.
    let focal_error = if fault == Fault::GuessedFocal {
        0.15
    } else {
        0.02
    };
    let believed = focal * (1.0 + focal_error * rng.bell().clamp(-2.0, 2.0));
    let photo = CameraIntrinsics {
        focal: believed * PHOTO,
        cx: mid.x * PHOTO,
        cy: mid.y * PHOTO,
    };
    let mut line = |a: [f64; 3], b: [f64; 3]| {
        let [a, b] = [a, b].map(|p| {
            let v = into(&camera, sub3(p, at));
            assert!(v[2] > 0.0, "an edge behind the camera");
            Vec2::new(
                (mid.x + focal * v[0] / v[2]) * PHOTO,
                (mid.y + focal * v[1] / v[2]) * PHOTO,
            )
        });
        let points = a.distance(b) as usize;
        let noise = PhotoLine::new(a, b, points).endpoint_error;
        let mut shake = |p: Vec2| Vec2::new(p.x + noise * rng.bell(), p.y + noise * rng.bell());
        PhotoLine::new(shake(a), shake(b), points)
    };
    let mut upright = Vec::new();
    for (i, wall) in walls.iter().enumerate() {
        if fault != Fault::Leaning || i != 1 {
            for along in [0.1, 0.5, 0.9] {
                let along = wall.from + along * (wall.to - wall.from).min(1.5);
                upright.push(line(wall.at(along, -0.3), wall.at(along, 0.3)));
            }
        }
    }
    let up = find_room_up(&upright, &photo);
    let faces = walls
        .iter()
        .zip(edges)
        .map(|(wall, way)| {
            let long = (wall.to - wall.from).min(1.4);
            let lines = [-0.3, -0.15, 0.15, 0.3].map(|down| {
                let from = wall.at(wall.from + 0.05 * long, down);
                line(from, add3(from, scale3(*way, 0.9 * long)))
            });
            FaceSeen {
                outline: outline(wall, &camera, at, focal, mid),
                upright: true,
                level: up
                    .as_ref()
                    .and_then(|up| find_face_level_from_lines(&lines, 100.0, up, &photo)),
            }
        })
        .collect();
    Drawn {
        corr,
        camera: CameraIntrinsics {
            focal: believed,
            cx: mid.x,
            cy: mid.y,
        },
        focal_error,
        up,
        faces,
        normals: walls.iter().map(|w| into(&camera, w.normal())).collect(),
        depths: seen
            .iter()
            .map(|t| t.len() as f64 / t.iter().map(|t| 1.0 / t).sum::<f64>())
            .collect(),
    }
}

/// A wall's outline in the camera's picture, the part that is well in front of the camera.
fn outline(wall: &Wall, camera: &[[f64; 3]; 3], at: [f64; 3], focal: f64, mid: Vec2) -> Vec<Vec2> {
    const NEAR: f64 = 0.3;
    let corners = [
        wall.at(wall.from, -wall.half),
        wall.at(wall.to, -wall.half),
        wall.at(wall.to, wall.half),
        wall.at(wall.from, wall.half),
    ]
    .map(|p| into(camera, sub3(p, at)));
    let mut out = Vec::new();
    for i in 0..4 {
        let (a, b) = (corners[i], corners[(i + 1) % 4]);
        if a[2] >= NEAR {
            out.push(a);
        }
        if (a[2] >= NEAR) != (b[2] >= NEAR) {
            let t = (NEAR - a[2]) / (b[2] - a[2]);
            out.push(add3(a, scale3(sub3(b, a), t)));
        }
    }
    out.iter()
        .map(|v| Vec2::new(mid.x + focal * v[0] / v[2], mid.y + focal * v[1] / v[2]))
        .collect()
}

const DOWN: [f64; 3] = [0.0, 1.0, 0.0];

/// Three faces at least this far apart check each other, in degrees: well clear of the 12 degrees
/// where it starts to depend on the room.
const WELL_APART_DEG: f64 = 15.0;

/// Where a wall that is seen as two faces is parted, in metres from the corner.
const SEAM: f64 = 0.7;

/// A corner of a room, its walls 75 to 115 degrees apart, with `third` before it.
fn corner(seed: u64, fault: Fault, third: Third) -> Drawn {
    corner_seen(seed, fault, third, false)
}

/// The same corner with each wall seen as two faces, and any fault of a wall on both. Not for a
/// leaning wall, whose upright edges [`scan`] leaves out by its place in the list.
fn corner_in_halves(seed: u64, fault: Fault, third: Third) -> Drawn {
    assert_ne!(fault, Fault::Leaning);
    corner_seen(seed, fault, third, true)
}

fn corner_seen(seed: u64, fault: Fault, third: Third, halves: bool) -> Drawn {
    let mut rng = Rng::new(seed);
    let away = rng.between(2.2, 3.6);
    let on = [rng.between(-0.4, 0.4), 0.0, away * 1.1];
    let yaw = rng.between(25.0, 65.0).to_radians();
    let open = rng.between(75.0, 115.0).to_radians();
    let wall = |across, down| Wall {
        on,
        across,
        down,
        from: 0.0,
        to: 3.0,
        half: 1.4,
    };
    let right = level(yaw);
    let lean = if fault == Fault::Leaning {
        rng.between(8.0, 18.0).to_radians()
    } else {
        0.0
    };
    let leaning = add3(
        scale3(DOWN, lean.cos()),
        scale3(cross3(right, DOWN), lean.sin()),
    );
    let mut walls = vec![wall(level(yaw + open), DOWN), wall(right, leaning)];
    // Which way the level edges the photo shows on each face are turned.
    let mut turned = vec![yaw + open, yaw];
    if third != Third::Nothing {
        let mut turn = rng.between(-0.6, 0.6);
        if third == Third::Along {
            turn = yaw + 0.03;
        }
        let board = Wall {
            on: [
                on[0] + rng.between(-0.3, 0.3),
                0.0,
                away * rng.between(0.5, 0.65),
            ],
            across: level(turn),
            down: DOWN,
            from: -0.3,
            to: 0.3,
            half: 0.35,
        };
        // It stands in front, so its outline is asked first.
        walls.insert(0, board);
        turned.insert(0, turn);
    }
    if fault == Fault::WrongLevel {
        let face = (rng.unit() * walls.len() as f64) as usize;
        let side = if rng.unit() < 0.5 { -1.0 } else { 1.0 };
        turned[face] += side * rng.between(12.0, 25.0).to_radians();
    }
    if fault == Fault::WrongWall {
        let face = walls.len() - 1 - usize::from(rng.unit() < 0.5);
        let side = if rng.unit() < 0.5 { -1.0 } else { 1.0 };
        turned[face] += side * rng.between(5.0, 25.0).to_radians();
    }
    let mut edges: Vec<[f64; 3]> = turned.into_iter().map(level).collect();
    if fault == Fault::Leaning && walls.len() == 3 {
        // `scan` leaves out the upright edges of the second face: keep that the leaning one.
        walls.swap(1, 2);
        edges.swap(1, 2);
    }
    if halves {
        // The two walls come last.
        for i in (walls.len() - 2..walls.len()).rev() {
            let far = Wall {
                from: SEAM,
                ..walls[i]
            };
            let edge = edges[i];
            walls[i].to = SEAM;
            walls.insert(i + 1, far);
            edges.insert(i + 1, edge);
        }
    }
    scan(&mut rng, &walls, &edges, away, fault)
}

/// One bare wall, turned up to 45 degrees.
fn bare_wall(seed: u64) -> Drawn {
    let mut rng = Rng::new(seed);
    let away = rng.between(2.2, 3.6);
    let wall = Wall {
        on: [0.0, 0.0, away],
        across: level(rng.between(-0.8, 0.8)),
        down: DOWN,
        from: -1.6,
        to: 1.6,
        half: 4.0,
    };
    scan(&mut rng, &[wall], &[wall.across], away, Fault::None)
}

#[test]
fn of_100_random_rooms_at_most_2_percent_called_known_have_a_face_over_3_degrees_off() {
    let (mut full, mut well_apart, mut missed, mut wrong) = (0, 0, Vec::new(), Vec::new());
    for seed in 0..100u64 {
        // Half the rooms are as they should be; the rest have something that fits and lies.
        let fault = match seed % 6 {
            0 => Fault::Leaning,
            1 => Fault::WrongLevel,
            2 => Fault::GuessedFocal,
            _ => Fault::None,
        };
        // Half of each kind have two faces and no more.
        let third = if seed / 6 % 2 == 0 {
            Third::Board
        } else {
            Third::Nothing
        };
        let room = corner(seed, fault, third);
        let trust = room.judged();
        assert_eq!(trust.infinity.is_some(), trust.knows.depth());
        if third == Third::Nothing {
            assert_ne!(trust.knows, Knows::Full, "{seed} {fault:?}: two faces");
        } else if fault == Fault::None && room.least_apart_deg() >= WELL_APART_DEG {
            well_apart += 1;
            if trust.knows != Knows::Full {
                missed.push((seed, trust));
            }
        }
        if trust.knows == Knows::Full {
            full += 1;
            let off = room.worst_face_deg(trust.infinity.unwrap());
            if off > 3.0 {
                wrong.push((seed, fault, off));
            }
        }
    }
    // A judge that never says yes would pass the last line. Of these rooms 49 are as they should
    // be, 25 of those have a board, and in 14 of those no two faces are near parallel: counted
    // from the angles drawn, not from the answers. About one sound room in a hundred is refused
    // because its two-view rule came out wrong, so one may be missed.
    assert_eq!(well_apart, 14);
    assert!(missed.len() <= 1, "{missed:?}");
    assert!(
        wrong.len() * 50 <= full,
        "{} of {full} are wrong: {wrong:?}",
        wrong.len()
    );
}

#[test]
fn a_third_face_along_one_of_the_two_does_not_check_the_other() {
    let mut unchecked = 0;
    for seed in 0..12 {
        let trust = corner(seed, Fault::WrongLevel, Third::Along).judged();
        assert!(!trust.knows.depth(), "{seed}: {:?}", trust.tested);
        assert_eq!(trust.infinity, None);
        unchecked += usize::from(trust.knows == Knows::FacesUnchecked);
    }
    // Where the odd wall's edges are the wrong ones everything else fits.
    assert!(unchecked > 0);
}

#[test]
fn the_halves_of_one_wall_do_not_check_each_other() {
    // The same wrong level edges on both halves of a wall, and nothing of a third direction.
    let mut unchecked = 0;
    for seed in 0..12 {
        let trust = corner_in_halves(seed, Fault::WrongWall, Third::Nothing).judged();
        assert!(!trust.knows.depth(), "{seed}: {:?}", trust.tested);
        assert_eq!(trust.infinity, None);
        unchecked += usize::from(trust.knows == Knows::FacesUnchecked);
    }
    // Everything else about them fits.
    assert!(unchecked > 6, "{unchecked}");
    // With a board to check them they are not known either.
    for seed in 0..6 {
        let trust = corner_in_halves(seed, Fault::WrongWall, Third::Board).judged();
        assert!(!trust.knows.depth(), "{seed}: {:?}", trust.tested);
    }
}

#[test]
fn walls_in_halves_are_known_only_with_a_face_of_a_third_direction() {
    // Four sound faces of two directions: nothing checks either, so there is no depth.
    for seed in 0..3 {
        let trust = corner_in_halves(seed, Fault::None, Third::Nothing).judged();
        assert_eq!(
            trust.knows,
            Knows::FacesUnchecked,
            "{seed}: {:?}",
            trust.tested
        );
    }
    // A board that turns another way than both walls gives it back.
    let (mut looked_at, mut missed) = (0, Vec::new());
    for seed in 0..8 {
        if corner(seed, Fault::None, Third::Board).least_apart_deg() < WELL_APART_DEG {
            continue;
        }
        looked_at += 1;
        let room = corner_in_halves(seed, Fault::None, Third::Board);
        let trust = room.judged();
        if trust.knows == Knows::Full {
            let off = room.worst_face_deg(trust.infinity.unwrap());
            assert!(off <= 3.0, "{seed}: {off}");
        } else {
            missed.push((seed, trust));
        }
    }
    // One may be missed, as in the test of random rooms.
    assert_eq!(looked_at, 6);
    assert!(missed.len() <= 1, "{missed:?}");
}

#[test]
fn depth_that_is_called_known_is_right_up_to_one_scale() {
    let mut looked_at = 0;
    for seed in 1000..1010 {
        let room = corner(seed, Fault::None, Third::Board);
        if room.least_apart_deg() < WELL_APART_DEG {
            continue;
        }
        looked_at += 1;
        let trust = room.judged();
        assert_eq!(trust.knows, Knows::Full, "{seed}: {:?}", trust.tested);
        let infinity = trust.infinity.unwrap();
        // One over the depth, averaged over each face, over what it truly is: one number.
        let scales: Vec<f64> = room
            .planes()
            .iter()
            .zip(&room.depths)
            .map(|(p, depth)| dot3(sub3(p.q, infinity), p.middle) * depth)
            .collect();
        for s in &scales {
            let off = s / scales[0] - 1.0;
            assert!(off.abs() < 0.06, "{seed}: {scales:?}");
        }
    }
    assert_eq!(looked_at, 7);
}

#[test]
fn one_flat_wall_is_never_called_known_whatever_rule_and_edges_come_with_it() {
    let (w, h) = (f64::from(CAM.0), f64::from(CAM.1));
    let half = |from: f64, to: f64| {
        vec![
            Vec2::new(from, 0.0),
            Vec2::new(to, 0.0),
            Vec2::new(to, h),
            Vec2::new(from, h),
        ]
    };
    let sure = |ray: [f64; 3]| Direction3 {
        ray: norm3(ray),
        error_rad: 0.002,
        cov: [[0.0; 3]; 3],
        inliers: 6,
        total_length: 900.0,
    };
    for seed in 0..40 {
        let mut drawn = bare_wall(seed);
        // A rule that fits the wall perfectly and means nothing, and two "faces" whose edges
        // would be a corner's.
        let pairs: Vec<(Vec2, Vec2)> = (0..CAM.1)
            .flat_map(|y| (0..CAM.0).map(move |x| (x, y)))
            .filter_map(|(x, y)| {
                let at = Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5);
                Some((at, drawn.corr.get(x, y)?))
            })
            .collect();
        let (f, _, _) = fit_fundamental_weighted(&pairs, &vec![1.0; pairs.len()]).expect("a rule");
        let rule = TwoViewRule::from_matrix(f, 0.5, 0.3, 0.5, 0.0, pairs.len()).expect("a rule");
        drawn.up = Some(sure([0.0, -1.0, 0.0]));
        drawn.faces = vec![
            FaceSeen {
                outline: half(0.0, w / 2.0),
                upright: true,
                level: Some(sure([1.0, 0.0, 0.8])),
            },
            FaceSeen {
                outline: half(w / 2.0, w),
                upright: true,
                level: Some(sure([1.0, 0.0, -0.8])),
            },
        ];
        let trust = drawn.judged_with(Some(&rule), None);
        assert_eq!(
            trust.knows,
            Knows::OneFlatWall,
            "{seed}: {:?}",
            trust.tested
        );
        assert_eq!(trust.infinity, None);
    }
}

#[test]
fn too_few_readings_say_nothing() {
    let mut room = corner(3, Fault::None, Third::Board);
    let rule = fit_two_view_rule(&room.corr, None);
    for (i, p) in room.corr.proj.iter_mut().enumerate() {
        let (x, y) = (i % CAM.0 as usize, i / CAM.0 as usize);
        if !((150..157).contains(&x) && (80..87).contains(&y)) {
            *p = [f32::NAN; 2];
        }
    }
    let trust = room.judged_with(rule.as_ref(), None);
    assert_eq!(trust.knows, Knows::Nothing);
    assert!(trust.tested.readings < 60);
}

#[test]
fn without_a_rule_or_with_level_edges_on_one_face_only_the_faces_are_known() {
    let mut room = corner(4, Fault::None, Third::Board);
    assert_eq!(room.judged_with(None, None).knows, Knows::FacesOnly);
    let whole = room.judged();
    assert_eq!(whole.knows, Knows::Full, "{:?}", whole.tested);

    // Two level directions fit as well as three, and nothing checks them. With where infinity was
    // at the last scan there is depth again, and it says it is less sure.
    let rule = fit_two_view_rule(&room.corr, None);
    room.faces[2].level = None;
    let two = room.judged();
    assert_eq!(two.knows, Knows::FacesUnchecked, "{:?}", two.tested);
    assert_eq!((two.infinity, two.tested.others_off_deg), (None, None));
    let helped = room.judged_with(rule.as_ref(), whole.infinity);
    assert_eq!(helped.knows, Knows::DepthUnsureTilt);

    room.faces[1].level = None;
    assert_eq!(room.judged().knows, Knows::FacesOnly);
    let helped = room.judged_with(rule.as_ref(), whole.infinity);
    assert_eq!(helped.knows, Knows::DepthUnsureTilt);
    assert_eq!(helped.infinity, whole.infinity);

    room.up = None;
    assert_eq!(room.judged().knows, Knows::Nothing);
}

#[test]
fn two_nearly_parallel_faces_do_not_give_depth() {
    let mut rng = Rng::new(11);
    let board = |on: [f64; 3], turned: f64, wide: f64, half: f64| Wall {
        on,
        across: level(turned),
        down: DOWN,
        from: -wide,
        to: wide,
        half,
    };
    let walls = [
        board([0.0, 0.0, 1.8], 0.0, 0.35, 0.3),
        board([0.0, 0.0, 3.0], 0.02, 3.0, 2.0),
    ];
    let edges = walls.map(|w| w.across);
    let trust = scan(&mut rng, &walls, &edges, 3.0, Fault::None).judged();
    assert!(trust.tested.off_plane > 0.1, "{:?}", trust.tested);
    assert!(trust.tested.strength.unwrap() < 5.0, "{:?}", trust.tested);
    assert_eq!(trust.knows, Knows::FacesOnly);
}

#[test]
fn a_face_off_its_own_edges_or_behind_the_camera_is_refused_however_well_it_fits() {
    let room = corner(4, Fault::None, Third::Board);
    let rule = fit_two_view_rule(&room.corr, None);
    let infinity = room.judged().infinity.expect("a known room");

    // The same room with infinity put elsewhere: just beyond the first face, so that the faces
    // come out on both sides of the camera.
    let mut unsure = corner(4, Fault::None, Third::Board);
    for face in &mut unsure.faces[1..] {
        face.level = None;
    }
    let planes = unsure.planes();
    let depth = |p: &Plane| dot3(sub3(p.q, infinity), p.middle);
    let between = f64::midpoint(depth(&planes[0]), depth(&planes[1]));
    let behind = [infinity[0], infinity[1], infinity[2] + between];
    let trust = unsure.judged_with(rule.as_ref(), Some(behind));
    assert_eq!(
        trust.knows,
        Knows::Disagrees(Disagreement::BehindCamera),
        "{:?}",
        trust.tested
    );
    assert_eq!(trust.infinity, None);

    // And tilted a little: all in front, and no face holds its own edges.
    let tilt = 0.15 * depth(&planes[0]);
    let tilted = [infinity[0], infinity[1] + tilt, infinity[2]];
    let trust = unsure.judged_with(rule.as_ref(), Some(tilted));
    assert_eq!(
        trust.knows,
        Knows::Disagrees(Disagreement::FaceOffItsEdges),
        "{:?}",
        trust.tested
    );
    assert!(trust.tested.off_edges_deg.unwrap() > 3.0);

    // A wall that leans and is taken for upright is found by its own edges.
    let refused = (0..10)
        .filter(|seed| {
            !corner(*seed, Fault::Leaning, Third::Board)
                .judged()
                .knows
                .depth()
        })
        .count();
    assert_eq!(refused, 10);
}

#[test]
fn every_answer_says_something_a_person_can_read() {
    let all = [
        Knows::Full,
        Knows::DepthUnsureTilt,
        Knows::FacesOnly,
        Knows::FacesUnchecked,
        Knows::OneFlatWall,
        Knows::Nothing,
        Knows::Disagrees(Disagreement::BehindCamera),
    ];
    for (i, k) in all.iter().enumerate() {
        let said = k.says();
        assert!(said.is_ascii() && said.ends_with('.'), "{said}");
        assert!(all[..i].iter().all(|other| other.says() != said), "{said}");
        for word in ["rung", "eigenvalue", "plane", "misfit"] {
            assert!(!said.contains(word), "{said}");
        }
    }
    assert_eq!(Knows::OneFlatWall.says(), "One flat wall: no depth here.");
    let depth: Vec<bool> = all.iter().map(|k| k.depth()).collect();
    assert_eq!(depth, [true, true, false, false, false, false, false]);
}
