//! Known phones: only the owner's link may list, deny, remove or sweep them, proved over
//! the real socket with each kind of guest credential a phone can hold.

use super::*;
use phones::InviteOutcome;

#[path = "partys_over_tests.rs"]
mod partys_over_tests;

#[path = "mcp_key_tests.rs"]
mod mcp_key_tests;

#[path = "upload_deadline_tests.rs"]
mod upload_deadline_tests;

#[path = "owner_place_tests.rs"]
mod owner_place_tests;

#[path = "links_tests.rs"]
mod links_tests;

#[path = "companion_view_tests.rs"]
mod companion_view_tests;

#[path = "pin_wait_tests.rs"]
mod pin_wait_tests;

#[path = "crowd_places_tests.rs"]
mod crowd_places_tests;

#[path = "let_in_tests.rs"]
mod let_in_tests;

/// [`http`] as a phone at `ip`: through the door the https relay uses, which says the phone's
/// address before the request, so a test can be many phones on any computer. `door` is the
/// server's `tls_relay_port`.
fn http_from(
    door: u16,
    ip: std::net::IpAddr,
    path: &str,
    headers: &str,
    body: &str,
) -> (u16, String, String) {
    let mut s = TcpStream::connect(("127.0.0.1", door)).unwrap();
    s.set_write_timeout(Some(READ_DEADLINE)).unwrap();
    s.write_all(&intake::encode_relay_header(ip)).unwrap();
    write!(
        s,
        "POST {path} HTTP/1.1\r\nHost: lumap\r\n{headers}Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .unwrap();
    let raw = read_all(&mut s, &format!("the answer to POST {path} from {ip}"));
    let text = String::from_utf8(raw).unwrap();
    let (head, body) = text.split_once("\r\n\r\n").unwrap();
    let status = head.split_whitespace().nth(1).unwrap().parse().unwrap();
    (status, head.to_string(), body.to_string())
}

/// The `name=value` part of a `Set-Cookie` header value.
fn cookie_pair(set_cookie: &str) -> String {
    format!(
        "Cookie: {}\r\n",
        set_cookie.split(';').next().unwrap().trim()
    )
}

/// A remembered guest phone (its own cookie) and a full phone waiting for **Allow**.
fn guest_phone_and_waiting_owner(
    server: &RemoteServer,
) -> (phones::KnownPhoneSummary, String, String) {
    let store = server.phones();
    let now = unix_secs();
    let invite = store.create_invite(RemoteRole::Guest, phones::InviteLifetime::TenMinutes, now);
    let Ok(InviteOutcome::Granted {
        phone, set_cookie, ..
    }) = store.redeem_invite(&invite.code, Some("Visitor"), now, false)
    else {
        panic!("a guest invitation lets the phone in at once");
    };
    let invite = store.create_invite(RemoteRole::Full, phones::InviteLifetime::TenMinutes, now);
    let Ok(InviteOutcome::PendingApproval { pending, .. }) =
        store.redeem_invite(&invite.code, Some("Second laptop"), now, false)
    else {
        panic!("a full invitation waits for Allow");
    };
    (phone, cookie_pair(&set_cookie), pending.pending_id)
}

#[test]
fn only_the_owner_may_manage_known_phones_over_the_real_socket() {
    let server = RemoteServer::bind(0).unwrap();
    let addr = local(&server);
    server.publish(show("Phones", 1.0));
    let (guest_phone, guest_cookie, pending_id) = guest_phone_and_waiting_owner(&server);
    let store = server.phones();

    // The guest phone's own cookie is known to the server: it reaches its own page.
    let (status, _, me) = http(addr, "GET", "/api/phones/me", &guest_cookie, "");
    assert_eq!(status, 200, "{me}");
    assert!(me.contains(&guest_phone.id), "{me}");

    let guest_link = format!(
        "Cookie: lumap_session={}\r\n",
        server.role_token(RemoteRole::Guest)
    );
    let show_link = bearer(&server.role_token(RemoteRole::Show));
    let by_id = json!({ "id": guest_phone.id }).to_string();
    let by_pending = json!({ "pending_id": pending_id }).to_string();
    let admin = [
        ("GET", "/api/phones", String::new()),
        ("POST", "/api/phones/allow", by_pending.clone()),
        ("POST", "/api/phones/deny", by_pending.clone()),
        ("POST", "/api/phones/remove", by_id.clone()),
        ("POST", "/api/phones/party-over", "{}".to_string()),
    ];
    for who in [&guest_cookie, &guest_link, &show_link] {
        for (method, path, body) in &admin {
            let (status, _, text) = http(addr, method, path, who, body);
            assert_eq!(status, 403, "{who:?} {method} {path}: {text}");
            assert!(text.contains("forbidden"), "{path}: {text}");
        }
    }
    // No credential at all is told to sign in, not that the route is missing.
    assert_eq!(
        http(addr, "POST", "/api/phones/party-over", "", "{}").0,
        401
    );

    // Nothing a guest or the show link sent changed the phones.
    let now = unix_secs();
    assert_eq!(store.list_pending(now).len(), 1, "the request still waits");
    assert!(store
        .list_phones(now)
        .iter()
        .any(|p| p.id == guest_phone.id));
    assert!(!store.is_revoked(&guest_phone.id));

    // The owner's link does each of them but Allow, which takes a person (`let_in_tests`).
    let owner = bearer(server.token());
    let (status, _, list) = http(addr, "GET", "/api/phones", &owner, "");
    assert_eq!(status, 200, "{list}");
    let list: Value = serde_json::from_str(&list).unwrap();
    assert_eq!(list["pending"][0]["pending_id"], pending_id.as_str());
    let (status, _, text) = http(addr, "POST", "/api/phones/allow", &owner, &by_pending);
    assert_eq!(status, 403, "{text}");
    assert_eq!(store.list_pending(unix_secs()).len(), 1);
    let invite = store.create_invite(
        RemoteRole::Show,
        phones::InviteLifetime::TenMinutes,
        unix_secs(),
    );
    let Ok(InviteOutcome::PendingApproval { pending, .. }) =
        store.redeem_invite(&invite.code, None, unix_secs(), false)
    else {
        panic!("a show invitation waits for Allow");
    };
    let deny = json!({ "pending_id": pending.pending_id }).to_string();
    let (status, _, text) = http(addr, "POST", "/api/phones/deny", &owner, &deny);
    assert_eq!(status, 200, "{text}");
    let unknown = json!({ "pending_id": "pend-none" }).to_string();
    assert_eq!(
        http(addr, "POST", "/api/phones/deny", &owner, &unknown).0,
        404
    );
    let (status, _, text) = http(addr, "POST", "/api/phones/remove", &owner, &by_id);
    assert_eq!(status, 200, "{text}");
    assert!(store.is_revoked(&guest_phone.id));
    assert_eq!(
        http(addr, "GET", "/api/phones/me", &guest_cookie, "").0,
        401,
        "a removed phone's cookie no longer works"
    );
    let (status, _, text) = http(addr, "POST", "/api/phones/party-over", &owner, "{}");
    assert_eq!(status, 200, "{text}");
}

#[test]
fn the_live_resolver_reads_every_place_a_token_can_ride() {
    // The resolver the server calls for every request (the one `RemoteAuth::role_for` used to
    // stand in for in tests).
    let server = RemoteServer::bind(0).unwrap();
    let (guest_phone, guest_cookie, _) = guest_phone_and_waiting_owner(&server);
    let store = server.phones();
    let auth = RemoteAuth::new();
    let guest = auth.token_for(RemoteRole::Guest);
    let now = unix_secs();
    let resolve = |name: &str, value: &str, url: &str| {
        batch7_routes::resolve_caller(
            &auth,
            &store,
            &[(name.to_string(), value.to_string())],
            url,
            now,
        )
    };
    assert_eq!(resolve("Accept", "x", "/api/state"), (None, None));
    assert_eq!(
        resolve("Accept", "x", &format!("/?role=show&token={guest}")),
        (Some(RemoteRole::Guest), None),
        "the token decides, not the role the link names"
    );
    for (name, value) in [
        ("Authorization", format!("Bearer {guest}")),
        ("authorization", format!("bearer {guest}")),
        ("X-Lumap-Token", guest.clone()),
        ("Cookie", format!("theme=dark; lumap_session={guest}")),
    ] {
        assert_eq!(
            resolve(name, &value, "/api/state"),
            (Some(RemoteRole::Guest), None),
            "{name}"
        );
    }
    for (name, value) in [
        ("Authorization", format!("Basic {guest}")),
        ("Authorization", "Bear".to_string()),
        ("Cookie", format!("other={guest}")),
        ("X-Lumap-Token", "wrong".to_string()),
        ("Accept", guest.clone()),
    ] {
        assert_eq!(resolve(name, &value, "/api/state"), (None, None), "{name}");
    }
    // A remembered phone's cookie names the phone as well as its role.
    let cookie = guest_cookie
        .trim_start_matches("Cookie: ")
        .trim_end()
        .to_string();
    let (role, phone) = resolve("Cookie", &cookie, "/api/state");
    assert_eq!(role, Some(RemoteRole::Guest));
    assert_eq!(phone.map(|p| p.id), Some(guest_phone.id));
}
