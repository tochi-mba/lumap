//! Shared types, traits, ffmpeg argument builders, and pure parsers for live screen and
//! window capture.
//!
//! Window titles exist only in [`WindowEntry::title`] for the interactive picker UI and are
//! redacted from `Debug` output, never logged, never stored in errors, and never persisted.

use crate::{Frame, SourceError};
use std::fmt;
use std::sync::Arc;

/// Error when bundled `ffmpeg` lacks `gfxcapture` (older than `FFmpeg` 8.1).
pub const ERR_NO_GFXCAPTURE: &str = "Showing a screen needs the ffmpeg that comes with lumap.";
/// Error when PowerShell cannot be started or is blocked by policy.
pub const ERR_POWERSHELL_BLOCKED: &str = "Windows does not let lumap list the windows here.";
/// Message shown on macOS and Linux where screen capture is planned.
pub const ERR_ONLY_ON_WINDOWS: &str = "Only on Windows for now.";
/// Error when a window handle's owning process changed before opening.
pub const ERR_PID_MISMATCH: &str = "That window closed and another took its place.";
/// Refusal when trying to capture the editor's own display on Windows older than 2004 (19041).
pub const ERR_WIN10_2004: &str =
    "Showing the display lumap is on needs Windows 10 (2004) or newer.";
/// Reason a projector's display is greyed out in the picker.
pub const ERR_PROJECTOR_DISPLAY: &str = "lumap's own picture is here.";
/// Reason a display capture ended when a projector window moved onto that display.
pub const ERR_PROJECTOR_MOVED: &str = "Ended because a projector window moved onto this display.";
/// Hint when a non-minimised window stays solid black for 10 seconds.
pub const HINT_PROTECTED_BLACK: &str = "Black? This film does not allow being shown this way.";
/// Hint when the target application is elevated (administrator).
pub const HINT_ADMIN_WINDOW: &str = "Run as administrator: lumap cannot move its window.";
/// Hint when a captured window appears covered or occluded.
pub const HINT_COVERED: &str = "Covered: a browser may stand still.";
/// Note when capturing the display the editor window sits on (`WDA_EXCLUDEFROMCAPTURE`).
pub const HINT_EDITOR_EXCLUDED: &str =
    "lumap's window is left out of this picture, and of screenshots, while it is shown.";
/// Note when picking a minimised window that has no size yet.
pub const HINT_MINIMISED_NO_SIZE: &str =
    "This window is minimised, so it has no size yet. Open it again to pick it.";
/// Note shown once in the picker explaining menus vs whole displays.
pub const HINT_MENUS_NOTE: &str =
    "Menus that drop out of a window are not in its picture. A whole display has them.";

/// Minimum Windows 10 build (2004) that supports `WDA_EXCLUDEFROMCAPTURE` without a black box.
pub const MIN_EXCLUDE_BUILD: u32 = 19041;

/// Which OS window or monitor a live screen capture targets.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ScreenTarget {
    /// One application window by HWND, verified against its owning process id.
    Window {
        /// Native window handle (`HWND` as integer).
        hwnd: u64,
        /// Owning process id at the time of selection.
        pid: u32,
    },
    /// One whole display by `HMONITOR` and device identity (e.g. `\\.\DISPLAY1`).
    Display {
        /// Native monitor handle (`HMONITOR` as integer).
        hmonitor: u64,
        /// OS display device name, used to recognise a returning display.
        id: String,
    },
}

impl ScreenTarget {
    /// Stable display device identity if this targets a whole display.
    #[must_use]
    pub fn display_id(&self) -> Option<&str> {
        match self {
            Self::Display { id, .. } => Some(id),
            Self::Window { .. } => None,
        }
    }

    /// Native window handle if this targets a single window.
    #[must_use]
    pub const fn hwnd(&self) -> Option<u64> {
        match self {
            Self::Window { hwnd, .. } => Some(*hwnd),
            Self::Display { .. } => None,
        }
    }
}

/// Desktop bounding rectangle in physical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ScreenRect {
    /// Left coordinate in virtual desktop pixels.
    pub x: i32,
    /// Top coordinate in virtual desktop pixels.
    pub y: i32,
    /// Width in physical pixels.
    pub width: u32,
    /// Height in physical pixels.
    pub height: u32,
}

/// A window reported by the OS window lister.
#[derive(Clone, PartialEq, Eq)]
pub struct WindowEntry {
    /// Native window handle (`HWND`).
    pub hwnd: u64,
    /// Owning process id.
    pub pid: u32,
    /// Plain executable file name (e.g. `"vlc.exe"`), never a folder path.
    pub app: String,
    /// Live window title kept in memory for the picker only; redacted in `Debug`.
    pub title: String,
    /// True when the window is currently minimised (`IsIconic`).
    pub minimised: bool,
    /// True when DWM reports the window cloaked (`DWMWA_CLOAKED`).
    pub cloaked: bool,
    /// Window rectangle in physical desktop pixels.
    pub rect: ScreenRect,
    /// OS display device name holding most of the window (e.g. `\\.\DISPLAY1`).
    pub display: String,
    /// True when the owning process runs elevated (administrator).
    pub admin: bool,
}

impl fmt::Debug for WindowEntry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WindowEntry")
            .field("hwnd", &self.hwnd)
            .field("pid", &self.pid)
            .field("app", &self.app)
            .field("title", &"[redacted]")
            .field("minimised", &self.minimised)
            .field("cloaked", &self.cloaked)
            .field("rect", &self.rect)
            .field("display", &self.display)
            .field("admin", &self.admin)
            .finish()
    }
}

/// A physical or virtual display reported by the OS monitor lister.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisplayEntry {
    /// Native monitor handle (`HMONITOR`).
    pub hmonitor: u64,
    /// OS display device name (e.g. `\\.\DISPLAY1`).
    pub id: String,
    /// Plain-English label (`"Display 1 (1920x1080)"`).
    pub label: String,
    /// Display bounds in physical desktop pixels.
    pub rect: ScreenRect,
    /// True for the primary Windows monitor.
    pub primary: bool,
}

/// Snapshot of currently available windows and displays.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ScreenCatalog {
    /// Non-lumap top-level windows.
    pub windows: Vec<WindowEntry>,
    /// Connected displays.
    pub displays: Vec<DisplayEntry>,
    /// Error message when listing failed (e.g. PowerShell blocked).
    pub error: Option<String>,
    /// Reported OS build number (used for Windows 10 2004 / `19041` `WDA_EXCLUDEFROMCAPTURE` check).
    pub windows_build: Option<u32>,
}

impl ScreenCatalog {
    /// True when `WDA_EXCLUDEFROMCAPTURE` works without rendering a black box.
    #[must_use]
    pub fn exclude_from_capture_supported(&self) -> bool {
        self.windows_build.is_none_or(|b| b >= MIN_EXCLUDE_BUILD)
    }

    /// Finds a window entry by `hwnd`.
    #[must_use]
    pub fn window(&self, hwnd: u64) -> Option<&WindowEntry> {
        self.windows.iter().find(|w| w.hwnd == hwnd)
    }

    /// Finds a display entry by `hmonitor` or `id`.
    #[must_use]
    pub fn display_for(&self, hmonitor: u64, id: &str) -> Option<&DisplayEntry> {
        self.displays
            .iter()
            .find(|d| d.hmonitor == hmonitor || (!id.is_empty() && d.id == id))
    }
}

/// Parameters for opening a live screen or preview capture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaptureRequest {
    /// Window or display target.
    pub target: ScreenTarget,
    /// Desired capture width in pixels (`resize_mode=scale_aspect`).
    pub width: u32,
    /// Desired capture height in pixels (`resize_mode=scale_aspect`).
    pub height: u32,
    /// Maximum frames per second (`max_framerate`).
    pub fps: u32,
    /// Include the mouse pointer (`capture_cursor`).
    pub cursor: bool,
}

/// Plain-English live state of a `SourceKind::Screen` source.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ScreenStatus {
    /// Loaded from a show file or undone; waiting for the person to press **Show it**.
    #[default]
    Waiting,
    /// Capture requested and starting in the background.
    Starting,
    /// Actively delivering fresh frames.
    Showing,
    /// Open and running, with an unchanged picture.
    Still,
    /// Target window is minimised (last frame kept; **Open it again** offered).
    Minimised,
    /// Target window closed or display disconnected (fades to black; **Choose again** offered).
    Closed,
    /// Target window appears covered or occluded.
    Covered,
    /// Running on macOS/Linux where screen capture is planned.
    OnlyOnWindows,
    /// Unrecognised `shows` field or missing target (**Choose again**).
    ChooseAgain,
}

impl ScreenStatus {
    /// Short human status word shown in the content panel.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Waiting => "Waiting",
            Self::Starting => "Starting",
            Self::Showing => "On the wall",
            Self::Still => "Standing still",
            Self::Minimised => "Minimised",
            Self::Closed => "Closed",
            Self::Covered => "Covered",
            Self::OnlyOnWindows => "Only on Windows",
            Self::ChooseAgain => "Choose again",
        }
    }
}

/// Snapshot of runtime telemetry for one screen source id.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[allow(clippy::struct_excessive_bools)]
pub struct ScreenRuntimeInfo {
    /// Current state word.
    pub status: ScreenStatus,
    /// Currently attached OS target, if any.
    pub target: Option<ScreenTarget>,
    /// Current capture pixel dimensions, once known.
    pub size: Option<(u32, u32)>,
    /// Active target frame rate (30 normal, 15 in Eco).
    pub fps: u32,
    /// OS display device name the target currently sits on.
    pub display: Option<String>,
    /// True when the captured program runs elevated (cannot be moved by lumap).
    pub admin: bool,
    /// True after 10 seconds of solid black while not minimised.
    pub black_hint: bool,
    /// Plain-English error message if capture failed or refused.
    pub error: Option<String>,
    /// True if capture ended because a projector window moved onto the captured display.
    pub moved_off_display: bool,
    /// True while capturing the display the editor window sits on (`WDA_EXCLUDEFROMCAPTURE`).
    pub editor_display_excluded: bool,
}

/// A running screen capture stream. Cloned `Arc` handles share one capture; dropping the last
/// handle stops the capture process.
pub trait ScreenStream: Send + Sync {
    /// Newest decoded frame, or `None` before the first picture arrives. Never a queue.
    fn latest(&self) -> Option<Arc<Frame>>;
    /// Number of frames delivered so far.
    fn frames_seen(&self) -> u64;
    /// Actual output frame dimensions `(width, height)`.
    fn size(&self) -> (u32, u32);
    /// Error message once the capture ended or failed.
    fn error(&self) -> Option<String>;
    /// Ends the capture immediately and records `why`.
    fn stop(&self, why: &str);
}

/// Platform screen-capture backend (Windows `gfxcapture` + PowerShell lister, or fake for tests).
pub trait ScreenBackend: Send + Sync {
    /// Unique isolation scope for stream sharing (`0` for native OS, unique per fake).
    fn scope(&self) -> u64 {
        0
    }
    /// True on platforms that support live screen capture (Windows).
    fn supported(&self) -> bool;
    /// Tells the lister whether a picker is open or a screen capture is active.
    fn set_listing_active(&self, _active: bool) {}
    /// Current snapshot of windows and displays.
    fn catalog(&self) -> ScreenCatalog;
    /// Checks once (off the frame loop) whether ffmpeg supports `gfxcapture`.
    fn check_capture_support(&self) -> Result<(), String> {
        Ok(())
    }
    /// Starts a live `ScreenStream` for `req`.
    fn open(&self, req: &CaptureRequest) -> Result<Arc<dyn ScreenStream>, SourceError>;
    /// Captures a single thumbnail frame for the picker (up to 2/s while in view).
    fn thumbnail(&self, req: &CaptureRequest) -> Result<Option<Arc<Frame>>, String> {
        let stream = self.open(req).map_err(|e| e.to_string())?;
        Ok(stream.latest())
    }
    /// Asks the OS to restore and focus a minimised window.
    fn restore_window(&self, _hwnd: u64) -> Result<(), String> {
        Ok(())
    }
}

/// Strips folder paths from a program name so only the plain file name remains.
#[must_use]
pub fn sanitize_app_name(raw: &str) -> String {
    raw.trim()
        .rsplit(['/', '\\'])
        .find(|part| !part.is_empty())
        .unwrap_or("")
        .to_string()
}

/// Clamps capture dimension to at least 2 and even alignment for hardware/video filters.
#[must_use]
pub const fn clamp_even(px: u32) -> u32 {
    let px = if px < 2 { 2 } else { px };
    px - (px % 2)
}

/// Builds the ffmpeg `gfxcapture` filtergraph string for `req`.
#[must_use]
pub fn gfxcapture_filter(req: &CaptureRequest) -> String {
    let target = match &req.target {
        ScreenTarget::Window { hwnd, .. } => format!("hwnd={hwnd}"),
        ScreenTarget::Display { hmonitor, .. } => format!("hmonitor={hmonitor}"),
    };
    let cursor = i32::from(req.cursor);
    let fps = req.fps.max(1);
    let w = clamp_even(req.width);
    let h = clamp_even(req.height);
    format!(
        "gfxcapture={target}:max_framerate={fps}:capture_cursor={cursor}:display_border=false:\
         width={w}:height={h}:resize_mode=scale_aspect,hwdownload,format=bgra,format=rgba"
    )
}

/// Builds the full ffmpeg CLI argument list for live screen capture to raw RGBA on stdout.
#[must_use]
pub fn gfxcapture_args(req: &CaptureRequest) -> Vec<String> {
    vec![
        "-hide_banner".into(),
        "-nostdin".into(),
        "-nostats".into(),
        "-loglevel".into(),
        "info".into(),
        "-f".into(),
        "lavfi".into(),
        "-i".into(),
        gfxcapture_filter(req),
        "-an".into(),
        "-sn".into(),
        "-fps_mode".into(),
        "passthrough".into(),
        "-pix_fmt".into(),
        "rgba".into(),
        "-f".into(),
        "rawvideo".into(),
        "-".into(),
    ]
}

/// True when `ffmpeg -hide_banner -filters` output includes the `gfxcapture` video source.
#[must_use]
pub fn filters_have_gfxcapture(stdout: &str) -> bool {
    stdout
        .lines()
        .any(|line| line.split_whitespace().any(|tok| tok == "gfxcapture"))
}

/// Parses one JSON line emitted by the Windows PowerShell window/display helper.
///
/// Window titles stay in memory on [`WindowEntry::title`] and are never echoed into errors.
pub fn parse_catalog_json(line: &str) -> Result<ScreenCatalog, String> {
    let v: serde_json::Value =
        serde_json::from_str(line.trim()).map_err(|_| "invalid window list JSON".to_string())?;
    let windows_build = v
        .get("build")
        .and_then(serde_json::Value::as_u64)
        .map(|b| b as u32);
    let mut displays = Vec::new();
    if let Some(arr) = v.get("displays").and_then(serde_json::Value::as_array) {
        for (idx, item) in arr.iter().enumerate() {
            if let Some(d) = parse_display_value(item, idx) {
                displays.push(d);
            }
        }
    }
    let mut windows = Vec::new();
    if let Some(arr) = v.get("windows").and_then(serde_json::Value::as_array) {
        for item in arr {
            if let Some(w) = parse_window_value(item) {
                windows.push(w);
            }
        }
    }
    Ok(ScreenCatalog {
        windows,
        displays,
        error: None,
        windows_build,
    })
}

fn parse_rect_value(v: &serde_json::Value) -> ScreenRect {
    ScreenRect {
        x: v.get("x").and_then(serde_json::Value::as_i64).unwrap_or(0) as i32,
        y: v.get("y").and_then(serde_json::Value::as_i64).unwrap_or(0) as i32,
        width: v
            .get("w")
            .or_else(|| v.get("width"))
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(0) as u32,
        height: v
            .get("h")
            .or_else(|| v.get("height"))
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(0) as u32,
    }
}

fn parse_display_value(v: &serde_json::Value, idx: usize) -> Option<DisplayEntry> {
    let hmonitor = v.get("hmonitor")?.as_u64()?;
    let id = v
        .get("id")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    let rect = parse_rect_value(v);
    let primary = v
        .get("primary")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false);
    let short_num = id
        .strip_prefix(r"\\.\DISPLAY")
        .or_else(|| id.strip_prefix(r"\.\DISPLAY"))
        .filter(|s| !s.is_empty());
    let name = match short_num {
        Some(n) => format!("Display {n}"),
        None if !id.is_empty() => id.clone(),
        None => format!("Display {}", idx + 1),
    };
    let label = if rect.width > 0 && rect.height > 0 {
        format!("{name} ({}x{})", rect.width, rect.height)
    } else {
        name
    };
    Some(DisplayEntry {
        hmonitor,
        id,
        label,
        rect,
        primary,
    })
}

fn parse_window_value(v: &serde_json::Value) -> Option<WindowEntry> {
    let hwnd = v.get("hwnd")?.as_u64()?;
    let pid = v.get("pid").and_then(serde_json::Value::as_u64)? as u32;
    let raw_app = v
        .get("app")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("");
    let app = sanitize_app_name(raw_app);
    let title = v
        .get("title")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    if title.is_empty() {
        return None;
    }
    let minimised = v
        .get("minimised")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false);
    let cloaked = v
        .get("cloaked")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false);
    let admin = v
        .get("admin")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false);
    let display = v
        .get("display")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    let rect = parse_rect_value(v);
    Some(WindowEntry {
        hwnd,
        pid,
        app,
        title,
        minimised,
        cloaked,
        rect,
        display,
        admin,
    })
}

/// Fast 4x4 grid check for whether `frame` is solid black (all sampled RGB channels `<= 4`).
#[must_use]
pub fn is_all_black(frame: &Frame) -> bool {
    let (w, h) = (i64::from(frame.width), i64::from(frame.height));
    if w <= 0 || h <= 0 || !frame.is_consistent() {
        return true;
    }
    for j in 0..4i64 {
        for i in 0..4i64 {
            let x = (2 * i + 1) * w / 8;
            let y = (2 * j + 1) * h / 8;
            let p = frame.pixel(x, y);
            if p[0] > 4 || p[1] > 4 || p[2] > 4 {
                return false;
            }
        }
    }
    true
}

/// Scales `frame` toward opaque black by `progress` in `[0.0, 1.0]` (`1.0` = solid black).
#[must_use]
pub fn fade_to_black(frame: &Frame, progress: f32) -> Frame {
    let keep = (1.0 - progress.clamp(0.0, 1.0)).clamp(0.0, 1.0);
    if keep <= 0.001 {
        return Frame::solid(frame.width, frame.height, [0, 0, 0, 255]);
    }
    let mut rgba = frame.rgba.clone();
    for px in rgba.chunks_exact_mut(4) {
        px[0] = (f32::from(px[0]) * keep).round() as u8;
        px[1] = (f32::from(px[1]) * keep).round() as u8;
        px[2] = (f32::from(px[2]) * keep).round() as u8;
        px[3] = 255;
    }
    Frame {
        width: frame.width,
        height: frame.height,
        rgba,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn gfxcapture_args_match_window_and_display_options() {
        let win_req = CaptureRequest {
            target: ScreenTarget::Window { hwnd: 42, pid: 100 },
            width: 1281,
            height: 721,
            fps: 30,
            cursor: true,
        };
        let win_args = gfxcapture_args(&win_req);
        let filter = &win_args[win_args.iter().position(|a| a == "-i").unwrap() + 1];
        assert!(filter.contains("gfxcapture=hwnd=42"), "{filter}");
        assert!(filter.contains("max_framerate=30"), "{filter}");
        assert!(filter.contains("capture_cursor=1"), "{filter}");
        assert!(filter.contains("display_border=false"), "{filter}");
        assert!(filter.contains("width=1280:height=720"), "{filter}");
        assert!(filter.contains("resize_mode=scale_aspect"), "{filter}");
        assert!(
            filter.contains("hwdownload,format=bgra,format=rgba"),
            "{filter}"
        );
        assert!(win_args.ends_with(&[
            "-pix_fmt".into(),
            "rgba".into(),
            "-f".into(),
            "rawvideo".into(),
            "-".into()
        ]));

        let disp_req = CaptureRequest {
            target: ScreenTarget::Display {
                hmonitor: 77,
                id: r"\\.\DISPLAY2".into(),
            },
            width: 1920,
            height: 1080,
            fps: 15,
            cursor: false,
        };
        let disp_filter = gfxcapture_filter(&disp_req);
        assert!(disp_filter.contains("gfxcapture=hmonitor=77"));
        assert!(disp_filter.contains("max_framerate=15"));
        assert!(disp_filter.contains("capture_cursor=0"));
    }

    #[test]
    fn filters_check_and_catalog_parser_redact_titles_and_strip_paths() {
        assert!(filters_have_gfxcapture(
            " ... gfxcapture        V->V       Capture\n"
        ));
        assert!(!filters_have_gfxcapture(
            " ... ddagrab           V->V       Capture\n"
        ));

        let json = r#"{"build":22631,"displays":[{"hmonitor":1,"id":"\\\\.\\DISPLAY1","x":0,"y":0,"w":1920,"h":1080,"primary":true}],"windows":[{"hwnd":99,"pid":55,"app":"C:\\Program Files\\VideoLAN\\VLC\\vlc.exe","title":"Secret Personal Document","minimised":false,"cloaked":false,"admin":true,"x":10,"y":20,"w":1000,"h":600,"display":"\\\\.\\DISPLAY1"}]}"#;
        let cat = parse_catalog_json(json).unwrap();
        assert_eq!(cat.displays.len(), 1);
        assert_eq!(cat.displays[0].label, "Display 1 (1920x1080)");
        assert_eq!(cat.windows.len(), 1);
        assert_eq!(cat.windows[0].app, "vlc.exe");
        assert_eq!(cat.windows[0].title, "Secret Personal Document");
        assert!(cat.windows[0].admin);
        let dbg = format!("{:?}", cat.windows[0]);
        assert!(!dbg.contains("Secret Personal Document"));
        assert!(dbg.contains("[redacted]"));
    }
}
