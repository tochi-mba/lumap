//! What moved, from the guard dots once the camera's move is taken out of them: nothing, the
//! camera, the projector (one homography moves every dot) or a thing in the room (a named
//! face's dots and the dots around it moved, and the rest, spread over the picture, stayed
//! where the scan saw them).

use super::{proj_per_cam, MovedSubject, RealignResult, RealignSettings, RealignVerdict};
use crate::{correspondence::Correspondence, homography, shift};
use lumap_core::geom::{Homography, Vec2};
use std::collections::HashMap;

/// The least ECC correlation at which a measured camera move (a camera pixel or more) is
/// believed. A knocked camera in an otherwise unchanged room correlates at about 0.98 with the
/// scan; a cabinet pulled out from the wall (its face, the wall it hid and its new shadow all
/// change) at about 0.6, and the move the ECC then finds is the cabinet's pull, not the
/// camera's. A dim or plain room scores under it too with nothing moved, so a measure that says
/// the camera stayed is not refused for its correlation alone: the room is asked
/// (`room_vote`), and so are the dots that stayed ([`fit_a_moved_projector`]).
pub(super) const CAMERA_TRUST: f64 = 0.75;

/// Which named face each dot is on, and where every named face's guard spots are.
pub(super) struct Tags<'a> {
    /// The face of each pair's dot, in the order of the pairs (`None`: not on a named face).
    pub per_pair: &'a [Option<&'a str>],
    /// Every guard spot on a named face, matched now or not: its projector pixel and its face.
    pub face_spots: &'a [(Vec2, &'a str)],
}

/// The camera's move the dots are read through.
#[derive(Debug, Clone, Copy)]
pub(super) struct CameraMove {
    /// Scan camera to camera now (identity when the camera is taken as still).
    pub homography: Homography,
    /// The ECC correlation it was measured with.
    pub score: f64,
    /// Its largest corner shift, in camera pixels (0 when the camera is taken as still).
    pub shift_px: f64,
    /// Whether a repair may rest on it. When the measured move was not believed, or nothing
    /// could be measured, the camera is taken as still, and only "unchanged" or "a thing moved"
    /// may be answered from it.
    pub trusted: bool,
    /// Whether the room's photo let the camera's move be measured at all (a bare wall does
    /// not).
    pub measured: bool,
}

impl CameraMove {
    /// The move to read the dots through, from the camera's measure: a move of a camera pixel
    /// or more measured with a correlation under [`CAMERA_TRUST`] is
    /// [not believed](Self::not_believed).
    pub(super) fn from_measure(
        (homography, score, shift_px): (Homography, f64, f64),
        settings: &RealignSettings,
    ) -> Self {
        if shift_px >= settings.still_cam_px && score < CAMERA_TRUST {
            Self::not_believed(score)
        } else {
            Self {
                homography,
                score,
                shift_px,
                trusted: true,
                measured: true,
            }
        }
    }

    /// The camera when its measure, made with the correlation `score`, is not to be believed:
    /// taken as still, without trust.
    pub(super) fn not_believed(score: f64) -> Self {
        Self {
            homography: Homography::identity(),
            score,
            shift_px: 0.0,
            trusted: false,
            measured: true,
        }
    }

    /// The camera when the scan's photos have too little texture to measure its move (a bare
    /// wall): taken as still, with no correlation (score 0), and never trusted. On such a wall
    /// a knocked camera moves every dot by one homography just as a bumped projector does, so
    /// a repair from it would be a guess, and would move a picture that had not moved.
    pub(super) fn unmeasured() -> Self {
        Self {
            homography: Homography::identity(),
            score: 0.0,
            shift_px: 0.0,
            trusted: false,
            measured: false,
        }
    }

    /// Why no repair may rest on this camera (when it is not trusted).
    pub(super) fn why_not_trusted(&self) -> String {
        if self.measured {
            "Something big in the room may have moved or be in the way (a cabinet, a door, a \
             person), or the room is too dim or plain to check, so lumap cannot tell how far the \
             projector moved. Nothing was changed. Scan again."
                .into()
        } else {
            "The room has too little texture for the camera's own position to be checked, so a \
             moved camera cannot be told from a moved projector; scan again."
                .into()
        }
    }
}

/// The verdict from the dots' pairs `(projector pixel the scan saw there, projector pixel of
/// the dot)`, read through `cam`.
pub(super) fn evaluate_projector_fit(
    pairs: &[(Vec2, Vec2)],
    tags: &Tags<'_>,
    (total_spots, matched_spots): (usize, usize),
    corr: &Correspondence,
    cam: CameraMove,
    settings: &RealignSettings,
) -> RealignVerdict {
    let ppc = proj_per_cam(corr);
    let rms_all = rms_for_mask(pairs, &vec![true; pairs.len()], &Homography::identity());
    let mut res = RealignResult {
        subject: MovedSubject::None,
        camera_move: Homography::identity(),
        projector_move: Homography::identity(),
        camera_score: cam.score,
        camera_shift_px: cam.shift_px,
        projector_shift_px: 0.0,
        matched_spots,
        total_spots,
        inliers: pairs.len(),
        rms_proj_px: rms_all,
        rms_cam_px: rms_all / ppc,
        rms_before_proj_px: rms_all,
    };
    if cam.shift_px < settings.still_cam_px && rms_all / ppc < settings.still_cam_px {
        return RealignVerdict::Unchanged(res);
    }
    res.camera_move = cam.homography;
    if let Some(found) = object_on_a_still_projector(pairs, tags, corr, settings, res.clone()) {
        return found;
    }
    if !cam.trusted {
        // The room's photo changed too much for its move to be believed, or could not measure
        // it at all, and the dots do not show a thing that moved on a still projector: a repair
        // would rest on a guess.
        return RealignVerdict::ScanAgain {
            reason: cam.why_not_trusted(),
        };
    }
    fit_a_moved_projector(pairs, tags, corr, cam, settings, res)
}

/// A thing that moved while the projector and the camera stayed: at least half of the dots
/// (and enough to fit) sit within a camera pixel of where the scan saw them and are spread over
/// the picture, and the dots that moved are a named face's and its neighbours'.
///
/// The still dots are the proof that neither the projector nor the camera moved: a move of
/// either moves every dot by one homography, and the only homography that leaves enough dots
/// spread over the picture in place is none. That is why this is read first, whatever the
/// camera's measure said (a pulled cabinet drags it): a homography fitted to the still dots and
/// some of the moved ones (a tilt that takes in part of the cabinet) is never taken for a
/// projector move. Dots bunched in one part of the picture prove nothing about the rest, so
/// they must reach across at least half of its width and half of its height.
///
/// Still dots spread over the picture are not proof enough on their own: a move of the
/// projector's corner (its four-corner keystone nudged, a lens or mount twist) keeps three
/// corners where they were and moves the fourth, so the dots in three corners stay still and
/// the ones by the fourth move. So before a face is named, one move must not explain them all
/// ([`one_move_explains`]).
fn object_on_a_still_projector(
    pairs: &[(Vec2, Vec2)],
    tags: &Tags<'_>,
    corr: &Correspondence,
    settings: &RealignSettings,
    mut res: RealignResult,
) -> Option<RealignVerdict> {
    let ppc = proj_per_cam(corr);
    let mask = still_projector(pairs, corr, settings)?;
    let id = Homography::identity();
    let faces = detect_moved_objects(pairs, tags, &mask, &id, ppc)?;
    let rms = rms_for_mask(pairs, &mask, &id);
    res.inliers = mask.iter().filter(|&&k| k).count();
    res.rms_proj_px = rms;
    res.rms_cam_px = rms / ppc;
    res.rms_before_proj_px = rms;
    res.subject = MovedSubject::Object { faces };
    Some(RealignVerdict::ObjectMoved(res))
}

/// The dots that show that the projector stayed (see [`object_on_a_still_projector`]), or `None`
/// when they do not show it.
fn still_projector(
    pairs: &[(Vec2, Vec2)],
    corr: &Correspondence,
    settings: &RealignSettings,
) -> Option<Vec<bool>> {
    let tol = settings.still_cam_px * proj_per_cam(corr);
    let mask: Vec<bool> = pairs.iter().map(|&(a, b)| a.distance(b) < tol).collect();
    let still = mask.iter().filter(|&&k| k).count();
    if still < settings.min_spots || still * 2 < pairs.len() {
        return None;
    }
    let kept = pairs
        .iter()
        .zip(&mask)
        .filter(|&(_, &k)| k)
        .map(|(p, _)| p.1);
    if !spans_half(kept, corr.proj_w, corr.proj_h) {
        return None;
    }
    (!one_move_explains(pairs, &mask, corr, tol)).then_some(mask)
}

/// The share of all the read dots one move of the projector or the camera must explain
/// before the dots that moved are taken for its doing, not a thing's.
const ONE_MOVE_SHARE: f64 = 0.85;

/// Whether one plausible move (a homography a bump gives, [`plausible_bump`]) puts at least
/// [`ONE_MOVE_SHARE`] of all the dots within `tol` projector pixels of where they were read,
/// and with them more than half of the ones that moved (those `still` leaves out). Then the
/// projector or the camera moved, whatever the still dots seemed to say.
///
/// The second half is what keeps a pulled cabinet a cabinet: the dots that stayed (13 to 16 of
/// 21 on the rates bench) fit no move but none, and a cabinet's face and the wall it disturbs
/// move by parallax and shadow, in the middle of the picture with still dots all round them,
/// which no single homography gives. A share alone would not do: a cabinet that moves only a
/// few dots leaves most of them still, explained by the identity.
fn one_move_explains(
    pairs: &[(Vec2, Vec2)],
    still: &[bool],
    corr: &Correspondence,
    tol: f64,
) -> bool {
    let Some((h, fit)) = homography::ransac(
        pairs,
        &homography::RansacSettings {
            threshold: tol,
            iterations: 450,
            seed: 1,
        },
    ) else {
        return false;
    };
    let explained = fit.iter().filter(|&&k| k).count();
    let moved = still.iter().filter(|&&k| !k).count();
    let moved_explained = fit.iter().zip(still).filter(|&(&f, &s)| f && !s).count();
    explained as f64 >= ONE_MOVE_SHARE * pairs.len() as f64
        && moved_explained * 2 > moved
        && plausible_bump(&h, corr.proj_w, corr.proj_h)
}

fn fit_a_moved_projector(
    pairs: &[(Vec2, Vec2)],
    tags: &Tags<'_>,
    corr: &Correspondence,
    cam: CameraMove,
    settings: &RealignSettings,
    mut res: RealignResult,
) -> RealignVerdict {
    let ppc = proj_per_cam(corr);
    let Some((proj_move, mask)) = homography::ransac(
        pairs,
        &homography::RansacSettings {
            threshold: (2.8 * ppc).max(3.5),
            iterations: 450,
            seed: 1,
        },
    ) else {
        return RealignVerdict::ScanAgain {
            reason: "Could not fit a consistent realignment homography; scan again.".into(),
        };
    };
    let inliers = mask.iter().filter(|&&k| k).count();
    let max_r = corr.proj_w.max(corr.proj_h);
    if inliers < settings.min_spots
        || inliers * 2 < pairs.len()
        || !shift::is_sane_homography(&proj_move, corr.proj_w, corr.proj_h, max_r)
    {
        return RealignVerdict::ScanAgain {
            reason: "Too few spots agreed on a valid projective move; scan again.".into(),
        };
    }
    let (rms_after, rms_before) = (
        rms_for_mask(pairs, &mask, &proj_move),
        rms_for_mask(pairs, &mask, &Homography::identity()),
    );
    let (rms_cam, proj_shift) = (
        rms_after / ppc,
        shift::measure_shifts(&proj_move, corr.proj_w, corr.proj_h).0,
    );
    let tol = settings.still_cam_px * ppc;
    if rms_cam > settings.max_fit_rms_cam_px
        || (proj_shift >= tol && rms_after >= rms_before * 0.90)
    {
        let reason = format!(
            "Realignment fit did not improve accuracy ({rms_cam:.1} camera px); scan again."
        );
        return RealignVerdict::ScanAgain { reason };
    }
    res.inliers = inliers;
    res.rms_proj_px = rms_after;
    res.rms_cam_px = rms_cam;
    res.rms_before_proj_px = rms_before;
    if let Some(faces) = detect_moved_objects(pairs, tags, &mask, &proj_move, ppc) {
        res.projector_move = proj_move;
        res.projector_shift_px = proj_shift;
        res.subject = MovedSubject::Object { faces };
        return RealignVerdict::ObjectMoved(res);
    }
    // The projector is still when the dots, the camera's move taken out, already sit within a
    // camera pixel (root mean square) of where the scan saw them. The corners of a homography
    // fitted to that leftover are not a projector move: they stretch the camera measure's own
    // error of a few tenths of a pixel out to the picture's corners, 1 to 1.5 camera pixels.
    if proj_shift < tol || rms_before < tol {
        if cam.shift_px < settings.still_cam_px {
            // Neither the projector nor the camera moved by a camera pixel (the camera's move
            // was taken as none): the dots the fit left out were misread, not a move, and a
            // thing that moved was answered above. Nothing to repair.
            return RealignVerdict::Unchanged(res);
        }
        res.subject = MovedSubject::Camera;
        return RealignVerdict::Repaired(res);
    }
    if !plausible_bump(&proj_move, corr.proj_w, corr.proj_h) {
        return RealignVerdict::ScanAgain {
            reason: "The projector's fitted move is larger or more slanted than a bump gives; \
                     scan again."
                .into(),
        };
    }
    // Dots that show that the projector stayed (spread over the picture, with no single
    // plausible move explaining the rest): a thing no surface is mapped on moved, and the fit
    // took in some of its dots. Reading this at any correlation also catches a small cabinet
    // whose room still correlates strongly with the scan (for example 0.93) and whose camera
    // measure stayed under a camera pixel. A bumped projector leaves no such still dots, and a
    // one-corner keystone shift is already allowed by `one_move_explains`.
    if still_projector(pairs, corr, settings).is_some() {
        return RealignVerdict::ScanAgain {
            reason: cam.why_not_trusted(),
        };
    }
    res.subject = MovedSubject::Projector;
    res.projector_move = proj_move;
    res.projector_shift_px = proj_shift;
    RealignVerdict::Repaired(res)
}

/// Whether `pts` reach across at least half of a `w` by `h` picture's width and half of its
/// height.
fn spans_half(pts: impl Iterator<Item = Vec2>, w: u32, h: u32) -> bool {
    let (lo, hi) = pts.fold(
        (
            Vec2::new(f64::INFINITY, f64::INFINITY),
            Vec2::new(f64::NEG_INFINITY, f64::NEG_INFINITY),
        ),
        |(lo, hi), p| {
            (
                Vec2::new(lo.x.min(p.x), lo.y.min(p.y)),
                Vec2::new(hi.x.max(p.x), hi.y.max(p.y)),
            )
        },
    );
    hi.x - lo.x >= 0.5 * f64::from(w) && hi.y - lo.y >= 0.5 * f64::from(h)
}

/// Whether `h` (old projector pixel to new) is a move a knock gives a projector: no corner
/// moved by more than 15 % of the picture's width, the picture's area within 15 % and each of
/// its sides within 8 % of its length (a turn of several degrees, a nudged zoom). A fit that
/// shrinks the picture by a third or slants it strongly was fitted to dots that did not move
/// together, and would put the show off the room.
pub(super) fn plausible_bump(h: &Homography, w: u32, ht: u32) -> bool {
    let c = shift::image_corners(w, ht);
    let Some(m) = c.iter().map(|&p| h.map(p)).collect::<Option<Vec<_>>>() else {
        return false;
    };
    let reach = 0.15 * f64::from(w.max(ht));
    if m.iter().any(|p| !p.is_finite()) || c.iter().zip(&m).any(|(a, b)| a.distance(*b) > reach) {
        return false;
    }
    let area = |q: &[Vec2]| {
        0.5 * (0..4)
            .map(|i| q[i].cross(q[(i + 1) % 4]))
            .sum::<f64>()
            .abs()
    };
    let (before, after) = (area(&c), area(&m));
    if before <= 0.0 || !(0.85..=1.18).contains(&(after / before)) {
        return false;
    }
    (0..4).all(|i| {
        let side = c[i].distance(c[(i + 1) % 4]);
        side > 0.0 && (0.92..=1.08).contains(&(m[i].distance(m[(i + 1) % 4]) / side))
    })
}

/// The named faces that moved, from the dots `mask` leaves out that `h` misses by 3.5 camera
/// pixels or more: a face is named when two or more of its own dots moved, and the answer holds
/// only when most of the moved dots are on a named face or next to one.
///
/// A thing pulled out from the wall moves more than its own dots: it now covers the wall dots
/// beside it, its shadow from the projector grows over others, and it hides more of the wall
/// from the camera. Those dots are not on the face, but they are nearer to one of its guard
/// spots than to any dot that stayed (`mask`): the wall around them is what changed. A moved
/// dot no nearer to a moved face than to a dot that stayed is not the face's doing (a second
/// thing moved, or a misread), and when such dots are more than half of those that moved, the
/// face does not explain what the camera sees.
fn detect_moved_objects(
    pairs: &[(Vec2, Vec2)],
    tags: &Tags<'_>,
    mask: &[bool],
    h: &Homography,
    ppc: f64,
) -> Option<Vec<String>> {
    let min_err = 3.5 * ppc;
    let moved: Vec<usize> = (0..pairs.len())
        .filter(|&i| {
            let (old_p, new_p) = pairs[i];
            !mask[i] && h.map(old_p).map_or(f64::INFINITY, |q| q.distance(new_p)) >= min_err
        })
        .collect();
    if moved.len() < 2 {
        return None;
    }
    let mut by_face = HashMap::<&str, usize>::new();
    for f in moved
        .iter()
        .filter_map(|&i| tags.per_pair.get(i).copied().flatten())
    {
        *by_face.entry(f).or_insert(0) += 1;
    }
    let mut faces: Vec<&str> = by_face
        .into_iter()
        .filter(|&(_, c)| c >= 2)
        .map(|(id, _)| id)
        .collect();
    if faces.is_empty() {
        return None;
    }
    faces.sort_unstable();
    let named = |t: Option<&str>| t.is_some_and(|f| faces.contains(&f));
    let near = |p: Vec2, of: &mut dyn Iterator<Item = Vec2>| {
        of.map(|q| q.distance(p)).fold(f64::INFINITY, f64::min)
    };
    let unexplained = moved
        .iter()
        .filter(|&&i| !named(tags.per_pair.get(i).copied().flatten()))
        .filter(|&&i| {
            let p = pairs[i].1;
            let to_face = near(
                p,
                &mut tags
                    .face_spots
                    .iter()
                    .filter(|&&(_, f)| faces.contains(&f))
                    .map(|&(q, _)| q),
            );
            let to_still = near(
                p,
                &mut pairs
                    .iter()
                    .zip(mask)
                    .filter(|&(_, &k)| k)
                    .map(|(q, _)| q.1),
            );
            to_face >= to_still
        })
        .count();
    (unexplained * 2 <= moved.len()).then(|| faces.into_iter().map(String::from).collect())
}

fn rms_for_mask(pairs: &[(Vec2, Vec2)], mask: &[bool], h: &Homography) -> f64 {
    let (mut ss, mut c) = (0.0, 0usize);
    for (&(a, b), &k) in pairs.iter().zip(mask) {
        if k {
            if let Some(m) = h.map(a) {
                ss += m.distance(b).powi(2);
                c += 1;
            }
        }
    }
    if c == 0 {
        f64::INFINITY
    } else {
        (ss / c as f64).sqrt()
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    /// A map's sizes as the rates bench has them: a 128 by 72 camera, a 256 by 144 projector.
    fn small_map() -> Correspondence {
        Correspondence {
            cam_w: 128,
            cam_h: 72,
            proj_w: 256,
            proj_h: 144,
            proj: vec![[f32::NAN; 2]; 128 * 72],
            confidence: vec![0; 128 * 72],
            band: Vec::new(),
        }
    }

    /// 24 dots in a 6 by 4 grid over the projector's picture; the four of the top left 2 by 2
    /// block are on the face "cabinet".
    fn dots() -> (Vec<Vec2>, Vec<Option<&'static str>>) {
        let mut pts = Vec::new();
        let mut tags = Vec::new();
        for j in 0..4 {
            for i in 0..6 {
                pts.push(Vec2::new(
                    20.0 + 43.0 * f64::from(i),
                    16.0 + 37.0 * f64::from(j),
                ));
                tags.push((i < 2 && j < 2).then_some("cabinet"));
            }
        }
        (pts, tags)
    }

    /// The move that takes the picture's corners to `f(corner)`.
    fn moved_by(f: impl Fn(Vec2) -> Vec2) -> Homography {
        let c = shift::image_corners(256, 144);
        Homography::from_points(c, [f(c[0]), f(c[1]), f(c[2]), f(c[3])]).unwrap()
    }

    fn zoomed(s: f64, by: Vec2) -> Homography {
        let mid = Vec2::new(128.0, 72.0);
        moved_by(|p| mid + (p - mid).scale(s) + by)
    }

    fn camera(shift_px: f64, score: f64) -> CameraMove {
        let h = if shift_px > 0.0 {
            zoomed(1.0, Vec2::new(shift_px, 0.0))
        } else {
            Homography::identity()
        };
        CameraMove::from_measure((h, score, shift_px), &RealignSettings::default())
    }

    /// The verdict on `pairs`, whose dots are the grid of [`dots`] in order (their faces in
    /// `tags`).
    fn verdict(pairs: &[(Vec2, Vec2)], tags: &[Option<&str>], cam: CameraMove) -> RealignVerdict {
        let n = pairs.len();
        let (pts, _) = dots();
        let face_spots: Vec<(Vec2, &str)> = pts
            .iter()
            .zip(tags)
            .filter_map(|(&p, t)| t.map(|f| (p, f)))
            .collect();
        evaluate_projector_fit(
            pairs,
            &Tags {
                per_pair: tags,
                face_spots: &face_spots,
            },
            (n, n),
            &small_map(),
            cam,
            &RealignSettings::default(),
        )
    }

    #[test]
    fn a_camera_move_believed_only_from_a_room_that_still_looks_like_the_scan() {
        let s = RealignSettings::default();
        let knocked = CameraMove::from_measure((Homography::identity(), 0.98, 3.0), &s);
        assert!(knocked.trusted && (knocked.shift_px - 3.0).abs() < 1e-12);
        let pulled = CameraMove::from_measure((zoomed(1.0, Vec2::new(2.5, 0.0)), 0.6, 2.5), &s);
        assert!(!pulled.trusted && pulled.shift_px.abs() < 1e-12);
        assert!(
            pulled
                .homography
                .map(Vec2::new(10.0, 10.0))
                .unwrap()
                .distance(Vec2::new(10.0, 10.0))
                < 1e-9
        );
        let still = CameraMove::from_measure((Homography::identity(), 0.6, 0.4), &s);
        assert!(still.trusted);
    }

    #[test]
    fn a_knocked_camera_whose_leftover_is_within_a_camera_pixel_is_named_camera() {
        // What CI's camera trials left once the camera's move was taken out: a homography
        // whose corners moved about 3 projector pixels (here a 2 % zoom: 2.9 px at the
        // corners) and that moves the dots by under one camera pixel on average.
        let (pts, tags) = dots();
        let leftover = zoomed(1.02, Vec2::ZERO);
        let pairs: Vec<_> = pts.iter().map(|&p| (p, leftover.map(p).unwrap())).collect();
        let RealignVerdict::Repaired(r) = verdict(&pairs, &tags, camera(3.0, 0.98)) else {
            panic!("expected a repair of the camera");
        };
        assert_eq!(r.subject, MovedSubject::Camera);
        assert!(r.projector_shift_px.abs() < 1e-12);
    }

    #[test]
    fn a_bumped_projector_is_still_repaired() {
        let (pts, tags) = dots();
        let bump = zoomed(1.015, Vec2::new(4.0, -1.5));
        let pairs: Vec<_> = pts.iter().map(|&p| (p, bump.map(p).unwrap())).collect();
        let RealignVerdict::Repaired(r) = verdict(&pairs, &tags, camera(0.0, 0.98)) else {
            panic!("expected a repair of the projector");
        };
        assert_eq!(r.subject, MovedSubject::Projector);
        let q = r.projector_move.map(Vec2::new(200.0, 100.0)).unwrap();
        assert!(q.distance(bump.map(Vec2::new(200.0, 100.0)).unwrap()) < 0.1);
    }

    /// Wall dots where the scan saw them, the cabinet's four moved 15 projector pixels.
    fn cabinet_pulled() -> (Vec<(Vec2, Vec2)>, Vec<Option<&'static str>>) {
        let (pts, tags) = dots();
        let pairs = pts
            .iter()
            .zip(&tags)
            .map(|(&p, t)| {
                (
                    p,
                    if t.is_some() {
                        p + Vec2::new(-15.0, 3.0)
                    } else {
                        p
                    },
                )
            })
            .collect();
        (pairs, tags)
    }

    #[test]
    fn a_pulled_cabinet_is_named_whatever_the_camera_measure_said() {
        let (pairs, tags) = cabinet_pulled();
        for cam in [camera(0.0, 0.62), camera(2.5, 0.6)] {
            let v = verdict(&pairs, &tags, cam);
            let RealignVerdict::ObjectMoved(r) = &v else {
                panic!("expected the cabinet, got {v:?}");
            };
            assert_eq!(
                r.subject,
                MovedSubject::Object {
                    faces: vec!["cabinet".into()]
                }
            );
            assert!(r.projector_shift_px.abs() < 1e-12);
        }
    }

    /// The dots of CI's first-twenty trial 7 (a cabinet pulled 30 to 45 cm out), as the check
    /// read them: `(projector pixel, how far the dot moved from where the scan saw it, face)`.
    /// Fourteen dots over the whole picture stayed within 0.3 projector pixels; the cabinet's
    /// two read dots moved 18 pixels, and five wall dots beside it (now covered, shadowed or
    /// hidden by it) moved 8 to 35 pixels: more of the moved dots are off the face than on it.
    const PULLED_CABINET: [(f64, f64, f64, f64, Option<&str>); 21] = [
        (144.6, 44.1, -0.06, 0.04, None),
        (140.3, 106.6, -0.06, 0.04, None),
        (211.0, 45.2, -0.16, -0.05, None),
        (224.2, 136.9, 0.05, 0.09, None),
        (120.9, 4.8, 0.0, 0.04, None),
        (176.4, 72.9, -0.03, 0.0, None),
        (240.1, 9.4, 0.0, -0.01, None),
        (244.5, 77.3, 0.02, 0.01, None),
        (158.8, 139.5, 0.03, -0.03, None),
        (9.8, 5.6, 0.02, -0.05, None),
        (185.4, 110.3, 0.0, -0.07, None),
        (162.6, 6.4, 0.0, -0.06, None),
        (202.3, 8.0, 0.13, 0.04, None),
        (211.2, 86.7, 0.23, 0.05, None),
        (10.3, 88.5, -5.39, 6.54, None),
        (10.1, 47.0, -12.30, 14.71, None),
        (73.2, 131.7, 18.14, -2.31, Some("cabinet")),
        (52.7, 107.0, 34.63, -3.87, None),
        (57.1, 27.5, -22.43, -16.04, None),
        (107.6, 91.1, 17.77, -2.12, Some("cabinet")),
        (112.6, 130.4, 17.87, -2.10, None),
    ];

    #[test]
    fn a_pulled_cabinet_that_disturbs_the_wall_beside_it_is_named() {
        let pairs: Vec<(Vec2, Vec2)> = PULLED_CABINET
            .iter()
            .map(|&(x, y, dx, dy, _)| (Vec2::new(x - dx, y - dy), Vec2::new(x, y)))
            .collect();
        let tags: Vec<Option<&str>> = PULLED_CABINET.iter().map(|r| r.4).collect();
        // All four of the cabinet's guard spots, two of which were not read now.
        let face_spots: Vec<(Vec2, &str)> =
            [(73.0, 132.0), (98.0, 42.0), (53.0, 76.0), (108.0, 91.0)]
                .iter()
                .map(|&(x, y)| (Vec2::new(x, y), "cabinet"))
                .collect();
        let tags = Tags {
            per_pair: &tags,
            face_spots: &face_spots,
        };
        // The camera's measure as CI had it: a move not believed (0.62), and one under a pixel.
        for cam in [camera(2.5, 0.62), camera(0.0, 0.62), camera(0.0, 0.98)] {
            let n = pairs.len();
            let v = evaluate_projector_fit(
                &pairs,
                &tags,
                (24, n),
                &small_map(),
                cam,
                &RealignSettings::default(),
            );
            let RealignVerdict::ObjectMoved(r) = &v else {
                panic!("expected the cabinet, got {v:?}");
            };
            assert_eq!(
                r.subject,
                MovedSubject::Object {
                    faces: vec!["cabinet".into()]
                }
            );
            assert_eq!(r.inliers, 14);
        }
    }

    /// A cabinet no surface is mapped on, pulled out in a drawn room of the rates bench, as the
    /// dots were read (`(projector pixel, how far the dot moved from where the scan saw it)`,
    /// from a port of the bench, 2026-12-22): thirteen dots over the whole picture stayed, and
    /// one tilt takes in sixteen of the 21, among them two on the cabinet.
    const UNMAPPED_CABINET: [(f64, f64, f64, f64); 21] = [
        (185.6, 138.8, -0.10, -0.03),
        (246.7, 137.8, -0.07, 0.02),
        (53.9, 19.8, -0.03, -0.05),
        (215.1, 122.5, 0.0, -0.06),
        (148.8, 112.4, -0.01, -0.05),
        (124.3, 8.4, -0.02, -0.02),
        (153.3, 29.5, 0.0, -0.02),
        (167.3, 63.4, -0.01, -0.01),
        (194.0, 96.0, 0.02, -0.02),
        (229.9, 11.0, 0.03, -0.02),
        (180.4, 7.5, 0.04, -0.01),
        (206.2, 45.4, 0.02, 0.02),
        (234.5, 76.9, 0.03, 0.01),
        (10.3, 91.2, -3.96, -0.72),
        (11.3, 6.5, 0.28, 0.14),
        (10.8, 51.5, -5.93, -6.73),
        (9.7, 136.9, -19.66, 6.18),
        (86.0, 98.8, 17.07, -1.85),
        (86.3, 40.4, 17.07, -1.47),
        (108.0, 72.0, 16.51, -1.64),
        (107.8, 129.4, 16.71, -1.83),
    ];

    #[test]
    fn a_pulled_cabinet_nobody_mapped_never_moves_the_picture() {
        let pairs: Vec<(Vec2, Vec2)> = UNMAPPED_CABINET
            .iter()
            .map(|&(x, y, dx, dy)| (Vec2::new(x - dx, y - dy), Vec2::new(x, y)))
            .collect();
        // The camera's measure in that room: 0.8 camera pixels, correlation 0.668.
        let cam = CameraMove::from_measure(
            (Homography::identity(), 0.668, 0.8),
            &RealignSettings::default(),
        );
        let v = verdict(&pairs, &[None; 21], cam);
        let RealignVerdict::ScanAgain { reason } = &v else {
            panic!("expected scan again, got {v:?}");
        };
        assert!(reason.contains("Something big in the room"), "{reason}");
        assert!(reason.contains("Nothing was changed."), "{reason}");
        assert!(reason.contains("Scan again."), "{reason}");
    }

    #[test]
    fn a_pulled_cabinet_nobody_mapped_is_refused_even_at_high_correlation() {
        let pairs: Vec<(Vec2, Vec2)> = UNMAPPED_CABINET
            .iter()
            .map(|&(x, y, dx, dy)| (Vec2::new(x - dx, y - dy), Vec2::new(x, y)))
            .collect();
        // A small cabinet whose room still correlates at 0.93 with the camera measure under a
        // pixel: reading `still_projector` at any correlation refuses it with no repair.
        let cam = CameraMove::from_measure(
            (Homography::identity(), 0.93, 0.5),
            &RealignSettings::default(),
        );
        let v = verdict(&pairs, &[None; 21], cam);
        let RealignVerdict::ScanAgain { reason } = &v else {
            panic!("expected scan again, got {v:?}");
        };
        assert!(reason.contains("Nothing was changed."), "{reason}");
        assert!(reason.contains("Scan again."), "{reason}");
    }

    #[test]
    fn a_projector_corner_moved_with_three_kept_is_not_a_cabinet_in_that_corner() {
        // The projector's top left corner nudged 14 by 8 projector pixels (7 by 4 camera
        // pixels), the other three kept: 14 of the 24 dots stay within a camera pixel and reach
        // across the picture, and three of the cabinet's four dots, in that corner, move by 7.5
        // to 12 pixels. One move explains every dot, so it is the projector, not the cabinet.
        let (pts, tags) = dots();
        let keystone = moved_by(|p| {
            if p.x < 1.0 && p.y < 1.0 {
                p + Vec2::new(-14.0, -8.0)
            } else {
                p
            }
        });
        let pairs: Vec<_> = pts.iter().map(|&p| (p, keystone.map(p).unwrap())).collect();
        let tol = RealignSettings::default().still_cam_px * 2.0;
        let still = pairs.iter().filter(|(a, b)| a.distance(*b) < tol).count();
        assert!(
            still * 2 >= pairs.len(),
            "{still} still: the old rule's case"
        );
        let v = verdict(&pairs, &tags, camera(0.0, 0.98));
        let RealignVerdict::Repaired(r) = &v else {
            panic!("expected a repair of the projector, got {v:?}");
        };
        assert_eq!(r.subject, MovedSubject::Projector);
        let q = r.projector_move.map(Vec2::new(30.0, 20.0)).unwrap();
        assert!(q.distance(keystone.map(Vec2::new(30.0, 20.0)).unwrap()) < 0.5);
        // The same in a dim room: the dots that stayed do not speak against that one move.
        let v = verdict(&pairs, &tags, camera(0.0, 0.6));
        assert!(matches!(v, RealignVerdict::Repaired(_)), "{v:?}");
        // With a camera that is not believed, nothing is repaired, and no cabinet is named.
        let v = verdict(&pairs, &tags, camera(2.5, 0.6));
        assert!(matches!(v, RealignVerdict::ScanAgain { .. }), "{v:?}");
    }

    #[test]
    fn a_cabinet_and_a_second_change_far_from_it_are_not_named_the_cabinet() {
        // The cabinet's four dots moved, and so did five dots in the far right corner, nearer to
        // wall dots that stayed than to the cabinet: the cabinet does not explain them.
        let (pts, tags) = dots();
        let pairs: Vec<_> = pts
            .iter()
            .enumerate()
            .map(|(k, &p)| {
                let (i, j) = (k % 6, k / 6);
                let far = (j == 3 && i >= 3) || (j == 2 && i >= 4);
                let moved = tags[k].is_some() || far;
                (p, if moved { p + Vec2::new(-15.0, 3.0) } else { p })
            })
            .collect();
        let v = verdict(&pairs, &tags, camera(2.5, 0.6));
        assert!(matches!(v, RealignVerdict::ScanAgain { .. }), "{v:?}");
    }

    #[test]
    fn still_dots_bunched_in_one_part_of_the_picture_prove_nothing() {
        // Only the right half's dots (149 to 235 projector pixels across, of 256) stayed: they
        // do not show that the projector did not move, so the cabinet is not named from them.
        let (pts, tags) = dots();
        let pairs: Vec<_> = pts
            .iter()
            .enumerate()
            .map(|(k, &p)| {
                (
                    p,
                    if k % 6 < 3 {
                        p + Vec2::new(-15.0, 3.0)
                    } else {
                        p
                    },
                )
            })
            .collect();
        let v = verdict(&pairs, &tags, camera(2.5, 0.6));
        assert!(matches!(v, RealignVerdict::ScanAgain { .. }), "{v:?}");
    }

    #[test]
    fn a_camera_that_could_not_be_measured_never_leads_to_a_repair() {
        // A bare wall: the scan's photos have no texture to measure the camera on. Every dot
        // moved by one homography, which a knocked camera gives just as a bumped projector
        // does: no repair, and the answer says why.
        let (pts, tags) = dots();
        let bump = zoomed(1.015, Vec2::new(4.0, -1.5));
        let pairs: Vec<_> = pts.iter().map(|&p| (p, bump.map(p).unwrap())).collect();
        let v = verdict(&pairs, &tags, CameraMove::unmeasured());
        let RealignVerdict::ScanAgain { reason } = &v else {
            panic!("expected scan again, got {v:?}");
        };
        assert!(reason.contains("too little texture"), "{reason}");
        // The dots alone still settle the rest: nothing moved, or only the cabinet.
        let still: Vec<_> = pts.iter().map(|&p| (p, p)).collect();
        let v = verdict(&still, &tags, CameraMove::unmeasured());
        assert!(matches!(v, RealignVerdict::Unchanged(_)), "{v:?}");
        let (pulled, tags) = cabinet_pulled();
        let v = verdict(&pulled, &tags, CameraMove::unmeasured());
        assert!(matches!(v, RealignVerdict::ObjectMoved(_)), "{v:?}");
    }

    #[test]
    fn no_repair_rests_on_a_camera_move_that_is_not_believed() {
        let (pts, tags) = dots();
        let bump = zoomed(1.015, Vec2::new(4.0, -1.5));
        let pairs: Vec<_> = pts.iter().map(|&p| (p, bump.map(p).unwrap())).collect();
        let v = verdict(&pairs, &tags, camera(2.5, 0.6));
        assert!(matches!(v, RealignVerdict::ScanAgain { .. }), "{v:?}");
    }

    #[test]
    fn a_projector_fit_no_bump_gives_is_refused() {
        // CI's worst answer: a fit that shrank the picture to 0.63 of its width.
        let (pts, tags) = dots();
        let wild = zoomed(0.7, Vec2::new(10.0, 4.0));
        let pairs: Vec<_> = pts.iter().map(|&p| (p, wild.map(p).unwrap())).collect();
        let v = verdict(&pairs, &tags, camera(0.0, 0.98));
        assert!(matches!(v, RealignVerdict::ScanAgain { .. }), "{v:?}");
    }

    #[test]
    fn a_bump_is_a_small_turn_or_zoom_and_nothing_wilder() {
        let ok = |h: &Homography| plausible_bump(h, 256, 144);
        assert!(ok(&Homography::identity()));
        assert!(ok(&zoomed(1.02, Vec2::new(5.3, 2.0))));
        assert!(ok(&zoomed(0.98, Vec2::new(-5.3, 0.0))));
        assert!(!ok(&zoomed(0.7, Vec2::ZERO)));
        assert!(!ok(&zoomed(1.0, Vec2::new(45.0, 0.0))));
        // A strong keystone: the right side 15 % shorter than the left.
        let slanted = moved_by(|p| {
            let k = 1.0 - 0.15 * p.x / 256.0;
            Vec2::new(p.x, 72.0 + (p.y - 72.0) * k)
        });
        assert!(!ok(&slanted));
    }
}
