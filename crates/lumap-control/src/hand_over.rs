//! A second lumap handing its show file to the lumap that is open.
//!
//! The open editor listens on a TCP port of the loopback address (`127.0.0.1`, a port the
//! system picks) and writes the port and two fresh 128-bit keys to [`FILE`] beside its
//! `lumap.lock`, readable by this user only: `0600` from the moment it exists on Unix
//! (`platform::create_owner_only`); on Windows the file takes its folder's
//! permissions, so it is private only in a folder under the user's profile, and lumap does not
//! listen from a settings folder elsewhere (a `LUMAP_CONFIG_DIR` on a shared drive, see
//! [`crate::platform::folder_is_private`]). A second start that finds the lock held reads that file, connects, and
//! talks only once the listener has said the first key: a crashed lumap's file pointing at a
//! port some other program has taken since gets nothing from it. It then sends the second key
//! and one absolute path, at most [`MAX_MESSAGE`] bytes in all. The listener drops a message
//! with the wrong key without a word, refuses any path that is not an existing file named
//! `*.lumap.toml` (a network share or a device path is refused before the file system is
//! asked about it), and hands the rest to the editor through [`Listener::drain`], which answers
//! each with [`Asked::reply`]. A web page cannot read the file, so it never has a key.
//!
//! The installer uses the same port to ask, before it replaces lumap, whether lumap may be
//! closed: it sends [`MAY_CLOSE`] where the path goes and the listener answers by itself with
//! what the editor last said ([`Listener::tell`]), so a frame that stands still still answers
//! (`installer/prepare-upgrade.ps1` is the other end). Nothing is opened or closed by asking.
//!
//! One connection is served at a time, each for at most [`READ_WAIT`] plus [`ANSWER_WAIT`];
//! the thread never touches the editor, so the frame never waits on it.

use crate::web::auth::{ct_eq, fresh_secret};
use crate::InputWake;
use std::ffi::OsStr;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, SyncSender};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// The file beside `lumap.lock` holding the port and the two keys.
pub const FILE: &str = "lumap.hand-over";

/// The only files handed over: what a double-click on a show opens.
pub const SHOW_EXTENSION: &str = ".lumap.toml";

/// The longest message a second start may send: a key, a path and two line ends.
pub const MAX_MESSAGE: u64 = 4096;

/// How long the listener waits for a connection's message before dropping it.
pub const READ_WAIT: Duration = Duration::from_secs(2);

/// How long the listener waits for the editor to take a show before giving up on it.
pub const ANSWER_WAIT: Duration = Duration::from_secs(5);

/// How long a second start waits for the whole hand-over before saying lumap is open already.
pub const SEND_WAIT: Duration = Duration::from_secs(8);

/// The listener's first words, before its key.
const GREETING: &str = "lumap-hand-over-1";

/// What the installer sends in place of a path, to ask whether lumap may be closed. A lumap from
/// before this question refuses it like any text that is not a show's path. The answer is the
/// word of [`Answer::ShowRunning`] while closing would end a show, [`QUIET`] when it would not,
/// and the word of [`Answer::Busy`] while lumap is still starting and cannot say.
pub const MAY_CLOSE: &str = "may-lumap-close";

/// The answer to [`MAY_CLOSE`] when nothing is live.
pub const QUIET: &str = "quiet";

/// What the editor last said about being live, or nothing until its first frame.
type Live = Arc<Mutex<Option<bool>>>;

/// The word [`MAY_CLOSE`] is answered with.
fn may_close(live: &Live) -> &'static str {
    match *live.lock().unwrap_or_else(PoisonError::into_inner) {
        Some(true) => Answer::ShowRunning.word(),
        Some(false) => QUIET,
        None => Answer::Busy.word(),
    }
}

/// What the open lumap did with a show handed to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    /// It is opening the show (asking about unsaved work first, as Menu > Open does).
    Opened,
    /// A show is running or a projector window is open, so it opened nothing.
    ShowRunning,
    /// The path was not an existing show file.
    Refused,
    /// The open lumap is waiting for an answer to a question in its window (unsaved changes,
    /// say), so it opened nothing rather than answer that question for the person.
    Busy,
}

impl Answer {
    fn word(self) -> &'static str {
        match self {
            Self::Opened => "opened",
            Self::ShowRunning => "show-running",
            Self::Refused => "refused",
            Self::Busy => "busy",
        }
    }

    fn from_word(word: &str) -> Option<Self> {
        [Self::Opened, Self::ShowRunning, Self::Refused, Self::Busy]
            .into_iter()
            .find(|a| a.word() == word)
    }
}

/// A show handed over, waiting for the editor's answer.
#[derive(Debug)]
pub struct Asked {
    /// The show file: absolute, existing, named `*.lumap.toml`.
    pub path: PathBuf,
    reply: SyncSender<Answer>,
}

impl Asked {
    /// Tells the second start what became of its show.
    pub fn reply(self, answer: Answer) {
        let _ = self.reply.send(answer);
    }
}

struct Keys {
    server: String,
    client: String,
}

/// The open editor's end: a thread on a loopback port. Dropping it stops the thread and takes
/// its file away (unless a later lumap has written its own since).
#[derive(Debug)]
pub struct Listener {
    /// Wakes the editor when a show has been handed over, however still the scene is.
    pub wake: InputWake,
    rx: Receiver<Asked>,
    addr: SocketAddr,
    file: PathBuf,
    written: String,
    live: Live,
    stop: Arc<AtomicBool>,
}

impl Listener {
    /// Listens on a free loopback port and writes [`FILE`] into `dir`. When it cannot, it takes
    /// away any [`FILE`] already there (see [`forget`]).
    ///
    /// # Errors
    ///
    /// When the port cannot be had, the file cannot be written or the thread cannot start.
    pub fn start(dir: &Path) -> std::io::Result<Self> {
        let started = Self::start_in(dir);
        if started.is_err() {
            forget(dir);
        }
        started
    }

    fn start_in(dir: &Path) -> std::io::Result<Self> {
        let socket = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let addr = socket.local_addr()?;
        let keys = Keys {
            server: fresh_secret(),
            client: fresh_secret(),
        };
        let written = format!("{} {} {}\n", addr.port(), keys.server, keys.client);
        let file = dir.join(FILE);
        write_private(dir, &file, &written)?;
        let (tx, rx) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let wake = InputWake::default();
        let live = Live::default();
        let thread_live = Arc::clone(&live);
        let (thread_stop, thread_wake) = (Arc::clone(&stop), wake.clone());
        std::thread::Builder::new()
            .name("hand-over".into())
            .spawn(move || {
                serve(
                    &socket,
                    &keys,
                    &tx,
                    &thread_wake,
                    &thread_live,
                    &thread_stop,
                );
            })?;
        Ok(Self {
            wake,
            rx,
            addr,
            file,
            written,
            live,
            stop,
        })
    }

    /// The shows handed over since the last call; call once per frame.
    pub fn drain(&self) -> Vec<Asked> {
        self.rx.try_iter().collect()
    }

    /// Says whether closing lumap now would end a show; call once per frame. The installer is
    /// answered with it (see [`MAY_CLOSE`]).
    pub fn tell(&self, live: bool) {
        *self.live.lock().unwrap_or_else(PoisonError::into_inner) = Some(live);
    }

    /// Where it listens.
    #[must_use]
    pub fn addr(&self) -> SocketAddr {
        self.addr
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        // Wakes the thread from `accept`, so it sees the stop.
        let _ = TcpStream::connect_timeout(&self.addr, Duration::from_millis(200));
        if std::fs::read_to_string(&self.file).is_ok_and(|now| now == self.written) {
            let _ = std::fs::remove_file(&self.file);
        }
    }
}

/// Takes away the [`FILE`] in `dir`: one left by a lumap that crashed must not outlive a lumap
/// that holds the lock but does not listen, or a second start would talk to whatever has its
/// port now (and get nothing, see the module's notes, but wait for it).
pub fn forget(dir: &Path) {
    match std::fs::remove_file(dir.join(FILE)) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            log::warn!("could not take away the old {FILE}: {e}");
        }
        _ => {}
    }
}

/// Writes `text` to `path` through a file of its own in `dir`, owner-only from the moment it
/// exists.
fn write_private(dir: &Path, path: &Path, text: &str) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let tmp = dir.join(format!(".{FILE}.{}.tmp", std::process::id()));
    let mut f = crate::platform::create_owner_only(&tmp)?;
    if let Err(e) = f.write_all(text.as_bytes()).and_then(|()| f.sync_all()) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    drop(f);
    if std::fs::rename(&tmp, path).is_err() {
        let _ = std::fs::remove_file(path);
        if let Err(e) = std::fs::rename(&tmp, path) {
            let _ = std::fs::remove_file(&tmp);
            return Err(e);
        }
    }
    Ok(())
}

fn serve(
    socket: &TcpListener,
    keys: &Keys,
    tx: &Sender<Asked>,
    wake: &InputWake,
    live: &Live,
    stop: &AtomicBool,
) {
    for stream in socket.incoming() {
        if stop.load(Ordering::SeqCst) {
            return;
        }
        let Ok(stream) = stream else {
            // An error that lasts (no handles left, say) must not spin this thread.
            std::thread::sleep(Duration::from_millis(100));
            continue;
        };
        if let Err(why) = serve_one(&stream, keys, tx, wake, live) {
            log::info!("a show handed over was not opened: {why}");
        }
    }
}

fn serve_one(
    stream: &TcpStream,
    keys: &Keys,
    tx: &Sender<Asked>,
    wake: &InputWake,
    live: &Live,
) -> Result<(), String> {
    let io = |e: std::io::Error| e.to_string();
    stream.set_read_timeout(Some(READ_WAIT)).map_err(io)?;
    stream.set_write_timeout(Some(READ_WAIT)).map_err(io)?;
    let mut out = stream;
    out.write_all(format!("{GREETING} {}\n", keys.server).as_bytes())
        .map_err(io)?;
    let message = read_lines(stream, 2, MAX_MESSAGE)?;
    let mut lines = message.lines();
    let key = lines.next().unwrap_or_default();
    if !ct_eq(key.as_bytes(), keys.client.as_bytes()) {
        return Err("the key was wrong".into());
    }
    let asked = lines.next().unwrap_or_default();
    if asked == MAY_CLOSE {
        return out
            .write_all(format!("{}\n", may_close(live)).as_bytes())
            .map_err(io);
    }
    let path = match show_path(asked) {
        Ok(path) => path,
        Err(why) => {
            let _ = out.write_all(format!("{}\n", Answer::Refused.word()).as_bytes());
            return Err(why.into());
        }
    };
    let (reply, answer) = mpsc::sync_channel(1);
    tx.send(Asked { path, reply })
        .map_err(|_| "the editor has ended".to_string())?;
    wake.notify();
    let answer = answer
        .recv_timeout(ANSWER_WAIT)
        .map_err(|_| "the editor did not take it in time".to_string())?;
    out.write_all(format!("{}\n", answer.word()).as_bytes())
        .map_err(io)
}

/// `text` as a show file that may be opened: an absolute path, no control characters, not a
/// network share or device path (checked on the text before the file system is asked, see
/// [`SHARE_OR_DEVICE`]), named `*.lumap.toml` (any case) and an existing file.
///
/// # Errors
///
/// A sentence saying which of those it is not.
pub fn show_path(text: &str) -> Result<PathBuf, &'static str> {
    if text.is_empty() || text.chars().any(char::is_control) {
        return Err("the path was empty or not plain text");
    }
    if names_a_share_or_device(text) {
        return Err(SHARE_OR_DEVICE);
    }
    let path = PathBuf::from(text);
    if !path.is_absolute() {
        return Err("the path was not absolute");
    }
    let named = path
        .file_name()
        .and_then(OsStr::to_str)
        .is_some_and(|n| n.to_ascii_lowercase().ends_with(SHOW_EXTENSION));
    if !named {
        return Err("the file is not a show (*.lumap.toml)");
    }
    if !path.is_file() {
        return Err("there is no such file");
    }
    Ok(path)
}

/// Why a path starting with two separators is refused.
pub const SHARE_OR_DEVICE: &str = "the path names a network share or a device";

/// True for a path starting with two separators, `\\` or `//` in any mix: a network share
/// (`\\server\share`), which on Windows would make even asking whether the file exists reach
/// out to that host, and the `\\?\` and `\\.\` device forms. A plain look at the text, the
/// same on every system (on Unix `//` means `/`, and refusing it costs nothing). A mapped drive
/// letter (`Z:\`) cannot be told from a local disk by its text, so it is accepted: it is a
/// share the person mapped themselves.
fn names_a_share_or_device(text: &str) -> bool {
    text.as_bytes()
        .get(..2)
        .is_some_and(|two| two.iter().all(|&c| c == b'\\' || c == b'/'))
}

/// Reads `count` lines of at most `max` bytes in all, or says why it could not.
fn read_lines(stream: &TcpStream, count: usize, max: u64) -> Result<String, String> {
    let mut reader = BufReader::new(stream.take(max));
    let mut buf = Vec::new();
    for _ in 0..count {
        let n = reader
            .read_until(b'\n', &mut buf)
            .map_err(|e| e.to_string())?;
        if n == 0 || buf.last() != Some(&b'\n') {
            return Err("the message was cut short or too long".into());
        }
    }
    String::from_utf8(buf).map_err(|_| "the message was not text".into())
}

/// Hands `show` (an absolute path) to the lumap whose [`FILE`] is in `dir`, waiting at most
/// `within` for its answer.
///
/// # Errors
///
/// A sentence for the log when there is no file, nothing answers, what answers is not that
/// lumap, or the answer does not come in time: the caller then says lumap is open already.
pub fn hand(dir: &Path, show: &Path, within: Duration) -> Result<Answer, String> {
    let until = Instant::now() + within;
    let left = || {
        until
            .saturating_duration_since(Instant::now())
            .max(Duration::from_millis(1))
    };
    let io = |e: std::io::Error| e.to_string();
    let text = std::fs::read_to_string(dir.join(FILE)).map_err(io)?;
    let mut parts = text.split_whitespace();
    let (Some(port), Some(server), Some(client)) = (parts.next(), parts.next(), parts.next())
    else {
        return Err(format!("{FILE} is not what lumap writes"));
    };
    let port: u16 = port.parse().map_err(|_| format!("{FILE} names no port"))?;
    let path = show
        .to_str()
        .filter(|p| !p.chars().any(char::is_control))
        .ok_or("the show's path is not plain text")?;
    let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let stream = TcpStream::connect_timeout(&addr, left()).map_err(io)?;
    stream.set_read_timeout(Some(left())).map_err(io)?;
    stream.set_write_timeout(Some(left())).map_err(io)?;
    let greeting = read_lines(&stream, 1, 256)?;
    if !ct_eq(
        greeting.as_bytes(),
        format!("{GREETING} {server}\n").as_bytes(),
    ) {
        return Err(format!(
            "what listens on port {port} is not the lumap that is open"
        ));
    }
    let mut out = &stream;
    out.write_all(format!("{client}\n{path}\n").as_bytes())
        .map_err(io)?;
    stream.set_read_timeout(Some(left())).map_err(io)?;
    let answer = read_lines(&stream, 1, 64)?;
    Answer::from_word(answer.trim_end()).ok_or_else(|| "the answer made no sense".into())
}

#[cfg(test)]
#[path = "hand_over_tests.rs"]
mod tests;
