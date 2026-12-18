//! Transient run-only screen covering and privacy redaction rules.
//!
//! Covering screens on the wall is strictly a runtime safety state: it is never stored in
//! `.lumap.toml`, never undone by Ctrl+Z, survives blackout toggles unchanged, automatically
//! engages on workstation lock / UAC / sleep / user-switch, and throttles background capture
//! to 1 fps after ten minutes of continuous cover.

use std::collections::{BTreeMap, BTreeSet};

/// Continuous cover duration after which capture drops to 1 picture per second.
pub const COVER_IDLE_THROTTLE_SECS: f64 = 600.0;

/// Throttled capture rate while a screen has remained covered for >= 10 minutes.
pub const COVER_THROTTLED_FPS: f64 = 1.0;

/// Elapsed tick jump treated as system sleep/wake, triggering automatic cover.
pub const SLEEP_GAP_THRESHOLD_SECS: f64 = 15.0;

/// Plain-English refusal returned when OSC attempts to uncover screens (`/screens/cover 0`).
pub const OSC_UNCOVER_REFUSED: &str =
    "OSC cannot uncover screens: press Uncover on the computer or Full remote.";

/// Plain-English refusal returned when cues, rules, or MIDI attempt to uncover screens.
pub const AUTOMATION_UNCOVER_REFUSED: &str =
    "Cues, rules, MIDI, and OSC can cover screens, never uncover them.";

/// Plain-English refusal returned when non-Full phone roles attempt to uncover screens.
pub const ROLE_UNCOVER_REFUSED: &str = "Only the computer or the Full remote can uncover screens.";

/// Plain-English refusal when auto-covered by OS lock/UAC/sleep/user-switch and a remote asks to uncover.
pub const LOCKED_UNCOVER_REFUSED: &str =
    "Screens were covered when the computer locked or woke: press Uncover at the computer.";

/// Plain-English audio note shown before recording a wall that shows a screen.
pub const RECORDING_AUDIO_NOTE: &str =
    "Music of lumap is in the film, the sound of the window is not.";

/// Why lumap automatically covered every screen on the wall.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoverLockReason {
    /// The operating system workstation was locked.
    WorkstationLocked,
    /// A UAC / administrator secure desktop prompt appeared.
    UacSecureDesktop,
    /// The computer woke from sleep or hibernation.
    WakeFromSleep,
    /// The active OS user session changed.
    UserSwitch,
}

impl CoverLockReason {
    /// Plain-English reason shown in status/banners.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::WorkstationLocked => "computer locked",
            Self::UacSecureDesktop => "administrator prompt",
            Self::WakeFromSleep => "woke from sleep",
            Self::UserSwitch => "user switched",
        }
    }
}

/// Who asked to cover screen(s). Every role and automation source is permitted to cover.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoverActor {
    /// Local user at the computer (top bar, show mode, shortcut).
    Computer,
    /// Full phone remote.
    RemoteFull,
    /// Show phone remote.
    RemoteShow,
    /// Room phone remote.
    RemoteRoom,
    /// Guest phone remote.
    RemoteGuest,
    /// Game phone remote.
    RemoteGame,
    /// Show cue.
    Cue,
    /// Automation rule.
    Rule,
    /// MIDI binding.
    Midi,
    /// OSC message (`/screens/cover 1`).
    Osc,
    /// OS security/power event.
    SystemSecurity(CoverLockReason),
}

/// Who asked to uncover screen(s). Only Computer (and Full remote when not OS-locked) may uncover.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UncoverActor {
    /// Local user at the computer.
    Computer,
    /// Full phone remote.
    RemoteFull,
    /// Show phone remote (refused).
    RemoteShow,
    /// Room phone remote (refused).
    RemoteRoom,
    /// Guest phone remote (refused).
    RemoteGuest,
    /// Game phone remote (refused).
    RemoteGame,
    /// Show cue (refused).
    Cue,
    /// Automation rule (refused).
    Rule,
    /// MIDI binding (refused).
    Midi,
    /// OSC message (`/screens/cover 0`, refused).
    Osc,
}

/// Destination where a rendered picture of lumap's output is going.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PictureDestination {
    /// Live projector wall output on this computer.
    WallOutput,
    /// AI Companion inspection view.
    CompanionView,
    /// Lab screenshot endpoint (`/lab/projector/<id>.png`).
    LabPicture,
    /// Picture sent to an external assistant.
    AssistantImage,
    /// Small live wall thumbnail shown on a phone remote.
    PhoneMiniWall {
        /// True only when the requesting phone holds the `Full` role.
        is_full_remote: bool,
    },
    /// Thumbnail written to disk.
    DiskThumbnail,
}

/// Pre-recording warning shown when an uncovered screen is on the wall.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordingScreenNotice {
    /// Plain-English explanation including uncovered screen names and window-audio caveat.
    pub line: String,
    /// Button label that covers every screen first and then starts recording.
    pub cover_and_record_label: &'static str,
    /// Button label that starts recording with screens left uncovered.
    pub record_as_is_label: &'static str,
    /// Window audio caveat text.
    pub audio_note: &'static str,
}

/// Transient run-only state tracking covered screens and phone preview consent.
///
/// Intentionally does not implement `Serialize` / `Deserialize` so it can never be persisted
/// into `.lumap.toml`, and is mutated outside the undo `History` so Ctrl+Z never uncovers.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CoverScreensState {
    /// True when "Cover all" is active across every screen source.
    pub cover_all: bool,
    /// Specific screen source ids that are individually covered.
    pub covered_ids: BTreeSet<String>,
    /// Set when an OS security/power event engaged Cover all; cleared only when Computer uncovers.
    pub auto_locked_reason: Option<CoverLockReason>,
    /// Full-remote switch allowing uncovered screens in the phone mini-wall (defaults to false).
    pub show_screens_on_full_remote: bool,
    cover_all_since: Option<f64>,
    covered_since: BTreeMap<String, f64>,
    was_locked_or_secure: bool,
}

impl CoverScreensState {
    /// Creates a fresh uncovered runtime state with Full-remote screen preview off.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Covers every screen. Any actor may cover. Returns `true` if state changed.
    pub fn cover_all(&mut self, actor: CoverActor, now_secs: f64) -> bool {
        let mut changed = false;
        if !self.cover_all {
            self.cover_all = true;
            self.cover_all_since = Some(now_secs);
            changed = true;
        }
        if let CoverActor::SystemSecurity(reason) = actor {
            if self.auto_locked_reason != Some(reason) {
                self.auto_locked_reason = Some(reason);
                changed = true;
            }
        }
        changed
    }

    /// Covers a single screen source id. Returns `true` if it was not already individually covered.
    pub fn cover_screen(&mut self, screen_id: &str, now_secs: f64) -> bool {
        let inserted = self.covered_ids.insert(screen_id.to_string());
        if inserted {
            self.covered_since.insert(screen_id.to_string(), now_secs);
        }
        inserted
    }

    /// Checks whether `actor` is allowed to uncover right now, returning a plain-English error if not.
    pub fn authorize_uncover(&self, actor: UncoverActor) -> Result<(), String> {
        match actor {
            UncoverActor::Computer => Ok(()),
            UncoverActor::RemoteFull => {
                if self.auto_locked_reason.is_some() {
                    Err(LOCKED_UNCOVER_REFUSED.into())
                } else {
                    Ok(())
                }
            }
            UncoverActor::RemoteShow
            | UncoverActor::RemoteRoom
            | UncoverActor::RemoteGuest
            | UncoverActor::RemoteGame => Err(ROLE_UNCOVER_REFUSED.into()),
            UncoverActor::Osc => Err(OSC_UNCOVER_REFUSED.into()),
            UncoverActor::Cue | UncoverActor::Rule | UncoverActor::Midi => {
                Err(AUTOMATION_UNCOVER_REFUSED.into())
            }
        }
    }

    /// Uncovers every screen (including clearing individual screen covers and any auto-lock).
    pub fn uncover_all(&mut self, actor: UncoverActor) -> Result<bool, String> {
        self.authorize_uncover(actor)?;
        let changed =
            self.cover_all || !self.covered_ids.is_empty() || self.auto_locked_reason.is_some();
        self.cover_all = false;
        self.cover_all_since = None;
        self.covered_ids.clear();
        self.covered_since.clear();
        self.auto_locked_reason = None;
        Ok(changed)
    }

    /// Uncovers one screen source id. If `cover_all` is active, clears `cover_all` only for
    /// authorized actors while keeping other explicitly covered screens covered.
    pub fn uncover_screen(&mut self, screen_id: &str, actor: UncoverActor) -> Result<bool, String> {
        self.authorize_uncover(actor)?;
        let mut changed = self.covered_ids.remove(screen_id);
        self.covered_since.remove(screen_id);
        if self.cover_all {
            self.cover_all = false;
            self.cover_all_since = None;
            changed = true;
        }
        if actor == UncoverActor::Computer && self.auto_locked_reason.is_some() {
            self.auto_locked_reason = None;
            changed = true;
        }
        Ok(changed)
    }

    /// Handles `/screens/cover` from OSC (`1` covers, `0` is always refused with an explanation).
    pub fn handle_osc_cover(
        &mut self,
        cover: bool,
        screen_id: Option<&str>,
        now_secs: f64,
    ) -> Result<bool, String> {
        if !cover {
            return Err(OSC_UNCOVER_REFUSED.into());
        }
        Ok(match screen_id.map(str::trim).filter(|s| !s.is_empty()) {
            Some(id) => self.cover_screen(id, now_secs),
            None => self.cover_all(CoverActor::Osc, now_secs),
        })
    }

    /// True if `screen_id` should appear plain black on the wall right now.
    #[must_use]
    pub fn is_covered(&self, screen_id: &str) -> bool {
        self.cover_all || self.covered_ids.contains(screen_id)
    }

    /// True if any screen in `screen_ids` is currently covered.
    #[must_use]
    pub fn any_covered(&self, screen_ids: &[&str]) -> bool {
        self.cover_all || screen_ids.iter().any(|id| self.is_covered(id))
    }

    /// True if any screen in `screen_ids` is currently uncovered.
    #[must_use]
    pub fn any_uncovered(&self, screen_ids: &[&str]) -> bool {
        screen_ids.iter().any(|id| !self.is_covered(id))
    }

    /// Label for the one-press Cover/Uncover button in the top bar and show mode.
    ///
    /// Shows `"Cover all"` whenever at least one screen on the wall is uncovered, `"Uncover"` when
    /// screens exist and all are covered, or `None` when no screen is on the wall and none is covered.
    #[must_use]
    pub fn top_bar_button_label(&self, screen_ids_on_wall: &[&str]) -> Option<&'static str> {
        if screen_ids_on_wall.is_empty() {
            return self.cover_all.then_some("Uncover");
        }
        if self.any_uncovered(screen_ids_on_wall) {
            Some("Cover all")
        } else {
            Some("Uncover")
        }
    }

    /// Updates from the OS desktop security check. Covers all screens on entering a locked or
    /// secure desktop and stays covered after returning to the user desktop until Uncover.
    pub fn handle_desktop_locked_or_secure(
        &mut self,
        is_locked_or_secure: bool,
        reason: CoverLockReason,
        now_secs: f64,
    ) -> bool {
        let prev = self.was_locked_or_secure;
        self.was_locked_or_secure = is_locked_or_secure;
        if is_locked_or_secure && !prev {
            return self.cover_all(CoverActor::SystemSecurity(reason), now_secs);
        }
        false
    }

    /// Covers all screens if the elapsed frame delta indicates the computer slept and woke up.
    pub fn check_sleep_gap(&mut self, prev_tick_secs: f64, now_secs: f64) -> bool {
        if now_secs - prev_tick_secs >= SLEEP_GAP_THRESHOLD_SECS {
            return self.cover_all(
                CoverActor::SystemSecurity(CoverLockReason::WakeFromSleep),
                now_secs,
            );
        }
        false
    }

    /// Capture rate to run for `screen_id` while covered: keeps `normal_fps` for immediate
    /// uncover during the first 10 minutes, then drops to 1 fps.
    #[must_use]
    pub fn capture_fps(&self, screen_id: &str, normal_fps: f64, now_secs: f64) -> f64 {
        if !self.is_covered(screen_id) {
            return normal_fps;
        }
        let since = [
            self.cover_all_since,
            self.covered_since.get(screen_id).copied(),
        ]
        .into_iter()
        .flatten()
        .reduce(f64::min);
        match since {
            Some(t) if (now_secs - t) >= COVER_IDLE_THROTTLE_SECS => COVER_THROTTLED_FPS,
            _ => normal_fps,
        }
    }

    /// Returns `true` when `screen_id` must be replaced by a dark placeholder in `dest`.
    ///
    /// On the live wall output, only covered screens are blanked (plain black). In any picture
    /// leaving this computer, screens are always redacted as dark cards with their name, except
    /// the Full remote's mini-wall when `show_screens_on_full_remote` is explicitly enabled and
    /// the screen is uncovered.
    #[must_use]
    pub fn should_redact_screen(&self, screen_id: &str, dest: PictureDestination) -> bool {
        match dest {
            PictureDestination::WallOutput => self.is_covered(screen_id),
            PictureDestination::PhoneMiniWall {
                is_full_remote: true,
            } => self.is_covered(screen_id) || !self.show_screens_on_full_remote,
            PictureDestination::CompanionView
            | PictureDestination::LabPicture
            | PictureDestination::AssistantImage
            | PictureDestination::PhoneMiniWall {
                is_full_remote: false,
            }
            | PictureDestination::DiskThumbnail => true,
        }
    }

    /// Toggles the Full-remote screen preview switch (off by default).
    pub fn set_show_screens_on_full_remote(
        &mut self,
        is_full_remote: bool,
        enabled: bool,
    ) -> Result<(), String> {
        if !is_full_remote {
            return Err("Only the Full remote can view screen previews.".into());
        }
        self.show_screens_on_full_remote = enabled;
        Ok(())
    }
}

/// Note shown on a cue card when the cue targets a covered screen ("Film is covered").
#[must_use]
pub fn cue_card_cover_note(screen_name: &str, covered: bool) -> Option<String> {
    if !covered {
        return None;
    }
    let name = screen_name.trim();
    let label = if name.is_empty() { "Screen" } else { name };
    Some(format!("{label} is covered"))
}

/// Builds the pre-recording screen warning when any screen on the wall is uncovered.
#[must_use]
pub fn recording_screen_warning(uncovered_screen_names: &[&str]) -> Option<RecordingScreenNotice> {
    if uncovered_screen_names.is_empty() {
        return None;
    }
    let joined = uncovered_screen_names.join(", ");
    let count_phrase = crate::words::count(uncovered_screen_names.len(), "uncovered screen");
    Some(RecordingScreenNotice {
        line: format!(
            "The camera will record {count_phrase} on the wall ({joined}). {RECORDING_AUDIO_NOTE}"
        ),
        cover_and_record_label: "Cover and record",
        record_as_is_label: "Record as it is",
        audio_note: RECORDING_AUDIO_NOTE,
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn one_press_covers_all_and_role_gates_uncover() {
        let mut state = CoverScreensState::new();
        assert_eq!(state.top_bar_button_label(&["s1", "s2"]), Some("Cover all"));

        // Guest can cover; Guest, Show, Room, Game, Cue, Rule, MIDI, OSC cannot uncover.
        assert!(state.cover_all(CoverActor::RemoteGuest, 10.0));
        assert!(state.is_covered("s1") && state.is_covered("s2"));
        assert_eq!(state.top_bar_button_label(&["s1", "s2"]), Some("Uncover"));

        for denied in [
            UncoverActor::RemoteGuest,
            UncoverActor::RemoteShow,
            UncoverActor::RemoteRoom,
            UncoverActor::RemoteGame,
            UncoverActor::Cue,
            UncoverActor::Rule,
            UncoverActor::Midi,
            UncoverActor::Osc,
        ] {
            assert!(
                state.uncover_all(denied).is_err(),
                "{denied:?} must not uncover"
            );
            assert!(state.is_covered("s1"));
        }

        // OSC /screens/cover 0 is refused with an explanation; /screens/cover 1 covers.
        let osc_err = state.handle_osc_cover(false, None, 12.0).unwrap_err();
        assert!(osc_err.contains("OSC cannot uncover"));

        // Full remote and Computer can uncover when not OS-locked.
        assert!(state.uncover_all(UncoverActor::RemoteFull).unwrap());
        assert!(!state.is_covered("s1") && !state.is_covered("s2"));
    }

    #[test]
    fn lock_uac_sleep_and_user_switch_cover_and_require_computer_uncover() {
        let mut state = CoverScreensState::new();
        assert!(state.handle_desktop_locked_or_secure(
            true,
            CoverLockReason::WorkstationLocked,
            20.0
        ));
        assert!(state.is_covered("film"));
        // Returning from lock leaves screens covered!
        assert!(!state.handle_desktop_locked_or_secure(
            false,
            CoverLockReason::WorkstationLocked,
            30.0
        ));
        assert!(state.is_covered("film"));
        // Even Full remote cannot uncover an OS-locked cover; only Computer can.
        assert!(state.uncover_all(UncoverActor::RemoteFull).is_err());
        assert!(state.uncover_all(UncoverActor::Computer).unwrap());
        assert!(!state.is_covered("film"));

        // Sleep wake gap >= 15 s covers automatically.
        assert!(state.check_sleep_gap(100.0, 120.0));
        assert_eq!(
            state.auto_locked_reason,
            Some(CoverLockReason::WakeFromSleep)
        );
        assert!(state.is_covered("film"));
    }

    #[test]
    #[allow(clippy::float_cmp)]
    fn blackout_and_capture_throttle_and_redaction_destinations() {
        let mut state = CoverScreensState::new();
        state.cover_screen("film", 100.0);
        // Capture keeps running at 30 fps for 10 min, then drops to 1 fps.
        assert_eq!(state.capture_fps("film", 30.0, 200.0), 30.0);
        assert_eq!(state.capture_fps("film", 30.0, 700.0), 1.0);
        assert_eq!(state.capture_fps("other", 30.0, 700.0), 30.0);

        // Uncovered screen on wall is visible, but EVERY leaving-computer picture redacts it!
        assert!(!state.should_redact_screen("other", PictureDestination::WallOutput));
        for dest in [
            PictureDestination::CompanionView,
            PictureDestination::LabPicture,
            PictureDestination::AssistantImage,
            PictureDestination::DiskThumbnail,
            PictureDestination::PhoneMiniWall {
                is_full_remote: false,
            },
            PictureDestination::PhoneMiniWall {
                is_full_remote: true,
            },
        ] {
            assert!(state.should_redact_screen("other", dest), "{dest:?}");
        }

        // Full remote switch reveals uncovered screens only, never covered ones.
        assert!(state.set_show_screens_on_full_remote(false, true).is_err());
        state.set_show_screens_on_full_remote(true, true).unwrap();
        assert!(!state.should_redact_screen(
            "other",
            PictureDestination::PhoneMiniWall {
                is_full_remote: true
            }
        ));
        assert!(state.should_redact_screen(
            "film",
            PictureDestination::PhoneMiniWall {
                is_full_remote: true
            }
        ));
    }

    #[test]
    fn cue_note_and_recording_notice_match_wording() {
        assert_eq!(
            cue_card_cover_note("Film", true).as_deref(),
            Some("Film is covered")
        );
        assert_eq!(cue_card_cover_note("Film", false), None);

        let notice = recording_screen_warning(&["Film"]).unwrap();
        assert!(notice.line.contains("Film"));
        assert!(notice.line.contains(RECORDING_AUDIO_NOTE));
        assert_eq!(notice.cover_and_record_label, "Cover and record");
        assert_eq!(notice.record_as_is_label, "Record as it is");
        assert!(recording_screen_warning(&[]).is_none());
    }
}
