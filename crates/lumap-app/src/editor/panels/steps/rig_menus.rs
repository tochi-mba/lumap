//! Right-click menus in Rig: a projector's card, the Camera card and each extra camera's row.
//! They are shortcuts to what the inspector and the cards already do, so their items are named
//! apart from the buttons that are on screen with them.

use super::super::super::camera::CameraHub;
use super::super::super::stage::menu as stage_menu;
use super::super::super::{Editor, MonitorInfo, Selection};
use super::super::{Actions, PanelState};
use super::patterns::{self, Choice, CHOICES, NOT_IN_SHOW};
use eframe::egui::{self, RichText};
use lumap_core::project::{CameraRole, CameraSlot};

/// The projector menu's name field.
pub const NEW_NAME: &str = "New projector name";
/// Renames the projector to what is typed in [`NEW_NAME`].
pub const RENAME: &str = "Rename it";
/// The submenu of test patterns.
pub const PATTERN: &str = "Test pattern on it";
/// Checks the projector against its scan, as "Check its position" does.
pub const CHECK_POSITION: &str = "Did it move?";
/// Looks for glare, as "Check glare" does.
pub const CHECK_GLARE: &str = "Check it for glare";
/// Deletes the projector, as "Delete projector" does.
pub const DELETE: &str = "Delete this projector";

/// The Camera card's accessible name.
pub const CAMERA_CARD: &str = "Camera card";
/// Turns the camera's picture, as "Rotate left" and "Rotate right" do.
pub const TURN_LEFT: &str = "Turn the picture left";
/// See [`TURN_LEFT`].
pub const TURN_RIGHT: &str = "Turn the picture right";
/// Flips the camera's picture, as "Mirror" does.
pub const MIRROR: &str = "Mirror the picture";
/// Keeps the camera open, as "Keep the camera open" does.
pub const HOLD: &str = "Hold it open";
/// Lists the cameras again, as "Refresh" does.
pub const REFRESH: &str = "Refresh the camera list";
/// Opens the Calibration Studio, as "Check & fine-tune..." does.
pub const STUDIO: &str = "Open the Calibration Studio";
/// An extra camera's submenu of roles.
pub const USE_AS: &str = "Use it for";
/// Starts renaming an extra camera.
pub const RENAME_CAMERA: &str = "Rename this camera";
/// Removes an extra camera.
pub const REMOVE_CAMERA: &str = "Remove this camera";

/// The menu item that shows or hides the camera's picture on the card.
#[must_use]
pub fn look_label(looking: bool) -> &'static str {
    if looking {
        "Stop looking through it"
    } else {
        "Look through the camera"
    }
}

/// The menu item that lends the camera to another app or takes it back.
#[must_use]
pub fn busy_label(busy: bool) -> &'static str {
    if busy {
        "Release it back to lumap"
    } else {
        "Mark it busy for another app"
    }
}

/// What a test pattern is called in the menu: "Put up Grid" or "Is it sharp? (card)", or taking
/// it down for none.
#[must_use]
pub fn pattern_item(pattern: Option<Choice>) -> String {
    match pattern {
        None => "Take the pattern down".to_string(),
        Some(Choice::Card(card)) => format!("{} (card)", card.question()),
        Some(kept) => format!("Put up {}", kept.label()),
    }
}

/// What a role is called in an extra camera's "Use it for" submenu.
#[must_use]
pub fn role_item(role: CameraRole) -> String {
    format!("Use it as {}", role.label())
}

/// A projector card's right-click: selects the projector and opens its menu.
pub fn projector_card(
    card: &egui::Response,
    editor: &mut Editor,
    monitors: &[MonitorInfo],
    state: &mut PanelState,
    actions: &mut Actions,
    id: &str,
) {
    if card.secondary_clicked() {
        editor.selection = Selection::Output(id.to_string());
        editor.extra_selected.clear();
    }
    card.context_menu(|ui| projector_menu(ui, editor, monitors, state, actions, id));
}

fn projector_menu(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    monitors: &[MonitorInfo],
    state: &mut PanelState,
    actions: &mut Actions,
    id: &str,
) {
    if editor.project.output(id).is_none() {
        ui.label("This projector is gone.");
        return;
    }
    if rename_row(ui, editor, state, id) {
        ui.close();
        return;
    }
    ui.separator();
    stage_menu::projector_items(ui, editor, monitors, actions, id);
    ui.separator();
    let usable = !editor.show_mode;
    ui.add_enabled_ui(usable, |ui| {
        ui.menu_button(PATTERN, |ui| {
            let up = patterns::up_on(editor, id);
            for choice in std::iter::once(None).chain(CHOICES.map(Some)) {
                let mut on = up == choice;
                let row = ui.checkbox(&mut on, pattern_item(choice));
                let row = match choice {
                    Some(choice) => row.on_hover_text(choice.about()),
                    None => row,
                };
                if row.clicked() {
                    patterns::choose(editor, id, choice);
                    ui.close();
                }
            }
        })
        .response
        .on_disabled_hover_text(NOT_IN_SHOW);
    });
    let scanned = editor.scans.get(id).is_some();
    if ui
        .add_enabled(scanned, egui::Button::new(CHECK_POSITION))
        .on_hover_text("Project white and black and check this projector against its scan")
        .on_disabled_hover_text("Scan this projector first to check its position.")
        .clicked()
    {
        actions.check_placed_one = Some(id.to_string());
        ui.close();
    }
    if ui
        .add_enabled(scanned, egui::Button::new(CHECK_GLARE))
        .on_hover_text("Photograph the wall lit and dark and point out glare and stray light")
        .on_disabled_hover_text("Scan this projector first to check it for glare.")
        .clicked()
    {
        actions.glare_check = Some(id.to_string());
        ui.close();
    }
    ui.separator();
    if ui
        .button(RichText::new(DELETE).color(crate::theme::LIVE))
        .on_hover_text("Take this projector and its surfaces out of the show (undo brings it back)")
        .clicked()
    {
        editor.selection = Selection::Output(id.to_string());
        editor.delete_selection();
        ui.close();
    }
}

/// The name field and its button. True once the projector was renamed.
fn rename_row(ui: &mut egui::Ui, editor: &mut Editor, state: &mut PanelState, id: &str) -> bool {
    let key = ui.make_persistent_id(("lumap-rename-projector", id));
    let mut name: String = ui.data(|d| d.get_temp(key)).unwrap_or_default();
    let mut renamed = false;
    ui.horizontal(|ui| {
        let label = ui.label(NEW_NAME);
        let field = ui
            .add(
                egui::TextEdit::singleline(&mut name)
                    .desired_width(120.0)
                    .hint_text(id),
            )
            .labelled_by(label.id);
        let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let clean = name.split_whitespace().collect::<Vec<_>>().join("-");
        if (ui.small_button(RENAME).clicked() || enter) && !clean.is_empty() && clean != id {
            match editor.rename(id, &clean) {
                Ok(()) => {
                    state.error = None;
                    renamed = true;
                }
                Err(e) => state.error = Some(e),
            }
        }
    });
    if renamed {
        ui.data_mut(|d| d.remove::<String>(key));
    } else {
        ui.data_mut(|d| d.insert_temp(key, name));
    }
    renamed
}

/// The camera the card shows: the one chosen, else the first listed.
fn main_device(editor: &Editor, hub: &mut CameraHub) -> Option<String> {
    let chosen = editor.project.camera.main_camera();
    if chosen.is_empty() {
        hub.devices().first().map(|d| d.name.clone())
    } else {
        Some(chosen)
    }
}

/// The Camera card's right-click menu.
pub fn camera_card(
    card: &egui::Response,
    editor: &mut Editor,
    hub: &mut CameraHub,
    state: &mut PanelState,
    actions: &mut Actions,
) {
    card.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Group, true, CAMERA_CARD));
    card.context_menu(|ui| {
        camera_items(ui, editor, hub, state, actions);
    });
}

fn camera_items(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    hub: &mut CameraHub,
    state: &mut PanelState,
    actions: &mut Actions,
) {
    let device = main_device(editor, hub);
    let none = "No camera is listed. Plug one in and refresh the list.";
    if ui
        .add_enabled(
            device.is_some() && !state.scan_sheet,
            egui::Button::new(look_label(state.camera_preview)),
        )
        .on_hover_text("The camera's picture on this card, to aim it at the wall")
        .on_disabled_hover_text(if device.is_some() {
            "The scan sheet shows the camera's picture while it is open."
        } else {
            none
        })
        .clicked()
    {
        state.camera_preview = !state.camera_preview;
        ui.close();
    }
    for (label, degrees) in [(TURN_LEFT, -90), (TURN_RIGHT, 90)] {
        if ui
            .add_enabled(device.is_some(), egui::Button::new(label))
            .on_hover_text("Turns the camera's picture a quarter")
            .on_disabled_hover_text(none)
            .clicked()
        {
            if let Some(device) = &device {
                super::turn::quarter_turn(editor, hub, device, degrees);
            }
            ui.close();
        }
    }
    let view = editor.project.camera.view;
    let mut mirror = view.mirror;
    if ui
        .add_enabled(device.is_some(), egui::Checkbox::new(&mut mirror, MIRROR))
        .on_hover_text("Flips the camera's picture left to right")
        .on_disabled_hover_text(none)
        .changed()
    {
        if let Some(device) = &device {
            let next = lumap_core::camview::CameraView { mirror, ..view };
            super::turn::set_view(editor, hub, device, next, std::time::Instant::now());
        }
    }
    let mut hold = state.camera_hold.is_some();
    if ui
        .checkbox(&mut hold, HOLD)
        .on_hover_text("Hold the camera open for up to 30 minutes between scans and photos")
        .changed()
    {
        actions.camera_hold_toggle = true;
    }
    if ui
        .button(busy_label(state.camera_busy))
        .on_hover_text("Lend the camera to another app while the projectors carry on")
        .clicked()
    {
        actions.camera_busy_toggle = true;
        ui.close();
    }
    ui.separator();
    shared_items(ui, editor, hub, actions);
}

/// The items every camera's menu ends with: list the cameras again, and the Studio.
fn shared_items(ui: &mut egui::Ui, editor: &Editor, hub: &mut CameraHub, actions: &mut Actions) {
    if ui
        .button(REFRESH)
        .on_hover_text("Look for cameras again")
        .clicked()
    {
        hub.refresh();
        ui.close();
    }
    if ui
        .button(STUDIO)
        .on_hover_text("Check the camera and the room, scan, and fine-tune")
        .clicked()
    {
        let scanned = editor
            .project
            .outputs
            .iter()
            .any(|o| editor.scans.get(&o.id).is_some());
        actions.open_calibration_studio = Some(if scanned {
            super::super::scan::StudioTab::Verify
        } else {
            super::super::scan::StudioTab::QuickScan
        });
        ui.close();
    }
}

/// An extra camera's right-click menu: what it is for, rename, remove.
pub fn camera_slot(
    row: &egui::Response,
    editor: &mut Editor,
    hub: &mut CameraHub,
    state: &mut PanelState,
    actions: &mut Actions,
    slot: &CameraSlot,
) {
    row.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Group, true, format!("Camera {}", slot.id))
    });
    row.context_menu(|ui| {
        ui.label(RichText::new(&slot.name).weak().small());
        ui.menu_button(USE_AS, |ui| {
            for role in CameraRole::ALL {
                let mut on = slot.role == role;
                if ui
                    .checkbox(&mut on, role_item(role))
                    .on_hover_text(role.purpose())
                    .clicked()
                {
                    let sid = slot.id.clone();
                    editor.edit(move |p| {
                        if let Some(v) = p.camera.views.iter_mut().find(|v| v.id == sid) {
                            v.role = role;
                        }
                    });
                    ui.close();
                }
            }
        });
        if ui.button(RENAME_CAMERA).clicked() {
            state.cameras_ui.renaming = Some((slot.id.clone(), slot.name.clone()));
            ui.close();
        }
        if ui
            .button(RichText::new(REMOVE_CAMERA).color(crate::theme::LIVE))
            .on_hover_text("Take this camera off the list (undo brings it back)")
            .clicked()
        {
            super::camera_slots::remove(editor, slot);
            ui.close();
        }
        ui.separator();
        shared_items(ui, editor, hub, actions);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_items_are_named_apart_from_the_buttons_beside_them() {
        assert_eq!(look_label(false), "Look through the camera");
        assert_eq!(look_label(true), "Stop looking through it");
        assert_eq!(busy_label(false), "Mark it busy for another app");
        assert_eq!(busy_label(true), "Release it back to lumap");
        assert_eq!(pattern_item(None), "Take the pattern down");
        let grid = Choice::Kept(lumap_core::project::Overlay::Grid);
        assert_eq!(pattern_item(Some(grid)), "Put up Grid");
        assert_eq!(pattern_item(Some(CHOICES[1])), "Is it sharp? (card)");
        assert_eq!(role_item(CameraRole::SecondView), "Use it as Second view");
        // Not the inspector's and the cards' own labels, which can be on screen at once.
        for (mine, theirs) in [
            (DELETE, "Delete projector"),
            (CHECK_GLARE, "Check glare"),
            (TURN_LEFT, "Rotate left"),
            (MIRROR, "Mirror"),
            (HOLD, "Keep the camera open"),
            (REFRESH, "Refresh"),
            (look_label(false), "Look through it"),
        ] {
            assert_ne!(mine, theirs);
        }
    }
}
