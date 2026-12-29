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
use lumap_vision::gestures::{palm_size, pinch_point, HandPose};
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
        let idx = py as usize * merged.proj_w as usize + px as usize;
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
                let best_name = merged
                    .camera_ids
                    .get(cam_idx as usize)
                    .map(String::as_str);
                if best_name == Some(camera) || best_name.is_none() {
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
        self.walls.get(projector).is_some_and(WallFusion::keep_dimmed)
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
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;
    use crate::scan::leaning_scan;
    use crate::scan::multicam::AuxScanView;
    use crate::vision::DelaySource;
    use lumap_core::project::CameraRole;
    use std::time::Duration;

    const MAIN: &str = "cam";
    const SIDE: &str = "Side cam (fusion test)";
    const SIZE: (u32, u32) = (160, 90);

    fn two_cam_scan() -> ScanData {
        let mut scan = leaning_scan("wall");
        let side = leaning_scan("wall");
        let mut stats = side.stats.clone();
        stats.camera = SIDE.into();
        scan.views.insert(
            "side".into(),
            AuxScanView {
                camera_id: "side".into(),
                camera_name: "Side cam".into(),
                role: CameraRole::SecondView,
                corr: side.corr.clone(),
                map: side.map.clone(),
                white: side.white.clone(),
                black: side.black.clone(),
                stats,
                lag_ms: 80,
            },
        );
        scan
    }

    fn hand_at(x: f64, y: f64, palm: f64, handedness: f64, track: u32, carried: bool) -> HandPose {
        let mut lm = [Vec2::new(x, y); 21];
        // Wrist at y + palm, MCP knuckles (5, 9, 13, 17) across x.
        lm[0] = Vec2::new(x, y + palm);
        lm[5] = Vec2::new(x - palm * 0.3, y);
        lm[9] = Vec2::new(x, y);
        lm[13] = Vec2::new(x + palm * 0.3, y);
        lm[17] = Vec2::new(x + palm * 0.5, y);
        lm[4] = Vec2::new(x, y - palm * 0.4);
        lm[8] = Vec2::new(x, y - palm * 0.4);
        HandPose {
            landmarks: lm,
            handedness,
            score: 0.95,
            track,
            carried,
        }
    }

    fn report(camera: &str, at: Instant, taken_secs: f64, hands: Vec<HandPose>) -> Seen {
        Seen {
            camera: camera.into(),
            size: SIZE,
            hands,
            at: Some(at),
            taken: at.checked_sub(Duration::from_millis(80)),
            taken_secs: Some(taken_secs),
            taken_spread: Some(Duration::from_millis(20)),
            delay_known: true,
            delay_source: DelaySource::Scan,
            ..Seen::default()
        }
    }

    #[test]
    fn covering_camera_a_continues_hand_tracking_from_camera_b() {
        let scan = two_cam_scan();
        let mut fusion = RoomFusion::default();
        let t0 = Instant::now() + Duration::from_secs(5);
        let main_seen = report(MAIN, t0, 1.0, vec![hand_at(80.0, 45.0, 48.0, 1.0, 1, false)]);
        let side_seen = report(SIDE, t0, 1.0, vec![hand_at(80.0, 45.0, 48.0, 1.0, 2, false)]);

        let both = fusion
            .best_hand_on(
                "wall",
                &scan,
                &[&main_seen, &side_seen],
                |_| true,
                None,
                None,
                t0,
                1.0,
            )
            .unwrap();
        assert_eq!(both.camera, MAIN);

        // Main camera is covered: its hand disappears and lens_covered is true.
        let mut main_covered = report(MAIN, t0 + Duration::from_millis(100), 1.1, Vec::new());
        main_covered.lens_covered = true;
        let side_live = report(
            SIDE,
            t0 + Duration::from_millis(100),
            1.1,
            vec![hand_at(82.0, 45.0, 48.0, 1.0, 2, false)],
        );
        let continued = fusion
            .best_hand_on(
                "wall",
                &scan,
                &[&main_covered, &side_live],
                |_| true,
                None,
                None,
                t0 + Duration::from_millis(100),
                1.1,
            )
            .unwrap();
        assert_eq!(continued.camera, SIDE);
        assert!(continued.norm_pos.is_finite());

        // RoomClock also retains the track when camera B reports it.
        assert!(fusion.take_report("wall", &main_seen, &scan, true));
        assert!(fusion.take_report("wall", &side_live, &scan, true));
        let snap = fusion.evaluate_wall("wall", t0 + Duration::from_millis(120));
        assert_eq!(snap.hands.len(), 1);
    }

    #[test]
    fn trust_scoring_prefers_proved_larger_fresher_camera_and_rejects_unproved() {
        let scan = two_cam_scan();
        let mut fusion = WallFusion::default();
        let t0 = Instant::now() + Duration::from_secs(5);
        // Main sees a tiny distant hand (16 px < 40 px); Side sees a clear 50 px hand.
        let tiny_main = report(MAIN, t0, 1.0, vec![hand_at(80.0, 45.0, 16.0, 1.0, 1, false)]);
        let clear_side = report(SIDE, t0, 1.0, vec![hand_at(80.0, 45.0, 50.0, 1.0, 2, false)]);
        let pick = fusion
            .select_best_hand(&scan, &[&tiny_main, &clear_side], |_| true, None, None, t0, 1.0)
            .unwrap();
        assert_eq!(pick.camera, SIDE);

        // If Side loses proof (nudged), Main takes over immediately.
        let fallback = fusion
            .select_best_hand(
                &scan,
                &[&tiny_main, &clear_side],
                |cam| cam != SIDE,
                None,
                None,
                t0,
                1.0,
            )
            .unwrap();
        assert_eq!(fallback.camera, MAIN);

        // Dark/covered camera yields zero exposure trust.
        let mut dark_main = tiny_main;
        dark_main.cannot_see = true;
        assert!(fusion
            .select_best_hand(
                &scan,
                &[&dark_main, &clear_side],
                |cam| cam != SIDE,
                None,
                None,
                t0,
                1.0,
            )
            .is_none());
    }

    #[test]
    fn two_cameras_disagreeing_never_average_and_emit_check_sentence_after_one_second() {
        let scan = two_cam_scan();
        let mut fusion = WallFusion::default();
        let t0 = Instant::now() + Duration::from_secs(5);
        let main_r = report(MAIN, t0, 1.0, vec![hand_at(70.0, 45.0, 50.0, 1.0, 1, false)]);
        let side_r = report(SIDE, t0, 1.0, vec![hand_at(82.0, 45.0, 50.0, 1.0, 2, false)]);

        let first = fusion
            .select_best_hand(
                &scan,
                &[&main_r, &side_r],
                |_| true,
                None,
                Some("the door"),
                t0,
                1.0,
            )
            .unwrap();
        assert_eq!(first.camera, MAIN);
        assert!(fusion.disagreement_sentence().is_none());

        let later = t0 + Duration::from_millis(1200);
        let main_2 = report(MAIN, later, 2.2, vec![hand_at(70.0, 45.0, 50.0, 1.0, 1, false)]);
        let side_2 = report(SIDE, later, 2.2, vec![hand_at(82.0, 45.0, 50.0, 1.0, 2, false)]);
        let held = fusion
            .select_best_hand(
                &scan,
                &[&main_2, &side_2],
                |_| true,
                None,
                Some("the door"),
                later,
                2.2,
            )
            .unwrap();
        // Never averaged: matches main camera's exact position.
        assert_eq!(held.camera, MAIN);
        assert!((held.norm_pos.x - first.norm_pos.x).abs() < 1e-6);
        let notice = fusion.disagreement_sentence().unwrap();
        assert!(notice.starts_with("Two cameras disagree by "), "{notice}");
        assert!(notice.ends_with("near the door. Check them."), "{notice}");
    }

    #[test]
    fn mirrored_camera_map_swaps_handedness_and_flags_isolated_mirror_patch() {
        let (w, h) = (24_u32, 24_u32);
        let mut proj = Vec::with_capacity((w * h) as usize);
        for y in 0..h {
            for x in 0..w {
                // Mirrored globally: image right moves projector left.
                proj.push([(w - 1 - x) as f32, y as f32]);
            }
        }
        let mut corr = Correspondence {
            cam_w: w,
            cam_h: h,
            proj_w: w,
            proj_h: h,
            proj,
            confidence: vec![255; (w * h) as usize],
            band: Vec::new(),
        };
        let (kind, patches) = map_handedness(&corr);
        assert_eq!(kind, Handedness::Mirrored);
        assert!(patches.is_empty());
        assert!((hand_handedness_for_wall(&corr, 0.0) - 1.0).abs() < 1e-9);

        // Insert a flipped 2x2 patch (an isolated mirror on the wall).
        corr.proj[0] = [0.0, 0.0];
        corr.proj[2] = [2.0, 0.0];
        corr.proj[2 * w as usize] = [0.0, 2.0];
        let (kind2, mirror_ids) = map_handedness(&corr);
        assert_eq!(kind2, Handedness::Mirrored);
        assert!(!mirror_ids.is_empty());
    }

    #[test]
    fn multiple_hands_deduplicate_and_cap_two_per_person() {
        let scan = two_cam_scan();
        let mut fusion = RoomFusion::default();
        let t0 = Instant::now() + Duration::from_secs(5);
        let main_r = report(MAIN, t0, 1.0, vec![hand_at(80.0, 45.0, 48.0, 1.0, 1, false)]);
        let side_r = report(SIDE, t0, 1.0, vec![hand_at(81.0, 45.0, 48.0, 1.0, 2, false)]);
        assert_eq!(fusion.merged_hand_count(&scan, &[&main_r, &side_r], t0), 1);

        let person = PersonView {
            id: 1,
            sharp: Vec2::new(1.0, 1.0),
            drawn: Vec2::new(1.0, 1.0),
            vel: Vec2::ZERO,
            state: crate::vision::TrackState::Seen,
            cameras: vec![MAIN.into()],
            steering_camera: Some(MAIN.into()),
            count_only: false,
            off_wall_cm: None,
        };
        let cands = [
            HandCandidate {
                hand_id: 1,
                x: 95.0,
                y: 90.0,
                confidence: 0.95,
            },
            HandCandidate {
                hand_id: 2,
                x: 110.0,
                y: 95.0,
                confidence: 0.85,
            },
            HandCandidate {
                hand_id: 3,
                x: 100.0,
                y: 100.0,
                confidence: 0.4,
            },
        ];
        let assigned = assign_wall_hands(&[person], &cands);
        assert_eq!(assigned.assigned, vec![(1, 1), (2, 1)]);
        assert_eq!(assigned.waiting, vec![3]);
    }

    #[test]
    fn guessed_and_gone_tracks_keep_beam_dimming_held() {
        let scan = two_cam_scan();
        let mut fusion = RoomFusion::default();
        let t0 = Instant::now() + Duration::from_secs(5);
        let light = Seen {
            camera: MAIN.into(),
            size: SIZE,
            spot: Some((Vec2::new(80.0, 45.0), 1.0)),
            at: Some(t0),
            taken: t0.checked_sub(Duration::from_millis(80)),
            taken_secs: Some(1.0),
            delay_known: true,
            delay_source: DelaySource::Scan,
            ..Seen::default()
        };
        assert!(fusion.take_report("wall", &light, &scan, true));
        let _ = fusion.evaluate_wall("wall", t0);
        assert!(fusion.keep_dimmed("wall"));

        // 0.35 s later the track is Guessed (no fresh frame): dimming must remain held.
        let guessed_at = t0 + Duration::from_millis(350);
        let snap = fusion.evaluate_wall("wall", guessed_at);
        assert_eq!(snap.people.len(), 1);
        assert!(snap.people[0].is_unsure());
        assert!(fusion.keep_dimmed("wall"));
        assert!(!fusion.osc_messages("wall").is_empty());
    }
}
