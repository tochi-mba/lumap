//! Computer-local restart Blackout mark and D6 crash-recovery prompt state.
//!
//! Blackout is something the room holds, never a part of a `.lumap.toml` show file.
//! To keep a room dark through a computer restart (`lumap show --start-up`), the mark lives
//! in `blackout-kept.toml` inside this computer's settings folder (beside `settings.toml`).
//! A mark older than 24 hours is never trusted silently: lumap holds black and asks first.
//!
//! Per Decision D6, after a crash or lost projector the wall holds black and lumap asks on
//! the laptop `"lumap closed during the show. Carry on from here (1:42)?"`. Enter carries on
//! at the clock; Escape stays here with black held.

use super::Editor;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

/// File name of the restart Blackout mark beside `settings.toml`.
pub const BLACKOUT_KEPT_FILE: &str = "blackout-kept.toml";
/// Marks older than 24 hours are not trusted silently; lumap asks instead.
pub const BLACKOUT_MAX_AGE_SECS: u64 = 24 * 60 * 60;
/// Plain-English line shown whenever Blackout is held.
pub const BLACKOUT_HELD_LINE: &str = "Blackout is on. Press B to bring the light back";
/// Plain-English prompt when a kept Blackout mark is older than 24 hours.
pub const BLACKOUT_STALE_PROMPT: &str =
    "Blackout was on over a day ago. Keep it dark? Press Enter to keep it dark or B to bring the light back.";

/// Computer-local mark recording that Blackout is held on this computer.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct BlackoutMark {
    /// True while Blackout is held.
    pub held: bool,
    /// Unix timestamp (seconds since 1970) when Blackout was turned on.
    pub since_unix: u64,
    /// Show path that was open when Blackout was turned on, if any (informational only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub show: Option<PathBuf>,
}

/// Outcome of inspecting a kept [`BlackoutMark`] at startup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlackoutRestore {
    /// No mark is kept (or `held` is false).
    None,
    /// Mark is within 24 hours: hold black and display [`BLACKOUT_HELD_LINE`].
    Held,
    /// Mark is older than 24 hours (or timestamp invalid/future): hold black and ask first.
    AskIfOld {
        /// Age in seconds (`u64::MAX` when the timestamp is missing or in the future).
        age_secs: u64,
    },
}

/// Pending D6 crash-recovery question waiting for Enter (*Carry on*) or Escape (*Stay here*).
#[derive(Debug, Clone, PartialEq)]
pub struct CrashRecovery {
    /// Cue id that was on the wall when lumap stopped.
    pub cue: Option<String>,
    /// Show clock in seconds when lumap stopped.
    pub clock_secs: Option<f64>,
    /// True when Blackout was already on before the crash (distinct from the crash hold).
    pub was_blackout: bool,
    /// Master brightness (`0.0..=1.0`) before the crash.
    pub master: Option<f64>,
    /// Laptop-only prompt shown to the operator.
    pub prompt: String,
}

#[derive(Debug, Default)]
struct Slot {
    persist_path: Option<PathBuf>,
    startup_checked: bool,
    stale_prompt: bool,
    pending_crash: Option<CrashRecovery>,
}

fn store() -> &'static Mutex<HashMap<u64, Slot>> {
    static STORE: OnceLock<Mutex<HashMap<u64, Slot>>> = OnceLock::new();
    STORE.get_or_init(|| Mutex::new(HashMap::new()))
}

pub(in crate::state) fn drop_session(session_id: u64) {
    if let Ok(mut guard) = store().lock() {
        guard.remove(&session_id);
    }
}

fn with_slot<R>(session_id: u64, f: impl FnOnce(&mut Slot) -> R) -> Option<R> {
    let mut map = store().lock().ok()?;
    Some(f(map.entry(session_id).or_default()))
}

/// Path to the computer-local `blackout-kept.toml` mark inside the config directory.
#[must_use]
pub fn blackout_kept_path() -> Option<PathBuf> {
    blackout_kept_path_in(std::env::var_os("LUMAP_CONFIG_DIR"))
}

/// [`blackout_kept_path`] with an explicit override directory for parallel tests.
#[must_use]
pub fn blackout_kept_path_in(override_dir: Option<OsString>) -> Option<PathBuf> {
    let settings = crate::settings::settings_path_in(override_dir)?;
    Some(settings.with_file_name(BLACKOUT_KEPT_FILE))
}

/// Atomically writes `mark` to `path` (`temp -> sync_all -> rename`).
pub fn save_blackout_mark_to(path: &Path, mark: &BlackoutMark) -> Result<(), String> {
    let text = toml::to_string_pretty(mark).map_err(|e| e.to_string())?;
    crate::settings::write_whole(path, &text)
}

/// Reads a [`BlackoutMark`] from `path`, returning `None` if missing, unreadable, or corrupt.
#[must_use]
pub fn load_blackout_mark_from(path: &Path) -> Option<BlackoutMark> {
    let text = std::fs::read_to_string(path).ok()?;
    toml::from_str::<BlackoutMark>(&text).ok()
}

/// Removes the restart Blackout mark at `path`, ignoring missing files.
pub fn clear_blackout_mark_at(path: &Path) {
    match std::fs::remove_file(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            log::warn!("cannot clear {}: {e}", path.display());
        }
        _ => {}
    }
}

/// Evaluates whether a kept [`BlackoutMark`] should be restored silently or asked about first.
#[must_use]
pub fn evaluate_blackout_mark(mark: Option<&BlackoutMark>, now_unix: u64) -> BlackoutRestore {
    let Some(mark) = mark.filter(|m| m.held) else {
        return BlackoutRestore::None;
    };
    if mark.since_unix == 0 || now_unix < mark.since_unix {
        return BlackoutRestore::AskIfOld { age_secs: u64::MAX };
    }
    let age_secs = now_unix - mark.since_unix;
    if age_secs > BLACKOUT_MAX_AGE_SECS {
        BlackoutRestore::AskIfOld { age_secs }
    } else {
        BlackoutRestore::Held
    }
}

impl Editor {
    fn blackout_mark_path(&self) -> Option<PathBuf> {
        let custom = store()
            .lock()
            .ok()
            .and_then(|map| map.get(&self.session_id)?.persist_path.clone());
        custom.or_else(blackout_kept_path)
    }

    /// Overrides the computer-local restart Blackout mark path (for isolated tests).
    pub fn set_blackout_persist_path(&mut self, path: PathBuf) {
        let _ = with_slot(self.session_id, |slot| slot.persist_path = Some(path));
    }

    /// Writes (`held = true`) or clears (`held = false`) the restart Blackout mark in computer
    /// settings. Never writes to `.lumap.toml`.
    pub fn record_blackout_mark(&self, held: bool, now_unix: u64) {
        let Some(path) = self.blackout_mark_path() else {
            return;
        };
        if !held {
            clear_blackout_mark_at(&path);
            return;
        }
        let mark = BlackoutMark {
            held: true,
            since_unix: now_unix,
            show: self.path.clone(),
        };
        if let Err(err) = save_blackout_mark_to(&path, &mark) {
            log::warn!("cannot save restart blackout mark: {err}");
        }
    }

    /// Syncs the restart Blackout mark with the current live `self.project.blackout` state.
    pub fn sync_blackout_mark(&self) {
        if self.project.blackout {
            self.record_blackout_mark(true, crate::recover::now_unix_secs());
            let _ = with_slot(self.session_id, |slot| slot.stale_prompt = false);
        } else {
            self.clear_blackout_mark();
        }
    }

    /// Clears the restart Blackout mark (called when lifting Blackout or on manual close).
    pub fn clear_blackout_mark(&self) {
        let _ = with_slot(self.session_id, |slot| slot.stale_prompt = false);
        if let Some(path) = self.blackout_mark_path() {
            clear_blackout_mark_at(&path);
        }
    }

    /// Marks the startup Blackout check as due once per session; returns `true` the first time.
    pub fn take_startup_blackout_check(&mut self) -> bool {
        with_slot(self.session_id, |slot| {
            let first = !slot.startup_checked;
            slot.startup_checked = true;
            first
        })
        .unwrap_or(false)
    }

    /// Restores a kept Blackout mark from this computer's settings folder without marking the
    /// show unsaved. Marks older than 24 hours hold black and ask instead of trusting silently.
    pub fn restore_blackout_from_computer(&mut self, now_unix: u64) -> BlackoutRestore {
        let Some(path) = self.blackout_mark_path() else {
            return BlackoutRestore::None;
        };
        self.restore_blackout_from(&path, now_unix)
    }

    /// [`Self::restore_blackout_from_computer`] reading from an explicit `path`.
    pub fn restore_blackout_from(&mut self, path: &Path, now_unix: u64) -> BlackoutRestore {
        let mark = load_blackout_mark_from(path);
        let outcome = evaluate_blackout_mark(mark.as_ref(), now_unix);
        match outcome {
            BlackoutRestore::None => {}
            BlackoutRestore::Held => {
                self.project.blackout = true;
                self.blackout_epoch = self.blackout_epoch.wrapping_add(1);
                self.blackout_seen = true;
                self.sync_music_mute();
                self.status = BLACKOUT_HELD_LINE.into();
                let _ = with_slot(self.session_id, |slot| slot.stale_prompt = false);
            }
            BlackoutRestore::AskIfOld { .. } => {
                // Never light a room silently while waiting for an answer; ask instead.
                self.project.blackout = true;
                self.blackout_epoch = self.blackout_epoch.wrapping_add(1);
                self.blackout_seen = true;
                self.sync_music_mute();
                self.status = BLACKOUT_STALE_PROMPT.into();
                let _ = with_slot(self.session_id, |slot| slot.stale_prompt = true);
            }
        }
        outcome
    }

    /// True while a kept Blackout mark older than 24 hours is waiting for an answer.
    #[must_use]
    pub fn stale_blackout_prompt_open(&self) -> bool {
        store()
            .lock()
            .ok()
            .and_then(|map| Some(map.get(&self.session_id)?.stale_prompt))
            .unwrap_or(false)
    }

    /// Answers a stale (>24 h) restart Blackout prompt: `keep_dark = true` refreshes the mark
    /// and keeps the wall black; `keep_dark = false` lifts Blackout and clears the mark.
    pub fn answer_stale_blackout(&mut self, keep_dark: bool, now_unix: u64) {
        let _ = with_slot(self.session_id, |slot| slot.stale_prompt = false);
        if keep_dark {
            self.project.blackout = true;
            self.blackout_epoch = self.blackout_epoch.wrapping_add(1);
            self.blackout_seen = true;
            self.record_blackout_mark(true, now_unix);
            self.status = BLACKOUT_HELD_LINE.into();
        } else {
            self.project.blackout = false;
            self.blackout_epoch = self.blackout_epoch.wrapping_add(1);
            self.blackout_seen = false;
            self.clear_blackout_mark();
            self.status = "Blackout lifted.".into();
        }
        self.sync_music_mute();
        self.remote_dirty = true;
        self.invalidate_frame_scenes();
    }

    /// If an older show file opened with `blackout = true`, keeps it dark and says so in plain
    /// words (opening must never light a wall that was dark; the next save drops the field).
    pub fn note_old_file_blackout(&mut self) {
        if self.project.blackout && !self.status.contains(BLACKOUT_HELD_LINE) {
            self.status = if self.status.is_empty() || self.status == "ready" {
                BLACKOUT_HELD_LINE.into()
            } else {
                format!(
                    "{}. {BLACKOUT_HELD_LINE}",
                    self.status.trim_end_matches('.')
                )
            };
        }
    }

    /// Current elapsed show clock in seconds, if a show is running, paused, or recently stopped.
    #[must_use]
    pub fn current_show_clock(&self, now: f64) -> Option<f64> {
        self.transport(now)
            .or_else(|| self.stopped_transport())
            .map(|t| t.elapsed)
            .filter(|s| s.is_finite() && *s >= 0.0)
    }

    /// Holds black after a crash or lost projector and asks on the laptop whether to carry on
    /// from the show clock (Decision D6). Never alters `self.dirty` or goes live by itself.
    pub fn offer_crash_recovery(
        &mut self,
        cue: Option<String>,
        clock_secs: Option<f64>,
        was_blackout: bool,
        master: Option<f64>,
    ) {
        let prompt = crate::recover::recovery_prompt(clock_secs);
        self.project.blackout = true;
        self.blackout_epoch = self.blackout_epoch.wrapping_add(1);
        self.blackout_seen = true;
        self.sync_music_mute();
        self.status.clone_from(&prompt);
        let _ = with_slot(self.session_id, |slot| {
            slot.pending_crash = Some(CrashRecovery {
                cue,
                clock_secs: clock_secs.filter(|s| s.is_finite() && *s >= 0.0),
                was_blackout,
                master: master.filter(|m| m.is_finite()).map(|m| m.clamp(0.0, 1.0)),
                prompt,
            });
        });
        self.remote_dirty = true;
        self.invalidate_frame_scenes();
    }

    /// Returns the pending D6 crash-recovery prompt, if any.
    #[must_use]
    pub fn pending_crash_recovery(&self) -> Option<CrashRecovery> {
        store()
            .lock()
            .ok()?
            .get(&self.session_id)?
            .pending_crash
            .clone()
    }

    /// Accepts the D6 crash-recovery prompt (Enter / *Carry on*): resumes at the saved clock
    /// instead of restarting the cue from its beginning. If Blackout was already on before the
    /// crash, Blackout stays on; otherwise the crash-hold blackout is lifted.
    pub fn accept_crash_recovery(&mut self, now: f64) -> bool {
        let rec = with_slot(self.session_id, |slot| slot.pending_crash.take()).flatten();
        let Some(rec) = rec else {
            return false;
        };
        if let Some(master) = rec.master {
            self.project.master = master;
        }
        if !rec.was_blackout {
            self.project.blackout = false;
            self.blackout_epoch = self.blackout_epoch.wrapping_add(1);
            self.blackout_seen = false;
            self.clear_blackout_mark();
        }
        if let Some(clock_secs) = rec.clock_secs {
            self.put_cues_at(clock_secs, now);
            self.apply_fade_pub(now);
            if rec.was_blackout {
                // An older cue may carry `/show/blackout = false`; never lift a pre-crash Blackout.
                self.project.blackout = true;
            }
            self.status = format!(
                "Carrying on from {}.",
                lumap_core::soundtrack::clock(clock_secs)
            );
        } else if let Some(cue) = rec.cue {
            let idx = self.project.cues.iter().position(|c| c.id == cue);
            if rec.was_blackout {
                if let Some(i) = idx {
                    self.selected_cue = Some(i);
                    self.cues.current = Some(i);
                }
            } else {
                self.cue_go_id(&cue, now);
            }
            self.status = "Carrying on.".into();
        } else {
            self.status = "Carrying on.".into();
        }
        self.sync_music_mute();
        self.remote_dirty = true;
        self.invalidate_frame_scenes();
        true
    }

    /// Declines the D6 crash-recovery prompt (Escape / *Stay here*): keeps the wall black and
    /// does not resume playback or go live.
    pub fn decline_crash_recovery(&mut self) -> bool {
        let had = with_slot(self.session_id, |slot| slot.pending_crash.take())
            .flatten()
            .is_some();
        if !had {
            return false;
        }
        self.project.blackout = true;
        self.blackout_epoch = self.blackout_epoch.wrapping_add(1);
        self.blackout_seen = true;
        self.sync_music_mute();
        self.status = format!("Staying here. {BLACKOUT_HELD_LINE}");
        self.remote_dirty = true;
        self.invalidate_frame_scenes();
        true
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::cues::Cue;
    use lumap_core::params::ParamValue;
    use lumap_core::project::demo_project;

    #[test]
    fn restart_blackout_mark_persists_expires_after_24h_and_clears() {
        let dir = tempfile::tempdir().unwrap();
        let mark_path = blackout_kept_path_in(Some(dir.path().as_os_str().to_owned())).unwrap();
        assert_eq!(mark_path, dir.path().join(BLACKOUT_KEPT_FILE));

        let mut e = Editor::new(demo_project(), None);
        e.set_blackout_persist_path(mark_path.clone());
        let t0 = 1_700_000_000;

        // Turning blackout on writes computer-local mark.
        e.record_blackout_mark(true, t0);
        let loaded = load_blackout_mark_from(&mark_path).unwrap();
        assert!(loaded.held);
        assert_eq!(loaded.since_unix, t0);

        // Within 24 hours: restores silently with wall black and plain line.
        let mut restarted = Editor::new(demo_project(), None);
        restarted.set_blackout_persist_path(mark_path.clone());
        assert_eq!(
            restarted.restore_blackout_from_computer(t0 + BLACKOUT_MAX_AGE_SECS),
            BlackoutRestore::Held
        );
        assert!(restarted.project.blackout);
        assert!(!restarted.dirty);
        assert_eq!(restarted.status, BLACKOUT_HELD_LINE);
        assert!(!restarted.stale_blackout_prompt_open());

        // Older than 24 hours: holds black and asks instead of trusting silently.
        let mut stale = Editor::new(demo_project(), None);
        stale.set_blackout_persist_path(mark_path.clone());
        let outcome = stale.restore_blackout_from_computer(t0 + BLACKOUT_MAX_AGE_SECS + 1);
        assert!(matches!(
            outcome,
            BlackoutRestore::AskIfOld { age_secs: 86_401 }
        ));
        assert!(stale.project.blackout);
        assert!(stale.stale_blackout_prompt_open());
        assert_eq!(stale.status, BLACKOUT_STALE_PROMPT);

        // Answering "do not keep dark" lifts blackout and clears the mark.
        stale.answer_stale_blackout(false, t0 + BLACKOUT_MAX_AGE_SECS + 2);
        assert!(!stale.project.blackout);
        assert!(!stale.stale_blackout_prompt_open());
        assert!(!mark_path.exists());

        // Clearing directly (manual close / lifting Blackout) removes the mark.
        e.record_blackout_mark(true, t0);
        assert!(mark_path.exists());
        e.clear_blackout_mark();
        assert!(!mark_path.exists());

        // Restart with cleared mark leaves the wall lit.
        let mut clean = Editor::new(demo_project(), None);
        clean.set_blackout_persist_path(mark_path);
        assert_eq!(
            clean.restore_blackout_from_computer(t0 + 60),
            BlackoutRestore::None
        );
        assert!(!clean.project.blackout);
    }

    #[test]
    fn old_file_with_blackout_true_opens_dark_and_says_how_to_lift_it() {
        let dir = tempfile::tempdir().unwrap();
        let show = dir.path().join("old.lumap.toml");
        let mut p = demo_project();
        let text = format!("blackout = true\n{}", p.to_toml().unwrap());
        std::fs::write(&show, &text).unwrap();

        let mut e = Editor::open(&show).unwrap();
        assert!(e.project.blackout, "old file must still open dark");
        e.note_old_file_blackout();
        assert!(e.status.contains(BLACKOUT_HELD_LINE));

        // Next save drops blackout from the file forever.
        e.save().unwrap();
        let saved = std::fs::read_to_string(&show).unwrap();
        assert!(
            !saved.contains("blackout"),
            "saved file must drop blackout: {saved}"
        );
        p.blackout = false;
        assert!(!p.to_toml().unwrap().contains("blackout"));
    }

    #[test]
    fn crash_recovery_holds_black_prompts_with_clock_and_resumes_at_clock() {
        let mut p = demo_project();
        p.cues = vec![
            Cue {
                id: "c1".into(),
                name: "Intro".into(),
                fade_seconds: 0.0,
                follow_seconds: Some(60.0),
                wait_for_go: false,
                role: None,
                values: [(
                    "/surface/logo/opacity".to_string(),
                    ParamValue::Number(0.25),
                )]
                .into(),
            },
            Cue {
                id: "c2".into(),
                name: "Middle".into(),
                fade_seconds: 0.0,
                follow_seconds: Some(60.0),
                wait_for_go: false,
                role: None,
                values: [(
                    "/surface/logo/opacity".to_string(),
                    ParamValue::Number(0.75),
                )]
                .into(),
            },
        ];
        let mut e = Editor::new(p, None);
        e.enter_show_mode();
        e.offer_crash_recovery(Some("c2".into()), Some(102.0), false, Some(0.8));
        assert!(e.project.blackout, "crash recovery must hold black");
        assert_eq!(
            e.status,
            "lumap closed during the show. Carry on from here (1:42)?"
        );
        assert!(e.pending_crash_recovery().is_some());

        // Declining keeps black held and does not resume.
        let mut declined = Editor::new(demo_project(), None);
        declined.offer_crash_recovery(Some("c1".into()), Some(42.0), false, None);
        assert!(declined.decline_crash_recovery());
        assert!(declined.project.blackout);
        assert!(declined.pending_crash_recovery().is_none());

        // Accepting lifts crash-hold black and resumes at 1:42 (inside c2, not c1 start!).
        assert!(e.accept_crash_recovery(10.0));
        assert!(!e.project.blackout);
        assert!((e.project.master - 0.8).abs() < 1e-9);
        assert_eq!(e.cues.current, Some(1), "must resume in c2 at 1:42");
        assert_eq!(e.status, "Carrying on from 1:42.");
        assert!(e.pending_crash_recovery().is_none());
    }
}
