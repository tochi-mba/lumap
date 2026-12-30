//! Picks up to ten worth-having non-overlapping surfaces from a [`RoomModel`] and records
//! plain-English reasons for every face placed under "More found".
//!
//! All tuning numbers live in [`ChoiceTuning`] so they can be calibrated on the bench rather than
//! scattered across heuristics.

use super::model::{RoomFace, RoomModel};
use crate::features::polygon_area;
use lumap_core::geom::Vec2;
use std::collections::{HashMap, HashSet};

/// Plain-English sentence shown when no surface is worth lighting.
pub const NOTHING_WORTH_LIGHTING: &str = "lumap found nothing worth lighting here.";

/// Relative kind weights used in the worth formula (`sqrt(area) * light * focus * seen * kind`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KindWeights {
    /// Door, panel, frame, box face, screen, lamp, or plain wall.
    pub named: f64,
    /// Unclassified or generic shape.
    pub unknown: f64,
    /// Small clutter or background detail.
    pub clutter: f64,
}

impl Default for KindWeights {
    fn default() -> Self {
        Self {
            named: 1.0,
            unknown: 0.5,
            clutter: 0.2,
        }
    }
}

/// Tunable selection table kept in one place for bench calibration.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChoiceTuning {
    /// Minimum shorter side length in projector pixels.
    pub min_short_side_px: f64,
    /// Maximum allowed projector stretch ratio (defaults to [`crate::square::SHALLOW`]).
    pub max_stretch: f64,
    /// Maximum share of lit area for non-wall faces.
    pub max_light_share: f64,
    /// Maximum share of a non-wall face's outline sitting on the projector frame.
    pub max_frame_edge_share: f64,
    /// `IoU` overlap threshold above which same-plane faces count as near doubles.
    pub double_overlap_iou: f64,
    /// Hard cap on chosen surfaces shown by default.
    pub max_chosen: usize,
    /// Minimum worth fraction relative to the best surface before stopping.
    pub min_relative_worth: f64,
    /// Minimum picture-area share for twin child panels to replace their parent door.
    pub twin_panel_min_share: f64,
    /// Corner movement (camera px) above which stability drops one grade of sure.
    pub shaky_corner_px: f64,
    /// Kind multiplier weights.
    pub kind_weights: KindWeights,
}

impl Default for ChoiceTuning {
    fn default() -> Self {
        Self {
            min_short_side_px: 60.0,
            max_stretch: crate::square::SHALLOW,
            max_light_share: 0.95,
            max_frame_edge_share: 0.50,
            double_overlap_iou: 0.80,
            max_chosen: 10,
            min_relative_worth: 0.20,
            twin_panel_min_share: 0.015,
            shaky_corner_px: 2.0,
            kind_weights: KindWeights::default(),
        }
    }
}

/// Plain-English reason a face was kept under "More found" instead of the default ten.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LeftOutWhy {
    /// Shorter side was under 60 projector pixels.
    TooSmall,
    /// Projection stretch exceeded the shallow limit.
    TooSlanted,
    /// Non-wall face covered over 95% of the lit area.
    AlmostWholePicture,
    /// Over half of a non-wall face's outline ran along the projector frame.
    MostlyFrameEdge,
    /// Marked keep-dark (becomes a cutout, not a surface).
    KeepDarkCutout,
    /// Near-duplicate of a stronger face kept as rival.
    DuplicateOf(String),
    /// Worth dropped below one fifth of the top surface.
    BelowWorthBar,
    /// Beyond the top ten chosen surfaces.
    OverTenCap,
    /// Replaced by twin child panels inside a door.
    SplitIntoPanels,
}

impl LeftOutWhy {
    /// Plain-English tooltip shown beside the face row.
    #[must_use]
    pub fn plain(&self) -> &'static str {
        match self {
            Self::TooSmall => "Too small to light",
            Self::TooSlanted => "Too slanted",
            Self::AlmostWholePicture => "Almost the whole picture",
            Self::MostlyFrameEdge => "Mostly the edge of the projector's light",
            Self::KeepDarkCutout => "Kept dark as a cut-out",
            Self::DuplicateOf(_) => "Very close to another surface",
            Self::BelowWorthBar => "Adds little to the room",
            Self::OverTenCap => "More than ten surfaces found",
            Self::SplitIntoPanels => "Shown as separate panels",
        }
    }
}

/// Per-face measurement signals from the scan fed into [`choose_surfaces`].
#[derive(Debug, Clone, PartialEq)]
pub struct FaceSignals {
    /// Identifier matching [`RoomFace::id`].
    pub face_id: String,
    /// Relative brightness gain under white (`white - black`).
    pub light_gain: f64,
    /// Focus quality (`0.0..=1.0`).
    pub focus: f64,
    /// Share of outline backed by real photo edges (`0.0..=1.0`).
    pub seen: f64,
    /// Projection stretch ratio relative to the main wall (`>= 1.0`).
    pub stretch: f64,
    /// Share of outline touching the projector frame (`0.0..=1.0`).
    pub frame_edge_share: f64,
    /// Maximum corner movement under half-sample / threshold refit (camera px).
    pub corner_shake_px: f64,
    /// True when marked keep-dark (cutout only).
    pub keep_dark: bool,
}

impl Default for FaceSignals {
    fn default() -> Self {
        Self {
            face_id: String::new(),
            light_gain: 100.0,
            focus: 1.0,
            seen: 1.0,
            stretch: 1.0,
            frame_edge_share: 0.0,
            corner_shake_px: 0.0,
            keep_dark: false,
        }
    }
}

/// A face selected in the default ten list.
#[derive(Debug, Clone, PartialEq)]
pub struct ChosenFace {
    /// Face identifier.
    pub face_id: String,
    /// Human-readable name.
    pub name: String,
    /// Face kind (`"door"`, `"panel"`, `"wall"`, ...).
    pub kind: String,
    /// Computed worth score (internal ordering only, never shown on screen).
    pub worth: f64,
    /// Confidence after stability downgrade when corners shook.
    pub adjusted_sure: f64,
    /// Runner-up near-duplicate id kept for "the other edge".
    pub rival_id: Option<String>,
    /// True when this face has twin child panels it can split into.
    pub can_split: bool,
    /// Parent door id when panels replaced their door (for one-tap Join).
    pub can_join_into: Option<String>,
}

/// A face kept under "More found" with its plain reason.
#[derive(Debug, Clone, PartialEq)]
pub struct MoreFace {
    /// Face identifier.
    pub face_id: String,
    /// Human-readable name.
    pub name: String,
    /// Face kind.
    pub kind: String,
    /// Structured reason.
    pub why: LeftOutWhy,
    /// Plain-English phrase.
    pub plain_reason: String,
    /// Internal worth score.
    pub worth: f64,
}

/// Output of [`choose_surfaces`].
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ChoiceResult {
    /// Up to 10 chosen surfaces in descending worth order.
    pub chosen: Vec<ChosenFace>,
    /// Remaining faces held under "More found".
    pub more: Vec<MoreFace>,
}

impl ChoiceResult {
    /// Plain headline when no surfaces were worth lighting, or `"More found (N)"` label.
    #[must_use]
    pub fn headline(&self) -> String {
        if self.chosen.is_empty() {
            NOTHING_WORTH_LIGHTING.into()
        } else {
            format!("{} worth lighting", self.chosen.len())
        }
    }
}

struct Candidate {
    face: RoomFace,
    poly: Vec<Vec2>,
    worth: f64,
    adjusted_sure: f64,
    rival_id: Option<String>,
}

fn kind_weight(kind: &str, w: KindWeights) -> f64 {
    match kind {
        "door" | "panel" | "frame" | "box" | "screen" | "lamp" | "wall" | "shelf" | "inset" => {
            w.named
        }
        "clutter" | "shadow" | "glare" => w.clutter,
        _ => w.unknown,
    }
}

fn bbox_of(poly: &[Vec2]) -> (f64, f64, f64, f64) {
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for p in poly {
        x0 = x0.min(p.x);
        y0 = y0.min(p.y);
        x1 = x1.max(p.x);
        y1 = y1.max(p.y);
    }
    (x0, y0, x1, y1)
}

fn short_side(poly: &[Vec2]) -> f64 {
    let (x0, y0, x1, y1) = bbox_of(poly);
    (x1 - x0).min(y1 - y0).max(0.0)
}

fn bbox_iou(a: &[Vec2], b: &[Vec2]) -> f64 {
    let (ax0, ay0, ax1, ay1) = bbox_of(a);
    let (bx0, by0, bx1, by1) = bbox_of(b);
    let ix = (ax1.min(bx1) - ax0.max(bx0)).max(0.0);
    let iy = (ay1.min(by1) - ay0.max(by0)).max(0.0);
    let inter = ix * iy;
    let aa = (ax1 - ax0).max(0.0) * (ay1 - ay0).max(0.0);
    let ab = (bx1 - bx0).max(0.0) * (by1 - by0).max(0.0);
    let union = (aa + ab - inter).max(1e-6);
    inter / union
}

fn covered_share(subject: &[Vec2], other: &[Vec2]) -> f64 {
    let area = polygon_area(subject);
    if area <= 1e-6 {
        return 0.0;
    }
    let iou = bbox_iou(subject, other);
    let other_area = polygon_area(other);
    let inter_est = iou * (area + other_area) / (1.0 + iou);
    (inter_est / area).clamp(0.0, 1.0)
}

fn push_more(more: &mut Vec<MoreFace>, face: &RoomFace, why: LeftOutWhy, worth: f64) {
    more.push(MoreFace {
        face_id: face.id.clone(),
        name: face.name.clone(),
        kind: face.kind.clone(),
        plain_reason: why.plain().into(),
        why,
        worth,
    });
}

fn dedup_same_plane(
    alive: &mut Vec<Candidate>,
    more: &mut Vec<MoreFace>,
    iou_limit: f64,
) -> Vec<Candidate> {
    alive.sort_by(|a, b| {
        b.adjusted_sure
            .total_cmp(&a.adjusted_sure)
            .then_with(|| b.worth.total_cmp(&a.worth))
    });
    let mut dropped = HashSet::new();
    for i in 0..alive.len() {
        if dropped.contains(&i) {
            continue;
        }
        for j in (i + 1)..alive.len() {
            if dropped.contains(&j) || alive[i].face.plane != alive[j].face.plane {
                continue;
            }
            if bbox_iou(&alive[i].poly, &alive[j].poly) >= iou_limit {
                if alive[i].rival_id.is_none() {
                    alive[i].rival_id = Some(alive[j].face.id.clone());
                }
                dropped.insert(j);
                push_more(
                    more,
                    &alive[j].face,
                    LeftOutWhy::DuplicateOf(alive[i].face.id.clone()),
                    alive[j].worth,
                );
            }
        }
    }
    alive
        .drain(..)
        .enumerate()
        .filter(|(idx, _)| !dropped.contains(idx))
        .map(|(_, c)| c)
        .collect()
}

/// Scores, deduplicates, and selects up to `tuning.max_chosen` surfaces from `model`.
#[must_use]
pub fn choose_surfaces(
    model: &RoomModel,
    signals: &[FaceSignals],
    proj_w: u32,
    proj_h: u32,
    lit_area_px: f64,
    tuning: &ChoiceTuning,
) -> ChoiceResult {
    if model.face.is_empty() {
        return ChoiceResult::default();
    }
    let sig_map: HashMap<&str, &FaceSignals> =
        signals.iter().map(|s| (s.face_id.as_str(), s)).collect();
    let max_light = signals
        .iter()
        .map(|s| s.light_gain.max(0.0))
        .fold(1.0_f64, f64::max);
    let pic_area = (f64::from(proj_w.max(1)) * f64::from(proj_h.max(1))).max(1.0);
    let lit = if lit_area_px > 0.0 {
        lit_area_px
    } else {
        pic_area
    };
    let mut more = Vec::new();
    let mut alive: Vec<Candidate> = Vec::new();
    for face in &model.face {
        let poly = model
            .face_polygon(face)
            .unwrap_or_else(|| face.frame.map(|[x, y]| Vec2::new(x, y)).to_vec());
        let area = polygon_area(&poly);
        let sig = sig_map.get(face.id.as_str()).copied();
        let is_wall = face.kind == "wall";
        let stretch = sig.map_or(1.0, |s| s.stretch);
        let frame_share = sig.map_or(0.0, |s| s.frame_edge_share);
        let keep_dark = sig.is_some_and(|s| s.keep_dark);
        let reject = if keep_dark {
            Some(LeftOutWhy::KeepDarkCutout)
        } else if short_side(&poly) < tuning.min_short_side_px {
            Some(LeftOutWhy::TooSmall)
        } else if stretch > tuning.max_stretch {
            Some(LeftOutWhy::TooSlanted)
        } else if !is_wall && area > lit * tuning.max_light_share {
            Some(LeftOutWhy::AlmostWholePicture)
        } else if !is_wall && frame_share > tuning.max_frame_edge_share {
            Some(LeftOutWhy::MostlyFrameEdge)
        } else {
            None
        };
        if let Some(why) = reject {
            push_more(&mut more, face, why, 0.0);
            continue;
        }
        let light = sig.map_or(1.0, |s| (s.light_gain.max(0.0) / max_light).clamp(0.0, 1.0));
        let focus = sig.map_or(1.0, |s| s.focus.clamp(0.0, 1.0));
        let seen = sig.map_or(1.0, |s| s.seen.clamp(0.0, 1.0));
        let kw = kind_weight(&face.kind, tuning.kind_weights);
        let worth = area.sqrt() * light * focus * seen * kw;
        let shake = sig.map_or(0.0, |s| s.corner_shake_px);
        let adjusted_sure = if shake > tuning.shaky_corner_px {
            (face.sure - 0.25).max(0.0)
        } else {
            face.sure
        };
        alive.push(Candidate {
            face: face.clone(),
            poly,
            worth,
            adjusted_sure,
            rival_id: None,
        });
    }
    let mut pool = dedup_same_plane(&mut alive, &mut more, tuning.double_overlap_iou);
    pool.sort_by(|a, b| b.worth.total_cmp(&a.worth));
    let first_worth = pool.first().map_or(0.0, |c| c.worth);
    let mut chosen: Vec<ChosenFace> = Vec::new();
    let mut picked_polys: Vec<(String, Vec<Vec2>)> = Vec::new();
    for cand in pool {
        if chosen.len() >= tuning.max_chosen {
            push_more(&mut more, &cand.face, LeftOutWhy::OverTenCap, cand.worth);
            continue;
        }
        let mut cov = 0.0_f64;
        for (pid, ppoly) in &picked_polys {
            if cand.face.parent.as_deref() == Some(pid.as_str()) {
                continue;
            }
            cov = cov.max(covered_share(&cand.poly, ppoly));
        }
        let eff_worth = cand.worth * (1.0 - cov);
        if !chosen.is_empty() && eff_worth < first_worth * tuning.min_relative_worth {
            push_more(&mut more, &cand.face, LeftOutWhy::BelowWorthBar, eff_worth);
            continue;
        }
        picked_polys.push((cand.face.id.clone(), cand.poly));
        chosen.push(ChosenFace {
            face_id: cand.face.id,
            name: cand.face.name,
            kind: cand.face.kind,
            worth: eff_worth,
            adjusted_sure: cand.adjusted_sure,
            rival_id: cand.rival_id,
            can_split: false,
            can_join_into: None,
        });
    }
    apply_door_panel_rule(model, pic_area, tuning, &mut chosen, &mut more);
    ChoiceResult { chosen, more }
}

fn apply_door_panel_rule(
    model: &RoomModel,
    pic_area: f64,
    tuning: &ChoiceTuning,
    chosen: &mut Vec<ChosenFace>,
    more: &mut Vec<MoreFace>,
) {
    let min_panel_area = pic_area * tuning.twin_panel_min_share;
    let doors: Vec<String> = chosen
        .iter()
        .filter(|c| c.kind == "door")
        .map(|c| c.face_id.clone())
        .collect();
    for door_id in doors {
        let panels: Vec<&RoomFace> = model
            .face
            .iter()
            .filter(|f| {
                f.parent.as_deref() == Some(door_id.as_str())
                    && model
                        .face_polygon(f)
                        .is_some_and(|p| polygon_area(&p) >= min_panel_area)
            })
            .collect();
        if panels.len() < 2 {
            continue;
        }
        let panel_ids: HashSet<&str> = panels.iter().map(|p| p.id.as_str()).collect();
        for c in chosen.iter_mut() {
            if panel_ids.contains(c.face_id.as_str()) {
                c.can_join_into = Some(door_id.clone());
            }
        }
        if let Some(pos) = chosen.iter().position(|c| c.face_id == door_id) {
            let removed = chosen.remove(pos);
            if let Some(door_face) = model.face(&door_id) {
                push_more(more, door_face, LeftOutWhy::SplitIntoPanels, removed.worth);
            }
        }
    }
}

#[cfg(test)]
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
    fn picks_up_to_ten_filters_bad_faces_and_records_rival() {
        let mut cands = Vec::new();
        for i in 0..12 {
            let x = f64::from(i % 4) * 140.0 + 10.0;
            let y = f64::from(i / 4) * 110.0 + 10.0;
            cands.push(rect(
                &format!("f{i}"),
                x,
                y,
                x + 100.0,
                y + 90.0,
                "box",
                0.9,
            ));
        }
        cands.push(rect("tiny", 600.0, 10.0, 625.0, 35.0, "box", 0.9));
        cands.push(rect("slanted", 600.0, 60.0, 700.0, 160.0, "box", 0.9));
        let model = build_model("s", None, cands);
        let sigs = vec![
            FaceSignals {
                face_id: "slanted".into(),
                stretch: 9.0,
                ..Default::default()
            },
            FaceSignals {
                face_id: "f0".into(),
                corner_shake_px: 3.0,
                ..Default::default()
            },
        ];
        let res = choose_surfaces(
            &model,
            &sigs,
            1280,
            720,
            900_000.0,
            &ChoiceTuning::default(),
        );
        assert!(res.chosen.len() <= 10);
        assert!(res
            .more
            .iter()
            .any(|m| m.face_id == "tiny" && m.plain_reason == "Too small to light"));
        assert!(res
            .more
            .iter()
            .any(|m| m.face_id == "slanted" && m.plain_reason == "Too slanted"));
        if let Some(f0) = res.chosen.iter().find(|c| c.face_id == "f0") {
            assert!(f0.adjusted_sure < 0.7);
        }
    }

    #[test]
    #[allow(
        clippy::unwrap_used,
        reason = "The fixture requires this detection to succeed."
    )]
    fn door_with_two_twin_panels_splits_and_empty_model_has_plain_message() {
        let model = build_model(
            "s",
            None,
            vec![
                rect("door", 20.0, 20.0, 220.0, 340.0, "door", 0.95),
                rect("top", 40.0, 40.0, 200.0, 170.0, "panel", 0.9),
                rect("bot", 40.0, 190.0, 200.0, 320.0, "panel", 0.9),
            ],
        );
        let res = choose_surfaces(&model, &[], 640, 360, 230_400.0, &ChoiceTuning::default());
        assert!(res.chosen.iter().all(|c| c.face_id != "door"));
        let top = res.chosen.iter().find(|c| c.face_id == "top").unwrap();
        assert_eq!(top.can_join_into.as_deref(), Some("door"));
        assert!(res
            .more
            .iter()
            .any(|m| m.face_id == "door" && m.why == LeftOutWhy::SplitIntoPanels));

        let empty = choose_surfaces(
            &RoomModel::new("empty"),
            &[],
            640,
            360,
            0.0,
            &ChoiceTuning::default(),
        );
        assert_eq!(empty.headline(), NOTHING_WORTH_LIGHTING);
    }
}
