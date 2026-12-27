//! Closed dynamic-programming ring solver turning a rough outline into an exact edge line.
//!
//! Instead of picking the strongest edge independently at each sample (which jumps back and
//! forth between parallel mouldings), [`solve_ring_outline`] unrolls a narrow band around the
//! entire closed outline and finds the globally cheapest closed path in one pass.
//!
//! Reuses [`crate::outline::densify`] and [`crate::outline::outward_normals`] directly.
//!
//! Key safety & robustness properties:
//! - Runs dynamic programming twice round the ring so the start and end close cleanly.
//! - Limits row moves to `<= 2` rows per column (`0.5 px` row step) so parallel mouldings stay
//!   separated along every side.
//! - Solves a second path with the winner blocked; diverging columns where the runner-up costs
//!   nearly as much are flagged `two_edges_here` for downstream doubt rendering or light checks.
//! - Detects border-hugging paths (`> 20%` of columns in the outer two rows), doubles the ring
//!   radius once, and otherwise keeps the original rough outline marked `unsure = true`.

use crate::outline::{densify, outward_normals};
use lumap_core::geom::Vec2;

/// Default half-width of the unrolled ring (pixels each side of the rough outline).
pub const DEFAULT_RING_RADIUS_PX: f64 = 10.0;

/// Distance between consecutive columns along the closed outline (pixels).
pub const COL_SPACING_PX: f64 = 2.0;

/// Distance between consecutive rows across each normal (pixels).
pub const ROW_STEP_PX: f64 = 0.5;

/// Maximum row jump allowed between adjacent columns.
pub const MAX_ROW_STEP: usize = 2;

/// Maximum fraction of columns allowed in the outer two rows before doubling the ring once.
pub const BORDER_HUG_FRACTION: f64 = 0.20;

/// Default smoothness penalty weight per row step (`|d_row|`).
pub const DEFAULT_SMOOTHNESS: f64 = 0.85;

/// Cost margin per column within which a blocked second path counts as a close rival.
pub const RIVAL_COST_MARGIN_PER_COL: f64 = 0.45;

/// Row exclusion half-width when searching for the runner-up path.
pub const RIVAL_BLOCK_ROWS: usize = 3;

/// Plain-English hover text shown on dashed uncertain sides.
pub const UNSURE_SIDE_HOVER: &str = "lumap is not sure of this side. Drag it if it is wrong.";

/// Per-column status reported by the ring solver.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColumnStatus {
    /// One clear edge won cleanly along this column.
    Confident,
    /// A runner-up path cost nearly as much here (for example, a double moulding).
    TwoEdgesHere,
    /// No reliable edge or the path hugged the ring border even after widening.
    NoEdgeOrUnsure,
}

/// Configuration for [`solve_ring_outline`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RingConfig {
    /// Initial ring half-width in pixels.
    pub radius_px: f64,
    /// Spacing between sample columns around the outline (pixels).
    pub col_spacing_px: f64,
    /// Spacing between offset rows across each normal (pixels).
    pub row_step_px: f64,
    /// Smoothness cost multiplier per `|d_row|` step.
    pub smoothness: f64,
    /// Cost-per-column threshold flagging a competing runner-up path.
    pub rival_margin_per_col: f64,
    /// Row half-width masked around the winner when solving the rival path.
    pub rival_block_rows: usize,
}

impl Default for RingConfig {
    fn default() -> Self {
        Self {
            radius_px: DEFAULT_RING_RADIUS_PX,
            col_spacing_px: COL_SPACING_PX,
            row_step_px: ROW_STEP_PX,
            smoothness: DEFAULT_SMOOTHNESS,
            rival_margin_per_col: RIVAL_COST_MARGIN_PER_COL,
            rival_block_rows: RIVAL_BLOCK_ROWS,
        }
    }
}

/// Additive evidence cues combined into a single cell cost (lower is better).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct CellCues {
    /// Edge probability in `(0, 1]` (converted via `-ln(p)`).
    pub edge_prob: f64,
    /// Extra penalty when both sides belong to planes that should not separate.
    pub same_plane_penalty: f64,
    /// Bonus subtracted on a depth step or attached shadow.
    pub step_or_shadow_bonus: f64,
    /// Small bonus subtracted near a soft mask's 50% boundary.
    pub mask_boundary_bonus: f64,
}

impl CellCues {
    /// Computes the scalar cell cost (lower means a better outline position).
    #[must_use]
    pub fn cost(self) -> f64 {
        let p = if self.edge_prob.is_finite() {
            self.edge_prob.clamp(1e-4, 1.0)
        } else {
            1e-4
        };
        let penalty = if self.same_plane_penalty.is_finite() {
            self.same_plane_penalty.max(0.0)
        } else {
            0.0
        };
        let bonus_a = if self.step_or_shadow_bonus.is_finite() {
            self.step_or_shadow_bonus.max(0.0)
        } else {
            0.0
        };
        let bonus_b = if self.mask_boundary_bonus.is_finite() {
            self.mask_boundary_bonus.max(0.0)
        } else {
            0.0
        };
        -p.ln() + penalty - bonus_a - bonus_b
    }
}

/// Result of solving a closed outline inside the unrolled ring.
#[derive(Debug, Clone, PartialEq)]
pub struct RingSolution {
    /// Snapped closed outline points.
    pub points: Vec<Vec2>,
    /// Optional runner-up outline when a close rival path exists.
    pub rival_points: Option<Vec<Vec2>>,
    /// Per-column status aligned with `points`.
    pub status: Vec<ColumnStatus>,
    /// Row offsets in pixels chosen at each column.
    pub offsets_px: Vec<f64>,
    /// Final ring radius used (doubled once if the first pass hugged the border).
    pub used_radius_px: f64,
    /// True when the solver doubled the ring once because the first pass hugged its border.
    pub widened: bool,
    /// True when the rough outline was kept because no non-border path could be found.
    pub unsure: bool,
    /// Total path cost of the winning closed line.
    pub best_cost: f64,
    /// Total path cost of the blocked runner-up line, if solved.
    pub rival_cost: Option<f64>,
}

/// Computes the exact minimum-cost closed path through a `cols x rows` cost strip.
///
/// Runs DP twice around the ring so the seam wraps cleanly. Returns `(row_indices, total_cost)`.
#[must_use]
pub fn solve_closed_dp(
    costs: &[f64],
    cols: usize,
    rows: usize,
    smoothness: f64,
    blocked: Option<&[bool]>,
) -> Option<(Vec<usize>, f64)> {
    if cols == 0 || rows == 0 || costs.len() != cols * rows {
        return None;
    }
    if let Some(mask) = blocked {
        if mask.len() != costs.len() {
            return None;
        }
    }
    let smooth = if smoothness.is_finite() {
        smoothness.max(0.0)
    } else {
        DEFAULT_SMOOTHNESS
    };
    let big = 1e18_f64;
    let total_steps = cols * 2;
    let mut prev = vec![0.0_f64; rows];
    for (r, previous) in prev.iter_mut().enumerate() {
        *previous = cell_cost(costs, blocked, 0, r, rows, big);
    }
    let mut back = vec![0usize; total_steps * rows];

    for step in 1..total_steps {
        let c = step % cols;
        let mut curr = vec![big; rows];
        for r in 0..rows {
            let cell = cell_cost(costs, blocked, c, r, rows, big);
            if cell >= big * 0.5 {
                continue;
            }
            let r_lo = r.saturating_sub(MAX_ROW_STEP);
            let r_hi = (r + MAX_ROW_STEP).min(rows - 1);
            let mut best_val = big;
            let mut best_prev = r;
            for (pr, &cost) in prev.iter().enumerate().take(r_hi + 1).skip(r_lo) {
                let cand = cost + smooth * (r.abs_diff(pr) as f64) + cell;
                if cand < best_val {
                    best_val = cand;
                    best_prev = pr;
                }
            }
            curr[r] = best_val;
            back[step * rows + r] = best_prev;
        }
        prev = curr;
    }

    let (mut end_row, mut best_cost) = (0usize, big);
    for (r, &v) in prev.iter().enumerate() {
        if v < best_cost {
            best_cost = v;
            end_row = r;
        }
    }
    if best_cost >= big * 0.5 {
        return None;
    }

    // Trace back the second (wrapped) lap so the seam matches its own neighbourhood.
    let mut rev = Vec::with_capacity(cols);
    let mut cur_r = end_row;
    for step in (cols..total_steps).rev() {
        rev.push(cur_r);
        cur_r = back[step * rows + cur_r];
    }
    rev.reverse();
    let mut out = vec![0usize; cols];
    for (i, &r) in rev.iter().enumerate() {
        let c = (cols + i) % cols;
        out[c] = r;
    }
    let single_lap_cost: f64 = (0..cols)
        .map(|c| {
            let next_c = (c + 1) % cols;
            let r0 = out[c];
            let r1 = out[next_c];
            costs[c * rows + r0] + smooth * (r0.abs_diff(r1) as f64)
        })
        .sum();
    Some((out, single_lap_cost))
}

fn cell_cost(
    costs: &[f64],
    blocked: Option<&[bool]>,
    col: usize,
    row: usize,
    rows: usize,
    big: f64,
) -> f64 {
    let idx = col * rows + row;
    if blocked.is_some_and(|m| m[idx]) {
        return big;
    }
    let v = costs[idx];
    if v.is_finite() {
        v
    } else {
        big
    }
}

/// Solves a closed ring around `rough_outline` using caller-supplied cell costs at each `(point)`.
///
/// The cost callback receives the world/image sample position and returns [`CellCues`].
#[must_use]
pub fn solve_ring_outline(
    rough_outline: &[Vec2],
    cfg: RingConfig,
    sample_cues: impl Fn(Vec2) -> CellCues,
) -> RingSolution {
    let spacing = cfg.col_spacing_px.max(0.5);
    let step = cfg.row_step_px.max(0.1);
    let base_r = cfg.radius_px.max(step * 2.0);
    let samples = densify(rough_outline, spacing);
    let normals = outward_normals(&samples);
    if samples.len() < 3 || normals.len() != samples.len() {
        return fallback_unsure(samples, base_r, false);
    }

    let first = solve_pass(&samples, &normals, base_r, step, &cfg, &sample_cues);
    if let Some(sol) = first {
        if !hugs_border(&sol.row_path, sol.rows) {
            return build_output(&samples, &normals, &sol, base_r, step, false);
        }
    }

    let widened_r = base_r * 2.0;
    if let Some(sol) = solve_pass(&samples, &normals, widened_r, step, &cfg, &sample_cues) {
        if !hugs_border(&sol.row_path, sol.rows) {
            return build_output(&samples, &normals, &sol, widened_r, step, true);
        }
    }

    fallback_unsure(samples, widened_r, true)
}

struct PassResult {
    rows: usize,
    row_path: Vec<usize>,
    best_cost: f64,
    rival_path: Option<Vec<usize>>,
    rival_cost: Option<f64>,
    is_close_rival: bool,
}

fn solve_pass(
    samples: &[Vec2],
    normals: &[Vec2],
    radius_px: f64,
    step_px: f64,
    cfg: &RingConfig,
    sample_cues: &impl Fn(Vec2) -> CellCues,
) -> Option<PassResult> {
    let cols = samples.len();
    let half_rows = (radius_px / step_px).round().max(2.0) as usize;
    let rows = half_rows * 2 + 1;
    let mut costs = vec![0.0_f64; cols * rows];

    for c in 0..cols {
        for r in 0..rows {
            let offset = (r as f64 - half_rows as f64) * step_px;
            let pos = samples[c] + normals[c] * offset;
            costs[c * rows + r] = sample_cues(pos).cost();
        }
    }

    let (row_path, best_cost) = solve_closed_dp(&costs, cols, rows, cfg.smoothness, None)?;
    let mut blocked = vec![false; cols * rows];
    for (c, &win_r) in row_path.iter().enumerate() {
        let lo = win_r.saturating_sub(cfg.rival_block_rows);
        let hi = (win_r + cfg.rival_block_rows).min(rows - 1);
        for r in lo..=hi {
            blocked[c * rows + r] = true;
        }
    }
    let rival = solve_closed_dp(&costs, cols, rows, cfg.smoothness, Some(&blocked));
    let (rival_path, rival_cost, is_close_rival) = match rival {
        Some((rp, rc)) => {
            let close = rc - best_cost <= cfg.rival_margin_per_col * (cols as f64);
            (Some(rp), Some(rc), close)
        }
        None => (None, None, false),
    };

    Some(PassResult {
        rows,
        row_path,
        best_cost,
        rival_path,
        rival_cost,
        is_close_rival,
    })
}

fn hugs_border(row_path: &[usize], rows: usize) -> bool {
    if row_path.is_empty() || rows <= 4 {
        return false;
    }
    let hugging = row_path.iter().filter(|&&r| r < 2 || r + 2 >= rows).count();
    (hugging as f64) / (row_path.len() as f64) > BORDER_HUG_FRACTION
}

fn build_output(
    samples: &[Vec2],
    normals: &[Vec2],
    sol: &PassResult,
    radius_px: f64,
    step_px: f64,
    widened: bool,
) -> RingSolution {
    let half_rows = (sol.rows / 2) as f64;
    let offsets_px: Vec<f64> = sol
        .row_path
        .iter()
        .map(|&r| (r as f64 - half_rows) * step_px)
        .collect();
    let points: Vec<Vec2> = samples
        .iter()
        .zip(normals)
        .zip(&offsets_px)
        .map(|((&p, &n), &off)| p + n * off)
        .collect();
    let rival_points = sol.rival_path.as_ref().map(|rp| {
        samples
            .iter()
            .zip(normals)
            .zip(rp)
            .map(|((&p, &n), &r)| p + n * ((r as f64 - half_rows) * step_px))
            .collect()
    });
    let status: Vec<ColumnStatus> = (0..samples.len())
        .map(|c| {
            if sol.is_close_rival
                && sol
                    .rival_path
                    .as_ref()
                    .is_some_and(|rp| rp[c].abs_diff(sol.row_path[c]) >= RIVAL_BLOCK_ROWS)
            {
                ColumnStatus::TwoEdgesHere
            } else {
                ColumnStatus::Confident
            }
        })
        .collect();

    RingSolution {
        points,
        rival_points,
        status,
        offsets_px,
        used_radius_px: radius_px,
        widened,
        unsure: false,
        best_cost: sol.best_cost,
        rival_cost: sol.rival_cost,
    }
}

fn fallback_unsure(samples: Vec<Vec2>, radius_px: f64, widened: bool) -> RingSolution {
    let n = samples.len();
    RingSolution {
        points: samples,
        rival_points: None,
        status: vec![ColumnStatus::NoEdgeOrUnsure; n],
        offsets_px: vec![0.0; n],
        used_radius_px: radius_px,
        widened,
        unsure: true,
        best_cost: 0.0,
        rival_cost: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(l: f64, t: f64, r: f64, b: f64) -> Vec<Vec2> {
        vec![
            Vec2::new(l, t),
            Vec2::new(r, t),
            Vec2::new(r, b),
            Vec2::new(l, b),
        ]
    }

    #[test]
    fn shifted_box_snaps_within_one_pixel_of_true_edge() {
        let true_box = (50.0, 50.0, 130.0, 110.0);
        let rough = rect(56.0, 56.0, 124.0, 104.0);
        let sol = solve_ring_outline(&rough, RingConfig::default(), |p| {
            let dl = (p.x - true_box.0).abs();
            let dr = (p.x - true_box.2).abs();
            let dt = (p.y - true_box.1).abs();
            let db = (p.y - true_box.3).abs();
            let d = dl.min(dr).min(dt).min(db);
            let prob = (-d * d / 1.5).exp().max(0.02);
            CellCues {
                edge_prob: prob,
                ..CellCues::default()
            }
        });
        assert!(!sol.unsure);
        let within_one = sol
            .points
            .iter()
            .filter(|p| {
                let d = (p.x - true_box.0)
                    .abs()
                    .min((p.x - true_box.2).abs())
                    .min((p.y - true_box.1).abs())
                    .min((p.y - true_box.3).abs());
                d <= 1.0
            })
            .count();
        assert!(
            within_one as f64 / sol.points.len() as f64 >= 0.90,
            "snapped {within_one}/{}",
            sol.points.len()
        );
    }

    #[test]
    fn double_moulding_flags_two_edges_and_never_jumps_between_lines() {
        let rough = rect(40.0, 40.0, 120.0, 120.0);
        let sol = solve_ring_outline(&rough, RingConfig::default(), |p| {
            let d_outer = (p.x - 37.0)
                .abs()
                .min((p.x - 123.0).abs())
                .min((p.y - 37.0).abs())
                .min((p.y - 123.0).abs());
            let d_inner = (p.x - 43.0)
                .abs()
                .min((p.x - 117.0).abs())
                .min((p.y - 43.0).abs())
                .min((p.y - 117.0).abs());
            let p_out = (-d_outer * d_outer / 1.2).exp() * 0.95;
            let p_in = (-d_inner * d_inner / 1.2).exp() * 0.92;
            CellCues {
                edge_prob: p_out.max(p_in).max(0.01),
                ..CellCues::default()
            }
        });
        assert!(!sol.unsure);
        assert!(sol.rival_points.is_some());
        assert!(sol.status.iter().any(|&s| s == ColumnStatus::TwoEdgesHere));
        // Adjacent offsets stay smooth (never jumping 6 px between mouldings).
        for pair in sol.offsets_px.windows(2) {
            assert!((pair[1] - pair[0]).abs() <= 1.05, "jump: {pair:?}");
        }
    }

    #[test]
    fn border_hugging_ring_widens_once_and_recovers() {
        let true_box = (36.0, 36.0, 124.0, 124.0);
        let rough = rect(50.0, 50.0, 110.0, 110.0);
        let sol = solve_ring_outline(&rough, RingConfig::default(), |p| {
            let d = (p.x - true_box.0)
                .abs()
                .min((p.x - true_box.2).abs())
                .min((p.y - true_box.1).abs())
                .min((p.y - true_box.3).abs());
            CellCues {
                edge_prob: (-d * d / 1.5).exp().max(0.01),
                ..CellCues::default()
            }
        });
        assert!(sol.widened);
        assert!((sol.used_radius_px - 20.0).abs() < 1e-6);
        assert!(!sol.unsure);
    }

    #[test]
    fn constant_hover_text_matches_plain_words() {
        assert_eq!(
            UNSURE_SIDE_HOVER,
            "lumap is not sure of this side. Drag it if it is wrong."
        );
    }
}
