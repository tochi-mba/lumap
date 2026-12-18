//! Rematching a new scan's room faces to the previous scan's faces so surfaces keep their names,
//! content, cues, and hand-made adjustments across projector moves and rescans.

use crate::scan::ScanData;
use lumap_core::geom::{Homography, Mat3, Vec2};
use lumap_core::project::{MadeFrom, Project, Surface};
#[cfg(test)]
use lumap_core::warp::Quad;
use lumap_core::warp::WarpKind;
use lumap_vision::shift::{self, EccSettings};
use lumap_vision::{Gray, Rgba};

/// Maximum number of faces paired on each side by the Hungarian solver.
pub const MAX_REMATCH_FACES: usize = 40;
/// Maximum corner movement (in projector pixels) that still counts as untouched.
pub const UNTOUCHED_PX: f64 = 0.5;
/// Maximum combined match cost allowed for automatic acceptance.
pub const ACCEPT_MAX_COST: f64 = 0.55;
/// Second-best candidate must be at least this many times worse to accept automatically.
pub const SECOND_BEST_RATIO: f64 = 1.5;
/// Minimum absolute gap between best and second-best cost to avoid twin-face swaps.
const MIN_COST_MARGIN: f64 = 0.05;
/// Label shown for surfaces whose face was not found in the new scan.
pub const NOT_SEEN_LABEL: &str = "not seen this time";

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
    /// Face corners in camera pixels when the correspondence map covers them.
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
    /// Pairing cost (`0` = identical, higher = worse).
    pub cost: f64,
    /// Runner-up pairing cost (`f64::INFINITY` when no alternative exists).
    pub second_cost: f64,
    /// Automatic accept vs user confirmation prompt.
    pub confidence: MatchConfidence,
}

/// Planned action for one existing surface when a rescan is reviewed.
#[derive(Debug, Clone, PartialEq)]
pub enum SurfaceAction {
    /// Untouched surface moved directly onto the new face geometry.
    MoveUntouched {
        /// Surface id.
        surface_id: String,
        /// Matched face id in the new scan.
        new_face_id: String,
        /// New corners in normalised projector coordinates.
        new_corners: [Vec2; 4],
        /// New warp preserving Bezier meshes when present.
        new_warp: WarpKind,
    },
    /// Hand-changed surface moved onto the new face with its user edit reapplied locally.
    MoveHandChanged {
        /// Surface id.
        surface_id: String,
        /// Matched face id in the new scan.
        new_face_id: String,
        /// New base face corners in normalised projector coordinates.
        new_corners: [Vec2; 4],
        /// New warp with user edits mapped into the new face's frame.
        new_warp: WarpKind,
    },
    /// Free-hand surface carried by the matched face it lies on.
    CarryFreeHand {
        /// Surface id.
        surface_id: String,
        /// Matched new carrier face id.
        carrier_face_id: String,
        /// Transported warp.
        new_warp: WarpKind,
    },
    /// Ambiguous match awaiting user confirmation before moving.
    Ask {
        /// Surface id.
        surface_id: String,
        /// Plain-English question (e.g. `"Is this the same door?"`).
        question: String,
        /// Old face id.
        old_face_id: String,
        /// Proposed new face id.
        new_face_id: String,
        /// Proposed new base face corners.
        new_corners: [Vec2; 4],
        /// Proposed new warp if the user says yes.
        new_warp: WarpKind,
        /// True when the surface was untouched relative to `made_from`.
        untouched: bool,
        /// Old face quad in old camera pixels.
        old_cam_quad: Option<[Vec2; 4]>,
        /// New face quad in new camera pixels.
        new_cam_quad: Option<[Vec2; 4]>,
    },
    /// Surface whose face was not seen this time: never deleted, goes dark.
    NotSeen {
        /// Surface id.
        surface_id: String,
        /// Plain-English status label (`"not seen this time"`).
        label: String,
    },
}

/// Complete rematch review for one projector after a rescan.
#[derive(Debug, Clone, PartialEq)]
pub struct RematchPlan {
    /// Projector id.
    pub projector: String,
    /// True when the camera photo matched well enough to carry overlap across scans.
    pub camera_same: bool,
    /// Fitted camera homography details when available.
    pub camera_match: Option<CameraMatch>,
    /// All paired faces returned by the Hungarian solver.
    pub face_pairs: Vec<FacePair>,
    /// Planned actions for existing surfaces on this projector.
    pub actions: Vec<SurfaceAction>,
    /// Faces found in the new scan with no paired old face (offered, never auto-added).
    pub new_faces: Vec<FaceDescriptor>,
    /// Surfaces ready to move automatically.
    pub moved_count: usize,
    /// Surfaces not seen in the new scan.
    pub not_seen_count: usize,
    /// Surfaces awaiting user confirmation.
    pub ask_count: usize,
    /// New faces offered for optional addition.
    pub new_count: usize,
    /// True when no old or new faces could be paired at all (caller falls back to legacy realign).
    pub fallback_no_match: bool,
}

impl RematchPlan {
    /// Short summary string shown next to *Use* and *Keep the old places*.
    #[must_use]
    pub fn summary(&self) -> String {
        if self.fallback_no_match {
            return "No match found; kept the old places.".to_string();
        }
        let mut parts = Vec::new();
        if self.moved_count > 0 {
            parts.push(format!("{} moved", self.moved_count));
        }
        if self.ask_count > 0 {
            parts.push(format!("{} to check", self.ask_count));
        }
        if self.not_seen_count > 0 {
            parts.push(format!("{} not seen", self.not_seen_count));
        }
        if self.new_count > 0 {
            parts.push(format!("{} new", self.new_count));
        }
        if parts.is_empty() {
            "Nothing changed".to_string()
        } else {
            parts.join(", ")
        }
    }

    /// True when any surface action is ready to apply or review.
    #[must_use]
    pub fn has_changes(&self) -> bool {
        self.moved_count > 0 || self.not_seen_count > 0 || self.ask_count > 0 || self.new_count > 0
    }

    /// Records the user's answer to an ambiguous `"Is this the same ...?"` prompt.
    pub fn answer_question(&mut self, surface_id: &str, accept: bool) {
        let mut updated = None;
        for action in &self.actions {
            if let SurfaceAction::Ask {
                surface_id: sid,
                new_face_id,
                new_corners,
                new_warp,
                untouched,
                ..
            } = action
            {
                if sid == surface_id {
                    updated = Some(if accept {
                        if *untouched {
                            SurfaceAction::MoveUntouched {
                                surface_id: sid.clone(),
                                new_face_id: new_face_id.clone(),
                                new_corners: *new_corners,
                                new_warp: new_warp.clone(),
                            }
                        } else {
                            SurfaceAction::MoveHandChanged {
                                surface_id: sid.clone(),
                                new_face_id: new_face_id.clone(),
                                new_corners: *new_corners,
                                new_warp: new_warp.clone(),
                            }
                        }
                    } else {
                        SurfaceAction::NotSeen {
                            surface_id: sid.clone(),
                            label: NOT_SEEN_LABEL.to_string(),
                        }
                    });
                    break;
                }
            }
        }
        if let Some(next) = updated {
            if let Some(slot) = self
                .actions
                .iter_mut()
                .find(|a| action_surface_id(a) == surface_id)
            {
                *slot = next;
                self.recount();
            }
        }
    }

    /// Applies accepted moves and missing-surface marks to `project` in place.
    /// Missing surfaces are never deleted: they keep content/cues and go dark.
    /// New faces are never added automatically.
    pub fn apply_edits(&self, project: &mut Project) {
        if self.fallback_no_match {
            return;
        }
        for action in &self.actions {
            match action {
                SurfaceAction::MoveUntouched {
                    surface_id,
                    new_face_id,
                    new_corners,
                    new_warp,
                }
                | SurfaceAction::MoveHandChanged {
                    surface_id,
                    new_face_id,
                    new_corners,
                    new_warp,
                } => {
                    if let Some(s) = project.surface_mut(surface_id) {
                        s.follow(new_warp.clone());
                        if s.made_from.as_ref().is_some_and(|origin| origin.not_seen) {
                            s.visible = true;
                        }
                        s.made_from = Some(MadeFrom {
                            face_id: new_face_id.clone(),
                            corners: *new_corners,
                            not_seen: false,
                        });
                    }
                }
                SurfaceAction::CarryFreeHand {
                    surface_id,
                    new_warp,
                    ..
                } => {
                    if let Some(s) = project.surface_mut(surface_id) {
                        s.follow(new_warp.clone());
                    }
                }
                SurfaceAction::NotSeen { surface_id, .. } => {
                    if let Some(s) = project.surface_mut(surface_id) {
                        s.visible = false;
                        if let Some(mf) = &mut s.made_from {
                            mf.not_seen = true;
                        }
                    }
                }
                SurfaceAction::Ask { .. } => {}
            }
        }
    }

    fn recount(&mut self) {
        self.moved_count = 0;
        self.not_seen_count = 0;
        self.ask_count = 0;
        for a in &self.actions {
            match a {
                SurfaceAction::MoveUntouched { .. }
                | SurfaceAction::MoveHandChanged { .. }
                | SurfaceAction::CarryFreeHand { .. } => self.moved_count += 1,
                SurfaceAction::NotSeen { .. } => self.not_seen_count += 1,
                SurfaceAction::Ask { .. } => self.ask_count += 1,
            }
        }
        self.new_count = self.new_faces.len();
    }
}

fn action_surface_id(a: &SurfaceAction) -> &str {
    match a {
        SurfaceAction::MoveUntouched { surface_id, .. }
        | SurfaceAction::MoveHandChanged { surface_id, .. }
        | SurfaceAction::CarryFreeHand { surface_id, .. }
        | SurfaceAction::Ask { surface_id, .. }
        | SurfaceAction::NotSeen { surface_id, .. } => surface_id.as_str(),
    }
}

/// Remember the original frame, including any guard inset, for later rescans.
pub(crate) fn remember_suggestion(surface: &mut Surface, scan: &ScanData, index: usize) {
    let corners = outer_corners(&surface.warp);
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
    let old_faces = extract_faces(old_scan);
    let new_faces = extract_faces(new_scan);
    let camera_match = match_cameras(old_scan, new_scan);
    let surfaces = project.surfaces_for_output(&new_scan.projector);
    let proj_w = new_scan.corr.proj_w.max(1);
    let proj_h = new_scan.corr.proj_h.max(1);
    build_plan(
        &new_scan.projector,
        &old_faces,
        &new_faces,
        camera_match,
        &surfaces,
        proj_w,
        proj_h,
    )
}

/// Core planner operating on pre-extracted faces (also directly unit-testable without full scans).
#[must_use]
#[allow(clippy::too_many_lines)]
pub fn build_plan(
    projector: &str,
    old_faces: &[FaceDescriptor],
    new_faces: &[FaceDescriptor],
    camera_match: Option<CameraMatch>,
    surfaces: &[&Surface],
    proj_w: u32,
    proj_h: u32,
) -> RematchPlan {
    let camera_same = camera_match.is_some();
    if old_faces.is_empty() && new_faces.is_empty() {
        return RematchPlan {
            projector: projector.to_string(),
            camera_same,
            camera_match,
            face_pairs: Vec::new(),
            actions: Vec::new(),
            new_faces: Vec::new(),
            moved_count: 0,
            not_seen_count: 0,
            ask_count: 0,
            new_count: 0,
            fallback_no_match: true,
        };
    }
    let old_n = old_faces.len().min(MAX_REMATCH_FACES);
    let new_n = new_faces.len().min(MAX_REMATCH_FACES);
    let old_slice = &old_faces[..old_n];
    let new_slice = &new_faces[..new_n];
    let cam_h = camera_match.as_ref().map(|m| &m.homography);

    let costs: Vec<Vec<f64>> = old_slice
        .iter()
        .map(|of| {
            new_slice
                .iter()
                .map(|nf| pair_cost(of, nf, cam_h))
                .collect()
        })
        .collect();

    let assigned = hungarian_assign(&costs);
    let mut used_new = vec![false; new_n];
    let mut face_pairs = Vec::with_capacity(assigned.len());

    for (oi, ni) in assigned {
        let best = costs[oi][ni];
        // A rectangular assignment can force a vanished face onto an unrelated new one.
        if !best.is_finite() || best > ACCEPT_MAX_COST {
            continue;
        }
        used_new[ni] = true;
        let second = second_best_cost(&costs, oi, ni);
        let of = &old_slice[oi];
        let nf = &new_slice[ni];
        // Neighbour position alone cannot disambiguate identical doors after a camera move.
        let twin = cam_h.is_none()
            && new_slice.iter().enumerate().any(|(i, candidate)| {
                i != ni
                    && candidate.kind == nf.kind
                    && (candidate.aspect / nf.aspect - 1.0).abs() < MIN_COST_MARGIN
                    && (candidate.area_norm / nf.area_norm - 1.0).abs() < MIN_COST_MARGIN
                    && rgb_distance(candidate.color, nf.color) < MIN_COST_MARGIN
            });
        let accepted = !twin
            && (!second.is_finite()
                || (second >= SECOND_BEST_RATIO * best && (second - best) >= MIN_COST_MARGIN));
        let label = of.display_label();
        let confidence = if accepted {
            MatchConfidence::Accepted
        } else {
            MatchConfidence::Ask {
                question: format!("Is this the same {label}?"),
                old_cam_quad: of.cam_quad,
                new_cam_quad: nf.cam_quad,
                cost: best,
                second_cost: second,
            }
        };
        face_pairs.push(FacePair {
            old_index: oi,
            new_index: ni,
            old_id: of.id.clone(),
            new_id: nf.id.clone(),
            old_name: label.to_string(),
            new_name: nf.display_label().to_string(),
            cost: best,
            second_cost: second,
            confidence,
        });
    }

    let unmatched_new: Vec<FaceDescriptor> = new_slice
        .iter()
        .enumerate()
        .filter(|(idx, _)| !used_new[*idx])
        .map(|(_, f)| f.clone())
        .collect();

    let mut actions = Vec::new();
    for s in surfaces {
        if let Some(action) =
            plan_surface_action(s, old_slice, new_slice, &face_pairs, proj_w, proj_h)
        {
            actions.push(action);
        }
    }

    let fallback_no_match = face_pairs.is_empty();
    if fallback_no_match {
        actions.clear();
    }
    let mut plan = RematchPlan {
        projector: projector.to_string(),
        camera_same,
        camera_match,
        face_pairs,
        actions,
        new_faces: unmatched_new,
        moved_count: 0,
        not_seen_count: 0,
        ask_count: 0,
        new_count: 0,
        fallback_no_match,
    };
    plan.recount();
    plan
}

fn plan_surface_action(
    s: &Surface,
    old_faces: &[FaceDescriptor],
    new_faces: &[FaceDescriptor],
    pairs: &[FacePair],
    proj_w: u32,
    proj_h: u32,
) -> Option<SurfaceAction> {
    if let Some(mf) = &s.made_from {
        let Some(pair) = pairs.iter().find(|p| p.old_id == mf.face_id) else {
            return Some(SurfaceAction::NotSeen {
                surface_id: s.id.clone(),
                label: NOT_SEEN_LABEL.to_string(),
            });
        };
        let nf = &new_faces[pair.new_index];
        let current = outer_corners(&s.warp);
        let untouched = mf.is_untouched(&current, proj_w, proj_h);
        let new_warp = if untouched {
            transport_warp_to_quad(&s.warp, current, nf.proj_norm)
        } else {
            transport_warp_to_quad(&s.warp, mf.corners, nf.proj_norm)
        };
        return Some(match &pair.confidence {
            MatchConfidence::Accepted if untouched => SurfaceAction::MoveUntouched {
                surface_id: s.id.clone(),
                new_face_id: nf.id.clone(),
                new_corners: nf.proj_norm,
                new_warp,
            },
            MatchConfidence::Accepted => SurfaceAction::MoveHandChanged {
                surface_id: s.id.clone(),
                new_face_id: nf.id.clone(),
                new_corners: nf.proj_norm,
                new_warp,
            },
            MatchConfidence::Ask {
                question,
                old_cam_quad,
                new_cam_quad,
                ..
            } => SurfaceAction::Ask {
                surface_id: s.id.clone(),
                question: question.clone(),
                old_face_id: pair.old_id.clone(),
                new_face_id: nf.id.clone(),
                new_corners: nf.proj_norm,
                new_warp,
                untouched,
                old_cam_quad: *old_cam_quad,
                new_cam_quad: *new_cam_quad,
            },
        });
    }

    // Free-hand surface: find the smallest old face containing its centroid.
    let c = warp_centroid(&s.warp);
    let carrier = old_faces
        .iter()
        .enumerate()
        .filter(|(_, f)| point_in_quad(c, &f.proj_norm))
        .min_by(|(_, a), (_, b)| a.area_norm.total_cmp(&b.area_norm));
    let (oi, of) = carrier?;
    let Some(pair) = pairs.iter().find(|p| p.old_index == oi) else {
        return Some(SurfaceAction::NotSeen {
            surface_id: s.id.clone(),
            label: NOT_SEEN_LABEL.to_string(),
        });
    };
    let nf = &new_faces[pair.new_index];
    let new_warp = transport_warp_to_quad(&s.warp, of.proj_norm, nf.proj_norm);
    Some(match &pair.confidence {
        MatchConfidence::Accepted => SurfaceAction::CarryFreeHand {
            surface_id: s.id.clone(),
            carrier_face_id: nf.id.clone(),
            new_warp,
        },
        MatchConfidence::Ask {
            question,
            old_cam_quad,
            new_cam_quad,
            ..
        } => SurfaceAction::Ask {
            surface_id: s.id.clone(),
            question: question.clone(),
            old_face_id: of.id.clone(),
            new_face_id: nf.id.clone(),
            new_corners: nf.proj_norm,
            new_warp,
            untouched: false,
            old_cam_quad: *old_cam_quad,
            new_cam_quad: *new_cam_quad,
        },
    })
}

/// Extracts up to [`MAX_REMATCH_FACES`] face descriptors from `scan`.
#[must_use]
pub fn extract_faces(scan: &ScanData) -> Vec<FaceDescriptor> {
    let pw = f64::from(scan.corr.proj_w.max(1));
    let ph = f64::from(scan.corr.proj_h.max(1));
    let cam = scan.camera_photo();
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
            let cam_quad = proj_to_cam_quad(scan, &proj_quad);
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
    convex_quad_iou, map_quad, outer_corners, point_in_quad, proj_to_cam_quad, quad_area,
    quad_centroid, quad_from_points, resize_gray, sample_mean_rgb, transport_warp_to_quad,
    warp_centroid,
};

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "rematch_tests.rs"]
mod tests;
