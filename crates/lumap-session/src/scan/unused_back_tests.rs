//! Put back: a removed scan is listed with its name, size and age, comes back whole and only
//! where it came from, never over a scan that is there now, and never through what a marker
//! edited by hand says. What cannot go back stays where it is, with the reason. Folders inside
//! the test sandbox; one whole scan through a fake camera.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::takes_tests::{files, folder, named, scanned, serves, settle};
use super::unused_tests::{link_folder, plant, saved};
use super::*;
use crate::scan::scan_root;
use crate::scan::unused::{self, Back, REMOVED};
use std::path::{Path, PathBuf};

const MARKER: &str = "removed-by-lumap.toml";

/// A scan `name` in the removed folder of `root` as lumap leaves one, removed at `at`.
fn removed(root: &Path, name: &str, at: u64) -> PathBuf {
    let hold = root.join(REMOVED).join(format!("{at}-{name}"));
    plant(&hold.join(name), name);
    mark(&hold, name, at);
    hold
}

fn mark(hold: &Path, name: &str, at: u64) {
    // On another computer once: the path in it is not where the show is now.
    let text = format!(
        "by = \"lumap\"\nmoved_at = {at}\nname = '{name}'\nfrom = 'Z:\\gigs\\show.scan\\{name}'\n"
    );
    std::fs::write(hold.join(MARKER), text).unwrap();
}

#[test]
fn a_scan_moved_away_is_listed_at_once_and_comes_back_whole() {
    let dir = folder("back-whole");
    let mut e = saved(&dir);
    let root = scan_root(e.path.as_ref().unwrap());
    let old = root.join("left.take-old");
    plant(&old, "old");
    let before = files(&old);
    unused::remove(&e, false, Vec::new(), std::slice::from_ref(&old)).unwrap();
    assert!(!old.exists());

    let away = unused::away_of(&e).unwrap();
    assert_eq!(away.scans.len(), 1);
    let scan = &away.scans[0];
    assert_eq!(scan.back, Back::AsItWas);
    assert_eq!(
        scan.line(crate::mappings::now_unix()),
        "left.take-old (1 KB, removed today)"
    );
    let done = unused::put_back(&mut e, false, &scan.hold, None).unwrap();
    assert_eq!(done.folder, old);
    assert!(!done.in_use);
    assert!(
        done.said().contains("unused scans again"),
        "{}",
        done.said()
    );
    assert!(files(&old) == before, "the scan did not come back whole");
    assert!(!scan.hold.exists(), "an empty folder was left");
    assert_eq!(unused::away_of(&e).unwrap(), unused::Away::default());
    // It can be moved away again.
    let survey = unused::survey(&e, false, Vec::new()).unwrap();
    assert_eq!(survey.to_move(), [old]);
}

#[test]
fn a_scan_the_show_misses_comes_back_and_loads_at_once() {
    let camera = "camera (put back test)";
    let dir = folder("back-loads");
    let (session, mut e) = scanned(camera, &dir);
    let mut session = session;
    assert_eq!(session.adopt(&mut e), 1);
    drop(session);
    settle(&mut e);
    e.save().unwrap();
    let at = named(&e, "p");
    let kept = files(&at);
    let root = scan_root(e.path.as_ref().unwrap());
    let name = at.file_name().unwrap().to_str().unwrap().to_string();
    let hold = root.join(REMOVED).join(format!("1700000000-{name}"));
    std::fs::create_dir_all(&hold).unwrap();
    let dst = hold.join(&name);
    let mut last_err = None;
    for _ in 0..40 {
        match std::fs::rename(&at, &dst) {
            Ok(()) => {
                last_err = None;
                break;
            }
            Err(err) if err.kind() == std::io::ErrorKind::PermissionDenied => {
                last_err = Some(err);
                std::thread::sleep(std::time::Duration::from_millis(25));
            }
            Err(err) => panic!("rename failed: {err}"),
        }
    }
    if let Some(err) = last_err {
        panic!("rename stayed denied: {err}");
    }
    mark(&hold, &name, 1_700_000_000);

    // The show is opened without it: nothing can be removed, and the scan can still come back.
    let mut e = Editor::open(e.path.as_ref().unwrap()).unwrap();
    let base = e.base_dir();
    e.scans.sync(&e.project, &base);
    settle(&mut e);
    assert!(e.scans.error("p").is_some());
    assert!(unused::survey(&e, false, Vec::new()).is_err());
    let away = unused::away_of(&e).unwrap();
    let done = unused::put_back(&mut e, false, &away.scans[0].hold, None).unwrap();
    assert!(done.in_use);
    assert!(done.said().contains("uses it again"), "{}", done.said());
    serves(&mut e, &kept, camera);
}

#[test]
fn a_scan_whose_name_is_taken_is_refused_and_goes_back_under_another() {
    let dir = folder("back-taken");
    let mut e = saved(&dir);
    let root = scan_root(e.path.as_ref().unwrap());
    let there = files(&root.join("left"));
    let hold = removed(&root, "left", 1_700_000_000);
    let coming = files(&hold.join("left"));
    let why = unused::put_back(&mut e, false, &hold, None).unwrap_err();
    assert!(why.contains("there is a scan called left now"), "{why}");
    assert_eq!(files(&hold.join("left")), coming);

    let list = |e: &Editor| unused::away_of(e).unwrap().scans.remove(0).back;
    assert_eq!(list(&e), Back::Renamed("left.take-back".into()));
    plant(&root.join("left.take-back"), "taken too");
    assert_eq!(list(&e), Back::Renamed("left.take-back-2".into()));
    let done = unused::put_back(&mut e, false, &hold, Some("left.take-back-2")).unwrap();
    assert!(
        done.said().contains("as left.take-back-2"),
        "{}",
        done.said()
    );
    assert_eq!(files(&root.join("left.take-back-2")), coming);
    assert_eq!(files(&root.join("left")), there, "the scan there changed");
}

#[test]
fn a_scan_a_stopped_swap_set_aside_keeps_its_name() {
    // Loading `right` would remove `right.going` once `right` is there: the only copy of it.
    let dir = folder("back-going");
    let e = saved(&dir);
    let root = scan_root(e.path.as_ref().unwrap());
    plant(&root.join("right.going"), "set aside");
    removed(&root, "right", 1_700_000_000);
    let scan = unused::away_of(&e).unwrap().scans.remove(0);
    assert_eq!(scan.back, Back::Renamed("right.take-back".into()));
}

#[test]
fn a_marker_edited_by_hand_never_moves_anything_out_of_the_scan_folder() {
    let dir = folder("back-edited");
    let mut e = saved(&dir);
    let root = scan_root(e.path.as_ref().unwrap());
    let evil = "left.take-/../../../evil";
    let hold = removed(&root, "left.take-a", 1_700_000_000);
    mark(&hold, evil, 1_700_000_000);
    let away = unused::away_of(&e).unwrap();
    assert!(away.scans.is_empty(), "{:?}", away.scans);
    assert_eq!(away.unknown, std::slice::from_ref(&hold));
    assert!(unused::put_back(&mut e, false, &hold, None).is_err());

    // Nor does the name it is asked to go back under.
    mark(&hold, "left.take-a", 1_700_000_000);
    for odd in [evil, "..", "../evil", ""] {
        assert!(
            unused::put_back(&mut e, false, &hold, Some(odd)).is_err(),
            "{odd:?}"
        );
    }
    // Nor a folder that is not among the removed ones.
    let elsewhere = dir.join("elsewhere");
    plant(&elsewhere.join("left.take-b"), "b");
    mark(&elsewhere, "left.take-b", 1_700_000_000);
    assert!(unused::put_back(&mut e, false, &elsewhere, None).is_err());
    assert!(elsewhere.join("left.take-b").join("scan.toml").is_file());
    assert!(hold.join("left.take-a").join("scan.toml").is_file());
    // The path in the marker leads to another drive: the scan goes beside the show all the same.
    let done = unused::put_back(&mut e, false, &hold, None).unwrap();
    assert_eq!(done.folder, root.join("left.take-a"));
}

#[test]
fn what_is_half_gone_or_not_lumaps_stays_and_is_said() {
    let dir = folder("back-half");
    let mut e = saved(&dir);
    let root = scan_root(e.path.as_ref().unwrap());
    let half = removed(&root, "left.take-half", 1_700_000_000);
    std::fs::remove_file(half.join("left.take-half").join("scan.toml")).unwrap();
    // Moved back by hand: only its marker is left, and it is not listed.
    let by_hand = removed(&root, "left.take-hand", 1_700_000_100);
    std::fs::rename(by_hand.join("left.take-hand"), root.join("left.take-hand")).unwrap();
    // A folder of the person's own, and one whose marker does not read.
    let own = root.join(REMOVED).join("my things");
    plant(&own, "mine");
    let garbled = removed(&root, "left.take-garbled", 1_700_000_200);
    std::fs::write(garbled.join(MARKER), "by = lumap {").unwrap();

    let away = unused::away_of(&e).unwrap();
    assert_eq!(away.scans.len(), 1);
    assert_eq!(away.scans[0].name, "left.take-half");
    assert!(matches!(&away.scans[0].back, Back::No(why) if why.contains("scan.toml")));
    assert_eq!(away.unknown, [garbled.clone(), own.clone()]);
    let why = unused::put_back(&mut e, false, &half, None).unwrap_err();
    assert!(why.contains("part of it is gone"), "{why}");
    for kept in [half.join("left.take-half"), garbled, own] {
        assert!(kept.is_dir(), "{} went", kept.display());
    }
}

#[test]
fn what_else_lies_beside_a_removed_scan_stays() {
    let dir = folder("back-beside");
    let mut e = saved(&dir);
    let root = scan_root(e.path.as_ref().unwrap());
    let hold = removed(&root, "left.take-a", 1_700_000_000);
    std::fs::write(hold.join("note.txt"), "mine").unwrap();
    unused::put_back(&mut e, false, &hold, None).unwrap();
    assert!(root.join("left.take-a").join("scan.toml").is_file());
    assert_eq!(std::fs::read(hold.join("note.txt")).unwrap(), b"mine");
}

#[test]
fn a_link_where_the_removed_scan_was_is_not_followed() {
    let dir = folder("back-link");
    let mut e = saved(&dir);
    let root = scan_root(e.path.as_ref().unwrap());
    let outside = folder("back-link-outside");
    plant(&outside, "someone else's");
    let hold = root.join(REMOVED).join("1700000000-left.take-a");
    std::fs::create_dir_all(&hold).unwrap();
    mark(&hold, "left.take-a", 1_700_000_000);
    assert!(link_folder(&outside, &hold.join("left.take-a")), "no link");
    let away = unused::away_of(&e).unwrap();
    assert!(matches!(&away.scans[0].back, Back::No(why) if why.contains("link")));
    assert!(unused::put_back(&mut e, false, &hold, None).is_err());
    assert!(outside.join("scan.toml").is_file());
    assert!(!root.join("left.take-a").exists());
}

#[test]
fn nothing_goes_back_during_a_show_or_a_scan_and_an_old_one_still_does() {
    let dir = folder("back-busy");
    let mut e = saved(&dir);
    let root = scan_root(e.path.as_ref().unwrap());
    // Long past its days, and one dated ahead of the clock.
    let old = removed(&root, "left.take-old", 1_600_000_000);
    let ahead = removed(&root, "left.take-ahead", 90_000_000_000);
    e.show_mode = true;
    assert_eq!(
        unused::put_back(&mut e, false, &old, None).unwrap_err(),
        unused::SHOW_RUNNING
    );
    e.show_mode = false;
    assert_eq!(
        unused::put_back(&mut e, true, &old, None).unwrap_err(),
        unused::SCANNING
    );
    let away = unused::away_of(&e).unwrap();
    let names: Vec<&str> = away.scans.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["left.take-ahead", "left.take-old"]);
    let line = away.scans[0].line(1_700_000_000);
    assert!(line.contains("a day lumap cannot tell"), "{line}");
    for hold in [&old, &ahead] {
        unused::put_back(&mut e, false, hold, None).unwrap();
    }
    assert!(root.join("left.take-old").is_dir() && root.join("left.take-ahead").is_dir());
}

#[test]
fn a_show_never_saved_has_no_removed_scans() {
    let mut e = Editor::new(lumap_core::project::demo_project(), None);
    assert_eq!(unused::away_of(&e).unwrap(), unused::Away::default());
    let why = unused::put_back(&mut e, false, Path::new("x"), None).unwrap_err();
    assert_eq!(why, unused::NOT_SAVED);
}
