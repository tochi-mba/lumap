//! Pure `XInput` and DSU/Cemuhook packet parsers and command formatters.

use super::{
    GamepadButtons, GamepadSource, GamepadState, DSU_DATA_EVENT, MAX_RATE_HZ, MAX_RUMBLE_MS,
    STICK_DEADZONE,
};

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

/// Formats one lightbar command (`L <r> <g> <b> <on> <off>\n`) for the `DualShock` 4 HID helper.
#[must_use]
pub fn format_lightbar_command(rgb: [u8; 3], flash_on: u8, flash_off: u8) -> String {
    format!(
        "L {} {} {} {} {}\n",
        rgb[0], rgb[1], rgb[2], flash_on, flash_off
    )
}

/// Applies a symmetric radial deadzone to a normalised `-1.0..=1.0` axis value.
#[must_use]
pub fn apply_deadzone(raw: f32) -> f32 {
    let clamped = raw.clamp(-1.0, 1.0);
    if clamped.abs() < STICK_DEADZONE {
        0.0
    } else {
        let sign = clamped.signum();
        let mag = (clamped.abs() - STICK_DEADZONE) / (1.0 - STICK_DEADZONE);
        (sign * mag).clamp(-1.0, 1.0)
    }
}

/// Parses one stdout line emitted by the Windows `XInput` helper
/// (`X <connected> <lx> <ly> <rx> <ry> <lt> <rt> <buttons> [<hid>]`).
#[must_use]
pub fn parse_xinput_line(line: &str) -> Option<GamepadState> {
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
    let hid_connected = parts
        .next()
        .and_then(|s| s.parse::<u8>().ok())
        .is_some_and(|v| v != 0);
    if conn == 0 {
        return Some(GamepadState {
            hid_connected,
            ..GamepadState::default()
        });
    }
    let norm = |v: i32| apply_deadzone((v as f32 / 32767.0).clamp(-1.0, 1.0));
    Some(GamepadState {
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
    })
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

/// Parses a `DSUS` controller-data packet from `DS4Windows` UDP server.
#[must_use]
pub fn parse_dsu_packet(pkt: &[u8]) -> Option<GamepadState> {
    if pkt.len() < 62 || &pkt[0..4] != b"DSUS" {
        return None;
    }
    let msg_type = u32::from_le_bytes([pkt[16], pkt[17], pkt[18], pkt[19]]);
    if msg_type != DSU_DATA_EVENT {
        return None;
    }
    if pkt[21] != 2 {
        return Some(GamepadState::default());
    }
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

    let axis = |byte: u8| apply_deadzone((f32::from(byte) - 128.0) / 127.0);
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

    Some(GamepadState {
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
    })
}

fn crc32_ieee(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}
