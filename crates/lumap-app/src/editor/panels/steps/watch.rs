//! Show's Camera card: zones drawn on the camera picture that report motion or presence, hand
//! gestures, and Camera learn, which ties a zone or gesture to any parameter the way MIDI learn
//! does (GO a cue when someone walks up the path; blackout while a hand is held open).
//!
//! The card asks for the camera only for what is on screen: the picture while it is in view,
//! the zones' meters while they are. Scrolled out of view, or on a show with nothing mapped to
//! the camera, it leaves the camera off.

use super::super::super::Editor;
use super::super::PanelState;
use eframe::egui::{self, RichText, Stroke};
use lumap_core::cammap::CamKey;
use lumap_core::geom::Vec2;
use lumap_core::midimap::MidiMode;
use lumap_core::project::{LooksAt, Zone, ZoneKind};
use lumap_session::hand_point::meant;
use lumap_session::plain_words::address;

/// Whether the zone `id` is where somebody sleeps, for a room that falls asleep on it.
fn bed(ui: &mut egui::Ui, editor: &mut Editor, id: &str) {
    let mut bed = editor.project.camera.zone_is_bed(id);
    let row = ui
        .push_id(("zone-bed", id), |ui| {
            ui.checkbox(&mut bed, "This is the bed")
        })
        .inner
        .on_hover_text(
            "The room falls asleep when somebody lies still here (Evening wind-down, Sleep after \
             stillness).",
        );
    let name = format!("Zone {id} is the bed");
    row.widget_info(move || {
        egui::WidgetInfo::selected(egui::Role::CheckBox, true, bed, name.clone())
    });
    if row.changed() {
        let kind = if bed { ZoneKind::Bed } else { ZoneKind::Other };
        let id = id.to_string();
        editor.edit_named("Say which zone is the bed", move |p| {
            if let Some(zone) = p.camera.zones.iter_mut().find(|z| z.id == id) {
                zone.kind = kind;
            }
        });
    }
}

/// The Camera card.
#[allow(clippy::too_many_lines)]
pub fn card(ui: &mut egui::Ui, editor: &mut Editor, state: &mut PanelState) {
    let zones = editor.project.camera.zones.clone();
    ui.label(
        RichText::new(
            "Draw zones on the camera picture; motion in a zone, or a hand gesture, can GO a cue \
             or move any fader.",
        )
        .weak()
        .small(),
    );
    picture(ui, editor, state, &zones);
    super::try_hand::for_signs(ui, editor, state);
    let readings = state
        .seen
        .as_ref()
        .map(|s| s.zones.clone())
        .unwrap_or_default();
    for z in &zones {
        let row = ui.horizontal(|ui| {
            let name = ui.add(
                egui::Label::new(RichText::new(&z.id).family(crate::theme::strong_family()))
                    .sense(egui::Sense::click()),
            );
            name.context_menu(|ui| super::control_menus::zone(ui, editor, &z.id));
            let v = readings
                .iter()
                .find(|(id, _)| *id == z.id)
                .map_or(0.0, |(_, v)| *v);
            ui.add(
                egui::ProgressBar::new(v as f32)
                    .desired_width(80.0)
                    .desired_height(8.0)
                    .fill(crate::theme::SIGNAL),
            );
            let mut sens = z.sensitivity;
            let label = ui.label("Sensitivity");
            let sens_resp = ui
                .add(egui::DragValue::new(&mut sens).range(0.2..=5.0).speed(0.05))
                .labelled_by(label.id);
            if sens_resp.drag_stopped()
                || sens_resp.lost_focus()
                || (sens_resp.changed() && !sens_resp.dragged())
            {
                let id = z.id.clone();
                editor.edit(move |p| {
                    if let Some(zone) = p.camera.zones.iter_mut().find(|q| q.id == id) {
                        zone.sensitivity = sens;
                    }
                });
            }
            ui.push_id(("zone-del", &z.id), |ui| {
                let del_btn = ui
                    .small_button("Delete zone")
                    .on_hover_text(format!("Delete camera zone {}", z.id));
                let del_label = format!("Delete zone {}", z.id);
                del_btn.widget_info(move || {
                    egui::WidgetInfo::labeled(egui::Role::Button, true, del_label.clone())
                });
                if del_btn.clicked() {
                    let id = z.id.clone();
                    editor.edit(move |p| {
                        p.camera.zones.retain(|q| q.id != id);
                        p.camera.map.forget_zone(&id);
                        p.forget_id(lumap_core::project::IdKind::Zone, &id);
                    });
                }
            });
        });
        bed(ui, editor, &z.id);
        // A meter someone can see is worth watching its zone for.
        if ui.is_rect_visible(row.response.rect) {
            state.camera_meters = true;
        }
    }
    if ui
        .button("Add a zone")
        .on_hover_text("Or drag across the camera picture")
        .clicked()
    {
        add_zone(editor, Vec2::new(0.05, 0.55), Vec2::new(0.35, 0.95));
    }
    if let Some(seen) = &state.seen {
        if !seen.gestures.is_empty() {
            crate::theme::section_header(ui, "Gestures");
            let camera = &editor.project.camera;
            let faces_person = camera.looks_at(&camera.main_camera()) != LooksAt::Wall;
            for g in meant(&seen.gestures, faces_person) {
                ui.horizontal(|ui| {
                    ui.label(g.gesture.label());
                    ui.add(
                        egui::ProgressBar::new(g.value as f32)
                            .desired_width(80.0)
                            .desired_height(8.0),
                    );
                });
            }
        }
    }
    crate::theme::section_header(ui, "Do something when somebody moves here");
    ui.horizontal_wrapped(|ui| {
        let tgt_lbl = ui.label("What it does");
        egui::ComboBox::from_id_salt("lumap-cam-learn-target")
            .selected_text(address(&state.cam_address))
            .width(135.0)
            .show_ui(ui, |ui| {
                for addr in [
                    "/show/master",
                    "/cue/go",
                    "/show/blackout",
                    "/ambient/on",
                    "/record/toggle",
                    "/lightbar/brightness",
                ] {
                    ui.selectable_value(&mut state.cam_address, addr.to_string(), address(addr));
                }
            })
            .response
            .labelled_by(tgt_lbl.id);
    });
    egui::CollapsingHeader::new("Details: any camera address")
        .id_salt("lumap-cam-learn-details")
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                let addr_lbl = ui.label("OSC address for this action");
                ui.add(egui::TextEdit::singleline(&mut state.cam_address).desired_width(130.0))
                    .labelled_by(addr_lbl.id)
                    .on_hover_text("Any OSC address, such as /cue/go");
            });
        });
    ui.horizontal(|ui| {
        for (what, mode) in [
            ("Learn as fader", MidiMode::Fader),
            ("Learn as button", MidiMode::Button),
            ("Learn as switch", MidiMode::Switch),
        ] {
            if ui
                .button(what)
                .on_hover_text("Then move in a zone, or make a gesture: from then on it does what is chosen above")
                .clicked()
            {
                editor.cam_learn = Some((state.cam_address.trim().to_string(), mode));
            }
        }
    });
    if let Some((target, _)) = editor.cam_learn.clone() {
        ui.horizontal(|ui| {
            crate::theme::pill(ui, "learning", true);
            ui.label(format!(
                "move in a zone or make a gesture for {}",
                address(&target)
            ));
            if ui.button("Cancel camera learn").clicked() {
                editor.cam_learn = None;
            }
        });
    }
    let mappings = editor.project.camera.map.mappings.clone();
    for m in mappings {
        ui.horizontal(|ui| {
            ui.label(RichText::new(format!("{} → {}", m.key.label(), address(&m.address))).small());
            let what = match &m.key {
                CamKey::Zone { zone } => zone.clone(),
                CamKey::Gesture { gesture } => gesture.label().to_string(),
            };
            ui.push_id(("cam-forget", &m.key, &m.address), |ui| {
                let forget_btn = ui
                    .small_button("Forget")
                    .on_hover_text(format!("Forget {what}: {}", address(&m.address)));
                let forget_label = format!("Forget {what}: {}", address(&m.address));
                forget_btn.widget_info(move || {
                    egui::WidgetInfo::labeled(egui::Role::Button, true, forget_label.clone())
                });
                if forget_btn.clicked() {
                    let key = m.key.clone();
                    let target = m.address.clone();
                    editor.edit(move |p| {
                        p.camera
                            .map
                            .mappings
                            .retain(|x| !(x.key == key && x.address == target));
                    });
                }
            });
        });
    }
}

/// The zones' outlines and names over the camera's picture in `rect`.
fn draw_zones(ui: &egui::Ui, rect: egui::Rect, zones: &[Zone]) {
    let to_screen =
        |p: &Vec2| rect.min + egui::vec2(p.x as f32 * rect.width(), p.y as f32 * rect.height());
    for z in zones {
        let pts: Vec<egui::Pos2> = z.points.iter().map(to_screen).collect();
        if let Some(first) = pts.first() {
            ui.painter().text(
                *first + egui::vec2(3.0, 2.0),
                egui::Align2::LEFT_TOP,
                &z.id,
                egui::FontId::proportional(11.0),
                crate::theme::SIGNAL,
            );
        }
        ui.painter().add(egui::Shape::closed_line(
            pts,
            Stroke::new(2.0, crate::theme::SIGNAL),
        ));
    }
}

/// The camera picture with the zones on it; dragging across it draws a new zone.
///
/// Its place is kept whether or not there is a picture, and the camera is asked for only while
/// that place is in view: a card scrolled away, or one nobody has scrolled down to, costs
/// neither the camera nor the frames it takes to stream it.
fn picture(ui: &mut egui::Ui, editor: &mut Editor, state: &mut PanelState, zones: &[Zone]) {
    // The shape of the last picture shown, so its place does not jump when one arrives.
    let shape = state.camera_tex.as_ref().map_or(9.0 / 16.0, |(_, tex)| {
        let size = tex.size_vec2();
        size.y / size.x.max(1.0)
    });
    let w = ui.available_width().min(300.0);
    let h = w * shape;
    let (rect, response) = ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::drag());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Image, true, "Camera picture with zones")
    });
    if !ui.is_rect_visible(rect) {
        return;
    }
    state.want_camera = true;
    // A picture someone is looking at keeps up with the camera, as Setup's preview does.
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_millis(100));
    let Some(frame) = state.camera_frame.clone() else {
        ui.painter().rect_filled(rect, 6.0, crate::theme::INK);
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            "Waiting for the camera…",
            egui::FontId::proportional(12.0),
            crate::theme::MUTED,
        );
        return;
    };
    let t = ui.input(|i| i.time);
    if state
        .camera_tex
        .as_ref()
        .is_none_or(|(at, _)| t - *at >= 0.1)
    {
        let image =
            crate::editor::thumbs::downscale_rgba(&frame.rgba, frame.width, frame.height, 480);
        if let Some((at, tex)) = &mut state.camera_tex {
            tex.set(image, egui::TextureOptions::LINEAR);
            *at = t;
        } else {
            let tex = ui
                .ctx()
                .load_texture("camera-preview", image, egui::TextureOptions::LINEAR);
            state.camera_tex = Some((t, tex));
        }
    }
    let Some((_, tex)) = &state.camera_tex else {
        return;
    };
    ui.painter().image(
        tex.id(),
        rect,
        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
        egui::Color32::WHITE,
    );
    if let Some(seen) = &state.seen {
        let marks = state.try_hand.marks(seen, false, editor.hands.wiping);
        super::hand_marks::paint_hands(&ui.painter_at(rect), rect, seen, &marks);
    }
    let to_norm = |p: egui::Pos2| {
        Vec2::new(
            f64::from(((p.x - rect.min.x) / w).clamp(0.0, 1.0)),
            f64::from(((p.y - rect.min.y) / h).clamp(0.0, 1.0)),
        )
    };
    draw_zones(ui, rect, zones);
    if response.drag_started() {
        state.zone_drag = response.interact_pointer_pos();
    }
    if let (Some(start), Some(now)) = (state.zone_drag, response.interact_pointer_pos()) {
        ui.painter().rect_stroke(
            egui::Rect::from_two_pos(start, now),
            0.0,
            Stroke::new(1.5, crate::theme::SIGNAL),
            egui::StrokeKind::Inside,
        );
        if response.drag_stopped() {
            let (a, b) = (to_norm(start), to_norm(now));
            let min = Vec2::new(a.x.min(b.x), a.y.min(b.y));
            let max = Vec2::new(a.x.max(b.x), a.y.max(b.y));
            if (max.x - min.x) > 0.02 && (max.y - min.y) > 0.02 {
                add_zone(editor, min, max);
            }
            state.zone_drag = None;
        }
    }
}

/// Adds a rectangle zone with a fresh id ("zone", "zone-2"…), as one undo step.
fn add_zone(editor: &mut Editor, min: Vec2, max: Vec2) {
    let taken: Vec<String> = editor
        .project
        .camera
        .zones
        .iter()
        .map(|z| z.id.clone())
        .collect();
    let id = (1..=usize::MAX)
        .map(|i| {
            if i == 1 {
                "zone".to_string()
            } else {
                format!("zone-{i}")
            }
        })
        .find(|c| !taken.contains(c))
        .unwrap_or_else(|| "zone".into());
    let zone = Zone::rect(&id, min, max);
    editor.edit(move |p| p.camera.zones.push(zone));
}
