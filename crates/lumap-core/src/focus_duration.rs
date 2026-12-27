//! Timed Focus / Do Not Disturb choices, wall-clock deadlines, and restart recovery.
//!
//! Turning Focus on asks *For an hour*, *Until morning* (using [`QuietHours::to`]), or
//! *Until I turn it off*. Deadlines are stored as wall-clock epoch seconds rather than session
//! uptime so restarts inside the window keep Focus active and restarts after expiry turn Focus
//! off cleanly. Older show files with Focus on and no stored end keep meaning
//! *Until I turn it off*.
//!
//! Safety alerts always break through regardless of the active Focus window.
//! Reuses [`crate::focus::FocusConfig`], [`crate::last_light::ClockTime`], and
//! [`crate::quiet::QuietHours`] directly.

use crate::focus::FocusConfig;
use crate::last_light::ClockTime;
use crate::quiet::QuietHours;
use serde::{Deserialize, Serialize};

/// Seconds in one hour.
pub const ONE_HOUR_SECS: i64 = 3_600;

/// Seconds in one civil day (used for wall-clock morning rollover).
pub const ONE_DAY_SECS: i64 = 86_400;

/// Exact user-facing label for a one-hour Focus session.
pub const LABEL_FOR_AN_HOUR: &str = "For an hour";

/// Exact user-facing label for Focus ending at the end of quiet hours.
pub const LABEL_UNTIL_MORNING: &str = "Until morning";

/// Exact user-facing label for open-ended Focus.
pub const LABEL_UNTIL_TURNED_OFF: &str = "Until I turn it off";

/// How long a person wants Focus / Do Not Disturb to stay on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FocusChoice {
    /// Ends automatically one hour from now.
    ForAnHour,
    /// Ends automatically at the next occurrence of [`QuietHours::to`].
    UntilMorning,
    /// Stays on until switched off manually (also the meaning of legacy files without an end).
    #[default]
    UntilTurnedOff,
}

impl FocusChoice {
    /// All three duration choices in display order.
    pub const ALL: [Self; 3] = [Self::ForAnHour, Self::UntilMorning, Self::UntilTurnedOff];

    /// Exact plain-English choice label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::ForAnHour => LABEL_FOR_AN_HOUR,
            Self::UntilMorning => LABEL_UNTIL_MORNING,
            Self::UntilTurnedOff => LABEL_UNTIL_TURNED_OFF,
        }
    }

    /// Choice label including the morning clock hour for [`Self::UntilMorning`].
    #[must_use]
    pub fn option_label(self, quiet: &QuietHours) -> String {
        match self {
            Self::UntilMorning => format!("{} ({})", self.label(), format_morning_hour(quiet)),
            Self::ForAnHour | Self::UntilTurnedOff => self.label().to_string(),
        }
    }
}

/// Returns the formatted morning end time from `quiet` (for example `"7:00"`).
#[must_use]
pub fn format_morning_hour(quiet: &QuietHours) -> String {
    quiet.end_label()
}

/// Computes the next wall-clock epoch second matching `morning` after `now_local_epoch`.
///
/// If `now_local_epoch` is before `morning` on the current day (for example 02:15 before 07:00),
/// returns today's `morning`. Otherwise (for example 23:30 or exactly 07:00), rolls forward to
/// tomorrow's `morning`.
#[must_use]
pub fn next_morning_epoch(now_local_epoch: i64, morning: ClockTime) -> i64 {
    let clean = morning.sanitised();
    let target_of_day = i64::from(clean.hour) * ONE_HOUR_SECS + i64::from(clean.minute) * 60;
    let secs_of_day = now_local_epoch.rem_euclid(ONE_DAY_SECS);
    let delta = if target_of_day > secs_of_day {
        target_of_day - secs_of_day
    } else {
        ONE_DAY_SECS - secs_of_day + target_of_day
    };
    now_local_epoch.saturating_add(delta)
}

/// Computes the wall-clock deadline (`None` for [`FocusChoice::UntilTurnedOff`]).
#[must_use]
pub fn compute_deadline(
    choice: FocusChoice,
    now_local_epoch: i64,
    quiet: &QuietHours,
) -> Option<i64> {
    match choice {
        FocusChoice::ForAnHour => Some(now_local_epoch.saturating_add(ONE_HOUR_SECS)),
        FocusChoice::UntilMorning => Some(next_morning_epoch(now_local_epoch, quiet.to)),
        FocusChoice::UntilTurnedOff => None,
    }
}

/// Backward-compatible persisted Focus settings carrying optional duration fields.
///
/// Older show files lacking `choice` and `ends_at_epoch_secs` deserialize cleanly with both as
/// `None`; when `enabled` is `true`, that continues to mean [`FocusChoice::UntilTurnedOff`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct FocusSchedule {
    /// Master Focus switch (mirrors [`FocusConfig::enabled`]).
    pub enabled: bool,
    /// Optional chosen duration (absent on legacy files).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub choice: Option<FocusChoice>,
    /// Optional wall-clock expiry in epoch seconds (`None` means until turned off).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ends_at_epoch_secs: Option<i64>,
}

impl FocusSchedule {
    /// Builds a schedule from a legacy [`FocusConfig`] (keeps Focus on with no expiry).
    #[must_use]
    pub const fn from_legacy_config(cfg: &FocusConfig) -> Self {
        Self {
            enabled: cfg.enabled,
            choice: if cfg.enabled {
                Some(FocusChoice::UntilTurnedOff)
            } else {
                None
            },
            ends_at_epoch_secs: None,
        }
    }

    /// Turns Focus on with `choice`, computing its wall-clock end from `now_local_epoch`.
    pub fn turn_on(&mut self, choice: FocusChoice, now_local_epoch: i64, quiet: &QuietHours) {
        self.enabled = true;
        self.choice = Some(choice);
        self.ends_at_epoch_secs = compute_deadline(choice, now_local_epoch, quiet);
    }

    /// Turns Focus off and clears any stored duration or deadline.
    pub fn turn_off(&mut self) {
        self.enabled = false;
        self.choice = None;
        self.ends_at_epoch_secs = None;
    }

    /// Effective choice when enabled (legacy files without an end mean [`FocusChoice::UntilTurnedOff`]).
    #[must_use]
    pub const fn effective_choice(&self) -> Option<FocusChoice> {
        if !self.enabled {
            return None;
        }
        match self.choice {
            Some(c) => Some(c),
            None => Some(FocusChoice::UntilTurnedOff),
        }
    }

    /// True when Focus is still active at wall-clock time `now_local_epoch`.
    #[must_use]
    pub const fn is_active_at(&self, now_local_epoch: i64) -> bool {
        if !self.enabled {
            return false;
        }
        match self.ends_at_epoch_secs {
            Some(end) => now_local_epoch < end,
            None => true,
        }
    }

    /// Reconciles persisted state after a restart or tick at `now_local_epoch`.
    ///
    /// Returns `true` if Focus expired and was turned off cleanly.
    pub fn reconcile_at(&mut self, now_local_epoch: i64) -> bool {
        if self.enabled && !self.is_active_at(now_local_epoch) {
            self.turn_off();
            true
        } else {
            false
        }
    }

    /// True when a toast/alert may be displayed full strength under this schedule.
    ///
    /// Safety warnings always break through regardless of Focus state or deadline.
    #[must_use]
    pub const fn allows_full_toast(
        &self,
        cfg: &FocusConfig,
        now_local_epoch: i64,
        is_safety_warning: bool,
    ) -> bool {
        if is_safety_warning {
            return true;
        }
        !(self.is_active_at(now_local_epoch) && cfg.soften_wall_toasts)
    }

    /// Plain-English status line for the Focus card and phone remote.
    #[must_use]
    pub fn status_line(&self, now_local_epoch: i64, quiet: &QuietHours) -> String {
        if !self.is_active_at(now_local_epoch) {
            return "Room normal".to_string();
        }
        match (self.effective_choice(), self.ends_at_epoch_secs) {
            (Some(FocusChoice::UntilMorning), Some(_)) => {
                format!("Focus active until {}", format_morning_hour(quiet))
            }
            (Some(FocusChoice::ForAnHour), Some(end)) => {
                let left_secs = (end - now_local_epoch).max(0);
                let mins = (left_secs + 59) / 60;
                if mins <= 1 {
                    "Focus active (less than 1 min left)".to_string()
                } else {
                    format!("Focus active ({mins} min left)")
                }
            }
            _ => "Focus active (until turned off)".to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hms(day: i64, hour: i64, minute: i64) -> i64 {
        day * ONE_DAY_SECS + hour * ONE_HOUR_SECS + minute * 60
    }

    #[test]
    fn choices_have_exact_labels_and_morning_hour() {
        let quiet = QuietHours {
            to: ClockTime::new(6, 30),
            ..QuietHours::default()
        };
        assert_eq!(FocusChoice::ForAnHour.label(), "For an hour");
        assert_eq!(FocusChoice::UntilMorning.label(), "Until morning");
        assert_eq!(FocusChoice::UntilTurnedOff.label(), "Until I turn it off");
        assert_eq!(
            FocusChoice::UntilMorning.option_label(&quiet),
            "Until morning (6:30)"
        );
        assert_eq!(format_morning_hour(&quiet), "6:30");
    }

    #[test]
    fn one_hour_focus_expires_exactly_at_deadline() {
        let quiet = QuietHours::default();
        let start = hms(10, 14, 0);
        let mut sched = FocusSchedule::default();
        sched.turn_on(FocusChoice::ForAnHour, start, &quiet);

        assert_eq!(sched.ends_at_epoch_secs, Some(start + ONE_HOUR_SECS));
        assert!(sched.is_active_at(start + ONE_HOUR_SECS - 1));
        assert!(!sched.is_active_at(start + ONE_HOUR_SECS));
        assert!(sched.reconcile_at(start + ONE_HOUR_SECS));
        assert!(!sched.enabled);
        assert_eq!(sched.ends_at_epoch_secs, None);
    }

    #[test]
    fn restart_inside_window_keeps_focus_and_after_window_turns_it_off() {
        let quiet = QuietHours::default();
        let start = hms(20, 15, 0);
        let mut sched = FocusSchedule::default();
        sched.turn_on(FocusChoice::ForAnHour, start, &quiet);

        let saved = toml::to_string(&sched).unwrap_or_default();
        let mut inside: FocusSchedule = toml::from_str(&saved).unwrap_or_default();
        assert!(!inside.reconcile_at(start + 1_800));
        assert!(inside.enabled);
        assert!(inside
            .status_line(start + 1_800, &quiet)
            .contains("30 min left"));

        let mut after: FocusSchedule = toml::from_str(&saved).unwrap_or_default();
        assert!(after.reconcile_at(start + 7_200));
        assert!(!after.enabled);
        assert_eq!(after.status_line(start + 7_200, &quiet), "Room normal");
    }

    #[test]
    fn legacy_file_without_end_deserializes_as_until_turned_off_and_stays_on() {
        let raw = "enabled = true\nfreeze_followers = true\n";
        let mut sched: FocusSchedule = toml::from_str(raw).unwrap_or_default();
        assert!(sched.enabled);
        assert_eq!(sched.ends_at_epoch_secs, None);
        assert_eq!(sched.effective_choice(), Some(FocusChoice::UntilTurnedOff));
        assert!(sched.is_active_at(hms(999, 12, 0)));
        assert!(!sched.reconcile_at(hms(999, 12, 0)));
        assert!(sched.enabled);
    }

    #[test]
    fn quiet_hours_morning_rollover_evening_early_morning_and_exact_hour() {
        let morning = ClockTime::new(7, 0);
        // Evening 23:30 -> next day 07:00
        assert_eq!(next_morning_epoch(hms(5, 23, 30), morning), hms(6, 7, 0));
        // Early morning 02:15 -> same day 07:00
        assert_eq!(next_morning_epoch(hms(5, 2, 15), morning), hms(5, 7, 0));
        // Exactly 07:00 -> next day 07:00
        assert_eq!(next_morning_epoch(hms(5, 7, 0), morning), hms(6, 7, 0));

        let quiet = QuietHours::default();
        let mut sched = FocusSchedule::default();
        sched.turn_on(FocusChoice::UntilMorning, hms(5, 22, 0), &quiet);
        assert_eq!(
            sched.status_line(hms(5, 23, 0), &quiet),
            "Focus active until 7:00"
        );
        assert!(sched.is_active_at(hms(6, 6, 59)));
        assert!(!sched.is_active_at(hms(6, 7, 0)));
    }

    #[test]
    fn safety_alerts_always_break_through_active_focus() {
        let quiet = QuietHours::default();
        let cfg = FocusConfig {
            enabled: true,
            soften_wall_toasts: true,
            ..FocusConfig::default()
        };
        let mut sched = FocusSchedule::default();
        sched.turn_on(FocusChoice::ForAnHour, hms(1, 10, 0), &quiet);
        assert!(!sched.allows_full_toast(&cfg, hms(1, 10, 30), false));
        assert!(sched.allows_full_toast(&cfg, hms(1, 10, 30), true));
    }

    #[test]
    fn copy_contains_no_em_dashes() {
        let quiet = QuietHours::default();
        for choice in FocusChoice::ALL {
            assert!(!choice.label().contains('\u{2014}'));
            assert!(!choice.option_label(&quiet).contains('\u{2014}'));
        }
    }
}
