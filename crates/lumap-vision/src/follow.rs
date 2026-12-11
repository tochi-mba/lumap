//! Ambient projector-following math: measures projector slide in projector pixels, decides
//! between silent auto re-fit (`2..=20 px`) and alert + redesign (`> 20 px` or lost face),
//! shifts anchored surfaces back onto their physical room faces, and ranks redesign placements.

use crate::correspondence::Correspondence;
use crate::placed::{self, View};
use lumap_core::geom::Vec2;

/// Below this slide (projector pixels), ignore noise and do nothing.
pub const IGNORE_PX: f64 = 2.0;
/// Up to this slide (projector pixels), silently auto re-fit surfaces onto their face anchors.
pub const AUTOREFIT_MAX_PX: f64 = 20.0;

/// Verdict for how far a projector's image has moved on the room walls.
#[derive(Debug, Clone, PartialEq)]
pub enum SlideVerdict {
    /// Under ~2 px: keep everything as-is.
    Still {
        /// Total shift magnitude in projector pixels.
        px: f64,
    },
    /// `2..=20 px`: silently follow the wall without alarming the room.
    AutoRefit {
        /// Projector-pixel shift across (`+` right).
        dx_proj: f64,
        /// Projector-pixel shift down (`+` down).
        dy_proj: f64,
        /// Total shift magnitude in projector pixels.
        px: f64,
    },
    /// Over 20 px, or an anchored face left the lit footprint: alert + offer redesign.
    Alert {
        /// Projector-pixel shift across.
        dx_proj: f64,
        /// Projector-pixel shift down.
        dy_proj: f64,
        /// Total shift magnitude in projector pixels.
        px: f64,
        /// Anchored face names that fell off the lit footprint.
        missing_faces: Vec<String>,
    },
}

/// Estimates how far a projector has slid in projector pixels using `placed::compare` and the
/// local camera-to-projector scale in `corr`.
#[must_use]
pub fn measure_slide(
    then: &View<'_>,
    now: &View<'_>,
    corr: &Correspondence,
    camera_shift: (f64, f64),
) -> Option<(f64, f64)> {
    let report = placed::compare(then, now, camera_shift)?;
    // Compute median camera->projector scale factor along X and Y from decoded pixels.
    let (mut sx_samples, mut sy_samples) = (Vec::new(), Vec::new());
    let step_x = (corr.cam_w / 24).max(1);
    let step_y = (corr.cam_h / 24).max(1);
    let mut y = 0;
    while y + 1 < corr.cam_h {
        let mut x = 0;
        while x + 1 < corr.cam_w {
            if let (Some(a), Some(bx), Some(by)) =
                (corr.get(x, y), corr.get(x + 1, y), corr.get(x, y + 1))
            {
                let dx = (bx.x - a.x).abs();
                let dy = (by.y - a.y).abs();
                if dx > 0.01 && dx < 32.0 {
                    sx_samples.push(dx);
                }
                if dy > 0.01 && dy < 32.0 {
                    sy_samples.push(dy);
                }
            }
            x += step_x;
        }
        y += step_y;
    }
    let scale_x = median_or(&mut sx_samples, 1.0);
    let scale_y = median_or(&mut sy_samples, 1.0);
    Some((report.dx * scale_x, report.dy * scale_y))
}

fn median_or(v: &mut [f64], fallback: f64) -> f64 {
    if v.is_empty() {
        return fallback;
    }
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}

/// Classifies a measured projector shift (and any lost anchored faces) into an action verdict.
#[must_use]
pub fn classify_slide(dx_proj: f64, dy_proj: f64, missing_faces: Vec<String>) -> SlideVerdict {
    let px = dx_proj.hypot(dy_proj);
    if !missing_faces.is_empty() || px > AUTOREFIT_MAX_PX {
        SlideVerdict::Alert {
            dx_proj,
            dy_proj,
            px,
            missing_faces,
        }
    } else if px >= IGNORE_PX {
        SlideVerdict::AutoRefit {
            dx_proj,
            dy_proj,
            px,
        }
    } else {
        SlideVerdict::Still { px }
    }
}

/// Shifts normalized projector quad corners by `(-dx_proj/proj_w, -dy_proj/proj_h)` so the
/// content stays pinned to the same real-world object on the wall after the projector moved by
/// `(+dx_proj, +dy_proj)`.
pub fn apply_refit_shift(
    quad: &mut [Vec2; 4],
    dx_proj: f64,
    dy_proj: f64,
    proj_w: u32,
    proj_h: u32,
) {
    let sx = -dx_proj / f64::from(proj_w.max(1));
    let sy = -dy_proj / f64::from(proj_h.max(1));
    for c in quad.iter_mut() {
        c.x = (c.x + sx).clamp(0.0, 1.0);
        c.y = (c.y + sy).clamp(0.0, 1.0);
    }
}

/// Candidate wall/room face scored by size, sharpness, and flatness for ambient redesign.
#[derive(Debug, Clone, PartialEq)]
pub struct CandidateFace {
    /// Human face identifier (e.g. `"door-panel"`, `"suggested-1"`).
    pub name: String,
    /// Normalised projector corners `[0, 1]^2`.
    pub proj_quad: [Vec2; 4],
    /// Relative normalised area `0..=1`.
    pub area: f64,
    /// Scan sharpness quality `0..=1`.
    pub sharpness: f64,
    /// Wall flatness quality `0..=1`.
    pub flatness: f64,
}

/// Proposed placement for an ambient piece whose anchored surface left the moved projector view.
#[derive(Debug, Clone, PartialEq)]
pub struct RedesignProposal {
    /// Piece id.
    pub piece_id: String,
    /// Surface id being re-placed.
    pub surface_id: String,
    /// Chosen candidate face name.
    pub target_face: String,
    /// New normalised projector quad on `target_face`.
    pub target_quad: [Vec2; 4],
    /// Goodness score in `0..=1+`.
    pub score: f64,
}

/// Greedy best-match re-placement of `(piece_id, surface_id, desired_area)` onto unused
/// [`CandidateFace`]s weighted by area match, sharpness, and flatness.
#[must_use]
pub fn propose_redesign(
    pieces: &[(String, String, f64)],
    candidates: &[CandidateFace],
) -> Vec<RedesignProposal> {
    if candidates.is_empty() {
        return Vec::new();
    }
    let mut used = vec![false; candidates.len()];
    let mut out = Vec::with_capacity(pieces.len());
    for (piece_id, surface_id, desired_area) in pieces {
        let mut best: Option<(usize, f64)> = None;
        for (idx, cand) in candidates.iter().enumerate() {
            if used[idx] && used.iter().filter(|u| !**u).count() > 0 {
                continue;
            }
            let size_ratio = if *desired_area > 1e-6 {
                let r = cand.area / desired_area;
                1.0 / (1.0 + (r - 1.0).abs())
            } else {
                cand.area.clamp(0.0, 1.0)
            };
            let score = 0.45 * size_ratio
                + 0.30 * cand.sharpness.clamp(0.0, 1.0)
                + 0.25 * cand.flatness.clamp(0.0, 1.0);
            if best.is_none_or(|b| score > b.1) {
                best = Some((idx, score));
            }
        }
        if let Some((idx, score)) = best {
            used[idx] = true;
            let cand = &candidates[idx];
            out.push(RedesignProposal {
                piece_id: piece_id.clone(),
                surface_id: surface_id.clone(),
                target_face: cand.name.clone(),
                target_quad: cand.proj_quad,
                score,
            });
        }
    }
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::Gray;

    fn fake_corr(cw: u32, ch: u32, pw: u32, ph: u32) -> Correspondence {
        let mut proj = Vec::with_capacity((cw * ch) as usize);
        for y in 0..ch {
            for x in 0..cw {
                proj.push([
                    (f32::from(x as u16) + 0.5) * (pw as f32 / cw as f32),
                    (f32::from(y as u16) + 0.5) * (ph as f32 / ch as f32),
                ]);
            }
        }
        Correspondence {
            cam_w: cw,
            cam_h: ch,
            proj_w: pw,
            proj_h: ph,
            proj,
            confidence: vec![200; (cw * ch) as usize],
            band: Vec::new(),
        }
    }

    fn box_img(w: u32, h: u32, rect: [u32; 4], val: u8) -> Gray {
        Gray::from_fn(w, h, |x, y| {
            if x >= rect[0] && x < rect[2] && y >= rect[1] && y < rect[3] {
                val
            } else {
                0
            }
        })
    }

    #[test]
    fn fake_rig_nudge_8px_auto_refits_within_1px_without_alert() {
        // 1920x1080 projector mapped onto 960x540 camera (exact 2.0 px/cam scale).
        let corr = fake_corr(240, 135, 1920, 1080); // 8.0 proj px per cam px
        let then_fp = box_img(240, 135, [40, 20, 180, 100], 255);
        // Nudge projector 1 cam px = 8.0 projector pixels right!
        let now_fp = box_img(240, 135, [41, 20, 181, 100], 255);
        let (dx, dy) = measure_slide(
            &View {
                footprint: &then_fp,
                lift: &then_fp,
            },
            &View {
                footprint: &now_fp,
                lift: &now_fp,
            },
            &corr,
            (0.0, 0.0),
        )
        .unwrap();
        assert!((dx - 8.0).abs() < 1.0 && dy.abs() < 1.0, "{dx}, {dy}");
        assert!(matches!(
            classify_slide(dx, dy, Vec::new()),
            SlideVerdict::AutoRefit { .. }
        ));

        let mut quad = [
            Vec2::new(0.2, 0.2),
            Vec2::new(0.4, 0.2),
            Vec2::new(0.4, 0.5),
            Vec2::new(0.2, 0.5),
        ];
        apply_refit_shift(&mut quad, dx, dy, 1920, 1080);
        let actual_px = (quad[0].x - (0.2 - 8.0 / 1920.0)).abs() * 1920.0;
        assert!(actual_px < 1.0, "refit off by {actual_px} px");
    }

    #[test]
    fn move_60px_triggers_alert_and_redesign_places_three_pieces() {
        assert!(matches!(
            classify_slide(60.0, 0.0, Vec::new()),
            SlideVerdict::Alert { .. }
        ));
        let pieces = vec![
            ("p1".into(), "s1".into(), 0.12),
            ("p2".into(), "s2".into(), 0.08),
            ("p3".into(), "s3".into(), 0.05),
        ];
        let q = [
            Vec2::new(0.1, 0.1),
            Vec2::new(0.4, 0.1),
            Vec2::new(0.4, 0.4),
            Vec2::new(0.1, 0.4),
        ];
        let candidates = vec![
            CandidateFace {
                name: "wall-north".into(),
                proj_quad: q,
                area: 0.12,
                sharpness: 0.9,
                flatness: 0.9,
            },
            CandidateFace {
                name: "door-top".into(),
                proj_quad: q,
                area: 0.08,
                sharpness: 0.85,
                flatness: 0.95,
            },
            CandidateFace {
                name: "shelf-right".into(),
                proj_quad: q,
                area: 0.05,
                sharpness: 0.8,
                flatness: 0.88,
            },
        ];
        let props = propose_redesign(&pieces, &candidates);
        assert_eq!(props.len(), 3);
        let chosen: std::collections::HashSet<&str> =
            props.iter().map(|p| p.target_face.as_str()).collect();
        assert_eq!(chosen.len(), 3);
    }
}
