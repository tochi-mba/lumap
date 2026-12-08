//! The computer's own notifications, as they arrive, for a banner on the wall.
//!
//! Windows keeps every toast it shows in a small database in the user's profile. A helper
//! (PowerShell, reading it through the `SQLite` that ships with Windows) notes the newest one when
//! it starts and then prints each new one as a line: an id, the app, and the toast's XML, both in
//! base64. lumap reads the lines on a thread into a short log that banners read from. Nothing is
//! ever written down: the words go to the wall and nowhere else (never to the log file).
//! Other systems have no helper yet: their banners only show what [`push`] gives them.

use super::awake::System;
use std::collections::VecDeque;
use std::io::{BufRead, BufReader};
use std::process::Stdio;
use std::sync::{Mutex, OnceLock};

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
}

/// The most kept: a banner that is not shown for a while only catches up on the newest.
const KEEP: usize = 20;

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
    if let Ok(mut l) = log().lock() {
        add(&mut l, app, title, body);
    }
}

fn add(l: &mut Log, app: &str, title: &str, body: &str) {
    l.seq += 1;
    let seq = l.seq;
    l.notices.push_back(Notice {
        seq,
        app: app.trim().to_string(),
        title: title.trim().to_string(),
        body: body.trim().to_string(),
    });
    while l.notices.len() > KEEP {
        l.notices.pop_front();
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
            for line in BufReader::new(out).lines().map_while(Result::ok) {
                if let Some((app, title, body)) = read_line(&line) {
                    if let Ok(mut l) = log().lock() {
                        add(&mut l, &app, &title, &body);
                    }
                }
            }
            let _ = child.wait();
        });
    if spawned.is_err() {
        log::warn!("the notification reader has no thread: the banner shows nothing new");
    }
}

/// One helper line: `id \t base64(app id) \t base64(toast xml)` as (app, title, body).
fn read_line(line: &str) -> Option<(String, String, String)> {
    let mut parts = line.trim_end().split('\t');
    let _id: u64 = parts.next()?.parse().ok()?;
    let app = String::from_utf8_lossy(&base64(parts.next()?)?).into_owned();
    let xml = String::from_utf8_lossy(&base64(parts.next()?)?).into_owned();
    let texts = toast_texts(&xml);
    let mut lines = texts.into_iter().filter(|t| !t.trim().is_empty());
    let title = lines.next()?;
    let body = lines.collect::<Vec<_>>().join("  ");
    Some((app_name(&app), title, body))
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
        let (app, title, body) = read_line(&line).unwrap();
        assert_eq!(app, "YourPhone");
        assert_eq!(title, "Sam & Alex");
        assert_eq!(body, "Dinner at 8? See you  via Phone");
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
            add(&mut l, "App", &format!("n{i}"), "");
        }
        assert_eq!(l.notices.len(), KEEP);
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
