//! The question before a saved room is deleted, and the way back afterwards.

use super::Actions;
use crate::mappings::SavedMapping;
use eframe::egui;

/// The button that deletes the room.
pub const DELETE: &str = "Delete the room";
/// The button that leaves it where it is, and what Enter and Escape do.
pub const KEEP: &str = "Keep it";

/// What the button beside a saved room is called for a screen reader, and on hover.
pub fn button_name(room: &SavedMapping) -> String {
    format!("Delete the room {}", room.name)
}

/// The button beside a saved room. It says what it does, where the one beside a recent show
/// only hides a line. True when clicked.
pub fn button(ui: &mut egui::Ui, room: &SavedMapping) -> bool {
    let name = button_name(room);
    let response = crate::theme::danger_button_small(ui, "Delete").on_hover_text(name.as_str());
    response
        .widget_info(move || egui::WidgetInfo::labeled(egui::Role::Button, true, name.as_str()));
    response.clicked()
}

/// Asks about the room in `asked`, by name.
pub fn sheet(ctx: &egui::Context, asked: &mut Option<SavedMapping>, actions: &mut Actions) {
    let Some(room) = asked else {
        return;
    };
    let max_w = (ctx.content_rect().width() - 48.0).clamp(280.0, 440.0);
    let mut answer = None;
    let modal = egui::Modal::new(egui::Id::unique("lumap-delete-room"))
        .frame(crate::theme::modal_frame())
        .show(ctx, |ui| {
            ui.set_max_width(max_w);
            ui.heading(if room.has_scan {
                format!("Delete the room \"{}\" and its scan?", room.name)
            } else {
                format!("Delete the room \"{}\"?", room.name)
            });
            ui.add_space(4.0);
            ui.label(format!(
                "Your shows stay as they are. You can bring the room back from the start page \
                 until lumap closes, and lumap keeps its files for {} days.",
                crate::mappings::DELETED_DAYS
            ));
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                let keep = ui.button(KEEP);
                if ui.memory(|m| m.focused().is_none()) {
                    keep.request_focus();
                }
                if keep.clicked() {
                    answer = Some(false);
                }
                if crate::theme::danger_button(ui, DELETE).clicked() {
                    answer = Some(true);
                }
            });
        });
    if answer.is_none() && modal.should_close() {
        answer = Some(false);
    }
    if let Some(delete) = answer {
        if delete {
            actions.delete_room = Some(room.clone());
        }
        *asked = None;
    }
}
