//! Pure, shared slow room mood (`energy` and `cheer`), wake stretch, beat nodding, and idle
//! habits for the AI Companion, Mote, and future room creatures.
//!
//! Fed by signals lumap already keeps: [`PresenceState`], the room clock hour, music loudness
//! and beat confidence, being talked to, and being hushed. Outputs drive sway, blink rate,
//! colour warmth, posture, beat nods, and rare idle acts without ever mutating saved show
//! settings.

use super::attention::{
    unit_hash, AttentionInput, AttentionKind, AttentionMode, AttentionOutput, AttentionState,
    AttentionTarget, PieceWatcher,
};
use super::CompanionMood;
use crate::pet::{PetMood, PetPose};
use crate::presence::PresenceState;
use crate::project::Project;
use std::f32::consts::{PI, TAU};

/// Minimum seconds between two idle acts.
pub const IDLE_ACT_MIN_SECS: f64 = 40.0;
/// Maximum seconds between two idle acts.
pub const IDLE_ACT_MAX_SECS: f64 = 90.0;
/// Duration of one idle act (seconds).
pub const IDLE_ACT_DURATION_SECS: f64 = 1.8;
/// Duration of a wake stretch when greeting or spoken to (seconds).
pub const WAKE_STRETCH_SECS: f64 = 1.4;
/// Strict picture-height ceiling for all non-talking vertical motion combined (`< 2%`).
pub const MAX_IDLE_MOTION_PIC_H: f32 = 0.015;

/// Occasional small autonomous habit performed every 40 to 90 s, never twice running.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IdleAct {
    /// Curious glance around the room.
    GlanceAround,
    /// Gentle upward stretch.
    Stretch,
    /// Soft sleepy yawn (more likely late at night or at low energy).
    Yawn,
    /// Small buoyant double-bob when cheer is high.
    HappyBob,
    /// Attentive head tilt as if listening.
    TiltListen,
    /// Deliberate slow double-blink.
    DeepBlink,
}

impl IdleAct {
    /// All six idle acts in canonical order.
    pub const ALL: [Self; 6] = [
        Self::GlanceAround,
        Self::Stretch,
        Self::Yawn,
        Self::HappyBob,
        Self::TiltListen,
        Self::DeepBlink,
    ];
}

/// Inputs sampled from the room each tick to advance [`MoodState`].
#[derive(Debug, Clone, Copy, PartialEq)]
#[allow(clippy::struct_excessive_bools)]
pub struct MoodInput {
    /// Current room presence state from `PresenceFlow`.
    pub presence: PresenceState,
    /// Local wall-clock hour in `0.0..24.0` (`None` if unknown).
    pub hour: Option<f32>,
    /// Current music/room sound envelope (`0.0..=1.0`).
    pub audio_env: f32,
    /// Beat hit pulse (`0.0..=1.0`) from `hear_music`.
    pub beat_hit: f32,
    /// True when the show's listened beat map supplies exact song beats.
    pub known_beat: bool,
    /// True while someone is talking to or conversing with the creature.
    pub talked_to: bool,
    /// True while the creature is currently hushed or quieted.
    pub hushed: bool,
    /// Calm mode (Focus / Wind-Down / Hushed) halves all movement & expression amplitude.
    pub calm: bool,
    /// True while a film/video plays: zeroes movement and restless flicker.
    pub film_playing: bool,
}

impl Default for MoodInput {
    fn default() -> Self {
        Self {
            presence: PresenceState::Active,
            hour: None,
            audio_env: 0.0,
            beat_hit: 0.0,
            known_beat: false,
            talked_to: false,
            hushed: false,
            calm: false,
            film_playing: false,
        }
    }
}

/// Per-frame visual & posture outputs computed by [`MoodState::tick`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MoodOutput {
    /// Slow energy level (`0.0..=1.0`).
    pub energy: f32,
    /// Slow cheer level (`0.0..=1.0`).
    pub cheer: f32,
    /// Gentle sway `[x, y]` in picture-height units (`|y|` strictly `< 0.02`, `0.0` in film).
    pub sway: [f32; 2],
    /// Vertical posture offset in picture-height units (wake stretch / sleep droop / act).
    pub posture_y: f32,
    /// Normalized posture indicator (`-1.0` sleepy droop .. `+1.0` wake stretch).
    pub posture: f32,
    /// Colour warmth adjustment (`-0.25..=1.0`), never persisted to show config.
    pub warmth: f32,
    /// Blink-interval multiplier fed into [`super::attention::BlinkClock`].
    pub blink_scale: f32,
    /// Gentle beat nod (`0.0..=1.0`), active only when [`Self::beat_sure`] is true.
    pub beat_nod: f32,
    /// True only when a steady musical beat is confirmed.
    pub beat_sure: bool,
    /// Wake-stretch progress (`0.0..=1.0`) when waking on Greeting or speech.
    pub wake_stretch: f32,
    /// Currently active idle habit, if any.
    pub idle_act: Option<IdleAct>,
    /// Intensity (`0.0..=1.0`) of [`Self::idle_act`].
    pub idle_act_strength: f32,
    /// True when the room state (`Resting`/`Dark`) suggests sleeping with the room.
    pub sleeping_with_room: bool,
}

impl Default for MoodOutput {
    fn default() -> Self {
        Self {
            energy: 0.55,
            cheer: 0.55,
            sway: [0.0, 0.0],
            posture_y: 0.0,
            posture: 0.0,
            warmth: 0.0,
            blink_scale: 1.0,
            beat_nod: 0.0,
            beat_sure: false,
            wake_stretch: 0.0,
            idle_act: None,
            idle_act_strength: 0.0,
            sleeping_with_room: false,
        }
    }
}

impl MoodOutput {
    /// Total non-talking vertical motion amplitude in picture-height units (guaranteed `< 0.02`).
    #[must_use]
    pub fn total_vertical_motion(&self) -> f32 {
        (self.sway[1] + self.posture_y).abs() + self.beat_nod * 0.004
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
struct BeatConfidence {
    prev_hit: f32,
    armed: bool,
    hits: [f64; 6],
    count: usize,
    next_idx: usize,
    last_hit_at: Option<f64>,
}

impl BeatConfidence {
    fn update(&mut self, now: f64, env: f32, hit: f32, known_beat: bool) -> bool {
        if env < 0.015 {
            if self.last_hit_at.is_some_and(|t| now - t > 2.5) {
                self.count = 0;
                self.armed = true;
            }
            self.prev_hit = hit;
            return false;
        }
        if hit < 0.45 {
            self.armed = true;
        }
        let rising_peak = self.armed && hit >= 0.72 && hit > self.prev_hit + 0.12;
        if rising_peak {
            self.armed = false;
            if self.last_hit_at.is_none_or(|t| now - t >= 0.22) {
                self.hits[self.next_idx] = now;
                self.next_idx = (self.next_idx + 1) % self.hits.len();
                self.count = (self.count + 1).min(self.hits.len());
                self.last_hit_at = Some(now);
            }
        }
        self.prev_hit = hit;
        if known_beat {
            return true;
        }
        if self.last_hit_at.is_none_or(|t| now - t > 2.2) || self.count < 4 {
            return false;
        }
        // Check that the last 3 inter-beat gaps are steady within +-25% of their median.
        let mut ordered = Vec::with_capacity(self.count);
        for i in 0..self.count {
            let idx = (self.next_idx + self.hits.len() - self.count + i) % self.hits.len();
            ordered.push(self.hits[idx]);
        }
        let mut gaps: Vec<f64> = ordered
            .windows(2)
            .map(|w| w[1] - w[0])
            .filter(|&g| (0.24..=1.55).contains(&g))
            .collect();
        if gaps.len() < 3 {
            return false;
        }
        gaps.sort_by(f64::total_cmp);
        let median = gaps[gaps.len() / 2];
        gaps.iter().all(|&g| (g - median).abs() <= median * 0.25)
    }
}

/// Pure, clock-driven slow room mood & habit state shared by wall creatures.
#[derive(Debug, Clone, PartialEq)]
pub struct MoodState {
    /// Slow energy level (`0.0..=1.0`).
    pub energy: f32,
    /// Slow cheer level (`0.0..=1.0`).
    pub cheer: f32,
    last_tick: Option<f64>,
    prev_presence: Option<PresenceState>,
    prev_talked: bool,
    talk_memory_until: f64,
    stretch_until: f64,
    next_idle_act_at: Option<f64>,
    idle_act_end_at: f64,
    active_idle_act: Option<IdleAct>,
    last_idle_act: Option<IdleAct>,
    act_step: u64,
    beat: BeatConfidence,
}

impl Default for MoodState {
    fn default() -> Self {
        Self {
            energy: 0.55,
            cheer: 0.55,
            last_tick: None,
            prev_presence: None,
            prev_talked: false,
            talk_memory_until: -1.0,
            stretch_until: -1.0,
            next_idle_act_at: None,
            idle_act_end_at: -1.0,
            active_idle_act: None,
            last_idle_act: None,
            act_step: 1,
            beat: BeatConfidence::default(),
        }
    }
}

impl MoodState {
    /// Triggers a wake stretch starting at `now` (seconds).
    pub fn trigger_wake_stretch(&mut self, now: f64) {
        if now.is_finite() {
            self.stretch_until = now + WAKE_STRETCH_SECS;
        }
    }

    /// Advances slow mood, wake stretch, beat nodding, and idle habits to `now` (seconds).
    pub fn tick(&mut self, now: f64, input: &MoodInput) -> MoodOutput {
        let now = if now.is_finite() { now.max(0.0) } else { 0.0 };
        let dt = self
            .last_tick
            .map_or(1.0 / 60.0, |prev| (now - prev).clamp(0.0, 1.0));
        self.last_tick = Some(now);

        let greeting_edge = input.presence == PresenceState::Greeting
            && self.prev_presence != Some(PresenceState::Greeting);
        let talked_edge = input.talked_to && !self.prev_talked;
        if input.talked_to {
            self.talk_memory_until = now + 8.0;
        }
        if greeting_edge
            || (talked_edge
                && matches!(
                    self.prev_presence,
                    Some(PresenceState::Resting | PresenceState::Dark)
                ))
        {
            self.trigger_wake_stretch(now);
        }
        self.prev_presence = Some(input.presence);
        self.prev_talked = input.talked_to;

        let (target_e, target_c) = self.target_mood(now, input);
        let tau = if target_e > self.energy { 12.0 } else { 22.0 };
        let alpha = (1.0 - (-dt / tau).exp()) as f32;
        self.energy = (self.energy + (target_e - self.energy) * alpha).clamp(0.0, 1.0);
        self.cheer = (self.cheer + (target_c - self.cheer) * alpha).clamp(0.0, 1.0);

        let beat_sure = self.beat.update(
            now,
            input.audio_env.clamp(0.0, 1.0),
            input.beat_hit.clamp(0.0, 1.0),
            input.known_beat,
        );

        let sleeping_with_room =
            matches!(input.presence, PresenceState::Resting | PresenceState::Dark)
                && !input.talked_to;

        let calm_k = if input.calm { 0.5 } else { 1.0 };
        let wake_stretch = if !input.film_playing && now < self.stretch_until {
            let frac = 1.0 - ((self.stretch_until - now) / WAKE_STRETCH_SECS).clamp(0.0, 1.0);
            (PI * (0.06 + 0.94 * frac as f32)).sin().clamp(0.0, 1.0) * calm_k
        } else {
            0.0
        };

        let (idle_act, idle_act_strength) = self.step_idle_act(now, input, sleeping_with_room);
        let idle_act_strength = idle_act_strength * calm_k;

        let beat_nod = if beat_sure
            && !input.film_playing
            && !input.hushed
            && !sleeping_with_room
            && input.audio_env >= 0.02
        {
            input.beat_hit.clamp(0.0, 1.0) * calm_k
        } else {
            0.0
        };

        let (sway, posture_y, posture) = self.compute_motion(
            now,
            input,
            wake_stretch,
            idle_act,
            idle_act_strength,
            calm_k,
        );

        let warmth = self.compute_warmth(input);
        let blink_scale = (1.35 - self.energy * 0.55) * if input.calm { 1.2 } else { 1.0 };

        MoodOutput {
            energy: self.energy,
            cheer: self.cheer,
            sway,
            posture_y,
            posture,
            warmth,
            blink_scale: blink_scale.clamp(0.75, 1.75),
            beat_nod,
            beat_sure,
            wake_stretch,
            idle_act,
            idle_act_strength,
            sleeping_with_room,
        }
    }

    /// Suggested Companion mood derived from current slow `(energy, cheer)` when idle.
    #[must_use]
    pub fn suggested_companion_mood(&self) -> CompanionMood {
        if self.energy < 0.24 {
            CompanionMood::Sleepy
        } else if self.cheer >= 0.72 && self.energy >= 0.55 {
            CompanionMood::Happy
        } else {
            CompanionMood::Neutral
        }
    }

    /// Suggested Mote [`PetMood`] derived from current slow `(energy, cheer)` so Mote can respond
    /// organically to the room.
    #[must_use]
    pub fn suggested_pet_mood(&self) -> PetMood {
        if self.energy < 0.24 {
            PetMood::Sleepy
        } else if self.energy >= 0.68 && self.cheer >= 0.65 {
            PetMood::Playful
        } else if self.cheer >= 0.50 && self.energy >= 0.45 {
            PetMood::Curious
        } else {
            PetMood::Calm
        }
    }

    /// Suggested Mote [`PetPose`] for the `room` last given to [`Self::tick`]. A Mote that
    /// `walks` goes on walking while somebody is here. It greets whoever comes in, and never
    /// falls asleep on them; hushed, it does neither.
    #[must_use]
    pub fn suggested_pet_pose(&self, walks: bool, room: &MoodInput) -> PetPose {
        let company = !room.hushed
            && matches!(
                room.presence,
                PresenceState::Active | PresenceState::Greeting
            );
        if company && self.stretch_until > self.last_tick.unwrap_or(0.0) {
            PetPose::Greet
        } else if self.energy < 0.22 && !company {
            PetPose::Sleep
        } else if walks && (company || self.energy >= 0.40) {
            PetPose::Walk
        } else if self.energy < 0.40 {
            PetPose::Sit
        } else {
            PetPose::Idle
        }
    }

    fn target_mood(&self, now: f64, input: &MoodInput) -> (f32, f32) {
        let (hour_e, hour_c) = hour_baseline(input.hour);
        let (pres_e, pres_c) = match input.presence {
            PresenceState::Active => (0.08, 0.06),
            PresenceState::Greeting => (0.22, 0.16),
            PresenceState::Resting => (-0.22, -0.05),
            PresenceState::Dark => (-0.36, -0.10),
        };
        let music_env = if input.audio_env.is_finite() {
            input.audio_env.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let music_e = music_env * 0.22;
        let music_c = music_env * 0.18;
        let talked = if now <= self.talk_memory_until {
            1.0
        } else {
            0.0
        };
        let talk_e = talked * 0.18;
        let talk_c = talked * 0.18;
        let hush_e = if input.hushed { -0.22 } else { 0.0 };
        let hush_c = if input.hushed { -0.12 } else { 0.0 };

        let mut e = (hour_e + pres_e + music_e + talk_e + hush_e).clamp(0.08, 0.96);
        let mut c = (hour_c + pres_c + music_c + talk_c + hush_c).clamp(0.15, 0.96);
        if input.calm {
            e = 0.45 + (e - 0.45) * 0.5;
            c = 0.50 + (c - 0.50) * 0.5;
        }
        (e, c)
    }

    fn step_idle_act(
        &mut self,
        now: f64,
        input: &MoodInput,
        sleeping_with_room: bool,
    ) -> (Option<IdleAct>, f32) {
        if input.film_playing || input.talked_to || input.hushed || sleeping_with_room {
            self.active_idle_act = None;
            return (None, 0.0);
        }
        if self.next_idle_act_at.is_none() {
            self.next_idle_act_at = Some(now + self.pick_idle_gap(input.calm));
        }
        if let Some(act) = self.active_idle_act {
            if now < self.idle_act_end_at {
                let frac =
                    1.0 - ((self.idle_act_end_at - now) / IDLE_ACT_DURATION_SECS).clamp(0.0, 1.0);
                let strength = (PI * frac as f32).sin().clamp(0.0, 1.0);
                return (Some(act), strength);
            }
            self.active_idle_act = None;
            self.next_idle_act_at = Some(now + self.pick_idle_gap(input.calm));
        }
        if self.next_idle_act_at.is_some_and(|t| now >= t) {
            let act = self.pick_idle_act(input.hour);
            self.last_idle_act = Some(act);
            self.active_idle_act = Some(act);
            self.idle_act_end_at = now + IDLE_ACT_DURATION_SECS;
            return (Some(act), 0.01);
        }
        (None, 0.0)
    }

    fn pick_idle_gap(&mut self, calm: bool) -> f64 {
        self.act_step = self.act_step.wrapping_add(1);
        let u = f64::from(unit_hash(self.act_step.wrapping_mul(19)));
        let gap = IDLE_ACT_MIN_SECS + (IDLE_ACT_MAX_SECS - IDLE_ACT_MIN_SECS) * u;
        if calm {
            // Still inside 40..90 s, biased toward the calmer upper half.
            (IDLE_ACT_MIN_SECS * 1.45 + (IDLE_ACT_MAX_SECS - IDLE_ACT_MIN_SECS * 1.45) * u)
                .clamp(IDLE_ACT_MIN_SECS, IDLE_ACT_MAX_SECS)
        } else {
            gap.clamp(IDLE_ACT_MIN_SECS, IDLE_ACT_MAX_SECS)
        }
    }

    fn pick_idle_act(&mut self, hour: Option<f32>) -> IdleAct {
        self.act_step = self.act_step.wrapping_add(1);
        let is_late = hour.is_some_and(|h| !(6.0..21.5).contains(&h.rem_euclid(24.0)));
        let mut candidates: Vec<IdleAct> = IdleAct::ALL
            .into_iter()
            .filter(|a| Some(*a) != self.last_idle_act)
            .collect();
        if self.energy > 0.52 && !is_late && candidates.len() > 2 {
            candidates.retain(|a| *a != IdleAct::Yawn);
        }
        if self.cheer < 0.42 && candidates.len() > 2 {
            candidates.retain(|a| *a != IdleAct::HappyBob);
        }
        let idx =
            (unit_hash(self.act_step.wrapping_mul(43)) * candidates.len() as f32).floor() as usize;
        candidates[idx.min(candidates.len().saturating_sub(1))]
    }

    fn compute_motion(
        &self,
        now: f64,
        input: &MoodInput,
        wake_stretch: f32,
        idle_act: Option<IdleAct>,
        act_strength: f32,
        calm_k: f32,
    ) -> ([f32; 2], f32, f32) {
        if input.film_playing && !input.talked_to {
            return ([0.0, 0.0], 0.0, 0.0);
        }
        let t = now as f32;
        let speed = 0.75 + self.energy * 0.85;
        let sway_amp_x = (0.0025 + self.cheer * 0.0035) * calm_k;
        let sway_amp_y = (0.0025 + self.energy * 0.0040) * calm_k;
        let sx = (t * 0.55 * speed).sin() * sway_amp_x;
        let sy = (t * 0.90 * speed).sin() * sway_amp_y;

        let act_y = match idle_act {
            Some(IdleAct::Stretch) => -0.0045 * act_strength,
            Some(IdleAct::Yawn) => 0.0030 * act_strength,
            Some(IdleAct::HappyBob) => -(t * TAU * 1.4).sin().abs() * 0.004 * act_strength,
            _ => 0.0,
        };
        let stretch_y = -0.0055 * wake_stretch;
        let base_posture_y = (0.45 - self.energy) * 0.003 * calm_k;
        let raw_py = base_posture_y + stretch_y + act_y;

        // Guarantee total non-talking vertical motion stays strictly < 2% picture height.
        let total_y = (sy + raw_py).clamp(-MAX_IDLE_MOTION_PIC_H, MAX_IDLE_MOTION_PIC_H);
        let bounded_py = total_y - sy;
        let posture = ((self.energy - 0.45) * 0.7 + wake_stretch * 0.8
            - if matches!(idle_act, Some(IdleAct::Yawn)) {
                act_strength * 0.5
            } else {
                0.0
            })
        .clamp(-1.0, 1.0);
        ([sx, sy], bounded_py, posture)
    }

    fn compute_warmth(&self, input: &MoodInput) -> f32 {
        let late_warmth = input.hour.map_or(0.0, |h| {
            let h = h.rem_euclid(24.0);
            if (6.5..19.5).contains(&h) {
                0.0
            } else {
                0.35
            }
        });
        let w = (self.cheer - 0.5) * 0.8 + late_warmth - if input.hushed { 0.15 } else { 0.0 };
        (w * if input.calm { 0.5 } else { 1.0 }).clamp(-0.25, 1.0)
    }
}

/// Inputs for [`CreatureLife::tick`] combining room mood, attention, and project piece watching.
#[derive(Debug, Clone, Copy, PartialEq)]
#[allow(clippy::struct_excessive_bools)]
pub struct CreatureLifeInput {
    /// Creature's normalised `[x, y]` position on the projector.
    pub self_pos: [f32; 2],
    /// Current conversational/sleep posture mode.
    pub mode: AttentionMode,
    /// Room presence state.
    pub presence: PresenceState,
    /// Local clock hour (`0.0..24.0`).
    pub hour: Option<f32>,
    /// Audio envelope (`0.0..=1.0`).
    pub audio_env: f32,
    /// Audio beat hit (`0.0..=1.0`).
    pub beat_hit: f32,
    /// True when the show's beatmap provides known beats.
    pub known_beat: bool,
    /// True while speaking or actively conversing.
    pub talked_to: bool,
    /// True while hushed or quieted.
    pub hushed: bool,
    /// Calm mode halves all movement and expression amplitude.
    pub calm: bool,
    /// Film playback zeroes idle motion and restless flicker.
    pub film_playing: bool,
    /// Active speaker `[x, y]` when known.
    pub speaker_pos: Option<[f32; 2]>,
    /// Active hand/spot `[x, y]` when known.
    pub hand_pos: Option<[f32; 2]>,
    /// Active game ball/paddle `[x, y]` when a game runs.
    pub game_ball: Option<[f32; 2]>,
    /// Camera-tracked person `[x, y]` when visible.
    pub person_pos: Option<[f32; 2]>,
    /// Own speech/card center `[x, y]` when words are displayed.
    pub own_words_pos: Option<[f32; 2]>,
}

/// Combined pure attention, slow mood, and piece-change watcher reusable by Companion, Mote, and
/// future room creatures.
#[derive(Debug, Clone, Default)]
pub struct CreatureLife {
    /// Gaze, saccade, uneven-blink, and startle-jolt engine.
    pub attention: AttentionState,
    /// Slow energy/cheer mood, wake stretch, beat nod, and idle act engine.
    pub mood: MoodState,
    /// Watches ambient pieces and wall pins for changes.
    pub watcher: PieceWatcher,
}

impl CreatureLife {
    /// Advances mood, piece watching, and attention together for one frame at `now` (seconds).
    pub fn tick(
        &mut self,
        now: f64,
        project: &Project,
        out_id: Option<&str>,
        input: &CreatureLifeInput,
    ) -> (MoodOutput, AttentionOutput) {
        let changed = self.watcher.watch(project, out_id, now);
        let mood_out = self.mood.tick(
            now,
            &MoodInput {
                presence: input.presence,
                hour: input.hour,
                audio_env: input.audio_env,
                beat_hit: input.beat_hit,
                known_beat: input.known_beat,
                talked_to: input.talked_to,
                hushed: input.hushed,
                calm: input.calm,
                film_playing: input.film_playing,
            },
        );
        let mut targets = Vec::with_capacity(6);
        if input.talked_to {
            if let Some(sp) = input.speaker_pos {
                targets.push(AttentionTarget::new(1, AttentionKind::Speaker, sp, 0.8));
            }
        }
        if let Some(hp) = input.hand_pos {
            targets.push(AttentionTarget::new(2, AttentionKind::Hand, hp, 0.8));
        }
        if let Some(cp) = changed {
            targets.push(cp);
        }
        if let Some(gp) = input.game_ball {
            targets.push(AttentionTarget::new(3, AttentionKind::GameBall, gp, 0.6));
        }
        if let Some(pp) = input.person_pos {
            targets.push(AttentionTarget::new(4, AttentionKind::RoomPerson, pp, 0.5));
        }
        if let Some(wp) = input.own_words_pos {
            targets.push(AttentionTarget::new(5, AttentionKind::OwnWords, wp, 0.3));
        }
        let att_out = self.attention.tick(
            now,
            &AttentionInput {
                self_pos: input.self_pos,
                mode: input.mode,
                calm: input.calm,
                film_playing: input.film_playing,
                talking: input.talked_to,
                sound_level: input.audio_env,
                blink_scale: mood_out.blink_scale,
                targets: &targets,
            },
        );
        (mood_out, att_out)
    }
}

/// True when an active unpaused [`crate::project::SourceKind::Video`] film is playing on the
/// wall (`out_id` filters to one projector when `Some`).
#[must_use]
pub fn project_film_playing(
    project: &Project,
    out_id: Option<&str>,
    is_show: bool,
    is_ambient: bool,
    show_paused: bool,
) -> bool {
    let is_video = |src_id: &str| {
        project.source(src_id).is_some_and(|src| {
            matches!(
                &src.kind,
                crate::project::SourceKind::Video { playback, .. }
                    if !playback.paused && playback.speed > 0.0
            )
        })
    };
    if is_show && !show_paused {
        return project.surfaces.iter().any(|s| {
            s.visible
                && s.opacity > 0.01
                && out_id.is_none_or(|id| s.output == id)
                && is_video(&s.source)
        });
    }
    if is_ambient {
        return project.ambient.pieces.iter().any(|p| {
            p.visible
                && p.opacity > 0.01
                && out_id
                    .is_none_or(|id| project.surface(&p.surface).is_some_and(|s| s.output == id))
                && is_video(&p.source)
        });
    }
    false
}

fn hour_baseline(hour: Option<f32>) -> (f32, f32) {
    let Some(h) = hour.filter(|h| h.is_finite()).map(|h| h.rem_euclid(24.0)) else {
        return (0.55, 0.55);
    };
    let e = if (7.0..11.0).contains(&h) {
        0.58 + ((h - 7.0) / 4.0) * 0.12
    } else if (11.0..18.0).contains(&h) {
        0.66
    } else if (18.0..22.5).contains(&h) {
        0.62 - ((h - 18.0) / 4.5) * 0.34
    } else {
        0.20
    };
    let c = if (8.0..20.0).contains(&h) {
        0.58
    } else if (20.0..23.0).contains(&h) {
        0.52
    } else {
        0.44
    };
    (e, c)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;

    #[test]
    fn slow_mood_tracks_room_evening_wakes_with_stretch_and_stays_under_two_percent() {
        let mut mood = MoodState::default();
        // Evening -> night winds energy down slowly.
        let mut out = MoodOutput::default();
        for step in 0..120 {
            let t = f64::from(step) * 0.5;
            out = mood.tick(
                t,
                &MoodInput {
                    presence: PresenceState::Resting,
                    hour: Some(23.5),
                    ..Default::default()
                },
            );
            assert!(out.total_vertical_motion() < 0.02);
        }
        assert!(out.energy < 0.32, "late resting energy should dip: {out:?}");
        assert!(out.sleeping_with_room);

        // Greeting wakes with a stretch.
        let greet = mood.tick(
            60.5,
            &MoodInput {
                presence: PresenceState::Greeting,
                hour: Some(23.5),
                ..Default::default()
            },
        );
        assert!(
            greet.wake_stretch > 0.1,
            "greeting must trigger wake stretch"
        );
        assert!(greet.total_vertical_motion() < 0.02);

        // Calm halves movement.
        let active = mood.tick(
            70.0,
            &MoodInput {
                presence: PresenceState::Active,
                hour: Some(14.0),
                ..Default::default()
            },
        );
        let calm = mood.tick(
            70.0,
            &MoodInput {
                presence: PresenceState::Active,
                hour: Some(14.0),
                calm: true,
                ..Default::default()
            },
        );
        assert!(calm.sway[0].abs() <= active.sway[0].abs() * 0.55 + 1e-6);
        assert!(calm.sway[1].abs() <= active.sway[1].abs() * 0.55 + 1e-6);
    }

    #[test]
    fn mote_sleeps_in_an_empty_room_and_wakes_for_whoever_comes_in() {
        let mut mood = MoodState::default();
        let empty = MoodInput {
            presence: PresenceState::Dark,
            hour: Some(23.5),
            ..Default::default()
        };
        for t in 0..120 {
            mood.tick(f64::from(t), &empty);
        }
        for walks in [false, true] {
            assert_eq!(mood.suggested_pet_pose(walks, &empty), PetPose::Sleep);
        }
        assert_eq!(mood.suggested_pet_mood(), PetMood::Sleepy);

        let company = MoodInput {
            presence: PresenceState::Greeting,
            ..empty
        };
        mood.tick(120.0, &company);
        assert_eq!(mood.suggested_pet_pose(false, &company), PetPose::Greet);
        let hushed = MoodInput {
            hushed: true,
            ..company
        };
        assert_eq!(mood.suggested_pet_pose(false, &hushed), PetPose::Sleep);

        // Still drowsy when the stretch is over, but it does not drop off again.
        mood.tick(121.0, &company);
        mood.tick(122.0, &company);
        assert!(mood.energy < 0.22, "{}", mood.energy);
        assert_eq!(mood.suggested_pet_pose(false, &company), PetPose::Sit);
        assert_eq!(mood.suggested_pet_pose(true, &company), PetPose::Walk);
    }

    #[test]
    fn nods_on_beat_only_when_beat_is_sure_and_idle_acts_never_repeat() {
        let mut mood = MoodState::default();
        // Irregular pulses -> beat is NOT sure -> no beat nod.
        for (i, t) in [0.2, 0.9, 1.3, 2.5, 2.9].into_iter().enumerate() {
            let out = mood.tick(
                t,
                &MoodInput {
                    audio_env: 0.7,
                    beat_hit: if i % 2 == 0 { 0.9 } else { 0.1 },
                    ..Default::default()
                },
            );
            assert!(!out.beat_sure);
            assert_eq!(out.beat_nod, 0.0);
        }

        // Steady 120 BPM (0.5 s) -> beat becomes sure -> nods on the beat.
        let mut steady = MoodState::default();
        let mut saw_sure_nod = false;
        for step in 0..80 {
            let t = f64::from(step) * 0.1;
            let phase = (t % 0.5) / 0.5;
            let hit = if phase < 0.12 { 0.95 } else { 0.15 };
            let out = steady.tick(
                t,
                &MoodInput {
                    audio_env: 0.65,
                    beat_hit: hit,
                    ..Default::default()
                },
            );
            if out.beat_sure && out.beat_nod > 0.5 {
                saw_sure_nod = true;
            }
        }
        assert!(saw_sure_nod, "steady beat must confirm and nod on the beat");

        // Idle acts happen every 40..90 s and never repeat the same act twice running.
        let mut act_mood = MoodState::default();
        let mut seen_acts = Vec::new();
        let mut prev_act = None;
        for step in 0..1000 {
            let t = f64::from(step) * 0.5;
            let out = act_mood.tick(t, &MoodInput::default());
            if out.idle_act != prev_act {
                if let Some(a) = out.idle_act {
                    seen_acts.push(a);
                }
                prev_act = out.idle_act;
            }
        }
        assert!(
            seen_acts.len() >= 4,
            "expected several idle acts over 500 s"
        );
        for w in seen_acts.windows(2) {
            assert_ne!(
                w[0], w[1],
                "idle act must never repeat twice running: {seen_acts:?}"
            );
        }
    }
}
