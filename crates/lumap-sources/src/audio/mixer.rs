//! In-process multi-channel stereo PCM mixer behind [`AudioOut`]: decodes clips with
//! `ffmpeg`, mixes looping ambient tracks with sample-accurate linear gain ramps (no clicks on
//! live level edits, day-part crossfades, or `GO` leave fades), and feeds one continuous output
//! sink (`ffplay` piping `s16le` or an in-memory sink in tests).

use super::player::{AudioOut, Play, Voice};
use crate::video::Tools;
use std::io::Write;
use std::path::Path;
use std::process::{Child, ChildStdin, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

/// Output sample rate for the ambient mixer (48 kHz stereo).
pub const SAMPLE_RATE: u32 = 48_000;
/// Stereo channel count.
pub const CHANNELS: usize = 2;
/// Stereo frames rendered per mixer block (~10.6 ms at 48 kHz).
pub const BLOCK_FRAMES: usize = 512;

/// Decoded interleaved stereo `f32` PCM clip at [`SAMPLE_RATE`].
#[derive(Debug, Clone, PartialEq)]
pub struct PcmClip {
    /// Interleaved L/R frames (`len == frames * 2`).
    pub samples: Arc<Vec<f32>>,
}

impl PcmClip {
    /// Total stereo frame count.
    #[must_use]
    pub fn frames(&self) -> usize {
        self.samples.len() / CHANNELS
    }
}

/// Decodes `path` to interleaved stereo `48 kHz` `f32` PCM via `ffmpeg`.
pub fn decode_ffmpeg(tools: &Tools, path: &Path) -> Result<PcmClip, String> {
    let out = crate::live_input::background(&tools.ffmpeg)
        .args(["-hide_banner", "-loglevel", "error", "-i"])
        .arg(path)
        .args([
            "-f",
            "s16le",
            "-acodec",
            "pcm_s16le",
            "-ar",
            "48000",
            "-ac",
            "2",
            "pipe:1",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .map_err(|e| format!("ffmpeg decode failed: {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(format!("ffmpeg decode failed: {}", err.trim()));
    }
    let mut samples = Vec::with_capacity(out.stdout.len() / 2);
    for chunk in out.stdout.chunks_exact(2) {
        let s = i16::from_le_bytes([chunk[0], chunk[1]]);
        samples.push(f32::from(s) / 32768.0);
    }
    if samples.len() < CHANNELS {
        samples.resize(CHANNELS, 0.0);
    }
    Ok(PcmClip {
        samples: Arc::new(samples),
    })
}

/// Pluggable PCM output sink (real `ffplay` pipe in production, [`CaptureSink`] in tests).
pub trait PcmSink: Send {
    /// Writes one interleaved `s16le` stereo block.
    fn write_s16(&mut self, bytes: &[u8]) -> Result<(), String>;
}

/// Persistent `ffplay -f s16le -ar 48000 -ac 2 -nodisp -i pipe:0` output stream.
pub struct FfplaySink {
    child: Child,
    stdin: ChildStdin,
}

impl FfplaySink {
    /// Opens a persistent `ffplay` raw PCM pipe.
    pub fn open(tools: &Tools) -> Result<Self, String> {
        let program = super::ffplay(tools);
        let mut child = crate::live_input::background(&program)
            .args([
                "-hide_banner",
                "-loglevel",
                "error",
                "-nodisp",
                "-f",
                "s16le",
                "-ar",
                "48000",
                "-ac",
                "2",
                "-i",
                "pipe:0",
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("ffplay sink failed: {e}"))?;
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| "ffplay sink stdin unavailable".to_string())?;
        Ok(Self { child, stdin })
    }
}

impl PcmSink for FfplaySink {
    fn write_s16(&mut self, bytes: &[u8]) -> Result<(), String> {
        self.stdin
            .write_all(bytes)
            .map_err(|e| format!("ffplay sink write failed: {e}"))
    }
}

impl Drop for FfplaySink {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Test sink storing every interleaved stereo `i16` sample written to the bus.
#[derive(Debug, Clone, Default)]
pub struct CaptureSink {
    /// Captured `i16` L/R interleaved samples.
    pub samples: Arc<Mutex<Vec<i16>>>,
}

impl CaptureSink {
    /// Snapshot of captured `i16` samples.
    #[must_use]
    pub fn snapshot(&self) -> Vec<i16> {
        self.samples
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl PcmSink for CaptureSink {
    fn write_s16(&mut self, bytes: &[u8]) -> Result<(), String> {
        let mut out = self.samples.lock().unwrap_or_else(PoisonError::into_inner);
        for chunk in bytes.chunks_exact(2) {
            out.push(i16::from_le_bytes([chunk[0], chunk[1]]));
        }
        Ok(())
    }
}

struct MixerChannel {
    id: u64,
    clip: PcmClip,
    cursor: usize,
    looping: bool,
    gain: f32,
    target_gain: f32,
    step_per_frame: f32,
    remove_when_silent: bool,
    finished: bool,
}

/// Sample-accurate click-free stereo mixer state.
#[derive(Default)]
pub struct MixerEngine {
    next_id: u64,
    channels: Vec<MixerChannel>,
    /// The loudest sample of the last rendered block, left and right, 0 to 1.
    peaks: [f32; 2],
}

impl MixerEngine {
    /// Adds a playing clip, ramping in over `fade_in_secs` (`0.0` starts at `target_gain`).
    pub fn add_clip(
        &mut self,
        clip: PcmClip,
        looping: bool,
        target_gain: f32,
        fade_in_secs: f64,
    ) -> u64 {
        self.next_id += 1;
        let id = self.next_id;
        let target_gain = target_gain.clamp(0.0, 1.0);
        let frames = (fade_in_secs.max(0.0) * f64::from(SAMPLE_RATE)).round();
        let (gain, step_per_frame) = if frames >= 1.0 {
            (0.0, target_gain / frames as f32)
        } else {
            (target_gain, 0.0)
        };
        self.channels.push(MixerChannel {
            id,
            clip,
            cursor: 0,
            looping,
            gain,
            target_gain,
            step_per_frame,
            remove_when_silent: false,
            finished: false,
        });
        id
    }

    /// Updates a channel's target loudness without interrupting its playback cursor.
    pub fn set_gain(&mut self, id: u64, target_gain: f32, ramp_secs: f64) -> bool {
        let Some(ch) = self.channels.iter_mut().find(|c| c.id == id) else {
            return false;
        };
        let target = target_gain.clamp(0.0, 1.0);
        ch.target_gain = target;
        let frames = (ramp_secs.max(0.005) * f64::from(SAMPLE_RATE)).round() as f32;
        ch.step_per_frame = (target - ch.gain) / frames.max(1.0);
        true
    }

    /// Ramps `id` cleanly to silence over `fade_secs` and drops it once silent.
    pub fn fade_out(&mut self, id: u64, fade_secs: f64) {
        if let Some(ch) = self.channels.iter_mut().find(|c| c.id == id) {
            ch.remove_when_silent = true;
            ch.target_gain = 0.0;
            let frames = (fade_secs.max(0.005) * f64::from(SAMPLE_RATE)).round() as f32;
            ch.step_per_frame = -ch.gain / frames.max(1.0);
        }
    }

    /// Current playback position in seconds for channel `id`.
    #[must_use]
    pub fn position(&self, id: u64) -> Option<f64> {
        self.channels
            .iter()
            .find(|c| c.id == id)
            .map(|c| c.cursor as f64 / f64::from(SAMPLE_RATE))
    }

    /// Current effective gain in `0..=1` for `id`.
    #[must_use]
    pub fn current_gain(&self, id: u64) -> Option<f32> {
        self.channels.iter().find(|c| c.id == id).map(|c| c.gain)
    }

    /// True if channel `id` has finished or been pruned.
    #[must_use]
    pub fn is_finished(&self, id: u64) -> bool {
        self.channels
            .iter()
            .find(|c| c.id == id)
            .is_none_or(|c| c.finished)
    }

    /// Number of active channels currently mixed.
    #[must_use]
    pub fn active_count(&self) -> usize {
        self.channels.len()
    }

    /// How loud the mix was in the last rendered block: its peak on the left and on the right,
    /// 0 to 1 (1 is full scale). Silence once nothing is mixed.
    #[must_use]
    pub fn peaks(&self) -> [f32; 2] {
        if self.channels.is_empty() {
            [0.0; 2]
        } else {
            self.peaks
        }
    }

    /// Renders `frames` interleaved stereo `i16` samples into `out` and prunes silent/ended channels.
    pub fn render_frames(&mut self, frames: usize, out: &mut Vec<i16>) {
        out.clear();
        out.resize(frames * CHANNELS, 0);
        let mut accum = vec![0.0_f32; frames * CHANNELS];
        for ch in &mut self.channels {
            let clip_frames = ch.clip.frames();
            if clip_frames == 0 || ch.finished {
                continue;
            }
            for f in 0..frames {
                if !ch.looping && ch.cursor >= clip_frames {
                    ch.finished = true;
                    break;
                }
                let frame_idx = ch.cursor % clip_frames;
                let base = frame_idx * CHANNELS;
                let l = ch.clip.samples[base];
                let r = ch.clip.samples[base + 1];
                let g = ch.gain;
                accum[f * CHANNELS] += l * g;
                accum[f * CHANNELS + 1] += r * g;

                // Advance per-sample gain envelope smoothly towards target_gain.
                if (ch.target_gain - ch.gain).abs() <= ch.step_per_frame.abs()
                    || ch.step_per_frame == 0.0
                {
                    ch.gain = ch.target_gain;
                    ch.step_per_frame = 0.0;
                } else {
                    ch.gain = (ch.gain + ch.step_per_frame).clamp(0.0, 1.0);
                }
                ch.cursor += 1;
                if ch.looping && ch.cursor >= clip_frames {
                    ch.cursor = 0;
                }
            }
            if ch.remove_when_silent && ch.gain <= 1e-4 && ch.target_gain <= 1e-4 {
                ch.finished = true;
            }
        }
        self.channels.retain(|c| !c.finished);
        let mut peaks = [0.0_f32; 2];
        for (i, (dst, src)) in out.iter_mut().zip(accum.iter()).enumerate() {
            let sample = src.clamp(-1.0, 1.0);
            peaks[i % CHANNELS] = peaks[i % CHANNELS].max(sample.abs());
            *dst = (sample * 32767.0).round() as i16;
        }
        self.peaks = peaks;
    }
}

/// Decoder seam for [`MixedAudioOut`] (runs `ffmpeg` in production, instant synthetic PCM in tests).
pub type ClipDecoder = Arc<dyn Fn(&Path) -> Result<PcmClip, String> + Send + Sync>;

/// Thread-backed [`AudioOut`] powered by [`MixerEngine`].
pub struct MixedAudioOut {
    engine: Arc<Mutex<MixerEngine>>,
    decoder: ClipDecoder,
    available: bool,
    stop: Arc<AtomicBool>,
    worker: Option<std::thread::JoinHandle<()>>,
}

impl MixedAudioOut {
    /// Opens the real persistent `ffplay` mixer output thread when `ffmpeg`/`ffplay` are present.
    #[must_use]
    pub fn open_system() -> Self {
        let tools = Tools::from_env();
        let decoder: ClipDecoder = Arc::new(move |path| decode_ffmpeg(&tools, path));
        let engine = Arc::new(Mutex::new(MixerEngine::default()));
        let stop = Arc::new(AtomicBool::new(false));
        let tools_bg = Tools::from_env();
        let avail = crate::live_input::background(super::ffplay(&tools_bg))
            .arg("-version")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success());
        let worker = if avail {
            let eng = Arc::clone(&engine);
            let stp = Arc::clone(&stop);
            std::thread::Builder::new()
                .name("lumap-audio-mixer".into())
                .spawn(move || pump_system_sink(&eng, &stp, &tools_bg))
                .ok()
        } else {
            None
        };
        Self {
            engine,
            decoder,
            available: avail,
            stop,
            worker,
        }
    }

    /// Creates a headless mixer driven in-process for deterministic tests.
    #[must_use]
    pub fn headless(decoder: ClipDecoder) -> Self {
        Self {
            engine: Arc::new(Mutex::new(MixerEngine::default())),
            decoder,
            available: true,
            stop: Arc::new(AtomicBool::new(false)),
            worker: None,
        }
    }

    /// Renders `frames` synchronously through the underlying [`MixerEngine`] (for tests).
    #[must_use]
    pub fn render_block(&self, frames: usize) -> Vec<i16> {
        let mut out = Vec::new();
        self.engine
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .render_frames(frames, &mut out);
        out
    }

    /// Number of active channels inside the mixer.
    #[must_use]
    pub fn active_channels(&self) -> usize {
        self.engine
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .active_count()
    }
}

fn pump_system_sink(engine: &Mutex<MixerEngine>, stop: &AtomicBool, tools: &Tools) {
    let mut sink: Option<FfplaySink> = None;
    let mut pcm = Vec::new();
    let mut bytes = Vec::with_capacity(BLOCK_FRAMES * CHANNELS * 2);
    let block_sleep = Duration::from_secs_f64(BLOCK_FRAMES as f64 / f64::from(SAMPLE_RATE));
    while !stop.load(Ordering::Relaxed) {
        let active = {
            let mut guard = engine.lock().unwrap_or_else(PoisonError::into_inner);
            let any = guard.active_count() > 0;
            if any {
                guard.render_frames(BLOCK_FRAMES, &mut pcm);
            }
            any
        };
        if !active {
            sink = None;
            std::thread::sleep(Duration::from_millis(12));
            continue;
        }
        if sink.is_none() {
            sink = FfplaySink::open(tools).ok();
        }
        bytes.clear();
        for s in &pcm {
            bytes.extend_from_slice(&s.to_le_bytes());
        }
        if let Some(s) = sink.as_mut() {
            if s.write_s16(&bytes).is_err() {
                sink = None;
            }
        }
        std::thread::sleep(block_sleep);
    }
}

impl Drop for MixedAudioOut {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(h) = self.worker.take() {
            let _ = h.join();
        }
    }
}

impl AudioOut for MixedAudioOut {
    fn start(&self, path: &Path, play: &Play) -> Result<Box<dyn Voice>, String> {
        let clip = (self.decoder)(path)?;
        let mut guard = self.engine.lock().unwrap_or_else(PoisonError::into_inner);
        let id = guard.add_clip(clip, play.looping, play.volume as f32, play.fade_in);
        Ok(Box::new(MixedVoice {
            engine: Arc::clone(&self.engine),
            id,
        }))
    }

    fn available(&self) -> bool {
        self.available
    }

    fn levels(&self) -> Option<[f32; 2]> {
        Some(
            self.engine
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .peaks(),
        )
    }
}

struct MixedVoice {
    engine: Arc<Mutex<MixerEngine>>,
    id: u64,
}

impl Voice for MixedVoice {
    fn position(&self) -> Option<f64> {
        self.engine
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .position(self.id)
    }

    fn finished(&mut self) -> bool {
        self.engine
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .is_finished(self.id)
    }

    fn set_volume(&mut self, volume: f64) -> bool {
        self.set_volume_over(volume, 0.08)
    }

    fn set_volume_over(&mut self, volume: f64, fade_secs: f64) -> bool {
        self.engine
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .set_gain(self.id, volume as f32, fade_secs)
    }
}

impl Drop for MixedVoice {
    fn drop(&mut self) {
        self.engine
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .fade_out(self.id, 0.04);
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn dc_clip(frames: usize, value: f32) -> PcmClip {
        PcmClip {
            samples: Arc::new(vec![value; frames * CHANNELS]),
        }
    }

    #[test]
    fn go_fade_out_ramps_smoothly_to_zero_without_clicks() {
        let mut mix = MixerEngine::default();
        let id = mix.add_clip(dc_clip(48_000, 0.8), true, 1.0, 0.0);
        let mut buf = Vec::new();
        mix.render_frames(480, &mut buf);
        // Trigger smooth 10 ms GO fade-out (480 frames at 48 kHz).
        mix.fade_out(id, 0.01);
        mix.render_frames(480, &mut buf);
        assert_eq!(mix.active_count(), 0);
        // Sample-to-sample step stays small (zero discontinuous step / click).
        let max_delta = buf
            .chunks_exact(CHANNELS)
            .map(|c| c[0])
            .collect::<Vec<_>>()
            .windows(2)
            .map(|w| (i32::from(w[1]) - i32::from(w[0])).abs())
            .max()
            .unwrap_or(0);
        assert!(max_delta < 100, "click detected: max step {max_delta}");
        assert!(buf.last().copied().unwrap().abs() < 200);
    }

    #[test]
    fn live_volume_change_keeps_cursor_continuous_without_restart() {
        let out = MixedAudioOut::headless(Arc::new(|_| Ok(dc_clip(48_000, 0.5))));
        let mut voice = out
            .start(
                Path::new("loop.wav"),
                &Play {
                    from: 0.0,
                    end: f64::INFINITY,
                    fade_in: 0.0,
                    fade_out: 0.0,
                    looping: true,
                    volume: 0.8,
                },
            )
            .unwrap();
        let _ = out.render_block(2400);
        let pos_before = voice.position().unwrap();
        assert!(voice.set_volume(0.25));
        let _ = out.render_block(2400);
        let pos_after = voice.position().unwrap();
        assert!(pos_after > pos_before, "{pos_after} <= {pos_before}");
        assert_eq!(out.active_channels(), 1);
    }

    #[test]
    fn the_mix_reports_its_left_and_right_peaks_and_silence_when_nothing_plays() {
        // A clip that is louder on the left than on the right.
        let mut samples = Vec::new();
        for _ in 0..4800 {
            samples.extend([0.5_f32, -0.25]);
        }
        let clip = PcmClip {
            samples: Arc::new(samples),
        };
        let out = MixedAudioOut::headless(Arc::new(move |_| Ok(clip.clone())));
        assert_eq!(out.levels(), Some([0.0, 0.0]), "nothing plays yet");
        let voice = out
            .start(
                Path::new("song.wav"),
                &Play {
                    from: 0.0,
                    end: f64::INFINITY,
                    fade_in: 0.0,
                    fade_out: 0.0,
                    looping: true,
                    volume: 1.0,
                },
            )
            .unwrap();
        let _ = out.render_block(480);
        let [left, right] = out.levels().unwrap();
        assert!((left - 0.5).abs() < 1e-6 && (right - 0.25).abs() < 1e-6);
        // Stopped: it fades out, is dropped, and the meter is at rest.
        drop(voice);
        let _ = out.render_block(4800);
        assert_eq!(out.active_channels(), 0);
        assert_eq!(out.levels(), Some([0.0, 0.0]));
        // Two clips at once can only reach full scale.
        let mut mix = MixerEngine::default();
        mix.add_clip(dc_clip(480, 0.8), true, 1.0, 0.0);
        mix.add_clip(dc_clip(480, 0.8), true, 1.0, 0.0);
        let mut buf = Vec::new();
        mix.render_frames(240, &mut buf);
        let [left, right] = mix.peaks();
        assert!((left - 1.0).abs() < 1e-6 && (right - 1.0).abs() < 1e-6);
    }

    #[test]
    fn day_part_crossfade_overlaps_outgoing_and_incoming_smoothly() {
        let mut mix = MixerEngine::default();
        let day = mix.add_clip(dc_clip(48_000, 0.5), true, 0.8, 0.0);
        let mut buf = Vec::new();
        mix.render_frames(480, &mut buf);
        mix.fade_out(day, 0.05);
        let night = mix.add_clip(dc_clip(48_000, 0.5), true, 0.8, 0.05);
        mix.render_frames(1200, &mut buf);
        assert!(mix.current_gain(day).unwrap() < 0.8);
        assert!(mix.current_gain(night).unwrap() > 0.1);
        assert_eq!(mix.active_count(), 2);
        mix.render_frames(2400, &mut buf);
        assert_eq!(mix.active_count(), 1);
    }
}
