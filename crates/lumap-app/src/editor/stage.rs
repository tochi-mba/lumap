//! Interactive Stage view: physical monitor rig map with friendly labels, `(Editor)` / DPI /
//! `Live` badges, click-to-assign and drag-to-assign routing that names the projector it will
//! place, labelled overlaps with optical edge-blend bands, and a scrolling dock of live
//! mini-previews for projectors that are not on a display yet.

mod dock;
pub mod menu;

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

/// The size of an overlap between two projectors, in words: `Overlap 384x1080 px`.
fn overlap_label(overlap: Rect) -> String {
    format!(
        "Overlap {}x{} px",
        overlap.width().round() as i32,
        overlap.height().round() as i32
    )
}

/// The projector a click on a display places there, and whether it is on a display already (the
/// click then moves it).
pub(crate) fn assignment_target(
    editor: &Editor,
    monitors: &[MonitorInfo],
) -> Option<(String, bool)> {
    let id = target_output_for_assignment(editor, monitors)?;
    let placed = editor
        .project
        .output(&id)
        .is_some_and(|o| displays::placed_on(o, monitors).is_some());
    Some((id, placed))
}

/// What a click on a free display does, naming the projector that will land there. `target` is
/// that projector and whether it is on a display already.
pub(crate) fn click_to_move_projector_here(target: Option<(&str, bool)>) -> String {
    match target {
        Some((id, false)) => format!("Click to put projector \"{id}\" here"),
        Some((id, true)) => format!("Click to move projector \"{id}\" here"),
        None => "Add a projector to use this display".into(),
    }
}

fn assign_hint(target: Option<(&str, bool)>) -> String {
    click_to_move_projector_here(target)
}

const HOVER_DISPLAY_ID: &str = "lumap-stage-hover-display";

/// Marks `monitor_name` as hovered/focused for the current frame so Stage highlights it and
/// flashes its name.
pub(crate) fn flash_display_on_hover(ctx: &egui::Context, monitor_name: &str) {
    let frame = ctx.cumulative_frame_nr();
    ctx.data_mut(|d| {
        d.insert_temp(
            egui::Id::unique(HOVER_DISPLAY_ID),
            (frame, monitor_name.to_string()),
        )
    });
}

fn take_hovered_display(ctx: &egui::Context) -> Option<String> {
    let (frame, name) =
        ctx.data_mut(|d| d.remove_temp::<(u64, String)>(egui::Id::unique(HOVER_DISPLAY_ID)))?;
    (frame == ctx.cumulative_frame_nr()).then_some(name)
}

/// What letting go of a dragged dock card does: over a display it lands there, anywhere else it
/// stays in the dock.
fn drop_hint(id: &str, over_display: bool) -> String {
    if over_display {
        format!("Drop to put projector \"{id}\" here")
    } else {
        format!("Drop projector \"{id}\" on a display")
    }
}

/// One display in words, for screen readers and tests: the projectors it shows, or what a click
/// on it would do.
fn display_words(assigned: &[&str], target: Option<(&str, bool)>) -> String {
    if assigned.is_empty() {
        return assign_hint(target);
    }
    let names: Vec<String> = assigned.iter().map(|id| format!("\"{id}\"")).collect();
    format!("Shows projector {}", names.join(", "))
}

/// Height of the dock that lists the projectors that are not on a display yet.
const DOCK_H: f32 = 100.0;

/// What the pointer is about to do to a display, worked out before anything is drawn so the
/// display can light up and the words can name the projector.
struct Intent {
    /// The display a click or a drop would put a projector on.
    display: Option<usize>,
    /// What to say beside the pointer.
    words: String,
    /// Where the pointer is.
    at: Pos2,
}

/// Draws the interactive Stage rig map.
pub fn show(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut CanvasState,
    monitors: &[MonitorInfo],
    editor_monitor: Option<&str>,
    format: wgpu::TextureFormat,
    actions: &mut super::panels::Actions,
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
        DOCK_H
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
            "No displays or placed projectors yet. Plug in a projector or click Add a projector.",
            egui::FontId::proportional(13.0),
            crate::theme::MUTED,
        );
        menu::show(&response, editor, state, monitors, actions);
        return;
    }

    let (origin, scale) = fit(map_avail, &all);
    let drag_offset = |id: &str| match &state.stage_drag {
        Some((d, off)) if d == id => *off,
        _ => Vec2::ZERO,
    };
    let stage_rects: Vec<(String, Rect)> = placed
        .iter()
        .map(|(id, r)| {
            let moved = r.translate(drag_offset(id));
            (id.clone(), to_screen(origin, scale, moved))
        })
        .collect();
    state.stage_rects = stage_rects;
    state.stage_monitor_rects = monitor_rects
        .iter()
        .enumerate()
        .map(|(idx, r)| (idx, to_screen(origin, scale, *r)))
        .collect();

    let intent = pointer_intent(ui, &response, editor, state, monitors, &unplaced);
    let hovered_display = take_hovered_display(ui.ctx());
    let hot = intent.as_ref().and_then(|i| i.display).or_else(|| {
        hovered_display
            .as_deref()
            .and_then(|name| monitors.iter().position(|m| m.name == name))
    });
    draw_monitors(ui, &painter, editor, state, monitors, editor_monitor, hot);
    draw_placed_outputs(ui, &painter, editor, state, avail, format);
    draw_overlaps(ui, &painter, &placed, (origin, scale));
    draw_output_chrome(&painter, editor, monitors, &state.stage_rects);
    let mark_clicked =
        draw_stage_trouble_marks(ui, &painter, editor, &state.stage_rects, avail, actions);
    state.ghost.paint_stage(&painter, &state.stage_rects);
    paint_stage_preview_and_flash(
        ui,
        &painter,
        editor,
        state,
        monitors,
        hovered_display.as_deref(),
        hot,
    );

    if dock_h > 0.0 {
        let dock_area = Rect::from_min_max(Pos2::new(avail.min.x, avail.max.y - dock_h), avail.max);
        dock::show(ui, editor, state, monitors, &unplaced, dock_area, format);
    }
    if let Some(intent) = &intent {
        paint_pointer_words(ui.ctx(), avail, intent.at, &intent.words);
    }

    if !mark_clicked {
        handle_stage_interaction(&response, editor, state, monitors, scale);
    }
    menu::show(&response, editor, state, monitors, actions);
}

fn paint_stage_preview_and_flash(
    ui: &egui::Ui,
    painter: &egui::Painter,
    editor: &mut Editor,
    state: &mut CanvasState,
    monitors: &[MonitorInfo],
    hovered_display: Option<&str>,
    hot: Option<usize>,
) {
    if let Some(req) = super::ghost_overlay::PreviewRequest::take(ui.ctx()) {
        if !editor.show_mode {
            if req.on_wall && req.preview.outline.len() == 4 {
                editor.glow_at(
                    &req.preview.output,
                    [
                        req.preview.outline[0],
                        req.preview.outline[1],
                        req.preview.outline[2],
                        req.preview.outline[3],
                    ],
                );
            }
            state.ghost.paint_stage_preview(
                painter,
                &state.stage_rects,
                editor.show_mode,
                &req.preview,
            );
        }
    }
    if let Some(mon_idx) = hot.filter(|_| hovered_display.is_some()) {
        if let (Some(m), Some((_, sr))) = (
            monitors.get(mon_idx),
            state
                .stage_monitor_rects
                .iter()
                .find(|(i, _)| *i == mon_idx),
        ) {
            paint_display_flash(painter, *sr, &setup::display_label(m));
        }
    }
}

/// Works out what the pointer would do to the display under it: a dock card being dragged
/// lands there, and a click on a free part of a display places the projector that
/// `target_output_for_assignment` picks.
fn pointer_intent(
    ui: &egui::Ui,
    response: &egui::Response,
    editor: &Editor,
    state: &CanvasState,
    monitors: &[MonitorInfo],
    unplaced: &[String],
) -> Option<Intent> {
    let at = ui.input(|i| i.pointer.hover_pos())?;
    let display = state
        .stage_monitor_rects
        .iter()
        .rev()
        .find(|(_, r)| r.contains(at))
        .map(|(idx, _)| *idx);
    if let Some(id) = dock::dragged_card(ui.ctx(), unplaced) {
        return Some(Intent {
            display,
            words: drop_hint(&id, display.is_some()),
            at,
        });
    }
    let over_projector = state.stage_rects.iter().any(|(_, r)| r.contains(at));
    if !response.hovered() || state.stage_drag.is_some() || over_projector {
        return None;
    }
    display?;
    let target = assignment_target(editor, monitors);
    Some(Intent {
        display: display.filter(|_| target.is_some()),
        words: assign_hint(target.as_ref().map(|(id, placed)| (id.as_str(), *placed))),
        at,
    })
}

/// Says what the pointer is about to do, in a small box beside it and above everything else.
fn paint_pointer_words(ctx: &egui::Context, bounds: Rect, at: Pos2, words: &str) {
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Tooltip,
        egui::Id::unique("lumap-stage-pointer-words"),
    ));
    let galley = painter.layout_no_wrap(
        words.to_owned(),
        egui::FontId::proportional(12.0),
        crate::theme::TEXT,
    );
    let size = galley.size() + Vec2::new(12.0, 8.0);
    let min = Pos2::new(
        (at.x + 14.0)
            .min(bounds.max.x - size.x - 4.0)
            .max(bounds.min.x + 4.0),
        (at.y + 18.0)
            .min(bounds.max.y - size.y - 4.0)
            .max(bounds.min.y + 4.0),
    );
    let pill = Rect::from_min_size(min, size);
    painter.rect_filled(pill, 4.0, crate::theme::RAISED);
    painter.rect_stroke(
        pill,
        4.0,
        Stroke::new(1.0, crate::theme::SIGNAL),
        egui::StrokeKind::Inside,
    );
    painter.galley(pill.min + Vec2::new(6.0, 4.0), galley, crate::theme::TEXT);
}

/// Flashes the display's own name over its Stage rectangle while hovered in the Output menu.
fn paint_display_flash(painter: &egui::Painter, sr: Rect, label: &str) {
    painter.rect_filled(sr, 4.0, crate::theme::SIGNAL.linear_multiply(0.18));
    painter.rect_stroke(
        sr,
        4.0,
        Stroke::new(2.0, crate::theme::SIGNAL),
        egui::StrokeKind::Inside,
    );
    let galley = painter.layout_no_wrap(
        label.to_owned(),
        egui::FontId::proportional(14.0),
        crate::theme::INK,
    );
    let pill = Rect::from_center_size(sr.center(), galley.size() + Vec2::new(14.0, 8.0));
    painter.rect_filled(pill, 4.0, crate::theme::SIGNAL);
    painter.galley(pill.min + Vec2::new(7.0, 4.0), galley, crate::theme::INK);
}

fn draw_monitors(
    ui: &egui::Ui,
    painter: &egui::Painter,
    editor: &Editor,
    state: &CanvasState,
    monitors: &[MonitorInfo],
    editor_monitor: Option<&str>,
    hot: Option<usize>,
) {
    let target = assignment_target(editor, monitors);
    let target = target.as_ref().map(|(id, placed)| (id.as_str(), *placed));
    for ((idx, sr), m) in state.stage_monitor_rects.iter().zip(monitors) {
        let (idx, sr) = (*idx, *sr);
        let hovered = hot == Some(idx);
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

        // The display's name and what it shows, for screen readers and the UI tests. It only
        // senses hovering, so clicks and drags still reach the stage underneath.
        let names: Vec<&str> = assigned.iter().map(|o| o.id.as_str()).collect();
        let words = format!(
            "{}: {}",
            setup::display_label(m),
            display_words(&names, target)
        );
        ui.interact(
            sr,
            ui.make_persistent_id(("stage-display", idx)),
            Sense::hover(),
        )
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &words));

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
            let tag = if target.is_some() {
                "Click to assign"
            } else {
                "No projector yet"
            };
            header_tags.push((tag.into(), crate::theme::MUTED));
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

fn draw_placed_outputs(
    ui: &mut egui::Ui,
    painter: &egui::Painter,
    editor: &mut Editor,
    state: &mut CanvasState,
    avail: Rect,
    format: wgpu::TextureFormat,
) {
    for (id, sr) in state.stage_rects.clone() {
        let id = id.as_str();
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

fn draw_overlaps(
    ui: &egui::Ui,
    painter: &egui::Painter,
    placed: &[(String, Rect)],
    view: (Pos2, f32),
) {
    let (origin, scale) = view;
    for (i, (id_a, a)) in placed.iter().enumerate() {
        for (id_b, b) in &placed[i + 1..] {
            let overlap = a.intersect(*b);
            if overlap.is_positive() {
                let so = to_screen(origin, scale, overlap);
                let label = overlap_label(overlap);
                painter.rect_filled(so, 0.0, crate::theme::SIGNAL.linear_multiply(0.2));
                paint_overlap_label(painter, so, &label);
                // The same words for screen readers and the UI tests, and what the band means
                // on hover. It only senses hovering, so the projectors under it still drag.
                let band = ui
                    .interact(
                        so,
                        ui.make_persistent_id(("stage-overlap", id_a, id_b)),
                        Sense::hover(),
                    )
                    .on_hover_text(format!(
                        "Projectors \"{id_a}\" and \"{id_b}\" both light this strip. Edge \
                         blending fades each one out across it, so it is not twice as bright."
                    ));
                band.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &label));
            }
        }
    }
}

/// Writes an overlap's label in the middle of its band, on a dark backing so it reads over any
/// picture, and on two lines when the band is too narrow for one.
fn paint_overlap_label(painter: &egui::Painter, band: Rect, label: &str) {
    let font = egui::FontId::monospace(11.0);
    let one_line = painter.layout_no_wrap(label.to_owned(), font.clone(), crate::theme::SIGNAL);
    let galley = if one_line.size().x + 8.0 <= band.width() {
        one_line
    } else {
        let stacked = label.replacen(' ', "\n", 1);
        painter.layout_no_wrap(stacked, font, crate::theme::SIGNAL)
    };
    let pill = Rect::from_center_size(band.center(), galley.size() + Vec2::new(8.0, 4.0));
    painter.rect_filled(pill, 3.0, Color32::from_rgba_unmultiplied(12, 12, 16, 195));
    painter.galley(pill.min + Vec2::new(4.0, 2.0), galley, crate::theme::SIGNAL);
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
                    if is_live && editor.windows_not_fullscreen.contains(id) {
                        "LIVE, not full screen".into()
                    } else if is_live {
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

fn handle_stage_interaction(
    response: &egui::Response,
    editor: &mut Editor,
    state: &mut CanvasState,
    monitors: &[MonitorInfo],
    scale: f32,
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
        if let Some(id) = hit(pos, &state.stage_rects) {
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

/// Where and how to place a surface's missing-content mark in an editor view.
pub(super) struct TroublePlace<'a> {
    pub(super) scope: &'a str,
    pub(super) surface: &'a str,
    pub(super) bounds: Rect,
    pub(super) clip: Rect,
    pub(super) draw: bool,
}

/// Accessible name for a surface whose content cannot be shown, e.g. `"Door: its film is missing"`.
#[must_use]
pub(super) fn trouble_mark_label(surface_id: &str, why: &str) -> String {
    format!("{surface_id}: {}", why.trim_end_matches('.'))
}

/// Places a readable, clickable trouble mark with warning icon and reason over a surface in
/// an editor view, clamped inside `place.clip`. Never drawn on a projector.
pub(super) fn paint_trouble_mark(
    ui: &mut egui::Ui,
    painter: &egui::Painter,
    editor: &mut Editor,
    actions: &mut super::panels::Actions,
    trouble: &lumap_session::state::content_trouble::ContentTrouble,
    place: TroublePlace<'_>,
) -> bool {
    let accent = crate::theme::LIVE;
    let (icon_side, pad_x, pad_y, gap) = (14.0_f32, 6.0_f32, 4.0_f32, 5.0_f32);
    let show_why = place.bounds.height() >= 48.0 && place.clip.width() >= 180.0;
    let text = if show_why {
        format!("No picture: {}\n{}", trouble.id, trouble.why)
    } else {
        format!("No picture: {}", trouble.id)
    };
    let max_w = (place.clip.width() - icon_side - gap - pad_x * 2.0 - 8.0).clamp(80.0, 320.0);
    let galley = painter.layout(text, egui::FontId::proportional(11.5), accent, max_w);
    let size = Vec2::new(
        icon_side + gap + galley.size().x + pad_x * 2.0,
        icon_side.max(galley.size().y) + pad_y * 2.0,
    );
    let (min_x, min_y) = (place.clip.left() + 4.0, place.clip.top() + 4.0);
    let max_x = (place.clip.right() - size.x - 4.0).max(min_x);
    let max_y = (place.clip.bottom() - size.y - 4.0).max(min_y);
    let c = place.bounds.center();
    let tl = Pos2::new(
        (c.x - size.x * 0.5).clamp(min_x, max_x),
        (c.y - size.y * 0.5).clamp(min_y, max_y),
    );
    let pill = Rect::from_min_size(tl, size);
    if place.draw {
        painter.rect_filled(pill, 4.0, crate::theme::INK);
        painter.rect_stroke(
            pill,
            4.0,
            Stroke::new(1.2, accent),
            egui::StrokeKind::Inside,
        );
        let ir = Rect::from_min_size(
            Pos2::new(pill.left() + pad_x, pill.center().y - icon_side * 0.5),
            Vec2::splat(icon_side),
        );
        crate::theme::icons::paint_icon(painter, ir, crate::theme::icons::Icon::Warning, accent);
        painter.galley(
            Pos2::new(ir.right() + gap, pill.center().y - galley.size().y * 0.5),
            galley,
            accent,
        );
    }
    let a11y = trouble_mark_label(place.surface, &trouble.why);
    let is_file = editor
        .project
        .source(&trouble.id)
        .is_some_and(|s| s.kind.path().is_some());
    let hover = if is_file {
        format!("{}\nClick to find the missing file.", trouble.said())
    } else {
        trouble.said()
    };
    let id = ui.make_persistent_id(("trouble-mark", place.scope, place.surface));
    let resp = ui.interact(pill, id, Sense::click()).on_hover_text(hover);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &a11y));
    if !resp.clicked() {
        return false;
    }
    editor.extra_selected.clear();
    if is_file {
        editor.selection = Selection::Surface {
            id: place.surface.to_owned(),
            mask: None,
        };
        actions.relink_source = Some(trouble.id.clone());
    } else {
        editor.selection = Selection::Source(trouble.id.clone());
    }
    true
}

fn draw_stage_trouble_marks(
    ui: &mut egui::Ui,
    painter: &egui::Painter,
    editor: &mut Editor,
    stage_rects: &[(String, Rect)],
    clip: Rect,
    actions: &mut super::panels::Actions,
) -> bool {
    let mut clicked = false;
    for (out_id, sr) in stage_rects {
        let map = super::handles::Mapping { rect: *sr };
        let clipped = painter.with_clip_rect(*sr);
        let troubled: Vec<_> = editor
            .project
            .surfaces_for_output(out_id)
            .filter(|s| s.visible)
            .filter_map(|s| {
                Some((
                    s.id.clone(),
                    s.warp.clone(),
                    editor.trouble_with(&s.source)?,
                ))
            })
            .collect();
        for (surface, warp, trouble) in troubled {
            super::handles_draw::draw_wireframe(
                &clipped,
                &map,
                &warp,
                &[],
                None,
                crate::theme::LIVE,
            );
            let mut bounds = Rect::NOTHING;
            for p in warp.points() {
                bounds.extend_with(map.to_screen(p));
            }
            if bounds.is_finite() {
                let place = TroublePlace {
                    scope: "stage",
                    surface: &surface,
                    bounds,
                    clip,
                    draw: true,
                };
                clicked |= paint_trouble_mark(ui, painter, editor, actions, &trouble, place);
            }
        }
    }
    clicked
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

    #[test]
    fn an_overlap_is_labelled_with_its_size_in_pixels() {
        let left = desktop_rect(0, 0, 1920, 1080);
        let right = desktop_rect(1536, 0, 1920, 1080);
        assert_eq!(overlap_label(left.intersect(right)), "Overlap 384x1080 px");
        let below = desktop_rect(0, 900, 1920, 1080);
        assert_eq!(overlap_label(left.intersect(below)), "Overlap 1920x180 px");
    }

    #[test]
    fn hints_name_the_projector_that_will_land_on_the_display() {
        assert_eq!(
            assign_hint(Some(("left", false))),
            "Click to put projector \"left\" here"
        );
        // One that is on a display already moves.
        assert_eq!(
            assign_hint(Some(("left", true))),
            "Click to move projector \"left\" here"
        );
        assert_eq!(assign_hint(None), "Add a projector to use this display");
        assert_eq!(
            drop_hint("output-2", true),
            "Drop to put projector \"output-2\" here"
        );
        assert_eq!(
            drop_hint("output-2", false),
            "Drop projector \"output-2\" on a display"
        );
    }

    #[test]
    fn a_display_says_what_it_shows_or_what_a_click_would_put_there() {
        assert_eq!(
            display_words(&[], Some(("left", false))),
            "Click to put projector \"left\" here"
        );
        assert_eq!(
            display_words(&[], None),
            "Add a projector to use this display"
        );
        assert_eq!(
            display_words(&["left"], Some(("right", false))),
            "Shows projector \"left\""
        );
        assert_eq!(
            display_words(&["left", "right"], None),
            "Shows projector \"left\", \"right\""
        );
    }

    #[test]
    fn trouble_mark_label_names_surface_and_reason() {
        assert_eq!(
            trouble_mark_label("Door", "its film is missing."),
            "Door: its film is missing"
        );
        assert_eq!(
            trouble_mark_label("logo", "the file poster.png is missing"),
            "logo: the file poster.png is missing"
        );
    }

    #[test]
    #[allow(clippy::unwrap_used)]
    fn missing_content_mark_shows_and_relinks_in_every_view() {
        use super::super::canvas::{show as show_canvas, CanvasView};
        use super::super::panels::Actions;
        use egui_kittest::kittest::{NodeT, Queryable};
        use lumap_core::project::{demo_project, Placement, Source, SourceKind};
        let fmt = wgpu::TextureFormat::Bgra8Unorm;
        for view in [
            CanvasView::Projector,
            CanvasView::WholeRoom,
            CanvasView::Stage,
        ] {
            let mut project = demo_project();
            project.outputs[1].placement = Some(Placement {
                monitor: "DISPLAY1".into(),
                x: 0,
                y: 0,
            });
            project.sources.push(Source {
                id: "poster".into(),
                kind: SourceKind::Image {
                    path: "no-such-folder/poster.png".into(),
                },
            });
            project.surface_mut("logo").unwrap().source = "poster".into();
            let mut ed = Editor::new(project, None);
            ed.sources.sync(&ed.project);
            for _ in 0..100 {
                if ed.trouble_with("poster").is_some() {
                    break;
                }
                ed.poll_sources(false);
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            ed.scans
                .put(lumap_session::scan::map_room::scan_of("right", &[]));
            assert!(ed.trouble_with("poster").is_some());
            let mons = vec![MonitorInfo {
                name: "DISPLAY1".into(),
                x: 0,
                y: 0,
                width: 1920,
                height: 1080,
                scale: 1.0,
            }];
            let st = CanvasState {
                view,
                output: Some("right".into()),
                ..CanvasState::default()
            };
            let mut h = egui_kittest::Harness::builder()
                .with_size(Vec2::new(1200.0, 720.0))
                .build_ui_state(
                    move |ui, (ed, st, act): &mut (Editor, CanvasState, Actions)| {
                        if st.is_stage() {
                            show(ui, ed, st, &mons, Some("DISPLAY1"), fmt, act);
                        } else {
                            show_canvas(ui, ed, st, fmt, act);
                        }
                    },
                    (ed, st, Actions::default()),
                );
            h.run_steps(3);
            let node = h.get_by_label_contains("logo: ");
            assert!(node.rect().width() >= 40.0 && node.rect().height() >= 18.0);
            node.click();
            h.run_steps(2);
            let (ed, _, act) = h.state();
            assert_eq!(
                act.relink_source.as_deref(),
                Some("poster"),
                "view {view:?}"
            );
            assert_eq!(
                ed.selection,
                Selection::Surface {
                    id: "logo".into(),
                    mask: None
                }
            );
        }
    }
}
