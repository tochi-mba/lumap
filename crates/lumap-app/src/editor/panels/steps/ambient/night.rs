//! Evening wind-down and projector-friendly sleep controls on the Ambient card.

use crate::editor::panels::finish_drag;
use crate::editor::state::ambient::NightPhase;
use crate::editor::Editor;
use crate::theme::{self, PillTone};
use eframe::egui::{self, Color32, RichText};
use lumap_core::night::MIN_LUMINANCE_CAP;
use lumap_render::scene::night_filter::apply_night_rgb;

/// Evening wind-down card: compact toggle + status pill when off; expanding with warm-amber
/// preview, sliders, and schedule once enabled or scheduled.
pub(super) fn card(ui: &mut egui::Ui, editor: &mut Editor) {
    let cfg = editor.project.night_mode.sanitised();
    let status = editor.night_status();
    let expanded = cfg.enabled || cfg.schedule_enabled || status.active;

    theme::card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            let mut on = cfg.enabled;
            if theme::toggle(ui, &mut on, "Evening wind-down")
                .on_hover_text(
                    "Shift every wall to warm amber and cap bright white glare for comfortable \
                     evening viewing.",
                )
                .changed()
            {
                editor.set_night_mode(on);
            }

            let tone = match status.phase {
                NightPhase::Off => PillTone::Neutral,
                NightPhase::Scheduled | NightPhase::WaitingForShow => PillTone::Info,
                NightPhase::Manual => PillTone::Warning,
                NightPhase::Asleep => PillTone::Live,
            };
            theme::pill_tone(ui, status.phase.label(), tone).on_hover_text(
                "Shows whether evening warmth and brightness limits are active right now.",
            );

            if status.asleep {
                if let Some(line) = editor.asleep_status_line() {
                    ui.label(RichText::new(line).weak().small());
                }
                if theme::primary_button(ui, "Wake room")
                    .on_hover_text("Bring the room smoothly back out of sleep blackout.")
                    .clicked()
                {
                    let now = editor.sources.time();
                    editor.wake_from_sleep(now);
                }
            }
        });

        if expanded {
            preview_bar(ui, cfg.warmth, cfg.max_luminance, status.active);

            egui::Grid::new("lumap-night-essentials")
                .num_columns(2)
                .spacing(egui::vec2(12.0, 4.0))
                .show(ui, |ui| {
                    let lbl = ui.label("Warm amber");
                    let mut warmth_pct = cfg.warmth * 100.0;
                    let r = ui
                        .add(egui::Slider::new(&mut warmth_pct, 0.0..=100.0).suffix(" %"))
                        .labelled_by(lbl.id)
                        .on_hover_text(
                            "Reduces harsh cool blue light while keeping deep blacks and masks untouched.",
                        );
                    if r.changed() {
                        editor.edit_night_mode_live(false, |c| c.warmth = warmth_pct / 100.0);
                    }
                    finish_drag(editor, &r);
                    if r.drag_stopped() || r.lost_focus() {
                        editor.keep_room_ambient();
                    }
                    ui.end_row();

                    let lbl = ui.label("Max brightness ceiling");
                    let mut cap_pct = cfg.max_luminance * 100.0;
                    let min_pct = MIN_LUMINANCE_CAP * 100.0;
                    let r = ui
                        .add(egui::Slider::new(&mut cap_pct, min_pct..=100.0).suffix(" %"))
                        .labelled_by(lbl.id)
                        .on_hover_text(
                            "Hard glare limit so pure white clocks, cards, or alerts never flash a dark \
                             bedroom.",
                        );
                    if r.changed() {
                        editor.edit_night_mode_live(false, |c| c.max_luminance = cap_pct / 100.0);
                    }
                    finish_drag(editor, &r);
                    if r.drag_stopped() || r.lost_focus() {
                        editor.keep_room_ambient();
                    }
                    ui.end_row();
                });
        } else {
            ui.label(
                RichText::new("Warm amber shift and brightness ceiling for late nights.")
                    .weak()
                    .small(),
            );
        }

        egui::CollapsingHeader::new("Wind-down schedule")
            .id_salt("lumap-night-schedule")
            .default_open(false)
            .show(ui, |ui| {
                schedule_section(ui, editor);
            });

        super::quiet::settings(ui, editor);
    });
}

fn preview_bar(ui: &mut egui::Ui, warmth: f32, max_luminance: f32, active: bool) {
    let preview = apply_night_rgb([1.0, 1.0, 1.0], warmth, max_luminance);
    let swatch_color = Color32::from_rgb(
        (preview[0] * 255.0).round() as u8,
        (preview[1] * 255.0).round() as u8,
        (preview[2] * 255.0).round() as u8,
    );
    ui.horizontal_wrapped(|ui| {
        let (rect, resp) = ui.allocate_exact_size(egui::vec2(28.0, 14.0), egui::Sense::hover());
        ui.painter().rect(
            rect,
            egui::CornerRadius::same(3),
            swatch_color,
            egui::Stroke::new(1.0, theme::LINE),
            egui::StrokeKind::Inside,
        );
        resp.on_hover_text("Preview of peak white after warm-amber shift and brightness ceiling.");

        let summary = if active {
            format!(
                "Active: {:.0}% warm amber, {:.0}% max brightness ceiling",
                warmth * 100.0,
                max_luminance * 100.0
            )
        } else {
            format!(
                "Preview when on: {:.0}% warm amber, {:.0}% max brightness ceiling",
                warmth * 100.0,
                max_luminance * 100.0
            )
        };
        ui.label(RichText::new(summary).weak().small());
    });
}

fn schedule_section(ui: &mut egui::Ui, editor: &mut Editor) {
    let cfg = editor.project.night_mode.sanitised();
    let mut sched = cfg.schedule_enabled;
    if theme::toggle(ui, &mut sched, "Follow evening schedule")
        .on_hover_text(
            "Automatically ramp into warm amber at your evening hour and clear back out in the \
             morning.",
        )
        .changed()
    {
        editor.edit_night_mode("Toggle wind-down schedule", |c| c.schedule_enabled = sched);
    }

    egui::Grid::new("lumap-night-schedule-grid")
        .num_columns(2)
        .spacing(egui::vec2(12.0, 4.0))
        .show(ui, |ui| {
            let lbl = ui.label("Start hour");
            let mut start = cfg.start_hour;
            let r = ui
                .add(egui::DragValue::new(&mut start).range(0..=23).suffix(":00"))
                .labelled_by(lbl.id)
                .on_hover_text("Local hour when the warm-amber wind-down ramp begins.");
            if r.changed() {
                editor.edit_night_mode_live(false, |c| c.start_hour = start);
            }
            finish_drag(editor, &r);
            if r.drag_stopped() || r.lost_focus() {
                editor.keep_room_ambient();
            }
            ui.end_row();

            let lbl = ui.label("End hour");
            let mut end = cfg.end_hour;
            let r = ui
                .add(egui::DragValue::new(&mut end).range(0..=23).suffix(":00"))
                .labelled_by(lbl.id)
                .on_hover_text("Morning hour when wind-down smoothly clears back to daytime.");
            if r.changed() {
                editor.edit_night_mode_live(false, |c| c.end_hour = end);
            }
            finish_drag(editor, &r);
            if r.drag_stopped() || r.lost_focus() {
                editor.keep_room_ambient();
            }
            ui.end_row();

            let lbl = ui.label("Ramp time");
            let mut ramp = cfg.ramp_minutes;
            let r = ui
                .add(
                    egui::DragValue::new(&mut ramp)
                        .range(0..=180)
                        .suffix(" min"),
                )
                .labelled_by(lbl.id)
                .on_hover_text("Minutes over which the warm shift fades smoothly in and out.");
            if r.changed() {
                editor.edit_night_mode_live(false, |c| c.ramp_minutes = ramp);
            }
            finish_drag(editor, &r);
            if r.drag_stopped() || r.lost_focus() {
                editor.keep_room_ambient();
            }
            ui.end_row();

            let lbl = ui.label("Sleep after stillness");
            let mut sleep_min = cfg.sleep_after_minutes;
            let r = ui
                .add(
                    egui::DragValue::new(&mut sleep_min)
                        .range(0..=240)
                        .suffix(" min"),
                )
                .labelled_by(lbl.id)
                .on_hover_text(
                    "Minutes of stillness in the bedroom before walls settle smoothly to sleep \
                     blackout (0 turns auto-sleep off).",
                );
            if r.changed() {
                editor.edit_night_mode_live(false, |c| c.sleep_after_minutes = sleep_min);
            }
            finish_drag(editor, &r);
            if r.drag_stopped() || r.lost_focus() {
                editor.keep_room_ambient();
            }
            ui.end_row();
        });

    schedule_toggles(ui, editor, &cfg);
    ui.label(RichText::new("OSC: /ambient/night").weak().small());
}

fn schedule_toggles(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    cfg: &lumap_core::night::NightModeConfig,
) {
    let mut sliver = cfg.orientation_sliver;
    if theme::toggle(ui, &mut sliver, "Soft floor sliver when asleep")
        .on_hover_text(
            "Keep a tiny dim warm-amber strip near the floor edge while asleep instead of total \
             pitch black.",
        )
        .changed()
    {
        editor.edit_night_mode("Toggle orientation sliver", |c| {
            c.orientation_sliver = sliver;
        });
    }

    let mut wakes = cfg.movement_wakes_at_night;
    if theme::toggle(ui, &mut wakes, "Movement wakes the room at night")
        .on_hover_text(
            "When on, movement at night wakes only a dim bedside path light (never a full-light \
             greeting). Turning over in bed stays dark.",
        )
        .changed()
    {
        editor.edit_night_mode("Toggle movement wakes at night", |c| {
            c.movement_wakes_at_night = wakes;
        });
    }
}
