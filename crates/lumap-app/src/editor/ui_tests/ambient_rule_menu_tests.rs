//! Right-click menus in the Ambient workspace, through the real UI: an ambient piece's (on its
//! card and on the room canvas), an automation's and the Room Lamp's. Their edits are one undo
//! step each.

#![allow(clippy::unwrap_used)]

use super::context_menu_tests::item;
use super::*;
use crate::editor::panels::steps::ambient::piece_menu::{self, DUPLICATE, EDIT, PREVIEW, REMOVE};
use crate::editor::panels::steps::lamp_menu::{EXTINGUISH, PRESETS, SYNC, TEST};
use crate::editor::panels::steps::rule_menu::{self, DELETE, DUPLICATE as DUPLICATE_RULE, TRY};
use crate::editor::state::ambient::{Content, Put};
use lumap_core::haptics::{LampChoice, LampTile};
use lumap_core::project::{ClockFace, SourceKind};

/// A clock over the whole left wall, the only piece.
fn with_clock() -> Editor {
    let mut project = demo_project();
    project.ambient.pieces.clear();
    let mut editor = Editor::new(project, None);
    let clock = SourceKind::Clock {
        face: ClockFace::Analog,
        seconds: true,
        hours24: true,
        color: [1.0; 4],
        glow: 0.0,
        wide: false,
    };
    editor
        .ambient_put(Put {
            id: "lamp".into(),
            surface: "wall-left".into(),
            content: Content::Kind(clock),
            opacity: None,
            blend: None,
            hours: None,
            sound: None,
        })
        .unwrap();
    editor
}

/// Right-clicks the centre of the first node called `label`, once it is in view.
fn menu_on(h: &mut Harness<'static, LumapApp>, label: &str) {
    // The card's slider, number box and day-part menu are labelled by the name too, and the
    // tree holds the name itself twice, so right-click each name where it is drawn until a
    // piece's menu is open.
    fn centres(h: &Harness<'static, LumapApp>, label: &str) -> Vec<egui::Pos2> {
        let names: Vec<_> = h
            .query_all_by_role_and_label(Role::Label, label)
            .map(|n| n.rect().center())
            .collect();
        if names.is_empty() {
            h.get_all_by_label(label)
                .take(1)
                .map(|n| n.rect().center())
                .collect()
        } else {
            names
        }
    }
    // Twice, as `click` does: a long panel may lay itself out again once it has scrolled.
    for steps in [20, 6] {
        h.get_all_by_label(label).next().unwrap().scroll_to_me();
        h.run_steps(steps);
    }
    for centre in centres(h, label) {
        context_menu_tests::right_click_at(h, centre);
        if h.query_all_by_label(PREVIEW).next().is_some() {
            return;
        }
    }
}

/// The first piece's card says where it is and what it shows.
const CARD: &str = "wall-left: clock, hands";

#[test]
fn a_pieces_menu_opens_duplicates_switches_previews_and_removes_it() {
    let _settings = settings_guard();
    let mut h = harness(with_clock());
    workspace(&mut h, "Ambient");
    let pieces = |h: &Harness<'static, LumapApp>| h.state().editor.project.ambient.pieces.clone();

    menu_on(&mut h, CARD);
    item(&mut h, EDIT);
    assert_eq!(h.state().editor.ambient_selected.as_deref(), Some("lamp"));
    assert!(h.query_by_label("Piece lamp").is_some(), "the inspector");

    // On the room canvas a right-click picks the piece under it and opens its menu.
    h.state_mut().editor.ambient_selected = None;
    settle(&mut h);
    let undo = h.state().editor.history.undo_len();
    menu_on(&mut h, "Room canvas");
    assert_eq!(h.state().editor.ambient_selected.as_deref(), Some("lamp"));
    item(&mut h, DUPLICATE);
    let two = pieces(&h);
    assert_eq!(two.len(), 2);
    assert_eq!(two[1].surface, "wall-left");
    assert_eq!(
        h.state().editor.ambient_selected.as_deref(),
        Some(two[1].id.as_str())
    );
    assert_eq!(h.state().editor.history.undo_len(), undo + 1, "one step");

    menu_on(&mut h, CARD);
    item(&mut h, piece_menu::toggle_item(true));
    assert!(!pieces(&h)[0].visible);
    assert_eq!(h.state().editor.history.undo_len(), undo + 2);

    // The copy is still on: the scene can be shown, the first piece picked.
    menu_on(&mut h, CARD);
    item(&mut h, PREVIEW);
    assert!(h.state().editor.ambient.asked_for() || h.state().editor.ambient.showing());
    assert_eq!(h.state().editor.ambient_selected.as_deref(), Some("lamp"));

    menu_on(&mut h, CARD);
    item(&mut h, REMOVE);
    assert!(h.state().editor.project.ambient.piece("lamp").is_none());
    assert_eq!(pieces(&h).len(), 1, "the copy stays");
    h.state_mut().editor.undo();
    assert!(h.state().editor.project.ambient.piece("lamp").is_some());
}

#[test]
fn a_rule_is_tried_and_put_back_from_the_same_place_and_not_in_a_show() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    let id = h.state_mut().editor.add_rule(lumap_core::rules::Rule {
        id: "dark".into(),
        name: "Dark".into(),
        enabled: true,
        trigger: lumap_core::rules::RuleTrigger::Notification { topic: "*".into() },
        conditions: Vec::new(),
        run_during_show: false,
        actions: vec![lumap_core::rules::RuleAction::Blackout { on: true }],
        cooldown_seconds: 0.0,
    });
    workspace(&mut h, "Ambient");
    for _ in 0..2 {
        click(&mut h, "Try it: Dark");
        assert!(h.state().editor.project.blackout);
        click(&mut h, "Put it back: Dark");
        assert!(!h.state().editor.project.blackout);
    }
    h.state_mut().editor.enter_show_mode();
    rule_menu::apply(&mut h.state_mut().editor, &id, rule_menu::Pick::Try);
    assert!(!h.state().editor.project.blackout);
    assert!(h.state().editor.problem.is_some(), "it says why not");
}

#[test]
fn a_rules_menu_duplicates_switches_tries_and_deletes_it() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    workspace(&mut h, "Ambient");
    click(&mut h, "Keep it: sun_evening");
    let rules = |h: &Harness<'static, LumapApp>| h.state().editor.project.rules.clone();
    let name = rules(&h)[0].name.clone();
    let name_menu = |h: &mut Harness<'static, LumapApp>, name: &str| {
        h.get_by_role_and_label(Role::CheckBox, name).scroll_to_me();
        h.run_steps(20);
        h.get_by_role_and_label(Role::CheckBox, name)
            .click_secondary();
        settle(h);
    };

    let undo = h.state().editor.history.undo_len();
    name_menu(&mut h, &name);
    item(&mut h, DUPLICATE_RULE);
    assert_eq!(rules(&h).len(), 2);
    let copy = rules(&h)[1].clone();
    assert_eq!(copy.name, format!("{name} copy"));
    assert_eq!(copy.actions, rules(&h)[0].actions);

    name_menu(&mut h, &copy.name);
    item(&mut h, rule_menu::toggle_item(true));
    assert!(!rules(&h)[1].enabled);

    name_menu(&mut h, &name);
    item(&mut h, TRY);
    assert!(
        h.state().editor.status.starts_with("Tested rule"),
        "{}",
        h.state().editor.status
    );

    name_menu(&mut h, &copy.name);
    item(&mut h, DELETE);
    assert_eq!(rules(&h).len(), 1);
    // Duplicate, switch and delete are a step each. The try is one more step only until its
    // time is up and it is put back, which a slow machine reaches before the delete.
    let steps = h.state().editor.history.undo_len() - undo;
    assert!(steps == 3 || steps == 4, "{steps} undo steps");
    h.state_mut().editor.undo();
    assert_eq!(rules(&h).len(), 2, "undo brings it back");
}

#[test]
fn the_lamps_menu_holds_a_preset_puts_it_out_and_hands_it_back() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    workspace(&mut h, "Ambient");
    let choice = |h: &Harness<'static, LumapApp>| {
        LampChoice::from_config(&h.state().editor.project.game.lightbar)
    };

    menu_on(&mut h, "Lamp off");
    item(&mut h, PRESETS[2].0);
    assert_eq!(h.state().editor.project.game.lightbar.rgb, PRESETS[2].1);
    assert_eq!(choice(&h).tile, LampTile::FollowShow);
    assert!(choice(&h).hold_shade);

    menu_on(&mut h, "Lamp off");
    item(&mut h, EXTINGUISH);
    assert_eq!(choice(&h).tile, LampTile::Off);

    menu_on(&mut h, "Lamp off");
    item(&mut h, SYNC);
    assert_eq!(choice(&h).tile, LampTile::FollowShow);
    assert!(!choice(&h).hold_shade);

    menu_on(&mut h, "Lamp off");
    item(&mut h, TEST);
    assert!(h.state().editor.rules.notice_lightbar.is_some());
}

#[test]
fn a_rule_that_asks_for_a_recording_says_on_its_card_that_it_will_not_start_one() {
    use crate::editor::panels::steps::rules_ui::WILL_NOT_RECORD;
    let _settings = settings_guard();
    for (address, says) in [("/record/start", true), ("/record/stop", false)] {
        let mut h = harness(Editor::new(demo_project(), None));
        let editor = &mut h.state_mut().editor;
        editor.project.rules.clear();
        editor.add_rule(lumap_core::rules::Rule {
            id: "film".into(),
            name: "Film".into(),
            enabled: true,
            trigger: lumap_core::rules::RuleTrigger::Notification { topic: "*".into() },
            conditions: Vec::new(),
            run_during_show: false,
            actions: vec![lumap_core::rules::RuleAction::Param {
                address: address.into(),
                value: lumap_core::params::ParamValue::Bool(true),
            }],
            cooldown_seconds: 0.0,
        });
        workspace(&mut h, "Ambient");
        let said = h.query_all_by_label(WILL_NOT_RECORD).count();
        assert_eq!(said > 0, says, "{address}");
    }
}
