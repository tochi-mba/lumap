//! Persistent per-computer companion hush, go-away, and talk-policy state across restarts.
//!
//! Ensures that a companion told to be quiet or to go away remains so after lumap restarts:
//! - Stores hush expiry as wall-clock Unix epoch seconds (with date), never session seconds or
//!   time-of-day without a date.
//! - Prunes any hush whose end passed while lumap was closed so it never unexpectedly returns.
//! - Keeps *Go away* (`hidden_until_called`) across restarts until somebody calls it back.
//! - Keeps [`TalkPolicy`] in the same per-computer file (never inside a shared show file).
//! - Fails **quiet** if saved settings are corrupt or unreadable, so a broken file can never
//!   cause an unwanted spoken message.

use crate::companion::manners::TalkPolicy;
use serde::{Deserialize, Serialize};

/// Plain-English notice shown when saved companion settings could not be read and failed quiet.
pub const CORRUPT_QUIET_NOTE: &str =
    "Companion quiet settings could not be read, so the companion stayed quiet to be safe.";
/// Plain-English note shown while the companion is sent away across restarts.
pub const HIDDEN_NOTE: &str = "The companion is away until you call it back.";
/// Plain-English note shown while a timed hush is still active.
pub const HUSHED_NOTE: &str = "The companion is hushed for now.";
/// Plain-English label explaining that hush choices belong to this computer only.
pub const PER_COMPUTER_SCOPE_NOTE: &str =
    "Kept on this computer only; never sent inside a shared show.";

/// Persisted per-computer quiet/visibility/chattiness state for the companion.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CompanionHushState {
    /// Wall-clock Unix timestamp (seconds) when the current hush expires (`None` if not hushed).
    pub hush_until_unix_secs: Option<i64>,
    /// True after *Go away* until explicitly called back by the owner.
    pub hidden_until_called: bool,
    /// Per-computer talk policy kept alongside hush state.
    pub talk_policy: TalkPolicy,
    /// Runtime-only flag set when saved settings were unreadable or corrupt and failed quiet.
    #[serde(skip)]
    pub failed_quiet_on_read: bool,
}

impl Default for CompanionHushState {
    fn default() -> Self {
        Self::default_open()
    }
}

impl CompanionHushState {
    /// Fresh-computer default: visible, not hushed, speaks only when asked.
    #[must_use]
    pub const fn default_open() -> Self {
        Self {
            hush_until_unix_secs: None,
            hidden_until_called: false,
            talk_policy: TalkPolicy::OnlyWhenAsked,
            failed_quiet_on_read: false,
        }
    }

    /// Fail-quiet fallback used when saved settings cannot be read or parsed.
    #[must_use]
    pub const fn fail_quiet() -> Self {
        Self {
            hush_until_unix_secs: None,
            hidden_until_called: true,
            talk_policy: TalkPolicy::NeverSpeaks,
            failed_quiet_on_read: true,
        }
    }

    /// Starts or replaces a hush lasting `duration_secs` from `now_unix_secs`.
    pub fn hush_for_secs(&mut self, now_unix_secs: i64, duration_secs: u64) {
        let clamped = i64::try_from(duration_secs).unwrap_or(i64::MAX);
        self.hush_until_unix_secs = Some(now_unix_secs.saturating_add(clamped.max(1)));
    }

    /// Sends the companion away until [`Self::call_back`] is called.
    pub fn go_away(&mut self) {
        self.hidden_until_called = true;
    }

    /// Calls the companion back from *Go away*, an active hush, or a corrupt-file fail-quiet.
    pub fn call_back(&mut self) {
        self.hidden_until_called = false;
        self.hush_until_unix_secs = None;
        if self.failed_quiet_on_read {
            self.talk_policy = TalkPolicy::OnlyWhenAsked;
            self.failed_quiet_on_read = false;
        }
    }

    /// Updates the persisted per-computer [`TalkPolicy`].
    pub fn set_talk_policy(&mut self, policy: TalkPolicy) {
        self.talk_policy = policy;
        self.failed_quiet_on_read = false;
    }

    /// True while a timed hush has not yet expired at `now_unix_secs`.
    #[must_use]
    pub const fn is_hushed_at(&self, now_unix_secs: i64) -> bool {
        match self.hush_until_unix_secs {
            Some(until) => now_unix_secs < until,
            None => false,
        }
    }

    /// Clears a saved hush if its wall-clock end has already passed.
    ///
    /// Returns `true` when an expired hush was removed.
    pub fn prune_expired(&mut self, now_unix_secs: i64) -> bool {
        if let Some(until) = self.hush_until_unix_secs {
            if now_unix_secs >= until {
                self.hush_until_unix_secs = None;
                return true;
            }
        }
        false
    }

    /// Whole seconds remaining on the active hush (`0` when not hushed).
    #[must_use]
    pub fn remaining_hush_secs(&self, now_unix_secs: i64) -> u64 {
        let Some(until) = self.hush_until_unix_secs else {
            return 0;
        };
        let diff = until.saturating_sub(now_unix_secs);
        if diff <= 0 {
            0
        } else {
            u64::try_from(diff).unwrap_or(0)
        }
    }

    /// True when the companion may speak at `now_unix_secs` given whether a person asked first.
    #[must_use]
    pub const fn may_speak_at(&self, now_unix_secs: i64, invited: bool) -> bool {
        if self.hidden_until_called || self.is_hushed_at(now_unix_secs) {
            return false;
        }
        match self.talk_policy {
            TalkPolicy::NeverSpeaks => false,
            TalkPolicy::OnlyWhenAsked => invited,
            TalkPolicy::NowAndThen => true,
        }
    }

    /// Plain-English note explaining why the companion is currently quiet or hidden, if so.
    #[must_use]
    pub const fn status_note(&self, now_unix_secs: i64) -> Option<&'static str> {
        if self.failed_quiet_on_read {
            Some(CORRUPT_QUIET_NOTE)
        } else if self.hidden_until_called {
            Some(HIDDEN_NOTE)
        } else if self.is_hushed_at(now_unix_secs) {
            Some(HUSHED_NOTE)
        } else {
            None
        }
    }

    /// Serializes this per-computer state to TOML.
    ///
    /// # Errors
    ///
    /// Returns a TOML serialization error if formatting fails.
    pub fn to_toml(&self) -> Result<String, toml::ser::Error> {
        toml::to_string_pretty(self)
    }

    /// Parses saved TOML, prunes any expired hush, and fails **quiet** on malformed input.
    #[must_use]
    pub fn from_toml_fail_quiet(text: &str, now_unix_secs: i64) -> Self {
        match toml::from_str::<Self>(text) {
            Ok(mut state) => {
                state.failed_quiet_on_read = false;
                let _ = state.prune_expired(now_unix_secs);
                state
            }
            Err(_) => Self::fail_quiet(),
        }
    }

    /// Resolves an optional settings file read: `None` means fresh install,
    /// `Some(Ok(text))` parses fail-quiet and prunes expired hushes, and `Some(Err(_))` fails quiet.
    #[must_use]
    pub fn load_optional(read: Option<Result<&str, &str>>, now_unix_secs: i64) -> Self {
        match read {
            None => Self::default_open(),
            Some(Ok(text)) => Self::from_toml_fail_quiet(text, now_unix_secs),
            Some(Err(_)) => Self::fail_quiet(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hush_survives_restart_and_ends_on_exact_wall_clock_time() {
        let start = 1_766_800_000_i64;
        let mut before = CompanionHushState::default_open();
        before.hush_for_secs(start, 3600);
        let saved = before.to_toml().unwrap_or_else(|e| panic!("{e}"));

        // Restart 30 minutes later: still hushed.
        let mut after = CompanionHushState::from_toml_fail_quiet(&saved, start + 1800);
        assert!(after.is_hushed_at(start + 1800));
        assert_eq!(after.remaining_hush_secs(start + 1800), 1800);
        assert!(!after.may_speak_at(start + 1800, true));
        assert_eq!(after.status_note(start + 1800), Some(HUSHED_NOTE));

        // Exactly at expiry: hush ends cleanly.
        assert!(!after.is_hushed_at(start + 3600));
        assert!(after.prune_expired(start + 3600));
        assert!(after.hush_until_unix_secs.is_none());
        assert!(after.may_speak_at(start + 3600, true));
    }

    #[test]
    fn hush_that_ended_while_closed_does_not_come_back() {
        let start = 1_766_800_000_i64;
        let mut before = CompanionHushState::default_open();
        before.hush_for_secs(start, 600);
        let saved = before.to_toml().unwrap_or_else(|e| panic!("{e}"));

        // Restart two hours later: expired hush is pruned immediately on load.
        let after = CompanionHushState::from_toml_fail_quiet(&saved, start + 7200);
        assert!(after.hush_until_unix_secs.is_none());
        assert!(!after.is_hushed_at(start + 7200));
        assert!(after.may_speak_at(start + 7200, true));
    }

    #[test]
    fn go_away_stays_away_across_restarts_until_called_back() {
        let now = 1_766_800_000_i64;
        let mut before = CompanionHushState::default_open();
        before.go_away();
        let saved = before.to_toml().unwrap_or_else(|e| panic!("{e}"));

        let mut after = CompanionHushState::from_toml_fail_quiet(&saved, now + 86_400 * 30);
        assert!(after.hidden_until_called);
        assert!(!after.may_speak_at(now + 86_400 * 30, true));
        assert_eq!(after.status_note(now), Some(HIDDEN_NOTE));

        after.call_back();
        assert!(!after.hidden_until_called);
        assert!(after.may_speak_at(now, true));
        assert!(after.status_note(now).is_none());
    }

    #[test]
    fn talk_policy_round_trips_in_same_per_computer_file() {
        let now = 1_766_800_000_i64;
        let mut before = CompanionHushState::default_open();
        before.set_talk_policy(TalkPolicy::NowAndThen);
        let saved = before.to_toml().unwrap_or_else(|e| panic!("{e}"));

        let after = CompanionHushState::from_toml_fail_quiet(&saved, now);
        assert_eq!(after.talk_policy, TalkPolicy::NowAndThen);
        assert!(after.may_speak_at(now, false));
    }

    #[test]
    fn corrupt_or_unreadable_file_fails_quiet_and_call_back_recovers() {
        let now = 1_766_800_000_i64;
        let mut bad = CompanionHushState::from_toml_fail_quiet("talk_policy = [broken", now);
        assert!(bad.failed_quiet_on_read);
        assert!(bad.hidden_until_called);
        assert_eq!(bad.talk_policy, TalkPolicy::NeverSpeaks);
        assert!(!bad.may_speak_at(now, true));
        assert_eq!(bad.status_note(now), Some(CORRUPT_QUIET_NOTE));

        bad.call_back();
        assert!(!bad.failed_quiet_on_read);
        assert!(!bad.hidden_until_called);
        assert_eq!(bad.talk_policy, TalkPolicy::OnlyWhenAsked);

        let io_err = CompanionHushState::load_optional(Some(Err("denied")), now);
        assert!(io_err.failed_quiet_on_read);
        assert!(!io_err.may_speak_at(now, true));

        let fresh = CompanionHushState::load_optional(None, now);
        assert!(!fresh.failed_quiet_on_read);
        assert!(!fresh.hidden_until_called);
        assert_eq!(fresh.talk_policy, TalkPolicy::OnlyWhenAsked);
    }

    #[test]
    fn all_notes_have_no_em_dashes() {
        for note in [
            CORRUPT_QUIET_NOTE,
            HIDDEN_NOTE,
            HUSHED_NOTE,
            PER_COMPUTER_SCOPE_NOTE,
        ] {
            assert!(!note.contains('\u{2014}'));
        }
    }
}
