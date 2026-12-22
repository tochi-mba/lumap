use super::*;
use crate::editor::panels::steps::companion_studio::StudioTab;
use lumap_core::companion::{CompanionCommand, DeadZoneReason, COMPANION_SOURCE_ID};

/// Expands the collapsed `More` drawer on the Companion card when closed.
pub(super) fn open_more(h: &mut Harness<'static, LumapApp>) {
    if h.query_by_label(StudioTab::Appearance.label()).is_none() {
        click(h, "More");
    }
}

/// Opens a Companion Studio tab.
pub(super) fn studio_tab(h: &mut Harness<'static, LumapApp>, tab: StudioTab) {
    open_more(h);
    click(h, tab.label());
}

#[test]
fn companion_card_enables_avoids_dead_zones_speaks_and_exports_sdk() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().panels.dialogs = Box::new(FakeDialogs {
        folder: Some(dir.path().to_path_buf()),
        ..FakeDialogs::default()
    });

    workspace(&mut h, "Interactive");
    assert!(h.query_by_label("AI Companion").is_some());
    assert!(!h.state().editor.project.companion.enabled);

    click(&mut h, "Enable AI Companion");
    assert!(h.state().editor.project.companion.enabled);
    assert!(h.state().editor.sources.contains(COMPANION_SOURCE_ID));

    // Add a user dead zone covering the left side, then try to move inside it -> automatically clamped out!
    h.state_mut()
        .editor
        .apply_companion_command(CompanionCommand::AddDeadZone {
            label: "Bedroom window".into(),
            rect: [0.0, 0.0, 0.45, 1.0],
            reason: DeadZoneReason::Window,
        });
    h.state_mut()
        .editor
        .apply_companion_command(CompanionCommand::Move {
            x: Some(0.15),
            y: Some(0.5),
            surface: None,
            size: None,
            instant: true,
        });
    assert!(h.state().editor.companion.last_placement.clamped);
    assert!(h.state().editor.companion.position[0] > 0.45);

    // Send speech bubble without invoking audio subprocess in headless tests.
    h.state_mut()
        .editor
        .apply_companion_command(CompanionCommand::Say {
            text: "Hello room!".into(),
            mood: None,
            duration: Some(60.0),
            speak: Some(false),
        });
    assert_eq!(
        h.state()
            .editor
            .companion
            .speech
            .as_ref()
            .map(|s| s.text.as_str()),
        Some("Hello room!")
    );

    // Toggle granular AI vision masking options from the studio's Voice & Senses tab.
    settle(&mut h);
    studio_tab(&mut h, StudioTab::Voice);
    click(&mut h, "Leave out blurry zones");
    click(&mut h, "Outline mapped surfaces");
    assert!(h.state().editor.project.companion.vision.mask_blurry_zones);
    assert!(h.state().editor.project.companion.vision.annotate_surfaces);
    // The AI may change the ambient scene until the person says no.
    assert!(h.state().editor.project.companion.allow_ambient_edits);
    h.get_by_label("Let the AI change the ambient scene")
        .scroll_to_me();
    settle(&mut h);
    click(&mut h, "Let the AI change the ambient scene");
    assert!(!h.state().editor.project.companion.allow_ambient_edits);
    assert!(!h.state().editor.ambient_listing(true).may_change);

    // Export the standardized SDK bundle from Connect AI. Re-scroll if an async vision preview
    // image finishes rendering and shifts the button between scroll and click.
    studio_tab(&mut h, StudioTab::Connect);
    click(&mut h, "Developers");
    for _ in 0..3 {
        h.get_by_label("Export Companion SDK…").scroll_to_me();
        settle(&mut h);
        h.get_by_label("Export Companion SDK…").click();
        settle(&mut h);
        if h.state().editor.companion.last_sdk_export.is_some() {
            break;
        }
    }
    assert!(
        dir.path().join("companion_protocol.json").is_file(),
        "expected companion_protocol.json (panel error: {:?})",
        h.state().panels.error
    );
    assert!(dir.path().join("lumap_companion.py").is_file());
    assert!(dir.path().join("lumap_companion.mjs").is_file());
    // The MCP half: every tool, worked rigs and the client set-up files.
    assert!(dir.path().join("mcp_tools.json").is_file());
    assert!(dir.path().join("avatar_rig_examples.json").is_file());
    assert!(dir.path().join("claude_desktop_config.json").is_file());
}

#[test]
fn companion_disclosure_surface_block_picker_and_speech_clear() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    workspace(&mut h, "Interactive");
    assert!(h.query_by_label("Companion setup (disabled)").is_some());

    click(&mut h, "Enable AI Companion");
    assert!(h.query_by_label("Companion setup (disabled)").is_none());

    // Inline mapped-surface picker blocks a surface even with Selection::None.
    studio_tab(&mut h, StudioTab::Presence);
    click(&mut h, "Block surface");
    assert!(
        !h.state().editor.project.companion.dead_zones.is_empty(),
        "inline surface picker should add a dead zone"
    );
    // The zone is the surface's own outline (a corner-pin's four corners), drawn on the canvas.
    let zone = h.state().editor.project.companion.dead_zones[0].clone();
    assert_eq!(zone.outline.len(), 4);
    settle(&mut h);
    assert!(h
        .query_by_label(&format!("Move dead zone {}", zone.label))
        .is_some());

    // Send speech bubble clears draft input afterwards.
    // The card grew groups: bring the box into view before typing into it.
    studio_tab(&mut h, StudioTab::Voice);
    h.get_by_label("Companion message").scroll_to_me();
    settle(&mut h);
    let say_box = h.get_by_label("Companion message");
    say_box.click();
    say_box.type_text("Hello projection");
    settle(&mut h);
    click(&mut h, "Send speech bubble");
    assert_eq!(
        h.state()
            .editor
            .companion
            .speech
            .as_ref()
            .map(|s| s.text.as_str()),
        Some("Hello projection")
    );
    click(&mut h, "Companion message");
    assert!(h.query_by_label("Hello projection").is_none());
}

#[test]
fn telling_the_companion_publishes_a_user_message_and_the_copilot_answers() {
    use crate::editor::assistant::{AssistantEvent, FakeSidecar};
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().settings.assistant.enabled = true;
    h.state_mut().editor.companion.tell.claude_key_override = Some(true);
    h.state_mut()
        .live
        .assistant
        .set_sidecar(Box::new(FakeSidecar::scripted(
            vec![AssistantEvent::Done {
                summary: "I put the globe on the shelf.".into(),
            }],
            Vec::new(),
            Vec::new(),
        )));
    workspace(&mut h, "Interactive");
    click(&mut h, "Enable AI Companion");
    // No sound from the bubble in a test.
    h.state_mut().editor.project.companion.speak_audio = false;
    settle(&mut h);
    // Nothing read the event feed: the Co-Pilot will answer, and the card says so.
    let listener_line = h.state().editor.companion_listener_line();
    assert!(h.query_by_label(listener_line).is_some());

    h.get_by_label("Talk to Nova").scroll_to_me();
    settle(&mut h);
    let field = h.get_by_label("Talk to Nova");
    field.click();
    field.type_text("design a warm sunset mood");
    settle(&mut h);
    click(&mut h, "Send message to Nova");
    settle(&mut h);

    let feed = h.state().editor.companion_events_json(0);
    let told = feed["events"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["kind"] == "user_message")
        .cloned()
        .unwrap();
    assert_eq!(told["data"]["text"], "design a warm sunset mood");
    assert_eq!(told["data"]["answered_by"], "copilot");
    assert!(h.state().editor.companion.tell.draft.is_empty());
    // The Co-Pilot answered once, and the companion says so in a bubble.
    assert!(h.state().editor.companion.tell.for_copilot.is_empty());
    assert_eq!(
        h.state()
            .editor
            .companion
            .speech
            .as_ref()
            .map(|s| s.text.as_str()),
        Some("I put the globe on the shelf.")
    );
}

#[test]
fn a_frame_after_telling_the_companion_names_its_answer_apart_for_the_freeze_log() {
    use crate::editor::assistant::{AssistantEvent, FakeSidecar};
    use crate::editor::copilot::{ANSWER_PART, SPEND_PART};
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().settings.assistant.enabled = true;
    h.state_mut().editor.companion.tell.claude_key_override = Some(true);
    h.state_mut()
        .live
        .assistant
        .set_sidecar(Box::new(FakeSidecar::scripted(
            vec![AssistantEvent::Done {
                summary: "The room is warm now.".into(),
            }],
            Vec::new(),
            Vec::new(),
        )));
    workspace(&mut h, "Interactive");
    click(&mut h, "Enable AI Companion");
    h.state_mut().editor.project.companion.speak_audio = false;
    settle(&mut h);
    h.get_by_label("Talk to Nova").scroll_to_me();
    settle(&mut h);
    let field = h.get_by_label("Talk to Nova");
    field.click();
    field.type_text("make it warm");
    settle(&mut h);
    click(&mut h, "Send message to Nova");
    settle(&mut h);
    assert_eq!(
        h.state()
            .editor
            .companion
            .speech
            .as_ref()
            .map(|s| s.text.as_str()),
        Some("The room is warm now.")
    );
    // The frame that ran the Co-Pilot's steps went on to the answer and then to the spending,
    // each a part of its own: a hang in any of them is logged with its own name.
    let trail = h.state().heartbeat.trail();
    let steps = trail
        .iter()
        .rposition(|p| *p == "the Co-Pilot's steps")
        .unwrap_or_else(|| panic!("{trail:?}"));
    assert_eq!(
        trail.get(steps + 1..steps + 3),
        Some(&[ANSWER_PART, SPEND_PART][..]),
        "{trail:?}"
    );
}

#[test]
fn companion_settings_come_in_three_groups_and_power_modes_say_what_they_do() {
    use crate::editor::panels::steps::companion_ui::{AVOID_GROUP, VOICE_GROUP, WHERE_GROUP};
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    workspace(&mut h, "Interactive");
    click(&mut h, "Enable AI Companion");
    assert!(h.query_by_label("Legibility & dead zones").is_none());
    // Voice and text are on Voice & Senses; where it goes and what it avoids on Presence.
    studio_tab(&mut h, StudioTab::Voice);
    assert!(h.query_by_label(VOICE_GROUP).is_some(), "no voice group");
    for setting in ["Speak aloud (TTS)", "Adaptive text size on soft walls"] {
        assert!(h.query_by_label(setting).is_some(), "{setting} is gone");
    }
    let speak = h.state().editor.project.companion.speak_audio;
    click(&mut h, "Speak aloud (TTS)");
    assert_eq!(h.state().editor.project.companion.speak_audio, !speak);
    studio_tab(&mut h, StudioTab::Presence);
    for group in [WHERE_GROUP, AVOID_GROUP] {
        assert!(h.query_by_label(group).is_some(), "no {group} group");
    }
    // Every setting is still there, in its group.
    for setting in [
        "Stay on mapped surfaces",
        "Show dead zones on canvas",
        "Auto-avoid cluttered areas",
        "Pause during running shows",
        "Auto-avoid blurry zones",
        "Auto-avoid shadows",
    ] {
        assert!(h.query_by_label(setting).is_some(), "{setting} is gone");
    }

    // Settings > Power & battery says what the chosen power mode does.
    h.state_mut().panels.settings_open = true;
    settle(&mut h);
    click(&mut h, "Power & battery");
    assert!(h
        .query_by_label(
            "Never saves power: full speed and full controller light, even on a low battery."
        )
        .is_some());
}

#[test]
fn settings_claude_key_and_companion_card_cost_and_queue_are_visible() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().settings.assistant.enabled = true;
    h.state_mut().settings.assistant.companion_day_limit_usd = 0.25;
    h.state_mut().live.assistant.today_cost_usd = 0.0012;
    h.state_mut().panels.companion_today_usd = 0.0012;
    h.state_mut().editor.companion.tell.claude_key_override = Some(true);
    h.state_mut().live.assistant.pending_approval =
        Some(crate::editor::assistant::PendingApproval {
            id: "a1".into(),
            action: "lumap_command".into(),
            summary: "Step 1".into(),
            uses_photo: false,
            diff: Vec::new(),
            ghost: Vec::new(),
        });
    h.state_mut()
        .editor
        .companion
        .tell
        .for_copilot
        .push("second question".into());

    workspace(&mut h, "Interactive");
    click(&mut h, "Enable AI Companion");
    settle(&mut h);
    assert!(h
        .query_by_label("Waiting in queue (1): \"second question\"")
        .is_some());
    assert!(h
        .query_by_label("Today's Claude cost: $0.0012 / $0.25")
        .is_some());

    menu(&mut h, "Menu", "Settings…");
    assert!(h.query_by_label("Companion / AI").is_some());
    assert!(h.query_by_label("Claude key").is_some());
    assert!(h.query_by_label("Test").is_some());
    assert!(h.query_by_label("Forget").is_some());
    assert!(h.query_by_label("Companion model").is_some());
    assert!(h.query_all_by_label("Companion day limit").next().is_some());
    assert_eq!(
        h.query_all_by_label("Today's Claude cost: $0.0012 / $0.25")
            .count(),
        2
    );
    click(&mut h, "Close settings");
}

#[test]
fn the_card_lists_what_the_companion_remembers() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    workspace(&mut h, "Interactive");
    click(&mut h, "Enable AI Companion");
    // Nothing named yet: the list says so, and how to give it something.
    click(&mut h, "What it remembers (0)");
    settle(&mut h);
    assert!(h
        .query_by_label_contains("Nothing yet. Select a surface in Design")
        .is_some());

    h.state_mut()
        .editor
        .set_surface_nicknames("logo", &["the shelf".into()])
        .unwrap();
    settle(&mut h);
    assert!(h.query_by_label("What it remembers (1)").is_some());
    assert!(h.query_by_label("\"the shelf\" means logo").is_some());
    assert!(h.query_by_label_contains("Nothing yet.").is_none());
}

/// Picks `choice` under *When it talks*.
fn pick_when_it_talks(h: &mut Harness<'static, LumapApp>, choice: &str) {
    h.get_by_role_and_label(Role::ComboBox, "When it talks")
        .scroll_to_me();
    h.run_steps(20);
    h.get_by_role_and_label(Role::ComboBox, "When it talks")
        .click_accesskit();
    settle(h);
    click(h, choice);
}

/// Clears the bubble, lets a timer that is due end, and gives what the companion says of it.
fn said_of_a_timer(h: &mut Harness<'static, LumapApp>) -> Option<String> {
    let e = &mut h.state_mut().editor;
    e.apply_companion_command(CompanionCommand::Say {
        text: String::new(),
        mood: None,
        duration: None,
        speak: None,
    });
    let wall = e.project.surfaces[0].id.clone();
    e.add_memory_pin(&wall, [0.5, 0.5], "Pasta", None, Some(1_000), None)
        .unwrap();
    e.tick_rule_clock_at(2_000.0, Some(lumap_core::room_clock::Zone::fixed(0)), 0.0);
    e.companion.speech.as_ref().map(|s| s.text.clone())
}

#[test]
fn when_it_talks_is_picked_on_the_card_and_obeyed_at_once() {
    use lumap_core::companion::manners::TalkPolicy;
    use lumap_sources::audio::player::FakeOut;
    use lumap_sources::voice::{FakeSpeaker, FakeSpeakerLog, VoicePlayer};
    use std::sync::{Arc, Mutex};

    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let log = Arc::new(Mutex::new(FakeSpeakerLog::default()));
    let mut h = harness(Editor::new(demo_project(), None));
    workspace(&mut h, "Interactive");
    click(&mut h, "Enable AI Companion");
    let e = &mut h.state_mut().editor;
    // Noon, a voice that makes no sound, and a room turned down: no player starts.
    e.fixed_clock_secs = Some(12.0 * 3600.0);
    e.project.ambient.sound = true;
    e.project.ambient.sound_level = 0.0;
    e.project.companion.speak_audio = true;
    e.companion.voice = VoicePlayer::new(
        Box::new(FakeSpeaker::new(dir.path().to_path_buf(), Arc::clone(&log))),
        Arc::new(FakeOut::new(0.0)),
        dir.path().to_path_buf(),
    );
    settle(&mut h);
    let policy = |h: &Harness<'static, LumapApp>| h.state().editor.companion_manners().talk_policy;

    assert_eq!(policy(&h), TalkPolicy::OnlyWhenAsked);
    assert_eq!(said_of_a_timer(&mut h), None);

    pick_when_it_talks(&mut h, "Now and then");
    assert_eq!(policy(&h), TalkPolicy::NowAndThen);
    assert_eq!(
        said_of_a_timer(&mut h).as_deref(),
        Some("Your timer is done.")
    );
    assert!(h.state().editor.companion.voice.is_speaking());

    // In the middle of the sentence.
    pick_when_it_talks(&mut h, "Never speaks");
    assert_eq!(policy(&h), TalkPolicy::NeverSpeaks);
    assert!(!h.state().editor.companion.voice.is_speaking());
    assert_eq!(said_of_a_timer(&mut h), None);
    // An answer is a bubble and no sound.
    h.state_mut()
        .editor
        .apply_companion_command(CompanionCommand::Say {
            text: "It is noon.".into(),
            mood: None,
            duration: Some(60.0),
            speak: None,
        });
    assert!(h.state().editor.companion.speech.is_some());
    assert_eq!(log.lock().unwrap().spoken.len(), 1);

    pick_when_it_talks(&mut h, "Only when I talk to it");
    assert_eq!(policy(&h), TalkPolicy::OnlyWhenAsked);
}
