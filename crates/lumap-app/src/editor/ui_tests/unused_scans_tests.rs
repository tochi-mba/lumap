//! "Remove unused scans..." through the real Tools menu of the Map: it lists only what nothing
//! names, with sizes, keeps everything when asked to, moves only after the danger button, and
//! refuses with a sentence when a file beside the show cannot be read.

#![allow(clippy::unwrap_used)]

use super::*;
use crate::editor::panels::steps::map::TOOLS_MENU;
use crate::editor::panels::unused_scans::{ALL_USED, CLOSE, KEEP, MENU_ITEM, REMOVE};
use std::path::Path;

/// A scan folder at `at`, its files saying `what`.
fn plant(at: &Path, what: &str) {
    std::fs::create_dir_all(at.join("captures")).unwrap();
    std::fs::write(at.join("scan.toml"), what).unwrap();
    std::fs::write(at.join("captures").join("one.png"), what.repeat(50)).unwrap();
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

    // Now nothing is unused.
    open_window(&mut h);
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
