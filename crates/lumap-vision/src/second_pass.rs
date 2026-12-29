//! Single-door second-pass planner: replaces up to six separate close-ups with one short pass
//! of at most [`MAX_SECOND_PASS_PHOTOS`] photos serving every doubtful cell together.
//!
//! The projector picture is split into `64 x 64` px cells. Every stage hands in [`CellWish`]
//! entries (clipped, coarse, glow, step edge, undecided plane); each cell keeps its highest-value
//! wish (`area_px * expected_error_drop`). Glow cells split into chessboard halves so bright
//! neighbours cannot flood them, and neighbours with very different brightness get an 8 px dim
//! border.

use crate::doubt::{self, Input as DoubtInput, Reason, Stats as DoubtStats};
use crate::graycode::Axis;
use crate::Gray;
use std::collections::HashMap;

#[path = "second_pass_render.rs"]
mod render;
pub use render::{
    check_flicker_safe, check_pair_sum, decode_and_merge, merge_readings, render_shot,
    shots_for_plan, unwrap_local_128, CellMergeResult, SecondPassMerge, SecondPassReading,
    SecondPassShot,
};

/// Side length of each planning cell in projector pixels.
pub const CELL_PX: u32 = 64;
/// Repeating period for local Gray-code cells whose rough place is known within 32 px.
pub const LOCAL_PERIOD_PX: u32 = 128;
/// Tolerance within which a cell's rough place counts as known (projector pixels).
pub const KNOWN_PLACE_TOL_PX: f64 = 32.0;
/// Hard budget for extra photos in one second pass (audit C26).
pub const MAX_SECOND_PASS_PHOTOS: usize = 20;
/// Dim border separating adjacent cells whose brightness differs sharply (projector pixels).
pub const BORDER_PX: u32 = 8;
/// Brightness of the dim border between neighbouring cells with sharply different levels.
pub const DIM_BORDER_LEVEL: u8 = 20;
/// Minimum brightness gap (0..=255) triggering an 8 px dim border between neighbours.
pub const BORDER_LEVEL_GAP: u8 = 40;
/// Safe minimum projection level in the second pass (0..=255).
pub const MIN_SAFE_LEVEL: u8 = 40;
/// Safe maximum projection level in the second pass so cells never clip white.
pub const MAX_SAFE_LEVEL: u8 = 230;
/// Target lower share of camera range (60%).
pub const MIN_RANGE_SHARE: f64 = 0.60;
/// Target upper share of camera range (85%).
pub const MAX_RANGE_SHARE: f64 = 0.85;
/// Minimum hold per pattern (ms) so changes over a quarter of the picture stay under 3/s.
pub const MIN_CHANGE_HOLD_MS: u64 = 340;
/// Minimum share of lit area that must improve to run a second round (2%).
pub const MIN_ROUND_IMPROVEMENT: f64 = 0.02;
/// Maximum automatic rounds of the second pass.
pub const MAX_ROUNDS: u8 = 2;
/// Share of the projector picture full-code cells must exceed to be scheduled.
pub const MIN_FULL_CODE_SHARE: f64 = 0.02;
/// Lower bound of the short plane-refit close-up sequence.
pub const SHORT_CLOSEUP_MIN_PHOTOS: usize = 12;
/// Upper bound of the short plane-refit close-up sequence.
pub const SHORT_CLOSEUP_MAX_PHOTOS: usize = 18;
/// Minimum error improvement (camera px) required to keep refitting undecided planes.
pub const PLANE_REFIT_MIN_GAIN_PX: f64 = 0.2;
/// Progress line shown while the second pass runs.
pub const PROGRESS_LINE: &str = "Looking again at the parts lumap is not sure of";
/// Notice shown once when motion forces a pair repeat.
pub const MOVED_ONCE_LINE: &str = "Something moved. Taking that photo again.";

/// Why a cell asked for extra light in the second pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WishKind {
    /// Highlight clipped white in the first pass.
    Clipped,
    /// Only coarse stripe bands decoded.
    Coarse,
    /// Bounced light flipped wide stripes.
    Glow,
    /// Depth-step edge needing directional stripes.
    StepEdge,
    /// Plane, join, or curve left undecided by the fit.
    UndecidedPlane,
}

/// One cell wish handed into the second pass by any scan stage.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CellWish {
    /// Cell column index (`px / CELL_PX`).
    pub cell_x: u32,
    /// Cell row index (`py / CELL_PX`).
    pub cell_y: u32,
    /// Reason this cell wants re-reading.
    pub kind: WishKind,
    /// Doubtful pixel area represented by this wish.
    pub area_px: f64,
    /// Expected error reduction (camera pixels).
    pub expected_error_drop: f64,
    /// Suggested projection brightness (`0..=255`, targeting 60..85% of camera range).
    pub suggested_level: u8,
    /// Finest stripe width worth showing here (projector pixels).
    pub finest_stripe_px: u32,
    /// True when rough projector position is already known within 32 px.
    pub knows_rough_place: bool,
    /// Optional edge-normal direction for step-edge cells.
    pub axis_across: Option<(f64, f64)>,
}

impl CellWish {
    /// Priority value (`area_px * expected_error_drop`).
    #[must_use]
    pub fn value(&self) -> f64 {
        self.area_px.max(0.0) * self.expected_error_drop.max(0.0)
    }
}

/// Planned pattern parameters for one active cell in the second pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlannedCell {
    /// Cell column index.
    pub cell_x: u32,
    /// Cell row index.
    pub cell_y: u32,
    /// Winning wish kind for this cell.
    pub kind: WishKind,
    /// Safe projection level (`<= 230`, never intentionally clipping).
    pub level: u8,
    /// Stripe width to show (projector pixels).
    pub stripe_px: u32,
    /// True when using a local repeating 128 px code instead of a full code.
    pub local_code: bool,
    /// Chessboard half (`0` or `1`) for glow cells so bright neighbours do not flood them.
    pub glow_phase: Option<u8>,
    /// Dim border width separating sharply different neighbours (0 or [`BORDER_PX`]).
    pub border_px: u32,
    /// Number of photo pairs this cell needs.
    pub pairs_needed: usize,
    /// Preferred stripe direction across a step edge, when the cell is a [`WishKind::StepEdge`].
    pub step_axis: Option<Axis>,
}

/// Reason a fitted plane, join, or region asked for extra short close-up readings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PlaneQuestionKind {
    /// Face expected error exceeds 1 camera pixel.
    HighErrorFace,
    /// Join between adjacent faces is still marked unknown.
    UnknownJoin,
    /// Curve versus plane decision is within a whisker.
    CurveOrPlane,
    /// Region covers > 0.1% of the picture with fewer than 12 fine readings.
    SparseRegion,
}

/// One undecided plane/join/region question feeding the single-door second pass.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlaneQuestion {
    /// Projector pixel box `[x, y, w, h]`.
    pub area: [u32; 4],
    /// Why the fit could not decide here.
    pub kind: PlaneQuestionKind,
    /// Expected error in camera pixels.
    pub expected_error_px: f64,
    /// Fine readings already collected in this region.
    pub fine_readings: usize,
    /// Suggested projection brightness (`0..=255`).
    pub suggested_level: u8,
    /// Finest stripe width that read in stage one (projector pixels).
    pub finest_readable_px: u32,
}

/// Complete single-pass plan respecting [`MAX_SECOND_PASS_PHOTOS`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecondPassPlan {
    /// Projector width in pixels.
    pub proj_w: u32,
    /// Projector height in pixels.
    pub proj_h: u32,
    /// Cells scheduled in this shared pass.
    pub cells: Vec<PlannedCell>,
    /// Total photos required (`<= MAX_SECOND_PASS_PHOTOS`).
    pub total_photos: usize,
    /// One-based round number (`1..=MAX_ROUNDS`).
    pub round: u8,
    /// Cells deferred to the single-box close-up fallback because budget ran out.
    pub fallback_full_boxes: Vec<(u32, u32)>,
}

/// Computes a safe projection brightness targeting 60% to 85% of camera range without clipping.
#[must_use]
pub fn safe_level_for_range(white: u8, black: u8, gain: f64) -> u8 {
    let g = if gain.is_finite() && gain > 0.0 {
        gain
    } else {
        1.0
    };
    let w = (f64::from(white) * g).clamp(0.0, 255.0);
    let b = (f64::from(black) * g).clamp(0.0, 255.0);
    let swing = (w - b).max(1.0);
    let target_mid = 255.0 * f64::midpoint(MIN_RANGE_SHARE, MAX_RANGE_SHARE);
    let raw = 255.0 * (target_mid - b).max(0.0) / swing;
    // Never intentionally push a cell above the safe non-clipping cap.
    (raw.round()
        .clamp(f64::from(MIN_SAFE_LEVEL), f64::from(MAX_SAFE_LEVEL))) as u8
}

/// Chooses the dominant stripe axis across a step-edge normal `(nx, ny)`.
fn step_axis_of(axis_across: Option<(f64, f64)>) -> Option<Axis> {
    let (nx, ny) = axis_across?;
    if !nx.is_finite() || !ny.is_finite() || (nx == 0.0 && ny == 0.0) {
        return None;
    }
    if nx.abs() >= ny.abs() {
        Some(Axis::X)
    } else {
        Some(Axis::Y)
    }
}

/// Plans one shared second pass from all submitted cell wishes, capping photo count at
/// [`MAX_SECOND_PASS_PHOTOS`] (20 photos).
#[must_use]
pub fn plan_second_pass(
    proj_w: u32,
    proj_h: u32,
    _lit_area_px: f64,
    wishes: &[CellWish],
    round: u8,
) -> SecondPassPlan {
    let total_pic_area = f64::from(proj_w.max(1)) * f64::from(proj_h.max(1));
    let mut best_by_cell: HashMap<(u32, u32), CellWish> = HashMap::new();
    for &wish in wishes {
        let key = (wish.cell_x, wish.cell_y);
        let replace = best_by_cell
            .get(&key)
            .is_none_or(|prev| wish.value() > prev.value());
        if replace {
            best_by_cell.insert(key, wish);
        }
    }
    let full_code_area: f64 = best_by_cell
        .values()
        .filter(|w| !w.knows_rough_place)
        .map(|w| w.area_px.max(0.0))
        .sum();
    let allow_full_code = full_code_area > total_pic_area * MIN_FULL_CODE_SHARE;
    let mut ranked: Vec<CellWish> = best_by_cell
        .into_values()
        .filter(|w| w.knows_rough_place || allow_full_code)
        .collect();
    ranked.sort_by(|a, b| b.value().total_cmp(&a.value()));

    let mut cells: Vec<PlannedCell> = Vec::new();
    let mut fallback_full_boxes: Vec<(u32, u32)> = Vec::new();
    let mut max_pairs = 0usize;
    for w in ranked {
        let local_code = w.knows_rough_place;
        let step_axis = if w.kind == WishKind::StepEdge {
            step_axis_of(w.axis_across)
        } else {
            None
        };
        let pairs_per_axis = if w.finest_stripe_px <= 4 { 5 } else { 4 };
        let pairs_needed = if !local_code {
            10
        } else if step_axis.is_some() {
            pairs_per_axis
        } else {
            pairs_per_axis * 2
        };
        let glow_phase = (w.kind == WishKind::Glow).then_some(((w.cell_x + w.cell_y) & 1) as u8);
        let projected_pairs = pairs_needed.max(max_pairs);
        let projected_photos = projected_pairs * 2;
        if projected_photos > MAX_SECOND_PASS_PHOTOS {
            fallback_full_boxes.push((w.cell_x, w.cell_y));
            continue;
        }
        max_pairs = projected_pairs;
        cells.push(PlannedCell {
            cell_x: w.cell_x,
            cell_y: w.cell_y,
            kind: w.kind,
            level: w.suggested_level.clamp(MIN_SAFE_LEVEL, MAX_SAFE_LEVEL),
            stripe_px: w.finest_stripe_px.max(4),
            local_code,
            glow_phase,
            border_px: 0,
            pairs_needed,
            step_axis,
        });
    }
    apply_borders(&mut cells);
    let total_photos = (max_pairs * 2).min(MAX_SECOND_PASS_PHOTOS);
    SecondPassPlan {
        proj_w,
        proj_h,
        cells,
        total_photos,
        round: round.clamp(1, MAX_ROUNDS),
        fallback_full_boxes,
    }
}

fn apply_borders(cells: &mut [PlannedCell]) {
    let levels: HashMap<(u32, u32), u8> = cells
        .iter()
        .map(|c| ((c.cell_x, c.cell_y), c.level))
        .collect();
    for c in cells {
        let sharp_neighbour = [
            (c.cell_x.wrapping_sub(1), c.cell_y),
            (c.cell_x + 1, c.cell_y),
            (c.cell_x, c.cell_y.wrapping_sub(1)),
            (c.cell_x, c.cell_y + 1),
        ]
        .into_iter()
        .any(|nb| {
            levels
                .get(&nb)
                .is_some_and(|&lv| lv.abs_diff(c.level) > BORDER_LEVEL_GAP)
        });
        if sharp_neighbour {
            c.border_px = BORDER_PX;
        }
    }
}

/// Converts a single [`doubt::Reason`] and tile stats into a [`CellWish`].
#[must_use]
pub fn wish_from_doubt(
    reason: Reason,
    stats: &DoubtStats,
    cell_x: u32,
    cell_y: u32,
    area_px: f64,
) -> CellWish {
    let settings = doubt::choose(reason, stats);
    let kind = match reason {
        Reason::Glare => WishKind::Clipped,
        Reason::Glow => WishKind::Glow,
        Reason::Edge => WishKind::StepEdge,
        Reason::PlaneNotSure => WishKind::UndecidedPlane,
        Reason::Washed | Reason::Dark | Reason::Unread | Reason::Uneven | Reason::Coarse => {
            WishKind::Coarse
        }
    };
    let knows_rough_place = reason != Reason::Unread || stats.shares.unread < 0.8;
    let finest_stripe_px = 1u32 << settings.finest.min(4);
    CellWish {
        cell_x,
        cell_y,
        kind,
        area_px,
        expected_error_drop: stats.doubt().max(0.25) * 2.0,
        suggested_level: settings.level.clamp(MIN_SAFE_LEVEL, MAX_SAFE_LEVEL),
        finest_stripe_px: finest_stripe_px.max(4),
        knows_rough_place,
        axis_across: None,
    }
}

/// Collects [`CellWish`] entries from [`doubt::Input`] so `doubt.rs` hands all doubts into this
/// single door instead of launching separate close-up passes.
#[must_use]
pub fn wishes_from_doubt(input: &DoubtInput<'_>) -> Vec<CellWish> {
    let tiles = input.tiles();
    let cell_area = f64::from(CELL_PX * CELL_PX);
    let mut wishes = Vec::new();
    for r in 0..tiles.rows {
        for c in 0..tiles.cols {
            let Some(reason) = tiles.doubtful(c, r) else {
                continue;
            };
            if let Some(stats) = tiles.at(c, r) {
                wishes.push(wish_from_doubt(reason, stats, c, r, cell_area));
            }
        }
    }
    wishes
}

/// Converts undecided plane/join/region questions into ranked [`CellWish`] entries for the
/// shared second pass (filtering sparse regions to `> 0.1%` of the picture and `< 12` fine
/// readings, and faces to `> 1.0` camera px expected error).
#[must_use]
pub fn wishes_from_planes(proj_w: u32, proj_h: u32, questions: &[PlaneQuestion]) -> Vec<CellWish> {
    let pic_area = f64::from(proj_w.max(1)) * f64::from(proj_h.max(1));
    let mut wishes = Vec::new();
    for q in questions {
        let [x, y, w, h] = q.area;
        let area_px = f64::from(w) * f64::from(h);
        if area_px <= 0.0 {
            continue;
        }
        let qualifies = match q.kind {
            PlaneQuestionKind::HighErrorFace => q.expected_error_px > 1.0,
            PlaneQuestionKind::UnknownJoin | PlaneQuestionKind::CurveOrPlane => true,
            PlaneQuestionKind::SparseRegion => q.fine_readings < 12 && area_px > pic_area * 0.001,
        };
        if !qualifies {
            continue;
        }
        let x0 = x / CELL_PX;
        let y0 = y / CELL_PX;
        let x1 = (x.saturating_add(w).saturating_sub(1)) / CELL_PX;
        let y1 = (y.saturating_add(h).saturating_sub(1)) / CELL_PX;
        let cell_count = f64::from((x1 - x0 + 1) * (y1 - y0 + 1)).max(1.0);
        let drop = q.expected_error_px.max(0.4);
        let stripe_px = q.finest_readable_px.max(4);
        for cy in y0..=y1 {
            for cx in x0..=x1 {
                wishes.push(CellWish {
                    cell_x: cx,
                    cell_y: cy,
                    kind: WishKind::UndecidedPlane,
                    area_px: area_px / cell_count,
                    expected_error_drop: drop,
                    suggested_level: q.suggested_level.clamp(MIN_SAFE_LEVEL, MAX_SAFE_LEVEL),
                    finest_stripe_px: stripe_px,
                    knows_rough_place: true,
                    axis_across: None,
                });
            }
        }
    }
    wishes.sort_by(|a, b| b.value().total_cmp(&a.value()));
    wishes
}

/// Lightweight wish extraction from white/black/glow photos so [`ScanSession`] can plan the
/// single second pass right after the first capture sequence finishes.
#[must_use]
pub fn wishes_from_wb(
    proj_w: u32,
    proj_h: u32,
    white: &Gray,
    black: &Gray,
    glow: Option<&Gray>,
) -> Vec<CellWish> {
    let cols = proj_w.div_ceil(CELL_PX);
    let rows = proj_h.div_ceil(CELL_PX);
    let (cw, ch) = (white.width, white.height);
    if cw == 0 || ch == 0 || black.width != cw || black.height != ch {
        return Vec::new();
    }
    let mut wishes = Vec::new();
    for cy in 0..rows {
        for cx in 0..cols {
            let x0 = ((cx * CELL_PX) * cw / proj_w.max(1)).min(cw - 1);
            let y0 = ((cy * CELL_PX) * ch / proj_h.max(1)).min(ch - 1);
            let x1 = (((cx + 1) * CELL_PX) * cw / proj_w.max(1)).clamp(x0 + 1, cw);
            let y1 = (((cy + 1) * CELL_PX) * ch / proj_h.max(1)).clamp(y0 + 1, ch);
            let mut sum_w = 0u64;
            let mut sum_b = 0u64;
            let mut clipped = 0usize;
            let mut glowing = 0usize;
            let mut total = 0usize;
            for y in y0..y1 {
                for x in x0..x1 {
                    let i = (y * cw + x) as usize;
                    let wv = white.data[i];
                    let bv = black.data[i];
                    sum_w += u64::from(wv);
                    sum_b += u64::from(bv);
                    if wv >= crate::trouble::CLIPPED {
                        clipped += 1;
                    }
                    if glow.is_some_and(|g| g.data.get(i).copied().unwrap_or(0) > 0) {
                        glowing += 1;
                    }
                    total += 1;
                }
            }
            if total == 0 {
                continue;
            }
            let mean_w = (sum_w / total as u64) as u8;
            let mean_b = (sum_b / total as u64) as u8;
            let clip_share = clipped as f64 / total as f64;
            let glow_share = glowing as f64 / total as f64;
            let swing = mean_w.saturating_sub(mean_b);
            let (kind, drop, level) = if glow_share >= 0.10 {
                (
                    WishKind::Glow,
                    1.8,
                    safe_level_for_range(mean_w, mean_b, 1.0),
                )
            } else if clip_share >= 0.10 {
                (WishKind::Clipped, 2.0, 110)
            } else if swing > 0 && swing < 24 {
                (WishKind::Coarse, 1.2, MAX_SAFE_LEVEL)
            } else {
                continue;
            };
            wishes.push(CellWish {
                cell_x: cx,
                cell_y: cy,
                kind,
                area_px: f64::from(CELL_PX * CELL_PX),
                expected_error_drop: drop,
                suggested_level: level,
                finest_stripe_px: 8,
                knows_rough_place: true,
                axis_across: None,
            });
        }
    }
    wishes
}

/// True when plane refitting should continue (at least 0.2 camera px improvement).
#[must_use]
pub fn should_continue_refit(max_gain_px: f64) -> bool {
    max_gain_px.is_finite() && max_gain_px >= PLANE_REFIT_MIN_GAIN_PX
}

/// Decides whether a second-pass reading replaces an earlier reading.
///
/// Replaces only when the new error is strictly smaller and agrees within 3 sigma, or when the
/// new reading passed every test and the old one was flagged.
#[must_use]
pub fn should_keep_new_reading(
    old_sigma: f64,
    old_flagged: bool,
    new_sigma: f64,
    new_passed: bool,
    diff_px: f64,
) -> bool {
    if new_passed && old_flagged {
        return true;
    }
    let ref_sigma = old_sigma.max(new_sigma).max(1e-6);
    new_sigma < old_sigma && diff_px.abs() <= 3.0 * ref_sigma
}

/// True when another automatic round is allowed and would improve at least 2% of the lit area.
#[must_use]
pub fn should_run_next_round(round: u8, improved_area_px: f64, lit_area_px: f64) -> bool {
    round < MAX_ROUNDS
        && lit_area_px > 0.0
        && (improved_area_px / lit_area_px) >= MIN_ROUND_IMPROVEMENT
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wish(cx: u32, cy: u32, kind: WishKind, drop: f64, level: u8, known: bool) -> CellWish {
        CellWish {
            cell_x: cx,
            cell_y: cy,
            kind,
            area_px: 4096.0,
            expected_error_drop: drop,
            suggested_level: level,
            finest_stripe_px: 8,
            knows_rough_place: known,
            axis_across: None,
        }
    }

    #[test]
    #[allow(
        clippy::unwrap_used,
        reason = "The fixture requires this detection to succeed."
    )]
    fn mixed_room_wishes_pack_into_single_pass_with_borders_and_glow_chessboard() {
        let mut big_full = wish(8, 3, WishKind::Coarse, 3.0, 190, false);
        big_full.area_px = 24_000.0; // > 2% of 1280x720 picture area.
        let wishes = vec![
            wish(1, 1, WishKind::Clipped, 2.0, 110, true),
            wish(1, 1, WishKind::Coarse, 0.5, 200, true), // Lower value, same cell: dropped.
            wish(2, 1, WishKind::UndecidedPlane, 1.2, 200, true),
            wish(4, 2, WishKind::Glow, 1.5, 160, true),
            wish(5, 2, WishKind::Glow, 1.5, 160, true),
            big_full,
        ];
        let plan = plan_second_pass(1280, 720, 500_000.0, &wishes, 1);
        assert!(plan.total_photos <= MAX_SECOND_PASS_PHOTOS);
        assert_eq!(plan.cells.len(), 5);
        // Cell (1, 1) keeps Clipped (higher value) and shares border with (2, 1) (level diff 90).
        let c11 = plan
            .cells
            .iter()
            .find(|c| (c.cell_x, c.cell_y) == (1, 1))
            .unwrap();
        assert_eq!(c11.kind, WishKind::Clipped);
        assert_eq!(c11.border_px, BORDER_PX);
        // Adjacent glow cells get alternating chessboard phases.
        let g4 = plan
            .cells
            .iter()
            .find(|c| (c.cell_x, c.cell_y) == (4, 2))
            .unwrap();
        let g5 = plan
            .cells
            .iter()
            .find(|c| (c.cell_x, c.cell_y) == (5, 2))
            .unwrap();
        assert_ne!(g4.glow_phase, g5.glow_phase);
    }

    #[test]
    fn reading_replacement_and_round_gate_rules() {
        assert!(should_keep_new_reading(0.8, false, 0.3, true, 1.2));
        assert!(!should_keep_new_reading(0.8, false, 0.3, true, 3.5));
        assert!(should_keep_new_reading(0.2, true, 0.5, true, 10.0));
        assert!(!should_keep_new_reading(0.2, false, 0.5, true, 0.1));

        assert!(should_run_next_round(1, 2500.0, 100_000.0));
        assert!(!should_run_next_round(1, 1000.0, 100_000.0));
        assert!(!should_run_next_round(2, 50_000.0, 100_000.0));
    }

    #[test]
    fn safe_level_targets_mid_range_and_never_clips() {
        let clipped = safe_level_for_range(255, 10, 1.0);
        assert!(clipped <= MAX_SAFE_LEVEL);
        assert!(clipped >= MIN_SAFE_LEVEL);
        assert!(clipped < 210);
        let dark = safe_level_for_range(60, 10, 1.0);
        assert_eq!(dark, MAX_SAFE_LEVEL);
    }

    #[test]
    fn plane_questions_filter_and_rank_by_area_times_error() {
        let questions = vec![
            PlaneQuestion {
                area: [0, 0, 128, 64],
                kind: PlaneQuestionKind::HighErrorFace,
                expected_error_px: 0.5, // <= 1.0: ignored
                fine_readings: 50,
                suggested_level: 190,
                finest_readable_px: 8,
            },
            PlaneQuestion {
                area: [64, 64, 128, 64],
                kind: PlaneQuestionKind::HighErrorFace,
                expected_error_px: 1.8,
                fine_readings: 40,
                suggested_level: 180,
                finest_readable_px: 8,
            },
            PlaneQuestion {
                area: [256, 64, 16, 16],
                kind: PlaneQuestionKind::SparseRegion,
                expected_error_px: 1.2,
                fine_readings: 4, // 256 px <= 0.1% of 1280x720 (921.6 px): ignored
                suggested_level: 190,
                finest_readable_px: 8,
            },
            PlaneQuestion {
                area: [256, 128, 64, 64],
                kind: PlaneQuestionKind::SparseRegion,
                expected_error_px: 1.4,
                fine_readings: 6, // 4096 px > 0.1%: kept
                suggested_level: 185,
                finest_readable_px: 8,
            },
            PlaneQuestion {
                area: [384, 128, 64, 64],
                kind: PlaneQuestionKind::UnknownJoin,
                expected_error_px: 1.0,
                fine_readings: 20,
                suggested_level: 180,
                finest_readable_px: 8,
            },
        ];
        let wishes = wishes_from_planes(1280, 720, &questions);
        assert_eq!(wishes.len(), 4);
        assert!(wishes[0].value() >= wishes[1].value());
        assert!(should_continue_refit(0.25));
        assert!(!should_continue_refit(0.15));
    }

    #[test]
    fn step_edge_cells_orient_across_edge_and_wb_wishes_detect_clipped_glow_and_dim() {
        let mut step = wish(0, 0, WishKind::StepEdge, 1.8, 170, true);
        step.axis_across = Some((0.9, 0.1));
        let plan = plan_second_pass(256, 128, 256.0 * 128.0, &[step], 1);
        assert_eq!(plan.cells.len(), 1);
        assert_eq!(plan.cells[0].step_axis, Some(Axis::X));
        assert_eq!(plan.cells[0].pairs_needed, 4);

        let white = Gray::from_fn(64, 32, |x, _| {
            if x < 16 {
                252
            } else if x < 32 {
                22
            } else {
                160
            }
        });
        let black = Gray::from_fn(64, 32, |_, _| 10);
        let glow = Gray::from_fn(64, 32, |x, _| if x >= 48 { 255 } else { 0 });
        let wb_wishes = wishes_from_wb(256, 128, &white, &black, Some(&glow));
        assert!(wb_wishes.iter().any(|w| w.kind == WishKind::Clipped));
        assert!(wb_wishes.iter().any(|w| w.kind == WishKind::Coarse));
        assert!(wb_wishes.iter().any(|w| w.kind == WishKind::Glow));
    }
}
