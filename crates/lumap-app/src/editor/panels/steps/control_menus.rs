//! Right-click menus on Perform's Control tab: a mapped MIDI control and a camera zone. Their
//! items are named apart from the row buttons beside them ("Forget", "Delete zone").

use super::super::super::Editor;
use eframe::egui::{self, RichText};
use lumap_core::midimap::{MidiEvent, MidiMode};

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
                value: 127,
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
        });
        ui.close();
    }
}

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
    }
}
