//! Two steps of Undo that hold more than one value: the whole show, and one source's kind.

use lumap_core::project::{Project, SourceKind};
use lumap_core::undo::Command;
use std::sync::Arc;

/// Snapshot command for structural edits (add/remove things): stores whole projects.
#[derive(Debug, Clone)]
pub struct Snapshot {
    pub(super) before: Arc<Project>,
    pub(super) after: Arc<Project>,
}

/// Replaces one source's kind in place; coalesces slider/colour drags until `Editor::commit`.
#[derive(Debug, Clone)]
pub(super) struct SetSourceKind {
    pub(super) id: String,
    pub(super) before: SourceKind,
    pub(super) after: SourceKind,
}

impl Command<Project> for SetSourceKind {
    fn apply(&self, p: &mut Project) {
        if let Some(s) = p.sources.iter_mut().find(|s| s.id == self.id) {
            s.kind.clone_from(&self.after);
        }
    }
    fn revert(&self, p: &mut Project) {
        if let Some(s) = p.sources.iter_mut().find(|s| s.id == self.id) {
            s.kind.clone_from(&self.before);
        }
    }
    fn coalesce_key(&self) -> Option<String> {
        Some(format!("source:{}", self.id))
    }
    fn merge(&mut self, later: &dyn Command<Project>) -> bool {
        match later.as_any().downcast_ref::<Self>() {
            Some(l) if l.id == self.id => {
                self.after.clone_from(&l.after);
                true
            }
            _ => false,
        }
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

impl Command<Project> for Snapshot {
    fn apply(&self, p: &mut Project) {
        *p = (*self.after).clone();
    }
    fn revert(&self, p: &mut Project) {
        *p = (*self.before).clone();
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}
