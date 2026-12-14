//! What the assistant tells the phone remote's Ask tab, and the phone's Undo.

#![allow(clippy::unwrap_used)]

use super::*;
use crate::assistant_loop::ToolCall;
use lumap_core::params::{ParamAddress, ParamValue};
use lumap_core::project::demo_project;

fn opacity(editor: &Editor) -> Option<ParamValue> {
    editor
        .project
        .get_param(&ParamAddress::parse("/surface/logo/opacity").unwrap())
}

#[test]
fn the_phone_is_told_what_the_ask_tab_needs() {
    let mut assistant = AssistantState::default();
    let mut settings = AssistantSettings::default();
    let snap = assistant.phone_snapshot(&settings, false, false);
    assert_eq!(snap["enabled"], settings.enabled);
    assert_eq!(snap["allow_photos"], settings.allow_photos);
    assert_eq!(snap["max_budget_usd"], settings.max_budget_usd);
    assert_eq!(snap["can_undo"], false);
    assert_eq!(snap["read_only"], false);
    assert_eq!(snap["running"], false);
    assert_eq!(snap["latest_seq"], 0);

    settings.enabled = false;
    settings.allow_photos = true;
    let live = assistant.phone_snapshot(&settings, true, true);
    assert_eq!(live["enabled"], false);
    assert_eq!(live["allow_photos"], true);
    assert_eq!(live["read_only"], true);
    assert_eq!(live["can_undo"], false, "never under a live show");

    assert_eq!(
        assistant.phone_snapshot(&settings, false, true)["can_undo"],
        true
    );
    assistant.running = true;
    assert_eq!(
        assistant.phone_snapshot(&settings, false, true)["can_undo"],
        false,
        "not while the run is still editing"
    );
    assistant.running = false;
    assistant.record_phone_event("step", "Looked", "at the wall");
    let snap = assistant.phone_snapshot(&settings, false, false);
    assert_eq!(snap["latest_seq"], 1);
    assert_eq!(snap["events"][0]["title"], "Looked");
    assert_eq!(snap["events"][0]["kind"], "step");
}

#[test]
fn the_phone_undoes_a_run_but_never_under_a_show_or_a_run() {
    let mut editor = Editor::new(demo_project(), None);
    let mut assistant = AssistantState::default();
    assert!(!assistant.can_undo(&editor));
    assert_eq!(
        assistant.undo_from_phone(&mut editor, false),
        0,
        "nothing to undo"
    );

    // The Co-Pilot changes something; that change is what Undo takes back.
    let before = opacity(&editor);
    let result = assistant.execute_tool(
        &mut editor,
        &AssistantSettings::default(),
        &ToolCall {
            id: "c1".into(),
            name: crate::assistant_bus::COMMAND_TOOL.into(),
            input: serde_json::json!({"command": {
                "cmd": "set_param", "address": "/surface/logo/opacity", "value": 0.2
            }}),
        },
        0.0,
    );
    assert!(!result.is_error, "{}", result.content);
    assert_ne!(opacity(&editor), before);
    assert!(assistant.can_undo(&editor));

    // Not under a live show.
    assert_eq!(assistant.undo_from_phone(&mut editor, true), 0);
    assert!(editor.status.contains("not during a show"));
    // Not while the run is still editing.
    assistant.running = true;
    assert_eq!(assistant.undo_from_phone(&mut editor, false), 0);
    assistant.running = false;
    assert_eq!(opacity(&editor), Some(ParamValue::Number(0.2)));
    assert!(assistant.can_undo(&editor), "a refusal spends nothing");

    editor.remote_dirty = false;
    assert_eq!(assistant.undo_from_phone(&mut editor, false), 1);
    assert_eq!(opacity(&editor), before);
    assert!(editor.remote_dirty, "the phone is told at once");
    assert!(!assistant.can_undo(&editor));
    assert_eq!(
        assistant.undo_from_phone(&mut editor, false),
        0,
        "only once"
    );
}
