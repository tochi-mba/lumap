//! Measures and removes smooth per-pair camera picture slide (stabilisation or codec drift).
//!
//! Each photo pair `k` gets a smooth 2D displacement field `d_k(x, y)` on a regular node grid
//! (default [`NODE_SPACING_PX`] apart), bilinearly interpolated and tied to the white photo frame.
//! Evidence A uses stripe zero-crossings away from depth jumps; Evidence B matches the stripe-free
//! sum `P_k/g + Q_k/h` against `white + black` via per-node gradient least squares.
//!
//! A solved field is accepted only when held-out observations improve by at least
//! [`MIN_IMPROVEMENT_SHARE`] (10%); otherwise the identity field is returned with plain words.

#[path = "steady_edges.rs"]
pub mod edges;
pub use edges::{
    edge_residual_correlation, evidence_a_from_pair, evidence_b_split_pair, jump_clearance_mask,
    StripePairRef,
};

use crate::shift::{high_pass, sample_f32_bilinear};
use lumap_core::geom::Vec2;

/// Spacing between grid nodes, in camera pixels.
pub const NODE_SPACING_PX: f64 = 64.0;
/// Minimum held-out RMS improvement required before accepting a slide field (10%).
pub const MIN_IMPROVEMENT_SHARE: f64 = 0.10;
/// Below this held-out RMS error, the camera is already considered steady.
pub const STEADY_THRESHOLD_PX: f64 = 0.05;
/// Split a pair into separate pattern/inverse fields when Evidence B differs by more than this.
pub const SPLIT_PAIR_THRESHOLD_PX: f64 = 0.2;
/// Minimum distance (camera pixels) from a depth jump for Evidence A stripe observations.
pub const MIN_JUMP_CLEARANCE_PX: f64 = 8.0;
/// Progress line when steadying adds noticeable scan time.
pub const PROGRESS_LINE: &str = "Steadying the picture";
/// Plain detail line when no slide needed correcting.
pub const STEADY_COPY: &str = "The camera's picture was steady: nothing to correct";
/// Plain detail line when held-out validation did not improve enough to trust the field.
pub const UNSAFE_COPY: &str = "The picture slid, but lumap could not measure it safely";

const BENDING_WEIGHT: f64 = 0.5;
const PRIOR_WEIGHT: f64 = 0.05;
const TUKEY_C: f64 = 4.685;
const MAX_LOCAL_SHIFT_PX: f64 = 4.0;
const SOLVE_SWEEPS: usize = 64;
const IRLS_ROUNDS: usize = 4;

/// Smooth 2D displacement field stored on a regular grid of nodes.
#[derive(Debug, Clone, PartialEq)]
pub struct SlideField {
    /// Image width in camera pixels.
    pub width: u32,
    /// Image height in camera pixels.
    pub height: u32,
    /// Number of nodes horizontally.
    pub cols: usize,
    /// Number of nodes vertically.
    pub rows: usize,
    /// Distance between adjacent nodes in camera pixels.
    pub spacing: f64,
    /// Horizontal slide at each node (row-major), camera pixels.
    pub dx: Vec<f64>,
    /// Vertical slide at each node (row-major), camera pixels.
    pub dy: Vec<f64>,
}

impl SlideField {
    /// Zero-displacement field covering `width x height`.
    #[must_use]
    pub fn identity(width: u32, height: u32, spacing: f64) -> Self {
        let s = spacing.max(8.0);
        let cols = (f64::from(width) / s).ceil().max(1.0) as usize + 1;
        let rows = (f64::from(height) / s).ceil().max(1.0) as usize + 1;
        let n = cols * rows;
        Self {
            width,
            height,
            cols,
            rows,
            spacing: s,
            dx: vec![0.0; n],
            dy: vec![0.0; n],
        }
    }

    /// Bilinearly interpolated displacement at camera position `(x, y)`.
    #[must_use]
    pub fn at(&self, x: f64, y: f64) -> Vec2 {
        let (ids, wts) = node_weights(self.cols, self.rows, self.spacing, x, y);
        let mut sx = 0.0;
        let mut sy = 0.0;
        for (idx, w) in ids.into_iter().zip(wts) {
            sx += w * self.dx[idx];
            sy += w * self.dy[idx];
        }
        Vec2::new(sx, sy)
    }

    /// Largest displacement magnitude across all nodes.
    #[must_use]
    pub fn max_shift(&self) -> f64 {
        self.dx
            .iter()
            .zip(&self.dy)
            .map(|(x, y)| x.hypot(*y))
            .fold(0.0_f64, f64::max)
    }

    /// Root-mean-square displacement magnitude across all nodes.
    #[must_use]
    pub fn rms_shift(&self) -> f64 {
        if self.dx.is_empty() {
            return 0.0;
        }
        let sum: f64 = self
            .dx
            .iter()
            .zip(&self.dy)
            .map(|(x, y)| x * x + y * y)
            .sum();
        (sum / self.dx.len() as f64).sqrt()
    }

    /// Number of grid nodes (`cols * rows`).
    #[must_use]
    pub fn node_count(&self) -> usize {
        self.cols * self.rows
    }

    /// Resamples `src` (`width * height`) by undoing this slide field (`src(p + d(p))`).
    #[must_use]
    pub fn warp_f32(&self, src: &[f32]) -> Vec<f32> {
        let (w, h) = (self.width as usize, self.height as usize);
        if src.len() != w * h {
            return src.to_vec();
        }
        let mut out = vec![0.0_f32; w * h];
        for y in 0..h {
            for x in 0..w {
                let (fx, fy) = (x as f64 + 0.5, y as f64 + 0.5);
                let d = self.at(fx, fy);
                let v = sample_f32_bilinear(src, self.width, self.height, fx + d.x, fy + d.y)
                    .unwrap_or(f64::from(src[y * w + x]));
                out[y * w + x] = v as f32;
            }
        }
        out
    }
}

/// Evidence A: one stripe zero-crossing observation projected along the coordinate gradient.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EdgeEvidence {
    /// Camera X coordinate (pixels).
    pub x: f64,
    /// Camera Y coordinate (pixels).
    pub y: f64,
    /// Unit direction along which the projector coordinate grows.
    pub dir: Vec2,
    /// Observed slide gap along `dir` (camera pixels).
    pub gap_px: f64,
    /// Observation weight.
    pub weight: f64,
}

/// Evidence B: one full 2D displacement observation from matching room texture.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NodeObservation {
    /// Camera X coordinate (pixels).
    pub x: f64,
    /// Camera Y coordinate (pixels).
    pub y: f64,
    /// Observed horizontal shift (camera pixels).
    pub dx: f64,
    /// Observed vertical shift (camera pixels).
    pub dy: f64,
    /// Observation weight.
    pub weight: f64,
}

/// Outcome of fitting and validating a slide field against held-out observations.
#[derive(Debug, Clone, PartialEq)]
pub enum SteadyOutcome {
    /// The camera was already steady; identity field returned.
    Steady {
        /// Identity slide field.
        field: SlideField,
        /// Held-out RMS error before correction (px).
        rms_before: f64,
        /// Plain-English status line ([`STEADY_COPY`]).
        detail: &'static str,
    },
    /// Slide was measured safely and validated on held-out observations.
    Corrected {
        /// Accepted smooth slide field.
        field: SlideField,
        /// Held-out RMS error before correction (px).
        rms_before: f64,
        /// Held-out RMS error after correction (px).
        rms_after: f64,
        /// Fractional reduction in held-out RMS error (`>= 0.10`).
        improvement_share: f64,
    },
    /// Held-out error did not improve enough; identity field returned safely.
    Unsafe {
        /// Identity slide field.
        field: SlideField,
        /// Held-out RMS error before correction (px).
        rms_before: f64,
        /// Held-out RMS error after candidate correction (px).
        rms_after: f64,
        /// Plain-English status line ([`UNSAFE_COPY`]).
        detail: &'static str,
    },
}

impl SteadyOutcome {
    /// Returns the field to apply (identity when `Steady` or `Unsafe`).
    #[must_use]
    pub fn field(&self) -> &SlideField {
        match self {
            Self::Steady { field, .. }
            | Self::Corrected { field, .. }
            | Self::Unsafe { field, .. } => field,
        }
    }

    /// True only when a non-zero correction passed held-out validation.
    #[must_use]
    pub const fn applied(&self) -> bool {
        matches!(self, Self::Corrected { .. })
    }

    /// Optional plain-English note for scan details.
    #[must_use]
    pub const fn detail_line(&self) -> Option<&'static str> {
        match self {
            Self::Steady { detail, .. } | Self::Unsafe { detail, .. } => Some(detail),
            Self::Corrected { .. } => None,
        }
    }
}

fn effective_spacing(width: u32, height: u32) -> f64 {
    NODE_SPACING_PX.min((f64::from(width.min(height)) / 3.0).max(16.0))
}

/// Solves a smooth slide field jointly from Evidence A and Evidence B with Tukey IRLS.
#[must_use]
pub fn solve_field(
    width: u32,
    height: u32,
    evidence_a: &[EdgeEvidence],
    evidence_b: &[NodeObservation],
) -> SlideField {
    let mut field = SlideField::identity(width, height, effective_spacing(width, height));
    if evidence_a.is_empty() && evidence_b.is_empty() {
        return field;
    }
    let mut wa = vec![1.0_f64; evidence_a.len()];
    let mut wb = vec![1.0_f64; evidence_b.len()];
    for round in 0..IRLS_ROUNDS {
        if round > 0 {
            update_tukey_weights(&field, evidence_a, evidence_b, &mut wa, &mut wb);
        }
        solve_weighted_round(&mut field, evidence_a, evidence_b, &wa, &wb);
    }
    field
}

/// Fits a slide field and validates it on deterministic held-out observations (every 5th).
#[must_use]
pub fn fit_and_validate_pair(
    width: u32,
    height: u32,
    evidence_a: &[EdgeEvidence],
    evidence_b: &[NodeObservation],
) -> SteadyOutcome {
    let (train_a, hold_a) = split_every_fifth(evidence_a);
    let (train_b, hold_b) = split_every_fifth(evidence_b);
    let identity = SlideField::identity(width, height, effective_spacing(width, height));
    if hold_a.is_empty() && hold_b.is_empty() {
        let rms_before = residual_rms(&identity, evidence_a, evidence_b);
        return if rms_before < STEADY_THRESHOLD_PX {
            SteadyOutcome::Steady {
                field: identity,
                rms_before,
                detail: STEADY_COPY,
            }
        } else {
            SteadyOutcome::Unsafe {
                field: identity,
                rms_before,
                rms_after: rms_before,
                detail: UNSAFE_COPY,
            }
        };
    }
    let rms_before = residual_rms(&identity, &hold_a, &hold_b);
    if rms_before < STEADY_THRESHOLD_PX {
        return SteadyOutcome::Steady {
            field: identity,
            rms_before,
            detail: STEADY_COPY,
        };
    }
    let candidate = solve_field(width, height, &train_a, &train_b);
    let rms_after = residual_rms(&candidate, &hold_a, &hold_b);
    let improvement_share = (rms_before - rms_after) / rms_before.max(1e-12);
    if improvement_share >= MIN_IMPROVEMENT_SHARE && rms_after.is_finite() {
        let field = solve_field(width, height, evidence_a, evidence_b);
        SteadyOutcome::Corrected {
            field,
            rms_before,
            rms_after,
            improvement_share,
        }
    } else {
        SteadyOutcome::Unsafe {
            field: identity,
            rms_before,
            rms_after,
            detail: UNSAFE_COPY,
        }
    }
}

/// Measures Evidence B per-node shifts comparing `sum_pq` against `reference` (`white + black`).
#[must_use]
pub fn evidence_b_from_pair(
    sum_pq: &[f32],
    reference: &[f32],
    width: u32,
    height: u32,
    spacing: f64,
) -> Vec<NodeObservation> {
    let (w, h) = (width as usize, height as usize);
    if w < 12 || h < 12 || sum_pq.len() != w * h || reference.len() != w * h {
        return Vec::new();
    }
    let ref_hp = high_pass(reference, width, height);
    let pq_hp = high_pass(sum_pq, width, height);
    let s = spacing.max(16.0);
    let radius = (s * 0.65).round().clamp(8.0, 48.0) as i32;
    let cols = (f64::from(width) / s).ceil().max(1.0) as usize + 1;
    let rows = (f64::from(height) / s).ceil().max(1.0) as usize + 1;
    let mut obs = Vec::new();
    for ry in 0..rows {
        for cx in 0..cols {
            let (nx, ny) = (cx as f64 * s, ry as f64 * s);
            if let Some(o) = lucas_kanade_tile(&ref_hp, &pq_hp, width, height, (nx, ny), radius) {
                obs.push(o);
            }
        }
    }
    obs
}

/// True when pattern and inverse shifts diverge by more than [`SPLIT_PAIR_THRESHOLD_PX`].
#[must_use]
pub fn should_split_pair(ev_p: &[NodeObservation], ev_q: &[NodeObservation]) -> bool {
    let mut gaps: Vec<f64> = ev_p
        .iter()
        .filter_map(|p| {
            let q = ev_q
                .iter()
                .find(|q| (q.x - p.x).abs() < 1.0 && (q.y - p.y).abs() < 1.0)?;
            Some((p.dx - q.dx).hypot(p.dy - q.dy))
        })
        .collect();
    if gaps.is_empty() {
        return false;
    }
    gaps.sort_by(f64::total_cmp);
    gaps[gaps.len() / 2] > SPLIT_PAIR_THRESHOLD_PX
}

fn lucas_kanade_tile(
    reference: &[f32],
    target: &[f32],
    w: u32,
    h: u32,
    (nx, ny): (f64, f64),
    radius: i32,
) -> Option<NodeObservation> {
    let wu = w as usize;
    let x0 = (nx.round() as i32 - radius).max(2) as usize;
    let x1 = (nx.round() as i32 + radius).min(w as i32 - 3) as usize;
    let y0 = (ny.round() as i32 - radius).max(2) as usize;
    let y1 = (ny.round() as i32 + radius).min(h as i32 - 3) as usize;
    if x1 <= x0 + 4 || y1 <= y0 + 4 {
        return None;
    }
    let stride = if w.max(h) >= 640 { 2 } else { 1 };
    let min_lam = 25.0 / f64::from((stride * stride) as u32);
    let (mut dx, mut dy) = (0.0_f64, 0.0_f64);
    for _ in 0..4 {
        let (mut a00, mut a01, mut a11, mut b0, mut b1) = (0.0, 0.0, 0.0, 0.0, 0.0);
        for y in (y0..=y1).step_by(stride) {
            for x in (x0..=x1).step_by(stride) {
                let i = y * wu + x;
                let gx = 0.5 * f64::from(reference[i + 1] - reference[i - 1]);
                let gy = 0.5 * f64::from(reference[i + wu] - reference[i - wu]);
                let Some(tv) =
                    sample_f32_bilinear(target, w, h, x as f64 + 0.5 + dx, y as f64 + 0.5 + dy)
                else {
                    continue;
                };
                let dt = tv - f64::from(reference[i]);
                a00 += gx * gx;
                a01 += gx * gy;
                a11 += gy * gy;
                b0 += gx * dt;
                b1 += gy * dt;
            }
        }
        let trace = a00 + a11;
        let det = a00 * a11 - a01 * a01;
        let disc = ((a00 - a11) * (a00 - a11) + 4.0 * a01 * a01).sqrt();
        let lam_min = 0.5 * (trace - disc);
        let lam_max = 0.5 * (trace + disc);
        if lam_min < min_lam || det <= 1e-6 || lam_max / lam_min.max(1e-9) > 25.0 {
            return None;
        }
        let sx = -(a11 * b0 - a01 * b1) / det;
        let sy = -(-a01 * b0 + a00 * b1) / det;
        if !sx.is_finite() || !sy.is_finite() {
            return None;
        }
        dx += sx;
        dy += sy;
        if dx.hypot(dy) > MAX_LOCAL_SHIFT_PX {
            return None;
        }
        if sx.hypot(sy) < 1e-3 {
            break;
        }
    }
    Some(NodeObservation {
        x: nx,
        y: ny,
        dx,
        dy,
        weight: 1.0,
    })
}

fn node_weights(cols: usize, rows: usize, spacing: f64, x: f64, y: f64) -> ([usize; 4], [f64; 4]) {
    let gx = (x / spacing).clamp(0.0, (cols - 1) as f64);
    let gy = (y / spacing).clamp(0.0, (rows - 1) as f64);
    let c0 = (gx.floor() as usize).min(cols - 1);
    let r0 = (gy.floor() as usize).min(rows - 1);
    let c1 = (c0 + 1).min(cols - 1);
    let r1 = (r0 + 1).min(rows - 1);
    let tx = gx - c0 as f64;
    let ty = gy - r0 as f64;
    let ids = [
        r0 * cols + c0,
        r0 * cols + c1,
        r1 * cols + c0,
        r1 * cols + c1,
    ];
    let wts = [
        (1.0 - tx) * (1.0 - ty),
        tx * (1.0 - ty),
        (1.0 - tx) * ty,
        tx * ty,
    ];
    (ids, wts)
}

fn update_tukey_weights(
    field: &SlideField,
    evidence_a: &[EdgeEvidence],
    evidence_b: &[NodeObservation],
    wa: &mut [f64],
    wb: &mut [f64],
) {
    let mut abs_r = Vec::with_capacity(evidence_a.len() + evidence_b.len() * 2);
    for e in evidence_a {
        let d = field.at(e.x, e.y);
        abs_r.push((d.x * e.dir.x + d.y * e.dir.y - e.gap_px).abs());
    }
    for o in evidence_b {
        let d = field.at(o.x, o.y);
        abs_r.push((d.x - o.dx).abs());
        abs_r.push((d.y - o.dy).abs());
    }
    if abs_r.is_empty() {
        return;
    }
    abs_r.sort_by(f64::total_cmp);
    let sigma = (1.4826 * abs_r[abs_r.len() / 2]).max(0.15);
    let tukey = |r: f64| {
        let u = r / (TUKEY_C * sigma);
        if !u.is_finite() || u.abs() >= 1.0 {
            0.0
        } else {
            let t = 1.0 - u * u;
            t * t
        }
    };
    for (e, w) in evidence_a.iter().zip(wa.iter_mut()) {
        let d = field.at(e.x, e.y);
        *w = tukey(d.x * e.dir.x + d.y * e.dir.y - e.gap_px);
    }
    for (o, w) in evidence_b.iter().zip(wb.iter_mut()) {
        let d = field.at(o.x, o.y);
        *w = tukey((d.x - o.dx).hypot(d.y - o.dy));
    }
}

struct CoupledSystem {
    axx: Vec<[f64; 9]>,
    axy: Vec<[f64; 9]>,
    ayy: Vec<[f64; 9]>,
    bx: Vec<f64>,
    by: Vec<f64>,
}

fn stencil_slot(cols: usize, from: usize, to: usize) -> Option<usize> {
    let dr = (to / cols) as isize - (from / cols) as isize;
    let dc = (to % cols) as isize - (from % cols) as isize;
    ((-1..=1).contains(&dr) && (-1..=1).contains(&dc)).then_some(((dr + 1) * 3 + (dc + 1)) as usize)
}

fn build_coupled_system(
    field: &SlideField,
    evidence_a: &[EdgeEvidence],
    evidence_b: &[NodeObservation],
    wa: &[f64],
    wb: &[f64],
) -> CoupledSystem {
    let (cols, rows, n) = (field.cols, field.rows, field.node_count());
    let mut sys = CoupledSystem {
        axx: vec![[0.0; 9]; n],
        axy: vec![[0.0; 9]; n],
        ayy: vec![[0.0; 9]; n],
        bx: vec![0.0; n],
        by: vec![0.0; n],
    };
    for i in 0..n {
        sys.axx[i][4] = PRIOR_WEIGHT;
        sys.ayy[i][4] = PRIOR_WEIGHT;
    }
    for (e, &tw) in evidence_a.iter().zip(wa) {
        let ew = e.weight * tw;
        if !(ew > 0.0
            && ew.is_finite()
            && e.gap_px.is_finite()
            && e.dir.is_finite()
            && e.x.is_finite()
            && e.y.is_finite())
        {
            continue;
        }
        let (ids, wts) = node_weights(cols, rows, field.spacing, e.x, e.y);
        for (&ia, &wa_i) in ids.iter().zip(&wts) {
            sys.bx[ia] += ew * wa_i * e.dir.x * e.gap_px;
            sys.by[ia] += ew * wa_i * e.dir.y * e.gap_px;
            for (&ic, &wc_i) in ids.iter().zip(&wts) {
                if let Some(slot) = stencil_slot(cols, ia, ic) {
                    let s = ew * wa_i * wc_i;
                    sys.axx[ia][slot] += s * e.dir.x * e.dir.x;
                    sys.axy[ia][slot] += s * e.dir.x * e.dir.y;
                    sys.ayy[ia][slot] += s * e.dir.y * e.dir.y;
                }
            }
        }
    }
    for (o, &tw) in evidence_b.iter().zip(wb) {
        let ow = o.weight * tw;
        if !(ow > 0.0
            && ow.is_finite()
            && o.dx.is_finite()
            && o.dy.is_finite()
            && o.x.is_finite()
            && o.y.is_finite())
        {
            continue;
        }
        let (ids, wts) = node_weights(cols, rows, field.spacing, o.x, o.y);
        for (&ia, &wa_i) in ids.iter().zip(&wts) {
            sys.bx[ia] += ow * wa_i * o.dx;
            sys.by[ia] += ow * wa_i * o.dy;
            for (&ic, &wc_i) in ids.iter().zip(&wts) {
                if let Some(slot) = stencil_slot(cols, ia, ic) {
                    let s = ow * wa_i * wc_i;
                    sys.axx[ia][slot] += s;
                    sys.ayy[ia][slot] += s;
                }
            }
        }
    }
    let spacing_ratio = (field.spacing / NODE_SPACING_PX).clamp(0.25, 1.0);
    let bending = BENDING_WEIGHT * spacing_ratio * spacing_ratio;
    for r in 0..rows {
        for c in 0..cols {
            let i = r * cols + c;
            for (dr, dc) in [(-1isize, 0isize), (1, 0), (0, -1), (0, 1)] {
                let (nr, nc) = (r as isize + dr, c as isize + dc);
                if nr >= 0 && (nr as usize) < rows && nc >= 0 && (nc as usize) < cols {
                    let slot = ((dr + 1) * 3 + (dc + 1)) as usize;
                    sys.axx[i][4] += bending;
                    sys.ayy[i][4] += bending;
                    sys.axx[i][slot] -= bending;
                    sys.ayy[i][slot] -= bending;
                }
            }
        }
    }
    sys
}

fn solve_weighted_round(
    field: &mut SlideField,
    evidence_a: &[EdgeEvidence],
    evidence_b: &[NodeObservation],
    wa: &[f64],
    wb: &[f64],
) {
    let sys = build_coupled_system(field, evidence_a, evidence_b, wa, wb);
    let (cols, rows) = (field.cols, field.rows);
    for _ in 0..SOLVE_SWEEPS {
        for r in 0..rows {
            for c in 0..cols {
                let i = r * cols + c;
                let (mut rx, mut ry) = (sys.bx[i], sys.by[i]);
                for dr in -1isize..=1 {
                    let nr = r as isize + dr;
                    if nr < 0 || (nr as usize) >= rows {
                        continue;
                    }
                    for dc in -1isize..=1 {
                        if dr == 0 && dc == 0 {
                            continue;
                        }
                        let nc = c as isize + dc;
                        if nc < 0 || (nc as usize) >= cols {
                            continue;
                        }
                        let j = (nr as usize) * cols + (nc as usize);
                        let slot = ((dr + 1) * 3 + (dc + 1)) as usize;
                        rx -= sys.axx[i][slot] * field.dx[j] + sys.axy[i][slot] * field.dy[j];
                        ry -= sys.axy[i][slot] * field.dx[j] + sys.ayy[i][slot] * field.dy[j];
                    }
                }
                let (a00, a01, a11) = (sys.axx[i][4], sys.axy[i][4], sys.ayy[i][4]);
                let det = a00 * a11 - a01 * a01;
                if det > 1e-12 {
                    field.dx[i] = (a11 * rx - a01 * ry) / det;
                    field.dy[i] = (-a01 * rx + a00 * ry) / det;
                }
            }
        }
    }
}

fn split_every_fifth<T: Copy>(items: &[T]) -> (Vec<T>, Vec<T>) {
    let mut train = Vec::new();
    let mut hold = Vec::new();
    for (i, item) in items.iter().copied().enumerate() {
        if items.len() >= 10 && i % 5 == 4 {
            hold.push(item);
        } else {
            train.push(item);
        }
    }
    (train, hold)
}

fn residual_rms(
    field: &SlideField,
    evidence_a: &[EdgeEvidence],
    evidence_b: &[NodeObservation],
) -> f64 {
    let mut sum_sq = 0.0;
    let mut count = 0usize;
    for e in evidence_a {
        let d = field.at(e.x, e.y);
        let r = d.x * e.dir.x + d.y * e.dir.y - e.gap_px;
        sum_sq += r * r;
        count += 1;
    }
    for o in evidence_b {
        let d = field.at(o.x, o.y);
        sum_sq += (d.x - o.dx).powi(2) + (d.y - o.dy).powi(2);
        count += 2;
    }
    if count == 0 {
        0.0
    } else {
        (sum_sq / count as f64).sqrt()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn smooth_truth(x: f64, y: f64, w: f64, h: f64) -> Vec2 {
        Vec2::new(
            0.45 * (std::f64::consts::PI * x / w).sin(),
            0.35 * (std::f64::consts::PI * y / h).sin(),
        )
    }

    #[test]
    fn smooth_045px_slide_drops_below_015px() {
        let (w, h) = (320u32, 192u32);
        let (wf, hf) = (f64::from(w), f64::from(h));
        let mut ev_a = Vec::new();
        let mut ev_b = Vec::new();
        for y in (16..h).step_by(32) {
            for x in (16..w).step_by(32) {
                let (fx, fy) = (f64::from(x), f64::from(y));
                let t = smooth_truth(fx, fy, wf, hf);
                ev_a.push(EdgeEvidence {
                    x: fx,
                    y: fy,
                    dir: Vec2::new(1.0, 0.0),
                    gap_px: t.x,
                    weight: 1.0,
                });
                ev_b.push(NodeObservation {
                    x: fx,
                    y: fy,
                    dx: t.x,
                    dy: t.y,
                    weight: 1.0,
                });
            }
        }
        let outcome = fit_and_validate_pair(w, h, &ev_a, &ev_b);
        assert!(outcome.applied(), "{outcome:?}");
        let field = outcome.field();
        let mut sq = 0.0;
        let mut n = 0usize;
        for y in (16..h).step_by(16) {
            for x in (16..w).step_by(16) {
                let (fx, fy) = (f64::from(x), f64::from(y));
                let got = field.at(fx, fy);
                let want = smooth_truth(fx, fy, wf, hf);
                sq += (got.x - want.x).powi(2) + (got.y - want.y).powi(2);
                n += 1;
            }
        }
        let rms = (sq / n as f64).sqrt();
        assert!(rms < 0.15, "remaining slide RMS too large: {rms:.4}");
    }

    #[test]
    fn zero_slide_reports_steady_under_002px() {
        let (w, h) = (256u32, 128u32);
        let ev_b: Vec<NodeObservation> = (16..h)
            .step_by(32)
            .flat_map(|y| (16..w).step_by(32).map(move |x| (x, y)))
            .map(|(x, y)| NodeObservation {
                x: f64::from(x),
                y: f64::from(y),
                dx: 0.0,
                dy: 0.0,
                weight: 1.0,
            })
            .collect();
        let outcome = fit_and_validate_pair(w, h, &[], &ev_b);
        assert!(
            matches!(outcome, SteadyOutcome::Steady { .. }),
            "{outcome:?}"
        );
        assert!(outcome.field().max_shift() < 0.02);
        assert_eq!(outcome.detail_line(), Some(STEADY_COPY));
    }

    #[test]
    #[allow(
        clippy::float_cmp,
        reason = "This fixture checks exact limits or preserved values."
    )]
    fn chaotic_slide_returns_identity_unsafe() {
        let (w, h) = (256u32, 128u32);
        let mut ev_b = Vec::new();
        let mut k = 0usize;
        for y in (16..h).step_by(32) {
            for x in (16..w).step_by(32) {
                let sign = if k.is_multiple_of(2) { 1.0 } else { -1.0 };
                ev_b.push(NodeObservation {
                    x: f64::from(x),
                    y: f64::from(y),
                    dx: 1.2 * sign,
                    dy: -0.9 * sign,
                    weight: 1.0,
                });
                k += 1;
            }
        }
        let outcome = fit_and_validate_pair(w, h, &[], &ev_b);
        assert!(
            matches!(outcome, SteadyOutcome::Unsafe { .. }),
            "{outcome:?}"
        );
        assert!(!outcome.applied());
        assert_eq!(outcome.field().max_shift(), 0.0);
        assert_eq!(outcome.detail_line(), Some(UNSAFE_COPY));
    }

    #[test]
    fn evidence_b_recovers_subpixel_shift_and_split_check() {
        let (w, h) = (192u32, 128u32);
        let sig = |x: f64, y: f64| -> f32 {
            (120.0 + 55.0 * (x * 0.14).sin() * (y * 0.11).cos() + 35.0 * ((x + y) * 0.08).cos())
                as f32
        };
        let (sx, sy) = (0.55_f64, -0.35_f64);
        let mut reference = vec![0.0_f32; (w * h) as usize];
        let mut shifted = vec![0.0_f32; (w * h) as usize];
        for y in 0..h {
            for x in 0..w {
                let (fx, fy) = (f64::from(x) + 0.5, f64::from(y) + 0.5);
                let i = (y * w + x) as usize;
                reference[i] = sig(fx, fy);
                shifted[i] = sig(fx - sx, fy - sy);
            }
        }
        let obs = evidence_b_from_pair(&shifted, &reference, w, h, 64.0);
        assert!(!obs.is_empty());
        let mean_dx = obs.iter().map(|o| o.dx).sum::<f64>() / obs.len() as f64;
        let mean_dy = obs.iter().map(|o| o.dy).sum::<f64>() / obs.len() as f64;
        assert!(
            (mean_dx - sx).hypot(mean_dy - sy) < 0.15,
            "got ({mean_dx:.3}, {mean_dy:.3}) vs ({sx}, {sy})"
        );
        assert!(!should_split_pair(&obs, &obs));
        let shifted_q: Vec<NodeObservation> = obs
            .iter()
            .map(|o| NodeObservation {
                dx: o.dx + 0.4,
                ..*o
            })
            .collect();
        assert!(should_split_pair(&obs, &shifted_q));
    }
}
