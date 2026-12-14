use super::*;
use lumap_core::arcade::ArcadeInput;
use lumap_core::project::demo_project;
use lumap_sources::live_input::gamepad::{
    ControllerKey, GamepadButtons, GamepadSource, GamepadState,
};
use std::time::Duration;

fn resting(ly: f32) -> ControllerDevice {
    ControllerDevice {
        key: ControllerKey::Slot(0),
        slot: 0,
        rumble_slot: Some(0),
        state: GamepadState {
            connected: true,
            source: GamepadSource::XInput,
            left_y: ly,
            ..GamepadState::default()
        },
    }
}

/// Centres pad `d` over a second and a half of readings starting at `t0`.
fn centre(e: &mut Editor, d: ControllerDevice, t0: Instant) {
    e.set_pads_at(&[d], t0);
    assert!(e.centre_sticks_at(t0));
    assert!(e.centring_sticks());
    for i in 1..=15u64 {
        e.set_pads_at(&[d], t0 + Duration::from_millis(i * 100));
    }
}

#[test]
fn a_centred_rest_reads_zero_everywhere_the_sticks_are_read() {
    let mut e = Editor::new(demo_project(), None);
    let t0 = Instant::now();
    let pad = e.set_pads_at(&[resting(0.15)], t0);
    assert!((pad.left_y - 0.15).abs() < 1e-6, "no rest yet: raw");
    centre(&mut e, resting(0.15), t0);
    assert!(!e.centring_sticks());
    let rest = e.game.sticks.rests[&ControllerKey::Slot(0).id()];
    assert!((rest[1] - 0.15).abs() < 1e-4, "{rest:?}");
    assert!(e
        .game
        .sticks
        .note
        .as_deref()
        .unwrap_or("")
        .contains("centred"));

    // Player 1, the device cards and the game all read the centred stick.
    let pad = e.set_pads_at(&[resting(0.15)], t0 + Duration::from_secs(2));
    assert!(pad.left_y.abs() < 1e-4);
    assert!(e.game.pads.pads[0].state.left_y.abs() < 1e-4);
    assert!((e.player_raw_pad().left_y - 0.15).abs() < 1e-6);
    // Full travel still reaches the end.
    let pad = e.set_pads_at(&[resting(1.0)], t0 + Duration::from_secs(3));
    assert!((pad.left_y - 1.0).abs() < 1e-5);
    let pad = e.set_pads_at(&[resting(-1.0)], t0 + Duration::from_secs(3));
    assert!((pad.left_y + 1.0).abs() < 1e-5);
    let mut input = ArcadeInput::default();
    let mut d = resting(0.15);
    d.state.left_x = 0.0;
    let pad = e.set_pads_at(&[d], t0 + Duration::from_secs(4));
    e.apply_gamepad(pad, &mut input);
    assert!(input.axis_x.abs() < 1e-6);
}

#[test]
fn centring_refuses_a_pushed_stick_and_needs_a_controller() {
    let mut e = Editor::new(demo_project(), None);
    let t0 = Instant::now();
    assert!(!e.centre_sticks_at(t0), "no controller");
    assert_eq!(
        e.game.sticks.note.as_deref(),
        Some("No controller to centre.")
    );
    e.set_pads_at(&[resting(0.0)], t0);
    assert!(e.centre_sticks_at(t0));
    e.set_pads_at(&[resting(0.8)], t0 + Duration::from_millis(100));
    assert!(!e.centring_sticks());
    assert!(e.game.sticks.rests.is_empty());
    assert!(e
        .game
        .sticks
        .note
        .as_deref()
        .unwrap_or("")
        .contains("stick was pushed"));
    let mut held = resting(0.0);
    held.state.buttons = GamepadButtons(GamepadButtons::SOUTH);
    assert!(e.centre_sticks_at(t0));
    e.set_pads_at(&[held], t0 + Duration::from_millis(100));
    assert!(e.game.sticks.rests.is_empty());
    // The pad going away ends it too.
    assert!(e.centre_sticks_at(t0));
    e.set_pads_at(&[], t0 + Duration::from_millis(100));
    assert!(!e.centring_sticks());
    assert!(e.game.sticks.rests.is_empty());
}

#[test]
fn a_resting_stick_is_noticed_as_drift_until_it_is_centred() {
    let mut e = Editor::new(demo_project(), None);
    let t0 = Instant::now();
    for s in 0..=6u64 {
        e.set_pads_at(&[resting(0.15)], t0 + Duration::from_secs(s));
    }
    assert_eq!(
        e.stick_drift_line().as_deref(),
        Some("Left stick drifts (rests at +0.15)")
    );
    let t1 = t0 + Duration::from_secs(7);
    centre(&mut e, resting(0.15), t1);
    for s in 0..=6u64 {
        e.set_pads_at(&[resting(0.15)], t1 + Duration::from_secs(2 + s));
    }
    assert_eq!(e.stick_drift_line(), None);
}
