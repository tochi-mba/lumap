//! Pure decision logic for "one more look only when it helps" at the end of a room scan.
//!
//! Follows the six-step rule without UI dependencies:
//! 1. Flat wall (>= 95% flat inliers within noise, <= 2% shadow, <= 2% glare) -> no extra look.
//! 2. Known well enough (every surface corner doubt under 1 camera px) -> no extra look.
//! 3. Try eight viewpoints around the camera (20 and 35 deg left/right, plus lower/higher) and
//!    offer the best one if it at least halves the worst corner's doubt or uncovers >= 2%.
//! 4. Name the gain in plain words (for example: "One photo from the left would show the side
//!    of Box 2 and set its size.").
//! 5. Auto-dismiss after 20 seconds without losing the scan.
//! 6. Validate a follow-up photo (>= 12 tags and fit error <= 2 px) and report the gain.

use super::super::super::scan::ScanData;
use lumap_core::geom::Vec2;
use lumap_vision::correspondence::Correspondence;
use lumap_vision::depth::JUMP as STEP_JUMP;
use lumap_vision::doubt::{GLARE_GAIN, GLOSS_WHITE};

/// Minimum flat-plane inlier fraction to treat the room as flat.
pub(super) const FLAT_INLIER_SHARE: f64 = 0.95;
/// Maximum shadow or glare fraction allowed on a "flat" wall.
pub(super) const SHADOW_GLARE_LIMIT: f64 = 0.02;
/// Surface corner uncertainty threshold in camera pixels.
pub(super) const CORNER_DOUBT_LIMIT_PX: f64 = 1.0;
/// Minimum uncovered picture fraction for a candidate viewpoint to be worth asking for.
pub(super) const MIN_UNCOVER_SHARE: f64 = 0.02;
/// Seconds before an unanswered prompt hides itself (the scan is already kept).
pub(super) const PROMPT_TIMEOUT_SECS: f64 = 20.0;
/// Fewest tag detections required for a follow-up photo to be accepted.
#[allow(dead_code)]
pub(super) const MIN_TAGS_FOR_FIT: usize = 12;
/// Maximum reprojection fit error (camera px) allowed for a follow-up photo.
#[allow(dead_code)]
pub(super) const MAX_FIT_ERR_PX: f64 = 2.0;

/// One of the eight candidate camera positions evaluated around the main scan camera.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum CandidateView {
    /// 20 degrees left, level.
    Left20,
    /// 35 degrees left, level.
    Left35,
    /// 20 degrees right, level.
    Right20,
    /// 35 degrees right, level.
    Right35,
    /// 20 degrees left, a head lower.
    Left20Low,
    /// 20 degrees right, a head lower.
    Right20Low,
    /// 20 degrees left, a head higher.
    Left20High,
    /// 20 degrees right, a head higher.
    Right20High,
}

impl CandidateView {
    /// All eight candidate positions evaluated in step 3.
    pub(super) const ALL: [Self; 8] = [
        Self::Left20,
        Self::Left35,
        Self::Right20,
        Self::Right35,
        Self::Left20Low,
        Self::Right20Low,
        Self::Left20High,
        Self::Right20High,
    ];

    /// `(yaw_deg, pitch_deg)` relative to the scanning camera.
    /// Negative yaw is left; negative pitch is lower.
    #[must_use]
    pub(super) const fn angles_deg(self) -> (f64, f64) {
        match self {
            Self::Left20 => (-20.0, 0.0),
            Self::Left35 => (-35.0, 0.0),
            Self::Right20 => (20.0, 0.0),
            Self::Right35 => (35.0, 0.0),
            Self::Left20Low => (-20.0, -15.0),
            Self::Right20Low => (20.0, -15.0),
            Self::Left20High => (-20.0, 15.0),
            Self::Right20High => (20.0, 15.0),
        }
    }

    /// Plain English direction phrase for prompts.
    #[must_use]
    pub(super) const fn direction_words(self) -> &'static str {
        match self {
            Self::Left20 | Self::Left35 => "the left",
            Self::Right20 | Self::Right35 => "the right",
            Self::Left20Low => "lower left",
            Self::Right20Low => "lower right",
            Self::Left20High => "higher left",
            Self::Right20High => "higher right",
        }
    }
}

/// Estimated corner uncertainty for one found surface.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct CornerDoubt {
    /// Human-readable surface label (user-renamed when available).
    pub(super) name: String,
    /// Worst estimated corner uncertainty in camera pixels.
    pub(super) doubt_px: f64,
    /// Dominant hidden-side exposure weights `[left, right, up, down]` near this surface.
    pub(super) side_weights: [f64; 4],
}

/// Pure summary of what a finished scan tells the next-look rule.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct LookInput {
    /// Fraction of valid readings explained by one flat wall plane within noise (`0..=1`).
    pub(super) flat_inlier_share: f64,
    /// Fraction of the lit picture blocked from projector light (`0..=1`).
    pub(super) shadow_share: f64,
    /// Fraction of the lit picture washed by glare (`0..=1`).
    pub(super) glare_share: f64,
    /// Surface corner uncertainty estimates.
    pub(super) corners: Vec<CornerDoubt>,
    /// Estimated picture fractions hidden past known steps/shadows `[left, right, up, down]`.
    pub(super) hidden_shares: [f64; 4],
}

/// Recommended single extra photo offer.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct NextLookOffer {
    /// Chosen viewpoint among the eight candidates.
    pub(super) view: CandidateView,
    /// Plain English explanation naming the gain.
    pub(super) headline: String,
    /// Most-helped surface label, if known.
    pub(super) target_surface: Option<String>,
    /// Worst surface corner doubt before the extra photo (camera px).
    pub(super) worst_doubt_px: f64,
    /// Projected worst surface corner doubt after the extra photo (camera px).
    pub(super) projected_doubt_px: f64,
    /// Estimated fraction of the picture uncovered past known steps (`0..=1`).
    pub(super) uncover_share: f64,
    /// Combined ranking score (higher is better).
    pub(super) score: f64,
}

/// Outcome of deciding whether to ask for one more look.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum OneLookDecision {
    /// Step 1: flat wall with negligible shadow and glare.
    Flat,
    /// Step 2: every surface corner is already known under 1 camera px.
    GoodEnough,
    /// Step 3: none of the eight viewpoints halves the worst doubt or uncovers >= 2%.
    NoGain,
    /// Step 3 & 4: ask for one photo from this viewpoint.
    Ask(NextLookOffer),
}

impl OneLookDecision {
    /// Short summary sentence matching the scan-done screen copy.
    #[must_use]
    pub(super) fn summary_line(&self) -> String {
        match self {
            Self::Flat => "One look was enough: this wall is flat.".into(),
            Self::GoodEnough | Self::NoGain => "One look was enough.".into(),
            Self::Ask(offer) => offer.headline.clone(),
        }
    }
}

/// Result reported after a follow-up photo is evaluated.
#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq)]
pub(super) enum FitOutcome {
    /// Fewer than 12 tags or fit residual above 2 px.
    DidNotFit,
    /// Photo fit cleanly and sharpened depth/corner certainty.
    Improved {
        /// Surface that improved most.
        surface: String,
        /// New estimated precision in millimetres.
        sure_mm: f64,
    },
    /// Photo fit cleanly but added no meaningful gain.
    NoChange,
}

impl FitOutcome {
    /// Plain English line shown after trying a follow-up photo.
    #[must_use]
    pub(super) fn message(&self) -> String {
        match self {
            Self::DidNotFit => "That photo did not fit. Nothing was changed.".into(),
            Self::Improved { surface, sure_mm } => {
                format!("Better: {surface} is now sure to {sure_mm:.0} mm.")
            }
            Self::NoChange => "That look changed nothing.".into(),
        }
    }
}

/// Checks a follow-up photo's tag count, fit residual, and depth/doubt improvement.
#[allow(dead_code)]
#[must_use]
pub(super) fn evaluate_follow_up_fit(
    tags_read: usize,
    fit_error_px: f64,
    surface: &str,
    before_doubt_px: f64,
    after_doubt_px: f64,
    sure_mm: f64,
) -> FitOutcome {
    if tags_read < MIN_TAGS_FOR_FIT || !fit_error_px.is_finite() || fit_error_px > MAX_FIT_ERR_PX {
        return FitOutcome::DidNotFit;
    }
    if after_doubt_px.is_finite() && after_doubt_px < before_doubt_px * 0.85 {
        let name = if surface.trim().is_empty() {
            "the wall"
        } else {
            surface.trim()
        };
        FitOutcome::Improved {
            surface: name.to_string(),
            sure_mm: sure_mm.max(1.0),
        }
    } else {
        FitOutcome::NoChange
    }
}

/// Runs the six-step decision rule on summarized scan measurements.
#[must_use]
pub(super) fn decide(input: &LookInput) -> OneLookDecision {
    // Step 1: flat wall check.
    if input.flat_inlier_share >= FLAT_INLIER_SHARE
        && input.shadow_share <= SHADOW_GLARE_LIMIT
        && input.glare_share <= SHADOW_GLARE_LIMIT
    {
        return OneLookDecision::Flat;
    }

    // Step 2: every surface corner already under 1 camera px.
    let worst = input
        .corners
        .iter()
        .max_by(|a, b| a.doubt_px.total_cmp(&b.doubt_px));
    let worst_doubt = worst.map_or(0.0, |c| c.doubt_px);
    let max_hidden = input.hidden_shares.into_iter().fold(0.0_f64, f64::max);
    if worst_doubt < CORNER_DOUBT_LIMIT_PX && max_hidden < MIN_UNCOVER_SHARE {
        return OneLookDecision::GoodEnough;
    }

    // Step 3: evaluate the eight candidate viewpoints around the camera.
    let mut best: Option<NextLookOffer> = None;
    for view in CandidateView::ALL {
        let (yaw_deg, pitch_deg) = view.angles_deg();
        let yaw = yaw_deg.to_radians();
        let pitch = pitch_deg.to_radians();
        let dir_left = (-yaw.sin()).max(0.0);
        let dir_right = yaw.sin().max(0.0);
        let dir_up = pitch.sin().max(0.0);
        let dir_down = (-pitch.sin()).max(0.0);
        let dir_weights = [dir_left, dir_right, dir_up, dir_down];

        // Hidden strips uncovered past known steps along this camera displacement.
        let mut uncover_share = 0.0_f64;
        for (hidden, w) in input.hidden_shares.into_iter().zip(dir_weights) {
            uncover_share += hidden * w;
        }
        uncover_share = uncover_share.clamp(0.0, 1.0);

        // Information gain combines baseline parallax magnitude with alignment to the worst
        // surface's exposed sides.
        let baseline = (yaw_deg.hypot(pitch_deg) / 35.0).clamp(0.0, 1.5);
        let side_align = worst.map_or(0.0, |c| {
            let mut dot = 0.0_f64;
            for (side, w) in c.side_weights.into_iter().zip(dir_weights) {
                dot += side * w;
            }
            dot.clamp(0.0, 1.0)
        });
        let info_gain = 1.65 * baseline * (0.45 + 0.85 * side_align) + uncover_share * 8.0;
        let projected_doubt = worst_doubt / (1.0 + info_gain);

        let halves_doubt =
            worst_doubt >= CORNER_DOUBT_LIMIT_PX && projected_doubt <= worst_doubt * 0.5;
        let uncovers_enough = uncover_share >= MIN_UNCOVER_SHARE;
        if !halves_doubt && !uncovers_enough {
            continue;
        }

        let doubt_gain = if worst_doubt > 1e-6 {
            (worst_doubt - projected_doubt) / worst_doubt
        } else {
            0.0
        };
        let score = doubt_gain + uncover_share * 10.0;
        if best.as_ref().is_none_or(|cur| score > cur.score) {
            let target_surface = worst
                .filter(|c| !c.name.trim().is_empty())
                .map(|c| c.name.clone());
            let dir = view.direction_words();
            let headline = match &target_surface {
                Some(name) => {
                    format!("One photo from {dir} would show the side of {name} and set its size.")
                }
                None => format!(
                    "One photo from {dir} would uncover {:.0}% more of the wall and set its depth.",
                    (uncover_share * 100.0).max(2.0)
                ),
            };
            best = Some(NextLookOffer {
                view,
                headline,
                target_surface,
                worst_doubt_px: worst_doubt,
                projected_doubt_px: projected_doubt,
                uncover_share,
                score,
            });
        }
    }

    best.map_or(OneLookDecision::NoGain, OneLookDecision::Ask)
}

/// Evaluates a finished [`ScanData`] using its wall fit, unreached shadows, glare, depth steps,
/// and found surfaces.
#[must_use]
pub(super) fn evaluate_scan(scan: &ScanData, labels: &[String]) -> OneLookDecision {
    let input = summarize_scan(scan, labels);
    decide(&input)
}

/// Extracts [`LookInput`] directly from a [`ScanData`].
#[must_use]
pub(super) fn summarize_scan(scan: &ScanData, labels: &[String]) -> LookInput {
    let cw = scan.corr.cam_w.max(1);
    let ch = scan.corr.cam_h.max(1);
    let pw = scan.corr.proj_w.max(1);
    let ph = scan.corr.proj_h.max(1);
    let proj_max = f64::from(pw.max(ph));
    let proj_to_cam = (f64::from(cw) / f64::from(pw)).clamp(0.1, 4.0);
    let base_tol = (0.006 * proj_max).max(2.0);

    let flat_inlier_share = measure_flat_inliers(scan, base_tol);
    let shadow_share = scan.unreached.unreached_fraction.clamp(0.0, 1.0);
    let glare_share = measure_glare_share(scan);
    let hidden_shares = measure_hidden_strips(scan);
    let base_rms = scan
        .stats
        .lens
        .map_or(0.35, |l| l.rms_after.clamp(0.1, 4.0));
    let corners = estimate_corners(scan, labels, proj_to_cam, base_rms, hidden_shares);

    LookInput {
        flat_inlier_share,
        shadow_share,
        glare_share,
        corners,
        hidden_shares,
    }
}

fn measure_flat_inliers(scan: &ScanData, base_tol: f64) -> f64 {
    let Some(wall) = &scan.wall else {
        return 0.0;
    };
    let cw = scan.corr.cam_w;
    let ch = scan.corr.cam_h;
    if cw == 0 || ch == 0 {
        return 0.0;
    }
    let sx = (cw / 40).max(1);
    let sy = (ch / 30).max(1);
    let mut total = 0usize;
    let mut inliers = 0usize;
    for y in (0..ch).step_by(sy as usize) {
        for x in (0..cw).step_by(sx as usize) {
            let Some(p) = scan.corr.get(x, y) else {
                continue;
            };
            let idx = (y * cw + x) as usize;
            let band = scan.corr.band(idx);
            let tol = base_tol.max(Correspondence::band_tolerance(band));
            total += 1;
            let c = Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5);
            if wall.to_projector(c).is_some_and(|q| q.distance(p) <= tol) {
                inliers += 1;
            }
        }
    }
    if total == 0 {
        0.0
    } else {
        inliers as f64 / total as f64
    }
}

fn measure_glare_share(scan: &ScanData) -> f64 {
    let w = scan.white.width.min(scan.black.width);
    let h = scan.white.height.min(scan.black.height);
    if w == 0 || h == 0 {
        return 0.0;
    }
    let [x0, y0, x1, y1] = scan.lit.unwrap_or([0, 0, w - 1, h - 1]);
    let (x0, x1) = (x0.min(w - 1), x1.min(w - 1));
    let (y0, y1) = (y0.min(h - 1), y1.min(h - 1));
    if x1 < x0 || y1 < y0 {
        return 0.0;
    }
    let mut total = 0u64;
    let mut glare = 0u64;
    for y in y0..=y1 {
        for x in x0..=x1 {
            total += 1;
            let wh = scan.white.get(x, y);
            let bl = scan.black.get(x, y);
            if wh >= GLOSS_WHITE && wh.saturating_sub(bl) >= GLARE_GAIN {
                glare += 1;
            }
        }
    }
    if total == 0 {
        0.0
    } else {
        glare as f64 / total as f64
    }
}

/// Estimates hidden strip fractions `[left, right, up, down]` from shadow edges and depth steps.
fn measure_hidden_strips(scan: &ScanData) -> [f64; 4] {
    let mut counts = [0.0_f64; 4]; // [left, right, up, down]
    let mask = &scan.unreached.mask;
    let edges = &scan.unreached.occluder_edges;
    let (mw, mh) = (mask.width.min(edges.width), mask.height.min(edges.height));
    let area = f64::from(mw.max(1) * mh.max(1));

    if mw >= 3 && mh >= 3 {
        for y in 1..mh - 1 {
            for x in 1..mw - 1 {
                if edges.get(x, y) == 0 {
                    continue;
                }
                if mask.get(x + 1, y) == 0 {
                    counts[0] += 1.0; // shadow extends left of lit wall
                }
                if mask.get(x - 1, y) == 0 {
                    counts[1] += 1.0; // shadow extends right of lit wall
                }
                if mask.get(x, y + 1) == 0 {
                    counts[2] += 1.0; // shadow extends above lit wall
                }
                if mask.get(x, y - 1) == 0 {
                    counts[3] += 1.0; // shadow extends below lit wall
                }
            }
        }
    }
    let scale = (scan.unreached.unreached_fraction / (counts.iter().sum::<f64>() / area).max(1e-6))
        .clamp(0.0, 2.5);
    let mut shares = counts.map(|c| (c / area) * scale);

    // Add depth-step side exposure using wall-distance differences across each step.
    let (sw, sh) = scan.steps.size;
    if let Some(wall) = &scan.wall {
        if sw >= 3 && sh >= 3 {
            let spacing = f64::from(scan.steps.spacing.max(1));
            let cell_area = (sw * sh) as f64;
            let mut step_counts = [0.0_f64; 4];
            let off_at = |gx: usize, gy: usize| -> f64 {
                let cx = (gx as f64 + 0.5) * spacing;
                let cy = (gy as f64 + 0.5) * spacing;
                let px = (cx as u32).min(scan.corr.cam_w.saturating_sub(1));
                let py = (cy as u32).min(scan.corr.cam_h.saturating_sub(1));
                match (scan.corr.get(px, py), wall.to_projector(Vec2::new(cx, cy))) {
                    (Some(p), Some(q)) => q.distance(p),
                    _ => 0.0,
                }
            };
            for gy in 1..sh - 1 {
                for gx in 1..sw - 1 {
                    let Some(j) = scan.steps.jump.get(gy * sw + gx).copied().flatten() else {
                        continue;
                    };
                    if f64::from(j) < STEP_JUMP {
                        continue;
                    }
                    let (left, right) = (off_at(gx - 1, gy), off_at(gx + 1, gy));
                    let (up, down) = (off_at(gx, gy - 1), off_at(gx, gy + 1));
                    if right > left + 2.0 {
                        step_counts[0] += 1.0; // box on right -> left side face visible from left
                    } else if left > right + 2.0 {
                        step_counts[1] += 1.0;
                    }
                    if down > up + 2.0 {
                        step_counts[2] += 1.0;
                    } else if up > down + 2.0 {
                        step_counts[3] += 1.0;
                    }
                }
            }
            for (share, count) in shares.iter_mut().zip(step_counts) {
                *share = (*share + count / cell_area * 0.6).clamp(0.0, 1.0);
            }
        }
    }
    shares
}

fn estimate_corners(
    scan: &ScanData,
    labels: &[String],
    proj_to_cam: f64,
    base_rms: f64,
    hidden_shares: [f64; 4],
) -> Vec<CornerDoubt> {
    let total_hidden = hidden_shares.iter().sum::<f64>().max(1e-6);
    let side_weights = hidden_shares.map(|v| (v / total_hidden).clamp(0.0, 1.0));
    let (pw, ph) = (
        f64::from(scan.corr.proj_w.max(1)),
        f64::from(scan.corr.proj_h.max(1)),
    );
    let mut out = Vec::with_capacity(scan.found.len());
    for (i, surface) in scan.found.iter().enumerate() {
        let name = labels
            .get(i)
            .cloned()
            .unwrap_or_else(|| surface.label.clone());
        let mut worst = base_rms;
        for pt in &surface.points {
            let px = pt.x.round().clamp(0.0, pw - 1.0) as u32;
            let py = pt.y.round().clamp(0.0, ph - 1.0) as u32;
            if let Some(cam) = scan.map.get(px, py) {
                let cx = cam
                    .x
                    .round()
                    .clamp(0.0, f64::from(scan.corr.cam_w.saturating_sub(1)))
                    as u32;
                let cy = cam
                    .y
                    .round()
                    .clamp(0.0, f64::from(scan.corr.cam_h.saturating_sub(1)))
                    as u32;
                let band = scan.corr.band((cy * scan.corr.cam_w + cx) as usize);
                let band_err = Correspondence::band_sigma(band) * proj_to_cam * 0.25;
                let wall_err = scan
                    .wall
                    .as_ref()
                    .and_then(|w| w.to_projector(cam))
                    .map_or(0.0, |q| q.distance(*pt) * proj_to_cam);
                let step_err = scan
                    .steps
                    .at(cam)
                    .filter(|j| f64::from(*j) >= STEP_JUMP)
                    .map_or(0.0, |j| (f64::from(j) * proj_to_cam * 0.15).min(4.0));
                worst = worst.max(base_rms + band_err + wall_err * 0.35 + step_err);
            }
        }
        out.push(CornerDoubt {
            name,
            doubt_px: worst,
            side_weights,
        });
    }
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn flat_room_never_asks_for_a_second_look() {
        let input = LookInput {
            flat_inlier_share: 0.97,
            shadow_share: 0.005,
            glare_share: 0.005,
            corners: vec![CornerDoubt {
                name: "Main wall".into(),
                doubt_px: 0.6,
                side_weights: [0.25; 4],
            }],
            hidden_shares: [0.0; 4],
        };
        let decision = decide(&input);
        assert_eq!(decision, OneLookDecision::Flat);
        assert_eq!(
            decision.summary_line(),
            "One look was enough: this wall is flat."
        );
    }

    #[test]
    fn known_well_enough_under_one_px_stays_quiet() {
        let input = LookInput {
            flat_inlier_share: 0.88,
            shadow_share: 0.01,
            glare_share: 0.01,
            corners: vec![CornerDoubt {
                name: "Panel".into(),
                doubt_px: 0.8,
                side_weights: [0.25; 4],
            }],
            hidden_shares: [0.005; 4],
        };
        let decision = decide(&input);
        assert_eq!(decision, OneLookDecision::GoodEnough);
        assert_eq!(decision.summary_line(), "One look was enough.");
    }

    #[test]
    fn box_with_hidden_left_strip_asks_from_the_left_and_names_it() {
        let input = LookInput {
            flat_inlier_share: 0.78,
            shadow_share: 0.05,
            glare_share: 0.0,
            corners: vec![CornerDoubt {
                name: "Box 2".into(),
                doubt_px: 3.4,
                side_weights: [0.85, 0.05, 0.05, 0.05],
            }],
            hidden_shares: [0.06, 0.005, 0.005, 0.005],
        };
        let decision = decide(&input);
        let OneLookDecision::Ask(offer) = decision else {
            panic!("expected Ask, got {decision:?}");
        };
        assert_eq!(offer.view.direction_words(), "the left");
        assert_eq!(
            offer.headline,
            "One photo from the left would show the side of Box 2 and set its size."
        );
        assert!(offer.projected_doubt_px <= offer.worst_doubt_px * 0.5);
    }

    #[test]
    fn box_with_hidden_right_strip_asks_from_the_right() {
        let input = LookInput {
            flat_inlier_share: 0.75,
            shadow_share: 0.06,
            glare_share: 0.0,
            corners: vec![CornerDoubt {
                name: "Shelf".into(),
                doubt_px: 3.8,
                side_weights: [0.04, 0.88, 0.04, 0.04],
            }],
            hidden_shares: [0.004, 0.07, 0.004, 0.004],
        };
        let OneLookDecision::Ask(offer) = decide(&input) else {
            panic!("expected Ask");
        };
        assert_eq!(offer.view.direction_words(), "the right");
    }

    #[test]
    fn follow_up_fit_rejects_few_tags_or_large_error_and_reports_mm_gain() {
        assert_eq!(
            evaluate_follow_up_fit(11, 0.8, "Box 2", 3.4, 1.0, 2.0),
            FitOutcome::DidNotFit
        );
        assert_eq!(
            evaluate_follow_up_fit(24, 2.3, "Box 2", 3.4, 1.0, 2.0),
            FitOutcome::DidNotFit
        );
        let ok = evaluate_follow_up_fit(28, 0.7, "Box 2", 3.4, 0.9, 2.0);
        assert_eq!(ok.message(), "Better: Box 2 is now sure to 2 mm.");
        let flat = evaluate_follow_up_fit(24, 0.9, "Box 2", 3.4, 3.2, 12.0);
        assert_eq!(flat.message(), "That look changed nothing.");
    }
}
