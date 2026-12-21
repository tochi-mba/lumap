//! Safe, interruptible speech helper for the room companion (`companion-one-safe-voice`).
//!
//! Keeps one persistent OS speech worker open (so the first spoken word starts without a cold
//! PowerShell launch), hands spoken words only as base64 / standard-input data (never inside a
//! script), plays the synthesized WAV through [`AudioOut`] so dropping the voice stops it in an
//! instant, and derives 20 ms mouth-openness levels from the audio waveform.
//!
//! By concern: `envelope.rs` the mouth, `speakers.rs` the macOS, Linux, silent and test
//! speakers, `windows.rs` the Windows speaker and the thread its helper lives on.

mod envelope;
mod speakers;
mod windows;

pub use envelope::{write_test_wav, MouthEnvelope};
pub use speakers::{FakeSpeaker, FakeSpeakerLog, NoopSpeaker, PosixSpeaker};
pub use windows::WindowsSpeaker;

use crate::audio::player::{AudioOut, Ffplay, Play, Voice};
use crate::audio::{mixer::MixedAudioOut, spatial_sfx::decode_wav_file};
use crate::live_input::os::{host_platform, HostPlatform};
use lumap_core::room_sound::{place_on_wall, Place, NEAREST_HZ};
use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

/// Loudness step size for mouth animation (20 ms).
pub const MOUTH_STEP_SECS: f64 = 0.020;
/// Warning shown on the companion card if the voice helper fails after restarting once.
pub const VOICE_NOT_WORKING: &str = "Voice is not working";
/// Target music/ambient ducking level while the companion is speaking (~35%).
pub const DUCK_SCALE: f64 = 0.35;
/// Ramp duration in seconds when restoring background audio after speech ends.
pub const DUCK_RETURN_SECS: f64 = 0.6;

/// Encodes `bytes` to standard base64 without external crate dependencies.
#[must_use]
pub fn encode_base64(bytes: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for c in bytes.chunks(3) {
        let n = (u32::from(c[0]) << 16)
            | (u32::from(*c.get(1).unwrap_or(&0)) << 8)
            | u32::from(*c.get(2).unwrap_or(&0));
        out.push(T[((n >> 18) & 0x3F) as usize] as char);
        out.push(T[((n >> 12) & 0x3F) as usize] as char);
        out.push(if c.len() > 1 {
            T[((n >> 6) & 0x3F) as usize] as char
        } else {
            '='
        });
        out.push(if c.len() > 2 {
            T[(n & 0x3F) as usize] as char
        } else {
            '='
        });
    }
    out
}

/// Formats one stdin command line (`<id>|<wav_b64>|<text_b64>`) for the Windows speech worker.
#[must_use]
pub fn format_worker_line(id: u64, wav_path: &Path, text: &str) -> String {
    format!(
        "{id}|{}|{}",
        encode_base64(wav_path.to_string_lossy().as_bytes()),
        encode_base64(text.as_bytes())
    )
}

/// Result produced asynchronously by a [`Speaker`] for one `say(id, text)` request.
#[derive(Debug, Clone)]
pub struct SpeechOutput {
    /// Utterance identifier passed to [`Speaker::say`].
    pub id: u64,
    /// Path to the generated WAV file, or an error description.
    pub result: Result<PathBuf, String>,
}

/// Speech synthesizer backend producing WAV audio files without putting text into scripts.
pub trait Speaker: Send {
    /// Pre-warms the underlying speech helper so the first utterance starts without delay.
    fn start(&mut self) -> Result<(), String> {
        Ok(())
    }
    /// Requests synthesis of `text` tagged with monotonic `id`.
    fn say(&mut self, id: u64, text: &str) -> Result<(), String>;
    /// Stops or cancels any pending speech requests.
    fn stop(&mut self);
    /// Drains any completed WAV outputs without blocking.
    fn poll_ready(&mut self) -> Vec<SpeechOutput> {
        Vec::new()
    }
    /// False if a persistent worker process exited unexpectedly and needs restarting.
    fn is_alive(&mut self) -> bool {
        true
    }
}

fn drain_rx(rx: &Receiver<SpeechOutput>) -> Vec<SpeechOutput> {
    let mut out = Vec::new();
    while let Ok(item) = rx.try_recv() {
        out.push(item);
    }
    out
}

fn lock_unpoisoned<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Builds the platform-native [`Speaker`] using `host_platform()` (no OS `cfg` outside `live_input`).
#[must_use]
pub fn system_speaker(cache_dir: PathBuf) -> Box<dyn Speaker> {
    match host_platform() {
        HostPlatform::Windows => Box::new(WindowsSpeaker::new(cache_dir)),
        HostPlatform::MacOs | HostPlatform::Linux => Box::new(PosixSpeaker::new(cache_dir)),
        HostPlatform::Other => Box::new(NoopSpeaker),
    }
}

struct ActiveSpeech {
    voice: Option<Box<dyn Voice>>,
    envelope: MouthEnvelope,
    started_at: Instant,
    wav_path: PathBuf,
}

impl Drop for ActiveSpeech {
    fn drop(&mut self) {
        drop(self.voice.take());
        let _ = std::fs::remove_file(&self.wav_path);
    }
}

/// Per-frame output reported by [`VoicePlayer::tick`].
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct VoiceTick {
    /// True on the frame the last queued utterance finished playing.
    pub finished: bool,
    /// True while audio is currently playing or queued/synthesizing.
    pub speaking: bool,
    /// Current mouth openness (`0.0..=1.0`) while playing audio, or `None` when quiet.
    pub mouth_open: Option<f32>,
    /// Total duration (seconds) of the currently playing WAV clip, if known.
    pub duration_secs: Option<f64>,
    /// Elapsed playback position (seconds) within the current clip, if playing.
    pub elapsed_secs: Option<f64>,
}

/// Single-voice queued companion audio player backed by [`Speaker`] + [`AudioOut`].
///
/// Enforces at most one speaking utterance and one waiting utterance; newer non-streaming answers
/// replace the waiting slot.
pub struct VoicePlayer {
    enabled: bool,
    speaker: Box<dyn Speaker>,
    out: Arc<dyn AudioOut>,
    devices: Arc<dyn AudioOut>,
    routed_out: Option<(String, Arc<dyn AudioOut>)>,
    cache_dir: PathBuf,
    next_id: u64,
    current: Option<ActiveSpeech>,
    synthesizing: Option<(u64, String, bool)>,
    waiting: Option<(String, bool)>,
    place: Place,
    lowpass_hz: f64,
    restarted_once: bool,
    /// Set to [`VOICE_NOT_WORKING`] if the helper fails after one restart or playback fails.
    pub broken: Option<String>,
}

impl std::fmt::Debug for VoicePlayer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VoicePlayer")
            .field("enabled", &self.enabled)
            .field("speaking", &self.is_speaking())
            .field("broken", &self.broken)
            .finish_non_exhaustive()
    }
}

impl VoicePlayer {
    /// Builds an enabled player over `speaker` and `out`, caching WAV clips in `cache_dir`.
    #[must_use]
    pub fn new(speaker: Box<dyn Speaker>, out: Arc<dyn AudioOut>, cache_dir: PathBuf) -> Self {
        Self {
            enabled: true,
            speaker,
            devices: Arc::clone(&out),
            out,
            routed_out: None,
            cache_dir,
            next_id: 0,
            current: None,
            synthesizing: None,
            waiting: None,
            place: companion_voice_place(0.5, 0.0, false, false).0,
            lowpass_hz: NEAREST_HZ,
            restarted_once: false,
            broken: None,
        }
    }

    /// Creates the production system voice player (persistent OS helper + [`MixedAudioOut`] / `Ffplay`).
    #[must_use]
    pub fn system(cache_dir: PathBuf) -> Self {
        let mixed = MixedAudioOut::open_system_with(Arc::new(decode_wav_file));
        let out: Arc<dyn AudioOut> = if mixed.available() {
            Arc::new(mixed)
        } else {
            Arc::new(Ffplay)
        };
        Self::new(system_speaker(cache_dir.clone()), out, cache_dir)
            .with_device_player(Arc::new(Ffplay))
    }

    /// Inert player for headless unit tests that do not test voice synthesis.
    #[must_use]
    pub fn disabled() -> Self {
        // A folder of its own: dropping the player deletes the WAV files in its folder, which
        // must never be everyone's temporary folder.
        let mut p = Self::new(
            Box::new(NoopSpeaker),
            Arc::new(Ffplay),
            std::env::temp_dir().join(format!("lumap-voice-off-{}", std::process::id())),
        );
        p.enabled = false;
        p
    }

    /// Sets live spatial direction/distance and low-pass brightness for companion speech,
    /// applying immediately to both active playback and the next spoken utterance.
    pub fn set_place(&mut self, place: Place, lowpass_hz: f64) {
        let lp = if lowpass_hz.is_finite() {
            lowpass_hz.clamp(SPEECH_MIN_LOWPASS_HZ, NEAREST_HZ)
        } else {
            NEAREST_HZ
        };
        let clamped = place.clamped();
        self.place = clamped;
        self.lowpass_hz = lp;
        if let Some(active) = &mut self.current {
            if let Some(voice) = &mut active.voice {
                let _ = voice.set_place(clamped);
                let _ = voice.set_lowpass_hz(lp);
            }
        }
    }

    /// Sets the `AudioOut` used when routing speech to a specific named output device.
    #[must_use]
    pub fn with_device_player(mut self, devices: Arc<dyn AudioOut>) -> Self {
        self.devices = devices;
        self
    }

    /// Routes speech to a named output device (`None` uses the default output).
    pub fn set_output_device(&mut self, device: Option<&str>) {
        self.routed_out =
            device.and_then(|name| self.devices.on_device(name).map(|o| (name.to_string(), o)));
    }

    fn try_restart_speaker(&mut self) -> bool {
        if self.restarted_once {
            self.broken = Some(VOICE_NOT_WORKING.into());
            return false;
        }
        self.restarted_once = true;
        if self.speaker.start().is_ok() {
            self.broken = None;
            true
        } else {
            self.broken = Some(VOICE_NOT_WORKING.into());
            false
        }
    }

    /// Pre-warms the speech helper when the companion is enabled.
    pub fn warm_up(&mut self) {
        if !self.enabled {
            return;
        }
        if self.speaker.start().is_ok() {
            self.broken = None;
            self.restarted_once = false;
        } else {
            let _ = self.try_restart_speaker();
        }
    }

    /// Queues `text` to speak. Empty text stops speech immediately; a newer call replaces the
    /// waiting slot without interrupting or overlapping the currently playing voice.
    pub fn say(&mut self, text: &str) {
        if !self.enabled {
            return;
        }
        let clean = text.trim();
        if clean.is_empty() {
            self.stop();
            return;
        }
        if self.current.is_none() && self.synthesizing.is_none() {
            self.dispatch(clean.to_string(), false);
        } else {
            self.waiting = Some((clean.to_string(), false));
        }
    }

    /// Queues a streamed sentence fragment. Sequential streaming fragments accumulate in the
    /// waiting slot so multi-sentence replies play smoothly end-to-end.
    pub fn say_stream(&mut self, text: &str) {
        if !self.enabled {
            return;
        }
        let clean = text.trim();
        if clean.is_empty() {
            return;
        }
        if self.current.is_none() && self.synthesizing.is_none() {
            self.dispatch(clean.to_string(), true);
        } else if let Some((existing, true)) = &mut self.waiting {
            existing.push(' ');
            existing.push_str(clean);
        } else {
            self.waiting = Some((clean.to_string(), true));
        }
    }

    /// Immediately drops the active voice, clears any waiting speech, and stops the helper.
    pub fn stop(&mut self) {
        self.current = None;
        self.synthesizing = None;
        self.waiting = None;
        self.speaker.stop();
    }

    /// True while speech audio is playing, synthesizing, or waiting to play.
    #[must_use]
    pub fn is_speaking(&self) -> bool {
        self.current.is_some() || self.synthesizing.is_some() || self.waiting.is_some()
    }

    /// True while songs and ambient audio should duck under active voice playback.
    #[must_use]
    pub fn ducking(&self) -> bool {
        self.current.is_some()
    }

    /// Warning text for the companion card when speech synthesis or playback fails.
    #[must_use]
    pub fn status_warning(&self) -> Option<&str> {
        self.broken.as_deref()
    }

    fn dispatch(&mut self, text: String, is_stream: bool) {
        self.next_id = self.next_id.saturating_add(1);
        let id = self.next_id;
        if self.speaker.say(id, &text).is_err()
            && (!self.try_restart_speaker() || self.speaker.say(id, &text).is_err())
        {
            self.broken = Some(VOICE_NOT_WORKING.into());
            self.synthesizing = None;
            return;
        }
        self.synthesizing = Some((id, text, is_stream));
    }

    /// Advances playback, polls WAV synthesis, restarts once on failure, and returns mouth openness.
    pub fn tick(&mut self) -> VoiceTick {
        if !self.enabled {
            return VoiceTick::default();
        }
        let mut finished_any = false;
        if self
            .current
            .as_mut()
            .is_some_and(|a| a.voice.as_deref_mut().is_none_or(Voice::finished))
        {
            self.current = None;
            finished_any = true;
        }
        if !self.speaker.is_alive() && !self.try_restart_speaker() {
            self.synthesizing = None;
        }
        for item in self.speaker.poll_ready() {
            let Some((syn_id, text, is_stream)) = self
                .synthesizing
                .as_ref()
                .filter(|(id, _, _)| *id == item.id)
                .cloned()
            else {
                if let Ok(path) = item.result {
                    let _ = std::fs::remove_file(path);
                }
                continue;
            };
            let _ = syn_id;
            self.synthesizing = None;
            match item.result {
                Ok(wav_path) => self.start_wav(wav_path),
                Err(_) if self.try_restart_speaker() => self.dispatch(text, is_stream),
                Err(_) => {}
            }
        }
        if self.current.is_none() && self.synthesizing.is_none() {
            if let Some((next_text, is_stream)) = self.waiting.take() {
                self.dispatch(next_text, is_stream);
            }
        }
        let speaking = self.is_speaking();
        let (mouth_open, duration_secs, elapsed_secs) = match &self.current {
            Some(active) => {
                let elapsed = active
                    .voice
                    .as_ref()
                    .and_then(|v| v.position())
                    .unwrap_or_else(|| active.started_at.elapsed().as_secs_f64());
                (
                    Some(active.envelope.level_at(elapsed)),
                    Some(active.envelope.duration_secs),
                    Some(elapsed),
                )
            }
            None => (None, None, None),
        };
        VoiceTick {
            finished: finished_any && !speaking,
            speaking,
            mouth_open,
            duration_secs,
            elapsed_secs,
        }
    }

    fn start_wav(&mut self, wav_path: PathBuf) {
        let Ok(bytes) = std::fs::read(&wav_path) else {
            self.broken = Some(VOICE_NOT_WORKING.into());
            return;
        };
        let Ok(envelope) = MouthEnvelope::from_wav_bytes(&bytes) else {
            let _ = std::fs::remove_file(&wav_path);
            self.broken = Some(VOICE_NOT_WORKING.into());
            return;
        };
        let play = Play {
            from: 0.0,
            end: envelope.duration_secs.max(0.05),
            fade_in: 0.0,
            fade_out: 0.0,
            looping: false,
            volume: 1.0,
        };
        let out = self.routed_out.as_ref().map_or(&self.out, |(_, o)| o);
        if let Ok(mut voice) = out.start(&wav_path, &play) {
            let _ = voice.set_place(self.place);
            let _ = voice.set_lowpass_hz(self.lowpass_hz);
            self.broken = None;
            self.current = Some(ActiveSpeech {
                voice: Some(voice),
                envelope,
                started_at: Instant::now(),
                wav_path,
            });
        } else {
            let _ = std::fs::remove_file(&wav_path);
            self.broken = Some(VOICE_NOT_WORKING.into());
        }
    }
}

impl Drop for VoicePlayer {
    fn drop(&mut self) {
        self.stop();
        if let Ok(entries) = std::fs::read_dir(&self.cache_dir) {
            for entry in entries.flatten() {
                if entry.path().extension().is_some_and(|e| e == "wav") {
                    let _ = std::fs::remove_file(entry.path());
                }
            }
        }
        let _ = std::fs::remove_dir(&self.cache_dir);
    }
}

/// Minimum low-pass cutoff (Hz) keeping companion speech legible even at room depth.
pub const SPEECH_MIN_LOWPASS_HZ: f64 = 3_200.0;
/// Gentle speech stereo spread preventing fatiguing hard single-ear isolation on headphones/near speakers.
pub const SPEECH_SPREAD: f64 = 0.22;

/// Maps the companion's room-wide horizontal position `visual_x` (`0..1`), optional depth (`0..1`),
/// hidden state, and `spatial_enabled` setting into a natural [`Place`] + speech-safe low-pass Hz.
#[must_use]
pub fn companion_voice_place(
    visual_x: f64,
    depth: f64,
    hidden: bool,
    spatial_enabled: bool,
) -> (Place, f64) {
    if !spatial_enabled || hidden || !visual_x.is_finite() {
        return (
            Place {
                round: 0.0,
                far: 0.0,
                spread: 0.35,
            },
            NEAREST_HZ,
        );
    }
    let (mut place, _gain, lp) =
        place_on_wall(visual_x.clamp(0.0, 1.0), depth.clamp(0.0, 1.0), false);
    place.spread = SPEECH_SPREAD;
    (place, lp.max(SPEECH_MIN_LOWPASS_HZ))
}

#[cfg(test)]
#[path = "voice_tests.rs"]
mod spatial_voice_tests;
