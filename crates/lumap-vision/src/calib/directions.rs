//! Room up and per-face level directions from straight edges in the full-size photo.
//!
//! Straight lines over 40 px are extracted in undistorted camera coordinates (with endpoint
//! uncertainty `0.3 / sqrt(points)`), then grouped in 3D **rays** (`K^-1 v`) so vanishing points
//! on nearly straight-on walls never blow up at infinity. One room-wide `up` direction and one
//! `level` direction per face (constrained within 3 degrees of perpendicular to `up`) yield the
//! face normal `n = K^-1 v_level x K^-1 v_up` and true quad shape on that plane.

use crate::depth::{add3, cross3, dot3, len3, norm3, scale3, sub3};
use crate::homography::next_rng;
use crate::lens::LensDistortion;
use lumap_core::geom::Vec2;

pub use super::lines::{extract_straight_lines, PhotoLine, ENDPOINT_NOISE_PX, MIN_LINE_LENGTH};

/// Maximum tilt from camera vertical (degrees) to count as a near-upright line.
const UPRIGHT_CONE_DEG: f64 = 30.0;
/// Minimum angle from room `up` (degrees) for a line to count as non-upright for face `level`.
const NOT_UPRIGHT_DEG: f64 = 25.0;
/// Maximum allowed departure from 90 degrees between face `level` and room `up` (degrees).
pub const ORTHO_TOL_DEG: f64 = 3.0;
/// Minimum supporting lines on a face when total length is under 25% of the face's width.
pub const MIN_FACE_LEVEL_LINES: usize = 3;
/// Minimum total supporting line length as a share of the face's width when fewer than 3 lines.
pub const MIN_FACE_LEVEL_WIDTH_SHARE: f64 = 0.25;

/// Pinhole camera intrinsics in undistorted camera pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CameraIntrinsics {
    /// Focal length in pixels.
    pub focal: f64,
    /// Optical center X in pixels.
    pub cx: f64,
    /// Optical center Y in pixels.
    pub cy: f64,
}

impl CameraIntrinsics {
    /// Default phone guess: `0.70 * width` on 16:9, scaled by diagonal for other aspects.
    #[must_use]
    pub fn guess(cam_w: u32, cam_h: u32) -> Self {
        let w = f64::from(cam_w.max(1));
        let h = f64::from(cam_h.max(1));
        let diag_16_9 = 16.0_f64.hypot(9.0);
        let focal = 0.70 * (16.0 / diag_16_9) * w.hypot(h);
        Self {
            focal,
            cx: w * 0.5,
            cy: h * 0.5,
        }
    }

    /// Intrinsics using optional known `focal` and optional `lens` optical center.
    #[must_use]
    pub fn with_lens(
        cam_w: u32,
        cam_h: u32,
        focal: Option<f64>,
        lens: Option<&LensDistortion>,
    ) -> Self {
        let base = Self::guess(cam_w, cam_h);
        Self {
            focal: focal
                .filter(|f| f.is_finite() && *f > 1.0)
                .unwrap_or(base.focal),
            cx: lens.map_or(base.cx, |l| l.cx),
            cy: lens.map_or(base.cy, |l| l.cy),
        }
    }

    /// Unnormalized 3D ray `K^-1 [p.x, p.y, 1]^T` in the camera frame (`x` right, `y` down, `z` forward).
    #[must_use]
    pub fn ray(&self, p: Vec2) -> [f64; 3] {
        [
            (p.x - self.cx) / self.focal,
            (p.y - self.cy) / self.focal,
            1.0,
        ]
    }

    /// Unit 3D ray through undistorted pixel `p`.
    #[must_use]
    pub fn unit_ray(&self, p: Vec2) -> [f64; 3] {
        norm3(self.ray(p))
    }

    /// Homogeneous pixel `K * ray` (finite even when `ray[2] == 0`).
    #[must_use]
    pub fn homog_pixel(&self, ray: [f64; 3]) -> [f64; 3] {
        [
            self.focal * ray[0] + self.cx * ray[2],
            self.focal * ray[1] + self.cy * ray[2],
            ray[2],
        ]
    }

    /// Projects a 3D ray in front of the camera (`ray[2] > 0`) to undistorted pixel coordinates.
    #[must_use]
    pub fn pixel(&self, ray: [f64; 3]) -> Option<Vec2> {
        if !ray[2].is_finite() || ray[2] <= 1e-9 {
            return None;
        }
        let p = Vec2::new(
            self.cx + self.focal * ray[0] / ray[2],
            self.cy + self.focal * ray[1] / ray[2],
        );
        p.is_finite().then_some(p)
    }
}

/// A 3D vanishing direction (unit ray) with angular uncertainty.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Direction3 {
    /// Unit 3D ray in the camera frame (`x` right, `y` down, `z` forward).
    pub ray: [f64; 3],
    /// 1-sigma worst-axis angular uncertainty in radians.
    pub error_rad: f64,
    /// 3x3 covariance matrix of the ray direction in radians^2.
    pub cov: [[f64; 3]; 3],
    /// Number of supporting inlier lines.
    pub inliers: usize,
    /// Total length (px) of supporting inlier lines.
    pub total_length: f64,
}

/// Room-wide `up` and per-face `level` directions together with any polished focal length.
#[derive(Debug, Clone, PartialEq)]
pub struct PolishedDirections {
    /// Polished camera intrinsics.
    pub intrinsics: CameraIntrinsics,
    /// Room-wide vertical direction (`None` if fewer than 2 upright lines).
    pub up: Option<Direction3>,
    /// Per-face horizontal direction (`None` when a face lacks lines or orthogonality).
    pub levels: Vec<Option<Direction3>>,
}

/// Oriented 3D wall/object plane defined by `n = K^-1 v_level x K^-1 v_up`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FacePlane {
    /// Unit plane normal pointing into the scene (`dot(normal, center_ray) > 0`).
    pub normal: [f64; 3],
    /// Unit horizontal axis on the plane (`dot(e_level, normal) == 0`).
    pub e_level: [f64; 3],
    /// Unit downward axis on the plane (`dot(e_down, normal) == 0`).
    pub e_down: [f64; 3],
}

/// True shape of a quad measured after projecting its corners onto a [`FacePlane`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct QuadShape {
    /// Corners on the wall plane `(x_level, y_down)` in normalized plane units (`dot(n, P) = 1`).
    pub corners_on_wall: [Vec2; 4],
    /// Average of top and bottom side lengths on the plane.
    pub width: f64,
    /// Average of left and right side lengths on the plane.
    pub height: f64,
    /// Aspect ratio `width / height`.
    pub aspect: f64,
    /// Lengths of the two diagonals `[0-2, 1-3]` on the plane.
    pub diagonals: [f64; 2],
    /// Worst corner departure from 90 degrees, in degrees.
    pub max_angle_err_deg: f64,
}

impl FacePlane {
    /// Builds a face plane from 3D `level` and `up` rays (`n = level x up`), oriented toward
    /// the camera view at `face_center_cam` (undistorted camera pixels).
    #[must_use]
    pub fn from_directions(
        k: &CameraIntrinsics,
        level: [f64; 3],
        up: [f64; 3],
        face_center_cam: Vec2,
    ) -> Option<Self> {
        let r_level = norm3(level);
        let r_up = norm3(up);
        let n_raw = cross3(r_level, r_up);
        if len3(n_raw) < 1e-6 || !n_raw.iter().all(|v| v.is_finite()) {
            return None;
        }
        let mut normal = norm3(n_raw);
        let view = k.unit_ray(face_center_cam);
        if dot3(normal, view) < 0.0 {
            normal = scale3(normal, -1.0);
        }
        // `up` points toward `-y` in image coordinates; `e_down` runs top-to-bottom (`+y`).
        let mut e_down = if r_up[1] < 0.0 {
            scale3(r_up, -1.0)
        } else {
            r_up
        };
        // Project `e_down` orthogonal to `normal` (exact when `n = level x up`, defensive if perturbed).
        e_down = sub3(e_down, scale3(normal, dot3(e_down, normal)));
        if len3(e_down) < 1e-6 {
            return None;
        }
        e_down = norm3(e_down);
        let mut e_level = norm3(cross3(e_down, normal));
        if dot3(e_level, r_level) < 0.0 {
            e_level = scale3(e_level, -1.0);
        }
        Some(Self {
            normal,
            e_level,
            e_down,
        })
    }

    /// Builds a strictly right-handed, non-mirrored orthonormal plane basis `(e_level, e_down,
    /// normal)` from a 3D surface `normal`, gravity `up` vector (pointing toward `-y` in camera
    /// coordinates), and a `forward_fallback` ray used both to orient `normal` into the scene and
    /// as the heading reference on nearly horizontal faces such as floors and ceilings.
    ///
    /// Returns `None` if any vector contains non-finite values or `normal` is degenerate.
    /// At exact 90-degree camera roll (`r_up[1] == 0.0`), `r_up` is kept as `r_down`
    /// deterministically.
    #[must_use]
    pub fn from_normal_and_up(
        normal: [f64; 3],
        up: [f64; 3],
        forward_fallback: [f64; 3],
    ) -> Option<Self> {
        let all_finite = |v: [f64; 3]| v.iter().all(|c| c.is_finite());
        if !all_finite(normal) || !all_finite(up) || !all_finite(forward_fallback) {
            return None;
        }
        if len3(normal) < 1e-6 {
            return None;
        }
        let mut n = norm3(normal);
        let fwd = (len3(forward_fallback) >= 1e-6).then(|| norm3(forward_fallback));
        if let Some(f) = fwd {
            if dot3(n, f) < 0.0 {
                n = scale3(n, -1.0);
            }
        }
        let mut e_down = [0.0; 3];
        if len3(up) >= 1e-6 {
            let r_up = norm3(up);
            // `up` points toward `-y` in camera coordinates; `e_down` runs top-to-bottom (`+y`).
            let r_down = if r_up[1] < 0.0 {
                scale3(r_up, -1.0)
            } else {
                r_up
            };
            e_down = sub3(r_down, scale3(n, dot3(r_down, n)));
        }
        if len3(e_down) < 1e-3 {
            if let Some(f) = fwd {
                // On floors (`n[1] >= 0`) point `e_down` back toward the viewer; on ceilings
                // (`n[1] < 0`) point `e_down` ahead so overhead text reads upright.
                let sign = if n[1] >= 0.0 { -1.0 } else { 1.0 };
                let proj = sub3(f, scale3(n, dot3(f, n)));
                e_down = scale3(proj, sign);
            }
        }
        if len3(e_down) < 1e-6 {
            let axis = if n[1].abs() < n[0].abs() {
                [0.0, 1.0, 0.0]
            } else {
                [1.0, 0.0, 0.0]
            };
            e_down = sub3(axis, scale3(n, dot3(axis, n)));
        }
        if len3(e_down) < 1e-6 {
            return None;
        }
        e_down = norm3(e_down);
        let e_level_raw = cross3(e_down, n);
        if len3(e_level_raw) < 1e-6 {
            return None;
        }
        let e_level = norm3(e_level_raw);
        let valid = all_finite(n) && all_finite(e_level) && all_finite(e_down);
        valid.then_some(Self {
            normal: n,
            e_level,
            e_down,
        })
    }

    /// Projects an undistorted camera pixel onto the wall plane `dot(normal, P) = 1`.
    #[must_use]
    pub fn project_to_plane(&self, k: &CameraIntrinsics, cam_undist: Vec2) -> Option<Vec2> {
        if !cam_undist.is_finite() {
            return None;
        }
        let ray = k.ray(cam_undist);
        let denom = dot3(self.normal, ray);
        if !denom.is_finite() || denom <= 1e-6 {
            return None;
        }
        let p3 = scale3(ray, 1.0 / denom);
        let pt = Vec2::new(dot3(p3, self.e_level), dot3(p3, self.e_down));
        pt.is_finite().then_some(pt)
    }

    /// Projects a point `(x_level, y_down)` on the plane `dot(normal, P) = 1` back to
    /// undistorted camera pixels.
    #[must_use]
    pub fn unproject_from_plane(&self, k: &CameraIntrinsics, on_wall: Vec2) -> Option<Vec2> {
        if !on_wall.is_finite() {
            return None;
        }
        let p3 = add3(
            add3(self.normal, scale3(self.e_level, on_wall.x)),
            scale3(self.e_down, on_wall.y),
        );
        k.pixel(p3)
    }

    /// Projects a camera-space quad `[tl, tr, br, bl]` through this plane and measures its
    /// true widths, heights, aspect ratio, diagonals, and corner squareness.
    #[must_use]
    pub fn measure_quad(
        &self,
        k: &CameraIntrinsics,
        quad_cam_undist: [Vec2; 4],
    ) -> Option<QuadShape> {
        let mut q = [Vec2::ZERO; 4];
        for (slot, c) in q.iter_mut().zip(quad_cam_undist) {
            *slot = self.project_to_plane(k, c)?;
        }
        let top = q[0].distance(q[1]);
        let bottom = q[3].distance(q[2]);
        let left = q[0].distance(q[3]);
        let right = q[1].distance(q[2]);
        let width = 0.5 * (top + bottom);
        let height = 0.5 * (left + right);
        if !width.is_finite() || !height.is_finite() || height <= 1e-9 || width <= 1e-9 {
            return None;
        }
        let mut max_angle_err_deg = 0.0_f64;
        for i in 0..4 {
            let a = q[(i + 1) % 4] - q[i];
            let b = q[(i + 3) % 4] - q[i];
            let denom = a.length() * b.length();
            if denom <= 1e-12 {
                return None;
            }
            let cos_a = (a.dot(b) / denom).clamp(-1.0, 1.0);
            let err_deg = (90.0 - cos_a.acos().to_degrees()).abs();
            max_angle_err_deg = max_angle_err_deg.max(err_deg);
        }
        Some(QuadShape {
            corners_on_wall: q,
            width,
            height,
            aspect: width / height,
            diagonals: [q[0].distance(q[2]), q[1].distance(q[3])],
            max_angle_err_deg,
        })
    }
}

/// Signed image angle (radians, `[-PI/2, PI/2]`) between segment `line` and the predicted ray
/// through `line.midpoint()` toward vanishing direction `v` (`K * v` in homogeneous pixels).
///
/// Works cleanly when `v[2] == 0` (vanishing point at infinity for straight-on walls).
fn image_angle_to_ray(line: &PhotoLine, v: [f64; 3], k: &CameraIntrinsics) -> Option<f64> {
    let m = line.midpoint();
    let vp = k.homog_pixel(v);
    // Line through [m.x, m.y, 1] and [vp[0], vp[1], vp[2]]:
    // [m.y * vp[2] - vp[1], vp[0] - m.x * vp[2], ...]
    let dx = vp[0] - m.x * vp[2];
    let dy = vp[1] - m.y * vp[2];
    let norm = dx.hypot(dy);
    if !norm.is_finite() || norm < 1e-9 {
        return None;
    }
    let pred_normal = Vec2::new(-dy / norm, dx / norm);
    let sin_err = line.along().dot(pred_normal).clamp(-1.0, 1.0);
    Some(sin_err.asin())
}

/// Orthonormal tangent frame `(e1, e2)` perpendicular to unit ray `v`.
fn tangent_basis(v: [f64; 3]) -> ([f64; 3], [f64; 3]) {
    let seed = if v[0].abs() < 0.8 {
        [1.0, 0.0, 0.0]
    } else {
        [0.0, 1.0, 0.0]
    };
    let e1 = norm3(cross3(seed, v));
    let e2 = norm3(cross3(v, e1));
    (e1, e2)
}

fn solve_2x2(a: [[f64; 2]; 2], b: [f64; 2]) -> Option<[f64; 2]> {
    let det = a[0][0] * a[1][1] - a[0][1] * a[1][0];
    if !det.is_finite() || det.abs() < 1e-18 {
        return None;
    }
    Some([
        (b[0] * a[1][1] - b[1] * a[0][1]) / det,
        (a[0][0] * b[1] - a[1][0] * b[0]) / det,
    ])
}

fn inv_2x2(a: [[f64; 2]; 2]) -> Option<[[f64; 2]; 2]> {
    let det = a[0][0] * a[1][1] - a[0][1] * a[1][0];
    if !det.is_finite() || det.abs() < 1e-20 {
        return None;
    }
    Some([
        [a[1][1] / det, -a[0][1] / det],
        [-a[1][0] / det, a[0][0] / det],
    ])
}

fn max_eig_2x2(a: [[f64; 2]; 2]) -> f64 {
    let half_tr = 0.5 * (a[0][0] + a[1][1]);
    let disc = ((0.5 * (a[0][0] - a[1][1])).powi(2) + a[0][1] * a[1][0]).max(0.0);
    (half_tr + disc.sqrt()).max(0.0)
}

fn capped_loss(lines: &[&PhotoLine], v: [f64; 3], k: &CameraIntrinsics) -> f64 {
    const CAP: f64 = 3.0;
    let floor_rad = 0.2_f64.to_radians();
    let mut sum = 0.0;
    for l in lines {
        let scale = l.angle_error_rad().max(floor_rad);
        let weight = (l.length() / MIN_LINE_LENGTH).min(8.0);
        let e2 = match image_angle_to_ray(l, v, k) {
            Some(a) => (a / scale).powi(2).min(CAP * CAP),
            None => CAP * CAP,
        };
        sum += weight * e2;
    }
    sum
}

/// Refines a unit direction `v` on `S^2` via capped Gauss-Newton IRLS on image-angle residuals.
fn refine_direction_2d(
    lines: &[&PhotoLine],
    mut v: [f64; 3],
    k: &CameraIntrinsics,
) -> Option<Direction3> {
    let floor_rad = 0.15_f64.to_radians();
    let min_cap_rad = 1.5_f64.to_radians();
    for round in 0..10 {
        let cap_rad = (3.0 - 1.2 * (f64::from(round) / 9.0))
            .to_radians()
            .max(min_cap_rad);
        let (e1, e2) = tangent_basis(v);
        let mut h = [[0.0_f64; 2]; 2];
        let mut g = [0.0_f64; 2];
        let eps = 1e-6;
        for l in lines {
            let Some(r0) = image_angle_to_ray(l, v, k) else {
                continue;
            };
            let sigma = l.angle_error_rad().max(floor_rad);
            let cap = (3.5 * sigma).max(cap_rad);
            if r0.abs() > cap {
                continue;
            }
            let huber = if r0.abs() <= 2.0 * sigma {
                1.0
            } else {
                (2.0 * sigma) / r0.abs()
            };
            let w = huber / (sigma * sigma);
            let vp1 = norm3(add3(v, scale3(e1, eps)));
            let vm1 = norm3(sub3(v, scale3(e1, eps)));
            let vp2 = norm3(add3(v, scale3(e2, eps)));
            let vm2 = norm3(sub3(v, scale3(e2, eps)));
            let (Some(rp1), Some(rm1), Some(rp2), Some(rm2)) = (
                image_angle_to_ray(l, vp1, k),
                image_angle_to_ray(l, vm1, k),
                image_angle_to_ray(l, vp2, k),
                image_angle_to_ray(l, vm2, k),
            ) else {
                continue;
            };
            let j = [(rp1 - rm1) / (2.0 * eps), (rp2 - rm2) / (2.0 * eps)];
            h[0][0] += w * j[0] * j[0];
            h[0][1] += w * j[0] * j[1];
            h[1][0] += w * j[1] * j[0];
            h[1][1] += w * j[1] * j[1];
            g[0] += w * j[0] * r0;
            g[1] += w * j[1] * r0;
        }
        // Mild damping ensures solvability even if all lines are collinear/parallel.
        let reg = 1e-6 * (h[0][0] + h[1][1]).max(1.0);
        h[0][0] += reg;
        h[1][1] += reg;
        let Some(delta) = solve_2x2(h, [-g[0], -g[1]]) else {
            break;
        };
        let step_len = delta[0].hypot(delta[1]);
        let clamped = if step_len > 0.25 {
            [delta[0] * 0.25 / step_len, delta[1] * 0.25 / step_len]
        } else {
            delta
        };
        v = norm3(add3(
            v,
            add3(scale3(e1, clamped[0]), scale3(e2, clamped[1])),
        ));
        if step_len < 1e-8 {
            break;
        }
    }
    summarize_direction(lines, v, k)
}

/// Refines a unit direction constrained to the great circle orthogonal to `up`.
fn refine_direction_ortho(
    lines: &[&PhotoLine],
    init: [f64; 3],
    up: [f64; 3],
    k: &CameraIntrinsics,
) -> Option<Direction3> {
    let u_proj = sub3(init, scale3(up, dot3(init, up)));
    if len3(u_proj) < 1e-6 {
        return None;
    }
    let u0 = norm3(u_proj);
    let u1 = norm3(cross3(up, u0));
    let mut phi = 0.0_f64;
    let floor_rad = 0.15_f64.to_radians();
    let min_cap_rad = 1.5_f64.to_radians();
    let at = |ang: f64| {
        let (s, c) = ang.sin_cos();
        norm3(add3(scale3(u0, c), scale3(u1, s)))
    };
    for round in 0..10 {
        let cap_rad = (3.0 - 1.2 * (f64::from(round) / 9.0))
            .to_radians()
            .max(min_cap_rad);
        let v = at(phi);
        let (mut h, mut g) = (0.0_f64, 0.0_f64);
        let eps = 1e-6;
        let (vp, vm) = (at(phi + eps), at(phi - eps));
        for l in lines {
            let (Some(r0), Some(rp), Some(rm)) = (
                image_angle_to_ray(l, v, k),
                image_angle_to_ray(l, vp, k),
                image_angle_to_ray(l, vm, k),
            ) else {
                continue;
            };
            let sigma = l.angle_error_rad().max(floor_rad);
            let cap = (3.5 * sigma).max(cap_rad);
            if r0.abs() > cap {
                continue;
            }
            let huber = if r0.abs() <= 2.0 * sigma {
                1.0
            } else {
                (2.0 * sigma) / r0.abs()
            };
            let w = huber / (sigma * sigma);
            let j = (rp - rm) / (2.0 * eps);
            h += w * j * j;
            g += w * j * r0;
        }
        if h < 1e-12 {
            break;
        }
        let dphi = (-g / h).clamp(-0.25, 0.25);
        phi += dphi;
        if dphi.abs() < 1e-8 {
            break;
        }
    }
    summarize_direction(lines, at(phi), k)
}

fn summarize_direction(
    lines: &[&PhotoLine],
    v: [f64; 3],
    k: &CameraIntrinsics,
) -> Option<Direction3> {
    if !v.iter().all(|x| x.is_finite()) {
        return None;
    }
    let (e1, e2) = tangent_basis(v);
    let floor_rad = 0.15_f64.to_radians();
    let min_inlier_rad = 2.0_f64.to_radians();
    let mut info = [[0.0_f64; 2]; 2];
    let mut chi2 = 0.0_f64;
    let mut inliers = 0usize;
    let mut total_length = 0.0_f64;
    let eps = 1e-6;
    let vp1 = norm3(add3(v, scale3(e1, eps)));
    let vm1 = norm3(sub3(v, scale3(e1, eps)));
    let vp2 = norm3(add3(v, scale3(e2, eps)));
    let vm2 = norm3(sub3(v, scale3(e2, eps)));
    for l in lines {
        let Some(r0) = image_angle_to_ray(l, v, k) else {
            continue;
        };
        let sigma = l.angle_error_rad().max(floor_rad);
        let gate = (3.5 * sigma).max(min_inlier_rad);
        if r0.abs() > gate {
            continue;
        }
        inliers += 1;
        total_length += l.length();
        let w = 1.0 / (sigma * sigma);
        chi2 += w * r0 * r0;
        if let (Some(rp1), Some(rm1), Some(rp2), Some(rm2)) = (
            image_angle_to_ray(l, vp1, k),
            image_angle_to_ray(l, vm1, k),
            image_angle_to_ray(l, vp2, k),
            image_angle_to_ray(l, vm2, k),
        ) {
            let j = [(rp1 - rm1) / (2.0 * eps), (rp2 - rm2) / (2.0 * eps)];
            info[0][0] += w * j[0] * j[0];
            info[0][1] += w * j[0] * j[1];
            info[1][0] += w * j[1] * j[0];
            info[1][1] += w * j[1] * j[1];
        }
    }
    if inliers == 0 {
        return None;
    }
    let scale_var = if inliers > 2 {
        (chi2 / (inliers - 2) as f64).max(1.0)
    } else {
        1.0
    };
    let reg = 1e-6 * (info[0][0] + info[1][1]).max(1.0);
    info[0][0] += reg;
    info[1][1] += reg;
    let cov2 = inv_2x2(info).unwrap_or([[0.05, 0.0], [0.0, 0.05]]);
    let cov2 = [
        [cov2[0][0] * scale_var, cov2[0][1] * scale_var],
        [cov2[1][0] * scale_var, cov2[1][1] * scale_var],
    ];
    let error_rad = max_eig_2x2(cov2).sqrt().min(std::f64::consts::FRAC_PI_2);
    let mut cov = [[0.0_f64; 3]; 3];
    for r in 0..3 {
        for c in 0..3 {
            cov[r][c] = cov2[0][0] * e1[r] * e1[c]
                + cov2[0][1] * (e1[r] * e2[c] + e2[r] * e1[c])
                + cov2[1][1] * e2[r] * e2[c];
        }
    }
    Some(Direction3 {
        ray: v,
        error_rad,
        cov,
        inliers,
        total_length,
    })
}

fn generate_pair_seeds(
    normals: &[[f64; 3]],
    extra: &[[f64; 3]],
    seed: u64,
    orient: impl Fn([f64; 3]) -> [f64; 3],
) -> Vec<[f64; 3]> {
    let mut seeds: Vec<[f64; 3]> = extra.iter().map(|&v| orient(norm3(v))).collect();
    let n = normals.len();
    if n <= 16 {
        for i in 0..n {
            for j in (i + 1)..n {
                let c = cross3(normals[i], normals[j]);
                if len3(c) > 1e-6 {
                    seeds.push(orient(norm3(c)));
                }
            }
        }
    } else {
        let mut rng = seed;
        for _ in 0..250 {
            let i = (next_rng(&mut rng) as usize) % n;
            let j = (next_rng(&mut rng) as usize) % n;
            if i == j {
                continue;
            }
            let c = cross3(normals[i], normals[j]);
            if len3(c) > 1e-6 {
                seeds.push(orient(norm3(c)));
            }
        }
    }
    seeds
}

/// Finds the single room-wide `up` direction shared by near-upright lines in `lines`.
#[must_use]
pub fn find_room_up(lines: &[PhotoLine], k: &CameraIntrinsics) -> Option<Direction3> {
    let sin_cone = UPRIGHT_CONE_DEG.to_radians().sin();
    let upright: Vec<&PhotoLine> = lines
        .iter()
        .filter(|l| l.length() > MIN_LINE_LENGTH && l.along().x.abs() <= sin_cone)
        .collect();
    if upright.len() < 2 {
        return None;
    }
    let normals: Vec<[f64; 3]> = upright.iter().filter_map(|l| l.plane_normal(k)).collect();
    if normals.len() < 2 {
        return None;
    }
    let orient_up = |mut v: [f64; 3]| {
        if v[1] > 0.0 {
            v = scale3(v, -1.0);
        }
        v
    };
    let mut sum_dir = Vec2::ZERO;
    for l in &upright {
        let mut d = l.along();
        if d.y > 0.0 {
            d = d.scale(-1.0);
        }
        sum_dir = sum_dir + d.scale(l.length());
    }
    let mean_inf = if sum_dir.length() > 1e-6 {
        let u = sum_dir.scale(1.0 / sum_dir.length());
        [u.x, u.y, 0.0]
    } else {
        [0.0, -1.0, 0.0]
    };
    let seeds = generate_pair_seeds(&normals, &[[0.0, -1.0, 0.0], mean_inf], 17, orient_up);
    let best = seeds
        .into_iter()
        .min_by(|a, b| capped_loss(&upright, *a, k).total_cmp(&capped_loss(&upright, *b, k)))?;
    let refined = refine_direction_2d(&upright, best, k)?;
    (refined.inliers >= 2).then_some(Direction3 {
        ray: orient_up(refined.ray),
        ..refined
    })
}

fn point_in_poly_margin(poly: &[Vec2], p: Vec2, margin: f64) -> bool {
    let n = poly.len();
    if n < 3 {
        return false;
    }
    let mut odd = false;
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            odd = !odd;
        }
        let ab = b - a;
        let ab2 = ab.dot(ab);
        if ab2 > 1e-12 {
            let t = ((p - a).dot(ab) / ab2).clamp(0.0, 1.0);
            if p.distance(a + ab.scale(t)) <= margin {
                return true;
            }
        }
    }
    odd
}

fn line_on_face(line: &PhotoLine, face_cam_poly: &[Vec2], margin: f64) -> bool {
    let samples = 9;
    let hits = (0..samples)
        .filter(|i| {
            let t = 0.1 + 0.8 * (f64::from(*i) / f64::from(samples - 1));
            point_in_poly_margin(face_cam_poly, line.a.lerp(line.b, t), margin)
        })
        .count();
    hits * 2 >= samples as usize
}

/// Finds a face's horizontal `level` direction from non-upright lines lying on `face_cam_poly`.
///
/// Requires at least 3 supporting lines or 25% of `face_width_px` in total length, and must
/// stay within [`ORTHO_TOL_DEG`] (3 degrees) of perpendicular to `up`.
#[must_use]
pub fn find_face_level(
    lines: &[PhotoLine],
    face_cam_poly: &[Vec2],
    face_width_px: f64,
    up: &Direction3,
    k: &CameraIntrinsics,
) -> Option<Direction3> {
    if face_cam_poly.len() < 3 || !face_width_px.is_finite() || face_width_px <= 1e-3 {
        return None;
    }
    let margin = (face_width_px * 0.04).clamp(4.0, 10.0);
    let on_face: Vec<PhotoLine> = lines
        .iter()
        .copied()
        .filter(|l| l.length() > MIN_LINE_LENGTH && line_on_face(l, face_cam_poly, margin))
        .collect();
    find_face_level_from_lines(&on_face, face_width_px, up, k)
}

/// Finds a face's horizontal `level` direction from pre-filtered `face_lines` on that face.
#[must_use]
pub fn find_face_level_from_lines(
    face_lines: &[PhotoLine],
    face_width_px: f64,
    up: &Direction3,
    k: &CameraIntrinsics,
) -> Option<Direction3> {
    if !face_width_px.is_finite() || face_width_px <= 1e-3 {
        return None;
    }
    let not_up_rad = NOT_UPRIGHT_DEG.to_radians();
    let cand_lines: Vec<&PhotoLine> = face_lines
        .iter()
        .filter(|l| l.length() > MIN_LINE_LENGTH)
        .filter(|l| image_angle_to_ray(l, up.ray, k).is_some_and(|a| a.abs() > not_up_rad))
        .collect();
    if cand_lines.is_empty() {
        return None;
    }
    let normals: Vec<[f64; 3]> = cand_lines
        .iter()
        .filter_map(|l| l.plane_normal(k))
        .collect();
    if normals.is_empty() {
        return None;
    }
    let orient_level = |mut v: [f64; 3]| {
        if v[0] < 0.0 || (v[0].abs() < 1e-9 && v[2] < 0.0) {
            v = scale3(v, -1.0);
        }
        v
    };
    let horizon_seeds: Vec<[f64; 3]> = normals
        .iter()
        .filter_map(|&n| {
            let c = cross3(n, up.ray);
            (len3(c) > 1e-6).then(|| norm3(c))
        })
        .collect();
    let ortho_cos_max = ORTHO_TOL_DEG.to_radians().sin();
    let pre_ortho_cos_max = (ORTHO_TOL_DEG + 1.0).to_radians().sin();
    let raw_seeds = generate_pair_seeds(&normals, &horizon_seeds, 31, orient_level);
    let seeds: Vec<[f64; 3]> = raw_seeds
        .into_iter()
        .filter(|v| dot3(*v, up.ray).abs() <= pre_ortho_cos_max)
        .collect();
    if seeds.is_empty() {
        return None;
    }
    let best = seeds.into_iter().min_by(|a, b| {
        capped_loss(&cand_lines, *a, k).total_cmp(&capped_loss(&cand_lines, *b, k))
    })?;

    let mut chosen = refine_direction_ortho(&cand_lines, best, up.ray, k);
    if cand_lines.len() >= 2 {
        if let Some(free) = refine_direction_2d(&cand_lines, best, k) {
            let ortho_ok = dot3(free.ray, up.ray).abs() <= ortho_cos_max;
            let well_conditioned = free.error_rad < 5.0_f64.to_radians();
            if ortho_ok && well_conditioned {
                let free_loss = capped_loss(&cand_lines, free.ray, k);
                let ortho_loss =
                    chosen.map_or(f64::INFINITY, |o| capped_loss(&cand_lines, o.ray, k));
                if free_loss <= ortho_loss + 1e-6 {
                    chosen = Some(free);
                }
            }
        }
    }
    let dir = chosen?;
    if dot3(dir.ray, up.ray).abs() > ortho_cos_max + 1e-6 {
        return None;
    }
    let enough = dir.inliers >= MIN_FACE_LEVEL_LINES
        || dir.total_length >= MIN_FACE_LEVEL_WIDTH_SHARE * face_width_px;
    enough.then_some(Direction3 {
        ray: orient_level(dir.ray),
        ..dir
    })
}

/// Refines focal length (when orthogonal faces 60..120 deg apart exist) and re-polishes
/// `up` and per-face `level` directions with their uncertainties.
#[must_use]
pub fn polish_directions(
    lines: &[PhotoLine],
    faces: &[(&[Vec2], f64)],
    k: &CameraIntrinsics,
) -> PolishedDirections {
    let Some(up0) = find_room_up(lines, k) else {
        return PolishedDirections {
            intrinsics: *k,
            up: None,
            levels: vec![None; faces.len()],
        };
    };
    let levels0: Vec<Option<Direction3>> = faces
        .iter()
        .map(|(poly, w)| find_face_level(lines, poly, *w, &up0, k))
        .collect();
    let polished_k = refine_focal_from_levels(k, &levels0);
    let up = find_room_up(lines, &polished_k).or(Some(up0));
    let levels = match &up {
        Some(u) => faces
            .iter()
            .map(|(poly, w)| find_face_level(lines, poly, *w, u, &polished_k))
            .collect(),
        None => vec![None; faces.len()],
    };
    PolishedDirections {
        intrinsics: polished_k,
        up,
        levels,
    }
}

/// Combines guessed focal (`15%` prior error) with any pair of face level directions 60..120
/// degrees apart using `f^2 = -(v1_xy . v2_xy)` in centered pixel units.
fn refine_focal_from_levels(
    k: &CameraIntrinsics,
    levels: &[Option<Direction3>],
) -> CameraIntrinsics {
    let mut info = 1.0 / (0.15 * k.focal).powi(2);
    let mut rhs = k.focal * info;
    for i in 0..levels.len() {
        let Some(a) = levels[i] else { continue };
        for b in levels.iter().skip(i + 1).flatten() {
            if a.ray[2].abs() < 1e-3 || b.ray[2].abs() < 1e-3 {
                continue;
            }
            let ang = dot3(a.ray, b.ray).clamp(-1.0, 1.0).acos().to_degrees();
            if !(60.0..=120.0).contains(&ang) {
                continue;
            }
            let (ax, ay) = (k.focal * a.ray[0] / a.ray[2], k.focal * a.ray[1] / a.ray[2]);
            let (bx, by) = (k.focal * b.ray[0] / b.ray[2], k.focal * b.ray[1] / b.ray[2]);
            let f2 = -(ax * bx + ay * by);
            if f2 <= 100.0 || !f2.is_finite() {
                continue;
            }
            let f_est = f2.sqrt();
            // Include 1 degree prior for "is this corner really square".
            let sigma_ang = a.error_rad.hypot(b.error_rad).hypot(1.0_f64.to_radians());
            let sigma_f = (f_est * sigma_ang).max(0.02 * f_est);
            let w = 1.0 / (sigma_f * sigma_f);
            info += w;
            rhs += w * f_est;
        }
    }
    let focal = (rhs / info).clamp(0.25 * k.focal, 3.0 * k.focal);
    CameraIntrinsics { focal, ..*k }
}

#[cfg(test)]
#[path = "directions_tests.rs"]
mod tests;
