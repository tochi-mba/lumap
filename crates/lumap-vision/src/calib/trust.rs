//! What one scan can know of the room, asked before any size from it is trusted.
//!
//! A flat wall, or a camera and a projector taken for something they are not, fits the readings
//! perfectly and gives sure-looking wrong sizes. So how well a fit agrees decides nothing here.
//! [`judge`] asks, in this order: are there enough readings, is there more than one flat wall,
//! do the photo's edges say where infinity is, and does what follows agree with itself. The
//! answer is one [`Knows`], and every later stage reads that instead of guessing.
//!
//! **The equations.** On a flat face the relief `k` of `Y ~ S X + k e` ([`TwoViewRule`]) is
//! linear in the camera ray `r = (x, y, 1)`: `k = q . r`. The plane at infinity has such a `q`
//! too, and one over the depth along `r` is `(q - q_inf) . r`, up to one scale for the whole
//! room; `q - q_inf` is the face's direction. A direction `v` that lies in the face (up, or its
//! level edges) is a ray that meets it at infinity: `(q - q_inf) . v = 0`, one linear equation
//! for the three numbers of `q_inf`. Nothing is assumed about the projector.
//!
//! **What checks the level edges.** Two faces with up and level each give four equations, but
//! the one left over only says "up" twice. Level edges that are wrong on one face (a slanted
//! board's taken for the wall's) satisfy them all: that face turns about up and its depth moves.
//! So depth is known only when each face's level edges agree with where the faces of *another*
//! direction alone put infinity. Faces whose level edges run within 3 degrees of its own do not
//! count: a wall seen as two faces, a door in it say, would check itself, and the same wrong edges
//! on both halves would pass. So three level directions are needed, however many faces there are.
//! Otherwise the answer is [`Knows::FacesUnchecked`], or [`Knows::DepthUnsureTilt`] where the last
//! scan's infinity helps.
//!
//! **What this cannot see.** Level edges wrong in two of the three directions at once, in a way
//! that agrees.

use super::directions::{CameraIntrinsics, Direction3};
use crate::correspondence::Correspondence;
use crate::depth::{dot3, len3, norm3, sub3};
use crate::features::point_in_polygon;
use crate::homography::{jacobi_smallest_n, mul3v, TwoViewRule};
use crate::lens::{self, LensDistortion};
use crate::stereo_fit::median;
use crate::stereo_pose::MIN_POINTS;
use lumap_core::geom::{Mat3, Vec2};

/// One flat wall is all there is when it takes all but this share of the fine cells.
const ONE_WALL: f64 = 0.05;
/// A second plane counts when more than this share of the fine cells lies off the first.
const SECOND_PLANE: f64 = 0.10;
/// What the equations give must be over this many times its own error.
const SURE: f64 = 5.0;
/// The equation left over agrees within this many errors.
const AGREES: f64 = 3.0;
/// A face this far off the direction of its own photo edges is refused, in degrees, whether
/// those edges helped to find infinity or not.
const FACE_OFF_DEG: f64 = 3.0;
/// A direction is never taken for better than this, in degrees (`directions` holds the lines
/// it comes from to the same).
const DIRECTION_FLOOR_DEG: f64 = 0.15;
/// The most readings looked at across the camera's picture.
const ACROSS: u32 = 240;

/// How much a scan can know of the room.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Knows {
    /// Depth, the angles between faces and their shapes.
    Full,
    /// Depth, with help from the last scan; how the walls lean is not sure.
    DepthUnsureTilt,
    /// The direction and true shape of single faces, and no depth.
    FacesOnly,
    /// There are faces, and an answer that fits them, but nothing checks that their level edges
    /// are their own: no depth, and no telling which way a face turns.
    FacesUnchecked,
    /// All there is to see is one flat wall.
    OneFlatWall,
    /// Too little to measure anything: things are placed as if the room were flat.
    Nothing,
    /// The answer contradicts itself and is not used.
    Disagrees(Disagreement),
}

/// How a scan contradicts itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Disagreement {
    /// A face does not face the way its own photo edges say.
    FaceOffItsEdges,
    /// Something the camera saw came out behind it.
    BehindCamera,
}

impl Knows {
    /// What to tell a person, with what to do to get more.
    #[must_use]
    pub const fn says(self) -> &'static str {
        match self {
            Self::Full => "lumap knows this room's depth and shapes.",
            Self::DepthUnsureTilt => {
                "lumap knows the depth here, but is not sure how the walls lean."
            }
            Self::FacesOnly => {
                "lumap knows the shape of each surface, but not how far things stand out. Scan \
                 from a second place to get depth."
            }
            Self::FacesUnchecked => {
                "lumap found the surfaces, but nothing in view checks how far they stand out or \
                 which way they face. Scan again with one more surface in view that faces another \
                 way, like a board stood at an angle."
            }
            Self::OneFlatWall => "One flat wall: no depth here.",
            Self::Nothing => {
                "The scan saw too little to measure the room. lumap placed things the simple \
                 way. Scan again with the room darker."
            }
            Self::Disagrees(_) => {
                "This scan does not agree with itself, so lumap does not trust its sizes."
            }
        }
    }

    /// Whether depth from this scan may be used.
    #[must_use]
    pub const fn depth(self) -> bool {
        matches!(self, Self::Full | Self::DepthUnsureTilt)
    }
}

/// A face of the room as the photo shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct FaceSeen {
    /// Its outline in undistorted camera pixels. A reading belongs to the first face that holds
    /// it, so a face in front comes before the one behind it.
    pub outline: Vec<Vec2>,
    /// Whether upright edges were seen on it, so that the room's up lies in it.
    pub upright: bool,
    /// The direction of its level edges, read from its own lines: faces that share one reading
    /// would seem to check each other.
    pub level: Option<Direction3>,
}

/// Everything [`judge`] asks about.
#[derive(Debug, Clone, Copy)]
pub struct Scan<'a> {
    /// The readings.
    pub corr: &'a Correspondence,
    /// The camera's bend, when it was measured.
    pub lens: Option<&'a LensDistortion>,
    /// The room's two-view rule, when there is one.
    pub rule: Option<&'a TwoViewRule>,
    /// The camera, for undistorted pixels of `corr`'s picture.
    pub camera: CameraIntrinsics,
    /// How far off its focal length may be, as a share of it (one sigma).
    pub focal_error: f64,
    /// The room's up, from its upright edges.
    pub up: Option<&'a Direction3>,
    /// The faces found in the photo.
    pub faces: &'a [FaceSeen],
    /// Where infinity is (the module's `q_inf`) if the projector is as it was at the last scan
    /// that knew.
    pub last_time: Option<[f64; 3]>,
}

/// The numbers the answer was made from, for an expert.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Tested {
    /// Clean, fine readings.
    pub readings: usize,
    /// The share of the fine cells that lies off the largest plane.
    pub off_plane: f64,
    /// The smallest eigenvalue of the equations' directions, over its error.
    pub strength: Option<f64>,
    /// The least sure face's depth, over its error.
    pub depth_sure: Option<f64>,
    /// How far the equations left over miss, in their own errors.
    pub left_over: Option<f64>,
    /// The most a face is off its own photo edges, in degrees.
    pub off_edges_deg: Option<f64>,
    /// The most a face is off its own level edges when only the faces of another direction say
    /// where infinity is, in degrees; none when they cannot say it for every face.
    pub others_off_deg: Option<f64>,
    /// The most a face turns when the focal length is two errors off, in degrees.
    pub focal_turns_deg: Option<f64>,
}

/// What a scan knows, and from what.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Trust {
    /// The answer.
    pub knows: Knows,
    /// Where infinity is (the module's `q_inf`), when depth may be used.
    pub infinity: Option<[f64; 3]>,
    /// The numbers behind it.
    pub tested: Tested,
}

/// Says how much `scan` can know.
#[must_use]
pub fn judge(scan: &Scan<'_>) -> Trust {
    let (readings, off_plane) = lens::off_one_plane(scan.corr);
    let mut tested = Tested {
        readings,
        off_plane,
        ..Tested::default()
    };
    let (knows, infinity) = answer(scan, &mut tested);
    Trust {
        knows,
        infinity,
        tested,
    }
}

fn answer(scan: &Scan<'_>, tested: &mut Tested) -> (Knows, Option<[f64; 3]>) {
    if tested.readings < MIN_POINTS {
        return (Knows::Nothing, None);
    }
    // Asked before anything is solved: on a flat wall any rule fits.
    if tested.off_plane <= ONE_WALL {
        return (Knows::OneFlatWall, None);
    }
    let a_face = scan.up.is_some() && scan.faces.iter().any(|f| f.upright && f.level.is_some());
    let mut without_depth = if a_face {
        Knows::FacesOnly
    } else {
        Knows::Nothing
    };
    let mut planes = match scan.rule {
        Some(rule) if tested.off_plane > SECOND_PLANE => planes(scan, rule),
        _ => Vec::new(),
    };
    if planes.len() < 2 {
        return (without_depth, None);
    }
    if let Some(found) = solve(&planes, scan.up) {
        tested.strength = Some(found.strength);
        tested.depth_sure = Some(found.depth_sure);
        if found.sure() {
            tested.left_over = found.left_over;
            if let Err(why) = check(&planes, found.infinity, tested) {
                return (Knows::Disagrees(why), None);
            }
            let turns = planes
                .iter()
                .map(|p| focal_turns_deg(sub3(p.q, found.infinity), scan.focal_error))
                .fold(0.0, f64::max);
            tested.focal_turns_deg = Some(turns);
            let fits = found.left_over.is_some_and(|l| l <= AGREES) && turns <= FACE_OFF_DEG;
            tested.others_off_deg = others_off_deg(&mut planes, scan.up);
            match tested.others_off_deg {
                Some(off) if off > FACE_OFF_DEG => {
                    return (Knows::Disagrees(Disagreement::FaceOffItsEdges), None);
                }
                Some(_) if fits => return (Knows::Full, Some(found.infinity)),
                Some(_) => return (without_depth, None),
                // Where infinity was last time may still give depth.
                None => without_depth = Knows::FacesUnchecked,
            }
            if !fits {
                return (without_depth, None);
            }
        }
    }
    let one_level = scan.up.is_some() && scan.faces.iter().any(|f| f.level.is_some());
    match scan.last_time {
        Some(infinity) if one_level => match check(&planes, infinity, tested) {
            Ok(()) => (Knows::DepthUnsureTilt, Some(infinity)),
            Err(why) => (Knows::Disagrees(why), None),
        },
        _ => (without_depth, None),
    }
}

/// One reading on a face: its ray, its relief and the relief's error.
struct Reading {
    ray: [f64; 3],
    k: f64,
    error: f64,
}

impl Reading {
    /// How many errors it lies off the plane `q`.
    fn off(&self, q: [f64; 3]) -> f64 {
        (self.k - dot3(q, self.ray)).abs() / self.error
    }
}

/// A face with its plane.
struct Plane {
    /// Its relief is `q . ray`.
    q: [f64; 3],
    /// The error of `q`, squared.
    cov: Mat3,
    rays: Vec<[f64; 3]>,
    /// The middle of `rays`.
    middle: [f64; 3],
    /// The room's up, when it lies in the face.
    up: Option<Direction3>,
    level: Option<Direction3>,
}

/// The plane of every face with enough readings.
fn planes(scan: &Scan<'_>, rule: &TwoViewRule) -> Vec<Plane> {
    let corr = scan.corr;
    let mut on_face: Vec<Vec<Reading>> = scan.faces.iter().map(|_| Vec::new()).collect();
    let step = (corr.cam_w / ACROSS).max(1) as usize;
    for y in (0..corr.cam_h).step_by(step) {
        for x in (0..corr.cam_w).step_by(step) {
            let Some(p) = corr.get(x, y) else { continue };
            let seen = Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5);
            let at = scan.lens.map_or(seen, |l| l.undistort(seen));
            let Some(face) = scan
                .faces
                .iter()
                .position(|f| point_in_polygon(at, &f.outline))
            else {
                continue;
            };
            let band = corr.band(y as usize * corr.cam_w as usize + x as usize);
            if let Some(r) = rule.relief(at, p, band).filter(|r| !r.misread) {
                on_face[face].push(Reading {
                    ray: scan.camera.ray(at),
                    k: r.k,
                    error: r.error,
                });
            }
        }
    }
    scan.faces
        .iter()
        .zip(on_face)
        .filter_map(|(face, readings)| {
            let (q, cov) = fit_plane(&readings)?;
            let rays: Vec<[f64; 3]> = readings.iter().map(|r| r.ray).collect();
            let n = rays.len() as f64;
            let middle = [0usize, 1, 2].map(|c| rays.iter().map(|r| r[c]).sum::<f64>() / n);
            Some(Plane {
                q,
                cov,
                rays,
                middle,
                up: scan.up.copied().filter(|_| face.upright),
                level: face.level,
            })
        })
        .collect()
}

/// The plane through `readings` and its error, with those far off it left out.
fn fit_plane(readings: &[Reading]) -> Option<([f64; 3], Mat3)> {
    let mut found: Option<([f64; 3], Mat3)> = None;
    let mut most = f64::INFINITY;
    for _ in 0..5 {
        let kept: Vec<&Reading> = match found {
            Some((q, _)) => readings.iter().filter(|r| r.off(q) <= most).collect(),
            None => readings.iter().collect(),
        };
        if kept.len() < MIN_POINTS {
            return None;
        }
        let (mut info, mut pull) = ([0.0; 9], [0.0; 3]);
        for r in &kept {
            let w = 1.0 / (r.error * r.error);
            add_square(&mut info, r.ray, w);
            for (to, v) in pull.iter_mut().zip(r.ray) {
                *to += w * r.k * v;
            }
        }
        let back = Mat3(info).inverse()?;
        let q = mul3v(&back.0, pull);
        let missed: f64 = kept.iter().map(|r| r.off(q).powi(2)).sum();
        let worse = (missed / (kept.len() - 3) as f64).max(1.0);
        found = Some((q, Mat3(back.0.map(|v| v * worse))));
        // 1.5 middle misses are about one sigma.
        let mut offs: Vec<f64> = readings.iter().map(|r| r.off(q)).collect();
        most = 3.0 * (1.5 * median(&mut offs)?).max(1.0);
    }
    found
}

/// Adds `w v v'` to a matrix.
fn add_square(to: &mut [f64; 9], v: [f64; 3], w: f64) {
    for (i, cell) in to.iter_mut().enumerate() {
        *cell += w * v[i / 3] * v[i % 3];
    }
}

/// The squared error along `v` of something whose squared error is `cov`.
fn spread(cov: &Mat3, v: [f64; 3]) -> f64 {
    dot3(v, mul3v(&cov.0, v)).max(0.0)
}

/// The squared error of a direction along `v`, radians when `v` is as long as 1.
fn direction_spread(d: &Direction3, v: [f64; 3]) -> f64 {
    let floor = DIRECTION_FLOOR_DEG.to_radians().powi(2) * dot3(v, v);
    dot3(d.cov.map(|row| dot3(row, v)), v).max(0.0) + floor
}

/// Where infinity is, and how sure that is.
struct Solved {
    infinity: [f64; 3],
    strength: f64,
    depth_sure: f64,
    left_over: Option<f64>,
}

impl Solved {
    /// Whether infinity and every face's depth stand well clear of their errors.
    fn sure(&self) -> bool {
        self.strength > SURE && self.depth_sure > SURE
    }
}

/// Solves the equations; `None` when they do not hold `q_inf` at all.
fn solve(planes: &[Plane], up: Option<&Direction3>) -> Option<Solved> {
    let rows: Vec<(&Plane, Direction3)> = planes
        .iter()
        .flat_map(|p| p.up.into_iter().chain(p.level).map(move |d| (p, d)))
        .collect();
    if rows.len() < 3 {
        return None;
    }
    let strength = strength(planes, up, &rows);
    // The error of a direction counts by how long the face's `q - q_inf` is, so it takes rounds.
    let mut infinity: Option<[f64; 3]> = None;
    let mut last = None;
    for _ in 0..3 {
        let (mut info, mut pull) = ([0.0; 9], [0.0; 3]);
        let mut weights = Vec::with_capacity(rows.len());
        for (p, d) in &rows {
            let facing = infinity.map_or([0.0; 3], |i| sub3(p.q, i));
            let w = 1.0 / (spread(&p.cov, d.ray) + direction_spread(d, facing)).max(1e-300);
            add_square(&mut info, d.ray, w);
            for (to, v) in pull.iter_mut().zip(d.ray) {
                *to += w * dot3(p.q, d.ray) * v;
            }
            weights.push(w);
        }
        let back = Mat3(info).inverse()?;
        infinity = Some(mul3v(&back.0, pull));
        last = Some((back, weights));
    }
    let (infinity, (back, weights)) = (infinity?, last?);
    let missed: f64 = rows
        .iter()
        .zip(&weights)
        .map(|((p, d), w)| w * dot3(sub3(p.q, infinity), d.ray).powi(2))
        .sum();
    let depth_sure = planes
        .iter()
        .map(|p| {
            let error = (spread(&p.cov, p.middle) + spread(&back, p.middle)).sqrt();
            dot3(sub3(p.q, infinity), p.middle).abs() / error
        })
        .fold(f64::INFINITY, f64::min);
    Some(Solved {
        infinity,
        strength,
        depth_sure,
        left_over: (rows.len() > 3).then(|| (missed / (rows.len() - 3) as f64).sqrt()),
    })
}

/// The smallest eigenvalue of the directions' own matrix, over its error: near 0 when the faces
/// are nearly parallel, whose level edges say the same thing twice.
fn strength(planes: &[Plane], up: Option<&Direction3>, rows: &[(&Plane, Direction3)]) -> f64 {
    let mut square = [0.0; 9];
    for (_, d) in rows {
        add_square(&mut square, d.ray, 1.0);
    }
    let rows3 = [0usize, 1, 2].map(|r| [0usize, 1, 2].map(|c| square[r * 3 + c]));
    let (least, _, _, weak) = jacobi_smallest_n(rows3, 30);
    // `up` is one direction however many faces it lies in, so its error counts that often.
    let times = planes.iter().filter(|p| p.up.is_some()).count() as f64;
    let part = |d: &Direction3, times: f64| {
        (times * dot3(d.ray, weak)).powi(2) * direction_spread(d, weak)
    };
    let levels = planes.iter().filter_map(|p| p.level.as_ref());
    let error = 2.0
        * (up.map_or(0.0, |u| part(u, times)) + levels.map(|l| part(l, 1.0)).sum::<f64>()).sqrt();
    least / error.max(1e-12)
}

/// The most any face is off its own level edges when those of every face along it are left out
/// and the faces of another direction alone say where infinity is, in degrees. `None` when for
/// some face they cannot say it surely: then nothing checks that face.
fn others_off_deg(planes: &mut [Plane], up: Option<&Direction3>) -> Option<f64> {
    let along = FACE_OFF_DEG.to_radians().cos();
    let levels: Vec<Option<Direction3>> = planes.iter().map(|p| p.level).collect();
    let mut most: f64 = 0.0;
    for (i, own) in levels.iter().enumerate() {
        let Some(own) = own else { continue };
        // This leaves out the face's own too.
        for (p, level) in planes.iter_mut().zip(&levels) {
            p.level = level.filter(|l| dot3(l.ray, own.ray).abs() <= along);
        }
        let others = solve(planes, up);
        for (p, level) in planes.iter_mut().zip(&levels) {
            p.level = *level;
        }
        let infinity = others.filter(Solved::sure)?.infinity;
        let facing = norm3(sub3(planes[i].q, infinity));
        let off = dot3(facing, own.ray).abs().min(1.0).asin();
        if !off.is_finite() {
            return None;
        }
        most = most.max(off.to_degrees());
    }
    Some(most)
}

/// The two tests every answer with depth must pass, however well it fits.
fn check(planes: &[Plane], infinity: [f64; 3], tested: &mut Tested) -> Result<(), Disagreement> {
    // The scale's sign is free: the first face is taken to be in front, and all must be with it.
    let front = planes
        .first()
        .map_or(1.0, |p| dot3(sub3(p.q, infinity), p.middle).signum());
    let all_in_front = planes.iter().all(|p| {
        let facing = sub3(p.q, infinity);
        p.rays.iter().all(|r| dot3(facing, *r) * front > 0.0)
    });
    if !all_in_front {
        return Err(Disagreement::BehindCamera);
    }
    let off = planes
        .iter()
        .map(|p| off_edges_deg(p, infinity))
        .fold(0.0, f64::max);
    tested.off_edges_deg = Some(off);
    if off > FACE_OFF_DEG {
        return Err(Disagreement::FaceOffItsEdges);
    }
    Ok(())
}

/// How far a face is from holding its own up and level edges, in degrees.
fn off_edges_deg(p: &Plane, infinity: [f64; 3]) -> f64 {
    let facing = norm3(sub3(p.q, infinity));
    let off: f64 =
        p.up.iter()
            .chain(&p.level)
            .map(|d| dot3(facing, d.ray).powi(2))
            .sum();
    off.sqrt().min(1.0).asin().to_degrees()
}

/// How far a face with direction `facing` turns when the focal length is two errors off, in
/// degrees. The edges say nothing of this: they are read with the same focal length.
fn focal_turns_deg(facing: [f64; 3], focal_error: f64) -> f64 {
    let was = norm3(facing);
    let now = norm3([was[0], was[1], was[2] * (1.0 + 2.0 * focal_error.abs())]);
    len3(sub3(now, was)).min(1.0).asin().to_degrees()
}

#[cfg(test)]
#[path = "trust_tests.rs"]
mod tests;
