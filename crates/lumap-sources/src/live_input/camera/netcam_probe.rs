//! Fast, bounded auto-probing engine for Wi-Fi body cameras, dashcams, and IP cameras.
//!
//! Probes an IP/hostname or pasted URL across prioritized stages within a hard `<= 4.0 s` wall-clock
//! budget, stopping on the very first confirmed decodable frame or RTSP video SDP, and always
//! returning a redaction-safe [`ProbeReport`] with actionable diagnostics.
//!
//! A Wi-Fi action camera gives its live picture to one connection each time it is switched on
//! (see [`super::actioncam`]), so the probe never spends it: a camera whose picture lumap shows
//! now is not asked anything; and once a camera's control channel has answered, or
//! an `actioncam://` address was given, nothing more is asked of its stream and control ports
//! than one `OPTIONS`.

#[path = "netcam_probe_report.rs"]
mod report;
#[path = "netcam_probe_rtsp.rs"]
mod rtsp;

use super::actioncam::{self, Life, ACTIONCAM_GPSOCKET_PORT, ACTIONCAM_SIZE};
use super::actioncam_connect;
use super::netcam::{redact_url, CameraCredentials};
use super::netcam_wakeup::{parse_http_url, resolve_socket_addr, split_url};
use lumap_core::project::{strip_url_credentials, WifiCamProtocol};
use report::{
    build_report, check_generalplus, port_role_note, push_unique, run_stage_d_wakeups,
    turned_off_report, zero_open_ports_advice, GeneralplusOutcome, ReportInput,
};
use rtsp::{
    extract_inline_credentials, probe_http_url, probe_rtsp_port_paths, probe_single_rtsp_url,
    scrub_secrets, HttpProbeOutcome, RtspProbeOutcome,
};
use std::io::ErrorKind;
use std::net::Ipv4Addr;
use std::time::{Duration, Instant};

/// Standard camera TCP ports checked in Stage A.
pub const PROBE_PORTS: &[u16] = &[
    80, 443, 554, 1935, 5000, 8000, 8080, 8081, 8192, 8554, 8899, 4747, 50000,
];

/// Open RTSP ports probed in Stage D.
pub const COMMON_RTSP_PORTS: &[u16] = &[554, 5000, 8554, 8080];

/// Open HTTP ports probed in Stage E.
pub const COMMON_HTTP_PORTS: &[u16] = &[80, 8080, 8081, 8192, 4747];

/// Common RTSP paths tried on open RTSP ports in Stage D.
pub const COMMON_RTSP_PATHS: &[&str] = &[
    "/",
    "/live",
    "/liveRTSP/av4",
    "/liveRTSP/av1",
    "/livestream/1",
    "/livestream",
    "/ch0",
    "/ch0_0.h264",
    "/stream1",
    "/stream",
    "/h264",
    "/cam/realmonitor?channel=1&subtype=0",
    "/?action=stream",
];

/// Common HTTP MJPEG and JPEG snapshot endpoints tried in Stage E.
pub const COMMON_HTTP_PATHS: &[&str] = &[
    "/video",
    "/videofeed",
    "/mjpeg",
    "/mjpg/video.mjpg",
    "/?action=stream",
    "/stream",
    "/shot.jpg",
    "/capture",
    "/snapshot.jpg",
    "/cgi-bin/mjpeg",
];

/// Reachability state of a TCP port during Stage A.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PortState {
    /// TCP handshake succeeded.
    Open,
    /// Host actively refused the connection (`ConnectionRefused`).
    Refused,
    /// Connection timed out or was filtered (`TimedOut` / `WouldBlock` / unreachable).
    Filtered,
}

/// Result of checking one TCP port in Stage A.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortCheck {
    /// TCP port number.
    pub port: u16,
    /// Observed reachability state.
    pub state: PortState,
    /// Redaction-safe port role or protocol note.
    pub note: String,
}

/// Single-frame preview captured during a successful probe.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProbePreview {
    /// Decoded RGBA8 pixels (`width * height * 4` bytes).
    pub rgba: Vec<u8>,
    /// Encoded JPEG bytes when the frame originated from JPEG/MJPEG or ffmpeg JPEG snapshot.
    pub jpeg: Option<Vec<u8>>,
    /// Decoded pixel dimensions `(width, height)`.
    pub size: (u32, u32),
}

/// Confirmed working camera stream candidate discovered by [`probe_camera`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProbeCandidate {
    /// Canonical clean stream URL without embedded password.
    pub url: String,
    /// Detected stream protocol.
    pub protocol: WifiCamProtocol,
    /// Optional HTTP CGI wakeup URL required before opening the stream.
    pub wakeup_url: Option<String>,
    /// Pixel `(width, height)` when a frame was decoded or advertised in SDP.
    pub size: Option<(u32, u32)>,
    /// Optional 1-frame preview captured during the probe.
    pub preview: Option<ProbePreview>,
    /// Concise status summary (e.g. `"HTTP MJPEG 640x480"`, `"RTSP 200 OK (1280x720)"`).
    pub summary: String,
}

/// Redaction-safe outcome of [`probe_camera`] including working candidate, auth hints, open
/// ports, and user-copyable diagnostics.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProbeReport {
    /// Target host/IP that was probed.
    pub host: String,
    /// Winning stream candidate, or `None` if no standard stream was confirmed.
    pub working_candidate: Option<ProbeCandidate>,
    /// True if any RTSP or HTTP endpoint returned `401` or `403`.
    pub needs_auth: bool,
    /// Redacted URL(s) that requested authentication.
    pub auth_urls: Vec<String>,
    /// Sorted list of open TCP ports found in Stage A.
    pub open_ports: Vec<u16>,
    /// Per-port Stage A reachability results.
    pub port_checks: Vec<PortCheck>,
    /// Short, redaction-safe outcome lines for every endpoint probed.
    pub tried_endpoints: Vec<String>,
    /// Multi-line redaction-safe diagnostic report suitable for a UI "Copy report" action.
    pub diagnostic_text: String,
    /// Plain-English advice explaining what happened and what the user can do next.
    pub advice: String,
}

impl ProbeReport {
    /// True when probing confirmed a usable stream candidate.
    #[must_use]
    pub fn is_working(&self) -> bool {
        self.working_candidate.is_some()
    }
}

/// Timing and port configuration for [`probe_camera_with_config`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProbeConfig {
    /// Hard wall-clock cap for the entire probe (`<= 4.0 s` default).
    pub total_budget: Duration,
    /// Per-attempt TCP connect timeout (`~450 ms` default).
    pub connect_timeout: Duration,
    /// Read timeout for individual RTSP `OPTIONS` / `DESCRIBE` steps.
    pub rtsp_read_timeout: Duration,
    /// Timeout for Stage D HTTP CGI wakeup checks (`/app/getmediainfo`, Novatek).
    pub wakeup_timeout: Duration,
    /// Whether to attempt a short bounded `ffmpeg` 1-frame JPEG capture on confirmed RTSP streams.
    pub try_ffmpeg_rtsp_preview: bool,
    /// TCP ports scanned in Stage A (defaults to [`PROBE_PORTS`]).
    pub scan_ports: Vec<u16>,
    /// Open RTSP ports probed in Stage D (defaults to [`COMMON_RTSP_PORTS`]).
    pub rtsp_ports: Vec<u16>,
    /// Open HTTP ports probed in Stage E (defaults to [`COMMON_HTTP_PORTS`]).
    pub http_ports: Vec<u16>,
    /// HTTP port used for Stage D CGI wakeups (defaults to `80`).
    pub http_cgi_port: u16,
    /// `(rtsp_port, gpsocket_port)` pair checked in Stage C (defaults to `(8080, 8081)`).
    pub generalplus_ports: (u16, u16),
    /// Whose cameras it looks at, for turning them off (`0`, the system's, by default).
    pub scope: u64,
    /// Asks the address given and no other port of its host: for a password that belongs to
    /// that address alone.
    pub only_this_address: bool,
}

impl Default for ProbeConfig {
    fn default() -> Self {
        Self {
            total_budget: Duration::from_secs(4),
            connect_timeout: Duration::from_millis(450),
            rtsp_read_timeout: Duration::from_millis(450),
            wakeup_timeout: Duration::from_millis(650),
            try_ffmpeg_rtsp_preview: true,
            scan_ports: PROBE_PORTS.to_vec(),
            rtsp_ports: COMMON_RTSP_PORTS.to_vec(),
            http_ports: COMMON_HTTP_PORTS.to_vec(),
            http_cgi_port: 80,
            generalplus_ports: (8080, 8081),
            scope: 0,
            only_this_address: false,
        }
    }
}

#[derive(Debug, Clone)]
enum ExplicitKind {
    Http,
    Rtsp,
    ActionCam,
}

#[derive(Debug, Clone)]
struct ParsedProbeInput {
    host: String,
    explicit_url: Option<(ExplicitKind, String, u16)>,
    explicit_port: Option<u16>,
    inline_creds: Option<CameraCredentials>,
}

/// Probes `target_host_or_url` (an IP, `host:port`, or `rtsp://`/`http://`/`actioncam://` URL)
/// using bounded `<= 4.0 s` stages and returns a redaction-safe [`ProbeReport`].
pub fn probe_camera(
    target_host_or_url: &str,
    bind_addr: Option<Ipv4Addr>,
    creds: Option<&CameraCredentials>,
    on_step: impl FnMut(&str),
) -> ProbeReport {
    probe_camera_with_config(
        target_host_or_url,
        bind_addr,
        creds,
        &ProbeConfig::default(),
        on_step,
    )
}

fn quick_error_report(
    host: String,
    bind_addr: Option<Ipv4Addr>,
    creds: Option<&CameraCredentials>,
    port_checks: Vec<PortCheck>,
    tried: Vec<String>,
    advice: String,
) -> ProbeReport {
    build_report(ReportInput {
        host,
        bind_addr,
        creds,
        working: None,
        needs_auth: false,
        auth_urls: Vec::new(),
        port_checks,
        tried,
        override_advice: Some(advice),
    })
}

/// [`probe_camera`] with an explicit [`ProbeConfig`] (for tests or custom budgets).
///
/// A probe looks at cameras like any open does: while the cameras of `config.scope` are
/// turned off in lumap it asks nothing, and turned off while it runs, it asks nothing more
/// from the next stage on and gives back no picture and no stream, only that they are off.
pub fn probe_camera_with_config(
    target_host_or_url: &str,
    bind_addr: Option<Ipv4Addr>,
    creds: Option<&CameraCredentials>,
    config: &ProbeConfig,
    mut on_step: impl FnMut(&str),
) -> ProbeReport {
    let turned_off = || turned_off_report(redact_url(target_host_or_url), bind_addr, creds);
    let Some(turn) = super::power::begin(config.scope) else {
        return turned_off();
    };
    let off = || !super::power::still_on(turn);
    let parsed = match parse_probe_input(target_host_or_url) {
        Ok(p) => p,
        Err(why) => {
            let clean = scrub_secrets(&why, creds);
            return quick_error_report(
                redact_url(target_host_or_url),
                bind_addr,
                creds,
                Vec::new(),
                vec![clean.clone()],
                clean,
            );
        }
    };

    let effective_creds = creds.cloned().or(parsed.inline_creds.clone());
    let creds_ref = effective_creds.as_ref();
    // Held to the end: lumap does not start asking an action camera here for its picture
    // while this probe may be talking to it.
    let _probing = match held_action_camera(&parsed, bind_addr, creds_ref, config) {
        Ok(probing) => probing,
        Err(report) => return *report,
    };
    let deadline = Instant::now() + config.total_budget;

    on_step(&format!("Scanning ports on {}", parsed.host));
    if off() {
        return turned_off();
    }
    let (port_checks, open_ports) = match stage_a(&parsed, bind_addr, creds_ref, config) {
        Ok(found) => found,
        Err(report) => return *report,
    };

    let mut tried = Vec::new();
    let mut auth_urls = Vec::new();
    let mut needs_auth = false;
    let mut working = parsed.explicit_url.as_ref().and_then(|(kind, url, port)| {
        on_step(&format!("Checking {}", redact_url(url)));
        if off() {
            return None;
        }
        run_stage_b(
            kind,
            url,
            &parsed.host,
            *port,
            bind_addr,
            creds_ref,
            config,
            deadline,
            &mut tried,
            &mut needs_auth,
            &mut auth_urls,
        )
    });
    let action_camera = matches!(parsed.explicit_url, Some((ExplicitKind::ActionCam, _, _)));
    if action_camera && working.is_none() {
        // Asked for as an action camera: its other ports are not tried, because a request on
        // the wrong one could be the one connection it answers.
        tried.push(ACTION_CAMERA_LEFT.to_string());
    }
    let elsewhere = !action_camera && !config.only_this_address;
    if working.is_none() && !needs_auth && elsewhere && !off() {
        working = probe_stages_cde(
            &parsed.host,
            &open_ports,
            bind_addr,
            creds_ref,
            config,
            (deadline, turn),
            &mut tried,
            &mut needs_auth,
            &mut auth_urls,
            &mut on_step,
        );
    }
    if off() {
        return turned_off();
    }
    build_report(ReportInput {
        host: parsed.host,
        bind_addr,
        creds: creds_ref,
        working,
        needs_auth,
        auth_urls,
        port_checks,
        tried,
        override_advice: None,
    })
}

/// Stage A: which ports are open, or the report for a host with none (or none it could scan).
fn stage_a(
    parsed: &ParsedProbeInput,
    bind_addr: Option<Ipv4Addr>,
    creds: Option<&CameraCredentials>,
    config: &ProbeConfig,
) -> Result<(Vec<PortCheck>, Vec<u16>), Box<ProbeReport>> {
    let host = parsed.host.clone();
    let port_checks = scan_ports(
        &parsed.host,
        &config.scan_ports,
        parsed.explicit_port,
        bind_addr,
        config.connect_timeout.min(config.total_budget),
    )
    .map_err(|err| {
        let clean = scrub_secrets(&err, creds);
        let tried = vec![clean.clone()];
        Box::new(quick_error_report(
            host.clone(),
            bind_addr,
            creds,
            Vec::new(),
            tried,
            clean,
        ))
    })?;
    let open_ports: Vec<u16> = port_checks
        .iter()
        .filter(|p| p.state == PortState::Open)
        .map(|p| p.port)
        .collect();
    if open_ports.is_empty() {
        let advice = zero_open_ports_advice(&host, &port_checks);
        return Err(Box::new(quick_error_report(
            host,
            bind_addr,
            creds,
            port_checks,
            Vec::new(),
            advice,
        )));
    }
    Ok((port_checks, open_ports))
}

/// Said when an action camera is not probed beyond its control channel and one `OPTIONS`.
const ACTION_CAMERA_LEFT: &str = "Action camera: its other ports were not tried, so that its \
    one live picture is not spent";
/// Said of an action camera whose picture lumap shows now.
pub const ACTION_CAMERA_RUNNING: &str = "lumap is showing this action camera's live picture \
    now, so it was not asked again: it gives its picture once each time it is switched on";

/// Said of an action camera lumap is asking for its picture at this moment.
pub const ACTION_CAMERA_OPENING: &str = "lumap is opening this action camera's live picture \
    now, so it was not asked anything: it answers one app at a time and gives its picture once \
    each time it is switched on. Try again in a few seconds";

/// The report for an action camera whose one picture lumap shows now, or is asking for now,
/// without a single connection to it; for any other address, the probe put down as probing, so
/// lumap does not start asking an action camera there until it is done. The probe would
/// otherwise ask it on the very ports its picture runs on.
fn held_action_camera(
    parsed: &ParsedProbeInput,
    bind_addr: Option<Ipv4Addr>,
    creds: Option<&CameraCredentials>,
    config: &ProbeConfig,
) -> Result<actioncam::Probing, Box<ProbeReport>> {
    let (rtsp_port, gpsocket_port) = match &parsed.explicit_url {
        Some((ExplicitKind::ActionCam, _, port)) => (*port, ACTIONCAM_GPSOCKET_PORT),
        Some((_, _, port)) => (*port, config.generalplus_ports.1),
        None => (
            parsed.explicit_port.unwrap_or(config.generalplus_ports.0),
            config.generalplus_ports.1,
        ),
    };
    let bind = bind_addr
        .map(|ip| format!("&bind={ip}"))
        .unwrap_or_default();
    let key = format!(
        "actioncam://{}:{rtsp_port}?gpsocket={gpsocket_port}{bind}",
        parsed.host
    );
    // A picture that ended is left to the probe: there is nothing left to spend, and the
    // camera may have been switched off and on again since.
    // Asked while lumap opens it, the camera might give its one picture to the probe's
    // connection, or hang, and lumap's own start then fails: the camera is spent until somebody
    // power-cycles it. Looking for an opener and putting the probe down happen together.
    let said = match actioncam::start_probe(&key) {
        None => ACTION_CAMERA_OPENING,
        Some(_) if actioncam::life(&key) == Life::Running => ACTION_CAMERA_RUNNING,
        Some(probing) => return Ok(probing),
    };
    let url = format!("rtsp://{}:{rtsp_port}/?action=stream", parsed.host);
    Err(Box::new(build_report(ReportInput {
        host: parsed.host.clone(),
        bind_addr,
        creds,
        working: Some(ProbeCandidate {
            url,
            protocol: WifiCamProtocol::Generalplus,
            wakeup_url: None,
            size: Some(ACTIONCAM_SIZE),
            preview: None,
            summary: said.to_string(),
        }),
        needs_auth: false,
        auth_urls: Vec::new(),
        port_checks: Vec::new(),
        tried: vec![format!("{rtsp_port}/ACTIONCAM: {said}")],
        override_advice: Some(format!("{said}.")),
    })))
}

#[allow(clippy::too_many_arguments)]
fn probe_stages_cde(
    host: &str,
    open_ports: &[u16],
    bind_addr: Option<Ipv4Addr>,
    creds: Option<&CameraCredentials>,
    config: &ProbeConfig,
    (deadline, turn): (Instant, super::power::Turn),
    tried: &mut Vec<String>,
    needs_auth: &mut bool,
    auth_urls: &mut Vec<String>,
    on_step: &mut dyn FnMut(&str),
) -> Option<ProbeCandidate> {
    // Stage C: Generalplus 8081 + 8080 non-destructive check.
    let (gp_rtsp_port, gp_ctrl_port) = config.generalplus_ports;
    let mut gpsocket_confirmed = false;
    if open_ports.contains(&gp_ctrl_port)
        && open_ports.contains(&gp_rtsp_port)
        && Instant::now() < deadline
    {
        on_step(&format!(
            "Checking Generalplus control on {host}:{gp_ctrl_port}"
        ));
        match check_generalplus(
            host,
            gp_rtsp_port,
            gp_ctrl_port,
            bind_addr,
            creds,
            config,
            deadline,
            tried,
        ) {
            GeneralplusOutcome::Ready(candidate) => return Some(candidate),
            GeneralplusOutcome::ControlOnly => gpsocket_confirmed = true,
            GeneralplusOutcome::NotGeneralplus => {}
        }
    }
    // Its control channel answered: an action camera, whose stream goes to one connection each
    // time it is switched on. Neither that port nor the stream's is asked anything more: a
    // DESCRIBE or a one-picture capture there could be that connection.
    let guarded: Vec<u16> = if gpsocket_confirmed {
        tried.push(ACTION_CAMERA_LEFT.to_string());
        vec![gp_rtsp_port, gp_ctrl_port]
    } else {
        Vec::new()
    };
    let open: Vec<u16> = open_ports
        .iter()
        .copied()
        .filter(|p| !guarded.contains(p))
        .collect();
    let open_ports = open.as_slice();

    // Turned off in lumap since the probe began: no stage asks the camera anything more.
    if !super::power::still_on(turn) {
        return None;
    }
    // Stage D: Bodycam / Dashcam HTTP CGI wakeups + RTSP path discovery.
    if let Some(candidate) = run_stage_d_all(
        host, open_ports, bind_addr, creds, config, deadline, tried, needs_auth, auth_urls, on_step,
    ) {
        return Some(candidate);
    }

    // Stage E: HTTP MJPEG & JPEG snapshot endpoints.
    for &port in &config.http_ports {
        if !open_ports.contains(&port) {
            continue;
        }
        if Instant::now() >= deadline || !super::power::still_on(turn) {
            break;
        }
        if let Some(candidate) = probe_http_port_paths(
            host, port, bind_addr, creds, config, deadline, tried, needs_auth, auth_urls, on_step,
        ) {
            return Some(candidate);
        }
    }
    None
}

#[allow(clippy::too_many_arguments)]
fn run_stage_d_all(
    host: &str,
    open_ports: &[u16],
    bind_addr: Option<Ipv4Addr>,
    creds: Option<&CameraCredentials>,
    config: &ProbeConfig,
    deadline: Instant,
    tried: &mut Vec<String>,
    needs_auth: &mut bool,
    auth_urls: &mut Vec<String>,
    on_step: &mut dyn FnMut(&str),
) -> Option<ProbeCandidate> {
    let mut wakeup_url: Option<String> = None;
    let mut protocol_hint: Option<WifiCamProtocol> = None;
    let mut prefer_port_5000 = false;

    if open_ports.contains(&config.http_cgi_port) && Instant::now() < deadline {
        if let Some(early) = run_stage_d_wakeups(
            host,
            config.http_cgi_port,
            bind_addr,
            creds,
            config,
            deadline,
            tried,
            needs_auth,
            auth_urls,
            &mut wakeup_url,
            &mut protocol_hint,
            &mut prefer_port_5000,
            on_step,
        ) {
            return Some(early);
        }
    }

    for port in ordered_rtsp_ports(open_ports, &config.rtsp_ports, prefer_port_5000) {
        if Instant::now() >= deadline {
            break;
        }
        match probe_rtsp_port_paths(
            host, port, bind_addr, creds, config, deadline, tried, on_step,
        ) {
            RtspProbeOutcome::Working {
                url,
                size,
                preview,
                summary,
            } => {
                return Some(ProbeCandidate {
                    url,
                    protocol: protocol_hint.unwrap_or(WifiCamProtocol::Rtsp),
                    wakeup_url,
                    size,
                    preview,
                    summary,
                });
            }
            RtspProbeOutcome::NeedsAuth { url } => {
                *needs_auth = true;
                push_unique(auth_urls, url);
            }
            RtspProbeOutcome::NotFound | RtspProbeOutcome::FatalPortError => {}
        }
    }
    None
}

fn parse_probe_input(raw: &str) -> Result<ParsedProbeInput, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Enter a camera IP address or stream URL to probe".into());
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("wificam://") {
        let target = super::netcam::parse_target(trimmed)?;
        return parse_probe_input(&target.url);
    }
    if lower.starts_with("http://") || lower.starts_with("https://") {
        split_url(trimmed)?;
        let inline_creds = extract_inline_credentials(trimmed);
        let clean = strip_url_credentials(trimmed);
        let parsed = parse_http_url(&clean)?;
        return Ok(ParsedProbeInput {
            host: parsed.host,
            explicit_url: Some((ExplicitKind::Http, clean, parsed.port)),
            explicit_port: Some(parsed.port),
            inline_creds,
        });
    }
    if lower.starts_with("rtsp://") {
        split_url(trimmed)?;
        let inline_creds = extract_inline_credentials(trimmed);
        let clean = strip_url_credentials(trimmed);
        let (host, port) = parse_authority_host_port(&clean, 554)?;
        return Ok(ParsedProbeInput {
            host,
            explicit_url: Some((ExplicitKind::Rtsp, clean, port)),
            explicit_port: Some(port),
            inline_creds,
        });
    }
    if lower.starts_with("actioncam://") {
        let clean = strip_url_credentials(trimmed);
        let (host, port) = parse_authority_host_port(&clean, 8080)?;
        return Ok(ParsedProbeInput {
            host,
            explicit_url: Some((ExplicitKind::ActionCam, clean, port)),
            explicit_port: Some(port),
            inline_creds: None,
        });
    }
    let (host, port) = split_bare_host_port(trimmed)?;
    Ok(ParsedProbeInput {
        host,
        explicit_url: None,
        explicit_port: port,
        inline_creds: None,
    })
}

pub(super) fn parse_authority_host_port(
    url: &str,
    default_port: u16,
) -> Result<(String, u16), String> {
    // The one camera URL parser: the host probed is the host every other reader sees.
    let parts = split_url(url).map_err(|e| format!("{e}: {}", redact_url(url)))?;
    Ok((parts.host, parts.port.unwrap_or(default_port)))
}

fn split_bare_host_port(raw: &str) -> Result<(String, Option<u16>), String> {
    let trimmed = raw.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return Err("missing camera host".into());
    }
    if let Some(bracketed) = trimmed.strip_prefix('[') {
        let (host, tail) = bracketed
            .split_once(']')
            .ok_or_else(|| "unclosed IPv6 host bracket".to_string())?;
        let port = if let Some(p) = tail.strip_prefix(':') {
            Some(
                p.parse::<u16>()
                    .map_err(|_| format!("invalid port {p:?}"))?,
            )
        } else {
            None
        };
        return Ok((host.to_string(), port));
    }
    if let Some((host, p)) = trimmed.rsplit_once(':') {
        let port = p
            .parse::<u16>()
            .map_err(|_| format!("invalid port {p:?}"))?;
        if host.trim().is_empty() {
            return Err("missing camera host".into());
        }
        return Ok((host.trim().to_string(), Some(port)));
    }
    Ok((trimmed.to_string(), None))
}

fn scan_ports(
    host: &str,
    base_ports: &[u16],
    explicit_port: Option<u16>,
    bind_addr: Option<Ipv4Addr>,
    connect_timeout: Duration,
) -> Result<Vec<PortCheck>, String> {
    let mut ports: Vec<u16> = if base_ports.is_empty() {
        PROBE_PORTS.to_vec()
    } else {
        base_ports.to_vec()
    };
    if let Some(p) = explicit_port.filter(|p| !ports.contains(p)) {
        ports.push(p);
    }
    let base_addr = resolve_socket_addr(host, ports[0], bind_addr.is_some())?;
    let ip = base_addr.ip();

    let handles: Vec<_> = ports
        .iter()
        .map(|&port| {
            let target = std::net::SocketAddr::new(ip, port);
            std::thread::Builder::new()
                .name(format!("lumap-probe-{port}"))
                .spawn(move || check_one_port(target, port, bind_addr, connect_timeout))
                .ok()
        })
        .collect();

    let mut checks = Vec::with_capacity(ports.len());
    for (idx, handle) in handles.into_iter().enumerate() {
        let port = ports[idx];
        match handle.and_then(|h| h.join().ok()) {
            Some(check) => checks.push(check),
            None => checks.push(check_one_port(
                std::net::SocketAddr::new(ip, port),
                port,
                bind_addr,
                connect_timeout,
            )),
        }
    }
    Ok(checks)
}

fn check_one_port(
    addr: std::net::SocketAddr,
    port: u16,
    bind_addr: Option<Ipv4Addr>,
    timeout: Duration,
) -> PortCheck {
    let state = match actioncam_connect::connect(addr, bind_addr, timeout) {
        Ok(stream) => {
            drop(stream);
            PortState::Open
        }
        Err(e) if e.kind() == ErrorKind::ConnectionRefused => PortState::Refused,
        Err(_) => PortState::Filtered,
    };
    PortCheck {
        port,
        state,
        note: port_role_note(port).to_string(),
    }
}

#[allow(clippy::too_many_arguments)]
fn run_stage_b(
    kind: &ExplicitKind,
    explicit_url: &str,
    host: &str,
    port: u16,
    bind_addr: Option<Ipv4Addr>,
    creds: Option<&CameraCredentials>,
    config: &ProbeConfig,
    deadline: Instant,
    tried: &mut Vec<String>,
    needs_auth: &mut bool,
    auth_urls: &mut Vec<String>,
) -> Option<ProbeCandidate> {
    match kind {
        ExplicitKind::Http => match probe_http_url(
            explicit_url,
            bind_addr,
            creds,
            config.connect_timeout,
            deadline,
        ) {
            HttpProbeOutcome::Working {
                url,
                protocol,
                preview,
                summary,
            } => {
                tried.push(format!("{port}/HTTP {}: {summary}", url_path(&url)));
                return Some(ProbeCandidate {
                    url,
                    protocol,
                    wakeup_url: None,
                    size: Some(preview.size),
                    preview: Some(preview),
                    summary,
                });
            }
            HttpProbeOutcome::NeedsAuth { url, status } => {
                *needs_auth = true;
                tried.push(format!(
                    "{port}/HTTP {}: {status} auth required",
                    url_path(&url)
                ));
                push_unique(auth_urls, url);
            }
            HttpProbeOutcome::NotVideo(msg) | HttpProbeOutcome::FatalPortError(msg) => {
                tried.push(format!(
                    "{port}/HTTP {}: {}",
                    url_path(explicit_url),
                    scrub_secrets(&msg, creds)
                ));
            }
        },
        ExplicitKind::Rtsp => match probe_single_rtsp_url(
            explicit_url,
            host,
            port,
            bind_addr,
            creds,
            config,
            deadline,
            tried,
        ) {
            RtspProbeOutcome::Working {
                url,
                size,
                preview,
                summary,
            } => {
                return Some(ProbeCandidate {
                    url,
                    protocol: WifiCamProtocol::Rtsp,
                    wakeup_url: None,
                    size,
                    preview,
                    summary,
                });
            }
            RtspProbeOutcome::NeedsAuth { url } => {
                *needs_auth = true;
                push_unique(auth_urls, url);
            }
            RtspProbeOutcome::NotFound | RtspProbeOutcome::FatalPortError => {}
        },
        ExplicitKind::ActionCam => {
            if let GeneralplusOutcome::Ready(c) =
                check_generalplus(host, port, 8081, bind_addr, creds, config, deadline, tried)
            {
                return Some(c);
            }
        }
    }
    None
}

fn ordered_rtsp_ports(
    open_ports: &[u16],
    configured_ports: &[u16],
    prefer_port_5000: bool,
) -> Vec<u16> {
    let mut ports: Vec<u16> = configured_ports
        .iter()
        .copied()
        .filter(|p| open_ports.contains(p))
        .collect();
    if prefer_port_5000 {
        if let Some(pos) = ports.iter().position(|&p| p == 5000) {
            let p = ports.remove(pos);
            ports.insert(0, p);
        }
    }
    ports
}

#[allow(clippy::too_many_arguments)]
fn probe_http_port_paths(
    host: &str,
    port: u16,
    bind_addr: Option<Ipv4Addr>,
    creds: Option<&CameraCredentials>,
    config: &ProbeConfig,
    deadline: Instant,
    tried: &mut Vec<String>,
    needs_auth: &mut bool,
    auth_urls: &mut Vec<String>,
    on_step: &mut dyn FnMut(&str),
) -> Option<ProbeCandidate> {
    for path in COMMON_HTTP_PATHS {
        if Instant::now() >= deadline {
            break;
        }
        let url = if port == 80 {
            format!("http://{host}{path}")
        } else {
            format!("http://{host}:{port}{path}")
        };
        on_step(&format!("Probing {port}/HTTP {path}"));
        match probe_http_url(&url, bind_addr, creds, config.connect_timeout, deadline) {
            HttpProbeOutcome::Working {
                url,
                protocol,
                preview,
                summary,
            } => {
                tried.push(format!("{port}/HTTP {path}: {summary}"));
                return Some(ProbeCandidate {
                    url,
                    protocol,
                    wakeup_url: None,
                    size: Some(preview.size),
                    preview: Some(preview),
                    summary,
                });
            }
            HttpProbeOutcome::NeedsAuth { url, status } => {
                *needs_auth = true;
                tried.push(format!("{port}/HTTP {path}: {status} auth required"));
                push_unique(auth_urls, url);
                break;
            }
            HttpProbeOutcome::NotVideo(msg) => {
                tried.push(format!(
                    "{port}/HTTP {path}: {}",
                    scrub_secrets(&msg, creds)
                ));
            }
            HttpProbeOutcome::FatalPortError(msg) => {
                tried.push(format!(
                    "{port}/HTTP {path}: {}",
                    scrub_secrets(&msg, creds)
                ));
                break;
            }
        }
    }
    None
}

fn url_path(url: &str) -> &str {
    url.split_once("://")
        .and_then(|(_, rest)| rest.find('/').map(|i| &rest[i..]))
        .unwrap_or("/")
}

#[cfg(test)]
#[path = "netcam_probe_tests.rs"]
mod tests;
