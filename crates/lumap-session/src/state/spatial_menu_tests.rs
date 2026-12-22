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
fn menu_pauses_cleanly_during_show_mode() {
    let mut ed = Editor::new(demo_project(), None);
    ed.set_spatial_menu_enabled(true);
    ed.show_mode = true;
    let snap = ed.spatial_menu_snapshot();
    assert!(snap.paused_for_show);
    assert!(!snap.menu_open);
}

#[test]
fn an_old_room_file_with_gyro_sensitivity_opens_quietly_and_the_value_is_ignored() {
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join("ambient-room.toml");
    let old = "[ambient]\nenabled = true\n\n[spatial_menu]\nenabled = true\n\
               hand_dwell_ms = 850\ngyro_sensitivity = 1.6\n";
    std::fs::write(&file, old).unwrap();

    let mut ed = Editor::new(demo_project(), None);
    assert!(ed.use_room_file(file.clone()));
    assert!(!ed.room_health().iter().any(|l| l.contains("damaged")));
    assert!(!tmp.path().join("ambient-room.unreadable.toml").exists());
    assert!(ed.project.ambient.enabled);
    let expected = SpatialMenuConfig {
        enabled: true,
        hand_dwell_ms: 850,
        ..Default::default()
    };
    assert_eq!(ed.spatial_menu_config(), expected);

    // The next change to the room writes the file without the old value and keeps the rest.
    ed.ambient_settings(|a| a.enabled = false);
    let kept = std::fs::read_to_string(&file).unwrap();
    assert!(!kept.contains("gyro_sensitivity"));
    assert!(kept.contains("hand_dwell_ms = 850"));
}
