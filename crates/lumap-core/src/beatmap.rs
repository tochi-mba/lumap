//! What was heard in a show's songs, kept in the project: each song's tempo, where its bars
//! begin and how loud each bar is, in the song's own seconds. Making the show again reads it
//! instead of listening to every song once more, and the operator can put a tempo right by
//! halving it, doubling it or tapping it in.
//!
//! It also remembers the music and the tempo a made show was built from (a fingerprint), so the
//! editor can say when the made show no longer matches them and wants making again.

use crate::autoshow::{Score, Song};
use crate::soundtrack::Soundtrack;
use serde::{Deserialize, Serialize};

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
}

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

    /// Beats per bar inferred from bar spacing and tempo (`3` for 3/4, `4` for 4/4).
    #[must_use]
    pub fn beats_per_bar(&self) -> u8 {
        if !self.has_clear_beat() {
            return 4;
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

    /// The same song at `factor` times its tempo (`2` or `0.5`, the "x2" and "x0.5" buttons):
    /// twice as fast puts a bar half way between every two, as loud as the one it splits;
    /// half as fast pairs consecutive bars (starting on the stronger parity of energy), as loud
    /// as the louder of the two it joins. A tempo outside [`MIN_BPM`]..=[`MAX_BPM`], a song
    /// with no clear beat, or a factor that is neither, changes nothing.
    #[must_use]
    pub fn scaled(&self, factor: f64) -> Self {
        if !self.has_clear_beat() {
            return self.clone();
        }
        let bpm = self.bpm * factor;
        if !(MIN_BPM..=MAX_BPM).contains(&bpm) {
            return self.clone();
        }
        let (mut bars, mut energy) = (Vec::new(), Vec::new());
        if (factor - 2.0).abs() < 1e-9 {
            let fallback = self
                .median_bar_seconds()
                .unwrap_or_else(|| f64::from(self.beats_per_bar()) * 60.0 / self.bpm);
            for (i, (at, e)) in self.bars.iter().zip(&self.energy).enumerate() {
                let next = self.bars.get(i + 1).copied().unwrap_or(at + fallback);
                bars.extend([*at, (at + next) / 2.0]);
                energy.extend([*e, *e]);
            }
        } else if (factor - 0.5).abs() < 1e-9 {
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
        } else {
            return self.clone();
        }
        Self {
            path: self.path.clone(),
            bpm,
            bars,
            energy,
        }
    }

    /// The same song at a tempo the operator gave (tapped in): its bars laid out evenly at
    /// that tempo from its first bar to its last, each as loud as the song was there. A tempo
    /// that is not a number, or outside [`MIN_BPM`]..=[`MAX_BPM`], changes nothing.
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
        let bar = f64::from(self.beats_per_bar()) * 60.0 / bpm;
        let phase_start = match anchor.filter(|a| a.is_finite() && *a >= first && *a <= last) {
            Some(a) => {
                let steps_back = ((a - first) / bar).floor().max(0.0);
                (a - steps_back * bar).max(0.0)
            }
            None => first,
        };
        let count = ((last - phase_start) / bar).floor().max(0.0) as usize + 1;
        let bars: Vec<f64> = (0..count).map(|i| phase_start + i as f64 * bar).collect();
        let energy = bars.iter().map(|t| self.energy_at(*t)).collect();
        Self {
            path: self.path.clone(),
            bpm,
            bars,
            energy,
        }
    }

    /// Shifts every bar boundary by `delta_beats` beats (e.g. `-1` or `+1` to move "one"),
    /// keeping the tempo and resampling each bar's loudness from the song.
    #[must_use]
    pub fn shift_bars(&self, delta_beats: i32) -> Self {
        if !self.has_clear_beat() || self.bars.is_empty() || delta_beats == 0 {
            return self.clone();
        }
        let shift = f64::from(delta_beats) * 60.0 / self.bpm;
        self.shifted_by(shift)
    }

    /// Aligns the nearest bar boundary to `at_seconds` (e.g. where the playhead sits when the
    /// operator clicks "Bar starts here").
    #[must_use]
    pub fn bar_starts_at(&self, at_seconds: f64) -> Self {
        if !self.has_clear_beat() || self.bars.is_empty() || !at_seconds.is_finite() {
            return self.clone();
        }
        let bar = self
            .median_bar_seconds()
            .unwrap_or_else(|| f64::from(self.beats_per_bar()) * 60.0 / self.bpm);
        if bar <= 0.0 {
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
        let mut delta = at_seconds - nearest;
        while delta > bar * 0.5 {
            delta -= bar;
        }
        while delta < -bar * 0.5 {
            delta += bar;
        }
        self.shifted_by(delta)
    }

    /// Re-groups bars between `3` (3/4) and `4` (4/4) beats per bar at the current tempo.
    #[must_use]
    pub fn with_metre(&self, beats_per_bar: u8) -> Self {
        if !self.has_clear_beat()
            || !matches!(beats_per_bar, 3 | 4)
            || self.beats_per_bar() == beats_per_bar
        {
            return self.clone();
        }
        let first = self.bars.first().copied().unwrap_or(0.0);
        let last = self.bars.last().copied().unwrap_or(first);
        let bar = f64::from(beats_per_bar) * 60.0 / self.bpm;
        let count = ((last - first) / bar).floor().max(0.0) as usize + 1;
        let bars: Vec<f64> = (0..count).map(|i| first + i as f64 * bar).collect();
        let energy = bars.iter().map(|t| self.energy_at(*t)).collect();
        Self {
            path: self.path.clone(),
            bpm: self.bpm,
            bars,
            energy,
        }
    }

    fn shifted_by(&self, delta: f64) -> Self {
        if !delta.is_finite() || delta.abs() < 1e-6 {
            return self.clone();
        }
        let bars: Vec<f64> = self
            .bars
            .iter()
            .filter_map(|&b| {
                let shifted = b + delta;
                (shifted >= -0.05).then(|| shifted.max(0.0))
            })
            .collect();
        if bars.is_empty() {
            return self.clone();
        }
        let energy = bars.iter().map(|t| self.energy_at(*t)).collect();
        Self {
            path: self.path.clone(),
            bpm: self.bpm,
            bars,
            energy,
        }
    }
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
    /// What was heard in each song, by file.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub songs: Vec<SongBeat>,
}

impl Beatmap {
    /// True when nothing is kept: the project file leaves it out.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.songs.is_empty() && !self.keep_surfaces && self.made_from.is_none()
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
