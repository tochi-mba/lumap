//! Shared inline transport bar and source parameter controls for both Surface Content tab
//! and Source Inspector.

use super::super::{camera::CameraHub, Editor};
use super::{apply_source_drag, draft_field, finish_drag, midi_learn_button, Actions, PanelState};
use eframe::egui::{self, RichText};
use lumap_core::midimap::MidiMode;
use lumap_core::project::{GeneratorKind, SourceKind, TestPattern};

/// Play/Pause, Restart, Loop, Position scrub, Speed slider, and MIDI learn for Video & Sequence.
pub(in crate::editor::panels) fn source_transport(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    id: &str,
    kind: &SourceKind,
) {
    let Some(pb) = kind.playback() else {
        return;
    };
    ui.separator();
    ui.horizontal(|ui| {
        if ui
            .button(if pb.paused { "Play" } else { "Pause" })
            .clicked()
        {
            editor.edit_source(id, |k| {
                if let Some(p) = k.playback_mut() {
                    p.paused = !p.paused;
                }
            });
        }
        if ui.button("Restart").clicked() {
            editor.edit_source(id, |k| {
                if let Some(p) = k.playback_mut() {
                    p.restart_token = p.restart_token.wrapping_add(1);
                }
            });
            editor.sources.sync(&editor.project);
        }
        let mut looping = pb.looping;
        if ui.checkbox(&mut looping, "Loop").changed() {
            editor.edit_source(id, |k| {
                if let Some(p) = k.playback_mut() {
                    p.looping = looping;
                }
            });
        }
    });
    if let Some((mut at, Some(length))) = editor.sources.playhead(id) {
        if length > 0.0 {
            let r = ui.add(
                egui::Slider::new(&mut at, 0.0..=length)
                    .text("Position")
                    .custom_formatter(|v, _| clock(v)),
            );
            if r.changed() {
                editor.sources.seek(id, at);
            }
        }
    }
    let mut speed = pb.speed;
    ui.horizontal(|ui| {
        let r = ui.add(egui::Slider::new(&mut speed, 0.0..=4.0).text("Speed"));
        apply_source_drag(editor, id, &r, |k| {
            if let Some(p) = k.playback_mut() {
                p.speed = speed;
            }
        });
        midi_learn_button(ui, editor, &format!("/source/{id}/speed"), MidiMode::Fader);
    });
    ui.label(
        RichText::new(format!("OSC: /source/{id}/play|loop|speed|restart"))
            .weak()
            .small(),
    );
}

/// Parameters specific to each [`SourceKind`] variant.
pub(in crate::editor::panels) fn source_settings(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    id: &str,
    camera: &mut CameraHub,
    state: &mut PanelState,
    actions: &mut Actions,
    kind: &SourceKind,
) {
    match kind {
        SourceKind::Generator {
            pattern,
            speed,
            color,
            ..
        } => generator_controls(ui, editor, id, *pattern, *speed, *color),
        SourceKind::Sequence { fps, path, .. } => {
            sequence_controls(ui, editor, id, actions, *fps, path);
        }
        SourceKind::Video { path, .. } | SourceKind::Image { path } => {
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                ui.label(format!("Path: {path}"));
                if ui.small_button("Relink file…").clicked() {
                    actions.relink_source = Some(id.to_string());
                }
            });
            if matches!(kind, SourceKind::Video { .. }) && !state.ffmpeg_ok {
                ui.colored_label(
                    crate::theme::LIVE,
                    "ffmpeg not found: this video cannot play. Set its path in Menu → Settings.",
                );
            }
        }
        SourceKind::Solid { color } => solid_controls(ui, editor, id, *color),
        SourceKind::TestPattern { pattern } => test_pattern_controls(ui, editor, id, *pattern),
        SourceKind::Spout { sender } => spout_controls(ui, editor, id, state, sender),
        SourceKind::Camera { .. } | SourceKind::Room { .. } | SourceKind::Paint { .. } => {
            super::steps::room::controls(ui, editor, id, kind, camera, state, actions);
        }
        SourceKind::Clock { .. } => {
            super::steps::ambient::clock_controls(ui, editor, id, kind);
        }
        SourceKind::NoticeGlow { .. } => {
            super::steps::ambient::notice_glow_controls(ui, editor, id, kind);
        }
        SourceKind::Notifications { .. } => {
            super::steps::ambient::notice_controls(ui, editor, id, kind);
        }
        SourceKind::DeviceStatus(_) => {
            super::steps::status::controls(ui, editor, id, kind);
        }
        SourceKind::NowPlaying(_) => {
            super::steps::now_playing::controls(ui, editor, id, kind);
        }
        SourceKind::RoomView { .. } | SourceKind::RoomEdges { .. } => {
            super::steps::roomview::controls(ui, editor, id, kind);
        }
        SourceKind::Pet(_) | SourceKind::Illusion(_) => {
            super::steps::ambient_inspectors::pet_or_illusion_controls(ui, editor, id, kind);
        }
        SourceKind::Widget(_) => {
            super::steps::ambient_inspectors::widget_controls(ui, editor, id, kind, state, actions);
        }
    }
}

fn generator_controls(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    id: &str,
    pattern: GeneratorKind,
    speed: f32,
    color: [f32; 4],
) {
    ui.separator();
    let mut chosen = pattern;
    egui::ComboBox::from_label("Pattern")
        .selected_text(chosen.label())
        .show_ui(ui, |ui| {
            for g in GeneratorKind::ALL {
                ui.selectable_value(&mut chosen, g, g.label());
            }
        });
    if chosen != pattern {
        editor.edit_source(id, |k| {
            if let SourceKind::Generator { pattern, .. } = k {
                *pattern = chosen;
            }
        });
    }
    let mut sp = speed;
    ui.horizontal(|ui| {
        let r = ui.add(egui::Slider::new(&mut sp, 0.0..=4.0).text("Animation speed"));
        apply_source_drag(editor, id, &r, |k| {
            if let SourceKind::Generator { speed, .. } = k {
                *speed = sp;
            }
        });
        midi_learn_button(ui, editor, &format!("/source/{id}/speed"), MidiMode::Fader);
    });
    if let Some(warning) = chosen.photosensitivity_warning(sp) {
        ui.colored_label(crate::theme::LIVE, warning);
    }
    let mut c = color;
    ui.horizontal(|ui| {
        let label = ui.label("Tint");
        let cr = ui
            .color_edit_button_rgba_unmultiplied(&mut c)
            .labelled_by(label.id);
        if cr.changed()
            && c.iter()
                .zip(color.iter())
                .any(|(a, b)| (a - b).abs() > f32::EPSILON)
        {
            editor.edit_source_live(id, false, |k| {
                if let SourceKind::Generator { color, .. } = k {
                    *color = c;
                }
            });
        }
        finish_drag(editor, &cr);
    });
}

fn sequence_controls(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    id: &str,
    actions: &mut Actions,
    fps: f64,
    path: &str,
) {
    ui.separator();
    ui.horizontal_wrapped(|ui| {
        ui.label(format!("Path: {path}"));
        if ui.small_button("Relink file…").clicked() {
            actions.relink_source = Some(id.to_string());
        }
    });
    if !path.to_ascii_lowercase().ends_with(".gif") {
        let mut f = fps;
        let r = ui.add(egui::Slider::new(&mut f, 1.0..=120.0).text("Frames per second"));
        apply_source_drag(editor, id, &r, |k| {
            if let SourceKind::Sequence { fps, .. } = k {
                *fps = f;
            }
        });
    }
}

fn solid_controls(ui: &mut egui::Ui, editor: &mut Editor, id: &str, color: [f32; 4]) {
    ui.separator();
    let mut c = color;
    ui.horizontal(|ui| {
        let label = ui.label("Colour");
        let cr = ui
            .color_edit_button_rgba_unmultiplied(&mut c)
            .labelled_by(label.id);
        if cr.changed()
            && c.iter()
                .zip(color.iter())
                .any(|(a, b)| (a - b).abs() > f32::EPSILON)
        {
            editor.edit_source_live(id, false, |k| {
                if let SourceKind::Solid { color } = k {
                    *color = c;
                }
            });
        }
        finish_drag(editor, &cr);
    });
}

fn test_pattern_controls(ui: &mut egui::Ui, editor: &mut Editor, id: &str, pattern: TestPattern) {
    ui.separator();
    let mut chosen = pattern;
    let pattern_label = |p: TestPattern| match p {
        TestPattern::Grid => "Grid",
        TestPattern::Bars => "Colour bars",
        TestPattern::Checker => "Checkerboard",
        TestPattern::Ramp => "Grey ramp",
    };
    egui::ComboBox::from_label("Test pattern")
        .selected_text(pattern_label(chosen))
        .show_ui(ui, |ui| {
            for p in [
                TestPattern::Grid,
                TestPattern::Bars,
                TestPattern::Checker,
                TestPattern::Ramp,
            ] {
                ui.selectable_value(&mut chosen, p, pattern_label(p));
            }
        });
    if chosen != pattern {
        editor.edit_source(id, |k| {
            if let SourceKind::TestPattern { pattern } = k {
                *pattern = chosen;
            }
        });
    }
}

fn spout_controls(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    id: &str,
    state: &mut PanelState,
    sender: &str,
) {
    ui.separator();
    ui.horizontal(|ui| {
        let label = ui.label("Spout sender");
        let w = (ui.available_width() - 12.0).clamp(80.0, 180.0);
        let (r, done) = draft_field(
            ui,
            &mut state.draft,
            &format!("spout:{id}"),
            sender,
            w,
            "Active sender (leave empty)",
        );
        r.labelled_by(label.id).on_hover_text(
            "Name of the Windows Spout sender to receive, or blank for the active sender.",
        );
        if let Some(next_sender) = done {
            editor.edit_source(id, |k| {
                if let SourceKind::Spout { sender } = k {
                    *sender = next_sender;
                }
            });
        }
    });
}

/// Seconds as minutes, seconds and tenths: `1:09.2`.
fn clock(seconds: f64) -> String {
    let tenths = (seconds.max(0.0) * 10.0).round() as u64;
    format!("{}:{:02}.{}", tenths / 600, tenths / 10 % 60, tenths % 10)
}
