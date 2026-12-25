//! Opens a web page in a browser window of lumap's own and finds exactly that window.

use super::{refusal, ERR_HELPER, ERR_WINDOWS_ONLY};
use crate::live_input::input_inject::{Ender, HelperStarter, LineHelper};
use lumap_core::web_page::{public_ip, same_network, PageAddress, ERR_LOCAL};
use std::ffi::OsString;
use std::net::{IpAddr, ToSocketAddrs, UdpSocket};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::mpsc::{channel, RecvTimeoutError};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, TryLockError};
use std::time::{Duration, Instant};

/// No browser lumap can use is on this computer.
pub const ERR_NO_BROWSER: &str = "lumap needs Microsoft Edge or Google Chrome to open a page, \
     and found neither on this computer.";
/// The browser was started and no window came.
pub const ERR_NO_WINDOW: &str = "The browser was started, but no window came. If one still comes \
     in the next half minute, lumap closes it. Try again.";
/// More windows came than one, so none was shared.
pub const ERR_TWO_WINDOWS: &str = "The browser opened more than one window, so lumap could not \
     tell which one was the page. They were closed again. Try again.";

/// It could not be told where a link leads.
pub const ERR_NOT_CHECKED: &str = "lumap could not check where that link leads, so it was not \
     opened. Check the link and the internet connection, then try again.";
/// The page was stopped while it was on its way.
pub const ERR_LET_GO: &str = "The page was stopped before it opened.";
/// The page stopped before this one is still going away.
pub const ERR_STILL_BUSY: &str =
    "The browser is still busy with the page that was stopped. Try again in a moment.";

/// Redirects followed while looking where an address leads.
const HOPS: usize = 5;
/// How long the browser may take over its first window (a new profile is slow).
const WINDOW_WAIT: Duration = Duration::from_secs(20);
/// Between two looks for the window.
const LOOK_EVERY: Duration = Duration::from_millis(300);
/// The helper may take this long over one line, its own start included, before it is ended.
const LINE_WAIT: Duration = Duration::from_secs(20);
/// How many times [`WINDOW_WAIT`] a window that did not come in time is still looked out for, to
/// be closed. With the page waiting for its turn meanwhile, it stays under [`TURN_WAIT`].
const LATE_WAITS: u32 = 2;
/// Looks that may fail before that is given up.
const LATE_FAILS: u32 = 3;
/// How long a page waits for the one stopped before it to be out of the way.
const TURN_WAIT: Duration = Duration::from_secs(45);

/// Looks names up and asks where an address leads.
pub trait Net: Send + Sync {
    /// Every number `host` has.
    fn lookup(&self, host: &str, port: u16) -> Result<Vec<IpAddr>, String>;
    /// This computer's own address on the way to `there`, if it can be told.
    fn own_address(&self, there: IpAddr) -> Option<IpAddr>;
    /// Where the server at `ip` sends whoever asks for `page`, if it sends them on. It is
    /// asked once. Not hearing it out is an error, never "nowhere".
    fn sent_on_to(&self, page: &PageAddress, ip: IpAddr) -> Result<Option<String>, String>;
}

/// Starts the browser.
pub trait Browser: Send + Sync {
    /// Its program, if one is installed.
    fn program(&self) -> Option<PathBuf>;
    /// Starts `program` with `args`, each handed over as one argument, never through a shell.
    fn start(&self, program: &Path, args: &[OsString]) -> Result<(), String>;
}

/// A page to open.
#[derive(Debug, Clone)]
pub struct OpenAsk {
    /// What to open.
    pub page: PageAddress,
    /// Where on the desktop, in its own pixels: left, top, width, height.
    pub place: (i32, i32, u32, u32),
    /// The browser profile folder of lumap's own.
    pub profile: PathBuf,
}

/// The window that came of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OpenedWindow {
    /// The window.
    pub hwnd: u64,
    /// Its program.
    pub pid: u32,
}

#[derive(Default)]
struct Came {
    stopped: bool,
    answered: bool,
    answer: Option<Result<OpenedWindow, String>>,
}

/// A page on its way. Whoever holds it either takes its window or stops it: a window nobody
/// took is closed again by the thread that opened it.
#[derive(Clone, Default)]
pub struct Coming(Arc<Mutex<Came>>);

impl std::fmt::Debug for Coming {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Coming").finish_non_exhaustive()
    }
}

impl Coming {
    fn lock(&self) -> MutexGuard<'_, Came> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// What came of it, once.
    #[must_use]
    pub fn take(&self) -> Option<Result<OpenedWindow, String>> {
        self.lock().answer.take()
    }

    /// Waits up to `most` for it.
    #[must_use]
    pub fn wait(&self, most: Duration) -> Option<Result<OpenedWindow, String>> {
        let until = Instant::now() + most;
        loop {
            let answer = self.take();
            if answer.is_some() || Instant::now() >= until {
                return answer;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// Nobody waits for it any more. Gives the window that came already and was not taken, for
    /// the caller to close; one that comes later is closed where it was opened.
    #[must_use]
    pub fn stop(&self) -> Option<OpenedWindow> {
        let mut came = self.lock();
        came.stopped = true;
        came.answer.take().and_then(Result::ok)
    }

    fn stopped(&self) -> bool {
        self.lock().stopped
    }

    /// Hands the answer over, or gives it back when nobody waits for it. Only the first one
    /// counts: a page that failed says so at once, while its window is still looked out for.
    fn arrive(
        &self,
        answer: Result<OpenedWindow, String>,
    ) -> Result<(), Result<OpenedWindow, String>> {
        let mut came = self.lock();
        if came.stopped {
            return Err(answer);
        }
        if !came.answered {
            came.answered = true;
            came.answer = Some(answer);
        }
        Ok(())
    }
}

/// A helper that is ended when it takes too long over one line, so nobody waits for it for
/// ever.
struct Timed {
    helper: Box<dyn LineHelper>,
    most: Duration,
}

impl Timed {
    fn say(&mut self, line: &str) -> Result<String, String> {
        // Dropped once the line is answered, which is what lets the watch go home.
        let _answered = self
            .helper
            .ender()
            .map(|end| watch_over(end, self.most))
            .transpose()?;
        self.helper
            .exchange(line)
            .map_err(|_| ERR_HELPER.to_string())
    }

    fn close(&mut self, w: OpenedWindow) {
        let _ = self.say(&format!("CLOSE {} {}", w.hwnd, w.pid));
    }
}

/// Calls `end` after `most`, unless what it gives is dropped first.
fn watch_over(end: Ender, most: Duration) -> Result<std::sync::mpsc::Sender<()>, String> {
    let (answered, over) = channel::<()>();
    std::thread::Builder::new()
        .name("lumap-open-page-watch".into())
        .spawn(move || {
            if over.recv_timeout(most) == Err(RecvTimeoutError::Timeout) {
                log::warn!("the helper that opens pages stopped answering: ending it");
                end();
            }
        })
        .map_err(|_| ERR_HELPER.to_string())?;
    Ok(answered)
}

/// Opens pages. Everything slow is on a thread of its own.
#[derive(Clone)]
pub struct PageOpener {
    helper: Option<HelperStarter>,
    net: Arc<dyn Net>,
    browser: Arc<dyn Browser>,
    wait: Duration,
    line_wait: Duration,
    /// Held from the look at the windows there are to the new one: two pages at once could
    /// each take the other's window.
    turn: Arc<Mutex<()>>,
}

impl std::fmt::Debug for PageOpener {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PageOpener").finish_non_exhaustive()
    }
}

impl PageOpener {
    /// An opener with parts of its own (`helper` is `None` where the system has none).
    #[must_use]
    pub fn new(
        helper: Option<HelperStarter>,
        net: Arc<dyn Net>,
        browser: Arc<dyn Browser>,
    ) -> Self {
        Self {
            helper,
            net,
            browser,
            wait: WINDOW_WAIT,
            line_wait: LINE_WAIT,
            turn: Arc::default(),
        }
    }

    /// The one for this computer.
    #[must_use]
    pub fn os() -> Self {
        Self::new(
            super::os_helper(),
            Arc::new(RealNet),
            Arc::new(InstalledBrowser),
        )
    }

    /// One that can open nothing: for test builds, which may start no browser.
    #[must_use]
    pub fn nowhere() -> Self {
        Self::new(None, Arc::new(RealNet), Arc::new(InstalledBrowser))
    }

    /// The same, giving a window only `wait` to come (tests).
    #[must_use]
    pub fn with_wait(mut self, wait: Duration) -> Self {
        self.wait = wait;
        self
    }

    /// The same, ending a helper that takes longer than `line_wait` over one line (tests).
    #[must_use]
    pub fn with_line_wait(mut self, line_wait: Duration) -> Self {
        self.line_wait = line_wait;
        self
    }

    /// Whether a page can be opened here at all, and if not why.
    pub fn ready(&self) -> Result<(), String> {
        if self.helper.is_none() {
            return Err(ERR_WINDOWS_ONLY.into());
        }
        if self.browser.program().is_none() {
            return Err(ERR_NO_BROWSER.into());
        }
        Ok(())
    }

    /// Starts opening `ask`; what comes of it is in what this gives.
    #[must_use]
    pub fn open(&self, ask: OpenAsk) -> Coming {
        let coming = Coming::default();
        let (this, answer) = (self.clone(), coming.clone());
        let started = std::thread::Builder::new()
            .name("lumap-open-page".into())
            .spawn(move || {
                let opened = this.open_now(&ask, &answer);
                if let Err(Ok(window)) = answer.arrive(opened) {
                    // Nobody waits for it any more, so nobody else would ever close it.
                    if let Ok(mut helper) = this.start_helper() {
                        helper.close(window);
                    }
                }
            });
        if started.is_err() {
            let _ = coming.arrive(Err(ERR_HELPER.into()));
        }
        coming
    }

    fn start_helper(&self) -> Result<Timed, String> {
        let start = self.helper.as_ref().ok_or(ERR_WINDOWS_ONLY)?;
        Ok(Timed {
            helper: start().map_err(|_| ERR_HELPER.to_string())?,
            most: self.line_wait,
        })
    }

    /// Waits until the page before this one is out of the way.
    fn my_turn(&self, coming: &Coming) -> Result<MutexGuard<'_, ()>, String> {
        let until = Instant::now() + TURN_WAIT;
        loop {
            match self.turn.try_lock() {
                Ok(turn) => return Ok(turn),
                Err(TryLockError::Poisoned(held)) => return Ok(held.into_inner()),
                Err(TryLockError::WouldBlock) => {}
            }
            if coming.stopped() {
                return Err(ERR_LET_GO.into());
            }
            if Instant::now() >= until {
                return Err(ERR_STILL_BUSY.into());
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn open_now(&self, ask: &OpenAsk, coming: &Coming) -> Result<OpenedWindow, String> {
        self.ready()?;
        let program = self.browser.program().ok_or(ERR_NO_BROWSER)?;
        leads_outside(self.net.as_ref(), &ask.page)?;
        std::fs::create_dir_all(&ask.profile)
            .map_err(|e| format!("lumap could not make its browser folder: {e}"))?;
        let _turn = self.my_turn(coming)?;
        let mut helper = self.start_helper()?;
        let before = windows_of(&mut helper, &ask.profile)?;
        // The last moment at which stopping it means that nothing ever opens.
        if coming.stopped() {
            return Err(ERR_LET_GO.into());
        }
        self.browser.start(&program, &browser_args(ask))?;
        let window = match self.find(&mut helper, ask, &before) {
            Ok(window) => window,
            Err((why, came)) => {
                // Said at once; the turn is kept until what the browser still opens is gone.
                let _ = coming.arrive(Err(why.clone()));
                drop(helper);
                self.close_late(ask, &before, came);
                return Err(why);
            }
        };
        let (x, y, w, h) = ask.place;
        let OpenedWindow { hwnd, pid } = window;
        let placed = helper.say(&format!("PLACE {hwnd} {pid} {x} {y} {w} {h}"));
        match placed.as_deref().map(str::trim) {
            Ok("OK") => Ok(window),
            Ok(word) => {
                let why = refusal(word).to_string();
                helper.close(window);
                Err(why)
            }
            Err(why) => {
                let why = why.clone();
                // That helper is gone, and the window is not.
                if let Ok(mut fresh) = self.start_helper() {
                    fresh.close(window);
                }
                Err(why)
            }
        }
    }

    /// Closes what the browser opened for a page that was given up: until it is gone if it
    /// `came`, else for as long as one may still come.
    fn close_late(&self, ask: &OpenAsk, before: &[OpenedWindow], mut came: bool) {
        let until = Instant::now() + self.wait * LATE_WAITS;
        let mut helper: Option<Timed> = None;
        let mut fails = 0;
        loop {
            if helper.is_none() {
                helper = self.start_helper().ok();
            }
            let new = helper.as_mut().and_then(|h| {
                let mut new = windows_of(h, &ask.profile).ok()?;
                new.retain(|w| !before.contains(w));
                for w in &new {
                    h.close(*w);
                }
                Some(new)
            });
            match new {
                Some(new) if new.is_empty() && came => return,
                Some(new) => came |= !new.is_empty(),
                None => {
                    helper = None;
                    fails += 1;
                }
            }
            if fails >= LATE_FAILS || Instant::now() >= until {
                return;
            }
            std::thread::sleep(LOOK_EVERY.min(self.wait / 4));
        }
    }

    /// The one window of lumap's own browser that was not there `before`. A failure says
    /// whether any had come.
    fn find(
        &self,
        helper: &mut Timed,
        ask: &OpenAsk,
        before: &[OpenedWindow],
    ) -> Result<OpenedWindow, (String, bool)> {
        let until = Instant::now() + self.wait;
        let mut last: Vec<OpenedWindow> = Vec::new();
        loop {
            let mut new = windows_of(helper, &ask.profile).map_err(|why| (why, false))?;
            new.retain(|w| !before.contains(w));
            // Seen twice, alone: a window that only flashes by is not it.
            if new.len() == 1 && new == last {
                return Ok(new[0]);
            }
            last = new;
            if Instant::now() >= until {
                break;
            }
            std::thread::sleep(LOOK_EVERY.min(self.wait / 4));
        }
        for w in &last {
            helper.close(*w);
        }
        let why = if last.len() > 1 {
            ERR_TWO_WINDOWS
        } else {
            ERR_NO_WINDOW
        };
        Err((why.into(), !last.is_empty()))
    }
}

/// The windows of the browser that runs with `profile`, and of no other browser.
fn windows_of(helper: &mut Timed, profile: &Path) -> Result<Vec<OpenedWindow>, String> {
    use std::fmt::Write as _;
    let mut hex = String::new();
    for unit in profile.to_string_lossy().encode_utf16() {
        let _ = write!(hex, "{unit:04x}");
    }
    let reply = helper.say(&format!("WINS {hex}"))?;
    let list = reply
        .trim()
        .strip_prefix("WINS")
        .ok_or_else(|| ERR_HELPER.to_string())?;
    Ok(list
        .trim()
        .split(',')
        .filter_map(|w| w.split_once(':'))
        .filter_map(|(h, p)| {
            Some(OpenedWindow {
                hwnd: h.parse().ok()?,
                pid: p.parse().ok()?,
            })
        })
        .collect())
}

/// What the browser is started with.
///
/// - `--user-data-dir`: a profile of lumap's own. Signing in once stays, and nobody's own
///   tabs, history or passwords are touched.
/// - `--app`: a window with the page and nothing round it.
/// - `CalculateNativeWinOcclusion` off, and the two beside it: Chromium stops drawing a window
///   that is wholly covered, which would stand still on the wall.
/// - `--autoplay-policy`: a film may start with its sound before anybody has clicked.
///
/// Never here: a debugging port, or a switch that weakens the browser. The host rules that
/// could close off the local network are not here either: Chromium answers them with a warning
/// bar across the page, which would be on the wall.
#[must_use]
pub fn browser_args(ask: &OpenAsk) -> Vec<OsString> {
    let (x, y, w, h) = ask.place;
    let mut profile = OsString::from("--user-data-dir=");
    profile.push(&ask.profile);
    let mut args = vec![profile];
    args.extend(
        [
            "--no-first-run".to_string(),
            "--no-default-browser-check".into(),
            "--hide-crash-restore-bubble".into(),
            "--disable-features=CalculateNativeWinOcclusion".into(),
            "--disable-renderer-backgrounding".into(),
            "--disable-background-timer-throttling".into(),
            "--autoplay-policy=no-user-gesture-required".into(),
            format!("--window-position={x},{y}"),
            format!("--window-size={w},{h}"),
            format!("--app={}", ask.page.href()),
        ]
        .map(OsString::from),
    );
    args
}

/// Checks that `page`, and everywhere its server sends on to, is out on the internet. This
/// asks with `HEAD`: a server that sends only the browser on (which asks with `GET`), and what
/// a page's own script does later, cannot be seen from here.
fn leads_outside(net: &dyn Net, page: &PageAddress) -> Result<(), String> {
    let mut at = page.clone();
    for _ in 0..HOPS {
        let ips = net.lookup(at.host(), at.port())?;
        let first = *ips
            .first()
            .ok_or_else(|| format!("lumap could not find {}. Check the link.", at.site()))?;
        let near = |ip: &IpAddr| {
            !public_ip(*ip)
                || net
                    .own_address(*ip)
                    .is_some_and(|here| same_network(here, *ip))
        };
        if ips.iter().any(near) {
            return Err(ERR_LOCAL.into());
        }
        // A film's own page on YouTube leads nowhere else.
        if at.is_youtube() {
            return Ok(());
        }
        match net.sent_on_to(&at, first)? {
            None => return Ok(()),
            Some(next) => at = PageAddress::read(&next)?,
        }
    }
    Err("That link sends lumap on from one page to the next without an end.".into())
}

/// The real network.
struct RealNet;

impl Net for RealNet {
    fn lookup(&self, host: &str, port: u16) -> Result<Vec<IpAddr>, String> {
        let bare = host.trim_start_matches('[').trim_end_matches(']');
        (bare, port)
            .to_socket_addrs()
            .map(|all| all.map(|a| a.ip()).collect())
            .map_err(|_| {
                format!("lumap could not find {bare}. Check the link and the internet connection.")
            })
    }

    fn own_address(&self, there: IpAddr) -> Option<IpAddr> {
        // Connecting a UDP socket sends nothing: it only picks the way out.
        let any: IpAddr = if there.is_ipv6() {
            std::net::Ipv6Addr::UNSPECIFIED.into()
        } else {
            std::net::Ipv4Addr::UNSPECIFIED.into()
        };
        let socket = UdpSocket::bind((any, 0)).ok()?;
        socket.connect((there, 443)).ok()?;
        Some(socket.local_addr().ok()?.ip())
    }

    fn sent_on_to(&self, page: &PageAddress, ip: IpAddr) -> Result<Option<String>, String> {
        let out = crate::live_input::background(curl())
            .args(hop_args(page, ip))
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .map_err(|_| ERR_NOT_CHECKED.to_string())?;
        if !out.status.success() {
            return Err(ERR_NOT_CHECKED.into());
        }
        next_hop(&String::from_utf8_lossy(&out.stdout))
    }
}

/// What curl is asked for one hop: this address, once. Without `--globoff` it reads brackets
/// and braces in an address as a list (`/[1-9999999]` is ten million requests).
fn hop_args(page: &PageAddress, ip: IpAddr) -> Vec<String> {
    let ip = match ip {
        IpAddr::V6(v6) => format!("[{v6}]"),
        IpAddr::V4(v4) => v4.to_string(),
    };
    // Held to the number that was just checked, so a second look-up cannot differ.
    let held = format!("{}:{}:{ip}", page.host(), page.port());
    [
        "-q",
        "--globoff",
        "--silent",
        "--head",
        "--max-redirs",
        "0",
        "--proto",
        "=http,https",
        "--noproxy",
        "*",
        "--connect-timeout",
        "4",
        "--max-time",
        "6",
        "--resolve",
        &held,
        "--write-out",
        "\nlumap-next %{redirect_url}\n",
        "--url",
        page.href(),
    ]
    .map(str::to_string)
    .to_vec()
}

/// Where curl's answer says the server sends on to. An answer without that line is no answer.
fn next_hop(answer: &str) -> Result<Option<String>, String> {
    let next = answer
        .lines()
        .rev()
        .find_map(|l| l.strip_prefix("lumap-next"))
        .ok_or(ERR_NOT_CHECKED)?
        .trim();
    Ok((!next.is_empty()).then(|| next.to_string()))
}

/// The curl Windows ships, by its whole path, so one dropped beside lumap never runs.
fn curl() -> PathBuf {
    std::env::var_os("SystemRoot")
        .map(|root| Path::new(&root).join("System32").join("curl.exe"))
        .filter(|p| p.is_file())
        .unwrap_or_else(|| PathBuf::from("curl"))
}

/// Edge (on every Windows 11), else Chrome.
struct InstalledBrowser;

impl Browser for InstalledBrowser {
    fn program(&self) -> Option<PathBuf> {
        const EDGE: &str = "Microsoft/Edge/Application/msedge.exe";
        const CHROME: &str = "Google/Chrome/Application/chrome.exe";
        let homes: Vec<PathBuf> = ["ProgramFiles(x86)", "ProgramFiles", "LOCALAPPDATA"]
            .iter()
            .filter_map(std::env::var_os)
            .map(PathBuf::from)
            .collect();
        [EDGE, CHROME]
            .iter()
            .flat_map(|app| homes.iter().map(move |home| home.join(app)))
            .find(|p| p.is_file())
    }

    fn start(&self, program: &Path, args: &[OsString]) -> Result<(), String> {
        crate::live_input::background(program)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("The browser would not start: {e}"))
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn one_hop_is_one_request_and_brackets_in_an_address_are_only_brackets() {
        let page = PageAddress::read("https://example.com/[1-9999999]?{a,b}").unwrap();
        let args = hop_args(&page, [8, 8, 8, 8].into());
        assert!(args.iter().any(|a| a == "--globoff"), "{args:?}");
        assert!(!args.iter().any(|a| a == "-L" || a == "--location"));
        assert_eq!(args.iter().filter(|a| *a == "--url").count(), 1);
        assert_eq!(
            args.last().unwrap(),
            "https://example.com/[1-9999999]?{a,b}"
        );
        assert!(args.iter().any(|a| a == "example.com:443:8.8.8.8"));

        let on = "HTTP/1.1 302 Found\r\n\r\nlumap-next https://example.org/a\n";
        assert_eq!(next_hop(on).unwrap().unwrap(), "https://example.org/a");
        assert_eq!(next_hop("HTTP/1.1 200 OK\r\n\r\nlumap-next \n"), Ok(None));
        // Cut off before the end: not "it leads nowhere".
        assert_eq!(
            next_hop("HTTP/1.1 200 OK\r\n").unwrap_err(),
            ERR_NOT_CHECKED
        );
        assert_eq!(next_hop("").unwrap_err(), ERR_NOT_CHECKED);
    }
}
