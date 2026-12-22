//! **Pause** on the pill stops what a program has under way, and nothing of it runs afterwards:
//! not in the project, not on the wall, not through the camera. Driven through the lab's own
//! way in and the MCP route of the running server.

#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::*;
use lumap_control::lab::{LabRequest, Reply};
use lumap_control::mcp::McpProfile;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

type Ui = Harness<'static, LumapApp>;

/// A settings folder of the test's own: Pause is kept in it, and the tests share one otherwise.
pub(super) fn own_computer() -> tempfile::TempDir {
    tempfile::tempdir().unwrap()
}

/// lumap's editor on the computer `pc`.
pub(super) fn at(pc: &tempfile::TempDir) -> Editor {
    let mut e = Editor::new(demo_project(), None);
    e.use_this_computer_in(pc.path());
    e
}

fn acts(h: &mut Ui, list: Value) -> Receiver<Reply> {
    let list = serde_json::from_value(list).unwrap();
    let answer = h.state_mut().lab.submit(LabRequest::Act(list));
    h.run_steps(4);
    answer
}

/// What a request that Pause ended is told.
fn paused_answer(answer: &Receiver<Reply>) -> String {
    match answer.try_recv() {
        Ok(Reply::Error(423, why)) => why,
        other => panic!("not ended by Pause: {other:?}"),
    }
}

fn master(h: &Ui) -> f64 {
    h.state().editor.project.master
}

/// The lab, long after every wait of its lists has run out.
fn much_later(h: &mut Ui) {
    let ctx = h.ctx.clone();
    for _ in 0..4 {
        let app = h.state_mut();
        let mut lab = std::mem::take(&mut app.lab);
        lab.tick(app, &ctx, Instant::now() + Duration::from_mins(5));
        app.lab = lab;
        h.run_steps(2);
    }
}

/// Nothing after the wait has happened: to the project, the recorder or the wall.
fn nothing_more_happened(h: &Ui) {
    assert_eq!(master(h), 0.5);
    let app = h.state();
    assert!(app.editor.project.cues.is_empty(), "a cue was stored");
    assert!(app.editor.record_ask.is_none() && !app.record.active());
    assert!(
        app.editor.scan_pattern.is_none(),
        "a pattern is on the wall"
    );
    assert!(app.editor.open_outputs.is_empty(), "a window was opened");
}

/// Before the change the list ran on: Pause was looked at only when a request came in.
#[test]
fn pause_in_the_middle_of_a_list_drops_the_rest_for_good() {
    let pc = own_computer();
    let mut h = harness(at(&pc));
    let answer = acts(
        &mut h,
        json!([
            {"do": "param", "address": "/show/master", "value": 0.5},
            {"do": "show_pattern", "projector": "left", "pattern": {"kind": "grid"}},
            {"do": "wait", "ms": 20000},
            {"do": "param", "address": "/show/master", "value": 0.9},
            {"do": "store_cue", "name": "late"},
            {"do": "recording", "on": true},
            {"do": "open_window", "projector": "left"},
        ]),
    );
    assert_eq!(master(&h), 0.5);
    // The harness draws the projector's window over the panels: out of the way of the click.
    h.state_mut().editor.open_outputs.clear();
    settle(&mut h);
    assert!(h.state().editor.scan_pattern.is_some());

    click(&mut h, "Lab working");
    click(&mut h, "Pause the lab");
    let why = paused_answer(&answer);
    assert!(
        why.contains("Paused at the editor after step 3 of 7 (wait)"),
        "{why}"
    );
    let line = h.state().panels.lab.last_line.clone().unwrap();
    assert!(line.contains("after step 3 of 7"), "{line}");
    nothing_more_happened(&h);

    click(&mut h, "Resume");
    much_later(&mut h);
    nothing_more_happened(&h);
}

#[test]
fn pause_ends_a_photo_and_refuses_the_next_and_keeps_a_persons_camera() {
    let pc = own_computer();
    let mut h = harness(at(&pc));
    let held = acts(&mut h, json!([{"do": "camera", "hold": true}]));
    assert!(matches!(held.try_recv(), Ok(Reply::Json(_))));
    assert!(h.state().live.camera_hold.is_some());
    let photo = || LabRequest::Camera {
        settle_ms: Some(60_000),
        frames: None,
        camera: None,
    };
    let under_way = h.state_mut().lab.submit(photo());
    settle(&mut h);
    assert!(under_way.try_recv().is_err(), "it settles for a minute");

    h.state_mut().panels.lab.paused = true;
    settle(&mut h);
    paused_answer(&under_way);
    assert!(h.state().live.camera_hold.is_none(), "the lab's hold ends");
    let next = h.state_mut().lab.submit(photo());
    let moved = h.state_mut().lab.submit(LabRequest::CameraDrift);
    let look = h.state_mut().lab.submit(LabRequest::State);
    settle(&mut h);
    paused_answer(&next);
    paused_answer(&moved);
    assert!(matches!(look.try_recv(), Ok(Reply::Json(_))), "it may look");

    // One a person asked for is theirs, whatever the lab does.
    h.state_mut().panels.lab.paused = false;
    settle(&mut h);
    let theirs = Some(Instant::now() + Duration::from_mins(20));
    h.state_mut().live.camera_hold = theirs;
    h.state_mut().panels.lab.paused = true;
    settle(&mut h);
    assert_eq!(h.state().live.camera_hold, theirs);
}

/// The editor's own buttons (a close-up, a glare check, a proof sheet) go through the lab's code
/// too. Without the mark on the request Pause dropped them and refused the next.
#[test]
fn what_a_person_asked_for_goes_on_and_may_start_while_the_lab_is_paused() {
    let pc = own_computer();
    let mut h = harness(at(&pc));
    let list = |list: Value| LabRequest::Act(serde_json::from_value(list).unwrap());
    let level = |v: f64| json!({"do": "param", "address": "/show/master", "value": v});
    let theirs = list(json!([{"do": "wait", "ms": 20000}, level(0.3)]));
    h.state_mut().lab.submit_from_screen(theirs);
    settle(&mut h);
    h.state_mut().panels.lab.paused = true;
    settle(&mut h);
    much_later(&mut h);
    assert_eq!(master(&h), 0.3);
    h.state_mut()
        .lab
        .submit_from_screen(list(json!([level(0.6)])));
    settle(&mut h);
    assert_eq!(master(&h), 0.6);
    let programs = acts(&mut h, json!([level(0.9)]));
    paused_answer(&programs);
    assert_eq!(master(&h), 0.6);
}

/// One asked for while the film before it is being finished would begin by itself later.
#[test]
fn a_recording_the_lab_has_waiting_is_dropped_and_a_persons_is_not() {
    use crate::editor::record::By;
    let pc = own_computer();
    let mut h = harness(at(&pc));
    let app = h.state_mut();
    for labs in [true, false] {
        app.panels.lab.paused = false;
        app.keep_programs_paused(Instant::now());
        app.live.record_next = Some(("Film".into(), By::Hand));
        app.panels.lab.recording_next = labs;
        app.panels.lab.paused = true;
        app.keep_programs_paused(Instant::now());
        assert_eq!(app.live.record_next.is_none(), labs);
    }
}

#[test]
fn a_running_show_has_the_pill_and_pause_works_there() {
    let pc = own_computer();
    let mut h = harness(at(&pc));
    h.state_mut().editor.enter_show_mode();
    settle(&mut h);
    let before = master(&h);
    let answer = acts(
        &mut h,
        json!([
            {"do": "wait", "ms": 20000},
            {"do": "param", "address": "/show/master", "value": 0.2},
        ]),
    );
    h.state_mut().editor.open_outputs.clear();
    settle(&mut h);
    click(&mut h, "Lab working");
    click(&mut h, "Pause the lab");
    assert!(h.state().editor.show_mode, "the show goes on");
    paused_answer(&answer);
    click(&mut h, "Resume");
    much_later(&mut h);
    assert_eq!(master(&h), before);
}

/// A tool call over the real socket, with the editor's frames running meanwhile.
fn mcp(h: &mut Ui, key: &str, call: &str) -> String {
    let port = h.state().editor.remote.as_ref().unwrap().addr().port();
    let (key, call) = (key.to_string(), call.to_string());
    let asks = std::thread::spawn(move || {
        let addr = std::net::SocketAddr::from(([127, 0, 0, 1], port));
        let mut s = std::net::TcpStream::connect(addr).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        write!(
            s,
            "POST /api/companion/mcp HTTP/1.1\r\nHost: {addr}\r\nAuthorization: Bearer {key}\r\n\
             Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{call}",
            call.len()
        )
        .unwrap();
        let mut raw = String::new();
        s.read_to_string(&mut raw).unwrap();
        raw
    });
    let deadline = Instant::now() + Duration::from_secs(15);
    while !asks.is_finished() {
        assert!(Instant::now() < deadline, "no answer");
        h.step();
        std::thread::sleep(Duration::from_millis(5));
    }
    settle(h);
    asks.join().unwrap()
}

/// An AI app alone, with no lab running: before the change there was no pill, no pause and no
/// way to end a key.
#[test]
fn the_pill_pauses_and_revokes_an_ai_app_that_comes_in_over_mcp() {
    let _settings = settings_guard();
    let pc = own_computer();
    let mut h = harness(at(&pc));
    h.state_mut().editor.start_ephemeral_remote();
    settle(&mut h);
    assert!(h.query_by_label("Lab").is_none(), "nobody has come in yet");
    let show = |h: &Ui| {
        let remote = h.state().editor.remote.as_ref().unwrap();
        remote.mcp_token(McpProfile::Show)
    };
    let key = show(&h);
    let go = r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"lumap_go_cue","arguments":{}}}"#;
    h.state_mut().editor.store_cue("one", 0.0);
    h.state_mut().panels.lab.paused = true;
    settle(&mut h);
    let raw = mcp(&mut h, &key, go);
    assert!(
        raw.contains("Paused at the editor") && raw.contains("isError"),
        "{raw}"
    );
    assert!(h.state().editor.cues.current.is_none(), "the cue ran");

    click(&mut h, "Lab paused");
    click(&mut h, "Resume");
    assert!(
        h.state().editor.cues.current.is_none(),
        "the cue ran on Resume"
    );
    let raw = mcp(&mut h, &key, go);
    assert!(!raw.contains("isError"), "{raw}");
    assert!(h.state().editor.cues.current.is_some());

    click(&mut h, "Revoke key for Companion and show");
    assert_ne!(show(&h), key);
    let raw = mcp(&mut h, &key, go);
    assert!(raw.starts_with("HTTP/1.1 401"), "{raw}");
}

/// Without the note on the disk the second start let every program go on.
#[test]
fn lumap_starts_paused_when_it_was_left_paused_until_a_person_resumes() {
    let pc = own_computer();
    let mut h = harness(at(&pc));
    acts(
        &mut h,
        json!([{"do": "param", "address": "/show/master", "value": 0.5}]),
    );
    h.state_mut().editor.open_outputs.clear();
    settle(&mut h);
    click(&mut h, "Lab working");
    click(&mut h, "Pause the lab");
    // No closing: as after a crash.
    drop(h);

    let mut h = harness(at(&pc));
    assert!(h.state().panels.lab.paused);
    let refused = acts(
        &mut h,
        json!([{"do": "param", "address": "/show/master", "value": 0.5}]),
    );
    paused_answer(&refused);
    click(&mut h, "Lab paused");
    assert!(h.query_by_label_contains("when lumap closed").is_some());
    click(&mut h, "Resume");
    drop(h);
    assert!(!harness(at(&pc)).state().panels.lab.paused);
}

#[test]
fn lumap_starts_paused_when_its_settings_cannot_be_read() {
    let pc = own_computer();
    // A folder in the file's place: there, and not readable.
    std::fs::create_dir(pc.path().join(lumap_session::this_computer::FILE_NAME)).unwrap();
    let mut h = harness(at(&pc));
    assert!(h.state().panels.lab.paused);
    click(&mut h, "Lab paused");
    assert!(h.query_by_label_contains("could not read").is_some());
    click(&mut h, "Resume");
    assert!(!h.state().panels.lab.paused);
}

#[test]
fn the_pill_is_on_the_home_screen_and_says_phones_go_on() {
    let pc = own_computer();
    let mut h = harness(at(&pc));
    h.state_mut().panels.home = true;
    settle(&mut h);
    assert!(h.query_by_label("Lab paused").is_none());
    h.state_mut().panels.lab.paused = true;
    settle(&mut h);
    click(&mut h, "Lab paused");
    let says = "not paused. To stop";
    assert!(h.query_all_by_label_contains(says).next().is_some());
    click(&mut h, "Resume");
    assert!(!h.state().panels.lab.paused);
}

/// A step of lumap's own Co-Pilot, handed to the editor as its thread does.
#[test]
fn pause_reaches_the_co_pilots_steps_in_the_running_app() {
    use lumap_session::assistant::{AssistantEvent, AssistantSidecar, SidecarRequest, ToolJob};
    use lumap_session::assistant_loop::ToolCall;
    struct OneStep(Vec<ToolJob>);
    impl AssistantSidecar for OneStep {
        fn send(&mut self, _: SidecarRequest) -> Result<(), String> {
            Ok(())
        }
        fn poll(&mut self) -> Vec<AssistantEvent> {
            Vec::new()
        }
        fn is_running(&self) -> bool {
            true
        }
        fn take_tool_jobs(&mut self) -> Vec<ToolJob> {
            std::mem::take(&mut self.0)
        }
    }
    let pc = own_computer();
    let mut h = harness(at(&pc));
    let opacity = |h: &Ui| {
        let address = lumap_core::params::ParamAddress::parse("/surface/logo/opacity").unwrap();
        h.state().editor.project.get_param(&address)
    };
    let before = opacity(&h);
    for paused in [true, false] {
        let (reply, answer) = std::sync::mpsc::channel();
        let call = ToolCall {
            id: "c1".into(),
            name: lumap_session::assistant_bus::COMMAND_TOOL.into(),
            input: json!({"command": {
                "cmd": "set_param", "address": "/surface/logo/opacity", "value": 0.25
            }}),
        };
        let step = OneStep(vec![ToolJob::Execute { call, reply }]);
        h.state_mut().panels.lab.paused = paused;
        h.state_mut().live.assistant.set_sidecar(Box::new(step));
        settle(&mut h);
        assert_eq!(answer.try_recv().unwrap().is_error, paused);
        assert_eq!(opacity(&h) == before, paused);
    }
}
