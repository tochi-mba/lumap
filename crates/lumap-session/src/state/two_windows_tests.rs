//! One show open in two windows (or two lumaps): a save in one never deletes the autosave the
//! other wrote, which is offered at the next open once, and a copy of work that was saved later
//! is never offered.

use super::session::{AUTOSAVE_HELD, OPENED_HELD, OTHER_FOUND};
use super::*;
use crate::autosave;
use lumap_core::project::demo_project;

/// A show saved at `dir/show.lumap.toml`, open in two editors, as two windows hold it.
fn two_windows(dir: &Path) -> (PathBuf, Editor, Editor) {
    let path = dir.join("show.lumap.toml");
    let mut show = demo_project();
    show.name = "saved".into();
    show.save(&path).unwrap();
    let one = Editor::open(&path).unwrap();
    let two = Editor::open(&path).unwrap();
    (path, one, two)
}

/// The next start on `path`, the way lumap opens a named show: the file, and its autosave on
/// offer when there is one.
fn open_again(path: &Path) -> Editor {
    let mut e = Editor::open(path).unwrap();
    if let Some(auto) = autosave::recoverable(path) {
        e.offer_recovery(auto);
    }
    e
}

#[test]
fn a_save_in_one_window_keeps_the_autosave_the_other_window_wrote() {
    let dir = tempfile::tempdir().unwrap();
    let (path, mut mine, mut theirs) = two_windows(dir.path());
    let beside = autosave::autosave_path(&path);
    // The other window edits and its autosave is written.
    assert!(theirs.edit(|p| p.name = "their unsaved work".into()));
    theirs.keep_unsaved();
    let bytes = std::fs::read(&beside).unwrap();

    // This window saves the same file.
    assert!(mine.edit(|p| p.name = "mine".into()));
    mine.save().unwrap();
    let aside = autosave::other_path(&path, 1);
    assert_eq!(
        std::fs::read(&aside).unwrap(),
        bytes,
        "the other window's unsaved work is kept, byte for byte"
    );
    assert!(!beside.exists(), "it no longer passes for this window's");

    // This window's own autosave and save never touch it.
    assert!(mine.edit(|p| p.name = "mine again".into()));
    mine.keep_unsaved();
    assert_eq!(std::fs::read(&aside).unwrap(), bytes);
    mine.save().unwrap();
    assert!(!beside.exists(), "this window's own autosave goes");
    assert_eq!(std::fs::read(&aside).unwrap(), bytes);

    // The other window stops without saving: the next open offers its work, says whose it is.
    drop(theirs);
    let mut back = open_again(&path);
    assert_eq!(back.project.name, "mine again");
    assert_eq!(back.recovery.as_deref(), Some(aside.as_path()));
    assert!(back.status.contains(OTHER_FOUND), "{}", back.status);
    assert!(back.recover());
    assert_eq!(back.project.name, "their unsaved work");
    assert!(aside.exists(), "still the only copy until it is saved");
    back.save_as(&dir.path().join("theirs.lumap.toml")).unwrap();
    assert!(!aside.exists(), "saved, it has done its work");
    assert_eq!(autosave::recoverable(&path), None, "offered once");
}

#[test]
fn work_the_other_window_saved_or_autosaved_later_is_never_offered_twice() {
    let dir = tempfile::tempdir().unwrap();
    let (path, mut mine, mut theirs) = two_windows(dir.path());
    let beside = autosave::autosave_path(&path);
    let aside = autosave::other_path(&path, 1);

    // Their autosave is set aside by this window's save; then they save: nothing is left.
    assert!(theirs.edit(|p| p.name = "theirs".into()));
    theirs.keep_unsaved();
    assert!(mine.edit(|p| p.name = "mine".into()));
    mine.save().unwrap();
    assert!(aside.exists());
    theirs.save().unwrap();
    assert!(!aside.exists(), "their saved work is newer than the copy");
    assert!(!beside.exists());
    assert_eq!(autosave::recoverable(&path), None);

    // Set aside again, then they edit on and autosave: the newer one is the only copy.
    assert!(theirs.edit(|p| p.name = "theirs, first".into()));
    theirs.keep_unsaved();
    assert!(mine.edit(|p| p.name = "mine, again".into()));
    mine.save().unwrap();
    assert!(aside.exists());
    assert!(theirs.edit(|p| p.name = "theirs, newest".into()));
    theirs.keep_unsaved();
    assert!(!aside.exists(), "one recovery for one window's work");
    drop(theirs);
    let mut back = open_again(&path);
    assert_eq!(back.recovery.as_deref(), Some(beside.as_path()));
    assert_eq!(Project::load(&beside).unwrap().name, "theirs, newest");
    back.discard_recovery();
    assert_eq!(open_again(&path).recovery, None, "asked once");
}

#[test]
fn a_save_never_deletes_an_autosave_without_this_windows_mark() {
    let dir = tempfile::tempdir().unwrap();
    let (path, mut mine, _) = two_windows(dir.path());
    let beside = autosave::autosave_path(&path);
    // Written by an older lumap (no mark), holding work the file does not.
    let mut old = Project::load(&path).unwrap();
    old.name = "an older lumap's work".into();
    old.save(&beside).unwrap();
    assert_eq!(autosave::written_by(&beside), None);
    assert!(mine.edit(|p| p.name = "mine".into()));
    mine.save().unwrap();
    let aside = autosave::other_path(&path, 1);
    assert_eq!(Project::load(&aside).unwrap().name, "an older lumap's work");
    // One holding exactly what was just saved has nothing to lose: it goes.
    Project::load(&path).unwrap().save(&beside).unwrap();
    mine.save().unwrap();
    assert!(!beside.exists());
    assert!(!autosave::other_path(&path, 2).exists());
}

#[test]
fn the_mark_names_the_editor_and_survives_what_a_live_show_keeps() {
    let dir = tempfile::tempdir().unwrap();
    let auto = dir.path().join("show.lumap.toml.autosave");
    let show = demo_project();
    autosave::write(&show, &auto, "one").unwrap();
    assert_eq!(autosave::written_by(&auto).as_deref(), Some("one"));
    assert_eq!(Project::load(&auto).unwrap(), show, "still a show");
    let mut changed = show.clone();
    changed.master = 0.2;
    autosave::save_keeping_mark(&changed, &auto).unwrap();
    assert_eq!(autosave::written_by(&auto).as_deref(), Some("one"));
    assert_eq!(Project::load(&auto).unwrap(), changed);
    assert_ne!(autosave::writer_id(), autosave::writer_id());
}

/// How many copies are set aside beside `path` as another window's.
fn asides(path: &Path) -> usize {
    autosave::other_paths(path).filter(|p| p.is_file()).count()
}

#[test]
fn an_autosave_never_writes_over_the_one_a_crashed_window_left() {
    let dir = tempfile::tempdir().unwrap();
    let (path, mut mine, mut theirs) = two_windows(dir.path());
    let beside = autosave::autosave_path(&path);
    assert!(theirs.edit(|p| p.name = "their unsaved work".into()));
    theirs.keep_unsaved();
    let bytes = std::fs::read(&beside).unwrap();
    // The other window stops without saving; this one edits on and its autosave is written.
    drop(theirs);
    assert!(mine.edit(|p| p.name = "mine".into()));
    mine.keep_unsaved();
    let aside = autosave::other_path(&path, 1);
    assert_eq!(std::fs::read(&aside).unwrap(), bytes, "theirs, kept aside");
    assert_eq!(
        autosave::written_by(&beside).as_deref(),
        Some(mine.autosave_id.as_str())
    );
    mine.save().unwrap();
    let back = open_again(&path);
    assert_eq!(back.recovery.as_deref(), Some(aside.as_path()));
    assert!(back.status.contains(OTHER_FOUND), "{}", back.status);
}

#[test]
fn two_windows_editing_in_turn_keep_one_copy_each_and_never_fill_the_folder() {
    let dir = tempfile::tempdir().unwrap();
    let (path, mut mine, mut theirs) = two_windows(dir.path());
    let beside = autosave::autosave_path(&path);
    for round in 0..6 {
        assert!(theirs.edit(|p| p.name = format!("theirs {round}")));
        theirs.keep_unsaved();
        assert!(mine.edit(|p| p.name = format!("mine {round}")));
        mine.keep_unsaved();
        assert_eq!(asides(&path), 1, "round {round}");
        let kept = autosave::other_paths(&path).find(|p| p.is_file()).unwrap();
        assert_eq!(
            Project::load(&kept).unwrap().name,
            format!("theirs {round}")
        );
        assert_eq!(
            Project::load(&beside).unwrap().name,
            format!("mine {round}")
        );
    }
}

#[test]
fn an_autosave_that_cannot_make_way_is_not_written_and_says_so_once() {
    let dir = tempfile::tempdir().unwrap();
    let (path, mut mine, mut theirs) = two_windows(dir.path());
    let beside = autosave::autosave_path(&path);
    for aside in autosave::other_paths(&path) {
        std::fs::write(aside, "somebody's").unwrap();
    }
    assert!(theirs.edit(|p| p.name = "theirs".into()));
    theirs.keep_unsaved();
    let bytes = std::fs::read(&beside).unwrap();
    assert!(mine.edit(|p| p.name = "mine".into()));
    mine.keep_unsaved();
    assert_eq!(std::fs::read(&beside).unwrap(), bytes, "not written over");
    assert_eq!(mine.status, AUTOSAVE_HELD);
    mine.status = "editing".into();
    mine.keep_unsaved();
    assert_eq!(mine.status, "editing", "said once");
    assert_eq!(std::fs::read(&beside).unwrap(), bytes);
}

#[test]
fn work_given_up_is_not_offered_from_where_another_window_set_it_aside() {
    let dir = tempfile::tempdir().unwrap();
    let (path, mut mine, mut theirs) = two_windows(dir.path());
    let aside = autosave::other_path(&path, 1);
    // Their save sets this window's autosave aside; this window then gives its edits up.
    assert!(mine.edit(|p| p.name = "given up".into()));
    mine.keep_unsaved();
    assert!(theirs.edit(|p| p.name = "theirs".into()));
    theirs.save().unwrap();
    assert!(aside.exists());
    mine.drop_autosave();
    assert!(!aside.exists(), "closing without saving takes the copy too");
    assert_eq!(open_again(&path).recovery, None);

    // The same through what Quit without saving runs.
    assert!(mine.edit(|p| p.name = "given up again".into()));
    mine.keep_unsaved();
    assert!(theirs.edit(|p| p.name = "theirs again".into()));
    theirs.save().unwrap();
    assert!(aside.exists());
    mine.give_up_autosaves().remove_unless_on_offer(None);
    assert!(!aside.exists());
    assert_eq!(open_again(&path).recovery, None);
}

#[test]
fn an_autosave_given_up_stays_while_the_shows_own_file_does_not_open() {
    let dir = tempfile::tempdir().unwrap();
    let (path, mut mine, _theirs) = two_windows(dir.path());
    let auto = autosave::autosave_path(&path);
    assert!(mine.edit(|p| p.name = "all there is".into()));
    mine.keep_unsaved();
    std::fs::write(&path, "this is [not a show").unwrap();
    mine.give_up_autosaves().remove_unless_on_offer(None);
    assert_eq!(Project::load(&auto).unwrap().name, "all there is");
}

/// A show whose file does not open, with its autosave opened in its place.
fn opened_autosave(dir: &Path) -> (PathBuf, Editor) {
    let path = dir.join("show.lumap.toml");
    std::fs::write(&path, "this is [not a show").unwrap();
    let mut kept = demo_project();
    kept.name = "opened".into();
    let auto = autosave::autosave_path(&path);
    autosave::write(&kept, &auto, &autosave::writer_id()).unwrap();
    let mut e = Editor::new(Project::default(), Some(path.clone()));
    e.offer_recovery(auto);
    assert!(e.recover());
    e.hold_opened_autosave();
    assert!(e.edit(|p| p.name = "edited".into()));
    (path, e)
}

#[test]
fn the_timer_never_writes_over_the_autosave_that_was_opened() {
    let dir = tempfile::tempdir().unwrap();
    let (path, mut e) = opened_autosave(dir.path());
    let (beside, aside) = (
        autosave::autosave_path(&path),
        autosave::other_path(&path, 1),
    );
    let name = |file: &Path| Project::load(file).unwrap().name;
    for _ in 0..2 {
        e.keep_unsaved();
        assert_eq!(name(&aside), "opened", "set aside, once");
        assert_eq!(name(&beside), "edited");
        assert_eq!(asides(&path), 1);
    }
    // Saved, both are done with, and what the file held is an earlier version.
    e.save().unwrap();
    assert_eq!(name(&path), "edited");
    assert!(!beside.exists() && !aside.exists());
    let kept = crate::versions::Store::of(&path).listed().unwrap();
    let text = std::fs::read_to_string(&kept[0].0.file).unwrap();
    assert!(text.ends_with("this is [not a show"), "{text}");
}

#[test]
fn a_window_that_goes_on_in_the_autosave_that_was_opened_keeps_its_work() {
    let dir = tempfile::tempdir().unwrap();
    let (path, mut e) = opened_autosave(dir.path());
    let beside = autosave::autosave_path(&path);
    let by = autosave::written_by(&beside).unwrap();
    e.keep_unsaved();
    // The window that wrote it is still open, and writes its newer work under the same mark.
    let mut theirs = demo_project();
    theirs.name = "theirs, newer".into();
    autosave::write(&theirs, &beside, &by).unwrap();
    e.keep_unsaved();
    let aside = autosave::other_path(&path, 1);
    assert_eq!(Project::load(&aside).unwrap().name, "theirs, newer");
    e.save().unwrap();
    assert_eq!(Project::load(&aside).unwrap().name, "theirs, newer");
}

#[test]
fn an_opened_autosave_that_cannot_be_set_aside_is_left_and_it_is_said() {
    let dir = tempfile::tempdir().unwrap();
    let (path, mut e) = opened_autosave(dir.path());
    for aside in autosave::other_paths(&path) {
        std::fs::write(aside, "somebody's").unwrap();
    }
    e.keep_unsaved();
    assert_eq!(e.status, OPENED_HELD);
    let beside = autosave::autosave_path(&path);
    assert_eq!(Project::load(&beside).unwrap().name, "opened");
}

#[test]
fn save_as_takes_this_windows_copies_away_from_the_file_it_had() {
    let dir = tempfile::tempdir().unwrap();
    let (path, mut mine, mut theirs) = two_windows(dir.path());
    assert!(mine.edit(|p| p.name = "mine".into()));
    mine.keep_unsaved();
    assert!(theirs.edit(|p| p.name = "theirs".into()));
    theirs.save().unwrap();
    assert_eq!(asides(&path), 1);
    let new = dir.path().join("mine.lumap.toml");
    mine.save_as(&new).unwrap();
    assert_eq!(asides(&path), 0, "saved in the new file");
    assert_eq!(open_again(&path).recovery, None);
    assert_eq!(Project::load(&new).unwrap().name, "mine");
}

#[test]
fn a_scan_named_only_by_a_copy_set_aside_is_not_cleaned() {
    let dir = tempfile::tempdir().unwrap();
    let unsaved = dir.path().join("unsaved");
    let folder = unsaved.join("waiting-scan-7f3a");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("scan.toml"), "scan").unwrap();
    let show = dir.path().join("show.lumap.toml");
    demo_project().save(&show).unwrap();
    let mut kept = demo_project();
    kept.outputs[0].scan = Some(folder.to_string_lossy().into_owned());
    for aside in [
        autosave::other_path(&show, 1),
        autosave::replaced_path(&show, 1),
    ] {
        kept.save(&aside).unwrap();
        let later = std::time::SystemTime::now()
            + std::time::Duration::from_secs((crate::scan::home::KEPT_DAYS + 1) * 86_400);
        let shows = autosave::with_autosaves(vec![show.clone()]);
        crate::scan::home::clean_unsaved(&unsaved, &shows, later);
        assert!(folder.is_dir(), "{}", aside.display());
        std::fs::remove_file(&aside).unwrap();
    }
}
