//! The computer's own notifications, as they arrive, for a banner on the wall.
//!
//! Windows keeps every toast it shows in a small database in the user's profile. A helper
//! (PowerShell, reading it through the `SQLite` that ships with Windows) notes the newest one when
//! it starts and then prints each new one as a line: an id, the app, and the toast's XML, both in
//! base64. lumap reads the lines on a thread into a short log that banners read from. Nothing is
//! ever written down: the words go to the wall and nowhere else (never to the log file).
//! Other systems have no helper yet: their banners only show what [`push`] gives them.
//!
//! A toast that names a picture (a message's photo) is held back until the picture is read, on
//! a thread of its own and for a few seconds at most (see [`super::notice_pictures`]), so the
//! words and the picture reach the wall together.

use super::awake::System;
pub use super::notice_pictures::Picture;
use super::notice_pictures::{self as pictures, Files};
use std::collections::VecDeque;
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::{Arc, Mutex, OnceLock};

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

#[derive(Default)]
struct Log {
    notices: VecDeque<Notice>,
    seq: u64,
    started: bool,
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
        app: app.trim().to_string(),
        title: title.trim().to_string(),
        body: body.trim().to_string(),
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
    if !l.started {
        l.started = true;
        listen();
    }
    l.notices.iter().filter(|n| n.seq > seq).cloned().collect()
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
  static byte[] Z(string s) { return Encoding.UTF8.GetBytes(s + "\0"); }
  static string B(IntPtr st, int i) {
    int n = sqlite3_column_bytes(st, i); if (n <= 0) return "";
    byte[] b = new byte[n]; Marshal.Copy(sqlite3_column_blob(st, i), b, 0, n);
    return Convert.ToBase64String(b);
  }
  public static long Poll(string path, long after, bool print) {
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
    }
    sqlite3_close(db);
    Console.Out.Flush();
    return after;
  }
}
"#;

impl System {
    /// The program that prints new notifications as lines, ending when lumap (`lumap`, its
    /// process id) does.
    fn notice_helper(self, lumap: u32) -> Option<(&'static str, Vec<String>)> {
        match self {
            Self::Windows => {
                let script = format!(
                    "Add-Type -TypeDefinition @'\n{WINDOWS_READER}\n'@\n\
                     $p = Join-Path $env:LOCALAPPDATA 'Microsoft\\Windows\\Notifications\\wpndatabase.db'\n\
                     $last = [LumapNotices]::Poll($p, 0, $false)\n\
                     while (Get-Process -Id {lumap} -ErrorAction SilentlyContinue) {{\n\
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

fn listen() {
    let Some((program, args)) = System::current().notice_helper(std::process::id()) else {
        return;
    };
    let child = super::background(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn();
    let Ok(mut child) = child else {
        log::warn!("the notification reader would not start: the banner shows nothing new");
        return;
    };
    let Some(out) = child.stdout.take() else {
        return;
    };
    let spawned = std::thread::Builder::new()
        .name("lumap-notices".into())
        .spawn(move || {
            let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
            let disk: Arc<dyn Files> = Arc::new(pictures::Disk);
            for line in BufReader::new(out).lines().map_while(Result::ok) {
                if let Some(t) = read_line(&line) {
                    let path = t
                        .image
                        .as_deref()
                        .and_then(|src| pictures::resolve(src, &t.app_id, local.as_deref()));
                    wait_then_add(disk.clone(), t.app, t.title, t.body, path);
                }
            }
            let _ = child.wait();
        });
    if spawned.is_err() {
        log::warn!("the notification reader has no thread: the banner shows nothing new");
    }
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
mod tests {
    use super::*;

    fn b64(bytes: &[u8]) -> String {
        const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = String::new();
        for chunk in bytes.chunks(3) {
            let n = chunk
                .iter()
                .enumerate()
                .fold(0u32, |n, (i, b)| n | u32::from(*b) << (16 - 8 * i));
            for i in 0..=chunk.len() {
                out.push(A[((n >> (18 - 6 * i)) & 63) as usize] as char);
            }
            for _ in chunk.len()..3 {
                out.push('=');
            }
        }
        out
    }

    fn tiny_png() -> Vec<u8> {
        let img = image::RgbaImage::from_pixel(2, 2, image::Rgba([9, 9, 9, 255]));
        let mut out = Vec::new();
        img.write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
            .unwrap();
        out
    }

    #[test]
    fn a_picture_comes_with_its_words_after_it_is_read() {
        struct One(PathBuf, Vec<u8>);
        impl Files for One {
            fn len(&self, p: &std::path::Path) -> Option<u64> {
                (p == self.0).then_some(self.1.len() as u64)
            }
            fn read(&self, p: &std::path::Path) -> Option<Vec<u8>> {
                (p == self.0).then(|| self.1.clone())
            }
        }
        let path = PathBuf::from("made-up/picture.png");
        let files: Arc<dyn Files> = Arc::new(One(path.clone(), tiny_png()));
        let (tx, rx) = std::sync::mpsc::channel();
        let tx2 = tx.clone();
        wait_then(files.clone(), Some(path), move |p| {
            let _ = tx.send(p.map(|p| p.size()));
        });
        let wait = std::time::Duration::from_secs(10);
        assert_eq!(rx.recv_timeout(wait).unwrap(), Some((2, 2)));
        wait_then(files.clone(), Some("elsewhere.png".into()), move |p| {
            let _ = tx2.send(p.map(|p| p.size()));
        });
        assert_eq!(rx.recv_timeout(wait + wait).unwrap(), None, "words alone");
        let (tx, rx) = std::sync::mpsc::channel();
        wait_then(files, None, move |p| {
            let _ = tx.send(p.is_none());
        });
        assert!(rx.try_recv().unwrap(), "no picture: at once");
    }

    #[test]
    fn a_toast_line_gives_the_app_its_title_and_the_rest() {
        let xml = "<toast launch=\"x\"><visual><binding template=\"ToastGeneric\">\
                   <text hint-maxLines=\"1\">Sam &amp; Alex</text><text>Dinner at 8?\n See you</text>\
                   <text placement=\"attribution\">via Phone</text><text/></binding></visual></toast>";
        let line = format!(
            "42\t{}\t{}",
            b64(b"Microsoft.YourPhone_8wekyb3d8bbwe!App"),
            b64(xml.as_bytes())
        );
        let t = read_line(&line).unwrap();
        assert_eq!(t.app, "YourPhone");
        assert_eq!(t.title, "Sam & Alex");
        assert_eq!(t.body, "Dinner at 8? See you  via Phone");
        assert_eq!(t.image, None);
    }

    #[test]
    fn a_toast_with_a_picture_names_its_file() {
        let xml = "<toast><visual><binding template=\"ToastGeneric\">\
                   <image placement=\"appLogoOverride\" src=\"ms-appx:///avatar.png\"/>\
                   <text>Robin</text><text>look at this</text>\
                   <image placement=\"hero\" src=\"file:///C:/Temp/made-up.gif\"/>\
                   </binding></visual></toast>";
        let line = format!(
            "43\t{}\t{}",
            b64(b"Example.Phone_abcdefghij123!App"),
            b64(xml.as_bytes())
        );
        let t = read_line(&line).unwrap();
        assert_eq!(t.app_id, "Example.Phone_abcdefghij123!App");
        assert_eq!(t.image.as_deref(), Some("file:///C:/Temp/made-up.gif"));
        assert_eq!(t.title, "Robin");
    }

    #[test]
    fn odd_lines_and_empty_toasts_are_skipped() {
        assert_eq!(read_line("not a line"), None);
        assert_eq!(read_line("7\t%%%\tAAAA"), None);
        let empty = format!(
            "7\t{}\t{}",
            b64(b"Chrome"),
            b64(b"<toast><visual/></toast>")
        );
        assert_eq!(read_line(&empty), None);
    }

    #[test]
    fn app_ids_become_short_names() {
        assert_eq!(
            app_name("Microsoft.WindowsTerminal_8wekyb3d8bbwe!App"),
            "WindowsTerminal"
        );
        assert_eq!(
            app_name("C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe"),
            "Chrome"
        );
        assert_eq!(app_name("com.squirrel.Discord.Discord"), "Discord");
        assert_eq!(app_name("Microsoft.Office.OUTLOOK.EXE.15"), "OUTLOOK");
        assert_eq!(app_name(""), "");
    }

    #[test]
    fn entities_and_spaces_are_cleaned() {
        assert_eq!(
            unescape("a &lt;b&gt; &#65;&#x42; &bogus; &"),
            "a <b> AB &bogus; &"
        );
        assert_eq!(unescape("  two\n\tlines  "), "two lines");
    }

    #[test]
    fn the_log_keeps_the_newest_and_counts_on() {
        let mut l = Log::default();
        for i in 0..(KEEP + 5) {
            let pic = super::super::notice_pictures::decode(&tiny_png());
            add(&mut l, "App", &format!("n{i}"), "", pic);
        }
        assert_eq!(l.notices.len(), KEEP);
        let with = l.notices.iter().filter(|n| n.picture.is_some()).count();
        assert_eq!(with, KEEP_PICTURES, "only the newest keep their pictures");
        assert!(l.notices.back().unwrap().picture.is_some());
        assert_eq!(l.notices.back().map(|n| n.seq), Some((KEEP + 5) as u64));
        assert_eq!(l.notices.front().map(|n| n.title.as_str()), Some("n5"));
    }

    #[test]
    fn only_windows_has_a_reader_and_it_ends_with_lumap() {
        let (program, args) = System::Windows.notice_helper(4321).unwrap();
        assert_eq!(program, "powershell");
        let script = args.last().unwrap();
        assert!(script.contains("Get-Process -Id 4321"), "{script}");
        assert!(script.contains("wpndatabase.db"));
        assert!(System::MacOs.notice_helper(1).is_none());
        assert!(System::Other.notice_helper(1).is_none());
    }
}
