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
//! under a stable id ([`devices`]) and [`GamepadHub::rumble_on`] buzzes one of them. A Sony
//! pad with no `DS4Windows` is read and driven straight over HID by the helper ([`sony`]): its
//! own card, its own rumble and its own light bar. A pad `DS4Windows` has keeps its own light
//! bar too, found by its MAC ([`sony::claim_handles`]). `XInput` has four slots (Windows'
//! limit); the Sony handles past them are lumap's to open, up to [`sony::MAX_SONY`]. Sticks
//! are handed on raw; each pad's measured rest is taken off first ([`rest::centre_state`]),
//! then the one user deadzone is applied where they are read ([`apply_deadzone`]).

use super::awake::System;
use std::io::Write;
use std::net::{SocketAddr, UdpSocket};
use std::process::Child;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{sync_channel, SyncSender, TrySendError};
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
    /// A Sony `DualSense` or `DualShock` 4 read straight over HID, with no `DS4Windows`.
    SonyHid,
}

impl GamepadSource {
    /// Short human-readable label for the UI badge.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::None => "No controller",
            Self::XInput => "XInput (DS4Windows)",
            Self::Ds4Udp => "DS4Windows UDP",
            Self::SonyHid => "Sony direct",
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
    /// True when the pad reports motion (DSU and Sony HID do; `XInput` has no motion sensors).
    pub motion: bool,
    /// Accelerometer `[x, y, z]` in g, gravity included (about 1 g at rest).
    pub accel: [f32; 3],
    /// Gyroscope `[pitch, yaw, roll]` in degrees per second.
    pub gyro: [f32; 3],
}

impl GamepadState {
    /// True when the controller reports low or dying battery over DSU.
    #[must_use]
    pub fn is_low_battery(&self) -> bool {
        matches!(self.battery, Some("Low" | "Dying"))
    }

    /// How far the pad is tilted sideways, `-1.0..=1.0` (positive: right side down), full at
    /// [`TILT_FULL_G`] of sideways gravity, `None` when it reports no motion. Tilt steers the
    /// game when `/game/tilt` is on.
    #[must_use]
    pub fn tilt_x(&self) -> Option<f32> {
        if !self.motion || !self.accel.iter().all(|v| v.is_finite()) {
            return None;
        }
        // Lying flat, gravity is straight down; rolled right, the up reaction leans to -x.
        Some((-self.accel[0] / TILT_FULL_G).clamp(-1.0, 1.0))
    }

    /// True when the controller reports critically low (`Dying`) battery over DSU.
    #[must_use]
    pub fn is_critical_battery(&self) -> bool {
        matches!(self.battery, Some("Dying"))
    }
}

/// The sideways gravity (in g) that reads as full tilt: about 35 degrees.
pub const TILT_FULL_G: f32 = 0.57;

/// How long an `XInput` slot counts as connected after its last line (lines come every 10 ms).
const XINPUT_FRESH: Duration = Duration::from_millis(300);
/// How long the DSU server counts as heard after its last packet.
const DSU_HEARD: Duration = Duration::from_secs(5);

/// How many commands may wait for the helper before new ones are dropped.
const COMMANDS_WAITING: usize = 64;

/// How long closing waits for the last command (stop every motor) to reach the helper.
const LAST_COMMAND: Duration = Duration::from_millis(200);

/// How long closing then waits for the helper to pass it on to the pads and end by itself.
const LAST_REPORT: Duration = Duration::from_millis(400);

/// The queue to the helper and the thread that empties it.
struct Commands {
    queue: SyncSender<String>,
    writer: JoinHandle<()>,
}

impl Commands {
    /// Takes no more commands and gives those waiting [`LAST_COMMAND`] to be written.
    fn finish(self) {
        drop(self.queue);
        let until = Instant::now() + LAST_COMMAND;
        while !self.writer.is_finished() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

/// Writes commands to `out` on a thread of its own. The helper stops reading when a pad that
/// has gone away holds up its Bluetooth write; a pipe nobody reads fills, and writing to it
/// from the frame loop would then freeze the whole app.
fn command_writer(mut out: impl Write + Send + 'static) -> Option<Commands> {
    let (queue, rx) = sync_channel::<String>(COMMANDS_WAITING);
    let writer = std::thread::Builder::new()
        .name("lumap-gamepad-commands".into())
        .spawn(move || {
            let doing = lumap_core::flight::thread("controller commands", "waiting for a command");
            for cmd in rx {
                doing.now("writing to the controller helper");
                if out.write_all(cmd.as_bytes()).is_err() || out.flush().is_err() {
                    return;
                }
                doing.now("waiting for a command");
            }
        })
        .ok()?;
    Some(Commands { queue, writer })
}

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
    /// Each Sony HID handle's last `S` line (link, MAC, pad) and when it came.
    sony: [Option<SonyPad>; sony::MAX_SONY],
    /// `XInput` pads that may be one of the Sony pads (see [`twins`]).
    twins: Twins,
}

/// One Sony HID handle as the helper last reported it.
#[derive(Debug, Clone, Copy, PartialEq)]
struct SonyPad {
    link: HidLink,
    mac: Option<[u8; 6]>,
    state: Option<GamepadState>,
    at: Instant,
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

    /// Takes one helper `S` line: a Sony HID handle and the pad its latest report shows.
    fn take_sony(&mut self, line: &SonyLine, now: Instant) {
        if let Some(e) = self.sony.get_mut(usize::from(line.idx)) {
            *e = Some(SonyPad {
                link: line.link,
                mac: line.mac,
                state: line.state(),
                at: now,
            });
        }
    }

    /// The Sony handles open at `now` (heard within [`XINPUT_FRESH`]).
    fn sony_links(&self, now: Instant) -> [Option<HidLink>; sony::MAX_SONY] {
        self.sony.map(|e| {
            e.filter(|p| now.saturating_duration_since(p.at) <= XINPUT_FRESH)
                .map(|p| p.link)
        })
    }

    /// True when an `XInput` pad is live at `now` (`DS4Windows` drives the motors then).
    fn xinput_live(&self, now: Instant) -> bool {
        self.xinput
            .iter()
            .flatten()
            .any(|(s, at)| s.connected && now.saturating_duration_since(*at) <= XINPUT_FRESH)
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
        let open: Vec<(u8, SonyPad)> = self
            .sony
            .iter()
            .zip(0u8..)
            .filter_map(|(e, i)| {
                let p = e.filter(|p| now.saturating_duration_since(p.at) <= XINPUT_FRESH)?;
                Some((i, p))
            })
            .collect();
        self.find_twins(&fresh_x, &fresh_d, &open, now);
        let mut devs = merge_devices(&fresh_x, &fresh_d, &mut self.slot_mac);
        let fresh_s: Vec<(u8, Option<[u8; 6]>, GamepadState)> = open
            .iter()
            .filter_map(|(i, p)| Some((*i, p.mac, p.state?)))
            .collect();
        let heard = self.dsu_heard(now);
        sony::add_sony_pads(&mut devs, &fresh_s, heard);
        let handles: Vec<_> = open.iter().map(|(i, p)| (*i, p.mac)).collect();
        sony::claim_handles(&mut devs, &handles);
        for d in &mut devs {
            // A helper that names no handles says only whether one is open.
            let link = match d.light {
                Some(i) => self.sony[usize::from(i)].map(|p| p.link),
                None => open.is_empty().then_some(self.hid),
            }
            .unwrap_or_default();
            d.state.hid_connected = link.open;
            d.state.hid_pid = link.pid;
        }
        devs
    }

    /// Watches the `XInput` pads nobody knows the MAC of beside the Sony pads nobody else has:
    /// one that turns out to be the other takes its MAC, and is listed once from then on.
    fn find_twins(
        &mut self,
        xinput: &[Option<GamepadState>; 4],
        dsu: &[(u8, [u8; 6], GamepadState)],
        open: &[(u8, SonyPad)],
        now: Instant,
    ) {
        let slots: Vec<(u8, GamepadState)> = (0u8..)
            .zip(xinput)
            .filter(|(k, _)| self.slot_mac[usize::from(*k)].is_none())
            .filter_map(|(k, s)| Some((k, (*s)?)))
            .collect();
        let sony: Vec<([u8; 6], GamepadState)> = open
            .iter()
            .filter_map(|(_, p)| Some((p.mac?, p.state?)))
            .filter(|(m, _)| !self.slot_mac.contains(&Some(*m)))
            .filter(|(m, _)| dsu.iter().all(|(_, d, _)| d != m))
            .collect();
        if let Some((slot, mac)) = self.twins.watch(&slots, &sony, now) {
            self.slot_mac[usize::from(slot)] = Some(mac);
        }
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
    commands: Mutex<Option<Commands>>,
    xinput_thread: Option<JoinHandle<()>>,
    dsu_thread: Option<JoinHandle<()>>,
    /// Every Sony handle's motors and light bar, resent whenever either changes or the handle
    /// links again.
    hid: Mutex<HidPads>,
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
            commands: Mutex::new(xinput_stdin.and_then(command_writer)),
            xinput_thread,
            dsu_thread,
            hid: Mutex::new(HidPads::default()),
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
        self.rumble_on(None, left, right, duration_ms, rate_hz);
    }

    /// Vibration on one pad: its `XInput` slot (`0..=3`), a Sony pad read over HID
    /// ([`sony::SONY_RUMBLE_BASE`] `+ handle`, as its [`ControllerDevice::rumble_slot`] says),
    /// or with `None` the first pad (the first Sony pad when no `XInput` pad is live). A zero
    /// length stops that pad only (with `None`, every pad). Each pad rumbles on its own, at
    /// the same time.
    pub fn rumble_on(
        &self,
        slot: Option<u8>,
        left: f32,
        right: f32,
        duration_ms: u32,
        rate_hz: f32,
    ) {
        if slot.is_none() && duration_ms == 0 {
            self.stop_rumble();
            return;
        }
        let now = Instant::now();
        let (links, xinput_live) = self.sony_now(now);
        let sony_target = {
            let mut hid = self.hid.lock().unwrap_or_else(PoisonError::into_inner);
            hid.set_links(&links);
            let idx = sony::sony_index(slot)
                .or_else(|| hid.first_open().filter(|_| slot.is_none() && !xinput_live));
            idx.map(|i| {
                hid.rumble(i, left, right, duration_ms, rate_hz, now);
                hid.tick(now, !xinput_live)
            })
        };
        match sony_target {
            Some(cmds) => {
                for c in cmds {
                    self.send_helper_cmd(&c);
                }
            }
            None => self.send_helper_cmd(&format_rumble_command_for(
                slot,
                left,
                right,
                duration_ms,
                rate_hz,
            )),
        }
    }

    /// Updates the light bar RGB colour and hardware blink duty cycle (`0` = steady; a
    /// `DualSense` shows a blinking colour steady) of the first Sony pad linked.
    pub fn set_lightbar(&self, rgb: [u8; 3], flash_on: u8, flash_off: u8) {
        self.set_lightbar_on(None, rgb, flash_on, flash_off);
    }

    /// The light bar of one pad, by its Sony handle ([`ControllerDevice::light`]); with `None`
    /// the first Sony pad linked. Every pad keeps its own colour. A pad not linked yet is given
    /// its colour when it links.
    pub fn set_lightbar_on(&self, handle: Option<u8>, rgb: [u8; 3], flash_on: u8, flash_off: u8) {
        let now = Instant::now();
        let (links, xinput_live) = self.sony_now(now);
        let cmds = {
            let mut hid = self.hid.lock().unwrap_or_else(PoisonError::into_inner);
            hid.set_links(&links);
            let idx = handle.or_else(|| hid.first_open()).unwrap_or(0);
            hid.set_lightbar(idx, rgb, flash_on, flash_off);
            hid.tick(now, !xinput_live)
        };
        for c in cmds {
            self.send_helper_cmd(&c);
        }
    }

    /// A light bar lumap can reach that is none of `devices`' as far as it can tell (a pad
    /// another app holds, or one `DS4Windows` shows without saying which).
    #[must_use]
    pub fn spare_light(&self, devices: &[ControllerDevice]) -> Option<u8> {
        let g = self.shared.lock().unwrap_or_else(PoisonError::into_inner);
        let links = g.sony_links(Instant::now());
        let open: Vec<(u8, Option<[u8; 6]>)> = (0u8..)
            .zip(links)
            .filter_map(|(i, link)| link.map(|_| (i, None)))
            .collect();
        sony::spare_handle(devices, &open)
    }

    /// The Sony handles open at `now` and whether an `XInput` pad is live.
    fn sony_now(&self, now: Instant) -> ([Option<HidLink>; sony::MAX_SONY], bool) {
        let g = self.shared.lock().unwrap_or_else(PoisonError::into_inner);
        (g.sony_links(now), g.xinput_live(now))
    }

    /// Brings every Sony pad's report up to date (a rumble's level over time, a pad that
    /// linked again).
    fn tick_sony(&self, now: Instant) {
        let (links, xinput_live) = self.sony_now(now);
        let cmds = {
            let mut hid = self.hid.lock().unwrap_or_else(PoisonError::into_inner);
            hid.set_links(&links);
            hid.tick(now, !xinput_live)
        };
        for c in cmds {
            self.send_helper_cmd(&c);
        }
    }

    /// Hands the helper a command without ever waiting for it; one too many is dropped (a
    /// helper that far behind is stuck, and every rumble ends by itself).
    fn send_helper_cmd(&self, cmd: &str) {
        let mut guard = self.commands.lock().unwrap_or_else(PoisonError::into_inner);
        let sent = guard.as_ref().map(|c| c.queue.try_send(cmd.to_string()));
        if matches!(sent, Some(Err(TrySendError::Disconnected(_)))) {
            *guard = None;
        }
    }

    /// Immediately stops all controller vibration on every pad.
    pub fn stop_rumble(&self) {
        self.send_helper_cmd(&format_rumble_command(0.0, 0.0, 0, 0.0));
        let now = Instant::now();
        self.hid
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .stop_all(now);
        self.tick_sony(now);
    }

    /// Every controller connected now, in slot order (see [`devices`]), Sony pads read over
    /// HID last. Also brings each Sony pad's motors and light bar up to date (a rumble's level
    /// over time, the colour of a pad that has just linked).
    #[must_use]
    pub fn devices(&self) -> Vec<ControllerDevice> {
        let now = Instant::now();
        let devs = {
            let mut g = self.shared.lock().unwrap_or_else(PoisonError::into_inner);
            g.devices(now)
        };
        self.tick_sony(now);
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
            let mut guard = self.commands.lock().unwrap_or_else(PoisonError::into_inner);
            if let Some(commands) = guard.take() {
                commands.finish();
            }
        }
        if let Some(mut child) = self.xinput_child.take() {
            // The end of its orders ends the helper, once the pads have had their last one.
            let until = Instant::now() + LAST_REPORT;
            while matches!(child.try_wait(), Ok(None)) && Instant::now() < until {
                std::thread::sleep(Duration::from_millis(5));
            }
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
pub mod sony;
mod twins;
use devices::merge_devices;
pub use devices::{ControllerDevice, ControllerKey};
pub use protocol::{
    apply_deadzone, build_dsu_subscribe_packet, format_hid_command, format_hid_command_to,
    format_lightbar_command, format_rumble_command, format_rumble_command_for, parse_dsu_packet,
    parse_dsu_reading, parse_xinput_line, parse_xinput_slot_line, DsuReading, HidLink, XInputLine,
};
use sony::{HidPads, SonyLine};
use twins::Twins;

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
mod crowd_tests;
#[cfg(test)]
mod tests;
