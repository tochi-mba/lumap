//! Honest "proven" score: the share of outline length proven within the alignment goal.
//!
//! For each sample with measured miss `m`, error `s`, and goal `T` (`2` camera px by default,
//! `1` where the photo allows), the chance it lies within goal is
//! `Phi((T - m) / s) - Phi((-T - m) / s)`. A side is called **proven** only when that chance
//! reaches [`PROVEN_PROB`] (95%), measured in photos taken after the last correction, with no
//! light spill detected. Unseen samples always count as not proven.

/// Minimum probability (95%) required to call a sample or side proven.
pub const PROVEN_PROB: f64 = 0.95;
/// Default alignment goal in camera pixels.
pub const DEFAULT_GOAL_PX: f64 = 2.0;
/// Tighter goal used when the photo supports sub-pixel certainty.
pub const FINE_GOAL_PX: f64 = 1.0;

/// Line style encoding side verdict independently of colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LineStyle {
    /// Solid line: proven.
    Solid,
    /// Dashed line: close but below the 95% bar.
    Dashed,
    /// Dotted line: unsure.
    Dotted,
    /// No line drawn: hidden.
    None,
}

/// Plain-English reason a side could not be proven.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum UnsureWhy {
    /// Too dark to read reliably.
    TooDark,
    /// Not seen by the camera.
    Unseen,
    /// Edge noise pushed uncertainty too wide.
    Noisy,
    /// Light spilled past the edge onto the surface behind.
    SpillDetected,
    /// Measured before the last correction was applied.
    BeforeCorrection,
    /// Projector or camera may have moved since the check.
    StaleAfterBump,
    /// Measured miss exceeded the goal.
    TooFar,
}

impl UnsureWhy {
    /// Short plain-English phrase shown beside the side name.
    #[must_use]
    pub const fn plain(self) -> &'static str {
        match self {
            Self::TooDark => "too dark",
            Self::Unseen => "not seen",
            Self::Noisy => "too noisy",
            Self::SpillDetected => "light spilled",
            Self::BeforeCorrection => "not re-checked after move",
            Self::StaleAfterBump => "moved since",
            Self::TooFar => "off edge",
        }
    }
}

/// Single-word verdict stored for every side of an outline.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SideVerdict {
    /// At least 95% likely within goal after the last correction, with no spill.
    Proven,
    /// Seen and measured, below 95% but above 50% likely within goal.
    Close,
    /// Could not be proven, with plain reason.
    Unsure(UnsureWhy),
    /// Side is hidden (occluded or off projector frame).
    Hidden,
}

impl SideVerdict {
    /// State word for UI lists and accessible names.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Proven => "Proven",
            Self::Close => "Close",
            Self::Unsure(_) => "Unsure",
            Self::Hidden => "Hidden",
        }
    }

    /// Non-colour line style for drawing on the wall picture.
    #[must_use]
    pub const fn line_style(self) -> LineStyle {
        match self {
            Self::Proven => LineStyle::Solid,
            Self::Close => LineStyle::Dashed,
            Self::Unsure(_) => LineStyle::Dotted,
            Self::Hidden => LineStyle::None,
        }
    }
}

/// One measured sample along a side.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SampleReading {
    /// Measured signed miss from the true edge (camera pixels).
    pub miss_px: f64,
    /// Estimated 1-sigma uncertainty of `miss_px` (camera pixels).
    pub sigma_px: f64,
    /// True only when photographed after the most recent alignment correction.
    pub after_correction: bool,
    /// True when light spilled past the edge.
    pub has_spill: bool,
    /// True when the camera actually saw this sample.
    pub seen: bool,
}

/// Input data for scoring one outline side.
#[derive(Debug, Clone, PartialEq)]
pub struct SideInput {
    /// Surface display name (for example `"tall panel"`).
    pub surface_name: String,
    /// Side display name (for example `"right side"`).
    pub side_name: String,
    /// Outline length represented by this side (projector pixels or mm).
    pub length_px: f64,
    /// Measured samples along the side.
    pub samples: Vec<SampleReading>,
    /// True when the side is hidden or off the projector frame.
    pub hidden: bool,
}

/// Scored result for one side.
#[derive(Debug, Clone, PartialEq)]
pub struct ScoredSide {
    /// Surface display name.
    pub surface_name: String,
    /// Side display name.
    pub side_name: String,
    /// Side outline length.
    pub length_px: f64,
    /// Verdict for this side.
    pub verdict: SideVerdict,
    /// Lowest probability within goal across seen samples (`0.0..=1.0`).
    pub prob_within: f64,
    /// Mean absolute miss across seen samples (camera pixels).
    pub mean_miss_px: f64,
    /// Worst widened sigma across seen samples (camera pixels).
    pub max_sigma_px: f64,
    /// Accessible name starting with the state word (`"Proven: left side of door"`).
    pub accessible_label: String,
}

/// Overall proven-score report for a map or alignment check.
#[derive(Debug, Clone, PartialEq)]
pub struct ProvenReport {
    /// Share of total outline length proven within goal (`0.0..=1.0`).
    pub score: f64,
    /// Goal tolerance used (camera pixels).
    pub goal_px: f64,
    /// Optional physical scale (`mm` per camera pixel) when known.
    pub scale_mm_per_px: Option<f64>,
    /// True when movement was detected after this check ran.
    pub stale_after_bump: bool,
    /// Per-side verdicts and figures.
    pub sides: Vec<ScoredSide>,
    /// Count of proven sides.
    pub proven_count: usize,
    /// Count of close sides.
    pub close_count: usize,
    /// Count of unsure sides.
    pub unsure_count: usize,
    /// Count of hidden sides.
    pub hidden_count: usize,
}

impl ProvenReport {
    /// Plain-English first line for the align sheet and scan summary.
    ///
    /// Never uses the words "wrong" or "failed".
    #[must_use]
    pub fn headline(&self) -> String {
        if self.stale_after_bump {
            return "The projector may have moved since. Check again to prove this map.".into();
        }
        if self.proven_count == 0 || self.score <= 0.0 {
            return "Could not prove this map. It may still look fine.".into();
        }
        let pct = (self.score * 100.0).round().clamp(0.0, 100.0) as u32;
        let goal_words = match self.scale_mm_per_px {
            Some(scale) if scale.is_finite() && scale > 0.0 => {
                let mm = (self.goal_px * scale).max(0.5);
                if (mm - mm.round()).abs() < 0.05 {
                    format!("{:.0} mm", mm.round())
                } else {
                    format!("{mm:.1} mm")
                }
            }
            _ => "a hair".into(),
        };
        let mut line = format!("{pct} % proven within {goal_words}.");
        if let Some(unsure) = self
            .sides
            .iter()
            .filter(|s| matches!(s.verdict, SideVerdict::Unsure(_)))
            .max_by(|a, b| a.length_px.total_cmp(&b.length_px))
        {
            if let SideVerdict::Unsure(why) = unsure.verdict {
                use std::fmt::Write as _;
                let _ = write!(
                    line,
                    " Not sure: the {} of the {} ({}).",
                    unsure.side_name,
                    unsure.surface_name,
                    why.plain()
                );
            }
        }
        line
    }
}

/// Standard normal CDF `Phi(x)` (Abramowitz-Stegun 7.1.26, error `< 1.5e-7`).
#[must_use]
pub fn norm_cdf(x: f64) -> f64 {
    if !x.is_finite() {
        return if x.is_sign_positive() { 1.0 } else { 0.0 };
    }
    let sign = if x < 0.0 { -1.0 } else { 1.0 };
    let z = x.abs() / std::f64::consts::SQRT_2;
    let t = 1.0 / (1.0 + 0.327_591_1 * z);
    let poly = (((((1.061_405_429 * t - 1.453_152_027) * t) + 1.421_413_741) * t - 0.284_496_736)
        * t
        + 0.254_829_592)
        * t;
    let erf = sign * (1.0 - poly * (-z * z).exp());
    (0.5 * (1.0 + erf)).clamp(0.0, 1.0)
}

/// Probability that a sample with miss `m` and error `s` lies inside `[-goal, +goal]`.
#[must_use]
pub fn within_goal_prob(miss_px: f64, sigma_px: f64, goal_px: f64) -> f64 {
    if !(miss_px.is_finite() && sigma_px.is_finite() && goal_px.is_finite())
        || goal_px <= 0.0
        || sigma_px < 0.0
    {
        return 0.0;
    }
    if sigma_px <= 1e-12 {
        return if miss_px.abs() <= goal_px { 1.0 } else { 0.0 };
    }
    (norm_cdf((goal_px - miss_px) / sigma_px) - norm_cdf((-goal_px - miss_px) / sigma_px))
        .clamp(0.0, 1.0)
}

fn score_one(input: &SideInput, goal_px: f64, sigma_scale: f64, stale: bool) -> ScoredSide {
    let scale = sigma_scale.max(1.0);
    let (verdict, prob_within, mean_miss_px, max_sigma_px) = if input.hidden {
        (SideVerdict::Hidden, 0.0, 0.0, 0.0)
    } else if stale {
        (
            SideVerdict::Unsure(UnsureWhy::StaleAfterBump),
            0.0,
            0.0,
            0.0,
        )
    } else if input.samples.is_empty() {
        (SideVerdict::Unsure(UnsureWhy::TooDark), 0.0, 0.0, 0.0)
    } else {
        let mut min_prob = 1.0_f64;
        let mut sum_miss = 0.0_f64;
        let mut max_sig = 0.0_f64;
        let mut seen_n = 0usize;
        let mut any_spill = false;
        let mut any_before = false;
        let mut any_unseen = false;
        for s in &input.samples {
            if !s.seen {
                any_unseen = true;
                min_prob = 0.0;
                continue;
            }
            seen_n += 1;
            let sig = s.sigma_px * scale;
            max_sig = max_sig.max(sig);
            sum_miss += s.miss_px.abs();
            any_spill |= s.has_spill;
            any_before |= !s.after_correction;
            min_prob = min_prob.min(within_goal_prob(s.miss_px, sig, goal_px));
        }
        let mean_miss = if seen_n > 0 {
            sum_miss / seen_n as f64
        } else {
            0.0
        };
        let verdict = if seen_n == 0 || any_unseen {
            SideVerdict::Unsure(UnsureWhy::Unseen)
        } else if any_before {
            SideVerdict::Unsure(UnsureWhy::BeforeCorrection)
        } else if any_spill {
            SideVerdict::Unsure(UnsureWhy::SpillDetected)
        } else if min_prob >= PROVEN_PROB {
            SideVerdict::Proven
        } else if min_prob >= 0.50 {
            SideVerdict::Close
        } else if mean_miss > goal_px {
            SideVerdict::Unsure(UnsureWhy::TooFar)
        } else {
            SideVerdict::Unsure(UnsureWhy::Noisy)
        };
        (verdict, min_prob, mean_miss, max_sig)
    };
    let accessible_label = format!(
        "{}: {} of {}",
        verdict.label(),
        input.side_name,
        input.surface_name
    );
    ScoredSide {
        surface_name: input.surface_name.clone(),
        side_name: input.side_name.clone(),
        length_px: input.length_px.max(0.0),
        verdict,
        prob_within,
        mean_miss_px,
        max_sigma_px,
        accessible_label,
    }
}

/// Scores every side and computes overall proven outline length share.
#[must_use]
pub fn score_sides(
    inputs: &[SideInput],
    goal_px: f64,
    sigma_scale: f64,
    scale_mm_per_px: Option<f64>,
    stale_after_bump: bool,
) -> ProvenReport {
    let sides: Vec<ScoredSide> = inputs
        .iter()
        .map(|s| score_one(s, goal_px, sigma_scale, stale_after_bump))
        .collect();
    let (mut total_len, mut proven_len) = (0.0, 0.0);
    let (mut proven_count, mut close_count, mut unsure_count, mut hidden_count) = (0, 0, 0, 0);
    for s in &sides {
        total_len += s.length_px;
        match s.verdict {
            SideVerdict::Proven => {
                proven_len += s.length_px;
                proven_count += 1;
            }
            SideVerdict::Close => close_count += 1,
            SideVerdict::Unsure(_) => unsure_count += 1,
            SideVerdict::Hidden => hidden_count += 1,
        }
    }
    let score = if total_len > 0.0 && !stale_after_bump {
        (proven_len / total_len).clamp(0.0, 1.0)
    } else {
        0.0
    };
    ProvenReport {
        score,
        goal_px,
        scale_mm_per_px,
        stale_after_bump,
        sides,
        proven_count,
        close_count,
        unsure_count,
        hidden_count,
    }
}

/// Finds the smallest widening factor `>= 1.0` so that at least `target_precision` (e.g. `0.97`)
/// of observations called proven (`prob >= 0.95`) genuinely satisfy `true_abs_err <= goal_px`.
///
/// Each tuple is `(measured_miss_px, reported_sigma_px, true_abs_err_px)`.
#[must_use]
pub fn calibrate_sigma_scale(
    observations: &[(f64, f64, f64)],
    goal_px: f64,
    target_precision: f64,
) -> f64 {
    let mut scale = 1.0_f64;
    for _ in 0..80 {
        let mut proven = 0usize;
        let mut right = 0usize;
        for &(miss, sigma, true_err) in observations {
            if within_goal_prob(miss, sigma * scale, goal_px) >= PROVEN_PROB {
                proven += 1;
                if true_err.abs() <= goal_px {
                    right += 1;
                }
            }
        }
        if proven == 0 || (right as f64 / proven as f64) >= target_precision {
            return scale;
        }
        scale *= 1.05;
    }
    scale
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
    fn norm_cdf_matches_standard_values() {
        assert!((norm_cdf(0.0) - 0.5).abs() < 1e-6);
        assert!((norm_cdf(1.0) - 0.841_344_7).abs() < 1e-6);
        assert!((norm_cdf(-1.0) - 0.158_655_3).abs() < 1e-6);
        assert!((norm_cdf(1.96) - 0.975_002_1).abs() < 1e-5);
        assert!((norm_cdf(3.0) - 0.998_650_1).abs() < 1e-5);
    }

    #[test]
    fn score_sides_builds_plain_headlines_and_non_colour_styles() {
        let inputs = vec![
            SideInput {
                surface_name: "door".into(),
                side_name: "left side".into(),
                length_px: 96.0,
                samples: vec![sample(0.1, 0.3)],
                hidden: false,
            },
            SideInput {
                surface_name: "tall panel".into(),
                side_name: "right side".into(),
                length_px: 4.0,
                samples: Vec::new(),
                hidden: false,
            },
        ];
        let report = score_sides(&inputs, 2.0, 1.0, Some(1.5), false);
        assert!((report.score - 0.96).abs() < 1e-9);
        assert_eq!(report.sides[0].verdict.line_style(), LineStyle::Solid);
        assert_eq!(report.sides[1].verdict.line_style(), LineStyle::Dotted);
        assert!(report.sides[0]
            .accessible_label
            .starts_with("Proven: left side of door"));
        let headline = report.headline();
        assert!(headline.contains("96 % proven within 3 mm."), "{headline}");
        assert!(
            headline.contains("Not sure: the right side of the tall panel (too dark)."),
            "{headline}"
        );

        let hair = score_sides(&inputs, 2.0, 1.0, None, false);
        assert!(hair.headline().contains("within a hair."));

        let stale = score_sides(&inputs, 2.0, 1.0, Some(1.5), true);
        assert!(stale.headline().contains("may have moved since"));
        assert!((stale.score - 0.0).abs() < 1e-9);

        let none_proven = score_sides(&inputs[1..], 2.0, 1.0, None, false);
        assert_eq!(
            none_proven.headline(),
            "Could not prove this map. It may still look fine."
        );
    }

    #[test]
    fn calibrate_sigma_scale_achieves_97_percent_rule() {
        let mut obs = Vec::new();
        for i in 0..200 {
            let miss = (f64::from(i % 7) - 3.0) * 0.25;
            // Optimistic sigma (0.35 px) when true errors occasionally jump to 2.5 px.
            let true_err = if i % 10 == 0 {
                2.5
            } else {
                miss.abs() + f64::from(i % 5) * 0.15
            };
            obs.push((miss, 0.35, true_err));
        }
        let scale = calibrate_sigma_scale(&obs, DEFAULT_GOAL_PX, 0.97);
        assert!(scale > 1.0, "expected widening above 1.0, got {scale}");
        let mut proven = 0usize;
        let mut right = 0usize;
        for &(miss, sigma, true_err) in &obs {
            if within_goal_prob(miss, sigma * scale, DEFAULT_GOAL_PX) >= PROVEN_PROB {
                proven += 1;
                if true_err <= DEFAULT_GOAL_PX {
                    right += 1;
                }
            }
        }
        if proven > 0 {
            assert!(right as f64 / proven as f64 >= 0.97);
        }
    }
}
