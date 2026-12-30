use super::*;
use lumap_core::midimap::{MidiKey, MidiMode};
use lumap_core::params::{ParamAddress, ParamPatch, ParamValue};
use lumap_core::project::demo_project;
use std::io::{Read, Write};
use std::time::Duration;

fn editor() -> Editor {
    Editor::new(demo_project(), None)
}

fn patch(a: &str, v: ParamValue) -> ParamPatch {
    ParamPatch {
        address: ParamAddress::parse(a).unwrap(),
        value: v,
    }
}

#[test]
fn cue_list_edits() {
    let mut e = editor();
    assert_eq!(e.store_cue("Opening", 1.5), "Opening");
    e.set_param("/surface/logo/opacity", ParamValue::Number(0.2));
    e.commit();
    assert_eq!(e.store_cue("", 0.0), "cue");
    assert_eq!(e.project.cues.len(), 2);
    assert_eq!(e.selected_cue, Some(1));
    assert_eq!(
        e.project.cues[1].values["/surface/logo/opacity"],
        ParamValue::Number(0.2)
    );
    assert!(e.move_cue(1, -1));
    assert_eq!(e.project.cues[0].id, "cue");
    assert_eq!(e.selected_cue, Some(0));
    assert!(!e.move_cue(0, -1));
    assert!(!e.move_cue(5, 1));
    e.set_param("/surface/logo/opacity", ParamValue::Number(0.9));
    e.commit();
    assert!(e.update_cue(0));
    assert_eq!(
        e.project.cues[0].values["/surface/logo/opacity"],
        ParamValue::Number(0.9)
    );
    assert!(!e.update_cue(9));
    e.cues.current = Some(0);
    assert!(e.delete_cue(0));
    assert_eq!(e.cues.current, None);
    assert_eq!(e.selected_cue, Some(0));
    assert!(e.delete_cue(0));
    assert_eq!(e.selected_cue, None);
    assert!(!e.delete_cue(0));
    assert!(e.undo());
    assert_eq!(e.project.cues.len(), 1);
}

#[test]
fn a_cue_is_duplicated_after_itself_and_its_fade_and_follow_change_in_one_step_each() {
    let mut e = editor();
    e.store_cue("Opening", 1.5);
    e.store_cue("", 0.0);
    e.selected_cue = None;
    let undo = e.history.undo_len();

    assert_eq!(e.duplicate_cue(0).as_deref(), Some("Opening-2"));
    assert_eq!(e.project.cues.len(), 3);
    let copy = &e.project.cues[1];
    assert_eq!(copy.name, "Opening copy");
    assert!((copy.fade_seconds - 1.5).abs() < 1e-9);
    assert_eq!(copy.values, e.project.cues[0].values, "the same look");
    assert_eq!(e.project.cues[2].id, "cue", "the one after moves down");
    assert_eq!(e.selected_cue, Some(1));
    assert_eq!(e.history.undo_len(), undo + 1);
    // A cue with no name gets a copy with none, called by its fresh id.
    assert_eq!(e.duplicate_cue(2).as_deref(), Some("cue-2"));
    assert_eq!(e.project.cues[3].name, "");
    assert_eq!(e.duplicate_cue(9), None);

    // Quick fades: a cut, then two seconds; the same fade again changes nothing.
    assert!(e.set_cue_fade(0, 0.0));
    assert!(e.project.cues[0].fade_seconds.abs() < 1e-9);
    assert!(e.set_cue_fade(0, 2.0));
    assert!(!e.set_cue_fade(0, 2.0));
    assert!(!e.set_cue_fade(0, f64::NAN));
    assert!(!e.set_cue_fade(9, 1.0));
    assert!((e.project.cues[0].fade_seconds - 2.0).abs() < 1e-9);

    // Follow-on: on waits as long as the fade (a second at least). Off, the list waits there
    // for GO and the cue keeps its time, so on again is as it was.
    assert!(e.toggle_cue_follow(0) && e.cue_goes_on(0));
    assert!((e.project.cues[0].follow_seconds.unwrap() - 2.0).abs() < 1e-9);
    assert!(e.toggle_cue_follow(0) && !e.cue_goes_on(0));
    assert!(e.project.cues[0].wait_for_go);
    assert!((e.project.cues[0].follow_seconds.unwrap() - 2.0).abs() < 1e-9);
    assert!(e.toggle_cue_follow(0) && e.cue_goes_on(0));
    assert!(!e.project.cues[0].wait_for_go);
    assert!(e.toggle_cue_follow(3), "a cut, off the timeline");
    assert!((e.project.cues[3].follow_seconds.unwrap() - 1.0).abs() < 1e-9);
    assert!(!e.toggle_cue_follow(9));

    // Each was one undo step.
    assert!(e.undo());
    assert_eq!(e.project.cues[3].follow_seconds, None);
    assert!(e.undo());
    assert!(e.project.cues[0].wait_for_go);
}

#[test]
fn cue_playback_and_control_routing() {
    let mut e = editor();
    e.store_cue("A", 2.0);
    e.project.cues[0]
        .values
        .insert("/surface/logo/opacity".into(), ParamValue::Number(0.0));
    e.store_cue("B", 0.0);
    e.project.cues[1]
        .values
        .insert("/surface/logo/opacity".into(), ParamValue::Number(1.0));
    assert!(e.handle_control(&patch("/cue/go", ParamValue::Bool(true)), 10.0));
    assert_eq!(e.cues.current, Some(0));
    assert!(e.tick_cues(11.0) > 0);
    assert!((e.project.surface("logo").unwrap().opacity - 0.4).abs() < 1e-9);
    assert!(e.handle_control(&patch("/cue/stop", ParamValue::Bool(true)), 11.0));
    assert!(!e.cues.is_fading());
    assert!(e.handle_control(&patch("/cue/B/go", ParamValue::Bool(true)), 12.0));
    e.tick_cues(12.0);
    assert_eq!(e.project.surface("logo").unwrap().opacity, 1.0);
    assert!(!e.handle_control(&patch("/cue/ghost/go", ParamValue::Bool(true)), 12.0));
    assert!(e.handle_control(&patch("/show/master", ParamValue::Number(0.5)), 12.0));
    assert_eq!(e.project.master, 0.5);
    assert!(!e.handle_control(&patch("/nope", ParamValue::Number(0.5)), 12.0));
    assert!(e.cue_go(1, 13.0) && !e.cue_go(7, 13.0));
    assert_eq!(e.cue_go_next(14.0), None, "GO stops at the last cue");
    assert_eq!(e.cues.current, Some(1));
    assert!(e.cue_go(0, 15.0), "a named GO starts the list again");
    assert_eq!(e.cue_go_next(16.0), Some(1));
    let mut empty = Editor::new(Project::default(), None);
    assert_eq!(empty.cue_go_next(0.0), None);
    assert_eq!(empty.tick_cues(0.0), 0);
}

#[test]
fn midi_learn_and_translation() {
    let mut e = editor();
    assert_eq!(e.poll_midi(0.0), 0, "no port");
    e.arm_midi_learn("/show/master", MidiMode::Fader);
    assert_eq!(
        e.status,
        "Move a slider or press a button on your controller: it will do Master."
    );
    let ev = MidiEvent {
        key: MidiKey::Cc {
            channel: 0,
            controller: 7,
        },
        value: 127,
    };
    assert_eq!(
        e.handle_midi_event(ev, 0.0),
        0,
        "the learning event itself maps, not applies"
    );
    assert_eq!(e.project.midi.mappings.len(), 1);
    assert!(e.midi_learn.is_none());
    let ev = MidiEvent {
        key: MidiKey::Cc {
            channel: 0,
            controller: 7,
        },
        value: 0,
    };
    assert_eq!(e.handle_midi_event(ev, 0.0), 1);
    assert_eq!(e.project.master, 0.0);
    assert_eq!(e.last_midi, Some(ev));
    e.arm_midi_learn("/cue/go", MidiMode::Button);
    e.store_cue("x", 0.0);
    let note = MidiEvent {
        key: MidiKey::Note {
            channel: 0,
            note: 36,
        },
        value: 100,
    };
    e.handle_midi_event(note, 0.0);
    assert_eq!(e.handle_midi_event(note, 1.0), 1, "GO fired");
    assert_eq!(e.cues.current, Some(0));
    assert!(e.set_midi_port(None).is_ok());
    let _ = e.set_midi_port(Some("definitely-no-such-port"));
    assert!(e.midi.is_none());
}

#[test]
fn feedback_and_remote() {
    let mut e = editor();
    assert!(e.set_feedback("   ").is_ok() && e.feedback.is_none());
    assert!(e.set_feedback("not an address").is_err());
    let sock = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
    sock.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    e.set_feedback(&sock.local_addr().unwrap().to_string())
        .unwrap();
    e.set_param("/show/master", ParamValue::Number(0.3));
    let mut buf = [0u8; 256];
    let (n, _) = sock.recv_from(&mut buf).unwrap();
    assert!(n > 0, "the edit was echoed");
    e.handle_control(&patch("/show/master", ParamValue::Number(0.4)), 0.0);
    assert!(sock.recv_from(&mut buf).unwrap().0 > 0);

    assert!(e.set_remote_port(0).is_ok() && e.remote.is_none());
    assert_eq!(e.remote_url(), None);
    assert_eq!(e.poll_remote(0.0), 0);
    e.remote = Some(RemoteServer::bind(0).unwrap());
    let url = e.remote_url().unwrap();
    assert!(url.starts_with("http://"));
    let blocker = RemoteServer::bind(0).unwrap();
    assert!(
        e.set_remote_port(blocker.addr().port()).is_err(),
        "port already taken by another server"
    );
    drop(blocker);
    e.remote = Some(RemoteServer::bind(0).unwrap());
    e.store_cue("c", 0.0);
    assert_eq!(e.poll_remote(0.0), 0);
    // A command posted over HTTP reaches the editor on the next poll.
    let addr =
        std::net::SocketAddr::from(([127, 0, 0, 1], e.remote.as_ref().unwrap().addr().port()));
    let tok = e.remote.as_ref().unwrap().token().clone();
    let mut s = std::net::TcpStream::connect(addr).unwrap();
    let body = r#"{"address":"/show/blackout","value":true}"#;
    write!(s, "POST /api/param HTTP/1.1\r\nHost: x\r\nAuthorization: Bearer {tok}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
    let mut resp = String::new();
    s.read_to_string(&mut resp).unwrap();
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(e.poll_remote(1.0), 1);
    assert!(e.project.blackout);
    let mut s = std::net::TcpStream::connect(addr).unwrap();
    write!(s, "POST /api/cue/go HTTP/1.1\r\nHost: x\r\nAuthorization: Bearer {tok}\r\nContent-Type: application/json\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{{}}").unwrap();
    s.read_to_string(&mut resp).unwrap();
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(e.poll_remote(2.0), 1);
    assert_eq!(e.cues.current, Some(0));
}

#[test]
fn controllers_start_and_stop_the_recording_like_a_transport() {
    use crate::record::Ask;
    let mut e = editor();
    let ask = |e: &mut Editor, a: &str, v: ParamValue| {
        e.record_ask = None;
        (e.handle_control(&patch(a, v), 0.0), e.record_ask)
    };
    let (yes, no) = (ParamValue::Bool(true), ParamValue::Number(0.0));
    assert_eq!(
        ask(&mut e, "/record/start", yes.clone()),
        (true, Some(Ask::Start))
    );
    assert_eq!(
        ask(&mut e, "/record/stop", ParamValue::Number(1.0)),
        (true, Some(Ask::Stop))
    );
    assert_eq!(
        ask(&mut e, "/record/toggle", yes.clone()),
        (true, Some(Ask::Toggle))
    );
    // A button sends 1 when pressed and 0 when let go: the letting go asks for nothing.
    for address in ["/record/start", "/record/stop", "/record/toggle"] {
        assert_eq!(ask(&mut e, address, no.clone()), (true, None));
    }
    // A switch says which it wants.
    assert_eq!(ask(&mut e, "/record/active", yes), (true, Some(Ask::Start)));
    assert_eq!(
        ask(&mut e, "/record/active", no.clone()),
        (true, Some(Ask::Stop))
    );
    assert_eq!(ask(&mut e, "/record/nonsense", no), (false, None));
    // Not the show's: nothing to save, nothing to undo.
    assert!(!e.dirty && !e.history.can_undo());
}

#[test]
fn phone_remote_lamp_round_trips_color_effect_and_respects_blackout() {
    use lumap_core::game::{resolve_lamp, LampEffect, LampMode};

    let mut e = editor();
    let server = RemoteServer::bind(0).unwrap();
    let tok = server.token().clone();
    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], server.addr().port()));
    e.remote = Some(server);
    assert_eq!(e.poll_remote(0.0), 0);

    let post_param = |json: &str| {
        let mut s = std::net::TcpStream::connect(addr).unwrap();
        write!(
            s,
            "POST /api/param HTTP/1.1\r\nHost: x\r\nAuthorization: Bearer {tok}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{json}",
            json.len()
        )
        .unwrap();
        let mut resp = String::new();
        s.read_to_string(&mut resp).unwrap();
        assert!(resp.starts_with("HTTP/1.1 200"), "{resp}");
    };

    post_param(r#"{"address":"/lightbar/mode","value":"manual"}"#);
    post_param(r#"{"address":"/lightbar/effect","value":"candle"}"#);
    post_param(r#"{"address":"/lightbar/r","value":0.2}"#);
    post_param(r#"{"address":"/lightbar/g","value":0.4}"#);
    post_param(r#"{"address":"/lightbar/b","value":0.8}"#);
    post_param(r#"{"address":"/lightbar/brightness","value":0.5}"#);
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(e.poll_remote(1.0), 6);

    assert_eq!(e.project.game.lightbar.lamp_mode, LampMode::Manual);
    assert_eq!(e.project.game.lightbar.effect, LampEffect::Candle);
    assert_eq!(e.project.game.lightbar.rgb, [51, 102, 204]);
    assert_eq!(e.project.game.lightbar.brightness, 50);

    let active = resolve_lamp(false, None, 0.0, 12.0, 1.0, &e.project.game.lightbar);
    assert_eq!(active.owner, "Manual");
    assert_ne!(active.rgb, [0, 0, 0]);

    // Turning blackout on via phone forces the evaluated room lamp dark while keeping settings.
    post_param(r#"{"address":"/show/blackout","value":true}"#);
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(e.poll_remote(2.0), 1);
    assert!(e.project.blackout);
    let dimmed = resolve_lamp(
        e.project.blackout,
        None,
        0.0,
        12.0,
        2.0,
        &e.project.game.lightbar,
    );
    assert_eq!(dimmed.owner, "Blackout");
    assert_eq!(dimmed.rgb, [0, 0, 0]);
}

#[test]
fn show_countdown_arms_ticks_skips_on_second_go_and_cancels_on_stop() {
    let mut e = editor();
    e.store_cue("Opening", 0.0);
    e.edit(|p| {
        p.countdown = lumap_core::cues::ShowCountdown {
            enabled: true,
            seconds: 5.0,
            message: "Welcome".into(),
        };
    });

    // First GO arms countdown instead of firing immediately.
    assert!(e.cue_go_with_countdown(None, 10.0));
    assert_eq!(e.cues.current, None);
    let (rem, total, msg) = e.countdown_remaining(12.0).unwrap();
    assert!((rem - 3.0).abs() < 1e-9);
    assert!((total - 5.0).abs() < 1e-9);
    assert_eq!(msg, "Welcome");

    // Once countdown expires, tick_cues fires cue 0.
    e.tick_cues(15.0);
    assert_eq!(e.cues.current, Some(0));
    assert!(e.countdown_remaining(15.0).is_none());

    // Pressing GO twice during countdown skips straight to firing; cue_stop cancels countdown.
    e.cues.current = None;
    assert!(e.cue_go_with_countdown(None, 20.0));
    assert!(e.countdown_remaining(20.5).is_some());
    assert!(e.cue_go_with_countdown(None, 21.0));
    assert_eq!(e.cues.current, Some(0));

    e.cues.current = None;
    assert!(e.cue_go_with_countdown(None, 30.0));
    e.cue_stop();
    assert!(e.countdown_remaining(30.5).is_none());
}

/// One request to the phone remote, read to the end: the status and the body.
fn remote_http(
    addr: std::net::SocketAddr,
    token: &str,
    method: &str,
    path: &str,
    body: &str,
) -> (u16, String) {
    let mut s = std::net::TcpStream::connect(addr).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    write!(
        s,
        "{method} {path} HTTP/1.1\r\nHost: x\r\nAuthorization: Bearer {token}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .unwrap();
    let mut resp = String::new();
    s.read_to_string(&mut resp).unwrap();
    let status = resp.split_whitespace().nth(1).unwrap().parse().unwrap();
    let body = resp.split_once("\r\n\r\n").map_or("", |(_, b)| b);
    (status, body.to_string())
}

fn remote_params(addr: std::net::SocketAddr, token: &str) -> serde_json::Value {
    let (status, body) = remote_http(addr, token, "GET", "/api/state", "");
    assert_eq!(status, 200, "{body}");
    let state: serde_json::Value = serde_json::from_str(&body).unwrap();
    state["params"].clone()
}

#[test]
fn the_phone_is_told_which_cue_go_and_back_fade_to_and_whether_anything_runs() {
    let mut e = editor();
    e.edit(|p| p.cues.clear());
    for name in ["Doors", "Flash", "Chorus"] {
        e.store_cue(name, 0.0);
    }
    // The second cue is a hit, which GO and Back pass by.
    e.edit(|p| p.cues[1].role = Some(lumap_core::cues::CueRole::Hit));
    e.cues.current = None;
    let server = RemoteServer::bind(0).unwrap();
    let tok = server.token().clone();
    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], server.addr().port()));
    e.remote = Some(server);
    let go = |e: &mut Editor, now: f64| {
        e.poll_remote(now);
        let (_, body) = remote_http(addr, &tok, "GET", "/api/state", "");
        serde_json::from_str::<serde_json::Value>(&body).unwrap()["go"].clone()
    };
    let idle = go(&mut e, 0.0);
    assert_eq!(
        (&idle["next"], &idle["back"]),
        (&0.into(), &serde_json::Value::Null)
    );
    assert_eq!(idle["running"], false);

    assert!(e.cue_go_with_countdown(None, 1.0));
    assert_eq!(go(&mut e, 1.1)["next"], 2);
    assert!(e.cue_go_with_countdown(None, 60.0));
    let last = go(&mut e, 60.1);
    assert_eq!(last["next"], serde_json::Value::Null, "that was the last");
    assert_eq!(last["back"], 0);
}

/// A show with three cues and a phone's connection to it: what the page's GO and Back post, and
/// what lumap tells the page back.
struct GoRig {
    e: Editor,
    addr: std::net::SocketAddr,
    tok: String,
}

impl GoRig {
    fn new() -> Self {
        let mut e = editor();
        e.edit(|p| p.cues.clear());
        for name in ["Doors", "Chorus", "Finale"] {
            e.store_cue(name, 0.0);
        }
        e.cues.current = None;
        let server = RemoteServer::bind(0).unwrap();
        let tok = server.token().clone();
        let addr = std::net::SocketAddr::from(([127, 0, 0, 1], server.addr().port()));
        e.remote = Some(server);
        Self { e, addr, tok }
    }

    /// The `go` of the state at `now`, and the id of the cue it names.
    fn told(&mut self, now: f64) -> (serde_json::Value, String) {
        self.e.poll_remote(now);
        let (_, body) = remote_http(self.addr, &self.tok, "GET", "/api/state", "");
        let state: serde_json::Value = serde_json::from_str(&body).unwrap();
        let next = state["go"]["next"].as_u64();
        let id = next.map_or_else(String::new, |i| {
            let i = usize::try_from(i).unwrap();
            state["cues"][i]["id"].as_str().unwrap().to_string()
        });
        (state["go"].clone(), id)
    }

    /// Posts `body` to `path` and runs what the server made of it, as the frame would.
    fn press(&mut self, path: &str, body: &str, now: f64) -> Vec<Result<bool, String>> {
        let (status, said) = remote_http(self.addr, &self.tok, "POST", path, body);
        assert_eq!(status, 200, "{said}");
        let asked = self.e.remote.as_ref().unwrap().drain();
        let run = |c| self.e.run_remote_command(c, now);
        asked.into_iter().map(run).collect()
    }

    fn go(&mut self, expect: &str, skips: bool, now: f64) -> Result<bool, String> {
        let body = format!(r#"{{"expect":"{expect}","skips":{skips}}}"#);
        self.press("/api/cue/go", &body, now).remove(0)
    }
}

#[test]
fn during_the_countdown_the_phone_is_told_the_cue_go_runs_and_that_it_skips() {
    let mut rig = GoRig::new();
    rig.e.edit(|p| {
        p.countdown.enabled = true;
        p.countdown.seconds = 5.0;
    });
    let (idle, doors) = rig.told(0.0);
    assert_eq!(idle["countdown"], serde_json::Value::Null);
    rig.go(&doors, false, 1.0).unwrap();

    // Another phone pressed the same GO at the same moment: it must not skip the countdown.
    let why = rig.go(&doors, false, 1.0).unwrap_err();
    assert!(why.contains("countdown to Doors"), "{why}");
    assert!(rig.e.countdown.is_some());
    assert_eq!(rig.e.cues.current, None);

    // The cue it waits for is what GO runs, whatever would be next without it.
    rig.e.countdown.as_mut().unwrap().target_cue = 1;
    let (go, id) = rig.told(2.0);
    assert_eq!((&go["next"], &go["countdown"]), (&1.into(), &4.into()));
    rig.go(&id, true, 2.5).unwrap();
    assert_eq!(rig.e.cues.current, Some(1));
    assert!(rig.e.countdown.is_none());
}

#[test]
fn two_phones_that_press_the_same_go_run_one_cue() {
    let mut rig = GoRig::new();
    let (_, doors) = rig.told(0.0);
    rig.go(&doors, false, 1.0).unwrap();
    let why = rig.go(&doors, false, 1.1).unwrap_err();
    assert!(why.contains("Chorus"), "it says what is next now: {why}");
    assert_eq!(rig.e.cues.current, Some(0));
    // A script, or a page from before, names no cue and works as ever.
    assert_eq!(rig.press("/api/cue/go", "{}", 5.0), [Ok(true)]);
    assert_eq!(rig.e.cues.current, Some(1));
}

#[test]
fn a_list_reordered_under_the_thumb_runs_nothing_for_go_or_back() {
    let mut rig = GoRig::new();
    rig.go(&rig.e.project.cues[0].id.clone(), false, 1.0)
        .unwrap();
    let (_, chorus) = rig.told(2.0);
    // The same place in the list, another cue.
    rig.e.edit(|p| p.cues.swap(1, 2));
    let why = rig.go(&chorus, false, 3.0).unwrap_err();
    assert!(why.contains("Finale"), "{why}");
    assert_eq!(rig.e.cues.current, Some(0));

    let finale = rig.e.project.cues[1].id.clone();
    rig.go(&finale, false, 4.0).unwrap();
    let back = |rig: &mut GoRig, id: &str, now: f64| {
        let body = format!(r#"{{"expect":"{id}"}}"#);
        rig.press("/api/cue/back", &body, now).remove(0)
    };
    let doors = rig.e.project.cues[0].id.clone();
    let why = back(&mut rig, &chorus, 5.0).unwrap_err();
    assert!(why.contains("Doors"), "{why}");
    assert_eq!(rig.e.cues.current, Some(1));
    back(&mut rig, &doors, 6.0).unwrap();
    assert_eq!(rig.e.cues.current, Some(0));
    let why = back(&mut rig, &doors, 6.1).unwrap_err();
    assert!(why.contains("no cue before"), "{why}");
}

#[test]
fn the_go_guard_still_holds_a_go_that_names_its_cue() {
    let mut rig = GoRig::new();
    rig.e.edit(|p| p.go_guard = 2.0);
    let (_, doors) = rig.told(0.0);
    rig.go(&doors, false, 1.0).unwrap();
    let (_, chorus) = rig.told(1.5);
    let why = rig.go(&chorus, false, 1.6).unwrap_err();
    assert!(why.contains("GO guard"), "{why}");
    assert_eq!(rig.e.cues.current, Some(0));
}

#[test]
fn the_phone_sees_blackout_and_master_and_sets_the_lamp_colour_in_one() {
    let mut e = editor();
    let server = RemoteServer::bind(0).unwrap();
    let tok = server.token().clone();
    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], server.addr().port()));
    e.remote = Some(server);
    assert!(e.set_param("/show/master", ParamValue::Number(0.4)));
    e.commit();
    assert_eq!(e.poll_remote(0.0), 0);

    // Neither is in a cue's snapshot, and the page draws both.
    let params = remote_params(addr, &tok);
    assert_eq!(params["/show/master"], 0.4);
    assert_eq!(params["/show/blackout"], false);
    let [r, g, b] = e.project.game.lightbar.rgb;
    assert_eq!(params["/lightbar/rgb"], format!("#{r:02x}{g:02x}{b:02x}"));

    // One request moves all three channels, so the lamp never shows half a colour.
    let colour = r##"{"address":"/lightbar/rgb","value":"#0a141e"}"##;
    assert_eq!(remote_http(addr, &tok, "POST", "/api/param", colour).0, 200);
    assert_eq!(e.poll_remote(1.0), 1);
    assert_eq!(e.project.game.lightbar.rgb, [10, 20, 30]);
    let nonsense = r#"{"address":"/lightbar/rgb","value":"mauve-ish"}"#;
    assert_eq!(
        remote_http(addr, &tok, "POST", "/api/param", nonsense).0,
        200
    );
    assert_eq!(e.poll_remote(1.5), 0, "not a colour: nothing changes");
    assert_eq!(e.project.game.lightbar.rgb, [10, 20, 30]);

    // A blackout from the phone comes back to the phone, so the phone can end it.
    let dark = r#"{"address":"/show/blackout","value":true}"#;
    assert_eq!(remote_http(addr, &tok, "POST", "/api/param", dark).0, 200);
    assert_eq!(e.poll_remote(2.0), 1);
    let params = remote_params(addr, &tok);
    assert_eq!(params["/show/blackout"], true);
    assert_eq!(params["/lightbar/rgb"], "#0a141e");
}

#[test]
fn the_phone_sees_and_changes_what_a_message_board_says() {
    use lumap_core::project::{Source, SourceKind, WidgetConfig, WidgetKind};
    let mut e = editor();
    let mut board = WidgetConfig::preset(WidgetKind::MessageBoard);
    board.text = "Back at six".into();
    e.project.sources.push(Source {
        id: "board".into(),
        kind: SourceKind::Widget(board),
    });
    // Another widget's words are not offered as a board.
    e.project.sources.push(Source {
        id: "quote".into(),
        kind: SourceKind::Widget(WidgetConfig::preset(WidgetKind::QuoteOfDay)),
    });
    let server = RemoteServer::bind(0).unwrap();
    let tok = server.token().clone();
    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], server.addr().port()));
    e.remote = Some(server);
    assert_eq!(e.poll_remote(0.0), 0);
    let params = remote_params(addr, &tok);
    assert_eq!(params["/source/board/text"], "Back at six");
    assert!(params.get("/source/quote/text").is_none());

    let say = r#"{"address":"/source/board/text","value":"Dinner is ready"}"#;
    assert_eq!(remote_http(addr, &tok, "POST", "/api/param", say).0, 200);
    assert_eq!(e.poll_remote(1.0), 1);
    let SourceKind::Widget(w) = &e.project.sources[e.project.sources.len() - 2].kind else {
        panic!("the board is a widget");
    };
    assert_eq!(w.text, "Dinner is ready");
    assert_eq!(e.poll_remote(2.0), 0);
    assert_eq!(
        remote_params(addr, &tok)["/source/board/text"],
        "Dinner is ready"
    );
}

#[test]
fn every_role_has_a_link_of_its_own_and_is_held_to_it() {
    use lumap_control::web::RemoteRole;
    let mut e = editor();
    assert_eq!(e.remote_role_url(RemoteRole::Guest), None, "no remote");
    let server = RemoteServer::bind(0).unwrap();
    let port = server.addr().port();
    let tokens: Vec<(RemoteRole, String)> = RemoteRole::ALL
        .into_iter()
        .map(|role| (role, server.role_token(role)))
        .collect();
    let token = |role: RemoteRole| {
        let found = tokens.iter().find(|(r, _)| *r == role).unwrap();
        found.1.clone()
    };
    e.remote = Some(server);
    e.remote_host = Some("127.0.0.1".parse().unwrap());
    assert_eq!(
        e.remote_base_url().unwrap(),
        format!("http://127.0.0.1:{port}")
    );
    let full = e.remote_url().unwrap();
    assert_eq!(
        full,
        format!("http://127.0.0.1:{port}/?token={}", token(RemoteRole::Full))
    );
    assert_eq!(e.remote_role_url(RemoteRole::Full).unwrap(), full);
    let mut links = vec![full];
    for role in RemoteRole::SCOPED {
        let url = e.remote_role_url(role).unwrap();
        assert_eq!(
            url,
            format!(
                "http://127.0.0.1:{port}/?token={}&role={}",
                token(role),
                role.slug()
            )
        );
        assert!(!links.contains(&url), "{role:?} shares a link");
        links.push(url);
    }

    // The guest's token turns the lamp and nothing else: the show does not move.
    e.store_cue("Opening", 0.0);
    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], port));
    let guest = token(RemoteRole::Guest);
    assert_eq!(
        remote_http(addr, &guest, "POST", "/api/cue/go", "{}").0,
        403
    );
    let dark = r#"{"address":"/show/blackout","value":true}"#;
    assert_eq!(remote_http(addr, &guest, "POST", "/api/param", dark).0, 403);
    assert_eq!(e.poll_remote(1.0), 0);
    assert_eq!(e.cues.current, None);
    assert!(!e.project.blackout);
    let colour = r##"{"address":"/lightbar/rgb","value":"#102030"}"##;
    assert_eq!(
        remote_http(addr, &guest, "POST", "/api/param", colour).0,
        200
    );
    assert_eq!(e.poll_remote(2.0), 1);
    assert_eq!(e.project.game.lightbar.rgb, [16, 32, 48]);

    // The full remote's Undo is queued for the assistant, which lives in the app.
    let undo = remote_http(
        addr,
        &token(RemoteRole::Full),
        "POST",
        "/remote/assistant/undo",
        "{}",
    );
    assert_eq!(undo.0, 200);
    assert_eq!(e.poll_remote(3.0), 1);
    assert_eq!(
        e.pending_phone_assistant,
        vec![lumap_control::web::RemoteCommand::AssistantUndo]
    );

    // An IPv6 address is bracketed, and with nothing picked lumap picks.
    e.remote_host = Some("::1".parse().unwrap());
    assert_eq!(e.remote_base_url().unwrap(), format!("http://[::1]:{port}"));
    e.remote_host = None;
    assert!(e.remote_base_url().unwrap().starts_with("http://"));
}

/// Polls as the frame loop does until `done` says so.
fn poll_until(e: &mut Editor, done: impl Fn(&Editor) -> bool) -> bool {
    for _ in 0..500 {
        e.poll_remote(0.0);
        if done(e) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    false
}

#[test]
fn the_link_is_https_while_the_secure_door_is_open_and_the_plain_one_stands_by() {
    use lumap_control::web::tls::cert;
    use lumap_control::web::RemoteRole;
    let dir = tempfile::tempdir().unwrap();
    let mut e = editor();
    e.remote_host = Some("127.0.0.1".parse().unwrap());
    let plain = e
        .start_remote_in(0, Some(dir.path().to_path_buf()))
        .unwrap();
    // Nothing is waited for: until the certificate is made the link is the plain one.
    assert_eq!(
        e.remote_base_url().unwrap(),
        format!("http://127.0.0.1:{plain}")
    );
    assert_eq!(e.remote_plain_role_url(RemoteRole::Full), None);

    let secure = |e: &Editor| e.remote.as_ref().and_then(RemoteServer::secure_addr);
    assert!(poll_until(&mut e, |e| secure(e).is_some()), "no door");
    let door = secure(&e).unwrap().port();
    assert_ne!(door, plain);
    for role in RemoteRole::ALL {
        let token = e.remote.as_ref().unwrap().role_token(role);
        let main = e.remote_role_url(role).unwrap();
        let spare = e.remote_plain_role_url(role).unwrap();
        assert!(main.starts_with(&format!("https://127.0.0.1:{door}/?token={token}")));
        assert!(spare.starts_with(&format!("http://127.0.0.1:{plain}/?token={token}")));
    }
    assert_eq!(
        e.remote_plain_base_url().unwrap(),
        format!("http://127.0.0.1:{plain}"),
        "a program is given the plain address"
    );

    // An address it was not made for: a new certificate, on the same port.
    e.remote_host = Some("192.0.2.77".parse().unwrap());
    let names_it = |_: &Editor| {
        cert::load(dir.path()).is_some_and(|c| c.info.names.iter().any(|n| n == "192.0.2.77"))
    };
    assert!(poll_until(&mut e, names_it), "not made again");
    assert_eq!(secure(&e).map(|a| a.port()), Some(door));
}

#[test]
fn a_taken_secure_port_moves_over_and_a_failed_door_leaves_the_plain_link() {
    let dir = tempfile::tempdir().unwrap();
    let secure = |e: &Editor| e.remote.as_ref().and_then(RemoteServer::secure_addr);

    // The next port up is taken: a free one is used.
    let mut e = editor();
    e.remote_host = Some("127.0.0.1".parse().unwrap());
    let (blocked_port, _blocker) = (0..50)
        .find_map(|_| {
            let blocked_port = e.start_remote_in(0, None).unwrap().checked_add(1)?;
            let blocker = std::net::TcpListener::bind(("0.0.0.0", blocked_port)).ok()?;
            Some((blocked_port, blocker))
        })
        .unwrap();
    e.remote
        .as_mut()
        .unwrap()
        .keep_secure(dir.path().to_path_buf(), blocked_port);
    assert!(poll_until(&mut e, |e| secure(e).is_some()), "no door");
    assert_ne!(secure(&e).unwrap().port(), blocked_port);

    // The certificate cannot be kept (its folder is a file): no door, and the link still opens.
    let file = dir.path().join("a-file");
    std::fs::write(&file, "x").unwrap();
    let plain = e.start_remote_in(0, Some(file)).unwrap();
    for _ in 0..30 {
        e.poll_remote(0.0);
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(secure(&e), None);
    assert!(e
        .remote_url()
        .unwrap()
        .starts_with(&format!("http://127.0.0.1:{plain}/?token=")));
    assert_eq!(
        e.remote_plain_role_url(lumap_control::web::RemoteRole::Full),
        None
    );
}

fn send_osc_float(e: &mut Editor, port: u16, addr: &str, val: f32) {
    let sender = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
    let mut msg = addr.as_bytes().to_vec();
    msg.push(0);
    while !msg.len().is_multiple_of(4) {
        msg.push(0);
    }
    msg.extend_from_slice(b",f\0\0");
    msg.extend_from_slice(&val.to_be_bytes());
    sender.send_to(&msg, ("127.0.0.1", port)).unwrap();
    assert_eq!(poll_for_osc(e), 1);
}

pub(super) fn poll_for_osc(e: &mut Editor) -> usize {
    let deadline = std::time::Instant::now() + Duration::from_secs(15);
    loop {
        let applied = e.poll_osc();
        if applied != 0 || std::time::Instant::now() >= deadline {
            return applied;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn cue_stop_ignores_off_from_control_midi_and_osc() {
    let mut e = editor();
    e.store_cue("A", 2.0);
    e.project.cues[0]
        .values
        .insert("/surface/logo/opacity".into(), ParamValue::Number(0.0));
    e.store_cue("B", 2.0);
    e.project.cues[1]
        .values
        .insert("/surface/logo/opacity".into(), ParamValue::Number(1.0));
    assert!(e.handle_control(&patch("/cue/go", ParamValue::Bool(true)), 10.0));
    assert!(e.cues.is_fading());

    // Off values (Bool(false), Number(0.0), Text("off")) are heard and leave the fade running.
    for off in [
        ParamValue::Bool(false),
        ParamValue::Number(0.0),
        ParamValue::Text("off".into()),
    ] {
        assert!(e.handle_control(&patch("/cue/stop", off), 10.5));
        assert!(e.cues.is_fading());
    }
    // MIDI switch release on /cue/stop leaves the fade running; press stops it.
    let key = MidiKey::Note {
        channel: 0,
        note: 40,
    };
    e.project.midi.learn(key, "/cue/stop", MidiMode::Switch);
    assert_eq!(e.handle_midi_event(MidiEvent { key, value: 0 }, 10.6), 1);
    assert!(e.cues.is_fading());
    assert_eq!(e.handle_midi_event(MidiEvent { key, value: 127 }, 10.7), 1);
    assert!(!e.cues.is_fading());

    // OSC float 0.0 on /cue/stop leaves a new fade running; 1.0 stops it.
    let port = e.start_ephemeral_osc();
    assert!(e.handle_control(&patch("/cue/go", ParamValue::Bool(true)), 20.0));
    assert!(e.cues.is_fading());
    send_osc_float(&mut e, port, "/cue/stop", 0.0);
    assert!(e.cues.is_fading());
    send_osc_float(&mut e, port, "/cue/stop", 1.0);
    assert!(!e.cues.is_fading());
}

#[test]
fn paint_clear_ignores_off_from_control_midi_and_osc() {
    use lumap_core::project::{Brush, PaintInput, Source, SourceKind};
    let mut e = editor();
    let id = "paint-release-ignored";
    e.project.sources.push(Source {
        id: id.into(),
        kind: SourceKind::Paint {
            projector: "left".into(),
            input: PaintInput::Hand,
            brush: Brush::default(),
            color: [1.0; 4],
            size: 8.0,
            fade_seconds: 0.0,
        },
    });
    crate::room::bring_paint_back(id);
    crate::room::note_strokes(id, 3);
    let undo_before = e.history.undo_len();
    let clear_addr = format!("/paint/{id}/clear");
    for off in [
        ParamValue::Bool(false),
        ParamValue::Number(0.0),
        ParamValue::Text("off".into()),
    ] {
        assert!(e.handle_control(&patch(&clear_addr, off), 21.0));
        assert!(!e.can_bring_paint_back());
        assert_eq!(e.history.undo_len(), undo_before);
    }
    let paint_key = MidiKey::Note {
        channel: 0,
        note: 41,
    };
    e.project
        .midi
        .learn(paint_key, &clear_addr, MidiMode::Switch);
    assert_eq!(
        e.handle_midi_event(
            MidiEvent {
                key: paint_key,
                value: 0
            },
            21.1
        ),
        1
    );
    assert!(!e.can_bring_paint_back());
    let port = e.start_ephemeral_osc();
    send_osc_float(&mut e, port, &clear_addr, 0.0);
    assert!(!e.can_bring_paint_back());
    send_osc_float(&mut e, port, &clear_addr, 1.0);
    assert!(e.can_bring_paint_back());
}

#[test]
fn hand_sign_and_zone_cannot_start_or_stop_recording_via_record_active() {
    use lumap_core::recording_consent::RecordingAsker;
    let mut e = editor();
    for asker in [RecordingAsker::HandSign, RecordingAsker::CameraMovement] {
        e.recording = false;
        e.record_ask = None;
        assert!(!e.handle_control_as(&patch("/record/active", ParamValue::Bool(true)), asker, 1.0));
        assert_eq!(e.record_ask, None);
        e.recording = true;
        assert!(!e.handle_control_as(
            &patch("/record/active", ParamValue::Bool(false)),
            asker,
            2.0
        ));
        assert_eq!(e.record_ask, None);
    }
}
