//! Save As onto a file keeps the unsaved work another window left beside it, and offers it at
//! that file's next open as what it is.

use super::session::REPLACED_FOUND;
use super::*;
use crate::autosave;
use lumap_core::project::demo_project;

/// A show named `name`, saved at `dir/file`, and an editor on it.
fn opened(dir: &Path, file: &str, name: &str) -> (PathBuf, Editor) {
    let path = dir.join(file);
    let mut show = demo_project();
    show.name = name.into();
    show.save(&path).unwrap();
    let e = Editor::open(&path).unwrap();
    (path, e)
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
fn save_as_onto_a_file_keeps_the_autosave_another_window_left_and_says_whose_it_is() {
    let dir = tempfile::tempdir().unwrap();
    // Another window edits its show and stops before it is saved.
    let (theirs, mut other) = opened(dir.path(), "theirs.lumap.toml", "their saved show");
    assert!(other.edit(|p| p.name = "their unsaved work".into()));
    other.keep_unsaved();
    drop(other);
    let beside = autosave::autosave_path(&theirs);
    let bytes = std::fs::read(&beside).unwrap();

    // This window saves its own show over that file.
    let (_mine, mut e) = opened(dir.path(), "mine.lumap.toml", "my show");
    e.save_as(&theirs).unwrap();
    assert_eq!(Project::load(&theirs).unwrap().name, "my show");
    let aside = autosave::replaced_path(&theirs, 1);
    assert_eq!(
        std::fs::read(&aside).unwrap(),
        bytes,
        "the other show's unsaved work is kept, byte for byte"
    );
    assert!(
        !beside.exists(),
        "it no longer passes for this show's autosave"
    );

    // The next open of the file offers it, and says it is the show the file held before.
    let mut back = open_again(&theirs);
    assert_eq!(back.project.name, "my show");
    assert_eq!(back.recovery.as_deref(), Some(aside.as_path()));
    assert!(back.status.contains(REPLACED_FOUND), "{}", back.status);
    assert!(!back.status.contains("autosave found:"), "{}", back.status);
    assert!(back.recover());
    assert_eq!(back.project.name, "their unsaved work");
    assert!(aside.exists(), "still the only copy until it is saved");
    back.save_as(&dir.path().join("theirs-kept.lumap.toml"))
        .unwrap();
    assert!(!aside.exists(), "saved, it has done its work");
}

#[test]
fn a_second_save_over_the_file_keeps_both_and_one_with_nothing_of_its_own_goes() {
    let dir = tempfile::tempdir().unwrap();
    let (theirs, _) = opened(dir.path(), "theirs.lumap.toml", "first");
    let beside = autosave::autosave_path(&theirs);
    for (n, unsaved) in [(1, "first unsaved"), (2, "second unsaved")] {
        let mut kept = Project::load(&theirs).unwrap();
        kept.name = unsaved.into();
        kept.save(&beside).unwrap();
        let (_, mut e) = opened(dir.path(), &format!("mine{n}.lumap.toml"), "mine");
        e.save_as(&theirs).unwrap();
        let aside = autosave::replaced_path(&theirs, n);
        assert_eq!(Project::load(&aside).unwrap().name, unsaved);
    }
    // An autosave that is the file's own show, saved, holds nothing to lose: it goes.
    Project::load(&theirs).unwrap().save(&beside).unwrap();
    let (_, mut e) = opened(dir.path(), "mine3.lumap.toml", "third");
    e.save_as(&theirs).unwrap();
    assert!(!beside.exists());
    assert!(!autosave::replaced_path(&theirs, 3).exists());
}

#[test]
fn this_windows_own_autosave_still_goes_with_its_own_save() {
    let dir = tempfile::tempdir().unwrap();
    let (path, mut e) = opened(dir.path(), "show.lumap.toml", "show");
    let beside = autosave::autosave_path(&path);
    assert!(e.edit(|p| p.name = "edited".into()));
    e.keep_unsaved();
    assert!(beside.exists());
    e.save().unwrap();
    assert!(!beside.exists(), "saved, its own autosave goes");
    assert!(!autosave::replaced_path(&path, 1).exists());

    // Saved under another name, the autosave of the file it had goes too.
    assert!(e.edit(|p| p.name = "edited again".into()));
    e.keep_unsaved();
    assert!(beside.exists());
    let new = dir.path().join("renamed.lumap.toml");
    e.save_as(&new).unwrap();
    assert!(!beside.exists());
    assert!(!autosave::autosave_path(&new).exists());
    assert!(!autosave::replaced_path(&new, 1).exists());
}

#[test]
fn a_plain_save_leaves_other_shows_autosaves_alone() {
    let dir = tempfile::tempdir().unwrap();
    let (theirs, mut other) = opened(dir.path(), "theirs.lumap.toml", "theirs");
    assert!(other.edit(|p| p.name = "their unsaved work".into()));
    other.keep_unsaved();
    let beside = autosave::autosave_path(&theirs);
    let bytes = std::fs::read(&beside).unwrap();

    let (mine, mut e) = opened(dir.path(), "mine.lumap.toml", "mine");
    assert!(e.edit(|p| p.name = "mine, edited".into()));
    e.save().unwrap();
    assert_eq!(std::fs::read(&beside).unwrap(), bytes);
    assert!(!autosave::replaced_path(&theirs, 1).exists());
    assert!(!autosave::replaced_path(&mine, 1).exists());
    assert_eq!(autosave::recoverable(&theirs), Some(beside));
}
