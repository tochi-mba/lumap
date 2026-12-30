//! **Party's over** ends the guests who came in by the Guest or Game QR link, not only the
//! remembered guest phones: proved over the real socket, through the owner's own route.

use super::*;

fn state_status(addr: SocketAddr, headers: &str) -> u16 {
    http(addr, "GET", "/api/state", headers, "").0
}

#[test]
fn partys_over_ends_qr_guests_and_their_streams_and_keeps_the_owner_and_the_room() {
    let server = RemoteServer::bind(0).unwrap();
    let addr = local(&server);
    server.publish(show("Party", 1.0));
    let guest = server.role_token(RemoteRole::Guest);
    let game = server.role_token(RemoteRole::Game);
    let room = server.role_token(RemoteRole::Room);
    let show_link = server.role_token(RemoteRole::Show);
    // What the QR links leave on a phone: the guest's cookie, the player's bearer.
    let guest_cookie = format!("Cookie: lumap_session={guest}\r\n");
    let game_bearer = bearer(&game);
    for who in [
        &guest_cookie,
        &game_bearer,
        &bearer(&room),
        &bearer(&show_link),
    ] {
        assert_eq!(state_status(addr, who), 200, "{who:?}");
    }
    let mut guest_events = Events::open(addr, "/api/v1/events", &guest_cookie);
    assert_eq!(guest_events.event("state")["role"], "guest");
    let mut game_events = Events::open(addr, "/api/v1/events", &game_bearer);
    assert_eq!(game_events.event("state")["role"], "game");
    let mut room_events = Events::open(addr, "/api/v1/events", &bearer(&room));
    assert_eq!(room_events.event("state")["role"], "room");

    // An unpaired Full link token cannot call party-over.
    let unpaired = bearer(&server.token());
    assert_eq!(
        http(addr, "POST", "/api/phones/party-over", &unpaired, "{}").0,
        403
    );

    // A paired/remembered Full phone can call party-over.
    let owner = paired_owner_header(&server);
    let (status, _, text) = http(addr, "POST", "/api/phones/party-over", &owner, "{}");
    assert_eq!(status, 200, "{text}");

    // The guest's and the player's streams end at once, saying why.
    assert_eq!(guest_events.event("bye")["reason"], "revoked");
    assert_eq!(game_events.event("bye")["reason"], "revoked");
    // Their links are let in no more, by cookie or by bearer.
    assert_eq!(state_status(addr, &guest_cookie), 401);
    assert_eq!(state_status(addr, &bearer(&guest)), 401);
    assert_eq!(state_status(addr, &game_bearer), 401);
    // The page itself is public; the old QR code's link no longer gives the phone a cookie.
    let (status, head, _) = http(addr, "GET", &format!("/?token={guest}&role=guest"), "", "");
    assert_eq!(status, 200);
    assert!(!head.to_ascii_lowercase().contains("set-cookie"), "{head}");

    // The new QR codes' links do, each to its own role.
    let new_guest = server.role_token(RemoteRole::Guest);
    let new_game = server.role_token(RemoteRole::Game);
    assert_ne!(new_guest, guest);
    assert_ne!(new_game, game);
    let (status, _, body) = http(addr, "GET", "/api/state", &bearer(&new_guest), "");
    assert_eq!(status, 200, "{body}");
    assert_eq!(
        serde_json::from_str::<Value>(&body).unwrap()["role"],
        "guest"
    );
    let (status, _, body) = http(addr, "GET", "/api/state", &bearer(&new_game), "");
    assert_eq!(status, 200, "{body}");
    assert_eq!(
        serde_json::from_str::<Value>(&body).unwrap()["role"],
        "game"
    );
    let mut next_guest = Events::open(addr, "/api/v1/events", &bearer(&new_guest));
    assert_eq!(next_guest.event("state")["role"], "guest");

    // The owner, the room and the show keep their links, and the room's stream stays open.
    assert_eq!(server.role_token(RemoteRole::Room), room);
    assert_eq!(server.role_token(RemoteRole::Show), show_link);
    for who in [&owner, &bearer(&room), &bearer(&show_link)] {
        assert_eq!(state_status(addr, who), 200, "{who:?}");
    }
    // A change both may see: the room and a guest are told the blackout, never the master
    // (`wire.rs`), so a wait for a master patch would only ever see pings.
    let mut dark = show("Party", 1.0);
    dark.params
        .insert("/show/blackout".into(), ParamValue::Bool(true));
    server.publish(dark);
    assert_eq!(
        room_events.event("patch")["params"]["/show/blackout"],
        true,
        "the room's stream"
    );
    assert_eq!(
        next_guest.event("patch")["params"]["/show/blackout"],
        true,
        "the new guest's stream"
    );
}

/// The race: a guest asks for its event stream, its token passes, and **Party's over** lands
/// before the stream's guard is built. The steps are the server's own, in its order
/// (`resolve_caller_at`, then `stream_phone_guard`, then the stream), with the party in between.
#[test]
fn a_guest_stream_whose_token_passed_just_before_partys_over_ends_too() {
    use crate::web::{auth::RemoteAuth, caller, phones::PhoneStore, stream};
    let store = Arc::new(PhoneStore::new_in_memory());
    let auth = RemoteAuth::following(store.party_count());
    for role in [RemoteRole::Guest, RemoteRole::Game] {
        let token = auth.token_for(role);
        let headers = [("Authorization".to_string(), format!("Bearer {token}"))];
        let path = "/api/v1/events";
        let (who, phone, party_at) =
            caller::resolve_caller_at(&auth, &store, &headers, "GET", path, 0);
        assert_eq!(who, Some(role));
        assert!(phone.is_none());
        assert_eq!(party_at, store.parties());

        store.party_over(0);
        assert_eq!(
            caller::resolve_caller(&auth, &store, &headers, path, 0),
            (None, None),
            "the token is dead for every other request"
        );

        let guard = caller::stream_phone_guard(
            &Arc::new(RemoteAuth::following(store.party_count())),
            &store,
            None,
            role,
            party_at,
        );
        let hub = Hub::new();
        let mut out = Vec::new();
        stream::run_stream_guarded(
            &mut out,
            &hub,
            role,
            0,
            Duration::from_secs(3),
            "s1",
            None,
            Some(&guard),
        )
        .unwrap();
        let text = String::from_utf8(out).unwrap();
        assert!(
            text.contains("event: bye\ndata: {\"reason\":\"revoked\"}"),
            "{text}"
        );
        assert!(
            !text.contains("event: state"),
            "nothing of the show is sent: {text}"
        );
    }
}
