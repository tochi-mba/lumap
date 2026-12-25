//! Synthesized retro 8-bit/arcade sound effects for built-in Room Breaker.
//!
//! Each [`ArcadeSfx`] variant is synthesized in pure Rust as a tiny mono 16-bit PCM WAV clip,
//! cached lazily in a temp folder, and dispatched asynchronously through [`AudioOut`] with a
//! per-event debounce and bounded voice polyphony so gameplay stays locked at 60 fps. The
//! player has its own volume and mute, apart from the show's sound, and takes its folder of
//! clips away with it when it is dropped. The effects play on the room's speakers or, chosen
//! with [`SfxRoute::Controller`], on the speaker of a controller plugged in by USB.

use crate::audio::mixer::{MixedAudioOut, PcmClip, SAMPLE_RATE as MIXER_RATE};
use crate::audio::player::{controller_speaker, AudioOut, Ffplay, Play, Voice};
use lumap_core::arcade::{ArcadeSfx, GameSound};
use lumap_core::room_sound::{place_on_wall, Place};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};

mod trouble;

const SAMPLE_RATE: u32 = 22_050;
const DEBOUNCE: Duration = Duration::from_millis(35);
const MAX_VOICES: usize = 12;
/// How much higher each player's effects are: steps of the scale Echo the Room's notes are in,
/// so any two sound well together.
const VOICES: [f32; 8] = [1.0, 1.125, 1.25, 1.5, 5.0 / 3.0, 0.75, 5.0 / 6.0, 2.0];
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

/// One of Echo the Room's notes: a steady tone, long enough to hear its pitch.
const fn note(hz: f32) -> [ToneSeg; 1] {
    [ToneSeg {
        f0: hz,
        f1: hz,
        dur_ms: 240,
        shape: WaveShape::Triangle,
        amp: 0.6,
    }]
}

/// Echo the Room's six notes: C, D, E, G, A and C, which sound well in any order.
static NOTES: [[ToneSeg; 1]; 6] = [
    note(261.63),
    note(293.66),
    note(329.63),
    note(392.0),
    note(440.0),
    note(523.25),
];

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
        ArcadeSfx::Tick => &[ToneSeg {
            f0: 1400.0,
            f1: 1000.0,
            dur_ms: 28,
            shape: WaveShape::Triangle,
            amp: 0.3,
        }],
        ArcadeSfx::Pulse => &[ToneSeg {
            f0: 130.81,
            f1: 98.0,
            dur_ms: 90,
            shape: WaveShape::Triangle,
            amp: 0.7,
        }],
        ArcadeSfx::Start => &[
            ToneSeg {
                f0: 392.0,
                f1: 392.0,
                dur_ms: 110,
                shape: WaveShape::Triangle,
                amp: 0.5,
            },
            ToneSeg {
                f0: 392.0,
                f1: 392.0,
                dur_ms: 110,
                shape: WaveShape::Triangle,
                amp: 0.5,
            },
            ToneSeg {
                f0: 783.99,
                f1: 783.99,
                dur_ms: 200,
                shape: WaveShape::Triangle,
                amp: 0.55,
            },
        ],
        // It begins with a rest, so it follows the sound of the end.
        ArcadeSfx::Winner => &[
            ToneSeg {
                f0: 523.25,
                f1: 523.25,
                dur_ms: 300,
                shape: WaveShape::Triangle,
                amp: 0.0,
            },
            ToneSeg {
                f0: 523.25,
                f1: 523.25,
                dur_ms: 100,
                shape: WaveShape::Triangle,
                amp: 0.5,
            },
            ToneSeg {
                f0: 659.25,
                f1: 659.25,
                dur_ms: 100,
                shape: WaveShape::Triangle,
                amp: 0.5,
            },
            ToneSeg {
                f0: 783.99,
                f1: 783.99,
                dur_ms: 100,
                shape: WaveShape::Triangle,
                amp: 0.5,
            },
            ToneSeg {
                f0: 1046.5,
                f1: 1046.5,
                dur_ms: 300,
                shape: WaveShape::Triangle,
                amp: 0.5,
            },
        ],
        ArcadeSfx::Echo1 => &NOTES[0],
        ArcadeSfx::Echo2 => &NOTES[1],
        ArcadeSfx::Echo3 => &NOTES[2],
        ArcadeSfx::Echo4 => &NOTES[3],
        ArcadeSfx::Echo5 => &NOTES[4],
        ArcadeSfx::Echo6 => &NOTES[5],
    }
}

fn clip_duration_secs(sfx: ArcadeSfx) -> f64 {
    let ms: u32 = recipe(sfx).iter().map(|s| s.dur_ms).sum();
    f64::from(ms) / 1000.0
}

/// The voice a sound is played in: its player's, when it is an effect of the play. A note, a
/// beat and a tune are the same for everybody.
fn voice_of(sound: &GameSound) -> usize {
    let own = matches!(
        sound.sfx,
        ArcadeSfx::PaddleBounce | ArcadeSfx::BrickBreak | ArcadeSfx::LifeLost | ArcadeSfx::PowerUp
    );
    sound.player.filter(|_| own).map_or(0, |p| p % VOICES.len())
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
        ArcadeSfx::Tick => "tick.wav",
        ArcadeSfx::Pulse => "pulse.wav",
        ArcadeSfx::Start => "start.wav",
        ArcadeSfx::Winner => "winner.wav",
        ArcadeSfx::Echo1 => "echo_1.wav",
        ArcadeSfx::Echo2 => "echo_2.wav",
        ArcadeSfx::Echo3 => "echo_3.wav",
        ArcadeSfx::Echo4 => "echo_4.wav",
        ArcadeSfx::Echo5 => "echo_5.wav",
        ArcadeSfx::Echo6 => "echo_6.wav",
    }
}

/// Synthesizes a mono 16-bit PCM WAV clip (`22_050` Hz) for `sfx`.
#[must_use]
pub fn synth_wav(sfx: ArcadeSfx) -> Vec<u8> {
    synth_in_voice(sfx, 0)
}

/// Synthesizes mono `f32` samples in `-1..=1` for `sfx` in `voice` at `sample_rate`.
fn synth_samples(sfx: ArcadeSfx, voice: usize, sample_rate: u32) -> Vec<f32> {
    let higher = VOICES[voice % VOICES.len()];
    let segs = recipe(sfx);
    let mut samples = Vec::new();
    let mut phase = 0.0_f32;
    let sr_f = f32::from(u16::try_from(sample_rate).unwrap_or(u16::MAX));
    let attack_len = (sr_f * 0.0036).max(1.0);
    let release_len = (sr_f * 0.0063).max(1.0);

    for seg in segs {
        let count = ((u64::from(seg.dur_ms) * u64::from(sample_rate)) / 1000).max(1) as usize;
        for i in 0..count {
            let t = i as f32 / count as f32;
            let freq = (seg.f0 + (seg.f1 - seg.f0) * t) * higher;
            phase = (phase + freq / sample_rate as f32).fract();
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
            let attack = (i as f32 / attack_len).min(1.0);
            let release = ((count.saturating_sub(i)) as f32 / release_len).min(1.0);
            samples.push((raw * seg.amp * attack * release).clamp(-1.0, 1.0));
        }
    }
    samples
}

/// Synthesizes a `48 kHz` [`PcmClip`] for `sfx` in `voice` for direct mixer playback.
#[must_use]
pub fn synth_clip(sfx: ArcadeSfx, voice: usize) -> PcmClip {
    PcmClip::from_mono(&synth_samples(sfx, voice, MIXER_RATE))
}

/// As [`synth_wav`], in the voice of a player: `voice` is a place in [`VOICES`].
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn synth_in_voice(sfx: ArcadeSfx, voice: usize) -> Vec<u8> {
    let samples: Vec<i16> = synth_samples(sfx, voice, SAMPLE_RATE)
        .into_iter()
        .map(|s| (s * f32::from(i16::MAX)).clamp(f32::from(i16::MIN), f32::from(i16::MAX)) as i16)
        .collect();

    let data_bytes = (samples.len() * 2) as u32;
    let riff_bytes = 36 + data_bytes;
    let mut wav = Vec::with_capacity(44 + data_bytes as usize);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&riff_bytes.to_le_bytes());
    wav.extend_from_slice(b"WAVE");
    wav.extend_from_slice(b"fmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    wav.extend_from_slice(&(SAMPLE_RATE * 2).to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_bytes.to_le_bytes());
    for s in samples {
        wav.extend_from_slice(&s.to_le_bytes());
    }
    wav
}

/// Where the built-in games' sound effects play.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SfxRoute {
    /// The default output, with the show's sound: the room's speakers.
    #[default]
    RoomSpeakers,
    /// The speaker in the controller. Only a pad plugged in by USB has one Windows can play
    /// on; over Bluetooth, or with no pad, the effects stay on the room speakers.
    Controller,
}

impl SfxRoute {
    /// Every route, in the order a menu shows them.
    pub const ALL: [Self; 2] = [Self::RoomSpeakers, Self::Controller];

    /// The route's name in a menu.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::RoomSpeakers => "Room speakers",
            Self::Controller => "Controller (USB only)",
        }
    }
}

/// Non-blocking player for synthesized Room Breaker sound effects.
pub struct GameSfxPlayer {
    out: Arc<dyn AudioOut>,
    mixed: Option<Arc<MixedAudioOut>>,
    /// The player that lists the outputs and plays on a chosen one (ffplay for real).
    devices: Arc<dyn AudioOut>,
    route: SfxRoute,
    /// The controller's speaker and a player on it, once a lookup found one.
    pad_out: Option<(String, Arc<dyn AudioOut>)>,
    /// The outputs a lookup on its thread is listing, while it does.
    lookup: Option<Receiver<Vec<String>>>,
    cache_dir: PathBuf,
    /// The clips written so far, by effect and voice.
    clips: HashMap<(ArcadeSfx, usize), PathBuf>,
    /// In-memory 48 kHz clips for direct spatial mixer playback.
    pcm_clips: HashMap<(ArcadeSfx, usize), PcmClip>,
    /// When each player's effect last played.
    last_played: HashMap<(ArcadeSfx, Option<usize>), Instant>,
    voices: Vec<Box<dyn Voice>>,
    /// How loud a new effect starts, 0 to 1.
    volume: f64,
    /// Whether the effects are switched off (blackout mutes them as well).
    muted: bool,
}

impl Drop for GameSfxPlayer {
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
        let dir = std::env::temp_dir().join(format!("lumap-game-sfx-{}", std::process::id()));
        if !cfg!(test) {
            let mixed = MixedAudioOut::open_system();
            if mixed.available() {
                return Self::new_mixed(Arc::new(mixed), dir).with_device_player(Arc::new(Ffplay));
            }
        }
        Self::new(Arc::new(Ffplay), dir).with_device_player(Arc::new(Ffplay))
    }
}

impl GameSfxPlayer {
    /// Creates an SFX player backed by `out` and caching generated WAV files in `cache_dir`.
    pub fn new(out: Arc<dyn AudioOut>, cache_dir: PathBuf) -> Self {
        Self {
            devices: Arc::clone(&out),
            out,
            mixed: None,
            route: SfxRoute::RoomSpeakers,
            pad_out: None,
            lookup: None,
            cache_dir,
            clips: HashMap::new(),
            pcm_clips: HashMap::new(),
            last_played: HashMap::new(),
            voices: Vec::new(),
            volume: DEFAULT_SFX_VOLUME,
            muted: false,
        }
    }

    /// Creates an SFX player backed directly by [`MixedAudioOut`] for zero-disk spatial
    /// playback on the room's speakers.
    pub fn new_mixed(mixed: Arc<MixedAudioOut>, cache_dir: PathBuf) -> Self {
        let out: Arc<dyn AudioOut> = Arc::clone(&mixed) as Arc<dyn AudioOut>;
        let mut s = Self::new(out, cache_dir);
        s.mixed = Some(mixed);
        s
    }

    /// Lists the outputs and plays on a chosen one through `devices` instead of the player
    /// effects normally play through (lumap's own mixer cannot choose an output; ffplay can).
    #[must_use]
    pub fn with_device_player(mut self, devices: Arc<dyn AudioOut>) -> Self {
        self.devices = devices;
        self
    }

    /// Chooses where effects play. Choosing the controller looks for its speaker again on a
    /// thread (a pad may have been plugged in since); until one is found they play on the room
    /// speakers. What is sounding stops when the route changes.
    pub fn set_route(&mut self, route: SfxRoute) {
        if route == self.route {
            return;
        }
        self.route = route;
        self.voices.clear();
        self.pad_out = None;
        self.lookup = None;
        if route == SfxRoute::Controller {
            let devices = Arc::clone(&self.devices);
            let (tx, rx) = std::sync::mpsc::channel();
            let spawned = std::thread::Builder::new()
                .name("lumap-sfx-outputs".into())
                .spawn(move || {
                    let _ = tx.send(devices.output_devices());
                });
            if spawned.is_ok() {
                self.lookup = Some(rx);
            }
        }
    }

    /// Where effects are to play.
    #[must_use]
    pub fn route(&self) -> SfxRoute {
        self.route
    }

    /// The controller speaker the effects play on, when the route is the controller and one
    /// was found.
    #[must_use]
    pub fn controller_device(&self) -> Option<&str> {
        self.pad_out.as_ref().map(|(name, _)| name.as_str())
    }

    /// Takes in what the lookup of the outputs found, once it has answered.
    pub fn poll_outputs(&mut self) {
        let Some(rx) = &self.lookup else {
            return;
        };
        match rx.try_recv() {
            Ok(names) => {
                self.lookup = None;
                self.pad_out = controller_speaker(&names).and_then(|name| {
                    let out = self.devices.on_device(name)?;
                    Some((name.to_string(), out))
                });
            }
            Err(TryRecvError::Disconnected) => self.lookup = None,
            Err(TryRecvError::Empty) => {}
        }
    }

    /// A line on where the effects play, for the controller route: still looking, the
    /// controller's speaker, or none found and why. `None` on the room speakers.
    #[must_use]
    pub fn route_note(&self) -> Option<String> {
        if self.route == SfxRoute::RoomSpeakers {
            return None;
        }
        Some(match (&self.lookup, self.controller_device()) {
            (Some(_), _) => "Looking for the controller's speaker...".to_string(),
            (None, Some(name)) => format!("Game sounds play on {name}"),
            (None, None) => "No controller speaker found: plug the pad in by USB (over Bluetooth \
                             it has none Windows can play on). Game sounds stay on the room \
                             speakers."
                .to_string(),
        })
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
    /// own mute and a volume of nothing. The same effect of the same player within 35 ms plays
    /// once, and no more than 12 sound together.
    pub fn play_all<S>(&mut self, events: &[S], muted: bool, now: Instant)
    where
        S: Copy + Into<GameSound>,
    {
        self.poll_outputs();
        if muted || self.muted || self.volume <= 0.0 {
            self.voices.clear();
            return;
        }
        self.reap();
        let on_pad = matches!((&self.pad_out, self.route), (Some(_), SfxRoute::Controller));
        let out = match (&self.pad_out, self.route) {
            (Some((_, pad)), SfxRoute::Controller) => Arc::clone(pad),
            _ => Arc::clone(&self.out),
        };
        if events.is_empty() || !out.available() {
            return;
        }
        for &event in events {
            let sound: GameSound = event.into();
            let (sfx, whose) = (sound.sfx, (sound.sfx, sound.player));
            if self
                .last_played
                .get(&whose)
                .is_some_and(|prev| now.saturating_duration_since(*prev) < DEBOUNCE)
            {
                continue;
            }
            let place = sound_place(&sound);
            let gain = self.volume * f64::from(sound.loud.clamp(0.0, 1.0));
            let voice_idx = voice_of(&sound);
            if !on_pad {
                if let Some(mixed) = self.mixed.as_ref().map(Arc::clone) {
                    let clip = self
                        .pcm_clips
                        .entry((sfx, voice_idx))
                        .or_insert_with(|| synth_clip(sfx, voice_idx))
                        .clone();
                    mixed.play_placed_clip(&clip, place, gain as f32);
                    self.last_played.insert(whose, now);
                    continue;
                }
            }
            let Some(path) = self.ensure_clip(sfx, voice_idx) else {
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
                volume: gain,
            };
            if let Ok(mut voice) = out.start(&path, &play) {
                let _ = voice.set_place(place);
                self.voices.push(voice);
                self.last_played.insert(whose, now);
            }
        }
    }

    fn ensure_clip(&mut self, sfx: ArcadeSfx, voice: usize) -> Option<PathBuf> {
        if let Some(p) = self.clips.get(&(sfx, voice)) {
            if p.exists() {
                return Some(p.clone());
            }
        }
        std::fs::create_dir_all(&self.cache_dir).ok()?;
        let path = self.cache_dir.join(if voice == 0 {
            clip_filename(sfx).to_string()
        } else {
            format!("voice_{voice}_{}", clip_filename(sfx))
        });
        if !path.exists() {
            std::fs::write(&path, synth_in_voice(sfx, voice)).ok()?;
        }
        self.clips.insert((sfx, voice), path.clone());
        Some(path)
    }
}

fn sound_place(sound: &GameSound) -> Place {
    match sound.at {
        Some([x, _]) => place_on_wall(f64::from(x), 0.0, false).0,
        None => Place::center(),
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
        player.play_all(&ArcadeSfx::ALL, false, t1);
        let all = 1 + ArcadeSfx::ALL.len();
        assert_eq!(fake.started().len(), all);
        assert_eq!(player.voices.len(), MAX_VOICES);
        assert_eq!(fake.stopped(), all - MAX_VOICES);

        // Muting / blackout stops playing voices immediately and starts nothing new.
        player.play_all(&[ArcadeSfx::LifeLost], true, t1 + Duration::from_millis(50));
        assert_eq!(fake.started().len(), all);
        assert_eq!(player.voices.len(), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn two_catches_at_once_are_two_sounds_each_in_its_players_voice() {
        let dir = std::env::temp_dir().join(format!("lumap-sfx-voices-{}", std::process::id()));
        let fake = Arc::new(FakeOut::new(0.0));
        let mut player = GameSfxPlayer::new(fake.clone(), dir);
        let quiet = GameSound {
            loud: 0.5,
            ..ArcadeSfx::Pulse.into()
        };
        player.play_all(
            &[
                ArcadeSfx::PowerUp.by(0),
                ArcadeSfx::PowerUp.by(1),
                ArcadeSfx::PowerUp.by(1),
                quiet,
            ],
            false,
            Instant::now(),
        );
        let started = fake.started();
        assert_eq!(started.len(), 3, "the same one twice is one");
        assert_ne!(started[0].path, started[1].path);
        assert!((started[2].play.volume - DEFAULT_SFX_VOLUME * 0.5).abs() < 1e-6);
        assert_ne!(
            synth_in_voice(ArcadeSfx::PowerUp, 0),
            synth_in_voice(ArcadeSfx::PowerUp, 1)
        );
        // A note is the same note for everybody.
        assert_eq!(voice_of(&ArcadeSfx::Echo3.by(4)), 0);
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

    /// Waits (a few seconds at most) for the player's lookup of the outputs to answer.
    fn wait_for_outputs(player: &mut GameSfxPlayer) {
        for _ in 0..500 {
            player.poll_outputs();
            if player.lookup.is_none() {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("the outputs were never listed");
    }

    #[test]
    fn game_sounds_go_to_the_controllers_speaker_when_it_is_chosen_and_plugged_in() {
        let dir = std::env::temp_dir().join(format!("lumap-sfx-route-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let fake = Arc::new(FakeOut::with_devices(&[
            "Speakers (Room)",
            "Speakers (Wireless Controller)",
        ]));
        let mut player = GameSfxPlayer::new(fake.clone(), dir.clone());
        assert_eq!(player.route(), SfxRoute::RoomSpeakers);
        assert_eq!(player.route_note(), None);
        let t0 = Instant::now();
        player.play_all(&[ArcadeSfx::BrickBreak], false, t0);
        assert_eq!(
            fake.started()[0].device,
            None,
            "the room speakers by default"
        );

        player.set_route(SfxRoute::Controller);
        player.set_route(SfxRoute::Controller);
        wait_for_outputs(&mut player);
        assert_eq!(
            player.controller_device(),
            Some("Speakers (Wireless Controller)")
        );
        assert!(player.route_note().unwrap().contains("Wireless Controller"));
        player.play_all(&[ArcadeSfx::PowerUp], false, t0 + Duration::from_secs(1));
        assert_eq!(
            fake.started()[1].device.as_deref(),
            Some("Speakers (Wireless Controller)")
        );

        // Back to the room: what played on the pad stops, and the room plays again.
        player.set_route(SfxRoute::RoomSpeakers);
        assert_eq!(player.controller_device(), None);
        assert_eq!(fake.stopped(), 2);
        player.play_all(&[ArcadeSfx::WaveClear], false, t0 + Duration::from_secs(2));
        assert_eq!(fake.started()[2].device, None);
        assert_eq!(
            SfxRoute::ALL.map(SfxRoute::label),
            ["Room speakers", "Controller (USB only)"]
        );
        drop(player);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn with_no_controller_speaker_game_sounds_stay_in_the_room_and_say_why() {
        let dir = std::env::temp_dir().join(format!("lumap-sfx-nopad-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let fake = Arc::new(FakeOut::new(0.0));
        let lister = Arc::new(FakeOut::with_devices(&["Speakers (Room)"]));
        let mut player =
            GameSfxPlayer::new(fake.clone(), dir.clone()).with_device_player(lister.clone());
        player.set_route(SfxRoute::Controller);
        assert!(player.route_note().is_some());
        wait_for_outputs(&mut player);
        assert_eq!(player.controller_device(), None);
        assert!(player
            .route_note()
            .unwrap()
            .contains("plug the pad in by USB"));
        player.play_all(&[ArcadeSfx::DoorUnlock], false, Instant::now());
        assert_eq!(fake.started().len(), 1);
        assert_eq!(fake.started()[0].device, None);
        assert!(lister.started().is_empty(), "nothing went to the lister");
        drop(player);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn left_wall_hit_plays_louder_left_and_right_hit_louder_right() {
        let mixed = Arc::new(MixedAudioOut::headless(Arc::new(|_| Err("unused".into()))));
        let dir = std::env::temp_dir().join(format!("lumap-sfx-spatial-{}", std::process::id()));
        let mut player = GameSfxPlayer::new_mixed(mixed.clone(), dir.clone());
        let t0 = Instant::now();
        player.play_all(&[ArcadeSfx::PaddleBounce.at([0.05, 0.9])], false, t0);
        let left_hit = mixed.render_block(1024);
        let (l_energy, r_energy) = channel_rms(&left_hit);
        assert!(l_energy > r_energy * 2.0, "L={l_energy} R={r_energy}");

        let _ = mixed.render_block(4800);
        player.play_all(
            &[ArcadeSfx::BrickBreak.at([0.95, 0.2])],
            false,
            t0 + Duration::from_millis(80),
        );
        let right_hit = mixed.render_block(1024);
        let (l2, r2) = channel_rms(&right_hit);
        assert!(r2 > l2 * 2.0, "L={l2} R={r2}");
        drop(player);
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn channel_rms(pcm: &[i16]) -> (f64, f64) {
        let (mut l_sq, mut r_sq, mut n) = (0.0_f64, 0.0_f64, 0usize);
        for frame in pcm.chunks_exact(2) {
            let l = f64::from(frame[0]);
            let r = f64::from(frame[1]);
            l_sq += l * l;
            r_sq += r * r;
            n += 1;
        }
        ((l_sq / n as f64).sqrt(), (r_sq / n as f64).sqrt())
    }
}
