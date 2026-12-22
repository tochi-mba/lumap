//! Probing video streams with `ffprobe` and locating the `ffmpeg` tools.

use crate::SourceError;
use std::cmp::Ordering;
use std::collections::HashMap;
use std::ffi::OsString;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Mutex, OnceLock};

/// Maximum side length in pixels when decoding video frames.
pub const MAX_WIDTH: u32 = 1920;
/// Maximum total pixels per decoded video frame (`1920 x 1080`).
pub const MAX_PIXELS: u64 = 1920 * 1080;
/// Maximum time `ffprobe` is allowed to run before being killed so a sleeping network drive
/// or stalled subprocess cannot hang content opening forever.
pub const PROBE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5);

/// What each `ffmpeg` was asked it can do, and its answer.
static CAN_DO: OnceLock<Mutex<HashMap<(PathBuf, &'static str), bool>>> = OnceLock::new();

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

    /// True when this `ffmpeg` build includes both `zscale` and `tonemap` for HDR-to-SDR
    /// tone-mapping. Cached per `ffmpeg` path.
    pub fn supports_tonemap(&self) -> bool {
        self.can_do("-filters", "zscale") && self.can_do("-filters", "tonemap")
    }

    /// True when this `ffmpeg` build includes the decoder `name`. Cached per `ffmpeg` path.
    pub fn has_decoder(&self, name: &'static str) -> bool {
        self.can_do("-decoders", name)
    }

    /// True when `ffmpeg <list>` names `name`; asked once per `ffmpeg` path.
    fn can_do(&self, list: &'static str, name: &'static str) -> bool {
        let cache = CAN_DO.get_or_init(|| Mutex::new(HashMap::new()));
        let key = (self.ffmpeg.clone(), name);
        if let Ok(guard) = cache.lock() {
            if let Some(&can) = guard.get(&key) {
                return can;
            }
        }
        let mut cmd = crate::live_input::background(&self.ffmpeg);
        cmd.args(["-hide_banner", list]).stdin(Stdio::null());
        let can = run_with_timeout(&mut cmd, PROBE_TIMEOUT, Path::new(""), &self.ffmpeg).is_ok_and(
            |out| out.status.success() && list_names(&String::from_utf8_lossy(&out.stdout), name),
        );
        if let Ok(mut guard) = cache.lock() {
            guard.insert(key, can);
        }
        can
    }
}

/// True when `list`, what `ffmpeg -filters` or `-decoders` prints (flags, then the name, on each
/// line), has `name`.
pub(crate) fn list_names(list: &str, name: &str) -> bool {
    list.lines()
        .any(|line| line.split_whitespace().nth(1) == Some(name))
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

/// High-dynamic-range transfer characteristic reported by `ffprobe`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HdrTransfer {
    /// SMPTE ST 2084 (Perceptual Quantizer / HDR10 / Dolby Vision).
    Pq,
    /// ARIB STD-B67 (Hybrid Log-Gamma).
    Hlg,
}

impl HdrTransfer {
    /// `ffmpeg` `color_transfer` / `tin` name.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pq => "smpte2084",
            Self::Hlg => "arib-std-b67",
        }
    }
}

/// HDR colour metadata needed to tone-map back to SDR BT.709.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ColorInfo {
    /// Transfer characteristic (PQ or HLG).
    pub transfer: HdrTransfer,
    /// Colour primaries for `zscale` (`pin`), e.g. `"bt2020"`.
    pub primaries: &'static str,
    /// Colour matrix for `zscale` (`min`), e.g. `"bt2020nc"`.
    pub matrix: &'static str,
}

/// What ffprobe reported.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VideoInfo {
    /// Oriented display width in pixels (already swapped when rotated 90 or 270 degrees).
    pub width: u32,
    /// Oriented display height in pixels (already swapped when rotated 90 or 270 degrees).
    pub height: u32,
    /// Frames per second (average frame rate).
    pub fps: f64,
    /// Exact frame rate numerator passed to ffmpeg's `fps` filter.
    pub fps_num: u32,
    /// Exact frame rate denominator passed to ffmpeg's `fps` filter.
    pub fps_den: u32,
    /// Duration in seconds, when known.
    pub duration: Option<f64>,
    /// Clockwise display rotation in degrees (`0`, `90`, `180`, or `270`).
    pub rotation: i32,
    /// HDR metadata when the video uses PQ or HLG transfer.
    pub hdr: Option<ColorInfo>,
    /// How wide one of its pixels is over how tall, as `(across, down)`, turned with the
    /// picture. `(1, 1)` for nearly every film; a widescreen DVD has `(64, 45)`.
    pub pixel_shape: (u32, u32),
    /// The colour matrix (as `scale` names it) to read the film with when it does not say its
    /// own and ffmpeg would guess another than a player does. `None` leaves it to ffmpeg.
    pub unsaid_matrix: Option<&'static str>,
    /// The decoder that gives the film's see-through parts, which ffmpeg's own drops. `None`
    /// for a film without any, or whose usual decoder keeps them.
    pub clear_decoder: Option<&'static str>,
}

impl VideoInfo {
    /// Constructs a [`VideoInfo`] from dimensions, rational/float frame rate, and duration.
    #[must_use]
    pub fn new(width: u32, height: u32, fps: f64, duration: Option<f64>) -> Self {
        let (fps_num, fps_den) = float_to_fraction(fps);
        Self {
            width,
            height,
            fps,
            fps_num,
            fps_den,
            duration,
            rotation: 0,
            hdr: None,
            pixel_shape: (1, 1),
            unsaid_matrix: None,
            clear_decoder: None,
        }
    }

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
        let (fps_num, fps_den, fps) = parse_rate_fraction(parts[2])
            .ok_or_else(|| format!("bad frame rate {:?}", parts[2]))?;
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
            fps_num,
            fps_den,
            duration,
            rotation: 0,
            hdr: None,
            pixel_shape: (1, 1),
            unsaid_matrix: None,
            clear_decoder: None,
        })
    }

    /// Parses `ffprobe -of json` output, extracting orientation (`side_data_list` rotation or
    /// `tags.rotate`), exact rational frame rate, HDR `color_transfer`, and duration.
    pub fn parse_json(json: &str) -> Result<Self, String> {
        let root: serde_json::Value =
            serde_json::from_str(json).map_err(|e| format!("bad ffprobe json: {e}"))?;
        let stream = root
            .get("streams")
            .and_then(|s| s.get(0))
            .ok_or("ffprobe json had no video stream")?;
        let raw_w = stream
            .get("width")
            .and_then(serde_json::Value::as_u64)
            .and_then(|v| u32::try_from(v).ok())
            .ok_or("missing width in ffprobe json")?;
        let raw_h = stream
            .get("height")
            .and_then(serde_json::Value::as_u64)
            .and_then(|v| u32::try_from(v).ok())
            .ok_or("missing height in ffprobe json")?;
        if raw_w == 0 || raw_h == 0 {
            return Err("zero-sized video".into());
        }
        let rate_str = stream
            .get("avg_frame_rate")
            .and_then(serde_json::Value::as_str)
            .filter(|s| parse_rate_fraction(s).is_some())
            .or_else(|| {
                stream
                    .get("r_frame_rate")
                    .and_then(serde_json::Value::as_str)
            })
            .ok_or("missing frame rate in ffprobe json")?;
        let (fps_num, fps_den, fps) =
            parse_rate_fraction(rate_str).ok_or_else(|| format!("bad frame rate {rate_str:?}"))?;
        let rotation = extract_rotation(stream);
        let (width, height) = if rotation == 90 || rotation == 270 {
            (raw_h, raw_w)
        } else {
            (raw_w, raw_h)
        };
        let (across, down) = extract_pixel_shape(stream);
        let pixel_shape = if rotation == 90 || rotation == 270 {
            (down, across)
        } else {
            (across, down)
        };
        let duration = extract_duration(&root, stream, fps);
        let hdr = extract_hdr(stream);
        Ok(Self {
            width,
            height,
            fps,
            fps_num,
            fps_den,
            duration,
            rotation,
            hdr,
            pixel_shape,
            unsaid_matrix: extract_unsaid_matrix(stream, (raw_w, raw_h), hdr.is_some()),
            clear_decoder: extract_clear_decoder(stream),
        })
    }

    /// Parses either `ffprobe -of json` output or legacy CSV lines.
    pub fn parse_probe(stdout: &str) -> Result<Self, String> {
        if stdout.trim_start().starts_with('{') {
            return Self::parse_json(stdout);
        }
        let joined = stdout
            .lines()
            .filter(|l| !l.trim().is_empty())
            .collect::<Vec<_>>()
            .join(",");
        Self::parse(&joined)
    }

    /// Its size in square pixels, turned the way it is shown: a side is made longer, never
    /// shorter, so no detail is lost.
    fn square_size(&self) -> (u32, u32) {
        let (across, down) = self.pixel_shape;
        let longer = |side: u32, by: u32, over: u32| {
            (f64::from(side) * f64::from(by) / f64::from(over)).round() as u32
        };
        match across.cmp(&down) {
            Ordering::Greater => (longer(self.width, across, down.max(1)), self.height),
            Ordering::Less => (self.width, longer(self.height, down, across.max(1))),
            Ordering::Equal => (self.width, self.height),
        }
    }

    /// Decoded size: keeps the shape it is meant to be seen in ([`Self::pixel_shape`]), caps
    /// longest side at [`MAX_WIDTH`] and total pixels at [`MAX_PIXELS`], rounded to even
    /// dimensions at least `2 x 2`.
    #[must_use]
    pub fn decoded_size(&self) -> (u32, u32) {
        let (w, h) = self.square_size();
        if w == 0 || h == 0 {
            return (2, 2);
        }
        let pixels = u64::from(w) * u64::from(h);
        if w <= MAX_WIDTH && h <= MAX_WIDTH && pixels <= MAX_PIXELS {
            return ((w & !1).max(2), (h & !1).max(2));
        }
        let scale_side = f64::from(MAX_WIDTH) / f64::from(w.max(h));
        let scale_area = (MAX_PIXELS as f64 / pixels as f64).sqrt();
        let scale = scale_side.min(scale_area);
        let nw = ((f64::from(w) * scale).round() as u32 & !1).max(2);
        let nh = ((f64::from(h) * scale).round() as u32 & !1).max(2);
        (nw, nh)
    }

    /// Exact `fps=<num>/<den>` filter expression for ffmpeg.
    #[must_use]
    pub fn fps_filter(&self) -> String {
        format!("fps={}/{}", self.fps_num.max(1), self.fps_den.max(1))
    }
}

fn extract_rotation(stream: &serde_json::Value) -> i32 {
    let from_side_data = stream
        .get("side_data_list")
        .and_then(serde_json::Value::as_array)
        .and_then(|list| {
            list.iter().find_map(|item| {
                item.get("rotation").and_then(|v| {
                    v.as_f64()
                        .or_else(|| v.as_str().and_then(|s| s.trim().parse::<f64>().ok()))
                })
            })
        });
    let from_tag = stream
        .get("tags")
        .and_then(|t| t.get("rotate"))
        .and_then(|v| {
            v.as_f64()
                .or_else(|| v.as_str().and_then(|s| s.trim().parse::<f64>().ok()))
        });
    from_side_data
        .or(from_tag)
        .filter(|deg| deg.is_finite())
        .map_or(0, normalize_rotation)
}

fn normalize_rotation(deg: f64) -> i32 {
    let rounded = (deg.round() as i32).rem_euclid(360);
    ((rounded + 45) / 90 * 90) % 360
}

/// The shape of a pixel, `num:den`. One that is unknown (`0:1`, `N/A`), or further from square
/// than any film is, counts as square.
fn extract_pixel_shape(stream: &serde_json::Value) -> (u32, u32) {
    const MOST: u32 = 4;
    stream
        .get("sample_aspect_ratio")
        .and_then(serde_json::Value::as_str)
        .and_then(|s| s.trim().split_once(':'))
        .and_then(|(n, d)| Some((n.parse::<u32>().ok()?, d.parse::<u32>().ok()?)))
        .filter(|&(n, d)| {
            n > 0 && d > 0 && n <= d.saturating_mul(MOST) && d <= n.saturating_mul(MOST)
        })
        .unwrap_or((1, 1))
}

fn extract_duration(root: &serde_json::Value, stream: &serde_json::Value, fps: f64) -> Option<f64> {
    let parse_pos = |v: Option<&serde_json::Value>| {
        v.and_then(|val| {
            val.as_f64()
                .or_else(|| val.as_str().and_then(|s| s.trim().parse::<f64>().ok()))
        })
        .filter(|d| d.is_finite() && *d > 0.0)
    };
    let stream_dur = parse_pos(stream.get("duration"));
    let nb_frames_dur = stream
        .get("nb_frames")
        .and_then(|v| {
            v.as_u64()
                .or_else(|| v.as_str().and_then(|s| s.trim().parse::<u64>().ok()))
        })
        .filter(|&n| n > 0 && fps > 0.0)
        .map(|n| n as f64 / fps);
    let format_dur = parse_pos(root.get("format").and_then(|f| f.get("duration")));
    stream_dur.or(nb_frames_dur).or(format_dur)
}

fn extract_hdr(stream: &serde_json::Value) -> Option<ColorInfo> {
    let transfer = match stream
        .get("color_transfer")
        .and_then(serde_json::Value::as_str)?
        .trim()
    {
        "smpte2084" => HdrTransfer::Pq,
        "arib-std-b67" => HdrTransfer::Hlg,
        _ => return None,
    };
    let primaries = match stream
        .get("color_primaries")
        .and_then(serde_json::Value::as_str)
        .map(str::trim)
    {
        Some("bt709") => "bt709",
        _ => "bt2020",
    };
    let matrix = match stream
        .get("color_space")
        .and_then(serde_json::Value::as_str)
        .map(str::trim)
    {
        Some("bt709") => "bt709",
        Some("bt2020c") => "bt2020c",
        _ => "bt2020nc",
    };
    Some(ColorInfo {
        transfer,
        primaries,
        matrix,
    })
}

/// The matrix of a film that does not say it, by the size it is stored in. ffmpeg reads every
/// such film as BT.601; players do so only up to the size of a DVD (720 by 576).
fn extract_unsaid_matrix(
    stream: &serde_json::Value,
    (width, height): (u32, u32),
    hdr: bool,
) -> Option<&'static str> {
    let said = stream
        .get("color_space")
        .and_then(serde_json::Value::as_str)
        .is_some_and(|s| !matches!(s.trim(), "" | "unknown" | "unspecified" | "reserved"));
    if said {
        None
    } else if hdr {
        Some("bt2020")
    } else {
        (width >= 1280 || height > 576).then_some("bt709")
    }
}

/// `VP8` and `VP9` keep the see-through parts beside the picture (`alpha_mode` says so), where
/// only the libvpx decoders look; `pix_fmt` does not tell.
fn extract_clear_decoder(stream: &serde_json::Value) -> Option<&'static str> {
    let tags = stream.get("tags")?;
    let clear = ["alpha_mode", "ALPHA_MODE"]
        .iter()
        .any(|key| tags.get(key).and_then(serde_json::Value::as_str) == Some("1"));
    if !clear {
        return None;
    }
    match stream.get("codec_name")?.as_str()? {
        "vp8" => Some("libvpx"),
        "vp9" => Some("libvpx-vp9"),
        _ => None,
    }
}

#[cfg(test)]
pub(crate) fn parse_rate(s: &str) -> Option<f64> {
    parse_rate_fraction(s).map(|(_, _, v)| v)
}

fn parse_rate_fraction(s: &str) -> Option<(u32, u32, f64)> {
    let s = s.trim();
    if let Some((n_str, d_str)) = s.split_once('/') {
        let n: u64 = n_str.trim().parse().ok()?;
        let d: u64 = d_str.trim().parse().ok()?;
        if n == 0 || d == 0 {
            return None;
        }
        let v = n as f64 / d as f64;
        if !(v.is_finite() && v > 0.0 && v < 1000.0) {
            return None;
        }
        let g = gcd_u64(n, d);
        let (rn, rd) = (n / g, d / g);
        if let (Ok(num), Ok(den)) = (u32::try_from(rn), u32::try_from(rd)) {
            return Some((num, den, v));
        }
        let (num, den) = float_to_fraction(v);
        return Some((num, den, v));
    }
    let v: f64 = s.parse().ok()?;
    if !(v.is_finite() && v > 0.0 && v < 1000.0) {
        return None;
    }
    let (num, den) = float_to_fraction(v);
    Some((num, den, v))
}

fn float_to_fraction(fps: f64) -> (u32, u32) {
    if !fps.is_finite() || fps <= 0.0 {
        return (25, 1);
    }
    let den = 1000u64;
    let num = (fps * den as f64).round().max(1.0) as u64;
    let g = gcd_u64(num, den);
    (
        u32::try_from(num / g).unwrap_or(25),
        u32::try_from(den / g).unwrap_or(1),
    )
}

fn gcd_u64(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a.max(1)
}

fn read_pipe<R: Read + Send + 'static>(pipe: Option<R>) -> std::thread::JoinHandle<Vec<u8>> {
    std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(mut r) = pipe {
            let _ = r.read_to_end(&mut buf);
        }
        buf
    })
}

pub(crate) fn run_with_timeout(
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
    crate::local_path::check_file(path)
        .map_err(|why| SourceError::Video(path.to_path_buf(), why))?;
    let mut cmd = crate::live_input::background(&tools.ffprobe);
    cmd.args(crate::local_path::ONLY_FILES).args([
        "-v",
        "error",
        "-select_streams",
        "v:0",
        "-show_entries",
        "stream=codec_name,width,height,sample_aspect_ratio,avg_frame_rate,r_frame_rate,color_transfer,color_primaries,color_space,duration,nb_frames:stream_side_data=rotation:stream_tags=rotate,alpha_mode,ALPHA_MODE:format=duration",
        "-of",
        "json",
    ])
    .arg(crate::local_path::as_argument(path))
    .stdin(Stdio::null());
    let out = run_with_timeout(&mut cmd, timeout, path, &tools.ffprobe)?;
    if !out.status.success() {
        return Err(SourceError::Video(
            path.to_path_buf(),
            crate::local_path::plain_words(&String::from_utf8_lossy(&out.stderr)),
        ));
    }
    let text = String::from_utf8_lossy(&out.stdout);
    VideoInfo::parse_probe(&text).map_err(|e| SourceError::Video(path.to_path_buf(), e))
}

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
                "video::probe::timeout_tests::run_with_timeout_kills_hung_process",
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

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod pixel_shape_tests {
    use super::*;

    fn film(size: (u32, u32), shape: &str, turned: i32) -> VideoInfo {
        let json = format!(
            r#"{{"streams":[{{"width":{},"height":{},"sample_aspect_ratio":"{shape}",
            "avg_frame_rate":"25/1","side_data_list":[{{"rotation":{turned}}}]}}]}}"#,
            size.0, size.1
        );
        VideoInfo::parse_probe(&json).unwrap()
    }

    #[test]
    fn a_widescreen_dvd_is_sixteen_by_nine() {
        let dvd = film((720, 576), "64:45", 0);
        assert_eq!(dvd.pixel_shape, (64, 45));
        assert_eq!(dvd.decoded_size(), (1024, 576));
        // Pixels taller than they are wide make it taller, not narrower.
        assert_eq!(film((720, 480), "8:9", 0).decoded_size(), (720, 540));
        // Turned on its side, its pixels are turned too.
        assert_eq!(film((720, 576), "64:45", 90).decoded_size(), (576, 1024));
        // 1440 by 1080 of HDV is full HD, and larger than that is still held to the limit.
        assert_eq!(film((1440, 1080), "4:3", 0).decoded_size(), (1920, 1080));
        assert_eq!(film((2880, 2160), "4:3", 0).decoded_size(), (1920, 1080));
    }

    #[test]
    fn an_unknown_pixel_shape_is_square() {
        for shape in ["1:1", "0:1", "1:0", "N/A", "", "64", "9:1", "-4:3", "a:b"] {
            let info = film((720, 576), shape, 0);
            assert_eq!(info.pixel_shape, (1, 1), "{shape:?}");
            assert_eq!(info.decoded_size(), (720, 576), "{shape:?}");
        }
        let unsaid = r#"{"streams":[{"width":640,"height":360,"avg_frame_rate":"25/1"}]}"#;
        assert_eq!(VideoInfo::parse_probe(unsaid).unwrap().pixel_shape, (1, 1));
    }
}
