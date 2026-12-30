//! One-shot *When do you sleep?* setup that configures wind-down, quiet hours, and Last Light
//! bedtime together without ever brightening an existing setting (`night-when-do-you-sleep`).
//!
//! Nothing in `lumap_core::night::NightModeConfig::default()` is flipped: old shows keep
//! `schedule_enabled: false` and `sleep_after_minutes: 0`. The answer is applied through
//! [`Editor::edit_night_mode`], [`Editor::edit_quiet_hours`], and [`LastLightConfig`].

use crate::state::Editor;
use lumap_core::last_light::{Bedtime, ClockTime, LastLightConfig};
use lumap_core::project::Project;

/// Key stored under [`Project::extra`] once the person answers or dismisses the question.
pub const SLEEP_HOURS_ASKED_KEY: &str = "sleep_hours_asked";
/// Default bedtime prefilled in *When do you sleep?*.
pub const DEFAULT_SLEEP_FROM: ClockTime = ClockTime {
    hour: 23,
    minute: 0,
};
/// Default wake time prefilled in *When do you sleep?*.
pub const DEFAULT_SLEEP_TO: ClockTime = ClockTime { hour: 7, minute: 0 };
/// Default stillness timeout (minutes) prefilled in *When do you sleep?* (`0` never sleeps).
pub const DEFAULT_STILLNESS_MINUTES: u32 = 30;

/// The person's answer to *When do you sleep?*.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SleepHours {
    /// When sleep begins (`HH:MM`).
    pub from: ClockTime,
    /// When sleep ends (`HH:MM`).
    pub to: ClockTime,
    /// Minutes of stillness before auto-sleep (`0` leaves it untouched).
    pub sleep_after_minutes: u32,
}

impl Default for SleepHours {
    fn default() -> Self {
        Self {
            from: DEFAULT_SLEEP_FROM,
            to: DEFAULT_SLEEP_TO,
            sleep_after_minutes: DEFAULT_STILLNESS_MINUTES,
        }
    }
}

/// True when this room has already answered or dismissed *When do you sleep?*.
#[must_use]
pub fn was_asked(project: &Project) -> bool {
    project
        .extra
        .get(SLEEP_HOURS_ASKED_KEY)
        .and_then(toml::Value::as_bool)
        .unwrap_or(false)
}

/// Records that *When do you sleep?* was asked so it does not reopen by itself.
pub fn mark_asked(project: &mut Project) {
    project.extra.insert(
        SLEEP_HOURS_ASKED_KEY.to_string(),
        toml::Value::Boolean(true),
    );
}

/// Dismisses *When do you sleep?* without changing any night, quiet, or Last Light setting.
pub fn dismiss(editor: &mut Editor) {
    mark_asked(&mut editor.project);
}

/// Maps a local clock time onto an overnight axis starting at noon (`12:00 = 0.0`,
/// `21:00 = 9.0`, `23:00 = 11.0`, `00:30 = 12.5`, `07:00 = 19.0`).
fn overnight_minutes(t: ClockTime) -> u32 {
    let t = t.sanitised();
    let total = u32::from(t.hour) * 60 + u32::from(t.minute);
    (total + 24 * 60 - 12 * 60) % (24 * 60)
}

/// Returns whichever evening start is earlier (darker) on the overnight axis.
#[must_use]
pub fn earlier_evening(a: ClockTime, b: ClockTime) -> ClockTime {
    let (a, b) = (a.sanitised(), b.sanitised());
    if overnight_minutes(a) <= overnight_minutes(b) {
        a
    } else {
        b
    }
}

/// Returns whichever morning end is later (darker) on the overnight axis.
#[must_use]
pub fn later_morning(a: ClockTime, b: ClockTime) -> ClockTime {
    let (a, b) = (a.sanitised(), b.sanitised());
    if overnight_minutes(a) >= overnight_minutes(b) {
        a
    } else {
        b
    }
}

/// Rounds an evening start down to a whole hour (earlier, therefore darker).
#[must_use]
pub fn floor_hour(t: ClockTime) -> u8 {
    t.sanitised().hour
}

/// Rounds a morning end up to a whole hour (later, therefore darker).
#[must_use]
pub fn ceil_hour(t: ClockTime) -> u8 {
    let t = t.sanitised();
    if t.minute == 0 {
        t.hour
    } else {
        (t.hour + 1) % 24
    }
}

/// Plain-English note explaining whole-hour wind-down rounding when either time has minutes.
#[must_use]
pub fn rounding_note(from: ClockTime, to: ClockTime) -> Option<String> {
    let (from, to) = (from.sanitised(), to.sanitised());
    if from.minute == 0 && to.minute == 0 {
        return None;
    }
    let start_h = floor_hour(from);
    let end_h = ceil_hour(to);
    Some(format!(
        "Wind-down uses whole hours: {} to {} becomes {start_h:02}:00 to {end_h:02}:00 (rounded toward darker).",
        from.format_hhmm(),
        to.format_hhmm()
    ))
}

/// Applies `answer` to wind-down, quiet hours, and Last Light bedtime without ever brightening
/// an already-active setting, and marks *When do you sleep?* as answered.
///
/// Last Light's `wake_me` is intentionally left untouched so morning never turns brighter by
/// itself.
pub fn apply(editor: &mut Editor, answer: SleepHours) {
    let from = answer.from.sanitised();
    let to = answer.to.sanitised();
    let wind_start = floor_hour(from);
    let wind_end = ceil_hour(to);

    editor.edit_night_mode("Set sleep hours", |night| {
        if night.schedule_enabled {
            let old_start = ClockTime::new(night.start_hour, 0);
            let old_end = ClockTime::new(night.end_hour, 0);
            night.start_hour = earlier_evening(old_start, ClockTime::new(wind_start, 0)).hour;
            night.end_hour = later_morning(old_end, ClockTime::new(wind_end, 0)).hour;
        } else {
            night.schedule_enabled = true;
            night.start_hour = wind_start;
            night.end_hour = wind_end;
        }
        if answer.sleep_after_minutes > 0 {
            night.sleep_after_minutes = if night.sleep_after_minutes == 0 {
                answer.sleep_after_minutes
            } else {
                night.sleep_after_minutes.min(answer.sleep_after_minutes)
            };
        }
    });

    editor.edit_quiet_hours(|quiet| {
        if quiet.on {
            quiet.from = earlier_evening(quiet.from, from);
            quiet.to = later_morning(quiet.to, to);
        } else {
            quiet.on = true;
            quiet.from = from;
            quiet.to = to;
        }
    });

    let mut last = LastLightConfig::from_project_extra(&editor.project);
    last.bedtime = match last.bedtime {
        Bedtime::RealSunset => Bedtime::RealSunset,
        Bedtime::Clock(existing) => Bedtime::Clock(earlier_evening(existing, from)),
    };
    last.save_to_project_extra(&mut editor.project);
    mark_asked(&mut editor.project);
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::night::NightModeConfig;
    use lumap_core::project::demo_project;

    fn fresh_editor() -> Editor {
        Editor::new(demo_project(), None)
    }

    #[test]
    fn default_night_config_is_not_flipped() {
        let cfg = NightModeConfig::default();
        assert!(!cfg.schedule_enabled);
        assert_eq!(cfg.sleep_after_minutes, 0);
    }

    #[test]
    fn apply_sets_wind_down_quiet_hours_stillness_and_last_light_bedtime() {
        let mut editor = fresh_editor();
        assert!(!was_asked(&editor.project));
        assert!(!editor.project.night_mode.schedule_enabled);
        assert_eq!(editor.project.night_mode.sleep_after_minutes, 0);

        apply(&mut editor, SleepHours::default());

        assert!(was_asked(&editor.project));
        assert!(editor.project.night_mode.schedule_enabled);
        assert_eq!(editor.project.night_mode.start_hour, 23);
        assert_eq!(editor.project.night_mode.end_hour, 7);
        assert_eq!(
            editor.project.night_mode.sleep_after_minutes,
            DEFAULT_STILLNESS_MINUTES
        );
        assert!(editor.quiet_hours().on);
        assert_eq!(editor.quiet_hours().from, ClockTime::new(23, 0));
        assert_eq!(editor.quiet_hours().to, ClockTime::new(7, 0));

        let last = LastLightConfig::from_project_extra(&editor.project);
        assert_eq!(last.bedtime, Bedtime::Clock(ClockTime::new(23, 0)));
        assert_eq!(last.wake_me, None, "wake_me must stay unset");
    }

    #[test]
    fn active_earlier_schedule_and_real_sunset_are_never_brightened() {
        let mut editor = fresh_editor();
        editor.edit_night_mode("Enable early", |n| {
            n.schedule_enabled = true;
            n.start_hour = 21;
            n.end_hour = 8;
            n.sleep_after_minutes = 15;
        });
        editor.edit_quiet_hours(|q| {
            q.on = true;
            q.from = ClockTime::new(21, 30);
            q.to = ClockTime::new(8, 30);
        });
        let mut last = LastLightConfig::from_project_extra(&editor.project);
        last.bedtime = Bedtime::RealSunset;
        last.save_to_project_extra(&mut editor.project);

        apply(&mut editor, SleepHours::default());

        assert_eq!(editor.project.night_mode.start_hour, 21);
        assert_eq!(editor.project.night_mode.end_hour, 8);
        assert_eq!(editor.project.night_mode.sleep_after_minutes, 15);
        assert_eq!(editor.quiet_hours().from, ClockTime::new(21, 30));
        assert_eq!(editor.quiet_hours().to, ClockTime::new(8, 30));
        let after = LastLightConfig::from_project_extra(&editor.project);
        assert_eq!(after.bedtime, Bedtime::RealSunset);
        assert_eq!(after.wake_me, None);
    }

    #[test]
    fn minutes_round_wind_down_toward_darker_and_keep_exact_quiet_and_bedtime() {
        let mut editor = fresh_editor();
        let ans = SleepHours {
            from: ClockTime::new(22, 30),
            to: ClockTime::new(7, 15),
            sleep_after_minutes: 20,
        };
        let note = rounding_note(ans.from, ans.to).unwrap();
        assert!(note.contains("22:30") && note.contains("22:00") && note.contains("08:00"));
        assert!(rounding_note(ClockTime::new(23, 0), ClockTime::new(7, 0)).is_none());

        apply(&mut editor, ans);
        assert_eq!(editor.project.night_mode.start_hour, 22);
        assert_eq!(editor.project.night_mode.end_hour, 8);
        assert_eq!(editor.quiet_hours().from, ClockTime::new(22, 30));
        assert_eq!(editor.quiet_hours().to, ClockTime::new(7, 15));
        assert_eq!(
            LastLightConfig::from_project_extra(&editor.project).bedtime,
            Bedtime::Clock(ClockTime::new(22, 30))
        );
    }

    #[test]
    fn dismiss_leaves_every_setting_untouched_and_marks_asked() {
        let mut editor = fresh_editor();
        let before_night = editor.project.night_mode.clone();
        let before_last = LastLightConfig::from_project_extra(&editor.project);

        dismiss(&mut editor);

        assert!(was_asked(&editor.project));
        assert_eq!(editor.project.night_mode, before_night);
        assert_eq!(
            LastLightConfig::from_project_extra(&editor.project),
            before_last
        );
    }
}
