//! "Save a report": one folder with a run's two log files, the verdict on it and the settings,
//! with whatever names the person or lets someone in taken out. Nothing is sent anywhere: the
//! folder is on this computer, for the person to send or not.
//!
//! Taken out: the home folder and any user folder in a path (`C:\Users\<name>` becomes
//! `C:\Users\(user)`), what follows `token=`, `key=` and `password=`, and the names of sound
//! and film files (a song's title is nobody's business). From the settings: every key that
//! holds a token, a key, a secret or a password, the lists of recent shows and cameras, and
//! last night's show. The remote's tokens and its `remote-key.pem` live in files of their own
//! and are never read here.

use super::read;
use super::runs::{self, Run};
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

/// Replaces what follows each `before` up to the next char `ends` says ends it.
fn replace_after(text: &str, before: &str, with: &str, ends: impl Fn(char) -> bool) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(before) {
        let after = at + before.len();
        out.push_str(&rest[..after]);
        let tail = &rest[after..];
        let end = tail.find(&ends).unwrap_or(tail.len());
        if end > 0 {
            out.push_str(with);
        }
        rest = &tail[end..];
    }
    out.push_str(rest);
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

/// `text` as it may leave this computer.
pub fn scrub(text: &str, who: &Who) -> String {
    let mut out = text.to_string();
    if let Some(home) = who.home.as_deref().filter(|h| h.len() >= 4) {
        for form in [
            home.to_string(),
            home.replace('\\', "\\\\"),
            home.replace('\\', "/"),
        ] {
            out = out.replace(&form, "~");
        }
    }
    for before in USER_DIRS {
        out = replace_after(&out, before, USER, is_name_end);
    }
    for before in SECRETS {
        out = replace_after(&out, before, HIDDEN, |c| {
            !(c.is_ascii_alphanumeric() || "-_.~+/=".contains(c))
        });
    }
    hide_media(&out)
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
    let read = |path: &Option<PathBuf>| {
        path.as_deref()
            .and_then(|p| std::fs::read(p).ok())
            .map(|bytes| scrub(&String::from_utf8_lossy(&bytes), who))
    };
    let json = read(&run.json);
    if let Some(text) = read(&run.text) {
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
         Taken out before saving: your user folder's name in every path, tokens, keys and\n\
         passwords, the names of sound and film files, the lists of recent shows and cameras.\n\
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
            r"opened ~\Shows\friday.lumap.toml"
        );
        // Another user's folder, a Mac's and a Linux one, and a path as JSON writes it.
        assert_eq!(
            scrub(
                r"D:\Users\grace\a.toml /Users/alan/b.toml /home/linus/c.toml",
                &who
            ),
            r"D:\Users\(user)\a.toml /Users/(user)/b.toml /home/(user)/c.toml"
        );
        assert_eq!(
            scrub(
                r#"{"msg":"saved C:\\Users\\lovelace\\Shows\\x.toml","path":"E:\\Users\\bob\\y"}"#,
                &who
            ),
            r#"{"msg":"saved ~\\Shows\\x.toml","path":"E:\\Users\\(user)\\y"}"#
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
