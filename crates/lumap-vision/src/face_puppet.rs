//! Face-driven wall puppet rig with six characters (`face-a-character-copies-you`).
//!
//! Reuses [`crate::face_follow::FacePose`] and [`crate::face_follow::HeadTurn`].
//! Privacy invariant: **zero persistence**. None of these types implement `Serialize` or
//! `Deserialize`; expressions live strictly in memory on this computer and are never written to
//! show files, logs, or flight recorders.
//!
//! Safety invariants:
//! - Projects onto a chosen wall or object surface, never onto the person (`projects_on_person() == false`).
//! - Starts asleep with slow breathing; wakes when a face appears; yawns after 8 s and returns
//!   to sleep after 10 s when left alone.
//! - Mouth openness tracks within at most two camera frames (`MOUTH_SMOOTH_ALPHA = 0.85`).
//! - Blackout kills brightness immediately.
//! - Only `Full` and `Room` phone links may trigger the six character tiles and Stop.

use crate::face_follow::{FacePose, HeadTurn, AUTO_STOP_NO_FACE_SECS};
use std::f32::consts::TAU;

/// Total number of built-in puppet characters.
pub const CHARACTER_COUNT: usize = 6;
/// Seconds without a face before the character begins yawning back toward sleep.
pub const YAWN_START_SECS: f32 = 8.0;
/// Seconds without a face before the character falls back asleep.
pub const SLEEP_AFTER_SECS: f32 = AUTO_STOP_NO_FACE_SECS;
/// High smoothing factor ensuring mouth open/shut lands within two frames (`1 - 0.15^2 = 97.75%`).
pub const MOUTH_SMOOTH_ALPHA: f32 = 0.85;
/// Gentle smoothing factor for head turn angles.
pub const TURN_SMOOTH_ALPHA: f32 = 0.45;
/// Smoothing factor for eyebrow raises.
pub const BROW_SMOOTH_ALPHA: f32 = 0.55;
/// Maximum bright-line puppet intensity on a dark wall.
pub const PUPPET_MAX_BRIGHTNESS: f32 = 0.65;
/// Tile row title.
pub const TILE_ROW_TITLE: &str = "Be a character";
/// Card step 1 heading.
pub const STEP_1_PICK_CHAR: &str = "1. Pick a character";
/// Card step 2 heading.
pub const STEP_2_PICK_SURFACE: &str = "2. Pick where it lives";
/// Card step 3 button label.
pub const STEP_3_BE_IT: &str = "3. Be it";
/// Stop button label.
pub const STOP_LABEL: &str = "Stop";
/// Record button label.
pub const RECORD_LABEL: &str = "Record";

/// The six built-in wall puppet characters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum PuppetCharacter {
    /// Soft crescent/full moon face suited to round objects.
    #[default]
    Moon,
    /// Carved grinning pumpkin suited to round objects.
    Pumpkin,
    /// Classic framed portrait painting face.
    Painting,
    /// Wide-browed night owl.
    Owl,
    /// Gentle cloud face with curved lines.
    Cloud,
    /// Friendly tin robot with boxy mouth.
    Robot,
}

impl PuppetCharacter {
    /// All six characters in tile-row order.
    pub const ALL: [Self; CHARACTER_COUNT] = [
        Self::Moon,
        Self::Pumpkin,
        Self::Painting,
        Self::Owl,
        Self::Cloud,
        Self::Robot,
    ];

    /// Plain-English tile label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Moon => "Moon",
            Self::Pumpkin => "Pumpkin",
            Self::Painting => "Painting",
            Self::Owl => "Owl",
            Self::Cloud => "Cloud",
            Self::Robot => "Robot",
        }
    }

    /// True when the character fits best on a round object (lamp, globe, pumpkin).
    #[must_use]
    pub const fn prefers_round_surface(self) -> bool {
        matches!(self, Self::Moon | Self::Pumpkin | Self::Owl)
    }
}

/// Lifecycle state of the wall puppet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PuppetState {
    /// Eyes shut with slow breathing until a face arrives.
    Asleep,
    /// Awake and mirroring the tracked person's face.
    AwakeTracking,
    /// Nobody seen for ~8 s: yawning before returning to sleep.
    Yawning,
    /// Nobody seen, gentle mouth movement keeping time with music.
    MusicIdle,
}

/// Live puppet expression parameters (strictly in-memory, never persisted).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PuppetExpression {
    /// Left eyelid closure (`0.0` open to `1.0` shut).
    pub blink_left: f32,
    /// Right eyelid closure (`0.0` open to `1.0` shut).
    pub blink_right: f32,
    /// Eyebrow height offset (`-1.0` furrowed to `+1.0` raised).
    pub brow_raise: f32,
    /// Mouth openness (`0.0` closed to `1.0` wide open).
    pub mouth_open: f32,
    /// Smile/frown curvature (`-1.0` frown to `+1.0` smile).
    pub mouth_smile: f32,
    /// Head orientation (yaw, pitch, roll in radians).
    pub turn: HeadTurn,
    /// Slow sleeping breath wave (`0.0..=1.0`).
    pub breath_phase: f32,
    /// Drawn line brightness (`0.0` during blackout, up to [`PUPPET_MAX_BRIGHTNESS`]).
    pub brightness: f32,
}

impl Default for PuppetExpression {
    fn default() -> Self {
        Self {
            blink_left: 1.0,
            blink_right: 1.0,
            brow_raise: 0.0,
            mouth_open: 0.0,
            mouth_smile: 0.15,
            turn: HeadTurn::default(),
            breath_phase: 0.0,
            brightness: PUPPET_MAX_BRIGHTNESS * 0.6,
        }
    }
}

/// Per-frame facial measurements derived from a live camera frame (strictly in-memory).
#[derive(Debug, Clone, PartialEq)]
pub struct FaceMeasurements {
    /// Tracked face pose geometry.
    pub pose: FacePose,
    /// Left eye blink amount (`0.0` open to `1.0` shut).
    pub blink_left: f32,
    /// Right eye blink amount (`0.0` open to `1.0` shut).
    pub blink_right: f32,
    /// Mouth openness (`0.0` closed to `1.0` wide open).
    pub mouth_open: f32,
    /// Mouth smile (`-1.0` frown to `+1.0` smile).
    pub mouth_smile: f32,
}

/// Pure-Rust puppet animation rig mapping a live face onto one of the six characters.
#[derive(Debug, Clone, PartialEq)]
pub struct FacePuppetRig {
    character: PuppetCharacter,
    state: PuppetState,
    expr: PuppetExpression,
    lost_secs: f32,
    breath_secs: f32,
}

impl FacePuppetRig {
    /// Creates a new puppet starting asleep with slow breathing.
    #[must_use]
    pub fn new(character: PuppetCharacter) -> Self {
        Self {
            character,
            state: PuppetState::Asleep,
            expr: PuppetExpression::default(),
            lost_secs: SLEEP_AFTER_SECS,
            breath_secs: 0.0,
        }
    }

    /// Switches the active character without resetting idle state.
    pub fn set_character(&mut self, character: PuppetCharacter) {
        self.character = character;
    }

    /// Active character.
    #[must_use]
    pub const fn character(&self) -> PuppetCharacter {
        self.character
    }

    /// Current puppet lifecycle state.
    #[must_use]
    pub const fn state(&self) -> PuppetState {
        self.state
    }

    /// Current live expression.
    #[must_use]
    pub const fn expression(&self) -> &PuppetExpression {
        &self.expr
    }

    /// Always `false`: this character lives on a wall or object surface, never on a person.
    #[must_use]
    pub const fn projects_on_person() -> bool {
        false
    }

    /// Returns `true` only for `full` and `room` phone-remote links.
    #[must_use]
    pub fn allowed_on_phone_role(role: &str) -> bool {
        let r = role.trim().to_ascii_lowercase();
        r == "full" || r == "room"
    }

    /// Advances the puppet rig for one frame.
    pub fn step(
        &mut self,
        measurement: Option<&FaceMeasurements>,
        audio_beat: f32,
        blackout: bool,
        dt_secs: f32,
    ) -> &PuppetExpression {
        let dt = if dt_secs.is_finite() {
            dt_secs.clamp(0.0, 0.5)
        } else {
            0.0
        };
        self.breath_secs += dt;
        self.expr.breath_phase = 0.5 + 0.5 * (self.breath_secs * TAU / 4.0).sin();

        if blackout {
            self.expr.brightness = 0.0;
            return &self.expr;
        }

        if let Some(m) = measurement {
            self.step_tracking(m);
        } else {
            self.step_idle(dt, audio_beat);
        }
        &self.expr
    }

    fn step_tracking(&mut self, m: &FaceMeasurements) {
        self.lost_secs = 0.0;
        self.state = PuppetState::AwakeTracking;
        self.expr.brightness = PUPPET_MAX_BRIGHTNESS;
        self.expr.blink_left = lerp(self.expr.blink_left, unit(m.blink_left), MOUTH_SMOOTH_ALPHA);
        self.expr.blink_right = lerp(
            self.expr.blink_right,
            unit(m.blink_right),
            MOUTH_SMOOTH_ALPHA,
        );
        self.expr.mouth_open = lerp(self.expr.mouth_open, unit(m.mouth_open), MOUTH_SMOOTH_ALPHA);
        self.expr.mouth_smile = lerp(
            self.expr.mouth_smile,
            m.mouth_smile.clamp(-1.0, 1.0),
            MOUTH_SMOOTH_ALPHA,
        );
        let brow_target = estimate_brow_raise(&m.pose);
        self.expr.brow_raise = lerp(self.expr.brow_raise, brow_target, BROW_SMOOTH_ALPHA);
        self.expr.turn = HeadTurn {
            yaw_rad: lerp(
                self.expr.turn.yaw_rad,
                m.pose.turn.yaw_rad,
                TURN_SMOOTH_ALPHA,
            ),
            pitch_rad: lerp(
                self.expr.turn.pitch_rad,
                m.pose.turn.pitch_rad,
                TURN_SMOOTH_ALPHA,
            ),
            roll_rad: lerp(
                self.expr.turn.roll_rad,
                m.pose.turn.roll_rad,
                TURN_SMOOTH_ALPHA,
            ),
        };
    }

    fn step_idle(&mut self, dt: f32, audio_beat: f32) {
        self.lost_secs = (self.lost_secs + dt).min(SLEEP_AFTER_SECS + 1.0);
        let beat = unit(audio_beat);
        if self.lost_secs >= SLEEP_AFTER_SECS {
            if beat > 0.05 {
                self.state = PuppetState::MusicIdle;
                self.expr.mouth_open = lerp(self.expr.mouth_open, beat * 0.45, 0.5);
                self.expr.blink_left = lerp(self.expr.blink_left, 0.85, 0.25);
                self.expr.blink_right = lerp(self.expr.blink_right, 0.85, 0.25);
            } else {
                self.state = PuppetState::Asleep;
                self.expr.blink_left = lerp(self.expr.blink_left, 1.0, 0.25);
                self.expr.blink_right = lerp(self.expr.blink_right, 1.0, 0.25);
                self.expr.mouth_open = lerp(self.expr.mouth_open, 0.0, 0.25);
            }
            self.expr.brightness = PUPPET_MAX_BRIGHTNESS * (0.45 + 0.15 * self.expr.breath_phase);
            self.expr.brow_raise = lerp(self.expr.brow_raise, 0.0, 0.2);
            self.expr.turn = HeadTurn {
                yaw_rad: lerp(self.expr.turn.yaw_rad, 0.0, 0.2),
                pitch_rad: lerp(self.expr.turn.pitch_rad, 0.0, 0.2),
                roll_rad: lerp(self.expr.turn.roll_rad, 0.0, 0.2),
            };
        } else if self.lost_secs >= YAWN_START_SECS {
            self.state = PuppetState::Yawning;
            let k = ((self.lost_secs - YAWN_START_SECS) / (SLEEP_AFTER_SECS - YAWN_START_SECS))
                .clamp(0.0, 1.0);
            self.expr.mouth_open = (k * std::f32::consts::PI).sin() * 0.8;
            self.expr.blink_left = lerp(self.expr.blink_left, 0.9, 0.3);
            self.expr.blink_right = lerp(self.expr.blink_right, 0.9, 0.3);
            self.expr.brightness = PUPPET_MAX_BRIGHTNESS * 0.7;
        }
    }
}

fn estimate_brow_raise(pose: &FacePose) -> f32 {
    let iod = pose.inter_ocular_px();
    let left_gap = pose.left_eye[1] - (pose.left_brow[0][1] + pose.left_brow[1][1]) * 0.5;
    let right_gap = pose.right_eye[1] - (pose.right_brow[0][1] + pose.right_brow[1][1]) * 0.5;
    let mean_ratio = ((left_gap + right_gap) * 0.5) / iod;
    ((mean_ratio - 0.28) * 5.0).clamp(-1.0, 1.0)
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn unit(v: f32) -> f32 {
    if v.is_finite() {
        v.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_measure(mouth_open: f32, brow_y: f32, yaw: f32) -> FaceMeasurements {
        FaceMeasurements {
            pose: FacePose {
                outline: vec![[70.0, 60.0], [130.0, 60.0], [130.0, 140.0], [70.0, 140.0]],
                left_eye: [86.0, 90.0],
                right_eye: [114.0, 90.0],
                left_brow: [[78.0, brow_y], [94.0, brow_y]],
                right_brow: [[106.0, brow_y], [122.0, brow_y]],
                nose_tip: [100.0, 104.0],
                mouth_left: [88.0, 120.0],
                mouth_right: [112.0, 120.0],
                turn: HeadTurn {
                    yaw_rad: yaw,
                    pitch_rad: 0.0,
                    roll_rad: 0.0,
                },
                face_width_px: 60.0,
                confidence: 0.95,
            },
            blink_left: 0.0,
            blink_right: 0.0,
            mouth_open,
            mouth_smile: 0.4,
        }
    }

    #[test]
    fn six_characters_exist_and_only_full_or_room_phones_may_control_them() {
        assert_eq!(PuppetCharacter::ALL.len(), 6);
        assert!(PuppetCharacter::Moon.prefers_round_surface());
        assert!(!PuppetCharacter::Painting.prefers_round_surface());
        assert!(FacePuppetRig::allowed_on_phone_role("full"));
        assert!(FacePuppetRig::allowed_on_phone_role("Room"));
        assert!(!FacePuppetRig::allowed_on_phone_role("guest"));
        assert!(!FacePuppetRig::allowed_on_phone_role("game"));
        assert!(!FacePuppetRig::projects_on_person());
    }

    #[test]
    fn mouth_open_and_shut_track_within_two_frames_and_brows_follow() {
        let mut rig = FacePuppetRig::new(PuppetCharacter::Pumpkin);
        assert_eq!(rig.state(), PuppetState::Asleep);

        let open = sample_measure(1.0, 74.0, 0.35);
        let _ = rig.step(Some(&open), 0.0, false, 0.033);
        let expr2 = rig.step(Some(&open), 0.0, false, 0.033);
        assert_eq!(rig.state(), PuppetState::AwakeTracking);
        assert!(expr2.mouth_open >= 0.95, "mouth_open={}", expr2.mouth_open);
        assert!(expr2.brow_raise > 0.3);
        assert!(expr2.turn.yaw_rad > 0.2);

        let shut = sample_measure(0.0, 82.0, 0.0);
        let _ = rig.step(Some(&shut), 0.0, false, 0.033);
        let expr4 = rig.step(Some(&shut), 0.0, false, 0.033);
        assert!(expr4.mouth_open <= 0.05, "mouth_open={}", expr4.mouth_open);
    }

    #[test]
    fn yawns_at_eight_seconds_sleeps_at_ten_and_bobs_to_music_when_idle() {
        let mut rig = FacePuppetRig::new(PuppetCharacter::Owl);
        let m = sample_measure(0.2, 82.0, 0.0);
        let _ = rig.step(Some(&m), 0.0, false, 0.033);
        for _ in 0..17 {
            let _ = rig.step(None, 0.0, false, 0.5);
        }
        assert_eq!(rig.state(), PuppetState::Yawning);
        assert!(rig.expression().mouth_open > 0.2);

        for _ in 0..5 {
            let _ = rig.step(None, 0.0, false, 0.5);
        }
        assert_eq!(rig.state(), PuppetState::Asleep);

        let music = rig.step(None, 0.8, false, 0.1);
        assert_eq!(rig.state(), PuppetState::MusicIdle);
        assert!(music.mouth_open > 0.1);
    }

    #[test]
    fn blackout_kills_brightness_and_copy_has_no_em_dashes() {
        let mut rig = FacePuppetRig::new(PuppetCharacter::Robot);
        let m = sample_measure(0.5, 80.0, 0.0);
        let blk = rig.step(Some(&m), 0.0, true, 0.033);
        assert!(blk.brightness.abs() < 1e-6);

        for s in [
            TILE_ROW_TITLE,
            STEP_1_PICK_CHAR,
            STEP_2_PICK_SURFACE,
            STEP_3_BE_IT,
            STOP_LABEL,
            RECORD_LABEL,
        ] {
            assert!(!s.contains('\u{2014}'));
        }
    }
}
