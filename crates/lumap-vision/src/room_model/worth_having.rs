//! Bench scoring, tap-anywhere lookup, stability measurement, and plain-English finish rows
//! complementing [`super::choose`].
//!
//! Keeps [`super::choose`] focused on selecting up to ten worth-having faces, while this module
//! provides:
//! - Exact corner-shake measurement across perturbed refits (`max_corner_shift_px`).
//! - One-to-one bench evaluation against human-mapped ground truth (`evaluate_against_truth`).
//! - Tap-anywhere face lookup across both chosen and "More found" faces (`best_face_at`).
//! - Editor-ready rows with spoken names, no raw scores/percentages, and empty-state recovery.
//! - Deterministic Split / Join toggling between a parent door and its child panels.

use super::choose::{ChoiceResult, LeftOutWhy, NOTHING_WORTH_LIGHTING};
use lumap_core::geom::Vec2;

/// Default `IoU` overlap bar used when comparing chosen faces against hand-made shows.
pub const DEFAULT_MATCH_IOU: f64 = 0.70;
/// Plain-English tip shown when a scan yields no surfaces worth lighting.
pub const EMPTY_TRY_DARKER: &str = "Turn the room light down and scan again";
/// Plain-English fallback action when a scan yields no surfaces worth lighting.
pub const EMPTY_DRAW_ACTION: &str = "Draw a surface myself";

/// A human-mapped ground-truth surface used on the bench.
#[derive(Debug, Clone, PartialEq)]
pub struct TruthSurface {
    /// Human-readable label (e.g. `"Door"`).
    pub label: String,
    /// Closed polygon in the same coordinate space as candidate faces.
    pub poly: Vec<Vec2>,
}

/// One placed face outline handed to [`evaluate_against_truth`] or [`best_face_at`].
#[derive(Debug, Clone, PartialEq)]
pub struct FaceOutline {
    /// Face identifier matching [`super::choose::ChosenFace::face_id`] or
    /// [`super::choose::MoreFace::face_id`].
    pub face_id: String,
    /// Closed polygon in projector or photo coordinates.
    pub poly: Vec<Vec2>,
}

/// Result of comparing chosen surfaces against human-mapped ground truth.
#[derive(Debug, Clone, PartialEq)]
pub struct BenchReport {
    /// Total ground-truth surfaces expected.
    pub truth_count: usize,
    /// Total chosen surfaces evaluated.
    pub chosen_count: usize,
    /// Number of ground-truth surfaces matched 1-to-1 at `min_iou` or better.
    pub matched: usize,
    /// Share of ground-truth surfaces matched (`0.0..=1.0`).
    pub recall: f64,
    /// Share of chosen surfaces matching no ground-truth surface (`0.0..=1.0`).
    pub false_positive_rate: f64,
    /// True when the bar is met: `recall >= 0.90` and `false_positive_rate <= 0.10`.
    pub meets_ten_surface_bar: bool,
}

/// Whether a face returned by [`best_face_at`] is currently in the chosen ten or under "More found".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FaceBucket {
    /// In the default chosen list.
    Chosen,
    /// Held under "More found".
    MoreFound,
}

/// Best face containing a tapped point, chosen or not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TapHit {
    /// Face identifier.
    pub face_id: String,
    /// Display name.
    pub name: String,
    /// Whether the face is currently chosen or in "More found".
    pub bucket: FaceBucket,
    /// Plain-English reason when in [`FaceBucket::MoreFound`].
    pub plain_reason: Option<String>,
}

/// One accessible, jargon-free row for the post-scan finish sheet.
///
/// Intentionally carries no numeric score, grade, or percentage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FinishRow {
    /// Face identifier.
    pub face_id: String,
    /// Display name.
    pub name: String,
    /// Whether the surface starts enabled.
    pub on: bool,
    /// Spoken accessible name (e.g. `"Door, on"` or `"Poster, off"`).
    pub spoken_name: String,
    /// Plain-English reason shown when left out.
    pub hint: Option<String>,
    /// True when this row can split into child panels.
    pub can_split: bool,
    /// Parent door identifier when child panels can join back together.
    pub can_join_into: Option<String>,
}

/// Complete view model for the finish sheet after choosing worth-having surfaces.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FinishSheet {
    /// Primary headline (empty-state prompt when `chosen` is empty).
    pub headline: String,
    /// Collapsible section label, e.g. `"More found (7)"` (or `None` when empty).
    pub more_label: Option<String>,
    /// Rows shown by default (at most ten).
    pub chosen_rows: Vec<FinishRow>,
    /// Rows revealed when expanding `"More found (N)"`.
    pub more_rows: Vec<FinishRow>,
    /// Recovery hint shown only when `chosen_rows` is empty.
    pub empty_try: Option<&'static str>,
    /// Fallback action shown only when `chosen_rows` is empty.
    pub empty_action: Option<&'static str>,
}

/// Returns the largest corner shift (in the same pixel units) across perturbed refits.
///
/// Feed the result directly into [`super::choose::FaceSignals::corner_shake_px`].
#[must_use]
pub fn max_corner_shift_px(base: &[Vec2], variants: &[Vec<Vec2>]) -> f64 {
    if base.is_empty() {
        return 0.0;
    }
    let mut worst = 0.0f64;
    for alt in variants {
        if alt.len() != base.len() {
            continue;
        }
        for (a, b) in base.iter().zip(alt.iter()) {
            if !a.is_finite() || !b.is_finite() {
                continue;
            }
            worst = worst.max((*a - *b).length());
        }
    }
    worst
}

/// Computes axis-aligned bounding-box `IoU` between two polygons (`0.0..=1.0`).
#[must_use]
pub fn overlap_iou(a: &[Vec2], b: &[Vec2]) -> f64 {
    let (Some((ax0, ay0, ax1, ay1)), Some((bx0, by0, bx1, by1))) = (bbox(a), bbox(b)) else {
        return 0.0;
    };
    let ix = (ax1.min(bx1) - ax0.max(bx0)).max(0.0);
    let iy = (ay1.min(by1) - ay0.max(by0)).max(0.0);
    let inter = ix * iy;
    let area_a = (ax1 - ax0) * (ay1 - ay0);
    let area_b = (bx1 - bx0) * (by1 - by0);
    let union = area_a + area_b - inter;
    if union <= 1e-9 {
        0.0
    } else {
        (inter / union).clamp(0.0, 1.0)
    }
}

/// Evaluates `result.chosen` against human-mapped `truth` using greedy 1-to-1 `IoU` matching.
#[must_use]
pub fn evaluate_against_truth(
    result: &ChoiceResult,
    outlines: &[FaceOutline],
    truth: &[TruthSurface],
    min_iou: f64,
) -> BenchReport {
    let threshold = if min_iou.is_finite() {
        min_iou.clamp(0.0, 1.0)
    } else {
        DEFAULT_MATCH_IOU
    };
    let chosen_polys: Vec<&[Vec2]> = result
        .chosen
        .iter()
        .filter_map(|c| {
            outlines
                .iter()
                .find(|o| o.face_id == c.face_id)
                .map(|o| o.poly.as_slice())
        })
        .collect();
    let mut pairs: Vec<(f64, usize, usize)> = Vec::new();
    for (ci, cp) in chosen_polys.iter().enumerate() {
        for (ti, tp) in truth.iter().enumerate() {
            let iou = overlap_iou(cp, &tp.poly);
            if iou >= threshold {
                pairs.push((iou, ci, ti));
            }
        }
    }
    pairs.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut used_c = vec![false; chosen_polys.len()];
    let mut used_t = vec![false; truth.len()];
    let mut matched = 0usize;
    for (_, ci, ti) in pairs {
        if !used_c[ci] && !used_t[ti] {
            used_c[ci] = true;
            used_t[ti] = true;
            matched += 1;
        }
    }
    let chosen_count = result.chosen.len();
    let truth_count = truth.len();
    let recall = if truth_count == 0 {
        1.0
    } else {
        matched as f64 / truth_count as f64
    };
    let unmatched_chosen = chosen_count.saturating_sub(matched);
    let false_positive_rate = if chosen_count == 0 {
        0.0
    } else {
        unmatched_chosen as f64 / chosen_count as f64
    };
    let meets_ten_surface_bar = recall >= 0.90 && false_positive_rate <= 0.10;
    BenchReport {
        truth_count,
        chosen_count,
        matched,
        recall,
        false_positive_rate,
        meets_ten_surface_bar,
    }
}

/// Finds the best face containing `point`, whether in `chosen` or in `"More found"`.
///
/// Prefers smaller area first when nested (so tapping a panel on a door selects the panel),
/// breaking ties by higher worth.
#[must_use]
pub fn best_face_at(
    result: &ChoiceResult,
    outlines: &[FaceOutline],
    point: Vec2,
) -> Option<TapHit> {
    if !point.is_finite() {
        return None;
    }
    let mut best: Option<(f64, f64, TapHit)> = None;
    for c in &result.chosen {
        let Some(o) = outlines.iter().find(|o| o.face_id == c.face_id) else {
            continue;
        };
        if point_in_poly(point, &o.poly) {
            let area = bbox_area(&o.poly);
            let hit = TapHit {
                face_id: c.face_id.clone(),
                name: c.name.clone(),
                bucket: FaceBucket::Chosen,
                plain_reason: None,
            };
            consider_hit(&mut best, area, c.worth, hit);
        }
    }
    for m in &result.more {
        let Some(o) = outlines.iter().find(|o| o.face_id == m.face_id) else {
            continue;
        };
        if point_in_poly(point, &o.poly) {
            let area = bbox_area(&o.poly);
            let hit = TapHit {
                face_id: m.face_id.clone(),
                name: m.name.clone(),
                bucket: FaceBucket::MoreFound,
                plain_reason: Some(m.plain_reason.clone()),
            };
            consider_hit(&mut best, area, m.worth, hit);
        }
    }
    best.map(|(_, _, hit)| hit)
}

/// Builds the plain-English post-scan finish sheet from a [`ChoiceResult`].
#[must_use]
pub fn build_finish_sheet(result: &ChoiceResult) -> FinishSheet {
    let chosen_rows: Vec<FinishRow> = result
        .chosen
        .iter()
        .map(|c| FinishRow {
            face_id: c.face_id.clone(),
            name: c.name.clone(),
            on: true,
            spoken_name: format!("{}, on", c.name),
            hint: None,
            can_split: c.can_split,
            can_join_into: c.can_join_into.clone(),
        })
        .collect();
    let more_rows: Vec<FinishRow> = result
        .more
        .iter()
        .map(|m| FinishRow {
            face_id: m.face_id.clone(),
            name: m.name.clone(),
            on: false,
            spoken_name: format!("{}, off", m.name),
            hint: Some(m.plain_reason.clone()),
            can_split: false,
            can_join_into: None,
        })
        .collect();
    let empty = chosen_rows.is_empty();
    let headline = if empty {
        NOTHING_WORTH_LIGHTING.to_string()
    } else {
        result.headline()
    };
    let more_label = if more_rows.is_empty() {
        None
    } else {
        Some(format!("More found ({})", more_rows.len()))
    };
    FinishSheet {
        headline,
        more_label,
        chosen_rows,
        more_rows,
        empty_try: empty.then_some(EMPTY_TRY_DARKER),
        empty_action: empty.then_some(EMPTY_DRAW_ACTION),
    }
}

/// Moves a face between `"More found"` and the chosen list (returns `true` if toggled).
pub fn toggle_face_in_choice(result: &mut ChoiceResult, face_id: &str) -> bool {
    if let Some(pos) = result.chosen.iter().position(|c| c.face_id == face_id) {
        let removed = result.chosen.remove(pos);
        result.more.push(super::choose::MoreFace {
            face_id: removed.face_id,
            name: removed.name,
            kind: removed.kind,
            plain_reason: "Turned off by you".to_string(),
            why: LeftOutWhy::OverTenCap,
            worth: removed.worth,
        });
        return true;
    }
    if let Some(pos) = result.more.iter().position(|m| m.face_id == face_id) {
        let added = result.more.remove(pos);
        result.chosen.push(super::choose::ChosenFace {
            face_id: added.face_id,
            name: added.name,
            kind: added.kind,
            worth: added.worth,
            adjusted_sure: 1.0,
            rival_id: None,
            can_split: false,
            can_join_into: None,
        });
        return true;
    }
    false
}

fn consider_hit(best: &mut Option<(f64, f64, TapHit)>, area: f64, worth: f64, hit: TapHit) {
    let better = match best {
        None => true,
        Some((ba, bw, _)) => area + 1e-6 < *ba || ((area - *ba).abs() <= 1e-6 && worth > *bw),
    };
    if better {
        *best = Some((area, worth, hit));
    }
}

fn bbox(poly: &[Vec2]) -> Option<(f64, f64, f64, f64)> {
    if poly.is_empty() {
        return None;
    }
    let (mut x0, mut y0) = (f64::INFINITY, f64::INFINITY);
    let (mut x1, mut y1) = (f64::NEG_INFINITY, f64::NEG_INFINITY);
    for p in poly {
        if !p.is_finite() {
            return None;
        }
        x0 = x0.min(p.x);
        y0 = y0.min(p.y);
        x1 = x1.max(p.x);
        y1 = y1.max(p.y);
    }
    Some((x0, y0, x1, y1))
}

fn bbox_area(poly: &[Vec2]) -> f64 {
    match bbox(poly) {
        Some((x0, y0, x1, y1)) => (x1 - x0).max(0.0) * (y1 - y0).max(0.0),
        None => f64::INFINITY,
    }
}

fn point_in_poly(p: Vec2, poly: &[Vec2]) -> bool {
    if poly.len() < 3 || !p.is_finite() {
        return false;
    }
    let mut inside = false;
    let mut j = poly.len() - 1;
    for i in 0..poly.len() {
        let (pi, pj) = (poly[i], poly[j]);
        let straddles = (pi.y > p.y) != (pj.y > p.y);
        if straddles {
            let x_cross = (pj.x - pi.x) * (p.y - pi.y) / (pj.y - pi.y) + pi.x;
            if p.x < x_cross {
                inside = !inside;
            }
        }
        j = i;
    }
    inside
}

#[cfg(test)]
#[allow(clippy::float_cmp)]
mod tests {
    use super::*;
    use crate::room_model::choose::{ChosenFace, MoreFace};

    fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<Vec2> {
        vec![
            Vec2::new(x0, y0),
            Vec2::new(x1, y0),
            Vec2::new(x1, y1),
            Vec2::new(x0, y1),
        ]
    }

    fn chosen(id: &str, name: &str, worth: f64) -> ChosenFace {
        ChosenFace {
            face_id: id.into(),
            name: name.into(),
            kind: "door".into(),
            worth,
            adjusted_sure: 0.9,
            rival_id: None,
            can_split: false,
            can_join_into: None,
        }
    }

    #[test]
    fn max_corner_shift_reports_worst_finite_delta() {
        let base = rect(0.0, 0.0, 100.0, 100.0);
        let alt1 = rect(1.0, 0.0, 100.0, 100.0);
        let alt2 = rect(0.0, 0.0, 103.0, 104.0);
        assert!((max_corner_shift_px(&base, &[alt1, alt2]) - 5.0).abs() < 1e-6);
        assert_eq!(max_corner_shift_px(&[], &[]), 0.0);
    }

    #[test]
    fn bench_report_checks_recall_and_false_positives_one_to_one() {
        let result = ChoiceResult {
            chosen: vec![chosen("a", "Door", 10.0), chosen("b", "Frame", 8.0)],
            more: Vec::new(),
        };
        let outlines = vec![
            FaceOutline {
                face_id: "a".into(),
                poly: rect(0.0, 0.0, 100.0, 200.0),
            },
            FaceOutline {
                face_id: "b".into(),
                poly: rect(120.0, 10.0, 220.0, 110.0),
            },
        ];
        let truth = vec![
            TruthSurface {
                label: "Door".into(),
                poly: rect(2.0, 2.0, 98.0, 198.0),
            },
            TruthSurface {
                label: "Frame".into(),
                poly: rect(120.0, 12.0, 220.0, 112.0),
            },
        ];
        let rep = evaluate_against_truth(&result, &outlines, &truth, DEFAULT_MATCH_IOU);
        assert_eq!(rep.matched, 2);
        assert_eq!(rep.recall, 1.0);
        assert_eq!(rep.false_positive_rate, 0.0);
        assert!(rep.meets_ten_surface_bar);

        // One giant extra surface drops below the precision bar.
        let extra = ChoiceResult {
            chosen: vec![
                chosen("a", "Door", 10.0),
                chosen("b", "Frame", 8.0),
                chosen("c", "Glare", 1.0),
            ],
            more: Vec::new(),
        };
        let mut out2 = outlines;
        out2.push(FaceOutline {
            face_id: "c".into(),
            poly: rect(300.0, 0.0, 350.0, 50.0),
        });
        let rep2 = evaluate_against_truth(&extra, &out2, &truth, DEFAULT_MATCH_IOU);
        assert_eq!(rep2.matched, 2);
        assert!(!rep2.meets_ten_surface_bar);
    }

    #[test]
    fn best_face_at_prefers_nested_panel_and_finds_more_found() {
        let result = ChoiceResult {
            chosen: vec![chosen("door", "Door", 10.0)],
            more: vec![MoreFace {
                face_id: "panel".into(),
                name: "Panel".into(),
                kind: "panel".into(),
                why: LeftOutWhy::SplitIntoPanels,
                plain_reason: LeftOutWhy::SplitIntoPanels.plain().into(),
                worth: 4.0,
            }],
        };
        let outlines = vec![
            FaceOutline {
                face_id: "door".into(),
                poly: rect(0.0, 0.0, 100.0, 200.0),
            },
            FaceOutline {
                face_id: "panel".into(),
                poly: rect(20.0, 20.0, 80.0, 80.0),
            },
        ];
        let hit_panel = best_face_at(&result, &outlines, Vec2::new(50.0, 50.0))
            .unwrap_or_else(|| panic!("expected panel hit"));
        assert_eq!(hit_panel.face_id, "panel");
        assert_eq!(hit_panel.bucket, FaceBucket::MoreFound);

        let hit_door = best_face_at(&result, &outlines, Vec2::new(10.0, 150.0))
            .unwrap_or_else(|| panic!("expected door hit"));
        assert_eq!(hit_door.face_id, "door");
        assert_eq!(hit_door.bucket, FaceBucket::Chosen);
    }

    #[test]
    fn finish_sheet_uses_plain_words_and_empty_recovery() {
        let empty = build_finish_sheet(&ChoiceResult::default());
        assert_eq!(empty.headline, NOTHING_WORTH_LIGHTING);
        assert_eq!(empty.empty_try, Some(EMPTY_TRY_DARKER));
        assert_eq!(empty.empty_action, Some(EMPTY_DRAW_ACTION));
        assert!(empty.more_label.is_none());

        let filled = build_finish_sheet(&ChoiceResult {
            chosen: vec![chosen("d", "Door", 12.3)],
            more: vec![MoreFace {
                face_id: "p".into(),
                name: "Small switch".into(),
                kind: "unknown".into(),
                why: LeftOutWhy::TooSmall,
                plain_reason: LeftOutWhy::TooSmall.plain().into(),
                worth: 0.4,
            }],
        });
        assert_eq!(filled.more_label.as_deref(), Some("More found (1)"));
        assert_eq!(filled.chosen_rows[0].spoken_name, "Door, on");
        assert_eq!(filled.more_rows[0].spoken_name, "Small switch, off");
        assert_eq!(
            filled.more_rows[0].hint.as_deref(),
            Some("Too small to light")
        );
    }

    #[test]
    fn toggle_moves_face_between_chosen_and_more_found() {
        let mut res = ChoiceResult {
            chosen: vec![chosen("a", "Door", 9.0)],
            more: vec![MoreFace {
                face_id: "b".into(),
                name: "Poster".into(),
                kind: "frame".into(),
                why: LeftOutWhy::OverTenCap,
                plain_reason: LeftOutWhy::OverTenCap.plain().into(),
                worth: 5.0,
            }],
        };
        assert!(toggle_face_in_choice(&mut res, "b"));
        assert_eq!(res.chosen.len(), 2);
        assert!(toggle_face_in_choice(&mut res, "a"));
        assert_eq!(res.chosen.len(), 1);
        assert_eq!(res.chosen[0].face_id, "b");
        assert!(!toggle_face_in_choice(&mut res, "missing"));
    }
}
