//! What a rescan does to each surface: it moves with the face it lies on, it waits for the
//! person's answer, or it stays exactly where it is and is named with the reason. Nothing here
//! guesses: a surface whose thing was not found again, or whose new place does not work out,
//! stays.

use super::geometry::{convex_quad_iou, share_inside, signed_area};
use super::{FaceDescriptor, MatchConfidence, RematchPlan};
use crate::follow::camera_quad_for;
use crate::outline_surface::{apply_shape, lit_box, make_true, Ruler};
use crate::scan::ScanData;
use lumap_core::geom::{Homography, Vec2};
use lumap_core::project::{MadeFrom, Project, Surface};
use lumap_core::warp::WarpKind;

/// How well the corners a surface was made with must lie over the face of that id for the id to
/// be believed: every scan counts its faces anew, so the same id can be another thing.
const SAME_FACE: f64 = 0.5;
/// How much of a surface made from a face must still lie on it to go where it goes.
const STILL_ON_ITS_FACE: f64 = 0.35;
/// How much of any other surface must lie on a face to go where the face goes.
const LIES_ON: f64 = 0.8;
/// How well a surface must fit a thing of the new scan to have been put there by hand already...
const FITS: f64 = 0.7;
/// ...and how much better than it fits the thing's old place.
const CLEARLY: f64 = 0.1;
/// How far past the picture a point may land, in pictures.
const FAR: f64 = 2.0;

/// Where a surface goes: whatever is drawn on the old outline of its face is drawn the same way
/// on the new one, so what a person changed by hand comes along.
#[derive(Debug, Clone, PartialEq)]
pub struct FaceMove {
    /// Surface id.
    pub surface_id: String,
    /// The face it lies on in the scan before.
    pub old_face_id: String,
    /// The same face in the new scan.
    pub new_face_id: String,
    /// The face's corners before, normalised projector coordinates.
    pub from: [Vec2; 4],
    /// The face's corners now.
    pub to: [Vec2; 4],
    /// The surface was made from this face, rather than drawn on it by hand.
    pub made_from_it: bool,
    /// True when `to` was carried through the camera homography; false when it fell back to the
    /// new face's upright box.
    pub followed: bool,
}

impl FaceMove {
    /// `warp` in its new place, with as many points as it had, or `None` when it has none: a
    /// point on or past the horizon or far outside the picture, or a shape turned inside out.
    #[must_use]
    pub fn carried(&self, warp: &WarpKind) -> Option<WarpKind> {
        if self.stands_still() {
            return Some(warp.clone());
        }
        let h = Homography::from_points(self.from, self.to).ok()?;
        let m = h.matrix();
        // The depth of a point: every one must be on the face's own side of the horizon.
        let depth = |p: Vec2| m.at(2, 0) * p.x + m.at(2, 1) * p.y + m.at(2, 2);
        let side = depth(self.from[0]);
        let near = |p: Vec2| [p.x, p.y].iter().all(|v| (-FAR..=1.0 + FAR).contains(v));
        let lands = |p: Vec2| {
            let there = h
                .map(p)
                .filter(|q| q.is_finite() && depth(p) * side > 0.0)?;
            (near(there) || !near(p)).then_some(there)
        };
        if !warp.points().into_iter().all(|p| lands(p).is_some()) {
            return None;
        }
        let moved = warp.map_points(|p| lands(p).unwrap_or(p));
        let (was, now) = (warp.outer_corners(), moved.outer_corners());
        (keeps_its_shape(&was, &now)).then_some(moved)
    }

    /// Whether the picture still falls on the face's place as it did, so nothing on it moves.
    #[must_use]
    pub fn stands_still(&self) -> bool {
        self.from == self.to
    }
}

/// Whether a surface at `now` was put on its thing's new place already: it lies there clearly
/// better than on the old one.
pub(super) fn placed_anew(now: &[Vec2; 4], old: &[Vec2; 4], new: &[Vec2; 4]) -> bool {
    let fits = convex_quad_iou(now, new);
    (fits > FITS && fits > convex_quad_iou(now, old) + CLEARLY)
        || (share_inside(now, new) >= LIES_ON && share_inside(now, old) < SAME_FACE)
}

/// Each corner still turns the way it did, so the shape is neither mirrored nor folded.
fn keeps_its_shape(was: &[Vec2; 4], now: &[Vec2; 4]) -> bool {
    let turn = |q: &[Vec2; 4], i: usize| signed_area(&[q[(i + 3) % 4], q[i], q[(i + 1) % 4]]);
    (0..4).all(|i| turn(was, i) * turn(now, i) > 0.0 || turn(was, i).abs() < 1e-12)
}

/// How near its corners a surface must reach to cover the projector's whole picture.
const EDGE: f64 = 0.01;

/// Whether the surface fills the picture: an effect for the whole room, say, which is about the
/// picture wherever that lands.
pub(super) fn fills_the_picture(s: &Surface) -> bool {
    let now = s.warp.outer_corners();
    [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)]
        .iter()
        .all(|(x, y)| now.iter().any(|c| c.distance(Vec2::new(*x, *y)) < EDGE))
}

/// Why a surface stays where it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WhyStay {
    /// It covers the projector's whole picture.
    WholePicture,
    /// It lies on nothing the scan before had found, or on several things at once.
    OnNothing,
    /// The thing it lies on is not in the new scan, or not surely.
    NotFound,
    /// The person said the thing found is another one.
    NotTheSame,
    /// Its thing was found, but the new place does not work out for its shape.
    DoesNotFit,
    /// The scan before was taken in without it, so where it lies says nothing.
    LeftBefore,
    /// The person kept the old places, or nobody was there to say.
    Kept,
    /// Somebody already put it where its thing is now.
    AlreadyPlaced,
    /// The edge of the picture cuts its thing off, and the camera cannot tell how far it goes on.
    CutOff,
    /// It came to this projector, or got its name, after the scan was compared.
    Added,
    /// The scan before could not be read.
    OldUnread,
    /// The scan before was changed while the review was open.
    OldChanged,
}

impl WhyStay {
    /// The reason, to follow the surface's name.
    #[must_use]
    pub fn say(self) -> &'static str {
        match self {
            Self::WholePicture => "it covers the projector's whole picture",
            Self::OnNothing => {
                "it does not lie on one thing the scan before had found, so nothing says where \
                 it goes"
            }
            Self::NotFound => "the thing it is on was not found in the new scan",
            Self::NotTheSame => "you said the thing found is another one",
            Self::DoesNotFit => "its shape does not fit the new place",
            Self::LeftBefore => {
                "the scan before already left it behind. Move it by hand to where it belongs, \
                 and the next scan takes it along"
            }
            Self::Kept => "the old places were kept",
            Self::AlreadyPlaced => "it already lies on its thing in the new scan",
            Self::CutOff => {
                "the edge of the projector's picture cuts off the thing it is on, so its whole \
                 shape is not known"
            }
            Self::Added => "it was added, renamed or put on this projector after the scan",
            Self::OldUnread => "the scan before could not be read, so nothing says where it goes",
            Self::OldChanged => "the scan before was changed in the meantime",
        }
    }

    /// Whether it is right where it is, so nobody has to look at it.
    #[must_use]
    pub fn settled(self) -> bool {
        matches!(self, Self::WholePicture | Self::AlreadyPlaced)
    }
}

/// What a rescan does to one surface.
#[derive(Debug, Clone, PartialEq)]
pub enum SurfaceAction {
    /// It moves with its face.
    Move(FaceMove),
    /// It moves if the person says the face is the same. Not answered, it stays.
    Ask {
        /// Where it goes on a yes.
        to: FaceMove,
        /// Plain-English question (e.g. `"Is this the same door?"`).
        question: String,
        /// Old face corners in the old camera photo.
        old_cam_quad: Option<[Vec2; 4]>,
        /// New face corners in the new camera photo.
        new_cam_quad: Option<[Vec2; 4]>,
    },
    /// It stays where it is.
    Stay {
        /// Surface id.
        surface_id: String,
        /// Why.
        why: WhyStay,
    },
}

impl SurfaceAction {
    /// The surface this is about.
    #[must_use]
    pub fn surface_id(&self) -> &str {
        match self {
            Self::Move(to) | Self::Ask { to, .. } => &to.surface_id,
            Self::Stay { surface_id, .. } => surface_id,
        }
    }

    /// Whether it goes somewhere else.
    #[must_use]
    pub fn moves(&self) -> bool {
        matches!(self, Self::Move(to) if !to.stands_still())
    }

    /// It stays because its thing is not in the new scan.
    pub(super) fn not_found(&self) -> bool {
        matches!(
            self,
            Self::Stay {
                why: WhyStay::NotFound | WhyStay::NotTheSame,
                ..
            }
        )
    }
}

/// Where `s` is, to tell what it is on: its corners, or for one cut to an outline the upright box
/// round what it lights. A scan keeps a thing without four corners by that box, and the true
/// rectangle on a slanted wall can reach well past it.
fn lies_at(s: &Surface) -> [Vec2; 4] {
    lit_box(s).unwrap_or_else(|| s.warp.outer_corners())
}

/// The face of the scan before that `s` goes with, and whether it was made from it.
fn face_of(s: &Surface, faces: &[FaceDescriptor]) -> Option<(usize, bool)> {
    let now = lies_at(s);
    let made = s.made_from.as_ref().and_then(|m| {
        faces.iter().position(|f| {
            f.id == m.face_id
                && convex_quad_iou(&m.corners, &f.proj_norm) > SAME_FACE
                && share_inside(&now, &f.proj_norm) > STILL_ON_ITS_FACE
        })
    });
    if let Some(i) = made {
        return Some((i, true));
    }
    // The smallest thing it lies on: a picture on a door goes with the door, not the wall.
    faces
        .iter()
        .enumerate()
        .filter(|(_, f)| share_inside(&now, &f.proj_norm) >= LIES_ON)
        .min_by(|(_, a), (_, b)| a.area_norm.total_cmp(&b.area_norm))
        .map(|(i, _)| (i, false))
}

/// How well `s` fits the thing at `place` (its corners, normalised), 0 to 1, when `s` already
/// lights it: it covers about the same part of the picture, or it was made from it and still
/// lies on it. `None` when it does not. A surface over the whole picture lights no one thing,
/// and one a scan left behind stands where its thing used to be.
pub(crate) fn fit_on(s: &Surface, place: &[Vec2; 4]) -> Option<f64> {
    if fills_the_picture(s) || s.is_left_behind() {
        return None;
    }
    let now = lies_at(s);
    let fits = convex_quad_iou(&now, place);
    let made = || {
        s.made_from.as_ref().is_some_and(|m| {
            convex_quad_iou(&m.corners, place) > SAME_FACE
                && share_inside(&now, place) > STILL_ON_ITS_FACE
        })
    };
    (fits > SAME_FACE || made()).then_some(fits)
}

/// What taking a scan in did to a projector's surfaces.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Applied {
    /// The surfaces that moved.
    pub moved: Vec<String>,
    /// Those left where they were that somebody should look at.
    pub left: Vec<String>,
}

/// Marks every surface on `projector` as left behind by a scan that nothing could be compared
/// with. One that covers the whole picture is right wherever that lands.
pub(crate) fn leave_all_behind(project: &mut Project, projector: &str) {
    for s in &mut project.surfaces {
        if s.output == projector && !fills_the_picture(s) {
            s.leave_behind();
        }
    }
}

impl RematchPlan {
    /// What the paired faces mean for `s`.
    pub(super) fn decide(&self, s: &Surface) -> SurfaceAction {
        let stay = |why| SurfaceAction::Stay {
            surface_id: s.id.clone(),
            why,
        };
        if fills_the_picture(s) {
            return stay(WhyStay::WholePicture);
        }
        if let Some(why) = self.no_match {
            return stay(why);
        }
        if s.is_left_behind() {
            return stay(WhyStay::LeftBefore);
        }
        if self.already_placed(s) {
            return stay(WhyStay::AlreadyPlaced);
        }
        let Some((at, made_from_it)) = face_of(s, &self.things_before) else {
            return stay(WhyStay::OnNothing);
        };
        let Some(pair) = self.face_pairs.iter().find(|p| p.old_index == at) else {
            return stay(WhyStay::NotFound);
        };
        let Some(lands) = pair.lands else {
            return stay(WhyStay::CutOff);
        };
        let to = FaceMove {
            surface_id: s.id.clone(),
            old_face_id: pair.old_id.clone(),
            new_face_id: pair.new_id.clone(),
            from: self.things_before[at].proj_norm,
            to: lands,
            made_from_it,
            followed: pair.lands_followed,
        };
        if to.carried(&s.warp).is_none() {
            return stay(WhyStay::DoesNotFit);
        }
        // The camera itself saw that the picture falls there as before: whatever hangs there now,
        // the surface stays, so there is nothing to ask.
        if to.stands_still() && self.camera_same() {
            return SurfaceAction::Move(to);
        }
        match &pair.confidence {
            MatchConfidence::Accepted => SurfaceAction::Move(to),
            MatchConfidence::Ask {
                question,
                old_cam_quad,
                new_cam_quad,
                ..
            } => SurfaceAction::Ask {
                to,
                question: question.clone(),
                old_cam_quad: *old_cam_quad,
                new_cam_quad: *new_cam_quad,
            },
        }
    }

    /// Whether somebody put `s` where its thing is now before the room was scanned again:
    /// carrying it would move it twice.
    pub(super) fn already_placed(&self, s: &Surface) -> bool {
        let now = s.warp.outer_corners();
        let made_on = s.made_from.as_ref().and_then(|m| {
            self.things_before.iter().position(|f| {
                f.id == m.face_id && convex_quad_iou(&m.corners, &f.proj_norm) > SAME_FACE
            })
        });
        let pairs = self.face_pairs.iter();
        if let Some(at) = made_on {
            let mut its = pairs.filter(|p| p.old_index == at).filter_map(|p| p.lands);
            let old = self.things_before[at].proj_norm;
            // A copy put on the thing beside it, where its own thing is seen now, goes with the
            // one it was put on: it must fit the new place better than any other old one.
            let better = |new: &[Vec2; 4]| {
                let fits = convex_quad_iou(&now, new);
                let mut others = self.things_before.iter().enumerate();
                others.all(|(i, f)| i == at || convex_quad_iou(&now, &f.proj_norm) < fits)
            };
            return its.any(|new| placed_anew(&now, &old, &new) && better(&new));
        }
        // Drawn by hand: it says nothing of its thing, so it must fit one, and none before.
        let before = self.things_before.iter();
        let was = before
            .map(|f| convex_quad_iou(&now, &f.proj_norm))
            .fold(0.0, f64::max);
        pairs
            .filter_map(|p| p.lands)
            .map(|new| convex_quad_iou(&now, &new))
            .any(|fits| fits > FITS && fits > was + CLEARLY)
    }

    /// Works out again what happens to every surface the projector has in `project`.
    pub fn replan(&mut self, project: &Project) {
        let here = project.surfaces_for_output(&self.projector);
        self.decided = here.iter().map(|s| self.decide(s)).collect();
        self.follow_show(project);
    }

    /// Lets go of every match: the scan it was made against is not the show's any more.
    pub(crate) fn forget_matches(&mut self, why: WhyStay, project: &Project) {
        self.no_match = Some(why);
        self.kept = false;
        self.answers.clear();
        self.replan(project);
    }

    /// Whether `s`, which stays, stands on a thing of the new scan all the same, so the next
    /// scan can take it along from there.
    fn stands_on_its_thing(&self, s: &Surface, why: Option<WhyStay>) -> bool {
        let now = s.warp.outer_corners();
        if why == Some(WhyStay::AlreadyPlaced) {
            return true;
        }
        if self.no_match.is_some() {
            let mut things = self.things_now.iter();
            return things.any(|f| convex_quad_iou(&now, &f.proj_norm) > FITS);
        }
        // The person said the old places are right: true where the thing did not leave them.
        if !self.kept || matches!(why, Some(WhyStay::NotFound | WhyStay::NotTheSame)) {
            return false;
        }
        if let Some((at, _)) = face_of(s, &self.things_before) {
            let mut its = self.face_pairs.iter().filter(|p| p.old_index == at);
            return its.any(|p| {
                let new = p.lands.unwrap_or(self.things_now[p.new_index].proj_norm);
                share_inside(&now, &new) >= LIES_ON
            });
        }
        let mut things = self.things_now.iter();
        things.any(|f| share_inside(&now, &f.proj_norm) >= LIES_ON)
    }

    /// Moves what moves, in place, from where each surface is now (it may have been changed while
    /// the review was open), and says what it did. Only its shape's points, the face it was made
    /// from and, with `scan`, its place in the camera's picture change. No surface is added or
    /// deleted, one on another projector is not touched, and none is turned off unless the person
    /// asked for it.
    pub fn apply_edits(&self, project: &mut Project, scan: Option<&ScanData>) -> Applied {
        let mut did = Applied::default();
        let ruler = scan.map(Ruler::of);
        for action in &self.actions {
            let Some(s) = project
                .surface_mut(action.surface_id())
                .filter(|s| s.output == self.projector)
            else {
                continue;
            };
            let (moved, why) = match action {
                SurfaceAction::Move(to) => (to.carried(&s.warp).map(|warp| (to, warp)), None),
                SurfaceAction::Ask { .. } => (None, None),
                SurfaceAction::Stay { why, .. } => (None, Some(*why)),
            };
            if let Some((to, warp)) = moved {
                let mut reshaped = false;
                if !to.followed && to.made_from_it {
                    if let Some((r, sc)) = ruler.as_ref().zip(scan) {
                        if let Some(shape) =
                            new_outline_norm(sc, &to.new_face_id).and_then(|o| r.shape(&o))
                        {
                            apply_shape(s, &shape);
                            reshaped = true;
                        }
                    }
                }
                if !reshaped {
                    s.follow(warp);
                    if let Some(ruler) = ruler.as_ref() {
                        if self.picture_moved && to.made_from_it {
                            make_true(s, ruler);
                        }
                    }
                }
                s.made_from = to.made_from_it.then(|| MadeFrom {
                    face_id: to.new_face_id.clone(),
                    corners: to.to,
                    not_seen: false,
                });
                let seen = scan.and_then(|scan| camera_quad_for(scan, s.warp.outer_corners()));
                if let (Some(anchor), Some(seen)) = (&mut s.face_anchor, seen) {
                    anchor.camera_quad = seen;
                }
                if action.moves() {
                    did.moved.push(s.id.clone());
                }
                continue;
            }
            if !why.is_some_and(WhyStay::settled) {
                did.left.push(s.id.clone());
            }
            if why == Some(WhyStay::AlreadyPlaced) {
                // What it was made from is a face of the scan before, in its old place.
                s.made_from = None;
            } else if self.picture_moved
                && !fills_the_picture(s)
                && !self.stands_on_its_thing(s, why)
            {
                s.leave_behind();
            }
            if self.turn_off && action.not_found() {
                s.visible = false;
            }
        }
        did
    }

    /// Where the surface `action` is about would be in the projector's picture, 0 to 1. One
    /// still asked about is shown where it is.
    #[must_use]
    pub fn lands(&self, action: &SurfaceAction, project: &Project) -> Option<[Vec2; 4]> {
        let s = project.surface(action.surface_id())?;
        let moved = match action {
            SurfaceAction::Move(to) => to.carried(&s.warp),
            SurfaceAction::Ask { .. } | SurfaceAction::Stay { .. } => None,
        };
        Some(moved.map_or_else(|| s.warp.outer_corners(), |w| w.outer_corners()))
    }

    /// Where the surface `action` asks about would go on a yes.
    #[must_use]
    pub fn proposed(&self, action: &SurfaceAction, project: &Project) -> Option<[Vec2; 4]> {
        let SurfaceAction::Ask { to, .. } = action else {
            return None;
        };
        let s = project.surface(&to.surface_id)?;
        to.carried(&s.warp).map(|w| w.outer_corners())
    }
}

/// Normalised outline (`0..=1`) of `new_face_id` in `scan`, preferring any multi-vertex
/// non-quad polygon from `scan.found` over its 4-corner bounding frame.
fn new_outline_norm(scan: &ScanData, new_face_id: &str) -> Option<Vec<Vec2>> {
    let pw = f64::from(scan.corr.proj_w.max(1));
    let ph = f64::from(scan.corr.proj_h.max(1));
    let norm = |p: Vec2| Vec2::new(p.x / pw, p.y / ph);
    let model = scan.room_model();
    if let Some(face) = model.face(new_face_id) {
        let frame = face.frame.map(|[x, y]| Vec2::new(x / pw, y / ph));
        if let Some(sug) = scan.found.iter().filter(|s| s.points.len() >= 5).find(|s| {
            super::geometry::quad_from_points(&s.points)
                .map(|q| q.map(norm))
                .is_some_and(|qn| convex_quad_iou(&qn, &frame) > SAME_FACE)
        }) {
            return Some(sug.points.iter().copied().map(norm).collect());
        }
        if let Some(poly) = model.face_polygon(face).filter(|pts| pts.len() >= 3) {
            return Some(poly.into_iter().map(norm).collect());
        }
        return Some(frame.to_vec());
    }
    let idx = new_face_id
        .strip_prefix("face-")
        .and_then(|s| s.parse::<usize>().ok())
        .and_then(|n| n.checked_sub(1))?;
    let sug = scan.found.get(idx)?;
    (sug.points.len() >= 3).then(|| sug.points.iter().copied().map(norm).collect())
}
