//! Every door a program has to the recording, each through its real way in: a rule set off by an
//! OSC notification, an MCP call, a phone link's token and a button on the wall. None starts a recording, each is told
//! why, and each may stop one. A phone that joined is a person's, and may start one.

#![allow(clippy::unwrap_used)]

use super::super::Editor;
use crate::record::Ask;
use lumap_control::mcp::McpProfile;
use lumap_control::web::RemoteRole;
use lumap_core::params::ParamValue;
use lumap_core::project::demo_project;
use lumap_core::recording::{Asker, BUTTON_DOES_NOT_START, CAMERA_DOES_NOT_START};
use lumap_core::rules::{Rule, RuleAction, RuleTrigger};
use lumap_core::spatial_menu::WallButton;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream, UdpSocket};
use std::time::{Duration, Instant};

/// Everything that would start a recording.
fn starts() -> [(&'static str, ParamValue); 3] {
    [
        ("/record/start", ParamValue::Number(1.0)),
        ("/record/toggle", ParamValue::Bool(true)),
        ("/record/active", ParamValue::Bool(true)),
    ]
}

/// Everything that stops one.
fn stops() -> [(&'static str, ParamValue); 2] {
    [
        ("/record/stop", ParamValue::Number(1.0)),
        ("/record/active", ParamValue::Bool(false)),
    ]
}

/// An editor whose only rule sets `address` and then dims the show, after a real OSC
/// `/notify/doorbell` came in through the socket.
fn after_the_doorbell(address: &str, value: &ParamValue) -> (Editor, Rule) {
    let mut e = Editor::new(demo_project(), None);
    let rule = Rule {
        id: "door-film".into(),
        name: "Film the door".into(),
        enabled: true,
        trigger: RuleTrigger::Notification { topic: "*".into() },
        conditions: Vec::new(),
        run_during_show: true,
        actions: vec![
            RuleAction::Param {
                address: address.into(),
                value: value.clone(),
            },
            RuleAction::Param {
                address: "/show/master".into(),
                value: ParamValue::Number(0.5),
            },
        ],
        cooldown_seconds: 0.0,
    };
    e.project.rules = vec![rule.clone()];
    let port = e.start_ephemeral_osc();
    // `/notify/doorbell` with the text "Ding".
    let packet = b"/notify/doorbell\0\0\0\0,s\0\0Ding\0\0\0\0";
    let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
    socket.send_to(packet, ("127.0.0.1", port)).unwrap();
    let end = Instant::now() + Duration::from_secs(5);
    while e.rules.engine.last_fired("door-film").is_none() {
        assert!(Instant::now() < end, "the notification set off no rule");
        e.poll_osc();
        std::thread::sleep(Duration::from_millis(5));
    }
    (e, rule)
}

#[test]
fn a_rule_set_off_over_osc_starts_no_recording_and_says_so() {
    for (address, value) in starts() {
        let (e, rule) = after_the_doorbell(address, &value);
        assert_eq!(e.recording_asked(), None, "{address}");
        let trace = e.rules.engine.trace("door-film").unwrap();
        let line = trace.line(trace.at);
        assert!(
            line.contains("a recording starts only from a person"),
            "{address}: {line}"
        );
        assert_eq!(e.project.rules, [rule], "the rule is kept as it was");
        assert!(
            (e.project.master - 0.5).abs() < 1e-9,
            "{address}: the rest of the rule still runs"
        );
    }
}

#[test]
fn a_rule_set_off_over_osc_may_stop_a_recording() {
    for (address, value) in stops() {
        let (e, _) = after_the_doorbell(address, &value);
        assert_eq!(e.recording_asked(), Some(Ask::Stop), "{address}");
    }
}

/// An editor with its phone remote running. The folder holds its list of phones, never this
/// machine's.
fn remote() -> (Editor, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let mut e = Editor::new(demo_project(), None);
    e.use_phone_store_dir(dir.path());
    e.start_ephemeral_remote();
    (e, dir)
}

/// `POST path` with `who` as its proof, while the editor goes on looking at what comes in (an
/// MCP call waits for it): the status and the answer.
fn post(e: &mut Editor, path: &str, who: &str, body: &Value) -> (u16, Value) {
    let port = e.remote.as_ref().unwrap().addr().port();
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let body = body.to_string();
    let request = format!(
        "POST {path} HTTP/1.1\r\nHost: {addr}\r\n{who}Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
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
    while !call.is_finished() {
        e.poll_remote(1.0);
        std::thread::sleep(Duration::from_millis(5));
    }
    let answer = call.join().unwrap();
    e.poll_remote(1.0);
    let status = answer.split_whitespace().nth(1).unwrap().parse().unwrap();
    let said = answer.split_once("\r\n\r\n").unwrap().1;
    (
        status,
        serde_json::from_str(said.trim()).unwrap_or_default(),
    )
}

/// The MCP call that sets `address`, with the key of `profile`: its result.
fn mcp_sets(e: &mut Editor, profile: McpProfile, address: &str, value: &ParamValue) -> Value {
    let key = e.remote.as_ref().unwrap().mcp_token(profile);
    let name = match profile {
        McpProfile::Studio => "studio",
        _ => "show",
    };
    let (status, answer) = post(
        e,
        &format!("/api/companion/mcp?profile={name}"),
        &format!("Authorization: Bearer {key}\r\n"),
        &json!({
            "jsonrpc": "2.0", "id": 1, "method": "tools/call",
            "params": {
                "name": "lumap_set_param",
                "arguments": { "address": address, "value": value },
            },
        }),
    );
    assert_eq!(status, 200, "{answer}");
    answer["result"].clone()
}

#[test]
fn an_mcp_key_starts_no_recording_and_is_told_why_and_may_stop_one() {
    for profile in [McpProfile::Show, McpProfile::Studio] {
        let (mut e, _dir) = remote();
        for (address, value) in starts() {
            let result = mcp_sets(&mut e, profile, address, &value);
            assert_eq!(e.recording_asked(), None, "{address}");
            assert_eq!(result["isError"], true, "{address}: {result}");
            let why = result["content"][0]["text"].as_str().unwrap();
            assert!(why.contains("only a person can start a recording"), "{why}");
            assert!(why.contains("/record/stop"), "{why}");
        }
        for (address, value) in stops() {
            e.take_recording_ask();
            let result = mcp_sets(&mut e, profile, address, &value);
            assert_ne!(result["isError"], true, "{address}: {result}");
            assert_eq!(e.recording_asked(), Some(Ask::Stop), "{address}");
        }
    }
}

fn setting(address: &str, value: &ParamValue) -> Value {
    json!({ "address": address, "value": value })
}

#[test]
fn a_links_token_starts_no_recording_and_may_stop_one() {
    for role in [RemoteRole::Show, RemoteRole::Full] {
        let (mut e, _dir) = remote();
        let token = e.remote.as_ref().unwrap().role_token(role);
        // However it is shown, a link's token names no phone.
        for who in [
            format!("Authorization: Bearer {token}\r\n"),
            format!("X-Lumap-Token: {token}\r\n"),
            format!("Cookie: lumap_session={token}\r\n"),
        ] {
            for (address, value) in starts() {
                e.take_recording_ask();
                let (status, said) = post(&mut e, "/api/param", &who, &setting(address, &value));
                assert_eq!(e.recording_asked(), None, "{address}");
                assert_eq!(status, 403, "{address}: {said}");
                // The page shows the reason by this, whatever the words are.
                assert_eq!(said["code"], "recording_needs_a_person");
                let why = said["error"].as_str().unwrap();
                assert!(why.contains("Only a person can start a recording"), "{why}");
            }
            for (address, value) in stops() {
                e.take_recording_ask();
                let (status, said) = post(&mut e, "/api/param", &who, &setting(address, &value));
                assert_eq!(status, 200, "{address}: {said}");
                assert_eq!(e.recording_asked(), Some(Ask::Stop), "{address}");
            }
        }
    }
}

#[test]
fn a_phone_that_joined_keeps_its_record_button() {
    for role in [RemoteRole::Show, RemoteRole::Full] {
        let (mut e, _dir) = remote();
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        let pin = e.issue_role_pin(role).pin;
        let (_, key, _) = e
            .phone_store()
            .redeem_pin(&pin, Some("Stage phone"), now, false)
            .unwrap();
        let who = format!("Authorization: Bearer {key}\r\n");
        for (on, ask) in [(true, Ask::Start), (false, Ask::Stop)] {
            e.take_recording_ask();
            let press = setting("/record/active", &ParamValue::Bool(on));
            let (status, said) = post(&mut e, "/api/param", &who, &press);
            assert_eq!(status, 200, "{said}");
            assert_eq!(e.recording_asked(), Some(ask));
        }
    }
}

/// Puts a button on the wall that sets `address`, as a show file may hold one: its id.
fn wall_button(e: &mut Editor, address: &str, value: &ParamValue) -> String {
    e.add_wall_button(WallButton {
        id: "film".into(),
        label: "Film".into(),
        action: RuleAction::Param {
            address: address.into(),
            value: value.clone(),
        },
        ..WallButton::default()
    })
}

#[test]
fn a_wall_button_pressed_by_a_plain_link_starts_no_recording_and_may_stop_one() {
    for role in [RemoteRole::Room, RemoteRole::Full] {
        let (mut e, _dir) = remote();
        let token = e.remote.as_ref().unwrap().role_token(role);
        let who = format!("Authorization: Bearer {token}\r\n");
        let asks = starts().map(|s| (s, None)).into_iter();
        for ((address, value), ask) in asks.chain(stops().map(|s| (s, Some(Ask::Stop)))) {
            e.take_recording_ask();
            e.status.clear();
            let id = wall_button(&mut e, address, &value);
            let press = json!({ "kind": "wall_button", "id": id, "action": "press" });
            let (status, said) = post(&mut e, "/api/wall/item/action", &who, &press);
            assert_eq!(status, 200, "the press itself is allowed: {said}");
            assert_eq!(e.recording_asked(), ask, "{address}");
            assert_eq!(
                e.status == BUTTON_DOES_NOT_START,
                ask.is_none(),
                "{address}"
            );
        }
    }
}

/// A hand sign on the wall menu, a shortcut's address and **Test** all press it this way.
#[test]
fn a_wall_button_pressed_on_the_wall_starts_no_recording_and_says_so() {
    let mut e = Editor::new(demo_project(), None);
    for (address, value) in starts() {
        let id = wall_button(&mut e, address, &value);
        assert!(e.trigger_wall_button(&id, 1.0), "{address}: it was found");
        assert_eq!(e.recording_asked(), None, "{address}");
        assert_eq!(e.status, BUTTON_DOES_NOT_START, "{address}");
    }
}

/// A shortcut's address that presses such a button did not run it, and the reason stays on the
/// status line.
#[test]
fn a_shortcut_to_a_wall_button_starts_no_recording_and_is_not_said_to_have_run() {
    use crate::state::shortcuts::ShortcutReject;
    use lumap_core::shortcuts::ShortcutTarget;
    for (address, ask) in [("/record/start", None), ("/record/stop", Some(Ask::Stop))] {
        let mut e = Editor::new(demo_project(), None);
        let id = wall_button(&mut e, address, &ParamValue::Bool(true));
        let target = ShortcutTarget::TriggerWallButton(id);
        let sc = e.create_room_shortcut("Film", &target, None).unwrap();
        let ran = e.trigger_room_shortcut(&sc.id, &sc.secret_token, 10_000);
        assert_eq!(e.recording_asked(), ask, "{address}");
        if ask.is_some() {
            assert!(ran.is_ok(), "{address}: {ran:?}");
        } else {
            assert_eq!(ran, Err(ShortcutReject::TargetFailed), "{address}");
            assert_eq!(e.status, BUTTON_DOES_NOT_START, "{address}");
        }
    }
}

/// **Test** on a zone does what somebody in the zone does, and says what it did not do.
#[test]
fn a_zones_test_starts_no_recording_and_says_so_and_may_stop_one() {
    use lumap_core::cammap::CamKey;
    use lumap_core::midimap::MidiMode;
    for (address, ask) in [
        ("/record/start", None),
        ("/record/toggle", None),
        ("/record/stop", Some(Ask::Stop)),
    ] {
        let mut e = Editor::new(demo_project(), None);
        let zone = CamKey::Zone {
            zone: "door".into(),
        };
        e.project.camera.map.learn(zone, address, MidiMode::Button);
        let tied = e.project.camera.map.clone();
        e.test_fire_zone("door", 1.0);
        assert_eq!(e.recording_asked(), ask, "{address}");
        let says = e.status.ends_with(CAMERA_DOES_NOT_START);
        assert_eq!(says, ask.is_none(), "{address}: {}", e.status);
        assert_eq!(e.project.camera.map, tied, "{address}: kept as it was");
    }
}

/// Who took a show live stays so until it is over, and goes with it to the next show of a
/// setlist.
#[test]
fn a_live_show_knows_whether_a_person_took_it_live() {
    let film = |by_a_person| Asker::LiveShow { by_a_person };
    for (who, person) in [
        (Asker::Hand, true),
        (Asker::JoinedPhone, true),
        (Asker::Midi, true),
        (Asker::Lab, false),
        (Asker::StartUp, false),
        (Asker::Companion, false),
        (Asker::Mcp, false),
        (Asker::Unsaid, false),
    ] {
        let mut e = Editor::new(demo_project(), None);
        assert_eq!(e.live_show_asker(), film(false), "it is not live");
        e.enter_show_mode_by(who);
        assert_eq!(e.live_show_asker(), film(person), "{who:?}");
        // Live already: a second Go live changes nobody.
        let other = if person { Asker::Lab } else { Asker::Hand };
        e.enter_show_mode_by(other);
        assert_eq!(e.live_show_asker(), film(person), "{who:?}");
        let mut next = Editor::new(demo_project(), None);
        next.goes_on_live_from(&e);
        assert!(next.show_mode);
        assert_eq!(next.live_show_asker(), film(person), "{who:?}");
        e.exit_show_mode();
        assert_eq!(e.live_show_asker(), film(false), "{who:?}");
    }
}
