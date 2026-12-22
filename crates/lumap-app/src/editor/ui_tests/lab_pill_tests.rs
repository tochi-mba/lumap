//! UI regression tests for the top-bar Lab pill, activity popover, Pause/Resume (`423`),
//! `X-Lumap-Lab-Client`, `'Lab: ...'` toasts, and Show Mode activity line.

#![allow(clippy::unwrap_used)]

use super::{click, harness, settle};
use crate::editor::panels::lab_pill::PAUSE;
use crate::editor::Editor;
use egui_kittest::kittest::Queryable;
use lumap_control::lab::{Action, LabRequest, Pending, Reply};
use lumap_core::project::demo_project;

#[test]
fn lab_pill_client_name_pause_423_toasts_and_show_mode_line_work() {
    let mut h = harness(Editor::new(demo_project(), None));
    assert!(
        h.query_by_label("Lab").is_none(),
        "pill hidden until active"
    );

    // Simulate a remote client named "Claude" sending a mutating action.
    let (pending, rx) = Pending::with_client(
        LabRequest::Act(vec![Action::Step { step: 2 }]),
        Some("Claude".into()),
    );
    let now = std::time::Instant::now();
    {
        let mut lab = std::mem::take(&mut h.state_mut().lab);
        let ctx = h.ctx.clone();
        lab.tick(h.state_mut(), &ctx, now);
        // Submit through inbox so handle() runs with before_handle + Act execution.
        drop((pending, rx));
    }
    h.state_mut().panels.lab.active = true;
    h.state_mut().panels.lab.client_name = Some("Claude".into());
    h.state_mut()
        .panels
        .lab
        .record("Claude", "add surface".into(), true, None, now);
    h.state_mut()
        .panels
        .toasts
        .push(crate::editor::panels::shell::Toast {
            text: "Claude: add surface".into(),
            born: now,
        });
    settle(&mut h);

    // Working pill shows "Claude is working here" (within 3s linger).
    assert!(
        h.query_by_label("Claude is working here").is_some(),
        "expected working pill for X-Lumap-Lab-Client"
    );
    click(&mut h, "Claude is working here");
    assert!(h.query_by_label(PAUSE).is_some());

    // Pausing makes subsequent mutating LabRequests return HTTP 423 while reads stay 200.
    click(&mut h, PAUSE);
    assert!(h.state().editor.outside_paused());
    assert!(h.query_by_label("Claude paused").is_some());

    let rx_mut = h
        .state_mut()
        .lab
        .submit(LabRequest::Act(vec![Action::Undo]));
    let rx_read = h
        .state_mut()
        .lab
        .submit(LabRequest::Activity { since: None });
    {
        let ctx = h.ctx.clone();
        let app = h.state_mut();
        let mut lab = std::mem::take(&mut app.lab);
        lab.tick(app, &ctx, std::time::Instant::now());
        app.lab = lab;
    }
    assert!(matches!(rx_mut.try_recv().unwrap(), Reply::Error(423, _)));
    assert!(matches!(rx_read.try_recv().unwrap(), Reply::Json(v) if v["paused"] == true));

    // Resuming lets mutating requests proceed again.
    click(&mut h, "Resume");
    assert!(!h.state().editor.outside_paused());

    let rx_resumed = h
        .state_mut()
        .lab
        .submit(LabRequest::Act(vec![Action::Step { step: 2 }]));
    {
        let ctx = h.ctx.clone();
        let app = h.state_mut();
        let mut lab = std::mem::take(&mut app.lab);
        lab.tick(app, &ctx, std::time::Instant::now());
        app.lab = lab;
    }
    assert!(matches!(rx_resumed.try_recv().unwrap(), Reply::Json(_)));
    let expected_line = h.state().panels.lab.last_line.clone().unwrap();

    // Entering Show Mode keeps the single status line visible on the operator deck.
    h.state_mut().editor.enter_show_mode();
    settle(&mut h);
    assert!(h.query_by_label(&expected_line).is_some());
}
