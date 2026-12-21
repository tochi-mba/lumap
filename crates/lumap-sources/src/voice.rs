//! Safe, interruptible speech helper for the room companion (`companion-one-safe-voice`).
//!
//! Keeps one persistent OS speech worker open (so the first spoken word starts without a cold
//! PowerShell launch), hands spoken words only as base64 / standard-input data (never inside a
//! script), plays the synthesized WAV through [`AudioOut`] so dropping the voice stops it in an
//! instant, and derives 20 ms mouth-openness levels from the audio waveform.

use crate::audio::player::{AudioOut, Ffplay, Play, Voice};
use crate::audio::{mixer::MixedAudioOut, spatial_sfx::decode_wav_file};
use crate::live_input::os::{
    host_platform, posix_speech_commands, windows_speech_command, HostPlatform,
};
use lumap_core::room_sound::{place_on_wall, Place, NEAREST_HZ};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::Child;
use std::sync::mpsc::{channel, Receiver, Sender};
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

/// 20 ms RMS mouth-openness envelope extracted from a synthesized WAV file.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MouthEnvelope {
    /// Duration of each step in seconds ([`MOUTH_STEP_SECS`]).
    pub step_secs: f64,
    /// Normalized mouth openness (`0.0..=1.0`) per 20 ms step.
    pub levels: Vec<f32>,
    /// Total audio duration in seconds.
    pub duration_secs: f64,
}

impl MouthEnvelope {
    /// Parses a RIFF/WAVE file and computes 20 ms RMS loudness steps (`0.0` in silence).
    pub fn from_wav_bytes(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
            return Err("not a RIFF/WAVE file".into());
        }
        let (mut pos, mut fmt, mut data_slice) = (12usize, None, None);
        while pos + 8 <= bytes.len() {
            let id = &bytes[pos..pos + 4];
            let size = u32::from_le_bytes([
                bytes[pos + 4],
                bytes[pos + 5],
                bytes[pos + 6],
                bytes[pos + 7],
            ]) as usize;
            let body_start = pos + 8;
            let body_end = body_start.saturating_add(size).min(bytes.len());
            if id == b"fmt " && body_end - body_start >= 16 {
                let b = &bytes[body_start..body_end];
                fmt = Some((
                    u16::from_le_bytes([b[0], b[1]]),
                    u16::from_le_bytes([b[2], b[3]]),
                    u32::from_le_bytes([b[4], b[5], b[6], b[7]]),
                    u16::from_le_bytes([b[14], b[15]]),
                ));
            } else if id == b"data" {
                data_slice = Some(&bytes[body_start..body_end]);
            }
            pos = body_start.saturating_add(size + (size & 1));
        }
        let (audio_fmt, channels, sample_rate, bits) =
            fmt.ok_or_else(|| "WAV missing fmt chunk".to_string())?;
        let data = data_slice.ok_or_else(|| "WAV missing data chunk".to_string())?;
        if channels == 0 || sample_rate == 0 {
            return Err("WAV has invalid channel or sample rate".into());
        }
        let mono = decode_pcm_mono(data, audio_fmt, channels as usize, bits)?;
        let step_frames = ((f64::from(sample_rate) * MOUTH_STEP_SECS).round() as usize).max(1);
        let levels = mono
            .chunks(step_frames)
            .map(|chunk| {
                let sum_sq: f64 = chunk.iter().map(|&s| f64::from(s) * f64::from(s)).sum();
                let rms = (sum_sq / chunk.len() as f64).sqrt() as f32;
                if rms < 0.012 {
                    0.0
                } else {
                    (rms * 4.5).clamp(0.0, 1.0)
                }
            })
            .collect();
        Ok(Self {
            step_secs: MOUTH_STEP_SECS,
            levels,
            duration_secs: mono.len() as f64 / f64::from(sample_rate),
        })
    }

    /// Reads mouth openness (`0.0..=1.0`) at playback position `elapsed_secs`.
    #[must_use]
    pub fn level_at(&self, elapsed_secs: f64) -> f32 {
        if !elapsed_secs.is_finite() || elapsed_secs < 0.0 || self.levels.is_empty() {
            return 0.0;
        }
        let idx = (elapsed_secs / self.step_secs.max(0.001)).floor() as usize;
        self.levels.get(idx).copied().unwrap_or(0.0)
    }
}

fn decode_pcm_mono(
    data: &[u8],
    audio_fmt: u16,
    channels: usize,
    bits: u16,
) -> Result<Vec<f32>, String> {
    let bytes_per_sample = usize::from(bits / 8);
    if bytes_per_sample == 0 {
        return Err("unsupported WAV bit depth 0".into());
    }
    let frame_bytes = bytes_per_sample * channels;
    let mut out = Vec::with_capacity(data.len() / frame_bytes.max(1));
    for frame in data.chunks_exact(frame_bytes) {
        let mut acc = 0.0f32;
        for ch in 0..channels {
            let s = &frame[ch * bytes_per_sample..(ch + 1) * bytes_per_sample];
            let sample = match (audio_fmt, bits) {
                (1, 8) => (f32::from(s[0]) - 128.0) / 128.0,
                (1, 16) => f32::from(i16::from_le_bytes([s[0], s[1]])) / 32768.0,
                (1, 24) => {
                    let sign = if s[2] & 0x80 != 0 { 0xFF } else { 0x00 };
                    i32::from_le_bytes([s[0], s[1], s[2], sign]) as f32 / 8_388_608.0
                }
                (1, 32) => i32::from_le_bytes([s[0], s[1], s[2], s[3]]) as f32 / 2_147_483_648.0,
                (3, 32) => f32::from_le_bytes([s[0], s[1], s[2], s[3]]),
                _ => return Err(format!("unsupported WAV format {audio_fmt} ({bits}-bit)")),
            };
            acc += sample;
        }
        out.push((acc / channels as f32).clamp(-1.0, 1.0));
    }
    Ok(out)
}

/// Writes a valid 16-bit mono PCM WAV file (used by [`FakeSpeaker`] and tests).
pub fn write_test_wav(path: &Path, sample_rate: u32, samples: &[i16]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let data_len = (samples.len() * 2) as u32;
    let mut buf = Vec::with_capacity(44 + data_len as usize);
    buf.extend_from_slice(b"RIFF");
    buf.extend_from_slice(&36u32.saturating_add(data_len).to_le_bytes());
    buf.extend_from_slice(b"WAVEfmt ");
    for v in [
        16u32,
        0x0001_0001,
        sample_rate,
        sample_rate * 2,
        0x0010_0002,
    ] {
        buf.extend_from_slice(&v.to_le_bytes());
    }
    buf.extend_from_slice(b"data");
    buf.extend_from_slice(&data_len.to_le_bytes());
    for &s in samples {
        buf.extend_from_slice(&s.to_le_bytes());
    }
    std::fs::write(path, buf)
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

struct PendingWav {
    path: PathBuf,
    cancelled: bool,
}

fn lock_unpoisoned<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Persistent Windows `System.Speech` worker kept open across utterances.
pub struct WindowsSpeaker {
    cache_dir: PathBuf,
    child: Option<Child>,
    rx: Option<Receiver<SpeechOutput>>,
    pending: Arc<Mutex<HashMap<u64, PendingWav>>>,
}

impl std::fmt::Debug for WindowsSpeaker {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WindowsSpeaker")
            .field("cache_dir", &self.cache_dir)
            .field("running", &self.child.is_some())
            .finish_non_exhaustive()
    }
}

impl WindowsSpeaker {
    /// Creates a Windows speaker writing WAV files under `cache_dir`.
    #[must_use]
    pub fn new(cache_dir: PathBuf) -> Self {
        Self {
            cache_dir,
            child: None,
            rx: None,
            pending: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    fn shutdown(&mut self) {
        if let Some(mut c) = self.child.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
        self.rx = None;
        let leftover: Vec<PendingWav> = lock_unpoisoned(&self.pending)
            .drain()
            .map(|(_, v)| v)
            .collect();
        for entry in leftover {
            let _ = std::fs::remove_file(entry.path);
        }
    }

    fn ensure_started(&mut self) -> Result<(), String> {
        if let Some(c) = self.child.as_mut() {
            if matches!(c.try_wait(), Ok(None)) {
                return Ok(());
            }
            self.shutdown();
        }
        std::fs::create_dir_all(&self.cache_dir).map_err(|e| e.to_string())?;
        let mut child = windows_speech_command()
            .spawn()
            .map_err(|e| format!("cannot start speech helper: {e}"))?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| "speech helper missing stdout".to_string())?;
        let (tx, rx) = channel();
        let pending = Arc::clone(&self.pending);
        std::thread::Builder::new()
            .name("lumap-voice-worker".into())
            .spawn(move || read_windows_stdout(stdout, &pending, &tx))
            .map_err(|e| format!("cannot read speech helper: {e}"))?;
        self.child = Some(child);
        self.rx = Some(rx);
        Ok(())
    }
}

fn read_windows_stdout(
    stdout: impl std::io::Read,
    pending: &Mutex<HashMap<u64, PendingWav>>,
    tx: &Sender<SpeechOutput>,
) {
    for line in BufReader::new(stdout).lines().map_while(Result::ok) {
        let trimmed = line.trim();
        let (is_err, id_str) = match trimmed.strip_prefix("ERR:") {
            Some(rest) => (true, rest.trim()),
            None => (false, trimmed),
        };
        let Ok(id) = id_str.parse::<u64>() else {
            continue;
        };
        let Some(entry) = lock_unpoisoned(pending).remove(&id) else {
            continue;
        };
        if entry.cancelled || is_err {
            let _ = std::fs::remove_file(&entry.path);
            if !entry.cancelled {
                let _ = tx.send(SpeechOutput {
                    id,
                    result: Err("speech synthesis failed".into()),
                });
            }
        } else {
            let _ = tx.send(SpeechOutput {
                id,
                result: Ok(entry.path),
            });
        }
    }
}

impl Drop for WindowsSpeaker {
    fn drop(&mut self) {
        self.shutdown();
    }
}

impl Speaker for WindowsSpeaker {
    fn start(&mut self) -> Result<(), String> {
        self.ensure_started()
    }

    fn say(&mut self, id: u64, text: &str) -> Result<(), String> {
        self.ensure_started()?;
        let wav_path = self.cache_dir.join(format!("voice-{id}.wav"));
        lock_unpoisoned(&self.pending).insert(
            id,
            PendingWav {
                path: wav_path.clone(),
                cancelled: false,
            },
        );
        let line = format_worker_line(id, &wav_path, text);
        let write_res = self
            .child
            .as_mut()
            .and_then(|c| c.stdin.as_mut())
            .ok_or_else(|| "speech helper stdin closed".to_string())
            .and_then(|stdin| {
                writeln!(stdin, "{line}").map_err(|e| e.to_string())?;
                stdin.flush().map_err(|e| e.to_string())
            });
        if let Err(e) = write_res {
            lock_unpoisoned(&self.pending).remove(&id);
            self.shutdown();
            return Err(e);
        }
        Ok(())
    }

    fn stop(&mut self) {
        for entry in lock_unpoisoned(&self.pending).values_mut() {
            entry.cancelled = true;
        }
    }

    fn poll_ready(&mut self) -> Vec<SpeechOutput> {
        self.rx.as_ref().map_or_else(Vec::new, drain_rx)
    }

    fn is_alive(&mut self) -> bool {
        self.child
            .as_mut()
            .is_none_or(|c| matches!(c.try_wait(), Ok(None)))
    }
}

/// macOS / Linux speech synthesizer passing text solely on standard input (`say -f -` / `espeak --stdin`).
pub struct PosixSpeaker {
    cache_dir: PathBuf,
    tx: Sender<SpeechOutput>,
    rx: Receiver<SpeechOutput>,
    active_id: Arc<Mutex<u64>>,
}

impl std::fmt::Debug for PosixSpeaker {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PosixSpeaker")
            .field("cache_dir", &self.cache_dir)
            .finish_non_exhaustive()
    }
}

impl PosixSpeaker {
    /// Creates a POSIX speaker writing WAV files into `cache_dir`.
    #[must_use]
    pub fn new(cache_dir: PathBuf) -> Self {
        let (tx, rx) = channel();
        Self {
            cache_dir,
            tx,
            rx,
            active_id: Arc::new(Mutex::new(0)),
        }
    }
}

impl Speaker for PosixSpeaker {
    fn say(&mut self, id: u64, text: &str) -> Result<(), String> {
        std::fs::create_dir_all(&self.cache_dir).map_err(|e| e.to_string())?;
        let wav_path = self.cache_dir.join(format!("voice-{id}.wav"));
        *lock_unpoisoned(&self.active_id) = id;
        let (tx, active, owned) = (
            self.tx.clone(),
            Arc::clone(&self.active_id),
            text.to_string(),
        );
        std::thread::Builder::new()
            .name("lumap-posix-voice".into())
            .spawn(move || {
                let mut ok = false;
                for mut cmd in posix_speech_commands(&wav_path) {
                    let Ok(mut child) = cmd.spawn() else { continue };
                    if let Some(mut stdin) = child.stdin.take() {
                        let _ = stdin.write_all(owned.as_bytes());
                    }
                    if child.wait().is_ok_and(|s| s.success()) && wav_path.is_file() {
                        ok = true;
                        break;
                    }
                }
                if *lock_unpoisoned(&active) == id {
                    let result = if ok {
                        Ok(wav_path)
                    } else {
                        Err("system speech synthesis unavailable".into())
                    };
                    let _ = tx.send(SpeechOutput { id, result });
                } else {
                    let _ = std::fs::remove_file(&wav_path);
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    fn stop(&mut self) {
        *lock_unpoisoned(&self.active_id) = 0;
    }

    fn poll_ready(&mut self) -> Vec<SpeechOutput> {
        drain_rx(&self.rx)
    }
}

/// Inert speaker used when voice synthesis is disabled in headless test environments.
#[derive(Debug, Default)]
pub struct NoopSpeaker;

impl Speaker for NoopSpeaker {
    fn say(&mut self, _id: u64, _text: &str) -> Result<(), String> {
        Ok(())
    }
    fn stop(&mut self) {}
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

/// Shared inspection log for [`FakeSpeaker`] in unit tests.
#[derive(Debug, Default)]
pub struct FakeSpeakerLog {
    /// Every `(id, text)` submitted to `say`.
    pub spoken: Vec<(u64, String)>,
    /// Number of `start` calls.
    pub starts: usize,
    /// Number of `stop` calls.
    pub stops: usize,
    /// When true, generated WAV files contain all-zero silence (mouth stays shut).
    pub silent_wav: bool,
    /// When true, `say` emits an error output.
    pub fail_say: bool,
    /// Number of upcoming `start` calls that will return `Err`.
    pub fail_starts: usize,
    /// Simulates an exited/dead helper process when true.
    pub dead: bool,
}

/// Deterministic test [`Speaker`] writing real 16 kHz PCM WAV files to a temp directory.
#[derive(Debug)]
pub struct FakeSpeaker {
    cache_dir: PathBuf,
    /// Shared log inspected by tests.
    pub log: Arc<Mutex<FakeSpeakerLog>>,
    ready: Vec<SpeechOutput>,
}

impl FakeSpeaker {
    /// Creates a [`FakeSpeaker`] backed by `cache_dir` and shared `log`.
    #[must_use]
    pub fn new(cache_dir: PathBuf, log: Arc<Mutex<FakeSpeakerLog>>) -> Self {
        Self {
            cache_dir,
            log,
            ready: Vec::new(),
        }
    }
}

impl Speaker for FakeSpeaker {
    fn start(&mut self) -> Result<(), String> {
        let mut log = lock_unpoisoned(&self.log);
        log.starts += 1;
        if log.fail_starts > 0 {
            log.fail_starts -= 1;
            log.dead = true;
            return Err("fake speaker failed to start".into());
        }
        log.dead = false;
        Ok(())
    }

    fn say(&mut self, id: u64, text: &str) -> Result<(), String> {
        let mut log = lock_unpoisoned(&self.log);
        log.spoken.push((id, text.to_string()));
        let result = if log.fail_say {
            Err("fake wav write failed".into())
        } else {
            let path = self.cache_dir.join(format!("fake-voice-{id}.wav"));
            let frames = 8_000usize; // 0.5 s at 16 kHz
            let samples: Vec<i16> = if log.silent_wav {
                vec![0; frames]
            } else {
                (0..frames)
                    .map(|i| ((f64::from(i as u32) * 0.1).sin() * 14_000.0) as i16)
                    .collect()
            };
            write_test_wav(&path, 16_000, &samples)
                .map(|()| path)
                .map_err(|e| e.to_string())
        };
        self.ready.push(SpeechOutput { id, result });
        Ok(())
    }

    fn stop(&mut self) {
        lock_unpoisoned(&self.log).stops += 1;
        self.ready.clear();
    }

    fn poll_ready(&mut self) -> Vec<SpeechOutput> {
        std::mem::take(&mut self.ready)
    }

    fn is_alive(&mut self) -> bool {
        !lock_unpoisoned(&self.log).dead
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
