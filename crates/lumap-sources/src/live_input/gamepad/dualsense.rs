//! Sony `DualSense` (PS5) and `DualShock` 4 HID reports, built and read in pure Rust.
//!
//! Layouts follow the Linux `hid-playstation` and `hid-sony` drivers. The helper only moves
//! bytes: lumap builds every `DualSense` output report here ([`encode_output`]) and sends it
//! with [`super::format_hid_command`], so the byte layout is tested on every platform.
//!
//! - USB output report `0x02`, 48 bytes: flags at 1 and 2, right (light) motor at 3, left
//!   (heavy) motor at 4, lightbar setup at 42, player LEDs at 44, lightbar RGB at 45..48.
//! - Bluetooth output report `0x31`, 78 bytes: a sequence tag at 1, `0x10` at 2, the same
//!   47-byte body from 3, and a CRC-32 at 74..78 over the seed byte `0xA2` and bytes 0..74.
//! - USB input report `0x01` (Bluetooth `0x31`, one byte further on): sticks at 1..5,
//!   triggers at 5 and 6, buttons at 8..11, touch points at 33, battery status at 53.
//! - `DualShock` 4 USB input report `0x01` (Bluetooth `0x11`, two bytes further on): sticks at
//!   1..5, buttons at 5..8, triggers at 8 and 9, battery at 30, the first touch point at 35.
//!   `DualShock` 4 output: USB report `0x05` (32 bytes) and Bluetooth `0x11` (78, with the
//!   same CRC as the `DualSense`), motors, colour and the hardware blink ([`encode_ds4_output`]).
//! - Either pad over Bluetooth sends a short report `0x01` (sticks, buttons, triggers only)
//!   until its full reports are asked for ([`decode_short`]).

use super::protocol::crc32_ieee_from;
use super::{GamepadButtons, GamepadState};

/// Sony's USB vendor id.
pub const SONY_VID: u16 = 0x054C;
/// `DualSense` product id.
pub const DUALSENSE_PID: u16 = 0x0CE6;
/// `DualSense` Edge product id.
pub const DUALSENSE_EDGE_PID: u16 = 0x0DF2;
/// `DualShock` 4 product ids (first and second revision, wireless adapter).
pub const DS4_PIDS: [u16; 3] = [0x05C4, 0x09CC, 0x0BA0];
/// USB output report length.
pub const USB_OUTPUT_LEN: usize = 48;
/// Bluetooth output report length.
pub const BT_OUTPUT_LEN: usize = 78;

/// True for a `DualSense` or `DualSense` Edge product id.
#[must_use]
pub const fn is_dualsense(pid: u16) -> bool {
    pid == DUALSENSE_PID || pid == DUALSENSE_EDGE_PID
}

/// What one output report asks of the pad.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Output {
    /// Heavy (left, low-frequency) motor `0..=255`.
    pub heavy: u8,
    /// Light (right, high-frequency) motor `0..=255`.
    pub light: u8,
    /// Lightbar colour.
    pub rgb: [u8; 3],
    /// Player indicator LEDs (five bits, centre is `0x04`).
    pub player_leds: u8,
}

/// Flag 0: rumble the motors like a `DualShock` 4 (bit 0) and select the motor path (bit 1).
const FLAG0_RUMBLE: u8 = 0x01 | 0x02;
/// Flag 1: lightbar colour (bit 2) and player LEDs (bit 4) are set by this report.
const FLAG1_LEDS: u8 = 0x04 | 0x10;
/// Flag 2: the lightbar setup byte is set by this report (bit 1).
const FLAG2_SETUP: u8 = 0x02;
/// Lightbar setup: fade out the blue start-up glow so the colour shows.
const SETUP_LIGHT_OUT: u8 = 0x02;

/// Builds a `DualSense` output report: USB (48 bytes) when `bluetooth` is false, Bluetooth (78
/// bytes, CRC filled in, sequence `seq & 0x0F`) when true.
#[must_use]
pub fn encode_output(out: Output, bluetooth: bool, seq: u8) -> Vec<u8> {
    let (mut pkt, body) = if bluetooth {
        let mut p = vec![0u8; BT_OUTPUT_LEN];
        p[0] = 0x31;
        p[1] = (seq & 0x0F) << 4;
        p[2] = 0x10;
        (p, 3)
    } else {
        let mut p = vec![0u8; USB_OUTPUT_LEN];
        p[0] = 0x02;
        (p, 1)
    };
    pkt[body] = FLAG0_RUMBLE;
    pkt[body + 1] = FLAG1_LEDS;
    pkt[body + 2] = out.light;
    pkt[body + 3] = out.heavy;
    pkt[body + 38] = FLAG2_SETUP;
    pkt[body + 41] = SETUP_LIGHT_OUT;
    pkt[body + 43] = out.player_leds & 0x1F;
    pkt[body + 44..body + 47].copy_from_slice(&out.rgb);
    if bluetooth {
        let crc = bt_crc(&pkt[..BT_OUTPUT_LEN - 4]);
        pkt[BT_OUTPUT_LEN - 4..].copy_from_slice(&crc.to_le_bytes());
    }
    pkt
}

/// The Bluetooth output CRC: IEEE CRC-32 over the seed byte `0xA2` then `bytes`.
#[must_use]
pub fn bt_crc(bytes: &[u8]) -> u32 {
    // The register after feeding 0xA2 to a fresh CRC, before the final inversion.
    let seeded = !crc32_ieee_from(0xFFFF_FFFF, &[0xA2]);
    crc32_ieee_from(seeded, bytes)
}

/// Builds the report that suits a handle with output length `out_len` (Bluetooth from 78
/// bytes up, as the helper's `DualShock` 4 path decides).
#[must_use]
pub fn encode_for_link(out: Output, out_len: u16, seq: u8) -> Vec<u8> {
    encode_output(out, usize::from(out_len) >= BT_OUTPUT_LEN, seq)
}

/// A battery label from a level `0..=10` and charging state (`0` discharging, `1` charging,
/// `2` full), in the words the DSU path uses.
#[must_use]
pub const fn battery_label(level: u8, charging: u8) -> &'static str {
    match (charging, level) {
        (1, _) => "Charging",
        (2, _) => "Charged",
        (_, 0..=1) => "Dying",
        (_, 2..=3) => "Low",
        (_, 4..=6) => "Medium",
        (_, 7..=9) => "High",
        _ => "Full",
    }
}

/// Reads a `DualSense` input report (USB `0x01`, 64 bytes, or Bluetooth `0x31`, 78 bytes):
/// sticks (raw, up positive), triggers, buttons, the first touch point and the battery.
#[must_use]
pub fn decode_input(report: &[u8]) -> Option<GamepadState> {
    let base = match report.first() {
        Some(0x01) if report.len() >= 64 => 1,
        Some(0x31) if report.len() >= 78 => 2,
        _ => return None,
    };
    let r = &report[base..];
    let axis = |b: u8| ((f32::from(b) - 128.0) / 127.0).clamp(-1.0, 1.0);
    let touch = {
        let t = &r[32..36];
        (t[0] & 0x80 == 0).then(|| {
            let x = u16::from(t[1]) | (u16::from(t[2] & 0x0F) << 8);
            let y = u16::from(t[2] >> 4) | (u16::from(t[3]) << 4);
            (
                (f32::from(x) / 1919.0).clamp(0.0, 1.0),
                (f32::from(y) / 1079.0).clamp(0.0, 1.0),
            )
        })
    };
    let status = r[52];
    let (gyro, accel) = motion(&r[15..27]);
    Some(GamepadState {
        motion: true,
        gyro,
        accel,
        connected: true,
        left_x: axis(r[0]),
        left_y: -axis(r[1]),
        right_x: axis(r[2]),
        right_y: -axis(r[3]),
        lt: r[4],
        rt: r[5],
        buttons: GamepadButtons(buttons(r[7], r[8])),
        touch,
        battery: Some(battery_label(status & 0x0F, status >> 4)),
        hid_connected: true,
        hid_pid: DUALSENSE_PID,
        ..GamepadState::default()
    })
}

/// Raw sensor counts per g of acceleration (both pads).
pub const ACCEL_PER_G: f32 = 8192.0;
/// Raw sensor counts per degree a second of rotation (both pads).
pub const GYRO_PER_DPS: f32 = 16.384;

/// Gyroscope then accelerometer from six little-endian `i16`s (pitch, yaw, roll, then
/// `x, y, z`), in degrees a second and g.
fn motion(b: &[u8]) -> ([f32; 3], [f32; 3]) {
    let v = |i: usize| f32::from(i16::from_le_bytes([b[i * 2], b[i * 2 + 1]]));
    (
        [v(0), v(1), v(2)].map(|x| x / GYRO_PER_DPS),
        [v(3), v(4), v(5)].map(|x| x / ACCEL_PER_G),
    )
}

/// The `XInput`-layout button mask from a `DualSense` button bytes 0 (hat and face) and 1.
fn buttons(b0: u8, b1: u8) -> u16 {
    let hat = match b0 & 0x0F {
        0 => GamepadButtons::DPAD_UP,
        1 => GamepadButtons::DPAD_UP | GamepadButtons::DPAD_RIGHT,
        2 => GamepadButtons::DPAD_RIGHT,
        3 => GamepadButtons::DPAD_DOWN | GamepadButtons::DPAD_RIGHT,
        4 => GamepadButtons::DPAD_DOWN,
        5 => GamepadButtons::DPAD_DOWN | GamepadButtons::DPAD_LEFT,
        6 => GamepadButtons::DPAD_LEFT,
        7 => GamepadButtons::DPAD_UP | GamepadButtons::DPAD_LEFT,
        _ => 0,
    };
    let bits = [
        (b0, 0x10, GamepadButtons::WEST),
        (b0, 0x20, GamepadButtons::SOUTH),
        (b0, 0x40, GamepadButtons::EAST),
        (b0, 0x80, GamepadButtons::NORTH),
        (b1, 0x01, GamepadButtons::L1),
        (b1, 0x02, GamepadButtons::R1),
        (b1, 0x10, GamepadButtons::SHARE),
        (b1, 0x20, GamepadButtons::OPTIONS),
        (b1, 0x40, GamepadButtons::L3),
        (b1, 0x80, GamepadButtons::R3),
    ];
    bits.iter()
        .filter(|(byte, bit, _)| byte & bit != 0)
        .fold(hat, |m, (_, _, b)| m | b)
}

/// Reads the battery from a `DualShock` 4 input report (USB `0x01` byte 30, Bluetooth `0x11`
/// byte 32): level in the low nibble (`0..=10`, `11` when full on the cable), cable at bit 4.
#[must_use]
pub fn decode_ds4_battery(report: &[u8]) -> Option<&'static str> {
    let at = match report.first() {
        Some(0x01) if report.len() > 30 => 30,
        Some(0x11) if report.len() > 32 => 32,
        _ => return None,
    };
    let b = report[at];
    let cable = b & 0x10 != 0;
    let level = b & 0x0F;
    Some(match (cable, level) {
        (true, 11..=u8::MAX) => "Charged",
        (true, _) => "Charging",
        (false, l) => battery_label(l.min(10), 0),
    })
}

/// True for a `DualShock` 4 product id.
#[must_use]
pub fn is_ds4(pid: u16) -> bool {
    DS4_PIDS.contains(&pid)
}

/// `DualShock` 4 USB output report length.
pub const DS4_USB_OUTPUT_LEN: usize = 32;

/// What one `DualShock` 4 output report asks of the pad.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Ds4Output {
    /// Heavy (left) motor `0..=255`.
    pub heavy: u8,
    /// Light (right) motor `0..=255`.
    pub light: u8,
    /// Lightbar colour.
    pub rgb: [u8; 3],
    /// Hardware blink: on time and off time (units of 10 ms, `0` = steady).
    pub flash: (u8, u8),
    /// True when this report drives the motors (false leaves them to `DS4Windows`).
    pub motors: bool,
}

/// Builds a `DualShock` 4 output report: USB (32 bytes) for a handle shorter than 78 bytes,
/// Bluetooth (78 bytes, CRC filled in) from 78 up.
#[must_use]
pub fn encode_ds4_output(out: Ds4Output, out_len: u16) -> Vec<u8> {
    // Flags: rumble (bit 0, only when lumap drives the motors), lightbar (1), blink (2).
    let flags = if out.motors { 0x07 } else { 0x06 };
    if usize::from(out_len) >= BT_OUTPUT_LEN {
        let mut p = vec![0u8; BT_OUTPUT_LEN];
        p[0] = 0x11;
        p[1] = 0xC0;
        p[2] = 0x20;
        p[3] = flags;
        p[6] = out.light;
        p[7] = out.heavy;
        p[8..11].copy_from_slice(&out.rgb);
        p[11] = out.flash.0;
        p[12] = out.flash.1;
        let crc = bt_crc(&p[..BT_OUTPUT_LEN - 4]);
        p[BT_OUTPUT_LEN - 4..].copy_from_slice(&crc.to_le_bytes());
        p
    } else {
        let mut p = vec![0u8; DS4_USB_OUTPUT_LEN];
        p[0] = 0x05;
        p[1] = flags;
        p[4] = out.light;
        p[5] = out.heavy;
        p[6..9].copy_from_slice(&out.rgb);
        p[9] = out.flash.0;
        p[10] = out.flash.1;
        p
    }
}

/// Reads a `DualShock` 4 input report (USB `0x01`, 64 bytes, or Bluetooth `0x11`, 78 bytes):
/// sticks (raw, up positive), triggers, buttons, the first touch point and the battery.
#[must_use]
pub fn decode_ds4_input(report: &[u8]) -> Option<GamepadState> {
    let base = match report.first() {
        Some(0x01) if report.len() >= 64 => 1,
        Some(0x11) if report.len() >= 78 => 3,
        _ => return None,
    };
    let r = &report[base..];
    let axis = |b: u8| ((f32::from(b) - 128.0) / 127.0).clamp(-1.0, 1.0);
    let touch = {
        let t = &r[34..38];
        (t[0] & 0x80 == 0).then(|| {
            let x = u16::from(t[1]) | (u16::from(t[2] & 0x0F) << 8);
            let y = u16::from(t[2] >> 4) | (u16::from(t[3]) << 4);
            (
                (f32::from(x) / 1919.0).clamp(0.0, 1.0),
                (f32::from(y) / 941.0).clamp(0.0, 1.0),
            )
        })
    };
    let (gyro, accel) = motion(&r[12..24]);
    Some(GamepadState {
        motion: true,
        gyro,
        accel,
        connected: true,
        left_x: axis(r[0]),
        left_y: -axis(r[1]),
        right_x: axis(r[2]),
        right_y: -axis(r[3]),
        lt: r[7],
        rt: r[8],
        buttons: GamepadButtons(buttons(r[4], r[5])),
        touch,
        battery: decode_ds4_battery(report),
        hid_connected: true,
        hid_pid: DS4_PIDS[1],
        ..GamepadState::default()
    })
}

/// Reads the short Bluetooth report `0x01` either pad sends before its full reports are asked
/// for: sticks at 1..5, buttons at 5 and 6, triggers at 8 and 9; no touch, no battery.
#[must_use]
pub fn decode_short(report: &[u8]) -> Option<GamepadState> {
    if report.first() != Some(&0x01) || report.len() < 10 {
        return None;
    }
    let axis = |b: u8| ((f32::from(b) - 128.0) / 127.0).clamp(-1.0, 1.0);
    Some(GamepadState {
        connected: true,
        left_x: axis(report[1]),
        left_y: -axis(report[2]),
        right_x: axis(report[3]),
        right_y: -axis(report[4]),
        lt: report[8],
        rt: report[9],
        buttons: GamepadButtons(buttons(report[5], report[6])),
        hid_connected: true,
        ..GamepadState::default()
    })
}

/// Reads one input report from the Sony pad `pid` on a handle with output length `out_len`:
/// a `DualSense` or `DualShock` 4 full report, or the short Bluetooth one (a Bluetooth handle
/// sending report `0x01`). The state says which product it came from.
#[must_use]
pub fn decode_report(pid: u16, out_len: u16, report: &[u8]) -> Option<GamepadState> {
    let bluetooth = usize::from(out_len) >= BT_OUTPUT_LEN;
    let state = if bluetooth && report.first() == Some(&0x01) {
        decode_short(report)
    } else if is_dualsense(pid) {
        decode_input(report)
    } else if is_ds4(pid) {
        decode_ds4_input(report)
    } else {
        None
    }?;
    Some(GamepadState {
        hid_pid: pid,
        ..state
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::float_cmp)]
    use super::*;

    #[test]
    fn usb_output_puts_motors_and_colour_where_the_pad_reads_them() {
        let pkt = encode_output(
            Output {
                heavy: 200,
                light: 40,
                rgb: [1, 2, 3],
                player_leds: 0xFF,
            },
            false,
            0,
        );
        assert_eq!(pkt.len(), USB_OUTPUT_LEN);
        assert_eq!(pkt[0], 0x02);
        assert_eq!(pkt[1], 0x03);
        assert_eq!(pkt[2], 0x14);
        assert_eq!(pkt[3], 40);
        assert_eq!(pkt[4], 200);
        assert_eq!(pkt[39], 0x02);
        assert_eq!(pkt[42], 0x02);
        assert_eq!(pkt[44], 0x1F);
        assert_eq!(&pkt[45..48], &[1, 2, 3]);
        assert_eq!(
            encode_for_link(Output::default(), 48, 0).len(),
            USB_OUTPUT_LEN
        );
    }

    #[test]
    fn bluetooth_output_carries_its_sequence_and_a_crc_over_the_seed() {
        let out = Output {
            heavy: 10,
            light: 20,
            rgb: [255, 0, 128],
            player_leds: 4,
        };
        let pkt = encode_output(out, true, 0x13);
        assert_eq!(pkt.len(), BT_OUTPUT_LEN);
        assert_eq!(pkt[0], 0x31);
        assert_eq!(pkt[1], 0x30);
        assert_eq!(pkt[2], 0x10);
        assert_eq!(pkt[5], 20);
        assert_eq!(pkt[6], 10);
        assert_eq!(&pkt[47..50], &[255, 0, 128]);
        // The CRC equals a plain CRC-32 over the seed byte followed by the report.
        let mut seeded = vec![0xA2];
        seeded.extend_from_slice(&pkt[..74]);
        let want = super::super::protocol::crc32_ieee(&seeded);
        assert_eq!(
            u32::from_le_bytes([pkt[74], pkt[75], pkt[76], pkt[77]]),
            want
        );
        assert_eq!(encode_for_link(out, 547, 3)[0], 0x31);
        assert!(is_dualsense(DUALSENSE_PID) && is_dualsense(DUALSENSE_EDGE_PID));
        assert!(!is_dualsense(DS4_PIDS[0]));
    }

    fn usb_input() -> Vec<u8> {
        let mut r = vec![0u8; 64];
        r[0] = 0x01;
        r[1] = 255; // left stick hard right
        r[2] = 0; // left stick hard up
        r[3] = 128;
        r[4] = 255; // right stick hard down
        r[5] = 90;
        r[6] = 240;
        r[8] = 0x20 | 0x80 | 2; // cross, triangle, hat east
        r[9] = 0x01 | 0x20; // L1, options
        r[33] = 0x00; // finger down
        r[34] = 0x80; // x low byte
        r[35] = 0x07 | (0x0C << 4); // x high nibble 7 -> x = 0x780 = 1920; y low nibble 0xC
        r[36] = 0x21; // y high byte -> y = 0x21C = 540
        r[53] = 0x07; // level 7, discharging
        r
    }

    #[test]
    fn usb_input_reads_sticks_buttons_touch_and_battery() {
        let pad = decode_input(&usb_input()).unwrap_or_default();
        assert!(pad.connected);
        assert!((pad.left_x - 1.0).abs() < 1e-4);
        assert!(
            (pad.left_y - 1.0).abs() < 0.01,
            "up is positive: {}",
            pad.left_y
        );
        assert!(pad.right_x.abs() < 0.01);
        assert!((pad.right_y + 1.0).abs() < 1e-4);
        assert_eq!((pad.lt, pad.rt), (90, 240));
        for b in [
            GamepadButtons::SOUTH,
            GamepadButtons::NORTH,
            GamepadButtons::DPAD_RIGHT,
            GamepadButtons::L1,
            GamepadButtons::OPTIONS,
        ] {
            assert!(pad.buttons.has(b), "{b:#x}");
        }
        assert!(!pad.buttons.has(GamepadButtons::DPAD_UP));
        let (tx, ty) = pad.touch.unwrap_or_default();
        assert!((tx - 1.0).abs() < 0.01);
        assert!((ty - 0.5).abs() < 0.01);
        assert_eq!(pad.battery, Some("High"));
        assert_eq!(pad.hid_pid, DUALSENSE_PID);
    }

    #[test]
    fn bluetooth_input_is_one_byte_further_on_and_bad_reports_are_refused() {
        let usb = usb_input();
        let mut bt = vec![0x31, 0x00];
        bt.extend_from_slice(&usb[1..]);
        bt.resize(78, 0);
        bt[2 + 32] = 0x80; // no finger
        assert_eq!(decode_input(&bt).map(|p| p.rt), Some(240));
        assert_eq!(decode_input(&bt).and_then(|p| p.touch), None);
        assert!(decode_input(&[0x01; 10]).is_none());
        assert!(decode_input(&[]).is_none());
        assert!(decode_input(&[0x05; 80]).is_none());
        // Every hat direction maps to its d-pad buttons; 8 is none.
        let dirs: Vec<u16> = (0..=8).map(|h| buttons(h, 0)).collect();
        assert_eq!(dirs[8], 0);
        assert!(dirs.iter().take(8).all(|m| *m != 0));
        assert_eq!(
            buttons(0x10 | 0x40, 0x02 | 0x10 | 0x40 | 0x80) & 0xF000,
            0x6000
        );
    }

    #[test]
    fn battery_words_follow_level_and_charging() {
        assert_eq!(battery_label(0, 0), "Dying");
        assert_eq!(battery_label(3, 0), "Low");
        assert_eq!(battery_label(5, 0), "Medium");
        assert_eq!(battery_label(9, 0), "High");
        assert_eq!(battery_label(10, 0), "Full");
        assert_eq!(battery_label(4, 1), "Charging");
        assert_eq!(battery_label(4, 2), "Charged");
        let mut ds4 = vec![0u8; 64];
        ds4[0] = 0x01;
        ds4[30] = 0x02;
        assert_eq!(decode_ds4_battery(&ds4), Some("Low"));
        ds4[30] = 0x10 | 0x05;
        assert_eq!(decode_ds4_battery(&ds4), Some("Charging"));
        ds4[30] = 0x10 | 0x0B;
        assert_eq!(decode_ds4_battery(&ds4), Some("Charged"));
        let mut bt = vec![0u8; 80];
        bt[0] = 0x11;
        bt[32] = 0x0A;
        assert_eq!(decode_ds4_battery(&bt), Some("Full"));
        assert_eq!(decode_ds4_battery(&[0x01, 0, 0]), None);
    }
    /// A `DualShock` 4 USB input report as the pad sends it: right stick hard left, cross and
    /// square, the hat south-west, R1 and share, L2 half, R2 full, a finger at the middle, the
    /// battery on the cable charging.
    fn ds4_usb_input() -> Vec<u8> {
        let mut r = vec![0u8; 64];
        r[0] = 0x01;
        r[1] = 128;
        r[2] = 128;
        r[3] = 0; // right stick hard left
        r[4] = 128;
        r[5] = 0x20 | 0x10 | 5; // cross, square, hat south-west
        r[6] = 0x02 | 0x10; // R1, share
        r[8] = 128;
        r[9] = 255;
        r[30] = 0x10 | 0x06; // cable, level 6
        r[35] = 0x05; // finger down (bit 7 clear), id 5
        r[36] = 0xC0; // x low byte
        r[37] = 0x03 | (0x0D << 4); // x = 0x3C0 = 960; y low nibble 0xD
        r[38] = 0x1D; // y = 0x1DD = 477
        r
    }

    #[test]
    fn ds4_input_reads_sticks_buttons_triggers_touch_and_battery() {
        let pad = decode_ds4_input(&ds4_usb_input()).unwrap_or_default();
        assert!(pad.connected);
        assert!(pad.left_x.abs() < 0.01 && pad.left_y.abs() < 0.01);
        assert!((pad.right_x + 1.0).abs() < 0.01, "{}", pad.right_x);
        assert_eq!((pad.lt, pad.rt), (128, 255));
        for b in [
            GamepadButtons::SOUTH,
            GamepadButtons::WEST,
            GamepadButtons::DPAD_DOWN,
            GamepadButtons::DPAD_LEFT,
            GamepadButtons::R1,
            GamepadButtons::SHARE,
        ] {
            assert!(pad.buttons.has(b), "{b:#x}");
        }
        assert!(!pad.buttons.has(GamepadButtons::EAST));
        let (tx, ty) = pad.touch.unwrap_or_default();
        assert!((tx - 0.5).abs() < 0.01, "{tx}");
        assert!((ty - 0.507).abs() < 0.01, "{ty}");
        assert_eq!(pad.battery, Some("Charging"));
        // Bluetooth: the same body two bytes further on, battery included.
        let usb = ds4_usb_input();
        let mut bt = vec![0x11, 0xC0, 0x00];
        bt.extend_from_slice(&usb[1..]);
        bt.resize(78, 0);
        let pad = decode_ds4_input(&bt).unwrap_or_default();
        assert_eq!(pad.rt, 255);
        assert_eq!(pad.battery, Some("Charging"));
        bt[3 + 34] = 0x80; // no finger
        assert_eq!(decode_ds4_input(&bt).and_then(|p| p.touch), None);
        assert!(decode_ds4_input(&[0x11; 20]).is_none());
        assert!(decode_ds4_input(&[0x31; 80]).is_none());
    }

    #[test]
    fn the_short_bluetooth_report_and_the_product_pick_the_decoder() {
        let mut short = vec![0u8; 78];
        short[0] = 0x01;
        short[1] = 255; // left stick hard right
        short[2] = 128;
        short[5] = 0x40 | 8; // circle, no hat
        short[6] = 0x01; // L1
        short[9] = 200;
        let pad = decode_short(&short).unwrap_or_default();
        assert!((pad.left_x - 1.0).abs() < 1e-4);
        assert!(pad.buttons.has(GamepadButtons::EAST) && pad.buttons.has(GamepadButtons::L1));
        assert_eq!(pad.rt, 200);
        assert_eq!(pad.battery, None);
        assert!(decode_short(&[0x01, 1, 2]).is_none());
        // A Bluetooth handle's report 0x01 is the short one, for either product.
        let bt = decode_report(DUALSENSE_PID, 78, &short).unwrap_or_default();
        assert_eq!((bt.rt, bt.hid_pid), (200, DUALSENSE_PID));
        let ds4bt = decode_report(DS4_PIDS[0], 547, &short).unwrap_or_default();
        assert_eq!(ds4bt.hid_pid, DS4_PIDS[0]);
        // On the cable, the product's own full report.
        let usb = decode_report(DUALSENSE_PID, 48, &usb_input()).unwrap_or_default();
        assert_eq!(usb.battery, Some("High"));
        let ds4 = decode_report(DS4_PIDS[2], 32, &ds4_usb_input()).unwrap_or_default();
        assert_eq!((ds4.battery, ds4.hid_pid), (Some("Charging"), DS4_PIDS[2]));
        assert!(decode_report(0x1234, 32, &ds4_usb_input()).is_none());
        assert!(is_ds4(0x09CC) && !is_ds4(DUALSENSE_PID));
    }

    #[test]
    fn ds4_output_puts_motors_colour_and_blink_where_the_pad_reads_them() {
        let out = Ds4Output {
            heavy: 200,
            light: 40,
            rgb: [1, 2, 3],
            flash: (25, 10),
            motors: true,
        };
        let usb = encode_ds4_output(out, 32);
        assert_eq!(usb.len(), DS4_USB_OUTPUT_LEN);
        assert_eq!(&usb[..2], &[0x05, 0x07]);
        assert_eq!((usb[4], usb[5]), (40, 200));
        assert_eq!(&usb[6..11], &[1, 2, 3, 25, 10]);
        // Leaving the motors to DS4Windows clears the rumble flag.
        let quiet = encode_ds4_output(
            Ds4Output {
                motors: false,
                ..out
            },
            64,
        );
        assert_eq!(quiet[1], 0x06);
        let bt = encode_ds4_output(out, 547);
        assert_eq!(bt.len(), BT_OUTPUT_LEN);
        assert_eq!(&bt[..4], &[0x11, 0xC0, 0x20, 0x07]);
        assert_eq!((bt[6], bt[7]), (40, 200));
        assert_eq!(&bt[8..13], &[1, 2, 3, 25, 10]);
        assert_eq!(
            u32::from_le_bytes([bt[74], bt[75], bt[76], bt[77]]),
            bt_crc(&bt[..74])
        );
    }

    #[test]
    fn both_pads_report_gyro_and_accelerometer() {
        let put = |r: &mut Vec<u8>, at: usize, vals: [i16; 6]| {
            for (i, v) in vals.iter().enumerate() {
                r[at + i * 2..at + i * 2 + 2].copy_from_slice(&v.to_le_bytes());
            }
        };
        // Resting flat, turning slowly: about 1 g up and 10 degrees a second of yaw.
        let mut ds = usb_input();
        put(&mut ds, 16, [0, 164, 0, 0, 8192, -4096]);
        let pad = decode_input(&ds).unwrap_or_default();
        assert!(pad.motion);
        assert!((pad.gyro[1] - 10.0).abs() < 0.01, "{:?}", pad.gyro);
        assert!((pad.accel[1] - 1.0).abs() < 1e-4 && (pad.accel[2] + 0.5).abs() < 1e-4);
        let mut ds4 = ds4_usb_input();
        put(&mut ds4, 13, [-164, 0, 0, 4096, 0, 0]);
        let pad = decode_ds4_input(&ds4).unwrap_or_default();
        assert!(pad.motion);
        assert!((pad.gyro[0] + 10.0).abs() < 0.01);
        assert!((pad.accel[0] - 0.5).abs() < 1e-4);
        // The short Bluetooth report has none.
        let mut short = vec![0u8; 10];
        short[0] = 0x01;
        assert!(!decode_short(&short).unwrap_or_default().motion);
    }
}
