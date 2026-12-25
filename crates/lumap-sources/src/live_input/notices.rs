//! The computer's own notifications, as they arrive, for a banner on the wall.
//!
//! Windows keeps every toast it shows in a small database in the user's profile. A helper
//! (PowerShell, reading it through the `SQLite` that ships with Windows) notes the newest one when
//! it starts and then prints each new one as a line: an id, the app, and the toast's XML, both in
//! base64. lumap reads the lines on a thread into a short log that banners read from. Nothing is
//! ever written down: the words go to the wall and nowhere else (never to the log file).
//! Other systems have no helper yet ([`FeedState::Unsupported`]): their banners show what lumap
//! itself is sent (OSC `/notify`, `/api/notify`, the phone remote, rules).
//!
//! Two queues: the system's toasts land in an inbox ([`NoticeFeed::take`]) and only reach the
//! wall's log ([`push`], read by banners and glows through [`since`]) once the editor's one
//! notification road has decided they may (de-duplicated, rate limited, quiet during a show).
//! The editor's own pushes never come back through the inbox, so nothing can loop.
//!
//! A toast that names a picture (a message's photo) is held back until the picture is read, on
//! a thread of its own and for a few seconds at most (see [`super::notice_pictures`]), so the
//! words and the picture reach the wall together.

use super::awake::System;
use super::feed::{self, Health, Heard, Line, Reader};
pub use super::notice_pictures::Picture;
use super::notice_pictures::{self as pictures, Files};
use std::cell::RefCell;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

/// One notification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    /// Counts up from 1 in the order they arrived.
    pub seq: u64,
    /// The app that sent it, as short as it can be said.
    pub app: String,
    /// Its first line.
    pub title: String,
    /// The rest.
    pub body: String,
    /// The picture it carries, if any.
    pub picture: Option<Picture>,
}

/// The most kept: a banner that is not shown for a while only catches up on the newest.
const KEEP: usize = 20;
/// The most of the kept notifications that keep their pictures (the rest keep their words).
const KEEP_PICTURES: usize = 4;
/// The most characters of a notification's app, title and body that are kept: more than a
/// banner shows, and a notification that is a whole book still takes no more.
pub const APP_CHARS: usize = 60;
/// See [`APP_CHARS`].
pub const TITLE_CHARS: usize = 200;
/// See [`APP_CHARS`].
pub const BODY_CHARS: usize = 1000;
/// The longest line read from the helper (a toast's XML, in base64): toasts are a few
/// kilobytes, and a longer line is skipped rather than held in memory however long it grows.
const MOST_LINE: usize = 256 * 1024;
/// What the helper prints every half minute while it can read the notifications, with the number
/// of the last one: how lumap knows that no news is no news and not a helper that hangs.
const BEAT: &str = "beat ";
/// Silent for this long, the helper has hung or cannot read them: it is started again.
const SILENCE: Duration = Duration::from_mins(3);
/// Notifications that came while the helper was away for longer than this are not shown late.
const STILL_NEWS: Duration = Duration::from_mins(2);

/// `text` without the space around it and cut to `most` characters, with `...` where it was
/// cut.
fn clip(text: &str, most: usize) -> String {
    let text = text.trim();
    match text.char_indices().nth(most) {
        Some((cut, _)) => format!("{}...", text[..cut].trim_end()),
        None => text.to_string(),
    }
}

/// A notification on its way in, before lumap has decided whether the wall shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Incoming {
    /// The app that sent it, as short as it can be said.
    pub app: String,
    /// Its first line.
    pub title: String,
    /// The rest.
    pub body: String,
    /// The picture it carries, if any.
    pub picture: Option<Picture>,
    /// A sample someone asked for (a test button, the lab), not one the system had.
    pub by_hand: bool,
}

impl Incoming {
    /// A notification with words only.
    #[must_use]
    pub fn words(app: &str, title: &str, body: &str) -> Self {
        Self {
            app: clip(app, APP_CHARS),
            title: clip(title, TITLE_CHARS),
            body: clip(body, BODY_CHARS),
            picture: None,
            by_hand: false,
        }
    }
}

/// Whether this computer's own notifications are being read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FeedState {
    /// Nothing has asked for them yet (no banner, glow or notification rule).
    #[default]
    Idle,
    /// The reader runs: new ones arrive as they come.
    Listening,
    /// This system has no reader (only Windows has one so far).
    Unsupported,
    /// The reader stopped and is being started again.
    Returning,
    /// The reader stops every time it is started; it is still tried every few minutes.
    Missing,
    /// The reader would not start.
    Failed,
}

impl FeedState {
    /// A reader that was started, as its helper is doing now.
    fn as_heard(self, health: Health) -> Self {
        match (self, health) {
            (Self::Listening, Health::Returning) => Self::Returning,
            (Self::Listening, Health::Missing) => Self::Missing,
            _ => self,
        }
    }

    /// One line for the inspector.
    #[must_use]
    pub fn says(self) -> &'static str {
        match self {
            Self::Idle => "Computer notifications: read once a banner, glow or rule needs them.",
            Self::Listening => "Computer notifications: listening.",
            Self::Unsupported => {
                "Computer notifications are not read on this system yet: OSC /notify, \
                 /api/notify and the phone remote still reach the wall."
            }
            Self::Returning => {
                "Computer notifications: the reader stopped. lumap is starting it again."
            }
            Self::Missing => {
                "Computer notifications: the reader keeps stopping, so none reach the wall. lumap \
                 tries again every few minutes. OSC /notify, /api/notify and the phone remote \
                 still reach the wall."
            }
            Self::Failed => {
                "Computer notifications: the reader would not start. OSC /notify, /api/notify \
                 and the phone remote still reach the wall."
            }
        }
    }
}

/// Where the editor takes the computer's notifications from: [`SystemFeed`] in the app,
/// [`FakeFeed`] in tests.
pub trait NoticeFeed {
    /// Starts reading if it has not yet.
    fn want(&self);
    /// Everything that came in since the last call, oldest first.
    fn take(&self) -> Vec<Incoming>;
    /// Whether it reads anything.
    fn state(&self) -> FeedState;
}

/// The computer's own notifications (and the samples [`simulate`] sends as if they were).
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemFeed;

impl NoticeFeed for SystemFeed {
    fn want(&self) {
        if let Ok(mut l) = log().lock() {
            start(&mut l);
        }
    }

    fn take(&self) -> Vec<Incoming> {
        log()
            .lock()
            .map(|mut l| l.inbox.drain(..).collect())
            .unwrap_or_default()
    }

    fn state(&self) -> FeedState {
        let state = log().lock().map_or(FeedState::Failed, |l| l.state);
        state.as_heard(feed::health(Reader::Notices))
    }
}

/// A feed for tests: hands out what it was sent.
#[derive(Debug, Default)]
pub struct FakeFeed {
    inbox: Mutex<VecDeque<Incoming>>,
    wanted: AtomicBool,
    state: FeedState,
}

impl FakeFeed {
    /// A fake that says it is in `state`.
    #[must_use]
    pub fn new(state: FeedState) -> Self {
        Self {
            state,
            ..Self::default()
        }
    }

    /// Queues one, as if the system had just shown it.
    pub fn send(&self, n: Incoming) {
        if let Ok(mut q) = self.inbox.lock() {
            q.push_back(n);
        }
    }

    /// Whether anything asked it to start.
    #[must_use]
    pub fn wanted(&self) -> bool {
        self.wanted.load(Ordering::Relaxed)
    }
}

impl NoticeFeed for FakeFeed {
    fn want(&self) {
        self.wanted.store(true, Ordering::Relaxed);
    }

    fn take(&self) -> Vec<Incoming> {
        self.inbox
            .lock()
            .map(|mut q| q.drain(..).collect())
            .unwrap_or_default()
    }

    fn state(&self) -> FeedState {
        self.state
    }
}

#[derive(Default)]
struct Log {
    notices: VecDeque<Notice>,
    seq: u64,
    /// The newest notification that may no longer be on a wall (see [`withdraw`]).
    withdrawn: u64,
    started: bool,
    /// The system's notifications waiting for the editor's decision.
    inbox: VecDeque<Incoming>,
    state: FeedState,
}

/// Starts the system's reader the first time it is wanted.
fn start(l: &mut Log) {
    if !l.started {
        l.started = true;
        l.state = listen();
    }
}

/// Queues one for the editor's decision; a flood keeps only the newest.
fn queue(n: Incoming) {
    if let Ok(mut l) = log().lock() {
        push_inbox(&mut l, n);
    }
}

fn push_inbox(l: &mut Log, n: Incoming) {
    l.inbox.push_back(n);
    while l.inbox.len() > KEEP {
        l.inbox.pop_front();
    }
}

/// Sends a sample notification down the same road as the computer's own (the inspector's test
/// button, the lab's `notice`): the editor decides whether the wall shows it and which rules it
/// fires. A picture at `image` is read in the background first, as a real toast's is.
pub fn simulate(app: &str, title: &str, body: &str, image: Option<PathBuf>) {
    let mut n = Incoming::words(app, title, body);
    n.by_hand = true;
    wait_then(Arc::new(pictures::Disk), image, move |picture| {
        queue(Incoming { picture, ..n });
    });
}

fn log() -> &'static Mutex<Log> {
    static LOG: OnceLock<Mutex<Log>> = OnceLock::new();
    LOG.get_or_init(Mutex::default)
}

/// Adds a notification by hand (the lab's test one, or a system without a helper).
pub fn push(app: &str, title: &str, body: &str) {
    push_picture(app, title, body, None);
}

/// Adds a notification by hand with a picture already decoded.
pub fn push_picture(app: &str, title: &str, body: &str, picture: Option<Picture>) {
    if let Ok(mut l) = log().lock() {
        add(&mut l, app, title, body, picture);
    }
}

/// Adds a notification by hand with the picture in the file at `path`: the file is read and
/// decoded in the background (as a real toast's is) and the notification comes when it has
/// been, with no picture if it cannot be.
pub fn push_with_image(app: &str, title: &str, body: &str, path: PathBuf) {
    let (app, title, body) = (app.to_string(), title.to_string(), body.to_string());
    wait_then_add(Arc::new(pictures::Disk), app, title, body, Some(path));
}

/// Reads the picture at `path` (if any) on a thread of its own, then adds the notification.
fn wait_then_add(
    files: Arc<dyn Files>,
    app: String,
    title: String,
    body: String,
    path: Option<PathBuf>,
) {
    wait_then(files, path, move |picture| {
        push_picture(&app, &title, &body, picture);
    });
}

/// Reads the picture at `path` (if any) on a thread of its own, then hands it to `then`.
fn wait_then(
    files: Arc<dyn Files>,
    path: Option<PathBuf>,
    then: impl FnOnce(Option<Picture>) + Send + 'static,
) {
    let Some(path) = path else {
        then(None);
        return;
    };
    let spawned = std::thread::Builder::new()
        .name("lumap-notice-wait".into())
        .spawn(move || then(pictures::fetch_bounded(files, path, pictures::WAIT)));
    if spawned.is_err() {
        log::warn!("a notification's picture has no thread: it is shown without it");
    }
}

fn add(l: &mut Log, app: &str, title: &str, body: &str, picture: Option<Picture>) {
    l.seq += 1;
    let seq = l.seq;
    l.notices.push_back(Notice {
        seq,
        app: clip(app, APP_CHARS),
        title: clip(title, TITLE_CHARS),
        body: clip(body, BODY_CHARS),
        picture,
    });
    while l.notices.len() > KEEP {
        l.notices.pop_front();
    }
    // Pictures are large: only the newest few keep theirs.
    let n = l.notices.len();
    for old in l.notices.iter_mut().take(n.saturating_sub(KEEP_PICTURES)) {
        old.picture = None;
    }
}

/// Every notification after `seq`, oldest first, and starts listening to the system the first
/// time it is asked.
pub fn since(seq: u64) -> Vec<Notice> {
    let Ok(mut l) = log().lock() else {
        return Vec::new();
    };
    start(&mut l);
    l.notices.iter().filter(|n| n.seq > seq).cloned().collect()
}

/// Takes every notification so far off the walls: somebody chose to show less from now on, and
/// what is already up must not finish its way across.
pub fn withdraw() {
    if let Ok(mut l) = log().lock() {
        l.withdrawn = l.seq;
    }
}

/// The number of the newest notification that was taken off the walls; 0 for none.
#[must_use]
pub fn withdrawn() -> u64 {
    log().lock().map_or(0, |l| l.withdrawn)
}

/// The newest notification's number: a banner opened now starts after it.
pub fn newest() -> u64 {
    log().lock().map_or(0, |l| l.seq)
}

/// The C# the Windows helper compiles: polls the notification database read-only through
/// `winsqlite3.dll` and prints new toasts.
const WINDOWS_READER: &str = r#"
using System; using System.Runtime.InteropServices; using System.Text;
public static class LumapNotices {
  const string L = "winsqlite3.dll";
  [DllImport(L)] static extern int sqlite3_open_v2(byte[] f, out IntPtr db, int flags, IntPtr vfs);
  [DllImport(L)] static extern int sqlite3_prepare_v2(IntPtr db, byte[] sql, int n, out IntPtr st, IntPtr tail);
  [DllImport(L)] static extern int sqlite3_step(IntPtr st);
  [DllImport(L)] static extern long sqlite3_column_int64(IntPtr st, int i);
  [DllImport(L)] static extern IntPtr sqlite3_column_blob(IntPtr st, int i);
  [DllImport(L)] static extern int sqlite3_column_bytes(IntPtr st, int i);
  [DllImport(L)] static extern int sqlite3_finalize(IntPtr st);
  [DllImport(L)] static extern int sqlite3_close(IntPtr db);
  public static bool CanRead;
  static byte[] Z(string s) { return Encoding.UTF8.GetBytes(s + "\0"); }
  static string B(IntPtr st, int i) {
    int n = sqlite3_column_bytes(st, i); if (n <= 0) return "";
    byte[] b = new byte[n]; Marshal.Copy(sqlite3_column_blob(st, i), b, 0, n);
    return Convert.ToBase64String(b);
  }
  public static long Poll(string path, long after, bool print) {
    CanRead = false;
    IntPtr db; if (sqlite3_open_v2(Z(path), out db, 1, IntPtr.Zero) != 0) { sqlite3_close(db); return after; }
    IntPtr st;
    string sql = "SELECT n.Id, h.PrimaryId, n.Payload FROM Notification n LEFT JOIN NotificationHandler h ON h.RecordId = n.HandlerId WHERE n.Type = 'toast' AND n.Id > " + after + " ORDER BY n.Id";
    if (sqlite3_prepare_v2(db, Z(sql), -1, out st, IntPtr.Zero) == 0) {
      while (sqlite3_step(st) == 100) {
        long id = sqlite3_column_int64(st, 0);
        if (id > after) after = id;
        if (print) { Console.Out.WriteLine(id + "\t" + B(st, 1) + "\t" + B(st, 2)); }
      }
      sqlite3_finalize(st);
      CanRead = true;
    }
    sqlite3_close(db);
    Console.Out.Flush();
    return after;
  }
}
"#;

impl System {
    /// The program that prints new notifications as lines, ending when lumap (`lumap`, its
    /// process id) does: those after number `after`, or only new ones when that is 0. Every half
    /// minute it can read them it prints [`BEAT`] and the last number. Until the first look
    /// succeeds it does not know what is new, so it waits rather than print the whole list.
    fn notice_helper(self, lumap: u32, after: u64) -> Option<(&'static str, Vec<String>)> {
        match self {
            Self::Windows => {
                let script = format!(
                    "Add-Type -TypeDefinition @'\n{WINDOWS_READER}\n'@\n\
                     $p = Join-Path $env:LOCALAPPDATA 'Microsoft\\Windows\\Notifications\\wpndatabase.db'\n\
                     function Alive {{ Get-Process -Id {lumap} -ErrorAction SilentlyContinue }}\n\
                     $last = [LumapNotices]::Poll($p, 0, $false)\n\
                     while (-not [LumapNotices]::CanRead -and (Alive)) {{\n\
                       Start-Sleep -Milliseconds 1500\n\
                       $last = [LumapNotices]::Poll($p, 0, $false)\n\
                     }}\n\
                     if ({after} -gt 0 -and {after} -lt $last) {{ $last = {after} }}\n\
                     $turn = 0\n\
                     while (Alive) {{\n\
                       if ([LumapNotices]::CanRead) {{\n\
                         if ($turn % 20 -eq 0) {{\n\
                           [Console]::Out.WriteLine('{BEAT}' + $last); [Console]::Out.Flush()\n\
                         }}\n\
                         $turn++\n\
                       }}\n\
                       Start-Sleep -Milliseconds 1500\n\
                       $last = [LumapNotices]::Poll($p, $last, $true)\n\
                     }}"
                );
                let args = [
                    "-NoProfile".to_string(),
                    "-NonInteractive".to_string(),
                    "-Command".to_string(),
                    script,
                ];
                Some(("powershell", args.to_vec()))
            }
            Self::MacOs | Self::Other => None,
        }
    }
}

/// Starts the thread that reads the system's notifications for as long as lumap runs.
fn listen() -> FeedState {
    let system = System::current();
    if system.notice_helper(std::process::id(), 0).is_none() {
        return FeedState::Unsupported;
    }
    let spawned = std::thread::Builder::new()
        .name("lumap-notices".into())
        .spawn(move || read_system(system));
    if spawned.is_err() {
        log::warn!("the notification reader has no thread: the banner shows nothing new");
        return FeedState::Failed;
    }
    FeedState::Listening
}

/// Keeps the system's helper going ([`feed::watch`]) and queues what it prints. A helper that is
/// back soon goes on from the last notification heard of, so none that came meanwhile is missed;
/// one that was away longer starts with the next, because hours-old news is no news.
fn read_system(system: System) {
    let place = RefCell::new(Place::default());
    let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    let disk: Arc<dyn Files> = Arc::new(pictures::Disk);
    let mut helper = feed::Program {
        thread: "lumap-notice-lines",
        most: MOST_LINE,
        make: || {
            let after = place.borrow().go_on_from(Instant::now());
            let (program, args) = system
                .notice_helper(std::process::id(), after)
                .unwrap_or(("", Vec::new()));
            let mut command = super::background(program);
            command.args(args);
            command
        },
    };
    feed::watch(
        &feed::Watched {
            reader: Reader::Notices,
            silence: SILENCE,
            board: &feed::BOARD,
        },
        &mut helper,
        &feed::RealPace,
        &mut || true,
        &mut |heard| match heard {
            Heard::Line(Line::Text(line)) => {
                place.borrow_mut().note(&line, Instant::now());
                take_line(&line, local.as_deref(), &disk);
            }
            Heard::Line(Line::TooLong) => {
                log::debug!("a notification too long to read was left out");
            }
            // What stands on the wall came when it says it came.
            Heard::Lost => {}
        },
    );
}

/// How far the helper has read.
#[derive(Debug, Default)]
struct Place {
    /// The number Windows gave the last notification heard of.
    last: u64,
    /// When the helper last said anything.
    at: Option<Instant>,
}

impl Place {
    /// Takes a line's number: a toast's, or the one the helper says every half minute.
    fn note(&mut self, line: &str, now: Instant) {
        self.at = Some(now);
        let id = line
            .strip_prefix(BEAT)
            .unwrap_or_else(|| line.split('\t').next().unwrap_or_default());
        if let Ok(id) = id.trim().parse() {
            self.last = id;
        }
    }

    /// The number a helper started at `now` goes on after; 0 for the newest there is.
    fn go_on_from(&self, now: Instant) -> u64 {
        let soon = self
            .at
            .is_some_and(|at| now.saturating_duration_since(at) <= STILL_NEWS);
        if soon {
            self.last
        } else {
            0
        }
    }
}

/// Queues the notification in one line of the helper's, once its picture is read.
fn take_line(line: &str, local: Option<&Path>, disk: &Arc<dyn Files>) {
    let Some(t) = read_line(line) else {
        return;
    };
    let path = t
        .image
        .as_deref()
        .and_then(|src| pictures::resolve(src, &t.app_id, local));
    let n = Incoming::words(&t.app, &t.title, &t.body);
    wait_then(disk.clone(), path, move |picture| {
        queue(Incoming { picture, ..n });
    });
}

/// One toast as the helper prints it.
#[derive(Debug, PartialEq, Eq)]
struct Toast {
    /// The id Windows keeps for the app (its package family, for a packaged one).
    app_id: String,
    /// Its short name.
    app: String,
    title: String,
    body: String,
    /// The picture it names, as written (see [`pictures::toast_image`]).
    image: Option<String>,
}

/// One helper line: `id \t base64(app id) \t base64(toast xml)`.
fn read_line(line: &str) -> Option<Toast> {
    let mut parts = line.trim_end().split('\t');
    let _id: u64 = parts.next()?.parse().ok()?;
    let app_id = String::from_utf8_lossy(&base64(parts.next()?)?).into_owned();
    let xml = String::from_utf8_lossy(&base64(parts.next()?)?).into_owned();
    let texts = toast_texts(&xml);
    let mut lines = texts.into_iter().filter(|t| !t.trim().is_empty());
    let title = lines.next()?;
    let body = lines.collect::<Vec<_>>().join("  ");
    Some(Toast {
        app: app_name(&app_id),
        app_id,
        title,
        body,
        image: pictures::toast_image(&xml),
    })
}

/// Standard base64, padding optional; `None` for anything else.
fn base64(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() * 3 / 4);
    let (mut acc, mut bits) = (0u32, 0u32);
    for c in text.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => break,
            _ => return None,
        };
        acc = (acc << 6) | u32::from(v);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((acc >> bits) & 0xff) as u8);
        }
    }
    Some(out)
}

/// The words of every `<text>` in a toast, in order, unescaped.
fn toast_texts(xml: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = xml;
    while let Some(open) = rest.find("<text") {
        let after = &rest[open + 5..];
        // `<textX` is another element; `<text/>` and `<text .../>` are empty.
        if !after.starts_with(['>', ' ', '\t', '\r', '\n', '/']) {
            rest = after;
            continue;
        }
        let Some(end_tag) = after.find('>') else {
            break;
        };
        if after[..end_tag].ends_with('/') {
            rest = &after[end_tag + 1..];
            continue;
        }
        let inner = &after[end_tag + 1..];
        let Some(close) = inner.find("</text>") else {
            break;
        };
        out.push(unescape(&inner[..close]));
        rest = &inner[close + 7..];
    }
    out
}

fn unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let tail = &rest[amp..];
        let Some(semi) = tail.find(';').filter(|i| *i <= 10) else {
            out.push('&');
            rest = &tail[1..];
            continue;
        };
        let name = &tail[1..semi];
        let c = match name {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ => name
                .strip_prefix("#x")
                .and_then(|h| u32::from_str_radix(h, 16).ok())
                .or_else(|| name.strip_prefix('#').and_then(|d| d.parse().ok()))
                .and_then(char::from_u32),
        };
        if let Some(c) = c {
            out.push(c);
            rest = &tail[semi + 1..];
        } else {
            out.push('&');
            rest = &tail[1..];
        }
    }
    out.push_str(rest);
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A short app name from the id Windows keeps for it: `Microsoft.WindowsTerminal_8wekyb3d8bbwe!App`
/// is `WindowsTerminal`, `C:\...\chrome.exe` is `Chrome`, `com.squirrel.Discord.Discord` is
/// `Discord`.
fn app_name(id: &str) -> String {
    let id = id.split('!').next().unwrap_or(id);
    let id = id.rsplit(['\\', '/']).next().unwrap_or(id);
    let id = id
        .strip_suffix(".exe")
        .or_else(|| id.strip_suffix(".EXE"))
        .unwrap_or(id);
    let id = match id.rsplit_once('_') {
        Some((head, tail))
            if tail.len() >= 10 && tail.bytes().all(|b| b.is_ascii_alphanumeric()) =>
        {
            head
        }
        _ => id,
    };
    let name = id
        .rsplit('.')
        .find(|s| {
            !s.is_empty()
                && !s.eq_ignore_ascii_case("exe")
                && !s.bytes().all(|b| b.is_ascii_digit())
        })
        .unwrap_or(id);
    let mut chars = name.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "notices_tests.rs"]
mod tests;
