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
//!   ([`super::keep`]): the rule does it again the next time. That holds when a person presses
//!   the rule's Test button too: the value is still the rule's, not a projector setting chosen
//!   by hand, and the rule sets it again whenever it fires.
//! - **It changes the saved show**: anything at all while editing (the project then *is* the
//!   show file), or, while live, an edit that writes to the show file by itself (an Atmosphere
//!   that replaces the ambient scene). That is one step in Undo named `Automation: <name>`,
//!   however many things the rule changed, so Undo takes the automation away rather than
//!   skipping it, and the person's next edit starts a step of its own.
//!
//! The step keeps only the values the rule changed, before and after ([`diff::ShowDiff`]), not
//! the whole show. Controllers move values without leaving steps, so undoing or redoing the
//! automation puts back what the rule changed and nothing else: a fader moved after the rule
//! fired stays where it was moved. Where the rule replaced something whole (an Atmosphere's
//! ambient scene), that whole part goes back.
//!
//! The same rule firing again, or ending its hold, with nothing recorded in between, is folded
//! into its step: a rule that fires every few seconds while the show is being edited leaves one
//! step, not hundreds that push the person's own edits out of Undo.
//!
//! A try (`rule_tries.rs`) already folds what it ran into one step of its own, so a firing
//! inside a try, or inside another firing, adds nothing here.

#[path = "rule_diff.rs"]
mod diff;
#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "rule_steps_tests.rs"]
mod tests;

use super::Editor;
pub(super) use diff::carry_restarts;
use diff::ShowDiff;
use lumap_core::project::Project;
use lumap_core::rules::held::RULES_HELD_EXTRA_KEY;
use lumap_core::undo::Command as UndoCommand;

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

/// One automation's change to the saved show: the values it changed. The rules' own record of
/// what they hold (`project.extra.rules_held`) is never one of them: it follows the running
/// rules, not the history.
#[derive(Debug, Clone)]
struct AutomationStep {
    diff: ShowDiff,
    /// The rule's id: a later firing of the same rule folds into this step.
    rule: String,
}

impl UndoCommand<Project> for AutomationStep {
    fn apply(&self, p: &mut Project) {
        self.diff.put(p, true);
    }
    fn revert(&self, p: &mut Project) {
        self.diff.put(p, false);
    }
    fn coalesce_key(&self) -> Option<String> {
        Some(format!("automation:{}", self.rule))
    }
    fn merge(&mut self, later: &dyn UndoCommand<Project>) -> bool {
        match later.as_any().downcast_ref::<Self>() {
            Some(l) if l.rule == self.rule => {
                self.diff.then(&l.diff);
                true
            }
            _ => false,
        }
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

impl Editor {
    /// Runs `fire` (the actions of the rule with id `rule`, or the end of its hold) and records
    /// what it did as described in this module: one step named `label` when it changed the
    /// saved show (folded into the rule's step just before when nothing came between), nothing
    /// at all when it only moved live values.
    pub(super) fn as_automation<R>(
        &mut self,
        rule: &str,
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
        match self.project.extra.get(RULES_HELD_EXTRA_KEY) {
            Some(v) => {
                before.extra.insert(RULES_HELD_EXTRA_KEY.into(), v.clone());
            }
            None => {
                before.extra.remove(RULES_HELD_EXTRA_KEY);
            }
        }
        let saved_show_changed = if self.show_mode {
            made > 0
        } else {
            before != self.project
        };
        let diff = if saved_show_changed {
            ShowDiff::between(&before, &self.project)
        } else {
            Some(ShowDiff::default())
        };
        match diff {
            Some(diff) if diff.is_empty() => {
                for _ in 0..made {
                    self.history.forget_top();
                }
                // Live values are not a change to the show: it is as saved as it was.
                self.dirty = dirty;
            }
            Some(diff) => {
                self.record_automation(rule, label(), diff, made, recorded);
                self.dirty = true;
            }
            None => {
                // Cannot happen for a show that can be saved; the firing's own steps stay.
                log::warn!("automation: its change could not be kept as one step");
                self.dirty = true;
            }
        }
        self.history.commit();
        out
    }

    /// Records `diff` as the rule's one step in place of the `made` steps its firing left,
    /// folded into the step the same rule left just before when nothing was recorded since.
    fn record_automation(
        &mut self,
        rule: &str,
        label: String,
        diff: ShowDiff,
        made: usize,
        recorded: u64,
    ) {
        let step = Box::new(AutomationStep {
            diff,
            rule: rule.to_string(),
        });
        if self.rules.automation_top == Some(recorded) {
            self.history.fold_top(made, Some(label), step);
            // Fired and put back: a step that changes nothing is not one.
            let top = self.history.undo_len().checked_sub(1);
            let empty = top
                .and_then(|i| self.history.command_at(i))
                .and_then(|c| c.as_any().downcast_ref::<AutomationStep>())
                .is_some_and(|s| s.diff.is_empty());
            if empty {
                self.history.forget_top();
                self.rules.automation_top = None;
                return;
            }
        } else {
            self.history.squash_top(made, Some(label), step);
        }
        self.rules.automation_top = Some(self.history.recorded());
    }
}
