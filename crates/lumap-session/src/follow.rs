//! Ambient follows a moved projector: a check now and then for whoever switched it on, silent
//! auto re-fit for `2..=20 px` slides, and alert + Redesign wizard for larger shifts or lost room
//! faces.
//!
//! A check lights the whole wall white and then black, so lumap starts one by itself only when
//! it was asked to (*Check that the projector has not moved*) and never while the wall is
//! blacked out, the room rests, nothing is drawn or it is night ([`Editor::check_waits`]). Nothing
//! moves unless the projector did: somebody in the light is waited for, and after three checks
//! in a row lumap asks ([`LightNotice`]).

use super::scan::text_bands::measure_face;
use super::scan::ScanData;
use super::Editor;
use lumap_core::bumped_pieces::{BumpChoice, BumpHideState, PieceVisibilitySnapshot};
use lumap_core::geom::{Homography, Vec2};
use lumap_core::project::FaceAnchor;
use lumap_core::warp::WarpKind;
use lumap_core::words::count;
use lumap_vision::follow::{
    classify_slide, propose_redesign, CandidateFace, RedesignProposal, SlideVerdict,
};
use std::collections::HashMap;
use std::time::{Duration, Instant};

mod realign;
pub use realign::{
    apply_homography_refit, apply_put_back, apply_put_back_reviving, backup_scan,
    fallen_faces_homography, guard_spots_for_put_back, realign_after_bump,
    realign_after_bump_white_black, restore_bumped_realign, restore_with_scan,
    select_guard_spots_for_editor, solve_put_back, solve_put_back_of, BumpedRealignBackup,
    BumpedRealignReport, PutBackSolved,
};

/// How long the scene plays between two checks lumap starts by itself.
pub const WATCH_EVERY: Duration = Duration::from_mins(10);
/// After this many checks in a row with something in the light, it is there to stay: lumap asks.
pub const IN_THE_WAY_TIMES: u32 = 3;

/// The light of a projector no longer lands as its scan saw it, and lumap cannot put that right
/// by itself: something new stands in it, or it was zoomed. Asks to scan again or to leave it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LightNotice {
    /// The projector.
    pub projector: String,
    /// The scan it was compared with (its address in memory).
    pub scan_id: usize,
    /// What was seen, in a sentence.
    pub say: String,
}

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
    /// Per projector, the scan and how many checks in a row found something in its light.
    blocked: HashMap<String, (usize, u32)>,
    /// Per projector, the scan whose light was said to stay as it is now: not checked by itself
    /// until it is scanned again.
    left: HashMap<String, usize>,
    /// Transient piece hiding while a bumped-projector alert waits for a choice.
    pub bump_hide: BumpHideState,
    /// Instant of the last soft fade step for recently released pieces.
    bump_fade_last: Option<Instant>,
}

impl FollowWatch {
    /// A check found something in `projector`'s light. Returns true when it was the
    /// [`IN_THE_WAY_TIMES`]th in a row.
    pub fn in_the_way(&mut self, projector: &str, scan_id: usize) -> bool {
        let n = self
            .blocked
            .entry(projector.to_string())
            .or_insert((scan_id, 0));
        if n.0 != scan_id {
            *n = (scan_id, 0);
        }
        n.1 += 1;
        if n.1 < IN_THE_WAY_TIMES {
            return false;
        }
        self.blocked.remove(projector);
        true
    }

    /// A check saw `projector`'s light with nothing in it.
    pub fn way_is_free(&mut self, projector: &str) {
        self.blocked.remove(projector);
    }

    /// Somebody said that `projector`'s light stays as it is now.
    pub fn leave_it(&mut self, projector: &str, scan_id: usize) {
        self.left.insert(projector.to_string(), scan_id);
    }

    /// True while it was said to stay, with the same scan.
    #[must_use]
    pub fn is_left(&self, projector: &str, scan_id: usize) -> bool {
        self.left.get(projector) == Some(&scan_id)
    }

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

    /// Begins transient piece hiding for a bumped-projector alert on `projector`.
    /// Only pieces whose saved `visible` flag is `true` are paused.
    pub fn begin_bump_alert(&mut self, projector: &str, pieces: &[PieceVisibilitySnapshot]) {
        self.bump_hide.begin_alert(projector, pieces);
        self.bump_fade_last = None;
    }

    /// Answers an active bump alert and starts softly restoring the pieces it hid.
    pub fn answer_bump_alert(&mut self, choice: BumpChoice) {
        let _ = self.bump_hide.answer(choice);
        self.bump_fade_last = None;
    }

    /// Advances the soft fade-in for pieces released after answering a bump alert.
    pub fn step_bump_fade(&mut self, now: Instant, blackout: bool) {
        let dt = self
            .bump_fade_last
            .map_or(0.0, |prev| now.saturating_duration_since(prev).as_secs_f64());
        self.bump_fade_last = Some(now);
        self.bump_hide.step_fade(dt, blackout);
    }

    /// Drops any transient bump hiding when closing lumap or opening another show.
    pub fn reset_bump_for_show_change(&mut self) {
        self.bump_hide.reset_for_show_change();
        self.bump_fade_last = None;
    }
}

impl Editor {
    /// Why lumap may not light the wall white by itself now, in a few words; `None` when it may.
    /// A check somebody asks for (*Check position*, the go-live check) does not come here.
    #[must_use]
    pub fn check_waits(&self) -> Option<&'static str> {
        if !self.project.ambient.check_position {
            return Some("it is switched off");
        }
        if let Some(why) = self.white_check_held_by() {
            return Some(why);
        }
        // The clock on the wall, not an hour that is only being looked at.
        let Some(hour) = self.known_hour() else {
            return Some("the local time is not known yet");
        };
        if lumap_core::project::day_part("night").is_some_and(|p| p.hours.holds(hour)) {
            return Some("it is night");
        }
        if !self.current_ambient_drawable() {
            return Some("the scene draws nothing at this hour");
        }
        None
    }

    /// The local hour the next check comes at while the hour is what holds it back (it is night,
    /// or nothing is drawn now): [`WATCH_EVERY`] into the next time the scene draws by day.
    /// `None` when the scene never does, or when something other than the hour decides.
    #[must_use]
    pub fn next_check_hour(&self) -> Option<f64> {
        if self.project.blackout || !self.project.ambient.check_position {
            return None;
        }
        // Every five minutes of the next day, on the clock's own marks.
        let first = (self.known_hour()? * 12.0).floor();
        let night = lumap_core::project::day_part("night")?.hours;
        let quiet = self.quiet_hours();
        let sun = self.today_sun();
        (1..=288)
            .map(|step| ((first + f64::from(step)) / 12.0).rem_euclid(24.0))
            .find(|hour| {
                !night.holds(*hour)
                    && !quiet.holds(Some(*hour))
                    && self.project.ambient_drawable_at_with_sun(Some(*hour), sun)
            })
            .map(|hour| (hour + WATCH_EVERY.as_secs_f64() / 3600.0).rem_euclid(24.0))
    }
}

/// A slide read in the scan's projector pixels, in the projector's pixels now (`out` is its
/// size): its resolution may have been changed since the scan.
#[must_use]
pub fn in_output_pixels(slide: (f64, f64), scan: (u32, u32), out: (u32, u32)) -> (f64, f64) {
    let ratio = |now: u32, then: u32| f64::from(now) / f64::from(then.max(1));
    (
        slide.0 * ratio(out.0, scan.0),
        slide.1 * ratio(out.1, scan.1),
    )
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

/// The faces a scan found, as places for a fallen piece: each with the focus and flatness the
/// scan measured on it, or none where it did not. A face with other than four corners offers the
/// largest upright rectangle that lies on it, never the box around it.
#[must_use]
pub fn candidates_from_scan(scan: &ScanData) -> Vec<CandidateFace> {
    let pw = f64::from(scan.photo.width.max(1));
    let ph = f64::from(scan.photo.height.max(1));
    let share = |c: [Vec2; 4]| c.map(|p| Vec2::new(p.x / pw, p.y / ph));
    scan.found
        .iter()
        .enumerate()
        .filter_map(|(i, sug)| {
            if sug.points.len() < 3 {
                return None;
            }
            let face = measure_face(scan, &sug.points);
            let corners = <[Vec2; 4]>::try_from(sug.points.as_slice()).ok();
            let proj_quad = share(corners.or(face.rectangle)?);
            // The projector's light grazing a face spoils it as a bend in it does.
            let grazed = scan.stretch.get(i).copied().flatten();
            let evenly = grazed.map_or(1.0, |st| (1.0 / st.max(1.0)).clamp(0.1, 1.0));
            Some(CandidateFace {
                name: format!("face-{}", i + 1),
                proj_quad,
                area: surface_area_norm(&proj_quad).clamp(0.01, 1.0),
                sharpness: face.sharp,
                flatness: face.flat.map(|flat| flat * evenly),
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

fn shift_unclamped(points: &mut [Vec2], dx_proj: f64, dy_proj: f64, proj_w: u32, proj_h: u32) {
    let sx = -dx_proj / f64::from(proj_w.max(1));
    let sy = -dy_proj / f64::from(proj_h.max(1));
    for point in points {
        point.x += sx;
        point.y += sy;
    }
}

fn warp_to_quad(warp: &WarpKind, target: [Vec2; 4]) -> WarpKind {
    match warp {
        WarpKind::Quad(_) => WarpKind::Quad(lumap_core::warp::Quad { corners: target }),
        WarpKind::Bezier(b) => {
            let src = b.outer_quad().corners;
            if let Ok(h) = Homography::from_points(src, target) {
                let mut next = b.clone();
                let mut ok = true;
                for pt in &mut next.control_points {
                    match h.map(*pt) {
                        Some(m) if m.is_finite() => *pt = m,
                        _ => {
                            ok = false;
                            break;
                        }
                    }
                }
                if ok {
                    return WarpKind::Bezier(next);
                }
            }
            WarpKind::Quad(lumap_core::warp::Quad { corners: target })
        }
    }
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
                    let points: &mut [Vec2] = match &mut s.warp {
                        WarpKind::Quad(q) => &mut q.corners,
                        WarpKind::Bezier(b) => &mut b.control_points,
                    };
                    shift_unclamped(points, dx_proj, dy_proj, pw, ph);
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
            let snapshots: Vec<PieceVisibilitySnapshot> = editor
                .project
                .ambient
                .pieces
                .iter()
                .filter_map(|piece| {
                    let s = editor.project.surface(&piece.surface)?;
                    Some(PieceVisibilitySnapshot {
                        id: piece.id.clone(),
                        projector: s.output.clone(),
                        saved_visible: piece.visible,
                    })
                })
                .collect();
            let mut hide = BumpHideState::new();
            hide.begin_alert(projector, &snapshots);
            let mut affected_pieces = Vec::new();
            let mut piece_specs = Vec::new();
            for piece in &editor.project.ambient.pieces {
                if !hide.hidden_ids().contains(&piece.id) {
                    continue;
                }
                let Some(s) = editor.project.surface(&piece.surface) else {
                    continue;
                };
                let q = match &s.warp {
                    WarpKind::Quad(q) => q.corners,
                    WarpKind::Bezier(b) => b.outer_quad().corners,
                };
                affected_pieces.push(piece.id.clone());
                piece_specs.push((piece.id.clone(), s.id.clone(), surface_area_norm(&q)));
            }
            // Keep paused piece ids on the alert without mutating `project.ambient` so saving or
            // reopening while the alert stands never loses pieces, and ignoring the alert adds no
            // Undo entry that could hide them again.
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
                "{} was bumped {:.0} px. Put the picture back?",
                alert.projector, alert.px
            );
            FollowOutcome::Alerted(alert)
        }
    }
}

/// Applies the user's choice `"Re-fit"` from a [`MovedAlert`]: shifts surfaces by `(-dx, -dy)`
/// without overwriting saved piece visibility (alerts pause pieces transiently).
pub fn refit_from_alert(editor: &mut Editor, alert: &MovedAlert) {
    let Some(out) = editor.project.output(&alert.projector) else {
        return;
    };
    let (pw, ph) = (out.width, out.height);
    let (dx, dy) = (alert.dx_proj, alert.dy_proj);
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
            let points: &mut [Vec2] = match &mut s.warp {
                WarpKind::Quad(q) => &mut q.corners,
                WarpKind::Bezier(b) => &mut b.control_points,
            };
            shift_unclamped(points, dx, dy, pw, ph);
        }
    });
    editor.status = format!("Re-fitted {} ambient surfaces", alert.projector);
}

/// Applies `"Leave it where it is"` from a [`MovedAlert`]: dismisses the alert without moving
/// surfaces or adding an Undo entry, leaving every piece as it was before the bump.
pub fn ignore_alert(editor: &mut Editor, alert: &MovedAlert) {
    editor.status = format!("Left {} where it is", alert.projector);
}

pub(crate) fn camera_quad_for(scan: &ScanData, proj_quad: [Vec2; 4]) -> Option<[Vec2; 4]> {
    let pw = f64::from(scan.map.proj_w.max(1));
    let ph = f64::from(scan.map.proj_h.max(1));
    let cw = f64::from(scan.corr.cam_w.max(1));
    let ch = f64::from(scan.corr.cam_h.max(1));
    let mut out = [Vec2::ZERO; 4];
    for (i, c) in proj_quad.iter().enumerate() {
        let cam = scan.map.sample(Vec2::new(c.x * pw, c.y * ph))?;
        out[i] = Vec2::new(cam.x / cw, cam.y / ch);
    }
    Some(out)
}

/// Applies `"Apply redesign"` from a [`MovedAlert`]: warps each affected surface onto its proposed
/// candidate face and updates `face_anchor`, without overwriting saved piece visibility.
pub fn apply_redesign(editor: &mut Editor, alert: &MovedAlert) {
    let proposals = alert.proposals.clone();
    let cam_quads: Vec<Option<[Vec2; 4]>> = {
        let scan = editor.scans.get(&alert.projector);
        proposals
            .iter()
            .map(|prop| {
                scan.as_ref()
                    .and_then(|s| camera_quad_for(s, prop.target_quad))
            })
            .collect()
    };
    editor.edit(|p| {
        for (prop, camera_quad) in proposals.iter().zip(cam_quads) {
            if let Some(s) = p.surface_mut(&prop.surface_id) {
                s.warp = warp_to_quad(&s.warp, prop.target_quad);
                s.face_anchor = camera_quad.map(|cq| FaceAnchor {
                    name: prop.target_face.clone(),
                    camera_quad: cq,
                    area: surface_area_norm(&prop.target_quad),
                });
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
mod tests;

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod visibility_tests {
    use super::*;
    use lumap_core::project::{demo_project, Piece};

    #[test]
    fn refit_and_redesign_preserve_manually_hidden_pieces() {
        let mut p = demo_project();
        let out_id = p.outputs[0].id.clone();
        let src_id = p.sources[0].id.clone();
        let mut hidden = Piece::new("manual-hidden", "wall-left", &src_id);
        hidden.visible = false;
        p.ambient.put(hidden);
        let mut e = Editor::new(p, None);
        let alert = MovedAlert {
            projector: out_id,
            dx_proj: 25.0,
            dy_proj: 0.0,
            px: 25.0,
            missing_faces: Vec::new(),
            stopped_pieces: vec!["manual-hidden".into()],
            proposals: Vec::new(),
            wizard_open: false,
        };
        refit_from_alert(&mut e, &alert);
        assert!(!e.project.ambient.piece("manual-hidden").unwrap().visible);
        apply_redesign(&mut e, &alert);
        assert!(!e.project.ambient.piece("manual-hidden").unwrap().visible);
    }
}
