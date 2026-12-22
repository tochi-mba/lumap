//! "Save a report": one folder with a run's two log files, the verdict on it and the settings,
//! with whatever names the person or lets someone in taken out. Nothing is sent anywhere: the
//! folder is on this computer, for the person to send or not.
//!
//! Taken out: every folder of an absolute path, which is cut to its file name (a show at
//! `D:\Clients\<person>\x.lumap.toml` is `x.lumap.toml`; drive paths, UNC paths, the home
//! folder and `/home`, `/Users`, `/Volumes`, `/media`, `/mnt`, `/run/media`, `/var/home` paths,
//! in text and as JSON writes them), the home folder and any user folder wherever else it
//! appears (`\Users\<name>` becomes `\Users\(user)`, in any case), what follows `token=`, `key=`, `password=` and
//! `secret=` and the value of a JSON field whose name ends in one of those words, and the
//! names of sound and film files (a song's title is nobody's business). From the settings: every key that
//! holds a token, a key, a secret or a password, the lists of recent shows and cameras, and
//! last night's show. The remote's tokens and its `remote-key.pem` live in files of their own
//! and are never read here.

use super::read;
use super::runs::{self, Run};
use super::stitch;
use super::why;
use std::path::{Path, PathBuf};

/// What stands where a user's folder name was.
const USER: &str = "(user)";
/// What stands where a secret was.
const HIDDEN: &str = "(hidden)";
/// What stands where a sound or film file's name was.
const MEDIA: &str = "(media)";
/// What comes before a user's folder name in a path, in text and in JSON (where a backslash
/// is written twice).
const USER_DIRS: [&str; 5] = [
    "\\\\Users\\\\",
    "\\Users\\",
    "/Users/",
    "/home/",
    "\\\\home\\\\",
];
/// What comes before a secret.
const SECRETS: [&str; 5] = ["token=", "key=", "password=", "secret=", "token: "];
/// A JSON field whose name ends in one of these holds a secret: `"token":"..."`,
/// `"api_key": "..."`.
const SECRET_FIELDS: [&str; 4] = ["token", "key", "password", "secret"];
/// Folders under which an absolute path on a Mac or Linux begins (any case).
const UNIX_ROOTS: [&str; 7] = [
    "/home/",
    "/users/",
    "/volumes/",
    "/media/",
    "/mnt/",
    // Where some Linuxes put a person's sticks and their home.
    "/run/media/",
    "/var/home/",
];
/// What stands where a path that ends in a folder was.
const FOLDER: &str = "(folder)";
/// File endings of sound and film.
const MEDIA_ENDINGS: [&str; 12] = [
    ".mp3", ".wav", ".flac", ".m4a", ".ogg", ".aac", ".opus", ".mp4", ".mov", ".mkv", ".webm",
    ".avi",
];
/// Settings that are left out whole, besides every key that sounds like a secret.
const LEFT_OUT: [&str; 6] = [
    "recent",
    "last_setlist",
    "last_night",
    "record_cameras",
    "record_folder",
    "remote_host",
];
/// A settings key with one of these in its name holds a secret.
const SECRET_KEYS: [&str; 5] = ["token", "key", "secret", "password", "pass"];

/// Whose computer this is, for taking them out of the report.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Who {
    /// The home folder, as the system writes it.
    pub home: Option<String>,
}

impl Who {
    /// The person at this computer.
    pub fn here() -> Self {
        Self {
            home: dirs::home_dir().map(|h| h.display().to_string()),
        }
    }
}

fn is_name_end(c: char) -> bool {
    c == '\\' || c == '/' || c == '"' || c == '\'' || c.is_whitespace()
}

/// Every place `needle` (ASCII, any case) is in `text`, without overlaps, first to last. ASCII
/// lower case keeps every byte where it was, so the places hold in `text`.
fn places_any_case(text: &str, needle: &str) -> Vec<usize> {
    let lower = text.to_ascii_lowercase();
    let needle = needle.to_ascii_lowercase();
    lower.match_indices(&needle).map(|(at, _)| at).collect()
}

/// Replaces every `folder` (any ASCII case) with `to`, but not where its name goes on: the
/// folder `/home/ada` is not the start of `/home/adam`, nor `C:\Users\ada` of
/// `C:\Users\ada.OFFICE`.
fn replace_folder(text: &str, folder: &str, to: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    for place in places_any_case(text, folder) {
        let end = place + folder.len();
        let after = &text[end..];
        let after = after.strip_prefix('.').unwrap_or(after);
        if after.starts_with(|c: char| c.is_alphanumeric() || c == '-' || c == '_') {
            continue;
        }
        out.push_str(&text[at..place]);
        out.push_str(to);
        at = end;
    }
    out.push_str(&text[at..]);
    out
}

/// Replaces what follows each `before` (any ASCII case) up to the next char `ends` says
/// ends it.
fn replace_after(text: &str, before: &str, with: &str, ends: impl Fn(char) -> bool) -> String {
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    for place in places_any_case(text, before) {
        let after = place + before.len();
        if place < at {
            continue;
        }
        out.push_str(&text[at..after]);
        let tail = &text[after..];
        let end = tail.find(&ends).unwrap_or(tail.len());
        if end > 0 {
            out.push_str(with);
        }
        at = after + end;
    }
    out.push_str(&text[at..]);
    out
}

/// Replaces the name of every sound or film file (back to the path separator or quote before
/// it, or to the space before it when there is none on its line).
fn hide_media(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for (i, line) in text.split('\n').enumerate() {
        if i > 0 {
            out.push('\n');
        }
        let lower = line.to_ascii_lowercase();
        let mut cuts: Vec<(usize, usize)> = Vec::new();
        for ending in MEDIA_ENDINGS {
            let mut from = 0;
            while let Some(found) = lower[from..].find(ending) {
                let dot = from + found;
                from = dot + ending.len();
                // `.mp4` inside `.mp4a` is not a file ending.
                if lower[from..]
                    .chars()
                    .next()
                    .is_some_and(|c| c.is_ascii_alphanumeric())
                {
                    continue;
                }
                let head = &line[..dot];
                let start = head
                    .rfind(['/', '\\', '"', '\''])
                    .or_else(|| head.rfind(char::is_whitespace))
                    .map_or(0, |at| at + 1);
                if start < dot {
                    cuts.push((start, dot));
                }
            }
        }
        cuts.sort_unstable();
        let mut at = 0;
        for (start, dot) in cuts {
            if start < at {
                continue;
            }
            out.push_str(&line[at..start]);
            out.push_str(MEDIA);
            at = dot;
        }
        out.push_str(&line[at..]);
    }
    out
}

/// Hides the value of every JSON field whose name ends in one of [`SECRET_FIELDS`]:
/// `"remote_token": "abc"` becomes `"remote_token": "(hidden)"`.
fn hide_secret_fields(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let lower = text.to_ascii_lowercase();
    let mut at = 0;
    let mut from = 0;
    while let Some(found) = lower[from..].find("\":") {
        let colon = from + found + 1;
        from = colon + 1;
        let name = &lower[..colon - 1];
        if !SECRET_FIELDS.iter().any(|f| name.ends_with(f)) {
            continue;
        }
        // The value: a string after the colon (spaces allowed), up to its closing quote.
        let after = &text[colon + 1..];
        let spaces = after.len() - after.trim_start().len();
        if !after[spaces..].starts_with('"') {
            continue;
        }
        let open = colon + 1 + spaces + 1;
        let mut close = None;
        let mut escaped = false;
        for (i, c) in text[open..].char_indices() {
            match c {
                _ if escaped => escaped = false,
                '\\' => escaped = true,
                '"' => {
                    close = Some(open + i);
                    break;
                }
                _ => {}
            }
        }
        let Some(close) = close else {
            continue;
        };
        if close > open {
            out.push_str(&text[at..open]);
            out.push_str(HIDDEN);
            at = close;
        }
        from = close + 1;
    }
    out.push_str(&text[at..]);
    out
}

/// Whether an absolute path may begin after `before` (the char before it, none at the start):
/// not in the middle of a word or of a longer path or address.
fn path_may_start_after(before: Option<char>) -> bool {
    before.is_none_or(|c| c.is_whitespace() || "\"'=([{<,;".contains(c))
}

/// The separator of the absolute path that begins at `at` in `text`, if one does.
fn path_at(text: &str, at: usize) -> Option<char> {
    if !path_may_start_after(text[..at].chars().next_back()) {
        return None;
    }
    let rest = &text[at..];
    let b = rest.as_bytes();
    let lower = |n: usize| rest.get(..n).map(str::to_ascii_lowercase);
    match b {
        // `D:\`, `D:/`, and `D:\\` as JSON writes it.
        [d, b':', s @ (b'\\' | b'/'), ..] if d.is_ascii_alphabetic() => Some(char::from(*s)),
        // `\\server\share`, in text and as JSON writes it, and `\\?\C:\` as Windows gives a
        // path it was asked to make whole.
        [b'\\', b'\\', ..] => {
            let name = rest.trim_start_matches('\\');
            name.starts_with(|c: char| c.is_alphanumeric() || c == '?')
                .then_some('\\')
        }
        // The home folder, once it is `~`.
        [b'~', s @ (b'\\' | b'/'), ..] => Some(char::from(*s)),
        [b'/', ..] => UNIX_ROOTS
            .iter()
            .any(|root| lower(root.len()).is_some_and(|l| l == *root))
            .then_some('/'),
        _ => None,
    }
}

/// Where the path that begins at `start` in `line` can end at the latest: the end of the line,
/// a quote, a colon with a space after it (`x.toml: not found`), the next path (also one in
/// brackets or single quotes), or (in a JSON line, where a backslash is written twice) an escape
/// such as `\n` or `\"`.
fn path_end(line: &str, start: usize, json: bool) -> usize {
    let b = line.as_bytes();
    // Past the path's own beginning: `D:\`, `~/`, `/`, or the backslashes of `\\server`.
    let mut p = start + 1;
    while p < b.len() && b[p] == b'\\' && b[start] == b'\\' {
        p += 1;
    }
    while p < b.len() {
        if line.is_char_boundary(p) && path_at(line, p).is_some() {
            return p;
        }
        match b[p] {
            b'\\' if json => {
                let run = b[p..].iter().take_while(|&&c| c == b'\\').count();
                if run % 2 == 1 {
                    return p + run - 1;
                }
                p += run;
            }
            b'"' | b'\t' | b'\r' | b'<' | b'>' | b'|' => return p,
            b':' if b.get(p + 1).is_none_or(|c| c.is_ascii_whitespace()) => return p,
            _ => p += 1,
        }
    }
    b.len()
}

/// Cuts every absolute path in one line down to its file name: what follows its last
/// separator, up to the first space after it (a path's folders may hold spaces, the words
/// after it are kept). `json` says the line is JSON. A path that begins with one of `inside`
/// (folders, each with its last separator) loses only that and keeps the rest.
pub(super) fn file_names_in_line(line: &str, json: bool, inside: &[String]) -> String {
    let mut out = String::with_capacity(line.len());
    let mut at = 0;
    let mut scan = 0;
    while scan < line.len() {
        let Some(sep) = path_at(line, scan) else {
            scan += line[scan..].chars().next().map_or(1, char::len_utf8);
            continue;
        };
        let begins = |folder: &&String| {
            line[scan..]
                .get(..folder.len())
                .is_some_and(|start| start.eq_ignore_ascii_case(folder))
        };
        if let Some(folder) = inside.iter().find(begins) {
            out.push_str(&line[at..scan]);
            scan += folder.len();
            at = scan;
            continue;
        }
        let end = path_end(line, scan, json);
        let last = line[scan..end].rfind(sep).map_or(scan, |s| scan + s);
        let name_end = line[last + 1..end]
            .find(char::is_whitespace)
            .map_or(end, |n| last + 1 + n);
        out.push_str(&line[at..scan]);
        // A path whose slashes lean both ways (`D:\Clients/Jane/x.png`).
        let name = super::file_name_of(&line[last + 1..name_end]);
        out.push_str(if name.is_empty() { FOLDER } else { name });
        at = name_end;
        scan = name_end.max(scan + 1);
    }
    out.push_str(&line[at..]);
    out
}

/// Cuts every absolute path in `text` down to its file name, line by line.
fn only_file_names(text: &str) -> String {
    text.split('\n')
        .map(|line| file_names_in_line(line, line.trim_start().starts_with('{'), &[]))
        .collect::<Vec<_>>()
        .join("\n")
}

/// `text` with the home folder written as `~`, in each way it can be written.
pub(super) fn without_home(text: &str, who: &Who) -> String {
    let mut out = text.to_string();
    if let Some(home) = who.home.as_deref().filter(|h| h.len() >= 4) {
        for form in [
            home.replace('\\', "\\\\"),
            home.to_string(),
            home.replace('\\', "/"),
        ] {
            out = replace_folder(&out, &form, "~");
        }
    }
    out
}

/// `text` as it may leave this computer.
pub fn scrub(text: &str, who: &Who) -> String {
    let mut out = without_home(text, who);
    for before in USER_DIRS {
        out = replace_after(&out, before, USER, is_name_end);
    }
    for before in SECRETS {
        out = replace_after(&out, before, HIDDEN, |c| {
            !(c.is_ascii_alphanumeric() || "-_.~+/=".contains(c))
        });
    }
    out = hide_secret_fields(&out);
    // Media names first: a song's file name may hold spaces, which end a path's file name.
    out = hide_media(&out);
    only_file_names(&out)
}

fn without_secret_keys(table: &mut toml::Table) {
    table.retain(|key, _| {
        let key = key.to_ascii_lowercase();
        !LEFT_OUT.contains(&key.as_str()) && !SECRET_KEYS.iter().any(|s| key.contains(s))
    });
    for (_, value) in table.iter_mut() {
        match value {
            toml::Value::Table(inner) => without_secret_keys(inner),
            toml::Value::Array(items) => {
                for item in items {
                    if let toml::Value::Table(inner) = item {
                        without_secret_keys(inner);
                    }
                }
            }
            _ => {}
        }
    }
}

/// The settings file's text with its secrets and its lists of files and cameras left out;
/// `None` when it cannot be read as settings (it is then left out whole).
pub fn settings_without_secrets(text: &str, who: &Who) -> Option<String> {
    let mut table: toml::Table = text.parse().ok()?;
    without_secret_keys(&mut table);
    Some(scrub(&toml::to_string(&table).ok()?, who))
}

/// Writes the report on `run` into a new folder under `out` and returns the folder.
/// `settings` is the settings file's text, when there is one.
pub fn save(out: &Path, run: &Run, settings: Option<&str>, who: &Who) -> Result<PathBuf, String> {
    let folder = out.join(format!("lumap-report-{}", run.id));
    let write = |name: &str, text: &str| {
        std::fs::write(folder.join(name), text)
            .map_err(|e| format!("cannot write {name} in {}: {e}", folder.display()))
    };
    std::fs::create_dir_all(&folder)
        .map_err(|e| format!("cannot make {}: {e}", folder.display()))?;
    // Head and newest parts as one file each, with the middle that was dropped said.
    let json = stitch::json_of(run)
        .and_then(Result::ok)
        .map(|text| scrub(&text, who));
    if let Some(text) = stitch::text_of(run).map(|text| scrub(&text, who)) {
        write(&format!("lumap-{}.log", run.id), &text)?;
    }
    if let Some(json) = &json {
        write(&format!("lumap-{}.jsonl", run.id), json)?;
        // Read from what was written, so the verdict holds nothing the files do not.
        let verdict = why::verdict(&run.id, json, read::alive(run));
        write("verdict.txt", &verdict.text())?;
        let as_json = serde_json::to_string_pretty(&verdict).map_err(|e| e.to_string())?;
        write("verdict.json", &as_json)?;
    }
    if let Some(settings) = settings.and_then(|s| settings_without_secrets(s, who)) {
        write("settings.toml", &settings)?;
    }
    write(
        "READ-ME.txt",
        "A report on one run of lumap, saved on this computer. Nothing was sent anywhere.\n\n\
         lumap-<run>.log: the run's log, as text\n\
         lumap-<run>.jsonl: the same events, one JSON object a line\n\
         verdict.txt: how the run ended and why, as far as the log shows\n\
         verdict.json: the same, for a program\n\
         settings.toml: lumap's settings\n\n\
         Taken out before saving: every folder of a path (only file names are kept), your\n\
         user folder's name, tokens, keys and passwords, the names of sound and film files,\n\
         the lists of recent shows and cameras.\n\
         Read the files before you send them: a show's own names (surfaces, sources, cues)\n\
         are still in them.\n",
    )?;
    log::info!(
        event = lumap_core::flight::REPORT_SAVED,
        reported_run = run.id.as_str();
        "saved a report on the run {}",
        run.id
    );
    Ok(folder)
}

/// Where reports go when nobody says: a `reports` folder beside the log folder.
pub fn default_folder(logs: &Path) -> PathBuf {
    logs.parent().unwrap_or(logs).join("reports")
}

/// Saves a report on the run `asked` for (see [`read::pick`]) from the logs in `logs`.
pub fn save_from(
    logs: &Path,
    out: &Path,
    own: Option<&str>,
    asked: Option<&str>,
    settings: Option<&str>,
    who: &Who,
) -> Result<PathBuf, String> {
    let runs = runs::list(logs);
    save(out, read::pick(&runs, own, asked)?, settings, who)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logging::why_tests::{line, show};
    use lumap_core::flight;
    use serde_json::json;

    fn ada() -> Who {
        Who {
            home: Some(r"C:\Users\lovelace".into()),
        }
    }

    #[test]
    fn paths_tokens_and_media_names_are_taken_out_of_text() {
        let who = ada();
        assert_eq!(
            scrub(r"opened C:\Users\lovelace\Shows\friday.lumap.toml", &who),
            r"opened friday.lumap.toml"
        );
        // Another user's folder, a Mac's and a Linux one, and a path as JSON writes it.
        assert_eq!(
            scrub(
                r"D:\Users\grace\a.toml /Users/alan/b.toml /home/linus/c.toml",
                &who
            ),
            r"a.toml b.toml c.toml"
        );
        assert_eq!(
            scrub(
                r#"{"msg":"saved C:\\Users\\lovelace\\Shows\\x.toml","path":"E:\\Users\\bob\\y"}"#,
                &who
            ),
            r#"{"msg":"saved x.toml","path":"y"}"#
        );
        assert_eq!(
            scrub(
                "GET /remote?token=abc123XYZ&x=1 password=hunter2 key=",
                &who
            ),
            "GET /remote?token=(hidden)&x=1 password=(hidden) key="
        );
        assert_eq!(
            scrub(
                r#"playing "My Secret Song.mp3" then /music/Other Tune.FLAC, not a.mp3x"#,
                &who
            ),
            r#"playing "(media).mp3" then /music/(media).FLAC, not a.mp3x"#
        );
        assert_eq!(
            scrub("two\nlines stay two", &Who::default()),
            "two\nlines stay two"
        );
    }

    #[test]
    fn a_user_folder_is_found_in_any_case_and_where_no_path_begins() {
        let who = ada();
        assert_eq!(scrub(r"cwd=C:\USERS\LOVELACE", &who), "cwd=~");
        assert_eq!(
            scrub(r#"{"home":"c:\\users\\Lovelace"}"#, &who),
            r#"{"home":"~"}"#
        );
        assert_eq!(
            scrub(r"profile@d:\USERS\grace and /USERS/alan", &Who::default()),
            r"profile@d:\USERS\(user) and (user)"
        );
    }

    #[test]
    fn json_fields_that_hold_a_secret_lose_their_value() {
        assert_eq!(
            scrub(
                r#"{"token":"abc","api_key": "sk-1","Remote_Token":"t\"x","monkey":"","n":1}"#,
                &Who::default()
            ),
            r#"{"token":"(hidden)","api_key": "(hidden)","Remote_Token":"(hidden)","monkey":"","n":1}"#
        );
    }

    #[test]
    fn every_absolute_path_is_cut_to_its_file_name() {
        let none = Who::default();
        let cases = [
            (
                r"opened D:\Clients\Jane Doe\friday.lumap.toml for the show",
                r"opened friday.lumap.toml for the show",
            ),
            (r"\\nas\shows\Jane\x.lumap.toml", r"x.lumap.toml"),
            (r"open /Users/jane/Shows/x.toml now", r"open x.toml now"),
            (r"/Volumes/Jane SSD/clip.mp4", r"(media).mp4"),
            (r"file=/mnt/jane/a.png", r"file=a.png"),
            (r"/run/media/jane/STICK/a.png", r"a.png"),
            (r"\\?\D:\Clients\Jane\a.png: denied", r"a.png: denied"),
            (r"\\?\UNC\nas\Jane\a.png", r"a.png"),
            (r"D:\Clients/Jane/a.png", r"a.png"),
            // Both names stay when the second path is in quotes or brackets.
            (
                r"copied 'D:\a\x.png' to 'E:\b\y.png'",
                r"copied 'x.png' to 'y.png'",
            ),
            (r"é D:\é\x.png (E:\b\y.png)", r"é x.png (y.png)"),
            (r"copied D:\a\x.png to E:/b/y.png", r"copied x.png to y.png"),
            (r"in D:\Clients\Jane\ now", r"in (folder) now"),
            // What an error says after the path stays, whatever slashes it holds.
            (
                r"cannot read /home/jane/x.toml: neither a show and/or a room",
                r"cannot read x.toml: neither a show and/or a room",
            ),
            // Not paths: a relative one, an address, a time, a ratio.
            (
                r"shows\x.toml http://10.0.0.5:8080/remote/x 03:20:08 1/2",
                r"shows\x.toml http://10.0.0.5:8080/remote/x 03:20:08 1/2",
            ),
        ];
        for (text, kept) in cases {
            assert_eq!(scrub(text, &none), kept, "{text}");
        }
        // As JSON writes them: doubled backslashes, escapes that end a path, escaped quotes.
        let json = r#"{"msg":"panicked at D:\\Clients\\Jane\\src\\x.rs:9:5\nstack","path":"\\\\nas\\shows\\Jane\\x.lumap.toml","q":"opened \"C:/Clients/Jane/y.toml\"","end":"D:\\Jane\\"}"#;
        let scrubbed = scrub(json, &none);
        assert_eq!(
            scrubbed,
            r#"{"msg":"panicked at x.rs:9:5\nstack","path":"x.lumap.toml","q":"opened \"y.toml\"","end":"(folder)"}"#
        );
        assert!(serde_json::from_str::<serde_json::Value>(&scrubbed).is_ok());
        assert_eq!(
            scrub("two\nD:\\a\\b.toml\nlines", &none),
            "two\nb.toml\nlines"
        );
    }

    #[test]
    fn settings_lose_their_secrets_and_their_lists_of_files() {
        let settings = r#"
osc_port = 9000
remote_token = "s3cret-remote"
recent = ['C:\Users\lovelace\Shows\friday.lumap.toml']
record_cameras = ["Ada's phone"]
ffmpeg_path = 'C:\Users\lovelace\tools\ffmpeg.exe'

[assistant]
enabled = true
api_key = "sk-ant-verysecret"

[[pads]]
name = "pad"
pairing_secret = "zzz"
"#;
        let kept = settings_without_secrets(settings, &ada()).unwrap_or_default();
        assert!(kept.contains("osc_port = 9000"), "{kept}");
        assert!(kept.contains("enabled = true"), "{kept}");
        assert!(kept.contains("ffmpeg.exe"), "{kept}");
        for gone in [
            "s3cret", "sk-ant", "zzz", "lovelace", "Ada", "friday", "recent", "api_key",
        ] {
            assert!(!kept.contains(gone), "{gone} is still in:\n{kept}");
        }
        assert_eq!(settings_without_secrets("not = [toml", &ada()), None);
    }

    #[test]
    fn a_saved_report_has_the_run_the_verdict_and_no_name_or_token() {
        let (Ok(logs), Ok(out)) = (tempfile::tempdir(), tempfile::tempdir()) else {
            panic!("tempdir");
        };
        let id = "20261220-032000-4711";
        let mut lines = show(8);
        lines.push(line(
            8_200,
            "WARN",
            flight::SOURCE_FAILED,
            r"cannot open C:\Users\lovelace\Music\My Secret Song.mp3",
            &json!({"source": "song", "url": "http://10.0.0.5:8080/?token=abc123XYZ"}),
        ));
        std::fs::write(runs::path(logs.path(), id, "jsonl"), lines.join("\n")).unwrap_or_default();
        std::fs::write(
            runs::path(logs.path(), id, "log"),
            r"03:20:08 WARN cannot open C:\Users\lovelace\Music\My Secret Song.mp3 token=abc123XYZ",
        )
        .unwrap_or_default();
        let settings = "remote_token = \"s3cret-remote\"\nosc_port = 9000\n";
        let folder = save_from(logs.path(), out.path(), None, None, Some(settings), &ada())
            .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(folder, out.path().join(format!("lumap-report-{id}")));
        let mut names: Vec<String> = std::fs::read_dir(&folder)
            .map(|d| {
                d.filter_map(Result::ok)
                    .map(|e| e.file_name().to_string_lossy().into_owned())
                    .collect()
            })
            .unwrap_or_default();
        names.sort();
        assert_eq!(
            names,
            [
                "READ-ME.txt",
                "lumap-20261220-032000-4711.jsonl",
                "lumap-20261220-032000-4711.log",
                "settings.toml",
                "verdict.json",
                "verdict.txt",
            ]
        );
        for name in &names {
            let text = std::fs::read_to_string(folder.join(name)).unwrap_or_default();
            assert!(!text.is_empty(), "{name}");
            for gone in [
                "lovelace",
                "abc123XYZ",
                "s3cret",
                "My Secret Song",
                "Secret",
            ] {
                assert!(!text.contains(gone), "{gone} is in {name}:\n{text}");
            }
        }
        let verdict = std::fs::read_to_string(folder.join("verdict.txt")).unwrap_or_default();
        assert!(verdict.contains("was killed or lost power"), "{verdict}");
        let jsonl =
            std::fs::read_to_string(folder.join(format!("lumap-{id}.jsonl"))).unwrap_or_default();
        assert!(jsonl
            .lines()
            .all(|l| serde_json::from_str::<serde_json::Value>(l).is_ok()));
        assert!(
            jsonl.contains("(media).mp3") && jsonl.contains("token=(hidden)"),
            "{jsonl}"
        );
        assert_eq!(
            default_folder(Path::new("data/lumap/logs")),
            Path::new("data/lumap/reports")
        );
        assert!(save_from(out.path(), out.path(), None, None, None, &ada()).is_err());
    }
}
