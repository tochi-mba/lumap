//! What an automation's firing leaves in Undo.
//!
//! A rule that fires by itself does one of two things to the show:
//!
//! - **It moves live values** while the show is live: a surface hidden, a pet's pose, a
//!   blackout. These are what a controller (OSC, MIDI, the phone) sends and a cue's crossfade
//!   does: they move the show and are gone when it closes. They leave no step in Undo (Undo is
//!   off while live anyway), and they do not mark the show as changed: a rule firing every
//!   minute through the night never floods the history or asks to be saved. Nor is a rule's
//!   value under `/output/` written into the show file the way a person's is
//!   ([`super::keep`]): the rule does it again the next time.
//! - **It changes the saved show**: anything at all while editing (the project then *is* the
//!   show file), or, while live, an edit that writes to the show file by itself (an Atmosphere
//!   that replaces the ambient scene). That is one step in Undo named `Automation: <name>`,
//!   however many things the rule changed, so Undo takes the automation away rather than
//!   skipping it, and the person's next edit starts a step of its own.
//!
//! A try (`rule_tries.rs`) already folds what it ran into one step of its own, so a firing
//! inside a try, or inside another firing, adds nothing here.

use super::Editor;
use lumap_core::project::Project;
use lumap_core::rules::held::RULES_HELD_EXTRA_KEY;
use lumap_core::undo::Command as UndoCommand;
use std::sync::Arc;

/// The name of the undo step a firing of the automation called `name` leaves.
#[must_use]
pub fn automation_step_name(name: &str) -> String {
    format!("Automation: {name}")
}

/// The name of the undo step the automation called `name` leaves when it ends and puts back
/// what it held.
#[must_use]
pub fn automation_end_step_name(name: &str) -> String {
    format!("Automation ended: {name}")
}

/// One automation's change to the saved show. The rules' own record of what they hold
/// (`project.extra.rules_held`) is left as it is on undo and redo: it follows the running rules,
/// not the history.
#[derive(Debug, Clone)]
struct AutomationStep {
    before: Arc<Project>,
    after: Arc<Project>,
}

/// Gives `p` the same record of held rule changes as `from` has.
fn take_held(p: &mut Project, from: Option<toml::Value>) {
    match from {
        Some(v) => {
            p.extra.insert(RULES_HELD_EXTRA_KEY.into(), v);
        }
        None => {
            p.extra.remove(RULES_HELD_EXTRA_KEY);
        }
    }
}

/// Puts `to` in place of `p`, keeping `p`'s record of held rule changes.
fn put(p: &mut Project, to: &Project) {
    let held = p.extra.get(RULES_HELD_EXTRA_KEY).cloned();
    p.clone_from(to);
    take_held(p, held);
}

impl UndoCommand<Project> for AutomationStep {
    fn apply(&self, p: &mut Project) {
        put(p, &self.after);
    }
    fn revert(&self, p: &mut Project) {
        put(p, &self.before);
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

impl Editor {
    /// Runs `fire` (a rule's actions, or the end of its hold) and records what it did as
    /// described in this module: one step named `label` when it changed the saved show,
    /// nothing at all when it only moved live values.
    pub(super) fn as_automation<R>(
        &mut self,
        label: impl FnOnce() -> String,
        fire: impl FnOnce(&mut Self) -> R,
    ) -> R {
        if self.rules.automation_step {
            return fire(self);
        }
        self.history.commit();
        let mut before = self.project.clone();
        let dirty = self.dirty;
        let recorded = self.history.recorded();
        self.rules.automation_step = true;
        let out = fire(self);
        self.rules.automation_step = false;
        let made =
            usize::try_from(self.history.recorded().wrapping_sub(recorded)).unwrap_or(usize::MAX);
        // The held record follows the rules, not the show: it never makes a step by itself.
        take_held(
            &mut before,
            self.project.extra.get(RULES_HELD_EXTRA_KEY).cloned(),
        );
        let saved_show_changed = if self.show_mode {
            made > 0
        } else {
            before != self.project
        };
        if saved_show_changed {
            let after = Arc::new(self.project.clone());
            let step = AutomationStep {
                before: Arc::new(before),
                after,
            };
            self.history.squash_top(made, Some(label()), Box::new(step));
            self.dirty = true;
        } else {
            for _ in 0..made {
                self.history.forget_top();
            }
            // Live values are not a change to the show: it is as saved as it was.
            self.dirty = dirty;
        }
        self.history.commit();
        out
    }
}
