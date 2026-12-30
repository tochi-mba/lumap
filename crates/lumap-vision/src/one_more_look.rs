//! Adaptive decision logic for asking for at most one extra camera look after a scan
//! (`one-more-look-only-when-it-helps`).
//!
//! Decides in strict order:
//! 1. Flat wall (`>= 95%` readings explained within noise and `<= 2%` shadow/glare): enough.
//! 2. All corners already known within `1.0` camera px: enough.
//! 3. Try eight candidate viewpoints around the camera (`Left`, `Right`, `Above`, `Below` at
//!    `20` and `35` degrees) and offer only the single best one if it at least halves the worst
//!    corner doubt or uncovers at least `2%` of the picture.
//! 4. Otherwise do not ask. Offers expire silently after [`OFFER_TIMEOUT_SECS`] (20 s).

/// Minimum share of readings explained by one flat fit before calling the wall flat (95%).
pub const FLAT_FIT_SHARE: f64 = 0.95;
/// Maximum shadow or glare share allowed on a flat wall before asking again (2%).
pub const MAX_GLARE_OR_SHADOW_SHARE: f64 = 0.02;
/// Worst-corner uncertainty (camera px) below which one look is already enough.
pub const MAX_GOOD_CORNER_PX: f64 = 1.0;
/// Candidate must reduce worst corner uncertainty to at most this fraction (halving = 0.50).
pub const MIN_DOUBT_RATIO: f64 = 0.50;
/// Alternative trigger: candidate uncovers at least this share of the picture (2%).
pub const MIN_UNCOVER_SHARE: f64 = 0.02;
/// Seconds before an unanswered offer quietly disappears.
pub const OFFER_TIMEOUT_SECS: u32 = 20;
/// Minimum tag detections required to accept an extra photo.
pub const MIN_TAG_COUNT: usize = 12;
/// Maximum tag reprojection RMS error (px) allowed to accept an extra photo.
pub const MAX_TAG_FIT_PX: f64 = 2.0;

/// Copy when one flat wall needed no extra look.
pub const FLAT_ENOUGH_LINE: &str = "One look was enough: this wall is flat.";
/// Copy when corners are already known within one camera pixel.
pub const ENOUGH_LINE: &str = "One look was enough.";
/// Copy when an extra photo failed tag validation.
pub const DID_NOT_FIT_LINE: &str = "That photo did not fit. Nothing was changed.";
/// Copy when a valid extra photo did not noticeably improve certainty.
pub const NO_CHANGE_LINE: &str = "That look changed nothing";
/// Primary button label on the offer card.
pub const PRIMARY_BUTTON_LABEL: &str = "Take one more look";
/// Dismiss button label on the offer card.
pub const DISMISS_BUTTON_LABEL: &str = "Good enough";

/// Direction of a proposed camera viewpoint relative to the current camera spot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LookDirection {
    /// To the left of the current camera position, facing the wall.
    Left,
    /// To the right of the current camera position, facing the wall.
    Right,
    /// Above the current camera position (about a head higher).
    Above,
    /// Below the current camera position (about a head lower).
    Below,
}

impl LookDirection {
    /// Plain-English phrase used inside the offer sentence.
    #[must_use]
    pub const fn phrase(self) -> &'static str {
        match self {
            Self::Left => "from the left",
            Self::Right => "from the right",
            Self::Above => "from higher up",
            Self::Below => "from lower down",
        }
    }
}

/// Canonical eight-viewpoint grid (`Left`, `Right`, `Above`, `Below` at `20` and `35` degrees).
pub const EIGHT_VIEW_ANGLES: [(LookDirection, f64); 8] = [
    (LookDirection::Left, 20.0),
    (LookDirection::Left, 35.0),
    (LookDirection::Right, 20.0),
    (LookDirection::Right, 35.0),
    (LookDirection::Above, 20.0),
    (LookDirection::Above, 35.0),
    (LookDirection::Below, 20.0),
    (LookDirection::Below, 35.0),
];

/// Expected gain from one candidate extra camera viewpoint.
#[derive(Debug, Clone, PartialEq)]
pub struct CandidateView {
    /// Direction relative to the current camera spot.
    pub direction: LookDirection,
    /// Angular offset in degrees (`20.0` or `35.0`).
    pub angle_deg: f64,
    /// Projected worst-corner uncertainty (camera px) after adding this photo.
    pub projected_worst_corner_px: f64,
    /// Share of the projector picture expected to be uncovered past known steps (`0.0..=1.0`).
    pub uncovered_share: f64,
    /// Named surface expected to benefit most (for example `"Box 2"`).
    pub target_surface: Option<String>,
}

impl CandidateView {
    /// Returns true when this viewpoint halves the worst corner doubt or uncovers `>= 2%`.
    #[must_use]
    pub fn is_worthwhile(&self, current_worst_px: f64) -> bool {
        let halves = current_worst_px.is_finite()
            && current_worst_px > 0.0
            && self.projected_worst_corner_px.is_finite()
            && self.projected_worst_corner_px <= current_worst_px * MIN_DOUBT_RATIO;
        let uncovers =
            self.uncovered_share.is_finite() && self.uncovered_share >= MIN_UNCOVER_SHARE;
        halves || uncovers
    }
}

/// Summary of the current scan's flatness, uncertainty, and evaluated candidate views.
#[derive(Debug, Clone, PartialEq)]
pub struct ScanUncertainty {
    /// Share of readings explained by one flat plane within noise (`0.0..=1.0`).
    pub flat_inlier_share: f64,
    /// Share of the picture covered by shadow or glare (`0.0..=1.0`).
    pub shadow_or_glare_share: f64,
    /// Worst surface corner uncertainty in camera pixels.
    pub worst_corner_px: f64,
    /// Name of the most uncertain surface, if any.
    pub worst_surface: Option<String>,
    /// Evaluated candidate viewpoints (typically eight from [`EIGHT_VIEW_ANGLES`]).
    pub candidates: Vec<CandidateView>,
}

/// Accepted single-photo request shown on the scan done screen.
#[derive(Debug, Clone, PartialEq)]
pub struct LookOffer {
    /// Best candidate viewpoint selected.
    pub view: CandidateView,
    /// Fractional reduction in worst-corner uncertainty (`0.0..=1.0`).
    pub doubt_reduction_share: f64,
    /// Share of the picture uncovered (`0.0..=1.0`).
    pub uncovered_share: f64,
    /// Plain-English explanation naming the direction and target surface.
    pub sentence: String,
    /// Timeout before the offer quietly dismisses itself (20 seconds).
    pub timeout_secs: u32,
}

/// Verdict returned by [`decide_one_more_look`].
#[derive(Debug, Clone, PartialEq)]
pub enum LookDecision {
    /// Wall is flat and clean; no extra photo needed.
    EnoughFlat {
        /// Plain-English verdict sentence.
        sentence: &'static str,
    },
    /// Every surface corner is already within one camera pixel.
    EnoughKnown {
        /// Plain-English verdict sentence.
        sentence: &'static str,
    },
    /// One extra photo from a specific direction would materially help.
    AskOneMore(LookOffer),
    /// No candidate viewpoint beat the minimum gain bar.
    EnoughNoGain {
        /// Plain-English verdict sentence.
        sentence: &'static str,
    },
}

/// Validation and improvement data measured after an extra photo arrives.
#[derive(Debug, Clone, PartialEq)]
pub struct LookFollowup {
    /// Surface targeted by the extra look.
    pub surface_name: String,
    /// Depth error before the extra photo (mm), if known.
    pub before_mm: Option<f64>,
    /// Depth error after the extra photo (mm), if known.
    pub after_mm: Option<f64>,
    /// Number of calibration tags detected in the photo.
    pub tags_found: usize,
    /// Tag reprojection RMS error (px).
    pub fit_rms_px: f64,
}

/// Decides whether one more camera look is worth asking for.
#[must_use]
pub fn decide_one_more_look(state: &ScanUncertainty) -> LookDecision {
    if state.flat_inlier_share >= FLAT_FIT_SHARE
        && state.shadow_or_glare_share <= MAX_GLARE_OR_SHADOW_SHARE
    {
        return LookDecision::EnoughFlat {
            sentence: FLAT_ENOUGH_LINE,
        };
    }
    if state.worst_corner_px.is_finite() && state.worst_corner_px < MAX_GOOD_CORNER_PX {
        return LookDecision::EnoughKnown {
            sentence: ENOUGH_LINE,
        };
    }
    let current = state.worst_corner_px.max(0.0);
    let best = state
        .candidates
        .iter()
        .filter(|c| c.is_worthwhile(current))
        .max_by(|a, b| candidate_score(a, current).total_cmp(&candidate_score(b, current)));
    let Some(view) = best.cloned() else {
        return LookDecision::EnoughNoGain {
            sentence: ENOUGH_LINE,
        };
    };
    let doubt_reduction_share = if current > 1e-6 {
        ((current - view.projected_worst_corner_px) / current).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let target = view
        .target_surface
        .as_deref()
        .or(state.worst_surface.as_deref());
    let sentence = match target {
        Some(name) if !name.trim().is_empty() => format!(
            "One photo {} would show the side of {} and set its size.",
            view.direction.phrase(),
            name.trim()
        ),
        _ => format!(
            "One photo {} would show the hidden side and tighten the map.",
            view.direction.phrase()
        ),
    };
    LookDecision::AskOneMore(LookOffer {
        uncovered_share: view.uncovered_share.clamp(0.0, 1.0),
        view,
        doubt_reduction_share,
        sentence,
        timeout_secs: OFFER_TIMEOUT_SECS,
    })
}

fn candidate_score(c: &CandidateView, current_worst_px: f64) -> f64 {
    let doubt_gain = if current_worst_px > 1e-6 {
        ((current_worst_px - c.projected_worst_corner_px) / current_worst_px).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let uncover_gain = (c.uncovered_share / 0.10).clamp(0.0, 1.0);
    // Gentle preference for smaller 20 deg moves when gains tie.
    let ease_bonus = if c.angle_deg <= 25.0 { 0.03 } else { 0.0 };
    doubt_gain + uncover_gain + ease_bonus
}

/// True when an unanswered offer has exceeded [`OFFER_TIMEOUT_SECS`] (20 seconds).
#[must_use]
pub fn offer_expired(elapsed_secs: f64) -> bool {
    elapsed_secs.is_finite() && elapsed_secs >= f64::from(OFFER_TIMEOUT_SECS)
}

/// Formats the plain-English message shown after an extra photo is processed.
#[must_use]
pub fn evaluate_followup(followup: &LookFollowup) -> String {
    if followup.tags_found < MIN_TAG_COUNT
        || !followup.fit_rms_px.is_finite()
        || followup.fit_rms_px > MAX_TAG_FIT_PX
    {
        return DID_NOT_FIT_LINE.into();
    }
    if let (Some(before), Some(after)) = (followup.before_mm, followup.after_mm) {
        if before.is_finite() && after.is_finite() && after < before - 0.5 {
            let mm = after.max(0.5);
            return format!(
                "Better: {} is now sure to {mm:.0} mm",
                followup.surface_name
            );
        }
    }
    NO_CHANGE_LINE.into()
}

/// Convenience builder producing the eight canonical candidate views from per-direction gains.
#[must_use]
pub fn eight_candidate_poses(
    current_worst_px: f64,
    gains_by_direction: &[(LookDirection, f64, f64, Option<String>)],
) -> Vec<CandidateView> {
    EIGHT_VIEW_ANGLES
        .into_iter()
        .map(|(direction, angle_deg)| {
            let angle_scale = if angle_deg > 25.0 { 1.0 } else { 0.72 };
            let (doubt_frac, uncov, target) = gains_by_direction
                .iter()
                .find(|(d, _, _, _)| *d == direction)
                .map_or((0.0, 0.0, None), |(_, d, u, t)| (*d, *u, t.clone()));
            let reduction = (doubt_frac * angle_scale).clamp(0.0, 0.95);
            CandidateView {
                direction,
                angle_deg,
                projected_worst_corner_px: current_worst_px * (1.0 - reduction),
                uncovered_share: (uncov * angle_scale).clamp(0.0, 1.0),
                target_surface: target,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flat_wall_never_asks_for_another_look() {
        let state = ScanUncertainty {
            flat_inlier_share: 0.97,
            shadow_or_glare_share: 0.01,
            worst_corner_px: 3.5,
            worst_surface: Some("Wall".into()),
            candidates: eight_candidate_poses(
                3.5,
                &[(LookDirection::Left, 0.8, 0.05, Some("Wall".into()))],
            ),
        };
        assert_eq!(
            decide_one_more_look(&state),
            LookDecision::EnoughFlat {
                sentence: FLAT_ENOUGH_LINE
            }
        );
    }

    #[test]
    fn well_known_non_flat_room_says_one_look_was_enough() {
        let state = ScanUncertainty {
            flat_inlier_share: 0.70,
            shadow_or_glare_share: 0.05,
            worst_corner_px: 0.75,
            worst_surface: Some("Box 1".into()),
            candidates: Vec::new(),
        };
        assert_eq!(
            decide_one_more_look(&state),
            LookDecision::EnoughKnown {
                sentence: ENOUGH_LINE
            }
        );
    }

    #[test]
    fn deep_box_offers_best_side_and_rejects_weak_gains() {
        let candidates = eight_candidate_poses(
            4.0,
            &[
                (LookDirection::Left, 0.75, 0.06, Some("Box 2".into())),
                (LookDirection::Right, 0.15, 0.005, Some("Box 2".into())),
            ],
        );
        let state = ScanUncertainty {
            flat_inlier_share: 0.65,
            shadow_or_glare_share: 0.04,
            worst_corner_px: 4.0,
            worst_surface: Some("Box 2".into()),
            candidates,
        };
        let LookDecision::AskOneMore(offer) = decide_one_more_look(&state) else {
            panic!("expected AskOneMore offer");
        };
        assert_eq!(offer.view.direction, LookDirection::Left);
        assert_eq!(offer.timeout_secs, 20);
        assert!(offer.doubt_reduction_share >= 0.5);
        assert_eq!(
            offer.sentence,
            "One photo from the left would show the side of Box 2 and set its size."
        );

        let weak = ScanUncertainty {
            candidates: eight_candidate_poses(4.0, &[(LookDirection::Right, 0.1, 0.005, None)]),
            ..state
        };
        assert_eq!(
            decide_one_more_look(&weak),
            LookDecision::EnoughNoGain {
                sentence: ENOUGH_LINE
            }
        );
    }

    #[test]
    fn followup_messages_and_timeout_gate() {
        assert!(!offer_expired(19.9));
        assert!(offer_expired(20.0));

        let bad_tags = LookFollowup {
            surface_name: "Box 2".into(),
            before_mm: Some(14.0),
            after_mm: Some(2.0),
            tags_found: 8,
            fit_rms_px: 0.9,
        };
        assert_eq!(evaluate_followup(&bad_tags), DID_NOT_FIT_LINE);

        let bad_rms = LookFollowup {
            tags_found: 16,
            fit_rms_px: 2.5,
            ..bad_tags.clone()
        };
        assert_eq!(evaluate_followup(&bad_rms), DID_NOT_FIT_LINE);

        let good = LookFollowup {
            tags_found: 16,
            fit_rms_px: 0.8,
            ..bad_tags.clone()
        };
        assert_eq!(
            evaluate_followup(&good),
            "Better: Box 2 is now sure to 2 mm"
        );

        let unchanged = LookFollowup {
            after_mm: Some(13.8),
            ..good
        };
        assert_eq!(evaluate_followup(&unchanged), NO_CHANGE_LINE);
    }
}
