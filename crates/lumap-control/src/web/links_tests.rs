//! Links that do not bite, proved over the real socket: a lesser link never replaces the
//! cookie a phone already has, a one-tap link runs nothing when it is only opened, and a
//! phone past the stream limit is told the room is full in words it can read.

use super::*;
use lumap_core::shortcuts::{RoomShortcut, ShortcutTarget};
use soundboard::ShortcutRouteAction;

fn cookie(token: &str) -> String {
    format!("Cookie: lumap_session={token}\r\n")
}

/// Opens the page by a link for `link`, holding `headers`: the status, the `Location` it was
/// sent to (if any) and the cookie it was given (if any).
fn open_link(
    server: &RemoteServer,
    link: RemoteRole,
    headers: &str,
) -> (u16, Option<String>, Option<String>) {
    let path = format!("/?token={}&role={}", server.role_token(link), link.slug());
    let (status, head, _) = http(local(server), "GET", &path, headers, "");
    let named = |name: &str| {
        head.lines().find_map(|line| {
            let (k, v) = line.split_once(':')?;
            k.eq_ignore_ascii_case(name).then(|| v.trim().to_string())
        })
    };
    (status, named("Location"), named("Set-Cookie"))
}

fn role_of(server: &RemoteServer, headers: &str) -> String {
    let (status, _, body) = http(local(server), "GET", "/api/state", headers, "");
    assert_eq!(status, 200, "{body}");
    serde_json::from_str::<Value>(&body).unwrap()["role"]
        .as_str()
        .unwrap()
        .to_string()
}

#[test]
fn a_lesser_link_never_replaces_the_cookie_a_phone_already_has() {
    let server = RemoteServer::bind(0).unwrap();
    server.publish(show("Links", 1.0));
    let token = |role| server.role_token(role);
    let owner = cookie(server.token());

    // The owner's phone scans the wall's guest code (and the others): it stays the owner, is
    // sent to its own page to be told so, and is given no cookie.
    for link in RemoteRole::SCOPED {
        assert_eq!(
            open_link(&server, link, &owner),
            (303, Some("/?already=1".into()), None),
            "{link:?}"
        );
    }
    assert_eq!(role_of(&server, &owner), "full");
    // The page it is sent to is the ordinary page, and sets nothing either.
    let (status, head, body) = http(local(&server), "GET", "/?already=1", &owner, "");
    assert_eq!(status, 200);
    assert!(!head.to_ascii_lowercase().contains("set-cookie"), "{head}");
    assert!(body.contains("id=\"net-retry\""), "the remote's page");

    // The show operator and the room keep theirs over a visitor's and a player's.
    for (held, link, to) in [
        (RemoteRole::Show, RemoteRole::Guest, "/?role=show&already=1"),
        (RemoteRole::Show, RemoteRole::Game, "/?role=show&already=1"),
        (RemoteRole::Room, RemoteRole::Guest, "/?role=room&already=1"),
        (
            RemoteRole::Guest,
            RemoteRole::Game,
            "/?role=guest&already=1",
        ),
    ] {
        assert_eq!(
            open_link(&server, link, &cookie(&token(held))),
            (303, Some(to.into()), None),
            "{held:?} opening {link:?}"
        );
    }

    // The same link again changes nothing and sends the phone nowhere.
    for role in RemoteRole::ALL {
        assert_eq!(
            open_link(&server, role, &cookie(&token(role))),
            (200, None, None),
            "{role:?}"
        );
    }

    // A greater link raises the phone, as before; so does one of equal worth (show, room).
    for (held, link) in [
        (RemoteRole::Guest, RemoteRole::Full),
        (RemoteRole::Game, RemoteRole::Guest),
        (RemoteRole::Guest, RemoteRole::Room),
        (RemoteRole::Show, RemoteRole::Full),
        (RemoteRole::Show, RemoteRole::Room),
        (RemoteRole::Room, RemoteRole::Show),
    ] {
        let (status, to, set) = open_link(&server, link, &cookie(&token(held)));
        assert_eq!((status, to), (200, None), "{held:?} opening {link:?}");
        let set = set.unwrap_or_else(|| panic!("{held:?} opening {link:?} got no cookie"));
        assert!(
            set.starts_with(&format!("lumap_session={};", token(link))),
            "{set}"
        );
        assert!(set.contains("HttpOnly") && set.contains("SameSite=Lax"));
    }

    // A phone with no cookie, or one lumap does not know, takes the link's role.
    for headers in [String::new(), cookie("not-a-token"), cookie("")] {
        let (status, to, set) = open_link(&server, RemoteRole::Guest, &headers);
        assert_eq!((status, to), (200, None));
        assert!(set.unwrap().contains(&token(RemoteRole::Guest)));
    }
    // Only the cookie is weighed: a token the request shows any other way keeps nothing.
    let (status, _, set) = open_link(&server, RemoteRole::Guest, &bearer(server.token()));
    assert_eq!(status, 200);
    assert!(set.unwrap().contains(&token(RemoteRole::Guest)));

    // The page's other files never redirect, and never demote either.
    let path = format!("/remote.js?token={}", token(RemoteRole::Guest));
    let (status, head, _) = http(local(&server), "GET", &path, &owner, "");
    assert_eq!(status, 200);
    assert!(!head.to_ascii_lowercase().contains("set-cookie"), "{head}");
}

#[test]
fn a_remembered_phone_keeps_its_long_cookie_when_it_scans_a_code() {
    let server = RemoteServer::bind(0).unwrap();
    server.publish(show("Links", 1.0));
    let (phone, guest_phone, _) = super::guest_phone_and_waiting_owner(&server);
    assert_eq!(phone.role, RemoteRole::Guest);

    // The wall's guest code is its own role: nothing is set, so the 180-day cookie stays.
    assert_eq!(
        open_link(&server, RemoteRole::Guest, &guest_phone),
        (200, None, None)
    );
    // The game code is less than it has.
    assert_eq!(
        open_link(&server, RemoteRole::Game, &guest_phone),
        (303, Some("/?role=guest&already=1".into()), None)
    );
    let (status, _, me) = http(local(&server), "GET", "/api/phones/me", &guest_phone, "");
    assert_eq!(status, 200, "{me}");
    assert!(me.contains(&phone.id), "{me}");
    // The owner's link still raises it.
    let (status, _, set) = open_link(&server, RemoteRole::Full, &guest_phone);
    assert_eq!(status, 200);
    assert!(set.unwrap().contains(server.token()));
}

/// Every path written in the phone remote's sources, tests included: a new route is in it as
/// soon as it is written.
fn every_path_named() -> std::collections::BTreeSet<String> {
    let mut dirs = vec![std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/web")];
    let mut paths = std::collections::BTreeSet::new();
    while let Some(dir) = dirs.pop() {
        for entry in std::fs::read_dir(&dir).unwrap() {
            let file = entry.unwrap().path();
            if file.is_dir() {
                dirs.push(file);
            } else if file.extension().is_some_and(|e| e == "rs") {
                let text = std::fs::read_to_string(&file).unwrap();
                for (at, _) in text.match_indices("\"/") {
                    let path: String = text[at + 1..]
                        .chars()
                        .take_while(|c| c.is_ascii_alphanumeric() || "/._-".contains(*c))
                        .collect();
                    if path.len() > 1 {
                        paths.insert(path);
                    }
                }
            }
        }
    }
    paths
}

/// The session cookie is `SameSite=Lax`, so a link followed from another site carries it. That
/// is safe only while no GET runs anything: every path the sources name, asked for by GET, as
/// every role, with a body and a query that would do as a POST. Then the same over the real
/// socket as the owner, which also reaches the routes that never come to the parser (phones,
/// pairing, uploads, webhooks, one-tap links). (`GET /api/window/picture` alone may send a
/// command, for a window on the wall: see `only_a_post_acts` in `routes.rs`.)
#[test]
fn no_get_runs_anything_whatever_the_role() {
    let paths = every_path_named();
    for known in [
        "/api/cue/go",
        "/api/window/picture",
        "/api/phones/party-over",
        "/api/photo/upload",
        "/remote/ask",
        "/go/",
    ] {
        assert!(paths.contains(known), "{known} was not found");
    }
    let state = show("Links", 1.0);
    let body = r#"{"address":"/show/blackout","value":true,"id":"c1","enabled":true}"#;
    let server = RemoteServer::bind(0).unwrap();
    server.publish(show("Links", 1.0));
    let owner = cookie(server.token());
    for path in &paths {
        let url = format!("{path}?id=c1&enabled=true");
        for role in RemoteRole::ALL {
            let got = parse_request_as(role, "GET", &url, body, &state);
            assert_eq!(got.commands, [], "{role:?} GET {path}");
        }
        // The one stream: it stays open, and `stream.rs` sends no command.
        if path == "/api/v1/events" {
            continue;
        }
        let _ = http(local(&server), "GET", &url, &owner, "");
        assert_eq!(server.drain(), [], "GET {path}");
    }
    assert!(server.drain_photos().is_empty());
    assert_eq!(server.phones().parties(), 0, "no GET ends the party");
}

fn blackout_shortcut() -> RoomShortcut {
    RoomShortcut {
        id: "lights-out".into(),
        label: "Lights <out>".into(),
        secret_token: "nfc-secret-xyz".into(),
        target: ShortcutTarget::ToggleBlackout,
        ..RoomShortcut::default()
    }
}

fn triggers(server: &RemoteServer) -> Vec<ShortcutRouteAction> {
    server
        .drain()
        .into_iter()
        .filter_map(|c| match c {
            RemoteCommand::Shortcut(act) => Some(act),
            _ => None,
        })
        .collect()
}

#[test]
fn opening_a_one_tap_link_runs_nothing_and_its_button_posts() {
    let server = RemoteServer::bind(0).unwrap();
    let addr = local(&server);
    let mut state = show("Links", 1.0);
    state.shortcuts = vec![blackout_shortcut()];
    server.publish(state);

    // A printed code's link, opened, reloaded and restored: the page each time, and nothing
    // reaches the show.
    for _ in 0..3 {
        let (status, head, page) = http(addr, "GET", "/go/lights-out?k=nfc-secret-xyz", "", "");
        assert_eq!(status, 200, "{page}");
        assert!(head.to_ascii_lowercase().contains("text/html"), "{head}");
        assert!(!head.to_ascii_lowercase().contains("set-cookie"), "{head}");
        // One button that names the action, the script that sends it, and no "done" yet.
        assert!(page.contains("<button id=\"go-do\""), "{page}");
        assert!(page.contains("data-post=\"/api/shortcut/lights-out\""));
        assert!(page.contains(">Lights &lt;out&gt;</button>"), "{page}");
        assert!(page.contains("Toggle Blackout"), "{page}");
        assert!(page.contains("<script src=\"/remote-go.js\" defer></script>"));
        assert_eq!(page.matches("<script").count(), 1, "no inline script");
        assert!(!page.contains("<style") && !page.contains("<form"));
        assert!(page.contains("Nothing has happened yet"), "{page}");
        // Its address holds the code, so it is never handed to another site.
        assert!(page.contains("name=\"referrer\" content=\"same-origin\""));
        assert!(!page.contains("triggered") && !page.contains("Done"));
    }
    assert_eq!(triggers(&server), [], "a GET ran the shortcut");
    // The script it loads is served, to anyone, like the page's other files.
    let (status, head, js) = http(addr, "GET", "/remote-go.js", "", "");
    assert_eq!(status, 200);
    assert!(head.to_ascii_lowercase().contains("text/javascript"));
    assert!(js.contains("method: 'POST'"));

    // What the button sends runs it, once, and lumap says it took it.
    let (status, _, body) = http(
        addr,
        "POST",
        "/api/shortcut/lights-out",
        "",
        r#"{"k":"nfc-secret-xyz"}"#,
    );
    assert_eq!(status, 200, "{body}");
    let said: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(said["ok"], true);
    assert_eq!(said["label"], "Lights <out>");
    assert_eq!(
        triggers(&server),
        [ShortcutRouteAction::Trigger {
            id: "lights-out".into(),
            secret: "nfc-secret-xyz".into(),
        }]
    );

    // A wrong code shows no button and runs nothing, by GET or by POST.
    let (status, _, page) = http(addr, "GET", "/go/lights-out?k=wrong", "", "");
    assert_eq!(status, 403);
    assert!(!page.contains("go-do"), "{page}");
    let (status, _, _) = http(
        addr,
        "POST",
        "/api/shortcut/lights-out",
        "",
        r#"{"k":"no"}"#,
    );
    assert_eq!(status, 403);
    // The link itself takes no POST: only the one route runs a shortcut.
    let (status, _, _) = http(addr, "POST", "/go/lights-out?k=nfc-secret-xyz", "", "{}");
    assert_eq!(status, 405);
    assert_eq!(triggers(&server), []);
}

#[test]
fn another_site_cannot_press_the_button_with_the_owners_cookie() {
    let server = RemoteServer::bind(0).unwrap();
    let addr = local(&server);
    let mut state = show("Links", 1.0);
    state.shortcuts = vec![blackout_shortcut()];
    server.publish(state);
    // A page elsewhere makes the owner's browser POST here. The browser sends the owner's
    // cookie, but the route listens to the shortcut's own code only, which that page has not.
    let owner = format!("{}Origin: http://evil.example\r\n", cookie(server.token()));
    for (path, body) in [
        ("/api/shortcut/lights-out", "{}"),
        ("/api/shortcut/lights-out", ""),
        ("/go/lights-out", "{}"),
        ("/api/shortcut/lights-out", r#"{"k":""}"#),
    ] {
        let (status, _, text) = http(addr, "POST", path, &owner, body);
        assert!(
            status == 403 || status == 405,
            "{path} {body:?}: {status} {text}"
        );
    }
    // With no origin named, the owner's cookie alone still runs nothing.
    let bare = cookie(server.token());
    for body in ["{}", "", r#"{"k":""}"#] {
        let (status, _, text) = http(addr, "POST", "/api/shortcut/lights-out", &bare, body);
        assert_eq!(status, 403, "{body:?}: {text}");
    }
    // Even a page that learnt the code may not: the request must come from lumap's own page.
    for origin in ["http://evil.example", "null"] {
        let (status, _, text) = http(
            addr,
            "POST",
            "/api/shortcut/lights-out?k=nfc-secret-xyz",
            &format!("Origin: {origin}\r\n"),
            r#"{"k":"nfc-secret-xyz"}"#,
        );
        assert_eq!(status, 403, "{origin}: {text}");
    }
    assert_eq!(triggers(&server), []);
    // The owner's token is not the shortcut's code either.
    let as_key = format!(r#"{{"k":"{}"}}"#, server.token());
    let (status, _, _) = http(addr, "POST", "/api/shortcut/lights-out", &owner, &as_key);
    assert_eq!(status, 403);
    assert_eq!(triggers(&server), []);
}

#[test]
fn a_phone_past_the_limit_is_told_the_room_is_full_and_the_room_link_is_no_guest() {
    let server = RemoteServer::bind(0).unwrap();
    let addr = local(&server);
    server.publish(show("Party", 1.0));
    let guest = bearer(&server.role_token(RemoteRole::Guest));
    let game = bearer(&server.role_token(RemoteRole::Game));
    let room = bearer(&server.role_token(RemoteRole::Room));

    // One guest is in by the real way; the rest of the guests' places are taken beside it
    // (one address may hold fewer connections than a full room has phones).
    let mut first = Events::open(addr, "/api/v1/events", &guest);
    assert_eq!(first.event("state")["role"], "guest");
    let others: Vec<stream::Slot> = (1..stream::GUEST_STREAMS)
        .map(|_| server.hub.claim(RemoteRole::Guest).unwrap())
        .collect();

    // The next guest's page asks for its stream, as a browser does, and can read the answer:
    // a `full` event on a stream that ends, not a failure it would call "Reconnecting...".
    for who in [&guest, &game] {
        let (status, head, body) = http(
            addr,
            "GET",
            "/api/v1/events",
            &format!("{who}Accept: text/event-stream\r\n"),
            "",
        );
        assert_eq!(status, 200, "{body}");
        assert!(
            head.to_ascii_lowercase()
                .contains("content-type: text/event-stream"),
            "{head}"
        );
        assert_eq!(body, "retry: 5000\nevent: full\ndata: {}\n\n");
        // Anything that is not a page is refused in the same words.
        let (status, _, body) = http(addr, "GET", "/api/v1/events", who, "");
        assert_eq!(status, 503);
        assert_eq!(
            serde_json::from_str::<Value>(&body).unwrap()["error"],
            stream::ROOM_FULL
        );
        // It can still read how things stand.
        assert_eq!(http(addr, "GET", "/api/state", who, "").0, 200);
    }
    assert_eq!(
        stream::ROOM_FULL,
        "The room is full - try again in a moment"
    );

    // The room link is not one of the guests: its stream opens. So does the owner's.
    let mut room_events = Events::open(addr, "/api/v1/events", &room);
    assert_eq!(room_events.event("state")["role"], "room");
    let mut owner = Events::open(addr, "/api/v1/events", &bearer(server.token()));
    assert_eq!(owner.event("state")["role"], "full");

    // A guest leaves; the next one is let in.
    drop(others);
    let mut next = Events::open(addr, "/api/v1/events", &game);
    assert_eq!(next.event("state")["role"], "game");
}
