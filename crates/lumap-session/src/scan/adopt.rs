//! Taking a finished scan into the show: each projector is pointed at its scan folder and, for
//! a re-align, every surface on it moves from where the old scan saw it to where the new one
//! does.

use super::{Kind, Phase, Purpose, ScanSession};
use crate::scan::ScanData;
use crate::state::Editor;
use lumap_core::geom::Vec2;
use lumap_core::warp::WarpKind;
use lumap_vision::realign;

impl ScanSession {
    /// Prepare a review once, before replacing the previous scan.
    pub fn review_places(&mut self, editor: &Editor) -> bool {
        if self.reviewed
            || self.kind != Kind::Full
            || self.purpose != Purpose::Room
            || self.phase != Phase::Done
        {
            return false;
        }
        let plans = self.rematches.get_or_insert_with(|| {
            self.scans
                .iter()
                .filter_map(|new| {
                    let old = editor.scans.get(&new.projector)?;
                    if editor
                        .project
                        .surfaces_for_output(&new.projector)
                        .is_empty()
                    {
                        return None;
                    }
                    let plan = crate::scan::rematch::plan_rematch(&editor.project, &old, new);
                    Some(plan)
                })
                .collect()
        });
        !plans.is_empty()
    }

    /// Proposed moves while the old scan is still active.
    pub fn proposals(&self) -> &[crate::scan::rematch::RematchPlan] {
        self.rematches.as_deref().unwrap_or_default()
    }

    /// New scan for comparison with the currently active scan.
    pub fn proposed_scan(&self, projector: &str) -> Option<&ScanData> {
        self.scans.iter().find(|scan| scan.projector == projector)
    }

    /// Confirm or reject one uncertain pairing before adoption.
    pub fn answer_match(&mut self, projector: &str, id: &str, yes: bool) {
        if let Some(plan) = self
            .rematches
            .iter_mut()
            .flatten()
            .find(|p| p.projector == projector)
        {
            plan.answer_question(id, yes);
        }
    }

    /// Commit the choice with the scan on the next tick.
    pub fn choose_places(&mut self, use_moves: bool) {
        if !use_moves {
            self.rematches = None;
        }
        self.reviewed = true;
    }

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
    fn not_for(&self, editor: &Editor) -> Option<String> {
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

    /// Adopts finished scans into the show they were made for: puts each new scan in place of
    /// its projector's old one, re-aligns surfaces when asked, points each projector at its
    /// scan folder (one undo step) and hands the scans to the store. Until this, and whenever
    /// it refuses, every projector keeps the scan it had, on disk and in the show.
    pub fn adopt(&mut self, editor: &mut Editor) -> usize {
        if self.purpose != Purpose::Room || self.phase != Phase::Done {
            return 0;
        }
        let scans = std::mem::take(&mut self.scans);
        if scans.is_empty() {
            return 0;
        }
        if let Some(why) = self.not_for(editor) {
            self.rematches = None;
            self.discard_staged();
            self.problems.push(why);
            return 0;
        }
        let scans = self.put_in_place(editor, scans);
        if scans.is_empty() {
            return 0;
        }
        let base = editor.base_dir();
        let kind = self.kind;
        let moves: Vec<(String, Vec<Moved>)> = if kind == Kind::Realign {
            scans
                .iter()
                .filter_map(|new| {
                    let old = editor.scans.get(&new.projector)?;
                    Some((new.projector.clone(), realigned(editor, &old, new)))
                })
                .collect()
        } else {
            Vec::new()
        };
        let folders: Vec<(String, String)> = scans
            .iter()
            .map(|d| {
                let rel = d
                    .folder
                    .strip_prefix(&base)
                    .map_or_else(|_| d.folder.clone(), std::path::Path::to_path_buf);
                (
                    d.projector.clone(),
                    rel.to_string_lossy().replace('\\', "/"),
                )
            })
            .collect();
        // Only the surfaces of projectors whose new scan went in move.
        let plans: Vec<_> = self
            .rematches
            .take()
            .filter(|_| self.reviewed)
            .into_iter()
            .flatten()
            .filter(|plan| scans.iter().any(|s| s.projector == plan.projector))
            .collect();
        let taken = editor.edit(move |p| {
            for plan in plans {
                plan.apply_edits(p);
            }
            for (id, folder) in &folders {
                if let Some(o) = p.output_mut(id) {
                    o.scan = Some(folder.clone());
                }
            }
            for (_, surfaces) in &moves {
                for (sid, warp, masks) in surfaces {
                    if let Some(s) = p.surface_mut(sid) {
                        s.follow(warp.clone());
                        for (m, pts) in s.masks.iter_mut().zip(masks) {
                            m.points.clone_from(pts);
                        }
                    }
                }
            }
        });
        if !taken {
            // Not reached: `not_for` refuses whatever the edit would. Said, not hidden.
            log::error!(target: "lumap::scan", "the show refused the new scans");
            self.problems.push(SHOW_RUNNING.into());
            return 0;
        }
        let n = scans.len();
        for d in scans {
            editor.scans.note_created(&d.folder);
            editor.scans.put(d);
        }
        n
    }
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
