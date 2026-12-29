//! Companion manners: instant hush across all inputs, go-away hiding, speak-first rate
//! limiting, quiet-hours / show / game / Focus gating, and multi-person turn ordering.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};

/// Default hush duration (1 hour).
pub const DEFAULT_HUSH_SECS: f64 = 3600.0;
/// Duration an open hand must be held to hush the companion (seconds).
pub const OPEN_HAND_HUSH_SECS: f64 = 1.0;
/// Maximum unprompted speeches allowed per rolling 1-hour window normally.
pub const MAX_UNPROMPTED_PER_HOUR: usize = 2;
/// Halved unprompted limit per hour for 7 days after two consecutive hushes.
pub const HALVED_UNPROMPTED_PER_HOUR: usize = 1;
/// Duration of the halved speak-first rate limit after two consecutive hushes (7 days).
pub const CONSECUTIVE_HUSH_PENALTY_SECS: f64 = 7.0 * 24.0 * 3600.0;
/// Rolling window for the speak-first hourly rate limiter (seconds).
pub const RATE_WINDOW_SECS: f64 = 3600.0;
/// Duration of the silent acknowledgement nod after hushing (seconds).
pub const NOD_DURATION_SECS: f64 = 0.8;

/// How chatty the companion may be on the Ambient / Companion card.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TalkPolicy {
    /// Speak only when someone asks or types to the companion (default).
    #[default]
    OnlyWhenAsked,
    /// May speak first up to the rate limit for owner-requested alerts (timers, doorbell).
    NowAndThen,
    /// Never speaks aloud (visual expressions, silent nod, or text card only).
    NeverSpeaks,
}

impl TalkPolicy {
    /// All three choices in UI order.
    pub const ALL: [Self; 3] = [Self::OnlyWhenAsked, Self::NowAndThen, Self::NeverSpeaks];

    /// Plain-English label shown on the card and phone remote.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::OnlyWhenAsked => "Only when I talk to it",
            Self::NowAndThen => "Now and then",
            Self::NeverSpeaks => "Never speaks",
        }
    }

    /// Stable machine wire slug.
    #[must_use]
    pub const fn slug(self) -> &'static str {
        match self {
            Self::OnlyWhenAsked => "only_when_asked",
            Self::NowAndThen => "now_and_then",
            Self::NeverSpeaks => "never_speaks",
        }
    }

    /// Parses a wire slug or label case-insensitively.
    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "only_when_asked" | "asked" | "only when i talk to it" => Some(Self::OnlyWhenAsked),
            "now_and_then" | "sometimes" | "now and then" => Some(Self::NowAndThen),
            "never_speaks" | "never" | "silent" | "never speaks" => Some(Self::NeverSpeaks),
            _ => None,
        }
    }
}

/// Which input road requested a hush.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HushSource {
    /// Typed phrase (`"shh"`, `"quiet"`, `"not now"`).
    TypedText,
    /// Spoken STT phrase (`"shh"`, `"quiet"`, `"not now"`).
    SpokenVoice,
    /// Companion/Ambient card Hush button.
    CardButton,
    /// Phone remote Hush button.
    PhoneRemote,
    /// Gamepad / controller shortcut button.
    ControllerButton,
    /// Open palm held up for [`OPEN_HAND_HUSH_SECS`].
    OpenHandGesture,
}

/// Why the companion would speak first without being spoken to right now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UnpromptedReason {
    /// An owner-configured spatial timer finished.
    OwnerTimer,
    /// An owner-selected doorbell notice arrived.
    OwnerDoorbell,
    /// Another explicit owner-requested spoken alert.
    OwnerRequestedAlert,
    /// Unrequested commentary / ambient remark (always blocked from speaking first).
    AmbientChatter,
}

impl UnpromptedReason {
    /// True only for alerts the owner explicitly asked the companion to announce.
    #[must_use]
    pub const fn is_owner_requested(self) -> bool {
        matches!(
            self,
            Self::OwnerTimer | Self::OwnerDoorbell | Self::OwnerRequestedAlert
        )
    }
}

/// Room state snapshot evaluated when deciding whether the companion may speak.
#[derive(Debug, Clone, Copy, PartialEq)]
#[allow(clippy::struct_excessive_bools)]
pub struct SpeechContext {
    /// Session clock timestamp in seconds.
    pub now_secs: f64,
    /// Configured talk policy.
    pub talk_policy: TalkPolicy,
    /// True when the single `night-gate-and-quiet-hours` gate is active.
    pub night_active: bool,
    /// True when Focus / Do Not Disturb mutes companion voice.
    pub focus_muted: bool,
    /// True while a show soundtrack song or cue show is playing.
    pub show_song_running: bool,
    /// True while Room Breaker or Spout Game Mode is running.
    pub game_running: bool,
    /// True when global blackout is engaged.
    pub blackout: bool,
}

/// Reason the companion must stay silent and only *look* / nod.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuietReason {
    /// Active hush timer from user command or gesture.
    Hushed,
    /// Hidden via *Go away* until explicitly called back.
    Hidden,
    /// Talk policy is [`TalkPolicy::NeverSpeaks`].
    NeverSpeaksPolicy,
    /// Talk policy is [`TalkPolicy::OnlyWhenAsked`], so unprompted speech is disabled.
    OnlyWhenAskedPolicy,
    /// Unprompted chatter is not an owner-requested alert.
    NotOwnerRequested,
    /// Evening wind-down / night quiet hours gate is active.
    NightQuietHours,
    /// Focus / Do Not Disturb is muting voice.
    FocusMode,
    /// A show song or cue show is currently running.
    ShowSongRunning,
    /// A game is currently running.
    GameRunning,
    /// Projectors are blacked out.
    Blackout,
    /// Hourly speak-first quota is exhausted.
    RateLimited,
}

/// Outcome of checking companion speech permission.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpeakDecision {
    /// Permitted to speak aloud.
    Speak,
    /// Must remain silent; may only look / nod / keep mouth closed.
    LookOnly(QuietReason),
}

impl SpeakDecision {
    /// True when speaking aloud is permitted.
    #[must_use]
    pub const fn may_speak(self) -> bool {
        matches!(self, Self::Speak)
    }
}

/// Whether a person addressing the companion is the room owner or a second person / guest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpeakerRole {
    /// Room owner.
    #[default]
    Owner,
    /// Second person / guest in the room or on a phone remote.
    Guest,
}

/// One queued conversational request from a person in the room or via phone remote.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PersonTurnRequest {
    /// Monotonic arrival sequence number (determines FIFO answer order).
    pub seq: u64,
    /// Stable speaker identifier (`"owner"`, `"phone:sam"`, etc.).
    pub speaker_id: String,
    /// Display name supplied by the phone remote, if any.
    pub caller_name: Option<String>,
    /// Owner vs. second person / guest.
    pub role: SpeakerRole,
    /// Utterance or request text.
    pub text: String,
    /// Arrival timestamp in session seconds.
    pub arrived_at_secs: f64,
    /// Optional topic key (e.g. `"night_mode"`, `"ambient"`) for conflict detection.
    pub wish_topic: Option<String>,
    /// Explicit flag indicating this request contradicts the owner's wish.
    pub contrary_to_owner: bool,
}

/// How the companion should respond to the next queued turn.
#[derive(Debug, Clone, PartialEq)]
pub enum QueuedTurnOutcome {
    /// Answer directly in arrival order, addressing `caller_name` if provided.
    AnswerDirect {
        /// Original turn request.
        request: PersonTurnRequest,
        /// `"<Name>, "` when a phone caller name exists, otherwise empty.
        addressed_prefix: String,
    },
    /// A second person's contrary wish becomes a polite question rather than overriding the owner.
    AskOwnerConfirmation {
        /// Original turn request.
        request: PersonTurnRequest,
        /// Polite confirmation question posed to the owner.
        question: String,
    },
}

/// Normalises typed or spoken phrases and detects one-word/short hush commands.
#[must_use]
pub fn is_hush_phrase(text: &str) -> bool {
    let norm = normalise_command(text);
    matches!(
        norm.as_str(),
        "sh" | "shh"
            | "shhh"
            | "shhhh"
            | "hush"
            | "quiet"
            | "be quiet"
            | "quiet please"
            | "not now"
            | "not now please"
            | "stop talking"
    )
}

/// Detects `"go away"` dismissal commands.
#[must_use]
pub fn is_go_away_phrase(text: &str) -> bool {
    let norm = normalise_command(text);
    matches!(norm.as_str(), "go away" | "hide" | "leave" | "dismiss")
}

/// Detects explicit summon phrases that call a hushed or hidden companion back.
#[must_use]
pub fn is_call_back_phrase(text: &str) -> bool {
    let norm = normalise_command(text);
    matches!(
        norm.as_str(),
        "come back" | "wake up" | "unhush" | "talk again"
    )
}

fn normalise_command(text: &str) -> String {
    text.trim()
        .trim_matches(|c: char| !c.is_ascii_alphanumeric() && !c.is_whitespace())
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_ascii_lowercase()
}

const CONFLICT_PAIRS: &[(&str, &str)] = &[
    ("on", "off"),
    ("enable", "disable"),
    ("start", "stop"),
    ("dim", "bright"),
    ("dark", "bright"),
    ("warm", "cool"),
    ("quiet", "loud"),
    ("mute", "unmute"),
    ("show", "hide"),
];

fn wishes_conflict(owner_wish: &str, guest_wish: &str) -> bool {
    let ow = normalise_command(owner_wish);
    let gw = normalise_command(guest_wish);
    if ow.is_empty() || gw.is_empty() || ow == gw {
        return false;
    }
    for (a, b) in CONFLICT_PAIRS {
        if (ow.contains(a) && gw.contains(b)) || (ow.contains(b) && gw.contains(a)) {
            return true;
        }
    }
    true
}

/// Pure manners state machine for hushing, hiding, rate-limiting, and multi-person turn queues.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CompanionManners {
    /// Configured chattiness policy (`OnlyWhenAsked` by default).
    pub talk_policy: TalkPolicy,
    /// Session clock timestamp when the active hush expires (`None` if not hushed).
    pub hush_until_secs: Option<f64>,
    /// Local wall-clock minutes past midnight (`0..1440`) when hush expires, for `"Quiet until HH:MM"`.
    pub hush_until_wall_mins: Option<u16>,
    /// Session clock timestamp until which the silent nod beat displays.
    pub nod_until_secs: Option<f64>,
    /// True after *Go away* until explicitly called back.
    pub hidden_until_called: bool,
    /// Consecutive hush count without an intervening invited conversation.
    pub consecutive_hushes: u32,
    /// Session clock timestamp until which the hourly speak-first quota is halved to 1/hr.
    pub halved_limit_until_secs: Option<f64>,
    /// Rolling timestamps (seconds) of unprompted speeches emitted in the last hour.
    pub unprompted_spoken_at: VecDeque<f64>,
    /// Most recent hush source for telemetry and testing.
    pub last_hush_source: Option<HushSource>,
    /// Start timestamp of continuous open-palm gesture hold.
    open_hand_since: Option<f64>,
    /// Prevents repeated re-hushing while the same open-palm hold continues past 1.0 s.
    open_hand_triggered: bool,
    /// Next monotonic sequence number for queued multi-person turns.
    next_turn_seq: u64,
    /// FIFO arrival-ordered turn queue across multiple speakers.
    pub turn_queue: VecDeque<PersonTurnRequest>,
    /// Latest recorded owner wishes per topic for detecting contrary guest requests.
    pub owner_wishes: BTreeMap<String, String>,
}

impl Default for CompanionManners {
    fn default() -> Self {
        Self {
            talk_policy: TalkPolicy::OnlyWhenAsked,
            hush_until_secs: None,
            hush_until_wall_mins: None,
            nod_until_secs: None,
            hidden_until_called: false,
            consecutive_hushes: 0,
            halved_limit_until_secs: None,
            unprompted_spoken_at: VecDeque::new(),
            last_hush_source: None,
            open_hand_since: None,
            open_hand_triggered: false,
            next_turn_seq: 1,
            turn_queue: VecDeque::new(),
            owner_wishes: BTreeMap::new(),
        }
    }
}

impl CompanionManners {
    /// Hushes the companion for `duration_secs` starting at `now_secs`, answering with a silent nod.
    pub fn hush_for_secs(&mut self, duration_secs: f64, now_secs: f64) {
        self.hush_with_source(duration_secs, now_secs, None, HushSource::CardButton);
    }

    /// Hushes the companion from `source`, optionally anchoring `"Quiet until HH:MM"` to local
    /// wall-clock `local_secs_since_midnight`.
    pub fn hush_with_source(
        &mut self,
        duration_secs: f64,
        now_secs: f64,
        local_secs_since_midnight: Option<u32>,
        source: HushSource,
    ) {
        let dur = if duration_secs.is_finite() {
            duration_secs.max(1.0)
        } else {
            DEFAULT_HUSH_SECS
        };
        self.hush_until_secs = Some(now_secs + dur);
        self.hush_until_wall_mins = local_secs_since_midnight.map(|local_secs| {
            let total_secs = u64::from(local_secs) + dur.round() as u64;
            ((total_secs / 60) % 1440) as u16
        });
        self.nod_until_secs = Some(now_secs + NOD_DURATION_SECS);
        self.last_hush_source = Some(source);
        self.consecutive_hushes = self.consecutive_hushes.saturating_add(1);
        if self.consecutive_hushes >= 2 {
            self.halved_limit_until_secs = Some(now_secs + CONSECUTIVE_HUSH_PENALTY_SECS);
        }
    }

    /// Tracks a held open-palm gesture; hushes for 1 hour once held for [`OPEN_HAND_HUSH_SECS`].
    /// Returns `true` on the tick the hush triggers.
    pub fn update_open_hand(
        &mut self,
        open_palm_held: bool,
        now_secs: f64,
        local_secs_since_midnight: Option<u32>,
    ) -> bool {
        if !open_palm_held {
            self.open_hand_since = None;
            self.open_hand_triggered = false;
            return false;
        }
        let since = *self.open_hand_since.get_or_insert(now_secs);
        if !self.open_hand_triggered && (now_secs - since) >= OPEN_HAND_HUSH_SECS {
            self.open_hand_triggered = true;
            self.hush_with_source(
                DEFAULT_HUSH_SECS,
                now_secs,
                local_secs_since_midnight,
                HushSource::OpenHandGesture,
            );
            return true;
        }
        false
    }

    /// Hides the companion until explicitly called back (`call_back`).
    pub fn go_away(&mut self) {
        self.hidden_until_called = true;
    }

    /// Explicitly summons the companion back from *Go away* or an active hush.
    pub fn call_back(&mut self) {
        self.hidden_until_called = false;
        self.hush_until_secs = None;
        self.hush_until_wall_mins = None;
        self.nod_until_secs = None;
    }

    /// Applies persisted per-computer [`crate::companion_hush::CompanionHushState`] onto a
    /// session at `(now_secs, now_unix_secs)`. A hush whose end passed while closed is cleared.
    pub fn apply_hush_state(
        &mut self,
        saved: &crate::companion_hush::CompanionHushState,
        now_secs: f64,
        now_unix_secs: i64,
    ) {
        self.talk_policy = saved.talk_policy;
        self.hidden_until_called = saved.hidden_until_called;
        let rem = saved.remaining_hush_secs(now_unix_secs);
        if rem > 0 {
            self.hush_until_secs = Some(now_secs + rem as f64);
        } else {
            self.hush_until_secs = None;
            self.hush_until_wall_mins = None;
        }
    }

    /// Resets the consecutive-hush streak after an invited user conversation.
    pub fn record_invited_conversation(&mut self) {
        self.consecutive_hushes = 0;
    }

    /// The show clock did not count `seconds` (see [`crate::show_clock`]): *Quiet until 21:30*
    /// is still over at 21:30, and an hour's or a week's limit is as long as it says.
    pub fn missed(&mut self, seconds: f64) {
        crate::show_clock::sooner(&mut self.hush_until_secs, seconds);
        crate::show_clock::sooner(&mut self.halved_limit_until_secs, seconds);
        for spoken in &mut self.unprompted_spoken_at {
            *spoken -= seconds;
        }
    }

    /// True while the hush timer is still active at `now_secs`.
    #[must_use]
    pub fn is_hushed(&self, now_secs: f64) -> bool {
        self.hush_until_secs.is_some_and(|until| now_secs < until)
    }

    /// True while hidden by [`Self::go_away`].
    #[must_use]
    pub const fn is_hidden(&self) -> bool {
        self.hidden_until_called
    }

    /// True while the silent acknowledgement nod after hushing is still active.
    #[must_use]
    pub fn is_nodding(&self, now_secs: f64) -> bool {
        self.nod_until_secs.is_some_and(|until| now_secs < until)
    }

    /// Returns `"Quiet until HH:MM"` while hushed, or `None` when not hushed.
    #[must_use]
    pub fn quiet_until_label(&self, now_secs: f64) -> Option<String> {
        let until = self.hush_until_secs?;
        if now_secs >= until {
            return None;
        }
        let mins = self.hush_until_wall_mins.unwrap_or_else(|| {
            let secs = until.max(0.0).round() as u64;
            ((secs / 60) % 1440) as u16
        });
        let hh = mins / 60;
        let mm = mins % 60;
        Some(format!("Quiet until {hh:02}:{mm:02}"))
    }

    /// Effective unprompted speak-first hourly cap (`2` normally, `1` for 7 days after 2 hushes).
    #[must_use]
    pub fn max_unprompted_per_hour(&self, now_secs: f64) -> usize {
        if self
            .halved_limit_until_secs
            .is_some_and(|until| now_secs < until)
        {
            HALVED_UNPROMPTED_PER_HOUR
        } else {
            MAX_UNPROMPTED_PER_HOUR
        }
    }

    fn prune_rate_window(&mut self, now_secs: f64) {
        while let Some(&oldest) = self.unprompted_spoken_at.front() {
            if now_secs - oldest >= RATE_WINDOW_SECS {
                self.unprompted_spoken_at.pop_front();
            } else {
                break;
            }
        }
    }

    /// Checks whether the companion may speak first unprompted for `reason` under `ctx`.
    #[must_use]
    pub fn can_speak_first(
        &mut self,
        reason: UnpromptedReason,
        ctx: SpeechContext,
    ) -> SpeakDecision {
        if ctx.blackout {
            return SpeakDecision::LookOnly(QuietReason::Blackout);
        }
        if self.hidden_until_called {
            return SpeakDecision::LookOnly(QuietReason::Hidden);
        }
        if self.is_hushed(ctx.now_secs) {
            return SpeakDecision::LookOnly(QuietReason::Hushed);
        }
        match ctx.talk_policy {
            TalkPolicy::NeverSpeaks => {
                return SpeakDecision::LookOnly(QuietReason::NeverSpeaksPolicy)
            }
            TalkPolicy::OnlyWhenAsked => {
                return SpeakDecision::LookOnly(QuietReason::OnlyWhenAskedPolicy);
            }
            TalkPolicy::NowAndThen => {}
        }
        if !reason.is_owner_requested() {
            return SpeakDecision::LookOnly(QuietReason::NotOwnerRequested);
        }
        if ctx.night_active {
            return SpeakDecision::LookOnly(QuietReason::NightQuietHours);
        }
        if ctx.focus_muted {
            return SpeakDecision::LookOnly(QuietReason::FocusMode);
        }
        if ctx.show_song_running {
            return SpeakDecision::LookOnly(QuietReason::ShowSongRunning);
        }
        if ctx.game_running {
            return SpeakDecision::LookOnly(QuietReason::GameRunning);
        }
        self.prune_rate_window(ctx.now_secs);
        let cap = self.max_unprompted_per_hour(ctx.now_secs);
        if self.unprompted_spoken_at.len() >= cap {
            return SpeakDecision::LookOnly(QuietReason::RateLimited);
        }
        SpeakDecision::Speak
    }

    /// Checks [`Self::can_speak_first`] and, if permitted, records one speak-first quota slot.
    pub fn try_speak_first(
        &mut self,
        reason: UnpromptedReason,
        ctx: SpeechContext,
    ) -> SpeakDecision {
        let decision = self.can_speak_first(reason, ctx);
        if decision == SpeakDecision::Speak {
            self.unprompted_spoken_at.push_back(ctx.now_secs);
        }
        decision
    }

    /// Checks whether the companion may speak aloud when replying directly to a person.
    #[must_use]
    pub fn can_reply_to_person(&self, ctx: SpeechContext) -> SpeakDecision {
        if ctx.blackout {
            return SpeakDecision::LookOnly(QuietReason::Blackout);
        }
        if self.hidden_until_called {
            return SpeakDecision::LookOnly(QuietReason::Hidden);
        }
        if self.is_hushed(ctx.now_secs) {
            return SpeakDecision::LookOnly(QuietReason::Hushed);
        }
        if ctx.talk_policy == TalkPolicy::NeverSpeaks {
            return SpeakDecision::LookOnly(QuietReason::NeverSpeaksPolicy);
        }
        if ctx.focus_muted {
            return SpeakDecision::LookOnly(QuietReason::FocusMode);
        }
        SpeakDecision::Speak
    }

    /// Records the owner's wish for `topic` so contrary guest requests become questions.
    pub fn record_owner_wish(&mut self, topic: impl Into<String>, value: impl Into<String>) {
        let topic = topic.into().trim().to_ascii_lowercase();
        let value = value.into().trim().to_string();
        if !topic.is_empty() && !value.is_empty() {
            self.owner_wishes.insert(topic, value);
        }
    }

    /// Enqueues a person's turn in strict arrival order and returns its sequence number.
    pub fn enqueue_turn(
        &mut self,
        speaker_id: impl Into<String>,
        caller_name: Option<String>,
        role: SpeakerRole,
        text: impl Into<String>,
        wish_topic: Option<String>,
        contrary_to_owner: bool,
        arrived_at_secs: f64,
    ) -> u64 {
        let seq = self.next_turn_seq;
        self.next_turn_seq = seq.saturating_add(1);
        let text = text.into();
        let clean_name = caller_name
            .map(|n| n.trim().to_string())
            .filter(|n| !n.is_empty());
        let clean_topic = wish_topic
            .map(|t| t.trim().to_ascii_lowercase())
            .filter(|t| !t.is_empty());
        if role == SpeakerRole::Owner {
            if let Some(ref topic) = clean_topic {
                self.record_owner_wish(topic.clone(), text.clone());
            }
        }
        self.turn_queue.push_back(PersonTurnRequest {
            seq,
            speaker_id: speaker_id.into(),
            caller_name: clean_name,
            role,
            text,
            arrived_at_secs,
            wish_topic: clean_topic,
            contrary_to_owner,
        });
        seq
    }

    /// Pops the next queued turn in arrival order and decides whether to answer directly or ask
    /// the owner politely when a second person requests something contrary.
    pub fn pop_next_turn(&mut self) -> Option<QueuedTurnOutcome> {
        let req = self.turn_queue.pop_front()?;
        let conflict = req.role == SpeakerRole::Guest
            && (req.contrary_to_owner
                || req
                    .wish_topic
                    .as_deref()
                    .and_then(|t| self.owner_wishes.get(t))
                    .is_some_and(|owner_val| wishes_conflict(owner_val, &req.text)));
        if conflict {
            let who = req.caller_name.as_deref().unwrap_or("Someone else");
            let wish = req.text.trim();
            let question = format!("{who} asked: \"{wish}\". Should I do that?");
            return Some(QueuedTurnOutcome::AskOwnerConfirmation {
                request: req,
                question,
            });
        }
        let addressed_prefix = req
            .caller_name
            .as_deref()
            .map_or_else(String::new, |name| format!("{name}, "));
        Some(QueuedTurnOutcome::AnswerDirect {
            request: req,
            addressed_prefix,
        })
    }

    /// Number of queued multi-person turns waiting for an answer.
    #[must_use]
    pub fn pending_turn_count(&self) -> usize {
        self.turn_queue.len()
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn now_then_ctx(now_secs: f64) -> SpeechContext {
        SpeechContext {
            now_secs,
            talk_policy: TalkPolicy::NowAndThen,
            night_active: false,
            focus_muted: false,
            show_song_running: false,
            game_running: false,
            blackout: false,
        }
    }

    #[test]
    fn hush_phrases_and_open_hand_1s_trigger_quiet_nod_and_status_label() {
        for phrase in ["shh", "Shh!", "quiet", "NOT NOW", "quiet please"] {
            assert!(is_hush_phrase(phrase), "{phrase}");
        }
        assert!(!is_hush_phrase("turn on a quiet amber look"));
        assert!(is_go_away_phrase("Go away."));
        assert!(is_call_back_phrase("Come back"));

        let mut m = CompanionManners::default();
        // 21:10 local time = 76200 s; + 3600 s => Quiet until 22:10.
        let local_2110 = 21 * 3600 + 10 * 60;
        assert!(!m.update_open_hand(true, 10.0, Some(local_2110)));
        assert!(!m.update_open_hand(true, 10.9, Some(local_2110)));
        assert!(m.update_open_hand(true, 11.0, Some(local_2110)));
        assert!(m.is_hushed(11.0));
        assert!(m.is_nodding(11.1));
        assert!(!m.is_nodding(12.0));
        assert_eq!(m.last_hush_source, Some(HushSource::OpenHandGesture));
        assert_eq!(
            m.quiet_until_label(11.0).as_deref(),
            Some("Quiet until 22:10")
        );
        assert!(!m.is_hushed(3611.0));
        assert_eq!(m.quiet_until_label(3611.0), None);
    }

    #[test]
    fn speak_first_blocked_in_night_show_game_focus_and_non_owner_chatter() {
        let mut m = CompanionManners::default();
        // Default OnlyWhenAsked never speaks first.
        let mut ctx = now_then_ctx(100.0);
        ctx.talk_policy = TalkPolicy::OnlyWhenAsked;
        assert_eq!(
            m.try_speak_first(UnpromptedReason::OwnerTimer, ctx),
            SpeakDecision::LookOnly(QuietReason::OnlyWhenAskedPolicy)
        );

        // NowAndThen blocks non-owner chatter.
        let mut ctx = now_then_ctx(100.0);
        assert_eq!(
            m.try_speak_first(UnpromptedReason::AmbientChatter, ctx),
            SpeakDecision::LookOnly(QuietReason::NotOwnerRequested)
        );

        // Night, Focus, show song, and game each block speak-first.
        ctx.night_active = true;
        assert_eq!(
            m.try_speak_first(UnpromptedReason::OwnerDoorbell, ctx),
            SpeakDecision::LookOnly(QuietReason::NightQuietHours)
        );
        ctx.night_active = false;

        ctx.focus_muted = true;
        assert_eq!(
            m.try_speak_first(UnpromptedReason::OwnerDoorbell, ctx),
            SpeakDecision::LookOnly(QuietReason::FocusMode)
        );
        ctx.focus_muted = false;

        ctx.show_song_running = true;
        assert_eq!(
            m.try_speak_first(UnpromptedReason::OwnerTimer, ctx),
            SpeakDecision::LookOnly(QuietReason::ShowSongRunning)
        );
        ctx.show_song_running = false;

        ctx.game_running = true;
        assert_eq!(
            m.try_speak_first(UnpromptedReason::OwnerTimer, ctx),
            SpeakDecision::LookOnly(QuietReason::GameRunning)
        );
        ctx.game_running = false;

        assert_eq!(
            m.try_speak_first(UnpromptedReason::OwnerDoorbell, ctx),
            SpeakDecision::Speak
        );
    }

    #[test]
    fn simulated_week_rate_limit_halves_on_two_consecutive_hushes_and_recovers() {
        let mut m = CompanionManners::default();
        // Normal cap is 2 per hour.
        assert_eq!(
            m.try_speak_first(UnpromptedReason::OwnerTimer, now_then_ctx(0.0)),
            SpeakDecision::Speak
        );
        assert_eq!(
            m.try_speak_first(UnpromptedReason::OwnerDoorbell, now_then_ctx(600.0)),
            SpeakDecision::Speak
        );
        assert_eq!(
            m.try_speak_first(UnpromptedReason::OwnerTimer, now_then_ctx(1200.0)),
            SpeakDecision::LookOnly(QuietReason::RateLimited)
        );

        // Two hushes in a row halve the limit to 1/hr for 7 days.
        m.hush_for_secs(DEFAULT_HUSH_SECS, 2000.0);
        assert_eq!(m.max_unprompted_per_hour(2000.0), 2);
        m.hush_for_secs(DEFAULT_HUSH_SECS, 6000.0);
        assert_eq!(m.max_unprompted_per_hour(6000.0), 1);

        // Simulate 7 days hour by hour: once the first hush expires at t=9600, at most 1/hr
        // is allowed for every day in the week.
        for day in 0..7 {
            let base = 10_800.0 + f64::from(day) * 86_400.0;
            assert_eq!(
                m.try_speak_first(UnpromptedReason::OwnerTimer, now_then_ctx(base)),
                SpeakDecision::Speak,
                "day {day} first should pass"
            );
            assert_eq!(
                m.try_speak_first(UnpromptedReason::OwnerDoorbell, now_then_ctx(base + 300.0)),
                SpeakDecision::LookOnly(QuietReason::RateLimited),
                "day {day} second within hour must be halved to 1/hr"
            );
        }

        // After 7 full days past the second hush (6000 + 604800 = 610800), 2/hr returns.
        let after_week = 6000.0 + CONSECUTIVE_HUSH_PENALTY_SECS + 3600.0;
        assert_eq!(m.max_unprompted_per_hour(after_week), 2);
        assert_eq!(
            m.try_speak_first(UnpromptedReason::OwnerTimer, now_then_ctx(after_week)),
            SpeakDecision::Speak
        );
        assert_eq!(
            m.try_speak_first(
                UnpromptedReason::OwnerDoorbell,
                now_then_ctx(after_week + 120.0)
            ),
            SpeakDecision::Speak
        );
    }

    #[test]
    fn multi_person_queue_orders_by_arrival_names_phone_caller_and_asks_on_contrary_wish() {
        let mut m = CompanionManners::default();
        m.enqueue_turn(
            "owner",
            None,
            SpeakerRole::Owner,
            "Dim the ambient wall",
            Some("ambient".into()),
            false,
            1.0,
        );
        m.enqueue_turn(
            "phone:sam",
            Some("Sam".into()),
            SpeakerRole::Guest,
            "What time is the next cue?",
            None,
            false,
            2.0,
        );
        m.enqueue_turn(
            "phone:alex",
            Some("Alex".into()),
            SpeakerRole::Guest,
            "Make the ambient wall bright",
            Some("ambient".into()),
            false,
            3.0,
        );

        match m.pop_next_turn().unwrap() {
            QueuedTurnOutcome::AnswerDirect {
                request,
                addressed_prefix,
            } => {
                assert_eq!(request.seq, 1);
                assert_eq!(addressed_prefix, "");
            }
            QueuedTurnOutcome::AskOwnerConfirmation { .. } => {
                panic!("unexpected outcome for seq 1");
            }
        }
        match m.pop_next_turn().unwrap() {
            QueuedTurnOutcome::AnswerDirect {
                request,
                addressed_prefix,
            } => {
                assert_eq!(request.seq, 2);
                assert_eq!(addressed_prefix, "Sam, ");
            }
            QueuedTurnOutcome::AskOwnerConfirmation { .. } => {
                panic!("unexpected outcome for seq 2");
            }
        }
        match m.pop_next_turn().unwrap() {
            QueuedTurnOutcome::AskOwnerConfirmation { request, question } => {
                assert_eq!(request.seq, 3);
                assert!(question.contains("Alex"));
                assert!(question.contains("Should I do that?"));
            }
            QueuedTurnOutcome::AnswerDirect { .. } => {
                panic!("unexpected outcome for seq 3");
            }
        }
        assert_eq!(m.pending_turn_count(), 0);
    }
}
