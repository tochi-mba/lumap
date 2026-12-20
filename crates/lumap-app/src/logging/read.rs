//! Finding a run among the files and reading it: what `lumap logs`, `GET /lab/why` and a saved
//! report share. The folder is passed in, so tests read a folder of their own.

use super::runs::{self, Run};
use super::why::{self, Ending, Verdict};
use std::fs::File;
use std::io::Read as _;
use std::path::Path;

/// The kinds of run that are the app itself (not a command that printed something and left).
const APP_KINDS: [&str; 2] = ["editor", "show"];
/// How much of a run's JSON file is read to learn what kind of run it was: `run.started` is
/// among its first lines (after a warning for each dead run found, at most a few dozen).
const HEAD: u64 = 32 * 1024;

/// True while a process holds the run's marker: the run is going on right now.
pub fn alive(run: &Run) -> bool {
    run.running
        .as_deref()
        .and_then(|marker| File::open(marker).ok())
        .is_some_and(|file| file.try_lock().is_err())
}

/// The run's JSON lines.
fn json_of(run: &Run) -> Result<String, String> {
    let path = run.json.as_deref().ok_or_else(|| {
        format!(
            "the run {} has no JSON file (lumap-{}.jsonl)",
            run.id, run.id
        )
    })?;
    std::fs::read(path)
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
        .map_err(|e| format!("cannot read {}: {e}", path.display()))
}

/// The first [`HEAD`] bytes of the run's JSON file (a line cut off at the end reads as
/// nothing): enough to find `run.started` without reading a long show's whole file.
fn head_of(run: &Run) -> Option<String> {
    let mut bytes = Vec::new();
    File::open(run.json.as_deref()?)
        .ok()?
        .take(HEAD)
        .read_to_end(&mut bytes)
        .ok()?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

/// The run to read: the one `asked` for by its id (or the end of it), else the last run of
/// the app that is not `own` (this process), else the last run of anything.
pub fn pick<'a>(
    runs: &'a [Run],
    own: Option<&str>,
    asked: Option<&str>,
) -> Result<&'a Run, String> {
    if let Some(asked) = asked {
        let found: Vec<&Run> = runs
            .iter()
            .filter(|r| r.id == asked || r.id.ends_with(asked))
            .collect();
        return match found.as_slice() {
            [one] => Ok(one),
            [] => Err(format!(
                "no run {asked:?} here; `lumap logs list` shows the runs there are"
            )),
            many => Ok(many
                .iter()
                .find(|r| r.id == asked)
                .unwrap_or(&many[many.len() - 1])),
        };
    }
    let others: Vec<&Run> = runs
        .iter()
        .filter(|r| r.json.is_some() && Some(r.id.as_str()) != own)
        .collect();
    let app = others.iter().rev().find(|r| {
        head_of(r)
            .and_then(|json| why::kind_of(&json))
            .is_some_and(|kind| APP_KINDS.contains(&kind.as_str()))
    });
    app.or(others.last())
        .copied()
        .ok_or_else(|| "no run has left a log here yet".to_string())
}

/// The verdict on one run.
pub fn verdict_of(run: &Run) -> Result<Verdict, String> {
    Ok(why::verdict(&run.id, &json_of(run)?, alive(run)))
}

/// The verdict on the run `asked` for in `dir` (see [`pick`]).
pub fn why_in(dir: &Path, own: Option<&str>, asked: Option<&str>) -> Result<Verdict, String> {
    let runs = runs::list(dir);
    if runs.is_empty() {
        return Err(format!("no lumap logs in {}", dir.display()));
    }
    verdict_of(pick(&runs, own, asked)?)
}

/// One line for each run in `dir`, oldest first: its id, what it was, how it ended and when.
pub fn list_in(dir: &Path) -> Vec<String> {
    runs::list(dir)
        .iter()
        .map(|run| match verdict_of(run) {
            Ok(v) => format!(
                "{}  {:<8} {:<26} {} ({:.0} s){}",
                run.id,
                v.about
                    .get("kind")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or("?"),
                v.ending.words(),
                v.started_at.as_deref().unwrap_or("?"),
                v.lasted_s,
                // By how it ended, not by a `.died` file: a run that ended cleanly may still
                // have one, renamed while it ran by a second lumap that could not see its lock.
                if matches!(
                    v.ending,
                    Ending::Panic | Ending::Killed | Ending::HangThenKilled
                ) {
                    "  <- look at this one"
                } else {
                    ""
                }
            ),
            Err(_) => format!("{}  (text only: a run from before the JSON log)", run.id),
        })
        .collect()
}

/// What `GET /lab/why` answers: the verdict, and the same in words.
pub fn lab_reply(asked: Option<&str>) -> lumap_control::lab::Reply {
    use lumap_control::lab::Reply;
    let Some(dir) = super::dir() else {
        return Reply::Error(404, "lumap has no log folder on this system".into());
    };
    lab_reply_in(&dir, super::current_run(), asked)
}

fn lab_reply_in(dir: &Path, own: Option<&str>, asked: Option<&str>) -> lumap_control::lab::Reply {
    use lumap_control::lab::Reply;
    match why_in(dir, own, asked) {
        Ok(verdict) => Reply::Json(serde_json::json!({
            "run": verdict.run,
            "text": verdict.text(),
            "verdict": verdict,
        })),
        Err(e) => Reply::Error(404, e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logging::why_tests::{line, show};
    use lumap_core::flight;
    use serde_json::json;

    /// Writes a run's JSON file into `dir`.
    fn write(dir: &Path, id: &str, lines: &[String]) {
        std::fs::write(runs::path(dir, id, "jsonl"), lines.join("\n")).unwrap_or_default();
        std::fs::write(runs::path(dir, id, "log"), "text").unwrap_or_default();
    }

    fn ended(mut lines: Vec<String>) -> Vec<String> {
        lines.push(line(
            9_000_000,
            "INFO",
            flight::RUN_ENDED,
            "lumap ended",
            &json!({"ok": true}),
        ));
        lines
    }

    #[test]
    fn the_kind_of_a_long_run_is_read_from_the_head_of_its_file() {
        let Ok(dir) = tempfile::tempdir() else {
            panic!("tempdir");
        };
        let dir = dir.path();
        // A long show: its file is far bigger than the part read to learn what it was.
        let mut long = show(2);
        let filler = "x".repeat(200);
        for n in 0..1000 {
            long.push(line(3_000 + n, "DEBUG", flight::LOG, &filler, &json!({})));
        }
        write(dir, "20261220-010000-11", &long);
        let command = [line(
            1,
            "INFO",
            flight::RUN_STARTED,
            "lumap (validate)",
            &json!({"kind": "validate"}),
        )];
        write(dir, "20261220-020000-22", &command);
        let runs = runs::list(dir);
        let head = head_of(&runs[0]).unwrap_or_default();
        assert_eq!(head.len() as u64, HEAD, "only the head is read");
        assert_eq!(why::kind_of(&head).as_deref(), Some("editor"));
        let picked = pick(&runs, None, None).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(
            picked.id, "20261220-010000-11",
            "the show, not the later command"
        );
    }

    #[test]
    fn the_last_run_of_the_app_is_read_unless_another_is_asked_for() {
        let Ok(dir) = tempfile::tempdir() else {
            panic!("tempdir");
        };
        let dir = dir.path();
        assert!(why_in(dir, None, None).is_err_and(|e| e.starts_with("no lumap logs in ")));
        // A clean show, a show that was killed, then a command, then this very process.
        write(dir, "20261220-010000-11", &ended(show(5)));
        write(dir, "20261220-020000-22", &show(5));
        let command = [line(
            1,
            "INFO",
            flight::RUN_STARTED,
            "lumap (validate)",
            &json!({"kind": "validate"}),
        )];
        write(dir, "20261220-030000-33", &ended(command.to_vec()));
        write(dir, "20261220-040000-44", &show(1));
        let own = Some("20261220-040000-44");
        let last = why_in(dir, own, None).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(
            last.run, "20261220-020000-22",
            "the last run of the app, not the command"
        );
        assert_eq!(last.ending, Ending::Killed);
        // By its id, or the end of it.
        let asked = why_in(dir, own, Some("010000-11")).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(
            (asked.run.as_str(), asked.ending),
            ("20261220-010000-11", Ending::Clean)
        );
        let own_run = why_in(dir, own, own).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(own_run.run, "20261220-040000-44");
        assert!(why_in(dir, own, Some("nope")).is_err_and(|e| e.contains("lumap logs list")));
        // A marker somebody holds: that run is still going, not dead.
        let marker = runs::path(dir, "20261220-020000-22", "running");
        let held = runs::mark_running(&marker);
        assert!(held.is_some());
        let running = why_in(dir, own, None).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(running.ending, Ending::StillRunning);
        drop(held);
        let dead = why_in(dir, own, None).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(dead.ending, Ending::Killed, "a marker nobody holds");
        // The list names every run and points at the one that died, by how it ended: the
        // clean run's `.died` file (left by a second lumap that could not see its lock) does
        // not make it one.
        std::fs::write(runs::path(dir, "20261220-010000-11", "died"), "").unwrap_or_default();
        let listed = list_in(dir);
        assert_eq!(listed.len(), 4);
        assert!(
            listed[0].starts_with("20261220-010000-11  editor   ended cleanly"),
            "{}",
            listed[0]
        );
        assert!(!listed[0].contains("look at this one"), "{}", listed[0]);
        assert!(listed[1].ends_with("<- look at this one"), "{}", listed[1]);
        assert!(listed[2].contains("validate"), "{}", listed[2]);
        // Only commands so far: the last of them is better than nothing.
        let Ok(only) = tempfile::tempdir() else {
            panic!("tempdir");
        };
        write(only.path(), "20261220-030000-33", &command);
        std::fs::write(runs::path(only.path(), "20261220-050000-55", "log"), "old")
            .unwrap_or_default();
        let v = why_in(only.path(), None, None).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(v.run, "20261220-030000-33");
        assert!(
            why_in(only.path(), None, Some("050000-55")).is_err_and(|e| e.contains("no JSON file"))
        );
        assert!(list_in(only.path())[1].contains("text only"));
        // The lab answers with the verdict and the same in words, or says what is missing.
        match lab_reply_in(dir, own, None) {
            lumap_control::lab::Reply::Json(reply) => {
                assert_eq!(reply["run"], "20261220-020000-22");
                assert_eq!(reply["verdict"]["ending"], "killed");
                assert!(reply["text"]
                    .as_str()
                    .is_some_and(|t| t.starts_with("Run 2026")));
            }
            _ => panic!("no verdict"),
        }
        assert!(matches!(
            lab_reply_in(dir, own, Some("nope")),
            lumap_control::lab::Reply::Error(404, _)
        ));
    }
}
