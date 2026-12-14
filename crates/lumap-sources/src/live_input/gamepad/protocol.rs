//! Pure `XInput` and DSU/Cemuhook packet parsers and command formatters.

use super::{
    GamepadButtons, GamepadSource, GamepadState, DSU_DATA_EVENT, MAX_RATE_HZ, MAX_RUMBLE_MS,
};

/// The lightbar link the helper reports on every `X` line: whether a Sony HID handle is open,
/// which product it is and how long its output reports are.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HidLink {
    /// True when a Sony HID output handle is open.
    pub open: bool,
    /// USB product id (`0` when the helper did not say: an older helper, a `DualShock` 4).
    pub pid: u16,
    /// Output report length in bytes (`0` when not said).
    pub out_len: u16,
}

impl HidLink {
    /// Reads the field: `0` (closed), `1` (open, product unknown) or `<pid>:<out_len>`.
    #[must_use]
    pub fn parse(field: &str) -> Self {
        match field.split_once(':') {
            Some((pid, len)) => {
                let pid: u16 = pid.parse().unwrap_or(0);
                Self {
                    open: pid != 0,
                    pid,
                    out_len: len.parse().unwrap_or(0),
                }
            }
            None => Self {
                open: field.parse::<u32>().is_ok_and(|v| v != 0),
                ..Self::default()
            },
        }
    }
}

/// One `X` line from the helper: the pad in one `XInput` slot (or none at all) and the HID link.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct XInputLine {
    /// The `XInput` slot (`0..=3`) the line is about; `None` on the "no pad at all" line or a
    /// line from an older helper that named no slot.
    pub slot: Option<u8>,
    /// The pad (disconnected on the "no pad" line), sticks raw: no deadzone.
    pub state: GamepadState,
    /// The lightbar link.
    pub hid: HidLink,
}

/// A DSU controller-data packet's pad, with the slot and MAC address that tell several pads apart.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DsuReading {
    /// The server's slot (`0..=3` for `DS4Windows`).
    pub slot: u8,
    /// The pad's MAC address (all zero when the server does not know it).
    pub mac: [u8; 6],
    /// The pad (disconnected when the slot reports no pad), sticks raw: no deadzone.
    pub state: GamepadState,
}

/// Formats one rumble command (`R <left_u16> <right_u16> <ms> <hz_x10>\n`) for the `XInput` helper.
#[must_use]
pub fn format_rumble_command(left: f32, right: f32, duration_ms: u32, rate_hz: f32) -> String {
    let to_u16 = |v: f32| -> u16 {
        let c = if v.is_finite() {
            v.clamp(0.0, 1.0)
        } else {
            0.0
        };
        (c * 65535.0).round() as u16
    };
    let ms = duration_ms.min(MAX_RUMBLE_MS);
    if ms == 0 {
        return "R 0 0 0 0\n".to_string();
    }
    let hz_x10 = if rate_hz.is_finite() {
        (rate_hz.clamp(0.0, MAX_RATE_HZ) * 10.0).round() as u32
    } else {
        0
    };
    format!("R {} {} {ms} {hz_x10}\n", to_u16(left), to_u16(right))
}

/// Formats one rumble command aimed at `XInput` slot `slot` (`R <l> <r> <ms> <hz_x10> <slot>`),
/// or, with `None`, at the first pad (the HID motors when there is no `XInput` pad). A zero
/// length stops that slot only; [`format_rumble_command`] with a zero length stops them all.
#[must_use]
pub fn format_rumble_command_for(
    slot: Option<u8>,
    left: f32,
    right: f32,
    duration_ms: u32,
    rate_hz: f32,
) -> String {
    let plain = format_rumble_command(left, right, duration_ms, rate_hz);
    match slot {
        Some(k) if k < 4 => format!("{} {k}\n", plain.trim_end()),
        _ => plain,
    }
}

/// Formats one raw HID output report command (`H <hex>\n`): the helper writes the bytes to the
/// open HID handle, padded to its output length. Used for the `DualSense`, whose reports
/// lumap builds itself ([`super::dualsense::encode_output`]).
#[must_use]
pub fn format_hid_command(report: &[u8]) -> String {
    use std::fmt::Write;
    let mut out = String::with_capacity(3 + report.len() * 2);
    out.push_str("H ");
    for b in report {
        let _ = write!(out, "{b:02x}");
    }
    out.push('\n');
    out
}

/// Formats one raw HID output report command for Sony handle `idx` (`H <hex> <idx>\n`; see
/// [`super::sony`]).
#[must_use]
pub fn format_hid_command_to(idx: u8, report: &[u8]) -> String {
    format!("{} {idx}\n", format_hid_command(report).trim_end())
}

/// Formats one lightbar command (`L <r> <g> <b> <on> <off>\n`) for the `DualShock` 4 HID helper.
#[must_use]
pub fn format_lightbar_command(rgb: [u8; 3], flash_on: u8, flash_off: u8) -> String {
    format!(
        "L {} {} {} {} {}\n",
        rgb[0], rgb[1], rgb[2], flash_on, flash_off
    )
}

/// Applies a symmetric deadzone of `deadzone` (`0.0..1.0`, a share of full travel) to a
/// `-1.0..=1.0` axis value, rescaling what is left to the full range. The hub hands sticks on
/// raw; the user's one deadzone (`/game/deadzone`) is applied once, where they are read.
#[must_use]
pub fn apply_deadzone(raw: f32, deadzone: f32) -> f32 {
    let clamped = if raw.is_finite() {
        raw.clamp(-1.0, 1.0)
    } else {
        0.0
    };
    let dz = if deadzone.is_finite() {
        deadzone.clamp(0.0, 0.99)
    } else {
        0.0
    };
    if clamped.abs() <= dz {
        0.0
    } else {
        let mag = (clamped.abs() - dz) / (1.0 - dz);
        (clamped.signum() * mag).clamp(-1.0, 1.0)
    }
}

/// Parses one stdout line emitted by the Windows `XInput` helper
/// (`X <connected> <lx> <ly> <rx> <ry> <lt> <rt> <buttons> [<hid>]`); the pad alone.
#[must_use]
pub fn parse_xinput_line(line: &str) -> Option<GamepadState> {
    parse_xinput_slot_line(line).map(|l| l.state)
}

/// Parses one stdout line emitted by the Windows `XInput` helper
/// (`X <connected> <lx> <ly> <rx> <ry> <lt> <rt> <buttons> [<hid> [<slot>]]`).
#[must_use]
pub fn parse_xinput_slot_line(line: &str) -> Option<XInputLine> {
    let mut parts = line.split_whitespace();
    if parts.next()? != "X" {
        return None;
    }
    let conn: u8 = parts.next()?.parse().ok()?;
    let lx: i32 = parts.next()?.parse().ok()?;
    let ly: i32 = parts.next()?.parse().ok()?;
    let rx: i32 = parts.next()?.parse().ok()?;
    let ry: i32 = parts.next()?.parse().ok()?;
    let lt: u8 = parts.next()?.parse().ok()?;
    let rt: u8 = parts.next()?.parse().ok()?;
    let buttons: u16 = parts.next()?.parse().ok()?;
    let hid = parts.next().map(HidLink::parse).unwrap_or_default();
    let slot = parts
        .next()
        .and_then(|s| s.parse::<u8>().ok())
        .filter(|k| *k < 4);
    let hid_connected = hid.open;
    if conn == 0 {
        return Some(XInputLine {
            slot,
            state: GamepadState {
                hid_connected,
                hid_pid: hid.pid,
                ..GamepadState::default()
            },
            hid,
        });
    }
    let norm = |v: i32| (v as f32 / 32767.0).clamp(-1.0, 1.0);
    let state = GamepadState {
        connected: true,
        source: GamepadSource::XInput,
        left_x: norm(lx),
        left_y: norm(ly),
        right_x: norm(rx),
        right_y: norm(ry),
        lt,
        rt,
        buttons: GamepadButtons(buttons),
        touch: None,
        battery: None,
        hid_connected,
        hid_pid: hid.pid,
        ..GamepadState::default()
    };
    Some(XInputLine { slot, state, hid })
}

/// Builds a 28-byte Cemuhook / `DS4Windows` `DSUC` controller-data subscribe packet for all slots.
#[must_use]
pub fn build_dsu_subscribe_packet() -> [u8; 28] {
    let mut pkt = [0u8; 28];
    pkt[0..4].copy_from_slice(b"DSUC");
    pkt[4..6].copy_from_slice(&1001u16.to_le_bytes());
    pkt[6..8].copy_from_slice(&12u16.to_le_bytes());
    pkt[12..16].copy_from_slice(&0x4C55_4D41u32.to_le_bytes());
    pkt[16..20].copy_from_slice(&DSU_DATA_EVENT.to_le_bytes());
    let crc = crc32_ieee(&pkt);
    pkt[8..12].copy_from_slice(&crc.to_le_bytes());
    pkt
}

/// Parses a `DSUS` controller-data packet from `DS4Windows` UDP server; the pad alone.
#[must_use]
pub fn parse_dsu_packet(pkt: &[u8]) -> Option<GamepadState> {
    parse_dsu_reading(pkt).map(|r| r.state)
}

/// Parses a `DSUS` controller-data packet with the slot (`pkt[20]`) and MAC (`pkt[24..30]`)
/// that tell the server's pads apart.
#[must_use]
pub fn parse_dsu_reading(pkt: &[u8]) -> Option<DsuReading> {
    if pkt.len() < 62 || &pkt[0..4] != b"DSUS" {
        return None;
    }
    let msg_type = u32::from_le_bytes([pkt[16], pkt[17], pkt[18], pkt[19]]);
    if msg_type != DSU_DATA_EVENT {
        return None;
    }
    let slot = pkt[20];
    let mut mac = [0u8; 6];
    mac.copy_from_slice(&pkt[24..30]);
    let state = if pkt[21] == 2 {
        dsu_pad(pkt)
    } else {
        GamepadState::default()
    };
    Some(DsuReading { slot, mac, state })
}

/// The pad in a connected slot's packet.
fn dsu_pad(pkt: &[u8]) -> GamepadState {
    let b1 = pkt[36];
    let b2 = pkt[37];
    let mut mask = 0u16;
    if (b1 & 0x10) != 0 {
        mask |= GamepadButtons::DPAD_UP;
    }
    if (b1 & 0x40) != 0 {
        mask |= GamepadButtons::DPAD_DOWN;
    }
    if (b1 & 0x80) != 0 {
        mask |= GamepadButtons::DPAD_LEFT;
    }
    if (b1 & 0x20) != 0 {
        mask |= GamepadButtons::DPAD_RIGHT;
    }
    if (b1 & 0x08) != 0 {
        mask |= GamepadButtons::OPTIONS;
    }
    if (b1 & 0x01) != 0 {
        mask |= GamepadButtons::SHARE;
    }
    if (b1 & 0x02) != 0 {
        mask |= GamepadButtons::L3;
    }
    if (b1 & 0x04) != 0 {
        mask |= GamepadButtons::R3;
    }
    if (b2 & 0x04) != 0 {
        mask |= GamepadButtons::L1;
    }
    if (b2 & 0x08) != 0 {
        mask |= GamepadButtons::R1;
    }
    if (b2 & 0x40) != 0 {
        mask |= GamepadButtons::SOUTH;
    }
    if (b2 & 0x20) != 0 {
        mask |= GamepadButtons::EAST;
    }
    if (b2 & 0x80) != 0 {
        mask |= GamepadButtons::WEST;
    }
    if (b2 & 0x10) != 0 {
        mask |= GamepadButtons::NORTH;
    }

    let axis = |byte: u8| ((f32::from(byte) - 128.0) / 127.0).clamp(-1.0, 1.0);
    let touch = if pkt[56] != 0 {
        let tx = u16::from_le_bytes([pkt[58], pkt[59]]);
        let ty = u16::from_le_bytes([pkt[60], pkt[61]]);
        Some((
            (f32::from(tx) / 1919.0).clamp(0.0, 1.0),
            (f32::from(ty) / 941.0).clamp(0.0, 1.0),
        ))
    } else {
        None
    };
    let battery = match pkt[30] {
        0x01 => Some("Dying"),
        0x02 => Some("Low"),
        0x03 => Some("Medium"),
        0x04 => Some("High"),
        0x05 => Some("Full"),
        0xEE => Some("Charging"),
        0xEF => Some("Charged"),
        _ => None,
    };

    GamepadState {
        connected: true,
        source: GamepadSource::Ds4Udp,
        left_x: axis(pkt[40]),
        left_y: axis(pkt[41]),
        right_x: axis(pkt[42]),
        right_y: axis(pkt[43]),
        lt: pkt[54],
        rt: pkt[55],
        buttons: GamepadButtons(mask),
        touch,
        battery,
        hid_connected: false,
        hid_pid: 0,
        motion: pkt.len() >= DSU_MOTION_END,
        accel: dsu_floats(pkt, 76),
        gyro: dsu_floats(pkt, 88),
    }
}

/// Where a DSU packet's motion ends: timestamp at 68, accelerometer `x, y, z` (g) at 76,
/// gyroscope pitch, yaw, roll (degrees a second) at 88, as little-endian `f32`s.
const DSU_MOTION_END: usize = 100;

/// Three little-endian `f32`s from `at`, zero (and not finite read as zero) when the packet
/// is too short to carry motion.
fn dsu_floats(pkt: &[u8], at: usize) -> [f32; 3] {
    let mut out = [0.0; 3];
    if pkt.len() < DSU_MOTION_END {
        return out;
    }
    for (i, o) in out.iter_mut().enumerate() {
        let b = at + i * 4;
        let v = f32::from_le_bytes([pkt[b], pkt[b + 1], pkt[b + 2], pkt[b + 3]]);
        *o = if v.is_finite() { v } else { 0.0 };
    }
    out
}

pub(super) fn crc32_ieee(data: &[u8]) -> u32 {
    crc32_ieee_from(0xFFFF_FFFF, data)
}

/// Continues an IEEE CRC-32 (pre-inverted register `crc`) over `data`, returning the final value.
pub(super) fn crc32_ieee_from(start: u32, data: &[u8]) -> u32 {
    let mut crc = start;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}
