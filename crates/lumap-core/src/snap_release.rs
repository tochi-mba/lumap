//! Snap-line detachment hysteresis and Alt-bypass logic for surface dragging.
//!
//! A surface that already rests on a snap line when a drag begins ignores that starting line
//! until the surface has moved past the snap radius away from it once. That lets a person nudge
//! a surface two pixels without holding Alt and without fighting the snap pull or jumping.
//! Other snap lines still pull immediately, and re-approaching a released line snaps again.

/// Tolerance for matching two floating-point snap-line coordinates.
pub const LINE_MATCH_EPS: f64 = 1e-6;

/// Tolerance for deciding a surface starts resting directly on a snap line.
pub const REST_MATCH_EPS: f64 = 1e-3;

/// Axis of a horizontal or vertical snap line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SnapAxis {
    /// Vertical guide at a fixed `x` coordinate.
    X,
    /// Horizontal guide at a fixed `y` coordinate.
    Y,
}

/// One axis-aligned snap guide in canvas or projector coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SnapLine {
    /// Axis along which this line pulls.
    pub axis: SnapAxis,
    /// Line coordinate along `axis`.
    pub coord: f64,
}

impl SnapLine {
    /// Creates a vertical snap line at `x`.
    #[must_use]
    pub const fn vertical(x: f64) -> Self {
        Self {
            axis: SnapAxis::X,
            coord: x,
        }
    }

    /// Creates a horizontal snap line at `y`.
    #[must_use]
    pub const fn horizontal(y: f64) -> Self {
        Self {
            axis: SnapAxis::Y,
            coord: y,
        }
    }

    /// True when `self` and `other` represent the same line within [`LINE_MATCH_EPS`].
    #[must_use]
    pub fn same_line(self, other: Self) -> bool {
        self.axis == other.axis
            && self.coord.is_finite()
            && other.coord.is_finite()
            && (self.coord - other.coord).abs() <= LINE_MATCH_EPS
    }
}

/// Snap offset and active guides returned for one frame of a drag.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SnapResult {
    /// Adjustment added to the raw dragged `x` position (`0.0` when unsnapped).
    pub dx: f64,
    /// Adjustment added to the raw dragged `y` position (`0.0` when unsnapped).
    pub dy: f64,
    /// Guides actively holding the surface right now (draw only these).
    pub held_guides: Vec<SnapLine>,
}

/// Tracks starting snap lines ignored during the current drag until left once.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SnapReleaseState {
    suppressed: Vec<SnapLine>,
}

impl SnapReleaseState {
    /// Creates an empty release tracker with no suppressed lines.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            suppressed: Vec::new(),
        }
    }

    /// Records every line in `lines` that any starting edge of the dragged surface rests on.
    pub fn begin_drag(&mut self, start_x_edges: &[f64], start_y_edges: &[f64], lines: &[SnapLine]) {
        self.suppressed.clear();
        for &line in lines {
            if !line.coord.is_finite() {
                continue;
            }
            let edges = match line.axis {
                SnapAxis::X => start_x_edges,
                SnapAxis::Y => start_y_edges,
            };
            if min_edge_distance(edges, line.coord) <= REST_MATCH_EPS && !self.is_suppressed(line) {
                self.suppressed.push(line);
            }
        }
    }

    /// Clears suppressed lines when the drag ends.
    pub fn end_drag(&mut self) {
        self.suppressed.clear();
    }

    /// True while `line` is ignored because the drag started resting on it and has not left.
    #[must_use]
    pub fn is_suppressed(&self, line: SnapLine) -> bool {
        self.suppressed.iter().any(|&s| s.same_line(line))
    }

    /// Number of starting lines currently ignored.
    #[must_use]
    pub fn suppressed_count(&self) -> usize {
        self.suppressed.len()
    }

    /// Updates released starting lines and computes the snap offset for the current raw edges.
    ///
    /// - Holding `alt_held` or setting `snap_enabled = false` bypasses all snapping and returns
    ///   no held guides.
    /// - A suppressed starting line re-arms once every edge of that axis is strictly farther
    ///   than `snap_radius` from the line.
    /// - Non-suppressed lines inside `snap_radius` pull to the nearest match per axis.
    pub fn update_and_snap(
        &mut self,
        raw_x_edges: &[f64],
        raw_y_edges: &[f64],
        lines: &[SnapLine],
        snap_radius: f64,
        snap_enabled: bool,
        alt_held: bool,
    ) -> SnapResult {
        if !snap_enabled || alt_held || !snap_radius.is_finite() || snap_radius <= 0.0 {
            return SnapResult::default();
        }

        // Re-arm any starting line once the dragged surface has genuinely left its pull radius.
        self.suppressed.retain(|&line| {
            let edges = match line.axis {
                SnapAxis::X => raw_x_edges,
                SnapAxis::Y => raw_y_edges,
            };
            min_edge_distance(edges, line.coord) <= snap_radius
        });

        let mut result = SnapResult::default();
        if let Some((dx, line)) = nearest_pull(
            SnapAxis::X,
            raw_x_edges,
            lines,
            &self.suppressed,
            snap_radius,
        ) {
            result.dx = dx;
            result.held_guides.push(line);
        }
        if let Some((dy, line)) = nearest_pull(
            SnapAxis::Y,
            raw_y_edges,
            lines,
            &self.suppressed,
            snap_radius,
        ) {
            result.dy = dy;
            result.held_guides.push(line);
        }
        result
    }
}

fn nearest_pull(
    axis: SnapAxis,
    edges: &[f64],
    lines: &[SnapLine],
    suppressed: &[SnapLine],
    snap_radius: f64,
) -> Option<(f64, SnapLine)> {
    let mut best: Option<(f64, f64, SnapLine)> = None;
    for &line in lines {
        if line.axis != axis || !line.coord.is_finite() {
            continue;
        }
        if suppressed.iter().any(|&s| s.same_line(line)) {
            continue;
        }
        for &edge in edges {
            if !edge.is_finite() {
                continue;
            }
            let delta = line.coord - edge;
            let dist = delta.abs();
            if dist <= snap_radius && best.is_none_or(|(bdist, _, _)| dist < bdist) {
                best = Some((dist, delta, line));
            }
        }
    }
    best.map(|(_, delta, line)| (delta, line))
}

fn min_edge_distance(edges: &[f64], coord: f64) -> f64 {
    edges
        .iter()
        .copied()
        .filter(|v| v.is_finite())
        .map(|v| (v - coord).abs())
        .fold(f64::INFINITY, f64::min)
}

#[cfg(test)]
#[allow(
    clippy::float_cmp,
    reason = "These fixtures check exact values and off states."
)]
mod tests {
    use super::*;

    #[test]
    fn small_move_off_starting_line_does_not_snap_back_without_alt() {
        let line_y = SnapLine::horizontal(100.0);
        let lines = [line_y];
        let mut state = SnapReleaseState::new();
        state.begin_drag(&[50.0, 150.0], &[100.0, 180.0], &lines);
        assert!(state.is_suppressed(line_y));

        // Move 2 px lower (inside 8 px snap radius): stays free, line not held/drawn.
        let res = state.update_and_snap(&[50.0, 150.0], &[102.0, 182.0], &lines, 8.0, true, false);
        assert_eq!(res.dy, 0.0);
        assert!(res.held_guides.is_empty());
        assert!(state.is_suppressed(line_y));
    }

    #[test]
    fn leaving_radius_once_rearms_starting_line() {
        let line_y = SnapLine::horizontal(100.0);
        let lines = [line_y];
        let mut state = SnapReleaseState::new();
        state.begin_drag(&[50.0, 150.0], &[100.0, 180.0], &lines);

        // Pull past 8 px radius: releases suppression.
        let out = state.update_and_snap(&[50.0, 150.0], &[112.0, 192.0], &lines, 8.0, true, false);
        assert_eq!(out.dy, 0.0);
        assert!(!state.is_suppressed(line_y));

        // Move back inside 8 px radius: snaps again and reports the active guide.
        let back = state.update_and_snap(&[50.0, 150.0], &[105.0, 185.0], &lines, 8.0, true, false);
        assert!((back.dy - (-5.0)).abs() < 1e-9);
        assert_eq!(back.held_guides, vec![line_y]);
    }

    #[test]
    fn other_lines_still_snap_and_new_surface_still_snaps() {
        let start_y = SnapLine::horizontal(100.0);
        let other_x = SnapLine::vertical(200.0);
        let lines = [start_y, other_x];

        let mut state = SnapReleaseState::new();
        state.begin_drag(&[50.0, 150.0], &[100.0, 180.0], &lines);
        let res = state.update_and_snap(&[96.0, 196.0], &[103.0, 183.0], &lines, 8.0, true, false);
        assert!((res.dx - 4.0).abs() < 1e-9);
        assert_eq!(res.dy, 0.0);
        assert_eq!(res.held_guides, vec![other_x]);

        // Another surface not resting on start_y snaps onto it right away.
        let mut other = SnapReleaseState::new();
        other.begin_drag(&[10.0, 40.0], &[60.0, 80.0], &lines);
        assert_eq!(other.suppressed_count(), 0);
        let snap = other.update_and_snap(&[10.0, 40.0], &[75.0, 95.0], &lines, 8.0, true, false);
        assert!((snap.dy - 5.0).abs() < 1e-9);
        assert_eq!(snap.held_guides, vec![start_y]);
    }

    #[test]
    fn alt_bypass_and_disabled_snap_skip_all_guides() {
        let lines = [SnapLine::vertical(200.0), SnapLine::horizontal(100.0)];
        let mut state = SnapReleaseState::new();
        state.begin_drag(&[10.0, 20.0], &[10.0, 20.0], &lines);

        let alt = state.update_and_snap(&[198.0, 210.0], &[98.0, 110.0], &lines, 8.0, true, true);
        assert_eq!(alt.dx, 0.0);
        assert_eq!(alt.dy, 0.0);
        assert!(alt.held_guides.is_empty());

        let off = state.update_and_snap(&[198.0, 210.0], &[98.0, 110.0], &lines, 8.0, false, false);
        assert_eq!(off.dx, 0.0);
        assert_eq!(off.dy, 0.0);
        assert!(off.held_guides.is_empty());
    }
}
