//! Unified companion input (`Tell the companion` / `Talk to <name>`): desktop box, speech, and
//! Phone Remote all flow through [`Editor::tell_companion`].
//!
//! Offline requests are understood first by [`lumap_core::companion::understand`] with zero
//! network calls. Only [`Understood::NotMine`] falls back to a connected external AI or Claude
//! (when configured with an API key); otherwise a friendly capability reply with two tailored
//! room examples is shown locally.

#[path = "companion_tell_actions.rs"]
mod actions;

use super::notify::with_manners_mut;
use super::Editor;
use lumap_core::companion::ambient::{AmbientListing, AmbientOp};
use lumap_core::companion::rights::CompanionAsker;
use lumap_core::companion::understand::{
    format_local_time, local_reply_varied, not_mine_reply_varied, understand,
    what_can_you_do_reply_varied, FailedPhraseLog, LocalIntent, TalkContext, Understood,
};
use lumap_core::companion::{CompanionCommand, CompanionEventKind, CompanionMood};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::VecDeque;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// How recently the event feed must have been read for an outside AI to count as listening.
pub const LISTENING_SECS: u64 = 30;
/// How long an outside AI has to answer before lumap falls back to Co-Pilot or local examples.
pub const OUTSIDE_AI_TIMEOUT_SECS: u64 = 15;
/// The longest message kept, in characters.
pub const MAX_MESSAGE_CHARS: usize = 2000;
/// Maximum conversation turns kept in memory (never written to disk).
pub const MAX_TELL_TURNS: usize = 32;

/// Where a companion message came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TellFrom {
    /// Typed in lumap's desktop box (or Ctrl+K).
    #[default]
    Lumap,
    /// Spoken through the microphone STT bridge.
    Speech,
    /// Sent from the Phone Remote Companion tab.
    Phone,
}

impl TellFrom {
    /// Wire slug recorded on `user_message` events.
    #[must_use]
    pub const fn slug(self) -> &'static str {
        match self {
            Self::Lumap => "lumap",
            Self::Speech => "speech",
            Self::Phone => "phone",
        }
    }
}

/// Who spoke a turn in the conversation stream.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TellSpeaker {
    /// Spoken or typed by the person in the room.
    You,
    /// Reply generated locally or by the companion AI.
    Companion,
}

/// One turn in the in-memory companion conversation stream.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TellTurn {
    /// Monotonic turn identifier.
    pub id: u64,
    /// Who spoke this turn (`you` or `companion`).
    pub speaker: TellSpeaker,
    /// Input channel used to deliver the turn.
    pub from: TellFrom,
    /// Spoken or shown turn text.
    pub text: String,
    /// True when this turn made an undoable change on the room.
    pub can_undo: bool,
    /// True once this turn has been undone.
    pub undone: bool,
    /// Human-readable description shown on the undo chip.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub undo_label: Option<String>,
    /// Undo stack depth before this turn executed (in-memory only).
    #[serde(skip)]
    pub undo_before_len: Option<usize>,
    /// Who asked for the change this turn made, for *Undo what it did tonight* (in-memory only).
    #[serde(skip)]
    pub asker: Option<CompanionAsker>,
}

/// Who answers what the person types or says to the companion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Listener {
    /// Handled offline on this computer by `understand`.
    Local,
    /// An outside AI read the companion's event feed in the last [`LISTENING_SECS`].
    OutsideAi,
    /// No outside AI is listening, and lumap's own Claude Co-Pilot is set up.
    CoPilot,
    /// Neither: handled locally when possible, friendly room examples otherwise.
    Nobody,
}

impl Listener {
    /// The `answered_by` value on the `user_message` event.
    #[must_use]
    pub const fn slug(self) -> &'static str {
        match self {
            Self::Local => "local",
            Self::OutsideAi => "outside_ai",
            Self::CoPilot => "copilot",
            Self::Nobody => "nobody",
        }
    }

    /// Who will answer, as the companion card says it.
    #[must_use]
    pub const fn says(self) -> &'static str {
        match self {
            Self::Local => "Answered on this computer. Nothing is sent.",
            Self::OutsideAi => {
                "Your connected AI will answer (it read the companion's events in the last 30 seconds)."
            }
            Self::CoPilot => {
                "The Co-Pilot will answer: no outside AI has read the companion's events in the last 30 seconds."
            }
            Self::Nobody => "Answers on this computer. Nothing is sent.",
        }
    }
}

/// True when `ANTHROPIC_API_KEY` is present and non-empty in the environment.
#[must_use]
pub fn anthropic_key_set() -> bool {
    std::env::var("ANTHROPIC_API_KEY").is_ok_and(|k| !k.trim().is_empty())
}

/// A message sent to an outside AI that has not yet been answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingOutsideAi {
    /// Original user message.
    pub text: String,
    /// Where the message came from.
    pub from: TellFrom,
    /// Who sent it, so a fallback Claude run keeps their rights.
    pub asker: CompanionAsker,
    /// Which phone sent it, for a guest's 20 seconds.
    pub who: Option<String>,
    /// When it was sent to the outside AI.
    pub sent_at: Instant,
}

/// The unified box's state on the companion runtime.
#[derive(Debug)]
#[allow(clippy::struct_excessive_bools)]
pub struct CompanionTell {
    /// What is typed in the box and not yet sent.
    pub draft: String,
    /// When `/lab/companion/events.json` was last read.
    pub feed_read_at: Option<Instant>,
    /// The Co-Pilot is ready (`enabled && key present && last try succeeded`).
    pub copilot_ready: bool,
    /// Optional test override for whether a Claude API key is present (`None` checks OS store / env).
    pub claude_key_override: Option<bool>,
    /// True when a Claude API key is available from the OS store or env var (synced by app).
    pub claude_key_present: bool,
    /// True until a Claude network/API failure occurs (synced by app).
    pub claude_last_try_ok: bool,
    /// Cumulative USD spent today by Claude (synced by app for display on the Companion card).
    pub claude_today_usd: f64,
    /// Configured daily USD spending limit for companion Claude runs.
    pub claude_day_limit_usd: f64,
    /// Messages waiting for the Co-Pilot to answer, oldest first.
    pub for_copilot: Vec<String>,
    /// Non-local message sent to an outside AI, cleared on reply or after 15 s fallback.
    pub pending_outside_ai: Option<PendingOutsideAi>,
    /// Who answered the last message sent, for the card.
    pub last_sent_to: Option<Listener>,
    pub(super) waiting: Option<Instant>,
    /// Short-term 2-minute conversation memory for follow-ups.
    pub context: TalkContext,
    /// Recent conversation turns shown on desktop and Phone Remote (in memory only).
    pub turns: VecDeque<TellTurn>,
    /// Monotonic turn id counter.
    pub next_turn_id: u64,
    /// Private in-memory ring buffer of `NotMine` phrases (never written to disk).
    pub failed_phrases: FailedPhraseLog,
    /// Temporary Focus / Do Not Disturb flag set by voice/text command.
    pub focus_mode: bool,
    /// Optional silence-until timestamp from `"quiet for N minutes"`.
    pub quiet_until: Option<Instant>,
    /// Last spoken/changed status summary.
    pub last_error: Option<String>,
    /// Set by `LocalIntent::Stop` so an in-flight Co-Pilot companion run cancels on the next tick.
    pub stop_requested: bool,
    reply_cursor: usize,
}

impl Default for CompanionTell {
    fn default() -> Self {
        Self {
            draft: String::new(),
            feed_read_at: None,
            copilot_ready: false,
            claude_key_override: None,
            claude_key_present: false,
            claude_last_try_ok: true,
            claude_today_usd: 0.0,
            claude_day_limit_usd: crate::settings::DEFAULT_COMPANION_DAY_LIMIT_USD,
            for_copilot: Vec::new(),
            pending_outside_ai: None,
            last_sent_to: None,
            waiting: None,
            context: TalkContext::default(),
            turns: VecDeque::new(),
            next_turn_id: 0,
            failed_phrases: FailedPhraseLog::default(),
            focus_mode: false,
            quiet_until: None,
            last_error: None,
            stop_requested: false,
            reply_cursor: 0,
        }
    }
}

impl CompanionTell {
    /// Whether a response is still pending.
    pub fn is_waiting(&self) -> bool {
        self.waiting.is_some()
    }

    pub(super) fn clear_waiting(&mut self) {
        self.waiting = None;
        self.pending_outside_ai = None;
    }

    /// Returns a rotating template index so repeated replies never sound identical twice in a row.
    pub(super) fn next_variant(&mut self) -> usize {
        let idx = self.reply_cursor;
        self.reply_cursor = self.reply_cursor.wrapping_add(1);
        idx
    }

    pub(super) fn varied(&mut self, kind: &str, arg: &str) -> String {
        let v = self.next_variant();
        local_reply_varied(kind, arg, v)
    }
    /// True when the Co-Pilot is enabled, a Claude key is present, and the last try succeeded.
    #[must_use]
    pub fn claude_ready(&self) -> bool {
        let key = self
            .claude_key_override
            .unwrap_or_else(|| self.claude_key_present || anthropic_key_set());
        self.copilot_ready && key && self.claude_last_try_ok
    }

    /// True while temporary quiet mode (`quiet for an hour`) is active.
    #[must_use]
    pub fn is_quiet(&self) -> bool {
        self.quiet_until.is_some_and(|until| Instant::now() < until)
    }

    /// Number of undoable companion turns from this session not yet undone.
    #[must_use]
    pub fn active_undo_count(&self) -> usize {
        self.turns
            .iter()
            .filter(|t| t.speaker == TellSpeaker::Companion && t.can_undo && !t.undone)
            .count()
    }

    /// Most recent `max` turns in chronological order.
    #[must_use]
    pub fn recent_turns(&self, max: usize) -> Vec<TellTurn> {
        let len = self.turns.len();
        let skip = len.saturating_sub(max);
        self.turns.iter().skip(skip).cloned().collect()
    }

    pub(super) fn push_turn(
        &mut self,
        speaker: TellSpeaker,
        from: TellFrom,
        text: impl Into<String>,
        can_undo: bool,
        undo_label: Option<String>,
        undo_before_len: Option<usize>,
    ) -> u64 {
        self.next_turn_id = self.next_turn_id.saturating_add(1);
        let id = self.next_turn_id;
        if self.turns.len() >= MAX_TELL_TURNS {
            self.turns.pop_front();
        }
        self.turns.push_back(TellTurn {
            id,
            speaker,
            from,
            text: text.into(),
            can_undo,
            undone: false,
            undo_label,
            undo_before_len,
            asker: None,
        });
        id
    }
}

/// True when the feed was read within `within` of `now`.
#[must_use]
pub fn read_recently(last: Option<Instant>, now: Instant, within: Duration) -> bool {
    last.is_some_and(|t| now.saturating_duration_since(t) <= within)
}

/// Picks who answers external requests: an outside AI when listening, else Claude when set up.
#[must_use]
pub const fn choose(outside_ai: bool, copilot_ready: bool) -> Listener {
    if outside_ai {
        Listener::OutsideAi
    } else if copilot_ready {
        Listener::CoPilot
    } else {
        Listener::Nobody
    }
}

pub(super) fn ok_reply(msg: impl Into<String>) -> (String, bool, Option<CompanionMood>) {
    (msg.into(), true, None)
}

pub(super) fn alert_reply(msg: impl Into<String>) -> (String, bool, Option<CompanionMood>) {
    (msg.into(), true, Some(CompanionMood::Alert))
}

impl Editor {
    /// Notes that the lab read the companion's event feed (`/lab/companion/events.json`).
    pub fn mark_companion_feed_read(&mut self) {
        self.companion.tell.feed_read_at = Some(Instant::now());
    }

    /// True when an outside AI read the companion's event feed in the last [`LISTENING_SECS`].
    #[must_use]
    pub fn outside_ai_listening(&self) -> bool {
        read_recently(
            self.companion.tell.feed_read_at,
            Instant::now(),
            Duration::from_secs(LISTENING_SECS),
        ) || self
            .remote
            .as_ref()
            .is_some_and(|r| r.recent_events_read(LISTENING_SECS))
    }

    /// Who would answer a non-local message now.
    #[must_use]
    pub fn companion_listener(&self) -> Listener {
        choose(
            self.outside_ai_listening(),
            self.companion.tell.claude_ready(),
        )
    }

    /// One honest grey status line for desktop and Phone Remote explaining local vs Claude.
    #[must_use]
    pub fn companion_listener_line(&self) -> &'static str {
        if self.companion.tell.is_quiet() {
            return "Quiet mode on. Nothing is spoken aloud.";
        }
        if self.voice_quiet_words().is_some() {
            return "The room is quiet now: answers are written on the wall, not spoken.";
        }
        match self.companion_listener() {
            Listener::OutsideAi => {
                "Everyday room requests run on this computer. Things I don't know go to your connected AI."
            }
            Listener::CoPilot => {
                "Everyday room requests run on this computer. Things I don't know go to Claude."
            }
            Listener::Local | Listener::Nobody => "Answers on this computer. Nothing is sent.",
        }
    }

    pub(super) fn push_companion_note(&mut self, from: TellFrom, text: &str) {
        self.companion.tell.push_turn(
            TellSpeaker::Companion,
            from,
            text.to_string(),
            false,
            None,
            None,
        );
    }

    /// Unified entry point for desktop box, speech STT, and Phone Remote.
    /// Consults offline `understand` FIRST (zero network calls for local commands) before falling
    /// back to an external AI or Claude if configured.
    ///
    /// Who asked is read from `from`: typed in lumap is the owner, spoken is a voice in the room,
    /// and a phone that says nothing more is treated as a guest's phone (the least trusted). A
    /// road that knows better calls [`Self::tell_companion_as`].
    pub fn tell_companion(&mut self, text: &str, from: TellFrom) -> Option<Listener> {
        let asker = match from {
            TellFrom::Lumap => CompanionAsker::Owner,
            TellFrom::Speech => CompanionAsker::Voice,
            TellFrom::Phone => CompanionAsker::GuestPhone,
        };
        let now = self.sources.time();
        self.tell_companion_as(text, from, asker, None, now)
    }

    /// [`Self::tell_companion`] for speech heard by the microphone, stating whether the utterance
    /// may open the live camera view (talk button held, or the wake name with trusted helper
    /// timestamps).
    pub(super) fn tell_companion_speech(
        &mut self,
        text: &str,
        may_open_camera: bool,
    ) -> Option<Listener> {
        let now = self.sources.time();
        self.tell_companion_inner(
            text,
            TellFrom::Speech,
            CompanionAsker::Voice,
            None,
            now,
            may_open_camera,
        )
    }

    /// [`Self::tell_companion`] for `asker` (and which phone, `who`) at show time `now`: what it
    /// may do, what it asks first and what it never does follow the one rights table
    /// (`lumap_core::companion::rights`).
    pub fn tell_companion_as(
        &mut self,
        text: &str,
        from: TellFrom,
        asker: CompanionAsker,
        who: Option<&str>,
        now: f64,
    ) -> Option<Listener> {
        self.tell_companion_inner(text, from, asker, who, now, true)
    }

    /// [`Self::tell_companion`] for `asker` (and which phone, `who`) at show time `now`, returning
    /// `Err(why)` when refused (guests are answer-only and rate-limited, and never change the room
    /// or make sound).
    pub(super) fn tell_companion_checked(
        &mut self,
        text: &str,
        from: TellFrom,
        asker: CompanionAsker,
        who: Option<&str>,
        now: f64,
        may_open_camera: bool,
    ) -> Result<Option<Listener>, String> {
        let text: String = text.trim().chars().take(MAX_MESSAGE_CHARS).collect();
        if text.is_empty() {
            return Ok(None);
        }
        if !self.project.companion.enabled {
            let msg = "Turn on the AI Companion to tell it things.";
            self.problem(msg);
            return Err(msg.into());
        }
        if asker.is_guest() {
            let answers_ask = self.has_active_companion_ask(now)
                && (super::companion_rights::says_yes(&text)
                    || super::companion_rights::says_no(&text));
            if answers_ask {
                self.bus.guest_questions.check_and_record(
                    who.unwrap_or("guest"),
                    "guest-link",
                    now,
                )?;
                if self.answer_companion_ask_in_words(&text, from, asker, now) {
                    return Ok(Some(Listener::Local));
                }
            }
            return self.tell_companion_guest(&text, from, asker, who, now);
        }
        if self.answer_companion_ask_in_words(&text, from, asker, now) {
            return Ok(Some(Listener::Local));
        }
        self.companion
            .tell
            .push_turn(TellSpeaker::You, from, text.clone(), false, None, None);
        let listing = self.ambient_listing(true);
        match understand(&text, &listing, &self.companion.tell.context) {
            Understood::Do(intent) => {
                if self.local_intent_allowed(&intent, &text, from, asker, who, now) {
                    self.handle_local_intent(&intent, &text, from, &listing, asker);
                }
                Ok(Some(Listener::Local))
            }
            Understood::Ask(q) => {
                self.companion.tell.context.set_question(&q);
                self.push_companion_note(from, &q.message);
                self.nod_companion_briefly();
                self.speak_companion_reply(&q.message, Some(CompanionMood::Alert), Some(15.0));
                self.emit_tell_event(&text, from, asker, Listener::Local);
                self.companion.tell.last_sent_to = Some(Listener::Local);
                self.remote_dirty = true;
                self.status = q.message;
                Ok(Some(Listener::Local))
            }
            Understood::NotMine => {
                self.companion.tell.failed_phrases.record(&text);
                let listener = self.handle_not_mine(&text, from, &listing, asker, who);
                if listener == Listener::OutsideAi && may_open_camera {
                    self.let_camera_view_leave_for(asker, who, Instant::now());
                }
                Ok(Some(listener))
            }
        }
    }

    fn tell_companion_inner(
        &mut self,
        text: &str,
        from: TellFrom,
        asker: CompanionAsker,
        who: Option<&str>,
        now: f64,
        may_open_camera: bool,
    ) -> Option<Listener> {
        self.tell_companion_checked(text, from, asker, who, now, may_open_camera)
            .ok()
            .flatten()
    }

    pub(super) fn nod_companion_briefly(&mut self) {
        let clock = self.companion.turn_clock;
        with_manners_mut(self.session_id, |m| m.nod_until_secs = Some(clock + 0.4));
    }

    pub(super) fn handle_local_intent(
        &mut self,
        intent: &LocalIntent,
        raw_text: &str,
        from: TellFrom,
        listing: &AmbientListing,
        asker: CompanionAsker,
    ) {
        let before_undo = self.history.undo_len();
        let prev_surface = self.intent_prev_surface(intent);
        let candidates = self
            .companion
            .tell
            .context
            .open_question
            .as_ref()
            .map(|q| q.candidates.clone())
            .unwrap_or_default();
        if !matches!(intent, LocalIntent::Stop) {
            self.nod_companion_briefly();
        }
        let (reply, speak_reply, mood) = if asker.is_guest() && matches!(intent, LocalIntent::Stop)
        {
            self.hush_for_guest()
        } else {
            self.execute_local_intent(intent, listing)
        };
        self.history.commit();
        let can_undo = self.history.undo_len() > before_undo;
        let undo_label = can_undo
            .then(|| self.history.undo_label().map(str::to_string))
            .flatten();
        self.companion
            .tell
            .context
            .record_intent(intent, prev_surface.as_deref(), candidates);
        if let LocalIntent::Ambient {
            op: AmbientOp::Put { surface, .. },
            ..
        } = intent
        {
            if let Some(placed) = self
                .project
                .ambient
                .pieces
                .iter()
                .rev()
                .find(|p| p.surface == *surface)
            {
                self.companion.tell.context.last_thing = Some(placed.id.clone());
            }
        }
        self.companion.tell.push_turn(
            TellSpeaker::Companion,
            from,
            reply.clone(),
            can_undo,
            undo_label,
            can_undo.then_some(before_undo),
        );
        if let Some(turn) = self.companion.tell.turns.back_mut() {
            turn.asker = Some(asker);
        }
        if speak_reply {
            self.speak_companion_reply(&reply, mood, None);
        } else {
            if let Some(m) = mood {
                self.companion.mood = m;
                if matches!(m, CompanionMood::Neutral | CompanionMood::Sleepy) {
                    self.companion.turn.set_base_mood(m);
                }
            }
            self.push_companion_render_state(self.companion.turn_clock);
        }
        self.emit_tell_event(raw_text, from, asker, Listener::Local);
        self.companion.tell.last_sent_to = Some(Listener::Local);
        self.remote_dirty = true;
        self.status = reply;
    }

    fn handle_not_mine(
        &mut self,
        text: &str,
        from: TellFrom,
        listing: &AmbientListing,
        asker: CompanionAsker,
        phone: Option<&str>,
    ) -> Listener {
        // A guest never reaches Claude or an outside AI (each would answer on the owner's key):
        // they get the answer the companion gives when no AI is there.
        let who = if asker.is_guest() {
            Listener::Nobody
        } else {
            self.companion_listener()
        };
        self.emit_tell_event(text, from, asker, who);
        let now = Instant::now();
        if who == Listener::CoPilot {
            self.queue_for_copilot(text, asker, phone.map(str::to_string), false);
            self.companion.tell.pending_outside_ai = None;
        } else if who == Listener::OutsideAi {
            self.companion.tell.pending_outside_ai = Some(PendingOutsideAi {
                text: text.to_string(),
                from,
                asker,
                who: phone.map(str::to_string),
                sent_at: now,
            });
        } else if !asker.is_guest() {
            // A guest's message leaves the owner's, still waiting for an outside AI, alone.
            self.companion.tell.pending_outside_ai = None;
        }
        self.companion.tell.last_sent_to = Some(who);
        self.companion.last_activity_at = Some(now);
        let clock = self.companion.turn_clock;
        if who == Listener::Nobody {
            let v = self.companion.tell.next_variant();
            let reply = not_mine_reply_varied(listing, v);
            self.push_companion_note(from, &reply);
            self.nod_companion_briefly();
            self.speak_companion_reply(&reply, None, None);
            self.status = reply;
        } else {
            self.companion.tell.waiting = Some(now);
            self.companion.turn.hear(
                clock,
                false,
                !self.project.companion.speak_audio || self.companion.tell.is_quiet(),
                self.companion.camera_person,
            );
            let fx = self.companion.turn.tick(clock);
            self.companion.mood = fx.mood;
            self.companion.turn_effects = fx;
            self.push_companion_render_state(clock);
            self.status = format!("Told {}. {}", self.project.companion.name, who.says());
        }
        self.remote_dirty = true;
        who
    }

    pub(super) fn emit_tell_event(
        &mut self,
        text: &str,
        from: TellFrom,
        asker: CompanionAsker,
        who: Listener,
    ) {
        let dup_speech = from == TellFrom::Speech
            && self.companion.events.back().is_some_and(|ev| {
                ev.kind == CompanionEventKind::UserSpeech
                    && ev.data.as_ref().and_then(|d| d["transcript"].as_str()) == Some(text)
            });
        if dup_speech {
            return;
        }
        let message = if asker.is_guest() {
            format!("A guest says: {text}")
        } else {
            format!("The person says: {text}")
        };
        let mut data = json!({
            "text": text,
            "from": from.slug(),
            "answered_by": who.slug(),
            "asker": asker.slug(),
        });
        if asker.is_guest() {
            data["guest"] = json!(true);
        }
        self.push_companion_event(CompanionEventKind::UserMessage, message, None, Some(data));
    }

    pub(super) fn speak_companion_reply(
        &mut self,
        text: &str,
        mood: Option<CompanionMood>,
        duration: Option<f64>,
    ) {
        if text.trim().is_empty() {
            return;
        }
        let quiet = self.companion.tell.is_quiet() || self.companion.tell.focus_mode;
        self.apply_companion_command(CompanionCommand::Say {
            text: text.to_string(),
            mood,
            duration,
            speak: (!quiet)
                .then_some(self.project.companion.speak_audio)
                .or(Some(false)),
        });
    }

    fn intent_prev_surface(&self, intent: &LocalIntent) -> Option<String> {
        let id = match intent {
            LocalIntent::Ambient {
                op: AmbientOp::Move { piece, .. } | AmbientOp::Replace { piece, .. },
                ..
            } => Some(piece.as_str()),
            LocalIntent::Ambient {
                op: AmbientOp::Remove { pieces },
                ..
            } => pieces.first().map(String::as_str),
            _ => None,
        }?;
        self.project.ambient.piece(id).map(|p| p.surface.clone())
    }

    pub(super) fn execute_local_intent(
        &mut self,
        intent: &LocalIntent,
        listing: &AmbientListing,
    ) -> (String, bool, Option<CompanionMood>) {
        match intent {
            LocalIntent::Ambient { op, near_pin } => {
                self.run_local_ambient(op, near_pin.as_deref())
            }
            LocalIntent::SwapPieces { a_id, b_id } => self.run_swap_pieces(a_id, b_id),
            LocalIntent::AddMemoryPin {
                surface,
                text,
                near_pin,
                timer_minutes,
            } => self.run_add_pin(surface, text, near_pin.as_deref(), *timer_minutes),
            LocalIntent::RemoveMemoryPin { query } => self.run_remove_pin(query),
            LocalIntent::AvoidPin { pin_phrase } => {
                match self.companion_avoid_pin(pin_phrase, None) {
                    Ok(dz) => (format!("Keeping clear: {}.", dz.label), true, None),
                    Err(u) => (u.message, true, Some(CompanionMood::Alert)),
                }
            }
            LocalIntent::StartTimer {
                duration_secs,
                label,
                surface,
            } => self.run_start_timer(*duration_secs, label, surface.as_deref()),
            LocalIntent::Brightness(change) => self.run_brightness(*change),
            LocalIntent::Quiet { minutes } => self.run_quiet(*minutes),
            LocalIntent::WakeUp => {
                self.companion.tell.quiet_until = None;
                self.companion.tell.focus_mode = false;
                self.ambient_settings(|a| a.sound = true);
                (
                    self.companion.tell.varied("wake_up", ""),
                    true,
                    Some(CompanionMood::Happy),
                )
            }
            LocalIntent::Focus { enabled } => self.run_focus(*enabled),
            LocalIntent::Evening { enabled } => {
                self.set_night_mode(*enabled);
                let msg = if *enabled {
                    "Evening wind-down on."
                } else {
                    "Evening wind-down off."
                };
                (msg.into(), true, None)
            }
            LocalIntent::CompanionMove(target) => self.run_companion_move(target),
            LocalIntent::PinHere { pinned, surface } => {
                self.run_pin_here(*pinned, surface.as_deref())
            }
            LocalIntent::LookAtMe { target } => self.run_look_at(target.as_deref()),
            LocalIntent::SayLiteral { text } => {
                self.apply_companion_command(CompanionCommand::Say {
                    text: text.clone(),
                    mood: Some(CompanionMood::Speaking),
                    duration: None,
                    speak: None,
                });
                (text.clone(), false, None)
            }
            LocalIntent::Undo { all } => self.run_undo(*all),
            LocalIntent::WhatTimeIsIt => (format_local_time(self.local_hour()), true, None),
            LocalIntent::WhatCanYouDo => {
                let v = self.companion.tell.next_variant();
                (what_can_you_do_reply_varied(listing, v), true, None)
            }
            LocalIntent::Stop => {
                self.companion.voice.stop();
                self.companion.speech = None;
                self.companion.tell.waiting = None;
                self.companion.tell.pending_outside_ai = None;
                self.companion.tell.stop_requested = true;
                self.companion.tell.for_copilot.clear();
                self.bus.copilot_askers.clear();
                self.companion.mood = self.companion.turn.finish();
                ("Stopped.".into(), false, None)
            }
        }
    }

    /// A guest's "stop": the companion stops talking, and the owner's Claude run and the
    /// messages waiting for it are left alone.
    fn hush_for_guest(&mut self) -> (String, bool, Option<CompanionMood>) {
        self.companion.voice.stop();
        self.companion.speech = None;
        ("Stopped talking.".into(), false, None)
    }

    fn undo_since(&mut self, target_len: usize) -> usize {
        if self.show_mode {
            self.status = "Leave show mode to undo.".into();
            return 0;
        }
        let mut steps = 0usize;
        while self.history.undo_len() > target_len {
            if !self.undo() {
                break;
            }
            steps += 1;
        }
        if steps > 0 {
            for t in &mut self.companion.tell.turns {
                if t.undo_before_len.is_some_and(|b| b >= target_len) {
                    t.undone = true;
                }
            }
            self.remote_dirty = true;
        }
        steps
    }

    /// Undoes the latest non-undone companion turn if it is at the top of the undo stack.
    pub fn undo_latest_companion_turn(&mut self) -> bool {
        let turn_id = self
            .companion
            .tell
            .turns
            .iter()
            .rev()
            .find(|t| t.speaker == TellSpeaker::Companion && t.can_undo && !t.undone)
            .map(|t| t.id);
        turn_id.is_some_and(|id| self.undo_companion_turn(id))
    }

    /// Undoes a specific companion turn (and any subsequent turns above its undo mark).
    pub fn undo_companion_turn(&mut self, turn_id: u64) -> bool {
        let before_len = self
            .companion
            .tell
            .turns
            .iter()
            .find(|t| t.id == turn_id && t.can_undo && !t.undone)
            .and_then(|t| t.undo_before_len);
        let Some(before_len) = before_len else {
            return false;
        };
        let steps = self.undo_since(before_len);
        if steps > 0 {
            self.status = "Undid companion edit.".into();
        }
        steps > 0
    }

    /// Undoes all companion edits made this session (`Undo what it did tonight`).
    pub fn undo_all_companion_turns(&mut self) -> usize {
        let earliest = self
            .companion
            .tell
            .turns
            .iter()
            .filter(|t| t.speaker == TellSpeaker::Companion && t.can_undo && !t.undone)
            .filter_map(|t| t.undo_before_len)
            .min();
        let Some(earliest) = earliest else {
            return 0;
        };
        let steps = self.undo_since(earliest);
        if steps > 0 {
            self.status = format!("Undid {steps} companion changes.");
        }
        steps
    }

    /// Sends the box's draft ([`Self::tell_companion`]) and clears it when it was sent.
    pub fn send_companion_draft(&mut self) -> Option<Listener> {
        let draft = self.companion.tell.draft.clone();
        let sent = self.tell_companion(&draft, TellFrom::Lumap);
        if sent.is_some() {
            self.companion.tell.draft.clear();
        }
        sent
    }

    /// The oldest message waiting for the Co-Pilot, taken off the queue.
    pub fn take_companion_message(&mut self) -> Option<String> {
        self.take_companion_message_asked().map(|m| m.text)
    }

    /// Records a reply spoken/shown by the Co-Pilot in the companion conversation stream.
    pub fn record_companion_reply(&mut self, from: TellFrom, text: &str) {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return;
        }
        self.push_companion_note(from, trimmed);
        self.remote_dirty = true;
    }

    /// Checks whether an unanswered outside-AI message has waited past 15 s and falls back
    /// to Co-Pilot (when ready) or local room examples. Returns `true` when fallback fired.
    pub fn fallback_outside_ai_at(&mut self, now: Instant) -> bool {
        let Some(pending) = &self.companion.tell.pending_outside_ai else {
            return false;
        };
        if now.saturating_duration_since(pending.sent_at)
            < Duration::from_secs(OUTSIDE_AI_TIMEOUT_SECS)
        {
            return false;
        }
        let Some(pending) = self.companion.tell.pending_outside_ai.take() else {
            return false;
        };
        self.companion.tell.waiting = None;
        if self.companion.tell.claude_ready() && !pending.asker.is_guest() {
            self.queue_for_copilot(&pending.text, pending.asker, pending.who, false);
            self.companion.tell.last_sent_to = Some(Listener::CoPilot);
            self.status = format!(
                "No reply from outside AI after 15 s; handed to {}.",
                self.project.companion.name
            );
        } else {
            let listing = self.ambient_listing(true);
            let v = self.companion.tell.next_variant();
            let reply = format!(
                "The connected AI did not answer. {}",
                not_mine_reply_varied(&listing, v)
            );
            self.push_companion_note(pending.from, &reply);
            self.speak_companion_reply(&reply, None, None);
            self.companion.tell.last_sent_to = Some(Listener::Nobody);
            self.status = reply;
        }
        self.remote_dirty = true;
        true
    }
}

pub(super) fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "companion_tell_tests.rs"]
mod tests;
