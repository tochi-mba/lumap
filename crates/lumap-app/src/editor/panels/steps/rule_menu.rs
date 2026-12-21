//! An automation's right-click menu, on its name and on its live trace: try it now, switch it
//! on or off, duplicate it, copy what its trace says, or delete it (undo brings it back).

use super::super::super::Editor;
use eframe::egui::{self, RichText};
use lumap_core::rules::{trace, Rule};

/// Runs the rule's actions now, skipping its cooldown, as "Try it" does.
pub const TRY: &str = "Try it for real";
/// A copy of the rule after the others.
pub const DUPLICATE: &str = "Duplicate rule";
/// Puts the live trace's line on the clipboard.
pub const COPY_TRACE: &str = "Copy trace line";
/// Deletes the rule.
pub const DELETE: &str = "Delete this rule";

/// The item that switches a rule on or off.
#[must_use]
pub fn toggle_item(enabled: bool) -> &'static str {
    if enabled {
        "Turn rule off"
    } else {
        "Turn rule on"
    }
}

/// What a rule's menu asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pick {
    /// [`TRY`].
    Try,
    /// Switch it on (`true`) or off.
    Enable(bool),
    /// [`DUPLICATE`].
    Duplicate,
    /// [`COPY_TRACE`]: the line is on the clipboard already.
    Copied,
    /// [`DELETE`].
    Delete,
}

/// What the rule's live trace says now.
#[must_use]
pub fn trace_text(editor: &Editor, rule: &Rule) -> String {
    trace::line(editor.rules.engine.trace(&rule.id), editor.sources.time())
}

/// Gives rule `rule` its menu on `r`. Returns what was picked this frame.
pub fn attach(r: &egui::Response, editor: &Editor, rule: &Rule) -> Option<Pick> {
    let mut pick = None;
    r.context_menu(|ui| {
        if ui
            .add_enabled(!editor.show_mode, egui::Button::new(TRY))
            .on_hover_text("Does what it does, for real, without waiting for its moment")
            .on_disabled_hover_text(lumap_session::state::rule_tries::NOT_IN_A_SHOW)
            .clicked()
        {
            pick = Some(Pick::Try);
        }
        if ui
            .button(toggle_item(rule.enabled))
            .on_hover_text("An automation that is off keeps its recipe and never fires")
            .clicked()
        {
            pick = Some(Pick::Enable(!rule.enabled));
        }
        if ui
            .button(DUPLICATE)
            .on_hover_text("A copy after the others, to change without losing this one")
            .clicked()
        {
            pick = Some(Pick::Duplicate);
        }
        if ui
            .button(COPY_TRACE)
            .on_hover_text("What it did the last time its trigger came, and why")
            .clicked()
        {
            let line = format!("{}: {}", rule.name, trace_text(editor, rule));
            ui.ctx().copy_text(line);
            pick = Some(Pick::Copied);
        }
        ui.separator();
        if ui
            .button(RichText::new(DELETE).color(crate::theme::LIVE))
            .on_hover_text("Undo brings it back")
            .clicked()
        {
            pick = Some(Pick::Delete);
        }
        if pick.is_some() {
            ui.close();
        }
    });
    pick
}

/// Does what rule `id`'s menu asked for.
pub fn apply(editor: &mut Editor, id: &str, pick: Pick) {
    match pick {
        Pick::Try => {
            let now_s = editor.sources.time();
            if let Err(why) = editor.try_rule(id, now_s, std::time::Instant::now()) {
                editor.problem(why);
            }
        }
        Pick::Enable(on) => {
            editor.set_rule_enabled(id, on);
        }
        Pick::Duplicate => {
            duplicate(editor, id);
        }
        Pick::Copied => editor.status = "Copied the rule's trace line".into(),
        Pick::Delete => {
            editor.remove_rule(id);
        }
    }
}

/// A copy of rule `id` after the others, called "`<name>` copy". Returns the copy's id.
pub fn duplicate(editor: &mut Editor, id: &str) -> Option<String> {
    let mut copy = editor.project.rules.iter().find(|r| r.id == id)?.clone();
    copy.name = format!("{} copy", copy.name);
    let name = copy.name.clone();
    let fresh = editor.add_rule(copy);
    editor.status = format!("Added \"{name}\"");
    Some(fresh)
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumap_core::project::demo_project;

    #[test]
    fn a_rules_menu_duplicates_switches_and_deletes_it_in_one_step_each() {
        let mut e = Editor::new(demo_project(), None);
        let Some((id, _)) = e.add_starter_rule("doorbell") else {
            unreachable!("the doorbell is a starter recipe")
        };
        let undo = e.history.undo_len();
        let copy = duplicate(&mut e, &id).unwrap_or_default();
        assert_ne!(copy, id);
        assert_eq!(e.project.rules.len(), 2);
        assert!(e.project.rules[1].name.ends_with(" copy"));
        assert_eq!(e.project.rules[1].trigger, e.project.rules[0].trigger);
        apply(&mut e, &copy, Pick::Enable(false));
        assert!(!e.project.rules[1].enabled);
        apply(&mut e, &copy, Pick::Delete);
        assert_eq!(e.project.rules.len(), 1);
        assert_eq!(e.history.undo_len(), undo + 3);
        e.undo();
        assert_eq!(e.project.rules.len(), 2, "undo brings it back");
        assert_eq!(duplicate(&mut e, "gone"), None);
        apply(&mut e, &id, Pick::Copied);
        assert!(e.status.contains("trace"));
        assert_eq!(toggle_item(true), "Turn rule off");
        assert_eq!(toggle_item(false), "Turn rule on");
    }

    #[test]
    fn trying_a_rule_leaves_a_trace() {
        let mut e = Editor::new(demo_project(), None);
        let Some((id, _)) = e.add_starter_rule("doorbell") else {
            unreachable!("the doorbell is a starter recipe")
        };
        apply(&mut e, &id, Pick::Try);
        assert!(e.status.starts_with("Tested rule"), "{}", e.status);
        assert!(!trace_text(&e, &e.project.rules[0]).is_empty());
    }

    #[test]
    fn going_live_right_after_try_it_starts_the_show_as_it_was() {
        use lumap_core::command::{Actor, Command, CommandEnvelope};
        use lumap_core::rules::{RuleAction, RuleTrigger};
        use lumap_session::state::rule_tries::{PUT_BACK_FOR, PUT_BACK_FOR_THE_SHOW};
        let mut e = Editor::new(demo_project(), None);
        e.add_rule(Rule {
            id: "dark".into(),
            name: "Go dark".into(),
            enabled: true,
            trigger: RuleTrigger::Notification { topic: "*".into() },
            conditions: Vec::new(),
            run_during_show: false,
            actions: vec![RuleAction::Blackout { on: true }],
            cooldown_seconds: 0.0,
        });
        let (show, steps) = (e.project.clone(), e.history.undo_len());
        apply(&mut e, "dark", Pick::Try);
        assert!(e.project.blackout, "Try it does it for real");
        let live = e.dispatch(CommandEnvelope::new(Actor::Person, Command::GoLive), 1.0);
        assert!(live.is_ok(), "{live:?}");
        assert!(e.show_mode);
        assert_eq!(e.project, show, "live as it was before the try");
        assert_eq!(e.history.undo_len(), steps);
        assert!(e.status.contains(PUT_BACK_FOR_THE_SHOW), "{}", e.status);
        let later = std::time::Instant::now() + PUT_BACK_FOR * 2;
        assert!(
            !e.tick_rule_tries(later),
            "the try's end has nothing left to do"
        );
        assert_eq!(e.project, show);
    }
}
