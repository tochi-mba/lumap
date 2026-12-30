#![allow(clippy::unwrap_used)]

use super::sync_tests::{bearer, http, local, show};
use super::*;

#[test]
fn full_cookie_survives_guest_qr_link_and_notify_token_only_opens_notify() {
    let server = RemoteServer::bind(0).unwrap();
    let addr = local(&server);
    server.publish(show("Links", 1.0));
    let full = server.token();
    let guest = server.role_token(RemoteRole::Guest);
    let notify = server.notify_token();

    // Full cookie is never demoted by scanning GET /?token=<guest>.
    let (st, head, _) = http(
        addr,
        "GET",
        &format!("/?token={guest}"),
        &format!("Cookie: lumap_session={full}\r\n"),
        "",
    );
    assert_eq!(st, 303);
    assert!(head.to_ascii_lowercase().contains("location: /?already=1"));
    assert!(
        !head
            .to_ascii_lowercase()
            .contains("set-cookie: lumap_session="),
        "Full cookie must not be overwritten by Guest QR: {head}"
    );

    // Notify-only token opens POST /api/notify and nothing else.
    let (st_ok, _, _) = http(
        addr,
        "POST",
        "/api/notify",
        &bearer(&notify),
        r#"{"topic":"alert","title":"Ping"}"#,
    );
    assert_eq!(st_ok, 200);
    assert_eq!(http(addr, "GET", "/api/state", &bearer(&notify), "").0, 401);
    assert_eq!(
        http(addr, "POST", "/api/cue/go", &bearer(&notify), "{}").0,
        401
    );

    // Guest cannot cover every screen.
    assert_eq!(
        http(
            addr,
            "POST",
            "/api/screens/cover",
            &bearer(&guest),
            r#"{"cover":true}"#
        )
        .0,
        403
    );

    // Ending a role's link invalidates the old token immediately.
    let new_guest = server.try_rotate_role(RemoteRole::Guest).unwrap();
    assert_ne!(new_guest, guest);
    assert_eq!(http(addr, "GET", "/api/state", &bearer(&guest), "").0, 401);
    assert_eq!(
        http(addr, "GET", "/api/state", &bearer(&new_guest), "").0,
        200
    );

    // Inbound hook secret in ?secret= query string is ignored (no secret passed).
    let (st_hook, _, _) = http(addr, "POST", "/api/hook/bell?secret=QUERY-SECRET", "", "{}");
    assert_eq!(st_hook, 202);
    let cmd = server
        .drain()
        .into_iter()
        .find(|c| matches!(c, RemoteCommand::InboundHook { .. }));
    assert!(matches!(
        cmd,
        Some(RemoteCommand::InboundHook { secret: None, .. })
    ));

    // ?token= is accepted only on GET / (browser entry), rejected on /api/*.
    assert_eq!(
        http(addr, "GET", &format!("/api/state?token={full}"), "", "").0,
        401
    );
}
