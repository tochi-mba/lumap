//! Follower slots and per-zone layout overrides on the Ambient card.

use crate::editor::panels::finish_drag;
use crate::editor::state::ambient::FollowerRemoteStatus;
use crate::editor::Editor;
use crate::theme::{self, PillTone};
use eframe::egui::{self, RichText};
use lumap_core::companion::COMPANION_SOURCE_ID;
use lumap_core::follower::{
    FollowerSlot, ZoneOverride, ZonePreset, MAX_TRANSITION_MS, MIN_TRANSITION_MS,
};
use lumap_core::project::OWN_SOURCE;

/// Follower screens card: compact 1-line header when 0 slots exist, expanding cleanly with
/// slots and progressive `Follower fine tuning`.
pub(super) fn card(ui: &mut egui::Ui, editor: &mut Editor) {
    let has_surfaces = !editor.project.surfaces.is_empty();
    theme::card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        if !has_surfaces {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Follower screens").strong());
                ui.label(RichText::new("Map a wall in Design first.").weak().small());
            });
            return;
        }

        header_actions(ui, editor);

        let statuses = editor.follower_statuses();
        if statuses.is_empty() {
            ui.label(
                RichText::new(
                    "Let a screen or companion glide smoothly onto whichever wall you are near.",
                )
                .weak()
                .small(),
            );
            return;
        }

        for status in &statuses {
            slot_row(ui, editor, status);
        }

        egui::CollapsingHeader::new("Follower fine tuning")
            .default_open(false)
            .show(ui, |ui| {
                fine_tuning(ui, editor);
                ui.add_space(6.0);
                zone_overrides_section(ui, editor);
            });
    });
}

fn header_actions(ui: &mut egui::Ui, editor: &mut Editor) {
    let any_pinned = editor.any_follower_pinned();
    let has_slots = !editor.project.followers.slots.is_empty();
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new("Follower screens").strong());
        if ui
            .small_button("Add Follower")
            .on_hover_text(
                "Create a screen slot that smoothly glides onto whichever wall you are near, \
                 without needing zone rules.",
            )
            .clicked()
        {
            let default_source = editor
                .project
                .sources
                .iter()
                .find(|s| !s.id.starts_with(OWN_SOURCE))
                .map_or(COMPANION_SOURCE_ID, |s| s.id.as_str())
                .to_string();
            let _ = editor.add_follower_slot("", &default_source);
        }

        if has_slots {
            let pill_label = if any_pinned {
                "Pinned here"
            } else {
                "Following"
            };
            let tone = if any_pinned {
                PillTone::Warning
            } else {
                PillTone::Signal
            };
            let tip = if any_pinned {
                "All followers are locked in place so rolling over or glancing aside will not \
                 move them. Click to resume following."
            } else {
                "Followers glide smoothly as you move. Click Pin here to lock every slot on its \
                 current wall."
            };
            if theme::interactive_pill(ui, pill_label, tone)
                .on_hover_text(tip)
                .clicked()
            {
                if any_pinned {
                    editor.unpin_all_followers();
                } else {
                    editor.pin_all_followers_here();
                }
            }
        }
    });
}

fn slot_row(ui: &mut egui::Ui, editor: &mut Editor, status: &FollowerRemoteStatus) {
    let Some(slot) = editor.project.followers.slot(&status.id).cloned() else {
        return;
    };
    theme::card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            let title = if slot.name.trim().is_empty() {
                slot.id.as_str()
            } else {
                slot.name.as_str()
            };
            ui.label(RichText::new(title).strong());

            let (wall_text, tone) = match (&status.pinned_surface, &status.current_surface) {
                (Some(w), _) => (format!("Pinned on {w}"), PillTone::Warning),
                (None, Some(w)) => (format!("On {w}"), PillTone::Signal),
                (None, None) => ("Waiting for wall".to_string(), PillTone::Neutral),
            };
            theme::pill_tone(ui, &wall_text, tone)
                .on_hover_text("Shows which wall this follower slot is currently projected onto.");

            let mut pinned = status.pinned;
            let pin_r = theme::toggle(ui, &mut pinned, "Pin here")
                .on_hover_text("Keep this follower locked on its current wall even if you move.");
            let pin_r = theme::named(pin_r, &format!("Pin here {}", slot.id));
            if pin_r.changed() {
                if pinned {
                    editor.pin_follower_slot(&slot.id, None);
                } else {
                    editor.unpin_follower_slot(&slot.id);
                }
            }

            let remove_label = format!("Remove follower {}", slot.id);
            let rm_r = theme::named(
                theme::danger_button(ui, "Remove")
                    .on_hover_text("Remove this follower slot (undoable)."),
                &remove_label,
            );
            if rm_r.clicked() {
                editor.remove_follower_slot(&slot.id);
            }
        });

        ui.add_space(2.0);
        slot_controls_row(ui, editor, &slot);
    });
}

fn slot_controls_row(ui: &mut egui::Ui, editor: &mut Editor, slot: &FollowerSlot) {
    let source_choices: Vec<(String, String)> =
        std::iter::once((COMPANION_SOURCE_ID.to_string(), "Companion".to_string()))
            .chain(
                editor
                    .project
                    .sources
                    .iter()
                    .filter(|s| !s.id.starts_with(OWN_SOURCE))
                    .map(|s| (s.id.clone(), s.id.clone())),
            )
            .collect();

    let current_label = source_choices
        .iter()
        .find(|(id, _)| id == &slot.source)
        .map_or_else(|| slot.source.clone(), |(_, lbl)| lbl.clone());

    ui.horizontal_wrapped(|ui| {
        let lbl = ui.label("Shows");
        let mut next_source = slot.source.clone();
        let combo = egui::ComboBox::from_id_salt(format!("lumap-follower-src-{}", slot.id))
            .selected_text(&current_label)
            .show_ui(ui, |ui| {
                for (id, label) in &source_choices {
                    ui.selectable_value(&mut next_source, id.clone(), label);
                }
            });
        combo.response.widget_info({
            let name = format!("Follower {} source", slot.id);
            let val = current_label.clone();
            move || {
                let mut info = egui::WidgetInfo::labeled(egui::Role::ComboBox, true, name.clone());
                info.current_text_value = Some(val.clone());
                info
            }
        });
        combo
            .response
            .labelled_by(lbl.id)
            .on_hover_text("Choose which screen, video, or companion moves with this slot.");

        if next_source != slot.source {
            let sid = slot.id.clone();
            editor.edit_followers("Change follower source", move |cfg| {
                if let Some(s) = cfg.slot_mut(&sid) {
                    s.source = next_source;
                }
            });
        }
    });
}

fn fine_tuning(ui: &mut egui::Ui, editor: &mut Editor) {
    let cfg = editor.project.followers.sanitised();
    egui::Grid::new("lumap-follower-tuning")
        .num_columns(2)
        .spacing(egui::vec2(12.0, 4.0))
        .show(ui, |ui| {
            let lbl = ui.label("Crossfade speed");
            let mut ms = cfg.transition_ms;
            let r = ui
                .add(
                    egui::Slider::new(&mut ms, MIN_TRANSITION_MS..=MAX_TRANSITION_MS)
                        .suffix(" ms"),
                )
                .labelled_by(lbl.id)
                .on_hover_text("How smoothly a follower crossfades from one wall to another.");
            if r.changed() {
                editor.edit_followers_live(false, |c| c.transition_ms = ms);
            }
            finish_drag(editor, &r);
            if r.drag_stopped() || r.lost_focus() {
                editor.keep_room_ambient();
            }
            ui.end_row();

            let lbl = ui.label("Stay before switching");
            let mut dwell = cfg.dwell_ms;
            let r = ui
                .add(egui::DragValue::new(&mut dwell).range(0..=5000).speed(25.0).suffix(" ms"))
                .labelled_by(lbl.id)
                .on_hover_text(
                    "Wait this long inside a new spot before moving the screen, so quick glances \
                     or walking past do not pull it away.",
                );
            if r.changed() {
                editor.edit_followers_live(false, |c| c.dwell_ms = dwell);
            }
            finish_drag(editor, &r);
            if r.drag_stopped() || r.lost_focus() {
                editor.keep_room_ambient();
            }
            ui.end_row();

            let lbl = ui.label("Switch margin");
            let mut hyst_pct = cfg.hysteresis * 100.0;
            let r = ui
                .add(
                    egui::DragValue::new(&mut hyst_pct)
                        .range(0.0..=50.0)
                        .speed(1.0)
                        .suffix(" %"),
                )
                .labelled_by(lbl.id)
                .on_hover_text(
                    "Extra closeness needed before leaving the current wall, preventing back-and-forth \
                     flicker near the middle of the room.",
                );
            if r.changed() {
                editor.edit_followers_live(false, |c| c.hysteresis = hyst_pct / 100.0);
            }
            finish_drag(editor, &r);
            if r.drag_stopped() || r.lost_focus() {
                editor.keep_room_ambient();
            }
            ui.end_row();
        });
}

fn zone_overrides_section(ui: &mut egui::Ui, editor: &mut Editor) {
    ui.label(RichText::new("Room zone presets").strong());
    let first_wall = editor
        .project
        .surfaces
        .first()
        .map(|s| s.id.clone())
        .unwrap_or_default();

    ui.horizontal_wrapped(|ui| {
        for preset in ZonePreset::ALL {
            let active = editor.follower_active_zone().as_deref() == Some(preset.zone_id());
            if theme::choice(ui, active, format!("{} preset", preset.label()))
                .on_hover_text(preset.hint())
                .clicked()
            {
                if editor
                    .project
                    .followers
                    .zone_override(preset.zone_id())
                    .is_none()
                {
                    editor.apply_zone_preset(preset, &first_wall, Vec::new());
                }
                let now = editor.sources.time();
                editor.enter_follower_zone(preset.zone_id(), now);
            }
        }
        if editor.follower_active_zone().is_some()
            && ui
                .add(egui::Button::new("Return to follow-me").min_size(egui::vec2(24.0, 24.0)))
                .on_hover_text("Leave the active zone layout and resume open follow-me mode.")
                .clicked()
        {
            let now = editor.sources.time();
            editor.leave_follower_zone(now);
        }
    });

    let overrides = editor.project.followers.zone_overrides.clone();
    if overrides.is_empty() {
        ui.label(
            RichText::new("No zone overrides yet -- followers roam across every mapped wall.")
                .weak()
                .small(),
        );
        return;
    }

    for ov in &overrides {
        zone_override_row(ui, editor, ov);
    }
}

fn zone_override_row(ui: &mut egui::Ui, editor: &mut Editor, ov: &ZoneOverride) {
    let surface_ids: Vec<String> = editor
        .project
        .surfaces
        .iter()
        .map(|s| s.id.clone())
        .collect();
    let slots = editor.project.followers.slots.clone();
    theme::card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(format!("Zone: {}", ov.zone_id)).strong());
            let rm_label = format!("Remove zone rule {}", ov.zone_id);
            let rm_r = theme::named(
                theme::danger_button(ui, "Remove")
                    .on_hover_text("Delete this zone layout override."),
                &rm_label,
            );
            if rm_r.clicked() {
                editor.remove_zone_override(&ov.zone_id);
            }
        });

        for slot in &slots {
            let current = ov.pin_followers.get(&slot.id).cloned();
            let mut next = current.clone();
            let selected = current.as_deref().unwrap_or("Follow freely").to_string();
            ui.horizontal_wrapped(|ui| {
                let lbl = ui.label(format!("Snap {}", slot.id));
                let combo_label = format!("Snap {} in {}", slot.id, ov.zone_id);
                let combo = egui::ComboBox::from_id_salt(format!(
                    "lumap-zone-pin-{}-{}",
                    ov.zone_id, slot.id
                ))
                .selected_text(&selected)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut next, None, "Follow freely");
                    for sid in &surface_ids {
                        ui.selectable_value(&mut next, Some(sid.clone()), sid);
                    }
                });
                let resp = combo
                    .response
                    .labelled_by(lbl.id)
                    .on_hover_text("Wall this follower snaps to when inside this zone.");
                resp.widget_info({
                    let name = combo_label.clone();
                    let val = selected.clone();
                    move || {
                        let mut info =
                            egui::WidgetInfo::labeled(egui::Role::ComboBox, true, name.clone());
                        info.current_text_value = Some(val.clone());
                        info
                    }
                });
                if next != current {
                    let zid = ov.zone_id.clone();
                    let sid = slot.id.clone();
                    editor.edit_followers("Set zone follower pin", move |cfg| {
                        if let Some(z) = cfg.zone_override_mut(&zid) {
                            match next {
                                Some(w) => {
                                    z.pin_followers.insert(sid, w);
                                }
                                None => {
                                    z.pin_followers.remove(&sid);
                                }
                            }
                        }
                    });
                }
            });
        }
    });
}
