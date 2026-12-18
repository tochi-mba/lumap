//! Adaptive room layout graph, clear/playable bounds solver, neighbor topology, and
//! pure multi-surface viewport adaptation helpers for games.

use super::{StageFeature, StageKit, StageSafeMap, StageSurface};
use crate::project::Project;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Maximum normalised gap between surface edges considered adjacent neighbors.
const ADJACENT_GAP_MAX: f32 = 0.16;
/// Minimum perpendicular overlap fraction to count as a side/vertical neighbor.
const MIN_OVERLAP_FRAC: f32 = 0.15;
/// Coarse grid resolution used when carving clear playable rectangles inside a surface.
const CLEAR_GRID: usize = 16;

/// Directed adjacency relationship between two mapped surfaces on the stage.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SurfaceNeighbor {
    /// Source surface id.
    pub from: String,
    /// Neighbor surface id.
    pub to: String,
    /// Direction from `from` to `to`: `"left"`, `"right"`, `"top"`, `"bottom"`, `"floor"`, or `"ceiling"`.
    pub edge: String,
    /// Normalised stage gap between closest edges (`0.0` when touching or overlapping).
    pub gap: f32,
    /// True when the connection crosses projector boundaries or forms an architectural corner.
    pub corner: bool,
}

/// Privacy-safe active room zone summary (Follower / Bed / Desk / Kitchen / camera zone).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StageZoneDescriptor {
    /// Zone identifier (`"desk"`, `"bed"`, `"kitchen"`, etc.).
    pub id: String,
    /// Zone kind (`"desk"`, `"bed"`, `"kitchen"`, `"follower"`, `"camera_zone"`).
    pub kind: String,
    /// Surface ids pinned or active in this zone.
    #[serde(default)]
    pub surfaces: Vec<String>,
    /// Optional normalised `[x, y, width, height]` bounds on the stage.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bounds: Option<[f32; 4]>,
}

/// Full adaptive descriptor for one surface in `stage.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AdaptiveSurfaceDescriptor {
    /// Surface identifier.
    pub id: String,
    /// Effective surface role (`"wall"`, `"door"`, `"floor"`, etc.).
    pub role: String,
    /// Semantic adaptive tags (`"primary_wall"`, `"side_wall"`, `"door"`, `"floor"`, `"table"`, ...).
    #[serde(default)]
    pub role_tags: Vec<String>,
    /// Full `[x, y, width, height]` bounds on the stage.
    pub bounds: [f32; 4],
    /// Clear `[x, y, width, height]` bounds excluding `SafeMap` blur/shadow/clutter/doors.
    pub playable_bounds: [f32; 4],
    /// Normalised `[width, height]` on the stage canvas.
    pub normalized_size: [f32; 2],
    /// Stage canvas pixel `[width, height]` covered by this surface.
    pub pixel_size: [u32; 2],
    /// Optional physical `[width_m, height_m]` dimensions when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub physical_size_m: Option<[f32; 2]>,
    /// Rectified physical aspect ratio (`width / height`).
    pub aspect_ratio: f32,
    /// Immediate neighbor to the left, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left_neighbor: Option<String>,
    /// Immediate neighbor to the right, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub right_neighbor: Option<String>,
    /// Neighbor below / floor plane, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub floor_neighbor: Option<String>,
    /// Neighbor above / ceiling plane, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ceiling_neighbor: Option<String>,
}

/// Precomputed room layout graph and adaptive descriptor exported in `stage.json` v2.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct StageLayoutProfile {
    /// Id of the largest clean mapped wall/surface (`""` when no surface exists).
    pub primary_surface: String,
    /// Surface ids ordered deterministically left-to-right across the stage.
    pub surface_order: Vec<String>,
    /// Adjacent surface pairs where edges come close on the stage.
    pub neighbors: Vec<SurfaceNeighbor>,
    /// Best `[x, y]` stage coordinate for legible HUD text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub best_hud_spot: Option<[f32; 2]>,
    /// True when any surface has role `"door"`.
    pub has_door: bool,
    /// True when any scanned ledge/lip or table/pillar surface is present.
    pub has_ledges: bool,
    /// `"single_wall"` when 0-1 playable walls exist, `"multi_surface"` when 2+ surfaces are mapped.
    pub minimum_viable_room: String,
    /// Overall clear stage `[x, y, width, height]` bounds.
    pub playable_bounds: [f32; 4],
    /// Active privacy-safe zone tags (`"desk"`, `"bed"`, `"kitchen"`, ...).
    pub zone_tags: Vec<String>,
    /// Active room zones (Follower / Bed / Desk / camera zones without private images).
    pub zones: Vec<StageZoneDescriptor>,
    /// Per-surface adaptive descriptors with dimensions, clear bounds, tags, and neighbors.
    pub surface_descriptors: Vec<AdaptiveSurfaceDescriptor>,
}

impl Default for StageLayoutProfile {
    fn default() -> Self {
        Self {
            primary_surface: String::new(),
            surface_order: Vec::new(),
            neighbors: Vec::new(),
            best_hud_spot: None,
            has_door: false,
            has_ledges: false,
            minimum_viable_room: "single_wall".to_string(),
            playable_bounds: [0.0, 0.0, 1.0, 1.0],
            zone_tags: Vec::new(),
            zones: Vec::new(),
            surface_descriptors: Vec::new(),
        }
    }
}

/// Public alias for pure game layout solver callers.
pub type StageLayout = StageLayoutProfile;

/// One viewport pane solved by [`adapt_game_viewports`].
#[derive(Debug, Clone, PartialEq)]
pub struct AdaptedViewport {
    /// Target surface id (or `"__virtual_wall"` when `virtual_fallback` is true).
    pub surface_id: String,
    /// Adaptive pane role (`"primary"`, `"aux_left"`, `"aux_right"`, `"floor"`, `"ceiling"`, `"fallback"`).
    pub pane_role: String,
    /// Normalised `[x, y, width, height]` viewport bounds on the stage.
    pub bounds: [f32; 4],
    /// Effective `width / height` aspect ratio of this pane.
    pub aspect_ratio: f32,
    /// True when synthesised because no mapped surfaces were available.
    pub virtual_fallback: bool,
}

/// One collider rectangle produced by [`generate_ledge_colliders`].
#[derive(Debug, Clone, PartialEq)]
pub struct LedgeCollider {
    /// Identifier of the scanned feature, surface, or virtual ledge.
    pub id: String,
    /// Kind (`"ledge"`, `"lip"`, `"table"`, `"pillar"`, `"virtual_ledge"`).
    pub kind: String,
    /// Normalised `[x, y, width, height]` bounds on the stage.
    pub bounds: [f32; 4],
    /// True when synthesised as a single-wall fallback platform.
    pub virtual_fallback: bool,
}

fn rect_overlap_1d(a0: f32, a1: f32, b0: f32, b1: f32) -> f32 {
    (a1.min(b1) - a0.max(b0)).max(0.0)
}

fn point_in_poly(x: f32, y: f32, pts: &[[f32; 2]]) -> bool {
    if pts.len() < 3 {
        return false;
    }
    let mut inside = false;
    let mut j = pts.len() - 1;
    for i in 0..pts.len() {
        let (xi, yi) = (pts[i][0], pts[i][1]);
        let (xj, yj) = (pts[j][0], pts[j][1]);
        let intersect =
            ((yi > y) != (yj > y)) && (x < (xj - xi) * (y - yi) / ((yj - yi) + 1e-12) + xi);
        if intersect {
            inside = !inside;
        }
        j = i;
    }
    inside
}

fn flat_to_pairs(flat: &[f32]) -> Vec<[f32; 2]> {
    flat.chunks_exact(2).map(|c| [c[0], c[1]]).collect()
}

fn safe_map_stage_rect(kit: &StageKit) -> Option<[f32; 4]> {
    let sm = kit.safe_map.as_ref()?;
    let on_out: Vec<[f32; 4]> = kit
        .surfaces
        .iter()
        .filter(|s| s.output_id == sm.output_id)
        .map(|s| s.bounds)
        .collect();
    if on_out.is_empty() {
        return Some([0.0, 0.0, 1.0, 1.0]);
    }
    let u = union_rect(&on_out);
    let (cx, cy) = (u[0] + u[2] * 0.5, u[1] + u[3] * 0.5);
    kit.projectors
        .iter()
        .copied()
        .find(|&[px, py, pw, ph]| cx >= px && cx <= px + pw && cy >= py && cy <= py + ph)
        .or(Some([0.0, 0.0, 1.0, 1.0]))
}

fn cell_is_blocked(
    cx: f32,
    cy: f32,
    surface: &StageSurface,
    safe_map: Option<(&StageSafeMap, [f32; 4])>,
    features: &[StageFeature],
    doors: &[[f32; 4]],
) -> bool {
    for m in &surface.masks {
        if m.subtract && point_in_poly(cx, cy, &m.points) {
            return true;
        }
    }
    for f in features {
        if f.keep_dark && point_in_poly(cx, cy, &flat_to_pairs(&f.outline_flat)) {
            return true;
        }
    }
    if surface.role != "door" {
        for &[dx, dy, dw, dh] in doors {
            if cx >= dx && cx <= dx + dw && cy >= dy && cy <= dy + dh {
                return true;
            }
        }
    }
    if let Some((sm, [px, py, pw, ph])) = safe_map {
        if surface.output_id == sm.output_id
            && sm.width > 0
            && sm.height > 0
            && pw > 1e-4
            && ph > 1e-4
        {
            let lx = ((cx - px) / pw).clamp(0.0, 0.9999);
            let ly = ((cy - py) / ph).clamp(0.0, 0.9999);
            let gx = (lx * sm.width as f32).floor() as usize;
            let gy = (ly * sm.height as f32).floor() as usize;
            let idx =
                gy.min(sm.height as usize - 1) * sm.width as usize + gx.min(sm.width as usize - 1);
            if let Some(cell) = sm.cells.get(idx) {
                if matches!(
                    cell.as_str(),
                    "auto_blur" | "auto_shadow" | "auto_clutter" | "user_dead_zone"
                ) {
                    return true;
                }
            }
        }
    }
    false
}

/// Computes clear/playable `[x, y, width, height]` inside `surface.bounds`, excluding `SafeMap`
/// blur/shadow/clutter/dead-zone cells, `keep_dark` room features, `subtract` masks, and doors.
#[must_use]
pub fn compute_playable_bounds(
    surface: &StageSurface,
    safe_map: Option<&StageSafeMap>,
    features: &[StageFeature],
    doors: &[[f32; 4]],
) -> [f32; 4] {
    compute_playable_bounds_in_rect(
        surface,
        safe_map.map(|sm| (sm, [0.0, 0.0, 1.0, 1.0])),
        features,
        doors,
    )
}

fn compute_playable_bounds_in_rect(
    surface: &StageSurface,
    safe_map: Option<(&StageSafeMap, [f32; 4])>,
    features: &[StageFeature],
    doors: &[[f32; 4]],
) -> [f32; 4] {
    let [bx, by, bw, bh] = surface.bounds;
    if bw <= 1e-4 || bh <= 1e-4 {
        return surface.bounds;
    }
    let mut clear = [[true; CLEAR_GRID]; CLEAR_GRID];
    let mut any_blocked = false;
    for (gy, clear_row) in clear.iter_mut().enumerate() {
        let cy = by + (gy as f32 + 0.5) / CLEAR_GRID as f32 * bh;
        for (gx, cell) in clear_row.iter_mut().enumerate() {
            let cx = bx + (gx as f32 + 0.5) / CLEAR_GRID as f32 * bw;
            if cell_is_blocked(cx, cy, surface, safe_map, features, doors) {
                *cell = false;
                any_blocked = true;
            }
        }
    }
    if !any_blocked {
        return surface.bounds;
    }
    let mut best_area = 0usize;
    let mut best = (0usize, 0usize, CLEAR_GRID, CLEAR_GRID);
    let mut heights = [0usize; CLEAR_GRID];
    for (row, clear_row) in clear.iter().enumerate() {
        for (col, &ok) in clear_row.iter().enumerate() {
            heights[col] = if ok { heights[col] + 1 } else { 0 };
        }
        for c0 in 0..CLEAR_GRID {
            let mut min_h = heights[c0];
            for (offset, &col_h) in heights[c0..].iter().enumerate() {
                min_h = min_h.min(col_h);
                if min_h == 0 {
                    break;
                }
                let area = min_h * (offset + 1);
                if area > best_area {
                    best_area = area;
                    best = (c0, row + 1 - min_h, c0 + offset + 1, row + 1);
                }
            }
        }
    }
    if best_area == 0 {
        return surface.bounds;
    }
    let (c0, r0, c1, r1) = best;
    [
        bx + (c0 as f32 / CLEAR_GRID as f32) * bw,
        by + (r0 as f32 / CLEAR_GRID as f32) * bh,
        ((c1 - c0) as f32 / CLEAR_GRID as f32) * bw,
        ((r1 - r0) as f32 / CLEAR_GRID as f32) * bh,
    ]
}

fn infer_zone_kind(id: &str) -> String {
    let lower = id.to_ascii_lowercase();
    if lower.contains("desk") {
        "desk".to_string()
    } else if lower.contains("bed") {
        "bed".to_string()
    } else if lower.contains("kitchen") {
        "kitchen".to_string()
    } else {
        "follower".to_string()
    }
}

fn collect_zones(project: Option<&Project>) -> (Vec<String>, Vec<StageZoneDescriptor>) {
    let Some(p) = project else {
        return (Vec::new(), Vec::new());
    };
    let mut tags = BTreeSet::new();
    let mut zones = Vec::new();
    for zo in &p.followers.zone_overrides {
        let kind = infer_zone_kind(&zo.zone_id);
        tags.insert(kind.clone());
        let mut surfaces: Vec<String> = zo.pin_followers.values().cloned().collect();
        surfaces.extend(zo.activate_surfaces.iter().cloned());
        surfaces.sort();
        surfaces.dedup();
        zones.push(StageZoneDescriptor {
            id: zo.zone_id.clone(),
            kind,
            surfaces,
            bounds: None,
        });
    }
    for slot in &p.followers.slots {
        tags.insert("follower".to_string());
        let mut surfaces = slot.surfaces.clone();
        if let Some(pinned) = &slot.pinned_surface {
            surfaces.push(pinned.clone());
        }
        surfaces.retain(|s| !s.is_empty());
        surfaces.sort();
        surfaces.dedup();
        if !surfaces.is_empty() {
            zones.push(StageZoneDescriptor {
                id: slot.id.clone(),
                kind: "follower".to_string(),
                surfaces,
                bounds: None,
            });
        }
    }
    for cz in &p.camera.zones {
        if !cz.is_valid() {
            continue;
        }
        let kind = infer_zone_kind(&cz.id);
        tags.insert(kind.clone());
        let x0 = cz
            .points
            .iter()
            .map(|pt| pt.x as f32)
            .fold(1.0_f32, f32::min);
        let y0 = cz
            .points
            .iter()
            .map(|pt| pt.y as f32)
            .fold(1.0_f32, f32::min);
        let x1 = cz
            .points
            .iter()
            .map(|pt| pt.x as f32)
            .fold(0.0_f32, f32::max);
        let y1 = cz
            .points
            .iter()
            .map(|pt| pt.y as f32)
            .fold(0.0_f32, f32::max);
        zones.push(StageZoneDescriptor {
            id: cz.id.clone(),
            kind,
            surfaces: Vec::new(),
            bounds: Some([
                x0.clamp(0.0, 1.0),
                y0.clamp(0.0, 1.0),
                (x1 - x0).max(0.01),
                (y1 - y0).max(0.01),
            ]),
        });
    }
    (tags.into_iter().collect(), zones)
}

fn surface_priority_score(s: &StageSurface, playable: [f32; 4]) -> f32 {
    let area = (playable[2] * playable[3]).max(0.0);
    let role_weight = match s.role.as_str() {
        "wall" | "screen" => 1.25,
        "surface" => 1.0,
        "table" => 0.75,
        "floor" | "ceiling" => 0.65,
        "pillar" | "window" | "portal" => 0.4,
        "door" => 0.1,
        _ => 0.8,
    };
    area * role_weight
}

fn build_neighbors(surfaces: &[StageSurface]) -> Vec<SurfaceNeighbor> {
    let mut out = Vec::new();
    for a in surfaces {
        let [ax, ay, aw, ah] = a.bounds;
        let (ar, ab) = (ax + aw, ay + ah);
        for b in surfaces {
            if a.id == b.id {
                continue;
            }
            let [bx, by, bw, bh] = b.bounds;
            let (br, bb) = (bx + bw, by + bh);
            let corner = a.output_id != b.output_id;
            let y_ov = rect_overlap_1d(ay, ab, by, bb) / ah.min(bh).max(1e-4);
            let x_ov = rect_overlap_1d(ax, ar, bx, br) / aw.min(bw).max(1e-4);
            if y_ov >= MIN_OVERLAP_FRAC {
                if bx >= ax && (bx - ar) <= ADJACENT_GAP_MAX {
                    out.push(SurfaceNeighbor {
                        from: a.id.clone(),
                        to: b.id.clone(),
                        edge: "right".to_string(),
                        gap: (bx - ar).max(0.0),
                        corner,
                    });
                }
                if ax >= bx && (ax - br) <= ADJACENT_GAP_MAX {
                    out.push(SurfaceNeighbor {
                        from: a.id.clone(),
                        to: b.id.clone(),
                        edge: "left".to_string(),
                        gap: (ax - br).max(0.0),
                        corner,
                    });
                }
            }
            if x_ov >= MIN_OVERLAP_FRAC {
                if by >= ay && (by - ab) <= ADJACENT_GAP_MAX {
                    let edge = if b.role == "floor" { "floor" } else { "bottom" };
                    out.push(SurfaceNeighbor {
                        from: a.id.clone(),
                        to: b.id.clone(),
                        edge: edge.to_string(),
                        gap: (by - ab).max(0.0),
                        corner: corner || b.role == "floor",
                    });
                }
                if ay >= by && (ay - bb) <= ADJACENT_GAP_MAX {
                    let edge = if b.role == "ceiling" {
                        "ceiling"
                    } else {
                        "top"
                    };
                    out.push(SurfaceNeighbor {
                        from: a.id.clone(),
                        to: b.id.clone(),
                        edge: edge.to_string(),
                        gap: (ay - bb).max(0.0),
                        corner: corner || b.role == "ceiling",
                    });
                }
            }
        }
    }
    out.sort_by(|a, b| {
        a.from
            .cmp(&b.from)
            .then_with(|| a.edge.cmp(&b.edge))
            .then_with(|| a.gap.total_cmp(&b.gap))
            .then_with(|| a.to.cmp(&b.to))
    });
    out
}

fn role_tags_for(s: &StageSurface, primary_id: &str) -> Vec<String> {
    let mut tags = Vec::new();
    if s.id == primary_id {
        tags.push("primary_wall".to_string());
    } else if matches!(s.role.as_str(), "wall" | "surface" | "screen") {
        tags.push("side_wall".to_string());
    }
    if !tags.contains(&s.role) {
        tags.push(s.role.clone());
    }
    let lower = s.id.to_ascii_lowercase();
    if lower.contains("desk") && !tags.iter().any(|t| t == "table") {
        tags.push("table".to_string());
    }
    tags
}

fn union_rect(rects: &[[f32; 4]]) -> [f32; 4] {
    if rects.is_empty() {
        return [0.0, 0.0, 1.0, 1.0];
    }
    let x0 = rects.iter().map(|r| r[0]).fold(1.0_f32, f32::min);
    let y0 = rects.iter().map(|r| r[1]).fold(1.0_f32, f32::min);
    let x1 = rects.iter().map(|r| r[0] + r[2]).fold(0.0_f32, f32::max);
    let y1 = rects.iter().map(|r| r[1] + r[3]).fold(0.0_f32, f32::max);
    [x0, y0, (x1 - x0).max(0.01), (y1 - y0).max(0.01)]
}

fn build_surface_descriptors(
    kit: &StageKit,
    ordered: &[&StageSurface],
    playable_map: &BTreeMap<String, [f32; 4]>,
    neighbors: &[SurfaceNeighbor],
    primary_surface: &str,
) -> Vec<AdaptiveSurfaceDescriptor> {
    let best_neighbor = |from: &str, edges: &[&str]| -> Option<String> {
        neighbors
            .iter()
            .filter(|n| n.from == from && edges.contains(&n.edge.as_str()))
            .min_by(|a, b| a.gap.total_cmp(&b.gap))
            .map(|n| n.to.clone())
    };
    ordered
        .iter()
        .map(|s| {
            let pb = playable_map[&s.id];
            let px_w = (s.bounds[2] * kit.canvas_width as f32).round().max(1.0) as u32;
            let px_h = (s.bounds[3] * kit.canvas_height as f32).round().max(1.0) as u32;
            AdaptiveSurfaceDescriptor {
                id: s.id.clone(),
                role: s.role.clone(),
                role_tags: role_tags_for(s, primary_surface),
                bounds: s.bounds,
                playable_bounds: pb,
                normalized_size: [s.bounds[2], s.bounds[3]],
                pixel_size: [px_w, px_h],
                physical_size_m: None,
                aspect_ratio: s.aspect_ratio,
                left_neighbor: best_neighbor(&s.id, &["left"]),
                right_neighbor: best_neighbor(&s.id, &["right"]),
                floor_neighbor: best_neighbor(&s.id, &["floor", "bottom"]),
                ceiling_neighbor: best_neighbor(&s.id, &["ceiling", "top"]),
            }
        })
        .collect()
}

/// Builds a [`StageLayoutProfile`] from `kit` and optional `project` zone definitions.
#[must_use]
pub fn build_layout_profile(kit: &StageKit, project: Option<&Project>) -> StageLayoutProfile {
    let doors: Vec<[f32; 4]> = kit
        .surfaces
        .iter()
        .filter(|s| s.role == "door")
        .map(|s| s.bounds)
        .collect();
    let sm_rect = kit.safe_map.as_ref().zip(safe_map_stage_rect(kit));
    let playable_map: BTreeMap<String, [f32; 4]> = kit
        .surfaces
        .iter()
        .map(|s| {
            (
                s.id.clone(),
                compute_playable_bounds_in_rect(s, sm_rect, &kit.room_features, &doors),
            )
        })
        .collect();

    let mut ordered: Vec<&StageSurface> = kit.surfaces.iter().collect();
    ordered.sort_by(|a, b| {
        let ax = a.bounds[0] + a.bounds[2] * 0.5;
        let bx = b.bounds[0] + b.bounds[2] * 0.5;
        let ay = a.bounds[1] + a.bounds[3] * 0.5;
        let by = b.bounds[1] + b.bounds[3] * 0.5;
        ax.total_cmp(&bx)
            .then_with(|| ay.total_cmp(&by))
            .then_with(|| a.id.cmp(&b.id))
    });
    let surface_order: Vec<String> = ordered.iter().map(|s| s.id.clone()).collect();
    let primary_surface = kit
        .surfaces
        .iter()
        .max_by(|a, b| {
            let sa = surface_priority_score(a, playable_map[&a.id]);
            let sb = surface_priority_score(b, playable_map[&b.id]);
            sa.total_cmp(&sb).then_with(|| b.id.cmp(&a.id))
        })
        .map_or_else(String::new, |s| s.id.clone());

    let neighbors = build_neighbors(&kit.surfaces);
    let surface_descriptors =
        build_surface_descriptors(kit, &ordered, &playable_map, &neighbors, &primary_surface);

    let best_hud_spot = kit
        .safe_map
        .as_ref()
        .and_then(|sm| sm.spots.first().map(|s| [s.stage_x, s.stage_y]))
        .or_else(|| {
            playable_map
                .get(&primary_surface)
                .map(|b| [b[0] + b[2] * 0.5, b[1] + b[3] * 0.25])
        });

    let has_door = kit.surfaces.iter().any(|s| s.role == "door");
    let has_ledges = kit
        .room_features
        .iter()
        .any(|f| matches!(f.kind.as_str(), "ledge" | "lip"))
        || kit
            .surfaces
            .iter()
            .any(|s| matches!(s.role.as_str(), "table" | "pillar"));
    let minimum_viable_room = if kit.surfaces.len() >= 2 {
        "multi_surface".to_string()
    } else {
        "single_wall".to_string()
    };
    let playable_rects: Vec<[f32; 4]> = surface_descriptors
        .iter()
        .filter(|d| d.role != "door")
        .map(|d| d.playable_bounds)
        .collect();
    let playable_bounds = if playable_rects.is_empty() {
        union_rect(
            &surface_descriptors
                .iter()
                .map(|d| d.bounds)
                .collect::<Vec<_>>(),
        )
    } else {
        union_rect(&playable_rects)
    };

    let (zone_tags, zones) = if project.is_some() {
        collect_zones(project)
    } else {
        (
            kit.layout_profile.zone_tags.clone(),
            kit.layout_profile.zones.clone(),
        )
    };

    StageLayoutProfile {
        primary_surface,
        surface_order,
        neighbors,
        best_hud_spot,
        has_door,
        has_ledges,
        minimum_viable_room,
        playable_bounds,
        zone_tags,
        zones,
        surface_descriptors,
    }
}

/// Recomputes `kit.layout_profile` after `room_features` or `safe_map` are populated.
pub fn recompute_layout_profile(kit: &mut StageKit) {
    kit.layout_profile = build_layout_profile(kit, None);
}

fn fit_min_aspect(bounds: [f32; 4], min_aspect: f32) -> ([f32; 4], f32) {
    let [x, y, w, h] = bounds;
    let safe_w = w.max(0.01);
    let safe_h = h.max(0.01);
    let min_a = if min_aspect.is_finite() && min_aspect > 0.05 {
        min_aspect
    } else {
        0.5
    };
    let cur = safe_w / safe_h;
    if cur >= min_a {
        return ([x, y, safe_w, safe_h], cur);
    }
    let new_h = (safe_w / min_a).min(safe_h);
    let new_y = y + (safe_h - new_h) * 0.5;
    ([x, new_y, safe_w, new_h], safe_w / new_h.max(1e-4))
}

/// Pure layout-solver helper: adapts a room of 0, 1, 2 corner, 3 wrap-around, or 4 walls + ceiling
/// into `1..=max_panes` clean viewports without hardcoding surface IDs.
#[must_use]
pub fn adapt_game_viewports(
    layout: &StageLayout,
    min_aspect: f32,
    max_panes: usize,
) -> Vec<AdaptedViewport> {
    let cap = max_panes.max(1);
    let non_door: Vec<&AdaptiveSurfaceDescriptor> = layout
        .surface_descriptors
        .iter()
        .filter(|d| d.role != "door")
        .collect();
    let pool: Vec<&AdaptiveSurfaceDescriptor> = if non_door.is_empty() {
        layout.surface_descriptors.iter().collect()
    } else {
        non_door
    };
    if pool.is_empty() {
        let (bounds, aspect_ratio) = fit_min_aspect([0.1, 0.1, 0.8, 0.8], min_aspect);
        return vec![AdaptedViewport {
            surface_id: "__virtual_wall".to_string(),
            pane_role: "fallback".to_string(),
            bounds,
            aspect_ratio,
            virtual_fallback: true,
        }];
    }

    let mut chosen: Vec<&AdaptiveSurfaceDescriptor> = Vec::with_capacity(cap);
    if let Some(primary) = pool.iter().find(|d| d.id == layout.primary_surface) {
        chosen.push(*primary);
    }
    for d in &pool {
        if chosen.len() >= cap {
            break;
        }
        if !chosen.iter().any(|c| c.id == d.id) {
            chosen.push(*d);
        }
    }

    let primary_cx = chosen
        .first()
        .map_or(0.5, |d| d.bounds[0] + d.bounds[2] * 0.5);
    chosen
        .into_iter()
        .enumerate()
        .map(|(idx, d)| {
            let pane_role = if idx == 0 {
                "primary".to_string()
            } else if d.role == "floor" {
                "floor".to_string()
            } else if d.role == "ceiling" {
                "ceiling".to_string()
            } else if d.bounds[0] + d.bounds[2] * 0.5 < primary_cx {
                "aux_left".to_string()
            } else {
                "aux_right".to_string()
            };
            let (bounds, aspect_ratio) = fit_min_aspect(d.playable_bounds, min_aspect);
            AdaptedViewport {
                surface_id: d.id.clone(),
                pane_role,
                bounds,
                aspect_ratio,
                virtual_fallback: false,
            }
        })
        .collect()
}

/// Returns the largest clean mapped surface (`layout_profile.primary_surface`), or the first surface.
#[must_use]
pub fn get_primary_surface(kit: &StageKit) -> Option<&StageSurface> {
    kit.surfaces
        .iter()
        .find(|s| s.id == kit.layout_profile.primary_surface)
        .or_else(|| kit.surfaces.first())
}

/// Returns all mapped surfaces ordered left-to-right across the stage.
#[must_use]
pub fn get_surfaces_left_to_right(kit: &StageKit) -> Vec<&StageSurface> {
    if kit.layout_profile.surface_order.is_empty() {
        let mut out: Vec<&StageSurface> = kit.surfaces.iter().collect();
        out.sort_by(|a, b| a.bounds[0].total_cmp(&b.bounds[0]));
        return out;
    }
    let mut out = Vec::with_capacity(kit.surfaces.len());
    for id in &kit.layout_profile.surface_order {
        if let Some(s) = kit.surfaces.iter().find(|s| &s.id == id) {
            out.push(s);
        }
    }
    out
}

/// Finds surfaces matching `role`, falling back gracefully to the primary surface when none match.
#[must_use]
pub fn find_by_role_or_fallback<'a>(kit: &'a StageKit, role: &str) -> Vec<&'a StageSurface> {
    let want = role.trim().to_ascii_lowercase();
    let matched: Vec<&StageSurface> = kit
        .surfaces
        .iter()
        .filter(|s| s.role.eq_ignore_ascii_case(&want))
        .collect();
    if !matched.is_empty() {
        return matched;
    }
    get_primary_surface(kit).into_iter().collect()
}

/// Returns the recommended `[x, y]` stage coordinate for HUD placement.
#[must_use]
pub fn get_best_hud_position(kit: &StageKit) -> [f32; 2] {
    kit.layout_profile
        .best_hud_spot
        .or_else(|| {
            get_primary_surface(kit).map(|s| {
                [
                    s.bounds[0] + s.bounds[2] * 0.5,
                    s.bounds[1] + s.bounds[3] * 0.25,
                ]
            })
        })
        .unwrap_or([0.5, 0.25])
}

/// Generates platform/ledge colliders from scanned features and table/pillar surfaces, falling
/// back to virtual platform ledges on a single plain wall.
#[must_use]
pub fn generate_ledge_colliders(kit: &StageKit) -> Vec<LedgeCollider> {
    let mut out = Vec::new();
    for f in &kit.room_features {
        if !matches!(f.kind.as_str(), "ledge" | "lip") {
            continue;
        }
        let pts = flat_to_pairs(&f.outline_flat);
        if pts.is_empty() {
            continue;
        }
        let x0 = pts.iter().map(|p| p[0]).fold(1.0_f32, f32::min);
        let y0 = pts.iter().map(|p| p[1]).fold(1.0_f32, f32::min);
        let x1 = pts.iter().map(|p| p[0]).fold(0.0_f32, f32::max);
        let y1 = pts.iter().map(|p| p[1]).fold(0.0_f32, f32::max);
        out.push(LedgeCollider {
            id: f.id.clone(),
            kind: f.kind.clone(),
            bounds: [x0, y0, (x1 - x0).max(0.01), (y1 - y0).max(0.01)],
            virtual_fallback: false,
        });
    }
    for s in &kit.surfaces {
        if matches!(s.role.as_str(), "table" | "pillar") {
            out.push(LedgeCollider {
                id: s.id.clone(),
                kind: s.role.clone(),
                bounds: s.bounds,
                virtual_fallback: false,
            });
        }
    }
    if out.is_empty() {
        let [bx, by, bw, bh] = get_primary_surface(kit).map_or([0.1, 0.1, 0.8, 0.8], |s| s.bounds);
        out.push(LedgeCollider {
            id: "__virtual_ledge_left".to_string(),
            kind: "virtual_ledge".to_string(),
            bounds: [
                bx + bw * 0.15,
                by + bh * 0.55,
                bw * 0.25,
                (bh * 0.04).max(0.015),
            ],
            virtual_fallback: true,
        });
        out.push(LedgeCollider {
            id: "__virtual_ledge_right".to_string(),
            kind: "virtual_ledge".to_string(),
            bounds: [
                bx + bw * 0.60,
                by + bh * 0.40,
                bw * 0.25,
                (bh * 0.04).max(0.015),
            ],
            virtual_fallback: true,
        });
    }
    out
}
