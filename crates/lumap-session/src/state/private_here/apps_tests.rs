//! The list of apps as this computer keeps it: names and picks, and nothing anybody wrote.

use super::*;
use crate::this_computer::FILE_NAME;
use lumap_core::project::demo_project;
use std::path::Path;

fn editor(computer: &Path) -> Editor {
    let mut e = Editor::new(demo_project(), None);
    e.use_this_computer_in(computer);
    e.fixed_clock_secs = Some(20.0 * 3600.0);
    e
}

#[test]
fn an_app_joins_once_under_any_of_its_names_and_the_pick_is_kept() {
    let computer = tempfile::tempdir().unwrap();
    let mut e = editor(computer.path());
    assert!(e.notice_apps().is_empty());
    assert!(e.meet_notice_app("WhatsAppDesktop"));
    assert!(!e.meet_notice_app("WhatsApp"));
    assert!(!e.meet_notice_app("whatsapp beta"));
    assert!(!e.meet_notice_app("  "));
    let list = e.notice_apps();
    assert_eq!(list.len(), 1);
    assert_eq!(
        (list[0].name.as_str(), list[0].shows),
        ("WhatsAppDesktop", None)
    );

    assert!(e.choose_notice_app("whatsapp", Shows::Words));
    assert_eq!(e.notice_choice("WhatsApp"), Some(Shows::Words));
    // Another show on this computer, and lumap started again.
    let later = editor(computer.path());
    assert_eq!(later.notice_choice("WhatsAppDesktop"), Some(Shows::Words));
    // Another computer knows nothing of it.
    let other = tempfile::tempdir().unwrap();
    assert!(editor(other.path()).notice_apps().is_empty());
}

#[test]
fn a_pick_counts_and_is_kept_though_the_file_was_held_when_the_app_came() {
    let computer = tempfile::tempdir().unwrap();
    let mut e = editor(computer.path());
    let lock = computer.path().join(crate::this_computer::LOCK_FILE);
    let held = crate::folders::hold_lock(&lock).unwrap();
    assert!(e.meet_notice_app("Signal"));
    assert_eq!(e.notice_apps().len(), 1, "it is on the list all the same");
    drop(held);
    assert!(e.choose_notice_app("signal", Shows::Hidden));
    let text = std::fs::read_to_string(computer.path().join(FILE_NAME)).unwrap();
    assert!(text.contains("Signal") && text.contains("hidden"), "{text}");
}

#[test]
fn made_up_names_do_not_fill_the_list_or_push_out_a_pick() {
    let mut book = ThisComputer::default();
    join(&mut book, "signal", "Signal");
    book.notice_apps.get_mut("signal").unwrap().shows = Some(Shows::Hidden);
    for i in 0..(MOST_APPS + 20) {
        join(&mut book, &format!("script{i}"), "Script");
    }
    assert_eq!(book.notice_apps.len(), MOST_APPS);
    assert_eq!(book.notice_apps["signal"].shows, Some(Shows::Hidden));
    // The newest is always there to be picked for.
    let newest = format!("script{}", MOST_APPS + 19);
    assert!(book.notice_apps.contains_key(&newest));
}

#[test]
fn friends_leave_by_themselves_the_next_morning_and_a_restart_keeps_them() {
    let computer = tempfile::tempdir().unwrap();
    let mut e = editor(computer.path());
    assert_eq!(e.friends_until_words(), None);
    assert!(e.set_friends_here(true));
    assert!(!e.set_friends_here(true), "it is on already");
    let mut again = editor(computer.path());
    assert!(again.friends_here(), "lumap started again in the evening");
    // Ten hours from eight in the evening.
    again.fixed_clock_secs = Some(29.9 * 3600.0);
    assert!(again.friends_here());
    again.fixed_clock_secs = Some(30.1 * 3600.0);
    assert!(!again.friends_here());
    assert_eq!(again.friends_until_words(), None);

    // Turned on at four in the morning it lasts longer than until six.
    again.fixed_clock_secs = Some(4.0 * 3600.0);
    assert!(again.set_friends_here(false) || !again.friends_here());
    assert!(again.set_friends_here(true));
    again.fixed_clock_secs = Some(12.0 * 3600.0);
    assert!(again.friends_here());
}

#[test]
fn friends_stay_until_the_clock_says_six_the_night_it_goes_back() {
    let computer = tempfile::tempdir().unwrap();
    let mut e = editor(computer.path());
    assert!(e.set_friends_here(true));
    // The evening before counted an hour less than the night has.
    let until = e.here.book.friends_until.unwrap() - 3600;
    e.here.book.friends_until = Some(until);
    e.fixed_clock_secs = Some(29.5 * 3600.0);
    assert!(e.friends_here());
    assert_eq!(e.friends_until_words().as_deref(), Some("until 6:00"));
    e.fixed_clock_secs = Some(30.1 * 3600.0);
    assert!(!e.friends_here());
    // An evening later it is long over, whatever the hour.
    e.fixed_clock_secs = Some((24.0 + 29.5) * 3600.0);
    assert!(!e.friends_here());
}

#[test]
fn friends_stay_when_another_show_opens_though_it_could_not_be_written() {
    let computer = tempfile::tempdir().unwrap();
    let mut e = editor(computer.path());
    let lock = computer.path().join(crate::this_computer::LOCK_FILE);
    let held = crate::folders::hold_lock(&lock).unwrap();
    assert!(e.set_friends_here(true));
    assert!(e.friends_here());
    let mut next = editor(computer.path());
    assert!(!next.friends_here(), "the file does not say so");
    next.adopt_services(&mut e);
    assert!(next.friends_here());
    drop(held);
}
