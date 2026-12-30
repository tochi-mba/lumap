//! Coming back when a live show is stuck: the guard, and what it would come back with.

use super::LumapApp;
use crate::watchdog::Watchdog;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;

impl LumapApp {
    /// Has lumap start again when a frame is stuck for `seconds`, or during a live show for
    /// [`crate::watchdog::LIVE_LIMIT`] when nothing else was asked for.
    pub(super) fn guard(&mut self, seconds: Option<f64>) {
        let seconds = seconds.filter(|s| s.is_finite() && *s > 0.0);
        self.guard_always = seconds.is_some();
        let limit = seconds.map_or(crate::watchdog::LIVE_LIMIT, Duration::from_secs_f64);
        self.stuck_guard = Some(Watchdog::guard(
            self.heartbeat.clone(),
            limit,
            Arc::clone(&self.guard_armed),
            crate::recover::after_stuck,
        ));
    }

    /// Notes what is open, for lumap to come back with when it has to start itself again.
    pub(super) fn note_what_is_open(&mut self) {
        if self.editor.take_startup_blackout_check() {
            if let Some(launch_rec) = crate::recover::take_launch_recovery() {
                if launch_rec.show {
                    self.editor.offer_crash_recovery(
                        launch_rec.cue,
                        launch_rec.clock,
                        launch_rec.blackout,
                        launch_rec.master,
                    );
                }
            } else {
                self.editor.note_old_file_blackout();
                self.editor
                    .restore_blackout_from_computer(crate::recover::now_unix_secs());
            }
        }
        let show = self.editor.show_mode;
        self.guard_armed.store(
            self.stuck_guard.is_some() && (show || self.guard_always),
            Ordering::Relaxed,
        );
        // A party's show is in no file: after a restart the show that waits behind it opens.
        if self.editor.party_on() {
            return;
        }
        let cue = self.editor.cue_on_the_wall();
        let clock = show
            .then(|| {
                self.editor
                    .current_show_clock(self.editor.sources.time())
                    .map(f64::floor)
            })
            .flatten();
        // Pressed live, Blackout and Master are in no file: a restart has to be told them.
        let blackout = self.editor.project.blackout;
        let master = self.editor.project.master;
        let same = self.last_resume.as_ref().is_some_and(|last| {
            last.project == self.editor.path
                && last.windows == self.editor.open_outputs
                && last.show == show
                && last.cue.as_deref() == cue
                && last.clock.map(f64::to_bits) == clock.map(f64::to_bits)
                && last.blackout == blackout
                && last.master.map(f64::to_bits) == Some(master.to_bits())
        });
        if !same {
            let resume = crate::recover::Resume {
                project: self.editor.path.clone(),
                windows: self.editor.open_outputs.clone(),
                show,
                cue: cue.map(str::to_string),
                clock,
                blackout,
                master: Some(master),
                stuck: None,
            };
            self.last_resume = Some(resume.clone());
            crate::recover::note(resume);
        }
        self.record_last_night(false);
    }

    /// Saves the periodic (60 s) or clean-close `LastNight` snapshot when not on the untouched demo.
    pub(super) fn record_last_night(&mut self, on_close: bool) {
        if on_close {
            // Manual close clears the computer-local restart Blackout mark.
            self.editor.clear_blackout_mark();
        }
        let Some(path) = crate::recover::last_night_path() else {
            return;
        };
        let ws = match self.panels.workspace {
            super::panels::shell::Workspace::Rig => crate::recover::LastWorkspace::Rig,
            super::panels::shell::Workspace::Design => crate::recover::LastWorkspace::Design,
            super::panels::shell::Workspace::Ambient => crate::recover::LastWorkspace::Ambient,
            super::panels::shell::Workspace::Interactive => {
                crate::recover::LastWorkspace::Interactive
            }
            super::panels::shell::Workspace::Perform => crate::recover::LastWorkspace::Perform,
        };
        let Some(snap) = crate::recover::LastNightRecorder::capture(
            &self.editor,
            ws,
            crate::recover::now_unix_secs(),
        ) else {
            return;
        };
        let res = if on_close {
            self.last_night.record_on_close(&snap, &path)
        } else {
            self.last_night
                .record_if_due(&snap, std::time::Instant::now(), &path)
        };
        if let Err(err) = res {
            log::warn!("last night snapshot skipped: {err}");
        }
    }
}
