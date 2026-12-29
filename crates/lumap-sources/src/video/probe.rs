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

static TONEMAP_CACHE: Answers = OnceLock::new();
static VPX_CACHE: Answers = OnceLock::new();
/// What each `ffmpeg` answered to one question about what it can do.
type Answers = OnceLock<Mutex<HashMap<PathBuf, bool>>>;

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
        self.can(&TONEMAP_CACHE, "-filters", filters_include_tonemap)
    }

    /// True when this `ffmpeg` build has the libvpx decoders, which read the transparency of a
    /// VP8 or VP9 film (its own decoders for them drop it). Cached per `ffmpeg` path.
    pub fn supports_clear_vpx(&self) -> bool {
        self.can(&VPX_CACHE, "-decoders", decoders_include_vpx)
    }

    /// Asks this `ffmpeg` for the list `list` and whether what is wanted is `in_list`, once.
    fn can(&self, answers: &'static Answers, list: &str, in_list: fn(&str) -> bool) -> bool {
        let cache = answers.get_or_init(|| Mutex::new(HashMap::new()));
        if let Ok(guard) = cache.lock() {
            if let Some(&supported) = guard.get(&self.ffmpeg) {
                return supported;
            }
        }
        let mut cmd = crate::live_input::background(&self.ffmpeg);
        cmd.args(["-hide_banner", list]).stdin(Stdio::null());
        let supported = run_with_timeout(&mut cmd, PROBE_TIMEOUT, Path::new(""), &self.ffmpeg)
            .is_ok_and(|out| {
                out.status.success() && in_list(&String::from_utf8_lossy(&out.stdout))
            });
        if let Ok(mut guard) = cache.lock() {
            guard.insert(self.ffmpeg.clone(), supported);
        }
        supported
    }
}

/// True when a `-decoders` list has both libvpx decoders.
pub(crate) fn decoders_include_vpx(decoder_list: &str) -> bool {
    let has = |name: &str| {
        decoder_list
            .lines()
            .any(|line| line.split_whitespace().nth(1) == Some(name))
    };
    has("libvpx") && has("libvpx-vp9")
}

pub(crate) fn filters_include_tonemap(filter_list: &str) -> bool {
    let mut has_zscale = false;
    let mut has_tonemap = false;
    for line in filter_list.lines() {
        let mut cols = line.split_whitespace();
        let _flags = cols.next();
        match cols.next() {
            Some("zscale") => has_zscale = true,
            Some("tonemap") => has_tonemap = true,
            _ => {}
        }
        if has_zscale && has_tonemap {
            return true;
        }
    }
    false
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

/// A film with transparency kept in a second, hidden picture that ffmpeg's own decoder drops.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClearVpx {
    /// VP8 in a `WebM`.
    Vp8,
    /// VP9 in a `WebM`.
    Vp9,
}

impl ClearVpx {
    /// The `ffmpeg` decoder that reads the transparency too.
    #[must_use]
    pub fn decoder(self) -> &'static str {
        match self {
            Self::Vp8 => "libvpx",
            Self::Vp9 => "libvpx-vp9",
        }
    }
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
    /// True for a high-definition film that does not say which colour matrix it uses: it is
    /// read as BT.709, as players do, where ffmpeg by itself takes BT.601.
    pub untagged_hd: bool,
    /// Set for a VP8 or VP9 film with transparency.
    pub clear_vpx: Option<ClearVpx>,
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
            untagged_hd: false,
            clear_vpx: None,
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
            untagged_hd: false,
            clear_vpx: None,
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
            untagged_hd: is_untagged_hd(stream, raw_w, raw_h),
            clear_vpx: extract_clear_vpx(stream),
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

/// True when a film of `w` by `h` pixels as coded names no colour matrix and is of a size only
/// high definition has: 720 lines or more, or as wide as those are (a cinema-shaped film is
/// 1280 by 536). One with the primaries of BT.2020 is not taken for BT.709.
fn is_untagged_hd(stream: &serde_json::Value, w: u32, h: u32) -> bool {
    let said = |key: &str| {
        stream
            .get(key)
            .and_then(serde_json::Value::as_str)
            .map(str::trim)
            .filter(|v| !matches!(*v, "" | "unknown" | "unspecified" | "reserved"))
    };
    said("color_space").is_none()
        && said("color_primaries") != Some("bt2020")
        && (h >= 720 || w >= 1280)
}

/// The kind of see-through `WebM` film a stream is: its `alpha_mode` tag says 1.
fn extract_clear_vpx(stream: &serde_json::Value) -> Option<ClearVpx> {
    let tags = stream.get("tags")?.as_object()?;
    let clear = tags.iter().any(|(key, value)| {
        key.eq_ignore_ascii_case("alpha_mode") && value.as_str().map(str::trim) == Some("1")
    });
    if !clear {
        return None;
    }
    match stream.get("codec_name")?.as_str()? {
        "vp8" => Some(ClearVpx::Vp8),
        "vp9" => Some(ClearVpx::Vp9),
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
        "stream=codec_name,width,height,sample_aspect_ratio,avg_frame_rate,r_frame_rate,color_transfer,color_primaries,color_space,duration,nb_frames:stream_side_data=rotation:stream_tags=rotate,alpha_mode:format=duration",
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

/// Parses `ffprobe -of json` output gathered once across all streams into a
/// [`super::drop_check::DropProbe`].
#[must_use]
pub fn parse_drop_probe_json(json: &str) -> super::drop_check::DropProbe {
    let unreadable = |codec: Option<String>, has_audio: bool| super::drop_check::DropProbe {
        width: 0,
        height: 0,
        has_audio,
        video_codec: codec,
        decoder_supported: false,
        duration_secs: None,
    };
    let Ok(root) = serde_json::from_str::<serde_json::Value>(json) else {
        return unreadable(None, false);
    };
    let Some(streams) = root.get("streams").and_then(serde_json::Value::as_array) else {
        return unreadable(None, false);
    };
    let has_audio = streams
        .iter()
        .any(|s| s.get("codec_type").and_then(serde_json::Value::as_str) == Some("audio"));
    let Some(video) = streams
        .iter()
        .find(|s| s.get("codec_type").and_then(serde_json::Value::as_str) == Some("video"))
    else {
        return unreadable(None, has_audio);
    };
    let video_codec = video
        .get("codec_name")
        .and_then(serde_json::Value::as_str)
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let raw_w = video
        .get("width")
        .and_then(serde_json::Value::as_u64)
        .and_then(|v| u32::try_from(v).ok())
        .unwrap_or(0);
    let raw_h = video
        .get("height")
        .and_then(serde_json::Value::as_u64)
        .and_then(|v| u32::try_from(v).ok())
        .unwrap_or(0);
    let rotation = extract_rotation(video);
    let (width, height) = if rotation == 90 || rotation == 270 {
        (raw_h, raw_w)
    } else {
        (raw_w, raw_h)
    };
    let fps = video
        .get("avg_frame_rate")
        .and_then(serde_json::Value::as_str)
        .and_then(parse_rate_fraction)
        .or_else(|| {
            video
                .get("r_frame_rate")
                .and_then(serde_json::Value::as_str)
                .and_then(parse_rate_fraction)
        })
        .map_or(0.0, |(_, _, v)| v);
    let duration_secs = extract_duration(&root, video, fps);
    let codec_ok = video_codec.as_deref().is_some_and(|c| {
        !matches!(
            c.to_ascii_lowercase().as_str(),
            "" | "unknown" | "none" | "bin_data"
        )
    });
    let decoder_supported = width > 0 && height > 0 && codec_ok;
    super::drop_check::DropProbe {
        width,
        height,
        has_audio,
        video_codec,
        decoder_supported,
        duration_secs,
    }
}

/// Probes a dropped film once across audio and video streams with [`PROBE_TIMEOUT`].
/// Returns `None` only when `ffprobe` itself cannot be run (not installed); returns a
/// [`super::drop_check::DropProbe`] marked unreadable when `ffprobe` rejects the file.
#[must_use]
pub fn probe_drop(tools: &Tools, path: &Path) -> Option<super::drop_check::DropProbe> {
    probe_drop_with_timeout(tools, path, PROBE_TIMEOUT)
}

/// Probes a dropped film once across audio and video streams with an explicit timeout.
#[must_use]
pub fn probe_drop_with_timeout(
    tools: &Tools,
    path: &Path,
    timeout: std::time::Duration,
) -> Option<super::drop_check::DropProbe> {
    if crate::local_path::check_file(path).is_err() {
        return Some(super::drop_check::DropProbe {
            width: 0,
            height: 0,
            has_audio: false,
            video_codec: None,
            decoder_supported: false,
            duration_secs: None,
        });
    }
    let mut cmd = crate::live_input::background(&tools.ffprobe);
    cmd.args(crate::local_path::ONLY_FILES)
        .args([
            "-v",
            "error",
            "-show_entries",
            "stream=codec_type,codec_name,width,height,avg_frame_rate,r_frame_rate,duration,nb_frames:stream_side_data=rotation:stream_tags=rotate:format=duration",
            "-of",
            "json",
        ])
        .arg(crate::local_path::as_argument(path))
        .stdin(Stdio::null());
    let Ok(out) = run_with_timeout(&mut cmd, timeout, path, &tools.ffprobe) else {
        return None;
    };
    if !out.status.success() {
        return Some(super::drop_check::DropProbe {
            width: 0,
            height: 0,
            has_audio: false,
            video_codec: None,
            decoder_supported: false,
            duration_secs: None,
        });
    }
    let text = String::from_utf8_lossy(&out.stdout);
    Some(parse_drop_probe_json(&text))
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

    #[test]
    fn parse_drop_probe_detects_audio_4k_rotation_and_unreadable_codecs() {
        use super::super::drop_check::{
            evaluate_drop, DropLoss, DropVerdict, AUDIO_DROPPED_LINE, DOWNSCALED_1080P_LINE,
            UNSUPPORTED_CODEC_LINE,
        };
        let audio_json = r#"{"streams":[
            {"codec_type":"video","codec_name":"h264","width":1920,"height":1080,"avg_frame_rate":"30/1","duration":"12.5"},
            {"codec_type":"audio","codec_name":"aac"}
        ]}"#;
        let audio = parse_drop_probe_json(audio_json);
        assert!(audio.has_audio);
        assert!(!audio.is_downscaled());
        assert!(!audio.is_unreadable());
        let v_audio = evaluate_drop(Path::new("band.mp4"), &audio);
        assert_eq!(v_audio.warning_line(), Some(AUDIO_DROPPED_LINE));

        let four_k_json = r#"{"streams":[
            {"codec_type":"video","codec_name":"hevc","width":2160,"height":3840,"avg_frame_rate":"24/1","side_data_list":[{"rotation":90}]}
        ],"format":{"duration":"40.0"}}"#;
        let four_k = parse_drop_probe_json(four_k_json);
        assert_eq!((four_k.width, four_k.height), (3840, 2160));
        assert!(four_k.is_downscaled());
        let v_4k = evaluate_drop(Path::new("city4k.mp4"), &four_k);
        assert_eq!(v_4k.warning_line(), Some(DOWNSCALED_1080P_LINE));

        let bad_json = r#"{"streams":[
            {"codec_type":"video","codec_name":"unknown","width":0,"height":0}
        ]}"#;
        let bad = parse_drop_probe_json(bad_json);
        assert!(bad.is_unreadable());
        let v_bad = evaluate_drop(Path::new("broken.mkv"), &bad);
        assert!(v_bad.blocks_wall());
        assert_eq!(v_bad.warning_line(), Some(UNSUPPORTED_CODEC_LINE));
        assert!(v_bad.has_loss(DropLoss::UnsupportedCodec));

        let broken = parse_drop_probe_json("not json");
        assert!(matches!(
            evaluate_drop(Path::new("corrupt.mp4"), &broken),
            DropVerdict::Blocked { .. }
        ));
    }
}
