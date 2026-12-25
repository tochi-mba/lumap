//! The host-only round rule is asked two ways: by the web route, of the state a phone was sent
//! (`roles::may_change_round_in`), and by the session, of its own seats
//! (`Editor::apply_phone_difficulty`). Both must give the same answer for every caller.

use super::*;
use lumap_control::web::roles::may_change_round_in;
use lumap_core::project::demo_project;

/// What the web route would say: the game state as the session sends it, seats and all.
fn web_allows(e: &Editor, seat_id: &str, is_full: bool, now_s: f64) -> bool {
    let game = e.build_remote_game_state().map(|mut g| {
        g.seats = e.phone_seats_snapshot(now_s);
        g
    });
    let seat = e.phone_seat_map().get(seat_id).copied();
    may_change_round_in(game.as_ref(), seat, is_full)
}

fn session_allows(e: &mut Editor, seat_id: &str, is_full: bool) -> bool {
    e.apply_phone_difficulty(seat_id, is_full, Difficulty::Normal)
        .is_ok()
}

fn assert_agree(e: &mut Editor, callers: &[(&str, bool)], now_s: f64) -> Vec<bool> {
    callers
        .iter()
        .map(|&(id, full)| {
            let web = web_allows(e, id, full, now_s);
            let session = session_allows(e, id, full);
            assert_eq!(
                web, session,
                "{id} (owner link: {full}): web {web}, session {session}"
            );
            web
        })
        .collect()
}

#[test]
fn the_web_route_and_the_session_agree_on_who_may_change_the_round() {
    let mut e = Editor::new(demo_project(), None);
    let callers = [
        ("host", false),
        ("guest", false),
        ("owner", true),
        ("stranger", false),
    ];

    // No game: nothing is guarded, both ways.
    assert_eq!(assert_agree(&mut e, &callers, 0.0), vec![true; 4]);

    // A round running and nobody seated yet: anyone may.
    e.start_room_game(GameKind::LightChase);
    let t0 = Instant::now();
    e.reset_phone_seats(GameKind::LightChase, 0.0);
    assert_eq!(assert_agree(&mut e, &callers, 0.5), vec![true; 4]);

    // Seats taken while the round runs: only the owner's own link.
    e.join_phone_seat("host", false, t0, 1.0);
    e.join_phone_seat("guest", false, t0, 1.0);
    e.join_phone_seat("owner", true, t0, 1.0);
    assert!(
        e.is_phone_host("host", false),
        "the first phone holds the host's seat"
    );
    assert_eq!(
        assert_agree(&mut e, &callers, 1.0),
        vec![false, false, true, false]
    );
}
