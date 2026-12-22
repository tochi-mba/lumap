//! The companion studio's two simplifications over its raw settings: three privacy tiers (what
//! the companion may hear and see) and one strictness slider for its legibility thresholds.
//!
//! Both are views over [`CompanionConfig`]: a tier or a strictness sets the real fields, and the
//! fields say which tier (if any) they amount to, so nothing new is saved in the project.

use super::{CompanionConfig, CompanionViewMode, FollowCameraMode};
use serde_json::Value;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

/// How much of the room the companion may hear and see.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrivacyTier {
    /// Nothing leaves the room but what is typed: no microphone, no camera, no wall view.
    Private,
    /// The microphone only while push-to-talk is held; the AI sees the simulated wall, never
    /// the camera.
    AskFirst,
    /// The microphone listens for the wake word and the AI may look through the camera.
    Open,
}

impl PrivacyTier {
    /// Every tier, most private first.
    pub const ALL: [Self; 3] = [Self::Private, Self::AskFirst, Self::Open];

    /// Short label for the tier picker.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Private => "Private",
            Self::AskFirst => "Ask first",
            Self::Open => "Open room",
        }
    }

    /// One sentence on what the tier lets the companion do.
    #[must_use]
    pub const fn says(self) -> &'static str {
        match self {
            Self::Private => {
                "No microphone, no camera and no wall view: the AI only gets what you type."
            }
            Self::AskFirst => {
                "Listens only while you hold Talk; the AI sees the simulated wall, never the camera."
            }
            Self::Open => {
                "Listens for the wake word and lets the AI look through the room camera."
            }
        }
    }

    /// Sets the microphone, camera and vision fields of `cfg` to this tier.
    pub fn apply(self, cfg: &mut CompanionConfig) {
        match self {
            Self::Private => {
                cfg.mic.enabled = false;
                cfg.allow_camera_view = false;
                cfg.vision.enabled = false;
                cfg.follow_camera = FollowCameraMode::Off;
            }
            Self::AskFirst => {
                cfg.mic.enabled = true;
                cfg.mic.push_to_talk = true;
                cfg.allow_camera_view = false;
                cfg.vision.enabled = true;
                if cfg.vision.mode == CompanionViewMode::LiveCamera {
                    cfg.vision.mode = CompanionViewMode::SimulatedWall;
                }
            }
            Self::Open => {
                cfg.mic.enabled = true;
                cfg.mic.push_to_talk = false;
                cfg.allow_camera_view = true;
                cfg.vision.enabled = true;
            }
        }
    }

    /// Whether this tier permits opening the microphone at all.
    #[must_use]
    pub const fn allows_mic(self) -> bool {
        matches!(self, Self::AskFirst | Self::Open)
    }

    /// Whether this tier permits passive wake-word listening (open room only).
    #[must_use]
    pub const fn allows_wake_word(self) -> bool {
        matches!(self, Self::Open)
    }

    /// The tier `cfg` amounts to, or `None` when its settings were mixed by hand ("Custom").
    #[must_use]
    pub fn of(cfg: &CompanionConfig) -> Option<Self> {
        let mic = cfg.mic.enabled;
        let cam = cfg.allow_camera_view;
        let sees = cfg.vision.enabled;
        if !mic && !cam && !sees && cfg.follow_camera == FollowCameraMode::Off {
            Some(Self::Private)
        } else if mic
            && cfg.mic.push_to_talk
            && !cam
            && sees
            && cfg.vision.mode != CompanionViewMode::LiveCamera
        {
            Some(Self::AskFirst)
        } else if mic && !cfg.mic.push_to_talk && cam && sees {
            Some(Self::Open)
        } else {
            None
        }
    }
}

/// Whether the companion's local microphone / ear helper may run and accept speech right now.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum EarsGate {
    /// Ears may run and forward eligible speech.
    Allowed,
    /// The AI Companion is turned off.
    #[default]
    CompanionOff,
    /// Privacy tier is [`PrivacyTier::Private`]: no microphone, no camera, no helper process.
    PrivateTier,
    /// Microphone listening is turned off in settings.
    MicOff,
    /// Microphone is temporarily muted.
    Muted,
    /// A cue show is using the wall and `pause_during_show` is active.
    ShowPaused,
    /// Companion is speaking aloud (or in the 0.3 s tail right after), so ears stay deaf.
    SelfSpeechDeaf,
}

impl EarsGate {
    /// True when the background ear helper process may be started or kept running.
    ///
    /// Keeps the helper running across brief [`Self::SelfSpeechDeaf`] windows so speaking a
    /// sentence never forces a cold model reload, while stopping the process immediately in
    /// Private, when muted, when turned off, or when a show pauses the companion.
    #[must_use]
    pub const fn allows_helper_process(self) -> bool {
        matches!(self, Self::Allowed | Self::SelfSpeechDeaf)
    }

    /// True when spoken utterances may be forwarded right now.
    #[must_use]
    pub const fn allows_capture(self) -> bool {
        matches!(self, Self::Allowed)
    }

    /// Plain-English dark-room status for this gate.
    #[must_use]
    pub const fn status_note(self) -> &'static str {
        match self {
            Self::Allowed => "Ready.",
            Self::CompanionOff => "AI Companion is turned off.",
            Self::PrivateTier => "Off in Private mode - nothing listens, nothing is saved.",
            Self::MicOff => "Microphone is turned off.",
            Self::Muted => "Microphone is muted.",
            Self::ShowPaused => "Paused while a show is running.",
            Self::SelfSpeechDeaf => "Waiting while the companion speaks.",
        }
    }
}

/// Evaluates whether the companion's microphone helper may run and accept speech.
#[must_use]
pub fn evaluate_ears_gate(
    cfg: &CompanionConfig,
    show_paused: bool,
    self_speech_deaf: bool,
) -> EarsGate {
    if !cfg.enabled {
        return EarsGate::CompanionOff;
    }
    if PrivacyTier::of(cfg) == Some(PrivacyTier::Private) {
        return EarsGate::PrivateTier;
    }
    if !cfg.mic.enabled {
        return EarsGate::MicOff;
    }
    if cfg.mic.muted {
        return EarsGate::Muted;
    }
    if show_paused && cfg.pause_during_show {
        return EarsGate::ShowPaused;
    }
    if self_speech_deaf {
        return EarsGate::SelfSpeechDeaf;
    }
    EarsGate::Allowed
}

/// Effective wake name for the companion: uses its display name so renaming the companion
/// automatically updates its wake word, falling back to `cfg.mic.wake_word` and `"Companion"`.
#[must_use]
pub fn effective_wake_word(cfg: &CompanionConfig) -> &str {
    let name = cfg.name.trim();
    if !name.is_empty() {
        return name;
    }
    let legacy = cfg.mic.wake_word.trim();
    if !legacy.is_empty() {
        return legacy;
    }
    "Companion"
}

/// Sound-time interval tracker with configurable pre-roll and post-roll windows (seconds).
///
/// Used both for push-to-talk holds (`0.3 s` pre-roll, `0.5 s` post-roll) so speech spoken
/// while held counts even when its transcript arrives after release, and for self-speech
/// deafening (`0.0 s` pre-roll, `0.3 s` post-roll).
#[derive(Debug, Clone, Default)]
pub struct SoundIntervalTracker {
    pre_roll_secs: f64,
    post_roll_secs: f64,
    active: bool,
    intervals: VecDeque<(f64, Option<f64>)>,
}

impl SoundIntervalTracker {
    /// Creates an interval tracker with `pre_roll_secs` and `post_roll_secs`.
    #[must_use]
    pub const fn new(pre_roll_secs: f64, post_roll_secs: f64) -> Self {
        Self {
            pre_roll_secs,
            post_roll_secs,
            active: false,
            intervals: VecDeque::new(),
        }
    }

    /// Updates whether the tracked state (button held / companion speaking) is active at `now_s`.
    pub fn set_active(&mut self, active: bool, now_s: f64) {
        if active == self.active {
            return;
        }
        self.active = active;
        if active {
            self.intervals.push_back((now_s, None));
        } else if let Some(last) = self.intervals.back_mut() {
            if last.1.is_none() {
                last.1 = Some(now_s);
            }
        }
        while self
            .intervals
            .front()
            .is_some_and(|(_, rel)| rel.is_some_and(|t| now_s - t > 30.0))
        {
            self.intervals.pop_front();
        }
    }

    /// True if `now_s` falls inside an active interval or within `post_roll_secs` of the last one.
    #[must_use]
    pub fn is_active_or_tail(&self, now_s: f64) -> bool {
        self.active
            || self
                .intervals
                .back()
                .and_then(|(_, end)| *end)
                .is_some_and(|end| now_s <= end + self.post_roll_secs)
    }

    /// True if sound span `[start_s, end_s]` overlaps any recorded interval with pre/post roll.
    #[must_use]
    pub fn overlaps_sound(&self, start_s: f64, end_s: f64) -> bool {
        let (s0, s1) = (start_s.min(end_s), start_s.max(end_s));
        self.intervals.iter().any(|(start, end)| {
            s1 >= *start - self.pre_roll_secs
                && s0 <= end.map_or(f64::INFINITY, |e| e + self.post_roll_secs)
        })
    }
}

/// Result of matching a transcript against the companion's wake name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WakeMatch {
    /// Wake name appeared in the first 3 words followed by a spoken command.
    Command(String),
    /// Wake name appeared alone (e.g. `"Nova"`, `"Hey Nova"`): look up and listen `6 s`.
    WakeOnly,
    /// Wake name did not appear in the first 3 words (or transcript was empty).
    Ignored,
}

fn strip_word_punct(token: &str) -> String {
    token
        .trim_matches(|c: char| !c.is_alphanumeric())
        .to_ascii_lowercase()
}

/// Matches `wake_word` within the first three words of `transcript` (case-insensitive).
#[must_use]
pub fn match_wake_word(transcript: &str, wake_word: &str) -> WakeMatch {
    let clean = transcript.trim();
    if clean.is_empty() {
        return WakeMatch::Ignored;
    }
    let wake_words: Vec<String> = wake_word
        .split_whitespace()
        .map(strip_word_punct)
        .filter(|w| !w.is_empty())
        .collect();
    if wake_words.is_empty() {
        return WakeMatch::Command(clean.to_string());
    }
    let raw_tokens: Vec<&str> = clean.split_whitespace().collect();
    let norm_tokens: Vec<String> = raw_tokens.iter().map(|t| strip_word_punct(t)).collect();
    let n = wake_words.len();
    for start in 0..3 {
        if start + n > norm_tokens.len() {
            break;
        }
        if norm_tokens[start..start + n] == wake_words[..] {
            let rest = raw_tokens[start + n..]
                .join(" ")
                .trim_start_matches([',', ':', ';', '-', '.', '!'])
                .trim()
                .to_string();
            return if rest.is_empty() {
                WakeMatch::WakeOnly
            } else {
                WakeMatch::Command(rest)
            };
        }
    }
    WakeMatch::Ignored
}

/// Filters `transcript` against `wake_word` (first 3 words, case-insensitive) unless PTT is open.
#[must_use]
pub fn filter_utterance(
    transcript: &str,
    wake_word: &str,
    push_to_talk: bool,
    ptt_active: bool,
) -> Option<String> {
    let clean = transcript.trim();
    if clean.is_empty() {
        return None;
    }
    if push_to_talk {
        return ptt_active.then(|| clean.to_string());
    }
    match match_wake_word(clean, wake_word) {
        WakeMatch::Command(cmd) => Some(cmd),
        WakeMatch::WakeOnly | WakeMatch::Ignored => None,
    }
}

/// Outcome of deciding whether a finalised transcript should emit `UserSpeech` or open a window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UtteranceDecision {
    /// Emit this cleaned command/reply to the companion.
    Emit(String),
    /// Only the companion's name was spoken: look up and open a 6 s follow-up window.
    OpenFollowUp,
    /// Ignore (outside PTT window, missing wake word, or during self-speech deaf window).
    Drop,
}

/// Pure utterance gating across deaf window, 6 s follow-up window, sound-time PTT, and wake name.
#[must_use]
pub fn decide_utterance(
    raw: &str,
    utt_span: (f64, f64),
    follow_up_open: bool,
    push_to_talk: bool,
    wake_word: &str,
    ptt_tracker: &SoundIntervalTracker,
    deaf_tracker: &SoundIntervalTracker,
) -> UtteranceDecision {
    let clean = raw.trim();
    if clean.is_empty() || deaf_tracker.overlaps_sound(utt_span.0, utt_span.1) {
        return UtteranceDecision::Drop;
    }
    if follow_up_open {
        return match match_wake_word(clean, wake_word) {
            WakeMatch::Command(cmd) => UtteranceDecision::Emit(cmd),
            WakeMatch::WakeOnly => UtteranceDecision::OpenFollowUp,
            WakeMatch::Ignored => UtteranceDecision::Emit(clean.to_string()),
        };
    }
    if push_to_talk {
        return if ptt_tracker.overlaps_sound(utt_span.0, utt_span.1) {
            UtteranceDecision::Emit(clean.to_string())
        } else {
            UtteranceDecision::Drop
        };
    }
    match match_wake_word(clean, wake_word) {
        WakeMatch::Command(cmd) => UtteranceDecision::Emit(cmd),
        WakeMatch::WakeOnly => UtteranceDecision::OpenFollowUp,
        WakeMatch::Ignored => UtteranceDecision::Drop,
    }
}

/// Structured event emitted line-by-line by `lumap-ears` (or custom `LUMAP_STT_CMD`).
#[derive(Debug, Clone, PartialEq)]
pub enum EarEvent {
    /// Audio capture stream opened.
    Open {
        /// Helper stream timestamp in seconds, if reported.
        at_s: Option<f64>,
        /// Audio input device name, if reported.
        device: Option<String>,
    },
    /// Audio capture stream closed.
    Close {
        /// Helper stream timestamp in seconds, if reported.
        at_s: Option<f64>,
        /// Optional close reason.
        reason: Option<String>,
    },
    /// Partial live transcript hypothesis while speaking.
    Partial {
        /// Partial recognised text.
        text: String,
        /// Sound start timestamp in seconds.
        start_s: Option<f64>,
        /// Sound end timestamp in seconds.
        end_s: Option<f64>,
    },
    /// Finalised utterance transcript with sound-time boundaries.
    Final {
        /// Finalised utterance text.
        text: String,
        /// Sound start timestamp in seconds.
        start_s: Option<f64>,
        /// Sound end timestamp in seconds.
        end_s: Option<f64>,
    },
    /// Normalised input loudness level (`0.0..=1.0`).
    Level {
        /// Normalised RMS loudness (`0.0..=1.0`).
        rms: f32,
        /// Helper timestamp in seconds.
        at_s: Option<f64>,
    },
    /// Recoverable or fatal error reported by the ear helper.
    Error {
        /// Plain-English error message.
        message: String,
        /// Whether the helper remains alive to retry.
        recoverable: bool,
    },
}

fn opt_f64(v: &Value, keys: &[&str]) -> Option<f64> {
    keys.iter()
        .find_map(|k| v.get(*k).and_then(Value::as_f64))
        .filter(|x| x.is_finite())
}

fn opt_str(v: &Value, keys: &[&str]) -> Option<String> {
    keys.iter()
        .find_map(|k| v.get(*k).and_then(Value::as_str))
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// Parses one line of stdout from `lumap-ears` (JSON lines) or a plain-text STT helper.
#[must_use]
pub fn parse_ear_line(line: &str) -> Option<EarEvent> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return None;
    }
    if !trimmed.starts_with('{') {
        return Some(EarEvent::Final {
            text: trimmed.to_string(),
            start_s: None,
            end_s: None,
        });
    }
    let val: Value = serde_json::from_str(trimmed).ok()?;
    let kind = val
        .get("type")
        .or_else(|| val.get("event"))
        .or_else(|| val.get("kind"))
        .and_then(Value::as_str)
        .map(str::to_ascii_lowercase);
    let (at_s, start_s, end_s) = (
        opt_f64(&val, &["at_s", "at", "t"]),
        opt_f64(&val, &["start_s", "start", "t0"]),
        opt_f64(&val, &["end_s", "end", "t1"]),
    );
    let text_opt = opt_str(&val, &["text", "transcript"]);
    match kind.as_deref() {
        Some("open") => Some(EarEvent::Open {
            at_s,
            device: opt_str(&val, &["device", "mic"]),
        }),
        Some("close") => Some(EarEvent::Close {
            at_s,
            reason: opt_str(&val, &["reason", "message"]),
        }),
        Some("partial") => Some(EarEvent::Partial {
            text: text_opt.unwrap_or_default(),
            start_s,
            end_s,
        }),
        Some("final") | None => Some(EarEvent::Final {
            text: text_opt?,
            start_s,
            end_s,
        }),
        Some("level") => Some(EarEvent::Level {
            rms: opt_f64(&val, &["rms", "level"])
                .unwrap_or(0.0)
                .clamp(0.0, 1.0) as f32,
            at_s,
        }),
        Some("error") => Some(EarEvent::Error {
            message: opt_str(&val, &["message", "error"])
                .unwrap_or_else(|| "Microphone helper error.".into()),
            recoverable: val
                .get("recoverable")
                .and_then(Value::as_bool)
                .unwrap_or(false),
        }),
        Some(_) => None,
    }
}

/// Splits a command string into `[program, arg1, ...]` respecting single and double quotes.
#[must_use]
pub fn split_command_line(raw: &str) -> Vec<String> {
    let (mut parts, mut cur, mut quote, mut in_token) = (Vec::new(), String::new(), None, false);
    for ch in raw.chars() {
        match (quote, ch) {
            (Some(q), c) if c == q => quote = None,
            (None, '"' | '\'') => (quote, in_token) = (Some(ch), true),
            (None, c) if c.is_whitespace() => {
                if in_token {
                    parts.push(std::mem::take(&mut cur));
                    in_token = false;
                }
            }
            (_, c) => (cur.push(c), in_token = true).0,
        }
    }
    if in_token {
        parts.push(cur);
    }
    parts
}

/// Audio pre-roll before push-to-talk press that still counts (seconds).
pub const PTT_PRE_ROLL_SECS: f64 = 0.3;
/// Audio post-roll after push-to-talk release that still counts (seconds).
pub const PTT_POST_ROLL_SECS: f64 = 0.5;
/// Tail after companion speech ends during which the mic stays deaf (seconds).
pub const SELF_SPEECH_DEAF_TAIL_SECS: f64 = 0.3;
/// Follow-up listening window after wake-name-only or a companion question (seconds).
pub const FOLLOW_UP_WINDOW_SECS: f64 = 6.0;
/// Silero VAD ONNX filename.
pub const SILERO_VAD_FILE: &str = "silero_vad.onnx";
/// Source URL for Silero VAD ONNX.
pub const SILERO_VAD_URL: &str =
    "https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/silero_vad.onnx";
/// Verified SHA-256 digest of `silero_vad.onnx`.
pub const SILERO_VAD_SHA256: &str =
    "9e2449e1087496d8d4caba907f23e0bd3f78d91fa552479bb9c23ac09cbb1fd6";
/// Moonshine Base English (int8) folder name inside `models/voice/`.
pub const MOONSHINE_BASE_DIR: &str = "sherpa-onnx-moonshine-base-en-int8";
/// Moonshine Tiny English (int8) folder name inside `models/voice/`.
pub const MOONSHINE_TINY_DIR: &str = "sherpa-onnx-moonshine-tiny-en-int8";
/// Archive filename for Moonshine Base English (int8).
pub const MOONSHINE_BASE_ARCHIVE: &str = "sherpa-onnx-moonshine-base-en-int8.tar.bz2";
/// Source URL for Moonshine Base English (int8).
pub const MOONSHINE_BASE_URL: &str = "https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/sherpa-onnx-moonshine-base-en-int8.tar.bz2";
/// Verified SHA-256 digest of `sherpa-onnx-moonshine-base-en-int8.tar.bz2`.
pub const MOONSHINE_BASE_SHA256: &str =
    "21870cecaa2e44e4e2bf63e02d1072bed183ccd10284871353bd9d24dad14e5e";
/// Approximate total download size in megabytes shown before downloading.
pub const VOICE_DOWNLOAD_TOTAL_MB: u64 = 240;

/// Files required inside a Moonshine English int8 folder.
pub const MOONSHINE_REQUIRED_FILES: [&str; 5] = [
    "preprocess.onnx",
    "encode.int8.onnx",
    "uncached_decode.int8.onnx",
    "cached_decode.int8.onnx",
    "tokens.txt",
];

/// Control state synced from lumap to the ear bridge every frame.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[allow(clippy::struct_excessive_bools)]
pub struct EarControl {
    /// True ONLY when privacy tier, enabled, unmuted, and show state allow the helper process.
    pub should_run: bool,
    /// True in hold-to-talk mode; false in wake-name mode.
    pub push_to_talk: bool,
    /// True while hold-to-talk is currently held down.
    pub ptt_active: bool,
    /// True while companion is speaking aloud (plus 0.3 s tail).
    pub deaf: bool,
    /// Companion's wake name (always mirrors `cfg.name`).
    pub wake_word: String,
    /// Directory holding installed voice models, when present.
    pub models_dir: Option<PathBuf>,
}

/// Installation state of the optional offline speech models (Silero VAD + Moonshine English).
#[derive(Debug, Clone, PartialEq)]
pub enum VoiceModelStage {
    /// One or more required files are absent from disk.
    Missing {
        /// Filenames not yet found on disk.
        missing_files: Vec<String>,
    },
    /// Background download/verification/unpack is running.
    Downloading {
        /// Current plain-English step description.
        step: String,
        /// Approximate `0.0..=1.0` progress fraction.
        progress: f32,
    },
    /// Models are present and ready for offline recognition.
    Ready {
        /// Directory holding `silero_vad.onnx` and the Moonshine folder.
        path: PathBuf,
        /// Human-readable model name.
        model_label: String,
    },
    /// Download or SHA-256 verification failed.
    Failed {
        /// Plain-English failure explanation.
        message: String,
    },
}

impl Default for VoiceModelStage {
    fn default() -> Self {
        Self::Missing {
            missing_files: vec![SILERO_VAD_FILE.into()],
        }
    }
}

/// Non-blocking microphone STT source trait.
pub trait MicSttBridge: Send {
    /// Drains structured ear events since the previous frame (must never block).
    fn poll_events(&mut self) -> Vec<EarEvent>;
    /// Drains completed final transcripts since the previous frame.
    fn poll_transcripts(&mut self) -> Vec<String> {
        self.poll_events()
            .into_iter()
            .filter_map(|e| match e {
                EarEvent::Final { text, .. } => Some(text),
                _ => None,
            })
            .collect()
    }
    /// Updates push-to-talk key/button state.
    fn set_push_to_talk(&mut self, active: bool);
    /// Synchronizes privacy/mode/deaf control state with the bridge.
    fn sync_control(&mut self, ctrl: &EarControl) {
        self.set_push_to_talk(ctrl.ptt_active);
    }
    /// What went wrong with the helper, in plain words, given once.
    fn take_fault(&mut self) -> Option<String> {
        None
    }
    /// True while a child helper process is alive.
    fn is_running(&self) -> bool {
        false
    }
    /// True when an ear backend (`LUMAP_STT_CMD`, `lumap-ears`, or fake) is present.
    fn is_available(&self) -> bool {
        true
    }
    /// True when this bridge is a scripted test fake.
    fn is_fake(&self) -> bool {
        false
    }
}

/// Shared state of [`FakeMicStt`] for deterministic tests.
#[derive(Debug, Default)]
pub struct FakeMicState {
    /// Queued ear events drained by `poll_events`.
    pub events: VecDeque<EarEvent>,
    /// Current push-to-talk active flag.
    pub ptt_active: bool,
    /// Most recent control snapshot from `sync_control`.
    pub last_control: Option<EarControl>,
    /// Count of `should_run` transitions from `false` to `true`.
    pub start_count: usize,
    /// Count of `should_run` transitions from `true` to `false`.
    pub stop_count: usize,
    /// Simulated helper running flag.
    pub running: bool,
}

/// Scripted in-memory STT source for deterministic tests (clones share state).
#[derive(Debug, Clone, Default)]
pub struct FakeMicStt(Arc<Mutex<FakeMicState>>);

impl FakeMicStt {
    /// Creates a fake STT source preloaded with plain `Final` transcripts.
    #[must_use]
    pub fn with_transcripts(transcripts: Vec<String>, ptt_active: bool) -> Self {
        let events = transcripts
            .into_iter()
            .map(|text| EarEvent::Final {
                text,
                start_s: None,
                end_s: None,
            })
            .collect();
        Self(Arc::new(Mutex::new(FakeMicState {
            events,
            ptt_active,
            ..Default::default()
        })))
    }
    /// Appends a `Final` event with optional sound-time bounds.
    pub fn push_final(&self, text: &str, start_s: Option<f64>, end_s: Option<f64>) {
        self.with_state(|s| {
            s.events.push_back(EarEvent::Final {
                text: text.into(),
                start_s,
                end_s,
            });
        });
    }
    /// Inspects the shared fake state.
    pub fn with_state<R>(&self, f: impl FnOnce(&mut FakeMicState) -> R) -> R {
        f(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

impl MicSttBridge for FakeMicStt {
    fn poll_events(&mut self) -> Vec<EarEvent> {
        self.with_state(|s| s.events.drain(..).collect())
    }
    fn set_push_to_talk(&mut self, active: bool) {
        self.with_state(|s| s.ptt_active = active);
    }
    fn sync_control(&mut self, ctrl: &EarControl) {
        self.with_state(|s| {
            s.ptt_active = ctrl.ptt_active;
            if ctrl.should_run && !s.running {
                (s.running, s.start_count) = (true, s.start_count + 1);
            } else if !ctrl.should_run && s.running {
                (s.running, s.stop_count) = (false, s.stop_count + 1);
            }
            s.last_control = Some(ctrl.clone());
        });
    }
    fn is_running(&self) -> bool {
        self.with_state(|s| s.running)
    }
    fn is_fake(&self) -> bool {
        true
    }
}

/// Checks whether Silero VAD and a Moonshine English int8 folder exist inside `dir`.
#[must_use]
pub fn inspect_voice_models_in(dir: &Path) -> VoiceModelStage {
    let vad_ok = dir.join(SILERO_VAD_FILE).is_file();
    let has_all = |sub: &str| {
        MOONSHINE_REQUIRED_FILES
            .iter()
            .all(|f| dir.join(sub).join(f).is_file())
    };
    if vad_ok && has_all(MOONSHINE_BASE_DIR) {
        return VoiceModelStage::Ready {
            path: dir.to_path_buf(),
            model_label: "Moonshine Base English".into(),
        };
    }
    if vad_ok && has_all(MOONSHINE_TINY_DIR) {
        return VoiceModelStage::Ready {
            path: dir.to_path_buf(),
            model_label: "Moonshine Tiny English".into(),
        };
    }
    let mut missing = Vec::new();
    if !vad_ok {
        missing.push(SILERO_VAD_FILE.to_string());
    }
    for f in MOONSHINE_REQUIRED_FILES {
        if !dir.join(MOONSHINE_BASE_DIR).join(f).is_file() {
            missing.push(format!("{MOONSHINE_BASE_DIR}/{f}"));
        }
    }
    VoiceModelStage::Missing {
        missing_files: missing,
    }
}

/// Live snapshot read by the dark-room UI on every frame without blocking.
#[derive(Debug, Default, Clone, PartialEq)]
#[allow(clippy::struct_excessive_bools)]
pub struct EarsSnapshot {
    /// Current privacy/mute/show/deaf gate.
    pub gate: EarsGate,
    /// True when an ear binary, `LUMAP_STT_CMD`, or test fake is available.
    pub helper_available: bool,
    /// True when the helper subprocess is currently running.
    pub helper_running: bool,
    /// True ONLY when the helper confirmed the microphone stream is open.
    pub mic_open: bool,
    /// Active microphone device name reported by the helper, if any.
    pub device_name: Option<String>,
    /// True while hold-to-talk or a 6 s follow-up window is actively listening.
    pub listening_now: bool,
    /// Normalised input level (`0.0..=1.0`) when the mic is open.
    pub level: f32,
    /// Latest partial transcript snippet while speaking.
    pub partial: Option<String>,
    /// Persistent error message until cleared or resolved.
    pub error: Option<String>,
    /// Seconds left in the 6 s wake-name / question follow-up window (`0.0` when closed).
    pub follow_up_remaining_secs: f64,
    /// True while push-to-talk is held from UI, actions, or controller.
    pub ptt_active: bool,
    /// Offline voice model installation / download state.
    pub models: VoiceModelStage,
    /// True when running with a fake test bridge.
    pub testing_fake: bool,
}

/// Blur allowed at the most relaxed strictness, in projector pixels.
const RELAXED_BLUR: f32 = 24.0;
/// Blur allowed at the strictest.
const STRICT_BLUR: f32 = 6.0;
/// Light needed at the most relaxed strictness (`0..=1`).
const RELAXED_LIGHT: f32 = 0.15;
/// Light needed at the strictest.
const STRICT_LIGHT: f32 = 0.6;

/// The blur limit (px) and the light floor (`0..=1`) of strictness `s` (`0` relaxed, `1`
/// strict): the Simple mode's one slider in place of the two Studio ones.
#[must_use]
pub fn strictness_thresholds(s: f32) -> (f32, f32) {
    let s = if s.is_finite() {
        s.clamp(0.0, 1.0)
    } else {
        0.5
    };
    (
        RELAXED_BLUR + (STRICT_BLUR - RELAXED_BLUR) * s,
        RELAXED_LIGHT + (STRICT_LIGHT - RELAXED_LIGHT) * s,
    )
}

/// The strictness that `max_blur_px` and `min_light` amount to: the mean of where each sits
/// between relaxed and strict, so a Simple slider opened over Studio values starts near them.
#[must_use]
pub fn strictness_of(max_blur_px: f32, min_light: f32) -> f32 {
    let along = |v: f32, lo: f32, hi: f32, fallback: f32| {
        if v.is_finite() {
            ((v - lo) / (hi - lo)).clamp(0.0, 1.0)
        } else {
            fallback
        }
    };
    let blur = along(max_blur_px, RELAXED_BLUR, STRICT_BLUR, 0.5);
    let light = along(min_light, RELAXED_LIGHT, STRICT_LIGHT, 0.5);
    (blur + light) * 0.5
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_tier_applies_and_is_recognised_and_mixed_settings_are_custom() {
        for tier in PrivacyTier::ALL {
            let mut cfg = CompanionConfig::default();
            tier.apply(&mut cfg);
            assert_eq!(PrivacyTier::of(&cfg), Some(tier), "{tier:?}");
            assert!(!tier.label().is_empty() && tier.says().is_ascii());
        }
        // Push to talk never keeps a camera view mode.
        let mut cfg = CompanionConfig::default();
        cfg.vision.mode = CompanionViewMode::LiveCamera;
        PrivacyTier::AskFirst.apply(&mut cfg);
        assert_eq!(cfg.vision.mode, CompanionViewMode::SimulatedWall);
        assert!(!cfg.allow_camera_view && cfg.mic.push_to_talk);
        // Private turns camera following off as well.
        cfg.follow_camera = FollowCameraMode::BesideUser;
        PrivacyTier::Private.apply(&mut cfg);
        assert_eq!(cfg.follow_camera, FollowCameraMode::Off);
        // The default: mic off, camera off, but the AI sees the wall: none of the three.
        assert_eq!(PrivacyTier::of(&CompanionConfig::default()), None);
        // Open with push to talk on is custom too.
        let mut open = CompanionConfig::default();
        PrivacyTier::Open.apply(&mut open);
        open.mic.push_to_talk = true;
        assert_eq!(PrivacyTier::of(&open), None);
    }

    #[test]
    fn strictness_spans_relaxed_to_strict_and_reads_back() {
        let (b0, l0) = strictness_thresholds(0.0);
        let (b1, l1) = strictness_thresholds(1.0);
        assert!((b0 - 24.0).abs() < 1e-4 && (l0 - 0.15).abs() < 1e-4);
        assert!((b1 - 6.0).abs() < 1e-4 && (l1 - 0.6).abs() < 1e-4);
        let (bm, lm) = strictness_thresholds(f32::NAN);
        assert!((bm - 15.0).abs() < 1e-3 && (lm - 0.375).abs() < 1e-3);
        assert_eq!(strictness_thresholds(5.0), strictness_thresholds(1.0));
        for s in [0.0_f32, 0.25, 0.5, 0.8, 1.0] {
            let (b, l) = strictness_thresholds(s);
            assert!((strictness_of(b, l) - s).abs() < 1e-4, "{s}");
        }
        // Out of range values clamp; nonsense sits in the middle.
        assert!((strictness_of(100.0, 0.0) - 0.0).abs() < 1e-6);
        assert!((strictness_of(f32::NAN, f32::INFINITY) - 0.5).abs() < 1e-6);
    }

    #[test]
    fn ears_gate_blocks_private_off_muted_and_show_and_deafens_self_speech() {
        assert!(
            !PrivacyTier::Private.allows_mic()
                && PrivacyTier::AskFirst.allows_mic()
                && PrivacyTier::Open.allows_mic()
        );
        assert!(
            !PrivacyTier::Private.allows_wake_word()
                && !PrivacyTier::AskFirst.allows_wake_word()
                && PrivacyTier::Open.allows_wake_word()
        );

        let mut cfg = CompanionConfig::default();
        assert_eq!(
            evaluate_ears_gate(&cfg, false, false),
            EarsGate::CompanionOff
        );
        assert!(!EarsGate::CompanionOff.allows_helper_process());

        cfg.enabled = true;
        PrivacyTier::Private.apply(&mut cfg);
        let priv_g = evaluate_ears_gate(&cfg, false, false);
        assert_eq!(priv_g, EarsGate::PrivateTier);
        assert!(!priv_g.allows_helper_process() && !priv_g.allows_capture());

        PrivacyTier::AskFirst.apply(&mut cfg);
        assert_eq!(evaluate_ears_gate(&cfg, false, false), EarsGate::Allowed);
        assert!(evaluate_ears_gate(&cfg, false, false).allows_helper_process());

        cfg.mic.muted = true;
        assert_eq!(evaluate_ears_gate(&cfg, false, false), EarsGate::Muted);
        assert!(!EarsGate::Muted.allows_helper_process());

        cfg.mic.muted = false;
        assert_eq!(evaluate_ears_gate(&cfg, true, false), EarsGate::ShowPaused);
        assert!(!EarsGate::ShowPaused.allows_helper_process());

        let deaf = evaluate_ears_gate(&cfg, false, true);
        assert_eq!(deaf, EarsGate::SelfSpeechDeaf);
        assert!(deaf.allows_helper_process() && !deaf.allows_capture());
    }

    #[test]
    fn effective_wake_word_follows_companion_name() {
        let mut cfg = CompanionConfig {
            name: "Lumen".into(),
            ..Default::default()
        };
        cfg.mic.wake_word = "nova".into();
        assert_eq!(effective_wake_word(&cfg), "Lumen");
        cfg.name = "   ".into();
        assert_eq!(effective_wake_word(&cfg), "nova");
        cfg.mic.wake_word = "  ".into();
        assert_eq!(effective_wake_word(&cfg), "Companion");
    }

    #[test]
    fn sound_interval_tracker_and_wake_word_first_three_words_work() {
        use WakeMatch::*;
        let mut ptt = SoundIntervalTracker::new(0.3, 0.5);
        ptt.set_active(true, 10.0);
        ptt.set_active(false, 12.0);
        assert!(ptt.overlaps_sound(9.8, 10.2) && ptt.overlaps_sound(12.4, 12.8));
        assert!(!ptt.overlaps_sound(12.6, 13.5));
        assert_eq!(
            match_wake_word("Hey Nova, dim the room", "Nova"),
            Command("dim the room".into())
        );
        assert_eq!(
            match_wake_word("Okay hey Nova dimmer", "Nova"),
            Command("dimmer".into())
        );
        assert_eq!(
            match_wake_word("Could you please Nova dimmer", "Nova"),
            Ignored
        );
        assert_eq!(match_wake_word("Hey Nova!", "Nova"), WakeOnly);
    }
}
