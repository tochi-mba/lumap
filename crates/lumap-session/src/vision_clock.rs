//! One clock for all cameras: dating every picture to when it was taken, measuring arrival
//! unevenness, replaying late sights inside a 6 second window, enforcing the 0.5 second steering
//! rule, capping carry-on at 0.4 seconds, and separating sharp pointing from 0.15 second gliding
//! for drawing.

#[path = "vision_room_clock.rs"]
pub mod room;

use lumap_core::geom::Vec2;
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// Seconds of sight history kept for inserting late camera readings in chronological order.
pub const HISTORY_SECS: f64 = 6.0;
/// Maximum seconds a track is carried forward without a fresh sight from a steering camera.
pub const CARRY_ON_MAX_SECS: f64 = 0.4;
/// A camera more than this many seconds behind the quickest one seeing the same spot never
/// steers; it confirms, counts, and keeps track numbers alive.
pub const STEER_LAG_MAX_SECS: f64 = 0.5;
/// Time constant in seconds over which drawn positions glide toward the sharp position.
pub const GLIDE_SECS: f64 = 0.15;
/// Seconds without a fresh arrival from any camera seeing a track before it is considered gone.
pub const TRACK_GONE_SECS: f64 = 0.5;

/// Default frame interval assumed before two distinct frames have arrived (30 fps).
const DEFAULT_INTERVAL_SECS: f64 = 1.0 / 30.0;
/// Smoothing weight for frame interval and jitter exponential moving averages.
const INTERVAL_EMA_ALPHA: f64 = 0.2;
/// Minimum valid arrival delta (seconds) accepted into the interval estimator.
const MIN_INTERVAL_SECS: f64 = 0.001;
/// Maximum valid arrival delta (seconds) accepted into the interval estimator.
const MAX_INTERVAL_SECS: f64 = 5.0;
/// Minimum samples required before suggesting a delay adjustment along a track's path.
const MIN_DRIFT_SAMPLES: usize = 6;
/// Minimum speed required for a sample to inform along-path delay adjustment.
const MIN_DRIFT_SPEED: f64 = 0.15;
/// Minimum median along-path time error (seconds) before returning a delay adjustment hint.
const MIN_DRIFT_OFFSET_SECS: f64 = 0.05;
/// Maximum single-step delay adjustment hint (seconds).
const MAX_DRIFT_ADJUST_SECS: f64 = 0.25;
/// Window around a sight's taken time used to determine whether another camera still sees the
/// same track spot.
const SAME_SPOT_RECENT_SECS: f64 = STEER_LAG_MAX_SECS;
/// Two sights from the same camera within this many seconds are treated as distinct objects.
const SAME_MOMENT_MIN_SECS: f64 = 0.005;
/// Maximum samples kept per track for along-path delay drift detection.
const MAX_DRIFT_HISTORY: usize = 24;
/// Maximum seconds allowed for matching a faster camera sight across a slow camera's lag gap.
/// Output position carry-on for pointing and dimming remains capped at [`CARRY_ON_MAX_SECS`].
const ASSOC_LAG_BRIDGE_SECS: f64 = 2.0;
/// How fast somebody may have gone, in metres a second, while a slow camera has not caught up
/// with a quick one: a brisk walk, above the 1.2 m/s the plan's numbers were made with. They may
/// have turned round meanwhile, so their last speed says little about where they are.
const BRIDGE_REACH_PER_SEC: f64 = 2.0;

/// Where a camera's measured delay came from, ordered from least to most authoritative.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
#[repr(u8)]
pub enum DelaySource {
    /// No delay measurement is available. The camera may count people, not place them.
    #[default]
    Unknown = 0,
    /// Estimated from live projector correlation (`what-the-camera-should-see`).
    Expect = 1,
    /// Measured during the camera proof / sighting check.
    Proof = 2,
    /// Measured during the structured-light scan.
    Scan = 3,
}

impl DelaySource {
    /// Converts a stored byte back into a [`DelaySource`], defaulting unknown values to
    /// [`DelaySource::Unknown`].
    #[must_use]
    pub const fn from_u8(raw: u8) -> Self {
        match raw {
            1 => Self::Expect,
            2 => Self::Proof,
            3 => Self::Scan,
            _ => Self::Unknown,
        }
    }

    /// True when the camera has a known delay from scan, proof, or live expectation.
    #[must_use]
    pub const fn is_known(self) -> bool {
        !matches!(self, Self::Unknown)
    }

    /// True when this camera may place people, hands, or lights on the wall.
    /// A camera with no known delay may count people, not place them.
    #[must_use]
    pub const fn can_place(self) -> bool {
        self.is_known()
    }
}

/// Picks the highest-priority known delay among `(explicit, expect)`.
/// Priority order: `Scan` > `Proof` > `Expect` > `Unknown`.
#[must_use]
pub fn resolve_delay(
    explicit: (Duration, DelaySource),
    expect_secs: Option<f64>,
) -> (Duration, DelaySource) {
    let from_expect = expect_secs.filter(|d| d.is_finite() && *d >= 0.0).map(|d| {
        (
            Duration::from_secs_f64(d.min(HISTORY_SECS)),
            DelaySource::Expect,
        )
    });
    match from_expect {
        Some(exp) if !explicit.1.is_known() || explicit.1 < exp.1 => exp,
        _ => {
            if explicit.1.is_known() {
                explicit
            } else {
                (Duration::ZERO, DelaySource::Unknown)
            }
        }
    }
}

/// When a camera picture was taken, derived from its arrival time and measured delay.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TakenStamp {
    /// Wall-clock instant the picture was taken (`arrived - delay`).
    pub taken: Instant,
    /// Relative seconds on the worker clock (`arrived_secs - delay_secs`, may be negative right
    /// after startup so early frames stay ordered on the shared timeline).
    pub taken_secs: f64,
    /// Time spread around `taken`: half a frame interval plus the measured unevenness.
    pub spread: Duration,
    /// True when `delay` came from scan, proof, or live expectation.
    pub delay_known: bool,
    /// Source of the delay used to compute `taken`.
    pub source: DelaySource,
}

/// Tracks a single camera's frame interval and arrival unevenness (jitter) to date every
/// distinct picture to when it was taken.
#[derive(Debug, Clone)]
pub struct FrameClock {
    last_arrived_secs: Option<f64>,
    mean_interval: f64,
    jitter: f64,
    samples: u32,
}

impl Default for FrameClock {
    fn default() -> Self {
        Self::new()
    }
}

impl FrameClock {
    /// Creates a new clock estimator assuming 30 fps until distinct frames arrive.
    #[must_use]
    pub fn new() -> Self {
        Self {
            last_arrived_secs: None,
            mean_interval: DEFAULT_INTERVAL_SECS,
            jitter: 0.0,
            samples: 0,
        }
    }

    /// Records the arrival time (in worker seconds) of a distinct (non-duplicate) picture.
    pub fn record_arrival(&mut self, arrived_secs: f64) {
        if !arrived_secs.is_finite() {
            return;
        }
        if let Some(prev) = self.last_arrived_secs {
            let dt = arrived_secs - prev;
            if (MIN_INTERVAL_SECS..=MAX_INTERVAL_SECS).contains(&dt) {
                if self.samples == 0 {
                    self.mean_interval = dt;
                    self.jitter = 0.0;
                } else {
                    let diff = (dt - self.mean_interval).abs();
                    self.mean_interval += INTERVAL_EMA_ALPHA * (dt - self.mean_interval);
                    self.jitter += INTERVAL_EMA_ALPHA * (diff - self.jitter);
                }
                self.samples = self.samples.saturating_add(1);
            }
        }
        self.last_arrived_secs = Some(arrived_secs);
    }

    /// Current mean interval between distinct pictures, in seconds.
    #[must_use]
    pub fn mean_interval_secs(&self) -> f64 {
        self.mean_interval
    }

    /// Current measured unevenness (EMA of absolute deviation from the mean interval), in seconds.
    #[must_use]
    pub fn jitter_secs(&self) -> f64 {
        self.jitter
    }

    /// Time spread in seconds: half a picture interval plus the measured unevenness.
    #[must_use]
    pub fn spread_secs(&self) -> f64 {
        0.5 * self.mean_interval + self.jitter
    }

    /// Dates a picture arriving at `(arrived, arrived_secs)` using `delay` and `source`.
    #[must_use]
    pub fn stamp(
        &self,
        arrived: Instant,
        arrived_secs: f64,
        delay: Duration,
        source: DelaySource,
    ) -> TakenStamp {
        let applied_delay = if source.is_known() {
            delay
        } else {
            Duration::ZERO
        };
        let delay_secs = applied_delay.as_secs_f64();
        let taken = arrived.checked_sub(applied_delay).unwrap_or(arrived);
        let taken_secs = arrived_secs - delay_secs;
        let spread = Duration::from_secs_f64(self.spread_secs().max(0.0));
        TakenStamp {
            taken,
            taken_secs,
            spread,
            delay_known: source.is_known(),
            source,
        }
    }

    /// The time single-camera detectors are told: when the newest distinct picture came, in
    /// worker seconds. They only need how long it is from one picture to the next, and a camera's
    /// delay is the same for both, so it is left out: an estimate of it that changes would make
    /// time stand still, or jump so far that a hand is let go or a torch taken for a lamp. A
    /// picture that is looked at again has the time it had.
    #[must_use]
    pub fn detector_secs(&self) -> f64 {
        self.last_arrived_secs.unwrap_or(0.0)
    }
}

/// One observation from a single camera dated to when its picture was taken.
#[derive(Debug, Clone)]
pub struct Sight {
    /// Camera identifier.
    pub camera: String,
    /// When the picture was taken (`arrived - delay`), in seconds on the shared clock.
    pub taken: f64,
    /// Time spread around `taken` (half a picture plus measured unevenness), in seconds.
    pub spread: f64,
    /// When the picture arrived, in seconds on the shared clock.
    pub arrived: f64,
    /// True when the camera's delay is known (scan, proof, or live expectation).
    /// Unknown-delay sights may count people and confirm tracks, never place or steer them.
    pub delay_known: bool,
    /// Position on the wall (same units as `error`, e.g. metres).
    pub pos: Vec2,
    /// Position error radius in wall units.
    pub error: f64,
    /// View quality trust factor for this camera at this spot (`0.0..=1.0`).
    pub trust: f64,
    /// Optional shadow id linking multiple cameras seeing the same person's shadow.
    pub shadow_id: Option<u64>,
}

impl Sight {
    /// Measured delay of this sight in seconds (`arrived - taken`), clamped to `>= 0`.
    #[must_use]
    pub fn delay_secs(&self) -> f64 {
        (self.arrived - self.taken).max(0.0)
    }
}

/// Lifecycle state of a tracked object or person.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrackState {
    /// Actively seen by at least one fresh camera.
    Seen,
    /// Carried forward without a fresh sight (for at most [`CARRY_ON_MAX_SECS`]).
    Guessed,
    /// No fresh sight for longer than [`TRACK_GONE_SECS`].
    Gone,
}

/// Published track snapshot produced by [`WorldClock`].
#[derive(Debug, Clone)]
pub struct Track {
    /// Stable identifier for this visit.
    pub id: u64,
    /// Sharp position for pointing and dimming (extrapolated at most [`CARRY_ON_MAX_SECS`]).
    pub sharp: Vec2,
    /// Glided position for drawing (smoothed over [`GLIDE_SECS`]).
    pub drawn: Vec2,
    /// Estimated velocity in wall units per second.
    pub vel: Vec2,
    /// Taken timestamp of the latest matching sight.
    pub last_taken: f64,
    /// Arrival timestamp of the latest matching sight.
    pub last_arrived: f64,
    /// Current state.
    pub state: TrackState,
    /// Cameras currently confirming or steering this track.
    pub cameras: Vec<String>,
    /// Camera currently steering this track, if any known-delay camera sees it freshly.
    pub steering_camera: Option<String>,
    /// True when only unknown-delay cameras have seen this track (counting only, no wall place).
    pub count_only: bool,
    /// Optional delay adjustments (seconds to add to camera delay) when a confirming camera is
    /// consistently offset along the track's path.
    pub delay_hints: Vec<(String, f64)>,
}

/// Tuning parameters for [`WorldClock`].
#[derive(Debug, Clone, Copy)]
pub struct WorldConfig {
    /// Base match distance in wall units (e.g. metres) when associating sights to tracks.
    pub match_radius: f64,
    /// Seconds of sight history retained for late-arrival replay.
    pub history_secs: f64,
    /// Maximum carry-on extrapolation in seconds.
    pub carry_on_secs: f64,
    /// Maximum lag gap behind the quickest camera seeing the same spot before steering is barred.
    pub steer_lag_max_secs: f64,
    /// Glide time constant in seconds for drawn positions.
    pub glide_secs: f64,
    /// Seconds without a fresh arrival before a track is marked [`TrackState::Gone`].
    pub gone_secs: f64,
    /// How fast somebody may have gone while a slow camera has not caught up with a quick one,
    /// in wall units per second, for the two to be counted as one person meanwhile.
    pub bridge_speed: f64,
}

impl Default for WorldConfig {
    fn default() -> Self {
        Self {
            match_radius: 0.5,
            history_secs: HISTORY_SECS,
            carry_on_secs: CARRY_ON_MAX_SECS,
            steer_lag_max_secs: STEER_LAG_MAX_SECS,
            glide_secs: GLIDE_SECS,
            gone_secs: TRACK_GONE_SECS,
            bridge_speed: BRIDGE_REACH_PER_SEC,
        }
    }
}

#[derive(Debug, Clone)]
struct CamObs {
    velocity_known: bool,
    taken: f64,
    arrived: f64,
    delay: f64,
    pos: Vec2,
    vel: Vec2,
    trust: f64,
    delay_known: bool,
}

#[derive(Debug, Clone)]
struct ReplayTrack {
    id: u64,
    pos: Vec2,
    vel: Vec2,
    error: f64,
    last_taken: f64,
    last_steer_taken: f64,
    last_arrived: f64,
    last_shadow_id: Option<u64>,
    steering_camera: Option<String>,
    has_placed_pos: bool,
    per_camera: HashMap<String, CamObs>,
    drift_samples: HashMap<String, Vec<(Vec2, Vec2, Vec2)>>,
}

/// Multi-camera shared timeline that inserts late sights at their `taken` timestamp, replays
/// tracks over the last 6 seconds, enforces the 0.5 second steering rule, caps carry-on at
/// 0.4 seconds, and glides drawn positions over 0.15 seconds.
#[derive(Debug, Clone)]
pub struct WorldClock {
    config: WorldConfig,
    /// Sorted by `(taken, delay_secs, camera)`.
    sights: Vec<Sight>,
    /// Permanent track state advanced as sights age past `history_secs`.
    base_tracks: Vec<ReplayTrack>,
    next_id: u64,
    latest_time: Option<f64>,
    last_drawn: HashMap<u64, Vec2>,
    last_eval_time: Option<f64>,
    /// Count of sights rejected because they arrived older than the 6 s window.
    pub dropped_too_late: u64,
}

impl Default for WorldClock {
    fn default() -> Self {
        Self::new(WorldConfig::default())
    }
}

impl WorldClock {
    /// Creates an empty [`WorldClock`] with the given configuration.
    #[must_use]
    pub fn new(config: WorldConfig) -> Self {
        Self {
            config,
            sights: Vec::new(),
            base_tracks: Vec::new(),
            next_id: 1,
            latest_time: None,
            last_drawn: HashMap::new(),
            last_eval_time: None,
            dropped_too_late: 0,
        }
    }

    /// Number of sights currently retained inside the replay window.
    #[must_use]
    pub fn buffered_sights(&self) -> usize {
        self.sights.len()
    }

    /// Inserts `sight` into its chronological position by `taken`. Returns `false` if it was
    /// older than the retained history window.
    pub fn push_sight(&mut self, sight: Sight) -> bool {
        if !sight.taken.is_finite() || !sight.arrived.is_finite() {
            return false;
        }
        let newest = self
            .latest_time
            .map_or(sight.arrived, |t| t.max(sight.arrived));
        let cutoff = newest - self.config.history_secs;
        if self.latest_time.is_some() && sight.taken < cutoff {
            self.dropped_too_late = self.dropped_too_late.saturating_add(1);
            return false;
        }
        self.latest_time = Some(newest);
        let idx = self
            .sights
            .partition_point(|existing| sight_cmp(existing, &sight).is_le());
        self.sights.insert(idx, sight);
        self.prune_into_base(cutoff);
        true
    }

    /// Replays all sights in the 6 s window on top of `base_tracks` and produces both sharp
    /// (pointing/dimming) and gliding (drawing) tracks at shared clock time `now`.
    pub fn evaluate(&mut self, now: f64) -> Vec<Track> {
        if !now.is_finite() {
            return Vec::new();
        }
        let newest = self.latest_time.map_or(now, |t| t.max(now));
        self.latest_time = Some(newest);
        let cutoff = newest - self.config.history_secs;
        self.prune_into_base(cutoff);

        let mut tracks = self.base_tracks.clone();
        let mut next_id = self.next_id;
        for sight in &self.sights {
            apply_sight(&mut tracks, &mut next_id, sight, &self.config);
        }

        let dt_eval = self
            .last_eval_time
            .map_or(0.0, |prev| (now - prev).max(0.0));
        self.last_eval_time = Some(now);
        let glide_alpha = if dt_eval > 0.0 && self.config.glide_secs > 0.0 {
            1.0 - (-dt_eval / self.config.glide_secs).exp()
        } else {
            1.0
        };

        let mut out = Vec::with_capacity(tracks.len());
        let mut alive_drawn = HashMap::with_capacity(tracks.len());
        for tr in &tracks {
            let age_arrived = (now - tr.last_arrived).max(0.0);
            if age_arrived > self.config.gone_secs {
                continue;
            }
            let steering = pick_steering_camera(tr, now, &self.config);
            let state = if age_arrived <= FRESH_SEEN_SECS {
                TrackState::Seen
            } else {
                TrackState::Guessed
            };
            let extrap_dt = if tr.has_placed_pos {
                (now - tr.last_steer_taken).clamp(0.0, self.config.carry_on_secs)
            } else {
                0.0
            };
            let sharp = Vec2::new(
                tr.pos.x + tr.vel.x * extrap_dt,
                tr.pos.y + tr.vel.y * extrap_dt,
            );
            let drawn = match self.last_drawn.get(&tr.id).copied() {
                Some(prev) if dt_eval > 0.0 => Vec2::new(
                    prev.x + (sharp.x - prev.x) * glide_alpha,
                    prev.y + (sharp.y - prev.y) * glide_alpha,
                ),
                _ => sharp,
            };
            alive_drawn.insert(tr.id, drawn);

            let mut cameras: Vec<String> = tr
                .per_camera
                .iter()
                .filter(|(_, obs)| now - obs.arrived <= self.config.gone_secs)
                .map(|(name, _)| name.clone())
                .collect();
            cameras.sort();

            let mut delay_hints = Vec::new();
            for (cam, samples) in &tr.drift_samples {
                if let Some(hint) = suggest_delay_offset(samples) {
                    delay_hints.push((cam.clone(), hint));
                }
            }
            delay_hints.sort_by(|a, b| a.0.cmp(&b.0));

            out.push(Track {
                id: tr.id,
                sharp,
                drawn,
                vel: tr.vel,
                last_taken: tr.last_taken,
                last_arrived: tr.last_arrived,
                state,
                cameras,
                steering_camera: steering,
                count_only: !tr.has_placed_pos,
                delay_hints,
            });
        }
        self.last_drawn = alive_drawn;
        out
    }

    fn prune_into_base(&mut self, cutoff: f64) {
        let split = self.sights.partition_point(|s| s.taken < cutoff);
        if split == 0 {
            return;
        }
        for sight in self.sights.drain(..split) {
            apply_sight(
                &mut self.base_tracks,
                &mut self.next_id,
                &sight,
                &self.config,
            );
        }
        self.base_tracks
            .retain(|tr| cutoff - tr.last_arrived <= self.config.history_secs);
    }
}

fn sight_cmp(a: &Sight, b: &Sight) -> std::cmp::Ordering {
    a.taken
        .total_cmp(&b.taken)
        .then_with(|| a.delay_secs().total_cmp(&b.delay_secs()))
        .then_with(|| a.camera.cmp(&b.camera))
}

const FRESH_SEEN_SECS: f64 = 0.25;

fn pick_steering_camera(tr: &ReplayTrack, now: f64, cfg: &WorldConfig) -> Option<String> {
    let mut best: Option<(&str, f64, f64)> = None;
    let mut quickest_lag = f64::INFINITY;
    for obs in tr.per_camera.values() {
        if !obs.delay_known || now - obs.arrived > cfg.gone_secs {
            continue;
        }
        if obs.delay < quickest_lag {
            quickest_lag = obs.delay;
        }
    }
    if !quickest_lag.is_finite() {
        return None;
    }
    for (cam, obs) in &tr.per_camera {
        if !obs.delay_known || now - obs.arrived > cfg.gone_secs {
            continue;
        }
        if obs.delay - quickest_lag > cfg.steer_lag_max_secs {
            continue;
        }
        let score = obs.trust - 0.1 * obs.delay;
        match best {
            None => best = Some((cam.as_str(), score, obs.delay)),
            Some((_, best_score, best_delay))
                if score > best_score + 1e-9
                    || ((score - best_score).abs() <= 1e-9 && obs.delay < best_delay) =>
            {
                best = Some((cam.as_str(), score, obs.delay));
            }
            _ => {}
        }
    }
    best.map(|(name, _, _)| name.to_string())
}

fn can_steer_at(tr: &ReplayTrack, sight: &Sight, cfg: &WorldConfig) -> bool {
    if !sight.delay_known {
        return false;
    }
    let sight_delay = sight.delay_secs();
    for (cam, obs) in &tr.per_camera {
        if cam == &sight.camera || !obs.delay_known {
            continue;
        }
        if sight.taken - obs.taken <= SAME_SPOT_RECENT_SECS
            && sight_delay - obs.delay > cfg.steer_lag_max_secs
        {
            return false;
        }
    }
    true
}

fn apply_sight(tracks: &mut Vec<ReplayTrack>, next_id: &mut u64, sight: &Sight, cfg: &WorldConfig) {
    let matched = find_matching_track(tracks, sight, cfg);
    let Some(idx) = matched else {
        let mut per_camera = HashMap::new();
        per_camera.insert(
            sight.camera.clone(),
            CamObs {
                velocity_known: false,
                taken: sight.taken,
                arrived: sight.arrived,
                delay: sight.delay_secs(),
                pos: sight.pos,
                vel: Vec2::new(0.0, 0.0),
                trust: sight.trust,
                delay_known: sight.delay_known,
            },
        );
        let id = *next_id;
        *next_id = next_id.saturating_add(1);
        tracks.push(ReplayTrack {
            id,
            pos: sight.pos,
            vel: Vec2::new(0.0, 0.0),
            error: sight.error,
            last_taken: sight.taken,
            last_steer_taken: sight.taken,
            last_arrived: sight.arrived,
            last_shadow_id: sight.shadow_id,
            steering_camera: sight.delay_known.then(|| sight.camera.clone()),
            has_placed_pos: sight.delay_known,
            per_camera,
            drift_samples: HashMap::new(),
        });
        return;
    };

    let tr = &mut tracks[idx];
    let cam_vel = tr
        .per_camera
        .get(&sight.camera)
        .map_or(Vec2::new(0.0, 0.0), |prev| {
            let dt = sight.taken - prev.taken;
            if (0.02..=1.0).contains(&dt) {
                let inst = Vec2::new(
                    (sight.pos.x - prev.pos.x) / dt,
                    (sight.pos.y - prev.pos.y) / dt,
                );
                if prev.velocity_known {
                    (prev.vel + inst) * 0.5
                } else {
                    inst
                }
            } else {
                prev.vel
            }
        });

    let steer_ok = can_steer_at(tr, sight, cfg);
    if !steer_ok && sight.delay_known && tr.has_placed_pos {
        let dt_pred = (sight.taken - tr.last_steer_taken).clamp(0.0, cfg.carry_on_secs);
        let expected = Vec2::new(tr.pos.x + tr.vel.x * dt_pred, tr.pos.y + tr.vel.y * dt_pred);
        let samples = tr.drift_samples.entry(sight.camera.clone()).or_default();
        samples.push((expected, sight.pos, tr.vel));
        if samples.len() > MAX_DRIFT_HISTORY {
            samples.remove(0);
        }
    }

    let velocity_known = tr.per_camera.get(&sight.camera).is_some_and(|prev| {
        prev.velocity_known || (0.02..=1.0).contains(&(sight.taken - prev.taken))
    });
    tr.per_camera.insert(
        sight.camera.clone(),
        CamObs {
            velocity_known,
            taken: sight.taken,
            arrived: sight.arrived,
            delay: sight.delay_secs(),
            pos: sight.pos,
            vel: cam_vel,
            trust: sight.trust,
            delay_known: sight.delay_known,
        },
    );
    tr.last_taken = tr.last_taken.max(sight.taken);
    tr.last_arrived = tr.last_arrived.max(sight.arrived);
    if sight.shadow_id.is_some() {
        tr.last_shadow_id = sight.shadow_id;
    }
    if steer_ok {
        tr.pos = sight.pos;
        tr.vel = cam_vel;
        tr.error = sight.error;
        tr.last_steer_taken = sight.taken;
        tr.steering_camera = Some(sight.camera.clone());
        tr.has_placed_pos = true;
    }
}

fn find_matching_track(tracks: &[ReplayTrack], sight: &Sight, cfg: &WorldConfig) -> Option<usize> {
    let mut best: Option<(usize, f64)> = None;
    for (i, tr) in tracks.iter().enumerate() {
        if sight.arrived - tr.last_arrived > cfg.history_secs {
            continue;
        }
        // Rule 1: two sights from the same camera at the same moment are always two things.
        if tr
            .per_camera
            .get(&sight.camera)
            .is_some_and(|obs| (sight.taken - obs.taken).abs() < SAME_MOMENT_MIN_SECS)
        {
            continue;
        }
        // Rule 2: both joined to the same shadow means the same person.
        if sight.shadow_id.is_some() && tr.last_shadow_id == sight.shadow_id {
            return Some(i);
        }
        let assoc_horizon = if tr
            .steering_camera
            .as_deref()
            .and_then(|c| tr.per_camera.get(c))
            .is_some_and(|obs| obs.delay - sight.delay_secs() > cfg.steer_lag_max_secs)
        {
            ASSOC_LAG_BRIDGE_SECS
        } else {
            cfg.carry_on_secs
        };
        let dt = (sight.taken - tr.last_steer_taken).clamp(0.0, assoc_horizon);
        let pred = Vec2::new(tr.pos.x + tr.vel.x * dt, tr.pos.y + tr.vel.y * dt);
        let dist = (sight.pos.x - pred.x).hypot(sight.pos.y - pred.y);
        let speed = tr.vel.x.hypot(tr.vel.y);
        let bridging = assoc_horizon > cfg.carry_on_secs;
        let lag_slack = if bridging { (dt * 0.5).min(0.6) } else { 0.0 };
        let radius = cfg.match_radius.max(sight.error + tr.error);
        let limit = radius + speed * sight.spread * 2.0 + lag_slack;
        // Nobody can say yet whether this is the same person: one is counted until the slow
        // camera's pictures reach this moment, and then the replay decides again.
        let gone = (sight.pos.x - tr.pos.x).hypot(sight.pos.y - tr.pos.y);
        let within_reach = bridging && gone <= radius + dt * cfg.bridge_speed;
        // This camera's own last sight of it says more than where another camera's leads: that
        // one may have stopped looking just before somebody turned round.
        let own = tr.per_camera.get(&sight.camera).and_then(|obs| {
            let dt = sight.taken - obs.taken;
            let off = sight.pos.distance(obs.pos + obs.vel * dt);
            let same = (0.0..=cfg.carry_on_secs).contains(&dt) && off <= radius;
            same.then_some(off)
        });
        let steered = (dist <= limit || within_reach).then_some(dist);
        let Some(near) = own.into_iter().chain(steered).reduce(f64::min) else {
            continue;
        };
        if best.is_none_or(|(_, bd)| near < bd) {
            best = Some((i, near));
        }
    }
    best.map(|(i, _)| i)
}

/// Suggests how many seconds to add to a camera's delay when its sights are consistently offset
/// *along* the tracked person's direction of travel.
///
/// Each tuple is `(track_pos, sight_pos, track_vel)`. Returns `None` when there are too few
/// moving samples, when the offset is sideways rather than along the path, or when the median
/// timing offset is below `MIN_DRIFT_OFFSET_SECS`.
#[must_use]
pub fn suggest_delay_offset(samples: &[(Vec2, Vec2, Vec2)]) -> Option<f64> {
    let mut along_dt = Vec::new();
    let mut perp_ratios = 0usize;
    for &(track_pos, sight_pos, vel) in samples {
        let speed2 = vel.x * vel.x + vel.y * vel.y;
        let speed = speed2.sqrt();
        if speed < MIN_DRIFT_SPEED {
            continue;
        }
        let dx = sight_pos.x - track_pos.x;
        let dy = sight_pos.y - track_pos.y;
        let along = (dx * vel.x + dy * vel.y) / speed;
        let perp = (dx * vel.y - dy * vel.x).abs() / speed;
        if perp > along.abs() {
            perp_ratios += 1;
        }
        // Positive (sight - track) along velocity means our assumed delay was too large, so we
        // negate to get the adjustment to add to delay.
        along_dt.push(-along / speed);
    }
    if along_dt.len() < MIN_DRIFT_SAMPLES || perp_ratios * 2 >= along_dt.len() {
        return None;
    }
    along_dt.sort_by(f64::total_cmp);
    let median = along_dt[along_dt.len() / 2];
    if median.abs() < MIN_DRIFT_OFFSET_SECS {
        return None;
    }
    Some(median.clamp(-MAX_DRIFT_ADJUST_SECS, MAX_DRIFT_ADJUST_SECS))
}

#[cfg(test)]
#[path = "vision_clock_tests.rs"]
mod tests;
