//! Batched `/lab/act` runner and `/lab/camera/drift` check shared by [`super::LabCore`].

use super::super::LumapApp;
use super::{act, plugin, presenter, warm, Wait, CHECKING};
use eframe::egui;
use lumap_control::lab::{Action, Pace, Pending, Reply};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub(super) struct ActBatch {
    pub(super) pending: Pending,
    pub(super) rest: Vec<Action>,
    pub(super) resume: Instant,
    pub(super) done: Vec<serde_json::Value>,
    pub(super) announced: bool,
}

const WATCH_STEP: Duration = Duration::from_millis(800);
const SLOW_ANNOUNCE: Duration = Duration::from_millis(1200);

/// Advances a queued batch of `/lab/act` actions. Yields one frame whenever an action
/// transitions out of the Home screen before running any remaining actions (such as
/// `open_window`), and applies `presenter` + `watch`/`slow` pacing outside Show Mode.
#[allow(clippy::too_many_lines)]
pub(super) fn advance_act(
    app: &mut LumapApp,
    ctx: &egui::Context,
    plugin: &Arc<Mutex<plugin::Shared>>,
    batch: ActBatch,
    now: Instant,
    checking: bool,
) -> Option<Wait> {
    let ActBatch {
        pending,
        mut rest,
        resume,
        mut done,
        mut announced,
    } = batch;
    let waiting_on_step = act::waiting(app, &mut done);
    if waiting_on_step {
        if app.panels.lab.upcoming.is_some() {
            ctx.request_repaint_after(Duration::from_millis(50));
        }
        return Some(Wait::Act {
            pending,
            rest,
            resume,
            done,
            announced,
        });
    }
    if app.panels.lab.paused {
        stop_paused_batch(app, pending, &done, &rest, now);
        return None;
    }
    if now < resume {
        if app.panels.lab.upcoming.is_some() {
            ctx.request_repaint_after(Duration::from_millis(50));
        }
        return Some(Wait::Act {
            pending,
            rest,
            resume,
            done,
            announced,
        });
    }
    while let Some(next_ref) = rest.first() {
        if app.panels.lab.paused {
            stop_paused_batch(app, pending, &done, &rest, now);
            return None;
        }
        let live = app.editor.show_mode;
        let pace = app.panels.lab.pace;
        let has_place = presenter::place_for_action(next_ref, &app.editor.project).is_some();
        if !live && pace == Pace::Slow && has_place && !announced {
            let desc = super::activity::describe_action_text(next_ref);
            app.panels.lab.upcoming = Some(format!("Lab is about to: {desc}"));
            ctx.request_repaint_after(Duration::from_millis(50));
            return Some(Wait::Act {
                pending,
                rest,
                resume: now + SLOW_ANNOUNCE,
                done,
                announced: true,
            });
        }
        app.panels.lab.upcoming = None;
        announced = false;

        let action = rest.remove(0);
        if let Action::Wait { ms } = action {
            done.push(serde_json::json!({ "do": "wait", "ok": true }));
            return Some(Wait::Act {
                pending,
                rest,
                resume: now + Duration::from_millis(ms),
                done,
                announced: false,
            });
        }
        let wants_the_wall = match &action {
            Action::ShowPattern { .. } => Some("show_pattern"),
            Action::ScanControl { verb } if verb == "start" => Some("scan_control"),
            _ => None,
        };
        if let Some(name) = wants_the_wall.filter(|_| checking) {
            done.push(serde_json::json!({ "do": name, "ok": false, "error": CHECKING }));
            continue;
        }
        presenter::present(app, plugin, &action, now);
        let was_home = app.panels.home;
        done.push(act::run(app, ctx, &action, now));
        let pace_delay = if !live && has_place && pace != Pace::Instant {
            WATCH_STEP
        } else {
            Duration::ZERO
        };
        if act::waiting(app, &mut done)
            || (was_home && !app.panels.home && !rest.is_empty())
            || (!rest.is_empty() && !pace_delay.is_zero())
        {
            ctx.request_repaint();
            return Some(Wait::Act {
                pending,
                rest,
                resume: now + pace_delay,
                done,
                announced: false,
            });
        }
    }
    app.panels.lab.upcoming = None;
    pending.reply(Reply::Json(serde_json::json!({ "results": done })));
    None
}

/// Stops an in-flight `/lab/act` batch when paused at the editor and reports cleanly where it
/// stopped so no further step executes.
fn stop_paused_batch(
    app: &mut LumapApp,
    pending: Pending,
    done: &[serde_json::Value],
    rest: &[Action],
    now: Instant,
) {
    app.panels.lab.upcoming = None;
    let completed = done.len();
    let remaining = rest.len();
    let total = completed + remaining;
    let last_step = done
        .last()
        .and_then(|v| v.get("do").and_then(serde_json::Value::as_str))
        .map(|s| s.replace('_', " "));
    let next_step = rest.first().map(super::activity::describe_action_text);
    let msg = match (completed, &last_step, &next_step) {
        (0, _, Some(next)) => {
            format!("Paused at the editor before step 1 of {total} (next: {next}).")
        }
        (0, _, None) => "Paused at the editor.".to_string(),
        (_, Some(last), Some(next)) => format!(
            "Paused at the editor after step {completed} of {total} (last: {last}; next: {next})."
        ),
        (_, Some(last), None) => {
            format!("Paused at the editor after step {completed} of {total} (last: {last}).")
        }
        (_, None, Some(next)) => {
            format!("Paused at the editor after step {completed} of {total} (next: {next}).")
        }
        (_, None, None) => format!("Paused at the editor after step {completed} of {total}."),
    };
    let who = app.panels.lab.display_name().to_string();
    let _ = app
        .panels
        .lab
        .record(&who, "batch paused".into(), false, Some(msg.clone()), now);
    app.editor.status.clone_from(&msg);
    if completed == 0 {
        pending.reply(Reply::Error(423, msg));
    } else {
        pending.reply(Reply::Json(serde_json::json!({
            "paused": true,
            "error": msg,
            "stopped_after": completed,
            "total": total,
            "remaining": remaining,
            "last_step": last_step,
            "next_step": next_step,
            "results": done,
        })));
    }
}

/// `GET /lab/camera/drift`: waits for a few fresh pictures of the room, then compares the
/// newest with each scan's photo.
pub(super) fn drift(
    app: &mut LumapApp,
    pending: Pending,
    until: Instant,
    seen: Option<u64>,
    now: Instant,
) -> Option<Wait> {
    /// Fresh frames to let pass, so the picture is of the camera as it stands now.
    const FRESH: u64 = 3;
    let Some(device) = app.camera_device() else {
        pending.reply(Reply::Error(409, app.no_camera()));
        return None;
    };
    if app.editor.scans.ready().is_empty() {
        pending.reply(Reply::Error(409, "No projector has a scan.".into()));
        return None;
    }
    let stream = app.camera.ensure(&device, now);
    let picture = stream.as_ref().and_then(|s| s.latest());
    let warm = !warm::cold(picture.as_deref());
    let frames = stream.as_ref().map(|s| s.frames_seen());
    let seen = match (seen, frames) {
        (None, Some(f)) if warm => Some(f),
        (s, _) => s,
    };
    let ready = matches!((seen, frames), (Some(s), Some(f)) if f >= s + FRESH);
    if !ready {
        if now >= until {
            pending.reply(Reply::Error(503, warm::NO_PICTURE.into()));
            return None;
        }
        return Some(Wait::Drift {
            pending,
            until,
            seen,
        });
    }
    let frame = picture?;
    let scans = app.editor.scans.ready();
    let found = super::super::moved::compare(&scans, &frame);
    let left_out: Vec<&str> = scans
        .iter()
        .filter(|s| !found.iter().any(|f| f.projector == s.projector))
        .map(|s| s.projector.as_str())
        .collect();
    pending.reply(Reply::Json(serde_json::json!({
        "camera_size": [frame.width, frame.height],
        "scans": found,
        // Scans taken at another camera size, or with nothing to match on.
        "not_compared": left_out,
        "moved": super::super::moved::MOVED,
        "notice": app.live.moved.notice(),
    })));
    None
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::editor::Editor;
    use lumap_control::lab::LabRequest;
    use lumap_core::project::demo_project;

    #[test]
    fn pause_stops_running_batch_within_one_step_and_reports_position() {
        use super::super::super::panels::shell::Workspace;
        let mut app = crate::editor::ui_tests::app(Editor::new(demo_project(), None));
        app.panels.home = false;
        let ctx = egui::Context::default();
        let plugin = Arc::new(Mutex::new(plugin::Shared::default()));
        let t0 = Instant::now();
        assert_ne!(app.panels.workspace, Workspace::ALL[2]);

        let batch_actions = vec![
            Action::Step { step: 2 },
            Action::Wait { ms: 200 },
            Action::Step { step: 3 },
        ];
        let (pending, rx) = Pending::new(LabRequest::Act(batch_actions.clone()));

        // First tick runs step 1 (`step: 2`) and yields at the Wait action.
        let wait = advance_act(
            &mut app,
            &ctx,
            &plugin,
            ActBatch {
                pending,
                rest: batch_actions,
                resume: t0,
                done: Vec::new(),
                announced: false,
            },
            t0,
            false,
        );
        assert!(wait.is_some(), "expected batch to yield after wait step");
        assert_eq!(app.panels.workspace, Workspace::ALL[1]);

        // Operator hits Pause before step 3 runs.
        app.panels.lab.paused = true;
        let Some(Wait::Act {
            pending,
            rest,
            resume,
            done,
            announced,
        }) = wait
        else {
            panic!("expected Wait::Act");
        };

        // Even after the wait duration elapses, step 3 must NOT run.
        let after = advance_act(
            &mut app,
            &ctx,
            &plugin,
            ActBatch {
                pending,
                rest,
                resume,
                done,
                announced,
            },
            t0 + Duration::from_secs(5),
            false,
        );
        assert!(after.is_none(), "paused batch must stop immediately");
        assert_eq!(
            app.panels.workspace,
            Workspace::ALL[1],
            "step 3 must not execute after pause"
        );

        let Reply::Json(body) = rx.try_recv().unwrap() else {
            panic!("expected JSON reply describing where the batch stopped");
        };
        assert_eq!(body["paused"], true);
        assert_eq!(body["stopped_after"], 2);
        assert_eq!(body["total"], 3);
        assert_eq!(body["remaining"], 1);
        assert_eq!(body["last_step"], "wait");
        assert_eq!(body["next_step"], "step");
        let msg = body["error"].as_str().unwrap();
        assert!(msg.contains("step 2 of 3"), "{msg}");
        assert!(msg.contains("next: step"), "{msg}");
    }

    #[test]
    fn pause_before_first_step_returns_423_and_runs_nothing() {
        let mut app = crate::editor::ui_tests::app(Editor::new(demo_project(), None));
        let ctx = egui::Context::default();
        let plugin = Arc::new(Mutex::new(plugin::Shared::default()));
        let t0 = Instant::now();
        let start_ws = app.panels.workspace;
        app.panels.lab.paused = true;

        let actions = vec![Action::Step { step: 2 }, Action::Step { step: 3 }];
        let (pending, rx) = Pending::new(LabRequest::Act(actions.clone()));
        let after = advance_act(
            &mut app,
            &ctx,
            &plugin,
            ActBatch {
                pending,
                rest: actions,
                resume: t0,
                done: Vec::new(),
                announced: false,
            },
            t0,
            false,
        );
        assert!(after.is_none());
        assert_eq!(app.panels.workspace, start_ws);
        let Reply::Error(status, msg) = rx.try_recv().unwrap() else {
            panic!("expected 423 error when paused before step 1");
        };
        assert_eq!(status, 423);
        assert!(msg.contains("before step 1 of 2"), "{msg}");
    }
}
