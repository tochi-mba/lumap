//! Lightweight HTTP CGI wakeup and response parsing for Wi-Fi bodycams and dashcams.
//!
//! Cameras based on Viidure / Roadcam (`ZC_M11_*`) or Novatek chipsets often require a quick
//! HTTP GET request (for example `/app/getmediainfo` or `/?custom=1&cmd=3001&par=1`) before their
//! RTSP server starts accepting connections. All TCP connects go through
//! `super::actioncam_connect::connect` so multi-adapter hotspot binding is respected.

#[path = "netcam_scope.rs"]
mod scope;

pub use scope::{is_followable_camera_addr, is_followable_camera_url, CameraOrigin};

use super::actioncam_connect;
use lumap_core::project::{redact_url, WifiCamProtocol};
use std::fmt::Write as _;
use std::io::{ErrorKind, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, TcpStream, ToSocketAddrs};
use std::time::{Duration, Instant};

/// Maximum connect + read budget for a CGI wakeup call (`1.5 s`).
pub const DEFAULT_WAKEUP_TIMEOUT: Duration = Duration::from_millis(1500);
/// Default CGI status/mediainfo endpoint used by Viidure / Roadcam / `ZC_M11` cameras.
pub const VIIDURE_MEDIAINFO_PATH: &str = "/app/getmediainfo";
/// Default CGI command used by Novatek cameras to enable RTSP streaming.
pub const NOVATEK_RTSP_ENABLE_PATH: &str = "/?custom=1&cmd=3001&par=1";

const MAX_HEAD_BYTES: usize = 16 * 1024;
const MAX_WAKEUP_BODY_BYTES: usize = 64 * 1024;
const READ_POLL_SLICE: Duration = Duration::from_millis(250);

/// Result of calling a camera's HTTP CGI wakeup endpoint.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WakeupOutcome {
    /// HTTP status code if a valid HTTP response arrived.
    pub status: Option<u16>,
    /// Extracted RTSP stream URL if the CGI reply advertised one.
    pub discovered_rtsp_url: Option<String>,
    /// Redacted human-readable status note.
    pub note: String,
}

/// Parsed components of an `http://` or `https://` URL.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedHttpUrl {
    /// Lowercase URL scheme (`"http"` or `"https"`).
    pub scheme: String,
    /// Hostname or IPv4 literal.
    pub host: String,
    /// Target TCP port.
    pub port: u16,
    /// Request path and optional query string (starts with `'/'`).
    pub path_and_query: String,
    /// Optional embedded username.
    pub username: Option<String>,
    /// Optional embedded password (never logged).
    pub password: Option<String>,
}

impl ParsedHttpUrl {
    /// `Host` header value (`host` for default port, else `host:port`).
    #[must_use]
    pub fn host_header(&self) -> String {
        let is_default = (self.scheme == "http" && self.port == 80)
            || (self.scheme == "https" && self.port == 443);
        if is_default {
            self.host.clone()
        } else {
            format!("{}:{}", self.host, self.port)
        }
    }
}

/// Parsed HTTP response status line and relevant headers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct HttpResponseHead {
    pub status: u16,
    pub reason: String,
    pub content_type: Option<String>,
    pub content_length: Option<usize>,
    pub chunked: bool,
    pub connection_close: bool,
}

/// Parses `http://` or `https://` URL into host, port, path/query, and optional userinfo.
pub fn parse_http_url(url: &str) -> Result<ParsedHttpUrl, String> {
    let trimmed = url.trim();
    let (scheme, rest) = if let Some(r) = trimmed
        .strip_prefix("http://")
        .or_else(|| trimmed.strip_prefix("HTTP://"))
    {
        ("http".to_string(), r)
    } else if let Some(r) = trimmed
        .strip_prefix("https://")
        .or_else(|| trimmed.strip_prefix("HTTPS://"))
    {
        ("https".to_string(), r)
    } else {
        return Err(format!(
            "expected http:// or https:// URL, got {}",
            redact_url(trimmed)
        ));
    };

    let (authority, path_and_query) = match rest.find(['/', '?']) {
        Some(idx) => {
            let (auth, tail) = rest.split_at(idx);
            let pq = if tail.starts_with('?') {
                format!("/{tail}")
            } else {
                tail.to_string()
            };
            (auth, pq)
        }
        None => (rest, "/".to_string()),
    };

    let (userinfo, host_port) = match authority.rfind('@') {
        Some(idx) => (Some(&authority[..idx]), &authority[idx + 1..]),
        None => (None, authority),
    };

    let (username, password) = match userinfo {
        Some(info) => match info.split_once(':') {
            Some((u, p)) => (Some(u.to_string()), Some(p.to_string())),
            None => (Some(info.to_string()), None),
        },
        None => (None, None),
    };

    let default_port = if scheme == "https" { 443 } else { 80 };
    let (host, port) = parse_host_port(host_port, default_port)?;
    if host.is_empty() {
        return Err(format!("missing host in URL {}", redact_url(trimmed)));
    }

    Ok(ParsedHttpUrl {
        scheme,
        host,
        port,
        path_and_query,
        username,
        password,
    })
}

fn parse_host_port(host_port: &str, default_port: u16) -> Result<(String, u16), String> {
    if let Some(bracketed) = host_port.strip_prefix('[') {
        let Some((host, tail)) = bracketed.split_once(']') else {
            return Err("unclosed IPv6 host bracket".to_string());
        };
        let port = if let Some(p) = tail.strip_prefix(':') {
            p.parse::<u16>()
                .map_err(|_| format!("invalid port {p:?}"))?
        } else {
            default_port
        };
        return Ok((host.to_string(), port));
    }

    if let Some((host, port_str)) = host_port.rsplit_once(':') {
        let port = port_str
            .parse::<u16>()
            .map_err(|_| format!("invalid port {port_str:?}"))?;
        Ok((host.to_string(), port))
    } else {
        Ok((host_port.to_string(), default_port))
    }
}

/// Resolves `host:port` to a [`SocketAddr`], preferring IPv4 when `prefer_ipv4` is set
/// (needed when binding outgoing sockets to an [`Ipv4Addr`]).
pub fn resolve_socket_addr(host: &str, port: u16, prefer_ipv4: bool) -> Result<SocketAddr, String> {
    if let Ok(ipv4) = host.parse::<Ipv4Addr>() {
        return Ok(SocketAddr::V4(SocketAddrV4::new(ipv4, port)));
    }
    let addrs: Vec<SocketAddr> = (host, port)
        .to_socket_addrs()
        .map_err(|e| format!("could not resolve {host}:{port}: {e}"))?
        .collect();
    if prefer_ipv4 {
        if let Some(v4) = addrs.iter().find(|a| a.is_ipv4()).copied() {
            return Ok(v4);
        }
    }
    addrs
        .into_iter()
        .next()
        .ok_or_else(|| format!("no address found for {host}:{port}"))
}

/// Encodes `input` as standard RFC 4648 Base64.
#[must_use]
pub fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = u32::from(chunk[0]);
        let b1 = if chunk.len() > 1 {
            u32::from(chunk[1])
        } else {
            0
        };
        let b2 = if chunk.len() > 2 {
            u32::from(chunk[2])
        } else {
            0
        };
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(char::from(TABLE[((triple >> 18) & 0x3f) as usize]));
        out.push(char::from(TABLE[((triple >> 12) & 0x3f) as usize]));
        if chunk.len() > 1 {
            out.push(char::from(TABLE[((triple >> 6) & 0x3f) as usize]));
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(char::from(TABLE[(triple & 0x3f) as usize]));
        } else {
            out.push('=');
        }
    }
    out
}

/// Formats an HTTP `Basic` authorization header value (`Basic <base64>`).
#[must_use]
pub fn basic_auth_header(username: &str, password: &str) -> String {
    let raw = format!("{username}:{password}");
    format!("Basic {}", base64_encode(raw.as_bytes()))
}

/// Extracts the host portion of an `rtsp://` or `http(s)://` URL without credentials.
#[must_use]
pub fn extract_url_host(url: &str) -> Option<String> {
    let trimmed = url.trim();
    let (_, rest) = trimmed.split_once("://")?;
    let authority = rest.split(['/', '?', '#']).next()?;
    let host_port = authority.rsplit_once('@').map_or(authority, |(_, hp)| hp);
    if let Some(bracketed) = host_port.strip_prefix('[') {
        let (host, _) = bracketed.split_once(']')?;
        return (!host.is_empty()).then(|| host.to_string());
    }
    let host = host_port.split_once(':').map_or(host_port, |(h, _)| h);
    (!host.is_empty()).then(|| host.to_string())
}

/// Returns the default CGI wakeup URL for protocols that need one (`ViidureRtsp` / `NovatekRtsp`).
#[must_use]
pub fn default_wakeup_url(stream_url: &str, protocol: WifiCamProtocol) -> Option<String> {
    let host = extract_url_host(stream_url)?;
    match protocol {
        WifiCamProtocol::ViidureRtsp => Some(format!("http://{host}{VIIDURE_MEDIAINFO_PATH}")),
        WifiCamProtocol::NovatekRtsp => Some(format!("http://{host}{NOVATEK_RTSP_ENABLE_PATH}")),
        _ => None,
    }
}

/// Finds the end of an HTTP header block (`\r\n\r\n` or `\n\n`), returning `(header_end, body_start)`.
pub(super) fn find_header_end(buf: &[u8]) -> Option<(usize, usize)> {
    if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
        return Some((pos, pos + 4));
    }
    buf.windows(2)
        .position(|w| w == b"\n\n")
        .map(|pos| (pos, pos + 2))
}

/// Parses an HTTP status line and header block.
pub(super) fn parse_http_head(raw: &[u8]) -> Result<HttpResponseHead, String> {
    let text = String::from_utf8_lossy(raw);
    let mut lines = text.split('\n').map(|l| l.trim_end_matches('\r'));
    let status_line = lines
        .next()
        .ok_or_else(|| "empty HTTP response".to_string())?;
    let mut parts = status_line.splitn(3, ' ');
    let version = parts.next().unwrap_or_default();
    if !version.starts_with("HTTP/") {
        return Err(format!("unexpected HTTP response line {status_line:?}"));
    }
    let status = parts
        .next()
        .and_then(|s| s.parse::<u16>().ok())
        .ok_or_else(|| format!("invalid HTTP status in {status_line:?}"))?;
    let reason = parts.next().unwrap_or_default().trim().to_string();

    let mut content_type = None;
    let mut content_length = None;
    let mut chunked = false;
    let mut connection_close = false;

    for line in lines {
        let Some((name, val)) = line.split_once(':') else {
            continue;
        };
        let key = name.trim().to_ascii_lowercase();
        let val = val.trim();
        match key.as_str() {
            "content-type" => content_type = Some(val.to_string()),
            "content-length" => {
                if let Ok(len) = val.parse::<usize>() {
                    content_length = Some(len);
                }
            }
            "transfer-encoding" => {
                if val.to_ascii_lowercase().contains("chunked") {
                    chunked = true;
                }
            }
            "connection" if val.to_ascii_lowercase().contains("close") => {
                connection_close = true;
            }
            _ => {}
        }
    }

    Ok(HttpResponseHead {
        status,
        reason,
        content_type,
        content_length,
        chunked,
        connection_close,
    })
}

/// Reads an HTTP response header from `stream` up to `deadline`. Returns `(head, initial_body_bytes)`.
pub(super) fn read_http_head(
    stream: &mut TcpStream,
    deadline: Instant,
) -> Result<(HttpResponseHead, Vec<u8>), String> {
    let mut buf = Vec::with_capacity(1024);
    let mut chunk = [0u8; 1024];
    loop {
        if let Some((head_end, body_start)) = find_header_end(&buf) {
            let head = parse_http_head(&buf[..head_end])?;
            let tail = buf[body_start..].to_vec();
            return Ok((head, tail));
        }
        if buf.len() >= MAX_HEAD_BYTES {
            return Err("HTTP response headers exceeded 16 KB".to_string());
        }
        let now = Instant::now();
        if now >= deadline {
            return Err("timed out waiting for HTTP response headers".to_string());
        }
        let wait = deadline.saturating_duration_since(now).min(READ_POLL_SLICE);
        let _ = stream.set_read_timeout(Some(wait));
        match stream.read(&mut chunk) {
            Ok(0) => return Err("camera closed connection before sending HTTP headers".to_string()),
            Ok(n) => buf.extend_from_slice(&chunk[..n]),
            Err(e)
                if matches!(
                    e.kind(),
                    ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted
                ) => {}
            Err(e) => return Err(format!("HTTP read error: {e}")),
        }
    }
}

/// Reads an HTTP response body into `Vec<u8>` according to `Content-Length` or `chunked` framing.
pub(super) fn read_http_body(
    stream: &mut TcpStream,
    head: &HttpResponseHead,
    initial: Vec<u8>,
    max_bytes: usize,
    deadline: Instant,
) -> Result<Vec<u8>, String> {
    if head.chunked {
        return read_chunked_body(stream, initial, max_bytes, deadline);
    }
    let mut body = initial;
    if body.len() > max_bytes {
        return Err(format!("HTTP body exceeded {max_bytes} byte limit"));
    }
    if let Some(expected) = head.content_length {
        if expected > max_bytes {
            return Err(format!(
                "HTTP Content-Length {expected} exceeds {max_bytes}"
            ));
        }
        while body.len() < expected {
            if !read_more_into(stream, &mut body, max_bytes, deadline)? {
                return Err("camera closed connection mid-frame".to_string());
            }
        }
        body.truncate(expected);
        return Ok(body);
    }
    while Instant::now() < deadline {
        if !read_more_into(stream, &mut body, max_bytes, deadline)? {
            break;
        }
    }
    Ok(body)
}

fn read_more_into(
    stream: &mut TcpStream,
    buf: &mut Vec<u8>,
    max_bytes: usize,
    deadline: Instant,
) -> Result<bool, String> {
    let now = Instant::now();
    if now >= deadline {
        return Err("timed out reading HTTP response body".to_string());
    }
    let wait = deadline.saturating_duration_since(now).min(READ_POLL_SLICE);
    let _ = stream.set_read_timeout(Some(wait));
    let mut tmp = [0u8; 8192];
    match stream.read(&mut tmp) {
        Ok(0) => Ok(false),
        Ok(n) => {
            if buf.len().saturating_add(n) > max_bytes {
                return Err(format!("HTTP body exceeded {max_bytes} byte limit"));
            }
            buf.extend_from_slice(&tmp[..n]);
            Ok(true)
        }
        Err(e)
            if matches!(
                e.kind(),
                ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted
            ) =>
        {
            Ok(true)
        }
        Err(e) => Err(format!("HTTP read failed: {e}")),
    }
}

fn read_chunked_body(
    stream: &mut TcpStream,
    mut raw: Vec<u8>,
    max_bytes: usize,
    deadline: Instant,
) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    let mut cursor = 0usize;
    loop {
        while find_crlf(&raw[cursor..]).is_none() {
            if !read_more_into(stream, &mut raw, max_bytes.saturating_add(4096), deadline)? {
                return Err("truncated chunked HTTP response".to_string());
            }
        }
        let line_rel = find_crlf(&raw[cursor..]).unwrap_or(0);
        let size_line = String::from_utf8_lossy(&raw[cursor..cursor + line_rel]);
        let hex = size_line.split(';').next().unwrap_or_default().trim();
        let size = usize::from_str_radix(hex, 16)
            .map_err(|_| format!("invalid HTTP chunk size {hex:?}"))?;
        cursor += line_rel + 2;
        if size == 0 {
            return Ok(out);
        }
        if out.len().saturating_add(size) > max_bytes {
            return Err(format!("chunked HTTP body exceeded {max_bytes} byte limit"));
        }
        while raw.len() < cursor + size + 2 {
            if !read_more_into(stream, &mut raw, max_bytes.saturating_add(4096), deadline)? {
                return Err("truncated chunked HTTP payload".to_string());
            }
        }
        out.extend_from_slice(&raw[cursor..cursor + size]);
        cursor += size + 2;
        if cursor > 8192 {
            raw.drain(..cursor);
            cursor = 0;
        }
    }
}

fn find_crlf(slice: &[u8]) -> Option<usize> {
    slice.windows(2).position(|w| w == b"\r\n")
}

/// Parses a Novatek XML CGI `<Status>N</Status>` code when present.
#[must_use]
pub fn parse_novatek_status(body: &str) -> Option<i32> {
    let lower = body.to_ascii_lowercase();
    let start = lower.find("<status>")? + "<status>".len();
    let end = lower[start..].find("</status>")?;
    body[start..start + end].trim().parse::<i32>().ok()
}

/// Extracts an advertised `rtsp://` stream URL or port/path hint from a Viidure `/app/getmediainfo`
/// JSON or Novatek XML CGI reply.
#[must_use]
pub fn extract_rtsp_url_from_cgi(default_host: &str, body: &str) -> Option<String> {
    if let Ok(json) = serde_json::from_str::<serde_json::Value>(body.trim()) {
        if let Some(url) = extract_rtsp_from_json(&json, default_host) {
            return Some(url);
        }
    }
    if let Some(url) = scan_rtsp_literal(body) {
        return Some(url);
    }
    extract_rtsp_port_hint(default_host, body)
}

fn extract_rtsp_from_json(value: &serde_json::Value, default_host: &str) -> Option<String> {
    if let Some(literal) = find_rtsp_literal_in_json(value) {
        return Some(literal);
    }
    let obj = collect_json_fields(value);
    let mut port: Option<u16> = None;
    let mut path: Option<String> = None;
    let mut saw_rtsp_hint = false;

    for (key, val) in &obj {
        let k = key.to_ascii_lowercase();
        if k.contains("rtsp") {
            saw_rtsp_hint = true;
        }
        match k.as_str() {
            "rtsp_port" | "rtspport" | "port" => {
                if let Some(p) = json_as_port(val) {
                    if k != "port" || matches!(p, 554 | 5000 | 8554 | 8080) {
                        port = Some(p);
                    }
                }
            }
            "rtsp" => {
                if let Some(p) = json_as_port(val).filter(|&p| p >= 80) {
                    port = Some(p);
                } else if let Some(s) = val.as_str() {
                    if s.starts_with('/') {
                        path = Some(s.to_string());
                    }
                }
            }
            "rtsp_path" | "rtsppath" | "stream_path" | "streampath" | "path" => {
                if let Some(s) = val.as_str().map(str::trim).filter(|s| !s.is_empty()) {
                    path = Some(if s.starts_with('/') {
                        s.to_string()
                    } else {
                        format!("/{s}")
                    });
                }
            }
            _ => {}
        }
    }

    if !saw_rtsp_hint && port.is_none() {
        return None;
    }
    let port = port?;
    let host = default_host.trim();
    if host.is_empty() {
        return None;
    }
    let path = path.unwrap_or_else(|| "/".to_string());
    Some(format!("rtsp://{host}:{port}{path}"))
}

fn find_rtsp_literal_in_json(value: &serde_json::Value) -> Option<String> {
    match value {
        serde_json::Value::String(s) => scan_rtsp_literal(s),
        serde_json::Value::Array(arr) => arr.iter().find_map(find_rtsp_literal_in_json),
        serde_json::Value::Object(map) => map.values().find_map(find_rtsp_literal_in_json),
        _ => None,
    }
}

fn collect_json_fields(value: &serde_json::Value) -> Vec<(&str, &serde_json::Value)> {
    let mut out = Vec::new();
    if let Some(map) = value.as_object() {
        for (k, v) in map {
            out.push((k.as_str(), v));
            if v.is_object() {
                out.extend(collect_json_fields(v));
            }
        }
    }
    out
}

fn json_as_port(val: &serde_json::Value) -> Option<u16> {
    if let Some(n) = val.as_u64() {
        return u16::try_from(n).ok().filter(|&p| p > 0);
    }
    val.as_str()
        .and_then(|s| s.trim().parse::<u16>().ok())
        .filter(|&p| p > 0)
}

fn scan_rtsp_literal(text: &str) -> Option<String> {
    let lower = text.to_ascii_lowercase();
    let idx = lower.find("rtsp://")?;
    let tail = &text[idx..];
    let end = tail
        .find(|c: char| {
            c.is_whitespace() || matches!(c, '"' | '\'' | '<' | '>' | ',' | '}' | ']' | ')')
        })
        .unwrap_or(tail.len());
    let candidate = tail[..end].trim();
    if candidate.len() > "rtsp://".len() {
        Some(format!("rtsp://{}", &candidate["rtsp://".len()..]))
    } else {
        None
    }
}

fn extract_rtsp_port_hint(default_host: &str, body: &str) -> Option<String> {
    let host = default_host.trim();
    if host.is_empty() {
        return None;
    }
    let lower = body.to_ascii_lowercase();
    for tag in ["<rtspport>", "<rtsp_port>"] {
        if let Some(start) = lower.find(tag) {
            let after = &body[start + tag.len()..];
            let digits: String = after
                .trim_start()
                .chars()
                .take_while(char::is_ascii_digit)
                .collect();
            if let Ok(port) = digits.parse::<u16>() {
                if port > 0 {
                    return Some(format!("rtsp://{host}:{port}/"));
                }
            }
        }
    }
    for prefix in ["rtsp_port=", "rtsp_port:", "rtsp port=", "rtsp port:"] {
        if let Some(start) = lower.find(prefix) {
            let after = body[start + prefix.len()..].trim_start();
            let digits: String = after.chars().take_while(char::is_ascii_digit).collect();
            if let Ok(port) = digits.parse::<u16>() {
                if port > 0 {
                    return Some(format!("rtsp://{host}:{port}/"));
                }
            }
        }
    }
    None
}

/// Runs a fast HTTP GET CGI wakeup (bounded by `timeout`, typically `<= 1.5 s`) over optional
/// `bind_addr`, returning the HTTP status and any discovered RTSP URL.
pub fn run_wakeup(
    wakeup_url: &str,
    bind_addr: Option<Ipv4Addr>,
    auth: Option<(&str, &str)>,
    timeout: Duration,
) -> Result<WakeupOutcome, String> {
    let parsed = parse_http_url(wakeup_url)?;
    if parsed.scheme == "https" {
        return Err("HTTPS wakeup URLs are not supported over plain TCP".to_string());
    }
    let deadline = Instant::now() + timeout;
    let addr = resolve_socket_addr(&parsed.host, parsed.port, bind_addr.is_some())?;
    let mut stream = actioncam_connect::connect(addr, bind_addr, timeout)
        .map_err(|e| format!("wakeup connect to {} failed: {e}", redact_url(wakeup_url)))?;
    let _ = stream.set_write_timeout(Some(timeout));

    let mut req = format!(
        "GET {} HTTP/1.1\r\nHost: {}\r\nUser-Agent: lumap/1.0\r\nAccept: */*\r\nConnection: close\r\n",
        parsed.path_and_query,
        parsed.host_header()
    );
    let effective_auth = auth.or_else(|| {
        parsed
            .username
            .as_deref()
            .map(|u| (u, parsed.password.as_deref().unwrap_or("")))
    });
    if let Some((user, pass)) = effective_auth {
        if !user.is_empty() || !pass.is_empty() {
            let _ = write!(req, "Authorization: {}\r\n", basic_auth_header(user, pass));
        }
    }
    req.push_str("\r\n");

    stream
        .write_all(req.as_bytes())
        .map_err(|e| format!("wakeup write failed: {e}"))?;
    let (head, initial) = read_http_head(&mut stream, deadline)?;
    let body_bytes = read_http_body(&mut stream, &head, initial, MAX_WAKEUP_BODY_BYTES, deadline)
        .unwrap_or_default();
    let body_text = String::from_utf8_lossy(&body_bytes);
    let discovered_rtsp_url = extract_rtsp_url_from_cgi(&parsed.host, &body_text);
    let note = if let Some(status) = parse_novatek_status(&body_text) {
        format!("HTTP {} (CGI status {status})", head.status)
    } else {
        format!("HTTP {} {}", head.status, head.reason)
            .trim()
            .to_string()
    };

    Ok(WakeupOutcome {
        status: Some(head.status),
        discovered_rtsp_url,
        note,
    })
}

/// Runs an explicit or protocol-implied CGI wakeup non-fatally before opening the stream.
///
/// `auth` is the password typed for the camera at `stream_url`. It goes with the wake-up only
/// when the wake-up URL is that camera ([`CameraOrigin::allows`]); a wake-up a show file points
/// at any other host is still sent, because waking the camera is what it is for, but without the
/// password. An RTSP address the reply announces on another host is dropped.
pub fn maybe_wakeup(
    explicit_wakeup_url: Option<&str>,
    stream_url: &str,
    protocol: WifiCamProtocol,
    bind_addr: Option<Ipv4Addr>,
    auth: Option<(&str, &str)>,
) -> Option<WakeupOutcome> {
    let url = explicit_wakeup_url
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .or_else(|| default_wakeup_url(stream_url, protocol))?;
    let camera = CameraOrigin::of(stream_url);
    let to_camera = camera.as_ref().is_some_and(|c| c.allows(&url));
    if auth.is_some() && !to_camera {
        log::info!(
            "netcam wakeup {} is not the camera's own address; sent without the camera password",
            redact_url(&url)
        );
    }
    let auth = auth.filter(|_| to_camera);
    match run_wakeup(&url, bind_addr, auth, DEFAULT_WAKEUP_TIMEOUT) {
        Ok(mut outcome) => {
            let elsewhere = outcome
                .discovered_rtsp_url
                .as_deref()
                .is_some_and(|u| !camera.as_ref().is_some_and(|c| c.same_host(u)));
            if elsewhere {
                log::info!(
                    "netcam wakeup {} named a stream on another host; ignored",
                    redact_url(&url)
                );
                outcome.discovered_rtsp_url = None;
            }
            log::debug!("netcam wakeup {}: {}", redact_url(&url), outcome.note);
            Some(outcome)
        }
        Err(err) => {
            log::debug!(
                "netcam wakeup {} skipped/non-fatal: {err}",
                redact_url(&url)
            );
            None
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    #[test]
    fn parses_viidure_getmediainfo_json_variants() {
        let direct = r#"{"result":0,"rtsp":"rtsp://192.168.169.1:5000/","fps":30}"#;
        assert_eq!(
            extract_rtsp_url_from_cgi("192.168.169.1", direct).as_deref(),
            Some("rtsp://192.168.169.1:5000/")
        );

        let escaped = r#"{"info":{"rtsp":"rtsp:\/\/192.168.169.1:5000\/livestream\/1"}}"#;
        assert_eq!(
            extract_rtsp_url_from_cgi("192.168.169.1", escaped).as_deref(),
            Some("rtsp://192.168.169.1:5000/livestream/1")
        );

        let port_and_path = r#"{"rtsp_port":5000,"rtsp_path":"/live","status":0}"#;
        assert_eq!(
            extract_rtsp_url_from_cgi("192.168.169.1", port_and_path).as_deref(),
            Some("rtsp://192.168.169.1:5000/live")
        );

        let port_only = r#"{"port":"5000","rtsp":"1"}"#;
        assert_eq!(
            extract_rtsp_url_from_cgi("192.168.169.1", port_only).as_deref(),
            Some("rtsp://192.168.169.1:5000/")
        );
    }

    #[test]
    fn parses_novatek_xml_cgi_replies() {
        let xml_ok = "<?xml version=\"1.0\" encoding=\"UTF-8\" ?>\n<Function><Cmd>3001</Cmd><Status>0</Status></Function>";
        assert_eq!(parse_novatek_status(xml_ok), Some(0));
        assert_eq!(extract_rtsp_url_from_cgi("192.168.1.254", xml_ok), None);

        let xml_url = "<Function><Cmd>2019</Cmd><Status>0</Status><Value>rtsp://192.168.1.254/live</Value></Function>";
        assert_eq!(
            extract_rtsp_url_from_cgi("192.168.1.254", xml_url).as_deref(),
            Some("rtsp://192.168.1.254/live")
        );

        let xml_port = "<Function><RtspPort>554</RtspPort></Function>";
        assert_eq!(
            extract_rtsp_url_from_cgi("192.168.1.254", xml_port).as_deref(),
            Some("rtsp://192.168.1.254:554/")
        );
    }

    #[test]
    fn default_wakeup_url_matches_protocol() {
        assert_eq!(
            default_wakeup_url("rtsp://192.168.169.1:5000/", WifiCamProtocol::ViidureRtsp)
                .as_deref(),
            Some("http://192.168.169.1/app/getmediainfo")
        );
        assert_eq!(
            default_wakeup_url("rtsp://192.168.1.254/live", WifiCamProtocol::NovatekRtsp)
                .as_deref(),
            Some("http://192.168.1.254/?custom=1&cmd=3001&par=1")
        );
        assert_eq!(
            default_wakeup_url("rtsp://192.168.1.50:554/stream1", WifiCamProtocol::Rtsp),
            None
        );
    }

    #[test]
    fn loopback_wakeup_fetches_and_extracts_rtsp_url_and_is_non_fatal_when_closed() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            let (mut sock, _) = listener.accept().unwrap();
            let mut req = [0u8; 512];
            let _ = sock.read(&mut req);
            let body = br#"{"rtsp":"rtsp://127.0.0.1:5000/live","status":0}"#;
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            sock.write_all(resp.as_bytes()).unwrap();
            sock.write_all(body).unwrap();
        });

        let wakeup_url = format!("http://127.0.0.1:{}/app/getmediainfo", addr.port());
        let outcome = run_wakeup(
            &wakeup_url,
            Some(Ipv4Addr::LOCALHOST),
            None,
            DEFAULT_WAKEUP_TIMEOUT,
        )
        .unwrap();
        assert_eq!(outcome.status, Some(200));
        assert_eq!(
            outcome.discovered_rtsp_url.as_deref(),
            Some("rtsp://127.0.0.1:5000/live")
        );
        server.join().unwrap();

        // Closed port is non-fatal in maybe_wakeup.
        let closed = TcpListener::bind("127.0.0.1:0").unwrap();
        let closed_port = closed.local_addr().unwrap().port();
        drop(closed);
        let dead_url = format!("http://127.0.0.1:{closed_port}/app/getmediainfo");
        assert!(maybe_wakeup(
            Some(&dead_url),
            "rtsp://127.0.0.1:5000/",
            WifiCamProtocol::ViidureRtsp,
            Some(Ipv4Addr::LOCALHOST),
            None,
        )
        .is_none());
    }
}
