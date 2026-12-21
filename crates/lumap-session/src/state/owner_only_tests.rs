//! A widget's file, folder or place is not a live value: the phone remote and network OSC are
//! refused through their real ways in (HTTP and UDP), and a cue an older show stored one in
//! still opens and runs without it.

use crate::state::Editor;
use lumap_control::web::RemoteRole;
use lumap_core::cues::Cue;
use lumap_core::params::ParamValue;
use lumap_core::project::{demo_project, Project, Source, SourceKind, WidgetConfig, WidgetKind};
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::{TcpStream, UdpSocket};
use std::time::{Duration, Instant};

const FILE: &str = "notes/todo.txt";
const SECRET: &str = "C:/Users/someone/.ssh/id_ed25519";

/// The demo show with a to-do widget reading `FILE`, and a weather widget for Lagos.
fn show() -> Project {
    let mut p = demo_project();
    let mut todo = WidgetConfig::preset(WidgetKind::TodoList);
    todo.path = FILE.into();
    let mut weather = WidgetConfig::preset(WidgetKind::WeatherLocal);
    weather.place = "Lagos".into();
    p.sources.push(Source {
        id: "todo".into(),
        kind: SourceKind::Widget(todo),
    });
    p.sources.push(Source {
        id: "weather".into(),
        kind: SourceKind::Widget(weather),
    });
    p
}

fn widget<'a>(e: &'a Editor, id: &str) -> &'a WidgetConfig {
    match &e.project.source(id).unwrap().kind {
        SourceKind::Widget(cfg) => cfg,
        other => panic!("{id} is not a widget: {other:?}"),
    }
}

/// `POST path` with `body` as `token`'s link: the status and the body.
fn post(addr: &str, path: &str, token: &str, body: &str) -> (u16, String) {
    let mut s = TcpStream::connect(addr).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    write!(
        s,
        "POST {path} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\nAuthorization: Bearer \
         {token}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    )
    .unwrap();
    let mut raw = Vec::new();
    s.read_to_end(&mut raw).unwrap();
    let raw = String::from_utf8_lossy(&raw).to_string();
    let status = raw
        .split_whitespace()
        .nth(1)
        .and_then(|c| c.parse().ok())
        .unwrap();
    let body = raw
        .split_once("\r\n\r\n")
        .map_or("", |(_, b)| b)
        .to_string();
    (status, body)
}

#[test]
fn a_show_operators_phone_cannot_point_a_widget_at_a_file_or_a_place() {
    let mut e = Editor::new(show(), None);
    let port = e.start_ephemeral_remote();
    let addr = format!("127.0.0.1:{port}");
    let show_link = e.remote.as_ref().unwrap().role_token(RemoteRole::Show);
    let owner_link = e.remote.as_ref().unwrap().token().to_string();
    for token in [&show_link, &owner_link] {
        let (status, body) = post(
            &addr,
            "/api/param",
            token,
            &format!(r#"{{"address":"/source/todo/path","value":"{SECRET}"}}"#),
        );
        assert_eq!(status, 403, "{body}");
        assert!(
            body.contains("only the owner at the computer can change it"),
            "{body}"
        );
        let (status, body) = post(
            &addr,
            "/api/param",
            token,
            r#"{"address":"/source/weather/place","value":"evil.example"}"#,
        );
        assert_eq!(status, 403, "{body}");
    }
    // The widget's words are still the show operator's to change.
    let (status, body) = post(
        &addr,
        "/api/param",
        &show_link,
        r#"{"address":"/source/todo/text","value":"[ ] Encore"}"#,
    );
    assert_eq!(status, 200, "{body}");
    e.poll_remote(1.0);
    assert_eq!(widget(&e, "todo").path, FILE);
    assert_eq!(widget(&e, "weather").place, "Lagos");
    assert_eq!(widget(&e, "todo").text, "[ ] Encore");
    assert!(
        !RemoteRole::Full.may_see("/source/todo/path"),
        "nor is it told"
    );
}

/// An OSC message of one string argument.
fn osc(address: &str, text: &str) -> Vec<u8> {
    fn pad(buf: &mut Vec<u8>, s: &str) {
        buf.extend_from_slice(s.as_bytes());
        buf.push(0);
        while !buf.len().is_multiple_of(4) {
            buf.push(0);
        }
    }
    let mut buf = Vec::new();
    pad(&mut buf, address);
    pad(&mut buf, ",s");
    pad(&mut buf, text);
    buf
}

#[test]
fn network_osc_cannot_point_a_widget_at_a_file_and_the_status_line_says_why() {
    let mut e = Editor::new(show(), None);
    let port = e.start_ephemeral_osc();
    let sender = UdpSocket::bind("127.0.0.1:0").unwrap();
    sender
        .send_to(&osc("/source/todo/path", SECRET), ("127.0.0.1", port))
        .unwrap();
    let said = lumap_core::project::owner_only_refusal("/source/todo/path");
    let start = Instant::now();
    while e.status != said && start.elapsed() < Duration::from_secs(5) {
        e.poll_osc();
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(widget(&e, "todo").path, FILE);
    assert_eq!(e.status, said);
    assert!(!e.dirty, "nothing in the show changed");
    // MIDI, rules, the assistant and the lab reach the project the same way, and are refused.
    let refused = e.dispatch(
        lumap_core::command::CommandEnvelope::new(
            lumap_core::command::Actor::Lab,
            lumap_core::command::Command::SetParam {
                address: "/source/weather/place".into(),
                value: ParamValue::Text("evil.example".into()),
            },
        ),
        1.0,
    );
    assert!(
        refused
            .as_ref()
            .is_err_and(|why| why.contains("names a file, a folder or a place")),
        "{refused:?}"
    );
    assert_eq!(widget(&e, "weather").place, "Lagos");
}

#[test]
fn a_cue_an_older_show_stored_a_widget_file_in_opens_and_runs_without_it() {
    let mut p = show();
    let mut values = BTreeMap::new();
    values.insert(
        "/source/todo/path".to_string(),
        ParamValue::Text(SECRET.into()),
    );
    values.insert("/show/master".to_string(), ParamValue::Number(0.5));
    p.cues.push(Cue {
        id: "old".into(),
        name: "Old cue".into(),
        fade_seconds: 0.0,
        follow_seconds: None,
        wait_for_go: false,
        role: None,
        values,
    });
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("old.lumap.toml");
    p.save(&file).unwrap();
    let opened = Project::load(&file).unwrap();
    assert!(
        opened.validate().iter().all(|i| !i.error),
        "{:?}",
        opened.validate()
    );
    let mut e = Editor::new(opened, None);
    assert!(e.cue_go(0, 0.0));
    e.tick_cues(0.1);
    assert_eq!(widget(&e, "todo").path, FILE);
    assert!(
        (e.project.master - 0.5).abs() < 1e-9,
        "the rest of the cue ran"
    );
    assert!(e.status.contains("Old cue"), "{}", e.status);
    assert!(e.status.contains("/source/todo/path"), "{}", e.status);
}
