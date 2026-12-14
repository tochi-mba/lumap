//! Game controller input for Game Mode, supporting **`DS4Windows`** (both its default Windows
//! Xbox 360 `XInput` virtual controller and its DSU/Cemuhook UDP server on `127.0.0.1:26760`
//! with `DualShock` 4 touchpad, triggers, and battery telemetry).
//!
//! Uses zero `unsafe` code and zero extra crates: on Windows a background `PowerShell` helper
//! polls `XInputGetState` (exactly like [`super::awake`] and [`super::localtime`]), while a
//! pure-Rust UDP listener talks DSU/Cemuhook directly.
//!
//! Several controllers at once: the helper reports every `XInput` slot and the DSU listener
//! keeps every slot's pad apart by slot and MAC, so [`GamepadHub::devices`] lists each pad
//! under a stable id ([`devices`]) and [`GamepadHub::rumble_on`] buzzes one of them. Sticks
//! are handed on raw; each pad's measured rest is taken off first ([`rest::centre_state`]),
//! then the one user deadzone is applied where they are read ([`apply_deadzone`]).

use super::awake::System;
use std::io::Write;
use std::net::{SocketAddr, UdpSocket};
use std::process::{Child, ChildStdin};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// Maximum rumble duration in milliseconds for any single pulse.
pub(super) const MAX_RUMBLE_MS: u32 = 4000;
/// Maximum pulse modulation frequency in Hertz (`0.0` = steady continuous rumble).
pub(super) const MAX_RATE_HZ: f32 = 30.0;

/// Default `DS4Windows` DSU / Cemuhook UDP server address.
pub const DEFAULT_DSU_ADDR: &str = "127.0.0.1:26760";
/// DSU message id for controller data request / response.
pub(super) const DSU_DATA_EVENT: u32 = 0x0010_0002;
/// How long a DSU packet keeps priority over `XInput` before falling back.
const DSU_FRESH: Duration = Duration::from_millis(500);

/// Active controller protocol.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GamepadSource {
    /// No active controller detected.
    #[default]
    None,
    /// Windows `XInput` (including `DS4Windows` default Xbox 360 mode).
    XInput,
    /// `DS4Windows` DSU / Cemuhook UDP server (includes `DualShock` 4 touchpad).
    Ds4Udp,
}

impl GamepadSource {
    /// Short human-readable label for the UI badge.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::None => "No controller",
            Self::XInput => "XInput (DS4Windows)",
            Self::Ds4Udp => "DS4Windows UDP",
        }
    }
}

/// Bitmask of standard gamepad digital buttons (matching `XInput` layout for compactness).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GamepadButtons(pub u16);

impl GamepadButtons {
    /// D-pad up.
    pub const DPAD_UP: u16 = 0x0001;
    /// D-pad down.
    pub const DPAD_DOWN: u16 = 0x0002;
    /// D-pad left.
    pub const DPAD_LEFT: u16 = 0x0004;
    /// D-pad right.
    pub const DPAD_RIGHT: u16 = 0x0008;
    /// Start / Options.
    pub const OPTIONS: u16 = 0x0010;
    /// Back / Share.
    pub const SHARE: u16 = 0x0020;
    /// L3 (left stick click).
    pub const L3: u16 = 0x0040;
    /// R3 (right stick click).
    pub const R3: u16 = 0x0080;
    /// L1 / LB bumper.
    pub const L1: u16 = 0x0100;
    /// R1 / RB bumper.
    pub const R1: u16 = 0x0200;
    /// South face button (PS4 Cross / Xbox A).
    pub const SOUTH: u16 = 0x1000;
    /// East face button (PS4 Circle / Xbox B).
    pub const EAST: u16 = 0x2000;
    /// West face button (PS4 Square / Xbox X).
    pub const WEST: u16 = 0x4000;
    /// North face button (PS4 Triangle / Xbox Y).
    pub const NORTH: u16 = 0x8000;

    /// True if `mask` is pressed.
    #[must_use]
    pub const fn has(self, mask: u16) -> bool {
        (self.0 & mask) != 0
    }
}

/// Normalised single-player controller state for Game Mode and the live controller graphic.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct GamepadState {
    /// True when a controller is currently connected.
    pub connected: bool,
    /// Which protocol provided this state.
    pub source: GamepadSource,
    /// Left analog stick X (`-1.0..=1.0`, positive = right).
    pub left_x: f32,
    /// Left analog stick Y (`-1.0..=1.0`, positive = up).
    pub left_y: f32,
    /// Right analog stick X (`-1.0..=1.0`, positive = right).
    pub right_x: f32,
    /// Right analog stick Y (`-1.0..=1.0`, positive = up).
    pub right_y: f32,
    /// Left trigger L2 / LT pressure (`0..=255`).
    pub lt: u8,
    /// Right trigger R2 / RT pressure (`0..=255`).
    pub rt: u8,
    /// Digital button bitmask.
    pub buttons: GamepadButtons,
    /// `DualShock` 4 touchpad finger 1 `(x, y)` in `0.0..=1.0` when touched.
    pub touch: Option<(f32, f32)>,
    /// Optional battery level label reported by `DS4Windows` UDP.
    pub battery: Option<&'static str>,
    /// True when a direct Sony `DualShock` 4 HID output handle is open (for lightbar RGB/flash).
    pub hid_connected: bool,
    /// USB product id of that HID handle (`0` when unknown or none; see [`dualsense`]).
    pub hid_pid: u16,
}

impl GamepadState {
    /// True when the controller reports low or dying battery over DSU.
    #[must_use]
    pub fn is_low_battery(&self) -> bool {
        matches!(self.battery, Some("Low" | "Dying"))
    }

    /// True when the controller reports critically low (`Dying`) battery over DSU.
    #[must_use]
    pub fn is_critical_battery(&self) -> bool {
        matches!(self.battery, Some("Dying"))
    }
}

/// How long an `XInput` slot counts as connected after its last line (lines come every 10 ms).
const XINPUT_FRESH: Duration = Duration::from_millis(300);
/// How long the DSU server counts as heard after its last packet.
const DSU_HEARD: Duration = Duration::from_secs(5);

#[derive(Default)]
struct Shared {
    /// Each `XInput` slot's last reading and when it came.
    xinput: [Option<(GamepadState, Instant)>; 4],
    /// Each DSU pad's last reading (slot, MAC) and when it came.
    dsu: Vec<(u8, [u8; 6], GamepadState, Instant)>,
    /// The last DSU packet of any kind.
    dsu_heard_at: Option<Instant>,
    /// The lightbar link the helper reported last.
    hid: HidLink,
    /// The MAC each occupied slot had (see [`devices::merge_devices`]).
    slot_mac: [Option<[u8; 6]>; 4],
}

impl Shared {
    /// Takes one helper line: a slot's pad, or "no pad at all".
    fn take_xinput(&mut self, line: XInputLine, now: Instant) {
        self.hid = line.hid;
        match line.slot {
            Some(k) if line.state.connected => {
                self.xinput[usize::from(k)] = Some((line.state, now));
            }
            // An older helper names no slot: its one pad is slot 0.
            None if line.state.connected => self.xinput[0] = Some((line.state, now)),
            _ => self.xinput = [None; 4],
        }
    }

    /// Takes one DSU reading: a slot's pad replaces that slot's previous one (by slot and MAC),
    /// a slot reporting no pad removes it.
    fn take_dsu(&mut self, r: DsuReading, now: Instant) {
        self.dsu_heard_at = Some(now);
        // Same slot or same known MAC: the old reading goes (an update, or a pad that moved).
        let known = r.mac.iter().any(|b| *b != 0);
        self.dsu
            .retain(|(slot, mac, _, _)| *slot != r.slot && !(known && *mac == r.mac));
        if r.state.connected {
            self.dsu.push((r.slot, r.mac, r.state, now));
            self.dsu.sort_by_key(|(slot, ..)| *slot);
        }
    }

    /// Every pad fresh at `now`, joined (see [`devices::merge_devices`]).
    fn devices(&mut self, now: Instant) -> Vec<ControllerDevice> {
        let fresh_x = self.xinput.map(|e| {
            e.filter(|(_, at)| now.saturating_duration_since(*at) <= XINPUT_FRESH)
                .map(|(s, _)| s)
        });
        let fresh_d: Vec<(u8, [u8; 6], GamepadState)> = self
            .dsu
            .iter()
            .filter(|(.., at)| now.saturating_duration_since(*at) <= DSU_FRESH)
            .map(|(slot, mac, s, _)| (*slot, *mac, *s))
            .collect();
        let mut devs = merge_devices(&fresh_x, &fresh_d, &mut self.slot_mac);
        for d in &mut devs {
            d.state.hid_connected = self.hid.open;
            d.state.hid_pid = self.hid.pid;
        }
        devs
    }

    fn dsu_heard(&self, now: Instant) -> bool {
        self.dsu_heard_at
            .is_some_and(|at| now.saturating_duration_since(at) <= DSU_HEARD)
    }
}

/// Background controller hub polling `XInput` (Windows, all four slots) and `DS4Windows` DSU
/// UDP (every slot, told apart by slot and MAC), plus per-slot dual-motor vibration and the
/// Sony HID lightbar.
pub struct GamepadHub {
    shared: Arc<Mutex<Shared>>,
    stop: Arc<AtomicBool>,
    xinput_child: Option<Child>,
    xinput_stdin: Mutex<Option<ChildStdin>>,
    xinput_thread: Option<JoinHandle<()>>,
    dsu_thread: Option<JoinHandle<()>>,
    /// The last lightbar asked for and the HID product it was sent to, so a `DualSense` that
    /// links again (or late) is given its colour.
    lightbar: Mutex<LastLightbar>,
}

/// The last lightbar `(rgb, flash_on, flash_off)` asked for, and the HID product it went to.
type LastLightbar = (Option<([u8; 3], u8, u8)>, u16);

impl GamepadHub {
    /// Starts polling `DS4Windows` UDP (`127.0.0.1:26760`) and, on Windows, `XInput`.
    #[must_use]
    pub fn start() -> Self {
        let dsu_addr = DEFAULT_DSU_ADDR.parse().ok();
        Self::start_inner(dsu_addr, System::current() == System::Windows)
    }

    /// Starts only the DSU UDP listener aimed at `dsu_addr` (used by tests).
    #[must_use]
    pub fn start_dsu_only(dsu_addr: SocketAddr) -> Self {
        Self::start_inner(Some(dsu_addr), false)
    }

    fn start_inner(dsu_addr: Option<SocketAddr>, enable_xinput: bool) -> Self {
        let shared = Arc::new(Mutex::new(Shared::default()));
        let stop = Arc::new(AtomicBool::new(false));

        let (xinput_child, xinput_stdin, xinput_thread) = if enable_xinput {
            helper::spawn_xinput(&shared, &stop)
        } else {
            (None, None, None)
        };

        let dsu_thread = dsu_addr.and_then(|addr| {
            let s = Arc::clone(&shared);
            let st = Arc::clone(&stop);
            std::thread::Builder::new()
                .name("lumap-dsu-gamepad".into())
                .spawn(move || run_dsu_loop(addr, &s, &st))
                .ok()
        });

        Self {
            shared,
            stop,
            xinput_child,
            xinput_stdin: Mutex::new(xinput_stdin),
            xinput_thread,
            dsu_thread,
            lightbar: Mutex::new((None, 0)),
        }
    }

    /// Triggers solid dual-motor controller vibration on the first pad (`left` / `right` in
    /// `0.0..=1.0`, bounded to `<= 4000` ms). `DS4Windows` forwards `XInputSetState` straight
    /// to `DualShock` 4 motors.
    pub fn rumble(&self, left: f32, right: f32, duration_ms: u32) {
        self.rumble_modulated(left, right, duration_ms, 0.0);
    }

    /// Triggers dual-motor controller vibration on the first pad with optional pulse
    /// modulation rate in Hz (`0.0` = steady continuous rumble, `0.5..=30.0` = oscillating).
    pub fn rumble_modulated(&self, left: f32, right: f32, duration_ms: u32, rate_hz: f32) {
        self.send_helper_cmd(&format_rumble_command(left, right, duration_ms, rate_hz));
    }

    /// Vibration on one pad's `XInput` slot (`None`: the first pad, as [`Self::rumble_modulated`]).
    /// A zero length stops that slot only. Each slot rumbles on its own, at the same time.
    pub fn rumble_on(
        &self,
        slot: Option<u8>,
        left: f32,
        right: f32,
        duration_ms: u32,
        rate_hz: f32,
    ) {
        self.send_helper_cmd(&format_rumble_command_for(
            slot,
            left,
            right,
            duration_ms,
            rate_hz,
        ));
    }

    /// Updates the Sony HID lightbar RGB colour and hardware blink duty cycle (`0` = steady):
    /// the `DualShock` 4 report the helper builds, or a `DualSense` report built here.
    pub fn set_lightbar(&self, rgb: [u8; 3], flash_on: u8, flash_off: u8) {
        let hid = self.hid_link();
        {
            let mut g = self.lightbar.lock().unwrap_or_else(PoisonError::into_inner);
            *g = (Some((rgb, flash_on, flash_off)), hid.pid);
        }
        self.send_lightbar(hid, rgb, flash_on, flash_off);
    }

    fn send_lightbar(&self, hid: HidLink, rgb: [u8; 3], flash_on: u8, flash_off: u8) {
        if dualsense::is_dualsense(hid.pid) {
            // The DualSense has no hardware blink: a blinking lamp shows its colour steady.
            let _ = (flash_on, flash_off);
            let report = dualsense::encode_for_link(
                dualsense::Output {
                    rgb,
                    player_leds: 0x04,
                    ..dualsense::Output::default()
                },
                hid.out_len,
                0,
            );
            self.send_helper_cmd(&format_hid_command(&report));
        } else {
            self.send_helper_cmd(&format_lightbar_command(rgb, flash_on, flash_off));
        }
    }

    fn hid_link(&self) -> HidLink {
        self.shared
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .hid
    }

    fn send_helper_cmd(&self, cmd: &str) {
        let mut guard = self
            .xinput_stdin
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if let Some(stdin) = guard.as_mut() {
            if stdin.write_all(cmd.as_bytes()).is_err() || stdin.flush().is_err() {
                *guard = None;
            }
        }
    }

    /// Immediately stops all controller vibration on every pad.
    pub fn stop_rumble(&self) {
        self.rumble(0.0, 0.0, 0);
    }

    /// Every controller connected now, in slot order (see [`devices`]). Also gives a
    /// `DualSense` that has just linked the last lightbar colour.
    #[must_use]
    pub fn devices(&self) -> Vec<ControllerDevice> {
        let (devs, hid) = {
            let mut g = self.shared.lock().unwrap_or_else(PoisonError::into_inner);
            (g.devices(Instant::now()), g.hid)
        };
        let resend = {
            let mut lb = self.lightbar.lock().unwrap_or_else(PoisonError::into_inner);
            let changed = lb.1 != hid.pid;
            lb.1 = hid.pid;
            lb.0.filter(|_| changed && dualsense::is_dualsense(hid.pid))
        };
        if let Some((rgb, on, off)) = resend {
            self.send_lightbar(hid, rgb, on, off);
        }
        devs
    }

    /// Hints about the setup for the controller card (see [`devices::diagnose`]).
    #[must_use]
    pub fn hints(&self, devices: &[ControllerDevice]) -> Vec<&'static str> {
        let g = self.shared.lock().unwrap_or_else(PoisonError::into_inner);
        devices::diagnose(
            devices,
            g.dsu_heard(Instant::now()),
            g.hid.open && dualsense::is_dualsense(g.hid.pid),
        )
    }

    /// The first connected controller (what lumap read before it knew about several): the
    /// lowest slot, its DSU reading when fresh, else its `XInput` one.
    #[must_use]
    pub fn state(&self) -> GamepadState {
        let mut g = self.shared.lock().unwrap_or_else(PoisonError::into_inner);
        let hid = g.hid;
        g.devices(Instant::now()).first().map_or_else(
            || GamepadState {
                hid_connected: hid.open,
                hid_pid: hid.pid,
                ..GamepadState::default()
            },
            |d| d.state,
        )
    }
}

impl Drop for GamepadHub {
    fn drop(&mut self) {
        self.stop_rumble();
        self.stop.store(true, Ordering::Relaxed);
        {
            let mut guard = self
                .xinput_stdin
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            *guard = None;
        }
        if let Some(mut child) = self.xinput_child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        if let Some(t) = self.xinput_thread.take() {
            let _ = t.join();
        }
        if let Some(t) = self.dsu_thread.take() {
            let _ = t.join();
        }
    }
}

pub mod devices;
pub mod dualsense;
mod helper;
mod protocol;
pub mod rest;
use devices::merge_devices;
pub use devices::{ControllerDevice, ControllerKey};
pub use protocol::{
    apply_deadzone, build_dsu_subscribe_packet, format_hid_command, format_lightbar_command,
    format_rumble_command, format_rumble_command_for, parse_dsu_packet, parse_dsu_reading,
    parse_xinput_line, parse_xinput_slot_line, DsuReading, HidLink, XInputLine,
};

fn run_dsu_loop(addr: SocketAddr, shared: &Arc<Mutex<Shared>>, stop: &Arc<AtomicBool>) {
    let Ok(socket) = UdpSocket::bind("127.0.0.1:0") else {
        return;
    };
    let _ = socket.set_read_timeout(Some(Duration::from_millis(200)));
    let sub = build_dsu_subscribe_packet();
    let mut last_sub: Option<Instant> = None;
    let mut buf = [0u8; 256];
    while !stop.load(Ordering::Relaxed) {
        if last_sub.is_none_or(|t| t.elapsed() >= Duration::from_secs(2)) {
            let _ = socket.send_to(&sub, addr);
            last_sub = Some(Instant::now());
        }
        if let Ok((n, _)) = socket.recv_from(&mut buf) {
            if let Some(reading) = parse_dsu_reading(&buf[..n]) {
                let mut g = shared.lock().unwrap_or_else(PoisonError::into_inner);
                g.take_dsu(reading, Instant::now());
            }
        }
    }
}

#[cfg(test)]
mod tests;
