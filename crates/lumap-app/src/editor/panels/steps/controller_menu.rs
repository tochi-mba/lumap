//! The game controller card's right-click menu (Interactive): the role of the controller it was
//! opened on, what its lamp does, finding it with the camera or placing it by hand, and a short
//! rumble or flash to check it answers. A right-click anywhere on the card opens it; opened on
//! one controller's device card (or with only one controller) it offers that controller's role.

use super::super::super::scan::beacon::BeaconView;
use super::super::super::Editor;
use super::super::{missing, Actions};
use super::locate_ui::{projector_first, CONTROLLER_OFF, PLACE_HELP};
use super::pad_card::{clear_place, show_runs, CLEAR_PLACE, PLACE_IT};
use eframe::egui;
use lumap_core::game::RumblePulse;
use lumap_core::haptics::{ControllerRole, LampChoice, LampTile};
use lumap_session::state::pads::PadView;
use std::time::{Duration, Instant};

/// The submenu of the role of the controller the menu was opened on.
pub const ROLE: &str = "Its role";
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

/// What a role is called in the role submenu: "Make it Player 2".
#[must_use]
pub fn role_item(role: ControllerRole) -> String {
    format!("Make it {}", role.label())
}

/// Where this frame's device cards are, by pad id.
fn cards_id() -> egui::Id {
    egui::Id::unique("lumap-pad-card-rects")
}

/// The pad the menu was opened on (`None`: not on a device card).
fn picked_id() -> egui::Id {
    egui::Id::unique("lumap-pad-menu-pick")
}

/// Remembers where pad `id`'s device card is drawn this frame, so a right-click on it opens
/// the menu for that pad.
pub fn remember_pad_card(ctx: &egui::Context, id: &str, rect: egui::Rect) {
    ctx.data_mut(|d| {
        d.get_temp_mut_or_default::<Vec<(String, egui::Rect)>>(cards_id())
            .push((id.to_string(), rect));
    });
}

/// The pad the menu is for: the one whose card it was opened on, or the only one.
fn menu_pad(ctx: &egui::Context, pads: &[PadView]) -> Option<PadView> {
    let picked = ctx
        .data(|d| d.get_temp::<Option<String>>(picked_id()))
        .flatten();
    picked
        .and_then(|id| pads.iter().find(|p| p.id == id))
        .or(match pads {
            [only] => Some(only),
            _ => None,
        })
        .cloned()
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
    let ctx = &card.ctx;
    let rects = ctx
        .data_mut(|d| d.remove_temp::<Vec<(String, egui::Rect)>>(cards_id()))
        .unwrap_or_default();
    let clicked_at = ctx.input(|i| {
        i.pointer
            .secondary_clicked()
            .then(|| i.pointer.interact_pos())
            .flatten()
    });
    if let Some(at) = clicked_at.filter(|at| card.rect.contains(*at)) {
        let pick = rects
            .iter()
            .find(|(_, r)| r.contains(at))
            .map(|(id, _)| id.clone());
        ctx.data_mut(|d| d.insert_temp(picked_id(), pick));
    }
    card.container_context_menu(|ui| items(ui, editor, actions));
}

/// The role submenu of one pad, its role now ticked; a choice binds it as the device card's
/// role picker does.
fn role_menu(ui: &mut egui::Ui, editor: &mut Editor, pad: &PadView) {
    ui.menu_button(ROLE, |ui| {
        ui.label(
            egui::RichText::new(format!("For {}", pad.label))
                .weak()
                .small(),
        );
        for role in ControllerRole::menu(editor.game.pads.pads.len()) {
            let mut on = pad.role == role;
            if ui.checkbox(&mut on, role_item(role)).clicked() {
                if pad.role != role {
                    editor.bind_pad_role(&pad.id, role);
                }
                ui.close();
            }
        }
    });
}

/// Placing the lamp the menu was opened on by hand, and clearing its place. With no lamps in
/// the show, the one controller that does everything is meant.
fn place_items(ui: &mut egui::Ui, editor: &mut Editor, pad: Option<&PadView>) {
    let id = if editor.project.game.has_lamps() {
        pad.filter(|p| p.role == ControllerRole::RoomLamp)
            .map(|p| p.id.clone())
    } else {
        editor.lamps_to_locate().into_iter().next()
    };
    let Some(id) = id else {
        return;
    };
    let blocked = editor.placing_blocked();
    if ui
        .add_enabled(blocked.is_none(), egui::Button::new(PLACE_IT))
        .on_hover_text(PLACE_HELP)
        .on_disabled_hover_text(blocked.unwrap_or_default())
        .clicked()
    {
        editor.start_placing(&id);
        ui.close();
    }
    if projector_first(ui, editor, "place this one on it") {
        ui.close();
    }
    let clear_why = if editor.project.game.place_of(&id).is_none() {
        Some("It has no place to clear.")
    } else {
        show_runs(editor)
    };
    if ui
        .add_enabled(clear_why.is_none(), egui::Button::new(CLEAR_PLACE))
        .on_hover_text("Nothing is drawn round it any more. Undo brings the place back.")
        .on_disabled_hover_text(clear_why.unwrap_or_default())
        .clicked()
    {
        let name = editor.pad_name(&id);
        clear_place(editor, &id, &name);
        ui.close();
    }
}

fn items(ui: &mut egui::Ui, editor: &mut Editor, actions: &mut Actions) {
    let pad = menu_pad(ui.ctx(), &editor.game.pads.pads);
    if let Some(pad) = &pad {
        role_menu(ui, editor, pad);
    }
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
    let connected = editor.lamps_to_look_for();
    // Opened on one lamp's card, the camera looks for that one alone.
    let lamp = pad
        .as_ref()
        .filter(|p| p.role == ControllerRole::RoomLamp)
        .map(|p| p.id.clone());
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
        match lamp {
            Some(id) => actions.locate_lamp = Some(id),
            None => actions.locate_controller = Some(true),
        }
        ui.close();
    }
    place_items(ui, editor, pad.as_ref());
    ui.separator();
    let rumble_why = rumble_blocked(editor.project.game.vibration, editor.project.blackout);
    if ui
        .add_enabled(rumble_why.is_none(), egui::Button::new(RUMBLE))
        .on_hover_text("A short tap on both motors")
        .on_disabled_hover_text(rumble_why.unwrap_or_default())
        .clicked()
    {
        match &pad {
            Some(pad) => {
                editor.trigger_pad_rumble(&pad.id, RumblePulse::TAP);
            }
            None => editor.trigger_rumble(RumblePulse::TAP),
        }
        ui.close();
    }
    let blackout = editor.project.blackout;
    if ui
        .add_enabled(!blackout, egui::Button::new(FLASH))
        .on_hover_text("Its light blinks white for a moment, then goes back to what it was")
        .on_disabled_hover_text("Blackout is on: clear it to flash the light.")
        .clicked()
    {
        match &pad {
            // One of several: it alone blinks, so it is clear which it is.
            Some(pad) if editor.game.pads.pads.len() > 1 => {
                editor.identify_pad(&pad.id);
            }
            _ => {
                let until = Instant::now() + FLASH_FOR;
                editor.rules.notice_lightbar = Some(([255, 255, 255], true, until));
            }
        }
        ui.close();
    }
    missing::vibration(ui, editor, "feel it from this menu");
    missing::blackout(ui, editor, "test it from this menu");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lamp_items_are_named_apart_from_the_tiles_and_the_rumble_says_why_it_waits() {
        assert_eq!(lamp_item(LampTile::Off), "Set the lamp to Lamp off");
        for tile in LampTile::ALL {
            assert_ne!(lamp_item(tile), tile.label());
        }
        assert_eq!(rumble_blocked(true, false), None);
        assert!(rumble_blocked(false, false).is_some());
        assert!(rumble_blocked(true, true).is_some());
        assert_ne!(RUMBLE, "Test rumble");
        assert_ne!(LOCATE, super::super::locate_ui::LOCATE);
        assert_eq!(role_item(ControllerRole::Player2), "Make it Player 2");
        for role in ControllerRole::menu(8) {
            assert_ne!(role_item(role), role.label());
        }
    }
}
