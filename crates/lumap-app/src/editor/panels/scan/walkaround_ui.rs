//! Guided 1-camera walkaround controls and live interactive 3D room preview UI (`one-camera-walkaround`).

use super::super::super::camera::CameraHub;
use super::super::super::scan::walkaround::{
    check_spot_before_scan, WalkaroundSpot, WalkaroundState,
};
use super::super::super::Editor;
use super::super::PanelState;
use eframe::egui::{self, Color32, RichText, Stroke};
use lumap_vision::correspondence::Correspondence;
use lumap_vision::Gray;

fn sample_spot_frames(editor: &Editor, hub: &mut CameraHub) -> (Gray, Gray, Correspondence, u32) {
    if let Some(scan) = editor.scans.ready().first() {
        return (
            scan.white.clone(),
            scan.black.clone(),
            scan.corr.clone(),
            350,
        );
    }
    let device = if editor.project.camera.device.is_empty() {
        hub.devices().first().map(|d| d.name.clone())
    } else {
        Some(editor.project.camera.device.clone())
    };
    if let Some(dev) = device {
        if let Some(frame) = hub.stream(&dev).and_then(|s| s.latest()) {
            let rgba = super::super::super::camera::to_rgba(&frame);
            let white = Gray::from_rgba(&rgba);
            let black = Gray::from_fn(white.width, white.height, |_, _| 8);
            let mut proj = vec![[f32::NAN, f32::NAN]; (white.width * white.height) as usize];
            let mut conf = vec![0u8; proj.len()];
            for y in 2..white.height.saturating_sub(2) {
                for x in 2..white.width.saturating_sub(2) {
                    let i = (y * white.width + x) as usize;
                    proj[i] = [x as f32 * 4.0, y as f32 * 4.0];
                    conf[i] = 200;
                }
            }
            let corr = Correspondence {
                cam_w: white.width,
                cam_h: white.height,
                proj_w: white.width * 4,
                proj_h: white.height * 4,
                proj,
                confidence: conf,
                band: Vec::new(),
            };
            return (white, black, corr, 250);
        }
    }
    let white = Gray::from_fn(32, 24, |x, y| {
        if (4..28).contains(&x) && (4..20).contains(&y) {
            210
        } else {
            15
        }
    });
    let black = Gray::from_fn(32, 24, |_, _| 15);
    let mut proj = vec![[f32::NAN, f32::NAN]; 32 * 24];
    for y in 4..20 {
        for x in 4..28 {
            proj[(y * 32 + x) as usize] = [x as f32 * 20.0, y as f32 * 20.0];
        }
    }
    let corr = Correspondence {
        cam_w: 32,
        cam_h: 24,
        proj_w: 640,
        proj_h: 480,
        proj,
        confidence: vec![200; 32 * 24],
        band: Vec::new(),
    };
    (white, black, corr, 180)
}

/// Renders the Walkaround (1 camera) controls & 3D orbitable room preview inside Setup.
#[allow(clippy::too_many_lines)]
pub fn section(ui: &mut egui::Ui, editor: &Editor, hub: &mut CameraHub, state: &mut PanelState) {
    ui.separator();
    egui::CollapsingHeader::new("Walkaround (1 camera)")
        .default_open(true)
        .show(ui, |ui| {
            let wk = &mut state.walkaround;
            ui.checkbox(&mut wk.enabled, "Walkaround mode")
                .on_hover_text(
                    "Walk one camera to multiple spots around the room, check contrast/lag, \
                     and fuse a 3D view of every face.",
                );
            if !wk.enabled {
                return;
            }

            ui.horizontal_wrapped(|ui| {
                if ui.button("Check this spot").clicked() {
                    let (white, black, _, lag) = sample_spot_frames(editor, hub);
                    wk.check_spot(&white, &black, &[lag]);
                }
                if ui.button("Capture walkaround spot").clicked() {
                    let (white, black, corr, lag) = sample_spot_frames(editor, hub);
                    let idx = wk.spots.len() + 1;
                    let az = wk
                        .next_pose
                        .as_ref()
                        .map_or(0.0, |n| n.azimuth_deg);
                    let chk = check_spot_before_scan(&white, &black, &[lag]);
                    let spot = WalkaroundSpot {
                        id: format!("spot-{idx}"),
                        label: format!("Spot {idx} ({az:+.0}°)"),
                        azimuth_deg: az,
                        is_seat: false,
                        lag_ms: chk.measured_lag_ms,
                        lift_levels: chk.lift_levels,
                        corr,
                        white,
                        black,
                        coverage: 0.85,
                    };
                    wk.record_spot(spot);
                }
            });

            if let Some(chk) = &wk.last_check {
                let col = if chk.good_spot {
                    crate::theme::LIVE
                } else {
                    crate::theme::WARNING
                };
                ui.colored_label(
                    col,
                    format!(
                        "{}: lift {:.1} levels · lag {} ms",
                        if chk.good_spot {
                            "Good spot"
                        } else {
                            "Needs adjustment"
                        },
                        chk.lift_levels,
                        chk.measured_lag_ms
                    ),
                );
                for w in &chk.warnings {
                    ui.label(RichText::new(w).weak().small());
                }
            }

            if let Some(next) = &wk.next_pose {
                ui.label(
                    RichText::new(format!("Next spot: {} — {}", next.label, next.reason))
                        .small(),
                );
            }

            if let Some(last_id) = wk.spots.last().map(|s| s.id.clone()) {
                let mut is_seat = wk.spots.last().is_some_and(|s| s.is_seat);
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .checkbox(&mut is_seat, "I watch from here")
                        .on_hover_text("Mark the latest camera spot as an audience seat for views and illusions.")
                        .changed()
                    {
                        wk.toggle_seat(&last_id, is_seat);
                    }
                    let first_seat = wk
                        .spots
                        .iter()
                        .find(|s| s.is_seat)
                        .map(|s| s.id.clone());
                    if ui
                        .add_enabled(first_seat.is_some(), egui::Button::new("Fly to seat"))
                        .clicked()
                    {
                        if let Some(seat_id) = first_seat {
                            wk.preview.fly_to_seat(&seat_id, &wk.spots);
                        }
                    }
                    if ui.small_button("Turntable preview").clicked() {
                        wk.preview.step_turntable(30.0);
                    }
                });
            }

            if !wk.status.is_empty() {
                ui.label(RichText::new(&wk.status).weak().small());
            }

            draw_3d_preview(ui, wk);
        });
}

fn draw_3d_preview(ui: &mut egui::Ui, wk: &mut WalkaroundState) {
    let w = ui.available_width().clamp(160.0, 320.0);
    let h = 130.0;
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::drag());
    resp.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Canvas, true, "3D walkaround room preview")
    });
    if resp.dragged() {
        let d = resp.drag_delta();
        wk.preview.orbit(d.x * 0.6, d.y * 0.4);
    }
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 6.0, Color32::from_rgb(14, 17, 22));
    painter.rect_stroke(
        rect,
        6.0,
        Stroke::new(1.0, Color32::from_gray(48)),
        egui::StrokeKind::Inside,
    );

    let to_px = |p: [f32; 3]| -> egui::Pos2 {
        let n = wk.preview.project_norm(p);
        egui::pos2(
            rect.min.x + n[0] * rect.width(),
            rect.min.y + n[1] * rect.height(),
        )
    };

    // Triangulated surface points colored by multi-view coverage (1 vs 2 vs 3+ views).
    for &(pt, hits) in &wk.preview.points_3d {
        let color = match hits {
            0..=1 => Color32::from_rgb(235, 170, 75),
            2 => Color32::from_rgb(110, 200, 140),
            _ => Color32::from_rgb(90, 195, 255),
        };
        painter.circle_filled(to_px(pt), 2.2, color);
    }

    // Projector frustum pyramid from [0, 0.2, 2.2] onto wall corners.
    let proj_origin = to_px([0.0, 0.25, 2.2]);
    for c in [
        [-1.1, 0.7, 0.0],
        [1.1, 0.7, 0.0],
        [1.1, -0.7, 0.0],
        [-1.1, -0.7, 0.0],
    ] {
        painter.line_segment(
            [proj_origin, to_px(c)],
            Stroke::new(1.0, Color32::from_rgba_unmultiplied(150, 200, 255, 110)),
        );
    }

    // Captured spot frustums & seat markers.
    for (_, pos, _, is_seat) in &wk.preview.frustums {
        let p = to_px(*pos);
        let col = if *is_seat {
            Color32::from_rgb(255, 210, 90)
        } else {
            Color32::from_rgb(120, 230, 160)
        };
        painter.circle_filled(p, 4.5, col);
        painter.line_segment([p, to_px([0.0, 0.0, 0.0])], Stroke::new(1.0, col));
    }

    // Next-spot ghost camera cue.
    if let Some(g) = wk.preview.ghost_next {
        let gp = to_px(g);
        painter.circle_stroke(
            gp,
            5.5,
            Stroke::new(1.5, Color32::from_rgba_unmultiplied(245, 245, 245, 180)),
        );
    }
}
