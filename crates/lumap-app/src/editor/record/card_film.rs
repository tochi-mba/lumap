//! Fetch and flash-align 1080p30 video clips from a Sightline action camera's SD card.
//!
//! Sightline / Generalplus `GPSOCKET` action cameras expose recorded MP4 files on their microSD
//! card over a TCP socket. Opening a card download stops the live MJPEG/H.264 stream on the
//! camera, so callers plan card pulls after live recording finishes and re-align each fetched clip
//! to the projector show using [`crate::editor::record::multicam::SYNC_FLASH_CODE`] via
//! [`align_card_clip_by_flash`].

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

use lumap_sources::live_input::camera::actioncam::{build_gpsocket_frame, parse_gpsocket_frame};

use super::multicam::detect_flash_start_frame;

/// Sightline `GPSOCKET` message type for host-to-camera file/command requests.
pub const CARD_MSG_REQUEST: u16 = 0x0001;
/// Sightline `GPSOCKET` message type for camera-to-host data/reply frames.
pub const CARD_MSG_RESPONSE: u16 = 0x0002;
/// Mode byte for SD card playback / file transfer commands.
pub const CARD_MODE_PLAYBACK: u8 = 0x03;
/// Command byte requesting a specific clip payload from the SD card.
pub const CARD_CMD_GET_FILE: u8 = 0x02;

/// Metadata for a recorded video clip stored on an action camera's SD card.
#[derive(Debug, Clone, PartialEq)]
pub struct CardClip {
    /// Filename on the camera's SD card (for example `MOVI0012.MOV`).
    pub name: String,
    /// Clip size in bytes when reported by the directory listing (`0` if omitted).
    pub size_bytes: u64,
    /// Nominal recording frame rate (Sightline card clips default to `30.0` fps at 1080p).
    pub fps: f32,
}

/// Planned SD-card pull and sync alignment for a single auxiliary action camera.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardFetchPlan {
    /// Camera identifier from show settings.
    pub camera_id: String,
    /// Clip filename selected from the card listing.
    pub target_filename: String,
    /// Sightline cameras end their live preview stream while reading the SD card over Wi-Fi.
    pub ends_live_view: bool,
    /// Frame index where the projector's flash sync pulse begins inside the fetched clip.
    pub sync_flash_frame: Option<usize>,
}

/// Parse a `GPSOCKET` card directory payload into [`CardClip`] entries.
///
/// Accepts newline- or NUL-delimited entries formatted either as `NAME:SIZE` or `NAME` alone.
pub fn parse_card_clip_list(payload: &[u8]) -> Vec<CardClip> {
    let text = String::from_utf8_lossy(payload);
    let mut clips = Vec::new();
    for raw in text.split(['\0', '\n', '\r']) {
        let entry = raw.trim();
        if entry.is_empty() {
            continue;
        }
        let (name, size_bytes) = match entry.rsplit_once(':') {
            Some((n, sz)) => (n.trim(), sz.trim().parse::<u64>().unwrap_or(0)),
            None => (entry, 0),
        };
        if !name.is_empty() {
            clips.push(CardClip {
                name: name.to_string(),
                size_bytes,
                fps: 30.0,
            });
        }
    }
    clips
}

/// Download a clip from an action camera's SD card over `GPSOCKET` TCP.
///
/// Connecting for card playback stops the camera's live preview stream until live view is
/// re-entered; the caller should update any UI status before invoking this function.
pub fn fetch_card_clip_over_tcp(
    addr: SocketAddr,
    clip_name: &str,
    timeout: Duration,
) -> Result<Vec<u8>, String> {
    let name = clip_name.trim();
    if name.is_empty() {
        return Err("clip name cannot be empty".to_string());
    }

    let mut stream = TcpStream::connect_timeout(&addr, timeout)
        .map_err(|err| format!("connect to Sightline card socket {addr}: {err}"))?;
    let _ = stream.set_read_timeout(Some(timeout));
    let _ = stream.set_write_timeout(Some(timeout));

    let req = build_gpsocket_frame(
        CARD_MSG_REQUEST,
        CARD_MODE_PLAYBACK,
        CARD_CMD_GET_FILE,
        name.as_bytes(),
    );
    stream
        .write_all(&req)
        .map_err(|err| format!("send card request for {name}: {err}"))?;

    let mut raw = Vec::new();
    stream
        .read_to_end(&mut raw)
        .map_err(|err| format!("read card stream for {name}: {err}"))?;

    let mut out = Vec::new();
    let mut offset = 0usize;
    while offset < raw.len() {
        let Some((msg_type, mode, cmd, payload)) = parse_gpsocket_frame(&raw[offset..]) else {
            return Err(format!(
                "truncated or malformed GPSOCKET frame at offset {offset}"
            ));
        };
        if msg_type != CARD_MSG_RESPONSE || mode != CARD_MODE_PLAYBACK || cmd != CARD_CMD_GET_FILE {
            return Err(format!(
                "unexpected GPSOCKET header: type={msg_type:#06x} mode={mode:#04x} cmd={cmd:#04x}"
            ));
        }
        let frame_len = 14 + payload.len();
        offset += frame_len;
        if payload.is_empty() {
            break;
        }
        out.extend_from_slice(payload);
    }

    if out.is_empty() {
        return Err(format!("card clip {name} returned empty payload"));
    }
    Ok(out)
}

/// Find the sync-flash start offset in seconds for an SD card clip's per-frame luma means.
pub fn align_card_clip_by_flash(luma_means: &[f64], fps: f64) -> Option<f64> {
    if !fps.is_finite() || fps <= 0.0 {
        return None;
    }
    let idx = detect_flash_start_frame(luma_means)?;
    Some(idx as f64 / fps)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::thread;

    #[test]
    fn parses_directory_entries_and_fetches_clip_over_gpsocket_tcp() {
        let clips = parse_card_clip_list(b"MOVI0001.MOV:1024\nMOVI0002.MOV:4096\0");
        assert_eq!(clips.len(), 2);
        assert_eq!(clips[0].name, "MOVI0001.MOV");
        assert_eq!(clips[0].size_bytes, 1024);
        assert_eq!(clips[1].size_bytes, 4096);

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();

        let server = thread::spawn(move || {
            let (mut conn, _) = listener.accept().unwrap();
            let mut req_buf = [0u8; 64];
            let n = conn.read(&mut req_buf).unwrap();
            let (msg_type, mode, cmd, payload) = parse_gpsocket_frame(&req_buf[..n]).unwrap();
            assert_eq!(msg_type, CARD_MSG_REQUEST);
            assert_eq!(mode, CARD_MODE_PLAYBACK);
            assert_eq!(cmd, CARD_CMD_GET_FILE);
            assert_eq!(payload, b"MOVI0002.MOV");

            let part1 = build_gpsocket_frame(
                CARD_MSG_RESPONSE,
                CARD_MODE_PLAYBACK,
                CARD_CMD_GET_FILE,
                b"ftypmp42",
            );
            let part2 = build_gpsocket_frame(
                CARD_MSG_RESPONSE,
                CARD_MODE_PLAYBACK,
                CARD_CMD_GET_FILE,
                b"-1080p30-payload",
            );
            let eof = build_gpsocket_frame(
                CARD_MSG_RESPONSE,
                CARD_MODE_PLAYBACK,
                CARD_CMD_GET_FILE,
                &[],
            );
            conn.write_all(&part1).unwrap();
            conn.write_all(&part2).unwrap();
            conn.write_all(&eof).unwrap();
        });

        let downloaded =
            fetch_card_clip_over_tcp(addr, "MOVI0002.MOV", Duration::from_secs(2)).unwrap();
        server.join().unwrap();
        assert_eq!(downloaded, b"ftypmp42-1080p30-payload");

        let plan = CardFetchPlan {
            camera_id: "actioncam-0".to_string(),
            target_filename: "MOVI0002.MOV".to_string(),
            ends_live_view: true,
            sync_flash_frame: detect_flash_start_frame(&[12.0, 14.0, 13.0, 210.0, 212.0, 15.0]),
        };
        assert!(plan.ends_live_view);
        assert_eq!(plan.sync_flash_frame, Some(3));
        assert_eq!(
            align_card_clip_by_flash(&[12.0, 14.0, 13.0, 210.0, 212.0, 15.0], 30.0),
            Some(0.1)
        );
    }
}
