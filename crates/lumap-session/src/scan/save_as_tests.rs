//! Save As never writes over another show's room scans: onto another show's file, beside a
//! show whose file name shares its scan folder (`a.toml` and `a.lumap.toml` both keep theirs in
//! `a.scan`), or a first save into a folder with a scan left there, the scan folder that is
//! there keeps every file, and the saved show gets its own copy in a new folder beside it. Save
//! As onto the show's own file copies nothing. Whole scans through a fake camera, in folders
//! inside the test sandbox.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::takes_tests::{files, folder, named, scanned, serves, Files};
use super::*;
use crate::scan::{folders, home, scan_root};
use std::path::Path;

/// A whole scan of `p` through the camera `camera`, taken into the show `dir/show.lumap.toml`
/// and saved there. Returns the editor and the scan's files.
fn saved_show(camera: &str, dir: &Path) -> (Editor, Files) {
    let (mut session, mut e) = scanned(camera, dir);
    assert_eq!(session.adopt(&mut e), 1);
    e.save().unwrap();
    let scan = files(&named(&e, "p"));
    (e, scan)
}

/// The show at `show`, opened as lumap opens it, its scans asked for.
fn opened(show: &Path) -> Editor {
    let mut e = Editor::open(show).unwrap();
    let base = e.base_dir();
    e.scans.sync(&e.project, &base);
    e
}

/// The names of what is in `dir`, sorted.
fn listed(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// Writes a walkaround spot file saying `whose` into the show's scan folder `root`.
fn walkaround(root: &Path, whose: &str) -> PathBuf {
    let spot = root.join("walkaround").join("spot-1");
    std::fs::create_dir_all(&spot).unwrap();
    std::fs::write(spot.join("spot.toml"), whose).unwrap();
    spot.join("spot.toml")
}

#[test]
fn save_as_onto_another_shows_file_keeps_that_shows_scan_whole() {
    let (a_dir, b_dir) = (folder("onto-other-a"), folder("onto-other-b"));
    let cams = [
        "camera of show a (save as test)",
        "camera of show b (save as test)",
    ];
    let (mut a, a_files) = saved_show(cams[0], &a_dir);
    let (b, b_files) = saved_show(cams[1], &b_dir);
    assert!(a_files != b_files, "the two scans are told apart");
    let b_show = b.path.clone().unwrap();
    let b_scan = named(&b, "p");
    // A copy of show b's file names its scan too, as an autosave or a backup would.
    let b_copy = b_dir.join("copy.lumap.toml");
    std::fs::copy(&b_show, &b_copy).unwrap();
    drop(b);
    // Each show has walkaround photos too.
    let b_spot = walkaround(&scan_root(&b_show), "b's spot");
    walkaround(&scan_root(a.path.as_deref().unwrap()), "a's spot");

    // Show a is saved as show b's file, which the person agreed to replace.
    a.save_as(&b_show).unwrap();
    assert!(files(&b_scan) == b_files, "show b's scan was written over");
    assert_eq!(std::fs::read_to_string(&b_spot).unwrap(), "b's spot");
    assert!(a.status.contains("walkaround photos"), "{}", a.status);
    let now = named(&a, "p");
    assert_ne!(now, b_scan);
    assert!(
        folders::holds(&scan_root(&b_show), &now),
        "{}",
        now.display()
    );
    assert!(
        files(&now) == a_files,
        "the copy is not show a's whole scan"
    );
    // The walkaround folders hold files no scan reads: out of the way before the shows open.
    std::fs::remove_dir_all(scan_root(&b_show).join("walkaround")).unwrap();

    // The saved file serves show a's scan; the copy of show b's still serves show b's.
    serves(&mut opened(&b_show), &a_files, cams[0]);
    serves(&mut opened(&b_copy), &b_files, cams[1]);
}

#[test]
fn shows_whose_names_share_a_scan_folder_keep_each_their_own_scan() {
    let (dir, y_dir) = (folder("shared-root"), folder("shared-root-y"));
    let cams = [
        "camera of show x (shared folder test)",
        "camera of show y (shared folder test)",
    ];
    let (mut x, x_files) = saved_show(cams[0], &dir);
    let x_show = dir.join("a.toml");
    x.save_as(&x_show).unwrap();
    let x_scan = named(&x, "p");
    assert_eq!(x_scan, dir.join("a.scan").join("p"));
    drop(x);
    // Another show is saved as `a.lumap.toml` beside it: its scans also go in `a.scan`.
    let (mut y, y_files) = saved_show(cams[1], &y_dir);
    let y_show = dir.join("a.lumap.toml");
    assert_eq!(scan_root(&y_show), scan_root(&x_show));
    y.save_as(&y_show).unwrap();
    assert!(files(&x_scan) == x_files, "a.toml's scan was written over");
    let y_scan = named(&y, "p");
    assert_ne!(y_scan, x_scan);
    assert!(
        files(&y_scan) == y_files,
        "show y's copy is not its whole scan"
    );
    serves(&mut opened(&x_show), &x_files, cams[0]);
    serves(&mut opened(&y_show), &y_files, cams[1]);
}

#[test]
fn save_as_onto_the_shows_own_file_copies_nothing_and_loses_nothing() {
    let dir = folder("own-name");
    let camera = "camera (own name test)";
    let (mut e, one) = saved_show(camera, &dir);
    let show = e.path.clone().unwrap();
    let root = scan_root(&show);
    let scan = named(&e, "p");
    let before = listed(&root);
    // By the very name it has.
    e.save_as(&show).unwrap();
    assert_eq!(listed(&root), before);
    assert!(files(&scan) == one, "the scan changed");
    // And by another way of writing it, as the Save As dialog may hand it back.
    let sub = dir.join("sub");
    std::fs::create_dir_all(&sub).unwrap();
    e.save_as(&sub.join("..").join("show.lumap.toml")).unwrap();
    assert!(!e.status.contains("Still in its old place"), "{}", e.status);
    assert_eq!(
        listed(&root),
        before,
        "a copy was made of a scan already there"
    );
    assert!(files(&scan) == one, "the scan changed");
    assert_eq!(
        named(&e, "p").canonicalize().unwrap(),
        scan.canonicalize().unwrap()
    );
    serves(&mut opened(&show), &one, camera);
}

#[test]
fn a_first_save_beside_a_scan_left_there_keeps_it_and_brings_its_own() {
    let (src, left_dir, to_dir) = (
        folder("first-save-src"),
        folder("first-save-left"),
        folder("first-save-to"),
    );
    let cams = [
        "camera of the new show (leftover test)",
        "camera of the show gone (leftover test)",
    ];
    // A scan left in `night.scan/p` by a show whose file is gone.
    let (mut gone, gone_files) = saved_show(cams[1], &left_dir);
    let night = to_dir.join("night.lumap.toml");
    gone.save_as(&night).unwrap();
    let leftover = scan_root(&night).join("p");
    assert!(
        files(&leftover) == gone_files,
        "the scan to be left was not saved whole"
    );
    drop(gone);
    std::fs::remove_file(&night).unwrap();
    let _ = std::fs::remove_file(crate::autosave::autosave_path(&night));

    // A show never saved, whose scan waits where unsaved shows keep theirs.
    let (mut session, mut e) = scanned(cams[0], &src);
    assert_eq!(session.adopt(&mut e), 1);
    let mine = files(&named(&e, "p"));
    let waiting = home::new_unsaved_home();
    home::copy_folder(&named(&e, "p"), &waiting.join("p"), &waiting).unwrap();
    let full = waiting.join("p").to_string_lossy().into_owned();
    e.edit(|p| p.output_mut("p").unwrap().scan = Some(full));
    e.path = None;

    e.save_as(&night).unwrap();
    assert!(
        files(&leftover) == gone_files,
        "the scan left there was written over"
    );
    let now = named(&e, "p");
    assert_ne!(now, leftover);
    assert!(
        folders::holds(&scan_root(&night), &now),
        "{}",
        now.display()
    );
    std::fs::remove_dir_all(&waiting).unwrap();
    serves(&mut opened(&night), &mine, cams[0]);
}
