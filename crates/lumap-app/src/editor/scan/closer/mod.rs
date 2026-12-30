//! The scan checks itself: after a room scan, the places it is unsure of are read again close
//! up, each with settings of its own, and merged into the scan before anyone fits surfaces to
//! it.
//!
//! [`lumap_vision::doubt`] finds the places and chooses each one's settings; [`run`] shows a
//! place's stripes (only in its box, on black or a dim grey) and photographs them;
//! [`ScanData::with_closeup`] merges what was read, on a thread of its own, by the careful
//! scan's rules checked against the map round it, and notes it in `scan.toml`. One place at a
//! time, worth most first, at most six and about four minutes in all.
//!
//! After a full scan it runs by itself (the `scan_closeups` setting, on unless turned off;
//! `{"closeups": false}` on `/lab/scan` leaves it out once), with the scan sheet saying what
//! it is doing and a button to skip it. By hand, "Scan closer" on a surface's inspector (or
//! `{"do": "scan_closer"}`) reads one surface, or one box, the same way. Never during a show.

mod run;
pub(crate) use run::TURNED;
pub mod sheet;

#[cfg(test)]
mod tests;

use super::{CloseupNote, Kind, ScanData};
use crate::editor::{Editor, LumapApp};
use lumap_core::geom::Vec2;
use lumap_vision::doubt::{self, Input, Job, Limits};
use run::Run;
use serde_json::{json, Value};
use std::fmt::Write as _;
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::time::{Duration, Instant};

pub use run::Shoot;

/// Why the checks stop when a show starts.
const SHOW: &str = "Show mode started, so the close-up checks stopped.";
/// Why they stop when skipped.
const SKIPPED: &str = "The close-up checks were skipped.";
/// Why they stop when they run far over their time.
const LATE: &str = "The close-up checks ran out of time.";
/// How far over the estimate the checks may run before the rest is left out.
const OVER: f64 = 1.5;

/// A place to read close up, on a projector.
#[derive(Debug, Clone, PartialEq)]
pub struct Planned {
    /// The projector.
    pub projector: String,
    /// The job.
    pub job: Job,
}

impl Planned {
    /// What the place is, for people: the surface it is on ("the white box"), or "a place on
    /// left".
    pub fn what(&self) -> String {
        self.job.surfaces.first().map_or_else(
            || format!("a place on {}", self.projector),
            |s| format!("the {}", s.replace(['-', '_'], " ")),
        )
    }

    /// What it is, and why it is read again: "the white box (glare)".
    pub fn label(&self) -> String {
        format!("{} ({})", self.what(), self.job.reason.say())
    }
}

/// A place that was read, or could not be.
#[derive(Debug, Clone)]
pub struct Done {
    /// The place.
    pub planned: Planned,
    /// What was merged, or why it was not.
    pub outcome: Result<CloseupNote, String>,
}

/// What a full scan's answer waits for while its close-ups run.
struct After {
    /// The scan's answer, for the lab.
    outcome: Value,
    /// Play the reveal afterwards.
    reveal: bool,
}

/// Where each place stands, for the sheet.
#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    /// Read, and what came of it.
    Done(String),
    /// Being read: photos taken and in all.
    Now(usize, usize),
    /// Still to come.
    Waiting,
}

/// What the sheet shows of the checks.
#[derive(Debug, Clone, PartialEq)]
pub struct Progress {
    /// "Checking 3 unsure places close up: the white box (glare), ..."
    pub headline: String,
    /// Each place and where it stands.
    pub items: Vec<(String, Step)>,
    /// About how long is left.
    pub left: Duration,
    /// They are stopping (skipped, or a show started).
    pub stopping: bool,
    /// Active close-up target `(projector, [x, y, w, h] in projector pixels)`.
    pub target: Option<(String, [u32; 4])>,
}

/// The close-up checks: running, or what they did.
#[derive(Default)]
pub struct Closer {
    queue: Vec<Planned>,
    at: usize,
    run: Option<Run>,
    merging: Option<Receiver<Result<(ScanData, CloseupNote), String>>>,
    /// The places read so far.
    pub done: Vec<Done>,
    began: Option<Instant>,
    active: bool,
    /// Why they are stopping early.
    stopping: Option<String>,
    /// Projector windows opened for the checks, closed again after.
    opened: Vec<String>,
    after: Option<After>,
    /// Places worth reading that the limits left out.
    left_out: usize,
    /// The next scan runs none (the lab's `{"closeups": false}`); taken by it.
    pub off_next: bool,
    /// In tests: a camera that answers at once.
    pub shoot: Option<Shoot>,
    /// They were asked for by hand: they have a window of their own.
    pub manual: bool,
    /// What the last checks came to, for the lab.
    pub last: Option<Value>,
    /// The time they may take, as estimated.
    limits: Limits,
}

impl Closer {
    /// Whether checks are running (they have the projectors' pictures).
    pub fn busy(&self) -> bool {
        self.active
    }

    /// Stops the checks after the place being merged, if any.
    pub fn skip(&mut self) {
        if self.active && self.stopping.is_none() {
            self.stopping = Some(SKIPPED.into());
        }
    }

    /// What the sheet shows, while the checks run.
    pub fn progress(&self) -> Option<Progress> {
        if !self.active {
            return None;
        }
        let n = self.queue.len();
        let labels: Vec<String> = self.queue.iter().map(Planned::label).collect();
        let headline = format!(
            "Checking {n} unsure place{} close up: {}.",
            if n == 1 { "" } else { "s" },
            labels.join(", ")
        );
        let photos = self.run.as_ref().map(Run::photos);
        let items = labels
            .into_iter()
            .enumerate()
            .map(|(i, label)| {
                let step = if let Some(d) = self.done.get(i) {
                    Step::Done(said(&d.outcome))
                } else if i == self.at {
                    let (a, b) = photos.unwrap_or((0, 0));
                    Step::Now(a, b)
                } else {
                    Step::Waiting
                };
                (label, step)
            })
            .collect();
        let mut left = 0.0;
        for (i, p) in self.queue.iter().enumerate().skip(self.at) {
            let part = match photos {
                Some((a, b)) if i == self.at && b > 0 => 1.0 - a as f64 / b as f64,
                _ => 1.0,
            };
            left += p.job.seconds * part;
        }
        let target = self
            .run
            .as_ref()
            .map(|r| (r.projector.clone(), r.area()))
            .or_else(|| {
                self.queue.get(self.at).and_then(|p| {
                    p.job
                        .scan((1920, 1080))
                        .map(|c| (p.projector.clone(), c.area))
                })
            });
        Some(Progress {
            headline,
            items,
            left: Duration::from_secs_f64(left.max(0.0)),
            stopping: self.stopping.is_some(),
            target,
        })
    }

    /// What the checks came to, for the lab and `scan.toml`'s readers.
    pub fn summary(&self) -> Value {
        let places: Vec<Value> = self
            .queue
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let mut v = json!({
                    "projector": p.projector,
                    "what": p.what(),
                    "reason": p.job.reason.code(),
                    "box": p.job.area,
                    "surfaces": p.job.surfaces,
                    "level": p.job.settings.level,
                    "low": p.job.settings.low,
                    "surround": p.job.settings.surround,
                    "finest": p.job.settings.finest,
                    "frames": p.job.settings.frames,
                    "settle_ms": p.job.settings.settle_ms,
                    "min_diff": p.job.settings.min_diff,
                });
                let extra = match self.done.get(i).map(|d| &d.outcome) {
                    Some(Ok(note)) => json!({
                        "read": note.read,
                        "improved": note.improved,
                        "filled": note.filled,
                        "flagged": note.flagged,
                        "moved": note.moved,
                    }),
                    Some(Err(e)) => json!({ "error": e }),
                    None => json!({ "skipped": true }),
                };
                if let (Some(v), Some(extra)) = (v.as_object_mut(), extra.as_object()) {
                    v.extend(extra.clone());
                }
                v
            })
            .collect();
        let checked = self.done.iter().filter(|d| d.outcome.is_ok()).count();
        json!({
            "checked": checked,
            "planned": self.queue.len(),
            "left_out": self.left_out,
            "stopped": self.stopping,
            "places": places,
        })
    }

    /// One line for the status bar.
    fn say(&self) -> String {
        let read: Vec<String> = self
            .done
            .iter()
            .filter_map(|d| {
                let note = d.outcome.as_ref().ok()?;
                Some(format!(
                    "{} ({} readings in)",
                    d.planned.what(),
                    note.improved + note.filled
                ))
            })
            .collect();
        let mut text = if read.is_empty() {
            "No place was read close up.".to_string()
        } else {
            format!("Read close up: {}.", read.join(", "))
        };
        if let Some(why) = &self.stopping {
            text = format!("{text} {why}");
        }
        text
    }

    fn record(&mut self, outcome: Result<CloseupNote, String>) {
        if let Some(planned) = self.queue.get(self.at).cloned() {
            if let Err(e) = &outcome {
                log::warn!(target: "lumap::scan", "close-up of {}: {e}", planned.label());
            }
            self.done.push(Done { planned, outcome });
        }
        self.at += 1;
    }
}

/// How a place's outcome reads on the sheet.
fn said(outcome: &Result<CloseupNote, String>) -> String {
    match outcome {
        Ok(n) if n.moved => "disagreed with the scan: left out".into(),
        Ok(n) => {
            let mut s = format!("{} readings in", n.improved + n.filled);
            if n.flagged > 0 {
                let _ = write!(s, ", {} disagreed", n.flagged);
            }
            s
        }
        Err(e) => e.clone(),
    }
}

/// The outlines of the surfaces on a projector, projector pixels.
fn outlines(editor: &Editor, projector: &str, size: (u32, u32)) -> Vec<(String, Vec<Vec2>)> {
    editor
        .project
        .surfaces_for_output(projector)
        .iter()
        .filter_map(|s| lumap_vision::align::outline_of(s, size).map(|o| (s.id.clone(), o.ring())))
        .collect()
}

/// What the doubt map reads of a scan.
fn input<'a>(scan: &'a ScanData, surfaces: &'a [(String, Vec<Vec2>)]) -> Input<'a> {
    Input {
        corr: &scan.corr,
        map: &scan.map,
        white: &scan.white,
        black: &scan.black,
        white_gain: scan.stats.gains.first().copied().unwrap_or(1.0),
        black_gain: scan.stats.gains.get(1).copied().unwrap_or(1.0),
        steps: Some(&scan.steps),
        // Where bounced light switched stripes, as the scan saved it (none for older scans).
        glow: scan.light.glow_for((scan.corr.cam_w, scan.corr.cam_h)),
        errors: scan
            .light
            .has_errors((scan.corr.cam_w, scan.corr.cam_h))
            .then_some(&scan.light.error),
        surfaces,
    }
}

fn overlap(a: [u32; 4], b: [u32; 4]) -> bool {
    a[0] < b[0] + b[2] && b[0] < a[0] + a[2] && a[1] < b[1] + b[3] && b[1] < a[1] + a[3]
}

/// Whether at least half of `a` is inside `b`: reading `b` reads it too. A corner is not enough.
fn mostly_inside(a: [u32; 4], b: [u32; 4]) -> bool {
    let shared = |k: usize| {
        let end = (a[k] + a[k + 2]).min(b[k] + b[k + 2]);
        u64::from(end.saturating_sub(a[k].max(b[k])))
    };
    2 * shared(0) * shared(1) >= u64::from(a[2]) * u64::from(a[3])
}

/// Cameras that disagree over more than this share of the picture do not doubt a place in it:
/// one of them moved.
const MOST: f64 = 0.25;

/// Where two cameras of `scan` disagree, squares that touch joined into one box each, with how
/// many went into it.
fn disagreements(scan: &ScanData) -> Vec<([u32; 4], usize)> {
    let cells = scan.unsure_areas();
    let area: f64 = cells
        .iter()
        .map(|c| f64::from(c[2]) * f64::from(c[3]))
        .sum();
    if area > MOST * f64::from(scan.map.proj_w) * f64::from(scan.map.proj_h) {
        return Vec::new();
    }
    let mut boxes: Vec<([u32; 4], usize)> = Vec::new();
    for cell in cells {
        let mut joined = (cell, 1);
        // A box that grows may touch another one now: again until none does.
        while let Some(i) = boxes.iter().position(|(b, _)| {
            overlap(
                *b,
                [joined.0[0], joined.0[1], joined.0[2] + 1, joined.0[3] + 1],
            ) || overlap([b[0], b[1], b[2] + 1, b[3] + 1], joined.0)
        }) {
            let (b, n) = boxes.swap_remove(i);
            let a = joined.0;
            let (x, y) = (a[0].min(b[0]), a[1].min(b[1]));
            let (r, t) = (
                (a[0] + a[2]).max(b[0] + b[2]),
                (a[1] + a[3]).max(b[1] + b[3]),
            );
            joined = ([x, y, r - x, t - y], joined.1 + n);
        }
        boxes.push(joined);
    }
    boxes
}

/// What a close-up by hand reads: one surface, or one box of a projector's picture.
#[derive(Debug, Clone, PartialEq)]
pub enum Target {
    /// A surface, by id.
    Surface(String),
    /// A box, projector pixels: left, top, right, bottom. On this projector, or the first one
    /// with a scan.
    Box {
        /// The projector.
        projector: Option<String>,
        /// The corners.
        corners: [u32; 4],
    },
}

impl LumapApp {
    /// Whether the wall is free for close-up checks: no show, scan or other check has it.
    fn closer_may_run(&self) -> Result<(), String> {
        if self.editor.show_mode {
            return Err("Leave show mode to scan.".into());
        }
        if self.live.closer.busy() {
            return Err("Close-up checks are running already.".into());
        }
        if self.scan.as_ref().is_some_and(|s| !s.finished()) {
            return Err("A scan is running.".into());
        }
        if self.live.align.busy() {
            return Err("An alignment check is running: wait for it, or stop it.".into());
        }
        if self.lab.checking_the_wall() {
            return Err("A wall check is running: wait for it to finish.".into());
        }
        Ok(())
    }

    /// The places of these projectors' scans worth reading close up, worth most first, within
    /// the limits; and how many the limits left out.
    pub(crate) fn plan_closeups(&self, projectors: &[String]) -> (Vec<Planned>, usize) {
        let mut all = Vec::new();
        for id in projectors {
            let (Some(scan), Some(out)) =
                (self.editor.scans.get(id), self.editor.project.output(id))
            else {
                continue;
            };
            let surfaces = outlines(&self.editor, id, (out.width, out.height));
            let mut jobs = doubt::candidates(&input(&scan, &surfaces));
            for (area, cells) in disagreements(&scan) {
                if jobs.iter().any(|j| mostly_inside(area, j.area)) {
                    continue;
                }
                if let Some(mut job) = doubt::job_disagreeing(&input(&scan, &surfaces), area) {
                    job.rank = job.rank.max(cells as f64);
                    jobs.push(job);
                }
            }
            all.extend(jobs.into_iter().map(|job| Planned {
                projector: id.clone(),
                job,
            }));
        }
        doubt::limit(all, |p| &p.job, &Limits::default())
    }

    /// Starts reading `planned` close up. `after` is a finished scan's answer, given out when
    /// they end.
    fn start_closeups(
        &mut self,
        planned: Vec<Planned>,
        left_out: usize,
        after: Option<(Value, bool)>,
        manual: bool,
        now: Instant,
    ) -> Result<(), String> {
        self.closer_may_run()?;
        if planned.is_empty() {
            return Err("There is no place to read close up.".into());
        }
        self.editor.exit_tool_stage();
        let c = &mut self.live.closer;
        let limits = Limits {
            seconds: planned
                .iter()
                .map(|p| p.job.seconds)
                .sum::<f64>()
                .max(Limits::default().seconds),
            ..Limits::default()
        };
        *c = Closer {
            queue: planned,
            began: Some(now),
            active: true,
            left_out,
            after: after.map(|(outcome, reveal)| After { outcome, reveal }),
            shoot: c.shoot.take(),
            manual,
            limits,
            ..Closer::default()
        };
        log::info!(target: "lumap::scan", "{}", c.progress().map(|p| p.headline).unwrap_or_default());
        Ok(())
    }

    /// Reads one surface, or one box, close up, with settings chosen for what the scan read
    /// there. Ends by itself; [`Closer::last`] says what it came to.
    pub(crate) fn scan_closer(&mut self, target: &Target, now: Instant) -> Result<(), String> {
        self.closer_may_run()?;
        let e = &self.editor;
        let (projector, area, surface) = match target {
            Target::Surface(id) => {
                let s = e.project.surface(id).ok_or(format!("No surface {id}."))?;
                let out = e
                    .project
                    .output(&s.output)
                    .ok_or(format!("{id}'s projector is gone."))?;
                let outline = lumap_vision::align::outline_of(s, (out.width, out.height))
                    .ok_or(format!("{id}'s warp cannot be drawn."))?;
                let ring = outline.ring();
                let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
                for p in &ring {
                    (x0, y0, x1, y1) = (x0.min(p.x), y0.min(p.y), x1.max(p.x), y1.max(p.y));
                }
                let pad = f64::from(doubt::PAD);
                let (x0, y0) = ((x0 - pad).max(0.0), (y0 - pad).max(0.0));
                let (x1, y1) = (x1 + pad, y1 + pad);
                if x1 <= x0 || y1 <= y0 {
                    return Err(format!("{id} is off its projector's picture."));
                }
                let area = [x0, y0, x1 - x0, y1 - y0].map(|v| v.round() as u32);
                (s.output.clone(), area, Some(id.clone()))
            }
            Target::Box { projector, corners } => {
                let [x0, y0, x1, y1] = *corners;
                if x1 <= x0 || y1 <= y0 {
                    return Err(
                        "The box is left, top, right, bottom: right of left, below top.".into(),
                    );
                }
                let projector = match projector {
                    Some(p) => p.clone(),
                    None => e
                        .project
                        .outputs
                        .iter()
                        .find(|o| e.scans.get(&o.id).is_some())
                        .map(|o| o.id.clone())
                        .ok_or("No projector has a room scan: scan the room first.")?,
                };
                (projector, [x0, y0, x1 - x0, y1 - y0], None)
            }
        };
        if e.project.output(&projector).is_none() {
            return Err(format!("No projector {projector}."));
        }
        let scan = e.scans.get(&projector).ok_or(format!(
            "{projector} has no room scan: scan the room first."
        ))?;
        let out = e
            .project
            .output(&projector)
            .map_or((0, 0), |o| (o.width, o.height));
        let surfaces = outlines(e, &projector, out);
        let mut job = doubt::job_for(&input(&scan, &surfaces), area)
            .ok_or("The room scan saw too little of that place to read it close up.".to_string())?;
        if let Some(id) = surface {
            job.surfaces.retain(|s| *s != id);
            job.surfaces.insert(0, id);
        }
        let planned = vec![Planned { projector, job }];
        self.start_closeups(planned, 0, None, true, now)
    }

    /// After a scan has landed: reads its unsure places close up when the setting (and the
    /// lab) want it, holding the scan's answer and its reveal until they are done; otherwise
    /// plays the reveal now.
    pub(crate) fn after_scan(&mut self, kind: Kind, landed: bool, now: Instant) {
        let off = std::mem::take(&mut self.live.closer.off_next);
        if landed && kind == Kind::Full && self.settings.scan_closeups && !off {
            let ids: Vec<String> = self
                .scan
                .as_ref()
                .map(|s| s.projectors().map(str::to_string).collect())
                .unwrap_or_default();
            let (planned, left_out) = self.plan_closeups(&ids);
            if let (false, Some(Ok(outcome))) = (planned.is_empty(), self.live.outcome.clone()) {
                match self.start_closeups(planned, left_out, Some((outcome, true)), false, now) {
                    Ok(()) => {
                        self.live.outcome = None;
                        return;
                    }
                    Err(e) => log::warn!(target: "lumap::scan", "no close-up checks: {e}"),
                }
            }
        }
        if landed {
            self.finish_scan_pipeline(now);
        }
    }

    /// Manually runs close-up scans for unsure regions on all ready scanned projectors.
    pub(crate) fn sharpen_unsure_spots(&mut self, now: Instant) -> Result<(), String> {
        let ids: Vec<String> = self
            .editor
            .scans
            .ready()
            .into_iter()
            .map(|s| s.projector.clone())
            .collect();
        if ids.is_empty() {
            return Err("Scan the room first before sharpening unsure spots.".into());
        }
        let (planned, left_out) = self.plan_closeups(&ids);
        let manual = !self.panels.scan_sheet;
        self.start_closeups(planned, left_out, None, manual, now)
    }

    /// Moves the close-up checks on; once a frame.
    pub(crate) fn tick_closer(&mut self, now: Instant) {
        if !self.live.closer.active {
            return;
        }
        if self.editor.show_mode && self.live.closer.stopping.is_none() {
            self.live.closer.stopping = Some(SHOW.into());
        }
        let late = self.live.closer.began.is_some_and(|t| {
            now.saturating_duration_since(t).as_secs_f64() > self.live.closer.limits.seconds * OVER
        });
        if late && self.live.closer.stopping.is_none() && self.live.closer.run.is_none() {
            self.live.closer.stopping = Some(LATE.into());
        }
        if self.live.closer.stopping.is_some() && self.live.closer.run.take().is_some() {
            self.editor.scan_pattern = None;
        }
        // A place being merged finishes first: its files are being written.
        if let Some(rx) = &self.live.closer.merging {
            let outcome = match rx.try_recv() {
                Err(TryRecvError::Empty) => return,
                Ok(Ok((data, note))) => {
                    self.editor.scans.put_again(data);
                    Ok(note)
                }
                Ok(Err(e)) => Err(e),
                Err(TryRecvError::Disconnected) => Err("Merging the close-up failed.".into()),
            };
            self.live.closer.merging = None;
            self.live.closer.record(outcome);
        }
        if self.live.closer.stopping.is_some()
            || self.live.closer.at >= self.live.closer.queue.len()
        {
            if self.editor.scans.any_loading() && !self.editor.show_mode {
                // The last one is being turned as the camera's picture is: a moment.
                return;
            }
            self.end_closeups(now);
            return;
        }
        if self.live.closer.run.is_none() {
            let next = &self.live.closer.queue[self.live.closer.at];
            if self.editor.scans.loading(&next.projector) {
                // The scan is being turned as the camera's picture was: a moment.
                return;
            }
            match self.make_run() {
                Ok(run) => self.live.closer.run = Some(run),
                Err(e) => {
                    self.live.closer.record(Err(e));
                    return;
                }
            }
        }
        let Some(mut run) = self.live.closer.run.take() else {
            return;
        };
        match run.tick(self, now) {
            None => self.live.closer.run = Some(run),
            Some(Ok(read)) => self.merge(&run, read),
            Some(Err(e)) => self.live.closer.record(Err(e)),
        }
    }

    /// The run of the place up next, with its projector's window open.
    fn make_run(&mut self) -> Result<Run, String> {
        let c = &self.live.closer;
        let p = c.queue[c.at].clone();
        let out = self
            .editor
            .project
            .output(&p.projector)
            .ok_or(format!("Projector {} is gone.", p.projector))?;
        let size = (out.width, out.height);
        let scan = self
            .editor
            .scans
            .get(&p.projector)
            .ok_or(format!("{}'s scan went away.", p.projector))?;
        let lag = self.live.camera_lag;
        let run = Run::new(&p.projector, p.job, size, &scan, lag, c.shoot.clone())?;
        if !self.editor.open_outputs.contains(&p.projector) {
            self.editor.open_outputs.push(p.projector.clone());
            self.live.closer.opened.push(p.projector);
        }
        Ok(run)
    }

    /// Merges what a place read into its projector's scan, on a thread of its own.
    fn merge(&mut self, run: &Run, read: run::Read) {
        // Into the scan as it was taken: what is written is the whole of it, however the
        // camera's picture was turned and cut for these photos.
        let into = self.editor.scans.to_add_to(&run.projector, run.view());
        let Some((scan, way)) = into else {
            self.live
                .closer
                .record(Err(format!("{}'s scan went away.", run.projector)));
            return;
        };
        let (job, shown) = (&run.job, run.scan());
        let note = CloseupNote {
            area: shown.area,
            reason: if self.live.closer.manual {
                "asked".into()
            } else {
                job.reason.code().into()
            },
            surfaces: job.surfaces.clone(),
            level: shown.level,
            low: shown.low,
            surround: shown.surround,
            finest: shown.finest,
            frames: job.settings.frames,
            min_diff: shown.min_diff,
            read: 0,
            improved: 0,
            filled: 0,
            flagged: 0,
            moved: false,
            taken: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_secs()),
        };
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let (readings, sharp) = (way.readings(&read.readings), way.pixels(&read.sharp));
            let _ = tx.send(scan.with_closeup(&readings, &sharp, note));
        });
        self.live.closer.merging = Some(rx);
    }

    /// Ends the checks: the projectors back as they were, the scan's answer given out and its
    /// reveal played.
    fn end_closeups(&mut self, now: Instant) {
        let c = &mut self.live.closer;
        c.active = false;
        c.run = None;
        self.editor.scan_pattern = None;
        let opened = std::mem::take(&mut c.opened);
        if !self.editor.show_mode {
            self.editor.open_outputs.retain(|o| !opened.contains(o));
        }
        let summary = c.summary();
        c.last = Some(summary.clone());
        self.editor.status = c.say();
        log::info!(target: "lumap::scan", "{}", self.editor.status);
        if let Some(after) = c.after.take() {
            let mut outcome = after.outcome;
            if let Some(obj) = outcome.as_object_mut() {
                obj.insert("closeups".into(), summary);
            }
            self.live.outcome = Some(Ok(outcome));
            if after.reveal && !self.editor.show_mode {
                self.finish_scan_pipeline(now);
            }
        }
    }
}
