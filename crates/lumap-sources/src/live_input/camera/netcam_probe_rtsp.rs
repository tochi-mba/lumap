//! RTSP (`OPTIONS`/`DESCRIBE`/SDP) and HTTP MJPEG/snapshot single-frame probe helpers.
//!
//! Kept separate from [`super`] so each probe module stays focused and well under the workspace
//! file-length limit.

use super::super::actioncam_connect;
use super::super::actioncam_wire::{build_rtsp_request_with, parse_rtsp_response, RtspConn};
use super::super::netcam::{redact_url, CameraCredentials, MAX_FRAME_BYTES};
use super::super::netcam_wakeup::{
    basic_auth_header, parse_http_url, read_http_body, read_http_head, resolve_socket_addr,
    HttpResponseHead, ParsedHttpUrl,
};
use super::{ProbeConfig, ProbePreview, COMMON_RTSP_PATHS};
use crate::video::Tools;
use image::ImageFormat;
use lumap_core::project::{strip_url_credentials, WifiCamProtocol};
use std::fmt::Write as _;
use std::io::{ErrorKind, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::process::Stdio;
use std::time::{Duration, Instant};

const MAX_DIM_PIXELS: u64 = 7680 * 4320;
const READ_POLL_SLICE: Duration = Duration::from_millis(120);
const MAX_MJPEG_PROBE_BYTES: usize = 4 * 1024 * 1024;

/// Outcome of probing one RTSP URL or path set.
pub(super) enum RtspProbeOutcome {
    Working {
        url: String,
        size: Option<(u32, u32)>,
        preview: Option<ProbePreview>,
        summary: String,
    },
    NeedsAuth {
        url: String,
    },
    NotFound,
    FatalPortError,
}

/// Outcome of probing one HTTP MJPEG or JPEG snapshot endpoint.
pub(super) enum HttpProbeOutcome {
    Working {
        url: String,
        protocol: WifiCamProtocol,
        preview: ProbePreview,
        summary: String,
    },
    NeedsAuth {
        url: String,
        status: u16,
    },
    NotVideo(String),
    FatalPortError(String),
}

pub(super) fn scrub_secrets(text: &str, creds: Option<&CameraCredentials>) -> String {
    let mut out = String::with_capacity(text.len());
    for (idx, part) in text.split(' ').enumerate() {
        if idx > 0 {
            out.push(' ');
        }
        if part.contains("://") {
            out.push_str(&redact_url(part));
        } else {
            out.push_str(part);
        }
    }
    if let Some(pass) = creds.map(|c| c.password.as_str()).filter(|p| !p.is_empty()) {
        out = out.replace(pass, "***");
        let encoded = encode_userinfo(pass);
        if encoded != pass {
            out = out.replace(&encoded, "***");
        }
    }
    out
}

pub(super) fn extract_inline_credentials(url: &str) -> Option<CameraCredentials> {
    let trimmed = url.trim();
    let scheme_end = trimmed.find("://")?;
    let after = &trimmed[scheme_end + 3..];
    let auth_end = after.find(['/', '?', '#']).unwrap_or(after.len());
    let authority = &after[..auth_end];
    let at_pos = authority.rfind('@')?;
    let userinfo = &authority[..at_pos];
    let (username, password) = match userinfo.split_once(':') {
        Some((u, p)) => (u.to_string(), p.to_string()),
        None => (userinfo.to_string(), String::new()),
    };
    Some(CameraCredentials { username, password })
}

fn encode_userinfo(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for byte in raw.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(char::from(byte));
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
    }
    out
}

fn inject_url_credentials(url: &str, creds: Option<&CameraCredentials>) -> String {
    let clean = strip_url_credentials(url);
    let Some(creds) = creds else {
        return clean;
    };
    if creds.username.is_empty() && creds.password.is_empty() {
        return clean;
    }
    let Some(scheme_end) = clean.find("://") else {
        return clean;
    };
    let scheme = &clean[..scheme_end];
    let rest = &clean[scheme_end + 3..];
    let user = encode_userinfo(&creds.username);
    let pass = encode_userinfo(&creds.password);
    if pass.is_empty() {
        format!("{scheme}://{user}@{rest}")
    } else {
        format!("{scheme}://{user}:{pass}@{rest}")
    }
}

fn rtsp_auth_headers(creds: Option<&CameraCredentials>) -> Vec<(&'static str, String)> {
    let Some(c) = creds.filter(|c| !c.username.is_empty() || !c.password.is_empty()) else {
        return Vec::new();
    };
    vec![("Authorization", basic_auth_header(&c.username, &c.password))]
}

/// Non-destructively checks whether a Generalplus `ActionCam` responds on `8080` RTSP `OPTIONS`.
pub(super) fn check_rtsp_options(
    addr: SocketAddr,
    url: &str,
    bind_addr: Option<Ipv4Addr>,
    creds: Option<&CameraCredentials>,
    timeout: Duration,
) -> Result<u16, String> {
    let stream = actioncam_connect::connect(addr, bind_addr, timeout)
        .map_err(|e| format!("connect failed: {e}"))?;
    let _ = stream.set_nodelay(true);
    let _ = stream.set_write_timeout(Some(timeout));
    let mut conn = RtspConn::new(stream);
    let auth = rtsp_auth_headers(creds);
    let hdrs: Vec<(&str, &str)> = auth.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let (head, _) = conn.ask("OPTIONS", url, &hdrs, Instant::now() + timeout)?;
    Ok(head.status)
}

/// Probes a single explicit `rtsp://` URL using `OPTIONS` + `DESCRIBE` and optional 1-frame capture.
pub(super) fn probe_single_rtsp_url(
    url: &str,
    host: &str,
    port: u16,
    bind_addr: Option<Ipv4Addr>,
    creds: Option<&CameraCredentials>,
    cfg: &ProbeConfig,
    deadline: Instant,
    tried: &mut Vec<String>,
) -> RtspProbeOutcome {
    let clean_url = strip_url_credentials(url);
    let Ok(addr) = resolve_socket_addr(host, port, bind_addr.is_some()) else {
        tried.push(format!(
            "{port}/RTSP {}: could not resolve host",
            rtsp_path(&clean_url)
        ));
        return RtspProbeOutcome::FatalPortError;
    };
    let rem = deadline.saturating_duration_since(Instant::now());
    if rem.is_zero() {
        return RtspProbeOutcome::FatalPortError;
    }
    let connect_to = cfg.connect_timeout.min(rem);
    let stream = match actioncam_connect::connect(addr, bind_addr, connect_to) {
        Ok(s) => s,
        Err(e) => {
            let note = short_io_note(&e);
            tried.push(format!("{port}/RTSP {}: {note}", rtsp_path(&clean_url)));
            return RtspProbeOutcome::FatalPortError;
        }
    };
    let _ = stream.set_nodelay(true);
    let mut conn = RtspConn::new(stream);
    let auth = rtsp_auth_headers(creds);
    let opt_hdrs: Vec<(&str, &str)> = auth.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let step_deadline = Instant::now()
        + cfg
            .rtsp_read_timeout
            .min(deadline.saturating_duration_since(Instant::now()));

    match conn.ask("OPTIONS", &clean_url, &opt_hdrs, step_deadline) {
        Ok((head, _)) if matches!(head.status, 401 | 403) => {
            tried.push(format!(
                "{port}/RTSP {}: {} {}",
                rtsp_path(&clean_url),
                head.status,
                head.reason
            ));
            return RtspProbeOutcome::NeedsAuth { url: clean_url };
        }
        Ok((head, _)) if head.status == 200 || head.status == 405 || head.status == 501 => {}
        Ok((head, _)) => {
            tried.push(format!(
                "{port}/RTSP {}: OPTIONS {} {}",
                rtsp_path(&clean_url),
                head.status,
                head.reason
            ));
        }
        Err(e) => {
            let clean_err = scrub_secrets(&e, creds);
            tried.push(format!(
                "{port}/RTSP {}: {clean_err}",
                rtsp_path(&clean_url)
            ));
            return RtspProbeOutcome::FatalPortError;
        }
    }

    probe_rtsp_describe(
        &mut conn, addr, &clean_url, port, bind_addr, creds, cfg, deadline, tried,
    )
}

/// Probes all common RTSP paths on one open RTSP port, checking `OPTIONS` first and bailing out
/// immediately if the port is non-RTSP or times out.
#[allow(clippy::too_many_arguments)]
pub(super) fn probe_rtsp_port_paths(
    host: &str,
    port: u16,
    bind_addr: Option<Ipv4Addr>,
    creds: Option<&CameraCredentials>,
    cfg: &ProbeConfig,
    deadline: Instant,
    tried: &mut Vec<String>,
    on_step: &mut dyn FnMut(&str),
) -> RtspProbeOutcome {
    let Ok(addr) = resolve_socket_addr(host, port, bind_addr.is_some()) else {
        return RtspProbeOutcome::FatalPortError;
    };
    let rem = deadline.saturating_duration_since(Instant::now());
    if rem.is_zero() {
        return RtspProbeOutcome::FatalPortError;
    }
    let root_url = format!("rtsp://{host}:{port}/");
    on_step(&format!("Checking RTSP on {host}:{port}"));
    let stream = match actioncam_connect::connect(addr, bind_addr, cfg.connect_timeout.min(rem)) {
        Ok(s) => s,
        Err(e) => {
            let note = short_io_note(&e);
            tried.push(format!("{port}/RTSP: {note}"));
            return RtspProbeOutcome::FatalPortError;
        }
    };
    let _ = stream.set_nodelay(true);
    let mut conn = RtspConn::new(stream);
    let auth = rtsp_auth_headers(creds);
    let opt_hdrs: Vec<(&str, &str)> = auth.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let opt_deadline = Instant::now()
        + cfg
            .rtsp_read_timeout
            .min(deadline.saturating_duration_since(Instant::now()));

    match conn.ask("OPTIONS", &root_url, &opt_hdrs, opt_deadline) {
        Ok((head, _)) if matches!(head.status, 401 | 403) => {
            tried.push(format!("{port}/RTSP /: {} {}", head.status, head.reason));
            return RtspProbeOutcome::NeedsAuth { url: root_url };
        }
        Ok((head, _)) if head.status == 200 || head.status == 405 || head.status == 501 => {}
        Ok((head, _)) => {
            tried.push(format!(
                "{port}/RTSP /: OPTIONS {} {}",
                head.status, head.reason
            ));
        }
        Err(e) => {
            let clean_err = scrub_secrets(&e, creds);
            tried.push(format!("{port}/RTSP /: {clean_err}"));
            return RtspProbeOutcome::FatalPortError;
        }
    }

    for path in COMMON_RTSP_PATHS {
        if deadline.saturating_duration_since(Instant::now()).is_zero() {
            break;
        }
        let candidate_url = format!("rtsp://{host}:{port}{path}");
        on_step(&format!("Probing {port}/RTSP {path}"));
        match probe_rtsp_describe(
            &mut conn,
            addr,
            &candidate_url,
            port,
            bind_addr,
            creds,
            cfg,
            deadline,
            tried,
        ) {
            RtspProbeOutcome::NotFound => {}
            other => return other,
        }
    }
    RtspProbeOutcome::NotFound
}

#[allow(clippy::too_many_arguments)]
fn probe_rtsp_describe(
    conn: &mut RtspConn,
    addr: SocketAddr,
    url: &str,
    port: u16,
    bind_addr: Option<Ipv4Addr>,
    creds: Option<&CameraCredentials>,
    cfg: &ProbeConfig,
    deadline: Instant,
    tried: &mut Vec<String>,
) -> RtspProbeOutcome {
    let path = rtsp_path(url);
    let mut auth = rtsp_auth_headers(creds);
    auth.push(("Accept", "application/sdp".to_string()));
    let hdrs: Vec<(&str, &str)> = auth.iter().map(|(k, v)| (*k, v.as_str())).collect();

    let rem = deadline.saturating_duration_since(Instant::now());
    if rem.is_zero() {
        return RtspProbeOutcome::FatalPortError;
    }
    let ask_deadline = Instant::now() + cfg.rtsp_read_timeout.min(rem);
    let reply = if let Ok(res) = conn.ask("DESCRIBE", url, &hdrs, ask_deadline) {
        res
    } else {
        // Many embedded RTSP servers close the TCP socket after a 404 DESCRIBE; reconnect once.
        let rem2 = deadline.saturating_duration_since(Instant::now());
        if rem2.is_zero() {
            return RtspProbeOutcome::FatalPortError;
        }
        let Ok(fresh) = actioncam_connect::connect(addr, bind_addr, cfg.connect_timeout.min(rem2))
        else {
            tried.push(format!("{port}/RTSP {path}: connection closed"));
            return RtspProbeOutcome::FatalPortError;
        };
        let _ = fresh.set_nodelay(true);
        *conn = RtspConn::new(fresh);
        let ask2 = Instant::now()
            + cfg
                .rtsp_read_timeout
                .min(deadline.saturating_duration_since(Instant::now()));
        match conn.ask("DESCRIBE", url, &hdrs, ask2) {
            Ok(res) => res,
            Err(e) => {
                let clean_err = scrub_secrets(&e, creds);
                tried.push(format!("{port}/RTSP {path}: {clean_err}"));
                return RtspProbeOutcome::FatalPortError;
            }
        }
    };

    let (head, body) = reply;
    if matches!(head.status, 401 | 403) {
        tried.push(format!(
            "{port}/RTSP {path}: {} {}",
            head.status, head.reason
        ));
        return RtspProbeOutcome::NeedsAuth {
            url: url.to_string(),
        };
    }
    if head.status == 200 && sdp_has_video(&body) {
        let mut size = parse_sdp_dimensions(&body);
        let mut preview = None;
        if cfg.try_ffmpeg_rtsp_preview {
            let preview_rem = deadline.saturating_duration_since(Instant::now());
            if preview_rem >= Duration::from_millis(250) {
                if let Some(p) =
                    try_ffmpeg_rtsp_preview(url, creds, preview_rem.min(Duration::from_millis(850)))
                {
                    size = Some(p.size);
                    preview = Some(p);
                }
            }
        }
        let summary = match size {
            Some((w, h)) => format!("RTSP 200 OK ({w}x{h})"),
            None => "RTSP 200 OK (SDP video)".to_string(),
        };
        tried.push(format!("{port}/RTSP {path}: {summary}"));
        return RtspProbeOutcome::Working {
            url: url.to_string(),
            size,
            preview,
            summary,
        };
    }
    if head.status == 200 {
        tried.push(format!("{port}/RTSP {path}: 200 OK (no video SDP)"));
        return RtspProbeOutcome::NotFound;
    }
    tried.push(format!(
        "{port}/RTSP {path}: {} {}",
        head.status, head.reason
    ));
    RtspProbeOutcome::NotFound
}

pub(super) fn sdp_has_video(sdp: &str) -> bool {
    sdp.lines()
        .any(|l| l.trim_start().to_ascii_lowercase().starts_with("m=video"))
}

pub(super) fn parse_sdp_dimensions(sdp: &str) -> Option<(u32, u32)> {
    for raw in sdp.lines() {
        let line = raw.trim();
        let lower = line.to_ascii_lowercase();
        if let Some(rest) = lower.strip_prefix("a=x-dimensions:") {
            if let Some((w, h)) = rest.trim().split_once(',') {
                if let (Ok(w), Ok(h)) = (w.trim().parse::<u32>(), h.trim().parse::<u32>()) {
                    if w > 0 && h > 0 {
                        return Some((w, h));
                    }
                }
            }
        }
        if let Some(rest) = lower.strip_prefix("a=framesize:") {
            if let Some((_, dims)) = rest.trim().split_once(' ') {
                if let Some((w, h)) = dims.trim().split_once('-') {
                    if let (Ok(w), Ok(h)) = (w.trim().parse::<u32>(), h.trim().parse::<u32>()) {
                        if w > 0 && h > 0 {
                            return Some((w, h));
                        }
                    }
                }
            }
        }
    }
    None
}

fn try_ffmpeg_rtsp_preview(
    url: &str,
    creds: Option<&CameraCredentials>,
    timeout: Duration,
) -> Option<ProbePreview> {
    let tools = Tools::from_env();
    let launch_url = inject_url_credentials(url, creds);
    let timeout_us = (timeout.as_micros().max(250_000)).to_string();
    let mut child = crate::live_input::background(&tools.ffmpeg)
        .args([
            "-hide_banner",
            "-nostdin",
            "-nostats",
            "-loglevel",
            "error",
            "-rtsp_transport",
            "tcp",
            "-timeout",
            &timeout_us,
            "-i",
            &launch_url,
            "-an",
            "-sn",
            "-frames:v",
            "1",
            "-f",
            "image2",
            "-c:v",
            "mjpeg",
            "-",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;

    let mut stdout = child.stdout.take()?;
    let (tx, rx) = std::sync::mpsc::channel::<Vec<u8>>();
    let _reader = std::thread::Builder::new()
        .name("lumap-probe-ff".into())
        .spawn(move || {
            let mut buf = Vec::new();
            let _ = stdout
                .by_ref()
                .take(MAX_FRAME_BYTES as u64)
                .read_to_end(&mut buf);
            let _ = tx.send(buf);
        });

    let deadline = Instant::now() + timeout;
    loop {
        if let Ok(Some(status)) = child.try_wait() {
            if !status.success() {
                return None;
            }
            let bytes = rx.recv_timeout(Duration::from_millis(100)).ok()?;
            return decode_jpeg_preview(bytes).ok();
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return None;
        }
        std::thread::sleep(Duration::from_millis(15));
    }
}

/// Probes a single HTTP MJPEG or JPEG snapshot URL within `deadline`.
pub(super) fn probe_http_url(
    url: &str,
    bind_addr: Option<Ipv4Addr>,
    creds: Option<&CameraCredentials>,
    connect_timeout: Duration,
    deadline: Instant,
) -> HttpProbeOutcome {
    let parsed = match parse_http_url(url) {
        Ok(p) => p,
        Err(e) => return HttpProbeOutcome::FatalPortError(e),
    };
    if parsed.scheme == "https" {
        return HttpProbeOutcome::NotVideo("HTTPS probe requires ffmpeg".into());
    }
    let clean_url = strip_url_credentials(url);
    let addr = match resolve_socket_addr(&parsed.host, parsed.port, bind_addr.is_some()) {
        Ok(a) => a,
        Err(e) => return HttpProbeOutcome::FatalPortError(e),
    };
    let rem = deadline.saturating_duration_since(Instant::now());
    if rem.is_zero() {
        return HttpProbeOutcome::FatalPortError("budget exhausted".into());
    }
    let mut stream = match actioncam_connect::connect(addr, bind_addr, connect_timeout.min(rem)) {
        Ok(s) => s,
        Err(e) => return HttpProbeOutcome::FatalPortError(short_io_note(&e)),
    };
    let _ = stream.set_nodelay(true);
    let _ = stream.set_write_timeout(Some(connect_timeout.min(rem)));
    if let Err(e) = send_probe_http_get(&mut stream, &parsed, creds) {
        return HttpProbeOutcome::FatalPortError(e);
    }
    let head_deadline = Instant::now()
        + Duration::from_millis(550).min(deadline.saturating_duration_since(Instant::now()));
    let (head, initial) = match read_http_head(&mut stream, head_deadline) {
        Ok(res) => res,
        Err(e) => return HttpProbeOutcome::FatalPortError(e),
    };
    if matches!(head.status, 401 | 403) {
        return HttpProbeOutcome::NeedsAuth {
            url: clean_url,
            status: head.status,
        };
    }
    if !(200..300).contains(&head.status) {
        return HttpProbeOutcome::NotVideo(format!("{} {}", head.status, head.reason.trim()));
    }

    let frame_deadline = Instant::now()
        + Duration::from_millis(900).min(deadline.saturating_duration_since(Instant::now()));
    let ct = head.content_type.as_deref();
    if is_mjpeg_content_type(ct) {
        return match read_first_mjpeg_frame(&mut stream, &head, initial, frame_deadline)
            .and_then(decode_jpeg_preview)
        {
            Ok(preview) => {
                let (w, h) = preview.size;
                HttpProbeOutcome::Working {
                    url: clean_url,
                    protocol: WifiCamProtocol::HttpMjpeg,
                    preview,
                    summary: format!("HTTP MJPEG {w}x{h}"),
                }
            }
            Err(e) => HttpProbeOutcome::NotVideo(format!("200 OK ({e})")),
        };
    }
    if is_jpeg_content_type(ct) {
        return match read_http_body(&mut stream, &head, initial, MAX_FRAME_BYTES, frame_deadline)
            .and_then(decode_jpeg_preview)
        {
            Ok(preview) => {
                let (w, h) = preview.size;
                HttpProbeOutcome::Working {
                    url: clean_url,
                    protocol: WifiCamProtocol::HttpSnapshot,
                    preview,
                    summary: format!("HTTP JPEG {w}x{h}"),
                }
            }
            Err(e) => HttpProbeOutcome::NotVideo(format!("200 OK ({e})")),
        };
    }
    // Generic or omitted content-type: sniff if payload already starts with JPEG SOI or multipart.
    if ct.is_none_or(|c| c.to_ascii_lowercase().contains("octet-stream")) {
        if initial.starts_with(&[0xFF, 0xD8]) {
            if let Ok(body) =
                read_http_body(&mut stream, &head, initial, MAX_FRAME_BYTES, frame_deadline)
            {
                if let Ok(preview) = decode_jpeg_preview(body) {
                    let (w, h) = preview.size;
                    return HttpProbeOutcome::Working {
                        url: clean_url,
                        protocol: WifiCamProtocol::HttpSnapshot,
                        preview,
                        summary: format!("HTTP JPEG {w}x{h}"),
                    };
                }
            }
        }
        return HttpProbeOutcome::NotVideo("200 OK (no mjpeg)".into());
    }
    HttpProbeOutcome::NotVideo("200 OK (no mjpeg)".into())
}

fn send_probe_http_get(
    stream: &mut TcpStream,
    parsed: &ParsedHttpUrl,
    creds: Option<&CameraCredentials>,
) -> Result<(), String> {
    let mut req = format!(
        "GET {} HTTP/1.1\r\nHost: {}\r\nUser-Agent: lumap/1.0\r\nAccept: multipart/x-mixed-replace, image/jpeg, */*\r\nConnection: close\r\n",
        parsed.path_and_query,
        parsed.host_header()
    );
    if let Some(c) = creds.filter(|c| !c.username.is_empty() || !c.password.is_empty()) {
        let _ = write!(
            req,
            "Authorization: {}\r\n",
            basic_auth_header(&c.username, &c.password)
        );
    }
    req.push_str("\r\n");
    stream
        .write_all(req.as_bytes())
        .map_err(|e| format!("HTTP write failed: {e}"))
}

fn is_mjpeg_content_type(ct: Option<&str>) -> bool {
    ct.is_some_and(|c| {
        let l = c.to_ascii_lowercase();
        l.contains("multipart/x-mixed-replace") || l.contains("mjpeg")
    })
}

fn is_jpeg_content_type(ct: Option<&str>) -> bool {
    ct.is_some_and(|c| {
        let l = c.to_ascii_lowercase();
        l.contains("image/jpeg") || l.contains("image/jpg")
    })
}

pub(super) fn decode_jpeg_preview(jpeg: Vec<u8>) -> Result<ProbePreview, String> {
    let img = image::load_from_memory_with_format(&jpeg, ImageFormat::Jpeg)
        .map_err(|e| format!("invalid JPEG: {e}"))?;
    let rgba = img.to_rgba8();
    let (width, height) = rgba.dimensions();
    if width == 0 || height == 0 || u64::from(width) * u64::from(height) > MAX_DIM_PIXELS {
        return Err(format!("invalid dimensions {width}x{height}"));
    }
    Ok(ProbePreview {
        rgba: rgba.into_raw(),
        jpeg: Some(jpeg),
        size: (width, height),
    })
}

fn read_first_mjpeg_frame(
    stream: &mut TcpStream,
    head: &HttpResponseHead,
    initial: Vec<u8>,
    deadline: Instant,
) -> Result<Vec<u8>, String> {
    let mut buf = Vec::with_capacity(64 * 1024);
    let mut raw = initial;
    let mut tmp = [0u8; 8192];
    loop {
        if head.chunked {
            unwrap_chunked_prefix(&raw, &mut buf);
        } else {
            buf.clear();
            buf.extend_from_slice(&raw);
        }
        if let Some(frame) = find_first_jpeg_in_mjpeg(&buf) {
            return Ok(frame);
        }
        if raw.len() >= MAX_MJPEG_PROBE_BYTES {
            return Err("MJPEG frame exceeded 4 MB probe limit".into());
        }
        let now = Instant::now();
        if now >= deadline {
            return Err("timed out waiting for MJPEG frame".into());
        }
        let _ = stream.set_read_timeout(Some(
            deadline.saturating_duration_since(now).min(READ_POLL_SLICE),
        ));
        match stream.read(&mut tmp) {
            Ok(0) => return Err("MJPEG stream ended before frame".into()),
            Ok(n) => raw.extend_from_slice(&tmp[..n]),
            Err(e)
                if matches!(
                    e.kind(),
                    ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted
                ) => {}
            Err(e) => return Err(format!("MJPEG read error: {e}")),
        }
    }
}

fn unwrap_chunked_prefix(raw: &[u8], out: &mut Vec<u8>) {
    out.clear();
    let mut i = 0usize;
    while i < raw.len() {
        let Some(rel) = raw[i..].windows(2).position(|w| w == b"\r\n") else {
            break;
        };
        let line = String::from_utf8_lossy(&raw[i..i + rel]);
        let hex = line.split(';').next().unwrap_or_default().trim();
        let Ok(len) = usize::from_str_radix(hex, 16) else {
            break;
        };
        i += rel + 2;
        if len == 0 {
            break;
        }
        let take = len.min(raw.len().saturating_sub(i));
        out.extend_from_slice(&raw[i..i + take]);
        if take < len {
            break;
        }
        i += len;
        if raw.get(i..i + 2) == Some(b"\r\n") {
            i += 2;
        }
    }
}

fn find_first_jpeg_in_mjpeg(buf: &[u8]) -> Option<Vec<u8>> {
    let soi = buf.windows(2).position(|w| w == [0xFF, 0xD8])?;
    let header_slice = &buf[..soi];
    let declared_len = String::from_utf8_lossy(header_slice)
        .lines()
        .rev()
        .find_map(|line| {
            let (k, v) = line.split_once(':')?;
            k.trim()
                .eq_ignore_ascii_case("content-length")
                .then(|| v.trim().parse::<usize>().ok())
                .flatten()
        });
    let jpeg_slice = &buf[soi..];
    if let Some(len) = declared_len.filter(|&l| (4..=MAX_MJPEG_PROBE_BYTES).contains(&l)) {
        if jpeg_slice.len() >= len {
            return Some(jpeg_slice[..len].to_vec());
        }
        return None;
    }
    let eoi = find_jpeg_eoi(jpeg_slice)?;
    Some(jpeg_slice[..eoi].to_vec())
}

fn find_jpeg_eoi(buf: &[u8]) -> Option<usize> {
    let mut i = 2usize;
    while i + 1 < buf.len() {
        if buf[i] != 0xFF {
            i += 1;
            continue;
        }
        while i + 1 < buf.len() && buf[i + 1] == 0xFF {
            i += 1;
        }
        if i + 1 >= buf.len() {
            return None;
        }
        let marker = buf[i + 1];
        if marker == 0xD9 {
            return Some(i + 2);
        }
        if marker == 0x00 || marker == 0x01 || (0xD0..=0xD8).contains(&marker) {
            i += 2;
            continue;
        }
        if marker == 0xDA {
            let seg_len = usize::from(u16::from_be_bytes([*buf.get(i + 2)?, *buf.get(i + 3)?]));
            if seg_len < 2 {
                return buf[i + 2..]
                    .windows(2)
                    .position(|w| w == [0xFF, 0xD9])
                    .map(|p| i + 4 + p);
            }
            i += 2 + seg_len;
            while i + 1 < buf.len() {
                if buf[i] == 0xFF {
                    let next = buf[i + 1];
                    if next == 0xD9 {
                        return Some(i + 2);
                    }
                    if next != 0x00 && !(0xD0..=0xD7).contains(&next) && next != 0xFF {
                        break;
                    }
                }
                i += 1;
            }
            continue;
        }
        let seg_len = usize::from(u16::from_be_bytes([*buf.get(i + 2)?, *buf.get(i + 3)?]));
        if seg_len < 2 {
            return buf[i + 2..]
                .windows(2)
                .position(|w| w == [0xFF, 0xD9])
                .map(|p| i + 4 + p);
        }
        i += 2 + seg_len;
    }
    None
}

fn rtsp_path(url: &str) -> &str {
    url.split_once("://")
        .and_then(|(_, rest)| rest.find('/').map(|i| &rest[i..]))
        .unwrap_or("/")
}

pub(super) fn short_io_note(err: &std::io::Error) -> String {
    match err.kind() {
        ErrorKind::ConnectionRefused => "connection refused".into(),
        ErrorKind::TimedOut | ErrorKind::WouldBlock => "timeout".into(),
        _ => err.to_string(),
    }
}

/// Checks whether a port sends raw `RTSP/` bytes only when explicitly needed.
#[allow(dead_code)]
pub(super) fn looks_like_rtsp_head(raw: &str) -> bool {
    parse_rtsp_response(raw).is_ok()
}

/// Builds an RTSP request string for unit helpers.
#[allow(dead_code)]
pub(super) fn format_options_request(url: &str, cseq: u32) -> String {
    build_rtsp_request_with("OPTIONS", url, cseq, None, &[])
}
