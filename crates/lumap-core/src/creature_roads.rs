//! Pure-Rust road graph, trip planner, and clock-driven state for room creatures.
//!
//! A creature moves across a graph of ledges, edges, leaps, and hidden passages built from a
//! room scan (or mapped surface outlines). Every leg takes its real length divided by its speed,
//! including hidden legs, so a creature never teleports straight from one place to another.
//! Given `(date_day, hour_secs, seed)`, [`creature_state_at`] returns the exact same spot after
//! any restart without storing runtime state.

use std::collections::BTreeMap;

/// How a creature travels along one road edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RoadKind {
    /// Walking across a level ledge, floor, or surface edge.
    Walk,
    /// Climbing along a vertical edge or side frame.
    Climb,
    /// Leaping across a gap within the edge's `max_leap` limit.
    Leap,
    /// Travelling out of sight behind cover; still takes `real_length / speed` seconds.
    Hidden,
}

impl RoadKind {
    /// Plain-English label for this road type.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Walk => "walk",
            Self::Climb => "climb",
            Self::Leap => "leap",
            Self::Hidden => "hidden",
        }
    }
}

/// One junction on the room's road graph.
#[derive(Debug, Clone, PartialEq)]
pub struct RoadNode {
    /// Stable node identifier within its [`RoadGraph`].
    pub id: u32,
    /// Horizontal position in room or projector coordinates.
    pub x: f64,
    /// Vertical position in room or projector coordinates.
    pub y: f64,
    /// Optional human-readable anchor name (for example, `"shelf-left"`).
    pub label: String,
}

impl RoadNode {
    /// Straight-line distance between two nodes.
    #[must_use]
    pub fn distance_to(&self, other: &Self) -> f64 {
        (self.x - other.x).hypot(self.y - other.y)
    }
}

/// One directed connection between two [`RoadNode`] endpoints.
#[derive(Debug, Clone, PartialEq)]
pub struct RoadEdge {
    /// Starting node id.
    pub from: u32,
    /// Destination node id.
    pub to: u32,
    /// Movement style along this edge.
    pub kind: RoadKind,
    /// Physical or projected travel distance (same units as `speed`).
    pub real_length: f64,
    /// Travel speed along this edge (strictly positive, same units per second).
    pub speed: f64,
    /// Maximum allowed leap distance for [`RoadKind::Leap`] edges.
    pub max_leap: Option<f64>,
}

impl RoadEdge {
    /// Whether this edge satisfies leap-distance rules. Non-leap edges always return `true`.
    #[must_use]
    pub fn is_valid_leap(&self) -> bool {
        if self.kind != RoadKind::Leap {
            return true;
        }
        self.max_leap.is_some_and(|cap| {
            cap.is_finite()
                && cap >= 0.0
                && self.real_length.is_finite()
                && self.real_length >= 0.0
                && self.real_length <= cap
        })
    }

    /// Travel time in seconds (`real_length / speed`). Hidden legs obey this exact formula.
    #[must_use]
    pub fn duration_s(&self) -> f64 {
        if !self.real_length.is_finite() || !self.speed.is_finite() || self.speed <= 0.0 {
            return 0.0;
        }
        (self.real_length.max(0.0)) / self.speed
    }

    /// True when endpoints are valid and length, speed, and leap limits pass checks.
    #[must_use]
    pub fn is_usable(&self) -> bool {
        self.real_length.is_finite()
            && self.real_length >= 0.0
            && self.speed.is_finite()
            && self.speed > 0.0
            && self.is_valid_leap()
    }
}

/// Reason a [`RoadEdge`] or [`RoadGraph`] failed validation.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum RoadGraphError {
    /// An edge references a node id not present in the graph.
    #[error("road edge references unknown node {0}")]
    UnknownNode(u32),
    /// Edge length is negative or non-finite.
    #[error("road edge length must be finite and non-negative")]
    InvalidLength,
    /// Edge speed is zero, negative, or non-finite.
    #[error("road edge speed must be finite and greater than zero")]
    InvalidSpeed,
    /// A leap edge exceeds its allowed `max_leap` distance (or lacks one).
    #[error("leap from {from} to {to} of {length:.3} exceeds max_leap {max_leap:?}")]
    LeapTooLong {
        /// Starting node id.
        from: u32,
        /// Destination node id.
        to: u32,
        /// Requested leap length.
        length: f64,
        /// Configured leap limit, if any.
        max_leap: Option<f64>,
    },
}

/// Directed graph of walkable, climbable, leapable, and hidden routes in a room.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RoadGraph {
    nodes: Vec<RoadNode>,
    edges: Vec<RoadEdge>,
}

impl RoadGraph {
    /// Creates an empty road graph.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a node (replacing any existing node with the same id).
    pub fn add_node(&mut self, node: RoadNode) {
        if let Some(slot) = self.nodes.iter_mut().find(|n| n.id == node.id) {
            *slot = node;
        } else {
            self.nodes.push(node);
        }
    }

    /// Validates and adds an edge to the graph.
    pub fn add_edge(&mut self, edge: RoadEdge) -> Result<(), RoadGraphError> {
        self.check_edge(&edge)?;
        self.edges.push(edge);
        Ok(())
    }

    /// All nodes in insertion order.
    #[must_use]
    pub fn nodes(&self) -> &[RoadNode] {
        &self.nodes
    }

    /// All edges in insertion order.
    #[must_use]
    pub fn edges(&self) -> &[RoadEdge] {
        &self.edges
    }

    /// Looks up a node by id.
    #[must_use]
    pub fn node(&self, id: u32) -> Option<&RoadNode> {
        self.nodes.iter().find(|n| n.id == id)
    }

    /// All outgoing edges from `node_id`.
    #[must_use]
    pub fn edges_from(&self, node_id: u32) -> Vec<&RoadEdge> {
        self.edges.iter().filter(|e| e.from == node_id).collect()
    }

    /// Checks every edge in the graph for known nodes, finite positive speeds, and leap limits.
    pub fn validate(&self) -> Result<(), RoadGraphError> {
        for edge in &self.edges {
            self.check_edge(edge)?;
        }
        Ok(())
    }

    fn check_edge(&self, edge: &RoadEdge) -> Result<(), RoadGraphError> {
        if self.node(edge.from).is_none() {
            return Err(RoadGraphError::UnknownNode(edge.from));
        }
        if self.node(edge.to).is_none() {
            return Err(RoadGraphError::UnknownNode(edge.to));
        }
        if !edge.real_length.is_finite() || edge.real_length < 0.0 {
            return Err(RoadGraphError::InvalidLength);
        }
        if !edge.speed.is_finite() || edge.speed <= 0.0 {
            return Err(RoadGraphError::InvalidSpeed);
        }
        if !edge.is_valid_leap() {
            return Err(RoadGraphError::LeapTooLong {
                from: edge.from,
                to: edge.to,
                length: edge.real_length,
                max_leap: edge.max_leap,
            });
        }
        Ok(())
    }
}

/// One timed leg of a planned [`CreatureTrip`].
#[derive(Debug, Clone, PartialEq)]
pub struct TripLeg {
    /// Starting node id.
    pub from: u32,
    /// Destination node id.
    pub to: u32,
    /// How the creature moves along this leg.
    pub kind: RoadKind,
    /// Real length travelled on this leg.
    pub real_length: f64,
    /// Speed along this leg.
    pub speed: f64,
    /// Elapsed time when this leg starts within the trip (seconds).
    pub start_s: f64,
    /// Exact travel duration (`real_length / speed`, seconds).
    pub duration_s: f64,
}

impl TripLeg {
    /// Elapsed time when this leg ends within the trip (seconds).
    #[must_use]
    pub fn end_s(&self) -> f64 {
        self.start_s + self.duration_s
    }
}

/// Ordered sequence of valid legs from a start node to a goal node.
#[derive(Debug, Clone, PartialEq)]
pub struct CreatureTrip {
    /// Legs in travel order.
    pub legs: Vec<TripLeg>,
    /// Sum of every leg's `duration_s` (seconds).
    pub total_duration_s: f64,
}

impl CreatureTrip {
    /// Returns the active leg and normalized progress (`0.0..=1.0`) at `elapsed_s`.
    #[must_use]
    pub fn leg_at(&self, elapsed_s: f64) -> Option<(&TripLeg, f64)> {
        if self.legs.is_empty() {
            return None;
        }
        let t = if elapsed_s.is_finite() {
            elapsed_s.clamp(0.0, self.total_duration_s)
        } else {
            0.0
        };
        for leg in &self.legs {
            if t <= leg.end_s() || std::ptr::eq(leg, self.legs.last()?) {
                let p = if leg.duration_s > 0.0 {
                    ((t - leg.start_s) / leg.duration_s).clamp(0.0, 1.0)
                } else {
                    1.0
                };
                return Some((leg, p));
            }
        }
        None
    }
}

/// Deterministic position and visibility of a creature at a specific date and hour.
#[derive(Debug, Clone, PartialEq)]
pub struct CreatureSpot {
    /// Calendar day key passed in.
    pub date_day: i64,
    /// Normalized seconds since midnight (`0.0..86_400.0`).
    pub hour_secs: f64,
    /// Node the creature is leaving (or resting on).
    pub from: u32,
    /// Node the creature is heading toward (equals `from` while resting).
    pub to: u32,
    /// Movement style on the current leg.
    pub kind: RoadKind,
    /// Progress along the current leg (`0.0..=1.0`).
    pub progress: f64,
    /// Interpolated horizontal position.
    pub x: f64,
    /// Interpolated vertical position.
    pub y: f64,
    /// True while traversing a [`RoadKind::Hidden`] leg.
    pub hidden: bool,
}

/// Plans the fastest valid route from `start` to `goal` using only usable edges.
///
/// Any [`RoadKind::Leap`] edge exceeding its `max_leap` is ignored. Returns `None` if either
/// endpoint is missing or no valid route exists.
#[must_use]
pub fn plan_trip(graph: &RoadGraph, start: u32, goal: u32) -> Option<CreatureTrip> {
    graph.node(start)?;
    graph.node(goal)?;
    if start == goal {
        return Some(CreatureTrip {
            legs: Vec::new(),
            total_duration_s: 0.0,
        });
    }

    let mut dist: BTreeMap<u32, f64> = BTreeMap::new();
    let mut prev: BTreeMap<u32, (u32, usize)> = BTreeMap::new();
    let mut open: Vec<(u32, f64)> = vec![(start, 0.0)];
    dist.insert(start, 0.0);

    while let Some((best_idx, &(node_id, cost))) = open
        .iter()
        .enumerate()
        .min_by(|a, b| a.1 .1.total_cmp(&b.1 .1))
    {
        open.swap_remove(best_idx);
        if dist.get(&node_id).is_some_and(|&d| cost > d) {
            continue;
        }
        if node_id == goal {
            break;
        }
        for (edge_idx, edge) in graph.edges().iter().enumerate() {
            if edge.from != node_id || !edge.is_usable() || graph.node(edge.to).is_none() {
                continue;
            }
            let next_cost = cost + edge.duration_s();
            if dist.get(&edge.to).is_none_or(|&cur| next_cost < cur) {
                dist.insert(edge.to, next_cost);
                prev.insert(edge.to, (node_id, edge_idx));
                open.push((edge.to, next_cost));
            }
        }
    }

    if !prev.contains_key(&goal) {
        return None;
    }
    let mut rev_indices = Vec::new();
    let mut cursor = goal;
    while cursor != start {
        let &(parent, edge_idx) = prev.get(&cursor)?;
        rev_indices.push(edge_idx);
        cursor = parent;
    }
    rev_indices.reverse();

    let mut legs = Vec::with_capacity(rev_indices.len());
    let mut elapsed = 0.0;
    for edge_idx in rev_indices {
        let edge = graph.edges().get(edge_idx)?;
        let duration_s = edge.duration_s();
        legs.push(TripLeg {
            from: edge.from,
            to: edge.to,
            kind: edge.kind,
            real_length: edge.real_length,
            speed: edge.speed,
            start_s: elapsed,
            duration_s,
        });
        elapsed += duration_s;
    }
    Some(CreatureTrip {
        legs,
        total_duration_s: elapsed,
    })
}

/// Deterministic PRNG step (`SplitMix64`) used for reproducible daily schedules.
fn mix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

/// Computes the creature's exact spot at `(date_day, hour_secs)` for `seed`.
///
/// The schedule is derived purely from `(date_day, seed)` starting at midnight, so restarting
/// the app at any hour puts the creature back on the exact same road position.
#[must_use]
pub fn creature_state_at(
    graph: &RoadGraph,
    date_day: i64,
    hour_secs: f64,
    seed: u64,
) -> Option<CreatureSpot> {
    let nodes = graph.nodes();
    if nodes.is_empty() {
        return None;
    }
    let day_s = if hour_secs.is_finite() {
        hour_secs.rem_euclid(86_400.0)
    } else {
        0.0
    };
    let day_key = seed ^ (date_day as u64).wrapping_mul(0xD6E8_FEB8_6659_FD93);
    let mut current_idx = (mix64(day_key) as usize) % nodes.len();
    let mut clock = 0.0;

    if nodes.len() == 1 {
        let n = &nodes[current_idx];
        return Some(CreatureSpot {
            date_day,
            hour_secs: day_s,
            from: n.id,
            to: n.id,
            kind: RoadKind::Walk,
            progress: 0.0,
            x: n.x,
            y: n.y,
            hidden: false,
        });
    }

    for step in 0..512u64 {
        let pick = mix64(day_key.wrapping_add(step.wrapping_mul(17).wrapping_add(1)));
        let mut goal_idx = (pick as usize) % nodes.len();
        if goal_idx == current_idx {
            goal_idx = (goal_idx + 1) % nodes.len();
        }
        let start_id = nodes[current_idx].id;
        let goal_id = nodes[goal_idx].id;
        if let Some(trip) = plan_trip(graph, start_id, goal_id) {
            if trip.total_duration_s > 0.0 && clock + trip.total_duration_s >= day_s {
                let (leg, progress) = trip.leg_at(day_s - clock)?;
                let a = graph.node(leg.from)?;
                let b = graph.node(leg.to)?;
                return Some(CreatureSpot {
                    date_day,
                    hour_secs: day_s,
                    from: leg.from,
                    to: leg.to,
                    kind: leg.kind,
                    progress,
                    x: a.x + (b.x - a.x) * progress,
                    y: a.y + (b.y - a.y) * progress,
                    hidden: leg.kind == RoadKind::Hidden,
                });
            }
            clock += trip.total_duration_s.max(1.0);
            current_idx = goal_idx;
        } else {
            let pause = 30.0;
            if clock + pause >= day_s {
                let n = &nodes[current_idx];
                return Some(CreatureSpot {
                    date_day,
                    hour_secs: day_s,
                    from: n.id,
                    to: n.id,
                    kind: RoadKind::Walk,
                    progress: 0.0,
                    x: n.x,
                    y: n.y,
                    hidden: false,
                });
            }
            clock += pause;
        }
    }

    let n = &nodes[current_idx];
    Some(CreatureSpot {
        date_day,
        hour_secs: day_s,
        from: n.id,
        to: n.id,
        kind: RoadKind::Walk,
        progress: 0.0,
        x: n.x,
        y: n.y,
        hidden: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(id: u32, x: f64, y: f64, label: &str) -> RoadNode {
        RoadNode {
            id,
            x,
            y,
            label: label.to_string(),
        }
    }

    fn room_graph() -> RoadGraph {
        let mut g = RoadGraph::new();
        for (id, x, y, label) in [
            (0, 0.0, 0.0, "floor-left"),
            (1, 2.0, 0.0, "floor-mid"),
            (2, 4.0, 0.0, "floor-right"),
            (3, 0.0, 1.5, "shelf-left"),
            (4, 2.0, 1.5, "shelf-mid"),
            (5, 4.0, 1.5, "shelf-right"),
            (6, 1.0, 2.4, "frame-left"),
            (7, 3.0, 2.4, "frame-right"),
        ] {
            g.add_node(node(id, x, y, label));
        }
        let edges = [
            (0, 1, RoadKind::Walk, 2.0, 0.5, None),
            (1, 0, RoadKind::Walk, 2.0, 0.5, None),
            (1, 2, RoadKind::Hidden, 2.0, 0.4, None),
            (2, 1, RoadKind::Hidden, 2.0, 0.4, None),
            (0, 3, RoadKind::Climb, 1.5, 0.3, None),
            (3, 0, RoadKind::Climb, 1.5, 0.3, None),
            (3, 4, RoadKind::Leap, 2.0, 1.2, Some(2.2)),
            (4, 3, RoadKind::Leap, 2.0, 1.2, Some(2.2)),
            (4, 5, RoadKind::Walk, 2.0, 0.5, None),
            (5, 4, RoadKind::Walk, 2.0, 0.5, None),
            (2, 5, RoadKind::Climb, 1.5, 0.3, None),
            (5, 2, RoadKind::Climb, 1.5, 0.3, None),
            (3, 6, RoadKind::Climb, 1.35, 0.35, None),
            (6, 3, RoadKind::Climb, 1.35, 0.35, None),
            (6, 7, RoadKind::Leap, 2.0, 1.0, Some(2.5)),
            (7, 6, RoadKind::Leap, 2.0, 1.0, Some(2.5)),
            (7, 5, RoadKind::Climb, 1.35, 0.35, None),
            (5, 7, RoadKind::Climb, 1.35, 0.35, None),
        ];
        for (from, to, kind, len, speed, max_leap) in edges {
            let res = g.add_edge(RoadEdge {
                from,
                to,
                kind,
                real_length: len,
                speed,
                max_leap,
            });
            assert!(res.is_ok(), "edge {from}->{to} should be valid: {res:?}");
        }
        g
    }

    #[test]
    fn thousand_random_trips_never_perform_invalid_leap() {
        let mut g = room_graph();
        // Inject a raw impossible leap bypassing add_edge to prove plan_trip also refuses it.
        g.edges.push(RoadEdge {
            from: 0,
            to: 7,
            kind: RoadKind::Leap,
            real_length: 9.0,
            speed: 3.0,
            max_leap: Some(2.0),
        });
        assert!(g.validate().is_err());

        let mut rng = 0x5EED_C0DE_1234_5678u64;
        let count = g.nodes().len() as u32;
        for _ in 0..1000 {
            rng = mix64(rng);
            let start = (rng as u32) % count;
            rng = mix64(rng);
            let goal = (rng as u32) % count;
            let Some(trip) = plan_trip(&g, start, goal) else {
                panic!("expected valid route from {start} to {goal}");
            };
            let mut sum = 0.0;
            for leg in &trip.legs {
                if leg.kind == RoadKind::Leap {
                    assert!(
                        g.edges().iter().any(|e| {
                            e.from == leg.from
                                && e.to == leg.to
                                && e.kind == RoadKind::Leap
                                && e.is_valid_leap()
                        }),
                        "invalid leap chosen: {leg:?}"
                    );
                }
                assert!(
                    (leg.duration_s - leg.real_length / leg.speed).abs() < 1e-12,
                    "leg timing mismatch: {leg:?}"
                );
                sum += leg.duration_s;
            }
            assert!((trip.total_duration_s - sum).abs() < 1e-12);
        }
    }

    #[test]
    fn hidden_leg_lasts_real_length_divided_by_speed() {
        let mut g = RoadGraph::new();
        g.add_node(node(0, 0.0, 0.0, "behind-left"));
        g.add_node(node(1, 3.0, 0.0, "behind-right"));
        assert!(g
            .add_edge(RoadEdge {
                from: 0,
                to: 1,
                kind: RoadKind::Hidden,
                real_length: 3.0,
                speed: 0.5,
                max_leap: None,
            })
            .is_ok());
        let Some(trip) = plan_trip(&g, 0, 1) else {
            panic!("missing hidden trip");
        };
        assert_eq!(trip.legs.len(), 1);
        assert_eq!(trip.legs[0].kind, RoadKind::Hidden);
        assert!((trip.total_duration_s - 6.0).abs() < 1e-12);
        let Some((leg, progress)) = trip.leg_at(3.0) else {
            panic!("expected mid-leg state");
        };
        assert_eq!(leg.kind, RoadKind::Hidden);
        assert!((progress - 0.5).abs() < 1e-12);
    }

    #[test]
    fn restart_at_any_hour_finds_creature_in_exact_same_spot() {
        let g = room_graph();
        for day in [20_400i64, 20_401, 20_402] {
            for hour in [0.0, 12.5, 45.75, 130.0, 3_600.25, 43_200.0] {
                let first = creature_state_at(&g, day, hour, 42);
                let after_restart = creature_state_at(&g, day, hour, 42);
                assert_eq!(first, after_restart, "mismatch at day={day}, hour={hour}");
            }
        }
        let a = creature_state_at(&g, 20_400, 15.0, 1);
        let b = creature_state_at(&g, 20_400, 15.0, 999);
        assert_ne!(a, b);
    }

    #[test]
    fn validate_and_add_edge_reject_bad_inputs() {
        let mut g = RoadGraph::new();
        g.add_node(node(0, 0.0, 0.0, "a"));
        g.add_node(node(1, 5.0, 0.0, "b"));
        assert_eq!(
            g.add_edge(RoadEdge {
                from: 0,
                to: 9,
                kind: RoadKind::Walk,
                real_length: 1.0,
                speed: 1.0,
                max_leap: None,
            }),
            Err(RoadGraphError::UnknownNode(9))
        );
        assert_eq!(
            g.add_edge(RoadEdge {
                from: 0,
                to: 1,
                kind: RoadKind::Walk,
                real_length: -1.0,
                speed: 1.0,
                max_leap: None,
            }),
            Err(RoadGraphError::InvalidLength)
        );
        assert_eq!(
            g.add_edge(RoadEdge {
                from: 0,
                to: 1,
                kind: RoadKind::Walk,
                real_length: 1.0,
                speed: 0.0,
                max_leap: None,
            }),
            Err(RoadGraphError::InvalidSpeed)
        );
        assert!(matches!(
            g.add_edge(RoadEdge {
                from: 0,
                to: 1,
                kind: RoadKind::Leap,
                real_length: 5.0,
                speed: 2.0,
                max_leap: Some(2.5),
            }),
            Err(RoadGraphError::LeapTooLong { .. })
        ));
        assert!(g.validate().is_ok());
    }
}
