//! The computer's own device status, for a panel on the wall: its battery, its Wi-Fi, and the
//! battery of the phone linked to it.
//!
//! On Windows the battery comes from WMI (`Win32_Battery`, through PowerShell), the Wi-Fi from
//! `netsh wlan show interfaces`, and the phone's battery from the card Phone Link writes for the
//! Start menu (`StartMenuCompanion.json`). That card holds more than the battery (the phone's
//! name, recent messages), so only the battery line is ever taken from it: the rest is never
//! kept, logged or passed on. The Wi-Fi network's name is read only while a panel asks for it.
//! Other systems have no reader yet and say every item is unknown.
//!
//! Reading takes a second or more (PowerShell starts slowly), so it is never done on a frame:
//! one thread for the whole app reads every [`EVERY`] while some panel is shown, and stops a
//! minute after the last one stops asking.

use super::awake::System;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime};

/// How often the system is read while a panel is shown.
pub const EVERY: Duration = Duration::from_secs(20);
/// The reader stops once no panel has asked for this long.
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
    /// Signal strength, 0 to 100.
    pub signal: u8,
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
    let mut text = String::new();
    std::io::Read::read_to_string(&mut child.stdout.take()?, &mut text).ok()?;
    Some(text)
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
        let (laptop, energy_saver) = output(
            "powershell",
            &["-NoProfile", "-NonInteractive", "-Command", BATTERY_SCRIPT],
        )
        .map_or((None, false), |t| parse_windows_power_status(&t));
        let wifi =
            output("netsh", &["wlan", "show", "interfaces"]).and_then(|t| parse_netsh(&t, ssid));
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

/// Lightweight OS power status snapshot (`laptop` charge + `energy_saver`) without `netsh` or
/// Phone Link work, refreshed at most once every 20 s on a single background worker thread.
#[must_use]
pub fn latest_power_reading() -> Reading {
    struct PowerCache {
        reading: Mutex<Reading>,
        asked: Mutex<Instant>,
        running: AtomicBool,
    }
    static CACHE: OnceLock<PowerCache> = OnceLock::new();
    if !readable() {
        return Reading::unknown();
    }
    let c = CACHE.get_or_init(|| PowerCache {
        reading: Mutex::new(Reading::unknown()),
        asked: Mutex::new(Instant::now()),
        running: AtomicBool::new(false),
    });
    if let Ok(mut a) = c.asked.lock() {
        *a = Instant::now();
    }
    if !c.running.swap(true, Ordering::SeqCst) {
        let spawned = std::thread::Builder::new()
            .name("lumap-power-status".into())
            .spawn(move || loop {
                let (laptop, energy_saver) = output(
                    "powershell",
                    &["-NoProfile", "-NonInteractive", "-Command", BATTERY_SCRIPT],
                )
                .map_or((None, false), |t| parse_windows_power_status(&t));
                if let Ok(mut r) = c.reading.lock() {
                    r.laptop = laptop;
                    r.energy_saver = energy_saver;
                }
                std::thread::sleep(EVERY);
                let idle = c.asked.lock().ok().is_none_or(|a| a.elapsed() > IDLE);
                if idle {
                    c.running.store(false, Ordering::SeqCst);
                    return;
                }
            });
        if spawned.is_err() {
            c.running.store(false, Ordering::SeqCst);
        }
    }
    c.reading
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

/// The Wi-Fi from `netsh wlan show interfaces`: connected or not, the signal, the receive rate,
/// and the network's name only when `ssid` is true. `None` when there is no wireless interface
/// (or nothing could be made of it).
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
    let state = field("State")?;
    let connected = state.eq_ignore_ascii_case("connected");
    let digits = |s: String| s.chars().filter(char::is_ascii_digit).collect::<String>();
    let signal = field("Signal")
        .map(digits)
        .and_then(|d| d.parse::<u32>().ok())
        .unwrap_or(0)
        .min(100) as u8;
    let mbps = field("Receive rate (Mbps)").and_then(|r| r.parse::<f32>().ok());
    let name = if ssid && connected {
        field("SSID").filter(|s| !s.is_empty())
    } else {
        None
    };
    Some(Wifi {
        connected,
        signal: if connected { signal } else { 0 },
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

/// The app's one reader: the newest reading, and whether a panel wants the network's name.
struct Shared {
    latest: Mutex<Option<(u64, Reading)>>,
    generation: AtomicU64,
    asked_ms: AtomicU64,
    ssid: AtomicBool,
    running: AtomicBool,
}

fn elapsed_ms() -> u64 {
    static EPOCH: OnceLock<Instant> = OnceLock::new();
    let origin = EPOCH.get_or_init(Instant::now);
    origin.elapsed().as_millis().min(u128::from(u64::MAX)) as u64
}

fn shared() -> &'static Shared {
    static SHARED: OnceLock<Shared> = OnceLock::new();
    SHARED.get_or_init(|| Shared {
        latest: Mutex::new(None),
        generation: AtomicU64::new(0),
        asked_ms: AtomicU64::new(0),
        ssid: AtomicBool::new(false),
        running: AtomicBool::new(false),
    })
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
        s.asked_ms.store(elapsed_ms(), Ordering::Relaxed);
        if !s.running.swap(true, Ordering::SeqCst) {
            start(system());
        }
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

/// Starts the reading thread; it ends a minute after the last panel asked.
fn start(device: Arc<dyn DeviceStatus>) {
    let spawned = std::thread::Builder::new()
        .name("lumap-device-status".into())
        .spawn(move || {
            let s = shared();
            loop {
                // The name is read only while a panel has asked for it since the last read.
                let ssid = s.ssid.swap(false, Ordering::Relaxed);
                let reading = device.read(ssid);
                if let Ok(mut l) = s.latest.lock() {
                    let n = s.generation.fetch_add(1, Ordering::AcqRel) + 1;
                    *l = Some((n, reading));
                }
                std::thread::sleep(EVERY);
                let last_ms = s.asked_ms.load(Ordering::Relaxed);
                let idle = last_ms == 0
                    || u128::from(elapsed_ms().saturating_sub(last_ms)) > IDLE.as_millis();
                if idle {
                    s.running.store(false, Ordering::SeqCst);
                    return;
                }
            }
        });
    if spawned.is_err() {
        shared().running.store(false, Ordering::SeqCst);
        log::warn!("the device status reader has no thread: the panel shows unknown");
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
        assert_eq!(w.signal, 87);
        assert_eq!(w.mbps, Some(1200.9));
        assert_eq!(w.ssid, None, "the name is the household's own");
        let named = parse_netsh(NETSH, true).unwrap();
        assert_eq!(named.ssid.as_deref(), Some("Home Net 5G"));

        let off = NETSH.replace(": connected", ": disconnected");
        let w = parse_netsh(&off, true).unwrap();
        assert!(!w.connected);
        assert_eq!((w.signal, w.mbps, w.ssid), (0, None, None));
        assert_eq!(
            parse_netsh("There is no wireless interface on the system.", true),
            None
        );
        assert_eq!(parse_netsh("", false), None);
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
