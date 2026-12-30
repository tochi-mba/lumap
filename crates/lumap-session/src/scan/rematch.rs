//! Rematching a new scan's room faces to the previous scan's faces so surfaces keep their names,
//! content, cues, and hand-made adjustments across projector moves and rescans.
//!
//! Faces are paired here. What that means for each surface is in `rematch_surfaces.rs`: it moves
//! with the face it lies on, or it stays where it is and is named with the reason.

use crate::scan::ScanData;
use lumap_core::geom::{Homography, Mat3, Vec2};
use lumap_core::project::{MadeFrom, Project, Surface};
use lumap_vision::shift::{self, EccSettings};
use lumap_vision::{Gray, Rgba};
use std::path::PathBuf;

/// Maximum number of faces paired on each side by the Hungarian solver.
pub const MAX_REMATCH_FACES: usize = 40;
/// The most a pair may cost to be a match at all; between the sure cost below and this the
/// person is asked. With the camera moved they are always asked: size, shape, colour and
/// neighbours cannot tell a thing from one like it hung elsewhere.
pub const ACCEPT_MAX_COST: f64 = 0.55;
/// The most a pair may cost to be taken without asking when the camera still sees the room from
/// the same place, so that how the two faces lie over each other counts too.
pub const SURE_COST_SAME_VIEW: f64 = 0.30;
/// Second-best candidate must be at least this many times worse to accept automatically.
pub const SECOND_BEST_RATIO: f64 = 1.5;
/// Minimum absolute gap between best and second-best cost to avoid twin-face swaps.
const MIN_COST_MARGIN: f64 = 0.05;
/// How far, as a share of the picture, the paired faces must have moved for the picture to count
/// as moved on the room: what stays then no longer lies on what it was made for.
const PICTURE_MOVED: f64 = 0.01;
/// How far, as a share of the picture, the paired faces may seem to have moved when nothing did:
/// what the two scans disagree by. Every surface then stays exactly where it was.
const STOOD_STILL: f64 = 0.003;
/// How far, as a share of its size, a corner of a thing may lie from where the camera saw it
/// before for the two outlines to be the same one, found again.
const SAME_CORNER: f64 = 0.04;
/// How near the picture's edge a corner counts as cut off by it: the thing may go on beyond.
const CUT_EDGE: f64 = 0.015;
/// How much of the picture a face covers to be the wall itself, which is no thing to go by.
const WHOLE_PICTURE: f64 = 0.9;
/// How much of the smaller of two outlines of a cut-off thing must lie on the other, in the
/// camera's picture, for both to be parts of one thing that stood still.
const SAME_PART: f64 = 0.85;

/// Compact geometric and appearance descriptor of a scanned room face.
#[derive(Debug, Clone, PartialEq)]
pub struct FaceDescriptor {
    /// Face identifier (`room.toml` face id, or fallback `"face-N"`).
    pub id: String,
    /// Human-readable face name (falls back to kind or id).
    pub name: String,
    /// Semantic face kind (e.g. `"door"`, `"panel"`, `"wall"`).
    pub kind: String,
    /// Face corners in projector pixels `[TL, TR, BR, BL]`.
    pub proj_quad: [Vec2; 4],
    /// Face corners in normalised projector coordinates `[0, 1]^2`.
    pub proj_norm: [Vec2; 4],
    /// Face corners in pixels of the scan's camera photo ([`ScanData::camera_photo`], which is
    /// smaller than a big camera's picture) when the correspondence map covers them.
    pub cam_quad: Option<[Vec2; 4]>,
    /// Area as a fraction of the projector image.
    pub area_norm: f64,
    /// Width-to-height ratio in projector pixels.
    pub aspect: f64,
    /// Centroid in normalised projector coordinates.
    pub centroid_norm: Vec2,
    /// Mean RGB colour (`0..=255`) sampled from the camera or projector photo.
    pub color: [f64; 3],
    /// Relative offsets from this face's centroid to other faces in the same scan.
    pub neighbours: Vec<Vec2>,
}

impl FaceDescriptor {
    fn display_label(&self) -> &str {
        if !self.name.trim().is_empty() {
            self.name.trim()
        } else if !self.kind.trim().is_empty() {
            self.kind.trim()
        } else {
            self.id.as_str()
        }
    }

    /// Whether the edge of the picture may cut it off, so its outline is not its whole shape.
    fn is_cut(&self) -> bool {
        let inside = CUT_EDGE..=1.0 - CUT_EDGE;
        let whole = |c: &Vec2| inside.contains(&c.x) && inside.contains(&c.y);
        !self.proj_norm.iter().all(whole)
    }

    /// Whether it is the wall the whole picture falls on.
    fn fills_the_picture(&self) -> bool {
        let picture = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
        convex_quad_iou(&self.proj_norm, &picture.map(|(x, y)| Vec2::new(x, y))) > WHOLE_PICTURE
    }

    /// What the person is asked about it. One nobody named is told by where it is.
    fn question(&self, like_it: bool, cut: bool) -> String {
        let label = self.display_label();
        let nameless = label == self.id
            || ["flat face", "face", "panel"].contains(&label.to_lowercase().as_str());
        let mut question = if nameless {
            let at = place_in_picture(self.centroid_norm);
            format!("Is the thing at the {at} of the picture the same in both photos?")
        } else {
            format!("Is this the same {label}?")
        };
        if like_it {
            question.push_str(" There is another one like it, so check which.");
        }
        if cut {
            question.push_str(" The edge of the projector's picture cuts it off.");
        }
        question
    }
}

/// Where `at` is in the picture, in words that follow "at the".
fn place_in_picture(at: Vec2) -> &'static str {
    let third = |v: f64| usize::from(v > 1.0 / 3.0) + usize::from(v > 2.0 / 3.0);
    [
        ["top left", "top", "top right"],
        ["left", "middle", "right"],
        ["bottom left", "bottom", "bottom right"],
    ][third(at.y)][third(at.x)]
}

/// Verified camera-to-camera transform from the old scan photo into the new scan photo.
#[derive(Debug, Clone, PartialEq)]
pub struct CameraMatch {
    /// Homography mapping old camera pixels into new camera pixels.
    pub homography: Homography,
    /// Registration correlation score (`-1..=1`).
    pub score: f64,
    /// Share of pixels consistent with the homography.
    pub inlier_fraction: f64,
    /// Maximum displacement of image corners in camera pixels.
    pub shift_px: f64,
}

/// Confidence verdict for one paired old/new face.
#[derive(Debug, Clone, PartialEq)]
pub enum MatchConfidence {
    /// Accepted automatically: cost is low and the runner-up is clearly worse.
    Accepted,
    /// Ambiguous or high-cost pair: ask the user with both pictures before moving.
    Ask {
        /// Plain-English confirmation question (e.g. `"Is this the same door?"`).
        question: String,
        /// Old face corners in old camera pixels, when available.
        old_cam_quad: Option<[Vec2; 4]>,
        /// New face corners in new camera pixels, when available.
        new_cam_quad: Option<[Vec2; 4]>,
        /// Cost of the best pairing.
        cost: f64,
        /// Cost of the closest alternative pairing.
        second_cost: f64,
    },
}

/// One pairing produced by the Hungarian solver between an old face and a new face.
#[derive(Debug, Clone, PartialEq)]
pub struct FacePair {
    /// Index in the old face list.
    pub old_index: usize,
    /// Index in the new face list.
    pub new_index: usize,
    /// Old face id.
    pub old_id: String,
    /// New face id.
    pub new_id: String,
    /// Old face label.
    pub old_name: String,
    /// New face label.
    pub new_name: String,
    /// Where the old outline lies in the new picture: where the camera sees it, or, when the
    /// camera or the thing itself moved, the new outline. `None` when that is not known.
    pub lands: Option<[Vec2; 4]>,
    /// True when `lands` was carried through the camera homography; false when it fell back
    /// to the new face's upright box.
    pub lands_followed: bool,
    /// Pairing cost (`0` = identical, higher = worse).
    pub cost: f64,
    /// Runner-up pairing cost (`f64::INFINITY` when no alternative exists).
    pub second_cost: f64,
    /// Automatic accept vs user confirmation prompt.
    pub confidence: MatchConfidence,
}

/// Complete rematch review for one projector after a rescan.
#[derive(Debug, Clone, PartialEq)]
#[allow(clippy::struct_excessive_bools)] // separate answers, any of them true alone
pub struct RematchPlan {
    /// Projector id.
    pub projector: String,
    /// The folder of the scan the surfaces lay on when this was worked out.
    pub old_folder: PathBuf,
    /// Fitted camera homography details, when the camera photos match well enough to carry
    /// outlines from one to the other.
    pub camera_match: Option<CameraMatch>,
    /// The things in the scan before: every face but the wall the whole picture falls on.
    pub things_before: Vec<FaceDescriptor>,
    /// The things in the new scan.
    pub things_now: Vec<FaceDescriptor>,
    /// Why nothing could be compared at all, when nothing could.
    pub no_match: Option<WhyStay>,
    /// The paired faces.
    pub face_pairs: Vec<FacePair>,
    /// What was decided for each surface when the scans were compared. What is done to the show
    /// during the review, and the answers, are laid over it (see `follow_show`).
    pub(crate) decided: Vec<SurfaceAction>,
    /// The person's answers, by the id of the thing asked about in the scan before.
    pub(crate) answers: Vec<(String, bool)>,
    /// What happens to each surface on this projector: every one of them is here once.
    pub actions: Vec<SurfaceAction>,
    /// Faces found in the new scan with no paired old face (offered, never auto-added).
    pub new_faces: Vec<FaceDescriptor>,
    /// Surfaces that move.
    pub moved_count: usize,
    /// Surfaces that stay where they are.
    pub stay_count: usize,
    /// Surfaces awaiting user confirmation.
    pub ask_count: usize,
    /// New faces offered for optional addition.
    pub new_count: usize,
    /// The projector's picture lands elsewhere in the room than in the scan before, or that
    /// cannot be told.
    pub picture_moved: bool,
    /// The person asked for the surfaces whose thing was not found to be turned off.
    pub turn_off: bool,
    /// Every surface is left where it is ([`RematchPlan::keep_all`])...
    pub(crate) keep: bool,
    /// ...because the person said the old places are right.
    pub kept: bool,
}

impl RematchPlan {
    /// Short summary shown above *Use new places* and *Keep the old places*.
    #[must_use]
    pub fn summary(&self) -> String {
        let mut parts = Vec::new();
        if self.moved_count > 0 {
            parts.push(format!("{} to move", self.moved_count));
        }
        if self.ask_count > 0 {
            parts.push(format!("{} to check", self.ask_count));
        }
        if self.stay_count > 0 {
            parts.push(format!("{} to stay", self.stay_count));
        }
        if self.new_count > 0 {
            parts.push(format!("{} new", self.new_count));
        }
        if parts.is_empty() {
            return "Nothing to move.".to_string();
        }
        let list = parts.join(", ");
        if self.nothing_matched() {
            format!("Nothing here could be matched to the scan before. {list}.")
        } else {
            format!("{list}.")
        }
    }

    /// Whether some surface stays because its thing was not found, so that turning those off
    /// is worth offering.
    #[must_use]
    pub fn some_not_found(&self) -> bool {
        self.actions.iter().any(SurfaceAction::not_found)
    }

    /// Whether no old and new face could be paired, so every surface stays where it is.
    #[must_use]
    pub fn nothing_matched(&self) -> bool {
        self.face_pairs.is_empty()
    }

    /// Whether the camera still sees the room from where it did.
    #[must_use]
    pub fn camera_same(&self) -> bool {
        self.camera_match.is_some()
    }

    fn recount(&mut self) {
        let count =
            |want: fn(&SurfaceAction) -> bool| self.actions.iter().filter(|a| want(a)).count();
        self.moved_count = count(SurfaceAction::moves);
        self.stay_count = count(|a| !a.moves() && !matches!(a, SurfaceAction::Ask { .. }));
        self.ask_count = count(|a| matches!(a, SurfaceAction::Ask { .. }));
        self.new_count = self.new_faces.len();
    }
}

/// Remember the original frame, including any guard inset, for later rescans.
pub(crate) fn remember_suggestion(surface: &mut Surface, scan: &ScanData, index: usize) {
    let corners = surface.warp.outer_corners();
    let model = scan.room_model();
    let face_id = if model.face.is_empty() {
        format!("face-{}", index + 1)
    } else {
        let Some(face) = extract_faces(scan)
            .into_iter()
            .filter(|face| convex_quad_iou(&corners, &face.proj_norm) > 0.5)
            .max_by(|a, b| {
                convex_quad_iou(&corners, &a.proj_norm)
                    .total_cmp(&convex_quad_iou(&corners, &b.proj_norm))
            })
        else {
            return;
        };
        face.id
    };
    surface.made_from = Some(MadeFrom {
        face_id,
        corners,
        not_seen: false,
    });
}

/// Builds a [`RematchPlan`] comparing `old_scan` and `new_scan` for `project`.
#[must_use]
pub fn plan_rematch(project: &Project, old_scan: &ScanData, new_scan: &ScanData) -> RematchPlan {
    let mut plan = build_plan(
        &new_scan.projector,
        &extract_faces(old_scan),
        &extract_faces(new_scan),
        match_cameras(old_scan, new_scan),
        &project.surfaces_for_output(&new_scan.projector),
    );
    plan.old_folder.clone_from(&old_scan.folder);
    plan
}

/// The plan when the scan before cannot be read: every surface stays, is named, and stands
/// where that scan had it.
#[must_use]
pub fn plan_unread(project: &Project, new_scan: &ScanData) -> RematchPlan {
    let mut plan = build_plan(
        &new_scan.projector,
        &[],
        &extract_faces(new_scan),
        None,
        &[],
    );
    plan.new_faces.clear();
    plan.no_match = Some(WhyStay::OldUnread);
    plan.replan(project);
    plan
}

/// Core planner operating on pre-extracted faces (also directly unit-testable without full scans).
#[must_use]
pub fn build_plan(
    projector: &str,
    old_faces: &[FaceDescriptor],
    new_faces: &[FaceDescriptor],
    camera_match: Option<CameraMatch>,
    surfaces: &[&Surface],
) -> RematchPlan {
    let things = |faces: &[FaceDescriptor]| -> Vec<FaceDescriptor> {
        let things = faces.iter().filter(|f| !f.fills_the_picture());
        things.take(MAX_REMATCH_FACES).cloned().collect()
    };
    let (old, new) = (things(old_faces), things(new_faces));
    let mut face_pairs = pair_faces(&old, &new, camera_match.as_ref().map(|m| &m.homography));
    keep_what_stood(&old, &mut face_pairs);
    let new_faces = new
        .iter()
        .enumerate()
        .filter(|(i, _)| face_pairs.iter().all(|p| p.new_index != *i))
        .map(|(_, f)| f.clone())
        .collect();
    let mut plan = RematchPlan {
        projector: projector.to_string(),
        old_folder: PathBuf::new(),
        camera_match,
        picture_moved: picture_moved(&old, &face_pairs),
        things_before: old,
        things_now: new,
        no_match: None,
        face_pairs,
        decided: Vec::new(),
        answers: Vec::new(),
        actions: Vec::new(),
        new_faces,
        moved_count: 0,
        stay_count: 0,
        ask_count: 0,
        new_count: 0,
        turn_off: false,
        keep: false,
        kept: false,
    };
    plan.decided = surfaces.iter().map(|s| plan.decide(s)).collect();
    plan.actions.clone_from(&plan.decided);
    plan.recount();
    plan
}

/// Whether the middle pair's faces lie elsewhere in the picture than before; `true` with no pair
/// to tell by.
fn picture_moved(old: &[FaceDescriptor], pairs: &[FacePair]) -> bool {
    middle_shift(old, pairs).is_none_or(|d| d > PICTURE_MOVED)
}

/// How far the middle pair's outline went in the picture; of two, the one that went less, since
/// a thing can be moved by itself.
fn middle_shift(old: &[FaceDescriptor], pairs: &[FacePair]) -> Option<f64> {
    let mut by: Vec<f64> = pairs
        .iter()
        .filter_map(|p| Some((&old[p.old_index].proj_norm, p.lands?)))
        .map(|(a, b)| a.iter().zip(&b).map(|(a, b)| a.distance(*b)).sum::<f64>() / 4.0)
        .collect();
    by.sort_by(f64::total_cmp);
    by.get(by.len().saturating_sub(1) / 2).copied()
}

/// When the picture still falls where it did, the outlines that seem to have moved by next to
/// nothing did not move at all: a surface is never nudged by what two scans disagree by.
fn keep_what_stood(old: &[FaceDescriptor], pairs: &mut [FacePair]) {
    if middle_shift(old, pairs).is_none_or(|d| d > STOOD_STILL) {
        return;
    }
    for pair in pairs {
        let was = old[pair.old_index].proj_norm;
        let near = |now: [Vec2; 4]| {
            was.iter()
                .zip(&now)
                .all(|(a, b)| a.distance(*b) <= PICTURE_MOVED)
        };
        if pair.lands.is_some_and(near) {
            pair.lands = Some(was);
        }
    }
}

/// Pairs the faces so that all pairs together cost least, and leaves out pairs that cost too much
/// to be one thing. `carry` takes the old camera photo to the new one when both see the room from
/// one place.
fn pair_faces(
    old: &[FaceDescriptor],
    new: &[FaceDescriptor],
    carry: Option<&Homography>,
) -> Vec<FacePair> {
    let costs: Vec<Vec<f64>> = old
        .iter()
        .map(|of| new.iter().map(|nf| pair_cost(of, nf, carry)).collect())
        .collect();
    let mut pairs = Vec::new();
    for (oi, ni) in hungarian_assign(&costs) {
        let cost = costs[oi][ni];
        // A rectangular assignment can force a vanished face onto an unrelated new one.
        if !cost.is_finite() || cost > ACCEPT_MAX_COST {
            continue;
        }
        let second_cost = second_best_cost(&costs, oi, ni);
        let (of, nf) = (&old[oi], &new[ni]);
        let cut = of.is_cut() || nf.is_cut();
        let clear = !second_cost.is_finite()
            || (second_cost >= SECOND_BEST_RATIO * cost && second_cost - cost >= MIN_COST_MARGIN);
        let sure = clear
            && same_kind(of, nf)
            && !cut
            && cost <= SURE_COST_SAME_VIEW
            && carry.is_some_and(|h| corners_agree(of, nf, h));
        let confidence = if sure {
            MatchConfidence::Accepted
        } else {
            MatchConfidence::Ask {
                question: of.question(has_twin(old, oi) || has_twin(new, ni), cut),
                old_cam_quad: of.cam_quad,
                new_cam_quad: nf.cam_quad,
                cost,
                second_cost,
            }
        };
        let (lands, lands_followed) = old_outline_now(of, nf, carry);
        pairs.push(FacePair {
            old_index: oi,
            new_index: ni,
            old_id: of.id.clone(),
            new_id: nf.id.clone(),
            old_name: of.display_label().to_string(),
            new_name: nf.display_label().to_string(),
            lands,
            lands_followed,
            cost,
            second_cost,
            confidence,
        });
    }
    pairs
}

/// Where the outline of `of` lies in the new picture. It is followed through the camera, from the
/// old photo to the new, and from there to the projector by the new outline, which lies on the
/// same plane: so a surface keeps the very shape it was given, whatever part of the thing the new
/// scan found. A thing that was itself moved without turning takes its outline along. With the
/// camera moved, or the thing turned, only the new outline is left to go by, and for a thing the
/// picture's edge cuts off not even that.
fn old_outline_now(
    of: &FaceDescriptor,
    nf: &FaceDescriptor,
    carry: Option<&Homography>,
) -> (Option<[Vec2; 4]>, bool) {
    let whole = !of.is_cut() && !nf.is_cut();
    let followed = || {
        let seen = nf.cam_quad?;
        let carried = map_quad(&of.cam_quad?, carry?)?;
        let by = quad_centroid(&seen) - quad_centroid(&carried);
        let along = carried.map(|c| c + by);
        let near = across(&carried) * SAME_CORNER;
        let common = share_inside(&carried, &seen).max(share_inside(&seen, &carried));
        let at = if whole && by.length() > near && corners_within(&along, &seen, near) {
            along
        } else if common >= SAME_PART {
            carried
        } else {
            return None;
        };
        map_quad(&at, &Homography::from_points(seen, nf.proj_norm).ok()?)
    };
    match followed() {
        Some(q) => (Some(q), true),
        None => (whole.then_some(nf.proj_norm), false),
    }
}

/// How far it is across `q`, from corner to corner.
fn across(q: &[Vec2; 4]) -> f64 {
    f64::midpoint(q[0].distance(q[2]), q[1].distance(q[3]))
}

/// Whether each corner of `a` is within `near` of the same corner of `b`.
fn corners_within(a: &[Vec2; 4], b: &[Vec2; 4], near: f64) -> bool {
    a.iter().zip(b).all(|(a, b)| a.distance(*b) <= near)
}

/// Whether the two scans say the faces are one kind of thing. A scan with no room model calls
/// every face `"face"`, which says nothing.
fn same_kind(a: &FaceDescriptor, b: &FaceDescriptor) -> bool {
    let says = |f: &FaceDescriptor| !f.kind.trim().is_empty() && f.kind != "face";
    !says(a) || !says(b) || a.kind == b.kind
}

/// Whether each corner of the old face, carried into the new photo, lies on the same corner of
/// the new one, give or take what finding it again differs by. A face found only in part, or
/// whose corners are counted from another side, does not agree.
fn corners_agree(of: &FaceDescriptor, nf: &FaceDescriptor, carry: &Homography) -> bool {
    let (Some(old), Some(new)) = (of.cam_quad, nf.cam_quad) else {
        return false;
    };
    let Some(carried) = map_quad(&old, carry) else {
        return false;
    };
    corners_within(&carried, &new, across(&carried) * SAME_CORNER)
}

/// Whether another face of the same scan looks just like `faces[at]`: worth a word in the
/// question, since the likeness alone cannot tell them apart.
fn has_twin(faces: &[FaceDescriptor], at: usize) -> bool {
    let f = &faces[at];
    faces.iter().enumerate().any(|(i, other)| {
        i != at
            && same_kind(other, f)
            && (other.aspect / f.aspect - 1.0).abs() < MIN_COST_MARGIN
            && (other.area_norm / f.area_norm - 1.0).abs() < MIN_COST_MARGIN
            && rgb_distance(other.color, f.color) < MIN_COST_MARGIN
    })
}

/// Extracts up to [`MAX_REMATCH_FACES`] face descriptors from `scan`.
#[must_use]
pub fn extract_faces(scan: &ScanData) -> Vec<FaceDescriptor> {
    let pw = f64::from(scan.corr.proj_w.max(1));
    let ph = f64::from(scan.corr.proj_h.max(1));
    let cam = scan.camera_photo();
    // The map is in the camera's own pixels, the photo often smaller.
    let to_photo = Vec2::new(
        f64::from(cam.width) / f64::from(scan.corr.cam_w.max(1)),
        f64::from(cam.height) / f64::from(scan.corr.cam_h.max(1)),
    );
    let model = scan.room_model();

    let mut raw: Vec<(String, String, String, [Vec2; 4])> = if model.face.is_empty() {
        scan.found
            .iter()
            .enumerate()
            .filter_map(|(i, sug)| {
                let q = quad_from_points(&sug.points)?;
                Some((
                    format!("face-{}", i + 1),
                    sug.label.clone(),
                    "face".to_string(),
                    q,
                ))
            })
            .collect()
    } else {
        model
            .face
            .iter()
            .map(|f| {
                let q = [
                    Vec2::new(f.frame[0][0], f.frame[0][1]),
                    Vec2::new(f.frame[1][0], f.frame[1][1]),
                    Vec2::new(f.frame[2][0], f.frame[2][1]),
                    Vec2::new(f.frame[3][0], f.frame[3][1]),
                ];
                (f.id.clone(), f.name.clone(), f.kind.clone(), q)
            })
            .collect()
    };

    raw.retain(|(_, _, _, q)| quad_area(q) >= 4.0);
    if raw.len() > MAX_REMATCH_FACES {
        raw.sort_by(|a, b| {
            let a_named = !a.1.trim().is_empty();
            let b_named = !b.1.trim().is_empty();
            b_named
                .cmp(&a_named)
                .then_with(|| quad_area(&b.3).total_cmp(&quad_area(&a.3)))
        });
        raw.truncate(MAX_REMATCH_FACES);
    }

    let mut faces: Vec<FaceDescriptor> = raw
        .into_iter()
        .map(|(id, name, kind, proj_quad)| {
            let proj_norm = proj_quad.map(|p| Vec2::new(p.x / pw, p.y / ph));
            let cam_quad = proj_to_cam_quad(scan, &proj_quad)
                .map(|q| q.map(|p| Vec2::new(p.x * to_photo.x, p.y * to_photo.y)));
            let area_norm = (quad_area(&proj_quad) / (pw * ph)).clamp(1e-6, 1.0);
            let width =
                0.5 * (proj_quad[0].distance(proj_quad[1]) + proj_quad[3].distance(proj_quad[2]));
            let height =
                0.5 * (proj_quad[0].distance(proj_quad[3]) + proj_quad[1].distance(proj_quad[2]));
            let aspect = (width / height.max(1e-6)).clamp(0.05, 20.0);
            let centroid_norm = quad_centroid(&proj_norm);
            let color = cam_quad.as_ref().map_or_else(
                || sample_mean_rgb(&scan.photo, &proj_quad),
                |cq| sample_mean_rgb(&cam, cq),
            );
            FaceDescriptor {
                id,
                name,
                kind,
                proj_quad,
                proj_norm,
                cam_quad,
                area_norm,
                aspect,
                centroid_norm,
                color,
                neighbours: Vec::new(),
            }
        })
        .collect();

    populate_neighbours(&mut faces);
    faces
}

/// Fills `neighbours` relative offset vectors for every face in a slice.
pub fn populate_neighbours(faces: &mut [FaceDescriptor]) {
    let centroids: Vec<Vec2> = faces.iter().map(|f| f.centroid_norm).collect();
    for (i, face) in faces.iter_mut().enumerate() {
        let mut offs: Vec<Vec2> = centroids
            .iter()
            .enumerate()
            .filter(|(j, _)| *j != i)
            .map(|(_, c)| *c - face.centroid_norm)
            .collect();
        offs.sort_by(|a, b| a.length().total_cmp(&b.length()));
        offs.truncate(6);
        face.neighbours = offs;
    }
}

/// Matches old `camera.png` onto new `camera.png` using `shift.rs` translation search + ECC homography.
#[must_use]
pub fn match_cameras(old_scan: &ScanData, new_scan: &ScanData) -> Option<CameraMatch> {
    let old_rgba = old_scan.camera_photo();
    let new_rgba = new_scan.camera_photo();
    let old_raw = Gray::from_rgba(&old_rgba);
    let new_gray = Gray::from_rgba(&new_rgba);
    match_camera_grays(&old_raw, &new_gray)
}

/// Matches two grayscale camera images using `shift::estimate` followed by `shift::ecc_homography`.
#[must_use]
pub fn match_camera_grays(old_gray: &Gray, new_gray: &Gray) -> Option<CameraMatch> {
    if old_gray.width < 16 || old_gray.height < 16 || new_gray.width < 16 || new_gray.height < 16 {
        return None;
    }
    let (same_size, sx, sy) = (
        old_gray.width == new_gray.width && old_gray.height == new_gray.height,
        f64::from(new_gray.width) / f64::from(old_gray.width),
        f64::from(new_gray.height) / f64::from(old_gray.height),
    );
    let old_scaled = if same_size {
        old_gray.clone()
    } else {
        resize_gray(old_gray, new_gray.width, new_gray.height)
    };
    let reach = (new_gray.width.max(new_gray.height) / 3).max(80);
    let scale_m = Mat3([sx, 0.0, 0.0, 0.0, sy, 0.0, 0.0, 0.0, 1.0]);
    let settings = EccSettings {
        reach,
        max_iters: 20,
        min_score: shift::ECC_SURE,
        robust: true,
        min_signal: 1.0,
    };
    if let Some(res) = shift::ecc_homography(&old_scaled, new_gray, &settings) {
        if res.sure() {
            let h = if same_size {
                res.homography
            } else {
                Homography::from_matrix(res.homography.matrix().mul(&scale_m)).ok()?
            };
            return Some(CameraMatch {
                homography: h,
                score: res.score,
                inlier_fraction: res.inlier_fraction,
                shift_px: res.max_corner_shift,
            });
        }
    }
    if let Some(s) = shift::estimate(&old_scaled, new_gray, reach).filter(shift::Shift::sure) {
        let t = Mat3([1.0, 0.0, s.dx, 0.0, 1.0, s.dy, 0.0, 0.0, 1.0]);
        let m = if same_size { t } else { t.mul(&scale_m) };
        let h = Homography::from_matrix(m).ok()?;
        return Some(CameraMatch {
            homography: h,
            score: s.score,
            inlier_fraction: 1.0,
            shift_px: s.distance(),
        });
    }
    None
}

/// Computes pairing cost between an old face and a new face.
/// Lower is better (`0.0` = exact match). Leaves out overlap when `cam_h` is `None`.
#[must_use]
pub fn pair_cost(
    old_face: &FaceDescriptor,
    new_face: &FaceDescriptor,
    cam_h: Option<&Homography>,
) -> f64 {
    let size_diff = ((old_face.area_norm / new_face.area_norm.max(1e-6))
        .ln()
        .abs()
        / 1.5)
        .min(1.0);
    let aspect_diff = ((old_face.aspect / new_face.aspect.max(1e-6)).ln().abs() / 1.2).min(1.0);
    let size_shape = 0.6 * size_diff + 0.4 * aspect_diff;
    let neighbour = neighbour_cost(&old_face.neighbours, &new_face.neighbours);
    let color = rgb_distance(old_face.color, new_face.color);

    let overlap_cost = match (cam_h, old_face.cam_quad, new_face.cam_quad) {
        (Some(h), Some(oq), Some(nq)) => {
            map_quad(&oq, h).map(|carried| 1.0 - convex_quad_iou(&carried, &nq))
        }
        _ => None,
    };

    match overlap_cost {
        Some(ov) => 0.50 * ov + 0.20 * size_shape + 0.15 * neighbour + 0.15 * color,
        None => 0.40 * size_shape + 0.35 * neighbour + 0.25 * color,
    }
}

fn neighbour_cost(a: &[Vec2], b: &[Vec2]) -> f64 {
    if a.is_empty() && b.is_empty() {
        return 0.0;
    }
    if a.is_empty() || b.is_empty() {
        return 0.5;
    }
    let avg_best = |src: &[Vec2], dst: &[Vec2]| -> f64 {
        let sum: f64 = src
            .iter()
            .map(|p| {
                dst.iter()
                    .map(|q| p.distance(*q))
                    .fold(f64::INFINITY, f64::min)
                    .min(1.0)
            })
            .sum();
        sum / src.len() as f64
    };
    (0.5 * (avg_best(a, b) + avg_best(b, a))).min(1.0)
}

fn rgb_distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    let dr = a[0] - b[0];
    let dg = a[1] - b[1];
    let db = a[2] - b[2];
    ((dr * dr + dg * dg + db * db).sqrt() / (255.0 * 3.0_f64.sqrt())).min(1.0)
}

fn second_best_cost(costs: &[Vec<f64>], row: usize, col: usize) -> f64 {
    let mut best = f64::INFINITY;
    for (c, &v) in costs[row].iter().enumerate() {
        if c != col && v < best {
            best = v;
        }
    }
    for (r, r_vals) in costs.iter().enumerate() {
        if r != row {
            let v = r_vals[col];
            if v < best {
                best = v;
            }
        }
    }
    best
}

/// Optimal minimum-cost assignment for a rectangular matrix (`<= 40 x 40`).
#[must_use]
pub fn hungarian_assign(costs: &[Vec<f64>]) -> Vec<(usize, usize)> {
    let rows = costs.len();
    let cols = costs.first().map_or(0, Vec::len);
    if rows == 0 || cols == 0 {
        return Vec::new();
    }
    let n = rows.max(cols).min(MAX_REMATCH_FACES);
    let big = 1e6_f64;
    let mut u = vec![0.0_f64; n + 1];
    let mut v = vec![0.0_f64; n + 1];
    let mut p = vec![0_usize; n + 1];
    let mut way = vec![0_usize; n + 1];
    for i in 1..=n {
        p[0] = i;
        let mut j0 = 0_usize;
        let mut minv = vec![f64::INFINITY; n + 1];
        let mut used = vec![false; n + 1];
        loop {
            used[j0] = true;
            let i0 = p[j0];
            let mut delta = f64::INFINITY;
            let mut j1 = 0_usize;
            for j in 1..=n {
                if used[j] {
                    continue;
                }
                let raw = if i0 <= rows && j <= cols {
                    let val = costs[i0 - 1][j - 1];
                    if val.is_finite() {
                        val.clamp(0.0, 1e5)
                    } else {
                        big
                    }
                } else {
                    big
                };
                let cur = raw - u[i0] - v[j];
                if cur < minv[j] {
                    minv[j] = cur;
                    way[j] = j0;
                }
                if minv[j] < delta {
                    delta = minv[j];
                    j1 = j;
                }
            }
            if j1 == 0 {
                break;
            }
            for j in 0..=n {
                if used[j] {
                    u[p[j]] += delta;
                    v[j] -= delta;
                } else {
                    minv[j] -= delta;
                }
            }
            j0 = j1;
            if p[j0] == 0 {
                break;
            }
        }
        loop {
            let j1 = way[j0];
            p[j0] = p[j1];
            j0 = j1;
            if j0 == 0 {
                break;
            }
        }
    }
    let mut pairs = Vec::new();
    for (j, &i) in p.iter().enumerate().take(n + 1).skip(1) {
        if i >= 1 && i <= rows && j <= cols {
            pairs.push((i - 1, j - 1));
        }
    }
    pairs.sort_by_key(|&(r, _)| r);
    pairs
}

#[path = "rematch_geometry.rs"]
mod geometry;
use geometry::{
    convex_quad_iou, map_quad, proj_to_cam_quad, quad_area, quad_centroid, quad_from_points,
    resize_gray, sample_mean_rgb, share_inside,
};
#[path = "rematch_surfaces.rs"]
mod surfaces;
pub(crate) use surfaces::{fit_on, leave_all_behind};
#[path = "rematch_answers.rs"]
mod answers;
pub use answers::Answered;
pub use surfaces::{Applied, FaceMove, SurfaceAction, WhyStay};

#[doc(hidden)]
#[path = "rematch_fixture.rs"]
pub mod fixture;

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "rematch_tests.rs"]
mod tests;
