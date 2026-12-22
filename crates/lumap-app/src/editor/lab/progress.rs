//! Progress reporting and editor `"Stop"` cancellation for long-running lab tasks
//! (`closeup`, `projector_check`, `outline_check`, `preview`, `/lab/record`).

use super::{activity, Wait};
use crate::editor::LumapApp;
use lumap_control::lab::{Pending, Reply};
use std::path::PathBuf;
use std::time::Instant;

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
                Wait::Scan { pending } => {
                    app.cancel_scan();
                    pending.reply(Reply::Error(409, "Stopped at the editor".into()));
                    stopped_any = true;
                }
                Wait::Beacon { pending } => {
                    app.live.beacon = None;
                    app.editor.game.beacon_view = None;
                    pending.reply(Reply::Error(409, "Stopped at the editor".into()));
                    stopped_any = true;
                }
                Wait::Act { pending, .. }
                | Wait::Closeup { pending, .. }
                | Wait::Placed { pending, .. }
                | Wait::Glare { pending, .. }
                | Wait::Preview { pending, .. }
                | Wait::PreviewClip { pending, .. }
                | Wait::Proof { pending, .. }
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
        Wait::Glare { run, .. } => Some(run.progress()),
        Wait::Check { run, .. } => Some(run.progress()),
        Wait::Preview { run, .. } => Some(run.progress()),
        Wait::PreviewClip { run, .. } => Some(run.progress()),
        Wait::Proof { run, .. } => Some(run.progress()),
        Wait::Record { until, count, .. } => {
            let rem = until.saturating_duration_since(now).as_secs_f64().ceil() as u32;
            Some(TaskProgress {
                title: "Lab: recording camera frames".into(),
                step_label: format!(
                    "{frames} captured",
                    frames = lumap_core::words::count(*count as usize, "frame")
                ),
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

/// Starts `POST /lab/locate_controller` cleanly: every lamp, or the one called `pad`.
pub(super) fn start_beacon(
    app: &mut LumapApp,
    ctx: &egui::Context,
    pad: Option<&str>,
    pending: Pending,
    now: Instant,
) -> Option<Wait> {
    app.editor.exit_tool_stage();
    if app.optical_scan_active() || app.live.put_back.busy() {
        pending.reply(Reply::Error(
            409,
            "Wait for the room scan to finish.".into(),
        ));
        return None;
    }
    if app.camera_device().is_none() {
        pending.reply(Reply::Error(409, app.no_camera()));
        return None;
    }
    let lamps = match pad {
        None => app.editor.lamps_to_locate(),
        Some(asked) => {
            let Some(id) = app.editor.find_pad(asked) else {
                pending.reply(Reply::Error(
                    404,
                    format!("No controller called {asked:?} is here: see game.controllers."),
                ));
                return None;
            };
            vec![id]
        }
    };
    if lamps.is_empty() {
        pending.reply(Reply::Error(409, "No lamp is switched on.".into()));
        return None;
    }
    app.live.beacon = Some(crate::editor::scan::beacon::BeaconScan::start(lamps, now));
    app.editor.game.beacon_view = None;
    ctx.request_repaint();
    Some(Wait::Beacon { pending })
}

/// Advances `Wait::Beacon` one frame.
pub(super) fn advance_beacon(
    app: &LumapApp,
    ctx: &egui::Context,
    pending: Pending,
) -> Option<Wait> {
    if app.live.beacon.is_some() {
        ctx.request_repaint();
        return Some(Wait::Beacon { pending });
    }
    if let Some(crate::editor::scan::beacon::BeaconView::Failed(err)) =
        app.editor.game.beacon_view.clone()
    {
        pending.reply(Reply::Error(409, err));
        return None;
    }
    pending.reply(Reply::Json(serde_json::json!({
        "ok": true,
        "location": app.editor.project.game.first_place(),
        "lamps": super::game::lamps_json(&app.editor),
    })));
    None
}

/// Advances the long-running JSON/photo waits (`Closeup`, `Placed`, `Preview`, `Check`, `Scan`).
pub(super) fn advance_run_wait(
    app: &mut LumapApp,
    ctx: &egui::Context,
    wait: Wait,
    now: Instant,
) -> Option<Wait> {
    match wait {
        Wait::Closeup { pending, mut run } => match run.tick(app, now) {
            None => {
                ctx.request_repaint();
                Some(Wait::Closeup { pending, run })
            }
            Some(Ok(json)) => {
                pending.reply(Reply::Json(json));
                None
            }
            Some(Err(e)) => {
                pending.reply(Reply::Error(500, e));
                None
            }
        },
        Wait::Placed { pending, mut run } => match run.tick(app, now) {
            None => {
                ctx.request_repaint();
                Some(Wait::Placed { pending, run })
            }
            Some(Ok(json)) => {
                pending.reply(Reply::Json(json));
                None
            }
            Some(Err(e)) => {
                pending.reply(Reply::Error(500, e));
                None
            }
        },
        Wait::Preview { pending, mut run } => match run.tick(app, now) {
            None => {
                ctx.request_repaint();
                Some(Wait::Preview { pending, run })
            }
            Some(Ok(photo)) => {
                pending.reply(super::images::png_reply(
                    photo.width,
                    photo.height,
                    photo.data,
                ));
                None
            }
            Some(Err(e)) => {
                pending.reply(Reply::Error(409, e));
                None
            }
        },
        Wait::PreviewClip { pending, mut run } => match run.tick(app, now) {
            None => {
                ctx.request_repaint();
                Some(Wait::PreviewClip { pending, run })
            }
            Some(Ok(json)) => {
                pending.reply(Reply::Json(json));
                None
            }
            Some(Err(e)) => {
                pending.reply(Reply::Error(409, e));
                None
            }
        },
        Wait::Check { pending, mut run } => match run.tick(app, now) {
            None => {
                ctx.request_repaint();
                Some(Wait::Check { pending, run })
            }
            Some(Ok(json)) => {
                pending.reply(Reply::Json(json));
                None
            }
            Some(Err(e)) => {
                pending.reply(Reply::Error(500, e));
                None
            }
        },
        Wait::Scan { pending } => match app.scan_outcome() {
            None => Some(Wait::Scan { pending }),
            Some(Ok(json)) => {
                pending.reply(Reply::Json(json));
                None
            }
            Some(Err(e)) => {
                pending.reply(Reply::Error(500, e));
                None
            }
        },
        other => Some(other),
    }
}

/// Advances one tick of a pending `GET /lab/camera.png` wait until fresh settled frames arrive.
#[allow(clippy::too_many_lines)]
pub(super) fn step_camera(app: &mut LumapApp, wait: Wait, now: Instant) -> Option<Wait> {
    let Wait::Camera {
        device,
        pending,
        mut until,
        need,
        mut got,
        mut seen,
        settle,
        mut warming,
        mut level,
        mut unsteady,
        retried,
        deadline,
    } = wait
    else {
        return Some(wait);
    };

    if app.camera.is_frozen(&device) {
        pending.reply(Reply::Error(
            503,
            "The camera is frozen: repeated identical frames.".into(),
        ));
        return None;
    }
    let Some(stream) = app.camera.ensure(&device, now) else {
        if app.camera.starting(&device) && now < deadline {
            return Some(Wait::Camera {
                device,
                pending,
                until,
                need,
                got,
                seen,
                settle,
                warming,
                level,
                unsteady,
                retried,
                deadline,
            });
        }
        let why = app.camera.problem(&device).unwrap_or_default();
        let why = format!("The camera is not available. {why}");
        pending.reply(Reply::Error(503, why.trim_end().into()));
        return None;
    };
    if let Some(warm_until) = warming {
        match super::warm::judge(stream.latest().as_deref(), now, warm_until) {
            super::warm::Warm::Wait => {
                return Some(Wait::Camera {
                    device,
                    pending,
                    until,
                    need,
                    got,
                    seen,
                    settle,
                    warming,
                    level,
                    unsteady,
                    retried,
                    deadline,
                });
            }
            super::warm::Warm::GaveUp if !retried => {
                log::info!("lab photo: the camera sends no picture; starting it again");
                app.camera.restart(&device);
                return Some(Wait::Camera {
                    device,
                    pending,
                    until,
                    need,
                    got,
                    seen,
                    settle,
                    warming: Some(now + super::warm::LONGEST),
                    level,
                    unsteady,
                    retried: true,
                    deadline,
                });
            }
            super::warm::Warm::GaveUp => {
                pending.reply(Reply::Error(503, super::warm::NO_PICTURE.into()));
                return None;
            }
            super::warm::Warm::Ready => {
                warming = None;
                until = now + settle;
                seen = stream.frames_seen();
            }
        }
    }
    if now >= until && stream.frames_seen() > seen {
        seen = stream.frames_seen();
        if let Some(f) = stream.latest() {
            let patient = now < *unsteady.get_or_insert(now + super::warm::UNSTEADY);
            let still = app.editor.show_mode && !super::warm::cold(Some(&f));
            let verdict = if still {
                super::warm::Take::Keep
            } else {
                super::warm::take(&f, level, patient)
            };
            match verdict {
                super::warm::Take::Keep => {
                    level = Some(super::warm::level(&f));
                    got.push(f);
                }
                super::warm::Take::Skip => level = Some(super::warm::level(&f)),
                super::warm::Take::NoPicture if !retried => {
                    log::info!("lab photo: the picture went cold; waiting for it again");
                    warming = Some(now + super::warm::LONGEST);
                    unsteady = None;
                    level = None;
                }
                super::warm::Take::NoPicture => {
                    pending.reply(Reply::Error(503, super::warm::NO_PICTURE.into()));
                    return None;
                }
            }
        }
    }
    if got.len() < need {
        if now >= deadline {
            pending.reply(Reply::Error(
                503,
                "No fresh camera frame arrived after the request.".into(),
            ));
            return None;
        }
        return Some(Wait::Camera {
            device,
            pending,
            until,
            need,
            got,
            seen,
            settle,
            warming,
            level,
            unsteady,
            retried,
            deadline,
        });
    }
    app.lab_holds_camera(now, super::AFTER_PHOTO);
    let scans = app.editor.scans.ready();
    let seq = seen;
    std::thread::spawn(move || pending.reply(super::images::photo_reply(&got, &scans, seq)));
    None
}
