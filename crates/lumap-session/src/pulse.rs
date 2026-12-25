//! Feeds the live beat bus ([`lumap_sources::AudioPulse`]) from the sound that plays: the
//! show's songs and the ambient scene's sounds, the louder of them, heard by the same
//! [`Ear`] the room effects listen with, so the looks and the room keep the same beat.
//!
//! What is heard is turned into a pulse here and nowhere else, and only from the meters the
//! players already keep: the follower never reads a clock of its own (the caller says what time
//! it is), so a test can hear a song frame by frame.
//!
//! While a song the show maker listened to is heard, the caller tells the follower where that
//! song's beat is ([`KnownBeat`], on the follower's own clock: see [`PulseFollower::clock`]), as
//! the room's ear is told, so the looks flash on the song's real beats with the room.

use crate::room::signals::{Ear, KnownBeat};
use lumap_sources::AudioPulse;
use std::time::Instant;

/// The fewest seconds between two beats the looks answer: at most three a second, the most
/// whole-picture flashes a second that is safe to show (see
/// [`lumap_core::project::PHOTOSAFE_FLASHES_PER_SECOND`]). A faster beat is answered every
/// other time. A second is counted from one beat up to, not including, the same moment a
/// second later, so beats exactly this far apart are three in every second.
pub const BEAT_GAP_LEAST: f64 = 1.0 / 3.0;
/// How far under [`BEAT_GAP_LEAST`] still counts as it, in seconds: only what adding up times
/// in fractions of a second can lose, so a song at exactly 180 beats a minute keeps its beats.
const ROUNDING: f64 = 1e-6;
/// How late a beat that came a hair too soon may still be answered, in seconds: a frame at 30 a
/// second. Without it, frames that come unevenly would drop beats of a song just under 180
/// beats a minute; any longer and the light would trail the music.
const BEAT_LATE_MOST: f64 = 0.034;
/// How slowly the bass follows what is heard, in seconds. Going up a tenth of full and down
/// again takes at least `2 * BASS_TAU * ln(0.55 / 0.45)`, 0.341 s, whatever is heard (the
/// quickest is about the middle), so the bass cannot rise by a tenth more than three times a
/// second. From 0.8306 s up that holds.
const BASS_TAU: f64 = 0.85;
/// A bass dying away in silence is none at all under this: too little to see.
const BASS_GONE: f64 = 1.0 / 256.0;
/// How long the pulse of a beat takes to fall to a third of itself, in seconds: as the room's.
pub(crate) const BEAT_TAU: f64 = 0.15;
/// A level under this is silence, as it is for the room's ear.
const SILENT: f32 = 0.01;

/// True when either of lumap's own players (`jukebox` or `ambient_sound`) is loud enough to
/// hear.
#[must_use]
pub fn own_sounding(levels: [Option<[f32; 2]>; 2]) -> bool {
    levels
        .into_iter()
        .flatten()
        .any(|[l, r]| l.max(r) >= SILENT)
}

/// The level to hear: the louder of lumap's own players while one sounds, else the outside
/// meter.
fn loudest(levels: [Option<[f32; 2]>; 2], outside: Option<f32>) -> Option<f32> {
    let own = levels
        .into_iter()
        .flatten()
        .map(|[l, r]| l.max(r))
        .reduce(f32::max);
    match own {
        Some(l) if l >= SILENT => Some(l),
        _ => outside.filter(|o| o.is_finite()).or(own),
    }
}

/// How loud each frequency band of lumap's own sound is, from the players that sound now
/// (`levels` as for [`PulseFollower::follow`], `bands` from the same players in the same
/// order): the louder of them band by band. `None` when no player that sounds has samples to
/// look at, so the Audio scope falls back to the level, as it does for music played outside
/// lumap.
#[must_use]
pub fn bands_heard(
    levels: [Option<[f32; 2]>; 2],
    bands: [Option<lumap_sources::bands::Bands>; 2],
) -> Option<lumap_sources::bands::Bands> {
    levels
        .into_iter()
        .zip(bands)
        .filter(|(level, _)| level.is_some_and(|[l, r]| l.max(r) >= SILENT))
        .filter_map(|(_, bands)| bands)
        .reduce(|a, b| std::array::from_fn(|i| a[i].max(b[i])))
}

/// The one gate every beat goes through before a look or a room effect sees it, wherever it was
/// heard. It counts from the frame a beat was shown on, not from when the beat fell: the light
/// is what must not come too often.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct BeatGate {
    /// When the last beat that was let through was shown, in seconds of the follower's clock.
    shown: Option<f64>,
    /// When that beat fell: the same frame, or a little before it.
    fell: Option<f64>,
    /// True while that beat's light is still dying away: silence puts it out for good.
    lit: bool,
    /// When a beat fell that came too soon and may still be answered.
    waiting: Option<f64>,
}

impl BeatGate {
    /// One frame, shown at `now`: lets the beat that was just heard through (`fell`, when it
    /// fell), or one that waits, if the last one was shown long enough ago.
    pub(crate) fn pass(&mut self, fell: Option<f64>, now: f64) {
        let waiting = self.waiting.take().filter(|w| now - w <= BEAT_LATE_MOST);
        let Some(beat) = fell.or(waiting) else {
            return;
        };
        if self
            .shown
            .is_none_or(|at| now - at >= BEAT_GAP_LEAST - ROUNDING)
        {
            *self = Self {
                shown: Some(now),
                fell: Some(beat),
                lit: true,
                waiting: None,
            };
        } else {
            self.waiting = Some(beat);
        }
    }

    /// Silence: the last beat's light is out, and does not come back with the sound. When it was
    /// shown is kept, so the next beat still comes no sooner than it may.
    pub(crate) fn silence(&mut self) {
        self.lit = false;
        self.waiting = None;
    }

    /// Seconds since the last beat that was let through fell.
    pub(crate) fn since(&self, now: f64) -> Option<f64> {
        self.fell.map(|at| (now - at).max(0.0))
    }

    /// The light of the last beat that was let through: 1 on it, dying away after.
    pub(crate) fn hit(&self, now: f64) -> f32 {
        self.since(now)
            .filter(|_| self.lit)
            .map_or(0.0, |s| (-s / BEAT_TAU).exp() as f32)
    }
}

/// The bass or bar energy as the looks and room effects are given it: what is heard steps (at
/// a listened song's bar lines, and as sound cuts in and out), this never does.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct EasedBass {
    level: f64,
    /// When it last moved, in seconds of the follower's clock.
    at: Option<f64>,
}

impl EasedBass {
    /// Moves towards `heard` and says where it is at `now`.
    pub(crate) fn follow(&mut self, heard: f32, now: f64) -> f32 {
        let heard = if heard.is_finite() {
            f64::from(heard.clamp(0.0, 1.0))
        } else {
            0.0
        };
        let dt = self.at.map_or(0.0, |at| (now - at).max(0.0));
        self.at = Some(now);
        self.level += (heard - self.level) * (1.0 - (-dt / BASS_TAU).exp());
        if heard <= 0.0 && self.level < BASS_GONE {
            self.level = 0.0;
        }
        self.level as f32
    }
}

/// Follows the sound frame by frame and says what it is doing as an [`AudioPulse`].
#[derive(Debug, Clone, Copy, Default)]
pub struct PulseFollower {
    ear: Ear,
    /// When it first heard, the clock [`PulseFollower::follow`] counts from.
    born: Option<Instant>,
    /// The ear's beat pulse at the last hearing: a rise is a new beat.
    last_pulse: f32,
    /// The last `LiveEar` beat hit seen: a rise is a new beat.
    last_live_hit: f32,
    /// What every beat goes through on its way to the looks.
    gate: BeatGate,
    /// The bass on its way to the looks.
    bass: EasedBass,
}

impl PulseFollower {
    /// The follower's clock at `now`: seconds since it first heard (it starts counting now
    /// when it never has). A [`KnownBeat`] handed to [`PulseFollower::follow`] is on this
    /// clock.
    pub fn clock(&mut self, now: Instant) -> f64 {
        now.saturating_duration_since(*self.born.get_or_insert(now))
            .as_secs_f64()
    }

    /// [`PulseFollower::follow`] preferring `LiveEar`'s predictive beat when lumap's own
    /// players are silent and `outside.live_ear` is active.
    pub fn follow_with_live(
        &mut self,
        levels: [Option<[f32; 2]>; 2],
        outside: &lumap_sources::now_playing::OutsideHearing,
        known: Option<KnownBeat>,
        now: Instant,
    ) -> AudioPulse {
        let Some(snap) = outside.live_ear.filter(|_| !own_sounding(levels)) else {
            return self.follow(levels, outside.level, known, now);
        };
        let secs = self.clock(now);
        self.ear.hear(snap.peak, secs);
        let rose = snap.beat_hit > self.last_live_hit + 1e-4;
        self.last_live_hit = snap.beat_hit;
        // How far its hit has died away says how long ago the beat fell.
        let fell = secs + BEAT_TAU * f64::from(snap.beat_hit.min(1.0)).ln();
        self.gate.pass(rose.then_some(fell), secs);
        if snap.peak < SILENT && snap.bar_energy < SILENT {
            return self.silence(secs);
        }
        self.answer(snap.peak, snap.bar_energy, snap.beat_phase, secs)
    }

    /// What the looks are given while nothing is heard: [`AudioPulse::QUIET`], but for a bass
    /// that dies away rather than stopping dead.
    fn silence(&mut self, now: f64) -> AudioPulse {
        self.gate.silence();
        AudioPulse {
            bass: self.bass.follow(0.0, now),
            ..AudioPulse::QUIET
        }
    }

    /// What the looks are given at `now` for a sound this loud (`env`), with this much `bass`
    /// and this far through its beat: the one way out, so the beat is always the gate's and the
    /// bass always eased.
    fn answer(&mut self, env: f32, bass: f32, beat_phase: f32, now: f64) -> AudioPulse {
        AudioPulse {
            env,
            bass: self.bass.follow(bass, now),
            beat_phase,
            beat_hit: self.gate.hit(now),
        }
        .clamped()
    }

    /// What the sound is doing at `now`, from the levels of lumap's own players (left and
    /// right, `0..1`; `None` for one that is not playing) and `outside`, the computer's sound
    /// output as the operating system meters it (`None` when nothing reads it: see
    /// [`lumap_sources::SourceSet::outside_peak`]). The louder of lumap's players is heard
    /// while one sounds; the outside meter only while they are silent, so music played in
    /// another app moves the looks and lumap's own sound (which that meter hears too) still
    /// wins. `known` is the beat of the listened song that is heard, on the follower's clock
    /// ([`PulseFollower::clock`]), `None` while none is: the beats then come from the level.
    /// [`AudioPulse::QUIET`] while nothing plays, once the bass has died away.
    pub fn follow(
        &mut self,
        levels: [Option<[f32; 2]>; 2],
        outside: Option<f32>,
        known: Option<KnownBeat>,
        now: Instant,
    ) -> AudioPulse {
        let secs = self.clock(now);
        self.hear(loudest(levels, outside), known, secs)
    }

    /// What the sound is doing at clock time `now` (seconds, rising) when it is as loud as
    /// `level` (`0..1`), or `None` when nothing plays. While nothing plays, or the sound is
    /// too quiet to hear, the pulse is [`AudioPulse::QUIET`] but for a bass that dies away over
    /// a few seconds; the ear still hears the silence, so the tempo is forgotten after a while
    /// as it is for the room. `known` is the listened song's beat at `now`, as for
    /// [`PulseFollower::follow`]: told it, the ear puts its beats on the song's own.
    pub fn hear(&mut self, level: Option<f32>, known: Option<KnownBeat>, now: f64) -> AudioPulse {
        self.ear.hear(level.unwrap_or(0.0), now);
        self.ear.know(known);
        let pulse = self.ear.beat_pulse(now);
        // The ear's pulse only ever falls between beats; a rise is a beat just heard: a known
        // beat fell where the song says, a guessed one now.
        let rose = pulse > self.last_pulse + 1e-4;
        self.last_pulse = pulse;
        let beat = known.map_or(now, |k| k.beat_at.clamp(now - 1.0, now));
        self.gate.pass(rose.then_some(beat), now);
        if level.is_none_or(|l| l.is_nan() || l < SILENT) {
            return self.silence(now);
        }
        let phase = match (self.gate.since(now), self.ear.bpm()) {
            (Some(s), Some(bpm)) => (s * f64::from(bpm) / 60.0).fract() as f32,
            _ => 0.0,
        };
        self.answer(self.ear.peak(), self.ear.bar_energy(), phase, now)
    }
}

#[cfg(test)]
#[allow(clippy::float_cmp)]
#[path = "pulse_gate_tests.rs"]
mod gate_tests;

#[cfg(test)]
#[allow(clippy::float_cmp)]
mod tests {
    use super::*;

    /// Plays a click track: `level` on the first frame of every beat `every` frames apart, a
    /// low hum between, 60 frames a second, for `frames` frames. Returns the pulse of every
    /// frame.
    fn click_track(f: &mut PulseFollower, every: u32, frames: u32) -> Vec<AudioPulse> {
        (0..frames)
            .map(|k| {
                let level = if k > 0 && k % every == 0 { 0.8 } else { 0.1 };
                f.hear(Some(level), None, f64::from(k) / 60.0)
            })
            .collect()
    }

    #[test]
    fn nothing_playing_is_quiet() {
        let mut f = PulseFollower::default();
        for k in 0..120 {
            assert_eq!(f.hear(None, None, f64::from(k) / 60.0), AudioPulse::QUIET);
        }
        let now = Instant::now();
        assert_eq!(f.follow([None, None], None, None, now), AudioPulse::QUIET);
    }

    #[test]
    fn a_steady_beat_hits_on_the_beat_and_its_phase_runs_between() {
        let mut f = PulseFollower::default();
        // A beat every half second (120 a minute) for four seconds.
        let pulses = click_track(&mut f, 30, 241);
        // On the beat at 3 s: the hit is whole and the beat has just begun.
        let on = pulses[180];
        assert!(on.beat_hit > 0.99, "{on:?}");
        assert!(on.beat_phase < 0.01, "{on:?}");
        assert!(on.env > 0.79, "{on:?}");
        // A quarter of a second on, half way to the next beat: the hit has died to a fifth.
        let half = pulses[195];
        assert!((0.45..0.55).contains(&half.beat_phase), "{half:?}");
        assert!((0.1..0.25).contains(&half.beat_hit), "{half:?}");
        assert!((half.env - 0.1).abs() < 1e-6, "{half:?}");
        assert!(half.bass > 0.0 && half.bass < 1.0, "{half:?}");
        // Every beat is answered.
        let hits = pulses
            .windows(2)
            .filter(|w| w[1].beat_hit > w[0].beat_hit + 0.5)
            .count();
        assert_eq!(hits, 8, "a beat at every half second from 0.5 s to 4 s");
    }

    #[test]
    fn a_beat_faster_than_three_a_second_is_answered_every_other_time() {
        let mut f = PulseFollower::default();
        // A beat every 16 frames, nearly four a second, for four seconds.
        let pulses = click_track(&mut f, 16, 240);
        let hits: Vec<usize> = pulses
            .windows(2)
            .enumerate()
            .filter(|(_, w)| w[1].beat_hit > w[0].beat_hit + 0.5)
            .map(|(i, _)| i + 1)
            .collect();
        assert!((5..=8).contains(&hits.len()), "{hits:?}");
        for pair in hits.windows(2) {
            let gap = (pair[1] - pair[0]) as f64 / 60.0;
            assert!(gap >= BEAT_GAP_LEAST - 1e-9, "{hits:?}");
        }
    }

    #[test]
    fn the_louder_player_and_side_is_heard() {
        let mut f = PulseFollower::default();
        let t0 = Instant::now();
        let p = f.follow([Some([0.2, 0.5]), Some([0.3, 0.1])], None, None, t0);
        assert!((p.env - 0.5).abs() < 1e-6, "{p:?}");
        let p = f.follow([None, Some([0.3, 0.1])], None, None, t0);
        assert!((p.env - 0.3).abs() < 1e-6, "{p:?}");
        assert_eq!(f.follow([None, None], None, None, t0), AudioPulse::QUIET);
        // A player whose meter reads silence is as good as none.
        assert_eq!(
            f.follow([Some([0.0, 0.004]), None], None, None, t0),
            AudioPulse::QUIET
        );
    }

    #[test]
    fn music_played_outside_lumap_gives_beats_while_lumap_is_silent() {
        let mut f = PulseFollower::default();
        let t0 = Instant::now();
        // A beat every half second on the outside meter alone, nothing of lumap's playing.
        let pulses: Vec<AudioPulse> = (0..241u32)
            .map(|k| {
                let peak = if k > 0 && k % 30 == 0 { 0.8 } else { 0.1 };
                let now = t0 + std::time::Duration::from_secs_f64(f64::from(k) / 60.0);
                f.follow([None, None], Some(peak), None, now)
            })
            .collect();
        let hits = pulses
            .windows(2)
            .filter(|w| w[1].beat_hit > w[0].beat_hit + 0.5)
            .count();
        assert_eq!(hits, 8, "a beat at every half second from 0.5 s to 4 s");
        assert!(pulses[180].env > 0.79, "{:?}", pulses[180]);
    }

    #[test]
    fn lumap_s_own_sound_wins_over_the_outside_meter() {
        assert_eq!(loudest([Some([0.3, 0.2]), None], Some(0.9)), Some(0.3));
        assert_eq!(loudest([None, Some([0.0, 0.5])], Some(0.9)), Some(0.5));
        // Silent or absent players hand over to the outside meter.
        assert_eq!(loudest([None, None], Some(0.6)), Some(0.6));
        assert_eq!(loudest([Some([0.0, 0.004]), None], Some(0.6)), Some(0.6));
        assert_eq!(loudest([Some([0.0, 0.004]), None], None), Some(0.004));
        assert_eq!(loudest([None, None], Some(f32::NAN)), None);
        assert_eq!(loudest([None, None], None), None);
    }

    /// `FakeEar`'s song, listened to: a steady 120 beats a minute, a bar every two seconds.
    fn listened() -> lumap_core::beatmap::SongBeat {
        use lumap_sources::audio::Ear as _;
        let heard = lumap_sources::audio::FakeEar::default()
            .hear(std::path::Path::new("song.flac"))
            .unwrap_or_else(|e| panic!("{e}"));
        lumap_core::beatmap::SongBeat {
            path: "song.flac".into(),
            bpm: heard.bpm,
            bars: heard.bars,
            energy: heard.energy,
            ..Default::default()
        }
    }

    #[test]
    fn a_listened_song_puts_the_looks_beat_on_its_own_beats() {
        use crate::room::signals::known_beat;
        let song = listened();
        let mut f = PulseFollower::default();
        // The song starts 100 s into the follower's clock; the level is a flat hum that has no
        // beat of its own to hear.
        let pulses: Vec<AudioPulse> = (0..1200u32)
            .map(|k| {
                let into = f64::from(k) / 60.0;
                let now = 100.0 + into;
                f.hear(Some(0.3), known_beat(&song, into, now), now)
            })
            .collect();
        for (k, p) in pulses.iter().enumerate() {
            if k % 30 == 0 {
                assert!(p.beat_hit > 0.99, "on the beat at frame {k}: {p:?}");
                assert!(p.beat_phase < 0.01, "on the beat at frame {k}: {p:?}");
            } else if k % 30 == 29 {
                assert!(p.beat_hit < 0.1, "just before a beat at frame {k}: {p:?}");
            }
        }
        // Every listened beat makes the hit rise, one every half second for twenty seconds.
        let rises = pulses
            .windows(2)
            .filter(|w| w[1].beat_hit > w[0].beat_hit + 0.5)
            .count();
        assert_eq!(rises + 1, 40, "the first beat is the first frame");
        // Half way between two beats the phase is half way round.
        assert!(
            (0.45..0.55).contains(&pulses[615].beat_phase),
            "{:?}",
            pulses[615]
        );
        // The song's bars give the bass: quiet in its first quarter (16 s), loud after. It
        // eases there: the bar line itself is no step, which this once asked for and which is a
        // flash of the whole wall.
        assert!((pulses[300].bass - 0.25).abs() < 1e-3, "{:?}", pulses[300]);
        assert!((pulses[959].bass - 0.25).abs() < 1e-3, "{:?}", pulses[959]);
        assert!(pulses[961].bass < 0.3, "{:?}", pulses[961]);
        assert!(pulses[1199].bass > 0.98, "{:?}", pulses[1199]);
    }

    #[test]
    fn a_listened_song_faster_than_three_beats_a_second_is_answered_every_other_time() {
        use crate::room::signals::known_beat;
        // A bar every second, so a beat every quarter of a second: 240 a minute.
        let song = lumap_core::beatmap::SongBeat {
            path: "fast.flac".into(),
            bpm: 240.0,
            bars: (0..10).map(f64::from).collect(),
            energy: Vec::new(),
            ..Default::default()
        };
        let mut f = PulseFollower::default();
        let t0 = Instant::now();
        let mut hits = Vec::new();
        let mut was = 0.0;
        for k in 0..600u32 {
            let now = t0 + std::time::Duration::from_secs_f64(f64::from(k) / 60.0);
            let secs = f.clock(now);
            let p = f.follow(
                [Some([0.3, 0.3]), None],
                None,
                known_beat(&song, secs, secs),
                now,
            );
            if p.beat_hit > was + 0.5 {
                hits.push(secs);
            }
            was = p.beat_hit;
        }
        assert!((18..=21).contains(&hits.len()), "{hits:?}");
        for pair in hits.windows(2) {
            assert!(pair[1] - pair[0] >= BEAT_GAP_LEAST - 1e-6, "{hits:?}");
        }
        // The follower's clock began at its first hearing.
        assert!(f.clock(t0) < 1e-9);
    }

    #[test]
    fn the_bands_come_from_the_players_that_sound() {
        let low = {
            let mut b = [0.0; lumap_sources::bands::BANDS];
            b[1] = 0.8;
            b
        };
        let high = {
            let mut b = [0.0; lumap_sources::bands::BANDS];
            b[13] = 0.6;
            b
        };
        let both = bands_heard(
            [Some([0.5, 0.4]), Some([0.2, 0.3])],
            [Some(low), Some(high)],
        )
        .unwrap_or_default();
        assert_eq!((both[1], both[13], both[7]), (0.8, 0.6, 0.0));
        // A silent player's bands are not heard; nor are a player's with no meter.
        assert_eq!(
            bands_heard(
                [Some([0.5, 0.4]), Some([0.0, 0.0])],
                [Some(low), Some(high)]
            ),
            Some(low)
        );
        assert_eq!(
            bands_heard([None, Some([0.5, 0.5])], [Some(low), None]),
            None
        );
        assert_eq!(bands_heard([None, None], [None, None]), None);
    }

    #[test]
    fn live_ear_drives_pulse_only_when_own_players_are_silent() {
        use lumap_sources::audio::live_ear::LiveEarSnapshot;
        use lumap_sources::now_playing::OutsideHearing;
        use lumap_sources::SongPlace;

        let mut f = PulseFollower::default();
        let t0 = Instant::now();
        let outside = OutsideHearing {
            level: Some(0.8),
            bands: Some([0.5; lumap_sources::bands::BANDS]),
            live_ear: Some(LiveEarSnapshot {
                place: SongPlace {
                    beats: 12.25,
                    bpm: 128.0,
                },
                known: true,
                peak: 0.75,
                bar_energy: 0.6,
                beat_hit: 0.95,
                beat_phase: 0.25,
                ..LiveEarSnapshot::default()
            }),
            protected_stream: false,
        };
        let p = f.follow_with_live([None, None], &outside, None, t0);
        assert!((p.env - 0.75).abs() < 1e-6);
        assert!((p.beat_hit - 0.95).abs() < 1e-6);
        assert!((p.beat_phase - 0.25).abs() < 1e-6);

        // When lumap's own player sounds, it takes over from outside audio.
        let own = f.follow_with_live([Some([0.4, 0.3]), None], &outside, None, t0);
        assert!((own.env - 0.4).abs() < 1e-6);
    }
}
