//! Pure-Rust propagation of manual corner and side corrections across neighbouring surfaces.
//!
//! When a user drags a side or corner of a mapped surface:
//! - Unlocked neighbours sharing that edge line follow together so one fix aligns the group.
//! - Unrelated surfaces never move.
//! - Locked surfaces never move.
//! - Holding the single-surface key (`move_alone`) or running during a live show (`show_mode`)
//!   moves only the dragged surface and propagates nothing.
//! - Dropping within [`RIVAL_SNAP_PX`] (3 px) of a rival edge snaps to it (unless Alt skips snap)
//!   and updates twin panels with the same edge pair.
//! - After [`MIN_CORRECTIONS_FOR_GLOBAL_SHIFT`] (3) consistent corrections whose mean exceeds
//!   [`GLOBAL_SHIFT_MIN_Z`] (2) standard errors, [`CorrectionLog::global_shift_offer`] proposes a
//!   global shift.

/// Assumed measurement uncertainty (camera pixels) of a user-dragged side or corner.
pub const MANUAL_POINT_SIGMA_PX: f64 = 0.5;
/// Maximum distance (pixels) to snap a dropped side onto a rival detected edge.
pub const RIVAL_SNAP_PX: f64 = 3.0;
/// Sigma multiple above which a violated right-angle rule is dropped in favour of user input.
pub const RULE_DROP_SIGMAS: f64 = 3.0;
/// Minimum manual corrections required before offering a whole-room shift.
pub const MIN_CORRECTIONS_FOR_GLOBAL_SHIFT: usize = 3;
/// Minimum signal-to-noise multiple (`|mean| / stderr`) before offering a whole-room shift.
pub const GLOBAL_SHIFT_MIN_Z: f64 = 2.0;
/// Maximum drift allowed on unrelated surfaces (strictly `0.0` in propagation).
pub const UNRELATED_MAX_DRIFT_PX: f64 = 0.3;

/// Plain-English notice shown when a correction breaks a surface's right angle.
pub const NOT_RIGHT_ANGLE_MSG: &str = "This corner is no longer a right angle";
/// Button label restoring a dropped right angle.
pub const MAKE_SQUARE_BUTTON: &str = "Make it square again";
/// Primary button label accepting a proposed whole-room shift.
pub const MOVE_ALL_BUTTON: &str = "Move all";
/// Dismiss button label remembered for the current show.
pub const LEAVE_IT_BUTTON: &str = "Leave it";

/// Principal orientation of a line or rival edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LineAxis {
    /// Horizontal edge (corrections move along `y`).
    Horizontal,
    /// Vertical edge (corrections move along `x`).
    Vertical,
}

/// Surface geometry participating in manual correction propagation.
#[derive(Debug, Clone, PartialEq)]
pub struct SurfaceOutline {
    /// Surface identifier.
    pub id: String,
    /// Human-readable surface name.
    pub name: String,
    /// Four corners ordered `[top-left, top-right, bottom-right, bottom-left]`.
    pub corners: [[f64; 2]; 4],
    /// Optional shared line id for each side `[top, right, bottom, left]`.
    pub line_ids: [Option<String>; 4],
    /// Locked surfaces never move during propagation.
    pub locked: bool,
    /// Optional twin-panel group identifier (for panels sharing the same rival-edge pair).
    pub twin_group: Option<String>,
}

/// Alternative edge kept by edge detection (for example, moulding vs door frame).
#[derive(Debug, Clone, PartialEq)]
pub struct RivalEdge {
    /// Plain-English edge description (for example, `"the door's frame"`).
    pub label: String,
    /// Orientation of the rival edge.
    pub orientation: LineAxis,
    /// Coordinate along the perpendicular axis (`y` for horizontal, `x` for vertical).
    pub pos_px: f64,
    /// Optional twin group updated when snapping to this rival edge.
    pub twin_group: Option<String>,
}

/// One manual side drag reported by canvas handles or settled keyboard nudges.
#[derive(Debug, Clone, PartialEq)]
pub struct CorrectionDrag {
    /// Dragged surface identifier.
    pub surface_id: String,
    /// Side index `0..4` (`0` top, `1` right, `2` bottom, `3` left).
    pub side_index: usize,
    /// Requested pixel offset `[dx, dy]`.
    pub delta_px: [f64; 2],
    /// True when the single-surface modifier key is held.
    pub move_alone: bool,
    /// True during a live show (never teaches neighbours mid-show).
    pub show_mode: bool,
    /// True when Alt is held to skip snapping onto rival edges.
    pub skip_snap: bool,
}

/// Updated corner positions for one surface moved by propagation.
#[derive(Debug, Clone, PartialEq)]
pub struct MovedSurface {
    /// Surface identifier.
    pub id: String,
    /// Human-readable surface name.
    pub name: String,
    /// New corner coordinates after applying the correction.
    pub corners: [[f64; 2]; 4],
    /// Applied offset `[dx, dy]`.
    pub delta_px: [f64; 2],
}

/// Complete preview/result of applying one manual side correction.
#[derive(Debug, Clone, PartialEq)]
pub struct PropagationPlan {
    /// Final applied offset `[dx, dy]` (including any rival-edge snap).
    pub line_shift_px: [f64; 2],
    /// All surfaces moved (dragged surface plus unlocked sharing neighbours/twins).
    pub moved: Vec<MovedSurface>,
    /// Locked surfaces that shared the line and were intentionally left untouched.
    pub locked_skipped: Vec<String>,
    /// Plain snap notice when dropped within [`RIVAL_SNAP_PX`] of a rival edge.
    pub snapped_edge: Option<String>,
    /// Surfaces whose corner violated its right-angle rule beyond [`RULE_DROP_SIGMAS`].
    pub dropped_square_rules: Vec<String>,
    /// Plain-English status line describing what moved and how to undo it.
    pub status_line: String,
}

/// Whole-room shift suggestion triggered by consistent repeated manual corrections.
#[derive(Debug, Clone, PartialEq)]
pub struct GlobalShiftOffer {
    /// Mean horizontal correction across recorded drags (px).
    pub mean_dx: f64,
    /// Mean vertical correction across recorded drags (px).
    pub mean_dy: f64,
    /// Standard error of the mean shift magnitude (px).
    pub stderr_px: f64,
    /// Ratio `mean_magnitude / stderr_px`.
    pub z_score: f64,
    /// Plain-English prompt naming the direction and offering Move all / Leave it.
    pub prompt: String,
}

/// Rolling history of manual corrections used to detect whole-room drift.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CorrectionLog {
    samples: Vec<[f64; 2]>,
    dismissed: bool,
}

impl CorrectionLog {
    /// Creates an empty correction history.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Records one manual correction offset `(dx, dy)`.
    pub fn record(&mut self, dx: f64, dy: f64) {
        if dx.is_finite() && dy.is_finite() {
            self.samples.push([dx, dy]);
        }
    }

    /// Remembers that the user pressed **Leave it** for this show.
    pub fn dismiss_global_shift(&mut self) {
        self.dismissed = true;
    }

    /// Number of recorded corrections.
    #[must_use]
    pub fn len(&self) -> usize {
        self.samples.len()
    }

    /// True when no corrections have been recorded yet.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.samples.is_empty()
    }

    /// Suggests a whole-room shift once enough consistent corrections accumulate.
    #[must_use]
    pub fn global_shift_offer(&self) -> Option<GlobalShiftOffer> {
        let n = self.samples.len();
        if self.dismissed || n < MIN_CORRECTIONS_FOR_GLOBAL_SHIFT {
            return None;
        }
        let nf = u32::try_from(n).map_or(f64::from(u32::MAX), f64::from);
        let mean_dx = self.samples.iter().map(|s| s[0]).sum::<f64>() / nf;
        let mean_dy = self.samples.iter().map(|s| s[1]).sum::<f64>() / nf;
        let mean_mag = mean_dx.hypot(mean_dy);
        if mean_mag < 1e-6 {
            return None;
        }
        let var: f64 = self
            .samples
            .iter()
            .map(|s| {
                let ex = s[0] - mean_dx;
                let ey = s[1] - mean_dy;
                ex * ex + ey * ey
            })
            .sum::<f64>()
            / (nf - 1.0);
        let stderr = (var / nf).sqrt().max(0.15);
        let z_score = mean_mag / stderr;
        if z_score <= GLOBAL_SHIFT_MIN_Z {
            return None;
        }
        let dir = if mean_dx.abs() >= mean_dy.abs() {
            if mean_dx < 0.0 {
                "to the left"
            } else {
                "to the right"
            }
        } else if mean_dy < 0.0 {
            "up"
        } else {
            "down"
        };
        let px_f = mean_mag.round().max(1.0);
        Some(GlobalShiftOffer {
            mean_dx,
            mean_dy,
            stderr_px: stderr,
            z_score,
            prompt: format!("Everything seems {px_f:.0} px {dir}. Move all?"),
        })
    }
}

fn side_corners(side_index: usize) -> (usize, usize) {
    let a = side_index % 4;
    (a, (a + 1) % 4)
}

fn side_axis(side_index: usize) -> LineAxis {
    if side_index.is_multiple_of(2) {
        LineAxis::Horizontal
    } else {
        LineAxis::Vertical
    }
}

fn max_right_angle_error_deg(corners: [[f64; 2]; 4]) -> f64 {
    let mut worst = 0.0_f64;
    for i in 0..4 {
        let prev = corners[(i + 3) % 4];
        let curr = corners[i];
        let next = corners[(i + 1) % 4];
        let ax = prev[0] - curr[0];
        let ay = prev[1] - curr[1];
        let bx = next[0] - curr[0];
        let by = next[1] - curr[1];
        let denom = ax.hypot(ay) * bx.hypot(by);
        if denom <= 1e-9 {
            continue;
        }
        let cos_a = ((ax * bx + ay * by) / denom).clamp(-1.0, 1.0);
        let deg = cos_a.acos().to_degrees();
        worst = worst.max((deg - 90.0).abs());
    }
    worst
}

fn shift_side(mut corners: [[f64; 2]; 4], side_index: usize, delta: [f64; 2]) -> [[f64; 2]; 4] {
    let (a, b) = side_corners(side_index);
    corners[a][0] += delta[0];
    corners[a][1] += delta[1];
    corners[b][0] += delta[0];
    corners[b][1] += delta[1];
    corners
}

fn resolve_rival_snap<'a>(
    axis: LineAxis,
    side_pos: f64,
    rivals: &'a [RivalEdge],
    skip_snap: bool,
    mut delta: [f64; 2],
) -> ([f64; 2], Option<String>, Option<&'a str>) {
    if skip_snap {
        return (delta, None, None);
    }
    let best = rivals
        .iter()
        .filter(|r| r.orientation == axis && r.pos_px.is_finite())
        .map(|r| (r, (r.pos_px - side_pos).abs()))
        .filter(|&(_, dist)| dist <= RIVAL_SNAP_PX)
        .min_by(|a, b| a.1.total_cmp(&b.1));
    let Some((rival, _)) = best else {
        return (delta, None, None);
    };
    match axis {
        LineAxis::Horizontal => delta[1] += rival.pos_px - side_pos,
        LineAxis::Vertical => delta[0] += rival.pos_px - side_pos,
    }
    (
        delta,
        Some(format!("Snapped to {}", rival.label)),
        rival.twin_group.as_deref(),
    )
}

fn matching_side_for_surface(
    surface: &SurfaceOutline,
    target_id: &str,
    side: usize,
    shared_line: Option<&str>,
    propagate: bool,
    snapped_twin: Option<&str>,
) -> Option<usize> {
    if surface.id == target_id {
        return Some(side);
    }
    if !propagate {
        return None;
    }
    let by_line = shared_line.and_then(|lid| {
        surface
            .line_ids
            .iter()
            .position(|s| s.as_deref() == Some(lid))
    });
    let by_twin = snapped_twin
        .filter(|tg| surface.twin_group.as_deref() == Some(*tg))
        .map(|_| side);
    by_line.or(by_twin)
}

fn collect_propagation_moves(
    surfaces: &[SurfaceOutline],
    target: &SurfaceOutline,
    side: usize,
    delta: [f64; 2],
    propagate: bool,
    snapped_twin: Option<&str>,
) -> (Vec<MovedSurface>, Vec<String>, Vec<String>) {
    let shared_line = target.line_ids[side].as_deref();
    let mut moved = Vec::new();
    let mut locked_skipped = Vec::new();
    let mut dropped_square_rules = Vec::new();

    for surface in surfaces {
        let Some(hit_side) = matching_side_for_surface(
            surface,
            &target.id,
            side,
            shared_line,
            propagate,
            snapped_twin,
        ) else {
            continue;
        };
        if surface.locked {
            locked_skipped.push(surface.id.clone());
            continue;
        }
        let was_square = max_right_angle_error_deg(surface.corners) <= 2.0;
        let next_corners = shift_side(surface.corners, hit_side, delta);
        if was_square && max_right_angle_error_deg(next_corners) > RULE_DROP_SIGMAS * 1.5 {
            dropped_square_rules.push(surface.id.clone());
        }
        moved.push(MovedSurface {
            id: surface.id.clone(),
            name: surface.name.clone(),
            corners: next_corners,
            delta_px: delta,
        });
    }
    (moved, locked_skipped, dropped_square_rules)
}

fn format_propagation_status(moved_len: usize, snapped_edge: Option<&str>) -> String {
    if moved_len > 1 {
        format!(
            "Moved {moved_len} surfaces that share this edge. Undo (Ctrl+Z) puts them all back."
        )
    } else if let Some(snap) = snapped_edge {
        snap.to_string()
    } else {
        "Moved 1 surface. Undo (Ctrl+Z) puts it back.".to_string()
    }
}

/// Propagates one manual side drag across unlocked surfaces sharing that line or twin group.
#[must_use]
pub fn propagate_side_correction(
    surfaces: &[SurfaceOutline],
    rivals: &[RivalEdge],
    drag: &CorrectionDrag,
) -> PropagationPlan {
    let Some(target) = surfaces.iter().find(|s| s.id == drag.surface_id) else {
        return PropagationPlan {
            line_shift_px: [0.0, 0.0],
            moved: Vec::new(),
            locked_skipped: Vec::new(),
            snapped_edge: None,
            dropped_square_rules: Vec::new(),
            status_line: String::new(),
        };
    };
    if target.locked {
        return PropagationPlan {
            line_shift_px: [0.0, 0.0],
            moved: Vec::new(),
            locked_skipped: vec![target.id.clone()],
            snapped_edge: None,
            dropped_square_rules: Vec::new(),
            status_line: "Locked surface was not moved.".to_string(),
        };
    }

    let side = drag.side_index % 4;
    let axis = side_axis(side);
    let raw_delta = [
        if drag.delta_px[0].is_finite() {
            drag.delta_px[0]
        } else {
            0.0
        },
        if drag.delta_px[1].is_finite() {
            drag.delta_px[1]
        } else {
            0.0
        },
    ];
    let (ca, cb) = side_corners(side);
    let side_pos = match axis {
        LineAxis::Horizontal => {
            (target.corners[ca][1] + target.corners[cb][1]) * 0.5 + raw_delta[1]
        }
        LineAxis::Vertical => (target.corners[ca][0] + target.corners[cb][0]) * 0.5 + raw_delta[0],
    };

    let (delta, snapped_edge, snapped_twin) =
        resolve_rival_snap(axis, side_pos, rivals, drag.skip_snap, raw_delta);
    let propagate = !drag.move_alone && !drag.show_mode;
    let (moved, locked_skipped, dropped_square_rules) =
        collect_propagation_moves(surfaces, target, side, delta, propagate, snapped_twin);
    let status_line = format_propagation_status(moved.len(), snapped_edge.as_deref());

    PropagationPlan {
        line_shift_px: delta,
        moved,
        locked_skipped,
        snapped_edge,
        dropped_square_rules,
        status_line,
    }
}

/// Restores surface corners changed by a [`PropagationPlan`] in one undo step.
#[must_use]
pub fn undo_propagation(
    surfaces: &[SurfaceOutline],
    previous_corners: &[(String, [[f64; 2]; 4])],
) -> Vec<SurfaceOutline> {
    let mut restored = surfaces.to_vec();
    for (id, corners) in previous_corners {
        if let Some(slot) = restored.iter_mut().find(|s| &s.id == id) {
            slot.corners = *corners;
        }
    }
    restored
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect_surface(
        id: &str,
        x0: f64,
        y0: f64,
        x1: f64,
        y1: f64,
        right_line: Option<&str>,
        locked: bool,
    ) -> SurfaceOutline {
        SurfaceOutline {
            id: id.to_string(),
            name: id.to_string(),
            corners: [[x0, y0], [x1, y0], [x1, y1], [x0, y1]],
            line_ids: [None, right_line.map(str::to_string), None, None],
            locked,
            twin_group: None,
        }
    }

    #[test]
    fn one_drag_brings_all_shared_line_neighbours_and_leaves_unrelated_still() {
        let surfaces = vec![
            rect_surface("door", 0.0, 0.0, 100.0, 200.0, Some("edge-a"), false),
            rect_surface("panel-top", 0.0, 0.0, 100.0, 80.0, Some("edge-a"), false),
            rect_surface("panel-low", 0.0, 80.0, 100.0, 200.0, Some("edge-a"), false),
            rect_surface("window", 200.0, 0.0, 300.0, 120.0, Some("edge-b"), false),
        ];
        let plan = propagate_side_correction(
            &surfaces,
            &[],
            &CorrectionDrag {
                surface_id: "door".to_string(),
                side_index: 1,
                delta_px: [6.0, 0.0],
                move_alone: false,
                show_mode: false,
                skip_snap: false,
            },
        );
        assert_eq!(plan.moved.len(), 3);
        assert!(plan.moved.iter().all(|m| m.id != "window"));
        for m in &plan.moved {
            assert!((m.corners[1][0] - 106.0).abs() < 1e-9);
            assert!((m.corners[2][0] - 106.0).abs() < 1e-9);
        }
        assert!(plan.status_line.contains("Moved 3 surfaces"));

        let previous: Vec<(String, [[f64; 2]; 4])> = surfaces
            .iter()
            .filter(|s| plan.moved.iter().any(|m| m.id == s.id))
            .map(|s| (s.id.clone(), s.corners))
            .collect();
        let mut applied = surfaces.clone();
        for m in &plan.moved {
            if let Some(slot) = applied.iter_mut().find(|s| s.id == m.id) {
                slot.corners = m.corners;
            }
        }
        let restored = undo_propagation(&applied, &previous);
        assert_eq!(restored, surfaces);
    }

    #[test]
    fn locked_surface_never_moves_even_when_sharing_line() {
        let surfaces = vec![
            rect_surface("door", 0.0, 0.0, 100.0, 200.0, Some("edge-a"), false),
            rect_surface("locked-wall", 0.0, 0.0, 100.0, 200.0, Some("edge-a"), true),
        ];
        let plan = propagate_side_correction(
            &surfaces,
            &[],
            &CorrectionDrag {
                surface_id: "door".to_string(),
                side_index: 1,
                delta_px: [4.0, 0.0],
                move_alone: false,
                show_mode: false,
                skip_snap: false,
            },
        );
        assert_eq!(plan.moved.len(), 1);
        assert_eq!(plan.locked_skipped, ["locked-wall"]);
    }

    #[test]
    fn move_alone_and_show_mode_never_propagate_to_neighbours() {
        let surfaces = vec![
            rect_surface("door", 0.0, 0.0, 100.0, 200.0, Some("edge-a"), false),
            rect_surface("neighbour", 0.0, 0.0, 100.0, 200.0, Some("edge-a"), false),
        ];
        let alone = propagate_side_correction(
            &surfaces,
            &[],
            &CorrectionDrag {
                surface_id: "door".to_string(),
                side_index: 1,
                delta_px: [3.0, 0.0],
                move_alone: true,
                show_mode: false,
                skip_snap: false,
            },
        );
        assert_eq!(alone.moved.len(), 1);

        let live = propagate_side_correction(
            &surfaces,
            &[],
            &CorrectionDrag {
                surface_id: "door".to_string(),
                side_index: 1,
                delta_px: [3.0, 0.0],
                move_alone: false,
                show_mode: true,
                skip_snap: false,
            },
        );
        assert_eq!(live.moved.len(), 1);
    }

    #[test]
    fn snaps_to_rival_edge_within_three_px_unless_alt_skips_snap() {
        let mut s1 = rect_surface("panel-1", 0.0, 0.0, 100.0, 100.0, None, false);
        let mut s2 = rect_surface("panel-2", 0.0, 120.0, 100.0, 220.0, None, false);
        s1.twin_group = Some("moulding".to_string());
        s2.twin_group = Some("moulding".to_string());
        let rivals = vec![RivalEdge {
            label: "the door's frame".to_string(),
            orientation: LineAxis::Vertical,
            pos_px: 105.0,
            twin_group: Some("moulding".to_string()),
        }];
        let snapped = propagate_side_correction(
            &[s1.clone(), s2.clone()],
            &rivals,
            &CorrectionDrag {
                surface_id: "panel-1".to_string(),
                side_index: 1,
                delta_px: [3.2, 0.0],
                move_alone: false,
                show_mode: false,
                skip_snap: false,
            },
        );
        assert!((snapped.line_shift_px[0] - 5.0).abs() < 1e-9);
        assert_eq!(
            snapped.snapped_edge.as_deref(),
            Some("Snapped to the door's frame")
        );
        assert_eq!(snapped.moved.len(), 2);

        let no_snap = propagate_side_correction(
            &[s1, s2],
            &rivals,
            &CorrectionDrag {
                surface_id: "panel-1".to_string(),
                side_index: 1,
                delta_px: [3.2, 0.0],
                move_alone: false,
                show_mode: false,
                skip_snap: true,
            },
        );
        assert!((no_snap.line_shift_px[0] - 3.2).abs() < 1e-9);
        assert!(no_snap.snapped_edge.is_none());
    }

    #[test]
    fn dropped_square_rule_flags_corner_that_is_no_longer_right_angle() {
        let s = rect_surface("card", 0.0, 0.0, 100.0, 100.0, None, false);
        let plan = propagate_side_correction(
            &[s],
            &[],
            &CorrectionDrag {
                surface_id: "card".to_string(),
                side_index: 1,
                delta_px: [0.0, 20.0],
                move_alone: false,
                show_mode: false,
                skip_snap: false,
            },
        );
        assert_eq!(plan.dropped_square_rules, ["card"]);
        assert!(!NOT_RIGHT_ANGLE_MSG.contains('\u{2014}'));
    }

    #[test]
    fn global_shift_offer_triggers_after_three_consistent_corrections_and_remembers_leave_it() {
        let mut log = CorrectionLog::new();
        log.record(-2.0, 0.0);
        log.record(-2.2, 0.1);
        assert!(log.global_shift_offer().is_none());
        log.record(-1.9, -0.1);
        let Some(offer) = log.global_shift_offer() else {
            panic!("expected global shift offer");
        };
        assert_eq!(offer.prompt, "Everything seems 2 px to the left. Move all?");
        assert!(offer.z_score > GLOBAL_SHIFT_MIN_Z);
        log.dismiss_global_shift();
        assert!(log.global_shift_offer().is_none());
    }
}
