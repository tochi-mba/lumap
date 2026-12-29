//! Shared output safety and frame-time guards for made things (Decision D7).
//!
//! Every made or shared thing passes through the same limits before reaching the projector:
//! at most [`MAX_FLASHES_PER_SECOND`] whole-frame flashes per second, a cap on large bright
//! white areas ([`MAX_WHITE_LUMA`] over more than [`LARGE_AREA_SHARE`] of the picture), locked
//! eye patches on followed faces, and a resolution-then-rate step-down when a shader runs slow.
//! A made or shared thing can never lift any of these limits.

use crate::slow_looks::{ease_dimensions, fastest_output_hz, frame_budget_ms, EaseStage};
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

/// Plain-English "Why?" explanation paired with [`SOFTENED_FLASH_LABEL`].
pub const SOFTENED_FLASH_WHY: &str = "More than 3 flashes a second can trigger seizures in some people, so lumap holds rapid whole-frame brightness swings back.";

/// Plain-English mark shown when the large-area white cap softens output.
pub const SOFTENED_WHITE_LABEL: &str = "softened: bright white area";

/// Plain-English "Why?" explanation paired with [`SOFTENED_WHITE_LABEL`].
pub const SOFTENED_WHITE_WHY: &str = "Large bright white areas can glare harshly in a dark room, so lumap scales them down. Only the owner can lift this for a bright venue, and made or shared things never can.";

/// Plain-English "Why?" explanation for locked eye patches on followed faces.
pub const SOFTENED_EYE_PATCH_WHY: &str = "Eye patches stay on every followed face to keep projector light out of people's eyes. Neither the owner nor a made thing can turn them off.";

/// Plain-English "Why?" explanation when blackout holds output dark.
pub const SOFTENED_BLACKOUT_WHY: &str = "Blackout is on, so the output stays completely dark regardless of any look, strobe, or made thing.";

/// Required warning text beside the owner-only fast-strobe switch.
pub const STROBE_RISK_WARNING: &str = "Faster flashing can trigger seizures in some people";

/// Default frame-time budget (ms) before the frame-time guard steps down a made thing.
pub const DEFAULT_BUDGET_MS: f64 = 8.0;

/// Consecutive slow frames required before stepping down resolution or rate.
pub const SLOW_FRAME_TRIGGER: u32 = 12;

/// Where a frame reaching the output safety stage came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputOrigin {
    /// Built-in lumap looks, films, games, or the built-in strobe.
    BuiltIn,
    /// Anything made by a user, the Co-Pilot, a shader, or installed from someone else.
    MadeOrShared,
}

/// Plain-English softening badge paired with its "Why?" explanation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SoftenedMark {
    /// Short badge text shown beside the preview or control.
    pub label: &'static str,
    /// Plain explanation revealed by clicking "Why?".
    pub why: &'static str,
}

/// Normalised oval eye-patch region that must stay dark on any followed face.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EyePatchZone {
    /// Horizontal centre (`0.0..=1.0`).
    pub cx: f64,
    /// Vertical centre (`0.0..=1.0`).
    pub cy: f64,
    /// Horizontal radius (`0.0..=1.0`).
    pub rx: f64,
    /// Vertical radius (`0.0..=1.0`).
    pub ry: f64,
}

impl EyePatchZone {
    /// Returns `true` when normalised point `(x, y)` lies inside this locked eye patch.
    #[must_use]
    pub fn contains(&self, x: f64, y: f64) -> bool {
        if !x.is_finite()
            || !y.is_finite()
            || !self.cx.is_finite()
            || !self.cy.is_finite()
            || !self.rx.is_finite()
            || !self.ry.is_finite()
            || self.rx <= 0.0
            || self.ry <= 0.0
        {
            return false;
        }
        let dx = (x - self.cx) / self.rx;
        let dy = (y - self.cy) / self.ry;
        dx * dx + dy * dy <= 1.0
    }
}

/// Computes clamped Rec. 709 luminance (`0.0..=1.0`) from normalised linear/sRGB channels.
#[must_use]
pub fn rgb_luma(r: f64, g: f64, b: f64) -> f64 {
    let unit = |v: f64| {
        if v.is_finite() {
            v.clamp(0.0, 1.0)
        } else {
            0.0
        }
    };
    (0.2126 * unit(r) + 0.7152 * unit(g) + 0.0722 * unit(b)).clamp(0.0, 1.0)
}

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

    /// Policy for every newly created show (fast strobe and white-cap lift start off).
    #[must_use]
    pub const fn new_show() -> Self {
        Self::strict()
    }

    /// Policy enforced on any made or shared thing regardless of owner venue switches.
    #[must_use]
    pub const fn effective_for_made_thing(&self) -> Self {
        let _ = self;
        Self::strict()
    }

    /// Policy enforced for `origin`. Made or shared things always get [`Self::strict`]; built-in
    /// outputs keep owner switches with eye patches permanently locked on.
    #[must_use]
    pub const fn effective_for_origin(&self, origin: OutputOrigin) -> Self {
        match origin {
            OutputOrigin::BuiltIn => Self {
                lift_white_cap: self.lift_white_cap,
                allow_fast_strobe: self.allow_fast_strobe,
                eye_patches_locked: true,
            },
            OutputOrigin::MadeOrShared => Self::strict(),
        }
    }

    /// Returns a copy with the owner-only white-cap venue switch updated.
    #[must_use]
    pub const fn with_owner_white_cap(&self, lift: bool) -> Self {
        Self {
            lift_white_cap: lift,
            allow_fast_strobe: self.allow_fast_strobe,
            eye_patches_locked: true,
        }
    }

    /// Returns a copy with the owner-only fast-strobe switch updated.
    #[must_use]
    pub const fn with_owner_fast_strobe(&self, allow: bool) -> Self {
        Self {
            lift_white_cap: self.lift_white_cap,
            allow_fast_strobe: allow,
            eye_patches_locked: true,
        }
    }

    /// Warning text that must be shown whenever fast strobe (> 3 Hz) is switched on.
    #[must_use]
    pub const fn strobe_warning(&self) -> Option<&'static str> {
        if self.allow_fast_strobe {
            Some(STROBE_RISK_WARNING)
        } else {
            None
        }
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

impl FlashReading {
    /// Plain-English "Why?" explanation when `softened` is `true`.
    #[must_use]
    pub const fn why(self) -> Option<&'static str> {
        if self.softened {
            Some(SOFTENED_FLASH_WHY)
        } else {
            None
        }
    }
}

/// Sliding-window 3 Hz whole-frame luminance flash limiter.
///
/// Tracks local troughs and peaks so multi-frame ramps or high-frame-rate sine/triangle strobes
/// whose per-frame step is smaller than [`MIN_FLASH_STEP`] still cannot bypass the limit.
#[derive(Debug, Clone, Default)]
pub struct FlashLimiter {
    rising_times: VecDeque<f64>,
    prev_luma: Option<f64>,
    last_time: Option<f64>,
    trough_luma: f64,
    peak_luma: f64,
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
        self.trough_luma = 0.0;
        self.peak_luma = 0.0;
        self.high = false;
    }

    /// Drops current brightness state immediately for blackout while keeping recent rising-flash
    /// timestamps so toggling blackout rapidly cannot bypass the 3 Hz flash limit.
    pub fn reset_for_blackout(&mut self, time_s: f64) {
        let t = sanitize_time(time_s);
        if self.last_time.is_some_and(|prev_t| t < prev_t) {
            self.reset();
            return;
        }
        self.last_time = Some(t);
        self.prune_window(t);
        self.prev_luma = Some(0.0);
        self.trough_luma = 0.0;
        self.peak_luma = 0.0;
        self.high = false;
    }

    /// Evaluates one frame's mean luminance at `time_s` under the strict 3 Hz limit.
    pub fn limit_brightness(&mut self, time_s: f64, requested_luma: f64) -> FlashReading {
        self.limit_brightness_with_policy(
            time_s,
            requested_luma,
            &SafetyPolicy::strict(),
            OutputOrigin::MadeOrShared,
        )
    }

    /// Evaluates one frame's mean luminance respecting `policy` for `origin`.
    ///
    /// Fast strobe (> 3 Hz) is only bypassed when `origin` is [`OutputOrigin::BuiltIn`] and the
    /// owner enabled [`SafetyPolicy::allow_fast_strobe`]. Made or shared things are always held.
    pub fn limit_brightness_with_policy(
        &mut self,
        time_s: f64,
        requested_luma: f64,
        policy: &SafetyPolicy,
        origin: OutputOrigin,
    ) -> FlashReading {
        let t = sanitize_time(time_s);
        let req = sanitize_unit(requested_luma);
        if self.last_time.is_some_and(|prev_t| t < prev_t) {
            self.reset();
        }
        self.last_time = Some(t);
        self.prune_window(t);

        let effective = policy.effective_for_origin(origin);
        if effective.allow_fast_strobe {
            self.record_bypass(req);
            return FlashReading {
                luma: req,
                softened: false,
                label: None,
            };
        }

        let Some(prev) = self.prev_luma else {
            if req >= MIN_FLASH_STEP {
                self.rising_times.push_back(t);
                self.high = true;
                self.peak_luma = req;
                self.trough_luma = 0.0;
            } else {
                self.high = false;
                self.trough_luma = req;
                self.peak_luma = req;
            }
            self.prev_luma = Some(req);
            return FlashReading {
                luma: req,
                softened: false,
                label: None,
            };
        };

        if self.high {
            if self.peak_luma - req >= MIN_FLASH_STEP {
                self.high = false;
                self.trough_luma = req;
            } else if req > self.peak_luma {
                self.peak_luma = req;
                if let Some(last) = self.rising_times.back_mut() {
                    *last = t;
                }
            }
            self.prev_luma = Some(req);
            return FlashReading {
                luma: req,
                softened: false,
                label: None,
            };
        }

        if req < self.trough_luma {
            self.trough_luma = req;
        }
        let rising = req - self.trough_luma >= MIN_FLASH_STEP;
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
            self.peak_luma = req;
        }
        self.prev_luma = Some(req);
        FlashReading {
            luma: req,
            softened: false,
            label: None,
        }
    }

    fn prune_window(&mut self, t: f64) {
        while self
            .rising_times
            .front()
            .is_some_and(|&old| t - old >= 1.0 + 1e-9)
        {
            self.rising_times.pop_front();
        }
    }

    fn record_bypass(&mut self, req: f64) {
        self.prev_luma = Some(req);
        self.trough_luma = req;
        self.peak_luma = req;
        self.high = req >= MIN_FLASH_STEP;
    }
}

fn sanitize_time(time_s: f64) -> f64 {
    if time_s.is_finite() {
        time_s.max(0.0)
    } else {
        0.0
    }
}

fn sanitize_unit(value: f64) -> f64 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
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

impl WhiteCapResult {
    /// Plain-English "Why?" explanation when `softened` is `true`.
    #[must_use]
    pub const fn why(self) -> Option<&'static str> {
        if self.softened {
            Some(SOFTENED_WHITE_WHY)
        } else {
            None
        }
    }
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
        let v = sanitize_unit(raw);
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

    /// Corresponding [`EaseStage`] from the shared `slow_looks` step-down ladder.
    #[must_use]
    pub const fn ease_stage(self) -> EaseStage {
        match self {
            Self::Full => EaseStage::Full,
            Self::HalfRes | Self::HalfResHalfRate => EaseStage::HalfResHalfRate,
        }
    }

    /// Scales `(width, height)` via [`crate::slow_looks::ease_dimensions`] for this stage.
    #[must_use]
    pub fn eased_dimensions(self, width: u32, height: u32) -> (u32, u32) {
        ease_dimensions(width, height, self.ease_stage())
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

    /// Creates a guard using the fastest active output's budget from [`crate::slow_looks`].
    #[must_use]
    pub fn from_output_hz(outputs_hz: &[f32]) -> Self {
        Self::new(frame_budget_ms(fastest_output_hz(outputs_hz)))
    }

    /// Frame budget in milliseconds used by this guard.
    #[must_use]
    pub const fn budget_ms(&self) -> f64 {
        self.budget_ms
    }

    /// Current step-down level.
    #[must_use]
    pub const fn level(&self) -> StepLevel {
        self.level
    }

    /// Target `(width, height)` after applying the active step-down stage.
    #[must_use]
    pub fn eased_dimensions(&self, width: u32, height: u32) -> (u32, u32) {
        self.level.eased_dimensions(width, height)
    }

    /// Returns `true` when `frame_index` should draw a fresh frame at the current rate divisor.
    #[must_use]
    pub const fn should_render(&self, frame_index: u64) -> bool {
        frame_index.is_multiple_of(self.level.rate_divisor() as u64)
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

/// Result of passing one frame through the unified output safety stage.
#[derive(Debug, Clone, PartialEq)]
pub struct OutputFrameReport {
    /// Combined brightness multiplier (`0.0..=1.0`) to apply to frame RGB.
    pub brightness_scale: f64,
    /// True when blackout forced the output completely dark on this frame.
    pub blacked_out: bool,
    /// Result of the 3 Hz whole-frame flash limiter.
    pub flash: FlashReading,
    /// Result of the large-area white cap.
    pub white_cap: WhiteCapResult,
    /// Active step-down stage from the frame-time guard.
    pub step_level: StepLevel,
    /// Eye patches remain permanently locked on (`true`).
    pub eye_patches_on: bool,
    /// Plain-English softening badges active on this frame, each with its "Why?" text.
    pub marks: Vec<SoftenedMark>,
}

/// Stateful unified output safety guard shared by built-in output and made/shared things (D7).
#[derive(Debug, Clone)]
pub struct OutputSafetyState {
    policy: SafetyPolicy,
    flash_limiter: FlashLimiter,
    frame_guard: FrameRateGuard,
}

impl Default for OutputSafetyState {
    fn default() -> Self {
        Self::new(SafetyPolicy::new_show(), DEFAULT_BUDGET_MS)
    }
}

impl OutputSafetyState {
    /// Creates a new output safety state targeting `budget_ms` per frame.
    #[must_use]
    pub fn new(policy: SafetyPolicy, budget_ms: f64) -> Self {
        Self {
            policy: policy.effective_for_origin(OutputOrigin::BuiltIn),
            flash_limiter: FlashLimiter::new(),
            frame_guard: FrameRateGuard::new(budget_ms),
        }
    }

    /// Returns the owner-configured safety policy (eye patches always locked on).
    #[must_use]
    pub const fn policy(&self) -> SafetyPolicy {
        self.policy
    }

    /// Updates the owner policy while keeping eye patches permanently locked on.
    pub fn set_owner_policy(&mut self, policy: SafetyPolicy) {
        self.policy = policy.effective_for_origin(OutputOrigin::BuiltIn);
    }

    /// Returns the active frame-time guard.
    #[must_use]
    pub const fn frame_guard(&self) -> &FrameRateGuard {
        &self.frame_guard
    }

    /// Clears flash history and resets frame-time step-down (for show restart).
    pub fn reset(&mut self) {
        self.flash_limiter.reset();
        self.frame_guard.reset();
    }

    /// Evaluates blackout obey, large-area white cap, 3 Hz flash limit, eye-patch lock, and
    /// frame-time step-down for one frame in deterministic order.
    pub fn evaluate_frame(
        &mut self,
        time_s: f64,
        luma_pixels: &[f64],
        frame_ms: f64,
        blackout: bool,
        origin: OutputOrigin,
    ) -> OutputFrameReport {
        let step_level = self.frame_guard.record(frame_ms);
        if blackout {
            self.flash_limiter.reset_for_blackout(time_s);
            return OutputFrameReport {
                brightness_scale: 0.0,
                blacked_out: true,
                flash: FlashReading {
                    luma: 0.0,
                    softened: false,
                    label: None,
                },
                white_cap: WhiteCapResult {
                    scale: 1.0,
                    softened: false,
                    label: None,
                },
                step_level,
                eye_patches_on: true,
                marks: Vec::new(),
            };
        }

        let effective = self.policy.effective_for_origin(origin);
        let white_cap = check_white_cap(luma_pixels, &effective);
        let mean_luma = if luma_pixels.is_empty() {
            0.0
        } else {
            luma_pixels.iter().copied().map(sanitize_unit).sum::<f64>() / luma_pixels.len() as f64
        };
        let capped_mean = (mean_luma * white_cap.scale).clamp(0.0, 1.0);
        let flash = self.flash_limiter.limit_brightness_with_policy(
            time_s,
            capped_mean,
            &self.policy,
            origin,
        );
        let flash_scale = if flash.softened && capped_mean > 1e-9 {
            (flash.luma / capped_mean).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let mut marks = Vec::new();
        if let Some(label) = flash.label {
            marks.push(SoftenedMark {
                label,
                why: SOFTENED_FLASH_WHY,
            });
        }
        if let Some(label) = white_cap.label {
            marks.push(SoftenedMark {
                label,
                why: SOFTENED_WHITE_WHY,
            });
        }

        OutputFrameReport {
            brightness_scale: (white_cap.scale * flash_scale).clamp(0.0, 1.0),
            blacked_out: false,
            flash,
            white_cap,
            step_level,
            eye_patches_on: effective.eye_patches_on(),
            marks,
        }
    }
}

#[cfg(test)]
#[path = "safety_tests.rs"]
mod tests;
