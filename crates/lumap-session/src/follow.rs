//! Ambient follows a moved projector: a check now and then for whoever switched it on, silent
//! auto re-fit for `2..=20 px` slides, and alert + Redesign wizard for larger shifts or lost room
//! faces.
//!
//! A check lights the whole wall white and then black, so lumap starts one by itself only when
//! it was asked to (*Check that the projector has not moved*) and never while the wall is
//! blacked out, the room rests, nothing is drawn or it is night ([`Editor::check_waits`]). Nothing
//! moves unless the projector did: somebody in the light is waited for, and after three checks
//! in a row lumap asks ([`LightNotice`]).

use super::scan::ScanData;
use super::Editor;
use lumap_core::geom::Vec2;
use lumap_core::project::FaceAnchor;
use lumap_core::warp::WarpKind;
use lumap_core::words::count;
use lumap_vision::follow::{
    apply_refit_shift, classify_slide, propose_redesign, CandidateFace, RedesignProposal,
    SlideVerdict,
};
use std::collections::HashMap;
use std::time::{Duration, Instant};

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
}

impl Editor {
    /// Why lumap may not light the wall white by itself now, in a few words; `None` when it may.
    /// A check somebody asks for (*Check position*, the go-live check) does not come here.
    #[must_use]
    pub fn check_waits(&self) -> Option<&'static str> {
        use lumap_core::presence::PresenceState;
        if !self.project.ambient.check_position {
            return Some("it is switched off");
        }
        if self.project.blackout {
            return Some("the wall is blacked out");
        }
        if matches!(
            self.presence_state(),
            PresenceState::Resting | PresenceState::Dark
        ) {
            return Some("the room rests");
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
        let sun = self.today_sun();
        (1..=288)
            .map(|step| ((first + f64::from(step)) / 12.0).rem_euclid(24.0))
            .find(|hour| {
                !night.holds(*hour) && self.project.ambient_drawable_at_with_sun(Some(*hour), sun)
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
                    let points: &mut [Vec2] = match &mut s.warp {
                        WarpKind::Quad(q) => &mut q.corners,
                        WarpKind::Bezier(b) => &mut b.control_points,
                    };
                    apply_refit_shift(points, dx_proj, dy_proj, pw, ph);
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
            let points: &mut [Vec2] = match &mut s.warp {
                WarpKind::Quad(q) => &mut q.corners,
                WarpKind::Bezier(b) => &mut b.control_points,
            };
            apply_refit_shift(points, dx, dy, pw, ph);
        }
        for pc in &mut p.ambient.pieces {
            if pieces.contains(&pc.id) {
                pc.visible = true;
            }
        }
    });
    editor.status = format!("Re-fitted {} ambient surfaces", alert.projector);
}

fn camera_quad_for(scan: &ScanData, proj_quad: [Vec2; 4]) -> Option<[Vec2; 4]> {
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
/// candidate face, updates `face_anchor`, and re-enables stopped pieces.
pub fn apply_redesign(editor: &mut Editor, alert: &MovedAlert) {
    let proposals = alert.proposals.clone();
    let stopped = alert.stopped_pieces.clone();
    let cam_quads: Vec<[Vec2; 4]> = {
        let scan = editor.scans.get(&alert.projector);
        proposals
            .iter()
            .map(|prop| {
                scan.as_ref()
                    .and_then(|s| camera_quad_for(s, prop.target_quad))
                    .unwrap_or(prop.target_quad)
            })
            .collect()
    };
    editor.edit(|p| {
        for (prop, camera_quad) in proposals.iter().zip(cam_quads) {
            if let Some(s) = p.surface_mut(&prop.surface_id) {
                s.warp = WarpKind::Quad(lumap_core::warp::Quad {
                    corners: prop.target_quad,
                });
                s.face_anchor = Some(FaceAnchor {
                    name: prop.target_face.clone(),
                    camera_quad,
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
    use crate::state::ambient_presence::PresenceReading;
    use lumap_core::project::{demo_project, Piece};
    use lumap_core::warp::Quad;

    #[test]
    fn a_check_is_due_every_ten_minutes_while_the_scene_is_up() {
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
    fn something_in_the_light_is_asked_about_the_third_time_in_a_row() {
        let mut w = FollowWatch::default();
        assert!(!w.in_the_way("left", 1));
        assert!(!w.in_the_way("left", 1));
        // Whoever it was got up again: the count starts over.
        w.way_is_free("left");
        assert!(!w.in_the_way("left", 1));
        assert!(!w.in_the_way("left", 1));
        assert!(!w.in_the_way("right", 1), "each projector on its own");
        assert!(w.in_the_way("left", 1));
        assert!(!w.in_the_way("left", 1), "asked once");
        assert!(!w.in_the_way("left", 2), "a new scan starts over");
        assert!(!w.in_the_way("left", 2));
        assert!(w.in_the_way("left", 2));
        // Told that it stays, the projector is left alone until it is scanned again.
        w.leave_it("left", 2);
        assert!(w.is_left("left", 2));
        assert!(!w.is_left("left", 3) && !w.is_left("right", 2));
    }

    #[test]
    fn lumap_lights_the_wall_by_itself_only_when_asked_to_and_never_in_the_dark() {
        let mut e = editor_with_a_piece();
        e.fixed_clock_secs = Some(14.0 * 3600.0);
        assert_eq!(e.check_waits(), Some("it is switched off"), "until asked");
        assert!(e.set_param(
            "/ambient/check_position",
            lumap_core::params::ParamValue::Bool(true)
        ));
        assert_eq!(e.check_waits(), None);
        e.project.blackout = true;
        assert_eq!(e.check_waits(), Some("the wall is blacked out"));
        e.project.blackout = false;
        for (hour, night) in [(22.9, false), (23.0, true), (2.5, true), (5.1, false)] {
            e.fixed_clock_secs = Some(hour * 3600.0);
            assert_eq!(e.check_waits().is_some(), night, "{hour}");
        }
        // A piece that is on all day is checked ten minutes after the night ends; one for the
        // evening, ten minutes into the evening.
        let next = |e: &Editor| e.next_check_hour().map(|h| (h * 60.0).round());
        e.fixed_clock_secs = Some(23.5 * 3600.0);
        assert_eq!(next(&e), Some(5.0 * 60.0 + 10.0));
        let all_day = e.project.ambient.pieces.clone();
        for piece in &mut e.project.ambient.pieces {
            piece.hours = Some(lumap_core::project::day_part("evening").unwrap().hours);
        }
        assert_eq!(next(&e), Some(20.0 * 60.0 + 10.0));
        e.project.ambient.level = 0.0;
        assert_eq!(next(&e), None, "it never draws");
        e.project.ambient.level = 1.0;
        e.project.ambient.pieces = all_day;
        e.fixed_clock_secs = Some(5.1 * 3600.0);
        // Another hour being looked at is not the hour it is.
        e.preview_hour = Some(23.5);
        assert_eq!(e.check_waits(), None);
        e.preview_hour = None;
        // Nobody has moved for a while: the room rests, then goes dark.
        e.project.ambient.presence.enabled = true;
        let still = |e: &mut Editor, t| e.feed_presence(t, Some(PresenceReading::default()));
        still(&mut e, 0.0);
        assert_eq!(e.check_waits(), None);
        for t in [200.0, 1000.0] {
            still(&mut e, t);
            assert_eq!(e.check_waits(), Some("the room rests"), "{t}");
        }
        e.project.ambient.presence.enabled = false;
        e.feed_presence(1001.0, None);
        assert_eq!(e.check_waits(), None);
        e.project.ambient.level = 0.0;
        assert_eq!(
            e.check_waits(),
            Some("the scene draws nothing at this hour"),
            "dimmed to nothing"
        );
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

    #[test]
    fn a_slide_is_told_in_the_projectors_size_now() {
        assert_eq!(
            in_output_pixels((12.0, -4.5), (160, 90), (160, 90)),
            (12.0, -4.5)
        );
        let (dx, dy) = in_output_pixels((12.0, -4.5), (160, 90), (1920, 1080));
        assert!((dx - 144.0).abs() < 1e-9 && (dy + 54.0).abs() < 1e-9);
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

    #[test]
    fn bezier_mesh_refit_preserves_mesh_and_redesign_stores_camera_quad() {
        use lumap_core::warp::BezierMesh;
        use lumap_vision::follow::RedesignProposal;

        let mut p = demo_project();
        let out_id = p.outputs[0].id.clone();
        let src_id = p.sources[0].id.clone();
        let mut mesh = BezierMesh::flat(2, 1).unwrap();
        // Keep mesh inside [0, 1]^2 with room to shift left by 8 px.
        for pt in &mut mesh.control_points {
            pt.x = 0.2 + pt.x * 0.5;
            pt.y = 0.2 + pt.y * 0.5;
        }
        let s = p.surfaces.iter_mut().find(|s| s.id == "wall-left").unwrap();
        s.warp = WarpKind::Bezier(mesh.clone());
        s.face_anchor = Some(FaceAnchor {
            name: "wall-left".into(),
            camera_quad: [Vec2::ZERO; 4],
            area: 0.25,
        });
        p.ambient.put(Piece::new("leaves", "wall-left", &src_id));
        let mut e = Editor::new(p, None);

        let before_x = match &e.project.surface("wall-left").unwrap().warp {
            WarpKind::Bezier(b) => b.control_points[0].x,
            WarpKind::Quad(_) => panic!("expected Bezier"),
        };
        let outcome = evaluate_slide(&mut e, &out_id, 8.0, 0.0, Vec::new(), &[]);
        assert!(matches!(
            outcome,
            FollowOutcome::AutoRefitted { surfaces: 1, .. }
        ));
        match &e.project.surface("wall-left").unwrap().warp {
            WarpKind::Bezier(b) => {
                assert_eq!(b.control_points.len(), mesh.control_points.len());
                let pw = f64::from(e.project.output(&out_id).unwrap().width);
                assert!((b.control_points[0].x - (before_x - 8.0 / pw)).abs() < 1e-6);
            }
            WarpKind::Quad(_) => panic!("mesh turned into quad"),
        }

        // Redesign stores camera-space quad from the scan's correspondence map, distinct from
        // projector-space target_quad when projector and camera differ.
        let scan = crate::scan::leaning_scan(&out_id);
        let cw = f64::from(scan.corr.cam_w);
        let ch = f64::from(scan.corr.cam_h);
        let target_quad = [
            Vec2::new(0.2, 0.2),
            Vec2::new(0.6, 0.2),
            Vec2::new(0.6, 0.6),
            Vec2::new(0.2, 0.6),
        ];
        let expected_cam = scan
            .map
            .sample(Vec2::new(
                target_quad[0].x * f64::from(scan.map.proj_w),
                target_quad[0].y * f64::from(scan.map.proj_h),
            ))
            .unwrap();
        e.scans.put(scan);
        let alert = MovedAlert {
            projector: out_id,
            dx_proj: 40.0,
            dy_proj: 0.0,
            px: 40.0,
            missing_faces: Vec::new(),
            stopped_pieces: vec!["leaves".into()],
            proposals: vec![RedesignProposal {
                piece_id: "leaves".into(),
                surface_id: "wall-left".into(),
                target_face: "door-panel".into(),
                target_quad,
                score: 0.9,
            }],
            wizard_open: false,
        };
        apply_redesign(&mut e, &alert);
        let anchor = e
            .project
            .surface("wall-left")
            .unwrap()
            .face_anchor
            .as_ref()
            .unwrap();
        assert!((anchor.camera_quad[0].x - expected_cam.x / cw).abs() < 1e-6);
        assert!((anchor.camera_quad[0].y - expected_cam.y / ch).abs() < 1e-6);
        assert!(
            (anchor.camera_quad[0] - target_quad[0]).length() > 0.01,
            "camera_quad must differ from projector target_quad"
        );
    }
}
