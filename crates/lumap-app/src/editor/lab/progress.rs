//! Progress reporting and editor `"Stop"` cancellation for long-running lab tasks
//! (`closeup`, `projector_check`, `outline_check`, `preview`, `/lab/record`).

use super::{activity, Wait};
use crate::editor::LumapApp;
use lumap_control::lab::{Pending, Reply};
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// Live summary displayed in the floating progress card above corner toasts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskProgress {
    /// Human-readable task headline (e.g. `"Lab: looking closer on left"`).
    pub title: String,
    /// Step/counter text (e.g. `"photo 7 of 24"` or `"14 frames saved"`).
    pub step_label: String,
    /// Rough remaining time in whole seconds when known.
    pub eta_seconds: Option<u32>,
}

/// Syncs [`TaskProgress`] onto `app.panels.lab.progress`, and if the user clicked `"Stop"`,
/// cancels active long tasks cleanly with `409 "Stopped at the editor"`.
pub(super) fn sync_and_maybe_stop(waits: &mut Vec<Wait>, app: &mut LumapApp, now: Instant) {
    let stop = std::mem::take(&mut app.panels.lab.stop_requested);
    if stop {
        let mut kept = Vec::with_capacity(waits.len());
        let mut stopped_any = false;
        for w in waits.drain(..) {
            match w {
                Wait::Closeup { pending, .. }
                | Wait::Placed { pending, .. }
                | Wait::Preview { pending, .. }
                | Wait::Check { pending, .. }
                | Wait::Record { pending, .. } => {
                    pending.reply(Reply::Error(409, "Stopped at the editor".into()));
                    stopped_any = true;
                }
                other => kept.push(other),
            }
        }
        *waits = kept;
        if stopped_any {
            app.editor.scan_pattern = None;
            let who = app.panels.lab.display_name().to_string();
            let msg = app.panels.lab.record(
                &who,
                "long task".into(),
                false,
                Some("Stopped at the editor".into()),
                now,
            );
            app.editor.status = msg;
        }
    }

    app.panels.lab.progress = waits.iter().find_map(|w| match w {
        Wait::Closeup { run, .. } => Some(run.progress()),
        Wait::Placed { run, .. } => Some(run.progress()),
        Wait::Check { run, .. } => Some(run.progress()),
        Wait::Preview { run, .. } => Some(run.progress()),
        Wait::Record { until, count, .. } => {
            let rem = until.saturating_duration_since(now).as_secs_f64().ceil() as u32;
            Some(TaskProgress {
                title: "Lab: recording camera frames".into(),
                step_label: format!("{count} frame(s) captured"),
                eta_seconds: Some(rem),
            })
        }
        _ => None,
    });
}

/// Advances one tick of `POST /lab/record`, writing new camera frames cleanly.
pub(super) fn step_record(
    app: &mut LumapApp,
    pending: Pending,
    until: Instant,
    dir: PathBuf,
    mut seen: u64,
    mut count: u32,
    now: Instant,
) -> Option<Wait> {
    let stream = app.camera_device().and_then(|d| app.camera.ensure(&d, now));
    if let Some(s) = stream {
        if s.frames_seen() > seen {
            seen = s.frames_seen();
            if let Some(f) = s.latest() {
                count += 1;
                let path = dir.join(format!("frame-{count:05}.png"));
                std::thread::spawn(move || {
                    if let Some(img) = image::RgbaImage::from_raw(f.width, f.height, f.rgba.clone())
                    {
                        let _ = img.save(path);
                    }
                });
            }
        }
    }
    if now < until {
        return Some(Wait::Record {
            pending,
            until,
            dir,
            seen,
            count,
        });
    }
    pending.reply(Reply::Json(serde_json::json!({
        "dir": dir.display().to_string(),
        "frames": count,
    })));
    None
}

/// Formats an activity record sentence when a paced or immediate action runs cleanly.
#[allow(dead_code)]
pub(super) fn record_stopped(ui: &mut activity::LabUiState, now: Instant) {
    let who = ui.display_name().to_string();
    ui.record(&who, "stop".into(), true, None, now);
}
