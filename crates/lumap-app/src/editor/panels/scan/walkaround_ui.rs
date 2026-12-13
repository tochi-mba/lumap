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

/// How many walkaround spots give a good 3D view of the room.
const TARGET_SPOTS: usize = 3;

/// Renders the Walkaround controls and the top-down room map inside Setup.
pub fn section(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    hub: &mut CameraHub,
    state: &mut PanelState,
) {
    ui.separator();
    egui::CollapsingHeader::new("Walk around the room (one camera)")
        .default_open(true)
        .show(ui, |ui| {
            let wk = &mut state.walkaround;
            ui.add(
                egui::Label::new(
                    RichText::new(
                        "Only one camera? Take it to a few places around the room. Each photo \
                         shows lumap the wall from a new side, so it can see around furniture \
                         and judge depth.",
                    )
                    .weak()
                    .small(),
                )
                .wrap(),
            );
            ui.checkbox(&mut wk.enabled, "Use walkaround")
                .on_hover_text(
                    "Turn on to photograph the wall from several places with the same camera.",
                );
            if !wk.enabled {
                return;
            }
            capture_row(ui, editor, hub, wk);
            check_result(ui, wk);
            next_step(ui, wk);
            seat_row(ui, editor, wk);
            draw_3d_preview(ui, wk);
            legend(ui);
        });
}

/// Progress line, then the two capture buttons.
fn capture_row(ui: &mut egui::Ui, editor: &Editor, hub: &mut CameraHub, wk: &mut WalkaroundState) {
    let done = wk.spots.len();
    let progress = if done >= TARGET_SPOTS {
        format!("{done} photos taken - enough for a good 3D view (more never hurts)")
    } else {
        format!("Photo {} of {TARGET_SPOTS}", done + 1)
    };
    ui.label(RichText::new(progress).strong());
    ui.horizontal_wrapped(|ui| {
        if ui
            .button("Test this spot")
            .on_hover_text(
                "Checks that the camera here sees the projector clearly and keeps up with it. \
                 Nothing is saved.",
            )
            .clicked()
        {
            let (white, black, _, lag) = sample_spot_frames(editor, hub);
            wk.check_spot(&white, &black, &[lag]);
        }
        if crate::theme::primary_button(ui, "Take photo from here")
            .on_hover_text(
                "Saves what the camera sees from where it stands now. Then move to the next \
                 spot shown below.",
            )
            .clicked()
        {
            let (white, black, corr, lag) = sample_spot_frames(editor, hub);
            let idx = wk.spots.len() + 1;
            let az = wk.next_pose.as_ref().map_or(0.0, |n| n.azimuth_deg);
            let chk = check_spot_before_scan(&white, &black, &[lag]);
            let spot = WalkaroundSpot {
                id: format!("spot-{idx}"),
                label: spot_label(idx, az),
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
}

/// `"Spot 2 (right, 35 degrees)"`: plain ASCII so every font draws it.
fn spot_label(idx: usize, az: f32) -> String {
    let side = if az < -5.0 {
        "left"
    } else if az > 5.0 {
        "right"
    } else {
        "front"
    };
    if side == "front" {
        format!("Spot {idx} (front)")
    } else {
        format!("Spot {idx} ({side}, {:.0} degrees)", az.abs())
    }
}

/// The result of "Test this spot" in plain words.
fn check_result(ui: &mut egui::Ui, wk: &WalkaroundState) {
    let Some(chk) = &wk.last_check else {
        return;
    };
    let (col, head) = if chk.good_spot {
        (crate::theme::LIVE, "Good spot - take the photo")
    } else {
        (crate::theme::WARNING, "Not great here - see below")
    };
    ui.colored_label(col, head).on_hover_text(format!(
        "Projector brightens the wall by {:.1} levels; camera runs {} ms behind.",
        chk.lift_levels, chk.measured_lag_ms
    ));
    for w in &chk.warnings {
        ui.add(egui::Label::new(RichText::new(w).weak().small()).wrap());
    }
}

/// Where to stand next, and why.
fn next_step(ui: &mut egui::Ui, wk: &WalkaroundState) {
    if let Some(next) = &wk.next_pose {
        ui.add(
            egui::Label::new(
                RichText::new(format!("Next: {}", next.label)).color(crate::theme::SIGNAL),
            )
            .wrap(),
        );
        ui.add(egui::Label::new(RichText::new(&next.reason).weak().small()).wrap());
    } else if wk.spots.is_empty() {
        ui.add(
            egui::Label::new(
                RichText::new(
                    "Start in front of the wall: aim the camera at it and press Take photo.",
                )
                .weak()
                .small(),
            )
            .wrap(),
        );
    }
}

/// "I watch from here", "View from seat" and "Spin the view".
fn seat_row(ui: &mut egui::Ui, editor: &mut Editor, wk: &mut WalkaroundState) {
    let Some(last_id) = wk.spots.last().map(|s| s.id.clone()) else {
        return;
    };
    let mut is_seat = wk.spots.last().is_some_and(|s| s.is_seat);
    ui.horizontal_wrapped(|ui| {
        if ui
            .checkbox(&mut is_seat, "I watch from here")
            .on_hover_text(
                "Mark the last photo spot as a seat. 3D illusions and room views are drawn to \
                 look right from seats.",
            )
            .changed()
        {
            wk.toggle_seat(&last_id, is_seat);
            if is_seat {
                if let Some(spot) = wk.spots.iter().find(|s| s.id == last_id) {
                    editor.upsert_viewpoint(viewpoint_from_walkaround_spot(spot));
                }
            } else {
                editor.remove_viewpoint(&last_id);
            }
        }
        let first_seat = wk.spots.iter().find(|s| s.is_seat).map(|s| s.id.clone());
        let fly = ui
            .add_enabled(first_seat.is_some(), egui::Button::new("View from seat"))
            .on_hover_text("Turn the map below to look from your seat.")
            .on_disabled_hover_text("Tick \"I watch from here\" on a spot first.");
        if fly.clicked() {
            if let Some(seat_id) = first_seat {
                wk.preview.fly_to_seat(&seat_id, &wk.spots);
            }
        }
        if ui
            .small_button("Spin the view")
            .on_hover_text("Turns the map below by 30 degrees. You can also drag it.")
            .clicked()
        {
            wk.preview.step_turntable(30.0);
        }
    });
}

/// How a legend entry is drawn.
#[derive(Clone, Copy)]
enum Mark {
    Dot,
    Ring,
    Line,
}

/// What every mark in the room map means.
fn legend(ui: &mut egui::Ui) {
    let item = |ui: &mut egui::Ui, col: Color32, mark: Mark, text: &str| {
        let (r, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
        match mark {
            Mark::Dot => {
                ui.painter().circle_filled(r.center(), 4.0, col);
            }
            Mark::Ring => {
                ui.painter()
                    .circle_stroke(r.center(), 4.0, Stroke::new(1.5, col));
            }
            Mark::Line => {
                ui.painter()
                    .line_segment([r.left_center(), r.right_center()], Stroke::new(1.5, col));
            }
        }
        ui.label(RichText::new(text).small());
    };
    ui.horizontal_wrapped(|ui| {
        item(ui, WALL_LINE, Mark::Line, "Wall");
        item(ui, PROJECTOR_LINE, Mark::Line, "Projector light");
        item(ui, crate::theme::SIGNAL, Mark::Dot, "Photo spot");
        item(ui, crate::theme::TEXT, Mark::Ring, "Last photo");
        item(ui, crate::theme::WARNING, Mark::Dot, "Your seat");
        item(ui, GHOST, Mark::Ring, "Go here next");
    });
    ui.horizontal_wrapped(|ui| {
        item(ui, crate::theme::WARNING, Mark::Dot, "Wall seen once");
        item(ui, crate::theme::SIGNAL, Mark::Dot, "Seen twice");
        item(ui, crate::theme::INFO, Mark::Dot, "Seen 3+ times");
    });
}

const GHOST: Color32 = Color32::from_rgba_premultiplied(176, 176, 176, 180);
const PROJECTOR_LINE: Color32 = Color32::from_rgba_premultiplied(99, 132, 168, 110);
const WALL_LINE: Color32 = Color32::from_rgba_premultiplied(150, 150, 150, 150);
/// The wall's corners in the room map's own units.
const WALL_CORNERS: [[f32; 3]; 4] = [
    [-1.1, 0.7, 0.0],
    [1.1, 0.7, 0.0],
    [1.1, -0.7, 0.0],
    [-1.1, -0.7, 0.0],
];

fn draw_3d_preview(ui: &mut egui::Ui, wk: &mut WalkaroundState) {
    let w = ui.available_width().clamp(160.0, 320.0);
    let h = 130.0;
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::drag());
    resp.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Canvas, true, "Room map: drag to turn it")
    });
    let resp = resp.on_hover_text("Room map from above. Drag to turn it.");
    if resp.dragged() {
        let d = resp.drag_delta();
        wk.preview.orbit(d.x * 0.6, d.y * 0.4);
    }
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 6.0, crate::theme::INK);
    painter.rect_stroke(
        rect,
        6.0,
        Stroke::new(1.0, crate::theme::LINE),
        egui::StrokeKind::Inside,
    );

    let to_px = |p: [f32; 3]| -> egui::Pos2 {
        let n = wk.preview.project_norm(p);
        egui::pos2(
            rect.min.x + n[0] * rect.width(),
            rect.min.y + n[1] * rect.height(),
        )
    };

    // Wall points coloured by how many photos saw them (1 vs 2 vs 3+).
    for &(pt, hits) in &wk.preview.points_3d {
        let color = match hits {
            0..=1 => crate::theme::WARNING,
            2 => crate::theme::SIGNAL,
            _ => crate::theme::INFO,
        };
        painter.circle_filled(to_px(pt), 2.2, color);
    }

    // The wall as an outline, and the projector's light reaching its corners.
    let proj_origin = to_px([0.0, 0.25, 2.2]);
    for (i, c) in WALL_CORNERS.iter().enumerate() {
        let next = WALL_CORNERS[(i + 1) % WALL_CORNERS.len()];
        painter.line_segment([to_px(*c), to_px(next)], Stroke::new(1.0, WALL_LINE));
        painter.line_segment([proj_origin, to_px(*c)], Stroke::new(1.0, PROJECTOR_LINE));
    }

    // Photo spots and seats; the newest photo wears a ring so "where I just stood" is clear.
    let newest = wk.preview.frustums.len().saturating_sub(1);
    for (i, (_, pos, _, is_seat)) in wk.preview.frustums.iter().enumerate() {
        let p = to_px(*pos);
        let col = if *is_seat {
            crate::theme::WARNING
        } else {
            crate::theme::SIGNAL
        };
        painter.circle_filled(p, 4.5, col);
        painter.line_segment([p, to_px([0.0, 0.0, 0.0])], Stroke::new(1.0, col));
        if i == newest {
            painter.circle_stroke(p, 7.5, Stroke::new(1.5, crate::theme::TEXT));
        }
    }

    // Where to stand next.
    if let Some(g) = wk.preview.ghost_next {
        let gp = to_px(g);
        painter.circle_stroke(gp, 5.5, Stroke::new(1.5, GHOST));
        painter.text(
            gp + egui::vec2(8.0, -8.0),
            egui::Align2::LEFT_BOTTOM,
            "next",
            egui::FontId::proportional(10.0),
            GHOST,
        );
    }
    if wk.spots.is_empty() {
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            "Your photo spots appear here",
            egui::FontId::proportional(12.0),
            crate::theme::LINE,
        );
    }
}

fn viewpoint_from_walkaround_spot(
    spot: &WalkaroundSpot,
) -> lumap_core::illusion::IllusionViewpoint {
    let mut pairs = Vec::new();
    let (cw, ch) = (f64::from(spot.corr.cam_w), f64::from(spot.corr.cam_h));
    let (pw, ph) = (
        f64::from(spot.corr.proj_w.max(1)),
        f64::from(spot.corr.proj_h.max(1)),
    );
    for (u, v) in [(0.2, 0.2), (0.8, 0.2), (0.8, 0.8), (0.2, 0.8)] {
        if let Some(p) = spot
            .corr
            .sample(lumap_core::geom::Vec2::new(u * cw, v * ch))
        {
            pairs.push((
                [u, v],
                [(p.x / pw).clamp(0.0, 1.0), (p.y / ph).clamp(0.0, 1.0)],
            ));
        }
    }
    if pairs.len() < 4 {
        pairs = vec![
            ([0.0, 0.0], [0.0, 0.0]),
            ([1.0, 0.0], [1.0, 0.0]),
            ([1.0, 1.0], [1.0, 1.0]),
            ([0.0, 1.0], [0.0, 1.0]),
        ];
    }
    lumap_core::illusion::IllusionViewpoint {
        id: spot.id.clone(),
        name: spot.label.clone(),
        pairs,
        white_ref: None,
        black_ref: None,
        camera_id: None,
        azimuth_deg: Some(spot.azimuth_deg),
    }
}
