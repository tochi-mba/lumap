//! Privacy-safe listening, hold-to-talk, wake-name, and helper-gating state machine for the
//! AI Companion's local ears.
//!
//! Pure Rust with no audio I/O, no subprocess spawning, and no disk retention. Complements
//! [`crate::companion::privacy::PrivacyTier`] and [`crate::mic_status`] without duplicating
//! either one. Design rules carried from `todo/companion-real-ears.md`:
//!
//! - **Gate before spawning:** [`evaluate_helper_policy`] decides whether the ear helper may
//!   run before anything starts. Private tier, muted, disabled, no microphone, or live-show
//!   disallowed always returns [`HelperDecision::Stop`].
//! - **Stamp the sound, not the text:** hold-to-talk keeps audio spanning
//!   [`HOLD_PRE_ROLL_SECS`] (0.3 s) before press to [`HOLD_POST_ROLL_SECS`] (0.5 s) after
//!   release, so transcripts arriving after release still count.
//! - **Echo deafening:** deaf while speaking and for [`SPEAKING_TAIL_DEAF_SECS`] (0.3 s) after,
//!   so the companion never answers itself.
//! - **Wake by companion name:** accepts the companion's current name anywhere in the first
//!   [`WAKE_MAX_WORDS`] (3) words; name alone opens a [`FOLLOWUP_WINDOW_SECS`] (6 s) window.
//! - **Follow-up window:** after asking a question, listens [`FOLLOWUP_WINDOW_SECS`] (6 s) for
//!   the answer.
//! - **Nothing kept:** audio is never written to disk; unmatched utterances discard at once.

use crate::companion::privacy::PrivacyTier;

/// Seconds before a hold-to-talk press whose audio still counts.
pub const HOLD_PRE_ROLL_SECS: f64 = 0.3;
/// Seconds after a hold-to-talk release whose audio still counts.
pub const HOLD_POST_ROLL_SECS: f64 = 0.5;
/// Seconds the ears stay deaf after the companion finishes speaking.
pub const SPEAKING_TAIL_DEAF_SECS: f64 = 0.3;
/// Duration (seconds) to listen after the wake name alone or after asking a question.
pub const FOLLOWUP_WINDOW_SECS: f64 = 6.0;
/// Maximum number of leading words checked for the companion's wake name.
pub const WAKE_MAX_WORDS: usize = 3;
/// How long the `"Heard: ..."` confirmation line stays on the card (seconds).
pub const HEARD_BANNER_SECS: f64 = 3.0;
/// Maximum number of recent hold-to-talk windows retained in memory for late transcripts.
const MAX_HOLD_WINDOWS: usize = 8;

/// Plain-English privacy guarantee shown on the card and in the guide.
pub const PRIVACY_LINE: &str =
    "Sound is turned into words on this computer and then thrown away. No recording is kept.";
/// Notice shown beside the optional wake-name mode.
pub const WAKE_ON_NOTICE: &str = "The microphone is on while this is on. Nothing is kept or sent.";
/// Plain recovery line when no microphone is available.
pub const NO_MIC_MESSAGE: &str = "lumap found no microphone. Plug one in, or type instead.";
/// Plain notice when a slow laptop drops down to the smaller local model.
pub const TOO_SLOW_MESSAGE: &str =
    "This computer is too slow to listen while a show plays. Using the smaller model.";
/// Plain wall line when speech was not understood.
pub const DID_NOT_CATCH_MESSAGE: &str = "I did not catch that";

/// User's chosen listening mode for the companion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ListeningMode {
    /// Microphone stays closed.
    DoNotListen,
    /// Listen only while holding the Talk button, key, or controller button (default).
    #[default]
    HoldToTalk,
    /// Continuously check spoken audio for the companion's name (off by default).
    WakeName,
}

impl ListeningMode {
    /// Plain-English label matching the card choices.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::DoNotListen => "Do not listen",
            Self::HoldToTalk => "Hold a button to talk",
            Self::WakeName => "Listen for its name",
        }
    }
}

/// Inputs checked before starting or stopping the local ear helper process.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "These flags describe independent conditions."
)]
pub struct EarsPolicyInput {
    /// Companion privacy tier from `companion::privacy`.
    pub tier: PrivacyTier,
    /// Chosen listening mode.
    pub mode: ListeningMode,
    /// True when the companion microphone toggle is enabled.
    pub ears_enabled: bool,
    /// True when the user muted microphones.
    pub muted: bool,
    /// True when at least one microphone device is present.
    pub has_microphone: bool,
    /// True when a live show is currently running.
    pub in_live_show: bool,
    /// True when the owner permitted the companion to listen during live shows.
    pub allowed_in_shows: bool,
}

/// Why the ear helper process must stay stopped or be terminated.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HelperStopReason {
    /// Ears toggle is off.
    Disabled,
    /// User chose *Do not listen*.
    ModeOff,
    /// Microphone is muted.
    Muted,
    /// Active privacy tier forbids opening the microphone (e.g. Private).
    TierForbidsMic,
    /// Wake-name mode requires a tier that permits passive wake listening (`Open`).
    TierForbidsWakeName,
    /// No microphone hardware is present.
    NoMicrophone,
    /// Live show is running and owner did not allow companion listening in shows.
    DisallowedInLiveShow,
}

impl HelperStopReason {
    /// Plain-English explanation for the companion card.
    #[must_use]
    pub const fn message(self) -> &'static str {
        match self {
            Self::Disabled => "Listening is turned off.",
            Self::ModeOff => "Set to do not listen.",
            Self::Muted => "Microphone is muted.",
            Self::TierForbidsMic => "Private mode keeps the microphone off.",
            Self::TierForbidsWakeName => "Switch to Open room to listen for its name.",
            Self::NoMicrophone => NO_MIC_MESSAGE,
            Self::DisallowedInLiveShow => "Listening is paused during this live show.",
        }
    }
}

/// Gating verdict returned by [`evaluate_helper_policy`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HelperDecision {
    /// Safe to start or keep running the helper in the given mode.
    Run {
        /// Active listening mode for the helper.
        mode: ListeningMode,
    },
    /// Must not start the helper; stop it immediately if already running.
    Stop {
        /// Why the helper may not run.
        reason: HelperStopReason,
    },
}

/// Audio-clock time span attached to a partial or final transcript.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AudioSpan {
    /// When the spoken audio began (seconds on the audio clock).
    pub start_secs: f64,
    /// When the spoken audio ended (seconds on the audio clock).
    pub end_secs: f64,
}

impl AudioSpan {
    /// Constructs a valid span with `start_secs <= end_secs`, returning `None` for non-finite
    /// or inverted ranges.
    #[must_use]
    pub fn new(start_secs: f64, end_secs: f64) -> Option<Self> {
        if !start_secs.is_finite() || !end_secs.is_finite() || end_secs < start_secs {
            return None;
        }
        Some(Self {
            start_secs,
            end_secs,
        })
    }

    /// True when two spans overlap (inclusive of endpoints).
    #[must_use]
    pub fn overlaps(self, other: Self) -> bool {
        self.start_secs <= other.end_secs && other.start_secs <= self.end_secs
    }
}

/// One hold-to-talk press window stamped on the audio clock (with pre- and post-roll).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HoldWindow {
    /// Exact moment the button was pressed (audio clock seconds).
    pub press_secs: f64,
    /// Exact moment the button was released, or `None` while still held.
    pub release_secs: Option<f64>,
}

impl HoldWindow {
    /// Effective acceptance span extending [`HOLD_PRE_ROLL_SECS`] before press and
    /// [`HOLD_POST_ROLL_SECS`] after release (or `f64::INFINITY` while held).
    #[must_use]
    pub fn acceptance_span(self) -> AudioSpan {
        let start = (self.press_secs - HOLD_PRE_ROLL_SECS).max(0.0);
        let end = match self.release_secs {
            Some(rel) => rel + HOLD_POST_ROLL_SECS,
            None => f64::INFINITY,
        };
        AudioSpan {
            start_secs: start,
            end_secs: end,
        }
    }
}

/// Result of checking a transcript's leading words against the companion's current name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WakeMatch {
    /// Name did not appear in the first [`WAKE_MAX_WORDS`] words.
    None,
    /// Name appeared with no command afterward (look up and open 6 s follow-up window).
    NameOnly,
    /// Name appeared followed by a spoken command.
    Command(String),
}

/// Why an utterance was accepted or discarded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UtteranceDecision {
    /// Deliver the cleaned command text to the companion.
    Accept {
        /// Utterance text with any leading wake phrase removed.
        text: String,
    },
    /// Companion heard only its own name: look up and open the 6 s follow-up window.
    WakeOnly,
    /// Discard immediately without storing or acting on the text.
    Discard {
        /// Why the utterance was ignored.
        reason: DiscardReason,
    },
}

/// Reason an incoming utterance was discarded immediately.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DiscardReason {
    /// Policy does not currently allow listening.
    HelperStopped,
    /// Empty or whitespace-only text.
    EmptyText,
    /// Invalid or non-finite audio timestamp.
    BadTimestamp,
    /// Spoken while the companion was speaking (or within [`SPEAKING_TAIL_DEAF_SECS`]).
    EchoDeaf,
    /// In hold-to-talk mode, audio did not overlap any held window (with pre/post roll).
    OutsideHoldWindow,
    /// In wake-name mode, the companion's name was not in the first three words.
    MissingWakeName,
}

/// Events emitted by the local `lumap-ears` helper (matching its JSON-lines protocol concepts).
#[derive(Debug, Clone, PartialEq)]
pub enum EarEvent {
    /// Helper opened the microphone stream.
    Open,
    /// Helper closed the microphone stream.
    Close,
    /// Live partial transcript (display only, never persisted).
    Partial {
        /// Recognized text so far.
        text: String,
        /// Audio-clock span for the partial utterance.
        audio: AudioSpan,
    },
    /// Final transcript ready for [`CompanionEarsState::filter_utterance`].
    Final {
        /// Recognized text.
        text: String,
        /// Audio-clock span for the final utterance.
        audio: AudioSpan,
    },
    /// Current microphone RMS level (`0.0..=1.0`) for UI level meter.
    Level {
        /// Normalized loudness level.
        rms: f32,
    },
    /// Helper reported an error string.
    Error {
        /// Plain error message.
        message: String,
    },
}

/// Stateful privacy-safe coordinator for hold-to-talk, wake name, echo deafening, and
/// follow-up listening windows.
#[derive(Debug, Clone)]
pub struct CompanionEarsState {
    companion_name: String,
    hold_windows: Vec<HoldWindow>,
    speaking_now: bool,
    speaking_ended_secs: Option<f64>,
    followup_until_secs: Option<f64>,
    last_heard: Option<(String, f64)>,
    level: f32,
    helper_open: bool,
}

impl CompanionEarsState {
    /// Creates a new state tracker bound to the companion's current display name.
    #[must_use]
    pub fn new(companion_name: impl Into<String>) -> Self {
        Self {
            companion_name: companion_name.into(),
            hold_windows: Vec::with_capacity(MAX_HOLD_WINDOWS),
            speaking_now: false,
            speaking_ended_secs: None,
            followup_until_secs: None,
            last_heard: None,
            level: 0.0,
            helper_open: false,
        }
    }

    /// Updates the companion's name so renaming immediately updates the wake word.
    pub fn set_companion_name(&mut self, name: impl Into<String>) {
        self.companion_name = name.into();
    }

    /// Current companion wake name.
    #[must_use]
    pub fn companion_name(&self) -> &str {
        &self.companion_name
    }

    /// Records the start of a hold-to-talk press at `audio_now_secs`.
    pub fn press_hold(&mut self, audio_now_secs: f64) {
        if !audio_now_secs.is_finite() {
            return;
        }
        if let Some(last) = self.hold_windows.last() {
            if last.release_secs.is_none() {
                return;
            }
        }
        if self.hold_windows.len() >= MAX_HOLD_WINDOWS {
            let _ = self.hold_windows.remove(0);
        }
        self.hold_windows.push(HoldWindow {
            press_secs: audio_now_secs.max(0.0),
            release_secs: None,
        });
    }

    /// Records the release of an active hold-to-talk press at `audio_now_secs`.
    pub fn release_hold(&mut self, audio_now_secs: f64) {
        if !audio_now_secs.is_finite() {
            return;
        }
        if let Some(last) = self.hold_windows.last_mut() {
            if last.release_secs.is_none() {
                last.release_secs = Some(audio_now_secs.max(last.press_secs));
            }
        }
    }

    /// Marks the companion as speaking or finished speaking for echo deafening.
    pub fn set_speaking(&mut self, speaking: bool, audio_now_secs: f64) {
        if self.speaking_now && !speaking && audio_now_secs.is_finite() {
            self.speaking_ended_secs = Some(audio_now_secs.max(0.0));
        }
        self.speaking_now = speaking;
    }

    /// Opens a [`FOLLOWUP_WINDOW_SECS`] (6 s) window after asking a question or waking on name.
    pub fn open_followup_window(&mut self, audio_now_secs: f64) {
        if audio_now_secs.is_finite() {
            self.followup_until_secs = Some(audio_now_secs.max(0.0) + FOLLOWUP_WINDOW_SECS);
        }
    }

    /// True when the companion is currently deaf (speaking or within [`SPEAKING_TAIL_DEAF_SECS`]).
    #[must_use]
    pub fn is_deaf_at(&self, audio_secs: f64) -> bool {
        if self.speaking_now {
            return true;
        }
        match self.speaking_ended_secs {
            Some(ended) if audio_secs.is_finite() => {
                audio_secs >= ended && audio_secs <= ended + SPEAKING_TAIL_DEAF_SECS
            }
            _ => false,
        }
    }

    /// True when the follow-up window is active at `audio_secs`.
    #[must_use]
    pub fn in_followup_at(&self, audio_secs: f64) -> bool {
        match self.followup_until_secs {
            Some(until) if audio_secs.is_finite() => audio_secs <= until,
            _ => false,
        }
    }

    /// True when the talk button is currently held down.
    #[must_use]
    pub fn is_hold_active(&self) -> bool {
        self.hold_windows
            .last()
            .is_some_and(|w| w.release_secs.is_none())
    }

    /// True when the helper reported its microphone stream open.
    #[must_use]
    pub const fn is_helper_open(&self) -> bool {
        self.helper_open
    }

    /// Normalized live microphone level (`0.0..=1.0`).
    #[must_use]
    pub const fn level(&self) -> f32 {
        self.level
    }

    /// Returns the `"Heard: <text>"` line if still inside [`HEARD_BANNER_SECS`].
    #[must_use]
    pub fn heard_banner(&self, audio_now_secs: f64) -> Option<String> {
        let (text, until) = self.last_heard.as_ref()?;
        if audio_now_secs.is_finite() && audio_now_secs <= *until {
            Some(format!("Heard: {text}"))
        } else {
            None
        }
    }

    /// Updates stream/level state from a helper [`EarEvent`] and filters final transcripts.
    pub fn handle_event(
        &mut self,
        policy: &EarsPolicyInput,
        event: EarEvent,
    ) -> Option<UtteranceDecision> {
        match event {
            EarEvent::Open => {
                self.helper_open =
                    matches!(evaluate_helper_policy(policy), HelperDecision::Run { .. });
                None
            }
            EarEvent::Close | EarEvent::Error { .. } => {
                self.helper_open = false;
                self.level = 0.0;
                None
            }
            EarEvent::Level { rms } => {
                self.level = if rms.is_finite() {
                    rms.clamp(0.0, 1.0)
                } else {
                    0.0
                };
                None
            }
            EarEvent::Partial { .. } => None,
            EarEvent::Final { text, audio } => Some(self.filter_utterance(policy, &text, audio)),
        }
    }

    /// Decides whether a final transcript with audio span `audio` should be accepted, wake
    /// for follow-up, or be discarded immediately.
    pub fn filter_utterance(
        &mut self,
        policy: &EarsPolicyInput,
        text: &str,
        audio: AudioSpan,
    ) -> UtteranceDecision {
        let HelperDecision::Run { mode } = evaluate_helper_policy(policy) else {
            return UtteranceDecision::Discard {
                reason: DiscardReason::HelperStopped,
            };
        };
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return UtteranceDecision::Discard {
                reason: DiscardReason::EmptyText,
            };
        }
        if !audio.start_secs.is_finite() || !audio.end_secs.is_finite() {
            return UtteranceDecision::Discard {
                reason: DiscardReason::BadTimestamp,
            };
        }
        if self.is_deaf_at(audio.start_secs) || self.is_deaf_at(audio.end_secs) {
            return UtteranceDecision::Discard {
                reason: DiscardReason::EchoDeaf,
            };
        }

        if self.in_followup_at(audio.start_secs) {
            self.followup_until_secs = None;
            self.last_heard = Some((trimmed.to_owned(), audio.end_secs + HEARD_BANNER_SECS));
            return UtteranceDecision::Accept {
                text: trimmed.to_owned(),
            };
        }

        match mode {
            ListeningMode::DoNotListen => UtteranceDecision::Discard {
                reason: DiscardReason::HelperStopped,
            },
            ListeningMode::HoldToTalk => {
                let matched = self
                    .hold_windows
                    .iter()
                    .any(|w| w.acceptance_span().overlaps(audio));
                if matched {
                    self.last_heard =
                        Some((trimmed.to_owned(), audio.end_secs + HEARD_BANNER_SECS));
                    UtteranceDecision::Accept {
                        text: trimmed.to_owned(),
                    }
                } else {
                    UtteranceDecision::Discard {
                        reason: DiscardReason::OutsideHoldWindow,
                    }
                }
            }
            ListeningMode::WakeName => match match_wake_name(trimmed, &self.companion_name) {
                WakeMatch::None => UtteranceDecision::Discard {
                    reason: DiscardReason::MissingWakeName,
                },
                WakeMatch::NameOnly => {
                    self.open_followup_window(audio.end_secs);
                    UtteranceDecision::WakeOnly
                }
                WakeMatch::Command(cmd) => {
                    self.last_heard = Some((cmd.clone(), audio.end_secs + HEARD_BANNER_SECS));
                    UtteranceDecision::Accept { text: cmd }
                }
            },
        }
    }
}

/// Decides whether the local ear helper process may start or must stop right now.
#[must_use]
pub const fn evaluate_helper_policy(input: &EarsPolicyInput) -> HelperDecision {
    if !input.ears_enabled {
        return HelperDecision::Stop {
            reason: HelperStopReason::Disabled,
        };
    }
    if matches!(input.mode, ListeningMode::DoNotListen) {
        return HelperDecision::Stop {
            reason: HelperStopReason::ModeOff,
        };
    }
    if input.muted {
        return HelperDecision::Stop {
            reason: HelperStopReason::Muted,
        };
    }
    if !input.tier.allows_mic() {
        return HelperDecision::Stop {
            reason: HelperStopReason::TierForbidsMic,
        };
    }
    if matches!(input.mode, ListeningMode::WakeName) && !input.tier.allows_wake_word() {
        return HelperDecision::Stop {
            reason: HelperStopReason::TierForbidsWakeName,
        };
    }
    if !input.has_microphone {
        return HelperDecision::Stop {
            reason: HelperStopReason::NoMicrophone,
        };
    }
    if input.in_live_show && !input.allowed_in_shows {
        return HelperDecision::Stop {
            reason: HelperStopReason::DisallowedInLiveShow,
        };
    }
    HelperDecision::Run { mode: input.mode }
}

/// Matches `companion_name` case-insensitively inside the first [`WAKE_MAX_WORDS`] words of
/// `transcript`, stripping leading filler words and punctuation around the name.
#[must_use]
pub fn match_wake_name(transcript: &str, companion_name: &str) -> WakeMatch {
    let target = normalize_token(companion_name);
    if target.is_empty() {
        return WakeMatch::None;
    }
    let words: Vec<&str> = transcript.split_whitespace().collect();
    let limit = words.len().min(WAKE_MAX_WORDS);
    for (idx, word) in words[..limit].iter().enumerate() {
        if normalize_token(word) == target {
            let rest = words[idx + 1..]
                .join(" ")
                .trim_matches(|c: char| c.is_ascii_punctuation() || c.is_whitespace())
                .to_owned();
            if rest.is_empty() {
                return WakeMatch::NameOnly;
            }
            return WakeMatch::Command(rest);
        }
    }
    WakeMatch::None
}

fn normalize_token(raw: &str) -> String {
    raw.trim_matches(|c: char| !c.is_alphanumeric())
        .to_ascii_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn policy(tier: PrivacyTier, mode: ListeningMode) -> EarsPolicyInput {
        EarsPolicyInput {
            tier,
            mode,
            ears_enabled: true,
            muted: false,
            has_microphone: true,
            in_live_show: false,
            allowed_in_shows: true,
        }
    }

    #[test]
    fn private_muted_missing_mic_and_show_rules_stop_helper() {
        assert_eq!(
            evaluate_helper_policy(&policy(PrivacyTier::Private, ListeningMode::HoldToTalk)),
            HelperDecision::Stop {
                reason: HelperStopReason::TierForbidsMic
            }
        );
        assert_eq!(
            evaluate_helper_policy(&policy(PrivacyTier::AskFirst, ListeningMode::WakeName)),
            HelperDecision::Stop {
                reason: HelperStopReason::TierForbidsWakeName
            }
        );
        let mut muted = policy(PrivacyTier::AskFirst, ListeningMode::HoldToTalk);
        muted.muted = true;
        assert_eq!(
            evaluate_helper_policy(&muted),
            HelperDecision::Stop {
                reason: HelperStopReason::Muted
            }
        );
        let mut no_mic = policy(PrivacyTier::AskFirst, ListeningMode::HoldToTalk);
        no_mic.has_microphone = false;
        assert_eq!(
            evaluate_helper_policy(&no_mic),
            HelperDecision::Stop {
                reason: HelperStopReason::NoMicrophone
            }
        );
        let mut live = policy(PrivacyTier::AskFirst, ListeningMode::HoldToTalk);
        live.in_live_show = true;
        live.allowed_in_shows = false;
        assert_eq!(
            evaluate_helper_policy(&live),
            HelperDecision::Stop {
                reason: HelperStopReason::DisallowedInLiveShow
            }
        );
    }

    #[test]
    fn late_transcript_after_release_counts_by_sound_timestamp() {
        let mut state = CompanionEarsState::new("Nova");
        let pol = policy(PrivacyTier::AskFirst, ListeningMode::HoldToTalk);

        state.press_hold(10.0);
        state.release_hold(11.2);
        assert!(!state.is_hold_active());

        // Audio started 0.2 s before press (inside 0.3 s pre-roll) and finished before release.
        let inside = AudioSpan {
            start_secs: 9.8,
            end_secs: 11.1,
        };
        let decision = state.filter_utterance(&pol, "dim the room", inside);
        assert_eq!(
            decision,
            UtteranceDecision::Accept {
                text: "dim the room".to_owned()
            }
        );
        assert_eq!(
            state.heard_banner(13.0).as_deref(),
            Some("Heard: dim the room")
        );
        assert!(state.heard_banner(15.0).is_none());

        // Audio well after post-roll is discarded.
        let outside = AudioSpan {
            start_secs: 12.5,
            end_secs: 13.0,
        };
        assert_eq!(
            state.filter_utterance(&pol, "turn off", outside),
            UtteranceDecision::Discard {
                reason: DiscardReason::OutsideHoldWindow
            }
        );
    }

    #[test]
    fn wake_name_accepts_first_three_words_name_only_and_renaming() {
        let mut state = CompanionEarsState::new("Nova");
        let pol = policy(PrivacyTier::Open, ListeningMode::WakeName);

        assert_eq!(
            match_wake_name("Hey Nova, dim the room", "Nova"),
            WakeMatch::Command("dim the room".to_owned())
        );
        assert_eq!(
            match_wake_name("Please wake up Nova now", "Nova"),
            WakeMatch::None
        );

        let alone = state.filter_utterance(
            &pol,
            "Hey Nova",
            AudioSpan {
                start_secs: 5.0,
                end_secs: 5.6,
            },
        );
        assert_eq!(alone, UtteranceDecision::WakeOnly);
        assert!(state.in_followup_at(10.0));
        assert!(!state.in_followup_at(12.0));

        // Follow-up accepts command without repeating wake name.
        let answer = state.filter_utterance(
            &pol,
            "make it warmer",
            AudioSpan {
                start_secs: 7.0,
                end_secs: 8.0,
            },
        );
        assert_eq!(
            answer,
            UtteranceDecision::Accept {
                text: "make it warmer".to_owned()
            }
        );

        // Renaming immediately updates wake word.
        state.set_companion_name("Luma");
        assert_eq!(
            match_wake_name("Hey Nova, lights up", "Luma"),
            WakeMatch::None
        );
        assert_eq!(
            match_wake_name("Hi Luma lights up", "Luma"),
            WakeMatch::Command("lights up".to_owned())
        );
    }

    #[test]
    fn echo_deafening_blocks_self_hearing_during_and_after_speech() {
        let mut state = CompanionEarsState::new("Nova");
        let pol = policy(PrivacyTier::Open, ListeningMode::WakeName);

        state.set_speaking(true, 2.0);
        assert_eq!(
            state.filter_utterance(
                &pol,
                "Nova dim the room",
                AudioSpan {
                    start_secs: 2.1,
                    end_secs: 2.5
                }
            ),
            UtteranceDecision::Discard {
                reason: DiscardReason::EchoDeaf
            }
        );

        state.set_speaking(false, 3.0);
        assert!(state.is_deaf_at(3.2));
        assert!(!state.is_deaf_at(3.5));

        let ok = state.filter_utterance(
            &pol,
            "Nova dim the room",
            AudioSpan {
                start_secs: 3.5,
                end_secs: 4.1,
            },
        );
        assert_eq!(
            ok,
            UtteranceDecision::Accept {
                text: "dim the room".to_owned()
            }
        );
    }

    #[test]
    fn ear_events_track_helper_open_level_and_errors_safely() {
        let mut state = CompanionEarsState::new("Nova");
        let private = policy(PrivacyTier::Private, ListeningMode::HoldToTalk);
        let ask = policy(PrivacyTier::AskFirst, ListeningMode::HoldToTalk);

        let _ = state.handle_event(&private, EarEvent::Open);
        assert!(!state.is_helper_open());

        let _ = state.handle_event(&ask, EarEvent::Open);
        assert!(state.is_helper_open());

        let _ = state.handle_event(&ask, EarEvent::Level { rms: 2.5 });
        assert!((state.level() - 1.0).abs() < 1e-6);

        let _ = state.handle_event(
            &ask,
            EarEvent::Error {
                message: "device lost".to_owned(),
            },
        );
        assert!(!state.is_helper_open());
        assert!((state.level() - 0.0).abs() < 1e-6);
    }
}
