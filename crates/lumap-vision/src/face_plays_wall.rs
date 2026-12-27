//! Face-as-a-controller mapping onto wall physics and room effects (`face-plays-the-wall`).
//!
//! Reuses [`crate::face_follow::FacePose`], [`crate::face_follow::EyePatchPair`], and timing
//! constants without duplicating tracking geometry.
//!
//! Privacy invariant: **zero persistence**. None of these types implement `Serialize` or
//! `Deserialize`; face signals stay strictly in memory on this computer.
//!
//! Safety invariants:
//! - Eye patches are **always on** whenever a face pose is present (no disable switch exists).
//! - Each sign must hold continuously for [`SIGN_HOLD_SECS`] (`1/3 s`) so normal talking and
//!   eating do not false-fire (target `< 2 %` false fires).
//! - Burst strength is filtered by a `<= 3 Hz` flash guard (`MAX_FLASH_STEPS_PER_SEC`).
//! - Blackout (`B`) kills all emissions, warmth, and wind immediately.
//! - Lost faces fade out smoothly over [`LOST_FADE_SECS`] and auto-stop after
//!   [`AUTO_STOP_NO_FACE_SECS`].

use crate::face_follow::{
    EyePatchPair, FacePose, AUTO_STOP_NO_FACE_SECS, LOST_FADE_SECS, MAX_FLASH_STEPS_PER_SEC,
    SHARP_STEP_THRESHOLD,
};

/// Continuous hold duration (seconds) before a facial sign fires (`1/3 s`, avoids speech noise).
pub const SIGN_HOLD_SECS: f32 = 1.0 / 3.0;
/// Threshold for mouth openness (`0.0..=1.0`).
pub const MOUTH_OPEN_THRESHOLD: f32 = 0.55;
/// Threshold for eyebrow raise (`0.0..=1.0`).
pub const BROWS_RAISED_THRESHOLD: f32 = 0.50;
/// Threshold for smiling (`0.0..=1.0`).
pub const SMILE_THRESHOLD: f32 = 0.50;
/// Threshold for head turn magnitude (radians, ~14 degrees).
pub const HEAD_TURN_THRESHOLD_RAD: f32 = 0.25;
/// Card heading matching the Library switch.
pub const CARD_TITLE: &str = "My face plays it";
/// Try-it button label.
pub const TRY_IT_LABEL: &str = "Try it";

/// One of the four facial signs driving a sentence-with-gap rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FaceGesture {
    /// Opening the mouth wide (sustained `>= 1/3 s`).
    MouthOpen,
    /// Raising eyebrows (sustained `>= 1/3 s`).
    BrowsRaised,
    /// Smiling warmly (sustained `>= 1/3 s`).
    Smile,
    /// Turning the head left or right (sustained `>= 1/3 s`).
    HeadTurn,
}

impl FaceGesture {
    /// All four gestures in card order.
    pub const ALL: [Self; 4] = [
        Self::MouthOpen,
        Self::BrowsRaised,
        Self::Smile,
        Self::HeadTurn,
    ];

    /// Accessible name and row prefix for the sentence-with-gap UI.
    #[must_use]
    pub const fn prompt(self) -> &'static str {
        match self {
            Self::MouthOpen => "When I open my mouth",
            Self::BrowsRaised => "When I raise my brows",
            Self::Smile => "When I smile",
            Self::HeadTurn => "When I turn my head",
        }
    }

    /// Short plain-English status word lit in the Try-it view.
    #[must_use]
    pub const fn active_word(self) -> &'static str {
        match self {
            Self::MouthOpen => "Mouth open",
            Self::BrowsRaised => "Brows raised",
            Self::Smile => "Smiling",
            Self::HeadTurn => "Head turn",
        }
    }
}

/// Wall effect triggered by a sustained [`FaceGesture`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WallEffectAction {
    /// Pours fire outward on the wall from the mouth position.
    BreatheFire,
    /// Releases bubbles outward on the wall from the mouth position.
    BlowBubbles,
    /// Sends a soft beam of light outward on the wall.
    LightBeam,
    /// Drops stars gently from the top of the wall.
    DropStars,
    /// Warms the whole wall's colour smoothly.
    WarmRoom,
    /// Pushes room-effect particles like wind in the head-turn direction.
    PushWind,
    /// Does nothing for this row.
    Nothing,
}

impl WallEffectAction {
    /// Plain-English menu label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::BreatheFire => "breathe fire",
            Self::BlowBubbles => "blow bubbles",
            Self::LightBeam => "shine a beam",
            Self::DropStars => "stars fall",
            Self::WarmRoom => "warm the room",
            Self::PushWind => "push with wind",
            Self::Nothing => "do nothing",
        }
    }
}

/// One sentence-with-gap rule tying a facial sign to a wall effect.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FaceRule {
    /// Triggering gesture.
    pub gesture: FaceGesture,
    /// Wall action fired while the gesture is held.
    pub action: WallEffectAction,
}

impl FaceRule {
    /// Default four-row mapping matching the card's initial presets.
    #[must_use]
    pub const fn defaults() -> [Self; 4] {
        [
            Self {
                gesture: FaceGesture::MouthOpen,
                action: WallEffectAction::BreatheFire,
            },
            Self {
                gesture: FaceGesture::BrowsRaised,
                action: WallEffectAction::DropStars,
            },
            Self {
                gesture: FaceGesture::Smile,
                action: WallEffectAction::WarmRoom,
            },
            Self {
                gesture: FaceGesture::HeadTurn,
                action: WallEffectAction::PushWind,
            },
        ]
    }
}

/// Live in-memory face input for one frame (never persisted).
#[derive(Debug, Clone, PartialEq)]
pub struct FaceSignal {
    /// Tracked face geometry (also used to build mandatory eye patches).
    pub pose: FacePose,
    /// Mouth openness (`0.0..=1.0`).
    pub mouth_open: f32,
    /// Eyebrow raise (`0.0..=1.0`).
    pub brows_raised: f32,
    /// Smile amount (`0.0..=1.0`).
    pub smile: f32,
    /// Blink closure (`0.0..=1.0`).
    pub blink: f32,
}

/// One wall-effect burst emitted strictly behind or around the person.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WallEmission {
    /// Effect to trigger.
    pub action: WallEffectAction,
    /// Starting wall coordinate `[x, y]`.
    pub origin: [f32; 2],
    /// Unit outward direction `[dx, dy]`.
    pub direction: [f32; 2],
    /// Filtered strength in `[0.0, 1.0]`.
    pub strength: f32,
}

/// Complete per-frame wall-play output returned by [`FacePlaysWall::step`].
#[derive(Debug, Clone, PartialEq)]
pub struct FaceWallOutput {
    /// True while enabled and not auto-stopped.
    pub active: bool,
    /// Always-on eye patches whenever a face pose is present (no switch to disable).
    pub eye_patches: Option<EyePatchPair>,
    /// Active wall emissions for this frame.
    pub emissions: Vec<WallEmission>,
    /// Gentle whole-wall warmth shift (`0.0..=1.0`).
    pub warmth_shift: f32,
    /// Room-effect wind vector `[wx, wy]` driven by head turns.
    pub wind: [f32; 2],
    /// Plain-English sign labels lit in the Try-it view.
    pub active_labels: Vec<&'static str>,
    /// Flash-guarded overall intensity (`0.0..=1.0`).
    pub overall_strength: f32,
}

/// Pure-Rust rule engine with `1/3 s` debounce, `<= 3 Hz` flash guard, fade-out, and auto-stop.
#[derive(Debug, Clone)]
pub struct FacePlaysWall {
    enabled: bool,
    rules: Vec<FaceRule>,
    hold_secs: [f32; 4],
    lost_secs: f32,
    fade: f32,
    warmth: f32,
    last_strength: f32,
    bright_step_times: Vec<f64>,
}

impl Default for FacePlaysWall {
    fn default() -> Self {
        Self::new(FaceRule::defaults().to_vec())
    }
}

impl FacePlaysWall {
    /// Creates a new face-plays-wall engine with the supplied rules (disabled until turned on).
    #[must_use]
    pub fn new(rules: Vec<FaceRule>) -> Self {
        Self {
            enabled: false,
            rules,
            hold_secs: [0.0; 4],
            lost_secs: 0.0,
            fade: 0.0,
            warmth: 0.0,
            last_strength: 0.0,
            bright_step_times: Vec::new(),
        }
    }

    /// Switches **"My face plays it"** on or off.
    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
        if !enabled {
            self.reset_transients();
        }
    }

    /// Stops immediately (Esc / pill Stop).
    pub fn stop(&mut self) {
        self.enabled = false;
        self.reset_transients();
    }

    fn reset_transients(&mut self) {
        self.hold_secs = [0.0; 4];
        self.lost_secs = 0.0;
        self.fade = 0.0;
        self.warmth = 0.0;
        self.last_strength = 0.0;
    }

    fn flash_guard(&mut self, target: f32, now_secs: f64) -> f32 {
        if now_secs.is_finite() {
            self.bright_step_times
                .retain(|&t| now_secs >= t && now_secs - t < 1.0);
        }
        let clean = unit(target);
        let diff = clean - self.last_strength;
        if diff <= 0.0 {
            if -diff >= SHARP_STEP_THRESHOLD && now_secs.is_finite() {
                self.bright_step_times.push(now_secs);
            }
            self.last_strength = clean;
            return clean;
        }
        if diff >= SHARP_STEP_THRESHOLD && self.bright_step_times.len() >= MAX_FLASH_STEPS_PER_SEC {
            return self.last_strength;
        }
        if diff >= SHARP_STEP_THRESHOLD && now_secs.is_finite() {
            self.bright_step_times.push(now_secs);
        }
        self.last_strength = clean;
        clean
    }

    fn update_holds(&mut self, sig: &FaceSignal, dt: f32) -> [bool; 4] {
        let raw = [
            unit(sig.mouth_open) >= MOUTH_OPEN_THRESHOLD,
            unit(sig.brows_raised) >= BROWS_RAISED_THRESHOLD,
            unit(sig.smile) >= SMILE_THRESHOLD,
            sig.pose.turn.yaw_rad.abs() >= HEAD_TURN_THRESHOLD_RAD,
        ];
        let mut fired = [false; 4];
        for i in 0..4 {
            if raw[i] {
                self.hold_secs[i] = (self.hold_secs[i] + dt).min(10.0);
                fired[i] = self.hold_secs[i] >= SIGN_HOLD_SECS;
            } else {
                self.hold_secs[i] = 0.0;
            }
        }
        fired
    }

    fn build_rule_emissions(
        &self,
        sig: &FaceSignal,
        fired: [bool; 4],
    ) -> (Vec<WallEmission>, Vec<&'static str>, f32, [f32; 2], bool) {
        let mouth_center = [
            (sig.pose.mouth_left[0] + sig.pose.mouth_right[0]) * 0.5,
            (sig.pose.mouth_left[1] + sig.pose.mouth_right[1]) * 0.5,
        ];
        let mut emissions = Vec::new();
        let mut active_labels = Vec::new();
        let mut warmth_target = 0.0_f32;
        let mut wind = [0.0_f32, 0.0_f32];
        let mut any_burst = false;
        for (i, &g) in FaceGesture::ALL.iter().enumerate() {
            if !fired[i] {
                continue;
            }
            active_labels.push(g.active_word());
            for rule in &self.rules {
                if rule.gesture != g || rule.action == WallEffectAction::Nothing {
                    continue;
                }
                match rule.action {
                    WallEffectAction::WarmRoom => warmth_target = unit(sig.smile),
                    WallEffectAction::PushWind => {
                        wind = [sig.pose.turn.yaw_rad.clamp(-1.0, 1.0), 0.0];
                    }
                    WallEffectAction::DropStars => {
                        any_burst = true;
                        emissions.push(WallEmission {
                            action: rule.action,
                            origin: [sig.pose.nose_tip[0], 0.0],
                            direction: [0.0, 1.0],
                            strength: unit(sig.brows_raised),
                        });
                    }
                    other => {
                        any_burst = true;
                        let dir_x = if sig.pose.turn.yaw_rad.abs() > 0.1 {
                            sig.pose.turn.yaw_rad.signum()
                        } else {
                            1.0
                        };
                        emissions.push(WallEmission {
                            action: other,
                            origin: mouth_center,
                            direction: [dir_x, -0.15],
                            strength: unit(sig.mouth_open),
                        });
                    }
                }
            }
        }
        (emissions, active_labels, warmth_target, wind, any_burst)
    }

    /// Evaluates one frame of face input into flash-safe wall emissions.
    pub fn step(
        &mut self,
        signal: Option<&FaceSignal>,
        blackout: bool,
        now_secs: f64,
        dt_secs: f32,
    ) -> FaceWallOutput {
        if blackout || !self.enabled {
            if blackout {
                self.last_strength = 0.0;
            }
            let patches = signal.map(|s| EyePatchPair::for_face(&s.pose, 0.0));
            return FaceWallOutput {
                active: self.enabled && !blackout,
                eye_patches: patches,
                emissions: Vec::new(),
                warmth_shift: 0.0,
                wind: [0.0, 0.0],
                active_labels: Vec::new(),
                overall_strength: 0.0,
            };
        }
        let dt = if dt_secs.is_finite() {
            dt_secs.clamp(0.0, 0.5)
        } else {
            0.0
        };
        let Some(sig) = signal else {
            return self.step_lost(dt, now_secs);
        };
        self.lost_secs = 0.0;
        self.fade = 1.0;
        let fired = self.update_holds(sig, dt);
        let patches = EyePatchPair::for_face(&sig.pose, 0.0);
        let (mut emissions, active_labels, warmth_target, wind, any_burst) =
            self.build_rule_emissions(sig, fired);
        self.warmth += (warmth_target - self.warmth) * (dt * 2.0).clamp(0.0, 1.0);
        let overall_strength = self.flash_guard(if any_burst { self.fade } else { 0.0 }, now_secs);
        for em in &mut emissions {
            em.strength = (em.strength * overall_strength).clamp(0.0, 1.0);
        }
        FaceWallOutput {
            active: true,
            eye_patches: Some(patches),
            emissions,
            warmth_shift: self.warmth * self.fade,
            wind,
            active_labels,
            overall_strength,
        }
    }

    fn step_lost(&mut self, dt: f32, now_secs: f64) -> FaceWallOutput {
        self.hold_secs = [0.0; 4];
        self.lost_secs += dt;
        if self.lost_secs >= AUTO_STOP_NO_FACE_SECS {
            self.stop();
            return FaceWallOutput {
                active: false,
                eye_patches: None,
                emissions: Vec::new(),
                warmth_shift: 0.0,
                wind: [0.0, 0.0],
                active_labels: Vec::new(),
                overall_strength: 0.0,
            };
        }
        self.fade = (1.0 - self.lost_secs / LOST_FADE_SECS).clamp(0.0, 1.0);
        let overall_strength = self.flash_guard(self.fade * self.last_strength, now_secs);
        FaceWallOutput {
            active: true,
            eye_patches: None,
            emissions: Vec::new(),
            warmth_shift: self.warmth * self.fade,
            wind: [0.0, 0.0],
            active_labels: Vec::new(),
            overall_strength,
        }
    }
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
    use crate::face_follow::HeadTurn;

    fn signal(mouth_open: f32, brows_raised: f32, smile: f32, yaw: f32) -> FaceSignal {
        FaceSignal {
            pose: FacePose {
                outline: vec![[70.0, 60.0], [130.0, 60.0], [130.0, 140.0], [70.0, 140.0]],
                left_eye: [86.0, 90.0],
                right_eye: [114.0, 90.0],
                left_brow: [[78.0, 80.0], [94.0, 80.0]],
                right_brow: [[106.0, 80.0], [122.0, 80.0]],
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
            mouth_open,
            brows_raised,
            smile,
            blink: 0.0,
        }
    }

    #[test]
    fn brief_talking_and_eating_do_not_false_fire_before_third_of_second() {
        let mut engine = FacePlaysWall::default();
        engine.set_enabled(true);
        let talk = signal(0.85, 0.0, 0.0, 0.0);
        let shut = signal(0.0, 0.0, 0.0, 0.0);
        let mut fires = 0usize;
        let frames = 100usize;
        for i in 0..frames {
            // Chewing/talking spikes last 0.15 s (< 0.333 s) then close.
            let s = if i % 6 < 3 { &talk } else { &shut };
            let out = engine.step(
                Some(s),
                false,
                f64::from(u16::try_from(i).unwrap_or(0)) * 0.05,
                0.05,
            );
            if !out.emissions.is_empty() {
                fires += 1;
            }
        }
        let false_fire_rate = f64::from(u16::try_from(fires).unwrap_or(0))
            / f64::from(u16::try_from(frames).unwrap_or(1));
        assert!(false_fire_rate < 0.02, "false fire rate {false_fire_rate}");
    }

    #[test]
    fn sustained_signs_drive_fire_stars_warmth_wind_and_keep_eye_patches_on() {
        let mut engine = FacePlaysWall::default();
        engine.set_enabled(true);
        let sig = signal(0.9, 0.85, 0.8, 0.45);
        for i in 0..8 {
            let out = engine.step(Some(&sig), false, f64::from(i) * 0.05, 0.05);
            let Some(patches) = out.eye_patches else {
                panic!("eye patches must always exist whenever face pose is present");
            };
            assert!(patches.light_multiplier(sig.pose.left_eye).abs() < 1e-6);
            assert!(patches.light_multiplier(sig.pose.right_eye).abs() < 1e-6);
        }
        let fired = engine.step(Some(&sig), false, 0.45, 0.05);
        assert!(fired.active_labels.contains(&"Mouth open"));
        assert!(fired.active_labels.contains(&"Brows raised"));
        assert!(fired.active_labels.contains(&"Smiling"));
        assert!(fired.active_labels.contains(&"Head turn"));
        assert!(fired
            .emissions
            .iter()
            .any(|e| e.action == WallEffectAction::BreatheFire));
        assert!(fired
            .emissions
            .iter()
            .any(|e| e.action == WallEffectAction::DropStars));
        assert!(fired.warmth_shift > 0.0);
        assert!(fired.wind[0] > 0.0);
    }

    #[test]
    fn blackout_kills_output_and_lost_face_auto_stops_after_ten_seconds() {
        let mut engine = FacePlaysWall::default();
        engine.set_enabled(true);
        let sig = signal(0.9, 0.0, 0.0, 0.0);
        let blk = engine.step(Some(&sig), true, 0.5, 0.05);
        assert!(blk.emissions.is_empty());
        assert!(blk.overall_strength.abs() < 1e-6);
        assert!(blk.eye_patches.is_some());

        for i in 0..22 {
            let _ = engine.step(None, false, 1.0 + f64::from(i) * 0.5, 0.5);
        }
        let after = engine.step(None, false, 12.5, 0.5);
        assert!(!after.active);
    }

    #[test]
    fn flash_guard_caps_three_hz_and_copy_has_no_em_dashes() {
        let mut engine = FacePlaysWall::default();
        assert!((engine.flash_guard(1.0, 0.0) - 1.0).abs() < 1e-6);
        assert!((engine.flash_guard(0.0, 0.1) - 0.0).abs() < 1e-6);
        assert!((engine.flash_guard(1.0, 0.2) - 1.0).abs() < 1e-6);
        assert!((engine.flash_guard(0.0, 0.3) - 0.0).abs() < 1e-6);
        assert!((engine.flash_guard(1.0, 0.4) - 0.0).abs() < 1e-6);
        for g in FaceGesture::ALL {
            assert!(!g.prompt().contains('\u{2014}'));
            assert!(!g.active_word().contains('\u{2014}'));
        }
        assert!(!CARD_TITLE.contains('\u{2014}'));
        assert!(!TRY_IT_LABEL.contains('\u{2014}'));
    }
}
