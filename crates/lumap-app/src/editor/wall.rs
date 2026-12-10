//! Mapping with the wall in view: the projector's-eye photo from the scan drawn over the Map
//! canvas, the surfaces the scan found shown as dashed outlines you click to use, and Pick an
//! object, where a click on the photo grows an outline that becomes a surface or a cut-out.

use super::canvas::{CanvasState, Tool};
use super::handles::Mapping;
use super::scan::ScanData;
use super::{Editor, Selection};
use eframe::egui::{self, Color32, Pos2, Rect, Stroke};
use lumap_core::geom::Vec2;
use lumap_core::mask::Mask;
use lumap_core::warp::{Quad, WarpKind};
use lumap_vision::find::{Suggestion, SuggestionKind};
use lumap_vision::wand::Outline;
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
        ui.ctx().request_repaint();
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
                state.picked = lumap_vision::wand::pick(&scan.photo, px, 24.0);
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
            .fixed_pos(map.rect.left_top() + egui::vec2(12.0, 12.0))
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
    popups(ui, editor, state, map, output, scan, size);
    consumed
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
    let col = Color32::from_rgb(56, 189, 248);
    for pad in super::light_bridge::resolve_all_pads(editor, output) {
        let screen = map.to_screen(Vec2::new(f64::from(pad.pos[0]), f64::from(pad.pos[1])));
        painter.circle_stroke(screen, 9.0, Stroke::new(1.8, col));
        painter.circle_filled(screen, 3.0, col);
        let label = if pad.edge {
            format!("{} ->", pad.label)
        } else {
            pad.label
        };
        let (align, offset) = if pad.pos[0] > 0.85 {
            (egui::Align2::RIGHT_TOP, egui::vec2(-11.0, -7.0))
        } else {
            (egui::Align2::LEFT_TOP, egui::vec2(11.0, -7.0))
        };
        painter.text(
            screen + offset,
            align,
            label,
            egui::FontId::proportional(11.0),
            col,
        );
    }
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
#[allow(clippy::too_many_lines)]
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
        }
    }
}

/// How far in, in projector pixels, the sides of a new surface that run along a step back in the
/// room are pulled: about the scan map's error right at such an edge.
pub const GUARD: f64 = 4.0;

/// Whether, and against which scan, a new surface's sides are kept off depth edges.
pub struct Guard<'a> {
    /// The scan whose steps and size are used.
    pub scan: &'a ScanData,
    /// False leaves the outline as found.
    pub on: bool,
}

impl Guard<'_> {
    /// An outline in projector pixels, guarded when on, as normalised output coordinates.
    fn apply(&self, px: &[Vec2]) -> Vec<Vec2> {
        let size = (
            f64::from(self.scan.photo.width),
            f64::from(self.scan.photo.height),
        );
        let pts = if self.on {
            guard(self.scan, px, GUARD).0
        } else {
            px.to_vec()
        };
        pts.iter()
            .map(|p| Vec2::new(p.x / size.0, p.y / size.1))
            .collect()
    }
}

/// An outline in projector pixels with the sides that run along a step back in the room pulled
/// in by `by` pixels, and which sides those were. A side is on a step when most of it, seen by
/// the camera, is.
pub fn guard(scan: &ScanData, px: &[Vec2], by: f64) -> (Vec<Vec2>, Vec<usize>) {
    let n = px.len();
    if n < 3 || by <= 0.0 {
        return (px.to_vec(), Vec::new());
    }
    let on_step: Vec<usize> = (0..n)
        .filter(|&i| {
            let (a, b) = (px[i], px[(i + 1) % n]);
            let parts = (a.distance(b) / 4.0).ceil().max(1.0) as usize;
            let seen: Vec<Vec2> = (0..=parts)
                .filter_map(|k| scan.map.sample(a + (b - a) * (k as f64 / parts as f64)))
                .collect();
            seen.len() * 2 > parts && scan.steps.along(&seen) >= 0.5
        })
        .collect();
    let mut sides = vec![0.0; n];
    for i in &on_step {
        sides[*i] = by;
    }
    (lumap_core::inset::inset(px, &sides), on_step)
}

/// Adds a surface shaped like a suggestion: a quad pinned to its corners, a polygon or circle as
/// a surface over its bounds with a window cut-out of its outline.
pub fn add_suggestion(editor: &mut Editor, output: &str, s: &Suggestion, guard: Guard<'_>) {
    let pts = guard.apply(&s.points);
    let name = s.label.to_lowercase().replace(' ', "-");
    match s.kind {
        SuggestionKind::Quad if pts.len() == 4 => {
            let q = Quad {
                corners: [pts[0], pts[1], pts[2], pts[3]],
            };
            editor.add_surface_shaped(output, &name, WarpKind::Quad(q), Vec::new());
        }
        _ => {
            let _ = add_bounded(editor, output, &name, &pts, true);
        }
    }
}

/// Adds the biggest straight screen the scan allows on `output`: a surface that looks upright
/// and rectangular from where the camera stood. `clear` keeps it to wall with nothing standing
/// in front; otherwise it is the whole picture squared up. One undo step. Returns the new
/// surface's id.
pub fn add_straight_screen(
    editor: &mut Editor,
    output: &str,
    clear: bool,
) -> Result<String, String> {
    use lumap_vision::screen::Cover;
    let scan = editor.scans.get(output).ok_or_else(|| {
        if editor.scans.loading(output) {
            format!("{output}'s scan is still loading. Try again in a moment.")
        } else {
            format!("{output} has no scan yet. Scan the room first.")
        }
    })?;
    let (w, h) = (f64::from(scan.corr.proj_w), f64::from(scan.corr.proj_h));
    let cover = if clear {
        Cover::ClearWall
    } else {
        Cover::Picture
    };
    let screen = lumap_vision::screen::straight(&scan.corr, w / h, cover).ok_or(
        "The scan shows no flat wall big enough for a screen. Aim the camera so it sees more of \
         the wall, then scan again.",
    )?;
    let quad = Quad {
        corners: screen.corners.map(|p| Vec2::new(p.x / w, p.y / h)),
    };
    editor
        .add_surface_shaped(output, "screen", WarpKind::Quad(quad), Vec::new())
        .ok_or_else(|| "Leave show mode to add a surface.".into())
}

/// Turns every detected area into one connected surface. Detection often fragments a wall at
/// furniture, shadows and seams; the bounding surface is the useful default when one piece of
/// content should flow continuously across the whole scanned projection.
fn add_all_as_one(editor: &mut Editor, output: &str, suggestions: &[Suggestion], size: (f64, f64)) {
    let points: Vec<Vec2> = suggestions
        .iter()
        .flat_map(|s| &s.points)
        .map(|p| Vec2::new(p.x / size.0, p.y / size.1))
        .collect();
    let _ = add_bounded(editor, output, "scanned-wall", &points, false);
}

/// Adds a surface for a picked outline (a quad when it has four clear corners).
pub fn add_outline(editor: &mut Editor, output: &str, o: &Outline, guard: Guard<'_>) {
    match &o.quad {
        Some(q) => {
            let c = guard.apply(q);
            let quad = Quad {
                corners: [c[0], c[1], c[2], c[3]],
            };
            editor.add_surface_shaped(output, "object", WarpKind::Quad(quad), Vec::new());
        }
        None => {
            let pts = guard.apply(&o.points);
            let _ = add_bounded(editor, output, "object", &pts, true);
        }
    }
}

/// A surface covering the outline's bounding box, with a window cut-out of the outline (in the
/// surface's own 0..1 space, which over an axis-aligned box is the box-relative position).
fn add_bounded(
    editor: &mut Editor,
    output: &str,
    name: &str,
    pts: &[Vec2],
    mask: bool,
) -> Option<String> {
    if pts.len() < 3 {
        return None;
    }
    let (mut lo, mut hi) = (pts[0], pts[0]);
    for p in pts {
        lo = Vec2::new(lo.x.min(p.x), lo.y.min(p.y));
        hi = Vec2::new(hi.x.max(p.x), hi.y.max(p.y));
    }
    let (w, h) = ((hi.x - lo.x).max(1e-6), (hi.y - lo.y).max(1e-6));
    let quad = Quad {
        corners: [lo, Vec2::new(hi.x, lo.y), hi, Vec2::new(lo.x, hi.y)],
    };
    let local: Vec<Vec2> = pts
        .iter()
        .map(|p| Vec2::new((p.x - lo.x) / w, (p.y - lo.y) / h))
        .collect();
    let masks = if mask {
        vec![Mask::window(local)]
    } else {
        Vec::new()
    };
    editor.add_surface_shaped(output, name, WarpKind::Quad(quad), masks)
}

/// Adds a surface for an outline of any shape, given in the output's 0..1 space: a surface
/// over its bounding box that shows only inside the outline. When the projector has a scan,
/// the sides that run along a step back in the room are first pulled in by `guard` projector
/// pixels (0: not at all). One undo step. Returns its id and the sides pulled in.
pub fn add_guarded_outline_surface(
    editor: &mut Editor,
    output: &str,
    name: &str,
    points: &[[f64; 2]],
    guard_px: f64,
) -> Result<(String, Vec<usize>), String> {
    let Some(scan) = editor.scans.get(output).filter(|_| guard_px > 0.0) else {
        return add_outline_surface(editor, output, name, points).map(|id| (id, Vec::new()));
    };
    let (w, h) = (f64::from(scan.corr.proj_w), f64::from(scan.corr.proj_h));
    let px: Vec<Vec2> = points
        .iter()
        .map(|[x, y]| Vec2::new(x * w, y * h))
        .collect();
    let (moved, sides) = guard(&scan, &px, guard_px);
    let back: Vec<[f64; 2]> = moved.iter().map(|p| [p.x / w, p.y / h]).collect();
    add_outline_surface(editor, output, name, &back).map(|id| (id, sides))
}

/// Adds a surface for an outline of any shape, given in the output's 0..1 space: a surface
/// over its bounding box that shows only inside the outline. One undo step. Returns its id.
pub fn add_outline_surface(
    editor: &mut Editor,
    output: &str,
    name: &str,
    points: &[[f64; 2]],
) -> Result<String, String> {
    if editor.project.output(output).is_none() {
        return Err(format!("No projector {output}."));
    }
    if editor.show_mode {
        return Err("Leave show mode to add a surface.".into());
    }
    if points.iter().flatten().any(|v| !v.is_finite()) {
        return Err("An outline's corners are numbers from 0 to 1.".into());
    }
    let pts: Vec<Vec2> = points.iter().map(|[x, y]| Vec2::new(*x, *y)).collect();
    let (lo, hi) = pts.iter().fold(
        (Vec2::new(f64::MAX, f64::MAX), Vec2::new(f64::MIN, f64::MIN)),
        |(lo, hi), p| {
            (
                Vec2::new(lo.x.min(p.x), lo.y.min(p.y)),
                Vec2::new(hi.x.max(p.x), hi.y.max(p.y)),
            )
        },
    );
    if pts.len() < 3 || hi.x - lo.x < 1e-4 || hi.y - lo.y < 1e-4 {
        return Err("An outline needs three corners at least, and some area.".into());
    }
    add_bounded(editor, output, name, &pts, true)
        .ok_or_else(|| "An outline needs three corners at least.".into())
}

/// Cuts an outline out of a surface (a hole where the object is).
fn cut_out(editor: &mut Editor, surface: &str, o: &Outline, size: (f64, f64)) {
    let Some(s) = editor.project.surface(surface).cloned() else {
        return;
    };
    let WarpKind::Quad(q) = &s.warp else {
        editor.status = "Cut-outs from the wall photo need a four-corner surface.".into();
        return;
    };
    let Ok(h) = q.homography() else { return };
    let local: Vec<Vec2> = o
        .points
        .iter()
        .filter_map(|p| h.unmap(Vec2::new(p.x / size.0, p.y / size.1)))
        .collect();
    if local.len() < 3 {
        return;
    }
    let id = surface.to_string();
    editor.edit(move |p| {
        if let Some(s) = p.surface_mut(&id) {
            s.masks.push(Mask::hole(local));
        }
    });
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

    /// A scan of a projector leaning at its wall: its picture is a trapezoid in the camera's
    /// view (160x90), projector 320x180.
    pub(crate) fn leaning_scan(projector: &str) -> ScanData {
        use lumap_core::geom::Homography;
        let (cw, ch, pw, ph) = (160u32, 90u32, 320.0, 180.0);
        let in_camera = [
            Vec2::new(20.0, 15.0),
            Vec2::new(145.0, 6.0),
            Vec2::new(150.0, 85.0),
            Vec2::new(15.0, 70.0),
        ];
        let frame = [
            Vec2::new(0.0, 0.0),
            Vec2::new(pw, 0.0),
            Vec2::new(pw, ph),
            Vec2::new(0.0, ph),
        ];
        let to_projector = Homography::from_points(in_camera, frame).unwrap();
        let proj: Vec<[f32; 2]> = (0..ch)
            .flat_map(|y| (0..cw).map(move |x| Vec2::new(f64::from(x), f64::from(y))))
            .map(|c| match to_projector.map(c) {
                Some(p) if (0.0..pw).contains(&p.x) && (0.0..ph).contains(&p.y) => {
                    [p.x as f32, p.y as f32]
                }
                _ => [f32::NAN, f32::NAN],
            })
            .collect();
        let corr = lumap_vision::correspondence::Correspondence {
            cam_w: cw,
            cam_h: ch,
            proj_w: pw as u32,
            proj_h: ph as u32,
            confidence: vec![255; proj.len()],
            band: Vec::new(),
            proj,
        };
        let grey = lumap_vision::Gray::from_fn(cw, ch, |_, _| 120);
        ScanData::build(
            projector,
            std::env::temp_dir().join("lumap-wall-tests"),
            "cam",
            corr,
            grey.clone(),
            lumap_vision::Gray::new(cw, ch),
            &lumap_vision::Rgba::from_gray(&grey),
            &lumap_vision::graycode::ScanStats::default(),
        )
    }

    #[test]
    fn an_outline_becomes_a_surface_over_its_box_that_shows_only_inside_it() {
        let mut editor = Editor::new(lumap_core::project::demo_project(), None);
        let output = editor.project.outputs[0].id.clone();
        let before = editor.project.surfaces.len();
        let tri = [[0.2, 0.2], [0.6, 0.3], [0.4, 0.7]];
        let id = add_outline_surface(&mut editor, &output, "bowl", &tri).unwrap();
        assert!(id.starts_with("bowl"), "{id}");
        let surface = editor.project.surface(&id).unwrap();
        let WarpKind::Quad(q) = &surface.warp else {
            panic!("an outline's surface is a quad over its box");
        };
        assert_eq!(q.corners[0], Vec2::new(0.2, 0.2));
        assert_eq!(q.corners[2], Vec2::new(0.6, 0.7));
        // The outline in the box's own space, as a window.
        assert_eq!(surface.masks.len(), 1);
        assert!(!surface.masks[0].subtract);
        let m = &surface.masks[0].points;
        assert!(
            (m[1].x - 1.0).abs() < 1e-9 && (m[1].y - 0.2).abs() < 1e-9,
            "{m:?}"
        );
        assert!(
            (m[2].x - 0.5).abs() < 1e-9 && (m[2].y - 1.0).abs() < 1e-9,
            "{m:?}"
        );
        // One undo step, and the bad ones say why.
        editor.undo();
        assert_eq!(editor.project.surfaces.len(), before);
        for (points, why) in [
            (&[[0.1, 0.1], [0.5, 0.5]][..], "three corners"),
            (&[[0.1, 0.1], [0.5, 0.1], [0.9, 0.1]][..], "some area"),
            (&[[0.1, f64::NAN], [0.5, 0.1], [0.9, 0.5]][..], "numbers"),
        ] {
            let said = add_outline_surface(&mut editor, &output, "x", points).unwrap_err();
            assert!(said.contains(why), "{said}");
        }
        let said = add_outline_surface(&mut editor, "nowhere", "x", &tri).unwrap_err();
        assert!(said.contains("No projector"), "{said}");
    }

    #[test]
    fn a_straight_screen_is_one_undoable_surface_and_needs_a_scan() {
        let mut editor = Editor::new(lumap_core::project::demo_project(), None);
        let output = editor.project.outputs[0].id.clone();
        let before = editor.project.surfaces.len();
        let why = add_straight_screen(&mut editor, &output, false).unwrap_err();
        assert!(why.contains("no scan yet"), "{why}");
        editor.scans.put(leaning_scan(&output));
        for clear in [false, true] {
            let id = add_straight_screen(&mut editor, &output, clear).unwrap();
            let surface = editor.project.surface(&id).unwrap();
            assert_eq!(surface.output, output);
            let WarpKind::Quad(q) = &surface.warp else {
                panic!("a straight screen is a corner-pinned quad");
            };
            // Inside the projector's picture, and no rectangle there: that is the keystone.
            assert!(q
                .corners
                .iter()
                .all(|c| (0.0..=1.0).contains(&c.x) && (0.0..=1.0).contains(&c.y)));
            let (top, bottom) = (
                q.corners[1].x - q.corners[0].x,
                q.corners[2].x - q.corners[3].x,
            );
            assert!((top - bottom).abs() > 0.01, "{:?}", q.corners);
        }
        assert_eq!(editor.project.surfaces.len(), before + 2);
        editor.undo();
        assert_eq!(editor.project.surfaces.len(), before + 1);
    }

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

    #[test]
    fn only_the_sides_on_a_step_back_in_the_room_are_pulled_in() {
        let mut scan = leaning_scan("p");
        // The room steps back right of camera column 100.
        let (cols, rows) = (160usize.div_ceil(6), 90usize.div_ceil(6));
        scan.steps = lumap_vision::depth::Steps {
            spacing: 6,
            size: (cols, rows),
            jump: (0..rows)
                .flat_map(|_| (0..cols).map(|x| Some(if x * 6 > 100 { 20.0 } else { 0.0 })))
                .collect(),
        };
        let rect = [
            Vec2::new(100.0, 40.0),
            Vec2::new(224.0, 40.0),
            Vec2::new(224.0, 140.0),
            Vec2::new(100.0, 140.0),
        ];
        let (moved, sides) = guard(&scan, &rect, GUARD);
        assert_eq!(sides, [1], "{moved:?}");
        assert!((moved[1].x - 220.0).abs() < 1e-6 && (moved[2].x - 220.0).abs() < 1e-6);
        assert_eq!(moved[0], rect[0]);
        // Asked for nothing, nothing moves.
        assert_eq!(guard(&scan, &rect, 0.0), (rect.to_vec(), Vec::new()));
        // Through the lab: the outline comes back narrower on its right, and says which side.
        let mut editor = Editor::new(lumap_core::project::demo_project(), None);
        let output = editor.project.outputs[0].id.clone();
        scan.projector.clone_from(&output);
        editor.scans.put(scan);
        let n = |p: Vec2| [p.x / 320.0, p.y / 180.0];
        let points: Vec<[f64; 2]> = rect.iter().map(|p| n(*p)).collect();
        let (id, sides) =
            add_guarded_outline_surface(&mut editor, &output, "box", &points, GUARD).unwrap();
        assert_eq!(sides, [1]);
        let WarpKind::Quad(q) = &editor.project.surface(&id).unwrap().warp else {
            panic!("an outline's surface is a quad over its box");
        };
        assert!((q.corners[1].x - 220.0 / 320.0).abs() < 1e-6, "{q:?}");
        let (_, none) =
            add_guarded_outline_surface(&mut editor, &output, "box", &points, 0.0).unwrap();
        assert!(none.is_empty());
    }
}
