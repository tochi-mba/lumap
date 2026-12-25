//! A new scan is written beside the scan the show has and replaces it only when it is taken
//! in, into the show it was made for: a scan that is put away, stopped, ends in another show or
//! during a show never costs the show the scan it had. Whole scans through a fake camera, in
//! folders inside the test sandbox.

#![allow(clippy::unwrap_used)]

use super::adopt::{ANOTHER_SHOW, SHOW_RUNNING};
use super::tests::run_scan;
use super::*;
use std::path::Path;

/// A folder of its own in the sandbox for the test `name`, empty.
fn folder(name: &str) -> PathBuf {
    let dir = crate::folders::sandbox_root().join("scan-keep").join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Puts the scan that worked in `dir`'s show for projector `p`, with the views of a camera a
/// new scan no longer has.
fn old_scan(dir: &Path) -> PathBuf {
    let saved = dir.join("show.scan").join("p");
    std::fs::create_dir_all(saved.join("views").join("gone")).unwrap();
    std::fs::write(saved.join("scan.toml"), "the scan that worked").unwrap();
    std::fs::write(
        saved.join("views").join("gone").join("scan.toml"),
        "old view",
    )
    .unwrap();
    saved
}

/// The scan in `saved` is still the one that worked, and nothing was left beside it.
fn kept(saved: &Path) {
    assert_eq!(
        std::fs::read_to_string(saved.join("scan.toml")).unwrap(),
        "the scan that worked"
    );
    assert!(saved.join("views").join("gone").join("scan.toml").is_file());
    nothing_beside(saved);
}

/// Only the projector's own folder is in its show's scan folder: no half-written or set-aside
/// scan.
fn nothing_beside(saved: &Path) {
    let names: Vec<String> = std::fs::read_dir(saved.parent().unwrap())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, ["p"], "left beside the scan");
}

/// Runs a whole scan of `p` for the show in `dir` until it is done, not yet taken in.
fn scanned(name: &str, dir: &Path) -> (ScanSession, Editor) {
    let (session, editor) = run_scan(name, 0, |n| n.saturating_sub(9), usize::MAX, dir);
    assert_eq!(session.phase(), &Phase::Done, "{:?}", session.problems());
    (session, editor)
}

#[test]
fn a_new_scan_replaces_the_old_one_only_when_it_is_taken_in() {
    let dir = folder("taken-in");
    let saved = old_scan(&dir);
    let (mut session, mut editor) = scanned("keeps until taken in (scan test)", &dir);
    // Decoded and saved, but not taken in: the show's scan on disk is the one that worked.
    assert_eq!(
        std::fs::read_to_string(saved.join("scan.toml")).unwrap(),
        "the scan that worked"
    );
    assert_eq!(session.adopt(&mut editor), 1);
    // Now the show has the new scan, whole, in a folder of its own beside the old one: none of
    // the old one's files (the other camera's views among them) are read as part of it, and
    // the old folder, which another window or a draft may name, is as it was.
    let scan = editor.scans.get("p").unwrap();
    let taken = scan.folder.clone();
    assert_ne!(taken, saved);
    assert_eq!(taken.parent(), saved.parent());
    let text = std::fs::read_to_string(taken.join("scan.toml")).unwrap();
    assert_ne!(text, "the scan that worked");
    assert!(taken.join("cam2proj.png").is_file());
    assert!(!taken.join("views").join("gone").exists(), "a stale view");
    assert_eq!(
        std::fs::read_to_string(saved.join("scan.toml")).unwrap(),
        "the scan that worked"
    );
    let name = taken.file_name().unwrap().to_string_lossy().into_owned();
    assert_eq!(crate::scan::folders::take_of(&name), Some("p"));
    assert_eq!(
        editor.project.output("p").unwrap().scan.as_deref(),
        Some(format!("show.scan/{name}").as_str())
    );
    // It loads back from where it was put.
    assert!(ScanData::load("p", &taken).is_ok());
}

#[test]
fn a_new_scan_put_away_or_dropped_keeps_the_old_one() {
    let dir = folder("put-away");
    let saved = old_scan(&dir);
    let (mut session, mut editor) = scanned("put away (scan test)", &dir);
    session.reject();
    assert_eq!(session.phase(), &Phase::Cancelled);
    assert_eq!(session.adopt(&mut editor), 0);
    assert!(editor.scans.get("p").is_none());
    assert_eq!(editor.project.output("p").unwrap().scan, None);
    kept(&saved);
    // A scan nobody takes in, closed or replaced by the next, takes its new files with it.
    let (session, editor) = scanned("dropped (scan test)", &dir);
    drop(session);
    assert!(editor.scans.get("p").is_none());
    kept(&saved);
}

#[test]
fn a_scan_is_not_taken_into_another_show_or_during_a_show() {
    let dir = folder("other-show");
    let saved = old_scan(&dir);
    let (mut session, mut editor) = scanned("other show (scan test)", &dir);
    // Another show is opened while the scan decodes.
    editor.path = Some(dir.join("other.lumap.toml"));
    let before = editor.project.clone();
    assert_eq!(session.adopt(&mut editor), 0);
    assert!(session.problems().contains(&ANOTHER_SHOW.to_string()));
    assert!(editor.scans.get("p").is_none());
    assert_eq!(editor.project.output("p").unwrap().scan, None);
    assert!(editor.project == before, "the show was changed");
    kept(&saved);
    // A show starts while it decodes: the show is not changed, nor its scans.
    let (mut session, mut editor) = scanned("during a show (scan test)", &dir);
    editor.show_mode = true;
    assert_eq!(session.adopt(&mut editor), 0);
    assert!(session.problems().contains(&SHOW_RUNNING.to_string()));
    assert!(editor.scans.get("p").is_none(), "the store took a scan");
    assert_eq!(editor.project.output("p").unwrap().scan, None);
    kept(&saved);
}

#[test]
fn a_projector_that_changed_size_while_it_was_scanned_keeps_its_scan() {
    let dir = folder("resized");
    let saved = old_scan(&dir);
    let (mut session, mut editor) = scanned("resized projector (scan test)", &dir);
    editor.project.outputs[0].width *= 2;
    assert_eq!(session.adopt(&mut editor), 0);
    assert!(
        session
            .problems()
            .iter()
            .any(|p| p.contains("changed size")),
        "{:?}",
        session.problems()
    );
    assert!(editor.scans.get("p").is_none());
    kept(&saved);
}

#[test]
fn half_written_scans_are_cleared_and_never_the_scan_itself() {
    let dir = folder("leftovers");
    let root = dir.join("show.scan");
    let home = root.join("p");
    std::fs::create_dir_all(&home).unwrap();
    std::fs::write(home.join("scan.toml"), "kept").unwrap();
    let staged = crate::scan::folders::staging(&home);
    assert_ne!(
        staged,
        crate::scan::folders::staging(&home),
        "each is unlike any other"
    );
    std::fs::create_dir_all(&staged).unwrap();
    std::fs::write(staged.join("scan.toml"), "half").unwrap();
    // Another projector's folder whose name starts the same is not this one's leftover.
    let other = root.join("p2");
    std::fs::create_dir_all(&other).unwrap();
    crate::scan::folders::clear_staging(&home, &root);
    assert!(!staged.exists());
    assert!(home.join("scan.toml").is_file() && other.is_dir());
    crate::scan::folders::sync_files(&root).unwrap();
}
