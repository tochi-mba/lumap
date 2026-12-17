//! Tuning, piece audio, sun-schedule, and add-piece drawer sections for the Ambient card.

use super::super::super::state::ambient::Put;
use super::super::super::Editor;
use super::super::Actions;
use super::ambient::choices;
use eframe::egui::{self, RichText};
use lumap_core::sun::{format_hour, part_hours, SunLocation, SunSchedule};

#[allow(clippy::too_many_lines)]
pub(super) fn ambient_tuning_section(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    a: &lumap_core::project::Ambient,
    today_sun: Option<lumap_core::sun::SunTimes>,
    actions: &mut Actions,
) {
    egui::Grid::new("lumap-ambient-settings")
        .num_columns(2)
        .spacing(egui::vec2(12.0, 4.0))
        .show(ui, |ui| {
            let label = ui.label("Comes back after");
            let mut after = a.after_seconds;
            let after_r = ui
                .add(
                    egui::DragValue::new(&mut after)
                        .range(0.0..=3600.0)
                        .speed(0.5)
                        .suffix(" s"),
                )
                .labelled_by(label.id);
            if after_r.changed() {
                editor.ambient_settings_live(false, |a| a.after_seconds = after);
            }
            super::super::finish_drag(editor, &after_r);
            ui.end_row();
            let label = ui.label("Fades in over");
            let mut fade = a.fade_seconds;
            let fade_r = ui
                .add(
                    egui::DragValue::new(&mut fade)
                        .range(0.0..=60.0)
                        .speed(0.1)
                        .suffix(" s"),
                )
                .labelled_by(label.id);
            if fade_r.changed() {
                editor.ambient_settings_live(false, |a| a.fade_seconds = fade);
            }
            super::super::finish_drag(editor, &fade_r);
            ui.end_row();
            let label = ui.label("Scene brightness");
            let mut level = a.level;
            let lvl_r = ui
                .add(egui::Slider::new(&mut level, 0.0..=1.0).show_value(false))
                .labelled_by(label.id);
            if lvl_r.changed() {
                editor.edit_ambient_live(false, |p| p.ambient.level = level);
            }
            super::super::finish_drag(editor, &lvl_r);
            ui.end_row();
            let label = ui.label("Ambient sound level");
            let mut sound_level = a.sound_level;
            let snd_r = ui
                .add(egui::Slider::new(&mut sound_level, 0.0..=1.0).show_value(false))
                .labelled_by(label.id)
                .on_hover_text(
                    "How loud the pieces' sounds are. Each is heard from where it is on the wall, \
                     quieter and duller the farther away it is.",
                );
            if snd_r.changed() {
                editor.edit_ambient_live(false, |p| p.ambient.sound_level = sound_level);
            }
            super::super::finish_drag(editor, &snd_r);
            ui.end_row();
            ui.label("Style pack");
            let current_pack = a.style_pack;
            let mut next_pack = current_pack;
            egui::ComboBox::from_id_salt("lumap-ambient-style-pack")
                .selected_text(current_pack.map_or("Default", |sp| sp.label()))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut next_pack, None, "Default");
                    for sp in lumap_core::style_pack::StylePack::ALL {
                        ui.selectable_value(&mut next_pack, Some(sp), sp.label());
                    }
                })
                .response
                .widget_info(|| {
                    let mut info = egui::WidgetInfo::labeled(
                        egui::accesskit::Role::ComboBox,
                        true,
                        "Style pack",
                    );
                    info.current_text_value =
                        Some(current_pack.map_or("Default", |sp| sp.label()).to_string());
                    info
                });
            if next_pack != current_pack {
                editor.ambient_settings(|am| am.style_pack = next_pack);
            }
            ui.end_row();
        });
    let mut sound = a.sound;
    if ui
        .checkbox(&mut sound, "Hear the ambient sounds")
        .on_hover_text("Mute or hear every piece's sound, live too (M).")
        .changed()
    {
        editor.ambient_settings(|a| a.sound = sound);
    }
    let mut adapt_light = a.adapt_to_room_light;
    if ui
        .checkbox(&mut adapt_light, "Adapt to room light")
        .on_hover_text(
            "Boost contrast & stroke thickness in bright rooms; soften and warm glare after dark",
        )
        .changed()
    {
        editor.ambient_settings(|a| a.adapt_to_room_light = adapt_light);
    }
    if let Some(reading) = editor.room_light {
        ui.label(
            RichText::new(format!(
                "Room light: {:.0}% ({})",
                reading.luma * 100.0,
                reading.source.label()
            ))
            .weak()
            .small(),
        );
    }
    position_check_switch(ui, editor, a.check_position);
    ui.horizontal_wrapped(|ui| {
        let mut held = editor.ambient.held();
        if ui
            .toggle_value(&mut held, "Keep the scene off")
            .on_hover_text("Keep the ambient scene off even when the room is quiet")
            .changed()
        {
            let t = editor.sources.time();
            editor.ambient.hold(held, t);
        }
        let mut preview = editor.preview_hour.is_some();
        if ui
            .checkbox(&mut preview, "Preview an hour")
            .on_hover_text(
                "See the scene at another hour in the picture here. The wall, the automations and \
                 the room lamp keep the real time.",
            )
            .changed()
        {
            editor.preview_hour = preview.then_some(12.0);
        }
        if let Some(mut hour) = editor.preview_hour {
            let lbl = ui.label("Hour");
            if ui
                .add(
                    egui::Slider::new(&mut hour, 0.0..=24.0)
                        .fixed_decimals(1)
                        .suffix(" h"),
                )
                .labelled_by(lbl.id)
                .changed()
            {
                editor.preview_hour = Some(hour);
            }
            ui.weak("Only on this screen");
        }
        if !a.pieces.is_empty()
            && ui
                .button("Check legibility")
                .on_hover_text(
                    "Look for pieces whose edges spill past their surface, text that is too \
                     small or too blurry to read, and light smeared over ledges.",
                )
                .clicked()
        {
            actions.ambient_lint_all = true;
        }
    });
    ui.add_space(4.0);
    sun_schedule_row(ui, editor, a, today_sun);
}

/// The switch for the position checks lumap starts by itself, and why it waits now.
fn position_check_switch(ui: &mut egui::Ui, editor: &mut Editor, on: bool) {
    let mut wanted = on;
    if ui
        .checkbox(&mut wanted, "Check that the projector has not moved")
        .on_hover_text(
            "About every ten minutes lumap lights the whole wall white, then black, for a few \
             seconds, and the camera looks whether the picture still lands where it was scanned. \
             A small slide is put right, a big one is asked about. It never does it while the \
             wall is blacked out, the room rests, or between 23:00 and 5:00.",
        )
        .changed()
    {
        editor.ambient_settings(|a| a.check_position = wanted);
        editor.keep_room_ambient();
    }
    if let Some(why) = editor.check_waits().filter(|_| wanted) {
        let line = if let Some(hour) = editor.next_check_hour() {
            let minutes = (hour * 60.0).round() as u32 % 1440;
            let (h, m) = (minutes / 60, minutes % 60);
            format!("No check now: {why}. Next one: about {h}:{m:02}.")
        } else {
            format!("No check now: {why}.")
        };
        ui.label(RichText::new(line).weak().small());
    }
}

pub(super) enum SoundEdit {
    Unchanged,
    Cleared,
    Set(lumap_core::project::ambient_sound::PieceSound),
}

pub(super) fn piece_sound_drawer(
    ui: &mut egui::Ui,
    piece: &lumap_core::project::Piece,
    actions: &mut Actions,
) -> SoundEdit {
    let mut updated = SoundEdit::Unchanged;
    ui.indent(("ambient-sound-indent", &piece.id), |ui| {
        ui.horizontal_wrapped(|ui| {
            let file_label = piece.sound.as_ref().map_or_else(
                || "No sound attached".to_string(),
                |s| {
                    s.path
                        .file_name()
                        .map_or_else(|| s.path.display().to_string(), |n| n.to_string_lossy().into_owned())
                },
            );
            ui.label(RichText::new(file_label).weak().small());
            if ui.small_button("Pick sound…").clicked() {
                actions.ambient_sound_pick = Some(piece.id.clone());
            }
            if piece.sound.is_some() {
                if ui
                    .small_button("Listen")
                    .on_hover_text("Play this piece's sound once")
                    .clicked()
                {
                    actions.ambient_sound_preview = Some(piece.id.clone());
                }
                if ui.small_button("Clear").clicked() {
                    updated = SoundEdit::Cleared;
                }
            }
        });
        if let Some(sound) = &piece.sound {
            let mut next = sound.clone();
            let mut changed = false;
            egui::Grid::new(("ambient-sound-grid", &piece.id))
                .num_columns(2)
                .spacing(egui::vec2(8.0, 4.0))
                .show(ui, |ui| {
                    let lvl_lbl = ui.label("Level");
                    changed |= ui
                        .add(egui::Slider::new(&mut next.level, 0.0..=1.0).show_value(true))
                        .labelled_by(lvl_lbl.id)
                        .changed();
                    ui.end_row();
                    let depth_lbl = ui.label("Near to far");
                    changed |= ui
                        .add(
                            egui::Slider::new(&mut next.depth, 0.0..=1.0)
                                .text("far")
                                .show_value(true),
                        )
                        .labelled_by(depth_lbl.id)
                        .on_hover_text("0 = bright on the near wall, 1 = quieter and muffled far down the hallway")
                        .changed();
                    ui.end_row();
                    ui.label("Track");
                    ui.horizontal_wrapped(|ui| {
                        let tr = next.track.as_ref().map_or_else(
                            || "Fixed on surface".to_string(),
                            |p| {
                                p.file_name().map_or_else(
                                    || p.display().to_string(),
                                    |n| n.to_string_lossy().into_owned(),
                                )
                            },
                        );
                        ui.label(RichText::new(tr).weak().small());
                        if ui.small_button("Pick track…").clicked() {
                            actions.ambient_track_pick = Some(piece.id.clone());
                        }
                        if next.track.is_some() && ui.small_button("×").clicked() {
                            next.track = None;
                            changed = true;
                        }
                    });
                    ui.end_row();
                });
            if changed {
                updated = SoundEdit::Set(next);
            }
        }
    });
    updated
}

#[allow(clippy::too_many_lines)]
pub(super) fn sun_schedule_row(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    a: &lumap_core::project::Ambient,
    today_sun: Option<lumap_core::sun::SunTimes>,
) {
    ui.horizontal_wrapped(|ui| {
        ui.label("Day parts");
        let mut schedule = a.sun_schedule;
        egui::ComboBox::from_id_salt("lumap-ambient-sun-schedule")
            .selected_text(schedule.label())
            .width(130.0)
            .show_ui(ui, |ui| {
                ui.selectable_value(
                    &mut schedule,
                    SunSchedule::Fixed,
                    SunSchedule::Fixed.label(),
                );
                ui.selectable_value(
                    &mut schedule,
                    SunSchedule::Solar,
                    SunSchedule::Solar.label(),
                );
            })
            .response
            .on_hover_text(
                "Fixed hours always switch at 5:00/18:00/20:00. Follow real sun moves Dawn, \
                 Golden hour, Dusk, and Night with today's local sunrise and sunset.",
            );
        if schedule != a.sun_schedule {
            editor.ambient_settings(|amb| {
                amb.sun_schedule = schedule;
                if schedule == SunSchedule::Solar && amb.location.is_none() {
                    let off = lumap_sources::live_input::localtime::utc_offset();
                    amb.location = Some(SunLocation::from_utc_offset(off));
                }
            });
        }
    });
    if a.sun_schedule != SunSchedule::Solar {
        return;
    }
    let off = lumap_sources::live_input::localtime::utc_offset();
    let mut loc = a
        .location
        .unwrap_or_else(|| SunLocation::from_utc_offset(off));
    let mut changed = false;
    ui.horizontal_wrapped(|ui| {
        let lat_lbl = ui.label("Lat");
        changed |= ui
            .add(
                egui::DragValue::new(&mut loc.latitude)
                    .range(-90.0..=90.0)
                    .speed(0.1)
                    .fixed_decimals(2)
                    .suffix("°"),
            )
            .labelled_by(lat_lbl.id)
            .changed();
        let lon_lbl = ui.label("Lon");
        changed |= ui
            .add(
                egui::DragValue::new(&mut loc.longitude)
                    .range(-180.0..=180.0)
                    .speed(0.1)
                    .fixed_decimals(2)
                    .suffix("°"),
            )
            .labelled_by(lon_lbl.id)
            .changed();
        if ui
            .small_button("Guess from timezone")
            .on_hover_text(
                "Sets a mid-latitude longitude estimate from this computer's UTC offset.",
            )
            .clicked()
        {
            loc = SunLocation::from_utc_offset(off);
            changed = true;
        }
    });
    if changed {
        editor.ambient_settings(|amb| amb.location = Some(loc));
    }
    if let Some(sun) = today_sun {
        let parts = a.effective_day_parts(Some(sun));
        if let (Some(golden), Some(dusk)) =
            (part_hours(&parts, "golden"), part_hours(&parts, "dusk"))
        {
            ui.label(
                RichText::new(format!(
                    "Today's sun: sunrise {} · golden {}-{} · sunset {} (dusk until {})",
                    format_hour(sun.sunrise),
                    format_hour(golden.from),
                    format_hour(golden.until),
                    format_hour(sun.sunset),
                    format_hour(dusk.until),
                ))
                .weak()
                .small(),
            );
        }
    } else {
        ui.label(
            RichText::new("Midnight sun or polar night today - falling back to fixed clock hours.")
                .weak()
                .small(),
        );
    }
}

/// "Add to a surface": a surface, what to show, and the button.
pub(super) fn add_row(ui: &mut egui::Ui, editor: &mut Editor) {
    let surfaces: Vec<String> = editor
        .project
        .surfaces
        .iter()
        .map(|s| s.id.clone())
        .collect();
    if surfaces.is_empty() {
        ui.label(
            RichText::new("Map a surface first: ambient pieces sit on mapped surfaces.")
                .weak()
                .small(),
        );
        return;
    }
    let all = choices(editor);
    let key = ui.scope_id().with("lumap-ambient-add");
    let (mut surface, mut what): (String, usize) = ui.data(|d| d.get_temp(key)).unwrap_or_default();
    if !surfaces.contains(&surface) {
        surface.clone_from(&surfaces[0]);
    }
    what = what.min(all.len().saturating_sub(1));
    ui.horizontal_wrapped(|ui| {
        egui::ComboBox::from_label("Ambient surface")
            .selected_text(surface.clone())
            .show_ui(ui, |ui| {
                for s in &surfaces {
                    ui.selectable_value(&mut surface, s.clone(), s);
                }
            });
        egui::ComboBox::from_label("Ambient content")
            .selected_text(all[what].0.clone())
            .show_ui(ui, |ui| {
                for (i, (name, _)) in all.iter().enumerate() {
                    ui.selectable_value(&mut what, i, name);
                }
            });
    });
    if ui
        .button("Add to ambient")
        .on_hover_text("Adds one piece. Everything already in the ambient scene stays as it is.")
        .clicked()
    {
        let put = Put {
            id: String::new(),
            surface: surface.clone(),
            content: all[what].1.clone(),
            opacity: None,
            blend: None,
            hours: None,
            sound: None,
        };
        if let Err(why) = editor.ambient_put(put) {
            editor.status = why;
        }
    }
    ui.data_mut(|d| d.insert_temp(key, (surface, what)));
}
