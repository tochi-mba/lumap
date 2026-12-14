//! What a widget knows of the world beyond its settings and the time: the music (the beat
//! bus), the track the computer is playing, and how busy the computer is. The Audio scope,
//! the Kinetic lyrics and the System HUD draw from it; every other widget ignores it.

use super::telemetry::HudHistory;
use crate::bands::{Bands, BANDS};
use crate::live_input::now_playing::MediaReading;
use crate::live_input::telemetry::Reading;
use crate::AudioPulse;
use std::time::Instant;

/// Loudness samples kept for the scope (about two and a half seconds at 24 a second).
pub const LEVELS: usize = 64;

/// The track the computer's media session is playing.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TrackInfo {
    /// Its title.
    pub title: String,
    /// Its artist.
    pub artist: String,
    /// Seconds into it when it was read.
    pub position: Option<f64>,
    /// Its length in seconds, when known.
    pub length: Option<f64>,
    /// Whether it is playing (not paused).
    pub playing: bool,
    /// When it was read, so the position can run on between readings.
    pub sampled: Option<Instant>,
}

impl TrackInfo {
    /// The track in a media reading, if one is playing or paused.
    #[must_use]
    pub fn from_reading(reading: &MediaReading) -> Option<Self> {
        let t = reading.track.as_ref()?;
        Some(Self {
            title: t.title.clone(),
            artist: t.artist.clone(),
            position: (t.position_s.is_finite() && t.position_s >= 0.0).then_some(t.position_s),
            length: (t.length_s.is_finite() && t.length_s > 0.0).then_some(t.length_s),
            playing: t.playing,
            sampled: reading.sampled_at,
        })
    }

    /// Seconds into the track now: the position read, run on while it plays.
    #[must_use]
    pub fn now_position(&self) -> Option<f64> {
        let base = self.position?;
        let run = match (self.playing, self.sampled) {
            (true, Some(at)) => at.elapsed().as_secs_f64(),
            _ => 0.0,
        };
        Some(base + run)
    }
}

/// The live inputs a widget is drawn with.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WidgetLive {
    /// What the music is doing this frame.
    pub pulse: AudioPulse,
    /// How loud each frequency band of the music is, as the beat bus last said: `None` while
    /// only a level meter is known (see [`crate::SourceSet::set_audio_bands`]).
    pub heard_bands: Option<Bands>,
    /// The spectrum the scope draws: [`WidgetLive::heard_bands`] with ballistics, quick up
    /// and slower down. `None` while no bands are heard, and the scope draws from the
    /// loudness history instead.
    pub bands: Option<Bands>,
    /// Recent loudness, newest first (at most [`LEVELS`]).
    pub levels: Vec<f32>,
    /// The VU needles, left and right, with their ballistics.
    pub vu: [f32; 2],
    /// The VU peak-hold dots.
    pub peak_hold: [f32; 2],
    /// The track playing, for the vinyl label and the lyrics.
    pub track: Option<TrackInfo>,
    /// The System HUD's readings.
    pub hud: Option<HudHistory>,
}

impl WidgetLive {
    /// A lively moment for gallery previews: a song mid-chorus and a busy computer.
    #[must_use]
    pub fn sample() -> Self {
        let pulse = AudioPulse {
            env: 0.62,
            bass: 0.55,
            beat_phase: 0.1,
            beat_hit: 0.7,
        };
        let levels = (0..LEVELS)
            .map(|i| 0.45 + 0.35 * (i as f32 * 0.7).sin().abs())
            .collect();
        let reading = Reading {
            cpu: Some(34.0),
            memory: Some(58.0),
            gpu: Some(71.0),
            disk: Some(12.0),
            thermal_c: None,
        };
        Self {
            pulse,
            heard_bands: None,
            bands: None,
            levels,
            vu: [0.66, 0.58],
            peak_hold: [0.8, 0.74],
            track: Some(TrackInfo {
                title: "Glass Rooms".into(),
                artist: "REX".into(),
                position: Some(64.0),
                length: Some(212.0),
                playing: true,
                sampled: None,
            }),
            hud: Some(HudHistory::steady(reading, Some(60.0), 30)),
        }
    }

    /// One step of the scope at 24 a second: the loudness joins the history and the VU
    /// needles move towards it, quick up and slow down, the peak dots holding then sinking.
    pub fn step_audio(&mut self) {
        let p = self.pulse.clamped();
        let level = p.env.max(p.bass * 0.8);
        self.levels.insert(0, level);
        self.levels.truncate(LEVELS);
        self.bands = self.heard_bands.map(|heard| {
            let was = self.bands.unwrap_or([0.0; BANDS]);
            std::array::from_fn(|i| {
                let k = if heard[i] > was[i] { 0.6 } else { 0.2 };
                was[i] + (heard[i] - was[i]) * k
            })
        });
        let targets = [p.env, p.env * 0.6 + p.bass * 0.4];
        for (i, target) in targets.into_iter().enumerate() {
            let k = if target > self.vu[i] { 0.45 } else { 0.12 };
            self.vu[i] += (target - self.vu[i]) * k;
            self.peak_hold[i] = if self.vu[i] >= self.peak_hold[i] {
                self.vu[i]
            } else {
                (self.peak_hold[i] - 0.01).max(self.vu[i])
            };
        }
    }
}

/// Counts how often a widget is asked for a frame, per second of the frame clock: the output's
/// frame rate.
#[derive(Debug, Clone, Default)]
pub struct FpsMeter {
    since: Option<f64>,
    count: u32,
    /// The last whole second's count.
    pub fps: Option<f32>,
}

impl FpsMeter {
    /// Counts a frame asked for at frame-clock time `t`.
    pub fn tick(&mut self, t: f64) {
        match self.since {
            Some(s) if t >= s && t - s < 1.0 => self.count += 1,
            Some(s) if t >= s && t - s < 2.0 => {
                self.fps = Some(self.count as f32 / (t - s) as f32);
                self.since = Some(t);
                self.count = 1;
            }
            _ => {
                self.since = Some(t);
                self.count = 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::live_input::now_playing::Track;

    #[test]
    fn the_scope_remembers_loudness_and_the_needles_rise_fast_and_fall_slow() {
        let mut live = WidgetLive {
            pulse: AudioPulse {
                env: 1.0,
                ..AudioPulse::QUIET
            },
            ..WidgetLive::default()
        };
        live.step_audio();
        assert!((live.vu[0] - 0.45).abs() < 1e-6);
        assert!((live.peak_hold[0] - 0.45).abs() < 1e-6);
        live.pulse = AudioPulse::QUIET;
        live.step_audio();
        // Falls by 12 % of the way, the peak dot by 0.01.
        assert!((live.vu[0] - 0.396).abs() < 1e-5, "{}", live.vu[0]);
        assert!((live.peak_hold[0] - 0.44).abs() < 1e-5);
        assert_eq!(live.levels.len(), 2);
        assert!(live.levels[0].abs() < 1e-6 && (live.levels[1] - 1.0).abs() < 1e-6);
        for _ in 0..100 {
            live.step_audio();
        }
        assert_eq!(live.levels.len(), LEVELS);
    }

    #[test]
    fn the_spectrum_rises_fast_falls_slower_and_goes_with_the_bands() {
        let mut live = WidgetLive::default();
        live.step_audio();
        assert!(live.bands.is_none(), "no bands heard: none drawn");
        let mut loud = [0.0; BANDS];
        loud[2] = 1.0;
        live.heard_bands = Some(loud);
        live.step_audio();
        let b = live.bands.unwrap_or_default();
        assert!((b[2] - 0.6).abs() < 1e-6 && b[9].abs() < 1e-6, "{b:?}");
        live.heard_bands = Some([0.0; BANDS]);
        live.step_audio();
        let b = live.bands.unwrap_or_default();
        assert!((b[2] - 0.48).abs() < 1e-6, "{b:?}");
        live.heard_bands = None;
        live.step_audio();
        assert!(live.bands.is_none());
    }

    #[test]
    fn a_track_is_read_from_the_media_session() {
        let reading = MediaReading {
            track: Some(Track {
                title: "Glass Rooms".into(),
                artist: "REX".into(),
                app: "Spotify".into(),
                playing: false,
                position_s: 30.0,
                length_s: 0.0,
                art: None,
            }),
            ..MediaReading::default()
        };
        let t = TrackInfo::from_reading(&reading).unwrap_or_default();
        assert_eq!(t.title, "Glass Rooms");
        assert_eq!(t.length, None, "a live stream has no length");
        assert_eq!(t.now_position(), Some(30.0), "paused: it stays");
        assert!(TrackInfo::from_reading(&MediaReading::default()).is_none());
        assert!(WidgetLive::sample().track.is_some());
    }

    #[test]
    fn the_frame_rate_is_counted_per_second_of_the_clock() {
        let mut m = FpsMeter::default();
        for i in 0..=30 {
            m.tick(f64::from(i) / 30.0);
        }
        // Thirty frames in the first second, counted when the 31st came at 1.0 s.
        let fps = m.fps.unwrap_or(0.0);
        assert!((fps - 30.0).abs() < 1e-3, "{fps}");
        m.tick(0.5);
        assert_eq!(m.count, 1, "a jump back starts again");
    }
}
