//! Automatic child cutouts, dark-obstacle holes, overlap trimming, and live parent-cutout
//! synchronization for mapped surfaces.

use super::{Place, ScanData};
use crate::outline_surface::{cutout_in_surface, lit_outline};
use crate::state::Editor;
use lumap_core::geom::Vec2;
use lumap_core::mask::Mask;
use lumap_core::project::{CutEntry, CutWhenHidden, Project, ShapeGuess, Surface};
use lumap_vision::features::polygon_area;
use lumap_vision::room_model::cuts::{
    detect_dark_obstacles, find_accidental_overlaps, is_contained_in, is_flat_panel_kind,
};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// Plain-English notice shown once after mapping when two unrelated surfaces overlapped.
pub const OVERLAP_NOTICE: &str = "Two surfaces overlapped; lumap trimmed the one further back.";

/// Coarse grid used for fast exact post-mask overlap and area checks.
const GRID_W: usize = 160;
const GRID_H: usize = 90;
/// Minimum share of the smaller surface's area for an overlap to trigger a trim (1%).
const MIN_OVERLAP_SHARE: f64 = 0.01;
/// Near-duplicate `IoU` threshold above which the weaker duplicate surface is removed.
const DUP_IOU: f64 = 0.70;
/// Unlinked containment share above which a smaller surface nests as a child of the larger one.
const NEST_SHARE: f64 = 0.80;
/// Maximum share of a surface's original area a single overlap trim may remove (50%).
const MAX_SINGLE_TRIM_SHARE: f64 = 0.50;
/// Minimum share of a surface's original area that must remain visible after trimming (40%).
const MIN_REMAINING_SHARE: f64 = 0.40;
/// Minimum share of a wall surface's area for a dark obstacle cutout (2%).
const MIN_DARK_WALL_SHARE: f64 = 0.02;
/// Minimum brightness drop below the surrounding wall for a dark obstacle (0..=255).
const MIN_DARK_GAP: f64 = 60.0;
/// Maximum bounding-box aspect ratio for a dark obstacle (rejects vertical curtain folds).
const MAX_DARK_ASPECT: f64 = 5.0;
/// Maximum automatic dark-obstacle cutouts added to one wall surface.
const MAX_DARK_OBSTACLES_PER_WALL: usize = 3;

/// Clips a polygon in surface-local coordinates against the unit square `[0, 1] x [0, 1]`
/// using Sutherland-Hodgman clipping so edges stay straight and holes never escape the quad.
fn clip_unit_square(poly: &[Vec2]) -> Vec<Vec2> {
    fn clip_edge(
        pts: &[Vec2],
        inside: impl Fn(Vec2) -> bool,
        intersect: impl Fn(Vec2, Vec2) -> Vec2,
    ) -> Vec<Vec2> {
        if pts.is_empty() {
            return Vec::new();
        }
        let mut out = Vec::with_capacity(pts.len() + 1);
        let mut prev = pts[pts.len() - 1];
        let mut prev_in = inside(prev);
        for &curr in pts {
            let curr_in = inside(curr);
            if curr_in {
                if !prev_in {
                    out.push(intersect(prev, curr));
                }
                out.push(curr);
            } else if prev_in {
                out.push(intersect(prev, curr));
            }
            prev = curr;
            prev_in = curr_in;
        }
        out
    }
    let lerp_x = |a: Vec2, b: Vec2, x: f64| {
        let t = (x - a.x) / (b.x - a.x);
        Vec2::new(x, (a.y + (b.y - a.y) * t).clamp(0.0, 1.0))
    };
    let lerp_y = |a: Vec2, b: Vec2, y: f64| {
        let t = (y - a.y) / (b.y - a.y);
        Vec2::new((a.x + (b.x - a.x) * t).clamp(0.0, 1.0), y)
    };
    let pts = clip_edge(poly, |p| p.x >= 0.0, |a, b| lerp_x(a, b, 0.0));
    let pts = clip_edge(&pts, |p| p.x <= 1.0, |a, b| lerp_x(a, b, 1.0));
    let pts = clip_edge(&pts, |p| p.y >= 0.0, |a, b| lerp_y(a, b, 0.0));
    clip_edge(&pts, |p| p.y <= 1.0, |a, b| lerp_y(a, b, 1.0))
}

/// Binary visibility grid of `s` across normalised projector coordinates `[0, 1] x [0, 1]`,
/// honoring both window masks and subtract holes.
fn surface_grid(s: &Surface) -> Option<(Vec<bool>, usize)> {
    let lumap_core::warp::WarpKind::Quad(q) = &s.warp else {
        return None;
    };
    let h = q.homography().ok()?;
    let (mut min_x, mut max_x) = (f64::INFINITY, f64::NEG_INFINITY);
    let (mut min_y, mut max_y) = (f64::INFINITY, f64::NEG_INFINITY);
    for c in &q.corners {
        min_x = min_x.min(c.x);
        max_x = max_x.max(c.x);
        min_y = min_y.min(c.y);
        max_y = max_y.max(c.y);
    }
    let gx0 = (min_x.clamp(0.0, 1.0) * GRID_W as f64).floor() as usize;
    let gx1 = (max_x.clamp(0.0, 1.0) * GRID_W as f64)
        .ceil()
        .min(GRID_W as f64) as usize;
    let gy0 = (min_y.clamp(0.0, 1.0) * GRID_H as f64).floor() as usize;
    let gy1 = (max_y.clamp(0.0, 1.0) * GRID_H as f64)
        .ceil()
        .min(GRID_H as f64) as usize;
    let mut grid = vec![false; GRID_W * GRID_H];
    let mut count = 0usize;
    let windows: Vec<&Mask> = s.masks.iter().filter(|m| !m.subtract).collect();
    let holes: Vec<&Mask> = s.masks.iter().filter(|m| m.subtract).collect();
    for gy in gy0..gy1 {
        let ny = (gy as f64 + 0.5) / GRID_H as f64;
        for gx in gx0..gx1 {
            let nx = (gx as f64 + 0.5) / GRID_W as f64;
            let Some(local) = h.unmap(Vec2::new(nx, ny)) else {
                continue;
            };
            if !(0.0..=1.0).contains(&local.x) || !(0.0..=1.0).contains(&local.y) {
                continue;
            }
            if !windows.is_empty() && !windows.iter().all(|m| m.contains(local)) {
                continue;
            }
            if holes.iter().any(|m| m.contains(local)) {
                continue;
            }
            grid[gy * GRID_W + gx] = true;
            count += 1;
        }
    }
    Some((grid, count))
}

fn grid_overlap(a: &[bool], b: &[bool]) -> usize {
    a.iter().zip(b).filter(|(&x, &y)| x && y).count()
}

fn has_ancestor(project: &Project, anc: &str, node: &str) -> bool {
    let parent_of: HashMap<String, String> = project
        .all_cut_by()
        .into_iter()
        .flat_map(|(p, es)| es.into_iter().map(move |e| (e.child, p.clone())))
        .collect();
    let mut cur = parent_of.get(node).map(String::as_str);
    let mut hops = 0usize;
    while let Some(p) = cur {
        if p == anc {
            return true;
        }
        hops += 1;
        if hops > parent_of.len() {
            break;
        }
        cur = parent_of.get(p).map(String::as_str);
    }
    false
}

/// Computes a `Mask::hole` in `surface` clipped cleanly to `[0, 1] x [0, 1]`.
fn clipped_hole(surface: &Surface, poly: &[Vec2]) -> Option<Mask> {
    let mut hole = cutout_in_surface(surface, poly)?;
    let clipped = clip_unit_square(&hole.points);
    if clipped.len() < 3 {
        return None;
    }
    hole.points = clipped;
    Some(hole)
}

fn link_nested_child(project: &mut Project, large_id: &str, small_id: &str) {
    let Some(child_poly) = project.surface(small_id).and_then(visible_outline) else {
        return;
    };
    let Some(hole) = project
        .surface(large_id)
        .and_then(|p| clipped_hole(p, &child_poly))
    else {
        return;
    };
    let parent_z = project.surface(large_id).map_or(0, |s| s.z);
    if let Some(p) = project.surface_mut(large_id) {
        if !p.masks.iter().any(|m| same_hole(m, &hole)) {
            p.masks.push(hole);
        }
    }
    if let Some(c) = project.surface_mut(small_id) {
        if c.z <= parent_z {
            c.z = parent_z.saturating_add(1);
        }
    }
    project.add_cut_by(
        large_id,
        CutEntry {
            child: small_id.to_string(),
            when_hidden: when_hidden_for(small_id),
        },
    );
}

/// Removes near-duplicate surfaces (`IoU >= DUP_IOU`) and nests genuinely smaller unlinked
/// contained surfaces (`shared >= NEST_SHARE * area_small`) as parent/child cutouts so neither
/// case stays 100% double-lit or triggers cascading trims.
fn resolve_duplicates_and_nesting(
    project: &mut Project,
    output_id: &str,
    ids: &[String],
) -> HashSet<String> {
    let mut entries: Vec<(String, f64, Vec<bool>, usize)> = ids
        .iter()
        .enumerate()
        .filter_map(|(idx, id)| {
            let s = project.surface(id).filter(|s| s.output == output_id)?;
            let (grid, area) = surface_grid(s).filter(|(_, a)| *a > 0)?;
            let sure = if s.guessed.is_some() {
                0.4
            } else {
                (0.95 - idx as f64 * 0.001).max(0.5)
            };
            Some((id.clone(), sure, grid, area))
        })
        .collect();
    entries.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| b.3.cmp(&a.3)));
    let mut removed = HashSet::new();
    for i in 0..entries.len() {
        let id_a = entries[i].0.clone();
        if removed.contains(&id_a) {
            continue;
        }
        for j in (i + 1)..entries.len() {
            let id_b = entries[j].0.clone();
            if removed.contains(&id_b)
                || has_ancestor(project, &id_a, &id_b)
                || has_ancestor(project, &id_b, &id_a)
            {
                continue;
            }
            let shared = grid_overlap(&entries[i].2, &entries[j].2);
            if shared == 0 {
                continue;
            }
            let (area_a, area_b) = (entries[i].3, entries[j].3);
            let iou = shared as f64 / (area_a + area_b - shared).max(1) as f64;
            if iou >= DUP_IOU {
                removed.insert(id_b);
                continue;
            }
            let (small_id, small_area, large_id, large_area) = if area_a <= area_b {
                (&id_a, area_a, &id_b, area_b)
            } else {
                (&id_b, area_b, &id_a, area_a)
            };
            let large_guessed = project
                .surface(large_id)
                .is_some_and(|s| s.guessed.is_some());
            if !large_guessed
                && (shared as f64) >= NEST_SHARE * small_area as f64
                && (small_area as f64) <= MAX_SINGLE_TRIM_SHARE * large_area as f64
                && !is_cut_child(project, small_id)
            {
                link_nested_child(project, large_id, small_id);
            }
        }
    }
    if !removed.is_empty() {
        project.surfaces.retain(|s| !removed.contains(&s.id));
        project.prune_cut_by();
        project.prune_groups();
    }
    removed
}

/// Applies one clipped, area-guarded overlap hole onto `trim_id` when `keep_id` still overlaps
/// it above [`MIN_OVERLAP_SHARE`] without removing more than [`MAX_SINGLE_TRIM_SHARE`] or
/// dropping remaining visible area below [`MIN_REMAINING_SHARE`].
fn try_trim_pair(
    project: &mut Project,
    keep_id: &str,
    trim_id: &str,
    orig_areas: &HashMap<String, usize>,
) -> bool {
    let (Some(keep_s), Some(trim_s)) = (project.surface(keep_id), project.surface(trim_id)) else {
        return false;
    };
    if keep_s.guessed.is_some() {
        return false;
    }
    let Some(keep_poly) = visible_outline(keep_s) else {
        return false;
    };
    let (Some((keep_grid, keep_area)), Some((trim_grid, cur_area))) =
        (surface_grid(keep_s), surface_grid(trim_s))
    else {
        return false;
    };
    let orig_area = orig_areas.get(trim_id).copied().unwrap_or(cur_area).max(1);
    let shared = grid_overlap(&keep_grid, &trim_grid);
    if (shared as f64) < MIN_OVERLAP_SHARE * keep_area.min(orig_area).max(1) as f64
        || (shared as f64) > MAX_SINGLE_TRIM_SHARE * orig_area as f64
        || (cur_area.saturating_sub(shared) as f64) < MIN_REMAINING_SHARE * orig_area as f64
    {
        return false;
    }
    let Some(hole) = clipped_hole(trim_s, &keep_poly) else {
        return false;
    };
    if let Some(trim_mut) = project.surface_mut(trim_id) {
        if !trim_mut.masks.iter().any(|m| same_hole(m, &hole)) {
            trim_mut.masks.push(hole);
            return true;
        }
    }
    false
}

/// Visible normalised outline for `s` (window mask when clipped, else quad corners).
#[must_use]
pub fn visible_outline(s: &Surface) -> Option<Vec<Vec2>> {
    lit_outline(s)
}

/// True when two masks describe the same hole polygon within floating-point tolerance.
fn same_hole(a: &Mask, b: &Mask) -> bool {
    a.subtract
        && b.subtract
        && a.points.len() == b.points.len()
        && a.points
            .iter()
            .zip(&b.points)
            .all(|(p, q)| p.distance(*q) < 1e-5)
}

/// Detects accidental overlaps among newly added non-parent/child surfaces on each projector,
/// deduplicates/nests unlinked duplicates, cuts remaining unrelated overlaps with bounded,
/// clipped `Mask::hole` masks, and returns the trimmed ids.
pub fn apply_overlap_trims(project: &mut Project, added: &[String]) -> Vec<String> {
    let mut outputs: Vec<String> = Vec::new();
    for id in added {
        if let Some(s) = project.surface(id) {
            if !outputs.contains(&s.output) {
                outputs.push(s.output.clone());
            }
        }
    }
    let mut trimmed = Vec::new();
    for output_id in outputs {
        let removed = resolve_duplicates_and_nesting(project, &output_id, added);
        let (pw, ph) = project
            .output(&output_id)
            .map_or((1920, 1080), |o| (o.width.max(1), o.height.max(1)));
        let parent_of: HashMap<String, String> = project
            .all_cut_by()
            .into_iter()
            .flat_map(|(parent, entries)| {
                entries.into_iter().map(move |e| (e.child, parent.clone()))
            })
            .collect();
        let mut orig_areas: HashMap<String, usize> = HashMap::new();
        let faces: Vec<(String, Vec<Vec2>, Option<String>, f64)> = added
            .iter()
            .enumerate()
            .filter_map(|(idx, id)| {
                if removed.contains(id) {
                    return None;
                }
                let s = project.surface(id)?;
                if s.output != output_id {
                    return None;
                }
                let (_, area) = surface_grid(s)?;
                orig_areas.insert(id.clone(), area);
                let poly = visible_outline(s)?;
                let poly_px = poly
                    .into_iter()
                    .map(|p| Vec2::new(p.x * f64::from(pw), p.y * f64::from(ph)))
                    .collect();
                let sure = if s.guessed.is_some() {
                    0.4
                } else {
                    (0.95 - (idx as f64 * 0.001)).max(0.5)
                };
                Some((id.clone(), poly_px, parent_of.get(id).cloned(), sure))
            })
            .collect();
        let report = find_accidental_overlaps(&faces, pw, ph);
        for (keep_id, trim_id, _) in report.pairs {
            if try_trim_pair(project, &keep_id, &trim_id, &orig_areas)
                && !trimmed.contains(&trim_id)
            {
                trimmed.push(trim_id);
            }
        }
    }
    trimmed
}

/// Moves every linked parent wall's `Mask::hole` cutout in place to match `child_id`'s updated
/// visible outline. Leaves unrelated masks and `cut_by` links untouched.
pub fn sync_parent_cutouts(project: &mut Project, child_id: &str, old_outline: &[Vec2]) {
    let Some(new_outline) = project.surface(child_id).and_then(visible_outline) else {
        return;
    };
    if old_outline.len() == new_outline.len()
        && old_outline
            .iter()
            .zip(&new_outline)
            .all(|(a, b)| a.distance(*b) < 1e-6)
    {
        return;
    }
    for (parent_id, entries) in project.all_cut_by() {
        if !entries.iter().any(|e| e.child == child_id) {
            continue;
        }
        let (old_hole, new_hole) = match project.surface(&parent_id) {
            Some(parent) => (
                cutout_in_surface(parent, old_outline),
                cutout_in_surface(parent, &new_outline),
            ),
            None => continue,
        };
        let (Some(old_hole), Some(new_hole)) = (old_hole, new_hole) else {
            continue;
        };
        if let Some(parent) = project.surface_mut(&parent_id).filter(|p| !p.locked) {
            if let Some(slot) = parent.masks.iter_mut().find(|m| same_hole(m, &old_hole)) {
                slot.points = new_hole.points;
            }
        }
    }
}

/// Default hide behavior for a child surface based on its id/name prefix.
fn when_hidden_for(child_id: &str) -> CutWhenHidden {
    let lower = child_id.to_ascii_lowercase();
    let kind = lower.split('-').next().unwrap_or("");
    if is_flat_panel_kind(kind) {
        CutWhenHidden::FillWall
    } else {
        CutWhenHidden::StayDark
    }
}

/// Punches automatic `Mask::hole` cutouts between newly added surfaces on the same projector
/// (picking the smallest containing parent for each child), records `cut_by` links, and ensures
/// every child draws above its parent. Pre-existing surfaces in the show are never touched.
pub(super) fn apply_new_cutouts(project: &mut Project, added: &[String]) {
    let mut pairs: Vec<(String, String, Mask, CutWhenHidden)> = Vec::new();
    for child_id in added {
        let Some(child) = project.surface(child_id) else {
            continue;
        };
        if child.shape_guess() == Some(ShapeGuess::Upright) {
            continue;
        }
        let Some(child_corners) = visible_outline(child) else {
            continue;
        };
        let parent = added
            .iter()
            .filter(|pid| *pid != child_id)
            .filter_map(|pid| {
                let p = project.surface(pid)?;
                if p.output != child.output {
                    return None;
                }
                let p_corners = visible_outline(p)?;
                if !is_contained_in(&p_corners, &child_corners) {
                    return None;
                }
                Some((pid.clone(), polygon_area(&p_corners), p))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((parent_id, _, parent_surface)) = parent {
            if let Some(hole) = cutout_in_surface(parent_surface, &child_corners) {
                pairs.push((parent_id, child_id.clone(), hole, when_hidden_for(child_id)));
            }
        }
    }
    for (parent_id, child_id, hole, when_hidden) in pairs {
        let parent_z = project.surface(&parent_id).map_or(0, |s| s.z);
        if let Some(p) = project
            .surface_mut(&parent_id)
            .filter(|p| !p.masks.iter().any(|m| same_hole(m, &hole)))
        {
            p.masks.push(hole);
        }
        if let Some(c) = project.surface_mut(&child_id).filter(|c| c.z <= parent_z) {
            c.z = parent_z.saturating_add(1);
        }
        project.add_cut_by(
            &parent_id,
            CutEntry {
                child: child_id,
                when_hidden,
            },
        );
    }
}

/// Shows or hides `child_id` and updates any linked parent wall cutout that is set to
/// [`CutWhenHidden::FillWall`] in one undo step. [`CutWhenHidden::StayDark`] cutouts stay put.
pub fn set_child_visible(editor: &mut Editor, child_id: &str, visible: bool) -> bool {
    let target = child_id.to_string();
    let label = if visible {
        format!("Show {target}")
    } else {
        format!("Hide {target}")
    };
    editor.edit_named(label, |p| {
        let Some(child_corners) = p.surface(&target).and_then(visible_outline) else {
            return;
        };
        if let Some(child) = p.surface_mut(&target) {
            child.visible = visible;
        }
        for (parent_id, entries) in p.all_cut_by() {
            let Some(entry) = entries.into_iter().find(|e| e.child == target) else {
                continue;
            };
            if entry.when_hidden != CutWhenHidden::FillWall {
                continue;
            }
            let Some(hole) = p
                .surface(&parent_id)
                .and_then(|parent| cutout_in_surface(parent, &child_corners))
            else {
                continue;
            };
            if let Some(parent) = p.surface_mut(&parent_id) {
                if visible {
                    if !parent.masks.iter().any(|m| same_hole(m, &hole)) {
                        parent.masks.push(hole);
                    }
                } else {
                    parent.masks.retain(|m| !same_hole(m, &hole));
                }
            }
        }
    })
}

/// Deletes `child_id`, removes its linked cutout hole from every parent so the wall fills back
/// in, and prunes stale `cut_by` links in one undo step.
pub fn delete_child_filling_wall(editor: &mut Editor, child_id: &str) -> bool {
    let locked_any = editor.project.surface(child_id).is_some_and(|s| s.locked)
        || editor.project.all_cut_by().iter().any(|(pid, es)| {
            es.iter().any(|e| e.child == child_id)
                && editor.project.surface(pid).is_some_and(|s| s.locked)
        });
    if editor.show_mode || locked_any {
        return false;
    }
    let target = child_id.to_string();
    editor.edit_named(format!("Delete {target}"), |p| {
        if let Some(child_corners) = p.surface(&target).and_then(visible_outline) {
            for (parent_id, entries) in p.all_cut_by() {
                if !entries.iter().any(|e| e.child == target) {
                    continue;
                }
                let Some(hole) = p
                    .surface(&parent_id)
                    .and_then(|parent| cutout_in_surface(parent, &child_corners))
                else {
                    continue;
                };
                if let Some(parent) = p.surface_mut(&parent_id) {
                    parent.masks.retain(|m| !same_hole(m, &hole));
                }
            }
        }
        p.surfaces.retain(|s| s.id != target);
        p.prune_cut_by();
        p.prune_groups();
    })
}

/// True when `id` is linked as a child cutout of any parent surface in `project`.
#[must_use]
pub fn is_cut_child(project: &Project, id: &str) -> bool {
    project
        .all_cut_by()
        .iter()
        .any(|(_, entries)| entries.iter().any(|e| e.child == id))
}

/// Removes the automatic cutout linked to `child_id` from `parent_id` and drops the `cut_by`
/// link in one undo step.
pub fn remove_linked_cut(editor: &mut Editor, parent_id: &str, child_id: &str) -> bool {
    if editor.show_mode
        || editor.project.surface(parent_id).is_some_and(|s| s.locked)
        || editor.project.surface(child_id).is_some_and(|s| s.locked)
    {
        return false;
    }
    let parent = parent_id.to_string();
    let child = child_id.to_string();
    editor.edit_named(format!("Remove cut for {child}"), |p| {
        if let Some(child_corners) = p.surface(&child).and_then(visible_outline) {
            if let Some(hole) = p
                .surface(&parent)
                .and_then(|ps| cutout_in_surface(ps, &child_corners))
            {
                if let Some(ps) = p.surface_mut(&parent) {
                    ps.masks.retain(|m| !same_hole(m, &hole));
                }
            }
        }
        let mut entries = p.cut_by_of(&parent);
        entries.retain(|e| e.child != child);
        p.set_cut_by(&parent, entries);
    })
}

/// Updates what happens to linked parent cutouts when `child_id` is hidden. If `child_id` is
/// currently hidden, updates the parent cutout holes right away in the same undo step.
pub fn set_cut_when_hidden(
    editor: &mut Editor,
    child_id: &str,
    when_hidden: CutWhenHidden,
) -> bool {
    if editor.show_mode || editor.project.surface(child_id).is_some_and(|s| s.locked) {
        return false;
    }
    let target = child_id.to_string();
    editor.edit_named(format!("Update hide behavior for {target}"), |p| {
        let child_state = p.surface(&target).map(|s| (s.visible, visible_outline(s)));
        for (parent_id, mut entries) in p.all_cut_by() {
            let mut changed = false;
            for entry in &mut entries {
                if entry.child == target {
                    entry.when_hidden = when_hidden;
                    changed = true;
                }
            }
            if !changed {
                continue;
            }
            p.set_cut_by(&parent_id, entries);
            let Some((false, Some(ref child_corners))) = child_state else {
                continue;
            };
            let Some(hole) = p
                .surface(&parent_id)
                .and_then(|parent| cutout_in_surface(parent, child_corners))
            else {
                continue;
            };
            if let Some(parent) = p.surface_mut(&parent_id) {
                match when_hidden {
                    CutWhenHidden::FillWall => parent.masks.retain(|m| !same_hole(m, &hole)),
                    CutWhenHidden::StayDark => {
                        if !parent.masks.iter().any(|m| same_hole(m, &hole)) {
                            parent.masks.push(hole);
                        }
                    }
                }
            }
        }
    })
}

/// Detects sharp dark interior obstacles (such as a black TV or dark window recess) inside
/// newly added top-level wall surfaces and punches `Mask::hole` cutouts for any that are not
/// already covered by a child cutout.
pub(super) fn apply_dark_obstacle_cutouts(
    project: &mut Project,
    found: &[(Arc<ScanData>, Vec<Place>)],
    added: &[String],
) {
    let children: HashSet<String> = project
        .all_cut_by()
        .into_iter()
        .flat_map(|(_, entries)| entries.into_iter().map(|e| e.child))
        .collect();
    for (scan, _) in found {
        let (pw, ph) = (scan.photo.width, scan.photo.height);
        if pw == 0 || ph == 0 || !scan.photo.is_consistent() {
            continue;
        }
        let gray = lumap_vision::Gray::from_fn(pw, ph, |x, y| {
            let px = scan.photo.get(x, y);
            ((u32::from(px[0]) * 77 + u32::from(px[1]) * 150 + u32::from(px[2]) * 29) >> 8) as u8
        });
        for id in added {
            if children.contains(id) {
                continue;
            }
            let Some(surface) = project
                .surface(id)
                .filter(|s| s.output == scan.projector)
                .cloned()
            else {
                continue;
            };
            let Some(corners) = visible_outline(&surface) else {
                continue;
            };
            let px_poly: Vec<Vec2> = corners
                .iter()
                .map(|c| Vec2::new(c.x * f64::from(pw), c.y * f64::from(ph)))
                .collect();
            let wall_luma = mean_luma_in(&gray, &px_poly);
            if wall_luma < 80.0 {
                continue;
            }
            let min_area_px = (polygon_area(&px_poly) * MIN_DARK_WALL_SHARE).max(200.0) as usize;
            let mut obstacles = detect_dark_obstacles(&gray, &px_poly, min_area_px, 25);
            obstacles.retain(|ob| {
                let [x0, y0, x1, y1] = ob.bounds_px;
                let (bw, bh) = (
                    f64::from(x1.saturating_sub(x0).max(1)),
                    f64::from(y1.saturating_sub(y0).max(1)),
                );
                bw.max(bh) <= MAX_DARK_ASPECT * bw.min(bh)
                    && wall_luma - ob.mean_brightness >= MIN_DARK_GAP
            });
            obstacles.sort_by_key(|ob| {
                let [x0, y0, x1, y1] = ob.bounds_px;
                std::cmp::Reverse(x1.saturating_sub(x0) * y1.saturating_sub(y0))
            });
            obstacles.truncate(MAX_DARK_OBSTACLES_PER_WALL);
            let mut new_holes = Vec::new();
            for ob in obstacles {
                let norm: Vec<Vec2> = ob
                    .corners_px
                    .iter()
                    .map(|c| Vec2::new(c.x / f64::from(pw), c.y / f64::from(ph)))
                    .collect();
                let Some(hole) = clipped_hole(&surface, &norm) else {
                    continue;
                };
                let center = hole
                    .points
                    .iter()
                    .copied()
                    .fold(Vec2::ZERO, |acc, p| acc + p)
                    .scale(1.0 / hole.points.len() as f64);
                if !surface
                    .masks
                    .iter()
                    .chain(&new_holes)
                    .any(|m| m.subtract && m.contains(center))
                {
                    new_holes.push(hole);
                }
            }
            if !new_holes.is_empty() {
                if let Some(s) = project.surface_mut(id) {
                    s.masks.extend(new_holes);
                }
            }
        }
    }
}

/// Mean grayscale brightness inside `poly`, used to avoid treating dim/unlit scans as dark
/// obstacles on a bright wall.
fn mean_luma_in(gray: &lumap_vision::Gray, poly: &[Vec2]) -> f64 {
    let mask = Mask::window(poly.to_vec());
    let (mut sum, mut n) = (0u64, 0u64);
    for y in (0..gray.height).step_by(2) {
        for x in (0..gray.width).step_by(2) {
            let pt = Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5);
            if mask.contains(pt) {
                sum += u64::from(gray.get(x, y));
                n += 1;
            }
        }
    }
    if n == 0 {
        0.0
    } else {
        sum as f64 / n as f64
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "map_room_cutouts_tests.rs"]
mod tests;
