//! Taking a finished scan into the show: each projector is pointed at its scan folder and, for
//! a re-align, every surface on it moves from where the old scan saw it to where the new one
//! does.

use super::{Kind, Phase, Purpose, ScanSession};
use crate::scan::rematch::{leave_all_behind, Applied, RematchPlan, WhyStay};
use crate::scan::reorient::seen_as;
use crate::scan::ScanData;
use crate::state::Editor;
use lumap_core::geom::Vec2;
use lumap_core::project::Project;
use lumap_core::warp::WarpKind;
use lumap_core::words::count;
use lumap_vision::realign;
use std::path::{Path, PathBuf};
use std::sync::Arc;

impl ScanSession {
    /// Keep this capture separate from the room, including on retries.
    pub fn for_spot(&mut self, id: String) {
        self.purpose = Purpose::Spot(id);
    }

    /// Only return the map to the show that started this capture.
    pub fn finish_spot(&mut self, editor: &Editor) -> Option<(String, Option<ScanData>)> {
        let Purpose::Spot(id) = &self.purpose else {
            return None;
        };
        let id = id.clone();
        let map = if self.phase == Phase::Done && self.root == editor.scan_root() {
            self.scans
                .drain(..)
                .max_by(|a, b| a.stats.coverage.total_cmp(&b.stats.coverage))
        } else {
            None
        };
        Some((id, map))
    }

    /// Why this scan cannot be taken into `editor`'s show at all, in words: it was made for
    /// another show (one opened, or this one saved under a new name, while it ran), or a show
    /// is running.
    pub(super) fn not_for(&self, editor: &Editor) -> Option<String> {
        if self.root != editor.scan_root() {
            Some(ANOTHER_SHOW.into())
        } else if editor.show_mode {
            Some(SHOW_RUNNING.into())
        } else {
            None
        }
    }

    /// The scans that may go into the show, each moved from the folder it was written in to
    /// its projector's own when nothing is there, otherwise to a new one beside it (see
    /// `scan::takes`). A projector that is gone, or changed
    /// size, while it was scanned keeps what it had, and so does one whose folder could not be
    /// replaced: each is said in `problems`.
    fn put_in_place(&mut self, editor: &Editor, scans: Vec<ScanData>) -> Vec<ScanData> {
        let mut placed = Vec::new();
        for mut scan in scans {
            let id = scan.projector.clone();
            let fits = editor
                .project
                .output(&id)
                .is_some_and(|o| (o.width, o.height) == (scan.corr.proj_w, scan.corr.proj_h));
            // Its own folder when nothing is there, otherwise a new one beside it: undo then
            // points back at a folder that still holds the scan before.
            let place = crate::scan::takes::place_for(&self.root, &id);
            let Some(home) = place.filter(|_| fits) else {
                self.problems.push(changed(&id));
                continue;
            };
            match crate::scan::folders::swap_in(&scan.folder, &home, &self.root) {
                Ok(()) => {
                    scan.folder = home;
                    placed.push(scan);
                }
                Err(e) => {
                    log::warn!(target: "lumap::scan", "{id}'s new scan was not put in place: {e}");
                    self.problems.push(not_replaced(&id));
                }
            }
        }
        // What was not put in place goes: the scans the show had stay as they were.
        self.discard_staged();
        placed
    }

    /// Adopts already-finished projectors from a cancelled multi-projector full scan so
    /// pressing Stop never deletes completed work.
    pub(super) fn keep_finished_on_stop(&mut self, editor: &mut Editor) {
        let scans = std::mem::take(&mut self.scans);
        let placed = self.put_in_place(editor, scans);
        if placed.is_empty() {
            return;
        }
        let placed: Vec<Arc<ScanData>> = placed.into_iter().map(Arc::new).collect();
        let folders = folders(&editor.base_dir(), &placed);
        let kept: Vec<String> = placed.iter().map(|s| s.projector.clone()).collect();
        let left: Vec<String> = self
            .projectors
            .iter()
            .map(|(id, _, _)| id.clone())
            .filter(|id| !kept.contains(id))
            .collect();
        let taken = editor.edit(|p| {
            for (id, folder) in &folders {
                if let Some(o) = p.output_mut(id) {
                    o.scan = Some(folder.clone());
                }
            }
        });
        if !taken {
            log::error!(target: "lumap::scan", "the show refused the finished scans on stop");
            return;
        }
        for d in placed {
            editor.scans.note_created(&d.folder);
            editor.scans.put_shared(d);
        }
        self.kept_on_stop = kept;
        self.left_on_stop = left;
    }

    /// Adopts finished scans into the show they were made for: puts each new scan in place of
    /// its projector's old one, re-aligns surfaces when asked, points each projector at its
    /// scan folder (one undo step) and hands the scans to the store. Until this, and whenever
    /// it refuses, every projector keeps the scan it had, on disk and in the show. Either way
    /// the review is over: what stopped it is in `problems`.
    pub fn adopt(&mut self, editor: &mut Editor) -> usize {
        if self.purpose != Purpose::Room || self.phase != Phase::Done || self.comparing() {
            return 0;
        }
        let plans = self.rematches.take().filter(|_| self.reviewed);
        let scans = std::mem::take(&mut self.scans);
        if scans.is_empty() {
            return 0;
        }
        if let Some(why) = self.not_for(editor) {
            self.discard_staged();
            self.problems.push(why);
            return 0;
        }
        let scans = self.put_in_place(editor, scans);
        if scans.is_empty() {
            return 0;
        }
        let scans: Vec<Arc<ScanData>> = scans.into_iter().map(Arc::new).collect();
        let moves: Vec<Vec<Moved>> = if self.kind == Kind::Realign {
            // Compared by camera pixel: in the picture as it was while the new one was taken.
            let old = |new: &ScanData| editor.scans.seen_as(&new.projector, new.stats.view);
            let moved = |new: &Arc<ScanData>| Some(realigned(editor, &*old(new)?, new));
            scans.iter().filter_map(moved).collect()
        } else {
            Vec::new()
        };
        let folders = folders(&editor.base_dir(), &scans);
        let plans = self.plans_for(editor, &scans, plans.unwrap_or_default());
        let lost = self.say_unmatched(editor, &scans);
        // Every scan the show has once the new ones are in, for the places of its lamps.
        let mut all = editor.scans.ready();
        all.retain(|had| scans.iter().all(|new| new.projector != had.projector));
        // The lamps' places are in the camera's picture as it is set upright now.
        let view = editor.project.camera.view;
        all.extend(
            scans
                .iter()
                .map(|s| seen_as(s, view).unwrap_or_else(|| Arc::clone(s))),
        );
        let mut did = Applied::default();
        let taken = editor.edit(|p| {
            for plan in &plans {
                let new = scans.iter().find(|s| s.projector == plan.projector);
                let one = plan.apply_edits(p, new.map(|s| &**s));
                did.moved.extend(one.moved);
                did.left.extend(one.left);
            }
            for id in lost
                .iter()
                .filter(|id| plans.iter().all(|p| p.projector != **id))
            {
                leave_all_behind(p, id);
            }
            for (id, folder) in &folders {
                if let Some(o) = p.output_mut(id) {
                    o.scan = Some(folder.clone());
                }
            }
            for (sid, warp, masks) in moves.iter().flatten() {
                if let Some(s) = p.surface_mut(sid) {
                    s.follow(warp.clone());
                    for (m, pts) in s.masks.iter_mut().zip(masks) {
                        m.points.clone_from(pts);
                    }
                }
            }
            place_lamps(p, &all);
        });
        if !taken {
            // Not reached: `not_for` refuses whatever the edit would. Said, not hidden.
            log::error!(target: "lumap::scan", "the show refused the new scans");
            self.problems.push(SHOW_RUNNING.into());
            return 0;
        }
        self.told = tell(&plans, &did, &editor.project);
        let n = scans.len();
        for d in scans {
            editor.scans.note_created(&d.folder);
            editor.scans.put_shared(d);
        }
        n
    }

    /// The reviewed plans of the projectors whose new scan went in, up to date with the show. One
    /// worked out against a scan the show no longer has (something undone while the review was
    /// open) moves nothing, and that is said.
    fn plans_for(
        &mut self,
        editor: &Editor,
        scans: &[Arc<ScanData>],
        mut plans: Vec<RematchPlan>,
    ) -> Vec<RematchPlan> {
        plans.retain(|plan| scans.iter().any(|s| s.projector == plan.projector));
        for plan in &mut plans {
            if scan_now(editor, &plan.projector) == plan.old_folder {
                plan.follow_show(&editor.project);
            } else {
                plan.forget_matches(WhyStay::OldChanged, &editor.project);
                self.problems.push(format!(
                    "{}'s scan was changed while the surface positions were reviewed, so none of \
                     its surfaces were moved. Check each one.",
                    plan.projector
                ));
            }
        }
        plans
    }

    /// The projectors whose surfaces could not be compared at all, because the scan the show
    /// names for them did not load. Each is said.
    fn say_unmatched(&mut self, editor: &Editor, scans: &[Arc<ScanData>]) -> Vec<String> {
        let mut lost = Vec::new();
        for id in scans.iter().map(|scan| &scan.projector) {
            let named = editor.project.output(id).is_some_and(|o| o.scan.is_some());
            let surfaces = editor.project.surfaces_for_output(id).len();
            let unread = editor.scans.get(id).is_none() && !editor.scans.loading(id);
            if self.kind == Kind::Full && named && surfaces > 0 && unread {
                self.problems.push(format!(
                    "The scan {id} had could not be read, so its surfaces could not be matched \
                     and stay where they were. Check each one."
                ));
                lost.push(id.clone());
            }
        }
        lost
    }
}

/// The folder of the scan `projector` has now, or none. One still being read, in a show that was
/// just opened again, is the one the show names.
fn scan_now(editor: &Editor, projector: &str) -> PathBuf {
    if let Some(had) = editor.scans.get(projector) {
        return had.folder.clone();
    }
    let named = editor
        .project
        .output(projector)
        .and_then(|o| o.scan.as_deref())
        .filter(|_| editor.scans.loading(projector));
    named.map_or_else(PathBuf::new, |s| {
        lumap_sources::resolve(s, &editor.base_dir())
    })
}

/// Where each new scan is kept, as the show names it.
fn folders(base: &Path, scans: &[Arc<ScanData>]) -> Vec<(String, String)> {
    let of = |d: &Arc<ScanData>| {
        let rel = d.folder.strip_prefix(base).unwrap_or(&d.folder);
        let named = rel.to_string_lossy().replace('\\', "/");
        (d.projector.clone(), named)
    };
    scans.iter().map(of).collect()
}

/// What the plans did, for the status line: how many surfaces moved, and by name what stayed.
fn tell(plans: &[RematchPlan], did: &Applied, project: &Project) -> String {
    if plans.is_empty() {
        return String::new();
    }
    let mut moved = format!("{} moved", count(did.moved.len(), "surface"));
    if !did.left.is_empty() {
        let left = did.left.join(", ");
        moved = format!("{moved}, {} left in place: {left}", did.left.len());
    }
    let mut told = vec![moved];
    let moved = plans.iter().any(|p| p.picture_moved);
    let views = viewpoints_left(project).filter(|_| moved);
    told.extend(views.map(|v| v.trim_end_matches('.').to_string()));
    told.push("Undo puts everything back.".into());
    told.join(". ")
}

/// The illusions' viewpoints, which no scan moves: they are measured from where a person stands.
#[must_use]
pub fn viewpoints_left(project: &Project) -> Option<String> {
    let names: Vec<&str> = project.viewpoints.iter().map(|v| v.name.as_str()).collect();
    (!names.is_empty()).then(|| {
        format!(
            "Illusion viewpoints are not moved: {}. Set each one again if its illusion looks wrong.",
            names.join(", ")
        )
    })
}

/// Lamps and controllers found in the camera's view before are placed on the projectors anew, in
/// the step that takes the scans in, so one undo takes it all back.
fn place_lamps(p: &mut Project, scans: &[Arc<ScanData>]) {
    let mut game = p.game.clone();
    for place in game.places_mut() {
        if let Some(updated) = crate::scan::beacon::remap_location(p, scans, place) {
            *place = updated;
        }
    }
    p.game = game;
}

/// Said when a scan ends after another show was opened, or this one saved under a new name.
pub const ANOTHER_SHOW: &str = "Another show was opened, or this one saved under a new name, \
     while the scan ran, so the new scan was not taken in. The show keeps the scans it had: scan \
     again.";

/// Said when a scan ends while a show is running.
pub const SHOW_RUNNING: &str = "A show started while the scan ran, so the new scan was not taken \
     in and the show keeps the scans it had. Scan again when the show is over.";

/// Said when a projector was removed or changed size while it was scanned.
fn changed(id: &str) -> String {
    format!(
        "{id} was removed or changed size while it was scanned, so its new scan was not taken \
         in. Scan it again."
    )
}

/// Said when a projector's new scan could not be put in place of its old one.
fn not_replaced(id: &str) -> String {
    format!(
        "{id}'s new scan could not be saved in place of its old one, so {id} keeps the scan it \
         had. Check there is room on the disk, then scan again."
    )
}

/// A surface's id, its moved warp and its moved cut-out points.
type Moved = (String, WarpKind, Vec<Vec<Vec2>>);

/// Every surface on the new scan's projector, with warp and cut-out points moved from where the
/// old scan saw them to where the new one does (normalised projector coordinates).
fn realigned(editor: &Editor, old: &ScanData, new: &ScanData) -> Vec<Moved> {
    let (w, h) = (f64::from(new.corr.proj_w), f64::from(new.corr.proj_h));
    let follow = |p: Vec2| {
        realign::realign_point(&old.map, &new.corr, Vec2::new(p.x * w, p.y * h))
            .map_or(p, |q| Vec2::new(q.x / w, q.y / h))
    };
    editor
        .project
        .surfaces_for_output(&new.projector)
        .iter()
        .map(|s| {
            let warp = s.warp.map_points(follow);
            // Cut-out masks live in surface-local UV [0, 1]^2 and ride with `s.warp`.
            let masks = s.masks.iter().map(|m| m.points.clone()).collect();
            (s.id.clone(), warp, masks)
        })
        .collect()
}
