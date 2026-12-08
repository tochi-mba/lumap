//! The lab without its server: a request submitted in-process gets the very bytes the HTTP
//! server sends for it, through the same router and the same core.

#![allow(clippy::unwrap_used)]

use super::{LabCore, LabRuntime};
use crate::editor::{Editor, LumapApp};
use eframe::egui;
use lumap_control::lab::{LabServer, Pending, Wire};
use lumap_core::project::demo_project;
use serde_json::json;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::{Duration, Instant};

/// What came back over HTTP.
#[derive(Debug)]
struct Answer {
    status: u16,
    content_type: String,
    body: Vec<u8>,
}

struct Rig {
    app: LumapApp,
    core: LabCore,
    runtime: LabRuntime,
    ctx: egui::Context,
}

impl Rig {
    fn new() -> Self {
        Self {
            app: crate::editor::ui_tests::app(Editor::new(demo_project(), None)),
            core: LabCore::default(),
            runtime: LabRuntime {
                server: LabServer::bind(0).unwrap(),
            },
            ctx: egui::Context::default(),
        }
    }

    /// Asks over HTTP and in-process; both reach the core in the same frame.
    fn both(&mut self, method: &str, path: &str, body: &str) -> (Answer, Wire) {
        let addr = self.runtime.server.addr();
        let token = self.runtime.server.token().to_owned();
        let (m, p, b) = (method.to_owned(), path.to_owned(), body.to_owned());
        let client = std::thread::spawn(move || {
            let server = Client { addr, token };
            server.call(&m, &p, &b)
        });
        // Wait until the HTTP request is queued for the app.
        let until = Instant::now() + Duration::from_secs(20);
        let mut fed: Vec<Pending> = Vec::new();
        while fed.is_empty() && !client.is_finished() && Instant::now() < until {
            fed = self.runtime.drain();
            std::thread::sleep(Duration::from_millis(5));
        }
        let local = self.core.inbox().submit(method, path, body.as_bytes());
        let mut wire = None;
        while Instant::now() < until {
            self.core.tick(
                &mut self.app,
                &self.ctx,
                Instant::now(),
                std::mem::take(&mut fed),
            );
            if wire.is_none() {
                wire = local
                    .try_recv()
                    .ok()
                    .map(lumap_control::lab::Reply::to_wire);
            }
            if wire.is_some() && client.is_finished() {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        (client.join().unwrap(), wire.unwrap())
    }
}

/// A client that needs no server handle on its thread.
struct Client {
    addr: std::net::SocketAddr,
    token: String,
}

impl Client {
    fn call(&self, method: &str, path: &str, body: &str) -> Answer {
        let mut stream = TcpStream::connect(self.addr).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(30)))
            .unwrap();
        write!(
            stream,
            "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nX-Lumap-Lab: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            self.addr.port(),
            self.token,
            body.len()
        )
        .unwrap();
        let mut raw = Vec::new();
        stream.read_to_end(&mut raw).unwrap();
        let split = raw.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
        let head = String::from_utf8_lossy(&raw[..split]).to_string();
        Answer {
            status: head.split_whitespace().nth(1).unwrap().parse().unwrap(),
            content_type: head
                .lines()
                .find_map(|l| l.strip_prefix("Content-Type: "))
                .unwrap_or_default()
                .to_owned(),
            body: raw[split + 4..].to_vec(),
        }
    }
}

fn same(answer: &Answer, wire: &Wire) {
    assert_eq!(answer.status, wire.status);
    assert_eq!(answer.content_type, wire.content_type);
    assert_eq!(
        String::from_utf8_lossy(&answer.body),
        String::from_utf8_lossy(&wire.body)
    );
}

#[test]
fn state_and_actions_answer_the_same_in_process_as_over_http() {
    let mut rig = Rig::new();
    let (answer, wire) = rig.both("GET", "/lab/state", "");
    same(&answer, &wire);
    assert_eq!(wire.status, 200);
    assert!(
        wire.json().unwrap().get("outputs").is_some(),
        "{:?}",
        wire.json()
    );
    let acts = json!([
        {"do": "step", "step": 2},
        {"do": "select", "what": "surface", "id": "no-such-surface"},
    ])
    .to_string();
    let (answer, wire) = rig.both("POST", "/lab/act", &acts);
    same(&answer, &wire);
    let results = &wire.json().unwrap()["results"];
    assert_eq!(results[0]["ok"], true, "{results}");
    assert_eq!(results[1]["ok"], false, "{results}");
    // A refusal from the router, and a bad body.
    let (answer, wire) = rig.both("GET", "/lab/nowhere", "");
    same(&answer, &wire);
    assert_eq!(wire.status, 404);
    let (answer, wire) = rig.both("POST", "/lab/vision/snap", "{\"projector\": 1}");
    same(&answer, &wire);
    assert_eq!(wire.status, 400);
}

#[test]
fn a_closeup_is_refused_the_same_way_while_a_check_has_the_wall() {
    let mut rig = Rig::new();
    let output = rig.app.editor.project.outputs[0].id.clone();
    rig.app.editor.open_outputs.push(output.clone());
    rig.app
        .editor
        .scans
        .put(crate::editor::wall::tests::leaning_scan(&output));
    // The check starts: it holds the wall until it ends.
    let (pending, _check) = Pending::new(lumap_control::lab::LabRequest::ProjectorCheck {
        projector: output.clone(),
    });
    rig.core
        .handle(&mut rig.app, &rig.ctx, pending, Instant::now());
    assert!(rig.core.checking_the_wall());
    let body = json!({"projector": output, "box": [0, 0, 64, 64]}).to_string();
    let (answer, wire) = rig.both("POST", "/lab/closeup", &body);
    same(&answer, &wire);
    assert_eq!(wire.status, 409);
    assert_eq!(wire.json().unwrap()["error"], super::CHECKING);
}

#[test]
fn without_the_server_the_core_still_answers() {
    let mut app = crate::editor::ui_tests::app(Editor::new(demo_project(), None));
    let mut core = LabCore::default();
    let ctx = egui::Context::default();
    let inbox = core.inbox();
    // Ping is answered at once, before any frame.
    let ping = inbox
        .submit("GET", "/lab/ping", b"")
        .recv()
        .unwrap()
        .to_wire();
    assert_eq!(ping.json().unwrap()["since_drain_ms"], json!(null));
    let tree = inbox.submit("GET", "/lab/ui/tree", b"");
    let state = inbox.submit("GET", "/lab/state", b"");
    // From another thread too.
    let elsewhere = {
        let inbox = inbox.clone();
        std::thread::spawn(move || inbox.submit("GET", "/lab/camera.json", b""))
            .join()
            .unwrap()
    };
    core.tick(&mut app, &ctx, Instant::now(), Vec::new());
    let tree = tree.recv().unwrap().to_wire();
    assert_eq!(tree.status, 409, "no widget plugin without --lab");
    assert!(!tree.is_png() && tree.framing.is_none());
    assert_eq!(state.recv().unwrap().to_wire().status, 200);
    assert_eq!(elsewhere.recv().unwrap().to_wire().status, 200);
    let ping = inbox
        .submit("GET", "/lab/ping", b"")
        .recv()
        .unwrap()
        .to_wire();
    assert!(ping.json().unwrap()["since_drain_ms"].is_u64());
    // A PNG comes back as its bytes.
    let png = lumap_control::lab::Reply::Png(vec![137, 80, 78, 71]).to_wire();
    assert!(png.is_png() && png.json().is_none());
    assert_eq!(png.body, vec![137, 80, 78, 71]);
}

#[test]
fn the_vision_routes_answer_in_process() {
    let mut app = crate::editor::ui_tests::app(Editor::new(demo_project(), None));
    let output = app.editor.project.outputs[0].id.clone();
    app.editor
        .scans
        .put(crate::editor::wall::tests::leaning_scan(&output));
    let mut core = LabCore::default();
    let inbox = core.inbox();
    let to = json!({"projector": output, "points": [[80, 45]]}).to_string();
    let to = inbox.submit("POST", "/lab/vision/to_projector", to.as_bytes());
    let snap = json!({"projector": output, "points": [[50, 20], [110, 20], [80, 70]]});
    let snap = inbox.submit("POST", "/lab/vision/snap", snap.to_string().as_bytes());
    core.tick(
        &mut app,
        &egui::Context::default(),
        Instant::now(),
        Vec::new(),
    );
    let to = to.recv().unwrap().to_wire();
    assert_eq!(to.status, 200, "{:?}", to.json());
    assert_eq!(to.json().unwrap()["points"].as_array().unwrap().len(), 1);
    let snap = snap
        .recv_timeout(Duration::from_secs(60))
        .unwrap()
        .to_wire();
    assert_eq!(snap.status, 200, "{:?}", snap.json());
    assert!(snap.json().unwrap()["rms"].is_number());
}
