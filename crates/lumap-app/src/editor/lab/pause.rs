//! **Pause**, for every program that works here: the lab's scripts and the AI apps that come in
//! over MCP. New requests are refused where they arrive ([`super::LabCore::tick`] and the MCP
//! gate of `lumap_control::web`); this is what happens to the work that was under way when the
//! person pressed it. All of it is dropped and answered `423`, the wall and the camera are given
//! back, and nothing of it runs on Resume. What a person started with a button in the editor
//! goes on, and may be started while the programs are paused (`Pending::by_person`).
//!
//! Whether they are paused is kept on this computer in the frame it changes: lumap starts as it was
//! left, however it ended, and only a person's Resume lets them go on. lumap's own Co-Pilot is
//! paused in `copilot.rs`, where its steps run. Phones are not.
//!
//! What a program finished before stays as it is: its edits (Undo takes them back), the cue it
//! started, a projector window it opened.

use super::{plugin, LabCore, Wait};
use crate::editor::record::{Ask, By};
use crate::editor::LumapApp;
use lumap_control::lab::Reply;
use serde_json::Value;
use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};

/// What every refused or dropped request is told first.
const PAUSED: &str = "Paused at the editor";

/// How soon Pause or Resume is written again when it could not be.
const KEEP_AGAIN: Duration = Duration::from_secs(3);

/// Said when a Pause is not on the disk.
const NOT_KEPT: &str =
    "The programs are paused, but this computer's settings (this-computer.toml) could not be \
     written. lumap keeps trying. If it closes or restarts before that, they are not paused any \
     more.";

impl LumapApp {
    /// lumap as it was left: with the programs paused if they were, or if nobody can tell.
    pub(in crate::editor) fn paused_as_left(mut self) -> Self {
        let why = self.editor.programs_start_paused();
        let lab = &mut self.panels.lab;
        lab.paused = why.is_some();
        lab.paused_why = why;
        // Known from the file, or to be written as soon as it can be.
        lab.stopped = lab.paused;
        lab.keep_pause_at = why.map(|_| Instant::now());
        self
    }

    /// Writes down that the programs are paused, or not, for the next start: at once when it
    /// `changed`, and again every few seconds while it cannot be written.
    fn keep_pause(&mut self, changed: bool, now: Instant) {
        let lab = &mut self.panels.lab;
        if changed {
            lab.keep_pause_at = Some(now);
        }
        if lab.keep_pause_at.is_none_or(|at| now < at) {
            return;
        }
        let paused = lab.paused;
        if self.editor.keep_pause(paused, changed) {
            self.panels.lab.keep_pause_at = None;
            return;
        }
        self.panels.lab.keep_pause_at = Some(now + KEEP_AGAIN);
        if changed && paused {
            self.panels.error = Some(NOT_KEPT.into());
        }
    }

    /// Carries the person's Pause, Resume and Revoke to every program. Called once a frame after
    /// the panels and before the projector windows, so the frame Pause is pressed in is the last
    /// that shows anything of a program's on the wall.
    pub(crate) fn keep_programs_paused(&mut self, now: Instant) {
        if let Some(profile) = self.panels.lab.revoke.take() {
            if !self.editor.revoke_mcp_key(profile) {
                // The old key would open again after a restart: said until it is closed.
                self.panels.error = Some(self.editor.status.clone());
            }
        }
        let paused = self.panels.lab.paused;
        self.panels.lab.mcp = self.editor.remote.as_ref().map_or_else(Vec::new, |remote| {
            remote.set_mcp_paused(paused);
            remote.mcp_seen()
        });
        // A recording that waits its turn is not the lab's any more.
        if !self.record.active() || self.live.record_next.is_some() {
            self.panels.lab.recording = false;
        }
        // The one the lab asked for, and that waited for its turn, has had it.
        if self.live.record_next.is_none() && std::mem::take(&mut self.panels.lab.recording_next) {
            self.panels.lab.recording = self.record.active();
        }
        let was = std::mem::replace(&mut self.panels.lab.stopped, paused);
        if !paused {
            self.panels.lab.paused_why = None;
        }
        self.keep_pause(was != paused, now);
        if was || !paused {
            return;
        }
        let mut lab = std::mem::take(&mut self.lab);
        lab.stop_everything(self, now);
        self.lab = lab;
    }

    /// [`Self::hold_camera`] for the lab: Pause ends the hold, and never one a person asked for.
    pub(super) fn lab_holds_camera(&mut self, now: Instant, for_: Duration) {
        let before = self.live.camera_hold;
        self.hold_camera(now, for_);
        if self.live.camera_hold != before {
            self.panels.lab.camera_held = self.live.camera_hold;
        }
    }
}

impl LabCore {
    /// Drops what is under way and what waits, answers each of it, and gives the wall and the
    /// camera back.
    fn stop_everything(&mut self, app: &mut LumapApp, now: Instant) {
        let typing = self.plugin_state(|s| {
            let waits = !s.queue.is_empty();
            plugin::stop_now(s);
            waits
        });
        let mut on_the_wall = false;
        let mut stopped: Vec<String> = Vec::new();
        for wait in std::mem::take(&mut self.waits) {
            if by_person(&wait) {
                self.waits.push(wait);
                continue;
            }
            let (pending, at) = match wait {
                // These only look at the editor, or have done what they do.
                Wait::Shot { .. } | Wait::Tree { .. } => {
                    self.waits.push(wait);
                    continue;
                }
                Wait::Input { .. } if !typing => {
                    self.waits.push(wait);
                    continue;
                }
                Wait::Busy { pending, .. } => (pending, " before it began".to_string()),
                Wait::Act {
                    pending,
                    rest,
                    done,
                    ..
                } => {
                    stop_what_it_waits_for(app, &done);
                    (pending, where_it_stopped(&done, rest.len()))
                }
                Wait::Beacon { pending } => {
                    app.live.beacon = None;
                    app.editor.game.beacon_view = None;
                    (pending, String::new())
                }
                Wait::Closeup { pending, .. }
                | Wait::Check { pending, .. }
                | Wait::PreviewClip { pending, .. }
                | Wait::Placed { pending, .. }
                | Wait::Glare { pending, .. }
                | Wait::Preview { pending, .. }
                | Wait::Proof { pending, .. } => {
                    on_the_wall = true;
                    (pending, String::new())
                }
                Wait::Camera { pending, .. }
                | Wait::Input { pending }
                | Wait::Scan { pending }
                | Wait::Record { pending, .. }
                | Wait::Drift { pending, .. } => (pending, String::new()),
            };
            pending.reply(Reply::Error(423, dropped(&at)));
            stopped.push(at);
        }
        for (pending, ..) in self.preview_queue.drain(..) {
            pending.reply(Reply::Error(423, dropped(" before it began")));
            stopped.push(String::new());
        }
        give_back(app, on_the_wall, now);
        // Where it stopped, for the pill: an action list says the most.
        if let Some(at) = stopped.into_iter().max_by_key(String::len) {
            let who = app.panels.lab.display_name().to_string();
            let why = Some(format!("{PAUSED}{at}"));
            app.editor.status = app
                .panels
                .lab
                .record(&who, "finish".into(), false, why, now);
        }
    }
}

/// Whether a person asked for what `wait` waits for, with a button in the editor.
fn by_person(wait: &Wait) -> bool {
    match wait {
        Wait::Camera { pending, .. }
        | Wait::Closeup { pending, .. }
        | Wait::Check { pending, .. }
        | Wait::PreviewClip { pending, .. }
        | Wait::Placed { pending, .. }
        | Wait::Glare { pending, .. }
        | Wait::Preview { pending, .. }
        | Wait::Proof { pending, .. }
        | Wait::Shot { pending, .. }
        | Wait::Tree { pending, .. }
        | Wait::Input { pending }
        | Wait::Scan { pending }
        | Wait::Beacon { pending }
        | Wait::Act { pending, .. }
        | Wait::Busy { pending, .. }
        | Wait::Record { pending, .. }
        | Wait::Drift { pending, .. } => pending.by_person,
    }
}

/// Gives back what the lab has of the room: the wall (`on_the_wall` when a check of its own had
/// it), the camera and a recording it started.
fn give_back(app: &mut LumapApp, on_the_wall: bool, now: Instant) {
    stop_its_scan(app);
    let pattern = app.panels.lab.pattern.take();
    let mine = pattern.as_ref().and_then(Weak::upgrade);
    let shown = app.editor.scan_pattern.as_ref();
    let its_pattern = mine.is_some_and(|m| shown.is_some_and(|(_, s)| Arc::ptr_eq(&m, s)));
    if on_the_wall || its_pattern {
        app.editor.scan_pattern = None;
    }
    let held = app.panels.lab.camera_held.take();
    if held.is_some() && held == app.live.camera_hold {
        app.live.camera_hold = None;
    }
    if std::mem::take(&mut app.panels.lab.recording) {
        // What was filmed is kept, like any recording that is stopped.
        app.record_ask(Ask::Stop, By::Hand, now);
    }
    if std::mem::take(&mut app.panels.lab.recording_next)
        && matches!(app.live.record_next, Some((_, By::Hand)))
    {
        // It would begin by itself once the film before it is finished.
        let _ = app.forget_next_recording();
        app.live.record_name = None;
    }
    app.panels.lab.upcoming = None;
    app.panels.lab.progress = None;
}

/// The answer to a request that was dropped `at` some point of it.
fn dropped(at: &str) -> String {
    format!(
        "{PAUSED}{at}. What was left is dropped and will not run later. Ask the person at the \
         computer to press Resume, read the state, then send what is still wanted."
    )
}

/// How far an action list came: `done` have their answers, `left` were still to come.
fn where_it_stopped(done: &[Value], left: usize) -> String {
    let all = done.len() + left;
    let Some(last) = done.last() else {
        return format!(" before the first of {all} steps");
    };
    let step = done.len();
    let name = last.get("do").and_then(Value::as_str).unwrap_or("?");
    let word = if running(last) { "in" } else { "after" };
    format!(" {word} step {step} of {all} ({name})")
}

/// Whether the action with the answer `last` is still at work.
fn running(last: &Value) -> bool {
    last.pointer("/result/running") == Some(&Value::Bool(true))
}

/// Stops the alignment check or the close-up an action list waits for.
fn stop_what_it_waits_for(app: &mut LumapApp, done: &[Value]) {
    let Some(last) = done.last().filter(|last| running(last)) else {
        return;
    };
    match last.get("do").and_then(Value::as_str) {
        Some("align_check") => app.cancel_align(),
        Some("scan_closer") => app.live.closer.stop_dark(),
        _ => {}
    }
}

/// Stops a scan the lab started, with the close-ups, the lamp search and the reveal that follow
/// it. One that is done and waits for its review is off the wall, and stays for the person.
fn stop_its_scan(app: &mut LumapApp) {
    if !app.live.lab_scan {
        return;
    }
    app.live.pending_controller_scan = false;
    let at_work = |s: &crate::editor::scan::ScanSession| !s.finished() && !s.reviewing();
    if app.scan.as_ref().is_some_and(at_work) {
        app.cancel_scan();
    }
    if app.live.closer.busy() && !app.live.closer.manual {
        app.live.closer.stop_dark();
    }
    if std::mem::take(&mut app.live.reveal_after_beacon) {
        app.live.beacon = None;
        app.editor.game.beacon_view = None;
    }
    app.end_reveal();
}
