//! Where the mixer's sound goes: one `ffplay` child that plays a stream piped to it, and the
//! thread that feeds it.
//!
//! The stream is a WAV file that never ends, so `ffplay` reads the format from its header: the
//! options that used to name the channels of raw samples (`-ac 2`) are gone from newer ffmpegs,
//! and a header is understood by all of them. `ffplay` says where it is several times a second
//! (`-stats`); how far that is behind what was written is how late the mix is heard, which the
//! mixer takes off the place it reports for a song, so the show's cues are kept in step with
//! what is heard and not with what was sent.

use super::feed::SongOpener;
use super::mixer::{MixerEngine, BLOCK_FRAMES, CHANNELS, SAMPLE_RATE};
use super::player::Voice;
use crate::video::Tools;
use lumap_core::room_sound::{
    downmix_frame_to_mono, downmix_frame_to_stereo, downmix_stereo_to_mono_safe, Layout, Place,
    SpeakerSetup, SpeakerTopology,
};
use std::f64::consts::TAU;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

#[path = "sink_close.rs"]
mod close;
use close::OutSink;

/// Decoded interleaved stereo `f32` PCM clip at [`SAMPLE_RATE`].
#[derive(Debug, Clone, PartialEq)]
pub struct PcmClip {
    /// Interleaved L/R frames (`len == frames * 2`).
    pub samples: Arc<Vec<f32>>,
}

impl PcmClip {
    /// Creates a [`PcmClip`] from interleaved stereo samples at [`SAMPLE_RATE`].
    #[must_use]
    pub fn from_stereo(samples: Vec<f32>) -> Self {
        Self {
            samples: Arc::new(samples),
        }
    }

    /// Creates a [`PcmClip`] by duplicating mono samples into interleaved stereo.
    #[must_use]
    pub fn from_mono(mono: &[f32]) -> Self {
        let mut samples = Vec::with_capacity(mono.len() * CHANNELS);
        for &s in mono {
            samples.extend([s, s]);
        }
        Self {
            samples: Arc::new(samples),
        }
    }

    /// Total stereo frame count.
    #[must_use]
    pub fn frames(&self) -> usize {
        self.samples.len() / CHANNELS
    }
}

/// The longest a sound may take to decode before ffmpeg is stopped.
pub const DECODE_TIMEOUT: Duration = Duration::from_mins(1);

/// Decodes `path` to interleaved stereo `48 kHz` `f32` PCM via `ffmpeg`, stopping it after
/// [`DECODE_TIMEOUT`].
pub fn decode_ffmpeg(tools: &Tools, path: &Path) -> Result<PcmClip, String> {
    crate::local_path::check_file(path)?;
    let mut command = crate::live_input::background(&tools.ffmpeg);
    command
        .args(["-hide_banner", "-loglevel", "error"])
        .args(crate::local_path::ONLY_FILES)
        .arg("-i")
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
        .stdin(Stdio::null());
    let out = super::run_limited(&mut command, DECODE_TIMEOUT, path, &tools.ffmpeg)
        .map_err(|e| format!("ffmpeg decode failed: {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(format!("ffmpeg decode failed: {}", err.trim()));
    }
    let mut samples: Vec<f32> = out
        .stdout
        .chunks_exact(2)
        .map(|c| f32::from(i16::from_le_bytes([c[0], c[1]])) / 32768.0)
        .collect();
    if samples.len() < CHANNELS {
        samples.resize(CHANNELS, 0.0);
    }
    Ok(PcmClip::from_stereo(samples))
}

/// Blocks the sink is kept ahead of the clock (about 32 ms), so a late wake of the feeding
/// thread is never heard.
const LEAD_BLOCKS: u64 = 3;
/// The most blocks written in one go: after a long stall the clock is caught up with, not the
/// backlog played in a burst.
const MAX_BURST: u64 = 12;
/// How often the feeding thread looks at the clock.
const WAKE: Duration = Duration::from_millis(4);

/// Pluggable PCM output sink (real `ffplay` pipe in production, [`CaptureSink`] in tests).
pub trait PcmSink: Send {
    /// Writes one interleaved `s16le` stereo block.
    fn write_s16(&mut self, bytes: &[u8]) -> Result<(), String>;
    /// Seconds of what was written that have been heard so far; `None` when the sink cannot
    /// tell (or has not started to play).
    fn played(&self) -> Option<f64> {
        None
    }
}

/// `KSDATAFORMAT_SUBTYPE_PCM` (`00000001-0000-0010-8000-00aa00389b71`).
const KSDATAFORMAT_SUBTYPE_PCM: [u8; 16] = [
    0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x10, 0x00, 0x80, 0x00, 0x00, 0xAA, 0x00, 0x38, 0x9B, 0x71,
];

/// The header of a 16-bit stereo WAV stream at [`SAMPLE_RATE`] whose length is not known: both
/// sizes are the largest there is, which players take as "until the pipe closes".
#[must_use]
pub fn wav_stream_header() -> [u8; 44] {
    let mut h = [0u8; 44];
    h.copy_from_slice(&wav_stream_header_for(SpeakerTopology::Stereo));
    h
}

/// WAV stream header at [`SAMPLE_RATE`] for any [`SpeakerTopology`]: 44-byte plain PCM for
/// mono/stereo, and 68-byte `WAVE_FORMAT_EXTENSIBLE` with `dwChannelMask` for 4.0 / 5.1 / 7.1.
#[must_use]
pub fn wav_stream_header_for(topology: SpeakerTopology) -> Vec<u8> {
    let channels = topology.pcm_channels() as u16;
    let block = channels * 2;
    let byte_rate = SAMPLE_RATE * u32::from(block);
    let extensible = topology.is_extensible_wav();
    let fmt_size: u32 = if extensible { 40 } else { 16 };
    let mut h = Vec::with_capacity(if extensible { 68 } else { 44 });
    h.extend_from_slice(b"RIFF");
    h.extend_from_slice(&u32::MAX.to_le_bytes());
    h.extend_from_slice(b"WAVEfmt ");
    h.extend_from_slice(&fmt_size.to_le_bytes());
    h.extend_from_slice(&(if extensible { 0xFFFEu16 } else { 1u16 }).to_le_bytes());
    h.extend_from_slice(&channels.to_le_bytes());
    h.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    h.extend_from_slice(&byte_rate.to_le_bytes());
    h.extend_from_slice(&block.to_le_bytes());
    h.extend_from_slice(&16u16.to_le_bytes());
    if extensible {
        h.extend_from_slice(&22u16.to_le_bytes());
        h.extend_from_slice(&16u16.to_le_bytes());
        h.extend_from_slice(&topology.channel_mask().to_le_bytes());
        h.extend_from_slice(&KSDATAFORMAT_SUBTYPE_PCM);
    }
    h.extend_from_slice(b"data");
    h.extend_from_slice(&u32::MAX.to_le_bytes());
    h
}

/// Persistent `ffplay -f wav -nodisp -i pipe:0` output stream. It ends by itself once its pipe
/// is closed and it has played what it was sent (`-autoexit`).
pub struct FfplaySink {
    /// `None` once let go of (see `sink_close.rs`).
    child: Option<Child>,
    stdin: Option<ChildStdin>,
    /// Bytes in one frame of the stream.
    frame_bytes: usize,
    /// The newest place `ffplay` said it was at, and when it said so.
    heard: Arc<Mutex<Option<(Instant, f64)>>>,
}

impl FfplaySink {
    /// Opens a persistent stereo `ffplay` pipe and sends it the stream's header.
    pub fn open(tools: &Tools) -> Result<Self, String> {
        Self::open_with(tools, SpeakerTopology::Stereo, None)
    }

    /// Opens a persistent `ffplay` pipe for `topology` and optional `device` (`SDL_AUDIO_DEVICE_NAME`).
    pub fn open_with(
        tools: &Tools,
        topology: SpeakerTopology,
        device: Option<&str>,
    ) -> Result<Self, String> {
        let program = super::ffplay(tools);
        let mut cmd = crate::live_input::background(&program);
        if let Some(dev) = device.filter(|d| !d.trim().is_empty()) {
            cmd.env("SDL_AUDIO_DEVICE_NAME", dev);
        }
        let mut child = cmd
            .args([
                "-hide_banner",
                "-loglevel",
                "error",
                "-stats",
                "-nodisp",
                "-autoexit",
            ])
            .args(["-f", "wav", "-i", "pipe:0"])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("ffplay sink failed: {e}"))?;
        let heard = Arc::new(Mutex::new(None));
        if let Some(stderr) = child.stderr.take() {
            let heard = Arc::clone(&heard);
            let _ = std::thread::Builder::new()
                .name("lumap-mixer-clock".into())
                .spawn(move || super::player::follow(stderr, &heard));
        }
        let Some(mut stdin) = child.stdin.take() else {
            let _ = child.kill();
            let _ = child.wait();
            return Err("ffplay sink stdin unavailable".to_string());
        };
        if let Err(e) = stdin.write_all(&wav_stream_header_for(topology)) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!("ffplay sink write failed: {e}"));
        }
        Ok(Self {
            child: Some(child),
            stdin: Some(stdin),
            frame_bytes: topology.pcm_channels().max(1) * 2,
            heard,
        })
    }
}

impl PcmSink for FfplaySink {
    fn write_s16(&mut self, bytes: &[u8]) -> Result<(), String> {
        self.stdin
            .as_mut()
            .ok_or_else(|| "ffplay sink closed".to_string())?
            .write_all(bytes)
            .map_err(|e| format!("ffplay sink write failed: {e}"))
    }

    fn played(&self) -> Option<f64> {
        let (at, position) = (*self.heard.lock().unwrap_or_else(PoisonError::into_inner))?;
        // Between two reports it plays on; past half a second without one it has not.
        Some(position + at.elapsed().min(Duration::from_millis(500)).as_secs_f64())
    }
}

impl OutSink for FfplaySink {
    fn close(mut self: Box<Self>, unheard: usize) {
        let tail = (close::TAIL.as_secs_f64() * f64::from(SAMPLE_RATE)) as usize;
        let _ = self.write_s16(&vec![0; tail * self.frame_bytes]);
        drop(self.stdin.take());
        if let Some(child) = self.child.take() {
            close::let_finish(child, close::close_within(unheard + tail));
        }
    }
}

impl Drop for FfplaySink {
    /// A sink dropped without being closed (it would not take what it was sent) is stopped.
    fn drop(&mut self) {
        if let Some(child) = self.child.as_mut() {
            close::Player::stop(child);
        }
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

/// How many blocks to write now, `elapsed` seconds after the sink opened with `written` frames
/// sent so far: enough to be `LEAD_BLOCKS` ahead of the clock, and never more than
/// `MAX_BURST`. Feeding by the clock (and not "a block, then sleep a block") is what keeps
/// the mix at the speed of real time: a sleep is always a little long, and a mix that falls
/// behind is heard as gaps and drifts from the show's cues.
#[must_use]
pub fn blocks_due(elapsed: f64, written: u64) -> u64 {
    let block = BLOCK_FRAMES as u64;
    let wanted = (elapsed.max(0.0) * f64::from(SAMPLE_RATE)) as u64 + LEAD_BLOCKS * block;
    (wanted.saturating_sub(written) / block).min(MAX_BURST)
}

/// How many frames of what was written are still to be heard: everything, until the sink says
/// where it is.
#[must_use]
pub fn frames_unheard(written: u64, played: Option<f64>) -> usize {
    let heard = played.map_or(0, |p| (p.max(0.0) * f64::from(SAMPLE_RATE)) as u64);
    usize::try_from(written.saturating_sub(heard)).unwrap_or(usize::MAX)
}

/// How long a sink that was lost, or would not open, is left alone before another is tried: an
/// `ffplay` that will not run must not be started over and over.
const RETRY: Duration = Duration::from_secs(1);

/// Opens the sink for a speaker topology and output device.
type OpenSink<'a> = dyn Fn(SpeakerTopology, Option<&str>) -> Result<Box<dyn OutSink>, String> + 'a;

/// An open sink, and the clock it is fed by. Let go of, it closes its sink gently, so what was
/// written is heard to the end (see `sink_close.rs`).
struct Feeding {
    /// `None` when `ffplay` would not start or has gone: the mix is rendered all the same, so
    /// songs go on and end, and another start is tried later.
    sink: Option<Box<dyn OutSink>>,
    topology: SpeakerTopology,
    device: Option<String>,
    since: Instant,
    written: u64,
    /// When the sink was lost.
    lost: Option<Instant>,
}

impl Feeding {
    fn open(open: &OpenSink<'_>, topology: SpeakerTopology, device: Option<String>) -> Self {
        let sink = open(topology, device.as_deref()).ok();
        Self {
            lost: sink.is_none().then(Instant::now),
            sink,
            topology,
            device,
            since: Instant::now(),
            written: 0,
        }
    }

    /// Writes the blocks that are due. False when it is time to open another sink.
    fn feed(
        &mut self,
        engine: &Mutex<MixerEngine>,
        pcm: &mut Vec<i16>,
        bytes: &mut Vec<u8>,
    ) -> bool {
        let block = BLOCK_FRAMES as u64;
        let mut elapsed = self.since.elapsed().as_secs_f64();
        let wanted = (elapsed * f64::from(SAMPLE_RATE)) as u64 + LEAD_BLOCKS * block;
        let behind = wanted.saturating_sub(self.written);
        if behind > MAX_BURST * block {
            // Far behind (the computer slept, or stalled): take up from now, and leave what
            // was missed unplayed.
            let skip = (behind - MAX_BURST * block) as f64 / f64::from(SAMPLE_RATE);
            self.since += Duration::from_secs_f64(skip);
            elapsed -= skip;
        }
        for _ in 0..blocks_due(elapsed, self.written) {
            {
                let mut guard = engine.lock().unwrap_or_else(PoisonError::into_inner);
                let played = self.sink.as_ref().and_then(|s| s.played());
                guard.set_latency(if self.sink.is_some() {
                    frames_unheard(self.written, played)
                } else {
                    0
                });
                guard.render_frames(BLOCK_FRAMES, pcm);
            }
            self.written += block;
            let Some(sink) = self.sink.as_mut() else {
                continue;
            };
            bytes.clear();
            for s in pcm.iter() {
                bytes.extend_from_slice(&s.to_le_bytes());
            }
            if sink.write_s16(bytes).is_err() {
                self.sink = None;
                self.lost = Some(Instant::now());
            }
        }
        self.lost.is_none_or(|at| at.elapsed() < RETRY)
    }
}

impl Drop for Feeding {
    fn drop(&mut self) {
        if let Some(sink) = self.sink.take() {
            let unheard = frames_unheard(self.written, sink.played());
            sink.close(unheard);
        }
    }
}

/// Feeds the mixer's blocks to `ffplay` by the clock for as long as something plays, and lets
/// the sink go when nothing does.
pub(super) fn pump_system_sink(engine: &Mutex<MixerEngine>, stop: &AtomicBool, tools: &Tools) {
    pump_with(engine, stop, &|topology, device| {
        FfplaySink::open_with(tools, topology, device).map(|s| Box::new(s) as Box<dyn OutSink>)
    });
}

/// [`pump_system_sink`] through the sinks `open` makes.
fn pump_with(engine: &Mutex<MixerEngine>, stop: &AtomicBool, open: &OpenSink<'_>) {
    let mut feeding: Option<Feeding> = None;
    let mut pcm = Vec::new();
    let mut bytes = Vec::with_capacity(BLOCK_FRAMES * CHANNELS * 2);
    let mut applied_ver = u64::MAX;
    while !stop.load(Ordering::Relaxed) {
        let ver = lumap_core::room_sound::active_speaker_setup_version();
        let (active, topology, device) = {
            let mut guard = engine.lock().unwrap_or_else(PoisonError::into_inner);
            if ver != applied_ver {
                applied_ver = ver;
                guard.set_speaker_setup(lumap_core::room_sound::active_speaker_setup());
            }
            (
                guard.active_count() > 0,
                guard.output_topology(),
                guard.output_device().map(str::to_string),
            )
        };
        if !active {
            feeding = None;
            std::thread::sleep(Duration::from_millis(12));
            continue;
        }
        if feeding
            .as_ref()
            .is_some_and(|f| f.topology != topology || f.device != device)
        {
            feeding = None;
        }
        let fed = feeding.get_or_insert_with(|| Feeding::open(open, topology, device));
        if !fed.feed(engine, &mut pcm, &mut bytes) {
            feeding = None;
        }
        std::thread::sleep(WAKE);
    }
}

#[allow(clippy::too_many_arguments)]
fn synth_burst(
    sample_rate: u32,
    total_secs: f32,
    hits: usize,
    spacing: f32,
    len_secs: f32,
    f1: f32,
    f2: f32,
    decay: f32,
    attack: f32,
    amp: f32,
) -> Vec<f32> {
    let sr = sample_rate.max(8_000) as f32;
    let total = (total_secs * sr) as usize;
    let len = (len_secs * sr) as usize;
    let mut out = vec![0.0_f32; total];
    for hit in 0..hits {
        let start = (hit as f32 * spacing * sr) as usize;
        for i in 0..len.min(total.saturating_sub(start)) {
            let t = i as f32 / sr;
            let env = (-t * decay).exp() * (t * attack).min(1.0);
            let tone = (std::f32::consts::TAU * f1 * t).sin() * 0.7
                + (std::f32::consts::TAU * f2 * t).sin() * 0.3;
            out[start + i] = tone * env * amp;
        }
    }
    out
}

/// Generates a gentle three-knock mono test clip at `sample_rate` (capped at `gain`, safe for ears).
#[must_use]
pub fn synthesize_knock_mono(sample_rate: u32, gain: f32) -> Vec<f32> {
    synth_burst(
        sample_rate,
        0.72,
        3,
        0.22,
        0.11,
        310.0,
        620.0,
        42.0,
        250.0,
        gain.clamp(0.0, 0.75),
    )
}

/// Generates a soft chime bell mono clip at `sample_rate` for the end-of-calibration room walk.
#[must_use]
pub fn synthesize_bell_mono(sample_rate: u32, gain: f32) -> Vec<f32> {
    synth_burst(
        sample_rate,
        0.45,
        1,
        0.0,
        0.45,
        660.0,
        1320.0,
        8.0,
        160.0,
        gain.clamp(0.0, 0.65),
    )
}

/// 15 ms delay in frames at 48 kHz for "Songs all round".
const SONG_SURROUND_DELAY_FRAMES: usize = 720;
/// -6 dB amplitude multiplier for "Songs all round".
const SONG_SURROUND_GAIN: f32 = 0.501_187_2;
/// -10 dB amplitude multiplier for <80 Hz LFE crossover.
const LFE_GAIN: f32 = 0.316_227_77;

/// Multi-channel speaker bed routing, LFE 80 Hz crossover, and "Songs all round" delay state.
pub(super) struct SurroundBus {
    pub(super) setup: Option<SpeakerSetup>,
    pub(super) device: Option<String>,
    dir_map: Vec<(usize, f32)>,
    lfe_lp_state: f32,
    lfe_alpha: f32,
    song_delay_buf: Vec<[f32; 2]>,
    song_delay_pos: usize,
}

impl Default for SurroundBus {
    fn default() -> Self {
        let lfe_alpha = (1.0 - (-TAU * 80.0 / f64::from(SAMPLE_RATE)).exp()) as f32;
        Self {
            setup: None,
            device: None,
            dir_map: Vec::new(),
            lfe_lp_state: 0.0,
            lfe_alpha,
            song_delay_buf: vec![[0.0; 2]; SONG_SURROUND_DELAY_FRAMES],
            song_delay_pos: 0,
        }
    }
}

impl SurroundBus {
    pub(super) fn set_setup(&mut self, setup: Option<SpeakerSetup>) -> Option<Layout> {
        let layout = setup.as_ref().map(|s| {
            let (layout, map) = s.to_directional_layout();
            self.dir_map = map;
            layout
        });
        if setup.is_none() {
            self.dir_map.clear();
        }
        self.setup = setup;
        layout
    }

    pub(super) fn topology(&self) -> SpeakerTopology {
        self.setup
            .as_ref()
            .map_or(SpeakerTopology::Stereo, |s| s.topology)
    }

    pub(super) fn out_channels(&self, layout: &Layout) -> usize {
        self.setup.as_ref().map_or_else(
            || layout.channels().max(1),
            |s| s.topology.pcm_channels().max(1),
        )
    }

    pub(super) fn mix_placed_frame(&self, dst: &mut [f32], dir_frame: &[f32]) {
        for (&(ch_idx, level), &sample) in self.dir_map.iter().zip(dir_frame) {
            if let Some(slot) = dst.get_mut(ch_idx) {
                *slot += sample * level;
            }
        }
    }

    pub(super) fn mix_song_frame(
        &mut self,
        dst: &mut [f32],
        frame: &[f32],
        feed_ch: usize,
        level: f32,
    ) {
        if feed_ch > 2 {
            let src_topo = SpeakerTopology::from_channels_and_mask(feed_ch as u16, 0);
            if dst.len() == 1 {
                dst[0] += downmix_frame_to_mono(frame, src_topo) * level;
            } else if dst.len() == 2 {
                let [l, r] = downmix_frame_to_stereo(frame, src_topo);
                dst[0] += l * level;
                dst[1] += r * level;
            } else {
                for (c, slot) in dst.iter_mut().enumerate() {
                    *slot += frame.get(c).copied().unwrap_or(0.0) * level;
                }
                if dst.len() == 6 && feed_ch >= 8 {
                    const W: f32 = std::f32::consts::FRAC_1_SQRT_2;
                    dst[4] += frame.get(6).copied().unwrap_or(0.0) * W * level;
                    dst[5] += frame.get(7).copied().unwrap_or(0.0) * W * level;
                }
            }
            return;
        }
        let l = frame.first().copied().unwrap_or(0.0) * level;
        let r = frame.get(1).copied().unwrap_or(l) * level;
        if dst.len() == 1 {
            dst[0] += downmix_stereo_to_mono_safe(l, r);
            return;
        }
        if dst.len() >= 2 {
            dst[0] += l;
            dst[1] += r;
        }
        if let Some(setup) = self
            .setup
            .as_ref()
            .filter(|s| s.songs_all_round && dst.len() > 2)
        {
            let delayed = self.song_delay_buf[self.song_delay_pos];
            self.song_delay_buf[self.song_delay_pos] = [l, r];
            self.song_delay_pos = (self.song_delay_pos + 1) % self.song_delay_buf.len();
            for sp in &setup.speakers {
                if sp.omitted || sp.is_lfe || sp.channel_index < 2 || sp.channel_index >= dst.len()
                {
                    continue;
                }
                let angle = setup.effective_angle(sp);
                let src = if angle < -10.0 {
                    delayed[0]
                } else if angle > 10.0 {
                    delayed[1]
                } else {
                    0.5 * (delayed[0] + delayed[1])
                };
                let trim = (sp.level as f32).clamp(0.0, 1.5);
                dst[sp.channel_index] += src * SONG_SURROUND_GAIN * trim;
            }
        }
    }

    pub(super) fn finalize_block(
        &mut self,
        accum: &mut [f32],
        out_ch: usize,
        out: &mut [i16],
        meter: Option<&mut Box<crate::bands::BandMeter>>,
    ) -> [f32; 2] {
        let mut peaks = [0.0_f32; 2];
        if self.setup.is_some() {
            self.apply_lfe_and_downmix_peaks(accum, out_ch, out, &mut peaks);
        } else {
            for (i, (dst, src)) in out.iter_mut().zip(accum.iter()).enumerate() {
                let sample = src.clamp(-1.0, 1.0);
                let ch = i % out_ch;
                if ch < 2 {
                    peaks[ch] = peaks[ch].max(sample.abs());
                }
                *dst = (sample * 32767.0).round() as i16;
            }
            if out_ch == 1 {
                peaks[1] = peaks[0];
            }
        }
        if let Some(m) = meter {
            let topo = self.topology();
            if self.setup.is_some() && out_ch > 2 {
                m.push(accum.chunks_exact(out_ch).map(|f| {
                    let st = downmix_frame_to_stereo(f, topo);
                    0.5 * (st[0] + st[1])
                }));
            } else {
                let inv = 1.0 / out_ch as f32;
                m.push(
                    accum
                        .chunks_exact(out_ch)
                        .map(|f| f.iter().map(|s| s.clamp(-1.0, 1.0)).sum::<f32>() * inv),
                );
            }
        }
        peaks
    }

    fn apply_lfe_and_downmix_peaks(
        &mut self,
        accum: &mut [f32],
        out_ch: usize,
        out: &mut [i16],
        peaks: &mut [f32; 2],
    ) {
        let Some(setup) = &self.setup else {
            return;
        };
        let lfe_idx = setup
            .speakers
            .iter()
            .find(|s| s.is_lfe && !s.omitted)
            .map(|s| s.channel_index);
        let dir_count = setup
            .speakers
            .iter()
            .filter(|s| !s.is_lfe && !s.omitted)
            .count()
            .max(1) as f32;
        for (f, frame) in accum.chunks_exact_mut(out_ch).enumerate() {
            if let Some(lfe) = lfe_idx.filter(|&i| i < out_ch) {
                let sum: f32 = frame
                    .iter()
                    .enumerate()
                    .filter(|&(c, _)| c != lfe)
                    .map(|(_, &v)| v)
                    .sum();
                let mono = sum / dir_count;
                self.lfe_lp_state += self.lfe_alpha * (mono - self.lfe_lp_state);
                frame[lfe] += self.lfe_lp_state * LFE_GAIN;
            }
            let st = downmix_frame_to_stereo(frame, setup.topology);
            peaks[0] = peaks[0].max(st[0].abs().min(1.0));
            peaks[1] = peaks[1].max(st[1].abs().min(1.0));
            for (c, &src) in frame.iter().enumerate() {
                out[f * out_ch + c] = (src.clamp(-1.0, 1.0) * 32767.0).round() as i16;
            }
        }
    }
}

pub(super) struct MixedVoice {
    pub(super) engine: Arc<Mutex<MixerEngine>>,
    pub(super) id: u64,
    pub(super) song: Option<(SongOpener, PathBuf)>,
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
    fn set_soft_paused(&mut self, paused: bool, fade_secs: f64) -> bool {
        self.engine().set_soft_paused(self.id, paused, fade_secs)
    }
    fn is_buffering(&self) -> bool {
        self.engine().is_buffering(self.id)
    }
    fn seek(&mut self, seconds: f64) -> bool {
        let Some((open, path)) = &self.song else {
            return false;
        };
        let seconds = seconds.max(0.0);
        let Ok(feed) = open(path, seconds) else {
            return false;
        };
        self.engine().move_song(self.id, feed, seconds)
    }
    fn set_place(&mut self, place: Place) -> bool {
        self.engine().set_place(self.id, place)
    }
    fn set_lowpass_hz(&mut self, hz: f64) -> bool {
        self.engine().set_lowpass_hz(self.id, hz)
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

    #[test]
    fn the_stream_header_says_stereo_16_bit_48k_of_unknown_length() {
        let h = wav_stream_header();
        assert_eq!(&h[0..4], b"RIFF");
        assert_eq!(&h[8..16], b"WAVEfmt ");
        assert_eq!(u16::from_le_bytes([h[20], h[21]]), 1, "plain PCM");
        assert_eq!(u16::from_le_bytes([h[22], h[23]]), 2, "stereo");
        assert_eq!(u32::from_le_bytes([h[24], h[25], h[26], h[27]]), 48_000);
        assert_eq!(
            u32::from_le_bytes([h[28], h[29], h[30], h[31]]),
            192_000,
            "bytes a second"
        );
        assert_eq!(u16::from_le_bytes([h[32], h[33]]), 4, "bytes a frame");
        assert_eq!(u16::from_le_bytes([h[34], h[35]]), 16, "bits a sample");
        assert_eq!(&h[36..40], b"data");
        assert_eq!(h[4..8], [0xff; 4]);
        assert_eq!(h[40..44], [0xff; 4]);
    }

    #[test]
    fn the_sink_is_fed_by_the_clock_a_little_ahead_and_never_in_a_long_burst() {
        // Just opened: the lead.
        assert_eq!(blocks_due(0.0, 0), 3);
        // The lead is there: nothing until the clock has moved a block.
        assert_eq!(blocks_due(0.0, 3 * 512), 0);
        assert_eq!(blocks_due(0.010, 3 * 512), 0, "480 frames: not a block yet");
        assert_eq!(blocks_due(0.012, 3 * 512), 1, "576 frames");
        // One second in with one second written: the lead again.
        assert_eq!(blocks_due(1.0, 48_000), 3);
        // Far behind: a bounded burst. Ahead, or a clock that ran backwards: nothing.
        assert_eq!(blocks_due(60.0, 0), 12);
        assert_eq!(blocks_due(1.0, 96_000), 0);
        assert_eq!(blocks_due(-5.0, 3 * 512), 0);
    }

    #[test]
    fn what_was_written_and_not_yet_played_is_how_late_the_mix_is_heard() {
        assert_eq!(frames_unheard(4800, None), 4800, "not playing yet");
        assert_eq!(frames_unheard(48_000, Some(0.75)), 12_000);
        assert_eq!(frames_unheard(48_000, Some(-0.02)), 48_000);
        assert_eq!(frames_unheard(48_000, Some(2.0)), 0, "never negative");
    }

    #[test]
    fn the_capture_sink_keeps_what_it_is_sent_and_has_no_clock() {
        let mut sink = CaptureSink::default();
        sink.write_s16(&[1, 0, 0xff, 0xff, 7]).unwrap();
        assert_eq!(sink.snapshot(), [1, -1]);
        assert_eq!(sink.played(), None);
    }

    #[test]
    fn extensible_headers_for_2_6_and_8_channels_match_known_good_wav_bytes() {
        assert_eq!(
            wav_stream_header_for(SpeakerTopology::Stereo),
            wav_stream_header()
        );
        // 5.1 (6ch) extensible fmt chunk matches ffmpeg's WAVEFORMATEXTENSIBLE output.
        let h6 = wav_stream_header_for(SpeakerTopology::Surround51);
        assert_eq!(h6.len(), 68);
        assert_eq!(
            &h6[12..60],
            &[
                b'f', b'm', b't', b' ', 0x28, 0x00, 0x00, 0x00, 0xFE, 0xFF, 0x06, 0x00, 0x80, 0xBB,
                0x00, 0x00, 0x00, 0xCA, 0x08, 0x00, 0x0C, 0x00, 0x10, 0x00, 0x16, 0x00, 0x10, 0x00,
                0x3F, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x10, 0x00, 0x80, 0x00,
                0x00, 0xAA, 0x00, 0x38, 0x9B, 0x71,
            ]
        );
        assert_eq!(&h6[60..64], b"data");

        // 7.1 (8ch) extensible fmt chunk matches ffmpeg's 7.1 channel mask (0x063F).
        let h8 = wav_stream_header_for(SpeakerTopology::Surround71);
        assert_eq!(h8.len(), 68);
        assert_eq!(u16::from_le_bytes([h8[22], h8[23]]), 8);
        assert_eq!(u32::from_le_bytes([h8[40], h8[41], h8[42], h8[43]]), 0x063F);

        let knock = synthesize_knock_mono(48_000, 0.45);
        assert!(!knock.is_empty() && knock.iter().all(|s| s.abs() <= 0.45));
        let bell = synthesize_bell_mono(48_000, 0.4);
        assert!(!bell.is_empty() && bell.iter().all(|s| s.abs() <= 0.4));
    }

    #[test]
    fn six_channel_surround_routes_distinct_channels_lfe_and_songs_all_round() {
        use super::super::feed::ClipFeed;
        use super::super::player::Play;
        use lumap_core::room_sound::Place;

        let setup = SpeakerSetup::from_topology(SpeakerTopology::Surround51);
        let mut mix = MixerEngine::default();
        mix.set_speaker_setup(Some(setup.clone()));
        assert_eq!(mix.output_channels(), 6);

        // 1) A 6-channel clip with a distinct amplitude on each channel stays in its place.
        let mut six = Vec::new();
        for _ in 0..512 {
            six.extend_from_slice(&[0.10, 0.20, 0.30, 0.40, 0.50, 0.60]);
        }
        let play = Play {
            from: 0.0,
            end: 1.0,
            fade_in: 0.0,
            fade_out: 0.0,
            looping: false,
            volume: 1.0,
        };
        mix.add_song(
            Box::new(ClipFeed::with_channels(Arc::new(six), 6, 0.0)),
            &play,
        );
        let mut out = Vec::new();
        mix.render_frames(64, &mut out);
        assert_eq!(out.len(), 64 * 6);
        let last = &out[out.len() - 6..];
        assert!((f32::from(last[0]) / 32767.0 - 0.10).abs() < 0.02);
        assert!((f32::from(last[1]) / 32767.0 - 0.20).abs() < 0.02);
        assert!((f32::from(last[2]) / 32767.0 - 0.30).abs() < 0.02);
        assert!(f32::from(last[3]) / 32767.0 > 0.40);
        assert!((f32::from(last[4]) / 32767.0 - 0.50).abs() < 0.02);
        assert!((f32::from(last[5]) / 32767.0 - 0.60).abs() < 0.02);

        // 2) Placed sound at Center (0 deg) goes to PCM ch 2 (C), NOT LFE (ch 3).
        let mut placed_mix = MixerEngine::default();
        placed_mix.set_speaker_setup(Some(setup.clone()));
        let hi_sine: Vec<f32> = (0..1024)
            .map(|k| 0.5 * (TAU * 2000.0 * f64::from(k) / 48_000.0).sin() as f32)
            .collect();
        placed_mix.play_placed_clip(&PcmClip::from_mono(&hi_sine), Place::at(0.0, 0.0), 1.0);
        placed_mix.render_frames(512, &mut out);
        let c_peak = out.chunks_exact(6).map(|f| f[2].abs()).max().unwrap();
        let lfe_peak = out.chunks_exact(6).map(|f| f[3].abs()).max().unwrap();
        assert!(
            c_peak > 12_000 && lfe_peak < 1500,
            "C={c_peak} LFE={lfe_peak}"
        );

        // 3) Stereo song stays FL/FR when songs_all_round=false, spreads -6dB & 15ms when true.
        let mut song_off = MixerEngine::default();
        song_off.set_speaker_setup(Some(setup.clone()));
        let st_clip = PcmClip::from_stereo(vec![0.4; 2000 * 2]);
        song_off.add_song(Box::new(ClipFeed::new(st_clip.clone(), 0.0)), &play);
        song_off.render_frames(1000, &mut out);
        assert!(out.chunks_exact(6).all(|f| f[4] == 0 && f[5] == 0));

        let mut all_round = setup;
        all_round.songs_all_round = true;
        let mut song_on = MixerEngine::default();
        song_on.set_speaker_setup(Some(all_round));
        song_on.add_song(Box::new(ClipFeed::new(st_clip, 0.0)), &play);
        song_on.render_frames(1000, &mut out);
        assert_eq!(out[4], 0, "first 15 ms (720 frames) surround is silent");
        let late = &out[900 * 6..906 * 6];
        let fl = f32::from(late[0]);
        let bl = f32::from(late[4]);
        assert!(
            (bl / fl - SONG_SURROUND_GAIN).abs() < 0.05,
            "fl={fl} bl={bl}"
        );

        // 4) Direct knock plays on the targeted channel (e.g. BL = 4) and nowhere else.
        let mut knock_mix = MixerEngine::default();
        knock_mix.set_speaker_setup(Some(SpeakerSetup::from_topology(
            SpeakerTopology::Surround51,
        )));
        knock_mix.play_channel_knock(4, 0.5);
        knock_mix.render_frames(1024, &mut out);
        let bl_peak = out.chunks_exact(6).map(|f| f[4].abs()).max().unwrap();
        let fl_peak = out.chunks_exact(6).map(|f| f[0].abs()).max().unwrap();
        assert!(bl_peak > 3_000 && fl_peak == 0, "bl={bl_peak} fl={fl_peak}");
    }
}
