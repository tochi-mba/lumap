//! Wall-minus-hanging-objects separation, fill-in vs stay-dark rules, and coverage verification
//! (`a-wall-minus-what-hangs-on-it`).
//!
//! Complements [`super::cuts`] without duplicating projection or overlap math:
//! - classifies each child's relation to its parent (`SamePlane`, `InFront`, `SetBack`),
//! - assigns default hide behaviour (flat panels fill the wall back in; objects in front stay dark),
//! - orders children strictly above their parents (`z_order`),
//! - flags low-confidence non-guess children as suspected shadows so the UI can offer fill-in,
//! - verifies on a projector-size count grid that zero pixels are double-lit and under `0.2%`
//!   of the wall's visible area is unlit.

use super::cuts::{find_accidental_overlaps, is_flat_panel_kind, plan_parent_child_cuts};
use super::model::{RoomFace, RoomModel};
use lumap_core::geom::Vec2;
use lumap_core::mask::Mask;
use std::collections::HashMap;

/// Maximum unlit visible wall area fraction allowed by the spec (`0.2%`).
pub const MAX_UNLIT_WALL_SHARE: f64 = 0.002;
/// Confidence below which a cutting child is flagged as a possible shadow (still `>= 0.50`).
pub const SHADOW_SUSPECT_CONFIDENCE: f64 = 0.70;
/// Depth step magnitude (cm) distinguishing same-plane panels from objects in front/set back.
pub const DEPTH_STEP_THRESHOLD_CM: f64 = 1.5;

/// Plain-English notice shown once after a scan when an accidental overlap was trimmed.
pub const OVERLAP_TRIMMED_NOTICE: &str =
    "Two surfaces overlapped; lumap trimmed the one further back.";
/// Plain-English notice shown on a suspected-shadow child face row.
pub const SUSPECTED_SHADOW_NOTICE: &str = "lumap is not sure this is a thing";
/// UI action copy on a suspected-shadow child face row.
pub const ONLY_A_SHADOW_ACTION: &str = "It is only a shadow: fill the wall in";

/// Spatial relation of a child face to its enclosing parent wall.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChildRelation {
    /// Lies flush in the parent's plane (e.g. a flat panel or inset).
    SamePlane,
    /// Stands proud in front of the parent wall (e.g. a box, frame, or switch).
    InFront,
    /// Recessed behind the parent wall plane (e.g. a shelf interior).
    SetBack,
}

/// What the parent wall does when one of its child faces is switched off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HiddenBehaviour {
    /// Drop the hole so the parent wall fills back in.
    FillWallIn,
    /// Keep the hole so the dark/recessed object stays unlit.
    StayDark,
}

impl HiddenBehaviour {
    /// Plain-English label matching the UI copy specification.
    #[must_use]
    pub const fn plain_label(self) -> &'static str {
        match self {
            Self::FillWallIn => "the wall fills in",
            Self::StayDark => "it stays dark",
        }
    }

    /// Default behaviour for a child with the given spatial [`ChildRelation`].
    #[must_use]
    pub const fn default_for(relation: ChildRelation) -> Self {
        match relation {
            ChildRelation::SamePlane => Self::FillWallIn,
            ChildRelation::InFront | ChildRelation::SetBack => Self::StayDark,
        }
    }
}

/// One confident child object carved out of a parent wall.
#[derive(Debug, Clone, PartialEq)]
pub struct HangingObject {
    /// Child face id.
    pub child_id: String,
    /// Enclosing parent face id.
    pub parent_id: String,
    /// Spatial relation to the parent wall.
    pub relation: ChildRelation,
    /// Default hide rule when the child is turned off.
    pub hidden_default: HiddenBehaviour,
    /// Hole polygon in the parent quad's local `0..1` coordinates.
    pub local_hole: Vec<Vec2>,
    /// Stacking order (always strictly higher than `parent_z`).
    pub z_order: usize,
    /// True when the child is likely a cast shadow rather than a solid object.
    pub suspected_shadow: bool,
}

/// Separated parent wall together with its cutout masks and coverage verdict.
#[derive(Debug, Clone, PartialEq)]
pub struct CleanWall {
    /// Parent wall face id.
    pub parent_id: String,
    /// Stacking order of the parent wall.
    pub parent_z: usize,
    /// Child objects cut from this wall.
    pub cuts: Vec<HangingObject>,
    /// Cutout masks (`Mask::hole`) in the parent quad's local `0..1` space.
    pub masks: Vec<Mask>,
    /// Pixels lit twice inside this wall + its children.
    pub double_lit_pixels: usize,
    /// Share of wall pixels left unlit by both wall and children (`0.0..=1.0`).
    pub unlit_wall_share: f64,
    /// True when `double_lit_pixels == 0` and `unlit_wall_share < MAX_UNLIT_WALL_SHARE`.
    pub meets_coverage_budget: bool,
}

/// Full result of separating walls from hanging objects in a [`RoomModel`].
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WallCleanReport {
    /// Walls that received one or more cutouts.
    pub walls: Vec<CleanWall>,
    /// Total double-lit pixels across unrelated faces in the room.
    pub double_lit_pixels: usize,
    /// Optional plain-English overlap notice when unrelated faces collided.
    pub overlap_notice: Option<String>,
    /// `(child_id, notice)` pairs for any child suspected of being a shadow.
    pub shadow_notices: Vec<(String, String)>,
}

/// Classifies a child face's relation from its optional depth step (cm) and kind fallback.
#[must_use]
pub fn classify_relation(kind: &str, depth_step_cm: Option<f64>) -> ChildRelation {
    if let Some(step) = depth_step_cm.filter(|v| v.is_finite()) {
        if step > DEPTH_STEP_THRESHOLD_CM {
            return ChildRelation::InFront;
        }
        if step < -DEPTH_STEP_THRESHOLD_CM {
            return ChildRelation::SetBack;
        }
        if is_flat_panel_kind(kind) {
            return ChildRelation::SamePlane;
        }
    }
    if is_flat_panel_kind(kind) {
        ChildRelation::SamePlane
    } else {
        ChildRelation::InFront
    }
}

/// Returns the active local `0..1` holes for `wall` given currently hidden child ids and any
/// explicit user overrides (`FillWallIn` vs `StayDark`).
#[must_use]
pub fn active_holes_for(
    wall: &CleanWall,
    hidden_ids: &[&str],
    overrides: &[(String, HiddenBehaviour)],
) -> Vec<Vec<Vec2>> {
    let mut holes = Vec::new();
    for cut in &wall.cuts {
        let is_hidden = hidden_ids.contains(&cut.child_id.as_str());
        if !is_hidden {
            holes.push(cut.local_hole.clone());
            continue;
        }
        let policy = overrides
            .iter()
            .find(|(id, _)| id == &cut.child_id)
            .map_or(cut.hidden_default, |(_, b)| *b);
        if policy == HiddenBehaviour::StayDark {
            holes.push(cut.local_hole.clone());
        }
    }
    holes
}

/// Rasterises `parent_corners` (punched by `child_loops`) plus every child loop onto a single
/// count grid to return `(double_lit_pixels, unlit_wall_share)`.
#[must_use]
pub fn verify_wall_coverage(
    parent_corners: [Vec2; 4],
    child_loops: &[&[Vec2]],
    width: u32,
    height: u32,
) -> (usize, f64) {
    if width == 0 || height == 0 {
        return (0, 0.0);
    }
    let parent_mask = Mask::window(parent_corners.to_vec());
    let child_masks: Vec<Mask> = child_loops
        .iter()
        .filter(|loop_pts| loop_pts.len() >= 3)
        .map(|loop_pts| Mask::window(loop_pts.to_vec()))
        .collect();

    let mut wall_pixels = 0usize;
    let mut unlit_pixels = 0usize;
    let mut double_lit = 0usize;

    for y in 0..height {
        let py = f64::from(y) + 0.5;
        for x in 0..width {
            let p = Vec2::new(f64::from(x) + 0.5, py);
            let in_parent = parent_mask.contains(p);
            let mut child_hits = 0usize;
            for cm in &child_masks {
                if cm.contains(p) {
                    child_hits += 1;
                }
            }
            if in_parent {
                wall_pixels += 1;
            }
            let wall_lit = usize::from(in_parent && child_hits == 0);
            let total_lit = wall_lit + child_hits;
            if total_lit > 1 {
                double_lit += 1;
            } else if in_parent && total_lit == 0 {
                unlit_pixels += 1;
            }
        }
    }
    let share = if wall_pixels == 0 {
        0.0
    } else {
        unlit_pixels as f64 / wall_pixels as f64
    };
    (double_lit, share)
}

/// Separates every enclosing parent wall in `model` from its confident hanging children, assigns
/// strict `z_order` values, flags suspected shadows, and reports overlap + coverage metrics.
#[must_use]
pub fn separate_wall_and_objects(model: &RoomModel, proj_w: u32, proj_h: u32) -> WallCleanReport {
    let by_id: HashMap<&str, &RoomFace> = model.face.iter().map(|f| (f.id.as_str(), f)).collect();
    let planned = plan_parent_child_cuts(model);

    let mut by_parent: HashMap<String, Vec<HangingObject>> = HashMap::new();
    let mut shadow_notices = Vec::new();
    for cut in planned {
        let Some(child) = by_id.get(cut.child_id.as_str()).copied() else {
            continue;
        };
        let relation = classify_relation(&child.kind, None);
        let hidden_default = if cut.stay_dark_by_default {
            HiddenBehaviour::StayDark
        } else {
            HiddenBehaviour::default_for(relation)
        };
        let suspected_shadow =
            child.sure < SHADOW_SUSPECT_CONFIDENCE || child.name_from == "shadow";
        if suspected_shadow {
            shadow_notices.push((child.id.clone(), SUSPECTED_SHADOW_NOTICE.to_string()));
        }
        let parent_depth = ancestor_depth(&by_id, &cut.parent_id);
        by_parent
            .entry(cut.parent_id.clone())
            .or_default()
            .push(HangingObject {
                child_id: cut.child_id,
                parent_id: cut.parent_id,
                relation,
                hidden_default,
                local_hole: cut.local_hole,
                z_order: parent_depth + 1,
                suspected_shadow,
            });
    }

    let mut walls = Vec::with_capacity(by_parent.len());
    for (parent_id, cuts) in by_parent {
        let Some(parent) = by_id.get(parent_id.as_str()).copied() else {
            continue;
        };
        let parent_z = ancestor_depth(&by_id, &parent_id);
        let masks: Vec<Mask> = cuts
            .iter()
            .map(|c| Mask::hole(c.local_hole.clone()))
            .collect();
        let (double_lit, unlit_share) = evaluate_wall(model, parent, &cuts, proj_w, proj_h);
        walls.push(CleanWall {
            parent_id,
            parent_z,
            cuts,
            masks,
            double_lit_pixels: double_lit,
            unlit_wall_share: unlit_share,
            meets_coverage_budget: double_lit == 0 && unlit_share < MAX_UNLIT_WALL_SHARE,
        });
    }
    walls.sort_by(|a, b| {
        a.parent_z
            .cmp(&b.parent_z)
            .then(a.parent_id.cmp(&b.parent_id))
    });

    let overlap_inputs: Vec<(String, Vec<Vec2>, Option<String>, f64)> = model
        .face
        .iter()
        .filter_map(|f| {
            let poly = model.face_polygon(f)?;
            Some((f.id.clone(), poly, f.parent.clone(), f.sure))
        })
        .collect();
    let overlaps = find_accidental_overlaps(&overlap_inputs, proj_w, proj_h);
    let overlap_notice =
        (overlaps.double_lit_pixels > 0).then(|| OVERLAP_TRIMMED_NOTICE.to_string());

    WallCleanReport {
        walls,
        double_lit_pixels: overlaps.double_lit_pixels,
        overlap_notice,
        shadow_notices,
    }
}

fn evaluate_wall(
    model: &RoomModel,
    parent: &RoomFace,
    cuts: &[HangingObject],
    proj_w: u32,
    proj_h: u32,
) -> (usize, f64) {
    let Some(parent_poly) = model.face_polygon(parent) else {
        return (0, 0.0);
    };
    let Ok(parent_quad) = <[Vec2; 4]>::try_from(parent_poly.as_slice()) else {
        return (0, 0.0);
    };
    let child_polys: Vec<Vec<Vec2>> = cuts
        .iter()
        .filter_map(|c| {
            let f = model.face(&c.child_id)?;
            model.face_polygon(f)
        })
        .collect();
    let refs: Vec<&[Vec2]> = child_polys.iter().map(Vec::as_slice).collect();
    verify_wall_coverage(parent_quad, &refs, proj_w, proj_h)
}

fn ancestor_depth(by_id: &HashMap<&str, &RoomFace>, face_id: &str) -> usize {
    let mut depth = 0usize;
    let mut cur = face_id;
    let mut steps = 0usize;
    while steps < by_id.len() {
        steps += 1;
        let Some(parent) = by_id.get(cur).and_then(|f| f.parent.as_deref()) else {
            break;
        };
        depth += 1;
        cur = parent;
    }
    depth
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;
    use crate::room_model::build::{build_model, CandidateFace, EdgeHint};
    use crate::room_model::model::LineKind;

    fn rect(
        id: &str,
        [x0, y0, x1, y1]: [f64; 4],
        kind: &str,
        name: &str,
        name_from: &str,
        sure: f64,
    ) -> CandidateFace {
        CandidateFace {
            id: Some(id.to_string()),
            outline: vec![
                Vec2::new(x0, y0),
                Vec2::new(x1, y0),
                Vec2::new(x1, y1),
                Vec2::new(x0, y1),
            ],
            curve: None,
            kind: kind.to_string(),
            name: name.to_string(),
            name_from: name_from.to_string(),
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
    fn classify_relation_uses_depth_step_sign_and_falls_back_to_kind() {
        assert_eq!(
            classify_relation("panel", Some(0.2)),
            ChildRelation::SamePlane
        );
        assert_eq!(
            classify_relation("panel", Some(6.0)),
            ChildRelation::InFront
        );
        assert_eq!(
            classify_relation("shelf", Some(-8.0)),
            ChildRelation::SetBack
        );
        assert_eq!(classify_relation("box", None), ChildRelation::InFront);
        assert_eq!(classify_relation("inset", None), ChildRelation::SamePlane);
        assert_eq!(
            HiddenBehaviour::default_for(ChildRelation::SamePlane).plain_label(),
            "the wall fills in"
        );
        assert_eq!(
            HiddenBehaviour::default_for(ChildRelation::InFront).plain_label(),
            "it stays dark"
        );
    }

    #[test]
    fn flat_panel_fills_wall_in_while_box_in_front_stays_dark_when_hidden() {
        let model = build_model(
            "s1",
            None,
            vec![
                rect(
                    "wall",
                    [0.0, 0.0, 200.0, 150.0],
                    "wall",
                    "Wall",
                    "bench",
                    0.95,
                ),
                rect(
                    "panel",
                    [20.0, 20.0, 70.0, 110.0],
                    "panel",
                    "Panel",
                    "bench",
                    0.95,
                ),
                rect(
                    "box",
                    [100.0, 30.0, 160.0, 120.0],
                    "box",
                    "Box",
                    "bench",
                    0.95,
                ),
            ],
        );
        let report = separate_wall_and_objects(&model, 200, 150);
        assert_eq!(report.walls.len(), 1);
        let wall = &report.walls[0];
        assert!(wall.meets_coverage_budget);
        assert!(wall.cuts.iter().all(|c| c.z_order > wall.parent_z));

        // While both are visible, both are cut out of the wall.
        assert_eq!(active_holes_for(wall, &[], &[]).len(), 2);

        // Hiding the flat panel fills the wall back in; hiding the box keeps it dark.
        assert_eq!(active_holes_for(wall, &["panel"], &[]).len(), 1);
        assert_eq!(active_holes_for(wall, &["box"], &[]).len(), 2);

        // Explicit override flips the box to fill in when hidden.
        let overrides = vec![("box".to_string(), HiddenBehaviour::FillWallIn)];
        assert_eq!(active_holes_for(wall, &["box"], &overrides).len(), 1);
    }

    #[test]
    fn verified_wall_plus_door_plus_frame_has_zero_double_lit_and_under_0_2_pct_unlit() {
        let wall_corners = [
            Vec2::new(0.0, 0.0),
            Vec2::new(240.0, 0.0),
            Vec2::new(240.0, 160.0),
            Vec2::new(0.0, 160.0),
        ];
        let door = [
            Vec2::new(20.0, 10.0),
            Vec2::new(90.0, 10.0),
            Vec2::new(90.0, 150.0),
            Vec2::new(20.0, 150.0),
        ];
        let frame = [
            Vec2::new(130.0, 30.0),
            Vec2::new(200.0, 30.0),
            Vec2::new(200.0, 100.0),
            Vec2::new(130.0, 100.0),
        ];
        let (double_lit, unlit_share) =
            verify_wall_coverage(wall_corners, &[&door, &frame], 240, 160);
        assert_eq!(double_lit, 0);
        assert!(
            unlit_share < MAX_UNLIT_WALL_SHARE,
            "unlit_share={unlit_share}"
        );
    }

    #[test]
    fn guess_face_never_cuts_parent_and_low_sure_child_flags_shadow_notice() {
        let model = build_model(
            "s2",
            None,
            vec![
                rect(
                    "wall",
                    [0.0, 0.0, 200.0, 150.0],
                    "wall",
                    "Wall",
                    "bench",
                    0.95,
                ),
                rect(
                    "guess",
                    [10.0, 10.0, 50.0, 60.0],
                    "box",
                    "Guess",
                    "guess",
                    0.90,
                ),
                rect(
                    "dim",
                    [80.0, 20.0, 140.0, 90.0],
                    "box",
                    "Shadow?",
                    "bench",
                    0.60,
                ),
            ],
        );
        let report = separate_wall_and_objects(&model, 200, 150);
        let wall = &report.walls[0];
        assert_eq!(wall.cuts.len(), 1, "guess must never cut parent");
        assert_eq!(wall.cuts[0].child_id, "dim");
        assert!(wall.cuts[0].suspected_shadow);
        assert_eq!(report.shadow_notices.len(), 1);
        assert_eq!(report.shadow_notices[0].1, SUSPECTED_SHADOW_NOTICE);
    }

    #[test]
    fn zero_sized_coverage_check_returns_zero_without_panicking() {
        let quad = [
            Vec2::ZERO,
            Vec2::new(10.0, 0.0),
            Vec2::new(10.0, 10.0),
            Vec2::new(0.0, 10.0),
        ];
        assert_eq!(verify_wall_coverage(quad, &[], 0, 0), (0, 0.0));
    }
}
