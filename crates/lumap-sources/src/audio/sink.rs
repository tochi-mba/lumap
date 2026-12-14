//! Where the mixer's sound goes: one `ffplay` child that plays a stream piped to it, and the
//! thread that feeds it.
//!
//! The stream is a WAV file that never ends, so `ffplay` reads the format from its header: the
//! options that used to name the channels of raw samples (`-ac 2`) are gone from newer ffmpegs,
//! and a header is understood by all of them. `ffplay` says where it is several times a second
//! (`-stats`); how far that is behind what was written is how late the mix is heard, which the
//! mixer takes off the place it reports for a song, so the show's cues are kept in step with
//! what is heard and not with what was sent.

use super::mixer::{MixerEngine, BLOCK_FRAMES, CHANNELS, SAMPLE_RATE};
use crate::video::Tools;
use std::io::Write;
use std::process::{Child, ChildStdin, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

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

/// The header of a 16-bit stereo WAV stream at [`SAMPLE_RATE`] whose length is not known: both
/// sizes are the largest there is, which players take as "until the pipe closes".
#[must_use]
pub fn wav_stream_header() -> [u8; 44] {
    let channels = CHANNELS as u16;
    let block = channels * 2;
    let mut h = [0u8; 44];
    h[0..4].copy_from_slice(b"RIFF");
    h[4..8].copy_from_slice(&u32::MAX.to_le_bytes());
    h[8..16].copy_from_slice(b"WAVEfmt ");
    h[16..20].copy_from_slice(&16u32.to_le_bytes());
    h[20..22].copy_from_slice(&1u16.to_le_bytes());
    h[22..24].copy_from_slice(&channels.to_le_bytes());
    h[24..28].copy_from_slice(&SAMPLE_RATE.to_le_bytes());
    h[28..32].copy_from_slice(&(SAMPLE_RATE * u32::from(block)).to_le_bytes());
    h[32..34].copy_from_slice(&block.to_le_bytes());
    h[34..36].copy_from_slice(&16u16.to_le_bytes());
    h[36..40].copy_from_slice(b"data");
    h[40..44].copy_from_slice(&u32::MAX.to_le_bytes());
    h
}

/// Persistent `ffplay -f wav -nodisp -i pipe:0` output stream.
pub struct FfplaySink {
    child: Child,
    stdin: ChildStdin,
    /// The newest place `ffplay` said it was at, and when it said so.
    heard: Arc<Mutex<Option<(Instant, f64)>>>,
}

impl FfplaySink {
    /// Opens a persistent `ffplay` pipe and sends it the stream's header.
    pub fn open(tools: &Tools) -> Result<Self, String> {
        let program = super::ffplay(tools);
        let mut child = crate::live_input::background(&program)
            .args(["-hide_banner", "-loglevel", "error", "-stats", "-nodisp"])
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
        if let Err(e) = stdin.write_all(&wav_stream_header()) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!("ffplay sink write failed: {e}"));
        }
        Ok(Self {
            child,
            stdin,
            heard,
        })
    }
}

impl PcmSink for FfplaySink {
    fn write_s16(&mut self, bytes: &[u8]) -> Result<(), String> {
        self.stdin
            .write_all(bytes)
            .map_err(|e| format!("ffplay sink write failed: {e}"))
    }

    fn played(&self) -> Option<f64> {
        let (at, position) = (*self.heard.lock().unwrap_or_else(PoisonError::into_inner))?;
        // Between two reports it plays on; past half a second without one it has not.
        Some(position + at.elapsed().min(Duration::from_millis(500)).as_secs_f64())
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

/// How many blocks to write now, `elapsed` seconds after the sink opened with `written` frames
/// sent so far: enough to be [`LEAD_BLOCKS`] ahead of the clock, and never more than
/// [`MAX_BURST`]. Feeding by the clock (and not "a block, then sleep a block") is what keeps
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

/// An open sink, and the clock it is fed by.
struct Feeding {
    /// `None` when `ffplay` would not start or has gone: the mix is rendered all the same, so
    /// songs go on and end, and another start is tried later.
    sink: Option<FfplaySink>,
    since: Instant,
    written: u64,
    /// When the sink was lost.
    lost: Option<Instant>,
}

impl Feeding {
    fn open(tools: &Tools) -> Self {
        let sink = FfplaySink::open(tools).ok();
        Self {
            lost: sink.is_none().then(Instant::now),
            sink,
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
                let played = self.sink.as_ref().and_then(PcmSink::played);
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

/// Feeds the mixer's blocks to `ffplay` by the clock for as long as something plays, and lets
/// the sink go when nothing does.
pub(super) fn pump_system_sink(engine: &Mutex<MixerEngine>, stop: &AtomicBool, tools: &Tools) {
    let mut feeding: Option<Feeding> = None;
    let mut pcm = Vec::new();
    let mut bytes = Vec::with_capacity(BLOCK_FRAMES * CHANNELS * 2);
    while !stop.load(Ordering::Relaxed) {
        let active = engine
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .active_count()
            > 0;
        if !active {
            feeding = None;
            std::thread::sleep(Duration::from_millis(12));
            continue;
        }
        let open = feeding.get_or_insert_with(|| Feeding::open(tools));
        if !open.feed(engine, &mut pcm, &mut bytes) {
            feeding = None;
        }
        std::thread::sleep(WAKE);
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
}
