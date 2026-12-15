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
    if now < resume || act::waiting(app, &mut done) {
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
