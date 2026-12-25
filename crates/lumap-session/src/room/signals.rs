//! What is happening in the room right now that a room effect can answer to: where the game
//! controller sits and the colour of its light bar, its triggers, the sound's peaks, beats and
//! bars, and the Simulated Wall's pointer. [`LiveSignals`] is plain `Copy` data handed to
//! every room source with its inputs; the followers here ([`Ear`], [`Trigger`]) turn what the
//! app reads each frame into pulses that rise at once and die away, without allocating.
//!
//! While a song the show maker listened to plays, its beats are known: [`known_beat`] says
//! where the last one fell, and the ear, told it ([`Ear::know`]), lands its pulse on the real
//! beat and follows the song's bars instead of guessing from the level meter.

use crate::pulse::{BeatGate, EasedBass, BEAT_TAU};
use lumap_core::beatmap::SongBeat;
use lumap_vision::room_fx::fx_kit::CALLED;
use lumap_vision::room_fx::{ChristmasClock, Lamp, Lamps};

/// How long a trigger's pulse takes to fall to a third of itself, in seconds.
pub(super) const TRIGGER_TAU: f64 = 0.25;
/// How long the ear's running mean of the level remembers, in seconds: what a beat stands
/// above.
const MEAN_TAU: f64 = 1.0;
/// How long the bar energy remembers, in seconds: about a bar.
const BAR_TAU: f64 = 2.0;
/// How long the loudest the sound has lately been is remembered, in seconds: what the bar
/// energy is a share of, so a quiet song moves an effect as much as a loud one.
const CEILING_TAU: f64 = 20.0;
/// A beat is a rise this many times over the running mean...
const BEAT_OVER: f32 = 1.25;
/// ...and this much over it besides, so hiss never beats.
const BEAT_ABOVE: f32 = 0.03;
/// Beats closer than this, in seconds, are one beat when estimating the tempo (240 beats a
/// minute). What leaves [`Ear::fill`] is held further apart by the shared 3 Hz [`BeatGate`].
const BEAT_GAP_LEAST: f32 = 0.25;
/// Gaps between beats longer than this, in seconds, say nothing of the tempo (40 a minute).
const BEAT_GAP_MOST: f32 = 1.5;
/// How many gaps between beats the tempo is told from.
const GAPS: usize = 8;
/// The fewest gaps the tempo is told from.
const GAPS_LEAST: usize = 4;
/// The level under which the room counts as silent.
const SILENT: f32 = 0.01;
/// Silent this long, in seconds, the tempo is forgotten.
const SILENCE_FORGETS: f64 = 3.0;
/// A trigger pressed at least this far fires...
const PRESSED: f32 = 0.5;
/// ...and is let go below this far.
const RELEASED: f32 = 0.35;

/// What is happening in the room this frame, for a room effect: plain data, copied with the
/// source's inputs. Every value is 0 or `None` when nothing feeds it (no lamp located,
/// silence, no Simulated Wall).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct LiveSignals {
    /// The lamps located on this source's projector: each one's place is across and down its
    /// picture (0 to 1).
    pub lamps: Lamps,
    /// The colour the room's lamps follow, red, green and blue, 0 to 1.
    pub room_rgb: [f32; 3],
    /// A trigger was pulled on any lamp: 1 the moment either is pressed, dying away after.
    pub trigger_pulse: f32,
    /// How far the harder-pressed trigger is held down, 0 to 1.
    pub trigger_held: f32,
    /// How loud the room's sound is right now, 0 to 1 (the louder of the songs and the
    /// ambient sound, left or right).
    pub audio_peak: f32,
    /// 1 on a beat, dying away after.
    pub beat_pulse: f32,
    /// How loud the last bar or so has been, as a share of the loudest the sound has lately
    /// been, 0 to 1.
    pub bar_energy: f32,
    /// The tempo the beats keep, in beats a minute, once a few have come evenly.
    pub bpm: Option<f32>,
    /// The Simulated Wall's pointer on this source's projector: where (0 to 1 across and
    /// down) and whether it is a light (true) or a shadow (false).
    pub sim_pointer: Option<([f32; 2], bool)>,
    /// Somebody asked for the effect's big moment, and this is the one frame that brings it
    /// (see [`super::moments`]).
    pub called: bool,
    /// The show's clock, for an effect that keeps a day; `None` when nothing says what time
    /// it is.
    pub clock: Option<ChristmasClock>,
    /// The room is held quiet, or rests: an effect that knows it only glows.
    pub quiet: bool,
}

impl LiveSignals {
    /// The lamps in a frame of `size` pixels. With none located there, the Simulated Wall's
    /// light stands in for one.
    #[must_use]
    pub fn lamps_px(&self, size: (u32, u32)) -> Lamps {
        let px = |[u, v]: [f32; 2]| [u * size.0 as f32, v * size.1 as f32];
        if !self.lamps.is_empty() {
            let placed = self.lamps.iter().map(|l| Lamp {
                pos: px(l.pos),
                ..*l
            });
            return placed.collect();
        }
        let pointer = self.sim_pointer.filter(|(_, light)| *light);
        let stands_in = pointer.map(|(at, _)| Lamp {
            pos: px(at),
            rgb: self.room_rgb,
            trigger: self.trigger_pulse,
            held: self.trigger_held,
            ..Lamp::default()
        });
        stands_in.into_iter().collect()
    }

    /// How hard the sound drives an effect set to react by `audio_react` (0 to 1): the beat's
    /// pulse over the bar's energy, 0 to 1. Silence, or a react of 0, gives 0.
    #[must_use]
    pub fn audio_drive(&self, audio_react: f32) -> f32 {
        let react = if audio_react.is_finite() {
            audio_react.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let drive = 0.6 * self.beat_pulse + 0.4 * self.bar_energy;
        (drive * react).clamp(0.0, 1.0)
    }

    /// The beat as it lands for an effect set to react by `audio_react`: 1 at once, dying
    /// away, not scaled down by the react, so a big moment comes on the beat at any setting
    /// but 0 (which hears nothing). [`Self::audio_drive`] is how big it should be.
    ///
    /// On the frame somebody asked for the big moment it is [`CALLED`], at any setting: a
    /// person's press is no sound.
    #[must_use]
    pub fn raw_beat(&self, audio_react: f32) -> f32 {
        if self.called {
            CALLED
        } else if audio_react > 0.0 && self.beat_pulse.is_finite() {
            self.beat_pulse.clamp(0.0, 1.0)
        } else {
            0.0
        }
    }
}

/// `e` to the minus `since / tau`: 1 now, a third after `tau`, 0 for anything not a number.
pub(super) fn decay(since: f64, tau: f64) -> f32 {
    let v = (-since.max(0.0) / tau).exp();
    if v.is_finite() {
        v as f32
    } else {
        0.0
    }
}

/// How far a running mean that remembers `tau` seconds moves toward a new value `dt` seconds on.
fn blend(dt: f64, tau: f64) -> f32 {
    (1.0 - (-dt.clamp(0.0, 1.0) / tau).exp()) as f32
}

/// The beat of a listened song where it plays now, on the caller's clock: what
/// [`Ear::know`] is told.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KnownBeat {
    /// When the latest beat fell, in seconds of the caller's clock.
    pub beat_at: f64,
    /// The tempo there, in beats a minute.
    pub bpm: f32,
    /// Which beat of its bar it was, from 0 to one less than the beats in its bar (2 in a
    /// waltz, 3 in four).
    pub in_bar: u8,
    /// Beats since the song's first bar, with the part of the beat that has passed.
    pub beats: f64,
    /// How loud the bar that plays is, 0 to 1; `None` when the song's bars carry no loudness.
    pub bar_energy: Option<f32>,
}

/// The shortest beat a song's bars are believed to carry, in seconds (480 a minute).
const KNOWN_BEAT_LEAST: f64 = 0.125;

/// Where the beat of `song` is when it has played `into` seconds of its file at clock time
/// `now`. With its heard beats kept, on those beats (the tempo between two of them, so a song
/// that drifts is followed; the song's tempo after its last one); else the song's beats to
/// each bar (three in a waltz), evenly between one bar and the next (at the song's tempo
/// after its last bar). `None` before its first bar, for a song with no bars or no clear beat
/// (its bars are only loudness windows), and for a place or tempo that is not a number, so
/// the ear goes on guessing from the level.
#[must_use]
pub fn known_beat(song: &SongBeat, into: f64, now: f64) -> Option<KnownBeat> {
    if !into.is_finite() || !now.is_finite() || !song.has_clear_beat() {
        return None;
    }
    let i = song.bars.partition_point(|b| *b <= into);
    let bar = *song.bars.get(i.checked_sub(1)?)?;
    let per_bar = song.beats_per_bar();
    if !song.beats.is_empty() {
        return on_kept_beats(song, into, now, bar, per_bar);
    }
    let per = f64::from(per_bar);
    let period = match song.bars.get(i) {
        Some(next) => (next - bar) / per,
        None => 60.0 / song.bpm,
    };
    if !period.is_finite() || period < KNOWN_BEAT_LEAST {
        return None;
    }
    let beats = ((into - bar) / period).floor();
    let since = (into - (bar + beats * period)).max(0.0);
    Some(KnownBeat {
        beat_at: now - since,
        bpm: (60.0 / period) as f32,
        in_bar: (beats % per) as u8,
        beats: (i - 1) as f64 * per + (into - bar) / period,
        bar_energy: bar_energy(song, into),
    })
}

/// [`known_beat`] on the heard beats of `song`, `into` seconds in, in the bar that began at
/// `bar` seconds.
fn on_kept_beats(song: &SongBeat, into: f64, now: f64, bar: f64, per_bar: u8) -> Option<KnownBeat> {
    let kept = &song.beats;
    let k = kept.partition_point(|b| *b <= into).checked_sub(1)?;
    let (at, index, period) = if let Some(next) = kept.get(k + 1) {
        (kept[k], k, next - kept[k])
    } else {
        let period = 60.0 / song.bpm;
        let more = ((into - kept[k]) / period).floor().max(0.0);
        (kept[k] + more * period, k + more as usize, period)
    };
    if !period.is_finite() || period < KNOWN_BEAT_LEAST {
        return None;
    }
    let bar_beat = song.beat_near(bar)?;
    let first_beat = song.beat_near(song.bars[0])?;
    Some(KnownBeat {
        beat_at: now - (into - at).max(0.0),
        bpm: (60.0 / period) as f32,
        in_bar: (index.saturating_sub(bar_beat) % usize::from(per_bar.max(1))) as u8,
        beats: index as f64 - first_beat as f64 + (into - at) / period,
        bar_energy: bar_energy(song, into),
    })
}

/// How loud the bar of `song` that plays `into` seconds in is, 0 to 1; `None` when its bars
/// carry no loudness.
fn bar_energy(song: &SongBeat, into: f64) -> Option<f32> {
    (!song.energy.is_empty()).then(|| (song.energy_at(into) as f32).clamp(0.0, 1.0))
}

/// Follows the room's sound level frame by frame and hears its beats, its tempo and how loud
/// its bars are. Fixed size: hearing never allocates.
#[derive(Debug, Clone, Copy, Default)]
pub struct Ear {
    /// When it last heard, in seconds of the caller's clock.
    last: Option<f64>,
    /// The level it last heard.
    prev: f32,
    /// The running mean a beat stands above.
    mean: f32,
    /// The bar's running mean.
    bar: f32,
    /// The loudest the sound has lately been.
    ceiling: f32,
    /// When it last heard a beat.
    beat_at: Option<f64>,
    /// The latest gaps between beats, in seconds, a ring.
    gaps: [f32; GAPS],
    /// How many of `gaps` are filled.
    count: usize,
    /// Where the next gap goes.
    next: usize,
    /// When the room fell silent.
    quiet_since: Option<f64>,
    /// The beat of the listened song that plays, when one does (see [`Ear::know`]).
    known: Option<KnownBeat>,
    /// The last raw beat pulse seen by [`Ear::fill`]: a rise offers a beat to `gate`.
    last_pulse: f32,
    /// The one gate every beat passes before reaching [`LiveSignals`].
    gate: BeatGate,
    /// The bar energy eased on its way to [`LiveSignals`].
    eased_bar: EasedBass,
}

impl Ear {
    /// Hears the sound at `level` (0 to 1) at clock time `now` (seconds, rising).
    pub fn hear(&mut self, level: f32, now: f64) {
        let level = if level.is_finite() {
            level.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let Some(last) = self.last.filter(|l| *l <= now) else {
            // Preserve the beat gate cooldown and eased bar across a clock rewind so a
            // non-monotonic clock cannot bypass 3 Hz or step bar energy; extinguish any lit
            // beat so a future `fell` timestamp cannot clamp `since` to 0 and flash 1.0.
            let mut gate = self.gate;
            gate.silence();
            *self = Self {
                last: Some(now),
                prev: level,
                mean: level,
                bar: level,
                ceiling: level,
                gate,
                eased_bar: self.eased_bar,
                ..Self::default()
            };
            return;
        };
        let dt = now - last;
        let rising = level > self.prev && level > self.mean * BEAT_OVER + BEAT_ABOVE;
        let since = self.beat_at.map_or(f64::INFINITY, |b| now - b);
        if rising && since >= f64::from(BEAT_GAP_LEAST) {
            if since <= f64::from(BEAT_GAP_MOST) {
                self.gaps[self.next] = since as f32;
                self.next = (self.next + 1) % GAPS;
                self.count = (self.count + 1).min(GAPS);
            }
            self.beat_at = Some(now);
        }
        self.mean += (level - self.mean) * blend(dt, MEAN_TAU);
        self.bar += (level - self.bar) * blend(dt, BAR_TAU);
        self.ceiling = level.max(self.ceiling * decay(dt, CEILING_TAU));
        if level < SILENT {
            let since = *self.quiet_since.get_or_insert(now);
            if now - since >= SILENCE_FORGETS {
                self.count = 0;
                self.next = 0;
                self.beat_at = None;
            }
        } else {
            self.quiet_since = None;
        }
        self.prev = level;
        self.last = Some(now);
    }

    /// Tells it the beat of the listened song that plays now (`None` when none does, or its
    /// beat is not known there): while it is known, the beat's pulse lands on the song's own
    /// beat, the tempo is the song's and the bar energy follows its bars; the level meter
    /// is still heard for the peak and for when the song stops. Told again every frame, after
    /// [`Ear::hear`].
    pub fn know(&mut self, known: Option<KnownBeat>) {
        self.known = known.filter(|k| k.beat_at.is_finite() && k.bpm.is_finite());
    }

    /// The tempo: the listened song's while it plays, else from the middle of the latest gaps
    /// between beats heard, in beats a minute, kept between 70 and 180 by halving or doubling;
    /// `None` until a few beats have come.
    #[must_use]
    pub fn bpm(&self) -> Option<f32> {
        if let Some(k) = self.known {
            return Some(k.bpm);
        }
        if self.count < GAPS_LEAST {
            return None;
        }
        let mut gaps = self.gaps;
        let gaps = &mut gaps[..self.count];
        gaps.sort_by(f32::total_cmp);
        let middle = gaps[gaps.len() / 2];
        let mut bpm = 60.0 / middle;
        while bpm < 70.0 {
            bpm *= 2.0;
        }
        while bpm > 180.0 {
            bpm /= 2.0;
        }
        Some(bpm)
    }

    /// The ear's raw (ungated) beat pulse at clock time `now`. [`Ear::fill`] passes it through
    /// the shared 3 Hz [`BeatGate`] before writing [`LiveSignals::beat_pulse`].
    #[must_use]
    pub fn beat_pulse(&self, now: f64) -> f32 {
        self.known
            .map(|k| k.beat_at)
            .or(self.beat_at)
            .map_or(0.0, |b| decay(now - b, BEAT_TAU))
    }

    /// How loud the last bar or so has been, as a share of the loudest lately: the listened
    /// song's own bar loudness while it plays (raw and un-eased; [`Ear::fill`] eases it before
    /// writing [`LiveSignals::bar_energy`]).
    #[must_use]
    pub fn bar_energy(&self) -> f32 {
        if let Some(energy) = self.known.and_then(|k| k.bar_energy) {
            return energy;
        }
        if self.ceiling < SILENT {
            0.0
        } else {
            (self.bar / self.ceiling).clamp(0.0, 1.0)
        }
    }

    /// The level it last heard.
    #[must_use]
    pub fn peak(&self) -> f32 {
        self.prev
    }

    /// Writes what it hears into `signals` for clock time `now`, passing beats through the
    /// shared 3 Hz [`BeatGate`] and bar energy through [`EasedBass`] so room effects never
    /// answer more than three beats or bass rises a second.
    pub fn fill(&mut self, signals: &mut LiveSignals, now: f64) {
        let raw_pulse = self.beat_pulse(now);
        let rose = raw_pulse > self.last_pulse + 1e-4;
        self.last_pulse = raw_pulse;
        let beat = self.known.map_or(now, |k| k.beat_at.clamp(now - 1.0, now));
        self.gate.pass(rose.then_some(beat), now);
        let raw_bar = self.bar_energy();
        let silent = self.prev < SILENT && (self.known.is_none() || raw_bar < SILENT);
        signals.audio_peak = self.peak();
        if silent {
            self.gate.silence();
            signals.bar_energy = self.eased_bar.follow(0.0, now);
            signals.beat_pulse = 0.0;
        } else {
            signals.bar_energy = self.eased_bar.follow(raw_bar, now);
            signals.beat_pulse = self.gate.hit(now);
        }
        signals.bpm = self.bpm();
    }
}

/// Follows a trigger's pressure and fires a pulse each time it is pressed.
#[derive(Debug, Clone, Copy, Default)]
pub struct Trigger {
    held: bool,
    pressure: f32,
    at: Option<f64>,
}

impl Trigger {
    /// The trigger is pressed `pressure` (0 to 1) far at clock time `now`.
    pub fn feel(&mut self, pressure: f32, now: f64) {
        let pressure = if pressure.is_finite() {
            pressure.clamp(0.0, 1.0)
        } else {
            0.0
        };
        if !self.held && pressure >= PRESSED {
            self.held = true;
            self.at = Some(now);
        } else if self.held && pressure < RELEASED {
            self.held = false;
        }
        self.pressure = pressure;
    }

    /// How hard it was just pulled (1 at the moment, dying away) and how far it is held, at
    /// clock time `now`.
    #[must_use]
    pub fn now(&self, now: f64) -> (f32, f32) {
        (
            self.at.map_or(0.0, |a| decay(now - a, TRIGGER_TAU)),
            self.pressure,
        )
    }
}

/// Where a controller located at `projector_pos` (0 to 1) on projector `on` sits on
/// `projector`'s picture: `None` when it was located on another, or not on one at all.
#[must_use]
pub fn controller_on(
    on: Option<&str>,
    projector_pos: Option<[f64; 2]>,
    projector: &str,
) -> Option<[f32; 2]> {
    let pos = projector_pos.filter(|_| on == Some(projector))?;
    pos.iter()
        .all(|v| v.is_finite())
        .then(|| [pos[0].clamp(0.0, 1.0) as f32, pos[1].clamp(0.0, 1.0) as f32])
}

#[cfg(test)]
#[allow(clippy::float_cmp, clippy::unwrap_used)]
mod tests {
    use super::*;

    /// Ten seconds at 60 frames a second of a level that is 0.1 with a burst of 0.8 for three
    /// frames every half second: 120 beats a minute. Each frame calls `each` with its time.
    fn drum(ear: &mut Ear, frames: u32, mut each: impl FnMut(&Ear, f64)) {
        for k in 0..frames {
            let t = f64::from(k) / 60.0;
            ear.hear(if k % 30 < 3 { 0.8 } else { 0.1 }, t);
            each(ear, t);
        }
    }

    #[test]
    fn the_ear_hears_a_steady_beat_and_its_tempo() {
        let mut ear = Ear::default();
        assert_eq!(ear.bpm(), None);
        let mut beats = 0;
        let mut was = 0.0;
        drum(&mut ear, 600, |e, t| {
            let p = e.beat_pulse(t);
            if p == 1.0 && was < 1.0 {
                beats += 1;
            }
            was = p;
        });
        // The first burst is where it starts listening; each one after is a beat.
        assert_eq!(beats, 19);
        let bpm = ear.bpm().unwrap();
        assert!((119.0..121.0).contains(&bpm), "{bpm}");
        // Half a second after the last beat its pulse has died away.
        assert!(ear.beat_pulse(570.0 / 60.0 + 0.5) < 0.05);
        let bar = ear.bar_energy();
        assert!((0.1..0.4).contains(&bar), "{bar}");
        let mut s = LiveSignals::default();
        // Feed every frame through fill, as Runtime::listen does, so bar_energy eases up.
        let mut f_ear = Ear::default();
        for k in 0..600u32 {
            let t = f64::from(k) / 60.0;
            f_ear.hear(if k % 30 < 3 { 0.8 } else { 0.1 }, t);
            f_ear.fill(&mut s, t);
            if k == 570 {
                assert_eq!(s.beat_pulse, 1.0);
                assert_eq!(s.audio_peak, 0.8);
                assert_eq!(s.bpm, Some(bpm));
                assert!(s.bar_energy > 0.05, "{}", s.bar_energy);
                assert!(s.audio_drive(1.0) > 0.6 && s.audio_drive(0.0) == 0.0);
                assert_eq!(s.audio_drive(f32::NAN), 0.0);
            }
        }
        assert_eq!(s.audio_peak, 0.1);
    }

    #[test]
    fn silence_forgets_the_tempo_and_a_clock_that_runs_back_starts_again() {
        let mut ear = Ear::default();
        drum(&mut ear, 600, |_, _| {});
        assert!(ear.bpm().is_some());
        for k in 0..240 {
            ear.hear(0.0, 10.0 + f64::from(k) / 60.0);
        }
        assert_eq!(ear.bpm(), None, "silent for four seconds");
        assert_eq!(ear.beat_pulse(14.0), 0.0);
        assert!(ear.bar_energy() < 0.1);
        ear.hear(f32::NAN, 1.0);
        assert_eq!(ear.peak(), 0.0, "the clock went back: it listens afresh");
        assert_eq!(ear.bar_energy(), 0.0);

        // A clock rewind must preserve the 3 Hz beat gate cooldown and eased bar level.
        let mut gated = Ear::default();
        let mut s = LiveSignals::default();
        for k in 0..120u32 {
            let t = f64::from(k) / 60.0;
            let beat_at = (t / 0.4).floor() * 0.4;
            gated.hear(0.8, t);
            gated.know(Some(KnownBeat {
                beat_at,
                bpm: 150.0,
                in_bar: 0,
                beats: t / 0.4,
                bar_energy: Some(1.0),
            }));
            gated.fill(&mut s, t);
        }
        let bar_before = s.bar_energy;
        assert!(bar_before > 0.5, "bar warmed up: {bar_before}");
        // Rewind to t = 0.5 s with a fresh beat right on the rewound timestamp.
        gated.hear(0.8, 0.5);
        gated.know(Some(KnownBeat {
            beat_at: 0.5,
            bpm: 150.0,
            in_bar: 0,
            beats: 0.0,
            bar_energy: Some(0.0),
        }));
        gated.fill(&mut s, 0.5);
        assert!(
            s.beat_pulse < 0.1,
            "rewind must not bypass 3 Hz gate: {}",
            s.beat_pulse
        );
        assert!(
            (s.bar_energy - bar_before).abs() < 1e-6,
            "rewind must not step eased bar: {} vs {bar_before}",
            s.bar_energy
        );
    }

    #[test]
    fn a_trigger_fires_once_a_press_and_dies_away() {
        let mut trigger = Trigger::default();
        assert_eq!(trigger.now(0.0), (0.0, 0.0));
        trigger.feel(0.9, 1.0);
        assert_eq!(trigger.now(1.0), (1.0, 0.9));
        // Still held, eased a little: no new press.
        trigger.feel(0.4, 1.5);
        assert!(trigger.now(1.5).0 < 0.2);
        trigger.feel(0.6, 1.6);
        assert!(trigger.now(1.6).0 < 0.2, "never let go, so no second press");
        trigger.feel(0.0, 2.0);
        trigger.feel(1.0, 2.1);
        assert_eq!(trigger.now(2.1).0, 1.0);
        trigger.feel(f32::INFINITY, 2.2);
        assert_eq!(trigger.now(2.2).1, 0.0);
    }

    #[test]
    fn the_controller_is_placed_only_on_its_own_projector() {
        assert_eq!(
            controller_on(Some("left"), Some([0.25, 1.5]), "left"),
            Some([0.25, 1.0])
        );
        assert_eq!(
            controller_on(Some("left"), Some([0.25, 0.5]), "right"),
            None
        );
        assert_eq!(controller_on(None, Some([0.25, 0.5]), "left"), None);
        assert_eq!(controller_on(Some("left"), None, "left"), None);
        assert_eq!(
            controller_on(Some("left"), Some([f64::NAN, 0.5]), "left"),
            None
        );
        let loud = LiveSignals {
            beat_pulse: 1.0,
            ..LiveSignals::default()
        };
        assert_eq!(loud.raw_beat(0.5), 1.0, "not scaled down by the react");
        assert_eq!((loud.raw_beat(0.0), loud.raw_beat(f32::NAN)), (0.0, 0.0));
        let called = LiveSignals {
            called: true,
            ..LiveSignals::default()
        };
        assert!(called.raw_beat(0.0) > 1.0, "a press is no sound");
        let mut s = LiveSignals {
            sim_pointer: Some(([0.5, 0.5], true)),
            room_rgb: [1.0, 0.5, 0.0],
            ..LiveSignals::default()
        };
        let stands_in = s.lamps_px((200, 100));
        assert_eq!((stands_in.len(), stands_in[0].pos), (1, [100.0, 50.0]));
        assert_eq!(stands_in[0].rgb, [1.0, 0.5, 0.0]);
        s.lamps = Lamps::one([0.25, 0.5], [0.0; 3]);
        assert_eq!(s.lamps_px((200, 100)).len(), 1, "a real lamp is enough");
        assert_eq!(s.lamps_px((200, 100))[0].pos, [50.0, 50.0]);
        assert!(LiveSignals::default().lamps_px((200, 100)).is_empty());
    }

    /// `FakeEar`'s song, listened to: a steady 120 beats a minute, a bar every two seconds,
    /// quiet in its first and last quarter.
    fn listened() -> SongBeat {
        use lumap_sources::audio::Ear as _;
        let heard = lumap_sources::audio::FakeEar::default()
            .hear(std::path::Path::new("song.flac"))
            .unwrap();
        SongBeat {
            path: "song.flac".into(),
            bpm: heard.bpm,
            bars: heard.bars,
            energy: heard.energy,
            ..Default::default()
        }
    }

    #[test]
    fn a_listened_song_puts_the_pulse_on_its_own_beats() {
        let song = listened();
        let mut ear = Ear::default();
        // The song starts 100 s into the caller's clock; the level is a flat hum that has no
        // beat of its own to hear.
        let mut peaks = 0;
        for k in 0..1200u32 {
            let into = f64::from(k) / 60.0;
            let now = 100.0 + into;
            ear.hear(0.3, now);
            ear.know(known_beat(&song, into, now));
            let pulse = ear.beat_pulse(now);
            if k % 30 == 0 {
                assert!(pulse > 0.99, "on the beat at frame {k}: {pulse}");
                peaks += 1;
            } else if k % 30 == 29 {
                assert!(pulse < 0.1, "just before a beat at frame {k}: {pulse}");
            }
        }
        assert_eq!(peaks, 40, "one every half second for twenty seconds");
        let bpm = ear.bpm().unwrap();
        assert!((119.9..120.1).contains(&bpm), "{bpm}");
        // The bars' loudness: quiet in the first quarter, loud in the middle.
        ear.know(known_beat(&song, 5.0, 105.0));
        assert!(
            (ear.bar_energy() - 0.25).abs() < 1e-6,
            "{}",
            ear.bar_energy()
        );
        ear.know(known_beat(&song, 30.0, 130.0));
        assert!(
            (ear.bar_energy() - 1.0).abs() < 1e-6,
            "{}",
            ear.bar_energy()
        );
        // Half way between two beats the pulse has died away.
        assert!(ear.beat_pulse(130.25) < 0.25);
    }

    #[test]
    fn without_a_known_beat_the_ear_guesses_from_the_level_again() {
        let song = listened();
        assert_eq!(known_beat(&song, f64::NAN, 1.0), None);
        assert_eq!(known_beat(&song, -1.0, 1.0), None, "before the first bar");
        let barless = SongBeat {
            bars: Vec::new(),
            ..song.clone()
        };
        assert_eq!(known_beat(&barless, 3.0, 1.0), None);
        // After the last bar the song's tempo carries the beat on.
        let last = *song.bars.last().unwrap();
        let k = known_beat(&song, last + 0.75, 50.0).unwrap();
        assert!((k.beat_at - (50.0 - 0.25)).abs() < 1e-9, "{k:?}");
        assert_eq!(k.in_bar, 1, "half a second to a beat");
        assert_eq!(known_beat(&song, last + 2.1, 50.0).unwrap().in_bar, 0);
        let quiet = SongBeat {
            energy: Vec::new(),
            ..song
        };
        assert_eq!(known_beat(&quiet, 3.0, 1.0).unwrap().bar_energy, None);
        // Told nothing is known, the ear hears the drum as before.
        let mut ear = Ear::default();
        drum(&mut ear, 600, |_, _| {});
        ear.know(None);
        let bpm = ear.bpm().unwrap();
        assert!((119.0..121.0).contains(&bpm), "{bpm}");
    }
    /// A waltz at 100 that slows after its second bar: beats 0.6 s apart, then 0.62 s.
    fn drifting_waltz() -> SongBeat {
        SongBeat {
            path: "waltz.flac".into(),
            bpm: 100.0,
            bars: vec![1.0, 2.8, 4.62],
            energy: vec![0.1, 0.5, 0.9],
            beats: vec![1.0, 1.6, 2.2, 2.8, 3.4, 4.0, 4.62, 5.24, 5.86],
            per_bar: 3,
            sure: Some(0.8),
            ..SongBeat::default()
        }
    }

    #[test]
    fn a_waltz_that_drifts_is_followed_on_its_heard_beats() {
        let song = drifting_waltz();
        let k = known_beat(&song, 3.5, 10.0).unwrap();
        assert!((k.beat_at - 9.9).abs() < 1e-9, "{k:?}");
        assert!((k.bpm - 100.0).abs() < 1e-3, "{k:?}");
        assert_eq!(k.in_bar, 1, "the second beat of its bar");
        assert!((k.beats - (4.0 + 1.0 / 6.0)).abs() < 1e-9, "{k:?}");
        assert_eq!(k.bar_energy, Some(0.5));
        // Three beats to the bar: the third, then the one again.
        assert_eq!(known_beat(&song, 2.5, 0.0).unwrap().in_bar, 2);
        assert_eq!(known_beat(&song, 2.9, 0.0).unwrap().in_bar, 0);
        // Slower in its last bar, and the tempo there is the song's own.
        let slow = known_beat(&song, 5.0, 0.0).unwrap();
        assert!((slow.bpm - 60.0 / 0.62).abs() < 1e-3, "{slow:?}");
        assert_eq!((slow.in_bar, slow.bar_energy), (0, Some(0.9)));
        // After its last beat the song's tempo carries on: 5.86 + 0.6 is the next one.
        let after = known_beat(&song, 6.5, 20.0).unwrap();
        assert!((after.beat_at - 19.96).abs() < 1e-9, "{after:?}");
        assert_eq!(after.in_bar, 0, "beat 9 begins a bar");
        assert!((after.bpm - 100.0).abs() < 1e-3, "{after:?}");
        // Before the first bar, and before the first heard beat, nothing is known.
        assert_eq!(known_beat(&song, 0.5, 0.0), None);
        let late = SongBeat {
            beats: vec![1.6, 2.2],
            ..song.clone()
        };
        assert_eq!(known_beat(&late, 1.2, 0.0), None);
        // No clear beat: its bars are loudness windows, not beats.
        let beatless = SongBeat {
            bpm: 0.0,
            beats: Vec::new(),
            ..song.clone()
        };
        assert_eq!(known_beat(&beatless, 3.5, 0.0), None);
    }

    #[test]
    fn without_heard_beats_a_waltz_is_counted_in_three_between_its_bars() {
        let song = SongBeat {
            beats: Vec::new(),
            ..drifting_waltz()
        };
        // 1.82 s from 2.8 to 4.62 is three beats of 0.607 s.
        let k = known_beat(&song, 4.5, 0.0).unwrap();
        assert_eq!(k.in_bar, 2, "a fourth beat would be wrong in a waltz");
        assert!((k.bpm - 180.0 / 1.82).abs() < 1e-2, "{k:?}");
        assert_eq!(known_beat(&song, 3.5, 0.0).unwrap().in_bar, 1);
    }

    /// `secs` seconds of a song at `bpm` as another app plays it, 48 000 samples a second: a
    /// falling kick on every beat, a steady voice, and a hat half way between the beats.
    fn other_app_s_song(bpm: f64, secs: u32) -> Vec<f32> {
        use std::f64::consts::TAU;
        let every = 60.0 / bpm;
        (0..secs * 48_000)
            .map(|i| {
                let t = f64::from(i) / 48_000.0;
                let beat = t % every;
                let hz = 48.0 + 87.0 * (-beat * 35.0).exp();
                let kick = 0.55 * (-beat * 22.0).exp() * (TAU * hz * beat).sin();
                let voice = 0.1 * (TAU * 440.0 * t).sin();
                let hat = (t + every / 2.0) % every;
                let hat = 0.2 * (-hat * 55.0).exp() * (TAU * 9_000.0 * t).sin();
                (kick + voice + hat) as f32
            })
            .collect()
    }

    #[test]
    fn another_app_s_song_beats_the_looks_and_the_room_on_time_with_its_bass_and_hats_apart() {
        use lumap_sources::live_input::system_sound::{FakeSystemSound, SoundState};
        use std::time::{Duration, Instant};

        // The way the app goes: the show's switch on, one `hear_music` a frame, then the room.
        for bpm in [90.0, 128.0, 174.0] {
            let every = 60.0 / bpm;
            let mut e = crate::Editor::new(lumap_core::project::demo_project(), None);
            let sound = FakeSystemSound::new(48_000);
            assert!(e.set_outside_music(true));
            e.sources.listen_outside_sound(Box::new(sound.clone()));
            let mut room = super::super::Runtime::default();
            let t0 = Instant::now();
            let (mut looks_was, mut room_was) = (0.0, 0.0);
            let (mut looks, mut rooms) = (Vec::new(), Vec::new());
            // The loudest the kick's bands and the hats' are, on the beat and half way.
            let (mut on, mut off) = ([0.0_f32; 2], [0.0_f32; 2]);
            for (k, heard) in other_app_s_song(bpm, 14).chunks(800).enumerate() {
                sound.push(heard, SoundState::Playing);
                // Those 800 samples are a sixtieth of a second, heard once they have sounded.
                let t = (k + 1) as f64 / 60.0;
                let now = t0 + Duration::from_secs_f64(t);
                e.hear_music(now);
                let hit = e.sources.audio_pulse().beat_hit;
                let live = room.listen(&e, now);
                if t > 5.0 {
                    if hit > looks_was + 0.3 {
                        looks.push(t);
                    }
                    if live.beat_pulse > room_was + 0.3 {
                        rooms.push(t);
                    }
                    let bands = e.last_outside.bands.unwrap();
                    let most = |b: &[f32]| b.iter().copied().fold(0.0, f32::max);
                    let place = (t % every) / every;
                    let side = if (0.1..0.3).contains(&place) {
                        Some(&mut on)
                    } else if (0.6..0.8).contains(&place) {
                        Some(&mut off)
                    } else {
                        None
                    };
                    if let Some(side) = side {
                        side[0] = side[0].max(most(&bands[..3]));
                        side[1] = side[1].max(most(&bands[13..]));
                    }
                }
                (looks_was, room_was) = (hit, live.beat_pulse);
            }
            // 35 ms is what the live ear is held to; the wall adds the frame it is drawn in.
            let late = 0.035 + 1.0 / 60.0;
            for (who, beats) in [("looks", &looks), ("room", &rooms)] {
                let due = (9.0 / every) as usize;
                assert!(
                    beats.len() + 1 >= due,
                    "{bpm} {who}: {} of {due}",
                    beats.len()
                );
                assert!(beats.len() <= due + 2, "{bpm} {who}: {}", beats.len());
                for t in beats {
                    let off = (t / every - (t / every).round()).abs() * every;
                    assert!(
                        off <= late,
                        "{bpm} {who}: a beat at {t:.3} s, {off:.3} s off"
                    );
                }
            }
            let place = e.sources.song_place().unwrap();
            assert!((place.bpm - bpm).abs() < 1.0, "{bpm}: {}", place.bpm);
            assert!(on[0] > off[0] + 0.1, "{bpm}: the kick: {on:?} {off:?}");
            assert!(off[1] > on[1] + 0.1, "{bpm}: the hats: {on:?} {off:?}");
        }
    }
}
