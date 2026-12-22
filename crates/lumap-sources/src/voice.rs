//! Safe, interruptible speech helper for the room companion (`companion-one-safe-voice`).
//!
//! Keeps one persistent OS speech worker open (so the first spoken word starts without a cold
//! PowerShell launch), hands spoken words only as base64 / standard-input data (never inside a
//! script), plays the synthesized WAV through [`AudioOut`] so dropping the voice stops it in an
//! instant, and derives 20 ms mouth-openness levels from the audio waveform.
//!
//! By concern: `envelope.rs` the mouth, `speakers.rs` the macOS, Linux, silent and test
//! speakers, `windows.rs` the Windows speaker and the thread its helper lives on, `clip.rs` one
//! line's WAV read and started on a thread of its own.

mod clip;
mod envelope;
mod speakers;
mod windows;

pub use clip::{ClipReader, LATE};
pub use envelope::{write_test_wav, MouthEnvelope};
pub use speakers::{FakeSpeaker, FakeSpeakerLog, NoopSpeaker, PosixSpeaker};
pub use windows::WindowsSpeaker;

use crate::audio::player::{AudioOut, Ffplay};
use crate::audio::{mixer::MixedAudioOut, spatial_sfx::decode_wav_file};
use crate::live_input::os::{host_platform, HostPlatform};
use clip::{Clip, ClipJob, ClipNow};
use lumap_core::room_sound::{place_on_wall, Place, NEAREST_HZ};
use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex, PoisonError};

/// Loudness step size for mouth animation (20 ms).
pub const MOUTH_STEP_SECS: f64 = 0.020;
/// Warning shown on the companion card if the voice helper fails after restarting once.
pub const VOICE_NOT_WORKING: &str = "Voice is not working";
/// Warning shown on the companion card while a speech helper that stopped answering is ended and
/// a fresh one starts by itself.
pub const VOICE_STARTING_AGAIN: &str = "The voice stopped answering and is being started again";
/// Why a line failed when the helper stuck on it was ended: the line is skipped (it is late by
/// then), not tried again.
const LINE_ENDED: &str = "The speech helper stopped answering on this line and was ended.";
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
    /// True while a helper that stopped answering has been ended and a fresh one is starting
    /// by itself: the voice comes back without a restart. Asking may end a silent helper.
    fn starting_again(&mut self) -> bool {
        false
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

/// One line for the companion's voice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpokenLine {
    /// The words.
    pub text: String,
    /// A piece of a streamed answer: it joins a streamed piece that waits.
    pub stream: bool,
    /// A safety alert's own words, which [`VoicePlayer::keep_only_alerts`] leaves alone.
    pub alert: bool,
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
    /// Read and start each line on a thread of its own (see `clip.rs`).
    aside: bool,
    read: ClipReader,
    /// What sounds now, and whether it is a safety alert's own words.
    current: Option<(Clip, bool)>,
    synthesizing: Option<(u64, SpokenLine)>,
    waiting: Option<SpokenLine>,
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
            aside: false,
            read: Arc::new(|path: &Path| std::fs::read(path)),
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
            .starting_aside()
    }

    /// Reads and starts each line on a thread of its own, so [`Self::tick`], [`Self::stop`] and
    /// dropping the player never wait for the disk or for a player process to start (the
    /// system player does; a new one reads and starts each line in [`Self::tick`]).
    #[must_use]
    pub fn starting_aside(mut self) -> Self {
        self.aside = true;
        self
    }

    /// Reads each line's WAV with `read` instead of [`std::fs::read`]: tests hold it.
    #[must_use]
    pub fn with_clip_reader(mut self, read: ClipReader) -> Self {
        self.read = read;
        self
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
        if let Some((active, _)) = &mut self.current {
            if let Some(voice) = active.voice_mut() {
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
        self.give(SpokenLine {
            text: text.to_string(),
            stream: false,
            alert: false,
        });
    }

    /// Queues `line`, as [`Self::say`] does. Sequential streamed pieces accumulate in the
    /// waiting slot so multi-sentence replies play smoothly end-to-end; an empty one does nothing.
    pub fn give(&mut self, line: SpokenLine) {
        if !self.enabled {
            return;
        }
        let text = line.text.trim().to_string();
        if text.is_empty() {
            if !line.stream {
                self.stop();
            }
            return;
        }
        let line = SpokenLine { text, ..line };
        if self.current.is_none() && self.synthesizing.is_none() {
            self.dispatch(line);
            return;
        }
        if let Some(waiting) = self.waiting.as_mut().filter(|w| w.stream && line.stream) {
            waiting.text.push(' ');
            waiting.text.push_str(&line.text);
            // Joined to anything else, it is no longer the alert's own words.
            waiting.alert &= line.alert;
        } else {
            self.waiting = Some(line);
        }
    }

    /// Drops every line that is not a safety alert's own words: the one that waits, and the one
    /// being made or said, which is cut at once. An alert's stays, and is said next.
    pub fn keep_only_alerts(&mut self) {
        if self.waiting.as_ref().is_some_and(|line| !line.alert) {
            self.waiting = None;
        }
        let other_sounds = self.current.as_ref().is_some_and(|(_, alert)| !alert);
        let other_made = self
            .synthesizing
            .as_ref()
            .is_some_and(|(_, line)| !line.alert);
        // Never both: a line is made only while nothing sounds.
        if other_sounds || other_made {
            self.current = None;
            self.synthesizing = None;
            self.speaker.stop();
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

    fn dispatch(&mut self, line: SpokenLine) {
        self.next_id = self.next_id.saturating_add(1);
        let id = self.next_id;
        if self.speaker.say(id, &line.text).is_err()
            && (!self.try_restart_speaker() || self.speaker.say(id, &line.text).is_err())
        {
            self.broken = Some(VOICE_NOT_WORKING.into());
            self.synthesizing = None;
            return;
        }
        self.synthesizing = Some((id, line));
    }

    /// Advances playback, polls WAV synthesis, restarts once on failure, and returns mouth openness.
    /// Never waits for a line being read or started: until it sounds the mouth stays shut.
    pub fn tick(&mut self) -> VoiceTick {
        if !self.enabled {
            return VoiceTick::default();
        }
        let mut finished_any = self.settle_current();
        let again = self.speaker.starting_again();
        if again {
            self.broken = Some(VOICE_STARTING_AGAIN.into());
        } else if self.broken.as_deref() == Some(VOICE_STARTING_AGAIN) {
            self.broken = None;
        }
        if !again && !self.speaker.is_alive() && !self.try_restart_speaker() {
            self.synthesizing = None;
        }
        for item in self.speaker.poll_ready() {
            let Some((_, line)) = self
                .synthesizing
                .as_ref()
                .filter(|(id, _)| *id == item.id)
                .cloned()
            else {
                if let Ok(path) = item.result {
                    let _ = std::fs::remove_file(path);
                }
                continue;
            };
            self.synthesizing = None;
            match item.result {
                Ok(wav_path) => self.start_wav(wav_path, line.alert),
                // The line a stuck helper was ended on is late: skipped, and the next one plays
                // through the fresh helper, without using up the one restart.
                Err(why) if why == LINE_ENDED => {}
                Err(_) if self.try_restart_speaker() => self.dispatch(line),
                Err(_) => {}
            }
        }
        finished_any |= self.settle_current();
        if self.current.is_none() && self.synthesizing.is_none() {
            if let Some(next) = self.waiting.take() {
                self.dispatch(next);
            }
        }
        let speaking = self.is_speaking();
        let mouth = self.current.as_ref().and_then(|(clip, _)| clip.mouth());
        VoiceTick {
            finished: finished_any && !speaking,
            speaking,
            mouth_open: mouth.map(|(level, _, _)| level),
            duration_secs: mouth.map(|(_, length, _)| length),
            elapsed_secs: mouth.map(|(_, _, elapsed)| elapsed),
        }
    }

    /// Looks at the line being said without waiting for it. True when it ended this frame
    /// (played out, skipped as late, or could not be read or played).
    fn settle_current(&mut self) -> bool {
        let Some((clip, _)) = self.current.as_mut() else {
            return false;
        };
        match clip.poll(self.place, self.lowpass_hz) {
            ClipNow::Loading | ClipNow::Playing => false,
            ClipNow::Started => {
                self.broken = None;
                false
            }
            ClipNow::Ended { failed } => {
                if failed {
                    self.broken = Some(VOICE_NOT_WORKING.into());
                }
                self.current = None;
                true
            }
        }
    }

    /// Hands the line's WAV to a [`Clip`]: read and started here, or on its own thread when
    /// the player starts lines aside.
    fn start_wav(&mut self, wav_path: PathBuf, alert: bool) {
        let out = self.routed_out.as_ref().map_or(&self.out, |(_, o)| o);
        let job = ClipJob {
            path: wav_path,
            out: Arc::clone(out),
            read: Arc::clone(&self.read),
        };
        self.current = Some((Clip::start(job, self.aside), alert));
    }
}

impl Drop for VoicePlayer {
    /// Stops at once and tidies the WAV folder: on a thread of its own when the player starts
    /// lines aside, so dropping it never waits for the disk.
    fn drop(&mut self) {
        self.stop();
        let dir = self.cache_dir.clone();
        if self.aside {
            let spawned = std::thread::Builder::new()
                .name("lumap-voice-tidy".into())
                .spawn(move || tidy(&dir));
            if let Err(e) = spawned {
                log::warn!("The companion's voice files were left in their folder: {e}");
            }
        } else {
            tidy(&dir);
        }
    }
}

/// Deletes the WAV files in `dir`, then `dir` itself when it is empty.
fn tidy(dir: &Path) {
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            if entry.path().extension().is_some_and(|e| e == "wav") {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
    let _ = std::fs::remove_dir(dir);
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
