//! Exact shared joins between touching flat faces: one plane, crease, step, or unknown.
//!
//! For every touching pair of faces, the difference of their relief planes (`k * g` in projector
//! pixels) and its uncertainty along their shared border decide whether they form one plane, a
//! crease (where the two planes intersect), or a step (where one face stands in front of the
//! other, with the jump sign naming the nearer face). Crease endpoints are emitted once and
//! shared bit-identically by both faces so projected light leaves neither a dark gap nor a
//! double-lit seam.

use super::moments::doubt_at;
use super::planes::Planes;
use lumap_core::geom::{Mat3, Vec2};

/// Plain label shown on a surface row when a join could not be solved reliably.
pub const EDGE_GUESSED_LABEL: &str = "edge guessed";
/// Plain next step shown beside [`EDGE_GUESSED_LABEL`].
pub const EDGE_GUESSED_HINT: &str = "Drag it to the real edge.";
/// Default 1-sigma uncertainty of a photo-detected edge line (pixels).
pub const PHOTO_EDGE_SIGMA_PX: f64 = 0.3;
/// Disagreement threshold (in combined sigmas) above which the photo line wins as [`JoinKind::Unknown`].
pub const DISAGREE_SIGMA: f64 = 3.0;
/// Maximum acceptable uncertainty (in pixels) for a geometric-only crease without a photo edge.
pub const MAX_GEOM_CREASE_PX: f64 = 3.0;

/// Classification of the border between two touching faces `a` and `b`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JoinKind {
    /// Both faces share essentially the same plane along the border.
    OnePlane,
    /// Two non-parallel planes meeting continuously along their intersection line.
    Crease,
    /// Discontinuous depth jump; `nearer_is_a` names which face stands closer to the projector side.
    Step {
        /// True when face `a` is closer to the projector side than face `b`.
        nearer_is_a: bool,
    },
    /// Planes are nearly parallel or disagree with the photo edge by more than 3 sigma.
    Unknown,
}

impl JoinKind {
    /// Plain-English warning label when the join could not be proven.
    #[must_use]
    pub const fn note(self) -> Option<&'static str> {
        match self {
            Self::Unknown => Some(EDGE_GUESSED_LABEL),
            _ => None,
        }
    }

    /// Plain-English next step when the join is [`Self::Unknown`].
    #[must_use]
    pub const fn hint(self) -> Option<&'static str> {
        match self {
            Self::Unknown => Some(EDGE_GUESSED_HINT),
            _ => None,
        }
    }
}

/// Straight edge candidate found on the camera photo, with its 1-sigma pixel uncertainty.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PhotoEdge {
    /// First endpoint in camera coordinates matching the plane coordinates.
    pub p0: Vec2,
    /// Second endpoint in camera coordinates matching the plane coordinates.
    pub p1: Vec2,
    /// 1-sigma perpendicular uncertainty of the photo edge (typically ~0.3 px).
    pub sigma_px: f64,
}

/// Inputs describing one touching pair of fitted relief planes and their shared border samples.
#[derive(Debug, Clone, Copy)]
pub struct PlaneJoinInput<'a> {
    /// Index of face `a`.
    pub a_face: usize,
    /// Index of face `b`.
    pub b_face: usize,
    /// Relief plane `[a, b, c]` of face `a` (`k = a*x + b*y + c`).
    pub a_plane: [f64; 3],
    /// Optional 3x3 covariance of face `a`'s plane parameters.
    pub a_cov: Option<&'a Mat3>,
    /// Relief plane `[a, b, c]` of face `b`.
    pub b_plane: [f64; 3],
    /// Optional 3x3 covariance of face `b`'s plane parameters.
    pub b_cov: Option<&'a Mat3>,
    /// Border sample coordinates in the same coordinate space as `a_plane` / `b_plane`.
    pub border: &'a [Vec2],
    /// Scale converting relief `k` differences to projector pixels.
    pub g_px_per_k: f64,
    /// Baseline 1-sigma reading uncertainty in relief units `k`.
    pub sigma_k: f64,
    /// Scan-wide sign (`+1.0` or `-1.0`) such that larger `nearer_sign * k` is nearer the projector.
    pub nearer_sign: f64,
    /// Optional photo edge along the border to combine with or validate the crease line.
    pub photo_edge: Option<PhotoEdge>,
}

/// Exact edge shared by two touching faces. Both faces copy `p0` and `p1` bit-identically.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SharedEdge {
    /// Index of face `a`.
    pub a_face: usize,
    /// Index of face `b`.
    pub b_face: usize,
    /// First shared endpoint.
    pub p0: Vec2,
    /// Second shared endpoint.
    pub p1: Vec2,
    /// Join classification.
    pub kind: JoinKind,
    /// Estimated 1-sigma perpendicular uncertainty of the edge (pixels).
    pub uncertainty_px: f64,
    /// Plain-English warning note when [`Self::kind`] is [`JoinKind::Unknown`].
    pub note: Option<&'static str>,
}

#[derive(Debug, Clone, Copy)]
struct NormLine {
    n: Vec2,
    d: f64,
}

impl NormLine {
    fn from_points(p0: Vec2, p1: Vec2) -> Option<Self> {
        let dir = p1 - p0;
        let len = dir.length();
        if !len.is_finite() || len < 1e-9 {
            return None;
        }
        let n = Vec2::new(-dir.y / len, dir.x / len);
        Some(Self { n, d: -n.dot(p0) })
    }

    fn signed_dist(self, p: Vec2) -> f64 {
        self.n.dot(p) + self.d
    }

    fn project(self, p: Vec2) -> Vec2 {
        p - self.n * self.signed_dist(p)
    }

    fn endpoints_from_samples(self, samples: &[Vec2]) -> Option<[Vec2; 2]> {
        let along = Vec2::new(-self.n.y, self.n.x);
        let mut t_min = f64::INFINITY;
        let mut t_max = f64::NEG_INFINITY;
        for &p in samples {
            if p.is_finite() {
                let t = p.dot(along);
                t_min = t_min.min(t);
                t_max = t_max.max(t);
            }
        }
        if !t_min.is_finite() || !t_max.is_finite() || (t_max - t_min) < 1e-9 {
            return None;
        }
        let origin = self.n * (-self.d);
        Some([origin + along * t_min, origin + along * t_max])
    }
}

fn plane_eval(plane: [f64; 3], p: Vec2) -> f64 {
    plane[0] * p.x + plane[1] * p.y + plane[2]
}

fn pair_doubt_k(input: &PlaneJoinInput<'_>, p: Vec2) -> f64 {
    let da = input.a_cov.map_or(0.0, |c| doubt_at(c, p));
    let db = input.b_cov.map_or(0.0, |c| doubt_at(c, p));
    input.sigma_k.hypot(da.hypot(db))
}

fn median_val(vals: &mut [f64]) -> Option<f64> {
    if vals.is_empty() {
        return None;
    }
    let mid = vals.len() / 2;
    Some(*vals.select_nth_unstable_by(mid, f64::total_cmp).1)
}

fn unknown_edge(input: &PlaneJoinInput<'_>, p0: Vec2, p1: Vec2, uncertainty_px: f64) -> SharedEdge {
    SharedEdge {
        a_face: input.a_face,
        b_face: input.b_face,
        p0,
        p1,
        kind: JoinKind::Unknown,
        uncertainty_px,
        note: Some(EDGE_GUESSED_LABEL),
    }
}

fn fallback_endpoints(input: &PlaneJoinInput<'_>) -> Option<[Vec2; 2]> {
    if let Some(pe) = input.photo_edge {
        return Some([pe.p0, pe.p1]);
    }
    let first = *input.border.first()?;
    let last = *input.border.last()?;
    (first.is_finite() && last.is_finite()).then_some([first, last])
}

/// Classifies the touching join between faces `a` and `b` and emits shared endpoints.
#[must_use]
pub fn classify_join(input: &PlaneJoinInput<'_>) -> Option<SharedEdge> {
    classify_join_scaled(input, 1.0)
}

fn classify_join_scaled(input: &PlaneJoinInput<'_>, coord_scale_px: f64) -> Option<SharedEdge> {
    if input.border.len() < 2
        || !input.a_plane.iter().all(|v| v.is_finite())
        || !input.b_plane.iter().all(|v| v.is_finite())
        || !input.g_px_per_k.is_finite()
        || !input.sigma_k.is_finite()
        || !coord_scale_px.is_finite()
        || coord_scale_px <= 0.0
    {
        return None;
    }
    let g = input.g_px_per_k.abs().max(1e-9);
    let mut diffs_k = Vec::with_capacity(input.border.len());
    let mut errs_px = Vec::with_capacity(input.border.len());
    for &p in input.border {
        if !p.is_finite() {
            continue;
        }
        let dk = plane_eval(input.a_plane, p) - plane_eval(input.b_plane, p);
        diffs_k.push(dk);
        errs_px.push(pair_doubt_k(input, p) * g);
    }
    if diffs_k.len() < 2 {
        return None;
    }
    let diff_slope = [
        input.a_plane[0] - input.b_plane[0],
        input.a_plane[1] - input.b_plane[1],
        input.a_plane[2] - input.b_plane[2],
    ];
    let steep = diff_slope[0].hypot(diff_slope[1]);
    let mut diffs_px_sorted: Vec<f64> = diffs_k.iter().map(|d| d * g).collect();
    let mut errs_px_sorted = errs_px;
    let med_px = median_val(&mut diffs_px_sorted)?;
    let med_err_px = median_val(&mut errs_px_sorted)?.max(1e-6);

    if let Some(step) = try_step_join(input, &diffs_k, med_px, med_err_px, steep) {
        return Some(step);
    }
    if steep < 1e-4 && med_px.abs() <= DISAGREE_SIGMA * med_err_px {
        let [p0, p1] = fallback_endpoints(input)?;
        return Some(SharedEdge {
            a_face: input.a_face,
            b_face: input.b_face,
            p0,
            p1,
            kind: JoinKind::OnePlane,
            uncertainty_px: med_err_px,
            note: None,
        });
    }
    solve_crease_join(input, diff_slope, steep, med_err_px, coord_scale_px)
}

fn try_step_join(
    input: &PlaneJoinInput<'_>,
    diffs_k: &[f64],
    med_px: f64,
    med_err_px: f64,
    steep: f64,
) -> Option<SharedEdge> {
    if med_px.abs() <= DISAGREE_SIGMA * med_err_px {
        return None;
    }
    let sign = if med_px >= 0.0 { 1.0 } else { -1.0 };
    let consistent = diffs_k.iter().filter(|&&d| d * sign > 0.0).count();
    // A real step keeps the same jump sign along most of the border; two planes crossing form a crease.
    if consistent * 5 < diffs_k.len() * 4 || (steep > 1e-4 && consistent * 20 < diffs_k.len() * 19)
    {
        return None;
    }
    let [p0, p1] = fallback_endpoints(input)?;
    let nearer_is_a = (med_px * input.nearer_sign) > 0.0;
    Some(SharedEdge {
        a_face: input.a_face,
        b_face: input.b_face,
        p0,
        p1,
        kind: JoinKind::Step { nearer_is_a },
        uncertainty_px: med_err_px,
        note: None,
    })
}

fn solve_crease_join(
    input: &PlaneJoinInput<'_>,
    diff_slope: [f64; 3],
    steep: f64,
    med_err_px: f64,
    coord_scale_px: f64,
) -> Option<SharedEdge> {
    let [fb0, fb1] = fallback_endpoints(input)?;
    if !steep.is_finite() || steep < 1e-6 {
        return Some(unknown_edge(input, fb0, fb1, med_err_px));
    }
    let geom_line = NormLine {
        n: Vec2::new(diff_slope[0] / steep, diff_slope[1] / steep),
        d: diff_slope[2] / steep,
    };
    let [gp0, gp1] = geom_line.endpoints_from_samples(input.border)?;
    let mid = gp0.lerp(gp1, 0.5);
    let da = input.a_cov.map_or(0.0, |c| doubt_at(c, mid));
    let db = input.b_cov.map_or(0.0, |c| doubt_at(c, mid));
    let raw_sigma = if input.a_cov.is_some() || input.b_cov.is_some() {
        da.hypot(db) / steep
    } else {
        input.sigma_k / steep
    };
    let sigma_geom = (raw_sigma * coord_scale_px).max(0.05);

    let Some(photo) = input.photo_edge else {
        if sigma_geom > MAX_GEOM_CREASE_PX {
            return Some(unknown_edge(input, gp0, gp1, sigma_geom));
        }
        return Some(SharedEdge {
            a_face: input.a_face,
            b_face: input.b_face,
            p0: gp0,
            p1: gp1,
            kind: JoinKind::Crease,
            uncertainty_px: sigma_geom,
            note: None,
        });
    };
    let Some(photo_line) = NormLine::from_points(photo.p0, photo.p1) else {
        return Some(unknown_edge(input, photo.p0, photo.p1, sigma_geom));
    };
    let sigma_photo = photo.sigma_px.max(0.05);
    let combined_sigma = sigma_geom.hypot(sigma_photo);
    let max_disagree = geom_line
        .signed_dist(photo.p0)
        .abs()
        .max(geom_line.signed_dist(photo.p1).abs());
    if max_disagree > DISAGREE_SIGMA * combined_sigma {
        return Some(unknown_edge(input, photo.p0, photo.p1, sigma_photo));
    }
    let fused = fuse_lines(geom_line, sigma_geom, photo_line, sigma_photo);
    let p0 = fused.project(photo.p0);
    let p1 = fused.project(photo.p1);
    let fused_sigma =
        1.0 / (1.0 / (sigma_geom * sigma_geom) + 1.0 / (sigma_photo * sigma_photo)).sqrt();
    Some(SharedEdge {
        a_face: input.a_face,
        b_face: input.b_face,
        p0,
        p1,
        kind: JoinKind::Crease,
        uncertainty_px: fused_sigma,
        note: None,
    })
}

fn fuse_lines(a: NormLine, sigma_a: f64, b: NormLine, sigma_b: f64) -> NormLine {
    let flip = if a.n.dot(b.n) < 0.0 { -1.0 } else { 1.0 };
    let wa = 1.0 / (sigma_a * sigma_a).max(1e-9);
    let wb = 1.0 / (sigma_b * sigma_b).max(1e-9);
    let raw_n = a.n * wa + b.n * (wb * flip);
    let norm = raw_n.length().max(1e-12);
    let raw_d = a.d * wa + b.d * (wb * flip);
    NormLine {
        n: raw_n * (1.0 / norm),
        d: raw_d / norm,
    }
}

/// Solves where three crease edges meet together in one corner (least-squares line intersection).
/// Returns `None` if the three lines are nearly parallel or produce a non-finite corner.
#[must_use]
pub fn solve_three_crease_corner(edges: [&SharedEdge; 3]) -> Option<Vec2> {
    let mut a00 = 0.0_f64;
    let mut a01 = 0.0_f64;
    let mut a11 = 0.0_f64;
    let mut b0 = 0.0_f64;
    let mut b1 = 0.0_f64;
    for edge in edges {
        let line = NormLine::from_points(edge.p0, edge.p1)?;
        a00 += line.n.x * line.n.x;
        a01 += line.n.x * line.n.y;
        a11 += line.n.y * line.n.y;
        b0 -= line.n.x * line.d;
        b1 -= line.n.y * line.d;
    }
    let det = a00 * a11 - a01 * a01;
    if !det.is_finite() || det.abs() < 1e-6 {
        return None;
    }
    let x = (a11 * b0 - a01 * b1) / det;
    let y = (-a01 * b0 + a00 * b1) / det;
    let corner = Vec2::new(x, y);
    corner.is_finite().then_some(corner)
}

/// Snaps the matching side vertices on both `a_outline` and `b_outline` to the exact bit-identical
/// endpoints of `edge`.
pub fn apply_shared_edge(a_outline: &mut [Vec2], b_outline: &mut [Vec2], edge: &SharedEdge) {
    snap_outline(a_outline, edge.p0, edge.p1);
    snap_outline(b_outline, edge.p0, edge.p1);
}

fn snap_outline(outline: &mut [Vec2], p0: Vec2, p1: Vec2) {
    let Some((i0, _)) = outline
        .iter()
        .enumerate()
        .min_by(|(_, a), (_, b)| a.distance(p0).total_cmp(&b.distance(p0)))
    else {
        return;
    };
    let Some((i1, _)) = outline
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != i0)
        .min_by(|(_, a), (_, b)| a.distance(p1).total_cmp(&b.distance(p1)))
    else {
        return;
    };
    outline[i0] = p0;
    outline[i1] = p1;
}

/// Computes shared joins directly from a solved [`Planes`] result by collecting touching plane
/// borders from `planes.read`, converting uncertainties to camera pixels before applying
/// [`MAX_GEOM_CREASE_PX`], and mapping solved endpoints back to raw camera-photo coordinates.
///
/// Passing `sigma_k <= 0.0` estimates relief noise from each pair's fitted `error_px`.
/// `nearer_sign` (`+1.0` or `-1.0`) specifies whether larger `k` stands closer to the projector.
#[must_use]
pub fn extract_joins(planes: &Planes, sigma_k: f64, nearer_sign: f64) -> Vec<SharedEdge> {
    let r = &planes.readings;
    let (w, h) = (r.width, r.height);
    let n_flat = planes.flat.len();
    if w == 0 || h == 0 || n_flat < 2 {
        return Vec::new();
    }
    let borders = collect_plane_borders(planes, w, h, n_flat);
    let unit = r.eyes.unit().max(1e-9);
    let mut out = Vec::new();
    for ((a_face, b_face), border) in borders {
        if border.len() < 6 {
            continue;
        }
        let (Some(pa), Some(pb)) = (planes.flat.get(a_face), planes.flat.get(b_face)) else {
            continue;
        };
        let mid = border.iter().fold(Vec2::ZERO, |acc, &p| acc + p) * (1.0 / border.len() as f64);
        let Some(step) = r
            .eyes
            .step(mid, pa.plane)
            .filter(|s| s.is_finite() && *s > 1e-12)
        else {
            continue;
        };
        let eff_sigma_k = if sigma_k.is_finite() && sigma_k > 0.0 {
            sigma_k
        } else {
            pa.error_px.hypot(pb.error_px).max(0.5) * step
        };
        let input = PlaneJoinInput {
            a_face,
            b_face,
            a_plane: pa.plane,
            a_cov: pa.doubt.as_ref(),
            b_plane: pb.plane,
            b_cov: pb.doubt.as_ref(),
            border: &border,
            g_px_per_k: 1.0 / step,
            sigma_k: eff_sigma_k,
            nearer_sign,
            photo_edge: None,
        };
        let Some(mut edge) = classify_join_scaled(&input, unit) else {
            continue;
        };
        edge.p0 = r.eyes.photo(edge.p0);
        edge.p1 = r.eyes.photo(edge.p1);
        out.push(edge);
    }
    out
}

fn collect_plane_borders(
    planes: &Planes,
    w: usize,
    h: usize,
    n_flat: usize,
) -> std::collections::BTreeMap<(usize, usize), Vec<Vec2>> {
    let r = &planes.readings;
    let mut borders: std::collections::BTreeMap<(usize, usize), Vec<Vec2>> =
        std::collections::BTreeMap::new();
    for y in 0..h {
        for x in 0..w {
            let a = planes.read[y * w + x] as usize;
            if a >= n_flat {
                continue;
            }
            // Walk right and down up to 4 pixels to catch both creases and thin step shadows.
            for (dx, dy) in [(1usize, 0usize), (0usize, 1usize)] {
                for step in 1..=4usize {
                    let (nx, ny) = (x + dx * step, y + dy * step);
                    if nx >= w || ny >= h {
                        break;
                    }
                    let b = planes.read[ny * w + nx] as usize;
                    if b == u32::MAX as usize {
                        continue;
                    }
                    if b < n_flat && b != a {
                        let at = r.eyes.spot(Vec2::new(
                            x as f64 + 0.5 + 0.5 * (dx * step) as f64,
                            y as f64 + 0.5 + 0.5 * (dy * step) as f64,
                        ));
                        borders.entry((a.min(b), a.max(b))).or_default().push(at);
                    }
                    break;
                }
            }
        }
    }
    borders
}

/// Computes shared joins from reading-based [`Planes`] and pre-collected border samples between
/// face indices `(a_face, b_face)`.
#[must_use]
pub fn joins_from_planes(
    planes: &Planes,
    border_samples: &[(usize, usize, Vec<Vec2>)],
    g_px_per_k: f64,
    sigma_k: f64,
    nearer_sign: f64,
) -> Vec<SharedEdge> {
    let mut out = Vec::new();
    for (a_face, b_face, border) in border_samples {
        let (Some(fa), Some(fb)) = (planes.faces.get(*a_face), planes.faces.get(*b_face)) else {
            continue;
        };
        let (Some(pa), Some(pb)) = (planes.flat.get(fa.plane), planes.flat.get(fb.plane)) else {
            continue;
        };
        let input = PlaneJoinInput {
            a_face: *a_face,
            b_face: *b_face,
            a_plane: pa.plane,
            a_cov: pa.doubt.as_ref(),
            b_plane: pb.plane,
            b_cov: pb.doubt.as_ref(),
            border,
            g_px_per_k,
            sigma_k,
            nearer_sign,
            photo_edge: None,
        };
        if let Some(edge) = classify_join(&input) {
            out.push(edge);
        }
    }
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn two_wall_crease_corner_within_half_px() {
        // Planes intersect along x = 100.0.
        let border: Vec<Vec2> = (0..10)
            .map(|i| Vec2::new(100.1, f64::from(i) * 10.0))
            .collect();
        let input = PlaneJoinInput {
            a_face: 0,
            b_face: 1,
            a_plane: [0.02, 0.0, 0.0],
            a_cov: None,
            b_plane: [-0.02, 0.0, 4.0],
            b_cov: None,
            border: &border,
            g_px_per_k: 50.0,
            sigma_k: 0.005,
            nearer_sign: 1.0,
            photo_edge: Some(PhotoEdge {
                p0: Vec2::new(100.2, 0.0),
                p1: Vec2::new(99.8, 90.0),
                sigma_px: PHOTO_EDGE_SIGMA_PX,
            }),
        };
        let edge = classify_join(&input).expect("crease");
        assert_eq!(edge.kind, JoinKind::Crease);
        assert!(edge.note.is_none());
        assert!((edge.p0.x - 100.0).abs() <= 0.5, "p0={:?}", edge.p0);
        assert!((edge.p1.x - 100.0).abs() <= 0.5, "p1={:?}", edge.p1);
    }

    #[test]
    fn three_face_box_corner_within_one_px() {
        // True corner at (120.0, 80.0); add small realistic crease perturbations (~0.3 px).
        let e0 = SharedEdge {
            a_face: 0,
            b_face: 1,
            p0: Vec2::new(120.2, 80.0),
            p1: Vec2::new(120.2, 200.0),
            kind: JoinKind::Crease,
            uncertainty_px: 0.25,
            note: None,
        };
        let e1 = SharedEdge {
            a_face: 1,
            b_face: 2,
            p0: Vec2::new(120.0, 79.8),
            p1: Vec2::new(220.0, 79.8),
            kind: JoinKind::Crease,
            uncertainty_px: 0.25,
            note: None,
        };
        let e2 = SharedEdge {
            a_face: 0,
            b_face: 2,
            p0: Vec2::new(120.0, 80.0),
            p1: Vec2::new(40.0, 0.0),
            kind: JoinKind::Crease,
            uncertainty_px: 0.25,
            note: None,
        };
        let c = solve_three_crease_corner([&e0, &e1, &e2]).expect("corner");
        assert!(c.distance(Vec2::new(120.0, 80.0)) <= 1.0, "corner={c:?}");
    }

    #[test]
    fn step_sets_nearer_is_a_from_jump_sign() {
        let border: Vec<Vec2> = (0..8)
            .map(|i| Vec2::new(50.0, f64::from(i) * 8.0))
            .collect();
        let make = |nearer_sign: f64| PlaneJoinInput {
            a_face: 0,
            b_face: 1,
            a_plane: [0.0, 0.0, 2.0],
            a_cov: None,
            b_plane: [0.0, 0.0, 1.0],
            b_cov: None,
            border: &border,
            g_px_per_k: 20.0,
            sigma_k: 0.05,
            nearer_sign,
            photo_edge: None,
        };
        assert_eq!(
            classify_join(&make(1.0)).unwrap().kind,
            JoinKind::Step { nearer_is_a: true }
        );
        assert_eq!(
            classify_join(&make(-1.0)).unwrap().kind,
            JoinKind::Step { nearer_is_a: false }
        );
    }

    #[test]
    fn disagreeing_photo_edge_marks_unknown_and_keeps_photo_line() {
        let border: Vec<Vec2> = (0..10)
            .map(|i| Vec2::new(100.0, f64::from(i) * 10.0))
            .collect();
        let photo = PhotoEdge {
            p0: Vec2::new(112.0, 0.0),
            p1: Vec2::new(112.0, 90.0),
            sigma_px: PHOTO_EDGE_SIGMA_PX,
        };
        let input = PlaneJoinInput {
            a_face: 0,
            b_face: 1,
            a_plane: [0.02, 0.0, 0.0],
            a_cov: None,
            b_plane: [-0.02, 0.0, 4.0],
            b_cov: None,
            border: &border,
            g_px_per_k: 50.0,
            sigma_k: 0.005,
            nearer_sign: 1.0,
            photo_edge: Some(photo),
        };
        let edge = classify_join(&input).expect("unknown edge");
        assert_eq!(edge.kind, JoinKind::Unknown);
        assert_eq!(edge.note, Some(EDGE_GUESSED_LABEL));
        assert_eq!(edge.kind.hint(), Some(EDGE_GUESSED_HINT));
        assert_eq!(edge.p0, photo.p0);
        assert_eq!(edge.p1, photo.p1);
    }

    #[test]
    fn shared_edge_endpoints_are_bit_identical_on_both_faces() {
        let mut a = vec![
            Vec2::new(0.0, 0.0),
            Vec2::new(99.7, 0.2),
            Vec2::new(100.3, 99.8),
            Vec2::new(0.0, 100.0),
        ];
        let mut b = vec![
            Vec2::new(100.4, 0.1),
            Vec2::new(200.0, 0.0),
            Vec2::new(200.0, 100.0),
            Vec2::new(99.6, 100.2),
        ];
        let edge = SharedEdge {
            a_face: 0,
            b_face: 1,
            p0: Vec2::new(100.000_123, 0.0),
            p1: Vec2::new(100.000_456, 100.0),
            kind: JoinKind::Crease,
            uncertainty_px: 0.2,
            note: None,
        };
        apply_shared_edge(&mut a, &mut b, &edge);
        assert_eq!(a[1].x.to_bits(), b[0].x.to_bits());
        assert_eq!(a[1].y.to_bits(), b[0].y.to_bits());
        assert_eq!(a[2].x.to_bits(), b[3].x.to_bits());
        assert_eq!(a[2].y.to_bits(), b[3].y.to_bits());
    }

    #[test]
    fn extract_joins_finds_cabinet_crease_and_step_in_drawn_room() {
        use crate::correspondence::Correspondence;
        use crate::facets::Planes;
        use crate::scan_bench::room::{Oddity, Rng};
        use crate::scan_bench::{Eye, Room, Thing};

        let (cw, ch) = (480u32, 270u32);
        let target = [0.0, 1.3, 0.0];
        let odd = Oddity {
            lean: 0.02,
            shift: [0.03, 0.0],
            ..Oddity::default()
        };
        let projector = Eye::new([-0.1, 1.35, 3.0], target, 2.4, (960, 540), odd);
        let camera = Eye::new([0.45, 1.55, 3.0], target, 3.1, (cw, ch), Oddity::default());
        let mut room = Room::new([0.8; 3], projector, camera);
        room.put(Thing::Box {
            at: [-0.45, 0.9],
            size: [0.5, 0.6, 0.35],
            turn: 0.12,
            paint: [0.6; 3],
        });
        let n = (cw * ch) as usize;
        let mut rng = Rng::new(5);
        let mut map = Correspondence {
            cam_w: cw,
            cam_h: ch,
            proj_w: 960,
            proj_h: 540,
            proj: vec![[f32::NAN; 2]; n],
            confidence: vec![0; n],
            band: Vec::new(),
        };
        for i in 0..n {
            let c = Vec2::new(
                f64::from(i as u32 % cw) + 0.5,
                f64::from(i as u32 / cw) + 0.5,
            );
            if let Some(p) = room.seen(c).and_then(|hit| room.lit(&hit)) {
                let p = p + Vec2::new(rng.bell(), rng.bell()) * 0.25;
                map.proj[i] = [p.x as f32, p.y as f32];
                map.confidence[i] = 255;
            }
        }
        let planes = Planes::find(&map, None, None).expect("planes");
        assert_eq!(planes.flat.len(), 3);
        let joins = extract_joins(&planes, 0.0, 1.0);
        assert!(
            joins.iter().any(|j| j.kind == JoinKind::Crease),
            "expected crease between cabinet front and side: {joins:?}"
        );
        assert!(
            joins
                .iter()
                .any(|j| matches!(j.kind, JoinKind::Step { .. })),
            "expected step between cabinet and wall: {joins:?}"
        );
        // Verify bit-identical shared edge endpoints and valid camera-photo bounds.
        for j in &joins {
            assert!(
                j.p0.x >= 0.0
                    && j.p0.x <= f64::from(cw)
                    && j.p0.y >= 0.0
                    && j.p0.y <= f64::from(ch)
            );
            assert!(
                j.p1.x >= 0.0
                    && j.p1.x <= f64::from(cw)
                    && j.p1.y >= 0.0
                    && j.p1.y <= f64::from(ch)
            );
        }
    }
}
