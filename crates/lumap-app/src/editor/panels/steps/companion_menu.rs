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
/// When the live camera's picture leaves, said where it is allowed.
pub const CAMERA_WHEN: &str = "A connected AI gets the camera's picture only for 30 seconds after you ask it something, by voice, in lumap or on a paired phone.";
/// A dead zone menu's name field.
pub const NEW_DEAD_ZONE_NAME: &str = "New dead zone name";
/// Renames a dead zone to what is typed in [`NEW_DEAD_ZONE_NAME`].
pub const RENAME_DEAD_ZONE: &str = "Rename this dead zone";
/// Deletes a dead zone, as its row's "Remove" does.
pub const DELETE_DEAD_ZONE: &str = "Delete this dead zone";

/// The accessible name of dead zone `id`'s handle, which carries its menu.
#[must_use]
pub fn dead_zone_handle(id: &str) -> String {
    format!("Dead zone {id}")
}

/// A dead zone row's handle: its id, small, that opens its right-click menu (rename its
/// label, delete it).
pub fn dead_zone_handle_ui(ui: &mut egui::Ui, editor: &mut Editor, id: &str) {
    let r = ui
        .add(egui::Label::new(egui::RichText::new(id).weak().small()).sense(egui::Sense::click()))
        .on_hover_text("Right-click to rename or delete this dead zone");
    let name = dead_zone_handle(id);
    r.widget_info(move || egui::WidgetInfo::labeled(egui::Role::Label, true, name.clone()));
    r.context_menu(|ui| dead_zone_items(ui, editor, id));
}

fn dead_zone_items(ui: &mut egui::Ui, editor: &mut Editor, id: &str) {
    let Some(label) = editor
        .project
        .companion
        .dead_zones
        .iter()
        .find(|z| z.id == id)
        .map(|z| z.label.clone())
    else {
        ui.label("This dead zone is gone.");
        return;
    };
    let key = ui.make_persistent_id(("lumap-rename-dead-zone", id));
    let mut name: String = ui.data(|d| d.get_temp(key)).unwrap_or_default();
    let mut renamed = false;
    ui.horizontal(|ui| {
        let text = ui.label(NEW_DEAD_ZONE_NAME);
        let field = ui
            .add(
                egui::TextEdit::singleline(&mut name)
                    .desired_width(120.0)
                    .hint_text(&label),
            )
            .labelled_by(text.id);
        let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let press = ui
            .small_button(RENAME_DEAD_ZONE)
            .on_hover_text("The name the canvas and the list show for it")
            .clicked();
        let clean = name.trim().to_string();
        if (press || enter) && !clean.is_empty() && clean != label {
            let zone = id.to_string();
            editor.companion_settings(move |c| {
                if let Some(z) = c.dead_zones.iter_mut().find(|z| z.id == zone) {
                    z.label = clean;
                }
            });
            renamed = true;
        }
    });
    if renamed {
        ui.data_mut(|d| d.remove::<String>(key));
        ui.close();
        return;
    }
    ui.data_mut(|d| d.insert_temp(key, name));
    ui.separator();
    if ui
        .button(egui::RichText::new(DELETE_DEAD_ZONE).color(crate::theme::LIVE))
        .on_hover_text("The companion may go there again (undo brings it back)")
        .clicked()
    {
        editor.apply_companion_command(CompanionCommand::RemoveDeadZone(id.to_string()));
        ui.close();
    }
}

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
    ui.checkbox(&mut editor.share_assistant_media, "Let assistants see photos and media")
        .on_hover_text("Includes pictures, movies and personal widgets in assistant and lab wall previews for this session.");
    let mut share = editor.project.companion.allow_camera_view;
    if ui
        .checkbox(&mut share, CAMERA)
        .on_hover_text(CAMERA_WHEN)
        .clicked()
    {
        editor.by_consent_control(|e| e.companion_settings(|c| c.allow_camera_view = share));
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
            (DELETE_DEAD_ZONE, "Remove"),
            (RENAME_DEAD_ZONE, "Remove"),
        ] {
            assert_ne!(mine, theirs);
        }
    }
}
