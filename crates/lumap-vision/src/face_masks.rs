//! Projected face masks that follow head turns, brows, blinks, and mouth opening.
//!
//! Reuses [`crate::face_follow`] geometry, always-on eye patches, skin brightness caps, and
//! privacy invariants directly:
//! - **Privacy:** zero `Serialize` / `Deserialize` derives anywhere in this module. Face masks,
//!   landmarks, and custom three-tap pins stay strictly in memory on this computer.
//! - **Eye safety:** [`MaskFrameOutput::eye_patches`] is always computed via
//!   [`EyePatchPair::for_face`] with no switch to disable it; [`mask_light_at`] returns exact
//!   `0.0` inside both eye cores on every frame.
//! - **Skin & flash safety:** brightness defaults to [`DEFAULT_SKIN_CAP`] (`1/3`), rises only
//!   through three capped [`FaceMaskState::press_brighter`] steps (never full white), and beat
//!   reactions brighten a single line without exceeding [`MAX_FLASH_STEPS_PER_SEC`] (`3 Hz`).
//! - **Fast movement:** outer mask edges fade smoothly when the head turns quickly instead of
//!   sliding noticeably off the face.

use crate::face_follow::{
    EyePatchPair, FacePose, DEFAULT_SKIN_CAP, GUARD_LOST_WALL_LEVEL, LOST_FADE_SECS,
    MAX_FLASH_STEPS_PER_SEC, MAX_SKIN_CAP, PILL_FOLLOWING_LABEL, PRIVACY_SENTENCE,
    SHARP_STEP_THRESHOLD, SKIN_CAP_STEP,
};

/// Duration (seconds) for a mask to draw itself outward from the nose on entrance.
pub const ENTRANCE_SECS: f32 = 1.0;

/// Duration (seconds) for a one-tap morph between two masks.
pub const MORPH_SECS: f32 = 0.5;

/// Duration (seconds) for a mask to fade out cleanly when stopping or losing the face.
pub const EXIT_FADE_SECS: f32 = LOST_FADE_SECS;

/// Head speed (px/s) where soft edge fading begins.
pub const FAST_MOVE_START_PX_PER_SEC: f32 = 180.0;

/// Head speed (px/s) where outer edges reach maximum soft fade.
pub const FAST_MOVE_FULL_FADE_PX_PER_SEC: f32 = 520.0;

/// Minimum edge opacity multiplier kept during very fast head movement.
pub const MIN_FAST_EDGE_OPACITY: f32 = 0.25;

/// Number of explicit *Brighter* steps offered above [`DEFAULT_SKIN_CAP`].
pub const MAX_BRIGHTER_STEPS: u8 = 3;

/// Faint wall-glow cap behind the wearer so the bedroom stays dark and calm.
pub const WALL_GLOW_CAP: f32 = 0.14;

/// Once-only plain-English skin brightness hint.
pub const BRIGHTER_HINT: &str = "Light shows best on pale skin. If it looks dim, press Brighter.";

/// Button label raising face mask brightness by one capped step.
pub const BRIGHTER_BUTTON: &str = "Brighter";

/// Custom mask step labels.
pub const CUSTOM_STEP_1: &str = "Choose a picture";
/// Custom mask step 2 prompt.
pub const CUSTOM_STEP_2: &str = "Tap the left eye, the right eye, the mouth";
/// Custom mask step 3 label.
pub const CUSTOM_STEP_3: &str = "Wear it";

/// The eight built-in projected face masks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum MaskKind {
    /// Articulated skull tracking brows and jaw.
    #[default]
    Skull,
    /// Glowing neon wireframe mesh.
    NeonWireframe,
    /// Tiger markings following brow and mouth tension.
    Tiger,
    /// Segmented robot visor and jaw plates.
    Robot,
    /// Cracked porcelain mask opening subtly with expressions.
    CrackedPorcelain,
    /// Swirling galaxy texture bounded to the face.
    Galaxy,
    /// Seasonal white beard flowing from the jaw.
    SantaBeard,
    /// Seasonal bright red nose with subtle cheek glow.
    RedNose,
}

impl MaskKind {
    /// All eight built-in masks in tile display order.
    pub const ALL: [Self; 8] = [
        Self::Skull,
        Self::NeonWireframe,
        Self::Tiger,
        Self::Robot,
        Self::CrackedPorcelain,
        Self::Galaxy,
        Self::SantaBeard,
        Self::RedNose,
    ];

    /// Plain-English tile name.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Skull => "Skull",
            Self::NeonWireframe => "Neon wireframe",
            Self::Tiger => "Tiger",
            Self::Robot => "Robot",
            Self::CrackedPorcelain => "Cracked porcelain",
            Self::Galaxy => "Galaxy",
            Self::SantaBeard => "Santa's beard",
            Self::RedNose => "Red nose",
        }
    }

    /// Primary linear RGB accent colour for the mask (`0..=1`).
    #[must_use]
    pub const fn accent_rgb(self) -> [f32; 3] {
        match self {
            Self::Skull => [0.92, 0.90, 0.84],
            Self::NeonWireframe => [0.18, 0.90, 0.96],
            Self::Tiger => [0.96, 0.56, 0.16],
            Self::Robot => [0.46, 0.78, 0.96],
            Self::CrackedPorcelain => [0.90, 0.88, 0.92],
            Self::Galaxy => [0.58, 0.34, 0.96],
            Self::SantaBeard => [0.94, 0.92, 0.90],
            Self::RedNose => [0.94, 0.20, 0.20],
        }
    }

    /// Faint RGB wall glow matching the mask's colour, capped at [`WALL_GLOW_CAP`].
    #[must_use]
    pub const fn ambient_wall_glow_rgb(self) -> [f32; 3] {
        let c = self.accent_rgb();
        [
            c[0] * WALL_GLOW_CAP,
            c[1] * WALL_GLOW_CAP,
            c[2] * WALL_GLOW_CAP,
        ]
    }
}

/// Three-tap anchors inside a custom user-chosen picture (in-memory only, never persisted).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CustomMaskPins {
    /// Left eye tap in normalized picture coordinates (`0..=1`).
    pub left_eye: [f32; 2],
    /// Right eye tap in normalized picture coordinates (`0..=1`).
    pub right_eye: [f32; 2],
    /// Mouth tap in normalized picture coordinates (`0..=1`).
    pub mouth: [f32; 2],
}

impl CustomMaskPins {
    /// True when all three anchors are finite, inside `[0, 1]`, and form a usable triangle.
    #[must_use]
    pub fn is_valid(self) -> bool {
        let pts = [self.left_eye, self.right_eye, self.mouth];
        if pts.iter().any(|p| {
            !p[0].is_finite()
                || !p[1].is_finite()
                || !(0.0..=1.0).contains(&p[0])
                || !(0.0..=1.0).contains(&p[1])
        }) {
            return false;
        }
        let eye_dx = self.right_eye[0] - self.left_eye[0];
        let eye_dy = self.right_eye[1] - self.left_eye[1];
        let iod = eye_dx.hypot(eye_dy);
        if iod < 0.05 {
            return false;
        }
        let mouth_dx = self.mouth[0] - self.left_eye[0];
        let mouth_dy = self.mouth[1] - self.left_eye[1];
        let twice_area = (eye_dx * mouth_dy - eye_dy * mouth_dx).abs();
        twice_area > 0.005
    }
}

/// Per-frame facial expression weights driving brows, blink, and mouth opening (`0..=1`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ExpressionState {
    /// Mouth openness (`0.0` closed, `1.0` wide open).
    pub mouth_open: f32,
    /// Left brow lift (`0.0` neutral, `1.0` raised).
    pub left_brow_lift: f32,
    /// Right brow lift (`0.0` neutral, `1.0` raised).
    pub right_brow_lift: f32,
    /// Left eye blink (`0.0` open, `1.0` closed).
    pub left_blink: f32,
    /// Right eye blink (`0.0` open, `1.0` closed).
    pub right_blink: f32,
}

impl ExpressionState {
    /// Clamps every weight cleanly into `0.0..=1.0`.
    #[must_use]
    pub fn sanitised(self) -> Self {
        Self {
            mouth_open: clamp01(self.mouth_open),
            left_brow_lift: clamp01(self.left_brow_lift),
            right_brow_lift: clamp01(self.right_brow_lift),
            left_blink: clamp01(self.left_blink),
            right_blink: clamp01(self.right_blink),
        }
    }
}

/// Head-turn aware anchor transform mapping a mask onto a live [`FacePose`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MaskTransform {
    /// Mask origin positioned at the live nose tip.
    pub nose_origin: [f32; 2],
    /// Unit horizontal axis following eye-line roll.
    pub axis_x: [f32; 2],
    /// Unit vertical axis orthogonal to `axis_x`.
    pub axis_y: [f32; 2],
    /// Scale in pixels matching the live inter-ocular distance.
    pub scale_px: f32,
    /// Horizontal foreshortening from head yaw (`cos(yaw)` clamped safely).
    pub yaw_foreshorten: f32,
    /// Vertical offset ratio from head pitch.
    pub pitch_shift: f32,
    /// Jaw drop scale multiplier (`>= 1.0`) driven by mouth opening.
    pub mouth_stretch: f32,
}

/// Computes the head-turn transform aligning a mask with `pose` and `expr`.
#[must_use]
pub fn compute_mask_transform(pose: &FacePose, expr: ExpressionState) -> MaskTransform {
    let e = expr.sanitised();
    let dx = pose.right_eye[0] - pose.left_eye[0];
    let dy = pose.right_eye[1] - pose.left_eye[1];
    let iod = dx.hypot(dy).max(1.0);
    let ax = [dx / iod, dy / iod];
    let ay = [-ax[1], ax[0]];
    let yaw_cos = pose.turn.yaw_rad.cos().abs().clamp(0.45, 1.0);
    let pitch_shift = pose.turn.pitch_rad.sin().clamp(-0.6, 0.6) * 0.25;
    MaskTransform {
        nose_origin: pose.nose_tip,
        axis_x: ax,
        axis_y: ay,
        scale_px: iod,
        yaw_foreshorten: yaw_cos,
        pitch_shift,
        mouth_stretch: 1.0 + e.mouth_open * 0.55,
    }
}

/// Maps a normalized mask-space point `(u, v)` (nose at `(0, 0)`) into live pixel coordinates.
#[must_use]
pub fn project_mask_point(tf: &MaskTransform, u: f32, v: f32) -> [f32; 2] {
    let jaw_factor = if v > 0.15 { tf.mouth_stretch } else { 1.0 };
    let sx = u * tf.yaw_foreshorten * tf.scale_px;
    let sy = (v * jaw_factor + tf.pitch_shift) * tf.scale_px;
    [
        tf.nose_origin[0] + tf.axis_x[0] * sx + tf.axis_y[0] * sy,
        tf.nose_origin[1] + tf.axis_x[1] * sx + tf.axis_y[1] * sy,
    ]
}

/// Computes outer-edge opacity fade from head movement speed (prevents visible sliding).
#[must_use]
pub fn edge_fade_for_speed(speed_px_per_sec: f32) -> f32 {
    if !speed_px_per_sec.is_finite() || speed_px_per_sec <= FAST_MOVE_START_PX_PER_SEC {
        return 1.0;
    }
    let span = (FAST_MOVE_FULL_FADE_PX_PER_SEC - FAST_MOVE_START_PX_PER_SEC).max(1.0);
    let t = ((speed_px_per_sec - FAST_MOVE_START_PX_PER_SEC) / span).clamp(0.0, 1.0);
    1.0 - t * (1.0 - MIN_FAST_EDGE_OPACITY)
}

/// Normalized reveal radius (`0.0..=1.0`) growing outward from the nose during entrance.
#[must_use]
pub fn nose_reveal_radius(progress: f32) -> f32 {
    let t = clamp01(progress);
    t * t * (3.0 - 2.0 * t)
}

/// Runtime inputs for one frame of [`FaceMaskState::step`].
#[derive(Debug, Clone)]
pub struct MaskStepInput {
    /// Active face pose, or `None` when the face is lost.
    pub pose: Option<FacePose>,
    /// Facial expression weights.
    pub expression: ExpressionState,
    /// Estimated head movement speed (pixels per second).
    pub speed_px_per_sec: f32,
    /// Music beat hit (`0.0..=1.0`), brightens one mask line without blinking the whole face.
    pub beat_hit: f32,
    /// True while the guard camera is healthy (`false` stops immediately!).
    pub guard_camera_ok: bool,
    /// True while Blackout (`B`) is active.
    pub blackout: bool,
    /// Current monotonic time (seconds).
    pub now_secs: f64,
    /// Frame elapsed time (seconds).
    pub dt_secs: f32,
}

/// Per-frame output rendered for the active mask (never serialized).
#[derive(Debug, Clone, PartialEq)]
pub struct MaskFrameOutput {
    /// Whether mask rendering stays active.
    pub active: bool,
    /// Active mask being displayed.
    pub mask: MaskKind,
    /// Previous mask blended out during a 0.5 s morph.
    pub morph_from: Option<MaskKind>,
    /// Morph blend (`0.0` = old mask, `1.0` = new mask).
    pub morph_mix: f32,
    /// Entrance reveal radius from nose outward (`0.0..=1.0`).
    pub reveal_radius: f32,
    /// Outer-edge fade multiplier under fast head turns (`MIN_FAST_EDGE_OPACITY..=1.0`).
    pub edge_opacity: f32,
    /// Head-turn transform when a face pose is available.
    pub transform: Option<MaskTransform>,
    /// **Always-on** eye patches whenever a face is tracked (no disable switch exists).
    pub eye_patches: Option<EyePatchPair>,
    /// Overall face brightness capped to `skin_cap` and filtered by the 3-Hz guard.
    pub brightness: f32,
    /// Subtle single-line boost on the beat (`0.0..=0.25`, never blinks the whole face).
    pub line_beat_boost: f32,
    /// Wall fallback level (`Some(0.30)`) when guard-camera loss forces immediate stop.
    pub wall_fallback_level: Option<f32>,
    /// Faint background wall glow colour matching the active mask.
    pub wall_glow_rgb: [f32; 3],
    /// Camera-pill wording (`Some("Following a face")` while active).
    pub pill_label: Option<&'static str>,
}

/// Final pixel light check guaranteeing mandatory eye-patch cutouts and skin cap.
#[must_use]
pub fn mask_light_at(out: &MaskFrameOutput, pixel: [f32; 2], raw_mask_lum: f32) -> f32 {
    if !out.active || out.brightness <= 0.0 {
        return 0.0;
    }
    let eye_mul = out
        .eye_patches
        .map_or(1.0, |pair| pair.light_multiplier(pixel));
    let safe_raw = clamp01(raw_mask_lum);
    (safe_raw * out.brightness * eye_mul).clamp(0.0, MAX_SKIN_CAP)
}

/// Stateful controller for projected face masks (strictly in-memory; never persisted).
#[derive(Debug, Clone)]
pub struct FaceMaskState {
    active: bool,
    mask: MaskKind,
    morph_from: Option<MaskKind>,
    morph_elapsed: f32,
    entrance_elapsed: f32,
    fade: f32,
    brighter_steps: u8,
    custom_pins: Option<CustomMaskPins>,
    last_brightness: f32,
    sharp_step_times: Vec<f64>,
}

impl Default for FaceMaskState {
    fn default() -> Self {
        Self::new()
    }
}

impl FaceMaskState {
    /// Creates an inactive face-mask controller at safe default brightness (`1/3`).
    #[must_use]
    pub fn new() -> Self {
        Self {
            active: false,
            mask: MaskKind::Skull,
            morph_from: None,
            morph_elapsed: MORPH_SECS,
            entrance_elapsed: 0.0,
            fade: 0.0,
            brighter_steps: 0,
            custom_pins: None,
            last_brightness: 0.0,
            sharp_step_times: Vec::new(),
        }
    }

    /// Starts showing the selected mask (explicitly called by a person).
    pub fn start(&mut self, mask: MaskKind) {
        self.active = true;
        self.mask = mask;
        self.morph_from = None;
        self.morph_elapsed = MORPH_SECS;
        self.entrance_elapsed = 0.0;
        self.fade = 0.0;
    }

    /// Stops immediately (Esc / pill Stop / guard loss).
    pub fn stop(&mut self) {
        self.active = false;
        self.fade = 0.0;
        self.last_brightness = 0.0;
        self.morph_from = None;
    }

    /// Changes mask with a smooth 0.5-second morph.
    pub fn select_mask(&mut self, next: MaskKind) {
        if next == self.mask {
            return;
        }
        self.morph_from = Some(self.mask);
        self.mask = next;
        self.morph_elapsed = 0.0;
    }

    /// Sets validated custom three-tap pins (kept strictly in memory).
    pub fn set_custom_pins(&mut self, pins: CustomMaskPins) -> bool {
        if !pins.is_valid() {
            return false;
        }
        self.custom_pins = Some(pins);
        true
    }

    /// Returns the active custom pins, if set.
    #[must_use]
    pub const fn custom_pins(&self) -> Option<CustomMaskPins> {
        self.custom_pins
    }

    /// Raises brightness by one safe step (at most [`MAX_BRIGHTER_STEPS`]), never full white.
    pub fn press_brighter(&mut self) -> f32 {
        if self.brighter_steps < MAX_BRIGHTER_STEPS {
            self.brighter_steps += 1;
        }
        self.skin_cap()
    }

    /// Current capped skin brightness ceiling.
    #[must_use]
    pub fn skin_cap(&self) -> f32 {
        (DEFAULT_SKIN_CAP + f32::from(self.brighter_steps) * SKIN_CAP_STEP).min(MAX_SKIN_CAP)
    }

    /// Privacy sentence shared with the UI and docs.
    #[must_use]
    pub const fn privacy_sentence() -> &'static str {
        PRIVACY_SENTENCE
    }

    /// Advances the mask controller for one frame.
    pub fn step(&mut self, input: &MaskStepInput) -> MaskFrameOutput {
        if !input.guard_camera_ok {
            self.stop();
            return self.empty_output(Some(GUARD_LOST_WALL_LEVEL));
        }
        if !self.active || input.blackout {
            if input.blackout {
                self.last_brightness = 0.0;
            }
            return self.empty_output(None);
        }

        let dt = if input.dt_secs.is_finite() {
            input.dt_secs.clamp(0.0, 0.25)
        } else {
            0.0
        };
        self.entrance_elapsed = (self.entrance_elapsed + dt).min(ENTRANCE_SECS);
        if self.morph_from.is_some() {
            self.morph_elapsed = (self.morph_elapsed + dt).min(MORPH_SECS);
            if self.morph_elapsed >= MORPH_SECS {
                self.morph_from = None;
            }
        }

        let (target_fade, transform, eye_patches) = match &input.pose {
            Some(pose) => (
                1.0,
                Some(compute_mask_transform(pose, input.expression)),
                Some(EyePatchPair::for_face(pose, input.speed_px_per_sec)),
            ),
            None => (0.0, None, None),
        };
        let fade_step = dt / EXIT_FADE_SECS.max(0.05);
        if target_fade > self.fade {
            self.fade = (self.fade + fade_step).min(target_fade);
        } else {
            self.fade = (self.fade - fade_step).max(target_fade);
        }

        let reveal_radius = nose_reveal_radius(self.entrance_elapsed / ENTRANCE_SECS);
        let raw_brightness = self.skin_cap() * self.fade * reveal_radius.max(0.15);
        let brightness = self.apply_flash_guard(raw_brightness, input.now_secs);
        let morph_mix = if self.morph_from.is_some() {
            clamp01(self.morph_elapsed / MORPH_SECS)
        } else {
            1.0
        };
        let glow_base = self.mask.ambient_wall_glow_rgb();
        let wall_glow_rgb = [
            glow_base[0] * self.fade,
            glow_base[1] * self.fade,
            glow_base[2] * self.fade,
        ];

        MaskFrameOutput {
            active: true,
            mask: self.mask,
            morph_from: self.morph_from,
            morph_mix,
            reveal_radius,
            edge_opacity: edge_fade_for_speed(input.speed_px_per_sec),
            transform,
            eye_patches,
            brightness,
            line_beat_boost: clamp01(input.beat_hit) * 0.22 * self.fade,
            wall_fallback_level: None,
            wall_glow_rgb,
            pill_label: Some(PILL_FOLLOWING_LABEL),
        }
    }

    fn apply_flash_guard(&mut self, target: f32, now_secs: f64) -> f32 {
        if now_secs.is_finite() {
            self.sharp_step_times
                .retain(|&t| now_secs >= t && now_secs - t < 1.0);
        }
        let clean = target.clamp(0.0, self.skin_cap());
        let diff = clean - self.last_brightness;
        if diff >= SHARP_STEP_THRESHOLD && self.sharp_step_times.len() >= MAX_FLASH_STEPS_PER_SEC {
            return self.last_brightness;
        }
        if diff.abs() >= SHARP_STEP_THRESHOLD && now_secs.is_finite() {
            self.sharp_step_times.push(now_secs);
        }
        self.last_brightness = clean;
        clean
    }

    fn empty_output(&self, wall_fallback_level: Option<f32>) -> MaskFrameOutput {
        MaskFrameOutput {
            active: false,
            mask: self.mask,
            morph_from: None,
            morph_mix: 1.0,
            reveal_radius: 0.0,
            edge_opacity: 0.0,
            transform: None,
            eye_patches: None,
            brightness: 0.0,
            line_beat_boost: 0.0,
            wall_fallback_level,
            wall_glow_rgb: [0.0; 3],
            pill_label: None,
        }
    }
}

fn clamp01(v: f32) -> f32 {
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

    fn sample_face(yaw_rad: f32) -> FacePose {
        FacePose {
            outline: vec![[80.0, 60.0], [160.0, 60.0], [160.0, 180.0], [80.0, 180.0]],
            left_eye: [100.0, 100.0],
            right_eye: [140.0, 100.0],
            left_brow: [[92.0, 88.0], [108.0, 88.0]],
            right_brow: [[132.0, 88.0], [148.0, 88.0]],
            nose_tip: [120.0, 124.0],
            mouth_left: [104.0, 152.0],
            mouth_right: [136.0, 152.0],
            turn: HeadTurn {
                yaw_rad,
                pitch_rad: 0.0,
                roll_rad: 0.0,
            },
            face_width_px: 80.0,
            confidence: 0.95,
        }
    }

    #[test]
    fn all_eight_masks_and_exact_labels_present() {
        assert_eq!(MaskKind::ALL.len(), 8);
        assert_eq!(BRIGHTER_BUTTON, "Brighter");
        assert_eq!(
            BRIGHTER_HINT,
            "Light shows best on pale skin. If it looks dim, press Brighter."
        );
        for m in MaskKind::ALL {
            assert!(!m.label().is_empty());
            assert!(!m.label().contains('\u{2014}'));
            for ch in m.ambient_wall_glow_rgb() {
                assert!(ch <= WALL_GLOW_CAP + 1e-6);
            }
        }
    }

    #[test]
    #[allow(
        clippy::float_cmp,
        reason = "This fixture checks exact limits or preserved values."
    )]
    fn eye_patches_always_block_both_eyes_and_cannot_be_disabled() {
        let face = sample_face(0.0);
        let mut st = FaceMaskState::new();
        st.start(MaskKind::NeonWireframe);
        let out = st.step(&MaskStepInput {
            pose: Some(face.clone()),
            expression: ExpressionState::default(),
            speed_px_per_sec: 10.0,
            beat_hit: 0.8,
            guard_camera_ok: true,
            blackout: false,
            now_secs: 1.0,
            dt_secs: 0.25,
        });
        assert!(out.eye_patches.is_some());
        assert_eq!(mask_light_at(&out, face.left_eye, 1.0), 0.0);
        assert_eq!(mask_light_at(&out, face.right_eye, 1.0), 0.0);
        assert!(mask_light_at(&out, face.nose_tip, 1.0) > 0.0);
    }

    #[test]
    fn head_turn_foreshortens_and_mouth_open_stretches_jaw() {
        let front = compute_mask_transform(&sample_face(0.0), ExpressionState::default());
        let turned = compute_mask_transform(
            &sample_face(0.6),
            ExpressionState {
                mouth_open: 1.0,
                ..ExpressionState::default()
            },
        );
        assert!(turned.yaw_foreshorten < front.yaw_foreshorten);
        assert!(turned.mouth_stretch > 1.4);
        let p_front = project_mask_point(&front, 0.5, 0.6);
        let p_turn = project_mask_point(&turned, 0.5, 0.6);
        assert!(p_turn[0] < p_front[0]);
        assert!(p_turn[1] > p_front[1]);
    }

    #[test]
    #[allow(
        clippy::float_cmp,
        reason = "This fixture checks exact limits or preserved values."
    )]
    fn fast_movement_fades_outer_edges_and_morph_completes_in_half_second() {
        assert_eq!(edge_fade_for_speed(50.0), 1.0);
        assert!(edge_fade_for_speed(400.0) < 0.6);
        assert!((edge_fade_for_speed(900.0) - MIN_FAST_EDGE_OPACITY).abs() < 1e-6);

        let mut st = FaceMaskState::new();
        st.start(MaskKind::Skull);
        st.select_mask(MaskKind::Tiger);
        let mid = st.step(&MaskStepInput {
            pose: Some(sample_face(0.0)),
            expression: ExpressionState::default(),
            speed_px_per_sec: 0.0,
            beat_hit: 0.0,
            guard_camera_ok: true,
            blackout: false,
            now_secs: 0.25,
            dt_secs: 0.25,
        });
        assert_eq!(mid.morph_from, Some(MaskKind::Skull));
        assert!((mid.morph_mix - 0.5).abs() < 1e-5);
        let done = st.step(&MaskStepInput {
            pose: Some(sample_face(0.0)),
            expression: ExpressionState::default(),
            speed_px_per_sec: 0.0,
            beat_hit: 0.0,
            guard_camera_ok: true,
            blackout: false,
            now_secs: 0.50,
            dt_secs: 0.25,
        });
        assert_eq!(done.morph_from, None);
        assert_eq!(done.morph_mix, 1.0);
    }

    #[test]
    #[allow(
        clippy::float_cmp,
        reason = "This fixture checks exact limits or preserved values."
    )]
    fn brighter_steps_cap_below_white_and_guard_loss_stops_immediately() {
        let mut st = FaceMaskState::new();
        assert!((st.skin_cap() - DEFAULT_SKIN_CAP).abs() < 1e-6);
        let b1 = st.press_brighter();
        let b2 = st.press_brighter();
        let b3 = st.press_brighter();
        let b4 = st.press_brighter();
        assert!(b1 > DEFAULT_SKIN_CAP);
        assert!(b2 > b1 && b3 > b2);
        assert_eq!(b4, b3);
        assert!(b4 <= MAX_SKIN_CAP);

        st.start(MaskKind::Galaxy);
        let lost = st.step(&MaskStepInput {
            pose: Some(sample_face(0.0)),
            expression: ExpressionState::default(),
            speed_px_per_sec: 0.0,
            beat_hit: 0.0,
            guard_camera_ok: false,
            blackout: false,
            now_secs: 1.0,
            dt_secs: 0.05,
        });
        assert!(!lost.active);
        assert_eq!(lost.brightness, 0.0);
        assert_eq!(lost.wall_fallback_level, Some(GUARD_LOST_WALL_LEVEL));
    }

    #[test]
    #[allow(
        clippy::float_cmp,
        reason = "This fixture checks exact limits or preserved values."
    )]
    fn custom_three_tap_validation_and_blackout() {
        let valid = CustomMaskPins {
            left_eye: [0.3, 0.35],
            right_eye: [0.7, 0.35],
            mouth: [0.5, 0.72],
        };
        let collinear = CustomMaskPins {
            left_eye: [0.2, 0.5],
            right_eye: [0.8, 0.5],
            mouth: [0.5, 0.5],
        };
        let mut st = FaceMaskState::new();
        assert!(!st.set_custom_pins(collinear));
        assert!(st.set_custom_pins(valid));
        assert_eq!(st.custom_pins(), Some(valid));

        st.start(MaskKind::Robot);
        let black = st.step(&MaskStepInput {
            pose: Some(sample_face(0.0)),
            expression: ExpressionState::default(),
            speed_px_per_sec: 0.0,
            beat_hit: 1.0,
            guard_camera_ok: true,
            blackout: true,
            now_secs: 1.0,
            dt_secs: 0.05,
        });
        assert!(!black.active);
        assert_eq!(black.brightness, 0.0);
    }
}
