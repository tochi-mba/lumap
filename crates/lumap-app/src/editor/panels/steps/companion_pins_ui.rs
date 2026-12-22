//! UI for wall-anchored Spatial Memory Pins inside the Companion Studio.

use super::super::super::Editor;
use crate::theme::{self, PillTone};
use eframe::egui::{self, RichText, Vec2};
use std::time::{SystemTime, UNIX_EPOCH};

const PIN_HIT_MIN: Vec2 = Vec2::new(18.0, 18.0);

fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Renders the Memory Pins creator, active wall notes list, and advanced options drawer.
pub(super) fn pins_section(ui: &mut egui::Ui, editor: &mut Editor) {
    ui.add_space(6.0);
    theme::section_header(ui, "Memory Pins");
    ui.label(
        RichText::new(
            "Anchor sticky notes, reminders, or countdown timers to any mapped wall; lumap \
             nudges them clear of switches, shadows, and clutter.",
        )
        .weak()
        .small(),
    );
    ui.add_space(4.0);

    add_pin_form(ui, editor);
    ui.add_space(6.0);
    active_pins_list(ui, editor);
    pin_options_drawer(ui, editor);
}

fn add_pin_form(ui: &mut egui::Ui, editor: &mut Editor) {
    let surface_ids: Vec<String> = editor
        .project
        .surfaces
        .iter()
        .map(|s| s.id.clone())
        .collect();
    if surface_ids.is_empty() {
        theme::notice(
            ui,
            "Map at least one surface in Rig or Design before placing Memory Pins.",
            theme::Notice::Careful,
        );
        return;
    }

    let text_key = ui.make_persistent_id("lumap-pin-draft-text");
    let surf_key = ui.make_persistent_id("lumap-pin-draft-surface");
    let zone_key = ui.make_persistent_id("lumap-pin-draft-zone");
    let mins_key = ui.make_persistent_id("lumap-pin-draft-timer-mins");
    let err_key = ui.make_persistent_id("lumap-pin-draft-err");

    let mut note: String = ui.data(|d| d.get_temp(text_key)).unwrap_or_default();
    let mut surface: String = ui
        .data(|d| d.get_temp(surf_key))
        .unwrap_or_else(|| surface_ids[0].clone());
    if !surface_ids.contains(&surface) {
        surface.clone_from(&surface_ids[0]);
    }
    let mut zone: String = ui.data(|d| d.get_temp(zone_key)).unwrap_or_default();
    let mut timer_mins: u32 = ui.data(|d| d.get_temp(mins_key)).unwrap_or(0);
    let mut error_msg: Option<String> = ui.data(|d| d.get_temp(err_key));

    pin_draft_fields(
        ui,
        editor,
        &surface_ids,
        &mut note,
        &mut surface,
        &mut zone,
        &mut timer_mins,
        &mut error_msg,
    );

    if let Some(msg) = &error_msg {
        let tone = if msg.starts_with("Nudged") {
            theme::Notice::Done
        } else {
            theme::Notice::Wrong
        };
        theme::notice(ui, msg, tone);
    }

    ui.data_mut(|d| {
        d.insert_temp(text_key, note);
        d.insert_temp(surf_key, surface);
        d.insert_temp(zone_key, zone);
        d.insert_temp(mins_key, timer_mins);
        if let Some(msg) = error_msg {
            d.insert_temp(err_key, msg);
        } else {
            d.remove::<String>(err_key);
        }
    });
}

#[allow(clippy::too_many_arguments)]
fn pin_draft_fields(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    surface_ids: &[String],
    note: &mut String,
    surface: &mut String,
    zone: &mut String,
    timer_mins: &mut u32,
    error_msg: &mut Option<String>,
) {
    ui.horizontal_wrapped(|ui| {
        let note_lbl = ui.label("Note");
        let note_r = ui
            .add(
                egui::TextEdit::singleline(note)
                    .hint_text("Grab keys / umbrella")
                    .desired_width(170.0),
            )
            .labelled_by(note_lbl.id);
        let enter = note_r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));

        egui::ComboBox::from_label("Wall surface")
            .selected_text(surface.clone())
            .width(115.0)
            .show_ui(ui, |ui| {
                for sid in surface_ids {
                    ui.selectable_value(surface, sid.clone(), sid.as_str());
                }
            });

        let zone_lbl = ui.label("Wake in zone");
        ui.add(
            egui::TextEdit::singleline(zone)
                .hint_text("optional zone")
                .desired_width(105.0),
        )
        .labelled_by(zone_lbl.id);

        let timer_lbl = ui.label("Timer");
        ui.add(
            egui::DragValue::new(timer_mins)
                .range(0..=1440)
                .speed(1.0)
                .suffix(" min"),
        )
        .labelled_by(timer_lbl.id)
        .on_hover_text("Optional countdown timer in minutes (0 = no timer)");

        let can_place = !note.trim().is_empty();
        let place_btn = theme::primary_button_enabled(
            ui,
            can_place,
            "Leave a note on a wall",
            "Type a short note or reminder first",
        );
        if (place_btn.clicked() || enter) && can_place {
            let due = (*timer_mins > 0).then(|| now_unix_secs() + u64::from(*timer_mins) * 60);
            let zone_opt = (!zone.trim().is_empty()).then(|| zone.trim().to_string());
            match editor.add_memory_pin(surface, [0.5, 0.5], note, zone_opt, due, None) {
                Ok(placed) => {
                    note.clear();
                    *timer_mins = 0;
                    *error_msg = placed.reason.map(|why| format!("Nudged clear of {why}"));
                }
                Err(why) => {
                    *error_msg = Some(why);
                }
            }
        }
    });
}

fn active_pins_list(ui: &mut egui::Ui, editor: &mut Editor) {
    let pins = editor.list_memory_pins(false);
    if pins.is_empty() {
        theme::empty_state(
            ui,
            "No active memory pins",
            "Pin a reminder beside the front door or a TODO list at your desk",
        );
        return;
    }

    let now = now_unix_secs();
    let mut dismiss_id: Option<String> = None;
    let mut point_target: Option<(String, [f32; 2], String)> = None;

    for view in &pins {
        let p = &view.pin;
        ui.push_id(&p.id, |ui| {
            theme::card_frame().show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(&p.text).strong());
                    theme::pill_tone(ui, &p.surface_id, PillTone::Neutral);

                    if let Some(z) = p.zone.as_deref().filter(|z| !z.trim().is_empty()) {
                        let (label, tone) = if view.zone_active {
                            (format!("Wake in zone: {z} (awake)"), PillTone::Signal)
                        } else {
                            (format!("Wake in zone: {z} (dimmed)"), PillTone::Neutral)
                        };
                        theme::pill_tone(ui, &label, tone);
                    }
                    if let Some(cd) = p.format_countdown(now) {
                        let tone = if view.due {
                            PillTone::Live
                        } else {
                            PillTone::Warning
                        };
                        theme::pill_tone(ui, &format!("Timer: {cd}"), tone);
                    }
                    if let Some(why) = &p.nudged_reason {
                        theme::pill_tone(ui, &format!("Nudged clear of {why}"), PillTone::Warning);
                    }

                    let point_btn =
                        ui.add(egui::Button::new("Point").small().min_size(PIN_HIT_MIN));
                    point_btn.widget_info(|| {
                        egui::WidgetInfo::labeled(
                            egui::Role::Button,
                            true,
                            format!("Point at pin {}", p.id),
                        )
                    });
                    if point_btn.clicked() {
                        if let Some(surf) = editor.project.surface(&p.surface_id) {
                            let pt = surf.warp.uv_to_output(lumap_core::geom::Vec2::new(
                                f64::from(p.anchor[0]),
                                f64::from(p.anchor[1]),
                            ));
                            point_target = Some((
                                surf.output.clone(),
                                [pt.x as f32, pt.y as f32],
                                p.text.clone(),
                            ));
                        }
                    }

                    let dismiss_btn = ui
                        .add(egui::Button::new("Dismiss").small().min_size(PIN_HIT_MIN))
                        .on_hover_text("Dismiss this note (undoable)");
                    dismiss_btn.widget_info(|| {
                        egui::WidgetInfo::labeled(
                            egui::Role::Button,
                            true,
                            format!("Dismiss pin {}", p.id),
                        )
                    });
                    if dismiss_btn.clicked() {
                        dismiss_id = Some(p.id.clone());
                    }
                });
            });
        });
    }

    if let Some((proj, pt, label)) = point_target {
        editor.point_companion_to(&proj, pt, label);
    }
    if let Some(id) = dismiss_id {
        editor.dismiss_memory_pin(&id);
    }
}

fn pin_options_drawer(ui: &mut egui::Ui, editor: &mut Editor) {
    let archived: Vec<_> = editor
        .list_memory_pins(true)
        .into_iter()
        .filter(|v| v.pin.dismissed)
        .collect();
    egui::CollapsingHeader::new("Memory pin options")
        .id_salt("lumap-memory-pin-options")
        .default_open(false)
        .show(ui, |ui| {
            let mut hide_show = editor.project.memory_pins.hide_during_show;
            if ui
                .checkbox(&mut hide_show, "Hide pins while a show runs")
                .on_hover_text("Automatically hides wall notes while a cue show is active")
                .changed()
            {
                editor.set_memory_pins_hide_during_show(hide_show);
            }
            if !archived.is_empty() {
                ui.add_space(4.0);
                ui.label(RichText::new("Dismissed pins").small().weak());
                let mut restore_id: Option<String> = None;
                let mut remove_id: Option<String> = None;
                for v in &archived {
                    let p = &v.pin;
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(format!("{} ({})", p.text, p.surface_id)).small());
                        let r_btn =
                            ui.add(egui::Button::new("Restore").small().min_size(PIN_HIT_MIN));
                        r_btn.widget_info(|| {
                            egui::WidgetInfo::labeled(
                                egui::Role::Button,
                                true,
                                format!("Restore pin {}", p.id),
                            )
                        });
                        if r_btn.clicked() {
                            restore_id = Some(p.id.clone());
                        }
                        let del_btn =
                            ui.add(crate::theme::danger("Remove").small().min_size(PIN_HIT_MIN));
                        del_btn.widget_info(|| {
                            egui::WidgetInfo::labeled(
                                egui::Role::Button,
                                true,
                                format!("Remove pin {}", p.id),
                            )
                        });
                        if del_btn.clicked() {
                            remove_id = Some(p.id.clone());
                        }
                    });
                }
                if let Some(id) = restore_id {
                    editor.restore_memory_pin(&id);
                }
                if let Some(id) = remove_id {
                    editor.remove_memory_pin(&id);
                }
            }
        });
}
