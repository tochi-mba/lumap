//! What each app may put on the wall, as somebody finds it: the list, its empty state, sixty
//! apps, the way to it from a banner, Friends are here, and the line that says what was missed.

use super::*;
use crate::editor::lab::plugin;
use crate::editor::state::notify::NoticeOrigin;
use lumap_core::notice_manners::Shows;
use lumap_core::project::{BannerLook, PictureFrame, SourceKind};
use lumap_core::rules::Notification;

/// The Ambient workspace by day on a computer of its own, with a banner in the show.
fn room(computer: &std::path::Path) -> Harness<'static, LumapApp> {
    let mut p = demo_project();
    p.sources[0].kind = SourceKind::Notifications {
        speed: 2.5,
        color: [1.0; 4],
        passes: 1,
        wide: 4.0,
        images: true,
        image_peak: 0.6,
        picture: PictureFrame::default(),
        banner: BannerLook::default(),
    };
    let mut e = Editor::new(p, None);
    e.use_this_computer_in(computer);
    e.fixed_clock_secs = Some(15.0 * 3600.0);
    let mut h = harness(e);
    workspace(&mut h, "Ambient");
    h
}

fn send(h: &mut Harness<'static, LumapApp>, app: &str, at: f64) {
    let note = Notification::new(app, "Sam", "See you there");
    let e = &mut h.state_mut().editor;
    let _ = e.receive_notice(NoticeOrigin::System, note, None, at);
    settle(h);
}

fn says(h: &Harness<'static, LumapApp>, words: &str) -> bool {
    h.query_all_by_label(words).next().is_some()
}

fn click_combo(h: &mut Harness<'static, LumapApp>, label: &str) {
    h.get_by_role_and_label(Role::ComboBox, label)
        .scroll_to_me();
    h.run_steps(20);
    h.get_by_role_and_label(Role::ComboBox, label)
        .scroll_to_me();
    h.run_steps(6);
    h.get_by_role_and_label(Role::ComboBox, label).click();
    settle(h);
}

#[test]
fn an_app_joins_the_list_and_is_picked_for_and_put_back() {
    let _settings = settings_guard();
    let computer = tempfile::tempdir().unwrap();
    let mut h = room(computer.path());
    assert!(says(&h, "No app has sent anything yet"));
    send(&mut h, "Chatter", 100.0);
    assert!(!says(&h, "No app has sent anything yet"));
    assert!(says(&h, "1 to pick for") && says(&h, "New"));
    assert!(h.state().editor.status.contains("Chatter is new here"));

    click_combo(&mut h, "Chatter");
    click(&mut h, "Words");
    assert_eq!(
        h.state().editor.notice_choice("Chatter"),
        Some(Shows::Words)
    );
    assert!(!says(&h, "New") && !says(&h, "1 to pick for"));
    click(&mut h, "Put back the choice for Chatter");
    assert_eq!(h.state().editor.notice_choice("Chatter"), None);
    assert!(says(&h, "New"));
}

#[test]
fn sixty_apps_are_found_by_name() {
    let _settings = settings_guard();
    let computer = tempfile::tempdir().unwrap();
    let mut h = room(computer.path());
    for i in 0..60 {
        send(&mut h, &format!("Program {i}"), 100.0 + 20.0 * f64::from(i));
    }
    assert_eq!(h.state().editor.notice_apps().len(), 60);
    let find = h.get_by_role_and_label(Role::TextInput, "Find an app");
    find.scroll_to_me();
    find.focus();
    settle(&mut h);
    h.get_by_role_and_label(Role::TextInput, "Find an app")
        .type_text("program 42");
    settle(&mut h);
    assert!(
        h.query_by_role_and_label(Role::ComboBox, "Program 42")
            .is_some()
            && h.query_by_role_and_label(Role::ComboBox, "Program 41")
                .is_none()
    );
    h.get_by_role_and_label(Role::TextInput, "Find an app")
        .type_text("x");
    settle(&mut h);
    assert!(says(&h, "No app on the list has that in its name."));
}

#[test]
fn friends_are_here_is_one_switch_that_says_until_when() {
    let _settings = settings_guard();
    let computer = tempfile::tempdir().unwrap();
    let mut h = room(computer.path());
    click(&mut h, "Friends are here");
    assert!(h.state().editor.friends_here());
    assert!(says(
        &h,
        "Only names on the wall, until 6:00. End it here or from a paired phone."
    ));
    click(&mut h, "Friends are here");
    assert!(!h.state().editor.friends_here());
}

#[test]
fn the_lab_may_say_friends_are_here_but_not_that_they_left() {
    let _settings = settings_guard();
    let computer = tempfile::tempdir().unwrap();
    let mut h = room(computer.path());
    let lab = std::sync::Arc::new(std::sync::Mutex::new(plugin::Shared::default()));
    h.ctx
        .add_plugin(plugin::LabPlugin::new(std::sync::Arc::clone(&lab)));
    let press = |h: &mut Harness<'static, LumapApp>| {
        h.get_by_label("Friends are here").scroll_to_me();
        h.run_steps(20);
        let at = h.get_by_label("Friends are here").rect().center();
        lab.lock().unwrap().queue.extend(plugin::click(at));
        h.run_steps(8);
    };
    press(&mut h);
    assert!(h.state().editor.friends_here());
    press(&mut h);
    assert!(h.state().editor.friends_here(), "only a person");
    assert!(plugin::was_refused(&h.ctx));
}

#[test]
fn a_banner_leads_to_the_list() {
    let _settings = settings_guard();
    let computer = tempfile::tempdir().unwrap();
    let mut h = room(computer.path());
    workspace(&mut h, "Design");
    let source = h.state().editor.project.sources[0].id.clone();
    h.state_mut().editor.selection = Selection::Source(source);
    settle(&mut h);
    click(&mut h, "What each app may show...");
    h.run_steps(20);
    assert!(says(&h, "No app has sent anything yet"), "the list is open");
    // It opened once: another workspace is not taken away again.
    workspace(&mut h, "Design");
    settle(&mut h);
    assert!(!says(&h, "No app has sent anything yet"));
}

#[test]
fn what_was_missed_is_a_line_until_it_is_read() {
    let _settings = settings_guard();
    let computer = tempfile::tempdir().unwrap();
    let mut h = room(computer.path());
    let line = "Not shown in full: 1 in the blackout.";
    h.state_mut().editor.project.blackout = true;
    send(&mut h, "Chatter", 100.0);
    assert!(!says(&h, line));
    h.state_mut().editor.project.blackout = false;
    settle(&mut h);
    assert!(says(&h, line));
    click(&mut h, "Got it");
    assert!(!says(&h, "Got it"));
    assert_eq!(h.state().editor.missed_notices_line(), None);
}
