//! Homography-based post-bump realignment, undoable refit, and clean restoration.

use super::{surface_area_norm, Editor, ScanData};
use lumap_core::geom::{Homography, Vec2};
use lumap_core::project::FaceAnchor;
use lumap_core::warp::WarpKind;
use lumap_core::words::count;
use lumap_vision::correspondence::Correspondence;
use lumap_vision::graycode::ScanStats;
use lumap_vision::realign::{
    realign_from_dot_photos, realign_from_white_black, select_guard_spots, warp_correspondence,
    warp_room_model, GuardSpot, RealignSettings, RealignVerdict,
};
use lumap_vision::room_model::RoomModel;
use lumap_vision::shift as vision_shift;
use lumap_vision::{Gray, Rgba};
use std::path::PathBuf;
use std::sync::Arc;

/// Snapshot enabling clean single-step undo of a post-bump realignment.
#[derive(Debug, Clone)]
pub struct BumpedRealignBackup {
    projector: String,
    folder: PathBuf,
    camera: String,
    corr: Correspondence,
    white: Gray,
    black: Gray,
    valid_fraction: f64,
    mean_contrast: f64,
    applied_edit: bool,
}

/// Outcome returned by [`realign_after_bump`] and [`realign_after_bump_white_black`].
#[derive(Debug, Clone)]
pub struct BumpedRealignReport {
    /// Vision realignment diagnosis (`Unchanged`, `Repaired`, `ObjectMoved`, or `ScanAgain`).
    pub verdict: RealignVerdict,
    /// Number of surfaces refitted on the editor project (`0` unless repaired).
    pub refitted_surfaces: usize,
    /// Updated unified room model when repaired.
    pub room_model: Option<RoomModel>,
    /// Anchored faces whose mapped area fell mostly off the projector output.
    pub missing_faces: Vec<String>,
    /// Undo/scan backup when edits were applied.
    pub backup: Option<BumpedRealignBackup>,
}

/// Chooses ~24 matte, spatially spread guard spots biased toward anchored surfaces on `projector`.
pub fn select_guard_spots_for_editor(
    editor: &Editor,
    projector: &str,
    target_count: usize,
) -> Vec<GuardSpot> {
    let Some(scan) = editor.scans.get(projector) else {
        return Vec::new();
    };
    let (pw, ph) = (f64::from(scan.corr.proj_w), f64::from(scan.corr.proj_h));
    let mut polys: Vec<(String, Vec<[f64; 2]>)> = Vec::new();
    for s in &editor.project.surfaces {
        if s.output != projector {
            continue;
        }
        let Some(anchor) = &s.face_anchor else {
            continue;
        };
        let corners = match &s.warp {
            WarpKind::Quad(q) => q.corners,
            WarpKind::Bezier(b) => b.outer_quad().corners,
        };
        polys.push((
            anchor.name.clone(),
            corners.iter().map(|c| [c.x * pw, c.y * ph]).collect(),
        ));
    }
    let refs: Vec<(&str, &[[f64; 2]])> = polys
        .iter()
        .map(|(id, p)| (id.as_str(), p.as_slice()))
        .collect();
    select_guard_spots(&scan.corr, &scan.white, &scan.black, &refs, target_count)
}

/// Lists anchored face names whose corners fall off the projector frame under `proj_move`.
pub fn fallen_faces_homography(
    editor: &Editor,
    projector: &str,
    proj_move: &Homography,
) -> Vec<String> {
    let Some(out) = editor.project.output(projector) else {
        return Vec::new();
    };
    let (pw, ph) = (f64::from(out.width.max(1)), f64::from(out.height.max(1)));
    let mut fallen = Vec::new();
    for s in &editor.project.surfaces {
        if s.output != projector {
            continue;
        }
        let Some(anchor) = &s.face_anchor else {
            continue;
        };
        let q = match &s.warp {
            WarpKind::Quad(q) => q.corners,
            WarpKind::Bezier(b) => b.outer_quad().corners,
        };
        let Ok(mapped) = map_norm_quad(&q, proj_move, pw, ph) else {
            fallen.push(anchor.name.clone());
            continue;
        };
        let (mut min_x, mut max_x, mut min_y, mut max_y) = (1.0f64, 0.0f64, 1.0f64, 0.0f64);
        for p in mapped {
            min_x = min_x.min(p.x);
            max_x = max_x.max(p.x);
            min_y = min_y.min(p.y);
            max_y = max_y.max(p.y);
        }
        let area = ((max_x - min_x) * (max_y - min_y)).max(1e-6);
        let vis = ((max_x.min(1.0) - min_x.max(0.0)).max(0.0)
            * (max_y.min(1.0) - min_y.max(0.0)).max(0.0))
            / area;
        if vis < 0.05 {
            fallen.push(anchor.name.clone());
        }
    }
    fallen.sort();
    fallen.dedup();
    fallen
}

fn map_norm_pt(p: Vec2, h: &Homography, w: f64, ht: f64) -> Result<Vec2, String> {
    let q = h
        .map(Vec2::new(p.x * w, p.y * ht))
        .ok_or_else(|| "mapped point hit infinity".to_string())?;
    let out = Vec2::new(q.x / w, q.y / ht);
    out.is_finite()
        .then_some(out)
        .ok_or_else(|| "mapped point was non-finite".to_string())
}

fn map_norm_quad(q: &[Vec2; 4], h: &Homography, w: f64, ht: f64) -> Result<[Vec2; 4], String> {
    Ok([
        map_norm_pt(q[0], h, w, ht)?,
        map_norm_pt(q[1], h, w, ht)?,
        map_norm_pt(q[2], h, w, ht)?,
        map_norm_pt(q[3], h, w, ht)?,
    ])
}

/// Refits surfaces on `projector` using `proj_move` (and updates `face_anchor` with `cam_move`) in one undo step.
pub fn apply_homography_refit(
    editor: &mut Editor,
    projector: &str,
    cam_move: &Homography,
    proj_move: &Homography,
    anchored_only: bool,
) -> Result<usize, String> {
    let out = editor
        .project
        .output(projector)
        .ok_or_else(|| format!("unknown projector '{projector}'"))?;
    let (pw, ph) = (f64::from(out.width.max(1)), f64::from(out.height.max(1)));
    let (cw, ch) = editor.scans.get(projector).map_or((pw, ph), |s| {
        (
            f64::from(s.corr.cam_w.max(1)),
            f64::from(s.corr.cam_h.max(1)),
        )
    });
    let mut updates: Vec<(String, WarpKind, Option<FaceAnchor>)> = Vec::new();
    for s in &editor.project.surfaces {
        if s.output != projector {
            continue;
        }
        let is_anc = s.face_anchor.is_some()
            || editor
                .project
                .ambient
                .pieces
                .iter()
                .any(|p| p.surface == s.id);
        if anchored_only && !is_anc {
            continue;
        }
        let mut warp = s.warp.clone();
        let pts: Vec<Vec2> = match &warp {
            WarpKind::Quad(q) => q.corners.to_vec(),
            WarpKind::Bezier(b) => b.control_points.clone(),
        };
        let mapped: Vec<Vec2> = pts
            .iter()
            .map(|&p| map_norm_pt(p, proj_move, pw, ph))
            .collect::<Result<_, _>>()?;
        match &mut warp {
            WarpKind::Quad(q) => q.corners.copy_from_slice(&mapped[..4]),
            WarpKind::Bezier(b) => b.control_points = mapped,
        }
        let anchor = match &s.face_anchor {
            Some(a) => {
                let q = match &warp {
                    WarpKind::Quad(q) => q.corners,
                    WarpKind::Bezier(b) => b.outer_quad().corners,
                };
                let cam_q =
                    map_norm_quad(&a.camera_quad, cam_move, cw, ch).unwrap_or(a.camera_quad);
                Some(FaceAnchor {
                    name: a.name.clone(),
                    camera_quad: cam_q,
                    area: surface_area_norm(&q),
                })
            }
            None => None,
        };
        updates.push((s.id.clone(), warp, anchor));
    }
    let n = updates.len();
    if n > 0 {
        editor.edit(|p| {
            for (id, warp, anchor) in updates {
                if let Some(s) = p.surface_mut(&id) {
                    s.warp = warp;
                    s.face_anchor = anchor;
                }
            }
        });
    }
    editor.status = format!("Realigned {} after bump", count(n, "surface"));
    Ok(n)
}

/// Recovers from a projector/camera bump using two dot photos (`plus_now`, `minus_now`).
pub fn realign_after_bump(
    editor: &mut Editor,
    projector: &str,
    spots: &[GuardSpot],
    plus_now: &Gray,
    minus_now: &Gray,
    settings: &RealignSettings,
) -> BumpedRealignReport {
    let Some(scan) = editor.scans.get(projector) else {
        let reason = format!("No scan is loaded for projector '{projector}'; scan first.");
        return no_change_report(editor, RealignVerdict::ScanAgain { reason });
    };
    let verdict = realign_from_dot_photos(
        &scan.white,
        &scan.black,
        &scan.corr,
        spots,
        plus_now,
        minus_now,
        settings,
    );
    apply_bump_verdict(editor, projector, scan, verdict)
}

/// Fallback bump recovery using two plain photos (`now_white`, `now_black`).
pub fn realign_after_bump_white_black(
    editor: &mut Editor,
    projector: &str,
    now_white: &Gray,
    now_black: &Gray,
    settings: &RealignSettings,
) -> BumpedRealignReport {
    let Some(scan) = editor.scans.get(projector) else {
        let reason = format!("No scan is loaded for projector '{projector}'; scan first.");
        return no_change_report(editor, RealignVerdict::ScanAgain { reason });
    };
    let verdict = realign_from_white_black(
        &scan.white,
        &scan.black,
        &scan.corr,
        now_white,
        now_black,
        settings,
    );
    apply_bump_verdict(editor, projector, scan, verdict)
}

fn no_change_report(editor: &mut Editor, verdict: RealignVerdict) -> BumpedRealignReport {
    match &verdict {
        RealignVerdict::Unchanged(_) => {
            editor.status = "Projector has not moved; nothing changed".into()
        }
        RealignVerdict::ObjectMoved(_) => {
            editor.status = "An object moved in the room; map left unchanged".into()
        }
        RealignVerdict::ScanAgain { reason } => editor.status = reason.clone(),
        RealignVerdict::Repaired(_) => {}
    }
    BumpedRealignReport {
        verdict,
        refitted_surfaces: 0,
        room_model: None,
        missing_faces: Vec::new(),
        backup: None,
    }
}

fn apply_bump_verdict(
    editor: &mut Editor,
    projector: &str,
    scan: Arc<ScanData>,
    verdict: RealignVerdict,
) -> BumpedRealignReport {
    let RealignVerdict::Repaired(res) = verdict else {
        return no_change_report(editor, verdict);
    };
    let Ok(warped_model) =
        warp_room_model(&scan.room_model(), &res.camera_move, &res.projector_move)
    else {
        return no_change_report(
            editor,
            RealignVerdict::ScanAgain {
                reason: "Realigned room model failed validation; scan again.".into(),
            },
        );
    };
    let backup = BumpedRealignBackup {
        projector: projector.to_string(),
        folder: scan.folder.clone(),
        camera: scan.stats.camera.clone(),
        corr: scan.corr.clone(),
        white: scan.white.clone(),
        black: scan.black.clone(),
        valid_fraction: scan.stats.valid_fraction,
        mean_contrast: scan.stats.mean_contrast,
        applied_edit: true,
    };
    let missing = fallen_faces_homography(editor, projector, &res.projector_move);
    let refitted = match apply_homography_refit(
        editor,
        projector,
        &res.camera_move,
        &res.projector_move,
        false,
    ) {
        Ok(n) => n,
        Err(reason) => return no_change_report(editor, RealignVerdict::ScanAgain { reason }),
    };
    let (new_w, new_b) = (
        vision_shift::warp_gray(&scan.white, &res.camera_move),
        vision_shift::warp_gray(&scan.black, &res.camera_move),
    );
    let color = Rgba::from_fn(new_w.width, new_w.height, |x, y| {
        let v = new_w.get(x, y);
        [v, v, v, 255]
    });
    let stats = ScanStats {
        valid_fraction: scan.stats.valid_fraction,
        mean_contrast: scan.stats.mean_contrast,
        bits_x: 0,
        bits_y: 0,
    };
    let new_scan = ScanData::build(
        &scan.projector,
        scan.folder.clone(),
        &scan.stats.camera,
        warp_correspondence(&scan.corr, &res.camera_move, &res.projector_move),
        new_w,
        new_b,
        &color,
        &stats,
    );
    editor.scans.put(new_scan);
    BumpedRealignReport {
        verdict: RealignVerdict::Repaired(res),
        refitted_surfaces: refitted,
        room_model: Some(warped_model),
        missing_faces: missing,
        backup: Some(backup),
    }
}

/// Restores surface mappings (via one undo step) and scan data from `backup`.
pub fn restore_bumped_realign(editor: &mut Editor, backup: BumpedRealignBackup) -> bool {
    let undone = if backup.applied_edit {
        editor.undo()
    } else {
        false
    };
    let color = Rgba::from_fn(backup.white.width, backup.white.height, |x, y| {
        let v = backup.white.get(x, y);
        [v, v, v, 255]
    });
    let stats = ScanStats {
        valid_fraction: backup.valid_fraction,
        mean_contrast: backup.mean_contrast,
        bits_x: 0,
        bits_y: 0,
    };
    editor.scans.put(ScanData::build(
        &backup.projector,
        backup.folder,
        &backup.camera,
        backup.corr,
        backup.white,
        backup.black,
        &color,
        &stats,
    ));
    editor.status = "Restored pre-realignment surfaces and scan".into();
    undone
}
