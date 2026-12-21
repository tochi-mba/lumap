//! What moved, from the guard dots once the camera's move is taken out of them: nothing, the
//! camera, the projector (one homography moves every dot) or a thing in the room (a cluster of
//! a named face's dots moved and the rest stayed where the scan saw them).

use super::{proj_per_cam, MovedSubject, RealignResult, RealignSettings, RealignVerdict};
use crate::{correspondence::Correspondence, homography, shift};
use lumap_core::geom::{Homography, Vec2};
use std::collections::HashMap;

/// The least ECC correlation at which a measured camera move (a camera pixel or more) is
/// believed. A knocked camera in an otherwise unchanged room correlates at about 0.98 with the
/// scan; a cabinet pulled out from the wall (its face, the wall it hid and its new shadow all
/// change) at about 0.6, and the move the ECC then finds is the cabinet's pull, not the
/// camera's.
pub(super) const CAMERA_TRUST: f64 = 0.75;

/// The camera's move the dots are read through.
#[derive(Debug, Clone, Copy)]
pub(super) struct CameraMove {
    /// Scan camera to camera now (identity when the camera is taken as still).
    pub homography: Homography,
    /// The ECC correlation it was measured with.
    pub score: f64,
    /// Its largest corner shift, in camera pixels (0 when the camera is taken as still).
    pub shift_px: f64,
    /// Whether a repair may rest on it. When the measured move was not believed the camera is
    /// taken as still, and only "unchanged" or "a thing moved" may be answered from it.
    pub trusted: bool,
}

impl CameraMove {
    /// The move to read the dots through, from the camera's measure: a move of a camera pixel
    /// or more measured with a correlation under [`CAMERA_TRUST`] is not believed, and the
    /// camera is then taken as still without trust.
    pub(super) fn from_measure(
        (homography, score, shift_px): (Homography, f64, f64),
        settings: &RealignSettings,
    ) -> Self {
        if shift_px >= settings.still_cam_px && score < CAMERA_TRUST {
            Self {
                homography: Homography::identity(),
                score,
                shift_px: 0.0,
                trusted: false,
            }
        } else {
            Self {
                homography,
                score,
                shift_px,
                trusted: true,
            }
        }
    }
}

/// The verdict from the dots' pairs `(projector pixel the scan saw there, projector pixel of
/// the dot)`, read through `cam`.
pub(super) fn evaluate_projector_fit(
    pairs: &[(Vec2, Vec2)],
    tags: &[Option<&str>],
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
    if let Some(found) = object_on_a_still_projector(pairs, tags, ppc, settings, res.clone()) {
        return found;
    }
    if !cam.trusted {
        // The room's photo changed too much for its move to be believed, and the dots do not
        // show a thing that moved on a still projector: a repair would rest on a guess.
        return RealignVerdict::ScanAgain {
            reason: "The camera's view of the room changed too much to tell what moved; step out \
                     of the picture and check again, or scan again."
                .into(),
        };
    }
    fit_a_moved_projector(pairs, tags, corr, cam, settings, res)
}

/// A thing that moved while the projector stayed: at least half of the dots (and enough to
/// fit) sit within a camera pixel of where the scan saw them, and the dots that moved are a
/// named face's. A projector that moved moves nearly every dot by one homography, so this is
/// read first: a homography fitted to the still dots and some of the moved ones (a tilt that
/// takes in part of the cabinet) is never taken for a projector move.
fn object_on_a_still_projector(
    pairs: &[(Vec2, Vec2)],
    tags: &[Option<&str>],
    ppc: f64,
    settings: &RealignSettings,
    mut res: RealignResult,
) -> Option<RealignVerdict> {
    let tol = settings.still_cam_px * ppc;
    let mask: Vec<bool> = pairs.iter().map(|&(a, b)| a.distance(b) < tol).collect();
    let still = mask.iter().filter(|&&k| k).count();
    if still < settings.min_spots || still * 2 < pairs.len() {
        return None;
    }
    let id = Homography::identity();
    let faces = detect_moved_objects(pairs, tags, &mask, &id, ppc)?;
    let rms = rms_for_mask(pairs, &mask, &id);
    res.inliers = still;
    res.rms_proj_px = rms;
    res.rms_cam_px = rms / ppc;
    res.rms_before_proj_px = rms;
    res.subject = MovedSubject::Object { faces };
    Some(RealignVerdict::ObjectMoved(res))
}

fn fit_a_moved_projector(
    pairs: &[(Vec2, Vec2)],
    tags: &[Option<&str>],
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
    res.subject = MovedSubject::Projector;
    res.projector_move = proj_move;
    res.projector_shift_px = proj_shift;
    RealignVerdict::Repaired(res)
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

fn detect_moved_objects(
    pairs: &[(Vec2, Vec2)],
    tags: &[Option<&str>],
    mask: &[bool],
    h: &Homography,
    ppc: f64,
) -> Option<Vec<String>> {
    let min_err = 3.5 * ppc;
    let (mut by_face, mut total, mut untagged) = (HashMap::<&str, usize>::new(), 0usize, 0usize);
    for ((&(old_p, new_p), &inlier), tag) in pairs.iter().zip(mask).zip(tags) {
        if inlier || h.map(old_p).map_or(f64::INFINITY, |q| q.distance(new_p)) < min_err {
            continue;
        }
        total += 1;
        if let Some(f) = tag {
            *by_face.entry(f).or_insert(0) += 1;
        } else {
            untagged += 1;
        }
    }
    if total < 2 || untagged * 2 > total {
        return None;
    }
    let mut faces: Vec<String> = by_face
        .into_iter()
        .filter(|&(_, c)| c >= 2)
        .map(|(id, _)| id.to_string())
        .collect();
    faces.sort();
    (!faces.is_empty()).then_some(faces)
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

    fn verdict(pairs: &[(Vec2, Vec2)], tags: &[Option<&str>], cam: CameraMove) -> RealignVerdict {
        let n = pairs.len();
        evaluate_projector_fit(
            pairs,
            tags,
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
