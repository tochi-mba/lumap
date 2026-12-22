//! The question before a projector is deleted: its window closes and its surfaces go with it.

use crate::editor::Editor;
use eframe::egui;

/// The button that deletes the projector.
const DELETE: &str = "Delete projector";
/// The button that leaves it, and what Enter and Escape do.
const KEEP: &str = "Keep it";
/// What is lost at once when the projector is showing its picture now.
const WINDOW_OPEN: &str = "Its window is open now. It closes, and its wall goes dark.";

/// Asks about the projector in [`Editor::ask_delete_projector`], by name.
pub fn sheet(ctx: &egui::Context, editor: &mut Editor) {
    let Some(id) = editor.ask_delete_projector.clone() else {
        return;
    };
    // The show went live, or the projector went, while the question was up.
    if editor.show_mode || editor.project.output(&id).is_none() {
        editor.ask_delete_projector = None;
        return;
    }
    let what_goes = match editor.project.surfaces_for_output(&id).len() {
        0 => "Ctrl+Z brings it back.".to_string(),
        1 => "Its surface goes too. Ctrl+Z brings it back.".to_string(),
        n => format!("Its {n} surfaces go too. Ctrl+Z brings it back."),
    };
    let window_open = editor.open_outputs.contains(&id);
    let max_w = (ctx.content_rect().width() - 48.0).clamp(280.0, 440.0);
    let mut answer = None;
    let modal = egui::Modal::new(egui::Id::unique("lumap-delete-projector"))
        .frame(crate::theme::modal_frame())
        .show(ctx, |ui| {
            ui.set_max_width(max_w);
            ui.heading(format!("Delete {id}?"));
            ui.add_space(4.0);
            ui.label(what_goes);
            if window_open {
                ui.label(WINDOW_OPEN);
            }
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                let keep = ui.button(KEEP);
                let delete = crate::theme::danger_button(ui, DELETE);
                if !keep.has_focus() && !delete.has_focus() {
                    keep.request_focus();
                }
                if keep.clicked() {
                    answer = Some(false);
                }
                if delete.clicked() {
                    answer = Some(true);
                }
            });
        });
    if answer.is_none() && modal.should_close() {
        answer = Some(false);
    }
    if let Some(delete) = answer {
        editor.ask_delete_projector = None;
        if delete {
            editor.delete_projector(&id);
        }
    }
}
