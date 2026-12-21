//! The files of a run, and which runs are kept.
//!
//! A run is `lumap-<id>.log` (text) and `lumap-<id>.jsonl` (one JSON object a line), where the
//! id is the UTC start time and the process id. While it runs it also has `lumap-<id>.running`,
//! which the process holds locked and removes when it ends the way it should. A marker nobody
//! holds at the next start means that run died: it becomes `lumap-<id>.died`, and a run that
//! died is not pruned with the others (the newest [`KEEP_DIED`] of them stay).
//!
//! A long run also has the newest part of each file in `lumap-<id>.part-0001.jsonl` (and
//! `.log`) and the like ([`super::capped`]); those belong to the run and go with it. On top of
//! the count of runs kept, the oldest runs are removed while every run's files together hold
//! more than a total ([`cap_total`]).

use std::fs::File;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Runs that died and are kept whatever their age.
pub const KEEP_DIED: usize = 10;

const TEXT: &str = "log";
const JSON: &str = "jsonl";
const RUNNING: &str = "running";
const DIED: &str = "died";

/// One run's files in a log folder.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Run {
    /// `20261030-222250-4711`: start time (UTC) and process id. Name order is age order.
    pub id: String,
    /// The text file, when it is there.
    pub text: Option<PathBuf>,
    /// The JSON-lines file, when it is there.
    pub json: Option<PathBuf>,
    /// The marker of a run that has not ended (or died without removing it).
    pub running: Option<PathBuf>,
    /// The marker of a run that was found dead.
    pub died: Option<PathBuf>,
    /// The newest lines of a long run's text file, in parts, oldest first, with their numbers.
    pub text_parts: Vec<(u32, PathBuf)>,
    /// The newest lines of a long run's JSON file, in parts, oldest first, with their numbers.
    pub json_parts: Vec<(u32, PathBuf)>,
}

impl Run {
    /// Every file of the run.
    fn files(&self) -> impl Iterator<Item = &PathBuf> {
        [&self.text, &self.json, &self.running, &self.died]
            .into_iter()
            .flatten()
            .chain(self.text_parts.iter().map(|(_, p)| p))
            .chain(self.json_parts.iter().map(|(_, p)| p))
    }

    /// The bytes the run's files hold.
    pub fn bytes(&self) -> u64 {
        self.files()
            .filter_map(|f| std::fs::metadata(f).ok())
            .map(|m| m.len())
            .sum()
    }
}

/// The id of a run that starts at `now` in process `pid`.
pub fn id(now: SystemTime, pid: u32) -> String {
    let stamp = super::timestamp(now)
        .replace([':', '-'], "")
        .replace('T', "-");
    let stamp = stamp.split('.').next().unwrap_or_default().to_string();
    format!("{stamp}-{pid}")
}

/// The path of one of a run's files.
pub fn path(dir: &Path, id: &str, extension: &str) -> PathBuf {
    dir.join(format!("lumap-{id}.{extension}"))
}

/// The path of part `n` of a run's file: `lumap-<id>.part-0001.<extension>`.
pub fn part_path(dir: &Path, id: &str, n: u32, extension: &str) -> PathBuf {
    dir.join(format!("lumap-{id}.part-{n:04}.{extension}"))
}

/// The JSON file that goes with a text file.
pub fn json_beside(text: &Path) -> PathBuf {
    text.with_extension(JSON)
}

/// The marker that goes with a text file.
pub fn marker_beside(text: &Path) -> PathBuf {
    text.with_extension(RUNNING)
}

/// The id in a file name `lumap-<id>.<extension>`, and the extension in lower case.
#[cfg(test)]
fn parse(path: &Path) -> Option<(String, String)> {
    let (id, extension, part) = parse_part(path)?;
    part.is_none().then_some((id, extension))
}

/// The same, for a part too: `lumap-<id>.part-<n>.<extension>` gives its number.
fn parse_part(path: &Path) -> Option<(String, String, Option<u32>)> {
    let stem = path.file_stem()?.to_str()?.strip_prefix("lumap-")?;
    let extension = path.extension()?.to_str()?.to_ascii_lowercase();
    let (id, part) = match stem.split_once(".part-") {
        Some((id, n)) => (id, Some(n.parse().ok()?)),
        None => (stem, None),
    };
    (!id.is_empty() && !id.contains('.')).then(|| (id.to_string(), extension, part))
}

/// Every run that has a file in `dir`, oldest first.
pub fn list(dir: &Path) -> Vec<Run> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut runs: std::collections::BTreeMap<String, Run> = std::collections::BTreeMap::new();
    let mut parts: Vec<(String, bool, u32, PathBuf)> = Vec::new();
    for file in entries.filter_map(Result::ok).map(|e| e.path()) {
        let Some((id, extension, part)) = parse_part(&file) else {
            continue;
        };
        if let Some(n) = part {
            if [TEXT, JSON].contains(&extension.as_str()) {
                parts.push((id, extension == JSON, n, file));
            }
            continue;
        }
        if ![TEXT, JSON, RUNNING, DIED].contains(&extension.as_str()) {
            continue;
        }
        let run = runs.entry(id.clone()).or_insert_with(|| Run {
            id,
            ..Run::default()
        });
        match extension.as_str() {
            TEXT => run.text = Some(file),
            JSON => run.json = Some(file),
            RUNNING => run.running = Some(file),
            _ => run.died = Some(file),
        }
    }
    // Part order is number order, whatever order the folder lists them in.
    parts.sort_by_key(|(_, _, n, _)| *n);
    for (id, json, n, file) in parts {
        let run = runs.entry(id.clone()).or_insert_with(|| Run {
            id,
            ..Run::default()
        });
        if json {
            run.json_parts.push((n, file));
        } else {
            run.text_parts.push((n, file));
        }
    }
    // Ids start with the time, so id order is age order.
    runs.into_values().collect()
}

/// Makes this run's marker and holds it locked for as long as the returned file lives.
pub fn mark_running(marker: &Path) -> Option<File> {
    let file = File::create(marker).ok()?;
    // Without the lock the marker still says "running"; the next start then takes it for dead
    // at once, which errs on the side of keeping the files.
    let _ = file.try_lock();
    Some(file)
}

/// The run ends the way it should: lets go of its marker (`held`, when it was made) and takes
/// away both the marker at `marker` and the run's own "died" marker. A second lumap that could
/// not see the lock (the lock failed, or the system does not keep it) may have renamed the live
/// marker to `.died` while this run went on; a run that ended cleanly must not keep it.
pub fn end(marker: &Path, held: Option<File>) {
    drop(held);
    let _ = std::fs::remove_file(marker);
    let _ = std::fs::remove_file(marker.with_extension(DIED));
}

/// Turns the marker of every run that is not `own` and that no process holds into a "died"
/// marker. Returns those runs, oldest first.
pub fn settle(dir: &Path, own: &str) -> Vec<Run> {
    let mut dead = Vec::new();
    for mut run in list(dir) {
        let Some(marker) = run.running.clone().filter(|_| run.id != own) else {
            continue;
        };
        let Ok(file) = File::open(&marker) else {
            continue;
        };
        if file.try_lock().is_err() {
            // Somebody holds it: another lumap that is running now.
            continue;
        }
        drop(file);
        let died = path(dir, &run.id, DIED);
        if std::fs::rename(&marker, &died).is_ok() {
            run.running = None;
            run.died = Some(died);
            dead.push(run);
        }
    }
    dead
}

/// The runs that may be removed, oldest first: not running, and not among the newest
/// `keep_died` runs that died.
fn removable(runs: &[Run], keep_died: usize) -> Vec<&Run> {
    let died: Vec<&Run> = runs.iter().filter(|r| r.died.is_some()).collect();
    let spared = died.len().saturating_sub(keep_died);
    let exempt: Vec<&str> = died[spared..].iter().map(|r| r.id.as_str()).collect();
    runs.iter()
        .filter(|r| r.running.is_none() && !exempt.contains(&r.id.as_str()))
        .collect()
}

/// Deletes every file of `run`.
fn remove(run: &Run) {
    for file in run.files() {
        let _ = std::fs::remove_file(file);
    }
}

/// Deletes the oldest runs so at most `keep` remain, all the files of a run together.
/// A run that is running is never touched; the newest `keep_died` runs that died are kept on
/// top of `keep`, and older dead ones are pruned like any other.
pub fn prune(dir: &Path, keep: usize, keep_died: usize) {
    let runs = list(dir);
    let ordinary = removable(&runs, keep_died);
    let extra = ordinary.len().saturating_sub(keep);
    for run in ordinary.into_iter().take(extra) {
        remove(run);
    }
}

/// Deletes the oldest runs while every run's files in `dir` hold more than `total` bytes. The
/// same runs are spared as by [`prune`]: a run that is running (this one among them) and the
/// newest `keep_died` runs that died, whose verdict is a crash, a hang or a kill nobody may
/// have read yet. Their bytes still count.
pub fn cap_total(dir: &Path, total: u64, keep_died: usize) {
    let runs = list(dir);
    let mut held: u64 = runs.iter().map(Run::bytes).sum();
    for run in removable(&runs, keep_died) {
        if held <= total {
            break;
        }
        held = held.saturating_sub(run.bytes());
        remove(run);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, UNIX_EPOCH};

    fn names(dir: &Path) -> Vec<String> {
        let mut left: Vec<String> = std::fs::read_dir(dir)
            .map(|r| {
                r.filter_map(Result::ok)
                    .map(|e| e.file_name().to_string_lossy().into_owned())
                    .collect()
            })
            .unwrap_or_default();
        left.sort();
        left
    }

    fn touch(dir: &Path, name: &str) {
        std::fs::write(dir.join(name), "x").unwrap_or_default();
    }

    #[test]
    fn ids_sort_by_time_and_name_the_files_of_a_run() {
        let at = UNIX_EPOCH + Duration::from_millis(1_793_398_970_123);
        assert_eq!(id(at, 4711), "20261030-222250-4711");
        let dir = Path::new("logs");
        let text = path(dir, "20261030-222250-4711", TEXT);
        assert_eq!(text, dir.join("lumap-20261030-222250-4711.log"));
        assert_eq!(
            json_beside(&text),
            dir.join("lumap-20261030-222250-4711.jsonl")
        );
        assert_eq!(
            marker_beside(&text),
            dir.join("lumap-20261030-222250-4711.running")
        );
        assert_eq!(parse(Path::new("notes.txt")), None);
        assert_eq!(parse(Path::new("lumap-.log")), None);
        assert_eq!(
            parse(Path::new("lumap-1-2.LOG")),
            Some(("1-2".into(), "log".into()))
        );
    }

    #[test]
    fn the_text_and_json_file_of_a_run_are_pruned_as_a_pair() {
        let Ok(dir) = tempfile::tempdir() else {
            panic!("tempdir");
        };
        for name in [
            "lumap-20261001-100000-1.log",
            "lumap-20261001-100000-1.jsonl",
            "lumap-20261002-100000-1.log",
            "lumap-20261002-100000-1.jsonl",
            "lumap-20261003-100000-1.jsonl",
            "lumap-20261003-100000-1.log",
            "lumap-20261003-100000-1.txt",
            "notes.txt",
        ] {
            touch(dir.path(), name);
        }
        let runs = list(dir.path());
        assert_eq!(runs.len(), 3);
        assert!(runs.iter().all(|r| r.text.is_some() && r.json.is_some()));
        prune(dir.path(), 2, KEEP_DIED);
        assert_eq!(
            names(dir.path()),
            [
                "lumap-20261002-100000-1.jsonl",
                "lumap-20261002-100000-1.log",
                "lumap-20261003-100000-1.jsonl",
                "lumap-20261003-100000-1.log",
                "lumap-20261003-100000-1.txt",
                "notes.txt",
            ]
        );
        assert!(list(Path::new("no such folder")).is_empty());
    }

    #[test]
    fn a_run_that_ends_cleanly_keeps_no_marker_even_one_renamed_while_it_ran() {
        let Ok(dir) = tempfile::tempdir() else {
            panic!("tempdir");
        };
        let marker = path(dir.path(), "20261220-100000-7", RUNNING);
        let held = mark_running(&marker);
        assert!(held.is_some());
        // As a second lumap does when it cannot see the lock: it takes the run for dead.
        drop(held);
        assert!(std::fs::rename(&marker, path(dir.path(), "20261220-100000-7", DIED)).is_ok());
        let held = mark_running(&marker);
        end(&marker, held);
        assert!(names(dir.path()).is_empty(), "{:?}", names(dir.path()));
        // Ending with no marker made at all, and no file of its own left: nothing to do.
        end(&marker, None);
        assert!(names(dir.path()).is_empty());
    }

    #[test]
    fn a_run_that_died_is_found_by_its_marker_and_is_not_pruned() {
        let Ok(dir) = tempfile::tempdir() else {
            panic!("tempdir");
        };
        // The oldest run left its marker behind: it died. Three later runs ended properly.
        for name in [
            "lumap-20261001-100000-1.log",
            "lumap-20261001-100000-1.jsonl",
            "lumap-20261001-100000-1.running",
            "lumap-20261002-100000-1.log",
            "lumap-20261002-100000-1.jsonl",
            "lumap-20261003-100000-1.log",
            "lumap-20261003-100000-1.jsonl",
            "lumap-20261004-100000-1.log",
            "lumap-20261004-100000-1.jsonl",
        ] {
            touch(dir.path(), name);
        }
        // This run's own marker is held, and so is that of another lumap running now.
        let own = path(dir.path(), "20261005-100000-9", RUNNING);
        let other = path(dir.path(), "20261004-235959-8", RUNNING);
        let (Some(_mine), Some(_theirs)) = (mark_running(&own), mark_running(&other)) else {
            panic!("markers");
        };
        let dead = settle(dir.path(), "20261005-100000-9");
        assert_eq!(dead.len(), 1, "{dead:?}");
        assert_eq!(dead[0].id, "20261001-100000-1");
        assert_eq!(
            dead[0].text.as_deref(),
            Some(dir.path().join("lumap-20261001-100000-1.log").as_path())
        );
        assert!(dead[0].running.is_none() && dead[0].died.is_some());
        assert!(settle(dir.path(), "20261005-100000-9").is_empty(), "once");
        // Room for one ordinary run only: the dead one stays, with both its files.
        prune(dir.path(), 1, KEEP_DIED);
        assert_eq!(
            names(dir.path()),
            [
                "lumap-20261001-100000-1.died",
                "lumap-20261001-100000-1.jsonl",
                "lumap-20261001-100000-1.log",
                "lumap-20261004-100000-1.jsonl",
                "lumap-20261004-100000-1.log",
                "lumap-20261004-235959-8.running",
                "lumap-20261005-100000-9.running",
            ]
        );
        // The folder cannot grow without end: past the number of dead runs kept, the oldest
        // dead run goes like any other.
        prune(dir.path(), 1, 0);
        assert_eq!(
            names(dir.path()),
            [
                "lumap-20261004-100000-1.jsonl",
                "lumap-20261004-100000-1.log",
                "lumap-20261004-235959-8.running",
                "lumap-20261005-100000-9.running",
            ]
        );
    }
}
