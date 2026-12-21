//! Stage C/D helpers (Generalplus non-destructive check, Viidure/Novatek CGI wakeups) and
//! redaction-safe [`super::ProbeReport`] builder.

use super::super::actioncam::{ACTIONCAM_SIZE, GP_GET_DEVICE_STATUS};
use super::super::actioncam_connect;
use super::super::actioncam_wire::{build_gpsocket_request, parse_gpsocket_reply, GpAnswer};
use super::super::netcam::{redact_url, CameraCredentials};
use super::super::netcam_wakeup::{
    resolve_socket_addr, run_wakeup, CameraOrigin, NOVATEK_RTSP_ENABLE_PATH, VIIDURE_MEDIAINFO_PATH,
};
use super::rtsp::{
    check_rtsp_options, probe_single_rtsp_url, scrub_secrets, short_io_note, RtspProbeOutcome,
};
use super::{
    parse_authority_host_port, PortCheck, PortState, ProbeCandidate, ProbeConfig, ProbeReport,
};
use lumap_core::project::{strip_url_credentials, WifiCamProtocol};
use std::fmt::Write as _;
use std::io::{ErrorKind, Read, Write};
use std::net::{Ipv4Addr, SocketAddr};
use std::time::{Duration, Instant};

pub(super) enum GeneralplusOutcome {
    Ready(ProbeCandidate),
    ControlOnly,
    NotGeneralplus,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn check_generalplus(
    host: &str,
    rtsp_port: u16,
    gpsocket_port: u16,
    bind_addr: Option<Ipv4Addr>,
    creds: Option<&CameraCredentials>,
    config: &ProbeConfig,
    deadline: Instant,
    tried: &mut Vec<String>,
) -> GeneralplusOutcome {
    let rtsp_url = format!("rtsp://{host}:{rtsp_port}/?action=stream");
    let rem = deadline.saturating_duration_since(Instant::now());
    if rem.is_zero() {
        return GeneralplusOutcome::NotGeneralplus;
    }

    let rtsp_ok = match resolve_socket_addr(host, rtsp_port, bind_addr.is_some()) {
        Ok(addr) => match check_rtsp_options(
            addr,
            &rtsp_url,
            bind_addr,
            creds,
            config.rtsp_read_timeout.min(rem),
        ) {
            Ok(status) => {
                tried.push(format!(
                    "{rtsp_port}/RTSP /?action=stream: OPTIONS {status}"
                ));
                status == 200
            }
            Err(e) => {
                tried.push(format!("{rtsp_port}/RTSP /?action=stream: {e}"));
                false
            }
        },
        Err(_) => false,
    };

    let gp_rem = deadline.saturating_duration_since(Instant::now());
    if gp_rem.is_zero() {
        return GeneralplusOutcome::NotGeneralplus;
    }
    let gp_ok = match resolve_socket_addr(host, gpsocket_port, bind_addr.is_some())
        .and_then(|addr| probe_gpsocket_status(addr, bind_addr, config.connect_timeout.min(gp_rem)))
    {
        Ok(note) => {
            tried.push(format!("{gpsocket_port}/GPSOCKET: {note}"));
            true
        }
        Err(note) => {
            tried.push(format!("{gpsocket_port}/GPSOCKET: {note}"));
            false
        }
    };

    if gp_ok && rtsp_ok {
        return GeneralplusOutcome::Ready(ProbeCandidate {
            url: rtsp_url,
            protocol: WifiCamProtocol::Generalplus,
            wakeup_url: None,
            size: Some(ACTIONCAM_SIZE),
            preview: None,
            summary: "Generalplus GPSOCKET + RTSP ready".into(),
        });
    }
    if gp_ok {
        GeneralplusOutcome::ControlOnly
    } else {
        GeneralplusOutcome::NotGeneralplus
    }
}

/// Non-destructively sends `GP_GET_DEVICE_STATUS` (`0x0001`) on TCP `8081` without sending
/// `GP_RESTART_STREAMING` or consuming the camera's one-shot RTSP stream.
fn probe_gpsocket_status(
    addr: SocketAddr,
    bind_addr: Option<Ipv4Addr>,
    timeout: Duration,
) -> Result<String, String> {
    let mut stream =
        actioncam_connect::connect(addr, bind_addr, timeout).map_err(|e| short_io_note(&e))?;
    let _ = stream.set_nodelay(true);
    let _ = stream.set_write_timeout(Some(timeout));
    let _ = stream.set_read_timeout(Some(timeout));
    let req = build_gpsocket_request(GP_GET_DEVICE_STATUS, &[]);
    stream
        .write_all(&req)
        .map_err(|e| format!("write failed: {e}"))?;

    let mut buf = Vec::with_capacity(64);
    let mut tmp = [0u8; 256];
    let until = Instant::now() + timeout;
    loop {
        if let Some((reply, _)) = parse_gpsocket_reply(&buf)? {
            return match reply.answer {
                GpAnswer::Ack(_) => Ok("200 Ack (status ready)".into()),
                GpAnswer::Nak(code) => Ok(format!("Nak ({code})")),
            };
        }
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err("timeout (busy or non-GPSOCKET)".into());
        }
        let _ = stream.set_read_timeout(Some(left.min(Duration::from_millis(150))));
        match stream.read(&mut tmp) {
            Ok(0) => return Err("closed before GPSOCKET reply".into()),
            Ok(n) => buf.extend_from_slice(&tmp[..n]),
            Err(e)
                if matches!(
                    e.kind(),
                    ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted
                ) => {}
            Err(e) => return Err(short_io_note(&e)),
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn run_stage_d_wakeups(
    host: &str,
    cgi_port: u16,
    bind_addr: Option<Ipv4Addr>,
    creds: Option<&CameraCredentials>,
    config: &ProbeConfig,
    deadline: Instant,
    tried: &mut Vec<String>,
    needs_auth: &mut bool,
    auth_urls: &mut Vec<String>,
    wakeup_url: &mut Option<String>,
    protocol_hint: &mut Option<WifiCamProtocol>,
    prefer_port_5000: &mut bool,
    on_step: &mut dyn FnMut(&str),
) -> Option<ProbeCandidate> {
    let auth_pair = creds.map(|c| (c.username.as_str(), c.password.as_str()));
    let http_base = if cgi_port == 80 {
        format!("http://{host}")
    } else {
        format!("http://{host}:{cgi_port}")
    };

    // 1. Viidure / Roadcam / ZC_M11 mediainfo check.
    let viidure_url = format!("{http_base}{VIIDURE_MEDIAINFO_PATH}");
    on_step(&format!("Checking bodycam info on {host}"));
    if let Some(cand) = try_cgi_wakeup(
        &viidure_url,
        VIIDURE_MEDIAINFO_PATH,
        WifiCamProtocol::ViidureRtsp,
        cgi_port,
        host,
        bind_addr,
        auth_pair,
        creds,
        config,
        deadline,
        tried,
        needs_auth,
        auth_urls,
        wakeup_url,
        protocol_hint,
        prefer_port_5000,
    ) {
        return Some(cand);
    }

    // 2. Novatek RTSP enable check.
    let novatek_url = format!("{http_base}{NOVATEK_RTSP_ENABLE_PATH}");
    if let Some(cand) = try_cgi_wakeup(
        &novatek_url,
        NOVATEK_RTSP_ENABLE_PATH,
        WifiCamProtocol::NovatekRtsp,
        cgi_port,
        host,
        bind_addr,
        auth_pair,
        creds,
        config,
        deadline,
        tried,
        needs_auth,
        auth_urls,
        wakeup_url,
        protocol_hint,
        prefer_port_5000,
    ) {
        return Some(cand);
    }

    // 3. HiSilicon read-only status check.
    let hisi_url = format!("{http_base}/cgi-bin/hi3510/param.cgi");
    let rem = deadline.saturating_duration_since(Instant::now());
    if !rem.is_zero() {
        if let Ok(outcome) = run_wakeup(
            &hisi_url,
            bind_addr,
            auth_pair,
            config.wakeup_timeout.min(rem),
        ) {
            tried.push(format!(
                "{cgi_port}/HTTP /cgi-bin/hi3510/param.cgi: {}",
                outcome.note
            ));
            if matches!(outcome.status, Some(401 | 403)) {
                *needs_auth = true;
                push_unique(auth_urls, hisi_url);
            }
        }
    }

    None
}

#[allow(clippy::too_many_arguments)]
fn try_cgi_wakeup(
    cgi_url: &str,
    path_label: &str,
    proto: WifiCamProtocol,
    cgi_port: u16,
    host: &str,
    bind_addr: Option<Ipv4Addr>,
    auth_pair: Option<(&str, &str)>,
    creds: Option<&CameraCredentials>,
    config: &ProbeConfig,
    deadline: Instant,
    tried: &mut Vec<String>,
    needs_auth: &mut bool,
    auth_urls: &mut Vec<String>,
    wakeup_url: &mut Option<String>,
    protocol_hint: &mut Option<WifiCamProtocol>,
    prefer_port_5000: &mut bool,
) -> Option<ProbeCandidate> {
    let rem = deadline.saturating_duration_since(Instant::now());
    if rem.is_zero() {
        return None;
    }
    match run_wakeup(
        cgi_url,
        bind_addr,
        auth_pair,
        config.wakeup_timeout.min(rem),
    ) {
        Ok(outcome) => {
            tried.push(format!("{cgi_port}/HTTP {path_label}: {}", outcome.note));
            if matches!(outcome.status, Some(401 | 403)) {
                *needs_auth = true;
                push_unique(auth_urls, cgi_url.to_string());
                return None;
            }
            let matched = match proto {
                WifiCamProtocol::ViidureRtsp => {
                    if outcome.status == Some(200) {
                        *prefer_port_5000 = true;
                        true
                    } else {
                        false
                    }
                }
                WifiCamProtocol::NovatekRtsp => {
                    outcome.note.contains("CGI status") || outcome.discovered_rtsp_url.is_some()
                }
                _ => false,
            };
            if matched && wakeup_url.is_none() {
                *wakeup_url = Some(cgi_url.to_string());
                *protocol_hint = Some(proto);
            }
            let announced = outcome.discovered_rtsp_url.filter(|u| {
                let ours = CameraOrigin::of(cgi_url).is_some_and(|c| c.same_host(u));
                if !ours {
                    tried.push(format!(
                        "{cgi_port}/HTTP {path_label}: named a stream on another host; ignored"
                    ));
                }
                ours
            });
            if let Some(rtsp_url) = announced {
                let clean_rtsp = strip_url_credentials(&rtsp_url);
                let rtsp_port = parse_authority_host_port(&clean_rtsp, 554).map_or(554, |(_, p)| p);
                if let RtspProbeOutcome::Working {
                    url,
                    size,
                    preview,
                    summary,
                } = probe_single_rtsp_url(
                    &clean_rtsp,
                    host,
                    rtsp_port,
                    bind_addr,
                    creds,
                    config,
                    deadline,
                    tried,
                ) {
                    return Some(ProbeCandidate {
                        url,
                        protocol: proto,
                        wakeup_url: Some(cgi_url.to_string()),
                        size,
                        preview,
                        summary,
                    });
                }
            }
        }
        Err(e) => tried.push(format!(
            "{cgi_port}/HTTP {path_label}: {}",
            scrub_secrets(&e, creds)
        )),
    }
    None
}

pub(super) fn push_unique(list: &mut Vec<String>, item: String) {
    if !list.contains(&item) {
        list.push(item);
    }
}

pub(super) fn port_role_note(port: u16) -> &'static str {
    match port {
        80 => "HTTP / CGI",
        443 => "HTTPS",
        554 => "RTSP",
        1935 => "RTMP",
        5000 => "RTSP (Viidure / bodycam)",
        8000 => "SDK / HTTP",
        8080 => "HTTP / RTSP (ActionCam)",
        8081 => "GPSOCKET (ActionCam) / HTTP",
        8192 => "HTTP / MJPEG",
        8554 => "RTSP (alt)",
        8899 => "likely proprietary UDP/P2P app protocol",
        4747 => "DroidCam HTTP",
        50000 => "RTSP / camera control",
        _ => "custom camera port",
    }
}

pub(super) struct ReportInput<'a> {
    pub host: String,
    pub bind_addr: Option<Ipv4Addr>,
    pub creds: Option<&'a CameraCredentials>,
    pub working: Option<ProbeCandidate>,
    pub needs_auth: bool,
    pub auth_urls: Vec<String>,
    pub port_checks: Vec<PortCheck>,
    pub tried: Vec<String>,
    pub override_advice: Option<String>,
}

/// What a probe says while cameras are turned off in lumap.
const TURNED_OFF_ADVICE: &str = "Cameras are turned off in lumap, so this camera was not tried. \
    Turn the cameras on and try again.";

/// The report of a probe of `host` while cameras are turned off, or that they were turned off
/// during: nothing it found is given back, no picture above all.
pub(super) fn turned_off_report(
    host: String,
    bind_addr: Option<Ipv4Addr>,
    creds: Option<&CameraCredentials>,
) -> ProbeReport {
    build_report(ReportInput {
        host,
        bind_addr,
        creds,
        working: None,
        needs_auth: false,
        auth_urls: Vec::new(),
        port_checks: Vec::new(),
        tried: vec![super::super::TURNED_OFF.to_string()],
        override_advice: Some(TURNED_OFF_ADVICE.to_string()),
    })
}

pub(super) fn zero_open_ports_advice(host: &str, checks: &[PortCheck]) -> String {
    let any_refused = checks.iter().any(|c| c.state == PortState::Refused);
    let any_filtered = checks.iter().any(|c| c.state == PortState::Filtered);
    let detail = match (any_refused, any_filtered) {
        (true, false) => "refused",
        (false, true) => "ignored",
        _ => "refused/ignored",
    };
    format!(
        "Connected to hotspot, but gateway {host} {detail} all common camera ports -- check firewall or gateway IP"
    )
}

pub(super) fn build_report(input: ReportInput<'_>) -> ProbeReport {
    let open_ports: Vec<u16> = input
        .port_checks
        .iter()
        .filter(|p| p.state == PortState::Open)
        .map(|p| p.port)
        .collect();

    let advice = build_advice(&input, &open_ports);
    let mut diag = String::new();
    let _ = writeln!(diag, "Target: {}", input.host);
    if let Some(ip) = input.bind_addr {
        let _ = writeln!(diag, "Adapter local IP: {ip}");
    }
    if open_ports.is_empty() {
        let _ = writeln!(diag, "Open ports: none");
    } else {
        let formatted: Vec<String> = input
            .port_checks
            .iter()
            .filter(|c| c.state == PortState::Open)
            .map(|c| format!("{}/TCP: open ({})", c.port, c.note))
            .collect();
        let _ = writeln!(diag, "Open ports: {}", formatted.join("; "));
    }
    let refused_count = input
        .port_checks
        .iter()
        .filter(|c| c.state == PortState::Refused)
        .count();
    let filtered_count = input
        .port_checks
        .iter()
        .filter(|c| c.state == PortState::Filtered)
        .count();
    if refused_count > 0 || filtered_count > 0 {
        let _ = writeln!(
            diag,
            "Closed/filtered ports: {refused_count} refused, {filtered_count} timed out"
        );
    }
    if input.needs_auth {
        let _ = writeln!(diag, "Auth required: {}", input.auth_urls.join(", "));
    }
    if let Some(w) = &input.working {
        let _ = writeln!(
            diag,
            "Working stream: {} ({})",
            redact_url(&w.url),
            w.protocol.label()
        );
        if let Some(wu) = &w.wakeup_url {
            let _ = writeln!(diag, "Wakeup URL: {}", redact_url(wu));
        }
    }
    if !input.tried.is_empty() {
        let _ = writeln!(diag, "Tried endpoints:");
        for item in &input.tried {
            let _ = writeln!(diag, "  - {item}");
        }
    }

    let clean_diag = scrub_secrets(diag.trim_end(), input.creds);
    let clean_advice = scrub_secrets(&advice, input.creds);
    let clean_tried: Vec<String> = input
        .tried
        .into_iter()
        .map(|t| scrub_secrets(&t, input.creds))
        .collect();

    ProbeReport {
        host: input.host,
        working_candidate: input.working,
        needs_auth: input.needs_auth,
        auth_urls: input.auth_urls,
        open_ports,
        port_checks: input.port_checks,
        tried_endpoints: clean_tried,
        diagnostic_text: clean_diag,
        advice: clean_advice,
    }
}

fn build_advice(input: &ReportInput<'_>, open_ports: &[u16]) -> String {
    if let Some(custom) = &input.override_advice {
        return custom.clone();
    }
    if let Some(w) = &input.working {
        let dims = w.size.map_or_else(String::new, |(width, height)| {
            format!(" ({width}x{height})")
        });
        return format!(
            "Found {} camera at {}{dims}.",
            w.protocol.label(),
            redact_url(&w.url)
        );
    }
    if input.needs_auth {
        let first = input
            .auth_urls
            .first()
            .map_or(input.host.as_str(), String::as_str);
        return format!(
            "Camera at {} asked for a username and password ({first}). Enter credentials and probe again.",
            input.host
        );
    }
    if open_ports.contains(&8899) {
        return format!(
            "Camera at {} has port 8899 open (likely proprietary UDP/P2P app protocol such as V720/Hopeway) and did not expose a standard RTSP or MJPEG stream. Try USB webcam mode if supported, a phone camera app, or a standard RTSP camera.",
            input.host
        );
    }
    if !open_ports.is_empty() {
        let port_word = if open_ports.len() == 1 {
            "port"
        } else {
            "ports"
        };
        let list: Vec<String> = open_ports.iter().map(u16::to_string).collect();
        return format!(
            "Camera at {} answered on {port_word} {}, but no standard RTSP, MJPEG, or JPEG snapshot stream was found. Check the camera's stream URL or try USB webcam mode / phone camera.",
            input.host,
            list.join(", ")
        );
    }
    format!(
        "Could not reach any camera ports on {}. Check the IP address, Wi-Fi connection, and firewall.",
        input.host
    )
}
