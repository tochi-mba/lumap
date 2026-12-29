//! The settings only The room comes apart has: how wild, how many points, how long the room
//! stays apart, and whose colours the points take. Each is a parameter of the source with a
//! MIDI learn button, like the settings every room effect has.

use super::{drag_kin, tuning};
use crate::editor::panels::midi_learn_button;
use crate::editor::panels::param_menu::{param_menu, plain};
use crate::editor::Editor;
use eframe::egui::{self, RichText};
use lumap_core::midimap::MidiMode;
use lumap_core::project::{ApartTuning, SourceKind, APART_SECONDS};
use lumap_vision::room_fx::comes_apart::{comes_apart_status, ScanAlignment};

/// Shows the moved-projector/camera warning while letting *The room comes apart* keep running.
pub(super) fn moved_note(ui: &mut egui::Ui, moved: bool) {
    if !moved {
        return;
    }
    let status = comes_apart_status(ScanAlignment::Moved);
    if let Some(msg) = status.message {
        ui.label(RichText::new(msg).color(crate::theme::LIVE).small());
    }
}

/// Whether a source set like `apart` draws with its tint: not with the room's own colours, so
/// the panel does not offer a tint that would change nothing.
pub(super) fn tinted(apart: &ApartTuning) -> bool {
    !apart.room_colors
}

/// The settings of room source `id`, set to `apart` now.
pub(super) fn controls(ui: &mut egui::Ui, editor: &mut Editor, id: &str, apart: ApartTuning) {
    tuning::switch(
        ui,
        editor,
        id,
        ("The room's own colours", "room_colors"),
        apart.room_colors,
        |t, on| t.apart.room_colors = on,
    );
    if apart.room_colors {
        ui.label(
            RichText::new("Turn this off to choose two colours yourself.")
                .weak()
                .small(),
        );
    } else {
        second_colour(ui, editor, id, apart.second_color);
    }
    tuning::share(
        ui,
        editor,
        id,
        ("How wild", "wildness"),
        apart.wildness,
        |t, v| t.apart.wildness = v,
    );
    tuning::share(
        ui,
        editor,
        id,
        ("How many points", "points"),
        apart.points,
        |t, v| t.apart.points = v,
    );
    stays_apart(ui, editor, id, apart.apart_seconds);
}

/// The second of the two chosen colours; the first is the source's tint.
fn second_colour(ui: &mut egui::Ui, editor: &mut Editor, id: &str, now: [f32; 3]) {
    let mut c = now;
    ui.horizontal(|ui| {
        let label = ui.label("Second colour");
        let r = ui.color_edit_button_rgb(&mut c).labelled_by(label.id);
        #[allow(clippy::float_cmp)]
        if r.changed() && c != now {
            tuning::set(editor, id, false, |t| t.apart.second_color = c);
        }
        super::super::super::finish_drag(editor, &r);
    });
}

/// How many seconds the room stays apart each time.
fn stays_apart(ui: &mut egui::Ui, editor: &mut Editor, id: &str, now: f32) {
    let mut v = now;
    let address = format!("/source/{id}/apart_seconds");
    let (lo, hi) = APART_SECONDS;
    ui.horizontal(|ui| {
        let slider = egui::Slider::new(&mut v, lo..=hi)
            .integer()
            .suffix(" s")
            .text("Stays apart for");
        let r = ui.add(slider);
        let range = Some((f64::from(lo), f64::from(hi)));
        param_menu(&r, editor, &address, range, plain);
        drag_kin(editor, id, &r, |k| {
            if let SourceKind::Room { tuning, .. } = k {
                tuning.apart.apart_seconds = v;
            }
        });
        midi_learn_button(ui, editor, &address, MidiMode::Fader);
    });
}
