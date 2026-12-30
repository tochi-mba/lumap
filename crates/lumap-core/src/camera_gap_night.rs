//! Pure-Rust safety rules ensuring a camera outage never pretends the room is still or empty.
//!
//! Four faults happen when a camera stops sending pictures briefly or reconnects:
//! 1. Night-mode auto-sleep counts gap time as stillness and can put an occupied room to sleep.
//!    [`StillnessHoldTimer`] pauses the stillness timer while pictures are missing or settling
//!    and resumes from the exact accumulated duration once the camera is back.
//! 2. The Presence card says `"Presence: Manual only"` during a short gap instead of telling the
//!    person it is waiting for the camera. [`presence_card_copy`] returns the right words for
//!    no camera, a short gap, and a gap lasting a minute or more.
//! 3. Coming back after more than [`CAMERA_GONE_SECS`] into an empty dark room drops brightness
//!    from lit to dark in one frame. [`ReturnFade`] forces a smooth multi-frame ramp over the
//!    normal fade time.
//! 4. Zone-only set-ups (presence off) react to the very first frame after a reconnect.
//!    [`ZoneGapGuard`] holds zone triggers through the gap and for [`ZONE_SETTLE_SECS`] after
//!    pictures return.

/// Seconds without a picture after which the scene is treated as run by hand until return.
pub const CAMERA_GONE_SECS: f64 = 30.0;

/// Seconds the first frames back after a gap only settle and trigger nothing.
pub const ZONE_SETTLE_SECS: f64 = 3.0;

/// Seconds of missing camera pictures after which the Presence card adds cable/Wi-Fi guidance.
pub const CHECK_CABLE_AFTER_SECS: f64 = 60.0;

/// Maximum per-step elapsed time consumed by [`ReturnFade::step`] so a reconnect never jumps
/// straight from lit to dark in a single tick.
pub const MAX_RETURN_STEP_DT_SECS: f64 = 0.25;

/// Smallest allowed return fade duration in seconds.
pub const MIN_RETURN_FADE_SECS: f64 = 0.05;

/// Presence card wording when there is genuinely no camera configured or available.
pub const MANUAL_ONLY_LABEL: &str = "Presence: Manual only";

/// Presence card wording during a camera gap under one minute.
pub const WAITING_FOR_CAMERA_WORDS: &str =
    "Waiting for the camera to come back. The room stays as it is.";

/// Additional Presence card guidance once a camera gap has lasted at least one minute.
pub const STILL_NO_PICTURE_WORDS: &str = "Still no picture. Check the camera's cable or Wi-Fi.";

/// State of the camera picture stream as seen by presence, night mode, and camera zones.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CameraFeedState {
    /// No camera has ever produced a picture for this session (truly manual room).
    NoCamera,
    /// Pictures are arriving normally and have finished settling.
    Live,
    /// Pictures stopped arriving after at least one picture had been received.
    Gap {
        /// Seconds elapsed since pictures stopped.
        elapsed_secs: f64,
    },
    /// Pictures returned after a gap and are settling before being trusted.
    Settling {
        /// Seconds remaining before frames may be acted upon.
        remaining_secs: f64,
    },
}

impl CameraFeedState {
    /// True when the camera is either missing pictures or settling after reconnect.
    #[must_use]
    pub const fn is_held(self) -> bool {
        matches!(self, Self::Gap { .. } | Self::Settling { .. })
    }

    /// True when pictures have been away long enough to run the room by hand.
    #[must_use]
    pub fn is_gone(self) -> bool {
        matches!(self, Self::Gap { elapsed_secs } if elapsed_secs.is_finite() && elapsed_secs >= CAMERA_GONE_SECS)
    }
}

/// Copy and control flags for the Presence card given the current [`CameraFeedState`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresenceCardGapCopy {
    /// Primary sentence shown on the Presence card.
    pub primary: &'static str,
    /// Optional follow-up guidance shown after a minute without a picture.
    pub follow_up: Option<&'static str>,
    /// True when the card should show a button jumping to the **Camera** card in Rig.
    pub show_camera_button: bool,
    /// Expert pill tooltip giving how long the gap has lasted, when in a gap.
    pub hover_tooltip: Option<String>,
}

/// Formats a gap duration in compact plain English for the pill hover tooltip.
#[must_use]
pub fn format_gap_duration(elapsed_secs: f64) -> String {
    let clamped = if elapsed_secs.is_finite() {
        elapsed_secs.max(0.0)
    } else {
        0.0
    };
    let total = clamped.floor() as u64;
    if total < 60 {
        return format!("{total} s");
    }
    let hours = total / 3600;
    let mins = (total % 3600) / 60;
    let secs = total % 60;
    if hours > 0 {
        if mins == 0 {
            format!("{hours} h")
        } else {
            format!("{hours} h {mins} min")
        }
    } else if secs == 0 {
        format!("{mins} min")
    } else {
        format!("{mins} min {secs} s")
    }
}

/// Returns the Presence card words and tooltip for `state`.
///
/// `"Presence: Manual only"` is kept strictly for [`CameraFeedState::NoCamera`]. During any
/// gap or settle window the card reassures the person that the room stays as it is, and after
/// [`CHECK_CABLE_AFTER_SECS`] it adds cable/Wi-Fi guidance plus a button to the Camera card.
#[must_use]
pub fn presence_card_copy(state: CameraFeedState) -> PresenceCardGapCopy {
    match state {
        CameraFeedState::NoCamera => PresenceCardGapCopy {
            primary: MANUAL_ONLY_LABEL,
            follow_up: None,
            show_camera_button: false,
            hover_tooltip: None,
        },
        CameraFeedState::Live => PresenceCardGapCopy {
            primary: "",
            follow_up: None,
            show_camera_button: false,
            hover_tooltip: None,
        },
        CameraFeedState::Gap { elapsed_secs } => {
            let safe = if elapsed_secs.is_finite() {
                elapsed_secs.max(0.0)
            } else {
                0.0
            };
            let long_gap = safe >= CHECK_CABLE_AFTER_SECS;
            PresenceCardGapCopy {
                primary: WAITING_FOR_CAMERA_WORDS,
                follow_up: long_gap.then_some(STILL_NO_PICTURE_WORDS),
                show_camera_button: long_gap,
                hover_tooltip: Some(format!("Camera gap: {}", format_gap_duration(safe))),
            }
        }
        CameraFeedState::Settling { remaining_secs } => {
            let safe = if remaining_secs.is_finite() {
                remaining_secs.max(0.0)
            } else {
                0.0
            };
            PresenceCardGapCopy {
                primary: WAITING_FOR_CAMERA_WORDS,
                follow_up: None,
                show_camera_button: false,
                hover_tooltip: Some(format!(
                    "Camera reconnecting: settling ({} left)",
                    format_gap_duration(safe.ceil())
                )),
            }
        }
    }
}

/// Inputs for one step of [`StillnessHoldTimer`].
#[derive(Debug, Clone, Copy, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "These flags describe independent conditions."
)]
pub struct StillnessInput {
    /// Current monotonic clock time in seconds.
    pub now_secs: f64,
    /// Seconds of real observed stillness required to enter sleep (`0` disables auto-sleep).
    pub sleep_after_secs: f64,
    /// True when night schedule or bed-zone rules permit entering sleep.
    pub allow_sleep: bool,
    /// True when the camera currently observes someone moving.
    pub someone_moving: bool,
    /// True while camera pictures are missing or settling after a reconnect.
    pub camera_gap_or_settling: bool,
    /// True when a person interacted with the room or editor this tick.
    pub person_touched: bool,
    /// True when a live or rehearsed show currently owns the wall.
    pub show_has_wall: bool,
}

/// Result of one step of [`StillnessHoldTimer`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StillnessOutcome {
    /// Whether the room is asleep after this step.
    pub asleep: bool,
    /// True when this step held stillness frozen because of a camera gap or settle window.
    pub holding_for_gap: bool,
    /// Accumulated observed stillness seconds (frozen across gaps).
    pub still_secs: f64,
    /// True on the single step where the room transitioned from awake to asleep.
    pub fell_asleep_now: bool,
}

/// Night-mode stillness timer that pauses across camera gaps instead of counting them as empty.
///
/// If someone is in the room and the camera drops out for 20 minutes, the room never goes to
/// sleep. When pictures return and finish settling, counting resumes from where it paused.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct StillnessHoldTimer {
    last_tick: Option<f64>,
    accumulated_secs: f64,
    asleep: bool,
}

impl StillnessHoldTimer {
    /// Creates an awake timer with zero accumulated stillness.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            last_tick: None,
            accumulated_secs: 0.0,
            asleep: false,
        }
    }

    /// Resets accumulated stillness and wakes the timer.
    pub fn reset(&mut self) {
        self.accumulated_secs = 0.0;
        self.asleep = false;
    }

    /// Seconds of observed stillness accumulated so far.
    #[must_use]
    pub const fn accumulated_secs(&self) -> f64 {
        self.accumulated_secs
    }

    /// True while the timer considers the room asleep.
    #[must_use]
    pub const fn is_asleep(&self) -> bool {
        self.asleep
    }

    /// Advances the stillness timer by one tick.
    pub fn tick(&mut self, input: StillnessInput) -> StillnessOutcome {
        let dt = match (self.last_tick, input.now_secs.is_finite()) {
            (Some(prev), true) if prev.is_finite() && input.now_secs >= prev => {
                input.now_secs - prev
            }
            _ => 0.0,
        };
        if input.now_secs.is_finite() {
            self.last_tick = Some(input.now_secs);
        }

        if input.person_touched || input.show_has_wall {
            self.reset();
            return StillnessOutcome {
                asleep: false,
                holding_for_gap: false,
                still_secs: 0.0,
                fell_asleep_now: false,
            };
        }

        // Freeze stillness progress and sleep state across missing/settling frames.
        // Updating `last_tick` above ensures the first live frame back does not add the gap span.
        if input.camera_gap_or_settling {
            return StillnessOutcome {
                asleep: self.asleep,
                holding_for_gap: true,
                still_secs: self.accumulated_secs,
                fell_asleep_now: false,
            };
        }

        if self.asleep {
            return StillnessOutcome {
                asleep: true,
                holding_for_gap: false,
                still_secs: self.accumulated_secs,
                fell_asleep_now: false,
            };
        }

        let valid_threshold = input.sleep_after_secs.is_finite() && input.sleep_after_secs > 0.0;
        if !input.allow_sleep || input.someone_moving || !valid_threshold {
            self.accumulated_secs = 0.0;
            return StillnessOutcome {
                asleep: false,
                holding_for_gap: false,
                still_secs: 0.0,
                fell_asleep_now: false,
            };
        }

        self.accumulated_secs += dt;
        let fell_asleep_now = self.accumulated_secs >= input.sleep_after_secs;
        if fell_asleep_now {
            self.asleep = true;
        }
        StillnessOutcome {
            asleep: self.asleep,
            holding_for_gap: false,
            still_secs: self.accumulated_secs,
            fell_asleep_now,
        }
    }
}

/// Smooth multi-frame brightness ramp used when the camera returns after a long gap.
///
/// Prevents a lit room from snapping straight to dark in one frame after more than
/// [`CAMERA_GONE_SECS`] without pictures.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReturnFade {
    current: f64,
    target: f64,
    rate_per_sec: f64,
    active: bool,
}

impl Default for ReturnFade {
    fn default() -> Self {
        Self::new(1.0)
    }
}

impl ReturnFade {
    /// Creates a steady fade sitting at `level` (clamped to `0.0..=1.0`).
    #[must_use]
    pub fn new(level: f64) -> Self {
        let clamped = clamp_unit(level);
        Self {
            current: clamped,
            target: clamped,
            rate_per_sec: 0.0,
            active: false,
        }
    }

    /// Current rendered brightness multiplier (`0.0..=1.0`).
    #[must_use]
    pub const fn level(&self) -> f64 {
        self.current
    }

    /// Target brightness multiplier once the fade finishes (`0.0..=1.0`).
    #[must_use]
    pub const fn target(&self) -> f64 {
        self.target
    }

    /// True while smoothly moving from the held level to the target level.
    #[must_use]
    pub const fn is_fading(&self) -> bool {
        self.active
    }

    /// Begins a smooth fade from `current_level` to `target_level` over `fade_secs`.
    pub fn start(&mut self, current_level: f64, target_level: f64, fade_secs: f64) {
        let from = clamp_unit(current_level);
        let to = clamp_unit(target_level);
        let dur = if fade_secs.is_finite() {
            fade_secs.max(MIN_RETURN_FADE_SECS)
        } else {
            MIN_RETURN_FADE_SECS
        };
        let dist = (to - from).abs();
        self.current = from;
        self.target = to;
        if dist <= 1e-6 {
            self.rate_per_sec = 0.0;
            self.active = false;
        } else {
            self.rate_per_sec = dist / dur;
            self.active = true;
        }
    }

    /// Advances the fade by `dt_secs`, capped at [`MAX_RETURN_STEP_DT_SECS`] per call.
    pub fn step(&mut self, dt_secs: f64) -> f64 {
        if !self.active {
            return self.current;
        }
        let dt = if dt_secs.is_finite() {
            dt_secs.clamp(0.0, MAX_RETURN_STEP_DT_SECS)
        } else {
            0.0
        };
        let max_delta = self.rate_per_sec * dt;
        let remaining = self.target - self.current;
        if remaining.abs() <= max_delta {
            self.current = self.target;
            self.rate_per_sec = 0.0;
            self.active = false;
        } else {
            self.current += remaining.signum() * max_delta;
        }
        self.current
    }
}

/// Gate result for one camera-zone frame when presence is turned off.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ZoneFrameGate {
    /// Safe to read and trigger configured zone actions.
    Read,
    /// No camera picture has ever arrived yet; nothing to trigger.
    IgnoreNoCamera,
    /// Pictures stopped after previously working; ignore until reconnect settles.
    IgnoreGap,
    /// Pictures just returned; ignore until the settle window ends.
    IgnoreSettling {
        /// Seconds remaining in the settle window.
        remaining_secs: f64,
    },
}

impl ZoneFrameGate {
    /// True only when a zone frame may trigger actions.
    #[must_use]
    pub const fn allows_trigger(self) -> bool {
        matches!(self, Self::Read)
    }
}

/// Gap and reconnect settle tracker for zone-only set-ups where presence is disabled.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ZoneGapGuard {
    had_picture: bool,
    gap_since: Option<f64>,
    settle_until: Option<f64>,
}

impl ZoneGapGuard {
    /// Creates a fresh guard that has not seen a frame yet.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            had_picture: false,
            gap_since: None,
            settle_until: None,
        }
    }

    /// Clears all state (for example when zones are turned off or the camera changes).
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Reports the current [`CameraFeedState`] at `now_secs`.
    #[must_use]
    pub fn feed_state(&self, now_secs: f64) -> CameraFeedState {
        if let Some(since) = self.gap_since {
            let elapsed = if now_secs.is_finite() && since.is_finite() {
                (now_secs - since).max(0.0)
            } else {
                0.0
            };
            CameraFeedState::Gap {
                elapsed_secs: elapsed,
            }
        } else if let Some(until) = self.settle_until {
            let remaining = if now_secs.is_finite() && until.is_finite() {
                (until - now_secs).max(0.0)
            } else {
                0.0
            };
            CameraFeedState::Settling {
                remaining_secs: remaining,
            }
        } else if self.had_picture {
            CameraFeedState::Live
        } else {
            CameraFeedState::NoCamera
        }
    }

    /// Evaluates whether a zone frame at `now_secs` may trigger rules or actions.
    pub fn feed(&mut self, now_secs: f64, zones_active: bool, has_frame: bool) -> ZoneFrameGate {
        if !zones_active || !now_secs.is_finite() {
            self.reset();
            return ZoneFrameGate::IgnoreNoCamera;
        }
        if !has_frame {
            if !self.had_picture {
                return ZoneFrameGate::IgnoreNoCamera;
            }
            self.settle_until = None;
            let _ = self.gap_since.get_or_insert(now_secs);
            return ZoneFrameGate::IgnoreGap;
        }
        if self.gap_since.take().is_some() {
            self.settle_until = Some(now_secs + ZONE_SETTLE_SECS);
        }
        self.had_picture = true;
        if let Some(until) = self.settle_until {
            if now_secs < until {
                return ZoneFrameGate::IgnoreSettling {
                    remaining_secs: until - now_secs,
                };
            }
            self.settle_until = None;
        }
        ZoneFrameGate::Read
    }
}

fn clamp_unit(value: f64) -> f64 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

#[cfg(test)]
#[allow(
    clippy::float_cmp,
    reason = "These fixtures check exact values and off states."
)]
mod tests {
    use super::*;

    fn base_input(now_secs: f64) -> StillnessInput {
        StillnessInput {
            now_secs,
            sleep_after_secs: 300.0,
            allow_sleep: true,
            someone_moving: false,
            camera_gap_or_settling: false,
            person_touched: false,
            show_has_wall: false,
        }
    }

    #[test]
    fn twenty_minute_gap_does_not_put_room_to_sleep_and_resumes_timer() {
        let mut timer = StillnessHoldTimer::new();
        assert!(!timer.tick(base_input(0.0)).asleep);
        let before_gap = timer.tick(base_input(120.0));
        assert!((before_gap.still_secs - 120.0).abs() < 1e-9);
        assert!(!before_gap.asleep);

        // Simulate a 20-minute camera gap in 30-second steps.
        for step in 1..=40 {
            let mut gap = base_input(120.0 + f64::from(step) * 30.0);
            gap.camera_gap_or_settling = true;
            let out = timer.tick(gap);
            assert!(out.holding_for_gap);
            assert!(!out.asleep);
            assert!(!out.fell_asleep_now);
            assert!((out.still_secs - 120.0).abs() < 1e-9);
        }

        // First live frame back only adds its own frame interval, never the 20-minute gap.
        let back = timer.tick(base_input(1321.0));
        assert!(!back.holding_for_gap);
        assert!(!back.asleep);
        assert!((back.still_secs - 121.0).abs() < 1e-9);

        // Remaining 179 seconds complete the 300-second timer cleanly.
        assert!(!timer.tick(base_input(1499.0)).asleep);
        let asleep = timer.tick(base_input(1500.0));
        assert!(asleep.asleep);
        assert!(asleep.fell_asleep_now);
    }

    #[test]
    fn gap_never_wakes_already_asleep_room_or_loses_progress() {
        let mut timer = StillnessHoldTimer::new();
        let _ = timer.tick(base_input(0.0));
        let slept = timer.tick(base_input(300.0));
        assert!(slept.asleep);

        let mut gap = base_input(900.0);
        gap.camera_gap_or_settling = true;
        gap.someone_moving = false;
        let during = timer.tick(gap);
        assert!(during.asleep);
        assert!(during.holding_for_gap);
        assert!(!during.fell_asleep_now);

        let mut touched = base_input(901.0);
        touched.person_touched = true;
        let woke = timer.tick(touched);
        assert!(!woke.asleep);
        assert_eq!(woke.still_secs, 0.0);
    }

    #[test]
    fn presence_card_copy_matches_no_camera_short_gap_and_long_gap() {
        let none = presence_card_copy(CameraFeedState::NoCamera);
        assert_eq!(none.primary, "Presence: Manual only");
        assert!(none.follow_up.is_none());
        assert!(!none.show_camera_button);
        assert!(none.hover_tooltip.is_none());

        let short_gap = presence_card_copy(CameraFeedState::Gap { elapsed_secs: 10.0 });
        assert_eq!(
            short_gap.primary,
            "Waiting for the camera to come back. The room stays as it is."
        );
        assert!(short_gap.follow_up.is_none());
        assert!(!short_gap.show_camera_button);
        assert_eq!(short_gap.hover_tooltip.as_deref(), Some("Camera gap: 10 s"));

        let long_gap = presence_card_copy(CameraFeedState::Gap { elapsed_secs: 75.0 });
        assert_eq!(
            long_gap.primary,
            "Waiting for the camera to come back. The room stays as it is."
        );
        assert_eq!(
            long_gap.follow_up,
            Some("Still no picture. Check the camera's cable or Wi-Fi.")
        );
        assert!(long_gap.show_camera_button);
        assert_eq!(
            long_gap.hover_tooltip.as_deref(),
            Some("Camera gap: 1 min 15 s")
        );
    }

    #[test]
    fn format_gap_duration_handles_seconds_minutes_hours_and_non_finite() {
        assert_eq!(format_gap_duration(f64::NAN), "0 s");
        assert_eq!(format_gap_duration(-5.0), "0 s");
        assert_eq!(format_gap_duration(9.9), "9 s");
        assert_eq!(format_gap_duration(120.0), "2 min");
        assert_eq!(format_gap_duration(125.0), "2 min 5 s");
        assert_eq!(format_gap_duration(3600.0), "1 h");
        assert_eq!(format_gap_duration(3900.0), "1 h 5 min");
    }

    #[test]
    fn return_fade_after_long_gap_never_drops_in_one_frame() {
        let mut fade = ReturnFade::new(1.0);
        // Camera returned after 40 s into an empty dark room (normal 4.0 s fade).
        fade.start(1.0, 0.0, 4.0);
        assert!(fade.is_fading());

        // Even a huge single tick delta is capped so the drop spans multiple frames.
        let first = fade.step(40.0);
        assert!(first > 0.9, "first frame dropped too far: {first}");
        assert!(fade.is_fading());

        let mut frames = 1;
        while fade.is_fading() {
            let _ = fade.step(0.25);
            frames += 1;
        }
        assert!(frames >= 16, "expected multi-frame fade, got {frames}");
        assert_eq!(fade.level(), 0.0);
    }

    #[test]
    fn zone_only_reconnect_waits_for_settle_time() {
        let mut guard = ZoneGapGuard::new();
        assert_eq!(guard.feed_state(0.0), CameraFeedState::NoCamera);
        assert_eq!(guard.feed(0.0, true, false), ZoneFrameGate::IgnoreNoCamera);

        assert_eq!(guard.feed(1.0, true, true), ZoneFrameGate::Read);
        assert_eq!(guard.feed_state(1.0), CameraFeedState::Live);

        // Camera drops out.
        assert_eq!(guard.feed(2.0, true, false), ZoneFrameGate::IgnoreGap);
        assert!(matches!(
            guard.feed_state(42.0),
            CameraFeedState::Gap { elapsed_secs } if (elapsed_secs - 40.0).abs() < 1e-9
        ));
        assert!(guard.feed_state(42.0).is_gone());

        // First frame back starts the 3 s settle window and triggers nothing.
        let first_back = guard.feed(43.0, true, true);
        assert!(!first_back.allows_trigger());
        assert!(matches!(
            first_back,
            ZoneFrameGate::IgnoreSettling { remaining_secs } if (remaining_secs - 3.0).abs() < 1e-9
        ));
        assert!(!guard.feed(45.9, true, true).allows_trigger());
        assert_eq!(guard.feed(46.0, true, true), ZoneFrameGate::Read);
        assert_eq!(guard.feed_state(46.0), CameraFeedState::Live);
    }
}
