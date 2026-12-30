//! Webcams: list the cameras the system has and stream one as frames.
//!
//! The default backend, [`FfmpegCamera`], runs the bundled `ffmpeg` as a sibling process, the
//! same way videos are decoded: `DirectShow` on Windows, `AVFoundation` on macOS, `Video4Linux` on
//! Linux. Which of those runs is the only platform choice, and it lives here in `live_input`;
//! the parsers and argument lists for all three are plain functions tested everywhere.
//!
//! A camera is opened once per device however many things watch it: the content source, a
//! scan and a tracker all get the same [`CameraStream`] from [`shared`]. A stream holds only
//! the newest frame (a single slot, never a queue), so a slow reader skips frames instead of
//! falling behind, and [`CameraStream::frames_seen`] tells a reader when a fresh one arrived.
//! [`FakeCamera`] stands in for real hardware in tests. Every stream [`shared`] gives out comes
//! out set upright the way the show says ([`set_view`]): a phone on its side shows the room the
//! right way up everywhere.
//!
//! Opening a camera can take seconds, so nothing that draws opens one itself: a [`Reopener`]
//! makes every attempt on a thread of its own and tries a camera that dropped out again. The
//! content source ([`open_source`]) is built on one.

pub mod actioncam;
mod actioncam_connect;
mod actioncam_exposure;
pub mod actioncam_fake;
#[cfg(test)]
mod actioncam_opening_tests;
mod actioncam_rtp;
mod actioncam_tally;
mod actioncam_wire;
mod allowed;
mod cert_trust;
mod controls;
#[cfg(target_os = "windows")]
mod controls_win;
mod fake;
mod ffmpeg;
mod film_size;
mod glance;
mod jpeg_facts;
#[cfg(test)]
mod list_limit_tests;
mod names;
pub mod netcam;
pub mod netcam_discover;
mod netcam_moves;
pub mod netcam_nics;
pub mod netcam_probe;
pub mod netcam_wakeup;
mod parse;
mod power;
#[cfg(test)]
mod quiet_tests;
mod reap;
#[cfg(test)]
mod reap_tests;
pub mod redirect_guard;
mod remembered;
mod reopen;
mod source;
#[cfg(test)]
mod tests;
mod view;
mod waiting_card;
mod watched;

pub use actioncam::{
    ActionCamBackend, ActionCamConfig, RtpJpegReassembler, ACTIONCAM_AWAY_MSG, ACTIONCAM_BUSY_MSG,
    ACTIONCAM_SIZE, ACTIONCAM_SPENT_ADVICE,
};
pub use allowed::{
    addresses_of, addresses_with_announced, allow_only, refusal, refused, WAITING_FOR_YOU,
};
pub use cert_trust::{
    check_camera_cert, clear_camera_cert_warning, export_pins, fingerprint_der, forget_camera_cert,
    import_pins, pending_cert_warning, trust_camera_cert_anyway, trust_pending_camera_cert_anyway,
    CertDecision, CertTrustStore, CERT_CHANGED_MSG, CERT_STOP, CERT_USE_ANYWAY,
};
pub use controls::{CameraControls, Control, ControlKind, FakeControls, HelperControls};
pub use fake::{FakeCamera, FakeRig, FrameFn};
pub use ffmpeg::FfmpegCamera;
pub use film_size::{best_film_size, parse_dshow_sizes, set_film_size, Offer, FILM_SIZE};
pub use glance::{bars_at_a_glance, glance};
pub use names::without_names;
pub use netcam::{
    clear_stream_credentials, get_stream_credentials, redact_url, set_stream_credentials,
    stream_metadata, CameraCredentials, NetCamBackend, NetCamConfig, NetCamStream, NetCamTarget,
    StreamMetadata, StreamTransport, AUTH_REQUIRED_MSG,
};
pub use netcam_discover::{
    discover_lan_cameras, discover_lan_cameras_with_window, DiscoveredLanCamera,
};
pub use netcam_moves::REDIRECT_REFUSED_MSG;
pub use netcam_nics::discover_lan_cameras_on_interfaces;
pub use netcam_probe::{
    probe_camera, probe_camera_with_config, PortCheck, PortState, ProbeCandidate, ProbeConfig,
    ProbePreview, ProbeReport,
};
#[cfg(test)]
pub(crate) use parse::explain;
pub use parse::{parse_avfoundation, parse_dshow, parse_v4l2};
pub use power::TURNED_OFF;
pub use remembered::{
    ask_store_again, forget_password, keep_password, kept_places, name_of, password_news,
    password_state, place_of, places_of, probe_remembered, try_password_again, use_store,
    PasswordNews, PasswordState, PasswordStore, PASSWORD_REFUSED_MSG, STORE_SILENT_MSG,
    STORE_TIMEOUT, STORE_TIMEOUT_MSG,
};
pub use reopen::{
    Pause, Reopener, FIRST_PICTURE, FIRST_RETRY, LOOK, QUIET, QUIET_STEADY, SLOWEST_RETRY, STEADY,
};
pub use view::{apply as apply_view, bars, held_as, set_view, view_of, Bars};
pub(crate) use watched::Watch;

use crate::{Frame, FrameSource, SourceError};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError, Weak};

/// The size asked for when the settings leave it open; cameras without it use their default.
pub const PREFERRED_SIZE: (u32, u32) = (1280, 720);

/// A camera the system offers.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CameraInfo {
    /// What the user picks and the project stores ("Integrated Camera").
    pub name: String,
    /// What ffmpeg opens: the `DirectShow` name, the `AVFoundation` index, or `/dev/videoN`.
    pub id: String,
}

impl CameraInfo {
    /// A camera called `name` that ffmpeg opens as `id`.
    pub fn new(name: &str, id: &str) -> Self {
        Self {
            name: name.to_string(),
            id: id.to_string(),
        }
    }
}

/// How to capture. `None` leaves a value to the camera.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct CaptureSettings {
    /// Frame size; `None` asks for [`PREFERRED_SIZE`] and falls back to the camera's default.
    pub size: Option<(u32, u32)>,
    /// Frames per second; `None` is the camera's default.
    pub fps: Option<u32>,
}

/// A running camera. Cloned handles share one capture; it stops when the last one drops.
pub trait CameraStream: Send + Sync {
    /// The newest frame, or `None` before the first one arrives. Never a queue: a reader that
    /// polls slowly simply sees fewer frames. A stream from [`shared`] gives it set upright
    /// (see [`set_view`]).
    fn latest(&self) -> Option<Arc<Frame>>;
    /// The newest frame as the camera sent it, before it was set upright: for finding the
    /// black bars around the room.
    fn raw(&self) -> Option<Arc<Frame>> {
        self.latest()
    }
    /// The newest frame for the film: upright like [`CameraStream::latest`], and bigger where
    /// the camera was opened at a film size (see [`set_film_size`]).
    fn full(&self) -> Option<Arc<Frame>> {
        self.latest()
    }
    /// How many frames have arrived so far; wait for it to grow to get a fresh frame.
    fn frames_seen(&self) -> u64;
    /// Frame size in pixels.
    fn size(&self) -> (u32, u32);
    /// The size of the pictures of [`CameraStream::full`].
    fn full_size(&self) -> (u32, u32) {
        self.size()
    }
    /// The camera's name.
    fn name(&self) -> &str;
    /// Why the camera stopped, once it has (unplugged, taken by another app, ffmpeg ended).
    fn error(&self) -> Option<String>;
    /// Ends the capture for everyone sharing it and records `why`. The next [`shared`] call
    /// then starts the camera afresh, which is what brings back a phone whose camera paused.
    fn stop(&self, why: &str);
}

/// A way of reaching cameras: the real one ([`FfmpegCamera`]) or a stand-in ([`FakeCamera`]).
pub trait CameraBackend: Send + Sync {
    /// Registry isolation scope (`0` for the shared hardware camera registry; unique per fake).
    fn scope(&self) -> u64 {
        0
    }
    /// The cameras connected now, in the order the system lists them.
    fn list(&self) -> Vec<CameraInfo>;
    /// [`CameraBackend::list`], or why the system could not be asked (the program that lists
    /// cameras did not run, or did not answer in time). An empty list means there are none;
    /// an error means it is not known, so whoever keeps a list keeps the one it had.
    ///
    /// # Errors
    /// Why the cameras could not be listed, in words.
    fn list_checked(&self) -> Result<Vec<CameraInfo>, String> {
        Ok(self.list())
    }
    /// Starts a camera by name (or id); an empty `device` is the first camera.
    fn open(
        &self,
        device: &str,
        settings: &CaptureSettings,
    ) -> Result<Arc<dyn CameraStream>, SourceError>;
    /// What can be set on the camera opened by `device`; `None` when this way of reaching
    /// cameras cannot set any. Asks nothing yet and returns at once.
    fn controls(&self, _device: &str) -> Option<Arc<dyn CameraControls>> {
        None
    }
    /// What pictures the camera opened by `device` can send, where the system says so. It may
    /// take seconds: ask on a thread. Empty when it is not known.
    fn offers(&self, _device: &str) -> Vec<Offer> {
        Vec::new()
    }
    /// The program that shows the camera's own settings window, where there is one.
    fn settings_window(&self, _device: &str) -> Option<std::process::Command> {
        None
    }
}

/// The platform's cameras as one backend: a Wi-Fi action camera (`actioncam://host:port`, or
/// a bare IPv4 address such as `192.168.100.1`) goes to [`ActionCamBackend`], a universal
/// network camera (`rtsp://`, `http://`, `https://`, `wificam://`) goes to [`NetCamBackend`],
/// and every other device goes to the system cameras ([`FfmpegCamera`] on the platform). Nothing
/// ffmpeg lists is named like an IPv4 address or URL.
pub struct CompositeCameraBackend {
    devices: Box<dyn CameraBackend>,
    actioncam: ActionCamBackend,
    netcam: NetCamBackend,
}

impl Default for CompositeCameraBackend {
    fn default() -> Self {
        Self::new(
            Box::new(FfmpegCamera::default()),
            ActionCamBackend::default(),
        )
    }
}

impl CompositeCameraBackend {
    /// `devices` for the system's cameras and `actioncam` for Wi-Fi action cameras (tests
    /// pass a [`FakeCamera`] and an action camera on a loopback port).
    pub fn new(devices: Box<dyn CameraBackend>, actioncam: ActionCamBackend) -> Self {
        Self {
            devices,
            actioncam,
            netcam: NetCamBackend::default(),
        }
    }

    /// `devices`, `actioncam`, and an explicit [`NetCamBackend`] configuration (for tests).
    pub fn with_netcam(
        devices: Box<dyn CameraBackend>,
        actioncam: ActionCamBackend,
        netcam: NetCamBackend,
    ) -> Self {
        Self {
            devices,
            actioncam,
            netcam,
        }
    }
}

/// True when `device` names a Wi-Fi action camera rather than a system camera.
#[must_use]
pub fn is_actioncam_key(device: &str) -> bool {
    if device.starts_with("actioncam://") {
        return true;
    }
    let host = device.split_once(':').map_or(device, |(h, _)| h);
    host.parse::<std::net::Ipv4Addr>().is_ok()
}

/// True when `device` gives its live picture once each time it is switched on, so that its
/// stream must never be stopped to open it afresh: a Wi-Fi action camera. Opening it again brings
/// back the same stream while that lives and nothing once it has ended, until a person
/// power-cycles the camera. The one rule for every watch that would stop a stream: the camera
/// hub's frozen watch and camera content's quiet watch both ask it.
#[must_use]
pub fn gives_picture_once(device: &str) -> bool {
    is_actioncam_key(device)
}

/// True when `device` names a universal network camera (`rtsp://`, `rtsps://`, `http://`,
/// `https://`, or `wificam://`).
#[must_use]
pub fn is_netcam_key(device: &str) -> bool {
    let lower = device.trim().to_ascii_lowercase();
    lower.starts_with("rtsp://")
        || lower.starts_with("rtsps://")
        || lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("wificam://")
}

impl CameraBackend for CompositeCameraBackend {
    fn scope(&self) -> u64 {
        self.devices.scope()
    }

    fn list(&self) -> Vec<CameraInfo> {
        self.list_checked().unwrap_or_default()
    }

    fn list_checked(&self) -> Result<Vec<CameraInfo>, String> {
        let mut cameras = self.devices.list_checked()?;
        if self.scope() == 0 {
            let kinect = super::kinect_camera::available_kinect_camera_infos();
            for info in kinect {
                if !cameras.iter().any(|c| c.name == info.name) {
                    let insert_at = cameras
                        .iter()
                        .position(|c| parse::is_ir_login_camera(&c.name))
                        .unwrap_or(cameras.len());
                    cameras.insert(insert_at, info);
                }
            }
        }
        for camera in &cameras {
            names::remember(&camera.name);
        }
        Ok(cameras)
    }

    fn open(
        &self,
        device: &str,
        settings: &CaptureSettings,
    ) -> Result<Arc<dyn CameraStream>, SourceError> {
        if super::kinect_camera::is_kinect_bridge_camera(device) {
            return super::kinect_camera::open_kinect_camera_stream(device);
        }
        if is_netcam_key(device) {
            return self.netcam.open_in(self.scope(), device, settings);
        }
        if !is_actioncam_key(device) {
            return self.devices.open(device, settings);
        }
        if device.starts_with("actioncam://") {
            self.actioncam.open(device, settings)
        } else {
            self.actioncam
                .open(&format!("actioncam://{device}"), settings)
        }
    }

    fn controls(&self, device: &str) -> Option<Arc<dyn CameraControls>> {
        if is_netcam_key(device)
            || is_actioncam_key(device)
            || super::kinect_camera::is_kinect_bridge_camera(device)
        {
            return None;
        }
        self.devices.controls(device)
    }

    fn offers(&self, device: &str) -> Vec<Offer> {
        if is_netcam_key(device)
            || is_actioncam_key(device)
            || super::kinect_camera::is_kinect_bridge_camera(device)
        {
            return Vec::new();
        }
        self.devices.offers(device)
    }

    fn settings_window(&self, device: &str) -> Option<std::process::Command> {
        if is_netcam_key(device)
            || is_actioncam_key(device)
            || super::kinect_camera::is_kinect_bridge_camera(device)
        {
            return None;
        }
        self.devices.settings_window(device)
    }
}

/// The default backend for this platform: routes `wificam://` / `rtsp://` / `http(s)://` to
/// [`NetCamBackend`], `actioncam://...` targets to [`ActionCamBackend`], and standard
/// USB/virtual cameras to [`FfmpegCamera`].
pub fn backend() -> Arc<dyn CameraBackend> {
    Arc::new(CompositeCameraBackend::default())
}

/// The error for a camera that cannot be opened. Cameras reuse the video error: a camera is a
/// live video, and the message reads "cannot play video <camera>: <reason>".
pub(crate) fn camera_error(device: &str, reason: impl Into<String>) -> SourceError {
    let label = if device.is_empty() { "camera" } else { device };
    SourceError::Video(PathBuf::from(label), reason.into())
}

/// Locks a mutex, carrying on with the data if a panicking thread poisoned it.
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The newest frame of a running camera, shared by the thread that fills it and everyone who
/// reads it.
#[derive(Default)]
struct Slot {
    latest: Mutex<Option<Arc<Frame>>>,
    seen: AtomicU64,
    error: Mutex<Option<String>>,
    /// Set when the camera was turned off in lumap: no picture comes out of it again, not even
    /// the last one, whoever still holds the stream.
    dark: AtomicBool,
}

impl Slot {
    /// Makes `frame` the newest and returns the one it replaces. A slot gone dark keeps none.
    fn publish(&self, frame: Arc<Frame>) -> Option<Arc<Frame>> {
        let mut latest = lock(&self.latest);
        let old = if self.dark.load(Ordering::Acquire) {
            latest.take()
        } else {
            latest.replace(frame)
        };
        drop(latest);
        self.seen.fetch_add(1, Ordering::AcqRel);
        old
    }

    fn latest(&self) -> Option<Arc<Frame>> {
        if self.dark.load(Ordering::Acquire) {
            return None;
        }
        lock(&self.latest).clone()
    }

    /// Drops the newest frame without counting one: for a stream that went unwatched, whose
    /// last picture is from before.
    fn forget(&self) {
        *lock(&self.latest) = None;
    }

    fn seen(&self) -> u64 {
        self.seen.load(Ordering::Acquire)
    }

    /// Records why the camera stopped; the first reason wins. Stopped because cameras were
    /// turned off ([`TURNED_OFF`]), it also goes dark: its last picture is dropped and no other
    /// is kept, even when it had stopped for another reason before.
    fn fail(&self, reason: String) {
        if reason == TURNED_OFF {
            self.dark.store(true, Ordering::Release);
            *lock(&self.latest) = None;
        }
        lock(&self.error).get_or_insert(reason);
    }

    fn error(&self) -> Option<String> {
        lock(&self.error).clone()
    }
}

/// One camera's running stream. Its lock is held while the camera is being opened, so a camera
/// is never opened twice at once.
type Running = Arc<Mutex<Option<Weak<dyn CameraStream>>>>;
type Registry = Mutex<HashMap<(u64, String), Running>>;

fn registry() -> &'static Registry {
    static REGISTRY: OnceLock<Registry> = OnceLock::new();
    REGISTRY.get_or_init(Registry::default)
}

/// Turns every camera of the backends of `scope` off or on. While they are off nothing opens
/// one, a stream that runs is stopped, and an open already under way is stopped the moment it
/// returns, never handed to anyone. Never waits.
pub fn turn_off(scope: u64, off: bool) {
    let handed = power::set(scope, off);
    if !off {
        return;
    }
    for stream in handed {
        stream.stop(TURNED_OFF);
    }
    for (_, stream) in running_in(scope) {
        stream.stop(TURNED_OFF);
    }
}

/// The cameras of the backends of `scope` that send pictures now, by the key each was opened
/// by. Never waits: a camera being opened sends none yet.
pub fn sending(scope: u64) -> Vec<String> {
    let mut names: Vec<String> = running_in(scope)
        .into_iter()
        .map(|(name, _)| name)
        .collect();
    names.sort();
    names
}

fn running_in(scope: u64) -> Vec<(String, Arc<dyn CameraStream>)> {
    lock(registry())
        .iter()
        .filter(|((of, _), _)| *of == scope)
        .filter_map(|((_, name), running)| {
            let stream = running.try_lock().ok()?.as_ref()?.upgrade()?;
            stream.error().is_none().then(|| (name.clone(), stream))
        })
        .collect()
}

/// The running stream for `device`, starting it through `backend` when nothing has it open.
///
/// One device runs one capture however many callers share it; the settings apply only when
/// this call starts the camera. A stream that has stopped with an error is replaced by a fresh
/// one. An empty `device` means the first camera `backend` lists. Streams are keyed by the
/// device string, so callers should pass the camera's name as the list gives it.
///
/// Starting a camera can take seconds, and callers of the same camera wait for each other so
/// that it starts once. Callers of different cameras do not: a phone that takes half a minute
/// to refuse holds up nothing but itself.
///
/// A camera at an address nobody at this computer said yes to is not called ([`refusal`]).
pub fn shared(
    backend: &dyn CameraBackend,
    device: &str,
    settings: &CaptureSettings,
) -> Result<Arc<dyn CameraStream>, SourceError> {
    let refused = || camera_error(&redact_url(device), TURNED_OFF);
    // The turn this call began under: a camera turned off after this never reaches the caller.
    let Some(turn) = power::begin(backend.scope()) else {
        return Err(refused());
    };
    let first;
    let device = if device.is_empty() {
        // A list that did not come (a driver that does not answer) says so, not "no camera".
        first = backend
            .list_checked()
            .map_err(|why| camera_error(device, why))?
            .into_iter()
            .next()
            .ok_or_else(|| camera_error(device, crate::camera_hub::health::NONE_AT_ALL))?;
        first.name.as_str()
    } else {
        device
    };
    names::remember(device);
    if let Some(why) = refusal(backend.scope(), device) {
        return Err(camera_error(&redact_url(device), why));
    }
    let running = {
        let mut cameras = lock(registry());
        // Forget every camera nothing has open and nothing is opening. A camera being opened
        // is held by its opener, so the lock taken here is never one somebody waits behind.
        cameras.retain(|_, running| {
            Arc::strong_count(running) > 1
                || lock(running).as_ref().is_some_and(|s| s.strong_count() > 0)
        });
        Arc::clone(
            cameras
                .entry((backend.scope(), device.to_string()))
                .or_default(),
        )
    };
    let mut stream = lock(&running);
    let live = stream
        .as_ref()
        .and_then(Weak::upgrade)
        .filter(|s| s.error().is_none());
    if let Some(live) = live {
        // A stream handed out before a turn-off is stopped by it; none is handed out after.
        return if power::is_off(backend.scope()) {
            Err(refused())
        } else {
            Ok(live)
        };
    }
    // Turned off while this caller waited for the registry or for another opener of the same
    // camera: that stop may have ended the stream found above, so nothing is opened for it.
    if !power::still_on(turn) {
        return Err(refused());
    }
    let film = film_size::film_settings(device, settings);
    let opened = backend.open(device, film.as_ref().unwrap_or(settings))?;
    let opened = view::Viewed::wrap(opened, device, film.is_some());
    if !allowed::hand_out(backend.scope(), device, &opened) {
        return Err(camera_error(&redact_url(device), WAITING_FOR_YOU));
    }
    // The open can take half a minute and the camera can be turned off meanwhile: the stream is
    // shared only if the cameras stayed on, looked at under the lock a turn-off takes, and is
    // stopped at once otherwise.
    power::admit(turn, opened, |opened| {
        *stream = Some(Arc::downgrade(opened));
    })
    .ok_or_else(refused)
}

/// A camera as a live content source through the default backend. An empty `device` is the
/// first camera.
///
/// Returns at once and opens nothing: the camera starts on a thread of its own when the source
/// is first polled. The source is black until the first picture arrives, keeps the last one
/// while the camera is away, and tries a camera that will not open or that drops out again
/// after 2, 4 and then every 8 seconds. A camera whose pictures stop while its stream stays
/// open (a phone's Wi-Fi webcam that froze) is opened afresh after [`QUIET`], each time in a
/// row after a longer pause, unless it gives its picture once ([`gives_picture_once`]) or the
/// camera hub watches it.
pub fn open_source(device: &str) -> Box<dyn FrameSource> {
    open_source_with(backend(), device)
}

/// [`open_source`] through a given backend, so tests and previews can use a [`FakeCamera`].
pub fn open_source_with(backend: Arc<dyn CameraBackend>, device: &str) -> Box<dyn FrameSource> {
    Box::new(source::CameraSource::new(backend, device))
}
