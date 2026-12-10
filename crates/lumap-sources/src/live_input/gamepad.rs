//! Game controller input for Game Mode, supporting **`DS4Windows`** (both its default Windows
//! Xbox 360 `XInput` virtual controller and its DSU/Cemuhook UDP server on `127.0.0.1:26760`
//! with `DualShock` 4 touchpad, triggers, and battery telemetry).
//!
//! Uses zero `unsafe` code and zero extra crates: on Windows a background `PowerShell` helper
//! polls `XInputGetState` (exactly like [`super::awake`] and [`super::localtime`]), while a
//! pure-Rust UDP listener talks DSU/Cemuhook directly.

use super::awake::System;
use std::io::{BufRead, BufReader, Write};
use std::net::{SocketAddr, UdpSocket};
use std::process::{Child, ChildStdin, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// Maximum rumble duration in milliseconds for any single pulse.
const MAX_RUMBLE_MS: u32 = 4000;
/// Maximum pulse modulation frequency in Hertz (`0.0` = steady continuous rumble).
const MAX_RATE_HZ: f32 = 30.0;

/// Default `DS4Windows` DSU / Cemuhook UDP server address.
pub const DEFAULT_DSU_ADDR: &str = "127.0.0.1:26760";
/// Deadzone applied to analog stick axes.
const STICK_DEADZONE: f32 = 0.15;
/// DSU message id for controller data request / response.
const DSU_DATA_EVENT: u32 = 0x0010_0002;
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
    /// Number of open Sony `DualShock` 4 HID output handles (`0..=4`).
    pub hid_count: u8,
}

#[derive(Default)]
struct Shared {
    xinput: GamepadState,
    dsu: GamepadState,
    dsu_at: Option<Instant>,
}

/// Background controller hub polling `XInput` (Windows) and `DS4Windows` DSU UDP, plus
/// dual-motor `XInput` vibration (`XInputSetState`).
pub struct GamepadHub {
    shared: Arc<Mutex<Shared>>,
    stop: Arc<AtomicBool>,
    xinput_child: Option<Child>,
    xinput_stdin: Mutex<Option<ChildStdin>>,
    xinput_thread: Option<JoinHandle<()>>,
    dsu_thread: Option<JoinHandle<()>>,
}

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
            spawn_xinput(&shared, &stop)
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
        }
    }

    /// Triggers solid dual-motor controller vibration (`left` / `right` in `0.0..=1.0`,
    /// bounded to `<= 4000` ms). `DS4Windows` forwards `XInputSetState` straight to `DualShock` 4 motors.
    pub fn rumble(&self, left: f32, right: f32, duration_ms: u32) {
        self.rumble_modulated(left, right, duration_ms, 0.0);
    }

    /// Triggers dual-motor controller vibration with optional pulse modulation rate in Hz
    /// (`0.0` = steady continuous rumble, `0.5..=30.0` = oscillating pulse wave).
    pub fn rumble_modulated(&self, left: f32, right: f32, duration_ms: u32, rate_hz: f32) {
        self.send_helper_cmd(&format_rumble_command(left, right, duration_ms, rate_hz));
    }

    /// Updates the `DualShock` 4 HID lightbar RGB colour and hardware blink duty cycle (`0` = steady).
    pub fn set_lightbar(&self, rgb: [u8; 3], flash_on: u8, flash_off: u8) {
        self.send_helper_cmd(&format_lightbar_command(rgb, flash_on, flash_off));
    }

    /// Updates a specific `DualShock` 4 HID slot (`None` = broadcast all, `Some(idx)` = targeted),
    /// optionally forcing all other connected HID slots black (`solo: true`).
    pub fn set_lightbar_for(
        &self,
        slot: Option<u8>,
        solo: bool,
        rgb: [u8; 3],
        flash_on: u8,
        flash_off: u8,
    ) {
        self.send_helper_cmd(&format_lightbar_command_for(
            slot, solo, rgb, flash_on, flash_off,
        ));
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

    /// Immediately stops all controller vibration.
    pub fn stop_rumble(&self) {
        self.rumble(0.0, 0.0, 0);
    }

    /// Latest merged controller state (prefers fresh DSU UDP when active, otherwise `XInput`).
    #[must_use]
    pub fn state(&self) -> GamepadState {
        let guard = self.shared.lock().unwrap_or_else(PoisonError::into_inner);
        let dsu_fresh = guard.dsu.connected
            && guard
                .dsu_at
                .is_some_and(|at| Instant::now().duration_since(at) <= DSU_FRESH);
        let mut out = if dsu_fresh {
            guard.dsu
        } else if guard.xinput.connected {
            guard.xinput
        } else {
            GamepadState::default()
        };
        out.hid_connected = guard.xinput.hid_connected;
        out.hid_count = guard.xinput.hid_count;
        out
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

/// Formats one targeted lightbar command (`L <r> <g> <b> <on> <off> <slot> <solo>\n`).
///
/// `slot = None` broadcasts to all open Sony HID pads (`-1`), while `slot = Some(idx)` targets
/// HID handle `idx` (optionally setting `solo = true` so every other connected DS4 turns off).
#[must_use]
pub fn format_lightbar_command_for(
    slot: Option<u8>,
    solo: bool,
    rgb: [u8; 3],
    flash_on: u8,
    flash_off: u8,
) -> String {
    let slot_i8: i8 = slot.map_or(-1, |s| s.min(3) as i8);
    let solo_u8 = u8::from(solo);
    format!(
        "L {} {} {} {} {} {} {}\n",
        rgb[0], rgb[1], rgb[2], flash_on, flash_off, slot_i8, solo_u8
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
/// (`X <connected> <lx> <ly> <rx> <ry> <lt> <rt> <buttons> [<hid_count>]`).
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
    let hid_count = parts.next().and_then(|s| s.parse::<u8>().ok()).unwrap_or(0);
    let hid_connected = hid_count > 0;
    if conn == 0 {
        return Some(GamepadState {
            hid_connected,
            hid_count,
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
        hid_count,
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
        hid_count: 0,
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
            if let Some(state) = parse_dsu_packet(&buf[..n]) {
                let mut g = shared.lock().unwrap_or_else(PoisonError::into_inner);
                g.dsu = state;
                g.dsu_at = Some(Instant::now());
            }
        }
    }
}

#[allow(clippy::too_many_lines)]
fn spawn_xinput(
    shared: &Arc<Mutex<Shared>>,
    stop: &Arc<AtomicBool>,
) -> (Option<Child>, Option<ChildStdin>, Option<JoinHandle<()>>) {
    let pid = std::process::id();
    let script = r#"
$ErrorActionPreference = 'Stop';
Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Threading;
public static class LumapPad {
    class HidDev { public string Path; public IntPtr Handle; public int OutLen; }
    [StructLayout(LayoutKind.Sequential)]
    public struct State { public uint packet; public ushort buttons; public byte lt; public byte rt; public short lx; public short ly; public short rx; public short ry; }
    [StructLayout(LayoutKind.Sequential)]
    public struct Vibration { public ushort left; public ushort right; }
    [StructLayout(LayoutKind.Sequential)]
    public struct SpDevIf { public int cbSize; public Guid ClassGuid; public int Flags; public IntPtr Reserved; }
    [StructLayout(LayoutKind.Sequential)]
    public struct HidAttr { public int Size; public ushort Vid; public ushort Pid; public ushort Ver; }
    [StructLayout(LayoutKind.Sequential)]
    public struct HidCaps {
        public ushort Usage; public ushort UsagePage; public ushort InLen; public ushort OutLen; public ushort FeatLen;
        [MarshalAs(UnmanagedType.ByValArray, SizeConst = 17)] public ushort[] Reserved;
        public ushort NumLink; public ushort NumInB; public ushort NumInV; public ushort NumInI;
        public ushort NumOutB; public ushort NumOutV; public ushort NumOutI;
        public ushort NumFeatB; public ushort NumFeatV; public ushort NumFeatI;
    }

    [DllImport("xinput1_4.dll", EntryPoint="XInputGetState")] static extern uint Get14(uint i, out State s);
    [DllImport("xinput9_1_0.dll", EntryPoint="XInputGetState")] static extern uint Get91(uint i, out State s);
    [DllImport("xinput1_4.dll", EntryPoint="XInputSetState")] static extern uint Set14(uint i, ref Vibration v);
    [DllImport("xinput9_1_0.dll", EntryPoint="XInputSetState")] static extern uint Set91(uint i, ref Vibration v);

    [DllImport("hid.dll")] static extern void HidD_GetHidGuid(out Guid g);
    [DllImport("hid.dll")] static extern bool HidD_GetAttributes(IntPtr h, ref HidAttr a);
    [DllImport("hid.dll")] static extern bool HidD_GetPreparsedData(IntPtr h, out IntPtr p);
    [DllImport("hid.dll")] static extern bool HidD_FreePreparsedData(IntPtr p);
    [DllImport("hid.dll")] static extern int HidP_GetCaps(IntPtr p, out HidCaps c);
    [DllImport("setupapi.dll", CharSet=CharSet.Auto)] static extern IntPtr SetupDiGetClassDevs(ref Guid g, IntPtr e, IntPtr hw, uint f);
    [DllImport("setupapi.dll", CharSet=CharSet.Auto)] static extern bool SetupDiEnumDeviceInterfaces(IntPtr d, IntPtr i, ref Guid g, uint idx, ref SpDevIf ifd);
    [DllImport("setupapi.dll", CharSet=CharSet.Auto)] static extern bool SetupDiGetDeviceInterfaceDetail(IntPtr d, ref SpDevIf ifd, IntPtr b, uint sz, out uint req, IntPtr di);
    [DllImport("setupapi.dll")] static extern bool SetupDiDestroyDeviceInfoList(IntPtr d);
    [DllImport("kernel32.dll", CharSet=CharSet.Auto, SetLastError=true)] static extern IntPtr CreateFile(string fn, uint acc, uint shr, IntPtr sec, uint disp, uint flg, IntPtr t);
    [DllImport("kernel32.dll", SetLastError=true)] static extern bool WriteFile(IntPtr h, byte[] b, uint len, out uint wr, IntPtr ov);
    [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr h);

    static readonly object _lock = new object();
    static ushort _targetLeft, _targetRight;
    static long _startTicks, _untilTicks;
    static uint _rateHzX10;
    static int _lastSlot = -1;
    static ushort _lastLeft, _lastRight;

    static byte _curR = 232, _curG = 111, _curB = 44, _curOn = 0, _curOff = 0;
    static int _cmdSlot = -1;
    static bool _cmdSolo;
    static bool _hidDirty;
    static readonly List<HidDev> _hids = new List<HidDev>();
    static long _nextHidProbeTicks;
    static byte _lastHidL, _lastHidR;

    public static void StartStdinReader() {
        var t = new Thread(() => {
            string line;
            while ((line = Console.In.ReadLine()) != null) {
                var p = line.Split(' ');
                if (p.Length >= 4 && p[0] == "R") {
                    ushort l, r; uint ms; uint hz = 0;
                    if (ushort.TryParse(p[1], out l) && ushort.TryParse(p[2], out r) && uint.TryParse(p[3], out ms)) {
                        if (p.Length >= 5) uint.TryParse(p[4], out hz);
                        lock (_lock) {
                            _targetLeft = l; _targetRight = r; _rateHzX10 = hz;
                            _startTicks = DateTime.UtcNow.Ticks;
                            _untilTicks = ms == 0 ? 0 : _startTicks + (long)Math.Min(ms, 4000u) * 10000L;
                        }
                    }
                } else if (p.Length >= 6 && p[0] == "L") {
                    byte cr, cg, cb, con, coff;
                    if (byte.TryParse(p[1], out cr) && byte.TryParse(p[2], out cg) && byte.TryParse(p[3], out cb)
                        && byte.TryParse(p[4], out con) && byte.TryParse(p[5], out coff)) {
                        int slot = -1; bool solo = false;
                        if (p.Length >= 7) int.TryParse(p[6], out slot);
                        if (p.Length >= 8) solo = p[7] == "1";
                        lock (_lock) {
                            _curR = cr; _curG = cg; _curB = cb; _curOn = con; _curOff = coff;
                            _cmdSlot = slot; _cmdSolo = solo;
                            _hidDirty = true;
                        }
                    }
                }
            }
        });
        t.IsBackground = true;
        t.Start();
    }

    static void SetMotor(uint slot, ushort l, ushort r) {
        var v = new Vibration { left = l, right = r };
        try { Set14(slot, ref v); } catch (DllNotFoundException) { Set91(slot, ref v); }
    }

    static uint Crc32Bt(byte[] pkt, int lenWithoutCrc) {
        uint crc = 0xFFFFFFFFu ^ 0xA2u;
        for (int k = 0; k < 8; k++) crc = ((crc & 1u) != 0) ? ((crc >> 1) ^ 0xEDB88320u) : (crc >> 1);
        for (int i = 0; i < lenWithoutCrc; i++) {
            crc ^= pkt[i];
            for (int k = 0; k < 8; k++) crc = ((crc & 1u) != 0) ? ((crc >> 1) ^ 0xEDB88320u) : (crc >> 1);
        }
        return ~crc;
    }

    static void CloseHids() {
        for (int i = 0; i < _hids.Count; i++) { CloseHandle(_hids[i].Handle); }
        _hids.Clear();
    }

    static void EnsureHid(long nowTicks) {
        if (_hids.Count >= 4 || nowTicks < _nextHidProbeTicks) return;
        _nextHidProbeTicks = nowTicks + 20000000L;
        Guid g; HidD_GetHidGuid(out g);
        IntPtr devs = SetupDiGetClassDevs(ref g, IntPtr.Zero, IntPtr.Zero, 0x12);
        if (devs == (IntPtr)(-1)) return;
        try {
            SpDevIf ifd = new SpDevIf(); ifd.cbSize = (IntPtr.Size == 8) ? 32 : 28;
            for (uint idx = 0; SetupDiEnumDeviceInterfaces(devs, IntPtr.Zero, ref g, idx, ref ifd); idx++) {
                uint req = 0;
                SetupDiGetDeviceInterfaceDetail(devs, ref ifd, IntPtr.Zero, 0, out req, IntPtr.Zero);
                if (req == 0) continue;
                IntPtr mem = Marshal.AllocHGlobal((int)req);
                try {
                    Marshal.WriteInt32(mem, (IntPtr.Size == 8) ? 8 : 6);
                    if (!SetupDiGetDeviceInterfaceDetail(devs, ref ifd, mem, req, out req, IntPtr.Zero)) continue;
                    string path = Marshal.PtrToStringAuto(IntPtr.Add(mem, 4));
                    if (string.IsNullOrEmpty(path)) continue;
                    string key = path.ToLowerInvariant();
                    bool dup = false;
                    for (int k = 0; k < _hids.Count; k++) { if (_hids[k].Path == key) { dup = true; break; } }
                    if (dup) continue;
                    IntPtr h = CreateFile(path, 0xC0000000u, 3u, IntPtr.Zero, 3u, 0u, IntPtr.Zero);
                    if (h == (IntPtr)(-1)) continue;
                    HidAttr attr = new HidAttr(); attr.Size = Marshal.SizeOf(attr);
                    if (!HidD_GetAttributes(h, ref attr) || attr.Vid != 0x054C
                        || (attr.Pid != 0x09CC && attr.Pid != 0x05C4 && attr.Pid != 0x0BA0)) {
                        CloseHandle(h); continue;
                    }
                    IntPtr pp = IntPtr.Zero; HidCaps caps = new HidCaps();
                    if (HidD_GetPreparsedData(h, out pp)) { HidP_GetCaps(pp, out caps); HidD_FreePreparsedData(pp); }
                    if (caps.OutLen >= 32) {
                        _hids.Add(new HidDev { Path = key, Handle = h, OutLen = caps.OutLen });
                        _hidDirty = true;
                        if (_hids.Count >= 4) return;
                        continue;
                    }
                    CloseHandle(h);
                } finally { Marshal.FreeHGlobal(mem); }
            }
        } finally { SetupDiDestroyDeviceInfoList(devs); }
    }

    static void WriteHidAt(int idx, byte lb, byte rb, byte r, byte g, byte b, byte on, byte off, bool xinputActive) {
        if (idx < 0 || idx >= _hids.Count) return;
        HidDev dev = _hids[idx];
        if (dev.OutLen < 32) return;
        byte[] pkt = new byte[dev.OutLen];
        if (dev.OutLen >= 78) {
            pkt[0] = 0x11; pkt[1] = 0xC0; pkt[2] = 0x20;
            pkt[3] = xinputActive ? (byte)0x06 : (byte)0x07;
            pkt[6] = rb; pkt[7] = lb; pkt[8] = r; pkt[9] = g; pkt[10] = b; pkt[11] = on; pkt[12] = off;
            uint crc = Crc32Bt(pkt, 74);
            pkt[74] = (byte)(crc & 0xFF); pkt[75] = (byte)((crc >> 8) & 0xFF);
            pkt[76] = (byte)((crc >> 16) & 0xFF); pkt[77] = (byte)((crc >> 24) & 0xFF);
        } else {
            pkt[0] = 0x05;
            pkt[1] = xinputActive ? (byte)0x06 : (byte)0x07;
            pkt[4] = rb; pkt[5] = lb; pkt[6] = r; pkt[7] = g; pkt[8] = b; pkt[9] = on; pkt[10] = off;
        }
        uint wr = 0;
        if (!WriteFile(dev.Handle, pkt, (uint)pkt.Length, out wr, IntPtr.Zero)) {
            CloseHandle(dev.Handle);
            _hids.RemoveAt(idx);
        }
    }

    public static void ClearAll() {
        for (uint i = 0; i < 4; i++) { SetMotor(i, 0, 0); }
        byte cr, cg, cb;
        lock (_lock) { cr = _curR; cg = _curG; cb = _curB; }
        for (int i = _hids.Count - 1; i >= 0; i--) { WriteHidAt(i, 0, 0, cr, cg, cb, 0, 0, false); }
        CloseHids();
    }

    public static bool Poll(out State s, out int hidCount) {
        int active = -1;
        int firstConn = -1;
        int liveSlot = -1;
        State firstState = new State();
        State prevState = new State();
        State liveState = new State();
        for (uint i = 0; i < 4; i++) {
            State tmp;
            uint r;
            try { r = Get14(i, out tmp); } catch (DllNotFoundException) { r = Get91(i, out tmp); }
            if (r == 0) {
                if (firstConn < 0) { firstConn = (int)i; firstState = tmp; }
                if ((int)i == _lastSlot) { prevState = tmp; }
                bool hasInput = tmp.buttons != 0 || tmp.lt > 20 || tmp.rt > 20
                    || Math.Abs((int)tmp.lx) > 8000 || Math.Abs((int)tmp.ly) > 8000
                    || Math.Abs((int)tmp.rx) > 8000 || Math.Abs((int)tmp.ry) > 8000;
                if (hasInput && liveSlot < 0) { liveSlot = (int)i; liveState = tmp; }
            }
        }
        if (liveSlot >= 0) { active = liveSlot; s = liveState; }
        else if (_lastSlot >= 0 && firstConn >= 0 && (prevState.packet != 0 || prevState.buttons != 0 || _lastSlot == firstConn)) {
            uint r; State checkPrev;
            try { r = Get14((uint)_lastSlot, out checkPrev); } catch (DllNotFoundException) { r = Get91((uint)_lastSlot, out checkPrev); }
            if (r == 0) { active = _lastSlot; s = checkPrev; }
            else { active = firstConn; s = firstState; }
        } else if (firstConn >= 0) {
            active = firstConn; s = firstState;
        } else {
            s = new State();
        }
        long now = DateTime.UtcNow.Ticks;
        EnsureHid(now);
        bool hidReady = _hids.Count > 0;

        ushort wantL = 0, wantR = 0;
        byte lr, lg, lb, lon, loff;
        int slot; bool solo;
        bool flushHid = false;
        lock (_lock) {
            if (now < _untilTicks) {
                bool onPhase = true;
                if (_rateHzX10 > 0) {
                    double elapsedMs = (now - _startTicks) / 10000.0;
                    double periodMs = 10000.0 / _rateHzX10;
                    onPhase = (elapsedMs % periodMs) < (periodMs * 0.55);
                }
                if (onPhase) { wantL = _targetLeft; wantR = _targetRight; }
            }
            lr = _curR; lg = _curG; lb = _curB; lon = _curOn; loff = _curOff;
            slot = _cmdSlot; solo = _cmdSolo;
            byte hl = (active < 0) ? (byte)(wantL >> 8) : (byte)0;
            byte hr = (active < 0) ? (byte)(wantR >> 8) : (byte)0;
            if (_hidDirty || hl != _lastHidL || hr != _lastHidR) {
                flushHid = hidReady;
                _hidDirty = false;
                _lastHidL = hl;
                _lastHidR = hr;
            }
        }
        if (_lastSlot >= 0 && _lastSlot != active && (_lastLeft != 0 || _lastRight != 0)) {
            SetMotor((uint)_lastSlot, 0, 0);
            _lastLeft = 0; _lastRight = 0;
        }
        if (active >= 0 && (wantL != _lastLeft || wantR != _lastRight || active != _lastSlot)) {
            SetMotor((uint)active, wantL, wantR);
            _lastLeft = wantL; _lastRight = wantR;
        }
        if (flushHid) {
            if (slot < 0) {
                for (int i = _hids.Count - 1; i >= 0; i--) {
                    WriteHidAt(i, _lastHidL, _lastHidR, lr, lg, lb, lon, loff, active >= 0);
                }
            } else if (solo) {
                for (int i = _hids.Count - 1; i >= 0; i--) {
                    if (i == slot) WriteHidAt(i, _lastHidL, _lastHidR, lr, lg, lb, lon, loff, active >= 0);
                    else WriteHidAt(i, 0, 0, 0, 0, 0, 0, 0, active >= 0);
                }
            } else if (slot < _hids.Count) {
                WriteHidAt(slot, _lastHidL, _lastHidR, lr, lg, lb, lon, loff, active >= 0);
            }
        }
        hidCount = _hids.Count;
        _lastSlot = active;
        return active >= 0;
    }
}
'@
[LumapPad]::StartStdinReader()
$parent = Get-Process -Id __PID__ -ErrorAction SilentlyContinue
try {
    while ($parent -and !$parent.HasExited) {
        $st = New-Object LumapPad+State
        $hidCount = 0
        if ([LumapPad]::Poll([ref]$st, [ref]$hidCount)) {
            [Console]::Out.WriteLine("X 1 $($st.lx) $($st.ly) $($st.rx) $($st.ry) $($st.lt) $($st.rt) $($st.buttons) $hidCount")
        } else {
            [Console]::Out.WriteLine("X 0 0 0 0 0 0 0 0 $hidCount")
        }
        [Console]::Out.Flush()
        Start-Sleep -Milliseconds 10
    }
} finally {
    [LumapPad]::ClearAll()
}
"#
    .replace("__PID__", &pid.to_string());
    let Ok(mut child) = super::background("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    else {
        return (None, None, None);
    };
    let stdin = child.stdin.take();
    let Some(stdout) = child.stdout.take() else {
        let _ = child.kill();
        return (None, None, None);
    };
    let s = Arc::clone(shared);
    let st = Arc::clone(stop);
    let handle = std::thread::Builder::new()
        .name("lumap-xinput-gamepad".into())
        .spawn(move || {
            let reader = BufReader::new(stdout);
            for line in reader.lines() {
                if st.load(Ordering::Relaxed) {
                    break;
                }
                let Ok(line) = line else { break };
                if let Some(state) = parse_xinput_line(&line) {
                    let mut g = s.lock().unwrap_or_else(PoisonError::into_inner);
                    g.xinput = state;
                }
            }
        })
        .ok();
    (Some(child), stdin, handle)
}

#[cfg(test)]
#[allow(clippy::float_cmp, clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn parses_xinput_lines_with_deadzone_triggers_and_buttons() {
        assert_eq!(parse_xinput_line("bad"), None);
        assert_eq!(
            parse_xinput_line("X 0 0 0 0 0 0 0 0").unwrap(),
            GamepadState::default()
        );
        let drift = parse_xinput_line("X 1 2000 -1000 0 0 0 0 0").unwrap();
        assert!(drift.connected);
        assert_eq!(drift.source, GamepadSource::XInput);
        assert_eq!(drift.left_x, 0.0);
        assert_eq!(drift.left_y, 0.0);

        let active = parse_xinput_line("X 1 32767 16384 -32767 0 128 255 4116").unwrap();
        assert!((active.left_x - 1.0).abs() < 1e-4);
        assert!(active.left_y > 0.35);
        assert!((active.right_x + 1.0).abs() < 1e-4);
        assert_eq!(active.lt, 128);
        assert_eq!(active.rt, 255);
        assert!(active.buttons.has(GamepadButtons::DPAD_LEFT));
        assert!(active.buttons.has(GamepadButtons::OPTIONS));
        assert!(active.buttons.has(GamepadButtons::SOUTH));
    }

    #[test]
    fn builds_valid_dsu_subscribe_and_parses_ds4_touchpad_battery_packet() {
        let sub = build_dsu_subscribe_packet();
        assert_eq!(&sub[0..4], b"DSUC");
        assert_ne!(&sub[8..12], &[0, 0, 0, 0]);

        let mut pkt = [0u8; 80];
        pkt[0..4].copy_from_slice(b"DSUS");
        pkt[16..20].copy_from_slice(&DSU_DATA_EVENT.to_le_bytes());
        pkt[21] = 2; // connected
        pkt[30] = 0x04; // High battery
        pkt[36] = 0x20 | 0x08; // dpad_right + options
        pkt[37] = 0x40 | 0x10; // cross + triangle
        pkt[40] = 255; // full right stick
        pkt[41] = 128; // centred Y
        pkt[54] = 90;
        pkt[55] = 240;
        pkt[56] = 1; // touchpad finger 1 active
        pkt[58..60].copy_from_slice(&960u16.to_le_bytes());
        pkt[60..62].copy_from_slice(&470u16.to_le_bytes());

        let state = parse_dsu_packet(&pkt).unwrap();
        assert!(state.connected);
        assert_eq!(state.source, GamepadSource::Ds4Udp);
        assert_eq!(state.battery, Some("High"));
        assert_eq!(state.lt, 90);
        assert_eq!(state.rt, 240);
        assert!(state.buttons.has(GamepadButtons::DPAD_RIGHT));
        assert!(state.buttons.has(GamepadButtons::OPTIONS));
        assert!(state.buttons.has(GamepadButtons::SOUTH));
        assert!(state.buttons.has(GamepadButtons::NORTH));
        assert!((state.left_x - 1.0).abs() < 1e-4);
        let (tx, ty) = state.touch.unwrap();
        assert!((tx - 0.5).abs() < 0.01);
        assert!((ty - 0.5).abs() < 0.01);
    }

    #[test]
    fn hub_prefers_fresh_dsu_over_xinput() {
        let hub = GamepadHub::start_inner(None, false);
        {
            let mut g = hub.shared.lock().unwrap();
            g.xinput = GamepadState {
                connected: true,
                source: GamepadSource::XInput,
                left_x: -0.5,
                ..GamepadState::default()
            };
        }
        assert_eq!(hub.state().source, GamepadSource::XInput);
        {
            let mut g = hub.shared.lock().unwrap();
            g.dsu = GamepadState {
                connected: true,
                source: GamepadSource::Ds4Udp,
                touch: Some((0.75, 0.25)),
                ..GamepadState::default()
            };
            g.dsu_at = Some(Instant::now());
        }
        assert_eq!(hub.state().source, GamepadSource::Ds4Udp);
        assert_eq!(hub.state().touch, Some((0.75, 0.25)));
    }

    #[test]
    fn format_rumble_and_lightbar_commands_clamp_inputs() {
        assert_eq!(
            format_rumble_command(1.0, 0.5, 150, 14.0),
            "R 65535 32768 150 140\n"
        );
        assert_eq!(
            format_rumble_command(2.0, -1.0, 9999, 99.0),
            "R 65535 0 4000 300\n"
        );
        assert_eq!(format_rumble_command(0.8, 0.8, 0, 10.0), "R 0 0 0 0\n");
        assert_eq!(
            format_rumble_command(f32::NAN, 0.0, 50, f32::NAN),
            "R 0 0 50 0\n"
        );
        assert_eq!(
            format_lightbar_command([232, 111, 44], 25, 10),
            "L 232 111 44 25 10\n"
        );
        assert_eq!(
            format_lightbar_command_for(None, false, [255, 128, 0], 0, 0),
            "L 255 128 0 0 0 -1 0\n"
        );
        assert_eq!(
            format_lightbar_command_for(Some(1), false, [10, 20, 30], 5, 6),
            "L 10 20 30 5 6 1 0\n"
        );
        assert_eq!(
            format_lightbar_command_for(Some(0), true, [255, 255, 255], 0, 0),
            "L 255 255 255 0 0 0 1\n"
        );
        let no_hid = parse_xinput_line("X 1 0 0 0 0 0 0 0 0").unwrap();
        assert!(no_hid.connected);
        assert!(!no_hid.hid_connected);
        assert_eq!(no_hid.hid_count, 0);

        let with_hid = parse_xinput_line("X 1 0 0 0 0 0 0 0 1").unwrap();
        assert!(with_hid.connected);
        assert!(with_hid.hid_connected);
        assert_eq!(with_hid.hid_count, 1);

        let two_hids = parse_xinput_line("X 0 0 0 0 0 0 0 0 2").unwrap();
        assert!(!two_hids.connected);
        assert!(two_hids.hid_connected);
        assert_eq!(two_hids.hid_count, 2);
    }
}
