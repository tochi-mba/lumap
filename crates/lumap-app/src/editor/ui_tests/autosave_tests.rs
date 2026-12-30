//! When lumap offers an autosave, and when there is none to offer.

use super::*;

/// Presses the window's own close button.
fn close_the_window(h: &mut Harness<'static, LumapApp>) {
    h.input_mut()
        .viewports
        .entry(egui::ViewportId::ROOT)
        .or_default()
        .events
        .push(egui::ViewportEvent::Close);
    h.step();
}

/// lumap started with no show named, its autosave due at once.
fn started(every: std::time::Duration) -> Harness<'static, LumapApp> {
    let mut h = harness(crate::editor::untitled_show());
    h.state_mut().editor.autosave = crate::autosave::Autosave::new(every);
    settle(&mut h);
    h
}

#[test]
fn opening_a_file_another_show_was_saved_over_says_whose_the_offered_work_is() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let theirs = dir.path().join("theirs.lumap.toml");
    let mut show = demo_project();
    show.name = "their show".into();
    show.save(&theirs).unwrap();
    show.name = "their unsaved work".into();
    show.save(&crate::autosave::autosave_path(&theirs)).unwrap();

    // Another show is saved over the file through Save As.
    let mine = dir.path().join("mine.lumap.toml");
    let mut other = demo_project();
    other.name = "my show".into();
    other.save(&mine).unwrap();
    let mut e = Editor::open(&mine).unwrap();
    e.save_as(&theirs).unwrap();

    // Opened again from the menu, it offers that work as the older show's.
    let mut h = harness(Editor::new(demo_project(), None));
    assert!(h.state_mut().perform(Pending::Open(theirs.clone())));
    settle(&mut h);
    assert!(h.query_by_label("Recover autosave?").is_some());
    assert!(h
        .query_by_label_contains(
            "Another show was saved over theirs.lumap.toml. This is the unsaved work of the show \
             that file held before."
        )
        .is_some());
    assert!(h
        .query_by_label_contains("lumap closed before the last changes")
        .is_none());
    click(&mut h, "Recover");
    assert_eq!(h.state().editor.project.name, "their unsaved work");
}

#[test]
fn opening_touching_nothing_and_closing_leaves_nothing_to_recover() {
    use lumap_core::params::ParamValue;
    use std::time::Duration;
    let _settings = settings_guard();
    let draft = config_dir().join("draft.lumap.toml.autosave");
    let _ = std::fs::remove_file(&draft);

    // Open, close, open: no file, no question.
    for _ in 0..2 {
        let mut h = started(Duration::ZERO);
        assert!(h.query_by_label("Recover autosave?").is_none());
        close_the_window(&mut h);
        assert!(h.state().editor.pending.is_none(), "nothing to save");
        assert!(!draft.exists());
    }

    // Edited and killed: the edit is offered at the next start.
    let mut h = started(Duration::ZERO);
    h.state_mut()
        .editor
        .set_param("/show/master", ParamValue::Number(0.4));
    settle(&mut h);
    h.state_mut().editor.flush_disk_writer();
    assert!(draft.exists());
    drop(h);
    let mut h = started(Duration::from_hours(1));
    assert!(h.query_by_label("Recover autosave?").is_some());
    click(&mut h, "Recover");
    assert_eq!(h.state().editor.project.master, 0.4);
    assert!(draft.exists(), "still the only copy");

    // Closing asks about the recovered edit, and "without saving" means it.
    close_the_window(&mut h);
    settle(&mut h);
    click(&mut h, "Cancel");
    assert!(draft.exists());
    close_the_window(&mut h);
    settle(&mut h);
    click(&mut h, "Quit without saving");
    assert!(h.state().close_confirmed);
    h.state_mut().editor.flush_disk_writer();
    assert!(!draft.exists());
    drop(h);

    // Discard at the start deletes the draft, so it is asked once and not at every start.
    demo_project().save(&draft).unwrap();
    let mut h = started(Duration::from_hours(1));
    click(&mut h, "Discard");
    h.state_mut().editor.flush_disk_writer();
    assert!(!draft.exists());
    let h = started(Duration::from_hours(1));
    assert!(h.query_by_label("Recover autosave?").is_none());
}

#[test]
fn unwritable_folder_backs_off_over_ten_minutes_falls_back_and_recovers() {
    use lumap_core::params::ParamValue;
    use std::time::{Duration, Instant};
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let show_dir = dir.path().join("readonly-show");
    std::fs::create_dir_all(&show_dir).unwrap();
    let show_path = show_dir.join("evening.lumap.toml");
    demo_project().save(&show_path).unwrap();

    // Make the real folder unwritable. On Windows, a read-only flag on a directory may still let
    // the file owner create files, so replace the folder path with a regular file if a probe
    // write succeeds, guaranteeing a genuine OS write failure without skipping the test.
    let mut perms = std::fs::metadata(&show_dir).unwrap().permissions();
    perms.set_readonly(true);
    let _ = std::fs::set_permissions(&show_dir, perms);
    let probe = show_dir.join(".probe-write");
    let readonly_blocks = std::fs::write(&probe, b"x").is_err();
    if !readonly_blocks {
        let _ = std::fs::remove_file(&probe);
        let mut perms = std::fs::metadata(&show_dir).unwrap().permissions();
        #[allow(clippy::permissions_set_readonly_false)]
        perms.set_readonly(false);
        let _ = std::fs::set_permissions(&show_dir, perms);
        std::fs::remove_dir_all(&show_dir).unwrap();
        std::fs::write(&show_dir, b"blocking-file").unwrap();
    }

    let mut h = harness(Editor::new(demo_project(), Some(show_path.clone())));
    h.state_mut().editor.autosave = crate::autosave::Autosave::new(Duration::ZERO);
    h.state_mut()
        .editor
        .set_param("/show/master", ParamValue::Number(0.37));

    // Step through 10 minutes (600 s) in 1-second frames.
    let t0 = Instant::now();
    let mut attempt_seconds = Vec::new();
    let mut notices_raised = 0usize;
    for s in 0..=600_u64 {
        let now = t0 + Duration::from_secs(s);
        let was_due = h.state().editor.autosave.due(h.state().editor.dirty, now);
        let _ = h.state_mut().editor.maybe_autosave(now);
        if was_due {
            h.state_mut().editor.flush_disk_writer();
            attempt_seconds.push(s);
        }
        if h.state_mut().editor.problem.take().is_some() {
            notices_raised += 1;
        }
    }

    // Attempts happen at: 0 (initial), 5, 15, 35, 75, 155, 315 (waits: 5, 10, 20, 40, 80, 160, 300).
    assert_eq!(attempt_seconds, vec![0, 5, 15, 35, 75, 155, 315]);
    assert_eq!(notices_raised, 1, "one notice, not one per frame");
    let notice = h.state().editor.autosave_notice().unwrap();
    assert!(notice.using_fallback);
    assert_eq!(notice.notice, crate::autosave::FALLBACK_NOTICE);

    // Fallback safety copy lives in lumap's settings folder and recoverable() finds it.
    let fb = crate::autosave::fallback_autosave_path(&show_path).unwrap();
    assert!(fb.is_file(), "fallback copy must exist in settings folder");
    assert_eq!(crate::autosave::recoverable(&show_path), Some(fb.clone()));
    assert_eq!(
        lumap_core::project::Project::load(&fb).unwrap().master,
        0.37
    );

    // During a live show, no notice card is shown, only a small status mark.
    h.state_mut().editor.show_mode = true;
    assert!(h.state().editor.autosave_notice().is_none());
    assert_eq!(
        h.state().editor.autosave_status_mark(),
        Some("safety copy in lumap's folder")
    );
    h.state_mut().editor.exit_show_mode();
    assert!(h.state().editor.autosave_notice().is_some());

    // *Try again* triggers immediately without losing notice while still failing.
    let _ = h
        .state_mut()
        .editor
        .retry_autosave_now(t0 + Duration::from_secs(320));
    h.state_mut().editor.flush_disk_writer();
    assert!(h.state().editor.autosave_notice().is_some());

    // *Save somewhere else...* clears the notice, deletes the fallback, and reports "Safety copy saved".
    let elsewhere = dir.path().join("elsewhere.lumap.toml");
    h.state_mut().editor.save_as(&elsewhere).unwrap();
    assert!(elsewhere.is_file());
    assert!(h.state().editor.autosave_notice().is_none());
    assert_eq!(h.state().editor.status, crate::autosave::SAVED_STATUS);
    assert!(!fb.exists(), "fallback cleaned up after saving elsewhere");
}

#[test]
fn writer_error_shows_next_step_in_status_line() {
    use lumap_core::params::ParamValue;
    use lumap_session::disk_writer::{safety_copy_failed_status, WriteHooks};
    use std::sync::Arc;
    use std::time::Duration;

    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let show_path = dir.path().join("full.lumap.toml");
    demo_project().save(&show_path).unwrap();

    let mut h = harness(Editor::open(&show_path).unwrap());
    h.state_mut().editor.autosave = crate::autosave::Autosave::new(Duration::ZERO);
    h.state_mut().editor.disk_writer.set_hooks(WriteHooks {
        write_autosave: Some(Arc::new(|_project, _target, _by| Err("disk full".into()))),
        ..WriteHooks::default()
    });
    h.state_mut()
        .editor
        .set_param("/show/master", ParamValue::Number(0.22));
    h.step();
    h.state_mut().editor.flush_disk_writer();
    settle(&mut h);

    let expected = safety_copy_failed_status("disk full");
    assert_eq!(h.state().editor.status, expected);
    assert!(h.query_by_label_contains(&expected).is_some());
}

#[test]
fn closing_with_slow_writer_shows_saving_and_leaves_whole_file() {
    use lumap_core::params::ParamValue;
    use lumap_session::disk_writer::{WriteHooks, SAVING_STATUS};
    use std::sync::Arc;
    use std::time::Duration;

    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let show_path = dir.path().join("closing.lumap.toml");
    demo_project().save(&show_path).unwrap();

    let mut h = harness(Editor::open(&show_path).unwrap());
    h.state_mut().editor.autosave = crate::autosave::Autosave::new(Duration::ZERO);
    h.state_mut().editor.disk_writer.set_hooks(WriteHooks {
        write_autosave: Some(Arc::new(|project, target, by| {
            std::thread::sleep(Duration::from_millis(750));
            crate::autosave::write(project, target, by).map_err(|err| err.to_string())
        })),
        ..WriteHooks::default()
    });
    h.state_mut()
        .editor
        .set_param("/show/master", ParamValue::Number(0.61));
    h.step();
    assert!(h.state().editor.disk_writer_busy());

    h.state_mut().close_confirmed = true;
    h.step();
    std::thread::sleep(Duration::from_millis(550));
    h.step();
    assert_eq!(h.state().editor.status, SAVING_STATUS);

    h.state_mut().editor.flush_disk_writer();
    let auto = crate::autosave::autosave_path(&show_path);
    assert!(auto.is_file());
    let loaded = lumap_core::project::Project::load(&auto).unwrap();
    assert!((loaded.master - 0.61).abs() < 1e-6);
}
