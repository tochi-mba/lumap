//! Ambient follows a moved projector: periodic quiet checks, silent auto re-fit for
//! `2..=20 px` slides, and alert + Redesign wizard for larger shifts or lost room faces.

use super::scan::ScanData;
use super::Editor;
use lumap_core::geom::Vec2;
use lumap_core::project::FaceAnchor;
use lumap_core::warp::WarpKind;
use lumap_vision::follow::{
    self, apply_refit_shift, classify_slide, propose_redesign, CandidateFace, RedesignProposal,
    SlideVerdict,
};
use std::time::{Duration, Instant};

/// Periodic background check interval while an ambient scene is running.
pub const WATCH_EVERY: Duration = Duration::from_secs(180);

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
            follow::apply_refit_shift(&mut corners, dx, dy, pw, ph);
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
    editor.status = format!("Redesigned {} ambient placement(s)", proposals.len());
}
