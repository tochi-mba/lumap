#![allow(clippy::unwrap_used)]

use super::*;
use lumap_core::arcade::ArcadeInput;
use lumap_core::project::demo_project;
use lumap_sources::live_input::gamepad::{ControllerKey, GamepadButtons, GamepadSource};

fn device(slot: u8, mac: u8, lt: u8, left_x: f32) -> ControllerDevice {
    ControllerDevice {
        key: ControllerKey::Mac([mac, 0, 0, 0, 0, 1]),
        slot,
        rumble_slot: Some(slot),
        light: None,
        state: GamepadState {
            connected: true,
            source: GamepadSource::Ds4Udp,
            lt,
            left_x,
            buttons: GamepadButtons(u16::from(mac)),
            ..GamepadState::default()
        },
    }
}

fn id(mac: u8) -> String {
    ControllerKey::Mac([mac, 0, 0, 0, 0, 1]).id()
}

/// The buzz waiting for one pad.
fn buzz(e: &Editor, mac: u8) -> Option<RumblePulse> {
    e.game.pads.live.get(&id(mac)).and_then(|l| l.rumble)
}

#[test]
fn one_controller_is_player_one_the_room_pad_and_the_remote() {
    let mut e = Editor::new(demo_project(), None);
    let pad = e.set_pads(&[device(0, 0x10, 99, 0.5)]);
    assert!(pad.connected);
    assert_eq!(e.game.gamepad_state, pad);
    assert_eq!(e.room_pad(), pad);
    assert_eq!(e.remote_pad(), pad);
    assert_eq!(e.game.pads.pads[0].role, ControllerRole::Player1);
    assert!(e.game.pads.pads[0].auto);
    assert!(!e.game.pads.room_is_separate());
    // Room rumble on one controller is the rumble it always was.
    e.trigger_room_rumble(RumblePulse::TAP);
    assert!(e.game.pending_rumble.is_some());
    assert!(e.game.pads.live.get(&id(0x10)).unwrap().rumble.is_none());
    assert_eq!(e.game.pads.rumble_slot(&PadTarget::Room), Some(0));
    assert_eq!(e.game.pads.rumble_slot(&PadTarget::Player), Some(0));
}

#[test]
fn player_one_sticks_and_triggers_never_drive_the_room_lamp_pad() {
    let mut e = Editor::new(demo_project(), None);
    assert!(e.bind_pad_role(&id(0x20), ControllerRole::RoomLamp));
    let player = device(0, 0x10, 255, 1.0);
    let lamp = device(1, 0x20, 0, 0.0);
    let pad = e.set_pads(&[player, lamp]);
    assert_eq!(pad.lt, 255);
    assert_eq!(e.game.pads.pads[1].role, ControllerRole::RoomLamp);
    assert!(!e.game.pads.pads[1].auto);
    assert!(e.game.pads.room_is_separate());
    // The room reads pad 2: Player 1 squeezing the trigger does not pulse the room.
    assert_eq!(e.room_pad().lt, 0);
    assert_eq!(e.room_pad().buttons, GamepadButtons(0x20));
    // The game reads Player 1, never the lamp pad.
    let mut input = ArcadeInput::default();
    e.apply_gamepad(e.game.gamepad_state, &mut input);
    assert!((input.axis_x - 1.0).abs() < 1e-4);
    // Room rumble goes to the lamp pad's slot, game rumble to Player 1's.
    e.trigger_room_rumble(RumblePulse::TAP);
    assert!(buzz(&e, 0x20).is_some());
    assert!(buzz(&e, 0x10).is_none());
    assert!(e.game.pending_rumble.is_none());
    assert_eq!(e.game.pads.rumble_slot(&PadTarget::Room), Some(1));
    assert_eq!(e.game.pads.rumble_slot(&PadTarget::Player), Some(0));
    e.trigger_room_rumble(RumblePulse::BRICK);
    let merged = buzz(&e, 0x20).unwrap();
    assert_eq!(merged.duration_ms, RumblePulse::BRICK.duration_ms);
    e.trigger_room_rumble(RumblePulse::STOP);
    assert_eq!(buzz(&e, 0x20), Some(RumblePulse::STOP));
}

#[test]
fn a_pad_that_drops_out_and_returns_keeps_its_role() {
    let mut e = Editor::new(demo_project(), None);
    e.bind_pad_role(&id(0x20), ControllerRole::ShowRemote);
    e.set_pads(&[device(0, 0x10, 0, 0.0), device(1, 0x20, 0, 0.0)]);
    assert_eq!(e.remote_pad().buttons, GamepadButtons(0x20));
    // It drops out: the remote falls back to Player 1.
    e.set_pads(&[device(0, 0x10, 0, 0.0)]);
    assert_eq!(e.remote_pad().buttons, GamepadButtons(0x10));
    // It comes back in another slot, first in the list: still the show remote.
    e.set_pads(&[device(0, 0x20, 0, 0.0), device(1, 0x10, 0, 0.0)]);
    assert_eq!(e.game.pads.pads[0].role, ControllerRole::ShowRemote);
    assert_eq!(e.game.gamepad_state.buttons, GamepadButtons(0x10));
    assert_eq!(e.remote_pad().buttons, GamepadButtons(0x20));
    // The binding is kept with the show and undoes like any edit.
    assert_eq!(e.project.game.controller_roles.len(), 1);
    e.undo();
    assert!(e.project.game.controller_roles.is_empty());
}

#[test]
fn an_off_pad_plays_nothing_and_no_pad_is_disconnected() {
    let mut e = Editor::new(demo_project(), None);
    e.bind_pad_role(&id(0x10), ControllerRole::Off);
    let mut lone = device(0, 0x10, 50, 0.0);
    lone.state.hid_connected = true;
    let pad = e.set_pads(&[lone]);
    assert!(!pad.connected);
    assert!(pad.hid_connected);
    assert!(!e.room_pad().connected);
    assert!(!e.set_pads(&[]).connected);
    assert!(e.game.pads.pads.is_empty());
}

#[test]
fn a_clip_plays_scaled_ends_by_itself_and_respects_vibration() {
    let mut e = Editor::new(demo_project(), None);
    e.set_pads(&[device(0, 0x10, 0, 0.0)]);
    e.project.game.vibration_percent = 50;
    let clip = HapticClip::preset("Ramp up").unwrap();
    assert!(e.play_haptic_clip(clip, PadTarget::Player));
    let start = e.game.pads.clip.as_ref().unwrap().started;
    // Halfway up the ramp at half strength: about 0.25.
    let (l, r) = e
        .game
        .pads
        .clip_motors(start + Duration::from_millis(600))
        .unwrap();
    assert!(
        (l - 0.25).abs() < 0.01 && (r - 0.25).abs() < 0.01,
        "{l} {r}"
    );
    assert!(e
        .game
        .pads
        .clip_motors(start + Duration::from_millis(1300))
        .is_none());
    assert!(e.game.pads.clip.is_none());
    // Stopping a clip queues a stop.
    e.play_haptic_clip(HapticClip::default(), PadTarget::Room);
    e.stop_haptic_clip();
    assert_eq!(e.game.pending_rumble, Some(RumblePulse::STOP));
    assert!(e.game.pads.clip.is_none());
    // Vibration off or an empty clip: nothing plays.
    e.project.game.vibration = false;
    assert!(!e.play_haptic_clip(HapticClip::default(), PadTarget::Player));
    e.project.game.vibration = true;
    assert!(!e.play_haptic_clip(HapticClip::new(Vec::new(), 0.0, 1.0), PadTarget::Player));
    // `/game/rumble clip:<name>` plays a preset; an unknown name is refused.
    assert!(e.game_rumble_control(&lumap_core::params::ParamValue::Text("clip:thunder".into())));
    assert!(e.game.pads.clip.is_some());
    assert!(!e.game_rumble_control(&lumap_core::params::ParamValue::Text("clip:nope".into())));
    // A clip saved with the show plays by its name, any case, ahead of a preset of that name.
    let own = HapticClip::from_pulse(RumblePulse::new(0.25, 0.5, 777));
    for name in ["Door slam", "Thunder"] {
        assert!(e.project.game.save_clip(name, own.clone()).is_some());
    }
    for spec in ["clip:door SLAM", " clip: Door slam ", "clip:thunder"] {
        e.stop_haptic_clip();
        assert!(
            e.game_rumble_control(&lumap_core::params::ParamValue::Text(spec.into())),
            "{spec}"
        );
        let playing = e.game.pads.clip.as_ref().unwrap();
        assert_eq!(playing.clip.length_ms(), own.length_ms(), "{spec}");
    }
}

#[test]
fn identify_buzzes_one_known_pad_and_blinks_its_own_light() {
    let mut e = Editor::new(demo_project(), None);
    e.set_pads(&[device(0, 0x10, 0, 0.0), device(2, 0x30, 0, 0.0)]);
    assert!(!e.identify_pad("mac:nobody"));
    assert!(e.identify_pad(&id(0x30)));
    assert_eq!(e.game.pads.pending_identify, Some(id(0x30)));
    assert_eq!(e.game.pads.rumble_slot(&PadTarget::Id(id(0x30))), Some(2));
    // This one has no light that lumap can reach, so nothing is said of one.
    assert_eq!(e.status, "Pad 2 is buzzing now.");
    let now = Instant::now();
    assert_eq!(e.identifying(&id(0x30), now).unwrap().0, "buzzing");
    assert_eq!(e.identifying(&id(0x10), now), None);
    assert_eq!(e.identifying(&id(0x30), now + Duration::from_secs(3)), None);
    e.project.blackout = true;
    assert!(!e.identify_pad(&id(0x10)));
}
