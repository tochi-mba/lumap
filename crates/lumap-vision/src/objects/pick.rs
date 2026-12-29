//! Nested-branch candidate selection from an [`ObjectTree`] with plain-English reasons.

use super::tree::{MergeNode, ObjectTree};
use std::collections::{HashMap, HashSet};

/// Plain-English hint shown on hover when a picked part has an enclosing parent object.
pub const SECOND_CLICK_HINT: &str = "Click again for the whole thing.";
/// Plain-English notice shown when fewer than three planes exist and colour-only fallback runs.
pub const COLOUR_ONLY_NOTICE: &str = "Found by colour only";

/// True when the scene has fewer than three planes and should fall back to colour-only finding.
#[must_use]
pub const fn fallback_needed(plane_count: usize) -> bool {
    plane_count < 3
}

/// Returns [`SECOND_CLICK_HINT`] when `picked` has an enclosing parent branch.
#[must_use]
pub const fn second_click_hint(picked: &PickedObject) -> Option<&'static str> {
    if picked.parent_node_id.is_some() {
        Some(SECOND_CLICK_HINT)
    } else {
        None
    }
}

fn candidate_contains(tree: &ObjectTree, cand: &PickedObject, x: u32, y: u32) -> bool {
    if x < cand.bbox[0] || x >= cand.bbox[2] || y < cand.bbox[1] || y >= cand.bbox[3] {
        return false;
    }
    match (tree.leaf_at(x, y), tree.node(cand.node_id)) {
        (Some(leaf), Some(node)) => node.piece_ids.contains(&leaf),
        _ => true,
    }
}

/// Selects the object branch under camera pixel `(x, y)`.
///
/// The first click (`current` is `None`, or outside `current`) picks the smallest candidate branch
/// under the pointer (for example a door panel). Passing that node back as `current` steps up to
/// its enclosing parent branch (for example the door), staying on the top-level parent once
/// reached.
#[must_use]
pub fn pick_at_click<'a>(
    tree: &ObjectTree,
    candidates: &'a [PickedObject],
    x: u32,
    y: u32,
    current: Option<usize>,
) -> Option<&'a PickedObject> {
    if let Some(cur_id) = current {
        if let Some(cur) = candidates
            .iter()
            .find(|c| c.node_id == cur_id && candidate_contains(tree, c, x, y))
        {
            if let Some(pid) = cur.parent_node_id {
                if let Some(parent) = candidates.iter().find(|c| c.node_id == pid) {
                    return Some(parent);
                }
            }
            return Some(cur);
        }
    }
    candidates
        .iter()
        .filter(|c| candidate_contains(tree, c, x, y))
        .min_by_key(|c| (c.pixel_count, std::cmp::Reverse(c.depth_level)))
}

/// Maximum nesting depth kept among picked object/part branches.
pub const MAX_NEST_DEPTH: usize = 3;
/// Bounding-box `IoU` above which two candidates on the same plane are treated as duplicates.
pub const DUPLICATE_IOU: f64 = 0.80;
/// Minimum branch lifetime (`p_swallowed - p_born`) for an object candidate.
pub const MIN_BRANCH_LIFETIME: f64 = 0.30;
/// Strong swallow probability allowing a nested part inside a parent to qualify.
pub const STRONG_BOUNDARY_PROB: f64 = 0.65;

/// One ranked object or part branch selected from an [`ObjectTree`].
#[derive(Debug, Clone, PartialEq)]
pub struct PickedObject {
    /// Node index inside [`ObjectTree::nodes`].
    pub node_id: usize,
    /// Enclosing picked ancestor node ID (for example panel -> door).
    pub parent_node_id: Option<usize>,
    /// Nesting level (`0` = top-level object, `1` = part inside object, up to [`MAX_NEST_DEPTH`]).
    pub depth_level: usize,
    /// Pixel bounding box `[x0, y0, x1, y1]` (exclusive `x1, y1`).
    pub bbox: [u32; 4],
    /// Total pixel area inside this object.
    pub pixel_count: usize,
    /// Internal ranking score (never shown directly to users).
    pub score: f64,
    /// Branch lifetime `p_swallowed - p_born`.
    pub lifetime: f64,
    /// Majority plane label when known.
    pub plane_label: Option<u16>,
    /// True when the boundary edge is faint or uncertain.
    pub unsure_edge: bool,
    /// Plain-English explanation of why this region is one thing (never solver jargon).
    pub reason: String,
}

fn bbox_iou(a: [u32; 4], b: [u32; 4]) -> f64 {
    let ix = f64::from(a[2].min(b[2]).saturating_sub(a[0].max(b[0])));
    let iy = f64::from(a[3].min(b[3]).saturating_sub(a[1].max(b[1])));
    let inter = ix * iy;
    let aa = f64::from(a[2].saturating_sub(a[0])) * f64::from(a[3].saturating_sub(a[1]));
    let ab = f64::from(b[2].saturating_sub(b[0])) * f64::from(b[3].saturating_sub(b[1]));
    inter / (aa + ab - inter).max(1.0)
}

fn plain_reason(node: &MergeNode, unsure_edge: bool) -> String {
    let mut base = if node.wall_depth_gap > 0.05 {
        let cm = (node.wall_depth_gap * 100.0).round().max(1.0);
        format!("Stands {cm:.0} cm in front of the wall")
    } else if node.same_plane_as_parent {
        "Same surface, different paint".into()
    } else if node.clues_at_swallow.plane_coplanarity < 0.5 && node.plane_label.is_some() {
        "Different angle from the wall".into()
    } else if node.clues_at_swallow.color_sim < 0.85 {
        "Clear colour boundary".into()
    } else {
        "Clear edge around this shape".into()
    };
    if unsure_edge {
        base.push_str(" (not sure of the edge)");
    }
    base
}

fn is_background(node: &MergeNode, width: u32, height: u32) -> bool {
    let total_px = (width as usize).saturating_mul(height as usize);
    if total_px == 0 {
        return true;
    }
    let spans_frame =
        node.bbox[0] == 0 && node.bbox[1] == 0 && node.bbox[2] >= width && node.bbox[3] >= height;
    let area_frac = node.pixel_count as f64 / total_px as f64;
    spans_frame || area_frac >= 0.85
}

fn qualifies(node: &MergeNode, tree: &ObjectTree, min_area_px: usize) -> bool {
    if Some(node.id) == tree.root
        || node.pixel_count < min_area_px
        || is_background(node, tree.width, tree.height)
    {
        return false;
    }
    let lifetime = (node.p_swallowed - node.p_born).max(0.0);
    let strong_boundary = node.p_swallowed >= STRONG_BOUNDARY_PROB;
    let has_clue = node.mean_boundary_edge >= 1.2
        || node.clues_at_swallow.depth_step > 0.03
        || node.wall_depth_gap > 0.05;
    (lifetime >= MIN_BRANCH_LIFETIME || strong_boundary) && has_clue
}

fn is_nested_inside(inner: [u32; 4], outer: [u32; 4]) -> bool {
    inner[0] >= outer[0]
        && inner[1] >= outer[1]
        && inner[2] <= outer[2]
        && inner[3] <= outer[3]
        && inner != outer
}

/// Picks ranked non-duplicate object and part branches from `tree`, linking nested parts to
/// their enclosing picked ancestor (up to [`MAX_NEST_DEPTH`] deep).
#[must_use]
pub fn pick_candidates(tree: &ObjectTree, min_area_px: usize) -> Vec<PickedObject> {
    if tree.nodes.is_empty() {
        return Vec::new();
    }
    let mut raw: Vec<(f64, &MergeNode)> = tree
        .nodes
        .iter()
        .filter(|n| qualifies(n, tree, min_area_px))
        .map(|n| {
            let lifetime = (n.p_swallowed - n.p_born).max(0.0);
            let edge_term = (n.mean_boundary_edge / 6.0).clamp(0.0, 1.0);
            let depth_term = if n.wall_depth_gap > 0.05 { 0.4 } else { 0.0 };
            let score = 0.55 * n.p_swallowed + 0.35 * lifetime + 0.25 * edge_term + depth_term;
            (score, n)
        })
        .collect();
    raw.sort_by(|a, b| {
        b.0.total_cmp(&a.0)
            .then_with(|| a.1.pixel_count.cmp(&b.1.pixel_count))
    });

    let mut kept: Vec<(f64, &MergeNode)> = Vec::new();
    for (score, node) in raw {
        let is_dup = kept.iter().any(|(_, prev)| {
            prev.plane_label == node.plane_label && bbox_iou(prev.bbox, node.bbox) >= DUPLICATE_IOU
        });
        if !is_dup {
            kept.push((score, node));
        }
    }
    let kept_ids: HashSet<usize> = kept.iter().map(|(_, n)| n.id).collect();
    let kept_by_id: HashMap<usize, &MergeNode> = kept.iter().map(|(_, n)| (n.id, *n)).collect();

    // Find each picked node's nearest enclosing picked ancestor (walking the tree or bbox).
    let find_parent = |node: &MergeNode| -> Option<usize> {
        let mut cur = node.parent;
        let mut hops = 0usize;
        while let Some(pid) = cur {
            if kept_ids.contains(&pid) {
                return Some(pid);
            }
            hops += 1;
            if hops > tree.nodes.len() {
                break;
            }
            cur = tree.node(pid).and_then(|p| p.parent);
        }
        kept_by_id
            .values()
            .filter(|other| other.id != node.id && is_nested_inside(node.bbox, other.bbox))
            .min_by_key(|other| other.pixel_count)
            .map(|other| other.id)
    };

    let mut parents: HashMap<usize, Option<usize>> = HashMap::new();
    for &(_, node) in &kept {
        parents.insert(node.id, find_parent(node));
    }

    let depth_of = |id: usize| -> usize {
        let mut d = 0usize;
        let mut cur = parents.get(&id).copied().flatten();
        while let Some(pid) = cur {
            d += 1;
            if d > MAX_NEST_DEPTH + 2 {
                break;
            }
            cur = parents.get(&pid).copied().flatten();
        }
        d
    };

    kept.into_iter()
        .filter_map(|(score, node)| {
            let depth_level = depth_of(node.id);
            if depth_level > MAX_NEST_DEPTH {
                return None;
            }
            let unsure_edge = node.mean_boundary_edge < 2.0;
            Some(PickedObject {
                node_id: node.id,
                parent_node_id: parents.get(&node.id).copied().flatten(),
                depth_level,
                bbox: node.bbox,
                pixel_count: node.pixel_count,
                score,
                lifetime: (node.p_swallowed - node.p_born).max(0.0),
                plane_label: node.plane_label,
                unsure_edge,
                reason: plain_reason(node, unsure_edge),
            })
        })
        .collect()
}
