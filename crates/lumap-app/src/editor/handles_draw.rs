//! Pure painting, surface-to-surface snapping, and guide helpers for canvas handles.

use super::handles::{snap_to_wall, Handle, Mapping};
use eframe::egui::{self, vec2, Color32, Pos2, Rect, Stroke};
use lumap_core::geom::Vec2;
use lumap_core::mask::Mask;
use lumap_core::warp::WarpKind;

/// Visual guide emitted while snapping a handle or surface edge to a target.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SnapGuide {
    /// Vertical normalised X guide line.
    Vertical(f64),
    /// Horizontal normalised Y guide line.
    Horizontal(f64),
    /// Exact 2D snap point (e.g. scan edge/corner).
    Point(Vec2),
}

/// Colour used to outline and identify an output, by its index in the project.
pub fn output_color(index: usize) -> Color32 {
    let palette = crate::theme::TOKENS.surface_accents;
    palette[index % palette.len()]
}

/// Snaps `p` to the nearest output edge, centre line, or grid line when one is within `radius`
/// screen pixels; otherwise returns `p` unchanged.
#[cfg(test)]
pub fn snap(map: &Mapping, p: Vec2, grid: u32, radius: f32) -> Vec2 {
    snap_with_guides(map, p, grid, radius, &[], None).0
}

/// The lines across and down that things catch on: the picture's edges and centre, the grid, and
/// the points of other surfaces.
pub fn snap_lines(grid: u32, other_pts: &[Vec2]) -> (Vec<f64>, Vec<f64>) {
    let mut xs = vec![0.0, 0.5, 1.0];
    xs.extend((1..grid).map(|i| f64::from(i) / f64::from(grid)));
    let mut ys = xs.clone();
    xs.extend(other_pts.iter().map(|p| p.x));
    ys.extend(other_pts.iter().map(|p| p.y));
    (xs, ys)
}

/// Snaps `p` to output edges/centres, grid divisions, other surface points (`other_pts`), and
/// optional scan edge/corner targets (`wall`), returning both the snapped position and guides.
pub fn snap_with_guides(
    map: &Mapping,
    p: Vec2,
    grid: u32,
    radius: f32,
    other_pts: &[Vec2],
    wall: Option<&super::scan::ScanData>,
) -> (Vec2, Vec<SnapGuide>) {
    if radius <= 0.0 {
        return (p, Vec::new());
    }
    if let Some(scan) = wall {
        if let Some(q) = snap_to_wall(map, scan, p) {
            return (q, vec![SnapGuide::Point(q)]);
        }
    }
    let (xs, ys) = snap_lines(grid, other_pts);
    let snap_axis = |v: f64, candidates: &[f64], size: f32| -> Option<f64> {
        candidates
            .iter()
            .copied()
            .map(|c| (c, ((c - v) as f32 * size).abs()))
            .filter(|(_, d)| *d <= radius)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(c, _)| c)
    };
    let mut guides = Vec::new();
    let nx = if let Some(x) = snap_axis(p.x, &xs, map.rect.width()) {
        guides.push(SnapGuide::Vertical(x));
        x
    } else {
        p.x
    };
    let ny = if let Some(y) = snap_axis(p.y, &ys, map.rect.height()) {
        guides.push(SnapGuide::Horizontal(y));
        y
    } else {
        p.y
    };
    (Vec2::new(nx, ny), guides)
}

/// Paints active snap guide lines/markers onto the canvas.
pub fn draw_snap_guides(painter: &egui::Painter, map: &Mapping, guides: &[SnapGuide]) {
    let stroke = Stroke::new(1.0, crate::theme::SIGNAL);
    let outline = Stroke::new(3.0, Color32::from_black_alpha(190));
    for g in guides {
        match *g {
            SnapGuide::Vertical(x) => {
                let line = [
                    map.to_screen(Vec2::new(x, 0.0)),
                    map.to_screen(Vec2::new(x, 1.0)),
                ];
                painter.line_segment(line, outline);
                painter.line_segment(line, stroke);
            }
            SnapGuide::Horizontal(y) => {
                let line = [
                    map.to_screen(Vec2::new(0.0, y)),
                    map.to_screen(Vec2::new(1.0, y)),
                ];
                painter.line_segment(line, outline);
                painter.line_segment(line, stroke);
            }
            SnapGuide::Point(pt) => {
                let s = map.to_screen(pt);
                painter.circle_stroke(s, 6.0, outline);
                painter.circle_stroke(s, 6.0, stroke);
            }
        }
    }
}

/// Draws the grid divisions on `map.rect`.
pub fn draw_grid(painter: &egui::Painter, map: &Mapping, grid: u32) {
    let faint = Stroke::new(1.0, Color32::from_white_alpha(28));
    let mid = Stroke::new(1.0, Color32::from_white_alpha(70));
    for i in 1..grid {
        let t = f64::from(i) / f64::from(grid);
        let stroke = if 2 * i == grid { mid } else { faint };
        painter.line_segment(
            [
                map.to_screen(Vec2::new(t, 0.0)),
                map.to_screen(Vec2::new(t, 1.0)),
            ],
            stroke,
        );
        painter.line_segment(
            [
                map.to_screen(Vec2::new(0.0, t)),
                map.to_screen(Vec2::new(1.0, t)),
            ],
            stroke,
        );
    }
    if grid % 2 == 1 {
        painter.line_segment(
            [
                map.to_screen(Vec2::new(0.5, 0.0)),
                map.to_screen(Vec2::new(0.5, 1.0)),
            ],
            mid,
        );
        painter.line_segment(
            [
                map.to_screen(Vec2::new(0.0, 0.5)),
                map.to_screen(Vec2::new(1.0, 0.5)),
            ],
            mid,
        );
    }
}

/// Draws a warp's outline (and control net for meshes) plus its masks and feather ring.
pub fn draw_wireframe(
    painter: &egui::Painter,
    map: &Mapping,
    warp: &WarpKind,
    masks: &[Mask],
    selected_mask: Option<usize>,
    color: Color32,
) {
    let selected = color == crate::theme::SIGNAL;
    let outlined = selected || color == crate::theme::MUTED;
    let stroke = Stroke::new(if selected { 1.7 } else { 1.0 }, color);
    let outline = Stroke::new(4.0, Color32::from_black_alpha(190));
    match warp {
        WarpKind::Quad(q) => {
            for i in 0..4 {
                let edge = [
                    map.to_screen(q.corners[i]),
                    map.to_screen(q.corners[(i + 1) % 4]),
                ];
                if outlined {
                    painter.line_segment(edge, outline);
                }
                painter.line_segment(edge, stroke);
            }
        }
        WarpKind::Bezier(b) => {
            let faint = Stroke::new(1.0, color.gamma_multiply(0.45));
            let (w, h) = (b.width(), b.height());
            for j in 0..h {
                for i in 0..w {
                    if !(i % 3 == 0 && j % 3 == 0) {
                        continue;
                    }
                    let anchor = b.point(i, j).unwrap_or_default();
                    for (di, dj) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)] {
                        let ni = i as i32 + di;
                        let nj = j as i32 + dj;
                        if ni >= 0 && nj >= 0 {
                            if let Some(tan) = b.point(ni as u32, nj as u32) {
                                painter.line_segment(
                                    [map.to_screen(anchor), map.to_screen(tan)],
                                    faint,
                                );
                            }
                        }
                    }
                }
            }
            let n = 24;
            let edge = |f: &dyn Fn(f64) -> Vec2| {
                let pts: Vec<Pos2> = (0..=n)
                    .map(|k| map.to_screen(f(f64::from(k) / f64::from(n))))
                    .collect();
                if outlined {
                    painter.add(egui::Shape::line(pts.clone(), outline));
                }
                painter.add(egui::Shape::line(pts, stroke));
            };
            edge(&|t| b.evaluate(t, 0.0));
            edge(&|t| b.evaluate(t, 1.0));
            edge(&|t| b.evaluate(0.0, t));
            edge(&|t| b.evaluate(1.0, t));
        }
    }
    draw_masks(painter, map, warp, masks, selected_mask);
}

fn draw_masks(
    painter: &egui::Painter,
    map: &Mapping,
    warp: &WarpKind,
    masks: &[Mask],
    selected_mask: Option<usize>,
) {
    for (i, m) in masks.iter().enumerate() {
        let c = if selected_mask == Some(i) {
            crate::theme::WARNING
        } else {
            crate::theme::WARNING.linear_multiply(0.45)
        };
        let n = m.points.len();
        if n == 0 {
            continue;
        }
        for k in 0..n {
            painter.line_segment(
                [
                    map.to_screen(warp.uv_to_output(m.points[k])),
                    map.to_screen(warp.uv_to_output(m.points[(k + 1) % n])),
                ],
                Stroke::new(1.2, c),
            );
        }
        if m.feather > 0.002 {
            let centroid = m
                .points
                .iter()
                .fold(Vec2::ZERO, |acc, p| acc + *p)
                .scale(1.0 / n as f64);
            let ring_col = c.gamma_multiply(0.65);
            let ring_pts: Vec<Pos2> = (0..=n)
                .map(|k| {
                    let pt = m.points[k % n];
                    let dir = pt - centroid;
                    let len = dir.length().max(1e-6);
                    let expanded = pt + dir.scale((m.feather * 0.5) / len);
                    let clamped = Vec2::new(expanded.x.clamp(0.0, 1.0), expanded.y.clamp(0.0, 1.0));
                    map.to_screen(warp.uv_to_output(clamped))
                })
                .collect();
            painter.add(egui::Shape::dashed_line(
                &ring_pts,
                Stroke::new(1.0, ring_col),
                4.0,
                4.0,
            ));
        }
    }
}

/// Whether a Bezier tangent or interior point at `(col, row)` should be drawn as a full
/// diamond handle for `active`. Only the selected point and its owning anchor's direct
/// tangent arms show full handles; all others render as small dots so dense meshes stay
/// readable.
fn tangent_shown_for_active(col: u32, row: u32, w: u32, active: Option<Handle>) -> bool {
    let Some(Handle::Warp(aidx)) = active else {
        return false;
    };
    let acol = aidx as u32 % w;
    let arow = aidx as u32 / w;
    if acol == col && arow == row {
        return true;
    }
    if !(acol.is_multiple_of(3) || arow.is_multiple_of(3)) {
        return false;
    }
    let anchor_col = ((acol + 1) / 3) * 3;
    let anchor_row = ((arow + 1) / 3) * 3;
    let dx = col.abs_diff(anchor_col);
    let dy = row.abs_diff(anchor_row);
    (dx == 1 && dy == 0) || (dx == 0 && dy == 1)
}

/// Draws interactive warp/mask handles, distinguishing Bezier anchors (square) from active
/// tangents (diamond), drawing inactive tangents as small dots, and numbering Quad corners `1-4`.
pub fn draw_handles(
    painter: &egui::Painter,
    map: &Mapping,
    warp: &WarpKind,
    list: &[(Handle, Vec2)],
    active: Option<Handle>,
) {
    let bez_width = match warp {
        WarpKind::Bezier(b) => Some(b.width()),
        WarpKind::Quad(_) => None,
    };
    for (idx, (h, p)) in list.iter().enumerate() {
        let pos = map.to_screen(*p);
        let is_active = active == Some(*h);
        let fill = if is_active {
            crate::theme::SIGNAL
        } else {
            Color32::WHITE
        };
        let outline = Stroke::new(1.2, Color32::from_black_alpha(180));
        if let (Handle::Warp(warp_idx), Some(w)) = (*h, bez_width) {
            let col = warp_idx as u32 % w;
            let row = warp_idx as u32 / w;
            let is_anchor = col.is_multiple_of(3) && row.is_multiple_of(3);
            if is_anchor {
                let r = Rect::from_center_size(pos, vec2(9.0, 9.0));
                painter.rect_filled(r, 1.0, fill);
                painter.rect_stroke(r, 1.0, outline, egui::StrokeKind::Outside);
            } else if tangent_shown_for_active(col, row, w, active) {
                let rad = if is_active { 5.5 } else { 4.2 };
                let diamond = vec![
                    pos + vec2(0.0, -rad),
                    pos + vec2(rad, 0.0),
                    pos + vec2(0.0, rad),
                    pos + vec2(-rad, 0.0),
                ];
                painter.add(egui::Shape::convex_polygon(diamond, fill, outline));
            } else {
                painter.circle_filled(pos, 2.0, Color32::from_white_alpha(120));
            }
        } else {
            painter.circle_filled(pos, if is_active { 6.0 } else { 4.5 }, fill);
            painter.circle_stroke(pos, 7.0, Stroke::new(1.0, Color32::from_black_alpha(160)));
            if matches!(warp, WarpKind::Quad(_)) && matches!(h, Handle::Warp(_)) && idx < 4 {
                painter.text(
                    pos + vec2(8.0, -8.0),
                    egui::Align2::LEFT_BOTTOM,
                    format!("{}", idx + 1),
                    egui::FontId::proportional(10.5),
                    if is_active {
                        crate::theme::SIGNAL
                    } else {
                        Color32::from_white_alpha(200)
                    },
                );
            }
        }
    }
}

/// Paints the active marquee box selection rectangle.
pub fn draw_marquee(painter: &egui::Painter, start: Pos2, end: Pos2) {
    let rect = Rect::from_two_pos(start, end);
    painter.rect_filled(rect, 0.0, crate::theme::SIGNAL.linear_multiply(0.14));
    painter.rect_stroke(
        rect,
        0.0,
        Stroke::new(1.2, crate::theme::SIGNAL),
        egui::StrokeKind::Inside,
    );
}

/// Draws the identify flash: output id, size and colour, big enough to read from the floor.
pub fn draw_identify(
    painter: &egui::Painter,
    rect: Rect,
    id: &str,
    width: u32,
    height: u32,
    index: usize,
) {
    let color = output_color(index);
    painter.rect_filled(rect, 0.0, color.gamma_multiply(0.35));
    painter.rect_stroke(
        rect.shrink(6.0),
        0.0,
        Stroke::new(12.0, color),
        egui::StrokeKind::Inside,
    );
    let size = identify_text_size(rect, id);
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        id,
        egui::FontId::proportional(size),
        Color32::WHITE,
    );
    painter.text(
        rect.center() + vec2(0.0, size * 0.8),
        egui::Align2::CENTER_CENTER,
        format!("{width} x {height}"),
        egui::FontId::proportional(size * 0.4),
        Color32::WHITE,
    );
}

/// The size of the identify name: a sixth of the window's height, made smaller so a long name
/// still fits inside the coloured frame (a proportional letter is about 0.6 of an em wide).
#[allow(clippy::cast_precision_loss)]
fn identify_text_size(rect: Rect, id: &str) -> f32 {
    let letters = id.chars().count().max(1) as f32;
    let by_width = (rect.width() - 48.0).max(0.0) / (letters * 0.6);
    (rect.height() * 0.18).min(by_width).clamp(12.0, 240.0)
}

/// Paints wireframes for all visible surfaces on the canvas/output view.
pub fn paint_surface_wireframes(
    painter: &egui::Painter,
    map: &Mapping,
    surfaces: &[(String, WarpKind, Vec<Mask>, bool)],
    selected: Option<&(String, Option<usize>)>,
    extra: &[String],
) {
    for (id, warp, masks, locked) in surfaces {
        let is_selected = selected.is_some_and(|(s, _)| s == id);
        let is_extra = extra.contains(id);
        let color = if is_selected {
            crate::theme::SIGNAL
        } else if is_extra {
            crate::theme::SIGNAL.gamma_multiply(0.6)
        } else if *locked {
            crate::theme::MUTED
        } else {
            crate::theme::SIGNAL.linear_multiply(0.25)
        };
        draw_wireframe(
            painter,
            map,
            warp,
            masks,
            is_selected.then(|| selected.and_then(|s| s.1)).flatten(),
            color,
        );
    }
}

#[cfg(test)]
mod identify_tests {
    use super::*;

    #[test]
    fn identify_name_shrinks_to_fit_a_narrow_window() {
        let wide = Rect::from_min_size(egui::pos2(0.0, 0.0), vec2(1920.0, 1080.0));
        let short = identify_text_size(wide, "left");
        assert!((short - 194.4).abs() < 0.5, "{short}");
        let long = identify_text_size(wide, "projector-left-balcony-wall-2");
        // 29 letters at 0.6 em each must fit in 1920 - 48 pixels.
        assert!(long * 0.6 * 29.0 <= 1872.5, "{long}");
        let tiny = Rect::from_min_size(egui::pos2(0.0, 0.0), vec2(60.0, 40.0));
        assert!((identify_text_size(tiny, "a-very-long-name") - 12.0).abs() < 1e-3);
    }

    #[test]
    fn only_selected_point_and_its_anchors_tangent_arms_show_full_handles() {
        // 4 x 4 Bezier mesh has 13 x 13 = 169 control points.
        let w = 13u32;
        let count_shown = |active: Option<Handle>| {
            (0..w * w)
                .filter(|&idx| {
                    let (col, row) = (idx % w, idx / w);
                    let is_anchor = col.is_multiple_of(3) && row.is_multiple_of(3);
                    !is_anchor && tangent_shown_for_active(col, row, w, active)
                })
                .count()
        };
        assert_eq!(count_shown(None), 0);
        // Interior anchor (3, 3) shows its 4 adjacent tangent arms only.
        assert_eq!(count_shown(Some(Handle::Warp((3 * w + 3) as usize))), 4);
        // Tangent arm (4, 3) belongs to anchor (3, 3) and shows that anchor's 4 arms.
        assert_eq!(count_shown(Some(Handle::Warp((3 * w + 4) as usize))), 4);
        // Corner anchor (0, 0) shows only its 2 tangent arms.
        assert_eq!(count_shown(Some(Handle::Warp(0))), 2);
        // Interior twist point (1, 1) shows only itself.
        assert_eq!(count_shown(Some(Handle::Warp((w + 1) as usize))), 1);
    }
}
