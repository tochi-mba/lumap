use super::*;
use egui_kittest::kittest::NodeT as _;
use crate::editor::panels::steps::arcade_banner::{EXIT, MUTE_SFX, PAUSE, PAUSED_PILL, RESUME};
use crate::editor::panels::steps::game::{
    CONNECT_OWN_GAME, DEV_SECTION, SPOUT_TOGGLE, STREAM_VISION,
};
use crate::editor::panels::steps::game_dev_ui::{
    AUTO_SYNC, CLEAR_MONITOR, HEAR_OTHERS, OSC_MONITOR, STOP_HEAR_OTHERS,
};
use crate::editor::panels::steps::game_kit::{
    role_label, GAME_KIT, KIT_CLOSE, KIT_DEPTH, KIT_EXPORT, KIT_HDRP, KIT_PHOTO, KIT_PHOTO_ASK,
    KIT_PHOTO_NO, KIT_PHOTO_YES, KIT_TITLE, KIT_TOUCHDESIGNER,
};
use crate::editor::panels::steps::locate_ui::{Status, LOCATE};
use lumap_core::game::GAME_SOURCE_ID;
use lumap_sources::{Frame, StaticSource};
use std::sync::Arc;

const PLAY_ROOM_BREAKER: &str = lumap_core::arcade::GameKind::RoomBreaker.play_label();

#[test]
fn the_game_card_toggles_mode_tracks_live_spout_and_exports_the_complete_game_kit() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().panels.dialogs = Box::new(FakeDialogs {
        folder: Some(dir.path().to_path_buf()),
        ..FakeDialogs::default()
    });

    workspace(&mut h, "Interactive");
    assert!(h.query_by_label("Interactive").is_some());
    assert!(h.query_by_label("Game Mode").is_some());
    // The game-engine controls sit in a fold for game developers (open in Studio mode).
    assert!(h.query_by_label(DEV_SECTION).is_some());
    if h.query_by_label(SPOUT_TOGGLE).is_none() {
        click(&mut h, DEV_SECTION);
    }
    assert!(h.query_by_label(SPOUT_TOGGLE).is_some());
    assert!(!h.state().editor.project.game.enabled);

    // Toggle Game Mode on -> Waiting pill appears.
    click(&mut h, SPOUT_TOGGLE);
    assert!(h.state().editor.project.game.enabled);
    assert!(h.query_by_label("Waiting").is_some());

    // Simulate incoming Spout frames -> Live pill appears.
    h.state_mut().editor.sources.insert(
        GAME_SOURCE_ID.to_string(),
        Box::new(StaticSource(Arc::new(Frame::solid(4, 4, [0, 255, 0, 255])))),
    );
    h.state_mut().editor.sources.poll_one(GAME_SOURCE_ID);
    settle(&mut h);
    assert!(h.query_by_label("Live").is_some());
    assert!(h.query_by_label_contains("Receiving Spout").is_some());

    // The feed's size shows while the game's picture arrives.
    assert!(h.query_by_label_contains("Feed 4x4").is_some());
    // Auto-sync waits for a first export.
    assert!(h.query_by_label(AUTO_SYNC).is_some());
    click(&mut h, AUTO_SYNC);
    assert!(!h.state().editor.game.dev.auto_sync);

    // The Complete Game Kit dialog opens with every pack ticked and closes again.
    click(&mut h, GAME_KIT);
    assert!(h.query_by_label(KIT_TITLE).is_some());
    click(&mut h, KIT_CLOSE);
    assert!(h.state().panels.game_kit.is_none());

    // Untick HDRP and TouchDesigner, make the logo a portal, export: stage.json v2, the template, the baked warps
    // and the chosen starter packs land in the folder FakeDialogs picks.
    click(&mut h, GAME_KIT);
    click(&mut h, KIT_HDRP);
    click(&mut h, KIT_TOUCHDESIGNER);
    click(&mut h, &role_label("logo"));
    click(&mut h, "portal");
    assert_eq!(h.state().editor.project.game.surface_role("logo"), "portal");
    click(&mut h, KIT_EXPORT);
    for rel in [
        "stage.json",
        "stage_template.png",
        "baked_warp.json",
        "warp_left.png",
        "blend_right.png",
        "unity/LumapStage.cs",
        "unity/builtin/LumapBakedWarp.shader",
        "unity/urp/LumapBakedWarpURP.shader",
        "godot/lumap_baked_warp.gdshader",
    ] {
        assert!(dir.path().join(rel).is_file(), "{rel} missing");
    }
    assert!(!dir.path().join("unity/hdrp").exists());
    assert!(!dir.path().join("touchdesigner").exists());
    let json = std::fs::read_to_string(dir.path().join("stage.json")).unwrap();
    assert!(json.contains("\"portal\""));
    assert!(h.state().panels.game_kit.is_none());
    assert!(h.query_by_label_contains("Game kit saved to").is_some());
    click(&mut h, AUTO_SYNC);
    assert!(h.state().editor.game.dev.auto_sync);

    // The OSC monitor lists what came in.
    h.state_mut().editor.note_osc(
        lumap_session::state::game_dev::OscDir::In,
        "/game/rumble",
        "\"brick\"".into(),
    );
    click(&mut h, OSC_MONITOR);
    assert!(h.query_by_label_contains("/game/rumble").is_some());
    click(&mut h, CLEAR_MONITOR);
    assert!(h.query_by_label_contains("/game/rumble").is_none());

    // Toggle checkboxes.
    click(&mut h, "Keep game window focused");
    assert!(!h.state().editor.project.game.keep_game_focus);
    click(&mut h, STREAM_VISION);
    assert!(!h.state().editor.project.game.stream_vision);
    click(&mut h, "Fallback to Ambient when game closes");
    assert!(!h.state().editor.project.game.fallback_to_ambient);
}

#[test]
fn the_developers_fold_turns_on_the_beat_of_other_programs_and_says_when_one_blocks_it() {
    use lumap_sources::live_input::system_sound::{FakeSystemSound, SoundState};
    const SONGS_ONLY: &str = "Games get the beat of lumap's songs only";
    const BLOCKED: &str = "so the game gets no beat from it";
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    workspace(&mut h, "Interactive");
    if h.query_by_label(GAME_KIT).is_none() {
        click(&mut h, DEV_SECTION);
    }
    assert!(h.query_by_label_contains(SONGS_ONLY).is_some());
    assert!(
        h.query_by_label_contains("gets the beat and loudness of what this computer plays")
            .is_some(),
        "it says what a press does"
    );
    assert!(!h.state().editor.sends_heard_music());
    click(&mut h, HEAR_OTHERS);
    assert!(h.state().editor.project.outside_music);
    assert!(h.state().editor.sends_heard_music());
    // From here a fake stands in for the computer's sound. (Put in before the press, the frames
    // with the switch off would close it.)
    let sound = FakeSystemSound::new(48_000);
    h.state_mut()
        .editor
        .sources
        .listen_outside_sound(Box::new(sound.clone()));
    settle(&mut h);
    assert!(h.query_by_label_contains(SONGS_ONLY).is_none());
    assert!(h.query_by_label(HEAR_OTHERS).is_none());
    assert!(h.query_by_label_contains(BLOCKED).is_none());

    sound.set_state(SoundState::Refused);
    h.state_mut().editor.hear_music(std::time::Instant::now());
    settle(&mut h);
    assert!(h.query_by_label_contains(BLOCKED).is_some());

    // It can be stopped here, and says where it would go when the game is somewhere else.
    click(&mut h, STOP_HEAR_OTHERS);
    assert!(!h.state().editor.sends_heard_music());
    assert!(h.state().editor.project.outside_music, "the looks go on");
    assert!(h.query_by_label(STOP_HEAR_OTHERS).is_none());
    h.state_mut().editor.project.game.osc_host = "192.0.2.7".into();
    settle(&mut h);
    assert!(h
        .query_by_label_contains("on another computer, so they go there: 192.0.2.7")
        .is_some());
}

#[test]
fn the_photo_of_the_room_is_asked_about_and_no_leaves_it_out_of_the_kit() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().panels.dialogs = Box::new(FakeDialogs {
        folder: Some(dir.path().to_path_buf()),
        ..FakeDialogs::default()
    });
    workspace(&mut h, "Interactive");
    if h.query_by_label(GAME_KIT).is_none() {
        click(&mut h, DEV_SECTION);
    }

    // No scan: neither picture can be ticked, and the dialog says why.
    click(&mut h, GAME_KIT);
    assert!(h.query_by_label("Scan the room first").is_some());
    click(&mut h, KIT_PHOTO);
    click(&mut h, KIT_DEPTH);
    let packs = h.state().panels.game_kit.unwrap();
    assert!(!packs.room_photo && !packs.room_depth);
    click(&mut h, KIT_CLOSE);

    // One camera's scan has a photo and no depth.
    let scan = lumap_session::scan::leaning_scan("left");
    h.state_mut().editor.project.outputs[0].scan = Some(scan.folder.to_string_lossy().into());
    h.state_mut().editor.scans.put(scan);
    settle(&mut h);
    click(&mut h, GAME_KIT);
    assert!(h.query_by_label("Scan the room first").is_none());
    assert!(h
        .query_by_label_contains("This scan has no depth")
        .is_some());
    let packs = h.state().panels.game_kit.unwrap();
    assert!(!packs.room_photo, "off every time the dialog opens");
    click(&mut h, KIT_PHOTO);
    assert!(h.state().panels.game_kit.unwrap().room_photo);

    // Export asks first, with No under the keyboard: nothing is written until it is answered.
    click(&mut h, KIT_EXPORT);
    assert!(h.query_by_label(KIT_PHOTO_ASK).is_some());
    assert!(h.get_by_label(KIT_PHOTO_NO).accesskit_node().is_focused());
    assert!(!dir.path().join("stage.json").exists());
    click(&mut h, KIT_PHOTO_NO);
    assert!(dir.path().join("stage.json").is_file());
    assert!(!dir.path().join("room.jpg").exists());
    assert!(h.state().panels.game_kit.is_none());

    // The next time it is off again, and asked again; yes puts it in.
    click(&mut h, GAME_KIT);
    assert!(!h.state().panels.game_kit.unwrap().room_photo);
    click(&mut h, KIT_PHOTO);
    click(&mut h, KIT_EXPORT);
    click(&mut h, KIT_PHOTO_YES);
    assert!(dir.path().join("room.jpg").is_file());
    assert!(!dir.path().join("depth.png").exists());
}

#[test]
fn the_game_card_plays_restarts_and_stops_room_breaker() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    workspace(&mut h, "Interactive");

    click(&mut h, "Play Room Breaker");
    assert!(h.state().editor.builtin_game_active());
    assert!(h.query_by_label("Live").is_some());
    assert!(h.query_by_label_contains("Score 0").is_some());

    click(&mut h, "Restart game");
    assert!(h.state().editor.builtin_game_active());

    click(&mut h, "Stop game");
    assert!(!h.state().editor.builtin_game_active());
}

#[test]
fn the_game_card_plays_light_chase_from_its_own_tile() {
    use lumap_core::arcade::GameKind;
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    workspace(&mut h, "Interactive");

    click(&mut h, GameKind::LightChase.play_label());
    assert_eq!(
        h.state().editor.builtin_game_kind(),
        Some(GameKind::LightChase)
    );
    assert!(h.query_by_label("Live").is_some());
    assert!(h.query_all_by_label_contains("Caught 0").next().is_some());
    // The card and the Active Play banner both show the round's clock.
    assert!(h.query_all_by_label_contains("1:00 left").next().is_some());

    click(&mut h, GameKind::LightChase.launch_label());
    for _ in 0..3 {
        h.step();
    }
    assert!(!h.state().editor.builtin_game_hud().unwrap().waiting_launch);
    assert!(
        h.query_by_label(GameKind::LightChase.launch_label())
            .is_none(),
        "the round runs"
    );

    click(&mut h, "Stop game");
    assert!(!h.state().editor.builtin_game_active());
    assert!(h
        .query_by_label(GameKind::LightChase.play_label())
        .is_some());
    assert!(h.query_by_label(PLAY_ROOM_BREAKER).is_some());
}

#[test]
fn a_game_leaves_the_camera_alone_until_it_is_chosen() {
    use crate::editor::panels::steps::game::CAMERA_PLAYS;
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    workspace(&mut h, "Interactive");
    h.state_mut()
        .editor
        .start_room_game(lumap_core::arcade::GameKind::EchoTheRoom);
    h.step();
    assert!(!h.state().editor.camera_plays_game());
    click(&mut h, CAMERA_PLAYS);
    assert!(h.state().editor.camera_plays_game());
    h.state_mut().editor.stop_builtin_game();
    assert!(!h.state().editor.camera_plays_game(), "no game, no camera");
}

#[test]
fn every_built_in_game_has_a_tile_that_plays_it() {
    use lumap_core::arcade::GameKind;
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    workspace(&mut h, "Interactive");
    for kind in GameKind::ALL {
        assert!(h.query_by_label(kind.play_label()).is_some(), "{kind:?}");
    }
    for kind in GameKind::ALL {
        h.state_mut().editor.start_room_game(kind);
        for _ in 0..3 {
            h.step();
        }
        assert!(
            h.query_by_label(kind.launch_label()).is_some(),
            "{kind:?} can be started from the card"
        );
        let hud = h.state().editor.builtin_game_hud().unwrap();
        assert!(
            h.query_all_by_label_contains(&hud.headline())
                .next()
                .is_some(),
            "{kind:?} shows its score"
        );
        assert!(h.query_by_label(hud.prompt()).is_some(), "{kind:?}");
    }
}

#[test]
fn the_game_card_shows_live_controller_graphic_and_rumble_controls() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    workspace(&mut h, "Interactive");

    assert!(h.query_by_label("No controller detected").is_some());
    assert!(h.query_by_label("Vibration").is_some());
    assert!(h.query_by_label("Test rumble").is_some());

    // Clicking Test rumble queues a loud MAX vibration pulse and shows the Rumble pill.
    click(&mut h, "Test rumble");
    let queued = h.state_mut().editor.game.pending_rumble.take();
    assert_eq!(queued, Some(lumap_core::game::RumblePulse::MAX));
    assert!(h.query_by_label("Rumble").is_some());

    // Unified Room Lamp card lives on the Ambient workspace.
    workspace(&mut h, "Ambient");
    assert!(h.query_by_label("Room Lamp").is_some());

    // Quick Lightbar colour chips update project state & queue HID packet.
    click(&mut h, "Cyan");
    assert_eq!(h.state().editor.project.game.lightbar.rgb, [56, 189, 248]);
    assert_eq!(
        h.state_mut().editor.game.pending_lightbar.take(),
        Some(([56, 189, 248], 0, 0))
    );
    click(&mut h, "Warm");
    assert_eq!(h.state().editor.project.game.lightbar.rgb, [255, 188, 110]);

    // Room Lamp modes & effects switch cleanly: Follow Show, holding the shade, is Manual.
    click(&mut h, "Hold my shade");
    assert_eq!(
        h.state().editor.project.game.lightbar.lamp_mode,
        lumap_core::game::LampMode::Manual
    );
    click(&mut h, "Breathe");
    assert_eq!(
        h.state().editor.project.game.lightbar.effect,
        lumap_core::game::LampEffect::Breathe
    );

    // One Controller Lamp selector holds the ambient glow too.
    assert!(h.query_by_label("Ambient Glow").is_some());
    assert!(h.query_by_label("Room lamp (ambient)").is_none());

    // Opening the Granular lab exposes independent motors, Hz speed & flash controls.
    click(&mut h, "Fine tuning");
    assert!(h.query_by_label("Feel it").is_some());
    assert!(h.query_by_label("Stop rumble").is_some());
    assert!(h.query_by_label("Heartbeat").is_some());
    assert!(h.query_all_by_label("Pulse speed").next().is_some());

    // Simulate a DS4Windows controller connected over DSU/UDP with direct HID open.
    workspace(&mut h, "Interactive");
    {
        use lumap_sources::live_input::gamepad::{GamepadButtons, GamepadSource, GamepadState};
        let pad = GamepadState {
            connected: true,
            source: GamepadSource::Ds4Udp,
            buttons: GamepadButtons(GamepadButtons::SOUTH),
            touch: Some((0.5, 0.5)),
            battery: Some("High"),
            hid_connected: true,
            ..GamepadState::default()
        };
        h.state_mut().editor.game.gamepad_state = pad;
    }
    settle(&mut h);
    assert!(h.query_by_label("Controller connected").is_some());
    assert!(h.query_by_label("DS4Windows UDP").is_some());
    assert!(h.query_by_label("HID").is_some());
    assert!(
        h.query_by_label("Battery low").is_none() && h.query_by_label("Charging").is_none(),
        "a full battery is no news"
    );
    // The controller card shows the same locate row as every other card.
    assert!(h.query_by_label(LOCATE).is_some());
    assert!(h.query_by_label(Status::NotLocated.label()).is_some());

    // Rig (Camera) shows "Also locate controller light" when controller is connected.
    workspace(&mut h, "Rig");
    assert!(h.query_by_label("Also locate controller light").is_some());
    assert!(h.query_by_label(LOCATE).is_some());
}

#[test]
fn the_automations_card_adds_ifttt_rule_and_triggers_rumble_on_notification() {
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().editor.add_starter_rule("notification_rumble");
    // Automations sit beside the Ambient studio, above the Room Lamp.
    workspace(&mut h, "Ambient");
    assert_eq!(h.state().editor.project.rules.len(), 1);

    click(&mut h, "Connect other things");
    click(&mut h, "Send test alert (for real)");
    assert!(
        h.state().editor.game.pending_rumble.is_some(),
        "test notification should fire the controller rumble action"
    );
    assert!(
        h.state().editor.rules.notice_lightbar.is_some(),
        "test notification should trigger notification lightbar flash"
    );
    assert_eq!(h.state().editor.rules.recent.len(), 1);
}

#[test]
fn room_breaker_launches_via_button_and_space_and_exits_when_applying_snow() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    workspace(&mut h, "Interactive");

    click(&mut h, "Play Room Breaker");
    assert!(h.state().editor.builtin_game_active());
    assert!(h.query_by_label("Launch ball").is_some());
    assert!(h.query_by_label(EXIT).is_some());

    // Pressing Space launches the ball instead of activating a focused button (like Stop game).
    h.key_press(Key::Space);
    settle(&mut h);
    assert!(
        h.state().editor.builtin_game_active(),
        "Space must not stop the game"
    );
    assert!(
        !h.state().editor.builtin_game_hud().unwrap().waiting_launch,
        "Space must launch the waiting ball"
    );

    // Switching to Design Library still shows the top Exit to wall bar, pauses the game, and
    // applying Snow exits Game Mode.
    design_library(&mut h);
    assert!(h.query_by_label(EXIT).is_some());
    assert!(h.state().editor.builtin_game_paused());
    assert!(h.query_by_label(PAUSED_PILL).is_some());
    click(&mut h, "Snow that settles");
    assert!(!h.state().editor.builtin_game_active());
    assert!(!h.state().editor.project.game.enabled);
}

#[test]
fn the_play_banner_pauses_mutes_and_gives_the_wall_back() {
    use crate::editor::state::stage::WallOwner;
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    workspace(&mut h, "Interactive");
    // The launcher offers each game as a tile with its own button.
    assert!(h.query_by_label(CONNECT_OWN_GAME).is_some());
    click(&mut h, PLAY_ROOM_BREAKER);
    assert_eq!(h.state().editor.stage_state().owner, WallOwner::Arcade);
    assert!(h.query_by_label_contains("Wave: 1").is_some());

    click(&mut h, MUTE_SFX);
    assert!(h.state().editor.game.sfx_muted);
    click(&mut h, MUTE_SFX);
    assert!(!h.state().editor.game.sfx_muted);

    click(&mut h, PAUSE);
    assert!(h.state().editor.builtin_game_paused());
    let ticks = h.state().editor.game.ticks;
    settle(&mut h);
    assert_eq!(
        h.state().editor.game.ticks,
        ticks,
        "a paused game is not stepped"
    );
    click(&mut h, RESUME);
    assert!(!h.state().editor.builtin_game_paused());
    settle(&mut h);
    assert!(h.state().editor.game.ticks > ticks);

    // A handle on the wall would sit over the game: none while it plays.
    h.state_mut().editor.edit_on_wall = true;
    assert!(!h.state().editor.edit_on_wall_active());

    click(&mut h, EXIT);
    assert!(!h.state().editor.builtin_game_active());
    assert_eq!(h.state().editor.stage_state().owner, WallOwner::Show);
    assert!(h.state().editor.edit_on_wall_active());
    assert!(h.query_by_label(EXIT).is_none());
    assert!(h.query_by_label(PLAY_ROOM_BREAKER).is_some());
}

#[test]
fn dragging_on_the_canvas_steers_the_paddle() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    workspace(&mut h, "Interactive");
    click(&mut h, PLAY_ROOM_BREAKER);
    let paddle = |h: &Harness<'static, LumapApp>| {
        h.state()
            .editor
            .game
            .arcade
            .as_ref()
            .unwrap()
            .lock()
            .unwrap()
            .paddle_x()
    };
    let start = paddle(&h);
    assert!((start - 0.5).abs() < 1e-3, "{start}");
    // The canvas shows the left projector: its left edge is the stage's left end.
    let rect = h.state().canvas.last_rect.unwrap();
    let from = rect.lerp_inside(egui::vec2(0.5, 0.6));
    let to = rect.lerp_inside(egui::vec2(0.05, 0.6));
    drag(&mut h, from, to);
    assert!(h.state().editor.game.last_manual_input.is_some());
    let moved = paddle(&h);
    assert!(moved < start - 0.01, "{start} -> {moved}");
    assert!(
        h.state().editor.builtin_game_active(),
        "a drag does not end the game"
    );
}

#[test]
fn a_resting_stick_lights_nothing_after_centre_sticks() {
    use crate::editor::panels::steps::gamepad_ui::CENTRE_STICKS;
    use lumap_sources::live_input::gamepad::{
        ControllerDevice, ControllerKey, GamepadSource, GamepadState,
    };
    use std::time::{Duration, Instant};
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    workspace(&mut h, "Interactive");
    // A worn left stick resting just past the default 15 % deadzone, as seen on the rig.
    let worn = ControllerDevice {
        key: ControllerKey::Slot(0),
        slot: 0,
        rumble_slot: Some(0),
        light: None,
        state: GamepadState {
            connected: true,
            source: GamepadSource::XInput,
            left_y: 0.16,
            ..GamepadState::default()
        },
    };
    h.state_mut().editor.set_pads(&[worn]);
    settle(&mut h);
    assert!(h
        .query_by_label("Controller diagram, left stick moved, right stick at rest")
        .is_some());

    click(&mut h, CENTRE_STICKS);
    assert!(h.state().editor.centring_sticks());
    // A second and more of hands-off readings.
    let later = Instant::now() + Duration::from_secs(2);
    for _ in 0..6 {
        h.state_mut().editor.set_pads_at(&[worn], later);
    }
    assert!(!h.state().editor.centring_sticks());
    settle(&mut h);
    assert!(h
        .query_by_label("Controller diagram, left stick at rest, right stick at rest")
        .is_some());
    let id = ControllerKey::Slot(0).id();
    assert!(h.state().editor.game.sticks.rests.contains_key(&id));
    // Kept for this computer in the settings file.
    assert!(h.state().settings.stick_rests.contains_key(&id));
}

#[test]
fn the_rounds_picker_starts_a_night_and_the_best_scores_can_be_cleared() {
    use crate::editor::panels::steps::game::{BEST_SCORES, CLEAR_SCORES, ROUNDS};
    use crate::editor::state::game_scores::BestScore;
    use lumap_core::arcade::{Difficulty, GameKind, NightMode};
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    workspace(&mut h, "Interactive");
    assert!(h.query_by_label(BEST_SCORES).is_none(), "none yet");
    h.state_mut().editor.game.scores.best = vec![BestScore {
        game: GameKind::LightChase.name().into(),
        difficulty: Difficulty::Chill,
        score: 41,
    }];
    h.step();
    click(&mut h, BEST_SCORES);
    // The fold opens over a few frames.
    for _ in 0..20 {
        h.step();
    }
    assert!(h.query_by_label("Light Chase: 41").is_some());
    click(&mut h, CLEAR_SCORES);
    assert!(h.state().editor.game.scores.best.is_empty());

    click(&mut h, ROUNDS);
    click(&mut h, "Party");
    assert_eq!(h.state().editor.game.night, NightMode::Party);
    click(&mut h, GameKind::LightChase.play_label());
    let night = h.state().editor.builtin_game_hud().unwrap().night;
    assert_eq!(night.unwrap().round, 1);
}

#[test]
fn the_difficulty_picker_sets_how_hard_room_breaker_plays() {
    use crate::editor::panels::steps::game::DIFFICULTY;
    use lumap_core::arcade::Difficulty;
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    workspace(&mut h, "Interactive");
    assert_eq!(h.state().editor.project.game.difficulty, Difficulty::Chill);
    click(&mut h, DIFFICULTY);
    click(&mut h, "Arcade");
    assert_eq!(h.state().editor.project.game.difficulty, Difficulty::Arcade);
    // A game started now plays at it.
    click(&mut h, PLAY_ROOM_BREAKER);
    let playing = h
        .state()
        .editor
        .game
        .arcade
        .as_ref()
        .unwrap()
        .lock()
        .unwrap()
        .difficulty();
    assert_eq!(playing, Difficulty::Arcade);
    // Undo gives Chill back.
    h.state_mut().editor.undo();
    assert_eq!(h.state().editor.project.game.difficulty, Difficulty::Chill);
}

#[test]
fn a_game_is_written_as_a_sentence_and_played() {
    use crate::editor::panels::steps::own_game::{
        MAKE_YOUR_OWN, PLAY_THIS, REMOVE_THIS, START_FROM,
    };
    use lumap_core::arcade::Goal;
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    workspace(&mut h, "Interactive");
    click(&mut h, MAKE_YOUR_OWN);
    click(&mut h, START_FROM);
    click(&mut h, "Keep away");
    assert_eq!(h.state().editor.project.game.own[0].name, "Keep away");
    for gap in [
        "Everyone must",
        "A new one lights",
        "It can be",
        "What hurts:",
        "It costs",
        "The winner is",
    ] {
        assert!(
            h.query_by_role_and_label(Role::ComboBox, gap).is_some(),
            "{gap}"
        );
    }
    click(&mut h, PLAY_THIS);
    assert!(h.state().editor.builtin_game_active());
    h.state_mut()
        .editor
        .change_own_game(0, |g| g.goal = Goal::Touch);
    assert!(h.state().editor.status.contains("touch"));
    click(&mut h, REMOVE_THIS);
    assert!(h.state().editor.project.game.own.is_empty());
}
