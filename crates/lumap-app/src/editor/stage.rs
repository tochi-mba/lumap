//! Interactive Stage view: physical monitor rig map with friendly labels, `(Editor)` / DPI /
//! `Live` badges, click-to-assign routing, optical edge-blend overlap bands, and live mini-previews
//! for unplaced outputs.

use super::canvas::CanvasState;
use super::panels::output_pill::{is_editor_monitor, target_output_for_assignment};
use super::panels::steps::setup;
use super::{displays, scene_for, Editor, MonitorInfo, Selection};
use eframe::egui::{self, Color32, Pos2, Rect, Sense, Stroke, Vec2};
use lumap_core::project::Output;
use std::sync::Arc;

/// Desktop rectangle of a placed output or monitor, in virtual-desktop pixels.
fn desktop_rect(x: i32, y: i32, w: u32, h: u32) -> Rect {
    Rect::from_min_size(
        Pos2::new(x as f32, y as f32),
        Vec2::new(w.max(1) as f32, h.max(1) as f32),
    )
}

/// Maps the union of `rects` into `avail` keeping aspect, with a margin. Returns
/// `(desktop origin, scale)` such that `screen = origin + desktop * scale`.
pub fn fit(avail: Rect, rects: &[Rect]) -> (Pos2, f32) {
    let mut bounds = Rect::NOTHING;
    for r in rects {
        bounds = bounds.union(*r);
    }
    if !bounds.is_positive() || !bounds.is_finite() {
        return (avail.min, 1.0);
    }
    let inner = avail.shrink(24.0);
    let scale = (inner.width() / bounds.width())
        .min(inner.height() / bounds.height())
        .max(1e-4);
    let size = bounds.size() * scale;
    let origin = inner.center() - size * 0.5 - bounds.min.to_vec2() * scale;
    (origin, scale)
}

fn to_screen(origin: Pos2, scale: f32, r: Rect) -> Rect {
    Rect::from_min_size(origin + r.min.to_vec2() * scale, r.size() * scale)
}

/// Draws the interactive Stage rig map.
pub fn show(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut CanvasState,
    monitors: &[MonitorInfo],
    editor_monitor: Option<&str>,
    format: wgpu::TextureFormat,
) {
    let avail = ui.available_rect_before_wrap();
    state.last_rect = Some(avail);
    let response = ui.allocate_rect(avail, Sense::click_and_drag());
    let painter = ui.painter_at(avail);
    painter.rect_filled(avail, 0.0, crate::theme::CANVAS_BG);

    let placed: Vec<(String, Rect)> = editor
        .project
        .outputs
        .iter()
        .filter_map(|o| {
            let p = o.placement.as_ref()?;
            Some((o.id.clone(), desktop_rect(p.x, p.y, o.width, o.height)))
        })
        .collect();
    let unplaced: Vec<String> = editor
        .project
        .outputs
        .iter()
        .filter(|o| o.placement.is_none())
        .map(|o| o.id.clone())
        .collect();
    let monitor_rects: Vec<Rect> = monitors
        .iter()
        .map(|m| desktop_rect(m.x, m.y, m.width, m.height))
        .collect();

    let dock_h = if !unplaced.is_empty() && avail.height() > 180.0 {
        92.0
    } else {
        0.0
    };
    let map_avail = if dock_h > 0.0 {
        Rect::from_min_max(avail.min, Pos2::new(avail.max.x, avail.max.y - dock_h))
    } else {
        avail
    };

    let mut all: Vec<Rect> = placed.iter().map(|(_, r)| *r).collect();
    all.extend(monitor_rects.iter().copied());
    if all.is_empty() {
        state.stage_rects.clear();
        state.stage_monitor_rects.clear();
        painter.text(
            avail.center(),
            egui::Align2::CENTER_CENTER,
            "No displays or placed projectors yet. Plug in a projector or click + projector.",
            egui::FontId::proportional(13.0),
            crate::theme::MUTED,
        );
        return;
    }

    let (origin, scale) = fit(map_avail, &all);
    let hover_pos = ui.input(|i| i.pointer.hover_pos());
    draw_monitors(
        &painter,
        editor,
        state,
        monitors,
        editor_monitor,
        &monitor_rects,
        (origin, scale, hover_pos),
    );
    draw_placed_outputs(
        ui,
        &painter,
        editor,
        state,
        monitors,
        &placed,
        avail,
        (origin, scale),
        format,
    );
    draw_overlaps(&painter, &placed, (origin, scale));
    draw_output_chrome(&painter, editor, monitors, &state.stage_rects);

    let dock_rects = if dock_h > 0.0 {
        let dock_area = Rect::from_min_max(Pos2::new(avail.min.x, avail.max.y - dock_h), avail.max);
        draw_unplaced_dock(ui, &painter, editor, state, &unplaced, dock_area, format)
    } else {
        Vec::new()
    };

    handle_stage_interaction(&response, editor, state, monitors, scale, &dock_rects);
}

fn draw_monitors(
    painter: &egui::Painter,
    editor: &Editor,
    state: &mut CanvasState,
    monitors: &[MonitorInfo],
    editor_monitor: Option<&str>,
    monitor_rects: &[Rect],
    view: (Pos2, f32, Option<Pos2>),
) {
    let (origin, scale, hover_pos) = view;
    state.stage_monitor_rects.clear();
    for (idx, (m, r)) in monitors.iter().zip(monitor_rects).enumerate() {
        let sr = to_screen(origin, scale, *r);
        state.stage_monitor_rects.push((idx, sr));
        let hovered = hover_pos.is_some_and(|p| sr.contains(p));
        let assigned: Vec<&Output> = editor
            .project
            .outputs
            .iter()
            .filter(|o| displays::placed_on(o, monitors).is_some_and(|pm| pm.name == m.name))
            .collect();
        let any_live = assigned
            .iter()
            .any(|o| editor.open_outputs.iter().any(|open| open == &o.id));
        let is_ed = is_editor_monitor(m, idx, monitors.len(), editor_monitor);
        let fill = if hovered {
            crate::theme::RAISED
        } else {
            crate::theme::PANEL
        };
        let stroke = if hovered {
            Stroke::new(1.5, crate::theme::SIGNAL)
        } else if any_live {
            Stroke::new(1.5, crate::theme::SIGNAL.linear_multiply(0.65))
        } else {
            Stroke::new(1.0, crate::theme::LINE)
        };
        painter.rect_filled(sr, 4.0, fill);
        painter.rect_stroke(sr, 4.0, stroke, egui::StrokeKind::Inside);

        let mut x_cursor = sr.min.x + 6.0;
        let y_top = sr.min.y + 4.0;
        let dpi_pct = (m.scale * 100.0).round() as u32;
        let mut header_tags = vec![(setup::display_label(m), crate::theme::MUTED)];
        if is_ed {
            header_tags.push(("(Editor)".into(), crate::theme::INFO));
        }
        if dpi_pct != 100 {
            header_tags.push((format!("{dpi_pct}% DPI"), crate::theme::MUTED));
        }
        if any_live {
            header_tags.push(("LIVE".into(), crate::theme::SIGNAL));
        } else if assigned.is_empty() {
            header_tags.push(("Click to assign".into(), crate::theme::MUTED));
        }
        let clipped = painter.with_clip_rect(sr);
        for (tag, color) in header_tags {
            let g = clipped.layout_no_wrap(tag, egui::FontId::proportional(11.0), color);
            let w = g.size().x;
            clipped.galley(Pos2::new(x_cursor, y_top), g, color);
            x_cursor += w + 8.0;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_placed_outputs(
    ui: &mut egui::Ui,
    painter: &egui::Painter,
    editor: &mut Editor,
    state: &mut CanvasState,
    _monitors: &[MonitorInfo],
    placed: &[(String, Rect)],
    avail: Rect,
    view: (Pos2, f32),
    format: wgpu::TextureFormat,
) {
    let (origin, scale) = view;
    let drag_offset = |id: &str| -> Vec2 {
        match &state.stage_drag {
            Some((d, off)) if d == id => *off,
            _ => Vec2::ZERO,
        }
    };
    state.stage_rects.clear();
    for (id, r) in placed {
        let sr = to_screen(origin, scale, r.translate(drag_offset(id)));
        state.stage_rects.push((id.clone(), sr));
        painter.rect_filled(sr, 0.0, Color32::BLACK);
        if let Some(scene) = scene_for(editor, id) {
            ui.set_clip_rect(avail);
            let scan = editor.scans.get(id);
            super::focus_view::paint_scene(
                ui,
                sr,
                format!("stage:{id}"),
                Arc::clone(&scene),
                format,
                &mut state.focus,
                scan.as_ref(),
            );
        }
        if let Some(o) = editor.project.output(id) {
            paint_optical_edge_bands(painter, sr, o);
        }
    }
}

fn paint_optical_edge_bands(painter: &egui::Painter, sr: Rect, o: &Output) {
    let band_fill = crate::theme::SIGNAL.linear_multiply(0.18);
    let band_line = Stroke::new(1.0, crate::theme::SIGNAL.linear_multiply(0.6));
    let edges = [
        (
            "L",
            o.blend.left.width as f32,
            Rect::from_min_max(
                sr.min,
                Pos2::new(sr.min.x + sr.width() * o.blend.left.width as f32, sr.max.y),
            ),
        ),
        (
            "R",
            o.blend.right.width as f32,
            Rect::from_min_max(
                Pos2::new(sr.max.x - sr.width() * o.blend.right.width as f32, sr.min.y),
                sr.max,
            ),
        ),
        (
            "T",
            o.blend.top.width as f32,
            Rect::from_min_max(
                sr.min,
                Pos2::new(sr.max.x, sr.min.y + sr.height() * o.blend.top.width as f32),
            ),
        ),
        (
            "B",
            o.blend.bottom.width as f32,
            Rect::from_min_max(
                Pos2::new(
                    sr.min.x,
                    sr.max.y - sr.height() * o.blend.bottom.width as f32,
                ),
                sr.max,
            ),
        ),
    ];
    let clipped = painter.with_clip_rect(sr);
    for (tag, w, r) in edges {
        if w <= 0.001 || !r.is_positive() {
            continue;
        }
        clipped.rect_filled(r, 0.0, band_fill);
        clipped.rect_stroke(r, 0.0, band_line, egui::StrokeKind::Inside);
        clipped.text(
            r.center(),
            egui::Align2::CENTER_CENTER,
            format!("{tag} {}%", (w * 100.0).round() as u32),
            egui::FontId::monospace(10.0),
            crate::theme::SIGNAL,
        );
    }
}

fn draw_overlaps(painter: &egui::Painter, placed: &[(String, Rect)], view: (Pos2, f32)) {
    let (origin, scale) = view;
    for (i, (_, a)) in placed.iter().enumerate() {
        for (_, b) in &placed[i + 1..] {
            let overlap = a.intersect(*b);
            if overlap.is_positive() {
                let so = to_screen(origin, scale, overlap);
                painter.rect_filled(so, 0.0, crate::theme::SIGNAL.linear_multiply(0.2));
                painter.text(
                    so.center(),
                    egui::Align2::CENTER_CENTER,
                    format!("{}x{}", overlap.width() as i32, overlap.height() as i32),
                    egui::FontId::monospace(11.0),
                    crate::theme::SIGNAL,
                );
            }
        }
    }
}

fn draw_output_chrome(
    painter: &egui::Painter,
    editor: &Editor,
    monitors: &[MonitorInfo],
    stage_rects: &[(String, Rect)],
) {
    let selected = match &editor.selection {
        Selection::Output(id) => Some(id.as_str()),
        _ => None,
    };
    for (id, sr) in stage_rects {
        let is_sel = selected == Some(id.as_str());
        let is_live = editor.open_outputs.iter().any(|o| o == id);
        painter.rect_stroke(
            *sr,
            0.0,
            Stroke::new(
                if is_sel { 2.0 } else { 1.0 },
                if is_sel {
                    crate::theme::SIGNAL
                } else {
                    Color32::from_gray(160)
                },
            ),
            egui::StrokeKind::Outside,
        );
        let o = editor.project.output(id);
        let mode_note = match o.and_then(|out| out.placement.as_ref().map(|p| (out, p))) {
            Some((out, p)) => match displays::placed_on(out, monitors) {
                Some(m) if (p.x, p.y) == (m.x, m.y) => {
                    if is_live {
                        "LIVE Fullscreen".into()
                    } else {
                        "Fullscreen".into()
                    }
                }
                _ => format!("Custom {}, {}", p.x, p.y),
            },
            None => "Floating".into(),
        };
        let label = match o {
            Some(out) => format!("{id} {}×{} · {mode_note}", out.width, out.height),
            None => id.clone(),
        };
        let label_painter = painter.with_clip_rect(*sr);
        let galley =
            label_painter.layout_no_wrap(label, egui::FontId::proportional(12.0), Color32::WHITE);
        let lpos = sr.min + Vec2::new(6.0, 22.0);
        let pill = Rect::from_min_size(lpos, galley.size()).expand2(Vec2::new(4.0, 2.0));
        label_painter.rect_filled(pill, 3.0, Color32::from_rgba_unmultiplied(12, 12, 16, 195));
        label_painter.galley(lpos, galley, Color32::WHITE);
    }
}

fn draw_unplaced_dock(
    ui: &mut egui::Ui,
    painter: &egui::Painter,
    editor: &mut Editor,
    state: &mut CanvasState,
    unplaced: &[String],
    dock: Rect,
    format: wgpu::TextureFormat,
) -> Vec<(String, Rect)> {
    painter.rect_filled(dock, 0.0, crate::theme::PANEL);
    painter.line_segment(
        [dock.left_top(), dock.right_top()],
        Stroke::new(1.0, crate::theme::LINE),
    );
    painter.text(
        dock.left_top() + Vec2::new(10.0, 6.0),
        egui::Align2::LEFT_TOP,
        "Unplaced projectors (click a projector, then click a monitor above to assign):",
        egui::FontId::proportional(11.0),
        crate::theme::MUTED,
    );
    let mut rects = Vec::with_capacity(unplaced.len());
    let mut x = dock.min.x + 10.0;
    let card_h = (dock.height() - 32.0).max(36.0);
    let card_w = ((card_h * 16.0 / 9.0) + 12.0).min(130.0);
    let y = dock.min.y + 24.0;
    let selected = match &editor.selection {
        Selection::Output(id) => Some(id.clone()),
        _ => None,
    };
    for id in unplaced {
        if x + card_w > dock.max.x - 8.0 {
            break;
        }
        let cr = Rect::from_min_size(Pos2::new(x, y), Vec2::new(card_w, card_h));
        let preview = cr.shrink2(Vec2::new(3.0, 3.0));
        painter.rect_filled(cr, 4.0, Color32::BLACK);
        if let Some(scene) = scene_for(editor, id) {
            ui.set_clip_rect(dock);
            let scan = editor.scans.get(id);
            super::focus_view::paint_scene(
                ui,
                preview,
                format!("stage-dock:{id}"),
                Arc::clone(&scene),
                format,
                &mut state.focus,
                scan.as_ref(),
            );
        }
        let is_sel = selected.as_deref() == Some(id.as_str());
        painter.rect_stroke(
            cr,
            4.0,
            Stroke::new(
                if is_sel { 2.0 } else { 1.0 },
                if is_sel {
                    crate::theme::SIGNAL
                } else {
                    crate::theme::LINE
                },
            ),
            egui::StrokeKind::Inside,
        );
        painter.with_clip_rect(cr).text(
            cr.min + Vec2::new(5.0, 3.0),
            egui::Align2::LEFT_TOP,
            id,
            egui::FontId::proportional(11.0),
            Color32::WHITE,
        );
        rects.push((id.clone(), cr));
        x += card_w + 8.0;
    }
    rects
}

fn handle_stage_interaction(
    response: &egui::Response,
    editor: &mut Editor,
    state: &mut CanvasState,
    monitors: &[MonitorInfo],
    scale: f32,
    dock_rects: &[(String, Rect)],
) {
    let hit = |pos: Pos2, rects: &[(String, Rect)]| -> Option<String> {
        rects
            .iter()
            .rev()
            .find(|(_, r)| r.contains(pos))
            .map(|(id, _)| id.clone())
    };
    if response.drag_started() {
        if let Some(id) = response
            .interact_pointer_pos()
            .and_then(|p| hit(p, &state.stage_rects))
        {
            editor.selection = Selection::Output(id.clone());
            state.output = Some(id.clone());
            state.stage_drag = Some((id, Vec2::ZERO));
        }
    }
    if response.dragged() {
        if let Some((_, off)) = &mut state.stage_drag {
            *off += response.drag_delta() / scale;
        }
    }
    if response.drag_stopped() {
        if let Some((id, off)) = state.stage_drag.take() {
            editor.move_placement(&id, off.x.round() as i32, off.y.round() as i32);
        }
    }
    if response.clicked() {
        let Some(pos) = response.interact_pointer_pos() else {
            return;
        };
        if let Some(id) = hit(pos, dock_rects).or_else(|| hit(pos, &state.stage_rects)) {
            editor.selection = Selection::Output(id.clone());
            state.output = Some(id);
        } else if let Some(&(mon_idx, _)) = state
            .stage_monitor_rects
            .iter()
            .rev()
            .find(|(_, r)| r.contains(pos))
        {
            if let Some(m) = monitors.get(mon_idx) {
                if let Some(target_id) = target_output_for_assignment(editor, monitors) {
                    editor.place_output(&target_id, Some(m));
                    editor.selection = Selection::Output(target_id.clone());
                    state.output = Some(target_id);
                }
            }
        } else {
            editor.selection = Selection::None;
        }
    }
}

#[cfg(test)]
#[allow(clippy::float_cmp)]
mod tests {
    use super::*;

    #[test]
    fn fit_scales_the_union_into_the_area() {
        let avail = Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 500.0));
        let a = desktop_rect(0, 0, 1920, 1080);
        let b = desktop_rect(1920, 0, 1920, 1080);
        let (origin, scale) = fit(avail, &[a, b]);
        let sa = to_screen(origin, scale, a);
        let sb = to_screen(origin, scale, b);
        assert!(
            (sa.width() + sb.width() - 952.0).abs() < 0.5,
            "fills the width minus margins"
        );
        assert!(sa.max.x <= sb.min.x + 0.01);
        assert!(avail.contains_rect(sa) && avail.contains_rect(sb));
        assert_eq!(fit(avail, &[]), (avail.min, 1.0));
        assert_eq!(fit(avail, &[Rect::NOTHING]), (avail.min, 1.0));
    }
}
