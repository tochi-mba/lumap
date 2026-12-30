//! The settings of **Fade the Room** (`light-fade-the-room`): how far to fade the room, how
//! long each fade takes, the safe peak light level, and whether people keep their colour.
//!
//! Each control is a parameter of the source (`/source/<id>/fade_stage` and the rest) with a
//! MIDI learn button so OSC, MIDI, cues and undo reach it like any other room effect setting.

use super::{drag_kin, tuning};
use crate::editor::panels::midi_learn_button;
use crate::editor::panels::param_menu::{param_menu, plain};
use crate::editor::Editor;
use eframe::egui::{self, RichText};
use lumap_core::midimap::MidiMode;
use lumap_core::project::{
    FadeStage, FadeTuning, SourceKind, FADE_LIGHT_RANGE, FADE_SECONDS_RANGE,
};
use lumap_session::room::fade::describe_scan;

/// Plain-English notice shown when the projector has no scan yet.
pub(in crate::editor::panels::steps) const SCAN_FIRST_MSG: &str = "Scan the room first";

/// Renders **Fade the Room** status notices and its four labelled controls.
pub(super) fn controls(ui: &mut egui::Ui, editor: &mut Editor, id: &str, fade: FadeTuning) {
    let projector = editor.project.source(id).and_then(|s| match &s.kind {
        SourceKind::Room { projector, .. } => Some(projector.clone()),
        _ => None,
    });
    scan_status(ui, editor, projector.as_deref());
    stage_row(ui, editor, id, fade.stage);
    fade_seconds_row(ui, editor, id, fade.fade_seconds);
    light_level_row(ui, editor, id, fade.light_level);
    tuning::switch(
        ui,
        editor,
        id,
        ("People keep their colour", "people_keep_colour"),
        fade.people_keep_colour,
        |t, on| t.fade.people_keep_colour = on,
    );
    ui.label(
        RichText::new("Needs a dark room. Do not look into the projector.")
            .weak()
            .small(),
    );
}

fn scan_status(ui: &mut egui::Ui, editor: &Editor, projector: Option<&str>) {
    let Some(scan) = projector.and_then(|p| editor.scans.get(p)) else {
        ui.label(
            RichText::new(SCAN_FIRST_MSG)
                .color(crate::theme::LIVE)
                .small(),
        );
        return;
    };
    let status = describe_scan(&scan);
    if let Some(msg) = status.too_light_msg {
        ui.label(RichText::new(msg).color(crate::theme::LIVE).small());
    }
    if let Some(msg) = status.fallback_msg {
        ui.label(
            RichText::new(format!("{msg} Falling back to the scan photo."))
                .weak()
                .small(),
        );
    }
}

fn stage_row(ui: &mut egui::Ui, editor: &mut Editor, id: &str, now: FadeStage) {
    let mut stage = now;
    let address = format!("/source/{id}/fade_stage");
    ui.horizontal(|ui| {
        let r = egui::ComboBox::from_label("How far")
            .selected_text(stage.label())
            .show_ui(ui, |ui| {
                for option in FadeStage::ALL {
                    ui.selectable_value(&mut stage, option, option.label());
                }
            })
            .response;
        param_menu(&r, editor, &address, None, plain);
        if stage != now {
            tuning::set(editor, id, true, |t| t.fade.stage = stage);
        }
        midi_learn_button(ui, editor, &address, MidiMode::Switch);
    });
}

fn fade_seconds_row(ui: &mut egui::Ui, editor: &mut Editor, id: &str, now: f32) {
    let mut v = now;
    let address = format!("/source/{id}/fade_seconds");
    let (lo, hi) = FADE_SECONDS_RANGE;
    ui.horizontal(|ui| {
        let slider = egui::Slider::new(&mut v, lo..=hi)
            .integer()
            .suffix(" s")
            .text("Time to fade");
        let r = ui
            .add(slider)
            .on_hover_text("How long each slow fade takes (5 to 120 seconds).");
        param_menu(
            &r,
            editor,
            &address,
            Some((f64::from(lo), f64::from(hi))),
            plain,
        );
        drag_kin(editor, id, &r, |k| {
            if let SourceKind::Room { tuning, .. } = k {
                tuning.fade.fade_seconds = v;
            }
        });
        midi_learn_button(ui, editor, &address, MidiMode::Fader);
    });
}

fn light_level_row(ui: &mut egui::Ui, editor: &mut Editor, id: &str, now: f32) {
    let mut pct = (now * 100.0).round();
    let address = format!("/source/{id}/fade_light_level");
    let (lo, hi) = (FADE_LIGHT_RANGE.0 * 100.0, FADE_LIGHT_RANGE.1 * 100.0);
    ui.horizontal(|ui| {
        let slider = egui::Slider::new(&mut pct, lo..=hi)
            .integer()
            .suffix(" %")
            .text("Light level");
        let r = ui
            .add(slider)
            .on_hover_text("Safe room lighting level (20 to 80 %, never full white).");
        param_menu(
            &r,
            editor,
            &address,
            Some((f64::from(FADE_LIGHT_RANGE.0), f64::from(FADE_LIGHT_RANGE.1))),
            plain,
        );
        drag_kin(editor, id, &r, |k| {
            if let SourceKind::Room { tuning, .. } = k {
                tuning.fade.light_level =
                    (pct / 100.0).clamp(FADE_LIGHT_RANGE.0, FADE_LIGHT_RANGE.1);
            }
        });
        midi_learn_button(ui, editor, &address, MidiMode::Fader);
    });
}
