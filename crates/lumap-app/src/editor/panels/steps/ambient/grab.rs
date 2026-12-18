//! Opt-in room grab-and-snap controls and live status on the Ambient card.

use crate::editor::panels::finish_drag;
use crate::editor::state::ambient::GrabSummary;
use crate::editor::Editor;
use crate::theme::{self, PillTone};
use eframe::egui::{self, RichText};
use lumap_core::spatial_grab::{
    GrabConfig, GrabInputMode, GrabPhase, GrabSoundPack, MAX_PINCH_DWELL_MS, MAX_SNAP_HYSTERESIS,
    MIN_PINCH_DWELL_MS,
};

/// Room grab-and-snap card: compact 1-line row when off, expanding with input modes and
/// `Grab & snap options` only when enabled.
pub(super) fn section(ui: &mut egui::Ui, editor: &mut Editor) {
    theme::card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        if editor.project.surfaces.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.add_enabled(
                    false,
                    theme::Switch::toggle(false, "Grab & move in the room"),
                )
                .on_disabled_hover_text(
                    "Map at least one wall in Design to grab and snap screens or widgets.",
                );
            });
            return;
        }

        let cfg = editor.grab_config();
        let summary = editor.active_grab_summary();

        header_row(ui, editor, &cfg, &summary);
        if !cfg.enabled {
            return;
        }

        input_switches_row(ui, editor, &cfg, &summary);

        if summary.target_count == 0 {
            ui.label(
                RichText::new(
                    "Add a follower slot or ambient piece to grab and move between walls.",
                )
                .weak()
                .small(),
            );
        }

        egui::CollapsingHeader::new("Grab & snap options")
            .default_open(false)
            .show(ui, |ui| {
                options_grid(ui, editor, &cfg);
            });
    });
}

fn header_row(ui: &mut egui::Ui, editor: &mut Editor, cfg: &GrabConfig, summary: &GrabSummary) {
    ui.horizontal_wrapped(|ui| {
        let mut enabled = cfg.enabled;
        if theme::toggle(ui, &mut enabled, "Grab & move in the room")
            .on_hover_text(
                "Opt in to picking up live followers or widgets with a hand pinch or controller \
                 and snapping them cleanly onto another wall. Automatically pauses during shows \
                 and wall games.",
            )
            .changed()
        {
            editor.set_grab_enabled(enabled);
        }

        let tone = status_tone(summary);
        theme::pill_tone(ui, &summary.pill_text, tone).on_hover_text(
            "Live status of room grab-and-snap. Pauses automatically whenever a live show or \
             wall game is running.",
        );
    });
}

fn status_tone(summary: &GrabSummary) -> PillTone {
    if summary.paused_for_show {
        PillTone::Warning
    } else if !summary.enabled {
        PillTone::Neutral
    } else {
        match &summary.phase {
            GrabPhase::Acquiring(_) => PillTone::Info,
            GrabPhase::Holding {
                snapped_surface, ..
            } => {
                if snapped_surface.is_some() {
                    PillTone::Signal
                } else {
                    PillTone::Warning
                }
            }
            GrabPhase::Idle => PillTone::Neutral,
            GrabPhase::PausedForShow => PillTone::Warning,
        }
    }
}

fn input_switches_row(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    cfg: &GrabConfig,
    summary: &GrabSummary,
) {
    ui.horizontal_wrapped(|ui| {
        let mut hand = cfg.hand_pinch;
        if theme::toggle(ui, &mut hand, "Hand pinch")
            .on_hover_text(
                "Hold a pinched hand steadily over a screen or widget to lock onto it, move it \
                 to another wall, and open your fingers to drop.",
            )
            .changed()
        {
            editor.set_grab_input_mode(GrabInputMode::HandPinch, hand);
        }

        let gyro = cfg.controller_gyro;
        let gyro_resp = ui
            .add_enabled(
                summary.has_gyro_pad,
                theme::Switch::toggle(gyro, "Controller gyro pointer"),
            )
            .on_hover_text(
                "Aim across walls with a motion controller and hold L2/R2 trigger to grab and \
                 snap onto a surface.",
            )
            .on_disabled_hover_text(
                "No gyro controller connected right now. Connect a DualSense or DualShock 4, or \
                 use Controller stick / buttons.",
            );
        if gyro_resp.clicked() {
            editor.set_grab_input_mode(GrabInputMode::ControllerGyro, !gyro);
        }

        let mut buttons = cfg.controller_buttons;
        if theme::toggle(ui, &mut buttons, "Controller stick / buttons")
            .on_hover_text(
                "Universal mode for any controller: press L1/R1 to pick an item, stick or D-pad \
                 to hop between walls, Cross/A to drop, Circle/B to cancel.",
            )
            .changed()
        {
            editor.set_grab_input_mode(GrabInputMode::ControllerButtons, buttons);
        }
    });

    if !summary.has_gyro_pad {
        ui.label(
            RichText::new(
                "No gyro controller connected -- Controller stick / buttons still works with any \
                 controller (L1/R1 pick, stick/D-pad hop, South drop, East cancel).",
            )
            .weak()
            .small(),
        );
    }
}

fn options_grid(ui: &mut egui::Ui, editor: &mut Editor, cfg: &GrabConfig) {
    egui::Grid::new("lumap-grab-options-grid")
        .num_columns(2)
        .spacing(egui::vec2(12.0, 4.0))
        .show(ui, |ui| {
            let lbl = ui.label("Pinch hold delay");
            let mut dwell = cfg.pinch_dwell_ms;
            let r = ui
                .add(
                    egui::DragValue::new(&mut dwell)
                        .range(MIN_PINCH_DWELL_MS..=MAX_PINCH_DWELL_MS)
                        .speed(10.0)
                        .suffix(" ms"),
                )
                .labelled_by(lbl.id)
                .on_hover_text(
                    "How long a hand pinch must hold still over an item before grabbing it, \
                     preventing accidental grabs while walking or gesturing.",
                );
            if r.changed() {
                editor.edit_grab_config_live(false, |g| g.pinch_dwell_ms = dwell);
            }
            finish_drag(editor, &r);
            if r.drag_stopped() || r.lost_focus() {
                editor.keep_room_ambient();
            }
            ui.end_row();

            let lbl = ui.label("Wall edge hold margin");
            let mut hyst_pct = cfg.snap_hysteresis * 100.0;
            let max_pct = MAX_SNAP_HYSTERESIS * 100.0;
            let r = ui
                .add(
                    egui::DragValue::new(&mut hyst_pct)
                        .range(0.0..=max_pct)
                        .speed(1.0)
                        .suffix(" %"),
                )
                .labelled_by(lbl.id)
                .on_hover_text(
                    "Extra pull keeping the snapped outline steady along borders between two \
                     neighbouring walls so it never flickers back and forth.",
                );
            if r.changed() {
                editor.edit_grab_config_live(false, |g| g.snap_hysteresis = hyst_pct / 100.0);
            }
            finish_drag(editor, &r);
            if r.drag_stopped() || r.lost_focus() {
                editor.keep_room_ambient();
            }
            ui.end_row();

            sound_pack_row(ui, editor, cfg);
        });

    let mut haptics = cfg.haptic_ticks;
    if theme::toggle(ui, &mut haptics, "Controller haptic ticks")
        .on_hover_text(
            "Feel a subtle light tick when magnetic snap locks onto a new wall and a soft thud \
             when you drop an item.",
        )
        .changed()
    {
        editor.edit_grab_config("Toggle grab haptic ticks", |g| g.haptic_ticks = haptics);
    }

    if cfg.sound_pack == GrabSoundPack::Custom {
        custom_sound_rows(ui, editor, cfg);
    }
}

fn sound_pack_row(ui: &mut egui::Ui, editor: &mut Editor, cfg: &GrabConfig) {
    let lbl = ui.label("Sound feedback");
    let mut next_pack = cfg.sound_pack;
    let combo = egui::ComboBox::from_id_salt("lumap-grab-sound-pack")
        .selected_text(cfg.sound_pack.label())
        .show_ui(ui, |ui| {
            for pack in GrabSoundPack::ALL {
                ui.selectable_value(&mut next_pack, pack, pack.label());
            }
        });
    combo.response.widget_info({
        let val = cfg.sound_pack.label().to_string();
        move || {
            let mut info = egui::WidgetInfo::labeled(egui::Role::ComboBox, true, "Sound feedback");
            info.current_text_value = Some(val.clone());
            info
        }
    });
    combo
        .response
        .labelled_by(lbl.id)
        .on_hover_text("Gentle spatial sound cues played when locking, snapping, or dropping.");
    if next_pack != cfg.sound_pack {
        editor.edit_grab_config("Change grab sound feedback", |g| g.sound_pack = next_pack);
    }
    ui.end_row();
}

fn custom_sound_rows(ui: &mut egui::Ui, editor: &mut Editor, cfg: &GrabConfig) {
    ui.add_space(4.0);
    egui::Grid::new("lumap-grab-custom-sounds")
        .num_columns(2)
        .spacing(egui::vec2(12.0, 4.0))
        .show(ui, |ui| {
            let lbl = ui.label("Snap sound file");
            let mut snap_path = cfg.custom_snap_sound.clone().unwrap_or_default();
            let r = ui
                .add(egui::TextEdit::singleline(&mut snap_path).hint_text("Optional audio path"))
                .labelled_by(lbl.id)
                .on_hover_text(
                    "Optional custom audio file played when magnetic snap changes wall.",
                );
            if r.changed() {
                editor.edit_grab_config_live(false, |g| {
                    g.custom_snap_sound = (!snap_path.trim().is_empty()).then_some(snap_path);
                });
            }
            finish_drag(editor, &r);
            if r.lost_focus() {
                editor.keep_room_ambient();
            }
            ui.end_row();

            let lbl = ui.label("Drop sound file");
            let mut drop_path = cfg.custom_drop_sound.clone().unwrap_or_default();
            let r = ui
                .add(egui::TextEdit::singleline(&mut drop_path).hint_text("Optional audio path"))
                .labelled_by(lbl.id)
                .on_hover_text("Optional custom audio file played when dropping onto a wall.");
            if r.changed() {
                editor.edit_grab_config_live(false, |g| {
                    g.custom_drop_sound = (!drop_path.trim().is_empty()).then_some(drop_path);
                });
            }
            finish_drag(editor, &r);
            if r.lost_focus() {
                editor.keep_room_ambient();
            }
            ui.end_row();
        });
}
