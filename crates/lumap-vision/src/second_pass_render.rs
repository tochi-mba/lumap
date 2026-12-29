//! Shot planning, pattern rendering, flicker safety, and decoding/merging for
//! [`crate::second_pass`].

use crate::correspondence::Correspondence;
use crate::graycode::Axis;
use crate::second_pass::{
    should_keep_new_reading, PlannedCell, SecondPassPlan, WishKind, CELL_PX, DIM_BORDER_LEVEL,
    LOCAL_PERIOD_PX, MAX_SECOND_PASS_PHOTOS, MIN_CHANGE_HOLD_MS,
};
use crate::Gray;
use std::collections::{HashMap, HashSet};

/// One projected pattern in the shared second pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SecondPassShot {
    /// Default stripe axis (`WishKind::StepEdge` cells may override via `step_axis`).
    pub axis: Axis,
    /// Stripe bit index (`0` = 1 px, `2` = 4 px, `3` = 8 px, `6` = 64 px).
    pub bit: u32,
    /// Quarter-band shift (`0..=3`, shifting phase by `quarter_shift * stripe_width / 4`).
    pub quarter_shift: u8,
    /// True for the inverse pattern of a pair.
    pub inverted: bool,
    /// Active chessboard half (`Some(0)` or `Some(1)`) when isolating glow cells.
    pub glow_phase: Option<u8>,
}

/// One decoded candidate reading from the shared second pass.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SecondPassReading {
    /// Camera pixel coordinates.
    pub cam: (u32, u32),
    /// Decoded projector coordinate `[x, y]`.
    pub proj: [f32; 2],
    /// Estimated per-reading error (projector pixels).
    pub sigma: f64,
    /// True when the reading passed contrast, sum, and band checks.
    pub passed: bool,
    /// Source cell `(cell_x, cell_y)`.
    pub cell: (u32, u32),
}

/// Per-cell summary after attempting to merge a second-pass round.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CellMergeResult {
    /// Cell column index.
    pub cell_x: u32,
    /// Cell row index.
    pub cell_y: u32,
    /// Readings replaced by the second pass.
    pub replaced: usize,
    /// Readings kept from the first pass.
    pub kept_old: usize,
    /// Average change in sigma (`new - old`; negative means better).
    pub mean_sigma_delta: f64,
    /// True when readings in this cell got worse and should fall back to single-box close-up.
    pub got_worse: bool,
}

/// Combined outcome of decoding and merging one second-pass round.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SecondPassMerge {
    /// Total readings replaced.
    pub replaced: usize,
    /// Total existing readings kept unchanged.
    pub kept_old: usize,
    /// Estimated lit projector area improved (projector pixels).
    pub improved_area_px: f64,
    /// Cells whose readings got worse in the shared pass (fall back to single-box close-up).
    pub worse_cells: Vec<(u32, u32)>,
    /// Per-cell outcomes.
    pub cells: Vec<CellMergeResult>,
    /// True if any pair failed the sum check (motion or occlusion during capture).
    pub pair_moved: bool,
}

/// True when holding a pattern for `hold_ms` keeps changes affecting at least a quarter of the
/// picture strictly below three changes per second.
#[must_use]
pub const fn check_flicker_safe(hold_ms: u64, changed_fraction: f64) -> bool {
    if changed_fraction < 0.25 {
        return true;
    }
    hold_ms >= MIN_CHANGE_HOLD_MS
}

/// Checks whether a normal/inverse photo pair satisfies the sum check against `white + black`
/// over pixels with meaningful projector swing.
#[must_use]
pub fn check_pair_sum(a: &Gray, b: &Gray, white: &Gray, black: &Gray, tol_frac: f64) -> bool {
    let n = a.data.len();
    if n == 0 || b.data.len() != n || white.data.len() != n || black.data.len() != n {
        return true;
    }
    let mut checked = 0usize;
    let mut bad = 0usize;
    let tol = tol_frac.clamp(0.05, 0.50);
    for i in (0..n).step_by(4) {
        let w = i32::from(white.data[i]);
        let blk = i32::from(black.data[i]);
        let swing = w - blk;
        if swing < 16 || w >= 250 {
            continue;
        }
        checked += 1;
        let expected = w + blk;
        let got = i32::from(a.data[i]) + i32::from(b.data[i]);
        if f64::from((got - expected).abs()) > f64::from(swing.max(20)) * tol {
            bad += 1;
        }
    }
    if checked < 24 {
        return true;
    }
    (bad as f64 / checked as f64) <= 0.15
}

/// Unwraps a modulo-128 local Gray-code coordinate around a rough projector coordinate known
/// within `+/- 32` px.
#[must_use]
pub fn unwrap_local_128(mod_128: f64, rough: f64) -> Option<f64> {
    if !mod_128.is_finite() || !rough.is_finite() {
        return None;
    }
    let period = f64::from(LOCAL_PERIOD_PX);
    let m = mod_128.rem_euclid(period);
    let base = (rough / period).floor() * period;
    let best = [base - period + m, base + m, base + period + m]
        .into_iter()
        .min_by(|a, b| (a - rough).abs().total_cmp(&(b - rough).abs()))?;
    ((best - rough).abs() <= period * 0.5).then_some(best)
}

/// Builds the ordered list of paired shots for a [`SecondPassPlan`], never exceeding
/// [`MAX_SECOND_PASS_PHOTOS`] (20 photos).
#[must_use]
pub fn shots_for_plan(plan: &SecondPassPlan) -> Vec<SecondPassShot> {
    if plan.cells.is_empty() {
        return Vec::new();
    }
    let has_glow_0 = plan.cells.iter().any(|c| c.glow_phase == Some(0));
    let has_glow_1 = plan.cells.iter().any(|c| c.glow_phase == Some(1));
    let phases: Vec<Option<u8>> = match (has_glow_0, has_glow_1) {
        (true, true) => vec![Some(0), Some(1)],
        (true, false) => vec![Some(0)],
        (false, true) => vec![Some(1)],
        (false, false) => vec![None],
    };
    let total_pairs_cap = (plan.total_photos.min(MAX_SECOND_PASS_PHOTOS)) / 2;
    let max_pairs = total_pairs_cap.max(1);
    let pairs_per_phase = (max_pairs / phases.len()).max(1);
    let bits_x_count = pairs_per_phase.div_ceil(2).min(5);
    let bits_y_count = pairs_per_phase.saturating_sub(bits_x_count).min(5);
    let any_full = plan.cells.iter().any(|c| !c.local_code);
    let top_bit_x = if any_full {
        top_bit_for(plan.proj_w).max(6)
    } else {
        6
    };
    let top_bit_y = if any_full {
        top_bit_for(plan.proj_h).max(6)
    } else {
        6
    };
    let mut shots = Vec::with_capacity(max_pairs * 2);
    for glow_phase in phases {
        append_axis_pairs(&mut shots, Axis::X, top_bit_x, bits_x_count, glow_phase);
        append_axis_pairs(&mut shots, Axis::Y, top_bit_y, bits_y_count, glow_phase);
    }
    shots.truncate(MAX_SECOND_PASS_PHOTOS - (MAX_SECOND_PASS_PHOTOS % 2));
    shots
}

fn top_bit_for(dim: u32) -> u32 {
    if dim <= 1 {
        0
    } else {
        (32 - (dim - 1).leading_zeros()).saturating_sub(1)
    }
}

fn append_axis_pairs(
    out: &mut Vec<SecondPassShot>,
    axis: Axis,
    top_bit: u32,
    count: usize,
    glow_phase: Option<u8>,
) {
    for step in 0..count {
        if out.len() + 2 > MAX_SECOND_PASS_PHOTOS {
            return;
        }
        let bit = top_bit.saturating_sub(step as u32);
        let quarter_shift = (step % 4) as u8;
        for inverted in [false, true] {
            out.push(SecondPassShot {
                axis,
                bit,
                quarter_shift,
                inverted,
                glow_phase,
            });
        }
    }
}

/// Renders one second-pass shot at projector resolution, enforcing safe brightness levels,
/// 8 px dim borders between sharply different neighbours, and chessboard glow isolation.
#[must_use]
pub fn render_shot(plan: &SecondPassPlan, shot: SecondPassShot) -> Gray {
    let glow_coords: HashSet<(u32, u32)> = plan
        .cells
        .iter()
        .filter(|c| c.kind == WishKind::Glow && shot.glow_phase == c.glow_phase)
        .map(|c| (c.cell_x, c.cell_y))
        .collect();
    let active_cells: HashMap<(u32, u32), &PlannedCell> = plan
        .cells
        .iter()
        .filter(|c| cell_is_lit(c, shot.glow_phase, &glow_coords))
        .map(|c| ((c.cell_x, c.cell_y), c))
        .collect();

    Gray::from_fn(plan.proj_w, plan.proj_h, |x, y| {
        let key = (x / CELL_PX, y / CELL_PX);
        let Some(cell) = active_cells.get(&key) else {
            return 0;
        };
        let lx = x % CELL_PX;
        let ly = y % CELL_PX;
        if cell.border_px > 0 && is_on_border(lx, ly, cell.border_px) {
            return DIM_BORDER_LEVEL.min(cell.level);
        }
        let axis = cell.step_axis.unwrap_or(shot.axis);
        let raw = match axis {
            Axis::X => x,
            Axis::Y => y,
        };
        let on = stripe_bit_on(raw, cell, shot);
        if on ^ shot.inverted {
            cell.level
        } else {
            cell.level / 8
        }
    })
}

fn cell_is_lit(
    cell: &PlannedCell,
    shot_phase: Option<u8>,
    active_glow: &HashSet<(u32, u32)>,
) -> bool {
    let Some(phase) = shot_phase else {
        return true;
    };
    if cell.kind == WishKind::Glow {
        return cell.glow_phase == Some(phase);
    }
    // Keep immediate neighbours of currently lit glow cells dark so bright light never floods.
    let neighbours = [
        (cell.cell_x.wrapping_sub(1), cell.cell_y),
        (cell.cell_x + 1, cell.cell_y),
        (cell.cell_x, cell.cell_y.wrapping_sub(1)),
        (cell.cell_x, cell.cell_y + 1),
    ];
    !neighbours.iter().any(|nb| active_glow.contains(nb))
}

fn is_on_border(lx: u32, ly: u32, border_px: u32) -> bool {
    let max = CELL_PX.saturating_sub(border_px);
    lx < border_px || ly < border_px || lx >= max || ly >= max
}

fn stripe_bit_on(coord: u32, cell: &PlannedCell, shot: SecondPassShot) -> bool {
    let width = 1u32 << shot.bit.min(12);
    let shift = (width * u32::from(shot.quarter_shift)) / 4;
    let shifted = coord.wrapping_add(shift);
    let v = if cell.local_code {
        shifted % LOCAL_PERIOD_PX
    } else {
        shifted
    };
    let gray = v ^ (v >> 1);
    ((gray >> shot.bit.min(12)) & 1) != 0
}

/// Applies pre-decoded second-pass candidate readings into `corr`, enforcing the replacement
/// rule ([`should_keep_new_reading`]) and flagging cells whose error got worse.
pub fn merge_readings(
    plan: &SecondPassPlan,
    readings: &[SecondPassReading],
    corr: &mut Correspondence,
    old_sigma: &mut [f64],
    old_flagged: &[bool],
) -> SecondPassMerge {
    let mut cell_stats: HashMap<(u32, u32), (usize, usize, f64, usize)> = HashMap::new();
    let mut replaced = 0usize;
    let mut kept_old = 0usize;

    for r in readings {
        let (cx, cy) = r.cam;
        if cx >= corr.cam_w || cy >= corr.cam_h {
            continue;
        }
        let i = (cy * corr.cam_w + cx) as usize;
        let prev_sigma = old_sigma.get(i).copied().unwrap_or(f64::INFINITY);
        let prev_flag = old_flagged.get(i).copied().unwrap_or(false);
        let diff_px = corr.get(cx, cy).map_or(0.0, |old| {
            (old.x - f64::from(r.proj[0]))
                .abs()
                .max((old.y - f64::from(r.proj[1])).abs())
        });
        let entry = cell_stats.entry(r.cell).or_insert((0, 0, 0.0, 0));
        if r.sigma.is_finite() && prev_sigma.is_finite() {
            entry.2 += r.sigma - prev_sigma;
            entry.3 += 1;
        }
        if r.passed && should_keep_new_reading(prev_sigma, prev_flag, r.sigma, r.passed, diff_px) {
            corr.proj[i] = r.proj;
            corr.confidence[i] = 255;
            if let Some(slot) = old_sigma.get_mut(i) {
                *slot = r.sigma;
            }
            replaced += 1;
            entry.0 += 1;
        } else {
            kept_old += 1;
            entry.1 += 1;
        }
    }

    let mut worse_cells = Vec::new();
    let mut cells = Vec::new();
    let mut improved_cells = 0usize;
    for c in &plan.cells {
        let key = (c.cell_x, c.cell_y);
        let (rep, kept, delta_sum, delta_n) =
            cell_stats.get(&key).copied().unwrap_or((0, 0, 0.0, 0));
        let mean_sigma_delta = if delta_n > 0 {
            delta_sum / delta_n as f64
        } else {
            0.0
        };
        let got_worse = delta_n > 0 && mean_sigma_delta > 0.05 && rep == 0;
        if got_worse {
            worse_cells.push(key);
        } else if rep > 0 {
            improved_cells += 1;
        }
        cells.push(CellMergeResult {
            cell_x: c.cell_x,
            cell_y: c.cell_y,
            replaced: rep,
            kept_old: kept,
            mean_sigma_delta,
            got_worse,
        });
    }
    let improved_area_px = (improved_cells as f64) * f64::from(CELL_PX * CELL_PX);
    SecondPassMerge {
        replaced,
        kept_old,
        improved_area_px,
        worse_cells,
        cells,
        pair_moved: false,
    }
}

/// Decodes paired second-pass photos against the rough first-pass correspondence and merges
/// accepted improvements.
#[allow(clippy::too_many_arguments)]
pub fn decode_and_merge(
    plan: &SecondPassPlan,
    shots: &[SecondPassShot],
    photos: &[Gray],
    white: &Gray,
    black: &Gray,
    corr: &mut Correspondence,
    old_sigma: &mut [f64],
    old_flagged: &[bool],
) -> SecondPassMerge {
    if shots.len() != photos.len() || shots.len() < 2 {
        return SecondPassMerge::default();
    }
    let mut pair_moved = false;
    let mut pairs: Vec<(SecondPassShot, &Gray, &Gray)> = Vec::new();
    let mut idx = 0;
    while idx + 1 < shots.len() {
        let shot = shots[idx];
        let a = &photos[idx];
        let b = &photos[idx + 1];
        if !check_pair_sum(a, b, white, black, 0.20) {
            pair_moved = true;
        }
        pairs.push((shot, a, b));
        idx += 2;
    }

    let cell_map: HashMap<(u32, u32), &PlannedCell> = plan
        .cells
        .iter()
        .map(|c| ((c.cell_x, c.cell_y), c))
        .collect();
    let mut candidates = Vec::new();
    for cy in 0..corr.cam_h {
        for cx in 0..corr.cam_w {
            let Some(rough) = corr.get(cx, cy) else {
                continue;
            };
            let key = ((rough.x as u32) / CELL_PX, (rough.y as u32) / CELL_PX);
            let Some(cell) = cell_map.get(&key) else {
                continue;
            };
            if let Some(reading) =
                decode_pixel((cx, cy), [rough.x, rough.y], cell, &pairs, corr.cam_w)
            {
                candidates.push(reading);
            }
        }
    }
    let mut out = merge_readings(plan, &candidates, corr, old_sigma, old_flagged);
    out.pair_moved = pair_moved;
    out
}

fn decode_pixel(
    cam: (u32, u32),
    rough: [f64; 2],
    cell: &PlannedCell,
    pairs: &[(SecondPassShot, &Gray, &Gray)],
    cam_w: u32,
) -> Option<SecondPassReading> {
    let pi = (cam.1 * cam_w + cam.0) as usize;
    let mut bits = [Vec::<(u32, bool)>::new(), Vec::<(u32, bool)>::new()];
    let mut contrast_sum = 0.0f64;
    let mut count = 0usize;
    for (shot, a, b) in pairs {
        if let Some(p) = shot.glow_phase {
            if cell.kind == WishKind::Glow && cell.glow_phase != Some(p) {
                continue;
            }
        }
        let (va, vb) = (a.data.get(pi)?, b.data.get(pi)?);
        let diff = f64::from(va.abs_diff(*vb));
        if diff < 4.0 {
            continue;
        }
        let axis = cell.step_axis.unwrap_or(shot.axis);
        let slot = match axis {
            Axis::X => 0,
            Axis::Y => 1,
        };
        bits[slot].push((shot.bit, va > vb));
        contrast_sum += diff;
        count += 1;
    }
    if count == 0 {
        return None;
    }
    let mut proj = [rough[0] as f32, rough[1] as f32];
    let mut finest_band = 16.0f64;
    for slot in 0..2 {
        if bits[slot].is_empty() {
            continue;
        }
        bits[slot].sort_by_key(|(bit, _)| std::cmp::Reverse(*bit));
        let mut gray_val = 0u32;
        let mut lowest = 6u32;
        for &(bit, on) in &bits[slot] {
            if on {
                gray_val |= 1u32 << bit.min(12);
            }
            lowest = lowest.min(bit);
        }
        let decoded = from_gray(gray_val);
        let coord = if cell.local_code {
            unwrap_local_128(f64::from(decoded % LOCAL_PERIOD_PX), rough[slot])?
        } else {
            f64::from(decoded)
        };
        proj[slot] = coord as f32;
        finest_band = finest_band.min(f64::from(1u32 << lowest.min(12)));
    }
    let mean_contrast = contrast_sum / count as f64;
    let sigma = (finest_band / 3.464) * (16.0 / mean_contrast.max(4.0)).min(2.0);
    Some(SecondPassReading {
        cam,
        proj,
        sigma: sigma.max(0.05),
        passed: mean_contrast >= 6.0,
        cell: (cell.cell_x, cell.cell_y),
    })
}

fn from_gray(mut g: u32) -> u32 {
    let mut mask = g >> 1;
    while mask != 0 {
        g ^= mask;
        mask >>= 1;
    }
    g
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::second_pass::{plan_second_pass, CellWish};

    fn make_wish(cx: u32, cy: u32, kind: WishKind, level: u8, known: bool) -> CellWish {
        CellWish {
            cell_x: cx,
            cell_y: cy,
            kind,
            area_px: 4096.0,
            expected_error_drop: 1.5,
            suggested_level: level,
            finest_stripe_px: 8,
            knows_rough_place: known,
            axis_across: None,
        }
    }

    #[test]
    fn shots_never_exceed_budget_and_isolate_glow_chessboard_and_borders() {
        let wishes = vec![
            make_wish(0, 0, WishKind::Clipped, 110, true),
            make_wish(1, 0, WishKind::Coarse, 210, true),
            make_wish(3, 0, WishKind::Glow, 170, true),
            make_wish(4, 0, WishKind::Glow, 170, true),
        ];
        let plan = plan_second_pass(384, 128, 384.0 * 128.0, &wishes, 1);
        let shots = shots_for_plan(&plan);
        assert!(!shots.is_empty());
        assert!(shots.len() <= MAX_SECOND_PASS_PHOTOS);
        assert_eq!(shots.len() % 2, 0);

        let phase0_shot = shots.iter().copied().find(|s| s.glow_phase == Some(0));
        let phase1_shot = shots.iter().copied().find(|s| s.glow_phase == Some(1));
        assert!(phase0_shot.is_some() && phase1_shot.is_some());
        if let (Some(s0), Some(s1)) = (phase0_shot, phase1_shot) {
            let f0 = render_shot(&plan, s0);
            let f1 = render_shot(&plan, s1);
            // Glow cell (3,0) is phase 1, (4,0) is phase 0 -> never lit simultaneously.
            let g3_in_0 = f0.get(3 * CELL_PX + 32, 32);
            let g4_in_0 = f0.get(4 * CELL_PX + 32, 32);
            let g3_in_1 = f1.get(3 * CELL_PX + 32, 32);
            let g4_in_1 = f1.get(4 * CELL_PX + 32, 32);
            assert_eq!(g3_in_0, 0);
            assert!(g4_in_0 > 0);
            assert!(g3_in_1 > 0);
            assert_eq!(g4_in_1, 0);
            // Border on cell (0,0) next to (1,0) uses dim border level.
            assert_eq!(f0.get(0, 32), DIM_BORDER_LEVEL);
        }
    }

    #[test]
    fn unwrap_local_128_and_flicker_safety_hold() {
        assert_eq!(unwrap_local_128(10.0, 265.0), Some(266.0));
        assert_eq!(unwrap_local_128(120.0, 128.0), Some(120.0));
        assert_eq!(unwrap_local_128(5.0, 130.0), Some(133.0));
        assert!(check_flicker_safe(MIN_CHANGE_HOLD_MS, 0.8));
        assert!(!check_flicker_safe(200, 0.8));
        assert!(check_flicker_safe(100, 0.1));
    }

    fn empty_corr(cam_w: u32, cam_h: u32, proj_w: u32, proj_h: u32) -> Correspondence {
        let n = (cam_w * cam_h) as usize;
        Correspondence {
            cam_w,
            cam_h,
            proj_w,
            proj_h,
            proj: vec![[f32::NAN; 2]; n],
            confidence: vec![0; n],
            band: Vec::new(),
        }
    }

    #[test]
    fn decode_and_merge_replaces_only_improved_or_flagged_readings() {
        let mut plan_wishes = vec![make_wish(0, 0, WishKind::Clipped, 110, true)];
        plan_wishes[0].finest_stripe_px = 8;
        let plan = plan_second_pass(128, 64, 8192.0, &plan_wishes, 1);
        let mut corr = empty_corr(4, 2, 128, 64);
        corr.proj[0] = [10.0, 10.0];
        corr.confidence[0] = 200;
        corr.proj[1] = [20.0, 20.0];
        corr.confidence[1] = 200;
        let mut old_sigma = vec![0.9; 8];
        let old_flagged = vec![false, true, false, false, false, false, false, false];
        let readings = vec![
            SecondPassReading {
                cam: (0, 0),
                proj: [10.4, 10.2],
                sigma: 0.3,
                passed: true,
                cell: (0, 0),
            },
            SecondPassReading {
                cam: (1, 0),
                proj: [28.0, 22.0],
                sigma: 0.6,
                passed: true,
                cell: (0, 0),
            },
        ];
        let out = merge_readings(&plan, &readings, &mut corr, &mut old_sigma, &old_flagged);
        assert_eq!(out.replaced, 2);
        assert_eq!(out.kept_old, 0);
        assert!(out.improved_area_px > 0.0);
        assert!(out.worse_cells.is_empty());
        assert!((f64::from(corr.proj[0][0]) - 10.4).abs() < 1e-4);
        assert!((f64::from(corr.proj[1][0]) - 28.0).abs() < 1e-4);
    }

    #[test]
    fn worse_shared_cell_is_flagged_for_single_box_fallback() {
        let wishes = vec![make_wish(0, 0, WishKind::Glow, 160, true)];
        let plan = plan_second_pass(128, 64, 8192.0, &wishes, 1);
        let mut corr = empty_corr(2, 1, 128, 64);
        corr.proj[0] = [10.0, 10.0];
        corr.confidence[0] = 255;
        let mut old_sigma = vec![0.2; 2];
        let old_flagged = vec![false; 2];
        let readings = vec![SecondPassReading {
            cam: (0, 0),
            proj: [10.1, 10.1],
            sigma: 0.9,
            passed: true,
            cell: (0, 0),
        }];
        let out = merge_readings(&plan, &readings, &mut corr, &mut old_sigma, &old_flagged);
        assert_eq!(out.replaced, 0);
        assert_eq!(out.worse_cells, vec![(0, 0)]);
    }
}
