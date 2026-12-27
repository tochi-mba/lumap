//! Shared output safety and frame-time guards for made things (Decision D7).
//!
//! Every made or shared thing passes through the same limits before reaching the projector:
//! at most [`MAX_FLASHES_PER_SECOND`] whole-frame flashes per second, a cap on large bright
//! white areas ([`MAX_WHITE_LUMA`] over more than [`LARGE_AREA_SHARE`] of the picture), locked
//! eye patches on followed faces, and a resolution-then-rate step-down when a shader runs slow.
//! A made or shared thing can never lift any of these limits.

use std::collections::VecDeque;

/// Maximum whole-frame flash transitions allowed in any sliding 1-second window.
pub const MAX_FLASHES_PER_SECOND: usize = 3;

/// Default maximum luminance allowed across a large area before white capping acts.
pub const MAX_WHITE_LUMA: f64 = 0.85;

/// Share of pixels above [`MAX_WHITE_LUMA`] that counts as a large bright area.
pub const LARGE_AREA_SHARE: f64 = 0.25;

/// Minimum rising luminance step counted as a flash transition.
pub const MIN_FLASH_STEP: f64 = 0.15;

/// Plain-English mark shown when the flash limiter softens output.
pub const SOFTENED_FLASH_LABEL: &str = "softened: too fast a flash";

/// Plain-English mark shown when the large-area white cap softens output.
pub const SOFTENED_WHITE_LABEL: &str = "softened: bright white area";

/// Required warning text beside the owner-only fast-strobe switch.
pub const STROBE_RISK_WARNING: &str = "Faster flashing can trigger seizures in some people";

/// Default frame-time budget (ms) before the frame-time guard steps down a made thing.
pub const DEFAULT_BUDGET_MS: f64 = 8.0;

/// Consecutive slow frames required before stepping down resolution or rate.
pub const SLOW_FRAME_TRIGGER: u32 = 12;

/// Owner-controlled safety policy for projector output.
///
/// Eye patches on followed faces are permanently locked on and cannot be lifted by any setting
/// or made thing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SafetyPolicy {
    /// Owner switch allowing a venue to lift the large-area white cap. Always false for made
    /// or shared things.
    pub lift_white_cap: bool,
    /// Owner switch permitting flashes faster than 3 Hz on built-in strobes. Off in every new
    /// show and always false for made or shared things.
    pub allow_fast_strobe: bool,
    eye_patches_locked: bool,
}

impl Default for SafetyPolicy {
    fn default() -> Self {
        Self::strict()
    }
}

impl SafetyPolicy {
    /// Strictest policy: 3 Hz flash limit, white cap active, eye patches locked on.
    #[must_use]
    pub const fn strict() -> Self {
        Self {
            lift_white_cap: false,
            allow_fast_strobe: false,
            eye_patches_locked: true,
        }
    }

    /// Policy enforced on any made or shared thing regardless of owner venue switches.
    #[must_use]
    pub const fn effective_for_made_thing(&self) -> Self {
        let _ = self;
        Self::strict()
    }

    /// Whether eye patches remain enforced on followed faces (always `true`).
    #[must_use]
    pub const fn eye_patches_on(&self) -> bool {
        self.eye_patches_locked
    }
}

/// Output of one [`FlashLimiter::limit_brightness`] step.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FlashReading {
    /// Luminance allowed through (`0.0..=1.0`).
    pub luma: f64,
    /// True when the limiter held back a flash faster than 3 Hz.
    pub softened: bool,
    /// Plain-English UI mark when `softened` is `true`.
    pub label: Option<&'static str>,
}

/// Sliding-window 3 Hz whole-frame luminance flash limiter.
#[derive(Debug, Clone, Default)]
pub struct FlashLimiter {
    rising_times: VecDeque<f64>,
    prev_luma: Option<f64>,
    last_time: Option<f64>,
    high: bool,
}

impl FlashLimiter {
    /// Creates an empty limiter.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Clears transition history (for show restart or seek).
    pub fn reset(&mut self) {
        self.rising_times.clear();
        self.prev_luma = None;
        self.last_time = None;
        self.high = false;
    }

    /// Evaluates one frame's mean luminance at `time_s` and holds back excess rising flashes.
    pub fn limit_brightness(&mut self, time_s: f64, requested_luma: f64) -> FlashReading {
        let t = if time_s.is_finite() {
            time_s.max(0.0)
        } else {
            0.0
        };
        let req = if requested_luma.is_finite() {
            requested_luma.clamp(0.0, 1.0)
        } else {
            0.0
        };
        if self.last_time.is_some_and(|prev_t| t < prev_t) {
            self.reset();
        }
        self.last_time = Some(t);
        while self
            .rising_times
            .front()
            .is_some_and(|&old| t - old >= 1.0 - 1e-9)
        {
            self.rising_times.pop_front();
        }
        if self.prev_luma.is_none() {
            if req >= MIN_FLASH_STEP {
                self.rising_times.push_back(t);
                self.high = true;
            }
            self.prev_luma = Some(req);
            return FlashReading {
                luma: req,
                softened: false,
                label: None,
            };
        }
        let prev = self.prev_luma.unwrap_or(0.0);
        let rising = !self.high && req - prev >= MIN_FLASH_STEP;
        if rising && self.rising_times.len() >= MAX_FLASHES_PER_SECOND {
            return FlashReading {
                luma: prev,
                softened: true,
                label: Some(SOFTENED_FLASH_LABEL),
            };
        }
        if rising {
            self.rising_times.push_back(t);
            self.high = true;
        } else if self.high && prev - req >= MIN_FLASH_STEP {
            self.high = false;
        }
        self.prev_luma = Some(req);
        FlashReading {
            luma: req,
            softened: false,
            label: None,
        }
    }
}

/// Result of checking a frame against the large-area white cap.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WhiteCapResult {
    /// Multiplier to apply to frame brightness (`0.0..=1.0`).
    pub scale: f64,
    /// True when the cap softened the frame.
    pub softened: bool,
    /// Plain-English UI mark when `softened` is `true`.
    pub label: Option<&'static str>,
}

/// Computes the scale needed to keep large bright areas within [`MAX_WHITE_LUMA`].
#[must_use]
pub fn check_white_cap(luma_pixels: &[f64], policy: &SafetyPolicy) -> WhiteCapResult {
    if policy.lift_white_cap || luma_pixels.is_empty() {
        return WhiteCapResult {
            scale: 1.0,
            softened: false,
            label: None,
        };
    }
    let mut bright = 0usize;
    let mut peak = 0.0_f64;
    for &raw in luma_pixels {
        let v = if raw.is_finite() {
            raw.clamp(0.0, 1.0)
        } else {
            0.0
        };
        if v > MAX_WHITE_LUMA {
            bright += 1;
            peak = peak.max(v);
        }
    }
    let share = bright as f64 / luma_pixels.len() as f64;
    if share > LARGE_AREA_SHARE && peak > MAX_WHITE_LUMA {
        WhiteCapResult {
            scale: (MAX_WHITE_LUMA / peak).clamp(0.0, 1.0),
            softened: true,
            label: Some(SOFTENED_WHITE_LABEL),
        }
    } else {
        WhiteCapResult {
            scale: 1.0,
            softened: false,
            label: None,
        }
    }
}

/// Resolution-then-rate step-down stage for slow made things.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepLevel {
    /// Full resolution and full frame rate.
    Full,
    /// Half resolution, full frame rate.
    HalfRes,
    /// Half resolution and half frame rate.
    HalfResHalfRate,
}

impl StepLevel {
    /// Plain-English notice explaining why the made thing was stepped down, if any.
    #[must_use]
    pub const fn notice(self) -> Option<&'static str> {
        match self {
            Self::Full => None,
            Self::HalfRes => Some("This made thing was slow, so lumap halved its resolution."),
            Self::HalfResHalfRate => {
                Some("This made thing is still slow, so lumap halved its resolution and rate.")
            }
        }
    }

    /// Resolution scale factor (`1.0` or `0.5`).
    #[must_use]
    pub const fn resolution_scale(self) -> f64 {
        match self {
            Self::Full => 1.0,
            Self::HalfRes | Self::HalfResHalfRate => 0.5,
        }
    }

    /// Rate divisor (`1` or `2`).
    #[must_use]
    pub const fn rate_divisor(self) -> u32 {
        match self {
            Self::Full | Self::HalfRes => 1,
            Self::HalfResHalfRate => 2,
        }
    }
}

/// Tracks frame time of a made thing and steps down resolution, then rate, instead of stalling.
#[derive(Debug, Clone)]
pub struct FrameRateGuard {
    budget_ms: f64,
    slow_streak: u32,
    level: StepLevel,
}

impl Default for FrameRateGuard {
    fn default() -> Self {
        Self::new(DEFAULT_BUDGET_MS)
    }
}

impl FrameRateGuard {
    /// Creates a guard targeting `budget_ms` per frame.
    #[must_use]
    pub fn new(budget_ms: f64) -> Self {
        let budget = if budget_ms.is_finite() && budget_ms > 0.0 {
            budget_ms
        } else {
            DEFAULT_BUDGET_MS
        };
        Self {
            budget_ms: budget,
            slow_streak: 0,
            level: StepLevel::Full,
        }
    }

    /// Current step-down level.
    #[must_use]
    pub const fn level(&self) -> StepLevel {
        self.level
    }

    /// Resets the guard back to full resolution and rate.
    pub fn reset(&mut self) {
        self.slow_streak = 0;
        self.level = StepLevel::Full;
    }

    /// Records one measured draw duration (ms) and returns the active [`StepLevel`].
    pub fn record(&mut self, frame_ms: f64) -> StepLevel {
        if frame_ms.is_finite() && frame_ms > self.budget_ms {
            self.slow_streak = self.slow_streak.saturating_add(1);
            if self.slow_streak >= SLOW_FRAME_TRIGGER {
                self.slow_streak = 0;
                self.level = match self.level {
                    StepLevel::Full => StepLevel::HalfRes,
                    StepLevel::HalfRes | StepLevel::HalfResHalfRate => StepLevel::HalfResHalfRate,
                };
            }
        } else {
            self.slow_streak = 0;
        }
        self.level
    }
}

#[cfg(test)]
#[path = "safety_tests.rs"]
mod tests;
