//! Regression tests for Batch 3 lab UX & room-light features:
//! - Floating lab progress card (`"Stop"`) and Camera hold / busy pills (`"Let it go"` / `"Release"`).
//! - Presenter navigation, AccessKit focus, and Show Mode suppression.
//! - Person-comes-first busy waiting, 2 s no-steal guard, AccessKit `Click`, and `Pace`.
//! - Lab-check GUI parity controls and `"Adapt to room light"`.

#![allow(clippy::unwrap_used, clippy::too_many_lines)]

use super::{click, config_dir, design_library, design_surfaces, harness, settle, workspace};
use crate::editor::panels::shell::Workspace;
use crate::editor::scan::ScanData;
use crate::editor::{Editor, Selection};
use eframe::egui::Event;
use egui_kittest::kittest::Queryable;
use lumap_control::lab::{Action, LabRequest, Pace, Reply, UiEvent};
use lumap_core::project::demo_project;
use lumap_vision::correspondence::Correspondence;
use lumap_vision::graycode::ScanStats;
use lumap_vision::{Gray, Rgba};
use std::sync::mpsc::TryRecvError;
use std::time::{Duration, Instant};

fn tick_lab(h: &mut egui_kittest::Harness<'static, crate::editor::LumapApp>) {
    let ctx = h.ctx.clone();
    let app = h.state_mut();
    let mut lab = std::mem::take(&mut app.lab);
    lab.tick(app, &ctx, Instant::now());
    app.lab = lab;
}

fn synthetic_scan(projector: &str) -> ScanData {
    let (cw, ch, pw, ph) = (64_u32, 36_u32, 1920_u32, 1080_u32);
    let n = (cw * ch) as usize;
    let mut proj = Vec::with_capacity(n);
    for y in 0..ch {
        for x in 0..cw {
            proj.push([
                (f32::from(x as u16) + 0.5) * (pw as f32 / cw as f32),
                (f32::from(y as u16) + 0.5) * (ph as f32 / ch as f32),
            ]);
        }
    }
    let corr = Correspondence {
        cam_w: cw,
        cam_h: ch,
        proj_w: pw,
        proj_h: ph,
        proj,
        confidence: vec![200; n],
        band: Vec::new(),
    };
    let white = Gray {
        width: cw,
        height: ch,
        data: vec![210; n],
    };
    let black = Gray {
        width: cw,
        height: ch,
        data: vec![20; n],
    };
    let mut color = Rgba::new(cw, ch);
    for y in 0..ch {
        for x in 0..cw {
            color.set(x, y, [180, 180, 180, 255]);
        }
    }
    ScanData::build(
        projector,
        config_dir().join(format!("scan-{projector}")),
        "Test camera",
        corr,
        white,
        black,
        &color,
        &ScanStats {
            valid_fraction: 1.0,
            mean_contrast: 190.0,
            bits_x: 11,
            bits_y: 11,
        },
    )
}

#[test]
fn lab_progress_card_stop_and_camera_hold_busy_pills_work() {
    let mut h = harness(Editor::new(demo_project(), None));
    let scan = synthetic_scan("left");
    h.state_mut().editor.scans.put(scan);
    if !h.state().editor.open_outputs.iter().any(|o| o == "left") {
        h.state_mut().editor.open_outputs.push("left".into());
    }
    // Clear person_at from harness setup so the request starts immediately.
    h.state_mut().lab.plugin_handle().lock().unwrap().person_at = None;

    let rx = h.state_mut().lab.submit(LabRequest::Closeup {
        projector: "left".into(),
        area: [10, 10, 100, 100],
        levels: Some((220, 20)),
        finest: None,
        slow: false,
    });
    settle(&mut h);

    assert!(h.state().panels.lab.progress.is_some());
    assert!(h.query_by_label("Stop").is_some());

    click(&mut h, "Stop");
    settle(&mut h);

    match rx.try_recv().unwrap() {
        Reply::Error(409, msg) => assert!(
            msg.contains("Stopped at the editor"),
            "unexpected stop message: {msg}"
        ),
        other => panic!("expected 409 stop reply, got {other:?}"),
    }
    assert!(h.state().editor.scan_pattern.is_none());

    // Camera hold pill & release button.
    h.state_mut().live.camera_hold = Some(Instant::now() + Duration::from_mins(20));
    settle(&mut h);
    assert!(h.query_by_label("Let it go").is_some());
    click(&mut h, "Let it go");
    assert!(h.state().live.camera_hold.is_none());

    // Camera busy pill & release button.
    h.state_mut().live.camera_busy = true;
    settle(&mut h);
    assert!(h.query_by_label("Camera busy").is_some());
    assert!(h.query_by_label("Release").is_some());
    click(&mut h, "Release");
    assert!(!h.state().live.camera_busy);
}

#[test]
fn presenter_navigates_in_editor_and_stays_silent_in_show_mode() {
    let mut h = harness(Editor::new(demo_project(), None));
    workspace(&mut h, "Rig");
    assert_eq!(h.state().panels.workspace, Workspace::Rig);
    h.state_mut().lab.plugin_handle().lock().unwrap().person_at = None;

    let rx = h
        .state_mut()
        .lab
        .submit(LabRequest::Act(vec![Action::Param {
            address: "/surface/wall-left/opacity".into(),
            value: serde_json::json!(0.5),
        }]));
    tick_lab(&mut h);
    assert!(matches!(rx.try_recv().unwrap(), Reply::Json(_)));
    assert_eq!(h.state().panels.workspace, Workspace::Design);
    assert_eq!(
        h.state().editor.selection,
        Selection::Surface {
            id: "wall-left".into(),
            mask: None,
        }
    );
    assert!(h.state().panels.lab.presenter.busy());

    // Enter Show Mode: presenter must remain inactive on subsequent lab edits.
    h.state_mut().editor.enter_show_mode();
    h.state_mut().panels.lab.presenter = crate::editor::lab::presenter::PresenterState::default();
    h.state_mut().lab.plugin_handle().lock().unwrap().person_at = None;
    settle(&mut h);

    let rx_show = h
        .state_mut()
        .lab
        .submit(LabRequest::Act(vec![Action::Param {
            address: "/surface/wall-left/opacity".into(),
            value: serde_json::json!(0.8),
        }]));
    tick_lab(&mut h);
    assert!(matches!(rx_show.try_recv().unwrap(), Reply::Json(_)));
    assert!(!h.state().panels.lab.presenter.busy());
}

#[test]
fn person_comes_first_busy_guard_no_steal_pace_and_accesskit_click() {
    let mut h = harness(Editor::new(demo_project(), None));
    let plugin = h.state().lab.plugin_handle();
    h.state_mut().lab.core.busy_timeout = Duration::from_millis(40);
    plugin.lock().unwrap().pointer_down = true;

    let rx_mut = h
        .state_mut()
        .lab
        .submit(LabRequest::Act(vec![Action::Step { step: 3 }]));
    let rx_read = h.state_mut().lab.submit(LabRequest::State);
    tick_lab(&mut h);

    // Reads never wait for the pointer; mutations wait until pointer is released.
    assert!(matches!(rx_read.try_recv().unwrap(), Reply::Json(_)));
    assert!(matches!(rx_mut.try_recv(), Err(TryRecvError::Empty)));

    plugin.lock().unwrap().pointer_down = false;
    tick_lab(&mut h);
    tick_lab(&mut h);
    assert!(matches!(rx_mut.try_recv().unwrap(), Reply::Json(_)));

    // Holding pointer beyond busy_timeout returns HTTP 409.
    plugin.lock().unwrap().pointer_down = true;
    let rx_timeout = h
        .state_mut()
        .lab
        .submit(LabRequest::Act(vec![Action::Undo]));
    tick_lab(&mut h);
    assert!(matches!(rx_timeout.try_recv(), Err(TryRecvError::Empty)));
    std::thread::sleep(Duration::from_millis(55));
    tick_lab(&mut h);
    assert!(matches!(
        rx_timeout.try_recv().unwrap(),
        Reply::Error(409, _)
    ));
    plugin.lock().unwrap().pointer_down = false;

    // Recent person input (< 2 s) blocks presenter workspace/selection stealing.
    h.state_mut().panels.workspace = Workspace::Rig;
    plugin.lock().unwrap().person_at = Some(Instant::now());
    let rx_nosteal = h
        .state_mut()
        .lab
        .submit(LabRequest::Act(vec![Action::Param {
            address: "/surface/wall-left/opacity".into(),
            value: serde_json::json!(0.4),
        }]));
    tick_lab(&mut h);
    assert!(matches!(rx_nosteal.try_recv().unwrap(), Reply::Json(_)));
    assert_eq!(h.state().panels.workspace, Workspace::Rig);

    // Pace switches to Watch.
    plugin.lock().unwrap().person_at = None;
    let rx_pace = h
        .state_mut()
        .lab
        .submit(LabRequest::Act(vec![Action::Pace { pace: Pace::Watch }]));
    tick_lab(&mut h);
    assert!(matches!(rx_pace.try_recv().unwrap(), Reply::Json(_)));
    assert_eq!(h.state().panels.lab.pace, Pace::Watch);

    // Reset back to Instant so other lab actions finish immediately.
    let rx_inst = h.state_mut().lab.submit(LabRequest::Act(vec![Action::Pace {
        pace: Pace::Instant,
    }]));
    tick_lab(&mut h);
    assert!(matches!(rx_inst.try_recv().unwrap(), Reply::Json(_)));

    // AccessKit node_id triggers zero-pointer ScrollIntoView + Click without PointerMoved.
    let _ = h.state_mut().lab.submit(LabRequest::UiTree);
    settle(&mut h);
    plugin.lock().unwrap().person_at = None;
    let node_widget = plugin
        .lock()
        .unwrap()
        .tree
        .iter()
        .find(|w| !w.label.is_empty() && w.node_id.is_some())
        .cloned()
        .unwrap();
    plugin.lock().unwrap().queue.clear();
    let rx_click = h
        .state_mut()
        .lab
        .submit(LabRequest::UiInput(UiEvent::Click {
            label: node_widget.label,
            nth: None,
        }));
    // Tick once via lab core only so the plugin queue is populated before the next frame consumes it.
    tick_lab(&mut h);
    {
        let guard = plugin.lock().unwrap();
        let queued = guard.queue.front().unwrap();
        assert!(queued
            .iter()
            .any(|ev| matches!(ev, Event::AccessKitActionRequest(_))));
        assert!(!queued.iter().any(|ev| matches!(ev, Event::PointerMoved(_))));
    }
    settle(&mut h);
    assert!(matches!(rx_click.try_recv().unwrap(), Reply::Json(_)));
}

#[test]
fn lab_check_buttons_and_adapt_to_room_light_controls_exist() {
    let mut h = harness(Editor::new(demo_project(), None));
    let scan = synthetic_scan("left");
    h.state_mut().editor.project.outputs[0].scan = Some(scan.folder.to_string_lossy().into());
    h.state_mut().editor.scans.put(scan);

    // Rig -> left projector checks & camera controls.
    workspace(&mut h, "Rig");
    click(&mut h, "left");
    // Few people need the last two: they are folded away.
    click(&mut h, crate::editor::panels::steps::camera::MORE);
    for label in [
        "Did it move?",
        "Scan this projector",
        "Test pattern",
        "Keep the camera open",
        "Camera busy",
    ] {
        assert!(
            h.query_by_label(label).is_some(),
            "missing Setup control `{label}`"
        );
    }
    click(&mut h, "Menu");
    assert!(
        h.query_by_label("New show, keep the projectors").is_some(),
        "missing Menu item `New show, keep the projectors`"
    );
    click(&mut h, "Menu");

    // Design Surfaces -> scanned surface lab-check controls.
    design_surfaces(&mut h);
    click(&mut h, "wall-left");
    click(&mut h, "Transform");
    for label in ["Look closer", "Slowly, for daylight", "Check alignment"] {
        assert!(
            h.query_by_label(label).is_some(),
            "missing Map control `{label}`"
        );
    }

    // Design Library -> `+ Add` menu exposes `Clock`.
    design_library(&mut h);
    click(&mut h, "+ Add");
    assert!(
        h.query_by_label("Clock").is_some(),
        "missing Content control `Clock` inside `+ Add`"
    );
    h.key_press(egui::Key::Escape);
    settle(&mut h);

    // Ambient -> controls & Adapt to room light.
    workspace(&mut h, "Ambient");
    for label in [
        "Keep the scene off",
        "Preview an hour",
        "Adapt to room light",
    ] {
        assert!(
            h.query_by_label(label).is_some(),
            "missing Ambient control `{label}`"
        );
    }
    assert!(!h.state().editor.project.ambient.adapt_to_room_light);
    click(&mut h, "Adapt to room light");
    assert!(h.state().editor.project.ambient.adapt_to_room_light);

    click(&mut h, "Add to ambient");
    assert!(
        h.query_by_label("Clear ambient").is_some(),
        "missing `Clear ambient` button after adding ambient piece"
    );
}

#[test]
fn closeup_decoding_runs_off_frame_and_rejects_second_closeup() {
    let mut h = harness(Editor::new(demo_project(), None));
    let scan = synthetic_scan("left");
    h.state_mut().editor.scans.put(synthetic_scan("left"));
    if !h.state().editor.open_outputs.iter().any(|o| o == "left") {
        h.state_mut().editor.open_outputs.push("left".into());
    }
    h.state_mut().lab.plugin_handle().lock().unwrap().person_at = None;

    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    let reply_rx = h.state_mut().lab.push_closeup_decoding_for_test("left", rx);

    // While background decode has not replied, frames tick without blocking and no reply arrives.
    tick_lab(&mut h);
    assert!(matches!(reply_rx.try_recv(), Err(TryRecvError::Empty)));
    assert_eq!(
        h.state()
            .panels
            .lab
            .progress
            .as_ref()
            .map(|p| p.step_label.as_str()),
        Some("reading close-up...")
    );

    // A second close-up request while decoding is refused with HTTP 409.
    let second_rx = h.state_mut().lab.submit(LabRequest::Closeup {
        projector: "left".into(),
        area: [10, 10, 100, 100],
        levels: Some((220, 20)),
        finest: None,
        slow: false,
    });
    tick_lab(&mut h);
    assert!(matches!(second_rx.try_recv(), Ok(Reply::Error(409, _))));
    assert!(matches!(reply_rx.try_recv(), Err(TryRecvError::Empty)));

    // Completing background decode resolves Wait::Closeup with its JSON result.
    let payload = serde_json::json!({ "ok": true, "read": 42 });
    tx.send(Ok((scan, payload.clone()))).unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        tick_lab(&mut h);
        match reply_rx.try_recv() {
            Ok(Reply::Json(got)) => {
                assert_eq!(got, payload);
                break;
            }
            Ok(other) => panic!("expected JSON reply, got {other:?}"),
            Err(TryRecvError::Empty) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(5));
            }
            Err(e) => panic!("close-up reply did not arrive: {e:?}"),
        }
    }
}
