//! The Co-Pilot's command-bus tools, ghost diffs, actor-tagged undo, and the in-process runtime
//! driven end to end by a mock SSE Claude stream (no network).

#![allow(clippy::unwrap_used, clippy::needless_pass_by_value)]

use super::*;
use crate::assistant::{AssistantEvent, AssistantState, NativeSidecar};
use crate::assistant_anthropic::{sse_script, AnthropicClient, FakeTransport};
use crate::assistant_loop::ModelClient;
use crate::settings::AssistantSettings;
use lumap_core::params::ParamValue;
use lumap_core::project::demo_project;
use std::time::{Duration, Instant};

fn command_call(id: &str, command: Value) -> ToolCall {
    ToolCall {
        id: id.into(),
        name: COMMAND_TOOL.into(),
        input: json!({ "command": command }),
    }
}

fn opacity(e: &Editor, id: &str) -> f64 {
    e.project.surface(id).unwrap().opacity
}

#[test]
fn tool_definitions_list_every_command_and_query() {
    let tools = tool_definitions();
    let names: Vec<&str> = tools.iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert_eq!(names, [COMMAND_TOOL, QUERY_TOOL, PREFLIGHT_TOOL]);
    let desc = tools[0]["description"].as_str().unwrap();
    for cmd in [
        "set_param {address, value}",
        "toggle_blackout",
        "apply_look",
        "go_cue",
    ] {
        assert!(desc.contains(cmd), "{cmd} missing from {desc}");
    }
    assert!(tools[1]["description"]
        .as_str()
        .unwrap()
        .contains("surfaces"));
}

#[test]
fn preview_dry_runs_and_shows_diff_and_ghost_without_changing_anything() {
    let mut editor = Editor::new(demo_project(), None);
    let mut ledger = Vec::new();
    let before = editor.project.clone();
    let mut tools = BusTools {
        editor: &mut editor,
        ledger: &mut ledger,
        auto_approve_read_only: true,
        now: 0.0,
    };
    let call = command_call(
        "c1",
        json!({"cmd": "set_param", "address": "/surface/logo/opacity", "value": 0.25}),
    );
    let p = tools.preview(&call);
    assert!(p.needs_approval && p.refused.is_none());
    assert!(p.summary.contains("/surface/logo/opacity"));
    assert!(p
        .diff
        .iter()
        .any(|d| d.path == "surfaces[logo].opacity" && d.after == "0.25"));
    assert_eq!(p.ghost.len(), 1);
    assert_eq!(
        (p.ghost[0].surface.as_str(), p.ghost[0].kind),
        ("logo", GhostKind::Changed)
    );
    assert_eq!(p.ghost[0].points.len(), 32);
    assert_eq!(tools.editor.project, before, "a preview changes nothing");
    assert!(tools.editor.bus.recent_audit().back().unwrap().dry_run);

    // Read-only steps skip the card when the setting allows it.
    let select = command_call("c2", json!({"cmd": "select_surface", "id": "logo"}));
    assert!(!tools.preview(&select).needs_approval);
    let q = ToolCall {
        id: "q".into(),
        name: QUERY_TOOL.into(),
        input: json!({"query": {"query": "surfaces"}}),
    };
    assert!(!tools.preview(&q).needs_approval);
    let res = tools.execute(&q);
    assert!(!res.is_error && res.content.contains("\"logo\""));

    // A bad command or an unknown tool is refused before any approval.
    let bad = command_call("c3", json!({"cmd": "fly_to_the_moon"}));
    assert!(tools.preview(&bad).refused.is_some());
    let unknown = ToolCall {
        id: "u".into(),
        name: "weld".into(),
        input: json!({}),
    };
    assert!(tools.preview(&unknown).refused.is_some());
    assert!(!call_is_mutating(&q) && call_is_mutating(&call) && !call_is_mutating(&select));
}

#[test]
fn an_mcp_preview_is_answered_on_the_editor_thread_and_changes_nothing() {
    use lumap_control::mcp::{handle_json_rpc_profile, McpProfile};
    use lumap_control::web::{RemoteCommand, RemoteState};
    let mut editor = Editor::new(demo_project(), None);
    let (project, undo, dirty) = (
        editor.project.clone(),
        editor.history.undo_len(),
        editor.dirty,
    );
    let body = r#"{"jsonrpc":"2.0","id":9,"method":"tools/call","params":{"name":"lumap_preview","arguments":{"command":{"cmd":"set_param","address":"/surface/logo/opacity","value":0.25}}}}"#;
    let outcome = handle_json_rpc_profile(body, &RemoteState::default(), None, McpProfile::Show);
    // Nothing is answered on the MCP thread: the preview goes to the editor.
    assert!(outcome.response.is_none());
    assert!(matches!(&outcome.commands[..], [RemoteCommand::Preview(_)]));
    let response = outcome
        .deliver(|c| match c {
            RemoteCommand::Preview(req) => editor.answer_preview(req, 0.0),
            other => panic!("unexpected {other:?}"),
        })
        .unwrap();
    assert_eq!(response["id"], json!(9));
    let text = response["result"]["content"][0]["text"].as_str().unwrap();
    let answer: Value = serde_json::from_str(text).unwrap();
    assert_eq!(answer["ok"], json!(true));
    assert!(answer["refused"].is_null());
    assert_eq!(answer["command"], json!("param.set"));
    assert!(answer["diff"]
        .as_array()
        .unwrap()
        .iter()
        .any(|d| d["path"] == "surfaces[logo].opacity" && d["after"] == "0.25"));
    let ghost = answer["ghost"].as_array().unwrap();
    assert_eq!(ghost.len(), 1);
    assert_eq!(ghost[0]["surface"], json!("logo"));
    assert_eq!(ghost[0]["kind"], json!("changed"));
    // The show, its undo history and its unsaved flag are as they were.
    assert_eq!(editor.project, project);
    assert_eq!(editor.history.undo_len(), undo);
    assert_eq!(editor.dirty, dirty);
    let last = editor.bus.recent_audit().back().unwrap();
    assert!(last.dry_run && last.actor == Actor::Mcp);
}

#[test]
fn the_bus_refuses_structural_steps_while_a_show_runs() {
    let mut editor = Editor::new(demo_project(), None);
    editor.store_cue("Opening", 0.0);
    editor.store_cue("Closing", 0.0);
    editor.enter_show_mode();
    editor.cue_go(0, 1.0);
    editor.tick_ambient(1.1);
    let mut ledger = Vec::new();
    let mut tools = BusTools {
        editor: &mut editor,
        ledger: &mut ledger,
        auto_approve_read_only: true,
        now: 1.2,
    };
    let out = tools.editor.project.outputs[0].id.clone();
    let add = command_call("a", json!({"cmd": "add_surface", "output": out}));
    assert!(tools.preview(&add).refused.is_some());
}

#[test]
fn copilot_changes_are_ledgered_and_undo_keeps_the_persons_edits() {
    let mut editor = Editor::new(demo_project(), None);
    let settings = AssistantSettings::default();
    let mut assistant = AssistantState::default();
    let logo_before = opacity(&editor, "logo");
    let r = assistant.execute_tool(
        &mut editor,
        &settings,
        &command_call(
            "c1",
            json!({"cmd": "set_param", "address": "/surface/logo/opacity", "value": 0.25}),
        ),
        0.0,
    );
    assert!(!r.is_error, "{}", r.content);
    assert!((opacity(&editor, "logo") - 0.25).abs() < 1e-9);
    assert_eq!(assistant.ledger.len(), 1);
    assert!(assistant.can_undo(&editor));

    // The person then edits another surface and the master.
    assert!(editor.set_param("/surface/wall-left/opacity", ParamValue::Number(0.5)));
    editor.commit();
    assert!(editor.set_param("/show/master", ParamValue::Number(0.7)));
    editor.commit();

    assert_eq!(assistant.undo_changes(&mut editor), 1);
    assert!((opacity(&editor, "logo") - logo_before).abs() < 1e-9);
    assert!(
        (opacity(&editor, "wall-left") - 0.5).abs() < 1e-9,
        "the person's edit stays"
    );
    assert!((editor.project.master - 0.7).abs() < 1e-9);
    assert!(!assistant.can_undo(&editor));
    assert_eq!(editor.history.undo_label(), Some("Undo Co-Pilot changes"));
}

fn mock_factory(streams: Vec<String>) -> crate::assistant_native::ClientFactory {
    let mut streams = Some(streams);
    Box::new(move |events: std::sync::mpsc::Sender<AssistantEvent>| {
        let mut client =
            AnthropicClient::new(FakeTransport::new(streams.take().unwrap_or_default()));
        client.on_delta(move |t| {
            let _ = events.send(AssistantEvent::Delta {
                text: t.to_string(),
            });
        });
        Ok(Box::new(client) as Box<dyn ModelClient + Send>)
    })
}

fn pump(
    assistant: &mut AssistantState,
    editor: &mut Editor,
    settings: &AssistantSettings,
    mut until: impl FnMut(&AssistantState) -> bool,
) -> Vec<crate::assistant::ServicedStep> {
    let deadline = Instant::now() + Duration::from_secs(20);
    let mut steps = Vec::new();
    loop {
        steps.extend(assistant.service_tools(editor, settings, 0.0, None));
        assistant.tick();
        if until(assistant) {
            return steps;
        }
        assert!(
            Instant::now() < deadline,
            "the Co-Pilot run did not get there in time"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn native_copilot_runs_over_mock_sse_with_ghost_approval_and_undo() {
    let mut editor = Editor::new(demo_project(), None);
    let settings = AssistantSettings::default();
    assert_eq!(settings.model, "claude-opus-5-5");
    let mut assistant = AssistantState::default();
    assistant.set_sidecar(Box::new(NativeSidecar::new(mock_factory(vec![
        sse_script(
            "Dimming the logo.",
            &[(
                "toolu_1",
                COMMAND_TOOL,
                json!({"command": {"cmd": "set_param", "address": "/surface/logo/opacity", "value": 0.3}}),
            )],
            1_000,
            80,
        ),
        sse_script(
            "Trying the left wall too.",
            &[(
                "toolu_2",
                COMMAND_TOOL,
                json!({"command": {"cmd": "set_param", "address": "/surface/wall-left/opacity", "value": 0.1}}),
            )],
            1_200,
            60,
        ),
        sse_script("Logo dimmed; left wall left alone.", &[], 1_400, 40),
    ]))));
    let logo_before = opacity(&editor, "logo");
    let left_before = opacity(&editor, "wall-left");

    assistant.start_run(&editor, &settings, "Dim the logo".into());
    assert!(assistant.running, "{:?}", assistant.last_error);

    // Step 1: the card shows the ghost and diff; nothing changed yet.
    pump(&mut assistant, &mut editor, &settings, |a| {
        a.pending_approval.is_some()
    });
    let card = assistant.pending_approval.clone().unwrap();
    assert_eq!(card.action, COMMAND_TOOL);
    assert!(card.diff.iter().any(|d| d.path == "surfaces[logo].opacity"));
    assert!(card.ghost.iter().any(|g| g.surface == "logo"));
    assert!((opacity(&editor, "logo") - logo_before).abs() < 1e-9);
    assert!(assistant
        .steps
        .iter()
        .any(|(_, d)| d == "Dimming the logo."));

    // Approve: it runs as the Assistant actor.
    assistant.decide_approval(true, false);
    pump(&mut assistant, &mut editor, &settings, |a| {
        a.pending_approval
            .as_ref()
            .is_some_and(|p| p.id == "toolu_2")
    });
    assert!((opacity(&editor, "logo") - 0.3).abs() < 1e-9);
    assert!(editor
        .bus
        .recent_audit()
        .iter()
        .any(|e| e.actor == Actor::Assistant && !e.dry_run && e.accepted));

    // Step 2: rejected; the wall is untouched and the run finishes.
    assistant.decide_approval(false, false);
    pump(&mut assistant, &mut editor, &settings, |a| !a.running);
    assert_eq!(
        assistant.last_summary.as_deref(),
        Some("Logo dimmed; left wall left alone.")
    );
    assert!((opacity(&editor, "wall-left") - left_before).abs() < 1e-9);
    assert!(assistant.cost_usd > 0.0);

    // A person edit after the run survives the Co-Pilot's undo.
    assert!(editor.set_param("/show/master", ParamValue::Number(0.6)));
    editor.commit();
    assert_eq!(assistant.undo_changes(&mut editor), 1);
    assert!((opacity(&editor, "logo") - logo_before).abs() < 1e-9);
    assert!((editor.project.master - 0.6).abs() < 1e-9);
}

#[test]
fn approved_steps_wait_while_the_person_is_busy_and_stop_halts_the_run() {
    let mut editor = Editor::new(demo_project(), None);
    let settings = AssistantSettings::default();
    let mut assistant = AssistantState::default();
    assistant.set_sidecar(Box::new(NativeSidecar::new(mock_factory(vec![
        sse_script(
            "",
            &[(
                "t1",
                COMMAND_TOOL,
                json!({"command": {"cmd": "toggle_blackout"}}),
            )],
            10,
            10,
        ),
    ]))));
    assistant.start_run(&editor, &settings, "Blackout".into());
    pump(&mut assistant, &mut editor, &settings, |a| {
        a.pending_approval.is_some()
    });
    assistant.decide_approval(true, false);
    let deadline = Instant::now() + Duration::from_secs(20);
    while assistant.waiting.is_empty() {
        let ran = assistant.service_tools(&mut editor, &settings, 0.0, Some("typing in a field"));
        assert!(ran.is_empty());
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(
        !editor.project.blackout,
        "nothing ran under the person's hands"
    );
    assert!(editor.status.contains("typing in a field"));
    assistant.stop();
    assert!(!assistant.running);
    assert!(assistant.waiting.is_empty());
    assert!(!editor.project.blackout);
    assert_eq!(assistant.last_error.as_deref(), Some("Stopped by user."));
}

#[test]
fn missing_api_key_is_reported_not_hung() {
    let mut editor = Editor::new(demo_project(), None);
    let settings = AssistantSettings::default();
    let mut assistant = AssistantState::default();
    assistant.set_sidecar(Box::new(NativeSidecar::new(Box::new(|_| {
        Err("ANTHROPIC_API_KEY is not set".to_string())
    }))));
    assistant.start_run(&editor, &settings, "Hello".into());
    assert!(!assistant.running);
    assert!(assistant
        .last_error
        .as_deref()
        .unwrap()
        .contains("ANTHROPIC_API_KEY"));
    let _ = &mut editor;
}
