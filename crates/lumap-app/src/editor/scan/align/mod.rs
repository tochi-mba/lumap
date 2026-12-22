//! The alignment check, app side: does every side of the mapped surfaces sit on its real edge?
//!
//! Each surface's outline goes up on its projector as a thin line over plain grey and is
//! photographed, with the lines and without; [`lumap_vision::align`] measures every side against
//! the object's edge in camera pixels and turns the readings into corner moves. The result is
//! shown over the camera's photo in the alignment sheet, each side coloured by whether it is
//! within the tolerance and labelled with its offset; "Apply corrections" moves the corners,
//! mask points or mesh boundary as one undo step, "Check again" measures afresh, and the auto
//! mode applies and checks again until every side is within the tolerance, three rounds at
//! most. The lab drives the same check with `{"do": "align_check"}`.

mod run;
pub mod sheet;

use super::super::LumapApp;
use lumap_core::words::count;
use lumap_vision::align::{self, Check, Outline, Shift};
use lumap_vision::Rgba;
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::Instant;

pub use run::Run;

/// The most rounds of apply-and-check the auto mode runs.
pub const AUTO_ROUNDS: u32 = 3;

/// What "Apply corrections" says when the surfaces changed after they were checked.
pub const STALE_REPORT: &str =
    "The surfaces changed after this check, so its corrections were not applied: check again.";

/// What the panels ask of the alignment check.
#[derive(Debug, Clone, PartialEq)]
pub enum Ask {
    /// Check these surfaces (every visible one when empty); `auto` applies and checks again
    /// until they are within the tolerance.
    Start {
        /// Surface ids.
        surfaces: Vec<String>,
        /// Apply and check again until aligned.
        auto: bool,
    },
    /// Check the same surfaces again.
    Again,
    /// Move the surfaces by the corrections measured.
    Apply,
    /// Apply, then check again until aligned.
    Auto,
    /// Stop the check that is running.
    Cancel,
    /// Close the sheet.
    Close,
}

/// One surface's result.
pub struct Surface {
    /// Surface id.
    pub id: String,
    /// Its projector.
    pub projector: String,
    /// The projector's size in pixels.
    pub size: (u32, u32),
    /// Its outline as checked, when it could be drawn.
    pub outline: Option<Outline>,
    /// What each side came to.
    pub checks: Vec<Check>,
    /// How each side moves to land on its edge, projector pixels.
    pub shifts: Vec<Shift>,
    /// Why it was not checked at all.
    pub skipped: Option<String>,
}

impl Surface {
    /// A surface that could not be checked.
    pub fn skipped(id: &str, projector: &str, why: String) -> Self {
        Self {
            id: id.to_string(),
            projector: projector.to_string(),
            size: (0, 0),
            outline: None,
            checks: Vec::new(),
            shifts: Vec::new(),
            skipped: Some(why),
        }
    }

    /// The sides' names.
    pub fn side_names(&self) -> Vec<String> {
        self.outline
            .as_ref()
            .map(Outline::side_names)
            .unwrap_or_default()
    }
}

/// What a check found.
pub struct Report {
    /// Each surface asked about.
    pub surfaces: Vec<Surface>,
    /// The tolerance, camera pixels.
    pub tolerance: f64,
    /// Which round of the check this is, from 1.
    pub round: u32,
    /// The corrections have been applied.
    pub applied: bool,
    /// The plain photo of each projector's wall the sides were measured on.
    pub photos: Vec<(String, Arc<Rgba>)>,
}

/// How many sides are within the tolerance, off, and not measured.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Tally {
    /// Within the tolerance.
    pub within: usize,
    /// Measured and further off.
    pub off: usize,
    /// Not measured.
    pub unmeasured: usize,
}

impl Report {
    /// The sides counted.
    pub fn tally(&self) -> Tally {
        let mut t = Tally::default();
        for check in self.surfaces.iter().flat_map(|s| &s.checks) {
            match check.within(self.tolerance) {
                Some(true) => t.within += 1,
                Some(false) => t.off += 1,
                None => t.unmeasured += 1,
            }
        }
        t
    }

    /// Whether every measured side is within the tolerance (and at least one was measured).
    pub fn aligned(&self) -> bool {
        let t = self.tally();
        t.off == 0
            && t.within > 0
            && self.surfaces.iter().all(|s| {
                s.skipped.is_none()
                    && !s.checks.is_empty()
                    && s.checks.iter().all(|c| {
                        matches!(
                            c.result,
                            align::Measure::Measured(_) | align::Measure::Not(align::Why::OnFrame)
                        )
                    })
            })
    }

    /// Whether applying would move anything.
    pub fn can_apply(&self) -> bool {
        !self.applied
            && self
                .surfaces
                .iter()
                .any(|s| s.shifts.iter().any(|x| !x.is_none()))
    }

    /// The report for scripts.
    pub fn to_json(&self) -> Value {
        let t = self.tally();
        let round1 = |v: f64| (v * 100.0).round() / 100.0;
        let surfaces: Vec<Value> = self
            .surfaces
            .iter()
            .map(|s| {
                if let Some(why) = &s.skipped {
                    return json!({ "id": s.id, "projector": s.projector, "checked": false,
                                   "why": why });
                }
                let names = s.side_names();
                let sides: Vec<Value> = s
                    .checks
                    .iter()
                    .enumerate()
                    .map(|(i, c)| {
                        let name = names.get(i).cloned().unwrap_or_default();
                        let moved = s.shifts.get(i).map_or(0.0, Shift::largest);
                        if let Some(r) = c.reading() {
                            json!({
                                "side": i, "name": name, "measured": true,
                                "offset": round1(r.median),
                                "ends": r.ends.map(|(a, b)| [round1(a), round1(b)]),
                                "worst": round1(r.worst),
                                "samples": r.samples.len(),
                                "within": r.worst <= self.tolerance,
                                "move_px": round1(moved),
                            })
                        } else {
                            let why = c.why().unwrap_or(align::Why::NoLine);
                            json!({ "side": i, "name": name, "measured": false,
                                    "why": why.code(), "reason": why.text() })
                        }
                    })
                    .collect();
                json!({ "id": s.id, "projector": s.projector, "checked": true, "sides": sides })
            })
            .collect();
        json!({
            "round": self.round,
            "tolerance": self.tolerance,
            "within": t.within,
            "off": t.off,
            "not_measured": t.unmeasured,
            "aligned": self.aligned(),
            "applied": self.applied,
            "surfaces": surfaces,
        })
    }
}

/// The alignment check's state between frames.
#[derive(Default)]
pub struct Align {
    /// The check that is running.
    pub run: Option<Run>,
    /// What the last check found.
    pub report: Option<Report>,
    /// Why the last check could not run or stopped.
    pub error: Option<String>,
    /// The sheet is up.
    pub open: bool,
    /// The surfaces asked about (every visible one when empty), for checking again.
    pub asked: Vec<String>,
    /// Rounds of apply-and-check the auto mode may still run.
    pub auto_left: u32,
    /// Apply the corrections when the check ends (the lab's `"apply": true`).
    pub apply_when_done: bool,
    /// The round the next check is.
    pub round: u32,
    /// The worst side of each round, for the auto mode's story.
    pub history: Vec<f64>,
    /// Shapes saved just before an automatic correction.
    pub previous: Vec<(lumap_core::project::Surface, f64)>,
    /// The sheet's picture of each projector's photo.
    pub textures: Vec<(String, egui::TextureHandle)>,
    /// Which projector's photo the sheet shows.
    pub shown: usize,
    /// The tolerance, camera pixels.
    pub tolerance: Option<f64>,
}

impl Align {
    /// Whether a check is running (it has the projectors' pictures).
    pub fn busy(&self) -> bool {
        self.run.is_some()
    }

    fn tolerance(&self) -> f64 {
        self.tolerance
            .unwrap_or(align::Settings::default().tolerance)
    }
}

impl LumapApp {
    /// Starts an alignment check of `surfaces` (every visible surface when empty).
    pub(crate) fn start_align(
        &mut self,
        surfaces: &[String],
        auto: bool,
        now: Instant,
    ) -> Result<(), String> {
        if self.live.align.busy() {
            return Err("An alignment check is already running.".into());
        }
        if self.lab.checking_the_wall() {
            return Err("A wall check is running: wait for it to finish.".into());
        }
        if self.live.put_back.busy() {
            return Err(crate::editor::put_back::PUT_BACK_BUSY.into());
        }
        self.editor.exit_tool_stage();
        let settings = align::Settings {
            tolerance: self.live.align.tolerance(),
            ..align::Settings::default()
        };
        let (run, skipped) = match Run::start(self, surfaces, settings) {
            Ok(ok) => ok,
            Err(e) => {
                self.live.align.asked = surfaces.to_vec();
                return Err(e);
            }
        };
        let a = &mut self.live.align;
        if auto || a.asked != surfaces || a.report.is_none() {
            a.round = 0;
            a.history.clear();
            a.previous.clear();
        }
        a.asked = surfaces.to_vec();
        a.round += 1;
        a.auto_left = if auto { AUTO_ROUNDS } else { a.auto_left };
        a.run = Some(run.with_skipped(skipped, now));
        a.error = None;
        a.open = true;
        Ok(())
    }

    /// Moves a running alignment check on; once a frame.
    pub(crate) fn tick_align(&mut self, now: Instant) {
        let Some(mut run) = self.live.align.run.take() else {
            return;
        };
        let Some(ended) = run.tick(self, now) else {
            self.live.align.run = Some(run);
            return;
        };
        let a = &mut self.live.align;
        a.textures.clear();
        a.shown = 0;
        match ended {
            Err(e) => {
                a.previous.clear();
                a.error = Some(e);
                a.auto_left = 0;
                a.apply_when_done = false;
            }
            Ok(mut report) => {
                let (revert, worst) =
                    revert_worse_surfaces(&mut report, std::mem::take(&mut a.previous));
                if !revert.is_empty() {
                    a.auto_left = 0;
                    self.editor.edit(move |project| {
                        for old in revert {
                            if let Some(s) = project.surfaces.iter_mut().find(|s| s.id == old.id) {
                                s.follow(old.warp);
                                s.masks = old.masks;
                            }
                        }
                    });
                }
                a.history.push(worst);
                let aligned = report.aligned();
                a.report = Some(Report {
                    tolerance: a.tolerance(),
                    round: a.round,
                    ..report
                });
                let auto = a.auto_left > 0 && !aligned;
                if a.apply_when_done || auto {
                    a.apply_when_done = false;
                    match self.apply_alignment() {
                        Ok(moved) if auto && moved > 0 => {
                            self.live.align.auto_left -= 1;
                            let asked = self.live.align.asked.clone();
                            if let Err(e) = self.start_align(&asked, false, now) {
                                self.live.align.error = Some(e);
                                self.live.align.auto_left = 0;
                            }
                        }
                        Ok(_) => self.live.align.auto_left = 0,
                        Err(e) => {
                            self.live.align.error = Some(e);
                            self.live.align.auto_left = 0;
                        }
                    }
                } else {
                    a.auto_left = 0;
                }
            }
        }
        if self.live.align.run.is_none() {
            let tally = self.live.align.report.as_ref().map(Report::tally);
            self.editor.status = match (&self.live.align.error, tally) {
                (Some(e), _) => format!("Alignment check: {e}"),
                (None, Some(t)) => format!(
                    "Alignment check: {} within, {} off, {} not measured.",
                    t.within, t.off, t.unmeasured
                ),
                (None, None) => "Alignment check ended.".into(),
            };
        }
    }

    /// Moves every checked surface by the corrections the last check measured, as one undo
    /// step. How many surfaces moved.
    ///
    /// The corrections are refused, all of them and with one sentence, when any surface they
    /// would move is no longer the one that was checked: each is compared with the surface as
    /// it is now, so a mask or mesh edited, a surface deleted, an undo or another show opened
    /// all come to the same answer. The stale report is dropped, so it is not offered again.
    pub(crate) fn apply_alignment(&mut self) -> Result<usize, String> {
        if self.editor.show_mode {
            return Err("Leave show mode to move the surfaces.".into());
        }
        let Some(report) = &self.live.align.report else {
            return Err("Check the alignment first.".into());
        };
        if report.applied {
            return Err("These corrections are applied already: check again.".into());
        }
        let mut edits = Vec::new();
        let mut previous = Vec::new();
        let mut locked = Vec::new();
        for s in &report.surfaces {
            let Some(outline) = &s.outline else {
                continue;
            };
            if s.shifts.iter().all(Shift::is_none) {
                continue;
            }
            if self.editor.is_locked(&s.id) {
                locked.push(s.id.clone());
                continue;
            }
            let fitted = self
                .editor
                .project
                .surface(&s.id)
                .map(|surface| (surface, align::apply(surface, outline, &s.shifts, s.size)));
            let Some((surface, Ok(moved))) = fitted else {
                return Err(self.refuse_stale_alignment());
            };
            let Some((warp, masks)) = moved else {
                continue;
            };
            if self.live.align.auto_left > 0 {
                let error = s
                    .checks
                    .iter()
                    .filter_map(|c| c.reading().map(|r| r.worst))
                    .fold(0.0, f64::max);
                previous.push((surface.clone(), error));
            }
            edits.push((s.id.clone(), warp, masks));
        }
        self.live.align.previous.extend(previous);
        let moved = edits.len();
        if moved > 0 {
            self.editor.edit(move |p| {
                for (id, warp, masks) in edits {
                    if let Some(s) = p.surfaces.iter_mut().find(|s| s.id == id) {
                        s.follow(warp);
                        s.masks = masks;
                    }
                }
            });
        }
        if let Some(r) = &mut self.live.align.report {
            r.applied = true;
        }
        self.editor.status = format!(
            "Alignment: moved {surfaces}. Check again to see.",
            surfaces = count(moved, "surface")
        );
        if !locked.is_empty() {
            self.editor.status = format!(
                "{} Locked, so left where it is: {}.",
                self.editor.status,
                locked.join(", ")
            );
        }
        Ok(moved)
    }

    /// Drops a report made before the surfaces changed, says so on the status line, and gives
    /// the sentence back.
    fn refuse_stale_alignment(&mut self) -> String {
        let a = &mut self.live.align;
        a.report = None;
        a.textures.clear();
        a.shown = 0;
        a.auto_left = 0;
        a.apply_when_done = false;
        a.previous.clear();
        self.editor.status = STALE_REPORT.into();
        STALE_REPORT.into()
    }

    /// Carries out what the panels asked of the alignment check.
    pub(crate) fn align_ask(&mut self, ask: Ask, now: Instant) {
        let result = match ask {
            Ask::Start { surfaces, auto } => self.start_align(&surfaces, auto, now),
            Ask::Again => {
                let asked = self.live.align.asked.clone();
                self.start_align(&asked, false, now)
            }
            Ask::Apply => self.apply_alignment().map(|_| ()),
            Ask::Auto => {
                self.live.align.auto_left = AUTO_ROUNDS;
                match self.apply_alignment() {
                    Ok(_) => {
                        self.live.align.auto_left -= 1;
                        let asked = self.live.align.asked.clone();
                        self.start_align(&asked, false, now)
                    }
                    Err(e) => Err(e),
                }
            }
            Ask::Cancel => {
                self.cancel_align();
                Ok(())
            }
            Ask::Close => {
                if !self.live.align.busy() {
                    self.live.align.open = false;
                }
                Ok(())
            }
        };
        if let Err(e) = result {
            self.live.align.error = Some(e);
            self.live.align.open = true;
        }
    }

    /// Stops a running alignment check and gives the projectors back.
    pub(crate) fn cancel_align(&mut self) {
        if self.live.align.run.take().is_some() {
            self.editor.scan_pattern = None;
            self.live.align.error = Some("The check was stopped.".into());
        }
        self.live.align.auto_left = 0;
        self.live.align.apply_when_done = false;
    }
}

/// Restores surfaces whose measured error grew (or disappeared) after an alignment step, and returns
/// the worst remaining/restored error across the report.
fn revert_worse_surfaces(
    report: &mut Report,
    previous: Vec<(lumap_core::project::Surface, f64)>,
) -> (Vec<lumap_core::project::Surface>, f64) {
    let mut revert = Vec::new();
    let mut restored_errors = std::collections::HashMap::new();
    for (old, error) in previous {
        if let Some(surface) = report.surfaces.iter_mut().find(|s| s.id == old.id) {
            let worst = surface
                .checks
                .iter()
                .filter_map(|c| c.reading().map(|r| r.worst))
                .reduce(f64::max);
            if worst.is_none_or(|now| now > error) {
                surface.shifts.clear();
                surface.checks.clear();
                surface.skipped =
                    Some("Correction made alignment worse. Restored the previous shape.".into());
                restored_errors.insert(old.id.clone(), error);
                revert.push(old);
            }
        }
    }
    let worst = report
        .surfaces
        .iter()
        .map(|s| {
            restored_errors.get(&s.id).copied().unwrap_or_else(|| {
                s.checks
                    .iter()
                    .filter_map(|c| c.reading().map(|r| r.worst))
                    .fold(0.0, f64::max)
            })
        })
        .fold(0.0, f64::max);
    (revert, worst)
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumap_vision::align::{Measure, Reading, Why};

    fn measured_check(worst: f64) -> Check {
        Check {
            cam: Vec::new(),
            result: Measure::Measured(Reading {
                samples: Vec::new(),
                ends: None,
                median: worst,
                worst,
            }),
        }
    }

    #[test]
    fn report_aligned_requires_all_checked_sides_measured_or_on_frame() {
        let report = Report {
            surfaces: vec![Surface {
                id: "s1".into(),
                projector: "p1".into(),
                size: (1920, 1080),
                outline: None,
                checks: vec![
                    measured_check(0.5),
                    Check {
                        cam: Vec::new(),
                        result: Measure::Not(Why::OnFrame),
                    },
                ],
                shifts: Vec::new(),
                skipped: None,
            }],
            tolerance: 1.5,
            round: 1,
            applied: false,
            photos: Vec::new(),
        };
        assert!(report.aligned());

        let incomplete = Report {
            surfaces: vec![Surface {
                id: "s1".into(),
                projector: "p1".into(),
                size: (1920, 1080),
                outline: None,
                checks: vec![
                    measured_check(0.5),
                    Check {
                        cam: Vec::new(),
                        result: Measure::Not(Why::NoEdge),
                    },
                ],
                shifts: Vec::new(),
                skipped: None,
            }],
            tolerance: 1.5,
            round: 1,
            applied: false,
            photos: Vec::new(),
        };
        assert!(!incomplete.aligned());
    }

    #[test]
    fn revert_worse_surfaces_preserves_restored_error_and_clears_bad_checks() {
        let project = lumap_core::project::demo_project();
        let old_surface = project.surfaces[0].clone();
        let mut report = Report {
            surfaces: vec![Surface {
                id: old_surface.id.clone(),
                projector: old_surface.output.clone(),
                size: (1920, 1080),
                outline: None,
                checks: vec![measured_check(9.5)],
                shifts: vec![Shift::default()],
                skipped: None,
            }],
            tolerance: 1.5,
            round: 2,
            applied: false,
            photos: Vec::new(),
        };

        let (reverted, worst) =
            revert_worse_surfaces(&mut report, vec![(old_surface.clone(), 2.2)]);
        assert_eq!(reverted.len(), 1);
        assert_eq!(reverted[0].id, old_surface.id);
        assert!((worst - 2.2).abs() < 1e-12);
        assert!(report.surfaces[0].checks.is_empty());
        assert!(report.surfaces[0].shifts.is_empty());
        assert!(report.surfaces[0]
            .skipped
            .as_deref()
            .is_some_and(|s| s.contains("Restored")));
    }
}
