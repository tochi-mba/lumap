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

/// Posts `body` to `path` as `token`, with the `cookie` header line if given.
fn post_as(e: &Editor, path: &str, token: &str, cookie: &str, body: &str) -> String {
    let port = e.remote.as_ref().unwrap().addr().port();
    let mut s = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
    write!(
        s,
        "POST {path} HTTP/1.1\r\nHost: x\r\nAuthorization: Bearer {token}\r\n{cookie}Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .unwrap();
    let mut resp = String::new();
    s.read_to_string(&mut resp).unwrap();
    resp
}

/// The seat cookie a join answered with, as the header line a phone sends back.
fn seat_cookie(resp: &str) -> String {
    let at = resp.find("lumap_seat=").unwrap();
    let pair = resp[at..].split([';', '\r']).next().unwrap();
    format!("Cookie: {pair}\r\n")
}

fn token_in(url: &str) -> String {
    url.split("token=").nth(1).unwrap()[..32].to_string()
}

/// An editor playing Light Chase with its remote open: the owner's token and the Game link's.
fn party_room(dir: &tempfile::TempDir) -> (Editor, String, String) {
    let mut e = editor(dir, GameKind::LightChase);
    e.start_ephemeral_remote();
    let owner = token_in(&e.remote_url().unwrap());
    let game = token_in(&e.remote_role_url(RemoteRole::Game).unwrap());
    (e, owner, game)
}

#[test]
fn a_join_sent_before_partys_over_and_handled_after_seats_nobody_but_the_owner() {
    let dir = tempfile::tempdir().unwrap();
    let (mut e, owner, game) = party_room(&dir);
    // Both joins are answered and queued; the session has not looked at them yet.
    for token in [&owner, &game] {
        let resp = post_as(&e, "/api/game/join", token, "", "{}");
        assert_eq!(status(&resp), 200, "{resp}");
    }
    // The app's button, between the phone's tap and the next frame.
    e.party_over();
    e.poll_remote(1.0);
    assert_eq!(
        e.phone_seat_map().values().copied().collect::<Vec<_>>(),
        [1],
        "the guest's join was from the party that ended: only the owner sits"
    );
    assert_eq!(e.phone_crowd_count(), 0);
}

#[test]
fn a_join_stamped_after_partys_over_seats_the_guest_and_one_stamped_before_does_not() {
    let dir = tempfile::tempdir().unwrap();
    let (mut e, _owner, _old) = party_room(&dir);
    e.party_over();
    let game = token_in(&e.remote_role_url(RemoteRole::Game).unwrap());

    // A page from the old party that somehow holds the new link: what it says wins when older.
    assert_eq!(
        status(&post_as(&e, "/api/game/join", &game, "", r#"{"party":0}"#)),
        200
    );
    e.poll_remote(1.0);
    assert!(e.phone_seat_map().is_empty(), "{:?}", e.phone_seat_map());

    // The page the new party's stream gave count 1 to sits.
    let resp = post_as(&e, "/api/game/join", &game, "", r#"{"party":1}"#);
    assert_eq!(status(&resp), 200, "{resp}");
    e.poll_remote(1.1);
    assert_eq!(e.phone_seat_map().len(), 1);

    // A page that says no count (loaded before lumap sent one) goes by the link it came in
    // with, which is the new party's: it sits too.
    assert_eq!(status(&post_as(&e, "/api/game/join", &game, "", "{}")), 200);
    e.poll_remote(1.2);
    assert_eq!(e.phone_seat_map().len(), 2);
}

#[test]
fn an_input_from_the_old_party_moves_nothing_and_the_owners_still_steers() {
    let dir = tempfile::tempdir().unwrap();
    let (mut e, owner, game) = party_room(&dir);
    let owner_seat = seat_cookie(&post_as(&e, "/api/game/join", &owner, "", "{}"));
    let guest_seat = seat_cookie(&post_as(&e, "/api/game/join", &game, "", "{}"));
    e.poll_remote(1.0);
    assert_eq!(e.phone_seat_map().len(), 2);
    e.game.pending_game_osc.clear();

    // Each phone steers; the session has not looked yet when the party ends.
    let steer = r#"{"steer":1.0,"seq":1}"#;
    for (token, cookie) in [(&owner, &owner_seat), (&game, &guest_seat)] {
        let resp = post_as(&e, "/api/game/input", token, cookie, steer);
        assert_eq!(status(&resp), 200, "{resp}");
    }
    e.party_over();
    e.poll_remote(1.1);

    assert_eq!(
        e.phone_seat_map().values().copied().collect::<Vec<_>>(),
        [1],
        "the guest's input did not seat them again"
    );
    let steered: Vec<&str> = e
        .game
        .pending_game_osc
        .iter()
        .map(|(address, _)| address.as_str())
        .filter(|a| a.ends_with("/steer"))
        .collect();
    assert!(steered.contains(&"/lumap/gamepad/p1/steer"), "{steered:?}");
    assert!(
        !steered.contains(&"/lumap/gamepad/p2/steer"),
        "the guest sent home moves nothing: {steered:?}"
    );
}

/// A stroke's body for `/api/sketch/stroke` on `wall` with `brush`, from the page `client`.
fn stroke(wall: &str, brush: &str, client: &str) -> String {
    format!(
        r#"{{"surface":"{wall}","brush":"{brush}","points":[[0.2,0.2],[0.8,0.8]],"client_id":"{client}"}}"#
    )
}

#[test]
fn a_guests_stroke_sent_before_partys_over_draws_nothing_and_the_owners_still_draws() {
    let dir = tempfile::tempdir().unwrap();
    let (mut e, owner, _game) = party_room(&dir);
    let guest = token_in(&e.remote_role_url(RemoteRole::Guest).unwrap());
    let wall = e.project.surfaces[0].id.clone();
    // The owner lets guests sketch; the next frame tells the web routes.
    assert!(e.set_allow_guest_sketch(true));
    e.poll_remote(0.5);

    // A kept stroke and a laser stroke from the guest, and a kept one from the owner, all
    // answered and queued before the session looks.
    for (token, body) in [
        (&guest, stroke(&wall, "keep_sketch", "guest-phone")),
        (&guest, stroke(&wall, "laser_ink", "guest-phone")),
        (&owner, stroke(&wall, "keep_sketch", "owner-phone")),
    ] {
        let resp = post_as(&e, "/api/sketch/stroke", token, "", &body);
        assert_eq!(status(&resp), 200, "{resp}");
    }
    e.party_over();
    e.poll_remote(1.0);

    let drawn: Vec<String> = e
        .active_sketch_strokes(Some(&wall), 1.0)
        .into_iter()
        .map(|s| s.client_id)
        .collect();
    assert_eq!(
        drawn,
        ["owner-phone"],
        "the guest sent home draws nothing, kept or laser; the owner's stroke stays"
    );
    assert_eq!(e.sketch_config().wall_strokes(&wall).len(), 1);
}

/// Reads the event stream `s` until `event` has come whole, and returns its data.
fn event(s: &mut std::net::TcpStream, seen: &mut String, event: &str) -> serde_json::Value {
    let head = format!("event: {event}\ndata: ");
    let mut buf = [0_u8; 4096];
    loop {
        if let Some((_, after)) = seen.split_once(&head) {
            if let Some((data, _)) = after.split_once("\n\n") {
                return serde_json::from_str(data.trim()).unwrap();
            }
        }
        let n = s.read(&mut buf).unwrap();
        assert!(n > 0, "the stream ended: {seen}");
        seen.push_str(&String::from_utf8_lossy(&buf[..n]));
    }
}

#[test]
fn a_stroke_or_a_vote_from_before_partys_over_is_refused_in_words_not_called_done() {
    let dir = tempfile::tempdir().unwrap();
    let (mut e, _owner, _game) = party_room(&dir);
    let wall = e.project.surfaces[0].id.clone();
    assert!(e.set_allow_guest_sketch(true));
    e.party_over();
    e.poll_remote(0.5);
    // A page that is still open, on the new link, and asks for something of the old party.
    let guest = token_in(&e.remote_role_url(RemoteRole::Guest).unwrap());
    let port = e.remote.as_ref().unwrap().addr().port();
    let seat = seat_cookie(&post_as(&e, "/api/game/join", &guest, "", "{}"));
    e.poll_remote(0.6);
    let line = e.status.clone();
    let kept = stroke(&wall, "keep_sketch", "guest-phone");
    let vote = r#"{"round_id":1,"choice":0}"#;
    for (path, body) in [
        ("/api/sketch/stroke", kept.as_str()),
        ("/api/game/crowd/vote", vote),
    ] {
        let mut s = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        write!(
            s,
            "GET /api/v1/events HTTP/1.1\r\nHost: x\r\nAuthorization: Bearer {guest}\r\nConnection: close\r\n\r\n"
        )
        .unwrap();
        let mut seen = String::new();
        let page = event(&mut s, &mut seen, "state")["client"]
            .as_str()
            .unwrap()
            .to_string();
        let head = format!("{seat}X-Lumap-Client: {page}\r\nX-Lumap-Action-Id: tap-1\r\n");
        let old = body.replacen('{', r#"{"party":0,"#, 1);
        let resp = post_as(&e, path, &guest, &head, &old);
        assert_eq!(status(&resp), 202, "{path}: {resp}");
        e.poll_remote(1.0);
        let done = event(&mut s, &mut seen, "done");
        assert_eq!(done["ok"], false, "{path}: {done}");
        assert_eq!(
            done["error"], "The party is over, so this was not done.",
            "{path}"
        );
    }
    assert!(e.active_sketch_strokes(Some(&wall), 1.0).is_empty());
    assert_eq!(e.status, line, "nothing is said at the computer");
}

#[test]
fn a_guest_who_came_by_an_invite_link_draws_and_votes_nothing_after_partys_over() {
    use lumap_control::web::phones::{InviteLifetime, INVITE_ENDED};
    use lumap_core::arcade::crowd::{Choice, CrowdPrompt};
    let dir = tempfile::tempdir().unwrap();
    let (mut e, _owner, _game) = party_room(&dir);
    let wall = e.project.surfaces[0].id.clone();
    assert!(e.set_allow_guest_sketch(true));
    let link = e.create_phone_invite(RemoteRole::Guest, InviteLifetime::UntilClosed);
    let open = serde_json::json!({ "invite": link.code }).to_string();
    let resp = post_as(&e, "/api/phones/invite/redeem", "", "", &open);
    assert_eq!(status(&resp), 200, "{resp}");
    // The phone's own key, as its browser keeps it.
    let phone = resp.split("lumap_session=").nth(1).unwrap();
    let phone = phone.split(';').next().unwrap().to_string();
    let seat = seat_cookie(&post_as(&e, "/api/game/join", &phone, "", "{}"));
    e.poll_remote(0.5);
    assert_eq!(e.phone_seat_map().len(), 1);
    let choices = ["Fast", "Slow"].map(|label| Choice {
        id: label.to_ascii_lowercase(),
        label: label.into(),
        rgb: None,
    });
    let prompt = CrowdPrompt {
        round_id: 1,
        prompt: "Crowd vote".into(),
        choices,
        seconds_left: 10.0,
    };
    e.crowd_aggregator().start_round(1, prompt);

    // A stroke and a vote are answered and queued, and the party ends before lumap looks.
    let kept = stroke(&wall, "keep_sketch", "guest-phone");
    let vote = r#"{"round_id":1,"choice":0}"#;
    for (path, body) in [
        ("/api/sketch/stroke", kept.as_str()),
        ("/api/game/crowd/vote", vote),
    ] {
        let resp = post_as(&e, path, &phone, &seat, body);
        assert_eq!(status(&resp), 200, "{path}: {resp}");
    }
    assert_eq!(e.party_over().len(), 1, "the invited phone went home");
    e.poll_remote(1.0);
    assert!(e.active_sketch_strokes(Some(&wall), 1.0).is_empty());
    assert_eq!(e.crowd_aggregator().snapshot().tally.votes, [0, 0]);
    assert!(e.phone_seat_map().is_empty());

    // Neither its key nor the link lets it in again, and the link says why.
    let resp = post_as(&e, "/api/sketch/stroke", &phone, &seat, &kept);
    assert_eq!(status(&resp), 401, "{resp}");
    let resp = post_as(&e, "/api/phones/invite/redeem", "", "", &open);
    assert_eq!(status(&resp), 401, "{resp}");
    assert!(resp.contains(INVITE_ENDED), "{resp}");
}

#[test]
fn a_guests_vote_and_cheer_sent_before_partys_over_count_nothing_and_the_owners_vote_counts() {
    use lumap_core::arcade::crowd::{Choice, CrowdPrompt};
    let dir = tempfile::tempdir().unwrap();
    let (mut e, owner, game) = party_room(&dir);
    let owner_seat = seat_cookie(&post_as(&e, "/api/game/join", &owner, "", "{}"));
    let guest_seat = seat_cookie(&post_as(&e, "/api/game/join", &game, "", "{}"));
    e.poll_remote(0.5);
    assert_eq!(e.phone_seat_map().len(), 2);
    let prompt = |round_id| CrowdPrompt {
        round_id,
        prompt: "Crowd vote".into(),
        choices: ["Fast", "Slow"].map(|label| Choice {
            id: label.to_ascii_lowercase(),
            label: label.into(),
            rgb: None,
        }),
        seconds_left: 10.0,
    };
    e.crowd_aggregator().start_round(1, prompt(1));

    // The guest votes and cheers; the session has not looked yet when the party ends.
    let vote = r#"{"round_id":1,"choice":0}"#;
    let resp = post_as(&e, "/api/game/crowd/vote", &game, &guest_seat, vote);
    assert_eq!(status(&resp), 200, "{resp}");
    let resp = post_as(&e, "/api/game/crowd/cheer", &game, &guest_seat, "{}");
    assert_eq!(status(&resp), 200, "{resp}");
    e.party_over();
    e.poll_remote(1.0);
    let after = e.crowd_aggregator().snapshot();
    assert_eq!(after.tally.votes, [0, 0], "the guest's vote did not count");
    assert_eq!(after.total_cheers, 0, "nor did the guest's cheer");
    assert_eq!(after.round_id, 0, "the open vote ended with the party");

    // The next round counts the owner's vote, which is never from an ended party.
    e.crowd_aggregator().start_round(2, prompt(2));
    let resp = post_as(
        &e,
        "/api/game/crowd/vote",
        &owner,
        &owner_seat,
        r#"{"round_id":2,"choice":1}"#,
    );
    assert_eq!(status(&resp), 200, "{resp}");
    e.poll_remote(1.1);
    assert_eq!(e.crowd_aggregator().snapshot().tally.votes, [0, 1]);
}

#[test]
fn a_guests_flood_of_joins_stops_at_the_crowd_cap_and_the_owner_still_joins() {
    use lumap_core::arcade::lobby::MAX_CROWD;
    let dir = tempfile::tempdir().unwrap();
    // One seat: everyone after the first waits in the Crowd.
    let mut e = editor(&dir, GameKind::RoomBreaker);
    join(&mut e, "player", false);
    for i in 0..(MAX_CROWD * 3) {
        join(&mut e, &format!("flood-{i}"), false);
    }
    assert_eq!(e.phone_crowd_count(), MAX_CROWD);
    let heard = with_seats(e.session_id, |hub| hub.crowd_heard.len());
    assert_eq!(
        heard, MAX_CROWD,
        "a phone not put in line is not remembered"
    );
    join(&mut e, "owner", true);
    assert!(with_seats(e.session_id, |hub| hub.lobby.is_crowd("owner")));
    assert!(e.is_phone_host("owner", true));
    assert_eq!(e.phone_crowd_count(), MAX_CROWD);
}

#[test]
fn a_phone_that_presses_leave_game_gives_its_seat_back_at_once() {
    let dir = tempfile::tempdir().unwrap();
    let mut e = editor(&dir, GameKind::RoomBreaker);
    e.start_ephemeral_remote();
    let url = e.remote_role_url(RemoteRole::Game).unwrap();
    let game = url.split("token=").nth(1).unwrap()[..32].to_string();
    let player = seat_cookie(&remote_post(&e, "/api/game/join", &game));
    e.poll_remote(1.0);
    assert_eq!(e.phone_seat_map().len(), 1);

    // Another phone watching, and the player stopping to watch, take nobody's seat.
    let watch = r#"{"watch":true}"#;
    let path = "/api/game/crowd/watch";
    assert_eq!(status(&post_as(&e, path, &game, "", watch)), 200);
    e.poll_remote(1.1);
    assert_eq!(e.phone_seat_map().len(), 1);
    let off = post_as(&e, path, &game, &player, r#"{"watch":false}"#);
    assert_eq!(status(&off), 200);
    e.poll_remote(1.2);
    assert_eq!(e.phone_seat_map().len(), 1);

    // Leave game: no 20 s, the next phone that joins has the seat.
    let left = post_as(&e, path, &game, &player, watch);
    assert_eq!(status(&left), 200);
    e.poll_remote(1.3);
    assert!(e.phone_seat_map().is_empty());
    remote_post(&e, "/api/game/join", &game);
    e.poll_remote(1.4);
    assert_eq!(e.phone_seat_map().len(), 1);
    assert_eq!(e.phone_crowd_count(), 0);
}

#[test]
fn a_phone_that_never_played_can_watch_and_is_then_known_to_the_crowds_vote() {
    let dir = tempfile::tempdir().unwrap();
    let mut e = editor(&dir, GameKind::LightChase);
    e.start_ephemeral_remote();
    let url = e.remote_role_url(RemoteRole::Guest).unwrap();
    let guest = url.split("token=").nth(1).unwrap()[..32].to_string();
    let vote = r#"{"round_id":1,"choice":0}"#;
    let path = "/api/game/crowd/vote";
    // With no code lumap cannot tell one voter from another.
    assert_eq!(status(&post_as(&e, path, &guest, "", vote)), 400);
    let resp = post_as(&e, "/api/game/crowd/watch", &guest, "", r#"{"watch":true}"#);
    assert_eq!(status(&resp), 200, "{resp}");
    let cookie = seat_cookie(&resp);
    assert_eq!(status(&post_as(&e, path, &guest, &cookie, vote)), 200);
    e.poll_remote(1.0);
    assert!(e.phone_seat_map().is_empty(), "watching takes no seat");
}

#[test]
fn the_owners_phone_restarts_the_game_without_taking_a_seat() {
    let dir = tempfile::tempdir().unwrap();
    let mut e = editor(&dir, GameKind::LightChase);
    let restart = PhoneGamePacket {
        restart: true,
        ..Default::default()
    };
    let t0 = Instant::now();
    assert_eq!(
        e.apply_phone_seat_input("owner", true, restart, t0, 1.0),
        Ok(true)
    );
    assert!(e.phone_seat_map().is_empty());
    // A guest still cannot.
    join(&mut e, "host", false);
    assert!(e
        .apply_phone_seat_input("guest", false, restart, t0, 1.0)
        .is_err());
}

#[test]
fn between_rounds_quiet_phones_keep_their_seats_and_the_next_round_waits_for_them_again() {
    let dir = tempfile::tempdir().unwrap();
    // Narrow projectors: the round takes 1200 pictures, and none of them is looked at.
    let mut show = demo_project();
    for output in &mut show.outputs {
        output.width = 270;
    }
    let mut e = Editor::new(show, None);
    e.use_phone_store_dir(dir.path());
    e.start_room_game(GameKind::PaintTheRoom);
    join(&mut e, "player", false);
    let beat = PhoneGamePacket {
        heartbeat: true,
        ..Default::default()
    };
    let launch = ArcadeInput {
        launch: true,
        ..Default::default()
    };
    // Play the timed round to its end, the phone sending all the while.
    let mut t = Instant::now();
    for i in 0..4000 {
        t += Duration::from_millis(50);
        e.apply_phone_seat_input("player", false, beat, t, 1.0)
            .unwrap();
        let input = if i == 0 {
            launch
        } else {
            ArcadeInput::default()
        };
        e.tick_builtin_game(t, input);
        if e.builtin_game_hud().unwrap().game_over {
            break;
        }
    }
    assert!(
        e.builtin_game_hud().unwrap().game_over,
        "a timed round ends"
    );

    // The phone stops sending when the round is over: nobody is waited for or put out.
    for _ in 0..3 {
        t += Duration::from_secs(15);
        assert!(e.check_phone_heartbeats(t).is_empty());
        assert!(!e.game.paused);
    }
    assert_eq!(e.phone_seat_map().get("player"), Some(&1));

    e.restart_builtin_game();
    assert!(e
        .check_phone_heartbeats(t + Duration::from_secs(2))
        .is_empty());
    assert_eq!(e.check_phone_heartbeats(t + Duration::from_secs(4)), [1]);
}

#[test]
fn input_sent_before_leave_game_and_heard_after_it_takes_no_seat() {
    let dir = tempfile::tempdir().unwrap();
    let mut e = editor(&dir, GameKind::RoomBreaker);
    e.start_ephemeral_remote();
    let url = e.remote_role_url(RemoteRole::Game).unwrap();
    let game = url.split("token=").nth(1).unwrap()[..32].to_string();
    let player = seat_cookie(&remote_post(&e, "/api/game/join", &game));
    let send = |e: &mut Editor, path: &str, body: &str, now: f64| {
        assert_eq!(status(&post_as(e, path, &game, &player, body)), 200);
        e.poll_remote(now);
    };
    let input = "/api/game/input";
    send(&mut e, input, r#"{"steer":1,"seq":100}"#, 1.0);
    assert_eq!(e.phone_seat_map().len(), 1);
    send(
        &mut e,
        "/api/game/crowd/watch",
        r#"{"watch":true,"seq":103}"#,
        1.1,
    );
    assert!(e.phone_seat_map().is_empty());

    // The last move and the last heartbeat come in after it.
    send(&mut e, input, r#"{"steer":0,"seq":101}"#, 1.2);
    send(&mut e, input, r#"{"heartbeat":true,"seq":102}"#, 1.3);
    assert!(e.phone_seat_map().is_empty(), "the phone has left");

    // Play again: it sits down as before.
    send(&mut e, "/api/game/join", "{}", 2.0);
    send(&mut e, input, r#"{"steer":1,"seq":104}"#, 2.1);
    assert_eq!(e.phone_seat_map().len(), 1);
}

#[test]
fn a_flood_of_made_up_phones_leaves_a_new_phones_vote_its_place() {
    use lumap_control::web::crowd::{CrowdRouteAction, MAX_CROWD_SLOTS};
    use lumap_core::arcade::crowd::{Choice, CrowdPrompt};
    let dir = tempfile::tempdir().unwrap();
    let (mut e, _owner, game) = party_room(&dir);
    let prompt = CrowdPrompt {
        round_id: 1,
        prompt: "Crowd vote".into(),
        choices: [Choice::new("fast", "Fast"), Choice::new("slow", "Slow")],
        seconds_left: 10.0,
    };
    // A script at one address has watched, as the web route queues it, under 300 ids, and
    // voted with every place that gave it.
    e.crowd_aggregator().start_round(1, prompt);
    for i in 0..300 {
        let phone_id = format!("made-up-{i}");
        for action in [
            CrowdRouteAction::Watch {
                phone_id: phone_id.clone(),
                watching: true,
                seat_id: None,
                seq: None,
            },
            CrowdRouteAction::Vote {
                phone_id: phone_id.clone(),
                round_id: 1,
                choice: 1,
            },
        ] {
            let sent = RemoteCommand::Crowd(CrowdRouteAction::From {
                address: [192, 0, 2, 1].into(),
                action: Box::new(action),
            });
            let _ = e.run_remote_command(sent, 1.0);
        }
    }
    let votes = e.crowd_aggregator().snapshot().tally.votes;
    assert_eq!(votes, [0, MAX_CROWD_SLOTS as u32], "one vote a place");

    // A real phone watches and votes over the real socket, from another address.
    let watch = post_as(&e, "/api/game/crowd/watch", &game, "", r#"{"watch":true}"#);
    assert_eq!(status(&watch), 200, "{watch}");
    let seat = seat_cookie(&watch);
    let vote = r#"{"round_id":1,"choice":0}"#;
    let resp = post_as(&e, "/api/game/crowd/vote", &game, &seat, vote);
    assert_eq!(status(&resp), 200, "{resp}");
    e.poll_remote(2.0);
    let votes = e.crowd_aggregator().snapshot().tally.votes;
    assert_eq!(votes, [1, MAX_CROWD_SLOTS as u32 - 1]);
}
