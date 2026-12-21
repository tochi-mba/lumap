//! **Party's over** empties the game's seats and its Crowd at once, from the app's button and
//! from the owner's phone over the real socket; and a phone that went quiet in the Crowd is let
//! go, so the Crowd's count is of phones still there.

use super::*;
use lumap_control::web::{RemoteCommand, RemoteRole};
use lumap_core::project::demo_project;
use std::io::{Read, Write};

fn join(e: &mut Editor, seat_id: &str, is_full: bool) {
    e.run_remote_command(
        RemoteCommand::GameJoin {
            seat_id: seat_id.into(),
            is_full,
        },
        1.0,
    )
    .unwrap();
}

/// An editor with a phone store of its own: never the phones remembered on this machine.
fn editor(dir: &tempfile::TempDir, kind: GameKind) -> Editor {
    let mut e = Editor::new(demo_project(), None);
    e.use_phone_store_dir(dir.path());
    e.start_room_game(kind);
    e
}

#[test]
fn partys_over_empties_every_seat_but_the_owners_and_the_crowd_at_once() {
    let dir = tempfile::tempdir().unwrap();
    let mut e = editor(&dir, GameKind::LightChase);
    join(&mut e, "owner", true);
    for n in 2..=MAX_PLAYERS {
        join(&mut e, &format!("guest-{n}"), false);
    }
    join(&mut e, "waiting-1", false);
    join(&mut e, "waiting-2", false);
    assert_eq!(e.phone_seat_map().len(), MAX_PLAYERS);
    assert_eq!(e.phone_crowd_count(), 2);

    // The app's button. No tick, no 20 s: the seats are empty straight after.
    e.party_over();
    assert_eq!(
        e.phone_seat_map().into_iter().collect::<Vec<_>>(),
        vec![("owner".to_string(), 1)],
        "only the owner's own link keeps its seat"
    );
    assert_eq!(e.phone_crowd_count(), 0, "the Crowd is empty");
    assert_eq!(e.phone_seats_snapshot(2.0).len(), 1);
    assert!(e.is_phone_host("owner", false));

    // A second look at the same party lets nobody else go.
    join(&mut e, "new-guest", false);
    assert!(!e.empty_seats_after_partys_over());
    assert_eq!(e.phone_seat_map().get("new-guest"), Some(&2));
}

fn remote_post(e: &Editor, path: &str, token: &str) -> String {
    let port = e.remote.as_ref().unwrap().addr().port();
    let mut s = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
    write!(
        s,
        "POST {path} HTTP/1.1\r\nHost: x\r\nAuthorization: Bearer {token}\r\nContent-Type: application/json\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{{}}"
    )
    .unwrap();
    let mut resp = String::new();
    s.read_to_string(&mut resp).unwrap();
    resp
}

fn status(resp: &str) -> u16 {
    resp.split_whitespace().nth(1).unwrap().parse().unwrap()
}

#[test]
fn partys_over_from_the_owners_phone_empties_the_seats_with_the_next_frame() {
    let dir = tempfile::tempdir().unwrap();
    let mut e = editor(&dir, GameKind::LightChase);
    e.start_ephemeral_remote();
    let token_in = |url: String| url.split("token=").nth(1).unwrap()[..32].to_string();
    let owner = token_in(e.remote_url().unwrap());
    let game = token_in(e.remote_role_url(RemoteRole::Game).unwrap());

    // Each phone joins through the game pad's own route; with no seat cookie yet, each
    // request is a phone of its own.
    for token in [&owner, &game, &game] {
        let resp = remote_post(&e, "/api/game/join", token);
        assert_eq!(status(&resp), 200, "{resp}");
        e.poll_remote(1.0);
    }
    assert_eq!(e.phone_seat_map().len(), 3);

    let resp = remote_post(&e, "/api/phones/party-over", &owner);
    assert_eq!(status(&resp), 200, "{resp}");
    e.poll_remote(1.1);
    let seats = e.phone_seats_snapshot(1.1);
    assert_eq!(seats.len(), 1, "only the owner's seat is left: {seats:?}");
    assert_eq!(
        e.phone_seat_map().values().copied().collect::<Vec<_>>(),
        [1]
    );
    assert_eq!(e.phone_crowd_count(), 0);
    // The old game link joins nobody now.
    assert_eq!(status(&remote_post(&e, "/api/game/join", &game)), 401);
}

#[test]
fn a_phone_quiet_in_the_crowd_is_let_go_and_no_longer_counted() {
    let dir = tempfile::tempdir().unwrap();
    // One seat: Room Breaker is a one-player game, so the second phone waits in the Crowd.
    let mut e = editor(&dir, GameKind::RoomBreaker);
    let t0 = Instant::now();
    e.join_phone_seat("player", false, t0, 1.0);
    e.join_phone_seat("waiting", false, t0, 1.0);
    assert_eq!(e.phone_crowd_count(), 1);

    // The player keeps sending; the waiting phone goes quiet.
    let beat = PhoneGamePacket {
        heartbeat: true,
        ..Default::default()
    };
    for s in [5, 10, 15] {
        let at = t0 + Duration::from_secs(s);
        e.apply_phone_seat_input("player", false, beat, at, 1.0)
            .unwrap();
        e.check_phone_heartbeats(at);
    }
    e.check_phone_heartbeats(t0 + Duration::from_secs(19));
    assert_eq!(e.phone_crowd_count(), 1, "within its 20 s it still waits");
    e.apply_phone_seat_input("player", false, beat, t0 + Duration::from_secs(20), 1.0)
        .unwrap();
    e.check_phone_heartbeats(t0 + Duration::from_secs(20));
    assert_eq!(e.phone_crowd_count(), 0, "quiet 20 s: let go");
    assert_eq!(e.phone_seat_map().get("player"), Some(&1));

    // If it comes back it waits again, as a phone that has just come.
    e.join_phone_seat("waiting", false, t0 + Duration::from_secs(21), 1.0);
    assert_eq!(e.phone_crowd_count(), 1);
}
