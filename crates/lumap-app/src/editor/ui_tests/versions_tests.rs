//! "Earlier versions..." through the real Menu: a show saved three times gets its first save
//! back in two clicks and the third back with Undo, a show never saved says what to do, the way
//! in stands beside *Recover*, the rows and buttons stay put while the list is read again, and a
//! scan an earlier version names is never called unused.

#![allow(clippy::unwrap_used)]

use super::*;
use crate::editor::panels::versions::{
    put_back_name, Open, CLOSE, MENU_ITEM, NONE_YET, TITLE, UNDO, UNDONE,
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

/// The widget behind each of those buttons, from the top.
fn widgets(h: &Harness<'static, LumapApp>) -> Vec<String> {
    let start = put_back_name("");
    let mut found: Vec<(f32, String)> = h
        .query_all_by_label_contains(&start)
        .map(|n| (n.rect().top(), format!("{:?}", n.accesskit_node().id())))
        .collect();
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    found.into_iter().map(|(_, id)| id).collect()
}

/// Fails unless the button called `label` is still at `was`.
fn still_at(h: &Harness<'static, LumapApp>, label: &str, was: egui::Rect) {
    let now = h.get_by_label(label).rect();
    let moved = (now.min - was.min).length();
    assert!(moved < 1.0, "{label} moved from {was:?} to {now:?}");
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
fn the_rows_stay_while_the_list_is_read_again_and_undo_does_not_move() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let mut h = saved_three_times(dir.path());
    menu(&mut h, "Menu", MENU_ITEM);
    until(&mut h, |h| buttons(h).len() == 2);
    let names = buttons(&h);
    let rows = widgets(&h);
    let close = h.get_by_label(CLOSE).rect();
    h.state_mut().panels.versions.as_mut().unwrap().hold_news();
    click(&mut h, &names[1]);
    assert_eq!(h.state().editor.project.name, "one");

    // The new list has not come: the old one stands, greyed out, and a press on it does nothing.
    assert_eq!(buttons(&h), names);
    for name in &names {
        assert!(h.get_by_label(name).accesskit_node().is_disabled());
    }
    click(&mut h, &names[0]);
    assert_eq!(h.state().editor.project.name, "one");
    still_at(&h, CLOSE, close);

    // It comes between the press on Undo and the release.
    until(&mut h, |h| {
        let window = h.state().panels.versions.as_ref();
        window.is_some_and(Open::holds_a_list)
    });
    assert_eq!(buttons(&h), names);
    let undo = h.get_by_label(UNDO).rect();
    h.hover_at(undo.center());
    h.drag_at(undo.center());
    h.run_steps(1);
    let ctx = h.ctx.clone();
    let window = h.state_mut().panels.versions.as_mut().unwrap();
    window.let_news_in(&ctx);
    // One frame only: a press held for 0.8 s is no click, and a frame here is a quarter of one.
    h.run_steps(1);
    let now = widgets(&h);
    assert_eq!(now.len(), 3, "what was open is on top of the two");
    assert_eq!(now[1..], rows[..], "a version's button went to another");
    still_at(&h, UNDO, undo);
    still_at(&h, CLOSE, close);
    h.drop_at(undo.center());
    settle(&mut h);
    assert_eq!(h.state().editor.project.name, "three");
    assert!(h.query_all_by_label(UNDONE).count() > 0);
    still_at(&h, CLOSE, close);
}

/// The new list puts a row on top, so another version is under the pointer than a moment before.
#[test]
fn a_press_just_after_the_rows_moved_puts_nothing_back() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let mut h = saved_three_times(dir.path());
    menu(&mut h, "Menu", MENU_ITEM);
    until(&mut h, |h| buttons(h).len() == 2);
    let names = buttons(&h);
    h.state_mut().panels.versions.as_mut().unwrap().hold_news();
    click(&mut h, &names[1]);
    until(&mut h, |h| {
        let window = h.state().panels.versions.as_ref();
        window.is_some_and(Open::holds_a_list)
    });
    let ctx = h.ctx.clone();
    let window = h.state_mut().panels.versions.as_mut().unwrap();
    window.let_news_in(&ctx);
    h.run_steps(1);
    let top = buttons(&h)[0].clone();
    assert_ne!(top, names[0], "what was open is on top now");
    let there = h.get_by_label(&top).rect().center();
    h.drag_at(there);
    h.drop_at(there);
    h.run_steps(1);
    assert_eq!(h.state().editor.project.name, "one");

    // Once the rows have rested, the same button works.
    settle(&mut h);
    click(&mut h, &top);
    assert_eq!(h.state().editor.project.name, "three");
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
