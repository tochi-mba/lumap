//! Frame pacing durations (matching the fastest active output's refresh rate) and the shared
//! [`StepDown`] ladder used when a slow look or source cannot keep up.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

/// How long a frame of a moving wall lasts: a little under the 16.7 ms of a 60 Hz display, whose
/// own refresh then sets the pace.
pub const FRAME: Duration = Duration::from_millis(16);
/// How long one lasts while lumap is asked to save power.
pub const FRAME_ECO: Duration = Duration::from_millis(33);

/// How long a frame lasts for a display running at `max_hz`, or [`FRAME_ECO`] when saving power.
///
/// Targets slightly below the refresh period (`1_000_000 / hz - 500` us, clamped to `30..=240`
/// Hz) so the fastest active output's refresh sets the pace rather than lumap's timer. Falls back
/// to [`FRAME`] (16 ms) when `max_hz` is unknown or non-finite.
#[must_use]
pub fn frame_for_hz(max_hz: Option<f32>, eco: bool) -> Duration {
    if eco {
        return FRAME_ECO;
    }
    let Some(hz) = max_hz.filter(|hz| hz.is_finite() && *hz > 0.0) else {
        return FRAME;
    };
    let clamped = hz.clamp(30.0, 240.0);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let period_us = (1_000_000.0 / f64::from(clamped)).round() as u64;
    Duration::from_micros(period_us.saturating_sub(500).max(1_000))
}

/// How long to wait before the next frame, when frames are to start `frame` apart and this one
/// began at `started`: what its own work has left of that time. Waiting the whole of it after
/// the work would make every frame as long as both together, and no wall would ever reach the
/// rate its display has.
///
/// Never nothing, also when the work took longer: a frame asked for at once is one egui draws
/// twice.
#[must_use]
pub fn next_frame_in(started: Instant, now: Instant, frame: Duration) -> Duration {
    frame
        .saturating_sub(now.saturating_duration_since(started))
        .max(Duration::from_millis(1))
}

/// Shared step-down ladder for slow looks and sources.
///
/// When a heavy source misses deadlines, stepping it down from [`Self::Full`] to
/// [`Self::HalfRate`] or [`Self::QuarterRate`] keeps films, cameras, and the rest of the wall
/// responsive without silent stuttering.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum StepDown {
    /// Update on every frame.
    #[default]
    Full,
    /// Update on every second frame.
    HalfRate,
    /// Update on every fourth frame.
    QuarterRate,
}

impl StepDown {
    /// Every step-down level, from fastest to lightest.
    pub const ALL: [Self; 3] = [Self::Full, Self::HalfRate, Self::QuarterRate];

    /// How many display frames pass between updates (`1`, `2`, or `4`).
    #[must_use]
    pub const fn divisor(self) -> u32 {
        match self {
            Self::Full => 1,
            Self::HalfRate => 2,
            Self::QuarterRate => 4,
        }
    }

    /// Fraction of the full update rate (`1.0`, `0.5`, or `0.25`).
    #[must_use]
    pub const fn rate_scale(self) -> f32 {
        match self {
            Self::Full => 1.0,
            Self::HalfRate => 0.5,
            Self::QuarterRate => 0.25,
        }
    }

    /// One notch lighter (`Full -> HalfRate -> QuarterRate`).
    #[must_use]
    pub const fn lighter(self) -> Self {
        match self {
            Self::Full => Self::HalfRate,
            Self::HalfRate | Self::QuarterRate => Self::QuarterRate,
        }
    }

    /// One notch faster (`QuarterRate -> HalfRate -> Full`).
    #[must_use]
    pub const fn recover(self) -> Self {
        match self {
            Self::Full | Self::HalfRate => Self::Full,
            Self::QuarterRate => Self::HalfRate,
        }
    }

    /// Plain-English name for status messages and hover hints.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Full => "full rate",
            Self::HalfRate => "half rate",
            Self::QuarterRate => "quarter rate",
        }
    }

    /// True when `frame_index` should draw a fresh update at this level.
    #[must_use]
    pub const fn should_render(self, frame_index: u64) -> bool {
        frame_index.is_multiple_of(self.divisor() as u64)
    }
}

/// Per-source [`StepDown`] tracker with hysteresis for automatic easing and manual **Lighter**
/// presses.
#[derive(Debug, Clone, Default)]
pub struct StepDownBook {
    levels: BTreeMap<String, StepDown>,
    late_streak: BTreeMap<String, u32>,
    ok_streak: BTreeMap<String, u32>,
}

impl StepDownBook {
    /// Current step-down level for `id` (`StepDown::Full` when untouched).
    #[must_use]
    pub fn level(&self, id: &str) -> StepDown {
        self.levels.get(id).copied().unwrap_or(StepDown::Full)
    }

    /// Manually steps `id` one notch lighter (used by the **Lighter** button).
    pub fn step_lighter(&mut self, id: &str) -> StepDown {
        let next = self.level(id).lighter();
        if next == StepDown::Full {
            self.levels.remove(id);
        } else {
            self.levels.insert(id.to_string(), next);
        }
        self.late_streak.remove(id);
        self.ok_streak.remove(id);
        next
    }

    /// Resets `id` back to [`StepDown::Full`].
    pub fn reset(&mut self, id: &str) {
        self.levels.remove(id);
        self.late_streak.remove(id);
        self.ok_streak.remove(id);
    }

    /// Records one observation of `active_ids` and `late_ids` (from `SourceSet::late_sources()`).
    ///
    /// Steps a source lighter after `step_after` consecutive late observations and recovers one
    /// notch after `recover_after` consecutive on-time observations. Returns any `(id, new_level)`
    /// transitions that occurred, and prunes ids no longer in `active_ids`.
    pub fn observe_late(
        &mut self,
        active_ids: &[String],
        late_ids: &[String],
        step_after: u32,
        recover_after: u32,
    ) -> Vec<(String, StepDown)> {
        self.levels.retain(|id, _| active_ids.contains(id));
        self.late_streak.retain(|id, _| active_ids.contains(id));
        self.ok_streak.retain(|id, _| active_ids.contains(id));

        let step_need = step_after.max(1);
        let ok_need = recover_after.max(1);
        let mut changed = Vec::new();
        for id in active_ids {
            let is_late = late_ids.iter().any(|late| late == id);
            let cur = self.level(id);
            if is_late {
                self.ok_streak.remove(id);
                let streak = self.late_streak.entry(id.clone()).or_insert(0);
                *streak = streak.saturating_add(1);
                if *streak >= step_need {
                    *streak = 0;
                    let next = cur.lighter();
                    if next != cur {
                        self.levels.insert(id.clone(), next);
                        changed.push((id.clone(), next));
                    }
                }
            } else {
                self.late_streak.remove(id);
                if cur != StepDown::Full {
                    let streak = self.ok_streak.entry(id.clone()).or_insert(0);
                    *streak = streak.saturating_add(1);
                    if *streak >= ok_need {
                        *streak = 0;
                        let next = cur.recover();
                        if next == StepDown::Full {
                            self.levels.remove(id);
                        } else {
                            self.levels.insert(id.clone(), next);
                        }
                        changed.push((id.clone(), next));
                    }
                }
            }
        }
        changed
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;

    #[test]
    fn the_next_frame_is_counted_from_the_start_of_this_one() {
        let started = Instant::now();
        let after =
            |work: u64| next_frame_in(started, started + Duration::from_millis(work), FRAME);
        assert_eq!(after(0), FRAME);
        assert_eq!(after(10), Duration::from_millis(6));
        assert_eq!(after(16), Duration::from_millis(1));
        assert_eq!(after(40), Duration::from_millis(1));
        assert_eq!(
            next_frame_in(started + Duration::from_millis(5), started, FRAME_ECO),
            FRAME_ECO
        );
    }

    #[test]
    fn frame_for_hz_matches_display_rate_and_eco() {
        assert_eq!(frame_for_hz(None, false), FRAME);
        assert_eq!(frame_for_hz(Some(0.0), false), FRAME);
        assert_eq!(frame_for_hz(Some(-60.0), false), FRAME);
        assert_eq!(frame_for_hz(Some(f32::NAN), false), FRAME);
        assert_eq!(frame_for_hz(Some(f32::INFINITY), false), FRAME);
        assert_eq!(
            frame_for_hz(Some(60.0), false),
            Duration::from_micros(16_167)
        );
        assert_eq!(
            frame_for_hz(Some(120.0), false),
            Duration::from_micros(7_833)
        );
        assert_eq!(
            frame_for_hz(Some(144.0), false),
            Duration::from_micros(6_444)
        );
        assert_eq!(
            frame_for_hz(Some(240.0), false),
            Duration::from_micros(3_667)
        );
        assert_eq!(
            frame_for_hz(Some(480.0), false),
            Duration::from_micros(3_667)
        );
        assert_eq!(
            frame_for_hz(Some(10.0), false),
            Duration::from_micros(32_833)
        );
        assert_eq!(frame_for_hz(None, true), FRAME_ECO);
        assert_eq!(frame_for_hz(Some(120.0), true), FRAME_ECO);
        assert_eq!(frame_for_hz(Some(144.0), true), FRAME_ECO);
    }

    #[test]
    fn step_down_ladder_divisors_scales_and_cadence() {
        assert_eq!(StepDown::Full.divisor(), 1);
        assert_eq!(StepDown::HalfRate.divisor(), 2);
        assert_eq!(StepDown::QuarterRate.divisor(), 4);
        assert_eq!(StepDown::Full.rate_scale(), 1.0);
        assert_eq!(StepDown::HalfRate.rate_scale(), 0.5);
        assert_eq!(StepDown::QuarterRate.rate_scale(), 0.25);

        assert_eq!(StepDown::Full.lighter(), StepDown::HalfRate);
        assert_eq!(StepDown::HalfRate.lighter(), StepDown::QuarterRate);
        assert_eq!(StepDown::QuarterRate.lighter(), StepDown::QuarterRate);
        assert_eq!(StepDown::QuarterRate.recover(), StepDown::HalfRate);
        assert_eq!(StepDown::HalfRate.recover(), StepDown::Full);
        assert_eq!(StepDown::Full.recover(), StepDown::Full);

        assert!((0..8).all(|f| StepDown::Full.should_render(f)));
        assert_eq!(
            (0..8)
                .filter(|&f| StepDown::HalfRate.should_render(f))
                .collect::<Vec<_>>(),
            vec![0, 2, 4, 6]
        );
        assert_eq!(
            (0..8)
                .filter(|&f| StepDown::QuarterRate.should_render(f))
                .collect::<Vec<_>>(),
            vec![0, 4]
        );
        assert_eq!(StepDown::ALL.len(), 3);
        for level in StepDown::ALL {
            assert!(!level.label().is_empty());
        }
    }

    #[test]
    fn step_down_book_eases_late_sources_recovers_and_prunes_removed() {
        let mut book = StepDownBook::default();
        let active = vec!["winter".to_string(), "film".to_string()];
        let late = vec!["winter".to_string()];

        assert_eq!(book.level("winter"), StepDown::Full);
        assert!(book.observe_late(&active, &late, 2, 2).is_empty());
        assert_eq!(
            book.observe_late(&active, &late, 2, 2),
            vec![("winter".into(), StepDown::HalfRate)]
        );
        assert_eq!(book.level("winter"), StepDown::HalfRate);
        assert_eq!(book.level("film"), StepDown::Full);

        // Manual Lighter press steps straight to QuarterRate.
        assert_eq!(book.step_lighter("winter"), StepDown::QuarterRate);
        assert_eq!(book.level("winter"), StepDown::QuarterRate);

        // Sustained on-time frames step back up one notch at a time.
        assert!(book.observe_late(&active, &[], 2, 2).is_empty());
        assert_eq!(
            book.observe_late(&active, &[], 2, 2),
            vec![("winter".into(), StepDown::HalfRate)]
        );
        assert!(book.observe_late(&active, &[], 2, 2).is_empty());
        assert_eq!(
            book.observe_late(&active, &[], 2, 2),
            vec![("winter".into(), StepDown::Full)]
        );

        // Removed sources are pruned.
        assert_eq!(book.step_lighter("winter"), StepDown::HalfRate);
        assert!(book.observe_late(&["film".into()], &[], 2, 2).is_empty());
        assert_eq!(book.level("winter"), StepDown::Full);
    }
}
