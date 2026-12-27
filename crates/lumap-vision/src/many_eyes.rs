//! Pure multi-camera fusion helpers for *One room, many eyes*.
//!
//! Deliberately does **not** define a second `Sight` or `Track` type: the timed clock lives in
//! `lumap-session`'s `vision_clock`. This module holds the pure-Rust decision rules that sit
//! alongside it:
//! - Per-spot camera trust scoring and steering selection ([`trust_score`], [`select_steering`]).
//! - The five ordered joining rules deciding whether two readings are the same thing
//!   ([`decide_same_thing`]), including 3D ray crossing (`<= 15 cm`) and directional wall-error
//!   lines toward the shadow.
//! - Multi-camera disagreement resolution ([`DisagreementTracker`]) that never averages two
//!   disagreeing readings and produces the plain-English check sentence after 1 second.
//! - Mirror / left-right handedness and isolated mirror-patch detection
//!   ([`check_handedness`], [`find_mirror_patches`]).
//! - Hand-to-person assignment capping every person at two hands ([`assign_hands_to_people`]).
//!
//! No internal clock, no I/O, no camera handles: callers supply timestamps explicitly.

/// Maximum 3D ray miss distance (cm) for two calibrated cameras to count as seeing one thing.
pub const RAY_PASS_CM: f64 = 15.0;

/// Two readings from the same camera within this many seconds are always distinct objects.
pub const SAME_MOMENT_SECS: f64 = 0.005;

/// Seconds two readings must enter and move together before rule 5 joins them.
pub const CO_MOVE_SECS: f64 = 1.0;

/// Seconds a disagreement must persist before triggering resolution or a warning sentence.
pub const DISAGREE_HOLD_SECS: f64 = 1.0;

/// Minimum share of the best camera's trust score required for another camera to join steering.
pub const JOIN_TRUST_SHARE: f64 = 0.5;

/// Hand size (pixels) below which camera trust is scaled down.
pub const SMALL_HAND_PX: f64 = 40.0;

/// Maximum hands allowed on one person before extra candidates wait.
pub const MAX_HANDS_PER_PERSON: usize = 2;

/// Seconds an unsure newcomer waits as "perhaps" without triggering actions.
pub const PERHAPS_WAIT_SECS: f64 = 0.5;

/// A 3D point in room coordinates (centimetres).
pub type Point3Cm = [f64; 3];

/// A 3D ray originating at a camera centre (cm) and pointing toward a detected target.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ray3 {
    /// Camera optical centre in room coordinates (cm).
    pub origin_cm: Point3Cm,
    /// Direction vector (need not be normalised; zero vector is ignored safely).
    pub dir: [f64; 3],
}

/// Factors determining how much one camera should be trusted at a given spot on the wall.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CameraTrustInput {
    /// Camera identifier.
    pub camera_id: u32,
    /// Spot coverage quality from `merged()` (`0.0..=1.0`).
    pub spot_quality: f64,
    /// Apparent target size in pixels (hands under [`SMALL_HAND_PX`] count less).
    pub target_size_px: f64,
    /// True when the target is a hand (enables the [`SMALL_HAND_PX`] scaling).
    pub is_hand: bool,
    /// Freshness factor (`0.0..=1.0`; stale frames drop toward `0.0`).
    pub freshness: f64,
    /// Exposure quality (`0.0..=1.0`; burnt-out or pitch-dark frames drop toward `0.0`).
    pub exposure_quality: f64,
    /// Proof weight (`0.0` for unproved/nudged cameras, up to `1.0` for proved cameras).
    pub proof_weight: f64,
}

/// Result of scoring every camera at one wall spot.
#[derive(Debug, Clone, PartialEq)]
pub struct SteeringChoice {
    /// Camera with the highest trust score (`None` if no camera has positive trust).
    pub primary: Option<u32>,
    /// Cameras allowed to contribute alongside `primary` (including `primary` itself),
    /// ordered from highest to lowest trust. Only cameras scoring at least half of `primary`.
    pub active: Vec<u32>,
    /// Individual `(camera_id, score)` entries for diagnostics.
    pub scores: Vec<(u32, f64)>,
}

/// Computes `spot_quality * size_weight * freshness * exposure_quality * proof_weight`.
///
/// Returns `0.0` for any non-finite or non-positive factor.
#[must_use]
pub fn trust_score(input: &CameraTrustInput) -> f64 {
    let spot = unit(input.spot_quality);
    let fresh = unit(input.freshness);
    let exposure = unit(input.exposure_quality);
    let proof = unit(input.proof_weight);
    let size = if !input.target_size_px.is_finite() || input.target_size_px <= 0.0 {
        0.0
    } else if input.is_hand {
        (input.target_size_px / SMALL_HAND_PX).clamp(0.0, 1.0)
    } else {
        1.0
    };
    spot * size * fresh * exposure * proof
}

/// Chooses the steering camera and any secondary cameras scoring at least half as well.
#[must_use]
pub fn select_steering(cameras: &[CameraTrustInput]) -> SteeringChoice {
    let mut scores: Vec<(u32, f64)> = cameras
        .iter()
        .map(|c| (c.camera_id, trust_score(c)))
        .collect();
    scores.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let Some(&(best_id, best_score)) = scores.first() else {
        return SteeringChoice {
            primary: None,
            active: Vec::new(),
            scores,
        };
    };
    if best_score <= 0.0 {
        return SteeringChoice {
            primary: None,
            active: Vec::new(),
            scores,
        };
    }
    let threshold = best_score * JOIN_TRUST_SHARE;
    let active = scores
        .iter()
        .filter(|(_, s)| *s >= threshold && *s > 0.0)
        .map(|(id, _)| *id)
        .collect();
    SteeringChoice {
        primary: Some(best_id),
        active,
        scores,
    }
}

/// Summary of one camera reading passed into the five joining rules.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct JoinCandidate {
    /// Camera identifier.
    pub camera_id: u32,
    /// When the camera frame was taken (seconds).
    pub taken_secs: f64,
    /// Associated shadow identifier, when known.
    pub shadow_id: Option<u32>,
    /// 3D ray from camera centre toward target, when `room3d()` knows the camera pose.
    pub ray: Option<Ray3>,
    /// Position on the wall plane (cm).
    pub wall_cm: [f64; 2],
    /// Unit vector on the wall pointing toward the shadow, if known.
    pub shadow_dir: Option<[f64; 2]>,
    /// Error half-width along `shadow_dir` (cm), larger because height off wall is unknown.
    pub error_along_cm: f64,
    /// Error half-width perpendicular to `shadow_dir` (cm).
    pub error_across_cm: f64,
    /// How long this candidate has entered and moved steadily with the other (seconds).
    pub co_moved_secs: f64,
}

/// Which of the five rules decided that two readings are the same thing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JoinReason {
    /// Rule 2: both attach to the same shadow.
    SameShadow,
    /// Rule 3: two calibrated 3D rays pass within [`RAY_PASS_CM`].
    CrossedRays,
    /// Rule 4: wall positions lie within each other's directional error line toward the shadow.
    WallErrorLine,
    /// Rule 5: both entered and moved together for at least [`CO_MOVE_SECS`].
    MovedTogether,
}

/// Decision returned by [`decide_same_thing`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JoinDecision {
    /// Same physical person, hand, or torch.
    Same(JoinReason),
    /// Guaranteed distinct (rule 1: same camera at the same moment).
    DifferentSameCamera,
    /// No rule could decide; wait [`PERHAPS_WAIT_SECS`] as "perhaps" and trigger nothing.
    Unsure,
}

/// Evaluates the five ordered joining rules, returning the first rule that can decide.
#[must_use]
pub fn decide_same_thing(a: &JoinCandidate, b: &JoinCandidate) -> JoinDecision {
    // Rule 1: same camera at the same moment is always two distinct things.
    if a.camera_id == b.camera_id
        && a.taken_secs.is_finite()
        && b.taken_secs.is_finite()
        && (a.taken_secs - b.taken_secs).abs() <= SAME_MOMENT_SECS
    {
        return JoinDecision::DifferentSameCamera;
    }
    // Rule 2: both joined to the same shadow.
    if a.shadow_id.is_some() && a.shadow_id == b.shadow_id {
        return JoinDecision::Same(JoinReason::SameShadow);
    }
    // Rule 3: calibrated 3D rays pass within RAY_PASS_CM.
    if let (Some(ra), Some(rb)) = (a.ray, b.ray) {
        if let Some(dist_cm) = ray_distance_cm(ra, rb) {
            if dist_cm <= RAY_PASS_CM {
                return JoinDecision::Same(JoinReason::CrossedRays);
            }
        }
    }
    // Rule 4: wall places lie within each other's directional error line toward the shadow.
    if within_wall_error_line(a, b) {
        return JoinDecision::Same(JoinReason::WallErrorLine);
    }
    // Rule 5: entered together and moved together for at least a second.
    if a.co_moved_secs.is_finite()
        && b.co_moved_secs.is_finite()
        && a.co_moved_secs.min(b.co_moved_secs) >= CO_MOVE_SECS
    {
        return JoinDecision::Same(JoinReason::MovedTogether);
    }
    JoinDecision::Unsure
}

/// Shortest Euclidean distance (cm) between two 3D rays (`t >= 0`), or `None` for degenerate rays.
#[must_use]
pub fn ray_distance_cm(a: Ray3, b: Ray3) -> Option<f64> {
    let d1 = normalize3(a.dir)?;
    let d2 = normalize3(b.dir)?;
    if !a.origin_cm.iter().all(|v| v.is_finite()) || !b.origin_cm.iter().all(|v| v.is_finite()) {
        return None;
    }
    let w = [
        a.origin_cm[0] - b.origin_cm[0],
        a.origin_cm[1] - b.origin_cm[1],
        a.origin_cm[2] - b.origin_cm[2],
    ];
    let b_dot = dot3(d1, d2);
    let d_dot = dot3(d1, w);
    let e_dot = dot3(d2, w);
    let denom = 1.0 - b_dot * b_dot;
    let best_dist2 = if denom > 1e-9 {
        let s = (b_dot * e_dot - d_dot) / denom;
        let t = (e_dot - b_dot * d_dot) / denom;
        if s >= 0.0 && t >= 0.0 {
            ray_gap_sq(w, d1, d2, s, t)
        } else {
            let d_s0 = ray_gap_sq(w, d1, d2, 0.0, e_dot.max(0.0));
            let d_t0 = ray_gap_sq(w, d1, d2, (-d_dot).max(0.0), 0.0);
            d_s0.min(d_t0)
        }
    } else {
        let d_s0 = ray_gap_sq(w, d1, d2, 0.0, e_dot.max(0.0));
        let d_t0 = ray_gap_sq(w, d1, d2, (-d_dot).max(0.0), 0.0);
        d_s0.min(d_t0)
    };
    Some(best_dist2.max(0.0).sqrt())
}

fn within_wall_error_line(a: &JoinCandidate, b: &JoinCandidate) -> bool {
    if !a.wall_cm.iter().all(|v| v.is_finite()) || !b.wall_cm.iter().all(|v| v.is_finite()) {
        return false;
    }
    let delta = [a.wall_cm[0] - b.wall_cm[0], a.wall_cm[1] - b.wall_cm[1]];
    fits_directional_error(delta, a, b) && fits_directional_error(delta, b, a)
}

fn fits_directional_error(delta: [f64; 2], primary: &JoinCandidate, other: &JoinCandidate) -> bool {
    let across_tol = nonneg(primary.error_across_cm) + nonneg(other.error_across_cm);
    if let Some(dir) = primary.shadow_dir.and_then(normalize2) {
        let along_tol = nonneg(primary.error_along_cm) + nonneg(other.error_along_cm);
        if along_tol <= 0.0 || across_tol <= 0.0 {
            return false;
        }
        let along = (delta[0] * dir[0] + delta[1] * dir[1]).abs();
        let across = (-delta[0] * dir[1] + delta[1] * dir[0]).abs();
        let nx = along / along_tol;
        let ny = across / across_tol;
        nx * nx + ny * ny <= 1.0
    } else {
        let dist = delta[0].hypot(delta[1]);
        dist <= across_tol
    }
}

/// One camera's current wall estimate used by [`DisagreementTracker`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CameraReading {
    /// Camera identifier.
    pub camera_id: u32,
    /// Estimated wall position (cm).
    pub wall_cm: [f64; 2],
    /// Position error radius (cm).
    pub error_cm: f64,
    /// False when the camera's still-room picture no longer matches its scan photo.
    pub still_room_ok: bool,
    /// True when the observed shadow agrees with this reading.
    pub agrees_with_shadow: bool,
}

/// Action taken when two or more cameras disagree for longer than [`DISAGREE_HOLD_SECS`].
///
/// Never averages disagreeing readings.
#[derive(Debug, Clone, PartialEq)]
pub enum DisagreementOutcome {
    /// Cameras agree within their combined errors (or disagreement is still under 1 second).
    Agree,
    /// Disagreement is active but has lasted less than [`DISAGREE_HOLD_SECS`].
    Pending {
        /// Largest gap observed (cm).
        gap_cm: f64,
        /// Elapsed disagreement time (seconds).
        elapsed_secs: f64,
    },
    /// Rule 1: this camera moved relative to its scan photo and loses its proof.
    DropMovedCamera {
        /// Camera whose proof should be dropped.
        camera_id: u32,
    },
    /// Rule 2: shadow agreement selects this camera.
    BelieveShadowMatch {
        /// Camera agreeing with the shadow.
        camera_id: u32,
    },
    /// Rule 3: with 3+ cameras, the odd one out waits.
    WaitOddOneOut {
        /// Outlier camera to hold back.
        camera_id: u32,
    },
    /// Rule 4: keep the already-steering camera and emit the plain-English check sentence.
    KeepSteering {
        /// Camera kept steering.
        keep_camera: u32,
        /// Disagreement size (cm).
        gap_cm: f64,
        /// Plain-English status sentence for Rig and the status line.
        sentence: String,
    },
}

/// Tracks persistent disagreement across cameras using explicit caller timestamps.
#[derive(Debug, Clone, Default)]
pub struct DisagreementTracker {
    disagree_since: Option<f64>,
}

impl DisagreementTracker {
    /// Creates a new tracker with no active disagreement.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            disagree_since: None,
        }
    }

    /// Resets any pending disagreement timer.
    pub fn reset(&mut self) {
        self.disagree_since = None;
    }

    /// Evaluates `readings` at explicit time `now_secs` with `steering_camera` and optional
    /// plain place label (such as `"the door"`).
    pub fn evaluate(
        &mut self,
        now_secs: f64,
        readings: &[CameraReading],
        steering_camera: Option<u32>,
        near_place: Option<&str>,
    ) -> DisagreementOutcome {
        if readings.len() < 2 || !now_secs.is_finite() {
            self.disagree_since = None;
            return DisagreementOutcome::Agree;
        }
        let Some((gap_cm, excess)) = worst_disagreement(readings) else {
            self.disagree_since = None;
            return DisagreementOutcome::Agree;
        };
        if excess <= 0.0 {
            self.disagree_since = None;
            return DisagreementOutcome::Agree;
        }
        let start = *self.disagree_since.get_or_insert(now_secs);
        let elapsed = (now_secs - start).max(0.0);
        if elapsed < DISAGREE_HOLD_SECS {
            return DisagreementOutcome::Pending {
                gap_cm,
                elapsed_secs: elapsed,
            };
        }
        resolve_disagreement(readings, steering_camera, gap_cm, near_place)
    }
}

fn worst_disagreement(readings: &[CameraReading]) -> Option<(f64, f64)> {
    let mut best: Option<(f64, f64)> = None;
    for i in 0..readings.len() {
        for j in (i + 1)..readings.len() {
            let a = &readings[i];
            let b = &readings[j];
            if !a.wall_cm.iter().all(|v| v.is_finite()) || !b.wall_cm.iter().all(|v| v.is_finite())
            {
                continue;
            }
            let gap = (a.wall_cm[0] - b.wall_cm[0]).hypot(a.wall_cm[1] - b.wall_cm[1]);
            let excess = gap - (nonneg(a.error_cm) + nonneg(b.error_cm));
            if best.is_none_or(|(_, prev)| excess > prev) {
                best = Some((gap, excess));
            }
        }
    }
    best
}

fn resolve_disagreement(
    readings: &[CameraReading],
    steering_camera: Option<u32>,
    gap_cm: f64,
    near_place: Option<&str>,
) -> DisagreementOutcome {
    // 1. Camera whose still-room view no longer matches its scan loses proof.
    if let Some(moved) = readings.iter().find(|r| !r.still_room_ok) {
        return DisagreementOutcome::DropMovedCamera {
            camera_id: moved.camera_id,
        };
    }
    // 2. Shadow agreement decides when exactly one reading matches the shadow.
    let mut shadow_hits = readings.iter().filter(|r| r.agrees_with_shadow);
    if let (Some(only), None) = (shadow_hits.next(), shadow_hits.next()) {
        return DisagreementOutcome::BelieveShadowMatch {
            camera_id: only.camera_id,
        };
    }
    // 3. Three or more cameras: the odd one out waits.
    if readings.len() >= 3 {
        if let Some(odd) = odd_one_out(readings) {
            return DisagreementOutcome::WaitOddOneOut { camera_id: odd };
        }
    }
    // 4. Never average: keep the camera that was already steering and explain the gap.
    let keep_camera = steering_camera
        .filter(|id| readings.iter().any(|r| r.camera_id == *id))
        .unwrap_or(readings[0].camera_id);
    let sentence = disagreement_sentence(gap_cm, near_place);
    DisagreementOutcome::KeepSteering {
        keep_camera,
        gap_cm,
        sentence,
    }
}

fn odd_one_out(readings: &[CameraReading]) -> Option<u32> {
    let mut worst_id = None;
    let mut worst_sum = -1.0_f64;
    for a in readings {
        let sum: f64 = readings
            .iter()
            .filter(|b| b.camera_id != a.camera_id)
            .map(|b| (a.wall_cm[0] - b.wall_cm[0]).hypot(a.wall_cm[1] - b.wall_cm[1]))
            .sum();
        if sum > worst_sum {
            worst_sum = sum;
            worst_id = Some(a.camera_id);
        }
    }
    worst_id
}

/// Formats the plain-English disagreement message for Rig and the editor status line.
#[must_use]
pub fn disagreement_sentence(gap_cm: f64, near_place: Option<&str>) -> String {
    let cm = if gap_cm.is_finite() {
        gap_cm.max(0.0).round()
    } else {
        0.0
    };
    if let Some(place) = near_place.map(str::trim).filter(|s| !s.is_empty()) {
        format!("Two cameras disagree by {cm:.0} cm near {place}. Check them.")
    } else {
        format!("Two cameras disagree by {cm:.0} cm. Check them.")
    }
}

/// Local Jacobian of a camera-to-wall correspondence in one patch of the image.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MapPatch {
    /// Patch identifier (grid index or region id).
    pub patch_id: u32,
    /// `d(wall_x) / d(cam_x)`.
    pub d_wx_dx: f64,
    /// `d(wall_x) / d(cam_y)`.
    pub d_wx_dy: f64,
    /// `d(wall_y) / d(cam_x)`.
    pub d_wy_dx: f64,
    /// `d(wall_y) / d(cam_y)`.
    pub d_wy_dy: f64,
}

impl MapPatch {
    /// Signed 2x2 determinant; negative means orientation is flipped (mirrored).
    #[must_use]
    pub fn determinant(self) -> f64 {
        self.d_wx_dx * self.d_wy_dy - self.d_wx_dy * self.d_wy_dx
    }
}

/// Whether the camera's view of the wall matches normal or mirrored left/right order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Handedness {
    /// Going right in the camera matches going right on the wall.
    Normal,
    /// Going right in the camera goes left on the wall; swap left and right hands back.
    Mirrored,
    /// Not enough non-degenerate patches to decide.
    Unknown,
}

/// Determines overall camera handedness from the majority sign of patch determinants.
#[must_use]
pub fn check_handedness(patches: &[MapPatch]) -> Handedness {
    let mut pos = 0_usize;
    let mut neg = 0_usize;
    for p in patches {
        let det = p.determinant();
        if !det.is_finite() || det.abs() < 1e-6 {
            continue;
        }
        if det > 0.0 {
            pos += 1;
        } else {
            neg += 1;
        }
    }
    if pos == 0 && neg == 0 {
        Handedness::Unknown
    } else if neg > pos {
        Handedness::Mirrored
    } else {
        Handedness::Normal
    }
}

/// Returns patch ids whose orientation disagrees with the camera's global handedness
/// (indicating an isolated mirror on the wall that should be excluded).
#[must_use]
pub fn find_mirror_patches(patches: &[MapPatch]) -> Vec<u32> {
    let overall = check_handedness(patches);
    if overall == Handedness::Unknown {
        return Vec::new();
    }
    let want_pos = overall == Handedness::Normal;
    patches
        .iter()
        .filter(|p| {
            let det = p.determinant();
            det.is_finite() && det.abs() >= 1e-6 && (det > 0.0) != want_pos
        })
        .map(|p| p.patch_id)
        .collect()
}

/// Axis-aligned person bounding box in wall or image coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PersonBox {
    /// Track identifier for this visit (no face, nothing kept).
    pub person_id: u32,
    /// Minimum x corner.
    pub min_x: f64,
    /// Minimum y corner.
    pub min_y: f64,
    /// Maximum x corner.
    pub max_x: f64,
    /// Maximum y corner.
    pub max_y: f64,
}

impl PersonBox {
    fn contains(self, x: f64, y: f64) -> bool {
        x >= self.min_x && x <= self.max_x && y >= self.min_y && y <= self.max_y
    }

    fn center_dist_sq(self, x: f64, y: f64) -> f64 {
        let cx = 0.5 * (self.min_x + self.max_x);
        let cy = 0.5 * (self.min_y + self.max_y);
        (x - cx).powi(2) + (y - cy).powi(2)
    }
}

/// One detected hand/wrist candidate awaiting assignment to a person.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HandCandidate {
    /// Hand track identifier.
    pub hand_id: u32,
    /// Horizontal position.
    pub x: f64,
    /// Vertical position.
    pub y: f64,
    /// Confidence in `0.0..=1.0`.
    pub confidence: f64,
}

/// Result of assigning hands to people while enforcing at most two hands per person.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HandAssignment {
    /// Pairs `(hand_id, person_id)` accepted (never more than [`MAX_HANDS_PER_PERSON`] per person).
    pub assigned: Vec<(u32, u32)>,
    /// Hand ids that matched no person box or exceeded the two-hand cap and wait.
    pub waiting: Vec<u32>,
}

/// Assigns each hand to the containing person box (nearest center on overlap), keeping only the
/// two surest hands per person.
#[must_use]
pub fn assign_hands_to_people(people: &[PersonBox], hands: &[HandCandidate]) -> HandAssignment {
    let mut ranked: Vec<HandCandidate> = hands.to_vec();
    ranked.sort_by(|a, b| {
        unit(b.confidence)
            .total_cmp(&unit(a.confidence))
            .then_with(|| a.hand_id.cmp(&b.hand_id))
    });
    let mut counts = vec![0_usize; people.len()];
    let mut assigned = Vec::new();
    let mut waiting = Vec::new();
    for hand in ranked {
        if !hand.x.is_finite() || !hand.y.is_finite() {
            waiting.push(hand.hand_id);
            continue;
        }
        let chosen = people
            .iter()
            .enumerate()
            .filter(|(idx, p)| counts[*idx] < MAX_HANDS_PER_PERSON && p.contains(hand.x, hand.y))
            .min_by(|(_, a), (_, b)| {
                a.center_dist_sq(hand.x, hand.y)
                    .total_cmp(&b.center_dist_sq(hand.x, hand.y))
            });
        if let Some((idx, person)) = chosen {
            counts[idx] += 1;
            assigned.push((hand.hand_id, person.person_id));
        } else {
            waiting.push(hand.hand_id);
        }
    }
    HandAssignment { assigned, waiting }
}

#[inline]
fn unit(v: f64) -> f64 {
    if v.is_finite() {
        v.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

#[inline]
fn nonneg(v: f64) -> f64 {
    if v.is_finite() {
        v.max(0.0)
    } else {
        0.0
    }
}

#[inline]
fn dot3(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn ray_gap_sq(w: [f64; 3], d1: [f64; 3], d2: [f64; 3], s: f64, t: f64) -> f64 {
    let rx = w[0] + s * d1[0] - t * d2[0];
    let ry = w[1] + s * d1[1] - t * d2[1];
    let rz = w[2] + s * d1[2] - t * d2[2];
    rx * rx + ry * ry + rz * rz
}

fn normalize3(v: [f64; 3]) -> Option<[f64; 3]> {
    if !v.iter().all(|c| c.is_finite()) {
        return None;
    }
    let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    (len > 1e-9).then_some([v[0] / len, v[1] / len, v[2] / len])
}

fn normalize2(v: [f64; 2]) -> Option<[f64; 2]> {
    if !v.iter().all(|c| c.is_finite()) {
        return None;
    }
    let len = v[0].hypot(v[1]);
    (len > 1e-9).then_some([v[0] / len, v[1] / len])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base_cand(camera_id: u32, taken_secs: f64, wall_cm: [f64; 2]) -> JoinCandidate {
        JoinCandidate {
            camera_id,
            taken_secs,
            shadow_id: None,
            ray: None,
            wall_cm,
            shadow_dir: None,
            error_along_cm: 35.0,
            error_across_cm: 8.0,
            co_moved_secs: 0.0,
        }
    }

    #[test]
    fn trust_scoring_scales_small_hands_and_joins_only_half_as_good() {
        let strong = CameraTrustInput {
            camera_id: 1,
            spot_quality: 1.0,
            target_size_px: 80.0,
            is_hand: true,
            freshness: 1.0,
            exposure_quality: 1.0,
            proof_weight: 1.0,
        };
        let half_hand = CameraTrustInput {
            camera_id: 2,
            target_size_px: 20.0,
            ..strong
        };
        let weak = CameraTrustInput {
            camera_id: 3,
            target_size_px: 10.0,
            ..strong
        };
        let unproved = CameraTrustInput {
            camera_id: 4,
            proof_weight: 0.0,
            ..strong
        };
        let choice = select_steering(&[strong, half_hand, weak, unproved]);
        assert_eq!(choice.primary, Some(1));
        assert_eq!(choice.active, vec![1, 2]);
    }

    #[test]
    fn five_joining_rules_fire_in_order_and_handle_error_line() {
        // Rule 1: same camera at same moment is always different.
        let mut a = base_cand(1, 1.000, [10.0, 10.0]);
        let mut b = base_cand(1, 1.002, [10.0, 10.0]);
        a.shadow_id = Some(7);
        b.shadow_id = Some(7);
        assert_eq!(decide_same_thing(&a, &b), JoinDecision::DifferentSameCamera);

        // Rule 2: same shadow joins across cameras.
        b.camera_id = 2;
        assert_eq!(
            decide_same_thing(&a, &b),
            JoinDecision::Same(JoinReason::SameShadow)
        );

        // Rule 3: 3D rays passing within 15 cm join.
        let mut ra = base_cand(1, 1.0, [0.0, 0.0]);
        let mut rb = base_cand(2, 1.0, [100.0, 100.0]);
        ra.ray = Some(Ray3 {
            origin_cm: [0.0, 0.0, 200.0],
            dir: [0.0, 0.0, -1.0],
        });
        rb.ray = Some(Ray3 {
            origin_cm: [200.0, 5.0, 100.0],
            dir: [-1.0, 0.0, 0.0],
        });
        assert_eq!(
            decide_same_thing(&ra, &rb),
            JoinDecision::Same(JoinReason::CrossedRays)
        );

        // Rule 4: error is a line toward the shadow, not a circle.
        let mut la = base_cand(1, 1.0, [0.0, 0.0]);
        let mut lb = base_cand(2, 1.0, [40.0, 0.0]);
        la.shadow_dir = Some([1.0, 0.0]);
        lb.shadow_dir = Some([1.0, 0.0]);
        assert_eq!(
            decide_same_thing(&la, &lb),
            JoinDecision::Same(JoinReason::WallErrorLine)
        );
        lb.wall_cm = [0.0, 40.0];
        assert_eq!(decide_same_thing(&la, &lb), JoinDecision::Unsure);

        // Rule 5: moving together for >= 1 s joins.
        lb.co_moved_secs = 1.2;
        la.co_moved_secs = 1.2;
        assert_eq!(
            decide_same_thing(&la, &lb),
            JoinDecision::Same(JoinReason::MovedTogether)
        );
    }

    #[test]
    fn disagreement_tracker_resolves_moved_shadow_outlier_and_keeps_steering() {
        let mut tr = DisagreementTracker::new();
        let pair = [
            CameraReading {
                camera_id: 1,
                wall_cm: [0.0, 0.0],
                error_cm: 2.0,
                still_room_ok: true,
                agrees_with_shadow: false,
            },
            CameraReading {
                camera_id: 2,
                wall_cm: [12.0, 0.0],
                error_cm: 2.0,
                still_room_ok: true,
                agrees_with_shadow: false,
            },
        ];
        assert!(matches!(
            tr.evaluate(0.0, &pair, Some(1), Some("the door")),
            DisagreementOutcome::Pending { .. }
        ));
        assert_eq!(
            tr.evaluate(1.2, &pair, Some(1), Some("the door")),
            DisagreementOutcome::KeepSteering {
                keep_camera: 1,
                gap_cm: 12.0,
                sentence: "Two cameras disagree by 12 cm near the door. Check them.".to_owned(),
            }
        );

        let moved = [
            pair[0],
            CameraReading {
                still_room_ok: false,
                ..pair[1]
            },
        ];
        assert_eq!(
            tr.evaluate(2.0, &moved, Some(1), None),
            DisagreementOutcome::DropMovedCamera { camera_id: 2 }
        );

        let shadow = [
            pair[0],
            CameraReading {
                agrees_with_shadow: true,
                ..pair[1]
            },
        ];
        assert_eq!(
            tr.evaluate(2.1, &shadow, Some(1), None),
            DisagreementOutcome::BelieveShadowMatch { camera_id: 2 }
        );

        let three = [
            pair[0],
            CameraReading {
                camera_id: 2,
                wall_cm: [1.0, 0.0],
                error_cm: 2.0,
                still_room_ok: true,
                agrees_with_shadow: false,
            },
            CameraReading {
                camera_id: 3,
                wall_cm: [30.0, 0.0],
                error_cm: 2.0,
                still_room_ok: true,
                agrees_with_shadow: false,
            },
        ];
        assert_eq!(
            tr.evaluate(2.2, &three, Some(1), None),
            DisagreementOutcome::WaitOddOneOut { camera_id: 3 }
        );
    }

    #[test]
    fn handedness_detects_mirrored_camera_and_isolated_mirror_patch() {
        let normal = MapPatch {
            patch_id: 1,
            d_wx_dx: 1.0,
            d_wx_dy: 0.0,
            d_wy_dx: 0.0,
            d_wy_dy: 1.0,
        };
        let flipped = MapPatch {
            patch_id: 9,
            d_wx_dx: -1.0,
            d_wx_dy: 0.0,
            d_wy_dx: 0.0,
            d_wy_dy: 1.0,
        };
        assert_eq!(
            check_handedness(&[
                normal,
                MapPatch {
                    patch_id: 2,
                    ..normal
                },
                flipped
            ]),
            Handedness::Normal
        );
        assert_eq!(
            find_mirror_patches(&[
                normal,
                MapPatch {
                    patch_id: 2,
                    ..normal
                },
                flipped
            ]),
            vec![9]
        );
        assert_eq!(
            check_handedness(&[
                flipped,
                MapPatch {
                    patch_id: 3,
                    ..flipped
                }
            ]),
            Handedness::Mirrored
        );
    }

    #[test]
    fn hand_assignment_caps_each_person_at_two_surest_hands() {
        let people = [
            PersonBox {
                person_id: 1,
                min_x: 0.0,
                min_y: 0.0,
                max_x: 100.0,
                max_y: 200.0,
            },
            PersonBox {
                person_id: 2,
                min_x: 150.0,
                min_y: 0.0,
                max_x: 250.0,
                max_y: 200.0,
            },
        ];
        let hands = [
            HandCandidate {
                hand_id: 10,
                x: 30.0,
                y: 80.0,
                confidence: 0.9,
            },
            HandCandidate {
                hand_id: 11,
                x: 70.0,
                y: 80.0,
                confidence: 0.8,
            },
            HandCandidate {
                hand_id: 12,
                x: 50.0,
                y: 90.0,
                confidence: 0.4,
            },
            HandCandidate {
                hand_id: 13,
                x: 200.0,
                y: 90.0,
                confidence: 0.7,
            },
            HandCandidate {
                hand_id: 14,
                x: 400.0,
                y: 90.0,
                confidence: 0.95,
            },
        ];
        let res = assign_hands_to_people(&people, &hands);
        assert_eq!(res.assigned, vec![(10, 1), (11, 1), (13, 2)]);
        assert_eq!(res.waiting, vec![14, 12]);
    }
}
