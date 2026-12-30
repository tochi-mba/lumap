//! Single-scan depth and confidence estimation with honest uncertainty bounds built directly on
//! [`crate::calib::trust`], [`crate::calib::upgrade`], and [`crate::planes::fit`] (zero
//! duplication).
//!
//! Uses the exact un-pinholed equation from `depth-from-one-scan`:
//! - Depth along the camera ray `r = (x, y, 1)`: `Z = 1 / (scale * (q_face - q_inf) . r)`
//! - 3D surface normal direction: `K (q_face - q_inf)` with `K = diag(f, f, 1)`
//! - Propagated 1-sigma depth uncertainty from both `q_face` and `q_inf` variance.
//!
//! Refuses negative/behind-camera depths and returns plain-English warnings whenever
//! [`Trust::knows`] does not authorize depth or median relative uncertainty exceeds
//! [`MAX_TRUSTED_REL_SIGMA`].

use crate::calib::trust::{Knows, Trust};
use crate::calib::upgrade::{UpgradedRoom, PARALLEL_FACES_REASON};
use crate::planes::fit::PlaneFitResult;

/// Maximum median relative depth uncertainty (`sigma_z / z`) before flagging depth unsure.
pub const MAX_TRUSTED_REL_SIGMA: f64 = 0.25;
/// Smallest positive denominator `scale * (q_face - q_inf) . r` accepted as in front of camera.
pub const MIN_POSITIVE_DEPTH_DENOM: f64 = 1e-4;
/// Minimum confidence reported when a reading is finite and positive yet very uncertain.
pub const CONFIDENCE_FLOOR: f64 = 0.05;

/// One estimated depth point with propagated uncertainty and 3D camera-frame coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DepthEstimate {
    /// Positive depth along the camera's forward axis (up to one global room scale).
    pub z: f64,
    /// Propagated 1-sigma depth uncertainty (same units as `z`).
    pub sigma_z: f64,
    /// Relative uncertainty `sigma_z / z`.
    pub rel_sigma: f64,
    /// Honest confidence score in `[0.0, 1.0]`.
    pub confidence: f64,
    /// Reconstructed 3D point `[ray_x * z, ray_y * z, z]` in camera coordinates.
    pub point_3d: [f64; 3],
}

/// Depth and angle summary for one fitted planar face.
#[derive(Debug, Clone, PartialEq)]
pub struct FaceDepthSummary {
    /// Face identifier.
    pub face_id: String,
    /// Unit 3D surface normal in camera coordinates (`K (q_face - q_inf)` normalized).
    pub normal: [f64; 3],
    /// Mean positive depth across sampled rays on this face.
    pub mean_depth: f64,
    /// Mean propagated 1-sigma depth uncertainty across sampled rays.
    pub sigma_depth: f64,
    /// Acute angle to a reference wall normal in degrees, when provided.
    pub angle_to_wall_deg: Option<f64>,
    /// True when the face has positive depth and median relative uncertainty within tolerance.
    pub trusted: bool,
}

/// Single-scan depth map holding per-sample estimates, trust status, and plain-English warnings.
#[derive(Debug, Clone, PartialEq)]
pub struct SingleScanDepthMap {
    /// Image width in camera pixels.
    pub width: u32,
    /// Image height in camera pixels.
    pub height: u32,
    /// What the scan itself can prove ([`Trust::knows`]).
    pub knows: Knows,
    /// Global sign scale (`+1.0` or `-1.0`) keeping valid depths positive.
    pub scale: f64,
    /// Row-major depth estimates (`width * height`; `None` where unread or refused).
    pub depths: Vec<Option<DepthEstimate>>,
    /// Median valid depth, when any samples resolved.
    pub median_depth: Option<f64>,
    /// Median relative depth uncertainty, when any samples resolved.
    pub median_rel_sigma: Option<f64>,
    /// Plain-English warning when depth cannot be trusted.
    pub warning: Option<&'static str>,
}

impl SingleScanDepthMap {
    /// True when the scan authorized depth and uncertainty stayed within tolerance.
    #[must_use]
    pub const fn trusted(&self) -> bool {
        self.knows.depth() && self.warning.is_none()
    }

    /// Returns the depth estimate at camera pixel `(x, y)`, if available.
    #[must_use]
    pub fn at(&self, x: u32, y: u32) -> Option<&DepthEstimate> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let idx = (y as usize).saturating_mul(self.width as usize) + x as usize;
        self.depths.get(idx).and_then(Option::as_ref)
    }
}

/// Computes positive depth and propagated 1-sigma uncertainty for one camera ray `r` and relief
/// plane `q_face` relative to the plane at infinity `q_inf`.
#[must_use]
pub fn depth_from_ray_and_planes(
    ray: [f64; 3],
    q_face: [f64; 3],
    q_inf: [f64; 3],
    sigma_q_face: f64,
    sigma_q_inf: f64,
    scale: f64,
) -> Option<DepthEstimate> {
    if !(scale.is_finite()
        && scale.abs() > 1e-9
        && ray.iter().all(|v| v.is_finite())
        && q_face.iter().all(|v| v.is_finite())
        && q_inf.iter().all(|v| v.is_finite())
        && sigma_q_face.is_finite()
        && sigma_q_inf.is_finite())
    {
        return None;
    }
    let dq = [
        q_face[0] - q_inf[0],
        q_face[1] - q_inf[1],
        q_face[2] - q_inf[2],
    ];
    let denom = scale * (dq[0] * ray[0] + dq[1] * ray[1] + dq[2] * ray[2]);
    if !denom.is_finite() || denom <= MIN_POSITIVE_DEPTH_DENOM {
        return None;
    }
    let z = 1.0 / denom;
    let ray_norm = (ray[0] * ray[0] + ray[1] * ray[1] + ray[2] * ray[2]).sqrt();
    let sigma_dq = sigma_q_face.max(0.0).hypot(sigma_q_inf.max(0.0));
    let sigma_denom = scale.abs() * ray_norm * sigma_dq;
    let sigma_z = (sigma_denom / (denom * denom)).max(0.0);
    let rel_sigma = sigma_z / z;
    let confidence = (1.0 / (1.0 + 4.0 * rel_sigma)).clamp(CONFIDENCE_FLOOR, 1.0);
    let point_3d = [ray[0] * z, ray[1] * z, z];
    if !point_3d.iter().all(|v| v.is_finite()) {
        return None;
    }
    Some(DepthEstimate {
        z,
        sigma_z,
        rel_sigma,
        confidence,
        point_3d,
    })
}

/// Computes the unit 3D surface normal `K (q_face - q_inf) * scale` for `K = diag(f, f, 1)`.
#[must_use]
pub fn face_normal_3d(
    q_face: [f64; 3],
    q_inf: [f64; 3],
    focal_px: f64,
    scale: f64,
) -> Option<[f64; 3]> {
    if !(focal_px.is_finite() && focal_px > 1e-6 && scale.is_finite() && scale.abs() > 1e-9) {
        return None;
    }
    let v = [
        (q_face[0] - q_inf[0]) * focal_px * scale,
        (q_face[1] - q_inf[1]) * focal_px * scale,
        (q_face[2] - q_inf[2]) * scale,
    ];
    let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if !len.is_finite() || len < 1e-12 {
        return None;
    }
    Some([v[0] / len, v[1] / len, v[2] / len])
}

/// Returns the acute angle between two unit 3D normals, in degrees (`0.0..=90.0`).
#[must_use]
pub fn angle_between_normals_deg(n1: [f64; 3], n2: [f64; 3]) -> f64 {
    let dot = (n1[0] * n2[0] + n1[1] * n2[1] + n1[2] * n2[2])
        .abs()
        .clamp(0.0, 1.0);
    dot.acos().to_degrees()
}

/// Summarizes depth, uncertainty, and wall angle for one fitted [`PlaneFitResult`] inside an
/// [`UpgradedRoom`].
#[must_use]
pub fn summarize_face_depth(
    face_id: &str,
    fit: &PlaneFitResult,
    room: &UpgradedRoom,
    sample_rays: &[[f64; 3]],
    sigma_q_inf: f64,
    wall_normal: Option<[f64; 3]>,
) -> Option<FaceDepthSummary> {
    let q_face = [fit.plane.a, fit.plane.b, fit.plane.c];
    let normal = face_normal_3d(q_face, room.infinity, room.camera.focal, room.scale)?;
    let mut depths = Vec::new();
    let mut sigmas = Vec::new();
    let mut rels = Vec::new();
    for &ray in sample_rays {
        let sig_face = fit.sigma_at(ray[0], ray[1]);
        if let Some(est) = depth_from_ray_and_planes(
            ray,
            q_face,
            room.infinity,
            sig_face,
            sigma_q_inf,
            room.scale,
        ) {
            depths.push(est.z);
            sigmas.push(est.sigma_z);
            rels.push(est.rel_sigma);
        }
    }
    if depths.is_empty() {
        return None;
    }
    let n = depths.len() as f64;
    let mean_depth = depths.iter().sum::<f64>() / n;
    let sigma_depth = sigmas.iter().sum::<f64>() / n;
    let med_rel = median_of(&mut rels).unwrap_or(1.0);
    let angle_to_wall_deg = wall_normal.map(|wn| angle_between_normals_deg(normal, wn));
    let trusted = fit.doubt.is_none() && med_rel <= MAX_TRUSTED_REL_SIGMA;
    Some(FaceDepthSummary {
        face_id: face_id.into(),
        normal,
        mean_depth,
        sigma_depth,
        angle_to_wall_deg,
        trusted,
    })
}

/// Assembles a [`SingleScanDepthMap`] from sampled `(pixel_xy, ray, q_face, sigma_q_face)` tuples.
///
/// Refuses depth cleanly when `!trust.knows.depth()` or `room` is `None`.
#[must_use]
pub fn estimate_depth_map(
    width: u32,
    height: u32,
    trust: &Trust,
    room: Option<&UpgradedRoom>,
    plane_samples: &[([u32; 2], [f64; 3], [f64; 3], f64)],
    sigma_q_inf: f64,
) -> SingleScanDepthMap {
    let n = (width as usize).saturating_mul(height as usize);
    let mut depths = vec![None; n];
    let Some(upgraded) = room.filter(|_| trust.knows.depth()) else {
        let warning = if matches!(trust.knows, Knows::OneFlatWall | Knows::FacesOnly) {
            PARALLEL_FACES_REASON
        } else {
            trust.knows.says()
        };
        return SingleScanDepthMap {
            width,
            height,
            knows: trust.knows,
            scale: 1.0,
            depths,
            median_depth: None,
            median_rel_sigma: None,
            warning: Some(warning),
        };
    };
    let mut valid_z = Vec::new();
    let mut valid_rel = Vec::new();
    for &([x, y], ray, q_face, sigma_q_face) in plane_samples {
        if x >= width || y >= height {
            continue;
        }
        let Some(est) = depth_from_ray_and_planes(
            ray,
            q_face,
            upgraded.infinity,
            sigma_q_face,
            sigma_q_inf,
            upgraded.scale,
        ) else {
            continue;
        };
        valid_z.push(est.z);
        valid_rel.push(est.rel_sigma);
        let idx = (y as usize) * (width as usize) + x as usize;
        depths[idx] = Some(est);
    }
    let median_depth = median_of(&mut valid_z);
    let median_rel_sigma = median_of(&mut valid_rel);
    let warning = if median_depth.is_none() {
        Some(trust.knows.says())
    } else if median_rel_sigma.is_some_and(|r| r > MAX_TRUSTED_REL_SIGMA) {
        Some(PARALLEL_FACES_REASON)
    } else {
        None
    };
    SingleScanDepthMap {
        width,
        height,
        knows: trust.knows,
        scale: upgraded.scale,
        depths,
        median_depth,
        median_rel_sigma,
        warning,
    }
}

fn median_of(vals: &mut [f64]) -> Option<f64> {
    if vals.is_empty() {
        return None;
    }
    vals.sort_by(f64::total_cmp);
    Some(vals[vals.len() / 2])
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::calib::directions::CameraIntrinsics;
    use crate::calib::trust::Tested;
    use crate::planes::fit::Plane3;

    fn test_room(q_inf: [f64; 3], focal: f64) -> UpgradedRoom {
        UpgradedRoom {
            projector_matrix: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
            epipole: [0.0, 0.0, 1.0],
            infinity: q_inf,
            scale: 1.0,
            camera: CameraIntrinsics {
                focal,
                cx: 320.0,
                cy: 180.0,
            },
        }
    }

    #[test]
    fn orthogonal_wall_and_door_recover_90_deg_and_positive_depth() {
        let q_inf = [0.0, 0.0, 0.0];
        let focal = 500.0;
        // Wall normal along +Z: q_wall - q_inf = (0, 0, 0.5) -> Z = 2.0 at center ray (0, 0, 1).
        let q_wall = [0.0, 0.0, 0.5];
        // Side face normal along +X: q_side - q_inf = (0.002, 0, 0.0) -> K*dq = (1.0, 0, 0).
        let q_side = [0.002, 0.0, 0.0];
        let est =
            depth_from_ray_and_planes([0.0, 0.0, 1.0], q_wall, q_inf, 0.02, 0.01, 1.0).unwrap();
        assert!((est.z - 2.0).abs() < 1e-9);
        assert!(est.sigma_z > 0.0);
        assert!(est.confidence > 0.5);
        assert!((est.point_3d[2] - 2.0).abs() < 1e-9);

        let n_wall = face_normal_3d(q_wall, q_inf, focal, 1.0).unwrap();
        let n_side = face_normal_3d(q_side, q_inf, focal, 1.0).unwrap();
        let angle = angle_between_normals_deg(n_wall, n_side);
        assert!(
            (angle - 90.0).abs() < 0.1,
            "expected ~90 deg, got {angle:.3}"
        );
    }

    #[test]
    fn behind_camera_and_zero_denom_return_none() {
        let q_inf = [0.0, 0.0, 1.0];
        assert!(depth_from_ray_and_planes(
            [0.0, 0.0, 1.0],
            [0.0, 0.0, 0.5],
            q_inf,
            0.01,
            0.01,
            1.0
        )
        .is_none());
        assert!(
            depth_from_ray_and_planes([0.0, 0.0, 1.0], q_inf, q_inf, 0.01, 0.01, 1.0).is_none()
        );
        assert!(face_normal_3d(q_inf, q_inf, 500.0, 1.0).is_none());
    }

    #[test]
    fn face_summary_and_untrusted_map_emit_plain_warnings() {
        let room = test_room([0.0, 0.0, 0.0], 500.0);
        let fit = PlaneFitResult {
            plane: Plane3::new(0.0, 0.0, 0.5),
            cov: [[0.0001, 0.0, 0.0], [0.0, 0.0001, 0.0], [0.0, 0.0, 0.0004]],
            inliers: 12,
            rms_residual: 0.02,
            condition_number: 2.0,
            doubt: None,
            parent_dropped: false,
        };
        let summary = summarize_face_depth(
            "wall",
            &fit,
            &room,
            &[[0.0, 0.0, 1.0], [0.1, 0.0, 1.0]],
            0.01,
            Some([0.0, 0.0, 1.0]),
        )
        .unwrap();
        assert!(summary.trusted);
        assert!((summary.mean_depth - 2.0).abs() < 1e-6);
        assert!(summary.angle_to_wall_deg.unwrap() < 0.1);

        let flat_trust = Trust {
            knows: Knows::OneFlatWall,
            infinity: None,
            tested: Tested::default(),
        };
        let refused = estimate_depth_map(16, 12, &flat_trust, Some(&room), &[], 0.01);
        assert!(!refused.trusted());
        assert_eq!(refused.warning, Some(PARALLEL_FACES_REASON));

        let full_trust = Trust {
            knows: Knows::Full,
            infinity: Some([0.0, 0.0, 0.0]),
            tested: Tested::default(),
        };
        let ok_map = estimate_depth_map(
            16,
            12,
            &full_trust,
            Some(&room),
            &[([4, 3], [0.0, 0.0, 1.0], [0.0, 0.0, 0.5], 0.01)],
            0.01,
        );
        assert!(ok_map.trusted());
        assert!((ok_map.at(4, 3).unwrap().z - 2.0).abs() < 1e-9);
    }
}
