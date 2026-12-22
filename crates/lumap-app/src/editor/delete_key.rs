//! What the Delete key takes away: what the window shows as selected, and nothing else.

use super::canvas::{CanvasView, Tool};
use super::panels::shell::Workspace;
use super::panels::steps::{map::current_projector, outliner};
use super::panels::DesignTab;
use super::{LumapApp, Selection};
use eframe::egui::{Event, InputState, Key, Modifiers};
use lumap_core::words::count;

/// What the status line says where another list is in hand (cues, pieces, rules).
pub(super) const NOT_HERE: &str =
    "Nothing deleted: Delete works on what is selected in Rig (1) and Design (2).";

/// Delete or Backspace went down in this frame. A key held down counts once: the surface that is
/// selected after its cut-out went is not taken by the same press.
pub(super) fn pressed(i: &mut InputState) -> bool {
    let fresh = i.raw.events.iter().any(|e| {
        matches!(
            e,
            Event::Key {
                key: Key::Delete | Key::Backspace,
                pressed: true,
                repeat: false,
                ..
            }
        )
    });
    let delete = i.consume_key(Modifiers::NONE, Key::Delete);
    let backspace = i.consume_key(Modifiers::NONE, Key::Backspace);
    (delete || backspace) && fresh
}

impl LumapApp {
    /// The Delete key: the chosen point of a cut-out, else the cut-out, else the surfaces shown
    /// as selected, or content nothing shows. A projector asks first.
    pub(super) fn delete_key(&mut self) {
        self.editor.tidy_selection();
        if self.editor.selection == Selection::None {
            return;
        }
        if !matches!(self.panels.workspace, Workspace::Rig | Workspace::Design) {
            self.editor.status = NOT_HERE.into();
            return;
        }
        match self.editor.selection.clone() {
            Selection::None => {}
            // The question names it, so nothing goes unseen.
            Selection::Output(id) => self.editor.ask_to_delete_projector(&id),
            Selection::Source(id) => {
                let (left, right) = self.canvas.rails;
                let library = self.panels.workspace == Workspace::Design
                    && self.panels.design_tab == DesignTab::Library;
                if right || (left && library) {
                    self.editor.delete_source(&id);
                }
            }
            Selection::Surface { id, mask: Some(m) } => {
                if !self.shown_as_selected(&id) {
                    return;
                }
                let point = self.canvas.handles.chosen_point(&self.editor.selection);
                if let (Some(point), true) = (point, self.drawn(&id)) {
                    // A point that must stay leaves the cut-out alone too, and says why.
                    if self.editor.delete_mask_vertex(&id, m, point) {
                        self.canvas.handles.active = None;
                    }
                } else {
                    self.editor.delete_cut_out(&id, m);
                }
            }
            Selection::Surface { mask: None, .. } => {
                let selected = self.editor.selected_surfaces();
                let shown: Vec<String> = selected
                    .iter()
                    .filter(|id| self.shown_as_selected(id))
                    .cloned()
                    .collect();
                let unseen = selected.len() - shown.len();
                if self.editor.delete_surfaces(&shown) && unseen > 0 {
                    let stay = count(unseen, "selected surface");
                    self.editor.status =
                        format!("{} Kept {stay} not on screen.", self.editor.status);
                }
            }
        }
    }

    /// Whether the projector's picture on the canvas draws surface `id`.
    fn drawn(&self, id: &str) -> bool {
        self.canvas.view == CanvasView::Projector
            && self.canvas.tool == Tool::Edit
            && self.editor.project.surface(id).is_some_and(|s| {
                s.visible && self.canvas.output.as_deref() == Some(s.output.as_str())
            })
    }

    /// Whether the window shows surface `id` as selected: outlined on the canvas, marked in the
    /// layer list, or, for the one selected last, named by the inspector.
    fn shown_as_selected(&self, id: &str) -> bool {
        let editor = &self.editor;
        let (left, right) = self.canvas.rails;
        let named = matches!(&editor.selection, Selection::Surface { id: s, .. } if s == id)
            && (right || self.canvas.is_room());
        let listed = left
            && self.panels.workspace == Workspace::Design
            && self.panels.design_tab == DesignTab::Surfaces
            && current_projector(editor, &self.canvas)
                .is_some_and(|out| outliner::lists(editor, &out, self.panels.show_made, id));
        named || listed || self.drawn(id)
    }
}
