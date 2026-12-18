//! The *Tell the companion* box: what the person types to the companion in lumap is published on
//! the companion's event feed (`/api/companion/events`, `/lab/companion/events.json`, the MCP
//! `companion_events` tool) as a `user_message` event, so an outside AI can be told things from
//! lumap itself. When nothing has read that feed lately and the Co-Pilot is set up, the Co-Pilot
//! answers instead; each message is answered by one of them, never both, and the event says
//! which. Messages are kept in memory only, never written to disk.

use super::Editor;
use lumap_core::companion::CompanionEventKind;
use serde_json::json;
use std::time::{Duration, Instant};

/// How recently the event feed must have been read for an outside AI to count as listening.
pub const LISTENING_SECS: u64 = 30;

/// The longest message kept, in characters.
pub const MAX_MESSAGE_CHARS: usize = 2000;

/// Who answers what the person types to the companion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Listener {
    /// An outside AI read the companion's event feed in the last [`LISTENING_SECS`].
    OutsideAi,
    /// No outside AI is listening, and lumap's own Co-Pilot is set up.
    CoPilot,
    /// Neither: the message is published, but nobody is listening yet.
    Nobody,
}

impl Listener {
    /// The `answered_by` value on the `user_message` event.
    #[must_use]
    pub const fn slug(self) -> &'static str {
        match self {
            Self::OutsideAi => "outside_ai",
            Self::CoPilot => "copilot",
            Self::Nobody => "nobody",
        }
    }

    /// Who will answer, as the companion card says it.
    #[must_use]
    pub const fn says(self) -> &'static str {
        match self {
            Self::OutsideAi => "Your connected AI will answer (it read the companion's events in the last 30 seconds).",
            Self::CoPilot => "The Co-Pilot will answer: no outside AI has read the companion's events in the last 30 seconds.",
            Self::Nobody => "Nobody is listening yet: connect an AI to the companion's events, or turn on the Co-Pilot in Settings.",
        }
    }
}

/// The box's state on the companion runtime.
#[derive(Debug, Default)]
pub struct CompanionTell {
    /// What is typed in the box and not yet sent.
    pub draft: String,
    /// When `/lab/companion/events.json` was last read.
    pub feed_read_at: Option<Instant>,
    /// The Co-Pilot is turned on in Settings (the app sets this each frame).
    pub copilot_ready: bool,
    /// Messages waiting for the Co-Pilot to answer, oldest first.
    pub for_copilot: Vec<String>,
    /// Who answered the last message sent, for the card.
    pub last_sent_to: Option<Listener>,
    pub(super) waiting: Option<Instant>,
}

/// True when the feed was read within `within` of `now`.
#[must_use]
pub fn read_recently(last: Option<Instant>, now: Instant, within: Duration) -> bool {
    last.is_some_and(|t| now.saturating_duration_since(t) <= within)
}

/// Picks who answers: an outside AI when one is listening, else the Co-Pilot when it is ready.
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

    /// True when an outside AI read the companion's event feed in the last [`LISTENING_SECS`]
    /// (over the lab, the phone-remote API or MCP).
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

    /// Who would answer a message typed to the companion now.
    #[must_use]
    pub fn companion_listener(&self) -> Listener {
        choose(
            self.outside_ai_listening(),
            self.companion.tell.copilot_ready,
        )
    }

    /// Publishes `text` as a `user_message` event and, when the Co-Pilot answers, queues it for
    /// the Co-Pilot. Returns who answers; `None` (nothing published) for an empty message or
    /// while the companion is off.
    pub fn tell_companion(&mut self, text: &str) -> Option<Listener> {
        let text: String = text.trim().chars().take(MAX_MESSAGE_CHARS).collect();
        if text.is_empty() {
            return None;
        }
        if !self.project.companion.enabled {
            self.problem("Turn on the AI Companion to tell it things.");
            return None;
        }
        let who = self.companion_listener();
        self.push_companion_event(
            CompanionEventKind::UserMessage,
            format!("The person says: {text}"),
            None,
            Some(json!({
                "text": text,
                "from": "lumap",
                "answered_by": who.slug(),
            })),
        );
        if who == Listener::CoPilot {
            self.companion.tell.for_copilot.push(text);
        }
        self.companion.tell.last_sent_to = Some(who);
        let now = Instant::now();
        self.companion.last_activity_at = Some(now);
        self.companion.tell.waiting = Some(now);
        let clock = self.companion.turn_clock;
        if who == Listener::Nobody {
            self.companion.turn.ask_you("No reply yet", clock + 4.0);
        } else {
            self.companion.turn.hear(
                clock,
                false,
                !self.project.companion.speak_audio,
                self.companion.camera_person,
            );
        }
        let fx = self.companion.turn.tick(clock);
        self.companion.mood = fx.mood;
        self.companion.turn_effects = fx;
        self.push_companion_render_state(clock);
        self.remote_dirty = true;
        self.status = format!("Told the companion. {}", who.says());
        Some(who)
    }

    /// Sends the box's draft ([`Self::tell_companion`]) and clears it when it was sent.
    pub fn send_companion_draft(&mut self) -> Option<Listener> {
        let draft = self.companion.tell.draft.clone();
        let sent = self.tell_companion(&draft);
        if sent.is_some() {
            self.companion.tell.draft.clear();
        }
        sent
    }

    /// The oldest message waiting for the Co-Pilot, taken off the queue.
    pub fn take_companion_message(&mut self) -> Option<String> {
        if self.companion.tell.for_copilot.is_empty() {
            None
        } else {
            Some(self.companion.tell.for_copilot.remove(0))
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::project::demo_project;

    fn on() -> Editor {
        let mut e = Editor::new(demo_project(), None);
        e.project.companion.enabled = true;
        e
    }

    fn last_event(e: &Editor) -> serde_json::Value {
        e.companion_events_json(0)["events"]
            .as_array()
            .unwrap()
            .last()
            .cloned()
            .unwrap()
    }

    #[test]
    fn who_answers_depends_on_who_listens() {
        assert_eq!(choose(true, true), Listener::OutsideAi);
        assert_eq!(choose(true, false), Listener::OutsideAi);
        assert_eq!(choose(false, true), Listener::CoPilot);
        assert_eq!(choose(false, false), Listener::Nobody);
        let now = Instant::now();
        let window = Duration::from_secs(LISTENING_SECS);
        assert!(!read_recently(None, now, window));
        assert!(read_recently(Some(now), now, window));
        let later = now + Duration::from_secs(LISTENING_SECS + 1);
        assert!(!read_recently(Some(now), later, window));
        assert!(read_recently(
            Some(now),
            now + Duration::from_secs(LISTENING_SECS),
            window
        ));
        for l in [Listener::OutsideAi, Listener::CoPilot, Listener::Nobody] {
            assert!(!l.says().is_empty() && l.says().is_ascii());
        }
    }

    #[test]
    fn a_message_is_published_as_a_user_message_for_the_outside_ai() {
        let mut e = on();
        e.mark_companion_feed_read();
        e.companion.tell.copilot_ready = true;
        assert_eq!(e.companion_listener(), Listener::OutsideAi);
        assert_eq!(
            e.tell_companion("  put a globe on the shelf  "),
            Some(Listener::OutsideAi)
        );
        let ev = last_event(&e);
        assert_eq!(ev["kind"], "user_message");
        assert_eq!(ev["data"]["text"], "put a globe on the shelf");
        assert_eq!(ev["data"]["answered_by"], "outside_ai");
        assert_eq!(ev["data"]["from"], "lumap");
        assert!(
            e.companion.tell.for_copilot.is_empty(),
            "never both: the Co-Pilot is not asked"
        );
        assert!(e.remote_dirty);
    }

    #[test]
    fn with_no_outside_ai_the_copilot_gets_it_once() {
        let mut e = on();
        e.companion.tell.copilot_ready = true;
        e.companion.tell.draft = "remove the clock".into();
        assert_eq!(e.send_companion_draft(), Some(Listener::CoPilot));
        assert!(e.companion.tell.draft.is_empty());
        assert_eq!(last_event(&e)["data"]["answered_by"], "copilot");
        assert_eq!(e.companion.tell.last_sent_to, Some(Listener::CoPilot));
        assert_eq!(
            e.take_companion_message().as_deref(),
            Some("remove the clock")
        );
        assert_eq!(e.take_companion_message(), None);
        // Nobody listening: published, queued for no one.
        e.companion.tell.copilot_ready = false;
        assert_eq!(e.tell_companion("hello"), Some(Listener::Nobody));
        assert_eq!(last_event(&e)["data"]["answered_by"], "nobody");
        assert_eq!(e.take_companion_message(), None);
    }

    #[test]
    fn empty_messages_and_a_companion_that_is_off_publish_nothing() {
        let mut e = on();
        let before = e.companion.next_event_seq;
        assert_eq!(e.tell_companion("   "), None);
        e.companion.tell.draft = "kept".into();
        e.project.companion.enabled = false;
        assert_eq!(e.send_companion_draft(), None);
        assert_eq!(e.companion.tell.draft, "kept", "an unsent draft stays");
        assert_eq!(e.companion.next_event_seq, before);
        assert!(e.status.contains("Turn on"));
        // A very long message is cut, not refused.
        e.project.companion.enabled = true;
        let long = "a".repeat(MAX_MESSAGE_CHARS + 50);
        e.tell_companion(&long).unwrap();
        assert_eq!(
            last_event(&e)["data"]["text"].as_str().unwrap().len(),
            MAX_MESSAGE_CHARS
        );
    }

    #[test]
    fn tell_changes_visual_on_next_tick_and_restores_base_mood_when_finished() {
        let mut e = on();
        let base_t = Instant::now();
        e.companion.tell.copilot_ready = true;
        e.apply_companion_command(lumap_core::companion::CompanionCommand::SetMood(
            lumap_core::companion::CompanionMood::Happy,
        ));
        e.tick_companion(base_t, 0.0, None);
        assert_eq!(
            e.companion.mood,
            lumap_core::companion::CompanionMood::Happy
        );

        assert_eq!(e.tell_companion("check the wall"), Some(Listener::CoPilot));
        e.tick_companion(base_t + Duration::from_millis(50), 0.05, None);
        let render = e.companion.shared.lock().unwrap().clone();
        assert!(render.nod, "Heard beat must show nod on the very next tick");
        assert_eq!(render.mood, lumap_core::companion::CompanionMood::Listening);

        // Approval question shifts to Alert without overwriting base_mood Happy.
        e.apply_companion_command(lumap_core::companion::CompanionCommand::Say {
            text: "Allow?".into(),
            mood: Some(lumap_core::companion::CompanionMood::Alert),
            duration: Some(2.0),
            speak: Some(false),
        });
        assert_eq!(
            e.companion.mood,
            lumap_core::companion::CompanionMood::Alert
        );

        // When speech/approval finishes, base_mood Happy is restored cleanly.
        e.tick_companion(base_t + Duration::from_secs(3), 3.0, None);
        assert_eq!(
            e.companion.mood,
            lumap_core::companion::CompanionMood::Happy
        );
        assert_eq!(
            e.companion.turn.turn,
            lumap_core::companion::CompanionTurn::Idle
        );
    }

    #[test]
    fn turn_returns_to_idle_after_success_failure_and_stop_with_no_early_filler() {
        use lumap_core::companion::{CompanionCommand, CompanionMood, CompanionTurn};
        use lumap_sources::audio::player::FakeOut;
        use lumap_sources::voice::{FakeSpeaker, FakeSpeakerLog, VoicePlayer};
        use std::sync::{Arc, Mutex};

        let dir = tempfile::tempdir().unwrap();
        let log = Arc::new(Mutex::new(FakeSpeakerLog::default()));
        let out = FakeOut::new(0.0);
        let mut e = on();
        e.companion.tell.copilot_ready = true;
        e.companion.voice = VoicePlayer::new(
            Box::new(FakeSpeaker::new(dir.path().to_path_buf(), Arc::clone(&log))),
            Arc::new(out.clone()),
            dir.path().to_path_buf(),
        );
        let base_t = Instant::now();

        // 1. Success path: no filler before 2.5 s, filler at 2.5 s, answer speaks, returns to Idle.
        assert_eq!(e.tell_companion("move the globe"), Some(Listener::CoPilot));
        e.tick_companion(base_t + Duration::from_millis(100), 0.1, None);
        assert_eq!(log.lock().unwrap().spoken.len(), 0);
        e.tick_companion(base_t + Duration::from_secs(2), 2.0, None);
        assert_eq!(
            log.lock().unwrap().spoken.len(),
            0,
            "no filler before 2.5 s"
        );
        e.tick_companion(base_t + Duration::from_millis(2600), 2.6, None);
        assert_eq!(
            log.lock().unwrap().spoken.len(),
            1,
            "one filler at >= 2.5 s"
        );
        out.set_now(1.0);
        e.tick_companion(base_t + Duration::from_secs(4), 4.0, None);
        e.apply_companion_command(CompanionCommand::Say {
            text: "Moved it.".into(),
            mood: None,
            duration: Some(1.5),
            speak: Some(true),
        });
        assert_eq!(e.companion.turn.turn, CompanionTurn::Speaking);
        out.set_now(2.0);
        e.tick_companion(base_t + Duration::from_secs(6), 6.0, None);
        assert_eq!(e.companion.turn.turn, CompanionTurn::Idle);

        // 2. Failure / empty / stop paths all return cleanly to Idle and stop active voice.
        e.tell_companion("fail test");
        e.tick_companion(base_t + Duration::from_secs(7), 7.0, None);
        assert_ne!(e.companion.turn.turn, CompanionTurn::Idle);
        e.apply_companion_command(CompanionCommand::Say {
            text: "I could not do that.".into(),
            mood: None,
            duration: Some(1.0),
            speak: Some(false),
        });
        e.tick_companion(base_t + Duration::from_secs(9), 9.0, None);
        assert_eq!(e.companion.turn.turn, CompanionTurn::Idle);

        // Stop via empty say, mute, blackout, and SetEnabled(false).
        e.apply_companion_command(CompanionCommand::Say {
            text: "Still talking".into(),
            mood: None,
            duration: Some(10.0),
            speak: Some(true),
        });
        e.tick_companion(base_t + Duration::from_secs(10), 10.0, None);
        assert!(e.companion.voice.is_speaking());
        e.apply_companion_command(CompanionCommand::Say {
            text: String::new(),
            mood: Some(CompanionMood::Neutral),
            duration: None,
            speak: Some(false),
        });
        assert!(!e.companion.voice.is_speaking());
        assert_eq!(e.companion.turn.turn, CompanionTurn::Idle);

        // Blackout stops voice immediately.
        e.apply_companion_command(CompanionCommand::Say {
            text: "Before blackout".into(),
            mood: None,
            duration: Some(10.0),
            speak: Some(true),
        });
        e.tick_companion(base_t + Duration::from_secs(11), 11.0, None);
        assert!(e.companion.voice.is_speaking());
        e.project.blackout = true;
        e.tick_companion(base_t + Duration::from_secs(12), 12.0, None);
        assert!(!e.companion.voice.is_speaking());
        e.project.blackout = false;

        // Off stops voice and returns to Idle.
        e.apply_companion_command(CompanionCommand::Say {
            text: "Before off".into(),
            mood: None,
            duration: Some(10.0),
            speak: Some(true),
        });
        e.tick_companion(base_t + Duration::from_secs(13), 13.0, None);
        e.apply_companion_command(CompanionCommand::SetEnabled(false));
        assert!(!e.companion.voice.is_speaking());
        assert_eq!(e.companion.turn.turn, CompanionTurn::Idle);
    }
}
