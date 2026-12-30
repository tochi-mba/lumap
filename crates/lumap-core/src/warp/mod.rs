//! Warps: the geometry that bends a flat source image onto a physical surface.
//!
//! Two warp types cover the vast majority of real shows:
//!
//! - [`Quad`]: a corner-pin. Four corners define a homography, so straight lines stay straight
//!   and texture is sampled perspective-correctly. Right for flat walls, boxes and screens.
//! - [`BezierMesh`]: a grid of bicubic Bezier patches. Right for curved screens, domes, columns
//!   and anything a quad cannot hug.
//!
//! Both tessellate into a [`WarpMesh`] of triangles in normalised output space with texture
//! coordinates in normalised source space; the renderer never needs to know which warp made it.

use crate::geom::{Homography, HomographyError, Vec2};
use serde::{Deserialize, Serialize};

/// Errors produced while building a warp.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum WarpError {
    /// The quad corners are degenerate.
    #[error(transparent)]
    Homography(#[from] HomographyError),
    /// A mesh dimension or control-point count is invalid.
    #[error("invalid mesh: {0}")]
    InvalidMesh(String),
}

/// A tessellated warp ready for upload to the GPU or for the software renderer.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct WarpMesh {
    /// Vertex positions in normalised output space.
    pub positions: Vec<Vec2>,
    /// Homogeneous texture coordinates `(u·q, v·q, q)` per vertex.
    ///
    /// For meshes `q` is always `1`. For quads `q` is the projective weight, so interpolating
    /// all three linearly across a triangle and dividing in the fragment shader gives exact
    /// perspective-correct sampling.
    pub texcoords: Vec<[f64; 3]>,
    /// Triangle list indices.
    pub indices: Vec<u32>,
}

impl WarpMesh {
    /// Number of triangles.
    pub fn triangle_count(&self) -> usize {
        self.indices.len() / 3
    }

    /// True when every vertex is finite and every triangle has positive (counter-clockwise in
    /// a y-down space) or zero area, i.e. the mesh never folds over itself.
    pub fn is_well_formed(&self) -> bool {
        if self.positions.len() != self.texcoords.len() {
            return false;
        }
        if !self.positions.iter().all(|p| p.is_finite()) {
            return false;
        }
        if !self
            .texcoords
            .iter()
            .all(|t| t.iter().all(|v| v.is_finite()))
        {
            return false;
        }
        self.indices.chunks_exact(3).all(|t| {
            let n = self.positions.len();
            let (i0, i1, i2) = (t[0] as usize, t[1] as usize, t[2] as usize);
            if i0 >= n || i1 >= n || i2 >= n {
                return false;
            }
            let (a, b, c) = (self.positions[i0], self.positions[i1], self.positions[i2]);
            (b - a).cross(c - a) >= -1e-12
        })
    }
}

/// Anything that can be tessellated into a [`WarpMesh`].
pub trait Warp {
    /// Tessellates with roughly `density` subdivisions per axis.
    fn tessellate(&self, density: u32) -> Result<WarpMesh, WarpError>;
}

/// Corner-pin warp. Corners are ordered top-left, top-right, bottom-right, bottom-left.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Quad {
    /// Destination corners in normalised output space.
    pub corners: [Vec2; 4],
}

impl Default for Quad {
    fn default() -> Self {
        Self::full_frame()
    }
}

impl Quad {
    /// A quad covering the whole output.
    pub fn full_frame() -> Self {
        Self {
            corners: [
                Vec2::new(0.0, 0.0),
                Vec2::new(1.0, 0.0),
                Vec2::new(1.0, 1.0),
                Vec2::new(0.0, 1.0),
            ],
        }
    }

    /// The homography this quad defines.
    pub fn homography(&self) -> Result<Homography, HomographyError> {
        Homography::unit_square_to(self.corners)
    }

    /// Moves one corner. Index order matches [`Quad::corners`].
    pub fn set_corner(&mut self, index: usize, p: Vec2) {
        if let Some(c) = self.corners.get_mut(index) {
            *c = p;
        }
    }

    /// Centroid of the four corners.
    pub fn centroid(&self) -> Vec2 {
        self.corners
            .iter()
            .fold(Vec2::ZERO, |acc, c| acc + *c)
            .scale(0.25)
    }
}

impl Warp for Quad {
    /// A quad needs only two triangles because the homogeneous texture coordinates carry the
    /// perspective; `density` is ignored.
    fn tessellate(&self, _density: u32) -> Result<WarpMesh, WarpError> {
        let h = self.homography()?;
        let inv = h.inverse_matrix();
        // Texture coordinate at each destination corner, expressed homogeneously so the GPU can
        // interpolate 1/w. We take the inverse map of each corner, which yields (u, v, 1) scaled
        // by the projective weight at that corner.
        // H⁻¹·c = H⁻¹·(H·s)/w = s/w, so the inverse map of each destination corner is exactly
        // (u/w, v/w, 1/w): the triple a rasteriser interpolates linearly for perspective-correct
        // sampling. All four weights share a sign for a convex quad; flip the lot if negative.
        let mut texcoords: Vec<[f64; 3]> = self
            .corners
            .iter()
            .map(|c| inv.apply_homogeneous(*c))
            .collect();
        let sign = texcoords[0][2].signum();
        for t in &mut texcoords {
            if t[2].abs() < 1e-12 || !t[2].is_finite() || t[2] * sign <= 0.0 {
                return Err(WarpError::Homography(HomographyError::Degenerate));
            }
            for v in t.iter_mut() {
                *v *= sign;
            }
        }
        Ok(WarpMesh {
            positions: self.corners.to_vec(),
            texcoords,
            indices: vec![0, 1, 2, 0, 2, 3],
        })
    }
}

/// A grid of bicubic Bezier patches.
///
/// `cols × rows` patches have `(3·cols + 1) × (3·rows + 1)` control points, stored row-major
/// from the top-left. Control points on patch boundaries are shared, so moving one moves the
/// edge of both neighbours and the surface stays C0 continuous.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BezierMesh {
    /// Patches across.
    pub cols: u32,
    /// Patches down.
    pub rows: u32,
    /// Control points in normalised output space, row-major.
    pub control_points: Vec<Vec2>,
}

impl BezierMesh {
    /// Maximum patches per axis; keeps the control net draggable and the tessellation bounded.
    pub const MAX_PATCHES: u32 = 16;

    /// Builds a flat, full-frame mesh of `cols × rows` patches.
    pub fn flat(cols: u32, rows: u32) -> Result<Self, WarpError> {
        Self::validate_dims(cols, rows)?;
        let (w, h) = (3 * cols + 1, 3 * rows + 1);
        let mut control_points = Vec::with_capacity((w * h) as usize);
        for j in 0..h {
            for i in 0..w {
                control_points.push(Vec2::new(
                    f64::from(i) / f64::from(w - 1),
                    f64::from(j) / f64::from(h - 1),
                ));
            }
        }
        Ok(Self {
            cols,
            rows,
            control_points,
        })
    }

    fn validate_dims(cols: u32, rows: u32) -> Result<(), WarpError> {
        if cols == 0 || rows == 0 {
            return Err(WarpError::InvalidMesh(
                "cols and rows must be at least 1".into(),
            ));
        }
        if cols > Self::MAX_PATCHES || rows > Self::MAX_PATCHES {
            return Err(WarpError::InvalidMesh(format!(
                "cols and rows must be at most {}",
                Self::MAX_PATCHES
            )));
        }
        Ok(())
    }

    /// Checks dimensions and control-point count agree and all points are finite.
    pub fn validate(&self) -> Result<(), WarpError> {
        Self::validate_dims(self.cols, self.rows)?;
        let expected = ((3 * self.cols + 1) * (3 * self.rows + 1)) as usize;
        if self.control_points.len() != expected {
            return Err(WarpError::InvalidMesh(format!(
                "expected {expected} control points for {}x{} patches, found {}",
                self.cols,
                self.rows,
                self.control_points.len()
            )));
        }
        if !self.control_points.iter().all(|p| p.is_finite()) {
            return Err(WarpError::InvalidMesh("control point is not finite".into()));
        }
        Ok(())
    }

    /// Control points per row.
    pub fn width(&self) -> u32 {
        3 * self.cols + 1
    }

    /// Control points per column.
    pub fn height(&self) -> u32 {
        3 * self.rows + 1
    }

    /// Control point at grid coordinates.
    pub fn point(&self, i: u32, j: u32) -> Option<Vec2> {
        if i >= self.width() || j >= self.height() {
            return None;
        }
        self.control_points
            .get((j * self.width() + i) as usize)
            .copied()
    }

    /// Moves a control point. Out-of-range coordinates are ignored.
    pub fn set_point(&mut self, i: u32, j: u32, p: Vec2) {
        if i < self.width() && j < self.height() {
            let idx = (j * self.width() + i) as usize;
            if let Some(slot) = self.control_points.get_mut(idx) {
                *slot = p;
            }
        }
    }

    /// The four outer corner control points `[top_left, top_right, bottom_right, bottom_left]`,
    /// preserving the mesh's perimeter when converting back to a four-corner [`Quad`].
    #[must_use]
    pub fn outer_quad(&self) -> Quad {
        let max_i = self.width().saturating_sub(1);
        let max_j = self.height().saturating_sub(1);
        let fallback = Quad::default();
        Quad {
            corners: [
                self.point(0, 0).unwrap_or(fallback.corners[0]),
                self.point(max_i, 0).unwrap_or(fallback.corners[1]),
                self.point(max_i, max_j).unwrap_or(fallback.corners[2]),
                self.point(0, max_j).unwrap_or(fallback.corners[3]),
            ],
        }
    }

    /// Evaluates the surface at `(u, v)` in `[0,1]²` of the whole mesh.
    pub fn evaluate(&self, u: f64, v: f64) -> Vec2 {
        if self.cols == 0 || self.rows == 0 || !u.is_finite() || !v.is_finite() {
            return Vec2::ZERO;
        }
        let u = u.clamp(0.0, 1.0);
        let v = v.clamp(0.0, 1.0);
        let su = u * f64::from(self.cols);
        let sv = v * f64::from(self.rows);
        let pi = (su.floor() as u32).min(self.cols - 1);
        let pj = (sv.floor() as u32).min(self.rows - 1);
        let (tu, tv) = (su - f64::from(pi), sv - f64::from(pj));
        let bu = bernstein(tu);
        let bv = bernstein(tv);
        let mut out = Vec2::ZERO;
        for (b, dj) in bv.iter().zip(0..4u32) {
            for (a, di) in bu.iter().zip(0..4u32) {
                let p = self.point(3 * pi + di, 3 * pj + dj).unwrap_or_default();
                out = out + p.scale(a * b);
            }
        }
        out
    }

    /// Resamples this mesh onto `new_cols` by `new_rows` patches while keeping its shape.
    ///
    /// Integer subdivisions (`2 -> 4`, `1 -> 3`) are exact via de Casteljau blossom. Other
    /// sizes fit each patch in closed form with exact boundary corners so C0 continuity is kept
    /// and flat or single-cubic shapes stay unchanged.
    pub fn resample(&self, new_cols: u32, new_rows: u32) -> Result<Self, WarpError> {
        self.validate()?;
        Self::validate_dims(new_cols, new_rows)?;
        if new_cols == self.cols && new_rows == self.rows {
            return Ok(self.clone());
        }
        let w = self.width() as usize;
        let h = self.height() as usize;
        let nw = (3 * new_cols + 1) as usize;
        let nh = (3 * new_rows + 1) as usize;
        // Separable tensor-product resample: rows along u first, then columns along v.
        let mut mid = Vec::with_capacity(nw * h);
        for j in 0..h {
            let row = &self.control_points[j * w..(j + 1) * w];
            mid.extend(resample_curve_1d(row, self.cols, new_cols));
        }
        let mut out = vec![Vec2::ZERO; nw * nh];
        let mut col = Vec::with_capacity(h);
        for i in 0..nw {
            col.clear();
            for j in 0..h {
                col.push(mid[j * nw + i]);
            }
            let resampled = resample_curve_1d(&col, self.rows, new_rows);
            for (j, p) in resampled.into_iter().enumerate() {
                out[j * nw + i] = p;
            }
        }
        Ok(Self {
            cols: new_cols,
            rows: new_rows,
            control_points: out,
        })
    }
}

/// Cubic Bernstein basis at `t`.
fn bernstein(t: f64) -> [f64; 4] {
    let s = 1.0 - t;
    [s * s * s, 3.0 * s * s * t, 3.0 * s * t * t, t * t * t]
}

/// De Casteljau polar form (blossom) of a cubic Bezier segment at `(a, b, c)`.
fn blossom(p: [Vec2; 4], a: f64, b: f64, c: f64) -> Vec2 {
    let r0 = p[0].lerp(p[1], a);
    let r1 = p[1].lerp(p[2], a);
    let r2 = p[2].lerp(p[3], a);
    let s0 = r0.lerp(r1, b);
    let s1 = r1.lerp(r2, b);
    s0.lerp(s1, c)
}

/// Evaluates a 1D piecewise cubic Bezier curve with `m` segments at `u` in `[0, 1]`.
fn eval_1d(pts: &[Vec2], m: u32, u: f64) -> Vec2 {
    let s = u.clamp(0.0, 1.0) * f64::from(m);
    let seg = (s.floor() as u32).min(m - 1);
    let b = bernstein(s - f64::from(seg));
    let base = (3 * seg) as usize;
    pts[base].scale(b[0])
        + pts[base + 1].scale(b[1])
        + pts[base + 2].scale(b[2])
        + pts[base + 3].scale(b[3])
}

/// Fits interior control points `(q1, q2)` on `[a, b]` by closed-form 2x2 least squares with
/// locked endpoints `(q0, q3)`.
fn fit_segment_1d(pts: &[Vec2], m: u32, a: f64, b: f64, q0: Vec2, q3: Vec2) -> (Vec2, Vec2) {
    const STEPS: usize = 8;
    let (mut a11, mut a12, mut a22) = (0.0, 0.0, 0.0);
    let (mut rhs1, mut rhs2) = (Vec2::ZERO, Vec2::ZERO);
    for r in 1..STEPS {
        let t = r as f64 / STEPS as f64;
        let bt = bernstein(t);
        let u = a + (b - a) * t;
        let residual = eval_1d(pts, m, u) - q0.scale(bt[0]) - q3.scale(bt[3]);
        a11 += bt[1] * bt[1];
        a12 += bt[1] * bt[2];
        a22 += bt[2] * bt[2];
        rhs1 = rhs1 + residual.scale(bt[1]);
        rhs2 = rhs2 + residual.scale(bt[2]);
    }
    let det = a11 * a22 - a12 * a12;
    if det.abs() <= 1e-18 {
        return (q0.lerp(q3, 1.0 / 3.0), q0.lerp(q3, 2.0 / 3.0));
    }
    let inv = 1.0 / det;
    let q1 = (rhs1.scale(a22) - rhs2.scale(a12)).scale(inv);
    let q2 = (rhs2.scale(a11) - rhs1.scale(a12)).scale(inv);
    (q1, q2)
}

/// Resamples a 1D piecewise cubic Bezier curve from `m` segments to `new_m` segments.
fn resample_curve_1d(pts: &[Vec2], m: u32, new_m: u32) -> Vec<Vec2> {
    if new_m == m {
        return pts.to_vec();
    }
    let mut out = vec![Vec2::ZERO; (3 * new_m + 1) as usize];
    if new_m.is_multiple_of(m) {
        let ratio = new_m / m;
        for s in 0..new_m {
            let seg = (3 * (s / ratio)) as usize;
            let p = [pts[seg], pts[seg + 1], pts[seg + 2], pts[seg + 3]];
            let sub = s % ratio;
            let t0 = f64::from(sub) / f64::from(ratio);
            let t1 = f64::from(sub + 1) / f64::from(ratio);
            let base = (3 * s) as usize;
            if s == 0 {
                out[0] = blossom(p, t0, t0, t0);
            }
            out[base + 1] = blossom(p, t0, t0, t1);
            out[base + 2] = blossom(p, t0, t1, t1);
            out[base + 3] = blossom(p, t1, t1, t1);
        }
        return out;
    }
    out[0] = eval_1d(pts, m, 0.0);
    for s in 0..new_m {
        let a = f64::from(s) / f64::from(new_m);
        let b = f64::from(s + 1) / f64::from(new_m);
        let base = (3 * s) as usize;
        let q0 = out[base];
        let q3 = eval_1d(pts, m, b);
        let (q1, q2) = fit_segment_1d(pts, m, a, b, q0, q3);
        out[base + 1] = q1;
        out[base + 2] = q2;
        out[base + 3] = q3;
    }
    out
}

impl Warp for BezierMesh {
    fn tessellate(&self, density: u32) -> Result<WarpMesh, WarpError> {
        self.validate()?;
        let density = density.clamp(1, 64);
        let nx = self.cols * density;
        let ny = self.rows * density;
        let mut positions = Vec::with_capacity(((nx + 1) * (ny + 1)) as usize);
        let mut texcoords = Vec::with_capacity(positions.capacity());
        for j in 0..=ny {
            for i in 0..=nx {
                let u = f64::from(i) / f64::from(nx);
                let v = f64::from(j) / f64::from(ny);
                positions.push(self.evaluate(u, v));
                texcoords.push([u, v, 1.0]);
            }
        }
        let mut indices = Vec::with_capacity((nx * ny * 6) as usize);
        for j in 0..ny {
            for i in 0..nx {
                let a = j * (nx + 1) + i;
                let b = a + 1;
                let c = a + nx + 1;
                let d = c + 1;
                indices.extend_from_slice(&[a, b, d, a, d, c]);
            }
        }
        Ok(WarpMesh {
            positions,
            texcoords,
            indices,
        })
    }
}

/// Either warp kind, as stored in a project.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum WarpKind {
    /// Corner-pin.
    Quad(Quad),
    /// Bezier mesh.
    Bezier(BezierMesh),
}

impl Default for WarpKind {
    fn default() -> Self {
        Self::Quad(Quad::full_frame())
    }
}

impl Warp for WarpKind {
    fn tessellate(&self, density: u32) -> Result<WarpMesh, WarpError> {
        match self {
            Self::Quad(q) => q.tessellate(density),
            Self::Bezier(b) => b.tessellate(density),
        }
    }
}

impl WarpKind {
    /// The four outer corners: a quad's own, or a mesh's corner control points.
    #[must_use]
    pub fn outer_corners(&self) -> [Vec2; 4] {
        match self {
            Self::Quad(q) => q.corners,
            Self::Bezier(b) => b.outer_quad().corners,
        }
    }

    /// All control points (corners or mesh points), in storage order.
    pub fn points(&self) -> Vec<Vec2> {
        match self {
            Self::Quad(q) => q.corners.to_vec(),
            Self::Bezier(b) => b.control_points.clone(),
        }
    }

    /// Applies `f` to every control point.
    #[must_use]
    pub fn map_points(&self, f: impl Fn(Vec2) -> Vec2) -> Self {
        match self {
            Self::Quad(q) => Self::Quad(Quad {
                corners: q.corners.map(f),
            }),
            Self::Bezier(b) => Self::Bezier(BezierMesh {
                cols: b.cols,
                rows: b.rows,
                control_points: b.control_points.iter().map(|p| f(*p)).collect(),
            }),
        }
    }

    /// Maps a surface-local coordinate `uv` in `[0, 1]^2` into normalised output space.
    #[must_use]
    pub fn uv_to_output(&self, uv: Vec2) -> Vec2 {
        match self {
            Self::Quad(q) => q.homography().ok().and_then(|h| h.map(uv)).unwrap_or(uv),
            Self::Bezier(b) => b.evaluate(uv.x, uv.y),
        }
    }

    /// Unmaps a normalised output point `p` into surface-local UV space `[0, 1]^2`.
    #[must_use]
    pub fn output_to_uv(&self, p: Vec2) -> Option<Vec2> {
        match self {
            Self::Quad(q) => q.homography().ok().and_then(|h| h.unmap(p)),
            Self::Bezier(b) => {
                b.validate().ok()?;
                let n = 16;
                let (mut best_u, mut best_v) = (0.5, 0.5);
                let mut best_d2 = f64::INFINITY;
                for j in 0..=n {
                    let v = f64::from(j) / f64::from(n);
                    for i in 0..=n {
                        let u = f64::from(i) / f64::from(n);
                        let q = b.evaluate(u, v);
                        let diff = q - p;
                        let d2 = diff.dot(diff);
                        if d2 < best_d2 {
                            best_d2 = d2;
                            best_u = u;
                            best_v = v;
                        }
                    }
                }
                let mut step = 0.5 / f64::from(n);
                for _ in 0..14 {
                    for (du, dv) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
                        let u = (best_u + du * step).clamp(0.0, 1.0);
                        let v = (best_v + dv * step).clamp(0.0, 1.0);
                        let q = b.evaluate(u, v);
                        let diff = q - p;
                        let d2 = diff.dot(diff);
                        if d2 < best_d2 {
                            best_d2 = d2;
                            best_u = u;
                            best_v = v;
                        }
                    }
                    step *= 0.5;
                }
                Some(Vec2::new(best_u, best_v))
            }
        }
    }

    /// Centre of the control points' bounding box.
    pub fn centre(&self) -> Vec2 {
        let pts = self.points();
        if pts.is_empty() {
            return Vec2::new(0.5, 0.5);
        }
        let (mut min, mut max) = (pts[0], pts[0]);
        for p in &pts {
            min = Vec2::new(min.x.min(p.x), min.y.min(p.y));
            max = Vec2::new(max.x.max(p.x), max.y.max(p.y));
        }
        min.lerp(max, 0.5)
    }

    /// Mirrors left to right about the centre, keeping winding by swapping corner roles.
    #[must_use]
    pub fn flip_horizontal(&self) -> Self {
        let c = self.centre();
        let flipped = self.map_points(|p| Vec2::new(2.0 * c.x - p.x, p.y));
        flipped.reorder_after_flip(true)
    }

    /// Mirrors top to bottom about the centre.
    #[must_use]
    pub fn flip_vertical(&self) -> Self {
        let c = self.centre();
        let flipped = self.map_points(|p| Vec2::new(p.x, 2.0 * c.y - p.y));
        flipped.reorder_after_flip(false)
    }

    /// Rotates the geometry a quarter turn clockwise about its centre, in output pixels, so
    /// that `aspect` (output width over height) keeps the shape undistorted.
    #[must_use]
    pub fn rotate_quarter(&self, aspect: f64) -> Self {
        let c = self.centre();
        let a = if aspect.is_finite() && aspect > 0.0 {
            aspect
        } else {
            1.0
        };
        self.map_points(|p| {
            // Work in a square space so the turn is a true rotation on the projector.
            let dx = (p.x - c.x) * a;
            let dy = p.y - c.y;
            Vec2::new(c.x - dy / a, c.y + dx)
        })
    }

    /// Moves the geometry so its centre sits at `(0.5, 0.5)`.
    #[must_use]
    pub fn centred(&self) -> Self {
        let c = self.centre();
        let d = Vec2::new(0.5 - c.x, 0.5 - c.y);
        self.map_points(|p| p + d)
    }

    /// A full-frame quad shrunk to the largest rectangle with the source's aspect, centred.
    /// `source_aspect` and `output_aspect` are width over height.
    #[must_use]
    pub fn fit_aspect(source_aspect: f64, output_aspect: f64) -> Self {
        let (sa, oa) = (source_aspect.max(1e-6), output_aspect.max(1e-6));
        let (w, h) = if sa > oa {
            (1.0, oa / sa)
        } else {
            (sa / oa, 1.0)
        };
        let (x0, y0) = ((1.0 - w) / 2.0, (1.0 - h) / 2.0);
        Self::Quad(Quad {
            corners: [
                Vec2::new(x0, y0),
                Vec2::new(x0 + w, y0),
                Vec2::new(x0 + w, y0 + h),
                Vec2::new(x0, y0 + h),
            ],
        })
    }

    /// After mirroring, corners 0/1 and 2/3 (or 0/3 and 1/2) have swapped sides; swap them
    /// back so the texture is mirrored rather than the quad folded inside out.
    fn reorder_after_flip(self, horizontal: bool) -> Self {
        match self {
            Self::Quad(mut q) => {
                if horizontal {
                    q.corners.swap(0, 1);
                    q.corners.swap(2, 3);
                } else {
                    q.corners.swap(0, 3);
                    q.corners.swap(1, 2);
                }
                Self::Quad(q)
            }
            // A mesh whose points do not fit its size (a damaged file) is left as it is.
            Self::Bezier(b) if b.validate().is_err() => Self::Bezier(b),
            Self::Bezier(mut b) => {
                let (w, h) = (b.width() as usize, b.height() as usize);
                let mut pts = b.control_points.clone();
                for j in 0..h {
                    for i in 0..w {
                        let (si, sj) = if horizontal {
                            (w - 1 - i, j)
                        } else {
                            (i, h - 1 - j)
                        };
                        pts[j * w + i] = b.control_points[sj * w + si];
                    }
                }
                b.control_points = pts;
                Self::Bezier(b)
            }
        }
    }

    /// Converts a quad into an equivalent flat Bezier mesh of the given size, or returns the
    /// mesh unchanged. Useful when a user upgrades a surface from corner-pin to mesh.
    pub fn to_bezier(&self, cols: u32, rows: u32) -> Result<BezierMesh, WarpError> {
        match self {
            Self::Bezier(b) => Ok(b.clone()),
            Self::Quad(q) => {
                let h = q.homography()?;
                let mut mesh = BezierMesh::flat(cols, rows)?;
                for p in &mut mesh.control_points {
                    *p = h.map(*p).ok_or(HomographyError::Degenerate)?;
                }
                let (mi, mj) = (mesh.width() - 1, mesh.height() - 1);
                mesh.set_point(0, 0, q.corners[0]);
                mesh.set_point(mi, 0, q.corners[1]);
                mesh.set_point(mi, mj, q.corners[2]);
                mesh.set_point(0, mj, q.corners[3]);
                Ok(mesh)
            }
        }
    }
}

#[cfg(test)]
mod tests;
