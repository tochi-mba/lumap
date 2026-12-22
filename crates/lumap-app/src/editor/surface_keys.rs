//! The keys that work on surfaces as on anything else: Ctrl+C and Ctrl+V, F2 to rename, and
//! `+` and `-` to zoom the canvas.

use super::canvas::CanvasView;
use super::panels::shell::Workspace;
use super::panels::steps::map::current_projector;
use super::panels::steps::{outliner, rename_row};
use super::panels::DesignTab;
use super::{LumapApp, Selection};
use eframe::egui::text_selection::LabelSelectionState;
use eframe::egui::{Context, Event, Key, Modifiers};
use lumap_core::project::Surface;
use lumap_core::words::count;

/// What the system's clipboard holds after surfaces were copied. While Ctrl+V brings this,
/// nothing was copied since, in lumap or in another program.
pub(super) const COPIED: &str = "lumap surface";

/// Ctrl+V with nothing copied.
pub(super) const NOTHING_COPIED: &str =
    "Nothing to paste yet. Select a surface and press Ctrl+C first.";

/// Ctrl+C with no surface selected.
pub(super) const NOTHING_TO_COPY: &str = "Nothing copied. Select a surface first.";

/// F2 with no surface selected.
pub(super) const NOTHING_TO_RENAME: &str = "Select a surface first, then press F2 to rename it.";

/// Ctrl+V of surfaces where none are worked on.
const NOT_HERE: &str = "Surfaces are pasted in Rig (1) and Design (2).";

impl LumapApp {
    /// Reads this module's keys. `paste` is Ctrl+V, heard by `file_drop`. No text field has the
    /// keyboard and no window is open over the editor.
    pub(super) fn surface_keys(&mut self, ctx: &Context, paste: bool) {
        if paste {
            let ours = ctx.input(|i| {
                i.events
                    .iter()
                    .any(|e| matches!(e, Event::Paste(text) if text == COPIED))
            });
            if ours && !self.editor.show_mode {
                self.paste_surfaces();
            } else {
                self.paste();
                self.files.by_key = true;
            }
        }
        if self.editor.show_mode || self.editor.builtin_game_active() {
            return;
        }
        let (copy, rename, closer, farther) = ctx.input_mut(|i| {
            let copy = i.events.iter().any(|e| matches!(e, Event::Copy));
            let plus = i.consume_key(Modifiers::NONE, Key::Plus);
            (
                copy,
                i.consume_key(Modifiers::NONE, Key::F2),
                plus || i.consume_key(Modifiers::NONE, Key::Equals),
                i.consume_key(Modifiers::NONE, Key::Minus),
            )
        });
        // Words marked with the mouse are what is copied then.
        let words_marked = ctx
            .with_plugin(|labels: &mut LabelSelectionState| labels.has_selection())
            .unwrap_or(false);
        if copy && !words_marked {
            self.copy_surfaces(ctx);
        }
        if rename {
            self.rename_key(ctx);
        }
        if (closer || farther) && self.canvas.view == CanvasView::Projector {
            self.canvas.zoom_step(closer);
        }
    }

    /// Whether surfaces are what is worked on here.
    fn surfaces_here(&self) -> bool {
        matches!(self.panels.workspace, Workspace::Rig | Workspace::Design)
    }

    fn copy_surfaces(&mut self, ctx: &Context) {
        if !self.surfaces_here() {
            return;
        }
        let mut taken: Vec<Surface> = self
            .editor
            .selected_surfaces()
            .iter()
            .filter_map(|id| self.editor.project.surface(id).cloned())
            .collect();
        if taken.is_empty() {
            self.editor.status = NOTHING_TO_COPY.into();
            return;
        }
        let what = match taken.as_slice() {
            [one] => one.id.clone(),
            many => count(many.len(), "surface"),
        };
        self.canvas.menu.clipboard = Some(taken.remove(0));
        self.canvas.menu.copied_with = taken;
        ctx.copy_text(COPIED.into());
        self.editor.status = format!("Copied {what}. Ctrl+V pastes.");
    }

    /// Pastes the copied surfaces on the projector in view, or says why not.
    pub(super) fn paste_surfaces(&mut self) {
        let menu = &self.canvas.menu;
        let clips: Vec<Surface> = menu
            .clipboard
            .iter()
            .chain(&menu.copied_with)
            .cloned()
            .collect();
        if clips.is_empty() {
            self.editor.problem(NOTHING_COPIED);
            return;
        }
        if !self.surfaces_here() {
            self.editor.problem(NOT_HERE);
            return;
        }
        let Some(output) = current_projector(&self.editor, &self.canvas) else {
            self.editor
                .problem("Add a projector first, then paste the surface.");
            return;
        };
        if self.editor.paste_surfaces(&clips, &output).is_empty() {
            self.editor.problem("The surface could not be pasted here.");
        }
    }

    /// F2: the selected surface's name in the list becomes a field.
    fn rename_key(&mut self, ctx: &Context) {
        let Selection::Surface { id, .. } = self.editor.selection.clone() else {
            self.editor.status = NOTHING_TO_RENAME.into();
            return;
        };
        self.panels.workspace = Workspace::Design;
        self.panels.design_tab = DesignTab::Surfaces;
        self.panels.hide_library_rail = false;
        let listed = current_projector(&self.editor, &self.canvas)
            .is_some_and(|out| outliner::lists(&self.editor, &out, self.panels.show_made, &id));
        if !listed {
            self.editor.status =
                format!("{id} is not in the list. Change its name in the panel at the right.");
            return;
        }
        self.panels.reveal_layer = Some(id.clone());
        rename_row::begin(ctx, &mut self.panels, &id);
    }

    /// Escape while a name is typed: the old name stays. True when there was one.
    pub(super) fn give_up_rename(&mut self) -> bool {
        let Some((id, _)) = self.panels.rename.take() else {
            return false;
        };
        if self.editor.show_mode {
            return false;
        }
        // A name left half typed on something that is no longer selected is only dropped.
        match &self.editor.selection {
            Selection::Surface { id: s, .. } | Selection::Output(s) | Selection::Source(s) => {
                *s == id
            }
            Selection::None => false,
        }
    }
}
