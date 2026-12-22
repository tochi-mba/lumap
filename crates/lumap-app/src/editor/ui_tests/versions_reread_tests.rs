//! "Earlier versions..." while its list is read again, after one was put back: the rows stay,
//! greyed out, and Undo and Close do not move when the new rows come in under a press.

use super::*;
use crate::editor::panels::versions::{put_back_name, Open, CLOSE, MENU_ITEM, UNDO, UNDONE};
use egui_kittest::kittest::NodeT;
use lumap_session::versions::reader::News;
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

/// The buttons that put a version back, from the top: what each is called, and whether it can
/// be pressed.
fn buttons(h: &Harness<'static, LumapApp>) -> Vec<(String, bool)> {
    let start = put_back_name("");
    let mut found: Vec<(f32, String, bool)> = h
        .query_all_by_label_contains(&start)
        .map(|n| {
            let node = n.accesskit_node();
            let name = node.label().unwrap_or_default();
            (n.rect().top(), name, !node.is_disabled())
        })
        .collect();
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    found
        .into_iter()
        .map(|(_, name, can)| (name, can))
        .collect()
}

fn window(h: &mut Harness<'static, LumapApp>) -> &mut Open {
    h.state_mut().panels.versions.as_mut().unwrap()
}

/// Where Undo and Close are.
fn undo_and_close(h: &Harness<'static, LumapApp>) -> [egui::Rect; 2] {
    [UNDO, CLOSE].map(|name| h.get_by_label(name).rect())
}

#[test]
fn undo_stays_under_the_pointer_when_the_list_comes_in_during_the_press() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let show = dir.path().join("gala.lumap.toml");
    let mut project = demo_project();
    project.name = "one".into();
    project.save(&show).unwrap();
    let mut e = Editor::open(&show).unwrap();
    for name in ["two", "three"] {
        assert!(e.edit(|p| p.name = name.into()));
        e.save().unwrap();
    }
    let mut h = harness(e);
    menu(&mut h, "Menu", MENU_ITEM);
    until(&mut h, |h| buttons(h).len() == 2);
    let before = buttons(&h);
    assert!(before.iter().all(|(_, can)| *can), "{before:?}");

    // "one" is put back, and what the thread reads after it is held back.
    window(&mut h).hold = true;
    click(&mut h, &before[1].0);
    assert_eq!(h.state().editor.project.name, "one");
    let greyed: Vec<(String, bool)> = before.into_iter().map(|(name, _)| (name, false)).collect();
    assert_eq!(buttons(&h), greyed, "the old rows stay, and wait");
    until(&mut h, |h| {
        let open = h.state().panels.versions.as_ref().unwrap();
        open.held.iter().any(|news| matches!(news, News::Rows(_)))
    });
    assert_eq!(buttons(&h), greyed);

    // The new rows come in between the press on Undo and its release. A frame is a quarter of a
    // second here, and a press of 0.8 s is no click any more: two frames between them at most.
    let places = undo_and_close(&h);
    let at = places[0].center();
    h.hover_at(at);
    settle(&mut h);
    h.drag_at(at);
    h.step();
    window(&mut h).hold = false;
    h.run_steps(2);
    let after = buttons(&h);
    assert_eq!(after.len(), 3, "what was open was kept: {after:?}");
    let can: Vec<bool> = after.iter().map(|(_, can)| *can).collect();
    assert_eq!(can, [true, true, false], "\"one\" is the show as it is now");
    assert_eq!(
        undo_and_close(&h),
        places,
        "nothing moved under the pointer"
    );
    h.drop_at(at);
    h.step();
    assert_eq!(h.state().editor.project.name, "three");
    assert!(h.query_all_by_label(UNDONE).count() > 0);
    assert_eq!(buttons(&h).len(), 3, "the rows stay while it is read again");
    until(&mut h, |h| buttons(h).iter().any(|(_, can)| *can));
    let can: Vec<bool> = buttons(&h).iter().map(|(_, can)| *can).collect();
    assert_eq!(
        can,
        [false, true, true],
        "\"three\" is the show as it is now"
    );
}
