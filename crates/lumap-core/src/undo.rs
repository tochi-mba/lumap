//! Command history with coalescing, so a 300-event drag undoes in one step.

use std::collections::VecDeque;
use std::fmt::Debug;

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
}

/// Undo/redo stack.
#[derive(Debug)]
pub struct History<M> {
    undo: VecDeque<Entry<M>>,
    redo: Vec<Entry<M>>,
    limit: usize,
    /// When false, the next push never merges even if keys match (e.g. after a mouse-up).
    coalescing_open: bool,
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
        self.redo.clear();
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
        self.undo.push_back(Entry { cmd, label });
        self.coalescing_open = true;
        if self.undo.len() > self.limit {
            self.undo.pop_front();
        }
    }

    /// Attaches or replaces the human-readable name of the most recent undo step.
    pub fn name_top(&mut self, label: impl Into<String>) {
        if let Some(last) = self.undo.back_mut() {
            last.label = Some(label.into());
        }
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
        self.undo.clear();
        self.redo.clear();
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
}
