//! The controller card's device list and the haptic clip studio, driven with fake pads (no
//! controller is attached where the tests run).

use super::*;
use crate::editor::panels::steps::haptic_studio::{
    ADD_KEY, CLIP_NAME, DELETE_KEY, KEY_TIME, PLAY_CLIP, REMOVE_CLIP, SAVE_CLIP, STOP_CLIP, STUDIO,
    WAVEFORM,
};
use crate::editor::panels::steps::pad_more::{rest_line, NO_MOTION};
use crate::editor::panels::steps::pads_ui::{CONTROLLERS, TILT_STEERS};
use lumap_core::haptics::ControllerRole;
use lumap_sources::live_input::gamepad::{
    ControllerDevice, ControllerKey, GamepadSource, GamepadState,
};

pub(super) fn fake_pad(slot: u8, mac: u8) -> ControllerDevice {
    ControllerDevice {
        key: ControllerKey::Mac([mac, 0, 0, 0, 0, 1]),
        slot,
        rumble_slot: Some(slot),
        light: Some(slot),
        state: GamepadState {
            connected: true,
            source: GamepadSource::Ds4Udp,
            battery: Some("High"),
            ..GamepadState::default()
        },
    }
}

#[test]
fn two_pads_get_a_card_each_and_a_role_menu_that_sticks() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    workspace(&mut h, "Interactive");
    h.state_mut()
        .editor
        .set_pads(&[fake_pad(0, 0x10), fake_pad(1, 0x20)]);
    settle(&mut h);
    assert!(h.query_by_label(CONTROLLERS).is_some());
    assert!(h.query_by_label("Pad 1").is_some());
    assert!(h.query_by_label("Pad 2: Battery low").is_none());

    // Pad 2 becomes the room lamp pad.
    click(&mut h, "More about Pad 2");
    click(&mut h, "Role of Pad 2");
    click(&mut h, "Room lamp");
    let roles = &h.state().editor.project.game.controller_roles;
    assert_eq!(roles.len(), 1);
    assert_eq!(roles[0].role, ControllerRole::RoomLamp);
    assert_eq!(roles[0].id, ControllerKey::Mac([0x20, 0, 0, 0, 0, 1]).id());

    // The next frame's list gives it that role.
    let pads = [fake_pad(0, 0x10), fake_pad(1, 0x20)];
    h.state_mut().editor.set_pads(&pads);
    assert_eq!(
        h.state().editor.game.pads.pads[1].role,
        ControllerRole::RoomLamp
    );
    assert!(h.state().editor.game.pads.room_is_separate());

    // Identify queues a buzz for that pad alone.
    click(&mut h, "Identify Pad 2");
    assert_eq!(
        h.state().editor.game.pads.pending_identify,
        Some(ControllerKey::Mac([0x20, 0, 0, 0, 0, 1]).id())
    );
    // And its card says so for as long as it lasts.
    let mut said = h.query_all_by_label_contains("It is buzzing");
    assert!(said.next().is_some() && said.next().is_none());
}

#[test]
fn the_clip_studio_plays_and_stops_a_clip() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    workspace(&mut h, "Interactive");
    h.state_mut().editor.set_pads(&[fake_pad(0, 0x10)]);
    settle(&mut h);
    click(&mut h, STUDIO);
    assert!(h.query_by_label("Clip preset").is_some());
    click(&mut h, PLAY_CLIP);
    assert!(h.state().editor.game.pads.clip.is_some());
    click(&mut h, STOP_CLIP);
    assert!(h.state().editor.game.pads.clip.is_none());
}

#[test]
fn each_pad_centres_on_its_own_card_and_forget_drops_its_rest() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    workspace(&mut h, "Interactive");
    let p2 = ControllerKey::Mac([0x20, 0, 0, 0, 0, 1]).id();
    // Pad 2 already has a rest kept for this computer (a worn stick, or another pad's).
    h.state_mut()
        .editor
        .game
        .sticks
        .rests
        .insert(p2.clone(), [0.0, 0.15, 0.0, 0.0]);
    let pads = [fake_pad(0, 0x10), fake_pad(1, 0x20)];
    h.state_mut().editor.set_pads(&pads);
    settle(&mut h);
    assert!(h.state().settings.stick_rests.contains_key(&p2));
    click(&mut h, "More about Pad 1");
    click(&mut h, "More about Pad 2");
    assert!(h
        .query_by_label(&rest_line([0.0, 0.15, 0.0, 0.0]))
        .is_some());
    assert!(h.query_by_label("Forget centre of Pad 1").is_none());

    click(&mut h, "Forget centre of Pad 2");
    assert!(!h.state().editor.game.sticks.rests.contains_key(&p2));
    // The settings file forgets it too.
    assert!(!h.state().settings.stick_rests.contains_key(&p2));
    assert!(h.query_by_label("Forget centre of Pad 2").is_none());

    // Centre Pad 2 samples pad 2, not Player 1.
    click(&mut h, "Centre Pad 2");
    assert_eq!(h.state().editor.centring_pad(), Some(p2.as_str()));
}

#[test]
fn the_clip_studio_adds_and_deletes_a_keyframe_and_saves_the_clip_with_the_show() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    workspace(&mut h, "Interactive");
    h.state_mut().editor.set_pads(&[fake_pad(0, 0x10)]);
    settle(&mut h);
    click(&mut h, STUDIO);
    assert!(h.query_by_label(WAVEFORM).is_some());
    let before = h.state().editor.game.pads.studio.clip.keys.len();
    let length = h.state().editor.game.pads.studio.clip.length_ms();
    // Nothing selected: the new key goes 200 ms past the end, and is selected.
    click(&mut h, ADD_KEY);
    let clip = h.state().editor.game.pads.studio.clip.clone();
    assert_eq!(clip.keys.len(), before + 1);
    assert_eq!(clip.length_ms(), length + 200);
    assert!(
        h.query_by_label(KEY_TIME).is_some(),
        "the new key is selected"
    );
    click(&mut h, DELETE_KEY);
    assert_eq!(h.state().editor.game.pads.studio.clip.keys.len(), before);

    click(&mut h, ADD_KEY);
    let field = h.get_by_role_and_label(Role::TextInput, CLIP_NAME);
    field.focus();
    field.type_text("Door slam");
    settle(&mut h);
    click(&mut h, SAVE_CLIP);
    let saved = &h.state().editor.project.game.haptic_clips;
    assert_eq!(saved.len(), 1);
    assert_eq!(saved[0].name, "Door slam");
    assert_eq!(saved[0].clip.keys.len(), before + 1);
    // The menu offers it after the presets, and it can be taken out again.
    click(&mut h, REMOVE_CLIP);
    assert!(h.state().editor.project.game.haptic_clips.is_empty());
}

#[test]
fn an_xbox_pad_says_it_has_no_motion_and_tilt_steering_is_a_tick() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    workspace(&mut h, "Interactive");
    let mut xbox = fake_pad(0, 0x10);
    xbox.key = ControllerKey::Slot(0);
    xbox.state.source = GamepadSource::XInput;
    h.state_mut().editor.set_pads(&[xbox]);
    settle(&mut h);
    click(&mut h, "More about Pad 1");
    assert!(h.query_by_label(NO_MOTION).is_some());
    h.state_mut().editor.set_pads(&[fake_pad(0, 0x10)]);
    settle(&mut h);
    click(&mut h, "More about Pad 1");
    assert!(
        h.query_by_label(NO_MOTION).is_none(),
        "a DS4Windows pad has motion"
    );
    assert!(!h.state().editor.project.game.tilt_steer);
    click(&mut h, TILT_STEERS);
    assert!(h.state().editor.project.game.tilt_steer);
}
