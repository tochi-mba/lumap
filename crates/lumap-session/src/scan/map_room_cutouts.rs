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
pub const OVERLAP_NOTICE: &str =
    "Two surfaces overlapped; lumap trimmed the one further back.";

/// Coarse grid used for fast exact post-mask overlap and area checks.
const GRID_W: usize = 160;
const GRID_H: usize = 90;
/// Minimum share of the smaller surface's area for an overlap to trigger a trim (1%).
const MIN_OVERLAP_SHARE: f64 = 0.01;
/// Near-duplicate IoU threshold above which the weaker duplicate surface is removed.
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
    let gx1 = (max_x.clamp(0.0, 1.0) * GRID_W as f64).ceil().min(GRID_W as f64) as usize;
    let gy0 = (min_y.clamp(0.0, 1.0) * GRID_H as f64).floor() as usize;
    let gy1 = (max_y.clamp(0.0, 1.0) * GRID_H as f64).ceil().min(GRID_H as f64) as usize;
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
            let sure = if s.guessed.is_some() { 0.4 } else { (0.95 - idx as f64 * 0.001).max(0.5) };
            Some((id.clone(), sure, grid, area))
        })
        .collect();
    entries.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| b.3.cmp(&a.3)));
    let mut removed = HashSet::new();
    for i in 0..entries.len() {
        let id_a = entries[i].0.clone();
        if removed.contains(&id_a) { continue; }
        for j in (i + 1)..entries.len() {
            let id_b = entries[j].0.clone();
            if removed.contains(&id_b) || has_ancestor(project, &id_a, &id_b) || has_ancestor(project, &id_b, &id_a) {
                continue;
            }
            let shared = grid_overlap(&entries[i].2, &entries[j].2);
            if shared == 0 { continue; }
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
            let large_guessed = project.surface(large_id).is_some_and(|s| s.guessed.is_some());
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
    if keep_s.guessed.is_some() { return false; }
    let Some(keep_poly) = visible_outline(keep_s) else { return false; };
    let (Some((keep_grid, keep_area)), Some((trim_grid, cur_area))) =
        (surface_grid(keep_s), surface_grid(trim_s))
    else { return false; };
    let orig_area = orig_areas.get(trim_id).copied().unwrap_or(cur_area).max(1);
    let shared = grid_overlap(&keep_grid, &trim_grid);
    if (shared as f64) < MIN_OVERLAP_SHARE * keep_area.min(orig_area).max(1) as f64
        || (shared as f64) > MAX_SINGLE_TRIM_SHARE * orig_area as f64
        || (cur_area.saturating_sub(shared) as f64) < MIN_REMAINING_SHARE * orig_area as f64
    {
        return false;
    }
    let Some(hole) = clipped_hole(trim_s, &keep_poly) else { return false; };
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
            .flat_map(|(parent, entries)| entries.into_iter().map(move |e| (e.child, parent.clone())))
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
        if let Some(p) = project.surface_mut(&parent_id).filter(|p| !p.masks.iter().any(|m| same_hole(m, &hole))) {
            p.masks.push(hole);
        }
        if let Some(c) = project.surface_mut(&child_id).filter(|c| c.z <= parent_z) {
            c.z = parent_z.saturating_add(1);
        }
        project.add_cut_by(&parent_id, CutEntry { child: child_id, when_hidden });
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
            if children.contains(id) { continue; }
            let Some(surface) = project.surface(id).filter(|s| s.output == scan.projector).cloned() else { continue; };
            let Some(corners) = visible_outline(&surface) else { continue; };
            let px_poly: Vec<Vec2> = corners.iter().map(|c| Vec2::new(c.x * f64::from(pw), c.y * f64::from(ph))).collect();
            let wall_luma = mean_luma_in(&gray, &px_poly);
            if wall_luma < 80.0 { continue; }
            let min_area_px = (polygon_area(&px_poly) * MIN_DARK_WALL_SHARE).max(200.0) as usize;
            let mut obstacles = detect_dark_obstacles(&gray, &px_poly, min_area_px, 25);
            obstacles.retain(|ob| {
                let [x0, y0, x1, y1] = ob.bounds_px;
                let (bw, bh) = (x1.saturating_sub(x0).max(1) as f64, y1.saturating_sub(y0).max(1) as f64);
                bw.max(bh) <= MAX_DARK_ASPECT * bw.min(bh) && wall_luma - ob.mean_brightness >= MIN_DARK_GAP
            });
            obstacles.sort_by_key(|ob| {
                let [x0, y0, x1, y1] = ob.bounds_px;
                std::cmp::Reverse(x1.saturating_sub(x0) * y1.saturating_sub(y0))
            });
            obstacles.truncate(MAX_DARK_OBSTACLES_PER_WALL);
            let mut new_holes = Vec::new();
            for ob in obstacles {
                let norm: Vec<Vec2> = ob.corners_px.iter().map(|c| Vec2::new(c.x / f64::from(pw), c.y / f64::from(ph))).collect();
                let Some(hole) = clipped_hole(&surface, &norm) else { continue; };
                let center = hole.points.iter().copied().fold(Vec2::ZERO, |acc, p| acc + p).scale(1.0 / hole.points.len() as f64);
                if !surface.masks.iter().chain(&new_holes).any(|m| m.subtract && m.contains(center)) {
                    new_holes.push(hole);
                }
            }
            if !new_holes.is_empty() {
                if let Some(s) = project.surface_mut(id) { s.masks.extend(new_holes); }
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
mod tests {
    use super::*;
    use crate::state::surface_shaped;
    use lumap_core::project::demo_project;
    use lumap_core::warp::{Quad, WarpKind};
    use lumap_render::scene::{MaskRaster, Post, Scene, SurfaceDraw};

    fn quad(x0: f64, y0: f64, x1: f64, y1: f64) -> WarpKind {
        WarpKind::Quad(Quad {
            corners: [
                Vec2::new(x0, y0),
                Vec2::new(x1, y0),
                Vec2::new(x1, y1),
                Vec2::new(x0, y1),
            ],
        })
    }

    #[test]
    fn overlap_trims_leave_zero_double_lit_sibling_pixels() {
        let mut p = demo_project();
        p.surfaces.clear();
        let out = p.outputs[0].id.clone();
        p.surfaces.push(surface_shaped(
            "a",
            &out,
            "s",
            0,
            quad(0.1, 0.2, 0.6, 0.7),
            Vec::new(),
        ));
        p.surfaces.push(surface_shaped(
            "b",
            &out,
            "s",
            1,
            quad(0.4, 0.2, 0.9, 0.7),
            Vec::new(),
        ));
        let trimmed = apply_overlap_trims(&mut p, &["a".into(), "b".into()]);
        assert_eq!(trimmed, vec!["b".to_string()]);
        assert_eq!(p.surface("a").unwrap().masks.len(), 0);
        assert_eq!(p.surface("b").unwrap().masks.len(), 1);

        // Verify no pixel in the rendered 100x50 frame is covered by both surfaces.
        let frame = Arc::new(lumap_sources::Frame::from_fn(2, 2, |_, _| [255; 4]));
        let draw_for = |id: &str| {
            let s = p.surface(id).unwrap();
            let WarpKind::Quad(q) = &s.warp else {
                panic!("quad");
            };
            let mask = Arc::new(MaskRaster::from_masks_sized(&s.masks, 100, 50));
            let single = Scene {
                output_id: out.clone(),
                width: 100,
                height: 50,
                draws: vec![SurfaceDraw {
                    id: id.into(),
                    mesh: Arc::new(lumap_core::warp::Warp::tessellate(q, 1).unwrap()),
                    frame: Arc::clone(&frame),
                    source_id: "s".into(),
                    opacity: 1.0,
                    level: 1.0,
                    tint: [1.0; 3],
                    blend_mode: lumap_core::project::BlendMode::Normal,
                    crop: lumap_core::project::Crop::default(),
                    source_map: None,
                    edge: None,
                    mask,
                }],
                post: Post {
                    blend: lumap_core::blend::EdgeBlend::none(),
                    color: lumap_core::project::ColorAdjust::default(),
                    master: 1.0,
                    blackout: false,
                },
                beam: None,
                tile: None,
            };
            lumap_render::software::render_at(&single, 100, 50)
        };
        let img_a = draw_for("a");
        let img_b = draw_for("b");
        let double_lit = (0..50u32)
            .flat_map(|y| (0..100u32).map(move |x| (x, y)))
            .filter(|&(x, y)| img_a.get_pixel(x, y).0[0] > 200 && img_b.get_pixel(x, y).0[0] > 200)
            .count();
        assert_eq!(double_lit, 0, "found {double_lit} double-lit pixels");
    }

    #[test]
    fn sync_parent_cutouts_moves_hole_with_child_in_one_undo_step() {
        let mut p = demo_project();
        p.surfaces.clear();
        let out = p.outputs[0].id.clone();
        let wall = surface_shaped("wall", &out, "s", 0, quad(0.0, 0.0, 1.0, 1.0), Vec::new());
        let door = surface_shaped("door", &out, "s", 1, quad(0.2, 0.2, 0.4, 0.6), Vec::new());
        let old = visible_outline(&door).unwrap();
        let hole = cutout_in_surface(&wall, &old).unwrap();
        let mut wall = wall;
        wall.masks.push(hole);
        p.surfaces.push(wall);
        p.surfaces.push(door);
        p.add_cut_by(
            "wall",
            CutEntry {
                child: "door".into(),
                when_hidden: CutWhenHidden::FillWall,
            },
        );
        let mut editor = Editor::new(p, None);
        let before_hole = editor.project.surface("wall").unwrap().masks[0].clone();

        assert!(editor.edit_named("Move door", |p| {
            if let Some(door) = p.surface_mut("door") {
                door.warp = quad(0.5, 0.2, 0.7, 0.6);
            }
            sync_parent_cutouts(p, "door", &old);
        }));

        let moved_hole = &editor.project.surface("wall").unwrap().masks[0];
        assert!((moved_hole.points[0].x - 0.5).abs() < 1e-9);
        assert!((moved_hole.points[1].x - 0.7).abs() < 1e-9);

        assert!(editor.undo());
        assert_eq!(editor.project.surface("wall").unwrap().masks[0], before_hole);
        assert!(
            (editor.project.surface("door").unwrap().warp.outer_corners()[0].x - 0.2).abs() < 1e-9
        );
    }

    #[test]
    fn hidden_stay_dark_child_keeps_footprint_dark_and_wall_lit() {
        let mut p = demo_project();
        p.surfaces.clear();
        let out = p.outputs[0].id.clone();
        p.surfaces.push(surface_shaped(
            "wall",
            &out,
            "s",
            0,
            quad(0.0, 0.0, 1.0, 1.0),
            Vec::new(),
        ));
        p.surfaces.push(surface_shaped(
            "box-tv",
            &out,
            "s",
            1,
            quad(0.3, 0.2, 0.7, 0.8),
            Vec::new(),
        ));
        apply_new_cutouts(&mut p, &["wall".into(), "box-tv".into()]);
        let mut editor = Editor::new(p, None);
        assert!(set_child_visible(&mut editor, "box-tv", false));
        assert!(!editor.project.surface("box-tv").unwrap().visible);

        let frame = Arc::new(lumap_sources::Frame::from_fn(2, 2, |_, _| [255; 4]));
        let draws: Vec<SurfaceDraw> = editor
            .project
            .surfaces
            .iter()
            .filter(|s| s.visible)
            .map(|s| {
                let WarpKind::Quad(q) = &s.warp else {
                    panic!("quad");
                };
                SurfaceDraw {
                    id: s.id.clone(),
                    mesh: Arc::new(lumap_core::warp::Warp::tessellate(q, 1).unwrap()),
                    frame: Arc::clone(&frame),
                    source_id: "s".into(),
                    opacity: 1.0,
                    level: 1.0,
                    tint: [1.0; 3],
                    blend_mode: lumap_core::project::BlendMode::Normal,
                    crop: lumap_core::project::Crop::default(),
                    source_map: None,
                    edge: None,
                    mask: Arc::new(MaskRaster::from_masks_sized(&s.masks, 100, 50)),
                }
            })
            .collect();
        let scene = Scene {
            output_id: out,
            width: 100,
            height: 50,
            draws,
            post: Post {
                blend: lumap_core::blend::EdgeBlend::none(),
                color: lumap_core::project::ColorAdjust::default(),
                master: 1.0,
                blackout: false,
            },
            beam: None,
            tile: None,
        };
        let img = lumap_render::software::render_at(&scene, 100, 50);
        let (mut lit_in_child, mut wall_px, mut unlit_wall) = (0usize, 0usize, 0usize);
        for y in 0..50u32 {
            for x in 0..100u32 {
                let v = img.get_pixel(x, y).0[0];
                if (30..70).contains(&x) && (10..40).contains(&y) {
                    if v > 0 {
                        lit_in_child += 1;
                    }
                } else {
                    wall_px += 1;
                    if v < 200 {
                        unlit_wall += 1;
                    }
                }
            }
        }
        assert_eq!(lit_in_child, 0, "lit pixels inside hidden StayDark child");
        let unlit_share = unlit_wall as f64 / wall_px.max(1) as f64;
        assert!(unlit_share < 0.002, "unlit wall share {unlit_share:.5}");
    }

    #[test]
    fn near_duplicates_grazing_and_guessed_surfaces_are_bounded() {
        let mut p = demo_project();
        p.surfaces.clear();
        let out = p.outputs[0].id.clone();
        // Ten near-identical copies (IoU >= 0.70) collapse to one instead of C(10, 2) = 45 cuts.
        let ids: Vec<String> = (0..10).map(|i| format!("w{i}")).collect();
        for (i, id) in ids.iter().enumerate() {
            let d = i as f64 * 0.003;
            p.surfaces.push(surface_shaped(id, &out, "s", i as i32, quad(0.1 + d, 0.1, 0.6 + d, 0.6), Vec::new()));
        }
        // Grazing < 1% overlap must not trigger a trim.
        p.surfaces.push(surface_shaped("graze", &out, "s", 11, quad(0.599, 0.1, 0.9, 0.6), Vec::new()));
        let mut all_ids = ids;
        all_ids.push("graze".into());
        let trimmed = apply_overlap_trims(&mut p, &all_ids);
        let kept_dups = (0..10).filter(|i| p.surface(&format!("w{i}")).is_some()).count();
        assert_eq!(kept_dups, 1, "expected 1 kept duplicate, got {kept_dups}");
        assert!(trimmed.is_empty(), "expected no trims, got {trimmed:?}");
        assert_eq!(p.surface("w0").unwrap().masks.len(), 0);
        // A guessed surface never punches a hole out of another surface.
        let mut g = surface_shaped("guess", &out, "s", 12, quad(0.45, 0.15, 0.75, 0.45), Vec::new());
        g.guessed = Some(lumap_core::project::GuessedShape { why: ShapeGuess::Upright, corners: g.warp.outer_corners() });
        p.surfaces.push(g);
        assert!(!try_trim_pair(&mut p, "guess", "w0", &HashMap::new()));
        assert_eq!(p.surface("w0").unwrap().masks.len(), 0);
    }
}
