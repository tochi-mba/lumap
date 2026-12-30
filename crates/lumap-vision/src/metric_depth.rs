//! Metric 3D depth snapshot accumulation, wall plane fitting, step/crease detection,
//! and foreground masking for structured-light fusion.
//!
//! Pure and deterministic: operates solely on [`DepthMaskFrame`] and [`MetricDepthMap`]
//! buffers with no threads, sockets, or filesystem I/O.

use crate::depth_input::{DepthMaskFrame, SensorKind};
use crate::image::Gray;
use crate::room_fields::Field;
use std::collections::VecDeque;

/// Maximum buffered frames used for temporal median snapshot accumulation.
const SNAPSHOT_MAX_FRAMES: usize = 15;
/// Minimum valid (non-zero) depth samples required at a pixel to survive snapshot median.
const MIN_VALID_SAMPLES: usize = 3;
/// Maximum RANSAC sample points taken from a depth frame for wall plane fitting.
const MAX_RANSAC_SAMPLES: usize = 2500;
/// Number of deterministic RANSAC plane hypotheses evaluated.
const RANSAC_ITERS: usize = 160;
/// Distance tolerance (mm) for a 3D point to be considered an inlier on the wall plane.
const PLANE_INLIER_MM: f64 = 25.0;
/// Depth discontinuity (mm) between valid neighbours that marks a metric step edge.
pub const STEP_THRESHOLD_MM: f32 = 50.0;
/// Maximum depth jump (mm) across which a continuous surface crease normal comparison is valid.
pub const CONTINUOUS_DEPTH_MM: f32 = 45.0;
/// Minimum 3D surface normal dihedral angle (degrees) for a metric crease edge.
pub const CREASE_ANGLE_DEG: f32 = 25.0;
/// Minimum distance (mm) proud of the fitted wall plane to mark a foreground pixel.
pub const FOREGROUND_THRESHOLD_MM: f32 = 80.0;
/// Offset (mm) mapped to full `1.0` relief in [`MetricDepthAnalysis::relief`].
const RELIEF_FULL_MM: f32 = 500.0;
/// Maximum depth difference (mm) for two sides of an edge to agree on flatness.
pub const FLAT_DEPTH_MM: f32 = 20.0;
/// Maximum normal angle (degrees) for two sides of an edge to agree on flatness.
pub const FLAT_ANGLE_DEG: f32 = 10.0;

/// Single-frame or temporally averaged metric depth map in millimetres (`0` = no return).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MetricDepthMap {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// Row-major 16-bit depth values in millimetres (`0` = invalid / no return).
    pub depth_mm: Vec<u16>,
    /// Sensor family that produced this depth map.
    pub sensor: SensorKind,
    /// True when the depth grid is aligned to the RGB camera frame used by the scan.
    pub aligned_to_camera: bool,
}

impl MetricDepthMap {
    /// Returns `true` when dimensions are non-zero and `depth_mm` matches `width * height`.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        let Some(expected) = (self.width as usize).checked_mul(self.height as usize) else {
            return false;
        };
        self.width > 0 && self.height > 0 && self.depth_mm.len() == expected
    }

    /// Reads depth in millimetres at `(x, y)`, returning `None` for out-of-bounds or `0`.
    #[must_use]
    pub fn get_mm(&self, x: u32, y: u32) -> Option<u16> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let d = *self
            .depth_mm
            .get(y as usize * self.width as usize + x as usize)?;
        (d > 0).then_some(d)
    }

    /// Nominal pinhole intrinsics `(fx, fy, cx, cy)` scaled to `(self.width, self.height)`.
    #[must_use]
    pub fn intrinsics(&self) -> (f64, f64, f64, f64) {
        let (base_fx, base_fy, base_w, base_h) = match self.sensor {
            SensorKind::KinectV2 => (365.0, 365.0, 512.0, 424.0),
            _ => (585.0, 585.0, 640.0, 480.0),
        };
        let fx = base_fx * f64::from(self.width) / base_w;
        let fy = base_fy * f64::from(self.height) / base_h;
        let cx = (f64::from(self.width) - 1.0) * 0.5;
        let cy = (f64::from(self.height) - 1.0) * 0.5;
        (fx, fy, cx, cy)
    }

    /// Back-projects pixel `(x, y)` into camera-space 3D millimetres `[X, Y, Z]`.
    #[must_use]
    pub fn back_project(&self, x: u32, y: u32) -> Option<[f64; 3]> {
        let z = f64::from(self.get_mm(x, y)?);
        let (fx, fy, cx, cy) = self.intrinsics();
        if fx <= 1e-6 || fy <= 1e-6 {
            return None;
        }
        let px = (f64::from(x) - cx) * z / fx;
        let py = (f64::from(y) - cy) * z / fy;
        Some([px, py, z])
    }
}

/// Accumulates up to 15 live depth frames and produces a noise-reduced temporal median snapshot.
#[derive(Debug, Default)]
pub struct DepthSnapshotAccumulator {
    width: u32,
    height: u32,
    sensor: SensorKind,
    frames: VecDeque<Vec<u16>>,
}

impl DepthSnapshotAccumulator {
    /// Pushes a depth frame into the rolling 15-frame temporal median buffer.
    /// Frames without `depth_mm` or with invalid dimensions are ignored.
    pub fn push(&mut self, frame: &DepthMaskFrame) {
        if !frame.is_valid() {
            return;
        }
        let Some(depth) = frame.depth_mm.as_ref() else {
            return;
        };
        if self.width != frame.width || self.height != frame.height || self.sensor != frame.sensor {
            self.clear();
            self.width = frame.width;
            self.height = frame.height;
            self.sensor = frame.sensor;
        }
        if self.frames.len() >= SNAPSHOT_MAX_FRAMES {
            self.frames.pop_front();
        }
        self.frames.push_back(depth.clone());
    }

    /// Computes the per-pixel temporal median ignoring `0`, requiring at least 3 valid samples
    /// per pixel. Returns `None` when fewer than 3 frames exist or no pixel survives.
    #[must_use]
    pub fn snapshot(&self, aligned_to_camera: bool) -> Option<MetricDepthMap> {
        if self.frames.len() < MIN_VALID_SAMPLES || self.width == 0 || self.height == 0 {
            return None;
        }
        let px = (self.width as usize).checked_mul(self.height as usize)?;
        let mut depth_mm = vec![0u16; px];
        let mut scratch = Vec::with_capacity(self.frames.len());
        let mut any_valid = false;
        for (i, out) in depth_mm.iter_mut().enumerate() {
            scratch.clear();
            for frame in &self.frames {
                if let Some(&v) = frame.get(i) {
                    if v > 0 {
                        scratch.push(v);
                    }
                }
            }
            if scratch.len() >= MIN_VALID_SAMPLES {
                let mid = scratch.len() / 2;
                let (_, &mut med, _) = scratch.select_nth_unstable(mid);
                *out = med;
                any_valid = true;
            }
        }
        any_valid.then_some(MetricDepthMap {
            width: self.width,
            height: self.height,
            depth_mm,
            sensor: self.sensor,
            aligned_to_camera,
        })
    }

    /// Clears all buffered depth frames.
    pub fn clear(&mut self) {
        self.width = 0;
        self.height = 0;
        self.frames.clear();
    }
}

/// Dominant flat wall plane in camera-space millimetres: `dot(normal, p) + d_mm = 0`.
/// `normal` points back toward the camera origin so `d_mm >= 0`, meaning positive signed
/// distance is proud of (in front of) the wall and negative is recessed behind it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WallPlane {
    /// Unit plane normal oriented toward the camera (`d_mm >= 0`).
    pub normal: [f64; 3],
    /// Signed offset in millimetres (positive perpendicular distance from origin to plane).
    pub d_mm: f64,
}

impl WallPlane {
    /// Signed distance in millimetres: positive = proud of wall (closer to camera),
    /// negative = recessed behind wall.
    #[must_use]
    pub fn off_wall_mm(&self, p: [f64; 3]) -> f64 {
        dot3(self.normal, p) + self.d_mm
    }

    /// Distance from the camera origin to the wall plane in metres.
    #[must_use]
    pub fn distance_m(&self) -> f32 {
        (self.d_mm.abs() / 1000.0) as f32
    }
}

/// Full metric depth analysis derived from a [`MetricDepthMap`].
#[derive(Debug, Clone, PartialEq)]
pub struct MetricDepthAnalysis {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// Perpendicular distance from the camera to the dominant wall plane in metres.
    pub wall_distance_m: f32,
    /// Fraction of pixels carrying valid non-zero depth (`0..=1`).
    pub valid_fraction: f32,
    /// Normalized relief field (`0` on/behind wall, `1` at `>= 500 mm` proud of wall).
    pub relief: Field,
    /// Binary mask (`0`/`255`) where valid neighbours jump by `>= 50 mm`.
    pub step_mask: Gray,
    /// Binary mask (`0`/`255`) where continuous depth (`< 45 mm`) folds by `>= 25 deg`.
    pub crease_mask: Gray,
    /// Binary mask (`0`/`255`) where surfaces stand `>= 80 mm` proud of the fitted wall.
    pub foreground_mask: Gray,
    /// Signed distance proud of the fitted wall plane in mm (`None` where depth is `0`).
    pub off_wall_mm: Vec<Option<f32>>,
}

/// Fits the dominant 3D wall plane in millimetres via deterministic RANSAC followed by
/// least-squares covariance refinement.
#[must_use]
pub fn fit_wall_plane(map: &MetricDepthMap) -> Option<WallPlane> {
    if !map.is_valid() {
        return None;
    }
    let total = map.depth_mm.len();
    let stride = (total / MAX_RANSAC_SAMPLES).max(1);
    let mut points = Vec::with_capacity(MAX_RANSAC_SAMPLES.min(total));
    for y in 0..map.height {
        for x in 0..map.width {
            let idx = y as usize * map.width as usize + x as usize;
            if !idx.is_multiple_of(stride) {
                continue;
            }
            if let Some(p) = map.back_project(x, y) {
                points.push(p);
            }
        }
    }
    if points.len() < 12 {
        return None;
    }
    let mut best_inliers = 0usize;
    let mut best_plane: Option<WallPlane> = None;
    let mut rng = 0x5EED_CAFE_1234_5678_u64;
    let n = points.len();
    for _ in 0..RANSAC_ITERS {
        let i0 = next_rand(&mut rng) % n;
        let i1 = next_rand(&mut rng) % n;
        let i2 = next_rand(&mut rng) % n;
        if i0 == i1 || i1 == i2 || i0 == i2 {
            continue;
        }
        let Some(cand) = plane_from_three(points[i0], points[i1], points[i2]) else {
            continue;
        };
        let inliers = points
            .iter()
            .filter(|&&p| cand.off_wall_mm(p).abs() <= PLANE_INLIER_MM)
            .count();
        if inliers > best_inliers {
            best_inliers = inliers;
            best_plane = Some(cand);
        }
    }
    let initial = best_plane?;
    let consensus: Vec<[f64; 3]> = points
        .into_iter()
        .filter(|&p| initial.off_wall_mm(p).abs() <= PLANE_INLIER_MM)
        .collect();
    if consensus.len() >= 3 {
        refine_plane_lsq(&consensus).or(Some(initial))
    } else {
        Some(initial)
    }
}

/// Computes step mask, crease mask, foreground mask, relief field, and per-pixel wall offsets
/// from a metric depth map.
#[must_use]
pub fn analyze(map: &MetricDepthMap) -> Option<MetricDepthAnalysis> {
    if !map.is_valid() {
        return None;
    }
    let plane = fit_wall_plane(map)?;
    let (w, h) = (map.width, map.height);
    let total = (w as usize) * (h as usize);
    let mut pts: Vec<Option<[f64; 3]>> = Vec::with_capacity(total);
    let mut off_wall_mm: Vec<Option<f32>> = Vec::with_capacity(total);
    let mut relief = Field::new(w, h);
    let mut foreground_mask = Gray::new(w, h);
    let mut valid_count = 0usize;

    for y in 0..h {
        for x in 0..w {
            let idx = y as usize * w as usize + x as usize;
            if let Some(p) = map.back_project(x, y) {
                valid_count += 1;
                let off = plane.off_wall_mm(p) as f32;
                pts.push(Some(p));
                off_wall_mm.push(Some(off));
                relief.data[idx] = (off.clamp(0.0, RELIEF_FULL_MM)) / RELIEF_FULL_MM;
                if off >= FOREGROUND_THRESHOLD_MM {
                    foreground_mask.data[idx] = 255;
                }
            } else {
                pts.push(None);
                off_wall_mm.push(None);
            }
        }
    }
    let step_mask = depth_steps(map);
    let crease_mask = depth_creases(map, &pts);
    let valid_fraction = if total == 0 {
        0.0
    } else {
        valid_count as f32 / total as f32
    };
    Some(MetricDepthAnalysis {
        width: w,
        height: h,
        wall_distance_m: plane.distance_m(),
        valid_fraction,
        relief,
        step_mask,
        crease_mask,
        foreground_mask,
        off_wall_mm,
    })
}

/// Marks pixels where any valid 4-neighbour differs in depth by at least `50 mm`.
#[must_use]
pub fn depth_steps(map: &MetricDepthMap) -> Gray {
    let (w, h) = (map.width, map.height);
    let mut out = Gray::new(w, h);
    if !map.is_valid() {
        return out;
    }
    for y in 0..h {
        for x in 0..w {
            let Some(z) = map.get_mm(x, y) else {
                continue;
            };
            let zf = f32::from(z);
            let mut is_step = false;
            for (dx, dy) in [(1i64, 0i64), (-1, 0), (0, 1), (0, -1)] {
                let (nx, ny) = (i64::from(x) + dx, i64::from(y) + dy);
                if nx < 0 || ny < 0 || nx >= i64::from(w) || ny >= i64::from(h) {
                    continue;
                }
                if let Some(nz) = map.get_mm(nx as u32, ny as u32) {
                    if (zf - f32::from(nz)).abs() >= STEP_THRESHOLD_MM {
                        is_step = true;
                        break;
                    }
                }
            }
            if is_step {
                out.set(x, y, 255);
            }
        }
    }
    out
}

/// Marks pixels whose 3D surface normal turns by at least `25 deg` against an adjacent valid
/// pixel (up to 2 px apart to catch central-difference-bridged corners) while depth stays
/// continuous (`< 45 mm`).
fn depth_creases(map: &MetricDepthMap, pts: &[Option<[f64; 3]>]) -> Gray {
    let (w, h) = (map.width, map.height);
    let mut out = Gray::new(w, h);
    if w < 3 || h < 3 {
        return out;
    }
    let normals = estimate_normals(map, pts);
    let cos_thresh = f64::from(CREASE_ANGLE_DEG).to_radians().cos();
    let wi = w as usize;
    for y in 0..h {
        for x in 0..w {
            let idx = y as usize * wi + x as usize;
            let (Some(n0), Some(z0)) = (normals[idx], map.get_mm(x, y)) else {
                continue;
            };
            for (dx, dy) in [(1u32, 0u32), (0, 1)] {
                let mut prev_z = z0;
                for step in 1..=2u32 {
                    let (nx, ny) = (x + dx * step, y + dy * step);
                    if nx >= w || ny >= h {
                        break;
                    }
                    let Some(z1) = map.get_mm(nx, ny) else {
                        break;
                    };
                    if (f32::from(prev_z) - f32::from(z1)).abs() >= CONTINUOUS_DEPTH_MM {
                        break;
                    }
                    prev_z = z1;
                    if let Some(n1) = normals[ny as usize * wi + nx as usize] {
                        if dot3(n0, n1) <= cos_thresh {
                            let (mx, my) = (x + dx * (step / 2), y + dy * (step / 2));
                            out.set(mx, my, 255);
                            if step == 1 {
                                out.set(nx, ny, 255);
                            }
                            break;
                        }
                    }
                }
            }
        }
    }
    out
}

/// Estimates per-pixel unit 3D surface normals using continuous one-sided/central differences
/// so normals never smear across step discontinuities.
fn estimate_normals(map: &MetricDepthMap, pts: &[Option<[f64; 3]>]) -> Vec<Option<[f64; 3]>> {
    let (w, h) = (map.width, map.height);
    let wi = w as usize;
    let mut normals = vec![None; pts.len()];
    let cont = f64::from(CONTINUOUS_DEPTH_MM);
    let get = |x: i64, y: i64| -> Option<[f64; 3]> {
        if x < 0 || y < 0 || x >= i64::from(w) || y >= i64::from(h) {
            return None;
        }
        pts[y as usize * wi + x as usize]
    };
    let smooth_delta =
        |p: [f64; 3], a: Option<[f64; 3]>, b: Option<[f64; 3]>| -> Option<[f64; 3]> {
            let a_ok = a.filter(|q| (q[2] - p[2]).abs() < cont);
            let b_ok = b.filter(|q| (q[2] - p[2]).abs() < cont);
            match (a_ok, b_ok) {
                (Some(q0), Some(q1)) => Some(sub3(q1, q0)),
                (None, Some(q1)) => Some(sub3(q1, p)),
                (Some(q0), None) => Some(sub3(p, q0)),
                (None, None) => None,
            }
        };
    for y in 0..h {
        for x in 0..w {
            let idx = y as usize * wi + x as usize;
            let Some(p) = pts[idx] else {
                continue;
            };
            let (xi, yi) = (i64::from(x), i64::from(y));
            let Some(dx) = smooth_delta(p, get(xi - 1, yi), get(xi + 1, yi)) else {
                continue;
            };
            let Some(dy) = smooth_delta(p, get(xi, yi - 1), get(xi, yi + 1)) else {
                continue;
            };
            let raw = cross3(dx, dy);
            let len = norm3(raw);
            if len > 1e-6 && len.is_finite() {
                let sign = if raw[2] > 0.0 { -1.0 } else { 1.0 };
                normals[idx] = Some([
                    raw[0] * sign / len,
                    raw[1] * sign / len,
                    raw[2] * sign / len,
                ]);
            }
        }
    }
    normals
}

fn plane_from_three(a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> Option<WallPlane> {
    let raw = cross3(sub3(b, a), sub3(c, a));
    let len = norm3(raw);
    if !len.is_finite() || len < 1e-3 {
        return None;
    }
    let mut normal = [raw[0] / len, raw[1] / len, raw[2] / len];
    let mut d_mm = -dot3(normal, a);
    if d_mm < 0.0 {
        normal = [-normal[0], -normal[1], -normal[2]];
        d_mm = -d_mm;
    }
    (normal[0].is_finite() && normal[1].is_finite() && normal[2].is_finite() && d_mm.is_finite())
        .then_some(WallPlane { normal, d_mm })
}

/// Refines a plane through `points` via centroid + 3x3 covariance smallest eigenvector (Jacobi).
fn refine_plane_lsq(points: &[[f64; 3]]) -> Option<WallPlane> {
    let inv = 1.0 / points.len() as f64;
    let mut mean = [0.0; 3];
    for p in points {
        mean[0] += p[0];
        mean[1] += p[1];
        mean[2] += p[2];
    }
    mean = [mean[0] * inv, mean[1] * inv, mean[2] * inv];
    let mut cov = [[0.0; 3]; 3];
    for p in points {
        let d = sub3(*p, mean);
        for r in 0..3 {
            for c in 0..3 {
                cov[r][c] += d[r] * d[c];
            }
        }
    }
    let mut normal = smallest_eigenvector_3x3(cov)?;
    let mut d_mm = -dot3(normal, mean);
    if d_mm < 0.0 {
        normal = [-normal[0], -normal[1], -normal[2]];
        d_mm = -d_mm;
    }
    (d_mm.is_finite() && norm3(normal) > 0.5).then_some(WallPlane { normal, d_mm })
}

fn smallest_eigenvector_3x3(mut a: [[f64; 3]; 3]) -> Option<[f64; 3]> {
    let mut v = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    for _ in 0..24 {
        let (p, q) = largest_off_diag(&a);
        if a[p][q].abs() < 1e-12 {
            break;
        }
        let tau = (a[q][q] - a[p][p]) / (2.0 * a[p][q]);
        let t = if tau >= 0.0 {
            1.0 / (tau + (1.0 + tau * tau).sqrt())
        } else {
            -1.0 / (-tau + (1.0 + tau * tau).sqrt())
        };
        let c = 1.0 / (1.0 + t * t).sqrt();
        let s = t * c;
        let app = a[p][p];
        let aqq = a[q][q];
        let apq = a[p][q];
        a[p][p] = c * c * app - 2.0 * s * c * apq + s * s * aqq;
        a[q][q] = s * s * app + 2.0 * s * c * apq + c * c * aqq;
        a[p][q] = 0.0;
        a[q][p] = 0.0;
        for r in 0..3 {
            if r != p && r != q {
                let arp = a[r][p];
                let arq = a[r][q];
                a[r][p] = c * arp - s * arq;
                a[p][r] = a[r][p];
                a[r][q] = s * arp + c * arq;
                a[q][r] = a[r][q];
            }
            let vrp = v[r][p];
            let vrq = v[r][q];
            v[r][p] = c * vrp - s * vrq;
            v[r][q] = s * vrp + c * vrq;
        }
    }
    let min_col = (0..3).min_by(|&i, &j| a[i][i].total_cmp(&a[j][j]))?;
    let vec = [v[0][min_col], v[1][min_col], v[2][min_col]];
    let len = norm3(vec);
    (len > 1e-9 && len.is_finite()).then_some([vec[0] / len, vec[1] / len, vec[2] / len])
}

fn largest_off_diag(a: &[[f64; 3]; 3]) -> (usize, usize) {
    let candidates = [(0, 1), (0, 2), (1, 2)];
    candidates
        .into_iter()
        .max_by(|&(p1, q1), &(p2, q2)| a[p1][q1].abs().total_cmp(&a[p2][q2].abs()))
        .unwrap_or((0, 1))
}

fn next_rand(state: &mut u64) -> usize {
    let mut x = *state;
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    *state = x;
    (x as usize) & 0x7FFF_FFFF
}

fn dot3(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn sub3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn norm3(a: [f64; 3]) -> f64 {
    dot3(a, a).sqrt()
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    fn map_from_fn(
        w: u32,
        h: u32,
        sensor: SensorKind,
        f: impl Fn(u32, u32) -> u16,
    ) -> MetricDepthMap {
        let mut depth_mm = Vec::with_capacity((w * h) as usize);
        for y in 0..h {
            for x in 0..w {
                depth_mm.push(f(x, y));
            }
        }
        MetricDepthMap {
            width: w,
            height: h,
            depth_mm,
            sensor,
            aligned_to_camera: true,
        }
    }

    #[test]
    fn accumulator_takes_temporal_median_and_requires_three_samples() {
        let mut acc = DepthSnapshotAccumulator::default();
        let make = |vals: Vec<u16>| DepthMaskFrame {
            width: 4,
            height: 2,
            silhouette: vec![0; 8],
            depth_mm: Some(vals),
            sensor: SensorKind::KinectV1,
            timestamp_ms: 0,
        };
        acc.push(&make(vec![2000, 2000, 0, 2000, 2000, 2000, 2000, 2000]));
        acc.push(&make(vec![2020, 0, 0, 2020, 2020, 2020, 2020, 2020]));
        assert!(acc.snapshot(true).is_none());
        acc.push(&make(vec![5000, 2010, 0, 2010, 2010, 2010, 2010, 2010]));
        let snap = acc.snapshot(true).expect("snapshot");
        assert_eq!(snap.depth_mm[0], 2020, "outlier suppressed by median");
        assert_eq!(snap.depth_mm[1], 0, "only 2 valid samples -> zero");
        assert_eq!(snap.depth_mm[2], 0, "all zeros -> zero");
        assert!(snap.aligned_to_camera);
        acc.clear();
        assert!(acc.snapshot(true).is_none());
    }

    #[test]
    fn detects_90_degree_room_corner_as_crease_without_step() {
        // Left 2/3 of frame is dominant flat wall at z = 2500 mm.
        // Right 1/3 turns 90 deg toward camera so depth shrinks smoothly along x.
        let (w, h) = (96u32, 72u32);
        let corner_x = 64u32;
        let map = map_from_fn(w, h, SensorKind::KinectV1, |x, _y| {
            let fx = 585.0 * f64::from(w) / 640.0;
            let cx = (f64::from(w) - 1.0) * 0.5;
            if x <= corner_x {
                2500
            } else {
                // Plane intersecting z=2500 at x=corner_x with normal tilted 90 deg (dz/dx = -1).
                let x_corner = (f64::from(corner_x) - cx) * 2500.0 / fx;
                let ray = (f64::from(x) - cx) / fx;
                let z = (2500.0 + x_corner) / (1.0 + ray);
                z.round().clamp(500.0, 5000.0) as u16
            }
        });
        let analysis = analyze(&map).expect("analysis");
        assert!((analysis.wall_distance_m - 2.5).abs() < 0.05);
        let crease_hits = (10..h - 10)
            .filter(|&y| (corner_x - 2..=corner_x + 2).any(|x| analysis.crease_mask.get(x, y) > 0))
            .count();
        assert!(
            crease_hits > 30,
            "expected corner crease, got {crease_hits}"
        );
        assert_eq!(analysis.step_mask.get(corner_x, h / 2), 0);
    }

    #[test]
    fn detects_protruding_shelf_foreground_and_steps() {
        let (w, h) = (80u32, 60u32);
        let map = map_from_fn(w, h, SensorKind::KinectV2, |x, y| {
            if (20..60).contains(&x) && (22..38).contains(&y) {
                2350 // 150 mm proud of wall
            } else {
                2500
            }
        });
        let analysis = analyze(&map).expect("analysis");
        assert!((analysis.wall_distance_m - 2.5).abs() < 0.03);
        assert_eq!(analysis.foreground_mask.get(40, 30), 255);
        assert_eq!(analysis.foreground_mask.get(5, 5), 0);
        assert_eq!(analysis.step_mask.get(20, 30), 255);
        assert_eq!(analysis.step_mask.get(40, 22), 255);
        let off = analysis.off_wall_mm[30 * w as usize + 40].expect("offset");
        assert!(off > 140.0 && off < 160.0, "off={off}");
        assert!(analysis.relief.get(40, 30) > 0.25);
    }

    #[test]
    fn detects_recessed_doorway_steps_without_foreground_mask() {
        let (w, h) = (80u32, 60u32);
        let map = map_from_fn(w, h, SensorKind::KinectV1, |x, y| {
            if (30..50).contains(&x) && (12..56).contains(&y) {
                2720 // 220 mm recessed behind wall
            } else {
                2500
            }
        });
        let analysis = analyze(&map).expect("analysis");
        assert_eq!(analysis.step_mask.get(30, 30), 255);
        assert_eq!(analysis.step_mask.get(50, 30), 255);
        assert_eq!(analysis.foreground_mask.get(40, 30), 0);
        let off = analysis.off_wall_mm[30 * w as usize + 40].expect("offset");
        assert!(off < -200.0, "recess should be negative: {off}");
    }

    #[test]
    fn flat_wall_poster_has_no_steps_creases_or_foreground() {
        let (w, h) = (80u32, 60u32);
        let map = map_from_fn(w, h, SensorKind::KinectV1, |_x, _y| 2500);
        let analysis = analyze(&map).expect("analysis");
        assert!((analysis.wall_distance_m - 2.5).abs() < 0.01);
        assert!((analysis.valid_fraction - 1.0).abs() < 1e-6);
        assert!(analysis.step_mask.data.iter().all(|&v| v == 0));
        assert!(analysis.crease_mask.data.iter().all(|&v| v == 0));
        assert!(analysis.foreground_mask.data.iter().all(|&v| v == 0));
        assert!(analysis.relief.data.iter().all(|&v| v < 0.02));
    }
}
