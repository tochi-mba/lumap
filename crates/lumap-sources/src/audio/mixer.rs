//! In-process multi-channel stereo PCM mixer behind [`AudioOut`]: decodes clips with
//! `ffmpeg`, mixes looping ambient tracks with sample-accurate linear gain ramps (no clicks on
//! live level edits, day-part crossfades, or `GO` leave fades), and feeds one continuous output
//! sink (`ffplay` playing a piped stream, or an in-memory sink in tests).
//!
//! It plays a show's songs too ([`MixedAudioOut::open_system_songs`]). A song is not decoded
//! whole: it comes a piece at a time from a [`PcmFeed`], starts where it is asked to, fades in
//! and out by its place in the file, and can be held, let go and moved while it plays. Its
//! [`Voice::position`] is the place that is heard, not the place that was last mixed: the sink
//! says how late it plays (see [`MixerEngine::set_latency`]).

use super::feed::{frames_at, ClipFeed, FfmpegFeed, PcmFeed, SongOpener};
use super::player::{AudioOut, Play, Voice};
use crate::video::Tools;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

pub use super::sink::{CaptureSink, FfplaySink, PcmSink};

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

/// How long a song takes to come to a hold and to come back from one (and to come up after it
/// was moved), in frames: 20 ms, long enough not to click.
const FLOW_FRAMES: f32 = 960.0;

/// What a channel needs to play a song from a [`PcmFeed`] instead of a clip.
struct Song {
    feed: Box<dyn PcmFeed>,
    /// The frame of the file playing stops at.
    end: usize,
    /// Frames from the file's beginning the song fades in over (`0` for none).
    fade_in: usize,
    /// Frames before `end` the song fades out over (`0` for none).
    fade_out: usize,
    /// Held where it is.
    paused: bool,
    /// 0 while held and 1 while it plays, moving between the two over [`FLOW_FRAMES`].
    flow: f32,
    /// Frames mixed since it started or was last moved: once more than the sink's latency,
    /// the song is heard.
    mixed: usize,
}

impl Song {
    /// The song's own fades at `cursor` frames into the file, 0 to 1.
    fn envelope(&self, cursor: usize) -> f32 {
        let mut level = 1.0;
        if cursor < self.fade_in {
            level = cursor as f32 / self.fade_in as f32;
        }
        let left = self.end.saturating_sub(cursor);
        if left < self.fade_out {
            level *= left as f32 / self.fade_out as f32;
        }
        level
    }
}

struct MixerChannel {
    id: u64,
    clip: PcmClip,
    /// Frames into the clip, or into the song's file.
    cursor: usize,
    looping: bool,
    gain: f32,
    target_gain: f32,
    step_per_frame: f32,
    remove_when_silent: bool,
    finished: bool,
    /// A song fed a piece at a time; `clip` is then empty.
    song: Option<Song>,
}

impl MixerChannel {
    /// Moves the level one frame towards its target.
    fn step_gain(&mut self) {
        if (self.target_gain - self.gain).abs() <= self.step_per_frame.abs()
            || self.step_per_frame == 0.0
        {
            self.gain = self.target_gain;
            self.step_per_frame = 0.0;
        } else {
            self.gain = (self.gain + self.step_per_frame).clamp(0.0, 1.0);
        }
    }

    /// Mixes the song's next `frames` frames into `accum`, as many as its feed has.
    fn render_song(&mut self, frames: usize, accum: &mut [f32], scratch: &mut Vec<f32>) {
        let Some(song) = self.song.as_mut() else {
            return;
        };
        if song.paused && song.flow <= 0.0 {
            // Held: nothing is taken from the feed. A held song that was let go of is done.
            self.finished = self.remove_when_silent;
            return;
        }
        let mut want = frames.min(song.end.saturating_sub(self.cursor));
        if song.paused {
            // Coming to a hold takes only the frames the way down needs: none is skipped.
            want = want.min((song.flow * FLOW_FRAMES).ceil() as usize);
        }
        scratch.clear();
        scratch.resize(want * CHANNELS, 0.0);
        let fed = song.feed.read(scratch);
        for f in 0..fed.frames {
            let Some(song) = self.song.as_mut() else {
                return;
            };
            let level = self.gain * song.envelope(self.cursor) * song.flow;
            accum[f * CHANNELS] += scratch[f * CHANNELS] * level;
            accum[f * CHANNELS + 1] += scratch[f * CHANNELS + 1] * level;
            let step = if song.paused { -1.0 } else { 1.0 } / FLOW_FRAMES;
            song.flow = (song.flow + step).clamp(0.0, 1.0);
            song.mixed += 1;
            self.cursor += 1;
            self.step_gain();
        }
        if let Some(song) = self.song.as_mut().filter(|s| s.paused) {
            // The last step down may stop a rounding error short of rest.
            if song.flow * FLOW_FRAMES < 0.5 {
                song.flow = 0.0;
            }
        }
        let over = self.song.as_ref().is_some_and(|s| self.cursor >= s.end);
        // Out of frames for good, at its end, or let go of with nothing left to fade.
        if over || (fed.frames < want && fed.ended) || (fed.frames == 0 && self.remove_when_silent)
        {
            self.finished = true;
        }
    }
}

/// Sample-accurate click-free stereo mixer state.
#[derive(Default)]
pub struct MixerEngine {
    next_id: u64,
    channels: Vec<MixerChannel>,
    /// The loudest sample of the last rendered block, left and right, 0 to 1.
    peaks: [f32; 2],
    /// Frames between a block being mixed and being heard.
    latency: usize,
    /// Room for a song's block before it is mixed in.
    scratch: Vec<f32>,
    /// The latest mixed samples, for [`MixerEngine::bands`]: made the first time the bands are
    /// asked for, so a mix nobody looks at does no more work.
    meter: Option<Box<crate::bands::BandMeter>>,
}

impl MixerEngine {
    /// Adds a song that plays from `feed`, which was opened at `play.from`: it stops at
    /// `play.end`, fades in from the file's beginning and out to its end as `play` says, and
    /// plays at `play.volume`.
    pub fn add_song(&mut self, feed: Box<dyn PcmFeed>, play: &Play) -> u64 {
        self.next_id += 1;
        let id = self.next_id;
        let level = (play.volume as f32).clamp(0.0, 1.0);
        let end = if play.end.is_finite() {
            frames_at(play.end)
        } else {
            usize::MAX
        };
        self.channels.push(MixerChannel {
            id,
            clip: PcmClip {
                samples: Arc::new(Vec::new()),
            },
            cursor: frames_at(play.from),
            looping: false,
            gain: level,
            target_gain: level,
            step_per_frame: 0.0,
            remove_when_silent: false,
            finished: false,
            song: Some(Song {
                feed,
                end,
                fade_in: frames_at(play.fade_in),
                fade_out: if end == usize::MAX {
                    0
                } else {
                    frames_at(play.fade_out)
                },
                paused: false,
                flow: 1.0,
                mixed: 0,
            }),
        });
        id
    }

    /// Holds song `id` where it is (`true`) or lets it play on. False when `id` is not a song
    /// that plays.
    pub fn set_paused(&mut self, id: u64, paused: bool) -> bool {
        let song = self
            .channels
            .iter_mut()
            .find(|c| c.id == id && !c.finished)
            .and_then(|c| c.song.as_mut());
        match song {
            Some(song) => {
                song.paused = paused;
                true
            }
            None => false,
        }
    }

    /// Moves song `id` to `seconds` into its file: it plays on from `feed`, which was opened
    /// there. False when `id` is not a song that plays.
    pub fn move_song(&mut self, id: u64, feed: Box<dyn PcmFeed>, seconds: f64) -> bool {
        let Some(ch) = self.channels.iter_mut().find(|c| c.id == id && !c.finished) else {
            return false;
        };
        let Some(song) = ch.song.as_mut() else {
            return false;
        };
        song.feed = feed;
        song.mixed = 0;
        // It comes up from nothing at the new place, so the jump does not click.
        song.flow = 0.0;
        ch.cursor = frames_at(seconds);
        true
    }

    /// Tells the engine how late its blocks are heard, in frames: what the sink was sent and
    /// has not played yet. A song's place is reported that much behind what was mixed.
    pub fn set_latency(&mut self, frames: usize) {
        self.latency = frames;
    }

    /// How late the mix is heard, in seconds.
    #[must_use]
    pub fn latency(&self) -> f64 {
        self.latency as f64 / f64::from(SAMPLE_RATE)
    }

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
            song: None,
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

    /// Current playback position in seconds for channel `id`. A song is where it is heard,
    /// which is the sink's latency behind what was mixed: nowhere (`None`) until its first
    /// frames have come out of the sink.
    #[must_use]
    pub fn position(&self, id: u64) -> Option<f64> {
        let ch = self.channels.iter().find(|c| c.id == id)?;
        let frames = match &ch.song {
            Some(song) if song.mixed == 0 || song.mixed < self.latency => return None,
            Some(_) => ch.cursor.saturating_sub(self.latency),
            None => ch.cursor,
        };
        Some(frames as f64 / f64::from(SAMPLE_RATE))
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

    /// How loud each frequency band of the mix is, from its latest samples (see
    /// [`crate::bands`]). Silence once nothing is mixed. The first call starts keeping
    /// samples, so it reads silence until a block or two have been mixed.
    pub fn bands(&mut self) -> crate::bands::Bands {
        if self.channels.is_empty() {
            if let Some(m) = &mut self.meter {
                m.clear();
            }
            return [0.0; crate::bands::BANDS];
        }
        self.meter
            .get_or_insert_with(|| Box::new(crate::bands::BandMeter::new(SAMPLE_RATE)))
            .bands()
    }

    /// Renders `frames` interleaved stereo `i16` samples into `out` and prunes silent/ended channels.
    pub fn render_frames(&mut self, frames: usize, out: &mut Vec<i16>) {
        out.clear();
        out.resize(frames * CHANNELS, 0);
        let mut accum = vec![0.0_f32; frames * CHANNELS];
        for ch in &mut self.channels {
            if ch.song.is_some() && !ch.finished {
                ch.render_song(frames, &mut accum, &mut self.scratch);
                if ch.remove_when_silent && ch.gain <= 1e-4 && ch.target_gain <= 1e-4 {
                    ch.finished = true;
                }
                continue;
            }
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
                ch.step_gain();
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
        if let Some(m) = &mut self.meter {
            m.push(
                accum
                    .chunks_exact(CHANNELS)
                    .map(|f| 0.5 * (f[0].clamp(-1.0, 1.0) + f[1].clamp(-1.0, 1.0))),
            );
        }
    }
}

/// Decoder seam for [`MixedAudioOut`] (runs `ffmpeg` in production, instant synthetic PCM in tests).
pub type ClipDecoder = Arc<dyn Fn(&Path) -> Result<PcmClip, String> + Send + Sync>;

/// Thread-backed [`AudioOut`] powered by [`MixerEngine`].
pub struct MixedAudioOut {
    engine: Arc<Mutex<MixerEngine>>,
    decoder: ClipDecoder,
    /// How a song is opened, when this mixer plays songs: what is not a loop then comes from a
    /// feed, a piece at a time, instead of being decoded whole.
    songs: Option<SongOpener>,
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
                .spawn(move || super::sink::pump_system_sink(&eng, &stp, &tools_bg))
                .ok()
        } else {
            None
        };
        Self {
            engine,
            decoder,
            songs: None,
            available: avail,
            stop,
            worker,
        }
    }

    /// [`MixedAudioOut::open_system`] for a show's songs: each is decoded by its own `ffmpeg`
    /// as it plays ([`FfmpegFeed`]), so it starts at once however long it is, and can be held
    /// and moved.
    #[must_use]
    pub fn open_system_songs() -> Self {
        let tools = Tools::from_env();
        let mut out = Self::open_system();
        out.songs = Some(Arc::new(move |path: &Path, from: f64| {
            Ok(Box::new(FfmpegFeed::open(&tools, path, from)) as Box<dyn PcmFeed>)
        }));
        out
    }

    /// Creates a headless mixer driven in-process for deterministic tests.
    #[must_use]
    pub fn headless(decoder: ClipDecoder) -> Self {
        Self {
            engine: Arc::new(Mutex::new(MixerEngine::default())),
            decoder,
            songs: None,
            available: true,
            stop: Arc::new(AtomicBool::new(false)),
            worker: None,
        }
    }

    /// A headless mixer that plays songs as [`MixedAudioOut::open_system_songs`] does, each
    /// fed from the clip `decoder` makes of its file.
    #[must_use]
    pub fn headless_songs(decoder: ClipDecoder) -> Self {
        let clips = Arc::clone(&decoder);
        let mut out = Self::headless(decoder);
        out.songs = Some(Arc::new(move |path: &Path, from: f64| {
            Ok(Box::new(ClipFeed::new(clips(path)?, from)) as Box<dyn PcmFeed>)
        }));
        out
    }

    /// Renders `frames` synchronously through the underlying [`MixerEngine`] (for tests).
    #[must_use]
    pub fn render_block(&self, frames: usize) -> Vec<i16> {
        let mut out = Vec::new();
        self.engine().render_frames(frames, &mut out);
        out
    }

    /// Number of active channels inside the mixer.
    #[must_use]
    pub fn active_channels(&self) -> usize {
        self.engine().active_count()
    }

    /// Tells a headless mixer how late its sound is heard, in seconds, as the real sink tells
    /// the real one (for tests).
    pub fn set_latency(&self, seconds: f64) {
        self.engine().set_latency(frames_at(seconds));
    }

    fn engine(&self) -> std::sync::MutexGuard<'_, MixerEngine> {
        self.engine.lock().unwrap_or_else(PoisonError::into_inner)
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
        if let Some(open) = self.songs.as_ref().filter(|_| !play.looping) {
            let feed = open(path, play.from.max(0.0))?;
            let id = self.engine().add_song(feed, play);
            return Ok(Box::new(MixedVoice {
                engine: Arc::clone(&self.engine),
                id,
                song: Some((Arc::clone(open), path.to_path_buf())),
            }));
        }
        let clip = (self.decoder)(path)?;
        let id = self
            .engine()
            .add_clip(clip, play.looping, play.volume as f32, play.fade_in);
        Ok(Box::new(MixedVoice {
            engine: Arc::clone(&self.engine),
            id,
            song: None,
        }))
    }

    fn available(&self) -> bool {
        self.available
    }

    fn levels(&self) -> Option<[f32; 2]> {
        Some(self.engine().peaks())
    }

    fn bands(&self) -> Option<crate::bands::Bands> {
        Some(self.engine().bands())
    }

    fn live(&self) -> bool {
        true
    }
}

struct MixedVoice {
    engine: Arc<Mutex<MixerEngine>>,
    id: u64,
    /// How to open its file at another place, when it is a song.
    song: Option<(SongOpener, PathBuf)>,
}

impl MixedVoice {
    fn engine(&self) -> std::sync::MutexGuard<'_, MixerEngine> {
        self.engine.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Voice for MixedVoice {
    fn position(&self) -> Option<f64> {
        self.engine().position(self.id)
    }

    fn finished(&mut self) -> bool {
        self.engine().is_finished(self.id)
    }

    fn set_volume(&mut self, volume: f64) -> bool {
        self.set_volume_over(volume, 0.08)
    }

    fn set_volume_over(&mut self, volume: f64, fade_secs: f64) -> bool {
        self.engine().set_gain(self.id, volume as f32, fade_secs)
    }

    fn set_paused(&mut self, paused: bool) -> bool {
        self.engine().set_paused(self.id, paused)
    }

    fn seek(&mut self, seconds: f64) -> bool {
        let Some((open, path)) = &self.song else {
            return false;
        };
        let seconds = seconds.max(0.0);
        // Opened before the engine is locked: the mix is never held up by a file.
        let Ok(feed) = open(path, seconds) else {
            return false;
        };
        self.engine().move_song(self.id, feed, seconds)
    }
}

impl Drop for MixedVoice {
    fn drop(&mut self) {
        self.engine().fade_out(self.id, 0.04);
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
    fn the_mix_says_how_loud_each_band_of_it_is() {
        use crate::bands::BANDS;
        let mut mix = MixerEngine::default();
        assert!(mix.bands().iter().all(|v| *v < 1e-6), "nothing plays");
        // A second of an 80 Hz tone, which loops without a seam.
        let samples: Vec<f32> = (0..48_000)
            .flat_map(|k| {
                let v =
                    (0.5 * (std::f64::consts::TAU * 80.0 * f64::from(k) / 48_000.0).sin()) as f32;
                [v, v]
            })
            .collect();
        mix.add_clip(
            PcmClip {
                samples: Arc::new(samples),
            },
            true,
            1.0,
            0.0,
        );
        assert!(mix.bands().iter().all(|v| *v < 1e-6), "no samples kept yet");
        let mut buf = Vec::new();
        mix.render_frames(4096, &mut buf);
        let bands = mix.bands();
        assert_eq!(bands.len(), BANDS);
        assert!(
            bands[..4].iter().copied().fold(0.0, f32::max) > 0.5,
            "{bands:?}"
        );
        assert!(bands[6..].iter().all(|v| *v < 0.05), "{bands:?}");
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
