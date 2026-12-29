//! Single-door second-pass planner: replaces up to six separate close-ups with one short pass
//! of at most [`MAX_SECOND_PASS_PHOTOS`] photos serving every doubtful cell together.
//!
//! The projector picture is split into `64 x 64` px cells. Every stage hands in [`CellWish`]
//! entries (clipped, coarse, glow, step edge, undecided plane); each cell keeps its highest-value
//! wish (`area_px * expected_error_drop`). Glow cells split into chessboard halves so bright
//! neighbours cannot flood them, and neighbours with very different brightness get an 8 px dim
//! border.

use std::collections::HashMap;

/// Side length of each planning cell in projector pixels.
pub const CELL_PX: u32 = 64;
/// Hard budget for extra photos in one second pass (audit C26).
pub const MAX_SECOND_PASS_PHOTOS: usize = 20;
/// Dim border separating adjacent cells whose brightness differs sharply (projector pixels).
pub const BORDER_PX: u32 = 8;
/// Minimum brightness gap (0..=255) triggering an 8 px dim border between neighbours.
pub const BORDER_LEVEL_GAP: u8 = 40;
/// Minimum share of lit area that must improve to run a second round (2%).
pub const MIN_ROUND_IMPROVEMENT: f64 = 0.02;
/// Maximum automatic rounds of the second pass.
pub const MAX_ROUNDS: u8 = 2;
/// Share of the projector picture full-code cells must exceed to be scheduled.
pub const MIN_FULL_CODE_SHARE: f64 = 0.02;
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
        let pairs_needed = if local_code { 4 } else { 10 };
        let effective_pairs = if w.kind == WishKind::Glow {
            pairs_needed.min(5)
        } else {
            pairs_needed
        };
        let glow_phase = (w.kind == WishKind::Glow).then_some(((w.cell_x + w.cell_y) & 1) as u8);
        let projected_pairs = effective_pairs.max(max_pairs);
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
            level: w.suggested_level.clamp(40, 230),
            stripe_px: w.finest_stripe_px.max(4),
            local_code,
            glow_phase,
            border_px: 0,
            pairs_needed: effective_pairs,
        });
    }
    let levels: HashMap<(u32, u32), u8> = cells
        .iter()
        .map(|c| ((c.cell_x, c.cell_y), c.level))
        .collect();
    for c in &mut cells {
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
}
