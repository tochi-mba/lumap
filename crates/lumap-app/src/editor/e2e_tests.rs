//! Live end-to-end tests covering HTTP Phone Remote, HTTP `LabServer`, UDP OSC,
//! crash recovery, GPU-loss resume, and multi-output software rendering.

#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::Editor;
use eframe::egui;
use lumap_control::web::RemoteCommand;
use lumap_core::companion::CompanionMood;
use lumap_core::project::demo_project;
use lumap_core::rules::{Rule, RuleAction, RuleTrigger};
use lumap_render::scene::{Scene, DEFAULT_MESH_DENSITY};
use lumap_render::software;
use lumap_sources::SourceSet;
use serde_json::{json, Value};
use std::fmt::Write as _;
use std::io::{Read, Write};
use std::net::{TcpStream, UdpSocket};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

fn http_request(
    addr: &str,
    method: &str,
    path: &str,
    extra_headers: &[(&str, &str)],
    body: Option<&str>,
) -> (u16, Vec<u8>) {
    let mut stream = TcpStream::connect(addr).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    let mut req = format!("{method} {path} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n");
    for (k, v) in extra_headers {
        let _ = write!(req, "{k}: {v}\r\n");
    }
    if let Some(b) = body {
        req.push_str("Content-Type: application/json\r\n");
        let _ = write!(req, "Content-Length: {}\r\n\r\n{}", b.len(), b);
    } else {
        req.push_str("\r\n");
    }
    stream.write_all(req.as_bytes()).unwrap();
    let mut raw = Vec::new();
    stream.read_to_end(&mut raw).unwrap();
    let (status, raw_body) = http_status_and_body(&raw);
    (status, raw_body)
}

fn osc_str_packet(addr: &str, arg: &str) -> Vec<u8> {
    fn push_osc_str(buf: &mut Vec<u8>, s: &str) {
        buf.extend_from_slice(s.as_bytes());
        buf.push(0);
        while !buf.len().is_multiple_of(4) {
            buf.push(0);
        }
    }
    let mut buf = Vec::new();
    push_osc_str(&mut buf, addr);
    buf.extend_from_slice(b",s\0\0");
    push_osc_str(&mut buf, arg);
    buf
}

fn http_status_and_body(raw: &[u8]) -> (u16, Vec<u8>) {
    let split = raw.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
    let head = String::from_utf8_lossy(&raw[..split]);
    let status = head
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .and_then(|code| code.parse::<u16>().ok())
        .unwrap();
    (status, raw[split + 4..].to_vec())
}

#[test]
fn live_http_remote_roundtrip_companion_notify_game_and_assistant() {
    let mut ed = Editor::new(demo_project(), None);
    let port = ed.start_ephemeral_remote();
    let addr = format!("127.0.0.1:{port}");
    ed.companion_settings(|c| c.enabled = true);
    ed.toggle_game_mode(true);
    ed.remote_assistant = Some(json!({
        "running": true,
        "cost_usd": 0.02,
        "events": [{"seq": 1, "kind": "reply", "text": "Ready to map"}],
        "pending": {"id": "req-1", "summary": "Apply glow look"}
    }));
    ed.poll_remote(1.0);
    ed.remote
        .as_ref()
        .unwrap()
        .publish_companion_view(Some(b"\x89PNG\r\n\x1a\nviewpng".to_vec()));

    let bearer = format!("Bearer {}", ed.remote.as_ref().unwrap().token());
    let auth = [("Authorization", bearer.as_str())];

    let (unauth_st, _) = http_request(&addr, "GET", "/api/companion", &[], None);
    assert_eq!(unauth_st, 401);

    let (st, comp_body) = http_request(&addr, "GET", "/api/companion", &auth, None);
    assert_eq!(st, 200);
    let comp: Value = serde_json::from_slice(&comp_body).unwrap();
    assert_eq!(comp["enabled"], json!(true));

    let (st, png_body) = http_request(&addr, "GET", "/api/companion/view.png", &auth, None);
    assert_eq!(st, 200);
    assert!(png_body.starts_with(b"\x89PNG"));

    let (st, zones_body) = http_request(&addr, "GET", "/api/companion/zones", &auth, None);
    assert_eq!(st, 200);
    let zones: Value = serde_json::from_slice(&zones_body).unwrap();
    assert!(zones.get("surfaces").is_some());

    let (st, events_body) =
        http_request(&addr, "GET", "/api/companion/events?since=0", &auth, None);
    assert_eq!(st, 200);
    let events: Value = serde_json::from_slice(&events_body).unwrap();
    assert!(events["events"].is_array());

    let (st, _) = http_request(
        &addr,
        "POST",
        "/api/notify",
        &auth,
        Some(r#"{"topic":"doorbell","title":"Visitor","body":"Front door","written":true}"#),
    );
    assert_eq!(st, 200);

    let (st, _) = http_request(
        &addr,
        "POST",
        "/api/game/input",
        &auth,
        Some(r#"{"steer":0.75,"launch":true}"#),
    );
    assert_eq!(st, 200);

    let (st, _) = http_request(
        &addr,
        "POST",
        "/remote/ask",
        &auth,
        Some(r#"{"prompt":"Snap desk"}"#),
    );
    assert_eq!(st, 200);

    let (st, asst_body) = http_request(&addr, "GET", "/remote/assistant?since=0", &auth, None);
    assert_eq!(st, 200);
    let asst: Value = serde_json::from_slice(&asst_body).unwrap();
    assert_eq!(asst["pending"]["id"], json!("req-1"));
    assert_eq!(asst["events"].as_array().unwrap().len(), 1);

    let (st, _) = http_request(
        &addr,
        "POST",
        "/remote/assistant/approve",
        &auth,
        Some(r#"{"id":"req-1","allow":true}"#),
    );
    assert_eq!(st, 200);

    let applied = ed.poll_remote(1.2);
    // The notice, the game input and the question are taken. Neither /api/notify's written flag
    // nor the approval answer is trusted as the owner's own words over an unpaired bearer link,
    // so the notification is dressed to its topic ("doorbell").
    assert_eq!(applied, 3, "applied commands");
    assert_eq!(
        ed.rules.recent.front().map(|n| n.title.as_str()),
        Some("doorbell")
    );
    assert!((ed.game.phone_steer - 0.75).abs() < 1e-4);
    assert!(ed.game.phone_launch);
    assert_eq!(
        ed.pending_phone_assistant,
        vec![RemoteCommand::AssistantAsk("Snap desk".into())]
    );
    assert_eq!(
        ed.status,
        lumap_session::state::copilot_card::CARD_ANSWER_REFUSED
    );
}

#[test]
fn live_lab_server_http_roundtrip_state_auth_and_act() {
    let mut app = crate::editor::ui_tests::app(Editor::new(demo_project(), None));
    let ctx = egui::Context::default();
    let dir = tempfile::tempdir().unwrap();
    let mut lab = std::mem::take(&mut app.lab);
    let url = lab
        .attach_server_in(&ctx, 0, dir.path().to_path_buf())
        .unwrap();
    let session: Value =
        serde_json::from_str(&std::fs::read_to_string(dir.path().join("session.json")).unwrap())
            .unwrap();
    let token = session["token"].as_str().unwrap().to_string();
    let addr = url.strip_prefix("http://").unwrap().to_string();

    let done = Arc::new(AtomicBool::new(false));
    let done_t = Arc::clone(&done);
    let client = std::thread::spawn(move || {
        let (st, _) = http_request(
            &addr,
            "GET",
            "/lab/state",
            &[("X-Lumap-Lab", "wrong")],
            None,
        );
        assert_eq!(st, 401);

        let (st, body) = http_request(&addr, "GET", "/lab/state", &[("X-Lumap-Lab", &token)], None);
        assert_eq!(st, 200);
        let state: Value = serde_json::from_slice(&body).unwrap();
        assert!(state.get("projectors").is_some());

        let (st, act_body) = http_request(
            &addr,
            "POST",
            "/lab/act",
            &[("X-Lumap-Lab", &token)],
            Some(r#"[{"do":"param","address":"/show/master","value":0.42}]"#),
        );
        assert_eq!(st, 200, "body={}", String::from_utf8_lossy(&act_body));
        let reply: Value = serde_json::from_slice(&act_body).unwrap();
        assert_eq!(reply["results"][0]["ok"], json!(true));
        done_t.store(true, Ordering::SeqCst);
    });

    let start = Instant::now();
    while !done.load(Ordering::SeqCst) && start.elapsed() < Duration::from_secs(3) {
        lab.tick(&mut app, &ctx, Instant::now());
        std::thread::sleep(Duration::from_millis(5));
    }
    client.join().unwrap();
    app.lab = lab;
    assert!((app.editor.project.master - 0.42).abs() < 1e-6);
}

#[test]
fn live_udp_osc_drives_rules_haptics_and_companion() {
    let mut ed = Editor::new(demo_project(), None);
    let port = ed.start_ephemeral_osc();
    ed.companion_settings(|c| c.enabled = true);
    ed.add_rule(Rule {
        id: "bell-rumble".into(),
        name: "Bell rumble".into(),
        enabled: true,
        trigger: RuleTrigger::Notification {
            topic: "doorbell".into(),
        },
        conditions: Vec::new(),
        run_during_show: true,
        actions: vec![RuleAction::Rumble {
            spec: "heavy".into(),
        }],
        cooldown_seconds: 0.0,
    });

    let sender = UdpSocket::bind("127.0.0.1:0").unwrap();
    let target = format!("127.0.0.1:{port}");
    for (addr, text) in [
        ("/notify/doorbell", "Front door"),
        ("/game/lightbar", "#ff3366"),
        ("/companion/say", "Hello OSC"),
        ("/companion/mood", "happy"),
    ] {
        let bytes = osc_str_packet(addr, text);
        sender.send_to(&bytes, &target).unwrap();
    }

    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(600) {
        ed.poll_osc();
        if !ed.rules.recent.is_empty()
            && ed.companion.speech.is_some()
            && ed.companion.mood == CompanionMood::Happy
        {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(ed.rules.recent.len(), 1);
    assert!(ed.game.pending_rumble.is_some());
    // The game's light bar holds while it runs, apart from the show's own lamp settings.
    assert_eq!(ed.game.dev.osc_lightbar, Some(([0xff, 0x33, 0x66], 0, 0)));
    assert_eq!(
        ed.project.game.lightbar.rgb,
        lumap_core::haptics::DEFAULT_LIGHTBAR_RGB
    );
    assert!(ed.game.dev.monitor.received >= 4);
    assert!(ed
        .game
        .dev
        .monitor
        .lines()
        .any(|l| l.address == "/game/lightbar" && l.args.contains("ff3366")));
    assert_eq!(
        ed.companion.speech.as_ref().map(|s| s.text.as_str()),
        Some("Hello OSC")
    );
    assert_eq!(ed.companion.mood, CompanionMood::Happy);
}

#[test]
fn autosave_recovery_gpu_resume_and_multi_output_lifecycle() {
    let dir = tempfile::tempdir().unwrap();
    let show_path = dir.path().join("live.lumap.toml");
    let base = demo_project();
    base.save(&show_path).unwrap();

    let auto_path = crate::autosave::autosave_path(&show_path);
    let mut crashed = base.clone();
    crashed.name = "Recovered Show".into();
    crashed.master = 0.77;
    crashed.save(&auto_path).unwrap();

    let t_old = SystemTime::UNIX_EPOCH + Duration::from_mins(28_333_335);
    let t_new = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_200);
    std::fs::File::options()
        .write(true)
        .open(&show_path)
        .unwrap()
        .set_modified(t_old)
        .unwrap();
    std::fs::File::options()
        .write(true)
        .open(&auto_path)
        .unwrap()
        .set_modified(t_new)
        .unwrap();

    let recovered_path = crate::autosave::recoverable(&show_path).unwrap();
    let recovered = lumap_core::project::Project::load(&recovered_path).unwrap();
    assert_eq!(recovered.name, "Recovered Show");
    assert!((recovered.master - 0.77).abs() < 1e-6);
    crate::autosave::discard(&show_path);
    assert_eq!(crate::autosave::recoverable(&show_path), None);

    let resume = crate::recover::Resume {
        project: Some(PathBuf::from("shows/demo.lumap.toml")),
        windows: vec!["left".into(), "right".into()],
        show: true,
        ..Default::default()
    };
    let orig: Vec<std::ffi::OsString> = vec!["--osc-port".into(), "9005".into()];
    let args = crate::recover::args(&orig, &resume, 2_000);
    assert_eq!(crate::recover::last(&args), Some(2_000));
    assert!(crate::recover::may(Some(1_900), 2_000));
    assert!(!crate::recover::may(Some(1_970), 2_000));
    assert!(args.iter().any(|a| a == "--resume-show"));

    let (mut sources, errs) = SourceSet::open(&base, dir.path());
    assert!(errs.is_empty(), "{errs:?}");
    sources.poll();
    let left_scene = Scene::build(&base, "left", &sources, DEFAULT_MESH_DENSITY).unwrap();
    let right_scene = Scene::build(&base, "right", &sources, DEFAULT_MESH_DENSITY).unwrap();
    let left_img = software::render_at(&left_scene, 96, 54);
    let right_img = software::render_at(&right_scene, 96, 54);
    assert!(left_img.as_raw().iter().any(|&b| b > 0));
    assert!(right_img.as_raw().iter().any(|&b| b > 0));
    assert_ne!(left_img.as_raw(), right_img.as_raw());
}
