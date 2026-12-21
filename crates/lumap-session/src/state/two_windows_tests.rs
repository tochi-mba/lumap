//! One show open in two windows (or two lumaps): a save in one never deletes the autosave the
//! other wrote, which is offered at the next open once, and a copy of work that was saved later
//! is never offered.

use super::session::OTHER_FOUND;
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
