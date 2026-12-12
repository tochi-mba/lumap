#![allow(clippy::unwrap_used)]

use super::*;
use lumap_core::project::{demo_project, Piece};
use lumap_sources::{Frame, StaticSource};
use std::sync::Arc;

#[test]
fn game_standing_transitions_off_waiting_fallback_live() {
    let mut e = Editor::new(demo_project(), None);
    assert_eq!(e.game_standing().phase, GamePhase::Off);

    e.toggle_game_mode(true);
    assert_eq!(e.game_standing().phase, GamePhase::Waiting);

    // With an ambient piece present and fallback enabled, offline Spout falls back to ambient.
    let sid = e.project.surfaces[0].id.clone();
    let src = e.project.sources[0].id.clone();
    e.edit_ambient(|p| {
        p.ambient.put(Piece::new("bg", &sid, &src));
    });
    assert_eq!(e.game_standing().phase, GamePhase::Fallback);

    // Once frames arrive on GAME_SOURCE_ID, Game Mode goes Live.
    e.sources.insert(
        GAME_SOURCE_ID.to_string(),
        Box::new(StaticSource(Arc::new(Frame::solid(4, 4, [255, 0, 0, 255])))),
    );
    e.sources.poll();
    assert_eq!(e.game_standing().phase, GamePhase::Live);

    e.toggle_game_mode(false);
    assert_eq!(e.game_standing().phase, GamePhase::Off);
}

#[test]
fn builtin_room_breaker_starts_ticks_restarts_and_stops() {
    let mut e = Editor::new(demo_project(), None);
    e.start_builtin_game();
    assert!(e.builtin_game_active());
    assert_eq!(e.game_standing().phase, GamePhase::Live);
    assert!(e.builtin_game_hud().unwrap().waiting_launch);

    e.tick_builtin_game(
        Instant::now(),
        ArcadeInput {
            launch: true,
            ..ArcadeInput::default()
        },
    );
    assert!(!e.builtin_game_hud().unwrap().waiting_launch);

    e.restart_builtin_game();
    assert!(e.builtin_game_hud().unwrap().waiting_launch);

    e.stop_builtin_game();
    assert!(!e.builtin_game_active());
    assert_eq!(e.game_standing().phase, GamePhase::Off);
}

#[test]
fn export_stage_kit_writes_json_and_template_png() {
    let mut e = Editor::new(demo_project(), None);
    let dir = tempfile::tempdir().unwrap();
    let out = e.export_stage_kit(dir.path()).unwrap();
    assert_eq!(out, dir.path());
    assert!(dir.path().join("stage.json").is_file());
    assert!(dir.path().join("stage_template.png").is_file());
    assert_eq!(e.game_standing().last_export.as_deref(), Some(dir.path()));
}

#[test]
fn trigger_rumble_scales_and_respects_toggle_and_blackout() {
    let mut e = Editor::new(demo_project(), None);
    assert!(e.game_rumble_control(&ParamValue::Text("portal".into())));
    let pulse = e.game.pending_rumble.take().unwrap();
    assert_eq!(pulse, RumblePulse::PORTAL);

    e.game_settings(|g| g.vibration_percent = 50);
    assert!(e.game_rumble_control(&ParamValue::Number(0.8)));
    let half = e.game.pending_rumble.take().unwrap();
    assert!((half.left - 0.4).abs() < 0.01);

    e.game_settings(|g| g.vibration = false);
    assert!(e.game_rumble_control(&ParamValue::Text("heavy".into())));
    assert!(e.game.pending_rumble.is_none());

    e.game_settings(|g| g.vibration = true);
    e.edit(|p| p.blackout = true);
    assert!(e.game_rumble_control(&ParamValue::Text("brick".into())));
    assert!(e.game.pending_rumble.is_none());

    assert!(e.game_rumble_control(&ParamValue::Text("stop".into())));
    assert!(e.game.pending_rumble.unwrap().is_stop());

    e.edit(|p| p.blackout = false);
    assert!(e.game_rumble_control(&ParamValue::Text("0.5, 0.9, 300, 12".into())));
    let mod_p = e.game.pending_rumble.take().unwrap();
    assert!((mod_p.rate_hz - 12.0).abs() < 0.01);

    assert!(e.game_lightbar_control(&ParamValue::Text("cyan".into())));
    assert_eq!(e.game.active_lightbar, [56, 189, 248]);
    assert_eq!(e.game.pending_lightbar.take(), Some(([56, 189, 248], 0, 0)));
    assert!(e.game_lightbar_control(&ParamValue::Text("10, 20, 30, 15, 20".into())));
    assert_eq!(e.project.game.lightbar.flash_on, 15);
    assert_eq!(e.project.game.lightbar.flash_off, 20);
}

#[test]
fn phone_gamepad_drives_builtin_game_and_queues_osc() {
    let mut e = Editor::new(demo_project(), None);
    let t0 = Instant::now();
    assert!(!e.apply_phone_gamepad(Some(0.5), None, true, false, t0));

    e.start_builtin_game();
    assert!(e.builtin_game_hud().unwrap().waiting_launch);
    assert!(e.apply_phone_gamepad(None, Some(0.8), true, false, t0));
    assert_eq!(e.game.pending_game_osc.len(), 2);
    assert_eq!(e.game.pending_game_osc[0].0, "/lumap/gamepad/pointer");
    assert_eq!(e.game.pending_game_osc[1].0, "/lumap/gamepad/launch");

    e.tick_builtin_game(t0 + Duration::from_millis(16), ArcadeInput::default());
    assert!(!e.builtin_game_hud().unwrap().waiting_launch);

    // Restart over phone parks back on waiting_launch and queues OSC restart.
    assert!(e.apply_phone_gamepad(None, None, false, true, t0 + Duration::from_millis(32)));
    assert!(e.builtin_game_hud().unwrap().waiting_launch);
    assert!(e
        .game
        .pending_game_osc
        .iter()
        .any(|(addr, _)| addr == "/lumap/gamepad/restart"));
}

#[test]
fn arcade_frame_source_never_emits_empty_buffer_while_previous_frame_held() {
    let mut e = Editor::new(demo_project(), None);
    e.start_builtin_game();
    let arcade = Arc::clone(e.game.arcade.as_ref().unwrap());
    let mut src = ArcadeFrameSource::new(arcade);

    let f1 = src.frame(0.0).unwrap();
    let f2 = src.frame(0.016).unwrap();
    assert_eq!(f1.width, ARCADE_WIDTH);
    assert_eq!(f1.height, ARCADE_HEIGHT);
    assert_eq!(f1.rgba.len(), (ARCADE_WIDTH * ARCADE_HEIGHT * 4) as usize);
    assert_eq!(f2.width, ARCADE_WIDTH);
    assert_eq!(f2.height, ARCADE_HEIGHT);
    assert_eq!(f2.rgba.len(), (ARCADE_WIDTH * ARCADE_HEIGHT * 4) as usize);
    assert!(
        !Arc::ptr_eq(&f1, &f2),
        "ring pool must yield a fresh Arc pointer so GPU uploads every frame"
    );
}

#[test]
fn poll_sources_false_updates_room_breaker_frames_with_new_arc_and_pixels() {
    let mut e = Editor::new(demo_project(), None);
    e.start_builtin_game();
    e.poll_sources(false);
    let frame0 = Arc::clone(e.sources.frame(GAME_SOURCE_ID).unwrap());

    let t0 = Instant::now();
    e.tick_builtin_game(
        t0,
        ArcadeInput {
            launch: true,
            right: true,
            ..ArcadeInput::default()
        },
    );
    for i in 1..=20 {
        e.tick_builtin_game(
            t0 + Duration::from_millis(i * 16),
            ArcadeInput {
                right: true,
                ..ArcadeInput::default()
            },
        );
        e.poll_sources(false);
    }
    assert!(!e.builtin_game_hud().unwrap().waiting_launch);
    let frame_after = Arc::clone(e.sources.frame(GAME_SOURCE_ID).unwrap());
    assert!(
        !Arc::ptr_eq(&frame0, &frame_after),
        "GPU texture cache checks Arc::ptr_eq — must advance across poll_sources(false)"
    );
    assert_ne!(
        frame0.rgba, frame_after.rgba,
        "launched ball + steered paddle must produce visibly updated pixels"
    );
}

#[test]
fn camera_glare_does_not_hijack_paddle_after_manual_steering() {
    let mut e = Editor::new(demo_project(), None);
    e.start_builtin_game();
    let t0 = Instant::now();
    e.game.pointer_x = Some(0.05);
    for i in 0..15 {
        e.tick_builtin_game(
            t0 + Duration::from_millis(i * 16),
            ArcadeInput {
                right: true,
                ..ArcadeInput::default()
            },
        );
    }
    let steered_frame = Arc::clone(e.sources.frame(GAME_SOURCE_ID).unwrap());
    // Feed passive camera pointer right after manual steering: paddle must NOT jump back left.
    e.tick_builtin_game(t0 + Duration::from_millis(260), ArcadeInput::default());
    let next_frame = Arc::clone(e.sources.frame(GAME_SOURCE_ID).unwrap());
    assert!(e.game.last_manual_input.is_some());
    assert_eq!(steered_frame.rgba, next_frame.rgba);
}

#[test]
fn exit_game_mode_for_content_stops_game_and_restores_normal_scene() {
    let mut e = Editor::new(demo_project(), None);
    e.start_builtin_game();
    assert!(e.builtin_game_active());
    assert!(e.exit_game_mode_for_content("Snow that settles"));
    assert!(!e.builtin_game_active());
    assert!(!e.project.game.enabled);
    assert_eq!(e.game_standing().phase, GamePhase::Off);
}
