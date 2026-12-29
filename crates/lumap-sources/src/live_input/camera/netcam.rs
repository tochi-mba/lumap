//! Universal network camera backend: RTSP (via bundled `ffmpeg`), pure-Rust HTTP MJPEG
//! (`multipart/x-mixed-replace`), pure-Rust HTTP JPEG snapshot polling, and bodycam CGI wakeups.
//!
//! Passwords are NEVER written to `.lumap.toml`, stream keys, logs, or errors. Callers store
//! this session's passwords in [`set_stream_credentials`], one this computer remembers is in its
//! own password store (`remembered.rs`), and every user-facing string runs through
//! [`redact_url`] / secret scrubbing. Unlike [`super::actioncam::ActionCamBackend`], dropping
//! watchers cleanly closes the capture so [`super::Reopener`] can reconnect on Wi-Fi blinks.

#[path = "netcam_creds.rs"]
mod creds;
pub(in crate::live_input::camera) use creds::encode_userinfo;
#[path = "netcam_ffmpeg.rs"]
mod ffmpeg_transport;
#[path = "netcam_http_proxy.rs"]
mod http_proxy;
#[path = "netcam_http.rs"]
mod http_transport;
#[path = "netcam_https_proxy.rs"]
mod https_proxy;
#[path = "netcam_kinds.rs"]
mod kinds;

use super::actioncam::{ActionCamBackend, ACTIONCAM_DEFAULT_HOST, ACTIONCAM_RTSP_PORT};
use super::netcam_wakeup::{
    extract_url_host, maybe_wakeup, parse_camera_url, parse_http_url, read_http_body, split_url,
    HttpResponseHead, ParsedHttpUrl, DEFAULT_WAKEUP_TIMEOUT,
};
use super::reap::Ending;
use super::remembered::Login;
use super::{camera_error, lock, CameraBackend, CameraInfo, CameraStream, CaptureSettings, Slot};
use crate::video::Tools;
use crate::{Frame, SourceError};
use lumap_core::project::{strip_url_credentials, WifiCamProtocol};
use std::collections::HashMap;
use std::net::{Ipv4Addr, Shutdown, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex, OnceLock, Weak};
use std::time::{Duration, Instant};

pub use creds::{
    clear_stream_credentials, get_stream_credentials, redact_url, set_stream_credentials,
    CameraCredentials,
};
use creds::{
    extract_inline_credentials, inject_url_credentials, resolve_credentials, scrub_secrets,
};
pub use ffmpeg_transport::build_ffmpeg_args;
use ffmpeg_transport::{should_retry_rtsp_udp, start_ffmpeg_process};
use http_transport::{
    decode_jpeg_to_frame, is_jpeg_content_type, is_mjpeg_content_type, is_playlist_content_type,
    open_http_socket, run_mjpeg_loop, run_snapshot_loop,
};

use kinds::{is_rtsp, names_a_playlist, should_adopt_discovered_rtsp, NOT_RTSP_MSG, PLAYLIST_MSG};

/// Clear authentication error shown when HTTP 401/403 or RTSP 401 occurs.
pub const AUTH_REQUIRED_MSG: &str = "Camera asked for a username and password";
/// Maximum accepted single MJPEG or JPEG snapshot frame size (`16 MiB`).
pub const MAX_FRAME_BYTES: usize = 16 * 1024 * 1024;
pub(super) const MAX_DIM_PIXELS: u64 = 7680 * 4320;

/// Decodes one JPEG a camera sent, refusing it from its header, before a pixel is decoded,
/// when it is bigger than [`MAX_DIM_PIXELS`]: a picture that claims to be huge would otherwise
/// take gigabytes to decode only to be thrown away.
pub(super) fn decode_capped_jpeg(jpeg: &[u8]) -> Result<image::RgbaImage, String> {
    use image::ImageDecoder as _;
    let decoder = image::codecs::jpeg::JpegDecoder::new(std::io::Cursor::new(jpeg))
        .map_err(|e| format!("invalid JPEG frame: {e}"))?;
    let (width, height) = decoder.dimensions();
    if width == 0 || height == 0 {
        return Err(format!("invalid JPEG frame dimensions {width}x{height}"));
    }
    if u64::from(width) * u64::from(height) > MAX_DIM_PIXELS {
        return Err(format!(
            "the camera sent a picture of {width} by {height} pixels, more than lumap takes \
             from a camera ({} megapixels)",
            MAX_DIM_PIXELS / 1_000_000
        ));
    }
    let picture = image::DynamicImage::from_decoder(decoder)
        .map_err(|e| format!("invalid JPEG frame: {e}"))?;
    Ok(picture.to_rgba8())
}
const FFMPEG_START_TIMEOUT: Duration = Duration::from_secs(12);
const HTTP_CONNECT_TIMEOUT: Duration = Duration::from_secs(3);
const HTTP_START_TIMEOUT: Duration = Duration::from_secs(5);
const STREAM_STALL_TIMEOUT: Duration = Duration::from_secs(8);
const SNAPSHOT_INTERVAL: Duration = Duration::from_millis(55);

pub(super) fn classify_ffmpeg_failure(
    raw_words: &str,
    creds: Option<&CameraCredentials>,
) -> String {
    let lower = raw_words.to_ascii_lowercase();
    if lower.contains("not on whitelist") {
        return PLAYLIST_MSG.to_string();
    }
    if lower.contains("401 unauthorized")
        || lower.contains("403 forbidden")
        || lower.contains("authorization failed")
    {
        return AUTH_REQUIRED_MSG.to_string();
    }
    scrub_secrets(raw_words, creds)
}

/// Active transport protocol used by a network camera stream.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StreamTransport {
    /// RTSP stream decoded by bundled `ffmpeg`.
    Rtsp,
    /// HTTP `multipart/x-mixed-replace` decoded in pure Rust.
    HttpMjpeg,
    /// HTTP JPEG snapshot poller decoded in pure Rust.
    HttpSnapshot,
    /// HTTP video stream decoded by bundled `ffmpeg`.
    HttpFfmpeg,
}

impl StreamTransport {
    /// Short display label for UI cards and diagnostics.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Rtsp => "RTSP",
            Self::HttpMjpeg => "HTTP MJPEG",
            Self::HttpSnapshot => "JPEG Snapshot",
            Self::HttpFfmpeg => "HTTP Stream",
        }
    }
}

/// Live stream metadata exposed for UI cards (`RTSP 1280x720`, `HTTP MJPEG 640x480`, etc.).
#[derive(Debug, Clone, PartialEq)]
pub struct StreamMetadata {
    /// Active transport protocol.
    pub transport: StreamTransport,
    /// Current frame resolution once known.
    pub size: Option<(u32, u32)>,
    /// Smoothed frames-per-second estimate (`0.0` before frames arrive).
    pub fps_estimate: f32,
}

impl StreamMetadata {
    /// Compact status badge string such as `"RTSP 1280x720"` or `"HTTP MJPEG"`.
    #[must_use]
    pub fn badge(&self) -> String {
        match self.size {
            Some((w, h)) => format!("{} {w}x{h}", self.transport.label()),
            None => self.transport.label().to_string(),
        }
    }
}

pub(super) struct MetadataEntry {
    transport: StreamTransport,
    size: Mutex<Option<(u32, u32)>>,
    fps: Mutex<FpsMeter>,
}

#[derive(Default)]
struct FpsMeter {
    last_frame: Option<Instant>,
    ema_fps: f32,
}

impl FpsMeter {
    fn tick(&mut self, now: Instant) {
        if let Some(prev) = self.last_frame.replace(now) {
            let dt = now.saturating_duration_since(prev).as_secs_f32();
            if dt > 0.001 && dt < 5.0 {
                let inst = 1.0 / dt;
                self.ema_fps = if self.ema_fps <= 0.0 {
                    inst
                } else {
                    self.ema_fps * 0.8 + inst * 0.2
                };
            }
        }
    }
}

impl MetadataEntry {
    pub(super) fn new(transport: StreamTransport, initial_size: Option<(u32, u32)>) -> Self {
        Self {
            transport,
            size: Mutex::new(initial_size),
            fps: Mutex::new(FpsMeter::default()),
        }
    }

    pub(super) fn record_frame(&self, width: u32, height: u32) {
        *lock(&self.size) = Some((width, height));
        lock(&self.fps).tick(Instant::now());
    }

    fn snapshot(&self) -> StreamMetadata {
        StreamMetadata {
            transport: self.transport,
            size: *lock(&self.size),
            fps_estimate: lock(&self.fps).ema_fps,
        }
    }
}

fn metadata_registry() -> &'static Mutex<HashMap<String, Weak<MetadataEntry>>> {
    static REG: OnceLock<Mutex<HashMap<String, Weak<MetadataEntry>>>> = OnceLock::new();
    REG.get_or_init(Mutex::default)
}

fn register_metadata(keys: &[&str], entry: &Arc<MetadataEntry>) {
    let mut reg = lock(metadata_registry());
    reg.retain(|_, w| w.strong_count() > 0);
    for k in keys {
        let clean = strip_url_credentials(k);
        if !clean.is_empty() {
            reg.insert(clean, Arc::downgrade(entry));
        }
    }
}

/// Returns live stream metadata for an open network camera by stream key or URL.
#[must_use]
pub fn stream_metadata(stream_key: &str) -> Option<StreamMetadata> {
    let clean = strip_url_credentials(stream_key);
    let entry = lock(metadata_registry())
        .get(&clean)
        .and_then(Weak::upgrade)?;
    Some(entry.snapshot())
}

/// Parsed connection target derived from a `wificam://` stream key or direct URL.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NetCamTarget {
    /// Canonical stream URL without embedded password.
    pub url: String,
    /// Protocol hint.
    pub protocol: WifiCamProtocol,
    /// Optional Wi-Fi adapter name to resolve when opening.
    pub adapter: Option<String>,
    /// Optional explicit IPv4 local bind address.
    pub bind_addr: Option<Ipv4Addr>,
    /// Optional HTTP CGI wakeup URL.
    pub wakeup_url: Option<String>,
    /// Optional username.
    pub username: Option<String>,
}

fn decode_wificam_param(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Parses a `wificam://` stream key or direct `rtsp(s)://`/`http(s)://` URL.
pub fn parse_target(device: &str) -> Result<NetCamTarget, String> {
    let trimmed = device.trim();
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("wificam://") {
        let rest = &trimmed["wificam://".len()..];
        let query = rest.split_once('?').map_or("", |(_, q)| q);
        let mut target = NetCamTarget {
            url: String::new(),
            protocol: WifiCamProtocol::Auto,
            adapter: None,
            bind_addr: None,
            wakeup_url: None,
            username: None,
        };
        for pair in query.split('&').filter(|p| !p.is_empty()) {
            let Some((k, v)) = pair.split_once('=') else {
                continue;
            };
            let val = decode_wificam_param(v);
            match k {
                "url" => {
                    split_url(&val)?;
                    target.url = strip_url_credentials(&val);
                }
                "protocol" => {
                    if let Some(p) = WifiCamProtocol::from_tag(&val) {
                        target.protocol = p;
                    }
                }
                "bind" => {
                    if let Ok(ip) = val.parse::<Ipv4Addr>() {
                        target.bind_addr = Some(ip);
                    }
                }
                "adapter" if !val.trim().is_empty() => {
                    target.adapter = Some(val.trim().to_string());
                }
                "wakeup" => {
                    split_url(&val)?;
                    let clean = strip_url_credentials(&val);
                    if !clean.is_empty() {
                        target.wakeup_url = Some(clean);
                    }
                }
                "user" if !val.trim().is_empty() => {
                    target.username = Some(val.trim().to_string());
                }
                _ => {}
            }
        }
        if target.url.is_empty() {
            return Err("missing stream URL in wificam:// key".to_string());
        }
        return Ok(target);
    }

    if is_rtsp(trimmed) || lower.starts_with("http://") || lower.starts_with("https://") {
        // Checked as written, before the userinfo is stripped: a URL two readers could read
        // differently is refused rather than tidied into one of its readings.
        split_url(trimmed)?;
        return Ok(NetCamTarget {
            url: strip_url_credentials(trimmed),
            protocol: WifiCamProtocol::Auto,
            adapter: None,
            bind_addr: None,
            wakeup_url: None,
            username: None,
        });
    }

    Err(format!(
        "unsupported network camera key {:?}",
        redact_url(trimmed)
    ))
}

/// Timing configuration for [`NetCamBackend`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NetCamConfig {
    /// TCP connect timeout.
    pub connect_timeout: Duration,
    /// Maximum time allowed for the first frame or stream dimensions.
    pub start_timeout: Duration,
    /// Silence threshold before stopping a stalled stream so [`super::Reopener`] can retry.
    pub stall_timeout: Duration,
    /// Poll interval for HTTP JPEG snapshots (`~18 fps`).
    pub snapshot_interval: Duration,
    /// HTTP CGI wakeup timeout (`<= 1.5 s`).
    pub wakeup_timeout: Duration,
}

impl Default for NetCamConfig {
    fn default() -> Self {
        Self {
            connect_timeout: HTTP_CONNECT_TIMEOUT,
            start_timeout: HTTP_START_TIMEOUT,
            stall_timeout: STREAM_STALL_TIMEOUT,
            snapshot_interval: SNAPSHOT_INTERVAL,
            wakeup_timeout: DEFAULT_WAKEUP_TIMEOUT,
        }
    }
}

/// [`CameraBackend`] supporting universal RTSP, HTTP MJPEG, JPEG snapshots, and CGI wakeups.
#[derive(Debug, Clone, Default)]
pub struct NetCamBackend {
    /// Timeouts and polling cadence.
    pub config: NetCamConfig,
    tools: Option<Tools>,
}

impl NetCamBackend {
    /// Creates a [`NetCamBackend`] with explicit [`NetCamConfig`].
    pub fn new(config: NetCamConfig) -> Self {
        Self {
            config,
            tools: None,
        }
    }

    /// Creates a [`NetCamBackend`] with explicit [`Tools`] (for tests).
    pub fn with_tools(config: NetCamConfig, tools: Tools) -> Self {
        Self {
            config,
            tools: Some(tools),
        }
    }

    fn tools(&self) -> Tools {
        self.tools.clone().unwrap_or_else(Tools::from_env)
    }
}

/// Running network camera stream; dropping or stopping it terminates the reader and child process.
pub struct NetCamStream {
    /// What it is called, without a password. Also what tells its ffmpeg from another camera's
    /// while one is being ended ([`super::reap`]).
    pub(super) name: String,
    pub(super) initial_size: (u32, u32),
    pub(super) slot: Arc<Slot>,
    pub(super) stop: Arc<AtomicBool>,
    /// Its ffmpeg, until the stream ends it.
    pub(super) child: Mutex<Option<Box<dyn Ending>>>,
    pub(super) socket: Option<Arc<Mutex<Option<TcpStream>>>>,
    _proxy: Option<ffmpeg_transport::AuthProxy>,
    pub(super) metadata: Arc<MetadataEntry>,
}

impl NetCamStream {
    /// Returns live transport, resolution, and FPS metadata for this stream.
    #[must_use]
    pub fn metadata(&self) -> StreamMetadata {
        self.metadata.snapshot()
    }

    fn shutdown(&self) {
        self.stop.store(true, Ordering::Release);
        if let Some(sock) = &self.socket {
            if let Some(s) = lock(sock).as_ref() {
                let _ = s.shutdown(Shutdown::Both);
            }
        }
        // Killed at once and waited for on a thread of its own: a stream is stopped and dropped
        // on the frame thread, and a process that takes seconds to go would hold the frame.
        let child = lock(&self.child).take();
        if let Some(child) = child {
            super::reap::end_aside(&self.name, child);
        }
    }

    /// A stream named `name` over a process the test controls.
    #[cfg(test)]
    pub(super) fn over(name: &str, child: Box<dyn Ending>) -> Self {
        Self {
            name: name.to_string(),
            initial_size: (4, 2),
            slot: Arc::new(Slot::default()),
            stop: Arc::new(AtomicBool::new(false)),
            child: Mutex::new(Some(child)),
            socket: None,
            _proxy: None,
            metadata: Arc::new(MetadataEntry::new(StreamTransport::Rtsp, None)),
        }
    }
}

impl CameraStream for NetCamStream {
    fn latest(&self) -> Option<Arc<Frame>> {
        self.slot.latest()
    }

    fn frames_seen(&self) -> u64 {
        self.slot.seen()
    }

    fn size(&self) -> (u32, u32) {
        self.slot
            .latest()
            .map_or(self.initial_size, |f| (f.width, f.height))
    }

    fn name(&self) -> &str {
        &self.name
    }

    fn error(&self) -> Option<String> {
        self.slot.error()
    }

    fn stop(&self, why: &str) {
        self.slot.fail(why.to_string());
        self.shutdown();
    }
}

impl Drop for NetCamStream {
    fn drop(&mut self) {
        self.shutdown();
    }
}

impl CameraBackend for NetCamBackend {
    fn list(&self) -> Vec<CameraInfo> {
        Vec::new()
    }

    fn open(
        &self,
        device: &str,
        settings: &CaptureSettings,
    ) -> Result<Arc<dyn CameraStream>, SourceError> {
        self.open_in(self.scope(), device, settings)
    }
}

impl NetCamBackend {
    /// Opens `device` for the backends of `scope`, whose person said which addresses may be
    /// called ([`super::allowed`]).
    pub(super) fn open_in(
        &self,
        scope: u64,
        device: &str,
        settings: &CaptureSettings,
    ) -> Result<Arc<dyn CameraStream>, SourceError> {
        let display_name = redact_url(device);
        let inline_creds = extract_inline_credentials(device);
        let mut target = parse_target(device).map_err(|e| camera_error(&display_name, e))?;
        refuse_ambiguous_urls(&target).map_err(|e| camera_error(&display_name, e))?;
        let inline_target_creds = extract_inline_credentials(&target.url);
        let creds = resolve_credentials(
            device,
            &target,
            inline_creds.or(inline_target_creds).as_ref(),
        );
        let bind_addr = resolve_bind_addr(&target)
            .map_err(|e| camera_error(&display_name, scrub_secrets(&e, creds.as_ref())))?;

        if target.protocol == WifiCamProtocol::Generalplus {
            let key = generalplus_key(&target, bind_addr);
            return ActionCamBackend::default().open(&key, settings);
        }

        // What this computer remembers belongs to one address, and what the camera refused is
        // not sent again: both are `Login`'s to know, before anything is called.
        let mut login =
            Login::find(scope, &target.url, creds).map_err(|e| camera_error(&display_name, e))?;
        // A password typed for this session was typed for `target.url`'s host. `maybe_wakeup`
        // sends it with the wake-up only to that host and drops an announced RTSP address on any
        // other host, so the URL opened below (and handed it) is always the camera's own host.
        let wakes_with = login.for_wakeup(device);
        let auth_pair = wakes_with
            .as_ref()
            .map(|c| (c.username.as_str(), c.password.as_str()));
        if target.wakeup_url.is_some()
            || matches!(
                target.protocol,
                WifiCamProtocol::ViidureRtsp | WifiCamProtocol::NovatekRtsp
            )
        {
            if let Some(outcome) = maybe_wakeup(
                target.wakeup_url.as_deref(),
                &target.url,
                target.protocol,
                bind_addr,
                auth_pair,
            ) {
                login
                    .woken(device, wakes_with.as_ref(), outcome.status)
                    .map_err(|e| camera_error(&display_name, e))?;
                let named = outcome
                    .discovered_rtsp_url
                    .filter(|_| should_adopt_discovered_rtsp(&target))
                    .filter(|url| parse_camera_url(url).is_ok());
                // The yes was to the addresses this camera has in the show. Whoever answers the
                // wake-up names a port and a path of its own choosing on that host, which can be
                // another device's: a person is asked about it.
                if !super::allowed::announced(scope, device, named.as_deref()) {
                    return Err(camera_error(&display_name, super::WAITING_FOR_YOU));
                }
                if let Some(rtsp_url) = named {
                    target.url = strip_url_credentials(&rtsp_url);
                    login
                        .moved_to(&target.url)
                        .map_err(|e| camera_error(&display_name, e))?;
                }
            }
        }

        let opened = self
            .open_with_protocol(scope, &target, bind_addr, login.creds(), settings)
            .map_err(|e| {
                let said = login.refused(&e);
                let said = said.unwrap_or_else(|| scrub_secrets(&e, login.creds()));
                camera_error(&display_name, said)
            })?;
        register_metadata(&[device, &target.url], &opened.metadata);
        Ok(opened)
    }
}

pub use super::redirect_guard::{
    check_camera_redirect, is_ip_on_local_networks, safe_redirect_headers, Ipv4Subnet,
    REDIRECT_NEXT_STEP, REDIRECT_REFUSED_MSG as CROSS_ORIGIN_REDIRECT_MSG,
};

/// Refuses a stream or wake-up URL the one camera URL parser refuses, before anything connects or
/// ffmpeg is handed it, so no reader can read a different host from it than the check did.
fn refuse_ambiguous_urls(target: &NetCamTarget) -> Result<(), String> {
    parse_camera_url(&target.url)?;
    super::redirect_guard::parse_camera_url(&target.url).map_err(str::to_string)?;
    if let Some(wakeup) = target.wakeup_url.as_deref() {
        parse_http_url(wakeup)?;
    }
    Ok(())
}

fn resolve_bind_addr(target: &NetCamTarget) -> Result<Option<Ipv4Addr>, String> {
    if let Some(ip) = target.bind_addr {
        return Ok(Some(ip));
    }
    if let Some(adapter) = target
        .adapter
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        if let Ok(ip) = adapter.parse::<Ipv4Addr>() {
            return Ok(Some(ip));
        }
        return crate::live_input::actioncam_wifi::address_of(adapter);
    }
    Ok(None)
}

pub(super) fn generalplus_key(target: &NetCamTarget, bind_addr: Option<Ipv4Addr>) -> String {
    let host = extract_url_host(&target.url).unwrap_or_else(|| ACTIONCAM_DEFAULT_HOST.to_string());
    let port = parse_url_port(&target.url).unwrap_or(ACTIONCAM_RTSP_PORT);
    match bind_addr {
        Some(ip) => format!("actioncam://{host}:{port}?bind={ip}"),
        None => format!("actioncam://{host}:{port}"),
    }
}

fn parse_url_port(url: &str) -> Option<u16> {
    split_url(url).ok()?.port
}

impl NetCamBackend {
    fn open_with_protocol(
        &self,
        scope: u64,
        target: &NetCamTarget,
        bind_addr: Option<Ipv4Addr>,
        creds: Option<&CameraCredentials>,
        settings: &CaptureSettings,
    ) -> Result<Arc<NetCamStream>, String> {
        let lower = target.url.to_ascii_lowercase();
        if names_a_playlist(&target.url) {
            return Err(PLAYLIST_MSG.into());
        }
        match target.protocol {
            WifiCamProtocol::Rtsp | WifiCamProtocol::NovatekRtsp | WifiCamProtocol::ViidureRtsp => {
                self.open_rtsp_ffmpeg(scope, &target.url, creds, settings)
            }
            WifiCamProtocol::HttpMjpeg => {
                if lower.starts_with("https://") {
                    self.open_http_ffmpeg(scope, &target.url, creds, settings)
                } else {
                    self.open_http_mjpeg(&target.url, bind_addr, creds)
                }
            }
            WifiCamProtocol::HttpSnapshot => {
                if lower.starts_with("https://") {
                    return Err("HTTPS snapshot polling is not supported; use HTTP or RTSP".into());
                }
                self.open_http_snapshot(&target.url, bind_addr, creds)
            }
            WifiCamProtocol::Auto => {
                if is_rtsp(&target.url) {
                    self.open_rtsp_ffmpeg(scope, &target.url, creds, settings)
                } else if lower.starts_with("https://") {
                    self.open_http_ffmpeg(scope, &target.url, creds, settings)
                } else if lower.starts_with("http://") {
                    self.open_http_auto(scope, &target.url, bind_addr, creds, settings)
                } else {
                    Err(format!(
                        "unsupported stream URL {}",
                        redact_url(&target.url)
                    ))
                }
            }
            WifiCamProtocol::Generalplus => unreachable!("handled before protocol dispatch"),
        }
    }

    fn open_http_auto(
        &self,
        scope: u64,
        url: &str,
        bind_addr: Option<Ipv4Addr>,
        creds: Option<&CameraCredentials>,
        settings: &CaptureSettings,
    ) -> Result<Arc<NetCamStream>, String> {
        let parsed = parse_http_url(url)?;
        let (stream, head, initial) = open_http_socket(
            &parsed,
            bind_addr,
            creds,
            "multipart/x-mixed-replace, image/jpeg, */*",
            true,
            self.config.connect_timeout,
            self.config.start_timeout,
        )?;
        let ct = head.content_type.as_deref();
        if is_mjpeg_content_type(ct) {
            return self.spawn_mjpeg_reader(url, &head, stream, initial);
        }
        if is_jpeg_content_type(ct) {
            return self.start_snapshot_from_initial(
                url, parsed, bind_addr, creds, stream, &head, initial,
            );
        }
        drop(stream);
        if is_playlist_content_type(ct) {
            return Err(PLAYLIST_MSG.into());
        }
        self.open_http_ffmpeg(scope, url, creds, settings)
    }

    fn open_rtsp_ffmpeg(
        &self,
        scope: u64,
        url: &str,
        creds: Option<&CameraCredentials>,
        settings: &CaptureSettings,
    ) -> Result<Arc<NetCamStream>, String> {
        // The yes was to a camera that answers RTSP. A web address handed to ffmpeg here would
        // be read as whatever it turns out to be.
        if !is_rtsp(url) {
            return Err(NOT_RTSP_MSG.into());
        }
        if creds.is_some_and(|c| !c.password.is_empty()) {
            super::netcam_moves::stays_there(&strip_url_credentials(url))?;
        }
        let tools = self.tools();
        let launch_url = inject_url_credentials(url, creds);
        let timeout = self.config.start_timeout.max(FFMPEG_START_TIMEOUT);
        match start_ffmpeg_process(
            scope,
            &tools,
            url,
            &launch_url,
            StreamTransport::Rtsp,
            Some("tcp"),
            settings.fps,
            creds,
            timeout,
        ) {
            Ok(stream) => Ok(stream),
            Err(tcp_err) if should_retry_rtsp_udp(&tcp_err) => {
                log::info!(
                    "netcam: RTSP TCP refused for {}, retrying with UDP",
                    redact_url(url)
                );
                start_ffmpeg_process(
                    scope,
                    &tools,
                    url,
                    &launch_url,
                    StreamTransport::Rtsp,
                    Some("udp"),
                    settings.fps,
                    creds,
                    timeout,
                )
            }
            Err(err) => Err(err),
        }
    }

    fn open_http_ffmpeg(
        &self,
        scope: u64,
        url: &str,
        creds: Option<&CameraCredentials>,
        settings: &CaptureSettings,
    ) -> Result<Arc<NetCamStream>, String> {
        let tools = self.tools();
        let timeout = self.config.start_timeout.max(FFMPEG_START_TIMEOUT);
        start_ffmpeg_process(
            scope,
            &tools,
            url,
            url,
            StreamTransport::HttpFfmpeg,
            None,
            settings.fps,
            creds,
            timeout,
        )
    }

    fn open_http_mjpeg(
        &self,
        url: &str,
        bind_addr: Option<Ipv4Addr>,
        creds: Option<&CameraCredentials>,
    ) -> Result<Arc<NetCamStream>, String> {
        let parsed = parse_http_url(url)?;
        let (stream, head, initial) = open_http_socket(
            &parsed,
            bind_addr,
            creds,
            "multipart/x-mixed-replace, image/jpeg, */*",
            false,
            self.config.connect_timeout,
            self.config.start_timeout,
        )?;
        self.spawn_mjpeg_reader(url, &head, stream, initial)
    }

    fn spawn_mjpeg_reader(
        &self,
        url: &str,
        head: &HttpResponseHead,
        stream: TcpStream,
        initial: Vec<u8>,
    ) -> Result<Arc<NetCamStream>, String> {
        let slot = Arc::new(Slot::default());
        let stop = Arc::new(AtomicBool::new(false));
        let metadata = Arc::new(MetadataEntry::new(StreamTransport::HttpMjpeg, None));
        let sock_handle = Arc::new(Mutex::new(stream.try_clone().ok()));
        let (first_tx, first_rx) = channel::<Result<(u32, u32), String>>();

        let worker_slot = Arc::clone(&slot);
        let worker_stop = Arc::clone(&stop);
        let worker_meta = Arc::clone(&metadata);
        let worker_sock = Arc::clone(&sock_handle);
        let stall = self.config.stall_timeout;
        let start_timeout = self.config.start_timeout;
        let redacted = redact_url(url);
        let head = head.clone();

        let _ = std::thread::Builder::new()
            .name("lumap-netcam-mjpeg".into())
            .spawn(move || {
                run_mjpeg_loop(
                    stream,
                    &head,
                    &initial,
                    stall,
                    start_timeout,
                    &worker_slot,
                    &worker_stop,
                    &worker_meta,
                    Some(first_tx),
                );
                *lock(&worker_sock) = None;
            });

        let initial_size = match first_rx.recv_timeout(self.config.start_timeout) {
            Ok(Ok(sz)) => sz,
            Ok(Err(why)) => {
                stop.store(true, Ordering::Release);
                if let Some(s) = lock(&sock_handle).as_ref() {
                    let _ = s.shutdown(Shutdown::Both);
                }
                return Err(why);
            }
            Err(_) => {
                stop.store(true, Ordering::Release);
                if let Some(s) = lock(&sock_handle).as_ref() {
                    let _ = s.shutdown(Shutdown::Both);
                }
                return Err(format!(
                    "timed out waiting for first MJPEG frame from {redacted}"
                ));
            }
        };

        Ok(Arc::new(NetCamStream {
            name: redacted,
            initial_size,
            slot,
            stop,
            child: Mutex::new(None),
            socket: Some(sock_handle),
            _proxy: None,
            metadata,
        }))
    }

    fn open_http_snapshot(
        &self,
        url: &str,
        bind_addr: Option<Ipv4Addr>,
        creds: Option<&CameraCredentials>,
    ) -> Result<Arc<NetCamStream>, String> {
        let parsed = parse_http_url(url)?;
        let (stream, head, initial) = open_http_socket(
            &parsed,
            bind_addr,
            creds,
            "image/jpeg, */*",
            true,
            self.config.connect_timeout,
            self.config.start_timeout,
        )?;
        self.start_snapshot_from_initial(url, parsed, bind_addr, creds, stream, &head, initial)
    }

    #[allow(clippy::too_many_arguments)]
    fn start_snapshot_from_initial(
        &self,
        url: &str,
        parsed: ParsedHttpUrl,
        bind_addr: Option<Ipv4Addr>,
        creds: Option<&CameraCredentials>,
        mut stream: TcpStream,
        head: &HttpResponseHead,
        initial: Vec<u8>,
    ) -> Result<Arc<NetCamStream>, String> {
        let deadline = Instant::now() + self.config.start_timeout;
        let first_bytes = read_http_body(&mut stream, head, initial, MAX_FRAME_BYTES, deadline)?;
        let first_frame = decode_jpeg_to_frame(&first_bytes)?;
        let initial_size = (first_frame.width, first_frame.height);

        let slot = Arc::new(Slot::default());
        let metadata = Arc::new(MetadataEntry::new(
            StreamTransport::HttpSnapshot,
            Some(initial_size),
        ));
        slot.publish(first_frame);
        metadata.record_frame(initial_size.0, initial_size.1);

        let stop = Arc::new(AtomicBool::new(false));
        let keep_conn = if head.connection_close {
            None
        } else {
            Some(stream)
        };
        let sock_handle = Arc::new(Mutex::new(
            keep_conn.as_ref().and_then(|s| s.try_clone().ok()),
        ));

        let worker_slot = Arc::clone(&slot);
        let worker_stop = Arc::clone(&stop);
        let worker_meta = Arc::clone(&metadata);
        let worker_sock = Arc::clone(&sock_handle);
        let worker_creds = creds.cloned();
        let cfg = self.config.clone();

        let _ = std::thread::Builder::new()
            .name("lumap-netcam-snap".into())
            .spawn(move || {
                run_snapshot_loop(
                    &parsed,
                    bind_addr,
                    worker_creds.as_ref(),
                    keep_conn,
                    &cfg,
                    &worker_slot,
                    &worker_stop,
                    &worker_meta,
                    &worker_sock,
                );
            });

        Ok(Arc::new(NetCamStream {
            name: redact_url(url),
            initial_size,
            slot,
            stop,
            child: Mutex::new(None),
            socket: Some(sock_handle),
            _proxy: None,
            metadata,
        }))
    }
}

#[cfg(test)]
#[path = "netcam_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "netcam_url_tests.rs"]
mod url_tests;
