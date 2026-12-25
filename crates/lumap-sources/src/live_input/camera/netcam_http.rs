//! Pure-Rust HTTP MJPEG (`multipart/x-mixed-replace`) and HTTP JPEG snapshot readers.

use super::super::actioncam_connect;
use super::super::netcam_moves::{redirect_refused_message, REDIRECT_REFUSED_MSG};
use super::super::netcam_wakeup::{
    basic_auth_header, read_http_head, resolve_socket_addr, HttpResponseHead, ParsedHttpUrl,
};
use super::super::{lock, Slot};
use super::{CameraCredentials, MetadataEntry, NetCamConfig, AUTH_REQUIRED_MSG, MAX_FRAME_BYTES};
use crate::Frame;
use std::fmt::Write as _;
use std::io::{ErrorKind, Read, Write};
use std::net::{Ipv4Addr, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const READ_POLL_SLICE: Duration = Duration::from_millis(250);

pub(super) fn open_http_socket(
    parsed: &ParsedHttpUrl,
    bind_addr: Option<Ipv4Addr>,
    creds: Option<&CameraCredentials>,
    accept: &str,
    keep_alive: bool,
    connect_timeout: Duration,
    head_timeout: Duration,
) -> Result<(TcpStream, HttpResponseHead, Vec<u8>), String> {
    let addr = resolve_socket_addr(&parsed.host, parsed.port, bind_addr.is_some())?;
    let mut stream = actioncam_connect::connect(addr, bind_addr, connect_timeout)
        .map_err(|e| format!("could not connect to {}:{}: {e}", parsed.host, parsed.port))?;
    let _ = stream.set_nodelay(true);
    let _ = stream.set_write_timeout(Some(connect_timeout));
    send_http_get(&mut stream, parsed, creds, accept, keep_alive)?;
    let (head, initial) = read_http_head(&mut stream, Instant::now() + head_timeout)?;
    if matches!(head.status, 401 | 403) {
        return Err(AUTH_REQUIRED_MSG.to_string());
    }
    if (300..400).contains(&head.status) {
        return Err(redirect_refused_message(
            head.status,
            head.location.as_deref(),
        ));
    }
    if !(200..300).contains(&head.status) {
        return Err(format!(
            "Camera answered HTTP {} {}",
            head.status,
            head.reason.trim()
        ));
    }
    Ok((stream, head, initial))
}

pub(super) fn send_http_get(
    stream: &mut TcpStream,
    parsed: &ParsedHttpUrl,
    creds: Option<&CameraCredentials>,
    accept: &str,
    keep_alive: bool,
) -> Result<(), String> {
    let conn = if keep_alive { "keep-alive" } else { "close" };
    let target_pq = if parsed.path_and_query.contains("=***") {
        if let Some(c) = creds {
            let full = format!("http://{}{}", parsed.host_header(), parsed.path_and_query);
            let filled =
                lumap_core::project::inject_url_credentials(&full, &c.username, &c.password);
            filled
                .split_once("://")
                .and_then(|(_, rest)| rest.find('/').map(|i| rest[i..].to_string()))
                .unwrap_or_else(|| parsed.path_and_query.clone())
        } else {
            parsed.path_and_query.clone()
        }
    } else {
        parsed.path_and_query.clone()
    };
    let mut req = format!(
        "GET {target_pq} HTTP/1.1\r\nHost: {}\r\nUser-Agent: lumap/1.0\r\nAccept: {accept}\r\nConnection: {conn}\r\n",
        parsed.host_header()
    );
    if !parsed.path_and_query.contains("=***") {
        if let Some(c) = creds.filter(|c| !c.username.is_empty() || !c.password.is_empty()) {
            let _ = write!(
                req,
                "Authorization: {}\r\n",
                basic_auth_header(&c.username, &c.password)
            );
        }
    }
    req.push_str("\r\n");
    stream
        .write_all(req.as_bytes())
        .map_err(|e| format!("HTTP request write failed: {e}"))
}

pub(super) fn is_mjpeg_content_type(ct: Option<&str>) -> bool {
    let Some(ct) = ct else {
        return false;
    };
    let lower = ct.to_ascii_lowercase();
    lower.contains("multipart/x-mixed-replace") || lower.contains("mjpeg")
}

/// True for the kinds of answer that are a list of other addresses (HLS, DASH).
pub(super) fn is_playlist_content_type(ct: Option<&str>) -> bool {
    ct.is_some_and(|ct| {
        let lower = ct.to_ascii_lowercase();
        lower.contains("mpegurl") || lower.contains("dash+xml")
    })
}

pub(super) fn is_jpeg_content_type(ct: Option<&str>) -> bool {
    let Some(ct) = ct else {
        return false;
    };
    let lower = ct.to_ascii_lowercase();
    lower.contains("image/jpeg") || lower.contains("image/jpg")
}

pub(super) fn decode_jpeg_to_frame(jpeg: &[u8]) -> Result<Arc<Frame>, String> {
    let rgba = super::decode_capped_jpeg(jpeg)?;
    let (width, height) = rgba.dimensions();
    Ok(Arc::new(Frame {
        width,
        height,
        rgba: rgba.into_raw(),
    }))
}

#[derive(Default)]
struct ChunkedUnwrapper {
    raw: Vec<u8>,
    remaining: usize,
    need_crlf: bool,
    eof: bool,
}

impl ChunkedUnwrapper {
    fn push(&mut self, bytes: &[u8], out: &mut Vec<u8>) -> Result<(), String> {
        self.raw.extend_from_slice(bytes);
        if self.raw.len() > MAX_FRAME_BYTES.saturating_add(64 * 1024) {
            return Err("chunked MJPEG stream exceeded 16 MB frame buffer".to_string());
        }
        loop {
            if self.eof {
                return Ok(());
            }
            if self.need_crlf {
                if self.raw.len() < 2 {
                    return Ok(());
                }
                if &self.raw[..2] == b"\r\n" {
                    self.raw.drain(..2);
                }
                self.need_crlf = false;
            }
            if self.remaining > 0 {
                let take = self.remaining.min(self.raw.len());
                if take == 0 {
                    return Ok(());
                }
                out.extend_from_slice(&self.raw[..take]);
                self.raw.drain(..take);
                self.remaining -= take;
                if self.remaining == 0 {
                    self.need_crlf = true;
                }
                continue;
            }
            let Some(pos) = self.raw.windows(2).position(|w| w == b"\r\n") else {
                return Ok(());
            };
            let line = String::from_utf8_lossy(&self.raw[..pos]).into_owned();
            self.raw.drain(..pos + 2);
            let hex = line.split(';').next().unwrap_or_default().trim();
            if hex.is_empty() {
                continue;
            }
            let size = usize::from_str_radix(hex, 16)
                .map_err(|_| format!("invalid HTTP chunk size {hex:?}"))?;
            if size == 0 {
                self.eof = true;
                return Ok(());
            }
            self.remaining = size;
        }
    }
}

/// Extracts the next JPEG (`FF D8 .. FF D9`) from a multipart MJPEG byte stream while enforcing
/// [`MAX_FRAME_BYTES`]. Returns `Ok(None)` when more bytes are needed.
pub(super) fn extract_next_jpeg(buf: &mut Vec<u8>) -> Result<Option<Vec<u8>>, String> {
    if buf.len() > MAX_FRAME_BYTES {
        return Err("MJPEG frame exceeded 16 MB limit".to_string());
    }
    let Some(soi) = buf.windows(2).position(|w| w == [0xFF, 0xD8]) else {
        if buf.len() > 8192 {
            let keep = usize::from(buf.last() == Some(&0xFF));
            let drop_len = buf.len() - keep;
            buf.drain(..drop_len);
        }
        return Ok(None);
    };
    let declared_len = parse_multipart_content_length(&buf[..soi]);
    if soi > 0 {
        buf.drain(..soi);
    }
    if let Some(len) = declared_len {
        if len > MAX_FRAME_BYTES {
            return Err("MJPEG part Content-Length exceeded 16 MB limit".to_string());
        }
        if len >= 4 {
            if buf.len() < len {
                return Ok(None);
            }
            let frame: Vec<u8> = buf.drain(..len).collect();
            return Ok(Some(frame));
        }
    }
    let Some(end) = find_jpeg_end(buf) else {
        return Ok(None);
    };
    let frame: Vec<u8> = buf.drain(..end).collect();
    Ok(Some(frame))
}

fn parse_multipart_content_length(header_bytes: &[u8]) -> Option<usize> {
    let text = String::from_utf8_lossy(header_bytes);
    for line in text.lines().rev() {
        if let Some((name, val)) = line.split_once(':') {
            if name.trim().eq_ignore_ascii_case("content-length") {
                return val.trim().parse::<usize>().ok();
            }
        }
    }
    None
}

fn find_jpeg_end(buf: &[u8]) -> Option<usize> {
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
            if i + 3 >= buf.len() {
                return None;
            }
            let seg_len = usize::from(u16::from_be_bytes([buf[i + 2], buf[i + 3]]));
            if seg_len < 2 {
                return fallback_eoi(&buf[i + 2..]).map(|p| i + 2 + p);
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
            if i + 1 >= buf.len() {
                return None;
            }
            continue;
        }
        if i + 3 >= buf.len() {
            return None;
        }
        let seg_len = usize::from(u16::from_be_bytes([buf[i + 2], buf[i + 3]]));
        if seg_len < 2 {
            return fallback_eoi(&buf[i + 2..]).map(|p| i + 2 + p);
        }
        i += 2 + seg_len;
    }
    None
}

fn fallback_eoi(slice: &[u8]) -> Option<usize> {
    slice
        .windows(2)
        .position(|w| w == [0xFF, 0xD9])
        .map(|p| p + 2)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn run_mjpeg_loop(
    mut stream: TcpStream,
    head: &HttpResponseHead,
    initial: &[u8],
    stall: Duration,
    start_timeout: Duration,
    slot: &Slot,
    stop: &AtomicBool,
    metadata: &MetadataEntry,
    mut first_tx: Option<std::sync::mpsc::Sender<Result<(u32, u32), String>>>,
) {
    let _ = stream.set_read_timeout(Some(READ_POLL_SLICE));
    let mut chunker = ChunkedUnwrapper::default();
    let mut buf = Vec::with_capacity(64 * 1024);
    if head.chunked {
        if let Err(err) = chunker.push(initial, &mut buf) {
            finish_mjpeg_error(slot, &mut first_tx, err);
            return;
        }
    } else {
        buf.extend_from_slice(initial);
    }

    let mut tmp = [0u8; 16 * 1024];
    let mut heard = Instant::now();
    let started = Instant::now();

    loop {
        while let Some(jpeg) = match extract_next_jpeg(&mut buf) {
            Ok(frame) => frame,
            Err(err) => {
                finish_mjpeg_error(slot, &mut first_tx, err);
                return;
            }
        } {
            match decode_jpeg_to_frame(&jpeg) {
                Ok(frame) => {
                    let size = (frame.width, frame.height);
                    metadata.record_frame(size.0, size.1);
                    slot.publish(frame);
                    if let Some(tx) = first_tx.take() {
                        let _ = tx.send(Ok(size));
                    }
                }
                Err(e) => log::debug!("netcam mjpeg: skipped frame: {e}"),
            }
        }
        if stop.load(Ordering::Acquire) {
            return;
        }
        match stream.read(&mut tmp) {
            Ok(0) => {
                finish_mjpeg_error(slot, &mut first_tx, "MJPEG stream ended".to_string());
                return;
            }
            Ok(n) => {
                heard = Instant::now();
                if head.chunked {
                    if let Err(err) = chunker.push(&tmp[..n], &mut buf) {
                        finish_mjpeg_error(slot, &mut first_tx, err);
                        return;
                    }
                } else {
                    buf.extend_from_slice(&tmp[..n]);
                }
            }
            Err(e)
                if matches!(
                    e.kind(),
                    ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted
                ) =>
            {
                let limit = if first_tx.is_some() {
                    start_timeout
                } else {
                    stall
                };
                if heard.elapsed() >= limit || (first_tx.is_some() && started.elapsed() >= limit) {
                    finish_mjpeg_error(
                        slot,
                        &mut first_tx,
                        format!("camera sent no MJPEG frame for {} seconds", limit.as_secs()),
                    );
                    return;
                }
            }
            Err(e) => {
                finish_mjpeg_error(slot, &mut first_tx, format!("MJPEG stream lost: {e}"));
                return;
            }
        }
    }
}

fn finish_mjpeg_error(
    slot: &Slot,
    first_tx: &mut Option<std::sync::mpsc::Sender<Result<(u32, u32), String>>>,
    why: String,
) {
    if let Some(tx) = first_tx.take() {
        let _ = tx.send(Err(why.clone()));
    }
    slot.fail(why);
}

#[allow(clippy::too_many_arguments)]
pub(super) fn run_snapshot_loop(
    parsed: &ParsedHttpUrl,
    bind_addr: Option<Ipv4Addr>,
    creds: Option<&CameraCredentials>,
    mut conn: Option<TcpStream>,
    cfg: &NetCamConfig,
    slot: &Slot,
    stop: &AtomicBool,
    metadata: &MetadataEntry,
    sock_handle: &Mutex<Option<TcpStream>>,
) {
    let mut last_ok = Instant::now();
    while !stop.load(Ordering::Acquire) {
        let tick_start = Instant::now();
        match fetch_one_snapshot(parsed, bind_addr, creds, &mut conn, cfg, sock_handle) {
            Ok(frame) => {
                last_ok = Instant::now();
                metadata.record_frame(frame.width, frame.height);
                slot.publish(frame);
            }
            Err(why) => {
                conn = None;
                *lock(sock_handle) = None;
                if why == AUTH_REQUIRED_MSG || why.contains(REDIRECT_REFUSED_MSG) {
                    slot.fail(why);
                    return;
                }
                if last_ok.elapsed() >= cfg.stall_timeout {
                    slot.fail(why);
                    return;
                }
            }
        }
        let elapsed = tick_start.elapsed();
        let mut remain = cfg.snapshot_interval.saturating_sub(elapsed);
        while !remain.is_zero() && !stop.load(Ordering::Acquire) {
            let step = remain.min(Duration::from_millis(15));
            std::thread::sleep(step);
            remain = remain.saturating_sub(step);
        }
    }
    *lock(sock_handle) = None;
}

fn fetch_one_snapshot(
    parsed: &ParsedHttpUrl,
    bind_addr: Option<Ipv4Addr>,
    creds: Option<&CameraCredentials>,
    conn: &mut Option<TcpStream>,
    cfg: &NetCamConfig,
    sock_handle: &Mutex<Option<TcpStream>>,
) -> Result<Arc<Frame>, String> {
    let deadline = Instant::now() + cfg.start_timeout;
    let mut stream = if let Some(existing) = conn.take() {
        existing
    } else {
        let addr = resolve_socket_addr(&parsed.host, parsed.port, bind_addr.is_some())?;
        let s = actioncam_connect::connect(addr, bind_addr, cfg.connect_timeout)
            .map_err(|e| format!("snapshot connect failed: {e}"))?;
        let _ = s.set_nodelay(true);
        let _ = s.set_write_timeout(Some(cfg.connect_timeout));
        *lock(sock_handle) = s.try_clone().ok();
        s
    };

    if send_http_get(&mut stream, parsed, creds, "image/jpeg, */*", true).is_err() {
        let addr = resolve_socket_addr(&parsed.host, parsed.port, bind_addr.is_some())?;
        stream = actioncam_connect::connect(addr, bind_addr, cfg.connect_timeout)
            .map_err(|e| format!("snapshot reconnect failed: {e}"))?;
        let _ = stream.set_nodelay(true);
        let _ = stream.set_write_timeout(Some(cfg.connect_timeout));
        *lock(sock_handle) = stream.try_clone().ok();
        send_http_get(&mut stream, parsed, creds, "image/jpeg, */*", true)?;
    }

    let (head, initial) = read_http_head(&mut stream, deadline)?;
    if matches!(head.status, 401 | 403) {
        return Err(AUTH_REQUIRED_MSG.to_string());
    }
    if (300..400).contains(&head.status) {
        return Err(redirect_refused_message(
            head.status,
            head.location.as_deref(),
        ));
    }
    if !(200..300).contains(&head.status) {
        return Err(format!(
            "Camera answered HTTP {} {}",
            head.status, head.reason
        ));
    }
    let body = super::super::netcam_wakeup::read_http_body(
        &mut stream,
        &head,
        initial,
        MAX_FRAME_BYTES,
        deadline,
    )?;
    let frame = decode_jpeg_to_frame(&body)?;
    if !head.connection_close && head.content_length.is_some() {
        *conn = Some(stream);
    }
    Ok(frame)
}
