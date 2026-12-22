use super::*;
use lumap_core::project::demo_project;
use lumap_core::rules::RuleAction;
use lumap_core::spatial_menu::WallButtonIcon;

#[test]
fn undoable_pin_snooze_dismiss_and_follower_pin_from_menu() {
    let mut ed = Editor::new(demo_project(), None);
    ed.set_spatial_menu_enabled(true);
    let surf = ed.project.surfaces[0].id.clone();
    let placed = ed
        .add_memory_pin(&surf, [0.5, 0.5], "Take tea", None, Some(1_000), None)
        .unwrap();
    let pid = placed.pin.id.clone();

    ed.apply_spatial_menu_effect(
        &SpatialMenuEffect::SnoozedPin {
            id: pid.clone(),
            added_secs: 900,
        },
        1.0,
    );
    assert!(
        ed.project
            .memory_pins
            .get(&pid)
            .unwrap()
            .timer_due_unix
            .unwrap()
            >= 900
    );
    assert!(ed.undo());

    ed.apply_spatial_menu_effect(&SpatialMenuEffect::DismissedPin { id: pid.clone() }, 2.0);
    assert!(ed.project.memory_pins.get(&pid).unwrap().dismissed);
    assert!(ed.undo());
    assert!(!ed.project.memory_pins.get(&pid).unwrap().dismissed);
}

#[test]
fn wall_button_fires_across_hand_gyro_laser_and_bridge_touch_with_cooldown() {
    let mut ed = Editor::new(demo_project(), None);
    ed.set_spatial_menu_enabled(true);
    let surf = ed.project.surfaces[0].id.clone();
    let btn_id = ed.add_wall_button(WallButton {
        id: "lamp".into(),
        label: "Bedside lamp".into(),
        surface_id: surf,
        anchor: [0.5, 0.5],
        icon: WallButtonIcon::Light,
        action: RuleAction::Blackout { on: true },
        dwell_ms: 350,
        enabled: true,
    });

    assert!(ed.dispatch_bridge_wall_touch(&btn_id, 1.0));
    assert!(ed.project.blackout);
    assert!(!ed.dispatch_bridge_wall_touch(&btn_id, 1.1));

    let _ = ed.tick_spatial_menu_with(&SpatialMenuTickInput {
        dt_ms: 600,
        now_s: 2.0,
        ..Default::default()
    });
    ed.execute_wall_rule_action(&RuleAction::Blackout { on: false }, 2.0)
        .unwrap();
    assert!(!ed.project.blackout);

    let r = ed.room_surface_rects()[0].1;
    let spot = [f64::from(r[0] + r[2] * 0.5), f64::from(r[1] + r[3] * 0.5)];
    let eff = ed.tick_spatial_menu_with(&SpatialMenuTickInput {
        dt_ms: 400,
        now_s: 2.4,
        laser_spot: Some(spot),
        ..Default::default()
    });
    assert!(eff
        .iter()
        .any(|e| matches!(e, SpatialMenuEffect::FiredWallButton { .. })));
    assert!(ed.project.blackout);
}

#[test]
fn a_wall_buttons_buzz_is_in_the_command_log_and_an_unknown_one_is_refused() {
    let mut ed = Editor::new(demo_project(), None);
    let press = |ed: &mut Editor, spec: &str| {
        ed.execute_wall_rule_action(&RuleAction::Rumble { spec: spec.into() }, 1.0)
    };
    press(&mut ed, "heavy").unwrap();
    assert!(ed.game.pending_rumble.is_some());
    let last = ed.bus.recent_audit().back().unwrap();
    assert_eq!(last.actor, lumap_core::command::Actor::Person);
    assert!(last.accepted && last.says == "set /game/rumble");

    ed.game.pending_rumble = None;
    let why = press(&mut ed, "wobble").unwrap_err();
    assert!(why.contains("/game/rumble"), "{why}");
    assert!(ed.game.pending_rumble.is_none());
}

#[test]
fn menu_pauses_cleanly_during_show_mode() {
    let mut ed = Editor::new(demo_project(), None);
    ed.set_spatial_menu_enabled(true);
    ed.show_mode = true;
    let snap = ed.spatial_menu_snapshot();
    assert!(snap.paused_for_show);
    assert!(!snap.menu_open);
}
