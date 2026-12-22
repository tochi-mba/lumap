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

/// A room with a clock and a plain colour on its walls.
const ROOM: &str = r#"
schema_version = 2
name = "room"

[[outputs]]
id = "o"
width = 1280
height = 720

[[sources]]
id = "time"
kind = "clock"

[[sources]]
id = "red"
kind = "solid"
color = [1.0, 0.0, 0.0, 1.0]

[[surfaces]]
id = "wall"
output = "o"
source = "red"

[[ambient.pieces]]
id = "clock"
surface = "wall"
source = "time"

[[ambient.pieces]]
id = "colour"
surface = "wall"
source = "red"
"#;

/// An order of buttons only a hand-written file could hold: no lumap ever offered to set one.
const STORED_ORDER: &str = r#"
[widget_control_prefs.primary_order]
clock = ["toggle_24h", "remove"]
generic_piece = ["remove"]
"#;

#[test]
fn an_order_of_buttons_left_in_a_file_is_ignored_and_the_file_still_opens() {
    let open = |text: &str| {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("show.lumap.toml");
        std::fs::write(&path, text).unwrap();
        let mut ed = Editor::open(&path).unwrap();
        let said = ed.status.clone();
        ed.set_spatial_menu_enabled(true);
        (dir, ed, said)
    };
    let (_plain_dir, mut plain, plain_said) = open(ROOM);
    let (_old_dir, mut old, old_said) = open(&format!("{ROOM}{STORED_ORDER}"));
    assert_eq!(old_said, plain_said, "nothing is said about the old value");

    let phone = |ed: &Editor| -> Vec<_> {
        let items = ed.remote_wall_items();
        items.into_iter().map(|i| i.widget_deck.unwrap()).collect()
    };
    assert_eq!(phone(&plain).len(), 2);
    assert_eq!(phone(&old), phone(&plain), "the phone's list");

    for (id, first) in [("clock", "chime_mute"), ("colour", "show_hide")] {
        let on_the_wall = |ed: &mut Editor| {
            let target = MenuTargetKind::AmbientPiece {
                id: id.into(),
                label: id.into(),
                surface_id: "wall".into(),
                anchor: [0.5, 0.5],
                visible: true,
            };
            let _ = ed.tick_spatial_menu_with(&SpatialMenuTickInput {
                dt_ms: 16,
                now_s: 1.0,
                open_target: Some(target),
                ..Default::default()
            });
            let snap = ed.spatial_menu_snapshot();
            assert!(snap.menu_open);
            snap.active_deck.unwrap()
        };
        let deck = on_the_wall(&mut old);
        assert_eq!(deck.primary_actions[0].id, first);
        assert_eq!(deck, on_the_wall(&mut plain), "the menu on the wall");
    }

    // The old value is left in the file: only the menus stopped reading it.
    assert!(old.project.to_toml().unwrap().contains("toggle_24h"));
}
