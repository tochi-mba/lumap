//! The AI Companion's right-click menu (Interactive), on its face preview: a new face, clear
//! it, export the SDK, and whether the AI may see the live camera.

use super::super::super::Editor;
use super::super::Actions;
use eframe::egui;
use lumap_core::companion::CompanionCommand;

/// The accessible name of the face preview the menu opens on.
pub const FACE: &str = "Companion face";
/// Picks a new face image, as "Upload face image..." does.
pub const PICK: &str = "Pick a new face...";
/// Clears the face, as "Clear face" does.
pub const CLEAR: &str = "Clear the face";
/// Exports the SDK, as "Export Companion SDK..." does.
pub const EXPORT: &str = "Export the SDK bundle...";
/// Lets the AI see the live camera, as "Allow AI to access live camera" does.
pub const CAMERA: &str = "Share the live camera";

/// Draws `preview` (the face thumbnail) inside an area that opens the companion's menu on a
/// right-click. Only while the card is enabled: the greyed-out drawer opens nothing.
pub fn around(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    actions: &mut Actions,
    preview: impl FnOnce(&mut egui::Ui),
) {
    let enabled = ui.is_enabled();
    let area = ui.scope(preview).response;
    area.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Group, true, FACE));
    if enabled {
        area.container_context_menu(|ui| items(ui, editor, actions));
    }
}

fn items(ui: &mut egui::Ui, editor: &mut Editor, actions: &mut Actions) {
    if ui
        .button(PICK)
        .on_hover_text("A PNG or JPEG portrait for the assistant's face")
        .clicked()
    {
        actions.pick_companion_avatar = true;
        ui.close();
    }
    let has_face = !editor.project.companion.avatar_path.trim().is_empty();
    if ui
        .add_enabled(has_face, egui::Button::new(CLEAR))
        .on_hover_text("Back to the drawn face")
        .on_disabled_hover_text("There is no face image to clear.")
        .clicked()
    {
        editor.apply_companion_command(CompanionCommand::SetAvatar(String::new()));
        ui.close();
    }
    let mut share = editor.project.companion.allow_camera_view;
    if ui
        .checkbox(&mut share, CAMERA)
        .on_hover_text("Lets the AI ask for what the camera sees of the room")
        .clicked()
    {
        editor.companion_settings(|c| c.allow_camera_view = share);
        ui.close();
    }
    ui.separator();
    if ui
        .button(EXPORT)
        .on_hover_text("The protocol, a Python and a Node client and a README, in a folder")
        .clicked()
    {
        actions.export_companion_sdk = true;
        ui.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn items_are_named_apart_from_the_cards_own_buttons() {
        for (mine, theirs) in [
            (PICK, "Upload face image..."),
            (CLEAR, "Clear face"),
            (EXPORT, "Export Companion SDK..."),
            (CAMERA, "Allow AI to access live camera"),
            (FACE, "Companion avatar preview"),
        ] {
            assert_ne!(mine, theirs);
        }
    }
}
