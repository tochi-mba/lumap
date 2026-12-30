#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::super::Editor;
use crate::record::Ask;
use lumap_control::web::RemoteRole;
use lumap_core::command::{Actor, Command, CommandEnvelope};
use lumap_core::companion::rights::CompanionAsker;
use lumap_core::midimap::{MidiEvent, MidiKey, MidiMode};
use lumap_core::params::ParamValue;
use lumap_core::project::demo_project;
use lumap_core::recording_consent::{
    ActorContext, OscOrigin, PhoneLinkRole, RecordingAction, RecordingAsker,
    LIVE_STOP_CONFIRM_PROMPT, REFUSE_NETWORK_OSC, REFUSE_SCOPED_PHONE,
};
use std::io::{Read, Write};
use std::time::Duration;

fn editor() -> Editor {
    Editor::new(demo_project(), None)
}

#[test]
fn recording_gate_allows_only_people_controllers_full_phone_and_local_osc() {
    // Exhaustive check across every RecordingAsker variant.
    for asker in RecordingAsker::ALL {
        let mut e = editor();
        let res = e.ask_recording_as(asker, RecordingAction::Start, 1.0);
        if asker.is_allowed() {
            assert_eq!(res, Ok(()), "expected allowed for {asker:?}");
            assert_eq!(e.record_ask, Some(Ask::Start));
            assert_eq!(e.record_asker, Some(asker));
        } else {
            let err = res.expect_err("expected refusal");
            assert_eq!(e.record_ask, None, "must not queue for {asker:?}");
            assert!(!err.is_empty());
            assert!(!err.contains('\u{2014}'));
        }
    }

    // Default Actor::dispatch fails closed for PhoneRemote (Guest) and Osc (Network).
    let rec_cmd = || Command::SetParam {
        address: "/record/start".into(),
        value: ParamValue::Bool(true),
    };
    let denied_actors = [
        Actor::Lab,
        Actor::PhoneRemote,
        Actor::Osc,
        Actor::Mcp,
        Actor::Assistant,
        Actor::Rule,
        Actor::Companion(CompanionAsker::Owner),
        Actor::Companion(CompanionAsker::Phone),
        Actor::Companion(CompanionAsker::GuestPhone),
        Actor::Companion(CompanionAsker::Voice),
        Actor::Companion(CompanionAsker::OutsideAi),
        Actor::Companion(CompanionAsker::CoPilot),
    ];
    for actor in denied_actors {
        let mut e = editor();
        let err = e
            .dispatch(CommandEnvelope::new(actor, rec_cmd()), 1.0)
            .expect_err("actor must be refused");
        assert_eq!(e.record_ask, None, "{actor:?}");
        assert!(!err.is_empty(), "{actor:?}");
    }
    for actor in [Actor::Person, Actor::Palette, Actor::Shortcut, Actor::Midi] {
        let mut e = editor();
        let ok = e.dispatch(CommandEnvelope::new(actor, rec_cmd()), 1.0);
        assert!(ok.is_ok(), "{actor:?}: {ok:?}");
        assert_eq!(e.record_ask, Some(Ask::Start), "{actor:?}");
    }

    // Scoped phone links are denied with REFUSE_SCOPED_PHONE; Full is allowed.
    for role in [
        PhoneLinkRole::Show,
        PhoneLinkRole::Room,
        PhoneLinkRole::Guest,
        PhoneLinkRole::Game,
    ] {
        let mut e = editor();
        let ctx = ActorContext {
            phone_role: role,
            osc_origin: OscOrigin::Network,
        };
        let err = e
            .dispatch_with_context(
                CommandEnvelope::new(Actor::PhoneRemote, rec_cmd()),
                ctx,
                1.0,
            )
            .unwrap_err();
        assert_eq!(err, REFUSE_SCOPED_PHONE);
        assert_eq!(e.record_ask, None);
    }
    let mut e = editor();
    assert!(e
        .dispatch_with_context(
            CommandEnvelope::new(Actor::PhoneRemote, rec_cmd()),
            ActorContext::full_phone(),
            1.0
        )
        .is_ok());
    assert_eq!(e.record_ask, Some(Ask::Start));

    // Network OSC is refused; loopback OSC is allowed.
    let mut e = editor();
    let net_err = e
        .dispatch_with_context(
            CommandEnvelope::new(Actor::Osc, rec_cmd()),
            ActorContext::default(),
            1.0,
        )
        .unwrap_err();
    assert_eq!(net_err, REFUSE_NETWORK_OSC);
    assert_eq!(e.record_ask, None);
}

#[test]
fn midi_pad_live_stop_needs_second_press_and_local_osc_packet_records() {
    let mut e = editor();
    let key = MidiKey::Note {
        channel: 0,
        note: 36,
    };
    e.project
        .midi
        .learn(key, "/record/toggle", MidiMode::Button);
    let press = MidiEvent { key, value: 127 };

    // Idle: first press starts recording immediately and says so in status.
    assert_eq!(e.handle_midi_event(press, 1.0), 1);
    assert_eq!(e.record_ask, Some(Ask::Toggle));
    assert_eq!(e.status, "Recording started from MIDI controller.");

    // Live show while recording: first press keeps filming and asks for a second press.
    e.record_ask = None;
    e.show_mode = true;
    e.recording = true;
    assert_eq!(e.handle_midi_event(press, 10.0), 0);
    assert_eq!(e.record_ask, None);
    assert_eq!(e.status, LIVE_STOP_CONFIRM_PROMPT);

    // Second press within 2 s stops recording and announces it.
    assert_eq!(e.handle_midi_event(press, 11.2), 1);
    assert_eq!(e.record_ask, Some(Ask::Toggle));
    assert_eq!(e.status, "Recording stopped from MIDI controller.");

    // Loopback UDP OSC packet to /record/start is allowed and announced.
    let mut e = editor();
    let port = e.start_ephemeral_osc();
    let mut msg = b"/record/start\0\0\0,i\0\0".to_vec();
    msg.extend_from_slice(&1i32.to_be_bytes());
    let sender = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
    sender.send_to(&msg, ("127.0.0.1", port)).unwrap();
    std::thread::sleep(Duration::from_millis(40));
    assert_eq!(e.poll_osc(), 1);
    assert_eq!(e.record_ask, Some(Ask::Start));
    assert_eq!(e.status, "Recording started from local OSC.");
}

#[test]
fn http_phone_tokens_only_allow_full_role_to_record() {
    let mut e = editor();
    let port = e.start_ephemeral_remote();
    let body = r#"{"address":"/record/start","value":true}"#;
    let post = |tok: &str| {
        let mut s = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
        write!(
            s,
            "POST /api/param HTTP/1.1\r\nHost: x\r\nAuthorization: Bearer {tok}\r\n\
             Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
        .unwrap();
        let mut resp = String::new();
        s.read_to_string(&mut resp).unwrap();
        resp
    };
    for role in RemoteRole::SCOPED {
        let tok = e.remote.as_ref().unwrap().role_token(role);
        let resp = post(&tok);
        assert!(resp.starts_with("HTTP/1.1 403"), "{role:?}: {resp}");
        assert!(resp.contains(REFUSE_SCOPED_PHONE), "{role:?}: {resp}");
        e.poll_remote(1.0);
        assert_eq!(e.record_ask, None, "{role:?}");
    }
    let full_tok = e.remote.as_ref().unwrap().role_token(RemoteRole::Full);
    let resp = post(&full_tok);
    assert!(resp.starts_with("HTTP/1.1 200"), "{resp}");
    std::thread::sleep(Duration::from_millis(40));
    assert_eq!(e.poll_remote(2.0), 1);
    assert_eq!(e.record_ask, Some(Ask::Start));
    assert_eq!(e.status, "Recording started from Full phone link.");
}
