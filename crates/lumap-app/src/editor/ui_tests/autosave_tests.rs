//! When lumap offers an autosave, and when there is none to offer.

use super::*;

/// Presses the window's own close button.
fn close_the_window(h: &mut Harness<'static, LumapApp>) {
    h.input_mut()
        .viewports
        .entry(egui::ViewportId::ROOT)
        .or_default()
        .events
        .push(egui::ViewportEvent::Close);
    h.step();
}

/// lumap started with no show named, its autosave due at once.
fn started(every: std::time::Duration) -> Harness<'static, LumapApp> {
    let mut h = harness(crate::editor::untitled_show());
    h.state_mut().editor.autosave = crate::autosave::Autosave::new(every);
    settle(&mut h);
    h
}

#[test]
fn opening_touching_nothing_and_closing_leaves_nothing_to_recover() {
    use lumap_core::params::ParamValue;
    use std::time::Duration;
    let _settings = settings_guard();
    let draft = config_dir().join("draft.lumap.toml.autosave");
    let _ = std::fs::remove_file(&draft);

    // Open, close, open: no file, no question.
    for _ in 0..2 {
        let mut h = started(Duration::ZERO);
        assert!(h.query_by_label("Recover autosave?").is_none());
        close_the_window(&mut h);
        assert!(h.state().editor.pending.is_none(), "nothing to save");
        assert!(!draft.exists());
    }

    // Edited and killed: the edit is offered at the next start.
    let mut h = started(Duration::ZERO);
    h.state_mut()
        .editor
        .set_param("/show/master", ParamValue::Number(0.4));
    settle(&mut h);
    assert!(draft.exists());
    drop(h);
    let mut h = started(Duration::from_hours(1));
    assert!(h.query_by_label("Recover autosave?").is_some());
    click(&mut h, "Recover");
    assert_eq!(h.state().editor.project.master, 0.4);
    assert!(draft.exists(), "still the only copy");

    // Closing asks about the recovered edit, and "without saving" means it.
    close_the_window(&mut h);
    settle(&mut h);
    click(&mut h, "Cancel");
    assert!(draft.exists());
    close_the_window(&mut h);
    settle(&mut h);
    click(&mut h, "Quit without saving");
    assert!(h.state().close_confirmed);
    assert!(!draft.exists());
    drop(h);

    // Discard at the start deletes the draft, so it is asked once and not at every start.
    demo_project().save(&draft).unwrap();
    let mut h = started(Duration::from_hours(1));
    click(&mut h, "Discard");
    assert!(!draft.exists());
    let h = started(Duration::from_hours(1));
    assert!(h.query_by_label("Recover autosave?").is_none());
}
