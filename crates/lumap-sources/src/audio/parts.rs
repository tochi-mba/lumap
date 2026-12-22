//! Finding the parts of a song in what was heard of its bars: where it changes, which parts
//! are the same one coming back, and what each of them is.
//!
//! Every bar becomes one point: how loud each of sixteen bands is (in decibels under the song's
//! loud bars), which notes sound, and how much is struck in it. The song is then cut where that
//! leaves the least scatter inside the parts, with a price on every cut and on a part that is
//! not four or eight bars long. That is the best set of cuts there is, found by dynamic
//! programming, where a novelty curve along the diagonal of a self-similarity matrix looks at
//! one cut at a time (compare the bar-by-bar block matching of Marmoret, Cohen and Bimbot,
//! "Barwise Music Structure Analysis with the Correlation Block-Matching Segmentation
//! Algorithm", 2023). A part may climb in a straight line, so a rise is one part and not a
//! staircase of them. Parts that sound alike get one number, by average likeness.
//!
//! The price of a cut grows with how much a song wanders from bar to bar by itself, so a talk
//! is not cut at every sentence, and distances are in decibels, not against the song's own
//! spread, so a song that never changes stays whole.
//!
//! Pure arithmetic on a few hundred bars: the same song always has the same parts.

use super::listen::quantile;
use lumap_core::song_parts::{PartKind, SongPart};

/// Bands a bar's loudness is kept in.
pub(super) const BANDS: usize = 16;
const NOTES: usize = 12;
/// Bands what is struck in a bar is counted in, the kick's first.
pub(super) const STRUCK: usize = 4;
const DIMS: usize = BANDS + NOTES + STRUCK;

/// This many decibels in every band at once is a distance of one.
const DECIBELS: f64 = 6.0;
/// How far under the song's loud bars a band is counted as silent, as power (50 dB).
const FLOOR: f64 = 1e-5;
const NOTES_WEIGHT: f64 = 0.6;
const STRUCK_WEIGHT: f64 = 0.5;
/// The least a cut costs: what eight bars either side of it gain from being half a unit
/// (three decibels everywhere) apart.
const PRICE: f64 = 1.0;
/// Parts closer than this are the same part.
const NEAR: f64 = 0.5;
/// How many times a song's own wandering a difference must be to count.
const WANDERS: f64 = 24.0;
/// A song whose bars wander more than this has no bar like another: speech, not music. It has
/// no big part.
const RESTLESS: f64 = 0.12;
/// The most bars in one part before like neighbours are joined.
const LONGEST: usize = 96;
/// The least decibels between a song's thinnest and fullest part for either to have a name.
const EVEN: f64 = 4.0;
/// The least a kick strikes (see `band_flux_curves`) for a song to be said to have one.
const KICK: f64 = 0.05;

/// What was heard in one bar (or one loudness window of a song with no clear beat): the mean
/// of its frames.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(super) struct Bar {
    /// Power in each band, low to high.
    pub(super) power: [f64; BANDS],
    /// How strong each of the twelve notes is.
    pub(super) notes: [f64; NOTES],
    /// How much begins to sound, from the kick's band up.
    pub(super) struck: [f64; STRUCK],
}

type Point = [f64; DIMS];

/// The parts of a song `duration` seconds long whose bars begin at `starts` (one of `bars`
/// each), heard until `heard_to`. `beat` is false for loudness windows. Empty for no bars.
pub(super) fn find(
    bars: &[Bar],
    starts: &[f64],
    heard_to: f64,
    duration: f64,
    beat: bool,
) -> Vec<SongPart> {
    let Some(last) = starts.last().filter(|_| starts.len() == bars.len()) else {
        return Vec::new();
    };
    let gaps: Vec<f64> = starts.windows(2).map(|w| w[1] - w[0]).collect();
    let bar = if gaps.is_empty() {
        duration
    } else {
        quantile(&gaps, 0.5)
    };
    // The last beat ringing out is no bar.
    let tail = bars.len() > 2 && heard_to - last < 0.75 * bar;
    let bars = &bars[..bars.len() - usize::from(tail)];
    let levels = levels(bars);
    let points = points(bars, &levels);
    // Four bars, and eight of a song so fast that four go by in a breath.
    let shortest = match (beat, 4.0 * bar >= 5.9) {
        (false, _) => 3,
        (true, true) => 4,
        (true, false) => 8,
    };
    let wander = wandering(&points);
    let (cuts, clear) = join(&points, cut(&points, shortest, beat, wander), wander);
    let groups = group(&points, &cuts, wander);
    let kinds = kinds(bars, &levels, &cuts, wander);
    let count = groups.len();
    groups
        .iter()
        .zip(kinds)
        .enumerate()
        .map(|(i, (&group, kind))| SongPart {
            from: if i == 0 { 0.0 } else { starts[cuts[i]] },
            to: if i + 1 == count {
                duration
            } else {
                starts[cuts[i + 1]]
            },
            group,
            kind,
            sure: clear.get(i.saturating_sub(1)).copied().unwrap_or(1.0),
        })
        .collect()
}

/// Every bar's bands in decibels over [`FLOOR`], `0` for silence.
fn levels(bars: &[Bar]) -> Vec<[f64; BANDS]> {
    let whole: Vec<f64> = bars.iter().map(|b| b.power.iter().sum()).collect();
    let floor = (quantile(&whole, 0.95) * FLOOR).max(1e-30);
    bars.iter()
        .map(|b| b.power.map(|p| 10.0 * (1.0 + p / floor).log10()))
        .collect()
}

fn points(bars: &[Bar], levels: &[[f64; BANDS]]) -> Vec<Point> {
    let size = |b: &Bar| b.notes.iter().map(|v| v * v).sum::<f64>().sqrt();
    let sizes: Vec<f64> = bars.iter().map(size).collect();
    let least = (quantile(&sizes, 0.9) * 0.1).max(1e-12);
    let most_struck = bars
        .iter()
        .flat_map(|b| b.struck)
        .fold(1e-9, |a: f64, b| a.max(b));
    let band = DECIBELS * (BANDS as f64).sqrt();
    bars.iter()
        .zip(levels)
        .zip(&sizes)
        .map(|((bar, level), size)| {
            let by = size.max(least);
            let mean = bar.notes.iter().sum::<f64>() / by / NOTES as f64;
            let values = level
                .iter()
                .map(|v| v / band)
                .chain(bar.notes.iter().map(|v| (v / by - mean) * NOTES_WEIGHT))
                .chain(bar.struck.iter().map(|v| v * STRUCK_WEIGHT / most_struck));
            let mut point = [0.0; DIMS];
            for (to, v) in point.iter_mut().zip(values) {
                *to = v;
            }
            point
        })
        .collect()
}

/// How much a song wanders by itself: the scatter between a bar and the next, or the one four
/// on where its chords come round, whichever is less, among its calmer bars (so that a cut
/// between two of them does not count).
fn wandering(points: &[Point]) -> f64 {
    if points.len() < 8 {
        return 0.0;
    }
    let between = |lag: usize| {
        let mut all: Vec<f64> = points
            .iter()
            .zip(&points[lag..])
            .map(|(a, b)| square(a, b) / 2.0)
            .collect();
        all.sort_by(f64::total_cmp);
        all.get((all.len() - 1) / 4).copied().unwrap_or(0.0)
    };
    1.4 * between(1).min(between(4))
}

fn square(a: &Point, b: &Point) -> f64 {
    a.iter().zip(b).map(|(x, y)| (x - y) * (x - y)).sum()
}

/// Running sums over the bars, so the scatter of any stretch is told without adding it up.
struct Sums {
    sum: Vec<Point>,
    ramp: Vec<Point>,
    square: Vec<f64>,
}

impl Sums {
    fn new(points: &[Point]) -> Self {
        let mut all = Self {
            sum: vec![[0.0; DIMS]],
            ramp: vec![[0.0; DIMS]],
            square: vec![0.0],
        };
        let (mut sum, mut ramp, mut total) = ([0.0; DIMS], [0.0; DIMS], 0.0);
        for (t, point) in points.iter().enumerate() {
            for ((s, r), v) in sum.iter_mut().zip(&mut ramp).zip(point) {
                *s += v;
                *r += v * t as f64;
                total += v * v;
            }
            all.sum.push(sum);
            all.ramp.push(ramp);
            all.square.push(total);
        }
        all
    }

    /// The scatter of bars `from..to` around their mean, or around a straight climb when that
    /// is better by more than half the `price` of a cut.
    fn scatter(&self, from: usize, to: usize, price: f64) -> f64 {
        let len = (to - from) as f64;
        let middle = (from + to - 1) as f64 / 2.0;
        let (mut mean, mut climb) = (0.0, 0.0);
        let sums = self.sum[to].iter().zip(&self.sum[from]);
        let ramps = self.ramp[to].iter().zip(&self.ramp[from]);
        for ((s1, s0), (r1, r0)) in sums.zip(ramps) {
            let s = s1 - s0;
            let r = r1 - r0 - middle * s;
            mean += s * s;
            climb += r * r;
        }
        let level = self.square[to] - self.square[from] - mean / len;
        if to - from < 4 {
            return level;
        }
        level.min(level - climb / (len * (len * len - 1.0) / 12.0) + 0.5 * price)
    }
}

/// What a part of `bars` bars costs over one of eight, as a share of a cut's price.
fn uneven(bars: usize) -> f64 {
    if bars.is_multiple_of(8) {
        0.0
    } else if bars.is_multiple_of(4) {
        0.15
    } else if bars.is_multiple_of(2) {
        0.35
    } else {
        0.5
    }
}

/// What a cut costs, and by how much two parts must differ, in a song that wanders this much.
fn price(wander: f64) -> f64 {
    PRICE.max(WANDERS * wander)
}

/// Where the song is best cut: the first bar of every part, then the number of bars. No part
/// is under `shortest` bars; `grid` prefers fours and eights.
fn cut(points: &[Point], shortest: usize, grid: bool, wander: f64) -> Vec<usize> {
    let n = points.len();
    if n < 2 * shortest {
        return vec![0, n];
    }
    let price = price(wander);
    let sums = Sums::new(points);
    let (mut best, mut back) = (vec![0.0], vec![0]);
    for to in 1..=n {
        let found = (to.saturating_sub(LONGEST)..(to + 1).saturating_sub(shortest))
            .filter(|&from| f64::is_finite(best[from]))
            .map(|from| {
                let odd = if grid && from > 0 && to < n {
                    uneven(to - from) * price
                } else {
                    0.0
                };
                let cost = best[from] + sums.scatter(from, to, price) + price + odd;
                (cost, from)
            })
            .min_by(|a, b| a.0.total_cmp(&b.0));
        let (cost, from) = found.unwrap_or((f64::INFINITY, 0));
        best.push(cost);
        back.push(from);
    }
    let mut cuts = vec![n];
    let mut at = n;
    while at > 0 {
        at = back[at];
        cuts.push(at);
    }
    cuts.reverse();
    cuts
}

/// The middle of a stretch of bars and how far it climbs from end to end.
struct Trend {
    mean: Point,
    climb: Point,
    bars: usize,
}

fn trend(points: &[Point], from: usize, to: usize) -> Trend {
    let stretch = &points[from..to];
    let len = stretch.len().max(1) as f64;
    let middle = (len - 1.0) / 2.0;
    let across = if stretch.len() < 4 {
        0.0
    } else {
        // Twelve over the sum of squares about the middle, times the length.
        12.0 / (len * len - 1.0)
    };
    let (mut mean, mut climb) = ([0.0; DIMS], [0.0; DIMS]);
    for (t, point) in stretch.iter().enumerate() {
        for ((m, c), v) in mean.iter_mut().zip(&mut climb).zip(point) {
            *m += v / len;
            *c += v * (t as f64 - middle) * across;
        }
    }
    Trend {
        mean,
        climb,
        bars: stretch.len(),
    }
}

fn trends(points: &[Point], cuts: &[usize]) -> Vec<Trend> {
    cuts.windows(2).map(|w| trend(points, w[0], w[1])).collect()
}

/// How far two parts are apart, `1` being just far enough to be two different ones.
fn apart(a: &Trend, b: &Trend, wander: f64) -> f64 {
    let by_chance = WANDERS * wander * (1.0 / a.bars as f64 + 1.0 / b.bars as f64);
    (square(&a.mean, &b.mean) + square(&a.climb, &b.climb) / 12.0) / by_chance.max(NEAR * NEAR)
}

/// Joins neighbours that are not clearly two parts, the closest first, and says how clear each
/// cut that is left is.
fn join(points: &[Point], mut cuts: Vec<usize>, wander: f64) -> (Vec<usize>, Vec<f64>) {
    loop {
        let steps: Vec<f64> = trends(points, &cuts)
            .windows(2)
            .map(|w| apart(&w[0], &w[1], wander))
            .collect();
        let least = steps
            .iter()
            .enumerate()
            .min_by(|a, b| a.1.total_cmp(b.1))
            .filter(|(_, step)| **step < 1.0);
        let Some((i, _)) = least else {
            let clear = steps.iter().map(|s| ((s - 1.0) / 2.0).min(1.0)).collect();
            return (cuts, clear);
        };
        cuts.remove(i + 1);
    }
}

/// The number of every part: parts that sound alike share one, by the average distance between
/// the parts of two groups, the closest two joined first.
fn group(points: &[Point], cuts: &[usize], wander: f64) -> Vec<u16> {
    let parts = trends(points, cuts);
    let far: Vec<Vec<f64>> = parts
        .iter()
        .map(|a| parts.iter().map(|b| apart(a, b, wander)).collect())
        .collect();
    let mut groups: Vec<Vec<usize>> = (0..parts.len()).map(|i| vec![i]).collect();
    loop {
        let mut closest: Option<(f64, usize, usize)> = None;
        for (later, b) in groups.iter().enumerate() {
            for (earlier, a) in groups.iter().enumerate().take(later) {
                let sum: f64 = a
                    .iter()
                    .flat_map(|&i| b.iter().map(move |&j| (i, j)))
                    .map(|(i, j)| far[i][j])
                    .sum();
                let mean = sum / (a.len() * b.len()) as f64;
                if mean < closest.map_or(1.0, |c| c.0) {
                    closest = Some((mean, earlier, later));
                }
            }
        }
        let Some((_, earlier, later)) = closest else {
            break;
        };
        let moved = groups.remove(later);
        groups[earlier].extend(moved);
    }
    // Groups stay in the order their first part is heard: one only ever joins an earlier one.
    let mut out = vec![0; parts.len()];
    for (number, members) in groups.iter().enumerate() {
        for &i in members {
            out[i] = u16::try_from(number).unwrap_or(u16::MAX);
        }
    }
    out
}

/// What is measured of a part to name it.
struct Measured {
    bars: usize,
    /// The mean level of its bands, in decibels.
    size: f64,
    /// It has the song's kick.
    kick: bool,
    /// How many decibels its upper bands climb, and by what share of the song's busiest bar
    /// what is struck in it does.
    highs: f64,
    busier: f64,
}

fn mean(values: impl ExactSizeIterator<Item = f64>) -> f64 {
    let n = values.len().max(1) as f64;
    values.sum::<f64>() / n
}

/// How far a line through `values` climbs from end to end; `0` for fewer than four.
fn climb(values: &[f64]) -> f64 {
    let n = values.len() as f64;
    if values.len() < 4 {
        return 0.0;
    }
    let sum: f64 = values
        .iter()
        .enumerate()
        .map(|(t, v)| v * (t as f64 - (n - 1.0) / 2.0))
        .sum();
    sum * 12.0 / (n * n - 1.0)
}

fn measure(bars: &[Bar], levels: &[[f64; BANDS]], cuts: &[usize]) -> Vec<Measured> {
    let mut most = [1e-9; STRUCK];
    for bar in bars {
        for (m, v) in most.iter_mut().zip(bar.struck) {
            *m = v.max(*m);
        }
    }
    let kicks: Vec<f64> = cuts
        .windows(2)
        .map(|w| mean(bars[w[0]..w[1]].iter().map(|b| b.struck[0])))
        .collect();
    let kick = kicks.iter().copied().fold(0.0, f64::max);
    cuts.windows(2)
        .zip(&kicks)
        .map(|(w, own)| {
            let (levels, bars) = (&levels[w[0]..w[1]], &bars[w[0]..w[1]]);
            let highs: Vec<f64> = levels
                .iter()
                .map(|l| mean(l[BANDS / 2..].iter().copied()))
                .collect();
            let busy: Vec<f64> = bars
                .iter()
                .map(|b| mean(b.struck[1..].iter().zip(&most[1..]).map(|(v, m)| v / m)))
                .collect();
            Measured {
                bars: bars.len(),
                size: mean(levels.iter().map(|l| mean(l.iter().copied()))),
                kick: kick >= KICK && *own >= 0.4 * kick,
                highs: climb(&highs),
                busier: climb(&busy),
            }
        })
        .collect()
}

fn kinds(bars: &[Bar], levels: &[[f64; BANDS]], cuts: &[usize], wander: f64) -> Vec<PartKind> {
    let parts = measure(bars, levels, cuts);
    let top = parts.iter().map(|p| p.size).fold(f64::MIN, f64::max);
    let range = top - parts.iter().map(|p| p.size).fold(f64::MAX, f64::min);
    if range < EVEN || wander > RESTLESS {
        return vec![PartKind::Steady; parts.len()];
    }
    let last = parts.len() - 1;
    let short = |p: &Measured| p.bars * 2 <= bars.len();
    parts
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let under = top - p.size;
            let louder_next = i < last && parts[i + 1].size >= p.size + 1.5;
            let drums_around =
                parts[..i].iter().any(|p| p.kick) && parts[i + 1..].iter().any(|p| p.kick);
            if louder_next && (p.highs >= 3.0 || p.busier >= 0.2) {
                PartKind::Rising
            } else if under <= (0.2 * range).clamp(1.5, 3.0) {
                PartKind::Big
            } else if i == 0 && louder_next && short(p) {
                PartKind::Start
            } else if i > 0 && i == last && p.size < parts[i - 1].size - 1.5 && short(p) {
                PartKind::End
            } else if under >= 3.0 && !p.kick && drums_around {
                PartKind::Break
            } else if under >= (0.5 * range).max(6.0) && (!p.kick || under >= 10.0) {
                PartKind::Quiet
            } else {
                PartKind::Steady
            }
        })
        .collect()
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
#[path = "parts_tests.rs"]
mod tests;
