use super::*;
use crate::editor::panels::steps::arcade_banner::{EXIT, MUTE_SFX, PAUSE, PAUSED_PILL, RESUME};
use crate::editor::panels::steps::game::{
    CONNECT_OWN_GAME, DEV_SECTION, SPOUT_TOGGLE, STREAM_VISION,
};
use crate::editor::panels::steps::game_dev_ui::{AUTO_SYNC, CLEAR_MONITOR, OSC_MONITOR};
use crate::editor::panels::steps::game_kit::{
    role_label, GAME_KIT, KIT_CLOSE, KIT_EXPORT, KIT_HDRP, KIT_TITLE, KIT_TOUCHDESIGNER,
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

/// A round of Room Breaker with a score to lose, as the app runs it.
fn scored_round() -> Harness<'static, LumapApp> {
    use lumap_core::arcade::ArcadeInput;
    use std::time::{Duration, Instant};
    let mut h = harness(Editor::new(demo_project(), None));
    workspace(&mut h, "Interactive");
    click(&mut h, PLAY_ROOM_BREAKER);
    let editor = &mut h.state_mut().editor;
    editor.launch_builtin_game();
    let mut now = Instant::now();
    for _ in 0..2000 {
        now += Duration::from_millis(16);
        editor.tick_builtin_game(now, ArcadeInput::default());
        if editor.builtin_game_hud().unwrap().score > 0 {
            break;
        }
    }
    assert!(score(&h) > 0, "a brick was hit");
    settle(&mut h);
    h
}

fn score(h: &Harness<'static, LumapApp>) -> u32 {
    h.state().editor.builtin_game_hud().unwrap().score
}

fn press_and_hold(h: &mut Harness<'static, LumapApp>, label: &str, frames: usize) {
    let pos = h.get_by_label(label).rect().center();
    let button = |pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    h.input_mut().events.push(egui::Event::PointerMoved(pos));
    h.input_mut().events.push(button(true));
    h.run_steps(frames);
    h.input_mut().events.push(button(false));
    settle(h);
}

#[test]
fn r_never_clears_a_games_score_and_restart_is_a_hold() {
    use crate::editor::panels::steps::arcade_banner::RESTART;
    let _settings = settings_guard();
    let mut h = scored_round();
    let had = score(&h);
    h.key_press(Key::R);
    settle(&mut h);
    assert!(score(&h) >= had, "R leaves the round alone");

    // A click asks, and the keyboard and a screen reader can answer.
    click(&mut h, RESTART);
    assert!(score(&h) >= had);
    click(&mut h, "Keep playing");
    assert!(score(&h) >= had);

    // A frame is a quarter of a second here.
    press_and_hold(&mut h, RESTART, 8);
    assert_eq!(score(&h), 0);
    assert!(h.state().editor.builtin_game_active());
}

#[test]
fn b_holds_the_game_still_and_says_so_until_the_light_is_back() {
    use crate::editor::panels::steps::arcade_banner::{DARK_NOTE, DARK_PILL};
    let _settings = settings_guard();
    let mut h = scored_round();
    let ticks = |h: &Harness<'static, LumapApp>| h.state().editor.game.ticks;
    h.key_press(Key::B);
    settle(&mut h);
    assert!(h.state().editor.project.blackout);
    let still = ticks(&h);
    settle(&mut h);
    assert_eq!(ticks(&h), still, "no life is lost in the dark");
    assert!(h.query_by_label(DARK_PILL).is_some());
    assert!(h.query_by_label(DARK_NOTE).is_some());

    h.key_press(Key::B);
    settle(&mut h);
    assert!(!h.state().editor.project.blackout);
    assert_eq!(ticks(&h), still, "a moment to find the ball");
    std::thread::sleep(std::time::Duration::from_millis(3100));
    settle(&mut h);
    assert!(ticks(&h) > still, "it goes on by itself");
    assert!(h.query_by_label(DARK_PILL).is_none());
}

#[test]
fn a_quiet_phone_has_a_button_that_plays_on_without_it() {
    use crate::editor::panels::steps::arcade_banner::{play_without_label, waiting_pill};
    use lumap_session::state::player_seats::PhoneGamePacket;
    use std::time::{Duration, Instant};
    let _settings = settings_guard();
    let mut h = scored_round();
    let quiet_since = Instant::now().checked_sub(Duration::from_secs(5)).unwrap();
    h.state_mut()
        .editor
        .apply_phone_seat_input("sam", false, PhoneGamePacket::default(), quiet_since, 0.0)
        .unwrap();
    settle(&mut h);
    assert!(h.state().editor.builtin_game_paused());
    assert!(h.query_by_label(&waiting_pill("Phone 1")).is_some());
    assert!(h.query_by_label(RESUME).is_none(), "one button says it");
    click(&mut h, &play_without_label("Phone 1"));
    settle(&mut h);
    assert!(!h.state().editor.builtin_game_paused(), "and it stays so");
    assert!(h.state().editor.phone_seat_map().is_empty());
}
