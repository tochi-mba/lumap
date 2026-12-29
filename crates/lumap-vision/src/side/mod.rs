//! One fitted line per side in undistorted camera space, with competing rivals and error bounds.
//!
//! Builds on [`crate::side_snap::lines`] (`Side` and `Line`) and [`crate::features::prepared`]
//! (`sample`, `SIGMA`), never touching sawtoothed projector-space photos.
//!
//! Pipeline:
//! 1. [`peaks`]: sub-pixel directional gradient peaks along undistorted camera normals.
//! 2. [`vote`]: `0.5 px` offset voting to collect up to 3 competing parallel lines.
//! 3. [`fit`]: Tukey-weighted total least squares line fit, slow-curve check, and 3-sigma bound.
//! 4. [`choose`]: `3^4 = 81`-set joint 4-side selection keeping the runner-up rival when close.

pub mod carry;
pub mod choose;
pub mod corner;
pub mod crossings_quad;
pub mod fit;
pub mod peaks;
pub mod vote;

pub use choose::ChosenQuad;
pub use fit::FittedLine;
pub use peaks::{GradientField, Peak, SampledSide};
pub use vote::VotedCandidate;

use crate::image::Gray;
use crate::lens::LensDistortion;
use crate::side_snap::lines::{Line, Side};
use lumap_core::geom::Vec2;

/// One fitted competing line candidate for a single side.
#[derive(Debug, Clone, PartialEq)]
pub struct SideCandidate {
    /// Refined Tukey-TLS line with 3-sigma error bound and curve flag.
    pub line: FittedLine,
    /// Share of sampling stations supporting this line (`0..=1`).
    pub support: f64,
    /// Median gradient strength across inlier peaks (Sobel units).
    pub strength: f64,
    /// `true` when brightness rises going outward along `side.out`.
    pub lighter: bool,
    /// `true` when a slow quadratic curve fits clearly better than a straight line.
    pub curved: bool,
}

impl SideCandidate {
    /// Converts this candidate to the shared [`Line`] summary from `side_snap`.
    pub fn to_snap_line(&self) -> Line {
        self.line.to_snap_line()
    }

    /// Signed normal offset from the input side at normalised position `t`.
    pub fn offset_at(&self, t: f64) -> f64 {
        self.line.offset_at(t)
    }

    /// Returns `true` when this candidate sits more than `px` away from `other` at either end.
    pub fn apart(&self, other: &Self, px: f64) -> bool {
        self.to_snap_line().apart(&other.to_snap_line(), px)
    }
}

/// Fitted line result and up to three competing rivals for one side of an outline.
#[derive(Debug, Clone, PartialEq)]
pub struct FittedSide {
    /// Original input side in undistorted camera coordinates.
    pub input: Side,
    /// Winning candidate after object-level selection (or highest-scoring candidate before).
    pub best: Option<SideCandidate>,
    /// Up to three distinct fitted candidates ranked by strength and support.
    pub candidates: Vec<SideCandidate>,
    /// `true` when no candidate reached 40% support (soft/unseen edge: keep input side).
    pub soft_edge: bool,
    /// `true` when the leading candidate is noticeably curved.
    pub curved: bool,
    /// Local gradient noise estimate along the side (Sobel units).
    pub noise: f64,
}

/// Finds and refines up to three competing fitted line candidates for one side in undistorted
/// camera coordinates.
///
/// `bend` maps an ideal undistorted camera point back to where the lens shows it in the photo.
pub fn find_side_candidates(
    field: &GradientField,
    side: Side,
    reach: f64,
    bend: &dyn Fn(Vec2) -> Vec2,
) -> FittedSide {
    let sampled = peaks::sample_side_peaks(field, side, reach, bend);
    let voted = vote::vote_candidates(&sampled, reach);
    let mut candidates: Vec<SideCandidate> = Vec::new();
    for v in &voted {
        let Some(line) = fit::fit_candidate(&sampled, v) else {
            continue;
        };
        if line.support < vote::MIN_SUPPORT {
            continue;
        }
        let cand = SideCandidate {
            support: line.support,
            strength: line.strength,
            lighter: line.lighter,
            curved: line.curved,
            line,
        };
        if candidates
            .iter()
            .all(|prev| prev.apart(&cand, vote::MIN_APART_PX))
        {
            candidates.push(cand);
        }
        if candidates.len() >= vote::MAX_CANDIDATES {
            break;
        }
    }
    let best = candidates.first().cloned();
    let soft_edge = best.is_none();
    let curved = best.as_ref().is_some_and(|c| c.curved);
    FittedSide {
        input: side,
        best,
        candidates,
        soft_edge,
        curved,
        noise: sampled.noise,
    }
}

/// Builds a camera-space [`Side`] with outward unit normal pointing away from the polygon.
fn side_from_quad(corners: [Vec2; 4], i: usize, turn: f64) -> Side {
    let a = corners[i];
    let b = corners[(i + 1) % 4];
    let d = b - a;
    let len = d.length().max(1e-6);
    Side {
        a,
        b,
        out: Vec2::new(d.y, -d.x).scale(turn / len),
    }
}

/// Fits all four sides of a quad in undistorted camera space, evaluates all up to `3^4 = 81`
/// combinations jointly, and returns the winning quad plus any close runner-up rival.
///
/// `corners` are given in **observed** camera pixels (the lens model undistorts them before
/// sampling and re-distorts sample coordinates back into the photo).
pub fn fit_object_sides(
    white: &Gray,
    black: &Gray,
    corners: [Vec2; 4],
    lens: Option<&LensDistortion>,
    reach: f64,
) -> ChosenQuad {
    let reach = if reach.is_finite() && reach > 0.0 {
        reach
    } else {
        peaks::DEFAULT_REACH
    };
    let ideal: [Vec2; 4] = corners.map(|p| lens.map_or(p, |l| l.undistort(p)));
    let area2: f64 = (0..4).map(|i| ideal[i].cross(ideal[(i + 1) % 4])).sum();
    let turn = if area2 < 0.0 { -1.0 } else { 1.0 };
    let sides_in = [
        side_from_quad(ideal, 0, turn),
        side_from_quad(ideal, 1, turn),
        side_from_quad(ideal, 2, turn),
        side_from_quad(ideal, 3, turn),
    ];
    let Some(field) = GradientField::new(white, black, &corners, reach) else {
        let empty = sides_in.map(|input| FittedSide {
            input,
            best: None,
            candidates: Vec::new(),
            soft_edge: true,
            curved: false,
            noise: 0.0,
        });
        return ChosenQuad {
            sides: empty,
            chosen: [None; 4],
            corners: ideal,
            score: 0.0,
            rival: None,
            unsure: true,
            margin: 0.0,
        };
    };
    let bend = |p: Vec2| lens.map_or(p, |l| l.distort(p));
    let fitted = sides_in.map(|s| find_side_candidates(&field, s, reach, &bend));
    choose::choose_quad(fitted, ideal, reach)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    /// Deterministic xorshift64 PRNG for repeatable synthetic room tests.
    struct Rng(u64);

    impl Rng {
        fn next_u64(&mut self) -> u64 {
            let mut x = self.0;
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            self.0 = x;
            x
        }

        fn next_signed(&mut self) -> f64 {
            ((self.next_u64() as f64 / u64::MAX as f64) * 2.0) - 1.0
        }

        fn next_gauss(&mut self) -> f64 {
            let u = (0..6).map(|_| self.next_signed()).sum::<f64>();
            u * 0.707
        }
    }

    /// Renders a synthetic door with two parallel mouldings spaced 12 px apart outside it.
    fn render_door_with_mouldings(
        w: u32,
        h: u32,
        door: [f64; 4],
        noise_sigma: f64,
        seed: u64,
        lens: Option<&LensDistortion>,
    ) -> Gray {
        let [x0, y0, x1, y1] = door;
        let mut rng = Rng(seed);
        let mut data = vec![0u8; (w * h) as usize];
        for y in 0..h {
            for x in 0..w {
                let obs = Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5);
                let p = lens.map_or(obs, |l| l.undistort(obs));
                let dx_out = (x0 - p.x).max(p.x - x1);
                let dy_out = (y0 - p.y).max(p.y - y1);
                let dist_out = dx_out.max(dy_out);
                // Anti-aliased soft 1 px transitions mimic real camera optics.
                let base = if dist_out < -0.5 {
                    105.0
                } else if dist_out < 0.5 {
                    105.0 + (dist_out + 0.5) * 75.0
                } else {
                    180.0
                };
                // Moulding 1 at +12 px outside door (weaker trim band, 3 px wide).
                let m1 = (-((dist_out - 12.0) / 1.5).powi(2)).exp() * -32.0;
                // Moulding 2 at +24 px outside door (second weaker trim band, 3 px wide).
                let m2 = (-((dist_out - 24.0) / 1.5).powi(2)).exp() * -28.0;
                let noisy = base + m1 + m2 + rng.next_gauss() * noise_sigma;
                data[(y * w + x) as usize] = noisy.round().clamp(0.0, 255.0) as u8;
            }
        }
        Gray {
            width: w,
            height: h,
            data,
        }
    }

    #[test]
    fn door_with_two_mouldings_12px_apart_and_8px_start_error() {
        let rooms = 20usize;
        let mut sides_total = 0usize;
        let mut sides_within_03px = 0usize;
        let mut rooms_won_door = 0usize;
        let black = Gray::new(320, 240);
        let lens = LensDistortion {
            k1: -0.025,
            k2: 0.0,
            cx: 160.0,
            cy: 120.0,
            scale: 160.0,
        };
        for r in 0..rooms {
            let mut rng = Rng(0x51de_0001 + r as u64 * 997);
            let door = [
                76.0 + rng.next_signed() * 4.0,
                56.0 + rng.next_signed() * 4.0,
                244.0 + rng.next_signed() * 4.0,
                184.0 + rng.next_signed() * 4.0,
            ];
            let white = render_door_with_mouldings(
                320,
                240,
                door,
                2.5,
                0xbeef_1000 + r as u64,
                Some(&lens),
            );
            let true_ideal = [
                Vec2::new(door[0], door[1]),
                Vec2::new(door[2], door[1]),
                Vec2::new(door[2], door[3]),
                Vec2::new(door[0], door[3]),
            ];
            let shifted_ideal =
                true_ideal.map(|c| c + Vec2::new(rng.next_signed() * 8.0, rng.next_signed() * 8.0));
            let shifted_obs = shifted_ideal.map(|c| lens.distort(c));
            let res = fit_object_sides(&white, &black, shifted_obs, Some(&lens), 18.0);
            let mut room_ok = true;
            for i in 0..4 {
                sides_total += 1;
                let a = res.corners[i];
                let b = res.corners[(i + 1) % 4];
                let true_mid = true_ideal[i].lerp(true_ideal[(i + 1) % 4], 0.5);
                let edge = b - a;
                let d = edge.scale(1.0 / edge.length().max(1e-9));
                let err = (true_mid - a).cross(d).abs();
                if err <= 0.3 {
                    sides_within_03px += 1;
                } else {
                    room_ok = false;
                }
            }
            if room_ok {
                rooms_won_door += 1;
            }
        }
        assert!(
            sides_within_03px * 100 >= sides_total * 95,
            "expected >=95% of sides within 0.3 px, got {sides_within_03px}/{sides_total}"
        );
        assert!(
            rooms_won_door * 100 >= rooms * 95,
            "expected door to beat mouldings in >=95% of rooms, got {rooms_won_door}/{rooms}"
        );
    }

    #[test]
    fn flat_photo_marks_all_sides_soft_edge_and_keeps_input() {
        let white = Gray::from_fn(120, 90, |_, _| 128);
        let black = Gray::new(120, 90);
        let corners = [
            Vec2::new(20.0, 20.0),
            Vec2::new(100.0, 20.0),
            Vec2::new(100.0, 70.0),
            Vec2::new(20.0, 70.0),
        ];
        let res = fit_object_sides(&white, &black, corners, None, 10.0);
        assert!(res.sides.iter().all(|s| s.soft_edge));
        assert!(res.chosen.iter().all(Option::is_none));
        assert!(res.unsure);
        for (actual, expected) in res.corners.into_iter().zip(corners) {
            assert!(actual.distance(expected) < 1e-9);
        }
    }

    #[test]
    fn bowed_edge_is_flagged_as_curved() {
        let white = Gray::from_fn(160, 120, |x, y| {
            let t = (f64::from(x) - 20.0) / 120.0;
            let u = t - 0.5;
            let edge_y = 60.0 + 12.0 * (0.25 - u * u);
            if f64::from(y) + 0.5 > edge_y {
                200
            } else {
                80
            }
        });
        let black = Gray::new(160, 120);
        let field = GradientField::new(
            &white,
            &black,
            &[Vec2::new(20.0, 60.0), Vec2::new(140.0, 60.0)],
            12.0,
        )
        .unwrap();
        let side = Side {
            a: Vec2::new(20.0, 61.5),
            b: Vec2::new(140.0, 61.5),
            out: Vec2::new(0.0, 1.0),
        };
        let fitted = find_side_candidates(&field, side, 12.0, &|p| p);
        assert!(!fitted.soft_edge);
        assert!(fitted.curved, "expected bowed edge to be marked curved");
    }
}
