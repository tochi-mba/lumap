//! The gains of a whole scan, from the rule that light adds up.
//!
//! A pattern `P` and its inverse `Q` light every place once between them, as white does alone,
//! and the room's own light is in both. So `P / p + Q / q = W / w + B / b = S` at every place of
//! the picture, with one `S` for all pairs: `S` is their median, and each photo's gain is fitted
//! to it in turn until nothing moves.
//!
//! Three things make that hold for a dim room and a noisy camera:
//!
//! - It works on tiles, whose noise is a fraction of a pixel's, and takes what noise is left
//!   out of the fit. A plain fit takes noise for contrast and pulls the gains of weak photos down
//!   by a third or more.
//! - Stripes finer than a tile look the same in `P` and `Q`, so the rule cannot tell their two
//!   gains apart. There both photos are equally bright instead (`Solver::balance`).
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
            pairs,
            gains,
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

    /// Fits the pair at `pair` to `sums`.
    fn fit_pair(&mut self, pair: usize, sums: &[f64], balance: Option<Balance>) {
        let places = self.places(pair, sums);
        let fit = places.fit((1.0 / self.gains[pair], 1.0 / self.gains[pair + 1]));
        let noise = fit.as_ref().map_or(1.0, |f| f.noise);
        // The noisier the fit, the less the parts have to agree to be the better answer.
        let even = balance.filter(|b| noise > CLEAR && b.parts < (2.0 * noise).max(0.04));
        let ratio = match (even, fit) {
            (Some(even), _) => even.ratio,
            (None, Some(fit)) => fit.b / fit.a,
            (None, None) => return,
        };
        if let Some(scale) = places.fit_scale(ratio) {
            self.gains[pair] = 1.0 / scale;
            self.gains[pair + 1] = 1.0 / (scale * ratio);
        }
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
        let residuals = wide.iter().flat_map(|&p| {
            let solver = &*self;
            let left = move |(i, s): (usize, &f64)| solver.even(p, i) + solver.even(p + 1, i) - s;
            sums.iter().enumerate().map(left).filter(|r| r.is_finite())
        });
        let clear = 3.0 * usual(residuals);
        let (mut white, mut lit, mut black, mut dark) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
        let mut count = 0usize;
        for (i, sum) in sums.iter().enumerate() {
            let (w, b) = (self.level(0, i), self.level(1, i));
            if !(w.is_finite() && b.is_finite() && sum.is_finite()) {
                continue;
            }
            let sides: Vec<(f64, f64)> = wide
                .iter()
                .map(|&p| (self.even(p, i), self.even(p + 1, i)))
                .filter(|(p, q)| p.is_finite() && q.is_finite())
                .map(|(p, q)| (p.min(q), p.max(q)))
                .collect();
            let most = sides.iter().map(|(lo, hi)| hi - lo).fold(0.0, f64::max);
            if most <= clear {
                continue;
            }
            // A tile on a stripe's edge has a bit of both sides.
            let whole = sides.iter().filter(|(lo, hi)| hi - lo >= 0.8 * most);
            let (mut low, mut high, mut n) = (0.0f64, 0.0f64, 0.0f64);
            for (lo, hi) in whole {
                (low, high, n) = (low + lo, high + hi, n + 1.0);
            }
            white += w;
            black += b;
            lit += high / n;
            dark += low / n;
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
    fn run(&mut self) -> f64 {
        let balances: Vec<Option<Balance>> = self.pairs.iter().map(|&p| self.balance(p)).collect();
        let few = self.pairs.len() < 3;
        for _ in 0..ROUNDS {
            let before = self.gains.clone();
            let sums = self.sums();
            for (at, balance) in self.pairs.clone().into_iter().zip(&balances) {
                self.fit_pair(at, &sums, *balance);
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
        self.fit_white_and_black(&sums)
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
/// for the fallback that only compares how bright a pattern and its inverse are.
#[must_use]
pub fn solve(photos: &[Option<Gray>], balanced: &[bool]) -> Exposure {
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
    let black_error = solver.run();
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
