//! Remove unused scans never lists a scan anything still names: the show, a step of Undo or of
//! Redo, its autosave, another show file sharing the scan folder. It refuses when a file beside
//! the show cannot be read, when the show names a scan that is missing, and when a link stands
//! where a scan folder would be. What it moves goes whole into `deleted/`, and the show still
//! opens and serves its scan. Folders inside the test sandbox; one whole scan through a fake
//! camera.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::takes_tests::{files, folder, named, scanned, serves};
use super::*;
use crate::scan::scan_root;
use crate::scan::unused::{self, DELETED};
use lumap_core::project::demo_project;
use std::path::Path;

/// A scan folder at `at`, its files saying `what`.
fn plant(at: &Path, what: &str) {
    std::fs::create_dir_all(at.join("captures")).unwrap();
    std::fs::write(at.join("scan.toml"), what).unwrap();
    std::fs::write(at.join("captures").join("one.png"), what.repeat(100)).unwrap();
}

/// A saved show `dir/show.lumap.toml` whose projector `left` has its scan in `left`.
fn saved(dir: &Path) -> Editor {
    plant(&dir.join("show.scan").join("left"), "left");
    let mut project = demo_project();
    project.outputs[0].scan = Some("show.scan/left".into());
    let show = dir.join("show.lumap.toml");
    project.save(&show).unwrap();
    let e = Editor::open(&show).unwrap();
    assert_eq!(e.project.outputs[0].id, "left");
    e
}

/// Points projector `left` at the scan folder `name`, as one undo step.
fn point_at(e: &mut Editor, name: &str) {
    let scan = format!("show.scan/{name}");
    assert!(e.edit(|p| p.outputs[0].scan = Some(scan)));
}

/// The names of the folders listed as unused.
fn listed(e: &Editor) -> Vec<String> {
    let survey = unused::survey(e, false).unwrap();
    survey.unused.into_iter().map(|u| u.name).collect()
}

/// [`listed`], counting only the files and the undo history: not the folders the window
/// loaded or named this session.
fn listed_by_history(e: &Editor) -> Vec<String> {
    let (show, mut open) = unused::open_of(e, false).unwrap();
    open.folders.clear();
    let survey = unused::survey_show(&show, &open).unwrap();
    let mut names: Vec<String> = survey.unused.into_iter().map(|u| u.name).collect();
    names.sort();
    names
}

#[test]
fn a_scan_the_show_names_is_never_listed() {
    let dir = folder("unused-show");
    let mut e = saved(&dir);
    let root = scan_root(e.path.as_ref().unwrap());
    plant(&root.join("left.take-a"), "a");
    plant(&root.join("right"), "right");
    // The file on disk names `left`; the show as it is now names `left.take-a`, unsaved.
    e.project.outputs[0].scan = Some("show.scan/left.take-a".into());
    assert_eq!(listed(&e), ["right"]);
}

#[test]
fn a_scan_an_undo_step_or_a_redo_step_brings_back_is_never_listed() {
    let dir = folder("unused-history");
    let mut e = saved(&dir);
    let root = scan_root(e.path.as_ref().unwrap());
    for name in ["left.take-u", "left.take-now", "left.take-r", "left.take-x"] {
        plant(&root.join(name), name);
    }
    point_at(&mut e, "left.take-u");
    point_at(&mut e, "left.take-now");
    point_at(&mut e, "left.take-r");
    assert!(e.undo());
    // Undo reaches `left.take-u`, Redo `left.take-r`; nothing reaches `left.take-x`.
    assert_eq!(e.history.redo_len(), 1);
    assert_eq!(listed(&e), ["left.take-x"]);
    // The history alone protects them, without the folders the window remembers.
    assert_eq!(listed_by_history(&e), ["left.take-x"]);
    // Once a new step drops Redo's, its scan is no longer reached; Undo's still are.
    point_at(&mut e, "left");
    assert_eq!(e.history.redo_len(), 0);
    assert_eq!(listed_by_history(&e), ["left.take-r", "left.take-x"]);
}

#[test]
fn a_scan_the_autosave_names_is_never_listed() {
    let dir = folder("unused-autosave");
    let e = saved(&dir);
    let show = e.path.clone().unwrap();
    let root = scan_root(&show);
    plant(&root.join("left.take-auto"), "auto");
    plant(&root.join("left.take-x"), "x");
    let mut draft = e.project.clone();
    draft.outputs[0].scan = Some("show.scan/left.take-auto".into());
    draft.save(&crate::autosave::autosave_path(&show)).unwrap();
    assert_eq!(listed(&e), ["left.take-x"]);
}

#[test]
fn a_scan_another_show_file_sharing_the_scan_folder_names_is_never_listed() {
    let dir = folder("unused-siblings");
    let e = saved(&dir);
    let root = scan_root(e.path.as_ref().unwrap());
    for name in [
        "left.take-toml",
        "left.take-copy",
        "right.take-abs",
        "left.take-x",
    ] {
        plant(&root.join(name), name);
    }
    // `show.toml` keeps its scans in `show.scan` too; a file manager's copy names one by its
    // relative name, another by a full name from another computer.
    let mut other = demo_project();
    other.outputs[0].scan = Some("show.scan/left.take-toml".into());
    other.save(&dir.join("show.toml")).unwrap();
    other.outputs[0].scan = Some("show.scan/left.take-copy".into());
    other.outputs[1].scan = Some("D:\\gigs\\show.scan\\right.take-abs".into());
    other.save(&dir.join("show - Copy.lumap.toml")).unwrap();
    assert_eq!(listed(&e), ["left.take-x"]);
}

#[test]
fn a_file_beside_the_show_that_does_not_read_refuses() {
    let dir = folder("unused-unreadable");
    let e = saved(&dir);
    let root = scan_root(e.path.as_ref().unwrap());
    plant(&root.join("left.take-x"), "x");
    std::fs::write(dir.join("show.lumap"), "this is not a show {").unwrap();
    let why = unused::survey(&e, false).unwrap_err();
    assert!(why.contains("show.lumap"), "{why}");
    let gone = unused::remove(&e, false, &[root.join("left.take-x")]);
    assert!(gone.is_err());
    assert!(root.join("left.take-x").join("scan.toml").is_file());
}

#[test]
fn a_scan_the_show_names_that_is_missing_refuses() {
    let dir = folder("unused-missing");
    let mut e = saved(&dir);
    let root = scan_root(e.path.as_ref().unwrap());
    plant(&root.join("left.take-x"), "x");
    point_at(&mut e, "left.take-gone");
    let why = unused::survey(&e, false).unwrap_err();
    assert!(why.contains("left.take-gone"), "{why}");
}

#[test]
fn a_show_never_saved_a_running_scan_and_a_show_refuse() {
    let dir = folder("unused-busy");
    let mut e = saved(&dir);
    assert_eq!(unused::survey(&e, true).unwrap_err(), unused::SCANNING);
    e.show_mode = true;
    assert_eq!(unused::survey(&e, false).unwrap_err(), unused::SHOW_RUNNING);
    let fresh = Editor::new(demo_project(), None);
    assert_eq!(
        unused::survey(&fresh, false).unwrap_err(),
        unused::NOT_SAVED
    );
}

/// Makes `link` a link to the folder `to`: a symbolic link, or on Windows a junction when
/// links need rights the tests do not have. False when neither can be made here.
fn link_folder(to: &Path, link: &Path) -> bool {
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(to, link).is_ok()
    }
    #[cfg(windows)]
    {
        std::os::windows::fs::symlink_dir(to, link).is_ok()
            || std::process::Command::new("cmd")
                .args(["/C", "mklink", "/J"])
                .arg(link)
                .arg(to)
                .output()
                .is_ok_and(|o| o.status.success())
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = (to, link);
        false
    }
}

#[test]
fn a_link_where_a_scan_folder_would_be_refuses() {
    let dir = folder("unused-link");
    let e = saved(&dir);
    let root = scan_root(e.path.as_ref().unwrap());
    let outside = folder("unused-link-outside");
    plant(&outside, "someone else's");
    assert!(
        link_folder(&outside, &root.join("left.take-link")),
        "no link"
    );
    let why = unused::survey(&e, false).unwrap_err();
    assert!(why.contains("left.take-link"), "{why}");
    assert!(outside.join("scan.toml").is_file());
}

#[test]
fn a_listed_scan_moves_whole_and_the_show_still_opens_with_its_scan() {
    let dir = folder("unused-move");
    let (mut session, mut e) = scanned("camera (unused scans test)", &dir);
    assert_eq!(session.adopt(&mut e), 1);
    e.save().unwrap();
    let show = e.path.clone().unwrap();
    let kept = files(&named(&e, "p"));
    let root = scan_root(&show);
    let old = root.join("p.take-left-behind");
    plant(&old, "left behind");
    let before = files(&old);
    let survey = unused::survey(&e, false).unwrap();
    let names: Vec<&str> = survey.unused.iter().map(|u| u.name.as_str()).collect();
    assert_eq!(names, ["p.take-left-behind"]);
    let moved = unused::remove(&e, false, std::slice::from_ref(&old)).unwrap();
    assert_eq!(moved.moved.len(), 1, "{}", moved.said());
    assert!(moved.said().contains("30 days"), "{}", moved.said());
    assert!(!old.exists());
    let in_deleted: Vec<_> = std::fs::read_dir(root.join(DELETED))
        .unwrap()
        .map(|d| d.unwrap().path())
        .collect();
    assert_eq!(in_deleted.len(), 1);
    assert!(
        files(&in_deleted[0]) == before,
        "the scan did not move whole"
    );
    // The show opens again and serves the scan it names.
    let mut again = Editor::open(&show).unwrap();
    let base = again.base_dir();
    again.scans.sync(&again.project, &base);
    serves(&mut again, &kept, "camera (unused scans test)");
    // Nothing is listed now, and the deleted folder is never listed.
    assert!(unused::survey(&again, false).unwrap().unused.is_empty());
}

#[test]
fn removed_scans_are_deleted_for_good_after_thirty_days_and_not_before() {
    let dir = folder("unused-kept");
    let e = saved(&dir);
    let show = e.path.clone().unwrap();
    let root = scan_root(&show);
    let old = root.join(DELETED).join("1000-left.take-old");
    plant(&old, "old");
    plant(&root.join("left.take-x"), "x");
    let open = unused::open_of(&e, false).unwrap().1;
    let month = unused::KEPT_DAYS * 86_400;
    unused::remove_from_show(&show, &open, &[root.join("left.take-x")], 1000 + month - 60).unwrap();
    assert!(old.is_dir(), "still within its days");
    plant(&root.join("left.take-y"), "y");
    unused::remove_from_show(&show, &open, &[root.join("left.take-y")], 1000 + month + 60).unwrap();
    assert!(!old.exists());
    assert!(root
        .join(DELETED)
        .join(format!("{}-left.take-y", 1000 + month + 60))
        .is_dir());
}
