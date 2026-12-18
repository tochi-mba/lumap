//! Unified companion input (`Tell the companion` / `Talk to <name>`): desktop box, speech, and
//! Phone Remote all flow through [`Editor::tell_companion`].
//!
//! Offline requests are understood first by [`lumap_core::companion::understand`] with zero
//! network calls. Only [`Understood::NotMine`] falls back to a connected external AI or Claude
//! (when configured with an API key); otherwise a friendly capability reply with two tailored
//! room examples is shown locally.

use super::Editor;
use lumap_core::companion::ambient::{AmbientListing, AmbientOp};
use lumap_core::companion::understand::{
    not_mine_reply, understand, what_can_you_do_reply, BrightnessChange, CompanionMoveTarget,
    FailedPhraseLog, LocalIntent, TalkContext, Understood,
};
use lumap_core::companion::{
    CompanionCommand, CompanionEventKind, CompanionMood, FollowCameraMode,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::VecDeque;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// How recently the event feed must have been read for an outside AI to count as listening.
pub const LISTENING_SECS: u64 = 30;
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

/// The unified box's state on the companion runtime.
#[derive(Debug, Default)]
pub struct CompanionTell {
    /// What is typed in the box and not yet sent.
    pub draft: String,
    /// When `/lab/companion/events.json` was last read.
    pub feed_read_at: Option<Instant>,
    /// The Co-Pilot is enabled in Settings (the app sets this each frame).
    pub copilot_ready: bool,
    /// Optional test override for whether a Claude API key is present (`None` checks env var).
    pub claude_key_override: Option<bool>,
    /// Messages waiting for the Co-Pilot to answer, oldest first.
    pub for_copilot: Vec<String>,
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
}

impl CompanionTell {
    /// True when the Co-Pilot is enabled AND an Anthropic API key is configured.
    #[must_use]
    pub fn claude_ready(&self) -> bool {
        self.copilot_ready && self.claude_key_override.unwrap_or_else(anthropic_key_set)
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

    fn push_turn(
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

    /// Unified entry point for desktop box, speech STT, and Phone Remote.
    /// Consults offline `understand` FIRST (zero network calls for local commands) before falling
    /// back to an external AI or Claude if configured.
    pub fn tell_companion(&mut self, text: &str, from: TellFrom) -> Option<Listener> {
        let text: String = text.trim().chars().take(MAX_MESSAGE_CHARS).collect();
        if text.is_empty() {
            return None;
        }
        if !self.project.companion.enabled {
            self.problem("Turn on the AI Companion to tell it things.");
            return None;
        }
        self.companion
            .tell
            .push_turn(TellSpeaker::You, from, text.clone(), false, None, None);
        let listing = self.ambient_listing(true);
        let understood = understand(&text, &listing, &self.companion.tell.context);
        match understood {
            Understood::Do(intent) => {
                self.handle_local_intent(&intent, &text, from, &listing);
                Some(Listener::Local)
            }
            Understood::Ask(q) => {
                self.companion.tell.context.set_question(&q);
                self.companion.tell.push_turn(
                    TellSpeaker::Companion,
                    from,
                    q.message.clone(),
                    false,
                    None,
                    None,
                );
                self.speak_companion_reply(&q.message, Some(CompanionMood::Alert), Some(15.0));
                self.emit_tell_event(&text, from, Listener::Local);
                self.companion.tell.last_sent_to = Some(Listener::Local);
                self.remote_dirty = true;
                self.status = q.message;
                Some(Listener::Local)
            }
            Understood::NotMine => {
                self.companion.tell.failed_phrases.record(&text);
                Some(self.handle_not_mine(&text, from, &listing))
            }
        }
    }

    fn handle_local_intent(
        &mut self,
        intent: &LocalIntent,
        raw_text: &str,
        from: TellFrom,
        listing: &AmbientListing,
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
        let (reply, speak_reply, mood) = self.execute_local_intent(intent, listing);
        self.history.commit();
        let undo_len_after = self.history.undo_len();
        let can_undo = undo_len_after > before_undo;
        let undo_label = can_undo
            .then(|| self.history.undo_label().map(str::to_string))
            .flatten();
        self.companion
            .tell
            .context
            .record_intent(intent, prev_surface.as_deref(), candidates);
        self.companion.tell.push_turn(
            TellSpeaker::Companion,
            from,
            reply.clone(),
            can_undo,
            undo_label,
            can_undo.then_some(before_undo),
        );
        if speak_reply {
            self.speak_companion_reply(&reply, mood, None);
        }
        self.emit_tell_event(raw_text, from, Listener::Local);
        self.companion.tell.last_sent_to = Some(Listener::Local);
        self.remote_dirty = true;
        self.status = reply;
    }

    fn handle_not_mine(
        &mut self,
        text: &str,
        from: TellFrom,
        listing: &AmbientListing,
    ) -> Listener {
        let who = self.companion_listener();
        self.emit_tell_event(text, from, who);
        if who == Listener::CoPilot {
            self.companion.tell.for_copilot.push(text.to_string());
        }
        self.companion.tell.last_sent_to = Some(who);
        let now = Instant::now();
        self.companion.last_activity_at = Some(now);
        let clock = self.companion.turn_clock;
        if who == Listener::Nobody {
            let reply = not_mine_reply(listing);
            self.companion.tell.push_turn(
                TellSpeaker::Companion,
                from,
                reply.clone(),
                false,
                None,
                None,
            );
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

    fn emit_tell_event(&mut self, text: &str, from: TellFrom, who: Listener) {
        let dup_speech = from == TellFrom::Speech
            && self.companion.events.back().is_some_and(|ev| {
                ev.kind == CompanionEventKind::UserSpeech
                    && ev.data.as_ref().and_then(|d| d["transcript"].as_str()) == Some(text)
            });
        if dup_speech {
            return;
        }
        self.push_companion_event(
            CompanionEventKind::UserMessage,
            format!("The person says: {text}"),
            None,
            Some(json!({
                "text": text,
                "from": from.slug(),
                "answered_by": who.slug(),
            })),
        );
    }

    fn speak_companion_reply(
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
        match intent {
            LocalIntent::Ambient {
                op: AmbientOp::Move { piece, .. } | AmbientOp::Replace { piece, .. },
                ..
            } => self.project.ambient.piece(piece).map(|p| p.surface.clone()),
            LocalIntent::Ambient {
                op: AmbientOp::Remove { pieces },
                ..
            } => pieces
                .first()
                .and_then(|id| self.project.ambient.piece(id))
                .map(|p| p.surface.clone()),
            _ => None,
        }
    }

    fn execute_local_intent(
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
                    "Awake and listening.".into(),
                    true,
                    Some(CompanionMood::Happy),
                )
            }
            LocalIntent::Focus { enabled } => {
                self.companion.tell.focus_mode = *enabled;
                if *enabled {
                    self.companion.voice.stop();
                    self.ambient_settings(|a| a.sound = false);
                    (
                        "Focus mode on. Keeping quiet.".into(),
                        false,
                        Some(CompanionMood::Neutral),
                    )
                } else {
                    ("Focus mode off.".into(), true, Some(CompanionMood::Neutral))
                }
            }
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
            LocalIntent::Undo { all } => {
                let msg = if *all {
                    let n = self.undo_all_companion_turns();
                    if n > 0 {
                        format!("Undid {n} changes.")
                    } else {
                        "Nothing to undo.".into()
                    }
                } else if self.undo_latest_companion_turn() {
                    "Undid the last change.".into()
                } else {
                    "Nothing to undo.".into()
                };
                (msg, true, None)
            }
            LocalIntent::WhatTimeIsIt => (format_local_time(self.local_hour()), true, None),
            LocalIntent::WhatCanYouDo => (what_can_you_do_reply(listing), true, None),
            LocalIntent::Stop => {
                self.companion.voice.stop();
                self.companion.speech = None;
                self.companion.tell.for_copilot.clear();
                self.companion.mood = self.companion.turn.finish();
                ("Stopped.".into(), false, None)
            }
        }
    }

    fn run_local_ambient(
        &mut self,
        op: &AmbientOp,
        near_pin: Option<&str>,
    ) -> (String, bool, Option<CompanionMood>) {
        if let (
            AmbientOp::Put {
                choice,
                surface,
                zone: None,
            },
            Some(pin),
        ) = (op, near_pin)
        {
            if let Some(why) = self.ambient_change_blocked() {
                return (why, true, Some(CompanionMood::Alert));
            }
            return match self.ambient_put_near_pin(choice, surface, pin) {
                Ok(()) => {
                    self.history
                        .name_top(format!("Companion: put {} by {pin}", choice.name));
                    (
                        format!("Done, {} is on {surface} by the {pin}.", choice.name),
                        true,
                        None,
                    )
                }
                Err(why) => (why, true, Some(CompanionMood::Alert)),
            };
        }
        match self.ambient_apply(op, "Companion") {
            Ok(says) => (format!("Done: {says}."), true, None),
            Err(why) => (why, true, Some(CompanionMood::Alert)),
        }
    }

    fn run_swap_pieces(&mut self, a_id: &str, b_id: &str) -> (String, bool, Option<CompanionMood>) {
        if let Some(why) = self.ambient_change_blocked() {
            return (why, true, Some(CompanionMood::Alert));
        }
        let (a_id, b_id) = (a_id.to_string(), b_id.to_string());
        let ok = self.edit_ambient_named(&format!("Companion: swap {a_id} and {b_id}"), |p| {
            let Some(ia) = p.ambient.pieces.iter().position(|x| x.id == a_id) else {
                return;
            };
            let Some(ib) = p.ambient.pieces.iter().position(|x| x.id == b_id) else {
                return;
            };
            let (sa, za) = (
                p.ambient.pieces[ia].surface.clone(),
                p.ambient.pieces[ia].zone,
            );
            let (sb, zb) = (
                p.ambient.pieces[ib].surface.clone(),
                p.ambient.pieces[ib].zone,
            );
            p.ambient.pieces[ia].surface = sb;
            p.ambient.pieces[ia].zone = zb;
            p.ambient.pieces[ib].surface = sa;
            p.ambient.pieces[ib].zone = za;
        });
        if ok {
            (format!("Swapped {a_id} and {b_id}."), true, None)
        } else {
            (
                "Could not swap those pieces.".into(),
                true,
                Some(CompanionMood::Alert),
            )
        }
    }

    fn run_add_pin(
        &mut self,
        surface: &str,
        text: &str,
        near_pin: Option<&str>,
        timer_minutes: Option<u32>,
    ) -> (String, bool, Option<CompanionMood>) {
        let mut anchor = [0.5_f32, 0.5_f32];
        if let (Some(pin), Some(s)) = (near_pin, self.project.surface(surface)) {
            if let Some(p) = s.pins.iter().find(|p| p.name.eq_ignore_ascii_case(pin)) {
                anchor = [
                    if p.at.x < 0.5 {
                        (p.at.x as f32 + 0.16).min(0.9)
                    } else {
                        (p.at.x as f32 - 0.16).max(0.1)
                    },
                    (p.at.y as f32).clamp(0.12, 0.88),
                ];
            }
        }
        let due = timer_minutes.map(|m| unix_now().saturating_add(u64::from(m) * 60));
        match self.add_memory_pin(surface, anchor, text, None, due, None) {
            Ok(placed) => (
                format!(
                    "Pinned \"{}\" on {}.",
                    placed.pin.text, placed.pin.surface_id
                ),
                true,
                None,
            ),
            Err(why) => (why, true, Some(CompanionMood::Alert)),
        }
    }

    fn run_remove_pin(&mut self, query: &str) -> (String, bool, Option<CompanionMood>) {
        let q = query.trim().to_ascii_lowercase();
        let found = self
            .project
            .memory_pins
            .pins
            .iter()
            .find(|p| {
                !p.dismissed
                    && (p.id.eq_ignore_ascii_case(&q) || p.text.to_ascii_lowercase().contains(&q))
            })
            .map(|p| (p.id.clone(), p.text.clone()));
        match found {
            Some((id, text)) if self.dismiss_memory_pin(&id) => {
                (format!("Unpinned \"{text}\"."), true, None)
            }
            _ => (
                format!("No pinned note matching \"{query}\"."),
                true,
                Some(CompanionMood::Alert),
            ),
        }
    }

    fn run_start_timer(
        &mut self,
        duration_secs: u64,
        label: &str,
        surface: Option<&str>,
    ) -> (String, bool, Option<CompanionMood>) {
        let due = unix_now().saturating_add(duration_secs);
        let sid = surface
            .map(str::to_string)
            .or_else(|| self.project.surfaces.first().map(|s| s.id.clone()));
        if let Some(target) = sid {
            match self.add_memory_pin(&target, [0.5, 0.5], label, None, Some(due), None) {
                Ok(_) => (format!("Started {label} on {target}."), true, None),
                Err(why) => (why, true, Some(CompanionMood::Alert)),
            }
        } else {
            self.apply_companion_command(CompanionCommand::Card {
                title: "Timer".into(),
                body: label.to_string(),
                bullets: Vec::new(),
                progress: Some(0.0),
                clear: false,
            });
            (format!("Started {label}."), true, None)
        }
    }

    fn run_brightness(
        &mut self,
        change: BrightnessChange,
    ) -> (String, bool, Option<CompanionMood>) {
        let cur = self.project.ambient.level;
        let next = match change {
            BrightnessChange::Brighter => (cur + 0.15).min(1.0),
            BrightnessChange::Dimmer => (cur - 0.15).max(0.1),
            BrightnessChange::Set(v) => v.clamp(0.05, 1.0),
        };
        self.ambient_settings(|a| a.level = next);
        (format!("Brightness at {:.0}%.", next * 100.0), true, None)
    }

    fn run_quiet(&mut self, minutes: Option<u32>) -> (String, bool, Option<CompanionMood>) {
        self.companion.voice.stop();
        self.companion.speech = None;
        self.ambient_settings(|a| a.sound = false);
        self.companion.tell.quiet_until =
            minutes.map(|m| Instant::now() + Duration::from_secs(u64::from(m) * 60));
        let msg = match minutes {
            Some(60) => "Quiet for an hour.".to_string(),
            Some(m) => format!("Quiet for {m} minutes."),
            None => "Quiet now.".to_string(),
        };
        (msg, false, Some(CompanionMood::Sleepy))
    }

    fn run_companion_move(
        &mut self,
        target: &CompanionMoveTarget,
    ) -> (String, bool, Option<CompanionMood>) {
        match target {
            CompanionMoveTarget::Home => {
                let home = self.project.companion.home;
                self.apply_companion_command(CompanionCommand::Move {
                    x: Some(home[0]),
                    y: Some(home[1]),
                    surface: None,
                    size: None,
                    instant: false,
                });
                ("Back home.".into(), true, None)
            }
            CompanionMoveTarget::BesideUser => {
                let pos = self.companion.camera_person.unwrap_or([0.5, 0.45]);
                self.apply_companion_command(CompanionCommand::Move {
                    x: Some(pos[0]),
                    y: Some(pos[1]),
                    surface: None,
                    size: None,
                    instant: false,
                });
                ("Coming over.".into(), true, None)
            }
            CompanionMoveTarget::Surface(sid) => {
                self.apply_companion_command(CompanionCommand::Move {
                    x: None,
                    y: None,
                    surface: Some(sid.clone()),
                    size: None,
                    instant: false,
                });
                (format!("Moved to {sid}."), true, None)
            }
        }
    }

    fn run_pin_here(
        &mut self,
        pinned: bool,
        surface: Option<&str>,
    ) -> (String, bool, Option<CompanionMood>) {
        if self.project.followers.slots.is_empty() {
            self.companion_settings(|c| {
                c.follow_camera = if pinned {
                    FollowCameraMode::Off
                } else {
                    FollowCameraMode::BesideUser
                };
            });
            (
                if pinned {
                    "Staying put here."
                } else {
                    "Following again."
                }
                .into(),
                true,
                None,
            )
        } else if pinned {
            if let Some(sid) = surface {
                let ids: Vec<String> = self
                    .project
                    .followers
                    .slots
                    .iter()
                    .map(|s| s.id.clone())
                    .collect();
                for id in ids {
                    self.pin_follower_slot(&id, Some(sid));
                }
            } else {
                self.pin_all_followers_here();
            }
            ("Pinned screens here.".into(), true, None)
        } else {
            self.unpin_all_followers();
            ("Following again.".into(), true, None)
        }
    }

    fn run_look_at(&mut self, target: Option<&str>) -> (String, bool, Option<CompanionMood>) {
        if let Some(phrase) = target {
            return match self.point_companion_at(phrase) {
                Ok(ray) => (format!("Looking at {}.", ray.target_label), true, None),
                Err(u) => (u.message, true, Some(CompanionMood::Alert)),
            };
        }
        if let (Some(proj), Some(pos)) = (self.companion_projector(), self.companion.camera_person)
        {
            self.point_companion_to(&proj, pos, "you");
        }
        self.apply_companion_command(CompanionCommand::SetMood(CompanionMood::Listening));
        ("Looking at you.".into(), true, None)
    }

    /// Undoes the latest non-undone companion turn if it is at the top of the undo stack.
    pub fn undo_latest_companion_turn(&mut self) -> bool {
        let Some(turn_id) = self
            .companion
            .tell
            .turns
            .iter()
            .rev()
            .find(|t| t.speaker == TellSpeaker::Companion && t.can_undo && !t.undone)
            .map(|t| t.id)
        else {
            return false;
        };
        self.undo_companion_turn(turn_id)
    }

    /// Undoes a specific companion turn (and any subsequent turns above its undo mark).
    pub fn undo_companion_turn(&mut self, turn_id: u64) -> bool {
        let Some(before_len) = self
            .companion
            .tell
            .turns
            .iter()
            .find(|t| t.id == turn_id && t.can_undo && !t.undone)
            .and_then(|t| t.undo_before_len)
        else {
            return false;
        };
        if self.show_mode {
            self.status = "Leave show mode to undo.".into();
            return false;
        }
        let mut did = false;
        while self.history.undo_len() > before_len {
            if !self.undo() {
                break;
            }
            did = true;
        }
        if did {
            for t in &mut self.companion.tell.turns {
                if t.undo_before_len.is_some_and(|b| b >= before_len) {
                    t.undone = true;
                }
            }
            self.remote_dirty = true;
            self.status = "Undid companion edit.".into();
        }
        did
    }

    /// Undoes all companion edits made this session (`Undo what it did tonight`).
    pub fn undo_all_companion_turns(&mut self) -> usize {
        let Some(earliest) = self
            .companion
            .tell
            .turns
            .iter()
            .filter(|t| t.speaker == TellSpeaker::Companion && t.can_undo && !t.undone)
            .filter_map(|t| t.undo_before_len)
            .min()
        else {
            return 0;
        };
        if self.show_mode {
            self.status = "Leave show mode to undo.".into();
            return 0;
        }
        let mut steps = 0usize;
        while self.history.undo_len() > earliest {
            if !self.undo() {
                break;
            }
            steps += 1;
        }
        if steps > 0 {
            for t in &mut self.companion.tell.turns {
                if t.can_undo {
                    t.undone = true;
                }
            }
            self.remote_dirty = true;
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
        (!self.companion.tell.for_copilot.is_empty())
            .then(|| self.companion.tell.for_copilot.remove(0))
    }
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn format_local_time(hour_f: f64) -> String {
    let mins = ((hour_f.rem_euclid(24.0)) * 60.0).round() as u32 % (24 * 60);
    let (h24, m) = (mins / 60, mins % 60);
    let (h12, ap) = if h24 == 0 {
        (12, "AM")
    } else if h24 < 12 {
        (h24, "AM")
    } else if h24 == 12 {
        (12, "PM")
    } else {
        (h24 - 12, "PM")
    };
    format!("It is {h12}:{m:02} {ap}.")
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "companion_tell_tests.rs"]
mod tests;
