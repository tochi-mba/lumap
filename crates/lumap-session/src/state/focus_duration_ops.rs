//! Timed Focus / Do Not Disturb operations on [`Editor`], reusing
//! [`lumap_core::focus_duration`] for wall-clock deadlines, restart recovery, and plain-English
//! status text.

use super::Editor;
use lumap_core::focus_duration::FocusChoice;

impl Editor {
    /// Local wall-clock time in epoch seconds (matching [`Self::fixed_clock_secs`] when set).
    /// Returns `None` while the system time zone is unknown.
    #[must_use]
    pub fn local_epoch_secs(&self) -> Option<i64> {
        if let Some(secs) = self.fixed_clock_secs {
            let midnight = lumap_sources::timepiece::FIXED_DATE_UNIX.div_euclid(86_400) * 86_400;
            return Some(midnight.saturating_add(secs.floor() as i64));
        }
        let utc = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .ok()?
            .as_secs() as i64;
        let zone = lumap_sources::live_input::localtime::zone()?;
        Some(utc.saturating_add(i64::from(zone.offset_at(utc))))
    }

    /// Turns Focus on for `choice` using the room's current wall-clock time (falls back to
    /// [`FocusChoice::UntilTurnedOff`] when the local time zone is not known yet).
    pub fn turn_on_focus_for(&mut self, choice: FocusChoice) -> bool {
        match self.local_epoch_secs() {
            Some(now_epoch) => self.turn_on_focus_for_at(choice, now_epoch),
            None => self.edit_focus("Turn on Focus", |c| {
                c.enabled = true;
                c.choice = Some(FocusChoice::UntilTurnedOff);
                c.ends_at_epoch_secs = None;
            }),
        }
    }

    /// Deterministic version of [`Self::turn_on_focus_for`] at explicit local epoch seconds.
    pub fn turn_on_focus_for_at(&mut self, choice: FocusChoice, now_local_epoch: i64) -> bool {
        let quiet = self.quiet_hours().clone();
        self.edit_focus(&format!("Focus: {}", choice.label()), |cfg| {
            let mut sched = cfg.to_schedule();
            sched.turn_on(choice, now_local_epoch, &quiet);
            cfg.apply_schedule(&sched);
        })
    }

    /// Checks whether a timed Focus session has expired at `now_local_epoch` and turns it off
    /// cleanly (restoring followers and persisting the off state). Returns `true` when expired.
    pub fn reconcile_focus_at(&mut self, now_local_epoch: i64) -> bool {
        let mut cfg = self.focus_config();
        if !cfg.reconcile_at(now_local_epoch) {
            return false;
        }
        let turned_off = self.edit_focus("Focus ended", |c| {
            c.enabled = cfg.enabled;
            c.choice = cfg.choice;
            c.ends_at_epoch_secs = cfg.ends_at_epoch_secs;
        });
        if turned_off {
            self.status = "Focus ended.".into();
        }
        turned_off
    }

    /// Reconciles timed Focus against the current wall-clock time when known.
    pub fn reconcile_focus(&mut self) -> bool {
        self.local_epoch_secs()
            .is_some_and(|now_epoch| self.reconcile_focus_at(now_epoch))
    }

    /// Reconciles persisted Focus from `self.project` at explicit local epoch seconds (used on
    /// restart or opening a show). Keeps legacy files without an end active as
    /// [`FocusChoice::UntilTurnedOff`]. Returns `true` when Focus stayed active.
    pub fn hydrate_focus_at(&mut self, now_local_epoch: i64) -> bool {
        let mut focus_cfg = lumap_core::focus::read_focus_config(&self.project);
        if focus_cfg.reconcile_at(now_local_epoch) {
            lumap_core::focus::write_focus_config(&mut self.project, &focus_cfg);
            super::with_focus_mut(self.session_id, |st| {
                st.config = focus_cfg.clone();
                let _ = st.exit_focus();
            });
            self.keep_room_ambient();
            self.status = "Focus ended while lumap was closed.".into();
            return false;
        }
        let enable_focus = focus_cfg.enabled && !self.is_focus_active();
        super::with_focus_mut(self.session_id, |st| st.config = focus_cfg.clone());
        if enable_focus {
            let _ = self.set_focus_enabled(true);
        }
        focus_cfg.enabled
    }

    /// Plain-English Focus status line at `now_local_epoch`.
    #[must_use]
    pub fn focus_status_line_at(&self, now_local_epoch: i64) -> String {
        self.focus_config()
            .to_schedule()
            .status_line(now_local_epoch, self.quiet_hours())
    }

    /// Plain-English Focus status line using the current wall-clock time when known.
    #[must_use]
    pub fn focus_status_line(&self) -> String {
        match self.local_epoch_secs() {
            Some(now_epoch) => self.focus_status_line_at(now_epoch),
            None => self.focus_config().status_label().to_string(),
        }
    }

    /// Effective Focus duration choice when active (`None` when Focus is off).
    #[must_use]
    pub fn focus_choice(&self) -> Option<FocusChoice> {
        self.focus_config().effective_choice()
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::state::notify::WallToastOutcome;
    use lumap_core::focus::{read_focus_config, write_focus_config, FocusConfig};
    use lumap_core::focus_duration::{ONE_DAY_SECS, ONE_HOUR_SECS};
    use lumap_core::project::demo_project;
    use std::time::Instant;

    fn hms(day: i64, hour: i64, minute: i64) -> i64 {
        day * ONE_DAY_SECS + hour * ONE_HOUR_SECS + minute * 60
    }

    fn future_hms(hour: i64, minute: i64) -> i64 {
        let utc_days = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(100, |d| i64::try_from(d.as_secs() / 86_400).unwrap_or(100));
        hms(utc_days + 10, hour, minute)
    }

    #[test]
    fn focus_for_an_hour_ends_after_the_hour_and_survives_or_expires_across_restart() {
        let start = future_hms(14, 0);
        let mut e = Editor::new(demo_project(), None);
        assert!(e.turn_on_focus_for_at(FocusChoice::ForAnHour, start));
        assert!(e.is_focus_active());
        assert_eq!(e.focus_choice(), Some(FocusChoice::ForAnHour));
        assert_eq!(
            e.focus_config().ends_at_epoch_secs,
            Some(start + ONE_HOUR_SECS)
        );
        assert!(!e.reconcile_focus_at(start + ONE_HOUR_SECS - 1));
        assert!(e.is_focus_active());

        // Save and restart inside the hour: Focus stays on.
        let saved = e.project.to_toml().unwrap();
        let mut inside = Editor::new(lumap_core::Project::from_toml(&saved).unwrap(), None);
        assert!(inside.hydrate_focus_at(start + 1_800));
        assert!(inside.is_focus_active());
        assert!(inside
            .focus_status_line_at(start + 1_800)
            .contains("30 min left"));

        // Save and restart after the hour: Focus does not come back.
        let mut after = Editor::new(lumap_core::Project::from_toml(&saved).unwrap(), None);
        assert!(!after.hydrate_focus_at(start + ONE_HOUR_SECS + 60));
        assert!(!after.is_focus_active());
        assert!(!read_focus_config(&after.project).enabled);
        assert_eq!(
            after.focus_status_line_at(start + ONE_HOUR_SECS),
            "Room normal"
        );

        // Running session reconciles expiry cleanly at the deadline.
        assert!(e.reconcile_focus_at(start + ONE_HOUR_SECS));
        assert!(!e.is_focus_active());
        assert_eq!(e.focus_config().ends_at_epoch_secs, None);
    }

    #[test]
    fn legacy_file_with_focus_on_and_no_end_stays_on_until_turned_off() {
        let mut p = demo_project();
        p.extra.insert(
            lumap_core::focus::FOCUS_EXTRA_KEY.into(),
            toml::from_str("enabled = true\nfreeze_followers = true\n").unwrap(),
        );
        let mut e = Editor::new(p, None);
        assert!(e.hydrate_focus_at(hms(500, 12, 0)));
        assert!(e.is_focus_active());
        assert_eq!(e.focus_choice(), Some(FocusChoice::UntilTurnedOff));
        assert_eq!(e.focus_config().ends_at_epoch_secs, None);
        assert!(!e.reconcile_focus_at(hms(999, 23, 59)));
        assert!(e.is_focus_active());
    }

    #[test]
    fn safety_alerts_break_through_timed_focus() {
        let computer = tempfile::tempdir().unwrap();
        let mut p = demo_project();
        write_focus_config(&mut p, &FocusConfig::default());
        let mut e = Editor::new(p, None);
        e.use_this_computer_in(computer.path());
        assert!(e.set_safety_sources(&["Smoke alarm".into()]));
        let start = future_hms(22, 0);
        assert!(e.turn_on_focus_for_at(FocusChoice::UntilMorning, start));
        let now = Instant::now();
        assert_eq!(
            e.dispatch_wall_toast("Mail", "New message", [120, 120, 120], 2000, now),
            WallToastOutcome::CornerDot
        );
        assert_eq!(
            e.dispatch_wall_toast("Smoke alarm", "Check kitchen", [255, 60, 60], 2000, now),
            WallToastOutcome::Banner
        );
    }
}
