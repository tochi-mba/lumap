//! "This is one": a person presses on the first beat of a bar, or taps along from there, and
//! the bars begin where they pressed. The beats that were heard are better than any tapping,
//! so taps choose which of them is the one and leave the beats themselves alone, unless
//! they plainly count another tempo.

use super::SongBeat;

/// Taps this close to a beat apart (or to a bar apart), as a share of it, count that.
const CLOSE: f64 = 0.12;
/// Taps it takes to believe another tempo than the one that was heard.
const ENOUGH: usize = 4;

impl SongBeat {
    /// This song with its bars where `taps` (seconds into the song, in order) say they begin.
    /// One tap is the first beat of a bar. More are counted from the first one, a beat each, or
    /// a bar each when they are that far apart; what most of them say is taken, so one tap that
    /// is off does no harm. The kept beats stay. Only four taps or more that count half or twice
    /// the tempo heard, or a tempo that has nothing to do with it, change that too.
    #[must_use]
    pub fn fit_taps(&self, taps: &[f64]) -> Self {
        let usable = taps.iter().all(|t| t.is_finite()) && taps.windows(2).all(|w| w[1] > w[0]);
        let (Some(&first), Some(&last)) = (taps.first(), taps.last()) else {
            return self.clone();
        };
        if !usable {
            return self.clone();
        }
        if taps.len() == 1 {
            return self.one_at(first);
        }
        // A tap that was missed makes one gap long, not the count.
        let mut gaps: Vec<f64> = taps.windows(2).map(|w| w[1] - w[0]).collect();
        gaps.sort_by(f64::total_cmp);
        let step = gaps[gaps.len() / 2];
        let tapped = 60.0 * (taps.len() - 1) as f64 / (last - first);
        if !self.has_clear_beat() {
            return if taps.len() >= ENOUGH {
                self.at_bpm_anchored(tapped, Some(first))
            } else {
                self.clone()
            };
        }
        let ratio = step / self.beat_seconds_at(first);
        let per_bar = f64::from(self.beats_per_bar());
        let counts = |beats: f64| (ratio / beats - 1.0).abs() <= CLOSE;
        if counts(1.0) || counts(per_bar) {
            return self.voted(taps);
        }
        if taps.len() < ENOUGH {
            // Two presses with nothing in common: the last one is what was meant.
            return self.one_at(last);
        }
        if counts(2.0) || counts(0.5) {
            let other = self.scaled(if ratio > 1.0 { 0.5 } else { 2.0 });
            if other != *self {
                return other.voted(taps);
            }
        }
        self.at_bpm_anchored(tapped, Some(first))
    }

    /// The bars on the heard beat nearest `at`; with no beats kept, on `at` itself.
    fn one_at(&self, at: f64) -> Self {
        if self.has_clear_beat() && !self.beats.is_empty() {
            self.one_on(self.beat_index(at))
        } else {
            self.bar_starts_at(at)
        }
    }

    /// The bars on beat `index`, which may lie before the first beat heard.
    fn one_on(&self, index: i64) -> Self {
        let per_bar = i64::from(self.beats_per_bar());
        self.regrouped(index.rem_euclid(per_bar) as usize, self.per_bar)
    }

    /// Which beat most of `taps` make the one: each says where the bar begins by how many beats
    /// after the first it was made.
    fn voted(&self, taps: &[f64]) -> Self {
        let first = taps[0];
        if self.beats.is_empty() {
            return self.bar_starts_at(first);
        }
        let beat = self.beat_seconds_at(first);
        let per_bar = i64::from(self.beats_per_bar());
        let says = |tap: f64| {
            let counted = ((tap - first) / beat).round() as i64;
            (self.beat_index(tap) - counted).rem_euclid(per_bar)
        };
        let mut votes = [0_usize; 4];
        for &tap in taps {
            if let Some(n) = votes.get_mut(says(tap) as usize) {
                *n += 1;
            }
        }
        // As many for two of them: the first tap was the one that was meant.
        let mut one = says(first);
        for (i, n) in votes.iter().enumerate() {
            if votes.get(one as usize).is_some_and(|best| n > best) {
                one = i as i64;
            }
        }
        self.one_on(one)
    }

    /// How long a beat is around `at`, in seconds: the middle one of the beats heard there.
    fn beat_seconds_at(&self, at: f64) -> f64 {
        let whole = 60.0 / self.bpm;
        let Some(i) = self.beat_near(at) else {
            return whole;
        };
        let near = self
            .beats
            .get(i.saturating_sub(4)..(i + 5).min(self.beats.len()))
            .unwrap_or(&[]);
        let mut gaps: Vec<f64> = near.windows(2).map(|w| w[1] - w[0]).collect();
        gaps.sort_by(f64::total_cmp);
        gaps.get(gaps.len() / 2)
            .copied()
            .filter(|g| g.is_finite() && *g > 0.01)
            .unwrap_or(whole)
    }

    /// The beat nearest `at`, counted on evenly before the first and after the last one heard.
    /// `beats` is not empty.
    fn beat_index(&self, at: f64) -> i64 {
        let beat = self.beat_seconds_at(at);
        let count = |from: f64| ((at - from) / beat).round() as i64;
        let last = self.beats.len() - 1;
        if at < self.beats[0] {
            count(self.beats[0])
        } else if at > self.beats[last] {
            last as i64 + count(self.beats[last])
        } else {
            self.beat_near(at).unwrap_or(0) as i64
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
#[path = "taps_tests.rs"]
mod tests;
