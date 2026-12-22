//! The canvas's one view switcher (the projector's picture, or the room through a camera or
//! from a seat) and the corner-drag mapper for the room views (`multicam-map-seen-from`).

use super::super::super::canvas::{CanvasState, CanvasView};
use super::super::super::handles::{lens, sides};
use super::super::super::scan::ScanData;
use super::super::super::{Editor, Selection};
use super::super::missing;
use eframe::egui::{self, Color32, Pos2, Rect, Sense, Stroke};
use lumap_core::geom::{Homography, Vec2};
use lumap_core::illusion::IllusionViewpoint;
use lumap_core::project::CameraRole;
use lumap_core::warp::WarpKind;
use lumap_vision::correspondence::{Correspondence, ProjectorMap};
use lumap_vision::homography::{ransac, RansacSettings};
use lumap_vision::Gray;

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
    /// Named audience seat / illusion viewpoint (`Project::viewpoints`).
    Audience(String),
}

impl SeenFrom {
    /// Human-readable `ComboBox` label.
    #[must_use]
    pub fn label(&self) -> String {
        match self {
            Self::Projector => "Projector".into(),
            Self::MainCamera => "Main camera".into(),
            Self::AuxCamera(id) => format!("Camera: {id}"),
            Self::Audience(id) => format!("Audience: {id}"),
        }
    }
}

/// Resolves the camera correspondence, projector map, and white/black photos for `seen_from`.
#[must_use]
pub fn camera_view_for<'a>(
    scan: &'a ScanData,
    seen_from: &SeenFrom,
    viewpoints: &[IllusionViewpoint],
) -> Option<(&'a Correspondence, &'a ProjectorMap, &'a Gray, &'a Gray)> {
    match seen_from {
        SeenFrom::Projector | SeenFrom::MainCamera => {
            Some((&scan.corr, &scan.map, &scan.white, &scan.black))
        }
        SeenFrom::AuxCamera(id) => scan
            .views
            .get(id)
            .map(|v| (&v.corr, &v.map, &v.white, &v.black)),
        SeenFrom::Audience(vp_id) => {
            if let Some(cam_id) = viewpoints
                .iter()
                .find(|v| v.id == *vp_id)
                .and_then(|v| v.camera_id.as_deref())
            {
                if let Some(v) = scan.views.get(cam_id) {
                    return Some((&v.corr, &v.map, &v.white, &v.black));
                }
            }
            if let Some(v) = scan
                .views
                .values()
                .find(|v| v.role == CameraRole::AudienceView)
            {
                return Some((&v.corr, &v.map, &v.white, &v.black));
            }
            Some((&scan.corr, &scan.map, &scan.white, &scan.black))
        }
    }
}

/// Maps normalized `[0..1]` coordinates in `seen_from` (with `Project::viewpoints`) into normalized
/// `[0..1]` projector coordinates.
#[must_use]
pub fn view_norm_to_projector_norm_with(
    scan: &ScanData,
    seen_from: &SeenFrom,
    view_norm: Vec2,
    viewpoints: &[IllusionViewpoint],
) -> Option<Vec2> {
    match seen_from {
        SeenFrom::Projector => Some(view_norm),
        SeenFrom::MainCamera => map_cam_norm_to_proj(&scan.corr, view_norm),
        SeenFrom::AuxCamera(id) => scan
            .views
            .get(id)
            .and_then(|v| map_cam_norm_to_proj(&v.corr, view_norm)),
        SeenFrom::Audience(vp_id) => {
            let vp = viewpoints.iter().find(|v| v.id == *vp_id);
            if let Some(cam_id) = vp.and_then(|v| v.camera_id.as_deref()) {
                if let Some(v) = scan.views.get(cam_id) {
                    return map_cam_norm_to_proj(&v.corr, view_norm);
                }
            }
            if let Some(h) = vp.and_then(IllusionViewpoint::homography) {
                return h
                    .map(view_norm)
                    .map(|p| Vec2::new(p.x.clamp(0.0, 1.0), p.y.clamp(0.0, 1.0)));
            }
            if let Some(v) = scan
                .views
                .values()
                .find(|v| v.role == CameraRole::AudienceView)
            {
                return map_cam_norm_to_proj(&v.corr, view_norm);
            }
            map_cam_norm_to_proj(&scan.corr, view_norm)
        }
    }
}

/// Maps normalized `[0..1]` projector coordinates into normalized `[0..1]` coordinates in `seen_from`
/// using `Project::viewpoints`.
#[must_use]
pub fn projector_norm_to_view_norm_with(
    scan: &ScanData,
    seen_from: &SeenFrom,
    proj_norm: Vec2,
    viewpoints: &[IllusionViewpoint],
) -> Option<Vec2> {
    match seen_from {
        SeenFrom::Projector => Some(proj_norm),
        SeenFrom::MainCamera => map_proj_norm_to_cam(&scan.corr, &scan.map, proj_norm),
        SeenFrom::AuxCamera(id) => {
            let v = scan.views.get(id)?;
            map_proj_norm_to_cam(&v.corr, &v.map, proj_norm)
        }
        SeenFrom::Audience(vp_id) => {
            let vp = viewpoints.iter().find(|v| v.id == *vp_id);
            if let Some(cam_id) = vp.and_then(|v| v.camera_id.as_deref()) {
                if let Some(v) = scan.views.get(cam_id) {
                    return map_proj_norm_to_cam(&v.corr, &v.map, proj_norm);
                }
            }
            if let Some(h) = vp.and_then(IllusionViewpoint::homography) {
                return h
                    .inverse_matrix()
                    .apply(proj_norm)
                    .map(|p| Vec2::new(p.x.clamp(0.0, 1.0), p.y.clamp(0.0, 1.0)));
            }
            if let Some(v) = scan
                .views
                .values()
                .find(|v| v.role == CameraRole::AudienceView)
            {
                return map_proj_norm_to_cam(&v.corr, &v.map, proj_norm);
            }
            map_proj_norm_to_cam(&scan.corr, &scan.map, proj_norm)
        }
    }
}

fn map_proj_norm_to_cam(
    corr: &Correspondence,
    map: &ProjectorMap,
    proj_norm: Vec2,
) -> Option<Vec2> {
    let px = (proj_norm.x * f64::from(corr.proj_w.max(1)))
        .round()
        .clamp(0.0, f64::from(corr.proj_w.saturating_sub(1))) as u32;
    let py = (proj_norm.y * f64::from(corr.proj_h.max(1)))
        .round()
        .clamp(0.0, f64::from(corr.proj_h.saturating_sub(1))) as u32;
    let c = map.reading(px, py)?;
    Some(Vec2::new(
        (c.x / f64::from(corr.cam_w.max(1))).clamp(0.0, 1.0),
        (c.y / f64::from(corr.cam_h.max(1))).clamp(0.0, 1.0),
    ))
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

/// What a handle says that stands where the scan read nothing.
pub const LESS_EXACT: &str = "The scan read nothing here, so this point stands where the rest \
     of the surface says it is. It is less exact than the others: check it on the wall.";

/// Rows and columns of places read to find how a surface lies in the view.
const SHEET_STEPS: u32 = 10;
/// Fewer readings than this do not say how a surface lies.
const SHEET_READINGS: usize = 12;
/// The sheet is fitted in thousandths of a picture, where a few are a good match.
const SHEET_UNIT: f64 = 1000.0;

/// How the flat sheet a surface lies on runs from the projector's picture to the view (both 0
/// to 1), from what the scan read of it: of the surface itself, or where that is too little, of
/// everything the projector lights.
fn flat_sheet(
    scan: &ScanData,
    seen_from: &SeenFrom,
    viewpoints: &[IllusionViewpoint],
    warp: &WarpKind,
) -> Option<Homography> {
    let wide = f64::from(scan.corr.proj_w.max(1));
    let high = f64::from(scan.corr.proj_h.max(1));
    let readings = |place: &dyn Fn(Vec2) -> Vec2| -> Vec<(Vec2, Vec2)> {
        (0..=SHEET_STEPS)
            .flat_map(|y| (0..=SHEET_STEPS).map(move |x| (x, y)))
            .filter_map(|(x, y)| {
                let share = |k: u32| f64::from(k) / f64::from(SHEET_STEPS);
                // A reading is of a whole pixel, so the place it stands for is that pixel's.
                let p = place(Vec2::new(share(x), share(y)));
                let p = Vec2::new((p.x * wide).round() / wide, (p.y * high).round() / high);
                let seen = read_in_view(scan, seen_from, p, viewpoints)?;
                Some((p.scale(SHEET_UNIT), seen.scale(SHEET_UNIT)))
            })
            .collect()
    };
    let mut pairs = readings(&|uv| warp.uv_to_output(uv));
    if pairs.len() < SHEET_READINGS {
        pairs = readings(&|p| p);
    }
    if pairs.len() < SHEET_READINGS {
        return None;
    }
    let settings = RansacSettings {
        threshold: 8.0,
        iterations: 40,
        seed: 1,
    };
    ransac(&pairs, &settings).map(|(sheet, _)| sheet)
}

/// Where the view sees projector point `p` (0 to 1), when the scan read that very place.
fn read_in_view(
    scan: &ScanData,
    seen_from: &SeenFrom,
    p: Vec2,
    viewpoints: &[IllusionViewpoint],
) -> Option<Vec2> {
    let in_picture = (0.0..=1.0).contains(&p.x) && (0.0..=1.0).contains(&p.y);
    if !in_picture {
        return None;
    }
    projector_norm_to_view_norm_with(scan, seen_from, p, viewpoints).filter(|v| v.is_finite())
}

/// `p` through `sheet` (or back through it), in pictures of 0 to 1.
fn through_sheet(sheet: &Homography, p: Vec2, back: bool) -> Option<Vec2> {
    let p = p.scale(SHEET_UNIT);
    let q = if back { sheet.unmap(p) } else { sheet.map(p) }?;
    Some(q.scale(1.0 / SHEET_UNIT)).filter(|q| q.is_finite())
}

/// Updates handle `handle_idx` (Quad corner or Bezier control point) of visible unlocked
/// `surface_id` by dragging in `seen_from`, coalescing into the current edit until `editor.commit()`.
#[cfg(test)]
pub fn drag_surface_handle_in_view(
    editor: &mut Editor,
    surface_id: &str,
    handle_idx: usize,
    seen_from: &SeenFrom,
    new_view_norm: Vec2,
) -> bool {
    drag_on_sheet(
        editor,
        surface_id,
        handle_idx,
        seen_from,
        new_view_norm,
        None,
    )
}

/// Moves a handle to a place in the view, as one edit until `editor.commit()`. Where the scan
/// read nothing there, `sheet` says which projector pixel it is.
fn drag_on_sheet(
    editor: &mut Editor,
    surface_id: &str,
    handle_idx: usize,
    seen_from: &SeenFrom,
    new_view_norm: Vec2,
    sheet: Option<&Homography>,
) -> bool {
    let Some(surface) = editor.project.surface(surface_id).cloned() else {
        return false;
    };
    if !surface.visible || surface.locked {
        return false;
    }
    let Some(scan) = editor.scans.get(&surface.output) else {
        return false;
    };
    let read = view_norm_to_projector_norm_with(
        &scan,
        seen_from,
        new_view_norm,
        &editor.project.viewpoints,
    );
    let Some(proj_norm) =
        read.or_else(|| sheet.and_then(|s| through_sheet(s, new_view_norm, true)))
    else {
        return false;
    };
    match &surface.warp {
        WarpKind::Quad(q) => {
            if handle_idx >= 4 {
                return false;
            }
            let mut next = *q;
            next.corners[handle_idx] = proj_norm;
            editor.set_warp(surface_id, WarpKind::Quad(next))
        }
        WarpKind::Bezier(b) => {
            let Some(&prev) = b.control_points.get(handle_idx) else {
                return false;
            };
            let (new_warp, _) = crate::editor::handles::moved(
                &surface.warp,
                None,
                crate::editor::handles::Handle::Warp(handle_idx),
                proj_norm,
                proj_norm - prev,
            );
            new_warp.is_some_and(|w| editor.set_warp(surface_id, w))
        }
    }
}

/// Updates corner `corner_idx` (`0..4`) of visible unlocked quad surface `surface_id` by dragging
/// in `seen_from`.
#[cfg(test)]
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
    drag_surface_handle_in_view(editor, surface_id, corner_idx, seen_from, new_view_norm)
}

/// What the view switcher says, in its list, while no projector has a scan: why the room is
/// not offered yet and where to get one.
pub const NEEDS_SCAN: &str = "Scan the room to also see it through the camera here.";

/// What the view switcher lists, in order: each choice and the words it goes by. The
/// projector's own picture is always there. The room through a camera or from a seat is drawn
/// from a scan, so those choices only appear once one exists: picked before, they could only
/// bounce back to the projector.
#[must_use]
pub fn view_choices(
    has_scan: bool,
    cameras: &[String],
    seats: &[(String, String)],
) -> Vec<(SeenFrom, String)> {
    let mut choices = vec![(SeenFrom::Projector, "Projector".to_string())];
    if !has_scan {
        return choices;
    }
    choices.push((SeenFrom::MainCamera, "Whole room".to_string()));
    for id in cameras {
        choices.push((SeenFrom::AuxCamera(id.clone()), format!("Camera: {id}")));
    }
    for (id, name) in seats {
        choices.push((SeenFrom::Audience(id.clone()), format!("Audience: {name}")));
    }
    choices
}

/// Which choice the canvas is on. `None` in the stage view, which has its own button.
#[must_use]
pub fn current_choice(view: CanvasView, seen_from: &SeenFrom) -> Option<SeenFrom> {
    match view {
        CanvasView::Stage => None,
        CanvasView::Projector => Some(SeenFrom::Projector),
        CanvasView::WholeRoom => Some(if *seen_from == SeenFrom::Projector {
            SeenFrom::MainCamera
        } else {
            seen_from.clone()
        }),
    }
}

/// The words on the closed switcher: the current choice as the list names it.
#[must_use]
pub fn view_label(current: Option<&SeenFrom>, choices: &[(SeenFrom, String)]) -> String {
    let Some(current) = current else {
        return "Stage view".into();
    };
    choices.iter().find(|(c, _)| c == current).map_or_else(
        || {
            if *current == SeenFrom::MainCamera {
                "Whole room".into()
            } else {
                current.label()
            }
        },
        |(_, label)| label.clone(),
    )
}

/// Puts the canvas on `choice`: the view and the viewpoint together, so they cannot disagree.
pub fn apply_choice(canvas: &mut CanvasState, choice: SeenFrom) {
    canvas.view = if choice == SeenFrom::Projector {
        CanvasView::Projector
    } else {
        CanvasView::WholeRoom
    };
    canvas.seen_from = choice;
}

fn choice_hint(choice: &SeenFrom) -> &'static str {
    match choice {
        SeenFrom::Projector => {
            "Edit the picture exactly as the projector sends it, pixel for pixel"
        }
        SeenFrom::MainCamera => {
            "See the room through the camera and edit surfaces where they land on the real wall"
        }
        SeenFrom::AuxCamera(_) => "The room through this extra camera",
        SeenFrom::Audience(_) => "The room as it looks from this seat",
    }
}

/// The canvas toolbar's one view switcher: the projector's own picture, or the room through
/// the main camera, an extra camera or an audience seat (`Project::viewpoints`).
pub fn view_switcher(
    ui: &mut egui::Ui,
    editor: &Editor,
    canvas: &mut CanvasState,
    current_projector: Option<&str>,
) {
    let has_scan = editor
        .project
        .outputs
        .iter()
        .any(|o| editor.scans.get(&o.id).is_some());
    let mut cameras: Vec<String> = current_projector
        .and_then(|o| editor.scans.get(o))
        .map(|s| s.views.keys().cloned().collect())
        .unwrap_or_default();
    for slot in &editor.project.camera.views {
        if !cameras.contains(&slot.id) {
            cameras.push(slot.id.clone());
        }
    }
    cameras.sort();
    let seats: Vec<(String, String)> = editor
        .project
        .viewpoints
        .iter()
        .map(|v| (v.id.clone(), v.name.clone()))
        .collect();
    let choices = view_choices(has_scan, &cameras, &seats);
    let current = current_choice(canvas.view, &canvas.seen_from);
    let mut picked = None;
    egui::ComboBox::from_label("View")
        .selected_text(view_label(current.as_ref(), &choices))
        .show_ui(ui, |ui| {
            for (choice, label) in &choices {
                if ui
                    .selectable_label(current.as_ref() == Some(choice), label.as_str())
                    .on_hover_text(choice_hint(choice))
                    .clicked()
                {
                    picked = Some(choice.clone());
                }
            }
            if !has_scan {
                ui.separator();
                ui.label(egui::RichText::new(NEEDS_SCAN).weak().small());
                let step = missing::Step::for_scan(editor, None);
                let wants = vec![missing::Want::SeeRoom];
                if missing::row_button(ui, editor, step, "see it from the camera", wants) {
                    ui.close();
                }
            }
        })
        .response
        .on_hover_text(
            "What the canvas shows: the projector's own picture, or the whole room through a \
             camera",
        );
    if let Some(choice) = picked {
        apply_choice(canvas, choice);
    }
}

/// Draws view-specific hatching for aux-only areas (in Main view) and interactive Quad/Bezier
/// handles mapped into the whole-room view, and names the surfaces the view cannot place.
/// Returns `true` if a handle was interacted.
pub fn draw_seen_from_overlay(
    ui: &mut egui::Ui,
    rect: Rect,
    clip: Rect,
    editor: &mut Editor,
    canvas: &CanvasState,
    scans: &[(String, std::sync::Arc<ScanData>)],
) -> bool {
    if matches!(canvas.seen_from, SeenFrom::Projector) || scans.is_empty() {
        return false;
    }
    let painter = ui.painter_at(clip);
    if canvas.seen_from == SeenFrom::MainCamera {
        if let Some((_, first)) = scans.first() {
            draw_aux_hatch(
                &painter,
                rect,
                first,
                &canvas.seen_from,
                &editor.project.viewpoints,
            );
        }
    }
    let mut interacted = false;
    let mut unplaced: Vec<String> = Vec::new();
    for (out_id, scan) in scans {
        let unlocked_surfaces: Vec<(String, WarpKind)> = editor
            .project
            .surfaces_for_output(out_id)
            .into_iter()
            .filter(|s| s.visible && !s.locked)
            .map(|s| (s.id.clone(), s.warp.clone()))
            .collect();
        for (sid, warp) in unlocked_surfaces {
            let (used, all_placed) =
                draw_surface_view_handles(ui, &painter, rect, editor, canvas, scan, &sid, &warp);
            interacted |= used;
            if !all_placed {
                unplaced.push(sid);
            }
        }
    }
    if !unplaced.is_empty() {
        say_unplaced(ui, clip, &unplaced);
    }
    interacted
}

/// Surfaces named one by one in the note below, before the rest are only counted.
const NAMED: usize = 3;

/// What the canvas says of surfaces whose corners it has no place for in this view.
#[must_use]
pub fn unplaced_words(surfaces: &[String]) -> String {
    let mut names = surfaces[..surfaces.len().min(NAMED)].join(", ");
    if surfaces.len() > NAMED {
        names = format!("{names} and {} more", surfaces.len() - NAMED);
    }
    format!(
        "Corners missing here: {names}. The scan read too little of the wall from this place to \
         say where they are. Choose Projector under View to move them."
    )
}

/// Says at the foot of the canvas which surfaces have corners it cannot show, and where to move
/// them. In a child of its own, so nothing else on the canvas moves.
fn say_unplaced(ui: &mut egui::Ui, clip: Rect, surfaces: &[String]) {
    let room = clip.shrink(8.0);
    let mut note = ui.new_child(
        egui::UiBuilder::new()
            .id_salt("lumap-unplaced-surfaces")
            .max_rect(room)
            .layout(egui::Layout::bottom_up(egui::Align::Min)),
    );
    egui::Frame::new()
        .fill(crate::theme::RAISED)
        .corner_radius(egui::CornerRadius::same(6))
        .inner_margin(egui::Margin::same(6))
        .show(&mut note, |ui| {
            // Not selectable: a drag that starts on the words still reaches the canvas.
            ui.style_mut().interaction.selectable_labels = false;
            crate::theme::caution(ui, egui::RichText::new(unplaced_words(surfaces)).small());
        });
}

fn draw_aux_hatch(
    painter: &egui::Painter,
    rect: Rect,
    scan: &ScanData,
    seen_from: &SeenFrom,
    viewpoints: &[IllusionViewpoint],
) {
    let hatch_col = Stroke::new(1.0, Color32::from_rgba_unmultiplied(96, 178, 255, 160));
    for [nx, ny, nw, nh] in aux_only_hatch_boxes(scan) {
        let p0 = projector_norm_to_view_norm_with(
            scan,
            seen_from,
            Vec2::new(f64::from(nx), f64::from(ny)),
            viewpoints,
        );
        let p1 = projector_norm_to_view_norm_with(
            scan,
            seen_from,
            Vec2::new(f64::from(nx + nw), f64::from(ny + nh)),
            viewpoints,
        );
        let (Some(a), Some(b)) = (p0, p1) else {
            continue;
        };
        painter.line_segment(
            [
                Pos2::new(
                    rect.min.x + a.x as f32 * rect.width(),
                    rect.min.y + a.y as f32 * rect.height(),
                ),
                Pos2::new(
                    rect.min.x + b.x as f32 * rect.width(),
                    rect.min.y + b.y as f32 * rect.height(),
                ),
            ],
            hatch_col,
        );
    }
}

/// A handle held in the view: where the pointer took hold, where the handle was, and the sheet
/// its surface lay on.
#[derive(Clone, Copy)]
struct ViewGrab {
    from: Pos2,
    at: Pos2,
    sheet: Option<Homography>,
}

/// Draws the handles of one surface and takes drags of them. Gives back whether one was used,
/// and whether every one has a place in this view.
#[allow(clippy::too_many_arguments)]
fn draw_surface_view_handles(
    ui: &mut egui::Ui,
    painter: &egui::Painter,
    rect: Rect,
    editor: &mut Editor,
    canvas: &CanvasState,
    scan: &ScanData,
    sid: &str,
    warp: &WarpKind,
) -> (bool, bool) {
    let bez_w = match warp {
        WarpKind::Bezier(b) => Some(b.width()),
        WarpKind::Quad(_) => None,
    };
    let seen: Vec<(Vec2, Option<Vec2>)> = warp
        .points()
        .into_iter()
        .map(|p| {
            let read = read_in_view(scan, &canvas.seen_from, p, &editor.project.viewpoints);
            (p, read)
        })
        .collect();
    // Worked out only for a surface that needs it, or that is being dragged.
    let gaps = seen.iter().any(|(_, read)| read.is_none());
    let sheet = (gaps || ui.input(|i| i.pointer.any_down()))
        .then(|| flat_sheet(scan, &canvas.seen_from, &editor.project.viewpoints, warp))
        .flatten();
    let (mut interacted, mut all_placed) = (false, true);
    for (idx, (p, read)) in seen.into_iter().enumerate() {
        let guessed = read.is_none();
        let from_sheet = || sheet.as_ref().and_then(|s| through_sheet(s, p, false));
        let Some(vn) = read.or_else(from_sheet) else {
            all_placed = false;
            continue;
        };
        let at = Pos2::new(
            rect.min.x + vn.x as f32 * rect.width(),
            rect.min.y + vn.y as f32 * rect.height(),
        );
        // One past the picture waits at its edge, where it can be taken hold of.
        let pos = rect.clamp(at);
        let hrect = Rect::from_center_size(pos, egui::vec2(14.0, 14.0));
        let mut resp = ui.interact(
            hrect,
            ui.make_persistent_id(("seen-from-handle", sid, idx)),
            Sense::drag(),
        );
        resp.widget_info(|| {
            let less = if guessed { ", less exact" } else { "" };
            let name = format!("{sid} view corner {idx}{less}");
            egui::WidgetInfo::labeled(egui::Role::Button, true, name)
        });
        if guessed {
            resp = resp.on_hover_text(LESS_EXACT);
        }
        paint_camera_handle(painter, pos, idx, bez_w, guessed);
        if resp.drag_started() {
            let from = ui
                .input(|i| i.pointer.press_origin())
                .or(resp.interact_pointer_pos())
                .unwrap_or(pos);
            let grab = ViewGrab { from, at, sheet };
            ui.data_mut(|d| d.insert_temp(resp.id, grab));
        }
        if resp.dragged() {
            editor.selection = Selection::Surface {
                id: sid.to_string(),
                mask: None,
            };
            editor.extra_selected.clear();
            let grab = ui.data(|d| d.get_temp::<ViewGrab>(resp.id));
            if let (Some(p), Some(grab)) = (resp.interact_pointer_pos(), grab) {
                drag_held(
                    ui,
                    painter,
                    rect,
                    editor,
                    canvas,
                    scan,
                    (sid, idx),
                    p,
                    &grab,
                );
            }
            interacted = true;
        }
        if resp.drag_stopped() {
            editor.commit();
            interacted = true;
        }
    }
    (interacted, all_placed)
}

/// Moves the held handle as far as the pointer has gone, and shows the place in the magnifier.
#[allow(clippy::too_many_arguments)]
fn drag_held(
    ui: &egui::Ui,
    painter: &egui::Painter,
    rect: Rect,
    editor: &mut Editor,
    canvas: &CanvasState,
    scan: &ScanData,
    (sid, idx): (&str, usize),
    pointer: Pos2,
    grab: &ViewGrab,
) {
    let to = grab.at + (pointer - grab.from);
    if pointer != grab.from {
        let next = Vec2::new(
            f64::from((to.x - rect.min.x) / rect.width().max(1.0)),
            f64::from((to.y - rect.min.y) / rect.height().max(1.0)),
        );
        let sheet = grab.sheet.as_ref();
        drag_on_sheet(editor, sid, idx, &canvas.seen_from, next, sheet);
    }
    let Some(picture) = canvas.room_canvas.picture() else {
        return;
    };
    if !canvas.magnifier || editor.show_mode {
        return;
    }
    let Some(warp) = editor.project.surface(sid).map(|s| s.warp.clone()) else {
        return;
    };
    let on_screen = |p: Vec2| -> Option<Pos2> {
        let v = read_in_view(scan, &canvas.seen_from, p, &editor.project.viewpoints)
            .or_else(|| through_sheet(grab.sheet.as_ref()?, p, false))?;
        Some(Pos2::new(
            rect.min.x + v.x as f32 * rect.width(),
            rect.min.y + v.y as f32 * rect.height(),
        ))
    };
    let lines: Vec<Vec<Pos2>> = (0..4)
        .map(|i| {
            let line = sides::line(&warp, i);
            line.into_iter().filter_map(on_screen).collect()
        })
        .collect();
    let shown = lens::Shown::Picture(picture);
    let view = painter.clip_rect();
    lens::paint(ui.ctx(), view, pointer, to, rect, shown, &lines);
}

/// One handle in the view; one the scan did not read is an empty ring.
fn paint_camera_handle(
    painter: &egui::Painter,
    pos: Pos2,
    idx: usize,
    bez_width: Option<u32>,
    guessed: bool,
) {
    if guessed {
        painter.circle_stroke(pos, 5.0, Stroke::new(3.5, Color32::from_black_alpha(180)));
        painter.circle_stroke(pos, 5.0, Stroke::new(1.5, crate::theme::SIGNAL));
        return;
    }
    if let Some(w) = bez_width {
        let col = idx as u32 % w;
        let row = idx as u32 / w;
        if col.is_multiple_of(3) && row.is_multiple_of(3) {
            let r = Rect::from_center_size(pos, egui::vec2(9.0, 9.0));
            painter.rect_filled(r, 1.0, crate::theme::SIGNAL);
            painter.rect_stroke(
                r,
                1.0,
                Stroke::new(1.0, Color32::from_black_alpha(180)),
                egui::StrokeKind::Outside,
            );
        } else {
            let d = 4.2;
            painter.add(egui::Shape::convex_polygon(
                vec![
                    pos + egui::vec2(0.0, -d),
                    pos + egui::vec2(d, 0.0),
                    pos + egui::vec2(0.0, d),
                    pos + egui::vec2(-d, 0.0),
                ],
                Color32::WHITE,
                Stroke::new(1.0, Color32::from_black_alpha(180)),
            ));
        }
    } else {
        painter.circle_filled(pos, 5.0, crate::theme::SIGNAL);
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

    #[test]
    fn the_view_switcher_offers_the_room_only_once_a_scan_exists() {
        let cameras = vec!["side".to_string()];
        let seats = vec![("seat-1".to_string(), "Front row".to_string())];
        // No scan: the projector's picture is all there is to show, so it is all that is listed.
        assert_eq!(
            view_choices(false, &cameras, &seats),
            vec![(SeenFrom::Projector, "Projector".to_string())]
        );
        let all = view_choices(true, &cameras, &seats);
        let labels: Vec<&str> = all.iter().map(|(_, l)| l.as_str()).collect();
        assert_eq!(
            labels,
            [
                "Projector",
                "Whole room",
                "Camera: side",
                "Audience: Front row"
            ]
        );
        assert_eq!(all[1].0, SeenFrom::MainCamera);
        assert_eq!(all[3].0, SeenFrom::Audience("seat-1".into()));
        assert!(NEEDS_SCAN.is_ascii());
    }

    #[test]
    fn the_switcher_names_the_view_the_canvas_is_on_and_a_pick_sets_view_and_viewpoint() {
        let choices = view_choices(true, &["side".to_string()], &[]);
        // The whole room with no camera chosen yet is the main camera's view.
        let room = current_choice(CanvasView::WholeRoom, &SeenFrom::Projector);
        assert_eq!(room, Some(SeenFrom::MainCamera));
        assert_eq!(view_label(room.as_ref(), &choices), "Whole room");
        // The projector's picture, whatever viewpoint was last used in the room.
        let projector = current_choice(CanvasView::Projector, &SeenFrom::MainCamera);
        assert_eq!(view_label(projector.as_ref(), &choices), "Projector");
        let side = current_choice(CanvasView::WholeRoom, &SeenFrom::AuxCamera("side".into()));
        assert_eq!(view_label(side.as_ref(), &choices), "Camera: side");
        let stage = current_choice(CanvasView::Stage, &SeenFrom::Projector);
        assert_eq!(stage, None);
        assert_eq!(view_label(stage.as_ref(), &choices), "Stage view");
        // A camera that is no longer listed still names itself.
        let gone = SeenFrom::AuxCamera("gone".into());
        assert_eq!(view_label(Some(&gone), &choices), "Camera: gone");

        let mut canvas = CanvasState::default();
        apply_choice(&mut canvas, SeenFrom::AuxCamera("side".into()));
        assert_eq!(canvas.view, CanvasView::WholeRoom);
        assert_eq!(canvas.seen_from, SeenFrom::AuxCamera("side".into()));
        apply_choice(&mut canvas, SeenFrom::Projector);
        assert_eq!(canvas.view, CanvasView::Projector);
        assert_eq!(canvas.seen_from, SeenFrom::Projector);
    }
}
