//! Tests of a long run's log: the cap on its files, reading them back after a crash in the
//! middle of a roll, and the cap on every run's files together.

use super::capped::{Capped, Limits};
use super::why::Ending;
use super::why_tests::line;
use super::*;
use log::kv::Value as V;
use serde_json::json;
use serde_json::Value;

/// Small caps, so a test fills them in a moment.
const JSON_CAP: Limits = Limits {
    head: 16 * 1024,
    part: 8 * 1024,
};
const TEXT_CAP: Limits = Limits {
    head: 8 * 1024,
    part: 4 * 1024,
};

/// A logger that writes the run `run` into `dir` as the app does, with small caps.
pub(super) fn logger_in(dir: &Path, run: &str) -> Logger {
    let begun = Instant::now();
    let open = |extension: &str, limits: Limits, json: bool| {
        let path = runs::path(dir, run, extension);
        let file = File::create(&path).ok()?;
        Some(Capped::run_file(
            boxed(file),
            &path,
            run,
            limits,
            json,
            begun,
        ))
    };
    let state = start(
        run.into(),
        open("log", TEXT_CAP, false),
        open("jsonl", JSON_CAP, true),
        false,
        None,
        Vec::new(),
    );
    Logger {
        filter: Filter::parse("debug"),
        state: Arc::new(state),
    }
}

fn say(logger: &Logger, level: Level, kv: &[(&str, V<'_>)], words: &str) {
    logger.log(
        &Record::builder()
            .level(level)
            .target("lumap::editor")
            .key_values(&kv)
            .args(format_args!("{words}"))
            .build(),
    );
}

/// The bytes of the files at `paths`.
fn bytes(paths: impl IntoIterator<Item = PathBuf>) -> u64 {
    paths
        .into_iter()
        .filter_map(|p| std::fs::metadata(p).ok())
        .map(|m| m.len())
        .sum()
}

/// Writes a run that starts, opens a show, runs far past the caps and ends cleanly.
fn write_long_run(dir: &Path, id: &str) {
    let logger = logger_in(dir, id);
    say(
        &logger,
        Level::Info,
        &[
            ("event", V::from(flight::RUN_STARTED)),
            ("version", V::from("0.16.0")),
            ("kind", V::from("editor")),
        ],
        "lumap 0.16.0 (editor)",
    );
    say(
        &logger,
        Level::Info,
        &[
            ("event", V::from(flight::SHOW_OPENED)),
            ("show", V::from("friday.lumap.toml")),
        ],
        "the show friday.lumap.toml is open",
    );
    // Far more than the caps hold: about a megabyte of heartbeats and text.
    for n in 0..3000_u64 {
        say(
            &logger,
            Level::Info,
            &[
                ("event", V::from(flight::HEARTBEAT)),
                ("frames", V::from(60_u64)),
                ("frame_ms", V::from(16.6_f64)),
                ("cpu", V::from(6.0_f64)),
                ("others_cpu", V::from(8.0_f64)),
                ("mem_mb", V::from(410_u64)),
            ],
            "60 frames, median 16.6 ms",
        );
        say(
            &logger,
            Level::Info,
            &[],
            &format!("line {n} of a long run"),
        );
        if n % 500 == 499 {
            assert!(logger.state.queue.flush(Duration::from_mins(2)));
        }
    }
    assert!(logger.state.queue.flush(Duration::from_mins(2)));
    say(
        &logger,
        Level::Info,
        &[("event", V::from(flight::RUN_ENDED)), ("ok", V::from(true))],
        "lumap ended",
    );
}

#[test]
fn a_long_run_stays_under_its_cap_and_the_verdict_names_the_start_the_end_and_the_gap() {
    let Ok(dir) = tempfile::tempdir() else {
        panic!("tempdir");
    };
    let dir = dir.path();
    let id = "20261221-100000-7";
    write_long_run(dir, id);
    // One run, with its parts: at most two of each file, all under the cap.
    let listed = runs::list(dir);
    assert_eq!(listed.len(), 1, "{listed:?}");
    let run = &listed[0];
    assert!(
        (1..=2).contains(&run.json_parts.len()) && (1..=2).contains(&run.text_parts.len()),
        "{run:?}"
    );
    let json_files = run
        .json
        .iter()
        .cloned()
        .chain(run.json_parts.iter().map(|p| p.1.clone()));
    let text_files = run
        .text
        .iter()
        .cloned()
        .chain(run.text_parts.iter().map(|p| p.1.clone()));
    let (json_bytes, text_bytes) = (bytes(json_files), bytes(text_files));
    assert!(json_bytes <= JSON_CAP.most(), "{json_bytes}");
    assert!(text_bytes <= TEXT_CAP.most(), "{text_bytes}");
    // The head says, at its end, that a middle was dropped.
    let head = std::fs::read_to_string(run.json.clone().unwrap_or_default()).unwrap_or_default();
    assert!(head.contains("\"event\":\"run.started\""), "{head}");
    assert!(head.contains("\"event\":\"log.middle_dropped\""), "{head}");
    // `lumap logs why` reads the start and the end, and says the middle is missing.
    let v = read::why_in(dir, None, Some(id)).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(v.ending, Ending::Clean, "{}", v.summary);
    assert_eq!(v.about["version"], "0.16.0");
    assert_eq!(v.about["show"], "friday.lumap.toml");
    let middle = v
        .middle_dropped
        .clone()
        .unwrap_or_else(|| panic!("no middle: {}", v.text()));
    assert!(middle.lines.is_some_and(|n| n > 0), "{middle:?}");
    assert!(middle.bytes.is_some_and(|n| n > 0), "{middle:?}");
    assert!(
        !middle.from.is_empty() && middle.from <= middle.to,
        "{middle:?}"
    );
    let (Some(start), Some(end)) = (v.started_at.clone(), v.last_event_at.clone()) else {
        panic!("no start or end: {}", v.text());
    };
    assert!(
        v.summary.contains(&start) && v.summary.contains(&end),
        "{}",
        v.summary
    );
    assert!(v.summary.contains("the middle is missing"), "{}", v.summary);
    let text = v.text();
    assert!(text.contains("Missing middle: from "), "{text}");
    assert!(
        v.last_events.iter().any(|l| l.contains("run.ended")),
        "{text}"
    );
    assert_eq!(read::list_in(dir).len(), 1);
}

/// A part's first line, as the writer makes it.
fn part_header(ms: u64, number: u32, before_bytes: u64, before_lines: u64) -> String {
    line(
        ms,
        "INFO",
        flight::LOG_PART,
        "part",
        &json!({"number": number, "before_bytes": before_bytes, "before_lines": before_lines}),
    )
}

#[test]
fn a_crash_in_the_middle_of_a_roll_still_reads() {
    let Ok(dir) = tempfile::tempdir() else {
        panic!("tempdir");
    };
    let dir = dir.path();
    let id = "20261220-032000-4711";
    // The head: how the run started, then the line the last roll but one left (it is behind
    // the truth: the roll that followed deleted part 3 and died before writing its own).
    let mut head = why_tests::show(3);
    let from = serde_json::from_str::<Value>(head.last().map_or("", String::as_str))
        .ok()
        .and_then(|l| l["t"].as_str().map(str::to_string))
        .unwrap_or_default();
    head.push(line(
        200_000,
        "INFO",
        flight::LOG_MIDDLE_DROPPED,
        "stale",
        &json!({"from": from, "to": "stale", "dropped_bytes": 1, "dropped_lines": 1}),
    ));
    std::fs::write(runs::path(dir, id, "jsonl"), head.join("\n") + "\n").unwrap_or_default();
    std::fs::write(runs::path(dir, id, "log"), "text\n").unwrap_or_default();
    // Part 4 is whole; part 5 was being written when the power went: its last line is cut off.
    let part4 = [
        part_header(600_000, 4, 30_000, 100),
        line(600_001, "INFO", flight::LOG, "first kept", &json!({})),
        line(600_500, "WARN", flight::LOG, "still going", &json!({})),
    ];
    let part4_path = runs::part_path(dir, id, 4, "jsonl");
    std::fs::write(&part4_path, part4.join("\n") + "\n").unwrap_or_default();
    let part5 = format!(
        "{}\n{}\n{{\"t\":\"2026-12-20T03:3",
        part_header(700_000, 5, 40_000, 140),
        line(700_001, "INFO", flight::LOG, "last whole line", &json!({}))
    );
    let part5_path = runs::part_path(dir, id, 5, "jsonl");
    std::fs::write(&part5_path, part5).unwrap_or_default();
    let v = read::why_in(dir, None, Some(id)).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(v.ending, Ending::Killed, "{}", v.summary);
    assert_eq!(v.unreadable_lines, 1);
    assert_eq!(v.about["version"], "0.16.0");
    let middle = v
        .middle_dropped
        .clone()
        .unwrap_or_else(|| panic!("no middle: {}", v.text()));
    assert_eq!(middle.from, from);
    assert_eq!(middle.to, "2026-12-20T03:30:00.001Z", "{middle:?}");
    assert_eq!((middle.bytes, middle.lines), (Some(30_000), Some(100)));
    assert_eq!(v.last_event_at.as_deref(), Some("2026-12-20T03:31:40.001Z"));
    assert!(v.summary.contains("the middle is missing"), "{}", v.summary);
    // A crash just after part 5 was made, before its first line reached the disk.
    std::fs::write(&part5_path, "").unwrap_or_default();
    let v = read::why_in(dir, None, Some(id)).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(v.ending, Ending::Killed);
    assert_eq!(v.last_event_at.as_deref(), Some("2026-12-20T03:30:00.500Z"));
    assert!(v.middle_dropped.is_some_and(|m| m.bytes == Some(30_000)));
    // A crash after part 3 was deleted and before part 5 was made: part 4 alone.
    let _ = std::fs::remove_file(&part5_path);
    let v = read::why_in(dir, None, Some(id)).unwrap_or_else(|e| panic!("{e}"));
    assert!(v
        .middle_dropped
        .is_some_and(|m| m.to == "2026-12-20T03:30:00.001Z"));
    // The parts belong to their run: one run is listed.
    assert_eq!(runs::list(dir).len(), 1);
}

#[test]
fn the_total_cap_removes_the_oldest_runs_and_never_the_running_one() {
    let Ok(dir) = tempfile::tempdir() else {
        panic!("tempdir");
    };
    let dir = dir.path();
    let fill = |name: String, size: usize| {
        std::fs::write(dir.join(name), vec![b'x'; size]).unwrap_or_default();
    };
    // The oldest run is the one this process runs now (its marker is held): it is the biggest.
    let own = "20261201-100000-1";
    fill(format!("lumap-{own}.jsonl"), 6000);
    fill(format!("lumap-{own}.part-0001.jsonl"), 3000);
    let marker = runs::path(dir, own, "running");
    let Some(_held) = runs::mark_running(&marker) else {
        panic!("marker");
    };
    // Then three runs that ended, the oldest with parts of its own, and a run that died.
    for (id, size) in [
        ("20261202-100000-2", 2000),
        ("20261203-100000-3", 2000),
        ("20261205-100000-5", 2000),
    ] {
        fill(format!("lumap-{id}.jsonl"), size);
        fill(format!("lumap-{id}.log"), 100);
    }
    fill("lumap-20261202-100000-2.part-0007.jsonl".into(), 1500);
    let died = "20261204-100000-4";
    fill(format!("lumap-{died}.jsonl"), 2000);
    std::fs::write(runs::path(dir, died, "died"), "").unwrap_or_default();
    // 9000 + 3600 + 2100 + 2100 + 2000 bytes; a cap of 15000 takes the two oldest that ended.
    runs::cap_total(dir, 15_000, runs::KEEP_DIED);
    let left: Vec<String> = runs::list(dir).into_iter().map(|r| r.id).collect();
    assert_eq!(
        left,
        [own, died, "20261205-100000-5"],
        "the oldest runs that ended go first, parts and all"
    );
    assert!(dir.join(format!("lumap-{own}.part-0001.jsonl")).is_file());
    assert!(!dir.join("lumap-20261202-100000-2.part-0007.jsonl").exists());
    // However small the cap, the running run and the run that died stay.
    runs::cap_total(dir, 0, runs::KEEP_DIED);
    let left: Vec<String> = runs::list(dir).into_iter().map(|r| r.id).collect();
    assert_eq!(left, [own, died]);
    // The way the app does it at its start: under the real cap nothing more goes.
    prune(dir, KEEP_FILES - 1);
    assert_eq!(runs::list(dir).len(), 2);
}
