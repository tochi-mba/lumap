//! Where a song's samples come from while the mixer plays it: a piece at a time, so a song of
//! an hour costs no more memory than one of a minute, starts as soon as its first second is
//! decoded and can be moved to any place by decoding from there.
//!
//! [`FfmpegFeed`] is the real one: an `ffmpeg` child decoding to a pipe, read on its own thread
//! into a short queue the mixer empties (a full queue makes ffmpeg wait, so nothing piles up).
//! [`ClipFeed`] plays a clip that is already in memory, which is what tests feed the mixer.

use super::mixer::{PcmClip, CHANNELS, SAMPLE_RATE};
use crate::video::Tools;
use std::ffi::OsString;
use std::io::Read;
use std::path::Path;
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender, TryRecvError};
use std::sync::Arc;

/// Stereo frames in one piece the decoder hands over (about 85 ms).
const CHUNK_FRAMES: usize = 4096;
/// Pieces that wait between the decoder and the mixer: about two seconds of sound.
const QUEUE: usize = 24;

/// What a [`PcmFeed`] handed over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fed {
    /// Stereo frames written to the start of the buffer.
    pub frames: usize,
    /// Nothing will ever come after them: the song is over.
    pub ended: bool,
}

/// A song as a run of samples, read from wherever it was opened.
pub trait PcmFeed: Send {
    /// Writes the next frames (interleaved stereo at [`SAMPLE_RATE`]) to the start of `out` and
    /// moves on. Never waits: fewer frames than `out` holds means the rest is not decoded yet,
    /// or that the song is over, which [`Fed::ended`] tells apart.
    fn read(&mut self, out: &mut [f32]) -> Fed;

    /// Interleaved channel count produced by [`Self::read_channels`] (defaults to stereo `2`).
    fn channels(&self) -> usize {
        CHANNELS
    }

    /// Reads interleaved frames with `self.channels()` samples per frame into `out`.
    fn read_channels(&mut self, out: &mut [f32]) -> Fed {
        self.read(out)
    }
}

/// Opens a song's file as a [`PcmFeed`] that starts so many seconds into it.
pub type SongOpener = Arc<dyn Fn(&Path, f64) -> Result<Box<dyn PcmFeed>, String> + Send + Sync>;

/// How many frames into a file `seconds` is.
#[must_use]
pub fn frames_at(seconds: f64) -> usize {
    if seconds.is_finite() && seconds > 0.0 {
        (seconds * f64::from(SAMPLE_RATE)).round() as usize
    } else {
        0
    }
}

/// A clip that is already decoded, fed from a place in it.
#[derive(Debug, Clone)]
pub struct ClipFeed {
    samples: Arc<Vec<f32>>,
    channels: usize,
    cursor: usize,
}

impl ClipFeed {
    /// Feeds stereo `clip` from `from` seconds into it.
    #[must_use]
    pub fn new(clip: PcmClip, from: f64) -> Self {
        let cursor = frames_at(from).min(clip.frames());
        Self {
            samples: clip.samples,
            channels: CHANNELS,
            cursor,
        }
    }

    /// Feeds interleaved `channels`-wide `samples` from `from` seconds into it.
    #[must_use]
    pub fn with_channels(samples: Arc<Vec<f32>>, channels: usize, from: f64) -> Self {
        let channels = channels.max(1);
        let frames = samples.len() / channels;
        let cursor = frames_at(from).min(frames);
        Self {
            samples,
            channels,
            cursor,
        }
    }
}

impl PcmFeed for ClipFeed {
    fn read(&mut self, out: &mut [f32]) -> Fed {
        self.read_channels(out)
    }

    fn channels(&self) -> usize {
        self.channels
    }

    fn read_channels(&mut self, out: &mut [f32]) -> Fed {
        let total_frames = self.samples.len() / self.channels;
        let left = total_frames.saturating_sub(self.cursor);
        let frames = (out.len() / self.channels).min(left);
        let start = self.cursor * self.channels;
        let count = frames * self.channels;
        out[..count].copy_from_slice(&self.samples[start..start + count]);
        self.cursor += frames;
        Fed {
            frames,
            ended: self.cursor >= total_frames,
        }
    }
}

/// Probes the first audio stream's channel count via `ffprobe` (`None` if unavailable/unknown,
/// or when ffprobe takes longer than [`crate::video::PROBE_TIMEOUT`]).
#[must_use]
pub fn probe_audio_channels(tools: &Tools, path: &Path) -> Option<usize> {
    crate::local_path::check_file(path).ok()?;
    let mut command = crate::live_input::background(&tools.ffprobe);
    command
        .args(crate::local_path::ONLY_FILES)
        .args([
            "-v",
            "error",
            "-select_streams",
            "a:0",
            "-show_entries",
            "stream=channels",
            "-of",
            "csv=p=0",
        ])
        .arg(crate::local_path::as_argument(path))
        .stdin(Stdio::null());
    let out = super::run_limited(
        &mut command,
        crate::video::PROBE_TIMEOUT,
        path,
        &tools.ffprobe,
    )
    .ok()?;
    if !out.status.success() {
        return None;
    }
    String::from_utf8_lossy(&out.stdout)
        .trim()
        .parse::<usize>()
        .ok()
        .filter(|&c| c > 0)
}

/// A song decoded by an `ffmpeg` child as it plays.
pub struct FfmpegFeed {
    pieces: Receiver<Vec<f32>>,
    piece: Vec<f32>,
    at: usize,
    channels: usize,
    ended: bool,
    stop: Arc<AtomicBool>,
    child: Arc<std::sync::Mutex<Option<std::process::Child>>>,
    /// The channel count the decoding thread is still choosing ([`FfmpegFeed::open_choosing`]),
    /// until it has said.
    layout: Option<Receiver<usize>>,
}

/// Chooses a song's channel count on its decoding thread (it may ask ffprobe).
pub type ChannelChooser = Box<dyn FnOnce() -> usize + Send>;

impl FfmpegFeed {
    /// Starts decoding `path` from `from` seconds into it as stereo (`2` channels).
    #[must_use]
    pub fn open(tools: &Tools, path: &Path, from: f64) -> Self {
        Self::open_channels(tools, path, from, CHANNELS)
    }

    /// Starts decoding `path` from `from` seconds into it with `channels` output channels.
    #[must_use]
    pub fn open_channels(tools: &Tools, path: &Path, from: f64, channels: usize) -> Self {
        let channels = channels.max(1);
        let (tx, pieces) = sync_channel(QUEUE);
        let stop = Arc::new(AtomicBool::new(false));
        let child = Arc::new(std::sync::Mutex::new(None));
        let (ffmpeg, path, flag, child_slot) = (
            tools.ffmpeg.clone(),
            path.to_path_buf(),
            Arc::clone(&stop),
            Arc::clone(&child),
        );
        let _ = std::thread::Builder::new()
            .name("lumap-song-decode".into())
            .spawn(move || decode(&ffmpeg, &path, from, channels, &tx, &flag, &child_slot));
        Self {
            pieces,
            piece: Vec::new(),
            at: 0,
            channels,
            ended: false,
            stop,
            child,
            layout: None,
        }
    }

    /// Starts decoding `path` from `from` seconds into it with as many channels as `choose`
    /// says. `choose` runs on the decoding thread, so a choice that asks ffprobe never holds
    /// up the caller: the feed hands over nothing, and is stereo, until it has been made.
    #[must_use]
    pub fn open_choosing(tools: &Tools, path: &Path, from: f64, choose: ChannelChooser) -> Self {
        let (tx, pieces) = sync_channel(QUEUE);
        let (said, layout) = sync_channel(1);
        let stop = Arc::new(AtomicBool::new(false));
        let child = Arc::new(std::sync::Mutex::new(None));
        let (ffmpeg, path, flag, child_slot) = (
            tools.ffmpeg.clone(),
            path.to_path_buf(),
            Arc::clone(&stop),
            Arc::clone(&child),
        );
        let _ = std::thread::Builder::new()
            .name("lumap-song-decode".into())
            .spawn(move || {
                let channels = choose().max(1);
                if said.send(channels).is_ok() {
                    decode(&ffmpeg, &path, from, channels, &tx, &flag, &child_slot);
                }
            });
        Self {
            pieces,
            piece: Vec::new(),
            at: 0,
            channels: CHANNELS,
            ended: false,
            stop,
            child,
            layout: Some(layout),
        }
    }

    /// Takes the channel count the decoding thread chose, once it has. True while the feed
    /// must hand over nothing this read: the choice is not made, or has just changed what a
    /// frame is (the caller sized its buffer by the old [`PcmFeed::channels`]).
    fn waiting_for_layout(&mut self) -> bool {
        let Some(layout) = &self.layout else {
            return false;
        };
        match layout.try_recv() {
            Ok(channels) => {
                self.layout = None;
                let changed = channels != self.channels;
                self.channels = channels;
                changed
            }
            // No piece is sent before the choice, so there is nothing to read yet.
            Err(TryRecvError::Empty) => true,
            Err(TryRecvError::Disconnected) => {
                self.layout = None;
                false
            }
        }
    }
}

#[cfg(test)]
fn arguments(path: &Path, from: f64) -> Vec<OsString> {
    arguments_channels(path, from, CHANNELS)
}

/// The arguments ffmpeg gets to decode a song from `from` seconds with `channels` channels.
fn arguments_channels(path: &Path, from: f64, channels: usize) -> Vec<OsString> {
    let mut out: Vec<OsString> = ["-v", "error", "-nostdin"].map(OsString::from).into();
    if from.is_finite() && from > 0.01 {
        out.push("-ss".into());
        out.push(format!("{from:.3}").into());
    }
    out.extend(crate::local_path::ONLY_FILES.map(OsString::from));
    out.push("-i".into());
    out.push(crate::local_path::as_argument(path).into_os_string());
    out.extend(["-vn", "-sn", "-ac"].map(OsString::from));
    out.push(channels.max(1).to_string().into());
    out.push("-ar".into());
    out.push(SAMPLE_RATE.to_string().into());
    out.extend(["-f", "f32le", "-"].map(OsString::from));
    out
}

/// Runs ffmpeg and hands what it decodes to the feed, until the song or the feed is over.
fn decode(
    ffmpeg: &Path,
    path: &Path,
    from: f64,
    channels: usize,
    tx: &SyncSender<Vec<f32>>,
    stop: &AtomicBool,
    child_slot: &std::sync::Mutex<Option<std::process::Child>>,
) {
    if crate::local_path::check_file(path).is_err() || stop.load(Ordering::Relaxed) {
        return;
    }
    let child = crate::live_input::background(ffmpeg)
        .args(arguments_channels(path, from, channels))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn();
    let Ok(mut child) = child else {
        return;
    };
    let stdout = child.stdout.take();
    *crate::lock_unpoison(child_slot) = Some(child);
    if stop.load(Ordering::Relaxed) {
        if let Some(mut c) = crate::lock_unpoison(child_slot).take() {
            let _ = c.kill();
            let _ = c.wait();
        }
        return;
    }
    if let Some(out) = stdout {
        relay_channels(out, tx, stop, channels);
    }
    if let Some(mut c) = crate::lock_unpoison(child_slot).take() {
        let _ = c.kill();
        let _ = c.wait();
    }
}

/// Reads raw little-endian `f32` stereo from `from` and sends it on in pieces of whole frames.
#[cfg(test)]
fn relay(from: impl Read, tx: &SyncSender<Vec<f32>>, stop: &AtomicBool) {
    relay_channels(from, tx, stop, CHANNELS);
}

/// Reads raw little-endian `f32` `channels`-wide frames from `from` and sends whole frames.
fn relay_channels(
    mut from: impl Read,
    tx: &SyncSender<Vec<f32>>,
    stop: &AtomicBool,
    channels: usize,
) {
    let frame_bytes = channels.max(1) * 4;
    let mut bytes = vec![0u8; CHUNK_FRAMES * frame_bytes];
    let mut filled = 0;
    loop {
        if stop.load(Ordering::Relaxed) {
            return;
        }
        // An error reading the pipe is the end of the song, like its last byte.
        let read = from.read(&mut bytes[filled..]).unwrap_or(0);
        filled += read;
        if read != 0 && filled < bytes.len() {
            continue;
        }
        let whole = filled / frame_bytes * frame_bytes;
        if whole > 0 && tx.send(super::samples(&bytes[..whole])).is_err() {
            return;
        }
        if read == 0 {
            return;
        }
        bytes.copy_within(whole..filled, 0);
        filled -= whole;
    }
}

impl PcmFeed for FfmpegFeed {
    fn read(&mut self, out: &mut [f32]) -> Fed {
        self.read_channels(out)
    }

    fn channels(&self) -> usize {
        self.channels
    }

    fn read_channels(&mut self, out: &mut [f32]) -> Fed {
        if self.waiting_for_layout() {
            return Fed {
                frames: 0,
                ended: false,
            };
        }
        let mut n = 0;
        while n < out.len() {
            if self.at >= self.piece.len() {
                match self.pieces.try_recv() {
                    Ok(piece) => {
                        self.piece = piece;
                        self.at = 0;
                    }
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        self.ended = true;
                        break;
                    }
                }
                continue;
            }
            let take = (out.len() - n).min(self.piece.len() - self.at);
            out[n..n + take].copy_from_slice(&self.piece[self.at..self.at + take]);
            n += take;
            self.at += take;
        }
        Fed {
            frames: n / self.channels,
            ended: self.ended,
        }
    }
}

impl Drop for FfmpegFeed {
    fn drop(&mut self) {
        // The decoder stops at its next piece; kill any stalled ffmpeg immediately too.
        self.stop.store(true, Ordering::Relaxed);
        if let Some(child) = crate::lock_unpoison(&self.child).as_mut() {
            let _ = child.kill();
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::time::{Duration, Instant};

    /// A clip whose frame `i` is `(i, -i)` in thousandths, so a place in it can be read back.
    fn ramp(frames: usize) -> PcmClip {
        let mut samples = Vec::with_capacity(frames * CHANNELS);
        for i in 0..frames {
            let v = i as f32 / 1000.0;
            samples.extend([v, -v]);
        }
        PcmClip {
            samples: Arc::new(samples),
        }
    }

    #[test]
    fn a_clip_is_fed_from_the_place_it_was_opened_at_and_then_it_is_over() {
        assert_eq!(frames_at(0.5), 24_000);
        assert_eq!(frames_at(-1.0), 0);
        assert_eq!(frames_at(f64::NAN), 0);
        // Ten frames, opened three frames in.
        let mut feed = ClipFeed::new(ramp(10), 3.0 / 48_000.0);
        let mut out = [9.0_f32; 8];
        let fed = feed.read(&mut out);
        assert_eq!(
            fed,
            Fed {
                frames: 4,
                ended: false
            }
        );
        assert_eq!(out[..4], [0.003, -0.003, 0.004, -0.004]);
        let fed = feed.read(&mut out);
        assert_eq!(
            fed,
            Fed {
                frames: 3,
                ended: true
            }
        );
        assert_eq!(out[4], 0.009, "the last frame");
        assert_eq!(out[6], 0.006, "what is past the song is left as it was");
        assert_eq!(
            feed.read(&mut out),
            Fed {
                frames: 0,
                ended: true
            }
        );
        // Opened past its end: over at once.
        let mut late = ClipFeed::new(ramp(10), 60.0);
        assert_eq!(
            late.read(&mut out),
            Fed {
                frames: 0,
                ended: true
            }
        );
    }

    #[test]
    fn ffmpeg_is_asked_for_stereo_floats_from_the_place_wanted() {
        let text = |from: f64| {
            arguments(Path::new("songs/a b.flac"), from)
                .iter()
                .map(|a| a.to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join("|")
                .replace(&crate::local_path::ONLY_FILES.join("|"), "ONLY_FILES")
        };
        let got = text(0.0).replace('\\', "/");
        assert!(got.starts_with("-v|error|-nostdin|ONLY_FILES|-i|"), "{got}");
        assert!(
            got.ends_with("songs/a b.flac|-vn|-sn|-ac|2|-ar|48000|-f|f32le|-"),
            "{got}"
        );
        assert!(
            text(83.4567).starts_with("-v|error|-nostdin|-ss|83.457|ONLY_FILES|-i|"),
            "the seek comes before the file, so ffmpeg jumps there"
        );
        assert!(!text(f64::NAN).contains("-ss"));
    }

    /// Bytes of `frames` stereo frames whose left sample counts up from `first`.
    fn raw(first: usize, frames: usize) -> Vec<u8> {
        let mut bytes = Vec::new();
        for i in first..first + frames {
            bytes.extend_from_slice(&(i as f32).to_le_bytes());
            bytes.extend_from_slice(&0.5_f32.to_le_bytes());
        }
        bytes
    }

    /// A reader that hands its bytes over a few at a time, as a pipe does.
    struct Dribble(Vec<u8>, usize);
    impl Read for Dribble {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            let n = buf.len().min(self.0.len() - self.1).min(1001);
            buf[..n].copy_from_slice(&self.0[self.1..self.1 + n]);
            self.1 += n;
            Ok(n)
        }
    }

    #[test]
    fn decoded_bytes_are_relayed_in_whole_frames_whatever_the_pipe_hands_over() {
        // One piece and a half, and three stray bytes that are not a whole frame.
        let frames = CHUNK_FRAMES + CHUNK_FRAMES / 2;
        let mut bytes = raw(0, frames);
        bytes.extend_from_slice(&[1, 2, 3]);
        let (tx, rx) = sync_channel(8);
        relay(Dribble(bytes, 0), &tx, &AtomicBool::new(false));
        drop(tx);
        let pieces: Vec<Vec<f32>> = rx.iter().collect();
        assert_eq!(pieces.len(), 2);
        assert_eq!(pieces[0].len(), CHUNK_FRAMES * CHANNELS);
        assert_eq!(pieces[1].len(), CHUNK_FRAMES / 2 * CHANNELS);
        assert_eq!(pieces[0][..4], [0.0, 0.5, 1.0, 0.5]);
        assert_eq!(pieces[1][0], CHUNK_FRAMES as f32, "nothing lost between");
        // Told to stop, or with nobody left to listen, it reads no further.
        let (tx, rx) = sync_channel(8);
        relay(Dribble(raw(0, 100), 0), &tx, &AtomicBool::new(true));
        assert!(rx.try_recv().is_err());
        drop(rx);
        relay(Dribble(raw(0, 100), 0), &tx, &AtomicBool::new(false));
    }

    #[test]
    fn the_feed_hands_over_what_is_decoded_so_far_and_says_when_the_song_is_over() {
        let (tx, pieces) = sync_channel(8);
        let mut feed = FfmpegFeed {
            pieces,
            piece: Vec::new(),
            at: 0,
            channels: CHANNELS,
            ended: false,
            stop: Arc::new(AtomicBool::new(false)),
            child: Arc::new(std::sync::Mutex::new(None)),
            layout: None,
        };
        let mut out = [0.0_f32; 12];
        // Nothing decoded yet: no frames, and not over.
        assert_eq!(
            feed.read(&mut out),
            Fed {
                frames: 0,
                ended: false
            }
        );
        tx.send(vec![1.0, 1.5, 2.0, 2.5]).unwrap();
        tx.send(vec![3.0, 3.5, 4.0, 4.5, 5.0, 5.5, 6.0, 6.5, 7.0, 7.5])
            .unwrap();
        // A read takes from as many pieces as it needs, and keeps the rest for the next.
        assert_eq!(
            feed.read(&mut out),
            Fed {
                frames: 6,
                ended: false
            }
        );
        assert_eq!(out[..6], [1.0, 1.5, 2.0, 2.5, 3.0, 3.5]);
        assert_eq!(out[10..], [6.0, 6.5]);
        drop(tx);
        let fed = feed.read(&mut out);
        assert_eq!(
            fed,
            Fed {
                frames: 1,
                ended: true
            }
        );
        assert_eq!(out[..2], [7.0, 7.5]);
        let stop = Arc::clone(&feed.stop);
        drop(feed);
        assert!(
            stop.load(Ordering::Relaxed),
            "dropping it stops the decoder"
        );
    }

    #[test]
    fn a_decoder_that_will_not_start_is_a_song_that_ends_without_a_frame() {
        let tools = Tools {
            ffmpeg: PathBuf::from("/nowhere/lumap-no-ffmpeg"),
            ffprobe: PathBuf::from("/nowhere/lumap-no-ffprobe"),
        };
        let mut feed = FfmpegFeed::open(&tools, Path::new("song.flac"), 12.0);
        let mut out = [0.0_f32; 8];
        let deadline = Instant::now() + Duration::from_secs(20);
        let mut fed = feed.read(&mut out);
        while !fed.ended && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(2));
            fed = feed.read(&mut out);
        }
        assert_eq!(
            fed,
            Fed {
                frames: 0,
                ended: true
            }
        );
    }
}
