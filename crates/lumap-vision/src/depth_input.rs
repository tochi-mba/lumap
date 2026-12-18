//! Normalized external depth / body silhouette ingest boundary (`external-depth-and-body-input`).
//!
//! Pure and deterministic: decodes and validates local binary depth/silhouette frames (`LMDP` v1)
//! and external bridge OSC messages (`/lumap/bridge/body/...`, `/lumap/bridge/touch/<id>`,
//! `/lumap/bridge/viewer/0`) without sockets, threads, or OS-specific code.

use lumap_core::geom::Vec2;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::sync::Arc;

/// Watchdog timeout before falling back to RGB webcam tracking (seconds).
pub const WATCHDOG_TIMEOUT_SECS: f64 = 1.5;

/// Wire magic for binary depth/silhouette frames (`"LMDP"`).
pub const FRAME_MAGIC: [u8; 4] = *b"LMDP";
/// Current wire protocol version.
pub const PROTOCOL_VERSION: u16 = 1;
/// Fixed binary header size in bytes.
pub const HEADER_BYTES: usize = 32;

/// Maximum accepted frame width in pixels.
pub const MAX_FRAME_WIDTH: u32 = 1920;
/// Maximum accepted frame height in pixels.
pub const MAX_FRAME_HEIGHT: u32 = 1080;
/// Maximum accepted encoded payload size in bytes (8 MiB).
pub const MAX_PAYLOAD_BYTES: usize = 8 * 1024 * 1024;
/// Maximum OSC bridge packet size in bytes.
pub const MAX_OSC_PACKET_BYTES: usize = 4096;

/// Maximum tracked bodies/skeletons accepted from an external bridge.
pub const MAX_BRIDGE_BODIES: usize = 6;
/// Maximum joints per body (Kinect v1 has 20, Kinect v2 has 25).
pub const MAX_JOINTS_PER_BODY: usize = 25;
/// Maximum tracked hands accepted and forwarded to Vision OSC.
pub const MAX_BRIDGE_HANDS: usize = 12;
/// Maximum simultaneous wall-touch points tracked.
pub const MAX_BRIDGE_TOUCHES: usize = 16;

/// Standard Kinect v1 (Xbox 360 / SDK v1.8) depth frame dimensions.
pub const KINECT_V1_SIZE: (u32, u32) = (640, 480);
/// Standard Kinect v2 (Xbox One / SDK v2.0) depth frame dimensions.
pub const KINECT_V2_SIZE: (u32, u32) = (512, 424);

const FLAG_SILHOUETTE: u8 = 1 << 0;
const FLAG_DEPTH_MM: u8 = 1 << 1;
const KNOWN_FLAGS: u8 = FLAG_SILHOUETTE | FLAG_DEPTH_MM;

/// External sensor family reported in a depth frame header.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum SensorKind {
    /// Generic depth/silhouette bridge (`RealSense`, `MediaPipe`, custom).
    #[default]
    Generic = 0,
    /// Microsoft Kinect for Xbox 360 / Windows v1 (`640x480`, SDK v1.8).
    KinectV1 = 1,
    /// Microsoft Kinect for Xbox One / Windows v2 (`512x424`, SDK v2.0).
    KinectV2 = 2,
    /// `LiDAR` / `ARKit` mobile depth bridge.
    Lidar = 3,
    /// Intel `RealSense` depth bridge.
    RealSense = 4,
}

impl SensorKind {
    /// Decodes a wire byte into [`SensorKind`].
    pub const fn from_byte(b: u8) -> Option<Self> {
        match b {
            0 => Some(Self::Generic),
            1 => Some(Self::KinectV1),
            2 => Some(Self::KinectV2),
            3 => Some(Self::Lidar),
            4 => Some(Self::RealSense),
            _ => None,
        }
    }

    /// Plain-English sensor label for status messages.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Generic => "External depth bridge",
            Self::KinectV1 => "Kinect v1 depth sensor",
            Self::KinectV2 => "Kinect v2 depth sensor",
            Self::Lidar => "LiDAR depth bridge",
            Self::RealSense => "RealSense depth bridge",
        }
    }
}

/// Decoded external depth/silhouette frame in normalised `0..1` space.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DepthMaskFrame {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// 8-bit foreground/person mask (`0` = background, `>0` = person/foreground).
    pub silhouette: Vec<u8>,
    /// Optional 16-bit depth map in millimetres (`0` = no return).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub depth_mm: Option<Vec<u16>>,
    /// Sensor kind that produced this frame.
    #[serde(default)]
    pub sensor: SensorKind,
    /// Sender timestamp in milliseconds.
    #[serde(default)]
    pub timestamp_ms: u64,
}

impl DepthMaskFrame {
    /// Creates a silhouette-only frame with generic sensor metadata.
    #[must_use]
    pub fn new(width: u32, height: u32, silhouette: Vec<u8>) -> Self {
        Self {
            width,
            height,
            silhouette,
            depth_mm: None,
            sensor: SensorKind::Generic,
            timestamp_ms: 0,
        }
    }

    /// Validates dimensions and buffer lengths against protocol bounds.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        let Some(px) = checked_pixel_count(self.width, self.height) else {
            return false;
        };
        if self.silhouette.len() != px {
            return false;
        }
        if let Some(depth) = &self.depth_mm {
            if depth.len() != px {
                return false;
            }
        }
        true
    }

    /// Converts the person silhouette into a dilated beam-dimming raster (`out_w * out_h`)
    /// where `255` dims the projector beam and `0` leaves it clear.
    #[must_use]
    pub fn to_beam_dimming_mask(&self, out_w: u32, out_h: u32, grow_px: usize) -> Vec<u8> {
        let (ow, oh) = (out_w as usize, out_h as usize);
        if ow == 0 || oh == 0 || !self.is_valid() {
            return Vec::new();
        }
        let (sw, sh) = (self.width as usize, self.height as usize);
        let mut out = vec![0u8; ow * oh];
        for oy in 0..oh {
            let sy = (oy * sh) / oh;
            for ox in 0..ow {
                if self.silhouette[sy * sw + (ox * sw) / ow] == 0 {
                    continue;
                }
                for yy in oy.saturating_sub(grow_px)..=(oy + grow_px).min(oh - 1) {
                    let row = yy * ow;
                    out[row + ox.saturating_sub(grow_px)..=row + (ox + grow_px).min(ow - 1)]
                        .fill(255);
                }
            }
        }
        out
    }

    /// Summarises occupied silhouette regions as normalised `[x, y, w, h]` clutter rects (`0..1`).
    #[must_use]
    pub fn silhouette_clutter_rects(
        &self,
        cols: usize,
        rows: usize,
        min_coverage: f32,
    ) -> Vec<[f32; 4]> {
        if cols == 0 || rows == 0 || !self.is_valid() {
            return Vec::new();
        }
        let (sw, sh) = (self.width as usize, self.height as usize);
        let mut rects = Vec::new();
        for gy in 0..rows {
            let y0 = (gy * sh) / rows;
            let y1 = (((gy + 1) * sh) / rows).max(y0 + 1).min(sh);
            let mut run_start: Option<usize> = None;
            for gx in 0..=cols {
                let hit = gx < cols && {
                    let x0 = (gx * sw) / cols;
                    let x1 = (((gx + 1) * sw) / cols).max(x0 + 1).min(sw);
                    cell_occupied(&self.silhouette, sw, x0, x1, y0, y1, min_coverage)
                };
                match (run_start, hit) {
                    (None, true) => run_start = Some(gx),
                    (Some(start), false) => {
                        rects.push([
                            start as f32 / cols as f32,
                            gy as f32 / rows as f32,
                            (gx - start) as f32 / cols as f32,
                            1.0 / rows as f32,
                        ]);
                        run_start = None;
                    }
                    _ => {}
                }
            }
        }
        rects
    }

    /// Estimates presence energy (`0..=1`) and normalised person centroid (`0..=1`) directly
    /// from the silhouette mask without requiring visible room light.
    #[must_use]
    pub fn presence_from_silhouette(&self) -> (f64, Option<Vec2>) {
        if !self.is_valid() {
            return (0.0, None);
        }
        let (w, h) = (self.width as usize, self.height as usize);
        let mut count = 0usize;
        let mut sum_x = 0.0f64;
        let mut sum_y = 0.0f64;
        for (idx, &v) in self.silhouette.iter().enumerate() {
            if v > 0 {
                count += 1;
                sum_x += (idx % w) as f64 + 0.5;
                sum_y += (idx / w) as f64 + 0.5;
            }
        }
        if count == 0 {
            return (0.0, None);
        }
        let total = (w * h).max(1) as f64;
        let energy = (count as f64 / (total * 0.25)).clamp(0.0, 1.0);
        let centre = Vec2::new(
            (sum_x / count as f64) / w as f64,
            (sum_y / count as f64) / h as f64,
        );
        (energy, Some(centre))
    }
}

fn cell_occupied(
    sil: &[u8],
    stride: usize,
    x0: usize,
    x1: usize,
    y0: usize,
    y1: usize,
    min_cov: f32,
) -> bool {
    let hits: usize = (y0..y1)
        .map(|y| {
            sil[y * stride + x0..y * stride + x1]
                .iter()
                .filter(|&&v| v > 0)
                .count()
        })
        .sum();
    let total = (y1 - y0) * (x1 - x0);
    total > 0 && (hits as f32 / total as f32) >= min_cov.clamp(0.01, 1.0)
}

fn checked_pixel_count(width: u32, height: u32) -> Option<usize> {
    if width == 0 || height == 0 || width > MAX_FRAME_WIDTH || height > MAX_FRAME_HEIGHT {
        return None;
    }
    usize::try_from(width)
        .ok()?
        .checked_mul(usize::try_from(height).ok()?)
        .filter(|&px| px <= MAX_PAYLOAD_BYTES)
}

/// Errors produced when validating or decoding external depth packets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DepthDecodeError {
    /// Packet shorter than the 32-byte header.
    TooShort,
    /// Packet did not begin with `LMDP`.
    BadMagic,
    /// Unsupported protocol version.
    UnsupportedVersion(u16),
    /// Unknown sensor identifier byte.
    InvalidSensorKind(u8),
    /// Unknown header flag bits set.
    UnknownFlags(u8),
    /// Zero or absurd frame dimensions.
    InvalidDimensions(u32, u32),
    /// Payload exceeds [`MAX_PAYLOAD_BYTES`].
    PayloadTooLarge(usize),
    /// Declared payload length mismatch `(expected, got)`.
    LengthMismatch(usize, usize),
}

impl fmt::Display for DepthDecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooShort => write!(f, "depth packet shorter than {HEADER_BYTES} bytes"),
            Self::BadMagic => write!(f, "depth packet missing LMDP header"),
            Self::UnsupportedVersion(v) => write!(f, "unsupported depth protocol version {v}"),
            Self::InvalidSensorKind(k) => write!(f, "unknown depth sensor kind {k}"),
            Self::UnknownFlags(flags) => write!(f, "unknown depth frame flags {flags:#x}"),
            Self::InvalidDimensions(w, h) => write!(f, "invalid depth dimensions {w}x{h}"),
            Self::PayloadTooLarge(n) => write!(f, "depth payload {n} exceeds {MAX_PAYLOAD_BYTES}"),
            Self::LengthMismatch(exp, got) => {
                write!(f, "length mismatch: expected {exp}, got {got}")
            }
        }
    }
}

impl std::error::Error for DepthDecodeError {}

/// Encodes a validated [`DepthMaskFrame`] into the `LMDP` v1 binary wire format.
pub fn encode_depth_frame(frame: &DepthMaskFrame) -> Result<Vec<u8>, DepthDecodeError> {
    let px = checked_pixel_count(frame.width, frame.height).ok_or(
        DepthDecodeError::InvalidDimensions(frame.width, frame.height),
    )?;
    if frame.silhouette.len() != px {
        return Err(DepthDecodeError::LengthMismatch(px, frame.silhouette.len()));
    }
    let depth_bytes = match &frame.depth_mm {
        Some(depth) if depth.len() != px => {
            return Err(DepthDecodeError::LengthMismatch(px, depth.len()))
        }
        Some(_) => px * 2,
        None => 0,
    };
    let total = HEADER_BYTES + px + depth_bytes;
    if total > MAX_PAYLOAD_BYTES {
        return Err(DepthDecodeError::PayloadTooLarge(total));
    }
    let flags = FLAG_SILHOUETTE | (u8::from(frame.depth_mm.is_some()) * FLAG_DEPTH_MM);
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(&FRAME_MAGIC);
    out.extend_from_slice(&PROTOCOL_VERSION.to_le_bytes());
    out.extend_from_slice(&[frame.sensor as u8, flags]);
    for v in [frame.width, frame.height] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out.extend_from_slice(&frame.timestamp_ms.to_le_bytes());
    for v in [px as u32, depth_bytes as u32] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out.extend_from_slice(&frame.silhouette);
    if let Some(depth) = &frame.depth_mm {
        for d in depth {
            out.extend_from_slice(&d.to_le_bytes());
        }
    }
    Ok(out)
}

fn read_u32_le(bytes: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([bytes[off], bytes[off + 1], bytes[off + 2], bytes[off + 3]])
}

/// Decodes and strictly validates an `LMDP` v1 binary depth/silhouette packet.
pub fn decode_depth_frame(bytes: &[u8]) -> Result<DepthMaskFrame, DepthDecodeError> {
    if bytes.len() < HEADER_BYTES {
        return Err(DepthDecodeError::TooShort);
    }
    if bytes.len() > MAX_PAYLOAD_BYTES {
        return Err(DepthDecodeError::PayloadTooLarge(bytes.len()));
    }
    if bytes[0..4] != FRAME_MAGIC {
        return Err(DepthDecodeError::BadMagic);
    }
    let version = u16::from_le_bytes([bytes[4], bytes[5]]);
    if version != PROTOCOL_VERSION {
        return Err(DepthDecodeError::UnsupportedVersion(version));
    }
    let sensor =
        SensorKind::from_byte(bytes[6]).ok_or(DepthDecodeError::InvalidSensorKind(bytes[6]))?;
    let flags = bytes[7];
    if (flags & !KNOWN_FLAGS) != 0 || (flags & FLAG_SILHOUETTE) == 0 {
        return Err(DepthDecodeError::UnknownFlags(flags));
    }
    let (width, height) = (read_u32_le(bytes, 8), read_u32_le(bytes, 12));
    let px = checked_pixel_count(width, height)
        .ok_or(DepthDecodeError::InvalidDimensions(width, height))?;
    let timestamp_ms =
        u64::from(read_u32_le(bytes, 16)) | (u64::from(read_u32_le(bytes, 20)) << 32);
    let (sil_len, depth_bytes) = (
        read_u32_le(bytes, 24) as usize,
        read_u32_le(bytes, 28) as usize,
    );
    let has_depth = (flags & FLAG_DEPTH_MM) != 0;
    let expected_depth = if has_depth { px * 2 } else { 0 };
    if sil_len != px {
        return Err(DepthDecodeError::LengthMismatch(px, sil_len));
    }
    if depth_bytes != expected_depth {
        return Err(DepthDecodeError::LengthMismatch(
            expected_depth,
            depth_bytes,
        ));
    }
    let total = HEADER_BYTES + sil_len + depth_bytes;
    if total > MAX_PAYLOAD_BYTES {
        return Err(DepthDecodeError::PayloadTooLarge(total));
    }
    if bytes.len() != total {
        return Err(DepthDecodeError::LengthMismatch(total, bytes.len()));
    }
    let sil_end = HEADER_BYTES + sil_len;
    let depth_mm = has_depth.then(|| {
        bytes[sil_end..total]
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect()
    });
    Ok(DepthMaskFrame {
        width,
        height,
        silhouette: bytes[HEADER_BYTES..sil_end].to_vec(),
        depth_mm,
        sensor,
        timestamp_ms,
    })
}

/// Normalised 3D joint reported by an external skeleton bridge.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BridgeJoint {
    /// Body index (`0..MAX_BRIDGE_BODIES`), joint index (`0..MAX_JOINTS_PER_BODY`), coords, depth, confidence.
    pub body_id: u32,
    /// Joint index (`0..MAX_JOINTS_PER_BODY`).
    pub joint_index: u32,
    /// Normalised X (`0..1`).
    pub x: f32,
    /// Normalised Y (`0..1`).
    pub y: f32,
    /// Depth in metres (`0` if unknown).
    pub z_m: f32,
    /// Confidence (`0..=1`).
    pub confidence: f32,
}

/// Normalised 3D hand reported by an external depth/skeleton bridge.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BridgeHand {
    /// Hand index (`0..MAX_BRIDGE_HANDS`).
    pub id: u32,
    /// Normalised horizontal wall coordinate (`0..1`).
    pub x: f32,
    /// Normalised vertical wall coordinate (`0..1`).
    pub y: f32,
    /// True when pinching or grasping.
    pub pinch: bool,
    /// Depth distance in metres.
    pub z_m: f32,
    /// Tracking confidence (`0..=1`).
    pub confidence: f32,
}

/// Wall-plane touch event reported by an external sensor bridge (`/lumap/bridge/touch/<id>`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BridgeTouch {
    /// Touch or surface identifier.
    pub id: String,
    /// Normalised horizontal stage coordinate (`0..1`).
    pub x: f32,
    /// Normalised vertical stage coordinate (`0..1`).
    pub y: f32,
    /// Depth proximity in metres or touch strength.
    pub depth_m_or_strength: f32,
    /// True while physically touching the mapped plane.
    pub touching: bool,
}

/// Viewer eye pose reported by an external bridge (`/lumap/bridge/viewer/0`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BridgeViewerPose {
    /// Viewer eye X in room/stage coordinates.
    pub x: f32,
    /// Viewer eye Y in room/stage coordinates.
    pub y: f32,
    /// Viewer eye Z in room/stage coordinates.
    pub z: f32,
    /// Head yaw angle in radians.
    pub yaw: f32,
    /// Head pitch angle in radians.
    pub pitch: f32,
    /// True when viewer pose is currently tracked.
    pub seen: bool,
}

/// Decoded external bridge OSC event.
#[derive(Debug, Clone, PartialEq)]
pub enum BridgePacket {
    /// `/lumap/bridge/body/<body_id>/joint/<joint_index>`
    BodyJoint(BridgeJoint),
    /// `/lumap/bridge/body/<body_id>/hand/<hand_id>`
    Hand(BridgeHand),
    /// `/lumap/bridge/touch/<id>`
    Touch(BridgeTouch),
    /// `/lumap/bridge/viewer/0`
    Viewer(BridgeViewerPose),
    /// `/lumap/bridge/ping`
    Heartbeat,
}

/// Errors decoding or validating `/lumap/bridge/...` OSC packets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BridgeOscError {
    /// Malformed or oversized raw OSC packet.
    InvalidPacket,
    /// Address does not match `/lumap/bridge/...`.
    UnknownAddress,
    /// Unexpected argument count `(expected, got)`.
    InvalidArgCount(usize, usize),
    /// NaN or infinite float argument.
    NonFiniteValue,
    /// Empty or unsafe identifier segment.
    InvalidIdentifier,
    /// Body, joint, or hand index exceeds safe cap.
    IndexOutOfRange,
}

impl fmt::Display for BridgeOscError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPacket => write!(f, "malformed bridge OSC packet"),
            Self::UnknownAddress => write!(f, "unrecognized bridge OSC address"),
            Self::InvalidArgCount(exp, got) => write!(f, "expected {exp} args, got {got}"),
            Self::NonFiniteValue => write!(f, "non-finite float in bridge OSC packet"),
            Self::InvalidIdentifier => write!(f, "invalid identifier in bridge OSC address"),
            Self::IndexOutOfRange => write!(f, "body/joint/hand index out of range"),
        }
    }
}

impl std::error::Error for BridgeOscError {}

fn read_osc_padded_str(bytes: &[u8], offset: &mut usize) -> Result<String, BridgeOscError> {
    let rest = bytes.get(*offset..).ok_or(BridgeOscError::InvalidPacket)?;
    let nul = rest
        .iter()
        .position(|&b| b == 0)
        .ok_or(BridgeOscError::InvalidPacket)?;
    let text = std::str::from_utf8(&rest[..nul]).map_err(|_| BridgeOscError::InvalidPacket)?;
    let padded = ((nul + 1) + 3) & !3;
    if *offset + padded > bytes.len() {
        return Err(BridgeOscError::InvalidPacket);
    }
    *offset += padded;
    Ok(text.to_string())
}

/// Decodes a single raw OSC UDP message containing float/int/bool arguments.
pub fn decode_osc_floats(bytes: &[u8]) -> Result<(String, Vec<f32>), BridgeOscError> {
    if bytes.is_empty() || bytes.len() > MAX_OSC_PACKET_BYTES {
        return Err(BridgeOscError::InvalidPacket);
    }
    let mut offset = 0usize;
    let addr = read_osc_padded_str(bytes, &mut offset)?;
    if !addr.starts_with('/') {
        return Err(BridgeOscError::InvalidPacket);
    }
    let tags = read_osc_padded_str(bytes, &mut offset)?;
    let Some(tag_chars) = tags.strip_prefix(',') else {
        return Err(BridgeOscError::InvalidPacket);
    };
    let mut args = Vec::with_capacity(tag_chars.len());
    for tag in tag_chars.chars() {
        match tag {
            'f' | 'i' => {
                let raw = bytes
                    .get(offset..offset + 4)
                    .ok_or(BridgeOscError::InvalidPacket)?;
                offset += 4;
                let arr = [raw[0], raw[1], raw[2], raw[3]];
                args.push(if tag == 'f' {
                    f32::from_be_bytes(arr)
                } else {
                    i32::from_be_bytes(arr) as f32
                });
            }
            'T' => args.push(1.0),
            'F' => args.push(0.0),
            _ => return Err(BridgeOscError::InvalidPacket),
        }
    }
    Ok((addr, args))
}

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
}

fn require_args(args: &[f32], expected: usize) -> Result<(), BridgeOscError> {
    (args.len() >= expected)
        .then_some(())
        .ok_or(BridgeOscError::InvalidArgCount(expected, args.len()))
}

fn parse_idx(s: &str, cap: usize) -> Result<u32, BridgeOscError> {
    let idx: u32 = s.parse().map_err(|_| BridgeOscError::InvalidIdentifier)?;
    if (idx as usize) >= cap {
        return Err(BridgeOscError::IndexOutOfRange);
    }
    Ok(idx)
}

/// Validates and parses an external bridge OSC message into a [`BridgePacket`].
pub fn parse_bridge_osc(addr: &str, args: &[f32]) -> Result<BridgePacket, BridgeOscError> {
    if args.iter().any(|v| !v.is_finite()) {
        return Err(BridgeOscError::NonFiniteValue);
    }
    let parts: Vec<&str> = addr.split('/').collect();
    match parts.as_slice() {
        ["", "lumap", "bridge", "ping"] => Ok(BridgePacket::Heartbeat),
        ["", "lumap", "bridge", "touch", id] => {
            if !valid_id(id) {
                return Err(BridgeOscError::InvalidIdentifier);
            }
            require_args(args, 4)?;
            Ok(BridgePacket::Touch(BridgeTouch {
                id: (*id).to_string(),
                x: args[0].clamp(0.0, 1.0),
                y: args[1].clamp(0.0, 1.0),
                depth_m_or_strength: args[2],
                touching: args[3] >= 0.5,
            }))
        }
        ["", "lumap", "bridge", "viewer", "0"] => {
            require_args(args, 6)?;
            Ok(BridgePacket::Viewer(BridgeViewerPose {
                x: args[0],
                y: args[1],
                z: args[2],
                yaw: args[3],
                pitch: args[4],
                seen: args[5] >= 0.5,
            }))
        }
        ["", "lumap", "bridge", "body", body, "joint", joint] => {
            let body_id = parse_idx(body, MAX_BRIDGE_BODIES)?;
            let joint_index = parse_idx(joint, MAX_JOINTS_PER_BODY)?;
            require_args(args, 4)?;
            Ok(BridgePacket::BodyJoint(BridgeJoint {
                body_id,
                joint_index,
                x: args[0].clamp(0.0, 1.0),
                y: args[1].clamp(0.0, 1.0),
                z_m: args[2],
                confidence: args[3].clamp(0.0, 1.0),
            }))
        }
        ["", "lumap", "bridge", "body", body, "hand", hand] => {
            let body_id = parse_idx(body, MAX_BRIDGE_BODIES)?;
            let hand_slot = parse_idx(hand, 2)?;
            let id = body_id * 2 + hand_slot;
            if id as usize >= MAX_BRIDGE_HANDS {
                return Err(BridgeOscError::IndexOutOfRange);
            }
            require_args(args, 5)?;
            Ok(BridgePacket::Hand(BridgeHand {
                id,
                x: args[0].clamp(0.0, 1.0),
                y: args[1].clamp(0.0, 1.0),
                pinch: args[2] >= 0.5,
                z_m: args[3],
                confidence: args[4].clamp(0.0, 1.0),
            }))
        }
        _ => Err(BridgeOscError::UnknownAddress),
    }
}

/// Decodes raw UDP OSC bytes and parses any `/lumap/bridge/...` message.
pub fn decode_bridge_osc_packet(bytes: &[u8]) -> Result<BridgePacket, BridgeOscError> {
    let (addr, args) = decode_osc_floats(bytes)?;
    parse_bridge_osc(&addr, &args)
}

/// Deterministic ingest & 1.5 s watchdog state for external depth/body input.
#[derive(Debug, Clone, Default)]
pub struct DepthIngestState {
    /// True while external depth/bridge frames have been seen within [`WATCHDOG_TIMEOUT_SECS`].
    pub active: bool,
    /// Last active sensor family.
    pub sensor: Option<SensorKind>,
    /// Last arrival time in monotonic seconds.
    pub last_seen_s: Option<f64>,
    /// True after a watchdog timeout has fallen back to standard webcam mode.
    pub fell_back: bool,
    /// Latest validated silhouette/depth frame while active.
    pub latest_mask: Option<DepthMaskFrame>,
    /// Latest bridge-reported 3D hands (`0..MAX_BRIDGE_HANDS`).
    pub hands: Vec<BridgeHand>,
    /// Latest bridge-reported 3D body joints.
    pub joints: Vec<BridgeJoint>,
    /// Latest bridge-reported wall touches.
    pub touches: Vec<BridgeTouch>,
    /// Latest bridge-reported viewer head pose.
    pub viewer: Option<BridgeViewerPose>,
}

fn upsert<T>(vec: &mut Vec<T>, item: T, cap: usize, same: impl Fn(&T) -> bool) {
    if let Some(slot) = vec.iter_mut().find(|x| same(x)) {
        *slot = item;
    } else if vec.len() < cap {
        vec.push(item);
    }
}

impl DepthIngestState {
    /// Records a validated depth/silhouette frame at `now_s`.
    pub fn ingest_frame(&mut self, frame: DepthMaskFrame, now_s: f64) {
        if !frame.is_valid() {
            return;
        }
        self.active = true;
        self.fell_back = false;
        self.sensor = Some(frame.sensor);
        self.last_seen_s = Some(now_s);
        self.latest_mask = Some(frame);
    }

    /// Records a validated bridge OSC packet at `now_s`.
    pub fn ingest_packet(&mut self, packet: BridgePacket, now_s: f64) {
        self.active = true;
        self.fell_back = false;
        self.last_seen_s = Some(now_s);
        match packet {
            BridgePacket::Heartbeat => {}
            BridgePacket::Viewer(pose) => self.viewer = pose.seen.then_some(pose),
            BridgePacket::Hand(hand) => {
                upsert(&mut self.hands, hand, MAX_BRIDGE_HANDS, |h| h.id == hand.id);
                self.hands.sort_by_key(|h| h.id);
            }
            BridgePacket::BodyJoint(j) => {
                upsert(
                    &mut self.joints,
                    j,
                    MAX_BRIDGE_BODIES * MAX_JOINTS_PER_BODY,
                    |x| x.body_id == j.body_id && x.joint_index == j.joint_index,
                );
            }
            BridgePacket::Touch(t) => {
                let id = t.id.clone();
                upsert(&mut self.touches, t, MAX_BRIDGE_TOUCHES, |x| x.id == id);
            }
        }
    }

    /// Advances the 1.5 s watchdog at `now_s`. Returns `true` when it transitions from active to
    /// fallback because frames stopped arriving.
    pub fn tick_watchdog(&mut self, now_s: f64) -> bool {
        let Some(last) = self.last_seen_s else {
            return false;
        };
        if self.active && (now_s - last) >= WATCHDOG_TIMEOUT_SECS {
            self.active = false;
            self.fell_back = true;
            self.latest_mask = None;
            self.hands.clear();
            self.joints.clear();
            self.touches.clear();
            self.viewer = None;
            return true;
        }
        false
    }

    /// Calm, plain-English status line for the UI and logs.
    #[must_use]
    pub fn status_text(&self) -> String {
        if self.active {
            let label = self.sensor.unwrap_or(SensorKind::Generic).label();
            format!("{label} active (dark-room tracking)")
        } else if self.fell_back {
            "External depth sensor stopped answering; switched back to standard webcam tracking."
                .to_string()
        } else {
            "Using standard webcam tracking".to_string()
        }
    }

    /// Decodes any raw `LMDP` frame and OSC datagrams and advances the 1.5 s watchdog.
    pub fn poll_raw(
        &mut self,
        frame_bytes: Option<&[u8]>,
        osc_packets: &[Vec<u8>],
        now_s: f64,
    ) -> bool {
        if let Some(raw) = frame_bytes {
            if let Ok(frame) = decode_depth_frame(raw) {
                self.ingest_frame(frame, now_s);
            }
        }
        for raw in osc_packets {
            if let Ok(pkt) = decode_bridge_osc_packet(raw) {
                self.ingest_packet(pkt, now_s);
            }
        }
        self.tick_watchdog(now_s)
    }

    /// Returns silhouette presence `(energy, centroid)` while active, for dark rooms.
    #[must_use]
    pub fn fallback_presence(&self) -> Option<(f64, Option<Vec2>)> {
        if !self.active {
            return None;
        }
        self.latest_mask
            .as_ref()
            .map(DepthMaskFrame::presence_from_silhouette)
    }

    /// Snapshots current depth mask, 3D bridge hands, touches, viewer pose, and status.
    #[must_use]
    pub fn report(&self) -> DepthReport {
        DepthReport {
            active: self.active,
            status: self.status_text(),
            mask: self.latest_mask.clone().map(Arc::new),
            hands: self.hands.clone(),
            joints: self.joints.clone(),
            touches: self.touches.clone(),
            viewer: self.viewer,
        }
    }
}

/// Snapshot of external depth/body input published per vision frame.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DepthReport {
    /// True while external depth frames are arriving within [`WATCHDOG_TIMEOUT_SECS`].
    pub active: bool,
    /// Calm plain-English sensor or fallback status.
    pub status: String,
    /// Latest normalized external silhouette/depth frame while active.
    pub mask: Option<Arc<DepthMaskFrame>>,
    /// Tracked 3D hands (`0..MAX_BRIDGE_HANDS`).
    pub hands: Vec<BridgeHand>,
    /// Tracked 3D skeleton joints (`0..MAX_BRIDGE_BODIES * MAX_JOINTS_PER_BODY`).
    pub joints: Vec<BridgeJoint>,
    /// Plane-calibrated wall touches (`/lumap/bridge/touch/<id>`).
    pub touches: Vec<BridgeTouch>,
    /// Tracked viewer head pose (`/lumap/bridge/viewer/0`).
    pub viewer: Option<BridgeViewerPose>,
}

impl DepthReport {
    /// Normalised `[x, y, w, h]` person avoidance rects for `SafeMap` when depth is active.
    #[must_use]
    pub fn person_clutter_rects(&self) -> Vec<[f32; 4]> {
        self.mask
            .as_deref()
            .filter(|_| self.active)
            .map_or_else(Vec::new, |m| m.silhouette_clutter_rects(32, 18, 0.15))
    }

    /// Dilated beam-dimming bytes (`255` = dim, `0` = clear) when depth is active.
    #[must_use]
    pub fn beam_dimming_bytes(&self, w: u32, h: u32) -> Option<Vec<u8>> {
        let mask = self.mask.as_deref().filter(|_| self.active)?;
        Some(mask.to_beam_dimming_mask(w, h, 3))
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn encode_osc_test(addr: &str, args: &[f32]) -> Vec<u8> {
        let mut buf = Vec::new();
        for s in [addr, &format!(",{}", "f".repeat(args.len()))] {
            buf.extend_from_slice(s.as_bytes());
            buf.push(0);
            while buf.len() % 4 != 0 {
                buf.push(0);
            }
        }
        for &a in args {
            buf.extend_from_slice(&a.to_be_bytes());
        }
        buf
    }

    #[test]
    fn roundtrips_kinect_v1_640x480_and_v2_512x424_frames() {
        for (sensor, (w, h)) in [
            (SensorKind::KinectV1, KINECT_V1_SIZE),
            (SensorKind::KinectV2, KINECT_V2_SIZE),
        ] {
            let px = (w * h) as usize;
            let mut sil = vec![0u8; px];
            sil[100] = 255;
            sil[px - 1] = 180;
            let depth: Vec<u16> = (0..px).map(|i| (1200 + (i % 500)) as u16).collect();
            let frame = DepthMaskFrame {
                width: w,
                height: h,
                silhouette: sil,
                depth_mm: Some(depth),
                sensor,
                timestamp_ms: 42_000,
            };
            let wire = encode_depth_frame(&frame).unwrap();
            assert_eq!(decode_depth_frame(&wire).unwrap(), frame);
        }
    }

    #[test]
    fn rejects_malformed_absurd_truncated_and_oversized_packets() {
        assert_eq!(
            decode_depth_frame(b"short"),
            Err(DepthDecodeError::TooShort)
        );
        let mut bad_magic = vec![0u8; HEADER_BYTES];
        bad_magic[0..4].copy_from_slice(b"NOPE");
        assert_eq!(
            decode_depth_frame(&bad_magic),
            Err(DepthDecodeError::BadMagic)
        );
        let mut wire = encode_depth_frame(&DepthMaskFrame::new(4, 4, vec![255; 16])).unwrap();
        let mut bad_ver = wire.clone();
        bad_ver[4..6].copy_from_slice(&99u16.to_le_bytes());
        assert_eq!(
            decode_depth_frame(&bad_ver),
            Err(DepthDecodeError::UnsupportedVersion(99))
        );
        let mut absurd = wire.clone();
        absurd[8..12].copy_from_slice(&99_999u32.to_le_bytes());
        assert_eq!(
            decode_depth_frame(&absurd),
            Err(DepthDecodeError::InvalidDimensions(99_999, 4))
        );
        wire.pop();
        assert!(matches!(
            decode_depth_frame(&wire),
            Err(DepthDecodeError::LengthMismatch(..))
        ));
        assert_eq!(
            decode_depth_frame(&vec![0u8; MAX_PAYLOAD_BYTES + 1]),
            Err(DepthDecodeError::PayloadTooLarge(MAX_PAYLOAD_BYTES + 1))
        );
    }

    #[test]
    fn converts_silhouette_to_clutter_rects_beam_dimming_and_presence() {
        let mut sil = vec![0u8; 32 * 18];
        for y in 6..12 {
            sil[y * 32 + 10..y * 32 + 16].fill(255);
        }
        let frame = DepthMaskFrame::new(32, 18, sil);
        let rects = frame.silhouette_clutter_rects(16, 9, 0.25);
        assert!(!rects.is_empty() && rects.iter().all(|r| r[2] > 0.0 && r[3] > 0.0));
        let beam = frame.to_beam_dimming_mask(32, 18, 1);
        assert_eq!((beam[5 * 32 + 9], beam[0]), (255, 0));
        let (energy, centre) = frame.presence_from_silhouette();
        let c = centre.unwrap();
        assert!(energy > 0.1 && (c.x - 0.4).abs() < 0.15 && (c.y - 0.5).abs() < 0.15);
    }

    #[test]
    fn decodes_bridge_osc_and_enforces_watchdog_fallback() {
        let touch_pkt = encode_osc_test("/lumap/bridge/touch/wall", &[0.3, 0.7, 0.02, 1.0]);
        let decoded_touch = decode_bridge_osc_packet(&touch_pkt).unwrap();
        assert!(matches!(
            decoded_touch,
            BridgePacket::Touch(BridgeTouch { touching: true, .. })
        ));
        let viewer_pkt =
            encode_osc_test("/lumap/bridge/viewer/0", &[0.1, 1.5, 2.3, 0.2, -0.1, 1.0]);
        assert!(matches!(
            decode_bridge_osc_packet(&viewer_pkt).unwrap(),
            BridgePacket::Viewer(BridgeViewerPose { seen: true, .. })
        ));
        let bad_nan = encode_osc_test("/lumap/bridge/touch/wall", &[f32::NAN, 0.5, 0.01, 1.0]);
        assert_eq!(
            decode_bridge_osc_packet(&bad_nan),
            Err(BridgeOscError::NonFiniteValue)
        );
        assert_eq!(
            parse_bridge_osc("/lumap/bridge/body/99/joint/0", &[0.5, 0.5, 1.0, 1.0]),
            Err(BridgeOscError::IndexOutOfRange)
        );
        let mut ingest = DepthIngestState::default();
        ingest.ingest_frame(DepthMaskFrame::new(4, 4, vec![255; 16]), 10.0);
        ingest.ingest_packet(decoded_touch, 10.0);
        assert!(ingest.active && !ingest.tick_watchdog(11.0));
        assert!(ingest.tick_watchdog(10.0 + WATCHDOG_TIMEOUT_SECS));
        assert!(!ingest.active && ingest.fell_back && ingest.latest_mask.is_none());
        assert!(ingest.touches.is_empty() && ingest.status_text().contains("webcam"));
    }
}
