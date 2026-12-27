//! Single-surface refit from the two-photo put-back capture (`fit-one-moved-surface-from-two-photos`).
//!
//! When `realign` reports `RealignVerdict::ObjectMoved` naming a single face, the person may press
//! **Fit it again** beside that verdict. This module computes a conservative local move for only
//! that one surface from the already-captured dot matches (nothing extra is projected). When the
//! evidence is thin, split, implausible, or blocked by Blackout or a running show, it returns an
//! `Unsure` or `Refused` verdict with plain-English text so callers leave every surface unchanged.
//!
//! Pure, deterministic, no I/O, no external dependencies.

use crate::homography::{self, RansacSettings};
use crate::realign::{MovedSubject, RealignVerdict};
use crate::shift::is_sane_homography;
use lumap_core::geom::{Homography, Mat3, Vec2};

/// Exact button label shown beside a single-object `ObjectMoved` verdict.
pub const FIT_IT_AGAIN_LABEL: &str = "Fit it again";

/// Spoken accessibility label for [`FIT_IT_AGAIN_LABEL`].
pub const FIT_IT_AGAIN_SPOKEN: &str = "Fit this moved surface again from the same two photos";

/// Refusal copy when Blackout is active.
pub const REFUSED_BLACKOUT: &str =
    "The wall is blacked out: lift the blackout before fitting this surface again.";

/// Refusal copy when a show is currently running.
pub const REFUSED_SHOW_RUNNING: &str =
    "A show is running: stop it before fitting this surface again.";

/// Plain-English verdict gate mirrors `put_back.rs` safety rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FitGate {
    /// True when the projector wall is blacked out.
    pub blackout: bool,
    /// True when a show is currently running.
    pub show_running: bool,
}

impl FitGate {
    /// A gate where refitting is permitted.
    #[must_use]
    pub const fn open() -> Self {
        Self {
            blackout: false,
            show_running: false,
        }
    }
}

/// Returns a plain-English refusal when `gate` blocks refitting, or `None` when allowed.
#[must_use]
pub const fn gate_reason(gate: FitGate) -> Option<&'static str> {
    if gate.blackout {
        Some(REFUSED_BLACKOUT)
    } else if gate.show_running {
        Some(REFUSED_SHOW_RUNNING)
    } else {
        None
    }
}

/// Returns the single named face when **Fit it again** should be offered for `verdict`.
///
/// Multi-object moves or unnamed objects return `None`.
#[must_use]
pub fn single_moved_face(verdict: &RealignVerdict) -> Option<&str> {
    match verdict {
        RealignVerdict::ObjectMoved(result) => match &result.subject {
            MovedSubject::Object { faces } if faces.len() == 1 => {
                let name = faces[0].trim();
                if name.is_empty() {
                    None
                } else {
                    Some(name)
                }
            }
            _ => None,
        },
        _ => None,
    }
}

/// Conservative thresholds for accepting a single-surface refit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SurfaceFitSettings {
    /// Minimum inlier dots required to accept a full 2D homography.
    pub min_homography_spots: usize,
    /// Minimum agreeing dots required to accept a 2D translation fallback.
    pub min_translation_spots: usize,
    /// Minimum shift in camera pixels before treating a face as actually moved.
    pub still_cam_px: f64,
    /// Maximum allowed inlier RMS residual in camera pixels.
    pub max_fit_rms_cam_px: f64,
    /// Minimum fraction of the face's matched dots that must agree as inliers.
    pub min_inlier_share: f64,
    /// Maximum corner move as a fraction of the projector's longest side.
    pub max_shift_fraction: f64,
    /// Lower bound on fitted surface area relative to before.
    pub min_area_ratio: f64,
    /// Upper bound on fitted surface area relative to before.
    pub max_area_ratio: f64,
    /// Lower bound on each fitted surface side length relative to before.
    pub min_side_ratio: f64,
    /// Upper bound on each fitted surface side length relative to before.
    pub max_side_ratio: f64,
    /// Fitted RMS must be strictly below `rms_before * min_improvement_ratio`.
    pub min_improvement_ratio: f64,
}

impl Default for SurfaceFitSettings {
    fn default() -> Self {
        Self {
            min_homography_spots: 4,
            min_translation_spots: 3,
            still_cam_px: 1.0,
            max_fit_rms_cam_px: 2.5,
            min_inlier_share: 0.65,
            max_shift_fraction: 0.25,
            min_area_ratio: 0.65,
            max_area_ratio: 1.50,
            min_side_ratio: 0.78,
            max_side_ratio: 1.28,
            min_improvement_ratio: 0.90,
        }
    }
}

/// Inputs for refitting one moved surface strictly from the existing two-photo dot pairs.
#[derive(Debug, Clone, Copy)]
pub struct FaceSurfaceRefitRequest<'a> {
    /// Named face reported by [`single_moved_face`].
    pub face: &'a str,
    /// Matched `(old_proj, new_proj)` dot pairs belonging strictly to `face`.
    pub pairs: &'a [(Vec2, Vec2)],
    /// Current surface polygon corners in projector pixels (at least 3 corners).
    pub surface_corners: &'a [Vec2],
    /// Projector frame width in pixels.
    pub proj_w: u32,
    /// Projector frame height in pixels.
    pub proj_h: u32,
    /// Approximate projector pixels per camera pixel.
    pub proj_per_cam: f64,
    /// Live safety gate (Blackout / show running).
    pub gate: FitGate,
    /// Thresholds and sanity bounds.
    pub settings: SurfaceFitSettings,
}

/// Motion model selected for an accepted single-surface refit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FitModel {
    /// Full projective homography fitted across well-spread face dots.
    Homography,
    /// Robust median 2D shift used when a face has few or nearly collinear dots.
    Translation,
}

/// Verified move ready to apply to exactly one surface in one undo step.
#[derive(Debug, Clone, PartialEq)]
pub struct MovedSurfaceFit {
    /// The single face identifier permitted to move.
    pub face: String,
    /// Which motion model passed all checks.
    pub model: FitModel,
    /// Projective move (`old_proj -> new_proj`) for this surface only.
    pub transform: Homography,
    /// Maximum corner shift measured on the surface polygon, in projector pixels.
    pub shift_px: f64,
    /// Total finite dot pairs supplied for this face.
    pub matched_on_face: usize,
    /// Number of dot pairs agreeing with [`Self::transform`].
    pub inliers: usize,
    /// Pre-refit RMS error on the inliers, in projector pixels.
    pub rms_before_proj_px: f64,
    /// Post-refit RMS error on the inliers, in projector pixels.
    pub rms_after_proj_px: f64,
    /// Post-refit RMS error on the inliers, in camera pixels.
    pub rms_after_cam_px: f64,
    /// Plain-English single-step undo label naming the surface and shift.
    pub undo_label: String,
    /// Plain-English verdict text (never relies on colour alone).
    pub message: String,
    /// Always `false`: refitting reuses the two photos and lights nothing new.
    pub projector_lit: bool,
}

/// Outcome of a single-surface **Fit it again** attempt.
#[derive(Debug, Clone, PartialEq)]
pub enum MovedSurfaceVerdict {
    /// Safe move ready to apply to `fit.face` and no other surface.
    Fitted(Box<MovedSurfaceFit>),
    /// Evidence was too weak or contradictory: change nothing and say why.
    Unsure {
        /// Face name that was checked.
        face: String,
        /// Plain-English explanation shown beside the verdict.
        reason: String,
    },
    /// Blocked by Blackout or a running show: change nothing and say why.
    Refused {
        /// Face name that was requested.
        face: String,
        /// Plain-English refusal reason.
        reason: String,
    },
}

/// Plans a conservative refit for one moved surface from the two photos' dot matches.
///
/// Guarantees that no other surface is named, no extra pattern is projected, and any unsure or
/// gated case leaves everything unchanged.
#[must_use]
pub fn fit_moved_surface(req: &FaceSurfaceRefitRequest<'_>) -> MovedSurfaceVerdict {
    let face = req.face.trim();
    if let Some(reason) = gate_reason(req.gate) {
        return MovedSurfaceVerdict::Refused {
            face: face.to_string(),
            reason: reason.to_string(),
        };
    }
    if face.is_empty() {
        return unsure(
            "",
            "No single surface was named, so nothing changed.".to_string(),
        );
    }
    if req.proj_w == 0
        || req.proj_h == 0
        || !req.proj_per_cam.is_finite()
        || req.proj_per_cam <= 0.0
    {
        return unsure(
            face,
            format!("Could not read projector dimensions for {face}, so nothing changed."),
        );
    }
    if req.surface_corners.len() < 3 || req.surface_corners.iter().any(|c| !c.is_finite()) {
        return unsure(
            face,
            format!("The outline of {face} is incomplete, so nothing changed."),
        );
    }
    let clean: Vec<(Vec2, Vec2)> = req
        .pairs
        .iter()
        .copied()
        .filter(|(a, b)| a.is_finite() && b.is_finite())
        .collect();
    if clean.len() < req.settings.min_translation_spots {
        return unsure(
            face,
            format!(
                "Too few clear dots were read on {face} ({} found), so nothing changed. Scan again.",
                clean.len()
            ),
        );
    }

    if clean.len() >= req.settings.min_homography_spots {
        if let Some(fit) = try_homography_fit(face, &clean, req) {
            return MovedSurfaceVerdict::Fitted(Box::new(fit));
        }
    }
    match try_translation_fit(face, &clean, req) {
        Some(fit) => MovedSurfaceVerdict::Fitted(Box::new(fit)),
        None => unsure(
            face,
            format!(
                "The refit for {face} is unsure from these two photos, so nothing changed. Scan again."
            ),
        ),
    }
}

/// Applies `fit.transform` to `points` only when `target_face` matches `fit.face`.
///
/// Returns `None` if called for any other surface or if any mapped point is non-finite.
#[must_use]
pub fn apply_to_surface_points(
    fit: &MovedSurfaceFit,
    target_face: &str,
    points: &[Vec2],
) -> Option<Vec<Vec2>> {
    if target_face.trim() != fit.face {
        return None;
    }
    let mut out = Vec::with_capacity(points.len());
    for &pt in points {
        let mapped = fit.transform.map(pt)?;
        if !mapped.is_finite() {
            return None;
        }
        out.push(mapped);
    }
    Some(out)
}

fn try_homography_fit(
    face: &str,
    pairs: &[(Vec2, Vec2)],
    req: &FaceSurfaceRefitRequest<'_>,
) -> Option<MovedSurfaceFit> {
    let settings = req.settings;
    let ppc = req.proj_per_cam;
    let threshold = (settings.max_fit_rms_cam_px * ppc).max(3.0);
    let (h, mask) = homography::ransac(
        pairs,
        &RansacSettings {
            threshold,
            iterations: 300,
            seed: 7,
        },
    )?;
    let inliers = mask.iter().filter(|&&k| k).count();
    let share_ok = count_f64(inliers) >= settings.min_inlier_share * count_f64(pairs.len());
    if inliers < settings.min_homography_spots || !share_ok {
        return None;
    }
    let max_r = req.proj_w.max(req.proj_h);
    if !is_sane_homography(&h, req.proj_w, req.proj_h, max_r) {
        return None;
    }
    let shift_px = plausible_surface_move(&h, req.surface_corners, max_r, &settings)?;
    build_verified_fit(face, FitModel::Homography, h, pairs, &mask, shift_px, req)
}

fn try_translation_fit(
    face: &str,
    pairs: &[(Vec2, Vec2)],
    req: &FaceSurfaceRefitRequest<'_>,
) -> Option<MovedSurfaceFit> {
    let settings = req.settings;
    let ppc = req.proj_per_cam;
    let mut dxs: Vec<f64> = pairs.iter().map(|(a, b)| b.x - a.x).collect();
    let mut dys: Vec<f64> = pairs.iter().map(|(a, b)| b.y - a.y).collect();
    let tx = median(&mut dxs)?;
    let ty = median(&mut dys)?;
    let h = Homography::from_matrix(Mat3([1.0, 0.0, tx, 0.0, 1.0, ty, 0.0, 0.0, 1.0])).ok()?;
    let tol = (settings.max_fit_rms_cam_px * ppc).max(3.0);
    let mask: Vec<bool> = pairs
        .iter()
        .map(|&(a, b)| Vec2::new(a.x + tx, a.y + ty).distance(b) <= tol)
        .collect();
    let inliers = mask.iter().filter(|&&k| k).count();
    let share_ok = count_f64(inliers) >= settings.min_inlier_share * count_f64(pairs.len());
    if inliers < settings.min_translation_spots || !share_ok {
        return None;
    }
    let max_r = req.proj_w.max(req.proj_h);
    let shift_px = plausible_surface_move(&h, req.surface_corners, max_r, &settings)?;
    build_verified_fit(face, FitModel::Translation, h, pairs, &mask, shift_px, req)
}

fn build_verified_fit(
    face: &str,
    model: FitModel,
    transform: Homography,
    pairs: &[(Vec2, Vec2)],
    mask: &[bool],
    shift_px: f64,
    req: &FaceSurfaceRefitRequest<'_>,
) -> Option<MovedSurfaceFit> {
    let settings = req.settings;
    let ppc = req.proj_per_cam;
    let tol = settings.still_cam_px * ppc;
    let inliers = mask.iter().filter(|&&k| k).count();
    let rms_after = rms_for_mask(pairs, mask, &transform)?;
    let rms_before = rms_for_mask(pairs, mask, &Homography::identity())?;
    let rms_cam = rms_after / ppc;
    if shift_px < tol
        || rms_cam > settings.max_fit_rms_cam_px
        || rms_after >= rms_before * settings.min_improvement_ratio
    {
        return None;
    }
    let rounded = format!("{shift_px:.0}");
    let model_word = match model {
        FitModel::Homography => "perspective",
        FitModel::Translation => "shift",
    };
    let undo_label = format!("Fit {face} again ({rounded} px {model_word})");
    let message = format!(
        "Fitted {face} again from the same two photos ({rounded} px move, {inliers} of {} dots agreed). Nothing else moved.",
        pairs.len()
    );
    Some(MovedSurfaceFit {
        face: face.to_string(),
        model,
        transform,
        shift_px,
        matched_on_face: pairs.len(),
        inliers,
        rms_before_proj_px: rms_before,
        rms_after_proj_px: rms_after,
        rms_after_cam_px: rms_cam,
        undo_label,
        message,
        projector_lit: false,
    })
}

fn plausible_surface_move(
    h: &Homography,
    corners: &[Vec2],
    max_proj_dim: u32,
    settings: &SurfaceFitSettings,
) -> Option<f64> {
    let mut mapped = Vec::with_capacity(corners.len());
    let mut max_shift = 0.0f64;
    for &c in corners {
        let m = h.map(c)?;
        if !m.is_finite() {
            return None;
        }
        max_shift = max_shift.max(c.distance(m));
        mapped.push(m);
    }
    let max_allowed = settings.max_shift_fraction * f64::from(max_proj_dim);
    if max_shift > max_allowed {
        return None;
    }
    let area_before = signed_area(corners);
    let area_after = signed_area(&mapped);
    if area_before.abs() <= 1e-6 || area_before * area_after <= 0.0 {
        return None;
    }
    let area_ratio = area_after.abs() / area_before.abs();
    if area_ratio < settings.min_area_ratio || area_ratio > settings.max_area_ratio {
        return None;
    }
    for i in 0..corners.len() {
        let j = (i + 1) % corners.len();
        let side_before = corners[i].distance(corners[j]);
        if side_before <= 1e-6 {
            return None;
        }
        let side_ratio = mapped[i].distance(mapped[j]) / side_before;
        if side_ratio < settings.min_side_ratio || side_ratio > settings.max_side_ratio {
            return None;
        }
    }
    Some(max_shift)
}

fn signed_area(poly: &[Vec2]) -> f64 {
    let mut sum = 0.0f64;
    for i in 0..poly.len() {
        let j = (i + 1) % poly.len();
        sum += poly[i].cross(poly[j]);
    }
    0.5 * sum
}

fn rms_for_mask(pairs: &[(Vec2, Vec2)], mask: &[bool], h: &Homography) -> Option<f64> {
    let mut sum_sq = 0.0f64;
    let mut count = 0usize;
    for (&(old_p, new_p), &keep) in pairs.iter().zip(mask) {
        if !keep {
            continue;
        }
        let mapped = h.map(old_p)?;
        if !mapped.is_finite() {
            return None;
        }
        let d = mapped.distance(new_p);
        sum_sq += d * d;
        count += 1;
    }
    if count == 0 {
        None
    } else {
        Some((sum_sq / count_f64(count)).sqrt())
    }
}

fn median(values: &mut [f64]) -> Option<f64> {
    if values.is_empty() || values.iter().any(|v| !v.is_finite()) {
        return None;
    }
    values.sort_by(f64::total_cmp);
    let mid = values.len() / 2;
    if values.len() % 2 == 1 {
        Some(values[mid])
    } else {
        Some(0.5 * (values[mid - 1] + values[mid]))
    }
}

fn unsure(face: &str, reason: String) -> MovedSurfaceVerdict {
    MovedSurfaceVerdict::Unsure {
        face: face.to_string(),
        reason,
    }
}

fn count_f64(n: usize) -> f64 {
    u32::try_from(n).map_or(f64::from(u32::MAX), f64::from)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::realign::RealignResult;

    fn rect_corners() -> [Vec2; 4] {
        [
            Vec2::new(400.0, 220.0),
            Vec2::new(660.0, 220.0),
            Vec2::new(660.0, 520.0),
            Vec2::new(400.0, 520.0),
        ]
    }

    fn base_result(subject: MovedSubject) -> RealignResult {
        RealignResult {
            subject,
            camera_move: Homography::identity(),
            projector_move: Homography::identity(),
            camera_score: 0.9,
            camera_shift_px: 0.2,
            projector_shift_px: 0.0,
            matched_spots: 12,
            total_spots: 12,
            inliers: 8,
            rms_proj_px: 0.5,
            rms_cam_px: 0.4,
            rms_before_proj_px: 0.5,
        }
    }

    #[test]
    fn single_moved_face_only_triggers_for_one_named_object() {
        let one = RealignVerdict::ObjectMoved(base_result(MovedSubject::Object {
            faces: vec!["Cabinet".into()],
        }));
        assert_eq!(single_moved_face(&one), Some("Cabinet"));

        let two = RealignVerdict::ObjectMoved(base_result(MovedSubject::Object {
            faces: vec!["Cabinet".into(), "Shelf".into()],
        }));
        assert_eq!(single_moved_face(&two), None);

        let blank = RealignVerdict::ObjectMoved(base_result(MovedSubject::Object {
            faces: vec!["   ".into()],
        }));
        assert_eq!(single_moved_face(&blank), None);

        let unchanged = RealignVerdict::Unchanged(base_result(MovedSubject::None));
        assert_eq!(single_moved_face(&unchanged), None);
    }

    #[test]
    fn moved_cabinet_homography_refits_only_that_surface() {
        let corners = rect_corners();
        let dst_corners = [
            Vec2::new(422.0, 228.0),
            Vec2::new(690.0, 234.0),
            Vec2::new(684.0, 536.0),
            Vec2::new(416.0, 526.0),
        ];
        let truth = Homography::from_points(corners, dst_corners)
            .unwrap_or_else(|e| panic!("valid homography: {e:?}"));
        let src_pts = [
            Vec2::new(420.0, 250.0),
            Vec2::new(630.0, 250.0),
            Vec2::new(635.0, 495.0),
            Vec2::new(425.0, 490.0),
            Vec2::new(530.0, 365.0),
        ];
        let pairs: Vec<(Vec2, Vec2)> = src_pts
            .iter()
            .map(|&p| (p, truth.map(p).unwrap_or(p)))
            .collect();
        let req = FaceSurfaceRefitRequest {
            face: "Cabinet",
            pairs: &pairs,
            surface_corners: &corners,
            proj_w: 1280,
            proj_h: 720,
            proj_per_cam: 1.5,
            gate: FitGate::open(),
            settings: SurfaceFitSettings::default(),
        };
        let MovedSurfaceVerdict::Fitted(fit) = fit_moved_surface(&req) else {
            panic!("expected fitted verdict");
        };
        assert_eq!(fit.face, "Cabinet");
        assert_eq!(fit.model, FitModel::Homography);
        assert!(!fit.projector_lit);
        assert!(fit.undo_label.contains("Cabinet"));
        assert!(fit.message.contains("Nothing else moved."));
        assert!(!fit.message.contains('\u{2014}'));
        assert!(apply_to_surface_points(&fit, "Wall", &corners).is_none());
        let moved = apply_to_surface_points(&fit, "Cabinet", &corners)
            .unwrap_or_else(|| panic!("expected moved corners"));
        for (got, want) in moved.iter().zip(dst_corners) {
            assert!(got.distance(want) < 0.25, "got {got:?} vs {want:?}");
        }
    }

    #[test]
    fn narrow_face_translation_fallback_moves_only_named_face() {
        let corners = rect_corners();
        let shift = Vec2::new(18.0, -10.0);
        let pairs = vec![
            (
                Vec2::new(440.0, 260.0),
                Vec2::new(440.0 + shift.x, 260.0 + shift.y),
            ),
            (
                Vec2::new(520.0, 340.0),
                Vec2::new(520.0 + shift.x, 340.0 + shift.y),
            ),
            (
                Vec2::new(600.0, 420.0),
                Vec2::new(600.0 + shift.x, 420.0 + shift.y),
            ),
        ];
        let req = FaceSurfaceRefitRequest {
            face: "Door",
            pairs: &pairs,
            surface_corners: &corners,
            proj_w: 1280,
            proj_h: 720,
            proj_per_cam: 1.5,
            gate: FitGate::open(),
            settings: SurfaceFitSettings::default(),
        };
        let MovedSurfaceVerdict::Fitted(fit) = fit_moved_surface(&req) else {
            panic!("expected translation fallback fit");
        };
        assert_eq!(fit.model, FitModel::Translation);
        assert_eq!(fit.inliers, 3);
        let moved = apply_to_surface_points(&fit, "Door", &[corners[0]])
            .unwrap_or_else(|| panic!("expected moved point"));
        assert!(moved[0].distance(corners[0] + shift) < 0.1);
    }

    #[test]
    fn unsure_split_dots_too_few_dots_or_excess_shift_change_nothing() {
        let corners = rect_corners();
        let too_few = vec![
            (Vec2::new(440.0, 260.0), Vec2::new(458.0, 260.0)),
            (Vec2::new(600.0, 420.0), Vec2::new(618.0, 420.0)),
        ];
        let req_few = FaceSurfaceRefitRequest {
            face: "Cabinet",
            pairs: &too_few,
            surface_corners: &corners,
            proj_w: 1280,
            proj_h: 720,
            proj_per_cam: 1.5,
            gate: FitGate::open(),
            settings: SurfaceFitSettings::default(),
        };
        assert!(matches!(
            fit_moved_surface(&req_few),
            MovedSurfaceVerdict::Unsure { .. }
        ));

        // Half left, half right: contradictory evidence must leave everything unchanged.
        let split = vec![
            (Vec2::new(430.0, 260.0), Vec2::new(395.0, 260.0)),
            (Vec2::new(440.0, 480.0), Vec2::new(405.0, 480.0)),
            (Vec2::new(620.0, 260.0), Vec2::new(665.0, 260.0)),
            (Vec2::new(630.0, 480.0), Vec2::new(675.0, 480.0)),
        ];
        let req_split = FaceSurfaceRefitRequest {
            pairs: &split,
            ..req_few
        };
        assert!(matches!(
            fit_moved_surface(&req_split),
            MovedSurfaceVerdict::Unsure { .. }
        ));

        // Implausibly large jump (500 px > 25% of 1280 px).
        let huge = vec![
            (Vec2::new(430.0, 260.0), Vec2::new(930.0, 260.0)),
            (Vec2::new(620.0, 260.0), Vec2::new(1120.0, 260.0)),
            (Vec2::new(620.0, 480.0), Vec2::new(1120.0, 480.0)),
        ];
        let req_huge = FaceSurfaceRefitRequest {
            pairs: &huge,
            ..req_few
        };
        assert!(matches!(
            fit_moved_surface(&req_huge),
            MovedSurfaceVerdict::Unsure { .. }
        ));
    }

    #[test]
    fn gate_refuses_blackout_and_running_show() {
        let corners = rect_corners();
        let pairs = vec![
            (Vec2::new(440.0, 260.0), Vec2::new(460.0, 260.0)),
            (Vec2::new(520.0, 340.0), Vec2::new(540.0, 340.0)),
            (Vec2::new(600.0, 420.0), Vec2::new(620.0, 420.0)),
        ];
        let blackout = FaceSurfaceRefitRequest {
            face: "Cabinet",
            pairs: &pairs,
            surface_corners: &corners,
            proj_w: 1280,
            proj_h: 720,
            proj_per_cam: 1.5,
            gate: FitGate {
                blackout: true,
                show_running: false,
            },
            settings: SurfaceFitSettings::default(),
        };
        assert_eq!(
            fit_moved_surface(&blackout),
            MovedSurfaceVerdict::Refused {
                face: "Cabinet".into(),
                reason: REFUSED_BLACKOUT.into(),
            }
        );

        let running = FaceSurfaceRefitRequest {
            gate: FitGate {
                blackout: false,
                show_running: true,
            },
            ..blackout
        };
        assert_eq!(
            fit_moved_surface(&running),
            MovedSurfaceVerdict::Refused {
                face: "Cabinet".into(),
                reason: REFUSED_SHOW_RUNNING.into(),
            }
        );
    }
}
