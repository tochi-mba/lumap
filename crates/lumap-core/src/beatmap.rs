//! What was heard in a show's songs, kept in the project: each song's tempo, where its beats
//! and bars fall, how many beats make its bar, how loud each bar is and how sure listening
//! was, and the parts of the song, in the song's own seconds. Making the show again reads it instead of listening to
//! every song once more, and the operator can put a tempo right by halving it, doubling it or
//! tapping it in; with the heard beats kept, those edits follow a song that drifts.
//!
//! These are measurements of a song, not controls: none has a parameter address.
//!
//! It also remembers the music and the tempo a made show was built from (a fingerprint), so the
//! editor can say when the made show no longer matches them and wants making again.

use crate::autoshow::{self, Score, Song};
use crate::song_parts::{placed, SongPart};
use crate::soundtrack::Soundtrack;
use crate::warp::WarpKind;
use serde::{Deserialize, Serialize};

mod cuts;
mod taps;

pub use cuts::MovedCut;

/// The slowest tempo kept, in beats per minute.
pub const MIN_BPM: f64 = 30.0;
/// The fastest tempo kept, in beats per minute.
pub const MAX_BPM: f64 = 300.0;
/// Taps further apart than this, in seconds, start a new count.
const TAP_GAP: f64 = 2.0;
/// The most recent taps a tapped tempo is taken from.
const TAPS: usize = 8;

/// What was heard in one song, in seconds from the beginning of its file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct SongBeat {
    /// The song's file, as the soundtrack stores it: the key a beat is found by.
    pub path: String,
    /// Its tempo in beats per minute (`0` when no clear beat was heard).
    pub bpm: f64,
    /// When each bar begins, in seconds, in order (or loudness windows when `bpm == 0`).
    #[serde(default)]
    pub bars: Vec<f64>,
    /// How loud and busy each bar is, `0..=1`; one per bar.
    #[serde(default)]
    pub energy: Vec<f64>,
    /// When every beat falls, in seconds, in order, as it was heard: the beat follows a song
    /// that speeds up or slows down. Empty in a file saved before lumap kept its beats, and
    /// for a song with no clear beat: then beats are laid evenly between the bars.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub beats: Vec<f64>,
    /// How many beats make a bar, as heard or set (`3` or `4`); `0` when not kept, and then
    /// it is told from the spacing of the bars ([`SongBeat::beats_per_bar`]).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub per_bar: u8,
    /// How sure listening was of the beat and the "one", `0..=1`: how far its best answer beat
    /// the next best. `None` when it was not measured (a file saved before lumap kept it) or
    /// the beat was put right by hand since.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sure: Option<f64>,
    /// How loud its loud bars are, in decibels under full scale, to tell a gentle song from the
    /// loud ones of the evening. `None` in a file saved before lumap kept it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loudness: Option<f64>,
    /// The parts of the song (start, rise, big part, break) and which of them come back, in
    /// seconds: a tempo put right by hand leaves them where they are. Empty in a file saved
    /// before lumap kept them; the show maker then goes by how loud the bars are.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<SongPart>,
    /// The cuts between parts that a person moved, in order, with where they were heard:
    /// listening again puts them back ([`SongBeat::keeping_cuts_of`]). `parts` has them moved
    /// already.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub moved_cuts: Vec<MovedCut>,
}

#[allow(clippy::trivially_copy_pass_by_ref)] // serde's skip_serializing_if passes a reference
fn is_zero(v: &u8) -> bool {
    *v == 0
}

/// A beat laid by a tapped tempo moves to a heard beat this close to it, as a share of a beat,
/// so the beat follows the song where it drifts and a tap a little off never piles up.
const SNAP: f64 = 0.1;
/// The most beats a tapped tempo lays (over eight hours at 200 a minute): a damaged file never
/// keeps it laying for ever.
const MAX_LAID: usize = 100_000;

impl SongBeat {
    /// True when the song has a usable, positive finite tempo.
    #[must_use]
    pub fn has_clear_beat(&self) -> bool {
        self.bpm.is_finite() && self.bpm > 0.0
    }

    /// Median bar duration in seconds from consecutive bar positions, if at least two bars exist.
    #[must_use]
    pub fn median_bar_seconds(&self) -> Option<f64> {
        let mut gaps: Vec<f64> = self
            .bars
            .windows(2)
            .map(|w| w[1] - w[0])
            .filter(|g| g.is_finite() && *g > 0.05)
            .collect();
        if gaps.is_empty() {
            return None;
        }
        gaps.sort_by(f64::total_cmp);
        Some(gaps[gaps.len() / 2])
    }

    /// Beats per bar (`3` for 3/4, `4` for 4/4): the kept [`SongBeat::per_bar`] when there is
    /// one, else told from bar spacing and tempo. `4` for a song with no clear beat.
    #[must_use]
    pub fn beats_per_bar(&self) -> u8 {
        if !self.has_clear_beat() {
            return 4;
        }
        if matches!(self.per_bar, 3 | 4) {
            return self.per_bar;
        }
        let Some(bar_secs) = self.median_bar_seconds() else {
            return 4;
        };
        let beats = bar_secs * self.bpm / 60.0;
        if (beats - 3.0).abs() < 0.38 {
            3
        } else {
            4
        }
    }

    /// How loud the song is at `seconds` into its file: the energy of the bar it falls in
    /// (`0` before the first bar and for a song with none).
    #[must_use]
    pub fn energy_at(&self, seconds: f64) -> f64 {
        let i = self.bars.partition_point(|b| *b <= seconds);
        i.checked_sub(1)
            .and_then(|i| self.energy.get(i))
            .copied()
            .unwrap_or(0.0)
    }

    /// The kept beat nearest `t`, by its place in [`SongBeat::beats`] (the earlier of two as
    /// near); `None` with no beats kept or for a time that is not a number.
    #[must_use]
    pub fn beat_near(&self, t: f64) -> Option<usize> {
        if self.beats.is_empty() || !t.is_finite() {
            return None;
        }
        let i = self.beats.partition_point(|b| *b < t);
        [i.checked_sub(1), (i < self.beats.len()).then_some(i)]
            .into_iter()
            .flatten()
            .min_by(|a, b| {
                (self.beats[*a] - t)
                    .abs()
                    .total_cmp(&(self.beats[*b] - t).abs())
            })
    }

    /// The same song at `factor` times its tempo (`2` or `0.5`, the "x2" and "x0.5" buttons):
    /// twice as fast puts a bar half way between every two, as loud as the one it splits;
    /// half as fast pairs consecutive bars (starting on the stronger parity of energy), as loud
    /// as the louder of the two it joins. With beats kept, twice as fast puts a beat half way
    /// between every two heard ones and half as fast keeps every other one, the one of the
    /// first bar among them, so the bars stay on heard beats. A tempo outside
    /// [`MIN_BPM`]..=[`MAX_BPM`], a song with no clear beat, or a factor that is neither,
    /// changes nothing.
    #[must_use]
    pub fn scaled(&self, factor: f64) -> Self {
        if !self.has_clear_beat() {
            return self.clone();
        }
        let bpm = self.bpm * factor;
        if !(MIN_BPM..=MAX_BPM).contains(&bpm) {
            return self.clone();
        }
        let doubling = (factor - 2.0).abs() < 1e-9;
        if !doubling && (factor - 0.5).abs() >= 1e-9 {
            return self.clone();
        }
        if !self.beats.is_empty() {
            return self.scaled_beats(doubling, bpm);
        }
        let (mut bars, mut energy) = (Vec::new(), Vec::new());
        if doubling {
            let fallback = self
                .median_bar_seconds()
                .unwrap_or_else(|| f64::from(self.beats_per_bar()) * 60.0 / self.bpm);
            for (i, (at, e)) in self.bars.iter().zip(&self.energy).enumerate() {
                let next = self.bars.get(i + 1).copied().unwrap_or(at + fallback);
                bars.extend([*at, (at + next) / 2.0]);
                energy.extend([*e, *e]);
            }
        } else {
            let start = stronger_parity(&self.energy);
            for (pair_bars, pair_energy) in self
                .bars
                .get(start..)
                .unwrap_or(&[])
                .chunks(2)
                .zip(self.energy.get(start..).unwrap_or(&[]).chunks(2))
            {
                bars.push(pair_bars[0]);
                energy.push(pair_energy.iter().copied().fold(0.0, f64::max));
            }
        }
        self.remade(bpm, bars, energy, Vec::new(), self.per_bar)
    }

    /// [`SongBeat::scaled`] for a song whose beats are kept (`beats` is not empty).
    fn scaled_beats(&self, doubling: bool, bpm: f64) -> Self {
        let per_bar = usize::from(self.beats_per_bar());
        let first = self.bars.first().copied().unwrap_or(self.beats[0]);
        if doubling {
            let mut beats = Vec::with_capacity(self.beats.len() * 2);
            for w in self.beats.windows(2) {
                beats.extend([w[0], f64::midpoint(w[0], w[1])]);
            }
            beats.extend(self.beats.last());
            let one = 2 * self.beat_near(first).unwrap_or(0);
            let bars = bars_on(&beats, one, per_bar);
            let energy = bars.iter().map(|t| self.energy_at(*t)).collect();
            return self.remade(bpm, bars, energy, beats, self.per_bar);
        }
        let at = self
            .bars
            .get(stronger_parity(&self.energy))
            .copied()
            .unwrap_or(first);
        let one = self.beat_near(at).unwrap_or(0);
        let beats: Vec<f64> = self
            .beats
            .iter()
            .skip(one % 2)
            .step_by(2)
            .copied()
            .collect();
        let bars = bars_on(&beats, one / 2, per_bar);
        let energy = bars
            .iter()
            .enumerate()
            .map(|(i, &from)| {
                let to = bars.get(i + 1).copied().unwrap_or(f64::INFINITY);
                self.loudest_between(from, to)
            })
            .collect();
        self.remade(bpm, bars, energy, beats, self.per_bar)
    }

    /// The loudest of the bars that begin from `from` until `to`; the loudness at `from` when
    /// none does.
    fn loudest_between(&self, from: f64, to: f64) -> f64 {
        let lo = self.bars.partition_point(|b| *b < from - 1e-6);
        let hi = self.bars.partition_point(|b| *b < to - 1e-6);
        self.energy
            .get(lo..hi.min(self.energy.len()))
            .filter(|e| !e.is_empty())
            .map_or_else(
                || self.energy_at(from),
                |e| e.iter().copied().fold(0.0, f64::max),
            )
    }

    /// The same song at a tempo the operator gave (tapped in): its bars laid out evenly at
    /// that tempo from its first bar to its last, each as loud as the song was there. With
    /// beats kept, each beat laid lands on a heard beat close to where it falls, so the bars
    /// follow a song that drifts and a tap a little off does not pile up. A tempo that is not
    /// a number, or outside [`MIN_BPM`]..=[`MAX_BPM`], changes nothing.
    #[must_use]
    pub fn at_bpm(&self, bpm: f64) -> Self {
        self.at_bpm_anchored(bpm, None)
    }

    /// Like [`SongBeat::at_bpm`], aligning a bar start to `anchor` seconds when provided.
    #[must_use]
    pub fn at_bpm_anchored(&self, bpm: f64, anchor: Option<f64>) -> Self {
        if !bpm.is_finite() || !(MIN_BPM..=MAX_BPM).contains(&bpm) {
            return self.clone();
        }
        let first = self.bars.first().copied().unwrap_or(0.0);
        let last = self.bars.last().copied().unwrap_or(first);
        let anchor = anchor.filter(|a| a.is_finite() && *a >= first && *a <= last);
        if !self.beats.is_empty() && first.is_finite() && last.is_finite() {
            return self.laid_at(bpm, anchor.unwrap_or(first), first, last);
        }
        let bar = f64::from(self.beats_per_bar()) * 60.0 / bpm;
        let phase_start = match anchor {
            Some(a) => {
                let steps_back = ((a - first) / bar).floor().max(0.0);
                (a - steps_back * bar).max(0.0)
            }
            None => first,
        };
        let count = bar_count(last - phase_start, bar);
        let bars: Vec<f64> = (0..count).map(|i| phase_start + i as f64 * bar).collect();
        let energy = bars.iter().map(|t| self.energy_at(*t)).collect();
        self.remade(bpm, bars, energy, Vec::new(), self.per_bar)
    }

    /// Beats laid at `bpm` both ways from a bar that starts at `anchor`, between the first bar
    /// or beat and the last: each lands on the heard beat within [`SNAP`] of a beat of where
    /// it falls, else where it falls.
    fn laid_at(&self, bpm: f64, anchor: f64, first: f64, last: f64) -> Self {
        let period = 60.0 / bpm;
        let lo = first.min(self.beats[0]);
        let hi = last.max(self.beats[self.beats.len() - 1]);
        let snap = |guess: f64| {
            self.beat_near(guess)
                .map(|i| self.beats[i])
                .filter(|b| (b - guess).abs() <= SNAP * period)
                .unwrap_or(guess)
        };
        let mut beats = Vec::new();
        let mut t = anchor;
        while beats.len() < MAX_LAID {
            let g = snap(t - period);
            if g < lo - 1e-9 {
                break;
            }
            beats.push(g);
            t = g;
        }
        beats.reverse();
        let one = beats.len();
        beats.push(anchor);
        t = anchor;
        while beats.len() < MAX_LAID {
            let g = snap(t + period);
            if g > hi + 1e-9 {
                break;
            }
            beats.push(g);
            t = g;
        }
        let bars = bars_on(&beats, one, usize::from(self.beats_per_bar()));
        let energy = bars.iter().map(|t| self.energy_at(*t)).collect();
        self.remade(bpm, bars, energy, beats, self.per_bar)
    }

    /// Shifts every bar boundary by `delta_beats` beats (e.g. `-1` or `+1` to move "one"),
    /// keeping the tempo and resampling each bar's loudness from the song. With beats kept the
    /// bars move along the heard beats.
    #[must_use]
    pub fn shift_bars(&self, delta_beats: i32) -> Self {
        if !self.has_clear_beat() || self.bars.is_empty() || delta_beats == 0 {
            return self.clone();
        }
        if let Some(one) = self.beat_near(self.bars[0]) {
            let per_bar = i64::from(self.beats_per_bar());
            let moved = (one as i64 + i64::from(delta_beats)).rem_euclid(per_bar);
            return self.regrouped(moved as usize, self.per_bar);
        }
        let shift = f64::from(delta_beats) * 60.0 / self.bpm;
        self.shifted_by(shift)
    }

    /// Aligns the nearest bar boundary to `at_seconds` (e.g. where the playhead sits when the
    /// operator says "This is one"). With beats kept, a heard beat within a quarter of a
    /// beat of `at_seconds` becomes the "one" instead.
    #[must_use]
    pub fn bar_starts_at(&self, at_seconds: f64) -> Self {
        if !self.has_clear_beat() || self.bars.is_empty() || !at_seconds.is_finite() {
            return self.clone();
        }
        if let Some(i) = self.beat_near(at_seconds) {
            if (self.beats[i] - at_seconds).abs() <= 0.25 * 60.0 / self.bpm {
                return self.regrouped(i, self.per_bar);
            }
        }
        let bar = self
            .median_bar_seconds()
            .unwrap_or_else(|| f64::from(self.beats_per_bar()) * 60.0 / self.bpm);
        if !(bar.is_finite() && bar > 0.0) {
            return self.clone();
        }
        let idx = self.bars.partition_point(|&b| b <= at_seconds);
        let nearest = [
            idx.checked_sub(1).and_then(|i| self.bars.get(i)),
            self.bars.get(idx),
        ]
        .into_iter()
        .flatten()
        .copied()
        .min_by(|a, b| (a - at_seconds).abs().total_cmp(&(b - at_seconds).abs()))
        .unwrap_or(self.bars[0]);
        // Whole bars come off at once (a loop of single bars never ends on a damaged file),
        // then the nearer of the two bar starts on either side wins.
        let mut delta = at_seconds - nearest;
        delta -= (delta / bar).trunc() * bar;
        if delta > bar * 0.5 {
            delta -= bar;
        } else if delta < -bar * 0.5 {
            delta += bar;
        }
        self.shifted_by(delta)
    }

    /// Re-groups bars between `3` (3/4) and `4` (4/4) beats per bar at the current tempo, on
    /// the heard beats when they are kept (the first bar keeps its "one").
    #[must_use]
    pub fn with_metre(&self, beats_per_bar: u8) -> Self {
        if !self.has_clear_beat()
            || !matches!(beats_per_bar, 3 | 4)
            || self.beats_per_bar() == beats_per_bar
        {
            return self.clone();
        }
        if let Some(one) = self.bars.first().and_then(|b| self.beat_near(*b)) {
            return self.regrouped(one, beats_per_bar);
        }
        let first = self.bars.first().copied().unwrap_or(0.0);
        let last = self.bars.last().copied().unwrap_or(first);
        let bar = f64::from(beats_per_bar) * 60.0 / self.bpm;
        let count = bar_count(last - first, bar);
        let bars: Vec<f64> = (0..count).map(|i| first + i as f64 * bar).collect();
        let energy = bars.iter().map(|t| self.energy_at(*t)).collect();
        self.remade(self.bpm, bars, energy, Vec::new(), beats_per_bar)
    }

    /// The bars made again from the kept beats, `per_bar` beats each (or as many as the song
    /// has, for `0`), one of them on beat `one`; each as loud as the song was there.
    fn regrouped(&self, one: usize, per_bar: u8) -> Self {
        let step = if per_bar == 0 {
            self.beats_per_bar()
        } else {
            per_bar
        };
        let bars = bars_on(&self.beats, one, usize::from(step));
        let energy = bars.iter().map(|t| self.energy_at(*t)).collect();
        self.remade(self.bpm, bars, energy, self.beats.clone(), per_bar)
    }

    fn shifted_by(&self, delta: f64) -> Self {
        if !delta.is_finite() || delta.abs() < 1e-6 {
            return self.clone();
        }
        let shift = |v: &[f64]| -> Vec<f64> {
            v.iter()
                .filter_map(|&b| {
                    let shifted = b + delta;
                    (shifted >= -0.05).then(|| shifted.max(0.0))
                })
                .collect()
        };
        let bars = shift(&self.bars);
        if bars.is_empty() {
            return self.clone();
        }
        let energy = bars.iter().map(|t| self.energy_at(*t)).collect();
        self.remade(self.bpm, bars, energy, shift(&self.beats), self.per_bar)
    }

    /// This song with a new tempo, bars, loudness, beats and metre: changed by hand, so how
    /// sure listening was no longer says anything. Its parts are the song's own and stay.
    fn remade(
        &self,
        bpm: f64,
        bars: Vec<f64>,
        energy: Vec<f64>,
        beats: Vec<f64>,
        per_bar: u8,
    ) -> Self {
        Self {
            path: self.path.clone(),
            bpm,
            bars,
            energy,
            beats,
            per_bar,
            sure: None,
            loudness: self.loudness,
            parts: self.parts.clone(),
            moved_cuts: self.moved_cuts.clone(),
        }
    }
}

/// Every `per_bar`th of `beats`, one of them beat `one`: where the bars begin.
fn bars_on(beats: &[f64], one: usize, per_bar: usize) -> Vec<f64> {
    let step = per_bar.max(1);
    beats
        .iter()
        .skip(one % step)
        .step_by(step)
        .copied()
        .collect()
}

/// Chooses `0` (even bars) or `1` (odd bars) when halving tempo, preferring the parity with
/// stronger energy and energy transitions. Ties favour `0`.
fn stronger_parity(energy: &[f64]) -> usize {
    if energy.len() < 4 {
        return 0;
    }
    let mut score = [0.0f64; 2];
    let mut count = [0usize; 2];
    for (i, &e) in energy.iter().enumerate() {
        let jump = if i > 0 {
            (e - energy[i - 1]).max(0.0)
        } else {
            0.0
        };
        let p = i % 2;
        score[p] += e + 0.5 * jump;
        count[p] += 1;
    }
    let mean0 = score[0] / count[0].max(1) as f64;
    let mean1 = score[1] / count[1].max(1) as f64;
    usize::from(mean1 > mean0 + 0.1)
}

/// The tempo the taps in `taps` (clock times in seconds, oldest first) give, in beats per
/// minute: from the newest run of taps no more than two seconds apart, its last eight. `None`
/// with fewer than two taps in that run, or a tempo outside [`MIN_BPM`]..=[`MAX_BPM`].
#[must_use]
pub fn tapped_bpm(taps: &[f64]) -> Option<f64> {
    let mut run = taps.len().checked_sub(1)?;
    while run > 0 && taps[run] - taps[run - 1] <= TAP_GAP && taps[run] > taps[run - 1] {
        run -= 1;
    }
    let run = &taps[run..];
    let run = &run[run.len().saturating_sub(TAPS)..];
    if run.len() < 2 {
        return None;
    }
    let beat = (run[run.len() - 1] - run[0]) / (run.len() - 1) as f64;
    let bpm = 60.0 / beat;
    (bpm.is_finite() && (MIN_BPM..=MAX_BPM).contains(&bpm)).then_some(bpm)
}

/// How many bars of `bar` seconds start in `span` seconds (the first at its start), at most
/// [`MAX_LAID`]: bar times from a damaged file never ask for more memory than there is.
fn bar_count(span: f64, bar: f64) -> usize {
    let whole = (span / bar).floor();
    if whole.is_finite() && whole > 0.0 {
        (whole as usize).min(MAX_LAID - 1) + 1
    } else {
        1
    }
}

/// The geometry fingerprint of one own (non-made) surface when a show was made.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MadeSurface {
    /// The surface id (for example, `"door"`).
    pub id: String,
    /// Hex FNV-1a fingerprint of the surface's output and warp geometry.
    pub shape: String,
}

/// The music of a project as it was heard, and what the made show was built from.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Beatmap {
    /// Making the show leaves the levels of your own surfaces alone: its looks go on top of
    /// what they show instead of turning them off.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub keep_surfaces: bool,
    /// The fingerprint ([`Beatmap::fingerprint`]) of the music and tempo the made show was
    /// built from; `None` when no show was made from music.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub made_from: Option<String>,
    /// Geometry fingerprints of own (non-made) surfaces when the show was made, so moving a
    /// surface afterwards marks the made show out of date and names it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub made_surfaces: Vec<MadeSurface>,
    /// What was heard in each song, by file.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub songs: Vec<SongBeat>,
}

impl Beatmap {
    /// True when nothing is kept: the project file leaves it out.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.songs.is_empty()
            && !self.keep_surfaces
            && self.made_from.is_none()
            && self.made_surfaces.is_empty()
    }

    /// What was heard in the song stored as `path`.
    #[must_use]
    pub fn song(&self, path: &str) -> Option<&SongBeat> {
        self.songs.iter().find(|s| s.path == path)
    }

    /// Keeps `beat`, in place of what was kept for the same file.
    pub fn set(&mut self, beat: SongBeat) {
        match self.songs.iter_mut().find(|s| s.path == beat.path) {
            Some(old) => *old = beat,
            None => self.songs.push(beat),
        }
    }

    /// True when every song of `soundtrack` has been heard: the show can be made without
    /// listening again. False for no songs.
    #[must_use]
    pub fn covers(&self, soundtrack: &Soundtrack) -> bool {
        !soundtrack.tracks.is_empty()
            && soundtrack
                .tracks
                .iter()
                .all(|t| self.song(&t.path).is_some())
    }

    /// Forgets what was heard in songs that are no longer in `soundtrack`.
    pub fn retain_songs_of(&mut self, soundtrack: &Soundtrack) {
        self.songs
            .retain(|s| soundtrack.tracks.iter().any(|t| t.path == s.path));
    }

    /// The score of `soundtrack` from what was kept: every song's bars moved to where it plays
    /// on the show's timeline, ending where the next song comes in. A song that was not heard
    /// has no bars (the show treats it as steady). The whole music, whatever its length.
    #[must_use]
    pub fn score(&self, soundtrack: &Soundtrack) -> Score {
        let mut whole = soundtrack.clone();
        whole.length = None;
        let segments = whole.segments();
        let songs = segments
            .iter()
            .enumerate()
            .map(|(i, segment)| {
                let own_end = segment.start + segment.end;
                let end = segments
                    .get(i + 1)
                    .map_or(own_end, |next| next.start.min(own_end));
                let mut song = Song {
                    start: segment.start,
                    end,
                    ..Song::default()
                };
                let heard = whole
                    .tracks
                    .get(segment.track)
                    .and_then(|t| self.song(&t.path));
                if let Some(beat) = heard {
                    song.bpm = beat.bpm;
                    song.per_bar = beat.per_bar;
                    song.loudness = beat.loudness;
                    song.parts = placed(&beat.parts, segment.start, end);
                    for (bar, energy) in beat.bars.iter().zip(&beat.energy) {
                        let at = segment.start + bar;
                        if at < end {
                            song.bars.push(at);
                            song.energy.push(*energy);
                        }
                    }
                }
                song
            })
            .collect();
        Score { songs }
    }

    /// A short text that changes whenever the music of `soundtrack` (its songs, their order
    /// and the crossfade), what was heard in it or the keep-surfaces choice does: a made show
    /// built from a different one is out of date. Where the music is cut is left out: that is
    /// the made show's own doing.
    #[must_use]
    pub fn fingerprint(&self, soundtrack: &Soundtrack) -> String {
        let mut h = Fnv::default();
        h.f64(soundtrack.crossfade);
        h.bytes(&[u8::from(self.keep_surfaces)]);
        for track in &soundtrack.tracks {
            h.bytes(track.path.as_bytes());
            h.f64(track.seconds);
            if let Some(beat) = self.song(&track.path) {
                h.f64(beat.bpm);
                for v in beat.bars.iter().chain(&beat.energy) {
                    h.f64(*v);
                }
                // Left out while not kept, so a show made before lumap kept them is not
                // called out of date by opening it.
                if !beat.beats.is_empty() {
                    h.bytes(b"beats");
                    for v in &beat.beats {
                        h.f64(*v);
                    }
                }
                if beat.per_bar != 0 {
                    h.bytes(&[beat.per_bar]);
                }
                if let Some(loudness) = beat.loudness {
                    h.f64(loudness);
                }
                for part in &beat.parts {
                    h.bytes(part.kind.label().as_bytes());
                    h.bytes(&part.group.to_le_bytes());
                    h.f64(part.from);
                    h.f64(part.to);
                }
            }
        }
        format!("{:016x}", h.0)
    }

    /// True when a show was made from music that has changed since (see
    /// [`Beatmap::fingerprint`]): the made show wants making again.
    #[must_use]
    pub fn stale(&self, soundtrack: &Soundtrack) -> bool {
        self.made_from
            .as_ref()
            .is_some_and(|made| *made != self.fingerprint(soundtrack))
    }

    /// Records the geometry and output of every own (non-made) surface in `surfaces` as the
    /// baseline the made show was built against.
    pub fn record_surfaces(&mut self, surfaces: &[crate::project::Surface]) {
        self.made_surfaces = surfaces
            .iter()
            .filter(|s| !autoshow::is_made(&s.id))
            .map(|s| MadeSurface {
                id: s.id.clone(),
                shape: surface_shape(s),
            })
            .collect();
    }

    /// Clears recorded own-surface geometry fingerprints.
    pub fn clear_surfaces(&mut self) {
        self.made_surfaces.clear();
    }

    /// Returns the id of the first own (non-made) surface whose geometry or output changed
    /// since the show was made, if any.
    ///
    /// When [`Beatmap::made_surfaces`] is populated, each own surface is compared against its
    /// recorded fingerprint. Otherwise, for shows built before `made_surfaces` was recorded,
    /// each own surface is compared against the made look layers generated from it
    /// (`show-<own>-<source>`).
    #[must_use]
    pub fn moved_surface_since_made(&self, project: &crate::project::Project) -> Option<String> {
        if !self.made_surfaces.is_empty() {
            for recorded in &self.made_surfaces {
                if let Some(surface) = project
                    .surfaces
                    .iter()
                    .find(|s| !autoshow::is_made(&s.id) && s.id == recorded.id)
                {
                    if surface_shape(surface) != recorded.shape {
                        return Some(surface.id.clone());
                    }
                }
            }
            return None;
        }
        for own in project
            .surfaces
            .iter()
            .filter(|s| !autoshow::is_made(&s.id))
        {
            let own_shape = surface_shape(own);
            let moved = project.surfaces.iter().any(|layer| {
                if !autoshow::is_made(&layer.id) || !autoshow::is_made(&layer.source) {
                    return false;
                }
                let expected = format!(
                    "{}{}-{}",
                    autoshow::PREFIX,
                    own.id,
                    layer.source.trim_start_matches(autoshow::PREFIX)
                );
                layer.id == expected && surface_shape(layer) != own_shape
            });
            if moved {
                return Some(own.id.clone());
            }
        }
        None
    }
}

/// Stable hex fingerprint of a surface's output assignment and warp control points.
fn surface_shape(surface: &crate::project::Surface) -> String {
    let mut h = Fnv::default();
    let coord = |v: f64| if v == 0.0 { 0.0 } else { v };
    h.bytes(surface.output.as_bytes());
    match &surface.warp {
        WarpKind::Quad(q) => {
            h.bytes(b"quad");
            for p in q.corners {
                h.f64(coord(p.x));
                h.f64(coord(p.y));
            }
        }
        WarpKind::Bezier(b) => {
            h.bytes(b"bezier");
            h.bytes(&b.cols.to_le_bytes());
            h.bytes(&b.rows.to_le_bytes());
            for p in &b.control_points {
                h.f64(coord(p.x));
                h.f64(coord(p.y));
            }
        }
    }
    format!("{:016x}", h.0)
}

/// FNV-1a, 64 bit: a hash that is the same on every machine and in every build, so a
/// fingerprint saved in a project file means the same when it is opened again.
struct Fnv(u64);

impl Default for Fnv {
    fn default() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }
}

impl Fnv {
    fn bytes(&mut self, bytes: &[u8]) {
        for b in bytes {
            self.0 ^= u64::from(*b);
            self.0 = self.0.wrapping_mul(0x0100_0000_01b3);
        }
        // A separator, so "ab" + "c" and "a" + "bc" differ.
        self.0 ^= 0xff;
        self.0 = self.0.wrapping_mul(0x0100_0000_01b3);
    }

    fn f64(&mut self, v: f64) {
        self.bytes(&v.to_bits().to_le_bytes());
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests;

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod moved_surface_tests {
    use super::*;
    use crate::geom::Vec2;
    use crate::project::Project;

    #[test]
    fn moving_a_surface_corner_marks_it_stale_and_names_it() {
        let mut project = crate::project::demo_project();
        let own_id = project
            .surfaces
            .iter()
            .find(|s| !autoshow::is_made(&s.id))
            .unwrap()
            .id
            .clone();
        project.beatmap.record_surfaces(&project.surfaces);
        assert_eq!(project.beatmap.moved_surface_since_made(&project), None);

        // Moving a made surface does not report an own surface moved.
        let mut made = project.surfaces[0].clone();
        made.id = format!("{}dummy", autoshow::PREFIX);
        made.warp = made.warp.map_points(|p| Vec2::new(p.x + 0.2, p.y));
        project.surfaces.push(made);
        assert_eq!(project.beatmap.moved_surface_since_made(&project), None);

        // Moving an own surface corner reports that surface's id.
        let own = project
            .surfaces
            .iter_mut()
            .find(|s| s.id == own_id)
            .unwrap();
        own.warp = own.warp.map_points(|p| Vec2::new(p.x + 0.05, p.y));
        assert_eq!(
            project.beatmap.moved_surface_since_made(&project),
            Some(own_id.clone())
        );

        // Re-recording clears the stale notice; clearing empties the snapshot.
        project.beatmap.record_surfaces(&project.surfaces);
        assert_eq!(project.beatmap.moved_surface_since_made(&project), None);
        let text = project.to_toml().unwrap();
        assert!(text.contains("made_surfaces"), "{text}");
        let back = Project::from_toml(&text).unwrap();
        assert_eq!(back.beatmap.made_surfaces, project.beatmap.made_surfaces);
        project.beatmap.clear_surfaces();
        assert!(project.beatmap.made_surfaces.is_empty());
    }

    #[test]
    fn fallback_detects_moved_surface_from_made_layers_without_prefix_collision() {
        let mut project = crate::project::demo_project();
        let base = project.surfaces[0].clone();
        let mut wall = base.clone();
        wall.id = "wall".into();
        let mut wall_left = base;
        wall_left.id = "wall-left".into();
        project.surfaces = vec![wall, wall_left];

        autoshow::build(&mut project, 60.0, None).unwrap();
        assert!(project.beatmap.made_surfaces.is_empty());
        assert_eq!(project.beatmap.moved_surface_since_made(&project), None);

        // Moving wall-left must name "wall-left", never "wall".
        let wl = project
            .surfaces
            .iter_mut()
            .find(|s| s.id == "wall-left")
            .unwrap();
        wl.warp = wl.warp.map_points(|p| Vec2::new(p.x + 0.1, p.y));
        assert_eq!(
            project.beatmap.moved_surface_since_made(&project),
            Some("wall-left".into())
        );
    }

    #[test]
    fn old_toml_without_made_surfaces_loads_cleanly() {
        let mut bm = Beatmap::default();
        bm.set(SongBeat {
            path: "old.flac".into(),
            bpm: 120.0,
            bars: vec![0.0, 2.0],
            energy: vec![0.5, 0.8],
            ..Default::default()
        });
        bm.made_from = Some("0123456789abcdef".into());
        let mut project = crate::project::demo_project();
        project.beatmap = bm.clone();
        let text = project.to_toml().unwrap();
        assert!(!text.contains("made_surfaces"), "{text}");
        let loaded = Project::from_toml(&text).unwrap();
        assert_eq!(loaded.schema_version, crate::project::SCHEMA_VERSION);
        assert!(loaded.beatmap.made_surfaces.is_empty());
        assert_eq!(loaded.beatmap, bm);
        assert_eq!(loaded.beatmap.moved_surface_since_made(&loaded), None);
    }
}
