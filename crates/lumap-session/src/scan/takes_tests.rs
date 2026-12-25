//! What a projector's folder holds is always the scan the show says it has: after a new scan,
//! undo and redo point it at folders that still hold each scan whole; saving clears only the
//! scans this window made that nothing can name, and opening clears nothing (another window,
//! a crash, a file from another computer, a draft on offer); a saved room's scan is copied
//! whole, into a show and into the room. Whole scans through a fake camera, in folders inside
//! the test sandbox.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::tests::run_scan;
use super::*;
use crate::scan::light::ERROR_FILE;
use std::collections::BTreeMap;
use std::path::Path;
use std::time::{Duration, Instant};

/// A folder of its own in the sandbox for the test `name`, empty.
pub(super) fn folder(name: &str) -> PathBuf {
    let dir = crate::folders::sandbox_root().join("scan-takes").join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Runs a whole scan of `p` through the camera `name` for the show `dir/show.lumap.toml`,
/// until it is done, not yet taken in.
pub(super) fn scanned(name: &str, dir: &Path) -> (ScanSession, Editor) {
    let (session, editor) = run_scan(name, 0, |n| n.saturating_sub(9), usize::MAX, dir);
    assert_eq!(session.phase(), &Phase::Done, "{:?}", session.problems());
    (session, editor)
}

/// Every file of a folder, by its name inside it, with what it holds.
pub(super) type Files = BTreeMap<PathBuf, Vec<u8>>;

/// Every file under `dir`, by its name inside `dir`, with what it holds.
pub(super) fn files(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    fn walk(dir: &Path, top: &Path, out: &mut BTreeMap<PathBuf, Vec<u8>>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(&path, top, out);
            } else {
                let name = path.strip_prefix(top).unwrap().to_path_buf();
                out.insert(name, std::fs::read(&path).unwrap());
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(dir, dir, &mut out);
    out
}

/// Takes in what the scan store loads until it is done.
pub(super) fn settle(e: &mut Editor) {
    let until = Instant::now() + Duration::from_mins(2);
    while e.scans.any_loading() && Instant::now() < until {
        e.scans.receive();
        std::thread::sleep(Duration::from_millis(10));
    }
    e.scans.receive();
    assert!(!e.scans.any_loading(), "the scans did not settle");
}

/// The folder the show points projector `id` at.
pub(super) fn named(e: &Editor, id: &str) -> PathBuf {
    let name = e.project.output(id).unwrap().scan.clone().expect("a scan");
    lumap_sources::resolve(&name, &e.base_dir())
}

/// The folder holds what the show says projector `p` has, and the store serves the scan in it,
/// taken through the camera `camera`.
pub(super) fn serves(e: &mut Editor, want: &BTreeMap<PathBuf, Vec<u8>>, camera: &str) {
    settle(e);
    let at = named(e, "p");
    assert!(files(&at) == *want, "{} holds another scan", at.display());
    let scan = e.scans.get("p").expect("the store serves a scan");
    assert_eq!(scan.folder, at);
    assert_eq!(scan.stats.camera, camera);
}

/// Scans `p` twice for the show in `dir`, taking each into `e` (the first scan's editor).
/// Returns that editor and each scan's camera and files.
fn scanned_twice(dir: &Path) -> (Editor, [(String, Files); 2]) {
    let cams = ["first camera (takes test)", "second camera (takes test)"];
    let (mut first, mut e) = scanned(cams[0], dir);
    assert_eq!(first.adopt(&mut e), 1);
    let one = files(&named(&e, "p"));
    // The second scan is made for the same show and taken into it.
    let (mut second, _) = scanned(cams[1], dir);
    assert_eq!(second.adopt(&mut e), 1);
    let two = files(&named(&e, "p"));
    assert!(one != two, "the two scans are told apart by their camera");
    (e, [(cams[0].into(), one), (cams[1].into(), two)])
}

#[test]
fn undo_and_redo_after_a_new_scan_bring_back_each_scan_whole() {
    let dir = folder("undo-redo");
    let (mut e, [(cam1, one), (cam2, two)]) = scanned_twice(&dir);
    serves(&mut e, &two, &cam2);
    assert!(e.undo(), "taking in the second scan is a step of its own");
    serves(&mut e, &one, &cam1);
    assert!(e.redo());
    serves(&mut e, &two, &cam2);
    // And back once more: nothing was lost on the way.
    assert!(e.undo());
    serves(&mut e, &one, &cam1);
}

#[test]
fn saving_removes_only_a_scan_neither_undo_nor_redo_can_reach() {
    let dir = folder("save-reach");
    let (mut e, [(cam1, one), (_, two)]) = scanned_twice(&dir);
    let show = e.path.clone().unwrap();
    let auto = crate::autosave::autosave_path(&show);
    let first = crate::scan::scan_root(&show).join("p");
    let second = named(&e, "p");
    assert_ne!(second, first);
    // The second scan is undone before any file names it: saving keeps it, a redo away.
    assert!(e.undo());
    e.save().unwrap();
    assert!(files(&second) == two, "redo's scan went");
    // Replaced by a third scan, the second can no longer be reached, and no saved file or
    // autosave ever named it: the next save removes it, and keeps what undo reaches.
    let (mut third, _) = scanned("third camera (takes test)", &dir);
    assert_eq!(third.adopt(&mut e), 1);
    let now = named(&e, "p");
    assert!(
        !auto.exists(),
        "an autosave was written, so the removal proves nothing"
    );
    e.save().unwrap();
    assert!(!second.exists(), "a scan nothing can reach stayed");
    assert!(now.join("scan.toml").is_file());
    assert!(e.undo());
    serves(&mut e, &one, &cam1);
    assert!(e.redo());
    assert_eq!(named(&e, "p"), now);
}

#[test]
fn a_scan_a_saved_file_named_is_kept_after_undo_an_edit_and_a_save() {
    let dir = folder("saved-once");
    let (mut e, [_, (cam2, two)]) = scanned_twice(&dir);
    let show = e.path.clone().unwrap();
    let second = named(&e, "p");
    e.save().unwrap();
    // The file now names the second scan; someone copies it.
    let copy = dir.join("copy.lumap.toml");
    std::fs::copy(&show, &copy).unwrap();
    // Undone, then any edit drops the redo step, then saved.
    assert!(e.undo());
    e.edit(|p| p.name = "later".into());
    e.save().unwrap();
    assert!(files(&second) == two, "a scan a saved file named went");
    let mut copied = Editor::open(&copy).unwrap();
    let base = copied.base_dir();
    copied.scans.sync(&copied.project, &base);
    serves(&mut copied, &two, &cam2);
}

#[test]
fn a_scan_taken_before_a_recovery_is_accepted_survives_the_next_save() {
    let dir = folder("before-recovery");
    let cams = [
        "first camera (recovery test)",
        "second camera (recovery test)",
    ];
    let (mut first, mut e) = scanned(cams[0], &dir);
    assert_eq!(first.adopt(&mut e), 1);
    e.save().unwrap();
    let show = e.path.clone().unwrap();
    let auto = crate::autosave::autosave_path(&show);
    e.project.save(&auto).unwrap();
    drop(e);
    let mut opened = Editor::open(&show).unwrap();
    opened.offer_recovery(auto);
    let (mut second, _) = scanned(cams[1], &dir);
    assert_eq!(second.adopt(&mut opened), 1);
    let taken = named(&opened, "p");
    let two = files(&taken);
    // Accepting the draft clears the undo history; the next save keeps the scan taken before.
    assert!(opened.recover());
    opened.save().unwrap();
    assert!(
        files(&taken) == two,
        "the scan taken before the recovery went"
    );
}

#[test]
fn two_windows_on_one_show_never_remove_each_others_scans() {
    let dir = folder("two-windows");
    let cams = [
        "first camera (windows test)",
        "second camera (windows test)",
    ];
    let (mut first, mut a) = scanned(cams[0], &dir);
    assert_eq!(first.adopt(&mut a), 1);
    a.save().unwrap();
    let show = a.path.clone().unwrap();
    // The same show opened in a second window.
    let mut b = Editor::open(&show).unwrap();
    // The first window takes in a new scan and has not saved it.
    let (mut second, _) = scanned(cams[1], &dir);
    assert_eq!(second.adopt(&mut a), 1);
    let taken = named(&a, "p");
    let two = files(&taken);
    // The second window saves, and the show is opened once more.
    b.save().unwrap();
    drop(Editor::open(&show).unwrap());
    assert!(files(&taken) == two, "the other window's scan went");
    serves(&mut a, &two, cams[1]);
}

#[test]
fn a_scan_taken_just_before_lumap_stops_is_still_there_when_the_show_opens() {
    let dir = folder("stopped");
    let cams = ["first camera (stop test)", "second camera (stop test)"];
    let (mut first, mut e) = scanned(cams[0], &dir);
    assert_eq!(first.adopt(&mut e), 1);
    e.save().unwrap();
    let show = e.path.clone().unwrap();
    let saved = named(&e, "p");
    let one = files(&saved);
    let (mut second, _) = scanned(cams[1], &dir);
    assert_eq!(second.adopt(&mut e), 1);
    let taken = named(&e, "p");
    let two = files(&taken);
    // lumap stops before it wrote an autosave (a show went live at once); the watchdog opens
    // the show again.
    drop(e);
    let mut opened = Editor::open(&show).unwrap();
    assert!(files(&taken) == two, "the scan just taken went");
    let base = opened.base_dir();
    opened.scans.sync(&opened.project, &base);
    serves(&mut opened, &one, cams[0]);
}

#[test]
fn a_show_naming_a_scan_that_is_not_here_removes_none_that_are() {
    let dir = folder("not-here");
    let (mut first, mut e) = scanned("first camera (elsewhere test)", &dir);
    assert_eq!(first.adopt(&mut e), 1);
    e.save().unwrap();
    let show = e.path.clone().unwrap();
    let here = named(&e, "p");
    let one = files(&here);
    // The show file comes back from another computer, naming a scan made there.
    let mut sent = e.project.clone();
    sent.outputs[0].scan = Some("show.scan/p.take-from-another-computer".into());
    sent.save(&show).unwrap();
    drop(e);
    let mut opened = Editor::open(&show).unwrap();
    assert!(files(&here) == one, "the scan here was changed");
    // A scan taken here, undone, then saved: the show names a scan that is not here, so
    // nothing is removed.
    let (mut second, _) = scanned("second camera (elsewhere test)", &dir);
    assert_eq!(second.adopt(&mut opened), 1);
    let taken = named(&opened, "p");
    assert!(opened.undo());
    opened.save().unwrap();
    assert!(
        taken.join("scan.toml").is_file(),
        "the scan taken here went"
    );
    assert!(files(&here) == one, "the scan here was changed");
}

#[test]
fn a_scan_taken_while_a_draft_on_offer_names_the_old_one_leaves_it_for_the_draft() {
    let dir = folder("draft-on-offer");
    let cams = ["first camera (draft test)", "second camera (draft test)"];
    let (mut first, mut e) = scanned(cams[0], &dir);
    assert_eq!(first.adopt(&mut e), 1);
    e.save().unwrap();
    let show = e.path.clone().unwrap();
    let old = named(&e, "p");
    let one = files(&old);
    // The draft names the scan; the file, saved earlier, names none.
    let auto = crate::autosave::autosave_path(&show);
    e.project.save(&auto).unwrap();
    let mut bare = e.project.clone();
    bare.outputs[0].scan = None;
    bare.save(&show).unwrap();
    drop(e);
    let mut opened = Editor::open(&show).unwrap();
    opened.offer_recovery(auto);
    // A scan is taken before the person chooses about the draft.
    let (mut second, _) = scanned(cams[1], &dir);
    assert_eq!(second.adopt(&mut opened), 1);
    assert_ne!(named(&opened, "p"), old);
    assert!(files(&old) == one, "the draft's scan was written over");
    // Bringing the draft back brings back its scan as it was.
    assert!(opened.recover());
    serves(&mut opened, &one, cams[0]);
}

/// Writes a whole scan of projector `left` into `at`, with a glow picture when `glow`.
fn scan_into(at: &Path, glow: bool) {
    let mut scan = crate::scan::leaning_scan("left");
    scan.folder = at.to_path_buf();
    let color = Rgba::from_gray(&scan.white);
    scan.save(&color).unwrap();
    if glow {
        std::fs::copy(at.join("white.png"), at.join("glow.png")).unwrap();
    } else {
        let _ = std::fs::remove_file(at.join("glow.png"));
    }
}

/// A room spot `name` saved in `dir`'s library from a show whose `left` scan has a glow picture
/// when `glow`. Returns the map file and the files of the library's copy of the scan.
fn spot(dir: &Path, name: &str, glow: bool) -> (PathBuf, BTreeMap<PathBuf, Vec<u8>>) {
    let show_dir = dir.join(format!("{name}-show"));
    scan_into(&show_dir.join("gala.scan").join("left"), glow);
    let mut p = lumap_core::project::demo_project();
    p.outputs[0].scan = Some("gala.scan/left".into());
    p.outputs[1].scan = None;
    let lib = dir.join("mappings");
    let show = show_dir.join("gala.lumap.toml");
    let saved = crate::mappings::save_in(&lib, &p, Some(&show), name, "", true).unwrap();
    let in_lib = lib
        .join(format!("{}.scan", crate::mappings::slugify(name)))
        .join("left");
    (saved.path, files(&in_lib))
}

#[test]
fn a_spot_applied_again_to_a_saved_show_brings_none_of_the_first_and_undoes() {
    let dir = folder("apply-again");
    let (glowing, with_glow) = spot(&dir, "Glowing", true);
    let (plain, without) = spot(&dir, "Plain", false);
    assert!(with_glow.contains_key(Path::new("glow.png")));
    assert!(!without.contains_key(Path::new("glow.png")));
    let show = dir.join("night.lumap.toml");
    let mut e = Editor::new(lumap_core::Project::default(), Some(show));
    e.apply_mapping_file(&glowing).unwrap();
    let first = named(&e, "left");
    assert!(
        files(&first) == with_glow,
        "the first spot was not copied whole"
    );
    e.apply_mapping_file(&plain).unwrap();
    let second = named(&e, "left");
    assert!(
        files(&second) == without,
        "the second spot's scan has files of the first"
    );
    // Undo finds the first spot's scan as it was applied.
    assert!(e.undo());
    assert_eq!(named(&e, "left"), first);
    assert!(files(&first) == with_glow, "the first spot's scan changed");
}

#[test]
fn a_saved_spot_keeps_the_scans_error_map_and_the_extra_cameras_views() {
    let dir = folder("spot-whole");
    let (mut session, mut e) = scanned("camera (whole spot test)", &dir);
    assert_eq!(session.adopt(&mut e), 1);
    e.save().unwrap();
    let at = named(&e, "p");
    assert!(
        at.join(ERROR_FILE).is_file(),
        "the scan wrote its error map"
    );
    // What an extra camera saw of the projector, as a scan with one keeps it.
    let view = at.join("views").join("side");
    std::fs::create_dir_all(&view).unwrap();
    std::fs::write(view.join("scan.toml"), "camera = \"side\"\n").unwrap();
    let lib = dir.join("mappings");
    crate::mappings::save_in(&lib, &e.project, e.path.as_deref(), "Desk", "", true).unwrap();
    let in_lib = files(&lib.join("desk.scan").join("p"));
    assert!(in_lib.contains_key(Path::new(ERROR_FILE)), "the error map");
    assert!(in_lib.contains_key(&Path::new("views").join("side").join("scan.toml")));
    assert!(in_lib == files(&at), "the saved spot is not the whole scan");
}
