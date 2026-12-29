//! Multi-camera hand and person fusion wired to [`lumap_vision::many_eyes`],
//! [`RoomClock`], [`PeopleSnapshot`], and [`NudgeTracker`].
//!
//! Combines every proven camera that sees a projector's wall into one tracked world:
//! - Per-spot steering trust from [`ScanData::merged`] (falling back to the eye's own
//!   correspondence confidence), hand palm size, freshness, exposure, and fail-closed proof.
//! - Five-rule cross-camera joining via [`decide_same_thing`] and two-hand-per-person capping
//!   via [`assign_hands_to_people`].
//! - Persistent disagreement tracking via [`DisagreementTracker`] that never averages two
//!   disagreeing cameras and emits the plain-English check sentence after 1 second.
//! - Left/right handedness correction and isolated mirror-patch detection directly from each
//!   camera's scan correspondence via [`check_handedness`] and [`find_mirror_patches`].
//! - Dimming safety invariant: `Guessed`, `Gone`, or `count_only` tracks never clear
//!   [`RoomFusion::keep_dimmed`] early ("when unsure, stay dim").

use super::trust::NudgeTracker;
use crate::scan::ScanData;
use crate::vision::clock::room::{RoomClock, PICTURE_WIDTH_M};
use crate::vision::Seen;
use crate::vision_people::{people_osc_messages, HandView, PeopleSnapshot, PersonView};
use lumap_core::cammap::Gesture;
use lumap_core::geom::Vec2;
use lumap_core::params::ParamValue;
use lumap_vision::correspondence::Correspondence;
use lumap_vision::gestures::{palm_size, pinch_point};
use lumap_vision::many_eyes::{
    assign_hands_to_people, check_handedness, decide_same_thing, find_mirror_patches,
    select_steering, CameraReading, CameraTrustInput, DisagreementOutcome, DisagreementTracker,
    HandAssignment, HandCandidate, Handedness, JoinCandidate, JoinDecision, MapPatch, PersonBox,
    SteeringChoice,
};
use lumap_vision::pointer::main_hand;
use std::collections::HashMap;
use std::time::Instant;

/// Seconds over which a camera report's freshness decays linearly to zero.
const FRESHNESS_WINDOW_SECS: f64 = 1.5;
/// Approximate wall position error assumed per camera reading in centimetres.
const DEFAULT_HAND_ERROR_CM: f64 = 4.0;
/// Directional join error half-width along the wall-to-shadow line (cm).
const JOIN_ERROR_ALONG_CM: f64 = 25.0;
/// Directional join error half-width perpendicular to the wall-to-shadow line (cm).
const JOIN_ERROR_ACROSS_CM: f64 = 12.0;
/// Default half-size of a derived person box on the wall (cm) when capping hands.
const PERSON_HALF_W_CM: f64 = 45.0;
const PERSON_HALF_H_CM: f64 = 90.0;
/// Approximate target pixel size used for non-hand targets (torches/spots).
const DEFAULT_SPOT_PX: f64 = 64.0;
/// Minimum valid Jacobian determinant magnitude for sparse map-patch sampling.
const MIN_PATCH_STEP: u32 = 2;
/// Target sample grid divisions per axis when inspecting a scan map for mirroring.
const PATCH_GRID_STEPS: u32 = 12;

/// Fused wall-space hand observation chosen across one or more proven cameras.
#[derive(Debug, Clone, PartialEq)]
pub struct FusedHand {
    /// Camera key currently steering this hand.
    pub camera: String,
    /// Normalised wall position (`0..=1` in projector space) from the steering camera.
    pub norm_pos: Vec2,
    /// Whether the steering hand is pinching (`>= 0.5`).
    pub pinching: bool,
    /// Handedness corrected for mirroring implied by the camera's scan map (`0` left, `1` right).
    pub handedness: f64,
    /// Ephemeral hand track number from the steering camera's follower.
    pub track: u32,
    /// Tracker confidence (`0..=1`).
    pub confidence: f64,
    /// Full steering score ranking from [`select_steering`].
    pub steering: SteeringChoice,
    /// Global orientation detected from the steering camera's correspondence map.
    pub map_handedness: Handedness,
    /// Patch ids whose orientation disagrees with the steering camera (likely wall mirrors).
    pub mirror_patches: Vec<u32>,
    /// Active plain-English disagreement notice when cameras disagree past 1 second.
    pub disagreement: Option<String>,
}

/// Candidate hand seen by one camera, mapped into projector-normalised and wall-cm coordinates.
#[derive(Debug, Clone)]
struct MappedHand {
    camera: String,
    cam_id: u32,
    norm_pos: Vec2,
    wall_cm: [f64; 2],
    taken_secs: f64,
    pinching: bool,
    handedness: f64,
    track: u32,
    confidence: f64,
    palm_px: f64,
    freshness: f64,
    exposure: f64,
    proof_ok: bool,
    spot_quality: f64,
    map_handedness: Handedness,
    mirror_patches: Vec<u32>,
}

/// Computes local 2x2 Jacobian patches across `corr` and detects global mirroring plus any
/// isolated mirror patches that should be ignored.
#[must_use]
pub fn map_handedness(corr: &Correspondence) -> (Handedness, Vec<u32>) {
    if corr.cam_w < 4 || corr.cam_h < 4 {
        return (Handedness::Unknown, Vec::new());
    }
    let step_x = (corr.cam_w / PATCH_GRID_STEPS).max(MIN_PATCH_STEP);
    let step_y = (corr.cam_h / PATCH_GRID_STEPS).max(MIN_PATCH_STEP);
    let mut patches = Vec::new();
    let mut patch_id = 0_u32;
    let mut y = 0_u32;
    while y + step_y < corr.cam_h {
        let mut x = 0_u32;
        while x + step_x < corr.cam_w {
            if let (Some(p0), Some(px), Some(py)) = (
                corr.get(x, y),
                corr.get(x + step_x, y),
                corr.get(x, y + step_y),
            ) {
                let dx = f64::from(step_x);
                let dy = f64::from(step_y);
                patches.push(MapPatch {
                    patch_id,
                    d_wx_dx: (px.x - p0.x) / dx,
                    d_wx_dy: (py.x - p0.x) / dy,
                    d_wy_dx: (px.y - p0.y) / dx,
                    d_wy_dy: (py.y - p0.y) / dy,
                });
            }
            patch_id = patch_id.saturating_add(1);
            x = x.saturating_add(step_x);
        }
        y = y.saturating_add(step_y);
    }
    (check_handedness(&patches), find_mirror_patches(&patches))
}

/// Adjusts a landmark model's `raw_handedness` (`0` left .. `1` right, assuming a mirrored selfie
/// picture) using the scan map's orientation: swaps left and right for non-mirrored views whose
/// image right moves left on the wall, and clamps to `0.0..=1.0`.
#[must_use]
pub fn hand_handedness_for_wall(corr: &Correspondence, raw_handedness: f64) -> f64 {
    let clamped = if raw_handedness.is_finite() {
        raw_handedness.clamp(0.0, 1.0)
    } else {
        0.5
    };
    match map_handedness(corr).0 {
        Handedness::Mirrored => 1.0 - clamped,
        Handedness::Normal | Handedness::Unknown => clamped,
    }
}

fn merged_slot_matches(scan: &ScanData, slot_id: &str, camera: &str) -> bool {
    if slot_id == camera {
        return true;
    }
    if slot_id == "main" {
        return scan.eye(camera).is_some_and(|e| e.main);
    }
    scan.views
        .get(slot_id)
        .is_some_and(|v| v.stats.camera == camera)
}

fn nearest_merged_index(
    merged: &lumap_vision::merge::MergedProjectorMap,
    px: u32,
    py: u32,
    max_radius: u32,
) -> Option<usize> {
    let (w, h) = (merged.proj_w, merged.proj_h);
    if w == 0 || h == 0 {
        return None;
    }
    for radius in 0..=max_radius {
        let mut best: Option<(u8, usize)> = None;
        let y0 = py.saturating_sub(radius);
        let y1 = py.saturating_add(radius).min(h - 1);
        let x0 = px.saturating_sub(radius);
        let x1 = px.saturating_add(radius).min(w - 1);
        for y in y0..=y1 {
            for x in x0..=x1 {
                if radius > 0 && x != x0 && x != x1 && y != y0 && y != y1 {
                    continue;
                }
                let idx = y as usize * w as usize + x as usize;
                let conf = merged.best_confidence.get(idx).copied().unwrap_or(0);
                if conf > 0 && best.is_none_or(|(b, _)| conf > b) {
                    best = Some((conf, idx));
                }
            }
        }
        if let Some((_, idx)) = best {
            return Some(idx);
        }
    }
    None
}

fn eye_ties_best(
    scan: &ScanData,
    camera: &str,
    merged: &lumap_vision::merge::MergedProjectorMap,
    idx: usize,
) -> bool {
    let Some(eye) = scan.eye(camera) else {
        return false;
    };
    let w = merged.proj_w as usize;
    if w == 0 || eye.corr.cam_w == 0 || eye.corr.cam_h == 0 {
        return false;
    }
    let (Ok(mpx), Ok(mpy)) = (u32::try_from(idx % w), u32::try_from(idx / w)) else {
        return false;
    };
    let Some(cam_pt) = eye.map.reading(mpx, mpy) else {
        return false;
    };
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let cx = cam_pt.x.floor().clamp(0.0, f64::from(eye.corr.cam_w - 1)) as u32;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let cy = cam_pt.y.floor().clamp(0.0, f64::from(eye.corr.cam_h - 1)) as u32;
    let c_idx = cy as usize * eye.corr.cam_w as usize + cx as usize;
    let white = eye.white.at(i64::from(cx), i64::from(cy));
    let black = eye.black.at(i64::from(cx), i64::from(cy));
    let has_trouble =
        white >= lumap_vision::trouble::CLIPPED || lumap_vision::trouble::washed(white, black);
    if has_trouble && !merged.trouble_everywhere.get(idx).copied().unwrap_or(false) {
        return false;
    }
    let contrast = f32::from(white.saturating_sub(black));
    let band = eye.corr.band(c_idx);
    let sharpness = (contrast + 1.0) / f32::from(1_u16 + u16::from(band));
    let conf = eye.corr.confidence.get(c_idx).copied().unwrap_or(128);
    let best_sharp = merged.best_sharpness.get(idx).copied().unwrap_or(0.0);
    let best_conf = merged.best_confidence.get(idx).copied().unwrap_or(0);
    sharpness + 1e-3 >= best_sharp && conf >= best_conf
}

/// Reads per-spot coverage quality (`0.0..=1.0`) for `camera` at normalised projector coordinates
/// `norm_pos`, preferring [`ScanData::merged`] when multiple cameras scanned this projector.
#[must_use]
pub fn spot_coverage_quality(scan: &ScanData, camera: &str, norm_pos: Vec2) -> f64 {
    if !norm_pos.is_finite() {
        return 0.0;
    }
    let u = norm_pos.x.clamp(0.0, 1.0);
    let v = norm_pos.y.clamp(0.0, 1.0);
    if let Some(merged) = scan.merged() {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let px = (u * f64::from(merged.proj_w.saturating_sub(1))).round() as u32;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let py = (v * f64::from(merged.proj_h.saturating_sub(1))).round() as u32;
        let radius = (merged.proj_w / scan.corr.cam_w.max(1))
            .max(merged.proj_h / scan.corr.cam_h.max(1))
            .clamp(2, 4);
        let Some(idx) = nearest_merged_index(&merged, px, py, radius) else {
            return 0.0;
        };
        let conf = merged
            .best_confidence
            .get(idx)
            .map_or(0.0, |c| f64::from(*c) / 255.0);
        if conf <= 0.0 {
            return 0.0;
        }
        let unsure_scale = if merged.unsure.get(idx).copied().unwrap_or(false) {
            0.5
        } else {
            1.0
        };
        let owner_scale = match merged.best_camera.get(idx).copied().flatten() {
            Some(cam_idx) => {
                let best_name = merged.camera_ids.get(cam_idx as usize).map(String::as_str);
                if best_name.is_none_or(|slot| merged_slot_matches(scan, slot, camera))
                    || eye_ties_best(scan, camera, &merged, idx)
                {
                    1.0
                } else {
                    0.8
                }
            }
            None => 0.0,
        };
        return (conf * unsure_scale * owner_scale).clamp(0.0, 1.0);
    }
    let Some(eye) = scan.eye(camera) else {
        return 0.0;
    };
    let corr = eye.corr;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let cx = (u * f64::from(corr.cam_w.saturating_sub(1))).round() as u32;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let cy = (v * f64::from(corr.cam_h.saturating_sub(1))).round() as u32;
    let idx = cy as usize * corr.cam_w as usize + cx as usize;
    corr.confidence
        .get(idx)
        .map_or(0.5, |c| (f64::from(*c) / 255.0).clamp(0.0, 1.0))
}

/// Assigns wall-space hand candidates to tracked [`PersonView`] boxes, enforcing at most two
/// hands per person via [`assign_hands_to_people`].
#[must_use]
pub fn assign_wall_hands(people: &[PersonView], hands: &[HandCandidate]) -> HandAssignment {
    let boxes: Vec<PersonBox> = people
        .iter()
        .map(|p| {
            let cx_cm = p.sharp.x * 100.0;
            let cy_cm = p.sharp.y * 100.0;
            PersonBox {
                person_id: u32::try_from(p.id).unwrap_or(u32::MAX),
                min_x: cx_cm - PERSON_HALF_W_CM,
                min_y: cy_cm - PERSON_HALF_H_CM,
                max_x: cx_cm + PERSON_HALF_W_CM,
                max_y: cy_cm + PERSON_HALF_H_CM,
            }
        })
        .collect();
    assign_hands_to_people(&boxes, hands)
}

/// Evaluates whether two cameras' wall hand observations represent the same physical hand using
/// the ordered five rules in [`decide_same_thing`].
#[must_use]
pub fn same_wall_hand(
    cam_a: u32,
    taken_a: f64,
    wall_a_cm: [f64; 2],
    cam_b: u32,
    taken_b: f64,
    wall_b_cm: [f64; 2],
) -> bool {
    let a = JoinCandidate {
        camera_id: cam_a,
        taken_secs: taken_a,
        shadow_id: None,
        ray: None,
        wall_cm: wall_a_cm,
        shadow_dir: None,
        error_along_cm: JOIN_ERROR_ALONG_CM,
        error_across_cm: JOIN_ERROR_ACROSS_CM,
        co_moved_secs: 0.0,
    };
    let b = JoinCandidate {
        camera_id: cam_b,
        taken_secs: taken_b,
        shadow_id: None,
        ray: None,
        wall_cm: wall_b_cm,
        shadow_dir: None,
        error_along_cm: JOIN_ERROR_ALONG_CM,
        error_across_cm: JOIN_ERROR_ACROSS_CM,
        co_moved_secs: 0.0,
    };
    matches!(decide_same_thing(&a, &b), JoinDecision::Same(_))
}

/// Per-projector multi-camera fusion controller combining [`RoomClock`], [`DisagreementTracker`],
/// and [`PeopleSnapshot`].
#[derive(Debug, Clone, Default)]
pub struct WallFusion {
    clock: RoomClock,
    disagreement: DisagreementTracker,
    camera_ids: HashMap<String, u32>,
    next_cam_id: u32,
    last_steering: Option<String>,
    last_disagreement: Option<DisagreementOutcome>,
    disagreement_cm: Option<f64>,
    disagreement_sentence: Option<String>,
    snapshot: PeopleSnapshot,
}

impl WallFusion {
    /// Returns the stable numeric id for `camera`, allocating one on first sight.
    pub fn camera_id(&mut self, camera: &str) -> u32 {
        if let Some(&id) = self.camera_ids.get(camera) {
            return id;
        }
        self.next_cam_id = self.next_cam_id.saturating_add(1);
        let id = self.next_cam_id;
        self.camera_ids.insert(camera.to_string(), id);
        id
    }

    /// Feeds one camera's report into this wall's [`RoomClock`] using that camera's own map from
    /// `scan`. Unproved/untrusted cameras are ignored when `proof_ok` is `false`.
    pub fn take_report(&mut self, seen: &Seen, scan: &ScanData, proof_ok: bool) -> bool {
        if !proof_ok {
            return false;
        }
        self.clock.take(seen, scan)
    }

    /// Evaluates [`RoomClock`] at `now` and refreshes the calm [`PeopleSnapshot`] including any
    /// active camera disagreement notice.
    pub fn evaluate(&mut self, now: Instant) -> &PeopleSnapshot {
        let people = self.clock.lights(now);
        let hands = self.clock.hands(now);
        self.snapshot = PeopleSnapshot::from_tracks_with_notice(
            people,
            hands,
            self.disagreement_cm,
            self.disagreement_sentence.clone(),
        );
        &self.snapshot
    }

    /// Latest evaluated [`PeopleSnapshot`].
    #[must_use]
    pub fn snapshot(&self) -> &PeopleSnapshot {
        &self.snapshot
    }

    /// Latest tracked people.
    #[must_use]
    pub fn people(&self) -> &[PersonView] {
        &self.snapshot.people
    }

    /// Latest tracked hands.
    #[must_use]
    pub fn hands(&self) -> &[HandView] {
        &self.snapshot.hands
    }

    /// Active plain-English disagreement notice, if cameras have disagreed for >= 1 second.
    #[must_use]
    pub fn disagreement_sentence(&self) -> Option<&str> {
        self.disagreement_sentence.as_deref()
    }

    /// Latest outcome from [`DisagreementTracker`].
    #[must_use]
    pub fn last_disagreement(&self) -> Option<&DisagreementOutcome> {
        self.last_disagreement.as_ref()
    }

    /// True while beam dimming must remain held ("when unsure, stay dim").
    #[must_use]
    pub fn keep_dimmed(&self) -> bool {
        self.snapshot.keep_dimmed()
    }

    /// Formats `/people/...` OSC messages for this wall's latest snapshot.
    #[must_use]
    pub fn osc_messages(&self) -> Vec<(String, ParamValue)> {
        people_osc_messages(&self.snapshot)
    }

    /// Selects the best hand observation across `reports` for `scan`, scoring trust with
    /// [`ScanData::merged`], checking cross-camera disagreement without averaging, and falling
    /// back seamlessly when one camera loses sight of the hand.
    #[allow(clippy::too_many_arguments)]
    pub fn select_best_hand(
        &mut self,
        scan: &ScanData,
        reports: &[&Seen],
        proof: impl Fn(&str) -> bool,
        draws_cam: Option<&str>,
        near_place: Option<&str>,
        now: Instant,
        now_secs: f64,
    ) -> Option<FusedHand> {
        let candidates = self.map_hand_candidates(scan, reports, &proof, draws_cam, now);
        if candidates.is_empty() {
            self.disagreement.reset();
            self.disagreement_cm = None;
            self.disagreement_sentence = None;
            self.last_disagreement = Some(DisagreementOutcome::Agree);
            return None;
        }
        let trust_inputs: Vec<CameraTrustInput> = candidates
            .iter()
            .map(|c| CameraTrustInput {
                camera_id: c.cam_id,
                spot_quality: c.spot_quality,
                target_size_px: c.palm_px,
                is_hand: true,
                freshness: c.freshness,
                exposure_quality: c.exposure,
                proof_weight: if c.proof_ok { 1.0 } else { 0.0 },
            })
            .collect();
        let steering = select_steering(&trust_inputs);
        let chosen_id = self.resolve_disagreement(&candidates, &steering, near_place, now_secs)?;
        let winner = candidates.iter().find(|c| c.cam_id == chosen_id)?;
        self.last_steering = Some(winner.camera.clone());
        Some(FusedHand {
            camera: winner.camera.clone(),
            norm_pos: winner.norm_pos,
            pinching: winner.pinching,
            handedness: winner.handedness,
            track: winner.track,
            confidence: winner.confidence,
            steering,
            map_handedness: winner.map_handedness,
            mirror_patches: winner.mirror_patches.clone(),
            disagreement: self.disagreement_sentence.clone(),
        })
    }

    /// Convenience wrapper over [`Self::select_best_hand`] reading fail-closed proof from `tracker`.
    #[allow(clippy::too_many_arguments)]
    pub fn select_best_hand_with_tracker(
        &mut self,
        scan: &ScanData,
        reports: &[&Seen],
        tracker: &NudgeTracker,
        draws_cam: Option<&str>,
        near_place: Option<&str>,
        now: Instant,
        now_secs: f64,
    ) -> Option<FusedHand> {
        self.select_best_hand(
            scan,
            reports,
            |cam| !tracker.untrusted(cam),
            draws_cam,
            near_place,
            now,
            now_secs,
        )
    }

    fn map_hand_candidates(
        &mut self,
        scan: &ScanData,
        reports: &[&Seen],
        proof: &impl Fn(&str) -> bool,
        draws_cam: Option<&str>,
        now: Instant,
    ) -> Vec<MappedHand> {
        let mut out = Vec::new();
        for seen in reports {
            let Some(hand) = main_hand(&seen.hands).filter(|h| !h.carried) else {
                continue;
            };
            let tip = pinch_point(hand);
            let is_draws = draws_cam.is_some_and(|d| !seen.camera.is_empty() && d == seen.camera);
            let Some(norm_pos) = crate::room::map_hand_to_projector(scan, seen, tip, is_draws)
            else {
                continue;
            };
            let cam_id = self.camera_id(&seen.camera);
            let eye = scan.eye(&seen.camera);
            let (map_hand, mirror_patches, proj_shape) = match eye {
                Some(e) => {
                    let (mh, mp) = map_handedness(e.corr);
                    let shape = f64::from(e.corr.proj_h) / f64::from(e.corr.proj_w.max(1));
                    (mh, mp, shape)
                }
                None => (Handedness::Mirrored, Vec::new(), 9.0 / 16.0),
            };
            let raw_h = if hand.handedness.is_finite() {
                hand.handedness.clamp(0.0, 1.0)
            } else {
                0.5
            };
            let handedness = if map_hand == Handedness::Mirrored {
                1.0 - raw_h
            } else {
                raw_h
            };
            let wall_cm = [
                norm_pos.x * PICTURE_WIDTH_M * 100.0,
                norm_pos.y * PICTURE_WIDTH_M * proj_shape * 100.0,
            ];
            let freshness = seen.at.map_or(0.0, |at| {
                let age = now.saturating_duration_since(at).as_secs_f64();
                (1.0 - age / FRESHNESS_WINDOW_SECS).clamp(0.0, 1.0)
            });
            let exposure = if seen.cannot_see || seen.lens_covered {
                0.0
            } else {
                1.0
            };
            let spot_quality = if is_draws && eye.is_none() {
                0.8
            } else {
                spot_coverage_quality(scan, &seen.camera, norm_pos)
            };
            let palm_px = palm_size(hand).unwrap_or(DEFAULT_SPOT_PX);
            let pinching = seen
                .gestures
                .iter()
                .any(|g| g.gesture == Gesture::Pinch && g.value >= 0.5);
            let proof_ok = is_draws || proof(&seen.camera);
            out.push(MappedHand {
                camera: seen.camera.clone(),
                cam_id,
                norm_pos,
                wall_cm,
                taken_secs: seen.taken_secs.unwrap_or(0.0),
                pinching,
                handedness,
                track: hand.track,
                confidence: hand.score,
                palm_px,
                freshness,
                exposure,
                proof_ok,
                spot_quality,
                map_handedness: map_hand,
                mirror_patches,
            });
        }
        out
    }

    fn resolve_disagreement(
        &mut self,
        candidates: &[MappedHand],
        steering: &SteeringChoice,
        near_place: Option<&str>,
        now_secs: f64,
    ) -> Option<u32> {
        let primary = steering.primary?;
        let readings: Vec<CameraReading> = candidates
            .iter()
            .filter(|c| c.proof_ok && c.exposure > 0.0 && c.freshness > 0.0)
            .filter(|c| {
                steering.active.contains(&c.cam_id)
                    || self
                        .last_steering
                        .as_deref()
                        .is_some_and(|prev| prev == c.camera)
            })
            .map(|c| CameraReading {
                camera_id: c.cam_id,
                wall_cm: c.wall_cm,
                error_cm: DEFAULT_HAND_ERROR_CM,
                still_room_ok: c.proof_ok,
                agrees_with_shadow: false,
            })
            .collect();
        let last_id = self
            .last_steering
            .as_deref()
            .and_then(|name| self.camera_ids.get(name).copied())
            .or(Some(primary));
        let outcome = if readings.len() >= 2 {
            // Only compare readings that likely refer to the same hand (or any active pair
            // reporting a single hand per camera).
            self.disagreement
                .evaluate(now_secs, &readings, last_id, near_place)
        } else {
            self.disagreement.reset();
            DisagreementOutcome::Agree
        };
        let chosen = match &outcome {
            DisagreementOutcome::Agree | DisagreementOutcome::Pending { .. } => {
                self.disagreement_cm = None;
                self.disagreement_sentence = None;
                primary
            }
            DisagreementOutcome::DropMovedCamera { camera_id }
            | DisagreementOutcome::WaitOddOneOut { camera_id } => {
                self.disagreement_cm = None;
                self.disagreement_sentence = None;
                if *camera_id == primary {
                    steering
                        .active
                        .iter()
                        .copied()
                        .find(|id| id != camera_id)
                        .unwrap_or(primary)
                } else {
                    primary
                }
            }
            DisagreementOutcome::BelieveShadowMatch { camera_id } => {
                self.disagreement_cm = None;
                self.disagreement_sentence = None;
                *camera_id
            }
            DisagreementOutcome::KeepSteering {
                keep_camera,
                gap_cm,
                sentence,
            } => {
                // Never average two disagreeing cameras: keep the one that was already steering.
                self.disagreement_cm = Some(*gap_cm);
                self.disagreement_sentence = Some(sentence.clone());
                *keep_camera
            }
        };
        self.last_disagreement = Some(outcome);
        Some(chosen)
    }
}

/// Multi-projector coordinator holding one [`WallFusion`] per projector.
#[derive(Debug, Clone, Default)]
pub struct RoomFusion {
    walls: HashMap<String, WallFusion>,
}

impl RoomFusion {
    /// Returns mutable access to `projector`'s [`WallFusion`].
    pub fn wall_mut(&mut self, projector: &str) -> &mut WallFusion {
        self.walls.entry(projector.to_string()).or_default()
    }

    /// Returns read-only access to `projector`'s [`WallFusion`], if initialized.
    #[must_use]
    pub fn wall(&self, projector: &str) -> Option<&WallFusion> {
        self.walls.get(projector)
    }

    /// Feeds `seen` into `projector`'s [`RoomClock`] when `proof_ok` holds.
    pub fn take_report(
        &mut self,
        projector: &str,
        seen: &Seen,
        scan: &ScanData,
        proof_ok: bool,
    ) -> bool {
        self.wall_mut(projector).take_report(seen, scan, proof_ok)
    }

    /// Evaluates `projector`'s wall snapshot at `now`.
    pub fn evaluate_wall(&mut self, projector: &str, now: Instant) -> &PeopleSnapshot {
        self.wall_mut(projector).evaluate(now)
    }

    /// Selects the best fused hand on `projector` from `reports` at `now`.
    #[allow(clippy::too_many_arguments)]
    pub fn best_hand_on(
        &mut self,
        projector: &str,
        scan: &ScanData,
        reports: &[&Seen],
        proof: impl Fn(&str) -> bool,
        draws_cam: Option<&str>,
        near_place: Option<&str>,
        now: Instant,
        now_secs: f64,
    ) -> Option<FusedHand> {
        self.wall_mut(projector)
            .select_best_hand(scan, reports, proof, draws_cam, near_place, now, now_secs)
    }

    /// First active camera disagreement sentence across all projectors, if any.
    #[must_use]
    pub fn disagreement_sentence(&self) -> Option<&str> {
        self.walls
            .values()
            .find_map(WallFusion::disagreement_sentence)
    }

    /// True while any projector still holds a `Seen`, `Guessed`, or `Gone` person track.
    #[must_use]
    pub fn keep_dimmed(&self, projector: &str) -> bool {
        self.walls
            .get(projector)
            .is_some_and(WallFusion::keep_dimmed)
    }

    /// Formats `/people/...` OSC messages for `projector`.
    #[must_use]
    pub fn osc_messages(&self, projector: &str) -> Vec<(String, ParamValue)> {
        self.walls
            .get(projector)
            .map_or_else(Vec::new, WallFusion::osc_messages)
    }

    /// Clears fusion state for a projector whose scan was removed.
    pub fn remove_wall(&mut self, projector: &str) {
        self.walls.remove(projector);
    }

    /// Deduplicates hand observations across cameras on `projector` using the five joining rules.
    #[must_use]
    pub fn merged_hand_count(&mut self, scan: &ScanData, reports: &[&Seen], now: Instant) -> usize {
        let wall = self.walls.entry(scan.projector.clone()).or_default();
        let cands = wall.map_hand_candidates(scan, reports, &|_| true, None, now);
        let mut kept: Vec<&MappedHand> = Vec::new();
        for c in &cands {
            let duplicate = kept.iter().any(|existing| {
                same_wall_hand(
                    existing.cam_id,
                    existing.taken_secs,
                    existing.wall_cm,
                    c.cam_id,
                    c.taken_secs,
                    c.wall_cm,
                )
            });
            if !duplicate {
                kept.push(c);
            }
        }
        kept.len()
    }
}

#[cfg(test)]
#[path = "fusion_tests.rs"]
mod tests;
