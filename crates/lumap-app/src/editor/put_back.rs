//! *Put it back*: a bumped projector's picture back on the room from two photos.
//!
//! The projector shows about two dozen dots on the guard spots its scan kept
//! ([`lumap_session::scan::guard_spots`]), then the same dots dark on grey; the camera takes a
//! steady photo of each the way every check here does (`lab/photo.rs`). The solve and the scan
//! carried to where things are now run on a thread of their own
//! ([`follow::solve_put_back`]), so a frame never waits for them; the surfaces then move in
//! one undo step ([`follow::apply_put_back`]): every corner and every control point of a
//! curved mesh, by the move measured. When the photos cannot tell (half the dots unread,
//! somebody in most of the picture, a poor fit) nothing changes, and it says why and to scan
//! again; when only one object moved, or nothing did, nothing changes either.
//!
//! It runs only when somebody asks: *Put it back* on the moved-projector bar, beside the
//! position check's line and last night's note, the go-live sheet's *Re-align*, the live
//! screen, and the phone remote. *Re-align* in *It looks wrong* asks for it too
//! (`ask_realign`), and there a "scan again" offers the re-align scan as a button: no scan ever
//! starts by itself. Never under Blackout (the dots are light), never while a
//! show runs (the surfaces cannot move then), and the wall is given back at once when either
//! comes in the middle of it. While a put-back is asked for or under way no other check or scan
//! puts its own picture up, and a put-back waits, saying for what, while one has the wall.
//!
//! The repaired scan follows Undo and Redo of its one step, and is written to its folder only
//! when that cannot leave the folder and the show file disagreeing (`put_back_keep.rs`).

use super::follow::{self, MovedAlert, PutBackSolved};
use super::lab::photo::Taker;
use super::panels::shell::Toast;
use super::scan::ScanData;
use super::LumapApp;
use lumap_core::words::count;
use lumap_session::scan::guard_spots::GuardSource;
use lumap_vision::realign::{
    dot_patterns, DotPatternConfig, GuardSpot, MovedSubject, RealignSettings, RealignVerdict,
};
use lumap_vision::Gray;
use std::collections::VecDeque;
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::time::Instant;

#[path = "put_back_keep.rs"]
mod keep;

/// The question the moved-projector bar asks.
pub(crate) const BUMPED: &str = "The projector was bumped. Put the picture back?";
/// The button that answers it (the same words everywhere lumap puts something back).
pub(crate) const PUT_BACK: &str = super::panels::steps::control_menus::PUT_BACK;
/// Why a scan or a check that lights the wall waits: a put-back is asked for or under way.
pub(crate) const PUT_BACK_BUSY: &str =
    "lumap is putting a bumped projector's picture back: wait for it to finish.";
/// What *Put it back* does, for its hover.
pub(crate) const PUT_BACK_HOW: &str = "Two photos with dots on the wall, and lumap puts every \
     surface back where it belongs, curves and all, as one undo step. If the photos cannot \
     tell, nothing changes.";

/// Why a put-back may not start, or go on, now.
fn refused(app: &LumapApp) -> Option<&'static str> {
    if app.editor.project.blackout {
        Some("The wall is blacked out: lift the blackout to put the picture back.")
    } else if !app.editor.wall_can_be_borrowed() {
        Some("A show is running: stop it, then put the picture back.")
    } else {
        None
    }
}

/// Where one put-back is.
enum Step {
    /// The dots, then the dark dots, on the wall; the first photo once taken.
    Photos { taker: Taker, plus: Option<Gray> },
    /// The solve, on its thread.
    Solving(Receiver<PutBackSolved>),
}

/// One projector's put-back under way.
pub(crate) struct Run {
    projector: String,
    scan: Arc<ScanData>,
    spots: Vec<GuardSpot>,
    from: GuardSource,
    patterns: (Arc<Gray>, Arc<Gray>),
    step: Step,
    /// The moved-projector bar it was asked from: given back when nothing changes.
    alert: Option<MovedAlert>,
}

/// The put-backs asked for, the one under way, and the repairs whose scans follow the history.
#[derive(Default)]
pub(crate) struct PutBack {
    run: Option<Run>,
    queue: VecDeque<String>,
    /// Each projector's repairs, followed through Undo and Redo (`put_back_keep.rs`).
    kept: Vec<keep::Kept>,
    /// Writes scans to their folders, one writer a folder.
    writer: keep::ScanWriter,
    /// The projectors whose last put-back said to scan again, with the scan it was about and
    /// what it said.
    scan_again: Vec<(String, usize, String)>,
    /// What the put-back asked for waits for, once said.
    waiting: Option<&'static str>,
    /// What the last put-back found, in a sentence.
    pub(crate) said: Option<String>,
}

impl PutBack {
    /// True while one is asked for or under way. Nothing else puts a picture on the wall then.
    pub(crate) fn busy(&self) -> bool {
        self.run.is_some() || !self.queue.is_empty()
    }

    /// True while one is under way: its dots on the wall, or the move being worked out.
    pub(crate) fn under_way(&self) -> bool {
        self.run.is_some()
    }

    /// The projector being put back now.
    pub(crate) fn projector(&self) -> Option<&str> {
        self.run.as_ref().map(|r| r.projector.as_str())
    }

    /// The projectors whose last put-back could not tell and said to scan again, while their
    /// scan is still the one it was about: the go-live check offers the scan for them.
    pub(crate) fn said_scan_again(&self, editor: &super::Editor) -> Vec<String> {
        self.scan_again_said(editor)
            .into_iter()
            .map(|(p, _)| p)
            .collect()
    }

    /// The same projectors, each with what its put-back said.
    fn scan_again_said(&self, editor: &super::Editor) -> Vec<(String, String)> {
        self.scan_again
            .iter()
            .filter(|(p, id, _)| {
                editor
                    .scans
                    .get(p)
                    .is_some_and(|s| Arc::as_ptr(&s) as usize == *id)
            })
            .map(|(p, _, said)| (p.clone(), said.clone()))
            .collect()
    }
}

/// Names the moved object(s) in the room's words, adding a side when guard spots tell where
/// they sit in the projector's picture.
fn moved_object_sentence(faces: &[String], spots: &[GuardSpot], proj_w: u32) -> String {
    if faces.is_empty() {
        return "Something in the room has moved; the projector has not. Nothing needs putting \
                back."
            .into();
    }
    let described: Vec<String> = faces
        .iter()
        .map(|face| {
            let low = face.to_ascii_lowercase();
            let has_side = low.contains("left")
                || low.contains("right")
                || low.contains("middle")
                || low.contains("center")
                || low.contains("centre");
            let side = if has_side || proj_w == 0 {
                ""
            } else {
                let mut sum = 0.0;
                let mut n = 0usize;
                for s in spots {
                    if s.face_id.as_deref() == Some(face.as_str()) {
                        sum += s.proj.x / f64::from(proj_w);
                        n += 1;
                    }
                }
                if n == 0 {
                    ""
                } else {
                    let mean_x = sum / n as f64;
                    if mean_x < 0.38 {
                        " on the left"
                    } else if mean_x > 0.62 {
                        " on the right"
                    } else {
                        " in the middle"
                    }
                }
            };
            format!("{face}{side}")
        })
        .collect();
    if described.len() == 1 {
        let name = &described[0];
        if name.to_ascii_lowercase().starts_with("the ") {
            format!("{name} has moved; the projector has not. Nothing needs putting back.")
        } else {
            format!("The {name} has moved; the projector has not. Nothing needs putting back.")
        }
    } else {
        let joined = described.join(", ");
        format!("These have moved ({joined}); the projector has not. Nothing needs putting back.")
    }
}

/// What the check found, in words, and whether the picture moved.
fn sentence(
    projector: &str,
    report: &follow::BumpedRealignReport,
    spots: &[GuardSpot],
    proj_w: u32,
) -> String {
    match &report.verdict {
        RealignVerdict::Repaired(r) if r.subject == MovedSubject::Camera => format!(
            "The camera was moved, not {projector}: lumap carried the scan to where the camera \
             is now."
        ),
        RealignVerdict::Repaired(r) => format!(
            "{projector} was bumped {:.0} px: lumap put the picture back on the room \
             ({moved}, one undo step).",
            r.projector_shift_px,
            moved = count(report.refitted_surfaces, "surface")
        ),
        RealignVerdict::Unchanged(_) => {
            format!("{projector} has not moved: nothing changed.")
        }
        RealignVerdict::ObjectMoved(r) => match &r.subject {
            MovedSubject::Object { faces } => moved_object_sentence(faces, spots, proj_w),
            _ => moved_object_sentence(&[], spots, proj_w),
        },
        RealignVerdict::ScanAgain { reason } => {
            if reason.to_ascii_lowercase().contains("nothing was changed") {
                reason.clone()
            } else {
                format!("Could not put {projector} back, so nothing changed. {reason}")
            }
        }
    }
}

impl LumapApp {
    /// *Re-align* in *It looks wrong*: the two photos, now or not at all. While something else
    /// has the wall it is refused, not kept for later. When the photos cannot tell, the window
    /// says so and offers *Scan again*; no scan starts without that press.
    pub(crate) fn ask_realign(&mut self) {
        if refused(self).is_none() {
            if self.live.put_back.busy() {
                self.put_back_said(PUT_BACK_BUSY.into(), Instant::now());
                return;
            }
            // Asked for by somebody: a Set up tool is not waited for.
            self.editor.exit_tool_stage();
            if let Some(what) = self.wall_taken_by() {
                self.put_back_said(
                    format!(
                        "The picture cannot be put back now: {what}. Press Re-align again when \
                         the wall is free."
                    ),
                    Instant::now(),
                );
                return;
            }
        }
        self.ask_put_back(None);
        if self.live.put_back.busy() {
            // The results it was pressed in make room; the answer comes in the window.
            self.close_scan();
            self.panels.looks_wrong.open = true;
        }
    }

    /// Somebody asked to put the picture back: of `projector`; else of the scanned projectors
    /// with their window open that the position check found moved, or of all of them when it
    /// found none. Says why when it cannot be now.
    pub(crate) fn ask_put_back(&mut self, projector: Option<String>) {
        if let Some(why) = refused(self) {
            self.put_back_said(why.to_string(), Instant::now());
            return;
        }
        if self.camera_device().is_none() {
            let why = self.no_camera();
            self.put_back_said(why, Instant::now());
            return;
        }
        // Before the open windows are counted: one may be open for the Set up tool only.
        self.editor.exit_tool_stage();
        let open = |id: &String| {
            self.editor.open_outputs.contains(id) && self.editor.scans.get(id).is_some()
        };
        let ids: Vec<String> = if let Some(p) = projector {
            vec![p]
        } else {
            let moved: Vec<String> = self
                .live
                .placed_reports
                .iter()
                .filter(|r| r.moved == Some(true))
                .map(|r| r.projector.clone())
                .filter(|id| open(id))
                .collect();
            if moved.is_empty() {
                self.editor
                    .project
                    .outputs
                    .iter()
                    .map(|o| o.id.clone())
                    .filter(|id| open(id))
                    .collect()
            } else {
                moved
            }
        };
        let ids: Vec<String> = ids.into_iter().filter(|id| open(id)).collect();
        if ids.is_empty() {
            self.put_back_said(
                "No scanned projector has its window open: open it, then put the picture back."
                    .into(),
                Instant::now(),
            );
            return;
        }
        for id in ids {
            if !self.live.put_back.queue.contains(&id)
                && self.live.put_back.projector() != Some(&id)
            {
                self.live.put_back.queue.push_back(id);
            }
        }
        self.live.put_back.said = None;
    }

    /// *Put it back* on the moved-projector bar: its projector, and the pieces the bar stopped
    /// come back with the same step. The bar stays up until its put-back starts (it is handed
    /// to the put-back then, and comes back when nothing changed); refused, it just stays.
    pub(crate) fn put_back_from_alert(&mut self) {
        let Some(projector) = self.live.moved_alert.as_ref().map(|a| a.projector.clone()) else {
            return;
        };
        if let Some(run) = self
            .live
            .put_back
            .run
            .as_mut()
            .filter(|r| r.projector == projector && r.alert.is_none())
        {
            // Its projector is being put back already: that one answers the bar.
            run.alert = self.live.moved_alert.take();
            return;
        }
        self.ask_put_back(Some(projector));
    }

    fn put_back_said(&mut self, text: String, now: Instant) {
        log::info!("put it back: {text}");
        self.editor.status.clone_from(&text);
        self.panels.toasts.push(Toast {
            text: text.clone(),
            born: now,
        });
        let excess = self.panels.toasts.len().saturating_sub(3);
        self.panels.toasts.drain(..excess);
        self.live.put_back.said = Some(text);
    }

    /// Moves the put-back on, every frame, and tells *It looks wrong* where it is.
    pub(crate) fn tick_put_back(&mut self, now: Instant) {
        self.move_put_back_on(now);
        self.panels.looks_wrong.putting_back = self.live.put_back.busy();
        self.panels.looks_wrong.scan_again = self.live.put_back.scan_again_said(&self.editor);
    }

    /// One frame of it: the phone's ask, the photos, the solve, the repair.
    fn move_put_back_on(&mut self, now: Instant) {
        if std::mem::take(&mut self.editor.stage.put_back_asked) {
            self.ask_put_back(None);
        }
        self.keep_repairs();
        let Some(mut run) = self.live.put_back.run.take() else {
            self.start_put_back();
            return;
        };
        if let Some(why) = refused(self) {
            // Blacked out, or a show started: the dots go at once, and nothing moves.
            if matches!(run.step, Step::Photos { .. }) {
                self.editor.scan_pattern = None;
            }
            self.live.put_back.queue.clear();
            self.give_alert_back(&mut run);
            self.put_back_said(why.to_string(), now);
            return;
        }
        match self.step_put_back(&mut run, now) {
            Ok(true) => self.live.put_back.run = Some(run),
            Ok(false) => {}
            Err(why) => {
                // Only the photos have the wall: while the move is worked out it is the show's
                // again, and may be somebody else's.
                if matches!(run.step, Step::Photos { .. }) {
                    self.editor.scan_pattern = None;
                }
                self.give_alert_back(&mut run);
                self.put_back_said(
                    format!(
                        "Could not put {} back, so nothing changed. {why}",
                        run.projector
                    ),
                    now,
                );
            }
        }
    }

    fn give_alert_back(&mut self, run: &mut Run) {
        if let Some(alert) = run.alert.take() {
            self.live.moved_alert = Some(alert);
        }
    }

    /// What has the wall now, in words, when something does: a put-back waits for it.
    fn wall_taken_by(&self) -> Option<&'static str> {
        let scan = self.scan.as_ref();
        Some(
            if scan.is_some_and(lumap_session::scan::ScanSession::reviewing) {
                "the scan's Review surface positions sheet is open: answer it first"
            } else if self.scan_running() {
                "a scan is running"
            } else if self.editor.scan_pattern.is_some() {
                "something else is on the projector (Place by light, or a test pattern)"
            } else if self.live.auto_placed.is_some() {
                "the position check is running"
            } else if self.live.follow_run.is_some() {
                "Projector Follow is checking the projector"
            } else if self.lab.checking_the_wall() {
                "a wall check is running"
            } else if self.live.align.busy() {
                "an alignment check is running"
            } else if self.live.beacon.is_some() {
                "the search for controller beacons is running"
            } else if self.live.sight.busy() {
                "a camera check is running"
            } else {
                return None;
            },
        )
    }

    /// Starts the next projector asked for, once nothing else has the wall; until then says
    /// what it waits for (the moved-projector bar stays up meanwhile).
    fn start_put_back(&mut self) {
        if self.live.put_back.queue.is_empty() {
            self.live.put_back.waiting = None;
            return;
        }
        // Asked for by somebody: a Set up tool is not waited for.
        self.editor.exit_tool_stage();
        if let Some(what) = self.wall_taken_by() {
            if self.live.put_back.waiting != Some(what) {
                self.live.put_back.waiting = Some(what);
                let text = format!("The picture is put back once the wall is free: {what}.");
                log::info!("put it back: {text}");
                self.editor.status = text;
            }
            return;
        }
        self.live.put_back.waiting = None;
        let Some(projector) = self.live.put_back.queue.pop_front() else {
            return;
        };
        // The moved-projector bar of this projector goes with its put-back.
        let alert = if self
            .live
            .moved_alert
            .as_ref()
            .is_some_and(|a| a.projector == projector)
        {
            self.live.moved_alert.take()
        } else {
            None
        };
        let (Some(scan), Some((spots, from))) = (
            self.editor.scans.get(&projector),
            follow::guard_spots_for_put_back(&self.editor, &projector),
        ) else {
            if alert.is_some() {
                self.live.moved_alert = alert;
            }
            self.put_back_said(
                format!("{projector} has no scan to put the picture back by: scan it first."),
                Instant::now(),
            );
            return;
        };
        if from != GuardSource::Kept {
            log::info!(
                "put it back: {projector}'s scan kept no usable guard spots; chose {} from its \
                 photos",
                spots.len()
            );
        }
        let (plus, minus) = dot_patterns(
            scan.corr.proj_w,
            scan.corr.proj_h,
            &spots,
            &DotPatternConfig::default(),
        );
        self.live.put_back.run = Some(Run {
            projector,
            scan,
            spots,
            from,
            patterns: (Arc::new(plus), Arc::new(minus)),
            step: Step::Photos {
                taker: Taker::default(),
                plus: None,
            },
            alert,
        });
    }

    /// One frame of `run`: true while it goes on.
    fn step_put_back(&mut self, run: &mut Run, now: Instant) -> Result<bool, String> {
        match &mut run.step {
            Step::Photos { taker, plus } => {
                let pattern = if plus.is_none() {
                    Arc::clone(&run.patterns.0)
                } else {
                    Arc::clone(&run.patterns.1)
                };
                let Some(photo) = taker.take(self, now, &run.projector, || (*pattern).clone())?
                else {
                    return Ok(true);
                };
                let photo = Gray::from_rgba(&photo);
                let Some(first) = plus.take() else {
                    *plus = Some(photo);
                    return Ok(true);
                };
                // Both photos taken: the wall goes back to the show.
                self.editor.scan_pattern = None;
                let (tx, rx) = channel();
                let (scan, spots) = (Arc::clone(&run.scan), run.spots.clone());
                let (taken, way) = self
                    .editor
                    .scans
                    .to_add_to(&run.projector, scan.stats.view)
                    .ok_or(format!("{}'s scan went away.", run.projector))?;
                std::thread::spawn(move || {
                    let solved = follow::solve_put_back_of(
                        &scan,
                        (&taken, way),
                        &spots,
                        (&first, &photo),
                        &RealignSettings::default(),
                    );
                    let _ = tx.send(solved);
                });
                run.step = Step::Solving(rx);
                Ok(true)
            }
            Step::Solving(rx) => match rx.try_recv() {
                Ok(solved) => {
                    self.finish_put_back(run, solved, now);
                    Ok(false)
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => Ok(true),
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    Err("Working out the move failed.".into())
                }
            },
        }
    }

    /// Takes in what the photos said: a repair moves the surfaces and keeps the carried scan.
    fn finish_put_back(&mut self, run: &mut Run, solved: PutBackSolved, now: Instant) {
        let projector = run.projector.clone();
        // The scan was replaced while the photos were worked out (scanned again, re-aligned):
        // what they say is about the old one.
        let current = self
            .editor
            .scans
            .get(&projector)
            .is_some_and(|s| Arc::ptr_eq(&s, &run.scan));
        let taken = self.editor.scans.as_taken(&projector);
        let Some(taken) = taken.filter(|_| current) else {
            self.give_alert_back(run);
            self.put_back_said(
                format!("{projector}'s scan changed during the check, so nothing changed."),
                now,
            );
            return;
        };
        let revive = run
            .alert
            .as_ref()
            .map(|a| a.stopped_pieces.clone())
            .unwrap_or_default();
        // A show with a file and nothing else unsaved is saved with the repair; otherwise the
        // person's other edits are theirs to save, and the repair waits with them.
        let was_clean = !self.editor.dirty && self.editor.path.is_some();
        let report =
            follow::apply_put_back_reviving(&mut self.editor, &projector, &taken, solved, &revive);
        let mut text = sentence(&projector, &report, &run.spots, run.scan.corr.proj_w);
        match &report.verdict {
            RealignVerdict::Unchanged(r)
            | RealignVerdict::Repaired(r)
            | RealignVerdict::ObjectMoved(r) => {
                log::info!(
                    "put it back: {projector}: camera move {:.2} px (ECC {:.3}), {} guard spots ({:?}): {:?}",
                    r.camera_shift_px,
                    r.camera_score,
                    run.spots.len(),
                    run.from,
                    report.verdict
                );
            }
            RealignVerdict::ScanAgain { reason } => {
                log::info!(
                    "put it back: {projector}: {} guard spots ({:?}): scan again: {reason}",
                    run.spots.len(),
                    run.from,
                );
            }
        }
        if let (Some(backup), Some(photo), Some(carried)) = (
            report.backup.as_ref(),
            report.photo,
            self.editor.scans.as_taken(&projector),
        ) {
            run.alert = None;
            self.put_back_settled(&projector);
            self.keep_repair(
                &projector,
                (taken, backup.photo().clone()),
                (carried, photo),
                report.step,
            );
            if was_clean {
                if let Err(e) = self.editor.save() {
                    log::warn!("put it back: the show was not saved: {e}");
                    text = format!("{text} The show was not saved ({e}): save to keep it.");
                }
            } else {
                text.push_str(" Save to keep it.");
            }
        } else if matches!(report.verdict, RealignVerdict::Unchanged(_)) {
            self.put_back_settled(&projector);
            self.give_alert_back(run);
        } else {
            // It could not tell: the go-live check and It looks wrong offer the scan for this
            // projector now.
            let id = Arc::as_ptr(&run.scan) as usize;
            let again = &mut self.live.put_back.scan_again;
            again.retain(|(p, ..)| *p != projector);
            again.push((projector.clone(), id, text.clone()));
            self.give_alert_back(run);
        }
        self.put_back_said(text, now);
    }

    /// `projector` is where its scan says, now or once again: what the drift check, the
    /// position check and last night's note said about it is answered, and the go-live check
    /// stops offering to re-align it.
    fn put_back_settled(&mut self, projector: &str) {
        self.live
            .placed_reports
            .retain(|r| r.projector != projector);
        if let Some(drift) = &mut self.live.drift {
            drift.retain(|d| d.projector != projector);
        }
        if let Some(note) = &mut self.editor.stage.last_night {
            note.verdicts.retain(|v| v.projector != projector);
        }
        self.live
            .put_back
            .scan_again
            .retain(|(p, ..)| p != projector);
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
#[path = "put_back_tests.rs"]
mod put_back_tests;
