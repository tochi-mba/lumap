//! Joint 4-side selection across up to `3^4 = 81` candidate combinations.
//!
//! Scores every valid quad combination by edge support, relative strength, consistent step
//! polarity around the boundary, tight residual error, gentle proximity to the proposed side,
//! and soft parallelism/squareness wishes that saturate so genuinely skewed perspective shapes
//! are never overridden. Keeps the runner-up rival whenever the margin is close.

use super::corner::{intersect_lines_with_cov, CornerOutcome, LineSpec};
use super::fit::FittedLine;
use super::FittedSide;
use lumap_core::geom::Vec2;

/// Minimum score margin over the runner-up set before the choice is flagged unsure.
pub(crate) const UNSURE_MARGIN: f64 = 0.35;
/// Maximum allowed displacement of any corner from the proposed outline (in pixels).
const MAX_CORNER_MOVE_PX: f64 = 48.0;
/// Angle error (radians) at which the soft squareness/parallelism wish stops growing.
const SOFT_ANGLE_CAP_RAD: f64 = 0.35;

/// The chosen 4-side quad fit for an object, together with any close rival combination.
#[derive(Debug, Clone, PartialEq)]
pub struct ChosenQuad {
    /// The four fitted sides in corner-pin order (`0->1, 1->2, 2->3, 3->0`).
    pub sides: [FittedSide; 4],
    /// Selected candidate index for each side (`None` when keeping the input side).
    pub chosen: [Option<usize>; 4],
    /// Resulting quad corners in undistorted camera pixels (line crossings where available).
    pub corners: [Vec2; 4],
    /// Joint score of the winning combination.
    pub score: f64,
    /// Runner-up combination `(chosen_indices, corners, score)` when one exists.
    pub rival: Option<([Option<usize>; 4], [Vec2; 4], f64)>,
    /// `true` when the runner-up is within the unsure margin or any side fell back.
    pub unsure: bool,
    /// Score difference `best_score - rival_score` (`f64::INFINITY` when there is no rival).
    pub margin: f64,
}

/// Returns a unit vector in the direction of `v`, or `Vec2::ZERO` for near-zero length.
fn unit(v: Vec2) -> Vec2 {
    let len = v.length();
    if len > 1e-9 {
        v.scale(1.0 / len)
    } else {
        Vec2::ZERO
    }
}

fn fitted_line_spec(line: &FittedLine) -> LineSpec {
    let normal = Vec2::new(-line.dir.y, line.dir.x);
    let sigma = line.sigma_px.max(0.0);
    LineSpec {
        angle: normal.y.atan2(normal.x),
        offset: normal.dot(line.point),
        var_angle: 0.0,
        var_offset: sigma * sigma,
    }
}

/// Resolves the 4 corner crossings for a candidate selection, returning `None` if lines do not
/// form a valid convex-consistent quad matching the input winding or meet under 15 degrees.
fn resolve_corners(
    lines: &[FittedLine; 4],
    picked: [Option<usize>; 4],
    input_corners: [Vec2; 4],
    max_move: f64,
) -> Option<[Vec2; 4]> {
    let mut out = input_corners;
    for i in 0..4 {
        let prev = (i + 3) % 4;
        if picked[prev].is_none() && picked[i].is_none() {
            out[i] = input_corners[i];
            continue;
        }
        let a = fitted_line_spec(&lines[prev]);
        let b = fitted_line_spec(&lines[i]);
        let CornerOutcome::Crossed(est) = intersect_lines_with_cov(&a, &b) else {
            return None;
        };
        if est.point.distance(input_corners[i]) > max_move {
            return None;
        }
        out[i] = est.point;
    }
    let turn = |c: &[Vec2; 4], i: usize| {
        let (p, q, r) = (c[(i + 3) % 4], c[i], c[(i + 1) % 4]);
        (q - p).cross(r - q)
    };
    for i in 0..4 {
        if turn(&input_corners, i) * turn(&out, i) <= 0.0 {
            return None;
        }
    }
    Some(out)
}

/// Soft parallelism and squareness bonus (bounded and robust to perspective tilt).
fn shape_bonus(lines: &[FittedLine; 4], corners: &[Vec2; 4], input_corners: &[Vec2; 4]) -> f64 {
    let angle_diff = |a: Vec2, b: Vec2| {
        let cos = a.dot(b).abs().clamp(0.0, 1.0);
        cos.acos()
    };
    let mut bonus = 0.0;
    // Opposite sides parallel relative to the proposed quad's own opposite-side angles.
    for (i, j) in [(0usize, 2usize), (1usize, 3usize)] {
        let in_a = unit(input_corners[(i + 1) % 4] - input_corners[i]);
        let in_b = unit(input_corners[(j + 1) % 4] - input_corners[j]);
        let err_in = angle_diff(in_a, in_b);
        let err_out = angle_diff(lines[i].dir, lines[j].dir);
        let delta = (err_out - err_in).clamp(0.0, SOFT_ANGLE_CAP_RAD);
        let fit_err = lines[i].error_bound_px.max(lines[j].error_bound_px);
        let len = input_corners[i]
            .distance(input_corners[(i + 1) % 4])
            .max(12.0);
        let angle_tol = (3.0 * fit_err / len).max(0.02);
        // Drop the soft wish when the measured lines fight it by more than 3 errors.
        if delta <= angle_tol * 4.0 {
            bonus += 0.15 * (1.0 - delta / SOFT_ANGLE_CAP_RAD);
        }
    }
    // Soft corner squareness preservation relative to the input quad's corner angles.
    for i in 0..4 {
        let prev = (i + 3) % 4;
        let cos_in = unit(input_corners[(prev + 1) % 4] - input_corners[prev])
            .dot(unit(input_corners[(i + 1) % 4] - input_corners[i]))
            .abs();
        let cos_out = lines[prev].dir.dot(lines[i].dir).abs();
        let delta = (cos_out - cos_in).abs().min(0.4);
        let corner_delta = corners[i].distance(input_corners[i]);
        if corner_delta <= MAX_CORNER_MOVE_PX {
            bonus += 0.08 * (1.0 - delta / 0.4);
        }
    }
    bonus
}

/// Scores one 4-side candidate combination.
fn score_combo(
    sides: &[FittedSide; 4],
    picked: [Option<usize>; 4],
    lines: &[FittedLine; 4],
    corners: &[Vec2; 4],
    input_corners: [Vec2; 4],
    max_strength: f64,
) -> f64 {
    let mut score = 0.0;
    let mut lighter_votes = 0usize;
    let mut darker_votes = 0usize;
    for i in 0..4 {
        if let Some(idx) = picked[i] {
            let cand = &sides[i].candidates[idx];
            let l = &cand.line;
            let rel_strength = (cand.strength / max_strength.max(1.0)).clamp(0.0, 1.0);
            let mid_off = 0.5 * (l.a + l.b).abs();
            let tight = 1.0 / (1.0 + 2.0 * l.sigma_px);
            score += 3.0 * cand.support;
            score += 2.2 * rel_strength;
            score += 0.4 * tight;
            // Gentle proximity prior: breaks exact ties without overriding stronger/consistent edges.
            score -= 0.015 * mid_off;
            if cand.lighter {
                lighter_votes += 1;
            } else {
                darker_votes += 1;
            }
        }
    }
    let measured = lighter_votes + darker_votes;
    if measured >= 3 {
        let majority = lighter_votes.max(darker_votes);
        if majority == measured {
            score += 1.5;
        } else if majority + 1 == measured {
            score += 0.4;
        }
    }
    score + shape_bonus(lines, corners, &input_corners)
}

/// Evaluates all up to `3^4 = 81` combinations of candidate lines across the 4 sides and picks
/// the best coherent quad, keeping the runner-up rival when one exists.
pub fn choose_quad(sides: [FittedSide; 4], input_corners: [Vec2; 4], reach: f64) -> ChosenQuad {
    let max_strength = sides
        .iter()
        .flat_map(|s| s.candidates.iter().map(|c| c.strength))
        .fold(1.0, f64::max);
    let max_move = (reach * 2.5 + 8.0).clamp(16.0, MAX_CORNER_MOVE_PX);
    let counts = [
        sides[0].candidates.len().max(1),
        sides[1].candidates.len().max(1),
        sides[2].candidates.len().max(1),
        sides[3].candidates.len().max(1),
    ];
    let mut ranked: Vec<([Option<usize>; 4], [Vec2; 4], f64)> = Vec::new();
    for i0 in 0..counts[0] {
        for i1 in 0..counts[1] {
            for i2 in 0..counts[2] {
                for i3 in 0..counts[3] {
                    let idxs = [i0, i1, i2, i3];
                    let mut picked = [None; 4];
                    let mut lines = [
                        FittedLine::from_side(sides[0].input),
                        FittedLine::from_side(sides[1].input),
                        FittedLine::from_side(sides[2].input),
                        FittedLine::from_side(sides[3].input),
                    ];
                    for k in 0..4 {
                        if let Some(cand) = sides[k].candidates.get(idxs[k]) {
                            picked[k] = Some(idxs[k]);
                            lines[k] = cand.line.clone();
                        }
                    }
                    let Some(corners) = resolve_corners(&lines, picked, input_corners, max_move)
                    else {
                        continue;
                    };
                    let score = score_combo(
                        &sides,
                        picked,
                        &lines,
                        &corners,
                        input_corners,
                        max_strength,
                    );
                    ranked.push((picked, corners, score));
                }
            }
        }
    }
    ranked.sort_by(|a, b| b.2.total_cmp(&a.2));
    let Some((chosen, corners, score)) = ranked.first().copied() else {
        return ChosenQuad {
            sides,
            chosen: [None; 4],
            corners: input_corners,
            score: 0.0,
            rival: None,
            unsure: true,
            margin: 0.0,
        };
    };
    let rival = ranked.get(1).copied();
    let margin = rival.as_ref().map_or(f64::INFINITY, |r| score - r.2);
    let any_soft = sides.iter().any(|s| s.soft_edge);
    let unsure = any_soft || margin < UNSURE_MARGIN;
    let mut out_sides = sides;
    for k in 0..4 {
        out_sides[k].best = chosen[k].and_then(|i| out_sides[k].candidates.get(i).cloned());
    }
    ChosenQuad {
        sides: out_sides,
        chosen,
        corners,
        score,
        rival,
        unsure,
        margin,
    }
}
