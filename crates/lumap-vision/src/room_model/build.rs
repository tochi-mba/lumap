//! Builders bridging scan facets, surface suggestions, and correspondences into [`super::RoomModel`].

use super::build_edges::{fit_plane_in_projector_polygon, measure_edge_hints, measure_wall_plane};
use super::model::{
    frame_from_polygon, FaceCurve, LineKind, RoomCorner, RoomFace, RoomLine, RoomModel, RoomPlane,
};
use super::round::{circle, round_edge_seen};
use super::touching::beside;
use super::validate::polygon_intersection_area;
use crate::correspondence::Correspondence;
use crate::facets::{segment_with_planes, FacetSettings, PlaneFit, Planes};
use crate::features::{
    convex_hull, fit_circle, polygon_area, prepared::Prepared, shapes::refine_circle, simplify,
};
use crate::find::{Suggestion, SuggestionKind};
use crate::room_features::RoomFeature;
use crate::screen::Wall;
use crate::Rgba;
use lumap_core::geom::{Homography, Mat3, Vec2};

/// Optional per-edge provenance and kind hints aligned with [`CandidateFace::outline`].
#[derive(Debug, Clone, Default)]
pub struct EdgeHint {
    /// Physical edge classification.
    pub kind: LineKind,
    /// Share (`0..=1`) of the edge backed by real measurements.
    pub seen: f64,
    /// Photo/view identifiers observing this edge.
    pub from: Vec<String>,
    /// Optional occlusion flag.
    pub behind: Option<bool>,
}

/// Candidate surface in projector pixels for building a validated [`RoomModel`].
#[derive(Debug, Clone)]
pub struct CandidateFace {
    /// Optional explicit face id (auto-assigned `"f0"`, `"f1"`, ... when `None`).
    pub id: Option<String>,
    /// Polygon outline in projector pixels.
    pub outline: Vec<Vec2>,
    /// Optional curve parameters (e.g. circle for a round lamp).
    pub curve: Option<FaceCurve>,
    /// Semantic kind (`"wall"`, `"door"`, `"panel"`, `"box"`, `"shelf"`, `"frame"`, `"lamp"`, `"object"`).
    pub kind: String,
    /// Human-readable surface name.
    pub name: String,
    /// Provenance of `name` (`"finder"`, `"bench"`, `"user"`, ...).
    pub name_from: String,
    /// Optional `[width, height]` physical size.
    pub size: Option<[f64; 2]>,
    /// Confidence score in `0..=1`.
    pub sure: f64,
    /// Optional planar homography fit for this face.
    pub plane_fit: Option<PlaneFit>,
    /// Optional edge hints matching `outline` sides `(outline[i], outline[(i+1)%n])`.
    pub edge_hints: Vec<EdgeHint>,
}

struct KeptCandidate {
    face: CandidateFace,
    area: f64,
    parent_idx: Option<usize>,
}

struct LineSpan {
    id: String,
    plane: String,
    a: Vec2,
    b: Vec2,
}

/// Builds a validated [`RoomModel`] with planes, deduplicated lines, corners, and parent/child face hierarchy.
#[must_use]
pub fn build_model(
    scan_id: &str,
    base_plane: Option<PlaneFit>,
    candidates: Vec<CandidateFace>,
) -> RoomModel {
    let mut model = RoomModel::new(scan_id);
    if let Some(bp) = base_plane {
        model.plane.push(plane_from_fit("p0", bp));
    }

    let mut normalized = Vec::new();
    for mut cand in candidates {
        cand.outline = clean_polygon(&cand.outline);
        let area = polygon_area(&cand.outline);
        // A folded camera contour must not invalidate the other faces in this scan.
        if cand.outline.len() >= 3 && area > 1.0 && !super::validate::self_intersects(&cand.outline)
        {
            normalized.push((cand, area));
        }
    }
    normalized.sort_by(|(a, aa), (b, ab)| {
        ab.total_cmp(aa)
            .then_with(|| a.name.cmp(&b.name))
            .then_with(|| a.outline[0].y.total_cmp(&b.outline[0].y))
            .then_with(|| a.outline[0].x.total_cmp(&b.outline[0].x))
    });

    let kept = build_hierarchy(normalized);
    let mut spans: Vec<LineSpan> = Vec::new();
    let mut face_ids = Vec::with_capacity(kept.len());
    for (idx, item) in kept.iter().enumerate() {
        let id = item
            .face
            .id
            .clone()
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| format!("f{idx}"));
        face_ids.push(id);
    }

    for (idx, item) in kept.into_iter().enumerate() {
        let face_id = face_ids[idx].clone();
        let parent = item.parent_idx.map(|p| face_ids[p].clone());
        let plane_id = assign_plane(&mut model, &item.face.outline, item.face.plane_fit);
        let Some(line_loop) = add_face_lines(
            &mut model,
            &mut spans,
            &plane_id,
            &item.face.outline,
            &item.face.edge_hints,
        ) else {
            continue;
        };
        let Some(frame) = frame_from_polygon(&item.face.outline) else {
            continue;
        };
        model.face.push(RoomFace {
            id: face_id,
            plane: plane_id,
            line_loop,
            curve: item.face.curve,
            frame,
            parent,
            kind: item.face.kind,
            name: item.face.name,
            name_from: item.face.name_from,
            size: item.face.size,
            sure: item.face.sure.clamp(0.0, 1.0),
        });
    }

    if model.plane.is_empty() {
        model.plane.push(RoomPlane {
            id: "p0".to_string(),
            ..Default::default()
        });
    }
    populate_corners(&mut model);
    model
}

/// Minimum overlap ratio (of smaller face area) treated as a near-duplicate.
const DUP_OVERLAP: f64 = 0.55;
/// Maximum child-to-parent area ratio for genuine inset nesting (e.g. door or frame on wall).
const MAX_CHILD_SHARE: f64 = 0.55;
/// Maximum parent/child nesting depth (`0` root, `1` on wall, `2` inset on door/panel).
const MAX_NEST_DEPTH: usize = 2;
/// Minimum mean edge visibility required before a face may nest inside a parent.
const MIN_CHILD_SEEN: f64 = 0.30;
/// Minimum shorter bounding-box side (projector px) for a facet face from `bridge_missed_facets`.
const MIN_FACET_SIDE_PX: f64 = 60.0;
const MIN_FACET_SOLIDITY: f64 = 0.80;

/// Rejects narrow glare slivers and jagged squiggles using bounding-box side and convex solidity.
fn is_solid_shape(outline: &[Vec2], area: f64) -> bool {
    if !(min_bbox_side(outline) >= MIN_FACET_SIDE_PX) {
        return false;
    }
    let hull_area = polygon_area(&convex_hull(outline));
    hull_area > 1.0 && area / hull_area >= MIN_FACET_SOLIDITY
}

/// True when `outline` overlaps an existing candidate of comparable size or compatible plane.
/// Smaller faces sitting inside a larger parent on a distinct plane are kept for `build_hierarchy`.
pub(super) fn is_duplicate_candidate(
    outline: &[Vec2],
    area: f64,
    fit: Option<&PlaneFit>,
    candidates: &[CandidateFace],
    overlap_thresh: f64,
) -> bool {
    candidates.iter().any(|c| {
        let other_a = polygon_area(&c.outline);
        let min_a = area.min(other_a).max(1.0);
        let max_a = area.max(other_a).max(1.0);
        let same_plane = fit
            .zip(c.plane_fit.as_ref())
            .is_none_or(|(pa, pb)| planes_compatible(&pa.map, &pb.map, outline, 2.5));
        polygon_intersection_area(outline, &c.outline) >= overlap_thresh * min_a
            && min_a >= MAX_CHILD_SHARE * max_a
            && same_plane
    })
}
/// Minimum mean edge visibility for a facet face from `bridge_missed_facets`.
const MIN_FACET_SEEN: f64 = 0.20;
/// Minimum facet flatness required before emitting a flat face or round lamp.
const MIN_FACET_FLATNESS: f64 = 0.60;

fn build_hierarchy(normalized: Vec<(CandidateFace, f64)>) -> Vec<KeptCandidate> {
    let mut kept: Vec<KeptCandidate> = Vec::new();
    for (face, area) in normalized {
        let seen_ok = mean_seen(&face.edge_hints) >= MIN_CHILD_SEEN;
        let parent_idx = if seen_ok {
            kept.iter()
                .enumerate()
                .rev()
                .find(|(idx, p)| {
                    area <= MAX_CHILD_SHARE * p.area
                        && depth_of(&kept, *idx) < MAX_NEST_DEPTH
                        && polygon_intersection_area(&face.outline, &p.face.outline) >= 0.78 * area
                })
                .map(|(idx, _)| idx)
        } else {
            None
        };

        let is_dup = kept.iter().enumerate().any(|(idx, other)| {
            if is_ancestor(&kept, idx, parent_idx) {
                return false;
            }
            let shared = polygon_intersection_area(&face.outline, &other.face.outline);
            let smaller = area.min(other.area).max(1.0);
            shared >= DUP_OVERLAP * smaller
                && (area >= MAX_CHILD_SHARE * other.area
                    || same_plane_if_known(&face, &other.face, &face.outline))
        });
        if is_dup {
            continue;
        }

        let non_ancestors = kept
            .iter()
            .enumerate()
            .filter(|(idx, _)| !is_ancestor(&kept, *idx, parent_idx))
            .map(|(_, k)| &k.face);
        let Some(face) = beside(face, non_ancestors) else {
            continue;
        };
        kept.push(KeptCandidate {
            area: polygon_area(&face.outline),
            face,
            parent_idx,
        });
    }
    kept
}

fn depth_of(kept: &[KeptCandidate], idx: usize) -> usize {
    let mut depth = 0usize;
    let mut cur = kept[idx].parent_idx;
    while let Some(p) = cur {
        depth += 1;
        if depth > MAX_NEST_DEPTH {
            return depth;
        }
        cur = kept[p].parent_idx;
    }
    depth
}

fn is_ancestor(kept: &[KeptCandidate], maybe_ancestor: usize, start_parent: Option<usize>) -> bool {
    let mut cur = start_parent;
    while let Some(p) = cur {
        if p == maybe_ancestor {
            return true;
        }
        cur = kept[p].parent_idx;
    }
    false
}

fn mean_seen(hints: &[EdgeHint]) -> f64 {
    if hints.is_empty() {
        return 1.0;
    }
    hints.iter().map(|h| h.seen).sum::<f64>() / hints.len() as f64
}

fn same_plane_if_known(a: &CandidateFace, b: &CandidateFace, outline: &[Vec2]) -> bool {
    match (&a.plane_fit, &b.plane_fit) {
        (Some(pa), Some(pb)) => planes_compatible(&pa.map, &pb.map, outline, 2.5),
        _ => false,
    }
}

fn min_bbox_side(pts: &[Vec2]) -> f64 {
    let (mut x0, mut x1) = (f64::INFINITY, f64::NEG_INFINITY);
    let (mut y0, mut y1) = (f64::INFINITY, f64::NEG_INFINITY);
    for p in pts {
        x0 = x0.min(p.x);
        x1 = x1.max(p.x);
        y0 = y0.min(p.y);
        y1 = y1.max(p.y);
    }
    (x1 - x0).max(0.0).min((y1 - y0).max(0.0))
}

fn plane_quality_ok(plane: Option<&PlaneFit>, min_flat: f64, min_share: f64) -> bool {
    plane.is_none_or(|p| p.flat >= min_flat && p.share_fitting >= min_share)
}

pub(super) fn honest_facet_sure(flatness: f64, plane: Option<&PlaneFit>) -> f64 {
    let base = if flatness.is_finite() { flatness.clamp(0.0, 1.0) } else { 0.0 };
    match plane {
        Some(p) => {
            (base * 0.5 + p.flat.clamp(0.0, 1.0) * 0.25 + p.share_fitting.clamp(0.0, 1.0) * 0.25)
                .clamp(0.0, 0.95)
        }
        None => base.clamp(0.0, 0.95),
    }
}

pub(super) fn accept_circle_facet(
    flatness: f64,
    plane: Option<&PlaneFit>,
    outline: &[Vec2],
    hints: &[EdgeHint],
) -> Option<f64> {
    if !(flatness >= MIN_FACET_FLATNESS)
        || !plane_quality_ok(plane, 0.30, 0.45)
        || !(min_bbox_side(outline) >= MIN_FACET_SIDE_PX)
        || !(mean_seen(hints) >= MIN_FACET_SEEN)
    {
        return None;
    }
    Some(honest_facet_sure(flatness, plane))
}

pub(super) fn accept_flat_facet(
    flatness: f64,
    plane: Option<&PlaneFit>,
    outline: &[Vec2],
    hints: &[EdgeHint],
) -> Option<f64> {
    if !(flatness >= MIN_FACET_FLATNESS)
        || !plane_quality_ok(plane, 0.25, 0.30)
        || !(min_bbox_side(outline) >= MIN_FACET_SIDE_PX)
        || !(mean_seen(hints) >= MIN_FACET_SEEN)
    {
        return None;
    }
    Some(honest_facet_sure(flatness, plane))
}

fn plane_from_fit(id: &str, fit: PlaneFit) -> RoomPlane {
    RoomPlane {
        id: id.to_string(),
        map: fit.map,
        error_px: fit.error_px,
        readings: fit.readings,
        share_fitting: fit.share_fitting,
        flat: fit.flat,
        pose: None,
    }
}

fn assign_plane(model: &mut RoomModel, outline: &[Vec2], fit: Option<PlaneFit>) -> String {
    let Some(fit) = fit else {
        if let Some(first) = model.plane.first() {
            return first.id.clone();
        }
        let id = "p0".to_string();
        model.plane.push(RoomPlane {
            id: id.clone(),
            ..Default::default()
        });
        return id;
    };
    for existing in &model.plane {
        if planes_compatible(&existing.map, &fit.map, outline, 2.5) && fit.share_fitting >= 0.5 {
            return existing.id.clone();
        }
    }
    let id = format!("p{}", model.plane.len());
    model.plane.push(plane_from_fit(&id, fit));
    id
}

fn planes_compatible(a: &[f64; 9], b: &[f64; 9], poly: &[Vec2], tol_px: f64) -> bool {
    let Ok(ha) = Homography::from_matrix(Mat3(*a)) else {
        return false;
    };
    let Ok(hb) = Homography::from_matrix(Mat3(*b)) else {
        return false;
    };
    let mut checked = 0usize;
    for &p in poly {
        if let (Some(ca), Some(cb)) = (ha.unmap(p), hb.unmap(p)) {
            if let (Some(pa), Some(pb)) = (hb.map(ca), ha.map(cb)) {
                if pa.distance(p) > tol_px || pb.distance(p) > tol_px {
                    return false;
                }
                checked += 1;
            }
        }
    }
    checked >= 3
}

fn add_face_lines(
    model: &mut RoomModel,
    spans: &mut Vec<LineSpan>,
    plane_id: &str,
    outline: &[Vec2],
    hints: &[EdgeHint],
) -> Option<Vec<String>> {
    let n = outline.len();
    let mut loop_ids = Vec::with_capacity(n);
    for i in 0..n {
        let a = outline[i];
        let b = outline[(i + 1) % n];
        let (angle, offset) = RoomLine::from_points(a, b)?;
        let hint = hints.get(i).cloned().unwrap_or_default();
        let reused = find_matching_line(model, spans, plane_id, angle, offset, a, b, &loop_ids);
        let line_id = if let Some(existing_id) = reused {
            if let Some(line) = model.line.iter_mut().find(|l| l.id == existing_id) {
                if hint.seen > line.seen {
                    line.seen = hint.seen.clamp(0.0, 1.0);
                }
                for src in &hint.from {
                    if !line.from.contains(src) {
                        line.from.push(src.clone());
                    }
                }
            }
            existing_id
        } else {
            let id = format!("l{}", model.line.len());
            let len = a.distance(b).max(1.0);
            let weight = (hint.seen.clamp(0.05, 1.0) * len).max(1.0);
            let sigma_o = 1.0 / weight.sqrt();
            let sigma_a = (2.0 / len) * sigma_o;
            model.line.push(RoomLine {
                id: id.clone(),
                angle,
                offset,
                error: [[sigma_a * sigma_a, 0.0], [0.0, sigma_o * sigma_o]],
                kind: hint.kind,
                plane: plane_id.to_string(),
                behind: hint.behind,
                seen: hint.seen.clamp(0.0, 1.0),
                from: hint.from,
            });
            spans.push(LineSpan {
                id: id.clone(),
                plane: plane_id.to_string(),
                a,
                b,
            });
            id
        };
        loop_ids.push(line_id);
    }
    Some(loop_ids)
}

#[allow(clippy::too_many_arguments)]
fn find_matching_line(
    model: &RoomModel,
    spans: &[LineSpan],
    plane_id: &str,
    angle: f64,
    offset: f64,
    a: Vec2,
    b: Vec2,
    used: &[String],
) -> Option<String> {
    let probe = RoomLine {
        angle,
        offset,
        ..Default::default()
    };
    let tangent = probe.tangent();
    let (s0, s1) = {
        let ta = tangent.dot(a);
        let tb = tangent.dot(b);
        (ta.min(tb), ta.max(tb))
    };
    for span in spans {
        if span.plane != plane_id || used.iter().any(|id| id == &span.id) {
            continue;
        }
        let Some(existing) = model.line(&span.id) else {
            continue;
        };
        let d_angle = (existing.angle - angle).abs();
        let d_angle = d_angle.min((std::f64::consts::PI - d_angle).abs());
        if d_angle > 0.025 {
            continue;
        }
        if existing.signed_distance(a).abs() > 1.5 || existing.signed_distance(b).abs() > 1.5 {
            continue;
        }
        let (e0, e1) = {
            let ta = tangent.dot(span.a);
            let tb = tangent.dot(span.b);
            (ta.min(tb), ta.max(tb))
        };
        if s1 + 4.0 >= e0 && e1 + 4.0 >= s0 {
            return Some(span.id.clone());
        }
    }
    None
}

fn populate_corners(model: &mut RoomModel) {
    let mut pairs: Vec<(String, String)> = Vec::new();
    for face in &model.face {
        let n = face.line_loop.len();
        for i in 0..n {
            let a = &face.line_loop[i];
            let b = &face.line_loop[(i + 1) % n];
            let key = if a < b {
                (a.clone(), b.clone())
            } else {
                (b.clone(), a.clone())
            };
            if !pairs.contains(&key) {
                pairs.push(key);
            }
        }
    }
    for (idx, (a, b)) in pairs.into_iter().enumerate() {
        model.corner.push(RoomCorner {
            id: format!("c{idx}"),
            lines: [a, b],
            error: [[0.25, 0.0], [0.0, 0.25]],
        });
    }
}

fn signed_area2(points: &[Vec2]) -> f64 {
    let n = points.len();
    if n < 3 {
        return 0.0;
    }
    (0..n).map(|i| points[i].cross(points[(i + 1) % n])).sum()
}

fn clean_polygon(pts: &[Vec2]) -> Vec<Vec2> {
    let mut out: Vec<Vec2> = pts.iter().copied().filter(|p| p.is_finite()).collect();
    if out.len() < 3 {
        return Vec::new();
    }
    out.dedup_by(|a, b| a.distance(*b) < 1.0);
    if out.len() >= 2 && out[0].distance(out[out.len() - 1]) < 1.0 {
        out.pop();
    }
    if out.len() < 3 {
        return Vec::new();
    }
    if signed_area2(&out) < 0.0 {
        out.reverse();
    }
    // Remove collinear vertices whose adjacent edges differ by < ~0.06 deg.
    let mut changed = true;
    while changed && out.len() > 3 {
        changed = false;
        let n = out.len();
        for i in 0..n {
            let prev = out[(i + n - 1) % n];
            let cur = out[i];
            let next = out[(i + 1) % n];
            let d1 = cur - prev;
            let d2 = next - cur;
            let l1 = d1.length();
            let l2 = d2.length();
            if l1 < 1e-6 || l2 < 1e-6 || (d1.cross(d2).abs() / (l1 * l2)) < 1e-3 {
                out.remove(i);
                changed = true;
                break;
            }
        }
    }
    out
}

/// Bridges scan data (camera/projector photos, correspondence, wall plane, suggestions, edges) into a [`RoomModel`].
#[must_use]
#[allow(clippy::too_many_arguments)]
pub fn from_scan_inputs(
    scan_id: &str,
    camera_photo: &Rgba,
    projector_photo: &Rgba,
    corr: &Correspondence,
    wall: Option<&Wall>,
    suggestions: &[Suggestion],
    features: &[RoomFeature],
    source_name: &str,
) -> RoomModel {
    from_scan_inputs_with_planes(
        scan_id,
        camera_photo,
        projector_photo,
        corr,
        wall,
        suggestions,
        features,
        source_name,
        None,
    )
}

/// [`from_scan_inputs`], seeding flat-face candidates from reading-based [`Planes`] first when
/// provided so planes like a white box on a white wall enter the model even without photo contrast.
#[must_use]
#[allow(clippy::too_many_arguments)]
pub fn from_scan_inputs_with_planes(
    scan_id: &str,
    camera_photo: &Rgba,
    projector_photo: &Rgba,
    corr: &Correspondence,
    wall: Option<&Wall>,
    suggestions: &[Suggestion],
    _features: &[RoomFeature],
    source_name: &str,
    planes: Option<&Planes>,
) -> RoomModel {
    let base_plane = wall.and_then(|w| measure_wall_plane(corr, w));
    let prep = (projector_photo.is_consistent() && projector_photo.width > 0)
        .then(|| Prepared::grey(projector_photo));
    let (pw, ph) = (f64::from(corr.proj_w), f64::from(corr.proj_h));

    let mut candidates = Vec::with_capacity(suggestions.len());
    if let Some(planes) = planes {
        add_plane_candidates(planes, corr, prep.as_ref(), pw, ph, source_name, &mut candidates);
    }
    for s in suggestions {
        if s.points.len() < 3 {
            continue;
        }
        let plane_fit = fit_plane_in_projector_polygon(corr, &s.points);
        let edge_hints = measure_edge_hints(&s.points, prep.as_ref(), corr, pw, ph, source_name);
        let (kind, curve) = classify_suggestion(
            s,
            pw,
            ph,
            prep.as_ref(),
            plane_fit.as_ref(),
            &edge_hints,
        );
        candidates.push(CandidateFace {
            id: None,
            outline: s.points.clone(),
            curve,
            kind,
            name: s.label.clone(),
            name_from: "finder".to_string(),
            size: None,
            sure: s.score.clamp(0.0, 1.0),
            plane_fit,
            edge_hints,
        });
    }

    bridge_missed_facets(
        camera_photo,
        corr,
        prep.as_ref(),
        pw,
        ph,
        source_name,
        &mut candidates,
    );

    if candidates.is_empty() && base_plane.is_some() && pw > 4.0 && ph > 4.0 {
        let outline = vec![
            Vec2::new(0.0, 0.0),
            Vec2::new(pw, 0.0),
            Vec2::new(pw, ph),
            Vec2::new(0.0, ph),
        ];
        candidates.push(CandidateFace {
            id: None,
            outline,
            curve: None,
            kind: "wall".to_string(),
            name: "Main wall".to_string(),
            name_from: "finder".to_string(),
            size: None,
            sure: base_plane.map_or(0.5, |p| p.flat),
            plane_fit: base_plane,
            edge_hints: vec![
                EdgeHint {
                    kind: LineKind::Frame,
                    seen: 1.0,
                    from: vec![source_name.to_string()],
                    behind: None,
                };
                4
            ],
        });
    }

    build_model(scan_id, base_plane, candidates)
}

fn add_plane_candidates(
    planes: &Planes,
    corr: &Correspondence,
    prep: Option<&Prepared>,
    pw: f64,
    ph: f64,
    source_name: &str,
    candidates: &mut Vec<CandidateFace>,
) {
    let proj_total = (pw * ph).max(1.0);
    for (idx, face) in planes.faces.iter().enumerate() {
        let Some(fit) = planes.fit(face.plane) else {
            continue;
        };
        let mapped: Option<Vec<Vec2>> = face
            .outline
            .iter()
            .map(|&p| {
                let q = planes.to_projector(face.plane, p)?;
                q.is_finite()
                    .then(|| Vec2::new(q.x.clamp(0.0, pw), q.y.clamp(0.0, ph)))
            })
            .collect();
        let Some(proj_pts) = mapped else {
            continue;
        };
        let simp = simplify(&proj_pts, 2.5, true);
        if !(3..=12).contains(&simp.len()) {
            continue;
        }
        let area = polygon_area(&simp);
        if area < proj_total * 0.002
            || area > proj_total * 0.96
            || !is_solid_shape(&simp, area)
            || is_duplicate_candidate(&simp, area, Some(&fit), candidates, 0.75)
        {
            continue;
        }
        let kind = if area > proj_total * 0.55 {
            "wall"
        } else {
            "panel"
        };
        let name = if kind == "wall" {
            "Wall".to_string()
        } else {
            format!("Flat face {}", idx + 1)
        };
        let edge_hints = measure_edge_hints(&simp, prep, corr, pw, ph, source_name);
        let sure = planes
            .flat
            .get(face.plane)
            .map_or(fit.flat, |p| p.sure.clamp(0.0, 1.0));
        candidates.push(CandidateFace {
            id: None,
            outline: simp,
            curve: None,
            kind: kind.to_string(),
            name,
            name_from: "planes".to_string(),
            size: None,
            sure,
            plane_fit: Some(fit),
            edge_hints,
        });
    }
}

fn bridge_missed_facets(
    camera_photo: &Rgba,
    corr: &Correspondence,
    prep: Option<&Prepared>,
    pw: f64,
    ph: f64,
    source_name: &str,
    candidates: &mut Vec<CandidateFace>,
) {
    if !camera_photo.is_consistent()
        || camera_photo.width != corr.cam_w
        || camera_photo.height != corr.cam_h
    {
        return;
    }
    let cam_total = f64::from(corr.cam_w) * f64::from(corr.cam_h);
    let proj_total = pw * ph;
    let settings = FacetSettings {
        min_area: cam_total * 0.002,
        ..Default::default()
    };
    for fp in segment_with_planes(camera_photo, Some(&corr.proj), &settings) {
        if fp.facet.seen <= 0.1 || fp.facet.area > cam_total * 0.85 {
            continue;
        }
        let Some(proj_pts) = map_facet_outline(&fp.facet.outline, fp.plane.as_ref(), corr, pw, ph)
        else {
            continue;
        };
        let area = polygon_area(&proj_pts);
        if area < proj_total * 0.002
            || area > proj_total * 0.85
            || is_duplicate_candidate(&proj_pts, area, fp.plane.as_ref(), candidates, 0.55)
        {
            continue;
        }
        if fp.facet.flatness < MIN_FACET_FLATNESS {
            continue;
        }
        if let Some(candidate) = try_circle_facet(
            &proj_pts,
            fp.facet.flatness,
            fp.plane,
            prep,
            corr,
            (pw, ph),
            source_name,
        ) {
            candidates.push(candidate);
            continue;
        }
        let simp = simplify(&proj_pts, 2.5, true);
        if (3..=12).contains(&simp.len()) {
            let simp_area = polygon_area(&simp);
            if !is_solid_shape(&simp, simp_area) {
                continue;
            }
            let edge_hints = measure_edge_hints(&simp, prep, corr, pw, ph, source_name);
            let Some(sure) =
                accept_flat_facet(fp.facet.flatness, fp.plane.as_ref(), &simp, &edge_hints)
            else {
                continue;
            };
            candidates.push(CandidateFace {
                id: None,
                outline: simp,
                curve: None,
                kind: "panel".to_string(),
                name: "Flat face".to_string(),
                name_from: "finder".to_string(),
                size: None,
                sure,
                plane_fit: fp.plane,
                edge_hints,
            });
        }
    }
}

fn try_circle_facet(
    proj_pts: &[Vec2],
    flatness: f64,
    plane: Option<PlaneFit>,
    prep: Option<&Prepared>,
    corr: &Correspondence,
    (pw, ph): (f64, f64),
    source_name: &str,
) -> Option<CandidateFace> {
    let proj_area = polygon_area(proj_pts);
    if !is_solid_shape(proj_pts, proj_area) {
        return None;
    }
    let curve = detect_circle_from_polygon(proj_pts, prep)?;
    let (c, r) = (Vec2::new(curve.center[0], curve.center[1]), curve.radii[0]);
    if !(0.75..=1.25).contains(&(proj_area / (std::f64::consts::PI * r * r))) {
        return None;
    }
    let outline: Vec<Vec2> = (0..12)
        .map(|i| {
            let a = std::f64::consts::TAU * f64::from(i) / 12.0;
            Vec2::new((c.x + r * a.cos()).clamp(0.0, pw), (c.y + r * a.sin()).clamp(0.0, ph))
        })
        .collect();
    let edge_hints = measure_edge_hints(&outline, prep, corr, pw, ph, source_name);
    let sure = accept_circle_facet(flatness, plane.as_ref(), &outline, &edge_hints)?;
    Some(CandidateFace {
        id: None,
        outline,
        curve: Some(curve),
        kind: "lamp".to_string(),
        name: "Round lamp".to_string(),
        name_from: "finder".to_string(),
        size: None,
        sure,
        plane_fit: plane,
        edge_hints,
    })
}

fn map_facet_outline(
    cam_outline: &[Vec2],
    plane: Option<&PlaneFit>,
    corr: &Correspondence,
    pw: f64,
    ph: f64,
) -> Option<Vec<Vec2>> {
    if let Some(fit) = plane {
        if let Ok(h) = Homography::from_matrix(Mat3(fit.map)) {
            let mapped: Option<Vec<Vec2>> = cam_outline
                .iter()
                .map(|&p| {
                    let q = h.map(p)?;
                    q.is_finite()
                        .then(|| Vec2::new(q.x.clamp(0.0, pw), q.y.clamp(0.0, ph)))
                })
                .collect();
            if let Some(pts) = mapped {
                return Some(pts);
            }
        }
    }
    cam_outline.iter().map(|&p| corr.sample(p)).collect()
}

/// Minimum circle radius in projector pixels required to classify a face as a round lamp.
const MIN_CIRCLE_RADIUS_PX: f64 = 10.0;

fn classify_suggestion(
    s: &Suggestion,
    pw: f64,
    ph: f64,
    prep: Option<&Prepared>,
    plane_fit: Option<&PlaneFit>,
    edge_hints: &[EdgeHint],
) -> (String, Option<FaceCurve>) {
    let area = polygon_area(&s.points);
    let solid_ok = is_solid_shape(&s.points, area)
        && accept_circle_facet(s.score.clamp(0.0, 1.0), plane_fit, &s.points, edge_hints)
            .is_some();
    match s.kind {
        SuggestionKind::Circle => {
            let round = solid_ok
                .then(|| fit_circle(&s.points))
                .flatten()
                .filter(|(c, r)| {
                    *r >= MIN_CIRCLE_RADIUS_PX
                        && (0.75..=1.25).contains(&(area / (std::f64::consts::PI * r * r)))
                        && prep.is_some_and(|p| round_edge_seen(p, &s.points, *c))
                });
            round.map_or_else(
                || ("object".to_string(), None),
                |(c, r)| ("lamp".to_string(), Some(circle(c, r))),
            )
        }
        SuggestionKind::Quad => {
            let share = area / (pw * ph).max(1.0);
            let kind = if share > 0.6 { "wall" } else { "panel" };
            (kind.to_string(), None)
        }
        SuggestionKind::Polygon => {
            if solid_ok {
                if let Some(curve) = detect_circle_from_polygon(&s.points, prep) {
                    return ("lamp".to_string(), Some(curve));
                }
            }
            ("object".to_string(), None)
        }
    }
}

/// The circle an outline is, when the photo shows a round edge there. Corners that happen to lie
/// on a circle are not enough: those of a box with its corners cut off do too.
fn detect_circle_from_polygon(pts: &[Vec2], prep: Option<&Prepared>) -> Option<FaceCurve> {
    let prep = prep?;
    let area = polygon_area(pts);
    if pts.len() >= 6 {
        if let Some((c, r)) = fit_circle(pts) {
            let tol = (0.12 * r).max(3.0);
            let ratio = area / (std::f64::consts::PI * r * r);
            if r >= MIN_CIRCLE_RADIUS_PX
                && (0.75..=1.25).contains(&ratio)
                && pts.iter().all(|p| (p.distance(c) - r).abs() <= tol)
                && round_edge_seen(prep, pts, c)
            {
                return Some(circle(c, r));
            }
        }
    }
    if area <= 1.0 || pts.len() < 5 {
        return None;
    }
    let c0 = pts.iter().fold(Vec2::ZERO, |acc, &p| acc + p) * (1.0 / pts.len() as f64);
    let r0 = (area / std::f64::consts::PI).sqrt();
    if r0 < MIN_CIRCLE_RADIUS_PX {
        return None;
    }
    let (c, r, support, rms) = refine_circle(prep, c0, r0, 5.0)?;
    let area_ratio = area / (std::f64::consts::PI * r * r);
    if r >= MIN_CIRCLE_RADIUS_PX
        && support >= 0.60
        && rms <= 1.5
        && (0.80..=1.25).contains(&area_ratio)
        && round_edge_seen(prep, pts, c)
    {
        Some(circle(c, r))
    } else {
        None
    }
}
