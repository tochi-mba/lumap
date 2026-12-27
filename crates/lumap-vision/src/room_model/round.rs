//! Whether something is round: the photo has to show a round edge there.

use super::model::FaceCurve;
use crate::features::prepared::Prepared;
use lumap_core::geom::Vec2;
use std::f64::consts::TAU;

/// Places looked at round the edge.
const RAYS: u32 = 48;
/// The share of them that must show an edge: some of a lamp's rim may hide behind something.
const SEEN: f64 = 0.6;
/// The step in brightness that counts as an edge, as for a face's straight sides.
const STEP: f64 = 12.0;

/// The circle with middle `c` and radius `r`, projector pixels.
pub(super) fn circle(c: Vec2, r: f64) -> FaceCurve {
    FaceCurve {
        kind: "circle".to_string(),
        center: [c.x, c.y],
        radii: [r, r],
        angle: 0.0,
        control_points: Vec::new(),
    }
}

/// Whether the photo shows an edge along the smooth round curve through `pts` about `centre`.
/// The straight sides of a thing whose corners lie on a circle run inside that curve.
pub(super) fn round_edge_seen(prep: &Prepared, pts: &[Vec2], centre: Vec2) -> bool {
    let mut rim: Vec<(f64, f64)> = pts
        .iter()
        .map(|p| *p - centre)
        .filter(|d| d.is_finite() && d.length() > 1e-6)
        .map(|d| (d.y.atan2(d.x).rem_euclid(TAU), d.length()))
        .collect();
    if rim.len() < 3 {
        return false;
    }
    rim.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (mut pos, mut neg) = (0usize, 0usize);
    for k in 0..RAYS {
        let angle = TAU * (f64::from(k) + 0.5) / f64::from(RAYS);
        let out = Vec2::new(angle.cos(), angle.sin());
        let r = radius_at(&rim, angle);
        let reach = (0.03 * r).clamp(1.5, 4.0);
        // Keep the strongest radial step along this ray so mixed-sign glare blobs cannot pass
        // as a solid bright lamp or dark hole.
        let strongest = (0..=6)
            .map(|i| {
                let off = reach * (f64::from(i) / 3.0 - 1.0);
                let (gx, gy) = prep.gradient_at(centre + out * (r + off));
                gx * out.x + gy * out.y
            })
            .max_by(|a, b| a.abs().total_cmp(&b.abs()))
            .unwrap_or(0.0);
        if strongest >= STEP {
            pos += 1;
        } else if strongest <= -STEP {
            neg += 1;
        }
    }
    pos.max(neg) as f64 >= SEEN * f64::from(RAYS)
}

/// How far the rim, points by angle, is from the middle at `angle`, between the points beside it.
fn radius_at(rim: &[(f64, f64)], angle: f64) -> f64 {
    let after = rim.partition_point(|(a, _)| *a <= angle);
    let (a1, r1) = rim[after % rim.len()];
    let (a0, r0) = rim[(after + rim.len() - 1) % rim.len()];
    let gap = (a1 - a0).rem_euclid(TAU);
    if gap < 1e-9 {
        return r0;
    }
    r0 + (r1 - r0) * ((angle - a0).rem_euclid(TAU) / gap)
}
