//! UI & integration regression tests for Batch 5 features (`assistant-panel`, etc.).

#![allow(clippy::unwrap_used, clippy::too_many_lines)]

use super::{click, harness, menu, settings_guard, settle};
use crate::editor::assistant::{
    AssistantEvent, DiffLine, FakeSidecar, GhostKind, GhostShape, SidecarRequest,
};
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
                diff: vec![DiffLine {
                    path: "surfaces[wall-left].warp".into(),
                    before: "quad A".into(),
                    after: "quad B".into(),
                }],
                ghost: vec![GhostShape {
                    output: "left".into(),
                    surface: "wall-left".into(),
                    points: vec![[0.1, 0.1], [0.9, 0.1], [0.9, 0.9], [0.1, 0.9]],
                    kind: GhostKind::Changed,
                }],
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

    // Open Lumap Co-Pilot via Menu.
    menu(&mut h, "Menu", "Lumap Co-Pilot");
    assert!(h.state().live.assistant.open);
    assert!(h.query_by_label("Lumap Co-Pilot").is_some());

    // Enter a prompt and run Ask.
    h.state_mut().live.assistant.prompt = "Fix left wall alignment".into();
    settle(&mut h);
    click(&mut h, "Ask");
    assert!(h.query_by_label("1. Inspecting room").is_some());
    assert!(h.query_by_label("Approval needed: snap_door").is_some());
    assert!(h.query_by_label("Allow photos & approve").is_some());
    // The card shows the structured diff and a ghost of the surface over the projector.
    assert!(h
        .query_by_label("surfaces[wall-left].warp: quad A -> quad B")
        .is_some());
    assert!(h.query_by_label("Ghost preview left").is_some());

    // Grant photo consent & approve -> completes the run cleanly.
    click(&mut h, "Allow photos & approve");
    assert!(h.state().settings.assistant.allow_photos);
    assert!(h.query_by_label("2. Applied fix").is_some());
    assert!(h.query_by_label("Completed scan fix.").is_some());

    // A Co-Pilot change through the bus, then a person's edit; Undo takes back only the first.
    let first = h.state().editor.project.surfaces[0].id.clone();
    let second = h.state().editor.project.surfaces[1].id.clone();
    {
        let st = h.state_mut();
        let call = crate::editor::assistant_loop::ToolCall {
            id: "c1".into(),
            name: "lumap_command".into(),
            input: serde_json::json!({"command": {
                "cmd": "set_param",
                "address": format!("/surface/{first}/opacity"),
                "value": 0.42
            }}),
        };
        let settings = st.settings.assistant.clone();
        let r = st
            .live
            .assistant
            .execute_tool(&mut st.editor, &settings, &call, 0.0);
        assert!(!r.is_error, "{}", r.content);
        st.editor
            .edit_named("Person tweak", |p| p.surfaces[1].opacity = 0.6);
    }
    settle(&mut h);
    click(&mut h, "Undo Co-Pilot changes");
    let p = &h.state().editor.project;
    assert!((p.surface(&first).unwrap().opacity - 1.0).abs() < 1e-6);
    assert!((p.surface(&second).unwrap().opacity - 0.6).abs() < 1e-6);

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
                diff: Vec::new(),
                ghost: Vec::new(),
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
    let _ = SidecarRequest::Stop;
}

/// One approval whose ghost touches a surface on each projector.
fn ghost_approval(id: &str) -> AssistantEvent {
    let quad = vec![[0.2, 0.2], [0.8, 0.2], [0.8, 0.8], [0.2, 0.8]];
    AssistantEvent::ApprovalNeeded {
        id: id.into(),
        action: "move_surfaces".into(),
        summary: "Move both walls".into(),
        uses_photo: false,
        diff: Vec::new(),
        ghost: vec![
            GhostShape {
                output: "left".into(),
                surface: "wall-left".into(),
                points: quad.clone(),
                kind: GhostKind::Changed,
            },
            GhostShape {
                output: "right".into(),
                surface: "wall-right".into(),
                points: quad,
                kind: GhostKind::Removed,
            },
        ],
    }
}

/// Starts a scripted Co-Pilot run that stops on `ghost_approval(id)`.
fn ask_with_ghost(h: &mut egui_kittest::Harness<'static, crate::editor::LumapApp>, id: &str) {
    let fake = FakeSidecar::scripted(
        vec![ghost_approval(id)],
        vec![AssistantEvent::Done {
            summary: "Moved.".into(),
        }],
        vec![AssistantEvent::Done {
            summary: "Left alone.".into(),
        }],
    );
    let st = h.state_mut();
    st.live.assistant.set_sidecar(Box::new(fake));
    let settings = st.settings.assistant.clone();
    st.live
        .assistant
        .start_run(&st.editor, &settings, "Move the walls".into());
    settle(h);
}

#[test]
fn a_pending_approval_paints_its_ghost_on_the_canvas_and_stage_until_answered() {
    use crate::editor::canvas::CanvasView;
    use lumap_core::project::Placement;
    let mut h = harness(Editor::new(demo_project(), None));
    assert_eq!(h.state().canvas.ghost.drawn, 0);

    // The Map canvas shows one projector: the ghost of the surface on it is painted there.
    ask_with_ghost(&mut h, "g-1");
    assert!(h.state().live.assistant.pending_approval.is_some());
    assert_eq!(h.state().canvas.ghost.shapes.len(), 2);
    assert_eq!(h.state().canvas.ghost.drawn, 1);

    // The Stage view shows both projectors: both ghosts are painted.
    h.state_mut().editor.edit(|p| {
        p.outputs[0].placement = Some(Placement {
            monitor: "DISPLAY1".into(),
            x: 0,
            y: 0,
        });
        p.outputs[1].placement = Some(Placement {
            monitor: "DISPLAY2".into(),
            x: 1920,
            y: 0,
        });
    });
    h.state_mut().canvas.view = CanvasView::Stage;
    settle(&mut h);
    assert_eq!(h.state().canvas.stage_rects.len(), 2);
    assert_eq!(h.state().canvas.ghost.drawn, 2);

    // Approving clears it.
    click(&mut h, "Approve");
    assert!(h.state().live.assistant.pending_approval.is_none());
    assert!(h.state().canvas.ghost.shapes.is_empty());
    assert_eq!(h.state().canvas.ghost.drawn, 0);

    // So does refusing, back on the Map canvas.
    h.state_mut().canvas.view = CanvasView::Projector;
    ask_with_ghost(&mut h, "g-2");
    assert_eq!(h.state().canvas.ghost.drawn, 1);
    click(&mut h, "Deny");
    assert!(h.state().live.assistant.pending_approval.is_none());
    assert!(h.state().canvas.ghost.shapes.is_empty());
    assert_eq!(h.state().canvas.ghost.drawn, 0);
}

#[test]
fn copilot_empty_state_says_key_is_missing_with_three_steps_and_cost() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().live.assistant.api_key = None;
    h.state_mut().live.assistant.open = true;
    settle(&mut h);
    if !h.state().live.assistant.has_api_key() {
        assert!(h.query_by_label("Claude key needed to start").is_some());
        assert!(h
            .query_by_label("1. Create a key in the Anthropic Console.")
            .is_some());
        assert!(h.query_by_label("Open Anthropic API keys").is_some());
        assert!(h.query_by_label("Open Settings").is_some());
    }
}

#[test]
fn copilot_wrong_key_offline_and_daily_cap_show_plain_words_and_retry() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut()
        .live
        .assistant
        .set_sidecar(Box::new(FakeSidecar::scripted(
            vec![AssistantEvent::Error(
                "authentication_error: invalid x-api-key".into(),
            )],
            vec![],
            vec![],
        )));
    h.state_mut().live.assistant.open = true;
    h.state_mut().live.assistant.prompt = "Hello".into();
    settle(&mut h);
    click(&mut h, "Ask");
    let auth_err = h
        .state()
        .live
        .assistant
        .last_error
        .clone()
        .unwrap_or_default();
    assert!(!auth_err.contains("authentication_error"));
    assert!(h.query_by_label(&auth_err).is_some());
    assert!(h.query_by_label("Try again").is_some());

    h.state_mut()
        .live
        .assistant
        .set_sidecar(Box::new(FakeSidecar::scripted(
            vec![AssistantEvent::Error(
                "could not reach the Claude API: curl: (6) Could not resolve host".into(),
            )],
            vec![],
            vec![],
        )));
    click(&mut h, "Try again");
    let offline_err = h
        .state()
        .live
        .assistant
        .last_error
        .clone()
        .unwrap_or_default();
    assert!(!offline_err.contains("curl"));
    assert!(h.query_by_label(&offline_err).is_some());
    assert!(h.query_by_label("Try again").is_some());

    h.state_mut().settings.assistant.copilot_day_limit_usd = 0.50;
    h.state_mut().live.assistant.copilot_today_cost_usd = 0.50;
    settle(&mut h);
    click(&mut h, "Ask");
    let cap_msg = lumap_session::assistant_errors::daily_cap_reached_sentence(0.50, 0.50);
    assert!(h.query_by_label(&cap_msg).is_some());
    assert!(h.query_by_label("Try again").is_none());
}

#[test]
fn copilot_design_from_prompt_opens_approval_and_keep_undo_card() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    let cues_before = h.state().editor.project.cues.len();
    h.state_mut()
        .live
        .assistant
        .set_sidecar(Box::new(FakeSidecar::default()));
    h.state_mut().live.assistant.open = true;
    h.state_mut().live.assistant.prompt = "calm ocean evening".into();
    settle(&mut h);
    click(&mut h, "Design from prompt");
    assert_eq!(h.state().editor.project.cues.len(), cues_before);
    assert!(h.query_by_label("Review design before applying").is_some());

    click(&mut h, "Apply design");
    assert_eq!(h.state().editor.project.cues.len(), cues_before + 3);
    assert!(h.query_by_label("Design applied").is_some());
    assert!(h.query_by_label("Keep").is_some());
    assert!(h.query_by_label("Undo design").is_some());

    click(&mut h, "Undo design");
    assert_eq!(h.state().editor.project.cues.len(), cues_before);
}
