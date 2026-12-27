//! Half-pixel offset voting across a side's gradient peaks to collect competing parallel lines.
//!
//! Each peak votes for candidate lines given by their offsets `(a, b)` at the side's two ends
//! (`t = 0` and `t = 1`). Up to three competing candidates are kept per side when they hold at
//! least 40% of the stations and stay at least 1.5 px apart (reusing [`crate::side_snap::lines::Line`]).

use super::peaks::{Peak, SampledSide, NORMAL_STEP};
use crate::side_snap::lines::Line;

/// Minimum share of sampling stations that must vote for a candidate line (40%).
pub(crate) const MIN_SUPPORT: f64 = 0.40;
/// Minimum separation between distinct competing candidates, in camera pixels.
pub(crate) const MIN_APART_PX: f64 = 1.5;
/// Maximum competing candidate lines returned for one side.
pub(crate) const MAX_CANDIDATES: usize = 3;
/// Maximum lean of a candidate line relative to the input side (`tan` of angle, ~14 degrees).
const MAX_LEAN: f64 = 0.25;
/// Cap on the number of stations polled during the coarse 2D offset vote.
const MAX_ASKED: usize = 48;
/// Tolerance in pixels for assigning a peak to a voted line seed.
const SEED_MATCH_PX: f64 = 1.25;

/// One competing line hypothesis produced by half-pixel offset voting.
#[derive(Debug, Clone, PartialEq)]
pub struct VotedCandidate {
    /// Offset at the side's first end (`t = 0`) in undistorted camera pixels.
    pub a: f64,
    /// Offset at the side's second end (`t = 1`) in undistorted camera pixels.
    pub b: f64,
    /// Share of sampling stations agreeing with this line (`0..=1`).
    pub support: f64,
    /// Median gradient strength across the agreeing peaks (Sobel units).
    pub strength: f64,
    /// `true` when brightness rises going outward along `side.out`.
    pub lighter: bool,
    /// Median peak FWHM width across the agreeing peaks, in pixels.
    pub width: f64,
    /// Indices into [`SampledSide::peaks`] assigned to this candidate.
    pub peak_indices: Vec<usize>,
}

impl VotedCandidate {
    /// Converts this hypothesis to the shared [`Line`] summary used by `side_snap`.
    pub(crate) fn to_snap_line(&self) -> Line {
        Line {
            a: self.a,
            b: self.b,
            shown: self.support,
            strength: self.strength,
        }
    }
}

/// Builds the station-by-offset agreement map for one polarity subset.
fn build_agreement(
    peaks: &[Peak],
    indices: &[usize],
    places: usize,
    half: i64,
    width: usize,
) -> Vec<f32> {
    let mut grid = vec![0.0f32; places * width];
    for &idx in indices {
        let p = peaks[idx];
        let mid = p.offset / NORMAL_STEP;
        let lo = (mid - 2.5).ceil() as i64;
        let hi = (mid + 2.5).floor() as i64;
        for j in lo..=hi {
            let Some(col) = usize::try_from(j + half).ok().filter(|c| *c < width) else {
                continue;
            };
            let dist = (j as f64 * NORMAL_STEP - p.offset).abs();
            let weight = (SEED_MATCH_PX - dist).clamp(0.0, 1.0) as f32;
            let slot = &mut grid[p.sample_index * width + col];
            *slot = (*slot).max(weight);
        }
    }
    grid
}

/// Collects the best peaks assigned to the line connecting offset `a` (`t=0`) to `b` (`t=1`),
/// picking at most one closest peak per station.
fn assign_peaks(peaks: &[Peak], indices: &[usize], a: f64, b: f64) -> Vec<usize> {
    let mut best_by_station: Vec<Option<(f64, usize)>> = Vec::new();
    let max_station = indices
        .iter()
        .map(|&i| peaks[i].sample_index)
        .max()
        .unwrap_or(0);
    best_by_station.resize(max_station + 1, None);
    for &idx in indices {
        let p = peaks[idx];
        let pred = a + (b - a) * p.along;
        let err = (p.offset - pred).abs();
        if err > SEED_MATCH_PX {
            continue;
        }
        let slot = &mut best_by_station[p.sample_index];
        if slot.is_none_or(|(prev_err, _)| err < prev_err) {
            *slot = Some((err, idx));
        }
    }
    best_by_station
        .into_iter()
        .filter_map(|e| e.map(|(_, i)| i))
        .collect()
}

/// Refines a `(a, b)` vote seed once by weighted linear regression on its assigned peaks.
fn refine_seed(peaks: &[Peak], assigned: &[usize]) -> Option<(f64, f64)> {
    if assigned.len() < 4 {
        return None;
    }
    let (mut aa, mut ab, mut bb, mut ao, mut bo) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for &idx in assigned {
        let p = peaks[idx];
        let w = p.strength.min(80.0);
        let u = 1.0 - p.along;
        let v = p.along;
        aa += w * u * u;
        ab += w * u * v;
        bb += w * v * v;
        ao += w * u * p.offset;
        bo += w * v * p.offset;
    }
    let det = aa * bb - ab * ab;
    if det.abs() < 1e-9 {
        return None;
    }
    Some(((ao * bb - bo * ab) / det, (aa * bo - ab * ao) / det))
}

/// Computes the median of a non-empty slice of finite values.
fn median_of(mut vals: Vec<f64>) -> f64 {
    if vals.is_empty() {
        return 0.0;
    }
    vals.sort_by(f64::total_cmp);
    vals[vals.len() / 2]
}

/// Votes for candidate lines of a single polarity.
#[allow(
    clippy::too_many_lines,
    reason = "This pass shares intermediate image data."
)]
fn vote_polarity(sampled: &SampledSide, lighter: bool, reach: f64) -> Vec<VotedCandidate> {
    let indices: Vec<usize> = sampled
        .peaks
        .iter()
        .enumerate()
        .filter(|(_, p)| p.lighter == lighter)
        .map(|(i, _)| i)
        .collect();
    if (indices.len() as f64) < MIN_SUPPORT * sampled.places as f64 {
        return Vec::new();
    }
    let m = (reach / NORMAL_STEP).round() as i64;
    let half = m + 2;
    let width = (2 * half + 1) as usize;
    let grid = build_agreement(&sampled.peaks, &indices, sampled.places, half, width);
    let every = (sampled.places / MAX_ASKED).max(1);
    let asked: Vec<(usize, f64)> = sampled
        .along
        .iter()
        .copied()
        .enumerate()
        .step_by(every)
        .collect();
    let stride = if reach > 20.0 { 2i64 } else { 1i64 };
    let steepest = MAX_LEAN * sampled.len + 2.0;
    let mut seeds: Vec<(f32, f64, f64)> = Vec::new();
    let mut a = -m;
    while a <= m {
        let mut b = -m;
        while b <= m {
            if ((a - b).abs() as f64) * NORMAL_STEP <= steepest {
                let (af, bf) = (a as f64, b as f64);
                let sum: f32 = asked
                    .iter()
                    .map(|&(k, t)| {
                        let col = ((af + (bf - af) * t).round() as i64 + half)
                            .clamp(0, width as i64 - 1) as usize;
                        grid[k * width + col]
                    })
                    .sum();
                let share = sum / asked.len() as f32;
                if f64::from(share) >= MIN_SUPPORT * 0.85 {
                    seeds.push((share, af * NORMAL_STEP, bf * NORMAL_STEP));
                }
            }
            b += stride;
        }
        a += stride;
    }
    seeds.sort_by(|x, y| y.0.total_cmp(&x.0));
    let mut out: Vec<VotedCandidate> = Vec::new();
    for (_, sa, sb) in seeds {
        if out.len() > MAX_CANDIDATES {
            break;
        }
        let seed_line = Line {
            a: sa,
            b: sb,
            shown: 0.0,
            strength: 0.0,
        };
        if out
            .iter()
            .any(|c| !c.to_snap_line().apart(&seed_line, MIN_APART_PX))
        {
            continue;
        }
        let first_peaks = assign_peaks(&sampled.peaks, &indices, sa, sb);
        let Some((ra, rb)) = refine_seed(&sampled.peaks, &first_peaks) else {
            continue;
        };
        let peak_indices = assign_peaks(&sampled.peaks, &indices, ra, rb);
        let support = peak_indices.len() as f64 / sampled.places.max(1) as f64;
        if support < MIN_SUPPORT {
            continue;
        }
        let cand = VotedCandidate {
            a: ra,
            b: rb,
            support,
            strength: median_of(
                peak_indices
                    .iter()
                    .map(|&i| sampled.peaks[i].strength)
                    .collect(),
            ),
            lighter,
            width: median_of(
                peak_indices
                    .iter()
                    .map(|&i| sampled.peaks[i].width)
                    .collect(),
            ),
            peak_indices,
        };
        if out
            .iter()
            .all(|c| c.to_snap_line().apart(&cand.to_snap_line(), MIN_APART_PX))
        {
            out.push(cand);
        }
    }
    out
}

/// Votes across all peaks of `sampled` to collect up to three competing parallel candidate lines
/// that hold at least 40% support and stay at least 1.5 px apart.
pub fn vote_candidates(sampled: &SampledSide, reach: f64) -> Vec<VotedCandidate> {
    if sampled.places == 0 || sampled.peaks.is_empty() || !reach.is_finite() {
        return Vec::new();
    }
    let reach = reach.clamp(2.0, 40.0);
    let mut all = vote_polarity(sampled, false, reach);
    all.extend(vote_polarity(sampled, true, reach));
    all.sort_by(|x, y| {
        let sx = x.support * x.strength.min(180.0);
        let sy = y.support * y.strength.min(180.0);
        sy.total_cmp(&sx)
    });
    let mut kept: Vec<VotedCandidate> = Vec::new();
    for cand in all {
        if kept.len() >= MAX_CANDIDATES {
            break;
        }
        if kept
            .iter()
            .all(|k| k.to_snap_line().apart(&cand.to_snap_line(), MIN_APART_PX))
        {
            kept.push(cand);
        }
    }
    kept
}
