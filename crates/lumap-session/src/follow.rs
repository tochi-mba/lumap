//! Ambient follows a moved projector: periodic quiet checks, silent auto re-fit for
//! `2..=20 px` slides, and alert + Redesign wizard for larger shifts or lost room faces.

use super::scan::ScanData;
use super::Editor;
use lumap_core::geom::Vec2;
use lumap_core::project::FaceAnchor;
use lumap_core::warp::WarpKind;
use lumap_core::words::count;
use lumap_vision::correspondence::Correspondence;
use lumap_vision::follow::{
    apply_refit_shift, classify_slide, propose_redesign, CandidateFace, RedesignProposal,
    SlideVerdict,
};
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// Periodic background check interval while an ambient scene is running.
pub const WATCH_EVERY: Duration = Duration::from_mins(3);

/// Alert surfaced in the GUI (and on the wall status) when a projector moves > 20 px or drops a face.
#[derive(Debug, Clone, PartialEq)]
pub struct MovedAlert {
    /// Projector id that moved.
    pub projector: String,
    /// Measured projector-space slide in pixels (`+` right).
    pub dx_proj: f64,
    /// Measured projector-space slide in pixels (`+` down).
    pub dy_proj: f64,
    /// Total shift magnitude in projector pixels.
    pub px: f64,
    /// Names of anchored room faces that fell off the lit view.
    pub missing_faces: Vec<String>,
    /// Piece ids automatically stopped because their surface fell off.
    pub stopped_pieces: Vec<String>,
    /// Ranked candidate face re-placements for each stopped piece.
    pub proposals: Vec<RedesignProposal>,
    /// True once the user opens the GUI Redesign wizard.
    pub wizard_open: bool,
}

/// Periodic timer state tracking when each scanned projector was last checked during ambient.
#[derive(Debug, Default)]
pub struct FollowWatch {
    /// Next check instant when ambient is active and scanned projectors are open.
    pub next_check: Option<Instant>,
    /// Which projector's turn it is to be checked (counts up; taken modulo how many there are).
    pub turn: usize,
    /// Per projector, the scan (its address in memory) and the slide its surfaces already
    /// follow, in projector pixels.
    pub followed: HashMap<String, (usize, (f64, f64))>,
    /// The slide an alert stands for (projector, scan, slide): settled once the alert is
    /// answered, whichever way.
    pub pending: Option<(String, usize, (f64, f64))>,
}

impl FollowWatch {
    /// True when a quiet check is due: `active` while the ambient scene is on the wall. The
    /// first check comes [`WATCH_EVERY`] after the scene came up, and the next that long after
    /// each; a scene that goes away starts the wait again.
    pub fn due(&mut self, active: bool, now: Instant) -> bool {
        if !active {
            self.next_check = None;
            return false;
        }
        match self.next_check {
            None => {
                self.next_check = Some(now + WATCH_EVERY);
                false
            }
            Some(at) if now >= at => {
                self.next_check = Some(now + WATCH_EVERY);
                true
            }
            Some(_) => false,
        }
    }

    /// The part of a measured `total` slide of `projector` (projector pixels, against the scan
    /// `scan_id` names) not already followed: a check measures against the scan, and the
    /// surfaces were moved once already for what an earlier check found.
    #[must_use]
    pub fn unfollowed(&self, projector: &str, scan_id: usize, total: (f64, f64)) -> (f64, f64) {
        match self.followed.get(projector) {
            Some(&(id, (dx, dy))) if id == scan_id => (total.0 - dx, total.1 - dy),
            _ => total,
        }
    }

    /// Remembers that `projector`'s surfaces now follow a `total` slide against scan `scan_id`.
    pub fn followed_now(&mut self, projector: &str, scan_id: usize, total: (f64, f64)) {
        self.followed
            .insert(projector.to_string(), (scan_id, total));
    }
}

/// How far `projector`'s picture slid in its own pixels (`out` is its size), from how far its
/// light moved in the camera's picture (`dx_cam`, `dy_cam`): the scan's camera-to-projector map
/// `corr`, differenced across the box it lights (`lit`), turns one into the other. `None` when
/// the map has nothing to measure with there.
#[must_use]
pub fn projector_slide(
    corr: &Correspondence,
    lit: Option<[u32; 4]>,
    dx_cam: f64,
    dy_cam: f64,
    out: (u32, u32),
) -> Option<(f64, f64)> {
    const STEP: u32 = 4;
    let [left, top, right, bottom] = lit.unwrap_or([0, 0, corr.cam_w, corr.cam_h]);
    let stride = (right.saturating_sub(left).max(bottom.saturating_sub(top)) / 24).max(1) as usize;
    let (mut xx, mut xy, mut yx, mut yy, mut n) = (0.0, 0.0, 0.0, 0.0, 0u32);
    let step = f64::from(STEP);
    for y in (top..bottom).step_by(stride) {
        for x in (left..right).step_by(stride) {
            let (Some(p), Some(across), Some(down)) =
                (corr.get(x, y), corr.get(x + STEP, y), corr.get(x, y + STEP))
            else {
                continue;
            };
            xx += (across.x - p.x) / step;
            yx += (across.y - p.y) / step;
            xy += (down.x - p.x) / step;
            yy += (down.y - p.y) / step;
            n += 1;
        }
    }
    if n == 0 {
        return None;
    }
    let n = f64::from(n);
    let (xx, xy, yx, yy) = (xx / n, xy / n, yx / n, yy / n);
    let sx = f64::from(out.0) / f64::from(corr.proj_w.max(1));
    let sy = f64::from(out.1) / f64::from(corr.proj_h.max(1));
    Some((
        (xx * dx_cam + xy * dy_cam) * sx,
        (yx * dx_cam + yy * dy_cam) * sy,
    ))
}

/// The anchored surfaces of `projector` (a room face, or a piece of the ambient scene) whose
/// middle a slide of `(dx_proj, dy_proj)` projector pixels pushes off its picture: their faces
/// are no longer lit, so moving them back cannot follow the room. Named by their face,
/// or by the surface when it has none.
#[must_use]
pub fn fallen_faces(editor: &Editor, projector: &str, dx_proj: f64, dy_proj: f64) -> Vec<String> {
    let Some(out) = editor.project.output(projector) else {
        return Vec::new();
    };
    let sx = dx_proj / f64::from(out.width.max(1));
    let sy = dy_proj / f64::from(out.height.max(1));
    let p = &editor.project;
    p.surfaces
        .iter()
        .filter(|s| s.output == projector)
        .filter(|s| s.face_anchor.is_some() || p.ambient.pieces.iter().any(|pc| pc.surface == s.id))
        .filter(|s| {
            let corners = match &s.warp {
                WarpKind::Quad(q) => q.corners,
                WarpKind::Bezier(b) => b.outer_quad().corners,
            };
            // Where its middle lands now: off the picture, the face is gone from it.
            let (x, y) = corners
                .iter()
                .fold((0.0, 0.0), |(x, y), c| (x + c.x / 4.0, y + c.y / 4.0));
            let (x, y) = (x - sx, y - sy);
            !(0.0..=1.0).contains(&x) || !(0.0..=1.0).contains(&y)
        })
        .map(|s| {
            s.face_anchor
                .as_ref()
                .map_or_else(|| s.id.clone(), |a| a.name.clone())
        })
        .collect()
}

/// Outcome of evaluating a projector's slide during ambient follow.
#[derive(Debug, Clone, PartialEq)]
pub enum FollowOutcome {
    /// Slide < 2 px: nothing changed.
    Unchanged,
    /// Slide 2..=20 px: surfaces were shifted silently onto their anchors with no alert.
    AutoRefitted {
        /// Number of anchored surfaces updated.
        surfaces: usize,
        /// Shift distance in projector pixels.
        px: f64,
    },
    /// Slide > 20 px or missing face: alert raised and affected pieces stopped.
    Alerted(MovedAlert),
}

/// Extracts ranked [`CandidateFace`]s from a projector's scan suggestions and focus data.
#[must_use]
pub fn candidates_from_scan(scan: &ScanData) -> Vec<CandidateFace> {
    let pw = f64::from(scan.photo.width.max(1));
    let ph = f64::from(scan.photo.height.max(1));
    scan.found
        .iter()
        .enumerate()
        .filter_map(|(i, sug)| {
            if sug.points.len() < 3 {
                return None;
            }
            let proj_quad = if sug.points.len() == 4 {
                [
                    Vec2::new(sug.points[0].x / pw, sug.points[0].y / ph),
                    Vec2::new(sug.points[1].x / pw, sug.points[1].y / ph),
                    Vec2::new(sug.points[2].x / pw, sug.points[2].y / ph),
                    Vec2::new(sug.points[3].x / pw, sug.points[3].y / ph),
                ]
            } else {
                let mut min_x = f64::INFINITY;
                let mut min_y = f64::INFINITY;
                let mut max_x = f64::NEG_INFINITY;
                let mut max_y = f64::NEG_INFINITY;
                for p in &sug.points {
                    min_x = min_x.min(p.x);
                    min_y = min_y.min(p.y);
                    max_x = max_x.max(p.x);
                    max_y = max_y.max(p.y);
                }
                [
                    Vec2::new(min_x / pw, min_y / ph),
                    Vec2::new(max_x / pw, min_y / ph),
                    Vec2::new(max_x / pw, max_y / ph),
                    Vec2::new(min_x / pw, max_y / ph),
                ]
            };
            let area = surface_area_norm(&proj_quad).clamp(0.01, 1.0);
            Some(CandidateFace {
                name: format!("face-{}", i + 1),
                proj_quad,
                area,
                sharpness: 0.85,
                flatness: scan
                    .stretch
                    .get(i)
                    .and_then(|s| *s)
                    .map_or(0.9, |st| (1.0 / st.max(1.0)).clamp(0.1, 1.0)),
            })
        })
        .collect()
}

fn surface_area_norm(quad: &[Vec2; 4]) -> f64 {
    let mut sum = 0.0;
    for i in 0..4 {
        let a = quad[i];
        let b = quad[(i + 1) % 4];
        sum += a.x * b.y - b.x * a.y;
    }
    (sum.abs() * 0.5).clamp(0.001, 1.0)
}

/// Evaluates a projector slide `(dx_proj, dy_proj)` against anchored ambient pieces:
/// - `< 2 px`: [`FollowOutcome::Unchanged`]
/// - `2..=20 px` with all faces kept: silently shifts anchored surfaces in-place
/// - `> 20 px` or non-empty `missing_faces`: stops affected ambient pieces and builds [`MovedAlert`].
pub fn evaluate_slide(
    editor: &mut Editor,
    projector: &str,
    dx_proj: f64,
    dy_proj: f64,
    missing_faces: Vec<String>,
    candidates: &[CandidateFace],
) -> FollowOutcome {
    match classify_slide(dx_proj, dy_proj, missing_faces) {
        SlideVerdict::Still { .. } => FollowOutcome::Unchanged,
        SlideVerdict::AutoRefit {
            dx_proj,
            dy_proj,
            px,
        } => {
            let Some(out) = editor.project.output(projector) else {
                return FollowOutcome::Unchanged;
            };
            let (pw, ph) = (out.width, out.height);
            let mut moved_ids = Vec::new();
            editor.edit(|p| {
                for s in &mut p.surfaces {
                    if s.output != projector {
                        continue;
                    }
                    let anchored = s.face_anchor.is_some()
                        || p.ambient.pieces.iter().any(|piece| piece.surface == s.id);
                    if !anchored {
                        continue;
                    }
                    let mut corners = match &s.warp {
                        WarpKind::Quad(q) => q.corners,
                        WarpKind::Bezier(b) => b.outer_quad().corners,
                    };
                    apply_refit_shift(&mut corners, dx_proj, dy_proj, pw, ph);
                    s.warp = WarpKind::Quad(lumap_core::warp::Quad { corners });
                    moved_ids.push(s.id.clone());
                }
            });
            FollowOutcome::AutoRefitted {
                surfaces: moved_ids.len(),
                px,
            }
        }
        SlideVerdict::Alert {
            dx_proj,
            dy_proj,
            px,
            missing_faces,
        } => {
            let mut affected_pieces = Vec::new();
            let mut piece_specs = Vec::new();
            for piece in &editor.project.ambient.pieces {
                let Some(s) = editor.project.surface(&piece.surface) else {
                    continue;
                };
                if s.output != projector {
                    continue;
                }
                let q = match &s.warp {
                    WarpKind::Quad(q) => q.corners,
                    WarpKind::Bezier(b) => b.outer_quad().corners,
                };
                affected_pieces.push(piece.id.clone());
                piece_specs.push((piece.id.clone(), s.id.clone(), surface_area_norm(&q)));
            }
            if !affected_pieces.is_empty() {
                let to_stop = affected_pieces.clone();
                editor.edit_ambient(|p| {
                    for piece in &mut p.ambient.pieces {
                        if to_stop.contains(&piece.id) {
                            piece.visible = false;
                        }
                    }
                });
            }
            let proposals = propose_redesign(&piece_specs, candidates);
            let alert = MovedAlert {
                projector: projector.to_string(),
                dx_proj,
                dy_proj,
                px,
                missing_faces,
                stopped_pieces: affected_pieces,
                proposals,
                wizard_open: false,
            };
            editor.status = format!(
                "Projector {} moved {:.0} px: Re-fit, Redesign or Ignore",
                alert.projector, alert.px
            );
            FollowOutcome::Alerted(alert)
        }
    }
}

/// Applies the user's choice `"Re-fit"` from a [`MovedAlert`]: shifts surfaces by `(-dx, -dy)`
/// and re-enables stopped ambient pieces.
pub fn refit_from_alert(editor: &mut Editor, alert: &MovedAlert) {
    let Some(out) = editor.project.output(&alert.projector) else {
        return;
    };
    let (pw, ph) = (out.width, out.height);
    let (dx, dy) = (alert.dx_proj, alert.dy_proj);
    let pieces = alert.stopped_pieces.clone();
    let proj = alert.projector.clone();
    editor.edit(|p| {
        for s in &mut p.surfaces {
            if s.output != proj {
                continue;
            }
            let is_ambient = p.ambient.pieces.iter().any(|pc| pc.surface == s.id);
            if !is_ambient && s.face_anchor.is_none() {
                continue;
            }
            let mut corners = match &s.warp {
                WarpKind::Quad(q) => q.corners,
                WarpKind::Bezier(b) => b.outer_quad().corners,
            };
            apply_refit_shift(&mut corners, dx, dy, pw, ph);
            s.warp = WarpKind::Quad(lumap_core::warp::Quad { corners });
        }
        for pc in &mut p.ambient.pieces {
            if pieces.contains(&pc.id) {
                pc.visible = true;
            }
        }
    });
    editor.status = format!("Re-fitted {} ambient surfaces", alert.projector);
}

/// Applies `"Apply redesign"` from a [`MovedAlert`]: warps each affected surface onto its proposed
/// candidate face, updates `face_anchor`, and re-enables stopped pieces.
pub fn apply_redesign(editor: &mut Editor, alert: &MovedAlert) {
    let proposals = alert.proposals.clone();
    let stopped = alert.stopped_pieces.clone();
    editor.edit(|p| {
        for prop in &proposals {
            if let Some(s) = p.surface_mut(&prop.surface_id) {
                s.warp = WarpKind::Quad(lumap_core::warp::Quad {
                    corners: prop.target_quad,
                });
                s.face_anchor = Some(FaceAnchor {
                    name: prop.target_face.clone(),
                    camera_quad: prop.target_quad,
                    area: surface_area_norm(&prop.target_quad),
                });
            }
        }
        for pc in &mut p.ambient.pieces {
            if stopped.contains(&pc.id) {
                pc.visible = true;
            }
        }
    });
    editor.status = format!(
        "Redesigned {placements}",
        placements = count(proposals.len(), "ambient placement")
    );
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::project::{demo_project, Piece};
    use lumap_core::warp::Quad;

    #[test]
    fn a_check_is_due_every_few_minutes_while_the_scene_is_up() {
        let mut w = FollowWatch::default();
        let t0 = Instant::now();
        // Not before the scene has been up a while, and not at all while it is away.
        assert!(!w.due(true, t0));
        assert!(!w.due(true, t0 + WATCH_EVERY / 2));
        assert!(w.due(true, t0 + WATCH_EVERY));
        assert!(!w.due(true, t0 + WATCH_EVERY + Duration::from_secs(1)));
        assert!(!w.due(false, t0 + WATCH_EVERY * 3));
        assert_eq!(
            w.next_check, None,
            "the scene went away: the wait starts again"
        );
        assert!(!w.due(true, t0 + WATCH_EVERY * 3));
        assert!(w.due(true, t0 + WATCH_EVERY * 4));
    }

    #[test]
    fn a_slide_already_followed_is_not_followed_twice() {
        let mut w = FollowWatch::default();
        assert_eq!(w.unfollowed("left", 1, (12.0, -3.0)), (12.0, -3.0));
        w.followed_now("left", 1, (12.0, -3.0));
        assert_eq!(w.unfollowed("left", 1, (12.0, -3.0)), (0.0, 0.0));
        assert_eq!(w.unfollowed("left", 1, (15.0, -3.0)), (3.0, 0.0));
        // A new scan measures from scratch; another projector has followed nothing.
        assert_eq!(w.unfollowed("left", 2, (15.0, -3.0)), (15.0, -3.0));
        assert_eq!(w.unfollowed("right", 1, (4.0, 0.0)), (4.0, 0.0));
    }

    /// A map that lights camera pixels 40..160 across and 20..100 down with a 160 by 90
    /// projector: 4/3 projector pixels a camera pixel across, 9/8 down.
    fn linear_map() -> Correspondence {
        let (cw, ch) = (200u32, 120u32);
        let mut proj = vec![[f32::NAN; 2]; (cw * ch) as usize];
        for y in 20..100 {
            for x in 40..160 {
                proj[(y * cw + x) as usize] =
                    [(x - 40) as f32 * 4.0 / 3.0, (y - 20) as f32 * 9.0 / 8.0];
            }
        }
        Correspondence {
            cam_w: cw,
            cam_h: ch,
            proj_w: 160,
            proj_h: 90,
            proj,
            confidence: vec![255; (cw * ch) as usize],
            band: Vec::new(),
        }
    }

    #[test]
    fn a_slide_in_the_camera_is_turned_into_projector_pixels_through_the_scan() {
        let corr = linear_map();
        let lit = Some([40, 20, 160, 100]);
        let (dx, dy) = projector_slide(&corr, lit, 9.0, -4.0, (160, 90)).unwrap();
        assert!((dx - 12.0).abs() < 1e-3, "{dx}");
        assert!((dy + 4.5).abs() < 1e-3, "{dy}");
        // The projector's own size scales it to the output's pixels.
        let (dx, _) = projector_slide(&corr, lit, 9.0, 0.0, (1920, 1080)).unwrap();
        assert!((dx - 144.0).abs() < 1e-2, "{dx}");
        // Nothing mapped there: nothing to measure with.
        assert!(projector_slide(&corr, Some([0, 0, 30, 10]), 9.0, 0.0, (160, 90)).is_none());
    }

    fn editor_with_a_piece() -> Editor {
        let mut p = demo_project();
        let src = p.sources[0].id.clone();
        let s = p.surfaces.iter_mut().find(|s| s.id == "wall-left").unwrap();
        s.warp = WarpKind::Quad(Quad {
            corners: [
                Vec2::new(0.8, 0.4),
                Vec2::new(0.95, 0.4),
                Vec2::new(0.95, 0.6),
                Vec2::new(0.8, 0.6),
            ],
        });
        p.ambient.put(Piece::new("leaves", "wall-left", &src));
        Editor::new(p, None)
    }

    #[test]
    fn a_face_whose_middle_leaves_the_picture_has_fallen() {
        let e = editor_with_a_piece();
        // Its middle is at 0.875 across: 1920 * 0.1 px to the left keeps it on the picture.
        assert!(fallen_faces(&e, "left", 192.0, 0.0).is_empty());
        assert!(fallen_faces(&e, "left", 0.0, 300.0).is_empty());
        // Pushed right by more than the eighth left, it is off.
        assert_eq!(
            fallen_faces(&e, "left", -300.0, 0.0),
            vec!["wall-left".to_string()]
        );
        // Another projector's surfaces are not looked at.
        assert!(fallen_faces(&e, "right", -300.0, 0.0).is_empty());
        assert!(fallen_faces(&e, "nowhere", -300.0, 0.0).is_empty());
    }
}
