//! UI & integration regression tests for Batch 5 features (`assistant-panel`, etc.).

#![allow(clippy::unwrap_used, clippy::too_many_lines)]

use super::{click, harness, menu, settle, step};
use crate::editor::assistant::{AssistantEvent, FakeSidecar, SidecarRequest};
use crate::editor::Editor;
use eframe::egui::accesskit::Role;
use egui_kittest::kittest::Queryable;
use lumap_core::project::demo_project;

#[test]
fn assistant_panel_drives_approvals_stop_undo_and_show_mode_guard() {
    let mut h = harness(Editor::new(demo_project(), None));

    // Install scripted FakeSidecar that requests approval with a photo, then finishes.
    let fake = FakeSidecar::scripted(
        vec![
            AssistantEvent::Step {
                title: "Inspecting room".into(),
                detail: "Checking mapped surfaces".into(),
            },
            AssistantEvent::Cost {
                usd: 0.04,
                tokens: 820,
            },
            AssistantEvent::ApprovalNeeded {
                id: "req-1".into(),
                action: "snap_door".into(),
                summary: "Snap wall-left onto door frame".into(),
                uses_photo: true,
            },
        ],
        vec![
            AssistantEvent::Step {
                title: "Applied fix".into(),
                detail: "Snapped wall-left cleanly".into(),
            },
            AssistantEvent::Done {
                summary: "Completed scan fix.".into(),
            },
        ],
        vec![AssistantEvent::Error("User denied photo access.".into())],
    );
    h.state_mut().live.assistant.set_sidecar(Box::new(fake));

    // Open Assistant via Menu.
    menu(&mut h, "Menu", "Assistant");
    assert!(h.state().live.assistant.open);
    assert!(h.query_by_label("Assistant").is_some());

    // Enter a prompt and run Ask.
    h.state_mut().live.assistant.prompt = "Fix left wall alignment".into();
    settle(&mut h);
    click(&mut h, "Ask");
    assert!(h.query_by_label("1. Inspecting room").is_some());
    assert!(h.query_by_label("Approval needed: snap_door").is_some());
    assert!(h.query_by_label("Allow photos & approve").is_some());

    // Grant photo consent & approve -> completes the run cleanly.
    click(&mut h, "Allow photos & approve");
    assert!(h.state().settings.assistant.allow_photos);
    assert!(h.query_by_label("2. Applied fix").is_some());
    assert!(h.query_by_label("Completed scan fix.").is_some());

    // Simulate an edit recorded after assistant undo checkpoint, then Undo Claude's changes.
    h.state_mut().editor.edit_named("Claude tweak", |p| {
        p.surfaces[0].opacity = 0.42;
    });
    settle(&mut h);
    click(&mut h, "Undo Claude's changes");
    assert!((h.state().editor.project.surfaces[0].opacity - 1.0).abs() < 1e-6);

    // Test Stop button cleanly stops a running session and clears pending approvals.
    h.state_mut()
        .live
        .assistant
        .set_sidecar(Box::new(FakeSidecar::scripted(
            vec![AssistantEvent::ApprovalNeeded {
                id: "req-2".into(),
                action: "move_surface".into(),
                summary: "Move surface".into(),
                uses_photo: false,
            }],
            vec![],
            vec![],
        )));
    h.state_mut().live.assistant.prompt = "Inspect show".into();
    settle(&mut h);
    click(&mut h, "Ask");
    assert!(h.state().live.assistant.running);
    assert!(h.query_by_label("Approve").is_some());
    // While a live show is active, approval is refused read-only.
    h.state_mut().live.assistant.decide_approval(true, true);
    assert!(h
        .state()
        .live
        .assistant
        .last_error
        .as_deref()
        .is_some_and(|s| s.contains("read-only")));

    // Clicking Stop clears running state cleanly.
    click(&mut h, "Stop");
    assert!(!h.state().live.assistant.running);
    settle(&mut h);

    // Settings window exposes Assistant photo-sending consent & budget controls cleanly.
    menu(&mut h, "Menu", "Settings…");
    assert!(h
        .query_by_role_and_label(Role::CheckBox, "Enable assistant")
        .is_some());
    assert!(h
        .query_by_role_and_label(Role::CheckBox, "Allow sending room photos to Claude")
        .is_some());
    click(&mut h, "Close settings");
    let _ = step;
    let _ = SidecarRequest::Stop;
}
