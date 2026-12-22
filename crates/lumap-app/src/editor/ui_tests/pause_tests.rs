//! *Pause other programs*, pressed the way a person does: what the lab has under way stops
//! before its next step, a program on the MCP server is refused and told so, both may still
//! look, and only a person lets them go on.

#![allow(clippy::unwrap_used)]

use super::{click, harness, settle};
use crate::editor::lab::plugin;
use crate::editor::panels::lab_pill::PAUSE;
use crate::editor::scan::Kind;
use crate::editor::{Editor, LumapApp};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use lumap_control::lab::{LabRequest, Reply, UiEvent};
use lumap_control::mcp::McpProfile;
use lumap_control::mcp_tools::PAUSED;
use lumap_core::project::demo_project;
use serde_json::{json, Value};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::{Duration, Instant};

type Ui = Harness<'static, LumapApp>;

fn editor() -> Ui {
    let mut h = harness(Editor::new(demo_project(), None));
    // Nobody is at the mouse, so the lab is not held up by a person.
    assert!(matches!(ask(&mut h, LabRequest::State), Ok(Reply::Json(_))));
    h
}

fn send(h: &mut Ui, request: LabRequest) -> Receiver<Reply> {
    let answer = h.state_mut().lab.submit(request);
    h.run_steps(4);
    answer
}

fn ask(h: &mut Ui, request: LabRequest) -> Result<Reply, TryRecvError> {
    send(h, request).try_recv()
}

fn list(actions: Value) -> LabRequest {
    LabRequest::Act(serde_json::from_value(actions).unwrap())
}

fn set_master(value: f64) -> Value {
    json!({"do": "param", "address": "/show/master", "value": value})
}

/// Opens the pill, whatever it says just now.
fn open_pill(h: &mut Ui) {
    let paused = h.state().editor.outside_paused();
    let label = h.state().panels.lab.pill_label(Instant::now(), paused);
    h.get_by_label(&label).click();
    settle(h);
    assert!(h.state().panels.lab.popover_open, "{label}");
}

fn refused(answer: Result<Reply, TryRecvError>) -> String {
    match answer {
        Ok(Reply::Error(423, why)) => why,
        other => panic!("expected 423, got {other:?}"),
    }
}

/// One tool called over the MCP server's real socket, while the editor goes on drawing.
fn mcp(h: &mut Ui, tool: &str, args: &Value) -> Value {
    use std::io::{Read, Write};
    let remote = h.state().editor.remote.as_ref().unwrap();
    let key = remote.mcp_token(McpProfile::Studio);
    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], remote.addr().port()));
    let body = json!({"jsonrpc": "2.0", "id": 5, "method": "tools/call",
        "params": {"name": tool, "arguments": args}})
    .to_string();
    let call = std::thread::spawn(move || {
        let mut s = std::net::TcpStream::connect(addr).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
        write!(
            s,
            "POST /api/companion/mcp HTTP/1.1\r\nHost: {addr}\r\nAuthorization: Bearer {key}\r\n\
             Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
        .unwrap();
        let mut raw = String::new();
        s.read_to_string(&mut raw).unwrap();
        raw
    });
    let deadline = Instant::now() + Duration::from_secs(20);
    while !call.is_finished() && Instant::now() < deadline {
        h.step();
        std::thread::sleep(Duration::from_millis(5));
    }
    let raw = call.join().unwrap();
    let (_, answer) = raw.split_once("\r\n\r\n").unwrap();
    serde_json::from_str::<Value>(answer.trim()).unwrap()["result"].clone()
}

#[test]
fn a_pause_in_the_middle_of_a_list_stops_it_there_and_says_where() {
    let mut h = editor();
    let steps = json!([set_master(0.6), {"do": "wait", "ms": 5000}, set_master(0.2)]);
    let started = Instant::now();
    let answer = send(&mut h, list(steps));
    assert!((h.state().editor.project.master - 0.6).abs() < 1e-9);
    assert_eq!(answer.try_recv().unwrap_err(), TryRecvError::Empty);

    // The list goes on after five seconds: the button is pressed before that.
    h.state_mut().panels.lab.popover_open = true;
    h.step();
    h.get_by_label(PAUSE).click();
    settle(&mut h);
    assert!(h.state().editor.outside_paused());
    assert_eq!(
        refused(answer.try_recv()),
        "Paused at the editor before step 3 of 3 (param): the rest was not done"
    );
    // Past when it would have gone on.
    std::thread::sleep(Duration::from_millis(5200).saturating_sub(started.elapsed()));
    h.run_steps(5);
    assert!((h.state().editor.project.master - 0.6).abs() < 1e-9);
    let last = h.state().panels.lab.entries.back().unwrap();
    assert!(last.error.as_deref().unwrap().contains("step 3 of 3"));

    // New changes are refused, looking is not.
    refused(ask(&mut h, list(json!([set_master(0.1)]))));
    match ask(&mut h, LabRequest::State) {
        Ok(Reply::Json(state)) => assert_eq!(state["paused"], true),
        other => panic!("{other:?}"),
    }
    click(&mut h, "Resume");
    assert!(matches!(
        ask(&mut h, list(json!([set_master(0.3)]))),
        Ok(Reply::Json(_))
    ));
    assert!((h.state().editor.project.master - 0.3).abs() < 1e-9);
}

#[test]
fn a_pause_stops_the_labs_scan_and_not_a_persons() {
    for of_the_lab in [true, false] {
        let mut h = editor();
        let app = h.state_mut();
        app.start_scan(Kind::Full, Some("left"), Instant::now())
            .unwrap();
        app.live.lab_scan = of_the_lab;
        app.scan.as_mut().unwrap().set_blind_for_test();
        h.run_steps(2);
        assert!(h.state().scan_running());
        h.state_mut().editor.pause_outside(true);
        h.run_steps(3);
        assert_eq!(h.state().scan_running(), !of_the_lab, "{of_the_lab}");
        assert_eq!(h.state().editor.scan_pattern.is_none(), of_the_lab);
    }
}

#[test]
fn an_mcp_program_shows_on_the_pill_is_paused_there_and_told_so() {
    let mut h = editor();
    h.state_mut().panels.lab = crate::editor::lab::activity::LabUiState::default();
    h.state_mut().editor.start_ephemeral_remote();
    h.run_steps(3);
    let master = |v: f64| json!({"address": "/show/master", "value": v});
    let done = mcp(&mut h, "lumap_set_param", &master(0.7));
    assert_ne!(done["isError"], true, "{done}");
    h.run_steps(2);
    assert_eq!(h.state().panels.lab.display_name(), "Outside AI");
    assert!(!h.state().panels.lab.active, "it opens no lab");

    // Also in the middle of a live show.
    h.state_mut().editor.enter_show_mode();
    settle(&mut h);
    open_pill(&mut h);
    click(&mut h, PAUSE);
    assert!(h.query_by_label("Outside AI paused").is_some());
    let refused = mcp(&mut h, "lumap_set_param", &master(0.1));
    assert_eq!(refused["isError"], true, "{refused}");
    assert_eq!(refused["content"][0]["text"], PAUSED);
    let looked = mcp(&mut h, "lumap_query_state", &json!({}));
    assert_ne!(looked["isError"], true, "{looked}");
    assert!((h.state().editor.project.master - 0.7).abs() < 1e-9);

    // The person's own Blackout answers as ever.
    let now = h.state().editor.sources.time();
    assert!(h.state_mut().editor.toggle_blackout(now));
    assert!(h.state().editor.project.blackout);
}

#[test]
fn the_lab_cannot_let_itself_go_on() {
    let mut h = editor();
    open_pill(&mut h);
    click(&mut h, PAUSE);
    let press = UiEvent::Click {
        label: "Resume".into(),
        nth: None,
    };
    refused(ask(&mut h, LabRequest::UiInput(press)));
    // Nor with a click that was already on its way when the pause came.
    let shared = h.state().lab.plugin_handle();
    {
        let mut hands = shared.lock().unwrap();
        let resume = plugin::find(&hands.tree, "Resume", 0).unwrap();
        let clicked = plugin::accesskit_click(resume.node_id.unwrap()).pop();
        hands.queue.push_back(clicked.unwrap());
    }
    h.run_steps(4);
    assert!(shared.lock().unwrap().queue.is_empty());
    assert!(h.state().editor.outside_paused());
    click(&mut h, "Resume");
    assert!(!h.state().editor.outside_paused());
}
