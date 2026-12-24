//! The content panel's controls for camera content: a room effect (which one, tint, speed),
//! paint (light, hand or controller, brush, colour, width, fade, clear) and the live camera.

use super::super::super::room::whole::{self, ShowOn};
use super::super::super::{camera::CameraHub, Editor, Selection};
use super::super::{draft_field, midi_learn_button, Actions, PanelState};
use eframe::egui::{self, RichText};
use lumap_core::midimap::MidiMode;
use lumap_core::project::{Brush, PaintInput, RoomEffect, SourceKind};

mod apart;
pub mod moment;
mod tuning;
pub use tuning::plays_round_lamps;
mod wonder_notes;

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

/// Room effect `effect` as it starts, drawn for `projector`.
pub fn effect_kind(projector: &str, effect: RoomEffect) -> SourceKind {
    SourceKind::Room {
        projector: projector.to_string(),
        effect,
        color: effect.default_color(),
        speed: 1.0,
        text: String::new(),
        tuning: effect.start_tuning(),
    }
}

/// Puts a room effect (such as `Snow that settles`) live across the entire `projector` frame so
/// scanned ledges and shadows align 1:1 with the real wall, and across every other scanned
/// projector's frame with it: the whole room.
pub fn apply_room_effect(
    editor: &mut Editor,
    projector: &str,
    effect: RoomEffect,
) -> Result<String, String> {
    let kind = effect_kind(projector, effect);
    let status = if editor.scans.get(projector).is_some() {
        if effect == RoomEffect::Snow {
            format!("Snow that settles is live on {projector} - settling on scanned ledges")
        } else {
            format!(
                "{} is live on {projector} - reacting to your scanned room",
                effect.label()
            )
        }
    } else if effect == RoomEffect::RoomApart {
        format!(
            "{} is live on {projector} with a drawn room: scan the room in Rig to use your own",
            effect.label()
        )
    } else {
        format!(
            "{} is live on {projector}: scan the room in Rig so it reacts to real ledges",
            effect.label()
        )
    };
    apply_full_frame_effect(editor, projector, effect.label(), &kind, status)
}

/// Plain-English reason shown when Controller paint is disabled because no gyro pad is connected.
pub const NO_GYRO_REASON: &str =
    "Needs a PlayStation or gyro-capable controller (no gyroscope reported)";

/// Puts a live wall-painting source (`PaintInput::Light`, `Hand`, or `Controller`) across
/// `projector` and every other scanned projector.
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
        PaintInput::Controller => "Paint with a controller",
    };
    let status = match input {
        PaintInput::Hand => match hands_missing() {
            Some(why) => format!("{title} is on {projector}, but hands cannot be followed. {why}"),
            None => format!("{title} is live on {projector}"),
        },
        PaintInput::Controller if !editor.has_gyro_pad() => format!(
            "{title} is on {projector}, waiting for a PlayStation or gyro-capable controller"
        ),
        _ => format!("{title} is live on {projector}"),
    };
    apply_full_frame_effect(editor, projector, title, &kind, status)
}

/// Why hands cannot be followed on this computer, when they cannot (see
/// `vision::hands_missing`): without this, paint with a hand shows nothing and says nothing.
pub(super) fn hands_missing() -> Option<String> {
    use crate::editor::vision;
    vision::hands_missing(vision::models_dir().as_deref())
}

fn apply_full_frame_effect(
    editor: &mut Editor,
    projector: &str,
    action_label: &str,
    kind: &SourceKind,
    status: String,
) -> Result<String, String> {
    if editor.project.output(projector).is_none() {
        return Err(format!("No projector {projector}."));
    }
    if editor.show_mode {
        return Err("Leave show mode before adding a room effect.".into());
    }
    // The whole room: the projector asked for and every other scanned one, as one step. The
    // edit goes through the show's sources itself, and the ones it did not touch keep running.
    let label = format!("{action_label} on {projector}");
    let Some(chosen_surface) = whole::lay(editor, projector, &label, kind) else {
        return Err("Could not apply room effect.".into());
    };
    editor.selection = Selection::Surface {
        id: chosen_surface.clone(),
        mask: None,
    };
    editor.extra_selected.clear();
    editor.yield_stage_for_content(action_label);
    let covers = whole::room_projectors(editor, projector);
    for covered in &covers {
        open_placed_window(editor, covered);
    }
    editor.status = if covers.len() > 1 {
        format!("{status} (whole room: {} projectors)", covers.len())
    } else {
        status
    };
    Ok(chosen_surface)
}

/// Edits source `id` in the inspector and, when it is one of a family over the whole room,
/// the same effect on the other projectors with it, as one step.
fn edit_kin(editor: &mut Editor, id: &str, commit: bool, f: impl Fn(&mut SourceKind)) {
    let kin = whole::family(&editor.project, id);
    if kin.len() > 1 {
        editor.edit_sources_live(&kin, commit, f);
    } else {
        editor.edit_source_live(id, commit, f);
    }
}

/// A dragged value of source `id` and its family: each step of the drag, then its end.
fn drag_kin(editor: &mut Editor, id: &str, r: &egui::Response, f: impl Fn(&mut SourceKind)) {
    if crate::editor::panels::param_menu::moved(r) {
        edit_kin(editor, id, false, f);
    }
    super::super::finish_drag(editor, r);
}

/// What the "Show on" list calls a choice.
fn show_on_label(choice: &ShowOn) -> String {
    match choice {
        ShowOn::WholeRoom => "Whole room (every scanned projector)".into(),
        ShowOn::Projector(id) => id.clone(),
    }
}

/// Where a room or paint source is shown: one projector, or the whole room.
fn show_on_row(ui: &mut egui::Ui, editor: &mut Editor, id: &str) {
    let Some(now) = whole::shown_on(editor, id) else {
        return;
    };
    let mut choices = vec![ShowOn::WholeRoom];
    choices.extend(
        editor
            .project
            .outputs
            .iter()
            .map(|o| ShowOn::Projector(o.id.clone())),
    );
    let mut chosen = now.clone();
    // The list spells the whole room out; the closed box keeps to what fits a narrow panel.
    let shown = match &chosen {
        ShowOn::WholeRoom => "Whole room".to_string(),
        ShowOn::Projector(projector) => projector.clone(),
    };
    egui::ComboBox::from_label("Show on")
        .width((ui.available_width() - 96.0).clamp(80.0, 180.0))
        .truncate()
        .selected_text(shown)
        .show_ui(ui, |ui| {
            for choice in choices {
                let label = show_on_label(&choice);
                ui.selectable_value(&mut chosen, choice, label);
            }
        });
    if chosen == now {
        return;
    }
    if !whole::show_on(editor, id, &chosen) {
        editor.problem("Leave show mode to move a room effect.");
    } else if whole::shown_on(editor, id).as_ref() != Some(&chosen) {
        editor.status =
            "No other projector is scanned yet: scan one and it joins the whole room.".into();
    }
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
            tuning,
        } => {
            ui.separator();
            scan_note(ui, editor, projector, Some(*effect), actions);
            show_on_row(ui, editor, id);
            let mut chosen = *effect;
            egui::ComboBox::from_label("Effect")
                .selected_text(chosen.label())
                .show_ui(ui, |ui| {
                    for e in RoomEffect::ALL {
                        ui.selectable_value(&mut chosen, e, e.label());
                    }
                });
            if chosen != *effect {
                edit_kin(editor, id, true, |k| {
                    if let SourceKind::Room {
                        effect,
                        color,
                        tuning,
                        ..
                    } = k
                    {
                        // Settings nobody chose go with their effect; chosen ones stay.
                        if *tuning == effect.start_tuning() {
                            *tuning = chosen.start_tuning();
                        }
                        #[allow(clippy::float_cmp)]
                        if *color == effect.default_color() {
                            *color = chosen.default_color();
                        }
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
                        edit_kin(editor, id, true, |k| {
                            if let SourceKind::Room { text, .. } = k {
                                text.clone_from(&next_text);
                            }
                        });
                    }
                });
            }
            moment::button(ui, editor, id);
            let tinted = *effect != RoomEffect::RoomApart || apart::tinted(&tuning.apart);
            tint_and_speed(ui, editor, id, tinted.then_some(*color), *speed);
            tuning::controls(ui, editor, id, *effect, *tuning);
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
            scan_note(ui, editor, projector, None, actions);
            show_on_row(ui, editor, id);
            let gyro_ok = editor.has_gyro_pad();
            let mut i = *input;
            egui::ComboBox::from_label("Draw with")
                .selected_text(i.label())
                .show_ui(ui, |ui| {
                    for v in PaintInput::ALL {
                        let disabled = v == PaintInput::Controller && !gyro_ok;
                        let resp = ui
                            .add_enabled(!disabled, egui::Button::selectable(i == v, v.label()))
                            .on_disabled_hover_text(NO_GYRO_REASON);
                        if resp.clicked() {
                            i = v;
                        }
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
                edit_kin(editor, id, true, |k| {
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
                    edit_kin(editor, id, false, |k| {
                        if let SourceKind::Paint { color, .. } = k {
                            *color = c;
                        }
                    });
                }
                super::super::finish_drag(editor, &cr);
                crate::editor::panels::param_menu::colour_menu(&cr, editor, id);
            });
            let mut s = *size;
            ui.horizontal(|ui| {
                let r = ui.add(egui::Slider::new(&mut s, 2.0..=80.0).text("Width (px)"));
                drag_kin(editor, id, &r, |k| {
                    if let SourceKind::Paint { size, .. } = k {
                        *size = s;
                    }
                });
                midi_learn_button(ui, editor, &format!("/source/{id}/size"), MidiMode::Fader);
            });
            let mut f = *fade_seconds;
            let r2 = ui.add(egui::Slider::new(&mut f, 0.0..=30.0).text("Fade after (s, 0 keeps)"));
            drag_kin(editor, id, &r2, |k| {
                if let SourceKind::Paint { fade_seconds, .. } = k {
                    *fade_seconds = f;
                }
            });
            if ui
                .button("Clear the paint")
                .on_hover_text(format!("Undo brings it back. Also /paint/{id}/clear"))
                .clicked()
                && !editor.wipe_paint(&[id.to_string()])
            {
                editor.problem("The paint is not running yet.");
            }
            ui.label(
                RichText::new(match i {
                    PaintInput::Light => {
                        "Draw on the wall with a phone torch, a laser pointer or a glow stick."
                    }
                    PaintInput::Hand => {
                        "Pinch thumb and finger to draw and open your hand to stop. Keep a fist \
                         closed for a second to clear."
                    }
                    PaintInput::Controller => {
                        "Hold trigger to aim · Release to rest · Click stick to centre"
                    }
                })
                .weak()
                .small(),
            );
            if i == PaintInput::Controller {
                controller_paint_controls(ui, editor);
            }
            if i == PaintInput::Hand {
                ui.horizontal_wrapped(|ui| super::try_hand::door(ui, state));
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
            camera_standby(ui, editor, id, device);
        }
        _ => {}
    }
}

/// Sensitivity slider and calm calibration status pill for `PaintInput::Controller`.
fn controller_paint_controls(ui: &mut egui::Ui, editor: &mut Editor) {
    let mut deg = editor.pad_pointer_degrees();
    let r_deg = ui.add(
        egui::Slider::new(&mut deg, 10.0..=90.0)
            .text("Degrees across wall")
            .suffix("°"),
    );
    if r_deg.changed() {
        editor.set_pad_pointer_degrees(deg);
    }
    if !editor.has_gyro_pad() {
        ui.colored_label(crate::theme::LIVE, NO_GYRO_REASON);
        return;
    }
    let cal = editor.pad_pointer_calibration();
    ui.horizontal_wrapped(|ui| {
        let (pill, tone) = match cal {
            lumap_core::pad_pointer::CalibrationStatus::Calibrated => {
                ("Calibrated", crate::theme::PillTone::Signal)
            }
            lumap_core::pad_pointer::CalibrationStatus::Calibrating => (
                "Waiting for 2 s still on a table...",
                crate::theme::PillTone::Warning,
            ),
            lumap_core::pad_pointer::CalibrationStatus::NeedsStillness => (
                "Waiting for 2 s still on a table...",
                crate::theme::PillTone::Neutral,
            ),
        };
        crate::theme::pill_tone(ui, pill, tone);
        if cal != lumap_core::pad_pointer::CalibrationStatus::Calibrated {
            ui.label(RichText::new("Set it down to steady it").weak().small());
        }
    });
}

/// Under camera content whose camera is not sending pictures: that it is starting, or why it is
/// away and that it comes back without being asked. The camera opens, and is tried again, on a
/// thread of its own, so the content is black (or holds its last picture) meanwhile.
fn camera_standby(ui: &mut egui::Ui, editor: &mut Editor, id: &str, device: &str) {
    let key = if device.is_empty() {
        editor.project.camera.main_camera()
    } else {
        device.to_string()
    };
    if super::smart_home_calls::camera_notice(ui, editor, &key, id) {
        return;
    }
    match editor.sources.standby(id) {
        None => {}
        // Answered a moment ago: it opens now.
        Some(lumap_sources::Standby::Starting | lumap_sources::Standby::WaitingForYou) => {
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
    let wall = editor.project.camera.main_camera();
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
    let age_id = egui::Id::NULL.with(("drawing-camera-age", &device));
    let seen = stream.frames_seen();
    let seeing = camera.seeing(&device);
    let health = camera.health(&device);
    let prev_age = ui.data(|d| d.get_temp::<(u64, f64)>(age_id));
    let fresh_t = if (seeing && seen > 0 && prev_age.is_none_or(|(had, _)| had != seen))
        || (seen > 0 && prev_age.is_none())
    {
        ui.data_mut(|d| d.insert_temp(age_id, (seen, t)));
        t
    } else {
        prev_age.map_or(t, |(_, at)| at)
    };
    let stale_secs = if !seeing || health.reason.is_trouble() || (seen > 0 && t - fresh_t >= 2.0) {
        Some((t - fresh_t).max(0.0).floor() as u64)
    } else {
        None
    };
    if (seeing || state.camera_tex.is_none())
        && state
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
    let desk_seen = state.desk_seen.as_ref().or(state.seen.as_ref());
    let marks = desk_seen.map(|s| state.try_hand.marks(s, true, editor.hands.wiping));
    super::content_features::paint_camera_preview_with_stale_age(
        ui,
        texture,
        stale_secs,
        desk_seen.zip(marks.as_ref()),
    );
}

/// Room and paint content need the projector's scan: say so when there is none, and offer a
/// one-click button to scan or open the projector window.
fn scan_note(
    ui: &mut egui::Ui,
    editor: &Editor,
    projector: &str,
    effect: Option<RoomEffect>,
    actions: &mut Actions,
) {
    if let Some(scan) = editor.scans.get(projector) {
        let msg = if effect == Some(RoomEffect::Snow) {
            format!("Settling on {projector}'s scanned ledges & edges.")
        } else {
            format!("Drawn on {projector}'s scanned wall.")
        };
        ui.horizontal_wrapped(|ui| {
            crate::theme::pill_tone(ui, "Scan ready", crate::theme::PillTone::Signal);
            ui.label(RichText::new(msg).weak().small());
        });
        if let Some(lacks) = effect.and_then(|e| wonder_notes::missing(e, &scan)) {
            ui.label(RichText::new(lacks).small());
        }
    } else if editor.scans.loading(projector) {
        ui.label(RichText::new("Loading the scan…").weak().small());
    } else {
        ui.horizontal_wrapped(|ui| {
            let without = if effect == Some(RoomEffect::RoomApart) {
                "a drawn room comes apart until you scan yours."
            } else {
                "falling without ledges."
            };
            ui.colored_label(
                crate::theme::LIVE,
                effect
                    .and_then(|e| wonder_notes::no_scan(e, projector))
                    .unwrap_or_else(|| format!("{projector} has no scan yet - {without}")),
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

/// The pill on the Room FX section: these effects ignore the Apply to target.
pub const FULL_WALL: &str = "FULL WALL";

/// Renders the `Room-aware effects` section (Snow, Trace, Shadow fill, Bouncing light, Paint,
/// Camera and Design on the room) inside the Content library.
pub fn library_section(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    query: &str,
    menu: &mut super::library_menu::LibraryMenu,
) -> (bool, Option<super::content::Tile>) {
    use super::content::{grid, matches_query, Tile};
    use super::content_previews::tile_response;
    let mut shown_any = false;
    let mut clicked = None;
    let room_fx: Vec<RoomEffect> = RoomEffect::ALL
        .into_iter()
        .filter(|e| lumap_core::looks::occasions::effect_matches(query, e.label(), e.blurb()))
        .collect();
    let paint_fx: Vec<(PaintInput, &str)> = [
        (PaintInput::Light, "Paint with light"),
        (PaintInput::Hand, "Paint with your hand"),
        (PaintInput::Controller, "Paint with a controller"),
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
            crate::theme::pill_tone(ui, FULL_WALL, crate::theme::PillTone::Signal).on_hover_text(
                "These cover the projector's whole picture, not just the surface named in \
                     Apply to",
            );
        });
        if scans > 0 {
            ui.label(
                RichText::new(format!(
                    "{scans} projector scan{} ready. Full wall: these cover the whole \
                     picture, whatever Apply to says.",
                    if scans == 1 { "" } else { "s" }
                ))
                .weak()
                .small(),
            );
        } else {
            ui.label(
                RichText::new(
                    "Full wall: these cover the whole picture, whatever Apply to says. Scan in \
                     Rig once so Snow, Trace and Shadows sit on real ledges.",
                )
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
                menu.attach(ui, &r, editor, &Tile::Room(e), e.label());
            }
            let gyro_ok = editor.has_gyro_pad();
            for (input, name) in paint_fx {
                let disabled = input == PaintInput::Controller && !gyro_ok;
                let r = if disabled {
                    ui.add_enabled_ui(false, |ui| {
                        tile_response(ui, &Tile::Paint(input), name, input.label(), |_| None).0
                    })
                    .inner
                    .on_disabled_hover_text(NO_GYRO_REASON)
                } else {
                    let (r, _) =
                        tile_response(ui, &Tile::Paint(input), name, input.label(), |_| None);
                    if r.clicked() {
                        clicked = Some(Tile::Paint(input));
                    }
                    r
                };
                menu.attach(ui, &r, editor, &Tile::Paint(input), name);
            }
        });
        if query.is_empty() {
            super::roomview::library_section(ui, editor);
        }
    }
    (shown_any, clicked)
}

fn tint_and_speed(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    id: &str,
    color: Option<[f32; 4]>,
    speed: f32,
) {
    if let Some(color) = color {
        tint(ui, editor, id, color);
    }
    let mut sp = speed;
    ui.horizontal(|ui| {
        let r = ui.add(egui::Slider::new(&mut sp, 0.0..=4.0).text("Speed"));
        let speed_address = format!("/source/{id}/speed");
        crate::editor::panels::param_menu::param_menu(
            &r,
            editor,
            &speed_address,
            Some((0.0, 4.0)),
            crate::editor::panels::param_menu::plain,
        );
        drag_kin(editor, id, &r, |k| {
            if let SourceKind::Room { speed, .. } = k {
                *speed = sp;
            }
        });
        midi_learn_button(ui, editor, &format!("/source/{id}/speed"), MidiMode::Fader);
    });
}

/// The colour the effect of source `id` is drawn in.
fn tint(ui: &mut egui::Ui, editor: &mut Editor, id: &str, color: [f32; 4]) {
    let mut c = color;
    ui.horizontal(|ui| {
        let label = ui.label("Tint");
        let cr = ui
            .color_edit_button_rgba_unmultiplied(&mut c)
            .labelled_by(label.id);
        #[allow(clippy::float_cmp)]
        if cr.changed() && c != color {
            edit_kin(editor, id, false, |k| {
                if let SourceKind::Room { color, .. } = k {
                    *color = c;
                }
            });
        }
        super::super::finish_drag(editor, &cr);
        crate::editor::panels::param_menu::colour_menu(&cr, editor, id);
    });
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::project::demo_project;

    /// The source a room effect put on `projector` shows, when that fills its frame.
    fn snow_on(editor: &Editor, projector: &str) -> Option<String> {
        editor
            .project
            .surfaces_for_output(projector)
            .into_iter()
            .find(|s| {
                matches!(
                    editor.project.source(&s.source).map(|src| &src.kind),
                    Some(SourceKind::Room { projector: p, effect: RoomEffect::Snow, .. })
                        if p == projector
                )
            })
            .map(|s| s.source.clone())
    }

    #[test]
    fn a_room_effect_from_the_library_covers_every_scanned_projector() {
        let mut editor = Editor::new(demo_project(), None);
        for projector in ["left", "right"] {
            editor
                .scans
                .put(lumap_session::scan::leaning_scan(projector));
        }
        let surface = apply_room_effect(&mut editor, "left", RoomEffect::Snow).unwrap();
        assert_eq!(editor.project.surface(&surface).unwrap().output, "left");
        assert!(editor.status.contains("whole room: 2 projectors"));
        let (left, right) = (
            snow_on(&editor, "left").unwrap(),
            snow_on(&editor, "right").unwrap(),
        );
        assert_ne!(left, right, "each projector draws through its own scan");
        assert_eq!(whole::shown_on(&editor, &left), Some(ShowOn::WholeRoom));
        assert_eq!(
            show_on_label(&ShowOn::WholeRoom),
            "Whole room (every scanned projector)"
        );
        assert_eq!(show_on_label(&ShowOn::Projector("left".into())), "left");
        // An edit in the inspector reaches the whole family, as one step back.
        edit_kin(&mut editor, &left, true, |k| {
            if let SourceKind::Room { speed, .. } = k {
                *speed = 2.0;
            }
        });
        let speed = |editor: &Editor, id: &str| match editor.project.source(id).map(|s| &s.kind) {
            Some(SourceKind::Room { speed, .. }) => *speed,
            _ => f32::NAN,
        };
        assert!((speed(&editor, &left) - 2.0).abs() < 1e-6);
        assert!((speed(&editor, &right) - 2.0).abs() < 1e-6);
        assert_eq!(whole::shown_on(&editor, &right), Some(ShowOn::WholeRoom));
        assert!(editor.undo());
        assert!((speed(&editor, &left) - 1.0).abs() < 1e-6);
        assert!((speed(&editor, &right) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn with_one_projector_scanned_an_effect_stays_on_it() {
        let mut editor = Editor::new(demo_project(), None);
        editor.scans.put(lumap_session::scan::leaning_scan("left"));
        apply_room_effect(&mut editor, "left", RoomEffect::Snow).unwrap();
        let left = snow_on(&editor, "left").unwrap();
        assert!(snow_on(&editor, "right").is_none());
        assert!(!editor.status.contains("whole room"));
        assert_eq!(
            whole::shown_on(&editor, &left),
            Some(ShowOn::Projector("left".into()))
        );
        // A lone source is edited the way it always was.
        edit_kin(&mut editor, &left, true, |k| {
            if let SourceKind::Room { speed, .. } = k {
                *speed = 3.0;
            }
        });
        assert!(matches!(
            editor.project.source(&left).map(|s| &s.kind),
            Some(SourceKind::Room { speed, .. }) if (*speed - 3.0).abs() < 1e-6
        ));
        assert!(apply_room_effect(&mut editor, "nowhere", RoomEffect::Snow).is_err());
    }

    #[test]
    fn controller_paint_explains_when_no_gyro_pad_is_connected() {
        let mut editor = Editor::new(demo_project(), None);
        assert!(!editor.has_gyro_pad());
        let surface = apply_paint_effect(&mut editor, "left", PaintInput::Controller).unwrap();
        assert_eq!(editor.project.surface(&surface).unwrap().output, "left");
        assert!(editor.status.contains("PlayStation or gyro-capable"));
    }

    #[test]
    fn frozen_drawing_webcam_dims_and_reports_picture_age() {
        use egui_kittest::kittest::Queryable as _;
        use lumap_sources::live_input::camera::{CameraBackend, CameraInfo, FakeCamera};
        use lumap_sources::Frame;
        use std::sync::Arc;

        let cam = Arc::new(FakeCamera::stepped(
            vec![CameraInfo::new("Desk Cam", "Desk Cam")],
            Arc::new(|n| Frame::solid(32, 18, [100 + (n % 50) as u8, 120, 140, 255])),
        ));
        let mut hub = crate::editor::camera::fakes::listed(CameraHub::new(
            Arc::clone(&cam) as Arc<dyn CameraBackend>
        ));
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while hub.stream("Desk Cam").is_none() {
            assert!(std::time::Instant::now() < deadline, "camera did not open");
            hub.ensure("Desk Cam", std::time::Instant::now());
            hub.tick();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        cam.advance();
        hub.ensure("Desk Cam", std::time::Instant::now());
        let ed = Editor::new(demo_project(), None);
        let mut h = egui_kittest::Harness::builder()
            .with_size(egui::vec2(360.0, 420.0))
            .build_ui_state(
                |ui, (ed, cam_hub, st): &mut (Editor, CameraHub, PanelState)| {
                    if ui.ctx().cumulative_frame_nr() == 0 {
                        crate::theme::apply(ui.ctx());
                        return ui.ctx().request_repaint();
                    }
                    drawing_camera(ui, ed, cam_hub, st);
                },
                (ed, hub, PanelState::default()),
            );
        h.input_mut().time = Some(1.0);
        h.step();
        h.input_mut().time = Some(13.0);
        h.step();
        assert!(h.query_by_label("This picture is 12 s old").is_some());
    }
}
