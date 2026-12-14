//! The controller card's device list and the haptic clip studio, driven with fake pads (no
//! controller is attached where the tests run).

use super::*;
use crate::editor::panels::steps::haptic_studio::{PLAY_CLIP, STOP_CLIP, STUDIO};
use crate::editor::panels::steps::pads_ui::CONTROLLERS;
use lumap_core::haptics::ControllerRole;
use lumap_sources::live_input::gamepad::{
    ControllerDevice, ControllerKey, GamepadSource, GamepadState,
};

fn fake_pad(slot: u8, mac: u8) -> ControllerDevice {
    ControllerDevice {
        key: ControllerKey::Mac([mac, 0, 0, 0, 0, 1]),
        slot,
        rumble_slot: Some(slot),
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
    let mut h = harness(Editor::new(demo_project(), None));
    workspace(&mut h, "Interactive");
    h.state_mut()
        .editor
        .set_pads(&[fake_pad(0, 0x10), fake_pad(1, 0x20)]);
    settle(&mut h);
    assert!(h.query_by_label(CONTROLLERS).is_some());
    assert!(h.query_by_label("Pad 1 (DS4Windows UDP)").is_some());
    assert!(h
        .query_by_label("Pad 2 (DS4Windows UDP) battery High")
        .is_some());

    // Pad 2 becomes the room lamp pad.
    click(&mut h, "Role of Pad 2 (DS4Windows UDP)");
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
    click(&mut h, "Identify Pad 2 (DS4Windows UDP)");
    assert_eq!(
        h.state().editor.game.pads.pending_identify,
        Some(ControllerKey::Mac([0x20, 0, 0, 0, 0, 1]).id())
    );
}

#[test]
fn the_clip_studio_plays_and_stops_a_clip() {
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
