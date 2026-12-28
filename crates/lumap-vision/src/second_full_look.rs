//! Pure planning, agreement gating, countdown, and outline-fusion logic for
//! *A second full look* (`todo/a-second-full-look.md`).
//!
//! Deliberately does **not** duplicate `merge::merge_projector_views` (per-pixel projector fusion)
//! or `second_pass` (cell-level re-read planning). Holds the missing pure-Rust decisions:
//! - When to offer a second look (never during a live show; only for hidden shadow, gloss `> 2%`,
//!   or poor depth) and the visible 20 s countdown ([`maybe_offer_second_look`],
//!   [`OfferCountdown`]).
//! - Pre-pass geometry checks (at least 60% of first-look light; 10 to 35 degree angle)
//!   ([`check_second_view`]).
//! - Disagreement rejection (`> 10%` contradicting shared points drops the second look with
//!   nothing changed) ([`check_agreement`]).
//! - Glare-free reading selection and outline fusion keeping every clean single-view surface,
//!   pairing overlapping outlines (`>= 50%`), and flagging sides differing by `> 2 px`
//!   ([`pick_glare_free_reading`], [`fuse_outlines`]).

/// Folder name under `<projector>/views/` where a second look is saved.
pub const SPOT_TWO_VIEW_ID: &str = "spot-2";

/// Minimum gloss/clipped share of lit projector area that triggers a second-look offer (2%).
pub const MIN_GLOSS_SHARE: f64 = 0.02;

/// Seconds before an ignored second-look offer completes as a one-view scan.
pub const OFFER_TIMEOUT_SECS: f64 = 20.0;

/// Minimum light coverage relative to the first view (60%).
pub const MIN_COVERAGE_RATIO: f64 = 0.60;

/// Minimum camera-angle separation between first and second views (degrees).
pub const MIN_VIEW_ANGLE_DEG: f64 = 10.0;

/// Maximum camera-angle separation between first and second views (degrees).
pub const MAX_VIEW_ANGLE_DEG: f64 = 35.0;

/// Maximum share of shared points allowed to disagree before rejecting the second look (10%).
pub const MAX_DISAGREE_SHARE: f64 = 0.10;

/// Minimum bounding-box overlap ratio required to pair two outlines from different views (50%).
pub const MIN_OVERLAP_RATIO: f64 = 0.50;

/// Side-coordinate difference (camera pixels) above which the surer outline wins and is marked
/// unsure.
pub const SIDE_DISAGREE_PX: f64 = 2.0;

/// Lower bound of the short second-look photo count.
pub const SHORT_PASS_MIN_PHOTOS: u32 = 38;

/// Upper bound of the short second-look photo count.
pub const SHORT_PASS_MAX_PHOTOS: u32 = 42;

/// Positive button label on the offer row.
pub const LOOK_AGAIN_LABEL: &str = "Look again";

/// Finish button label on the offer row.
pub const DONE_LABEL: &str = "Done";

/// Retry button label after a rejected second look.
pub const TRY_AGAIN_LABEL: &str = "Try again";

/// Plain-English explanation shown when a second look disagrees too strongly.
pub const DISAGREE_MESSAGE: &str =
    "The second look did not fit the first, so it was not used. Nothing was changed.";

/// Needs detected in the first look that may justify offering a second full look.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct FirstLookNeeds {
    /// True when an unlit shadow sits next to a lit edge.
    pub has_hidden_shadow: bool,
    /// Fraction of lit area affected by gloss/clipping (`0.0..=1.0`).
    pub gloss_share: f64,
    /// True when depth quality from the first look is poor.
    pub poor_depth: bool,
}

/// Optional offer rendered as one row at the end of a scan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecondLookOffer {
    /// Plain-English prompt shown to the person.
    pub prompt: String,
    /// Expert fold timing summary (`"about 40 photos, under 2 minutes"`).
    pub timing_note: &'static str,
    /// Button label starting the second look.
    pub primary_label: &'static str,
    /// Button label completing the one-view scan immediately.
    pub done_label: &'static str,
}

/// Decides whether to offer a second full look after the first pass.
///
/// Never offers during a live show and never nags when the first look is clean.
#[must_use]
pub fn maybe_offer_second_look(
    needs: FirstLookNeeds,
    live_show_running: bool,
    hidden_object_label: Option<&str>,
) -> Option<SecondLookOffer> {
    if live_show_running {
        return None;
    }
    let has_gloss = needs.gloss_share.is_finite() && needs.gloss_share > MIN_GLOSS_SHARE;
    if !needs.has_hidden_shadow && !has_gloss && !needs.poor_depth {
        return None;
    }
    let prompt = if needs.has_hidden_shadow {
        let what = hidden_object_label
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("Something");
        format!(
            "{what} hides part of the wall. Move the camera about a metre to the left and press {LOOK_AGAIN_LABEL}, or press {DONE_LABEL}."
        )
    } else if has_gloss {
        format!(
            "A shiny patch blinded part of the first look. Move the camera about a metre to the side and press {LOOK_AGAIN_LABEL}, or press {DONE_LABEL}."
        )
    } else {
        format!(
            "A second angle will help measure depth. Move the camera about a metre to the side and press {LOOK_AGAIN_LABEL}, or press {DONE_LABEL}."
        )
    };
    Some(SecondLookOffer {
        prompt,
        timing_note: "about 40 photos, under 2 minutes",
        primary_label: LOOK_AGAIN_LABEL,
        done_label: DONE_LABEL,
    })
}

/// Outcome of advancing [`OfferCountdown`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CountdownState {
    /// Countdown is active with `remaining_secs` whole seconds left (`"Finishing in {n} s"`).
    Counting {
        /// Whole seconds remaining (rounded up).
        remaining_secs: u32,
    },
    /// User touched the screen or keyboard; timer is paused permanently for this offer.
    PausedByUser,
    /// Timeout expired; finish cleanly as a complete one-view scan.
    ExpiredDone,
}

/// Visible 20 s timeout for the optional second-look offer (no internal clock).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OfferCountdown {
    remaining: f64,
    paused: bool,
}

impl Default for OfferCountdown {
    fn default() -> Self {
        Self::new()
    }
}

impl OfferCountdown {
    /// Creates a fresh countdown starting at [`OFFER_TIMEOUT_SECS`].
    #[must_use]
    pub const fn new() -> Self {
        Self {
            remaining: OFFER_TIMEOUT_SECS,
            paused: false,
        }
    }

    /// Stops the countdown the moment the person touches anything.
    pub fn touch(&mut self) {
        self.paused = true;
    }

    /// Advances the countdown by `dt_secs` and returns its current state.
    pub fn tick(&mut self, dt_secs: f64) -> CountdownState {
        if self.paused {
            return CountdownState::PausedByUser;
        }
        let dt = if dt_secs.is_finite() && dt_secs > 0.0 {
            dt_secs
        } else {
            0.0
        };
        self.remaining = (self.remaining - dt).max(0.0);
        if self.remaining <= 0.0 {
            CountdownState::ExpiredDone
        } else {
            CountdownState::Counting {
                remaining_secs: self.remaining.ceil() as u32,
            }
        }
    }

    /// Formats the visible countdown label when actively counting.
    #[must_use]
    pub fn status_line(&self) -> Option<String> {
        if self.paused || self.remaining <= 0.0 {
            None
        } else {
            Some(format!("Finishing in {} s", self.remaining.ceil() as u32))
        }
    }
}

/// Pre-pass validation result for the candidate second camera position.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecondViewCheck {
    /// Position sees enough light and has a good baseline angle (`10..=35` deg).
    Ready,
    /// New place sees less than 60% of the first view's light.
    TooLittleLight {
        /// Plain-English recovery prompt.
        message: &'static str,
    },
    /// Camera moved less than 10 degrees from the first view.
    TooClose {
        /// Plain-English recovery prompt.
        message: &'static str,
    },
    /// Camera moved more than 35 degrees from the first view.
    TooFar {
        /// Plain-English recovery prompt.
        message: &'static str,
    },
}

/// Checks whether a moved camera view is ready for the short second pass.
#[must_use]
pub fn check_second_view(coverage_ratio: f64, view_angle_deg: f64) -> SecondViewCheck {
    if !coverage_ratio.is_finite() || coverage_ratio < MIN_COVERAGE_RATIO {
        return SecondViewCheck::TooLittleLight {
            message: "The camera sees less of the light from there. Turn it towards the wall.",
        };
    }
    if !view_angle_deg.is_finite() || view_angle_deg < MIN_VIEW_ANGLE_DEG {
        return SecondViewCheck::TooClose {
            message: "That is too close to the first place. Move it further to the side.",
        };
    }
    if view_angle_deg > MAX_VIEW_ANGLE_DEG {
        return SecondViewCheck::TooFar {
            message: "That is too far round to match the first place. Move it a little closer.",
        };
    }
    SecondViewCheck::Ready
}

/// Result of checking shared points between view 1 and view 2.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AgreementResult {
    /// Agreement is within limits; second look may be merged.
    Accepted {
        /// Fraction of shared points that disagreed (`0.0..=0.10`).
        disagree_share: f64,
    },
    /// More than 10% of shared points disagreed; drop the second look completely.
    Rejected {
        /// Fraction of shared points that disagreed (`> 0.10`).
        disagree_share: f64,
        /// Plain-English notice explaining nothing was changed.
        message: &'static str,
    },
}

/// Evaluates whether the second view agrees with the first across shared points.
#[must_use]
pub fn check_agreement(shared_points: usize, disagreeing_points: usize) -> AgreementResult {
    if shared_points == 0 {
        return AgreementResult::Rejected {
            disagree_share: 1.0,
            message: DISAGREE_MESSAGE,
        };
    }
    let bad = disagreeing_points.min(shared_points);
    let share = bad as f64 / shared_points as f64;
    if share > MAX_DISAGREE_SHARE {
        AgreementResult::Rejected {
            disagree_share: share,
            message: DISAGREE_MESSAGE,
        }
    } else {
        AgreementResult::Accepted {
            disagree_share: share,
        }
    }
}

/// One pixel reading from a single view used during glare rescue.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewReading {
    /// Measured intensity or value.
    pub value: f64,
    /// Confidence weight (`0.0..=1.0`).
    pub confidence: f64,
    /// True when glare or highlight clipping spoiled this view's reading.
    pub clipped: bool,
}

/// Picks the glare-free reading between two views, averaging only when both are unclipped.
#[must_use]
pub fn pick_glare_free_reading(first: ViewReading, second: ViewReading) -> Option<f64> {
    let ok1 = first.value.is_finite() && !first.clipped;
    let ok2 = second.value.is_finite() && !second.clipped;
    match (ok1, ok2) {
        (true, false) => Some(first.value),
        (false, true) => Some(second.value),
        (true, true) => {
            let w1 = unit(first.confidence);
            let w2 = unit(second.confidence);
            let sum = w1 + w2;
            if sum > 1e-9 {
                Some((first.value * w1 + second.value * w2) / sum)
            } else {
                Some(0.5 * (first.value + second.value))
            }
        }
        (false, false) => None,
    }
}

/// Axis-aligned surface outline `[left, top, right, bottom]` carried into projector pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct SurfaceOutline {
    /// Outline identifier.
    pub id: String,
    /// Corners `[left, top, right, bottom]` in projector pixels.
    pub rect: [f64; 4],
    /// Confidence score (`0.0..=1.0`).
    pub confidence: f64,
    /// True when the source camera's correspondence map is clean at this surface.
    pub clean_map: bool,
}

/// One surface outline after merging view 1 and view 2.
#[derive(Debug, Clone, PartialEq)]
pub struct FusedOutline {
    /// Surface identifier (preserves view 1's id when paired).
    pub id: String,
    /// Merged `[left, top, right, bottom]` rectangle.
    pub rect: [f64; 4],
    /// Combined confidence (`0.0..=1.0`).
    pub confidence: f64,
    /// True when paired sides disagreed by more than [`SIDE_DISAGREE_PX`] (surer side kept).
    pub unsure: bool,
    /// True when this surface came solely from the second look (new surface discovered).
    pub added_by_second_look: bool,
}

/// Summary produced by [`fuse_outlines`].
#[derive(Debug, Clone, PartialEq)]
pub struct FusionSummary {
    /// All kept outlines (no clean first-look surface is ever lost).
    pub outlines: Vec<FusedOutline>,
    /// Number of brand-new surfaces contributed solely by the second look.
    pub added_count: usize,
    /// Plain-English summary line (for example `"Found 2 more surfaces"`).
    pub summary_line: String,
}

/// Fuses outlines from view 1 and view 2 in projector pixels.
///
/// - Pairs outlines overlapping by at least [`MIN_OVERLAP_RATIO`].
/// - Averages paired sides weighted by confidence, except when a side differs by more than
///   [`SIDE_DISAGREE_PX`] (keeps the surer view's side and flags `unsure = true`).
/// - Preserves every clean surface seen by only one view.
#[must_use]
pub fn fuse_outlines(first: &[SurfaceOutline], second: &[SurfaceOutline]) -> FusionSummary {
    let mut used_second = vec![false; second.len()];
    let mut outlines = Vec::with_capacity(first.len() + second.len());

    for a in first {
        let match_idx = second
            .iter()
            .enumerate()
            .filter(|(j, b)| !used_second[*j] && b.clean_map)
            .filter_map(|(j, b)| {
                let ov = overlap_ratio(a.rect, b.rect);
                (ov >= MIN_OVERLAP_RATIO).then_some((j, ov))
            })
            .max_by(|x, y| x.1.total_cmp(&y.1))
            .map(|(j, _)| j);

        if let Some(j) = match_idx {
            used_second[j] = true;
            let b = &second[j];
            let (rect, unsure) =
                merge_rects(a.rect, unit(a.confidence), b.rect, unit(b.confidence));
            outlines.push(FusedOutline {
                id: a.id.clone(),
                rect,
                confidence: unit(a.confidence).max(unit(b.confidence)),
                unsure,
                added_by_second_look: false,
            });
        } else if a.clean_map {
            outlines.push(FusedOutline {
                id: a.id.clone(),
                rect: a.rect,
                confidence: unit(a.confidence),
                unsure: false,
                added_by_second_look: false,
            });
        }
    }

    let mut added_count = 0_usize;
    for (j, b) in second.iter().enumerate() {
        if !used_second[j] && b.clean_map {
            added_count += 1;
            outlines.push(FusedOutline {
                id: b.id.clone(),
                rect: b.rect,
                confidence: unit(b.confidence),
                unsure: false,
                added_by_second_look: true,
            });
        }
    }
    let summary_line = match added_count {
        0 => "No extra surfaces found".to_owned(),
        1 => "Found 1 more surface".to_owned(),
        n => format!("Found {n} more surfaces"),
    };
    FusionSummary {
        outlines,
        added_count,
        summary_line,
    }
}

fn overlap_ratio(a: [f64; 4], b: [f64; 4]) -> f64 {
    let ix0 = a[0].max(b[0]);
    let iy0 = a[1].max(b[1]);
    let ix1 = a[2].min(b[2]);
    let iy1 = a[3].min(b[3]);
    let iw = (ix1 - ix0).max(0.0);
    let ih = (iy1 - iy0).max(0.0);
    let inter = iw * ih;
    let area_a = (a[2] - a[0]).max(0.0) * (a[3] - a[1]).max(0.0);
    let area_b = (b[2] - b[0]).max(0.0) * (b[3] - b[1]).max(0.0);
    let union = area_a + area_b - inter;
    if union > 1e-9 {
        inter / union
    } else {
        0.0
    }
}

fn merge_rects(a: [f64; 4], wa: f64, b: [f64; 4], wb: f64) -> ([f64; 4], bool) {
    let mut out = [0.0_f64; 4];
    let mut unsure = false;
    let w_sum = wa + wb;
    for i in 0..4 {
        if (a[i] - b[i]).abs() > SIDE_DISAGREE_PX {
            unsure = true;
            out[i] = if wa >= wb { a[i] } else { b[i] };
        } else if w_sum > 1e-9 {
            out[i] = (a[i] * wa + b[i] * wb) / w_sum;
        } else {
            out[i] = 0.5 * (a[i] + b[i]);
        }
    }
    (out, unsure)
}

#[inline]
fn unit(v: f64) -> f64 {
    if v.is_finite() {
        v.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offer_only_fires_when_needed_and_never_during_a_live_show() {
        assert_eq!(
            maybe_offer_second_look(FirstLookNeeds::default(), false, None),
            None
        );
        assert_eq!(
            maybe_offer_second_look(
                FirstLookNeeds {
                    has_hidden_shadow: true,
                    ..Default::default()
                },
                true,
                None
            ),
            None
        );
        let offer = maybe_offer_second_look(
            FirstLookNeeds {
                has_hidden_shadow: true,
                ..Default::default()
            },
            false,
            Some("The cupboard"),
        )
        .unwrap_or_else(|| panic!("expected offer"));
        assert!(offer
            .prompt
            .contains("The cupboard hides part of the wall."));
        assert_eq!(offer.timing_note, "about 40 photos, under 2 minutes");

        let mut cd = OfferCountdown::new();
        assert_eq!(
            cd.tick(5.0),
            CountdownState::Counting { remaining_secs: 15 }
        );
        assert_eq!(cd.status_line().as_deref(), Some("Finishing in 15 s"));
        cd.touch();
        assert_eq!(cd.tick(30.0), CountdownState::PausedByUser);
        assert_eq!(cd.status_line(), None);

        let mut exp = OfferCountdown::new();
        assert_eq!(exp.tick(20.0), CountdownState::ExpiredDone);
    }

    #[test]
    fn pre_pass_view_checks_and_disagreement_rejection_work() {
        assert!(matches!(
            check_second_view(0.4, 20.0),
            SecondViewCheck::TooLittleLight { .. }
        ));
        assert!(matches!(
            check_second_view(0.8, 5.0),
            SecondViewCheck::TooClose { .. }
        ));
        assert!(matches!(
            check_second_view(0.8, 45.0),
            SecondViewCheck::TooFar { .. }
        ));
        assert_eq!(check_second_view(0.75, 22.0), SecondViewCheck::Ready);

        assert!(matches!(
            check_agreement(100, 10),
            AgreementResult::Accepted { .. }
        ));
        assert!(matches!(
            check_agreement(100, 11),
            AgreementResult::Rejected { message, .. } if message == DISAGREE_MESSAGE
        ));
    }

    #[test]
    fn glare_rescue_picks_unclipped_view_and_averages_clean_views() {
        let clipped = ViewReading {
            value: 255.0,
            confidence: 1.0,
            clipped: true,
        };
        let clean = ViewReading {
            value: 140.0,
            confidence: 0.8,
            clipped: false,
        };
        assert_eq!(pick_glare_free_reading(clipped, clean), Some(140.0));
        assert_eq!(pick_glare_free_reading(clean, clipped), Some(140.0));
        assert_eq!(pick_glare_free_reading(clipped, clipped), None);

        let a = ViewReading {
            value: 100.0,
            confidence: 0.25,
            clipped: false,
        };
        let b = ViewReading {
            value: 200.0,
            confidence: 0.75,
            clipped: false,
        };
        assert_eq!(pick_glare_free_reading(a, b), Some(175.0));
    }

    #[test]
    #[allow(
        clippy::float_cmp,
        reason = "This fixture checks exact limits or preserved values."
    )]
    fn fuse_outlines_keeps_first_adds_hidden_side_and_flags_large_side_gap() {
        let view1 = [
            SurfaceOutline {
                id: "box-front".to_owned(),
                rect: [100.0, 100.0, 200.0, 200.0],
                confidence: 0.9,
                clean_map: true,
            },
            SurfaceOutline {
                id: "wall".to_owned(),
                rect: [0.0, 0.0, 500.0, 400.0],
                confidence: 0.8,
                clean_map: true,
            },
        ];
        let view2 = [
            SurfaceOutline {
                id: "box-front-2".to_owned(),
                rect: [100.0, 100.0, 206.0, 200.0],
                confidence: 0.5,
                clean_map: true,
            },
            SurfaceOutline {
                id: "box-side".to_owned(),
                rect: [200.0, 100.0, 260.0, 200.0],
                confidence: 0.85,
                clean_map: true,
            },
        ];
        let fused = fuse_outlines(&view1, &view2);
        assert_eq!(fused.outlines.len(), 3);
        assert_eq!(fused.added_count, 1);
        assert_eq!(fused.summary_line, "Found 1 more surface");
        assert!(fused.outlines[0].unsure);
        // Surer view 1 right edge (200.0) wins over view 2 (206.0).
        assert_eq!(fused.outlines[0].rect[2], 200.0);
        assert!(fused.outlines[2].added_by_second_look);
    }
}
