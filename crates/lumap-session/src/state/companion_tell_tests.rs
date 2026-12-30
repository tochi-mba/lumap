use super::*;
use lumap_core::geom::Vec2;
use lumap_core::project::{demo_project, Pin};

fn on() -> Editor {
    let mut e = Editor::new(demo_project(), None);
    e.project.companion.enabled = true;
    e.project.companion.speak_audio = false;
    e.set_surface_nicknames("logo", &["the shelf".into()])
        .unwrap();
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
    for l in [
        Listener::Local,
        Listener::OutsideAi,
        Listener::CoPilot,
        Listener::Nobody,
    ] {
        assert!(!l.says().is_empty() && l.says().is_ascii());
    }
}

#[test]
fn local_requests_run_offline_with_zero_network_even_when_ai_or_copilot_is_on() {
    let mut e = on();
    e.mark_companion_feed_read();
    e.companion.tell.copilot_ready = true;
    e.companion.tell.claude_key_override = Some(true);

    // Put a clock on the shelf -> answered locally, never queued for Co-Pilot or OutsideAi.
    assert_eq!(
        e.tell_companion("put a clock on the shelf", TellFrom::Lumap),
        Some(Listener::Local)
    );
    assert!(e.project.ambient.piece("clock").is_some());
    assert!(e.companion.tell.for_copilot.is_empty());
    let ev = last_event(&e);
    assert_eq!(ev["data"]["answered_by"], "local");
    assert_eq!(ev["data"]["from"], "lumap");
    assert_eq!(e.companion.tell.active_undo_count(), 1);

    // Identified owner phone and speech go through the exact same entrypoint.
    // An unidentified phone defaults to GuestPhone and cannot change the room.
    assert_eq!(e.tell_companion("dimmer", TellFrom::Phone), None);
    assert!((e.project.ambient.level - 1.0).abs() < 1e-6);
    assert_eq!(
        e.tell_companion_as("dimmer", TellFrom::Phone, CompanionAsker::Phone, None, 0.0,),
        Some(Listener::Local)
    );
    assert!(e.project.ambient.level < 1.0);
    assert_eq!(last_event(&e)["data"]["from"], "phone");

    assert_eq!(
        e.tell_companion("say: Dinner!", TellFrom::Speech),
        Some(Listener::Local)
    );
    assert_eq!(
        e.companion.speech.as_ref().map(|s| s.text.as_str()),
        Some("Dinner!")
    );
    assert_eq!(last_event(&e)["data"]["from"], "speech");

    // Undo all companion changes in one call.
    assert_eq!(e.undo_all_companion_turns(), 2);
    assert!(e.project.ambient.piece("clock").is_none());
    assert_eq!(e.companion.tell.active_undo_count(), 0);
}

#[test]
fn non_local_messages_route_to_outside_ai_or_claude_or_friendly_fallback() {
    let mut e = on();
    e.mark_companion_feed_read();
    e.companion.tell.copilot_ready = true;
    e.companion.tell.claude_key_override = Some(true);
    assert_eq!(e.companion_listener(), Listener::OutsideAi);
    assert_eq!(
        e.tell_companion("  design a cosy cinema scene for Friday  ", TellFrom::Lumap),
        Some(Listener::OutsideAi)
    );
    let ev = last_event(&e);
    assert_eq!(ev["kind"], "user_message");
    assert_eq!(ev["data"]["text"], "design a cosy cinema scene for Friday");
    assert_eq!(ev["data"]["answered_by"], "outside_ai");
    assert!(e.companion.tell.for_copilot.is_empty());
    assert_eq!(e.companion.tell.failed_phrases.len(), 1);

    // Without outside AI, Claude Co-Pilot gets it once when configured.
    e.companion.tell.feed_read_at = None;
    assert_eq!(
        e.tell_companion("write a poem about rain", TellFrom::Lumap),
        Some(Listener::CoPilot)
    );
    assert_eq!(
        e.take_companion_message().as_deref(),
        Some("write a poem about rain")
    );
    assert_eq!(e.take_companion_message(), None);

    // Without API key, copilot_ready alone does NOT pretend Claude will answer!
    e.companion.tell.claude_key_override = Some(false);
    assert_eq!(e.companion_listener(), Listener::Nobody);
    assert_eq!(
        e.tell_companion("hello there", TellFrom::Lumap),
        Some(Listener::Nobody)
    );
    assert_eq!(e.take_companion_message(), None);
    let bubble = e
        .companion
        .speech
        .as_ref()
        .map(|s| s.text.as_str())
        .unwrap();
    assert!(bubble.contains("Try:") && !bubble.contains("ANTHROPIC"));
}

#[test]
fn pins_by_name_and_avoid_pin_work_from_talk_box() {
    let mut e = on();
    e.project.surfaces[0].pins.push(Pin {
        name: "light switch".into(),
        at: Vec2::new(0.25, 0.5),
    });
    assert_eq!(
        e.tell_companion("put a clock by the light switch", TellFrom::Lumap),
        Some(Listener::Local)
    );
    assert!(e.project.ambient.piece("clock").is_some());

    assert_eq!(
        e.tell_companion("don't cover the light switch", TellFrom::Lumap),
        Some(Listener::Local)
    );
    assert_eq!(e.project.companion.dead_zones.len(), 1);
    assert!(e.project.companion.dead_zones[0]
        .label
        .contains("light switch"));
}

#[test]
fn empty_messages_and_a_companion_that_is_off_publish_nothing() {
    let mut e = on();
    let before = e.companion.next_event_seq;
    assert_eq!(e.tell_companion("   ", TellFrom::Lumap), None);
    e.companion.tell.draft = "kept".into();
    e.project.companion.enabled = false;
    assert_eq!(e.send_companion_draft(), None);
    assert_eq!(e.companion.tell.draft, "kept", "an unsent draft stays");
    assert_eq!(e.companion.next_event_seq, before);
    assert!(e.status.contains("Turn on"));
    e.project.companion.enabled = true;
    let long = "a".repeat(MAX_MESSAGE_CHARS + 50);
    e.tell_companion(&long, TellFrom::Lumap).unwrap();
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
    e.companion.tell.claude_key_override = Some(true);
    e.apply_companion_command(CompanionCommand::SetMood(CompanionMood::Happy));
    e.tick_companion(base_t, 0.0, None);
    assert_eq!(e.companion.mood, CompanionMood::Happy);

    assert_eq!(
        e.tell_companion("write a story for the room", TellFrom::Lumap),
        Some(Listener::CoPilot)
    );
    e.tick_companion(base_t + Duration::from_millis(50), 0.05, None);
    let render = e.companion.shared.lock().unwrap().clone();
    assert!(render.nod, "Heard beat must show nod on the very next tick");
    assert_eq!(render.mood, CompanionMood::Listening);

    e.apply_companion_command(CompanionCommand::Say {
        text: "Allow?".into(),
        mood: Some(CompanionMood::Alert),
        duration: Some(2.0),
        speak: Some(false),
    });
    assert_eq!(e.companion.mood, CompanionMood::Alert);

    e.tick_companion(base_t + Duration::from_secs(3), 3.0, None);
    assert_eq!(e.companion.mood, CompanionMood::Happy);
    assert_eq!(
        e.companion.turn.turn,
        lumap_core::companion::CompanionTurn::Idle
    );
}

#[test]
fn turn_returns_to_idle_after_success_failure_and_stop_with_no_early_filler() {
    use lumap_core::companion::CompanionTurn;
    use lumap_sources::audio::player::FakeOut;
    use lumap_sources::voice::{FakeSpeaker, FakeSpeakerLog, VoicePlayer};
    use std::sync::{Arc, Mutex};

    let dir = tempfile::tempdir().unwrap();
    let log = Arc::new(Mutex::new(FakeSpeakerLog::default()));
    let out = FakeOut::new(0.0);
    let mut e = on();
    e.companion.tell.copilot_ready = true;
    e.companion.tell.claude_key_override = Some(true);
    e.project.companion.speak_audio = true;
    e.companion.voice = VoicePlayer::new(
        Box::new(FakeSpeaker::new(dir.path().to_path_buf(), Arc::clone(&log))),
        Arc::new(out.clone()),
        dir.path().to_path_buf(),
    );
    let base_t = Instant::now();

    assert_eq!(
        e.tell_companion("design a warm sunset mood", TellFrom::Lumap),
        Some(Listener::CoPilot)
    );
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
    e.tick_companion(base_t + Duration::from_millis(2700), 2.7, None);
    out.set_now(1.0);
    e.tick_companion(base_t + Duration::from_secs(4), 4.0, None);
    e.apply_companion_command(CompanionCommand::Say {
        text: "Done.".into(),
        mood: None,
        duration: Some(1.5),
        speak: Some(true),
    });
    assert_eq!(e.companion.turn.turn, CompanionTurn::Speaking);
    e.tick_companion(base_t + Duration::from_millis(4100), 4.1, None);
    out.set_now(2.0);
    e.tick_companion(base_t + Duration::from_secs(6), 6.0, None);
    assert_eq!(e.companion.turn.turn, CompanionTurn::Idle);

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
}

#[test]
fn local_commands_nod_immediately_vary_templates_and_stop_clears_waiting() {
    let mut e = on();
    let base_t = Instant::now();
    e.tick_companion(base_t, 0.0, None);
    assert_eq!(
        e.tell_companion("brighter", TellFrom::Lumap),
        Some(Listener::Local)
    );
    let r1 = e.status.clone();
    e.tick_companion(base_t + Duration::from_millis(50), 0.05, None);
    assert!(e.companion.shared.lock().unwrap().nod);

    assert_eq!(
        e.tell_companion("brighter", TellFrom::Lumap),
        Some(Listener::Local)
    );
    assert_ne!(r1, e.status, "repeated local commands vary reply phrasing");

    assert_eq!(
        e.tell_companion("quiet for 15 minutes", TellFrom::Lumap),
        Some(Listener::Local)
    );
    assert_eq!(e.companion.mood, CompanionMood::Sleepy);

    e.companion.tell.copilot_ready = true;
    e.companion.tell.claude_key_override = Some(true);
    assert_eq!(
        e.tell_companion("design a starry ceiling", TellFrom::Lumap),
        Some(Listener::CoPilot)
    );
    assert!(e.companion.tell.waiting.is_some());
    assert_eq!(
        e.tell_companion("stop", TellFrom::Lumap),
        Some(Listener::Local)
    );
    assert!(e.companion.tell.waiting.is_none());
    assert!(e.companion.tell.stop_requested);
    assert!(e.companion.tell.for_copilot.is_empty());
    assert_eq!(
        e.companion.turn.turn,
        lumap_core::companion::CompanionTurn::Idle
    );
}

#[test]
fn outside_ai_falls_back_after_15_seconds_and_clears_when_answered() {
    let mut e = on();
    let t0 = Instant::now();
    e.mark_companion_feed_read();
    e.companion.tell.copilot_ready = true;
    e.companion.tell.claude_key_override = Some(true);

    assert_eq!(
        e.tell_companion("tell me a story", TellFrom::Lumap),
        Some(Listener::OutsideAi)
    );
    assert!(e.companion.tell.pending_outside_ai.is_some());
    assert!(e.companion.tell.for_copilot.is_empty());

    // Under 15 s: still waiting for the outside AI.
    assert!(!e.fallback_outside_ai_at(t0 + Duration::from_secs(10)));
    assert!(e.companion.tell.for_copilot.is_empty());

    // At 15 s: falls back to Co-Pilot when ready.
    assert!(e.fallback_outside_ai_at(t0 + Duration::from_secs(16)));
    assert!(e.companion.tell.pending_outside_ai.is_none());
    assert_eq!(e.companion.tell.for_copilot, vec!["tell me a story"]);
    let _ = e.take_companion_message();

    // Without Claude ready: falls back to friendly local reply.
    e.mark_companion_feed_read();
    e.companion.tell.claude_key_override = Some(false);
    assert_eq!(
        e.tell_companion("say something nice", TellFrom::Lumap),
        Some(Listener::OutsideAi)
    );
    let sent_at = e
        .companion
        .tell
        .pending_outside_ai
        .as_ref()
        .unwrap()
        .sent_at;
    assert!(e.fallback_outside_ai_at(sent_at + Duration::from_secs(15)));
    assert_eq!(e.companion.tell.last_sent_to, Some(Listener::Nobody));
    assert!(e
        .companion
        .speech
        .as_ref()
        .is_some_and(|s| s.text.contains("did not answer")));

    // If the outside AI answers in time, pending_outside_ai clears and never falls back.
    e.mark_companion_feed_read();
    assert_eq!(
        e.tell_companion("hello friend", TellFrom::Lumap),
        Some(Listener::OutsideAi)
    );
    e.apply_companion_command(CompanionCommand::Say {
        text: "Hi!".into(),
        mood: None,
        duration: None,
        speak: Some(false),
    });
    assert!(e.companion.tell.pending_outside_ai.is_none());
    assert!(!e.fallback_outside_ai_at(Instant::now() + Duration::from_secs(30)));
}

#[test]
fn a_voice_that_no_longer_reaches_the_speakers_is_said_once_and_a_bad_line_is_not() {
    use lumap_sources::audio::player::FakeOut;
    use lumap_sources::audio::sink::{NO_SPEAKERS, SOUND_LOST};
    use lumap_sources::voice::{FakeSpeaker, FakeSpeakerLog, VoicePlayer};
    use std::sync::{Arc, Mutex};

    let dir = tempfile::tempdir().unwrap();
    let log = Arc::new(Mutex::new(FakeSpeakerLog::default()));
    let out = FakeOut::new(0.0);
    let mut e = on();
    e.companion.voice = VoicePlayer::new(
        Box::new(FakeSpeaker::new(dir.path().to_path_buf(), log)),
        Arc::new(out.clone()),
        dir.path().to_path_buf(),
    );
    let base_t = Instant::now();
    for (step, why) in [(1, SOUND_LOST), (2, NO_SPEAKERS)] {
        out.tell_trouble(why);
        e.tick_companion(base_t + Duration::from_secs(step), step as f64, None);
        let said = format!("The companion's voice: {why}");
        assert_eq!(e.problem.take().as_deref(), Some(said.as_str()));
    }
    e.tick_companion(base_t + Duration::from_secs(3), 3.0, None);
    assert_eq!(e.problem, None, "said once");

    // What a decoder says of a file stays in the log.
    out.tell_trouble("not a RIFF/WAVE file");
    e.tick_companion(base_t + Duration::from_secs(4), 4.0, None);
    assert_eq!(e.problem, None);
}
