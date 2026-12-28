//! Hover descriptions and MIDI learn controls used by the editor panels.

use super::Editor;
use eframe::egui;

/// Records an Ableton-style hover explanation into `info_hint` when `response` is hovered.
pub(in crate::editor::panels) fn hint_on_hover(
    info_hint: &mut Option<String>,
    response: &egui::Response,
    text: impl Into<String>,
) {
    if response.hovered() || response.has_focus() {
        *info_hint = Some(text.into());
    }
}

/// Small `"MIDI"` learn button that arms MIDI learn for `address` when clicked.
pub(in crate::editor::panels) fn midi_learn_button(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    address: &str,
    mode: lumap_core::midimap::MidiMode,
) {
    let armed = editor
        .midi_learn
        .as_ref()
        .is_some_and(|(a, _)| a == address);
    let r = ui
        .add(crate::theme::Switch::toggle(
            armed,
            if armed { "MIDI…" } else { "MIDI" },
        ))
        .on_hover_text(format!("Click, then move a MIDI control to map {address}"));
    r.widget_info(move || {
        egui::WidgetInfo::labeled(
            egui::accesskit::Role::Button,
            true,
            format!("MIDI learn {address}"),
        )
    });
    if r.clicked() {
        editor.arm_midi_learn(address, mode);
    }
}

pub mod assistant;
pub mod camera_pill;
