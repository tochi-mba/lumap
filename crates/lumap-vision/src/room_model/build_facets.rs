//! Facet, plane, and suggestion-circle candidate builders split from `build.rs`.

use super::super::build_edges::measure_edge_hints;
use super::super::model::FaceCurve;
use super::super::round::{circle, round_edge_seen};
use super::{
    accept_circle_facet, accept_flat_facet, is_duplicate_candidate, is_solid_shape, CandidateFace,
    EdgeHint, MIN_FACET_FLATNESS,
};
use crate::correspondence::Correspondence;
use crate::facets::{segment_with_planes, FacetSettings, PlaneFit, Planes};
use crate::features::{
    fit_circle, polygon_area, prepared::Prepared, shapes::refine_circle, simplify,
};
use crate::find::{Suggestion, SuggestionKind};
use crate::Rgba;
use lumap_core::geom::{Homography, Mat3, Vec2};

/// Minimum circle radius in projector pixels required to classify a face as a round lamp.
const MIN_CIRCLE_RADIUS_PX: f64 = 10.0;

pub(super) fn add_plane_candidates(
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

pub(super) fn bridge_missed_facets(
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
            Vec2::new(
                (c.x + r * a.cos()).clamp(0.0, pw),
                (c.y + r * a.sin()).clamp(0.0, ph),
            )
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

pub(super) fn classify_suggestion(
    s: &Suggestion,
    pw: f64,
    ph: f64,
    prep: Option<&Prepared>,
    plane_fit: Option<&PlaneFit>,
    edge_hints: &[EdgeHint],
) -> (String, Option<FaceCurve>) {
    let area = polygon_area(&s.points);
    let solid_ok = is_solid_shape(&s.points, area)
        && accept_circle_facet(s.score.clamp(0.0, 1.0), plane_fit, &s.points, edge_hints).is_some();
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
