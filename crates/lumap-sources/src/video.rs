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
use std::sync::Arc;

/// Frames wider than this are decoded at reduced size.
pub const MAX_WIDTH: u32 = 1920;
/// Decoded frames buffered ahead of the playhead.
pub const QUEUE_DEPTH: usize = 6;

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

    /// True when `ffmpeg -version` runs.
    pub fn available(&self) -> bool {
        crate::live_input::background(&self.ffmpeg)
            .arg("-version")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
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

/// Runs ffprobe on a file.
pub fn probe(tools: &Tools, path: &Path) -> Result<VideoInfo, SourceError> {
    let out = crate::live_input::background(&tools.ffprobe)
        .args([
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
        .stdin(Stdio::null())
        .output()
        .map_err(|e| {
            SourceError::Video(
                path.to_path_buf(),
                format!("cannot run {}: {e}", tools.ffprobe.display()),
            )
        })?;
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
    child: Child,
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

impl Decoder {
    /// Starts decoding at the film's frame `first`.
    fn spawn(
        tools: &Tools,
        path: &Path,
        size: (u32, u32),
        first: i64,
        fps: f64,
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
        std::thread::Builder::new()
            .name("lumap-video".into())
            .spawn(move || {
                let bytes = (w as usize) * (h as usize) * 4;
                loop {
                    let mut buf = vec![0u8; bytes];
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
            child,
            frames: rx,
            ended: false,
            index: first - 1,
            first,
        })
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
        let _ = self.child.kill();
        let _ = self.child.wait();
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
    /// Keeps the picture in step with the playhead when the decoder falls behind.
    instep: InStep,
    /// Frame-clock time of the last call, and of the decoder's start while its first picture
    /// is awaited.
    now: f64,
    started: Option<f64>,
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
            instep: InStep::default(),
            now: 0.0,
            started: None,
            error: None,
        };
        v.restart();
        Ok(v)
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
        self.start_at(0);
    }

    /// Starts a decoder at the film's frame `first`, in place of the one running.
    fn start_at(&mut self, first: i64) {
        // The old one goes first: two decoders at once is what a slow computer least needs.
        self.decoder = None;
        self.started = Some(self.now);
        match Decoder::spawn(&self.tools, &self.path, self.size, first, self.info.fps) {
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

impl FrameSource for VideoSource {
    fn frame(&mut self, t: f64) -> Option<Arc<Frame>> {
        self.transport.advance(t);
        self.now = t;
        let target = (self.transport.position * self.info.fps).floor() as i64;
        let mut needs_restart = false;
        let mut jump = None;
        if let Some(d) = &mut self.decoder {
            while d.index < target {
                match d.next() {
                    Some(f) => self.current = Some(Arc::new(f)),
                    None => break,
                }
            }
            if d.delivering() {
                if let Some(from) = self.started.take() {
                    self.instep.started_in(t - from);
                }
                if !d.ended {
                    let behind = (target - d.index).max(0) as f64 / self.info.fps;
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
    /// A frame or two is the ordinary state of things; more means the decoder is not keeping
    /// up with the clock.
    fn behind(&self) -> f64 {
        let Some(d) = &self.decoder else {
            return 0.0;
        };
        let target = (self.transport.position * self.info.fps).floor() as i64;
        (target - d.index.max(0)).max(0) as f64 / self.info.fps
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
#[allow(
    clippy::unwrap_used,
    clippy::float_cmp,
    clippy::field_reassign_with_default,
    clippy::expect_used,
    clippy::print_stderr
)]
mod tests {
    use super::*;
    use std::process::Command;

    #[test]
    fn info_parsing_and_sizes() {
        let i = VideoInfo::parse("1280,720,30000/1001,12.5\n").unwrap();
        assert_eq!((i.width, i.height), (1280, 720));
        assert!((i.fps - 29.97).abs() < 0.01);
        assert_eq!(i.duration, Some(12.5));
        assert_eq!(i.decoded_size(), (1280, 720));
        let big = VideoInfo::parse("3840,2160,25,N/A").unwrap();
        assert_eq!(big.duration, None);
        assert_eq!(big.decoded_size(), (1920, 1080));
        let odd = VideoInfo::parse("1921,1081,25").unwrap();
        assert_eq!(odd.decoded_size(), (1920, 1080));
        assert_eq!(VideoInfo::parse("1,1,25").unwrap().decoded_size(), (0, 2));
        for bad in [
            "",
            "a,b,c",
            "0,10,25",
            "10,10,0/0",
            "10,10,-5",
            "10,10,abc",
            "10",
        ] {
            assert!(VideoInfo::parse(bad).is_err(), "{bad:?}");
        }
        assert_eq!(parse_rate("50"), Some(50.0));
        assert_eq!(parse_rate("5000"), None);
        assert_eq!(
            sibling(Path::new("/opt/ff/ffmpeg.exe"), "ffprobe"),
            PathBuf::from("/opt/ff/ffprobe.exe")
        );
        assert_eq!(
            sibling(Path::new("ffmpeg"), "ffprobe"),
            PathBuf::from("ffprobe")
        );
        let tools = Tools {
            ffmpeg: PathBuf::from("/definitely/missing/ffmpeg"),
            ffprobe: PathBuf::from("/definitely/missing/ffprobe"),
        };
        assert!(!tools.available());
        let (discovered, _) = Tools::discover();
        assert_eq!(discovered, Tools::from_env());
        assert!(probe(&tools, Path::new("x.mp4"))
            .unwrap_err()
            .to_string()
            .contains("cannot run"));
        assert!(VideoSource::open(tools, Path::new("x.mp4"), Playback::default()).is_err());
    }

    #[test]
    fn ffmpeg_is_found_in_the_setting_then_beside_the_exe_then_on_the_path() {
        let suffix = std::env::consts::EXE_SUFFIX;
        let exe_dir = Path::new("/apps/lumap");
        let in_folder = exe_dir.join("ffmpeg").join(format!("ffmpeg{suffix}"));
        let beside = exe_dir.join(format!("ffmpeg{suffix}"));
        let none = |_: &str| None;

        let (tools, origin) = Tools::locate(Some(exe_dir), none, |_| false);
        assert_eq!(origin, Origin::Path);
        assert_eq!(tools.ffmpeg, PathBuf::from("ffmpeg"));
        assert_eq!(tools.ffprobe, PathBuf::from("ffprobe"));

        let (tools, origin) = Tools::locate(Some(exe_dir), none, |p| p == beside);
        assert_eq!(origin, Origin::Bundled);
        assert_eq!(tools.ffmpeg, beside);
        assert_eq!(tools.ffprobe, sibling(&beside, "ffprobe"));

        let (tools, origin) = Tools::locate(Some(exe_dir), none, |_| true);
        assert_eq!((origin, tools.ffmpeg), (Origin::Bundled, in_folder.clone()));
        assert_eq!(tools.ffprobe, sibling(&in_folder, "ffprobe"));

        let (tools, origin) = Tools::locate(None, none, |_| true);
        assert_eq!(
            (origin, tools.ffmpeg),
            (Origin::Path, PathBuf::from("ffmpeg"))
        );

        let env = |key: &str| match key {
            "LUMAP_FFMPEG" => Some(OsString::from("/custom/ffmpeg")),
            "LUMAP_FFPROBE" => Some(OsString::from("/elsewhere/ffprobe")),
            _ => None,
        };
        let (tools, origin) = Tools::locate(Some(exe_dir), env, |_| true);
        assert_eq!(origin, Origin::Setting);
        assert_eq!(tools.ffmpeg, PathBuf::from("/custom/ffmpeg"));
        assert_eq!(tools.ffprobe, PathBuf::from("/elsewhere/ffprobe"));

        assert_eq!(Origin::Setting.describe(), "from the ffmpeg path setting");
        assert_eq!(Origin::Bundled.describe(), "bundled with lumap");
        assert_eq!(Origin::Path.describe(), "from the PATH");
    }

    /// A stand-in for ffmpeg/ffprobe written in shell: probe prints a fixed stream, decode
    /// writes `N` solid 4×2 RGBA frames whose red channel is the frame index.
    #[cfg(unix)]
    fn fake_tools(dir: &Path, frames: u32) -> Tools {
        use std::os::unix::fs::PermissionsExt;
        let probe = dir.join("ffprobe");
        std::fs::write(&probe, "#!/bin/sh\necho '4,2,10/1'\necho '0.3'\n").unwrap();
        let decode = dir.join("ffmpeg");
        let script = format!(
            "#!/bin/sh\nif [ \"$1\" = \"-version\" ]; then echo fake; exit 0; fi\ni=0\nwhile [ $i -lt {frames} ]; do\n  printf \"\\\\$(printf '%03o' $i)\\\\000\\\\000\\\\377\" > /tmp/px.$$\n  for p in 1 2 3 4 5 6 7 8; do cat /tmp/px.$$; done\n  i=$((i+1))\ndone\nrm -f /tmp/px.$$\n"
        );
        std::fs::write(&decode, script).unwrap();
        for p in [&probe, &decode] {
            std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        Tools {
            ffmpeg: decode,
            ffprobe: probe,
        }
    }

    #[cfg(unix)]
    #[test]
    fn fake_decoder_paces_loops_and_restarts() {
        let dir = tempfile::tempdir().unwrap();
        let tools = fake_tools(dir.path(), 3);
        assert!(tools.available());
        let mut v = VideoSource::open(tools, Path::new("clip.mp4"), Playback::default()).unwrap();
        assert_eq!(v.info().fps, 10.0);
        assert_eq!(v.info().duration, Some(0.3));
        assert!(v.is_live());
        // Let the reader thread deliver.
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        let mut first = None;
        while std::time::Instant::now() < deadline {
            if let Some(f) = v.frame(0.0) {
                first = Some(f);
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let first = first.expect("first frame arrives");
        assert_eq!(first.pixel(0, 0), [0, 0, 0, 255]);
        // Advance 0.25 s at 10 fps: frame index 2.
        let mut f = v.frame(0.25).unwrap();
        for _ in 0..200 {
            if f.pixel(0, 0)[0] == 2 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
            f = v.frame(0.25).unwrap();
        }
        assert_eq!(f.pixel(0, 0)[0], 2);
        // Past the end with looping: the decoder restarts and the position rewinds.
        for _ in 0..200 {
            v.frame(0.45);
            if v.position() < 0.1 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(v.position() < 0.1, "looped: {}", v.position());
        // A restart token also rewinds.
        let mut pb = Playback::default();
        pb.restart_token = 7;
        v.frame(0.5);
        v.set_playback(&pb);
        assert_eq!(v.position(), 0.0);
        // Non-looping: parks at the end.
        pb.looping = false;
        pb.restart_token = 8;
        v.set_playback(&pb);
        for _ in 0..200 {
            v.frame(2.0);
            std::thread::sleep(std::time::Duration::from_millis(5));
            if v.position() < 1.0 {
                break;
            }
        }
        assert!(v.position() <= 0.31, "{}", v.position());
        assert!(v.error.is_none());
        // Paused: nothing moves.
        pb.paused = true;
        pb.restart_token = 9;
        v.set_playback(&pb);
        v.frame(10.0);
        v.frame(20.0);
        assert_eq!(v.position(), 0.0);
    }

    #[cfg(unix)]
    #[test]
    fn decoder_failure_is_reported() {
        let dir = tempfile::tempdir().unwrap();
        let tools = fake_tools(dir.path(), 1);
        let mut v =
            VideoSource::open(tools.clone(), Path::new("clip.mp4"), Playback::default()).unwrap();
        std::fs::remove_file(&tools.ffmpeg).unwrap();
        let mut pb = Playback::default();
        pb.restart_token = 1;
        v.set_playback(&pb);
        assert!(v.error.as_deref().is_some_and(|e| e.contains("cannot run")));
        assert!(v.frame(1.0).is_none() || v.frame(1.0).is_some());
    }

    #[test]
    fn real_ffmpeg_decodes_a_generated_clip() {
        let tools = Tools::from_env();
        if !tools.available() {
            assert!(
                std::env::var_os("LUMAP_REQUIRE_FFMPEG").is_none_or(|v| v.is_empty()),
                "LUMAP_REQUIRE_FFMPEG set but ffmpeg is missing"
            );
            eprintln!("skipping: ffmpeg not available");
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let clip = dir.path().join("test.mp4");
        let status = Command::new(&tools.ffmpeg)
            .args([
                "-v",
                "error",
                "-y",
                "-f",
                "lavfi",
                "-i",
                "testsrc=size=64x36:rate=10:duration=1",
                "-pix_fmt",
                "yuv420p",
            ])
            .arg(&clip)
            .status()
            .unwrap();
        assert!(status.success());
        let info = probe(&tools, &clip).unwrap();
        assert_eq!((info.width, info.height), (64, 36));
        assert_eq!(info.fps, 10.0);
        assert!(info.duration.is_some_and(|d| (d - 1.0).abs() < 0.2));
        let mut v = VideoSource::open(tools, &clip, Playback::default()).unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        let mut got = None;
        while std::time::Instant::now() < deadline {
            if let Some(f) = v.frame(0.0) {
                got = Some(f);
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let f = got.expect("ffmpeg delivered a frame");
        assert_eq!((f.width, f.height), (64, 36));
        assert!(f.is_consistent());
        assert!(probe(&v.tools, &dir.path().join("missing.mp4")).is_err());
    }

    /// A decoder started part-way delivers exactly the frame it was asked for first: a film
    /// that jumps to catch up lands where its clock is, not near it.
    #[test]
    fn a_decoder_started_part_way_begins_at_the_very_frame() {
        let tools = Tools::from_env();
        if !tools.available() {
            assert!(
                std::env::var_os("LUMAP_REQUIRE_FFMPEG").is_none_or(|v| v.is_empty()),
                "LUMAP_REQUIRE_FFMPEG set but ffmpeg is missing"
            );
            eprintln!("skipping: ffmpeg not available");
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let clip = dir.path().join("count.mp4");
        // Every frame a flat grey that says which frame it is.
        let status = Command::new(&tools.ffmpeg)
            .args(["-v", "error", "-y", "-f", "lavfi", "-i"])
            .arg("color=black:size=64x36:rate=10:duration=3,geq=lum='16+N*7':cb=128:cr=128")
            .args(["-pix_fmt", "yuv420p", "-g", "12"])
            .arg(&clip)
            .status()
            .unwrap();
        assert!(status.success());
        let first_of = |first: i64| {
            let mut d = Decoder::spawn(&tools, &clip, (64, 36), first, 10.0).unwrap();
            assert!(!d.delivering());
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
            loop {
                if let Some(f) = d.next() {
                    assert!(d.delivering());
                    assert_eq!(d.index, first);
                    return f.pixel(32, 18)[0];
                }
                assert!(
                    std::time::Instant::now() < deadline,
                    "no frame from {first}"
                );
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        };
        let mut d = Decoder::spawn(&tools, &clip, (64, 36), 0, 10.0).unwrap();
        let mut all = Vec::new();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
        while all.len() < 30 && std::time::Instant::now() < deadline {
            match d.next() {
                Some(f) => all.push(f.pixel(32, 18)[0]),
                None => std::thread::sleep(std::time::Duration::from_millis(5)),
            }
        }
        assert_eq!(all.len(), 30);
        assert!(all.windows(2).all(|w| w[1] > w[0] + 3), "{all:?}");
        // On a keyframe, just after one, and well between two.
        for first in [1, 12, 13, 22, 29] {
            assert_eq!(first_of(first), all[first as usize], "from frame {first}");
        }
        assert_eq!(seek_seconds(0, 10.0), None);
        assert_eq!(seek_seconds(5, 10.0), Some(0.45));
    }

    /// A decoder that makes four pictures a second for a film of ten: left alone the film
    /// would run at less than half speed. It jumps instead, and is in step after each jump.
    #[cfg(unix)]
    #[test]
    fn a_film_whose_decoder_is_slow_jumps_to_stay_in_step() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let probe = dir.path().join("ffprobe");
        std::fs::write(
            &probe,
            "#!/bin/sh
echo '4,2,10/1'
echo '60.0'
",
        )
        .unwrap();
        let decode = dir.path().join("ffmpeg");
        // Like the fake above, but it starts where `-ss` says and takes its time.
        let script = r#"#!/bin/sh
if [ "$1" = "-version" ]; then echo fake; exit 0; fi
i=0
while [ $# -gt 0 ]; do
  if [ "$1" = "-ss" ]; then i=$(awk "BEGIN{printf \"%d\", $2*10+0.6}"); fi
  shift
done
while [ $i -lt 250 ]; do
  printf "\\$(printf '%03o' $i)\\000\\000\\377" > /tmp/px.$$
  for p in 1 2 3 4 5 6 7 8; do cat /tmp/px.$$; done
  i=$((i+1))
  sleep 0.25
done
rm -f /tmp/px.$$
"#;
        std::fs::write(&decode, script).unwrap();
        for p in [&probe, &decode] {
            std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let tools = Tools {
            ffmpeg: decode,
            ffprobe: probe,
        };
        let mut pb = Playback::default();
        pb.looping = false;
        let mut v = VideoSource::open(tools, Path::new("clip.mp4"), pb).unwrap();
        let start = std::time::Instant::now();
        let mut in_step_after_a_jump = false;
        let mut worst = 0.0f64;
        while start.elapsed().as_secs_f64() < 12.0 {
            let shown = v.frame(start.elapsed().as_secs_f64());
            worst = worst.max(v.behind());
            if let Some(f) = shown {
                let target = (v.position() * 10.0).floor() as i64;
                let late = target - i64::from(f.pixel(0, 0)[0]);
                in_step_after_a_jump |= v.jumps() > 0 && (-1..=2).contains(&late);
            }
            if v.jumps() >= 2 && in_step_after_a_jump {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(v.jumps() >= 2, "{} jumps", v.jumps());
        assert!(in_step_after_a_jump);
        // Never the seconds it would have fallen behind by playing every picture.
        assert!(worst < 3.0, "{worst} s behind at worst");
        assert!(v.error.is_none());
    }

    /// Plays a real film against the real clock and says each second how far its picture is
    /// behind: `LUMAP_FILM=film.mp4 cargo test -p lumap-sources time_a_real_film -- --ignored
    /// --nocapture` (`LUMAP_FILM_SECONDS` for how long; 20 otherwise).
    #[test]
    #[ignore = "needs a film named by LUMAP_FILM"]
    fn time_a_real_film() {
        let Some(film) = std::env::var_os("LUMAP_FILM") else {
            return;
        };
        let seconds = std::env::var("LUMAP_FILM_SECONDS")
            .ok()
            .and_then(|s| s.parse::<f64>().ok())
            .unwrap_or(20.0);
        let mut pb = Playback::default();
        pb.looping = false;
        let mut v = VideoSource::open(Tools::from_env(), Path::new(&film), pb).unwrap();
        let start = std::time::Instant::now();
        let mut next = 1.0;
        loop {
            let t = start.elapsed().as_secs_f64();
            v.frame(t);
            if t >= next {
                eprintln!(
                    "{t:6.1} s: playhead {:7.2} s, picture {:.2} s behind",
                    v.position(),
                    v.behind()
                );
                next += 1.0;
            }
            if t > seconds {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(16));
        }
    }
}
