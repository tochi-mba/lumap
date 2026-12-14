//! Sightline / Generalplus Wi-Fi action camera backend (`192.168.100.1`).
//!
//! Pure-Rust implementation of the documented Sightline/Generalplus streaming protocol:
//! - TCP keepalive on `GPSOCKET` port (`8081`), surfacing busy/client-limit errors clearly.
//! - Minimal RTSP state machine (`OPTIONS`, `DESCRIBE`, `SETUP`, `PLAY`, `TEARDOWN`) on port `8080`.
//! - UDP firewall punch from the bound client RTP socket to the camera's server RTP port.
//! - RFC 2435 RTP/JPEG frame reassembler decoding into `640x360` RGBA [`Frame`]s.

use super::{camera_error, CameraBackend, CameraInfo, CameraStream, CaptureSettings, Slot};
use crate::{Frame, SourceError};
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// Default camera AP host on the action camera Wi-Fi network.
pub const ACTIONCAM_DEFAULT_HOST: &str = "192.168.100.1";
/// Default RTSP control port exposed by Generalplus firmware.
pub const ACTIONCAM_RTSP_PORT: u16 = 8080;
/// Default GPSOCKET keepalive TCP port.
pub const ACTIONCAM_GPSOCKET_PORT: u16 = 8081;
/// Nominal stream frame size (`640x360`).
pub const ACTIONCAM_SIZE: (u32, u32) = (640, 360);
/// Clear single-client error message when another app holds the action camera.
pub const ACTIONCAM_BUSY_MSG: &str = "The Sightline app or another client has the action camera";

const GPSOCKET_MAGIC: &[u8; 8] = b"GPSOCKET";
const IO_TIMEOUT: Duration = Duration::from_millis(1200);
const KEEPALIVE_INTERVAL: Duration = Duration::from_secs(2);

pub use super::actioncam_rtp::{split_jpeg_to_rfc2435_packets, RtpJpegReassembler};

/// Network and adapter settings for connecting to a Sightline/Generalplus action camera.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActionCamConfig {
    /// Camera IP or hostname (default `192.168.100.1`).
    pub host: String,
    /// RTSP control port (default `8080`).
    pub rtsp_port: u16,
    /// GPSOCKET keepalive TCP port (default `8081`).
    pub gpsocket_port: u16,
    /// Optional local Wi-Fi adapter IPv4 address to bind sockets to so traffic does not route
    /// out the host's primary interface.
    pub bind_addr: Option<Ipv4Addr>,
    /// User-facing camera name.
    pub name: String,
    /// RTSP stream path (`/?action=stream` / `/MJPG`).
    pub stream_path: String,
}

impl Default for ActionCamConfig {
    fn default() -> Self {
        Self {
            host: ACTIONCAM_DEFAULT_HOST.to_string(),
            rtsp_port: ACTIONCAM_RTSP_PORT,
            gpsocket_port: ACTIONCAM_GPSOCKET_PORT,
            bind_addr: None,
            name: "Action camera".to_string(),
            stream_path: "/MJPG".to_string(),
        }
    }
}

/// Parsed RTSP response status line and headers needed for `SETUP`/`PLAY`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RtspResponse {
    /// Numeric RTSP status code (e.g. `200`, `453`).
    pub status: u16,
    /// Status reason phrase.
    pub reason: String,
    /// Parsed `Session` id (before any `;timeout=...` suffix).
    pub session: Option<String>,
    /// Server RTP UDP port parsed from `Transport: ...;server_port=A-B`.
    pub server_rtp_port: Option<u16>,
}

/// Builds a CRLF-terminated RTSP request.
pub fn build_rtsp_request(
    method: &str,
    url: &str,
    cseq: u32,
    session: Option<&str>,
    transport: Option<&str>,
) -> String {
    use std::fmt::Write as _;
    let mut out =
        format!("{method} {url} RTSP/1.0\r\nCSeq: {cseq}\r\nUser-Agent: lumap-actioncam/1.0\r\n");
    if let Some(sess) = session {
        let _ = write!(out, "Session: {sess}\r\n");
    }
    if let Some(tr) = transport {
        let _ = write!(out, "Transport: {tr}\r\n");
    }
    out.push_str("\r\n");
    out
}

/// Parses an RTSP response block (`RTSP/1.0 200 OK ...`).
pub fn parse_rtsp_response(raw: &str) -> Result<RtspResponse, String> {
    let mut lines = raw.lines();
    let status_line = lines
        .next()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .ok_or_else(|| "empty RTSP response".to_string())?;
    let mut parts = status_line.splitn(3, ' ');
    let proto = parts.next().unwrap_or("");
    if !proto.starts_with("RTSP/") {
        return Err(format!("unexpected RTSP status line: {status_line:?}"));
    }
    let status: u16 = parts
        .next()
        .ok_or_else(|| format!("missing RTSP status code: {status_line:?}"))?
        .parse()
        .map_err(|_| format!("invalid RTSP status code in {status_line:?}"))?;
    let reason = parts.next().unwrap_or("").trim().to_string();

    let mut session = None;
    let mut server_rtp_port = None;
    for line in lines {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            break;
        }
        let Some((name, value)) = trimmed.split_once(':') else {
            continue;
        };
        let value = value.trim();
        if name.eq_ignore_ascii_case("session") {
            let id = value.split(';').next().unwrap_or(value).trim();
            if !id.is_empty() {
                session = Some(id.to_string());
            }
        } else if name.eq_ignore_ascii_case("transport") {
            for item in value.split(';') {
                let item = item.trim();
                if let Some(ports) = item
                    .strip_prefix("server_port=")
                    .or_else(|| item.strip_prefix("SERVER_PORT="))
                {
                    let first = ports.split('-').next().unwrap_or(ports).trim();
                    if let Ok(port) = first.parse::<u16>() {
                        server_rtp_port = Some(port);
                    }
                }
            }
        }
    }

    Ok(RtspResponse {
        status,
        reason,
        session,
        server_rtp_port,
    })
}

/// Encodes a `GPSOCKET` TCP keepalive/command packet (`GPSOCKET` + header + payload).
pub fn build_gpsocket_frame(msg_type: u16, mode: u8, cmd: u8, payload: &[u8]) -> Vec<u8> {
    let payload_len = payload.len() as u16;
    let mut out = Vec::with_capacity(14 + payload.len());
    out.extend_from_slice(GPSOCKET_MAGIC);
    out.extend_from_slice(&msg_type.to_le_bytes());
    out.push(mode);
    out.push(cmd);
    out.extend_from_slice(&payload_len.to_le_bytes());
    out.extend_from_slice(payload);
    out
}

/// Decodes a `GPSOCKET` packet into `(msg_type, mode, cmd, payload)`.
pub fn parse_gpsocket_frame(buf: &[u8]) -> Option<(u16, u8, u8, &[u8])> {
    if buf.len() < 14 || &buf[..8] != GPSOCKET_MAGIC {
        return None;
    }
    let msg_type = u16::from_le_bytes([buf[8], buf[9]]);
    let mode = buf[10];
    let cmd = buf[11];
    let len = u16::from_le_bytes([buf[12], buf[13]]) as usize;
    let payload = buf.get(14..14 + len)?;
    Some((msg_type, mode, cmd, payload))
}

/// Active RTP/JPEG stream from a Sightline/Generalplus action camera.
pub struct ActionCamStream {
    name: String,
    slot: Arc<Slot>,
    stop: Arc<AtomicBool>,
    worker: Mutex<Option<JoinHandle<()>>>,
}

impl CameraStream for ActionCamStream {
    fn latest(&self) -> Option<Arc<Frame>> {
        self.slot.latest()
    }

    fn frames_seen(&self) -> u64 {
        self.slot.seen()
    }

    fn size(&self) -> (u32, u32) {
        self.slot
            .latest()
            .map_or(ACTIONCAM_SIZE, |f| (f.width, f.height))
    }

    fn name(&self) -> &str {
        &self.name
    }

    fn error(&self) -> Option<String> {
        self.slot.error()
    }

    fn stop(&self, why: &str) {
        self.stop.store(true, Ordering::Release);
        self.slot.fail(why.to_string());
    }
}

impl Drop for ActionCamStream {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Ok(mut guard) = self.worker.lock() {
            if let Some(handle) = guard.take() {
                let _ = handle.join();
            }
        }
    }
}

/// [`CameraBackend`] talking directly to a Generalplus / Sightline Wi-Fi action camera.
#[derive(Debug, Clone, Default)]
pub struct ActionCamBackend {
    /// Camera host, ports, and optional Wi-Fi adapter bind address.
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

fn read_rtsp_response(stream: &mut TcpStream) -> Result<RtspResponse, String> {
    let mut buf = Vec::with_capacity(1024);
    let mut chunk = [0u8; 512];
    loop {
        let n = stream
            .read(&mut chunk)
            .map_err(|e| format!("reading RTSP reply: {e}"))?;
        if n == 0 {
            break;
        }
        buf.extend_from_slice(&chunk[..n]);
        if buf.windows(4).any(|w| w == b"\r\n\r\n") || buf.len() > 8192 {
            break;
        }
    }
    let text = String::from_utf8_lossy(&buf);
    parse_rtsp_response(&text)
}

fn send_rtsp_step(
    stream: &mut TcpStream,
    device: &str,
    req: &str,
) -> Result<RtspResponse, SourceError> {
    stream
        .write_all(req.as_bytes())
        .map_err(|e| camera_error(device, format!("sending RTSP request: {e}")))?;
    let resp = read_rtsp_response(stream).map_err(|e| camera_error(device, e))?;
    let lower = resp.reason.to_ascii_lowercase();
    if matches!(resp.status, 403 | 453 | 454 | 503)
        || lower.contains("busy")
        || lower.contains("bandwidth")
        || lower.contains("in use")
    {
        return Err(camera_error(
            device,
            format!(
                "{ACTIONCAM_BUSY_MSG} (RTSP {} {})",
                resp.status, resp.reason
            ),
        ));
    }
    if resp.status >= 400 {
        return Err(camera_error(
            device,
            format!("RTSP {} {}", resp.status, resp.reason),
        ));
    }
    Ok(resp)
}

fn connect_bound_tcp(addr: SocketAddr, bind_addr: Option<Ipv4Addr>) -> Result<TcpStream, String> {
    let stream = TcpStream::connect_timeout(&addr, IO_TIMEOUT)
        .map_err(|e| format!("connect {addr}: {e}"))?;
    let _ = bind_addr; // TCP uses OS interface route for the camera's 192.168.100.1 subnet.
    let _ = stream.set_read_timeout(Some(IO_TIMEOUT));
    let _ = stream.set_write_timeout(Some(IO_TIMEOUT));
    Ok(stream)
}

impl CameraBackend for ActionCamBackend {
    fn list(&self) -> Vec<CameraInfo> {
        vec![CameraInfo::new(
            &self.config.name,
            &format!("actioncam://{}:{}", self.config.host, self.config.rtsp_port),
        )]
    }

    #[allow(clippy::too_many_lines)]
    fn open(
        &self,
        device: &str,
        _settings: &CaptureSettings,
    ) -> Result<Arc<dyn CameraStream>, SourceError> {
        let cfg = self.resolve_target(device);
        let host_ip: Ipv4Addr = cfg.host.parse().map_err(|_| {
            camera_error(device, format!("invalid action camera host {:?}", cfg.host))
        })?;

        // 1. Open GPSOCKET TCP keepalive on port 8081 first.
        let gp_addr = SocketAddr::V4(SocketAddrV4::new(host_ip, cfg.gpsocket_port));
        let mut gp_sock = connect_bound_tcp(gp_addr, cfg.bind_addr).map_err(|e| {
            camera_error(
                device,
                format!("cannot reach action camera GPSOCKET at {gp_addr}: {e}"),
            )
        })?;
        let hello = build_gpsocket_frame(1, 0, 0, &[]);
        gp_sock
            .write_all(&hello)
            .map_err(|e| camera_error(device, format!("{ACTIONCAM_BUSY_MSG} (GPSOCKET: {e})")))?;

        // 2. Bind client UDP socket to the selected adapter IP so RTP packets return to it.
        let udp_bind = SocketAddrV4::new(cfg.bind_addr.unwrap_or(Ipv4Addr::UNSPECIFIED), 0);
        let udp_sock = UdpSocket::bind(udp_bind)
            .map_err(|e| camera_error(device, format!("bind UDP socket on {udp_bind}: {e}")))?;
        let client_port = udp_sock
            .local_addr()
            .map_err(|e| camera_error(device, format!("UDP local_addr: {e}")))?
            .port();
        let _ = udp_sock.set_read_timeout(Some(Duration::from_millis(200)));

        // 3. RTSP handshake: OPTIONS -> DESCRIBE -> SETUP -> PLAY.
        let rtsp_addr = SocketAddr::V4(SocketAddrV4::new(host_ip, cfg.rtsp_port));
        let mut rtsp = connect_bound_tcp(rtsp_addr, cfg.bind_addr).map_err(|e| {
            camera_error(
                device,
                format!("cannot reach action camera RTSP at {rtsp_addr}: {e}"),
            )
        })?;
        let url = format!("rtsp://{}:{}{}", cfg.host, cfg.rtsp_port, cfg.stream_path);

        let _ = send_rtsp_step(
            &mut rtsp,
            device,
            &build_rtsp_request("OPTIONS", &url, 1, None, None),
        )?;
        let _ = send_rtsp_step(
            &mut rtsp,
            device,
            &build_rtsp_request("DESCRIBE", &url, 2, None, None),
        )?;
        let transport = format!(
            "RTP/AVP;unicast;client_port={client_port}-{}",
            client_port + 1
        );
        let setup = send_rtsp_step(
            &mut rtsp,
            device,
            &build_rtsp_request("SETUP", &url, 3, None, Some(&transport)),
        )?;
        let session = setup
            .session
            .clone()
            .unwrap_or_else(|| "sightline-1".to_string());
        let server_rtp_port = setup.server_rtp_port.unwrap_or(cfg.rtsp_port + 10);

        let _ = send_rtsp_step(
            &mut rtsp,
            device,
            &build_rtsp_request("PLAY", &url, 4, Some(&session), None),
        )?;

        // 4. Firewall punch: send dummy UDP datagrams from client RTP port to server RTP port.
        let punch_target = SocketAddr::V4(SocketAddrV4::new(host_ip, server_rtp_port));
        let _ = udp_sock.send_to(b"LUMAP", punch_target);
        let _ = udp_sock.send_to(b"LUMAP", punch_target);

        let slot = Arc::new(Slot::default());
        let stop = Arc::new(AtomicBool::new(false));
        let slot_bg = Arc::clone(&slot);
        let stop_bg = Arc::clone(&stop);

        let worker = std::thread::Builder::new()
            .name("lumap-actioncam-rtp".into())
            .spawn(move || {
                let mut reassembler = RtpJpegReassembler::new();
                let mut buf = vec![0u8; 65_536];
                let mut last_keepalive = Instant::now();
                let mut gp_buf = [0u8; 256];

                while !stop_bg.load(Ordering::Acquire) {
                    if last_keepalive.elapsed() >= KEEPALIVE_INTERVAL {
                        let ping = build_gpsocket_frame(1, 0, 1, &[]);
                        if gp_sock.write_all(&ping).is_err() {
                            slot_bg.fail("Action camera GPSOCKET keepalive disconnected".into());
                            break;
                        }
                        let _ = gp_sock.read(&mut gp_buf);
                        last_keepalive = Instant::now();
                    }

                    match udp_sock.recv_from(&mut buf) {
                        Ok((len, _)) => {
                            if let Ok(Some(frame)) = reassembler.push_packet(&buf[..len]) {
                                slot_bg.publish(Arc::new(frame));
                            }
                        }
                        Err(e)
                            if matches!(
                                e.kind(),
                                std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                            ) => {}
                        Err(e) => {
                            slot_bg.fail(format!("Action camera UDP error: {e}"));
                            break;
                        }
                    }
                }

                let teardown = build_rtsp_request("TEARDOWN", &url, 5, Some(&session), None);
                let _ = rtsp.write_all(teardown.as_bytes());
            })
            .map_err(|e| camera_error(device, format!("spawning actioncam worker: {e}")))?;

        Ok(Arc::new(ActionCamStream {
            name: if device.is_empty() {
                cfg.name
            } else {
                device.to_string()
            },
            slot,
            stop,
            worker: Mutex::new(Some(worker)),
        }))
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "actioncam_tests.rs"]
mod tests;
