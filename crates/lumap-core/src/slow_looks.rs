//! Core metadata, easing stages, output-rate selection, and plain-English status copy for
//! *slow-looks-are-said-and-eased*.
//!
//! This module is the single shared home for:
//! - Estimated CPU cost tiers per [`GeneratorKind`] ([`CostTier`], [`look_cost`]).
//! - Combined resolution-and-rate easing stages ([`EaseStage`], [`ease_dimensions`]).
//! - Selecting the fastest active output's refresh rate so a slower laptop panel does not pace a
//!   faster projector ([`fastest_output_hz`], [`frame_budget_ms`]).
//! - Plain-English status pill text naming the slowest source alongside the **Lighter** action
//!   ([`SlowLookNotice`], [`slow_look_notice`], [`status_word`]), never claiming `"Smooth"` while
//!   any source is late.
//!
//! No I/O, no threads, no internal clock.

use crate::project::GeneratorKind;

/// Label on the button shown beside a slow-source status notice.
pub const LIGHTER_BUTTON_LABEL: &str = "Lighter";

/// Default refresh rate assumed when no active output reports a valid rate (Hz).
pub const DEFAULT_OUTPUT_HZ: f32 = 60.0;

/// Minimum refresh rate clamped during output pacing (Hz).
pub const MIN_OUTPUT_HZ: f32 = 30.0;

/// Maximum refresh rate clamped during output pacing (Hz).
pub const MAX_OUTPUT_HZ: f32 = 240.0;

/// Estimated CPU cost tier for drawing a look at its native size.
///
/// Values are conservative estimates, not benchmarks of the user's computer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CostTier {
    /// Expected to draw comfortably under 4 ms on a typical CPU.
    Light,
    /// Expected to draw in roughly 4 to 16 ms on a typical CPU.
    Medium,
    /// Expected to take over 16 ms on a typical CPU and benefit from easing or GPU rendering.
    Heavy,
}

impl CostTier {
    /// Plain-English hint for a Library tile hover or subtitle.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Light => "Easy on this computer",
            Self::Medium => "Moderate on this computer",
            Self::Heavy => "Heavy on this computer",
        }
    }

    /// True when the look should be flagged as potentially heavy on CPU-only machines.
    #[must_use]
    pub const fn is_heavy(self) -> bool {
        matches!(self, Self::Heavy)
    }
}

/// Estimated CPU cost summary for one [`GeneratorKind`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LookCost {
    /// Coarse cost tier.
    pub tier: CostTier,
    /// Rough estimated CPU frame time (ms) at native size.
    pub est_ms: f32,
    /// Always `true` unless replaced by a live measurement.
    pub is_estimate: bool,
}

impl LookCost {
    const fn estimated(tier: CostTier, est_ms: f32) -> Self {
        Self {
            tier,
            est_ms,
            is_estimate: true,
        }
    }
}

/// Returns the conservative estimated CPU cost of `kind` at its native size.
#[must_use]
pub const fn look_cost(kind: GeneratorKind) -> LookCost {
    match kind {
        // Tall layered scenes and composite multi-pass looks.
        GeneratorKind::CathedralCorridor
        | GeneratorKind::AbyssalHallway
        | GeneratorKind::NeonSubway
        | GeneratorKind::NocturnalAlley
        | GeneratorKind::OrbitalAirlock
        | GeneratorKind::PaperForest
        | GeneratorKind::StainedGlassWaltz
        | GeneratorKind::UkiyoeStorm
        | GeneratorKind::AstrolabeVault
        | GeneratorKind::EscherStairwell
        | GeneratorKind::GhibliWorkshop
        | GeneratorKind::MonolithRift
        | GeneratorKind::StopmotionVillage
        | GeneratorKind::KyotoWindow
        | GeneratorKind::TheLift => LookCost::estimated(CostTier::Heavy, 45.0),

        // Multi-octave fluid, fire, or glow-enabled procedural looks.
        GeneratorKind::Fire
        | GeneratorKind::HearthEmbers
        | GeneratorKind::SolarNebula
        | GeneratorKind::InkFlow
        | GeneratorKind::Aurora
        | GeneratorKind::AutumnLanterns
        | GeneratorKind::CherryDrift
        | GeneratorKind::Water
        | GeneratorKind::Plasma
        | GeneratorKind::Kaleidoscope
        | GeneratorKind::LissajousLaser
        | GeneratorKind::InfiniteTunnel
        | GeneratorKind::Waterfall => LookCost::estimated(CostTier::Medium, 10.0),

        _ => LookCost::estimated(CostTier::Light, 3.0),
    }
}

/// Shared resolution-and-rate easing ladder for slow sources.
///
/// Steps down smoothly so a slow look keeps playing without starving films, cameras, or other
/// surfaces on the wall.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum EaseStage {
    /// Full resolution and full update rate.
    #[default]
    Full,
    /// Full resolution, updating every second frame.
    HalfRate,
    /// Half width and height (quarter pixel count), updating every second frame.
    HalfResHalfRate,
    /// Half width and height, updating every fourth frame.
    QuarterRate,
}

impl EaseStage {
    /// Every stage from full quality to lightest.
    pub const ALL: [Self; 4] = [
        Self::Full,
        Self::HalfRate,
        Self::HalfResHalfRate,
        Self::QuarterRate,
    ];

    /// Resolution scale multiplier (`1.0` or `0.5`).
    #[must_use]
    pub const fn resolution_scale(self) -> f32 {
        match self {
            Self::Full | Self::HalfRate => 1.0,
            Self::HalfResHalfRate | Self::QuarterRate => 0.5,
        }
    }

    /// Display frames between source updates (`1`, `2`, or `4`).
    #[must_use]
    pub const fn rate_divisor(self) -> u32 {
        match self {
            Self::Full => 1,
            Self::HalfRate | Self::HalfResHalfRate => 2,
            Self::QuarterRate => 4,
        }
    }

    /// Steps one notch lighter (used automatically and by the **Lighter** button).
    #[must_use]
    pub const fn lighter(self) -> Self {
        match self {
            Self::Full => Self::HalfRate,
            Self::HalfRate => Self::HalfResHalfRate,
            Self::HalfResHalfRate | Self::QuarterRate => Self::QuarterRate,
        }
    }

    /// Steps one notch back toward full quality after sustained on-time frames.
    #[must_use]
    pub const fn recover(self) -> Self {
        match self {
            Self::Full | Self::HalfRate => Self::Full,
            Self::HalfResHalfRate => Self::HalfRate,
            Self::QuarterRate => Self::HalfResHalfRate,
        }
    }

    /// Plain-English description of what easing is active.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Full => "full quality",
            Self::HalfRate => "half rate",
            Self::HalfResHalfRate => "half size and half rate",
            Self::QuarterRate => "half size and quarter rate",
        }
    }

    /// True when `frame_index` should draw a fresh update at this stage.
    #[must_use]
    pub const fn should_render(self, frame_index: u64) -> bool {
        frame_index.is_multiple_of(self.rate_divisor() as u64)
    }
}

/// Scales `(width, height)` for `stage`, keeping each side even when halved and always `>= 2`.
#[must_use]
pub fn ease_dimensions(width: u32, height: u32, stage: EaseStage) -> (u32, u32) {
    let w = width.max(2);
    let h = height.max(2);
    if stage.resolution_scale() >= 1.0 {
        return (w, h);
    }
    let half = |d: u32| ((d / 2) & !1).max(2);
    (half(w), half(h))
}

/// Picks the fastest valid output refresh rate so a slower panel never paces a faster projector.
///
/// Ignores non-finite and non-positive values and clamps valid rates into
/// `MIN_OUTPUT_HZ..=MAX_OUTPUT_HZ`. Returns `None` if no output reported a valid rate.
#[must_use]
pub fn fastest_output_hz(outputs_hz: &[f32]) -> Option<f32> {
    outputs_hz
        .iter()
        .copied()
        .filter(|hz| hz.is_finite() && *hz > 0.0)
        .map(|hz| hz.clamp(MIN_OUTPUT_HZ, MAX_OUTPUT_HZ))
        .reduce(f32::max)
}

/// Converts a target refresh rate into a frame budget in milliseconds.
///
/// Falls back to [`DEFAULT_OUTPUT_HZ`] when `target_hz` is missing, non-finite, or non-positive.
#[must_use]
pub fn frame_budget_ms(target_hz: Option<f32>) -> f64 {
    let hz = target_hz
        .filter(|v| v.is_finite() && *v > 0.0)
        .map_or(DEFAULT_OUTPUT_HZ, |v| v.clamp(MIN_OUTPUT_HZ, MAX_OUTPUT_HZ));
    1_000.0 / f64::from(hz)
}

/// Timing snapshot for one active source fed into [`build_slow_report`].
#[derive(Debug, Clone, PartialEq)]
pub struct SourceTiming {
    /// Stable source identifier.
    pub id: String,
    /// Display name shown to the user (such as `"Winter window"`).
    pub display_name: String,
    /// Recent draw time in milliseconds.
    pub draw_ms: f64,
    /// Whether the source missed its deadline (`late_sources()`).
    pub is_late: bool,
    /// Easing stage currently applied to this source.
    pub stage: EaseStage,
}

/// Plain-English notice rendered in the editor status pill when one or more sources are slow.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlowLookNotice {
    /// Identifier of the slowest offending source (target of the **Lighter** button).
    pub primary_id: String,
    /// Headline naming the slow source, e.g. `"Winter window is slow here"`.
    pub headline: String,
    /// Optional detail describing active easing or recommended next step.
    pub detail: String,
    /// True when the **Lighter** button should be enabled (source can still step lighter).
    pub can_step_lighter: bool,
    /// Label to display on the action button ([`LIGHTER_BUTTON_LABEL`]).
    pub action_label: &'static str,
}

/// Aggregated report derived from `late_sources()` and per-source timings.
#[derive(Debug, Clone, PartialEq)]
pub struct SlowLookReport {
    /// Active late sources ordered slowest-first (deterministic id tie-break).
    pub slow_ids: Vec<String>,
    /// Status pill word: `"Smooth"` only when `slow_ids` is empty.
    pub status: &'static str,
    /// Optional notice for the status pill when at least one source is late.
    pub notice: Option<SlowLookNotice>,
}

/// Returns the short status word for the editor status pill.
///
/// Never returns `"Smooth"` while any source is late.
#[must_use]
pub const fn status_word(late_count: usize) -> &'static str {
    if late_count == 0 {
        "Smooth"
    } else {
        "Slow here"
    }
}

/// Builds a deterministic plain-English notice from late sources ordered slowest-first.
#[must_use]
pub fn slow_look_notice(slow_sources: &[&SourceTiming]) -> Option<SlowLookNotice> {
    let first = *slow_sources.first()?;
    let primary_name = clean_name(&first.display_name, &first.id);
    let headline = match slow_sources.len() {
        1 => format!("{primary_name} is slow here"),
        2 => {
            let second_name = clean_name(&slow_sources[1].display_name, &slow_sources[1].id);
            format!("{primary_name} and {second_name} are slow here")
        }
        n => format!("{primary_name} and {} more are slow here", n - 1),
    };
    let can_step_lighter = first.stage.lighter() != first.stage;
    let detail = if first.stage == EaseStage::Full {
        "Press Lighter to keep the wall smooth.".to_owned()
    } else if can_step_lighter {
        format!(
            "Drawing at {} so the wall stays smooth.",
            first.stage.label()
        )
    } else {
        format!(
            "Already at {}. Try a simpler look on this wall.",
            first.stage.label()
        )
    };
    Some(SlowLookNotice {
        primary_id: first.id.clone(),
        headline,
        detail,
        can_step_lighter,
        action_label: LIGHTER_BUTTON_LABEL,
    })
}

/// Builds a [`SlowLookReport`] from active source timings and the frame budget.
///
/// A source counts as slow when `is_late` is true or its finite `draw_ms` exceeds `budget_ms`.
#[must_use]
pub fn build_slow_report(sources: &[SourceTiming], budget_ms: f64) -> SlowLookReport {
    let budget = if budget_ms.is_finite() && budget_ms > 0.0 {
        budget_ms
    } else {
        frame_budget_ms(None)
    };
    let mut slow: Vec<&SourceTiming> = sources
        .iter()
        .filter(|s| s.is_late || (s.draw_ms.is_finite() && s.draw_ms > budget))
        .collect();
    slow.sort_by(|a, b| {
        let da = if a.draw_ms.is_finite() {
            a.draw_ms
        } else {
            0.0
        };
        let db = if b.draw_ms.is_finite() {
            b.draw_ms
        } else {
            0.0
        };
        db.total_cmp(&da).then_with(|| a.id.cmp(&b.id))
    });
    let slow_ids = slow.iter().map(|s| s.id.clone()).collect();
    let status = status_word(slow.len());
    let notice = slow_look_notice(&slow);
    SlowLookReport {
        slow_ids,
        status,
        notice,
    }
}

fn clean_name<'a>(display_name: &'a str, fallback_id: &'a str) -> &'a str {
    let trimmed = display_name.trim();
    if trimmed.is_empty() {
        fallback_id
    } else {
        trimmed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn timing(id: &str, name: &str, draw_ms: f64, is_late: bool, stage: EaseStage) -> SourceTiming {
        SourceTiming {
            id: id.to_owned(),
            display_name: name.to_owned(),
            draw_ms,
            is_late,
            stage,
        }
    }

    #[test]
    fn cost_tiers_flag_heavy_scenes_as_estimates() {
        let heavy = look_cost(GeneratorKind::CathedralCorridor);
        assert_eq!(heavy.tier, CostTier::Heavy);
        assert!(heavy.tier.is_heavy());
        assert!(heavy.is_estimate);
        assert_eq!(heavy.tier.label(), "Heavy on this computer");

        let light = look_cost(GeneratorKind::ColorCycle);
        assert_eq!(light.tier, CostTier::Light);
        assert!(!light.tier.is_heavy());
    }

    #[test]
    fn ease_stage_steps_down_recovers_and_keeps_even_dimensions() {
        assert_eq!(EaseStage::Full.lighter(), EaseStage::HalfRate);
        assert_eq!(EaseStage::HalfRate.lighter(), EaseStage::HalfResHalfRate);
        assert_eq!(EaseStage::HalfResHalfRate.lighter(), EaseStage::QuarterRate);
        assert_eq!(EaseStage::QuarterRate.lighter(), EaseStage::QuarterRate);
        assert_eq!(EaseStage::QuarterRate.recover(), EaseStage::HalfResHalfRate);
        assert_eq!(EaseStage::HalfResHalfRate.recover(), EaseStage::HalfRate);
        assert_eq!(EaseStage::HalfRate.recover(), EaseStage::Full);

        assert_eq!(ease_dimensions(960, 540, EaseStage::Full), (960, 540));
        assert_eq!(ease_dimensions(960, 540, EaseStage::HalfRate), (960, 540));
        assert_eq!(
            ease_dimensions(960, 540, EaseStage::HalfResHalfRate),
            (480, 270)
        );
        assert_eq!(ease_dimensions(3, 3, EaseStage::QuarterRate), (2, 2));
        assert_eq!(
            (0..8)
                .filter(|&f| EaseStage::QuarterRate.should_render(f))
                .collect::<Vec<_>>(),
            vec![0, 4]
        );
    }

    #[test]
    fn fastest_output_hz_prevents_slow_panel_from_pacing_120hz_projector() {
        assert_eq!(fastest_output_hz(&[60.0, 120.0]), Some(120.0));
        assert_eq!(fastest_output_hz(&[f32::NAN, -60.0, 0.0]), None);
        assert_eq!(fastest_output_hz(&[480.0]), Some(240.0));
        assert_eq!(fastest_output_hz(&[12.0]), Some(30.0));
        let b120 = frame_budget_ms(Some(120.0));
        assert!((b120 - (1_000.0 / 120.0)).abs() < 1e-6);
        let b_default = frame_budget_ms(Some(f32::INFINITY));
        assert!((b_default - (1_000.0 / 60.0)).abs() < 1e-6);
    }

    #[test]
    fn slow_report_never_says_smooth_when_late_and_names_slowest_first() {
        let ok = build_slow_report(&[timing("a", "Aura", 4.0, false, EaseStage::Full)], 16.6);
        assert_eq!(ok.status, "Smooth");
        assert!(ok.notice.is_none());

        let mixed = [
            timing("fire", "Fireplace", 20.0, true, EaseStage::Full),
            timing("winter", "Winter window", 68.0, true, EaseStage::Full),
            timing("ok", "Stars", 2.0, false, EaseStage::Full),
        ];
        let rep = build_slow_report(&mixed, 16.6);
        assert_eq!(rep.status, "Slow here");
        assert_eq!(rep.slow_ids, vec!["winter", "fire"]);
        let notice = rep.notice.unwrap_or_else(|| panic!("expected notice"));
        assert_eq!(notice.primary_id, "winter");
        assert_eq!(notice.headline, "Winter window and Fireplace are slow here");
        assert!(notice.can_step_lighter);
        assert_eq!(notice.action_label, "Lighter");
    }

    #[test]
    fn single_and_many_slow_sources_format_exact_copy_and_floor_stage() {
        let one = timing(
            "winter",
            "Winter window",
            52.0,
            true,
            EaseStage::HalfResHalfRate,
        );
        let n1 = slow_look_notice(&[&one]).unwrap_or_else(|| panic!("expected notice"));
        assert_eq!(n1.headline, "Winter window is slow here");
        assert_eq!(
            n1.detail,
            "Drawing at half size and half rate so the wall stays smooth."
        );
        assert!(n1.can_step_lighter);

        let floor = timing("w", "Winter window", 80.0, true, EaseStage::QuarterRate);
        let a = timing("a", "Aura", 40.0, true, EaseStage::Full);
        let b = timing("b", "Rain", 30.0, true, EaseStage::Full);
        let n3 = slow_look_notice(&[&floor, &a, &b]).unwrap_or_else(|| panic!("expected notice"));
        assert_eq!(n3.headline, "Winter window and 2 more are slow here");
        assert!(!n3.can_step_lighter);
    }
}
