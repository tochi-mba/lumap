//! A Wi-Fi action camera (`ActionCam_*`, at `192.168.100.1`) as a camera.
//!
//! Everything here follows what was measured on a real one (Sightline's `docs/PROTOCOL.md`),
//! and three of its habits shape the code:
//!
//! - The picture only flows once the control channel (`GPSOCKET`, TCP 8081) has been told
//!   `RestartStreaming`, and only while that channel stays open.
//! - The stream is `rtsp://host:8080/?action=stream`, its video track is that URL with
//!   `/track0` after the query, and after `PLAY` the camera sends bare RTP down the RTSP
//!   connection, each picture a whole JPEG.
//! - The camera gives its picture to one connection each time it is switched on. Once that
//!   connection ends no other is answered until the camera has been restarted, which takes its
//!   battery out and in: its own buttons stay stuck too.
//!
//! So a camera's stream is opened once and never closed: it belongs to the process, not to
//! whoever watches. [`ActionCamBackend::open`] hands out watchers of the one stream; a watcher
//! that is stopped or dropped leaves the stream running; and a stream that has ended is not
//! asked for again until the camera has been away and come back, because asking a camera in
//! that state does nothing but hang. Only reading the camera's card ([`open_card`]) ends it on
//! purpose, because the camera does.

#[path = "actioncam_asking.rs"]
mod asking;
#[path = "actioncam_card.rs"]
mod card;

use super::actioncam_exposure::Exposure;
use super::actioncam_rtp::BareRtpSplitter;
use super::actioncam_tally::Tally;
use super::actioncam_wire::{AskError, Control, RtspConn};
use super::jpeg_facts;
use super::{camera_error, lock, CameraBackend, CameraInfo, CameraStream, CaptureSettings, Slot};
use crate::{Frame, SourceError};
use std::collections::HashMap;
use std::io::{ErrorKind, Read};
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::SyncSender;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

/// Default camera AP host on the action camera Wi-Fi network.
pub const ACTIONCAM_DEFAULT_HOST: &str = "192.168.100.1";
/// The port the camera serves RTSP on.
pub const ACTIONCAM_RTSP_PORT: u16 = 8080;
/// The port of the camera's control channel (`GPSOCKET`).
pub const ACTIONCAM_GPSOCKET_PORT: u16 = 8081;
/// The path the camera publishes its stream at.
pub const ACTIONCAM_STREAM_PATH: &str = "/?action=stream";
/// Nominal stream frame size (`640x360`).
pub const ACTIONCAM_SIZE: (u32, u32) = (640, 360);
/// Said when something else has the camera: it answers one app at a time.
pub const ACTIONCAM_BUSY_MSG: &str = "The Sightline app or another client has the action camera";
/// Said when the camera cannot be reached at all.
pub const ACTIONCAM_AWAY_MSG: &str = "This computer is not on the action camera's Wi-Fi, or the \
    camera's Wi-Fi has gone to sleep. Press the camera's Wi-Fi button and join its network \
    (ActionCam_...)";
/// What to do once the camera's one picture has ended, said after every reason for it.
pub const ACTIONCAM_SPENT_ADVICE: &str = "This camera gives its live picture once each time it \
    is switched on: take its battery out, put it back, switch it on and join its Wi-Fi again.";

/// Why the stream of a camera ended whose address may no longer be called.
const TAKEN_BACK: &str = "Its picture ended because its address was no longer allowed here.";

/// Said of an action camera before its picture is first asked for: what asking costs.
pub const ACTIONCAM_COST: &str = "This camera gives its live picture once each time it is \
    switched on, and its own buttons stop working once that picture ends. Switch it on and look \
    through it when you are ready to use it.";
/// Said while lumap asks the camera for its picture.
pub const ACTIONCAM_OPENING: &str = "lumap is asking this camera for its live picture now. Give \
    it a few seconds and stay on its Wi-Fi.";
/// Said when lumap did not ask the camera for its picture because its address was being
/// checked, which a camera that answers one client cannot take at the same time.
pub const ACTIONCAM_PROBED: &str = "lumap is still checking this camera's address, so it did \
    not ask for its picture yet. It asks again in a few seconds.";
/// Said while its picture runs: what ends it.
pub const ACTIONCAM_KEEP: &str = "Stay on this camera's Wi-Fi: leaving it ends the picture \
    until its battery has been out. If this computer goes back to another network by itself, \
    turn off \"Connect automatically\" for that network while you use the camera.";

/// True for a camera's problem that only taking its battery out mends: it has given its one
/// picture, and that has ended.
#[must_use]
pub fn needs_restart(why: &str) -> bool {
    why.contains(ACTIONCAM_SPENT_ADVICE)
}

/// True for the problem of an action camera nothing answers for: this computer is not on its
/// Wi-Fi, or the camera has switched that off.
#[must_use]
pub fn out_of_reach(why: &str) -> bool {
    why.contains(ACTIONCAM_AWAY_MSG)
}

/// How long the camera is given to start its picture ([`ActionCamConfig::start_timeout`]).
const START: Duration = Duration::from_secs(10);
/// How long the control channel is given to answer.
const CONTROL: Duration = Duration::from_secs(4);
/// How long a connection to the camera may take to open. It is one hop away.
const CONNECT: Duration = Duration::from_secs(3);
/// How long the picture may go quiet ([`ActionCamConfig::stall_timeout`]).
const STALL: Duration = Duration::from_secs(8);
/// How often the camera is asked for its status. The asking keeps the control channel, and with
/// it the camera's access point, in use; the answers are only kept for the log ([`Tally`]).
const STATUS_EVERY: Duration = Duration::from_secs(3);
/// How long after asking for its status the camera is asked anything else.
const STATUS_ANSWER: Duration = Duration::from_millis(500);
/// How long an opener waits for a probe of the camera's address to end: a probe has four
/// seconds, and a connection it started may take one more to give up.
const PROBE_WAIT: Duration = Duration::from_secs(6);
/// How long a picture that the card ended is still read, for the camera to hang it up itself.
const HANG_UP: Duration = Duration::from_secs(5);
/// How long the picture's connection waits for bytes before the worker looks at the clock.
const READ_WAIT: Duration = Duration::from_millis(250);

pub use asking::Probing;
pub(crate) use card::CARD_IN_USE;
pub use card::{
    open_card, parse_file_page, Card, CardFile, GP_FILE_COUNT, GP_FILE_DATA, GP_FILE_LIST,
    GP_SET_MODE,
};

pub use super::actioncam_exposure::{
    exposure_state, want_exposure, ExposureState, GP_MENU_GET, GP_MENU_SET,
};
pub use super::actioncam_rtp::{
    split_jfif_to_rtp_packets, split_jpeg_to_rfc2435_packets, RtpJpegReassembler,
    MOST_PICTURE_BYTES,
};
pub use super::actioncam_wire::{
    build_gpsocket_frame, build_gpsocket_request, build_rtsp_request, build_rtsp_request_with,
    gp_refusal, parse_gpsocket_frame, parse_gpsocket_reply, parse_rtsp_response, GpAnswer, GpReply,
    RtspResponse, GP_GET_DEVICE_STATUS, GP_RESTART_STREAMING,
};

/// Where an action camera is and how to reach it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActionCamConfig {
    /// Camera IP or hostname (default `192.168.100.1`).
    pub host: String,
    /// RTSP port (default `8080`).
    pub rtsp_port: u16,
    /// Control channel port (default `8081`).
    pub gpsocket_port: u16,
    /// The address of the Wi-Fi adapter that is on the camera's network. Every connection to
    /// the camera leaves from it, while this computer has that address; `None` lets the route
    /// to the camera's network pick the adapter.
    pub bind_addr: Option<Ipv4Addr>,
    /// The name of that adapter. Its address can be another one each time it joins, so it is
    /// looked up when the camera is opened.
    pub adapter: Option<String>,
    /// User-facing camera name.
    pub name: String,
    /// RTSP stream path (`/?action=stream`).
    pub stream_path: String,
    /// How long the camera is given to start its picture: the control channel, then RTSP's
    /// `DESCRIBE`, `SETUP` and `PLAY`.
    pub start_timeout: Duration,
    /// How long the picture may go quiet before the stream counts as ended. At about 12
    /// pictures a second the default is a hundred missing ones.
    pub stall_timeout: Duration,
}

impl Default for ActionCamConfig {
    fn default() -> Self {
        Self {
            host: ACTIONCAM_DEFAULT_HOST.to_string(),
            rtsp_port: ACTIONCAM_RTSP_PORT,
            gpsocket_port: ACTIONCAM_GPSOCKET_PORT,
            bind_addr: None,
            adapter: None,
            name: "Action camera".to_string(),
            stream_path: ACTIONCAM_STREAM_PATH.to_string(),
            start_timeout: START,
            stall_timeout: STALL,
        }
    }
}

/// A camera's one stream. It outlives everyone who watches it.
struct Session {
    /// The newest picture, how many have come, and why the stream ended once it has.
    slot: Slot,
    /// How many [`ActionCamStream`]s watch it. Pictures are only decoded while one does.
    watchers: AtomicUsize,
    /// Set by whoever wants the control channel for the camera's card: the stream ends and the
    /// channel is sent here.
    hand_over: Mutex<Option<SyncSender<Control>>>,
    /// Where it is, as [`called_at`] writes it.
    called: String,
    /// The person took back their yes to that address: the stream ends, and with it everything
    /// that is sent there.
    taken_back: AtomicBool,
}

/// What is known of one camera since lumap started.
#[derive(Default)]
struct Known {
    /// Its stream, running or ended.
    session: Option<Arc<Session>>,
    /// Why it will give no further picture until it has been restarted.
    spent: Option<String>,
    /// It has stopped answering since its picture ended: it may be restarting.
    away: bool,
    /// Its card is being read. The camera answers one client, so nothing else may ask it
    /// anything until that is done.
    card: Arc<AtomicBool>,
    /// The last failure written to the log. A camera that is not there is tried again every
    /// few seconds, and the log says so once, not every time.
    logged: Option<String>,
}

type Cameras = Mutex<HashMap<String, Arc<Mutex<Known>>>>;

/// Every action camera asked for since lumap started, by [`camera_key`].
fn cameras() -> &'static Cameras {
    static CAMERAS: OnceLock<Cameras> = OnceLock::new();
    CAMERAS.get_or_init(Cameras::default)
}

/// What has become of the one picture a camera gives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Life {
    /// lumap has not had it since the camera was switched on.
    NotAsked,
    /// lumap is asking the camera for it now, which takes up to ten seconds. Nothing else may
    /// ask the camera anything meanwhile, nor offer to.
    Opening,
    /// It runs, whether anybody watches it or not.
    Running,
    /// It has ended (why, and what to do).
    Ended(String),
}

/// What has become of the picture of the camera `device` names (its `actioncam://` key).
/// Never waits, so a panel can ask every frame.
#[must_use]
pub fn life(device: &str) -> Life {
    // Looked at before the camera, which an opener is down as opening before it holds and
    // after it lets go: nobody looking finds it neither opening nor what it became.
    let unseen = if opening(device) {
        Life::Opening
    } else {
        Life::NotAsked
    };
    let Some(camera) = camera_of(device).and_then(|key| lock(cameras()).get(&key).map(Arc::clone))
    else {
        return unseen;
    };
    // Held for as long as the camera takes to start, which is a camera being asked.
    let Ok(known) = camera.try_lock() else {
        return unseen;
    };
    match known.session.as_ref().map(|s| s.slot.error()) {
        Some(None) => Life::Running,
        Some(Some(why)) => Life::Ended(why),
        None => known.spent.clone().map_or(unseen, Life::Ended),
    }
}

/// True while lumap is asking the camera `device` names for its picture (its `actioncam://`
/// key), which takes up to ten seconds; [`life`] says [`Life::Opening`] then. Whatever would ask
/// the camera anything (a probe of its address) must not then: the camera answers one client
/// and gives one picture each time it is switched on, so a second connection while it starts
/// can cost lumap that picture until a person power-cycles it. Never waits.
#[must_use]
pub fn opening(device: &str) -> bool {
    camera_of(device).is_some_and(|key| asking::is_opening(&key))
}

/// Puts a probe of the camera `device` names down for as long as the result is held, so lumap
/// does not start asking that camera for its picture until the probe is done; `None`, and the
/// probe must not connect at all, while lumap is opening it.
#[must_use]
pub fn start_probe(device: &str) -> Option<Probing> {
    // An address that is no address names no camera lumap could open.
    asking::start_probe(camera_of(device).unwrap_or_default())
}

/// [`camera_key`] of the camera `device` names, or `None` when its address is no address.
pub(super) fn camera_of(device: &str) -> Option<String> {
    let cfg = ActionCamBackend::default().resolve_target(device);
    let host = cfg.host.parse().ok()?;
    Some(camera_key(&cfg, host))
}

/// Where lumap connects to for the camera `device` names, written the same way for the same place.
/// Its second port, for the camera's controls, is named when it is not the usual one.
///
/// # Errors
/// Why that is no address.
pub(super) fn called_at(device: &str) -> Result<String, String> {
    let whole = if device.starts_with("actioncam://") {
        device.to_string()
    } else {
        format!("actioncam://{device}")
    };
    let cfg = ActionCamBackend::default().resolve_target(&whole);
    let host: Ipv4Addr = cfg
        .host
        .parse()
        .map_err(|_| format!("invalid action camera host {:?}", cfg.host))?;
    Ok(written(&cfg, host))
}

fn written(cfg: &ActionCamConfig, host: Ipv4Addr) -> String {
    let controls = if cfg.gpsocket_port == ACTIONCAM_GPSOCKET_PORT {
        String::new()
    } else {
        format!("/?gpsocket={}", cfg.gpsocket_port)
    };
    format!("actioncam://{host}:{}{controls}", cfg.rtsp_port)
}

/// Ends the stream of every camera at one of `addresses` (as [`called_at`] writes them), watched
/// or not: nobody may call it any more, and a stream left running goes on asking the camera how
/// it is. One being opened now is ended by its opener, which looks again before handing it on.
pub(super) fn end_at(addresses: &[String]) {
    if !addresses.iter().any(|a| a.starts_with("actioncam://")) {
        return;
    }
    let known: Vec<_> = lock(cameras())
        .iter()
        .map(|(key, camera)| (key.clone(), Arc::clone(camera)))
        .collect();
    for (key, camera) in known {
        // Held for as long as a camera takes to start: never waited for then.
        if asking::is_opening(&key) {
            continue;
        }
        let known = lock(&camera);
        let session = known.session.as_ref();
        if let Some(session) = session.filter(|s| addresses.contains(&s.called)) {
            session.taken_back.store(true, Ordering::Release);
        }
    }
}

/// What tells one camera from another in [`cameras`]. Two action cameras are both at the same
/// address, each on its own adapter's network, so the adapter is part of it.
fn camera_key(cfg: &ActionCamConfig, host: Ipv4Addr) -> String {
    let adapter = cfg
        .adapter
        .clone()
        .or_else(|| cfg.bind_addr.map(|a| a.to_string()))
        .unwrap_or_default();
    format!("{host}:{}:{}@{adapter}", cfg.rtsp_port, cfg.gpsocket_port)
}

/// One watcher of an action camera's stream. Stopping or dropping it leaves the stream
/// running: the camera would not give another. Only a yes taken back ends it. A stopped watcher gives no picture and no
/// longer counts as watching, whoever still holds it.
pub struct ActionCamStream {
    name: String,
    session: Arc<Session>,
    /// Why this watcher was stopped. The stream itself goes on.
    stopped: Mutex<Option<String>>,
}

impl CameraStream for ActionCamStream {
    fn latest(&self) -> Option<Arc<Frame>> {
        if lock(&self.stopped).is_some() {
            return None;
        }
        self.session.slot.latest()
    }

    fn frames_seen(&self) -> u64 {
        self.session.slot.seen()
    }

    fn size(&self) -> (u32, u32) {
        self.session
            .slot
            .latest()
            .map_or(ACTIONCAM_SIZE, |f| (f.width, f.height))
    }

    fn name(&self) -> &str {
        &self.name
    }

    fn error(&self) -> Option<String> {
        lock(&self.stopped)
            .clone()
            .or_else(|| self.session.slot.error())
    }

    /// Stops this watcher only: it gives no picture from now on and no longer counts as
    /// watching, so with nobody else watching nothing is decoded and the last picture is
    /// dropped. Whoever asks for the camera next gets a fresh watcher of the same stream, at
    /// once: nothing is closed, because the camera answers one stream connection each time it
    /// is switched on. Stopped because nobody may call its address any more, the stream ends.
    fn stop(&self, why: &str) {
        if why == super::WAITING_FOR_YOU {
            self.session.taken_back.store(true, Ordering::Release);
        }
        let mut stopped = lock(&self.stopped);
        if stopped.is_none() {
            *stopped = Some(why.to_string());
            unwatch(&self.session);
        }
    }
}

impl Drop for ActionCamStream {
    fn drop(&mut self) {
        // A stopped watcher has let go already.
        if lock(&self.stopped).is_none() {
            unwatch(&self.session);
        }
    }
}

/// One watcher of `session` fewer; the last one gone, its last picture goes too.
fn unwatch(session: &Session) {
    if session.watchers.fetch_sub(1, Ordering::AcqRel) == 1 {
        session.slot.forget();
    }
}

/// A new watcher of `session`.
fn watch(session: &Arc<Session>, name: String) -> Arc<dyn CameraStream> {
    if session.watchers.fetch_add(1, Ordering::AcqRel) == 0 {
        // Nobody was watching, so nothing was decoded: the picture kept is from before.
        session.slot.forget();
    }
    Arc::new(ActionCamStream {
        name,
        session: Arc::clone(session),
        stopped: Mutex::new(None),
    })
}

/// [`CameraBackend`] for a Wi-Fi action camera.
#[derive(Debug, Clone, Default)]
pub struct ActionCamBackend {
    /// Camera host and ports.
    pub config: ActionCamConfig,
}

impl ActionCamBackend {
    /// Creates an action camera backend with explicit [`ActionCamConfig`].
    pub fn new(config: ActionCamConfig) -> Self {
        Self { config }
    }

    /// Parses overrides from `actioncam://host:port?bind=ip&gpsocket=port` when passed as
    /// `device`, else uses `config`.
    fn resolve_target(&self, device: &str) -> ActionCamConfig {
        let mut cfg = self.config.clone();
        if let Some(rest) = device.strip_prefix("actioncam://") {
            let (authority, query) = rest.split_once('?').unwrap_or((rest, ""));
            if let Some((host, port)) = authority.split_once(':') {
                if !host.is_empty() {
                    cfg.host = host.to_string();
                }
                if let Ok(p) = port.parse::<u16>() {
                    cfg.rtsp_port = p;
                }
            } else if !authority.is_empty() {
                cfg.host = authority.to_string();
            }
            for pair in query.split('&').filter(|p| !p.is_empty()) {
                if let Some((k, v)) = pair.split_once('=') {
                    match k {
                        "bind" => {
                            if let Ok(ip) = v.parse::<Ipv4Addr>() {
                                cfg.bind_addr = Some(ip);
                            }
                        }
                        "adapter" if !v.is_empty() => {
                            cfg.adapter = Some(v.replace("%26", "&").replace("%25", "%"));
                        }
                        "gpsocket" => {
                            if let Ok(p) = v.parse::<u16>() {
                                cfg.gpsocket_port = p;
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        cfg
    }
}

impl ActionCamConfig {
    /// Looks up the address of the adapter this names, for connections to leave from. An error
    /// when that address would not say which camera is meant. For a thread.
    fn find_adapter(&mut self) -> Result<(), String> {
        if let Some(name) = &self.adapter {
            self.bind_addr = crate::live_input::actioncam_wifi::address_of(name)?;
        }
        Ok(())
    }
}

/// Why the picture did not start, and whether asking again is any use.
struct Failed {
    reason: String,
    /// The camera will answer no further stream connection until it has been restarted.
    spent: bool,
}

impl Failed {
    fn retry(reason: String) -> Self {
        Self {
            reason,
            spent: false,
        }
    }
}

/// How a stream ended: why, and whoever took its control channel, with the channel and the
/// picture's connection, which the camera hangs up by itself.
struct Ended {
    why: String,
    handed: Option<(SyncSender<Control>, Control, TcpStream)>,
}

impl From<String> for Ended {
    fn from(why: String) -> Self {
        Self { why, handed: None }
    }
}

/// Reads `picture` to its end and throws it away, for a little while: the camera hangs it up
/// when it turns to its card, and is never left blocked writing to it meanwhile.
fn drain(mut picture: TcpStream) {
    let until = Instant::now() + HANG_UP;
    let mut chunk = vec![0u8; 16 * 1024];
    while Instant::now() < until {
        match picture.read(&mut chunk) {
            Ok(0) => return,
            Ok(_) => {}
            Err(e)
                if matches!(
                    e.kind(),
                    ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted
                ) => {}
            Err(_) => return,
        }
    }
}

/// A started stream: the control channel to keep, the connection the picture comes down, the
/// bytes of picture that came with the answer to `PLAY`, and how long it may go quiet.
struct Started {
    control: Control,
    picture: TcpStream,
    carried: Vec<u8>,
    stall: Duration,
}

fn connect(addr: SocketAddr, adapter: Option<Ipv4Addr>) -> std::io::Result<TcpStream> {
    let stream = super::actioncam_connect::connect(addr, adapter, CONNECT)?;
    let _ = stream.set_nodelay(true);
    let _ = stream.set_write_timeout(Some(CONNECT));
    Ok(stream)
}

/// True for an answer that means somebody else has the stream.
fn says_busy(reply: &RtspResponse) -> bool {
    let reason = reply.reason.to_ascii_lowercase();
    matches!(reply.status, 403 | 453 | 454 | 503)
        || reason.contains("busy")
        || reason.contains("bandwidth")
        || reason.contains("in use")
}

/// One RTSP request that has to be answered `200`. A request the camera does not answer at
/// all is the mark of a camera that has already given its picture away.
fn rtsp_step(
    rtsp: &mut RtspConn,
    method: &str,
    url: &str,
    headers: &[(&str, &str)],
    deadline: Instant,
) -> Result<(), Failed> {
    let (reply, body) = rtsp
        .ask(method, url, headers, deadline)
        .map_err(|e| Failed {
            reason: format!(
            "The camera did not start its live picture ({method} {url}: {e}), which is what it \
             does once it has given its picture to an earlier connection."
        ),
            spent: true,
        })?;
    log::info!(
        "action camera: {method} {url} answered {} {} ({} bytes of body)",
        reply.status,
        reply.reason,
        body.len()
    );
    if says_busy(&reply) {
        return Err(Failed::retry(format!(
            "{ACTIONCAM_BUSY_MSG} (it answered {method} with {} {})",
            reply.status, reply.reason
        )));
    }
    if reply.status != 200 {
        return Err(Failed::retry(format!(
            "The camera answered {method} {url} with {} {}",
            reply.status, reply.reason
        )));
    }
    Ok(())
}

/// Starts the camera's picture: the control channel first, then RTSP.
fn start(cfg: &ActionCamConfig, host: Ipv4Addr) -> Result<Started, Failed> {
    let deadline = Instant::now() + cfg.start_timeout;
    let control_addr = SocketAddr::V4(SocketAddrV4::new(host, cfg.gpsocket_port));
    let control = connect(control_addr, cfg.bind_addr).map_err(|e| {
        Failed::retry(format!(
            "{ACTIONCAM_AWAY_MSG}. Nothing answered at {control_addr}: {e}"
        ))
    })?;
    let mut control = Control::new(control);
    // RTSP negotiates happily without this and then delivers nothing.
    control
        .ask(
            GP_RESTART_STREAMING,
            &[],
            deadline.min(Instant::now() + CONTROL),
        )
        .map_err(|e| {
            Failed::retry(match e {
                AskError::Refused(reason) => format!(
                    "The camera would not start its picture: {}",
                    gp_refusal(reason)
                ),
                AskError::Silent(why) => format!(
                    "{ACTIONCAM_BUSY_MSG}: its control channel at {control_addr} is open but \
                     gave no answer ({why}), and it answers one app at a time"
                ),
            })
        })?;
    log::info!("action camera: control channel open at {control_addr}, streaming asked for");

    let picture_addr = SocketAddr::V4(SocketAddrV4::new(host, cfg.rtsp_port));
    let picture = connect(picture_addr, cfg.bind_addr).map_err(|e| {
        Failed::retry(format!(
            "The camera's picture port {picture_addr} did not open: {e}"
        ))
    })?;
    let mut rtsp = RtspConn::new(picture);
    let url = format!("rtsp://{}:{}{}", cfg.host, cfg.rtsp_port, cfg.stream_path);
    rtsp_step(
        &mut rtsp,
        "DESCRIBE",
        &url,
        &[("Accept", "application/sdp")],
        deadline,
    )?;
    // The video track is the stream's address with the track's name after the query. The last
    // `a=control` line of the description is the sound, and asking for that shows nothing.
    rtsp_step(
        &mut rtsp,
        "SETUP",
        &format!("{url}/track0"),
        &[("Transport", "RTP/AVP/TCP;unicast;interleaved=0-1")],
        deadline,
    )?;
    rtsp_step(
        &mut rtsp,
        "PLAY",
        &url,
        &[("Range", "npt=0.000-")],
        deadline,
    )?;
    let (picture, carried) = rtsp.into_stream();
    Ok(Started {
        control,
        picture,
        carried,
        stall: cfg.stall_timeout,
    })
}

impl Session {
    /// Takes bytes of the stream: cuts them into packets, joins the packets into pictures and
    /// shows each whole one, while anybody watches.
    fn take(
        &self,
        splitter: &mut BareRtpSplitter,
        joiner: &mut RtpJpegReassembler,
        tally: &mut Tally,
        bytes: &[u8],
    ) {
        tally.read(bytes.len());
        for packet in splitter.push(bytes) {
            let Ok(Some(jpeg)) = joiner.push_packet_jpeg(&packet) else {
                continue;
            };
            tally.picture();
            if self.watchers.load(Ordering::Acquire) == 0 {
                continue;
            }
            match super::netcam::decode_capped_jpeg(&jpeg) {
                Ok(picture) => {
                    let (width, height) = picture.dimensions();
                    if self.slot.seen() == 0 {
                        // What it is made of too: a band of grey along its foot is either data
                        // the camera did not send or lumap's own doing, and only this says.
                        let facts = jpeg_facts::read(&jpeg)
                            .map_or_else(|| "not a baseline JPEG".into(), |f| f.to_string());
                        log::info!("action camera: first picture, {width}x{height}: {facts}");
                    }
                    self.slot.publish(Arc::new(Frame {
                        width,
                        height,
                        rgba: picture.into_raw(),
                    }));
                }
                Err(e) => log::debug!("action camera: a picture did not decode: {e}"),
            }
        }
    }

    /// Reads the stream until it ends, or until its control channel is wanted for the camera's
    /// card, and returns why it did. Reads without pause even with
    /// nobody watching, so the camera is never left blocked writing to a connection nobody
    /// drains, and asks for the camera's status now and then so its control channel stays in
    /// use.
    fn run(&self, started: Started, exposure: Exposure) -> Ended {
        let mut tally = Tally::new(Instant::now());
        let ended = self.read(started, exposure, &mut tally);
        // The next time a camera ends its picture by itself, this is all there is to go by.
        log::info!("action camera: {}", tally.line(Instant::now()));
        ended
    }

    fn read(&self, started: Started, mut exposure: Exposure, tally: &mut Tally) -> Ended {
        let Started {
            mut control,
            mut picture,
            carried,
            stall,
        } = started;
        let mut splitter = BareRtpSplitter::default();
        let mut joiner = RtpJpegReassembler::new();
        let mut chunk = vec![0u8; 16 * 1024];
        let _ = picture.set_read_timeout(Some(READ_WAIT));
        control.stop_waiting();
        let mut control_up = true;
        let mut asked = Instant::now();
        let mut heard = Instant::now();
        self.take(&mut splitter, &mut joiner, tally, &carried);
        loop {
            if self.taken_back.load(Ordering::Acquire) {
                return TAKEN_BACK.to_string().into();
            }
            if let Some(give) = lock(&self.hand_over).take() {
                // A channel that is gone is not handed over: dropping `give` says so.
                return Ended {
                    why: card::CARD_ENDED_IT.to_string(),
                    handed: control_up.then(|| {
                        control.wait_again();
                        (give, control, picture)
                    }),
                };
            }
            if control_up {
                let now = Instant::now();
                control_up = match control.heard() {
                    Ok(replies) => {
                        tally.heard(&replies, now);
                        exposure.heard(&replies, &mut control, now);
                        // One request at a time: a status is not asked for over another.
                        if asked.elapsed() >= STATUS_EVERY && !exposure.waiting() {
                            asked = now;
                            control.poke()
                        } else {
                            // Nor is a setting before the status has had time to be answered.
                            if asked.elapsed() >= STATUS_ANSWER {
                                exposure.tick(&mut control, now);
                            }
                            true
                        }
                    }
                    Err(()) => false,
                };
                if !control_up {
                    tally.control_closed(Instant::now());
                    log::warn!("action camera: its control channel closed; the picture may follow");
                }
            }
            match picture.read(&mut chunk) {
                Ok(0) => return "The camera ended its live picture.".to_string().into(),
                Ok(n) => {
                    heard = Instant::now();
                    self.take(&mut splitter, &mut joiner, tally, &chunk[..n]);
                }
                Err(e)
                    if matches!(
                        e.kind(),
                        ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted
                    ) =>
                {
                    if heard.elapsed() >= stall {
                        return format!(
                            "The camera has sent no picture for {} seconds.",
                            stall.as_secs()
                        )
                        .into();
                    }
                }
                Err(e) => {
                    return format!("The connection to the camera's picture was lost ({e}).").into()
                }
            }
        }
    }
}

impl CameraBackend for ActionCamBackend {
    fn list(&self) -> Vec<CameraInfo> {
        vec![CameraInfo::new(
            &self.config.name,
            &format!("actioncam://{}:{}", self.config.host, self.config.rtsp_port),
        )]
    }

    fn open(
        &self,
        device: &str,
        _settings: &CaptureSettings,
    ) -> Result<Arc<dyn CameraStream>, SourceError> {
        let mut cfg = self.resolve_target(device);
        let host: Ipv4Addr = cfg.host.parse().map_err(|_| {
            camera_error(device, format!("invalid action camera host {:?}", cfg.host))
        })?;
        let name = if device.is_empty() {
            cfg.name.clone()
        } else {
            device.to_string()
        };
        let camera = { Arc::clone(lock(cameras()).entry(camera_key(&cfg, host)).or_default()) };
        // Said for as long as this asks, and made before the camera's lock so it ends after it:
        // nobody looking finds the camera neither opening nor running in between.
        let _opening = asking::Opening::new(camera_key(&cfg, host));
        // Held while the camera starts, so two askers never make two connections.
        let mut known = lock(&camera);
        if let Some(session) = known.session.take() {
            match session.slot.error() {
                None => {
                    let watcher = watch(&session, name);
                    known.session = Some(session);
                    return Ok(watcher);
                }
                Some(why) => (known.spent, known.away) = (Some(why), false),
            }
        }
        if known.card.load(Ordering::Acquire) {
            let why = known.spent.clone();
            return Err(camera_error(
                device,
                why.unwrap_or_else(|| CARD_IN_USE.into()),
            ));
        }
        // A probe of its address that began before this: the camera answers one client, so it
        // is let finish first. None starts meanwhile, since this is down as opening.
        if !asking::probes_ended(&camera_key(&cfg, host), PROBE_WAIT) {
            return Err(camera_error(device, ACTIONCAM_PROBED));
        }
        cfg.find_adapter()
            .map_err(|why| camera_error(device, why))?;
        if let Some(why) = known.spent.clone() {
            // Its one picture has ended. A camera in that state hangs on every further request
            // for it, so none is made until the camera has been away and come back, which is
            // what restarting it looks like from here. Opening its control port costs nothing.
            let control_addr = SocketAddr::V4(SocketAddrV4::new(host, cfg.gpsocket_port));
            let here = connect(control_addr, cfg.bind_addr).is_ok();
            if !(here && known.away) {
                known.away |= !here;
                return Err(camera_error(device, why));
            }
            log::info!("action camera: it went away and is back; asking for its picture again");
            (known.spent, known.away) = (None, false);
        }
        let started = start(&cfg, host).map_err(|failed| {
            if known.logged.as_deref() != Some(failed.reason.as_str()) {
                log::warn!("action camera: {}", failed.reason);
                known.logged = Some(failed.reason.clone());
            }
            let reason = if failed.spent {
                let told = format!("{} {ACTIONCAM_SPENT_ADVICE}", failed.reason);
                known.spent = Some(told.clone());
                told
            } else {
                failed.reason
            };
            camera_error(device, reason)
        })?;
        let session = Arc::new(Session {
            slot: Slot::default(),
            watchers: AtomicUsize::new(0),
            hand_over: Mutex::new(None),
            called: written(&cfg, host),
            taken_back: AtomicBool::new(false),
        });
        let running = Arc::clone(&session);
        let exposure = Exposure::new(&camera_key(&cfg, host));
        let spawned = std::thread::Builder::new()
            .name("lumap-actioncam".into())
            .spawn(move || {
                let Ended { why, handed } = running.run(started, exposure);
                log::warn!("action camera: {why}");
                running.slot.fail(format!("{why} {ACTIONCAM_SPENT_ADVICE}"));
                // Whoever asked for the channel too late to get it hears so at once.
                drop(lock(&running.hand_over).take());
                if let Some((give, control, picture)) = handed {
                    let _ = give.send(control);
                    drain(picture);
                }
            });
        if let Err(e) = spawned {
            // The connection closed with the thread that never ran, and that was the one.
            let told = format!(
                "lumap could not read the camera's picture ({e}). {ACTIONCAM_SPENT_ADVICE}"
            );
            known.spent = Some(told.clone());
            return Err(camera_error(device, told));
        }
        let watcher = watch(&session, name);
        known.session = Some(session);
        known.logged = None;
        Ok(watcher)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "actioncam_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "actioncam_watch_tests.rs"]
mod watch_tests;
