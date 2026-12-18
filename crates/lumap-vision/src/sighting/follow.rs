//! Which spots of a camera's picture follow the rhythm, and how far behind the camera is.

use super::{state, Look, ACROSS, DOWN, MAX_DELAY, SPOTS};
use std::collections::VecDeque;

/// The mean over this many seconds either side of a picture is drift and is taken out.
const DRIFT: f64 = 1.0;
/// How well a spot must follow the rhythm to count.
const FOLLOWS: f64 = 0.7;
/// Changes smaller than this, in levels of 255, are rounding.
const FAINTEST: f64 = 0.2;
/// Spots of each sign that must follow it at the same delay.
const EACH: usize = 4;
/// Seconds between two delays that are tried, first and then around the best of them.
const COARSE: f64 = 0.1;
const FINE: f64 = 0.02;

/// The pictures with their slow drift taken out.
pub(super) struct Series {
    at: Vec<f64>,
    /// For each picture, the pictures its drift is the mean of: first and one past the last.
    around: Vec<(usize, usize)>,
    /// Picture by picture, spot by spot.
    values: Vec<f32>,
    /// Each spot's sum of squares.
    power: Vec<f64>,
    /// Spots left out of the sum (steady dots, rings, arrow and words).
    skip: Vec<bool>,
}

impl Series {
    pub(super) fn new(looks: &VecDeque<Look>) -> Self {
        Self::new_masked(looks, &[])
    }

    pub(super) fn new_masked(looks: &VecDeque<Look>, skip_spot: &[bool]) -> Self {
        let at: Vec<f64> = looks.iter().map(|l| l.at).collect();
        let around: Vec<(usize, usize)> = at
            .iter()
            .map(|t| {
                (
                    at.partition_point(|a| *a < t - DRIFT),
                    at.partition_point(|a| *a <= t + DRIFT),
                )
            })
            .collect();
        // Sums over the pictures up to each one, spot by spot, give every mean at once.
        let mut sums = vec![0.0f64; (looks.len() + 1) * SPOTS];
        for (i, look) in looks.iter().enumerate() {
            for (s, v) in look.spots.iter().enumerate() {
                sums[(i + 1) * SPOTS + s] = sums[i * SPOTS + s] + f64::from(*v);
            }
        }
        let mut values = Vec::with_capacity(looks.len() * SPOTS);
        let mut power = vec![0.0; SPOTS];
        for (look, (from, to)) in looks.iter().zip(&around) {
            let n = (to - from).max(1) as f64;
            for (s, v) in look.spots.iter().enumerate() {
                let mean = (sums[to * SPOTS + s] - sums[from * SPOTS + s]) / n;
                let d = f64::from(*v) - mean;
                power[s] += d * d;
                values.push(d as f32);
            }
        }
        let skip = (0..SPOTS)
            .map(|s| skip_spot.get(s).copied().unwrap_or(false))
            .collect();
        Self {
            at,
            around,
            values,
            power,
            skip,
        }
    }

    /// The rhythm as a camera `delay` seconds behind shows it, its drift taken out as well.
    fn rhythm(&self, delay: f64) -> Vec<f64> {
        let raw: Vec<f64> = self.at.iter().map(|t| state(t - delay)).collect();
        raw.iter()
            .zip(&self.around)
            .map(|(v, (from, to))| {
                v - raw[*from..*to].iter().sum::<f64>() / (to - from).max(1) as f64
            })
            .collect()
    }

    /// How every spot follows the rhythm `delay` seconds late.
    fn follow(&self, delay: f64) -> Follow {
        let rhythm = self.rhythm(delay);
        let beat: f64 = rhythm.iter().map(|m| m * m).sum::<f64>().max(1e-9);
        let mut sums = vec![0.0f64; SPOTS];
        for (row, m) in self.values.chunks_exact(SPOTS).zip(&rhythm) {
            for (sum, v) in sums.iter_mut().zip(row) {
                *sum += f64::from(*v) * m;
            }
        }
        let pictures = self.at.len().max(1) as f64;
        let mut follow = Follow {
            delay,
            how: vec![0.0; SPOTS],
            light: vec![0.0; SPOTS],
            rest: vec![0.0; SPOTS],
            skip: self.skip.clone(),
        };
        for (s, (sum, power)) in sums.iter().zip(&self.power).enumerate() {
            if self.skip[s] {
                continue;
            }
            let light = sum / beat;
            follow.light[s] = light;
            follow.rest[s] = ((power - light * light * beat).max(0.0) / pictures).sqrt();
            let how = sum / (power * beat).sqrt().max(1e-9);
            if how.abs() >= FOLLOWS && light.abs() >= FAINTEST {
                follow.how[s] = how;
            }
        }
        follow
    }

    /// The delay at which the most of the picture follows the rhythm.
    pub(super) fn best(&self) -> Follow {
        self.best_up_to(MAX_DELAY)
    }

    /// The best delay up to `max_delay`.
    pub(super) fn best_up_to(&self, max_delay: f64) -> Follow {
        let better = |best: Follow, other: Follow| {
            if other.weight() > best.weight() {
                other
            } else {
                best
            }
        };
        let cap = max_delay.clamp(0.0, MAX_DELAY);
        let tries = (cap / COARSE).round() as i32;
        let best = (1..=tries)
            .map(|i| self.follow((f64::from(i) * COARSE).min(cap)))
            .fold(self.follow(0.0), better);
        let around = best.delay;
        (-4..=4)
            .filter(|i| *i != 0)
            .map(|i| self.follow((around + f64::from(i) * FINE).clamp(0.0, cap)))
            .fold(best, better)
    }

    /// Searches a narrow window around an already-measured delay.
    pub(super) fn best_around(&self, delay: f64, radius: f64) -> Follow {
        let steps = (radius / FINE).round().max(1.0) as i32;
        let base = delay.clamp(0.0, MAX_DELAY);
        let mut best = self.follow(base);
        for i in -steps..=steps {
            if i == 0 {
                continue;
            }
            let cand = self.follow((base + f64::from(i) * FINE).clamp(0.0, MAX_DELAY));
            if cand.weight() > best.weight() {
                best = cand;
            }
        }
        best
    }
}

/// How the spots of a camera's picture follow the rhythm at one delay.
pub(super) struct Follow {
    /// Seconds.
    pub(super) delay: f64,
    /// From `-1` to `1`: how well each spot follows it, `0` for one that does not.
    pub(super) how: Vec<f64>,
    /// How much light each spot gains or loses with it, in levels.
    pub(super) light: Vec<f64>,
    /// What changes in each spot beside it, in levels.
    rest: Vec<f64>,
    /// Masked overlay spots excluded from sums and medians.
    pub(super) skip: Vec<bool>,
}

impl Follow {
    fn weight(&self) -> f64 {
        self.how.iter().map(|h| h.abs()).sum()
    }

    /// Some spots grow lighter while others grow darker: light the room throws back goes one
    /// way.
    pub(super) fn both_ways(&self) -> bool {
        self.how.iter().filter(|h| **h > 0.0).count() >= EACH
            && self.how.iter().filter(|h| **h < 0.0).count() >= EACH
    }

    /// The weakest light that would have been found, over the typical spot.
    pub(super) fn floor(&self) -> f64 {
        let unmasked: Vec<f64> = self
            .rest
            .iter()
            .zip(&self.skip)
            .filter(|(_, skip)| !**skip)
            .map(|(v, _)| *v)
            .collect();
        median(unmasked)
    }

    /// How much the spots that follow change, typically, in levels.
    pub(super) fn strength(&self) -> f64 {
        let follows = self.how.iter().zip(&self.light).filter(|(h, _)| **h != 0.0);
        median(follows.map(|(_, l)| l.abs()).collect())
    }

    /// Patches of neighbouring spots that go the same way, three spots or more each. Light
    /// thrown back by a room makes two or three wide ones.
    pub(super) fn patches(&self) -> usize {
        let mut left = self.how.clone();
        let mut count = 0;
        for start in 0..SPOTS {
            if left[start] == 0.0 {
                continue;
            }
            let way = left[start].signum();
            let (mut size, mut open) = (0, vec![start]);
            left[start] = 0.0;
            while let Some(at) = open.pop() {
                size += 1;
                let (x, y) = (at % ACROSS, at / ACROSS);
                let beside = [
                    (x > 0).then(|| at - 1),
                    (x + 1 < ACROSS).then(|| at + 1),
                    (y > 0).then(|| at - ACROSS),
                    (y + 1 < DOWN).then(|| at + ACROSS),
                ];
                for next in beside.into_iter().flatten() {
                    if left[next] * way > 0.0 {
                        left[next] = 0.0;
                        open.push(next);
                    }
                }
            }
            count += usize::from(size >= 3);
        }
        count
    }
}

/// The middle one of `values`, `0` of none.
fn median(mut values: Vec<f64>) -> f64 {
    values.sort_by(f64::total_cmp);
    values.get(values.len() / 2).copied().unwrap_or(0.0)
}
