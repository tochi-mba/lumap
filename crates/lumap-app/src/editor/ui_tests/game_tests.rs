use super::*;
use crate::editor::panels::steps::arcade_banner::{
    EXIT, MUTE_SFX, PAUSE, PAUSED_PILL, RESUME, START,
};
use crate::editor::panels::steps::game::{
    CAMERA_FOLD, DEV_SECTION, SOUND_FOLD, SPOUT_TOGGLE, START_NOW, STREAM_VISION,
};
use crate::editor::panels::steps::game_dev_ui::{AUTO_SYNC, CLEAR_MONITOR, OSC_MONITOR};
use crate::editor::panels::steps::game_films::Tile;
use crate::editor::panels::steps::game_kit::{
    role_label, GAME_KIT, KIT_CLOSE, KIT_EXPORT, KIT_HDRP, KIT_TITLE, KIT_TOUCHDESIGNER,
};
use crate::editor::panels::steps::game_launcher::{tile_name, CONNECT_OWN_GAME};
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

/// The name of the tile of `kind`.
fn tile(h: &Harness<'static, LumapApp>, kind: lumap_core::arcade::GameKind) -> String {
    tile_name(&h.state().editor, Tile::Game(kind))
}

/// Chooses the tile of `kind` and presses Play.
fn play(h: &mut Harness<'static, LumapApp>, kind: lumap_core::arcade::GameKind) {
    let name = tile(h, kind);
    click(h, &name);
    click(h, kind.play_label());
}

/// Opens the fold called `title`, which takes a few frames.
fn unfold(h: &mut Harness<'static, LumapApp>, title: &str) {
    click(h, title);
    h.run_steps(20);
}

/// Starts the game that asks who plays, with whoever is in.
fn start_now(h: &mut Harness<'static, LumapApp>) {
    click(h, START_NOW);
    for _ in 0..3 {
        h.step();
    }
    assert!(!h.state().editor.room_game_asks());
}

#[test]
fn the_game_card_plays_restarts_and_stops_room_breaker() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    workspace(&mut h, "Interactive");

    click(&mut h, "Play Room Breaker");
    assert!(h.state().editor.builtin_game_active());
    assert!(h.query_by_label("Live").is_some());
    start_now(&mut h);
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

    play(&mut h, GameKind::LightChase);
    assert_eq!(
        h.state().editor.builtin_game_kind(),
        Some(GameKind::LightChase)
    );
    assert!(h.query_by_label("Live").is_some());
    // The wall asks who plays, and the card and the banner say who is in.
    assert!(h.state().editor.room_game_asks());
    let nobody = "Nobody is in yet";
    assert!(h.query_all_by_label_contains(nobody).next().is_some());
    assert!(h.query_by_label(START).is_some());

    start_now(&mut h);
    assert!(!h.state().editor.builtin_game_hud().unwrap().waiting_launch);
    assert!(h.query_all_by_label_contains("Caught 0").next().is_some());
    // The card and the Active Play banner both show the round's clock.
    assert!(h.query_all_by_label_contains(" left").next().is_some());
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
    assert!(h.query_by_label(&tile(&h, GameKind::RoomBreaker)).is_some());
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
    unfold(&mut h, CAMERA_FOLD);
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
        let name = tile(&h, kind);
        click(&mut h, &name);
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
    assert!(h.query_by_label(START_NOW).is_some());
    assert!(h.query_by_label(EXIT).is_some());

    // Pressing Space joins, and pressing it again starts the game and launches the ball,
    // instead of activating a focused button (like Stop game).
    h.key_press(Key::Space);
    settle(&mut h);
    let hud = h.state().editor.builtin_game_hud().unwrap();
    assert!(hud.joining.is_none_or(|join| join.players == 1));
    if hud.joining.is_some() {
        h.key_press(Key::Space);
        settle(&mut h);
    }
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
    start_now(&mut h);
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
    start_now(&mut h);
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
    play(&mut h, GameKind::LightChase);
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
    unfold(&mut h, SOUND_FOLD);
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

#[test]
fn restart_button_requires_hold_even_at_score_zero() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    workspace(&mut h, "Interactive");

    click(&mut h, "Play Room Breaker");
    start_now(&mut h);
    assert!(!h.state().editor.builtin_game_hud().unwrap().waiting_launch);
    // Pause while the ball is in flight so slow debug frames cannot drop it off the bottom and
    // reset `waiting_launch` before we test the 1.5 s hold; restarting unpauses and resets it.
    h.state_mut().editor.pause_builtin_game(true);
    settle(&mut h);
    assert_eq!(h.state().editor.builtin_game_hud().unwrap().score, 0);
    assert!(!h.state().editor.builtin_game_hud().unwrap().waiting_launch);

    // A single quick click does not restart at score 0.
    click(&mut h, "Restart game");
    settle(&mut h);
    assert!(!h.state().editor.builtin_game_hud().unwrap().waiting_launch);
    let center = h.get_by_label("Restart game").rect().center();

    // Hold for 0.8 s (< 1.5 s): still running, not restarted.
    h.input_mut().events.push(egui::Event::PointerMoved(center));
    h.input_mut().events.push(egui::Event::PointerButton {
        pos: center,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: Modifiers::NONE,
    });
    for _ in 0..8 {
        let now = h.ctx.input(|i| i.time);
        h.input_mut().time = Some(now + 0.1);
        h.input_mut().predicted_dt = 0.1;
        h.step();
    }
    assert!(!h.state().editor.builtin_game_hud().unwrap().waiting_launch);

    // Release early: resets progress.
    let now = h.ctx.input(|i| i.time);
    h.input_mut().time = Some(now + 0.05);
    h.input_mut().events.push(egui::Event::PointerButton {
        pos: center,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: Modifiers::NONE,
    });
    h.step();
    assert!(!h.state().editor.builtin_game_hud().unwrap().waiting_launch);

    // Hold continuously past 1.5 s: restarts once.
    h.input_mut().events.push(egui::Event::PointerButton {
        pos: center,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: Modifiers::NONE,
    });
    for _ in 0..20 {
        let now = h.ctx.input(|i| i.time);
        h.input_mut().time = Some(now + 0.1);
        h.input_mut().predicted_dt = 0.1;
        h.step();
    }
    assert!(h.state().editor.builtin_game_hud().unwrap().waiting_launch);
    let now = h.ctx.input(|i| i.time);
    h.input_mut().time = Some(now + 0.05);
    h.input_mut().events.push(egui::Event::PointerButton {
        pos: center,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: Modifiers::NONE,
    });
    h.step();
}

#[test]
fn r_records_with_a_game_running_and_never_restarts() {
    use crate::editor::camera::fakes::listed;
    use crate::editor::camera::CameraHub;
    use crate::editor::record::{Phase, Recorder};
    use crate::settings::RecordPolicy;
    use lumap_sources::live_input::camera::FakeCamera;
    use lumap_sources::record::FakeEncoders;
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let fake = FakeEncoders::default();
    let mut app = app(Editor::new(demo_project(), None));
    let cameras = Arc::new(FakeCamera::solid(
        "Game R Record Cam",
        64,
        36,
        [90, 90, 90, 255],
    ));
    app.camera = listed(CameraHub::new(cameras as Arc<_>));
    app.record = Recorder::new(Arc::new(fake));
    app.settings.record_policy = RecordPolicy::PlaylistOptIn;
    app.settings.record_folder = dir.path().display().to_string();
    app.panels.ffmpeg_ok = true;
    app.live.camera_lag = Some(Duration::ZERO);
    app.panels.home = false;
    let mut h = Harness::builder()
        .with_size(egui::Vec2::new(1400.0, 900.0))
        .build_ui_state(|ui, app: &mut LumapApp| app.frame(ui), app);
    crate::theme::apply(&h.ctx);
    h.run_steps(2);

    // Click Play and skip the "Who plays?" lobby, then launch the ball so a restart is visible.
    h.state_mut()
        .editor
        .start_room_game(lumap_core::arcade::GameKind::RoomBreaker);
    h.state_mut().editor.launch_builtin_game();
    h.state_mut().editor.launch_builtin_game();
    settle(&mut h);
    assert!(!h.state().editor.builtin_game_hud().unwrap().waiting_launch);

    // Pressing R starts recording and does not restart the game.
    h.key_press(Key::R);
    let deadline = Instant::now() + Duration::from_secs(5);
    while h.state().panels.record.phase == Phase::Off && Instant::now() < deadline {
        h.step();
    }
    assert_ne!(h.state().panels.record.phase, Phase::Off);
    assert!(h.state().editor.builtin_game_active());
    assert!(!h.state().editor.builtin_game_hud().unwrap().waiting_launch);

    // The cheat sheet no longer lists R as a game restart key.
    let game_keys = crate::editor::panels::SHORTCUTS
        .iter()
        .find(|(section, _)| *section == "Built-in game mode")
        .unwrap()
        .1;
    assert!(!game_keys.iter().any(|(k, _)| *k == "R"));
}

#[test]
fn escape_on_game_night_with_counted_rounds_asks_on_laptop_and_keeps_blackout_working() {
    use crate::editor::panels::steps::arcade_banner::end_night_ask;
    use lumap_core::arcade::{GameKind, NightMode};
    use lumap_core::game_restart_hold::{END_NIGHT_LABEL, KEEP_PLAYING_LABEL};

    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    workspace(&mut h, "Interactive");
    h.state_mut().editor.game.night = NightMode::Party;
    h.state_mut().editor.open_room_game(GameKind::LightChase);
    settle(&mut h);
    start_now(&mut h);

    // Advance one full round of Light Chase so round 1 is counted on the night.
    {
        let mut guard = h
            .state()
            .editor
            .game
            .arcade
            .as_ref()
            .unwrap()
            .lock()
            .unwrap();
        for _ in 0..1400 {
            guard.step(0.05, lumap_core::arcade::ArcadeInput::default());
            if guard.hud().night.is_some_and(|n| n.next.is_some()) {
                break;
            }
        }
    }
    settle(&mut h);
    let hud = h.state().editor.builtin_game_hud().unwrap();
    assert!(hud.night.is_some());
    assert!(
        crate::editor::panels::steps::arcade_banner::rounds_counted_in_night(&h.state().editor)
            >= 1
    );

    // Escape asks on the laptop instead of ending the whole night immediately.
    h.key_press(Key::Escape);
    settle(&mut h);
    assert!(end_night_ask(&h.ctx).is_some());
    assert!(h.state().editor.builtin_game_active());
    assert!(h.query_by_label(KEEP_PLAYING_LABEL).is_some());

    // Space does not cancel or launch while the ask is open.
    h.key_press(Key::Space);
    settle(&mut h);
    assert!(end_night_ask(&h.ctx).is_some());

    // Blackout (B) keeps working while asking.
    assert!(!h.state().editor.project.blackout);
    h.key_press(Key::B);
    settle(&mut h);
    assert!(h.state().editor.project.blackout);
    assert!(end_night_ask(&h.ctx).is_some());

    // Escape cancels without ending the night.
    h.key_press(Key::Escape);
    settle(&mut h);
    assert!(end_night_ask(&h.ctx).is_none());
    assert!(h.state().editor.builtin_game_active());

    // Confirming End game night ends it cleanly.
    h.key_press(Key::Escape);
    settle(&mut h);
    click(&mut h, END_NIGHT_LABEL);
    assert!(end_night_ask(&h.ctx).is_none());
    assert!(!h.state().editor.builtin_game_active());
}
