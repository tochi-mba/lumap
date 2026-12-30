//! Tests for the single ordered background writer thread (`crate::disk_writer`).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use crate::autosave::{self, Autosave};
use crate::disk_writer::{safety_copy_failed_status, WriteHooks};
use crate::state::keep::SETTLE_SECONDS;
use crate::state::Editor;
use lumap_core::params::{ParamAddress, ParamPatch, ParamValue};
use lumap_core::project::{demo_project, Project};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

fn saved_editor(dir: &Path, name: &str) -> (PathBuf, Editor) {
    let path = dir.join(name);
    demo_project().save(&path).unwrap();
    let mut e = Editor::open(&path).unwrap();
    e.autosave = Autosave::new(Duration::ZERO);
    (path, e)
}

#[test]
fn slow_writer_does_not_block_real_autosave_frames() {
    let dir = tempfile::tempdir().unwrap();
    let (path, mut e) = saved_editor(dir.path(), "slow.lumap.toml");
    let started = Arc::new(AtomicBool::new(false));
    let started_hook = Arc::clone(&started);
    let writes = Arc::new(AtomicUsize::new(0));
    let writes_hook = Arc::clone(&writes);

    e.disk_writer.set_hooks(WriteHooks {
        write_autosave: Some(Arc::new(move |project, target, by| {
            started_hook.store(true, Ordering::SeqCst);
            std::thread::sleep(Duration::from_millis(600));
            writes_hook.fetch_add(1, Ordering::SeqCst);
            autosave::write(project, target, by).map_err(|err| err.to_string())
        })),
        ..WriteHooks::default()
    });

    assert!(e.set_param("/show/master", ParamValue::Number(0.42)));
    let t0 = Instant::now();
    assert!(e.maybe_autosave(t0 + Duration::from_secs(1)));

    // Wait briefly so the worker has definitely entered the slow write.
    let wait_start = Instant::now();
    while !started.load(Ordering::SeqCst) && wait_start.elapsed() < Duration::from_millis(200) {
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(started.load(Ordering::SeqCst), "worker started slow write");

    // Drive many editor frames while the 600 ms write is still running.
    let frames_start = Instant::now();
    let mut frames = 0usize;
    while frames < 30 {
        assert!(!e.maybe_autosave(t0 + Duration::from_secs(1)));
        frames += 1;
    }
    let elapsed = frames_start.elapsed();
    assert!(
        elapsed < Duration::from_millis(250),
        "30 frames should not block behind a 600 ms writer (took {elapsed:?})"
    );
    assert!(e.disk_writer_busy(), "slow write is still in flight");

    // The flight registry must report the disk writer thread while busy.
    let threads = lumap_core::flight::threads(Instant::now());
    assert!(
        threads.iter().any(|t| t.name == "disk writer"),
        "expected 'disk writer' in flight threads: {threads:?}"
    );

    e.flush_disk_writer();
    assert_eq!(writes.load(Ordering::SeqCst), 1);
    let auto = autosave::autosave_path(&path);
    assert!(auto.is_file());
    assert!((Project::load(&auto).unwrap().master - 0.42).abs() < 1e-6);
}

#[test]
fn save_then_drop_autosave_leaves_no_autosave() {
    let dir = tempfile::tempdir().unwrap();
    let (path, mut e) = saved_editor(dir.path(), "fifo.lumap.toml");
    let order = Arc::new(Mutex::new(Vec::<&'static str>::new()));
    let order_w = Arc::clone(&order);
    let order_r = Arc::clone(&order);

    e.disk_writer.set_hooks(WriteHooks {
        write_autosave: Some(Arc::new(move |project, target, by| {
            std::thread::sleep(Duration::from_millis(120));
            order_w.lock().unwrap().push("write");
            autosave::write(project, target, by).map_err(|err| err.to_string())
        })),
        remove_file: Some(Arc::new(move |target| {
            order_r.lock().unwrap().push("remove");
            autosave::remove(target);
        })),
        ..WriteHooks::default()
    });

    assert!(e.set_param("/show/master", ParamValue::Number(0.31)));
    assert!(e.maybe_autosave(Instant::now() + Duration::from_secs(1)));
    // Queue delete while the write is still in flight.
    e.drop_autosave();
    e.flush_disk_writer();

    let auto = autosave::autosave_path(&path);
    assert!(
        !auto.exists(),
        "delete must never overtake the write before it"
    );
    assert_eq!(*order.lock().unwrap(), vec!["write", "remove"]);
}

#[test]
fn closing_with_write_in_flight_leaves_whole_readable_file() {
    let dir = tempfile::tempdir().unwrap();
    let (path, mut e) = saved_editor(dir.path(), "close.lumap.toml");

    e.disk_writer.set_hooks(WriteHooks {
        write_autosave: Some(Arc::new(|project, target, by| {
            std::thread::sleep(Duration::from_millis(150));
            autosave::write(project, target, by).map_err(|err| err.to_string())
        })),
        ..WriteHooks::default()
    });

    assert!(e.set_param("/show/master", ParamValue::Number(0.77)));
    assert!(e.maybe_autosave(Instant::now() + Duration::from_secs(1)));
    assert!(e.disk_writer_busy());

    // Dropping Editor acts as closing lumap: it must wait for the writer to finish.
    drop(e);

    let auto = autosave::autosave_path(&path);
    assert!(
        auto.is_file(),
        "in-flight autosave must finish before close"
    );
    let loaded = Project::load(&auto).expect("autosave must be whole valid TOML");
    assert!((loaded.master - 0.77).abs() < 1e-6);
}

#[test]
fn writer_error_sets_status_with_next_step() {
    let dir = tempfile::tempdir().unwrap();
    let (_path, mut e) = saved_editor(dir.path(), "err.lumap.toml");

    e.disk_writer.set_hooks(WriteHooks {
        write_autosave: Some(Arc::new(|_project, _target, _by| Err("disk full".into()))),
        ..WriteHooks::default()
    });

    assert!(e.set_param("/show/master", ParamValue::Number(0.55)));
    assert!(e.maybe_autosave(Instant::now() + Duration::from_secs(1)));
    e.flush_disk_writer();

    assert_eq!(e.status, safety_copy_failed_status("disk full"));
    assert!(e.problem.is_some());
}

#[test]
fn debounced_takeover_writes_once_after_settling() {
    let dir = tempfile::tempdir().unwrap();
    let room_file = dir.path().join("ambient-room.toml");
    let mut p = demo_project();
    p.ambient.enabled = true;
    p.ambient.presence.enabled = true;
    let mut e = Editor::new(p, None);
    e.use_room_file(room_file);
    e.fixed_clock_secs = Some(12.0 * 3600.0);

    let writes = Arc::new(AtomicUsize::new(0));
    let writes_hook = Arc::clone(&writes);
    e.disk_writer.set_hooks(WriteHooks {
        write_file: Some(Arc::new(move |path, _raw| {
            if path.file_name().and_then(|n| n.to_str()) == Some("ambient-override.toml") {
                writes_hook.fetch_add(1, Ordering::SeqCst);
            }
            Ok(())
        })),
        ..WriteHooks::default()
    });

    e.tick_show(0.0);
    // First change creates the override and writes immediately.
    assert!(e.ambient_settings(|a| a.level = 0.8));
    e.flush_disk_writer();
    let after_first = writes.load(Ordering::SeqCst);
    assert_eq!(after_first, 1);

    // Dragging the fader repeatedly within the settle window does not write every frame.
    writes.store(0, Ordering::SeqCst);
    for i in 1..=15_u32 {
        let level = 0.8 - f64::from(i) * 0.02;
        assert!(e.ambient_settings(|a| a.level = level));
        e.tick_show(f64::from(i) * 0.05);
    }
    e.disk_writer.flush();
    assert_eq!(
        writes.load(Ordering::SeqCst),
        0,
        "fader drag updates should coalesce until settled"
    );

    // Once the settle time passes, exactly one write is queued.
    e.tick_show(2.0);
    e.flush_disk_writer();
    assert_eq!(writes.load(Ordering::SeqCst), 1);
}

#[test]
fn write_kept_during_show_runs_off_draw_thread() {
    let dir = tempfile::tempdir().unwrap();
    let (path, mut e) = saved_editor(dir.path(), "live-keep.lumap.toml");
    let finished = Arc::new(AtomicBool::new(false));
    let finished_hook = Arc::clone(&finished);

    e.disk_writer.set_hooks(WriteHooks {
        write_autosave: Some(Arc::new(move |project, target, by| {
            std::thread::sleep(Duration::from_millis(250));
            let res = if by.is_empty() {
                project.save(target).map_err(|err| err.to_string())
            } else {
                autosave::write(project, target, by).map_err(|err| err.to_string())
            };
            finished_hook.store(true, Ordering::SeqCst);
            res
        })),
        ..WriteHooks::default()
    });

    e.enter_show_mode();
    let patch = ParamPatch {
        address: ParamAddress::parse("/output/left/blend/right/width").unwrap(),
        value: ParamValue::Number(0.35),
    };
    assert!(e.handle_control(&patch, 10.0));
    let start = Instant::now();
    assert!(e.write_kept(10.0 + SETTLE_SECONDS));
    assert!(
        start.elapsed() < Duration::from_millis(120),
        "write_kept during a show must not wait for the disk"
    );
    assert!(!finished.load(Ordering::SeqCst));

    e.flush_disk_writer();
    assert!(finished.load(Ordering::SeqCst));
    let saved = Project::load(&path).unwrap();
    assert!((saved.outputs[0].blend.right.width - 0.35).abs() < 1e-6);
}

#[test]
fn idle_dirty_draft_does_not_rewrite_autosave_every_ten_seconds() {
    let dir = tempfile::tempdir().unwrap();
    let (_path, mut e) = saved_editor(dir.path(), "idle.lumap.toml");
    e.autosave = Autosave::new(Duration::from_secs(10));
    let writes = Arc::new(AtomicUsize::new(0));
    let writes_hook = Arc::clone(&writes);

    e.disk_writer.set_hooks(WriteHooks {
        write_autosave: Some(Arc::new(move |project, target, by| {
            writes_hook.fetch_add(1, Ordering::SeqCst);
            autosave::write(project, target, by).map_err(|err| err.to_string())
        })),
        ..WriteHooks::default()
    });

    assert!(e.set_param("/show/master", ParamValue::Number(0.41)));
    let t0 = Instant::now();
    assert!(e.maybe_autosave(t0 + Duration::from_secs(11)));
    e.flush_disk_writer();
    assert_eq!(writes.load(Ordering::SeqCst), 1);

    // Unchanged dirty project must advance the timer without rewriting disk.
    assert!(!e.maybe_autosave(t0 + Duration::from_secs(22)));
    assert!(!e.maybe_autosave(t0 + Duration::from_secs(33)));
    e.flush_disk_writer();
    assert_eq!(writes.load(Ordering::SeqCst), 1);

    // A new edit triggers a fresh autosave on the next due tick.
    assert!(e.set_param("/show/master", ParamValue::Number(0.58)));
    assert!(e.maybe_autosave(t0 + Duration::from_secs(44)));
    e.flush_disk_writer();
    assert_eq!(writes.load(Ordering::SeqCst), 2);
}
