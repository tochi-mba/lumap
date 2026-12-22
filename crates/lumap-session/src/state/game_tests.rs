#![allow(clippy::unwrap_used)]

use super::*;
use lumap_core::project::{demo_project, Piece};
use lumap_sources::{Frame, FrameSource, StaticSource};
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
    // The game holds the light bar while it runs; the show's lamp settings stay as they were.
    assert_eq!(e.game.dev.osc_lightbar, Some(([10, 20, 30], 15, 20)));
    assert_eq!(e.project.game.lightbar.flash_on, 0);
    assert_eq!(e.project.game.lightbar.flash_off, 0);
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
fn arcade_frame_source_draws_once_for_each_change_and_never_into_a_frame_still_held() {
    let mut e = Editor::new(demo_project(), None);
    e.start_builtin_game();
    let arcade = Arc::clone(e.game.arcade.as_ref().unwrap());
    let mut src = ArcadeFrameSource::new(
        Arc::clone(&arcade),
        lumap_core::arcade::Dark::default(),
        e.session_crowd_controller(),
    );
    let launch = ArcadeInput {
        launch: true,
        ..ArcadeInput::default()
    };

    // Two projectors side by side: twice as wide for its height as one projector's picture.
    let needed = 1920 * 540 * 4;
    let f1 = src.frame(0.0).unwrap();
    assert_eq!((f1.width, f1.height, f1.rgba.len()), (1920, 540, needed));
    // Asked again with nothing changed in the game, it is the same frame, not drawn again.
    let again = src.frame(0.016).unwrap();
    assert!(Arc::ptr_eq(&f1, &again));
    drop(again);

    // A step is a new picture in a new frame, so the GPU takes it up.
    arcade.lock().unwrap().step(0.016, launch);
    let f2 = src.frame(0.032).unwrap();
    assert!(!Arc::ptr_eq(&f1, &f2));
    assert_eq!((f2.width, f2.height, f2.rgba.len()), (1920, 540, needed));
    assert_ne!(f1.rgba, f2.rgba, "the ball is away and its prompt is gone");
    assert!(Arc::ptr_eq(&f2, &src.frame(0.04).unwrap()));
    // So is a new game.
    arcade.lock().unwrap().restart();
    let f3 = src.frame(0.048).unwrap();
    assert!(!Arc::ptr_eq(&f2, &f3) && !Arc::ptr_eq(&f1, &f3));

    // Round the ring with every frame so far still held: none is drawn over or emptied.
    let first = f1.rgba.clone();
    let held = [f1, f2, f3];
    for i in 0..4 {
        arcade.lock().unwrap().step(0.016, ArcadeInput::default());
        let next = src.frame(0.064 + f64::from(i) * 0.016).unwrap();
        assert_eq!(next.rgba.len(), needed);
        assert!(held.iter().all(|h| !Arc::ptr_eq(h, &next)));
    }
    assert!(held.iter().all(|h| h.rgba.len() == needed));
    assert_eq!(held[0].rgba, first);
}

#[test]
fn the_built_in_game_is_drawn_in_the_shape_of_what_it_is_shown_on() {
    // One projector: 16 to 9.
    let mut e = Editor::new(demo_project(), None);
    e.project.outputs[1].enabled = false;
    e.start_builtin_game();
    let frame = Arc::clone(e.sources.frame(GAME_SOURCE_ID).unwrap());
    assert_eq!((frame.width, frame.height), (960, 540));

    // Given one leaning wall to itself, it has that wall's shape, and is laid out in its
    // middle: the controller's place on the stage is not a place on the wall.
    let mut e = Editor::new(demo_project(), None);
    e.project.game.surface_id = Some("wall-left".into());
    e.project.game.controller_location = Some(lumap_core::game::ControllerLocation {
        camera_pos: [0.9, 0.5],
        projector: None,
        projector_pos: None,
        stage_pos: [0.9, 0.5],
        surface_id: None,
        confidence: 0.95,
        by_hand: false,
    });
    e.start_builtin_game();
    let frame = Arc::clone(e.sources.frame(GAME_SOURCE_ID).unwrap());
    assert_eq!(frame.height, 540);
    let shape = f64::from(frame.width) / 540.0;
    assert!(shape > 1.5 && shape < 2.2, "{shape}");
    let home = e.game.arcade.as_ref().unwrap().lock().unwrap().home_x();
    assert!((home - 0.5).abs() < 1e-6, "{home}");

    // On the whole stage the game is laid out in front of the controller (at Normal, whose
    // paddle fits there; Chill's wider one stops a little further in).
    e.project.game.surface_id = None;
    e.project.game.difficulty = lumap_core::arcade::Difficulty::Normal;
    e.start_builtin_game();
    let home = e.game.arcade.as_ref().unwrap().lock().unwrap().home_x();
    assert!((home - 0.9).abs() < 1e-6, "{home}");
    assert_eq!(e.sources.frame(GAME_SOURCE_ID).unwrap().width, 1920);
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
        "GPU texture cache checks Arc::ptr_eq - must advance across poll_sources(false)"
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
    e.camera_points([0.05, 0.5], t0);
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
fn pass_it_on_lights_the_one_controller_in_the_colour_of_who_has_it() {
    use lumap_core::arcade::{player_rgb, GameKind};
    let mut e = Editor::new(demo_project(), None);
    e.project.game.lightbar.reactive = true;
    assert!(e.start_room_game_named("pass it on"));
    assert_eq!(e.builtin_game_kind(), Some(GameKind::PassItOn));
    let press = ArcadeInput {
        launch: true,
        ..ArcadeInput::default()
    };
    let t0 = Instant::now();
    let shown = |e: &Editor| e.game.game_reactive_rgb.unwrap().0;
    e.tick_builtin_game(t0 + Duration::from_millis(50), press);
    assert_eq!(shown(&e), player_rgb(1));
    for k in 2..=16 {
        e.tick_builtin_game(t0 + Duration::from_millis(k * 50), ArcadeInput::default());
    }
    assert_eq!(shown(&e), player_rgb(1), "nobody took it yet");
    e.tick_builtin_game(t0 + Duration::from_millis(850), press);
    assert_eq!(shown(&e), player_rgb(2), "the next one pressed: theirs");
    assert_eq!(e.builtin_game_hud().unwrap().lives, 3);
    e.stop_builtin_game();
    assert!(!e.builtin_game_active());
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

#[test]
fn a_game_hears_another_program_only_when_asked_and_while_lumap_is_silent() {
    use crate::jukebox::Jukebox;
    use lumap_core::soundtrack::Track;
    use lumap_sources::audio::player::FakeOut;
    use lumap_sources::live_input::now_playing::{Direct, FakeMedia, MediaReading};

    let out = FakeOut::new(0.0);
    let mut e = Editor::new(demo_project(), None);
    e.jukebox = Jukebox::new(Arc::new(out.clone()));
    let outside = Arc::new(FakeMedia::new(MediaReading {
        peak: 0.6,
        ..MediaReading::default()
    }));
    let t0 = Instant::now();
    let ms = |n: u64| t0 + Duration::from_millis(n);

    // The switch is off: another program's music is not the game's business.
    e.hear_music(ms(0));
    assert_eq!(e.live_audio_features(), LiveAudioFeatures::default());

    e.sources
        .listen_outside_with(Box::new(Direct::new(outside.clone())));
    assert!(e.send_heard_music());
    e.hear_music(ms(20));
    let heard = e.live_audio_features();
    assert!(heard.active && heard.heard, "{heard:?}");
    assert!((heard.energy - 0.6).abs() < 1e-6, "{heard:?}");

    // lumap's own sound wins, as it does for the looks, and so does a song's quiet passage.
    out.set_levels(Some([0.3, 0.2]));
    e.hear_music(ms(40));
    let own = e.live_audio_features();
    assert!(own.active && !own.heard, "{own:?}");
    assert!((own.energy - 0.3).abs() < 1e-6, "{own:?}");
    e.project.soundtrack.tracks = vec![Track {
        path: "a.flac".into(),
        title: String::new(),
        seconds: 60.0,
    }];
    out.set_levels(Some([0.0, 0.0]));
    assert!(e.toggle_music(0.0));
    e.hear_music(ms(60));
    let quiet = e.live_audio_features();
    assert!(quiet.active && !quiet.heard, "{quiet:?}");
    assert_eq!(quiet.energy, 0.0);

    // The song is over: the other program again, until it stops too.
    assert!(!e.toggle_music(1.0));
    e.hear_music(ms(80));
    assert!(e.live_audio_features().heard);
    outside.set(MediaReading::default());
    e.hear_music(ms(100));
    let silent = e.live_audio_features();
    assert!(!silent.active, "{silent:?}");
    assert_eq!((silent.beat, silent.energy), (0.0, 0.0));
}

#[test]
fn a_program_that_blocks_being_heard_gives_a_game_no_beat() {
    let mut e = Editor::new(demo_project(), None);
    assert!(e.send_heard_music());
    e.last_outside = lumap_sources::now_playing::OutsideHearing {
        level: Some(0.7),
        protected_stream: true,
        ..Default::default()
    };
    e.sources.set_audio_pulse(lumap_sources::AudioPulse {
        env: 0.7,
        bass: 0.5,
        beat_phase: 0.0,
        beat_hit: 1.0,
    });
    let blocked = e.live_audio_features();
    assert_eq!(
        blocked.beat, 0.0,
        "a beat guessed from its level could be wrong"
    );
    assert!(blocked.heard && blocked.energy > 0.0, "{blocked:?}");
    // The same pulse from a program that can be heard has its beat.
    e.last_outside.protected_stream = false;
    assert!(e.live_audio_features().beat > 0.99);
}
