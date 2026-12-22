//! Right-click menus on Perform's Control tab: a mapped MIDI control and a camera zone. Their
//! items are named apart from the row buttons beside them ("Forget", "Delete zone").

use super::super::super::Editor;
use eframe::egui::{self, RichText};
use lumap_core::midimap::{MidiEvent, MidiMode};
use lumap_session::state::rule_tries;
use std::time::Instant;

/// Presses a mapped MIDI button once, as the control itself would.
pub const PRESS: &str = "Press it once";
/// Puts a mapped fader's range back to 0 to 1.
pub const RESET_RANGE: &str = "Reset its range to 0 to 1";
/// Forgets the mapped control, as its "Forget" does.
pub const FORGET: &str = "Forget this control";
/// Puts a camera zone's sensitivity back to 1.
pub const RESET_SENSITIVITY: &str = "Reset its sensitivity";
/// Deletes a camera zone, as its "Delete zone" does.
pub const DELETE_ZONE: &str = "Delete this zone";
/// The zone menu's name field.
pub const NEW_ZONE_NAME: &str = "New zone name";
/// Renames the zone to what is typed in [`NEW_ZONE_NAME`].
pub const RENAME_ZONE: &str = "Rename this zone";
/// Fires what is learned for the zone, as motion in it would: the same words as an
/// automation's *Try it for real*, because it does the same, one undo step put back after.
pub const TEST_FIRE: &str = crate::editor::panels::steps::rule_menu::TRY;
/// For a few seconds after [`TEST_FIRE`]: the room as it was before.
pub const PUT_BACK: &str = "Put it back";

/// Why "Press it once" is greyed out for a mapping in `mode`, or `None` when it can press.
#[must_use]
pub fn press_blocked(mode: MidiMode, learning: bool) -> Option<&'static str> {
    if learning {
        Some("lumap is waiting to learn a control: cancel that first.")
    } else if mode == MidiMode::Button {
        None
    } else {
        Some("A fader or a switch holds a value: move the control itself to test it.")
    }
}

/// Right-click on mapped MIDI control `index`.
pub fn midi_row(ui: &mut egui::Ui, editor: &mut Editor, index: usize) {
    let Some(m) = editor.project.midi.mappings.get(index).cloned() else {
        ui.label("This control is gone.");
        return;
    };
    let why = press_blocked(m.mode, editor.midi_learn.is_some());
    if ui
        .add_enabled(why.is_none(), egui::Button::new(PRESS))
        .on_hover_text(format!("Does what pressing it does: {}", m.address))
        .on_disabled_hover_text(why.unwrap_or_default())
        .clicked()
    {
        let now = editor.sources.time();
        editor.handle_midi_event(
            MidiEvent {
                key: m.key,
                value: m.key.top(),
            },
            now,
        );
        ui.close();
    }
    let plain = (m.min - 0.0).abs() < 1e-9 && (m.max - 1.0).abs() < 1e-9;
    let range_why = if m.mode != MidiMode::Fader {
        Some("Only a fader has a range.")
    } else if plain {
        Some("It already runs from 0 to 1.")
    } else {
        None
    };
    if ui
        .add_enabled(range_why.is_none(), egui::Button::new(RESET_RANGE))
        .on_disabled_hover_text(range_why.unwrap_or_default())
        .clicked()
    {
        editor.set_midi_range(index, 0.0, 1.0);
        ui.close();
    }
    ui.separator();
    if ui
        .button(RichText::new(FORGET).color(crate::theme::LIVE))
        .on_hover_text(format!(
            "Remove this control from {} (undo brings it back)",
            m.address
        ))
        .clicked()
    {
        editor.forget_midi(index);
        ui.close();
    }
}

/// Right-click on camera zone `id`.
pub fn zone(ui: &mut egui::Ui, editor: &mut Editor, id: &str) {
    let Some(sensitivity) = editor
        .project
        .camera
        .zones
        .iter()
        .find(|z| z.id == id)
        .map(|z| z.sensitivity)
    else {
        ui.label("This zone is gone.");
        return;
    };
    let plain = (sensitivity - 1.0).abs() < 1e-9;
    if ui
        .add_enabled(!plain, egui::Button::new(RESET_SENSITIVITY))
        .on_hover_text("Back to 1")
        .on_disabled_hover_text("It is at 1 already.")
        .clicked()
    {
        let id = id.to_string();
        editor.edit_named("Reset zone sensitivity", move |p| {
            if let Some(zone) = p.camera.zones.iter_mut().find(|z| z.id == id) {
                zone.sensitivity = 1.0;
            }
        });
        ui.close();
    }
    let tied = editor
        .project
        .camera
        .map
        .mappings
        .iter()
        .filter(|m| matches!(&m.key, lumap_core::cammap::CamKey::Zone { zone } if zone == id))
        .count();
    let key = rule_tries::zone_key(id);
    if editor.can_put_back(&key, Instant::now())
        && ui
            .button(PUT_BACK)
            .on_hover_text("The room as it was before you fired this zone")
            .clicked()
    {
        editor.put_back_rule(&key, Instant::now());
        ui.close();
    }
    if ui
        .add_enabled(!editor.show_mode, egui::Button::new(TEST_FIRE))
        .on_hover_text(format!(
            "Fire what is learned for it ({tied} tied) and its rules, for real, as if someone \
             walked through it"
        ))
        .on_disabled_hover_text(rule_tries::NOT_IN_A_SHOW)
        .clicked()
    {
        let now = editor.sources.time();
        if let Err(why) = editor.try_zone(id, now, Instant::now()) {
            editor.problem(why);
        }
        ui.close();
    }
    if rename_zone_row(ui, editor, id) {
        ui.close();
    }
    ui.separator();
    if ui
        .button(RichText::new(DELETE_ZONE).color(crate::theme::LIVE))
        .on_hover_text("Delete the zone and what is learned for it (undo brings it back)")
        .clicked()
    {
        let id = id.to_string();
        editor.edit_named("Delete camera zone", move |p| {
            p.camera.zones.retain(|q| q.id != id);
            p.camera.map.forget_zone(&id);
            p.forget_id(lumap_core::project::IdKind::Zone, &id);
        });
        ui.close();
    }
}

/// The zone menu's name field and its button. True once the zone was renamed.
fn rename_zone_row(ui: &mut egui::Ui, editor: &mut Editor, id: &str) -> bool {
    let key = ui.make_persistent_id(("lumap-rename-zone", id));
    let mut name: String = ui.data(|d| d.get_temp(key)).unwrap_or_default();
    let live = editor.show_mode;
    let mut renamed = false;
    ui.add_enabled_ui(!live, |ui| {
        ui.horizontal(|ui| {
            let label = ui.label(NEW_ZONE_NAME);
            let field = ui
                .add(
                    egui::TextEdit::singleline(&mut name)
                        .desired_width(120.0)
                        .hint_text(id),
                )
                .labelled_by(label.id)
                .on_disabled_hover_text(LOCKED);
            let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            let press = ui
                .small_button(RENAME_ZONE)
                .on_hover_text("Rename it and the camera ties and rules that name it, as one step")
                .on_disabled_hover_text(LOCKED)
                .clicked();
            if (press || enter) && !name.trim().is_empty() {
                match editor.rename_camera_zone(id, &name) {
                    Ok(()) => renamed = true,
                    Err(e) => editor.problem(format!("Zone {id} keeps its name: {e}")),
                }
            }
        });
    });
    if renamed {
        ui.data_mut(|d| d.remove::<String>(key));
    } else {
        ui.data_mut(|d| d.insert_temp(key, name));
    }
    renamed
}

/// Why renaming a zone is greyed out.
const LOCKED: &str = "The show is live: zones are renamed in the editor.";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_button_is_pressed_from_the_menu_and_never_while_learning() {
        assert_eq!(press_blocked(MidiMode::Button, false), None);
        assert!(press_blocked(MidiMode::Fader, false).is_some());
        assert!(press_blocked(MidiMode::Switch, false).is_some());
        assert!(press_blocked(MidiMode::Button, true).is_some());
        assert_ne!(FORGET, "Forget");
        assert_ne!(DELETE_ZONE, "Delete zone");
        for label in [NEW_ZONE_NAME, RENAME_ZONE, TEST_FIRE] {
            assert!(label.is_ascii());
            assert_ne!(label, "Delete zone");
        }
    }
}
