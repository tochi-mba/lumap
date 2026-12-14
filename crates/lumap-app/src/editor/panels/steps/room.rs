//! The content panel's controls for camera content: a room effect (which one, tint, speed),
//! paint (light or hand, brush, colour, width, fade, clear) and the live camera.

use super::super::super::{camera::CameraHub, Editor, Selection};
use super::super::{draft_field, midi_learn_button, Actions, PanelState};
use eframe::egui::{self, RichText};
use lumap_core::midimap::MidiMode;
use lumap_core::project::{
    BlendMode, Brush, Crop, PaintInput, RoomEffect, Source, SourceKind, Surface,
};
use lumap_core::warp::{Quad, WarpKind};

/// Picks the projector to use for a room/paint effect: `preferred` if valid, else the first
/// projector that has a ready scan, else the first projector in the show.
#[must_use]
pub fn target_projector(editor: &Editor, preferred: Option<&str>) -> Option<String> {
    if let Some(id) = preferred.filter(|p| editor.project.output(p).is_some()) {
        return Some(id.to_string());
    }
    editor
        .project
        .outputs
        .iter()
        .find(|o| editor.scans.get(&o.id).is_some())
        .or_else(|| editor.project.outputs.first())
        .map(|o| o.id.clone())
}

/// Ensures at least one surface exists on `projector` (creating a full-frame quad if empty) and
/// opens the projector window when it is placed on a display.
pub fn ensure_surface_for_tile(editor: &mut Editor, projector: &str) -> Option<String> {
    if let Some(existing) = editor.project.surfaces_for_output(projector).first() {
        return Some(existing.id.clone());
    }
    let created = editor
        .add_surface_named(projector, None, None, false)
        .ok()?;
    open_placed_window(editor, projector);
    Some(created)
}

/// Opens `projector`'s window if it is placed on a display and not yet open.
pub fn open_placed_window(editor: &mut Editor, projector: &str) {
    if editor
        .project
        .output(projector)
        .is_some_and(|o| o.placement.is_some())
        && !editor.open_outputs.iter().any(|o| o == projector)
    {
        editor.toggle_output_window(projector);
    }
}

/// Puts a room effect (such as `Snow that settles`) live across the entire `projector` frame so
/// scanned ledges and shadows align 1:1 with the real wall.
pub fn apply_room_effect(
    editor: &mut Editor,
    projector: &str,
    effect: RoomEffect,
) -> Result<String, String> {
    let kind = SourceKind::Room {
        projector: projector.to_string(),
        effect,
        color: [1.0, 1.0, 1.0, 1.0],
        speed: 1.0,
        text: String::new(),
    };
    let status = if editor.scans.get(projector).is_some() {
        if effect == RoomEffect::Snow {
            format!("Snow that settles is live on {projector} — settling on scanned ledges")
        } else {
            format!(
                "{} is live on {projector} — reacting to your scanned room",
                effect.label()
            )
        }
    } else {
        format!(
            "{} is live on {projector} — scan the room in Setup so it reacts to real ledges",
            effect.label()
        )
    };
    apply_full_frame_effect(editor, projector, effect.label(), kind, status)
}

/// Puts a live wall-painting source (`PaintInput::Light` or `Hand`) across `projector`.
pub fn apply_paint_effect(
    editor: &mut Editor,
    projector: &str,
    input: PaintInput,
) -> Result<String, String> {
    let kind = SourceKind::Paint {
        projector: projector.to_string(),
        input,
        brush: Brush::Neon,
        color: [0.84, 1.0, 0.25, 1.0],
        size: 12.0,
        fade_seconds: 0.0,
    };
    let title = match input {
        PaintInput::Light => "Paint with light",
        PaintInput::Hand => "Paint with your hand",
    };
    let handless = (input == PaintInput::Hand).then(hands_missing).flatten();
    let status = match handless {
        Some(why) => format!("{title} is on {projector}, but hands cannot be followed. {why}"),
        None => format!("{title} is live on {projector}"),
    };
    apply_full_frame_effect(editor, projector, title, kind, status)
}

/// Why hands cannot be followed on this computer, when they cannot (see
/// `vision::hands_missing`): without this, paint with a hand shows nothing and says nothing.
fn hands_missing() -> Option<String> {
    use crate::editor::vision;
    vision::hands_missing(vision::models_dir().as_deref())
}

fn apply_full_frame_effect(
    editor: &mut Editor,
    projector: &str,
    action_label: &str,
    kind: SourceKind,
    status: String,
) -> Result<String, String> {
    if editor.project.output(projector).is_none() {
        return Err(format!("No projector {projector}."));
    }
    if editor.show_mode {
        return Err("Leave show mode before adding a room effect.".into());
    }
    let full_warp = WarpKind::Quad(Quad::full_frame());
    let existing_surface = editor
        .project
        .surfaces_for_output(projector)
        .into_iter()
        .find(|s| {
            s.warp == full_warp
                && editor.project.source(&s.source).is_some_and(|src| {
                    matches!(src.kind, SourceKind::Room { .. } | SourceKind::Paint { .. })
                })
        })
        .map(|s| s.id.clone());

    let mut chosen_surface = existing_surface.clone().unwrap_or_default();
    let mut added_source = false;
    let out = projector.to_string();
    let ok = editor.edit_named(format!("{action_label} on {projector}"), |p| {
        let source_id = if let Some(existing) = p.sources.iter().find(|s| s.kind == kind) {
            existing.id.clone()
        } else {
            let fresh = p.fresh_id(kind.label());
            p.sources.push(Source {
                id: fresh.clone(),
                kind,
            });
            added_source = true;
            fresh
        };
        if let Some(sid) = &existing_surface {
            if let Some(surf) = p.surface_mut(sid) {
                surf.source = source_id;
                surf.visible = true;
                surf.opacity = 1.0;
            }
            return;
        }
        let has_other_visible = p
            .surfaces_for_output(&out)
            .iter()
            .any(|s| s.visible && s.opacity > 0.0);
        let top_z = p
            .surfaces
            .iter()
            .map(|s| s.z)
            .max()
            .unwrap_or(-1)
            .saturating_add(1);
        let sid = p.fresh_id("room");
        chosen_surface.clone_from(&sid);
        p.surfaces.push(Surface {
            id: sid,
            output: out,
            source: source_id,
            z: top_z,
            visible: true,
            opacity: 1.0,
            level: 1.0,
            source_quad: None,
            pins: Vec::new(),
            blend_mode: if has_other_visible {
                BlendMode::Add
            } else {
                BlendMode::Normal
            },
            crop: Crop::default(),
            warp: full_warp,
            masks: Vec::new(),
            locked: false,
            face_anchor: None,
        });
    });
    if !ok || chosen_surface.is_empty() {
        return Err("Could not apply room effect.".into());
    }
    if added_source {
        editor.reload_sources();
    }
    editor.selection = Selection::Surface {
        id: chosen_surface.clone(),
        mask: None,
    };
    editor.extra_selected.clear();
    editor.yield_stage_for_content(action_label);
    open_placed_window(editor, projector);
    editor.status = status;
    Ok(chosen_surface)
}

/// Controls for a `Room`, `Paint` or `Camera` source; nothing for other kinds.
#[allow(clippy::too_many_lines)]
pub fn controls(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    id: &str,
    kind: &SourceKind,
    camera: &mut CameraHub,
    state: &mut PanelState,
    actions: &mut Actions,
) {
    match kind {
        SourceKind::Room {
            projector,
            effect,
            color,
            speed,
            text,
        } => {
            ui.separator();
            scan_note(ui, editor, projector, *effect == RoomEffect::Snow, actions);
            let mut chosen = *effect;
            egui::ComboBox::from_label("Effect")
                .selected_text(chosen.label())
                .show_ui(ui, |ui| {
                    for e in RoomEffect::ALL {
                        ui.selectable_value(&mut chosen, e, e.label());
                    }
                });
            if chosen != *effect {
                editor.edit_source(id, |k| {
                    if let SourceKind::Room { effect, .. } = k {
                        *effect = chosen;
                    }
                });
            }
            ui.label(RichText::new(chosen.blurb()).weak().small());
            if chosen.needs_camera() {
                ui.label(
                    RichText::new("Watches the camera live for people's shadows.")
                        .weak()
                        .small(),
                );
            }
            if *effect == RoomEffect::Letters {
                ui.horizontal(|ui| {
                    let lbl = ui.label("Letters text");
                    let w = (ui.available_width() - 12.0).clamp(80.0, 190.0);
                    let (r, done) = draft_field(
                        ui,
                        &mut state.draft,
                        &format!("room-letters:{id}"),
                        text,
                        w,
                        "Default falling poem",
                    );
                    r.labelled_by(lbl.id);
                    if let Some(next_text) = done {
                        editor.edit_source(id, |k| {
                            if let SourceKind::Room { text, .. } = k {
                                *text = next_text;
                            }
                        });
                    }
                });
            }
            tint_and_speed(ui, editor, id, *color, *speed);
        }
        SourceKind::Paint {
            projector,
            input,
            brush,
            color,
            size,
            fade_seconds,
        } => {
            ui.separator();
            scan_note(ui, editor, projector, false, actions);
            let mut i = *input;
            egui::ComboBox::from_label("Draw with")
                .selected_text(i.label())
                .show_ui(ui, |ui| {
                    for v in PaintInput::ALL {
                        ui.selectable_value(&mut i, v, v.label());
                    }
                });
            let mut b = *brush;
            egui::ComboBox::from_label("Brush")
                .selected_text(b.label())
                .show_ui(ui, |ui| {
                    for v in Brush::ALL {
                        ui.selectable_value(&mut b, v, v.label());
                    }
                });
            if i != *input || b != *brush {
                editor.edit_source(id, |k| {
                    if let SourceKind::Paint { input, brush, .. } = k {
                        *input = i;
                        *brush = b;
                    }
                });
            }
            let mut c = *color;
            ui.horizontal(|ui| {
                let label = ui.label("Colour");
                let cr = ui
                    .color_edit_button_rgba_unmultiplied(&mut c)
                    .labelled_by(label.id);
                #[allow(clippy::float_cmp)]
                if cr.changed() && c != *color {
                    editor.edit_source_live(id, false, |k| {
                        if let SourceKind::Paint { color, .. } = k {
                            *color = c;
                        }
                    });
                }
                super::super::finish_drag(editor, &cr);
            });
            let mut s = *size;
            ui.horizontal(|ui| {
                let r = ui.add(egui::Slider::new(&mut s, 2.0..=80.0).text("Width (px)"));
                super::super::apply_source_drag(editor, id, &r, |k| {
                    if let SourceKind::Paint { size, .. } = k {
                        *size = s;
                    }
                });
                midi_learn_button(ui, editor, &format!("/source/{id}/size"), MidiMode::Fader);
            });
            let mut f = *fade_seconds;
            let r2 = ui.add(egui::Slider::new(&mut f, 0.0..=30.0).text("Fade after (s, 0 keeps)"));
            super::super::apply_source_drag(editor, id, &r2, |k| {
                if let SourceKind::Paint { fade_seconds, .. } = k {
                    *fade_seconds = f;
                }
            });
            if ui
                .button("Clear the paint")
                .on_hover_text(format!("Also /paint/{id}/clear, or make a fist"))
                .clicked()
                && !super::super::super::room::clear_paint(id)
            {
                editor.status = "The paint is not running yet.".into();
            }
            ui.label(
                RichText::new(match i {
                    PaintInput::Light => {
                        "Draw on the wall with a phone torch, a laser pointer or a glow stick."
                    }
                    PaintInput::Hand => {
                        "Pinch thumb and finger to draw, open your hand to stop, make a fist to clear."
                    }
                })
                .weak()
                .small(),
            );
            if i == PaintInput::Hand {
                if let Some(why) = hands_missing() {
                    ui.colored_label(
                        crate::theme::LIVE,
                        format!("Hands cannot be followed here. {why}"),
                    );
                    ui.label(
                        RichText::new("Paint with a light works without them.")
                            .weak()
                            .small(),
                    );
                }
                drawing_camera(ui, editor, camera, state);
            }
        }
        SourceKind::Camera { device } => {
            ui.separator();
            let mut chosen = device.clone();
            let display = if chosen.is_empty() {
                "Show's camera (default)".to_string()
            } else {
                chosen.clone()
            };
            let names: Vec<String> = camera.devices().iter().map(|d| d.name.clone()).collect();
            egui::ComboBox::from_label("Camera device")
                .width((ui.available_width() - 96.0).clamp(80.0, 180.0))
                .truncate()
                .selected_text(&display)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut chosen, String::new(), "Show's camera (default)");
                    for name in &names {
                        ui.selectable_value(&mut chosen, name.clone(), name);
                    }
                });
            if chosen != *device {
                editor.edit_source(id, |k| {
                    if let SourceKind::Camera { device } = k {
                        *device = chosen;
                    }
                });
            }
            camera_standby(ui, editor, id);
        }
        _ => {}
    }
}

/// Under camera content whose camera is not sending pictures: that it is starting, or why it is
/// away and that it comes back without being asked. The camera opens, and is tried again, on a
/// thread of its own, so the content is black (or holds its last picture) meanwhile.
fn camera_standby(ui: &mut egui::Ui, editor: &Editor, id: &str) {
    match editor.sources.standby(id) {
        None => {}
        Some(lumap_sources::Standby::Starting) => {
            ui.label(
                RichText::new("Starting the camera. It is black until its picture arrives.").weak(),
            );
        }
        Some(lumap_sources::Standby::Retrying(why)) => {
            ui.colored_label(crate::theme::LIVE, "The camera is not sending pictures.");
            ui.label(RichText::new(why).weak().small());
            ui.label(
                RichText::new(
                    "lumap keeps trying: the picture comes back by itself when the camera does.",
                )
                .weak()
                .small(),
            );
        }
    }
}

/// Desk drawing: choose a camera independently of the wall-scan camera and show a mirrored
/// selfie preview with the tracked fingertips. Leaving this inspector releases it immediately.
#[allow(clippy::too_many_lines)]
fn drawing_camera(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    camera: &mut CameraHub,
    state: &mut PanelState,
) {
    ui.separator();
    crate::theme::section_header(ui, "Draw at this computer");
    let names: Vec<String> = camera.devices().iter().map(|d| d.name.clone()).collect();
    if names.is_empty() && camera.looking() {
        // The cameras are listed on a thread of their own: the list is a few frames away.
        super::camera::looking(ui);
        return;
    }
    if names.is_empty() {
        ui.colored_label(crate::theme::LIVE, "No webcam found.");
        return;
    }
    let wall = editor.project.camera.device.clone();
    let chosen = editor.project.camera.draw_device.clone();
    let device = if chosen.is_empty() {
        if wall.is_empty() {
            names[0].clone()
        } else {
            wall
        }
    } else {
        chosen.clone()
    };
    egui::ComboBox::from_label("Drawing webcam")
        .width((ui.available_width() - 108.0).clamp(90.0, 180.0))
        .truncate()
        .selected_text(&device)
        .show_ui(ui, |ui| {
            for name in &names {
                if ui.selectable_label(*name == device, name).clicked() {
                    let name = name.clone();
                    editor.edit(move |p| p.camera.draw_device = name);
                }
            }
        });
    ui.label(
        RichText::new(
            "The scan stays calibrated to the wall camera. Pinch in this mirrored preview to draw; open your hand to lift the brush.",
        )
        .weak()
        .small(),
    );
    let now = std::time::Instant::now();
    let Some(stream) = camera.ensure(&device, now) else {
        // The webcam opens on a thread of its own: the picture is a few frames away.
        if camera.starting(&device) {
            ui.label(RichText::new("Starting the drawing webcam…").weak());
        } else {
            ui.colored_label(crate::theme::LIVE, "The drawing webcam did not start.");
        }
        return;
    };
    let t = ui.input(|input| input.time);
    if state
        .camera_tex
        .as_ref()
        .is_none_or(|(at, _)| t - *at >= 0.08)
    {
        if let Some(frame) = stream.latest() {
            let image =
                crate::editor::thumbs::downscale_rgba(&frame.rgba, frame.width, frame.height, 480);
            if let Some((at, texture)) = &mut state.camera_tex {
                texture.set(image, egui::TextureOptions::LINEAR);
                *at = t;
            } else {
                let texture = ui.ctx().load_texture(
                    "drawing-camera-preview",
                    image,
                    egui::TextureOptions::LINEAR,
                );
                state.camera_tex = Some((t, texture));
            }
        }
    }
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_millis(80));
    let Some((_, texture)) = &state.camera_tex else {
        ui.label(RichText::new("Starting the drawing webcam…").weak());
        return;
    };
    let size = texture.size_vec2();
    let width = ui.available_width().min(300.0);
    let height = width * size.y / size.x.max(1.0);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::hover());
    ui.painter().image(
        texture.id(),
        rect,
        egui::Rect::from_min_max(egui::pos2(1.0, 0.0), egui::pos2(0.0, 1.0)),
        egui::Color32::WHITE,
    );
    if let Some(seen) = &state.seen {
        let (cw, ch) = (f64::from(seen.size.0.max(1)), f64::from(seen.size.1.max(1)));
        for hand in &seen.hands {
            let p = lumap_vision::gestures::pinch_point(hand);
            let at = egui::pos2(
                rect.right() - (p.x / cw) as f32 * rect.width(),
                rect.top() + (p.y / ch) as f32 * rect.height(),
            );
            ui.painter().circle_filled(at, 7.0, crate::theme::SIGNAL);
            ui.painter()
                .circle_stroke(at, 10.0, egui::Stroke::new(2.0, egui::Color32::WHITE));
        }
    }
}

/// Room and paint content need the projector's scan: say so when there is none, and offer a
/// one-click button to scan or open the projector window.
fn scan_note(
    ui: &mut egui::Ui,
    editor: &Editor,
    projector: &str,
    is_snow: bool,
    actions: &mut Actions,
) {
    if editor.scans.get(projector).is_some() {
        let msg = if is_snow {
            format!("Settling on {projector}'s scanned ledges & edges.")
        } else {
            format!("Drawn on {projector}'s scanned wall.")
        };
        ui.horizontal_wrapped(|ui| {
            crate::theme::pill_tone(ui, "Scan ready", crate::theme::PillTone::Signal);
            ui.label(RichText::new(msg).weak().small());
        });
    } else if editor.scans.loading(projector) {
        ui.label(RichText::new("Loading the scan…").weak().small());
    } else {
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(
                crate::theme::LIVE,
                format!("{projector} has no scan yet — falling without ledges."),
            );
            if ui.small_button("Scan the room").clicked() {
                actions.scan = Some((crate::editor::scan::Kind::Full, Some(projector.to_string())));
            }
        });
    }
    if !editor.open_outputs.iter().any(|o| o == projector)
        && ui
            .small_button(format!("Open {projector} window"))
            .on_hover_text("Open the live projector window on its display")
            .clicked()
    {
        actions.open_output = Some(projector.to_string());
    }
}

/// Renders the `Room-aware effects` section (Snow, Trace, Shadow fill, Bouncing light, Paint,
/// Camera, Design on the room, and Room features) inside the Content library.
pub fn library_section(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    canvas: &mut crate::editor::canvas::CanvasState,
    query: &str,
) -> (bool, Option<super::content::Tile>) {
    use super::content::{grid, matches_query, Tile};
    use super::content_previews::tile_response;
    let mut shown_any = false;
    let mut clicked = None;
    let room_fx: Vec<RoomEffect> = RoomEffect::ALL
        .into_iter()
        .filter(|e| matches_query(query, e.label(), &format!("room {}", e.blurb())))
        .collect();
    let paint_fx: Vec<(PaintInput, &str)> = [
        (PaintInput::Light, "Paint with light"),
        (PaintInput::Hand, "Paint with your hand"),
    ]
    .into_iter()
    .filter(|(input, name)| matches_query(query, name, &format!("paint {}", input.label())))
    .collect();
    if !room_fx.is_empty() || !paint_fx.is_empty() {
        shown_any = true;
        let scans = editor.scans.ready().len();
        ui.horizontal_wrapped(|ui| {
            crate::theme::section_header(
                ui,
                if scans == 0 {
                    "Room FX · scan needed"
                } else {
                    "Room FX"
                },
            );
            crate::theme::pill_tone(ui, "WHOLE ROOM", crate::theme::PillTone::Signal);
        });
        if scans > 0 {
            ui.label(
                RichText::new(format!(
                    "{scans} projector scan{} ready · click or drag to project across the whole scanned wall",
                    if scans == 1 { "" } else { "s" }
                ))
                .weak()
                .small(),
            );
        } else {
            ui.label(
                RichText::new("Scan in Rig once so Snow, Trace, and Shadows align to real ledges.")
                    .weak()
                    .small(),
            );
        }
        grid(ui, |ui| {
            for e in room_fx {
                let (r, _) = tile_response(ui, &Tile::Room(e), e.label(), e.blurb(), |_| None);
                if r.clicked() {
                    clicked = Some(Tile::Room(e));
                }
            }
            for (input, name) in paint_fx {
                let (r, _) = tile_response(ui, &Tile::Paint(input), name, input.label(), |_| None);
                if r.clicked() {
                    clicked = Some(Tile::Paint(input));
                }
            }
        });
        if query.is_empty() {
            super::roomview::library_section(ui, editor);
        }
    }
    if super::content_features::section(ui, editor, canvas, query) {
        shown_any = true;
    }
    (shown_any, clicked)
}

fn tint_and_speed(ui: &mut egui::Ui, editor: &mut Editor, id: &str, color: [f32; 4], speed: f32) {
    let mut c = color;
    ui.horizontal(|ui| {
        let label = ui.label("Tint");
        let cr = ui
            .color_edit_button_rgba_unmultiplied(&mut c)
            .labelled_by(label.id);
        #[allow(clippy::float_cmp)]
        if cr.changed() && c != color {
            editor.edit_source_live(id, false, |k| {
                if let SourceKind::Room { color, .. } = k {
                    *color = c;
                }
            });
        }
        super::super::finish_drag(editor, &cr);
    });
    let mut sp = speed;
    ui.horizontal(|ui| {
        let r = ui.add(egui::Slider::new(&mut sp, 0.0..=4.0).text("Speed"));
        super::super::apply_source_drag(editor, id, &r, |k| {
            if let SourceKind::Room { speed, .. } = k {
                *speed = sp;
            }
        });
        midi_learn_button(ui, editor, &format!("/source/{id}/speed"), MidiMode::Fader);
    });
}
