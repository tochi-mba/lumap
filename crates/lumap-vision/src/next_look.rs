//! Doubt-driven next-camera-position scoring for `one-more-look-only-when-it-helps`.
//!
//! Decides once at the end of a scan whether **one** extra photo will genuinely improve the room
//! model:
//! 1. Flat wall (`>= 95%` explained and `<= 2%` occluded/glare gap): never asks.
//! 2. Already sure (`worst_corner_doubt_px < 1.0` and `<= 2%` gap): never asks.
//! 3. Otherwise scores candidate camera spots (the eight standard angles) and offers the best
//!    one only if it halves the worst corner's doubt or uncovers at least `2%` of the picture.

/// Seconds before an ignored next-look offer dismisses itself automatically.
pub const OFFER_TIMEOUT_SECS: u64 = 20;
/// Share of readings explained by one flat plane before a wall counts as flat.
pub const FLAT_EXPLAINED_MIN: f64 = 0.95;
/// Maximum occluded or glare gap share still allowed when calling a look enough.
pub const MAX_FLAT_GAP_FRAC: f64 = 0.02;
/// Maximum corner doubt (camera pixels) considered sure enough without another look.
pub const MAX_CONFIDENT_CORNER_PX: f64 = 1.0;
/// Minimum fractional reduction of worst-corner doubt that justifies another photo (`50%`).
pub const MIN_DOUBT_HALVING: f64 = 0.5;
/// Minimum uncovered share of the picture that justifies another photo (`2%`).
pub const MIN_UNCOVER_FRAC: f64 = 0.02;

/// Copy shown when a single scan already captured a flat wall cleanly.
pub const FLAT_ENOUGH_MSG: &str = "One look was enough: this wall is flat.";
/// Copy shown when all surface corners are already sure enough.
pub const SURE_ENOUGH_MSG: &str = "One look was enough.";
/// Primary accept button label on the offer card.
pub const TAKE_ONE_MORE_LOOK: &str = "Take one more look";
/// Quiet dismiss button label on the offer card.
pub const GOOD_ENOUGH: &str = "Good enough";
/// Copy shown when a follow-up photo could not be registered to the wall tags.
pub const PHOTO_DID_NOT_FIT_MSG: &str = "That photo did not fit. Nothing was changed.";
/// Copy shown when a follow-up photo registered cleanly but did not reduce uncertainty.
pub const LOOK_CHANGED_NOTHING_MSG: &str = "That look changed nothing.";

/// The eight candidate camera positions considered around the original scan spot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CameraSpot {
    /// 20 degrees to the left of the first camera position.
    Left20,
    /// 35 degrees to the left of the first camera position.
    Left35,
    /// 20 degrees to the right of the first camera position.
    Right20,
    /// 35 degrees to the right of the first camera position.
    Right35,
    /// A head lower, 20 degrees off-axis.
    Lower20,
    /// A head lower, 35 degrees off-axis.
    Lower35,
    /// A head higher, 20 degrees off-axis.
    Higher20,
    /// A head higher, 35 degrees off-axis.
    Higher35,
}

impl CameraSpot {
    /// All eight standard candidate spots in deterministic evaluation order.
    pub const ALL: [Self; 8] = [
        Self::Left20,
        Self::Left35,
        Self::Right20,
        Self::Right35,
        Self::Lower20,
        Self::Lower35,
        Self::Higher20,
        Self::Higher35,
    ];

    /// Plain-English side phrase used in the offer sentence.
    #[must_use]
    pub const fn phrase(self) -> &'static str {
        match self {
            Self::Left20 | Self::Left35 => "from the left",
            Self::Right20 | Self::Right35 => "from the right",
            Self::Lower20 | Self::Lower35 => "a little lower",
            Self::Higher20 | Self::Higher35 => "a little higher",
        }
    }

    /// Angle step in degrees relative to the first look (`20` or `35`).
    #[must_use]
    pub const fn degrees(self) -> u16 {
        match self {
            Self::Left20 | Self::Right20 | Self::Lower20 | Self::Higher20 => 20,
            Self::Left35 | Self::Right35 | Self::Lower35 | Self::Higher35 => 35,
        }
    }
}

/// Estimated gain from taking one additional photo at `spot`.
#[derive(Debug, Clone, PartialEq)]
pub struct LookReason {
    /// Candidate camera spot being scored.
    pub spot: CameraSpot,
    /// Fractional reduction of the worst corner's doubt (`0.0..=1.0`; `>= 0.5` halves it).
    pub doubt_reduction: f64,
    /// Share of the projector picture uncovered past known depth steps (`0.0..=1.0`).
    pub uncovered_frac: f64,
    /// Optional object or surface name whose side would be revealed (e.g. `"Box 2"`).
    pub subject_name: Option<String>,
}

impl LookReason {
    /// True when this spot meets the threshold to justify asking for one more look.
    #[must_use]
    pub fn worth_asking(&self) -> bool {
        let doubt = clean_frac(self.doubt_reduction);
        let gap = clean_frac(self.uncovered_frac);
        doubt >= MIN_DOUBT_HALVING || gap >= MIN_UNCOVER_FRAC
    }

    /// Plain-English sentence explaining what one photo at `spot` will accomplish.
    #[must_use]
    pub fn explains(&self) -> String {
        let where_from = self.spot.phrase();
        if let Some(name) = self
            .subject_name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            format!("One photo {where_from} would show the side of {name} and set its size.")
        } else if clean_frac(self.uncovered_frac) >= MIN_UNCOVER_FRAC {
            format!("One photo {where_from} would uncover hidden parts of the wall.")
        } else {
            format!("One photo {where_from} would sharpen the room's depth.")
        }
    }
}

/// Summary of the current scan's certainty and candidate extra camera positions.
#[derive(Debug, Clone, PartialEq)]
pub struct NextLookInput {
    /// Fraction of readings explained by one flat plane (`0.0..=1.0`).
    pub flat_explained_frac: f64,
    /// Fraction of the picture hidden by shadow, occlusion, or glare (`0.0..=1.0`).
    pub occluded_or_glare_frac: f64,
    /// Worst surface-corner uncertainty in camera pixels.
    pub worst_corner_doubt_px: f64,
    /// Scored candidate spots around the first camera position.
    pub candidates: Vec<LookReason>,
}

/// Offer presented to the user when one more photo is genuinely helpful.
#[derive(Debug, Clone, PartialEq)]
pub struct NextLookOffer {
    /// Best candidate camera spot.
    pub spot: CameraSpot,
    /// Why this spot was chosen.
    pub reason: LookReason,
    /// Auto-dismiss timeout in seconds (`OFFER_TIMEOUT_SECS`).
    pub timeout_secs: u64,
    /// Plain-English sentence explaining the concrete gain.
    pub message: String,
    /// Primary accept button label.
    pub accept_label: &'static str,
    /// Secondary dismiss button label.
    pub dismiss_label: &'static str,
}

/// Outcome of deciding whether to ask for one more camera photo after a scan.
#[derive(Debug, Clone, PartialEq)]
pub enum NextLookVerdict {
    /// A single flat plane explains the wall cleanly; do not ask.
    FlatEnough {
        /// Plain-English completion line.
        message: &'static str,
    },
    /// Surface corners are already confident enough; do not ask.
    SureEnough {
        /// Plain-English completion line.
        message: &'static str,
    },
    /// One extra photo will meaningfully reduce doubt or uncover an occluded/glare gap.
    Offer(NextLookOffer),
}

/// Scores a single candidate spot deterministically (`0.0` when non-helpful or invalid).
///
/// Doubt reduction and uncovered picture share are weighted so that halving corner doubt (`0.5`)
/// and uncovering `2%` (`0.02`) contribute cleanly on the same scale, with a slight preference
/// for smaller `20°` moves on exact ties.
#[must_use]
pub fn score_next_look(reason: &LookReason) -> f64 {
    if !reason.worth_asking() {
        return 0.0;
    }
    let doubt = clean_frac(reason.doubt_reduction);
    let gap = clean_frac(reason.uncovered_frac);
    let angle_tie = if reason.spot.degrees() <= 20 {
        1e-4
    } else {
        0.0
    };
    doubt + gap * 10.0 + angle_tie
}

/// Decides whether to say "One look was enough" or offer the single best extra camera spot.
#[must_use]
pub fn should_offer_next_look(input: &NextLookInput) -> NextLookVerdict {
    let flat = clean_frac(input.flat_explained_frac);
    let gap = clean_frac(input.occluded_or_glare_frac);
    let doubt_px = if input.worst_corner_doubt_px.is_finite() {
        input.worst_corner_doubt_px.max(0.0)
    } else {
        f64::INFINITY
    };

    if flat >= FLAT_EXPLAINED_MIN && gap <= MAX_FLAT_GAP_FRAC {
        return NextLookVerdict::FlatEnough {
            message: FLAT_ENOUGH_MSG,
        };
    }
    if doubt_px < MAX_CONFIDENT_CORNER_PX && gap <= MAX_FLAT_GAP_FRAC {
        return NextLookVerdict::SureEnough {
            message: SURE_ENOUGH_MSG,
        };
    }

    let best = input
        .candidates
        .iter()
        .filter(|c| c.worth_asking())
        .max_by(|a, b| score_next_look(a).total_cmp(&score_next_look(b)));
    let Some(reason) = best.cloned() else {
        return NextLookVerdict::SureEnough {
            message: SURE_ENOUGH_MSG,
        };
    };
    let message = reason.explains();
    NextLookVerdict::Offer(NextLookOffer {
        spot: reason.spot,
        reason,
        timeout_secs: OFFER_TIMEOUT_SECS,
        message,
        accept_label: TAKE_ONE_MORE_LOOK,
        dismiss_label: GOOD_ENOUGH,
    })
}

/// Formats the honest post-photo message after trying one more look.
#[must_use]
pub fn look_result_message(
    subject: Option<&str>,
    new_error_mm: Option<f64>,
    fit_ok: bool,
) -> String {
    if !fit_ok {
        return PHOTO_DID_NOT_FIT_MSG.to_string();
    }
    match new_error_mm.filter(|mm| mm.is_finite() && *mm >= 0.0) {
        Some(mm) => {
            let name = subject
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or("The room");
            format!("Better: {name} is now sure to {mm:.0} mm.")
        }
        None => LOOK_CHANGED_NOTHING_MSG.to_string(),
    }
}

fn clean_frac(v: f64) -> f64 {
    if v.is_finite() {
        v.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;

    fn reason(
        spot: CameraSpot,
        doubt_reduction: f64,
        uncovered_frac: f64,
        subject_name: Option<&str>,
    ) -> LookReason {
        LookReason {
            spot,
            doubt_reduction,
            uncovered_frac,
            subject_name: subject_name.map(str::to_string),
        }
    }

    #[test]
    fn confident_scan_returns_sure_enough_without_offering() {
        let input = NextLookInput {
            flat_explained_frac: 0.72,
            occluded_or_glare_frac: 0.01,
            worst_corner_doubt_px: 0.65,
            candidates: vec![reason(CameraSpot::Left20, 0.8, 0.05, Some("Box 2"))],
        };
        assert_eq!(
            should_offer_next_look(&input),
            NextLookVerdict::SureEnough {
                message: SURE_ENOUGH_MSG
            }
        );
    }

    #[test]
    fn flat_wall_with_zero_added_value_never_offers() {
        let input = NextLookInput {
            flat_explained_frac: 0.97,
            occluded_or_glare_frac: 0.005,
            worst_corner_doubt_px: 2.2,
            candidates: vec![reason(CameraSpot::Right35, 0.6, 0.0, None)],
        };
        assert_eq!(
            should_offer_next_look(&input),
            NextLookVerdict::FlatEnough {
                message: FLAT_ENOUGH_MSG
            }
        );
    }

    #[test]
    fn wall_with_occluded_or_glare_gap_offers_best_spot_with_plain_copy_and_20s_timeout() {
        let input = NextLookInput {
            flat_explained_frac: 0.96,
            occluded_or_glare_frac: 0.05,
            worst_corner_doubt_px: 0.8,
            candidates: vec![
                reason(CameraSpot::Right20, 0.1, 0.015, Some("Shelf")),
                reason(CameraSpot::Left20, 0.25, 0.06, Some("Box 2")),
                reason(CameraSpot::Higher35, 0.2, 0.03, Some("Box 2")),
            ],
        };
        let NextLookVerdict::Offer(offer) = should_offer_next_look(&input) else {
            panic!("expected offer for occluded/glare gap");
        };
        assert_eq!(offer.spot, CameraSpot::Left20);
        assert_eq!(offer.timeout_secs, 20);
        assert_eq!(offer.accept_label, "Take one more look");
        assert_eq!(offer.dismiss_label, "Good enough");
        assert_eq!(
            offer.message,
            "One photo from the left would show the side of Box 2 and set its size."
        );
    }

    #[test]
    fn doubt_halving_candidate_wins_even_without_large_gap_and_ties_prefer_20_degrees() {
        let input = NextLookInput {
            flat_explained_frac: 0.6,
            occluded_or_glare_frac: 0.01,
            worst_corner_doubt_px: 3.4,
            candidates: vec![
                reason(CameraSpot::Right35, 0.65, 0.0, None),
                reason(CameraSpot::Left20, 0.65, 0.0, None),
            ],
        };
        let NextLookVerdict::Offer(offer) = should_offer_next_look(&input) else {
            panic!("expected offer when doubt can be halved");
        };
        assert_eq!(offer.spot, CameraSpot::Left20);
        assert_eq!(
            offer.message,
            "One photo from the left would sharpen the room's depth."
        );
    }

    #[test]
    fn non_helpful_candidates_never_nag_and_follow_up_messages_are_honest() {
        let weak = NextLookInput {
            flat_explained_frac: 0.7,
            occluded_or_glare_frac: 0.04,
            worst_corner_doubt_px: 2.5,
            candidates: vec![
                reason(CameraSpot::Lower20, 0.2, 0.01, None),
                reason(CameraSpot::Higher20, f64::NAN, -0.5, None),
            ],
        };
        assert_eq!(
            score_next_look(&weak.candidates[0]),
            0.0,
            "below threshold scores 0"
        );
        assert_eq!(
            score_next_look(&weak.candidates[1]),
            0.0,
            "invalid values score 0"
        );
        assert_eq!(
            should_offer_next_look(&weak),
            NextLookVerdict::SureEnough {
                message: SURE_ENOUGH_MSG
            }
        );
        assert_eq!(
            look_result_message(Some("Box 2"), Some(2.1), true),
            "Better: Box 2 is now sure to 2 mm."
        );
        assert_eq!(
            look_result_message(Some("Box 2"), None, true),
            LOOK_CHANGED_NOTHING_MSG
        );
        assert_eq!(
            look_result_message(Some("Box 2"), Some(2.1), false),
            PHOTO_DID_NOT_FIT_MSG
        );
    }
}
