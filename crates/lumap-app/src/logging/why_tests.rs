//! Tests of the verdict: made-up runs as JSON lines, and what is read out of each.

use super::why::*;
use lumap_core::flight;
use serde_json::json;
use serde_json::Value;

/// One JSON line at `ms` into the run.
pub fn line(ms: u64, level: &str, event: &str, msg: &str, more: &Value) -> String {
    let mut object = json!({
        "t": format!("2026-12-20T03:{:02}:{:02}.{:03}Z", 20 + ms / 60_000, ms / 1000 % 60, ms % 1000),
        "run": "20261220-032000-4711",
        "ms": ms,
        "frame": ms / 16,
        "level": level,
        "part": "lumap::flight",
        "thread": "main",
        "event": event,
        "msg": msg,
    });
    if let (Value::Object(object), Value::Object(more)) = (&mut object, more) {
        for (k, v) in more {
            object.insert(k.clone(), v.clone());
        }
    }
    object.to_string()
}

fn beat(ms: u64, more: &Value) -> String {
    let mut all = json!({
        "frames": 60, "frame_ms": 16.6, "slowest_ms": 18.0, "part": "the panels",
        "part_ms": 3.0, "on_air": true, "slow_frames": 0, "missed": 0, "missed_by": "",
        "cpu": 6.0, "machine_cpu": 14.0, "others_cpu": 8.0, "mem_mb": 410, "free_mb": 9000,
        "q_content": 0, "log_dropped": 0, "stuck_part": "", "stuck_ms": 0,
    });
    if let (Value::Object(all), Value::Object(more)) = (&mut all, more) {
        for (k, v) in more {
            all.insert(k.clone(), v.clone());
        }
    }
    line(ms, "INFO", flight::HEARTBEAT, "60 frames", &all)
}

/// A show that starts and runs for `seconds`, a heartbeat each second.
pub fn show(seconds: u64) -> Vec<String> {
    let mut lines = vec![
        line(
            5,
            "INFO",
            flight::RUN_STARTED,
            "lumap 0.16.0 (editor) on windows x86_64",
            &json!({"version": "0.16.0", "kind": "editor", "os": "windows",
                "os_version": "Windows 11 Pro", "cpus": 8, "memory_mb": 16_000}),
        ),
        line(
            900,
            "INFO",
            flight::RUN_GPU,
            "drawing with Fake GPU",
            &json!({"adapter": "Fake GPU", "backend": "Dx12"}),
        ),
        line(
            950,
            "INFO",
            flight::SHOW_OPENED,
            "the show friday.lumap.toml is open",
            &json!({"show": "friday.lumap.toml", "projectors": 2, "surfaces": 3, "sources": 4}),
        ),
        line(
            990,
            "INFO",
            flight::SHOW_STARTED,
            "the show is live",
            &json!({}),
        ),
    ];
    lines.extend((1..=seconds).map(|s| beat(s * 1000, &json!({}))));
    lines
}

fn read(lines: &[String], alive: bool) -> Verdict {
    verdict("20261220-032000-4711", &lines.join("\n"), alive)
}

#[test]
fn a_run_that_ends_cleanly() {
    let mut lines = show(30);
    lines.push(line(
        30_500,
        "INFO",
        flight::RUN_ENDED,
        "lumap ended",
        &json!({"ok": true, "lasted_ms": 30_500}),
    ));
    let v = read(&lines, false);
    assert_eq!(v.ending, Ending::Clean);
    assert!(v
        .summary
        .starts_with("The run ended cleanly at 2026-12-20T03:20:30.500Z"));
    assert!(v.cannot_tell.is_empty(), "{:?}", v.cannot_tell);
    assert_eq!((v.errors, v.hangs, v.slow_frames), (0, 0, 0));
    assert!(v.panic.is_none() && v.hang.is_none() && v.first_error.is_none());
    assert_eq!(v.about["version"], "0.16.0");
    assert_eq!(v.about["gpu_adapter"], "Fake GPU");
    assert_eq!(v.about["show"], "friday.lumap.toml");
    assert!((v.lasted_s - 30.5).abs() < 1e-9);
    let load = v.load_at_end.clone().unwrap_or_else(|| panic!("no load"));
    assert_eq!(load.heartbeats, 10);
    assert!((load.lumap_cpu - 6.0).abs() < 1e-9 && (load.others_cpu - 8.0).abs() < 1e-9);
    assert!(!v.starved);
    // Heartbeats are summed up, not listed.
    assert_eq!(v.last_events.len(), 5, "{:?}", v.last_events);
    let text = v.text();
    assert!(
        text.starts_with("Run 20261220-032000-4711: ended cleanly\n"),
        "{text}"
    );
    assert!(text.contains("What ran: lumap 0.16.0 (editor) on Windows 11 Pro, 8 processors"));
    assert!(text.contains("Graphics: Fake GPU (Dx12)"), "{text}");
    assert!(!text.contains("cannot tell"), "{text}");
    // It says the same as JSON.
    let as_json = serde_json::to_value(&v).unwrap_or_default();
    assert_eq!(as_json["ending"], "clean");
    assert_eq!(as_json["load_at_end"]["heartbeats"], 10);
    // A run that ends by saying what went wrong is not a clean one.
    if let Some(last) = lines.last_mut() {
        *last = line(
            30_500,
            "WARN",
            flight::RUN_ENDED,
            "lumap ended with an error: no such show",
            &json!({"ok": false}),
        );
    }
    let v = read(&lines, false);
    assert_eq!(v.ending, Ending::EndedWithError);
    assert!(v.summary.contains("no such show"), "{}", v.summary);
}

#[test]
fn a_run_that_panics() {
    let mut lines = show(12);
    lines.push(line(
        12_100,
        "INFO",
        flight::CUE_GO,
        "GO: Intro",
        &json!({"cue": "c1"}),
    ));
    lines.push(line(
        12_300,
        "ERROR",
        flight::RUN_PANIC,
        "thread 'main' panicked: index out of bounds: the len is 3\n   0: std::backtrace\n   1: lumap::frame",
        &json!({"panicked_thread": "main", "place": "frame.rs:120"}),
    ));
    let v = read(&lines, false);
    assert_eq!(v.ending, Ending::Panic);
    let panic = v.panic.clone().unwrap_or_else(|| panic!("no panic"));
    assert_eq!(panic.place, "frame.rs:120");
    assert_eq!(
        panic.message,
        "thread 'main' panicked: index out of bounds: the len is 3"
    );
    assert!(
        v.summary.contains("panicked at frame.rs:120"),
        "{}",
        v.summary
    );
    let first = v.first_error.clone().unwrap_or_else(|| panic!("no error"));
    assert_eq!(first.event, "run.panic");
    assert_eq!(first.before.len(), 5);
    assert!(
        first.before[4].contains("cue.go GO: Intro"),
        "{:?}",
        first.before
    );
    assert!(v.cannot_tell.iter().any(|g| g.contains("after the panic")));
    assert!(v
        .text()
        .contains("First error: 2026-12-20T03:20:12.300Z run.panic"));
    // A marker somebody still holds does not make a panic a run that goes on.
    assert_eq!(read(&lines, true).ending, Ending::Panic);
}

#[test]
fn a_run_that_hangs_and_is_then_killed() {
    // The case this was built for: a frame stands still, nothing panics, and 86 seconds
    // later the run is ended from outside.
    let mut lines = show(60);
    lines.push(line(
        62_000,
        "ERROR",
        flight::RUN_HANG,
        "lumap has stood still for 2.0 s in the camera, scans, vision and the companion",
        &json!({"part": "the camera, scans, vision and the companion", "for_ms": 2000,
            "threads": "content: waiting for work (2.1 s); camera reader: waiting for a picture (61.0 s)"}),
    ));
    let stuck = json!({"frames": 0, "cpu": 0.4, "stuck_part": "the camera, scans, vision and the companion", "stuck_ms": 3000});
    lines.extend((63..=148).map(|s| beat(s * 1000, &stuck)));
    let v = read(&lines, false);
    assert_eq!(v.ending, Ending::HangThenKilled);
    let hang = v.hang.clone().unwrap_or_else(|| panic!("no hang"));
    assert!(!hang.came_back);
    assert_eq!(hang.part, "the camera, scans, vision and the companion");
    assert!((hang.seconds - 88.0).abs() < 1e-9, "{}", hang.seconds);
    assert_eq!(hang.cores_busy, Some(0.03));
    assert!(hang
        .threads
        .contains("camera reader: waiting for a picture"));
    assert!(v.summary.contains("never came back"), "{}", v.summary);
    assert!(
        v.summary.contains("waiting for something outside"),
        "{}",
        v.summary
    );
    assert!(v
        .cannot_tell
        .iter()
        .any(|g| g.contains("Who or what ended")));
    assert!(v
        .cannot_tell
        .iter()
        .any(|g| g.contains("another thread's stack")));
    assert!(v.text().contains("it never came back"));
    // While somebody holds the marker, the same file is a run that is still stuck.
    assert_eq!(read(&lines, true).ending, Ending::StillRunning);
    // A stuck lumap that keeps a processor busy is computing, not waiting.
    let spinning: Vec<String> = lines
        .iter()
        .map(|l| l.replace("\"cpu\":0.4", "\"cpu\":12.5"))
        .collect();
    let v = read(&spinning, false);
    assert_eq!(v.hang.and_then(|h| h.cores_busy), Some(1.0));
    assert!(
        v.summary.contains("computing, not waiting"),
        "{}",
        v.summary
    );
    // A hang that ends is not how the run ended.
    let mut came_back = show(60);
    came_back.push(lines[64].clone());
    came_back.push(line(
        65_500,
        "WARN",
        flight::RUN_HANG_ENDED,
        "lumap is back",
        &json!({"part": "the camera, scans, vision and the companion", "lasted_ms": 5500}),
    ));
    came_back.push(line(
        70_000,
        "INFO",
        flight::RUN_ENDED,
        "lumap ended",
        &json!({"ok": true}),
    ));
    let v = read(&came_back, false);
    assert_eq!((v.ending, v.hangs), (Ending::Clean, 1));
    let hang = v.hang.unwrap_or_else(|| panic!("no hang"));
    assert!(hang.came_back && (hang.seconds - 5.5).abs() < 1e-9);
    // The sampler alone saw the frame stand still: still a hang.
    let mut silent = show(10);
    silent.push(beat(11_000, &stuck));
    let v = read(&silent, false);
    assert_eq!(v.ending, Ending::HangThenKilled);
    assert!(
        v.summary.contains("The hang watch itself wrote nothing"),
        "{}",
        v.summary
    );
}

#[test]
fn a_run_that_is_killed_outright_or_still_runs_or_restarts() {
    let lines = show(20);
    let v = read(&lines, false);
    assert_eq!(v.ending, Ending::Killed);
    assert!(v
        .summary
        .contains("stopped without a word after 2026-12-20T03:20:20.000Z"));
    assert!(v.cannot_tell.iter().any(|g| g.contains("Event Viewer")));
    assert_eq!(read(&lines, true).ending, Ending::StillRunning);
    let mut restarted = show(20);
    restarted.push(line(
        20_400,
        "ERROR",
        flight::RUN_RESTARTING,
        "a live show is stuck; starting lumap again",
        &json!({"why": "a live show is stuck"}),
    ));
    let v = read(&restarted, false);
    assert_eq!(v.ending, Ending::Restarted);
    assert!(v.summary.contains("a live show is stuck"), "{}", v.summary);
    // One of a thing is said as one.
    let said = v.text();
    assert!(said.contains("; 1 error, 0 warnings\n"), "{said}");
    assert!(said.contains("(2 projectors, 4 sources)"), "{said}");
    // The new lumap could not be started: the run went on, and then it was killed.
    let mut failed = restarted.clone();
    failed.push(line(
        20_450,
        "ERROR",
        flight::LOG,
        "could not start lumap again: access is denied",
        &json!({}),
    ));
    failed.extend((21..=30).map(|s| beat(s * 1000, &json!({}))));
    let v = read(&failed, false);
    assert_eq!(v.ending, Ending::Killed, "{}", v.summary);
    // A heartbeat already queued, written before the process ended, changes nothing.
    restarted.push(line(
        20_410,
        "DEBUG",
        flight::HEARTBEAT,
        "60 frames",
        &json!({}),
    ));
    assert_eq!(read(&restarted, false).ending, Ending::Restarted);
    // A command leaves no heartbeat, and the verdict says what that hides.
    let command = [line(
        3,
        "INFO",
        flight::RUN_STARTED,
        "lumap 0.16.0 (render)",
        &json!({"kind": "render"}),
    )];
    // Before the app has asked the system about itself, the verdict says less, not "?".
    let said = read(&command, false).text();
    assert!(
        said.contains("What ran: lumap ? (render) on ?, ? processors\n"),
        "{said}"
    );
    let mut app = command.to_vec();
    app.push(line(
        400,
        "INFO",
        flight::RUN_MACHINE,
        "on Windows 11 Pro",
        &json!({"os_version": "Windows 11 Pro", "cpus": 8, "memory_mb": 32_000}),
    ));
    let said = read(&app, false).text();
    assert!(
        said.contains("on Windows 11 Pro, 8 processors, 32000 MB of memory\n"),
        "{said}"
    );
    let v = read(&command, false);
    assert!(v.load_at_end.is_none());
    assert!(v.cannot_tell.iter().any(|g| g.contains("no heartbeat")));
    assert_eq!(kind_of(&command.join("\n")).as_deref(), Some("render"));
    assert_eq!(kind_of(&lines.join("\n")).as_deref(), Some("editor"));
    assert_eq!(kind_of("not json"), None);
}

#[test]
fn a_heavy_source_and_a_starved_machine_are_named() {
    let mut lines = show(5);
    let slow = |ms: u64, passed_over: u64| {
        line(
            ms,
            "WARN",
            flight::FRAME_SLOW,
            "a frame took 52 ms (budget 33): the show 44 ms; heaviest sources: Aurora 41.6 ms",
            &json!({"part": "the show", "part_ms": 44.0, "took_ms": 52.0, "budget_ms": 33.3,
                "source1": "Aurora", "source1_ms": 41.6, "source2": "Clock", "source2_ms": 1.2,
                "source3": "", "source3_ms": 0.0, "passed_over": passed_over, "on_air": true}),
        )
    };
    lines.push(slow(5_100, 0));
    lines.push(slow(6_100, 19));
    // Seven builds beside lumap: everything else has the processors.
    let starved = json!({"frames": 22, "frame_ms": 45.0, "cpu": 5.0, "machine_cpu": 98.0,
        "others_cpu": 93.0, "missed": 30, "missed_by": "left=30"});
    lines.extend((7..=18).map(|s| beat(s * 1000, &starved)));
    let v = read(&lines, false);
    assert_eq!(v.slow_frames, 21);
    assert_eq!(v.slowest_sources[0].name, "Aurora");
    assert!((v.slowest_sources[0].worst_ms - 41.6).abs() < 1e-9);
    assert_eq!(v.slowest_sources[0].times, 2);
    assert_eq!(v.slowest_sources[1].name, "Clock");
    assert_eq!(v.slowest_parts[0].name, "the show");
    assert_eq!(v.missed_pictures, 360);
    assert_eq!(v.missed_by, "left=30");
    assert!(v.starved);
    assert!(
        v.summary
            .contains("Other programs used 93 % of the processors at the end (lumap 5 %)"),
        "{}",
        v.summary
    );
    assert_eq!(v.warnings, 2);
    let text = v.text();
    assert!(
        text.contains("Slowest sources: Aurora 42 ms (2 times), Clock 1 ms (2 times)"),
        "{text}"
    );
    assert!(
        text.contains("Speed: 21 slow frames, 360 missed pictures (left=30)"),
        "{text}"
    );
    assert!(text.contains("(lumap was short of processor)"), "{text}");
}

#[test]
fn dropped_and_cut_off_lines_are_owned_up_to_and_an_empty_file_is_unknown() {
    let mut lines = show(3);
    lines.push(line(
        3_200,
        "WARN",
        flight::LOG_DROPPED,
        "40 log lines were dropped",
        &json!({"dropped": 40}),
    ));
    lines.push("{\"t\":\"2026-12-20T03:20:03.300Z\",\"run\":\"2026".to_string());
    let v = read(&lines, false);
    assert_eq!((v.dropped_lines, v.unreadable_lines), (40, 1));
    assert!(v.cannot_tell.iter().any(|g| g.contains("40 dropped lines")));
    assert!(v
        .cannot_tell
        .iter()
        .any(|g| g.contains("What 1 unreadable line said")));
    let empty = verdict("r", "\n\n", false);
    assert_eq!(empty.ending, Ending::Unknown);
    assert_eq!(empty.summary, "The file has no line that can be read.");
    assert!(empty.started_at.is_none() && empty.last_events.is_empty());
    assert!(empty.text().contains("left nothing readable"));
}

#[test]
fn the_last_minute_only_and_the_first_error_s_lead_up() {
    let mut lines = show(0);
    for i in 0..300_u64 {
        lines.push(line(
            2_000 + i * 1000,
            "DEBUG",
            flight::LOG,
            &format!("step {i}"),
            &json!({}),
        ));
    }
    lines.push(line(
        302_000,
        "ERROR",
        flight::SOURCE_FAILED,
        "cannot open the film",
        &json!({}),
    ));
    lines.push(line(302_100, "ERROR", flight::LOG, "and again", &json!({})));
    let v = read(&lines, false);
    assert_eq!(v.errors, 2);
    let first = v.first_error.clone().unwrap_or_else(|| panic!("no error"));
    assert_eq!(first.msg, "cannot open the film");
    assert_eq!(first.before.len(), 5);
    assert!(
        first.before[4].ends_with("log step 299"),
        "{:?}",
        first.before
    );
    // Steps 241 to 299 are within a minute of the last line, and the two errors.
    assert_eq!(v.last_events.len(), 61, "{:?}", &v.last_events[..2]);
    assert!(
        v.last_events[0].ends_with("log step 241"),
        "{}",
        v.last_events[0]
    );
    assert!(
        v.last_events[0].starts_with("03:24:03.000 DEBUG"),
        "{}",
        v.last_events[0]
    );
}

#[test]
fn a_hang_between_frames_is_told_as_one_and_not_as_a_part_of_a_frame() {
    let mut lines = show(10);
    lines.push(line(
        12_000,
        "ERROR",
        flight::RUN_HANG,
        "lumap has stood still for 2.5 s between frames",
        &json!({"part": crate::watchdog::BETWEEN_FRAMES, "for_ms": 2500, "threads": ""}),
    ));
    let v = read(&lines, false);
    assert_eq!(v.ending, Ending::HangThenKilled);
    assert!(
        v.summary.contains("lumap stood still between frames from"),
        "{}",
        v.summary
    );
    assert!(!v.text().contains("in between frames"), "{}", v.text());
}
