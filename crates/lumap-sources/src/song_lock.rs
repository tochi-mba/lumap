//! Holding a look with a pulse on the song's own beats. A speed alone runs a look beside the
//! song: at its tempo, but as far off the beat as lumap's clock happened to be, and creeping.
//! A look that is locked takes its place from where the song is instead, so GO, a scrub, a
//! pause and a song that is heard late all leave it on the beat.

use crate::phase::Phase;

/// Where the song that is heard is, counted in beats.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SongPlace {
    /// Beats since the song's first bar: the whole part counts them, the rest is how far
    /// through the beat the song is.
    pub beats: f64,
    /// The song's tempo as a whole, in beats a minute.
    pub bpm: f64,
}

/// The most cycles a locked look runs through in a second: each may be a flash.
const CYCLES_MOST: f64 = 3.0;
/// A look drawn less than this many seconds ago is on the wall, and slides onto the beat.
const ON_WALL: f64 = 0.25;
/// A place less than this many beats before the last one is the player's clock trembling, not
/// a jump.
const TREMBLE: f64 = 0.1;

/// How many beats one cycle lasts at `bpm`: as asked for, doubled for a fast song until it is
/// no more than three a second. `None` for numbers that make no cycle.
#[must_use]
pub fn beats_a_cycle(asked: f64, bpm: f64) -> Option<f64> {
    let usable = |v: f64| v.is_finite() && v > 0.0;
    if !usable(asked) || !usable(bpm) {
        return None;
    }
    let mut beats = asked.max(0.01);
    while bpm.min(1000.0) / 60.0 / beats > CYCLES_MOST {
        beats *= 2.0;
    }
    Some(beats)
}

/// How one look is held on the beat.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct SongLock {
    /// The place it was last drawn for, while it is held.
    last: Option<SongPlace>,
    /// Sliding onto the beat: the beat the slide began at, and how far off the look was.
    slide: Option<(f64, f64)>,
}

impl SongLock {
    /// The phase to draw at show time `t`, for a look whose cycle is `cycle` seconds at speed 1
    /// and lasts `beats` beats, with the song at `place`. Without a song (or a cycle) it is the
    /// look's own `phase`, carried on from where the song left it.
    pub fn phase(
        &mut self,
        phase: &mut Phase,
        t: f64,
        place: Option<SongPlace>,
        beats: Option<f64>,
        cycle: Option<f64>,
    ) -> f64 {
        let held = place
            .filter(|p| p.beats.is_finite())
            .zip(beats)
            .zip(cycle)
            .and_then(|((p, b), c)| Some((p, beats_a_cycle(b, p.bpm)?, c)));
        let Some((mut place, beats, cycle)) = held else {
            *self = Self::default();
            return phase.at(t);
        };
        let target = |p: SongPlace| p.beats / beats * cycle;
        match self.last {
            Some(last) if (0.0..TREMBLE).contains(&(last.beats - place.beats)) => place = last,
            Some(_) => {}
            None => {
                let on_wall = phase.last().is_some_and(|s| (t - s).abs() < ON_WALL);
                let off = phase.peek(t) - target(place);
                // The same place in the nearest cycle: at most half a cycle to go.
                let off = off - (off / cycle).round() * cycle;
                self.slide = on_wall.then_some((place.beats, off));
            }
        }
        self.last = Some(place);
        let mut at = target(place);
        if let Some((from, off)) = self.slide {
            let done = place.beats - from;
            if (0.0..1.0).contains(&done) {
                at += off * (1.0 - done);
            } else {
                self.slide = None;
            }
        }
        phase.put(t, at);
        at
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;

    #[allow(clippy::unnecessary_wraps)] // every caller wants it as the lock takes it
    fn place(beats: f64, bpm: f64) -> Option<SongPlace> {
        Some(SongPlace { beats, bpm })
    }

    #[test]
    fn a_fast_song_gives_a_cycle_more_beats() {
        assert_eq!(beats_a_cycle(1.0, 120.0), Some(1.0));
        assert_eq!(beats_a_cycle(1.0, 180.0), Some(1.0));
        assert_eq!(beats_a_cycle(1.0, 181.0), Some(2.0));
        assert_eq!(beats_a_cycle(0.5, 200.0), Some(2.0));
        assert_eq!(beats_a_cycle(4.0, 200.0), Some(4.0));
        for (asked, bpm) in [(0.0, 120.0), (-1.0, 120.0), (f64::NAN, 120.0), (1.0, 0.0)] {
            assert_eq!(beats_a_cycle(asked, bpm), None);
        }
    }

    #[test]
    fn a_dark_look_comes_up_on_the_beat_and_a_lit_one_slides_there() {
        // Half a second a cycle, one beat a cycle: the disco floor.
        let (one, half) = (Some(1.0), Some(0.5));
        let mut lock = SongLock::default();
        let mut phase = Phase::new(1.0);
        let dark = lock.phase(&mut phase, 10.0, place(8.0, 120.0), one, half);
        assert_eq!(dark, 4.0);
        // Lit, and a tenth of a second off when the beat becomes known.
        let mut lock = SongLock::default();
        let mut phase = Phase::new(1.0);
        assert_eq!(lock.phase(&mut phase, 10.1, None, one, half), 10.1);
        let first = lock.phase(&mut phase, 10.1, place(8.0, 120.0), one, half);
        assert!((first - 4.1).abs() < 1e-9, "the same picture: {first}");
        let mid = lock.phase(&mut phase, 10.35, place(8.5, 120.0), one, half);
        assert!((mid - 4.3).abs() < 1e-9, "half way there: {mid}");
        let there = lock.phase(&mut phase, 10.6, place(9.0, 120.0), one, half);
        assert_eq!(there, 4.5, "on the beat one beat later");
        // A scrub is followed at once, either way.
        let far = lock.phase(&mut phase, 10.62, place(100.0, 120.0), one, half);
        assert_eq!(far, 50.0);
        let back = lock.phase(&mut phase, 10.64, place(3.0, 120.0), one, half);
        assert_eq!(back, 1.5);
        // The player's clock trembles round a beat: the tiles do not flicker.
        let still = lock.phase(&mut phase, 10.66, place(2.98, 120.0), one, half);
        assert_eq!(still, 1.5);
        // The song ends: the look runs on from where it was, at its own speed.
        let on = lock.phase(&mut phase, 11.66, None, one, half);
        assert!((on - 2.5).abs() < 1e-9, "{on}");
    }

    #[test]
    fn every_kept_beat_of_two_songs_changes_the_tiles_within_a_frame() {
        for bpm in [119.6, 120.4] {
            let mut lock = SongLock::default();
            let mut phase = Phase::new(1.0);
            let mut tile = f64::NAN;
            let mut changes = 0;
            // Four minutes at 60 frames a second, the song 0.4 s behind lumap's clock.
            for k in 0..14_400_u32 {
                let t = 3.0 + f64::from(k) / 60.0;
                let beats = (f64::from(k) / 60.0 - 0.4) * bpm / 60.0;
                let song = place(beats, bpm).filter(|p| p.beats >= 0.0);
                let now = (lock.phase(&mut phase, t, song, Some(1.0), Some(0.5)) * 2.0).floor();
                if beats > 2.0 && tile.is_finite() && (now - tile).abs() > 0.5 {
                    let late = beats.fract() * 60.0 / bpm;
                    assert!(late <= 1.0 / 60.0 + 1e-9, "{late}");
                    changes += 1;
                }
                tile = now;
            }
            assert!(changes > 470, "{changes}");
        }
    }
}
