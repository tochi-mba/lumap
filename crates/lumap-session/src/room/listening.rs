//! What is happening in the room, for its effects: the sound, the room's colour, and every
//! lamp standing in it with its own trigger.

#![allow(clippy::single_match, clippy::single_match_else)]
use super::{signals, LiveSignals, Runtime};
use crate::Editor;
use lumap_core::game::ControllerLocation;
use lumap_core::rules::shake::ShakeDetector;
use lumap_vision::room_fx::{ChristmasClock, Lamp, Lamps};
use std::time::Instant;

/// The beat of the song the jukebox is heard playing, at clock time `now` of the room's
/// ear, when the show maker listened to it; `None` while no listened song is heard, so the
/// ear guesses from the level. The jukebox says where a song is only once its sound has been
/// heard and the cues put in step with it, so a song that starts late never beats early.
fn song_beat(editor: &Editor, now: f64) -> Option<signals::KnownBeat> {
    let (track, into) = editor.jukebox.heard_place()?;
    let path = &editor.project.soundtrack.tracks.get(track)?.path;
    let song = editor.project.beatmap.song(path)?;
    signals::known_beat(song, into, now)
}

/// How one lamp is shaken: a pulse that rises at once and dies away.
#[derive(Debug, Clone, Default)]
pub(super) struct Shaken {
    watch: ShakeDetector,
    pulse: signals::Trigger,
}

impl Shaken {
    /// The pulse at `now` for a lamp whose acceleration is `accel` (`None` for one that does
    /// not say), 1 the moment it is shaken.
    fn feel(&mut self, accel: Option<[f32; 3]>, now: f64) -> f32 {
        let shaken = match accel {
            Some(accel) => self.watch.feed(now, accel),
            None => {
                self.watch.reset();
                false
            }
        };
        self.pulse.feel(if shaken { 1.0 } else { 0.0 }, now);
        self.pulse.now(now).0
    }
}

impl Runtime {
    /// What is happening in the room at `now` for every room source, all but which lamps stand
    /// on each one's projector ([`Self::lamps_on`]) and the Simulated Wall's pointer: the sound
    /// (the louder of the songs and the ambient sound), the triggers and the room's colour.
    pub(super) fn listen(&mut self, editor: &Editor, now: Instant) -> LiveSignals {
        let secs = now
            .saturating_duration_since(*self.born.get_or_insert(now))
            .as_secs_f64();
        let own_level = [editor.jukebox.levels(), editor.ambient_sound.levels()]
            .into_iter()
            .flatten()
            .map(|[l, r]| l.max(r))
            .fold(0.0, f32::max);
        let (level, known) = if own_level >= 0.01 {
            (own_level, song_beat(editor, secs))
        } else if let Some(snap) = editor.last_outside.live_ear {
            let known = (snap.known && snap.place.bpm > 0.0).then(|| {
                let period = 60.0 / snap.place.bpm;
                signals::KnownBeat {
                    beat_at: secs - f64::from(snap.beat_phase) * period,
                    bpm: snap.place.bpm as f32,
                    in_bar: (snap.place.beats.max(0.0).floor() as u64 % 4) as u8,
                    beats: snap.place.beats,
                    bar_energy: Some(snap.bar_energy),
                }
            });
            (snap.peak, known)
        } else if let Some(outside_lvl) = editor.last_outside.level {
            (outside_lvl, None)
        } else {
            (own_level, None)
        };
        self.ear.hear(level, secs);
        self.ear.know(known);
        let date = editor.show_hour().date;
        let mut out = LiveSignals {
            clock: Some(ChristmasClock {
                date,
                // The time it really is: an hour held on the wall holds no midnight back.
                seconds: editor.local_hour() * 3600.0,
            }),
            quiet: editor.is_quiet(),
            room_rgb: editor.game.active_lightbar.map(|c| f32::from(c) / 255.0),
            ..LiveSignals::default()
        };
        self.ear.fill(&mut out, secs);
        // Each lamp has its own trigger (with none chosen, Player 1's: see `state::lamps`).
        let lamps = editor.room_lamps();
        self.triggers
            .retain(|id, _| lamps.iter().any(|l| l.id == *id));
        self.shakes
            .retain(|id, _| lamps.iter().any(|l| l.id == *id));
        self.lamps.clear();
        for lamp in lamps {
            let trigger = self.triggers.entry(lamp.id.clone()).or_default();
            trigger.feel(editor.lamp_trigger(&lamp.id, now), secs);
            let (pulse, held) = trigger.now(secs);
            out.trigger_pulse = out.trigger_pulse.max(pulse);
            out.trigger_held = out.trigger_held.max(held);
            let pad = editor.game.pads.find(&lamp.id).map(|p| p.state);
            let accel = pad.filter(|s| s.connected && s.motion).map(|s| s.accel);
            let shaken = self.shakes.entry(lamp.id.clone()).or_default();
            let shake = shaken.feel(accel, secs);
            // Its place, or where its controller points while it has none.
            let Some(place) = lamp.at else {
                continue;
            };
            let standing = Lamp {
                number: u8::try_from(lamp.number.saturating_sub(1)).unwrap_or(u8::MAX),
                rgb: lamp.rgb.map(|c| f32::from(c) / 255.0),
                trigger: pulse,
                held,
                shake,
                ..Lamp::default()
            };
            self.lamps.push((standing, place));
        }
        out
    }

    /// The lamps standing on `projector`'s picture, as they were when the room was last
    /// listened to.
    pub(super) fn lamps_on(&self, projector: &str) -> Lamps {
        let on = |(lamp, place): &(Lamp, ControllerLocation)| {
            let at =
                signals::controller_on(place.projector.as_deref(), place.projector_pos, projector);
            at.map(|pos| Lamp { pos, ..*lamp })
        };
        self.lamps.iter().filter_map(on).collect()
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn an_hour_held_on_the_wall_does_not_hide_the_real_midnight() {
        let mut e = Editor::new(lumap_core::project::demo_project(), None);
        e.fixed_clock_secs = Some(5.0);
        e.hold_hour(Some(20.0));
        assert!((e.show_hour().seconds - 72_000.0).abs() < 1.0, "held");
        let heard = Runtime::default().listen(&e, Instant::now());
        assert!((heard.clock.unwrap().seconds - 5.0).abs() < 0.01);
    }

    #[test]
    fn a_shaken_lamp_gives_one_pulse_and_a_resting_one_none() {
        let mut lamp = Shaken::default();
        let mut most = 0.0f32;
        for i in 0..60 {
            most = most.max(lamp.feel(Some([0.0, 0.0, 1.0]), f64::from(i) / 60.0));
        }
        assert!(most < 1e-6, "resting: {most}");
        let mut told = 0;
        for i in 0..36 {
            // Five swings a second, well over what counts as one.
            let g = if i % 12 < 6 { 2.6 } else { 0.4 };
            let pulse = lamp.feel(Some([0.0, 0.0, g]), 1.0 + f64::from(i) / 60.0);
            told += u32::from(pulse > 0.99);
        }
        assert_eq!(told, 1, "one shake, one pulse");
        assert!(lamp.feel(None, 9.0) < 0.01, "gone, it dies away");
    }

    fn live_snap(
        bpm: f64,
        beat_phase: f32,
        peak: f32,
        bar_energy: f32,
    ) -> lumap_sources::audio::live_ear::LiveEarSnapshot {
        use lumap_sources::audio::live_ear::LiveEarSnapshot;
        LiveEarSnapshot {
            place: lumap_sources::SongPlace { beats: 0.0, bpm },
            known: true,
            peak,
            bar_energy,
            beat_hit: (-f64::from(beat_phase) * (60.0 / bpm) / 0.15).exp() as f32,
            beat_phase,
            ..LiveEarSnapshot::default()
        }
    }

    fn rises(values: &[(f64, f32)]) -> Vec<f64> {
        let (mut low, mut high) = (values[0].1, values[0].1);
        let mut rising = false;
        let mut at = Vec::new();
        for &(secs, v) in values {
            (low, high) = (low.min(v), high.max(v));
            if !rising && v - low >= 0.1 {
                (rising, high) = (true, v);
                at.push(secs);
            } else if rising && high - v >= 0.1 {
                (rising, low) = (false, v);
            }
        }
        at
    }

    #[test]
    fn runtime_listen_never_beats_faster_than_three_a_second_even_at_480_bpm_or_tempo_snap() {
        use std::time::Duration;
        let gap_least = crate::pulse::BEAT_GAP_LEAST;
        let t0 = Instant::now();

        for (name, bpm, snap_every) in [
            ("480 bpm known beat", 480.0_f64, None),
            ("240 bpm known beat", 240.0_f64, None),
            ("tempo snap", 120.0_f64, Some(0.2)),
        ] {
            let mut e = Editor::new(lumap_core::project::demo_project(), None);
            let mut room = Runtime::default();
            let mut beat_at = Vec::new();
            let mut raw_at = Vec::new();
            let mut drives = Vec::new();
            let (mut last_beat, mut last_raw) = (0.0_f32, 0.0_f32);
            let mut phase = 0.0_f64;
            let mut cur_bpm = bpm;
            for k in 0..600u32 {
                let secs = f64::from(k) / 60.0;
                if let Some(every) = snap_every {
                    let prev_slot = ((secs - 1.0 / 60.0).max(0.0) / every).floor() as u32;
                    let slot = (secs / every).floor() as u32;
                    if k > 0 && slot != prev_slot {
                        cur_bpm = if slot.is_multiple_of(2) { 120.0 } else { 210.0 };
                        phase = 0.01;
                    }
                }
                phase = (phase + (1.0 / 60.0) * cur_bpm / 60.0).fract();
                e.last_outside.live_ear = Some(live_snap(cur_bpm, phase as f32, 0.8, 0.7));
                let s = room.listen(&e, t0 + Duration::from_secs_f64(secs));
                if s.beat_pulse > last_beat + 1e-4 {
                    beat_at.push(secs);
                }
                let raw = s.raw_beat(1.0);
                if raw > last_raw + 1e-4 {
                    raw_at.push(secs);
                }
                drives.push((secs, s.audio_drive(1.0)));
                last_beat = s.beat_pulse;
                last_raw = raw;
            }
            assert!(beat_at.len() >= 15, "{name}: only {} beats", beat_at.len());
            for pair in beat_at.windows(2) {
                assert!(
                    pair[1] - pair[0] >= gap_least - 1e-5,
                    "{name}: beats at {:.4} and {:.4} s",
                    pair[0],
                    pair[1]
                );
            }
            for pair in raw_at.windows(2) {
                assert!(
                    pair[1] - pair[0] >= gap_least - 1e-5,
                    "{name}: raw_beat at {:.4} and {:.4} s",
                    pair[0],
                    pair[1]
                );
            }
            for w in rises(&drives).windows(4) {
                assert!(w[3] - w[0] >= 1.0 - 1e-5, "{name}: audio_drive rises {w:?}");
            }
        }
    }

    #[test]
    fn runtime_listen_eases_bar_energy_and_keeps_silence_from_resurrecting_a_beat() {
        use std::time::Duration;
        let t0 = Instant::now();
        let mut e = Editor::new(lumap_core::project::demo_project(), None);
        let mut room = Runtime::default();
        let mut bars = Vec::new();
        for k in 0..1200u32 {
            let secs = f64::from(k) / 60.0;
            // Alternate bar_energy between 0.0 and 1.0 every 3 frames (10 Hz).
            let energy = if (k / 3).is_multiple_of(2) { 1.0 } else { 0.0 };
            let peak = if energy > 0.0 { 0.8 } else { 0.0 };
            e.last_outside.live_ear = Some(live_snap(120.0, 0.5, peak, energy));
            let s = room.listen(&e, t0 + Duration::from_secs_f64(secs));
            bars.push((secs, s.bar_energy));
        }
        for w in rises(&bars).windows(4) {
            assert!(w[3] - w[0] >= 1.0 - 1e-5, "bar_energy rises {w:?}");
        }
        for w in bars.windows(2) {
            assert!((w[1].1 - w[0].1).abs() < 0.05, "bar_energy step {w:?}");
        }

        // Silence extinguishes a dying beat so returning sound does not bring it back.
        let mut e2 = Editor::new(lumap_core::project::demo_project(), None);
        let mut room2 = Runtime::default();
        let mut beat_rises = 0usize;
        let mut was = 0.0_f32;
        for k in 0..120u32 {
            let secs = f64::from(k) / 60.0;
            let phase = (secs * 0.5).fract() as f32;
            let (peak, energy) = if k == 0 || k % 2 == 1 {
                (0.8, 0.7)
            } else {
                (0.0, 0.0)
            };
            e2.last_outside.live_ear = Some(live_snap(30.0, phase, peak, energy));
            let s = room2.listen(&e2, t0 + Duration::from_secs_f64(secs));
            if s.beat_pulse > was + 1e-4 {
                beat_rises += 1;
            }
            was = s.beat_pulse;
        }
        assert_eq!(beat_rises, 1, "one beat only, never resurrected by silence");
    }
}
