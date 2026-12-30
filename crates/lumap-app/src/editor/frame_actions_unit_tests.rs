use super::*;
use crate::editor::panels::FakeDialogs;
use lumap_core::project::demo_project;

#[test]
fn pending_save_as_reply_keeps_work_on_cancel_and_finishes_on_save() {
    let _settings = crate::editor::ui_tests::settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join("saved.lumap.toml");
    let mut app = crate::editor::ui_tests::app(Editor::new(demo_project(), None));
    app.editor.dirty = true;
    app.editor.pending = Some(Pending::New);
    app.panels.leave_home_after_pending = true;
    assert!(!app.editor.project.surfaces.is_empty());

    // Cancelling Save As leaves the pending action intact.
    app.save_as_reply(None, true);
    assert!(app.editor.dirty);
    assert_eq!(app.editor.pending, Some(Pending::New));
    assert!(app.panels.leave_home_after_pending);
    assert!(!dest.exists());

    // Answering Save As saves the show and then completes the pending action.
    app.save_as_reply(Some(dest.clone()), true);
    assert!(dest.exists());
    assert_eq!(app.editor.pending, None);
    assert!(!app.panels.leave_home_after_pending);
    assert!(app.editor.project.surfaces.is_empty());
    assert!(!app.panels.home);
}

#[test]
fn pending_save_choice_runs_save_as_when_untitled() {
    let _settings = crate::editor::ui_tests::settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join("untitled-saved.lumap.toml");
    let ctx = egui::Context::default();

    // Cancelled dialog keeps the prompt and unsaved work.
    let mut app = crate::editor::ui_tests::app(Editor::new(demo_project(), None));
    app.editor.dirty = true;
    app.editor.pending = Some(Pending::New);
    app.panels.dialogs = Box::new(FakeDialogs::default());
    app.run_actions(
        panels::Actions {
            resolve_pending: Some(panels::PendingChoice::Save),
            ..panels::Actions::default()
        },
        &ctx,
    );
    assert!(app.editor.dirty);
    assert_eq!(app.editor.pending, Some(Pending::New));

    // Answering dialog saves the file and carries out Pending::New.
    app.panels.dialogs = Box::new(FakeDialogs {
        save: Some(dest.clone()),
        ..FakeDialogs::default()
    });
    app.run_actions(
        panels::Actions {
            resolve_pending: Some(panels::PendingChoice::Save),
            ..panels::Actions::default()
        },
        &ctx,
    );
    assert!(dest.exists());
    assert_eq!(app.editor.pending, None);
    assert!(app.editor.project.surfaces.is_empty());
}
