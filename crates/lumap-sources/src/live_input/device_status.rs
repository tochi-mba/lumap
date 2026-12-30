//! The computer's own device status, for a panel on the wall: its battery, its Wi-Fi, and the
//! battery of the phone linked to it.
//!
//! On Windows the battery comes from WMI (`Win32_Battery`, through PowerShell), whether the Wi-Fi
//! is connected from its network adapter (the same class `Get-NetAdapter` reads: numbers, so the
//! language of Windows does not matter, and no permission is asked for), its signal and name from
//! `netsh wlan show interfaces` (which Windows may refuse without the location permission), and
//! the phone's battery from the card Phone Link writes for the
//! Start menu (`StartMenuCompanion.json`). That card holds more than the battery (the phone's
//! name, recent messages), so only the battery line is ever taken from it: the rest is never
//! kept, logged or passed on. The Wi-Fi network's name is read only while a panel asks for it.
//! Other systems have no reader yet and say every item is unknown.
//!
//! Reading takes a second or more (PowerShell starts slowly), so it is never done on a frame:
//! one thread for the whole app reads every [`EVERY`] while some panel, rule or power setting
//! asks, and stops a minute after the last one did. It reads the Wi-Fi and the phone only for a
//! panel or a rule that shows them. What was read before a pause is forgotten: nobody is shown the
//! Wi-Fi of hours ago.

use super::awake::System;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime};

/// How often the system is read while a panel is shown.
pub const EVERY: Duration = Duration::from_secs(20);
/// How often the reader looks whether more is wanted between two reads.
const NAP: Duration = Duration::from_secs(1);
/// The reader stops once nothing has asked for this long.
const IDLE: Duration = Duration::from_mins(1);
/// The phone's card is older than this when Phone Link has lost the phone: its battery is
/// then not known.
const PHONE_STALE: Duration = Duration::from_mins(30);
/// The most a command is waited for.
const PATIENCE: Duration = Duration::from_secs(20);

/// A battery's charge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Power {
    /// Percent charged, 0 to 100.
    pub percent: u8,
    /// On the charger (charging, or full and held there).
    pub plugged: bool,
}

/// The Wi-Fi link.
#[derive(Debug, Clone, PartialEq)]
pub struct Wifi {
    /// Connected to a network.
    pub connected: bool,
    /// Signal strength, 0 to 100; `None` when Windows says only that it is connected.
    pub signal: Option<u8>,
    /// Receive rate in megabits a second, when known.
    pub mbps: Option<f32>,
    /// The network's name, only when asked for.
    pub ssid: Option<String>,
}

/// The phone, as far as Phone Link knows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phone {
    /// Nothing could be read.
    Unknown,
    /// No phone is linked to this computer.
    NotLinked,
    /// Its battery.
    Battery(Power),
}

/// One reading of everything.
#[derive(Debug, Clone, PartialEq)]
pub struct Reading {
    /// The computer's own battery; `None` when it has none or it cannot be read.
    pub laptop: Option<Power>,
    /// The Wi-Fi; `None` when the computer has no Wi-Fi or it cannot be read.
    pub wifi: Option<Wifi>,
    /// The phone.
    pub phone: Phone,
    /// True when the OS reports Energy Saver / Battery Saver active.
    pub energy_saver: bool,
}

impl Reading {
    /// Nothing known.
    #[must_use]
    pub fn unknown() -> Self {
        Self {
            laptop: None,
            wifi: None,
            phone: Phone::Unknown,
            energy_saver: false,
        }
    }
}

/// Somewhere device status is read from.
pub trait DeviceStatus: Send + Sync {
    /// Reads everything now (slow: call it off the frame). The network's name is read only
    /// when `ssid` is true.
    fn read(&self, ssid: bool) -> Reading;

    /// Reads the computer's own battery and energy saver alone, which costs less.
    fn read_power(&self) -> Reading {
        self.read(false)
    }

    /// Reads battery and energy saver, returning `None` when a transient failure prevented reading.
    fn try_read_power(&self) -> Option<Reading> {
        Some(self.read_power())
    }
}

/// Says every item is unknown: a system with no reader.
#[derive(Debug, Default, Clone, Copy)]
pub struct NoStatus;

impl DeviceStatus for NoStatus {
    fn read(&self, _ssid: bool) -> Reading {
        Reading::unknown()
    }
}

/// A reading given by hand, for tests.
#[derive(Debug)]
pub struct FakeStatus(pub Mutex<Reading>);

impl FakeStatus {
    /// Reads `reading` until told otherwise.
    #[must_use]
    pub fn new(reading: Reading) -> Self {
        Self(Mutex::new(reading))
    }

    /// Reads `reading` from now on.
    pub fn set(&self, reading: Reading) {
        if let Ok(mut r) = self.0.lock() {
            *r = reading;
        }
    }
}

impl DeviceStatus for FakeStatus {
    fn read(&self, ssid: bool) -> Reading {
        let mut r = self
            .0
            .lock()
            .map_or_else(|_| Reading::unknown(), |r| r.clone());
        if !ssid {
            if let Some(w) = &mut r.wifi {
                w.ssid = None;
            }
        }
        r
    }
}

/// Windows: WMI, `netsh` and Phone Link's card.
#[derive(Debug, Default, Clone, Copy)]
pub struct WindowsStatus;

/// Reads charge percent, battery state, and Windows Energy Saver via inbox `WinRT` `PowerManager`
/// (with `Win32_Battery` fallback if `PowerManager` is unavailable).
const BATTERY_SCRIPT: &str = "try { \
    [Windows.System.Power.PowerManager, Windows.System.Power, ContentType=WindowsRuntime] | Out-Null; \
    Write-Output ('winrt {0} {1} {2}' -f [Windows.System.Power.PowerManager]::RemainingChargePercent, [Windows.System.Power.PowerManager]::BatteryStatus, [Windows.System.Power.PowerManager]::EnergySaverStatus) \
} catch { \
    Get-CimInstance Win32_Battery | ForEach-Object { \"$($_.EstimatedChargeRemaining) $($_.BatteryStatus)\" } \
}";

/// Says for each Wi-Fi adapter whether it is connected (1) or not (2), and how fast it receives in
/// bits a second. `9` is the kind Windows gives Wi-Fi; the made-up adapters beside it are no
/// hardware.
const ADAPTER_SCRIPT: &str = "try { \
    Get-CimInstance -Namespace root/StandardCimv2 -ClassName MSFT_NetAdapter -ErrorAction Stop | \
    Where-Object { $_.NdisPhysicalMedium -eq 9 -and $_.HardwareInterface } | \
    ForEach-Object { 'wifi {0} {1}' -f [int]$_.MediaConnectState, $_.ReceiveLinkSpeed } \
} catch { }";

/// Runs a PowerShell script and gives what it printed.
fn powershell(script: &str) -> Option<String> {
    output(
        "powershell",
        &["-NoProfile", "-NonInteractive", "-Command", script],
    )
}

/// Runs a command and gives what it printed, or `None` when it would not run, failed or took
/// longer than [`PATIENCE`].
pub(super) fn output(program: &str, args: &[&str]) -> Option<String> {
    let mut child = super::background(program)
        .args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .ok()?;
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if started.elapsed() < PATIENCE => {
                std::thread::sleep(Duration::from_millis(50));
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
    // Windows prints its own words in the code page of its language, not in UTF-8.
    let mut text = Vec::new();
    std::io::Read::read_to_end(&mut child.stdout.take()?, &mut text).ok()?;
    Some(String::from_utf8_lossy(&text).into_owned())
}

/// Where Phone Link keeps the Start menu's phone card, under `%LOCALAPPDATA%`.
fn phone_card(local: &Path) -> PathBuf {
    local
        .join("Packages")
        .join("Microsoft.YourPhone_8wekyb3d8bbwe")
        .join("LocalState")
        .join("StartMenu")
        .join("StartMenuCompanion.json")
}

/// The phone from Phone Link's card at `path`, which was last written `age` ago. Only the
/// battery is taken from it.
fn read_phone(path: &Path, age: Option<Duration>) -> Phone {
    let Some(age) = age else {
        // No card: no phone was ever linked here.
        return Phone::NotLinked;
    };
    if age > PHONE_STALE {
        return Phone::Unknown;
    }
    match std::fs::read(path) {
        Ok(bytes) => {
            phone_battery(&String::from_utf8_lossy(&bytes)).map_or(Phone::Unknown, Phone::Battery)
        }
        Err(_) => Phone::Unknown,
    }
}

impl DeviceStatus for WindowsStatus {
    fn read(&self, ssid: bool) -> Reading {
        let said = powershell(&format!("{BATTERY_SCRIPT}; {ADAPTER_SCRIPT}")).unwrap_or_default();
        let (laptop, energy_saver) = parse_windows_power_status(&said);
        let adapter = parse_adapter(&said);
        // Off or out of reach, there is no signal and no name to ask for.
        let details = if adapter.as_ref().is_some_and(|a| !a.connected) {
            None
        } else {
            output("netsh", &["wlan", "show", "interfaces"]).and_then(|t| parse_netsh(&t, ssid))
        };
        let wifi = wifi_of(adapter, details);
        let phone = std::env::var_os("LOCALAPPDATA").map_or(Phone::Unknown, |local| {
            let card = phone_card(Path::new(&local));
            let age = std::fs::metadata(&card)
                .and_then(|m| m.modified())
                .ok()
                .map(|t| SystemTime::now().duration_since(t).unwrap_or_default());
            read_phone(&card, age)
        });
        Reading {
            laptop,
            wifi,
            phone,
            energy_saver,
        }
    }

    fn read_power(&self) -> Reading {
        self.try_read_power().unwrap_or_else(Reading::unknown)
    }

    fn try_read_power(&self) -> Option<Reading> {
        let said = powershell(BATTERY_SCRIPT)?;
        let (laptop, energy_saver) = parse_windows_power_status(&said);
        Some(Reading {
            laptop,
            energy_saver,
            ..Reading::unknown()
        })
    }
}

/// Parses laptop battery status and OS Energy Saver flag from `BATTERY_SCRIPT` output.
#[must_use]
pub fn parse_windows_power_status(text: &str) -> (Option<Power>, bool) {
    for line in text.lines() {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.first().copied() == Some("winrt") && parts.len() >= 4 {
            let energy_saver = parts[3].eq_ignore_ascii_case("on");
            if parts[2].eq_ignore_ascii_case("notpresent") {
                return (None, energy_saver);
            }
            if let Ok(pct) = parts[1].parse::<u32>() {
                let plugged = parts[2].eq_ignore_ascii_case("charging")
                    || parts[2].eq_ignore_ascii_case("idle");
                return (
                    Some(Power {
                        percent: u8::try_from(pct.min(100)).unwrap_or(100),
                        plugged,
                    }),
                    energy_saver,
                );
            }
            return (None, energy_saver);
        }
    }
    (parse_battery(text), false)
}

/// The computer's battery and energy saver as the app's one reader last read them. The Wi-Fi and
/// the phone are left out, and not read for this.
#[must_use]
pub fn latest_power_reading() -> Reading {
    if !readable() {
        return Reading::unknown();
    }
    let s = shared();
    s.asked_ms.store(elapsed_ms(), Ordering::Relaxed);
    s.run();
    s.power
        .lock()
        .map_or_else(|_| Reading::unknown(), |r| r.clone())
}

/// This system's reader.
#[must_use]
pub fn system() -> Arc<dyn DeviceStatus> {
    match System::current() {
        System::Windows => Arc::new(WindowsStatus),
        System::MacOs | System::Other => Arc::new(NoStatus),
    }
}

/// Whether this system has a reader (only Windows, for now).
#[must_use]
pub fn readable() -> bool {
    System::current() == System::Windows
}

/// The battery from `BATTERY_SCRIPT`'s lines: the first battery that gives a percent.
/// `BatteryStatus` 2 and 3 are on the charger (charging, or full), 6 to 9 charging; the rest
/// are on battery.
#[must_use]
pub fn parse_battery(text: &str) -> Option<Power> {
    text.lines().find_map(|line| {
        let mut parts = line.split_whitespace();
        let percent: u32 = parts.next()?.parse().ok()?;
        let status: u32 = parts.next()?.parse().ok()?;
        Some(Power {
            percent: percent.min(100) as u8,
            plugged: matches!(status, 2 | 3 | 6..=9),
        })
    })
}

/// The Wi-Fi from the lines of `ADAPTER_SCRIPT`: connected when any adapter is. `None` when there
/// is no Wi-Fi adapter, or none says.
fn parse_adapter(text: &str) -> Option<Wifi> {
    let mut found: Option<Wifi> = None;
    for line in text.lines() {
        let mut words = line.split_whitespace();
        if words.next() != Some("wifi") {
            continue;
        }
        let connected = match words.next() {
            Some("1") => true,
            Some("2") => false,
            _ => continue,
        };
        // A speed no Wi-Fi has is how Windows says it does not know.
        let mbps = words
            .next()
            .and_then(|w| w.parse::<f64>().ok())
            .map(|bits| bits / 1.0e6)
            .filter(|m| connected && (0.1..=100_000.0).contains(m))
            .map(|m| m as f32);
        if connected || found.is_none() {
            found = Some(Wifi {
                connected,
                signal: None,
                mbps,
                ssid: None,
            });
        }
        if connected {
            break;
        }
    }
    found
}

/// One answer from the two: the adapter knows best whether it is connected, `netsh` adds the
/// signal and the name.
fn wifi_of(adapter: Option<Wifi>, details: Option<Wifi>) -> Option<Wifi> {
    match (adapter, details) {
        (Some(adapter), Some(details)) if adapter.connected == details.connected => Some(Wifi {
            mbps: details.mbps.or(adapter.mbps),
            ..details
        }),
        (Some(adapter), _) => Some(adapter),
        (None, details) => details,
    }
}

/// Whether `text` is written like an interface's GUID, which is the same in every language.
fn is_guid(text: &str) -> bool {
    text.len() == 36
        && text.split('-').map(str::len).eq([8, 4, 4, 4, 12])
        && text.chars().all(|c| c == '-' || c.is_ascii_hexdigit())
}

/// The Wi-Fi from `netsh wlan show interfaces`: connected or not, the signal, the receive rate,
/// and the network's name only when `ssid` is true. `None` when there is no wireless interface
/// (or nothing could be made of it). In a Windows of another language the words differ, but only a
/// connected interface has a signal, and the signal is the one value in percent.
#[must_use]
pub fn parse_netsh(text: &str, ssid: bool) -> Option<Wifi> {
    let field = |name: &str| {
        text.lines().find_map(|line| {
            let (key, value) = line.split_once(':')?;
            key.trim()
                .eq_ignore_ascii_case(name)
                .then(|| value.trim().to_string())
        })
    };
    let values = || {
        text.lines()
            .filter_map(|line| line.split_once(':'))
            .map(|(_, value)| value.trim())
    };
    let signal = values()
        .filter_map(|v| v.strip_suffix('%'))
        .find_map(|v| v.trim().parse::<u32>().ok())
        .map(|v| v.min(100) as u8);
    let connected = match field("State") {
        Some(state) => state.eq_ignore_ascii_case("connected"),
        None if values().any(is_guid) => signal.is_some(),
        None => return None,
    };
    let mbps = field("Receive rate (Mbps)").and_then(|r| r.parse::<f32>().ok());
    let name = if ssid && connected {
        field("SSID").filter(|s| !s.is_empty())
    } else {
        None
    };
    Some(Wifi {
        connected,
        signal: signal.filter(|_| connected),
        mbps: mbps.filter(|_| connected),
        ssid: name,
    })
}

/// The phone's battery from Phone Link's card: the `Battery NN% remaining` it writes, and
/// `, charging` after it while the phone charges. Nothing else in the text is looked at.
#[must_use]
pub fn phone_battery(text: &str) -> Option<Power> {
    const KEY: &str = "Battery ";
    let mut rest = text;
    while let Some(at) = rest.find(KEY) {
        let after = &rest[at + KEY.len()..];
        let digits: String = after
            .chars()
            .take_while(char::is_ascii_digit)
            .take(4)
            .collect();
        let tail = &after[digits.len()..];
        if (1..=3).contains(&digits.len()) {
            if let (Ok(percent), Some(more)) =
                (digits.parse::<u32>(), tail.strip_prefix("% remaining"))
            {
                if percent <= 100 {
                    return Some(Power {
                        percent: percent as u8,
                        plugged: more.starts_with(", charging"),
                    });
                }
            }
        }
        rest = after;
    }
    None
}

/// The app's one reader: the newest reading, and what is asked for.
struct Shared {
    /// The newest whole reading, while something asks for one.
    latest: Mutex<Option<(u64, Reading)>>,
    /// The newest battery and energy saver.
    power: Mutex<Reading>,
    generation: AtomicU64,
    /// When anything was last asked for, and when a whole reading was; 0 for never.
    asked_ms: AtomicU64,
    whole_ms: AtomicU64,
    ssid: AtomicBool,
    running: AtomicBool,
}

/// Milliseconds since lumap first asked, never 0.
fn elapsed_ms() -> u64 {
    static EPOCH: OnceLock<Instant> = OnceLock::new();
    let origin = EPOCH.get_or_init(Instant::now);
    (origin.elapsed().as_millis().min(u128::from(u64::MAX)) as u64).max(1)
}

fn shared() -> &'static Shared {
    static SHARED: OnceLock<Shared> = OnceLock::new();
    SHARED.get_or_init(Shared::new)
}

/// Whether something asked at `asked_ms` still wants an answer at `now_ms`.
fn still_wanted(asked_ms: u64, now_ms: u64) -> bool {
    asked_ms > 0 && u128::from(now_ms.saturating_sub(asked_ms)) <= IDLE.as_millis()
}

impl Shared {
    fn new() -> Self {
        Self {
            latest: Mutex::new(None),
            power: Mutex::new(Reading::unknown()),
            generation: AtomicU64::new(0),
            asked_ms: AtomicU64::new(0),
            whole_ms: AtomicU64::new(0),
            ssid: AtomicBool::new(false),
            running: AtomicBool::new(false),
        }
    }

    /// Whether anything still asks at `now_ms`, and whether for a whole reading.
    fn asked_for(&self, now_ms: u64) -> (bool, bool) {
        let whole = still_wanted(self.whole_ms.load(Ordering::Relaxed), now_ms);
        let any = still_wanted(self.asked_ms.load(Ordering::Relaxed), now_ms);
        (any || whole, whole)
    }

    /// One look at the computer: all of it when somebody shows all of it, else the battery.
    /// Returns whether it was a whole one.
    fn read_once(&self, device: &dyn DeviceStatus, now_ms: u64) -> bool {
        let (_, whole) = self.asked_for(now_ms);
        let reading = if whole {
            // The name is read only while a panel has asked for it since the last read.
            Some(device.read(self.ssid.swap(false, Ordering::Relaxed)))
        } else {
            device.try_read_power()
        };
        if let Some(reading) = reading {
            if let Ok(mut p) = self.power.lock() {
                p.laptop = reading.laptop;
                p.energy_saver = reading.energy_saver;
            }
            if let Ok(mut l) = self.latest.lock() {
                *l = whole.then(|| {
                    let n = self.generation.fetch_add(1, Ordering::AcqRel) + 1;
                    (n, reading)
                });
            }
        } else if let Ok(mut l) = self.latest.lock() {
            *l = None;
        }
        whole
    }

    /// Forgets the last whole reading: by the next time somebody asks it is old.
    fn forget(&self) {
        if let Ok(mut l) = self.latest.lock() {
            *l = None;
        }
    }

    /// Starts the reading thread unless it runs.
    fn run(&'static self) {
        if self.running.swap(true, Ordering::SeqCst) {
            return;
        }
        let device = system();
        let spawned = std::thread::Builder::new()
            .name("lumap-device-status".into())
            .spawn(move || loop {
                let whole = self.read_once(device.as_ref(), elapsed_ms());
                let read_at = Instant::now();
                // A panel that comes while only the battery is read does not wait for its turn.
                while read_at.elapsed() < EVERY && (whole || !self.asked_for(elapsed_ms()).1) {
                    std::thread::sleep(NAP);
                }
                if !self.asked_for(elapsed_ms()).0 {
                    self.forget();
                    self.running.store(false, Ordering::SeqCst);
                    return;
                }
            });
        if spawned.is_err() {
            self.running.store(false, Ordering::SeqCst);
            log::warn!("the device status reader has no thread: the panel shows unknown");
        }
    }
}

/// Where a panel gets its readings.
pub trait Readings: Send {
    /// The newest reading and its number (which counts up with each new one), or `None`
    /// before the first. `ssid`: this panel would show the network's name.
    fn latest(&mut self, ssid: bool) -> Option<(u64, Reading)>;

    /// Like [`Readings::latest`], but returns `None` immediately if the reading generation
    /// still matches `seen`, avoiding mutex locks and clones on unchanged frames.
    fn latest_since(&mut self, ssid: bool, seen: Option<u64>) -> Option<(u64, Reading)> {
        let _ = seen;
        self.latest(ssid)
    }
}

/// The readings of this system, read on the app's one thread.
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemReadings;

impl SystemReadings {
    fn touch(ssid: bool) -> &'static Shared {
        let s = shared();
        if ssid {
            s.ssid.store(true, Ordering::Relaxed);
        }
        s.whole_ms.store(elapsed_ms(), Ordering::Relaxed);
        s.run();
        s
    }
}

impl Readings for SystemReadings {
    fn latest(&mut self, ssid: bool) -> Option<(u64, Reading)> {
        let s = Self::touch(ssid);
        s.latest.lock().ok().and_then(|l| l.clone())
    }

    fn latest_since(&mut self, ssid: bool, seen: Option<u64>) -> Option<(u64, Reading)> {
        let s = Self::touch(ssid);
        let gen = s.generation.load(Ordering::Acquire);
        if gen == 0 || seen == Some(gen) {
            return None;
        }
        s.latest.lock().ok().and_then(|l| l.clone())
    }
}

/// Readings from a [`DeviceStatus`] read on the spot, each call a new one: for tests and
/// previews, where waiting for the thread would only slow things down.
pub struct Direct(pub Arc<dyn DeviceStatus>, u64);

impl Direct {
    /// Reads `device` each time it is asked.
    #[must_use]
    pub fn new(device: Arc<dyn DeviceStatus>) -> Self {
        Self(device, 0)
    }
}

impl Readings for Direct {
    fn latest(&mut self, ssid: bool) -> Option<(u64, Reading)> {
        self.1 += 1;
        Some((self.1, self.0.read(ssid)))
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    const NETSH: &str = "
There is 1 interface on the system:

    Name                   : Wi-Fi
    Description            : Intel(R) Wi-Fi 6E AX211 160MHz
    GUID                   : 0b6c5a51-0000-4000-8000-1234567890ab
    Physical address       : a0:b1:c2:d3:e4:f5
    Interface type         : Primary
    State                  : connected
    SSID                   : Home Net 5G
    AP BSSID               : 11:22:33:44:55:66
    Band                   : 5 GHz
    Channel                : 44
    Network type           : Infrastructure
    Radio type             : 802.11ax
    Authentication         : WPA2-Personal
    Cipher                 : CCMP
    Connection mode        : Auto Connect
    Receive rate (Mbps)    : 1200.9
    Transmit rate (Mbps)   : 960
    Signal                 : 87%
    Profile                : Home Net 5G
    QoS MSCS Configured         : 0
";

    #[test]
    fn netsh_gives_the_signal_and_rate_and_the_name_only_when_asked() {
        let w = parse_netsh(NETSH, false).unwrap();
        assert!(w.connected);
        assert_eq!(w.signal, Some(87));
        assert_eq!(w.mbps, Some(1200.9));
        assert_eq!(w.ssid, None, "the name is the household's own");
        let named = parse_netsh(NETSH, true).unwrap();
        assert_eq!(named.ssid.as_deref(), Some("Home Net 5G"));

        let off = NETSH.replace(": connected", ": disconnected");
        let w = parse_netsh(&off, true).unwrap();
        assert!(!w.connected);
        assert_eq!((w.signal, w.mbps, w.ssid), (None, None, None));
        assert_eq!(
            parse_netsh("There is no wireless interface on the system.", true),
            None
        );
        assert_eq!(parse_netsh("", false), None);
    }

    /// `netsh` as a German Windows prints it (its umlauts broken, as its code page is not UTF-8).
    const NETSH_GERMAN: &str = "
Es ist 1 Schnittstelle auf dem System vorhanden:

    Name                   : WLAN
    Beschreibung           : Intel(R) Wi-Fi 6E AX211 160MHz
    GUID                   : 0b6c5a51-0000-4000-8000-1234567890ab
    Physische Adresse      : a0:b1:c2:d3:e4:f5
    Status                 : Verbunden
    SSID                   : Heimnetz
    BSSID                  : 11:22:33:44:55:66
    Empfangsrate (MBit/s)  : 866.7
    \u{fffd}bertragungsrate (MBit/s) : 866.7
    Signal                 : 64%
    Profil                 : Heimnetz
";
    const NETSH_GERMAN_OFF: &str = "
Es ist 1 Schnittstelle auf dem System vorhanden:

    Name                   : WLAN
    GUID                   : 0b6c5a51-0000-4000-8000-1234567890ab
    Physische Adresse      : a0:b1:c2:d3:e4:f5
    Status                 : Getrennt
    Funkstatus             : Hardware Ein
";

    #[test]
    fn a_windows_in_another_language_says_when_the_wifi_is_lost() {
        let on = parse_netsh(NETSH_GERMAN, true).unwrap();
        assert!(on.connected);
        assert_eq!(on.signal, Some(64));
        assert_eq!(on.ssid.as_deref(), Some("Heimnetz"));
        assert_eq!(parse_netsh(NETSH_GERMAN, false).unwrap().ssid, None);
        assert!(!parse_netsh(NETSH_GERMAN_OFF, true).unwrap().connected);
        assert_eq!(parse_netsh("Kein Funknetz: nein", true), None);
    }

    #[test]
    fn the_adapter_says_it_when_windows_refuses_the_rest() {
        // What `netsh` prints without the location permission says nothing about the Wi-Fi.
        let refused = parse_netsh("Network shell commands need location permission", false);
        assert_eq!(refused, None);
        let said = "winrt 80 Charging Off\r\nwifi 1 866700000\r\n";
        let on = wifi_of(parse_adapter(said), refused.clone()).unwrap();
        assert!(on.connected);
        assert_eq!(on.signal, None, "a signal nobody told is not a weak one");
        assert!(on.mbps.is_some_and(|m| (m - 866.7).abs() < 0.01));
        let off = wifi_of(parse_adapter("wifi 2 9223372036854775807"), refused).unwrap();
        assert_eq!((off.connected, off.mbps), (false, None));
        assert_eq!(
            parse_adapter("winrt 80 Charging Off"),
            None,
            "no Wi-Fi here"
        );
        assert_eq!(parse_adapter("wifi 0 0"), None, "it does not say");
        assert!(parse_adapter("wifi 2 0\nwifi 1 1000000").unwrap().connected);
        // The battery is read out of the same words.
        assert_eq!(parse_windows_power_status(said).0.unwrap().percent, 80);
        assert_eq!(
            parse_windows_power_status("wifi 1 866700000"),
            (None, false)
        );
        // Both speak: the adapter is believed, the rest comes from netsh.
        let both = wifi_of(parse_adapter(said), parse_netsh(NETSH_GERMAN, true)).unwrap();
        assert_eq!((both.signal, both.connected), (Some(64), true));
        let gone = wifi_of(parse_adapter("wifi 2 0"), parse_netsh(NETSH, true)).unwrap();
        assert!(!gone.connected && gone.ssid.is_none());
    }

    /// Counts how often each kind of read was made.
    #[derive(Default)]
    struct Counted {
        whole: AtomicU64,
        power: AtomicU64,
    }

    impl DeviceStatus for Counted {
        fn read(&self, ssid: bool) -> Reading {
            self.whole.fetch_add(1, Ordering::Relaxed);
            Reading {
                wifi: parse_netsh(NETSH, ssid),
                ..self.read_power()
            }
        }
        fn read_power(&self) -> Reading {
            self.power.fetch_add(1, Ordering::Relaxed);
            Reading {
                laptop: parse_battery("55 1"),
                energy_saver: true,
                ..Reading::unknown()
            }
        }
    }

    #[test]
    fn one_reader_reads_the_battery_once_and_forgets_the_wifi_of_an_hour_ago() {
        let s = Shared::new();
        let device = Counted::default();
        // Only the power settings ask: the Wi-Fi is not looked at.
        s.asked_ms.store(1000, Ordering::Relaxed);
        assert!(!s.read_once(&device, 2000));
        assert_eq!(device.whole.load(Ordering::Relaxed), 0);
        assert_eq!(s.power.lock().unwrap().laptop.unwrap().percent, 55);
        assert!(s.power.lock().unwrap().energy_saver);
        assert!(s.latest.lock().unwrap().is_none());
        // A panel asks too: one read serves both.
        s.whole_ms.store(3000, Ordering::Relaxed);
        assert!(s.read_once(&device, 4000));
        assert_eq!(device.power.load(Ordering::Relaxed), 2);
        let (n, r) = s.latest.lock().unwrap().clone().unwrap();
        assert!(r.wifi.unwrap().connected);
        // The panel is gone for an hour: its reading goes with it, and the next has a new number.
        let later = 4000 + 3_600_000;
        s.asked_ms.store(later, Ordering::Relaxed);
        assert!(!s.read_once(&device, later));
        assert!(s.latest.lock().unwrap().is_none());
        s.whole_ms.store(later, Ordering::Relaxed);
        assert!(s.read_once(&device, later));
        assert!(s.latest.lock().unwrap().as_ref().unwrap().0 > n);
        // After a night asleep nothing asks until the next frame does.
        assert_eq!(s.asked_for(later + 8 * 3_600_000), (false, false));
        assert_eq!(Shared::new().asked_for(1), (false, false), "never asked");
    }

    #[test]
    fn the_battery_line_gives_the_charge_and_the_charger() {
        assert_eq!(
            parse_battery("87 2\r\n"),
            Some(Power {
                percent: 87,
                plugged: true
            })
        );
        assert_eq!(
            parse_battery("  41 1\n"),
            Some(Power {
                percent: 41,
                plugged: false
            })
        );
        assert!(parse_battery("100 3").unwrap().plugged);
        assert!(parse_battery("55 7").unwrap().plugged);
        assert_eq!(parse_battery("140 1").unwrap().percent, 100);
        // A desktop has no battery and prints nothing; a second battery is not looked at.
        assert_eq!(parse_battery(""), None);
        assert_eq!(parse_battery(" 2\n"), None);
        assert_eq!(parse_battery("20 1\n90 2").unwrap().percent, 20);
    }

    #[test]
    fn only_the_battery_is_taken_from_the_phone_card() {
        let card = r#"{
  "deviceName": "Sam's Pixel",
  "lastMessage": { "from": "Mum", "text": "Battery 5% remaining is what my phone says" },
  "status": "Connected",
  "subtitle": "Battery 64% remaining, charging",
  "recentPhotos": ["IMG_2041.jpg", "IMG_2042.jpg"],
  "battery": "unused"
}"#;
        // The first well-formed battery line counts: a message quoting one earlier in the card
        // is the risk, so the parse takes the number and the charger and nothing else.
        let p = phone_battery(card).unwrap();
        assert_eq!(p.percent, 5);
        let card = card.replace("Battery 5% remaining is", "it is");
        assert_eq!(
            phone_battery(&card),
            Some(Power {
                percent: 64,
                plugged: true
            })
        );
        assert_eq!(
            phone_battery("\"Battery 9% remaining\""),
            Some(Power {
                percent: 9,
                plugged: false
            })
        );
        assert_eq!(phone_battery("Battery 1000% remaining"), None);
        assert_eq!(phone_battery("Battery 101% remaining"), None);
        assert_eq!(phone_battery("Battery low"), None);
        assert_eq!(phone_battery(""), None);
    }

    #[test]
    fn a_missing_card_is_no_phone_and_an_old_one_is_unknown() {
        let dir = tempfile::tempdir().unwrap();
        let card = phone_card(dir.path());
        assert_eq!(read_phone(&card, None), Phone::NotLinked);
        std::fs::create_dir_all(card.parent().unwrap()).unwrap();
        std::fs::write(&card, "{\"subtitle\": \"Battery 33% remaining\"}").unwrap();
        let fresh = Some(Duration::from_mins(1));
        assert_eq!(
            read_phone(&card, fresh),
            Phone::Battery(Power {
                percent: 33,
                plugged: false
            })
        );
        assert_eq!(read_phone(&card, Some(PHONE_STALE * 2)), Phone::Unknown);
        std::fs::write(&card, "{\"subtitle\": \"Disconnected\"}").unwrap();
        assert_eq!(read_phone(&card, fresh), Phone::Unknown);
    }

    #[test]
    fn only_windows_reads_device_status_and_elsewhere_it_is_unknown() {
        assert_eq!(readable(), cfg!(target_os = "windows"));
        assert_eq!(NoStatus.read(true), Reading::unknown());
        let fake = Arc::new(FakeStatus::new(Reading {
            laptop: Some(Power {
                percent: 50,
                plugged: false,
            }),
            wifi: parse_netsh(NETSH, true),
            phone: Phone::NotLinked,
            energy_saver: false,
        }));
        let mut direct = Direct::new(fake.clone());
        let (n, r) = direct.latest(false).unwrap();
        assert_eq!(
            r.wifi.unwrap().ssid,
            None,
            "the fake keeps the name back too"
        );
        let (m, _) = direct.latest(true).unwrap();
        assert!(m > n);
        fake.set(Reading::unknown());
        assert_eq!(direct.latest(true).unwrap().1, Reading::unknown());

        assert_eq!(
            parse_windows_power_status("winrt 22 Discharging On"),
            (
                Some(Power {
                    percent: 22,
                    plugged: false
                }),
                true
            )
        );
        assert_eq!(
            parse_windows_power_status("winrt 100 NotPresent Off"),
            (None, false)
        );
    }
}
