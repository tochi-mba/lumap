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

    /// Returns `true` when `area_idx` is scheduled in at least two pairs (dual insets).
    #[must_use]
    pub fn has_dual_insets(&self, area_idx: usize) -> bool {
        self.assignments
            .get(area_idx)
            .is_some_and(|a| a.pairs.len() >= 2)
    }

    /// Returns the inset distance assigned to `area_idx` for `pair_idx`:
    /// `Some(small)` on its first lit pair, `Some(large)` on its second lit pair,
    /// and `None` when it stays dark in that pair.
    #[must_use]
    pub fn pair_inset_for(
        &self,
        area_idx: usize,
        pair_idx: usize,
        small: f64,
        large: f64,
    ) -> Option<f64> {
        let a = self.assignments.get(area_idx)?;
        let pos = a.pairs.iter().position(|&p| p == pair_idx)?;
        if pos == 0 {
            Some(small)
        } else {
            Some(large)
        }
    }

    /// True when pair `a` and pair `b` are separated: there is at least one pair where `a` is
    /// lit and `b` is dark.
    #[must_use]
    pub fn separates(&self, a: usize, b: usize) -> bool {
        let (Some(ca), Some(cb)) = (self.assignments.get(a), self.assignments.get(b)) else {
            return false;
        };
        ca.pairs.iter().any(|p| !cb.pairs.contains(p))
    }
}

/// Orders valid surface areas by stacking order (`z` ascending, back to front) with `id`
/// tie-breaking, dropping degenerate polygons with fewer than 3 vertices.
#[must_use]
pub fn flatten_areas(areas: &[AreaBounds]) -> Vec<AreaBounds> {
    let mut out: Vec<AreaBounds> = areas
        .iter()
        .filter(|a| a.poly.len() >= 3 && a.poly.iter().all(|p| p.is_finite()))
        .cloned()
        .collect();
    out.sort_by(|a, b| a.z.cmp(&b.z).then_with(|| a.id.cmp(&b.id)));
    out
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

fn point_seg_dist(p: Vec2, a: Vec2, b: Vec2) -> f64 {
    let ab = b - a;
    let len2 = ab.x * ab.x + ab.y * ab.y;
    if len2 <= 1e-12 {
        return p.distance(a);
    }
    let t = ((p - a).dot(ab) / len2).clamp(0.0, 1.0);
    p.distance(a + ab * t)
}

fn point_in_poly(p: Vec2, poly: &[Vec2]) -> bool {
    let n = poly.len();
    if n < 3 || !p.is_finite() {
        return false;
    }
    let mut inside = false;
    let mut j = n - 1;
    for i in 0..n {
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

fn segments_cross(a0: Vec2, a1: Vec2, b0: Vec2, b1: Vec2) -> bool {
    let d1 = (a1 - a0).cross(b0 - a0);
    let d2 = (a1 - a0).cross(b1 - a0);
    let d3 = (b1 - b0).cross(a0 - b0);
    let d4 = (b1 - b0).cross(a1 - b0);
    ((d1 > 0.0 && d2 < 0.0) || (d1 < 0.0 && d2 > 0.0))
        && ((d3 > 0.0 && d4 < 0.0) || (d3 < 0.0 && d4 > 0.0))
}

/// Shortest Euclidean distance between two closed polygons (`0.0` when overlapping or nested).
#[must_use]
pub fn polygon_gap(a: &[Vec2], b: &[Vec2]) -> f64 {
    if a.is_empty() || b.is_empty() {
        return f64::INFINITY;
    }
    if a.iter().any(|&p| point_in_poly(p, b)) || b.iter().any(|&p| point_in_poly(p, a)) {
        return 0.0;
    }
    let mut best = f64::INFINITY;
    for i in 0..a.len() {
        let (a0, a1) = (a[i], a[(i + 1) % a.len()]);
        for j in 0..b.len() {
            let (b0, b1) = (b[j], b[(j + 1) % b.len()]);
            if segments_cross(a0, a1, b0, b1) {
                return 0.0;
            }
            best = best
                .min(point_seg_dist(a0, b0, b1))
                .min(point_seg_dist(b0, a0, a1));
            if best <= 1e-9 {
                return 0.0;
            }
        }
    }
    best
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
            if bbox_gap(bi, bj) >= gap_px {
                continue;
            }
            if polygon_gap(&areas[i].poly, &areas[j].poly) < gap_px {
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
                // Pair 0 plus one dedicated pair keeps dual insets and separates both ways
                // from every colour 0..6 and from every other extra colour.
                (vec![0, 4 + (color - 6)], true)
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
            assert_eq!(plan.assignments[i].pairs.len(), 2);
            assert!(plan.has_dual_insets(i));
            let obs: Vec<bool> = (0..plan.pair_count).map(|p| plan.is_lit_in(i, p)).collect();
            assert!(plan.verify_code(i, &obs));
            let wrong: Vec<bool> = obs.iter().map(|&b| !b).collect();
            assert!(!plan.verify_code(i, &wrong));
        }
        for i in 0..7 {
            for j in (i + 1)..7 {
                assert!(plan.separates(i, j), "{i} should light without {j}");
                assert!(plan.separates(j, i), "{j} should light without {i}");
            }
        }
    }

    #[test]
    fn eight_clique_and_pair_insets_separate_every_pair_both_ways() {
        let areas: Vec<AreaBounds> = (0..8)
            .map(|i| rect(&format!("c{i}"), 0.0, 0.0, 60.0, 60.0))
            .collect();
        let plan = plan_codes(&areas, NEIGHBOUR_GAP_PX);
        assert_eq!(plan.pair_count, 6);
        for i in 0..8 {
            let p = &plan.assignments[i].pairs;
            assert_eq!(p.len(), 2);
            assert_eq!(plan.pair_inset_for(i, p[0], 6.0, 14.0), Some(6.0));
            assert_eq!(plan.pair_inset_for(i, p[1], 6.0, 14.0), Some(14.0));
            for j in 0..8 {
                if i != j {
                    assert!(plan.separates(i, j), "{i} vs {j}");
                }
            }
        }
    }

    #[test]
    fn few_colours_use_one_pair_per_colour_and_single_inset() {
        let two = vec![
            rect("a", 0.0, 0.0, 50.0, 50.0),
            rect("b", 55.0, 0.0, 105.0, 50.0),
        ];
        let plan = plan_codes(&two, NEIGHBOUR_GAP_PX);
        assert_eq!(plan.pair_count, 2);
        assert!(!plan.has_dual_insets(0));
        assert!(plan.separates(0, 1));
        assert!(plan.separates(1, 0));

        let three = vec![
            rect("a", 0.0, 0.0, 50.0, 50.0),
            rect("b", 40.0, 0.0, 90.0, 50.0),
            rect("c", 20.0, 40.0, 70.0, 90.0),
        ];
        let plan3 = plan_codes(&three, NEIGHBOUR_GAP_PX);
        assert_eq!(plan3.pair_count, 3);
        assert!(!plan3.has_dual_insets(0));
    }

    #[test]
    fn polygon_gap_and_flatten_areas_respect_geometry_and_stacking() {
        // Diagonal triangles whose bounding boxes overlap, yet edges stay > 16 px apart
        // (hypotenuses x + y = 40 and x + y = 70 are 30 / sqrt(2) ~= 21.2 px apart).
        let t1 = vec![
            Vec2::new(0.0, 0.0),
            Vec2::new(40.0, 0.0),
            Vec2::new(0.0, 40.0),
        ];
        let t2 = vec![
            Vec2::new(60.0, 10.0),
            Vec2::new(60.0, 60.0),
            Vec2::new(10.0, 60.0),
        ];
        assert!(polygon_gap(&t1, &t2) > NEIGHBOUR_GAP_PX);
        let areas = vec![
            AreaBounds {
                id: "front".into(),
                z: 5,
                poly: t2,
            },
            AreaBounds {
                id: "bad".into(),
                z: 1,
                poly: vec![Vec2::new(0.0, 0.0)],
            },
            AreaBounds {
                id: "back".into(),
                z: 0,
                poly: t1,
            },
        ];
        let flat = flatten_areas(&areas);
        assert_eq!(flat.len(), 2);
        assert_eq!(flat[0].id, "back");
        assert_eq!(flat[1].id, "front");
        let plan = plan_codes(&flat, NEIGHBOUR_GAP_PX);
        assert!(plan.neighbour_edges.is_empty());
        assert_eq!(plan.pair_count, 1);
    }
}
