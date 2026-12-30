//! Six-clue logistic hierarchical binary merge tree over watershed [`ObjectPiece`] leaves.
//!
//! At every step the adjacent pair with the lowest `p(border is real)` merges into a new parent
//! node, updating all remaining borders by length-weighted averages. Every node records `p_born`,
//! `p_swallowed`, and its six boundary clues so downstream pickers can explain in plain English
//! why a region stands out as an object or part.

use super::pieces::{BorderStats, ObjectPiece, PieceMap};
use std::collections::HashMap;

/// Six logistic weights predicting `p(border is real) = sigmoid(w . x + bias)`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MergeWeights {
    /// Weight on RGB colour similarity (`0..=1`; negative favors merging similar colours).
    pub color_sim: f64,
    /// Weight on mean photo edge strength (noise units; positive favors keeping apart).
    pub edge_strength: f64,
    /// Weight on depth step magnitude (positive favors keeping depth steps apart).
    pub depth_step: f64,
    /// Weight on same-plane coplanarity (`0..=1`; negative favors merging coplanar pieces).
    pub plane_coplanarity: f64,
    /// Weight on merged bounding-box compactness (`0..=1`; negative favors compact merges).
    pub compactness: f64,
    /// Weight on nesting containment (`0..=1`; negative resists swallowing nested parts early).
    pub containment: f64,
    /// Intercept term.
    pub bias: f64,
}

impl Default for MergeWeights {
    fn default() -> Self {
        Self {
            color_sim: -1.4,
            edge_strength: 0.9,
            depth_step: 4.0,
            plane_coplanarity: -1.8,
            compactness: -0.5,
            containment: 0.8,
            bias: -0.4,
        }
    }
}

/// Six normalized clues measured across the shared border of two candidate nodes.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct BoundaryClues {
    /// Colour similarity in `[0.0, 1.0]` (`1.0` = identical RGB).
    pub color_sim: f64,
    /// Mean edge magnitude along the border in noise units (`>= 0.0`).
    pub edge_strength: f64,
    /// Depth jump across the border (`>= 0.0`, `0.0` if unknown).
    pub depth_step: f64,
    /// `1.0` when both nodes lie on the same plane, `0.0` when different or unknown.
    pub plane_coplanarity: f64,
    /// Fill compactness of the merged bounding box (`0.0..=1.0`).
    pub compactness: f64,
    /// Containment ratio when one node's box lies largely inside the other (`0.0..=1.0`).
    pub containment: f64,
}

/// One node in the binary merge tree (`0..pieces.len()` are leaf pieces).
#[derive(Debug, Clone, PartialEq)]
pub struct MergeNode {
    /// Stable index into [`ObjectTree::nodes`].
    pub id: usize,
    /// Merged child node IDs (`None` for leaf pieces).
    pub children: Option<(usize, usize)>,
    /// Parent merge node ID (`None` for root).
    pub parent: Option<usize>,
    /// Leaf piece IDs covered by this node.
    pub piece_ids: Vec<usize>,
    /// Total pixel count.
    pub pixel_count: usize,
    /// Pixel bounding box `[x0, y0, x1, y1]` (exclusive `x1, y1`).
    pub bbox: [u32; 4],
    /// Area-weighted mean RGB colour (`0..=255`).
    pub mean_rgb: [f64; 3],
    /// Area-weighted mean depth when known.
    pub mean_depth: Option<f64>,
    /// Majority plane label when known.
    pub plane_label: Option<u16>,
    /// Mean photo edge strength along this node's border (noise units).
    pub mean_boundary_edge: f64,
    /// Merge probability at which this branch was formed (`0.0` for leaves).
    pub p_born: f64,
    /// Merge probability at which this branch was swallowed into its parent (`1.0` for root).
    pub p_swallowed: f64,
    /// Calibrated confidence that merged children belong together (`1.0 - p_born`).
    pub merge_confidence: f64,
    /// Six clues recorded when this node was swallowed.
    pub clues_at_swallow: BoundaryClues,
    /// Depth difference relative to the largest background node (`> 0` = closer/in front).
    pub wall_depth_gap: f64,
    /// True when this node shares the same plane label as its parent.
    pub same_plane_as_parent: bool,
}

/// Complete hierarchical binary merge tree produced by [`build_tree_from_pieces`].
#[derive(Debug, Clone, PartialEq)]
pub struct ObjectTree {
    /// Image width in pixels.
    pub width: u32,
    /// Image height in pixels.
    pub height: u32,
    /// Original watershed pieces (corresponding to nodes `0..pieces.len()`).
    pub pieces: Vec<ObjectPiece>,
    /// Row-major leaf piece label at every pixel (`width * height`).
    pub leaf_labels: Vec<usize>,
    /// All leaf and merged nodes.
    pub nodes: Vec<MergeNode>,
    /// Root node ID (`None` for empty images).
    pub root: Option<usize>,
    /// Noise floor used when scoring boundary edges.
    pub noise_floor: f64,
    /// Weights used during merging.
    pub weights: MergeWeights,
}

impl ObjectTree {
    /// Looks up a node by index.
    #[must_use]
    pub fn node(&self, id: usize) -> Option<&MergeNode> {
        self.nodes.get(id)
    }

    /// Branch lifetime `p_swallowed - p_born`.
    #[must_use]
    pub fn lifetime(&self, id: usize) -> f64 {
        self.nodes
            .get(id)
            .map_or(0.0, |n| (n.p_swallowed - n.p_born).max(0.0))
    }

    /// Returns the leaf piece node ID under pixel `(x, y)`.
    #[must_use]
    pub fn leaf_at(&self, x: u32, y: u32) -> Option<usize> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let idx = (y as usize) * (self.width as usize) + (x as usize);
        self.leaf_labels.get(idx).copied()
    }
}

/// Logistic probability that a shared border is a real object boundary (`0.0..=1.0`).
#[must_use]
pub fn merge_probability(clues: &BoundaryClues, w: &MergeWeights) -> f64 {
    let z = w.color_sim * clues.color_sim
        + w.edge_strength * clues.edge_strength.min(12.0)
        + w.depth_step * clues.depth_step.min(5.0)
        + w.plane_coplanarity * clues.plane_coplanarity
        + w.compactness * clues.compactness
        + w.containment * clues.containment
        + w.bias;
    1.0 / (1.0 + (-z).exp())
}

fn union_bbox(a: [u32; 4], b: [u32; 4]) -> [u32; 4] {
    [
        a[0].min(b[0]),
        a[1].min(b[1]),
        a[2].max(b[2]),
        a[3].max(b[3]),
    ]
}

fn box_area(b: [u32; 4]) -> f64 {
    f64::from(b[2].saturating_sub(b[0])) * f64::from(b[3].saturating_sub(b[1]))
}

fn box_containment(a: [u32; 4], b: [u32; 4]) -> f64 {
    let ix = f64::from(a[2].min(b[2]).saturating_sub(a[0].max(b[0])));
    let iy = f64::from(a[3].min(b[3]).saturating_sub(a[1].max(b[1])));
    let inter = ix * iy;
    let small = box_area(a).min(box_area(b)).max(1.0);
    (inter / small).clamp(0.0, 1.0)
}

fn compute_clues(
    a: &MergeNode,
    b: &MergeNode,
    edge_len_norm: f64,
    depth_gap: f64,
) -> BoundaryClues {
    let dr = a.mean_rgb[0] - b.mean_rgb[0];
    let dg = a.mean_rgb[1] - b.mean_rgb[1];
    let db = a.mean_rgb[2] - b.mean_rgb[2];
    let dist = (dr * dr + dg * dg + db * db).sqrt() / (255.0 * 3.0_f64.sqrt());
    let color_sim = (1.0 - dist).clamp(0.0, 1.0);
    let plane_coplanarity = match (a.plane_label, b.plane_label) {
        (Some(pa), Some(pb)) if pa == pb => 1.0,
        _ => 0.0,
    };
    let node_depth_gap = match (a.mean_depth, b.mean_depth) {
        (Some(da), Some(db)) => (da - db).abs(),
        _ => 0.0,
    };
    let depth_step = depth_gap.max(node_depth_gap);
    let ub = union_bbox(a.bbox, b.bbox);
    let compactness =
        ((a.pixel_count + b.pixel_count) as f64 / box_area(ub).max(1.0)).clamp(0.0, 1.0);
    let containment = box_containment(a.bbox, b.bbox);
    BoundaryClues {
        color_sim,
        edge_strength: edge_len_norm,
        depth_step,
        plane_coplanarity,
        compactness,
        containment,
    }
}

/// Builds a hierarchical binary merge tree bottom-up from `piece_map` using `weights`.
#[must_use]
pub fn build_tree_from_pieces(piece_map: PieceMap, weights: MergeWeights) -> ObjectTree {
    let n_leaves = piece_map.pieces.len();
    let mut nodes: Vec<MergeNode> = piece_map
        .pieces
        .iter()
        .map(|p| MergeNode {
            id: p.id,
            children: None,
            parent: None,
            piece_ids: vec![p.id],
            pixel_count: p.pixel_count,
            bbox: p.bbox,
            mean_rgb: p.mean_rgb,
            mean_depth: p.mean_depth,
            plane_label: p.plane_label,
            mean_boundary_edge: p.mean_boundary_edge,
            p_born: 0.0,
            p_swallowed: 1.0,
            merge_confidence: 1.0,
            clues_at_swallow: BoundaryClues::default(),
            wall_depth_gap: 0.0,
            same_plane_as_parent: false,
        })
        .collect();
    let mut alive = vec![true; n_leaves];
    let mut borders: HashMap<(usize, usize), BorderStats> = piece_map
        .borders
        .iter()
        .copied()
        .map(|b| ((b.a.min(b.b), b.a.max(b.b)), b))
        .collect();

    loop {
        let mut best: Option<(f64, usize, usize, BoundaryClues)> = None;
        for (&(a, b), bs) in &borders {
            if !alive[a] || !alive[b] {
                continue;
            }
            let clues = compute_clues(
                &nodes[a],
                &nodes[b],
                bs.mean_edge_strength,
                bs.mean_depth_gap,
            );
            let p = merge_probability(&clues, &weights);
            if best.is_none_or(|(bp, _, _, _)| p < bp) {
                best = Some((p, a, b, clues));
            }
        }
        let Some((p_merge, a, b, clues)) = best else {
            // Link disconnected components cleanly at probability 1.0 if any remain.
            let roots: Vec<usize> = (0..nodes.len()).filter(|&i| alive[i]).collect();
            if roots.len() <= 1 {
                break;
            }
            let (ra, rb) = (roots[0], roots[1]);
            let parent_id = merge_two(
                &mut nodes,
                &mut alive,
                ra,
                rb,
                1.0,
                BoundaryClues::default(),
            );
            alive.push(true);
            let _ = parent_id;
            continue;
        };
        let parent_id = merge_two(&mut nodes, &mut alive, a, b, p_merge, clues);
        alive.push(true);
        relink_borders(&mut borders, a, b, parent_id);
    }

    let root = (0..nodes.len()).rev().find(|&i| alive[i]);
    annotate_context(&mut nodes, root);
    ObjectTree {
        width: piece_map.width,
        height: piece_map.height,
        pieces: piece_map.pieces,
        leaf_labels: piece_map.labels,
        nodes,
        root,
        noise_floor: piece_map.noise_floor,
        weights,
    }
}

fn merge_two(
    nodes: &mut Vec<MergeNode>,
    alive: &mut [bool],
    a: usize,
    b: usize,
    p_merge: f64,
    clues: BoundaryClues,
) -> usize {
    let id = nodes.len();
    alive[a] = false;
    alive[b] = false;
    let na = &nodes[a];
    let nb = &nodes[b];
    let total_px = na.pixel_count + nb.pixel_count;
    let wa = na.pixel_count as f64 / total_px.max(1) as f64;
    let wb = nb.pixel_count as f64 / total_px.max(1) as f64;
    let mean_rgb = [0, 1, 2].map(|c| na.mean_rgb[c] * wa + nb.mean_rgb[c] * wb);
    let mean_depth = match (na.mean_depth, nb.mean_depth) {
        (Some(da), Some(db)) => Some(da * wa + db * wb),
        (Some(d), None) | (None, Some(d)) => Some(d),
        (None, None) => None,
    };
    let plane_label = if na.pixel_count >= nb.pixel_count {
        na.plane_label.or(nb.plane_label)
    } else {
        nb.plane_label.or(na.plane_label)
    };
    let mut piece_ids = na.piece_ids.clone();
    piece_ids.extend_from_slice(&nb.piece_ids);
    let bbox = union_bbox(na.bbox, nb.bbox);
    let mean_boundary_edge = (na.mean_boundary_edge + nb.mean_boundary_edge) * 0.5;
    nodes[a].parent = Some(id);
    nodes[a].p_swallowed = p_merge;
    nodes[a].clues_at_swallow = clues;
    nodes[b].parent = Some(id);
    nodes[b].p_swallowed = p_merge;
    nodes[b].clues_at_swallow = clues;
    nodes.push(MergeNode {
        id,
        children: Some((a, b)),
        parent: None,
        piece_ids,
        pixel_count: total_px,
        bbox,
        mean_rgb,
        mean_depth,
        plane_label,
        mean_boundary_edge,
        p_born: p_merge,
        p_swallowed: 1.0,
        merge_confidence: (1.0 - p_merge).clamp(0.0, 1.0),
        clues_at_swallow: BoundaryClues::default(),
        wall_depth_gap: 0.0,
        same_plane_as_parent: false,
    });
    id
}

fn relink_borders(
    borders: &mut HashMap<(usize, usize), BorderStats>,
    a: usize,
    b: usize,
    parent_id: usize,
) {
    let mut updates: Vec<(usize, BorderStats)> = Vec::new();
    let old_keys: Vec<(usize, usize)> = borders
        .keys()
        .copied()
        .filter(|&(x, y)| x == a || y == a || x == b || y == b)
        .collect();
    for key in old_keys {
        let Some(bs) = borders.remove(&key) else {
            continue;
        };
        if key == (a.min(b), a.max(b)) {
            continue;
        }
        let other = if key.0 == a || key.0 == b {
            key.1
        } else {
            key.0
        };
        updates.push((other, bs));
    }
    for (other, bs) in updates {
        let key = (other.min(parent_id), other.max(parent_id));
        if let Some(existing) = borders.get_mut(&key) {
            let total_len = existing.len_sum(bs.length_px);
            let w0 = existing.length_px as f64 / total_len as f64;
            let w1 = bs.length_px as f64 / total_len as f64;
            existing.mean_edge_strength =
                existing.mean_edge_strength * w0 + bs.mean_edge_strength * w1;
            existing.max_edge_strength = existing.max_edge_strength.max(bs.max_edge_strength);
            existing.mean_depth_gap = existing.mean_depth_gap * w0 + bs.mean_depth_gap * w1;
            existing.plane_disagree = existing.plane_disagree * w0 + bs.plane_disagree * w1;
            existing.length_px = total_len;
        } else {
            borders.insert(
                key,
                BorderStats {
                    a: key.0,
                    b: key.1,
                    ..bs
                },
            );
        }
    }
}

trait LenSum {
    fn len_sum(&self, add: usize) -> usize;
}

impl LenSum for BorderStats {
    fn len_sum(&self, add: usize) -> usize {
        self.length_px.saturating_add(add).max(1)
    }
}

fn annotate_context(nodes: &mut [MergeNode], root: Option<usize>) {
    let ref_depth = root.and_then(|r| nodes.get(r)).and_then(|n| n.mean_depth);
    // Prefer the largest leaf piece's depth as the background wall depth when present.
    let bg_depth = nodes
        .iter()
        .filter(|n| n.children.is_none() && n.mean_depth.is_some())
        .max_by_key(|n| n.pixel_count)
        .and_then(|n| n.mean_depth)
        .or(ref_depth);
    for i in 0..nodes.len() {
        let my_depth = nodes[i].mean_depth;
        if let (Some(bg), Some(d)) = (bg_depth, my_depth) {
            nodes[i].wall_depth_gap = bg - d;
        }
        let parent_plane = nodes[i]
            .parent
            .and_then(|p| nodes.get(p))
            .and_then(|p| p.plane_label);
        nodes[i].same_plane_as_parent =
            matches!((nodes[i].plane_label, parent_plane), (Some(a), Some(b)) if a == b);
    }
}
