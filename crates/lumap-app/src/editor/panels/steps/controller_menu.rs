//! The game controller card's right-click menu (Interactive): what its lamp does, finding it
//! with the camera, and a short rumble or flash to check it answers. A right-click anywhere on
//! the card opens it.

use super::super::super::scan::beacon::BeaconView;
use super::super::super::Editor;
use super::super::Actions;
use super::locate_ui::CONTROLLER_OFF;
use eframe::egui;
use lumap_core::game::RumblePulse;
use lumap_core::haptics::{LampChoice, LampTile};
use std::time::{Duration, Instant};

/// The submenu of what the controller's lamp does.
pub const LAMP: &str = "Its lamp";
/// Finds the controller in the room by its light, as "Locate controller" does.
pub const LOCATE: &str = "Find it with the camera";
/// A short rumble, to feel that it answers.
pub const RUMBLE: &str = "Rumble it once";
/// A short white flash of its light.
pub const FLASH: &str = "Flash its light";

/// How long the test flash lasts.
const FLASH_FOR: Duration = Duration::from_millis(1200);

/// What a lamp choice is called in the submenu: "Set the lamp to Follow Show".
#[must_use]
pub fn lamp_item(tile: LampTile) -> String {
    format!("Set the lamp to {}", tile.label())
}

/// Why the test rumble is greyed out, or `None` when it can run.
#[must_use]
pub fn rumble_blocked(vibration: bool, blackout: bool) -> Option<&'static str> {
    if !vibration {
        Some("Tick Vibration on the card to feel the rumble.")
    } else if blackout {
        Some("Blackout is on: clear it to test the rumble.")
    } else {
        None
    }
}

/// Opens the menu on a right-click anywhere on the controller card (`card`), even over the
/// controls inside it.
pub fn card(card: &egui::Response, editor: &mut Editor, actions: &mut Actions) {
    card.container_context_menu(|ui| items(ui, editor, actions));
}

fn items(ui: &mut egui::Ui, editor: &mut Editor, actions: &mut Actions) {
    let now = LampChoice::from_config(&editor.project.game.lightbar);
    ui.menu_button(LAMP, |ui| {
        for tile in LampTile::ALL {
            let mut on = now.tile == tile;
            if ui
                .checkbox(&mut on, lamp_item(tile))
                .on_hover_text(tile.help())
                .clicked()
            {
                if now.tile != tile {
                    editor.game_settings(|g| now.with_tile(tile).apply(&mut g.lightbar));
                }
                ui.close();
            }
        }
    });
    let connected = editor.game.gamepad_state.connected;
    let locating = matches!(editor.game.beacon_view, Some(BeaconView::Running(_)));
    let locate_why = if locating {
        Some("It is being looked for now.")
    } else if connected {
        None
    } else {
        Some(CONTROLLER_OFF)
    };
    if ui
        .add_enabled(locate_why.is_none(), egui::Button::new(LOCATE))
        .on_hover_text("Its light goes dark, then white, while the camera finds it")
        .on_disabled_hover_text(locate_why.unwrap_or_default())
        .clicked()
    {
        actions.locate_controller = Some(true);
        ui.close();
    }
    ui.separator();
    let rumble_why = rumble_blocked(editor.project.game.vibration, editor.project.blackout);
    if ui
        .add_enabled(rumble_why.is_none(), egui::Button::new(RUMBLE))
        .on_hover_text("A short tap on both motors")
        .on_disabled_hover_text(rumble_why.unwrap_or_default())
        .clicked()
    {
        editor.trigger_rumble(RumblePulse::TAP);
        ui.close();
    }
    let blackout = editor.project.blackout;
    if ui
        .add_enabled(!blackout, egui::Button::new(FLASH))
        .on_hover_text("Its light blinks white for a moment, then goes back to what it was")
        .on_disabled_hover_text("Blackout is on: clear it to flash the light.")
        .clicked()
    {
        editor.rules.notice_lightbar = Some(([255, 255, 255], true, Instant::now() + FLASH_FOR));
        ui.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lamp_items_are_named_apart_from_the_tiles_and_the_rumble_says_why_it_waits() {
        assert_eq!(lamp_item(LampTile::Off), "Set the lamp to Lamp Off");
        for tile in LampTile::ALL {
            assert_ne!(lamp_item(tile), tile.label());
        }
        assert_eq!(rumble_blocked(true, false), None);
        assert!(rumble_blocked(false, false).is_some());
        assert!(rumble_blocked(true, true).is_some());
        assert_ne!(RUMBLE, "Test rumble");
        assert_ne!(LOCATE, super::super::locate_ui::LOCATE);
    }
}
