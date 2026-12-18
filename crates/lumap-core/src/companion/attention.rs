//! Pure, shared gaze, saccade, uneven-blink, and startle-jolt engine for wall creatures.
//!
//! Scores competing room and wall targets, holds each lock for 1 to 6 s without ever staring at
//! one spot longer than 4 s, jumps eyes quickly and rests between jumps, looks **out into the
//! room** when nobody is visible on camera, and paces blinks unevenly. Kept free of I/O and
//! clocks so the AI Companion, Mote, and future room creatures can all share it.

/// Minimum target lock hold duration (seconds).
pub const MIN_HOLD_SECS: f64 = 1.0;
/// Maximum target lock hold duration (seconds).
pub const MAX_HOLD_SECS: f64 = 6.0;
/// Strict upper bound on staring at a single point without an eye shift (seconds).
pub const MAX_STARE_SECS: f64 = 4.0;
/// Maximum time a newly changed piece stays urgent enough to capture attention (< 0.5 s latency).
pub const SACCADE_SECS: f64 = 0.14;
/// Minimum vertical sound jump (`0..=1`) that triggers a startle jolt.
const JOLT_DELTA_MIN: f32 = 0.30;
/// Minimum absolute loudness (`0..=1`) required for a startle jolt.
const JOLT_LEVEL_MIN: f32 = 0.45;

/// Category of something competing for a creature's attention.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AttentionKind {
    /// Person actively speaking or addressing the creature.
    Speaker,
    /// Tracked hand, pinch, or pointing ray in the camera view.
    Hand,
    /// Ambient piece or wall pin that just appeared or changed.
    ChangedPiece,
    /// Moving ball or focal point in an active room game.
    GameBall,
    /// Person seen in the room via camera motion or presence.
    RoomPerson,
    /// The creature's own speech bubble or card on the wall.
    OwnWords,
    /// Out into the room toward viewers sitting beside the wall when camera sees nobody.
    OutInRoom,
    /// Far-away corner or quiet spot across the room for occasional resting glances.
    FarAway,
}

impl AttentionKind {
    /// Base salience priority (`0.0..=1.0`).
    #[must_use]
    pub const fn base_weight(self) -> f32 {
        match self {
            Self::Speaker => 1.00,
            Self::Hand => 0.90,
            Self::ChangedPiece => 0.85,
            Self::GameBall => 0.75,
            Self::RoomPerson => 0.65,
            Self::OwnWords => 0.50,
            Self::OutInRoom => 0.25,
            Self::FarAway => 0.15,
        }
    }

    /// Default hold duration in `[1.0, 6.0]` seconds modulated by unit jitter `u in 0..=1`.
    #[must_use]
    pub fn default_hold_secs(self, u: f32) -> f64 {
        let u = f64::from(u.clamp(0.0, 1.0));
        let (lo, hi) = match self {
            Self::Speaker => (2.5, 5.0),
            Self::Hand => (1.5, 3.8),
            Self::ChangedPiece => (2.0, 4.5),
            Self::GameBall => (1.0, 2.2),
            Self::RoomPerson => (2.2, 5.2),
            Self::OwnWords => (1.5, 3.2),
            Self::OutInRoom => (2.5, 5.8),
            Self::FarAway => (1.8, 4.0),
        };
        (lo + (hi - lo) * u).clamp(MIN_HOLD_SECS, MAX_HOLD_SECS)
    }

    /// True when this target is an active human or sudden novelty that may break a calm lock early.
    #[must_use]
    pub const fn breaks_idle_lock(self) -> bool {
        matches!(self, Self::Speaker | Self::Hand | Self::ChangedPiece)
    }
}

/// One candidate target offered to [`AttentionState::tick`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AttentionTarget {
    /// Stable identifier (e.g. hashed piece id, `1` for hand) so novelty is recognised.
    pub id: u64,
    /// Kind of target.
    pub kind: AttentionKind,
    /// Normalised projector coordinates (`0..=1`).
    pub pos: [f32; 2],
    /// Extra salience boost (`0.0..=1.0`, e.g. recentness or motion).
    pub salience: f32,
    /// Optional explicit hold override (clamped to `1.0..=6.0` s).
    pub hold_secs: Option<f32>,
}

impl AttentionTarget {
    /// Convenience constructor with default hold duration.
    #[must_use]
    pub const fn new(id: u64, kind: AttentionKind, pos: [f32; 2], salience: f32) -> Self {
        Self {
            id,
            kind,
            pos,
            salience,
            hold_secs: None,
        }
    }
}

/// High-level conversational / wake posture shaping gaze behaviour.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AttentionMode {
    /// Normal awake room awareness.
    #[default]
    Normal,
    /// Actively listening to a speaker: eyes stay near the person.
    Listening,
    /// Thinking before replying: eyes glance gently up and away.
    Thinking,
    /// Asleep: eyes closed, gaze relaxed, no saccades.
    Sleeping,
}

/// Inputs passed to [`AttentionState::tick`] each frame.
#[derive(Debug, Clone, PartialEq)]
#[allow(clippy::struct_excessive_bools)]
pub struct AttentionInput<'a> {
    /// Creature's own normalised `[x, y]` position on the projector (`0..=1`).
    pub self_pos: [f32; 2],
    /// Current conversational/sleep mode.
    pub mode: AttentionMode,
    /// Calm mode halves gaze wander, saccade speed, and jolt amplitude.
    pub calm: bool,
    /// True while a film/video plays: freezes idle saccades and blinks for zero flicker.
    pub film_playing: bool,
    /// True while actively speaking or replying to someone.
    pub talking: bool,
    /// Current room sound loudness (`0.0..=1.0`).
    pub sound_level: f32,
    /// Blink interval multiplier from mood (`~0.8` brisk .. `~1.6` drowsy).
    pub blink_scale: f32,
    /// Candidate wall/room targets visible right now.
    pub targets: &'a [AttentionTarget],
}

impl Default for AttentionInput<'_> {
    fn default() -> Self {
        Self {
            self_pos: [0.5, 0.45],
            mode: AttentionMode::Normal,
            calm: false,
            film_playing: false,
            talking: false,
            sound_level: 0.0,
            blink_scale: 1.0,
            targets: &[],
        }
    }
}

/// Per-frame gaze, blink, and jolt outputs produced by [`AttentionState::tick`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AttentionOutput {
    /// Eye/pupil gaze direction (`-1.0..=1.0` per axis).
    pub look_dir: [f32; 2],
    /// True during a blink or while sleeping.
    pub blinking: bool,
    /// Eye openness (`0.0` shut .. `1.0` open).
    pub eye_open: f32,
    /// What kind of target is currently locked.
    pub focusing_on: AttentionKind,
    /// True when looking out into the room toward viewers because nobody is visible on camera.
    pub looking_into_room: bool,
    /// Instantaneous startle jolt (`0.0..=1.0`) from a sudden loud sound.
    pub jolt: f32,
}

impl Default for AttentionOutput {
    fn default() -> Self {
        Self {
            look_dir: [0.0, 0.16],
            blinking: false,
            eye_open: 1.0,
            focusing_on: AttentionKind::OutInRoom,
            looking_into_room: true,
            jolt: 0.0,
        }
    }
}

/// Deterministic uneven blink clock shared by wall creatures.
#[derive(Debug, Clone, PartialEq)]
pub struct BlinkClock {
    next_blink_at: Option<f64>,
    blink_end_at: f64,
    prev_gap: f64,
    step: u64,
}

impl Default for BlinkClock {
    fn default() -> Self {
        Self {
            next_blink_at: None,
            blink_end_at: -1.0,
            prev_gap: 0.0,
            step: 1,
        }
    }
}

impl BlinkClock {
    /// Advances the uneven blink clock to `now` (seconds) and returns `(blinking, eye_open)`.
    pub fn tick(&mut self, now: f64, scale: f32, sleeping: bool, film_paused: bool) -> (bool, f32) {
        if sleeping {
            return (true, 0.0);
        }
        if film_paused {
            return (false, 1.0);
        }
        let scale = f64::from(if scale.is_finite() {
            scale.clamp(0.65, 2.0)
        } else {
            1.0
        });
        let next = if let Some(t) = self.next_blink_at {
            t
        } else {
            let first = now + self.pick_gap(scale);
            self.next_blink_at = Some(first);
            first
        };
        if now >= next && now < self.blink_end_at {
            return (true, 0.0);
        }
        if now >= next && self.blink_end_at < next {
            let dur = 0.13 + f64::from(unit_hash(self.step.wrapping_add(7))) * 0.07;
            self.blink_end_at = now + dur * scale.clamp(0.9, 1.35);
            return (true, 0.0);
        }
        if now >= self.blink_end_at && self.blink_end_at >= next {
            let gap = self.pick_gap(scale);
            self.next_blink_at = Some(now + gap);
        }
        (false, 1.0)
    }

    fn pick_gap(&mut self, scale: f64) -> f64 {
        self.step = self.step.wrapping_add(1);
        let r = f64::from(unit_hash(self.step));
        // Occasional natural double-blink (~14% chance), otherwise uneven 2.2..=6.4 s.
        let raw = if unit_hash(self.step.wrapping_mul(31)) < 0.14 && self.prev_gap > 1.2 {
            0.34 + 0.16 * r
        } else {
            (2.2 + 4.2 * r) * scale
        };
        let adjusted = if (raw - self.prev_gap).abs() < 0.35 && raw > 1.0 {
            raw + if r > 0.5 { 0.55 } else { -0.45 }
        } else {
            raw
        }
        .clamp(0.30, 9.0);
        self.prev_gap = adjusted;
        adjusted
    }
}

/// Pure, clock-driven attention state machine for any room creature.
#[derive(Debug, Clone, PartialEq)]
pub struct AttentionState {
    locked_kind: AttentionKind,
    locked_id: u64,
    locked_pos: [f32; 2],
    locked_since: f64,
    locked_until: f64,
    gaze: [f32; 2],
    gaze_goal: [f32; 2],
    fixation_since: f64,
    fixation_max: f64,
    saccade_until: f64,
    last_tick: Option<f64>,
    rng_step: u64,
    prev_sound: f32,
    jolt: f32,
    blink: BlinkClock,
}

impl Default for AttentionState {
    fn default() -> Self {
        Self {
            locked_kind: AttentionKind::OutInRoom,
            locked_id: 0,
            locked_pos: [0.5, 0.5],
            locked_since: 0.0,
            locked_until: 3.0,
            gaze: [0.0, 0.16],
            gaze_goal: [0.0, 0.16],
            fixation_since: 0.0,
            fixation_max: 2.8,
            saccade_until: 0.0,
            last_tick: None,
            rng_step: 1,
            prev_sound: 0.0,
            jolt: 0.0,
            blink: BlinkClock::default(),
        }
    }
}

impl AttentionState {
    /// Advances attention, target lock, saccade/rest, uneven blinks, and sound jolt to `now` (seconds).
    pub fn tick(&mut self, now: f64, input: &AttentionInput<'_>) -> AttentionOutput {
        let now = if now.is_finite() { now.max(0.0) } else { 0.0 };
        let dt = self
            .last_tick
            .map_or(1.0 / 60.0, |prev| (now - prev).clamp(0.0, 0.25));
        self.last_tick = Some(now);

        let sleeping = input.mode == AttentionMode::Sleeping;
        let film_idle = input.film_playing && !input.talking;
        self.update_jolt(
            dt as f32,
            input.sound_level,
            input.calm,
            sleeping || film_idle,
        );
        let (blinking, eye_open) = self.blink.tick(
            now,
            input.blink_scale * if input.calm { 1.25 } else { 1.0 },
            sleeping,
            film_idle,
        );

        if sleeping {
            self.gaze_goal = [0.0, 0.24];
            self.step_gaze(dt, now, true);
            return AttentionOutput {
                look_dir: self.gaze,
                blinking: true,
                eye_open: 0.0,
                focusing_on: AttentionKind::OutInRoom,
                looking_into_room: true,
                jolt: 0.0,
            };
        }

        if film_idle {
            self.gaze_goal = [0.0, 0.12];
            self.step_gaze(dt, now, true);
            return AttentionOutput {
                look_dir: self.gaze,
                blinking,
                eye_open,
                focusing_on: AttentionKind::OutInRoom,
                looking_into_room: true,
                jolt: 0.0,
            };
        }

        self.update_lock(now, input);
        self.update_gaze_goal(now, input);
        self.step_gaze(dt, now, input.calm);

        AttentionOutput {
            look_dir: self.gaze,
            blinking,
            eye_open,
            focusing_on: self.locked_kind,
            looking_into_room: self.locked_kind == AttentionKind::OutInRoom,
            jolt: self.jolt,
        }
    }

    fn update_jolt(&mut self, dt: f32, sound_level: f32, calm: bool, suppress: bool) {
        let lvl = if sound_level.is_finite() {
            sound_level.clamp(0.0, 1.0)
        } else {
            0.0
        };
        if suppress {
            self.jolt = 0.0;
        } else if lvl >= JOLT_LEVEL_MIN && (lvl - self.prev_sound) >= JOLT_DELTA_MIN {
            self.jolt = if calm { 0.5 } else { 1.0 };
        } else {
            self.jolt = (self.jolt - dt * 2.6).max(0.0);
        }
        self.prev_sound = lvl;
    }

    fn update_lock(&mut self, now: f64, input: &AttentionInput<'_>) {
        let best = self.pick_best_target(input);
        let cur_live = input
            .targets
            .iter()
            .find(|t| t.kind == self.locked_kind && t.id == self.locked_id);
        if let Some(t) = cur_live {
            self.locked_pos = clamp_pos(t.pos);
        }

        let hold_expired = now >= self.locked_until;
        let min_elapsed = (now - self.locked_since) >= MIN_HOLD_SECS;
        let cur_score = cur_live.map_or(self.locked_kind.base_weight() * 0.5, score_target);
        let best_score = score_target(&best);
        let urgent_new = best.kind.breaks_idle_lock()
            && (best.kind != self.locked_kind || best.id != self.locked_id)
            && (best_score > cur_score + 0.04
                || !matches!(self.locked_kind, AttentionKind::Speaker));
        let cur_gone_and_min_passed = cur_live.is_none()
            && !matches!(
                self.locked_kind,
                AttentionKind::OutInRoom | AttentionKind::FarAway
            )
            && min_elapsed;

        if urgent_new || hold_expired || cur_gone_and_min_passed {
            let switched = best.kind != self.locked_kind || best.id != self.locked_id;
            self.locked_kind = best.kind;
            self.locked_id = best.id;
            self.locked_pos = clamp_pos(best.pos);
            self.locked_since = now;
            let jitter = self.next_unit();
            let hold = best
                .hold_secs
                .map_or_else(|| best.kind.default_hold_secs(jitter), f64::from)
                .clamp(MIN_HOLD_SECS, MAX_HOLD_SECS);
            self.locked_until = now + hold;
            if switched {
                self.trigger_saccade(now, input.calm);
            }
        }
    }

    fn pick_best_target(&mut self, input: &AttentionInput<'_>) -> AttentionTarget {
        if let Some(best) = input
            .targets
            .iter()
            .max_by(|a, b| score_target(a).total_cmp(&score_target(b)))
        {
            return *best;
        }
        // Nobody is visible on camera: look out into the room (with occasional far-away rest).
        let u = unit_hash(self.rng_step.wrapping_add(13));
        if u < 0.22 {
            let far_x = if input.self_pos[0] > 0.5 { 0.14 } else { 0.86 };
            AttentionTarget::new(101, AttentionKind::FarAway, [far_x, 0.30], 0.0)
        } else {
            AttentionTarget::new(100, AttentionKind::OutInRoom, input.self_pos, 0.0)
        }
    }

    fn update_gaze_goal(&mut self, now: f64, input: &AttentionInput<'_>) {
        let stare_expired = (now - self.fixation_since) >= self.fixation_max;
        if stare_expired {
            self.trigger_saccade(now, input.calm);
        }
        let scale = if input.calm { 0.5 } else { 1.0 };
        let jx = (unit_hash(self.rng_step.wrapping_mul(17)) - 0.5) * 0.22 * scale;
        let jy = (unit_hash(self.rng_step.wrapping_mul(29)) - 0.5) * 0.14 * scale;

        self.gaze_goal = match input.mode {
            AttentionMode::Thinking => {
                let side = if unit_hash(self.rng_step.wrapping_mul(5)) > 0.5 {
                    0.55
                } else {
                    -0.55
                };
                [(side * scale + jx * 0.3).clamp(-1.0, 1.0), -0.75]
            }
            AttentionMode::Listening => {
                let base = wall_look(input.self_pos, self.locked_pos);
                [
                    (base[0] + jx * 0.45).clamp(-1.0, 1.0),
                    (base[1] + jy * 0.45).clamp(-1.0, 1.0),
                ]
            }
            AttentionMode::Normal => {
                if self.locked_kind == AttentionKind::OutInRoom {
                    // Camera faces the wall while people sit beside it: look out into the room.
                    let pan = (unit_hash(self.rng_step.wrapping_mul(11)) - 0.5) * 0.72 * scale;
                    [pan.clamp(-0.6, 0.6), (0.18 + jy * 0.4).clamp(0.06, 0.34)]
                } else {
                    let base = wall_look(input.self_pos, self.locked_pos);
                    [
                        (base[0] + jx * 0.5).clamp(-1.0, 1.0),
                        (base[1] + jy * 0.5).clamp(-1.0, 1.0),
                    ]
                }
            }
            AttentionMode::Sleeping => [0.0, 0.24],
        };
    }

    fn trigger_saccade(&mut self, now: f64, calm: bool) {
        self.rng_step = self.rng_step.wrapping_add(1);
        let u = f64::from(unit_hash(self.rng_step));
        self.fixation_since = now;
        // Strictly < 4.0 s so eyes never stare fixedly beyond MAX_STARE_SECS.
        self.fixation_max = if calm { 2.6 + 1.2 * u } else { 2.0 + 1.7 * u }.min(3.85);
        self.saccade_until = now + SACCADE_SECS;
    }

    fn step_gaze(&mut self, dt: f64, now: f64, calm: bool) {
        let rate = if now < self.saccade_until {
            if calm {
                14.0
            } else {
                24.0
            }
        } else {
            // Eyes rest steadily between jumps, easing gently only if target slides.
            let dist = (self.gaze_goal[0] - self.gaze[0]).hypot(self.gaze_goal[1] - self.gaze[1]);
            if dist > 0.04 {
                if calm {
                    3.0
                } else {
                    6.0
                }
            } else {
                0.0
            }
        };
        if rate > 0.0 {
            let alpha = (1.0 - (-rate * dt).exp()) as f32;
            self.gaze[0] += (self.gaze_goal[0] - self.gaze[0]) * alpha;
            self.gaze[1] += (self.gaze_goal[1] - self.gaze[1]) * alpha;
        }
    }

    fn next_unit(&mut self) -> f32 {
        self.rng_step = self.rng_step.wrapping_add(1);
        unit_hash(self.rng_step)
    }
}

fn score_target(t: &AttentionTarget) -> f32 {
    let sal = if t.salience.is_finite() {
        t.salience.clamp(0.0, 1.0)
    } else {
        0.0
    };
    t.kind.base_weight() + sal * 0.14
}

fn clamp_pos(p: [f32; 2]) -> [f32; 2] {
    let clean = |v: f32| {
        if v.is_finite() {
            v.clamp(0.0, 1.0)
        } else {
            0.5
        }
    };
    [clean(p[0]), clean(p[1])]
}

fn wall_look(from: [f32; 2], to: [f32; 2]) -> [f32; 2] {
    [
        ((to[0] - from[0]) * 4.0).clamp(-1.0, 1.0),
        ((to[1] - from[1]) * 4.0).clamp(-1.0, 1.0),
    ]
}

fn surface_bounds_norm(surface: &crate::project::Surface) -> [f32; 4] {
    let pts = surface.warp.points();
    if pts.is_empty() {
        return [0.0, 0.0, 1.0, 1.0];
    }
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for p in pts {
        x0 = x0.min(p.x as f32);
        y0 = y0.min(p.y as f32);
        x1 = x1.max(p.x as f32);
        y1 = y1.max(p.y as f32);
    }
    [
        x0.clamp(0.0, 1.0),
        y0.clamp(0.0, 1.0),
        (x1 - x0).clamp(0.02, 1.0),
        (y1 - y0).clamp(0.02, 1.0),
    ]
}

/// Watches ambient pieces and spatial memory pins in a [`crate::project::Project`] and yields a
/// high-priority [`AttentionTarget`] (`ChangedPiece`) whenever one appears or changes.
#[derive(Debug, Clone, Default)]
pub struct PieceWatcher {
    seeded: bool,
    hashes: std::collections::HashMap<String, u64>,
    recent: Option<(u64, [f32; 2], f64)>,
}

impl PieceWatcher {
    /// Inspects `project` at `now` (seconds) on `out_id`, returning an active `ChangedPiece`
    /// target for 4.5 s after any piece or pin is added or modified.
    pub fn watch(
        &mut self,
        project: &crate::project::Project,
        out_id: Option<&str>,
        now: f64,
    ) -> Option<AttentionTarget> {
        use std::hash::{Hash, Hasher};
        let mut snaps = Vec::new();
        for p in &project.ambient.pieces {
            if let Some(id) = out_id {
                if project.surface(&p.surface).is_some_and(|s| s.output != id) {
                    continue;
                }
            }
            let sr = project
                .surface(&p.surface)
                .map_or([0.0, 0.0, 1.0, 1.0], surface_bounds_norm);
            let [zx, zy, zw, zh] = p.zone.map_or([0.0, 0.0, 1.0, 1.0], |z| {
                [z.x as f32, z.y as f32, z.w as f32, z.h as f32]
            });
            let center = [
                sr[0] + (zx + zw * 0.5) * sr[2],
                sr[1] + (zy + zh * 0.5) * sr[3],
            ];
            let mut h = std::collections::hash_map::DefaultHasher::new();
            (
                p.id.as_str(),
                p.surface.as_str(),
                p.visible,
                p.source.as_str(),
            )
                .hash(&mut h);
            if let Some(z) = p.zone {
                for v in [z.x, z.y, z.w, z.h] {
                    v.to_bits().hash(&mut h);
                }
            }
            if let Some(src) = project.source(&p.source) {
                src.kind.label().hash(&mut h);
            }
            snaps.push((p.id.clone(), h.finish(), center, p.visible));
        }
        for pin in &project.memory_pins.pins {
            if pin.dismissed {
                continue;
            }
            let sr = project
                .surface(&pin.surface_id)
                .map_or([0.0, 0.0, 1.0, 1.0], surface_bounds_norm);
            let center = [sr[0] + pin.anchor[0] * sr[2], sr[1] + pin.anchor[1] * sr[3]];
            let mut h = std::collections::hash_map::DefaultHasher::new();
            (pin.id.as_str(), pin.surface_id.as_str(), pin.text.as_str()).hash(&mut h);
            (pin.anchor[0].to_bits(), pin.anchor[1].to_bits()).hash(&mut h);
            snaps.push((format!("pin:{}", pin.id), h.finish(), center, true));
        }
        if self.seeded {
            for (k, h, center, vis) in snaps {
                if self.hashes.get(&k) != Some(&h) && vis {
                    let mut idh = std::collections::hash_map::DefaultHasher::new();
                    k.hash(&mut idh);
                    self.recent = Some((idh.finish(), center, now + 4.5));
                }
                self.hashes.insert(k, h);
            }
        } else {
            self.seeded = true;
            for (k, h, _, _) in snaps {
                self.hashes.insert(k, h);
            }
        }
        if self.recent.is_some_and(|(_, _, exp)| now >= exp) {
            self.recent = None;
        }
        self.recent
            .map(|(id, pos, _)| AttentionTarget::new(id, AttentionKind::ChangedPiece, pos, 0.9))
    }
}

pub(super) fn unit_hash(n: u64) -> f32 {
    let mut x = n
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        .wrapping_add(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^= x >> 31;
    ((x >> 40) as f32) / 16_777_215.0
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;

    #[test]
    fn looks_out_into_room_when_nobody_is_visible_and_never_stares_past_4s() {
        let mut att = AttentionState::default();
        let mut gazes = Vec::new();
        for step in 0..100 {
            let t = f64::from(step) * 0.2;
            let out = att.tick(t, &AttentionInput::default());
            if step == 0 || step % 20 == 0 {
                gazes.push(out.look_dir);
            }
            assert!(
                out.focusing_on == AttentionKind::OutInRoom
                    || out.focusing_on == AttentionKind::FarAway
            );
        }
        // Gaze must shift across a 20 s idle window rather than staring at one fixed spot > 4 s.
        assert!(
            gazes
                .windows(2)
                .any(|w| (w[0][0] - w[1][0]).abs() > 0.02 || (w[0][1] - w[1][1]).abs() > 0.02),
            "expected gaze shifts out into the room: {gazes:?}"
        );
    }

    #[test]
    fn blink_gaps_vary_unevenly_and_film_stops_flicker() {
        let mut att = AttentionState::default();
        let mut blink_starts = Vec::new();
        let mut was_blinking = false;
        for step in 0..1200 {
            let t = f64::from(step) * 0.05;
            let out = att.tick(t, &AttentionInput::default());
            if out.blinking && !was_blinking {
                blink_starts.push(t);
            }
            was_blinking = out.blinking;
        }
        assert!(
            blink_starts.len() >= 6,
            "expected several blinks: {blink_starts:?}"
        );
        let gaps: Vec<f64> = blink_starts.windows(2).map(|w| w[1] - w[0]).collect();
        let min_gap = gaps.iter().copied().fold(f64::INFINITY, f64::min);
        let max_gap = gaps.iter().copied().fold(0.0_f64, f64::max);
        assert!(
            max_gap - min_gap > 0.5,
            "blink gaps must vary unevenly instead of fixed 4.3 s: {gaps:?}"
        );

        let film_in = AttentionInput {
            film_playing: true,
            ..Default::default()
        };
        let mut settled = att.tick(60.0, &film_in);
        for step in 1..60 {
            let out = att.tick(60.0 + f64::from(step) * 0.1, &film_in);
            assert!(!out.blinking, "no blink flicker during film");
            assert_eq!(out.jolt, 0.0, "no sound jolt during film");
            settled = out;
        }
        assert_eq!(settled.jolt, 0.0);
    }

    #[test]
    fn changed_piece_captures_gaze_within_half_second_and_loud_sound_jolts() {
        let mut att = AttentionState::default();
        let base = AttentionInput {
            self_pos: [0.5, 0.5],
            ..Default::default()
        };
        let _ = att.tick(0.0, &base);
        let _ = att.tick(0.5, &base);

        let piece = AttentionTarget::new(42, AttentionKind::ChangedPiece, [0.9, 0.2], 0.9);
        let targets = [piece];
        let with_piece = AttentionInput {
            self_pos: [0.5, 0.5],
            targets: &targets,
            sound_level: 0.85,
            ..Default::default()
        };
        let mut turned = false;
        let mut jolted = false;
        for step in 1..=10 {
            let t = 0.5 + f64::from(step) * 0.04; // 0.04 .. 0.40 s (< 0.5 s)
            let out = att.tick(t, &with_piece);
            if out.jolt > 0.4 {
                jolted = true;
            }
            if out.focusing_on == AttentionKind::ChangedPiece && out.look_dir[0] > 0.5 {
                turned = true;
            }
        }
        assert!(turned, "must turn to look at changed piece within 0.5 s");
        assert!(jolted, "sudden loud sound must produce a brief jolt");
    }

    #[test]
    fn thinking_goes_up_and_away_and_listening_stays_near_speaker() {
        let mut att = AttentionState::default();
        let speaker = [AttentionTarget::new(
            7,
            AttentionKind::Speaker,
            [0.2, 0.5],
            0.5,
        )];
        let listen_in = AttentionInput {
            self_pos: [0.5, 0.5],
            mode: AttentionMode::Listening,
            targets: &speaker,
            ..Default::default()
        };
        let mut out = AttentionOutput::default();
        for s in 0..15 {
            out = att.tick(f64::from(s) * 0.05, &listen_in);
        }
        assert!(
            out.look_dir[0] < -0.5,
            "listening looks near speaker: {out:?}"
        );

        let think_in = AttentionInput {
            self_pos: [0.5, 0.5],
            mode: AttentionMode::Thinking,
            ..Default::default()
        };
        for s in 0..15 {
            out = att.tick(1.0 + f64::from(s) * 0.05, &think_in);
        }
        assert!(
            out.look_dir[1] < -0.4,
            "thinking eyes go up and away: {out:?}"
        );
    }
}
