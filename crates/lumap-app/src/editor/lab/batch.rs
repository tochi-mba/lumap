//! Batched `/lab/act` runner and `/lab/camera/drift` check shared by [`super::LabCore`].

use super::super::LumapApp;
use super::{act, warm, Wait, CHECKING};
use eframe::egui;
use lumap_control::lab::{Action, Pending, Reply};
use std::time::{Duration, Instant};

pub(super) struct ActBatch {
    pub(super) pending: Pending,
    pub(super) rest: Vec<Action>,
    pub(super) resume: Instant,
    pub(super) done: Vec<serde_json::Value>,
}

/// Advances a queued batch of `/lab/act` actions. Yields one frame whenever an action
/// transitions out of the Home screen before running any remaining actions (such as
/// `open_window`), so egui creates new viewports only on a normal editor frame.
pub(super) fn advance_act(
    app: &mut LumapApp,
    ctx: &egui::Context,
    batch: ActBatch,
    now: Instant,
    checking: bool,
) -> Option<Wait> {
    let ActBatch {
        pending,
        mut rest,
        resume,
        mut done,
    } = batch;
    if now < resume || act::waiting(app, &mut done) {
        return Some(Wait::Act {
            pending,
            rest,
            resume,
            done,
        });
    }
    while !rest.is_empty() {
        let action = rest.remove(0);
        if let Action::Wait { ms } = action {
            done.push(serde_json::json!({ "do": "wait", "ok": true }));
            return Some(Wait::Act {
                pending,
                rest,
                resume: now + Duration::from_millis(ms),
                done,
            });
        }
        if checking && matches!(action, Action::ShowPattern { .. }) {
            done.push(serde_json::json!({
                "do": "show_pattern", "ok": false, "error": CHECKING
            }));
            continue;
        }
        let was_home = app.panels.home;
        done.push(act::run(app, ctx, &action, now));
        if act::waiting(app, &mut done) || (was_home && !app.panels.home && !rest.is_empty()) {
            ctx.request_repaint();
            return Some(Wait::Act {
                pending,
                rest,
                resume: now,
                done,
            });
        }
    }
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
