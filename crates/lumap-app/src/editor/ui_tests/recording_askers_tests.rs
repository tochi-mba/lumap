//! Who may start the recording through the camera (`lumap_core::recording::Asker`), each through
//! its own real way in and read off the app's own recorder: whether it films, and whether an
//! encoder was ever started. A stop is asked the same way, of a recording a person started.

#![allow(clippy::unwrap_used)]

use super::record_show_tests::no_camera;
use super::record_tests::{show_step, until};
use super::*;
use crate::editor::assistant_loop::ToolCall;
use crate::editor::camera::fakes::listed;
use crate::editor::camera::CameraHub;
use crate::editor::playlist::PlaylistAction;
use crate::editor::record::Phase;
use crate::editor::vision::Seen;
use crate::settings::RecordPolicy;
use lumap_control::lab::Action;
use lumap_control::mcp::McpProfile;
use lumap_control::web::RemoteRole;
use lumap_core::cammap::CamKey;
use lumap_core::command::{Actor, Command, CommandEnvelope};
use lumap_core::companion::rights::CompanionAsker;
use lumap_core::midimap::{MidiEvent, MidiKey, MidiMode};
use lumap_core::params::{ParamAddress, ParamPatch, ParamValue};
use lumap_core::recording::{
    Asker, CAMERA_DOES_NOT_START, SHOW_NOT_FILMED, SHOW_NOT_FILMED_WHILE_FINISHING,
};
use lumap_core::rules::{Rule, RuleAction, RuleTrigger};
use lumap_core::spatial_menu::WallButton;
use lumap_sources::live_input::camera::{CameraInfo, FakeCamera};
use lumap_sources::record::FakeEncoders;
use lumap_sources::Frame;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream, UdpSocket};
use std::sync::Arc;
use std::time::{Duration, Instant};

type Ui = Harness<'static, LumapApp>;

const START: &str = "/record/start";
const TOGGLE: &str = "/record/toggle";
const STOP: &str = "/record/stop";

/// Runs frames until `done`, for up to ten seconds.
fn wait(h: &mut Ui, what: &str, done: impl Fn(&Ui) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !done(h) {
        assert!(Instant::now() < deadline, "{what} never came");
        std::thread::sleep(Duration::from_millis(5));
        h.run_steps(1);
    }
}

/// `ask` with a start and with a toggle: neither has the recorder do anything.
fn starts_none(h: &mut Ui, fake: &FakeEncoders, ask: &dyn Fn(&mut Ui, &str)) {
    for address in [START, TOGGLE] {
        ask(h, address);
        h.run_steps(3);
        assert!(!h.state().record.active(), "{address} started a recording");
        assert!(h.state().live.record_next.is_none(), "{address} waits");
    }
    assert!(fake.starts().is_empty(), "an encoder was started");
}

/// `ask` with a start: the recorder films. Then it is stopped by hand.
fn starts_one(h: &mut Ui, fake: &FakeEncoders, ask: &dyn Fn(&mut Ui, &str)) {
    ask(h, START);
    until(h, Phase::Recording);
    assert_eq!(fake.starts().len(), 1);
    h.key_press(Key::R);
    until(h, Phase::Off);
}

/// A person starts a recording with the key, a toggle of `ask` leaves it running when `ask` may
/// start none, and its stop ends it.
fn stops_one(h: &mut Ui, ask: &dyn Fn(&mut Ui, &str), toggles: bool) {
    h.key_press(Key::R);
    until(h, Phase::Recording);
    if !toggles {
        ask(h, TOGGLE);
        h.run_steps(3);
        assert_eq!(h.state().record.phase(), Phase::Recording);
    }
    ask(h, STOP);
    h.run_steps(2);
    assert_ne!(h.state().record.phase(), Phase::Recording, "it goes on");
    until(h, Phase::Off);
}

#[test]
fn the_key_starts_and_stops_a_recording() {
    let (mut h, fake, _dir) = show_step("camera for the key (askers)");
    let key = |h: &mut Ui, _: &str| h.key_press(Key::R);
    starts_one(&mut h, &fake, &key);
    stops_one(&mut h, &key, true);
}

#[test]
fn a_midi_button_starts_and_stops_a_recording() {
    let (mut h, fake, _dir) = show_step("camera for a MIDI button (askers)");
    let press = |h: &mut Ui, address: &str| {
        let key = MidiKey::Note {
            channel: 0,
            note: 36,
        };
        let editor = &mut h.state_mut().editor;
        editor.project.midi.mappings.clear();
        editor.project.midi.learn(key, address, MidiMode::Button);
        editor.handle_midi_event(MidiEvent { key, value: 127 }, 0.0);
    };
    starts_one(&mut h, &fake, &press);
    stops_one(&mut h, &press, true);
}

/// The Co-Pilot's step, as it runs once a person said yes on its card.
#[test]
fn an_approved_step_of_the_co_pilot_starts_and_stops_a_recording() {
    let (mut h, fake, _dir) = show_step("camera for the Co-Pilot (askers)");
    let step = |h: &mut Ui, address: &str| {
        let app = h.state_mut();
        let call = ToolCall {
            id: "film".into(),
            name: "lumap_command".into(),
            input: json!({ "command": { "cmd": "set_param", "address": address, "value": true } }),
        };
        let settings = app.settings.assistant.clone();
        let done = app
            .live
            .assistant
            .execute_tool(&mut app.editor, &settings, &call, 0.0);
        assert!(!done.is_error, "{}", done.content);
    };
    starts_one(&mut h, &fake, &step);
    stops_one(&mut h, &step, true);
}

fn lab(h: &mut Ui, action: &Action) {
    let ctx = h.ctx.clone();
    let done = crate::editor::lab::act::run(h.state_mut(), &ctx, action, Instant::now());
    assert_eq!(done["ok"], true, "{done}");
}

#[test]
fn the_labs_recording_action_starts_and_stops_a_recording() {
    let (mut h, fake, _dir) = show_step("camera for the lab (askers)");
    let action = |h: &mut Ui, address: &str| {
        let on = address != STOP;
        lab(h, &Action::Recording { on, name: None });
    };
    starts_one(&mut h, &fake, &action);
    stops_one(&mut h, &action, true);
}

/// The remote running, with its list of phones in `dir`.
fn remote(h: &mut Ui, dir: &std::path::Path) {
    let editor = &mut h.state_mut().editor;
    editor.use_phone_store_dir(dir);
    editor.start_ephemeral_remote();
}

/// `POST path` with `key`, while the app goes on drawing: the status and the answer.
fn post(h: &mut Ui, path: &str, key: &str, body: &Value) -> (u16, Value) {
    let port = h.state().editor.remote.as_ref().unwrap().addr().port();
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let body = body.to_string();
    let request = format!(
        "POST {path} HTTP/1.1\r\nHost: {addr}\r\nAuthorization: Bearer {key}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let call = std::thread::spawn(move || {
        let mut s = TcpStream::connect(addr).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        s.write_all(request.as_bytes()).unwrap();
        let mut answer = String::new();
        s.read_to_string(&mut answer).unwrap();
        answer
    });
    wait(h, "an answer", |_| call.is_finished());
    let answer = call.join().unwrap();
    let status = answer.split_whitespace().nth(1).unwrap().parse().unwrap();
    let said = answer.split_once("\r\n\r\n").unwrap().1;
    (
        status,
        serde_json::from_str(said.trim()).unwrap_or_default(),
    )
}

/// The page's Record button: `/api/param` with `key`.
fn sets(h: &mut Ui, key: &str, address: &str) -> u16 {
    let press = json!({ "address": address, "value": true });
    post(h, "/api/param", key, &press).0
}

#[test]
fn a_phone_that_joined_starts_and_stops_a_recording() {
    let (mut h, fake, dir) = show_step("camera for a joined phone (askers)");
    remote(&mut h, dir.path());
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let editor = &mut h.state_mut().editor;
    let pin = editor.issue_role_pin(RemoteRole::Show).pin;
    let (_, key, _) = editor
        .phone_store()
        .redeem_pin(&pin, Some("Stage phone"), now, false)
        .unwrap();
    let press = |h: &mut Ui, address: &str| assert_eq!(sets(h, &key, address), 200);
    starts_one(&mut h, &fake, &press);
    stops_one(&mut h, &press, true);
}

#[test]
fn a_links_token_starts_no_recording_and_stops_one() {
    let (mut h, fake, dir) = show_step("camera for a link (askers)");
    remote(&mut h, dir.path());
    let key = {
        let remote = h.state().editor.remote.as_ref().unwrap();
        remote.role_token(RemoteRole::Full)
    };
    let press = |h: &mut Ui, address: &str| {
        let status = if address == STOP { 200 } else { 403 };
        assert_eq!(sets(h, &key, address), status, "{address}");
    };
    starts_none(&mut h, &fake, &press);
    stops_one(&mut h, &press, false);
}

#[test]
fn an_outside_ai_starts_no_recording_and_stops_one() {
    let (mut h, fake, dir) = show_step("camera for an outside AI (askers)");
    remote(&mut h, dir.path());
    let key = {
        let remote = h.state().editor.remote.as_ref().unwrap();
        remote.mcp_token(McpProfile::Show)
    };
    let call = |h: &mut Ui, address: &str| {
        let ask = json!({
            "jsonrpc": "2.0", "id": 1, "method": "tools/call",
            "params": {
                "name": "lumap_set_param",
                "arguments": { "address": address, "value": true },
            },
        });
        let (status, answer) = post(h, "/api/companion/mcp?profile=show", &key, &ask);
        assert_eq!(status, 200, "{answer}");
        let refused = answer["result"]["isError"] == true;
        assert_eq!(refused, address != STOP, "{address}: {answer}");
    };
    starts_none(&mut h, &fake, &call);
    stops_one(&mut h, &call, false);
}

/// A button on the wall, pressed by a link.
#[test]
fn a_button_on_the_wall_starts_no_recording_and_stops_one() {
    let (mut h, fake, dir) = show_step("camera for a wall button (askers)");
    remote(&mut h, dir.path());
    let key = {
        let remote = h.state().editor.remote.as_ref().unwrap();
        remote.role_token(RemoteRole::Room)
    };
    let press = |h: &mut Ui, address: &str| {
        let id = h.state_mut().editor.add_wall_button(WallButton {
            id: "film".into(),
            label: "Film".into(),
            action: RuleAction::Param {
                address: address.into(),
                value: ParamValue::Bool(true),
            },
            ..WallButton::default()
        });
        let press = json!({ "kind": "wall_button", "id": id, "action": "press" });
        assert_eq!(post(h, "/api/wall/item/action", &key, &press).0, 200);
    };
    starts_none(&mut h, &fake, &press);
    stops_one(&mut h, &press, false);
}

/// `text` as OSC writes it: ended by a zero and filled up to four bytes.
fn osc_text(text: &str) -> Vec<u8> {
    let mut out = text.as_bytes().to_vec();
    out.resize(text.len() / 4 * 4 + 4, 0);
    out
}

/// An OSC message for `address` with no value, which counts as pressed.
fn osc_message(address: &str) -> Vec<u8> {
    [osc_text(address), osc_text(",")].concat()
}

#[test]
fn osc_starts_no_recording_and_stops_one() {
    let (mut h, fake, _dir) = show_step("camera for OSC (askers)");
    let port = h.state_mut().editor.start_ephemeral_osc();
    let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
    let send = |h: &mut Ui, address: &str| {
        h.state_mut().editor.project.blackout = false;
        // The Blackout sent after it says that it has been read.
        for address in [address, "/show/blackout"] {
            socket
                .send_to(&osc_message(address), ("127.0.0.1", port))
                .unwrap();
        }
        wait(h, "the message", |h| h.state().editor.project.blackout);
    };
    starts_none(&mut h, &fake, &send);
    stops_one(&mut h, &send, false);
}

/// A rule set off by a notification that came in over OSC.
#[test]
fn a_rule_starts_no_recording_and_stops_one() {
    let (mut h, fake, _dir) = show_step("camera for a rule (askers)");
    let port = h.state_mut().editor.start_ephemeral_osc();
    let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
    let ring = |h: &mut Ui, address: &str| {
        // Its own name each time: when it last fired is kept by name.
        let id = format!("film{}", address.replace('/', "-"));
        let id = format!("{id}-{}", h.state().editor.sources.time());
        h.state_mut().editor.project.rules = vec![Rule {
            id: id.clone(),
            name: "Film the door".into(),
            enabled: true,
            trigger: RuleTrigger::Notification { topic: "*".into() },
            conditions: Vec::new(),
            run_during_show: true,
            actions: vec![RuleAction::Param {
                address: address.into(),
                value: ParamValue::Bool(true),
            }],
            cooldown_seconds: 0.0,
        }];
        let packet = [osc_text("/notify/doorbell"), osc_text(",s"), osc_text(&id)].concat();
        socket.send_to(&packet, ("127.0.0.1", port)).unwrap();
        wait(h, "the rule", |h| {
            h.state().editor.rules.engine.last_fired(&id).is_some()
        });
    };
    starts_none(&mut h, &fake, &ring);
    stops_one(&mut h, &ring, false);
}

/// Somebody steps into a zone that Camera learn tied to the recording.
#[test]
fn camera_learn_starts_no_recording_and_stops_one() {
    let (mut h, fake, _dir) = show_step("camera for Camera learn (askers)");
    let step_in = |h: &mut Ui, address: &str| {
        let zone = || "door".to_string();
        let app = h.state_mut();
        let map = &mut app.editor.project.camera.map;
        map.mappings.clear();
        map.learn(CamKey::Zone { zone: zone() }, address, MidiMode::Button);
        let tie = map.clone();
        for value in [0.0, 0.9] {
            app.camera_events(&Seen {
                zones: vec![(zone(), value)],
                ..Seen::default()
            });
        }
        let refused = app.editor.status == CAMERA_DOES_NOT_START;
        assert_eq!(refused, address != STOP, "{address}: {}", app.editor.status);
        assert_eq!(app.editor.project.camera.map, tie, "the tie is kept");
        // The person steps out again.
        app.camera_events(&Seen {
            zones: vec![(zone(), 0.0)],
            ..Seen::default()
        });
    };
    starts_none(&mut h, &fake, &step_in);
    stops_one(&mut h, &step_in, false);
}

/// The companion's own rights keep it from the recorder altogether, a stop included.
#[test]
fn the_companion_starts_no_recording() {
    let (mut h, fake, _dir) = show_step("camera for the companion (askers)");
    let ask = |h: &mut Ui, address: &str| {
        let set = Command::SetParam {
            address: address.into(),
            value: ParamValue::Bool(true),
        };
        let env = CommandEnvelope::new(Actor::Companion(CompanionAsker::Owner), set);
        assert!(h.state_mut().editor.dispatch(env, 1.0).is_err());
    };
    starts_none(&mut h, &fake, &ask);
}

/// A way in that says nothing of who asks, as a new one would before it is told to.
#[test]
fn a_way_in_that_does_not_say_who_asks_starts_no_recording_and_stops_one() {
    let (mut h, fake, _dir) = show_step("camera for nobody (askers)");
    let send = |h: &mut Ui, address: &str| {
        let patch = ParamPatch {
            address: ParamAddress::parse(address).unwrap(),
            value: ParamValue::Bool(true),
        };
        let did = h.state_mut().editor.handle_control(&patch, 0.0);
        assert_eq!(did, address == STOP, "{address}");
    };
    starts_none(&mut h, &fake, &send);
    stops_one(&mut h, &send, false);
}

#[test]
fn a_ticked_show_of_a_setlist_a_person_plays_is_filmed() {
    let _settings = settings_guard();
    let (mut h, fake, dir) = show_step("camera for a setlist (askers)");
    let path = dir.path().join("ticked.lumap.toml");
    demo_project().save(&path).unwrap();
    let mut entry = lumap_core::playlist::PlaylistEntry::new(path.display().to_string());
    entry.record = true;
    h.state_mut().panels.playlist.playlist.add_entry(entry);
    h.state_mut()
        .run_playlist_action(PlaylistAction::PlayFrom(0), Instant::now());
    let said = h.state().editor.status.clone();
    // Nothing is filmed before the first picture.
    assert!(said.contains("Waiting for the camera"), "{said}");
    assert!(!said.contains("being recorded"), "{said}");
    until(&mut h, Phase::Recording);
    assert_eq!(fake.starts().len(), 1);
    h.state_mut()
        .run_playlist_action(PlaylistAction::Stop, Instant::now());
    until(&mut h, Phase::Off);
}

/// *Every live show*, with the show taken live by F10 and by F10 again.
#[test]
fn every_live_show_films_one_a_person_took_live() {
    let _settings = settings_guard();
    let (mut h, fake, _dir) = show_step("camera for a show by hand (askers)");
    h.state_mut().settings.record_policy = RecordPolicy::EveryLiveShow;
    for _ in 0..2 {
        h.key_press(Key::F10);
        settle(&mut h);
    }
    assert!(h.state().editor.show_mode);
    until(&mut h, Phase::Recording);
    assert_eq!(fake.starts().len(), 1);
    h.state_mut().editor.exit_show_mode();
    until(&mut h, Phase::Off);
}

/// The notice that stays until it is closed says that the show is not filmed.
fn notice_says_not_filmed(h: &Ui) -> bool {
    let notice = h.state().panels.error.as_deref();
    notice.is_some_and(|said| {
        said.contains(SHOW_NOT_FILMED) || said.contains(SHOW_NOT_FILMED_WHILE_FINISHING)
    })
}

/// The lab ends a person's show and takes one live before a frame has seen the end of it.
#[test]
fn the_film_of_a_persons_show_ends_when_a_program_takes_the_next_live_in_the_same_frame() {
    let _settings = settings_guard();
    let (mut h, fake, _dir) = show_step("camera for a show in one frame (askers)");
    h.state_mut().settings.record_policy = RecordPolicy::EveryLiveShow;
    h.state_mut().editor.enter_show_mode_by(Asker::Hand);
    until(&mut h, Phase::Recording);
    lab(&mut h, &Action::LeaveLive);
    lab(&mut h, &Action::GoLive);
    h.run_steps(1);
    assert!(h.state().editor.show_mode);
    assert_ne!(h.state().record.phase(), Phase::Recording, "it goes on");
    assert!(notice_says_not_filmed(&h));
    until(&mut h, Phase::Off);
    h.run_steps(3);
    assert!(!h.state().record.active());
    assert_eq!(fake.starts().len(), 1);
}

/// What takes a show live without a person.
fn live_without_a_person(h: &mut Ui, how: &str) {
    match how {
        "the lab" => lab(h, &Action::GoLive),
        "the start of the computer" => h.state_mut().editor.start_up(),
        "a crash" => lumap_session::resume::Resumed {
            show: true,
            ..Default::default()
        }
        .go_live(&mut h.state_mut().editor),
        _ => unreachable!("{how}"),
    }
}

#[test]
fn every_live_show_does_not_film_one_that_nobody_took_live_and_says_so_once() {
    let _settings = settings_guard();
    for how in ["the lab", "the start of the computer", "a crash"] {
        let (mut h, fake, _dir) = show_step(&format!("camera for {how} (askers)"));
        h.state_mut().settings.record_policy = RecordPolicy::EveryLiveShow;
        live_without_a_person(&mut h, how);
        h.run_steps(1);
        assert!(h.state().editor.show_mode, "{how}: the show is live");
        let said = h.state().editor.status.clone();
        assert!(said.ends_with(SHOW_NOT_FILMED), "{how}: {said}");
        // Once: nothing puts it back over what is said next.
        h.state_mut().editor.status = "something else".into();
        h.run_steps(5);
        assert!(!h.state().editor.status.contains(SHOW_NOT_FILMED), "{how}");
        // The notice stays, whatever wrote over the status line.
        assert!(notice_says_not_filmed(&h), "{how}");
        assert!(!h.state().record.active(), "{how}");
        assert!(h.state().live.record_next.is_none(), "{how}");
        assert!(fake.starts().is_empty(), "{how}");
        // R films it.
        h.key_press(Key::R);
        until(&mut h, Phase::Recording);
        assert!(!notice_says_not_filmed(&h), "{how}: it is filmed now");
        // A person takes the next one live: that one films by itself again.
        h.state_mut().editor.exit_show_mode();
        h.run_steps(1);
        h.state_mut().record_ends_with_its_show();
        until(&mut h, Phase::Off);
        h.state_mut().editor.enter_show_mode_by(Asker::Hand);
        until(&mut h, Phase::Recording);
        h.state_mut().editor.exit_show_mode();
        until(&mut h, Phase::Off);
    }
}

/// Whether anything on the screen says that the show is not filmed.
fn says_not_filmed(h: &Ui) -> bool {
    notice_says_not_filmed(h) || h.state().editor.status.contains("not being filmed")
}

/// Stops the recording, and waits for its file.
fn end_film(h: &mut Ui) {
    let stop = Action::Recording {
        on: false,
        name: None,
    };
    lab(h, &stop);
    h.run_steps(1);
    until(h, Phase::Off);
}

/// Somebody films with the key, and then the lab takes the show live.
#[test]
fn a_show_a_program_takes_live_while_a_film_runs_is_not_said_to_be_unfilmed() {
    let _settings = settings_guard();
    let (mut h, fake, _dir) = show_step("camera for a film before the show (askers)");
    h.state_mut().settings.record_policy = RecordPolicy::EveryLiveShow;
    h.key_press(Key::R);
    until(&mut h, Phase::Recording);
    let film = h.state().panels.record.file.clone();
    assert!(film.is_some());

    lab(&mut h, &Action::GoLive);
    h.run_steps(1);
    assert!(h.state().editor.show_mode);
    assert!(!says_not_filmed(&h), "{}", h.state().editor.status);
    // Nobody presses anything: the same film goes on, and the pill says so.
    for _ in 0..20 {
        std::thread::sleep(Duration::from_millis(10));
        h.run_steps(1);
    }
    assert!(!says_not_filmed(&h));
    assert_eq!(h.state().record.phase(), Phase::Recording);
    assert_eq!(h.state().panels.record.file, film);
    assert!(h.query_all_by_label_contains("REC 0:").count() >= 1);
    assert_eq!(fake.starts().len(), 1);
    end_film(&mut h);
}

/// The same with a camera that has sent no picture yet, as a phone that sleeps.
#[test]
fn a_show_a_program_takes_live_while_a_film_waits_for_its_camera_is_not_said_to_be_unfilmed() {
    let _settings = settings_guard();
    let (mut h, fake, _dir) = show_step("camera nobody uses (askers)");
    let name = "camera that sleeps (askers)";
    let camera = Arc::new(FakeCamera::stepped(
        vec![CameraInfo::new(name, name)],
        Arc::new(|_| Frame::solid(64, 36, [90, 90, 90, 255])),
    ));
    h.state_mut().camera = listed(CameraHub::new(Arc::clone(&camera) as Arc<_>));
    h.state_mut().settings.record_policy = RecordPolicy::EveryLiveShow;
    h.run_steps(3);
    h.key_press(Key::R);
    until(&mut h, Phase::Waiting);

    lab(&mut h, &Action::GoLive);
    h.run_steps(5);
    assert!(h.state().editor.show_mode);
    assert_eq!(h.state().record.phase(), Phase::Waiting);
    assert!(!says_not_filmed(&h), "{}", h.state().editor.status);
    // The phone wakes: the film that waited begins.
    wait(&mut h, "the film", |h| {
        camera.advance();
        h.state().record.phase() == Phase::Recording
    });
    assert!(!says_not_filmed(&h));
    assert_eq!(fake.starts().len(), 1);
    end_film(&mut h);
}

/// The notice goes with any film that starts, not only with one that the key started.
#[test]
fn the_notice_goes_when_the_lab_or_a_setlist_starts_a_film() {
    let _settings = settings_guard();
    for how in ["the lab", "a setlist"] {
        let (mut h, _fake, dir) = show_step(&format!("camera for a film by {how} (askers)"));
        h.state_mut().settings.record_policy = RecordPolicy::EveryLiveShow;
        lab(&mut h, &Action::GoLive);
        h.run_steps(1);
        assert!(notice_says_not_filmed(&h), "{how}");
        if how == "the lab" {
            let start = Action::Recording {
                on: true,
                name: None,
            };
            lab(&mut h, &start);
        } else {
            let path = dir.path().join("ticked.lumap.toml");
            demo_project().save(&path).unwrap();
            let mut entry = lumap_core::playlist::PlaylistEntry::new(path.display().to_string());
            entry.record = true;
            h.state_mut().panels.playlist.playlist.add_entry(entry);
            h.state_mut()
                .run_playlist_action(PlaylistAction::PlayFrom(0), Instant::now());
        }
        wait(&mut h, "the film", |h| h.state().record.active());
        assert!(!notice_says_not_filmed(&h), "{how}");
        end_film(&mut h);
    }
}

/// The film before is still being finished when the lab takes the show live: `R` starts nothing
/// yet, and the notice does not say that it does.
#[test]
fn a_show_a_program_takes_live_while_a_film_is_finished_says_when_r_films_it() {
    let _settings = settings_guard();
    let (mut h, fake, _dir) = show_step("camera for a film being finished (askers)");
    h.state_mut().settings.record_policy = RecordPolicy::EveryLiveShow;
    h.key_press(Key::R);
    until(&mut h, Phase::Recording);
    // Its disk is slow, so that it is being finished for as long as the test needs.
    fake.stall(true);
    h.key_press(Key::R);
    until(&mut h, Phase::Finishing);

    lab(&mut h, &Action::GoLive);
    h.run_steps(1);
    let notice = h.state().panels.error.clone().unwrap_or_default();
    assert!(notice.contains(SHOW_NOT_FILMED_WHILE_FINISHING), "{notice}");
    assert!(!notice.contains(SHOW_NOT_FILMED), "{notice}");
    // As it says: pressed now, once and again, R starts nothing and keeps nothing waiting.
    for _ in 0..2 {
        h.key_press(Key::R);
        h.run_steps(2);
        assert_eq!(h.state().record.phase(), Phase::Finishing);
        assert!(h.state().live.record_next.is_none());
    }
    // Once the film is finished, it films the show, and the notice goes.
    fake.stall(false);
    until(&mut h, Phase::Off);
    assert!(notice_says_not_filmed(&h));
    h.key_press(Key::R);
    until(&mut h, Phase::Recording);
    assert!(!notice_says_not_filmed(&h));
    assert_eq!(fake.starts().len(), 2);
    end_film(&mut h);
}

/// A person's show waits for a camera, and the lab puts one of its own in its place within one
/// frame: the first was not recorded, and the one that is live is not filmed.
#[test]
fn a_waiting_film_dropped_for_a_programs_show_says_that_this_show_is_not_filmed() {
    let _settings = settings_guard();
    let (mut h, fake, _dir) = show_step("camera unplugged for good (askers)");
    h.state_mut().camera = no_camera();
    h.state_mut().settings.record_policy = RecordPolicy::EveryLiveShow;
    h.state_mut().editor.enter_show_mode_by(Asker::Hand);
    h.run_steps(3);
    assert!(h.state().panels.record.waits());
    lab(&mut h, &Action::LeaveLive);
    lab(&mut h, &Action::GoLive);
    h.run_steps(1);
    assert!(h.state().editor.show_mode);
    assert!(h.state().live.record_next.is_none());
    let said = h.state().editor.status.clone();
    assert!(said.contains("there was no camera"), "{said}");
    assert!(said.ends_with(SHOW_NOT_FILMED), "{said}");
    assert!(notice_says_not_filmed(&h));
    assert!(fake.starts().is_empty());
}

/// `--show`, as a scheduled job may start lumap.
#[test]
fn a_show_started_live_from_the_command_line_was_taken_live_by_nobody() {
    let _settings = settings_guard();
    let launch = Launch {
        project: None,
        new_show: false,
        open_show: false,
        check_updates: false,
        osc_port: Some(0),
        show: true,
        restart_on_stall: None,
        remote_port: None,
        lab: None,
        resumed: None,
        start_up: false,
    };
    let editor = Editor::new(demo_project(), None);
    let app = LumapApp::new(editor, &launch, monitors(), wgpu::TextureFormat::Rgba8Unorm);
    assert!(app.editor.show_mode);
    assert_eq!(
        app.editor.live_show_asker(),
        Asker::LiveShow { by_a_person: false }
    );
}

#[test]
fn a_tie_that_asks_for_a_recording_says_on_its_row_that_it_will_not_start_one() {
    use crate::editor::panels::steps::watch::WILL_NOT_RECORD;
    for (address, says) in [(START, true), (TOGGLE, true), (STOP, false)] {
        let mut h = harness(Editor::new(demo_project(), None));
        let zone = CamKey::Zone {
            zone: "door".into(),
        };
        let map = &mut h.state_mut().editor.project.camera.map;
        map.learn(zone, address, MidiMode::Button);
        workspace(&mut h, "Perform");
        click(&mut h, "Control");
        let said = h.query_all_by_label(WILL_NOT_RECORD).count();
        assert_eq!(said > 0, says, "{address}");
    }
}
