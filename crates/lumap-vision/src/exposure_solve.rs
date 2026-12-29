//! The gains of a whole scan, from the rule that light adds up.
//!
//! A pattern `P` and its inverse `Q` light every place once between them, as white does alone,
//! and the room's own light is in both. So `P / p + Q / q = W / w + B / b = S` at every place of
//! the picture, with one `S` for all pairs: `S` is their median, and each photo's gain is fitted
//! to it in turn until nothing moves.
//!
//! These things make that hold for a dim room and a noisy camera:
//!
//! - It works on tiles, whose noise is a fraction of a pixel's, and takes what noise is left
//!   out of the fit. A plain fit takes noise for contrast and pulls the gains of weak photos down
//!   by a third or more.
//! - Stripes finer than a tile look the same in `P` and `Q`, so the rule cannot tell their two
//!   gains apart. There both photos are equally bright instead (`Solver::balance`).
//! - A stripe wider than the picture leaves one photo dark all over and the other lit all over.
//!   Where the projector's light falls off across the wall the rule still tells their gains
//!   apart. On an evenly lit wall it cannot, and they are not equally bright: the dark one is as
//!   bright as the dark side of the stripes that show, the lit one as their lit side
//!   (`Solver::read_whole_stripes`).
//! - Stripes that show put each photo of a pair above the other somewhere. A fit that leaves
//!   one of them the brighter all over is right only when the pair is white and black once more
//!   (`Solver::is_white_and_black`). Otherwise it took something else for exposure, and is left
//!   out.
//! - Black takes part only once, with white. How well the picture ties it down is worked out and
//!   told in `Exposure::spread`.

use super::{
    quantile, tile_means, tile_side, Exposure, GAIN_MAX, GAIN_MIN, MAX_NO_ANCHOR_SPREAD,
    MIN_ANCHOR_FRACTION,
};
use crate::Gray;

/// Rounds of fitting every photo to the common sum.
const ROUNDS: usize = 12;
/// A round that moves no gain by more than this is the last.
const SETTLED: f64 = 1e-3;
/// Up to this share of noise in what tells a pattern from its inverse, the fit is right.
const CLEAR: f64 = 0.012;
/// Above this share there is nothing but noise to tell two photos apart by.
const MOSTLY_NOISE: f64 = 0.3;
/// Residuals beyond this many times their usual size count less and less.
const USUAL: f64 = 2.0;
/// Parts along each side of the picture in which a pattern is compared with its inverse.
const PARTS: usize = 8;
/// Tiles along each side of a cell, in which white and black are compared with the sum.
const CELL: usize = 4;
/// A photo of a stripe wider than the picture lies on its own side in this share of the tiles.
/// Chosen, not derived: stripes that show reach about half ([`SAME_SIDE`]). In the drawn rooms of
/// this crate's tests [`Solver::whole`] found 0.98 or more for such pairs, and
/// [`Solver::is_white_and_black`] 0.83 or more where white and black lie well apart.
const WHOLE: f64 = 0.8;
/// How much further than the fitted photos' gains lie apart the other reading of such a pair
/// has to put its two gains. Chosen, not derived: the swing is known from a few photos only, so
/// it gets a quarter more. In the drawn rooms the other reading lay over eight times beyond the
/// swing; where the room is twelve times as bright as the projector's light, 1.14 times.
const BEYOND: f64 = 1.25;
/// How far from white or black a photo may lie to be on that side, as a share of what lies
/// between the two. A right fit puts it at 0. Stripes that show move a photo from tile to tile
/// by the whole of what lies between, so a wrong fit leaves it half of that or more off in the
/// lit or in the dark tiles. This is the middle of 0 and a half.
const SAME_SIDE: f64 = 0.25;

/// The usual size of `residuals` (their spread, as a standard deviation), never under a
/// twentieth of a level: whole levels leave none at all.
fn usual(residuals: impl Iterator<Item = f64>) -> f64 {
    let mut sizes: Vec<f64> = residuals.map(f64::abs).collect();
    (1.4826 * quantile(&mut sizes, 0.5).unwrap_or(0.0)).max(0.05)
}

/// How much a residual counts beside others of the size `usual`.
fn weight(residual: f64, usual: f64) -> f64 {
    let most = USUAL * usual;
    if residual.abs() <= most {
        1.0
    } else {
        most / residual.abs()
    }
}

/// Two photos and what they add up to, place by place.
#[derive(Default)]
struct Places {
    first: Vec<f64>,
    second: Vec<f64>,
    sum: Vec<f64>,
}

/// `first * a + second * b = sum`, solved for `a` and `b`.
struct TwoFit {
    a: f64,
    b: f64,
    /// Share of what tells the two photos apart that is noise.
    noise: f64,
    /// How far off `b` may be by chance, as a share of it.
    b_error: f64,
}

impl Places {
    fn push(&mut self, first: f64, second: f64, sum: f64) {
        self.first.push(first);
        self.second.push(second);
        self.sum.push(sum);
    }

    fn len(&self) -> usize {
        self.sum.len()
    }

    fn rows(&self) -> impl Iterator<Item = (f64, f64, f64)> + '_ {
        let pairs = self.first.iter().zip(&self.second);
        pairs.zip(&self.sum).map(|((&p, &q), &s)| (p, q, s))
    }

    /// Fits both factors, starting from `start`. `None` when the photos do not tell them apart.
    fn fit(&self, start: (f64, f64)) -> Option<TwoFit> {
        if self.len() < 16 {
            return None;
        }
        let (mut a, mut b) = start;
        let mut spread = usual(self.rows().map(|(p, q, s)| a * p + b * q - s));
        let (mut pp, mut qq, mut pq, mut count) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
        for round in 0..6 {
            // Both photos carry about the same noise in levels, and `spread` is what it comes to
            // in the sum. The first rounds still have the wrong factors in it.
            let noise = if round < 2 {
                0.0
            } else {
                spread * spread / (a * a + b * b)
            };
            let (mut ps, mut qs) = (0.0, 0.0);
            (pp, qq, pq, count) = (0.0, 0.0, 0.0, 0.0);
            for (p, q, s) in self.rows() {
                let w = weight(a * p + b * q - s, spread);
                pp += w * p * p;
                qq += w * q * q;
                pq += w * p * q;
                ps += w * p * s;
                qs += w * q * s;
                count += w;
            }
            pp -= count * noise;
            qq -= count * noise;
            let det = pp * qq - pq * pq;
            if pp <= 0.0 || qq <= 0.0 || det <= 1e-9 * pp * qq {
                return None;
            }
            (a, b) = ((qq * ps - pq * qs) / det, (pp * qs - pq * ps) / det);
            if !(a.is_finite() && b.is_finite() && a > 0.0 && b > 0.0) {
                return None;
            }
            spread = usual(self.rows().map(|(p, q, s)| a * p + b * q - s));
        }
        // What of `a * p - b * q` the sum does not explain is what tells the photos apart.
        let noise = spread * spread / (a * a + b * b);
        let (pp_all, qq_all) = (pp + count * noise, qq + count * noise);
        let sums = a * a * pp_all + 2.0 * a * b * pq + b * b * qq_all;
        let differences = a * a * pp_all - 2.0 * a * b * pq + b * b * qq_all;
        let both = a * a * pp_all - b * b * qq_all;
        let apart = (differences - both * both / sums.max(1e-12)) / count.max(1.0);
        let noise = spread * spread / apart.max(1e-12);
        let det = pp * qq - pq * pq;
        (noise <= MOSTLY_NOISE && det > 0.0).then(|| TwoFit {
            a,
            b,
            noise,
            b_error: spread * (pp / det).sqrt() / b,
        })
    }

    /// Whether, with the factors `a` and `b`, each photo is the brighter one in a fiftieth of
    /// the places at least. A pattern and its inverse light different stripes, so with the
    /// right factors neither is brighter everywhere, unless one stripe covers the picture. (The
    /// fiftieth is chosen, not derived: it is for noise and the odd reflection.)
    fn each_brighter_somewhere(&self, a: f64, b: f64) -> bool {
        let first = self.rows().filter(|(p, q, _)| a * p > b * q).count();
        let second = self.rows().filter(|(p, q, _)| a * p < b * q).count();
        first.min(second) * 50 >= self.len()
    }

    /// The factor that brings `first + ratio * second` to the sum.
    fn fit_scale(&self, ratio: f64) -> Option<f64> {
        let light = |p: f64, q: f64| p + ratio * q;
        let mut each: Vec<f64> = self
            .rows()
            .filter(|&(p, q, _)| light(p, q) > 0.0)
            .map(|(p, q, s)| s / light(p, q))
            .collect();
        let mut scale = quantile(&mut each, 0.5)?;
        for _ in 0..4 {
            let spread = usual(self.rows().map(|(p, q, s)| scale * light(p, q) - s));
            let (mut top, mut bottom) = (0.0, 0.0);
            for (p, q, s) in self.rows() {
                let x = light(p, q);
                let w = weight(scale * x - s, spread);
                top += w * x * s;
                bottom += w * x * x;
            }
            if bottom <= 0.0 {
                return None;
            }
            scale = top / bottom;
        }
        (scale.is_finite() && scale > 0.0).then_some(scale)
    }
}

/// How bright a pattern is against its inverse where stripes are too fine to tell apart.
#[derive(Clone, Copy)]
struct Balance {
    /// The pattern's level over its inverse's, in the middle part of the picture's parts.
    ratio: f64,
    /// How far (as a logarithm) four fifths of the parts lie from it.
    parts: f64,
}

struct Solver {
    /// Every photo's tile means; `None` for a photo that is missing.
    tiles: Vec<Option<Vec<f64>>>,
    cols: usize,
    rows: usize,
    /// The pattern of each pair that is there; its inverse is the next photo.
    pairs: Vec<usize>,
    /// Whether the stripes of each of `pairs` showed in the last round, and told its two gains
    /// apart.
    told: Vec<bool>,
    gains: Vec<f64>,
}

impl Solver {
    fn new(photos: &[Option<Gray>], w: u32, h: u32) -> Self {
        let side = tile_side(w, h);
        let tiles: Vec<Option<Vec<f64>>> = photos
            .iter()
            .map(|p| {
                p.as_ref()
                    .filter(|p| (p.width, p.height) == (w, h))
                    .map(|p| tile_means(p, side))
            })
            .collect();
        let pairs: Vec<usize> = (2..photos.len().saturating_sub(1))
            .step_by(2)
            .filter(|&at| tiles[at].is_some() && tiles[at + 1].is_some())
            .collect();
        // Every photo starts at its own brightness: half the projector is lit in each pattern.
        let mut gains: Vec<f64> = tiles
            .iter()
            .map(|t| t.as_ref().map_or(0.0, |t| mean(t)))
            .collect();
        let known: Vec<f64> = pairs
            .iter()
            .flat_map(|&p| [gains[p], gains[p + 1]])
            .collect();
        let level = mean(&known).max(1e-3);
        for gain in &mut gains {
            *gain = if *gain > 1e-3 { *gain / level } else { 1.0 };
        }
        // White and black are the two ends of one pair, which is as bright as any other.
        if let [white, black, ..] = gains.as_mut_slice() {
            let together = f64::midpoint(*white, *black);
            (*white, *black) = (together, together);
        }
        Self {
            tiles,
            cols: (w / side) as usize,
            rows: (h / side) as usize,
            told: vec![false; pairs.len()],
            pairs,
            gains,
        }
    }

    /// How bright the pattern at `pair` is against its inverse: the ratio their gains start at.
    fn start_ratio(&self, pair: usize) -> f64 {
        let light = |at: usize| self.tiles[at].as_ref().map_or(0.0, |t| mean(t));
        let (pattern, inverse) = (light(pair), light(pair + 1));
        if pattern > 1e-3 && inverse > 1e-3 {
            pattern / inverse
        } else {
            1.0
        }
    }

    /// The level of photo `at` in tile `i`; `NaN` where it is clipped.
    fn level(&self, at: usize, i: usize) -> f64 {
        self.tiles[at].as_ref().map_or(f64::NAN, |t| t[i])
    }

    /// The same, divided by the photo's gain.
    fn even(&self, at: usize, i: usize) -> f64 {
        self.level(at, i) / self.gains[at]
    }

    /// The pairs the common sum is taken from. With very few stripes white and black help.
    fn sum_pairs(&self) -> Vec<usize> {
        let mut from = self.pairs.clone();
        if from.len() < 3 {
            from.push(0);
        }
        from
    }

    /// What pattern and inverse add up to in every tile; `NaN` where too few pairs tell.
    fn sums(&self) -> Vec<f64> {
        let from = self.sum_pairs();
        let need = (from.len() / 3).max(from.len().min(2));
        let mut each = Vec::with_capacity(from.len());
        (0..self.cols * self.rows)
            .map(|i| {
                each.clear();
                each.extend(
                    from.iter()
                        .map(|&p| self.even(p, i) + self.even(p + 1, i))
                        .filter(|s| s.is_finite()),
                );
                if each.len() < need {
                    return f64::NAN;
                }
                each.sort_unstable_by(f64::total_cmp);
                let middle = each.len() / 2;
                if each.len().is_multiple_of(2) {
                    f64::midpoint(each[middle - 1], each[middle])
                } else {
                    each[middle]
                }
            })
            .collect()
    }

    /// The tiles that tell something about the pair at `pair`, with their `sums`.
    fn places(&self, pair: usize, sums: &[f64]) -> Places {
        let mut places = Places::default();
        for (i, &sum) in sums.iter().enumerate() {
            let (p, q) = (self.level(pair, i), self.level(pair + 1, i));
            if sum > 1.0 && p.is_finite() && q.is_finite() {
                places.push(p, q, sum);
            }
        }
        places
    }

    /// Compares a pattern with its inverse in 64 parts of the picture. Where stripes are fine,
    /// each part holds as many lit ones as dark ones, and all parts agree.
    fn balance(&self, pair: usize) -> Option<Balance> {
        let mut parts = [(0.0f64, 0.0f64, 0usize); PARTS * PARTS];
        for i in 0..self.cols * self.rows {
            let (p, q) = (self.level(pair, i), self.level(pair + 1, i));
            if p.is_finite() && q.is_finite() {
                let (x, y) = (i % self.cols, i / self.cols);
                let part = &mut parts[y * PARTS / self.rows * PARTS + x * PARTS / self.cols];
                *part = (part.0 + p, part.1 + q, part.2 + 1);
            }
        }
        let full = self.cols * self.rows / (PARTS * PARTS);
        let mut logs: Vec<f64> = parts
            .iter()
            .filter(|(p, q, n)| *n * 2 >= full.max(2) && *p > *n as f64 && *q > *n as f64)
            .map(|(p, q, _)| (p / q).ln())
            .collect();
        if logs.len() < PARTS {
            return None;
        }
        let middle = quantile(&mut logs, 0.5)?;
        let mut off: Vec<f64> = logs.iter().map(|l| (l - middle).abs()).collect();
        Some(Balance {
            ratio: middle.exp(),
            parts: quantile(&mut off, 0.8)?,
        })
    }

    /// Fits the pair at `pair` to `sums`. True when its stripes show and told its two gains
    /// apart.
    fn fit_pair(&mut self, pair: usize, sums: &[f64], balance: Option<Balance>) -> bool {
        let places = self.places(pair, sums);
        let fit = places.fit((1.0 / self.gains[pair], 1.0 / self.gains[pair + 1]));
        let noise = fit.as_ref().map_or(1.0, |f| f.noise);
        // The noisier the fit, the less the parts have to agree to be the better answer.
        let even = balance.filter(|b| noise > CLEAR && b.parts < (2.0 * noise).max(0.04));
        let (ratio, told) = match (even, fit) {
            (Some(even), _) => (even.ratio, false),
            (None, Some(fit)) if places.each_brighter_somewhere(fit.a, fit.b) => {
                (fit.b / fit.a, true)
            }
            (None, Some(fit)) if self.is_white_and_black(pair, &fit, sums) => {
                (fit.b / fit.a, false)
            }
            // Any other fit that leaves one photo the brighter all over the picture read
            // something else than exposure (stripes a little fainter in one photo than in the
            // other, on a wall the room lights far more than the projector does): both photos
            // are equally bright, as the pair started. The gains of the round before are no
            // better than this fit: they led to it.
            (None, Some(_)) => (self.start_ratio(pair), false),
            (None, None) => return false,
        };
        if let Some(scale) = places.fit_scale(ratio) {
            self.gains[pair] = 1.0 / scale;
            self.gains[pair + 1] = 1.0 / (scale * ratio);
        }
        told
    }

    /// Whether, with the factors of `fit`, one photo of the pair at `pair` is as bright as white
    /// and the other as black, place by place: then one stripe covers the picture. White and
    /// black are fitted to the same `sums`, so an error in those moves all four photos alike.
    fn is_white_and_black(&self, pair: usize, fit: &TwoFit, sums: &[f64]) -> bool {
        let start = (1.0 / self.gains[0], 1.0 / self.gains[1]);
        let Some(ends) = self.white_and_black(sums).fit(start) else {
            return false;
        };
        let (mut lit_first, mut dark_first, mut all) = (0usize, 0usize, 0usize);
        for i in (0..sums.len()).filter(|&i| sums[i] > 1.0) {
            let (p, q) = (fit.a * self.level(pair, i), fit.b * self.level(pair + 1, i));
            let (lit, dark) = (ends.a * self.level(0, i), ends.b * self.level(1, i));
            if !(p + q + lit + dark).is_finite() {
                continue;
            }
            let on = |level: f64, side: f64| (level - side).abs() <= SAME_SIDE * (lit - dark);
            lit_first += usize::from(on(p, lit) && on(q, dark));
            dark_first += usize::from(on(p, dark) && on(q, lit));
            all += 1;
        }
        all >= 16 && lit_first.max(dark_first) as f64 >= WHOLE * all as f64
    }

    /// The dark and the lit side of the stripes of `pairs` in every tile, at an even exposure;
    /// `None` where none of them shows a clear stripe.
    fn sides(&self, pairs: &[usize], sums: &[f64]) -> Vec<Option<(f64, f64)>> {
        let residuals = pairs.iter().flat_map(|&p| {
            let left = move |(i, s): (usize, &f64)| self.even(p, i) + self.even(p + 1, i) - s;
            sums.iter().enumerate().map(left).filter(|r| r.is_finite())
        });
        let clear = 3.0 * usual(residuals);
        let side = |(i, sum): (usize, &f64)| {
            if !sum.is_finite() {
                return None;
            }
            let sides: Vec<(f64, f64)> = pairs
                .iter()
                .map(|&p| (self.even(p, i), self.even(p + 1, i)))
                .filter(|(p, q)| p.is_finite() && q.is_finite())
                .map(|(p, q)| (p.min(q), p.max(q)))
                .collect();
            let most = sides.iter().map(|(lo, hi)| hi - lo).fold(0.0, f64::max);
            if most <= clear {
                return None;
            }
            // A tile on a stripe's edge has a bit of both sides; blurred fine stripes do too.
            // Keeping everything within the noise band `clear` of `most` drops both while
            // retaining normal noise fluctuations on clean pairs.
            let whole = sides.iter().filter(|(lo, hi)| hi - lo >= most - clear);
            let (mut low, mut high, mut n) = (0.0f64, 0.0f64, 0.0f64);
            for (lo, hi) in whole {
                (low, high, n) = (low + lo, high + hi, n + 1.0);
            }
            Some((low / n, high / n))
        };
        sums.iter().enumerate().map(side).collect()
    }

    /// Gives the pairs whose stripe is wider than the picture their gains. One photo of such a
    /// pair is dark all over and the other lit all over. Where the light falls off enough for a
    /// clear fit they have them already, and nearer than the sides give them: the drawn rooms'
    /// fits were within 1 %, the sides within 2 %. On an evenly lit wall the sum cannot tell
    /// them apart, and the parts of the picture agree as they do for stripes too fine to see. The
    /// order tells the two: the stripes of an axis get finer from pair to pair, so a pair before
    /// the first whose stripes show has the wider ones. `axes` is the photo each axis starts at.
    fn read_whole_stripes(&mut self, sums: &[f64], axes: &[usize]) {
        let pairs = self.pairs.iter().copied().zip(self.told.iter().copied());
        let told: Vec<usize> = pairs.clone().filter_map(|(p, t)| t.then_some(p)).collect();
        let mut fitted: Vec<f64> = told
            .iter()
            .flat_map(|&p| [self.gains[p], self.gains[p + 1]])
            .collect();
        let (Some(least), Some(usual), Some(most)) = (
            quantile(&mut fitted, 0.0),
            quantile(&mut fitted, 0.5),
            quantile(&mut fitted, 1.0),
        ) else {
            return;
        };
        let widest = widest_told(axes, &told);
        let sides = self.sides(&widest, sums);
        let all: Vec<(usize, bool)> = pairs.collect();
        for (axis, &from) in axes.iter().enumerate() {
            let to = axes.get(axis + 1).copied().unwrap_or(usize::MAX);
            let of_axis = all.iter().filter(|(p, _)| (from..to).contains(p));
            if !of_axis.clone().any(|(_, told)| *told) {
                continue;
            }
            for &(pair, _) in of_axis.take_while(|(_, told)| !*told) {
                let now = (1.0 / self.gains[pair], 1.0 / self.gains[pair + 1]);
                let clear = self.places(pair, sums).fit(now);
                let clear = clear.filter(|fit| fit.noise <= CLEAR);
                if clear.is_some_and(|fit| self.is_white_and_black(pair, &fit, sums)) {
                    continue;
                }
                if let Some((first, second)) = self.whole(pair, &sides, usual, most / least) {
                    (self.gains[pair], self.gains[pair + 1]) = (first, second);
                }
            }
        }
    }

    /// The gains of the pair at `pair` if one of its photos is the dark side (`sides.0`) all
    /// over and the other the lit side. `usual` is the gain of a photo with nothing in it, and
    /// `swing` how far the gains of the fitted photos lie apart. `None` when the photos are not
    /// the two sides, or when the camera's swing could have made them either way round.
    fn whole(
        &self,
        pair: usize,
        sides: &[Option<(f64, f64)>],
        usual: f64,
        swing: f64,
    ) -> Option<(f64, f64)> {
        let tiles: Vec<[f64; 4]> = sides
            .iter()
            .enumerate()
            .filter_map(|(i, side)| {
                let (low, high) = (*side)?;
                let (p, q) = (self.level(pair, i), self.level(pair + 1, i));
                (p.is_finite() && q.is_finite()).then_some([p, q, low, high])
            })
            .collect();
        if tiles.len() < 16 {
            return None;
        }
        let middle = |of: fn(&[f64; 4]) -> f64| {
            let mut each: Vec<f64> = tiles.iter().map(of).collect();
            quantile(&mut each, 0.5).filter(|m| m.is_finite() && *m > 0.0)
        };
        // Half a level is as dark as a photo gets: it is cut at zero and rounded.
        let dark_first = (middle(|t| t[0] / t[2].max(0.5))?, middle(|t| t[1] / t[3])?);
        let lit_first = (middle(|t| t[0] / t[3])?, middle(|t| t[1] / t[2].max(0.5))?);
        let apart = |(p, q): (f64, f64)| (p / q).ln().abs();
        let first_is_dark = apart(dark_first) <= apart(lit_first);
        let (taken, other) = if first_is_dark {
            (dark_first, lit_first)
        } else {
            (lit_first, dark_first)
        };
        if apart(other) <= (BEYOND * swing).ln() {
            return None;
        }
        // A dark side with nothing in it has no exposure to find: it gets the usual one.
        let nothing = middle(|t| t[2]).is_none_or(|low| low < 1.0);
        let (first, second) = match (nothing, first_is_dark) {
            (true, true) => (usual, taken.1),
            (true, false) => (taken.0, usual),
            (false, _) => taken,
        };
        let own = tiles.iter().filter(|[p, q, low, high]| {
            let (dark, lit) = if first_is_dark {
                (p / first, q / second)
            } else {
                (q / second, p / first)
            };
            let half = 0.5 * (high - low);
            (dark - low).abs() <= half && (lit - high).abs() <= half
        });
        (own.count() as f64 >= WHOLE * tiles.len() as f64).then_some((first, second))
    }

    /// Averages white, black and `sums` over cells of tiles: they have no stripes in them, so
    /// nothing is lost but noise.
    fn white_and_black(&self, sums: &[f64]) -> Places {
        let all = self.places(0, sums);
        let (wide, high) = (self.cols / CELL, self.rows / CELL);
        if wide * high < 64 {
            return all;
        }
        let mut cells = Places::default();
        for cell in 0..wide * high {
            let (x0, y0) = (cell % wide * CELL, cell / wide * CELL);
            let (mut w, mut b, mut s, mut n) = (0.0f64, 0.0f64, 0.0f64, 0usize);
            for at in 0..CELL * CELL {
                let i = (y0 + at / CELL) * self.cols + x0 + at % CELL;
                let (white, black) = (self.level(0, i), self.level(1, i));
                if sums[i] > 1.0 && white.is_finite() && black.is_finite() {
                    (w, b, s, n) = (w + white, b + black, s + sums[i], n + 1);
                }
            }
            if n * 2 >= CELL * CELL {
                let n = n as f64;
                cells.push(w / n, b / n, s / n);
            }
        }
        if cells.len() < 64 {
            all
        } else {
            cells
        }
    }

    /// Fits white and black to `sums`. Gives how far off black's gain may be against the others,
    /// as a share of it.
    fn fit_white_and_black(&mut self, sums: &[f64]) -> f64 {
        let places = self.white_and_black(sums);
        let mut black = places.second.clone();
        // A dark photo's levels are cut at zero and rounded: some three tenths of a level.
        let dark = 0.3 / quantile(&mut black, 0.5).unwrap_or(0.0).max(0.3);
        if let Some(fit) = places.fit((1.0 / self.gains[0], 1.0 / self.gains[1])) {
            (self.gains[0], self.gains[1]) = (1.0 / fit.a, 1.0 / fit.b);
            return fit.b_error + 0.5 * fit.noise + dark;
        }
        // White and black differ by the same everywhere, so the sum cannot tell them apart. The
        // wide stripes can: their dark side is black, and their lit side is white.
        self.read_wide_stripes(sums) + dark
    }

    /// White and black from the lit and the dark side of the three widest stripe pairs. Light
    /// that bounces makes the dark side brighter than black, so the result is not exact: gives
    /// how far off it may be.
    fn read_wide_stripes(&mut self, sums: &[f64]) -> f64 {
        let wide: Vec<usize> = self.pairs.iter().copied().take(3).collect();
        let (mut white, mut lit, mut black, mut dark) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
        let mut count = 0usize;
        for (i, side) in self.sides(&wide, sums).into_iter().enumerate() {
            let (w, b) = (self.level(0, i), self.level(1, i));
            let Some((low, high)) = side.filter(|_| w.is_finite() && b.is_finite()) else {
                continue;
            };
            white += w;
            black += b;
            lit += high;
            dark += low;
            count += 1;
        }
        if count < 16 || white <= 0.0 || lit <= 0.0 {
            return 1.0;
        }
        self.gains[0] = white / lit;
        if black < count as f64 || dark <= 0.0 {
            // A black photo with nothing in it has no exposure to find: it gets the usual one.
            let mut others: Vec<f64> = self.gains[2..].to_vec();
            self.gains[1] = quantile(&mut others, 0.5).unwrap_or(1.0);
            return 1.0;
        }
        self.gains[1] = black / dark;
        0.1 * (lit - dark).max(0.0) / dark
    }

    /// How badly the pairs obey the sum rule.
    fn sum_spread(&self, sums: &[f64]) -> f64 {
        let mut off: Vec<f64> = Vec::new();
        for (i, &sum) in sums.iter().enumerate().filter(|(_, s)| **s > 10.0) {
            for pair in self.pairs.iter().copied().chain([0]) {
                let one = self.even(pair, i) + self.even(pair + 1, i);
                if one.is_finite() {
                    off.push((one - sum).abs() / sum);
                }
            }
        }
        quantile(&mut off, 0.5).map_or(0.0, |m| 1.4826 * m)
    }

    /// The share of tiles that are as bright in nearly every photo as in black.
    fn unlit_share(&self) -> f64 {
        let photos: Vec<usize> = (0..self.tiles.len())
            .filter(|&at| at != 1 && self.tiles[at].is_some())
            .collect();
        let tiles = self.cols * self.rows;
        let unlit = (0..tiles).filter(|&i| {
            let black = self.even(1, i);
            // Black bars and dark corners tell nothing.
            if !black.is_finite() || self.level(1, i) < 8.0 {
                return false;
            }
            let near = (0.04 * black).max(2.0);
            let same = photos
                .iter()
                .filter(|&&at| (self.even(at, i) - black).abs() <= near)
                .count();
            same * 10 >= photos.len() * 9
        });
        unlit.count() as f64 / tiles.max(1) as f64
    }

    /// Fits every photo to the common sum. Gives how far off black's gain may be, as
    /// [`Self::fit_white_and_black`] does.
    fn run(&mut self, axes: &[usize]) -> f64 {
        let balances: Vec<Option<Balance>> = self.pairs.iter().map(|&p| self.balance(p)).collect();
        let few = self.pairs.len() < 3;
        for _ in 0..ROUNDS {
            let before = self.gains.clone();
            let sums = self.sums();
            for (k, balance) in balances.iter().enumerate() {
                let told = self.fit_pair(self.pairs[k], &sums, *balance);
                self.told[k] = told;
            }
            if few {
                self.fit_white_and_black(&sums);
            }
            let moved = self
                .gains
                .iter()
                .zip(&before)
                .map(|(g, b)| (g / b - 1.0).abs());
            if moved.fold(0.0, f64::max) < SETTLED {
                break;
            }
        }
        let sums = self.sums();
        self.read_whole_stripes(&sums, axes);
        let sums = self.sums();
        self.fit_white_and_black(&sums)
    }
}

/// Up to the two widest pairs on each axis whose stripes showed and told their gains apart.
/// Wider stripes carry less blur than fine ones and keep fewer tiles on a seam, so taking the
/// dark and lit sides from them avoids both blur bias and the order-statistic bias of taking the
/// widest contrast across all pairs.
fn widest_told(axes: &[usize], told: &[usize]) -> Vec<usize> {
    let mut widest = Vec::with_capacity(axes.len() * 2);
    for (axis, &from) in axes.iter().enumerate() {
        let to = axes.get(axis + 1).copied().unwrap_or(usize::MAX);
        widest.extend(
            told.iter()
                .copied()
                .filter(|p| (from..to).contains(p))
                .take(2),
        );
    }
    if widest.is_empty() {
        told.iter().copied().take(4).collect()
    } else {
        widest
    }
}

/// The mean of the finite `values`, zero when there are none.
fn mean(values: &[f64]) -> f64 {
    let (mut sum, mut count) = (0.0f64, 0usize);
    for v in values.iter().filter(|v| v.is_finite()) {
        (sum, count) = (sum + v, count + 1);
    }
    sum / count.max(1) as f64
}

/// Solves relative exposure gains `g_k` for every photo in `photos` (`0` = white, `1` = black,
/// followed by pattern/inverse pairs). `balanced[k]` says which patterns light half the projector,
/// for the fallback that only compares how bright a pattern and its inverse are. `axes` is the
/// photo at which the pairs of each axis start, widest stripes first: an axis left out is read
/// as if every one of its stripes showed in the picture.
#[must_use]
pub fn solve(photos: &[Option<Gray>], balanced: &[bool], axes: &[usize]) -> Exposure {
    let nothing = |gains: Vec<f64>| Exposure {
        gains,
        anchor_fraction: 0.0,
        spread: 0.0,
        fallback: false,
    };
    let size = match photos {
        [Some(white), Some(black), ..]
            if (white.width, white.height) == (black.width, black.height)
                && !white.data.is_empty() =>
        {
            (white.width, white.height)
        }
        _ => return nothing(legacy_gains(photos, balanced)),
    };
    let mut solver = Solver::new(photos, size.0, size.1);
    if solver.pairs.is_empty() {
        let white = photos[0].as_ref().zip(photos[1].as_ref());
        let mut gains = vec![1.0; photos.len()];
        gains[0] = white
            .and_then(|(w, b)| super::anchor_white_gain(w, b))
            .unwrap_or(1.0);
        return nothing(gains);
    }
    let black_error = solver.run(axes);
    let broken = solver.sum_spread(&solver.sums());
    let anchor_fraction = solver.unlit_share();
    let fallback = anchor_fraction < MIN_ANCHOR_FRACTION && broken > MAX_NO_ANCHOR_SPREAD;
    let black = solver.gains[1];
    let gains = if fallback {
        legacy_gains(photos, balanced)
    } else {
        let there = |at: usize| solver.tiles[at].is_some();
        (0..photos.len())
            .map(|at| {
                if there(at) {
                    solver.gains[at] / black
                } else {
                    1.0
                }
            })
            .map(|g| g.clamp(GAIN_MIN, GAIN_MAX))
            .collect()
    };
    Exposure {
        gains,
        anchor_fraction,
        spread: broken.max(black_error),
        fallback,
    }
}

/// Previous balanced-pair mean-ratio gains: `black` and `white` stay `1.0`; each balanced pair's
/// inverse gets `mean(pattern) / mean(inverse)` relative to the pattern's `1.0`.
fn legacy_gains(photos: &[Option<Gray>], balanced: &[bool]) -> Vec<f64> {
    let means: Vec<f64> = photos
        .iter()
        .map(|p| {
            p.as_ref().map_or(0.0, |g| {
                g.data.iter().map(|&v| f64::from(v)).sum::<f64>() / g.data.len().max(1) as f64
            })
        })
        .collect();
    let mut gains = vec![1.0; photos.len()];
    for pair in 0..photos.len() / 2 {
        let at = 2 * pair;
        if balanced.get(at).copied().unwrap_or(false) {
            let (a, b) = (means[at], means[at + 1]);
            if a > 1.0 && b > 1.0 {
                // In the old decoder `b` was multiplied by `a / b`, which equals dividing `b` by `b / a`.
                gains[at + 1] = (b / a).clamp(0.25, 4.0);
            }
        }
    }
    gains
}

#[cfg(test)]
mod swing_tests {
    #[test]
    fn severe_gain_swings_detected_by_trouble_check() {
        assert!(crate::trouble::exposure_swing(&[1.0, 1.0, 0.33, 1.35]).is_some());
        assert!(crate::trouble::exposure_swing(&[1.0, 1.0, 0.26, 0.81]).is_some());
        assert!(crate::trouble::exposure_swing(&[1.0, 1.0, 1.05, 0.97]).is_none());
    }
}
