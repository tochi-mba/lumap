//! Waking an absence-dimmed room when a real person touches lumap's controls.
//!
//! Covers the rule decided for `a-hand-on-the-controls-wakes-a-dimmed-room` (Decision D12):
//! - A real pointer move or key press inside lumap's window, or input from a joined phone, counts
//!   as a person being present and wakes a room that dimmed from absence or started dark.
//! - OSC, MIDI, rules, and any other program-sent message do **not** wake a dimmed room.
//! - Waking eases smoothly toward the brightness the hour calls for (at night, the night level),
//!   never jumping straight to full brightness.
//! - While control activity is the reason the room is lit, the ambient card presence line reads
//!   [`AT_CONTROLS_LINE`] (`"Somebody at the controls"`).
//!
//! Pure, deterministic, no internal clock, no I/O.

/// Ambient-card presence line shown while a person at the controls is keeping the room lit.
pub const AT_CONTROLS_LINE: &str = "Somebody at the controls";

/// Default ease duration (seconds) matching calm ambient presence fades.
pub const DEFAULT_EASE_SECS: f64 = 4.0;

/// Default stillness timeout (seconds) after the last human control event before dimming again.
pub const DEFAULT_HOLD_SECS: f64 = 180.0;

/// Where a control event came from (Decision D12: a program is not a person).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ControlOrigin {
    /// A real pointer move, click, or scroll in lumap's own window.
    EditorPointer,
    /// A real keyboard press in lumap's own window.
    EditorKey,
    /// Input from a phone that joined this room.
    JoinedPhone,
    /// An OSC message sent by another program.
    Osc,
    /// A MIDI message sent by a sequencer or controller script.
    Midi,
    /// A rule firing automatically.
    Rule,
    /// Any other automated or programmatic source.
    Program,
}

impl ControlOrigin {
    /// Every defined control origin.
    pub const ALL: [Self; 7] = [
        Self::EditorPointer,
        Self::EditorKey,
        Self::JoinedPhone,
        Self::Osc,
        Self::Midi,
        Self::Rule,
        Self::Program,
    ];

    /// True only for human actions that may wake a dimmed room.
    #[must_use]
    pub const fn is_person(self) -> bool {
        matches!(
            self,
            Self::EditorPointer | Self::EditorKey | Self::JoinedPhone
        )
    }
}

/// High-level presence dimming state of the room.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DimReason {
    /// Room is lit because the camera sees someone.
    CameraSeesPerson,
    /// Room is lit because a person touched the controls (or a joined phone).
    AtControls,
    /// Room dimmed to its rest level because nobody was seen.
    DimmedByAbsence,
    /// Room faded dark after extended absence.
    DarkByAbsence,
    /// Room started dark after a restart.
    StartedDark,
}

impl DimReason {
    /// True when the room is currently dimmed or dark rather than actively lit.
    #[must_use]
    pub const fn is_dimmed(self) -> bool {
        matches!(
            self,
            Self::DimmedByAbsence | Self::DarkByAbsence | Self::StartedDark
        )
    }
}

/// Snapshot produced by [`WakeOnControl::step`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WakeStep {
    /// Eased room brightness multiplier (`0.0..=1.0`).
    pub level: f64,
    /// Current target brightness before easing (`0.0..=1.0`).
    pub target_level: f64,
    /// Current room state.
    pub reason: DimReason,
    /// Plain presence line for the ambient card (`Some("Somebody at the controls")` when
    /// control activity is why the room is lit).
    pub presence_line: Option<&'static str>,
}

/// Tracks human control activity that wakes an absence-dimmed room smoothly to the hour's level.
#[derive(Debug, Clone, PartialEq)]
pub struct WakeOnControl {
    reason: DimReason,
    current_level: f64,
    target_level: f64,
    ease_secs: f64,
    hold_secs: f64,
    last_control_secs: Option<f64>,
    last_now_secs: Option<f64>,
}

impl Default for WakeOnControl {
    fn default() -> Self {
        Self::new(DimReason::CameraSeesPerson, 1.0)
    }
}

impl WakeOnControl {
    /// Creates a new tracker starting in `initial_reason` at `initial_level` (`0.0..=1.0`).
    #[must_use]
    pub fn new(initial_reason: DimReason, initial_level: f64) -> Self {
        let lvl = unit(initial_level);
        Self {
            reason: initial_reason,
            current_level: lvl,
            target_level: lvl,
            ease_secs: DEFAULT_EASE_SECS,
            hold_secs: DEFAULT_HOLD_SECS,
            last_control_secs: None,
            last_now_secs: None,
        }
    }

    /// Sets the smooth fade duration in seconds (always `>= 0.05`).
    #[must_use]
    pub fn with_ease_secs(mut self, ease_secs: f64) -> Self {
        self.ease_secs = if ease_secs.is_finite() && ease_secs >= 0.05 {
            ease_secs
        } else {
            DEFAULT_EASE_SECS
        };
        self
    }

    /// Sets how long control activity keeps the room awake before dimming again (seconds).
    #[must_use]
    pub fn with_hold_secs(mut self, hold_secs: f64) -> Self {
        self.hold_secs = if hold_secs.is_finite() && hold_secs > 0.0 {
            hold_secs
        } else {
            DEFAULT_HOLD_SECS
        };
        self
    }

    /// Current eased brightness multiplier (`0.0..=1.0`).
    #[must_use]
    pub const fn level(&self) -> f64 {
        self.current_level
    }

    /// Current room state.
    #[must_use]
    pub const fn reason(&self) -> DimReason {
        self.reason
    }

    /// Ambient-card line shown while a person at the controls is why the room is lit.
    #[must_use]
    pub const fn presence_line(&self) -> Option<&'static str> {
        if matches!(self.reason, DimReason::AtControls) {
            Some(AT_CONTROLS_LINE)
        } else {
            None
        }
    }

    /// Marks the room as dimmed by ordinary absence (or dark/started dark) toward `dim_level`.
    pub fn set_dimmed(&mut self, reason: DimReason, dim_level: f64) {
        if reason.is_dimmed() {
            self.reason = reason;
            self.target_level = unit(dim_level);
            self.current_level = unit(dim_level);
            self.last_control_secs = None;
        }
    }

    /// Records a control event from `origin` at explicit caller time `now_secs`.
    ///
    /// Returns `true` when the event came from a person and woke or refreshed the room toward
    /// `hour_level` (never full brightness unless `hour_level` itself is `1.0`). Programmatic
    /// origins (`Osc`, `Midi`, `Rule`, `Program`) are ignored and return `false`.
    pub fn on_control(&mut self, origin: ControlOrigin, now_secs: f64, hour_level: f64) -> bool {
        if !origin.is_person() || !now_secs.is_finite() {
            return false;
        }
        let target = unit(hour_level);
        if self.reason.is_dimmed() || matches!(self.reason, DimReason::AtControls) {
            self.reason = DimReason::AtControls;
            self.last_control_secs = Some(now_secs.max(0.0));
            self.target_level = target;
            return true;
        }
        false
    }

    /// Advances the room's wake/dim state over `dt` seconds at explicit caller time `now_secs`.
    ///
    /// `hour_level` is the level the current time of day calls for (e.g. a dimmer night level).
    /// `absence_level` is the target level used if the room returns to dimming.
    pub fn step(
        &mut self,
        dt: f64,
        now_secs: f64,
        camera_sees_person: bool,
        hour_level: f64,
        absence_level: f64,
    ) -> WakeStep {
        let now = if now_secs.is_finite() {
            now_secs.max(0.0)
        } else {
            self.last_now_secs.unwrap_or(0.0)
        };
        if self.last_now_secs.is_some_and(|prev| now < prev) {
            self.last_control_secs = None;
        }
        self.last_now_secs = Some(now);
        let hour = unit(hour_level);
        let absent = unit(absence_level);

        if camera_sees_person {
            self.reason = DimReason::CameraSeesPerson;
            self.last_control_secs = None;
            self.target_level = hour;
        } else if matches!(self.reason, DimReason::AtControls) {
            let timed_out = self
                .last_control_secs
                .is_none_or(|t| now - t >= self.hold_secs);
            if timed_out {
                self.reason = DimReason::DimmedByAbsence;
                self.last_control_secs = None;
                self.target_level = absent;
            } else {
                self.target_level = hour;
            }
        } else if self.reason.is_dimmed() {
            self.target_level = absent;
        }

        let step_dt = if dt.is_finite() && dt > 0.0 {
            dt.min(60.0)
        } else {
            0.0
        };
        let max_delta = step_dt / self.ease_secs;
        let diff = self.target_level - self.current_level;
        if diff.abs() <= max_delta {
            self.current_level = self.target_level;
        } else {
            self.current_level += diff.signum() * max_delta;
        }
        self.current_level = unit(self.current_level);

        WakeStep {
            level: self.current_level,
            target_level: self.target_level,
            reason: self.reason,
            presence_line: self.presence_line(),
        }
    }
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
#[allow(
    clippy::float_cmp,
    reason = "These fixtures check exact values and off states."
)]
mod tests {
    use super::*;

    #[test]
    fn only_human_origins_count_as_a_person() {
        assert!(ControlOrigin::EditorPointer.is_person());
        assert!(ControlOrigin::EditorKey.is_person());
        assert!(ControlOrigin::JoinedPhone.is_person());
        assert!(!ControlOrigin::Osc.is_person());
        assert!(!ControlOrigin::Midi.is_person());
        assert!(!ControlOrigin::Rule.is_person());
        assert!(!ControlOrigin::Program.is_person());
    }

    #[test]
    fn pointer_and_key_wake_absence_dimmed_room_smoothly_to_hour_level() {
        for origin in [
            ControlOrigin::EditorPointer,
            ControlOrigin::EditorKey,
            ControlOrigin::JoinedPhone,
        ] {
            let mut wake = WakeOnControl::new(DimReason::DimmedByAbsence, 0.25)
                .with_ease_secs(4.0)
                .with_hold_secs(60.0);
            assert_eq!(wake.presence_line(), None);

            assert!(wake.on_control(origin, 10.0, 0.80));
            assert_eq!(wake.presence_line(), Some("Somebody at the controls"));

            // One second of easing moves partway up (never jumps to full or target).
            let mid = wake.step(1.0, 11.0, false, 0.80, 0.25);
            assert!(mid.level > 0.25 && mid.level < 0.80);
            assert_eq!(mid.presence_line, Some("Somebody at the controls"));

            // After full ease window, lands cleanly at the hour's level (0.80, not 1.0).
            let done = wake.step(4.0, 15.0, false, 0.80, 0.25);
            assert!((done.level - 0.80).abs() < 1e-9);
            assert!(done.level < 1.0);
        }
    }

    #[test]
    fn osc_midi_and_rules_never_wake_a_dimmed_room() {
        let mut wake = WakeOnControl::new(DimReason::DimmedByAbsence, 0.2);
        for origin in [
            ControlOrigin::Osc,
            ControlOrigin::Midi,
            ControlOrigin::Rule,
            ControlOrigin::Program,
        ] {
            assert!(!wake.on_control(origin, 5.0, 1.0));
            let s = wake.step(1.0, 6.0, false, 1.0, 0.2);
            assert_eq!(s.reason, DimReason::DimmedByAbsence);
            assert_eq!(s.level, 0.2);
            assert_eq!(s.presence_line, None);
        }
    }

    #[test]
    fn wakes_to_night_level_at_night_and_hands_back_to_camera_or_timeout() {
        let mut wake = WakeOnControl::new(DimReason::DarkByAbsence, 0.0)
            .with_ease_secs(2.0)
            .with_hold_secs(30.0);
        assert!(wake.on_control(ControlOrigin::EditorPointer, 0.0, 0.35));
        let night = wake.step(3.0, 3.0, false, 0.35, 0.0);
        assert!((night.level - 0.35).abs() < 1e-9);
        assert_eq!(night.presence_line, Some("Somebody at the controls"));

        // Camera seeing a person takes ownership back and clears the controls line.
        let cam = wake.step(0.5, 4.0, true, 0.35, 0.0);
        assert_eq!(cam.reason, DimReason::CameraSeesPerson);
        assert_eq!(cam.presence_line, None);

        // Dim again, wake via phone, then let hold timer expire back to dimmed.
        wake.set_dimmed(DimReason::DimmedByAbsence, 0.15);
        assert!(wake.on_control(ControlOrigin::JoinedPhone, 10.0, 0.35));
        let expired = wake.step(1.0, 45.0, false, 0.35, 0.15);
        assert_eq!(expired.reason, DimReason::DimmedByAbsence);
        assert_eq!(expired.presence_line, None);
    }

    #[test]
    fn handles_non_finite_inputs_safely_without_panicking() {
        let mut wake = WakeOnControl::new(DimReason::StartedDark, f64::NAN);
        assert_eq!(wake.level(), 0.0);
        assert!(!wake.on_control(ControlOrigin::EditorKey, f64::NAN, 0.6));
        assert!(wake.on_control(ControlOrigin::EditorKey, 1.0, f64::INFINITY));
        let step = wake.step(f64::NAN, f64::NEG_INFINITY, false, f64::NAN, f64::NAN);
        assert!(step.level.is_finite());
    }
}
