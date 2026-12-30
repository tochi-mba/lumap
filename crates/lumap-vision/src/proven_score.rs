//! Persistent proven-score summary, expert breakdown, and holdout calibration built directly
//! on [`crate::align::score`] (zero duplicated math).
//!
//! Provides:
//! - [`ProvenRecord`]: `serde`-serializable snapshot stored optionally with `scan.toml` (missing
//!   fields on older scans deserialize cleanly), greyed out when movement is detected afterwards.
//! - [`ProvenBreakdown`]: expert "Details" view keeping legacy `"within / off / not measured"`
//!   counts beside the plain-English proven headline.
//! - [`eval_holdout_calibration`]: verifies the 97% precision rule on held-back room batches,
//!   including doubled sharpening/bounce error stress tests.

use crate::doubt::Reason;
use serde::{Deserialize, Serialize};

pub use crate::align::score::{
    calibrate_sigma_scale, norm_cdf, score_sides, within_goal_prob, LineStyle, ProvenReport,
    SampleReading, ScoredSide, SideInput, SideVerdict, UnsureWhy, DEFAULT_GOAL_PX, FINE_GOAL_PX,
    PROVEN_PROB,
};

/// Button label when an unsure side needs a closer look.
pub const LOOK_CLOSER_BUTTON: &str = "Look closer";
/// Button label when the projector may have moved since the proof ran.
pub const CHECK_AGAIN_BUTTON: &str = "Check again";
/// Target precision required on held-back rooms for sides labeled proven (97%).
pub const HOLDOUT_PRECISION_TARGET: f64 = 0.97;
/// Notice shown when movement invalidated a previously proven score.
pub const STALE_MOVED_NOTICE: &str = "The projector may have moved since";

/// Maps a scan tile [`Reason`] to its plain [`UnsureWhy`] phrase for side reporting.
#[must_use]
pub const fn unsure_from_doubt(reason: Reason) -> UnsureWhy {
    match reason {
        Reason::Dark => UnsureWhy::TooDark,
        Reason::Unread | Reason::Edge => UnsureWhy::Unseen,
        Reason::Glare | Reason::Glow => UnsureWhy::SpillDetected,
        Reason::Washed | Reason::Uneven | Reason::Coarse | Reason::PlaneNotSure => UnsureWhy::Noisy,
    }
}

/// Optional `serde`-serializable proven-score record stored inside `scan.toml`.
///
/// Older scan files lacking these fields deserialize cleanly without migration.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ProvenRecord {
    /// Share of outline length proven within `goal_px` (`0.0..=1.0`).
    #[serde(default)]
    pub score: f64,
    /// Tolerance goal used in camera pixels.
    #[serde(default = "default_goal")]
    pub goal_px: f64,
    /// Sigma widening factor calibrated to satisfy the 97% holdout rule.
    #[serde(default = "default_one")]
    pub sigma_scale: f64,
    /// Optional physical scale (`mm` per camera pixel).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scale_mm_per_px: Option<f64>,
    /// True when movement detected after the check invalidated the score.
    #[serde(default)]
    pub stale_after_bump: bool,
    /// Count of proven sides.
    #[serde(default)]
    pub proven_count: usize,
    /// Count of close sides.
    #[serde(default)]
    pub close_count: usize,
    /// Count of unsure sides.
    #[serde(default)]
    pub unsure_count: usize,
    /// Count of hidden sides.
    #[serde(default)]
    pub hidden_count: usize,
    /// Plain-English first-line headline captured at check time.
    #[serde(default)]
    pub headline: String,
    /// Longest unsure side summary, when any side could not be proven.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub top_unsure: Option<String>,
}

fn default_goal() -> f64 {
    DEFAULT_GOAL_PX
}

fn default_one() -> f64 {
    1.0
}

impl ProvenRecord {
    /// Creates a persisted record from a live [`ProvenReport`] and calibration factor.
    #[must_use]
    pub fn from_report(report: &ProvenReport, sigma_scale: f64) -> Self {
        let top_unsure = report
            .sides
            .iter()
            .filter(|s| matches!(s.verdict, SideVerdict::Unsure(_)))
            .max_by(|a, b| a.length_px.total_cmp(&b.length_px))
            .map(|s| s.accessible_label.clone());
        Self {
            score: report.score,
            goal_px: report.goal_px,
            sigma_scale: sigma_scale.max(1.0),
            scale_mm_per_px: report.scale_mm_per_px,
            stale_after_bump: report.stale_after_bump,
            proven_count: report.proven_count,
            close_count: report.close_count,
            unsure_count: report.unsure_count,
            hidden_count: report.hidden_count,
            headline: report.headline(),
            top_unsure,
        }
    }

    /// Marks this record stale after bump detection finds movement.
    pub fn mark_stale_after_bump(&mut self) {
        self.stale_after_bump = true;
        self.score = 0.0;
        self.headline = "The projector may have moved since. Check again to prove this map.".into();
    }

    /// Recommended single follow-up action button label, or `None` when fully proven.
    #[must_use]
    pub fn next_action(&self) -> Option<&'static str> {
        if self.stale_after_bump {
            Some(CHECK_AGAIN_BUTTON)
        } else if self.unsure_count > 0 || self.proven_count == 0 {
            Some(LOOK_CLOSER_BUTTON)
        } else {
            None
        }
    }

    /// True when the score should be rendered greyed out due to post-check movement.
    #[must_use]
    pub const fn is_greyed_out(&self) -> bool {
        self.stale_after_bump
    }
}

/// Expert "Details" breakdown combining the legacy three counts with per-side states.
#[derive(Debug, Clone, PartialEq)]
pub struct ProvenBreakdown {
    /// Plain-English headline replacing the legacy count line.
    pub headline: String,
    /// Sides proven or close within goal (`"within"`).
    pub within_count: usize,
    /// Sides measured off edge (`"off"`).
    pub off_count: usize,
    /// Sides not seen, too dark, hidden, or stale (`"not measured"`).
    pub not_measured_count: usize,
    /// Per-side non-colour line styles and accessible names.
    pub rows: Vec<(String, LineStyle, f64, f64)>,
}

impl ProvenBreakdown {
    /// Builds an expert breakdown directly from a [`ProvenReport`].
    #[must_use]
    pub fn from_report(report: &ProvenReport) -> Self {
        let mut within_count = 0usize;
        let mut off_count = 0usize;
        let mut not_measured_count = 0usize;
        let mut rows = Vec::with_capacity(report.sides.len());
        for s in &report.sides {
            match s.verdict {
                SideVerdict::Proven | SideVerdict::Close => within_count += 1,
                SideVerdict::Unsure(UnsureWhy::TooFar | UnsureWhy::SpillDetected) => {
                    off_count += 1;
                }
                SideVerdict::Unsure(_) | SideVerdict::Hidden => not_measured_count += 1,
            }
            rows.push((
                s.accessible_label.clone(),
                s.verdict.line_style(),
                s.mean_miss_px,
                s.max_sigma_px,
            ));
        }
        Self {
            headline: report.headline(),
            within_count,
            off_count,
            not_measured_count,
            rows,
        }
    }

    /// Formats the legacy expert summary line (`"26 within, 3 off, 4 not measured"`).
    #[must_use]
    pub fn format_expert_counts(&self) -> String {
        format!(
            "{} within, {} off, {} not measured",
            self.within_count, self.off_count, self.not_measured_count
        )
    }
}

/// Summary of checking the 97% proven-precision guarantee on a held-back batch of observations.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HoldoutCheck {
    /// Widening factor applied to reported sigmas (`>= 1.0`).
    pub sigma_scale: f64,
    /// Number of observations labeled proven (`prob >= 0.95`).
    pub proven_total: usize,
    /// Number of proven observations genuinely within `goal_px`.
    pub proven_within_goal: usize,
    /// Empirical precision `proven_within_goal / proven_total` (`1.0` when none proven).
    pub precision: f64,
    /// True when empirical precision met [`HOLDOUT_PRECISION_TARGET`] (`>= 0.97`).
    pub meets_target: bool,
}

/// Evaluates whether `sigma_scale` satisfies the 97% proven rule on held-back observations
/// `(measured_miss_px, reported_sigma_px, true_abs_err_px)`.
#[must_use]
pub fn eval_holdout_calibration(
    holdout: &[(f64, f64, f64)],
    goal_px: f64,
    sigma_scale: f64,
) -> HoldoutCheck {
    let scale = sigma_scale.max(1.0);
    let mut proven_total = 0usize;
    let mut proven_within_goal = 0usize;
    for &(miss, sigma, true_err) in holdout {
        if within_goal_prob(miss, sigma * scale, goal_px) >= PROVEN_PROB {
            proven_total += 1;
            if true_err.abs() <= goal_px {
                proven_within_goal += 1;
            }
        }
    }
    let precision = if proven_total > 0 {
        proven_within_goal as f64 / proven_total as f64
    } else {
        1.0
    };
    HoldoutCheck {
        sigma_scale: scale,
        proven_total,
        proven_within_goal,
        precision,
        meets_target: precision >= HOLDOUT_PRECISION_TARGET,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(miss: f64, sigma: f64) -> SampleReading {
        SampleReading {
            miss_px: miss,
            sigma_px: sigma,
            after_correction: true,
            has_spill: false,
            seen: true,
        }
    }

    #[test]
    #[allow(
        clippy::float_cmp,
        reason = "This fixture checks exact limits or preserved values."
    )]
    fn record_defaults_cleanly_and_greys_out_on_bump() {
        let legacy = ProvenRecord::default();
        assert!(!legacy.stale_after_bump);
        assert_eq!(legacy.score, 0.0);
        assert_eq!(legacy.next_action(), Some(LOOK_CLOSER_BUTTON));

        let inputs = vec![SideInput {
            surface_name: "door".into(),
            side_name: "left side".into(),
            length_px: 100.0,
            samples: vec![sample(0.1, 0.3)],
            hidden: false,
        }];
        let report = score_sides(&inputs, DEFAULT_GOAL_PX, 1.0, Some(1.5), false);
        let mut rec = ProvenRecord::from_report(&report, 1.0);
        assert!(!rec.is_greyed_out());
        assert_eq!(rec.next_action(), None);
        assert_eq!(rec.goal_px, DEFAULT_GOAL_PX);
        assert!(rec.top_unsure.is_none());

        rec.mark_stale_after_bump();
        assert!(rec.is_greyed_out());
        assert_eq!(rec.next_action(), Some(CHECK_AGAIN_BUTTON));
        assert!(rec.headline.contains(STALE_MOVED_NOTICE));
    }

    #[test]
    fn breakdown_matches_legacy_three_counts_and_maps_doubt_reasons() {
        let inputs = vec![
            SideInput {
                surface_name: "door".into(),
                side_name: "left side".into(),
                length_px: 60.0,
                samples: vec![sample(0.1, 0.3)],
                hidden: false,
            },
            SideInput {
                surface_name: "box".into(),
                side_name: "top side".into(),
                length_px: 20.0,
                samples: vec![sample(3.5, 0.3)],
                hidden: false,
            },
            SideInput {
                surface_name: "panel".into(),
                side_name: "right side".into(),
                length_px: 20.0,
                samples: Vec::new(),
                hidden: false,
            },
        ];
        let report = score_sides(&inputs, DEFAULT_GOAL_PX, 1.0, None, false);
        let breakdown = ProvenBreakdown::from_report(&report);
        assert_eq!(
            breakdown.format_expert_counts(),
            "1 within, 1 off, 1 not measured"
        );
        assert_eq!(unsure_from_doubt(Reason::Dark), UnsureWhy::TooDark);
        assert_eq!(unsure_from_doubt(Reason::Glow), UnsureWhy::SpillDetected);
        assert_eq!(unsure_from_doubt(Reason::Unread), UnsureWhy::Unseen);
    }

    #[test]
    fn holdout_calibration_holds_under_doubled_error_stress() {
        let train: Vec<(f64, f64, f64)> = (0..120)
            .map(|i| {
                let miss = (f64::from(i % 5) - 2.0) * 0.3;
                let true_err = if i % 8 == 0 { 2.8 } else { miss.abs() + 0.2 };
                (miss, 0.4, true_err)
            })
            .collect();
        let doubled_holdout: Vec<(f64, f64, f64)> = train
            .iter()
            .map(|&(m, s, e)| (m, s, if e > 1.5 { e * 2.0 } else { e }))
            .collect();
        let scale = calibrate_sigma_scale(&train, DEFAULT_GOAL_PX, HOLDOUT_PRECISION_TARGET);
        let check = eval_holdout_calibration(&doubled_holdout, DEFAULT_GOAL_PX, scale);
        assert!(check.meets_target, "{check:?}");
    }
}
