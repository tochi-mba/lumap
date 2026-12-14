use super::*;
use crate::editor::panels::steps::game::{DEV_SECTION, SPOUT_TOGGLE, STAGE_KIT, STREAM_VISION};
use crate::editor::panels::steps::locate_ui::{Status, LOCATE};
use lumap_core::game::GAME_SOURCE_ID;
use lumap_sources::{Frame, StaticSource};
use std::sync::Arc;

#[test]
fn the_game_card_toggles_mode_tracks_live_spout_and_exports_stage_kit() {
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
    h.state_mut().editor.sources.poll();
    settle(&mut h);
    assert!(h.query_by_label("Live").is_some());
    assert!(h.query_by_label_contains("Receiving Spout").is_some());

    // Export Stage Kit -> writes stage.json and stage_template.png via FakeDialogs.
    click(&mut h, STAGE_KIT);
    assert!(dir.path().join("stage.json").is_file());
    assert!(dir.path().join("stage_template.png").is_file());
    assert!(h.query_by_label_contains("Stage Kit saved to").is_some());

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
    click(&mut h, "LED Off");
    assert_eq!(h.state().editor.project.game.lightbar.rgb, [0, 0, 0]);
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
    click(&mut h, "Granular motor, speed & lightbar lab");
    assert!(h.query_by_label("Fire custom").is_some());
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
    assert!(h.query_by_label("Bat High").is_some());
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
    // Automations sit beside the Ambient studio, above the Room Lamp.
    workspace(&mut h, "Ambient");

    click(&mut h, "+ Notify -> Rumble");
    assert_eq!(h.state().editor.project.rules.len(), 1);

    click(&mut h, "Send test notification");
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
    assert!(h.query_by_label("Exit game").is_some());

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

    // Switching to Design Library still shows the top Exit game bar, and applying Snow exits Game Mode.
    design_library(&mut h);
    assert!(h.query_by_label("Exit game").is_some());
    click(&mut h, "Snow that settles");
    assert!(!h.state().editor.builtin_game_active());
    assert!(!h.state().editor.project.game.enabled);
}
