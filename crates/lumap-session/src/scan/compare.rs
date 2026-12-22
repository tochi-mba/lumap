//! Comparing a finished scan with the one the show has, and the person's answers to what came
//! of it. Reading two rooms and laying one camera photo over the other takes seconds, so it runs
//! on a thread of its own: the show's windows go on being drawn. Nothing is taken in until the
//! answer (see `adopt`), and putting the scan away meanwhile drops whatever the thread finds.

use super::{Kind, Phase, Purpose, ScanSession};
use crate::scan::rematch::{plan_rematch, plan_unread, RematchPlan};
use crate::scan::reorient::seen_as;
use crate::scan::ScanData;
use crate::state::Editor;
use lumap_core::project::Project;
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Arc;

/// The new scans, handed back, and what each would do to its projector's surfaces.
type Compared = (Vec<ScanData>, Vec<RematchPlan>);

/// How far comparing the new scans has got.
#[derive(Default)]
pub(super) enum Comparing {
    /// Not begun, or over.
    #[default]
    No,
    /// Waiting for a scan of the show that is still being loaded.
    Loading,
    /// On its thread, which has the new scans meanwhile.
    Running(Receiver<Compared>),
}

/// Said when the comparing thread broke down.
const NOT_COMPARED: &str = "The new scan could not be compared with the one before, so it was put \
     away. Your show keeps its old scan and every surface: scan again.";

impl ScanSession {
    /// Whether the finished scan waits before it is taken in: it is still being compared
    /// ([`ScanSession::comparing`]), or its [`ScanSession::proposals`] want an answer. Asked
    /// every frame; it also keeps the proposals up with what is done to the show meanwhile.
    pub fn review_places(&mut self, editor: &Editor) -> bool {
        if self.reviewed
            || self.kind != Kind::Full
            || self.purpose != Purpose::Room
            || self.phase != Phase::Done
        {
            return false;
        }
        // The show it is for is not open: nothing in this one is about it, so it waits.
        if self.waits_for_its_show(editor) {
            return true;
        }
        if self.rematches.is_none() && !self.compare(editor) {
            return self.phase == Phase::Done;
        }
        let plans = self.rematches.get_or_insert_with(Vec::new);
        for plan in plans.iter_mut() {
            plan.follow_show(&editor.project);
        }
        !plans.is_empty()
    }

    /// Whether the review waits for the show the scan was made for to be open again: another one
    /// is, or this one was saved under a new name.
    pub fn waits_for_its_show(&self, editor: &Editor) -> bool {
        let begun = matches!(self.comparing, Comparing::Running(_)) || !self.proposals().is_empty();
        begun && !self.reviewed && self.root != editor.scan_root()
    }

    /// Whether the new scan is being compared with the one before.
    pub fn comparing(&self) -> bool {
        !matches!(self.comparing, Comparing::No)
    }

    /// Whether the new scan waits for its answer, or for the comparison to ask about.
    pub fn reviewing(&self) -> bool {
        self.comparing() || !self.proposals().is_empty()
    }

    /// Starts comparing, or looks whether it is done: `true` once `rematches` says what came of
    /// it. A thread that broke down ends the scan as failed, with nothing changed.
    fn compare(&mut self, editor: &Editor) -> bool {
        if let Comparing::Running(rx) = &self.comparing {
            match rx.try_recv() {
                Ok((scans, mut plans)) => {
                    // The show may have changed while they were compared.
                    for plan in &mut plans {
                        plan.replan(&editor.project);
                    }
                    self.scans = scans;
                    self.rematches = Some(plans);
                    self.comparing = Comparing::No;
                    return true;
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => {
                    log::error!(target: "lumap::scan", "comparing the new scan broke down");
                    self.comparing = Comparing::No;
                    self.phase = Phase::Failed(NOT_COMPARED.into());
                    self.discard_staged();
                }
            }
            return false;
        }
        let matters = |scan: &ScanData| {
            let id = &scan.projector;
            let named = editor.project.output(id).is_some_and(|o| o.scan.is_some());
            named && !editor.project.surfaces_for_output(id).is_empty()
        };
        let mut old: Vec<Option<Option<Arc<ScanData>>>> = Vec::new();
        for scan in &self.scans {
            if matters(scan) && editor.scans.loading(&scan.projector) {
                self.comparing = Comparing::Loading;
                return false;
            }
            let had = || editor.scans.to_be_seen_as(&scan.projector, scan.stats.view);
            old.push(matters(scan).then(had));
        }
        if old.iter().all(Option::is_none) {
            self.comparing = Comparing::No;
            self.rematches = Some(Vec::new());
            return true;
        }
        let project = editor.project.clone();
        let scans = std::mem::take(&mut self.scans);
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let plans = scans
                .iter()
                .zip(&old)
                .filter_map(|(new, old)| {
                    // In the picture the new one was taken in, when the camera was turned since.
                    let old = old.as_ref()?.as_ref();
                    let old = old.and_then(|old| seen_as(old, new.stats.view));
                    Some(plan(&project, old.as_deref(), new))
                })
                .collect();
            // Nobody waits any more when the scan was put away.
            let _ = tx.send((scans, plans));
        });
        self.comparing = Comparing::Running(rx);
        false
    }

    /// Waits until the comparison is done, for tests with no frames to wait in.
    #[doc(hidden)]
    pub fn compared_for_test(&mut self, editor: &Editor) -> bool {
        let until = std::time::Instant::now() + std::time::Duration::from_secs(90);
        while self.review_places(editor) && self.comparing() {
            assert!(std::time::Instant::now() < until, "still comparing");
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        self.reviewing()
    }

    /// Proposed moves while the old scan is still active.
    pub fn proposals(&self) -> &[RematchPlan] {
        self.rematches.as_deref().unwrap_or_default()
    }

    /// New scan for comparison with the currently active scan.
    pub fn proposed_scan(&self, projector: &str) -> Option<&ScanData> {
        self.scans.iter().find(|scan| scan.projector == projector)
    }

    /// Confirm or reject one uncertain pairing before adoption.
    pub fn answer_match(&mut self, projector: &str, surface: &str, yes: bool) {
        if let Some(plan) = self
            .rematches
            .iter_mut()
            .flatten()
            .find(|p| p.projector == projector)
        {
            plan.answer_question(surface, yes);
        }
    }

    /// Takes one answer back, so it is asked again.
    pub fn ask_again(&mut self, projector: &str, surface: &str) {
        let mut plans = self.rematches.iter_mut().flatten();
        if let Some(plan) = plans.find(|p| p.projector == projector) {
            plan.ask_again(surface);
        }
    }

    /// Whether the surfaces on `projector` whose thing was not found are turned off with the
    /// scan. Off unless asked for: they stay as they are.
    pub fn turn_off_not_found(&mut self, projector: &str, off: bool) {
        for plan in self.rematches.iter_mut().flatten() {
            if plan.projector == projector {
                plan.turn_off = off;
            }
        }
    }

    /// Commit the choice with the scan on the next tick.
    pub fn choose_places(&mut self, use_moves: bool) {
        if !use_moves {
            for plan in self.rematches.iter_mut().flatten() {
                plan.keep_all(true);
            }
        }
        self.reviewed = true;
    }

    /// Takes the scan in with nobody there to answer (one the lab started): every surface stays,
    /// and the ones the picture moved away from are marked, so no later scan carries them along
    /// with something else.
    pub fn take_unanswered(&mut self) {
        for plan in self.rematches.iter_mut().flatten() {
            plan.keep_all(false);
        }
        self.reviewed = true;
    }

    /// What taking the scan in did to the surfaces, in words: empty when nothing was reviewed.
    pub fn told(&self) -> &str {
        &self.told
    }
}

/// What `new` does to the surfaces of its projector: with no scan before to read, every one
/// stays.
fn plan(project: &Project, old: Option<&ScanData>, new: &ScanData) -> RematchPlan {
    old.map_or_else(
        || plan_unread(project, new),
        |old| plan_rematch(project, old, new),
    )
}
