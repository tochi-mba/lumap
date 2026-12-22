//! A show whose folder cannot be written: the safety copy is tried again after a growing wait
//! and not on every frame, it is kept in lumap's own folder meanwhile, and it is said once.

use super::{save_words, CANNOT, SAVED_AGAIN};
use crate::autosave::{self, Autosave};
use crate::state::*;
use lumap_core::params::{ParamAddress, ParamPatch, ParamValue};
use lumap_core::project::{demo_project, ProjectError};
use std::time::Duration;

/// One frame of the editor's clock in these tests.
const FRAME: Duration = Duration::from_millis(20);

/// An editor on a show in a folder that cannot be made, on any system and for any user: a file
/// is where the folder should be. Edited, with its autosave clock started at the time returned.
fn in_a_folder_that_cannot_be_written(dir: &Path) -> (Editor, PathBuf, Instant) {
    std::fs::write(dir.join("shows"), "a file, not a folder").unwrap();
    let path = dir.join("shows").join("show.lumap.toml");
    let mut e = Editor::new(demo_project(), Some(path.clone()));
    assert!(e.edit(|p| p.name = "unsaved work".into()));
    let start = Instant::now();
    e.autosave = Autosave::new(autosave::DEFAULT_INTERVAL);
    e.autosave.mark_saved(start);
    (e, path, start)
}

/// Steps `e` through `length` of frames from `start`, as the window does, taking each notice
/// the way the window takes it. Returns the seconds at which the show's folder was tried and
/// the notices shown.
fn run(
    e: &mut Editor,
    start: Instant,
    from: Duration,
    length: Duration,
) -> (Vec<u64>, Vec<String>) {
    let mut tried_at = Vec::new();
    let mut notices = Vec::new();
    let mut tries = e.safety.as_ref().map_or(0, |t| t.tries);
    let mut at = from;
    while at <= from + length {
        e.maybe_autosave(start + at);
        let now = e.safety.as_ref().map_or(0, |t| t.tries);
        if now != tries {
            tries = now;
            tried_at.push(at.as_secs());
        }
        notices.extend(e.problem.take());
        at += FRAME;
    }
    (tried_at, notices)
}

#[test]
fn a_folder_that_cannot_be_written_is_tried_after_a_growing_wait_and_said_once() {
    let dir = tempfile::tempdir().unwrap();
    let (mut e, path, start) = in_a_folder_that_cannot_be_written(dir.path());
    let (tried_at, notices) = run(&mut e, start, Duration::ZERO, Duration::from_mins(10));
    // 30 000 frames, seven tries: the waits are 5, 10, 20, 40, 80, 160 and then 300 seconds,
    // taken at the autosave that is next due.
    assert_eq!(tried_at, [10, 20, 30, 50, 90, 170, 330]);
    assert_eq!(notices.len(), 1, "one notice, not one a frame: {notices:?}");
    assert!(notices[0].starts_with(CANNOT), "{}", notices[0]);
    assert!(notices[0].contains("Your work is still open"));
    assert!(
        notices[0].contains("Save As"),
        "a next step: {}",
        notices[0]
    );
    assert_eq!(e.safety_notice().as_deref(), Some(notices[0].as_str()));
    let trouble = e.safety.clone().unwrap();
    assert_eq!(trouble.beside, autosave::autosave_path(&path));
    assert!(!trouble.why.is_empty());

    // The work is in lumap's own folder, and found there after a restart.
    let kept = autosave::fallback_path(&path).unwrap();
    assert_eq!(trouble.kept_in.as_ref(), Some(&kept));
    assert_eq!(e.autosaved.as_ref(), Some(&kept));
    assert_eq!(Project::load(&kept).unwrap().name, "unsaved work");
    assert_eq!(autosave::recoverable(&path), Some(kept.clone()));
    let mut again = Editor::new(demo_project(), Some(path.clone()));
    again.offer_recovery(kept.clone());
    assert!(again.recover());
    assert_eq!(again.project.name, "unsaved work");

    // The folder comes back: the copy goes beside the show again and the notice goes.
    std::fs::remove_file(dir.path().join("shows")).unwrap();
    std::fs::create_dir(dir.path().join("shows")).unwrap();
    assert!(e.edit(|p| p.name = "later work".into()));
    let (tried_at, notices) = run(
        &mut e,
        start,
        Duration::from_mins(10) + FRAME,
        Duration::from_secs(40),
    );
    assert!(tried_at.is_empty() && notices.is_empty());
    assert!(e.safety.is_none());
    assert_eq!(e.safety_notice(), None);
    assert_eq!(e.status, SAVED_AGAIN);
    let beside = autosave::autosave_path(&path);
    assert_eq!(Project::load(&beside).unwrap().name, "later work");
    assert_eq!(e.autosaved.as_ref(), Some(&beside));
    assert!(
        !kept.exists(),
        "the copy in lumap's own folder is done with"
    );
}

#[test]
fn try_again_does_not_wait_and_a_save_elsewhere_ends_the_notice() {
    let dir = tempfile::tempdir().unwrap();
    let (mut e, path, start) = in_a_folder_that_cannot_be_written(dir.path());
    assert!(e.maybe_autosave(start + Duration::from_secs(10)));
    assert_eq!(e.safety.as_ref().unwrap().tries, 1);
    // Asked for: tried at once, though the wait is not over.
    assert!(e.retry_safety_copy(start + Duration::from_secs(11)));
    assert_eq!(e.safety.as_ref().unwrap().tries, 2);
    let kept = autosave::fallback_path(&path).unwrap();
    assert!(kept.is_file());
    // Saved somewhere that can be written: nothing is wrong any more, and nothing is left.
    let other = dir.path().join("elsewhere").join("show.lumap.toml");
    e.save_as(&other).unwrap();
    assert!(e.safety.is_none());
    assert!(!kept.exists());
    assert_eq!(autosave::recoverable(&other), None);
    // Nothing to write: asking again does nothing.
    assert!(!e.retry_safety_copy(start + Duration::from_secs(12)));
}

#[test]
fn with_nowhere_to_keep_the_copy_it_is_still_not_tried_every_frame() {
    let dir = tempfile::tempdir().unwrap();
    let (mut e, path, start) = in_a_folder_that_cannot_be_written(dir.path());
    // The file in lumap's own folder is somebody's unsaved work, still on offer: not written over.
    let kept = autosave::fallback_path(&path).unwrap();
    autosave::write(&demo_project(), &kept, "another lumap").unwrap();
    e.offer_recovery(kept.clone());
    let (tried_at, notices) = run(&mut e, start, Duration::ZERO, Duration::from_mins(10));
    assert_eq!(tried_at, [10, 15, 25, 45, 85, 165, 325]);
    assert_eq!(notices.len(), 1, "{notices:?}");
    assert!(notices[0].contains("not kept anywhere"), "{}", notices[0]);
    assert!(e.autosave.failing());
    assert_eq!(e.autosaved, None);
    assert_eq!(
        autosave::written_by(&kept).as_deref(),
        Some("another lumap")
    );
    // The offer is answered: the copy is kept from then on, and the words change once.
    e.discard_recovery();
    let (_, notices) = run(
        &mut e,
        start,
        Duration::from_mins(10) + FRAME,
        Duration::from_mins(6),
    );
    assert_eq!(notices.len(), 1, "{notices:?}");
    assert!(notices[0].contains("lumap's own folder"), "{}", notices[0]);
    assert_eq!(e.autosaved.as_ref(), Some(&kept));
    assert!(!e.autosave.failing());
    e.drop_autosave();
}

#[test]
fn the_notice_waits_until_the_show_is_over() {
    let dir = tempfile::tempdir().unwrap();
    let (mut e, _path, start) = in_a_folder_that_cannot_be_written(dir.path());
    e.show_mode = true;
    e.status = "live".into();
    e.keep_unsaved();
    assert!(e.safety.is_some());
    assert_eq!(e.problem, None, "nothing over the show");
    assert_eq!(e.status, "live");
    e.maybe_autosave(start + Duration::from_mins(1));
    assert_eq!(e.safety.as_ref().unwrap().tries, 1, "not tried in the show");
    // Asked for by hand, a show is still no time for it.
    assert!(!e.retry_safety_copy(start + Duration::from_mins(1)));
    e.show_mode = false;
    e.maybe_autosave(start + Duration::from_mins(2));
    assert!(e.problem.take().is_some_and(|p| p.starts_with(CANNOT)));
    e.drop_autosave();
}

#[test]
fn a_read_only_folder_keeps_the_copy_in_lumaps_own_folder() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("shows");
    std::fs::create_dir(&folder).unwrap();
    let path = folder.join("show.lumap.toml");
    demo_project().save(&path).unwrap();
    let mut perms = std::fs::metadata(&folder).unwrap().permissions();
    perms.set_readonly(true);
    std::fs::set_permissions(&folder, perms.clone()).unwrap();
    // Not every system or user is stopped by a read-only folder (an administrator is not):
    // there a folder where the copy should go stops it, so what is checked is never skipped.
    if std::fs::write(folder.join("probe"), "x").is_ok() {
        std::fs::create_dir_all(autosave::autosave_path(&path).join("in the way")).unwrap();
    }
    let mut e = Editor::open(&path).unwrap();
    assert!(e.edit(|p| p.name = "unsaved work".into()));
    let now = Instant::now();
    let wrote = e.maybe_autosave(now + Duration::from_mins(1));
    let quiet = e.problem.is_none();
    e.maybe_autosave(now + Duration::from_mins(2));
    #[allow(clippy::permissions_set_readonly_false)]
    perms.set_readonly(false);
    std::fs::set_permissions(&folder, perms).unwrap();
    assert!(wrote);
    assert!(quiet, "failing once, with the work kept, is not said");
    let kept = autosave::fallback_path(&path).unwrap();
    assert_eq!(e.autosaved.as_ref(), Some(&kept));
    assert_eq!(autosave::recoverable(&path), Some(kept));
    assert!(e.status.starts_with(CANNOT), "{}", e.status);
    e.drop_autosave();
}

#[test]
fn a_save_that_is_refused_says_what_to_do() {
    let path = Path::new("/shows/show.lumap.toml");
    let held = ProjectError::Io(std::io::Error::new(
        std::io::ErrorKind::PermissionDenied,
        "access denied",
    ));
    let said = save_words(path, &held);
    assert!(said.contains("show.lumap.toml"), "{said}");
    assert!(said.contains("in use by another program"), "{said}");
    assert!(
        said.contains("press Save again, or save somewhere else"),
        "{said}"
    );
    let other = ProjectError::Parse("bad".into());
    assert_eq!(save_words(path, &other), other.to_string());
}

#[test]
fn work_brought_back_from_lumaps_own_folder_leaves_the_copy_beside_the_show_aside() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("show.lumap.toml");
    demo_project().save(&path).unwrap();
    // A lumap that ended: an older copy beside the show, and the later one in lumap's folder.
    let (beside, kept) = (
        autosave::autosave_path(&path),
        autosave::fallback_path(&path).unwrap(),
    );
    let mut work = demo_project();
    work.name = "older".into();
    autosave::write(&work, &beside, "ended").unwrap();
    work.name = "later".into();
    autosave::write(&work, &kept, "ended").unwrap();

    let mut e = Editor::open(&path).unwrap();
    e.offer_recovery(autosave::recoverable(&path).unwrap());
    assert!(e.recover());
    assert_eq!(e.project.name, "later");
    // The folder can be written again: this editor's copy is beside the show, and the one that
    // was there is set aside, as the lumap that wrote it may have written it since.
    assert!(e.maybe_autosave(Instant::now() + Duration::from_mins(1)));
    assert_eq!(e.autosaved.as_ref(), Some(&beside));
    assert_eq!(Project::load(&beside).unwrap().name, "later");
    assert!(!kept.exists(), "not offered again as older work");
    let aside = autosave::other_path(&path, 1);
    assert_eq!(Project::load(&aside).unwrap().name, "older");
    e.save().unwrap();
    assert!(!beside.exists());
    assert_eq!(autosave::recoverable(&path), Some(aside));
}

#[test]
fn newer_work_of_a_lumap_still_running_is_never_written_over_or_deleted() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("show.lumap.toml");
    demo_project().save(&path).unwrap();
    let beside = autosave::autosave_path(&path);
    let kept = autosave::fallback_path(&path).unwrap();
    let mut theirs = demo_project();
    theirs.name = "theirs".into();
    autosave::write(&theirs, &kept, "still running").unwrap();
    let mut e = Editor::open(&path).unwrap();
    e.offer_recovery(kept.clone());
    assert!(e.recover());
    assert!(
        e.wrote_autosave(&kept),
        "unchanged since: all of it is here"
    );

    // The lumap that wrote it goes on, in both places.
    theirs.name = "theirs, newer".into();
    autosave::write(&theirs, &kept, "still running").unwrap();
    autosave::write(&theirs, &beside, "still running").unwrap();
    assert!(!e.wrote_autosave(&kept) && !e.wrote_autosave(&beside));
    assert!(e.maybe_autosave(Instant::now() + Duration::from_mins(1)));
    e.save().unwrap();
    let aside = autosave::other_path(&path, 1);
    for theirs in [&kept, &aside] {
        assert_eq!(Project::load(theirs).unwrap().name, "theirs, newer");
    }
    std::fs::remove_file(&kept).unwrap();
}

#[test]
fn another_windows_copy_that_would_not_move_is_kept_and_this_ones_goes_to_lumaps_folder() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("show.lumap.toml");
    demo_project().save(&path).unwrap();
    let beside = autosave::autosave_path(&path);
    autosave::write(&demo_project(), &beside, "another lumap").unwrap();
    let bytes = std::fs::read(&beside).unwrap();
    let mut e = Editor::open(&path).unwrap();
    assert!(e.edit(|p| p.name = "mine".into()));
    // What is written once the folder refused to move it.
    let file = e.project.clone();
    let went = e.write_safety_copy(&file, &beside, Instant::now()).unwrap();
    assert_eq!(Some(&went), autosave::fallback_path(&path).as_ref());
    assert_eq!(Project::load(&went).unwrap().name, "mine");
    assert_eq!(std::fs::read(&beside).unwrap(), bytes, "not written over");
    e.drop_autosave();
    assert!(!went.exists(), "given up, wherever it was kept");
    assert_eq!(std::fs::read(&beside).unwrap(), bytes);
}

#[test]
fn another_windows_copy_that_cannot_make_way_is_not_tried_every_frame() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("show.lumap.toml");
    demo_project().save(&path).unwrap();
    for taken in autosave::other_paths(&path) {
        std::fs::write(taken, "somebody's").unwrap();
    }
    let beside = autosave::autosave_path(&path);
    let mut theirs = demo_project();
    theirs.name = "theirs".into();
    autosave::write(&theirs, &beside, "another lumap").unwrap();
    let mut e = Editor::open(&path).unwrap();
    assert!(e.edit(|p| p.name = "mine".into()));
    let now = Instant::now() + Duration::from_mins(1);
    assert!(!e.maybe_autosave(now));
    assert!(e.autosave_held);
    assert_eq!(e.autosave_due_in(now), autosave::FIRST_RETRY);
    assert_eq!(Project::load(&beside).unwrap().name, "theirs");
}

#[test]
fn an_ambient_change_during_a_show_is_kept_in_lumaps_own_folder_too() {
    let dir = tempfile::tempdir().unwrap();
    let (mut e, path, _start) = in_a_folder_that_cannot_be_written(dir.path());
    e.show_mode = true;
    e.status = "live".into();
    e.autosave_now();
    let kept = autosave::fallback_path(&path).unwrap();
    assert_eq!(e.autosaved.as_ref(), Some(&kept));
    assert_eq!(Project::load(&kept).unwrap().name, "unsaved work");
    assert_eq!((e.status.as_str(), &e.problem), ("live", &None));
    e.drop_autosave();
}

/// Turns the first projector's right soft edge to `width` from a controller, at `at` seconds.
fn soft_edge(e: &mut Editor, width: f64, at: f64) {
    let patch = ParamPatch {
        address: ParamAddress::parse("/output/left/blend/right/width").unwrap(),
        value: ParamValue::Number(width),
    };
    assert!(e.handle_control(&patch, at));
}

/// A saved show gone live whose folder then went away: the editor, the show's file, and where
/// its folder is meanwhile.
fn live_with_its_folder_gone(dir: &Path) -> (Editor, PathBuf, PathBuf) {
    let folder = dir.join("shows");
    let path = folder.join("show.lumap.toml");
    demo_project().save(&path).unwrap();
    let mut e = Editor::open(&path).unwrap();
    e.show_mode = true;
    let away = dir.join("away");
    std::fs::rename(&folder, &away).unwrap();
    std::fs::write(&folder, "a file, not a folder").unwrap();
    (e, path, away)
}

#[test]
fn a_folder_that_failed_in_a_show_is_left_alone_until_the_show_ends() {
    let dir = tempfile::tempdir().unwrap();
    let (mut e, path, away) = live_with_its_folder_gone(dir.path());
    let kept = autosave::fallback_path(&path).unwrap();
    let width = |file: &Path| Project::load(file).unwrap().outputs[0].blend.right.width;
    soft_edge(&mut e, 0.35, 1.0);
    assert!(!e.write_kept(10.0));
    assert_eq!(e.safety.as_ref().unwrap().tries, 1);
    assert_eq!(width(&kept), 0.35, "kept in lumap's own folder");
    assert_eq!(e.problem, None, "nothing over the show");

    // The folder could be written again, but the show is not over: any try would leave a mark.
    let folder = path.parent().unwrap().to_path_buf();
    std::fs::remove_file(&folder).unwrap();
    std::fs::rename(&away, &folder).unwrap();
    let before = std::fs::read(&path).unwrap();
    let beside = autosave::autosave_path(&path);
    soft_edge(&mut e, 0.4, 20.0);
    assert!(!e.write_kept(30.0));
    assert_eq!(width(&kept), 0.4);
    e.safety.as_mut().unwrap().retry_at = Instant::now();
    e.autosave_now();
    assert_eq!(std::fs::read(&path).unwrap(), before);
    assert!(!beside.exists());
    assert_eq!(e.safety.as_ref().unwrap().tries, 1);

    // One write for one change: what `autosave_now` has put there is not written again.
    let long_ago = std::time::SystemTime::UNIX_EPOCH;
    let file = std::fs::File::options().write(true).open(&kept).unwrap();
    file.set_modified(long_ago).unwrap();
    drop(file);
    e.keep_rules_live();
    assert!(!e.write_kept(f64::MAX));
    let written = std::fs::metadata(&kept).unwrap().modified().unwrap();
    assert_eq!(written, long_ago);

    // The show ends: everything that waited is in the show's file, and nothing is left over.
    e.exit_show_mode();
    assert_eq!(width(&path), 0.4);
    assert!(e.safety.is_none() && !e.kept.waiting());
    assert!(!kept.exists());
}

#[test]
fn what_was_changed_live_is_unsaved_work_when_the_folder_is_still_gone_after_the_show() {
    let dir = tempfile::tempdir().unwrap();
    let (mut e, path, _away) = live_with_its_folder_gone(dir.path());
    e.dirty = false;
    soft_edge(&mut e, 0.35, 1.0);
    e.exit_show_mode();
    assert!(e.dirty, "closing asks before it is lost");
    let kept = autosave::fallback_path(&path).unwrap();
    let held = Project::load(&kept).unwrap();
    assert_eq!(held.outputs[0].blend.right.width, 0.35);
    e.drop_autosave();
}

#[test]
fn a_save_by_hand_in_a_show_tries_the_folder_that_failed_and_nothing_older_is_written_after_it() {
    let dir = tempfile::tempdir().unwrap();
    let (mut e, path, away) = live_with_its_folder_gone(dir.path());
    let kept = autosave::fallback_path(&path).unwrap();
    let width = |file: &Path| Project::load(file).unwrap().outputs[0].blend.right.width;
    soft_edge(&mut e, 0.35, 1.0);
    assert!(!e.write_kept(10.0));
    assert!(e.save().is_err(), "tried, and still gone");
    assert!(e.dirty && kept.is_file());

    let folder = path.parent().unwrap().to_path_buf();
    std::fs::remove_file(&folder).unwrap();
    std::fs::rename(&away, &folder).unwrap();
    // The show is not over, and lumap itself still leaves the folder alone.
    assert!(e.waits_for_the_show_to_end(&autosave::autosave_path(&path)));
    e.save().unwrap();
    assert_eq!(width(&path), 0.35);
    assert!(e.safety.is_none() && !e.kept.waiting() && !e.dirty);
    assert!(!kept.exists());

    // Changed another way and saved again: the end of the show does not turn it back.
    e.project.outputs[0].blend.right.width = 0.5;
    e.save().unwrap();
    e.exit_show_mode();
    assert_eq!(width(&path), 0.5);
}

#[test]
fn an_older_copy_of_its_own_is_not_built_on_when_the_folder_fails_in_a_show() {
    let dir = tempfile::tempdir().unwrap();
    let (mut e, path, _away) = live_with_its_folder_gone(dir.path());
    let kept = autosave::fallback_path(&path).unwrap();
    autosave::write(&demo_project(), &kept, &e.autosave_id).unwrap();
    // Its latest copy went beside the show, before the folder failed.
    e.autosaved = Some(autosave::autosave_path(&path));
    e.project.name = "later work".into();
    soft_edge(&mut e, 0.35, 1.0);
    assert!(!e.write_kept(10.0));
    let held = Project::load(&kept).unwrap();
    assert_eq!(held.name, "later work");
    assert_eq!(held.outputs[0].blend.right.width, 0.35);
    assert_eq!(e.autosaved.as_ref(), Some(&kept));
    e.drop_autosave();
}

#[test]
fn a_playlist_keeps_an_earlier_rounds_unsaved_edits_and_writes_every_show_at_the_end() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.lumap.toml");
    let other = dir.path().join("b.lumap.toml");
    demo_project().save(&path).unwrap();
    demo_project().save(&other).unwrap();
    // Read, never written, for any user: folders stand where the new files would go.
    let blocks = [
        dir.path()
            .join(format!(".a.lumap.toml.tmp-{}", std::process::id())),
        autosave::autosave_path(&path),
    ];
    for block in &blocks {
        std::fs::create_dir_all(block.join("in the way")).unwrap();
    }
    let kept = autosave::fallback_path(&path).unwrap();
    // What the app does between two shows of a playlist.
    let next = |old: &mut Editor, path: &Path| {
        let mut e = Editor::open(path).unwrap();
        old.keep_unsaved();
        e.show_mode = true;
        e.follow_in_playlist(old);
        e
    };
    let mut first = Editor::open(&path).unwrap();
    assert!(first.edit(|p| p.name = "not saved yet".into()));
    first.show_mode = true;
    soft_edge(&mut first, 0.35, 1.0);
    assert!(!first.write_kept(10.0));

    let mut between = next(&mut first, &other);
    assert!(between.safety.is_none(), "its own folder is another matter");
    let mut second = next(&mut between, &path);
    assert_eq!(second.project.outputs[0].blend.right.width, 0.35);
    assert_ne!(second.project.name, "not saved yet");
    soft_edge(&mut second, 0.4, 20.0);
    assert!(!second.write_kept(30.0));
    let held = Project::load(&kept).unwrap();
    assert_eq!(held.name, "not saved yet", "the first round's edit stays");
    assert_eq!(held.outputs[0].blend.right.width, 0.4);
    assert_eq!(second.safety.as_ref().unwrap().tries, 1);

    // The session ends on the other show, with the folder back.
    let mut last = next(&mut second, &other);
    for block in &blocks {
        std::fs::remove_dir_all(block).unwrap();
    }
    last.exit_show_mode();
    let file = Project::load(&path).unwrap();
    assert_eq!(file.outputs[0].blend.right.width, 0.4);
    assert_ne!(file.name, "not saved yet", "nobody saved it");
    assert_eq!(autosave::recoverable(&path), Some(kept.clone()));
    std::fs::remove_file(&kept).unwrap();
}
