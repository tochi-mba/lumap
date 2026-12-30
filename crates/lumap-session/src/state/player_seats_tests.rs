use super::*;
use lumap_control::web::RemoteCommand;
use lumap_core::project::demo_project;

#[test]
fn two_cookies_move_independent_cursors_third_copied_link_gets_own_seat_and_guest_restart_rejected()
{
    let mut e = Editor::new(demo_project(), None);
    e.start_room_game(GameKind::LightChase);
    let t0 = Instant::now();
    e.reset_phone_seats(GameKind::LightChase, 0.0);

    let j1 = e.join_phone_seat("cookie-a", false, t0, 1.0);
    let j2 = e.join_phone_seat("cookie-b", false, t0, 2.0);
    let j3 = e.join_phone_seat("cookie-c", false, t0, 3.0);
    assert_eq!((j1.seat, j2.seat, j3.seat), (1, 2, 3));
    assert!(j1.is_host && !j2.is_host && !j3.is_host);
    assert_ne!(j1.rgb, j2.rgb);
    assert_ne!(j2.rgb, j3.rgb);

    let pkt = |steer: Option<f32>, steer_y: Option<f32>, seq: u64| PhoneGamePacket {
        steer,
        steer_y,
        seq: Some(seq),
        ..Default::default()
    };
    let mut launch_pkt = pkt(None, None, 1);
    launch_pkt.launch = true;
    assert!(e
        .apply_phone_seat_input("cookie-a", false, launch_pkt, t0, 3.1)
        .unwrap());

    assert!(e
        .apply_phone_seat_input("cookie-a", false, pkt(Some(-1.0), None, 2), t0, 3.2)
        .unwrap());
    assert!(e
        .apply_phone_seat_input("cookie-b", false, pkt(Some(1.0), None, 1), t0, 3.2)
        .unwrap());
    assert!(e
        .apply_phone_seat_input("cookie-c", false, pkt(Some(0.5), Some(1.0), 1), t0, 3.2)
        .unwrap());
    // Stale packet on cookie-a (seq 1 <= 2) must NOT overwrite steer = -1.0.
    assert!(!e
        .apply_phone_seat_input("cookie-a", false, pkt(Some(1.0), None, 1), t0, 3.25)
        .unwrap());

    let mut frame = ArcadeInput::default();
    e.merge_phone_seats_input(t0 + Duration::from_millis(50), &mut frame);
    assert!((frame.axis_x + 1.0).abs() < 1e-5);
    assert!((frame.player2.unwrap().axis_x - 1.0).abs() < 1e-5);
    assert!((frame.more[0].unwrap().axis_x - 0.5).abs() < 1e-5);
    assert!((frame.more[0].unwrap().axis_y - 1.0).abs() < 1e-5);

    // 0.2 s center decay on late network.
    let mut decayed = ArcadeInput::default();
    e.merge_phone_seats_input(t0 + Duration::from_millis(250), &mut decayed);
    assert!(decayed.axis_x.abs() < 1e-5);
    assert!(decayed.player2.is_none());

    // Non-host guest restart must be rejected.
    let err = e
        .apply_phone_seat_input(
            "cookie-b",
            false,
            PhoneGamePacket {
                restart: true,
                seq: Some(2),
                ..Default::default()
            },
            t0,
            3.5,
        )
        .unwrap_err();
    assert!(err.contains("host"));

    // Host restart succeeds.
    assert!(e
        .apply_phone_seat_input(
            "cookie-a",
            false,
            PhoneGamePacket {
                restart: true,
                seq: Some(3),
                ..Default::default()
            },
            t0,
            3.6
        )
        .unwrap());
}

#[test]
fn twenty_second_empty_join_shows_wifi_hint_and_missing_heartbeat_pauses_at_three_seconds() {
    let mut e = Editor::new(demo_project(), None);
    e.start_room_game(GameKind::LightChase);
    let t0 = Instant::now();
    e.reset_phone_seats(GameKind::LightChase, 10.0);

    assert_eq!(e.phone_join_diagnostic(25.0), None);
    let hint = e.phone_join_diagnostic(30.5).unwrap();
    assert!(hint.contains("Is the phone on the same Wi-Fi?"));

    e.join_phone_seat("p1", false, t0, 31.0);
    assert_eq!(e.phone_join_diagnostic(32.0), None);
    assert!(e
        .check_phone_heartbeats(t0 + Duration::from_secs(2))
        .is_empty());
    assert_eq!(
        e.check_phone_heartbeats(t0 + Duration::from_secs(3)),
        vec![1]
    );
    assert!(e.game.paused);

    // Heartbeat resumes play cleanly.
    assert!(e
        .apply_phone_seat_input(
            "p1",
            false,
            PhoneGamePacket {
                heartbeat: true,
                ..Default::default()
            },
            t0 + Duration::from_millis(3100),
            34.1
        )
        .unwrap());
    assert!(!e.game.paused);

    // Quiet again: the game waits, and the waiting runs through the game's own tick while
    // paused, until the phone gives its seat back and the game goes on without it.
    let quiet_from = t0 + Duration::from_millis(3100);
    e.tick_builtin_game(quiet_from + Duration::from_secs(4), ArcadeInput::default());
    assert!(e.game.paused, "a phone quiet for 4 s is waited for");
    assert_eq!(e.phone_seat_map().get("p1"), Some(&1));
    e.tick_builtin_game(quiet_from + Duration::from_secs(19), ArcadeInput::default());
    assert!(e.game.paused, "still within its 20 s");
    e.tick_builtin_game(quiet_from + Duration::from_secs(20), ArcadeInput::default());
    assert!(!e.game.paused, "the game goes on without the quiet phone");
    assert!(e.phone_seat_map().is_empty());
    assert!(e.phone_seats_snapshot(60.0).is_empty());
}

fn remote_join(e: &mut Editor, seat_id: &str) {
    e.run_remote_command(
        RemoteCommand::GameJoin {
            seat_id: seat_id.into(),
            is_full: false,
        },
        1.0,
    )
    .unwrap();
}

fn remote_heartbeat(e: &mut Editor, seat_id: &str) {
    e.run_remote_command(
        RemoteCommand::GameInput {
            steer: None,
            pointer_x: None,
            launch: false,
            restart: false,
            steer_y: None,
            pointer_y: None,
            seat_id: Some(seat_id.into()),
            seq: None,
            heartbeat: true,
            is_full: false,
        },
        2.0,
    )
    .unwrap();
}

#[test]
fn a_quiet_phone_gives_its_seat_back_and_the_waiting_phone_plays() {
    let mut e = Editor::new(demo_project(), None);
    // One seat: Room Breaker is a one-player game, so the second phone waits in the crowd.
    e.start_room_game(GameKind::RoomBreaker);
    remote_join(&mut e, "quiet");
    let t0 = Instant::now();
    remote_heartbeat(&mut e, "waiting");
    assert_eq!(e.phone_seat_map().get("quiet"), Some(&1));
    assert_eq!(e.phone_crowd_count(), 1);

    e.tick_builtin_game(t0 + Duration::from_secs(4), ArcadeInput::default());
    assert!(e.game.paused, "the quiet phone is waited for");

    // Restart by hand: the next tick waits for the phone again, it is within its 20 s.
    e.restart_builtin_game();
    assert!(!e.game.paused);
    e.tick_builtin_game(t0 + Duration::from_secs(5), ArcadeInput::default());
    assert!(
        e.game.paused,
        "restart alone does not forget a phone that may come back"
    );

    // Ticks go on while paused; at 20 s of silence the seat is given back.
    e.tick_builtin_game(t0 + Duration::from_secs(21), ArcadeInput::default());
    assert!(
        !e.game.paused,
        "the game no longer waits for the quiet phone"
    );
    assert!(!e.phone_seat_map().contains_key("quiet"));
    e.tick_builtin_game(t0 + Duration::from_secs(22), ArcadeInput::default());
    assert!(!e.game.paused, "and does not pause for it again");

    // The phone that waited in the crowd takes the seat with its next packet.
    remote_heartbeat(&mut e, "waiting");
    assert_eq!(e.phone_seat_map().get("waiting"), Some(&1));
    assert_eq!(e.phone_crowd_count(), 0);
    assert!(e.is_phone_host("waiting", false));

    // The quiet phone coming back is a new player: it waits now, the seat is taken.
    remote_heartbeat(&mut e, "quiet");
    assert_eq!(e.phone_crowd_count(), 1);
    assert_eq!(e.phone_seat_map().get("waiting"), Some(&1));
}

#[test]
fn a_game_the_owner_paused_stays_paused_however_long_the_phones_are_down() {
    let mut e = Editor::new(demo_project(), None);
    e.start_room_game(GameKind::RoomBreaker);
    let t0 = Instant::now();
    remote_join(&mut e, "player");
    e.tick_builtin_game(t0, ArcadeInput::default());
    assert!(!e.game.paused);

    // The owner pauses for a break; the phone is put down and goes quiet.
    e.pause_builtin_game(true);
    for s in [1, 4, 10, 21, 25, 60] {
        e.tick_builtin_game(t0 + Duration::from_secs(s), ArcadeInput::default());
        assert!(
            e.builtin_game_paused(),
            "still paused by the owner at {s} s"
        );
    }
    assert_eq!(
        e.phone_seat_map().get("player"),
        Some(&1),
        "no phone is timed out while the owner has paused"
    );

    // The owner resumes: the phone's clock starts again from here, so the game neither
    // waits for it straight away nor takes its seat.
    e.pause_builtin_game(false);
    e.tick_builtin_game(t0 + Duration::from_secs(61), ArcadeInput::default());
    assert!(!e.game.paused, "a fresh 3 s from the resume");
    e.tick_builtin_game(t0 + Duration::from_secs(64), ArcadeInput::default());
    assert!(
        e.game.paused,
        "quiet 3 s after the resume: waited for again"
    );
    assert_eq!(e.phone_seat_map().get("player"), Some(&1));
}

#[test]
fn the_owner_pausing_while_the_game_waits_for_a_phone_makes_the_pause_theirs() {
    let mut e = Editor::new(demo_project(), None);
    e.start_room_game(GameKind::RoomBreaker);
    let t0 = Instant::now();
    remote_join(&mut e, "player");
    e.tick_builtin_game(t0 + Duration::from_secs(4), ArcadeInput::default());
    assert!(e.game.paused, "waiting for the quiet phone");

    e.pause_builtin_game(true);
    // The phone comes back: only the owner's Resume ends the pause now.
    remote_heartbeat(&mut e, "player");
    e.tick_builtin_game(t0 + Duration::from_secs(5), ArcadeInput::default());
    assert!(e.builtin_game_paused());
    e.tick_builtin_game(t0 + Duration::from_secs(30), ArcadeInput::default());
    assert!(e.builtin_game_paused(), "nor every seat being given back");
    e.pause_builtin_game(false);
    assert!(!e.game.paused);
}
