//! The camera's focal length, from two scans between which the camera turned a little, hardly
//! moved, and the projector stood still.
//!
//! Such a pair gives no depth, but how the picture stretches as the camera turns depends on the
//! focal length. Both scans are of one camera, so they share it, and the lens's bend too. They
//! are paired through the projector's pixels and fitted camera to camera, so nothing is assumed
//! of the projector's picture, and not that the camera only turned: it always moves a little.
//!
//! **What would spoil it is fitted as well.** A projector that turned between the scans looks
//! much like a camera that moved, and a zoom much like a step forward: either gives a wrong focal
//! length with hardly any misfit to show for it. So the projector's shift and the change of
//! zoom are unknowns too. Clearly not nought, the pair is refused; hard to tell from nought, the
//! focal length's error mostly grows until it is no answer. Not always: in a simulation about one
//! pair in eight whose projector had moved 3 to 10 pixels still gave an answer, and about one in
//! four of those answers was further off than its [`Focal::percent`], at worst by 19 %.

use super::directions::CameraIntrinsics;
use crate::depth::{add3, norm3, scale3};
use crate::lens::LensDistortion;
use crate::stereo_fit::{
    across, cost, median, mul, off_line, ray, refine, turn, Fit, Pair, Step, M3,
};
use crate::stereo_pose::{Eye, Match, NotKnown, FLAT, MIN_POINTS};
use lumap_core::geom::Vec2;

/// Grid places between the three readings whose straightness tells their noise, and either side
/// of the one whose slope is taken: far enough that no two share camera pixels.
const APART: usize = 3;
/// The most readings fitted: more hardly improve it.
const FIT_POINTS: usize = 400;
/// The least noise a reading is taken to have, camera pixels.
const LEAST_NOISE: f64 = 0.02;
/// How far each spoiler may be off before anything is measured (one sigma): the lens's bend from
/// what the scan said, the projector's picture as a share of its width (10 pixels of 1280), and
/// the zoom as a share of the focal length.
const LOOSE_BEND: f64 = 0.03;
const LOOSE_SHIFT: f64 = 0.008;
const LOOSE_ZOOM: f64 = 0.03;
/// No lens bends, and no zoom changes, more than this here; the fit must not wander off.
const MOST_BEND: f64 = 0.5;
const MOST_ZOOM: f64 = 0.2;
/// Off by this many times the readings' noise, something moved. In a simulation of the test
/// room, pairs with nothing moved came to 0.5 to 1.1 and a projector turned 10 pixels to 2 to 7,
/// but for one of ten at 1.0, which [`CHANGED`] caught.
const MISFIT: f64 = 1.3;
/// Over this many errors from nought, the projector or the zoom did change.
const CHANGED: f64 = 3.0;
/// The error (one sigma, a share of the focal length) over which it is not an answer: it is to
/// be known within 3 % at two sigma.
const UNSURE: f64 = 0.015;
/// What the fit cannot see of its own error, as a share of the focal length.
const LEAST_ERROR: f64 = 0.005;
/// A start that ends this near the best (in squared errors, four sigma) and says another focal
/// length, by this share, is a rival: then there is no one answer.
const RIVAL: f64 = 16.0;
const RIVAL_OFF: f64 = 0.03;
/// Where the fit starts: shares of the usual phone's focal length, and ways the camera may have
/// moved.
const STARTS: [f64; 2] = [0.8, 1.2];
const WAYS: [[f64; 3]; 5] = [
    [1.0, 0.0, 0.0],
    [0.0, 1.0, 0.0],
    [1.0, 1.0, 0.0],
    [1.0, -1.0, 0.0],
    [0.0, 0.0, 1.0],
];
/// The unknowns, in this order: the focal length (its logarithm), the turn (three), the way the
/// camera moved (two), then the spoilers: the bend, the projector's shift (two) and the zoom.
const UNKNOWNS: usize = 10;
const SPOILERS: usize = 6;

/// A camera's focal length, in pixels of its straightened picture.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Focal {
    /// The focal length.
    pub px: f64,
    /// Its error, one sigma, if one camera made both scans and neither the projector nor the
    /// zoom changed between them: it does not cover a change that slipped through.
    pub error: f64,
}

impl Focal {
    /// How well it is known, in whole per cent (two sigma, never under one).
    #[must_use]
    pub fn percent(&self) -> f64 {
        (200.0 * self.error / self.px).ceil().max(1.0)
    }
}

/// One projector pixel as both scans see it, and how the second's position changes for a
/// projector pixel across and down.
struct Reading {
    a: Vec2,
    b: Vec2,
    right: Vec2,
    down: Vec2,
}

/// A grid of matches, row by row.
struct Grid<'a> {
    across: usize,
    cells: &'a [Option<Match>],
}

impl Grid<'_> {
    fn at(&self, x: usize, y: usize) -> Option<&Match> {
        (x < self.across).then_some(())?;
        self.cells.get(y * self.across + x)?.as_ref()
    }

    fn places(&self) -> impl Iterator<Item = (usize, usize)> {
        let across = self.across;
        (0..self.cells.len()).map(move |i| (i % across, i / across))
    }

    /// The noise of a reading, camera pixels: how far three in a row are from evenly spaced.
    fn noise(&self, lens: &LensDistortion) -> Option<f64> {
        let mut off = Vec::new();
        for (x, y) in self.places() {
            for (dx, dy) in [(APART, 0), (0, APART)] {
                let (Some(p), Some(q), Some(r)) = (
                    self.at(x, y),
                    self.at(x + dx, y + dy),
                    self.at(x + 2 * dx, y + 2 * dy),
                ) else {
                    continue;
                };
                for three in [[p.a, q.a, r.a], [p.b, q.b, r.b]] {
                    let [p, q, r] = three.map(|at| lens.undistort(at));
                    let bend = p - q.scale(2.0) + r;
                    off.extend([bend.x.abs(), bend.y.abs()]);
                }
            }
        }
        // The middle one of a normal spread's sizes, and what three readings add up to.
        median(&mut off).map(|m| (1.4826 * m / 6.0_f64.sqrt()).max(LEAST_NOISE))
    }

    fn readings(&self) -> Vec<Reading> {
        let slope = |from: &Match, to: &Match| {
            (to.b - from.b).scale(1.0 / (to.p.x - from.p.x + to.p.y - from.p.y))
        };
        self.places()
            .filter_map(|(x, y)| {
                let m = self.at(x, y)?;
                let (left, above) = (x.checked_sub(APART)?, y.checked_sub(APART)?);
                Some(Reading {
                    a: m.a,
                    b: m.b,
                    right: slope(self.at(left, y)?, self.at(x + APART, y)?),
                    down: slope(self.at(x, above)?, self.at(x, y + APART)?),
                })
            })
            .collect()
    }
}

/// One start of the fit.
struct Start<'a> {
    eye: &'a Eye,
    readings: &'a [Reading],
    noise: f64,
    loose: [f64; UNKNOWNS - SPOILERS],
    first: Step,
    across: ([f64; 3], [f64; 3]),
}

impl Start<'_> {
    /// How far every pair of rays is from meeting, in noises, and every spoiler from nought, in
    /// what it may be. `None` for cameras there are none of.
    fn errors(&self, x: &[f64]) -> Option<Vec<f64>> {
        let width = self.eye.width();
        let (bend, right, down, zoom) = (x[6], x[7], x[8], x[9]);
        let fa = x[0].exp();
        let fb = fa * zoom.exp();
        let usual = fa > 0.35 * width && fa < 3.5 * width;
        if !usual || bend.abs() > MOST_BEND || zoom.abs() > MOST_ZOOM {
            return None;
        }
        let lens = LensDistortion {
            k1: self.eye.lens.k1 + bend,
            ..self.eye.lens
        };
        let aside = add3(scale3(self.across.0, x[4]), scale3(self.across.1, x[5]));
        let essential: M3 = Step {
            turn: mul(&turn([x[1], x[2], x[3]]), &self.first.turn),
            way: norm3(add3(self.first.way, aside)),
        }
        .essential();
        let middle = self.eye.middle();
        let off = |r: &Reading| {
            let b = r.b - r.right.scale(right) - r.down.scale(down);
            let ra = ray(lens.undistort(r.a), fa, middle);
            let rb = ray(lens.undistort(b), fb, middle);
            off_line(&essential, ra, rb, fa, fb) / self.noise
        };
        let mut out: Vec<f64> = self.readings.iter().map(off).collect();
        out.extend(x[SPOILERS..].iter().zip(self.loose).map(|(x, l)| x / l));
        Some(out)
    }
}

/// The focal length of the camera `eye` that made both scans, whose matches are `cells`: a grid
/// over the projector's picture, `across` to a row. Fitted from several starts: takes a second.
pub(crate) fn from_a_turn(
    eye: &Eye,
    projector: (u32, u32),
    across_grid: usize,
    cells: &[Option<Match>],
) -> Result<Focal, NotKnown> {
    let grid = Grid {
        across: across_grid.max(1),
        cells,
    };
    let all = grid.readings();
    if all.len() < MIN_POINTS {
        return Err(NotKnown::TooFew);
    }
    // One flat wall fits any focal length, and the fit does not notice.
    let wide = f64::from(projector.0);
    let beam = Pair {
        a: (eye.width(), eye.middle()),
        b: (wide, Vec2::new(wide / 2.0, f64::from(projector.1) / 2.0)),
    };
    let seen: Vec<(Vec2, Vec2)> = cells
        .iter()
        .flatten()
        .step_by(all.len().div_ceil(FIT_POINTS))
        .map(|m| (eye.lens.undistort(m.a), m.p))
        .collect();
    if beam.flat_share(&seen) > FLAT {
        return Err(NotKnown::Flat);
    }
    let noise = grid.noise(&eye.lens).ok_or(NotKnown::TooFew)?;
    let thin = all.len().div_ceil(FIT_POINTS);
    let readings: Vec<Reading> = all.into_iter().step_by(thin).collect();

    // A turn moves the whole picture: that is where the fit starts from.
    let shift = |side: fn(Vec2) -> f64| {
        let mut by: Vec<f64> = readings.iter().map(|r| side(r.b - r.a)).collect();
        median(&mut by)
    };
    let (Some(right), Some(down)) = (shift(|v| v.x), shift(|v| v.y)) else {
        return Err(NotKnown::TooFew);
    };
    let usual = CameraIntrinsics::guess(eye.size.0, eye.size.1).focal;
    let mut found: Vec<(f64, Fit)> = Vec::new();
    for focal in STARTS.map(|share| share * usual) {
        for way in WAYS.map(norm3) {
            let start = Start {
                eye,
                readings: &readings,
                noise,
                loose: [
                    LOOSE_BEND,
                    LOOSE_SHIFT * wide,
                    LOOSE_SHIFT * wide,
                    LOOSE_ZOOM,
                ],
                first: Step {
                    turn: turn([-down / focal, right / focal, 0.0]),
                    way,
                },
                across: across(way),
            };
            let mut x = vec![0.0; UNKNOWNS];
            x[0] = focal.ln();
            let Some(fit) = refine(|x| start.errors(x), x) else {
                continue;
            };
            if let Some(off) = start.errors(&fit.x) {
                found.push((cost(&off, 1.0), fit));
            }
        }
    }
    judge(&found)
}

/// What the starts say together.
fn judge(found: &[(f64, Fit)]) -> Result<Focal, NotKnown> {
    let (least, best) = found
        .iter()
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .ok_or(NotKnown::Unsure)?;
    // Errors are in noises already: a fit better than the noise is luck, not certainty.
    let unsure = |k: usize| best.unsure(k) / best.sigma.min(1.0);
    let changed = (SPOILERS + 1..UNKNOWNS).any(|k| best.x[k].abs() > CHANGED * unsure(k));
    if best.sigma > MISFIT || changed {
        return Err(NotKnown::Disagree);
    }
    let error = unsure(0);
    let rival = found.iter().any(|(cost, fit)| {
        let off = (fit.x[0] - best.x[0]).abs();
        cost - least < RIVAL && off > RIVAL_OFF.max(3.0 * error)
    });
    // Asked this way round, an error that is no number is not an answer either.
    let sure = error < UNSURE && !rival;
    if !sure {
        return Err(NotKnown::Unsure);
    }
    let px = best.x[0].exp();
    Ok(Focal {
        px,
        error: px * error.hypot(LEAST_ERROR),
    })
}
