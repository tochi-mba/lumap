//! How busy this computer is, for the System HUD wall widget: processor, memory, graphics and
//! disk load and, where the system says, how warm it runs.
//!
//! Every system tells it differently, so this is the one place that knows how. On Windows a
//! hidden PowerShell child asks WMI's performance classes every two seconds (their names are
//! the same in every language, unlike the performance counters) and prints one line, the
//! warmest ACPI thermal zone included (a class any user may read, unlike
//! `MSAcpi_ThermalZoneTemperature`); on macOS lumap runs `top`, `vm_stat`, `sysctl`, `iostat`
//! and `ioreg` and reads what they print (no temperature: macOS gives one only to an
//! administrator); on Linux lumap reads `/proc` and `/sys` itself; elsewhere there is nothing
//! and the HUD says so.
//! Reading happens on one shared thread that stops when no widget has asked for a while; a
//! widget only ever takes the latest reading and never waits. [`FakeTelemetry`] serves tests.
//! Nothing read here leaves the machine.

use super::awake::System;
use super::feed::{self, Heard, Line, Reader};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

/// How often a reading is taken.
pub const EVERY: Duration = Duration::from_secs(2);
/// The reader stops once no widget has asked for this long.
const IDLE: Duration = Duration::from_secs(20);
/// The script prints a line every few seconds: silent for this long, it hangs.
const SILENCE: Duration = Duration::from_mins(1);
/// The longest line of it that is read.
const MOST_LINE: usize = 4096;

/// One look at the machine. Loads are percentages `0..=100`; `None` where the system did not
/// say.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Reading {
    /// Processor load.
    pub cpu: Option<f32>,
    /// Physical memory in use.
    pub memory: Option<f32>,
    /// Graphics (3D engine) load.
    pub gpu: Option<f32>,
    /// Disk busy time.
    pub disk: Option<f32>,
    /// The warmest temperature sensor, in degrees Celsius.
    pub thermal_c: Option<f32>,
}

impl Reading {
    /// True when the system said nothing at all.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// Where a widget gets its readings: the latest one, numbered, when it is newer than the last
/// it took.
pub trait TelemetryFeed: Send {
    /// The latest `(generation, reading)` when there is one it has not handed out yet.
    fn latest(&mut self) -> Option<(u64, Reading)>;
}

/// Readings set by a test, handed out once each time one is set.
#[derive(Debug, Default, Clone)]
pub struct FakeTelemetry(Arc<Mutex<(u64, Reading)>>, u64);

impl FakeTelemetry {
    /// A feed that starts with `reading`.
    #[must_use]
    pub fn new(reading: Reading) -> Self {
        Self(Arc::new(Mutex::new((1, reading))), 0)
    }

    /// Hands out `reading` next (clones of this feed share it).
    pub fn set(&self, reading: Reading) {
        let mut g = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        g.0 += 1;
        g.1 = reading;
    }
}

impl TelemetryFeed for FakeTelemetry {
    fn latest(&mut self) -> Option<(u64, Reading)> {
        let g = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        (g.0 != self.1).then(|| {
            self.1 = g.0;
            *g
        })
    }
}

/// The value in `0..=100` of a number the system printed; `None` for a negative (unknown).
fn percent(token: &str) -> Option<f32> {
    let v: f32 = token.trim().parse().ok()?;
    (v.is_finite() && v >= 0.0).then(|| v.min(100.0))
}

/// A thermal zone's temperature in kelvin (as WMI gives it) in degrees Celsius; `None` for
/// what cannot be a room computer's temperature (WMI's `-1` for unknown included).
#[must_use]
pub fn kelvin_celsius(token: &str) -> Option<f32> {
    let k: f64 = token.trim().parse().ok()?;
    let c = k - 273.15;
    (k > 0.0 && (-40.0..=150.0).contains(&c)).then_some(c as f32)
}

/// Reads a line of the Windows script: `lumap-telemetry <cpu> <memory> <disk> <gpu> <kelvin>`,
/// `-1` for what WMI did not say (an older line without the temperature reads too).
#[must_use]
pub fn parse_windows_line(line: &str) -> Option<Reading> {
    let mut parts = line.split_whitespace();
    if parts.next()? != "lumap-telemetry" {
        return None;
    }
    let values: Vec<&str> = parts.collect();
    if values.len() < 4 {
        return None;
    }
    Some(Reading {
        cpu: percent(values[0]),
        memory: percent(values[1]),
        disk: percent(values[2]),
        gpu: percent(values[3]),
        thermal_c: values.get(4).and_then(|v| kelvin_celsius(v)),
    })
}

/// The script the Windows reader runs: one line every [`EVERY`] until it is ended.
fn windows_script() -> String {
    let every = EVERY.as_secs().max(1);
    let lumap = std::process::id();
    format!(
        "$ErrorActionPreference = 'SilentlyContinue';\
         function N($v) {{ if ($null -eq $v) {{ -1 }} else {{ [int][math]::Round([double]$v) }} }};\
         while (Get-Process -Id {lumap} -ErrorAction SilentlyContinue) {{\
           $c = (Get-CimInstance Win32_PerfFormattedData_PerfOS_Processor -Filter 'Name=''_Total''').PercentProcessorTime;\
           $o = Get-CimInstance Win32_OperatingSystem;\
           $m = $null; if ($o.TotalVisibleMemorySize) {{ $m = 100 - 100 * $o.FreePhysicalMemory / $o.TotalVisibleMemorySize }};\
           $d = (Get-CimInstance Win32_PerfFormattedData_PerfDisk_PhysicalDisk -Filter 'Name=''_Total''').PercentDiskTime;\
           $e = @(Get-CimInstance Win32_PerfFormattedData_GPUPerformanceCounters_GPUEngine | Where-Object {{ $_.Name -like '*engtype_3D' }});\
           $g = $null; if ($e.Count -gt 0) {{ $g = ($e | Measure-Object -Property UtilizationPercentage -Sum).Sum }};\
           $z = @(Get-CimInstance Win32_PerfFormattedData_Counters_ThermalZoneInformation);\
           $t = $null; if ($z.Count -gt 0) {{ $t = ($z | Measure-Object -Property Temperature -Maximum).Maximum }};\
           [Console]::Out.WriteLine('lumap-telemetry ' + (N $c) + ' ' + (N $m) + ' ' + (N $d) + ' ' + (N $g) + ' ' + (N $t));\
           [Console]::Out.Flush();\
           Start-Sleep -Seconds {every}\
         }}"
    )
}

/// Processor time from `/proc/stat`: `(idle, total)` jiffies of the `cpu` line.
#[must_use]
pub fn proc_stat_times(text: &str) -> Option<(u64, u64)> {
    let line = text.lines().find(|l| l.starts_with("cpu "))?;
    let v: Vec<u64> = line
        .split_whitespace()
        .skip(1)
        .filter_map(|t| t.parse().ok())
        .collect();
    if v.len() < 4 {
        return None;
    }
    // idle + iowait count as idle.
    let idle = v[3] + v.get(4).copied().unwrap_or(0);
    Some((idle, v.iter().sum()))
}

/// The share of time busy between two `(idle, total)` samples, in percent.
#[must_use]
pub fn busy_between(before: (u64, u64), after: (u64, u64)) -> Option<f32> {
    let total = after.1.checked_sub(before.1)?;
    let idle = after.0.checked_sub(before.0)?;
    (total > 0).then(|| (100.0 * (1.0 - idle as f64 / total as f64)).clamp(0.0, 100.0) as f32)
}

/// Memory in use from `/proc/meminfo`, in percent (`MemAvailable` counts as free).
#[must_use]
pub fn meminfo_used(text: &str) -> Option<f32> {
    let field = |name: &str| {
        text.lines()
            .find(|l| l.starts_with(name))
            .and_then(|l| l.split_whitespace().nth(1))
            .and_then(|v| v.parse::<f64>().ok())
    };
    let total = field("MemTotal:")?;
    let free = field("MemAvailable:").or_else(|| field("MemFree:"))?;
    (total > 0.0).then(|| (100.0 * (1.0 - free / total)).clamp(0.0, 100.0) as f32)
}

/// The milliseconds every disk in `/proc/diskstats` has spent busy, by name (loop and RAM
/// disks left out).
#[must_use]
pub fn diskstats_busy(text: &str) -> Vec<(String, u64)> {
    text.lines()
        .filter_map(|l| {
            let f: Vec<&str> = l.split_whitespace().collect();
            let name = *f.get(2)?;
            if name.starts_with("loop") || name.starts_with("ram") {
                return None;
            }
            Some((name.to_string(), f.get(12)?.parse().ok()?))
        })
        .collect()
}

/// The busiest disk's share of `ms` milliseconds between two [`diskstats_busy`] samples.
#[must_use]
pub fn disk_busy_between(
    before: &[(String, u64)],
    after: &[(String, u64)],
    ms: f64,
) -> Option<f32> {
    if ms <= 0.0 {
        return None;
    }
    after
        .iter()
        .filter_map(|(name, t)| {
            let (_, b) = before.iter().find(|(n, _)| n == name)?;
            Some(t.saturating_sub(*b) as f64)
        })
        .fold(None, |m: Option<f64>, v| Some(m.map_or(v, |m| m.max(v))))
        .map(|busy| (100.0 * busy / ms).clamp(0.0, 100.0) as f32)
}

/// A temperature file under `/sys/class/thermal` (millidegrees) in degrees Celsius.
#[must_use]
pub fn thermal_celsius(text: &str) -> Option<f32> {
    let milli: f64 = text.trim().parse().ok()?;
    let c = milli / 1000.0;
    (-40.0..=150.0).contains(&c).then_some(c as f32)
}

/// Processor load from `top -l 2 -n 0 -s 1` on macOS: 100 less the idle share of the last
/// `CPU usage:` line (the first sample counts from boot).
#[must_use]
pub fn mac_top_busy(text: &str) -> Option<f32> {
    let line = text
        .lines()
        .rev()
        .find(|l| l.trim_start().starts_with("CPU usage:"))?;
    let idle = line.split(',').find(|part| part.contains("idle"))?;
    let number = idle.trim().split('%').next()?.trim();
    let idle: f32 = number.parse().ok()?;
    (0.0..=100.0)
        .contains(&idle)
        .then(|| (100.0 - idle).clamp(0.0, 100.0))
}

/// Memory in use from macOS `vm_stat`, in percent: active, wired and compressed pages of
/// `total_bytes` (`sysctl -n hw.memsize`), or of every page `vm_stat` names when that is not
/// known.
#[must_use]
pub fn mac_vm_used(text: &str, total_bytes: Option<u64>) -> Option<f32> {
    let page: f64 = text
        .lines()
        .next()?
        .split("page size of")
        .nth(1)?
        .split_whitespace()
        .next()?
        .parse()
        .ok()?;
    let pages = |name: &str| {
        text.lines()
            .find(|l| l.starts_with(name))
            .and_then(|l| l.rsplit(':').next())
            .and_then(|v| v.trim().trim_end_matches('.').parse::<f64>().ok())
            .unwrap_or(0.0)
    };
    let used = pages("Pages active:")
        + pages("Pages wired down:")
        + pages("Pages occupied by compressor:");
    let total = match total_bytes {
        Some(bytes) if bytes > 0 => bytes as f64,
        _ => {
            page * (used
                + pages("Pages free:")
                + pages("Pages inactive:")
                + pages("Pages speculative:"))
        }
    };
    (total > 0.0 && page > 0.0).then(|| (100.0 * used * page / total).clamp(0.0, 100.0) as f32)
}

/// What a Mac disk moves at full speed, in megabytes a second: macOS does not say how busy a
/// disk is, so the HUD shows its throughput as a share of this.
pub const MAC_DISK_FULL_MBPS: f64 = 500.0;

/// Disk load from macOS `iostat -d -c 2 -w 1`, in percent: the megabytes a second of every
/// disk in the last sample, as a share of [`MAC_DISK_FULL_MBPS`].
#[must_use]
pub fn mac_iostat_load(text: &str) -> Option<f32> {
    let header = text.lines().position(|l| l.contains("MB/s"))?;
    let cols: Vec<&str> = text.lines().nth(header)?.split_whitespace().collect();
    let row: Vec<f64> = text
        .lines()
        .skip(header + 1)
        .filter(|l| !l.trim().is_empty())
        .last()?
        .split_whitespace()
        .map(str::parse)
        .collect::<Result<_, _>>()
        .ok()?;
    if row.len() != cols.len() {
        return None;
    }
    let mbps: f64 = cols
        .iter()
        .zip(&row)
        .filter(|(c, _)| **c == "MB/s")
        .map(|(_, v)| *v)
        .sum();
    Some((100.0 * mbps / MAC_DISK_FULL_MBPS).clamp(0.0, 100.0) as f32)
}

/// Graphics load from macOS `ioreg -r -d 1 -w 0 -c IOAccelerator`: the busiest graphics
/// processor's `"Device Utilization %"`.
#[must_use]
pub fn mac_ioreg_gpu(text: &str) -> Option<f32> {
    text.split("\"Device Utilization %\"=")
        .skip(1)
        .filter_map(|rest| {
            let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
            digits.parse::<f32>().ok()
        })
        .fold(None, |m: Option<f32>, v| Some(m.map_or(v, |m| m.max(v))))
        .map(|v| v.min(100.0))
}

#[derive(Default)]
struct Shared {
    reading: Reading,
    generation: u64,
    last_asked: Option<Instant>,
    running: bool,
}

fn shared() -> &'static Mutex<Shared> {
    static STATE: OnceLock<Mutex<Shared>> = OnceLock::new();
    STATE.get_or_init(Mutex::default)
}

fn lock() -> std::sync::MutexGuard<'static, Shared> {
    shared().lock().unwrap_or_else(PoisonError::into_inner)
}

fn publish(reading: Reading) {
    let mut g = lock();
    g.reading = reading;
    g.generation += 1;
}

/// Ends the reader when no widget has asked for [`IDLE`]; true when it should stop.
fn stop_if_idle() -> bool {
    let mut g = lock();
    if g.last_asked.is_none_or(|t| t.elapsed() > IDLE) {
        g.running = false;
        true
    } else {
        false
    }
}

/// Reads the script's lines for as long as a widget asks. A reader that stopped is started again
/// ([`feed::watch`]); when it is not back at once the gauges go empty rather than stand still.
fn run_windows() {
    let mut helper = feed::Program {
        thread: "lumap-telemetry-lines",
        most: MOST_LINE,
        make: || {
            let mut command = super::background("powershell");
            command.args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                &windows_script(),
            ]);
            command
        },
    };
    feed::watch(
        &feed::Watched {
            reader: Reader::Load,
            silence: SILENCE,
            board: &feed::BOARD,
        },
        &mut helper,
        &feed::RealPace,
        &mut || !stop_if_idle(),
        &mut |heard| match heard {
            Heard::Line(Line::Text(line)) => {
                if let Some(reading) = parse_windows_line(&line) {
                    publish(reading);
                }
            }
            Heard::Line(Line::TooLong) => {}
            Heard::Lost => publish(Reading::default()),
        },
    );
}

/// What a child prints, or `None` when it could not run.
fn printed(child: std::io::Result<std::process::Child>) -> Option<String> {
    let out = child.ok()?.wait_with_output().ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Starts `program` with `args`, its output kept, nothing on screen.
fn start(program: &str, args: &[&str]) -> std::io::Result<std::process::Child> {
    super::background(program)
        .args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
}

fn run_mac() {
    let total =
        printed(start("sysctl", &["-n", "hw.memsize"])).and_then(|t| t.trim().parse::<u64>().ok());
    loop {
        // The two that sample for a second run side by side.
        let top = start("top", &["-l", "2", "-n", "0", "-s", "1"]);
        let io = start("iostat", &["-d", "-c", "2", "-w", "1"]);
        let vm = printed(start("vm_stat", &[]));
        let gpu = printed(start(
            "ioreg",
            &["-r", "-d", "1", "-w", "0", "-c", "IOAccelerator"],
        ));
        publish(Reading {
            cpu: printed(top).and_then(|t| mac_top_busy(&t)),
            memory: vm.and_then(|t| mac_vm_used(&t, total)),
            gpu: gpu.and_then(|t| mac_ioreg_gpu(&t)),
            disk: printed(io).and_then(|t| mac_iostat_load(&t)),
            thermal_c: None,
        });
        if stop_if_idle() {
            return;
        }
        std::thread::sleep(EVERY);
    }
}

fn read(path: &str) -> Option<String> {
    std::fs::read_to_string(path).ok()
}

/// The warmest of the first sixteen thermal zones.
fn warmest() -> Option<f32> {
    (0..16)
        .filter_map(|i| read(&format!("/sys/class/thermal/thermal_zone{i}/temp")))
        .filter_map(|t| thermal_celsius(&t))
        .fold(None, |m: Option<f32>, c| Some(m.map_or(c, |m| m.max(c))))
}

fn run_proc() {
    let mut cpu = read("/proc/stat").and_then(|t| proc_stat_times(&t));
    let mut disks = read("/proc/diskstats").map(|t| diskstats_busy(&t));
    let mut at = Instant::now();
    loop {
        std::thread::sleep(EVERY);
        let now_cpu = read("/proc/stat").and_then(|t| proc_stat_times(&t));
        let now_disks = read("/proc/diskstats").map(|t| diskstats_busy(&t));
        let ms = at.elapsed().as_secs_f64() * 1000.0;
        at = Instant::now();
        let disk = match (&disks, &now_disks) {
            (Some(b), Some(a)) => disk_busy_between(b, a, ms),
            _ => None,
        };
        publish(Reading {
            cpu: cpu.zip(now_cpu).and_then(|(b, a)| busy_between(b, a)),
            memory: read("/proc/meminfo").and_then(|t| meminfo_used(&t)),
            gpu: None,
            disk,
            thermal_c: warmest(),
        });
        cpu = now_cpu;
        disks = now_disks;
        if stop_if_idle() {
            return;
        }
    }
}

/// This computer's readings, from the one shared reader thread (started when first asked).
#[derive(Debug, Default)]
pub struct SystemTelemetry(u64);

impl SystemTelemetry {
    /// Whether this system has a reader at all.
    #[must_use]
    pub fn supported() -> bool {
        match System::current() {
            System::Windows | System::MacOs => true,
            System::Other => std::path::Path::new("/proc/stat").exists(),
        }
    }
}

impl TelemetryFeed for SystemTelemetry {
    fn latest(&mut self) -> Option<(u64, Reading)> {
        let start = {
            let mut g = lock();
            g.last_asked = Some(Instant::now());
            let start = !g.running && Self::supported();
            g.running |= start;
            start
        };
        if start {
            let spawned = std::thread::Builder::new()
                .name("lumap-telemetry".into())
                .spawn(|| match System::current() {
                    System::Windows => run_windows(),
                    System::MacOs => run_mac(),
                    System::Other => run_proc(),
                });
            if spawned.is_err() {
                lock().running = false;
            }
        }
        let g = lock();
        (g.generation != self.0 && g.generation > 0).then(|| {
            self.0 = g.generation;
            (g.generation, g.reading)
        })
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn the_windows_line_reads_into_percentages_and_unknowns() {
        let r = parse_windows_line("lumap-telemetry 23 61 140 -1\r\n").unwrap();
        assert_eq!(r.cpu, Some(23.0));
        assert_eq!(r.memory, Some(61.0));
        assert_eq!(r.disk, Some(100.0), "disk time over 100 is capped");
        assert_eq!(r.gpu, None, "-1 is unknown");
        assert_eq!(r.thermal_c, None, "an older line has no temperature");
        let warm = parse_windows_line("lumap-telemetry 5 6 7 8 318\r\n").unwrap();
        assert!((warm.thermal_c.unwrap() - 44.85).abs() < 1e-3, "{warm:?}");
        let unknown = parse_windows_line("lumap-telemetry 5 6 7 8 -1").unwrap();
        assert_eq!(unknown.thermal_c, None, "no thermal zone class");
        assert!(kelvin_celsius("3000").is_none() && kelvin_celsius("0").is_none());
        assert!(windows_script().contains("ThermalZoneInformation"));
        assert!(parse_windows_line("lumap-telemetry 1 2").is_none());
        assert!(parse_windows_line("WARNING: something").is_none());
        assert!(parse_windows_line("").is_none());
        assert!(windows_script().contains("lumap-telemetry"));
        // Ends by itself when lumap is ended from outside.
        let alive = format!("while (Get-Process -Id {} ", std::process::id());
        assert!(windows_script().contains(&alive));
    }

    #[test]
    fn proc_files_read_into_loads() {
        let before = proc_stat_times("cpu  100 0 100 700 100 0 0 0\ncpu0 1 2 3 4\n").unwrap();
        assert_eq!(before, (800, 1000));
        let after = proc_stat_times("cpu  200 0 200 1300 100 0 0 0\n").unwrap();
        // 200 more busy of 800 more in all: a quarter.
        let busy = busy_between(before, after).unwrap();
        assert!((busy - 25.0).abs() < 1e-3, "{busy}");
        assert!(
            busy_between(after, before).is_none(),
            "a counter going back is no reading"
        );
        assert!(proc_stat_times("intr 1 2 3").is_none());
        let mem = meminfo_used("MemTotal: 8000 kB\nMemFree: 1000 kB\nMemAvailable: 2000 kB\n");
        assert!((mem.unwrap() - 75.0).abs() < 1e-3);
        assert!(meminfo_used("MemFree: 1 kB").is_none());
        let line = |name: &str, busy: u64| {
            format!("   8       0 {name} 1 2 3 4 5 6 7 8 9 {busy} 11 12 13 14 15 16 17\n")
        };
        let b = diskstats_busy(&(line("sda", 1000) + &line("loop0", 0) + &line("nvme0n1", 50)));
        assert_eq!(b.len(), 2, "loop disks are left out: {b:?}");
        let a = diskstats_busy(&(line("sda", 1500) + &line("nvme0n1", 1850)));
        // The busiest disk was busy 1800 ms of 2000.
        let disk = disk_busy_between(&b, &a, 2000.0).unwrap();
        assert!((disk - 90.0).abs() < 1e-3, "{disk}");
        assert!(disk_busy_between(&b, &a, 0.0).is_none());
        assert!(disk_busy_between(&[], &a, 10.0).is_none());
        assert!((thermal_celsius("48500\n").unwrap() - 48.5).abs() < 1e-4);
        assert!(thermal_celsius("999999").is_none() && thermal_celsius("hot").is_none());
    }

    const TOP: &str = "Processes: 512 total, 3 running, 509 sleeping, 2201 threads\n\
        2026/12/14 10:00:00\n\
        CPU usage: 9.52% user, 14.28% sys, 76.19% idle \n\
        SharedLibs: 512M resident, 90M data, 40M linkedit.\n\
        Processes: 512 total, 2 running, 510 sleeping, 2199 threads\n\
        2026/12/14 10:00:01\n\
        CPU usage: 3.10% user, 4.40% sys, 92.50% idle \n";

    const VM_STAT: &str = "Mach Virtual Memory Statistics: (page size of 16384 bytes)\n\
        Pages free:                               10000.\n\
        Pages active:                            200000.\n\
        Pages inactive:                          150000.\n\
        Pages speculative:                         5000.\n\
        Pages throttled:                              0.\n\
        Pages wired down:                         80000.\n\
        Pages purgeable:                           3000.\n\
        Pages occupied by compressor:             55000.\n";

    const IOSTAT: &str = "              disk0               disk4 \n\
        \x20   KB/t  tps  MB/s     KB/t  tps  MB/s \n\
        \x20  20.47   31  0.62     0.00    0  0.00 \n\
        \x20 256.00  400 100.00    64.00   80 25.00 \n";

    #[test]
    fn mac_children_read_into_loads() {
        // The last sample counts: 92.5 % idle is 7.5 % busy.
        let cpu = mac_top_busy(TOP).unwrap();
        assert!((cpu - 7.5).abs() < 1e-3, "{cpu}");
        assert!(mac_top_busy("Processes: 1 total\n").is_none());
        // Active, wired and compressed: 335000 pages of 16 KiB of 8 GiB.
        let mem = mac_vm_used(VM_STAT, Some(8 * 1024 * 1024 * 1024)).unwrap();
        let want = 100.0 * 335_000.0 * 16_384.0 / (8.0 * 1024.0 * 1024.0 * 1024.0);
        assert!((f64::from(mem) - want).abs() < 1e-3, "{mem} {want}");
        // Without hw.memsize, of every page vm_stat names: 335000 of 500000.
        let guess = mac_vm_used(VM_STAT, None).unwrap();
        assert!((guess - 67.0).abs() < 1e-3, "{guess}");
        assert!(mac_vm_used("Pages free: 1.\n", None).is_none());
        // 125 MB/s across both disks of a 500 MB/s disk: a quarter.
        let disk = mac_iostat_load(IOSTAT).unwrap();
        assert!((disk - 25.0).abs() < 1e-3, "{disk}");
        assert!(mac_iostat_load("disk0\n").is_none());
        let ioreg = "+-o AGXAcceleratorG13X  <class AGXAcceleratorG13X>\n\
            \x20   \"PerformanceStatistics\" = {\"Renderer Utilization %\"=9,\
            \"Device Utilization %\"=12,\"Tiler Utilization %\"=4}\n\
            +-o Other\n    \"PerformanceStatistics\" = {\"Device Utilization %\"=31}\n";
        assert_eq!(mac_ioreg_gpu(ioreg), Some(31.0));
        assert_eq!(mac_ioreg_gpu("nothing"), None);
    }

    #[test]
    fn a_fake_feed_hands_each_reading_out_once() {
        let r = Reading {
            cpu: Some(40.0),
            ..Reading::default()
        };
        let mut feed = FakeTelemetry::new(r);
        assert_eq!(feed.latest(), Some((1, r)));
        assert_eq!(feed.latest(), None);
        let other = feed.clone();
        other.set(Reading::default());
        let (generation, got) = feed.latest().unwrap();
        assert_eq!(generation, 2);
        assert!(got.is_empty() && !r.is_empty());
    }
}
