//! The camera in Setup: pick it, look through it to aim it, and start a scan of the room (the
//! scan itself plays in the scan sheet, `panels::scan`).

use super::super::super::camera::{CameraHub, CameraStatus};
use super::super::super::scan::Kind;
use super::super::super::Editor;
use super::super::scan::CAREFULLY;
use super::super::{Actions, PanelState};
use eframe::egui::{self, RichText, Stroke};
use std::time::Instant;

/// Inline UI state for Setup's multi-camera list & Add camera sheet.
#[derive(Debug, Default, Clone)]
pub struct CamerasUiState {
    /// Whether the inline Add camera sheet is open.
    pub adding: bool,
    /// Draft human name in the Add camera sheet.
    pub draft_name: String,
    /// Selected OS device name in the Add camera sheet.
    pub draft_device: String,
    /// Chosen purpose/role in the Add camera sheet.
    pub draft_role: lumap_core::project::CameraRole,
    /// Active inline rename `(slot_id, draft_text)`.
    pub renaming: Option<(String, String)>,
}

/// How often the preview texture refreshes.
const PREVIEW_EVERY: f64 = 0.1;

/// Renders configured camera role rows and the `"+ Add camera"` inline sheet.
#[allow(clippy::too_many_lines)]
fn cameras_list_and_add_sheet(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    hub: &CameraHub,
    state: &mut PanelState,
    names: &[String],
) {
    use lumap_core::project::{CameraKind, CameraRole, CameraSlot};
    let slots = editor.project.camera.views.clone();
    if !slots.is_empty() {
        ui.separator();
        ui.label(RichText::new("Additional & role cameras").weak().small());
    }
    for slot in &slots {
        let dev = slot.kind.device_name();
        let st = hub.status_for(dev);
        ui.group(|ui| {
            ui.horizontal_wrapped(|ui| {
                let is_renaming = state
                    .cameras_ui
                    .renaming
                    .as_ref()
                    .is_some_and(|(id, _)| id == &slot.id);
                if is_renaming {
                    if let Some((_, draft)) = &mut state.cameras_ui.renaming {
                        let lbl = ui.label(format!("Rename {}", slot.id));
                        ui.add(egui::TextEdit::singleline(draft).desired_width(110.0))
                            .labelled_by(lbl.id);
                    }
                    if ui.small_button("Save name").clicked() {
                        if let Some((rid, draft)) = state.cameras_ui.renaming.take() {
                            let next = draft.trim().to_string();
                            if !next.is_empty() {
                                editor.edit(|p| {
                                    if let Some(v) = p.camera.views.iter_mut().find(|v| v.id == rid)
                                    {
                                        v.name = next;
                                    }
                                });
                            }
                        }
                    }
                } else {
                    ui.strong(&slot.name);
                    match st {
                        CameraStatus::On { .. } => {
                            crate::theme::pill_tone(ui, "on", crate::theme::PillTone::Signal);
                        }
                        CameraStatus::Starting => {
                            crate::theme::pill_tone(
                                ui,
                                "starting",
                                crate::theme::PillTone::Warning,
                            );
                        }
                        CameraStatus::Frozen { .. } => {
                            crate::theme::pill_tone(ui, "frozen", crate::theme::PillTone::Live);
                        }
                        CameraStatus::Failed(_) => {
                            crate::theme::pill_tone(ui, "problem", crate::theme::PillTone::Live);
                        }
                        CameraStatus::Off => {
                            ui.label(RichText::new("idle").weak().small());
                        }
                    }
                    if ui
                        .small_button(format!("Rename {}", slot.name))
                        .on_hover_text("Rename this camera")
                        .clicked()
                    {
                        state.cameras_ui.renaming = Some((slot.id.clone(), slot.name.clone()));
                    }
                }
            });
            ui.horizontal_wrapped(|ui| {
                let mut role = slot.role;
                egui::ComboBox::from_label(format!("Role for {}", slot.id))
                    .selected_text(role.label())
                    .show_ui(ui, |ui| {
                        for r in CameraRole::ALL {
                            ui.selectable_value(&mut role, r, r.purpose());
                        }
                    });
                if role != slot.role {
                    let sid = slot.id.clone();
                    editor.edit(move |p| {
                        if let Some(v) = p.camera.views.iter_mut().find(|v| v.id == sid) {
                            v.role = role;
                        }
                    });
                }
                if ui.small_button(format!("Remove {}", slot.id)).clicked() {
                    let sid = slot.id.clone();
                    editor.edit(move |p| p.camera.views.retain(|v| v.id != sid));
                }
            });
        });
    }

    if !state.cameras_ui.adding {
        if ui
            .small_button("+ Add camera")
            .on_hover_text("Assign another camera (second view, audience seat, desk paint, film)")
            .clicked()
        {
            state.cameras_ui.adding = true;
            if state.cameras_ui.draft_device.is_empty() && !names.is_empty() {
                state.cameras_ui.draft_device = names.last().cloned().unwrap_or_default();
            }
            if state.cameras_ui.draft_name.is_empty() {
                state.cameras_ui.draft_name = "Second view".into();
            }
            if state.cameras_ui.draft_role == CameraRole::Main {
                state.cameras_ui.draft_role = CameraRole::SecondView;
            }
        }
        return;
    }

    ui.group(|ui| {
        ui.strong("Add camera");
        if !names.is_empty() {
            if !names.contains(&state.cameras_ui.draft_device) {
                state.cameras_ui.draft_device.clone_from(&names[0]);
            }
            egui::ComboBox::from_label("Device")
                .selected_text(&state.cameras_ui.draft_device)
                .show_ui(ui, |ui| {
                    for n in names {
                        ui.selectable_value(&mut state.cameras_ui.draft_device, n.clone(), n);
                    }
                });
        }
        egui::ComboBox::from_label("Purpose")
            .selected_text(state.cameras_ui.draft_role.label())
            .show_ui(ui, |ui| {
                for r in CameraRole::ALL {
                    ui.selectable_value(&mut state.cameras_ui.draft_role, r, r.purpose());
                }
            });
        ui.horizontal(|ui| {
            let lbl = ui.label("Camera name");
            ui.add(
                egui::TextEdit::singleline(&mut state.cameras_ui.draft_name).desired_width(140.0),
            )
            .labelled_by(lbl.id);
        });
        ui.horizontal(|ui| {
            if crate::theme::primary_button(ui, "Save camera").clicked() {
                let raw_name = state.cameras_ui.draft_name.trim().to_string();
                let name = if raw_name.is_empty() {
                    state.cameras_ui.draft_role.label().to_string()
                } else {
                    raw_name
                };
                let base_id = name
                    .to_ascii_lowercase()
                    .chars()
                    .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
                    .collect::<String>()
                    .trim_matches('-')
                    .to_string();
                let base_id = if base_id.is_empty() {
                    "cam".to_string()
                } else {
                    base_id
                };
                let mut id = base_id.clone();
                let mut idx = 2usize;
                while editor.project.camera.views.iter().any(|v| v.id == id) {
                    id = format!("{base_id}-{idx}");
                    idx += 1;
                }
                let dev = if state.cameras_ui.draft_device.is_empty() {
                    names.first().cloned().unwrap_or_default()
                } else {
                    state.cameras_ui.draft_device.clone()
                };
                let role = state.cameras_ui.draft_role;
                editor.edit(move |p| {
                    p.camera.views.push(CameraSlot {
                        id,
                        name,
                        kind: CameraKind::Device { device: dev },
                        role,
                        view: lumap_core::camview::CameraView::default(),
                    });
                });
                state.cameras_ui.adding = false;
                state.cameras_ui.draft_name.clear();
            }
            if ui.button("Cancel camera").clicked() {
                state.cameras_ui.adding = false;
            }
        });
    });
}

/// The Camera card at the bottom of Setup's projector list.
#[allow(clippy::too_many_lines)]
pub fn card(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    hub: &mut CameraHub,
    state: &mut PanelState,
    actions: &mut Actions,
) {
    crate::theme::section_header(ui, "Camera");
    let names: Vec<String> = hub.devices().iter().map(|d| d.name.clone()).collect();
    if names.is_empty() && hub.looking() {
        // The cameras are listed on a thread of their own: the list is a few frames away.
        looking(ui);
        return;
    }
    if names.is_empty() {
        ui.label(
            RichText::new(
                "No camera found. A webcam that sees the wall lets lumap scan the room, find \
                 surfaces and react to people.",
            )
            .weak()
            .small(),
        );
        if ui.button("Look for cameras again").clicked() {
            hub.refresh();
        }
        return;
    }
    let chosen = editor.project.camera.device.clone();
    let shown = if chosen.is_empty() {
        format!("{} (first camera)", names[0])
    } else {
        chosen.clone()
    };
    ui.horizontal_wrapped(|ui| {
        let cb_w = (ui.available_width() - 96.0).clamp(90.0, 175.0);
        egui::ComboBox::from_label("Camera")
            .width(cb_w)
            .truncate()
            .selected_text(shown)
            .show_ui(ui, |ui| {
                for n in &names {
                    if ui.selectable_label(*n == chosen, n).clicked() {
                        let n = n.clone();
                        editor.edit(move |p| p.camera.device = n);
                    }
                }
            });
        if ui
            .small_button("Refresh")
            .on_hover_text("Look for cameras again")
            .clicked()
        {
            hub.refresh();
        }
    });
    if hub.looking() {
        looking(ui);
    }
    let device = if chosen.is_empty() {
        names[0].clone()
    } else {
        chosen
    };
    let status = hub.status();
    ui.horizontal_wrapped(|ui| {
        ui.toggle_value(&mut state.camera_preview, "Look through it")
            .on_hover_text("Shows the camera's picture here, to aim it at the wall");
        match &status {
            CameraStatus::On { .. } => {
                crate::theme::pill_tone(ui, "on", crate::theme::PillTone::Signal);
            }
            CameraStatus::Starting => {
                crate::theme::pill_tone(ui, "starting", crate::theme::PillTone::Warning);
            }
            CameraStatus::Failed(e) => {
                crate::theme::pill_tone(ui, "problem", crate::theme::PillTone::Live)
                    .on_hover_text(e);
            }
            CameraStatus::Frozen { same_frames, .. } => {
                crate::theme::pill_tone(ui, "frozen", crate::theme::PillTone::Live).on_hover_text(
                    format!("Camera has sent {same_frames} identical frames in a row"),
                );
            }
            CameraStatus::Off => {}
        }
    });
    if matches!(
        status,
        CameraStatus::Failed(_) | CameraStatus::Frozen { .. }
    ) {
        let problem = hub.problem(&device);
        if let Some(rec) = super::super::scan::preflight::classify_camera_problem(
            &status,
            problem.as_deref(),
            !names.is_empty(),
        ) {
            super::super::scan::preflight::recovery_card(ui, &rec, &names, editor, hub, actions);
        }
    }
    ui.horizontal_wrapped(|ui| {
        let mut hold = state.camera_hold.is_some();
        let hold_resp = ui
            .checkbox(&mut hold, "Keep the camera open")
            .on_hover_text("Hold the camera open for up to 30 minutes between scans and photos");
        if hold_resp.changed() {
            actions.camera_hold_toggle = true;
        }
        if let Some(until) = state.camera_hold {
            if let Some(rem) = until.checked_duration_since(Instant::now()) {
                let mins = (rem.as_secs_f64() / 60.0).ceil().max(1.0) as u64;
                ui.label(RichText::new(format!("{mins} min left")).weak().small());
            }
        }
        let mut busy = state.camera_busy;
        if ui
            .checkbox(&mut busy, "Camera busy")
            .on_hover_text(
                "Release the camera for another app while leaving the projector show alone",
            )
            .changed()
        {
            actions.camera_busy_toggle = true;
        }
    });
    super::turn::row(ui, editor, hub, &device);
    if state.camera_preview && !state.scan_sheet {
        preview(ui, editor, hub, state, &device);
    }
    let scanned = editor
        .project
        .outputs
        .iter()
        .filter(|o| editor.scans.get(&o.id).is_some())
        .count();
    ui.label(
        RichText::new(if scanned == 0 {
            "Scan the room: each projector shows stripes for about 20 seconds while the camera \
             watches. Then lumap knows exactly where every projector lands."
                .to_string()
        } else {
            format!(
                "{scanned} of {} projector(s) scanned. Scan again after moving anything.",
                editor.project.outputs.len()
            )
        })
        .weak()
        .small(),
    );
    ui.horizontal_wrapped(|ui| {
        if crate::theme::primary_button(ui, "Scan the room")
            .on_hover_text("Keep the camera and projectors still while it runs")
            .clicked()
        {
            actions.scan = Some((Kind::Full, None));
        }
        if ui
            .button("Calibration Studio")
            .on_hover_text("Open Room Calibration Studio (Pre-Flight, Quick Scan, Verify & Refine)")
            .clicked()
        {
            actions.open_calibration_studio = Some(super::super::scan::StudioTab::QuickScan);
        }
        if scanned > 0 {
            if ui
                .button("Check projector drift")
                .on_hover_text("A two-second check per projector")
                .clicked()
            {
                actions.scan = Some((Kind::Drift, None));
            }
            if ui
                .button("Verify & Refine…")
                .on_hover_text("Open Drift, Outline Alignment, Position, Glare & Close-ups")
                .clicked()
            {
                actions.open_calibration_studio = Some(super::super::scan::StudioTab::Verify);
            }
        }
    });
    let has_placed = editor
        .project
        .outputs
        .iter()
        .any(|o| o.enabled && o.placement.is_some());
    if !has_placed && !editor.project.outputs.is_empty() {
        ui.label(
            RichText::new(
                "Tip: select a projector above and pick its Display so the camera can see its stripes.",
            )
            .weak()
            .small(),
        );
    }
    ui.checkbox(&mut state.scan_careful, CAREFULLY)
        .on_hover_text(
        "Photographs each stripe slowly and reads fainter ones: for a room the daylight washes \
             out. Two or three times as long. A bright room is scanned carefully by itself.",
    );
    controller_scan_controls(ui, editor, state, actions);
    cameras_list_and_add_sheet(ui, editor, hub, state, &names);
    super::super::scan::place_by_light::row(ui, editor, hub, state);
    super::super::scan::walkaround_ui::section(ui, editor, hub, state);
}

fn controller_scan_controls(
    ui: &mut egui::Ui,
    editor: &Editor,
    state: &mut PanelState,
    actions: &mut Actions,
) {
    use super::super::super::scan::beacon::{describe_location, BeaconView};
    let connected = editor.game.gamepad_state.connected;
    if !connected
        && editor.project.game.controller_location.is_none()
        && editor.game.beacon_view.is_none()
    {
        return;
    }
    ui.add_space(4.0);
    if connected {
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut state.locate_after_scan, "Also locate controller light")
                .on_hover_text(
                    "Turns the controller lightbar off then white right after scanning to pin its \
                     exact room location.",
                );
            if matches!(editor.game.beacon_view, Some(BeaconView::Running(_))) {
                if ui.small_button("Stop locate").clicked() {
                    actions.locate_controller = Some(false);
                }
            } else if ui
                .small_button("Locate controller")
                .on_hover_text("Run just the ~1 second optical beacon scan for the controller")
                .clicked()
            {
                actions.locate_controller = Some(true);
            }
        });
    }
    match &editor.game.beacon_view {
        Some(BeaconView::Running(msg)) => {
            ui.ctx().request_repaint();
            ui.label(RichText::new(*msg).color(crate::theme::SIGNAL).small());
        }
        Some(BeaconView::Failed(why)) => {
            ui.label(RichText::new(why).color(crate::theme::LIVE).small());
        }
        None => {
            if let Some(loc) = &editor.project.game.controller_location {
                ui.label(RichText::new(describe_location(loc)).weak().small());
            }
        }
    }
}

/// Says the cameras are being listed. The list arrives from a thread of its own, and the hub
/// only takes it in when a frame asks, so this keeps frames coming.
pub fn looking(ui: &mut egui::Ui) {
    ui.label(RichText::new("Looking for cameras…").weak().small());
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_millis(50));
}

/// Under a camera that is not running: why, and that it comes back without being asked. The
/// hub only tries again when a frame asks it to, so this keeps frames coming.
fn still_trying(ui: &mut egui::Ui, hub: &CameraHub, device: &str) {
    if let Some(why) = hub.problem(device) {
        ui.label(RichText::new(why).weak().small());
    }
    ui.label(
        RichText::new("lumap keeps trying: the picture comes back by itself when the camera does.")
            .weak()
            .small(),
    );
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_secs(1));
}

/// The camera's picture, with each scanned projector's footprint outlined in its colour.
fn preview(
    ui: &mut egui::Ui,
    editor: &Editor,
    hub: &mut CameraHub,
    state: &mut PanelState,
    device: &str,
) {
    let now = Instant::now();
    let Some(stream) = hub.ensure(device, now) else {
        // The camera opens on a thread of its own: the picture is a few frames away.
        if hub.starting(device) {
            ui.label(RichText::new("Starting the camera…").weak());
            return;
        }
        ui.label(RichText::new("The camera did not start.").color(crate::theme::LIVE));
        still_trying(ui, hub, device);
        return;
    };
    if hub.problem(device).is_some() {
        ui.label(RichText::new("The camera stopped.").color(crate::theme::LIVE));
        still_trying(ui, hub, device);
    }
    let t = ui.input(|i| i.time);
    let stale = state
        .camera_tex
        .as_ref()
        .is_none_or(|(at, _)| t - *at >= PREVIEW_EVERY);
    if stale {
        if let Some(f) = stream.latest() {
            let image = crate::editor::thumbs::downscale_rgba(&f.rgba, f.width, f.height, 480);
            if let Some((at, tex)) = &mut state.camera_tex {
                tex.set(image, egui::TextureOptions::LINEAR);
                *at = t;
            } else {
                let tex =
                    ui.ctx()
                        .load_texture("camera-preview", image, egui::TextureOptions::LINEAR);
                state.camera_tex = Some((t, tex));
            }
        }
    }
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_secs_f64(PREVIEW_EVERY));
    let Some((_, tex)) = &state.camera_tex else {
        ui.label(RichText::new("Waiting for the camera…").weak());
        return;
    };
    let size = tex.size_vec2();
    let w = ui.available_width().min(320.0);
    let h = w * size.y / size.x.max(1.0);
    let (rect, response) = ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::hover());
    ui.painter().image(
        tex.id(),
        rect,
        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
        egui::Color32::WHITE,
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, "Camera picture"));
    for (index, o) in editor.project.outputs.iter().enumerate() {
        let Some(scan) = editor.scans.get(&o.id) else {
            continue;
        };
        let (cw, ch) = (scan.corr.cam_w as f32, scan.corr.cam_h as f32);
        let ptr = std::sync::Arc::as_ptr(&scan) as usize;
        let cache_id = egui::Id::NULL.with(("lumap-cam-footprint", &o.id));
        let footprint: Vec<lumap_core::geom::Vec2> = ui
            .ctx()
            .data_mut(|d| {
                if let Some((cached_ptr, pts)) =
                    d.get_temp::<(usize, Vec<lumap_core::geom::Vec2>)>(cache_id)
                {
                    if cached_ptr == ptr {
                        return Some(pts);
                    }
                }
                None
            })
            .unwrap_or_else(|| {
                let pts = scan.map.footprint();
                ui.ctx()
                    .data_mut(|d| d.insert_temp(cache_id, (ptr, pts.clone())));
                pts
            });
        let points: Vec<egui::Pos2> = footprint
            .iter()
            .map(|p| {
                egui::pos2(
                    rect.min.x + p.x as f32 / cw * rect.width(),
                    rect.min.y + p.y as f32 / ch * rect.height(),
                )
            })
            .collect();
        if points.len() > 2 {
            ui.painter().add(egui::Shape::closed_line(
                points,
                Stroke::new(2.0, super::super::super::handles::output_color(index)),
            ));
        }
    }
    ui.label(
        RichText::new("Aim it so every projector's picture is inside the frame.")
            .weak()
            .small(),
    );
}
