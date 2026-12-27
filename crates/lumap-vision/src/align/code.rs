//! Greedy graph colouring and 2-of-4 pair coding for inset alignment light.
//!
//! Flattened areas closer than [`NEIGHBOUR_GAP_PX`] become neighbours in a graph. Smallest-last
//! greedy ordering colours planar rooms with at most 6 colours. Each colour `0..6` maps to a
//! unique 2-of-4 pair code so any two neighbours are separated in at least one pair (where one
//! lights up and the other stays dark). Any 7th+ colour gets an extra dedicated pair.

use lumap_core::geom::Vec2;

/// Distance threshold (projector pixels) below which two areas are considered neighbours.
pub const NEIGHBOUR_GAP_PX: f64 = 16.0;
/// Six unique 2-of-4 pair assignments for colours `0..6`.
const TWO_OF_FOUR: [[usize; 2]; 6] = [[0, 1], [0, 2], [0, 3], [1, 2], [1, 3], [2, 3]];

/// Flattened non-overlapping surface area in projector pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct AreaBounds {
    /// Surface identifier.
    pub id: String,
    /// Stacking order (higher sits in front).
    pub z: i32,
    /// Polygon outline in projector pixels.
    pub poly: Vec<Vec2>,
}

/// Code assignment for one surface area.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodeAssignment {
    /// Surface identifier.
    pub id: String,
    /// Assigned greedy colour index (`0..`).
    pub color: usize,
    /// Zero-based pair indices where this area is lit.
    pub pairs: Vec<usize>,
    /// True when colour `>= 6` required an extra pair beyond the base 4 pairs (8 photos).
    pub extra_pair: bool,
}

/// Complete lighting schedule separating all nearby surface areas.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodePlan {
    /// Total number of photo pairs (`2 * pair_count` photos total).
    pub pair_count: usize,
    /// Assignments aligned with the input `areas` slice.
    pub assignments: Vec<CodeAssignment>,
    /// Undirected neighbour edges `(a, b)` closer than `gap_px`.
    pub neighbour_edges: Vec<(usize, usize)>,
}

impl CodePlan {
    /// Returns true when `area_idx` should light up in `pair_idx`.
    #[must_use]
    pub fn is_lit_in(&self, area_idx: usize, pair_idx: usize) -> bool {
        self.assignments
            .get(area_idx)
            .is_some_and(|a| a.pairs.contains(&pair_idx))
    }

    /// Verifies that an observed on/off pattern matches `area_idx`'s own code.
    #[must_use]
    pub fn verify_code(&self, area_idx: usize, observed_on: &[bool]) -> bool {
        let Some(a) = self.assignments.get(area_idx) else {
            return false;
        };
        if observed_on.len() != self.pair_count {
            return false;
        }
        (0..self.pair_count).all(|p| observed_on[p] == a.pairs.contains(&p))
    }
}

fn bbox_of(poly: &[Vec2]) -> Option<[f64; 4]> {
    let first = poly.first()?;
    let (mut x0, mut y0, mut x1, mut y1) = (first.x, first.y, first.x, first.y);
    for p in poly.iter().skip(1) {
        x0 = x0.min(p.x);
        y0 = y0.min(p.y);
        x1 = x1.max(p.x);
        y1 = y1.max(p.y);
    }
    Some([x0, y0, x1, y1])
}

fn bbox_gap(a: [f64; 4], b: [f64; 4]) -> f64 {
    let dx = (a[0] - b[2]).max(b[0] - a[2]).max(0.0);
    let dy = (a[1] - b[3]).max(b[1] - a[3]).max(0.0);
    dx.hypot(dy)
}

/// Builds adjacency lists linking every pair of areas closer than `gap_px`.
#[must_use]
pub fn build_neighbour_graph(areas: &[AreaBounds], gap_px: f64) -> Vec<Vec<usize>> {
    let n = areas.len();
    let mut adj = vec![Vec::new(); n];
    let boxes: Vec<Option<[f64; 4]>> = areas.iter().map(|a| bbox_of(&a.poly)).collect();
    for i in 0..n {
        let Some(bi) = boxes[i] else {
            continue;
        };
        for j in (i + 1)..n {
            let Some(bj) = boxes[j] else {
                continue;
            };
            if bbox_gap(bi, bj) < gap_px {
                adj[i].push(j);
                adj[j].push(i);
            }
        }
    }
    adj
}

/// Smallest-last vertex colouring: repeatedly removes the vertex with fewest remaining
/// neighbours, then assigns the lowest free colour in reverse order.
fn smallest_last_colour(adj: &[Vec<usize>]) -> Vec<usize> {
    let n = adj.len();
    let mut alive = vec![true; n];
    let mut order = Vec::with_capacity(n);
    for _ in 0..n {
        let next = (0..n)
            .filter(|&i| alive[i])
            .min_by_key(|&i| adj[i].iter().filter(|&&nb| alive[nb]).count());
        if let Some(v) = next {
            alive[v] = false;
            order.push(v);
        }
    }
    let mut colors = vec![usize::MAX; n];
    for v in order.into_iter().rev() {
        let mut used = vec![false; n + 1];
        for &nb in &adj[v] {
            if colors[nb] < used.len() {
                used[colors[nb]] = true;
            }
        }
        let chosen = used.iter().position(|&u| !u).unwrap_or(0);
        colors[v] = chosen;
    }
    colors
}

/// Builds a conflict-free inset lighting schedule for `areas`.
#[must_use]
pub fn plan_codes(areas: &[AreaBounds], gap_px: f64) -> CodePlan {
    let adj = build_neighbour_graph(areas, gap_px);
    let mut neighbour_edges = Vec::new();
    for (i, nbs) in adj.iter().enumerate() {
        for &j in nbs {
            if j > i {
                neighbour_edges.push((i, j));
            }
        }
    }
    if areas.is_empty() {
        return CodePlan {
            pair_count: 0,
            assignments: Vec::new(),
            neighbour_edges,
        };
    }
    let colors = smallest_last_colour(&adj);
    let num_colors = colors.iter().copied().max().unwrap_or(0) + 1;
    let base_pairs = match num_colors {
        1 => 1,
        2 => 2,
        3 => 3,
        _ => 4,
    };
    let extra_colors = num_colors.saturating_sub(6);
    let pair_count = base_pairs + extra_colors;
    let assignments = areas
        .iter()
        .zip(colors)
        .map(|(area, color)| {
            let (pairs, extra_pair) = if num_colors <= 3 {
                (vec![color], false)
            } else if color < 6 {
                (TWO_OF_FOUR[color].to_vec(), false)
            } else {
                (vec![4 + (color - 6)], true)
            };
            CodeAssignment {
                id: area.id.clone(),
                color,
                pairs,
                extra_pair,
            }
        })
        .collect();
    CodePlan {
        pair_count,
        assignments,
        neighbour_edges,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(id: &str, x0: f64, y0: f64, x1: f64, y1: f64) -> AreaBounds {
        AreaBounds {
            id: id.into(),
            z: 0,
            poly: vec![
                Vec2::new(x0, y0),
                Vec2::new(x1, y0),
                Vec2::new(x1, y1),
                Vec2::new(x0, y1),
            ],
        }
    }

    #[test]
    fn six_touching_areas_fit_in_four_pairs_with_unique_codes() {
        let areas: Vec<AreaBounds> = (0..6)
            .map(|i| {
                let x = f64::from((i % 3) * 40);
                let y = f64::from((i / 3) * 40);
                rect(&format!("a{i}"), x, y, x + 38.0, y + 38.0)
            })
            .collect();
        let plan = plan_codes(&areas, NEIGHBOUR_GAP_PX);
        assert!(plan.pair_count <= 4, "got {} pairs", plan.pair_count);
        for &(a, b) in &plan.neighbour_edges {
            let separates =
                (0..plan.pair_count).any(|p| plan.is_lit_in(a, p) != plan.is_lit_in(b, p));
            assert!(separates, "neighbours {a} and {b} were not separated");
        }
    }

    #[test]
    fn seven_clique_allocates_extra_pair_and_verifies_codes() {
        // Seven mutually overlapping boxes force 7 distinct colours.
        let areas: Vec<AreaBounds> = (0..7)
            .map(|i| rect(&format!("c{i}"), 0.0, 0.0, 50.0, 50.0))
            .collect();
        let plan = plan_codes(&areas, NEIGHBOUR_GAP_PX);
        assert_eq!(plan.pair_count, 5);
        assert!(plan.assignments.iter().any(|a| a.extra_pair));
        for i in 0..7 {
            let obs: Vec<bool> = (0..plan.pair_count).map(|p| plan.is_lit_in(i, p)).collect();
            assert!(plan.verify_code(i, &obs));
            let wrong: Vec<bool> = obs.iter().map(|&b| !b).collect();
            assert!(!plan.verify_code(i, &wrong));
        }
    }
}
