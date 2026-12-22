//! A long Notifications list for somebody who does not scroll by hand: one ask from the
//! accessibility tree brings any app into view, and an app keeps its ids while the list is
//! filtered.

use super::*;
use crate::editor::state::notify::NoticeOrigin;
use eframe::egui::accesskit::NodeId;
use egui_kittest::kittest::NodeT;
use lumap_core::notice_manners::Shows;
use lumap_core::rules::Notification;

/// The Ambient workspace by day on a computer of its own, after sixty apps sent something.
fn sixty(computer: &std::path::Path) -> Harness<'static, LumapApp> {
    let mut e = Editor::new(demo_project(), None);
    e.use_this_computer_in(computer);
    e.fixed_clock_secs = Some(15.0 * 3600.0);
    let mut h = harness(e);
    workspace(&mut h, "Ambient");
    for i in 0..60 {
        let note = Notification::new(&format!("Program {i}"), "Sam", "See you there");
        let e = &mut h.state_mut().editor;
        let _ = e.receive_notice(
            NoticeOrigin::System,
            note,
            None,
            100.0 + 20.0 * f64::from(i),
        );
    }
    settle(&mut h);
    assert_eq!(h.state().editor.notice_apps().len(), 60);
    h
}

fn rect(h: &Harness<'static, LumapApp>, role: Role, label: &str) -> egui::Rect {
    h.get_by_role_and_label(role, label).rect()
}

fn id(h: &Harness<'static, LumapApp>, role: Role, label: &str) -> NodeId {
    let node = h.get_by_role_and_label(role, label);
    node.accesskit_node().locate().0
}

#[test]
fn one_ask_brings_any_of_sixty_apps_into_view() {
    let _settings = settings_guard();
    let computer = tempfile::tempdir().unwrap();
    let mut h = sixty(computer.path());
    // By name, "Program 9" is the last of them, "Program 0" the first, "Program 35" between.
    let last = rect(&h, Role::ComboBox, "Program 9");
    assert!(
        last.top() > 900.0,
        "below the window to begin with: {last:?}"
    );
    for app in ["Program 9", "Program 0", "Program 35"] {
        // Once, as a screen reader asks: the page and the list both have to move.
        h.get_by_role_and_label(Role::ComboBox, app).scroll_to_me();
        h.run_steps(6);
        let find = rect(&h, Role::TextInput, "Find an app");
        let row = rect(&h, Role::ComboBox, app);
        assert!(
            row.top() >= find.bottom() && row.bottom() <= find.bottom() + 300.0,
            "{app} at {row:?} is outside the list under {find:?}"
        );
        // A real pointer reaches it, so nothing is cut off or over it.
        h.get_by_role_and_label(Role::ComboBox, app).click();
        h.run_steps(6);
        h.get_by_label("Words").click();
        settle(&mut h);
        assert_eq!(h.state().editor.notice_choice(app), Some(Shows::Words));
    }
}

#[test]
fn an_app_keeps_its_ids_while_the_list_is_filtered() {
    let _settings = settings_guard();
    let computer = tempfile::tempdir().unwrap();
    let mut h = sixty(computer.path());
    // A safety alert source is a line of plain labels, whose ids egui would count from the top.
    let editor = &mut h.state_mut().editor;
    assert!(editor.set_safety_sources(&["Program 45".into()]));
    settle(&mut h);
    let alarm = id(&h, Role::Label, "Program 45");
    let other = id(&h, Role::ComboBox, "Program 46");

    let find = h.get_by_role_and_label(Role::TextInput, "Find an app");
    find.scroll_to_me();
    find.focus();
    settle(&mut h);
    let typed = |h: &mut Harness<'static, LumapApp>, text: &str| {
        h.get_by_role_and_label(Role::TextInput, "Find an app")
            .type_text(text);
        settle(h);
    };
    // Eleven are left, then one.
    typed(&mut h, "program 4");
    assert!(h.query_by_label("Program 35").is_none());
    assert_eq!(id(&h, Role::Label, "Program 45"), alarm);
    assert_eq!(id(&h, Role::ComboBox, "Program 46"), other);
    typed(&mut h, "5");
    assert!(h.query_by_label("Program 46").is_none());
    assert_eq!(id(&h, Role::Label, "Program 45"), alarm);
}
