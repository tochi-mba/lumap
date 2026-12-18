//! Tests for Phone Remote gyro/touchpad pointer hub and "On the Wall" item menu.

use super::*;
use lumap_control::web::wire::{WallItemAction, WallItemVerb};
use lumap_core::project::{demo_project, Piece};

fn test_editor() -> Editor {
    let mut e = Editor::new(demo_project(), None);
    e.project
        .ambient
        .pieces
        .push(Piece::new("clock", "logo", "bars"));
    e
}

fn wall_act(
    kind: WallItemKind,
    id: &str,
    action: WallItemVerb,
    surface: Option<&str>,
) -> WallItemAction {
    WallItemAction {
        kind,
        id: id.into(),
        action,
        surface: surface.map(str::to_string),
        ..WallItemAction::default()
    }
}

#[test]
fn phone_pointer_rejects_stale_seq_enforces_grab_lock_and_settles_on_sleep() {
    let mut e = test_editor();
    let pkt = |client: &str, seq: u64, grab: Option<bool>, sleep: bool| PhonePointerInput {
        client_id: client.into(),
        seq,
        mode: PhonePointerMode::Gyro,
        dx: None,
        dy: None,
        abs_x: Some(0.87),
        abs_y: Some(0.75),
        active: !sleep,
        locked_beam: false,
        grab,
        recenter: false,
        sleep,
        action: None,
    };
    assert!(e
        .apply_phone_pointer(&pkt("p1", 5, Some(true), false), 1.0)
        .unwrap());
    assert!(!e
        .apply_phone_pointer(&pkt("p1", 5, None, false), 1.1)
        .unwrap());
    assert!(!e
        .apply_phone_pointer(&pkt("p1", 3, None, false), 1.2)
        .unwrap());
    assert!(e
        .apply_phone_pointer(&pkt("p2", 1, Some(true), false), 1.3)
        .is_err());
    assert!(e
        .apply_phone_pointer(&pkt("p1", 6, None, true), 1.4)
        .unwrap());
    assert!(e
        .apply_phone_pointer(&pkt("p2", 2, Some(true), false), 1.5)
        .is_ok());
    assert_eq!(e.remote_phone_pointers().len(), 2);
    assert!(!e.phone_pointer_osc_packets().is_empty());
}

#[test]
fn wall_item_actions_move_mute_nudge_dismiss_and_widget_deck() {
    let mut e = test_editor();
    let mut second = e.project.surfaces[0].clone();
    second.id = "desk".into();
    e.project.surfaces.push(second);

    let items = e.remote_wall_items();
    let clock = items
        .iter()
        .find(|i| i.id == "clock" && i.surface_id == "logo")
        .unwrap();
    assert!(
        clock.widget_deck.is_some(),
        "wall items carry widget_deck for Phone Remote bottom sheet"
    );
    assert!(e
        .apply_wall_item_action(
            &wall_act(
                WallItemKind::Piece,
                "clock",
                WallItemVerb::MoveWall,
                Some("desk")
            ),
            1.0
        )
        .unwrap());
    assert_eq!(e.project.ambient.piece("clock").unwrap().surface, "desk");

    // WidgetAction routes through execute_widget_control_action cleanly.
    let mut deck_act = wall_act(
        WallItemKind::Piece,
        "clock",
        WallItemVerb::WidgetAction,
        None,
    );
    deck_act.widget_action = Some("chime_mute".into());
    assert!(e.apply_wall_item_action(&deck_act, 1.5).unwrap());

    let placed = e
        .add_memory_pin("desk", [0.5, 0.5], "Take keys", None, None, None)
        .unwrap();
    assert!(e
        .apply_wall_item_action(
            &wall_act(
                WallItemKind::Pin,
                &placed.pin.id,
                WallItemVerb::Dismiss,
                None
            ),
            2.0
        )
        .unwrap());
    assert!(e.project.memory_pins.get(&placed.pin.id).unwrap().dismissed);
    assert!(e
        .apply_wall_item_action(
            &wall_act(
                WallItemKind::Pin,
                &placed.pin.id,
                WallItemVerb::UndoDismiss,
                None
            ),
            2.5
        )
        .unwrap());
    assert!(!e.project.memory_pins.get(&placed.pin.id).unwrap().dismissed);
}
