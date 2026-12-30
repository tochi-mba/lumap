//! Projective upgrade from one scan's two-view rule and [`super::trust::Trust`] to a full
//! un-pinholed 3x3 projector matrix `M = S K_cam + e q_inf^T`.
//!
//! Storing the full 3x3 matrix avoids assuming a square-pixel, zero-skew, centered projector lens
//! (real projectors often squash aspect ratio, lean by a few degrees, or shift their vertical
//! axis off center).

use super::directions::CameraIntrinsics;
use super::trust::Trust;
use crate::depth::{dot3, len3, norm3, sub3};
use crate::homography::{mul3v, TwoViewRule};
use lumap_core::geom::Vec2;

/// Plain-English short heading when a single scan cannot prove depth reliably.
pub const DEPTH_NOT_SURE: &str = "Depth not sure";
/// Plain-English explanation and next step for nearly parallel faces.
pub const PARALLEL_FACES_REASON: &str =
    "The two walls are nearly side by side, so depth cannot be told. Include a corner of the \
     room in the picture and scan again.";
/// Minimum angle (degrees) between at least two faces before accepting a depth upgrade.
const MIN_FACE_ANGLE_DEG: f64 = 5.0;

/// Why a single-scan depth upgrade could not be trusted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpgradeError {
    /// Equations could not prove depth (for example nearly parallel walls or >3-sigma residual).
    DepthNotSure(&'static str),
    /// Camera intrinsics were non-finite or degenerate.
    BadIntrinsics,
}

impl UpgradeError {
    /// Plain-English sentence describing why depth was refused.
    #[must_use]
    pub const fn reason(self) -> &'static str {
        match self {
            Self::DepthNotSure(msg) => msg,
            Self::BadIntrinsics => "Camera lens values were invalid. Scan again.",
        }
    }
}

/// Expert-only approximate breakdown of a 3x3 projector matrix (never used for rendering).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ProjectorShape {
    /// Horizontal focal scale (pixels).
    pub focal_x: f64,
    /// Vertical focal scale (pixels).
    pub focal_y: f64,
    /// Aspect ratio `focal_y / focal_x` (1.0 for square pixels, ~0.90 on squashed rigs).
    pub squash: f64,
    /// Horizontal-vertical lean (degrees from 90).
    pub lean_deg: f64,
    /// Optical axis Y coordinate divided by half the image height (1.0 = centered).
    pub axis_y_share: f64,
}

/// Upgraded single-scan room geometry storing the un-pinholed 3x3 projector matrix.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UpgradedRoom {
    /// Row-major 3x3 projector matrix `M = S K_cam + e q_inf^T` mapping camera rays to projector px.
    pub projector_matrix: [f64; 9],
    /// Camera center in homogeneous projector coordinates (`e`).
    pub epipole: [f64; 3],
    /// Plane at infinity vector (`q_inf`) in camera-ray coordinates.
    pub infinity: [f64; 3],
    /// Global sign scale (`+1.0` or `-1.0`) making depths positive in front of the camera.
    pub scale: f64,
    /// Camera intrinsics corresponding to `M`.
    pub camera: CameraIntrinsics,
}

impl UpgradedRoom {
    /// Projects a 3D point `p_cam` (in camera frame) into projector pixels via `M * p + (e / scale)`.
    #[must_use]
    pub fn project_point(&self, p_cam: [f64; 3]) -> Option<Vec2> {
        let mp = mul3v(&self.projector_matrix, p_cam);
        let inv_s = 1.0 / self.scale;
        let h = [
            mp[0] + self.epipole[0] * inv_s,
            mp[1] + self.epipole[1] * inv_s,
            mp[2] + self.epipole[2] * inv_s,
        ];
        if !h[2].is_finite() || h[2].abs() < 1e-12 {
            return None;
        }
        let p = Vec2::new(h[0] / h[2], h[1] / h[2]);
        p.is_finite().then_some(p)
    }

    /// Distance `Z` along camera `ray` to the plane with relief vector `q_face`.
    #[must_use]
    pub fn depth_along_ray(&self, ray: [f64; 3], q_face: [f64; 3]) -> Option<f64> {
        let normal = sub3(q_face, self.infinity);
        let denom = self.scale * dot3(normal, ray);
        if !denom.is_finite() || denom <= 1e-12 {
            return None;
        }
        Some(1.0 / denom)
    }

    /// Angle (degrees in `0..=90`) between two faces from their relief vectors `q_a`, `q_b`.
    #[must_use]
    pub fn angle_between_faces_deg(&self, q_a: [f64; 3], q_b: [f64; 3]) -> Option<f64> {
        let na = sub3(q_a, self.infinity);
        let nb = sub3(q_b, self.infinity);
        if len3(na) < 1e-12 || len3(nb) < 1e-12 {
            return None;
        }
        let cos_a = dot3(norm3(na), norm3(nb)).abs().clamp(0.0, 1.0);
        Some(cos_a.acos().to_degrees())
    }

    /// Approximate decomposition of `projector_matrix` for expert diagnostics only.
    #[must_use]
    pub fn split_projector_approx(&self, proj_w: u32, proj_h: u32) -> Option<ProjectorShape> {
        let m = &self.projector_matrix;
        let r0 = [m[0], m[1], m[2]];
        let r1 = [m[3], m[4], m[5]];
        let r2 = [m[6], m[7], m[8]];
        let n2 = dot3(r2, r2);
        if !n2.is_finite() || n2 < 1e-18 {
            return None;
        }
        let cx = dot3(r0, r2) / n2;
        let cy = dot3(r1, r2) / n2;
        let a0 = [r0[0] - cx * r2[0], r0[1] - cx * r2[1], r0[2] - cx * r2[2]];
        let a1 = [r1[0] - cy * r2[0], r1[1] - cy * r2[1], r1[2] - cy * r2[2]];
        let scale_z = n2.sqrt();
        let fx = len3(a0) / scale_z;
        let fy = len3(a1) / scale_z;
        if fx < 1e-9 || fy < 1e-9 {
            return None;
        }
        let cos_lean = (dot3(a0, a1) / (len3(a0) * len3(a1))).clamp(-1.0, 1.0);
        let lean_deg = (90.0 - cos_lean.acos().to_degrees()).abs();
        let half_h = (f64::from(proj_h.max(1)) * 0.5).max(1.0);
        let _ = proj_w;
        Some(ProjectorShape {
            focal_x: fx,
            focal_y: fy,
            squash: fy / fx,
            lean_deg,
            axis_y_share: cy / half_h,
        })
    }
}

/// Upgrades a validated single-scan [`Trust`] result and [`TwoViewRule`] into an [`UpgradedRoom`].
///
/// # Errors
///
/// Returns [`UpgradeError::BadIntrinsics`] for invalid camera focal values, or
/// [`UpgradeError::DepthNotSure`] when depth is unchecked or faces are nearly parallel.
pub fn upgrade_from_trust(
    rule: &TwoViewRule,
    camera: CameraIntrinsics,
    trust: &Trust,
    face_qs: &[[f64; 3]],
    sample_ray: [f64; 3],
) -> Result<UpgradedRoom, UpgradeError> {
    if !camera.focal.is_finite() || camera.focal <= 1.0 {
        return Err(UpgradeError::BadIntrinsics);
    }
    let Some(q_inf) = trust.infinity.filter(|_| trust.knows.depth()) else {
        return Err(UpgradeError::DepthNotSure(PARALLEL_FACES_REASON));
    };
    if face_qs.len() < 2 {
        return Err(UpgradeError::DepthNotSure(PARALLEL_FACES_REASON));
    }
    let mut best_angle = 0.0_f64;
    for i in 0..face_qs.len() {
        let ni = sub3(face_qs[i], q_inf);
        if len3(ni) < 1e-12 {
            continue;
        }
        let ui = norm3(ni);
        for &qj in &face_qs[i + 1..] {
            let nj = sub3(qj, q_inf);
            if len3(nj) < 1e-12 {
                continue;
            }
            let angle = dot3(ui, norm3(nj))
                .abs()
                .clamp(0.0, 1.0)
                .acos()
                .to_degrees();
            best_angle = best_angle.max(angle);
        }
    }
    if best_angle < MIN_FACE_ANGLE_DEG {
        return Err(UpgradeError::DepthNotSure(PARALLEL_FACES_REASON));
    }
    let k_cam = [
        camera.focal,
        0.0,
        camera.cx,
        0.0,
        camera.focal,
        camera.cy,
        0.0,
        0.0,
        1.0,
    ];
    let sk = mat3_mul(&rule.s, &k_cam);
    let projector_matrix = [
        sk[0] + rule.e[0] * q_inf[0],
        sk[1] + rule.e[0] * q_inf[1],
        sk[2] + rule.e[0] * q_inf[2],
        sk[3] + rule.e[1] * q_inf[0],
        sk[4] + rule.e[1] * q_inf[1],
        sk[5] + rule.e[1] * q_inf[2],
        sk[6] + rule.e[2] * q_inf[0],
        sk[7] + rule.e[2] * q_inf[1],
        sk[8] + rule.e[2] * q_inf[2],
    ];
    let probe = dot3(sub3(face_qs[0], q_inf), sample_ray);
    let scale = if probe >= 0.0 { 1.0 } else { -1.0 };
    Ok(UpgradedRoom {
        projector_matrix,
        epipole: rule.e,
        infinity: q_inf,
        scale,
        camera,
    })
}

fn mat3_mul(a: &[f64; 9], b: &[f64; 9]) -> [f64; 9] {
    let mut out = [0.0; 9];
    for r in 0..3 {
        for c in 0..3 {
            out[r * 3 + c] = a[r * 3] * b[c] + a[r * 3 + 1] * b[3 + c] + a[r * 3 + 2] * b[6 + c];
        }
    }
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::calib::trust::{Knows, Tested};

    fn reshaped_matrix() -> [f64; 9] {
        let fx = 900.0;
        let fy = 900.0 * 0.90;
        let lean = 2.5_f64.to_radians().tan() * fx;
        let cx = 480.0;
        let cy = 270.0 * 1.14;
        [fx, lean, cx, 0.0, fy, cy, 0.0, 0.0, 1.0]
    }

    #[test]
    fn reshaped_projector_recovers_right_angle_and_reprojection() {
        let m = reshaped_matrix();
        let e = [0.18, -0.02, 0.01];
        let q_inf = [0.05, -0.03, 0.12];
        let n0 = [0.0, 0.0, 0.35];
        let n1 = [0.35, 0.0, 0.0];
        let q0 = [n0[0] + q_inf[0], n0[1] + q_inf[1], n0[2] + q_inf[2]];
        let q1 = [n1[0] + q_inf[0], n1[1] + q_inf[1], n1[2] + q_inf[2]];
        let cam = CameraIntrinsics {
            focal: 480.0,
            cx: 320.0,
            cy: 180.0,
        };
        let room = UpgradedRoom {
            projector_matrix: m,
            epipole: e,
            infinity: q_inf,
            scale: 1.0,
            camera: cam,
        };
        let angle = room.angle_between_faces_deg(q0, q1).expect("angle");
        assert!((angle - 90.0).abs() < 1e-6, "angle={angle}");
        let ray = [0.1, -0.05, 1.0];
        let z = room.depth_along_ray(ray, q0).expect("depth");
        let p = [ray[0] * z, ray[1] * z, ray[2] * z];
        let projected = room.project_point(p).expect("projected");
        assert!(projected.is_finite());
        let shape = room.split_projector_approx(960, 540).expect("shape");
        assert!((shape.squash - 0.90).abs() < 0.01, "shape={shape:?}");
        assert!((shape.lean_deg - 2.5).abs() < 0.1, "shape={shape:?}");
        assert!((shape.axis_y_share - 1.14).abs() < 0.01, "shape={shape:?}");
    }

    #[test]
    fn parallel_faces_return_depth_not_sure() {
        let rule = TwoViewRule {
            f: [0.0; 9],
            e: [1.0, 0.0, 0.0],
            s: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
            median_err_px: 0.2,
            median_sigma: 0.2,
            off_plane_fraction: 0.2,
            misread_fraction: 0.0,
            samples: 100,
        };
        let trust = Trust {
            knows: Knows::Full,
            infinity: Some([0.0, 0.0, 0.0]),
            tested: Tested::default(),
        };
        let cam = CameraIntrinsics::guess(640, 360);
        let q0 = [0.0, 0.0, 0.4];
        let q1 = [0.001, 0.0, 0.5];
        let err = upgrade_from_trust(&rule, cam, &trust, &[q0, q1], [0.0, 0.0, 1.0])
            .expect_err("parallel faces must refuse depth");
        assert!(matches!(err, UpgradeError::DepthNotSure(_)));
        assert_eq!(err.reason(), PARALLEL_FACES_REASON);
    }
}
