//! Video playback through an external `ffmpeg` process.
//!
//! `ffprobe` reports the stream size and rate; `ffmpeg` decodes to raw RGBA on its stdout
//! while a reader thread slices it into frames. Nothing links against ffmpeg, so lumap stays
//! MIT/Apache and any build of ffmpeg works: the one named by `LUMAP_FFMPEG` (the settings),
//! the one the installer ships next to the executable, or the one on the PATH, in that order.

use crate::clock::Transport;
use crate::instep::InStep;
use crate::{Frame, FrameSource, SourceError};
use lumap_core::project::Playback;
use std::ffi::OsString;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::sync::mpsc::{sync_channel, Receiver, TryRecvError};
use std::sync::{Arc, Mutex};

/// Frames wider than this are decoded at reduced size.
pub const MAX_WIDTH: u32 = 1920;
/// Decoded frames buffered ahead of the playhead.
pub const QUEUE_DEPTH: usize = 6;
/// A film nothing has shown for this long (seconds) lets its decoder go. A shorter rest keeps
/// it, waiting on the pictures nobody takes, so a surface that blinks off and on goes on at once.
pub const LET_GO: f64 = 2.0;

/// Where the ffmpeg binaries are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tools {
    /// `ffmpeg` executable.
    pub ffmpeg: PathBuf,
    /// `ffprobe` executable.
    pub ffprobe: PathBuf,
}

/// Where the ffmpeg binaries came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// `LUMAP_FFMPEG`: the ffmpeg path in the settings, or the shell.
    Setting,
    /// `ffmpeg/ffmpeg` or `ffmpeg` beside the lumap executable: the copy the installer ships.
    Bundled,
    /// A bare `ffmpeg`, resolved through the PATH.
    Path,
}

impl Origin {
    /// A few words for the settings panel.
    #[must_use]
    pub fn describe(self) -> &'static str {
        match self {
            Self::Setting => "from the ffmpeg path setting",
            Self::Bundled => "bundled with lumap",
            Self::Path => "from the PATH",
        }
    }
}

impl Tools {
    /// The binaries lumap will use: `LUMAP_FFMPEG` / `LUMAP_FFPROBE` when set, else the copy
    /// beside the executable, else the PATH.
    pub fn from_env() -> Self {
        Self::discover().0
    }

    /// [`Tools::from_env`] and where it looked.
    pub fn discover() -> (Self, Origin) {
        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(Path::to_path_buf));
        Self::locate(
            exe_dir.as_deref(),
            |key| std::env::var_os(key),
            Path::is_file,
        )
    }

    /// The lookup itself, with the environment and the filesystem passed in so it is testable:
    /// `env` reads a variable, `exists` says whether a candidate file is there.
    pub fn locate(
        exe_dir: Option<&Path>,
        env: impl Fn(&str) -> Option<OsString>,
        exists: impl Fn(&Path) -> bool,
    ) -> (Self, Origin) {
        let suffix = std::env::consts::EXE_SUFFIX;
        let bundled = || {
            let dir = exe_dir?;
            [
                dir.join("ffmpeg").join(format!("ffmpeg{suffix}")),
                dir.join(format!("ffmpeg{suffix}")),
            ]
            .into_iter()
            .find(|candidate| exists(candidate))
        };
        let (ffmpeg, origin) = match env("LUMAP_FFMPEG") {
            Some(path) => (PathBuf::from(path), Origin::Setting),
            None => match bundled() {
                Some(path) => (path, Origin::Bundled),
                None => (PathBuf::from("ffmpeg"), Origin::Path),
            },
        };
        let ffprobe =
            env("LUMAP_FFPROBE").map_or_else(|| sibling(&ffmpeg, "ffprobe"), PathBuf::from);
        (Self { ffmpeg, ffprobe }, origin)
    }

    /// True when `ffmpeg -version` runs within [`PROBE_TIMEOUT`].
    pub fn available(&self) -> bool {
        let mut cmd = crate::live_input::background(&self.ffmpeg);
        cmd.arg("-version").stdin(Stdio::null());
        run_with_timeout(&mut cmd, PROBE_TIMEOUT, Path::new(""), &self.ffmpeg)
            .is_ok_and(|out| out.status.success())
    }
}

/// `ffprobe` next to a given `ffmpeg` path, or the bare name when ffmpeg is a bare name.
pub fn sibling(ffmpeg: &Path, name: &str) -> PathBuf {
    match ffmpeg.parent() {
        Some(dir) if !dir.as_os_str().is_empty() => {
            let ext = ffmpeg
                .extension()
                .map(|e| format!(".{}", e.to_string_lossy()))
                .unwrap_or_default();
            dir.join(format!("{name}{ext}"))
        }
        _ => PathBuf::from(name),
    }
}

/// What ffprobe reported.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VideoInfo {
    /// Source width.
    pub width: u32,
    /// Source height.
    pub height: u32,
    /// Frames per second.
    pub fps: f64,
    /// Duration in seconds, when known.
    pub duration: Option<f64>,
}

impl VideoInfo {
    /// Parses `width,height,avg_frame_rate[,duration]` as `ffprobe -of csv=p=0` prints it.
    pub fn parse(csv: &str) -> Result<Self, String> {
        let line = csv
            .lines()
            .find(|l| !l.trim().is_empty())
            .ok_or("ffprobe printed nothing")?;
        let parts: Vec<&str> = line.trim().split(',').collect();
        if parts.len() < 3 {
            return Err(format!("unexpected ffprobe output {line:?}"));
        }
        let width: u32 = parts[0]
            .parse()
            .map_err(|_| format!("bad width {:?}", parts[0]))?;
        let height: u32 = parts[1]
            .parse()
            .map_err(|_| format!("bad height {:?}", parts[1]))?;
        let fps = parse_rate(parts[2]).ok_or_else(|| format!("bad frame rate {:?}", parts[2]))?;
        let duration = parts
            .get(3)
            .and_then(|d| d.trim().parse::<f64>().ok())
            .filter(|d| d.is_finite() && *d > 0.0);
        if width == 0 || height == 0 {
            return Err("zero-sized video".into());
        }
        Ok(Self {
            width,
            height,
            fps,
            duration,
        })
    }

    /// Decoded size: scaled down to [`MAX_WIDTH`] keeping aspect, even dimensions.
    pub fn decoded_size(&self) -> (u32, u32) {
        if self.width <= MAX_WIDTH {
            return (self.width & !1, (self.height & !1).max(2));
        }
        let w = MAX_WIDTH;
        let h = (u64::from(self.height) * u64::from(w) / u64::from(self.width)) as u32;
        (w, (h & !1).max(2))
    }
}

fn parse_rate(s: &str) -> Option<f64> {
    let s = s.trim();
    let v = match s.split_once('/') {
        Some((n, d)) => {
            let (n, d): (f64, f64) = (n.parse().ok()?, d.parse().ok()?);
            if d == 0.0 {
                return None;
            }
            n / d
        }
        None => s.parse().ok()?,
    };
    (v.is_finite() && v > 0.0 && v < 1000.0).then_some(v)
}

/// Maximum time `ffprobe` is allowed to run before being killed so a sleeping network drive
/// or stalled subprocess cannot hang content opening forever.
pub const PROBE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5);

fn read_pipe<R: Read + Send + 'static>(pipe: Option<R>) -> std::thread::JoinHandle<Vec<u8>> {
    std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(mut r) = pipe {
            let _ = r.read_to_end(&mut buf);
        }
        buf
    })
}

fn run_with_timeout(
    command: &mut std::process::Command,
    timeout: std::time::Duration,
    path: &Path,
    program: &Path,
) -> Result<std::process::Output, SourceError> {
    let mut child = command
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| {
            SourceError::Video(
                path.to_path_buf(),
                format!("cannot run {}: {e}", program.display()),
            )
        })?;
    let stdout_thread = read_pipe(child.stdout.take());
    let stderr_thread = read_pipe(child.stderr.take());
    let deadline = std::time::Instant::now() + timeout;
    let mut sleep_ms = 1u64;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {
                let now = std::time::Instant::now();
                if now >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    let _ = stdout_thread.join();
                    let _ = stderr_thread.join();
                    return Err(SourceError::Video(
                        path.to_path_buf(),
                        format!(
                            "{} timed out after {:.1} s",
                            program.display(),
                            timeout.as_secs_f64()
                        ),
                    ));
                }
                let rem = deadline.saturating_duration_since(now);
                std::thread::sleep(std::time::Duration::from_millis(sleep_ms).min(rem));
                sleep_ms = (sleep_ms * 2).min(10);
            }
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = stdout_thread.join();
                let _ = stderr_thread.join();
                return Err(SourceError::Video(
                    path.to_path_buf(),
                    format!("cannot wait for {}: {e}", program.display()),
                ));
            }
        }
    };
    let stdout = stdout_thread.join().unwrap_or_default();
    let stderr = stderr_thread.join().unwrap_or_default();
    Ok(std::process::Output {
        status,
        stdout,
        stderr,
    })
}

/// Runs ffprobe on a file with a [`PROBE_TIMEOUT`] limit.
pub fn probe(tools: &Tools, path: &Path) -> Result<VideoInfo, SourceError> {
    probe_with_timeout(tools, path, PROBE_TIMEOUT)
}

/// Runs ffprobe on a file, killing it if it exceeds `timeout`.
pub fn probe_with_timeout(
    tools: &Tools,
    path: &Path,
    timeout: std::time::Duration,
) -> Result<VideoInfo, SourceError> {
    let mut cmd = crate::live_input::background(&tools.ffprobe);
    cmd.args([
        "-v",
        "error",
        "-select_streams",
        "v:0",
        "-show_entries",
        "stream=width,height,avg_frame_rate:format=duration",
        "-of",
        "csv=p=0",
    ])
    .arg(path)
    .stdin(Stdio::null());
    let out = run_with_timeout(&mut cmd, timeout, path, &tools.ffprobe)?;
    if !out.status.success() {
        return Err(SourceError::Video(
            path.to_path_buf(),
            String::from_utf8_lossy(&out.stderr).trim().to_string(),
        ));
    }
    let text = String::from_utf8_lossy(&out.stdout);
    // The stream line and the format line come out separately; join them.
    let joined = text
        .lines()
        .filter(|l| !l.trim().is_empty())
        .collect::<Vec<_>>()
        .join(",");
    VideoInfo::parse(&joined).map_err(|e| SourceError::Video(path.to_path_buf(), e))
}

struct Decoder {
    child: Option<Child>,
    frames: Receiver<Frame>,
    ended: bool,
    /// The film's frame the last delivered picture is; one before `first` until one arrives.
    index: i64,
    /// The film's frame it starts at.
    first: i64,
}

/// Where ffmpeg is asked to seek so that the first picture it delivers is frame `first` of a
/// film at `fps`: half a frame before it, since it starts at the first frame at or after the
/// time it is given.
fn seek_seconds(first: i64, fps: f64) -> Option<f64> {
    (first > 0 && fps > 0.0).then(|| (first as f64 - 0.5) / fps)
}

fn take_video_buf(free: &Arc<Mutex<Vec<Vec<u8>>>>, bytes: usize) -> Vec<u8> {
    if let Ok(mut pool) = free.lock() {
        while let Some(mut v) = pool.pop() {
            if v.len() == bytes || v.capacity() >= bytes {
                v.resize(bytes, 0);
                return v;
            }
        }
    }
    vec![0u8; bytes]
}

fn recycle_video_frame(free: &Arc<Mutex<Vec<Vec<u8>>>>, frame: Arc<Frame>, expected_bytes: usize) {
    if let Ok(raw) = Arc::try_unwrap(frame) {
        if raw.rgba.len() == expected_bytes {
            if let Ok(mut pool) = free.lock() {
                if pool.len() < QUEUE_DEPTH + 2 {
                    pool.push(raw.rgba);
                }
            }
        }
    }
}

impl Decoder {
    /// Starts decoding at the film's frame `first`.
    fn spawn(
        tools: &Tools,
        path: &Path,
        size: (u32, u32),
        first: i64,
        fps: f64,
        free_bufs: &Arc<Mutex<Vec<Vec<u8>>>>,
    ) -> Result<Self, SourceError> {
        let mut command = crate::live_input::background(&tools.ffmpeg);
        command.args(["-v", "error", "-nostdin"]);
        if let Some(at) = seek_seconds(first, fps) {
            command.args(["-ss", &format!("{at:.6}")]);
        }
        let mut child = command
            .arg("-i")
            .arg(path)
            .args([
                "-an",
                "-sn",
                "-vf",
                &format!("scale={}:{}", size.0, size.1),
                "-pix_fmt",
                "rgba",
                "-f",
                "rawvideo",
                "-",
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| {
                SourceError::Video(
                    path.to_path_buf(),
                    format!("cannot run {}: {e}", tools.ffmpeg.display()),
                )
            })?;
        let mut stdout = child
            .stdout
            .take()
            .ok_or_else(|| SourceError::Video(path.to_path_buf(), "no stdout".into()))?;
        let (tx, rx) = sync_channel(QUEUE_DEPTH);
        let (w, h) = size;
        let free = Arc::clone(free_bufs);
        std::thread::Builder::new()
            .name("lumap-video".into())
            .spawn(move || {
                let bytes = (w as usize) * (h as usize) * 4;
                loop {
                    let mut buf = take_video_buf(&free, bytes);
                    if stdout.read_exact(&mut buf).is_err() {
                        break;
                    }
                    if tx
                        .send(Frame {
                            width: w,
                            height: h,
                            rgba: buf,
                        })
                        .is_err()
                    {
                        break;
                    }
                }
            })
            .map_err(|e| SourceError::Video(path.to_path_buf(), e.to_string()))?;
        Ok(Self {
            child: Some(child),
            frames: rx,
            ended: false,
            index: first - 1,
            first,
        })
    }

    #[cfg(test)]
    fn from_channel(frames: Receiver<Frame>, first: i64) -> Self {
        Self {
            child: None,
            frames,
            ended: false,
            index: first - 1,
            first,
        }
    }

    /// True once it has delivered a picture.
    fn delivering(&self) -> bool {
        self.index >= self.first
    }

    /// Next decoded frame without blocking; `None` at end of stream or when none is ready.
    fn next(&mut self) -> Option<Frame> {
        match self.frames.try_recv() {
            Ok(f) => {
                self.index += 1;
                Some(f)
            }
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => {
                self.ended = true;
                None
            }
        }
    }
}

impl Drop for Decoder {
    fn drop(&mut self) {
        if let Some(child) = &mut self.child {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

/// A video file as a frame source.
pub struct VideoSource {
    tools: Tools,
    path: PathBuf,
    info: VideoInfo,
    size: (u32, u32),
    transport: Transport,
    decoder: Option<Decoder>,
    current: Option<Arc<Frame>>,
    /// Film frame index of [`Self::current`], tracked independently of decoder seeks so
    /// [`Self::behind`] keeps measuring wall-clock lag even while seeking/restarting.
    shown_index: Option<i64>,
    /// Keeps the picture in step with the playhead when the decoder falls behind.
    instep: InStep,
    /// Frame-clock time of the last call, and of the decoder's start while its first picture
    /// is awaited.
    now: f64,
    started: Option<f64>,
    /// When nothing began to show it, while nothing shows it.
    resting: Option<f64>,
    /// Shared recycled frame buffer pool returned to the decoder thread.
    free_bufs: Arc<Mutex<Vec<Vec<u8>>>>,
    /// Previously replaced frames waiting for external `Arc<Frame>` readers to release.
    retired: Vec<Arc<Frame>>,
    /// Set when the decoder could not be (re)started; shown to the user.
    pub error: Option<String>,
}

impl VideoSource {
    /// Probes and starts decoding.
    pub fn open(tools: Tools, path: &Path, playback: Playback) -> Result<Self, SourceError> {
        let info = probe(&tools, path)?;
        let size = info.decoded_size();
        let mut v = Self {
            tools,
            path: path.to_path_buf(),
            info,
            size,
            transport: Transport::new(playback),
            decoder: None,
            current: None,
            shown_index: None,
            instep: InStep::default(),
            now: 0.0,
            started: None,
            resting: None,
            free_bufs: Arc::new(Mutex::new(Vec::new())),
            retired: Vec::new(),
            error: None,
        };
        v.restart();
        Ok(v)
    }

    /// Channel-backed video source for deterministic load/lag unit tests across platforms.
    #[cfg(test)]
    pub(crate) fn from_channel(
        info: VideoInfo,
        playback: Playback,
        frames: Receiver<Frame>,
        first: i64,
    ) -> Self {
        Self {
            tools: Tools::from_env(),
            path: PathBuf::from("test.mp4"),
            size: info.decoded_size(),
            info,
            transport: Transport::new(playback),
            decoder: Some(Decoder::from_channel(frames, first)),
            current: None,
            shown_index: None,
            instep: InStep::default(),
            now: 0.0,
            started: Some(0.0),
            resting: None,
            free_bufs: Arc::new(Mutex::new(Vec::new())),
            retired: Vec::new(),
            error: None,
        }
    }

    /// Stream information.
    pub fn info(&self) -> VideoInfo {
        self.info
    }

    /// Playhead in seconds.
    pub fn position(&self) -> f64 {
        self.transport.position
    }

    /// How many times the film has jumped ahead to get back in step with its clock.
    pub fn jumps(&self) -> u32 {
        self.instep.jumps()
    }

    fn restart(&mut self) {
        self.transport.rewind();
        self.shown_index = Some(0);
        self.start_at(0);
    }

    /// Starts a decoder at the film's frame `first`, in place of the one running.
    fn start_at(&mut self, first: i64) {
        // The old one goes first: two decoders at once is what a slow computer least needs.
        self.decoder = None;
        self.started = Some(self.now);
        match Decoder::spawn(
            &self.tools,
            &self.path,
            self.size,
            first,
            self.info.fps,
            &self.free_bufs,
        ) {
            Ok(d) => {
                self.decoder = Some(d);
                self.error = None;
            }
            Err(e) => {
                self.decoder = None;
                self.error = Some(e.to_string());
            }
        }
    }
}

impl VideoSource {
    /// Restarts the decoder where the playhead will be in `lead` seconds: the picture holds
    /// for about that long and is then in step again. Too near the end, it plays on as it is.
    fn jump(&mut self, lead: f64, behind: f64) {
        let speed = self.transport.playback.speed.max(0.0);
        let at = self.transport.position + lead * speed;
        if self.info.duration.is_some_and(|d| at > d - 1.0) {
            return;
        }
        let first = (at * self.info.fps).ceil() as i64;
        log::warn!(
            "{}: the picture was {behind:.1} s behind and not catching up; jumping to {at:.1} s",
            self.path.display()
        );
        self.start_at(first);
    }
}

impl VideoSource {
    /// Back on show after a rest, with the playhead where its clock says: a looping film is
    /// wrapped into its loop and one that does not loop held at its last picture. The decoder
    /// that waited goes on when where it stopped is a queue's length or less behind; otherwise
    /// one starts at the playhead, so the time away is never decoded through.
    fn wake(&mut self) {
        let fps = self.info.fps;
        let looping = self.transport.playback.looping;
        if let Some(d) = self.info.duration {
            if looping {
                self.transport.wrap(d);
            } else {
                self.transport.position = self.transport.position.min((d - 1.0 / fps).max(0.0));
            }
        }
        // A new watch: how late it was before the rest says nothing about now.
        self.instep.forget();
        let target = (self.transport.position * fps).floor() as i64;
        let keep = self.decoder.as_ref().is_some_and(|d| {
            if d.ended {
                !looping
            } else {
                (d.index..=d.index + QUEUE_DEPTH as i64).contains(&target)
            }
        });
        if !keep {
            self.start_at(target.max(0));
        }
    }
}

impl FrameSource for VideoSource {
    fn frame(&mut self, t: f64) -> Option<Arc<Frame>> {
        self.transport.advance(t);
        self.now = t;
        if self.resting.take().is_some() {
            self.wake();
        }
        let target = (self.transport.position * self.info.fps).floor() as i64;
        let mut needs_restart = false;
        let mut jump = None;
        let expected_bytes = (self.size.0 as usize) * (self.size.1 as usize) * 4;
        // Reclaim buffers from earlier frames once downstream caches release their Arc clones.
        let retired = std::mem::take(&mut self.retired);
        for old in retired {
            match Arc::try_unwrap(old) {
                Ok(raw) => {
                    if raw.rgba.len() == expected_bytes {
                        if let Ok(mut pool) = self.free_bufs.lock() {
                            if pool.len() < QUEUE_DEPTH + 2 {
                                pool.push(raw.rgba);
                            }
                        }
                    }
                }
                Err(still_shared) => {
                    if self.retired.len() < 4 {
                        self.retired.push(still_shared);
                    }
                }
            }
        }
        if let Some(d) = &mut self.decoder {
            while d.index < target {
                match d.next() {
                    Some(f) => {
                        if let Some(prev) = self.current.replace(Arc::new(f)) {
                            if Arc::strong_count(&prev) == 1 {
                                recycle_video_frame(&self.free_bufs, prev, expected_bytes);
                            } else if self.retired.len() < 4 {
                                self.retired.push(prev);
                            }
                        }
                        self.shown_index = Some(d.index);
                    }
                    None => break,
                }
            }
            if d.delivering() {
                if let Some(from) = self.started.take() {
                    self.instep.started_in(t - from);
                }
                if !d.ended {
                    let behind = (target - self.shown_index.unwrap_or(d.index)).max(0) as f64
                        / self.info.fps;
                    jump = self.instep.judge(t, behind).map(|lead| (lead, behind));
                }
            }
            if d.ended && d.index <= target {
                if self.transport.playback.looping {
                    needs_restart = true;
                } else {
                    // Hold the last frame; keep the position parked at the end.
                    self.transport.position = (d.index.max(0) as f64) / self.info.fps;
                }
            }
        }
        if needs_restart {
            self.restart();
        } else if let Some((lead, behind)) = jump {
            self.jump(lead, behind);
        }
        self.current.clone()
    }
    fn is_live(&self) -> bool {
        true
    }
    /// A film rests once it has the picture of its last start or seek: nothing is decoded
    /// while nothing shows it, and it comes back where its clock says. One still waiting for
    /// that picture is kept going until it arrives. Its pictures have no sound to keep in step
    /// with (the decoder drops the sound), so nothing else follows its playhead.
    fn rests(&self) -> bool {
        self.started.is_none()
    }
    /// Its clock goes on (paused, it stays put) and nothing is decoded; after [`LET_GO`] the
    /// decoder is let go, ending its ffmpeg.
    fn rest(&mut self, t: f64) {
        self.transport.advance(t);
        self.now = t;
        let since = *self.resting.get_or_insert(t);
        if t < since {
            // The clock went back (a new show): the rest starts again.
            self.resting = Some(t);
        } else if t - since >= LET_GO && self.decoder.as_ref().is_some_and(|d| !d.ended) {
            self.decoder = None;
        }
    }
    /// A frame or two is the ordinary state of things; more means the decoder is not keeping
    /// up with the clock.
    fn behind(&self) -> f64 {
        if self.resting.is_some() || self.transport.playback.paused || self.decoder.is_none() {
            return 0.0;
        }
        let target = (self.transport.position * self.info.fps).floor() as i64;
        let shown = self.shown_index.unwrap_or(0).max(0);
        (target - shown).max(0) as f64 / self.info.fps
    }
    fn set_playback(&mut self, playback: &Playback) {
        if self.transport.set_playback(*playback) {
            self.restart();
        }
    }
    fn seek(&mut self, seconds: f64) -> Option<f64> {
        let fps = self.info.fps.max(1.0);
        let last = self
            .info
            .duration
            .map_or(f64::MAX, |d| (d - 1.0 / fps).max(0.0));
        let at = seconds.clamp(0.0, last);
        let first = (at * fps).floor() as i64;
        self.transport.position = first as f64 / fps;
        // The picture already shown stays until the one asked for arrives.
        self.start_at(first);
        Some(self.transport.position)
    }
    fn playhead(&self) -> Option<(f64, Option<f64>)> {
        Some((self.transport.position, self.info.duration))
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod timeout_tests {
    use super::*;

    #[test]
    fn run_with_timeout_kills_hung_process() {
        if std::env::var_os("LUMAP_VIDEO_PROBE_HANG_HELPER").is_some() {
            std::thread::sleep(std::time::Duration::from_secs(10));
            return;
        }
        let exe = std::env::current_exe().unwrap();
        let mut cmd = std::process::Command::new(&exe);
        cmd.env("LUMAP_VIDEO_PROBE_HANG_HELPER", "1")
            .args([
                "--exact",
                "video::timeout_tests::run_with_timeout_kills_hung_process",
            ])
            .stdin(Stdio::null());
        let started = std::time::Instant::now();
        let err = run_with_timeout(
            &mut cmd,
            std::time::Duration::from_millis(80),
            Path::new("hung.mp4"),
            &exe,
        )
        .unwrap_err();
        let elapsed = started.elapsed();
        assert!(
            err.to_string().contains("timed out"),
            "unexpected error: {err}"
        );
        assert!(
            elapsed < std::time::Duration::from_secs(2),
            "must kill hung child quickly, took {elapsed:?}"
        );
    }
}
