use super::*;
use lumap_core::project::demo_project;
use lumap_core::rules::{Rule, RuleAction, RuleTrigger};
use lumap_sources::live_input::gamepad::{ControllerDevice, ControllerKey, GamepadSource};
use std::time::Duration;

fn shaken(g: f32, motion: bool) -> ControllerDevice {
    ControllerDevice {
        key: ControllerKey::Mac([1, 2, 3, 4, 5, 6]),
        slot: 0,
        rumble_slot: None,
        light: None,
        state: GamepadState {
            connected: true,
            source: if motion {
                GamepadSource::SonyHid
            } else {
                GamepadSource::XInput
            },
            motion,
            accel: [0.0, g, 0.0],
            ..GamepadState::default()
        },
    }
}

fn shake_rule() -> Rule {
    Rule {
        id: "shake".into(),
        name: "shake".into(),
        enabled: true,
        trigger: RuleTrigger::GamepadShake,
        conditions: Vec::new(),
        run_during_show: true,
        actions: vec![RuleAction::WallToast {
            text: "shaken".into(),
            duration_ms: 1000,
        }],
        cooldown_seconds: 0.0,
    }
}

/// Half a second of hard shaking from `t0`: the acceleration swinging between 2.5 g and
/// 0.5 g ten times a second, a reading every 10 ms.
fn shake_for(e: &mut Editor, t0: Instant, motion: bool) {
    for i in 0..50u64 {
        let g = if i % 10 < 5 { 2.5 } else { 0.5 };
        e.set_pads_at(&[shaken(g, motion)], t0 + Duration::from_millis(i * 10));
    }
}

#[test]
fn shaking_the_show_remote_fires_the_shake_rule_once() {
    let mut e = Editor::new(demo_project(), None);
    e.add_rule(shake_rule());
    assert!(
        e.rules_need_gamepad(),
        "a shake rule keeps the controllers read"
    );
    let t0 = Instant::now();
    // Held still: nothing.
    for i in 0..100u64 {
        e.set_pads_at(&[shaken(1.0, true)], t0 + Duration::from_millis(i * 10));
    }
    assert!(e.rules.engine.last_fired("shake").is_none());
    let t1 = t0 + Duration::from_secs(2);
    shake_for(&mut e, t1, true);
    assert!(e.rules.engine.last_fired("shake").is_some());
    assert_eq!(e.game.pads.motion.shakes, 1, "one shake, however long");
}

#[test]
fn an_xbox_pad_has_no_motion_to_shake() {
    let mut e = Editor::new(demo_project(), None);
    e.add_rule(shake_rule());
    shake_for(&mut e, Instant::now(), false);
    assert!(e.rules.engine.last_fired("shake").is_none());
    assert_eq!(e.game.pads.motion.shakes, 0);
}

#[test]
fn tilt_steers_only_when_asked_and_only_with_motion() {
    let mut e = Editor::new(demo_project(), None);
    let mut pad = GamepadState {
        connected: true,
        motion: true,
        // Rolled right: the up reaction leans to -x.
        accel: [-0.57, 0.8, 0.0],
        ..GamepadState::default()
    };
    let mut input = ArcadeInput::default();
    e.apply_tilt(&pad, &mut input);
    assert!(input.axis_x.abs() < 1e-6, "off until /game/tilt");
    e.project.game.tilt_steer = true;
    e.apply_tilt(&pad, &mut input);
    assert!((input.axis_x - 1.0).abs() < 1e-4, "{}", input.axis_x);
    // The stick pushed further wins.
    let mut input = ArcadeInput {
        axis_x: -0.2,
        ..ArcadeInput::default()
    };
    pad.accel = [0.1, 1.0, 0.0];
    e.apply_tilt(&pad, &mut input);
    assert!(
        (input.axis_x + 0.2).abs() < 1e-6,
        "a small tilt left: the stick stays"
    );
    pad.motion = false;
    let mut input = ArcadeInput::default();
    pad.accel = [-0.57, 0.8, 0.0];
    e.apply_tilt(&pad, &mut input);
    assert!(input.axis_x.abs() < 1e-6, "no motion, no tilt");
}
