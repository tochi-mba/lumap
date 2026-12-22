//! A safety copy opened because the show's folder is away: what is changed in it is kept in a new
//! file beside it, and the copy that was opened stays as it is.

use super::{AWAY, CANNOT};
use crate::autosave::{self, Autosave};
use crate::state::*;
use lumap_core::project::demo_project;
use std::time::Duration;

/// A show on a stick that was unplugged, with a safety copy in lumap's own folder, opened as the
/// card about a show that does not open opens it, and edited.
struct Opened {
    dir: tempfile::TempDir,
    path: PathBuf,
    copy: PathBuf,
    bytes: Vec<u8>,
    e: Editor,
    start: Instant,
}

fn open_the_copy(path: &Path, copy: &Path) -> Editor {
    let mut e = Editor::new(Project::default(), Some(path.to_path_buf()));
    e.offer_recovery(copy.to_path_buf());
    assert!(e.recover());
    e.hold_opened_autosave();
    e
}

fn opened() -> Opened {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("stick").join("show.lumap.toml");
    demo_project().save(&path).unwrap();
    let copy = autosave::fallback_path(&path).unwrap();
    let mut work = demo_project();
    work.name = "opened".into();
    autosave::write(&work, &copy, "a lumap that ended").unwrap();
    let bytes = std::fs::read(&copy).unwrap();
    std::fs::rename(dir.path().join("stick"), dir.path().join("unplugged")).unwrap();
    let mut e = open_the_copy(&path, &copy);
    assert!(e.edit(|p| p.name = "edited".into()));
    let start = Instant::now();
    e.autosave = Autosave::new(autosave::DEFAULT_INTERVAL);
    e.autosave.mark_saved(start);
    Opened {
        dir,
        path,
        copy,
        bytes,
        e,
        start,
    }
}

fn second(path: &Path) -> PathBuf {
    autosave::safety_copies(path).nth(1).unwrap()
}

fn name_in(file: &Path) -> String {
    Project::load(file).unwrap().name
}

#[test]
fn edits_to_an_opened_safety_copy_go_to_a_new_file_and_it_is_said_where() {
    let mut o = opened();
    assert!(o.e.maybe_autosave(o.start + Duration::from_secs(10)));
    let new = second(&o.path);
    assert_eq!(new.parent(), o.copy.parent(), "beside the one opened");
    assert_eq!(o.e.autosaved.as_ref(), Some(&new));
    assert_eq!(name_in(&new), "edited");
    assert_eq!(std::fs::read(&o.copy).unwrap(), o.bytes, "byte for byte");
    assert!(
        !o.path.parent().unwrap().exists(),
        "no folder is made where the stick was"
    );
    // Said at once, with the folder's name and no whole path.
    let said = o.e.problem.take().unwrap();
    assert!(
        said.starts_with(CANNOT) && said.contains(autosave::FALLBACK_DIR),
        "{said}"
    );
    assert!(
        said.contains("its folder is not there") && said.contains("Save As"),
        "{said}"
    );
    assert!(
        !said.contains(&new.parent().unwrap().display().to_string()),
        "{said}"
    );
    // Later edits go on in the same file, and it is not said again.
    assert!(o.e.edit(|p| p.name = "edited twice".into()));
    assert!(o.e.maybe_autosave(o.start + Duration::from_secs(30)));
    assert_eq!(name_in(&new), "edited twice");
    assert_eq!(o.e.problem, None);
    let there = autosave::safety_copies(&o.path).filter(|c| c.exists());
    assert_eq!(there.count(), 2);
}

#[test]
fn the_next_start_offers_the_newest_copy_and_never_writes_over_an_older_one() {
    let mut o = opened();
    assert!(o.e.maybe_autosave(o.start + Duration::from_secs(10)));
    // lumap is gone without closing, and the stick is still away.
    drop(o.e);
    let new = second(&o.path);
    assert_eq!(autosave::recoverable(&o.path), Some(new.clone()));
    let before = std::fs::read(&new).unwrap();
    let mut again = open_the_copy(&o.path, &new);
    assert_eq!(again.project.name, "edited");
    assert!(again.edit(|p| p.name = "the evening after".into()));
    assert!(again.maybe_autosave(Instant::now() + Duration::from_mins(1)));
    let third = autosave::safety_copies(&o.path).nth(2).unwrap();
    assert_eq!(name_in(&third), "the evening after");
    assert_eq!(std::fs::read(&o.copy).unwrap(), o.bytes);
    assert_eq!(std::fs::read(&new).unwrap(), before);
}

#[test]
fn save_as_removes_the_new_copy_only_once_the_file_is_written() {
    let mut o = opened();
    assert!(o.e.maybe_autosave(o.start + Duration::from_secs(10)));
    let new = second(&o.path);
    std::fs::write(o.dir.path().join("a file"), "not a folder").unwrap();
    let nowhere = o.dir.path().join("a file").join("show.lumap.toml");
    assert!(o.e.save_as(&nowhere).is_err());
    assert!(new.is_file() && o.copy.is_file(), "nothing was saved");
    assert!(o.e.dirty);

    let chosen = o.dir.path().join("chosen").join("show.lumap.toml");
    o.e.save_as(&chosen).unwrap();
    assert_eq!(name_in(&chosen), "edited");
    assert!(!new.exists() && !o.e.dirty && o.e.safety.is_none());
    assert_eq!(o.e.path.as_ref(), Some(&chosen));
}

#[test]
fn an_empty_folder_left_by_an_unplugged_stick_is_not_written_to() {
    let mut o = opened();
    let folder = o.path.parent().unwrap();
    std::fs::create_dir(folder).unwrap();
    assert!(o.e.maybe_autosave(o.start + Duration::from_secs(10)));
    assert_eq!(std::fs::read_dir(folder).unwrap().count(), 0);
    assert_eq!(o.e.safety.as_ref().unwrap().why, AWAY);
    assert_eq!(name_in(&second(&o.path)), "edited");

    // Plugged in again: the copy goes beside the show, and only this editor's own copy goes.
    std::fs::remove_dir(folder).unwrap();
    std::fs::rename(o.dir.path().join("unplugged"), folder).unwrap();
    assert!(o.e.edit(|p| p.name = "later".into()));
    assert!(o.e.maybe_autosave(o.start + Duration::from_secs(30)));
    assert_eq!(name_in(&autosave::autosave_path(&o.path)), "later");
    assert!(!second(&o.path).exists());
    assert_eq!(std::fs::read(&o.copy).unwrap(), o.bytes);
}

#[test]
fn with_no_room_for_a_new_copy_it_is_said_once_and_closing_asks() {
    let mut o = opened();
    for taken in autosave::safety_copies(&o.path).skip(1) {
        std::fs::write(taken, "somebody's").unwrap();
    }
    let mut said = Vec::new();
    for seconds in 0..600 {
        assert!(!o.e.maybe_autosave(o.start + Duration::from_secs(seconds)));
        said.extend(o.e.problem.take());
    }
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].contains("not kept anywhere"), "{}", said[0]);
    // What the status bar says "not saved, not kept" for, all the while.
    assert!(o.e.autosave.failing());
    assert!(!o.e.request(Pending::Close), "closing asks");
    assert_eq!(std::fs::read(&o.copy).unwrap(), o.bytes);
}
