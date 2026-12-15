//! Sony pads read and driven straight over HID, with no `DS4Windows`: a `DualSense` or
//! `DualShock` 4 on the cable or Bluetooth is its own controller, with sticks, buttons,
//! battery, rumble and its own light bar.
//!
//! The Windows helper holds up to [`MAX_SONY`] Sony HID handles. For each it prints, every
//! 10 ms, `S <idx> <pid>:<out_len> <serial|-> <hex|->`: the handle, its product and output
//! length, its serial number (the Bluetooth MAC, when the system gives one) and the latest
//! input report it read ([`parse_sony_line`]). It writes whatever `H <hex> <idx>` lumap sends.
//!
//! Every output report is built here: a Sony pad takes its motors and its light bar in the
//! same report, so [`HidPads`] keeps both for each handle and sends a fresh report whenever
//! either changes (a rumble's level over time included: [`HidPads::tick`]).

use super::devices::{ControllerDevice, ControllerKey};
use super::dualsense::{self, Ds4Output, Output};
use super::protocol::{format_hid_command_to, HidLink};
use super::{GamepadSource, GamepadState, MAX_RATE_HZ, MAX_RUMBLE_MS};
use std::time::{Duration, Instant};

/// The most Sony HID handles the helper holds at once: two threads each, so it is not without
/// end. More pads than Bluetooth carries at once.
pub const MAX_SONY: usize = 16;
/// A Sony pad's rumble target is `SONY_RUMBLE_BASE + handle` in the hub's rumble slot numbers
/// (`0..=3` are `XInput` slots), so [`super::GamepadHub::rumble_on`] reaches it with no new
/// argument.
pub const SONY_RUMBLE_BASE: u8 = 16;
/// The colour a Sony pad shows when it is asked to rumble before any colour was asked for
/// (lumap's own orange, as the helper always lit a `DualShock` 4).
pub const DEFAULT_RGB: [u8; 3] = [232, 111, 44];
/// The share of each pulse period a modulated rumble is on (as the helper's `XInput` path).
const PULSE_ON: f64 = 0.55;

/// One `S` line from the helper: a Sony HID handle and the latest input report it read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SonyLine {
    /// The helper's handle index (`0..MAX_SONY`).
    pub idx: u8,
    /// Its product and output report length.
    pub link: HidLink,
    /// The pad's MAC, when the serial number is one.
    pub mac: Option<[u8; 6]>,
    /// The latest input report (`None` when nothing has been read: another app holds it).
    pub report: Option<Vec<u8>>,
}

impl SonyLine {
    /// The pad this line's report shows (`None` without a readable report). Its source is
    /// [`GamepadSource::SonyHid`].
    #[must_use]
    pub fn state(&self) -> Option<GamepadState> {
        let report = self.report.as_deref()?;
        dualsense::decode_report(self.link.pid, self.link.out_len, report).map(|s| GamepadState {
            source: GamepadSource::SonyHid,
            hid_connected: true,
            ..s
        })
    }
}

/// Reads hex digits into bytes (`None` on an odd length or a stray character).
fn unhex(s: &str) -> Option<Vec<u8>> {
    if !s.len().is_multiple_of(2) || !s.is_ascii() {
        return None;
    }
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok())
        .collect()
}

/// A serial number that is a MAC address (`a0ab51123456`, with or without `:` or `-`).
#[must_use]
pub fn mac_of_serial(serial: &str) -> Option<[u8; 6]> {
    let digits: String = serial.chars().filter(|c| *c != ':' && *c != '-').collect();
    let bytes = unhex(&digits)?;
    let mac: [u8; 6] = bytes.try_into().ok()?;
    mac.iter().any(|b| *b != 0).then_some(mac)
}

/// Parses one `S <idx> <pid>:<out_len> <serial|-> <hex|->` line.
#[must_use]
pub fn parse_sony_line(line: &str) -> Option<SonyLine> {
    let mut parts = line.split_whitespace();
    if parts.next()? != "S" {
        return None;
    }
    let idx: u8 = parts.next()?.parse().ok()?;
    if usize::from(idx) >= MAX_SONY {
        return None;
    }
    let link = HidLink::parse(parts.next()?);
    if !link.open {
        return None;
    }
    let mac = parts.next().and_then(mac_of_serial);
    let report = parts.next().and_then(unhex).filter(|r| !r.is_empty());
    Some(SonyLine {
        idx,
        link,
        mac,
        report,
    })
}

/// Adds the Sony pads read straight over HID to this frame's list. A pad already listed (its
/// MAC is a `DS4Windows` pad's) is left out, and so is one with no MAC while the `DS4Windows`
/// UDP server answers (`DS4Windows` has it). Each is shown under the lowest free pad number;
/// its id is its MAC, else `hid:<idx>`; its rumble goes to [`SONY_RUMBLE_BASE`] `+ idx`.
pub fn add_sony_pads(
    devices: &mut Vec<ControllerDevice>,
    sony: &[(u8, Option<[u8; 6]>, GamepadState)],
    dsu_heard: bool,
) {
    for (idx, mac, state) in sony {
        let listed = mac.is_some_and(|m| devices.iter().any(|d| d.key == ControllerKey::Mac(m)));
        if listed || (mac.is_none() && dsu_heard) || !state.connected {
            continue;
        }
        let slot = (0..=u8::MAX)
            .find(|k| devices.iter().all(|d| d.slot != *k))
            .unwrap_or(u8::MAX);
        devices.push(ControllerDevice {
            key: mac.map_or(ControllerKey::Hid(*idx), ControllerKey::Mac),
            slot,
            rumble_slot: Some(SONY_RUMBLE_BASE + idx),
            light: Some(*idx),
            state: *state,
        });
    }
}

/// Finds each listed pad its own Sony handle, by MAC: that is its light bar, and its motors
/// when it has no `XInput` slot. `handles` are the open handles and the MAC of each, if known.
///
/// A pad whose MAC nobody knows is given a handle only when there is no doubt: one pad, and
/// a handle no other pad has. Lighting the wrong controller is worse than lighting none.
pub fn claim_handles(devices: &mut [ControllerDevice], handles: &[(u8, Option<[u8; 6]>)]) {
    for d in devices.iter_mut().filter(|d| d.light.is_none()) {
        let ControllerKey::Mac(mac) = d.key else {
            continue;
        };
        d.light = handles.iter().find(|(_, m)| *m == Some(mac)).map(|h| h.0);
        if d.rumble_slot.is_none() {
            d.rumble_slot = d.light.map(|i| SONY_RUMBLE_BASE + i);
        }
    }
    if let [only] = devices {
        if only.light.is_none() {
            only.light = spare_handle(&[], handles);
        }
    }
}

/// The first open handle that is no listed pad's. With one lamp and one such handle, it is the
/// lamp's as far as anybody can tell.
#[must_use]
pub fn spare_handle(devices: &[ControllerDevice], handles: &[(u8, Option<[u8; 6]>)]) -> Option<u8> {
    let free = |i: u8| devices.iter().all(|d| d.light != Some(i));
    handles.iter().map(|h| h.0).find(|i| free(*i))
}

/// The Sony handle a rumble slot number names, if it is one.
#[must_use]
pub fn sony_index(rumble_slot: Option<u8>) -> Option<u8> {
    rumble_slot
        .and_then(|k| k.checked_sub(SONY_RUMBLE_BASE))
        .filter(|i| usize::from(*i) < MAX_SONY)
}

/// A rumble asked of one Sony pad: both motors, until when, and its pulse rate.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Rumble {
    left: f32,
    right: f32,
    start: Instant,
    end: Instant,
    rate_hz: f32,
}

impl Rumble {
    /// Both motors `0..=255` at `now`: off once it has ended and in each pulse's off part.
    fn level(&self, now: Instant) -> (u8, u8) {
        if now >= self.end {
            return (0, 0);
        }
        if self.rate_hz > 0.0 {
            let period = 1.0 / f64::from(self.rate_hz);
            let t = now.saturating_duration_since(self.start).as_secs_f64();
            if (t % period) >= period * PULSE_ON {
                return (0, 0);
            }
        }
        let byte = |v: f32| {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let b = (v.clamp(0.0, 1.0) * 255.0).round() as u8;
            b
        };
        (byte(self.left), byte(self.right))
    }
}

/// What one handle's next report should say.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Want {
    heavy: u8,
    light: u8,
    rgb: [u8; 3],
    flash: (u8, u8),
    motors: bool,
}

/// One Sony handle's link and what lumap wants of it.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct HidPad {
    link: HidLink,
    light: Option<([u8; 3], u8, u8)>,
    rumble: Option<Rumble>,
    sent: Option<Want>,
}

/// Every Sony handle's motors and light bar, kept together and resent whenever either changes.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct HidPads {
    pads: [HidPad; MAX_SONY],
    seq: u8,
}

impl HidPads {
    /// Takes the handles open now. A handle that is new, closed, or now another product
    /// forgets what it was last sent, so it is given its colour (and rumble) again.
    pub fn set_links(&mut self, links: &[Option<HidLink>; MAX_SONY]) {
        for (pad, link) in self.pads.iter_mut().zip(links) {
            let link = link.unwrap_or_default();
            if link != pad.link {
                pad.link = link;
                pad.sent = None;
            }
        }
    }

    /// The first open handle (where a pad-less light bar or rumble goes).
    #[must_use]
    pub fn first_open(&self) -> Option<u8> {
        (0..MAX_SONY)
            .find(|i| self.pads[*i].link.open)
            .and_then(|i| u8::try_from(i).ok())
    }

    /// True when handle `idx` is open.
    #[must_use]
    pub fn is_open(&self, idx: u8) -> bool {
        self.pads.get(usize::from(idx)).is_some_and(|p| p.link.open)
    }

    /// Asks handle `idx` for a light bar colour and blink (`0` = steady; a `DualSense` has no
    /// blink and shows the colour steady).
    pub fn set_lightbar(&mut self, idx: u8, rgb: [u8; 3], flash_on: u8, flash_off: u8) {
        if let Some(p) = self.pads.get_mut(usize::from(idx)) {
            p.light = Some((rgb, flash_on, flash_off));
        }
    }

    /// Rumbles handle `idx` (`left` and `right` in `0..=1`) for `duration_ms` (at most
    /// `MAX_RUMBLE_MS`; `0` stops it) at `rate_hz` (`0` = steady) from `now`.
    pub fn rumble(
        &mut self,
        idx: u8,
        left: f32,
        right: f32,
        duration_ms: u32,
        rate_hz: f32,
        now: Instant,
    ) {
        let Some(p) = self.pads.get_mut(usize::from(idx)) else {
            return;
        };
        let ms = duration_ms.min(MAX_RUMBLE_MS);
        let finite = |v: f32| if v.is_finite() { v } else { 0.0 };
        p.rumble = Some(Rumble {
            left: finite(left),
            right: finite(right),
            start: now,
            end: now + Duration::from_millis(u64::from(ms)),
            rate_hz: finite(rate_hz).clamp(0.0, MAX_RATE_HZ),
        });
    }

    /// Stops every handle's rumble.
    pub fn stop_all(&mut self, now: Instant) {
        for p in &mut self.pads {
            if let Some(r) = p.rumble.as_mut() {
                r.end = now;
            }
        }
    }

    /// The helper commands that bring every open handle up to date at `now`: one report for
    /// each whose motors or light bar changed since it was last sent. `motors` is false while
    /// an `XInput` pad is live (`DS4Windows` drives the `DualShock` 4 motors then); a handle
    /// asked to rumble itself drives its own, because only a pad with no `XInput` slot is.
    pub fn tick(&mut self, now: Instant, motors: bool) -> Vec<String> {
        let mut out = Vec::new();
        for (i, p) in self.pads.iter_mut().enumerate() {
            if !p.link.open || (p.light.is_none() && p.rumble.is_none()) {
                continue;
            }
            let (heavy, light) = p.rumble.map_or((0, 0), |r| r.level(now));
            let motors = motors || p.rumble.is_some();
            let (rgb, on, off) = p.light.unwrap_or((DEFAULT_RGB, 0, 0));
            let want = Want {
                heavy,
                light,
                rgb,
                flash: (on, off),
                motors,
            };
            if p.sent == Some(want) {
                continue;
            }
            let report = if dualsense::is_dualsense(p.link.pid) {
                self.seq = self.seq.wrapping_add(1);
                dualsense::encode_for_link(
                    Output {
                        heavy,
                        light,
                        rgb,
                        player_leds: 0x04,
                    },
                    p.link.out_len,
                    self.seq,
                )
            } else {
                dualsense::encode_ds4_output(
                    Ds4Output {
                        heavy,
                        light,
                        rgb,
                        flash: (on, off),
                        motors,
                    },
                    p.link.out_len,
                )
            };
            p.sent = Some(want);
            if p.rumble.is_some_and(|r| now >= r.end) {
                p.rumble = None;
            }
            out.push(format_hid_command_to(u8::try_from(i).unwrap_or(0), &report));
        }
        out
    }
}

#[cfg(test)]
#[path = "sony_tests.rs"]
mod tests;
