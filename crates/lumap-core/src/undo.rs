//! Command history with coalescing, so a 300-event drag undoes in one step.

use std::collections::VecDeque;
use std::fmt::Debug;

/// Seconds in one calendar day.
const DAY_SECS: i64 = 86_400;
/// Evening rollover hour (06:00 local time): edits at 23:30 and 01:15 share one evening.
const EVENING_ROLLOVER_SECS: i64 = 6 * 3600;

/// Computes the evening bucket key for a local Unix timestamp (seconds).
/// Rolls over at 06:00 local time so late-night companion actions belong to the same evening.
#[must_use]
pub fn evening_key(local_unix_secs: i64) -> i64 {
    (local_unix_secs - EVENING_ROLLOVER_SECS).div_euclid(DAY_SECS)
}

/// Formats a local Unix timestamp (seconds) as `"HH:MM"` (24-hour clock).
#[must_use]
pub fn format_local_hm(local_unix_secs: i64) -> String {
    let mins = local_unix_secs.rem_euclid(DAY_SECS) / 60;
    format!("{:02}:{:02}", mins / 60, mins % 60)
}

/// Attribution and evening marker attached to an undo step created by the companion or an assistant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepMark {
    /// Monotonic mark identifier within [`History`].
    pub id: u64,
    /// Evening bucket key from [`evening_key`].
    pub evening: i64,
    /// Local time `"HH:MM"` when the step ran (e.g. `"21:14"`).
    pub time_hm: String,
    /// Plain-English attribution (e.g. `"asked from a phone"`).
    pub asked_by: String,
    /// True once already reverted by *Undo what it did tonight*.
    pub undone: bool,
}

/// Plain-English view of one marked step for an evening undo list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarkedStep {
    /// Mark identifier.
    pub id: u64,
    /// Description of the edit.
    pub label: String,
    /// Evening bucket key.
    pub evening: i64,
    /// Local time `"HH:MM"`.
    pub time_hm: String,
    /// Who asked phrase.
    pub asked_by: String,
    /// Whether this step has already been undone.
    pub undone: bool,
}

impl MarkedStep {
    /// Renders this step in words: `"<label>, <HH:MM>, <asked_by>"`.
    #[must_use]
    pub fn in_words(&self) -> String {
        format!("{}, {}, {}", self.label, self.time_hm, self.asked_by)
    }
}

/// A reversible edit applied to a model `M`.
pub trait Command<M>: Debug {
    /// Applies the edit.
    fn apply(&self, model: &mut M);
    /// Reverts the edit.
    fn revert(&self, model: &mut M);
    /// Identifier used to merge consecutive edits of the same thing. `None` never merges.
    fn coalesce_key(&self) -> Option<String> {
        None
    }
    /// Merges a later edit with the same key into this one, keeping this edit's "before" state
    /// and the later edit's "after" state. Returns `false` to refuse.
    fn merge(&mut self, _later: &dyn Command<M>) -> bool {
        false
    }
    /// Exposes the concrete type for `merge` implementations.
    fn as_any(&self) -> &dyn std::any::Any;
}

#[derive(Debug)]
struct Entry<M> {
    cmd: Box<dyn Command<M>>,
    label: Option<String>,
    mark: Option<StepMark>,
    tag: Option<u64>,
}

/// Where a step tagged with [`History::tag_top`] is now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tagged {
    /// On the undo stack: its change is in the model.
    Done,
    /// On the redo stack: undone, and can be redone.
    Undone,
    /// No longer in the history: it fell off the oldest end (`done`, its change stays) or was
    /// undone and then dropped by a newer edit (not `done`, it never comes back).
    Forgotten {
        /// True when its change stays in the model.
        done: bool,
    },
    /// Never tagged here, or forgotten too long ago to tell.
    Unknown,
}

/// How many forgotten tags [`History`] still answers for.
const FORGOTTEN_KEPT: usize = 32;

/// Undo/redo stack.
#[derive(Debug)]
pub struct History<M> {
    undo: VecDeque<Entry<M>>,
    redo: Vec<Entry<M>>,
    limit: usize,
    /// When false, the next push never merges even if keys match (e.g. after a mouse-up).
    coalescing_open: bool,
    next_mark_id: u64,
    next_tag: u64,
    /// Tagged steps no longer in the history, newest last, and whether their change stays.
    forgotten: VecDeque<(u64, bool)>,
    /// Steps ever recorded: see [`History::recorded`].
    recorded: u64,
}

impl<M> Default for History<M> {
    fn default() -> Self {
        Self::new(500)
    }
}

impl<M> History<M> {
    /// Creates a history keeping at most `limit` undo steps.
    pub fn new(limit: usize) -> Self {
        Self {
            undo: VecDeque::new(),
            redo: Vec::new(),
            limit: limit.max(1),
            coalescing_open: false,
            next_mark_id: 1,
            next_tag: 1,
            forgotten: VecDeque::new(),
            recorded: 0,
        }
    }

    /// Applies `cmd` to `model` and records it.
    pub fn push(&mut self, model: &mut M, cmd: Box<dyn Command<M>>) {
        self.push_inner(model, cmd, None);
    }

    /// Applies `cmd` to `model` and records it with a human-readable step name.
    ///
    /// If coalesced into an open step, that step keeps its first name.
    pub fn push_named(
        &mut self,
        model: &mut M,
        label: impl Into<String>,
        cmd: Box<dyn Command<M>>,
    ) {
        self.push_inner(model, cmd, Some(label.into()));
    }

    /// Records a command whose effect has already been applied to the model, avoiding a
    /// duplicate `apply` call (e.g. after staging a structural `Snapshot`).
    pub fn push_applied(&mut self, label: Option<String>, cmd: Box<dyn Command<M>>) {
        self.record(cmd, label);
    }

    fn push_inner(&mut self, model: &mut M, cmd: Box<dyn Command<M>>, label: Option<String>) {
        cmd.apply(model);
        self.record(cmd, label);
    }

    fn record(&mut self, cmd: Box<dyn Command<M>>, label: Option<String>) {
        for entry in std::mem::take(&mut self.redo) {
            self.forget(entry.tag, false);
        }
        if self.coalescing_open {
            if let (Some(last), Some(key)) = (self.undo.back_mut(), cmd.coalesce_key()) {
                if last.cmd.coalesce_key().as_deref() == Some(key.as_str())
                    && last.cmd.merge(cmd.as_ref())
                {
                    if last.label.is_none() {
                        last.label = label;
                    }
                    return;
                }
            }
        }
        self.undo.push_back(Entry {
            cmd,
            label,
            mark: None,
            tag: None,
        });
        self.recorded = self.recorded.wrapping_add(1);
        self.coalescing_open = true;
        if self.undo.len() > self.limit {
            if let Some(oldest) = self.undo.pop_front() {
                self.forget(oldest.tag, true);
            }
        }
    }

    fn forget(&mut self, tag: Option<u64>, done: bool) {
        if let Some(tag) = tag {
            self.forgotten.push_back((tag, done));
            if self.forgotten.len() > FORGOTTEN_KEPT {
                self.forgotten.pop_front();
            }
        }
    }

    /// Tags the most recent undo step so that [`Self::tagged`] can tell later whether it is
    /// done, undone or gone, whatever was undone, redone or edited since. `None` when there is
    /// nothing to undo. Tagging a tagged step returns its tag.
    pub fn tag_top(&mut self) -> Option<u64> {
        let last = self.undo.back_mut()?;
        if let Some(tag) = last.tag {
            return Some(tag);
        }
        let tag = self.next_tag;
        self.next_tag = self.next_tag.saturating_add(1);
        last.tag = Some(tag);
        Some(tag)
    }

    /// Where the step tagged `tag` (from [`Self::tag_top`]) is now.
    #[must_use]
    pub fn tagged(&self, tag: u64) -> Tagged {
        if self.undo.iter().any(|e| e.tag == Some(tag)) {
            Tagged::Done
        } else if self.redo.iter().any(|e| e.tag == Some(tag)) {
            Tagged::Undone
        } else if let Some(&(_, done)) = self.forgotten.iter().rev().find(|(t, _)| *t == tag) {
            Tagged::Forgotten { done }
        } else {
            Tagged::Unknown
        }
    }

    /// How many new steps were ever recorded (a change merged into the open step is not one).
    /// Two moments with the same count saw no new edit between them, even when the limit kept
    /// [`Self::undo_len`] the same.
    #[must_use]
    pub fn recorded(&self) -> u64 {
        self.recorded
    }

    /// Folds the newest `n` steps into one: drops them without reverting (the model already
    /// shows what they did) and records `cmd`, already applied, in their place as one step
    /// named `label`. With `n` 0 it only records `cmd`.
    pub fn squash_top(&mut self, n: usize, label: Option<String>, cmd: Box<dyn Command<M>>) {
        self.drop_top(n);
        self.coalescing_open = false;
        self.record(cmd, label);
        self.coalescing_open = false;
    }

    /// Like [`Self::squash_top`], but `cmd` is merged into the step then on top when that step
    /// has the same [`Command::coalesce_key`] and accepts it, whatever ended the coalescing run
    /// since (nothing is merged while there is something to redo). Returns true when merged;
    /// otherwise `cmd` is recorded as its own step named `label`.
    pub fn fold_top(&mut self, n: usize, label: Option<String>, cmd: Box<dyn Command<M>>) -> bool {
        self.drop_top(n);
        self.coalescing_open = false;
        if self.redo.is_empty() {
            if let (Some(last), Some(key)) = (self.undo.back_mut(), cmd.coalesce_key()) {
                if last.cmd.coalesce_key().as_deref() == Some(key.as_str())
                    && last.cmd.merge(cmd.as_ref())
                {
                    return true;
                }
            }
        }
        self.record(cmd, label);
        self.coalescing_open = false;
        false
    }

    fn drop_top(&mut self, n: usize) {
        for _ in 0..n.min(self.undo.len()) {
            // A folded step's change stays in the model, so a tag on it reads as done.
            if let Some(entry) = self.undo.pop_back() {
                self.forget(entry.tag, true);
            }
        }
    }

    /// Drops the newest step without reverting it, for a change the model was already put back
    /// from some other way. Returns `false` when there is nothing to drop.
    pub fn forget_top(&mut self) -> bool {
        self.coalescing_open = false;
        // The caller put the model back itself, so a tag on the step reads as not done.
        let Some(entry) = self.undo.pop_back() else {
            return false;
        };
        self.forget(entry.tag, false);
        true
    }

    /// Attaches or replaces the human-readable name of the most recent undo step.
    pub fn name_top(&mut self, label: impl Into<String>) {
        if let Some(last) = self.undo.back_mut() {
            last.label = Some(label.into());
        }
    }

    /// Marks the most recent undo step with the evening it belongs to, local time, and who asked.
    /// Returns the assigned mark id, or `None` if the undo stack is empty.
    pub fn mark_top(
        &mut self,
        evening: i64,
        time_hm: impl Into<String>,
        asked_by: impl Into<String>,
    ) -> Option<u64> {
        let last = self.undo.back_mut()?;
        let id = if let Some(existing) = &last.mark {
            existing.id
        } else {
            let id = self.next_mark_id;
            self.next_mark_id = self.next_mark_id.saturating_add(1);
            id
        };
        last.mark = Some(StepMark {
            id,
            evening,
            time_hm: time_hm.into(),
            asked_by: asked_by.into(),
            undone: false,
        });
        Some(id)
    }

    /// Marked undo steps belonging to `evening`, newest first.
    #[must_use]
    pub fn marked_steps_for_evening(&self, evening: i64) -> Vec<MarkedStep> {
        self.undo
            .iter()
            .rev()
            .filter_map(|e| {
                let m = e.mark.as_ref()?;
                if m.evening != evening {
                    return None;
                }
                Some(MarkedStep {
                    id: m.id,
                    label: e
                        .label
                        .clone()
                        .unwrap_or_else(|| "Companion change".to_string()),
                    evening: m.evening,
                    time_hm: m.time_hm.clone(),
                    asked_by: m.asked_by.clone(),
                    undone: m.undone,
                })
            })
            .collect()
    }

    /// Updates the `undone` flag on the marked step with `id`. Returns `true` if found.
    pub fn set_mark_undone(&mut self, id: u64, undone: bool) -> bool {
        for entry in &mut self.undo {
            if let Some(m) = &mut entry.mark {
                if m.id == id {
                    m.undone = undone;
                    return true;
                }
            }
        }
        false
    }

    /// Exposes the command at `index` (`0` is oldest) for non-destructive opposite-change inspection.
    #[must_use]
    pub fn command_at(&self, index: usize) -> Option<&dyn Command<M>> {
        self.undo.get(index).map(|e| e.cmd.as_ref())
    }

    /// Exposes the redo step at `index` (`0` is the one redone last) for inspection, as
    /// [`Self::command_at`] does for undo steps.
    #[must_use]
    pub fn redo_command_at(&self, index: usize) -> Option<&dyn Command<M>> {
        self.redo.get(index).map(|e| e.cmd.as_ref())
    }

    /// Name of the next step that [`Self::undo`] would revert, if it has one.
    #[must_use]
    pub fn undo_label(&self) -> Option<&str> {
        self.undo.back().and_then(|e| e.label.as_deref())
    }

    /// Name of the next step that [`Self::redo`] would re-apply, if it has one.
    #[must_use]
    pub fn redo_label(&self) -> Option<&str> {
        self.redo.last().and_then(|e| e.label.as_deref())
    }

    /// Ends the current coalescing run; the next edit starts a fresh undo step.
    pub fn commit(&mut self) {
        self.coalescing_open = false;
    }

    /// Reverts the most recent step. Returns `false` when there is nothing to undo.
    pub fn undo(&mut self, model: &mut M) -> bool {
        self.coalescing_open = false;
        let Some(entry) = self.undo.pop_back() else {
            return false;
        };
        entry.cmd.revert(model);
        self.redo.push(entry);
        true
    }

    /// Re-applies the most recently undone step.
    pub fn redo(&mut self, model: &mut M) -> bool {
        self.coalescing_open = false;
        let Some(entry) = self.redo.pop() else {
            return false;
        };
        entry.cmd.apply(model);
        self.undo.push_back(entry);
        true
    }

    /// Reverts steps until [`Self::undo_len`] is at most `target_len`. Returns the number of
    /// reverted steps (`0` when `target_len >= self.undo_len()`).
    pub fn undo_to(&mut self, model: &mut M, target_len: usize) -> usize {
        let mut undone = 0;
        while self.undo.len() > target_len {
            if !self.undo(model) {
                break;
            }
            undone += 1;
        }
        undone
    }

    /// Number of undoable steps.
    pub fn undo_len(&self) -> usize {
        self.undo.len()
    }

    /// Number of redoable steps.
    pub fn redo_len(&self) -> usize {
        self.redo.len()
    }

    /// True when there is something to undo.
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    /// True when there is something to redo.
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Drops all history.
    pub fn clear(&mut self) {
        for entry in std::mem::take(&mut self.undo) {
            self.forget(entry.tag, true);
        }
        for entry in std::mem::take(&mut self.redo) {
            self.forget(entry.tag, false);
        }
        self.coalescing_open = false;
    }
}

/// A generic "set a value" command built from closures over a path key.
///
/// Most editor edits are of this form: remember the old value, write the new one.
#[derive(Debug, Clone)]
pub struct SetValue<T: Clone + Debug + Send + 'static> {
    /// Coalescing key (e.g. the parameter address).
    pub key: String,
    /// Value before the edit.
    pub before: T,
    /// Value after the edit.
    pub after: T,
}

/// Models that expose values by string key, so [`SetValue`] can be generic.
pub trait KeyedValues<T> {
    /// Writes the value for `key`.
    fn set_keyed(&mut self, key: &str, value: &T);
}

impl<M, T> Command<M> for SetValue<T>
where
    M: KeyedValues<T>,
    T: Clone + Debug + Send + 'static,
{
    fn apply(&self, model: &mut M) {
        model.set_keyed(&self.key, &self.after);
    }
    fn revert(&self, model: &mut M) {
        model.set_keyed(&self.key, &self.before);
    }
    fn coalesce_key(&self) -> Option<String> {
        Some(self.key.clone())
    }
    fn merge(&mut self, later: &dyn Command<M>) -> bool {
        match later.as_any().downcast_ref::<Self>() {
            Some(l) if l.key == self.key => {
                self.after = l.after.clone();
                true
            }
            _ => false,
        }
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

#[cfg(test)]
#[allow(clippy::float_cmp, clippy::unwrap_used)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[derive(Default, Debug)]
    struct Model(HashMap<String, f64>);

    impl KeyedValues<f64> for Model {
        fn set_keyed(&mut self, key: &str, value: &f64) {
            self.0.insert(key.to_string(), *value);
        }
    }

    fn set(key: &str, before: f64, after: f64) -> Box<dyn Command<Model>> {
        Box::new(SetValue {
            key: key.into(),
            before,
            after,
        })
    }

    #[test]
    fn a_tagged_step_is_told_done_undone_or_forgotten_whatever_happens_around_it() {
        let mut m = Model::default();
        let mut h = History::new(3);
        assert_eq!(h.tag_top(), None, "nothing to tag");
        h.push(&mut m, set("x", 0.0, 1.0));
        h.commit();
        h.push(&mut m, set("y", 0.0, 1.0));
        h.commit();
        let tag = h.tag_top().unwrap();
        assert_eq!(h.tag_top(), Some(tag), "tagged once");
        assert_eq!(h.tagged(tag), Tagged::Done);
        assert_eq!(h.tagged(tag + 99), Tagged::Unknown);
        // Undo, then undo an older step: still undone, wherever it is in the stack.
        assert!(h.undo(&mut m));
        assert_eq!(h.tagged(tag), Tagged::Undone);
        assert!(h.undo(&mut m));
        assert_eq!(h.tagged(tag), Tagged::Undone);
        assert!(h.redo(&mut m));
        assert_eq!(
            h.tagged(tag),
            Tagged::Undone,
            "only the older step came back"
        );
        assert!(h.redo(&mut m));
        assert_eq!(h.tagged(tag), Tagged::Done);
        // A newer edit after an undo drops it for good.
        assert!(h.undo(&mut m));
        h.push(&mut m, set("z", 0.0, 1.0));
        assert_eq!(h.tagged(tag), Tagged::Forgotten { done: false });
        // One that falls off the oldest end stays done.
        h.commit();
        let kept = h.tag_top().unwrap();
        for k in 0..3 {
            h.commit();
            h.push(&mut m, set(&format!("w{k}"), 0.0, 1.0));
        }
        assert_eq!(h.tagged(kept), Tagged::Forgotten { done: true });
        // Clearing forgets both kinds.
        h.commit();
        let top = h.tag_top().unwrap();
        assert!(h.undo(&mut m));
        h.commit();
        let below = h.tag_top().unwrap();
        h.clear();
        assert_eq!(h.tagged(top), Tagged::Forgotten { done: false });
        assert_eq!(h.tagged(below), Tagged::Forgotten { done: true });
        // Only the newest forgotten tags are answered for.
        for _ in 0..40 {
            h.push(&mut m, set("v", 0.0, 1.0));
            h.commit();
            h.tag_top();
            h.clear();
        }
        assert_eq!(h.tagged(top), Tagged::Unknown);
    }

    #[test]
    fn steps_fold_into_one_and_can_be_forgotten() {
        let mut m = Model::default();
        let mut h = History::default();
        h.push(&mut m, set("a", 0.0, 1.0));
        h.commit();
        let before = h.recorded();
        h.push(&mut m, set("x", 0.0, 1.0));
        h.commit();
        h.push(&mut m, set("y", 0.0, 2.0));
        assert_eq!(h.recorded() - before, 2);
        h.squash_top(2, Some("Both".into()), set("x", 0.0, 1.0));
        assert_eq!(h.undo_len(), 2);
        assert_eq!(h.undo_label(), Some("Both"));
        assert_eq!(m.0["y"], 2.0, "folding does not revert");
        assert!(h.forget_top());
        assert_eq!((h.undo_len(), h.redo_len()), (1, 0));
        assert_eq!(m.0["x"], 1.0, "forgetting does not revert");
        assert!(h.forget_top() && !h.forget_top());
        // A merged change is not a new step.
        h.push(&mut m, set("z", 0.0, 1.0));
        let n = h.recorded();
        h.push(&mut m, set("z", 1.0, 2.0));
        assert_eq!(h.recorded(), n);
        // At the limit the length stays the same, the count does not.
        let mut small = History::new(1);
        small.push(&mut m, set("p", 0.0, 1.0));
        small.commit();
        let n = small.recorded();
        small.push(&mut m, set("q", 0.0, 1.0));
        assert_eq!((small.undo_len(), small.recorded()), (1, n + 1));
    }

    #[test]
    fn a_step_folds_into_the_one_on_top_with_the_same_key_and_nothing_to_redo() {
        let mut m = Model::default();
        let mut h = History::default();
        h.push_named(&mut m, "Rule", set("x", 0.0, 1.0));
        h.commit();
        // The firing's own step is dropped and its change merged into the step below.
        h.push(&mut m, set("y", 0.0, 1.0));
        m.0.insert("x".into(), 2.0);
        assert!(h.fold_top(1, Some("Again".into()), set("x", 1.0, 2.0)));
        assert_eq!(h.undo_len(), 1);
        assert_eq!(h.undo_label(), Some("Rule"), "the first name stays");
        assert!(h.undo(&mut m));
        assert_eq!(m.0["x"], 0.0, "one undo takes both away");
        assert!(h.redo(&mut m));
        assert_eq!(m.0["x"], 2.0);
        // Another key, or a command with none, is a step of its own.
        assert!(!h.fold_top(0, Some("Other".into()), set("z", 0.0, 1.0)));
        assert!(!h.fold_top(0, None, Box::new(Toggle)));
        assert_eq!(h.undo_len(), 3);
        // Nothing folds while there is something to redo, and the redo is dropped.
        h.push(&mut m, set("w", 0.0, 1.0));
        h.commit();
        h.push(&mut m, set("w", 1.0, 2.0));
        assert!(h.undo(&mut m));
        assert!(!h.fold_top(0, None, set("w", 1.0, 3.0)));
        assert_eq!((h.undo_len(), h.redo_len()), (5, 0));
        // On an empty history it is recorded.
        let mut empty = History::default();
        assert!(!empty.fold_top(3, None, set("v", 0.0, 1.0)));
        assert_eq!(empty.undo_len(), 1);
    }

    #[test]
    fn apply_undo_redo() {
        let mut m = Model::default();
        let mut h = History::default();
        assert!(!h.can_undo() && !h.can_redo());
        h.push(&mut m, set("x", 0.0, 1.0));
        h.commit();
        h.push(&mut m, set("x", 1.0, 2.0));
        assert_eq!(m.0["x"], 2.0);
        assert_eq!(h.undo_len(), 2);
        assert!(h.undo(&mut m));
        assert_eq!(m.0["x"], 1.0);
        assert!(h.can_redo());
        assert!(h.redo(&mut m));
        assert_eq!(m.0["x"], 2.0);
        assert!(h.undo(&mut m));
        assert!(h.undo(&mut m));
        assert_eq!(m.0["x"], 0.0);
        assert!(!h.undo(&mut m));
        assert_eq!(h.redo_len(), 2);
        h.clear();
        assert!(!h.redo(&mut m));
    }

    #[test]
    fn drag_coalesces_into_one_step() {
        let mut m = Model::default();
        let mut h = History::default();
        for i in 0..300 {
            h.push(&mut m, set("x", f64::from(i), f64::from(i + 1)));
        }
        assert_eq!(h.undo_len(), 1);
        assert_eq!(m.0["x"], 300.0);
        assert!(h.undo(&mut m));
        assert_eq!(
            m.0["x"], 0.0,
            "undo goes back to the value before the drag started"
        );
        assert!(h.redo(&mut m));
        assert_eq!(m.0["x"], 300.0);
    }

    #[test]
    fn commit_and_different_keys_split_steps() {
        let mut m = Model::default();
        let mut h = History::default();
        h.push(&mut m, set("x", 0.0, 1.0));
        h.push(&mut m, set("y", 0.0, 1.0));
        h.push(&mut m, set("x", 1.0, 2.0));
        assert_eq!(h.undo_len(), 3);
        h.commit();
        h.push(&mut m, set("x", 2.0, 3.0));
        assert_eq!(h.undo_len(), 4);
        h.push(&mut m, set("x", 3.0, 4.0));
        assert_eq!(h.undo_len(), 4, "merges again after the commit boundary");
    }

    #[test]
    fn push_after_undo_discards_redo() {
        let mut m = Model::default();
        let mut h = History::default();
        h.push(&mut m, set("x", 0.0, 1.0));
        h.undo(&mut m);
        h.push(&mut m, set("x", 0.0, 5.0));
        assert!(!h.can_redo());
        assert_eq!(m.0["x"], 5.0);
    }

    #[test]
    fn limit_drops_oldest() {
        let mut m = Model::default();
        let mut h = History::new(2);
        for i in 0..5 {
            h.push(&mut m, set(&format!("k{i}"), 0.0, 1.0));
        }
        assert_eq!(h.undo_len(), 2);
        assert_eq!(History::<Model>::new(0).limit, 1);
    }

    #[derive(Debug)]
    struct Toggle;
    impl Command<Model> for Toggle {
        fn apply(&self, m: &mut Model) {
            *m.0.entry("t".into()).or_default() += 1.0;
        }
        fn revert(&self, m: &mut Model) {
            *m.0.entry("t".into()).or_default() -= 1.0;
        }
        fn as_any(&self) -> &dyn std::any::Any {
            self
        }
    }

    #[test]
    fn default_trait_methods_never_merge() {
        let mut m = Model::default();
        let mut h = History::default();
        h.push(&mut m, Box::new(Toggle));
        h.push(&mut m, Box::new(Toggle));
        assert_eq!(h.undo_len(), 2);
        assert_eq!(m.0["t"], 2.0);
        // A SetValue refuses to merge with a foreign command of the same key.
        let mut sv = SetValue {
            key: "t".into(),
            before: 0.0,
            after: 1.0,
        };
        assert!(!Command::<Model>::merge(&mut sv, &Toggle));
        let other = SetValue {
            key: "u".into(),
            before: 0.0,
            after: 1.0,
        };
        assert!(!Command::<Model>::merge(&mut sv, &other));
    }

    #[test]
    fn named_steps_follow_undo_redo_and_keep_first_coalesced_name() {
        let mut m = Model::default();
        let mut h = History::default();
        assert_eq!(h.undo_label(), None);
        assert_eq!(h.redo_label(), None);

        h.push_named(&mut m, "Move corner", set("x", 0.0, 1.0));
        h.push_named(&mut m, "Later drag name", set("x", 1.0, 2.0));
        assert_eq!(h.undo_len(), 1);
        assert_eq!(h.undo_label(), Some("Move corner"));

        h.commit();
        h.push(&mut m, set("y", 0.0, 5.0));
        assert_eq!(h.undo_label(), None);
        h.name_top("Change opacity");
        assert_eq!(h.undo_label(), Some("Change opacity"));

        assert!(h.undo(&mut m));
        assert_eq!(h.undo_label(), Some("Move corner"));
        assert_eq!(h.redo_label(), Some("Change opacity"));

        assert!(h.redo(&mut m));
        assert_eq!(h.undo_label(), Some("Change opacity"));
        assert_eq!(h.redo_label(), None);
    }

    #[test]
    fn undo_to_reverts_back_to_checkpoint_and_ignores_higher_target() {
        let mut m = Model::default();
        let mut h = History::default();
        h.push(&mut m, set("x", 0.0, 1.0));
        h.commit();
        let checkpoint = h.undo_len();
        assert_eq!(checkpoint, 1);

        h.push(&mut m, set("x", 1.0, 2.0));
        h.commit();
        h.push(&mut m, set("y", 0.0, 9.0));
        assert_eq!(h.undo_len(), 3);

        assert_eq!(h.undo_to(&mut m, 5), 0);
        assert_eq!(h.undo_to(&mut m, checkpoint), 2);
        assert_eq!(h.undo_len(), 1);
        assert_eq!(m.0["x"], 1.0);
        assert_eq!(m.0["y"], 0.0);
        assert_eq!(h.redo_len(), 2);
    }

    #[test]
    fn push_applied_records_without_reapplying_and_supports_undo_redo() {
        let mut m = Model::default();
        m.0.insert("t".into(), 1.0);
        let mut h = History::default();
        h.push_applied(Some("Already toggled".into()), Box::new(Toggle));
        assert_eq!(m.0["t"], 1.0, "must not apply a second time");
        assert_eq!(h.undo_label(), Some("Already toggled"));
        assert!(h.undo(&mut m));
        assert_eq!(m.0["t"], 0.0);
        assert!(h.redo(&mut m));
        assert_eq!(m.0["t"], 1.0);
    }

    #[test]
    fn evening_marks_group_late_night_steps_and_format_in_words() {
        // 2026-12-18 21:14:00 (evening E) vs 2026-12-19 01:30:00 (same evening E) vs 06:05:00 (next day).
        let t_2114 = 1_797_628_440_i64; // 21:14:00 UTC-equivalent local
        let t_0130 = t_2114 + 4 * 3600 + 16 * 60;
        let t_0605 = t_2114 + 8 * 3600 + 51 * 60;
        assert_eq!(format_local_hm(t_2114), "21:14");
        assert_eq!(format_local_hm(t_0130), "01:30");
        assert_eq!(evening_key(t_2114), evening_key(t_0130));
        assert_ne!(evening_key(t_2114), evening_key(t_0605));

        let mut m = Model::default();
        let mut h = History::default();
        h.push_named(&mut m, "Put the globe on the shelf", set("globe", 0.0, 1.0));
        let id1 = h
            .mark_top(
                evening_key(t_2114),
                format_local_hm(t_2114),
                "asked from a phone",
            )
            .unwrap();
        h.commit();
        h.push_named(&mut m, "Owner edit", set("owner", 0.0, 2.0));
        h.commit();
        h.push_named(&mut m, "Dim the wall", set("dim", 1.0, 0.4));
        let id2 = h
            .mark_top(
                evening_key(t_0130),
                format_local_hm(t_0130),
                "asked by voice",
            )
            .unwrap();
        h.commit();
        h.push_named(&mut m, "Morning lamp", set("lamp", 0.0, 1.0));
        h.mark_top(
            evening_key(t_0605),
            format_local_hm(t_0605),
            "asked in lumap",
        );

        let tonight = h.marked_steps_for_evening(evening_key(t_2114));
        assert_eq!(tonight.len(), 2);
        assert_eq!(tonight[0].id, id2);
        assert_eq!(tonight[1].id, id1);
        assert_eq!(
            tonight[1].in_words(),
            "Put the globe on the shelf, 21:14, asked from a phone"
        );
        assert!(h.set_mark_undone(id1, true));
        assert!(h.marked_steps_for_evening(evening_key(t_2114))[1].undone);
    }
}
