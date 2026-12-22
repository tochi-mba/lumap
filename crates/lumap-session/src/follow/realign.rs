//! Homography-based post-bump realignment, undoable refit, and clean restoration.

use super::{surface_area_norm, Editor, ScanData};
use crate::scan::guard_spots::{self, GuardSource};
use crate::scan::light::ScanLight;
use crate::scan::{names, Way};
use lumap_core::camview::CameraView;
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
    photo: Rgba,
    valid_fraction: f64,
    mean_contrast: f64,
    applied_edit: bool,
    /// How the camera's picture was set upright for the photos, and what size it was before.
    view: CameraView,
    raw_size: Option<(u32, u32)>,
    /// What a person named, and where, in projector pixels.
    names: Vec<(Vec<Vec2>, String)>,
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
    /// The colour photo the carried scan is kept with (`camera.png`) when repaired: save the
    /// scan with it ([`ScanData::save`]) so that the scan on disk matches the moved surfaces.
    pub photo: Option<Rgba>,
    /// The repair's one undo step, tagged in the editor's history
    /// ([`lumap_core::undo::History::tagged`]) so that its scan can follow Undo and Redo.
    /// `None` when the repair changed nothing in the show (a camera move with no surface
    /// anchored to the camera's picture): the carried scan then has no step to follow.
    pub step: Option<u64>,
}

impl BumpedRealignBackup {
    /// The projector the backup is of.
    #[must_use]
    pub fn projector(&self) -> &str {
        &self.projector
    }

    /// The scan's colour photo before the repair, to save the restored scan with.
    #[must_use]
    pub fn photo(&self) -> &Rgba {
        &self.photo
    }
}

/// The outlines of `projector`'s anchored surfaces in its scan's projector pixels, by face name.
fn face_outlines(
    editor: &Editor,
    projector: &str,
    scan: &ScanData,
) -> Vec<(String, Vec<[f64; 2]>)> {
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
    polys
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
    let polys = face_outlines(editor, projector, &scan);
    let refs: Vec<(&str, &[[f64; 2]])> = polys
        .iter()
        .map(|(id, p)| (id.as_str(), p.as_slice()))
        .collect();
    select_guard_spots(&scan.corr, &scan.white, &scan.black, &refs, target_count)
}

/// The guard spots a put-back of `projector` lights, and where they came from: the ones its
/// scan kept (or, for a scan made before spots were kept, chosen now from its photos, see
/// [`crate::scan::guard_spots`]), each tagged with the anchored surface it falls in, topped up
/// with spots on a surface that has fewer than it needs to tell when that one object alone was
/// moved (four on a large surface, two on a small one). `None` without a scan.
#[must_use]
pub fn guard_spots_for_put_back(
    editor: &Editor,
    projector: &str,
) -> Option<(Vec<GuardSpot>, GuardSource)> {
    let scan = editor.scans.get(projector)?;
    let (mut spots, from) =
        guard_spots::spots_for_check(&scan.stats.guards, &scan.corr, &scan.white, &scan.black);
    let faces = face_outlines(editor, projector, &scan);
    for spot in &mut spots {
        spot.face_id = faces
            .iter()
            .find(|(_, poly)| inside(spot.proj, poly))
            .map(|(name, _)| name.clone());
    }
    let (pw, ph) = (f64::from(scan.corr.proj_w), f64::from(scan.corr.proj_h));
    // Dots this far apart never run into each other (three dot radii, as `dot_patterns` draws).
    let apart = 3.0 * (pw.max(ph) / 120.0).clamp(5.0, 24.0);
    for (name, poly) in &faces {
        let want = if polygon_area(poly) / (pw * ph).max(1.0) >= 0.05 {
            4
        } else {
            2
        };
        let have = spots
            .iter()
            .filter(|s| s.face_id.as_deref() == Some(name.as_str()))
            .count();
        if have >= want {
            continue;
        }
        let extra = select_guard_spots(
            &scan.corr,
            &scan.white,
            &scan.black,
            &[(name.as_str(), poly.as_slice())],
            want,
        );
        for e in extra {
            let fits = e.face_id.as_deref() == Some(name.as_str())
                && spots.iter().all(|s| s.proj.distance(e.proj) >= apart);
            let short = spots
                .iter()
                .filter(|s| s.face_id.as_deref() == Some(name.as_str()))
                .count()
                < want;
            if fits && short {
                spots.push(e);
            }
        }
    }
    Some((spots, from))
}

fn inside(p: Vec2, poly: &[[f64; 2]]) -> bool {
    let mut inside = false;
    let mut j = poly.len().wrapping_sub(1);
    for i in 0..poly.len() {
        let ((xi, yi), (xj, yj)) = ((poly[i][0], poly[i][1]), (poly[j][0], poly[j][1]));
        if (yi > p.y) != (yj > p.y) && p.x < (xj - xi) * (p.y - yi) / (yj - yi + 1e-12) + xi {
            inside = !inside;
        }
        j = i;
    }
    inside
}

fn polygon_area(poly: &[[f64; 2]]) -> f64 {
    let n = poly.len();
    (0..n)
        .map(|i| {
            let (a, b) = (poly[i], poly[(i + 1) % n]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum::<f64>()
        .abs()
        * 0.5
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
    refit(editor, projector, (cam_move, proj_move), anchored_only, &[]).map(|(n, _)| n)
}

/// [`apply_homography_refit`], showing the ambient pieces `revive` again in the same step:
/// how many surfaces changed, and the step's tag in the history. Records no step at all when
/// nothing would change (a camera move with no anchored surface, say).
fn refit(
    editor: &mut Editor,
    projector: &str,
    (cam_move, proj_move): (&Homography, &Homography),
    anchored_only: bool,
    revive: &[String],
) -> Result<(usize, Option<u64>), String> {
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
        // A projector that did not move (the camera did) leaves every point exactly where it
        // was, not a rounding away.
        let moved = pts.iter().zip(&mapped).any(|(a, b)| a.distance(*b) > STILL);
        if moved {
            match &mut warp {
                WarpKind::Quad(q) => q.corners.copy_from_slice(&mapped[..4]),
                WarpKind::Bezier(b) => b.control_points = mapped,
            }
        }
        let anchor = s.face_anchor.as_ref().map(|a| {
            let q = match &warp {
                WarpKind::Quad(q) => q.corners,
                WarpKind::Bezier(b) => b.outer_quad().corners,
            };
            let cam_q = map_norm_quad(&a.camera_quad, cam_move, cw, ch).unwrap_or(a.camera_quad);
            let still = a
                .camera_quad
                .iter()
                .zip(&cam_q)
                .all(|(p, q)| p.distance(*q) <= STILL);
            FaceAnchor {
                name: a.name.clone(),
                camera_quad: if still { a.camera_quad } else { cam_q },
                area: if moved { surface_area_norm(&q) } else { a.area },
            }
        });
        if warp != s.warp || anchor != s.face_anchor {
            updates.push((s.id.clone(), warp, anchor));
        }
    }
    let revived = editor
        .project
        .ambient
        .pieces
        .iter()
        .any(|pc| !pc.visible && revive.contains(&pc.id));
    let n = updates.len();
    let mut step = None;
    if n > 0 || revived {
        let done = editor.edit_repair("Put the picture back", |p| {
            for (id, warp, anchor) in updates {
                if let Some(s) = p.surface_mut(&id) {
                    s.follow(warp);
                    s.face_anchor = anchor;
                }
            }
            for pc in &mut p.ambient.pieces {
                if revive.contains(&pc.id) {
                    pc.visible = true;
                }
            }
        });
        if !done {
            return Err(
                "A show is running: the surfaces cannot move now. Stop the show, then \
                 put the picture back."
                    .into(),
            );
        }
        // Something changed, so the step just recorded is this one.
        step = editor.history.tag_top();
    }
    editor.status = format!("Realigned {} after bump", count(n, "surface"));
    Ok((n, step))
}

/// Normalised distance under which a point carried by a move counts as not moved.
const STILL: f64 = 1e-9;

/// Recovers from a projector/camera bump using two dot photos (`plus_now`, `minus_now`).
/// [`solve_put_back`] and [`apply_put_back`] in one go, on this thread.
pub fn realign_after_bump(
    editor: &mut Editor,
    projector: &str,
    spots: &[GuardSpot],
    plus_now: &Gray,
    minus_now: &Gray,
    settings: &RealignSettings,
) -> BumpedRealignReport {
    let Some((scan, (taken, way))) = in_use(editor, projector) else {
        let reason = format!("No scan is loaded for projector '{projector}'; scan first.");
        return no_change_report(editor, RealignVerdict::ScanAgain { reason });
    };
    let photos = (plus_now, minus_now);
    let solved = solve_put_back_of(&scan, (&taken, way), spots, photos, settings);
    apply_put_back(editor, projector, &taken, solved)
}

/// `projector`'s scan in use, and the same as it was taken with the way to it.
fn in_use(editor: &Editor, projector: &str) -> Option<(Arc<ScanData>, (Arc<ScanData>, Way))> {
    let scan = editor.scans.get(projector)?;
    let taken = editor.scans.to_add_to(projector, scan.stats.view)?;
    Some((scan, taken))
}

/// Fallback bump recovery using two plain photos (`now_white`, `now_black`).
pub fn realign_after_bump_white_black(
    editor: &mut Editor,
    projector: &str,
    now_white: &Gray,
    now_black: &Gray,
    settings: &RealignSettings,
) -> BumpedRealignReport {
    let Some((scan, (taken, way))) = in_use(editor, projector) else {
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
    let solved = carry(&taken, way, verdict);
    apply_put_back(editor, projector, &taken, solved)
}

/// What a put-back worked out that takes long (the solve, and for a repair the scan carried to
/// where the projector and the camera are now): made by [`solve_put_back`], which needs no
/// editor and runs on a worker thread, and taken in by [`apply_put_back`].
#[derive(Debug)]
pub struct PutBackSolved {
    /// What the two photos said.
    pub verdict: RealignVerdict,
    carried: Option<Carried>,
}

/// The scan and the room model carried by a repair, with the colour photos to keep them with.
#[derive(Debug)]
struct Carried {
    scan: ScanData,
    room_model: RoomModel,
    photo: Rgba,
    old_photo: Rgba,
}

/// The slow half of a put-back, for a worker thread: what moved, from the dot photos, and for
/// a repair the scan made again where things are now. Changes nothing. For a scan in use as it
/// was taken; see [`solve_put_back_of`].
#[must_use]
pub fn solve_put_back(
    scan: &ScanData,
    spots: &[GuardSpot],
    plus_now: &Gray,
    minus_now: &Gray,
    settings: &RealignSettings,
) -> PutBackSolved {
    let photos = (plus_now, minus_now);
    solve_put_back_of(scan, (scan, Way::SAME), spots, photos, settings)
}

/// [`solve_put_back`] with the camera's picture turned or cut since the scan: the photos (dots,
/// then dark dots) are compared with `scan`, the one in use, and the repair is made on the scan
/// as it was `taken`, by the way to it (see [`crate::scan::ScanStore::to_add_to`]), so that
/// what a cut took off is not lost when the repaired one is written.
#[must_use]
pub fn solve_put_back_of(
    scan: &ScanData,
    (taken, way): (&ScanData, Way),
    spots: &[GuardSpot],
    (plus_now, minus_now): (&Gray, &Gray),
    settings: &RealignSettings,
) -> PutBackSolved {
    let verdict = realign_from_dot_photos(
        &scan.white,
        &scan.black,
        &scan.corr,
        spots,
        plus_now,
        minus_now,
        settings,
    );
    carry(taken, way, verdict)
}

/// `scan`, as it was taken, carried by what `verdict` says moved in the picture that `way`
/// leads from.
fn carry(scan: &ScanData, way: Way, verdict: RealignVerdict) -> PutBackSolved {
    let RealignVerdict::Repaired(res) = &verdict else {
        return PutBackSolved {
            verdict,
            carried: None,
        };
    };
    let carried = way.motion(&res.camera_move).and_then(|camera_move| {
        let room = warp_room_model(&scan.room_model(), &camera_move, &res.projector_move).ok()?;
        Some((camera_move, room))
    });
    let Some((camera_move, room_model)) = carried else {
        return PutBackSolved {
            verdict: RealignVerdict::ScanAgain {
                reason: "Realigned room model failed validation; scan again.".into(),
            },
            carried: None,
        };
    };
    let (new_w, new_b) = (
        vision_shift::warp_gray(&scan.white, &camera_move),
        vision_shift::warp_gray(&scan.black, &camera_move),
    );
    let old_photo = camera_png(scan).unwrap_or_else(|| grey_photo(&scan.white));
    let photo = if is_still(&camera_move, &new_w) {
        old_photo.clone()
    } else if (old_photo.width, old_photo.height) == (new_w.width, new_w.height) {
        warp_rgba(&old_photo, &camera_move)
    } else {
        grey_photo(&new_w)
    };
    let stats = ScanStats {
        valid_fraction: scan.stats.valid_fraction,
        mean_contrast: scan.stats.mean_contrast,
        bits_x: 0,
        bits_y: 0,
    };
    let light = carried_light(scan, &camera_move);
    let mut new_scan = ScanData::build(
        &scan.projector,
        scan.folder.clone(),
        &scan.stats.camera,
        warp_correspondence(&scan.corr, &camera_move, &res.projector_move),
        new_w,
        new_b,
        &photo,
        &stats,
    );
    if light.is_known() {
        new_scan.set_light(light);
    }
    new_scan.taken_through(scan.stats.view, scan.stats.raw_size);
    // What a person named keeps its name where the projector's light finds it now.
    names::carry(scan, &new_scan, &photo, |p| {
        res.projector_move.map(p).unwrap_or(p)
    });
    PutBackSolved {
        verdict,
        carried: Some(Carried {
            scan: new_scan,
            room_model,
            photo,
            old_photo,
        }),
    }
}

/// The scan's direct light and glow carried by the camera's move, as its white and black
/// photos are: what the decoder measured stays with the place in the room it was measured on.
/// Not known when the scan had none, or had them for another camera size.
fn carried_light(scan: &ScanData, camera_move: &Homography) -> ScanLight {
    let size = (scan.corr.cam_w, scan.corr.cam_h);
    let fits = |g: &Gray| (g.width, g.height) == size;
    if !scan.light.is_known() || !fits(&scan.light.direct) {
        return ScanLight::default();
    }
    if is_still(camera_move, &scan.light.direct) {
        return scan.light.clone();
    }
    let glow = if scan.light.glow_for(size).is_some() {
        // A mask stays a mask: the warp's soft edges are cut back to in or out.
        let soft = vision_shift::warp_gray(&scan.light.glow, camera_move);
        Gray::from_fn(soft.width, soft.height, |x, y| {
            if soft.get(x, y) >= 128 {
                255
            } else {
                0
            }
        })
    } else {
        Gray::default()
    };
    ScanLight {
        direct: vision_shift::warp_gray(&scan.light.direct, camera_move),
        glow,
        // The readings are new, so their old errors do not carry: they fall back to the band.
        ..ScanLight::default()
    }
}

/// The scan's colour photo (`camera.png`), set upright as the scan is, when its folder has one.
fn camera_png(scan: &ScanData) -> Option<Rgba> {
    if scan.folder.as_os_str().is_empty() {
        return None;
    }
    scan.camera_rgba().ok()
}

fn grey_photo(g: &Gray) -> Rgba {
    Rgba::from_fn(g.width, g.height, |x, y| {
        let v = g.get(x, y);
        [v, v, v, 255]
    })
}

/// True when `h` moves no corner of `g`'s picture by a thousandth of a pixel.
fn is_still(h: &Homography, g: &Gray) -> bool {
    let (w, ht) = (f64::from(g.width), f64::from(g.height));
    [(0.0, 0.0), (w, 0.0), (w, ht), (0.0, ht)]
        .iter()
        .all(|&(x, y)| {
            let p = Vec2::new(x, y);
            h.map(p).is_some_and(|q| q.distance(p) < 1e-3)
        })
}

/// A colour photo carried by the camera's move, channel by channel.
fn warp_rgba(src: &Rgba, h: &Homography) -> Rgba {
    let channel = |c: usize| {
        let g = Gray::from_fn(src.width, src.height, |x, y| src.get(x, y)[c]);
        vision_shift::warp_gray(&g, h)
    };
    let (r, g, b) = (channel(0), channel(1), channel(2));
    Rgba::from_fn(src.width, src.height, |x, y| {
        [r.get(x, y), g.get(x, y), b.get(x, y), 255]
    })
}

fn no_change_report(editor: &mut Editor, verdict: RealignVerdict) -> BumpedRealignReport {
    match &verdict {
        RealignVerdict::Unchanged(_) => {
            editor.status = "Projector has not moved; nothing changed".into();
        }
        RealignVerdict::ObjectMoved(_) => {
            editor.status = "An object moved in the room; map left unchanged".into();
        }
        RealignVerdict::ScanAgain { reason } => editor.status.clone_from(reason),
        RealignVerdict::Repaired(_) => {}
    }
    BumpedRealignReport {
        verdict,
        refitted_surfaces: 0,
        room_model: None,
        missing_faces: Vec::new(),
        backup: None,
        photo: None,
        step: None,
    }
}

/// The quick half of a put-back, on the editor's thread: a repair moves every surface of
/// `projector` (curved meshes stay curved: every control point is carried) in one undo step
/// and puts the carried scan in place of `scan`; anything else changes nothing. `scan` must be
/// the one `solved` was carried from: the projector's scan as it was taken.
pub fn apply_put_back(
    editor: &mut Editor,
    projector: &str,
    scan: &ScanData,
    solved: PutBackSolved,
) -> BumpedRealignReport {
    apply_put_back_reviving(editor, projector, scan, solved, &[])
}

/// [`apply_put_back`], showing the ambient pieces `revive` (those a moved-projector alert
/// stopped) again in the same undo step when it repairs.
pub fn apply_put_back_reviving(
    editor: &mut Editor,
    projector: &str,
    scan: &ScanData,
    solved: PutBackSolved,
    revive: &[String],
) -> BumpedRealignReport {
    let PutBackSolved { verdict, carried } = solved;
    let (RealignVerdict::Repaired(res), Some(carried)) = (verdict.clone(), carried) else {
        return no_change_report(editor, verdict);
    };
    let missing = fallen_faces_homography(editor, projector, &res.projector_move);
    let (refitted, step) = match refit(
        editor,
        projector,
        (&res.camera_move, &res.projector_move),
        false,
        revive,
    ) {
        Ok(n) => n,
        Err(reason) => return no_change_report(editor, RealignVerdict::ScanAgain { reason }),
    };
    let backup = BumpedRealignBackup {
        projector: projector.to_string(),
        folder: scan.folder.clone(),
        camera: scan.stats.camera.clone(),
        corr: scan.corr.clone(),
        white: scan.white.clone(),
        black: scan.black.clone(),
        photo: carried.old_photo,
        valid_fraction: scan.stats.valid_fraction,
        mean_contrast: scan.stats.mean_contrast,
        applied_edit: step.is_some(),
        view: scan.stats.view,
        raw_size: scan.stats.raw_size,
        names: names::areas(scan),
    };
    editor.scans.put_again(carried.scan);
    BumpedRealignReport {
        verdict: RealignVerdict::Repaired(res),
        refitted_surfaces: refitted,
        room_model: Some(carried.room_model),
        missing_faces: missing,
        backup: Some(backup),
        photo: Some(carried.photo),
        step,
    }
}

/// The scan as it was before a repair, made again from `backup`. Heavy (seconds at 1080p):
/// call it on a worker thread, then [`restore_with_scan`].
#[must_use]
pub fn backup_scan(backup: &BumpedRealignBackup) -> ScanData {
    let stats = ScanStats {
        valid_fraction: backup.valid_fraction,
        mean_contrast: backup.mean_contrast,
        bits_x: 0,
        bits_y: 0,
    };
    let mut scan = ScanData::build(
        &backup.projector,
        backup.folder.clone(),
        &backup.camera,
        backup.corr.clone(),
        backup.white.clone(),
        backup.black.clone(),
        &backup.photo,
        &stats,
    );
    scan.taken_through(backup.view, backup.raw_size);
    names::give(&scan, backup.names.clone(), &backup.photo);
    scan
}

/// Takes a repair back: its one undo step, and `scan` (from [`backup_scan`]) in place of the
/// carried one. When the step cannot be undone (live, with a show running) nothing changes and
/// it returns false.
pub fn restore_with_scan(editor: &mut Editor, applied_edit: bool, scan: ScanData) -> bool {
    if applied_edit && !editor.undo() {
        editor.status = "The picture could not be taken back now: nothing changed".into();
        return false;
    }
    editor.scans.put_again(scan);
    editor.status = "Restored pre-realignment surfaces and scan".into();
    true
}

/// Restores surface mappings (via one undo step) and scan data from `backup`.
#[allow(clippy::needless_pass_by_value)] // Takes the backup: it is used up.
pub fn restore_bumped_realign(editor: &mut Editor, backup: BumpedRealignBackup) -> bool {
    let scan = backup_scan(&backup);
    restore_with_scan(editor, backup.applied_edit, scan)
}

impl BumpedRealignBackup {
    /// True when the repair moved surfaces, so taking it back undoes one step.
    #[must_use]
    pub fn applied_edit(&self) -> bool {
        self.applied_edit
    }
}
