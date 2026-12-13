//! Multi-camera `"Seen from"` view switcher and corner-drag mapper for Step 2 (Map)
//! (`multicam-map-seen-from`).

use super::super::super::canvas::CanvasState;
use super::super::super::scan::ScanData;
use super::super::super::{Editor, Selection};
use eframe::egui::{self, Color32, Pos2, Rect, Sense, Stroke};
use lumap_core::geom::Vec2;
use lumap_core::warp::WarpKind;
use lumap_vision::correspondence::Correspondence;

/// Which viewpoint Step 2 (Map) is viewing and editing outlines from.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum SeenFrom {
    /// Projector output coordinates (`0..1`).
    #[default]
    Projector,
    /// Main wall camera (`scan.corr` / `scan.map`).
    MainCamera,
    /// Auxiliary calibrated camera view (`scan.views[id]`).
    AuxCamera(String),
}

impl SeenFrom {
    /// Human-readable `ComboBox` label.
    #[must_use]
    pub fn label(&self) -> String {
        match self {
            Self::Projector => "Projector".into(),
            Self::MainCamera => "Main camera".into(),
            Self::AuxCamera(id) => format!("Camera: {id}"),
        }
    }
}

/// Maps normalized `[0..1]` coordinates in `view` back into normalized `[0..1]` projector coordinates.
#[must_use]
pub fn view_norm_to_projector_norm(
    scan: &ScanData,
    seen_from: &SeenFrom,
    view_norm: Vec2,
) -> Option<Vec2> {
    match seen_from {
        SeenFrom::Projector => Some(view_norm),
        SeenFrom::MainCamera => map_cam_norm_to_proj(&scan.corr, view_norm),
        SeenFrom::AuxCamera(id) => scan
            .views
            .get(id)
            .and_then(|v| map_cam_norm_to_proj(&v.corr, view_norm)),
    }
}

/// Maps normalized `[0..1]` projector coordinates into normalized `[0..1]` coordinates in `view`.
#[must_use]
pub fn projector_norm_to_view_norm(
    scan: &ScanData,
    seen_from: &SeenFrom,
    proj_norm: Vec2,
) -> Option<Vec2> {
    match seen_from {
        SeenFrom::Projector => Some(proj_norm),
        SeenFrom::MainCamera => {
            let px = (proj_norm.x * f64::from(scan.corr.proj_w.max(1)))
                .round()
                .clamp(0.0, f64::from(scan.corr.proj_w.saturating_sub(1)))
                as u32;
            let py = (proj_norm.y * f64::from(scan.corr.proj_h.max(1)))
                .round()
                .clamp(0.0, f64::from(scan.corr.proj_h.saturating_sub(1)))
                as u32;
            let c = scan.map.reading(px, py)?;
            Some(Vec2::new(
                (c.x / f64::from(scan.corr.cam_w.max(1))).clamp(0.0, 1.0),
                (c.y / f64::from(scan.corr.cam_h.max(1))).clamp(0.0, 1.0),
            ))
        }
        SeenFrom::AuxCamera(id) => {
            let v = scan.views.get(id)?;
            let px = (proj_norm.x * f64::from(v.corr.proj_w.max(1)))
                .round()
                .clamp(0.0, f64::from(v.corr.proj_w.saturating_sub(1))) as u32;
            let py = (proj_norm.y * f64::from(v.corr.proj_h.max(1)))
                .round()
                .clamp(0.0, f64::from(v.corr.proj_h.saturating_sub(1))) as u32;
            let c = v.map.reading(px, py)?;
            Some(Vec2::new(
                (c.x / f64::from(v.corr.cam_w.max(1))).clamp(0.0, 1.0),
                (c.y / f64::from(v.corr.cam_h.max(1))).clamp(0.0, 1.0),
            ))
        }
    }
}

fn map_cam_norm_to_proj(corr: &Correspondence, view_norm: Vec2) -> Option<Vec2> {
    let cx = view_norm.x.clamp(0.0, 1.0) * f64::from(corr.cam_w.saturating_sub(1));
    let cy = view_norm.y.clamp(0.0, 1.0) * f64::from(corr.cam_h.saturating_sub(1));
    let p = corr.sample(Vec2::new(cx, cy))?;
    Some(Vec2::new(
        (p.x / f64::from(corr.proj_w.max(1))).clamp(0.0, 1.0),
        (p.y / f64::from(corr.proj_h.max(1))).clamp(0.0, 1.0),
    ))
}

/// Returns normalized `[x, y, w, h]` blocks in projector space that are seen ONLY by auxiliary
/// cameras (hatched in Main's view so users know where only a second camera sees).
#[must_use]
pub fn aux_only_hatch_boxes(scan: &ScanData) -> Vec<[f32; 4]> {
    if scan.views.is_empty() {
        return Vec::new();
    }
    let cols = 16u32;
    let rows = 9u32;
    let pw = f64::from(scan.corr.proj_w.max(1));
    let ph = f64::from(scan.corr.proj_h.max(1));
    let mut boxes = Vec::new();
    for gy in 0..rows {
        for gx in 0..cols {
            let px = ((f64::from(gx) + 0.5) / f64::from(cols) * pw).floor() as u32;
            let py = ((f64::from(gy) + 0.5) / f64::from(rows) * ph).floor() as u32;
            let main_sees = scan.map.reading(px, py).is_some();
            let aux_sees = scan.views.values().any(|v| v.map.reading(px, py).is_some());
            if !main_sees && aux_sees {
                boxes.push([
                    gx as f32 / cols as f32,
                    gy as f32 / rows as f32,
                    1.0 / cols as f32,
                    1.0 / rows as f32,
                ]);
            }
        }
    }
    boxes
}

/// Updates corner `corner_idx` (`0..4`) of quad surface `surface_id` by dragging in `seen_from`.
pub fn drag_surface_corner_in_view(
    editor: &mut Editor,
    surface_id: &str,
    corner_idx: usize,
    seen_from: &SeenFrom,
    new_view_norm: Vec2,
) -> bool {
    if corner_idx >= 4 {
        return false;
    }
    let Some(output_id) = editor.project.surface(surface_id).map(|s| s.output.clone()) else {
        return false;
    };
    let Some(scan) = editor.scans.get(&output_id) else {
        return false;
    };
    let Some(proj_norm) = view_norm_to_projector_norm(&scan, seen_from, new_view_norm) else {
        return false;
    };
    let Some(WarpKind::Quad(mut q)) = editor.project.surface(surface_id).map(|s| s.warp.clone())
    else {
        return false;
    };
    q.corners[corner_idx] = proj_norm;
    editor.set_warp(surface_id, WarpKind::Quad(q))
}

/// `"Seen from"` `ComboBox` in Step 2 Map toolbar.
pub fn seen_from_combo(
    ui: &mut egui::Ui,
    editor: &Editor,
    canvas: &mut CanvasState,
    current_projector: Option<&str>,
) {
    let mut options = vec![SeenFrom::Projector, SeenFrom::MainCamera];
    let mut aux_ids: Vec<String> = current_projector
        .and_then(|o| editor.scans.get(o))
        .map(|s| s.views.keys().cloned().collect())
        .unwrap_or_default();
    for slot in &editor.project.camera.views {
        if !aux_ids.contains(&slot.id) {
            aux_ids.push(slot.id.clone());
        }
    }
    aux_ids.sort();
    for id in aux_ids {
        options.push(SeenFrom::AuxCamera(id));
    }

    egui::ComboBox::from_label("Seen from")
        .selected_text(canvas.seen_from.label())
        .show_ui(ui, |ui| {
            for opt in options {
                let lbl = opt.label();
                ui.selectable_value(&mut canvas.seen_from, opt, lbl);
            }
        });
}

/// Draws view-specific hatching for aux-only areas (in Main view) and interactive corner handles
/// mapped from `canvas.seen_from` into projector space.
pub fn draw_seen_from_overlay(
    ui: &mut egui::Ui,
    rect: Rect,
    clip: Rect,
    editor: &mut Editor,
    canvas: &CanvasState,
    scan: &ScanData,
) {
    if matches!(canvas.seen_from, SeenFrom::Projector) {
        return;
    }
    let painter = ui.painter_at(clip);

    // Hatch projector cells seen only by another camera when viewing from Main.
    if canvas.seen_from == SeenFrom::MainCamera {
        for [nx, ny, nw, nh] in aux_only_hatch_boxes(scan) {
            let cell = Rect::from_min_max(
                Pos2::new(
                    rect.min.x + nx * rect.width(),
                    rect.min.y + ny * rect.height(),
                ),
                Pos2::new(
                    rect.min.x + (nx + nw) * rect.width(),
                    rect.min.y + (ny + nh) * rect.height(),
                ),
            );
            painter.line_segment(
                [cell.left_top(), cell.right_bottom()],
                Stroke::new(1.0, Color32::from_rgba_unmultiplied(96, 178, 255, 160)),
            );
        }
    }

    // Interactive corner handles projected into the active camera view.
    let output_id = scan.projector.clone();
    let surfaces: Vec<(String, [Vec2; 4])> = editor
        .project
        .surfaces
        .iter()
        .filter(|s| s.output == output_id)
        .filter_map(|s| match &s.warp {
            WarpKind::Quad(q) => Some((s.id.clone(), q.corners)),
            WarpKind::Bezier(_) => None,
        })
        .collect();

    for (sid, corners) in surfaces {
        let mut pts = [Pos2::ZERO; 4];
        let mut all_ok = true;
        for (i, c) in corners.iter().enumerate() {
            let vn = projector_norm_to_view_norm(scan, &canvas.seen_from, *c).unwrap_or(*c);
            pts[i] = Pos2::new(
                rect.min.x + vn.x as f32 * rect.width(),
                rect.min.y + vn.y as f32 * rect.height(),
            );
            all_ok &= vn.x.is_finite() && vn.y.is_finite();
        }
        if !all_ok {
            continue;
        }
        painter.add(egui::Shape::closed_line(
            pts.to_vec(),
            Stroke::new(1.5, crate::theme::SIGNAL),
        ));
        for (idx, pos) in pts.iter().enumerate() {
            let hrect = Rect::from_center_size(*pos, egui::vec2(14.0, 14.0));
            let resp = ui.interact(
                hrect,
                ui.make_persistent_id(("seen-from-handle", &sid, idx)),
                Sense::drag(),
            );
            resp.widget_info(|| {
                egui::WidgetInfo::labeled(
                    egui::Role::Button,
                    true,
                    format!("{sid} view corner {idx}"),
                )
            });
            painter.circle_filled(*pos, 5.0, crate::theme::SIGNAL);
            if resp.dragged() {
                if let Some(p) = resp.interact_pointer_pos() {
                    let vn = Vec2::new(
                        f64::from((p.x - rect.min.x) / rect.width().max(1.0)),
                        f64::from((p.y - rect.min.y) / rect.height().max(1.0)),
                    );
                    editor.selection = Selection::Surface {
                        id: sid.clone(),
                        mask: None,
                    };
                    drag_surface_corner_in_view(editor, &sid, idx, &canvas.seen_from, vn);
                }
            }
            if resp.drag_stopped() {
                editor.commit();
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::project::demo_project;
    use lumap_vision::{graycode::ScanStats, Gray, Rgba};

    #[test]
    fn drag_surface_corner_in_view_coalesces_until_commit() {
        let mut editor = Editor::new(demo_project(), None);
        let out_id = editor.project.outputs[0].id.clone();
        let surf_id = editor.project.surfaces[0].id.clone();
        let (w, h) = (32u32, 24u32);
        let proj = (0..h)
            .flat_map(|y| (0..w).map(move |x| [x as f32, y as f32]))
            .collect();
        let corr = Correspondence {
            cam_w: w,
            cam_h: h,
            proj_w: w,
            proj_h: h,
            proj,
            confidence: vec![220; (w * h) as usize],
            band: Vec::new(),
        };
        let scan_dir = std::env::temp_dir().join("lumap-map-views-coalesce-test");
        let scan = ScanData::build(
            &out_id,
            scan_dir.clone(),
            "Main Cam",
            corr,
            Gray::from_fn(w, h, |_, _| 200),
            Gray::from_fn(w, h, |_, _| 20),
            &Rgba::new(w, h),
            &ScanStats::default(),
        );
        editor.project.outputs[0].scan = Some(scan_dir.display().to_string());
        editor.scans.put(scan);

        let before = match &editor.project.surface(&surf_id).unwrap().warp {
            WarpKind::Quad(q) => q.corners[0],
            WarpKind::Bezier(_) => panic!("expected quad"),
        };

        assert!(drag_surface_corner_in_view(
            &mut editor,
            &surf_id,
            0,
            &SeenFrom::MainCamera,
            Vec2::new(0.25, 0.25),
        ));
        assert!(drag_surface_corner_in_view(
            &mut editor,
            &surf_id,
            0,
            &SeenFrom::MainCamera,
            Vec2::new(0.45, 0.35),
        ));
        assert!(drag_surface_corner_in_view(
            &mut editor,
            &surf_id,
            0,
            &SeenFrom::MainCamera,
            Vec2::new(0.60, 0.50),
        ));
        editor.commit();

        let after = match &editor.project.surface(&surf_id).unwrap().warp {
            WarpKind::Quad(q) => q.corners[0],
            WarpKind::Bezier(_) => panic!("expected quad"),
        };
        assert_ne!(after, before);
        assert!(editor.undo(), "expected one coalesced undo step");
        let reverted = match &editor.project.surface(&surf_id).unwrap().warp {
            WarpKind::Quad(q) => q.corners[0],
            WarpKind::Bezier(_) => panic!("expected quad"),
        };
        assert_eq!(reverted, before);
        assert!(
            !editor.undo(),
            "repeated view drags before commit should collapse to a single undo step"
        );
    }
}
