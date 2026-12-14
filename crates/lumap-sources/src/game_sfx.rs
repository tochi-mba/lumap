//! Synthesized retro 8-bit/arcade sound effects for built-in Room Breaker.
//!
//! Each [`ArcadeSfx`] variant is synthesized in pure Rust as a tiny mono 16-bit PCM WAV clip,
//! cached lazily in a temp folder, and dispatched asynchronously through [`AudioOut`] with a
//! per-event debounce and bounded voice polyphony so gameplay stays locked at 60 fps. The
//! player has its own volume and mute, apart from the show's sound, and takes its folder of
//! clips away with it when it is dropped.

use crate::audio::mixer::MixedAudioOut;
use crate::audio::player::{AudioOut, Ffplay, Play, Voice};
use lumap_core::arcade::ArcadeSfx;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

const SAMPLE_RATE: u32 = 22_050;
const DEBOUNCE: Duration = Duration::from_millis(35);
const MAX_VOICES: usize = 4;
/// How loud the sound effects play when nobody has set a volume.
pub const DEFAULT_SFX_VOLUME: f64 = 0.72;

#[derive(Clone, Copy)]
enum WaveShape {
    Square,
    Triangle,
}

#[derive(Clone, Copy)]
struct ToneSeg {
    f0: f32,
    f1: f32,
    dur_ms: u32,
    shape: WaveShape,
    amp: f32,
}

#[allow(clippy::too_many_lines)]
fn recipe(sfx: ArcadeSfx) -> &'static [ToneSeg] {
    match sfx {
        ArcadeSfx::PaddleBounce => &[ToneSeg {
            f0: 440.0,
            f1: 660.0,
            dur_ms: 55,
            shape: WaveShape::Triangle,
            amp: 0.55,
        }],
        ArcadeSfx::BrickBreak => &[
            ToneSeg {
                f0: 780.0,
                f1: 310.0,
                dur_ms: 65,
                shape: WaveShape::Square,
                amp: 0.45,
            },
            ToneSeg {
                f0: 520.0,
                f1: 220.0,
                dur_ms: 45,
                shape: WaveShape::Square,
                amp: 0.35,
            },
        ],
        ArcadeSfx::PortalWarp => &[
            ToneSeg {
                f0: 360.0,
                f1: 1120.0,
                dur_ms: 140,
                shape: WaveShape::Triangle,
                amp: 0.50,
            },
            ToneSeg {
                f0: 1120.0,
                f1: 720.0,
                dur_ms: 80,
                shape: WaveShape::Triangle,
                amp: 0.35,
            },
        ],
        ArcadeSfx::DoorUnlock => &[
            ToneSeg {
                f0: 523.25,
                f1: 523.25,
                dur_ms: 65,
                shape: WaveShape::Square,
                amp: 0.45,
            },
            ToneSeg {
                f0: 659.25,
                f1: 659.25,
                dur_ms: 65,
                shape: WaveShape::Square,
                amp: 0.45,
            },
            ToneSeg {
                f0: 783.99,
                f1: 1046.5,
                dur_ms: 110,
                shape: WaveShape::Square,
                amp: 0.48,
            },
        ],
        ArcadeSfx::DoorBreach => &[
            ToneSeg {
                f0: 392.0,
                f1: 784.0,
                dur_ms: 100,
                shape: WaveShape::Square,
                amp: 0.50,
            },
            ToneSeg {
                f0: 784.0,
                f1: 1318.5,
                dur_ms: 140,
                shape: WaveShape::Square,
                amp: 0.45,
            },
        ],
        ArcadeSfx::WaveClear => &[
            ToneSeg {
                f0: 523.25,
                f1: 523.25,
                dur_ms: 70,
                shape: WaveShape::Triangle,
                amp: 0.52,
            },
            ToneSeg {
                f0: 659.25,
                f1: 659.25,
                dur_ms: 70,
                shape: WaveShape::Triangle,
                amp: 0.52,
            },
            ToneSeg {
                f0: 1046.5,
                f1: 1046.5,
                dur_ms: 120,
                shape: WaveShape::Triangle,
                amp: 0.55,
            },
        ],
        ArcadeSfx::LifeLost => &[
            ToneSeg {
                f0: 360.0,
                f1: 170.0,
                dur_ms: 130,
                shape: WaveShape::Square,
                amp: 0.48,
            },
            ToneSeg {
                f0: 170.0,
                f1: 85.0,
                dur_ms: 130,
                shape: WaveShape::Square,
                amp: 0.45,
            },
        ],
        ArcadeSfx::PowerUp => &[
            ToneSeg {
                f0: 587.33,
                f1: 880.0,
                dur_ms: 70,
                shape: WaveShape::Triangle,
                amp: 0.55,
            },
            ToneSeg {
                f0: 880.0,
                f1: 1174.66,
                dur_ms: 90,
                shape: WaveShape::Triangle,
                amp: 0.50,
            },
        ],
    }
}

fn clip_duration_secs(sfx: ArcadeSfx) -> f64 {
    let ms: u32 = recipe(sfx).iter().map(|s| s.dur_ms).sum();
    f64::from(ms) / 1000.0
}

fn clip_filename(sfx: ArcadeSfx) -> &'static str {
    match sfx {
        ArcadeSfx::PaddleBounce => "paddle_bounce.wav",
        ArcadeSfx::BrickBreak => "brick_break.wav",
        ArcadeSfx::PortalWarp => "portal_warp.wav",
        ArcadeSfx::DoorUnlock => "door_unlock.wav",
        ArcadeSfx::DoorBreach => "door_breach.wav",
        ArcadeSfx::WaveClear => "wave_clear.wav",
        ArcadeSfx::LifeLost => "life_lost.wav",
        ArcadeSfx::PowerUp => "power_up.wav",
    }
}

/// Synthesizes a mono 16-bit PCM WAV clip (`22_050` Hz) for `sfx`.
#[must_use]
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub fn synth_wav(sfx: ArcadeSfx) -> Vec<u8> {
    let segs = recipe(sfx);
    let mut samples: Vec<i16> = Vec::new();
    let mut phase = 0.0_f32;

    for seg in segs {
        let count = ((u64::from(seg.dur_ms) * u64::from(SAMPLE_RATE)) / 1000).max(1) as usize;
        for i in 0..count {
            let t = i as f32 / count as f32;
            let freq = seg.f0 + (seg.f1 - seg.f0) * t;
            phase = (phase + freq / SAMPLE_RATE as f32).fract();
            let raw = match seg.shape {
                WaveShape::Square => {
                    if phase < 0.5 {
                        1.0
                    } else {
                        -1.0
                    }
                }
                WaveShape::Triangle => 1.0 - 4.0 * (phase - 0.5).abs(),
            };
            // Smooth 8 ms attack / decay envelope prevents clicks between segments or clip ends.
            let attack = (i as f32 / 80.0).min(1.0);
            let release = ((count.saturating_sub(i)) as f32 / 140.0).min(1.0);
            let sample = (raw * seg.amp * attack * release * f32::from(i16::MAX))
                .clamp(f32::from(i16::MIN), f32::from(i16::MAX)) as i16;
            samples.push(sample);
        }
    }

    let data_bytes = (samples.len() * 2) as u32;
    let riff_bytes = 36 + data_bytes;
    let mut wav = Vec::with_capacity(44 + data_bytes as usize);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&riff_bytes.to_le_bytes());
    wav.extend_from_slice(b"WAVE");
    wav.extend_from_slice(b"fmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes()); // PCM
    wav.extend_from_slice(&1u16.to_le_bytes()); // mono
    wav.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    wav.extend_from_slice(&(SAMPLE_RATE * 2).to_le_bytes()); // byte rate
    wav.extend_from_slice(&2u16.to_le_bytes()); // block align
    wav.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_bytes.to_le_bytes());
    for s in samples {
        wav.extend_from_slice(&s.to_le_bytes());
    }
    wav
}

/// Non-blocking player for synthesized Room Breaker sound effects.
pub struct GameSfxPlayer {
    out: Arc<dyn AudioOut>,
    cache_dir: PathBuf,
    clips: HashMap<ArcadeSfx, PathBuf>,
    last_played: HashMap<ArcadeSfx, Instant>,
    voices: Vec<Box<dyn Voice>>,
    /// How loud a new effect starts, 0 to 1.
    volume: f64,
    /// Whether the effects are switched off (blackout mutes them as well).
    muted: bool,
}

impl Drop for GameSfxPlayer {
    /// Stops what is still sounding and removes the clips written to the temp folder, so a
    /// session leaves nothing behind in it. Removing is best effort: a clip a player still
    /// holds open on Windows stays until the next start, which writes the same names again.
    fn drop(&mut self) {
        self.voices.clear();
        for path in self.clips.values() {
            let _ = std::fs::remove_file(path);
        }
        let _ = std::fs::remove_dir(&self.cache_dir);
    }
}

impl Default for GameSfxPlayer {
    fn default() -> Self {
        let out: Arc<dyn AudioOut> = if cfg!(test) {
            Arc::new(Ffplay)
        } else {
            let mixed = MixedAudioOut::open_system();
            if mixed.available() {
                Arc::new(mixed)
            } else {
                Arc::new(Ffplay)
            }
        };
        Self::new(
            out,
            std::env::temp_dir().join(format!("lumap-game-sfx-{}", std::process::id())),
        )
    }
}

impl GameSfxPlayer {
    /// Creates an SFX player backed by `out` and caching generated WAV files in `cache_dir`.
    pub fn new(out: Arc<dyn AudioOut>, cache_dir: PathBuf) -> Self {
        Self {
            out,
            cache_dir,
            clips: HashMap::new(),
            last_played: HashMap::new(),
            voices: Vec::new(),
            volume: DEFAULT_SFX_VOLUME,
            muted: false,
        }
    }

    /// Sets how loud effects play from now on, 0 to 1 (anything else is held to that range;
    /// a value that is no number leaves the volume as it was). Effects already sounding keep
    /// theirs: they last a fraction of a second.
    pub fn set_volume(&mut self, volume: f64) {
        if volume.is_finite() {
            self.volume = volume.clamp(0.0, 1.0);
        }
    }

    /// How loud effects play, 0 to 1.
    #[must_use]
    pub fn volume(&self) -> f64 {
        self.volume
    }

    /// Switches the effects off or on. Switching them off silences what is sounding now.
    pub fn set_muted(&mut self, muted: bool) {
        self.muted = muted;
        if muted {
            self.voices.clear();
        }
    }

    /// Whether the effects are switched off.
    #[must_use]
    pub fn muted(&self) -> bool {
        self.muted
    }

    /// The folder the synthesized clips are written to.
    #[must_use]
    pub fn cache_dir(&self) -> &std::path::Path {
        &self.cache_dir
    }

    /// Drops finished voices without starting any new ones.
    pub fn reap(&mut self) {
        self.voices.retain_mut(|v| !v.finished());
    }

    /// Plays `events` through the audio backend, honouring `muted` (the blackout), the player's
    /// own mute, a volume of nothing, 35 ms per-variant debounce, and max 4 concurrent voices.
    pub fn play_all(&mut self, events: &[ArcadeSfx], muted: bool, now: Instant) {
        if muted || self.muted || self.volume <= 0.0 {
            self.voices.clear();
            return;
        }
        self.reap();
        if events.is_empty() || !self.out.available() {
            return;
        }
        for &sfx in events {
            if self
                .last_played
                .get(&sfx)
                .is_some_and(|prev| now.saturating_duration_since(*prev) < DEBOUNCE)
            {
                continue;
            }
            let Some(path) = self.ensure_clip(sfx) else {
                continue;
            };
            while self.voices.len() >= MAX_VOICES {
                self.voices.remove(0);
            }
            let play = Play {
                from: 0.0,
                end: clip_duration_secs(sfx),
                fade_in: 0.0,
                fade_out: 0.0,
                looping: false,
                volume: self.volume,
            };
            if let Ok(voice) = self.out.start(&path, &play) {
                self.voices.push(voice);
                self.last_played.insert(sfx, now);
            }
        }
    }

    fn ensure_clip(&mut self, sfx: ArcadeSfx) -> Option<PathBuf> {
        if let Some(p) = self.clips.get(&sfx) {
            if p.exists() {
                return Some(p.clone());
            }
        }
        std::fs::create_dir_all(&self.cache_dir).ok()?;
        let path = self.cache_dir.join(clip_filename(sfx));
        if !path.exists() {
            std::fs::write(&path, synth_wav(sfx)).ok()?;
        }
        self.clips.insert(sfx, path.clone());
        Some(path)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::audio::player::FakeOut;

    #[test]
    fn synth_wav_produces_valid_mono_pcm_headers_for_all_variants() {
        for sfx in ArcadeSfx::ALL {
            let wav = synth_wav(sfx);
            assert!(wav.len() > 44, "{sfx:?} too short");
            assert_eq!(&wav[0..4], b"RIFF");
            assert_eq!(&wav[8..12], b"WAVE");
            assert_eq!(&wav[12..16], b"fmt ");
            assert_eq!(&wav[36..40], b"data");
            let riff_size = u32::from_le_bytes(wav[4..8].try_into().unwrap()) as usize;
            let data_size = u32::from_le_bytes(wav[40..44].try_into().unwrap()) as usize;
            assert_eq!(riff_size + 8, wav.len());
            assert_eq!(44 + data_size, wav.len());
            assert!(
                wav[44..].chunks_exact(2).any(|c| c != [0, 0]),
                "{sfx:?} silent"
            );
        }
    }

    #[test]
    fn player_debounces_caps_voices_and_honors_blackout_mute() {
        let dir = std::env::temp_dir().join(format!("lumap-sfx-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let fake = Arc::new(FakeOut::new(0.0));
        let mut player = GameSfxPlayer::new(fake.clone(), dir.clone());
        let t0 = Instant::now();

        // Duplicate same-variant burst within 35 ms debounces to a single play.
        player.play_all(
            &[ArcadeSfx::PaddleBounce, ArcadeSfx::PaddleBounce],
            false,
            t0,
        );
        assert_eq!(fake.started().len(), 1);
        assert!(fake.started()[0].path.exists());

        // Advancing past DEBOUNCE lets the variant trigger again; capping voices at MAX_VOICES drops old ones.
        let t1 = t0 + Duration::from_millis(50);
        player.play_all(
            &[
                ArcadeSfx::BrickBreak,
                ArcadeSfx::PortalWarp,
                ArcadeSfx::DoorUnlock,
                ArcadeSfx::PowerUp,
                ArcadeSfx::WaveClear,
            ],
            false,
            t1,
        );
        assert_eq!(fake.started().len(), 6);
        assert_eq!(player.voices.len(), MAX_VOICES);
        assert_eq!(fake.stopped(), 2);

        // Muting / blackout stops playing voices immediately and starts nothing new.
        player.play_all(&[ArcadeSfx::LifeLost], true, t1 + Duration::from_millis(50));
        assert_eq!(fake.started().len(), 6);
        assert_eq!(player.voices.len(), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_players_own_mute_and_volume_decide_what_sounds_and_how_loud() {
        let dir = std::env::temp_dir().join(format!("lumap-sfx-mute-{}", std::process::id()));
        let fake = Arc::new(FakeOut::new(0.0));
        let mut player = GameSfxPlayer::new(fake.clone(), dir.clone());
        let t0 = Instant::now();
        assert!((player.volume() - DEFAULT_SFX_VOLUME).abs() < 1e-9);
        assert!(!player.muted());

        player.set_volume(0.25);
        player.play_all(&[ArcadeSfx::BrickBreak], false, t0);
        assert_eq!(fake.started().len(), 1);
        assert!((fake.started()[0].play.volume - 0.25).abs() < 1e-9);

        // Muted: what sounds stops, and nothing new starts, blackout or not.
        player.set_muted(true);
        assert!(player.muted());
        assert_eq!(player.voices.len(), 0);
        player.play_all(&[ArcadeSfx::PowerUp], false, t0 + Duration::from_secs(1));
        assert_eq!(fake.started().len(), 1);
        player.set_muted(false);
        player.play_all(&[ArcadeSfx::PowerUp], false, t0 + Duration::from_secs(2));
        assert_eq!(fake.started().len(), 2);

        // A volume of nothing is silence too; out of range is held, no number is ignored.
        player.set_volume(0.0);
        player.play_all(&[ArcadeSfx::WaveClear], false, t0 + Duration::from_secs(3));
        assert_eq!(fake.started().len(), 2);
        player.set_volume(4.0);
        assert!((player.volume() - 1.0).abs() < 1e-9);
        player.set_volume(f64::NAN);
        assert!((player.volume() - 1.0).abs() < 1e-9);
        player.set_volume(-1.0);
        assert!(player.volume().abs() < 1e-9);
        drop(player);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn dropping_the_player_takes_its_clips_out_of_the_temp_folder() {
        let dir = std::env::temp_dir().join(format!("lumap-sfx-drop-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let fake = Arc::new(FakeOut::new(0.0));
        let mut player = GameSfxPlayer::new(fake.clone(), dir.clone());
        player.play_all(
            &[ArcadeSfx::PaddleBounce, ArcadeSfx::LifeLost],
            false,
            Instant::now(),
        );
        let clips: Vec<PathBuf> = fake.started().iter().map(|s| s.path.clone()).collect();
        assert_eq!(clips.len(), 2);
        assert!(clips.iter().all(|c| c.exists()));
        assert_eq!(player.cache_dir(), dir.as_path());

        drop(player);
        assert!(clips.iter().all(|c| !c.exists()), "no clip is left behind");
        assert!(!dir.exists(), "nor the folder they were in");
        assert_eq!(fake.stopped(), 2, "and what was sounding stopped");

        // A player that never played leaves nothing to clean and does not fail.
        drop(GameSfxPlayer::new(fake, dir.clone()));
        assert!(!dir.exists());
    }
}
