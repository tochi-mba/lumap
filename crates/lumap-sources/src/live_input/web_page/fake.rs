//! Stand-ins for the desktop, the browser and the network, for tests on any system: no
//! window, no mouse and no page is ever real.

use super::opener::ERR_NOT_CHECKED;
use super::{Browser, Net};
use crate::live_input::input_inject::{Ender, HelperStarter, LineHelper};
use lumap_core::web_page::PageAddress;
use std::collections::HashMap;
use std::ffi::OsString;
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A window of the [`FakeDesktop`].
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools)]
pub struct FakeWindow {
    /// The window.
    pub hwnd: u64,
    /// Its program.
    pub pid: u32,
    /// The size of its inside.
    pub size: (u32, u32),
    /// It is a window of lumap's own browser.
    pub ours: bool,
    /// Its program runs as administrator.
    pub admin: bool,
    /// Something lies over it.
    pub covered: bool,
    /// Windows will not bring it forward.
    pub stuck_behind: bool,
    /// How many times it is asked to close and stays.
    pub stays_for: u32,
}

impl FakeWindow {
    /// An ordinary window.
    #[must_use]
    pub const fn new(hwnd: u64, pid: u32) -> Self {
        Self {
            hwnd,
            pid,
            size: (1280, 720),
            ours: false,
            admin: false,
            covered: false,
            stuck_behind: false,
            stays_for: 0,
        }
    }
}

#[derive(Default)]
struct Desk {
    windows: Vec<FakeWindow>,
    locked: bool,
    hands: bool,
    dead: bool,
    /// Lines that start with this get no answer until their helper is ended.
    hangs_on: Option<String>,
    /// Helpers ended so far.
    ended: u64,
    /// How long a line takes that starts with this.
    slow: Option<(String, Duration)>,
    done: Vec<String>,
}

/// A desktop that answers the helper's lines as the real one does, and keeps what was done.
#[derive(Clone, Default)]
pub struct FakeDesktop(Arc<Mutex<Desk>>);

impl std::fmt::Debug for FakeDesktop {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FakeDesktop").finish_non_exhaustive()
    }
}

impl FakeDesktop {
    /// A desktop with `windows` on it.
    #[must_use]
    pub fn new(windows: Vec<FakeWindow>) -> Self {
        let desk = Self::default();
        lock(&desk.0).windows = windows;
        desk
    }

    /// Starts its helper, as many times as asked.
    #[must_use]
    pub fn starter(&self) -> HelperStarter {
        let desk = self.clone();
        Arc::new(move || {
            if lock(&desk.0).dead {
                return Err("no helper".into());
            }
            Ok(Box::new(desk.clone()) as Box<dyn LineHelper>)
        })
    }

    /// Adds a window.
    pub fn add(&self, window: FakeWindow) {
        lock(&self.0).windows.push(window);
    }

    /// Changes a window.
    pub fn change(&self, hwnd: u64, f: impl FnOnce(&mut FakeWindow)) {
        if let Some(w) = lock(&self.0).windows.iter_mut().find(|w| w.hwnd == hwnd) {
            f(w);
        }
    }

    /// The window is there.
    #[must_use]
    pub fn has(&self, hwnd: u64) -> bool {
        lock(&self.0).windows.iter().any(|w| w.hwnd == hwnd)
    }

    /// Locks or unlocks the computer.
    pub fn set_locked(&self, on: bool) {
        lock(&self.0).locked = on;
    }

    /// Puts somebody's hands on the mouse, or takes them off.
    pub fn set_hands(&self, on: bool) {
        lock(&self.0).hands = on;
    }

    /// The helper cannot be started, or can again.
    pub fn set_dead(&self, on: bool) {
        lock(&self.0).dead = on;
    }

    /// The helper never answers a line that starts with `word`, until it is ended.
    pub fn hang_on(&self, word: Option<&str>) {
        lock(&self.0).hangs_on = word.map(str::to_string);
    }

    /// A line that starts with `word` takes `long`.
    pub fn slow_down(&self, word: &str, long: Duration) {
        lock(&self.0).slow = Some((word.into(), long));
    }

    /// The lines that did something since the last call (`TAP`, `TEXT`, `CLOSE`...), in order.
    pub fn take_done(&self) -> Vec<String> {
        std::mem::take(&mut lock(&self.0).done)
    }
}

impl LineHelper for FakeDesktop {
    fn ender(&self) -> Option<Ender> {
        let desk = self.clone();
        Some(Arc::new(move || lock(&desk.0).ended += 1))
    }

    fn exchange(&mut self, line: &str) -> Result<String, String> {
        let (hangs, ended, slow) = {
            let desk = lock(&self.0);
            let is = |word: &String| line.starts_with(word.as_str());
            (
                desk.hangs_on.as_ref().is_some_and(is),
                desk.ended,
                desk.slow.clone().filter(|(word, _)| is(word)),
            )
        };
        if hangs {
            loop {
                std::thread::sleep(Duration::from_millis(2));
                if lock(&self.0).ended != ended {
                    return Err("ended".into());
                }
            }
        }
        if let Some((_, long)) = slow {
            std::thread::sleep(long);
        }
        let mut desk = lock(&self.0);
        let parts: Vec<&str> = line.split(' ').collect();
        let word = parts[0];
        if word == "WINS" {
            let ours: Vec<String> = desk
                .windows
                .iter()
                .filter(|w| w.ours)
                .map(|w| format!("{}:{}", w.hwnd, w.pid))
                .collect();
            return Ok(format!("WINS {}", ours.join(",")));
        }
        if desk.locked && !matches!(word, "CLOSE" | "PLACE") {
            return Ok("LOCKED".into());
        }
        if word == "VOL" {
            desk.done.push(line.to_string());
            return Ok("OK".into());
        }
        let number = |i: usize| parts.get(i).and_then(|p| p.parse::<u64>().ok());
        let Some(w) = desk
            .windows
            .iter()
            .find(|w| Some(w.hwnd) == number(1) && Some(u64::from(w.pid)) == number(2))
            .cloned()
        else {
            return Ok("GONE".into());
        };
        let refusal = match word {
            "CLOSE" | "PLACE" => None,
            _ if w.admin => Some("ADMIN"),
            _ if desk.hands => Some("HANDS"),
            "LOOK" => return Ok(format!("AT {} {}", w.size.0, w.size.1)),
            "TAP" | "WHEEL"
                if (number(3), number(4))
                    != (Some(u64::from(w.size.0)), Some(u64::from(w.size.1))) =>
            {
                Some("OUTSIDE")
            }
            "TAP" | "WHEEL" if w.covered => Some("COVERED"),
            "TEXT" | "KEYS" if w.stuck_behind => Some("BEHIND"),
            _ => None,
        };
        if let Some(word) = refusal {
            return Ok(word.into());
        }
        if word == "CLOSE" {
            if w.stays_for == 0 {
                desk.windows.retain(|other| other.hwnd != w.hwnd);
            } else if let Some(it) = desk.windows.iter_mut().find(|o| o.hwnd == w.hwnd) {
                it.stays_for -= 1;
            }
        }
        desk.done.push(line.to_string());
        Ok("OK".into())
    }
}

/// A browser that puts windows on a [`FakeDesktop`] when it is started.
pub struct FakeBrowser {
    desk: FakeDesktop,
    installed: bool,
    windows: Vec<FakeWindow>,
    started: Mutex<Vec<Vec<OsString>>>,
}

impl FakeBrowser {
    /// Each start adds `windows` (marked as lumap's own browser's) to `desk`.
    #[must_use]
    pub fn new(desk: &FakeDesktop, windows: Vec<FakeWindow>) -> Self {
        Self {
            desk: desk.clone(),
            installed: true,
            windows,
            started: Mutex::default(),
        }
    }

    /// No browser is installed.
    #[must_use]
    pub fn missing() -> Self {
        Self {
            installed: false,
            ..Self::new(&FakeDesktop::default(), Vec::new())
        }
    }

    /// What it was started with, each time.
    #[must_use]
    pub fn started(&self) -> Vec<Vec<OsString>> {
        lock(&self.started).clone()
    }
}

impl Browser for FakeBrowser {
    fn program(&self) -> Option<PathBuf> {
        self.installed.then(|| PathBuf::from("fake-browser.exe"))
    }

    fn start(&self, _program: &Path, args: &[OsString]) -> Result<(), String> {
        lock(&self.started).push(args.to_vec());
        for w in &self.windows {
            self.desk.add(FakeWindow {
                ours: true,
                ..w.clone()
            });
        }
        Ok(())
    }
}

/// A network in which every name has one public number, but for the ones it was told.
#[derive(Debug, Default)]
pub struct FakeNet {
    names: HashMap<String, Vec<IpAddr>>,
    here: Option<IpAddr>,
    onward: HashMap<String, String>,
    silent: Vec<String>,
}

impl FakeNet {
    /// `host` has these numbers (none: it cannot be found).
    #[must_use]
    pub fn name(mut self, host: &str, numbers: &[IpAddr]) -> Self {
        self.names.insert(host.into(), numbers.to_vec());
        self
    }

    /// This computer's own address.
    #[must_use]
    pub const fn here(mut self, ip: IpAddr) -> Self {
        self.here = Some(ip);
        self
    }

    /// The server at `from` sends on to `to`.
    #[must_use]
    pub fn sends_on(mut self, from: &str, to: &str) -> Self {
        self.onward.insert(from.into(), to.into());
        self
    }

    /// The server at `from` cannot be heard out.
    #[must_use]
    pub fn silent(mut self, from: &str) -> Self {
        self.silent.push(from.into());
        self
    }
}

impl Net for FakeNet {
    fn lookup(&self, host: &str, _port: u16) -> Result<Vec<IpAddr>, String> {
        Ok(self
            .names
            .get(host)
            .cloned()
            .unwrap_or_else(|| vec![IpAddr::from([93, 184, 216, 34])]))
    }

    fn own_address(&self, _there: IpAddr) -> Option<IpAddr> {
        self.here
    }

    fn sent_on_to(&self, page: &PageAddress, _ip: IpAddr) -> Result<Option<String>, String> {
        if self.silent.iter().any(|s| s == page.href()) {
            return Err(ERR_NOT_CHECKED.into());
        }
        Ok(self.onward.get(page.href()).cloned())
    }
}
