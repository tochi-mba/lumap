//! Mapping with the wall in view: the projector's-eye photo from the scan drawn over the Map
//! canvas, the surfaces the scan found shown as dashed outlines you click to use, and Pick an
//! object, where a click on the photo grows an outline that becomes a surface or a cut-out.

use super::canvas::{CanvasState, Tool};
use super::handles::Mapping;
use super::scan::ScanData;
use super::{Editor, Selection};
use eframe::egui::{self, Color32, Pos2, Rect, Stroke};
use lumap_core::geom::Vec2;
use lumap_core::warp::WarpKind;
pub use lumap_session::outline_surface::*;
use std::sync::Arc;

/// Draws the wall photo over the canvas, when it is on and the projector has a scan.
pub fn backdrop(ui: &egui::Ui, rect: Rect, scan: &Arc<ScanData>, state: &mut CanvasState) {
    if !state.wall_photo {
        return;
    }
    let key = Arc::as_ptr(scan) as usize;
    if state.wall_tex.as_ref().is_none_or(|(k, _)| *k != key) {
        let f = scan.photo_frame();
        let image = egui::ColorImage::from_rgba_unmultiplied(
            [f.width as usize, f.height as usize],
            &f.rgba,
        );
        let tex = ui
            .ctx()
            .load_texture("wall-photo", image, egui::TextureOptions::LINEAR);
        state.wall_tex = Some((key, tex));
    }
    if let Some((_, tex)) = &state.wall_tex {
        let alpha = (state.wall_opacity.clamp(0.0, 1.0) * 255.0) as u8;
        ui.painter().image(
            tex.id(),
            rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::from_white_alpha(alpha),
        );
    }
}

/// Found surfaces and Pick an object. Returns true when the click was theirs, so the canvas
/// does not also treat it as a selection click.
#[allow(clippy::too_many_lines)]
pub fn tools(
    ui: &egui::Ui,
    editor: &mut Editor,
    state: &mut CanvasState,
    response: &egui::Response,
    map: &Mapping,
    output: &str,
    scan: Option<&Arc<ScanData>>,
) -> bool {
    let Some(scan) = scan else {
        state.tool = Tool::Edit;
        state.picked = None;
        state.wand_seed = None;
        return false;
    };
    let size = (f64::from(scan.photo.width), f64::from(scan.photo.height));
    let to_screen = |p: Vec2| map.to_screen(Vec2::new(p.x / size.0, p.y / size.1));
    let painter = ui.painter_at(map.rect.expand(2.0));
    if state.show_found {
        for (i, s) in scan.found.iter().enumerate() {
            let pts: Vec<Pos2> = s.points.iter().map(|p| to_screen(*p)).collect();
            let chosen = state.found_pick == Some(i);
            let shallow = scan
                .stretch
                .get(i)
                .copied()
                .flatten()
                .is_some_and(|v| v > lumap_vision::square::SHALLOW);
            if shallow {
                hatch(&painter, &pts);
                if let Some(first) = pts.first() {
                    painter.text(
                        *first + egui::vec2(4.0, -14.0),
                        egui::Align2::LEFT_TOP,
                        "too shallow to map",
                        egui::FontId::proportional(11.0),
                        crate::theme::MUTED,
                    );
                }
            }
            dashed(
                &painter,
                &pts,
                if chosen {
                    crate::theme::SIGNAL
                } else {
                    Color32::from_rgba_unmultiplied(215, 255, 63, 150)
                },
            );
            if chosen {
                if let Some(first) = pts.first() {
                    painter.text(
                        *first + egui::vec2(4.0, 4.0),
                        egui::Align2::LEFT_TOP,
                        &s.label,
                        egui::FontId::proportional(11.0),
                        crate::theme::SIGNAL,
                    );
                }
            }
        }
    }
    if let Some(o) = &state.picked {
        let pts: Vec<Pos2> = o.points.iter().map(|p| to_screen(*p)).collect();
        dashed(&painter, &pts, crate::theme::SIGNAL);
    }
    draw_pins(&painter, editor, map);
    if let Some((bridge, mix)) = super::light_bridge::active_for_output(editor, output) {
        super::light_bridge::paint(&painter, map.rect, &bridge, mix);
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(16));
    }
    draw_controller_pin(&painter, editor, map, output);
    let mut consumed = false;
    if response.clicked() {
        if let Some(pos) = response.interact_pointer_pos() {
            let n = map.to_norm(pos);
            let px = Vec2::new(n.x * size.0, n.y * size.1);
            if state.tool == Tool::Pin {
                consumed = put_pin(editor, n);
            } else if state.tool == Tool::Pick {
                state.wand_seed = Some(px);
                state.picked =
                    lumap_vision::wand::pick(&scan.photo, px, state.wand_tolerance).map(|o| {
                        lumap_vision::wand::trim_outline(&o, state.wand_trim_px, size.0, size.1)
                    });
                if state.picked.is_none() {
                    editor.status = "Nothing to pick there: click inside an object.".into();
                }
                consumed = true;
            } else if state.show_found {
                let hit = scan.found.iter().position(|s| contains(&s.points, px));
                if hit.is_some() {
                    state.found_pick = hit;
                    consumed = true;
                } else {
                    state.found_pick = None;
                }
            }
        }
    }
    if state.show_found && !scan.found.is_empty() {
        let on = state.guard_edges;
        egui::Area::new(egui::Id::unique("lumap-found-actions"))
            .fixed_pos(map.rect.left_top() + egui::vec2(12.0, 32.0))
            .order(egui::Order::Foreground)
            .show(ui.ctx(), |ui| {
                crate::theme::toast_frame(false).show(ui, |ui| {
                    ui.label(format!("{} areas found", scan.found.len()));
                    ui.checkbox(&mut state.guard_edges, "Keep light off depth edges")
                        .on_hover_text(format!(
                            "Pull in by {GUARD:.0} px the sides that run along a step back in \
                             the room, so light meant for an object does not spill past its \
                             front edge onto what is behind"
                        ));
                    ui.horizontal(|ui| {
                        if crate::theme::primary_button(ui, "Combine into one surface").clicked() {
                            add_all_as_one(editor, output, &scan.found, size);
                            state.show_found = false;
                            state.found_pick = None;
                        }
                        if ui.button("Add as separate surfaces").clicked() {
                            for suggestion in &scan.found {
                                add_suggestion(editor, output, suggestion, Guard { scan, on });
                            }
                            state.show_found = false;
                            state.found_pick = None;
                        }
                        if ui.button("Hide").clicked() {
                            state.show_found = false;
                            state.found_pick = None;
                        }
                    });
                    ui.label(
                        egui::RichText::new("Click empty space any time to deselect objects.")
                            .small()
                            .weak(),
                    );
                });
            });
    }
    if state.tool == Tool::Pick {
        pick_surface_bar(ui.ctx(), state, map, scan, size);
    } else {
        state.wand_seed = None;
    }
    popups(ui, editor, state, map, output, scan, size);
    consumed
}

fn pick_surface_bar(
    ctx: &egui::Context,
    state: &mut CanvasState,
    map: &Mapping,
    scan: &ScanData,
    size: (f64, f64),
) {
    let mut changed = false;
    let mut done = false;
    egui::Area::new(egui::Id::unique("lumap-pick-surface-bar"))
        .fixed_pos(map.rect.left_top() + egui::vec2(12.0, 28.0))
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            crate::theme::toast_frame(false).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.strong("Pick Surface");
                    changed |= ui
                        .add(
                            egui::Slider::new(&mut state.wand_tolerance, 4.0..=80.0)
                                .text("Tolerance"),
                        )
                        .changed();
                    changed |= ui
                        .add(
                            egui::Slider::new(&mut state.wand_trim_px, -10.0..=10.0)
                                .suffix(" px")
                                .text("Edge trim"),
                        )
                        .changed();
                    if ui.small_button("Done").clicked() {
                        done = true;
                    }
                });
            });
        });
    if done {
        state.tool = Tool::Edit;
        state.picked = None;
        state.wand_seed = None;
    } else if changed {
        if let Some(seed) = state.wand_seed {
            state.picked = lumap_vision::wand::pick(&scan.photo, seed, state.wand_tolerance)
                .map(|o| lumap_vision::wand::trim_outline(&o, state.wand_trim_px, size.0, size.1));
        }
    }
}

/// Puts a pin where the wall photo was clicked, on the selected surface. True when it did.
fn put_pin(editor: &mut Editor, at: Vec2) -> bool {
    let Selection::Surface { id, .. } = &editor.selection else {
        editor.status = "Select a surface to pin a point of it.".into();
        return false;
    };
    let id = id.clone();
    let name = super::square::pins::next_name(editor, &id);
    match super::square::pins::pin(editor, &id, &name, at) {
        Ok(_) => {
            editor.status = format!("Pinned {name} on {id}: rename it in the inspector.");
            true
        }
        Err(e) => {
            editor.status = e;
            false
        }
    }
}

/// The pins of the selected surface, as dots with their names.
fn draw_controller_pin(painter: &egui::Painter, editor: &Editor, map: &Mapping, output: &str) {
    let Some(loc) = &editor.project.game.controller_location else {
        return;
    };
    if loc.projector.as_deref() != Some(output) {
        return;
    }
    let Some(pos) = loc.projector_pos else {
        return;
    };
    let screen = map.to_screen(Vec2::new(pos[0], pos[1]));
    let col = crate::theme::INFO;
    painter.circle_stroke(screen, 9.0, Stroke::new(1.8, col));
    painter.circle_filled(screen, 3.0, col);
    painter.text(
        screen + egui::vec2(11.0, -7.0),
        egui::Align2::LEFT_TOP,
        "DS4",
        egui::FontId::proportional(11.0),
        col,
    );
}

fn draw_pins(painter: &egui::Painter, editor: &Editor, map: &Mapping) {
    let Selection::Surface { id, .. } = &editor.selection else {
        return;
    };
    let Some(s) = editor.project.surface(id) else {
        return;
    };
    let WarpKind::Quad(q) = &s.warp else { return };
    let Ok(h) = q.homography() else { return };
    for p in &s.pins {
        let Some(at) = h.map(p.at) else { continue };
        let pos = map.to_screen(at);
        painter.circle_stroke(pos, 4.0, Stroke::new(2.0, crate::theme::SIGNAL));
        painter.text(
            pos + egui::vec2(6.0, -6.0),
            egui::Align2::LEFT_BOTTOM,
            &p.name,
            egui::FontId::proportional(11.0),
            crate::theme::SIGNAL,
        );
    }
}

/// The little menus beside a chosen suggestion or a picked outline.
fn popups(
    ui: &egui::Ui,
    editor: &mut Editor,
    state: &mut CanvasState,
    map: &Mapping,
    output: &str,
    scan: &ScanData,
    size: (f64, f64),
) {
    let norm = |p: Vec2| Vec2::new(p.x / size.0, p.y / size.1);
    let on = state.guard_edges;
    if let Some(i) = state.found_pick {
        let Some(s) = scan.found.get(i).cloned() else {
            state.found_pick = None;
            return;
        };
        let anchor = map.to_screen(norm(s.points[0])) + egui::vec2(0.0, -34.0);
        let mut close = false;
        egui::Area::new(egui::Id::unique("lumap-found-menu"))
            .fixed_pos(anchor)
            .order(egui::Order::Foreground)
            .show(ui.ctx(), |ui| {
                crate::theme::toast_frame(false).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        if crate::theme::primary_button(ui, "Combine all into one").clicked() {
                            add_all_as_one(editor, output, &scan.found, size);
                            state.show_found = false;
                            close = true;
                        }
                        if ui.button("Use only this").clicked() {
                            add_suggestion(editor, output, &s, Guard { scan, on });
                            close = true;
                        }
                        if ui
                            .button(format!("Keep all {} separate", scan.found.len()))
                            .clicked()
                        {
                            for suggestion in &scan.found {
                                add_suggestion(editor, output, suggestion, Guard { scan, on });
                            }
                            close = true;
                        }
                        if ui.button("Cancel").clicked() {
                            close = true;
                        }
                    });
                });
            });
        if close {
            state.found_pick = None;
        }
    }
    if let Some(o) = state.picked.clone() {
        let anchor = map.to_screen(norm(o.points[0])) + egui::vec2(0.0, -34.0);
        let selected = match &editor.selection {
            Selection::Surface { id, .. } => Some(id.clone()),
            _ => None,
        };
        let mut close = false;
        egui::Area::new(egui::Id::unique("lumap-pick-menu"))
            .fixed_pos(anchor)
            .order(egui::Order::Foreground)
            .show(ui.ctx(), |ui| {
                crate::theme::toast_frame(false).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        if crate::theme::primary_button(ui, "Make a surface").clicked() {
                            add_outline(editor, output, &o, Guard { scan, on });
                            close = true;
                        }
                        if let Some(sid) = &selected {
                            if ui
                                .button(format!("Cut it out of {sid}"))
                                .on_hover_text("Light stays off this object")
                                .clicked()
                            {
                                cut_out(editor, sid, &o, size);
                                close = true;
                            }
                        }
                        if ui.button("Cancel").clicked() {
                            close = true;
                        }
                    });
                });
            });
        if close {
            state.picked = None;
            state.wand_seed = None;
        }
    }
}

/// Hatches the inside of an outline on screen: what the projector's light only grazes.
fn hatch(painter: &egui::Painter, pts: &[Pos2]) {
    if pts.len() < 3 {
        return;
    }
    let poly: Vec<Vec2> = pts
        .iter()
        .map(|p| Vec2::new(f64::from(p.x), f64::from(p.y)))
        .collect();
    let (lo, hi) = poly.iter().fold(
        (Vec2::new(f64::MAX, f64::MAX), Vec2::new(f64::MIN, f64::MIN)),
        |(lo, hi), p| {
            (
                Vec2::new(lo.x.min(p.x), lo.y.min(p.y)),
                Vec2::new(hi.x.max(p.x), hi.y.max(p.y)),
            )
        },
    );
    let stroke = Stroke::new(1.0, crate::theme::MUTED);
    // Diagonals eight points apart, drawn in short pieces where they are inside.
    let (step, piece) = (8.0, 3.0);
    let span = (hi.x - lo.x) + (hi.y - lo.y);
    let mut k = 0.0;
    while k < span {
        let mut t = 0.0;
        while t < hi.y - lo.y {
            let a = Vec2::new(lo.x + k - t, lo.y + t);
            let b = Vec2::new(a.x - piece, a.y + piece);
            let near = a.x <= hi.x && b.x >= lo.x;
            if near && contains(&poly, a) && contains(&poly, b) {
                painter.line_segment(
                    [
                        Pos2::new(a.x as f32, a.y as f32),
                        Pos2::new(b.x as f32, b.y as f32),
                    ],
                    stroke,
                );
            }
            t += piece;
        }
        k += step;
    }
}

/// Point in polygon (even-odd).
fn contains(poly: &[Vec2], p: Vec2) -> bool {
    let mut inside = false;
    let n = poly.len();
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            inside = !inside;
        }
    }
    inside
}

/// A dashed closed outline.
fn dashed(painter: &egui::Painter, pts: &[Pos2], color: Color32) {
    if pts.len() < 2 {
        return;
    }
    let mut closed = pts.to_vec();
    closed.push(pts[0]);
    painter.add(egui::Shape::dashed_line(
        &closed,
        Stroke::new(2.0, color),
        7.0,
        5.0,
    ));
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic)]
pub(crate) mod tests {
    use super::*;

    pub(crate) use super::super::scan::leaning_scan;

    #[test]
    fn points_inside_polygons_are_found() {
        let square = [
            Vec2::new(0.0, 0.0),
            Vec2::new(10.0, 0.0),
            Vec2::new(10.0, 10.0),
            Vec2::new(0.0, 10.0),
        ];
        assert!(contains(&square, Vec2::new(5.0, 5.0)));
        assert!(!contains(&square, Vec2::new(15.0, 5.0)));
    }
}
