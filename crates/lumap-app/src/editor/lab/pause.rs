//! What *Pause other programs* stops of the lab's: a list of actions before its next step, and
//! every long task, scan and press still under way. Each is answered `423` with where it
//! stopped, so a script knows what was done. New requests are refused where they come in
//! ([`super::LabCore`]); requests that only look go on.

use super::{act, activity, plugin, progress, Wait};
use crate::editor::LumapApp;
use lumap_control::lab::{Action, Pending, Reply};
use serde_json::Value;
use std::time::Instant;

/// What a request refused or stopped by the pause is told.
pub(super) const PAUSED: &str = "Paused at the editor";

/// Stops everything of the lab's that would still change something, and answers it. What only
/// looks is left in `waits`.
pub(super) fn stop_everything(
    waits: &mut Vec<Wait>,
    queued: Vec<Pending>,
    hands: &mut plugin::Shared,
    app: &mut LumapApp,
    now: Instant,
) {
    plugin::let_go(hands);
    let mut stopped: Vec<(Pending, String)> = queued
        .into_iter()
        .map(|pending| (pending, PAUSED.to_string()))
        .collect();
    for wait in std::mem::take(waits) {
        match wait {
            Wait::Act {
                pending,
                rest,
                resume,
                mut done,
                announced,
            } => {
                let running = act::waiting(app, &mut done);
                if rest.is_empty() && !running {
                    // Every step was done before the pause: it gets its answer.
                    waits.push(Wait::Act {
                        pending,
                        rest,
                        resume,
                        done,
                        announced,
                    });
                    continue;
                }
                let why = where_it_stopped(&rest, &done, running);
                if running {
                    stop_the_step(app, done.last());
                }
                stopped.push((pending, why));
            }
            Wait::Input { pending } | Wait::Busy { pending, .. } => {
                stopped.push((pending, PAUSED.into()));
            }
            other => match progress::take_off(other, app) {
                (Some(pending), _) => stopped.push((pending, PAUSED.into())),
                (None, left) => waits.extend(left),
            },
        }
    }
    if stopped.is_empty() {
        return;
    }
    app.panels.lab.upcoming = None;
    app.panels.lab.progress = None;
    if !app.editor.tool_stage_active() {
        // The lab's pattern comes off the wall; one of a person's scan or check stays.
        let pattern = app.editor.scan_pattern.take();
        if app.optical_scan_active() {
            app.editor.scan_pattern = pattern;
        }
    }
    for (pending, why) in stopped {
        activity::refused(app, &pending, &why, now);
        pending.reply(Reply::Error(423, why));
    }
}

/// Stops the scan the lab started, and the close-ups that came of it, whether or not a request
/// waits for them. Once, when the pause begins: a scan started after that is a person's.
pub(super) fn stop_its_scan(app: &mut LumapApp) {
    if !app.live.lab_scan {
        return;
    }
    if app.scan.as_ref().is_some_and(|s| !s.finished()) {
        app.cancel_scan();
    }
    if !app.live.closer.manual {
        app.live.closer.skip();
    }
}

/// Stops the check the last step of a list started (`act::waiting` said it still runs).
fn stop_the_step(app: &mut LumapApp, step: Option<&Value>) {
    match step.and_then(|s| s["do"].as_str()) {
        Some("scan_closer") => app.live.closer.skip(),
        Some("align_check") => app.cancel_align(),
        _ => {}
    }
}

/// "Paused at the editor before step 3 of 4 (go): the rest was not done".
fn where_it_stopped(rest: &[Action], done: &[Value], running: bool) -> String {
    let total = done.len() + rest.len();
    if running {
        let name = done
            .last()
            .and_then(|s| s["do"].as_str())
            .unwrap_or("act")
            .replace('_', " ");
        return format!("{PAUSED} during step {} of {total} ({name})", done.len());
    }
    let next = rest.first().map(activity::describe_action_text);
    format!(
        "{PAUSED} before step {} of {total} ({}): the rest was not done",
        done.len() + 1,
        next.unwrap_or_default()
    )
}
