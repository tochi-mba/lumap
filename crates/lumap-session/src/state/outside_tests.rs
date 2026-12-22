//! Paused, other programs change nothing whichever way they come in, are told so, and may still
//! look; phones go on as before.

use super::*;
use lumap_control::mcp::{handle_json_rpc_profile, McpProfile};
use lumap_control::web::{RemoteRole, RemoteState};
use lumap_core::project::demo_project;
use serde_json::{json, Value};

fn room() -> Editor {
    let mut e = Editor::new(demo_project(), None);
    e.project.companion.enabled = true;
    e.project.companion.speak_audio = false;
    e.project.companion.allow_ambient_edits = true;
    e
}

/// One MCP tool called the way the server does it, answered by this editor.
fn mcp(e: &mut Editor, tool: &str, args: &Value, state: &RemoteState) -> Value {
    let body = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
        "params": {"name": tool, "arguments": args}});
    let outcome = handle_json_rpc_profile(&body.to_string(), state, None, McpProfile::Studio);
    outcome
        .deliver(|c| {
            let _ = e.run_remote_command(c, 0.0);
        })
        .unwrap()["result"]
        .clone()
}

/// A companion route's commands from `phone`, or from a link no phone was paired with.
fn post(e: &Editor, phone: Option<&str>, path: &str, body: &str) -> Vec<RemoteCommand> {
    let state = RemoteState {
        companion_ambient: Some(e.ambient_listing_json(true)),
        ..RemoteState::default()
    };
    let got = RemoteRole::Full.parse_request_from(phone, "POST", path, body, &state);
    assert_eq!(got.status, 200, "{path}: {}", got.body);
    assert!(!got.commands.is_empty(), "{path}");
    got.commands
}

const ZONE: &str = r#"{"label":"Window","rect":[0.1,0.1,0.2,0.2],"reason":"window"}"#;

#[test]
fn a_paused_mcp_client_is_told_so_changes_nothing_and_may_look() {
    let mut e = room();
    let state = RemoteState::default();
    let master = |v: f64| json!({"address": "/show/master", "value": v});
    let went = mcp(&mut e, "lumap_set_param", &master(0.5), &state);
    assert_ne!(went["isError"], json!(true), "{went}");
    assert!((e.project.master - 0.5).abs() < 1e-9);
    assert!(e.take_outside_heard()[0].refused.is_none());

    e.pause_outside(true);
    for (tool, args) in [
        ("lumap_set_param", master(0.2)),
        ("lumap_toggle_blackout", json!({})),
    ] {
        let refused = mcp(&mut e, tool, &args, &state);
        assert_eq!(refused["isError"], json!(true), "{tool}: {refused}");
        assert_eq!(refused["content"][0]["text"], json!(PAUSED));
        assert_eq!(
            refused["structuredContent"]["code"],
            json!("paused_at_editor")
        );
    }
    assert!((e.project.master - 0.5).abs() < 1e-9);
    assert!(!e.project.blackout);
    let heard = e.take_outside_heard();
    assert_eq!(heard.len(), 2, "{heard:?}");
    assert!(heard.iter().all(|h| h.refused.as_deref() == Some(PAUSED)));

    // Looking goes on: what a command would do, and the show itself.
    let would = json!({"command": {"cmd": "set_param", "address": "/show/master", "value": 0.2}});
    let looked = mcp(&mut e, "lumap_preview", &would, &state);
    assert_ne!(looked["isError"], json!(true), "{looked}");
    let read = mcp(&mut e, "lumap_query_state", &json!({}), &state);
    assert_ne!(read["isError"], json!(true), "{read}");
    assert!(e.take_outside_heard().is_empty(), "looking is no change");

    e.pause_outside(false);
    mcp(&mut e, "lumap_set_param", &master(0.2), &state);
    assert!((e.project.master - 0.2).abs() < 1e-9);
}

#[test]
fn a_pause_holds_the_companion_api_for_programs_and_not_for_phones() {
    let mut e = room();
    e.pause_outside(true);
    // Bare (MCP) and from a link with no paired phone (the HTTP companion API).
    let bare = lumap_core::companion::CompanionCommand::SetEnabled(false);
    let mut asked = vec![RemoteCommand::Companion(bare)];
    asked.extend(post(&e, None, "/api/companion/dead_zones", ZONE));
    asked.extend(post(
        &e,
        None,
        "/api/companion/ambient",
        r#"{"op":"put","what":{"illusion":"globe"},"place":"logo"}"#,
    ));
    asked.extend(post(&e, None, "/api/companion/tell", r#"{"text":"undo"}"#));
    for command in asked {
        let said = format!("{command:?}");
        assert_eq!(
            e.run_remote_command(command, 1.0),
            Err(PAUSED.into()),
            "{said}"
        );
    }
    assert!(e.project.companion.enabled);
    assert!(e.project.companion.dead_zones.is_empty());
    assert!(e.project.ambient.piece("globe").is_none());

    // The owner's phone is a person's hand: the companion and Blackout answer it as always.
    for command in post(&e, Some("phone-o"), "/api/companion/dead_zones", ZONE) {
        assert_eq!(e.run_remote_command(command, 2.0), Ok(true));
    }
    assert_eq!(e.project.companion.dead_zones.len(), 1);
    for command in post(
        &e,
        None,
        "/api/param",
        r#"{"address":"/show/blackout","value":true}"#,
    ) {
        assert_eq!(e.run_remote_command(command, 3.0), Ok(true));
    }
    assert!(e.project.blackout);
}

#[test]
fn a_pause_outlives_the_show_it_was_made_in() {
    let mut old = room();
    old.pause_outside(true);
    let mut next = room();
    next.adopt_services(&mut old);
    assert!(next.outside_paused());
}

#[test]
fn what_is_published_says_so_and_a_companion_tool_then_queues_nothing() {
    let mut e = room();
    e.start_ephemeral_remote();
    let say = json!({"text": "Hello"});
    let published = e.build_remote_state(0.0);
    let said = mcp(&mut e, "companion_say", &say, &published);
    assert_ne!(said["isError"], json!(true), "{said}");
    assert_eq!(e.take_outside_heard().len(), 1);

    e.pause_outside(true);
    let published = e.build_remote_state(0.0);
    assert_eq!(
        published.companion.as_ref().unwrap()["paused_at_editor"],
        json!(true)
    );
    let refused = mcp(&mut e, "companion_say", &say, &published);
    assert_eq!(refused["isError"], json!(true), "{refused}");
    assert_eq!(refused["content"][0]["text"], json!(PAUSED));
    assert!(e.take_outside_heard().is_empty(), "nothing was queued");
    let looked = mcp(&mut e, "companion_state", &json!({}), &published);
    assert_ne!(looked["isError"], json!(true), "{looked}");
}
