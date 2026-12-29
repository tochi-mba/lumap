//! Settings ▸ Start with Windows through the real UI, against a start-up list kept in memory:
//! no test reads or writes the machine's own.

#![allow(clippy::unwrap_used)]

use super::*;
use crate::editor::startup::{FakeList, StartUp};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Runs frames until the list has answered, for up to five seconds: it answers on a thread.
fn answered(h: &mut Harness<'static, LumapApp>) {
    let until = Instant::now() + Duration::from_secs(5);
    loop {
        h.run_steps(1);
        if !h.state().panels.start_up.busy {
            break;
        }
        assert!(Instant::now() < until, "the start-up list never answered");
        std::thread::sleep(Duration::from_millis(5));
    }
    settle(h);
}

#[test]
fn ticking_start_with_windows_puts_this_show_on_the_list_and_unticking_takes_it_off() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("lounge.lumap.toml");
    demo_project().save(&path).unwrap();
    let list = Arc::new(FakeList::default());
    let mut h = harness(Editor::open(&path).unwrap());
    h.state_mut().start_up = StartUp::new(list.clone());
    menu(&mut h, "Menu", "Settings…");
    answered(&mut h);
    let label = "Keep the room running (start with Windows)";
    click(&mut h, label);
    answered(&mut h);
    let command = list.command.lock().unwrap().clone().unwrap();
    assert!(command.contains(&path.display().to_string()), "{command}");
    assert!(
        command.contains(" show ") && command.contains("--start-up"),
        "{command}"
    );
    assert!(h.state().panels.start_up.this_show);

    // Turning Keep the room running on for the first time opens the one-shot sleep-hours prompt.
    if h.query_by_label(crate::editor::panels::sleep_hours::LATER)
        .is_some()
    {
        click(&mut h, crate::editor::panels::sleep_hours::LATER);
    }

    click(&mut h, label);
    answered(&mut h);
    assert_eq!(*list.command.lock().unwrap(), None);
    assert!(!h.state().panels.start_up.this_show);
}

#[test]
fn an_unsaved_show_cannot_be_started_and_says_why() {
    let list = Arc::new(FakeList::default());
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().start_up = StartUp::new(list.clone());
    menu(&mut h, "Menu", "Settings…");
    answered(&mut h);
    assert!(h.query_by_label_contains("Save the show first").is_some());
    assert!(!h.state().panels.start_up.saved);
    assert_eq!(*list.command.lock().unwrap(), None);
}
