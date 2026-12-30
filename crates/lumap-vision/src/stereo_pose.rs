//! Where two cameras stood, worked out from the scan each made of the same projector.
//!
//! Both scans say which camera pixel sees a projector pixel, so each projector pixel is a pair
//! of matched points. The two cameras are solved first, by themselves: their turn, the direction
//! between them, their focal lengths and the bend of each lens (an eight-point fit with outliers
//! left out, then a robust refinement: `stereo_fit`). The projector follows from where
//! they see its pixels in the room, as a third eye about which nothing is assumed: keystone and
//! "screen fit" squash its picture and make it lean, and a fit that takes it for a plain lens
//! agrees with such scans and is wrong. Then all three are refined together.
//!
//! **What cannot be known.** The scan measures angles only, so a small room seen from close and
//! a large one seen from far give the same scan: everything here is in units of the distance
//! between the two cameras. [`StereoRoom::in_metres`] takes that distance from whoever measured
//! it; nothing here guesses it. And some rooms do not say at all: a flat wall fits many poses
//! equally well, and so do two scans made from one spot. Those come back as [`NotKnown`], never
//! as a pose.

#[path = "stereo_edge_check.rs"]
pub mod edge_check;
#[path = "stereo_multi.rs"]
pub mod multi;
pub use multi::{
    solve_many, solve_many_from_tags, view_from_scan_at, MultiPose, MultiRoom, ViewInput,
    ViewMatch, MAX_MULTI_VIEW_POINTS,
};

use crate::calib::focal::{self, FocalEstimate, FocalRefused};
use crate::correspondence::{Correspondence, ProjectorMap};
use crate::depth::{
    cross3, dot3, len3, norm3, scale3, sub3, triangulate_ray_pair, CameraPose, StereoRoomCloud,
};
use crate::lens::LensDistortion;
use crate::outline::local_map;
use crate::stereo_fit::{
    median, mul_v, refine, transpose, turn, Dice, Fit, Pair, Refine, Step, Views, CAMERAS,
    PROJECTOR,
};
use lumap_core::geom::Vec2;

/// Fewer shared points than this say nothing.
pub const MIN_POINTS: usize = 60;
/// The share of the points all views must agree on.
const MIN_AGREE: f64 = 0.5;
/// When this share of the points fits one flat plane, the plane is all there is to see.
const FLAT: f64 = 0.85;
/// The fit's own uncertainty (one sigma) over which it is not an answer: the focal lengths as
/// a share of themselves, the turn and the direction between the cameras in radians.
const UNSURE_FOCAL: f64 = 0.015;
const UNSURE_TURN: f64 = 0.01;
const UNSURE_WAY: f64 = 0.03;
/// How far the views may disagree, in pixels.
const MAX_ERROR: f64 = 2.0;
/// The most points the refinement uses: it costs time, and more hardly improve it.
const FIT_POINTS: usize = 1500;
/// The most points the cameras are first solved with, by themselves.
const FIRST_POINTS: usize = 400;
/// When the room is further off than this many times the distance between the cameras, the
/// angles between their rays are too small to tell depth.
const TOO_FAR: f64 = 30.0;
/// The share of the points that must lie in front of both cameras.
const IN_FRONT: f64 = 0.98;
/// Radius, in camera pixels, of the readings a matched position is averaged over.
const SMOOTH: f64 = 4.0;
/// Two rays that pass further apart than this (camera distances) do not see the same point.
const MAX_GAP: f64 = 0.03;
/// The grid the room is given on, projector pixels across and down.
pub const GRID: (u32, u32) = (160, 90);

/// Why two scans do not say where their cameras stood.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotKnown {
    /// Too few projector pixels were seen by both cameras.
    TooFew,
    /// The two scans do not describe one room.
    Disagree,
    /// Everything both cameras see is one flat plane.
    Flat,
    /// Both scans were made from (nearly) the same spot.
    SameSpot,
    /// A fit was found, and others fit nearly as well.
    Unsure,
    /// The solved walls did not line up with the straight edges in the photo (over 3 degrees).
    EdgesDisagree,
}

impl NotKnown {
    /// The reason and what to do, in words.
    #[must_use]
    pub const fn says(self) -> &'static str {
        match self {
            Self::TooFew => {
                "the two cameras share too little of the projector's picture. Point both at the \
                 same part of the room and scan again"
            }
            Self::Disagree => {
                "the two scans do not fit together. Something moved between them; scan again"
            }
            Self::Flat => {
                "everything both cameras see is one flat wall, which looks the same from many \
                 places. Scan a corner of the room, or with something standing off the wall"
            }
            Self::SameSpot => {
                "both scans were made from almost the same spot. Move the cameras further apart"
            }
            Self::Unsure => {
                "the two scans fit several camera places about equally well. Move the cameras \
                 further apart, or have more that stands off the wall in view"
            }
            Self::EdgesDisagree => {
                "the walls did not line up with the edges in the photo. Shapes are kept flat. \
                 Scan again from another spot for depth"
            }
        }
    }
}

/// One projector pixel as both cameras see it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Match {
    /// Where the first camera sees it, as its picture has it (lens bend included).
    pub a: Vec2,
    /// Where the second camera sees it.
    pub b: Vec2,
    /// The projector pixel.
    pub p: Vec2,
}

/// A view: how large its picture is and how its lens bends it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Eye {
    /// Picture width and height, pixels.
    pub size: (u32, u32),
    /// The lens; the identity when its bend was not measured.
    pub lens: LensDistortion,
}

impl Eye {
    /// The camera that made `corr`, with the lens its scan measured.
    #[must_use]
    pub fn of(corr: &Correspondence, lens: Option<LensDistortion>) -> Self {
        Self {
            size: (corr.cam_w, corr.cam_h),
            lens: lens.unwrap_or_else(|| LensDistortion::identity(corr.cam_w, corr.cam_h)),
        }
    }

    pub(crate) fn width(&self) -> f64 {
        f64::from(self.size.0)
    }

    pub(crate) fn middle(&self) -> Vec2 {
        Vec2::new(f64::from(self.size.0) / 2.0, f64::from(self.size.1) / 2.0)
    }
}

/// Where both cameras stood. World axes: the first camera's right, up and forward, with the
/// first camera at the origin, in units of the distance between the cameras.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StereoPose {
    /// The first camera.
    pub a: CameraPose,
    /// The second camera.
    pub b: CameraPose,
    /// How far the views disagree, in pixels (a robust sigma).
    pub error_px: f64,
}

/// The room as two cameras saw it.
#[derive(Debug, Clone, PartialEq)]
pub struct StereoRoom {
    /// Where the cameras stood.
    pub pose: StereoPose,
    /// The room's points on a [`GRID`] over the projector's picture.
    pub cloud: StereoRoomCloud,
    /// Metres between the cameras, once somebody measured it; the room is in metres then.
    pub metres: Option<f64>,
}

impl StereoRoom {
    /// The same room in metres, when the cameras stood `between` metres apart. The scan cannot
    /// measure that distance; it has to be measured by hand.
    #[must_use]
    pub fn in_metres(&self, between: f64) -> Self {
        let k = between / self.metres.unwrap_or(1.0);
        let mut room = self.clone();
        for p in room.cloud.points.iter_mut().flatten() {
            *p = scale3(*p, k);
        }
        room.pose.a.origin = scale3(room.pose.a.origin, k);
        room.pose.b.origin = scale3(room.pose.b.origin, k);
        room.metres = Some(between);
        room
    }

    /// How far each grid point stands off the room's main plane towards the cameras, as a share
    /// of how wide the projector's picture is (so no scale is needed). `None` where the room is
    /// not known, and altogether when too little of it is.
    #[must_use]
    pub fn relief(&self) -> Option<Vec<Option<f32>>> {
        let known: Vec<[f64; 3]> = self.cloud.points.iter().flatten().copied().collect();
        let (normal, on) = main_plane(&known)?;
        // The plane's side the cameras are on is in front.
        let front = dot3(normal, sub3(self.pose.a.origin, on)).signum();
        let off = |p: [f64; 3]| dot3(normal, sub3(p, on)) * front;
        let across = self.cloud.width.max(1) as usize;
        let mut widths: Vec<f64> = self
            .cloud
            .points
            .chunks_exact(across)
            .filter_map(|row| {
                let first = row.iter().position(Option::is_some)?;
                let last = row.iter().rposition(Option::is_some)?;
                let share = (last - first) as f64 / across as f64;
                (share > 0.3).then_some(len3(sub3(row[last]?, row[first]?)) / share)
            })
            .collect();
        let width = median(&mut widths).filter(|w| *w > 1e-9)?;
        Some(
            self.cloud
                .points
                .iter()
                .map(|p| p.map(|p| (off(p) / width) as f32))
                .collect(),
        )
    }
}

/// The plane most of `points` lie on: its normal and a point on it.
fn main_plane(points: &[[f64; 3]]) -> Option<([f64; 3], [f64; 3])> {
    if points.len() < MIN_POINTS {
        return None;
    }
    let mut depths: Vec<f64> = points.iter().map(|p| len3(*p)).collect();
    let near = median(&mut depths)? * 0.01;
    let some: Vec<[f64; 3]> = points
        .iter()
        .step_by(points.len().div_ceil(800))
        .copied()
        .collect();
    let mut dice = Dice(7);
    let mut best = (0usize, [0.0, 0.0, 1.0], points[0]);
    for _ in 0..200 {
        let [p, q, r] = [(); 3].map(|()| some[dice.below(some.len())]);
        let n = cross3(sub3(q, p), sub3(r, p));
        if len3(n) < 1e-9 {
            continue;
        }
        let n = norm3(n);
        let on = some
            .iter()
            .filter(|s| dot3(n, sub3(**s, p)).abs() < near)
            .count();
        if on > best.0 {
            best = (on, n, p);
        }
    }
    (best.0 >= 3).then_some((best.1, best.2))
}

/// The focal lengths tried for a camera, as shares of its picture's width.
const FOCAL: [f64; 8] = [0.45, 0.55, 0.67, 0.82, 1.0, 1.22, 1.5, 1.85];

/// Straightened positions, pair by pair: both cameras, and the first camera and the projector.
type Pairs = (Vec<(Vec2, Vec2)>, Vec<(Vec2, Vec2)>);

/// Works out where two cameras stood from what they both see of a projector's picture.
pub fn pose(
    a: &Eye,
    b: &Eye,
    projector: (u32, u32),
    matches: &[Match],
) -> Result<StereoPose, NotKnown> {
    let all: Vec<Match> = matches
        .iter()
        .filter(|m| m.a.is_finite() && m.b.is_finite() && m.p.is_finite())
        .copied()
        .collect();
    if all.len() < MIN_POINTS {
        return Err(NotKnown::TooFew);
    }
    let thin = all.len().div_ceil(FIT_POINTS);
    let some: Vec<Match> = all.into_iter().step_by(thin).collect();
    let size_p = (f64::from(projector.0), f64::from(projector.1));
    let middle_p = Vec2::new(size_p.0 / 2.0, size_p.1 / 2.0);
    let cameras = Pair {
        a: (a.width(), a.middle()),
        b: (b.width(), b.middle()),
    };
    let beam = Pair {
        a: cameras.a,
        b: (size_p.0, middle_p),
    };
    let straight = |points: &[Match]| -> Pairs {
        let one = |m: &Match| {
            let at = a.lens.undistort(m.a);
            ((at, b.lens.undistort(m.b)), (at, m.p))
        };
        points.iter().map(one).unzip()
    };
    // Flatness is asked first: on a flat plane nearly any tie agrees, and none means anything.
    let (ab, ap) = straight(&some);
    if cameras.flat_share(&ab) > FLAT {
        return Err(if beam.flat_share(&ap) > FLAT {
            NotKnown::Flat
        } else {
            NotKnown::SameSpot
        });
    }
    let (Some(tie_ab), Some(tie_ap)) = (cameras.tie(&ab), beam.tie(&ap)) else {
        return Err(NotKnown::Disagree);
    };
    let kept: Vec<Match> = some
        .iter()
        .zip(tie_ab.agree.iter().zip(&tie_ap.agree))
        .filter(|(_, (x, y))| **x && **y)
        .map(|(m, _)| *m)
        .collect();
    if (kept.len() as f64) < MIN_AGREE * some.len() as f64 || kept.len() < MIN_POINTS / 2 {
        return Err(NotKnown::Disagree);
    }
    let (ab, _) = straight(&kept);
    let focal_a = FOCAL.map(|s| s * a.width());
    let focal_b = FOCAL.map(|s| s * b.width());
    // The best guess and two that are not like it: the first focal lengths are only a grid.
    let mut seeds: Vec<((f64, f64), Step)> = Vec::new();
    for (_, f, step) in cameras.guesses(&tie_ab.f, &ab, &focal_a, &focal_b) {
        let apart = |s: &((f64, f64), Step)| {
            let (was, _) = s;
            (was.0 / f.0).ln().abs() + (was.1 / f.1).ln().abs() > 0.5
        };
        if seeds.len() < 3 && seeds.iter().all(apart) {
            seeds.push((f, step));
        }
    }
    let few: Vec<Match> = kept
        .iter()
        .step_by(kept.len().div_ceil(FIRST_POINTS))
        .copied()
        .collect();
    solve_from_seeds(a, b, beam.b, &few, &kept, seeds)
}

/// Refines each distinct focal seed across cameras alone, then jointly with the projector,
/// returning the judged pose with the lowest residual sigma.
fn solve_from_seeds(
    a: &Eye,
    b: &Eye,
    projector_frame: (f64, Vec2),
    few: &[Match],
    kept: &[Match],
    seeds: Vec<((f64, f64), Step)>,
) -> Result<StereoPose, NotKnown> {
    let mut found: Vec<(f64, f64)> = Vec::new();
    let mut best: Option<(f64, Result<StereoPose, NotKnown>)> = None;
    for (f, first) in seeds {
        let alone = Refine::new((*a, *b), projector_frame, few, first);
        let mut x = vec![0.0; CAMERAS];
        (x[0], x[1]) = (f.0.ln(), f.1.ln());
        (x[7], x[8]) = (a.lens.k1, b.lens.k1);
        let Some(Fit { mut x, .. }) = refine(&alone, x) else {
            continue;
        };
        // Most seeds end in one place: once is enough.
        if found
            .iter()
            .any(|was| (was.0 - x[0]).abs() + (was.1 - x[1]).abs() < 0.02)
        {
            continue;
        }
        found.push((x[0], x[1]));
        let projector = alone.views(&x).and_then(|v| alone.projector_of(&v));
        let Some(together) = projector.and_then(|p| alone.with_projector(kept, &p)) else {
            continue;
        };
        x.extend([0.0; PROJECTOR]);
        let Some(fit) = refine(&together, x) else {
            continue;
        };
        if best.as_ref().is_some_and(|b| b.0 <= fit.sigma) {
            continue;
        }
        if let Some(v) = together.views(&fit.x) {
            best = Some((fit.sigma, judge(&together, &fit, &v, kept, (a, b))));
        }
    }
    best.map_or(Err(NotKnown::Unsure), |b| b.1)
}

/// Whether a fit is an answer. How well it agrees with the scans does not say: wrong ones have
/// agreed to a pixel. How sure it is of each number, and where it puts the points, does.
fn judge(
    of: &Refine<'_>,
    fit: &Fit,
    v: &Views,
    points: &[Match],
    (a, b): (&Eye, &Eye),
) -> Result<StereoPose, NotKnown> {
    let mut far: Vec<f64> = Vec::with_capacity(points.len());
    let mut front = 0usize;
    for m in points {
        let (ra, rb) = of.rays(v, m);
        if let Some((za, zb)) = v.b.depths(ra, rb) {
            far.push(za.abs());
            front += usize::from(za > 0.0 && zb > 0.0);
        }
    }
    // The cameras stand one apart.
    if median(&mut far).is_none_or(|far| far > TOO_FAR) {
        return Err(NotKnown::SameSpot);
    }
    let sure = fit.sigma < MAX_ERROR
        && front as f64 > IN_FRONT * points.len() as f64
        && (0..2).all(|k| fit.unsure(k) < UNSURE_FOCAL)
        && (2..5).all(|k| fit.unsure(k) < UNSURE_TURN)
        && (5..7).all(|k| fit.unsure(k) < UNSURE_WAY);
    if !sure {
        return Err(NotKnown::Unsure);
    }
    Ok(StereoPose {
        a: camera(&v.lens.0, v.fa, a, None),
        b: camera(&v.lens.1, v.fb, b, Some(&v.b)),
        error_px: fit.sigma,
    })
}

/// A camera as a [`CameraPose`], `step` away from the first camera.
fn camera(lens: &LensDistortion, focal: f64, eye: &Eye, step: Option<&Step>) -> CameraPose {
    // The fit's second axis points down in the picture; the world's points up.
    let up = |v: [f64; 3]| [v[0], -v[1], v[2]];
    // x2 = turn x1 + way, so the second camera stands at -turn' way and its axes are the turn's
    // rows.
    let (axes, origin) = step.map_or((turn([0.0; 3]), [0.0; 3]), |s| {
        (s.turn, scale3(mul_v(&transpose(&s.turn), s.way), -1.0))
    });
    let middle = eye.middle();
    CameraPose {
        origin: up(origin),
        right: up(axes[0]),
        down: up(axes[1]),
        forward: up(axes[2]),
        fx: focal,
        fy: focal,
        cx: middle.x,
        cy: middle.y,
        lens: (!lens.is_identity()).then_some(*lens),
    }
}

/// Where `corr`'s camera sees projector position `p`, finer than any one reading: the readings
/// round it are averaged. `None` beside a step in the room, where they are of two things.
pub(crate) fn seen_at(corr: &Correspondence, map: &ProjectorMap, p: Vec2) -> Option<Vec2> {
    let near = map.sample_reading(p)?;
    // `local_map` counts from a pixel's corner and the maps from its middle.
    let (q, j) = local_map(corr, near + Vec2::new(0.5, 0.5), SMOOTH)?;
    let det = j[0][0] * j[1][1] - j[0][1] * j[1][0];
    if det.abs() < 1e-6 {
        return None;
    }
    let d = p - q;
    let step = Vec2::new(
        (d.x * j[1][1] - d.y * j[0][1]) / det,
        (d.y * j[0][0] - d.x * j[1][0]) / det,
    );
    (step.x.hypot(step.y) <= 1.5).then_some(near + step)
}

/// A scan as this needs it: both ways round, with the lens it measured.
#[derive(Debug, Clone, Copy)]
pub struct Seen<'a> {
    /// Camera pixel to projector pixel.
    pub corr: &'a Correspondence,
    /// Projector pixel to camera pixel.
    pub map: &'a ProjectorMap,
    /// The lens the scan measured.
    pub lens: Option<LensDistortion>,
}

/// Shared projector-grid matches from two scans, plus the grid dimensions.
fn collect_matches(a: &Seen<'_>, b: &Seen<'_>) -> Option<(u32, u32, Vec<Option<Match>>)> {
    let size = (a.corr.proj_w, a.corr.proj_h);
    if size != (b.corr.proj_w, b.corr.proj_h) || size.0 == 0 || size.1 == 0 {
        return None;
    }
    let (w, h) = (GRID.0.min(size.0), GRID.1.min(size.1));
    let cells: Vec<Option<Match>> = (0..h)
        .flat_map(|y| (0..w).map(move |x| (x, y)))
        .map(|(x, y)| {
            let p = Vec2::new(
                (f64::from(x) + 0.5) / f64::from(w) * f64::from(size.0),
                (f64::from(y) + 0.5) / f64::from(h) * f64::from(size.1),
            );
            Some(Match {
                a: seen_at(a.corr, a.map, p)?,
                b: seen_at(b.corr, b.map, p)?,
                p,
            })
        })
        .collect();
    Some((w, h, cells))
}

/// Measures the shared focal length from two matched views when the phone turned slightly and
/// the projector stood still (even when the cameras are too close for room depth, i.e.
/// [`NotKnown::SameSpot`]).
pub fn focal_from_pair(a: &Eye, b: &Eye, matches: &[Match]) -> Result<FocalEstimate, FocalRefused> {
    focal::from_turned_phone(a, b, matches)
}

/// Measures the shared focal length from two scans of the same projector made with the same
/// camera turned slightly between them. Refuses if picture sizes differ or the projector moved.
pub fn focal_from_scans(a: &Seen<'_>, b: &Seen<'_>) -> Result<FocalEstimate, FocalRefused> {
    let (eye_a, eye_b) = (Eye::of(a.corr, a.lens), Eye::of(b.corr, b.lens));
    if eye_a.size != eye_b.size {
        return Err(FocalRefused::DifferentSize);
    }
    let (_, _, cells) = collect_matches(a, b).ok_or(FocalRefused::Unsure)?;
    let seen: Vec<Match> = cells.into_iter().flatten().collect();
    focal::from_turned_phone(&eye_a, &eye_b, &seen)
}

/// The room two scans of one projector show. Can take seconds: call it on a worker thread.
pub fn room(a: &Seen<'_>, b: &Seen<'_>) -> Result<StereoRoom, NotKnown> {
    let size = (a.corr.proj_w, a.corr.proj_h);
    let (w, h, cells) = collect_matches(a, b).ok_or(NotKnown::Disagree)?;
    let seen: Vec<Match> = cells.iter().flatten().copied().collect();
    let (eye_a, eye_b) = (Eye::of(a.corr, a.lens), Eye::of(b.corr, b.lens));
    let pose = pose(&eye_a, &eye_b, size, &seen)?;
    let place = |m: &Option<Match>| {
        let m = m.as_ref()?;
        let (from_a, from_b) = (pose.a.ray(m.a), pose.b.ray(m.b));
        let (at, gap) = triangulate_ray_pair(pose.a.origin, from_a, pose.b.origin, from_b)?;
        (gap <= MAX_GAP).then_some(at)
    };
    Ok(StereoRoom {
        pose,
        cloud: StereoRoomCloud {
            width: w,
            height: h,
            points: cells.iter().map(place).collect(),
        },
        metres: None,
    })
}

#[cfg(test)]
#[path = "stereo_pose_tests.rs"]
mod tests;
