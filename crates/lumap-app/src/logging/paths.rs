//! Whole paths kept out of the log. A path names the person (their folder has their account's
//! name) and logs get pasted into bug reports, so every line passes through [`as_kept`] on its
//! way to the files, the terminal and the lab, whoever wrote it.
//!
//! What is kept of a path: its file's name; for a file inside the open show's folder, the path
//! from that folder on (`media/clip.png`), as the show itself writes it. Nothing else in the
//! line changes. To find the file a person has the status line and the dialogs: those are on
//! their own screen and still show the full path. The cutting is the report's own
//! ([`super::report`]), so what counts as a path is the same in both.

use super::report::{file_names_in_line, without_home, Who};
use std::path::Path;
use std::sync::{Mutex, OnceLock, PoisonError};

/// The open show's folder, each way a path inside it can begin.
static SHOW: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Whose computer this is, asked of the system once.
fn who() -> &'static Who {
    static WHO: OnceLock<Who> = OnceLock::new();
    WHO.get_or_init(Who::here)
}

/// The show open now is the file `show` (none: not saved yet).
pub fn show_is(show: Option<&Path>) {
    let folder = show
        .and_then(Path::parent)
        .map(|f| f.display().to_string())
        .unwrap_or_default();
    *SHOW.lock().unwrap_or_else(PoisonError::into_inner) = beginnings(&folder, who());
}

/// `text` as the log may keep it: no camera's name, and no path's folders.
pub fn as_kept(text: &str) -> String {
    let text = lumap_sources::live_input::camera::without_names(text);
    if !text.contains(['/', '\\']) {
        return text;
    }
    let show = SHOW.lock().unwrap_or_else(PoisonError::into_inner).clone();
    shortened(&text, who(), &show)
}

/// `text` with every whole path cut, `show` being what [`beginnings`] made of its folder.
fn shortened(text: &str, who: &Who, show: &[String]) -> String {
    without_home(text, who)
        .split('\n')
        .map(|line| file_names_in_line(line, false, show))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Each way a path inside `folder` can begin once the home folder is `~`: with its own
/// separators, with `/`, and with each backslash written twice (as `{:?}` writes it). None for
/// the top of a disk, or a folder the home folder is in: what follows would name the person.
fn beginnings(folder: &str, who: &Who) -> Vec<String> {
    let separators = ['/', '\\'];
    let folder = folder.trim_end_matches(separators);
    let home = who.home.as_deref().unwrap_or_default().to_lowercase();
    let is_top = !folder.trim_start_matches(separators).contains(separators);
    if is_top || home.starts_with(&folder.to_lowercase()) {
        return Vec::new();
    }
    let mut all = vec![format!("{}/", folder.replace('\\', "/"))];
    if folder.contains('\\') {
        all.push(format!("{}\\\\", folder.replace('\\', "\\\\")));
        all.push(format!("{folder}\\"));
    }
    all.iter().map(|b| without_home(b, who)).collect()
}

#[cfg(test)]
mod tests {
    use super::super::capped::Capped;
    use super::super::queue::tests::Paper;
    use super::super::{start, Filter, Logger};
    use super::*;
    use log::{Level, Log, Record};
    use lumap_core::flight;
    use std::sync::Arc;

    fn ada(home: &str) -> Who {
        Who {
            home: Some(home.into()),
        }
    }

    #[test]
    fn an_error_that_ends_the_run_is_logged_with_the_file_s_name_only() {
        let (text, json) = (Paper::default(), Paper::default());
        let logger = Logger {
            filter: Filter::parse("debug"),
            state: Arc::new(start(
                "test-run".into(),
                Some(Capped::plain(Box::new(text.clone()))),
                Some(Capped::plain(Box::new(json.clone()))),
                false,
                None,
                Vec::new(),
            )),
        };
        for path in [
            r"C:\Users\lovelace\Shows\friday.lumap.toml",
            "/home/lovelace/Shows/friday.lumap.toml",
        ] {
            let kv: &[(&str, log::kv::Value<'_>)] = &[
                ("event", log::kv::Value::from(flight::RUN_ENDED)),
                ("why", log::kv::Value::from(path)),
            ];
            logger.log(
                &Record::builder()
                    .level(Level::Warn)
                    .target("lumap::logging")
                    .key_values(&kv)
                    .args(format_args!(
                        "lumap ended with an error: loading {path}: not found (os error 2)"
                    ))
                    .build(),
            );
        }
        // `run.ended` is written at once, on this thread.
        let lines: Vec<serde_json::Value> = json
            .text()
            .lines()
            .filter_map(|l| serde_json::from_str(l).ok())
            .collect();
        assert_eq!(lines.len(), 2, "{}", json.text());
        for line in &lines {
            assert_eq!(
                line["msg"],
                "lumap ended with an error: loading friday.lumap.toml: not found (os error 2)"
            );
            assert_eq!(line["why"], "friday.lumap.toml");
        }
        assert!(!text.text().contains("lovelace"), "{}", text.text());
        assert!(text.text().contains("loading friday.lumap.toml: not found"));
    }

    #[test]
    fn only_the_folders_of_a_whole_path_go_and_the_rest_of_the_line_stays() {
        let who = ada("/srv/people/ada");
        for (line, kept) in [
            // A home that is nowhere usual, and a name that only begins like the person's.
            ("read /srv/people/ada/a.toml: denied", "read a.toml: denied"),
            ("file:///srv/people/ada/a.toml", "file://~/a.toml"),
            ("/srv/people/adam", "/srv/people/adam"),
            ("/srv/people/ada.old", "/srv/people/ada.old"),
            ("two\n{ /home/x/b.rs:9:5\nlines", "two\n{ b.rs:9:5\nlines"),
            // As `{:?}` writes it, and a line that only looks like JSON.
            (r#"open "C:\\Users\\x\\c.png" now"#, r#"open "c.png" now"#),
            (r"{D:\Shows\x\d.png}", r"{d.png}"),
            // Not whole paths.
            (
                "GET http://10.0.0.5:8080/api/x media/clip.png 1/2 and/or",
                "GET http://10.0.0.5:8080/api/x media/clip.png 1/2 and/or",
            ),
        ] {
            assert_eq!(shortened(line, &who, &[]), kept, "{line}");
        }
    }

    #[test]
    fn a_file_in_the_show_s_folder_keeps_its_path_from_there() {
        let who = ada(r"C:\Users\ada");
        let show = beginnings(r"C:\Users\ada\Shows", &who);
        for (line, kept) in [
            (
                r"cannot open C:\Users\ada\Shows\media\clip.png: denied",
                r"cannot open media\clip.png: denied",
            ),
            (r#""c:\\users\\ada\\shows\\a\\b.png""#, r#""a\\b.png""#),
            ("C:/Users/ada/Shows/a/b.png", "a/b.png"),
            // Beside the show's folder, not in it.
            (r"C:\Users\ada\Shows 2\a\b.png", "b.png"),
        ] {
            assert_eq!(shortened(line, &who, &show), kept, "{line}");
        }
        let who = ada("/home/ada");
        let show = beginnings("/home/ada/Shows", &who);
        assert_eq!(shortened("/home/ada/Shows/a/b.png", &who, &show), "a/b.png");
        // A show at the top of a disk, or in a folder the home folder is in, keeps no more
        // than names: the rest of the path would say whose computer it is.
        for folder in ["", "/", "/home", "/home/ada"] {
            assert!(beginnings(folder, &who).is_empty(), "{folder}");
        }
        assert!(beginnings(r"D:\", &who).is_empty());
        assert!(beginnings(r"C:\Users", &ada(r"C:\Users\ada")).is_empty());
    }
}
