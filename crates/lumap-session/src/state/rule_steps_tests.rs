//! A rule's step in Undo keeps only what the rule changed: controllers' values made after it
//! fired survive Undo and Redo, and a rule firing again and again leaves one step.

use crate::state::Editor;
use lumap_core::params::{ParamPatch, ParamValue};
use lumap_core::project::demo_project;
use lumap_core::rules::{Notification, Rule, RuleAction, RuleEnd, RuleTrigger};

fn rule(id: &str, actions: Vec<RuleAction>) -> Rule {
    Rule {
        id: id.into(),
        name: id.into(),
        enabled: true,
        trigger: RuleTrigger::Notification { topic: "*".into() },
        conditions: Vec::new(),
        run_during_show: true,
        actions,
        cooldown_seconds: 0.0,
    }
}

fn hide_logo() -> Rule {
    rule(
        "hide",
        vec![RuleAction::ShowSurface {
            surface: "logo".into(),
            visible: false,
        }],
    )
}

fn ring(e: &mut Editor, now: f64) {
    assert!(e.dispatch_notification(Notification::new("doorbell", "Door", ""), now) > 0);
}

/// A controller (OSC, MIDI, the phone) moving a value: no step in Undo.
fn controller(e: &mut Editor, address: &str, value: f64, now: f64) {
    let patch = ParamPatch {
        address: address.parse().unwrap(),
        value: ParamValue::Number(value),
    };
    assert!(e.handle_control(&patch, now));
}

fn logo_visible(e: &Editor) -> bool {
    e.project.surface("logo").unwrap().visible
}

fn opacity(e: &Editor, surface: &str) -> f64 {
    e.project.surface(surface).unwrap().opacity
}

#[test]
fn undo_and_redo_of_a_rule_leave_a_controllers_later_value_alone() {
    let mut e = Editor::new(demo_project(), None);
    e.add_rule(hide_logo());
    let steps = e.history.undo_len();
    ring(&mut e, 1.0);
    assert!(!logo_visible(&e));
    assert_eq!(e.history.undo_len(), steps + 1);
    controller(&mut e, "/surface/wall-left/opacity", 0.3, 2.0);
    assert_eq!(
        e.history.undo_len(),
        steps + 1,
        "a controller leaves no step"
    );

    assert!(e.undo());
    assert!(logo_visible(&e), "the rule's change is taken away");
    assert!(
        (opacity(&e, "wall-left") - 0.3).abs() < 1e-6,
        "the fader stays where it was moved"
    );
    assert!(e.redo());
    assert!(!logo_visible(&e), "redo puts back the rule's change");
    assert!(
        (opacity(&e, "wall-left") - 0.3).abs() < 1e-6,
        "and only that"
    );
}

#[test]
fn twenty_firings_of_one_rule_are_one_step_and_the_persons_edit_stays_undoable() {
    let mut e = Editor::new(demo_project(), None);
    e.add_rule(rule(
        "dim",
        vec![RuleAction::Param {
            address: "/surface/wall-left/opacity".into(),
            value: ParamValue::Number(0.5),
        }],
    ));
    let master = e.project.master;
    assert!(e.set_param("/show/master", ParamValue::Number(0.3)));
    e.commit();
    let steps = e.history.undo_len();
    for i in 0..20 {
        // A controller brings the value up between firings, so every firing changes it.
        controller(
            &mut e,
            "/surface/wall-left/opacity",
            0.9,
            f64::from(i) * 5.0,
        );
        ring(&mut e, f64::from(i) * 5.0 + 1.0);
        assert!((opacity(&e, "wall-left") - 0.5).abs() < 1e-6);
    }
    assert_eq!(
        e.history.undo_len(),
        steps + 1,
        "one step for twenty firings"
    );
    assert_eq!(e.history.undo_label(), Some("Automation: dim"));

    assert!(e.undo());
    // Before the first firing the controller had already brought the value to 0.9 (it moves
    // first in every round); that live move is not the rule's, so Undo leaves it.
    assert!(
        (opacity(&e, "wall-left") - 0.9).abs() < 1e-6,
        "back to before the first firing: {}",
        opacity(&e, "wall-left")
    );
    assert!(
        (e.project.master - 0.3).abs() < 1e-9,
        "the person's edit stays"
    );
    assert!(e.undo(), "the person's edit is still in Undo");
    assert!((e.project.master - master).abs() < 1e-9);
}

#[test]
fn a_persons_edit_between_firings_keeps_them_apart_and_a_hold_that_ends_at_once_leaves_none() {
    let mut e = Editor::new(demo_project(), None);
    let mut r = hide_logo();
    r.set_end_policy(RuleEnd::ForMinutes { minutes: 1 });
    e.add_rule(r);
    let steps = e.history.undo_len();
    ring(&mut e, 1.0);
    e.tick_rule_watches(70.0);
    assert!(logo_visible(&e), "the hold put the logo back");
    assert_eq!(
        e.history.undo_len(),
        steps,
        "fired and put back with nothing between: nothing to undo"
    );
    ring(&mut e, 80.0);
    assert!(e.set_param("/show/master", ParamValue::Number(0.3)));
    e.commit();
    e.tick_rule_watches(150.0);
    assert!(logo_visible(&e));
    assert_eq!(
        e.history.undo_len(),
        steps + 3,
        "after the person's edit the end is a step of its own"
    );
    ring(&mut e, 160.0);
    assert!(!logo_visible(&e));
    assert_eq!(
        e.history.undo_len(),
        steps + 2,
        "the next firing straight after the end cancels it out"
    );
    assert!(e.undo() && e.undo());
    assert!(
        logo_visible(&e),
        "the firing before the edit is still undoable"
    );
}

#[test]
fn undoing_a_rules_atmosphere_restores_the_scene_and_leaves_a_controllers_value() {
    let mut e = Editor::new(demo_project(), None);
    e.project.ambient.pieces.clear();
    let mut calm = rule(
        "calm",
        vec![RuleAction::AmbientPreset {
            preset: "calm night".into(),
        }],
    );
    calm.name = "Calm evening".into();
    e.add_rule(calm);
    e.enter_show_mode();
    assert!(e.wall_can_be_borrowed());
    let steps = e.history.undo_len();
    ring(&mut e, 1.0);
    assert!(
        !e.project.ambient.pieces.is_empty(),
        "the atmosphere went up"
    );
    assert_eq!(e.history.undo_len(), steps + 1);
    assert_eq!(e.history.undo_label(), Some("Automation: Calm evening"));
    controller(&mut e, "/surface/wall-right/opacity", 0.4, 2.0);
    e.exit_show_mode();

    assert!(e.undo());
    assert!(
        e.project.ambient.pieces.is_empty(),
        "the ambient scene is back"
    );
    assert!(
        (opacity(&e, "wall-right") - 0.4).abs() < 1e-6,
        "the controller's value stays"
    );
}
