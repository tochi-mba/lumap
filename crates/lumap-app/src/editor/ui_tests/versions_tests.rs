//! "Earlier versions..." through the real Menu: a show saved three times gets its first save
//! back in two clicks and the third back with Undo, a show never saved says what to do, the way
//! in stands beside *Recover*, and a scan an earlier version names is never called unused.

#![allow(clippy::unwrap_used)]

use super::*;
use crate::editor::panels::versions::{
    put_back_name, CLOSE, MENU_ITEM, NONE_YET, TITLE, UNDO, UNDONE,
};
use egui_kittest::kittest::NodeT;
use lumap_session::versions::{Store, Why, NOT_SAVED};
use std::time::{Duration, Instant};

/// Runs frames until `there` holds: the list is read on a thread.
fn until(h: &mut Harness<'static, LumapApp>, there: impl Fn(&Harness<'static, LumapApp>) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(30);
    while !there(h) {
        assert!(Instant::now() < deadline, "the list never came");
        std::thread::sleep(Duration::from_millis(10));
        h.run_steps(1);
    }
    settle(h);
}

/// The buttons that put a version back, by their names, from the top.
fn buttons(h: &Harness<'static, LumapApp>) -> Vec<String> {
    let start = put_back_name("");
    let mut found: Vec<(f32, String)> = h
        .query_all_by_label_contains(&start)
        .map(|n| {
            (
                n.rect().top(),
                n.accesskit_node().label().unwrap_or_default(),
            )
        })
        .collect();
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    found.into_iter().map(|(_, name)| name).collect()
}

/// A show saved as "one", "two" and "three", open in the editor.
fn saved_three_times(dir: &std::path::Path) -> Harness<'static, LumapApp> {
    let show = dir.join("gala.lumap.toml");
    let mut project = demo_project();
    project.name = "one".into();
    project.save(&show).unwrap();
    let mut e = Editor::open(&show).unwrap();
    for name in ["two", "three"] {
        assert!(e.edit(|p| p.name = name.into()));
        e.save().unwrap();
    }
    harness(e)
}

#[test]
fn the_first_save_comes_back_in_two_clicks_and_undo_returns_the_third() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let mut h = saved_three_times(dir.path());
    menu(&mut h, "Menu", MENU_ITEM);
    until(&mut h, |h| buttons(h).len() == 2);
    // "two" is on top and "one" under it, told apart though both are of this minute.
    let names = buttons(&h);
    assert_ne!(names[0], names[1]);
    click(&mut h, &names[1]);
    assert_eq!(h.state().editor.project.name, "one");
    assert!(h.query_all_by_label_contains("Save to keep it").count() > 0);

    click(&mut h, UNDO);
    assert_eq!(h.state().editor.project.name, "three");
    assert!(h.query_all_by_label(UNDONE).count() > 0);
    assert!(h.query_by_label(UNDO).is_none(), "nothing left to undo");
    click(&mut h, CLOSE);
    assert!(h.query_by_label(TITLE).is_none());
}

#[test]
fn the_list_says_so_when_there_is_nothing_to_show() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    menu(&mut h, "Menu", MENU_ITEM);
    until(&mut h, |h| h.query_by_label(NOT_SAVED).is_some());

    let dir = tempfile::tempdir().unwrap();
    let show = dir.path().join("gala.lumap.toml");
    demo_project().save(&show).unwrap();
    let mut h = harness(Editor::open(&show).unwrap());
    menu(&mut h, "Menu", MENU_ITEM);
    until(&mut h, |h| h.query_by_label(NONE_YET).is_some());
}

#[test]
fn the_window_goes_when_a_show_starts() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let mut h = saved_three_times(dir.path());
    menu(&mut h, "Menu", MENU_ITEM);
    until(&mut h, |h| buttons(h).len() == 2);
    h.state_mut().editor.enter_show_mode();
    settle(&mut h);
    assert!(h.query_by_label(TITLE).is_none());
    assert!(h.state().panels.versions.is_none());
}

#[test]
fn the_way_in_stands_beside_recover_and_the_question_comes_back_after_it() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let mut h = saved_three_times(dir.path());
    let show = dir.path().join("gala.lumap.toml");
    let auto = crate::autosave::autosave_path(&show);
    std::fs::copy(&show, &auto).unwrap();
    h.state_mut().editor.recovery = Some(auto);
    settle(&mut h);
    assert!(h.query_by_label("Recover").is_some());
    click(&mut h, MENU_ITEM);
    until(&mut h, |h| buttons(h).len() == 2);
    assert!(h.query_by_label("Recover").is_none());
    click(&mut h, CLOSE);
    assert!(h.query_by_label("Recover").is_some());
}

#[test]
fn a_scan_only_an_earlier_version_names_is_not_unused() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    for name in ["left", "left.take-old", "left.take-lost"] {
        let at = dir.path().join("gala.scan").join(name);
        std::fs::create_dir_all(&at).unwrap();
        std::fs::write(at.join("scan.toml"), "a scan").unwrap();
    }
    let show = dir.path().join("gala.lumap.toml");
    let mut project = demo_project();
    project.outputs[0].scan = Some("gala.scan/left.take-old".into());
    let old = project.to_toml().unwrap();
    project.outputs[0].scan = Some("gala.scan/left".into());
    project.save(&show).unwrap();
    Store::of(&show)
        .keep(&old, 1_797_854_400, Why::Saved)
        .unwrap();
    let mut h = harness(Editor::open(&show).unwrap());
    h.state_mut().settings.recent.clear();
    h.state_mut().settings.last_setlist = None;
    design_surfaces(&mut h);
    click(&mut h, crate::editor::panels::steps::map::TOOLS_MENU);
    click(&mut h, crate::editor::panels::unused_scans::MENU_ITEM);
    assert!(h.query_by_label_contains("left.take-lost (").is_some());
    assert!(h.query_by_label_contains("left.take-old (").is_none());
}

#[test]
fn the_earlier_versions_hold_the_keys_and_escape_closes_them() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let mut h = saved_three_times(dir.path());
    menu(&mut h, "Menu", MENU_ITEM);
    until(&mut h, |h| buttons(h).len() == 2);
    super::sheet_keys_tests::holds_the_keys_and_closes_on_escape(&mut h, TITLE);
    assert_eq!(h.state().editor.project.name, "three");
}
