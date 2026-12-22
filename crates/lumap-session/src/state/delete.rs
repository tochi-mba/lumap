//! Deleting: each way in names what it takes, takes only that, as one undo step, and says what
//! went and how it comes back.

use super::{Editor, Selection};
use lumap_core::project::IdKind;

/// Why a point of a three-point cut-out stays.
pub(super) const THREE_POINTS: &str =
    "A cut-out needs three points. To remove the whole cut-out, select it and press Delete.";

/// Why a projector stays while a show runs.
const NOT_IN_SHOW: &str = "Not during a show. Leave show mode first.";

impl Editor {
    /// Only whole surfaces are selected together. A projector, content or a cut-out is selected
    /// alone, so surfaces picked before it are let go: nothing stays selected unseen.
    pub fn tidy_selection(&mut self) {
        if !matches!(&self.selection, Selection::Surface { mask: None, .. }) {
            self.extra_selected.clear();
        }
    }

    /// Deletes what is selected: a projector with its surfaces, content nothing shows, a cut-out,
    /// or a surface and the ones selected with it. False when nothing went.
    pub fn delete_selection(&mut self) -> bool {
        match self.selection.clone() {
            Selection::None => false,
            Selection::Source(id) => self.delete_source(&id),
            Selection::Output(id) => self.delete_projector(&id),
            Selection::Surface { id, mask: Some(i) } => self.delete_cut_out(&id, i),
            Selection::Surface { mask: None, .. } => {
                let ids = self.selected_surfaces();
                self.delete_surfaces(&ids)
            }
        }
    }

    /// Deletes the surfaces `ids` and nothing else, as one undo step. Locked ones stay.
    pub fn delete_surfaces(&mut self, ids: &[String]) -> bool {
        let (locked, ids): (Vec<String>, Vec<String>) = ids
            .iter()
            .filter(|id| self.project.surface(id).is_some())
            .cloned()
            .partition(|id| self.is_locked(id));
        let Some(first) = ids.first() else {
            self.refuse_locked_among(&locked);
            return false;
        };
        let (label, said) = match ids.len() {
            1 => (
                format!("Delete surface {first}"),
                format!("Deleted {first}. Ctrl+Z brings it back."),
            ),
            n => (
                format!("Delete {n} surfaces"),
                format!(
                    "Deleted {first} and {} more. Ctrl+Z brings them back.",
                    n - 1
                ),
            ),
        };
        let gone = self.edit_named(label, |p| {
            for id in &ids {
                p.forget_id(IdKind::Surface, id);
            }
        });
        if gone {
            self.status = said;
            if !locked.is_empty() {
                self.status += " Locked, so kept: ";
                self.status += &locked.join(", ");
                self.status.push('.');
            }
        }
        gone
    }

    /// Deletes shape `index` of a surface's cut-outs as one undo step, and leaves the surface
    /// selected if that shape was.
    pub fn delete_cut_out(&mut self, id: &str, index: usize) -> bool {
        if self.show_mode || self.refuse_locked(id) {
            return false;
        }
        let there = self.project.surface(id).map_or(0, |s| s.masks.len());
        if let Selection::Surface { id: on, mask } = &mut self.selection {
            // The shapes after it move up by one: the selected one stays the selected one.
            if on == id {
                *mask = match *mask {
                    Some(m) if m == index => None,
                    Some(m) if m > index && index < there => Some(m - 1),
                    other => other,
                };
            }
        }
        if index >= there {
            return false;
        }
        let gone = self.edit_named(format!("Delete a cut-out of {id}"), |p| {
            if let Some(s) = p.surface_mut(id) {
                s.masks.remove(index);
            }
        });
        if gone {
            self.status = format!("Deleted a cut-out of {id}. Ctrl+Z brings it back.");
        }
        gone
    }

    /// Takes content nothing shows out of the show, as one undo step.
    pub fn delete_source(&mut self, id: &str) -> bool {
        if self.show_mode || self.project.source(id).is_none() {
            return false;
        }
        if self.project.source_in_use(id) {
            self.problem(format!("{id} is still used by a surface or a room view"));
            return false;
        }
        let gone = self.edit_named(format!("Delete source {id}"), |p| {
            p.forget_id(IdKind::Source, id);
        });
        if gone {
            self.status = format!("Deleted {id}. Ctrl+Z brings it back.");
        }
        gone
    }

    /// Asks the person before projector `id` is deleted: its window closes and its surfaces go
    /// with it. Refused, with the reason, while a show runs.
    pub fn ask_to_delete_projector(&mut self, id: &str) {
        if self.show_mode {
            self.status = NOT_IN_SHOW.into();
        } else if self.project.output(id).is_some() {
            self.ask_delete_projector = Some(id.to_string());
        }
    }

    /// Deletes a projector with its surfaces and the room sources drawn only for it, as one undo
    /// step, and closes its window. The app asks first ([`Editor::ask_to_delete_projector`]).
    pub fn delete_projector(&mut self, id: &str) -> bool {
        if self.show_mode {
            self.status = NOT_IN_SHOW.into();
            return false;
        }
        if self.project.output(id).is_none() {
            return false;
        }
        let said = match self.project.surfaces_for_output(id).len() {
            0 => format!("Deleted {id}. Ctrl+Z brings it back."),
            1 => format!("Deleted {id} and its surface. Ctrl+Z brings them back."),
            n => format!("Deleted {id} and its {n} surfaces. Ctrl+Z brings them back."),
        };
        let gone = self.edit_named(format!("Delete projector {id}"), |p| {
            p.forget_id(IdKind::Output, id);
        });
        if gone {
            self.status = said;
        }
        gone
    }

    /// A projector that is gone takes its window with it.
    pub(super) fn close_windows_of_gone(&mut self) {
        let project = &self.project;
        let (open, gone): (Vec<String>, Vec<String>) = std::mem::take(&mut self.open_outputs)
            .into_iter()
            .partition(|id| project.output(id).is_some());
        self.open_outputs = open;
        // A name used again since is another projector: its window is its own affair.
        self.closed_with.retain(|id| project.output(id).is_none());
        self.closed_with.extend(gone);
    }

    /// After Undo or Redo: a projector that is back has its window open again if it was open
    /// when the projector went, on the display its placement names.
    pub(super) fn reopen_windows_of_returned(&mut self) {
        let project = &self.project;
        let (back, still_gone): (Vec<String>, Vec<String>) = std::mem::take(&mut self.closed_with)
            .into_iter()
            .partition(|id| project.output(id).is_some());
        self.closed_with = still_gone;
        for id in back {
            if !self.open_outputs.contains(&id) {
                self.open_outputs.push(id);
            }
        }
    }
}

#[cfg(test)]
#[path = "delete_tests.rs"]
#[allow(clippy::unwrap_used)]
mod tests;
