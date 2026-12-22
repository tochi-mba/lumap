//! The companion's picture ends by itself at both doors that give it (`GET
//! /api/companion/view.png` and the MCP `companion_view` tool), and a link followed from another
//! site reads neither it nor the companion's events. Over the real socket; time is moved by
//! moving the picture's end, never by waiting.

use super::*;
use crate::mcp::McpProfile;

const VIEW: &str = "/api/companion/view.png";
const EVENTS: &str = "/api/companion/events";
const PICTURE: &str = "a picture of the room";
const ASK_MCP: &str = r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"companion_view","arguments":{}}}"#;

/// The picture over HTTP: the status and the body.
fn by_http(server: &RemoteServer) -> (u16, String) {
    let (status, _, body) = http(local(server), "GET", VIEW, &bearer(server.token()), "");
    (status, body)
}

/// The MCP `companion_view` tool's result.
fn by_mcp(server: &RemoteServer) -> Value {
    let key = bearer(&server.mcp_token(McpProfile::Companion));
    let (status, _, body) = http(local(server), "POST", "/api/companion/mcp", &key, ASK_MCP);
    assert_eq!(status, 200, "{body}");
    serde_json::from_str::<Value>(&body).unwrap()["result"].clone()
}

fn held(server: &RemoteServer) -> bool {
    server.companion_view_png.lock().unwrap().is_some()
}

/// Lets the picture's 30 seconds run out.
fn time_passes(server: &RemoteServer) {
    let ends = server.companion_view_ends.load(Ordering::Acquire);
    let now = unix_secs();
    assert!(ends > now && ends <= now + 30, "it ends 30 s after it came");
    server.companion_view_ends.store(now, Ordering::Release);
}

#[test]
fn the_companions_picture_ends_by_itself_at_both_doors() {
    let server = RemoteServer::bind(0).unwrap();
    server.publish(show("View", 1.0));
    let publish = || server.publish_companion_view(Some(PICTURE.into()));

    // Inside its time both doors give it, and reading it does not use it up.
    publish();
    for _ in 0..2 {
        assert_eq!(by_http(&server), (200, PICTURE.into()));
        assert_eq!(by_mcp(&server)["content"][0]["type"], "image");
    }

    // Past it, with no frame of the app in between, each door refuses in words and the picture
    // is gone, whichever is asked first.
    time_passes(&server);
    let (status, said) = by_http(&server);
    assert_eq!(status, 503);
    let said: Value = serde_json::from_str(&said).unwrap();
    assert_eq!(said["error"], NO_VIEW);
    assert!(!held(&server), "dropped, not only hidden");

    publish();
    time_passes(&server);
    let refused = by_mcp(&server);
    assert_eq!(refused["isError"], true, "{refused}");
    assert_eq!(refused["content"][0]["text"], NO_VIEW);
    assert!(!held(&server), "dropped, not only hidden");
    assert!(NO_VIEW.contains("nobody has asked the companion anything in the last 30 seconds"));

    // The next one is given again, and taking it down still does.
    publish();
    assert_eq!(by_http(&server).0, 200);
    server.publish_companion_view(None);
    assert_eq!(by_http(&server).0, 503);
}

#[test]
fn an_ended_picture_leaves_the_memory_when_nobody_asks_for_it() {
    let server = RemoteServer::bind(0).unwrap();
    server.publish_companion_view(Some(PICTURE.into()));
    time_passes(&server);
    // No request at all: the server's own loop empties the slot.
    let until = Instant::now() + Duration::from_secs(5);
    while held(&server) && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(!held(&server), "a picture of the room is not kept");
}

#[test]
fn a_picture_put_in_by_the_drawing_thread_ends_too_and_an_ended_one_never_comes_back() {
    let server = RemoteServer::bind(0).unwrap();
    server.publish(show("View", 1.0));
    // As the session does it: it asks for the slot, and a thread puts the picture in later.
    let slot = server.view_png_target();
    *slot.lock().unwrap() = Some(PICTURE.into());
    assert_eq!(by_http(&server), (200, PICTURE.into()));

    // Asking for the slot for the next picture gives the ended one no more time.
    time_passes(&server);
    let _next = server.view_png_target();
    assert!(!held(&server));
    assert_eq!(by_http(&server).0, 503);

    // A clock set back does not make a picture last for hours.
    server.publish_companion_view(Some(PICTURE.into()));
    server
        .companion_view_ends
        .store(unix_secs() + 3600, Ordering::Release);
    assert_eq!(by_http(&server).0, 503);
    assert!(!held(&server));
}

#[test]
fn a_followed_link_reads_neither_the_companions_events_nor_its_picture() {
    let server = RemoteServer::bind(0).unwrap();
    let addr = local(&server);
    server.publish(show("View", 1.0));
    server.publish_companion_view(Some(PICTURE.into()));
    let woken = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&woken);
    server.wake.attach(move || {
        Box::new(move || {
            count.fetch_add(1, Ordering::SeqCst);
        })
    });
    let cookie = format!("Cookie: lumap_session={}\r\n", server.token());

    // All a browser sends for a link or an <img> on another site: the cookie, and what a name in
    // the address becomes. Or the token in the address itself.
    let in_address = format!("{VIEW}?token={}", server.token());
    for (path, headers) in [
        (VIEW, cookie.clone()),
        (EVENTS, cookie.clone()),
        (EVENTS, format!("{cookie}Authorization: Basic eDp5\r\n")),
        (EVENTS, format!("{cookie}X-Lumap-Client: \r\n")),
        (in_address.as_str(), String::new()),
    ] {
        let (status, _, said) = http(addr, "GET", path, &headers, "");
        assert_eq!(status, 403, "{path} {headers:?}: {said}");
        assert!(said.contains("Authorization: Bearer"), "{said}");
    }
    // Nothing was believed, asked for, woken or used up.
    assert!(!server.recent_events_read(30));
    assert!(!server.recent_view_request(30));
    assert_eq!(woken.load(Ordering::SeqCst), 0);
    assert!(held(&server));

    // The page's own header, and a program's token in a header, are answered as before.
    let token = server.token();
    for headers in [
        format!("{cookie}X-Lumap-Client: page\r\n"),
        bearer(token),
        format!("X-Lumap-Token: {token}\r\n"),
    ] {
        assert_eq!(http(addr, "GET", VIEW, &headers, "").0, 200, "{headers}");
        assert_eq!(http(addr, "GET", EVENTS, &headers, "").0, 200, "{headers}");
    }
    assert!(server.recent_events_read(30));
    assert!(server.recent_view_request(30));
    // A read of the picture wakes the app, which alone can draw the next one.
    assert_eq!(woken.load(Ordering::SeqCst), 3);

    // The other reads of the companion leave no mark, and the cookie alone still opens them.
    assert_eq!(http(addr, "GET", "/api/companion", &cookie, "").0, 200);
}
