//! "Remove unused scans..." through the real Tools menu of the Map: it lists only what nothing
//! names, with sizes, keeps everything when asked to, moves only after its button, deletes the
//! scans removed long ago only after the separate danger button, and refuses with a sentence
//! when a file beside the show cannot be read. What was moved away has a button that puts it
//! back, at once and later, also when nothing can be removed.

#![allow(clippy::unwrap_used)]

use super::*;
use crate::editor::panels::steps::map::TOOLS_MENU;
use crate::editor::panels::unused_scans::{
    put_back_name, ALL_USED, CLOSE, DELETE_OLD, KEEP, MENU_ITEM, NONE_AWAY, REMOVE,
};
use egui_kittest::kittest::NodeT as _;
use std::path::Path;

/// A scan folder at `at`, its files saying `what`.
fn plant(at: &Path, what: &str) {
    std::fs::create_dir_all(at.join("captures")).unwrap();
    std::fs::write(at.join("scan.toml"), what).unwrap();
    std::fs::write(at.join("captures").join("one.png"), what.repeat(50)).unwrap();
}

/// A scan lumap moved into `root`'s `.lumap-removed` in November 2023, long past its 30 days.
fn plant_removed(root: &Path, name: &str) -> PathBuf {
    let hold = root
        .join(".lumap-removed")
        .join(format!("1700000000-{name}"));
    plant(&hold.join(name), "removed long ago");
    let marker =
        format!("by = \"lumap\"\nmoved_at = 1700000000\nname = \"{name}\"\nfrom = \"{name}\"\n");
    std::fs::write(hold.join("removed-by-lumap.toml"), marker).unwrap();
    hold
}

/// A saved show in `dir` whose projector `left` has its scan in `gala.scan/left`, beside a scan
/// nothing names, open on the Map.
fn on_map(dir: &Path) -> Harness<'static, LumapApp> {
    let root = dir.join("gala.scan");
    plant(&root.join("left"), "in use");
    plant(&root.join("left.take-old"), "left behind");
    let mut project = demo_project();
    project.outputs[0].scan = Some("gala.scan/left".into());
    let show = dir.join("gala.lumap.toml");
    project.save(&show).unwrap();
    let mut h = harness(Editor::open(&show).unwrap());
    // No show another test left on the recent list counts here.
    h.state_mut().settings.recent.clear();
    h.state_mut().settings.last_setlist = None;
    design_surfaces(&mut h);
    h
}

fn open_window(h: &mut Harness<'static, LumapApp>) {
    click(h, TOOLS_MENU);
    click(h, MENU_ITEM);
}

#[test]
fn the_tools_menu_lists_only_unused_scans_and_moves_them_only_when_told() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let mut h = on_map(dir.path());
    let root = dir.path().join("gala.scan");
    let old = root.join("left.take-old");
    open_window(&mut h);
    assert!(h.query_by_label_contains("left.take-old (").is_some());
    assert!(
        h.query_by_label_contains("left (1 KB, last changed")
            .is_none(),
        "the scan the show names is listed"
    );
    // Keeping is the default and changes nothing.
    click(&mut h, KEEP);
    assert!(h.query_by_label(REMOVE).is_none());
    assert!(old.join("scan.toml").is_file());
    let before = std::fs::read(old.join("captures").join("one.png")).unwrap();

    open_window(&mut h);
    click(&mut h, REMOVE);
    assert!(!old.exists());
    assert!(root.join("left").join("scan.toml").is_file());
    let holds: Vec<_> = std::fs::read_dir(root.join(".lumap-removed"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    assert_eq!(holds.len(), 1);
    let moved = holds[0]
        .join("left.take-old")
        .join("captures")
        .join("one.png");
    assert_eq!(std::fs::read(moved).unwrap(), before);

    // Now nothing is unused, and the window says so at once.
    assert!(h.query_by_label(ALL_USED).is_some());
    click(&mut h, CLOSE);
    assert!(h.query_by_label(ALL_USED).is_none());
}

#[test]
fn a_file_beside_the_show_that_does_not_read_refuses_in_words() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let mut h = on_map(dir.path());
    std::fs::write(dir.path().join("gala.lumap"), "not a show {").unwrap();
    open_window(&mut h);
    assert!(h.query_by_label_contains("cannot read it").is_some());
    assert!(h.query_by_label(REMOVE).is_none());
    click(&mut h, CLOSE);
    assert!(dir
        .path()
        .join("gala.scan/left.take-old/scan.toml")
        .is_file());
}

#[test]
fn moving_leaves_old_removed_scans_and_only_the_delete_button_deletes_them() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let mut h = on_map(dir.path());
    let root = dir.path().join("gala.scan");
    let gone = plant_removed(&root, "left.take-gone");
    open_window(&mut h);
    assert!(h.query_by_label_contains("left.take-gone (").is_some());
    assert!(h.query_by_label(DELETE_OLD).is_some());
    click(&mut h, REMOVE);
    assert!(
        !root.join("left.take-old").exists(),
        "the unused scan moved"
    );
    assert!(
        gone.join("left.take-gone").join("scan.toml").is_file(),
        "moving deleted an old removed scan"
    );

    // Only the old one is left to ask about: no move button, and the danger button deletes it.
    assert!(h.query_by_label(REMOVE).is_none());
    click(&mut h, DELETE_OLD);
    assert!(!gone.exists());
    let moved: Vec<_> = std::fs::read_dir(root.join(".lumap-removed"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    assert_eq!(moved.len(), 1, "the scan moved a moment ago stays");
    assert!(moved[0].join("left.take-old").join("scan.toml").is_file());
}

#[test]
fn the_window_reads_the_setlist_saved_last_as_the_command_line_does() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let mut h = on_map(dir.path());
    let old = dir.path().join("gala.scan").join("left.take-old");
    // A show in another folder names the unused scan by its full path, and only the setlist
    // saved last names that show.
    let elsewhere = dir.path().join("elsewhere");
    std::fs::create_dir_all(&elsewhere).unwrap();
    let mut other = demo_project();
    other.outputs[0].scan = Some(old.display().to_string());
    let other_show = elsewhere.join("other.lumap.toml");
    other.save(&other_show).unwrap();
    let setlist = dir.path().join("tonight.lumap-setlist.toml");
    let text = format!("[[entries]]\npath = '{}'\n", other_show.display());
    std::fs::write(&setlist, text).unwrap();
    h.state_mut().settings.last_setlist = Some(setlist.clone());
    open_window(&mut h);
    assert!(
        h.query_by_label(ALL_USED).is_some(),
        "the saved setlist was not read"
    );
    click(&mut h, CLOSE);

    // A saved setlist on a drive that is not here refuses.
    let unplugged = dir.path().join("unplugged").join("show.lumap-setlist.toml");
    h.state_mut().settings.last_setlist = Some(unplugged);
    open_window(&mut h);
    assert!(h
        .query_by_label_contains("its folder is not here")
        .is_some());
    click(&mut h, CLOSE);
    assert!(old.join("scan.toml").is_file());
}

#[test]
fn a_scan_moved_away_is_put_back_from_the_same_window_at_once() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let mut h = on_map(dir.path());
    let old = dir.path().join("gala.scan").join("left.take-old");
    open_window(&mut h);
    assert!(h.query_by_label(NONE_AWAY).is_some());
    click(&mut h, REMOVE);
    assert!(!old.exists());
    click(&mut h, &put_back_name("left.take-old"));
    assert!(old.join("scan.toml").is_file());
    let status = h.state().editor.status.clone();
    assert!(status.contains("Put left.take-old back"), "{status}");
    // It is on the list of unused scans again, and no longer among those moved away.
    assert!(h.query_by_label(&put_back_name("left.take-old")).is_none());
    assert!(h.query_by_label(NONE_AWAY).is_some());
    assert!(h.query_by_label(REMOVE).is_some());
    click(&mut h, KEEP);
    assert!(h.query_by_label(NONE_AWAY).is_none(), "the window stayed");
}

#[test]
fn a_removed_scan_whose_name_is_taken_goes_back_under_the_name_on_its_button() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let mut h = on_map(dir.path());
    let root = dir.path().join("gala.scan");
    let hold = plant_removed(&root, "left");
    let there = std::fs::read(root.join("left").join("scan.toml")).unwrap();
    // The show's own file names `left`, so the old one is not offered for deleting.
    open_window(&mut h);
    assert!(h.query_by_label(&put_back_name("left")).is_none());
    assert!(h
        .query_by_label_contains("There is a scan called left now")
        .is_some());
    click(
        &mut h,
        &format!("{} as left.take-back", put_back_name("left")),
    );
    assert!(!hold.exists());
    assert_eq!(
        std::fs::read(root.join("left.take-back").join("scan.toml")).unwrap(),
        b"removed long ago"
    );
    assert_eq!(
        std::fs::read(root.join("left").join("scan.toml")).unwrap(),
        there
    );
}

#[test]
fn a_scan_the_show_misses_can_be_put_back_though_nothing_can_be_removed() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let mut h = on_map(dir.path());
    let root = dir.path().join("gala.scan");
    let hold = plant_removed(&root, "left");
    std::fs::remove_dir_all(root.join("left")).unwrap();
    open_window(&mut h);
    assert!(h.query_by_label(REMOVE).is_none());
    click(&mut h, &put_back_name("left"));
    assert!(root.join("left").join("scan.toml").is_file());
    assert!(!hold.exists());
    let status = h.state().editor.status.clone();
    assert!(status.contains("uses it again"), "{status}");
}

/// The words of the message that is said to be `means`.
fn message(h: &Harness<'static, LumapApp>, means: &str) -> Option<String> {
    h.root()
        .children_recursive()
        .map(|n| n.accesskit_node())
        .find(|n| n.description().as_deref() == Some(means))
        .and_then(|n| n.value().or_else(|| n.label()))
}

#[test]
fn the_window_says_done_or_could_not_and_not_by_a_colour_alone() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let mut h = on_map(dir.path());
    let old = dir.path().join("gala.scan").join("left.take-old");
    open_window(&mut h);
    click(&mut h, REMOVE);
    let done = message(&h, "Done").unwrap();
    assert!(done.contains("Moved 1 unused scan"), "{done}");
    // Another scan takes its name while the window is open: putting it back is refused.
    plant(&old, "in the way");
    click(&mut h, &put_back_name("left.take-old"));
    let why = message(&h, "Could not").unwrap();
    assert!(why.contains("was not put back"), "{why}");
    assert!(message(&h, "Done").is_none());
}
