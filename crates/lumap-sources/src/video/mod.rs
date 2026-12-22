//! Video playback through an external `ffmpeg` process.
//!
//! `ffprobe` reports the stream size, orientation, colour transfer, and exact frame-rate fraction;
//! `ffmpeg` decodes to raw RGBA on its stdout while a reader thread slices it into frames.
//! Nothing links against ffmpeg, so lumap stays MIT/Apache and any build of ffmpeg works: the one
//! named by `LUMAP_FFMPEG` (the settings), the one the installer ships next to the executable, or
//! the one on the PATH, in that order.

pub mod check;
pub mod probe;
mod whole;

pub use probe::{
    probe, probe_with_timeout, sibling, ColorInfo, HdrTransfer, Origin, Tools, VideoInfo,
    MAX_PIXELS, MAX_WIDTH, PROBE_TIMEOUT,
};

use crate::clock::Transport;
use crate::instep::InStep;
use crate::{Frame, FrameSource, SourceError, Standby};
use lumap_core::project::Playback;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{sync_channel, Receiver, TryRecvError};
use std::sync::{Arc, Mutex};

/// Decoded frames buffered ahead of the playhead.
pub const QUEUE_DEPTH: usize = 6;
/// A film nothing has shown for this long (seconds) lets its decoder go. A shorter rest keeps
/// it, waiting on the pictures nobody takes, so a surface that blinks off and on goes on at once.
pub const LET_GO: f64 = 2.0;

/// What a person is told of a film whose file is not whole, before it has shown where it ends.
const CUT_OFF: &str =
    "The file of this film looks cut off, so the film ends too soon. Copy it again.";

/// How long before its length a film may end and still be whole, in seconds: a second, or a
/// hundredth of a long film. Whole films end within a picture or two of their length.
fn may_miss(length: f64) -> f64 {
    (length / 100.0).max(1.0)
}

struct Decoder {
    child: Option<Child>,
    frames: Receiver<Frame>,
    ended: bool,
    /// The film's frame the last delivered picture is; one before `first` until one arrives.
    index: i64,
    /// The film's frame it starts at.
    first: i64,
    /// The file was cut off; known by the time the first picture arrives.
    cut_off: Arc<AtomicBool>,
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

fn build_filter_chain(tools: &Tools, info: &VideoInfo, size: (u32, u32)) -> String {
    let fps = info.fps_filter();
    let (w, h) = size;
    if let Some(hdr) = info.hdr {
        if tools.supports_tonemap() {
            return format!(
                "{fps},zscale=w={w}:h={h}:tin={}:min={}:pin={}:t=linear:npl=100,format=gbrpf32le,zscale=p=bt709,tonemap=tonemap=hable:desat=0,zscale=t=bt709:m=bt709:r=tv,format=rgba",
                hdr.transfer.as_str(),
                hdr.matrix,
                hdr.primaries
            );
        }
    }
    format!("{fps},scale={w}:{h}")
}

impl Decoder {
    /// Starts decoding at the film's frame `first`.
    fn spawn(
        tools: &Tools,
        path: &Path,
        info: &VideoInfo,
        first: i64,
        looping: bool,
        free_bufs: &Arc<Mutex<Vec<Vec<u8>>>>,
    ) -> Result<Self, SourceError> {
        let size = info.decoded_size();
        let vf = build_filter_chain(tools, info, size);
        crate::local_path::check_file(path)
            .map_err(|why| SourceError::Video(path.to_path_buf(), why))?;
        let mut command = crate::live_input::background(&tools.ffmpeg);
        command.args(["-v", "error", "-nostdin"]);
        command.args(crate::local_path::ONLY_FILES);
        if looping {
            command.args(["-stream_loop", "-1"]);
        }
        if let Some(at) = seek_seconds(first, info.fps) {
            command.args(["-ss", &format!("{at:.6}")]);
        }
        let mut child = command
            .arg("-i")
            .arg(path)
            .args([
                "-an", "-sn", "-vf", &vf, "-pix_fmt", "rgba", "-f", "rawvideo", "-",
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
        let cut_off = Arc::new(AtomicBool::new(false));
        let (file, cut) = (path.to_path_buf(), Arc::clone(&cut_off));
        std::thread::Builder::new()
            .name("lumap-video".into())
            .spawn(move || {
                // While ffmpeg starts, so it holds up no picture.
                cut.store(whole::cut_off(&file), Ordering::Relaxed);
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
            cut_off,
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
            cut_off: Arc::default(),
        }
    }

    /// True once it has delivered a picture.
    fn delivering(&self) -> bool {
        self.index >= self.first
    }

    /// How its ffmpeg ended, once it has: false when it says it could not do its work. One
    /// that came to the end of the film, or of what there is of its file, says it could.
    fn ended_well(&mut self) -> Option<bool> {
        let status = self.child.as_mut()?.try_wait().ok()??;
        Some(status.success())
    }

    /// Says where the film ended when its ffmpeg came to the end of the file without a fault
    /// and well before the length `info` gives. Silent when no picture came, as after a move
    /// past the last one there is: where that ended is not where the film does.
    fn ended_early(&mut self, info: &VideoInfo) -> Option<String> {
        use lumap_core::soundtrack::clock;
        let length = info.duration?;
        let at = (self.index + 1) as f64 / info.fps;
        // The length of the whole file may be that of a longer sound.
        let sure = info.own_duration || self.cut_off.load(Ordering::Relaxed);
        let early = self.delivering() && sure && at < length - may_miss(length);
        (early && self.ended_well() == Some(true)).then(|| {
            format!(
                "This film ends at {} of {}: the file looks cut off. Copy it again.",
                clock(at),
                clock(length)
            )
        })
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
        if let Some(mut child) = self.child.take() {
            // Reap the old ffmpeg process on a small thread so restarting or dropping a decoder
            // never stalls the frame loop.
            let spawned = std::thread::Builder::new()
                .name("lumap-video-reap".into())
                .spawn(move || {
                    let _ = child.kill();
                    let _ = child.wait();
                });
            if let Err(err) = spawned {
                log::debug!("video reap thread fallback: {err}");
            }
        }
    }
}

enum ProbeState {
    Ready,
    Pending {
        rx: Receiver<Result<VideoInfo, SourceError>>,
        pending_seek: Option<f64>,
    },
    Failed(String),
}

/// A video file as a frame source.
pub struct VideoSource {
    tools: Tools,
    path: PathBuf,
    info: VideoInfo,
    size: (u32, u32),
    probe: ProbeState,
    transport: Transport,
    /// Monotonic playhead in seconds along the active decoder's timeline (continues across loops).
    stream_pos: f64,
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
    /// Non-fatal note for the user (e.g. HDR film when the ffmpeg build lacks tone-mapping).
    warning: Option<String>,
    /// Says that its file was cut off, once that is known.
    cut_short: Option<String>,
}

impl VideoSource {
    /// Probes and starts decoding synchronously.
    pub fn open(tools: Tools, path: &Path, playback: Playback) -> Result<Self, SourceError> {
        let info = probe(&tools, path)?;
        let size = info.decoded_size();
        let warning = check_hdr_warning(&tools, path, &info);
        let mut v = Self {
            tools,
            path: path.to_path_buf(),
            info,
            size,
            probe: ProbeState::Ready,
            transport: Transport::new(playback),
            stream_pos: 0.0,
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
            warning,
            cut_short: None,
        };
        v.restart();
        Ok(v)
    }

    /// Returns immediately and runs `ffprobe` on a background thread so opening a phone film
    /// never blocks the wall or active output. Until probe and first decode finish, `frame`
    /// returns `None` (keeping whatever the surface previously showed) and `standby` reports
    /// [`Standby::Starting`].
    pub fn open_background(tools: Tools, path: &Path, playback: Playback) -> Self {
        let (tx, rx) = sync_channel(1);
        let probe_tools = tools.clone();
        let probe_path = path.to_path_buf();
        if let Err(err) = std::thread::Builder::new()
            .name("lumap-video-probe".into())
            .spawn(move || {
                let probed = probe(&probe_tools, &probe_path);
                // An HDR film asks this ffmpeg whether it can tone-map (`ffmpeg -filters`, up to
                // its time limit) here, once per ffmpeg, so the answer is known before the
                // frame loop reads it in `poll_probe` and when the decoder starts.
                if probed.as_ref().is_ok_and(|info| info.hdr.is_some()) {
                    probe_tools.supports_tonemap();
                }
                let _ = tx.send(probed);
            })
        {
            return Self::failed_open(tools, path, playback, err.to_string());
        }
        Self {
            tools,
            path: path.to_path_buf(),
            info: VideoInfo::new(2, 2, 25.0, None),
            size: (2, 2),
            probe: ProbeState::Pending {
                rx,
                pending_seek: None,
            },
            transport: Transport::new(playback),
            stream_pos: 0.0,
            decoder: None,
            current: None,
            shown_index: None,
            instep: InStep::default(),
            now: 0.0,
            started: Some(0.0),
            resting: None,
            free_bufs: Arc::new(Mutex::new(Vec::new())),
            retired: Vec::new(),
            error: None,
            warning: None,
            cut_short: None,
        }
    }

    fn failed_open(tools: Tools, path: &Path, playback: Playback, msg: String) -> Self {
        Self {
            tools,
            path: path.to_path_buf(),
            info: VideoInfo::new(2, 2, 25.0, None),
            size: (2, 2),
            probe: ProbeState::Failed(msg.clone()),
            transport: Transport::new(playback),
            stream_pos: 0.0,
            decoder: None,
            current: None,
            shown_index: None,
            instep: InStep::default(),
            now: 0.0,
            started: None,
            resting: None,
            free_bufs: Arc::new(Mutex::new(Vec::new())),
            retired: Vec::new(),
            error: Some(msg),
            warning: None,
            cut_short: None,
        }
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
            probe: ProbeState::Ready,
            transport: Transport::new(playback),
            stream_pos: first.max(0) as f64 / info.fps.max(1.0),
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
            warning: None,
            cut_short: None,
        }
    }

    /// True while background `ffprobe` is still running.
    #[must_use]
    pub fn is_probing(&self) -> bool {
        matches!(self.probe, ProbeState::Pending { .. })
    }

    /// Non-fatal playback warning, e.g. `"HDR film: colours may look pale"`.
    #[must_use]
    pub fn warning(&self) -> Option<&str> {
        self.warning.as_deref()
    }

    /// Stream information.
    #[must_use]
    pub fn info(&self) -> VideoInfo {
        self.info
    }

    /// Playhead in seconds (wrapped inside duration when looping).
    #[must_use]
    pub fn position(&self) -> f64 {
        self.transport.position
    }

    /// How many times the film has jumped ahead to get back in step with its clock.
    #[must_use]
    pub fn jumps(&self) -> u32 {
        self.instep.jumps()
    }

    fn update_transport_position(&mut self) {
        let fps = self.info.fps.max(1.0);
        if let Some(d) = self.info.duration.filter(|d| *d > 0.0) {
            if self.transport.playback.looping {
                self.transport.position = self.stream_pos.rem_euclid(d);
            } else {
                self.transport.position = self.stream_pos.clamp(0.0, (d - 1.0 / fps).max(0.0));
            }
        } else {
            self.transport.position = self.stream_pos.max(0.0);
        }
    }

    fn poll_probe(&mut self) -> bool {
        let ProbeState::Pending { rx, pending_seek } = &mut self.probe else {
            return matches!(self.probe, ProbeState::Ready);
        };
        let res = match rx.try_recv() {
            Ok(res) => res,
            Err(TryRecvError::Empty) => return false,
            Err(TryRecvError::Disconnected) => Err(SourceError::Video(
                self.path.clone(),
                "ffprobe ended unexpectedly".into(),
            )),
        };
        let seek_req = *pending_seek;
        match res {
            Ok(info) => {
                self.info = info;
                self.size = info.decoded_size();
                self.warning = check_hdr_warning(&self.tools, &self.path, &info);
                self.probe = ProbeState::Ready;
                if let Some(secs) = seek_req {
                    self.seek(secs);
                } else {
                    self.stream_pos = 0.0;
                    self.update_transport_position();
                    if self.resting.is_none() {
                        self.start_at(0);
                    }
                }
                true
            }
            Err(e) => {
                let msg = e.to_string();
                self.error = Some(msg.clone());
                self.started = None;
                self.probe = ProbeState::Failed(msg);
                false
            }
        }
    }

    fn restart(&mut self) {
        self.stream_pos = 0.0;
        self.transport.rewind();
        self.shown_index = Some(0);
        self.start_at(0);
    }

    /// Starts a decoder at the film's frame `first`, in place of the one running.
    fn start_at(&mut self, first: i64) {
        // The old one goes first (reaped on a thread): two decoders at once is what a slow
        // computer least needs.
        self.decoder = None;
        self.started = Some(self.now);
        let looping = self.transport.playback.looping;
        match Decoder::spawn(
            &self.tools,
            &self.path,
            &self.info,
            first,
            looping,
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

    fn reclaim_retired(&mut self, expected_bytes: usize) {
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
    }

    /// Restarts the decoder where the playhead will be in `lead` seconds: the picture holds
    /// for about that long and is then in step again. Too near the end (non-looping), it plays
    /// on as it is.
    fn jump(&mut self, lead: f64, behind: f64) {
        let speed = self.transport.playback.speed.max(0.0);
        let raw_at = self.stream_pos + lead * speed;
        let at = match (self.transport.playback.looping, self.info.duration) {
            (true, Some(d)) if d > 0.0 => raw_at.rem_euclid(d),
            (false, Some(d)) if raw_at > d - 1.0 => return,
            _ => raw_at.max(0.0),
        };
        let first = (at * self.info.fps).ceil() as i64;
        self.stream_pos = first as f64 / self.info.fps.max(1.0);
        self.update_transport_position();
        log::warn!(
            "{}: the picture was {behind:.1} s behind and not catching up; jumping to {at:.1} s",
            self.path.display()
        );
        self.start_at(first);
    }

    /// Back on show after a rest, with the playhead where its clock says: a looping film is
    /// wrapped into its loop and one that does not loop held at its last picture. The decoder
    /// that waited goes on when where it stopped is a queue's length or less behind; otherwise
    /// one starts at the playhead, so the time away is never decoded through.
    fn wake(&mut self) {
        let fps = self.info.fps.max(1.0);
        let looping = self.transport.playback.looping;
        self.update_transport_position();
        // A new watch: how late it was before the rest says nothing about now.
        self.instep.forget();
        let target_stream = (self.stream_pos * fps).floor() as i64;
        let keep = self.decoder.as_ref().is_some_and(|d| {
            if d.ended {
                !looping
            } else {
                (d.index..=d.index + QUEUE_DEPTH as i64).contains(&target_stream)
            }
        });
        if !keep {
            let target_in_clip = (self.transport.position * fps).floor() as i64;
            let first = target_in_clip.max(0);
            self.stream_pos = first as f64 / fps;
            self.start_at(first);
        }
    }
}

fn check_hdr_warning(tools: &Tools, path: &Path, info: &VideoInfo) -> Option<String> {
    if info.hdr.is_some() && !tools.supports_tonemap() {
        log::warn!("{}: HDR film: colours may look pale", path.display());
        Some("HDR film: colours may look pale".into())
    } else {
        None
    }
}

impl FrameSource for VideoSource {
    fn frame(&mut self, t: f64) -> Option<Arc<Frame>> {
        let dt = self.transport.step(t);
        self.now = t;
        if !self.poll_probe() {
            return self.current.clone();
        }
        self.stream_pos += dt;
        self.update_transport_position();
        if self.resting.take().is_some() {
            self.wake();
        }
        let target = (self.stream_pos * self.info.fps).floor() as i64;
        let mut needs_restart = false;
        let mut jump = None;
        let expected_bytes = (self.size.0 as usize) * (self.size.1 as usize) * 4;
        self.reclaim_retired(expected_bytes);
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
                    // Asked at each start, so *Restart* finds a file that was copied again.
                    let cut = d.cut_off.load(Ordering::Relaxed);
                    self.cut_short = cut.then(|| CUT_OFF.to_string());
                }
                if !d.ended {
                    let behind = (target - self.shown_index.unwrap_or(d.index)).max(0) as f64
                        / self.info.fps;
                    jump = self.instep.judge(t, behind).map(|lead| (lead, behind));
                }
            }
            if d.ended && d.index <= target {
                if self.transport.playback.looping {
                    if d.delivering() {
                        // Fallback when a container/fake decoder exits instead of looping cleanly.
                        needs_restart = true;
                    } else if self.error.is_none() {
                        self.error = Some("decoder ended without delivering a frame".into());
                    }
                } else {
                    // Hold the last frame; keep the position parked at the end.
                    let at = (d.index + 1) as f64 / self.info.fps;
                    let early = self.info.duration.is_none_or(|len| at < len - 1.0);
                    if self.error.is_none() && early {
                        if !d.delivering() && self.current.is_none() {
                            self.error = Some("decoder ended without delivering a frame".into());
                        } else if d.ended_well() == Some(false) {
                            self.error = Some("the film stopped in the middle".into());
                        } else if self.cut_short.as_deref().is_none_or(|said| said == CUT_OFF) {
                            // Said once: a film held at its end comes by here at every frame.
                            if let Some(said) = d.ended_early(&self.info) {
                                self.cut_short = Some(said);
                            }
                        }
                    }
                    self.stream_pos = (d.index.max(0) as f64) / self.info.fps;
                    self.update_transport_position();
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

    fn standby(&self) -> Option<Standby> {
        match &self.probe {
            ProbeState::Pending { .. } => Some(Standby::Starting),
            ProbeState::Failed(why) => Some(Standby::Retrying(why.clone())),
            ProbeState::Ready => {
                if self.current.is_none() {
                    if let Some(err) = &self.error {
                        return Some(Standby::Retrying(err.clone()));
                    }
                    if self.started.is_some() {
                        return Some(Standby::Starting);
                    }
                }
                None
            }
        }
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
        let dt = self.transport.step(t);
        self.now = t;
        if matches!(self.probe, ProbeState::Ready) {
            self.stream_pos += dt;
            self.update_transport_position();
        }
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
        if !matches!(self.probe, ProbeState::Ready)
            || self.resting.is_some()
            || self.transport.playback.paused
            || self.decoder.is_none()
        {
            return 0.0;
        }
        let target = (self.stream_pos * self.info.fps).floor() as i64;
        let shown = self.shown_index.unwrap_or(0).max(0);
        (target - shown).max(0) as f64 / self.info.fps
    }

    fn is_buffering(&self) -> bool {
        match &self.probe {
            ProbeState::Pending { .. } => true,
            ProbeState::Failed(_) => false,
            ProbeState::Ready => {
                if self.transport.playback.paused || self.resting.is_some() || self.error.is_some()
                {
                    return false;
                }
                if self.current.is_none() && self.started.is_some() {
                    return true;
                }
                let target = (self.stream_pos * self.info.fps).floor() as i64;
                self.decoder
                    .as_ref()
                    .is_some_and(|d| !d.ended && d.index < target)
            }
        }
    }

    fn buffer_error(&self) -> Option<&str> {
        match &self.probe {
            ProbeState::Failed(msg) => Some(msg.as_str()),
            _ => self.error.as_deref(),
        }
    }

    fn cut_short(&self) -> Option<&str> {
        self.cut_short.as_deref()
    }

    fn set_playback(&mut self, playback: &Playback) {
        let was_looping = self.transport.playback.looping;
        let restarted = self.transport.set_playback(*playback);
        if let ProbeState::Pending { pending_seek, .. } = &mut self.probe {
            if restarted {
                *pending_seek = None;
                self.transport.rewind();
            }
            return;
        }
        if !matches!(self.probe, ProbeState::Ready) {
            return;
        }
        if restarted {
            self.restart();
        } else if was_looping != playback.looping {
            // Re-spawn decoder at current position so `-stream_loop -1` matches the new flag.
            let fps = self.info.fps.max(1.0);
            self.update_transport_position();
            let first = (self.transport.position * fps).floor() as i64;
            self.stream_pos = first as f64 / fps;
            self.start_at(first.max(0));
        }
    }

    fn seek(&mut self, seconds: f64) -> Option<f64> {
        let seconds = if seconds.is_finite() {
            seconds.max(0.0)
        } else {
            0.0
        };
        if let ProbeState::Pending { pending_seek, .. } = &mut self.probe {
            *pending_seek = Some(seconds);
            self.transport.position = seconds;
            return Some(seconds);
        }
        let fps = self.info.fps.max(1.0);
        let last = self
            .info
            .duration
            .map_or(f64::MAX, |d| (d - 1.0 / fps).max(0.0));
        let at = seconds.clamp(0.0, last);
        let first = (at * fps).floor() as i64;
        self.stream_pos = first as f64 / fps;
        self.update_transport_position();
        // The picture already shown stays until the one asked for arrives.
        self.start_at(first);
        Some(self.transport.position)
    }

    fn playhead(&self) -> Option<(f64, Option<f64>)> {
        let dur = matches!(self.probe, ProbeState::Ready)
            .then_some(self.info.duration)
            .flatten();
        Some((self.transport.position, dur))
    }
}

#[cfg(test)]
mod tests;
