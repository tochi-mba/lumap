//! Structural invariants for [`super::RoomModel`].

use super::model::{RoomCorner, RoomFace, RoomLine, RoomModel, RoomPlane};
use crate::features::polygon_area;
use lumap_core::geom::Vec2;
use std::collections::{BTreeMap, HashMap, HashSet};

/// Minimum allowed edge length in pixels between consecutive vertices of a closed loop.
const MIN_EDGE_PX: f64 = 1e-4;
/// Minimum allowed polygon area in square pixels for a face loop.
const MIN_AREA_PX2: f64 = 1e-3;
/// Square pixels two sibling faces may share, whatever their size.
pub(super) const OVERLAP_PX2: f64 = 0.5;
/// The share of the smaller of two sibling faces that may lie on the other. Neighbours use one
/// line where theirs run within a pixel or two, which can lay a sliver of one over the other.
const SLIVER: f64 = 0.05;

/// Validates closed loops, acyclic parent links, existing ids, and sibling non-overlap.
pub fn validate(model: &RoomModel) -> Result<(), Vec<String>> {
    let mut errors = Vec::new();
    if model.version == 0 {
        errors.push("room model version must be >= 1".to_string());
    }

    let planes = collect_planes(&model.plane, &mut errors);
    let lines = collect_lines(&model.line, &planes, &mut errors);
    validate_corners(&model.corner, &lines, &mut errors);
    let faces = collect_faces(&model.face, &planes, &mut errors);

    let mut valid_polys: BTreeMap<Option<&str>, Vec<(&str, Vec<Vec2>)>> = BTreeMap::new();
    for face in &model.face {
        validate_parent_links(face, &faces, &mut errors);
        if let Some(verts) = validate_face_loop(face, &lines, &mut errors) {
            valid_polys
                .entry(face.parent.as_deref())
                .or_default()
                .push((face.id.as_str(), verts));
        }
    }

    for (parent, siblings) in valid_polys {
        check_sibling_overlaps(parent, &siblings, &mut errors);
    }

    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

fn collect_planes<'a>(planes: &'a [RoomPlane], errors: &mut Vec<String>) -> HashSet<&'a str> {
    let mut ids = HashSet::new();
    for plane in planes {
        if plane.id.is_empty() {
            errors.push("plane id must not be empty".to_string());
            continue;
        }
        if !ids.insert(plane.id.as_str()) {
            errors.push(format!("duplicate plane id '{}'", plane.id));
        }
        if !plane.map.iter().all(|v| v.is_finite()) {
            errors.push(format!("plane '{}' has non-finite homography", plane.id));
        }
        if !plane.error_px.is_finite() || plane.error_px < 0.0 {
            errors.push(format!("plane '{}' has invalid error_px", plane.id));
        }
        if !plane.share_fitting.is_finite() || !(0.0..=1.0).contains(&plane.share_fitting) {
            errors.push(format!("plane '{}' has invalid share_fitting", plane.id));
        }
        if !plane.flat.is_finite() || !(0.0..=1.0).contains(&plane.flat) {
            errors.push(format!("plane '{}' has invalid flat score", plane.id));
        }
    }
    ids
}

fn collect_lines<'a>(
    lines: &'a [RoomLine],
    planes: &HashSet<&str>,
    errors: &mut Vec<String>,
) -> HashMap<&'a str, &'a RoomLine> {
    let mut map = HashMap::new();
    for line in lines {
        if line.id.is_empty() {
            errors.push("line id must not be empty".to_string());
            continue;
        }
        if map.insert(line.id.as_str(), line).is_some() {
            errors.push(format!("duplicate line id '{}'", line.id));
        }
        if !planes.contains(line.plane.as_str()) {
            errors.push(format!(
                "line '{}' references missing plane '{}'",
                line.id, line.plane
            ));
        }
        if !line.angle.is_finite()
            || !line.offset.is_finite()
            || !line.error.iter().flatten().all(|v| v.is_finite())
        {
            errors.push(format!("line '{}' has non-finite parameters", line.id));
        }
        if !line.seen.is_finite() || !(0.0..=1.0).contains(&line.seen) {
            errors.push(format!("line '{}' has invalid seen share", line.id));
        }
    }
    map
}

fn validate_corners(
    corners: &[RoomCorner],
    lines: &HashMap<&str, &RoomLine>,
    errors: &mut Vec<String>,
) {
    let mut ids = HashSet::new();
    for corner in corners {
        if corner.id.is_empty() {
            errors.push("corner id must not be empty".to_string());
            continue;
        }
        if !ids.insert(corner.id.as_str()) {
            errors.push(format!("duplicate corner id '{}'", corner.id));
        }
        if corner.lines[0] == corner.lines[1] {
            errors.push(format!(
                "corner '{}' repeats line '{}'",
                corner.id, corner.lines[0]
            ));
        }
        for line_id in &corner.lines {
            if !lines.contains_key(line_id.as_str()) {
                errors.push(format!(
                    "corner '{}' references missing line '{line_id}'",
                    corner.id
                ));
            }
        }
    }
}

fn collect_faces<'a>(
    faces: &'a [RoomFace],
    planes: &HashSet<&str>,
    errors: &mut Vec<String>,
) -> HashMap<&'a str, &'a RoomFace> {
    let mut map = HashMap::new();
    for face in faces {
        if face.id.is_empty() {
            errors.push("face id must not be empty".to_string());
            continue;
        }
        if map.insert(face.id.as_str(), face).is_some() {
            errors.push(format!("duplicate face id '{}'", face.id));
        }
        if !planes.contains(face.plane.as_str()) {
            errors.push(format!(
                "face '{}' references missing plane '{}'",
                face.id, face.plane
            ));
        }
        if !face.frame.iter().flatten().all(|v| v.is_finite()) {
            errors.push(format!("face '{}' has non-finite frame", face.id));
        }
        if !face.sure.is_finite() || !(0.0..=1.0).contains(&face.sure) {
            errors.push(format!("face '{}' has invalid sure confidence", face.id));
        }
    }
    map
}

fn validate_parent_links(
    face: &RoomFace,
    faces: &HashMap<&str, &RoomFace>,
    errors: &mut Vec<String>,
) {
    let Some(parent_id) = face.parent.as_deref() else {
        return;
    };
    if parent_id == face.id {
        errors.push(format!("face '{}' cannot be its own parent", face.id));
        return;
    }
    if !faces.contains_key(parent_id) {
        errors.push(format!(
            "face '{}' references missing parent '{parent_id}'",
            face.id
        ));
        return;
    }
    let mut seen = HashSet::new();
    seen.insert(face.id.as_str());
    let mut cur = Some(parent_id);
    while let Some(id) = cur {
        if !seen.insert(id) {
            errors.push(format!("face '{}' is part of a parent cycle", face.id));
            break;
        }
        cur = faces.get(id).and_then(|f| f.parent.as_deref());
    }
}

fn validate_face_loop(
    face: &RoomFace,
    lines: &HashMap<&str, &RoomLine>,
    errors: &mut Vec<String>,
) -> Option<Vec<Vec2>> {
    let n = face.line_loop.len();
    if n < 3 {
        errors.push(format!(
            "face '{}' loop must have at least 3 lines, found {n}",
            face.id
        ));
        return None;
    }
    let mut seen_ids = HashSet::with_capacity(n);
    let mut resolved = Vec::with_capacity(n);
    let mut ok = true;
    for line_id in &face.line_loop {
        if !seen_ids.insert(line_id.as_str()) {
            errors.push(format!("face '{}' loop repeats line '{line_id}'", face.id));
            ok = false;
        }
        if let Some(line) = lines.get(line_id.as_str()) {
            resolved.push(*line);
        } else {
            errors.push(format!(
                "face '{}' loop references missing line '{line_id}'",
                face.id
            ));
            ok = false;
        }
    }
    if !ok {
        return None;
    }

    let mut verts = Vec::with_capacity(n);
    for i in 0..n {
        let a = resolved[i];
        let b = resolved[(i + 1) % n];
        if let Some(pt) = a.intersect(b) {
            verts.push(pt);
        } else {
            errors.push(format!(
                "face '{}' loop does not close: lines '{}' and '{}' do not meet",
                face.id, a.id, b.id
            ));
            return None;
        }
    }

    for i in 0..n {
        if verts[i].distance(verts[(i + 1) % n]) <= MIN_EDGE_PX {
            errors.push(format!("face '{}' loop has a collapsed edge", face.id));
            return None;
        }
    }
    if polygon_area(&verts) <= MIN_AREA_PX2 {
        errors.push(format!(
            "face '{}' loop has zero area or collinear corners",
            face.id
        ));
        return None;
    }
    if self_intersects(&verts) {
        errors.push(format!("face '{}' loop self-intersects", face.id));
        return None;
    }
    Some(verts)
}

fn check_sibling_overlaps(
    parent: Option<&str>,
    siblings: &[(&str, Vec<Vec2>)],
    errors: &mut Vec<String>,
) {
    let parent_desc = parent.map_or_else(|| "root".to_string(), |p| format!("'{p}'"));
    for i in 0..siblings.len() {
        for j in (i + 1)..siblings.len() {
            let (id_a, poly_a) = &siblings[i];
            let (id_b, poly_b) = &siblings[j];
            let overlap = polygon_intersection_area(poly_a, poly_b);
            let smaller = polygon_area(poly_a).min(polygon_area(poly_b));
            if overlap > OVERLAP_PX2.max(SLIVER * smaller) {
                errors.push(format!(
                    "sibling faces '{id_a}' and '{id_b}' under {parent_desc} overlap by {overlap:.1} px^2"
                ));
            }
        }
    }
}

pub(super) fn self_intersects(verts: &[Vec2]) -> bool {
    let n = verts.len();
    for i in 0..n {
        let a0 = verts[i];
        let a1 = verts[(i + 1) % n];
        for j in (i + 2)..n {
            if i == 0 && j + 1 == n {
                continue;
            }
            if segments_intersect(a0, a1, verts[j], verts[(j + 1) % n]).is_some() {
                return true;
            }
        }
    }
    false
}

pub(super) fn segments_intersect(a0: Vec2, a1: Vec2, b0: Vec2, b1: Vec2) -> Option<Vec2> {
    let r = a1 - a0;
    let s = b1 - b0;
    let den = r.cross(s);
    if den.abs() < 1e-10 {
        return None;
    }
    let qmp = b0 - a0;
    let t = qmp.cross(s) / den;
    let u = qmp.cross(r) / den;
    ((0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u)).then(|| a0 + r * t)
}

fn bbox(poly: &[Vec2]) -> (Vec2, Vec2) {
    let mut lo = Vec2::new(f64::INFINITY, f64::INFINITY);
    let mut hi = Vec2::new(f64::NEG_INFINITY, f64::NEG_INFINITY);
    for p in poly {
        lo.x = lo.x.min(p.x);
        lo.y = lo.y.min(p.y);
        hi.x = hi.x.max(p.x);
        hi.y = hi.y.max(p.y);
    }
    (lo, hi)
}

/// Exact area of intersection between two simple polygons via slab scanline integration.
#[must_use]
pub(crate) fn polygon_intersection_area(a: &[Vec2], b: &[Vec2]) -> f64 {
    if a.len() < 3 || b.len() < 3 {
        return 0.0;
    }
    let (alo, ahi) = bbox(a);
    let (blo, bhi) = bbox(b);
    if ahi.x <= blo.x + 1e-6
        || bhi.x <= alo.x + 1e-6
        || ahi.y <= blo.y + 1e-6
        || bhi.y <= alo.y + 1e-6
    {
        return 0.0;
    }
    let y_lo = alo.y.max(blo.y);
    let y_hi = ahi.y.min(bhi.y);
    if y_hi <= y_lo + 1e-7 {
        return 0.0;
    }

    let mut ys = Vec::with_capacity(a.len() + b.len() + 8);
    for p in a.iter().chain(b.iter()) {
        ys.push(p.y.clamp(y_lo, y_hi));
    }
    for i in 0..a.len() {
        let a0 = a[i];
        let a1 = a[(i + 1) % a.len()];
        for j in 0..b.len() {
            if let Some(hit) = segments_intersect(a0, a1, b[j], b[(j + 1) % b.len()]) {
                ys.push(hit.y.clamp(y_lo, y_hi));
            }
        }
    }
    ys.sort_by(f64::total_cmp);
    ys.dedup_by(|x, y| (*x - *y).abs() < 1e-9);

    let mut total = 0.0;
    for pair in ys.windows(2) {
        let dy = pair[1] - pair[0];
        if dy <= 1e-7 {
            continue;
        }
        let y_mid = 0.5 * (pair[0] + pair[1]);
        let ia = scan_intervals(a, y_mid);
        let ib = scan_intervals(b, y_mid);
        total += interval_overlap(&ia, &ib) * dy;
    }
    total
}

fn scan_intervals(poly: &[Vec2], y: f64) -> Vec<(f64, f64)> {
    let mut xs = Vec::new();
    for i in 0..poly.len() {
        let p = poly[i];
        let q = poly[(i + 1) % poly.len()];
        if (p.y <= y && q.y > y) || (q.y <= y && p.y > y) {
            let x = p.x + (y - p.y) * (q.x - p.x) / (q.y - p.y);
            xs.push(x);
        }
    }
    xs.sort_by(f64::total_cmp);
    xs.chunks_exact(2).map(|c| (c[0], c[1])).collect()
}

fn interval_overlap(a: &[(f64, f64)], b: &[(f64, f64)]) -> f64 {
    let (mut i, mut j) = (0usize, 0usize);
    let mut sum = 0.0;
    while i < a.len() && j < b.len() {
        let lo = a[i].0.max(b[j].0);
        let hi = a[i].1.min(b[j].1);
        if hi > lo {
            sum += hi - lo;
        }
        if a[i].1 < b[j].1 {
            i += 1;
        } else {
            j += 1;
        }
    }
    sum
}
