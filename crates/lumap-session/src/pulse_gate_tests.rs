//! No beat leaves the pulse sooner than a third of a second after the last, and its bass never
//! steps, whatever is heard and however the sources hand over: lights that follow the music
//! must not pass three flashes a second.

use super::{PulseFollower, BEAT_GAP_LEAST};
use crate::room::signals::KnownBeat;
use crate::state::Editor;
use lumap_sources::audio::live_ear::LiveEarSnapshot;
use lumap_sources::now_playing::OutsideHearing;
use lumap_sources::{AudioPulse, SongPlace};
use std::time::{Duration, Instant};

/// How long each look at the pulse lasts, in seconds.
const SECONDS: u32 = 60;
/// How far off a time counted in frames may be, in seconds.
const CLOCK: f64 = 1e-5;

/// The live ear's beat clock as `LiveEar` runs it: a step every hundredth of a second, its beat
/// hit counted from the step the beat fell on.
struct LiveClock {
    /// Beats a minute, hurrying included.
    bpm: f64,
    phase: f64,
    steps: u32,
    beat_at: Option<f64>,
}

impl LiveClock {
    fn new(bpm: f64) -> Self {
        Self {
            bpm,
            phase: 0.0,
            steps: 0,
            beat_at: None,
        }
    }

    /// Runs on to `secs` and says what the ear hears there, for a song it calls `named` beats a
    /// minute.
    fn hear(&mut self, secs: f64, named: f64) -> OutsideHearing {
        while f64::from(self.steps + 1) / 100.0 <= secs {
            self.steps += 1;
            self.phase += self.bpm / 6000.0;
            if self.phase >= 1.0 {
                self.phase -= 1.0;
                self.beat_at = Some(f64::from(self.steps) / 100.0);
            }
        }
        let time_s = f64::from(self.steps) / 100.0;
        let hit = self
            .beat_at
            .map_or(0.0, |at| (-(time_s - at) / 0.15).exp() as f32);
        live(named, hit, self.phase as f32, 0.7, 0.6)
    }
}

/// What the live ear says, playing at `peak` with this much `bar_energy`.
fn live(bpm: f64, beat_hit: f32, beat_phase: f32, peak: f32, bar_energy: f32) -> OutsideHearing {
    OutsideHearing {
        level: Some(peak),
        live_ear: Some(LiveEarSnapshot {
            place: SongPlace { beats: 0.0, bpm },
            known: true,
            peak,
            bar_energy,
            beat_hit,
            beat_phase,
            ..LiveEarSnapshot::default()
        }),
        ..OutsideHearing::default()
    }
}

/// Every frame of a minute at `rate` frames a second: when it is shown and what the looks are
/// told, `told` asking the follower as the editor does.
fn a_minute(
    rate: u32,
    mut told: impl FnMut(&mut PulseFollower, f64, Instant) -> AudioPulse,
) -> Vec<(f64, AudioPulse)> {
    let mut f = PulseFollower::default();
    let t0 = Instant::now();
    (0..SECONDS * rate)
        .map(|k| {
            let secs = f64::from(k) / f64::from(rate);
            let now = t0 + Duration::from_secs_f64(secs);
            (secs, told(&mut f, secs, now))
        })
        .collect()
}

/// When the beat hit rose: between beats it only ever falls, so any rise at all is a beat.
fn beats(told: &[(f64, AudioPulse)]) -> Vec<f64> {
    told.windows(2)
        .filter(|w| w[1].1.beat_hit > w[0].1.beat_hit + 1e-4)
        .map(|w| w[1].0)
        .collect()
}

/// Asserts that no two beats are closer than the gap, and that there were at least `least`.
fn assert_apart(told: &[(f64, AudioPulse)], least: usize, what: &str) {
    let beats = beats(told);
    assert!(beats.len() >= least, "{what}: only {} beats", beats.len());
    for pair in beats.windows(2) {
        let gap = pair[1] - pair[0];
        assert!(
            gap >= BEAT_GAP_LEAST - CLOCK,
            "{what}: beats at {:.3} and {:.3} s",
            pair[0],
            pair[1]
        );
    }
}

#[test]
fn a_live_ear_that_hurries_never_beats_the_looks_faster_than_three_a_second() {
    // The ear hurries by up to 18 %: 180 beats a minute become 212, one every 0.28 s, and every
    // other one is answered (106 of them); 120 become 142 and every one is.
    for (named, least) in [(180.0, 100), (120.0, 138)] {
        for rate in [60, 30] {
            let mut ear = LiveClock::new(named * 1.18);
            let told = a_minute(rate, |f, secs, now| {
                f.follow_with_live([None, None], &ear.hear(secs, named), None, now)
            });
            assert_apart(&told, least, &format!("{named} a minute, {rate} frames"));
        }
    }
}

#[test]
fn a_live_ear_that_snaps_to_a_new_tempo_never_beats_too_soon() {
    for rate in [60, 30] {
        let mut ear = LiveClock::new(120.0);
        let mut snaps = 0;
        let told = a_minute(rate, |f, secs, now| {
            // Every 1.3 s another tempo, its next beat a moment away.
            if secs >= f64::from(snaps + 1) * 1.3 {
                snaps += 1;
                ear.bpm = if snaps % 2 == 0 { 120.0 } else { 170.0 };
                ear.phase = 0.9;
            }
            let hearing = ear.hear(secs, ear.bpm);
            f.follow_with_live([None, None], &hearing, None, now)
        });
        assert_apart(&told, 90, &format!("{rate} frames"));
    }
}

#[test]
fn a_song_handing_over_to_the_live_ear_and_back_never_beats_too_soon() {
    for rate in [60, 30] {
        let mut ear = LiveClock::new(140.0);
        let told = a_minute(rate, |f, secs, now| {
            let outside = ear.hear(secs, 140.0);
            // lumap's own song at 150 beats a minute for 1.7 s, then other music for 1.7 s.
            if ((secs / 1.7) as u32).is_multiple_of(2) {
                let beats = secs * 2.5;
                let known = KnownBeat {
                    beat_at: beats.floor() / 2.5,
                    bpm: 150.0,
                    in_bar: 0,
                    beats,
                    bar_energy: Some(0.8),
                };
                f.follow_with_live([Some([0.4, 0.4]), None], &outside, Some(known), now)
            } else {
                f.follow_with_live([None, None], &outside, None, now)
            }
        });
        assert_apart(&told, 100, &format!("{rate} frames"));
    }
}

#[test]
fn a_beat_does_not_come_back_with_the_sound() {
    // One beat, and a sound that cuts out and in every other frame while it dies away.
    let told = a_minute(60, |f, secs, now| {
        let frame = (secs * 60.0).round() as u32;
        let hit = (-secs / 0.15).exp() as f32;
        let (peak, bar) = if frame % 2 == 1 {
            (0.7, 0.6)
        } else {
            (0.0, 0.0)
        };
        let hit = if frame == 0 { 0.0 } else { hit };
        f.follow_with_live([None, None], &live(120.0, hit, 0.0, peak, bar), None, now)
    });
    assert_eq!(beats(&told).len(), 1);
}

#[test]
fn a_beat_a_hair_too_soon_on_uneven_frames_is_answered_not_lost() {
    // 174 beats a minute, 0.345 s apart, on frames that come up to 4 ms early or late.
    let mut f = PulseFollower::default();
    let t0 = Instant::now();
    let mut told = Vec::new();
    for k in 0..SECONDS * 60 {
        let early = f64::from((k * 7) % 9) / 1000.0;
        let secs = f64::from(k) / 60.0 + early;
        let now = t0 + Duration::from_secs_f64(secs);
        let beats = secs * 2.9;
        let known = KnownBeat {
            beat_at: beats.floor() / 2.9,
            bpm: 174.0,
            in_bar: 0,
            beats,
            bar_energy: None,
        };
        let pulse = f.follow_with_live(
            [Some([0.4, 0.4]), None],
            &OutsideHearing::default(),
            Some(known),
            now,
        );
        told.push((secs, pulse));
    }
    assert_apart(&told, 170, "uneven frames");
}

#[test]
fn a_show_opened_between_two_beats_keeps_their_distance() {
    let mut old = Editor::new(lumap_core::project::demo_project(), None);
    let mut next = Editor::new(lumap_core::project::demo_project(), None);
    let t0 = Instant::now();
    let hit = |e: &mut Editor, secs: f64, heard: f32| {
        let now = t0 + Duration::from_secs_f64(secs);
        let hearing = live(120.0, heard, 0.0, 0.7, 0.6);
        e.pulse
            .follow_with_live([None, None], &hearing, None, now)
            .beat_hit
    };
    assert!(hit(&mut old, 0.0, 1.0) > 0.99);
    next.adopt_services(&mut old);
    // A beat a tenth of a second after the last show's is too soon; one half a second on is not.
    assert!(hit(&mut next, 0.1, 1.0) < 0.6);
    assert!(hit(&mut next, 0.5, 0.1) < 0.1);
    assert!(hit(&mut next, 0.6, 1.0) > 0.99);
}

/// When a value has risen by a tenth or more, after it has fallen by a tenth or more.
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
fn sound_that_cuts_in_and_out_never_lifts_the_bass_more_than_three_times_a_second() {
    let on = live(120.0, 0.0, 0.0, 0.9, 1.0);
    let off = live(120.0, 0.0, 0.0, 0.0, 0.0);
    for rate in [60, 30] {
        for frames in 1..=20 {
            for own in [false, true] {
                let told = a_minute(rate, |f, secs, now| {
                    let sounds =
                        ((secs * f64::from(rate)).round() as u32 / frames).is_multiple_of(2);
                    if own {
                        let level = sounds.then_some([0.9, 0.9]);
                        f.follow_with_live([level, None], &OutsideHearing::default(), None, now)
                    } else {
                        f.follow_with_live([None, None], if sounds { &on } else { &off }, None, now)
                    }
                });
                let bass: Vec<(f64, f32)> = told.iter().map(|(t, p)| (*t, p.bass)).collect();
                let what = format!("{frames} of {rate} frames on and off, own sound: {own}");
                for w in rises(&bass).windows(4) {
                    assert!(w[3] - w[0] >= 1.0 - CLOCK, "{what}: rises at {w:?}");
                }
                for w in bass.windows(2) {
                    assert!((w[1].1 - w[0].1).abs() < 0.05, "{what}: a step at {w:?}");
                }
            }
        }
    }
}

#[test]
fn the_bass_still_reaches_what_is_heard_and_dies_away_to_nothing() {
    let on = live(120.0, 0.0, 0.0, 0.9, 1.0);
    let told = a_minute(60, |f, secs, now| {
        if secs < 10.0 {
            f.follow_with_live([None, None], &on, None, now)
        } else {
            f.follow_with_live([None, None], &OutsideHearing::default(), None, now)
        }
    });
    assert!(told[60 * 4].1.bass > 0.98, "{:?}", told[60 * 4]);
    // The sound has just stopped: the bass is all that is left, and it is on its way down.
    let stopped = told[60 * 10 + 1].1;
    assert!(stopped.bass > 0.9, "{stopped:?}");
    assert_eq!((stopped.env, stopped.beat_hit), (0.0, 0.0));
    assert!(told[60 * 16].1.is_quiet(), "{:?}", told[60 * 16]);
}
