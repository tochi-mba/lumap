//! Focus / Do Not Disturb configuration and state restoration.
//!
//! When Focus is active, reactive follower surfaces hold calmly in place, automatic companion
//! speech and piece chimes stay silent, and non-safety wall banners downgrade to a calm
//! low-contrast corner indicator dot. Safety alerts stay visible: a notification is one only
//! when it comes from a source the owner marked as one ([`FocusConfig::safety_sources`]), never
//! because of its words. Turning Focus off restores the prior state cleanly without jarring jumps.

use crate::focus_duration::{FocusChoice, FocusSchedule};
use crate::project::Project;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Key under `Project::extra` for persisted Focus / Do Not Disturb settings (no schema bump).
pub const FOCUS_EXTRA_KEY: &str = "focus";

/// Reads [`FocusConfig`] from `project.extra`, falling back to defaults when absent.
#[must_use]
pub fn read_focus_config(project: &Project) -> FocusConfig {
    project
        .extra
        .get(FOCUS_EXTRA_KEY)
        .and_then(|v| v.clone().try_into().ok())
        .unwrap_or_default()
}

/// Persists `cfg` into `project.extra`, removing the key cleanly when empty/default.
pub fn write_focus_config(project: &mut Project, cfg: &FocusConfig) {
    if cfg.is_empty() {
        project.extra.remove(FOCUS_EXTRA_KEY);
    } else if let Ok(v) = toml::Value::try_from(cfg) {
        project.extra.insert(FOCUS_EXTRA_KEY.into(), v);
    }
}

/// Persisted Focus / Do Not Disturb settings (embedded with `#[serde(default)]`, no schema bump).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
#[allow(clippy::struct_excessive_bools)]
pub struct FocusConfig {
    /// Master Focus / Do Not Disturb switch.
    pub enabled: bool,
    /// Hold non-pinned follower surfaces calmly on their current wall while tracking continues.
    #[serde(default = "default_true")]
    pub freeze_followers: bool,
    /// Silence automatic companion TTS while Focus is active.
    #[serde(default = "default_true")]
    pub mute_companion_voice: bool,
    /// Silence ambient piece chimes and reactive sound cues while Focus is active.
    #[serde(default = "default_true")]
    pub mute_piece_chimes: bool,
    /// Replace casual `WallToast` popups with a low-contrast corner indicator dot.
    #[serde(default = "default_true")]
    pub soften_wall_toasts: bool,
    /// Optional chosen Focus duration (absent on older show files, where `enabled = true`
    /// continues to mean [`FocusChoice::UntilTurnedOff`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub choice: Option<FocusChoice>,
    /// Optional wall-clock expiry in local epoch seconds (`None` means until turned off).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ends_at_epoch_secs: Option<i64>,
    /// The sources the owner marked as safety: the topics or app names a smoke alarm, a carbon
    /// monoxide sensor or the doorbell sends its notifications under. Only a notification from
    /// one of these counts as a safety alert (it breaks through Focus and *Keep personal on
    /// phone*); what a notification says never makes it one. The list is this computer's: it is
    /// read from an older show's file only to ask the person about it, and never written there
    /// (see [`crate::private_parts`]).
    #[serde(default, skip_serializing)]
    pub safety_sources: Vec<String>,
}

const fn default_true() -> bool {
    true
}

impl Default for FocusConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            freeze_followers: true,
            mute_companion_voice: true,
            mute_piece_chimes: true,
            soften_wall_toasts: true,
            choice: None,
            ends_at_epoch_secs: None,
            safety_sources: Vec::new(),
        }
    }
}

impl FocusConfig {
    /// True when untouched (can be omitted from `.lumap.toml`).
    #[must_use]
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// Plain-English status pill text for the Ambient card and phone remote.
    #[must_use]
    pub const fn status_label(&self) -> &'static str {
        if self.enabled {
            "Focus active"
        } else {
            "Room normal"
        }
    }

    /// Projects this config onto a [`FocusSchedule`] for deadline and recovery checks.
    #[must_use]
    pub const fn to_schedule(&self) -> FocusSchedule {
        FocusSchedule {
            enabled: self.enabled,
            choice: self.choice,
            ends_at_epoch_secs: self.ends_at_epoch_secs,
        }
    }

    /// Copies the schedule's enabled/choice/deadline fields back onto this config.
    pub fn apply_schedule(&mut self, schedule: &FocusSchedule) {
        self.enabled = schedule.enabled;
        self.choice = schedule.choice;
        self.ends_at_epoch_secs = schedule.ends_at_epoch_secs;
    }

    /// Effective Focus duration choice (legacy files without an end mean
    /// [`FocusChoice::UntilTurnedOff`]).
    #[must_use]
    pub const fn effective_choice(&self) -> Option<FocusChoice> {
        self.to_schedule().effective_choice()
    }

    /// True when Focus is still active at wall-clock `now_local_epoch`.
    #[must_use]
    pub const fn is_active_at(&self, now_local_epoch: i64) -> bool {
        self.to_schedule().is_active_at(now_local_epoch)
    }

    /// Reconciles persisted Focus state at `now_local_epoch`.
    ///
    /// Returns `true` when Focus had expired and was turned off cleanly.
    pub fn reconcile_at(&mut self, now_local_epoch: i64) -> bool {
        let mut sched = self.to_schedule();
        if sched.reconcile_at(now_local_epoch) {
            self.apply_schedule(&sched);
            true
        } else {
            false
        }
    }

    /// True when non-pinned follower surface swaps should pause.
    #[must_use]
    pub const fn should_freeze_followers(&self) -> bool {
        self.enabled && self.freeze_followers
    }

    /// True when automatic companion spoken voice (TTS) should be muted.
    #[must_use]
    pub const fn should_mute_companion_voice(&self) -> bool {
        self.enabled && self.mute_companion_voice
    }

    /// True when ambient piece chimes should be muted.
    #[must_use]
    pub const fn should_mute_piece_chimes(&self) -> bool {
        self.enabled && self.mute_piece_chimes
    }

    /// True when TTS and/or piece chimes are silenced by Focus.
    #[must_use]
    pub const fn should_mute_chimes_and_voice(&self) -> bool {
        self.enabled && (self.mute_companion_voice || self.mute_piece_chimes)
    }

    /// True when a `WallToast` banner should downgrade to a calm corner indicator dot.
    ///
    /// Critical safety warnings (`is_safety_warning == true`) are never downgraded.
    #[must_use]
    pub const fn should_downgrade_toast(&self, is_safety_warning: bool) -> bool {
        self.enabled && self.soften_wall_toasts && !is_safety_warning
    }

    /// True when a notification from `source` (the topic or app it came under) is a safety
    /// alert: the owner marked that source in [`Self::safety_sources`]. A notification's title
    /// and body are never read here, so no wording can put a personal message on the wall.
    #[must_use]
    pub fn is_safety_source(&self, source: &str) -> bool {
        let source = source.trim();
        !source.is_empty()
            && self
                .safety_sources
                .iter()
                .any(|s| s.trim().eq_ignore_ascii_case(source))
    }

    /// Reads a comma-separated list of safety sources as the owner typed it.
    #[must_use]
    pub fn parse_safety_sources(text: &str) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for part in text.split(',').map(str::trim).filter(|p| !p.is_empty()) {
            if !out.iter().any(|o| o.eq_ignore_ascii_case(part)) {
                out.push(part.to_string());
            }
        }
        out
    }
}

/// Low-contrast corner indicator dot state replacing a casual `WallToast` during Focus.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SoftToastIndicator {
    /// Short summary of the softened notification (shown on hover or status readout).
    pub summary: String,
    /// Accent colour muted by the renderer into a low-contrast corner dot.
    pub accent: [u8; 3],
    /// Number of casual toasts softened since entering Focus or last clearing.
    pub count: u64,
}

/// Snapshot of pre-Focus runtime state so exiting Focus restores the room smoothly.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct FocusRestoreSnapshot {
    /// Session clock timestamp when Focus was entered.
    pub captured_at_secs: f64,
    /// Non-pinned follower slot ids mapped to the wall surface they were frozen on.
    pub follower_surfaces: BTreeMap<String, Option<String>>,
    /// Pre-Focus `companion.speak_audio` flag if captured.
    pub companion_speak_audio: Option<bool>,
    /// Pre-Focus `ambient.sound` flag if captured.
    pub ambient_sound: Option<bool>,
}

/// Runtime Focus / Do Not Disturb state combining persisted settings and restoration state.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct FocusState {
    /// Active Focus configuration flags.
    pub config: FocusConfig,
    /// Pre-Focus snapshot captured on entry and cleared on exit.
    pub restore: Option<FocusRestoreSnapshot>,
    /// Active corner indicator dot when casual wall toasts were downgraded.
    pub soft_toast: Option<SoftToastIndicator>,
    /// Total number of casual wall toasts downgraded while Focus is active.
    pub downgraded_toast_count: u64,
}

impl FocusState {
    /// Creates a [`FocusState`] from `config`.
    #[must_use]
    pub fn new(config: FocusConfig) -> Self {
        Self {
            config,
            restore: None,
            soft_toast: None,
            downgraded_toast_count: 0,
        }
    }

    /// True when Focus / Do Not Disturb is active.
    #[must_use]
    pub const fn is_active(&self) -> bool {
        self.config.enabled
    }

    /// Plain-English status pill text (`"Focus active"` / `"Room normal"`).
    #[must_use]
    pub const fn status_label(&self) -> &'static str {
        self.config.status_label()
    }

    /// True when non-pinned follower surface swaps should pause.
    #[must_use]
    pub const fn should_freeze_followers(&self) -> bool {
        self.config.should_freeze_followers()
    }

    /// True when automatic companion TTS should be muted.
    #[must_use]
    pub const fn should_mute_companion_voice(&self) -> bool {
        self.config.should_mute_companion_voice()
    }

    /// True when ambient piece chimes should be muted.
    #[must_use]
    pub const fn should_mute_piece_chimes(&self) -> bool {
        self.config.should_mute_piece_chimes()
    }

    /// True when TTS and/or piece chimes are silenced by Focus.
    #[must_use]
    pub const fn should_mute_chimes_and_voice(&self) -> bool {
        self.config.should_mute_chimes_and_voice()
    }

    /// True when a `WallToast` should downgrade to a calm corner indicator dot.
    #[must_use]
    pub const fn should_downgrade_toast(&self, is_safety_warning: bool) -> bool {
        self.config.should_downgrade_toast(is_safety_warning)
    }

    /// Enters Focus mode and captures pre-Focus state if not already captured.
    pub fn enter_focus(
        &mut self,
        now_secs: f64,
        follower_surfaces: BTreeMap<String, Option<String>>,
        companion_speak_audio: Option<bool>,
        ambient_sound: Option<bool>,
    ) {
        self.config.enabled = true;
        if self.restore.is_none() {
            self.restore = Some(FocusRestoreSnapshot {
                captured_at_secs: now_secs,
                follower_surfaces,
                companion_speak_audio,
                ambient_sound,
            });
        }
    }

    /// Exits Focus mode, clears softened toast dots, and returns the snapshot to restore.
    pub fn exit_focus(&mut self) -> Option<FocusRestoreSnapshot> {
        self.config.enabled = false;
        self.soft_toast = None;
        self.downgraded_toast_count = 0;
        self.restore.take()
    }

    /// Records a casual `WallToast` downgraded to a calm low-contrast corner indicator dot.
    pub fn record_soft_toast(&mut self, summary: impl Into<String>, accent: [u8; 3]) {
        self.downgraded_toast_count = self.downgraded_toast_count.saturating_add(1);
        self.soft_toast = Some(SoftToastIndicator {
            summary: summary.into(),
            accent,
            count: self.downgraded_toast_count,
        });
    }

    /// Clears any active corner indicator dot.
    pub fn clear_soft_toast(&mut self) {
        self.soft_toast = None;
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn defaults_and_partial_toml_roundtrip_without_schema_bump() {
        let cfg = FocusConfig::default();
        assert!(!cfg.enabled);
        assert!(cfg.freeze_followers);
        assert!(cfg.mute_companion_voice);
        assert!(cfg.mute_piece_chimes);
        assert!(cfg.soften_wall_toasts);
        assert!(cfg.is_empty());
        assert_eq!(cfg.status_label(), "Room normal");

        // Partial TOML with only `enabled = true` preserves true defaults for sub-options.
        let parsed: FocusConfig = toml::from_str("enabled = true\n").unwrap();
        assert!(parsed.enabled);
        assert!(parsed.freeze_followers);
        assert!(parsed.mute_companion_voice);
        assert!(parsed.mute_piece_chimes);
        assert!(parsed.soften_wall_toasts);
        assert_eq!(parsed.status_label(), "Focus active");
        assert!(!parsed.is_empty());

        let encoded = toml::to_string(&parsed).unwrap();
        let back: FocusConfig = toml::from_str(&encoded).unwrap();
        assert_eq!(back, parsed);
    }

    #[test]
    fn helpers_gate_followers_voice_chimes_and_toasts_accurately() {
        let mut cfg = FocusConfig::default();
        assert!(!cfg.should_freeze_followers());
        assert!(!cfg.should_mute_chimes_and_voice());
        assert!(!cfg.should_downgrade_toast(false));
        assert!(!cfg.should_downgrade_toast(true));

        cfg.enabled = true;
        assert!(cfg.should_freeze_followers());
        assert!(cfg.should_mute_companion_voice());
        assert!(cfg.should_mute_piece_chimes());
        assert!(cfg.should_mute_chimes_and_voice());
        assert!(cfg.should_downgrade_toast(false));
        assert!(!cfg.should_downgrade_toast(true));

        cfg.freeze_followers = false;
        assert!(!cfg.should_freeze_followers());

        cfg.mute_companion_voice = false;
        assert!(!cfg.should_mute_companion_voice());
        assert!(cfg.should_mute_piece_chimes());
        assert!(cfg.should_mute_chimes_and_voice());

        cfg.mute_piece_chimes = false;
        assert!(!cfg.should_mute_chimes_and_voice());
    }

    #[test]
    fn enter_and_exit_focus_preserves_original_restore_snapshot() {
        let mut st = FocusState::default();
        let mut map = BTreeMap::new();
        map.insert("primary".into(), Some("wall_a".into()));
        st.enter_focus(12.0, map, Some(true), Some(true));
        assert!(st.is_active());
        assert!(st.should_freeze_followers());

        // Second enter call does not clobber pre-Focus restore state.
        let mut other = BTreeMap::new();
        other.insert("primary".into(), Some("wall_b".into()));
        st.enter_focus(20.0, other, Some(false), Some(false));
        assert!((st.restore.as_ref().unwrap().captured_at_secs - 12.0).abs() < 1e-6);
        assert_eq!(
            st.restore.as_ref().unwrap().follower_surfaces["primary"].as_deref(),
            Some("wall_a")
        );

        st.record_soft_toast("New mail", [100, 180, 255]);
        assert_eq!(st.downgraded_toast_count, 1);
        assert!(st.soft_toast.is_some());

        let restored = st.exit_focus().unwrap();
        assert!((restored.captured_at_secs - 12.0).abs() < 1e-6);
        assert!(!st.is_active());
        assert!(st.restore.is_none());
        assert!(st.soft_toast.is_none());
        assert_eq!(st.downgraded_toast_count, 0);
    }

    #[test]
    fn safety_is_decided_by_the_marked_source_never_by_the_words() {
        let mut cfg = FocusConfig::default();
        // Nothing is marked: nothing is a safety alert, whatever it says.
        assert!(!cfg.is_safety_source("alarm"));
        assert!(!cfg.is_safety_source("Bank"));
        cfg.safety_sources =
            FocusConfig::parse_safety_sources(" Smoke alarm, doorbell,, DOORBELL ");
        assert_eq!(cfg.safety_sources, vec!["Smoke alarm", "doorbell"]);
        assert!(cfg.is_safety_source("smoke alarm"));
        assert!(cfg.is_safety_source(" Doorbell "));
        assert!(!cfg.is_safety_source(""));
        // Words such as security code or urgent never make a source a safety one.
        assert!(!cfg.is_safety_source("security"));
        assert!(!cfg.is_safety_source("Messages"));
        let encoded = toml::to_string(&cfg).unwrap();
        let back: FocusConfig = toml::from_str(&encoded).unwrap();
        assert_eq!(back, FocusConfig::default(), "the list is never written");
        assert!(!encoded.contains("safety_sources"));
    }

    #[test]
    fn legacy_enabled_config_without_end_stays_until_turned_off() {
        let mut cfg: FocusConfig = toml::from_str("enabled = true\n").unwrap();
        assert_eq!(cfg.choice, None);
        assert_eq!(cfg.ends_at_epoch_secs, None);
        assert_eq!(cfg.effective_choice(), Some(FocusChoice::UntilTurnedOff));
        assert!(cfg.is_active_at(99_999_999));
        assert!(!cfg.reconcile_at(99_999_999));
        assert!(cfg.enabled);
    }
}
