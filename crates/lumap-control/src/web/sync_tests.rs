//! The phone remote's live sync, its role links and its slim state, over real sockets.

#![allow(clippy::unwrap_used)]

use super::*;
use serde_json::{json, Value};
use std::io::Write;
use std::net::TcpStream;

#[path = "phones_owner_tests.rs"]
mod phones_owner_tests;

fn local(server: &RemoteServer) -> SocketAddr {
    SocketAddr::from(([127, 0, 0, 1], server.addr().port()))
}

/// The longest a test waits for anything from the server, all reads together. A fault in the
/// server fails the test in seconds, saying what arrived, and never holds CI.
const READ_DEADLINE: Duration = Duration::from_secs(20);

/// Everything `s` sends until it closes, or a panic naming `what` and what had arrived when
/// [`READ_DEADLINE`] passes, however the bytes trickle.
fn read_all(s: &mut TcpStream, what: &str) -> Vec<u8> {
    let end = Instant::now() + READ_DEADLINE;
    let mut raw = Vec::new();
    let mut buf = [0u8; 8192];
    loop {
        let left = end.saturating_duration_since(Instant::now());
        assert!(
            !left.is_zero(),
            "{what}: no end after {READ_DEADLINE:?}; got {:?}",
            String::from_utf8_lossy(&raw)
        );
        s.set_read_timeout(Some(left)).unwrap();
        match s.read(&mut buf) {
            Ok(0) => return raw,
            Ok(n) => raw.extend_from_slice(&buf[..n]),
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e) => panic!(
                "{what}: {e} after {:?}; got {:?}",
                READ_DEADLINE.saturating_sub(left),
                String::from_utf8_lossy(&raw)
            ),
        }
    }
}

/// One request, read to the end: status, head and body.
fn http(
    addr: SocketAddr,
    method: &str,
    path: &str,
    headers: &str,
    body: &str,
) -> (u16, String, String) {
    let mut s = TcpStream::connect(addr).unwrap();
    s.set_write_timeout(Some(READ_DEADLINE)).unwrap();
    write!(
        s,
        "{method} {path} HTTP/1.1\r\nHost: {addr}\r\n{headers}Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .unwrap();
    let raw = read_all(&mut s, &format!("the answer to {method} {path}"));
    let split = raw
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .unwrap_or(raw.len());
    let head = String::from_utf8_lossy(&raw[..split]).into_owned();
    let mut rest = raw.get(split + 4..).unwrap_or_default().to_vec();
    // tiny_http sends anything large in chunks.
    if head
        .to_ascii_lowercase()
        .contains("transfer-encoding: chunked")
    {
        rest = dechunk(&rest);
    }
    let status: u16 = head.split_whitespace().nth(1).unwrap().parse().unwrap();
    (status, head, String::from_utf8(rest).unwrap())
}

/// The body of a chunked response, put back together.
fn dechunk(mut rest: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    while let Some(line_end) = rest.windows(2).position(|w| w == b"\r\n") {
        let size = std::str::from_utf8(&rest[..line_end]).unwrap();
        let size = usize::from_str_radix(size.split(';').next().unwrap().trim(), 16).unwrap();
        if size == 0 {
            break;
        }
        let start = line_end + 2;
        out.extend_from_slice(&rest[start..start + size]);
        rest = &rest[start + size + 2..];
    }
    out
}

#[test]
fn a_chunked_body_is_put_back_together() {
    assert_eq!(
        dechunk(b"5\r\nhello\r\n1;x=y\r\n \r\n6\r\nremote\r\n0\r\n\r\n"),
        b"hello remote"
    );
    assert_eq!(dechunk(b"0\r\n\r\n"), b"");
}

fn bearer(token: &str) -> String {
    format!("Authorization: Bearer {token}\r\n")
}

/// An open event stream, read a piece at a time.
struct Events {
    sock: TcpStream,
    seen: String,
    from: usize,
}

impl Events {
    fn open(addr: SocketAddr, path: &str, headers: &str) -> Self {
        let mut sock = TcpStream::connect(addr).unwrap();
        sock.set_read_timeout(Some(READ_DEADLINE)).unwrap();
        sock.set_write_timeout(Some(READ_DEADLINE)).unwrap();
        write!(
            sock,
            "GET {path} HTTP/1.1\r\nHost: {addr}\r\nAccept: text/event-stream\r\n{headers}Connection: close\r\n\r\n"
        )
        .unwrap();
        Self {
            sock,
            seen: String::new(),
            from: 0,
        }
    }

    /// Reads on until `needle` has arrived after everything matched before, and returns what
    /// arrived since then, up to and including it. Gives up after [`READ_DEADLINE`] in all:
    /// a stream's pings every few seconds would otherwise keep a per-read timeout from ever
    /// firing, and a wait for an event that never comes would hold CI for ever.
    fn until(&mut self, needle: &str) -> String {
        let deadline = Instant::now() + READ_DEADLINE;
        loop {
            if let Some(at) = self.seen[self.from..].find(needle) {
                let end = self.from + at + needle.len();
                let piece = self.seen[self.from..end].to_string();
                self.from = end;
                return piece;
            }
            let left = deadline.saturating_duration_since(Instant::now());
            assert!(
                !left.is_zero(),
                "{needle:?} did not come in {READ_DEADLINE:?}; since the last match got {:?}",
                &self.seen[self.from..]
            );
            self.sock.set_read_timeout(Some(left)).unwrap();
            let mut buf = [0u8; 4096];
            let n = self
                .sock
                .read(&mut buf)
                .unwrap_or_else(|e| panic!("waiting for {needle:?}: {e}; got {:?}", self.seen));
            assert!(n > 0, "the stream ended before {needle:?}: {:?}", self.seen);
            self.seen.push_str(&String::from_utf8_lossy(&buf[..n]));
        }
    }

    /// Skips to the next `name` event (pings may come first on a slow machine) and returns
    /// its data.
    fn event(&mut self, name: &str) -> Value {
        self.until(&format!("event: {name}\ndata: "));
        let data = self.until("\n\n");
        serde_json::from_str(data.trim()).unwrap_or_else(|e| panic!("{name}: {e}: {data:?}"))
    }
}

fn show(name: &str, master: f64) -> RemoteState {
    let mut state = RemoteState {
        name: name.into(),
        ..RemoteState::default()
    };
    state
        .params
        .insert("/show/master".into(), ParamValue::Number(master));
    state
        .params
        .insert("/show/blackout".into(), ParamValue::Bool(false));
    state.cues.push(RemoteCue {
        id: "c1".into(),
        name: "Opening".into(),
        fade: 2.0,
    });
    state
}

#[test]
fn the_event_stream_pushes_changes_live() {
    let server = RemoteServer::bind(0).unwrap();
    let addr = local(&server);
    server.publish(show("Live", 1.0));
    let token = server.token().to_string();

    // No token, no stream.
    assert_eq!(http(addr, "GET", "/api/v1/events", "", "").0, 401);

    let mut events = Events::open(addr, "/api/v1/events", &bearer(&token));
    let head = events.until("\r\n\r\n");
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    assert!(head.contains("text/event-stream"));
    let first = events.event("state");
    assert_eq!(first["name"], "Live");
    assert_eq!(first["role"], "full");
    assert_eq!(first["params"]["/show/master"], 1.0);
    assert_eq!(first["cues"][0]["name"], "Opening");
    assert_eq!(server.connected(), 1);

    // The phone moves the master: the POST becomes a command, the app applies it and
    // publishes, and the stream says what changed and nothing else.
    let (status, _, _) = http(
        addr,
        "POST",
        "/api/param",
        &bearer(&token),
        r#"{"address":"/show/master","value":0.25}"#,
    );
    assert_eq!(status, 200);
    let mut commands = Vec::new();
    for _ in 0..200 {
        commands.extend(server.drain());
        if !commands.is_empty() {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(
        matches!(commands.as_slice(), [RemoteCommand::Param(p)] if p.value == ParamValue::Number(0.25)),
        "{commands:?}"
    );
    server.publish(show("Live", 0.25));
    assert_eq!(
        events.event("patch"),
        json!({ "params": { "/show/master": 0.25 } })
    );

    // Publishing the same thing again says nothing; the next real change is the next event.
    server.publish(show("Live", 0.25));
    let mut dark = show("Live", 0.25);
    dark.params
        .insert("/show/blackout".into(), ParamValue::Bool(true));
    dark.current = Some(0);
    server.publish(dark);
    assert_eq!(
        events.event("patch"),
        json!({ "params": { "/show/blackout": true }, "set": { "current": 0 } })
    );

    // Stopping the remote tells the page so, then ends the stream.
    drop(server);
    let rest = events.until("event: bye");
    assert!(!rest.contains("event: patch"), "{rest}");
    assert_eq!(
        events.seen.matches("event: state").count(),
        1,
        "the state once"
    );
}

#[test]
fn a_stream_is_held_to_its_role_and_resumes_the_assistant_feed() {
    let server = RemoteServer::bind(0).unwrap();
    let addr = local(&server);
    let mut state = show("Roles", 1.0);
    state.game = Some(RemoteGame {
        active: true,
        ..RemoteGame::default()
    });
    state.assistant = Some(json!({
        "running": false,
        "latest_seq": 2,
        "events": [
            { "seq": 1, "kind": "prompt", "title": "Asked", "detail": "First" },
            { "seq": 2, "kind": "done", "title": "Done", "detail": "Second" }
        ],
    }));
    server.publish(state);

    // A guest's stream: its role, the game, no cues, no assistant.
    let guest = server.role_token(RemoteRole::Guest);
    let mut events = Events::open(addr, "/api/v1/events?role=full", &bearer(&guest));
    let first = events.event("state");
    assert_eq!(first["role"], "guest");
    assert_eq!(first["cues"], json!([]));
    assert_eq!(first["assistant"], Value::Null);
    assert_eq!(first["game"]["active"], true);
    assert_eq!(first["params"], json!({ "/show/blackout": false }));

    // The full role resumes the assistant's feed after the step it already has.
    let path = "/api/v1/events?ask_since=1";
    let mut events = Events::open(addr, path, &bearer(server.token()));
    let state = events.event("state");
    assert_eq!(state["assistant"]["latest_seq"], 2);
    assert_eq!(
        state["assistant"].get("events"),
        None,
        "no history in the state"
    );
    let ask = events.event("ask");
    assert_eq!(ask["reset"], false);
    assert_eq!(ask["latest_seq"], 2);
    assert_eq!(ask["events"].as_array().map(Vec::len), Some(1));
    assert_eq!(ask["events"][0]["detail"], "Second");
    assert!(!events.seen.contains("First"), "{}", events.seen);
}

#[test]
fn a_role_link_sets_its_cookie_and_the_server_holds_it_to_the_role() {
    let server = RemoteServer::bind(0).unwrap();
    let addr = local(&server);
    server.publish(show("Roles", 1.0));
    let guest = server.role_token(RemoteRole::Guest);
    assert_ne!(guest, server.token());

    // Opening the link sets the guest's cookie, whatever role the link says it is.
    let (status, head, page) = http(addr, "GET", &format!("/?token={guest}&role=full"), "", "");
    assert_eq!(status, 200);
    assert!(page.contains("<title>lumap remote"));
    let cookie = head
        .lines()
        .find(|l| l.to_ascii_lowercase().starts_with("set-cookie:"))
        .unwrap()
        .split_once(':')
        .unwrap()
        .1
        .split(';')
        .next()
        .unwrap()
        .trim()
        .to_string();
    assert!(cookie.ends_with(&guest), "{cookie}");
    assert!(head.contains("HttpOnly") && head.contains("SameSite=Strict"));
    let as_guest = format!("Cookie: {cookie}\r\n");

    let (status, _, body) = http(addr, "GET", "/api/state", &as_guest, "");
    assert_eq!(status, 200);
    let state: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(state["role"], "guest");
    assert_eq!(state["cues"], json!([]));
    assert_eq!(state["params"], json!({ "/show/blackout": false }));

    // What a guest may do goes through; everything else is refused and changes nothing.
    let allowed = [
        (
            "/api/param",
            r##"{"address":"/lightbar/rgb","value":"#ff8800"}"##,
        ),
        ("/api/game/input", r#"{"launch":true}"#),
        (
            "/api/param",
            r#"{"address":"/game/difficulty","value":"arcade"}"#,
        ),
    ];
    for (path, body) in allowed {
        assert_eq!(http(addr, "POST", path, &as_guest, body).0, 200, "{path}");
    }
    let refused = [
        ("/api/param", r#"{"address":"/show/blackout","value":true}"#),
        ("/api/param", r#"{"address":"/show/master","value":0}"#),
        (
            "/api/param",
            r#"{"address":"/game/vibration","value":false}"#,
        ),
        ("/api/cue/go", "{}"),
        ("/api/cue/stop", "{}"),
        ("/api/notify", r#"{"topic":"alert","title":"Hi"}"#),
        ("/api/ambient/style_pack", r#"{"pack":"neon"}"#),
        (
            "/api/room/edge",
            r#"{"projector":"left","id":"ledge-1","on":true}"#,
        ),
        ("/api/companion/say", r#"{"text":"hello"}"#),
        (
            "/api/companion/mcp",
            r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#,
        ),
        ("/remote/ask", r#"{"prompt":"Do something expensive"}"#),
        ("/remote/assistant/undo", "{}"),
    ];
    for (path, body) in refused {
        let (status, _, text) = http(addr, "POST", path, &as_guest, body);
        assert_eq!(status, 403, "{path}: {text}");
    }
    for path in [
        "/remote/assistant",
        "/api/companion",
        "/api/companion/view.png",
        "/api/anything",
    ] {
        assert_eq!(http(addr, "GET", path, &as_guest, "").0, 403, "{path}");
    }
    // A request the role may make is still checked: nonsense is 400, not 403 and not 200.
    assert_eq!(http(addr, "POST", "/api/param", &as_guest, "junk").0, 400);

    let mut commands = Vec::new();
    for _ in 0..50 {
        commands.extend(server.drain());
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(commands.len(), 3, "{commands:?}");
    // Each carries its party (RemoteCommand::OfParty), so one sent before Party's over is dropped.
    let stamped = |c: &RemoteCommand| matches!(c, RemoteCommand::OfParty { .. });
    assert!(commands.iter().all(stamped), "{commands:?}");
    let commands: Vec<_> = commands.iter().map(|c| c.without_party().clone()).collect();
    assert!(
        matches!(&commands[0], RemoteCommand::Param(p) if p.address.to_string() == "/lightbar/rgb")
    );
    assert!(matches!(
        &commands[1],
        RemoteCommand::GameInput { launch: true, .. }
    ));
    assert!(matches!(
        &commands[2],
        RemoteCommand::Param(p) if p.address.to_string() == "/game/difficulty"
            && p.value == ParamValue::Text("arcade".into())
    ));
}

#[test]
fn pairing_with_a_token_gives_its_role_and_the_pin_gives_everything() {
    let server = RemoteServer::bind(0).unwrap();
    let addr = local(&server);
    let show_token = server.role_token(RemoteRole::Show);
    let (status, head, body) = http(
        addr,
        "POST",
        "/api/pair",
        "",
        &json!({ "token": show_token }).to_string(),
    );
    assert_eq!(status, 200);
    assert_eq!(body, r#"{"ok":true,"role":"show"}"#);
    assert!(
        head.contains(&format!("lumap_session={show_token}")),
        "{head}"
    );

    let (status, head, body) = http(
        addr,
        "POST",
        "/api/pair",
        "",
        &json!({ "pin": server.pin() }).to_string(),
    );
    assert_eq!(status, 200);
    assert_eq!(body, r#"{"ok":true,"role":"full"}"#);
    assert!(head.contains(&format!("lumap_session={}", server.token())));

    let (status, _, _) = http(addr, "POST", "/api/pair", "", r#"{"token":"wrong"}"#);
    assert_eq!(status, 401);
    for role in RemoteRole::ALL {
        assert_eq!(server.role_token(role).len(), 32);
    }
}

#[test]
fn a_guest_link_does_not_help_anyone_guess_the_pin() {
    let server = RemoteServer::bind(0).unwrap();
    let addr = local(&server);
    let guest = server.role_token(RemoteRole::Guest);
    let wrong = if server.pin() == "000000" {
        "000001"
    } else {
        "000000"
    };
    let pair = |body: Value| http(addr, "POST", "/api/pair", "", &body.to_string()).0;
    for _ in 0..5 {
        // The right token beside a wrong PIN is a wrong PIN, and a pairing of the guest's own
        // in between does not start the count again.
        assert_eq!(pair(json!({ "pin": wrong, "token": guest })), 401);
        assert_eq!(pair(json!({ "token": guest })), 200);
    }
    assert_eq!(pair(json!({ "pin": wrong, "token": guest })), 429);
    assert_eq!(pair(json!({ "pin": server.pin() })), 429);
}

#[test]
fn the_pages_files_are_served_to_anyone_and_always_checked_again() {
    let server = RemoteServer::bind(0).unwrap();
    let addr = local(&server);
    for (path, mime, marker) in [
        ("/", "text/html", "<title>lumap remote</title>"),
        ("/index.html", "text/html", "/remote.css"),
        ("/remote.css", "text/css", "--signal"),
        ("/remote.js", "text/javascript", "/api/v1/events"),
        (
            "/remote-companion.js",
            "text/javascript",
            "/api/companion/move",
        ),
        ("/remote-live.js", "text/javascript", "function showField"),
        ("/remote-link.js", "text/javascript", "/api/pair"),
        (
            "/remote-invite.js",
            "text/javascript",
            "/api/phones/invite/redeem",
        ),
        ("/remote-show.js", "text/javascript", "/api/cue/go"),
        ("/remote-play.js", "text/javascript", "/api/game/input"),
        ("/remote-ask.js", "text/javascript", "/remote/ask"),
        ("/remote-terms.js", "text/javascript", "/remote-terms.json"),
        ("/remote-terms.json", "application/json", "\"says\""),
        (
            "/manifest.webmanifest",
            "application/manifest+json",
            "lumap remote",
        ),
        ("/icon.svg", "image/svg+xml", "<svg"),
    ] {
        let (status, head, body) = http(addr, "GET", path, "", "");
        assert_eq!(status, 200, "{path}");
        let head = head.to_ascii_lowercase();
        assert!(
            head.contains(&format!("content-type: {mime}")),
            "{path}: {head}"
        );
        assert!(head.contains("cache-control: no-cache"), "{path}: {head}");
        assert!(
            !head.contains("set-cookie"),
            "{path} sets a cookie for no token"
        );
        assert!(body.contains(marker), "{path} lacks {marker}");
        assert_eq!(
            static_asset(path).map(|(_, text)| text),
            Some(body.as_str())
        );
    }
    assert_eq!(static_asset("/remote.map"), None);
    // The page loads its files by these very names, and the manifest is real JSON.
    for name in [
        "/remote.css",
        "/remote.js",
        "/remote-live.js",
        "/remote-link.js",
        "/remote-invite.js",
        "/remote-show.js",
        "/remote-companion.js",
        "/remote-play.js",
        "/remote-window.js",
        "/remote-ask.js",
        "/remote-terms.js",
        "/manifest.webmanifest",
        "/icon.svg",
    ] {
        assert!(
            PAGE.contains(&format!("\"{name}\"")),
            "the page never loads {name}"
        );
    }
    let manifest: Value = serde_json::from_str(PAGE_MANIFEST).unwrap();
    assert_eq!(manifest["display"], "standalone");
    assert_eq!(manifest["icons"][0]["src"], "/icon.svg");
    // A wrong token on the page's address sets nothing.
    let (status, head, _) = http(addr, "GET", "/?token=wrong", "", "");
    assert_eq!(status, 200);
    assert!(!head.to_ascii_lowercase().contains("set-cookie"));
}

#[test]
fn the_state_is_slim_and_each_role_gets_its_own() {
    let mut state = show("Slim", 0.5);
    state.companion = Some(json!({ "enabled": true, "mood": "happy", "safe_spots": [[0.5, 0.5]] }));
    state.companion_zones = Some(json!({ "surfaces": ["wall"], "dead_zones": [] }));
    state.companion_events =
        Some(json!({ "latest_seq": 1, "events": [{ "seq": 1, "kind": "person_entered" }] }));
    state.assistant = Some(json!({
        "running": true,
        "latest_seq": 1,
        "events": [{ "seq": 1, "kind": "step", "title": "Sixty-four of these", "detail": "" }],
    }));
    let (status, mime, body) = route("GET", "/api/state", "", &state);
    assert_eq!((status, mime), (200, "application/json"));
    for bloat in [
        "companion_zones",
        "companion_events",
        "person_entered",
        "safe_spots",
        "Sixty-four of these",
    ] {
        assert!(!body.contains(bloat), "/api/state still carries {bloat}");
    }
    let full: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(full["role"], "full");
    assert_eq!(full["assistant"]["running"], true);
    assert_eq!(full["companion"]["mood"], "happy");
    assert_eq!(full["cues"][0]["name"], "Opening");
    // The routes that own that data still serve it.
    assert!(route("GET", "/api/companion/zones", "", &state)
        .2
        .contains("wall"));
    assert!(route("GET", "/api/companion/events", "", &state)
        .2
        .contains("person_entered"));
    assert!(route("GET", "/remote/assistant", "", &state)
        .2
        .contains("Sixty-four"));
    // It still reads back as a state, for anything that parses it.
    let back: RemoteState = serde_json::from_str(&body).unwrap();
    assert_eq!(back.name, "Slim");
    assert_eq!(back.cues.len(), 1);

    let as_role = |role: RemoteRole, method: &str, path: &str, body: &str| {
        parse_request_as(role, method, path, body, &state)
    };
    let game: Value =
        serde_json::from_str(&as_role(RemoteRole::Game, "GET", "/api/state", "").body).unwrap();
    assert_eq!(game["role"], "game");
    assert_eq!(game["cues"], json!([]));
    assert_eq!(game["companion"], Value::Null);
    let master = r#"{"address":"/show/master","value":0.1}"#;
    assert_eq!(
        as_role(RemoteRole::Game, "POST", "/api/param", master).status,
        403
    );
    assert_eq!(
        as_role(RemoteRole::Room, "POST", "/api/param", master).status,
        403
    );
    let ok = as_role(RemoteRole::Show, "POST", "/api/param", master);
    assert_eq!((ok.status, ok.commands.len()), (200, 1));
    let go = as_role(RemoteRole::Show, "POST", "/api/cue/go", "");
    assert_eq!(go.commands, vec![RemoteCommand::CueGo(None)]);
    let refused = as_role(RemoteRole::Room, "POST", "/api/cue/go", "");
    assert_eq!((refused.status, refused.commands.len()), (403, 0));
    assert!(refused.body.contains("not allowed"));
    assert_eq!(as_role(RemoteRole::Game, "GET", "/nope", "").status, 403);
    assert_eq!(as_role(RemoteRole::Full, "GET", "/nope", "").status, 404);
    assert_eq!(
        as_role(RemoteRole::Game, "GET", "/remote.js", "").status,
        200
    );
    assert_eq!(
        as_role(RemoteRole::Guest, "POST", "/api/param", "junk").status,
        400
    );
    assert_eq!(
        commands("POST", "/remote/assistant/undo", "{}"),
        vec![RemoteCommand::AssistantUndo]
    );
}

#[test]
fn a_preview_the_editor_has_not_answered_holds_up_no_other_request() {
    let server = RemoteServer::bind(0).unwrap();
    let addr = local(&server);
    server.publish(show("Busy", 1.0));
    let auth = bearer(server.token());
    let call = r#"{"jsonrpc":"2.0","id":9,"method":"tools/call","params":{"name":"lumap_preview","arguments":{"command":{"cmd":"toggle_blackout"}}}}"#;
    let waiting = {
        let ai = bearer(&server.mcp_token(crate::mcp::McpProfile::Show));
        std::thread::spawn(move || http(addr, "POST", "/api/companion/mcp", &ai, call))
    };
    // The preview reaches the editor's queue, and the editor (this test) sits on it.
    let mut held = None;
    for _ in 0..200 {
        if let Some(RemoteCommand::Preview(req)) = server.drain().into_iter().next() {
            held = Some(req);
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    let held = held.unwrap();

    // Meanwhile a phone still gets its state at once.
    let asked = Instant::now();
    let (status, _, body) = http(addr, "GET", "/api/state", &auth, "");
    assert_eq!(status, 200, "{body}");
    assert!(body.contains("Busy"));
    assert!(
        asked.elapsed() < Duration::from_secs(1),
        "waited {:?} behind the preview",
        asked.elapsed()
    );
    assert!(!waiting.is_finished(), "the preview is still waiting");

    // The editor answers, and the preview's own request gets that answer.
    held.reply(json!({"ok": true, "diff": [], "ghost": []}));
    let (status, _, text) = waiting.join().unwrap();
    assert_eq!(status, 200, "{text}");
    let answer: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(answer["id"], 9);
    assert!(answer["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .contains("\"ghost\""));
}

#[test]
fn slow_upload_does_not_delay_go_or_shutdown() {
    let server = RemoteServer::bind(0).unwrap();
    let addr = local(&server);
    let (tx, rx) = channel();
    server.wake.attach(|| {
        Box::new(move || {
            let _ = tx.send(());
        })
    });
    let mut stalled = TcpStream::connect(addr).unwrap();
    write!(stalled, "POST /api/param HTTP/1.1\r\nHost: {addr}\r\nAuthorization: Bearer {}\r\nContent-Type: application/json\r\nContent-Length: 2048\r\n\r\n{{",server.token()).unwrap();
    let start = Instant::now();
    let headers = format!("Authorization: Bearer {}\r\n", server.token());
    assert_eq!(http(addr, "POST", "/api/cue/go", &headers, "{}").0, 200);
    rx.recv_timeout(Duration::from_secs(1)).unwrap();
    assert_eq!(server.drain().len(), 1);
    assert!(start.elapsed() < Duration::from_secs(2));
    let stopping = Instant::now();
    drop(server);
    assert!(stopping.elapsed() < Duration::from_millis(200));
    drop(stalled);
}

#[test]
fn pairing_delays_are_local_and_rotation_invalidates_the_old_pin() {
    let auth = RemoteAuth::new();
    let original = auth.pin();
    let now = Instant::now();
    let phone = [192, 0, 2, 1].into();
    let owner = [192, 0, 2, 2].into();
    for _ in 0..5 {
        assert_eq!(auth.pair_pin(phone, "bad", now), Ok(false));
    }
    assert!(auth.pair_pin(phone, &original, now).is_err());
    assert_eq!(auth.pair_pin(owner, &original, now), Ok(true));
    let later = now + Duration::from_secs(31);
    for _ in 0..5 {
        assert_eq!(auth.pair_pin(phone, "bad", later), Ok(false));
    }
    let current = auth.pin();
    assert_ne!(original, current);
    assert!(auth
        .pair_pin(phone, &current, later + Duration::from_secs(31))
        .is_err());
    assert_eq!(auth.pair_pin(owner, &original, later), Ok(false));
    assert_eq!(auth.pair_pin(owner, &current, later), Ok(true));
}

#[test]
fn ten_failures_across_different_phones_rotate_the_pin_without_false_cooldown() {
    let auth = RemoteAuth::new();
    let original = auth.pin();
    let now = Instant::now();
    let phone_a = [192, 0, 2, 10].into();
    let phone_b = [192, 0, 2, 11].into();
    let phone_c = [192, 0, 2, 12].into();
    for _ in 0..4 {
        assert_eq!(auth.pair_pin(phone_a, "wrong", now), Ok(false));
    }
    // 4 failures must not trigger the 5-failure cooldown; phone_a is NOT blocked yet.
    for _ in 0..5 {
        assert_eq!(auth.pair_pin(phone_b, "wrong", now), Ok(false));
    }
    assert_eq!(auth.pair_pin(phone_c, "wrong", now), Ok(false));
    let rotated = auth.pin();
    assert_ne!(original, rotated);
    // phone_a can immediately pair with the new PIN because it only had 4 failures.
    assert_eq!(auth.pair_pin(phone_a, &rotated, now), Ok(true));
    // phone_b reached 5 failures so it is still cooled down.
    assert!(auth.pair_pin(phone_b, &rotated, now).is_err());
}

#[test]
fn chunked_transfer_encoding_post_does_not_stall_workers_or_shutdown() {
    let server = RemoteServer::bind(0).unwrap();
    let addr = local(&server);
    let mut stalled = TcpStream::connect(addr).unwrap();
    write!(
        stalled,
        "POST /api/param HTTP/1.1\r\nHost: {addr}\r\nAuthorization: Bearer {}\r\nContent-Type: application/json\r\nTransfer-Encoding: chunked\r\n\r\n5\r\n",
        server.token()
    )
    .unwrap();
    let start = Instant::now();
    let headers = format!("Authorization: Bearer {}\r\n", server.token());
    assert_eq!(http(addr, "POST", "/api/cue/go", &headers, "{}").0, 200);
    assert!(start.elapsed() < Duration::from_secs(1));
    let stopping = Instant::now();
    drop(server);
    assert!(stopping.elapsed() < Duration::from_millis(200));
    drop(stalled);
}

#[test]
fn tls_relay_header_roundtrips_ipv4_and_ipv6() {
    let v4: std::net::IpAddr = [192, 168, 1, 77].into();
    let v6: std::net::IpAddr = [0xfe80, 0, 0, 0, 1, 2, 3, 4].into();
    assert_eq!(
        intake::decode_relay_header(&intake::encode_relay_header(v4)),
        Some(v4)
    );
    assert_eq!(
        intake::decode_relay_header(&intake::encode_relay_header(v6)),
        Some(v6)
    );
    let mut bad = intake::encode_relay_header(v4);
    bad[0] = b'X';
    assert_eq!(intake::decode_relay_header(&bad), None);
}

#[test]
fn unauthenticated_stalled_upload_returns_401_drops_socket_and_never_delays_go_or_shutdown() {
    let server = RemoteServer::bind(0).unwrap();
    let addr = local(&server);
    let (tx, rx) = channel();
    server.wake.attach(|| {
        Box::new(move || {
            let _ = tx.send(());
        })
    });
    let mut stalled = TcpStream::connect(addr).unwrap();
    stalled
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
    write!(
        stalled,
        "POST /api/param HTTP/1.1\r\nHost: {addr}\r\nContent-Type: application/json\r\nContent-Length: 2048\r\n\r\n{{"
    )
    .unwrap();

    // Unauthenticated 2 KB stalled body receives 401 and has its socket closed immediately.
    let mut raw = Vec::new();
    let replied_in = Instant::now();
    stalled.read_to_end(&mut raw).unwrap();
    assert!(
        replied_in.elapsed() < Duration::from_secs(2),
        "401 + socket drop took {:?}",
        replied_in.elapsed()
    );
    let text = String::from_utf8_lossy(&raw);
    assert!(text.starts_with("HTTP/1.1 401"), "{text}");

    // Another phone's GO lands without delay, and Drop returns in under 200 ms even with an
    // authenticated stalled socket open.
    let mut auth_stalled = TcpStream::connect(addr).unwrap();
    write!(
        auth_stalled,
        "POST /api/param HTTP/1.1\r\nHost: {addr}\r\nAuthorization: Bearer {}\r\nContent-Type: application/json\r\nContent-Length: 2048\r\n\r\n{{",
        server.token()
    )
    .unwrap();
    let start = Instant::now();
    assert_eq!(
        http(addr, "POST", "/api/cue/go", &bearer(server.token()), "{}").0,
        200
    );
    rx.recv_timeout(Duration::from_secs(1)).unwrap();
    assert_eq!(server.drain().len(), 1);
    assert!(start.elapsed() < Duration::from_secs(2));
    let stopping = Instant::now();
    drop(server);
    assert!(stopping.elapsed() < Duration::from_millis(200));
    drop(auth_stalled);
}

#[test]
fn twenty_guest_wrong_pin_requests_end_in_429_and_another_ip_still_pairs() {
    let server = RemoteServer::bind(0).unwrap();
    let addr = local(&server);
    let guest = server.role_token(RemoteRole::Guest);
    let wrong = if server.pin() == "000000" {
        "000001"
    } else {
        "000000"
    };
    let mut last_status = 0;
    for i in 0..20 {
        let body = json!({ "pin": wrong, "token": guest }).to_string();
        let (status, _, _) = http(addr, "POST", "/api/pair", "", &body);
        last_status = status;
        if i < 5 {
            assert_eq!(status, 401, "attempt {i}");
        } else {
            assert_eq!(status, 429, "attempt {i}");
        }
    }
    assert_eq!(last_status, 429);

    let owner_ip: std::net::IpAddr = [192, 0, 2, 42].into();
    let (status, _, body, cookie) = handle_pair(
        owner_ip,
        &server.auth,
        true,
        &json!({ "pin": server.pin() }).to_string(),
    );
    assert_eq!(status, 200);
    assert_eq!(body, r#"{"ok":true,"role":"full"}"#);
    assert!(cookie.unwrap().contains(server.token()));
}

#[test]
fn tracked_taps_return_202_and_deliver_targeted_sse_done_events() {
    let server = RemoteServer::bind(0).unwrap();
    let addr = local(&server);
    server.publish(show("Live", 1.0));
    let auth = bearer(server.token());

    let mut phone1 = Events::open(addr, "/api/v1/events", &auth);
    let state1 = phone1.event("state");
    let client1 = state1["client"].as_str().unwrap().to_string();

    let mut phone2 = Events::open(addr, "/api/v1/events", &auth);
    let state2 = phone2.event("state");
    let client2 = state2["client"].as_str().unwrap().to_string();
    assert_ne!(client1, client2);

    // Without action id, POST stays 200.
    let (st, _, body) = http(addr, "POST", "/api/cue/go", &auth, "{}");
    assert_eq!((st, body.as_str()), (200, r#"{"ok":true}"#));
    for _ in 0..50 {
        if !server.drain().is_empty() {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }

    // With action_id + X-Lumap-Client, POST returns 202 {"id"} and routes done only to phone1.
    let hdrs1 = format!("{auth}X-Lumap-Client: {client1}\r\n");
    let (st, _, body) = http(
        addr,
        "POST",
        "/api/cue/go",
        &hdrs1,
        r#"{"action_id":"tap-9"}"#,
    );
    assert_eq!(st, 202);
    assert_eq!(
        serde_json::from_str::<Value>(&body).unwrap(),
        json!({"id": "tap-9"})
    );

    let mut tracked = None;
    for _ in 0..200 {
        for cmd in server.drain() {
            if let RemoteCommand::Tracked { command, reply } = cmd {
                tracked = Some((command, reply));
                break;
            }
        }
        if tracked.is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    let (command, reply) = tracked.unwrap();
    assert_eq!(*command, RemoteCommand::CueGo(None));
    reply.finish(Err("No next cue".into()));

    assert_eq!(
        phone1.event("done"),
        json!({"id": "tap-9", "ok": false, "error": "No next cue"})
    );
    // phone2 never receives phone1's done event; it only sees a normal patch when state changes.
    server.publish(show("Live", 0.5));
    let patch2 = phone2.event("patch");
    assert_eq!(patch2, json!({ "params": { "/show/master": 0.5 } }));
    assert!(!phone2.seen.contains("event: done"), "{}", phone2.seen);
}

#[test]
fn stalled_companion_view_and_oversized_small_post_never_delay_go_or_shutdown() {
    let server = RemoteServer::bind(0).unwrap();
    let addr = local(&server);
    let auth = bearer(server.token());
    server.publish_companion_view(Some(vec![0x89; 256 * 1024]));

    // Four clients open GET /api/companion/view.png and never read the response body.
    let mut stalled_views = Vec::new();
    for _ in 0..4 {
        let mut s = TcpStream::connect(addr).unwrap();
        write!(
            s,
            "GET /api/companion/view.png HTTP/1.1\r\nHost: {addr}\r\n{auth}Connection: close\r\n\r\n"
        )
        .unwrap();
        stalled_views.push(s);
    }

    // An oversized POST to a small control endpoint is rejected with 413 immediately without reading.
    let mut big_go = TcpStream::connect(addr).unwrap();
    big_go
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
    write!(
        big_go,
        "POST /api/cue/go HTTP/1.1\r\nHost: {addr}\r\n{auth}Content-Type: application/json\r\nContent-Length: 10000\r\n\r\n{{"
    )
    .unwrap();
    let mut big_resp = String::new();
    big_go.read_to_string(&mut big_resp).unwrap();
    assert!(big_resp.starts_with("HTTP/1.1 413"), "{big_resp}");

    // Another phone's GO still lands promptly despite the 4 stalled companion view sockets.
    let start = Instant::now();
    assert_eq!(http(addr, "POST", "/api/cue/go", &auth, "{}").0, 200);
    assert!(start.elapsed() < Duration::from_secs(1));

    let stopping = Instant::now();
    drop(server);
    assert!(stopping.elapsed() < Duration::from_millis(200));
    drop(stalled_views);
}
