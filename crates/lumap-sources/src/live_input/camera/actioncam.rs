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

// Standard RFC 2435 Appendix A / ITU-T.81 luminance & chrominance quant tables (Q = 50 baseline).
const STD_LUMA_QUANT: [u8; 64] = [
    16, 11, 10, 16, 24, 40, 51, 61, 12, 12, 14, 19, 26, 58, 60, 55, 14, 13, 16, 24, 40, 57, 69, 56,
    14, 17, 22, 29, 51, 87, 80, 62, 18, 22, 37, 56, 68, 109, 103, 77, 24, 35, 55, 64, 81, 104, 113,
    92, 49, 64, 78, 87, 103, 121, 120, 101, 72, 92, 95, 98, 112, 100, 103, 99,
];

const STD_CHROMA_QUANT: [u8; 64] = [
    17, 18, 24, 47, 99, 99, 99, 99, 18, 21, 26, 66, 99, 99, 99, 99, 24, 26, 56, 99, 99, 99, 99, 99,
    47, 66, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99,
    99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99,
];

// ITU-T.81 Annex K standard Huffman tables (table class + id byte + 16 bit counts + symbols).
const DHT_LUMA_DC: &[u8] = &[
    0x00, 0x00, 0x01, 0x05, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b,
];
const DHT_CHROMA_DC: &[u8] = &[
    0x01, 0x00, 0x03, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b,
];
const DHT_LUMA_AC: &[u8] = &[
    0x10, 0x00, 0x02, 0x01, 0x03, 0x03, 0x02, 0x04, 0x03, 0x05, 0x05, 0x04, 0x04, 0x00, 0x00, 0x01,
    0x7d, 0x01, 0x02, 0x03, 0x00, 0x04, 0x11, 0x05, 0x12, 0x21, 0x31, 0x41, 0x06, 0x13, 0x51, 0x61,
    0x07, 0x22, 0x71, 0x14, 0x32, 0x81, 0x91, 0xa1, 0x08, 0x23, 0x42, 0xb1, 0xc1, 0x15, 0x52, 0xd1,
    0xf0, 0x24, 0x33, 0x62, 0x72, 0x82, 0x09, 0x0a, 0x16, 0x17, 0x18, 0x19, 0x1a, 0x25, 0x26, 0x27,
    0x28, 0x29, 0x2a, 0x34, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3a, 0x43, 0x44, 0x45, 0x46, 0x47, 0x48,
    0x49, 0x4a, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58, 0x59, 0x5a, 0x63, 0x64, 0x65, 0x66, 0x67, 0x68,
    0x69, 0x6a, 0x73, 0x74, 0x75, 0x76, 0x77, 0x78, 0x79, 0x7a, 0x83, 0x84, 0x85, 0x86, 0x87, 0x88,
    0x89, 0x8a, 0x92, 0x93, 0x94, 0x95, 0x96, 0x97, 0x98, 0x99, 0x9a, 0xa2, 0xa3, 0xa4, 0xa5, 0xa6,
    0xa7, 0xa8, 0xa9, 0xaa, 0xb2, 0xb3, 0xb4, 0xb5, 0xb6, 0xb7, 0xb8, 0xb9, 0xba, 0xc2, 0xc3, 0xc4,
    0xc5, 0xc6, 0xc7, 0xc8, 0xc9, 0xca, 0xd2, 0xd3, 0xd4, 0xd5, 0xd6, 0xd7, 0xd8, 0xd9, 0xda, 0xe1,
    0xe2, 0xe3, 0xe4, 0xe5, 0xe6, 0xe7, 0xe8, 0xe9, 0xea, 0xf1, 0xf2, 0xf3, 0xf4, 0xf5, 0xf6, 0xf7,
    0xf8, 0xf9, 0xfa,
];
const DHT_CHROMA_AC: &[u8] = &[
    0x11, 0x00, 0x02, 0x01, 0x02, 0x04, 0x04, 0x03, 0x04, 0x07, 0x05, 0x04, 0x04, 0x00, 0x01, 0x02,
    0x77, 0x00, 0x01, 0x02, 0x03, 0x11, 0x04, 0x05, 0x21, 0x31, 0x06, 0x12, 0x41, 0x51, 0x07, 0x61,
    0x71, 0x13, 0x22, 0x32, 0x81, 0x08, 0x14, 0x42, 0x91, 0xa1, 0xb1, 0xc1, 0x09, 0x23, 0x33, 0x52,
    0xf0, 0x15, 0x62, 0x72, 0xd1, 0x0a, 0x16, 0x24, 0x34, 0xe1, 0x25, 0xf1, 0x17, 0x18, 0x19, 0x1a,
    0x26, 0x27, 0x28, 0x29, 0x2a, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3a, 0x43, 0x44, 0x45, 0x46, 0x47,
    0x48, 0x49, 0x4a, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58, 0x59, 0x5a, 0x63, 0x64, 0x65, 0x66, 0x67,
    0x68, 0x69, 0x6a, 0x73, 0x74, 0x75, 0x76, 0x77, 0x78, 0x79, 0x7a, 0x82, 0x83, 0x84, 0x85, 0x86,
    0x87, 0x88, 0x89, 0x8a, 0x92, 0x93, 0x94, 0x95, 0x96, 0x97, 0x98, 0x99, 0x9a, 0xa2, 0xa3, 0xa4,
    0xa5, 0xa6, 0xa7, 0xa8, 0xa9, 0xaa, 0xb2, 0xb3, 0xb4, 0xb5, 0xb6, 0xb7, 0xb8, 0xb9, 0xba, 0xc2,
    0xc3, 0xc4, 0xc5, 0xc6, 0xc7, 0xc8, 0xc9, 0xca, 0xd2, 0xd3, 0xd4, 0xd5, 0xd6, 0xd7, 0xd8, 0xd9,
    0xda, 0xe2, 0xe3, 0xe4, 0xe5, 0xe6, 0xe7, 0xe8, 0xe9, 0xea, 0xf2, 0xf3, 0xf4, 0xf5, 0xf6, 0xf7,
    0xf8, 0xf9, 0xfa,
];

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
    let mut out =
        format!("{method} {url} RTSP/1.0\r\nCSeq: {cseq}\r\nUser-Agent: lumap-actioncam/1.0\r\n");
    if let Some(sess) = session {
        out.push_str(&format!("Session: {sess}\r\n"));
    }
    if let Some(tr) = transport {
        out.push_str(&format!("Transport: {tr}\r\n"));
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

fn scale_quant_table(base: &[u8; 64], q: u8) -> [u8; 64] {
    let q = q.clamp(1, 99) as u32;
    let factor = if q < 50 { 5000 / q } else { 200 - 2 * q };
    let mut out = [1u8; 64];
    for (dst, &src) in out.iter_mut().zip(base.iter()) {
        let scaled = ((u32::from(src) * factor + 50) / 100).clamp(1, 255);
        *dst = scaled as u8;
    }
    out
}

fn write_dht(out: &mut Vec<u8>, body: &[u8]) {
    out.extend_from_slice(&[0xFF, 0xC4]);
    let len = (body.len() + 2) as u16;
    out.extend_from_slice(&len.to_be_bytes());
    out.extend_from_slice(body);
}

fn write_dqt(out: &mut Vec<u8>, precision: u8, table_id: u8, data: &[u8]) {
    out.extend_from_slice(&[0xFF, 0xDB]);
    let len = (data.len() + 3) as u16;
    out.extend_from_slice(&len.to_be_bytes());
    out.push(((precision & 0x0F) << 4) | (table_id & 0x0F));
    out.extend_from_slice(data);
}

#[allow(clippy::too_many_arguments)]
fn synthesize_jpeg_header(
    type_byte: u8,
    q: u8,
    width: u16,
    height: u16,
    restart_interval: Option<u16>,
    quant_tables: &[(u8, Vec<u8>)],
) -> Vec<u8> {
    let mut hdr = Vec::with_capacity(640);
    // SOI
    hdr.extend_from_slice(&[0xFF, 0xD8]);

    // DQT
    if !quant_tables.is_empty() {
        for (idx, (prec, table)) in quant_tables.iter().enumerate() {
            write_dqt(&mut hdr, *prec, idx as u8, table);
        }
    } else {
        let q_clamped = q.min(99);
        write_dqt(
            &mut hdr,
            0,
            0,
            &scale_quant_table(&STD_LUMA_QUANT, q_clamped),
        );
        write_dqt(
            &mut hdr,
            0,
            1,
            &scale_quant_table(&STD_CHROMA_QUANT, q_clamped),
        );
    }

    // Optional DRI
    if let Some(ri) = restart_interval.filter(|&r| r > 0) {
        hdr.extend_from_slice(&[0xFF, 0xDD, 0x00, 0x04]);
        hdr.extend_from_slice(&ri.to_be_bytes());
    }

    // SOF0 (Baseline DCT)
    let subsampling_v = if (type_byte & 0x3F) == 1 { 0x22 } else { 0x21 };
    hdr.extend_from_slice(&[0xFF, 0xC0, 0x00, 0x11, 0x08]);
    hdr.extend_from_slice(&height.to_be_bytes());
    hdr.extend_from_slice(&width.to_be_bytes());
    hdr.extend_from_slice(&[
        0x03, // 3 components Y, Cb, Cr
        0x01,
        subsampling_v,
        0x00,
        0x02,
        0x11,
        0x01,
        0x03,
        0x11,
        0x01,
    ]);

    // Standard Huffman tables
    write_dht(&mut hdr, DHT_LUMA_DC);
    write_dht(&mut hdr, DHT_CHROMA_DC);
    write_dht(&mut hdr, DHT_LUMA_AC);
    write_dht(&mut hdr, DHT_CHROMA_AC);

    // SOS
    hdr.extend_from_slice(&[
        0xFF, 0xDA, 0x00, 0x0C, 0x03, 0x01, 0x00, 0x02, 0x11, 0x03, 0x11, 0x00, 0x3F, 0x00,
    ]);
    hdr
}

/// Reassembles RFC 2435 RTP/JPEG UDP packets into decoded RGBA [`Frame`]s.
#[derive(Debug, Default)]
pub struct RtpJpegReassembler {
    active_timestamp: Option<u32>,
    expected_offset: usize,
    jpeg_buf: Vec<u8>,
}

impl RtpJpegReassembler {
    /// Creates an empty reassembler ready for the next RTP/JPEG frame.
    pub fn new() -> Self {
        Self::default()
    }

    /// Consumes one raw UDP RTP/JPEG packet. Returns `Ok(Some(Frame))` when the packet marks the
    /// end of a complete frame and decodes cleanly.
    pub fn push_packet(&mut self, packet: &[u8]) -> Result<Option<Frame>, String> {
        if packet.len() < 12 + 8 {
            return Err("RTP/JPEG packet shorter than minimum 20-byte header".into());
        }
        let cc = (packet[0] & 0x0F) as usize;
        let has_ext = (packet[0] & 0x10) != 0;
        let marker = (packet[1] & 0x80) != 0;
        let payload_type = packet[1] & 0x7F;
        if payload_type != 26 && payload_type != 96 {
            return Err(format!("unexpected RTP payload type {payload_type}"));
        }
        let timestamp = u32::from_be_bytes([packet[4], packet[5], packet[6], packet[7]]);

        let mut pos = 12 + cc * 4;
        if has_ext {
            if packet.len() < pos + 4 {
                return Err("truncated RTP extension header".into());
            }
            let ext_words = u16::from_be_bytes([packet[pos + 2], packet[pos + 3]]) as usize;
            pos += 4 + ext_words * 4;
        }
        if packet.len() < pos + 8 {
            return Err("truncated RFC 2435 main JPEG header".into());
        }

        // RFC 2435 8-byte JPEG main header.
        let frag_offset = ((u32::from(packet[pos + 1]) << 16)
            | (u32::from(packet[pos + 2]) << 8)
            | u32::from(packet[pos + 3])) as usize;
        let jpeg_type = packet[pos + 4];
        let q = packet[pos + 5];
        let width = u16::from(packet[pos + 6]) * 8;
        let height = u16::from(packet[pos + 7]) * 8;
        pos += 8;

        let mut restart_interval = None;
        if (jpeg_type & 0x40) != 0 {
            if packet.len() < pos + 4 {
                return Err("truncated RFC 2435 restart marker header".into());
            }
            restart_interval = Some(u16::from_be_bytes([packet[pos], packet[pos + 1]]));
            pos += 4;
        }

        let mut quant_tables = Vec::new();
        if q >= 128 && frag_offset == 0 {
            if packet.len() < pos + 4 {
                return Err("truncated RFC 2435 quantization table header".into());
            }
            let precision_flags = packet[pos + 1];
            let qlen = u16::from_be_bytes([packet[pos + 2], packet[pos + 3]]) as usize;
            pos += 4;
            if packet.len() < pos + qlen {
                return Err("truncated RFC 2435 quantization table bytes".into());
            }
            let mut qpos = pos;
            let qend = pos + qlen;
            let mut idx = 0usize;
            while qpos < qend {
                let is_16 = (precision_flags & (1 << idx)) != 0;
                let tlen = if is_16 { 128 } else { 64 };
                if qpos + tlen > qend {
                    return Err("incomplete quantization table entry".into());
                }
                quant_tables.push((u8::from(is_16), packet[qpos..qpos + tlen].to_vec()));
                qpos += tlen;
                idx += 1;
            }
            pos += qlen;
        }

        let scan_chunk = &packet[pos..];

        if frag_offset == 0 || self.active_timestamp != Some(timestamp) {
            if frag_offset != 0 {
                // Missed packet 0 for this frame; drop until next frame start.
                self.active_timestamp = None;
                self.expected_offset = 0;
                self.jpeg_buf.clear();
                return Ok(None);
            }
            self.active_timestamp = Some(timestamp);
            self.expected_offset = 0;
            self.jpeg_buf.clear();
            let header = synthesize_jpeg_header(
                jpeg_type,
                q,
                width,
                height,
                restart_interval,
                &quant_tables,
            );
            self.jpeg_buf.extend_from_slice(&header);
        } else if frag_offset != self.expected_offset {
            self.active_timestamp = None;
            self.expected_offset = 0;
            self.jpeg_buf.clear();
            return Ok(None);
        }

        self.jpeg_buf.extend_from_slice(scan_chunk);
        self.expected_offset += scan_chunk.len();

        if !marker {
            return Ok(None);
        }

        if !self.jpeg_buf.ends_with(&[0xFF, 0xD9]) {
            self.jpeg_buf.extend_from_slice(&[0xFF, 0xD9]);
        }

        let decoded = image::load_from_memory_with_format(&self.jpeg_buf, image::ImageFormat::Jpeg)
            .map_err(|e| format!("decode reassembled RFC 2435 JPEG: {e}"))?
            .to_rgba8();
        let (w, h) = decoded.dimensions();
        self.active_timestamp = None;
        self.expected_offset = 0;
        self.jpeg_buf.clear();

        Ok(Some(Frame {
            width: w,
            height: h,
            rgba: decoded.into_raw(),
        }))
    }
}

/// Splits a baseline JPEG byte slice into RFC 2435 RTP/JPEG packets (for testing & mock servers).
pub fn split_jpeg_to_rfc2435_packets(
    jpeg: &[u8],
    ssrc: u32,
    timestamp: u32,
    start_seq: u16,
    max_payload: usize,
) -> Result<Vec<Vec<u8>>, String> {
    if !jpeg.starts_with(&[0xFF, 0xD8]) {
        return Err("missing JPEG SOI marker".into());
    }
    let mut pos = 2usize;
    let mut width = 0u16;
    let mut height = 0u16;
    let mut jpeg_type = 0u8;
    let mut quant_tables: Vec<(u8, Vec<u8>)> = Vec::new();
    let mut scan_start = None;

    while pos + 3 < jpeg.len() {
        if jpeg[pos] != 0xFF {
            pos += 1;
            continue;
        }
        let marker = jpeg[pos + 1];
        if marker == 0xD9 || marker == 0x00 {
            pos += 2;
            continue;
        }
        let seg_len = u16::from_be_bytes([jpeg[pos + 2], jpeg[pos + 3]]) as usize;
        if pos + 2 + seg_len > jpeg.len() {
            return Err("truncated JPEG segment".into());
        }
        let seg = &jpeg[pos + 4..pos + 2 + seg_len];
        match marker {
            0xDB => {
                let mut qpos = 0usize;
                while qpos < seg.len() {
                    let info = seg[qpos];
                    let prec = (info >> 4) & 0x0F;
                    let tlen = if prec == 0 { 64 } else { 128 };
                    if qpos + 1 + tlen > seg.len() {
                        break;
                    }
                    quant_tables.push((prec, seg[qpos + 1..qpos + 1 + tlen].to_vec()));
                    qpos += 1 + tlen;
                }
            }
            0xC0 => {
                height = u16::from_be_bytes([seg[1], seg[2]]);
                width = u16::from_be_bytes([seg[3], seg[4]]);
                let y_sampling = seg.get(7).copied().unwrap_or(0x22);
                jpeg_type = if y_sampling == 0x22 { 1 } else { 0 };
            }
            0xDA => {
                scan_start = Some(pos + 2 + seg_len);
                break;
            }
            _ => {}
        }
        pos += 2 + seg_len;
    }

    let start = scan_start.ok_or_else(|| "missing SOS marker in JPEG".to_string())?;
    let mut scan_end = jpeg.len();
    if jpeg.ends_with(&[0xFF, 0xD9]) {
        scan_end -= 2;
    }
    let scan_data = &jpeg[start..scan_end];
    if width == 0 || height == 0 || scan_data.is_empty() {
        return Err("missing dimensions or scan payload in JPEG".into());
    }

    let chunk_size = max_payload.max(64);
    let mut packets = Vec::new();
    let mut offset = 0usize;
    let mut seq = start_seq;
    let w8 = (width / 8) as u8;
    let h8 = (height / 8) as u8;

    while offset < scan_data.len() {
        let is_first = offset == 0;
        let overhead = if is_first {
            12 + 8 + 4 + quant_tables.iter().map(|(_, t)| t.len()).sum::<usize>()
        } else {
            12 + 8
        };
        let take = (chunk_size.saturating_sub(overhead))
            .max(32)
            .min(scan_data.len() - offset);
        let is_last = offset + take >= scan_data.len();

        let mut pkt = Vec::with_capacity(overhead + take);
        pkt.push(0x80); // V=2, no padding/ext/csrc
        pkt.push(if is_last { 0x80 | 26 } else { 26 });
        pkt.extend_from_slice(&seq.to_be_bytes());
        pkt.extend_from_slice(&timestamp.to_be_bytes());
        pkt.extend_from_slice(&ssrc.to_be_bytes());

        // RFC 2435 main header
        pkt.push(0); // type-specific
        pkt.push(((offset >> 16) & 0xFF) as u8);
        pkt.push(((offset >> 8) & 0xFF) as u8);
        pkt.push((offset & 0xFF) as u8);
        pkt.push(jpeg_type);
        pkt.push(if is_first && !quant_tables.is_empty() {
            255
        } else {
            50
        });
        pkt.push(w8);
        pkt.push(h8);

        if is_first && !quant_tables.is_empty() {
            let mut flags = 0u8;
            let mut total_len = 0usize;
            for (idx, (prec, table)) in quant_tables.iter().enumerate() {
                if *prec != 0 {
                    flags |= 1 << idx;
                }
                total_len += table.len();
            }
            pkt.push(0); // mbz
            pkt.push(flags);
            pkt.extend_from_slice(&(total_len as u16).to_be_bytes());
            for (_, table) in &quant_tables {
                pkt.extend_from_slice(table);
            }
        }

        pkt.extend_from_slice(&scan_data[offset..offset + take]);
        packets.push(pkt);
        offset += take;
        seq = seq.wrapping_add(1);
    }
    Ok(packets)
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

    /// Parses overrides from `actioncam://host:port` when passed as `device`, else uses `config`.
    fn resolve_target(&self, device: &str) -> ActionCamConfig {
        let mut cfg = self.config.clone();
        if let Some(rest) = device.strip_prefix("actioncam://") {
            if let Some((host, port)) = rest.split_once(':') {
                if !host.is_empty() {
                    cfg.host = host.to_string();
                }
                if let Ok(p) = port.parse::<u16>() {
                    cfg.rtsp_port = p;
                }
            } else if !rest.is_empty() {
                cfg.host = rest.to_string();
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
                        Ok((len, _)) => match reassembler.push_packet(&buf[..len]) {
                            Ok(Some(frame)) => {
                                slot_bg.publish(Arc::new(frame));
                            }
                            Ok(None) => {}
                            Err(_) => {}
                        },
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
