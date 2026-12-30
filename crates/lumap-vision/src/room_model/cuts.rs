//! Parent-minus-child cutouts, dark/glossy obstacle detection, and projector-grid overlap
//! checks for [`RoomModel`] faces (`a-wall-minus-what-hangs-on-it`).
//!
//! Every cutout polygon is expressed in the parent quad's local `0..1` space so it maps
//! straight onto `Mask::hole(...)` with zero divergence between the GPU shader and the
//! software renderer oracle.

use super::model::{RoomFace, RoomModel};
use crate::features::polygon_area;
use crate::Gray;
use lumap_core::geom::Vec2;
use lumap_core::mask::Mask;
use lumap_core::warp::Quad;
use std::collections::HashMap;

/// Default share of a child polygon's vertices that must lie inside a parent quad for
/// containment-based cutout planning.
pub const CONTAINMENT_SHARE: f64 = 0.90;

/// Minimum confidence (`RoomFace::sure`) required before a child face may cut a hole in its
/// parent. Faces marked as guesses never punch holes.
pub const MIN_CUT_CONFIDENCE: f64 = 0.50;

/// One planned cutout hole inside a parent surface.
#[derive(Debug, Clone, PartialEq)]
pub struct PlannedCut {
    /// Id of the parent face receiving the hole.
    pub parent_id: String,
    /// Id of the child (or overlapping) face defining the hole.
    pub child_id: String,
    /// Hole polygon in the parent quad's local `0..1` coordinates.
    pub local_hole: Vec<Vec2>,
    /// True for objects standing in front (stay dark when hidden); false for flat panels on
    /// the same plane (wall fills back in when hidden).
    pub stay_dark_by_default: bool,
}

/// A sharp dark or unread interior region detected inside a lit face (for example a black TV
/// screen or an open dark window).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DarkObstacle {
    /// Pixel bounding box `[x0, y0, x1, y1]` (exclusive `x1, y1`).
    pub bounds_px: [u32; 4],
    /// Clockwise rectangle corners in pixels.
    pub corners_px: [Vec2; 4],
    /// Fraction of the bounding box occupied by dark pixels.
    pub dark_fraction: f64,
    /// Mean grayscale brightness (`0..=255`) inside the obstacle.
    pub mean_brightness: f64,
}

/// Summary of pixels lit twice by faces that are not in a parent/child relationship.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OverlapReport {
    /// Total pixels covered by two or more unrelated faces.
    pub double_lit_pixels: usize,
    /// `(keep_id, trim_id, shared_pixels)` for each overlapping unrelated pair, where
    /// `trim_id` is the less sure (or later) face to cut.
    pub pairs: Vec<(String, String, usize)>,
}

/// Returns true when a face kind represents a flat panel on the parent's plane rather than an
/// object standing in front of it.
#[must_use]
pub fn is_flat_panel_kind(kind: &str) -> bool {
    matches!(kind, "panel" | "inset" | "door")
}

/// Projects `child_loop` (in the same coordinate space as `parent_corners`) into the parent
/// quad's local `0..1` space via the parent's inverse homography.
#[must_use]
pub fn project_child_into_parent(
    parent_corners: [Vec2; 4],
    child_loop: &[Vec2],
) -> Option<Vec<Vec2>> {
    if child_loop.len() < 3 {
        return None;
    }
    let h = Quad {
        corners: parent_corners,
    }
    .homography()
    .ok()?;
    let local: Vec<Vec2> = child_loop
        .iter()
        .map(|&p| h.unmap(p).filter(|q| q.is_finite()))
        .collect::<Option<Vec<_>>>()?;
    if local.len() < 3 || polygon_area(&local) < 1e-6 {
        return None;
    }
    Some(local)
}

/// Returns true when `child` sits predominantly inside `parent` (`>= CONTAINMENT_SHARE` of
/// sampled vertices inside `parent`'s polygon).
#[must_use]
pub fn is_contained_in(parent: &[Vec2], child: &[Vec2]) -> bool {
    if parent.len() < 3 || child.len() < 3 {
        return false;
    }
    let parent_area = polygon_area(parent);
    let child_area = polygon_area(child);
    if child_area <= 1e-9 || child_area >= parent_area * 0.999 {
        return false;
    }
    let mask = Mask::window(parent.to_vec());
    let mut hits = 0usize;
    let mut total = 0usize;
    for &p in child {
        total += 1;
        if mask.contains(p) {
            hits += 1;
        }
    }
    let center = child
        .iter()
        .copied()
        .fold(Vec2::ZERO, |acc, p| acc + p)
        .scale(1.0 / child.len() as f64);
    total += 1;
    if mask.contains(center) {
        hits += 1;
    }
    (hits as f64) / (total as f64) >= CONTAINMENT_SHARE
}

/// Plans parent-minus-child cutouts for every confident non-guess child face in `model`.
#[must_use]
pub fn plan_parent_child_cuts(model: &RoomModel) -> Vec<PlannedCut> {
    let by_id: HashMap<&str, &RoomFace> = model.face.iter().map(|f| (f.id.as_str(), f)).collect();
    let mut cuts = Vec::new();
    for child in &model.face {
        let Some(parent_id) = child.parent.as_deref() else {
            continue;
        };
        if child.sure < MIN_CUT_CONFIDENCE || child.name_from == "guess" {
            continue;
        }
        let Some(parent) = by_id.get(parent_id).copied() else {
            continue;
        };
        let (Some(parent_poly), Some(child_poly)) =
            (model.face_polygon(parent), model.face_polygon(child))
        else {
            continue;
        };
        let Some(parent_quad) = quad_of(&parent_poly) else {
            continue;
        };
        let Some(local_hole) = project_child_into_parent(parent_quad, &child_poly) else {
            continue;
        };
        cuts.push(PlannedCut {
            parent_id: parent.id.clone(),
            child_id: child.id.clone(),
            local_hole,
            stay_dark_by_default: !is_flat_panel_kind(&child.kind),
        });
    }
    cuts
}

/// Detects large sharp dark interior rectangles or blobs inside `face_poly` (for example a
/// black TV screen or dark window opening) from a grayscale projector-space image `white`.
#[must_use]
pub fn detect_dark_obstacles(
    white: &Gray,
    face_poly: &[Vec2],
    min_area_px: usize,
    dark_level: u8,
) -> Vec<DarkObstacle> {
    if white.width == 0
        || white.height == 0
        || face_poly.len() < 3
        || min_area_px == 0
        || !face_poly.iter().all(|p| p.is_finite())
    {
        return Vec::new();
    }
    let mask = Mask::window(face_poly.to_vec());
    let (mut min_x, mut min_y) = (f64::MAX, f64::MAX);
    let (mut max_x, mut max_y) = (f64::MIN, f64::MIN);
    for &p in face_poly {
        min_x = min_x.min(p.x);
        min_y = min_y.min(p.y);
        max_x = max_x.max(p.x);
        max_y = max_y.max(p.y);
    }
    // Inset slightly so dark face borders are not mistaken for interior obstacles.
    let x0 = (min_x.floor() as i64 + 2).max(0) as u32;
    let y0 = (min_y.floor() as i64 + 2).max(0) as u32;
    let x1 = (max_x.ceil() as i64 - 2).clamp(0, i64::from(white.width)) as u32;
    let y1 = (max_y.ceil() as i64 - 2).clamp(0, i64::from(white.height)) as u32;
    if x1 <= x0 || y1 <= y0 {
        return Vec::new();
    }
    let bw = (x1 - x0) as usize;
    let bh = (y1 - y0) as usize;
    let mut dark = vec![false; bw * bh];
    for ry in 0..bh {
        let py = y0 + ry as u32;
        for rx in 0..bw {
            let px = x0 + rx as u32;
            let pt = Vec2::new(f64::from(px) + 0.5, f64::from(py) + 0.5);
            if mask.contains(pt) && white.get(px, py) <= dark_level {
                dark[ry * bw + rx] = true;
            }
        }
    }
    clean_dark_mask(&mut dark, bw, bh, min_area_px);
    let grid = DarkGrid {
        x0,
        y0,
        bw,
        bh,
        dark,
    };
    let mut seen = vec![false; bw * bh];
    let mut stack = Vec::new();
    let mut out = Vec::new();
    for sy in 0..bh {
        for sx in 0..bw {
            let start = sy * bw + sx;
            if !grid.dark[start] || seen[start] {
                continue;
            }
            if let Some(obstacle) =
                grid.flood_obstacle(white, &mut seen, &mut stack, (sx, sy), min_area_px)
            {
                out.push(obstacle);
            }
        }
    }
    out
}

/// Removes tiny isolated dark specks and fills small enclosed reflection holes inside dark
/// obstacles (matching `room_fields::clean_unreached_mask`) so a TV with a screen glare or
/// scattered decode noise yields one clean solid cutout mask.
fn clean_dark_mask(dark: &mut [bool], bw: usize, bh: usize, min_area_px: usize) {
    let total = bw * bh;
    if total == 0 {
        return;
    }
    let min_speck = if total <= 1600 {
        ((total as f64 * 0.002) as usize).max(4)
    } else {
        (total as f64 * 0.002).max(16.0) as usize
    }
    .min(min_area_px);
    let max_hole = ((total as f64 * 0.015) as usize).max(16);
    let mut seen = vec![false; total];
    let mut stack = Vec::new();
    let mut comp = Vec::new();
    // 1. Drop tiny isolated dark specks.
    for start in 0..total {
        if !dark[start] || seen[start] {
            continue;
        }
        collect_bool_comp(dark, bw, bh, start, true, &mut seen, &mut stack, &mut comp);
        if comp.len() < min_speck {
            for &idx in &comp {
                dark[idx] = false;
            }
        }
    }
    // 2. Fill small enclosed bright holes (e.g. glossy reflections inside a black TV screen).
    seen.fill(false);
    for start in 0..total {
        if dark[start] || seen[start] {
            continue;
        }
        let touches_border =
            collect_bool_comp(dark, bw, bh, start, false, &mut seen, &mut stack, &mut comp);
        if !touches_border && comp.len() < max_hole {
            for &idx in &comp {
                dark[idx] = true;
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn collect_bool_comp(
    mask: &[bool],
    bw: usize,
    bh: usize,
    start: usize,
    target: bool,
    seen: &mut [bool],
    stack: &mut Vec<usize>,
    comp: &mut Vec<usize>,
) -> bool {
    stack.clear();
    comp.clear();
    seen[start] = true;
    stack.push(start);
    let mut touches_border = false;
    while let Some(idx) = stack.pop() {
        comp.push(idx);
        let x = idx % bw;
        let y = idx / bw;
        if x == 0 || y == 0 || x + 1 == bw || y + 1 == bh {
            touches_border = true;
        }
        if x > 0 && !seen[idx - 1] && mask[idx - 1] == target {
            seen[idx - 1] = true;
            stack.push(idx - 1);
        }
        if x + 1 < bw && !seen[idx + 1] && mask[idx + 1] == target {
            seen[idx + 1] = true;
            stack.push(idx + 1);
        }
        if y > 0 && !seen[idx - bw] && mask[idx - bw] == target {
            seen[idx - bw] = true;
            stack.push(idx - bw);
        }
        if y + 1 < bh && !seen[idx + bw] && mask[idx + bw] == target {
            seen[idx + bw] = true;
            stack.push(idx + bw);
        }
    }
    touches_border
}

struct DarkGrid {
    x0: u32,
    y0: u32,
    bw: usize,
    bh: usize,
    dark: Vec<bool>,
}

impl DarkGrid {
    fn flood_obstacle(
        &self,
        white: &Gray,
        seen: &mut [bool],
        stack: &mut Vec<(usize, usize)>,
        start: (usize, usize),
        min_area_px: usize,
    ) -> Option<DarkObstacle> {
        let (sx, sy) = start;
        seen[sy * self.bw + sx] = true;
        stack.push((sx, sy));
        let (mut area, mut sum_lum) = (0usize, 0u64);
        let (mut bx0, mut by0, mut bx1, mut by1) = (sx, sy, sx, sy);
        while let Some((cx, cy)) = stack.pop() {
            area += 1;
            sum_lum += u64::from(white.get(self.x0 + cx as u32, self.y0 + cy as u32));
            bx0 = bx0.min(cx);
            by0 = by0.min(cy);
            bx1 = bx1.max(cx);
            by1 = by1.max(cy);
            for (nx, ny) in [
                (cx.wrapping_sub(1), cy),
                (cx + 1, cy),
                (cx, cy.wrapping_sub(1)),
                (cx, cy + 1),
            ] {
                if nx < self.bw && ny < self.bh {
                    let ni = ny * self.bw + nx;
                    if self.dark[ni] && !seen[ni] {
                        seen[ni] = true;
                        stack.push((nx, ny));
                    }
                }
            }
        }
        let box_area = (bx1 - bx0 + 1) * (by1 - by0 + 1);
        let fill = (area as f64) / (box_area.max(1) as f64);
        if area < min_area_px || fill < 0.65 {
            return None;
        }
        let px0 = self.x0 + bx0 as u32;
        let py0 = self.y0 + by0 as u32;
        let px1 = self.x0 + bx1 as u32 + 1;
        let py1 = self.y0 + by1 as u32 + 1;
        Some(DarkObstacle {
            bounds_px: [px0, py0, px1, py1],
            corners_px: [
                Vec2::new(f64::from(px0), f64::from(py0)),
                Vec2::new(f64::from(px1), f64::from(py0)),
                Vec2::new(f64::from(px1), f64::from(py1)),
                Vec2::new(f64::from(px0), f64::from(py1)),
            ],
            dark_fraction: fill,
            mean_brightness: sum_lum as f64 / area as f64,
        })
    }
}

/// Counts pixels covered by two or more faces that are not in a parent/child relationship.
///
/// Each entry is `(id, polygon_px, parent_id, sure)`.
#[must_use]
pub fn find_accidental_overlaps(
    faces: &[(String, Vec<Vec2>, Option<String>, f64)],
    proj_w: u32,
    proj_h: u32,
) -> OverlapReport {
    if proj_w == 0 || proj_h == 0 || faces.len() < 2 {
        return OverlapReport::default();
    }
    let scale = if u64::from(proj_w) * u64::from(proj_h) > 640 * 360 {
        let s = ((u64::from(proj_w) * u64::from(proj_h)) as f64 / (640.0 * 360.0)).sqrt();
        s.max(1.0)
    } else {
        1.0
    };
    let gw = ((f64::from(proj_w) / scale).ceil() as usize).max(1);
    let gh = ((f64::from(proj_h) / scale).ceil() as usize).max(1);
    let parents: HashMap<&str, Option<&str>> = faces
        .iter()
        .map(|(id, _, parent, _)| (id.as_str(), parent.as_deref()))
        .collect();
    let masks: Vec<Mask> = faces
        .iter()
        .map(|(_, poly, _, _)| Mask::window(poly.clone()))
        .collect();
    let mut pair_counts: HashMap<(usize, usize), usize> = HashMap::new();
    let mut double_lit_pixels = 0usize;
    let mut owners: Vec<usize> = Vec::with_capacity(4);
    for gy in 0..gh {
        let py = (gy as f64 + 0.5) * scale;
        for gx in 0..gw {
            let px = (gx as f64 + 0.5) * scale;
            let pt = Vec2::new(px, py);
            owners.clear();
            for (idx, m) in masks.iter().enumerate() {
                if m.contains(pt) {
                    owners.push(idx);
                }
            }
            if owners.len() < 2 {
                continue;
            }
            let mut accidental = false;
            for i in 0..owners.len() {
                for j in (i + 1)..owners.len() {
                    let (a, b) = (owners[i], owners[j]);
                    if !is_ancestor_pair(&parents, &faces[a].0, &faces[b].0) {
                        accidental = true;
                        *pair_counts.entry((a, b)).or_default() += 1;
                    }
                }
            }
            if accidental {
                double_lit_pixels += 1;
            }
        }
    }
    let mut pairs: Vec<(String, String, usize)> = pair_counts
        .into_iter()
        .map(|((a, b), count)| {
            let (keep, trim) = if faces[a].3 >= faces[b].3 {
                (&faces[a].0, &faces[b].0)
            } else {
                (&faces[b].0, &faces[a].0)
            };
            (keep.clone(), trim.clone(), count)
        })
        .collect();
    pairs.sort_by(|x, y| y.2.cmp(&x.2).then_with(|| x.0.cmp(&y.0)));
    OverlapReport {
        double_lit_pixels,
        pairs,
    }
}

/// Plans cutout holes that trim accidental overlaps so non-parent/child faces do not light the
/// same pixels twice.
#[must_use]
pub fn trim_overlaps(
    faces: &[(String, Vec<Vec2>, Option<String>, f64)],
    proj_w: u32,
    proj_h: u32,
) -> Vec<PlannedCut> {
    let report = find_accidental_overlaps(faces, proj_w, proj_h);
    let by_id: HashMap<&str, &Vec<Vec2>> = faces
        .iter()
        .map(|(id, poly, _, _)| (id.as_str(), poly))
        .collect();
    let mut cuts = Vec::new();
    for (keep_id, trim_id, _) in report.pairs {
        let (Some(keep_poly), Some(trim_poly)) =
            (by_id.get(keep_id.as_str()), by_id.get(trim_id.as_str()))
        else {
            continue;
        };
        let Some(trim_quad) = quad_of(trim_poly) else {
            continue;
        };
        let Some(local_hole) = project_child_into_parent(trim_quad, keep_poly) else {
            continue;
        };
        cuts.push(PlannedCut {
            parent_id: trim_id,
            child_id: keep_id,
            local_hole,
            stay_dark_by_default: false,
        });
    }
    cuts
}

fn quad_of(poly: &[Vec2]) -> Option<[Vec2; 4]> {
    if poly.len() == 4 {
        return Some([poly[0], poly[1], poly[2], poly[3]]);
    }
    None
}

fn is_ancestor_pair(parents: &HashMap<&str, Option<&str>>, a: &str, b: &str) -> bool {
    is_ancestor(parents, a, b) || is_ancestor(parents, b, a)
}

fn is_ancestor(parents: &HashMap<&str, Option<&str>>, maybe_anc: &str, node: &str) -> bool {
    let mut cur = parents.get(node).copied().flatten();
    let mut hops = 0usize;
    while let Some(p) = cur {
        if p == maybe_anc {
            return true;
        }
        hops += 1;
        if hops > parents.len() {
            break;
        }
        cur = parents.get(p).copied().flatten();
    }
    false
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::room_model::{build_model, CandidateFace, EdgeHint, LineKind};

    fn rect(id: &str, x0: f64, y0: f64, x1: f64, y1: f64, kind: &str, sure: f64) -> CandidateFace {
        CandidateFace {
            id: Some(id.into()),
            outline: vec![
                Vec2::new(x0, y0),
                Vec2::new(x1, y0),
                Vec2::new(x1, y1),
                Vec2::new(x0, y1),
            ],
            curve: None,
            kind: kind.into(),
            name: id.into(),
            name_from: "bench".into(),
            size: Some([x1 - x0, y1 - y0]),
            sure,
            plane_fit: None,
            edge_hints: vec![
                EdgeHint {
                    kind: LineKind::Step,
                    seen: 1.0,
                    from: vec!["camera.png".into()],
                    behind: None,
                };
                4
            ],
        }
    }

    #[test]
    fn plans_parent_child_cuts_and_skips_guesses() {
        let model = build_model(
            "s",
            None,
            vec![
                rect("wall", 0.0, 0.0, 200.0, 100.0, "wall", 0.95),
                rect("panel", 50.0, 25.0, 100.0, 75.0, "panel", 0.9),
                rect("tv", 120.0, 20.0, 180.0, 60.0, "box", 0.9),
                rect("shadow", 10.0, 10.0, 30.0, 30.0, "box", 0.2),
            ],
        );
        let cuts = plan_parent_child_cuts(&model);
        assert_eq!(cuts.len(), 2, "{cuts:?}");
        let panel = cuts.iter().find(|c| c.child_id == "panel").unwrap();
        assert_eq!(panel.parent_id, "wall");
        assert!(!panel.stay_dark_by_default);
        assert!((panel.local_hole[0].x - 0.25).abs() < 1e-6);
        assert!((panel.local_hole[2].y - 0.75).abs() < 1e-6);

        let tv = cuts.iter().find(|c| c.child_id == "tv").unwrap();
        assert!(tv.stay_dark_by_default);
        assert!(cuts.iter().all(|c| c.child_id != "shadow"));
    }

    #[test]
    fn detects_sharp_dark_interior_obstacle() {
        let white = Gray::from_fn(100, 60, |x, y| {
            if (30..70).contains(&x) && (15..45).contains(&y) {
                8
            } else {
                200
            }
        });
        let wall = vec![
            Vec2::new(0.0, 0.0),
            Vec2::new(100.0, 0.0),
            Vec2::new(100.0, 60.0),
            Vec2::new(0.0, 60.0),
        ];
        let found = detect_dark_obstacles(&white, &wall, 400, 25);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].bounds_px, [30, 15, 70, 45]);
        assert!(found[0].dark_fraction > 0.95);

        let nan_wall = vec![
            Vec2::new(0.0, 0.0),
            Vec2::new(f64::NAN, 0.0),
            Vec2::new(100.0, 60.0),
            Vec2::new(0.0, 60.0),
        ];
        assert!(detect_dark_obstacles(&white, &nan_wall, 400, 25).is_empty());
        let inf_wall = vec![
            Vec2::new(0.0, 0.0),
            Vec2::new(f64::INFINITY, 0.0),
            Vec2::new(100.0, 60.0),
        ];
        assert!(detect_dark_obstacles(&white, &inf_wall, 400, 25).is_empty());
    }

    #[test]
    fn overlap_audit_ignores_parent_child_and_trims_unrelated_overlap() {
        let r = |x0: f64, y0: f64, x1: f64, y1: f64| {
            vec![
                Vec2::new(x0, y0),
                Vec2::new(x1, y0),
                Vec2::new(x1, y1),
                Vec2::new(x0, y1),
            ]
        };
        let faces = vec![
            ("wall".into(), r(0.0, 0.0, 100.0, 60.0), None, 0.95),
            (
                "door".into(),
                r(10.0, 10.0, 40.0, 50.0),
                Some("wall".into()),
                0.9,
            ),
            (
                "a".into(),
                r(50.0, 10.0, 80.0, 40.0),
                Some("wall".into()),
                0.95,
            ),
            (
                "b".into(),
                r(70.0, 10.0, 95.0, 40.0),
                Some("wall".into()),
                0.60,
            ),
        ];
        let report = find_accidental_overlaps(&faces, 100, 60);
        assert_eq!(report.pairs.len(), 1);
        assert_eq!(report.pairs[0].0, "a");
        assert_eq!(report.pairs[0].1, "b");
        assert!(report.double_lit_pixels > 200);

        let trims = trim_overlaps(&faces, 100, 60);
        assert_eq!(trims.len(), 1);
        assert_eq!(trims[0].parent_id, "b");
        assert_eq!(trims[0].child_id, "a");
    }

    #[test]
    fn tv_with_internal_reflection_hole_and_specks_produces_one_solid_obstacle() {
        let white = Gray::from_fn(120, 80, |x, y| {
            // Enclosed glossy reflection hole inside the TV screen (36 px < 1.5% of crop).
            if (60..66).contains(&x) && (35..41).contains(&y) {
                return 220;
            }
            // Solid black TV body.
            if (40..90).contains(&x) && (20..60).contains(&y) {
                return 8;
            }
            // Isolated decode specks scattered across the lit wall.
            if ((10..12).contains(&x) && (10..12).contains(&y))
                || (x == 105 && (15..18).contains(&y))
                || ((20..22).contains(&x) && y == 68)
            {
                return 5;
            }
            200
        });
        let wall = vec![
            Vec2::new(0.0, 0.0),
            Vec2::new(120.0, 0.0),
            Vec2::new(120.0, 80.0),
            Vec2::new(0.0, 80.0),
        ];
        let found = detect_dark_obstacles(&white, &wall, 400, 25);
        assert_eq!(found.len(), 1, "expected one solid TV cutout: {found:?}");
        assert_eq!(found[0].bounds_px, [40, 20, 90, 60]);
        assert!(found[0].dark_fraction > 0.99, "{:?}", found[0]);
    }
}
