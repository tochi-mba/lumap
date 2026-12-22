//! Moving where one part of a song ends and the next begins. A moved cut lands on a bar,
//! never past its neighbours, and is remembered with where listening had put it: a song that is
//! listened to again gets it back, and it can be put back where it was heard.

use super::SongBeat;
use crate::song_parts::SongPart;
use serde::{Deserialize, Serialize};

/// Two times closer than this, in seconds, are the same one: parts are kept to a millisecond.
const SAME: f64 = 2e-3;
/// A cut is told again in a fresh listening within this many seconds (or one bar, when that is
/// more) of where it was heard before.
const AGAIN: f64 = 2.0;
/// The shortest part a cut leaves on either side, in seconds, in a song without bars.
const SHORTEST: f64 = 0.5;

/// A cut between two parts that a person moved.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Default)]
pub struct MovedCut {
    /// Where listening had it, in seconds.
    pub heard: f64,
    /// Where it was put, in seconds.
    pub to: f64,
}

fn same(a: f64, b: f64) -> bool {
    (a - b).abs() <= SAME
}

impl SongBeat {
    /// The least a part keeps on either side of a cut: half a bar.
    fn least_part(&self) -> f64 {
        self.median_bar_seconds()
            .map_or(SHORTEST, |bar| (bar / 2.0).max(SHORTEST / 2.0))
    }

    /// The times a cut may be put at: the start of the part before it and the end of the part
    /// it opens. `None` for a cut there is not (the first part has none).
    fn room_for(&self, cut: usize) -> Option<(f64, f64)> {
        let before = self.parts.get(cut.checked_sub(1)?)?;
        Some((before.from, self.parts.get(cut)?.to))
    }

    /// Where the cut that opens part `cut` lands when it is let go at `at` seconds: the bar
    /// nearest to it that leaves both parts something. `None` when no bar does, or there is no
    /// such cut.
    #[must_use]
    pub fn cut_lands(&self, cut: usize, at: f64) -> Option<f64> {
        let (from, to) = self.room_for(cut)?;
        let least = self.least_part();
        if !at.is_finite() {
            return None;
        }
        self.bars
            .iter()
            .copied()
            .filter(|b| *b >= from + least && *b <= to - least)
            .min_by(|a, b| (a - at).abs().total_cmp(&(b - at).abs()))
    }

    /// Where the cut that opens part `cut` lands one bar later, or one earlier: moving it
    /// without a pointer. `None` when there is no room.
    #[must_use]
    pub fn cut_one_bar(&self, cut: usize, later: bool) -> Option<f64> {
        let now = self.parts.get(cut)?.from;
        let next = if later {
            self.bars.iter().copied().find(|b| *b > now + SAME)
        } else {
            self.bars.iter().copied().rfind(|b| *b < now - SAME)
        }?;
        let lands = self.cut_lands(cut, next)?;
        let moves = if later {
            lands > now + SAME
        } else {
            lands < now - SAME
        };
        moves.then_some(lands)
    }

    /// This song with the cut that opens part `cut` let go at `at` seconds: it snaps to a bar
    /// ([`SongBeat::cut_lands`]) and is remembered as moved. Unchanged when it cannot go there.
    #[must_use]
    pub fn with_cut(&self, cut: usize, at: f64) -> Self {
        match self.cut_lands(cut, at) {
            Some(to) => self.cut_put(cut, to),
            None => self.clone(),
        }
    }

    fn cut_put(&self, cut: usize, to: f64) -> Self {
        let mut song = self.clone();
        let now = song.parts[cut].from;
        if same(now, to) {
            return song;
        }
        let heard = self.cut_heard_at(cut).unwrap_or(now);
        song.moved_cuts.retain(|c| !same(c.to, now));
        if !same(heard, to) {
            song.moved_cuts.push(MovedCut { heard, to });
            song.moved_cuts.sort_by(|a, b| a.to.total_cmp(&b.to));
        }
        song.parts[cut - 1].to = to;
        song.parts[cut].from = to;
        song
    }

    /// Where listening had the cut that opens part `cut`, when a person has moved it since.
    #[must_use]
    pub fn cut_heard_at(&self, cut: usize) -> Option<f64> {
        if cut == 0 {
            return None;
        }
        let at = self.parts.get(cut)?.from;
        self.moved_cuts
            .iter()
            .find(|c| same(c.to, at))
            .map(|c| c.heard)
    }

    /// This song with the cut that opens part `cut` back where it was heard. Unchanged when it
    /// was not moved, or a neighbour now stands in its way.
    #[must_use]
    pub fn with_cut_back(&self, cut: usize) -> Self {
        let (Some(heard), Some((from, to))) = (self.cut_heard_at(cut), self.room_for(cut)) else {
            return self.clone();
        };
        if heard <= from + SAME || heard >= to - SAME {
            return self.clone();
        }
        self.cut_put(cut, heard)
    }

    /// This song, just listened to, with the cuts a person had moved in `old` where they put
    /// them. A cut heard about where it was before is that cut; one that is not heard any more
    /// is still made, for whoever put it there wants a change there.
    #[must_use]
    pub fn keeping_cuts_of(mut self, old: &Self) -> Self {
        if old.moved_cuts.is_empty() {
            return self;
        }
        let Some(end) = self.parts.last().map(|p| p.to) else {
            self.parts.clone_from(&old.parts);
            self.moved_cuts.clone_from(&old.moved_cuts);
            return self;
        };
        let least = self.least_part();
        let again = self.median_bar_seconds().map_or(AGAIN, |b| b.max(AGAIN));
        // Every part by where it begins, and whether a person put it there.
        let mut starts: Vec<(SongPart, bool)> = self.parts.iter().map(|p| (*p, false)).collect();
        let mut moved = Vec::new();
        for cut in &old.moved_cuts {
            if !cut.heard.is_finite() || !(cut.to >= SAME && cut.to <= end - SAME) {
                continue;
            }
            let told = (1..starts.len())
                .filter(|&i| !starts[i].1 && (starts[i].0.from - cut.heard).abs() <= again)
                .min_by(|&a, &b| {
                    let far = |i: usize| (starts[i].0.from - cut.heard).abs();
                    far(a).total_cmp(&far(b))
                });
            let heard = if let Some(i) = told {
                let heard = starts[i].0.from;
                starts[i] = (
                    SongPart {
                        from: cut.to,
                        ..starts[i].0
                    },
                    true,
                );
                // What it was moved across is gone.
                let (lo, hi) = (heard.min(cut.to), heard.max(cut.to));
                starts.retain(|(p, put)| *put || p.from <= lo || p.from >= hi);
                heard
            } else {
                let made = old.parts.iter().find(|p| same(p.from, cut.to));
                let group = starts.iter().map(|(p, _)| p.group).max().unwrap_or(0);
                starts.push((
                    SongPart {
                        from: cut.to,
                        to: end,
                        group: group.saturating_add(1),
                        kind: made.map(|p| p.kind).unwrap_or_default(),
                        sure: 1.0,
                    },
                    true,
                ));
                cut.heard
            };
            if !same(heard, cut.to) {
                moved.push(MovedCut { heard, to: cut.to });
            }
        }
        starts.sort_by(|a, b| a.0.from.total_cmp(&b.0.from));
        // A cut heard a breath away from one that was put by hand is the same change.
        let put: Vec<f64> = starts.iter().filter(|s| s.1).map(|s| s.0.from).collect();
        let mut first = true;
        starts.retain(|(p, by_hand)| {
            let opens = std::mem::take(&mut first);
            opens || *by_hand || put.iter().all(|t| (t - p.from).abs() >= least)
        });
        self.parts = starts.iter().map(|s| s.0).collect();
        for i in 0..self.parts.len() {
            self.parts[i].to = self.parts.get(i + 1).map_or(end, |next| next.from);
        }
        self.moved_cuts = moved;
        self
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
#[path = "cuts_tests.rs"]
mod tests;
