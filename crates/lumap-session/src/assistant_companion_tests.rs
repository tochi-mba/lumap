//! The Co-Pilot answering the companion: which steps skip the approval card, and what the
//! companion says about the run.

use super::*;
use crate::assistant::{AssistantEvent, FakeSidecar, ToolJob};
use crate::assistant_bus::COMMAND_TOOL;
use lumap_core::project::demo_project;
use std::sync::mpsc::channel;

fn call(command: &serde_json::Value) -> ToolCall {
    ToolCall {
        id: "c1".into(),
        name: COMMAND_TOOL.into(),
        input: serde_json::json!({ "command": command }),
    }
}

fn globe_on_surface_2() -> ToolCall {
    call(&serde_json::json!({
        "cmd": "ambient_add_piece",
        "what": { "illusion": "globe" },
        "place": "surface 2"
    }))
}

fn dim_the_logo() -> ToolCall {
    call(&serde_json::json!({
        "cmd": "set_param", "address": "/surface/logo/opacity", "value": 0.2
    }))
}

fn companion_room() -> Editor {
    let mut e = Editor::new(demo_project(), None);
    e.project.companion.enabled = true;
    e
}

/// Whether the UI thread's preview of `call` asks for the person's OK.
fn asks(state: &mut AssistantState, editor: &mut Editor, call: ToolCall) -> bool {
    let (reply, rx) = channel();
    state.waiting.push_back(ToolJob::Preview { call, reply });
    let done = state.service_tools(editor, &AssistantSettings::default(), 0.0, None);
    assert!(done.is_empty(), "a preview runs nothing");
    let preview = rx.recv().unwrap();
    assert!(preview.refused.is_none(), "{:?}", preview.refused);
    preview.needs_approval
}

#[test]
fn an_ambient_change_for_the_companion_skips_the_card_only_when_allowed() {
    let mut e = companion_room();
    let mut s = AssistantState::default();
    // An ordinary run always asks.
    assert!(asks(&mut s, &mut e, globe_on_surface_2()));
    s.companion.active = true;
    assert!(!asks(&mut s, &mut e, globe_on_surface_2()));
    // Anything but an ambient change still asks.
    assert!(asks(&mut s, &mut e, dim_the_logo()));
    // Not when the person has not let the companion change the scene.
    e.project.companion.allow_ambient_edits = false;
    assert!(asks(&mut s, &mut e, globe_on_surface_2()));
    e.project.companion.allow_ambient_edits = true;
    // Not with the companion off.
    e.project.companion.enabled = false;
    assert!(!s.companion.may_skip_approval(&e, &globe_on_surface_2()));
    e.project.companion.enabled = true;
    assert!(s.companion.may_skip_approval(&e, &globe_on_surface_2()));
    // Not while a show has the room.
    e.store_cue("Opening", 0.0);
    e.store_cue("Closing", 0.0);
    e.enter_show_mode();
    e.cue_go(0, 1.0);
    e.tick_ambient(1.1);
    assert!(e.ambient_change_blocked().is_some());
    assert!(!s.companion.may_skip_approval(&e, &globe_on_surface_2()));
    // Something that is not a command is never skipped.
    let query = ToolCall {
        id: "q".into(),
        name: crate::assistant_bus::QUERY_TOOL.into(),
        input: serde_json::json!({ "query": { "query": "ambient" } }),
    };
    assert!(!s.companion.may_skip_approval(&e, &query));
}

#[test]
fn the_companion_says_how_the_run_ended() {
    let e = companion_room();
    let settings = AssistantSettings::default();
    let mut s = AssistantState::default();
    s.set_sidecar(Box::new(FakeSidecar::scripted(
        vec![
            AssistantEvent::Step {
                title: "Turn 1".into(),
                detail: "Putting it up".into(),
            },
            AssistantEvent::Done {
                summary: "I put the globe on wall-right.".into(),
            },
        ],
        Vec::new(),
        Vec::new(),
    )));
    assert_eq!(s.take_companion_reply(), None, "no companion run yet");
    assert!(s.start_companion_run(&e, &settings, "put a globe on surface 2"));
    assert_eq!(
        s.take_companion_reply().as_deref(),
        Some("I put the globe on wall-right.")
    );
    assert_eq!(s.take_companion_reply(), None, "said once");
    assert!(!s.companion.active);
    // The prompt carried the message and the ambient commands.
    assert!(s.steps.iter().any(|(t, _)| t == "Turn 1"));
}

#[test]
fn a_step_that_needs_the_person_is_said_once_then_the_end() {
    let e = companion_room();
    let settings = AssistantSettings::default();
    let mut s = AssistantState::default();
    s.set_sidecar(Box::new(FakeSidecar::scripted(
        vec![AssistantEvent::ApprovalNeeded {
            id: "a1".into(),
            action: COMMAND_TOOL.into(),
            summary: "Set a parameter (logo opacity to 0.2)".into(),
            uses_photo: false,
            diff: Vec::new(),
            ghost: Vec::new(),
        }],
        Vec::new(),
        vec![AssistantEvent::Error("The person denied it.".into())],
    )));
    assert!(s.start_companion_run(&e, &settings, "dim the logo"));
    // Another message waits while this run is going.
    assert!(!s.start_companion_run(&e, &settings, "and the wall"));
    let first = s.take_companion_reply().unwrap();
    assert!(first.starts_with("I need your OK"), "{first}");
    assert!(first.contains("logo opacity"), "{first}");
    assert_eq!(s.take_companion_reply(), None);
    s.decide_approval(false, false);
    assert_eq!(
        s.take_companion_reply().as_deref(),
        Some("I could not do that: The person denied it.")
    );
    // A user's own run is not the companion's.
    s.set_sidecar(Box::new(FakeSidecar::scripted(
        vec![AssistantEvent::Done {
            summary: "ok".into(),
        }],
        Vec::new(),
        Vec::new(),
    )));
    s.start_run(&e, &settings, "hello".into());
    assert_eq!(s.take_companion_reply(), None);
    // Nor does a turned-off Co-Pilot answer.
    let off = AssistantSettings {
        enabled: false,
        ..AssistantSettings::default()
    };
    assert!(!s.start_companion_run(&e, &off, "hi"));
}

#[test]
fn bubbles_preserve_full_text_stream_sentences_and_prompts_carry_the_message() {
    assert_eq!(bubble_text("  Done.\n  "), "Done.");
    let long = "word ".repeat(110);
    let kept = bubble_text(&long);
    assert_eq!(kept.split_whitespace().count(), 110);
    assert!(kept.len() > 500, "long reply must not be truncated");
    let one = "x".repeat(400);
    assert_eq!(bubble_text(&one).chars().count(), 400);

    let mut s = AssistantState::default();
    let e = companion_room();
    let settings = AssistantSettings::default();
    s.set_sidecar(Box::new(FakeSidecar::scripted(
        vec![AssistantEvent::Delta {
            text: "First sentence. Second ".into(),
        }],
        Vec::new(),
        Vec::new(),
    )));
    assert!(s.start_companion_run(&e, &settings, "check room"));
    let (live, sentences) = s.take_companion_stream().unwrap();
    assert!(live.contains("First sentence."));
    assert_eq!(sentences, vec!["First sentence.".to_string()]);

    let p = companion_prompt("remove the clock");
    assert!(p.contains("\"remove the clock\""));
    assert!(p.contains("ambient_add_piece") && p.contains("ambient_set_piece"));
}
