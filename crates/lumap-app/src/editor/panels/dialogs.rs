//! Modal prompts.

use super::super::{Editor, Pending};
use super::{Actions, PanelState, PendingChoice, SHORTCUTS};
use eframe::egui::{self, RichText};

/// Modal prompts: autosave recovery, unsaved changes and the cheat sheet.
pub fn dialogs(
    ctx: &egui::Context,
    editor: &mut Editor,
    state: &mut PanelState,
    actions: &mut Actions,
) {
    if let Some(auto) = editor.recovery.clone() {
        egui::Window::new("Recover autosave?")
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.label(format!(
                    "An autosave newer than the project exists:\n{}",
                    auto.display()
                ));
                ui.horizontal(|ui| {
                    if ui.button("Recover").clicked() {
                        editor.recover();
                    }
                    if crate::theme::danger_button(ui, "Discard").clicked() {
                        editor.discard_recovery();
                    }
                });
            });
    }
    if let Some(pending) = editor.pending.clone() {
        let (description, save_label, discard_label) = match &pending {
            Pending::Close => (
                "Save your show before quitting? Unsaved changes will be lost.",
                "Save and quit",
                "Quit without saving",
            ),
            Pending::InstallUpdate => (
                "The update will restart lumap. Save your show before installing?",
                "Save and install",
                "Install without saving",
            ),
            Pending::New => (
                "Save your current show before starting a new one?",
                "Save and create",
                "Create without saving",
            ),
            Pending::Open(_) => (
                "Save your current show before opening another?",
                "Save and open",
                "Open without saving",
            ),
        };
        egui::Modal::new(egui::Id::unique("lumap-unsaved-changes")).show(ctx, |ui| {
            ui.heading("Unsaved changes");
            ui.label(description);
            ui.add_space(10.0);
            ui.horizontal_wrapped(|ui| {
                if crate::theme::primary_button(ui, save_label).clicked() {
                    actions.resolve_pending = Some(PendingChoice::Save);
                }
                if ui.button("Cancel").clicked() {
                    actions.resolve_pending = Some(PendingChoice::Cancel);
                }
                if crate::theme::danger_button(ui, discard_label).clicked() {
                    actions.resolve_pending = Some(PendingChoice::Discard);
                }
            });
        });
    }
    if state.help {
        egui::Window::new("Keyboard shortcuts")
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                for (group, keys) in SHORTCUTS {
                    crate::theme::section_header(ui, group);
                    egui::Grid::new(("shortcuts", *group))
                        .num_columns(2)
                        .min_col_width(150.0)
                        .spacing([24.0, 4.0])
                        .show(ui, |ui| {
                            for (k, what) in *keys {
                                ui.label(RichText::new(*k).monospace());
                                ui.label(*what);
                                ui.end_row();
                            }
                        });
                }
                if ui.button("Close").clicked() {
                    state.help = false;
                }
            });
    }
    if state.save_mapping_open {
        let mut close = false;
        egui::Modal::new(egui::Id::unique("lumap-save-mapping")).show(ctx, |ui| {
            ui.heading("Save room spot");
            ui.label(
                RichText::new(
                    "Remember your projectors, surface shapes, masks and camera scans so you can \
                     move the projector elsewhere and restore this exact mapping later.",
                )
                .weak(),
            );
            ui.add_space(8.0);
            ui.label("Spot name");
            ui.add(
                egui::TextEdit::singleline(&mut state.mapping_name)
                    .desired_width(280.0)
                    .hint_text("Desk shelf"),
            );
            ui.add_space(4.0);
            ui.label("Placement reminder (optional)");
            ui.add(
                egui::TextEdit::singleline(&mut state.mapping_note)
                    .desired_width(280.0)
                    .hint_text("Right bookshelf, aimed at hallway door"),
            );
            ui.add_space(4.0);
            let has_scan = !editor.project.outputs.iter().all(|o| o.scan.is_none());
            ui.add_enabled(
                has_scan,
                egui::Checkbox::new(
                    &mut state.mapping_include_scans,
                    "Include camera scans (wall photos & optical alignment maps)",
                ),
            );
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                let valid = !state.mapping_name.trim().is_empty();
                if ui
                    .add_enabled(valid, egui::Button::new("Save spot"))
                    .clicked()
                {
                    actions.save_mapping = Some((
                        state.mapping_name.trim().to_string(),
                        state.mapping_note.trim().to_string(),
                        state.mapping_include_scans && has_scan,
                    ));
                    close = true;
                }
                if ui.button("Cancel").clicked() {
                    close = true;
                }
            });
        });
        if close {
            state.save_mapping_open = false;
        }
    }
}
