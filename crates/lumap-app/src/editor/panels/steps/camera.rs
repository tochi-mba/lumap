//! The camera in Setup: pick it, look through it to aim it, and start a scan of the room (the
//! scan itself plays in the scan sheet, `panels::scan`).

use super::super::super::camera::{CameraHub, CameraStatus};
use super::super::super::scan::Kind;
use super::super::super::Editor;
use super::super::{Actions, PanelState};
use eframe::egui::{self, RichText, Stroke};
use std::time::Instant;

/// How often the preview texture refreshes.
const PREVIEW_EVERY: f64 = 0.1;

/// The Camera card at the bottom of Setup's projector list.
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
    ui.horizontal(|ui| {
        egui::ComboBox::from_label("Camera")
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
    ui.horizontal(|ui| {
        ui.toggle_value(&mut state.camera_preview, "Look through it")
            .on_hover_text("Shows the camera's picture here, to aim it at the wall");
        match hub.status() {
            CameraStatus::On { .. } => {
                crate::theme::pill(ui, "on", false);
            }
            CameraStatus::Starting => {
                crate::theme::pill(ui, "starting", false);
            }
            CameraStatus::Failed(e) => {
                crate::theme::pill(ui, "problem", true).on_hover_text(e);
            }
            CameraStatus::Off => {}
        }
    });
    if state.camera_preview {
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
        if scanned > 0
            && ui
                .button("Check alignment")
                .on_hover_text("A two-second check per projector")
                .clicked()
        {
            actions.scan = Some((Kind::Drift, None));
        }
    });
    controller_scan_controls(ui, editor, state, actions);
}

fn controller_scan_controls(
    ui: &mut egui::Ui,
    editor: &Editor,
    state: &mut PanelState,
    actions: &mut Actions,
) {
    use super::super::super::scan::beacon::{describe_location, BeaconView};
    let connected = editor.game.gamepad_state.connected || editor.game.gamepad_state.hid_connected;
    let located = editor.project.game.located_controllers();
    if !connected && located.is_empty() && editor.game.beacon_view.is_none() {
        return;
    }
    let locate_label =
        if let lumap_core::game::LampTarget::Pad(idx) = editor.project.game.lightbar.target {
            format!("Locate Pad {}", idx + 1)
        } else if editor.game.gamepad_state.hid_count > 1 {
            format!(
                "Locate all {} controllers",
                editor.game.gamepad_state.hid_count
            )
        } else {
            "Locate controller".to_string()
        };
    ui.add_space(4.0);
    if connected {
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut state.locate_after_scan, "Also locate controller light")
                .on_hover_text(
                    "Turns each controller lightbar off -> white -> off right after scanning to \
                     pin every in-view prop pad safely.",
                );
            if matches!(editor.game.beacon_view, Some(BeaconView::Running(_))) {
                if ui.small_button("Stop locate").clicked() {
                    actions.locate_controller = Some(false);
                }
            } else if ui
                .small_button(&locate_label)
                .on_hover_text("Run optical beacon scan for the controller(s)")
                .clicked()
            {
                actions.locate_controller = Some(true);
            }
        });
    }
    match &editor.game.beacon_view {
        Some(BeaconView::Running(msg)) => {
            ui.ctx().request_repaint();
            ui.label(
                RichText::new(msg.as_str())
                    .color(crate::theme::SIGNAL)
                    .small(),
            );
        }
        Some(BeaconView::Failed(why)) => {
            ui.label(RichText::new(why).color(crate::theme::LIVE).small());
        }
        None => {
            if !located.is_empty() {
                let text = located
                    .iter()
                    .map(|l| describe_location(l))
                    .collect::<Vec<_>>()
                    .join(" · ");
                ui.label(RichText::new(text).weak().small());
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
            let image = egui::ColorImage::from_rgba_unmultiplied(
                [f.width as usize, f.height as usize],
                &f.rgba,
            );
            let tex = ui
                .ctx()
                .load_texture("camera-preview", image, egui::TextureOptions::LINEAR);
            state.camera_tex = Some((t, tex));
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
        let points: Vec<egui::Pos2> = scan
            .map
            .footprint()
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
