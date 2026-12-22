//! Inspectors for the built-in pet and the 3D illusion: pose, mood, path and size; shape,
//! viewpoint, place and spin.

use super::super::super::Editor;
use super::super::param_menu::{colour_menu, moved, param_menu, plain};
use super::super::{finish_drag, midi_learn_button};
use eframe::egui::{self, RichText};
use lumap_core::midimap::MidiMode;
use lumap_core::project::SourceKind;
use lumap_session::state::mote_mood::MoteSetBy;

/// The switch that lets the room's mood set Mote's pose and mood.
pub const FOLLOW_ROOM: &str = "Mote follows the room's mood";

/// Inspector controls for built-in [`SourceKind::Pet`] and [`SourceKind::Illusion`].
pub fn pet_or_illusion_controls(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    id: &str,
    kind: &SourceKind,
) {
    match kind {
        SourceKind::Pet(cfg) => pet_controls(ui, editor, id, cfg),
        SourceKind::Illusion(cfg) => illusion_controls(ui, editor, id, cfg),
        _ => {}
    }
}

fn pet_controls(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    id: &str,
    cfg: &lumap_core::pet::PetConfig,
) {
    use lumap_core::pet::{PetMood, PetPose};
    ui.separator();
    let mut next = cfg.clone();
    let mut changed = false;
    let mut discrete = false;
    let mut by_hand = false;
    egui::ComboBox::from_label("Pose")
        .selected_text(next.pose.label())
        .show_ui(ui, |ui| {
            for p in PetPose::ALL {
                let r = ui.selectable_value(&mut next.pose, p, p.label());
                by_hand |= r.clicked();
                if r.changed() {
                    changed = true;
                    discrete = true;
                }
            }
        });
    egui::ComboBox::from_label("Mood")
        .selected_text(next.mood.label())
        .show_ui(ui, |ui| {
            for m in PetMood::ALL {
                let r = ui.selectable_value(&mut next.mood, m, m.label());
                by_hand |= r.clicked();
                if r.changed() {
                    changed = true;
                    discrete = true;
                }
            }
        });
    follow_room(ui, editor, id, by_hand);
    let pos_r = ui
        .horizontal(|ui| {
            let r = ui.add(egui::Slider::new(&mut next.position, 0.0..=1.0).text("Path"));
            midi_learn_button(
                ui,
                editor,
                &format!("/source/{id}/position"),
                MidiMode::Fader,
            );
            r
        })
        .inner;
    param_menu(
        &pos_r,
        editor,
        &format!("/source/{id}/position"),
        Some((0.0, 1.0)),
        plain,
    );
    changed |= moved(&pos_r);
    let scale_r = ui
        .horizontal(|ui| {
            let r = ui.add(egui::Slider::new(&mut next.scale, 0.06..=0.5).text("Scale"));
            midi_learn_button(ui, editor, &format!("/source/{id}/scale"), MidiMode::Fader);
            r
        })
        .inner;
    param_menu(
        &scale_r,
        editor,
        &format!("/source/{id}/scale"),
        Some((0.06, 0.5)),
        plain,
    );
    changed |= moved(&scale_r);
    let col_r = ui
        .horizontal(|ui| {
            let lbl = ui.label("Pet colour");
            ui.color_edit_button_rgba_unmultiplied(&mut next.color)
                .labelled_by(lbl.id)
        })
        .inner;
    changed |= col_r.changed();
    let (wp_changed, wp_discrete) = pet_waypoints_ui(ui, &mut next);
    changed |= wp_changed;
    discrete |= wp_discrete;
    let (snapped, patrol_r) = super::pet_ledge::controls(ui, editor, id, &mut next);
    changed |= snapped || patrol_r.changed();
    discrete |= snapped;
    if changed {
        editor.edit_source_live(id, discrete, |k| *k = SourceKind::Pet(next));
    }
    finish_drag(editor, &patrol_r);
    finish_drag(editor, &pos_r);
    finish_drag(editor, &scale_r);
    finish_drag(editor, &col_r);
    colour_menu(&col_r, editor, id);
}

/// The switch that lets the room's mood set Mote's pose and mood, and which of the two is in
/// force. A pose or mood picked `by_hand` turns it off, also when it is the one it had.
fn follow_room(ui: &mut egui::Ui, editor: &mut Editor, id: &str, by_hand: bool) {
    if by_hand {
        editor.set_mote_follows_room(id, false);
    }
    let mut on = editor.mote_set_by(id) != MoteSetBy::You;
    if crate::theme::toggle(ui, &mut on, FOLLOW_ROOM).changed() {
        editor.set_mote_follows_room(id, on);
    }
    let line = match editor.mote_set_by(id) {
        MoteSetBy::You => "Set by you.".to_string(),
        MoteSetBy::Show => "The show sets it until it ends. Then the room does.".to_string(),
        MoteSetBy::Room(None) => "Following the room until this show is closed.".to_string(),
        MoteSetBy::Room(Some((pose, mood))) => format!(
            "Following the room until this show is closed. Now: {}, {}.",
            pose.label(),
            mood.label()
        ),
    };
    ui.label(RichText::new(line).weak().small());
}

/// The accessible name of the button that takes waypoint `i` (from 0) out of Mote's path.
#[must_use]
pub fn remove_waypoint_label(i: usize) -> String {
    format!("Remove waypoint #{}", i + 1)
}

/// Mote's waypoints, edited through [`lumap_core::pet::PetConfig`]'s own waypoint edits so the
/// ledge joins (`gaps`) stay on the stretches they belong to.
fn pet_waypoints_ui(ui: &mut egui::Ui, cfg: &mut lumap_core::pet::PetConfig) -> (bool, bool) {
    let mut changed = false;
    let mut discrete = false;
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new("Path waypoints").weak().small());
        if ui.small_button("+ Waypoint").clicked() {
            if cfg.path.is_empty() {
                // A fresh path: no join of an older one may come back with it.
                cfg.clear_path();
                cfg.insert_waypoint(0, [0.12, 0.78]);
                cfg.insert_waypoint(1, [0.88, 0.78]);
            } else {
                let last = cfg.path.last().copied().unwrap_or([0.5, 0.78]);
                cfg.insert_waypoint(cfg.path.len(), [(last[0] + 0.1).min(0.95), last[1]]);
            }
            changed = true;
            discrete = true;
        }
        if !cfg.path.is_empty() && ui.small_button("Reset path").clicked() {
            cfg.clear_path();
            changed = true;
            discrete = true;
        }
    });
    let mut remove_idx = None;
    for (idx, pt) in cfg.path.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            ui.label(RichText::new(format!("#{}", idx + 1)).weak().small());
            changed |= ui
                .add(
                    egui::DragValue::new(&mut pt[0])
                        .range(0.0..=1.0)
                        .speed(0.01)
                        .prefix("x "),
                )
                .changed();
            changed |= ui
                .add(
                    egui::DragValue::new(&mut pt[1])
                        .range(0.0..=1.0)
                        .speed(0.01)
                        .prefix("y "),
                )
                .changed();
            let remove = ui.small_button("×").on_hover_text("Remove waypoint");
            remove.widget_info(|| {
                egui::WidgetInfo::labeled(egui::Role::Button, true, remove_waypoint_label(idx))
            });
            if remove.clicked() {
                remove_idx = Some(idx);
            }
        });
    }
    if let Some(i) = remove_idx {
        cfg.remove_waypoint(i);
        changed = true;
        discrete = true;
    }
    (changed, discrete)
}

fn illusion_controls(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    id: &str,
    cfg: &lumap_core::illusion::IllusionConfig,
) {
    use lumap_core::illusion::IllusionShape;
    ui.separator();
    let mut next = cfg.clone();
    let mut changed = false;
    let mut discrete = false;
    egui::ComboBox::from_label("3D Shape")
        .selected_text(next.shape.label())
        .show_ui(ui, |ui| {
            for s in IllusionShape::ALL {
                if ui.selectable_value(&mut next.shape, s, s.label()).changed() {
                    changed = true;
                    discrete = true;
                }
            }
        });
    let vps = editor.project.viewpoints.clone();
    let vp_label = vps
        .iter()
        .find(|v| v.id == next.viewpoint)
        .map_or("(none)", |v| v.name.as_str());
    egui::ComboBox::from_label("Viewpoint")
        .selected_text(vp_label)
        .show_ui(ui, |ui| {
            for vp in &vps {
                if ui
                    .selectable_value(&mut next.viewpoint, vp.id.clone(), &vp.name)
                    .changed()
                {
                    changed = true;
                    discrete = true;
                }
            }
        });
    let r_resp = ui
        .horizontal(|ui| {
            let r = ui.add(egui::Slider::new(&mut next.radius, 0.05..=0.45).text("Radius"));
            midi_learn_button(ui, editor, &format!("/source/{id}/radius"), MidiMode::Fader);
            r
        })
        .inner;
    param_menu(
        &r_resp,
        editor,
        &format!("/source/{id}/radius"),
        Some((0.05, 0.45)),
        plain,
    );
    changed |= moved(&r_resp);
    let ax_r = ui.add(egui::Slider::new(&mut next.position[0], 0.0..=1.0).text("Anchor X"));
    let ay_r = ui.add(egui::Slider::new(&mut next.position[1], 0.0..=1.0).text("Anchor Y"));
    let dp_r = ui
        .add(egui::Slider::new(&mut next.position[2], 0.2..=2.0).text("Depth"))
        .on_hover_text(
            "Under 1 the object floats in front of the wall and looks bigger; over 1 it sits \
             behind the wall. For the box hole: how deep the hole goes.",
        );
    let sp_r = ui
        .horizontal(|ui| {
            let r = ui.add(egui::Slider::new(&mut next.spin_speed, -4.0..=4.0).text("Spin speed"));
            midi_learn_button(
                ui,
                editor,
                &format!("/source/{id}/spin_speed"),
                MidiMode::Fader,
            );
            r
        })
        .inner;
    let col_r = ui
        .horizontal(|ui| {
            let lbl = ui.label("Illusion colour");
            ui.color_edit_button_rgba_unmultiplied(&mut next.color)
                .labelled_by(lbl.id)
        })
        .inner;
    for (r, key, range) in [
        (&ax_r, "position/x", (0.0, 1.0)),
        (&ay_r, "position/y", (0.0, 1.0)),
        (&dp_r, "position/depth", (0.2, 2.0)),
        (&sp_r, "spin_speed", (-4.0, 4.0)),
    ] {
        param_menu(
            r,
            editor,
            &format!("/source/{id}/{key}"),
            Some(range),
            plain,
        );
    }
    changed |= moved(&ax_r) || moved(&ay_r) || moved(&dp_r) || moved(&sp_r) || col_r.changed();
    if changed {
        editor.edit_source_live(id, discrete, |k| *k = SourceKind::Illusion(next));
    }
    for r in [&r_resp, &ax_r, &ay_r, &dp_r, &sp_r, &col_r] {
        finish_drag(editor, r);
    }
    colour_menu(&col_r, editor, id);
}
