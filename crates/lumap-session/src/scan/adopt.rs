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
                    (!plan.fallback_no_match && !plan.actions.is_empty()).then_some(plan)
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

    /// Adopts finished scans into the show: re-aligns surfaces when asked, points each
    /// projector at its scan folder (one undo step) and hands the scans to the store.
    pub fn adopt(&mut self, editor: &mut Editor) -> usize {
        if self.purpose != Purpose::Room || self.phase != Phase::Done {
            return 0;
        }
        let scans = std::mem::take(&mut self.scans);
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
        let plans = self.rematches.take().filter(|_| self.reviewed);
        editor.edit(move |p| {
            for plan in plans.into_iter().flatten() {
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
        let n = scans.len();
        for d in scans {
            editor.scans.put(d);
        }
        n
    }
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
