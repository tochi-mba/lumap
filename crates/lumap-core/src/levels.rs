//! Balancing how bright each surface is drawn.
//!
//! A projector puts the same light on everything, but a white box sends back several times
//! what dark furniture does. Drawn at the level that suits the furniture, the box glares flat
//! white to the camera and to the eye; on a test rig a white box, a white lamp and an egg
//! carton all had to come down to about a third. Each surface's brightness under the
//! projector's white is measured from the scan; the pale ones are brought down towards the
//! darker ones, and nothing is brought up (a level cannot go above full).

use crate::geom::Vec2;
use crate::mask::combined_coverage;
use crate::project::Surface;
use crate::warp::{Warp, WarpKind};

/// The share of surfaces, darkest first, whose brightness the others are brought down to.
pub const REFERENCE: f64 = 0.3;
/// The lowest level balancing sets: a surface any dimmer than this is better left to the
/// person to judge.
pub const FLOOR: f64 = 0.25;

/// The level for each measured surface, in the order given: `brightness` is what the camera
/// sees of it under the projector's white, less what it sees under black, any scale. Pale
/// surfaces come down towards the [`REFERENCE`] brightness, never below [`FLOOR`]; the rest
/// stay at full. Fewer than two measured surfaces are all left at full.
pub fn balance(brightness: &[f64]) -> Vec<f64> {
    let mut known: Vec<f64> = brightness
        .iter()
        .copied()
        .filter(|b| b.is_finite() && *b > 0.0)
        .collect();
    if known.len() < 2 {
        return vec![1.0; brightness.len()];
    }
    known.sort_by(f64::total_cmp);
    let at = ((known.len() - 1) as f64 * REFERENCE).round() as usize;
    let reference = known[at];
    brightness
        .iter()
        .map(|b| {
            if b.is_finite() && *b > 0.0 {
                ((reference / b).clamp(FLOOR, 1.0) * 100.0).round() / 100.0
            } else {
                1.0
            }
        })
        .collect()
}

/// Points spread over a surface, in normalised output coordinates: an `n` by `n` grid over
/// its own square, without the parts its masks hide. Empty for a warp that cannot be placed.
pub fn spread(surface: &Surface, n: u32) -> Vec<Vec2> {
    let n = n.max(2);
    let mut out = Vec::new();
    let place: Box<dyn Fn(Vec2) -> Option<Vec2>> = match &surface.warp {
        WarpKind::Quad(q) => match q.homography() {
            Ok(h) => Box::new(move |uv| h.map(uv)),
            Err(_) => return out,
        },
        WarpKind::Bezier(b) => {
            if b.tessellate(1).is_err() {
                return out;
            }
            let b = b.clone();
            Box::new(move |uv| Some(b.evaluate(uv.x, uv.y)))
        }
    };
    for j in 0..n {
        for i in 0..n {
            let uv = Vec2::new(
                (f64::from(i) + 0.5) / f64::from(n),
                (f64::from(j) + 0.5) / f64::from(n),
            );
            if combined_coverage(&surface.masks, uv) < 0.5 {
                continue;
            }
            if let Some(p) = place(uv).filter(|p| p.is_finite()) {
                out.push(p);
            }
        }
    }
    out
}

#[cfg(test)]
#[allow(clippy::float_cmp)]
mod tests {
    use super::*;
    use crate::mask::Mask;
    use crate::project::demo_project;
    use crate::warp::Quad;

    #[test]
    fn pale_surfaces_come_down_towards_the_darker_ones() {
        // Dark furniture at 60 and 70, a wall at 90, a white box at 220.
        let levels = balance(&[60.0, 70.0, 220.0, 90.0]);
        assert_eq!(levels, [1.0, 1.0, 0.32, 0.78]);
        // A blinding one stops at the floor; unmeasured ones stay at full.
        assert_eq!(
            balance(&[10.0, 12.0, 250.0, f64::NAN, 0.0]),
            [1.0, 1.0, 0.25, 1.0, 1.0]
        );
        // One surface, or none measured, has nothing to be balanced against.
        assert_eq!(balance(&[200.0]), [1.0]);
        assert_eq!(balance(&[0.0, f64::INFINITY]), [1.0, 1.0]);
        assert_eq!(balance(&[]), Vec::<f64>::new());
    }

    #[test]
    fn points_are_spread_over_the_surface_and_kept_off_what_its_masks_hide() {
        let mut s = demo_project().surfaces[0].clone();
        s.warp = WarpKind::Quad(Quad {
            corners: [
                Vec2::new(0.2, 0.2),
                Vec2::new(0.6, 0.2),
                Vec2::new(0.6, 0.6),
                Vec2::new(0.2, 0.6),
            ],
        });
        s.masks.clear();
        let all = spread(&s, 10);
        assert_eq!(all.len(), 100);
        assert!(all
            .iter()
            .all(|p| (0.2..0.6).contains(&p.x) && (0.2..0.6).contains(&p.y)));
        // A window over the left half keeps only the left half.
        s.masks = vec![Mask::window(vec![
            Vec2::new(0.0, 0.0),
            Vec2::new(0.5, 0.0),
            Vec2::new(0.5, 1.0),
            Vec2::new(0.0, 1.0),
        ])];
        let left = spread(&s, 10);
        assert_eq!(left.len(), 50);
        assert!(left.iter().all(|p| p.x < 0.4));
        // A quad folded onto a line has nowhere to put them.
        s.warp = WarpKind::Quad(Quad {
            corners: [Vec2::new(0.1, 0.1); 4],
        });
        assert!(spread(&s, 10).is_empty());
    }
}
