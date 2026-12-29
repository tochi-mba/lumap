#![allow(clippy::unwrap_used)]

use super::*;
use lumap_core::project::{demo_project, Brush, Source};

/// An editor whose show has the paint `id`, drawn by `input`, with three strokes on it. Each
/// test names its own: what is painted is known by that name across the process.
fn painted(id: &str, input: PaintInput) -> Editor {
    let mut project = demo_project();
    project.sources.push(Source {
        id: id.into(),
        kind: SourceKind::Paint {
            projector: "left".into(),
            input,
            brush: Brush::default(),
            color: [1.0; 4],
            size: 8.0,
            fade_seconds: 0.0,
        },
    });
    // As the thread that draws it does.
    room::bring_paint_back(id);
    room::note_strokes(id, 3);
    Editor::new(project, None)
}

#[test]
fn one_undo_brings_wiped_paint_back_and_the_next_undoes_the_edit_before() {
    let mut e = painted("paint-undo", PaintInput::Hand);
    e.add_source(SourceKind::Solid { color: [1.0; 4] });
    let sources = e.project.sources.len();
    assert!(e.wipe_hand_paint());
    assert_eq!(e.status, "The paint is wiped. Undo brings it back.");
    assert_eq!(e.undo_name(), Some("Wipe the paint"));
    assert!(e.undo());
    assert_eq!(e.status, "The paint is back.");
    assert!(!e.can_bring_paint_back());
    assert_eq!(e.project.sources.len(), sources, "no edit was undone");
    assert!(e.undo());
    assert_eq!(e.project.sources.len(), sources - 1);
}

#[test]
fn an_edit_made_after_a_wipe_is_undone_first() {
    let mut e = painted("paint-then-edit", PaintInput::Hand);
    assert!(e.wipe_hand_paint());
    e.add_source(SourceKind::Solid { color: [1.0; 4] });
    let sources = e.project.sources.len();
    assert_ne!(e.undo_name(), Some("Wipe the paint"));
    assert!(e.undo());
    assert_eq!(e.project.sources.len(), sources - 1);
    assert_eq!(e.undo_name(), Some("Wipe the paint"));
    assert!(e.undo());
    assert!(!e.can_undo());
}

#[test]
fn a_wipe_can_be_undone_in_a_live_show_and_an_edit_cannot() {
    let mut e = painted("paint-live", PaintInput::Hand);
    e.add_source(SourceKind::Solid { color: [1.0; 4] });
    e.show_mode = true;
    assert!(e.wipe_hand_paint());
    assert!(e.undo());
    assert!(!e.undo());
}

#[test]
fn wiping_nothing_leaves_nothing_to_undo() {
    let mut e = painted("paint-empty", PaintInput::Hand);
    room::note_strokes("paint-empty", 0);
    assert!(e.wipe_hand_paint(), "it runs");
    assert!(!e.can_bring_paint_back() && !e.can_undo());
    assert!(!e.wipe_paint(&["paint-nobody".into()]));
}

#[test]
fn a_fist_wipes_only_what_hands_painted() {
    let mut e = painted("paint-torch", PaintInput::Light);
    assert!(!e.wipe_hand_paint());
    assert!(!e.can_bring_paint_back());
    assert!(e.wipe_paint(&["paint-torch".into()]));
    assert!(e.can_bring_paint_back());
}

#[test]
fn a_live_show_has_the_ring_only_when_somebody_asked_for_it() {
    // Paint drawn by hand is no such wish: the paint itself shows where the hand is.
    let mut e = painted("paint-ring", PaintInput::Hand);
    let at = (Vec2::new(0.25, 0.5), true);
    e.hand_cursor.insert("left".into(), at);
    assert_eq!(e.hand_ring("left"), Some(at));
    assert_eq!(e.hand_ring("right"), None);
    e.show_mode = true;
    assert_eq!(e.hand_ring("left"), None);
    e.project.camera.hand_ring_live = true;
    assert_eq!(e.hand_ring("left"), Some(at));
}

#[test]
fn a_hand_that_is_only_tried_has_its_ring_and_moves_nothing() {
    let mut e = painted("paint-tried", PaintInput::Hand);
    e.hands.trying = true;
    e.hands
        .tried
        .insert("left".into(), (Vec2::new(0.5, 0.5), false));
    assert!(e.hand_ring("left").is_some());
    assert!(e.hand_cursor.is_empty());
    e.hands.trying = false;
    assert_eq!(e.hand_ring("left"), None);
}

#[test]
fn external_show_game_port_asks_first_for_localhost_loopback_and_lan() {
    use lumap_core::game_port_consent::default_send_hands_ticked;

    assert!(!default_send_hands_ticked(ShowOrigin::External));
    assert!(default_send_hands_ticked(ShowOrigin::MadeHere));

    for host in [
        "localhost",
        "127.0.0.1",
        "::1",
        "[::1]",
        "0.0.0.0",
        "192.168.1.44",
    ] {
        let mut e = Editor::new(demo_project(), None);
        e.project.game.enabled = true;
        e.project.game.stream_vision = true;
        e.project.game.osc_host = host.into();
        e.project.game.osc_port = 9000;

        // Unknown origin fails closed as External; neither gate allows sending before a yes.
        assert!(!e.hands_may_follow_for_game(), "{host}");
        assert!(!e.game_messages_may_go(), "{host}");
        assert!(
            matches!(e.game_port_decision(), SendDecision::AskFirst { .. }),
            "expected AskFirst for {host}"
        );

        // Approving allows only this exact host and port.
        assert!(e.approve_game_port(), "{host}");
        assert!(e.hands_may_follow_for_game(), "{host}");
        e.project.game.osc_port = 9001;
        assert!(
            !e.hands_may_follow_for_game(),
            "different port must ask again for {host}"
        );

        // Revoking withdraws permission immediately.
        e.project.game.osc_port = 9000;
        e.revoke_game_port();
        assert!(!e.hands_may_follow_for_game(), "revoked {host}");
    }
}

#[test]
fn made_here_show_allows_loopback_but_still_asks_for_lan_ports() {
    let mut e = Editor::new(demo_project(), None);
    e.set_game_show_origin(ShowOrigin::MadeHere);
    e.project.game.enabled = true;
    e.project.game.stream_vision = true;
    e.project.game.osc_host = "127.0.0.1".into();
    e.project.game.osc_port = 9000;
    assert_eq!(e.game_port_decision(), SendDecision::Allow);
    assert!(e.hands_may_follow_for_game());

    e.project.game.osc_host = "192.0.2.7".into();
    let SendDecision::AskFirst { prompt } = e.game_port_decision() else {
        panic!("expected AskFirst for LAN host even when made here");
    };
    assert!(!prompt.is_local);
    assert!(!e.hands_may_follow_for_game());

    // Invalid port is refused cleanly.
    e.project.game.osc_port = 0;
    assert!(matches!(
        e.game_port_decision(),
        SendDecision::Refuse { .. }
    ));
    assert!(!e.approve_game_port());
}

#[test]
fn set_hands_enabled_off_mentions_dark_wall_only_when_blackout_is_on() {
    let mut e = Editor::new(demo_project(), None);
    assert!(e.set_hands_enabled(false, 1.0));
    assert_eq!(e.status, HANDS_OFF_STATUS);

    assert!(e.set_hands_enabled(true, 2.0));
    e.project.blackout = true;
    assert!(e.set_hands_enabled(false, 3.0));
    assert_eq!(e.status, format!("{HANDS_OFF_STATUS}{BLACKOUT_KEPT_NOTE}"));
}

#[test]
fn editor_people_and_hands_accessors_keep_dimming_held_when_unsure() {
    let mut e = Editor::new(demo_project(), None);
    assert!(e.people().is_empty());
    assert!(e.hands().is_empty());
    assert!(!e.keep_dimmed_by_people());

    let snap = crate::vision_people::PeopleSnapshot::from_tracks_with_notice(
        vec![crate::vision::Track {
            id: 42,
            sharp: Vec2::new(1.2, 0.8),
            drawn: Vec2::new(1.2, 0.8),
            vel: Vec2::ZERO,
            last_taken: 1.0,
            last_arrived: 1.1,
            state: crate::vision::TrackState::Guessed,
            cameras: vec!["cam-a".into()],
            steering_camera: Some("cam-a".into()),
            count_only: false,
            delay_hints: Vec::new(),
        }],
        vec![crate::vision::Track {
            id: 7,
            sharp: Vec2::new(0.9, 0.6),
            drawn: Vec2::new(0.9, 0.6),
            vel: Vec2::ZERO,
            last_taken: 1.0,
            last_arrived: 1.1,
            state: crate::vision::TrackState::Seen,
            cameras: vec!["cam-b".into()],
            steering_camera: Some("cam-b".into()),
            count_only: false,
            delay_hints: Vec::new(),
        }],
        Some(14.0),
        Some("Two cameras disagree by 14 cm near the door. Check them.".into()),
    );
    e.set_people_snapshot(snap);
    assert_eq!(e.people().len(), 1);
    assert_eq!(e.hands().len(), 1);
    assert!(e.keep_dimmed_by_people());
    assert_eq!(
        e.people_snapshot().disagreement_notice.as_deref(),
        Some("Two cameras disagree by 14 cm near the door. Check them.")
    );
    assert_eq!(e.people_osc_messages()[0].0, "/people/count");
}
