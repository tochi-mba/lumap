//! Side handles, snapping, snap guides, and arrow-key nudging for the whole-room view,
//! sharing geometry and snap logic with the projector canvas (`editor::handles`).

use super::{read_in_view, through_sheet, view_norm_to_projector_norm_with, SeenFrom};
use crate::editor::canvas::CanvasState;
use crate::editor::handles::{
    self, moved, sides, snap_with_guides, Handle, Mapping, SnapGuide, SNAP_RADIUS,
};
use crate::editor::scan::ScanData;
use crate::editor::{Editor, Selection};
use eframe::egui::{self, Color32, Pos2, Rect, Sense, Stroke};
use lumap_core::geom::{Homography, Vec2};
use lumap_core::illusion::IllusionViewpoint;
use lumap_core::warp::WarpKind;

/// Side names matching the projector view order (`0` top, `1` right, `2` bottom, `3` left).
const SIDE_SLUGS: [&str; 4] = ["top", "right", "bottom", "left"];
/// Half-length of a side handle bar in screen points.
const HALF_BAR: f32 = 7.0;
/// Accessible hit box side length for a side handle.
const SIDE_HIT: f32 = 18.0;

/// Accessible name for a surface side handle in the room view.
#[must_use]
pub(super) fn side_label(sid: &str, side_idx: usize) -> String {
    format!("{sid} view side {}", SIDE_SLUGS[side_idx % 4])
}

/// Active handle `(surface_id, Handle)` tracked for arrow-key nudging in the room view.
#[derive(Debug, Clone, PartialEq, Eq)]
struct ActiveViewHandle {
    surface: String,
    handle: Handle,
}

fn active_handle_key() -> egui::Id {
    egui::Id::NULL.with("lumap-room-view-active-handle")
}

fn active_guides_key() -> egui::Id {
    egui::Id::NULL.with("lumap-room-view-snap-guides")
}

/// Records the active handle clicked or dragged in the room view for arrow-key nudging.
pub(super) fn set_active_handle(ctx: &egui::Context, surface: &str, handle: Handle) {
    ctx.data_mut(|d| {
        d.insert_temp(
            active_handle_key(),
            ActiveViewHandle {
                surface: surface.to_string(),
                handle,
            },
        );
    });
}

/// Clears active snap guides once no handle is being dragged.
pub(super) fn clear_guides(ctx: &egui::Context) {
    ctx.data_mut(|d| d.remove::<Vec<SnapGuide>>(active_guides_key()));
}

/// Stores snap guides emitted during the current frame's drag so tests and painters can read them.
pub(super) fn set_guides(ctx: &egui::Context, guides: Vec<SnapGuide>) {
    ctx.data_mut(|d| d.insert_temp(active_guides_key(), guides));
}

/// Returns the snap guides active during the latest room-view drag frame.
#[cfg(test)]
pub(super) fn last_guides(ctx: &egui::Context) -> Vec<SnapGuide> {
    ctx.data(|d| d.get_temp::<Vec<SnapGuide>>(active_guides_key()))
        .unwrap_or_default()
}

/// Converts a view-space point into projector space using scan readings with optional sheet fallback.
pub(super) fn view_to_proj(
    scan: &ScanData,
    seen_from: &SeenFrom,
    viewpoints: &[IllusionViewpoint],
    view_norm: Vec2,
    sheet: Option<&Homography>,
) -> Option<Vec2> {
    view_norm_to_projector_norm_with(scan, seen_from, view_norm, viewpoints)
        .or_else(|| sheet.and_then(|s| through_sheet(s, view_norm, true)))
}

/// Converts a projector-space point into view screen coordinates.
pub(super) fn proj_to_screen(
    rect: Rect,
    scan: &ScanData,
    seen_from: &SeenFrom,
    viewpoints: &[IllusionViewpoint],
    proj_norm: Vec2,
    sheet: Option<&Homography>,
) -> Option<Pos2> {
    let vn = read_in_view(scan, seen_from, proj_norm, viewpoints)
        .or_else(|| sheet.and_then(|s| through_sheet(s, proj_norm, false)))?;
    Some(Pos2::new(
        rect.min.x + vn.x as f32 * rect.width(),
        rect.min.y + vn.y as f32 * rect.height(),
    ))
}

/// Other visible surfaces' points on the same output, used for sibling snapping.
pub(super) fn sibling_points(editor: &Editor, output_id: &str, self_id: &str) -> Vec<Vec2> {
    editor
        .project
        .surfaces_for_output(output_id)
        .into_iter()
        .filter(|s| s.visible && s.id != self_id)
        .flat_map(|s| s.warp.points())
        .collect()
}

/// Snaps `proj_norm` using the same edges, centre, grid, and sibling lines as the projector view.
pub(super) fn snap_corner_in_view(
    rect: Rect,
    proj_norm: Vec2,
    grid: u32,
    others: &[Vec2],
    snap_on: bool,
) -> (Vec2, Vec<SnapGuide>) {
    if !snap_on {
        return (proj_norm, Vec::new());
    }
    let mapping = Mapping { rect };
    snap_with_guides(&mapping, proj_norm, grid, SNAP_RADIUS, others, None)
}

/// Paints active snap guides in the room view using the same Signal-and-outline style as the canvas.
pub(super) fn draw_view_snap_guides(
    painter: &egui::Painter,
    rect: Rect,
    scan: &ScanData,
    seen_from: &SeenFrom,
    viewpoints: &[IllusionViewpoint],
    guides: &[SnapGuide],
    sheet: Option<&Homography>,
) {
    let stroke = Stroke::new(1.0, crate::theme::SIGNAL);
    let outline = Stroke::new(3.0, Color32::from_black_alpha(190));
    for guide in guides {
        let ends = match *guide {
            SnapGuide::Vertical(x) => (Vec2::new(x, 0.0), Vec2::new(x, 1.0)),
            SnapGuide::Horizontal(y) => (Vec2::new(0.0, y), Vec2::new(1.0, y)),
            SnapGuide::Point(pt) => {
                if let Some(pos) = proj_to_screen(rect, scan, seen_from, viewpoints, pt, sheet) {
                    painter.circle_stroke(pos, 6.0, outline);
                    painter.circle_stroke(pos, 6.0, stroke);
                }
                continue;
            }
        };
        let (Some(a), Some(b)) = (
            proj_to_screen(rect, scan, seen_from, viewpoints, ends.0, sheet),
            proj_to_screen(rect, scan, seen_from, viewpoints, ends.1, sheet),
        ) else {
            continue;
        };
        painter.line_segment([a, b], outline);
        painter.line_segment([a, b], stroke);
    }
}

/// Saved start state for dragging a side handle in the room view.
#[derive(Clone)]
struct SideGrab {
    start_proj: Vec2,
    warp: WarpKind,
    sheet: Option<Homography>,
}

/// Draws the four side bars of `sid` in the room view and handles clicking/dragging them.
#[allow(clippy::too_many_arguments)]
#[allow(
    clippy::too_many_lines,
    reason = "draws all four surface side handles and drag logic"
)]
pub(super) fn draw_surface_view_sides(
    ui: &mut egui::Ui,
    painter: &egui::Painter,
    rect: Rect,
    editor: &mut Editor,
    canvas: &CanvasState,
    scan: &ScanData,
    sid: &str,
    output_id: &str,
    warp: &WarpKind,
    sheet: Option<Homography>,
) -> bool {
    let mut interacted = false;
    let snap_on = canvas.handles.snap && !ui.input(|i| i.modifiers.alt);
    let others = if snap_on {
        sibling_points(editor, output_id, sid)
    } else {
        Vec::new()
    };
    let viewpoints = editor.project.viewpoints.clone();
    for i in 0..4 {
        let mid_proj = sides::along(warp, i, 0.5);
        let Some(pos) = proj_to_screen(
            rect,
            scan,
            &canvas.seen_from,
            &viewpoints,
            mid_proj,
            sheet.as_ref(),
        ) else {
            continue;
        };
        let pos = rect.clamp(pos);
        let hit = Rect::from_center_size(pos, egui::vec2(SIDE_HIT, SIDE_HIT));
        let resp = ui.interact(
            hit,
            ui.make_persistent_id(("seen-from-side", sid, i)),
            Sense::click_and_drag(),
        );
        let label = side_label(sid, i);
        resp.widget_info(move || {
            egui::WidgetInfo::labeled(egui::Role::Button, true, label.clone())
        });
        paint_side_bar(
            painter,
            rect,
            scan,
            &canvas.seen_from,
            &viewpoints,
            warp,
            i,
            pos,
            sheet.as_ref(),
        );
        if resp.clicked() {
            editor.selection = Selection::Surface {
                id: sid.to_string(),
                mask: None,
            };
            editor.extra_selected.clear();
            set_active_handle(ui.ctx(), sid, Handle::Side(i));
            interacted = true;
        }
        if resp.drag_started() {
            let from_pos = ui
                .input(|i| i.pointer.press_origin())
                .or(resp.interact_pointer_pos())
                .unwrap_or(pos);
            let start_proj = view_to_proj(
                scan,
                &canvas.seen_from,
                &viewpoints,
                to_view_norm(rect, from_pos),
                sheet.as_ref(),
            )
            .unwrap_or(mid_proj);
            ui.data_mut(|d| {
                d.insert_temp(
                    resp.id,
                    SideGrab {
                        start_proj,
                        warp: warp.clone(),
                        sheet,
                    },
                );
            });
            set_active_handle(ui.ctx(), sid, Handle::Side(i));
            interacted = true;
        }
        if resp.dragged() {
            let grab = ui.data(|d| d.get_temp::<SideGrab>(resp.id));
            if let (Some(pointer), Some(grab)) = (resp.interact_pointer_pos(), grab) {
                apply_side_drag(
                    ui,
                    painter,
                    rect,
                    editor,
                    canvas,
                    scan,
                    &viewpoints,
                    sid,
                    i,
                    pointer,
                    &grab,
                    &others,
                    snap_on,
                );
                interacted = true;
            }
        }
        if resp.drag_stopped() {
            editor.commit();
            clear_guides(ui.ctx());
            interacted = true;
        }
    }
    interacted
}

#[allow(clippy::too_many_arguments)]
fn apply_side_drag(
    ui: &egui::Ui,
    painter: &egui::Painter,
    rect: Rect,
    editor: &mut Editor,
    canvas: &CanvasState,
    scan: &ScanData,
    viewpoints: &[IllusionViewpoint],
    sid: &str,
    side_idx: usize,
    pointer: Pos2,
    grab: &SideGrab,
    others: &[Vec2],
    snap_on: bool,
) {
    editor.selection = Selection::Surface {
        id: sid.to_string(),
        mask: None,
    };
    editor.extra_selected.clear();
    let cur_view = to_view_norm(rect, pointer);
    let Some(cur_proj) = view_to_proj(
        scan,
        &canvas.seen_from,
        viewpoints,
        cur_view,
        grab.sheet.as_ref(),
    ) else {
        return;
    };
    let raw_delta = cur_proj - grab.start_proj;
    let map = Mapping { rect };
    let catch = sides::Catch {
        grid: canvas.handles.grid,
        others,
        wall: None,
    };
    let (delta, guides) = sides::straight(
        &map,
        &grab.warp,
        side_idx,
        raw_delta,
        snap_on.then_some(&catch),
    );
    let next_warp = sides::shifted(&grab.warp, side_idx, delta);
    editor.set_warp(sid, next_warp);
    set_guides(ui.ctx(), guides.clone());
    draw_view_snap_guides(
        painter,
        rect,
        scan,
        &canvas.seen_from,
        viewpoints,
        &guides,
        grab.sheet.as_ref(),
    );
}

#[allow(clippy::too_many_arguments)]
fn paint_side_bar(
    painter: &egui::Painter,
    rect: Rect,
    scan: &ScanData,
    seen_from: &SeenFrom,
    viewpoints: &[IllusionViewpoint],
    warp: &WarpKind,
    side_idx: usize,
    pos: Pos2,
    sheet: Option<&Homography>,
) {
    let a = proj_to_screen(
        rect,
        scan,
        seen_from,
        viewpoints,
        sides::along(warp, side_idx, 0.0),
        sheet,
    );
    let b = proj_to_screen(
        rect,
        scan,
        seen_from,
        viewpoints,
        sides::along(warp, side_idx, 1.0),
        sheet,
    );
    let dir = match (a, b) {
        (Some(p0), Some(p1)) if p0.distance(p1) > 1e-3 => (p1 - p0).normalized(),
        _ if side_idx.is_multiple_of(2) => egui::vec2(1.0, 0.0),
        _ => egui::vec2(0.0, 1.0),
    };
    let off = dir * HALF_BAR;
    painter.line_segment(
        [pos - off, pos + off],
        Stroke::new(4.5, Color32::from_black_alpha(190)),
    );
    painter.line_segment(
        [pos - off, pos + off],
        Stroke::new(2.5, crate::theme::SIGNAL),
    );
}

fn to_view_norm(rect: Rect, pos: Pos2) -> Vec2 {
    Vec2::new(
        f64::from((pos.x - rect.min.x) / rect.width().max(1.0)),
        f64::from((pos.y - rect.min.y) / rect.height().max(1.0)),
    )
}

/// Handles arrow-key nudging for the active room-view handle with the same steps as the canvas
/// (`1` projector px, `Shift = 10` px, `Alt = 0.1` px) and one undo step per press.
pub(super) fn nudge_active_in_view(ui: &egui::Ui, editor: &mut Editor) -> bool {
    if ui.ctx().egui_wants_keyboard_input() {
        return false;
    }
    let Some(active) = ui
        .ctx()
        .data(|d| d.get_temp::<ActiveViewHandle>(active_handle_key()))
    else {
        return false;
    };
    let selected_id = match &editor.selection {
        Selection::Surface { id, .. } => id.as_str(),
        _ => return false,
    };
    if selected_id != active.surface {
        return false;
    }
    let Some(surface) = editor.project.surface(&active.surface).cloned() else {
        return false;
    };
    if !surface.visible || surface.locked {
        return false;
    }
    let (dx, dy) = ui.input(|i| {
        let step = if i.modifiers.shift {
            10.0_f32
        } else if i.modifiers.alt {
            0.1_f32
        } else {
            1.0_f32
        };
        let mut d = (0.0_f32, 0.0_f32);
        if i.key_pressed(egui::Key::ArrowLeft) {
            d.0 -= step;
        }
        if i.key_pressed(egui::Key::ArrowRight) {
            d.0 += step;
        }
        if i.key_pressed(egui::Key::ArrowUp) {
            d.1 -= step;
        }
        if i.key_pressed(egui::Key::ArrowDown) {
            d.1 += step;
        }
        d
    });
    if dx == 0.0 && dy == 0.0 {
        return false;
    }
    let output_px = editor
        .project
        .output(&surface.output)
        .map_or((1920.0, 1080.0), |o| {
            (f64::from(o.width.max(1)), f64::from(o.height.max(1)))
        });
    let delta = Vec2::new(f64::from(dx) / output_px.0, f64::from(dy) / output_px.1);
    let current = handles::handles(&surface.warp, None)
        .into_iter()
        .find(|(h, _)| *h == active.handle)
        .map_or_else(|| surface.warp.centre(), |(_, p)| p);
    let (Some(next_warp), _) = moved(&surface.warp, None, active.handle, current + delta, delta)
    else {
        return false;
    };
    let changed = editor.set_warp(&active.surface, next_warp);
    if changed {
        editor.commit();
    }
    changed
}
