//! Audio, people, lamp, intensity, and clutter reactivity adapter for the first seven room effects.
//!
//! Covers `Trace`, `Letters`, `ShadowFill`, `ShadowMonsters`, `Snow`, `Bounce`, and `MarbleRun`
//! by translating [`super::nature::Drive`] and per-effect tuning into safe, clamped frame
//! parameters (`speed`, `gain`, `beat_lift`, `lamp_lift`, `person_push`, clutter masking).
//!
//! Compatibility: with [`EarsTuning::legacy_default`] (`intensity = 1.0`, `audio_react = 0.0`,
//! `camera_react = 0.0`, `respect_clutter = false`), an old show renders identically until a
//! slider is moved.
//!
//! Safety: speed is clamped to `0.0..=MAX_EFFECT_SPEED` (never negative or `NaN`), beat and
//! trigger pulses are capped at 3 per second, reactive brightness rises smoothly, and
//! [`RoomEars::cut_black`] zeroes output immediately.

use super::nature::{apply_clutter_mask, share, Drive};
use crate::image::Rgba;

/// Highest safe playback speed multiplier allowed for any room effect.
pub const MAX_EFFECT_SPEED: f32 = 4.0;
/// Minimum seconds between accepted beat or trigger pulses (at most 3 Hz).
pub const MIN_PULSE_GAP_S: f32 = 1.0 / 3.0;
/// Maximum allowed brightness gain from reactive audio/lamp boosts.
pub const MAX_REACTIVE_GAIN: f32 = 1.25;
/// Maximum upward gain change per second (prevents sudden pops).
pub const MAX_GAIN_RISE_PER_SEC: f32 = 1.5;

/// The first seven built-in room effects covered by this adapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FirstSevenEffect {
    /// Edge-tracing beam.
    Trace,
    /// Falling and bouncing letters.
    Letters,
    /// Ambient fill inside detected shadows.
    ShadowFill,
    /// Animated silhouettes inside detected shadows.
    ShadowMonsters,
    /// Falling snow settling on real ledges.
    Snow,
    /// Bouncing balls across room edges.
    Bounce,
    /// Marbles rolling down ledges and slopes.
    MarbleRun,
}

impl FirstSevenEffect {
    /// All seven effects in library order.
    pub const ALL: [Self; 7] = [
        Self::Trace,
        Self::Letters,
        Self::ShadowFill,
        Self::ShadowMonsters,
        Self::Snow,
        Self::Bounce,
        Self::MarbleRun,
    ];

    /// Plain-English display name.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Trace => "Trace",
            Self::Letters => "Letters",
            Self::ShadowFill => "Shadow fill",
            Self::ShadowMonsters => "Shadow monsters",
            Self::Snow => "Snow",
            Self::Bounce => "Bounce",
            Self::MarbleRun => "Marble run",
        }
    }

    /// Whether this effect draws particles that respond to intensity/count tuning.
    #[must_use]
    pub const fn has_particles(self) -> bool {
        !matches!(self, Self::Trace | Self::ShadowFill | Self::ShadowMonsters)
    }

    /// Plain-English slider hover description for `Intensity`.
    #[must_use]
    pub const fn intensity_hover(self) -> &'static str {
        match self {
            Self::Trace => "Stronger edge lines",
            Self::Letters => "More letters on the wall",
            Self::ShadowFill => "Brighter shadow fill",
            Self::ShadowMonsters => "Stronger shadow shapes",
            Self::Snow => "More snow",
            Self::Bounce => "More bouncing balls",
            Self::MarbleRun => "More rolling marbles",
        }
    }

    /// Plain-English slider hover description for `Audio reactivity`.
    #[must_use]
    pub const fn audio_hover(self) -> &'static str {
        match self {
            Self::Trace => "Lines pulse gently on the beat",
            Self::Letters => "Letters fall faster on loud passages",
            Self::ShadowFill => "Shadow glow breathes with the music",
            Self::ShadowMonsters => "Shapes sway gently on the beat",
            Self::Snow => "Gusts drift harder on loud passages",
            Self::Bounce => "Balls hop higher on the beat",
            Self::MarbleRun => "Marbles pick up speed on the beat",
        }
    }

    /// Plain-English slider hover description for `Live camera reaction`.
    #[must_use]
    pub const fn camera_hover(self) -> &'static str {
        match self {
            Self::Trace => "Lines brighten near moving hands",
            Self::Letters => "Letters bounce off moving hands",
            Self::ShadowFill => "Follows people in the camera view",
            Self::ShadowMonsters => "Reacts to shadows in the room",
            Self::Snow => "Flakes swirl away from movement",
            Self::Bounce => "Balls bounce off moving hands",
            Self::MarbleRun => "People deflect rolling marbles",
        }
    }

    /// Whether the `Respect keep-dark clutter` toggle applies to this effect.
    #[must_use]
    pub const fn supports_clutter_toggle(self) -> bool {
        true
    }
}

/// Per-effect reactivity settings mirroring the sliders shown in the Room FX panel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EarsTuning {
    /// Overall strength (`0.0..=1.0`).
    pub intensity: f32,
    /// Sensitivity to sound level and beats (`0.0..=1.0`).
    pub audio_react: f32,
    /// Sensitivity to live camera shadows and movement (`0.0..=1.0`).
    pub camera_react: f32,
    /// Keep light off regions marked as clutter in the scan.
    pub respect_clutter: bool,
}

impl Default for EarsTuning {
    fn default() -> Self {
        Self::legacy_default()
    }
}

impl EarsTuning {
    /// Defaults matching older shows before tuning sliders reached the first seven effects.
    #[must_use]
    pub const fn legacy_default() -> Self {
        Self {
            intensity: 1.0,
            audio_react: 0.0,
            camera_react: 0.0,
            respect_clutter: false,
        }
    }

    /// Sanitises all fields into valid finite bounds.
    #[must_use]
    pub fn sanitised(self) -> Self {
        Self {
            intensity: share(self.intensity),
            audio_react: share(self.audio_react),
            camera_react: share(self.camera_react),
            respect_clutter: self.respect_clutter,
        }
    }
}

/// Clamps an effect speed multiplier so negative, zero, or non-finite values never reverse time.
#[must_use]
pub fn clamp_speed(raw_speed: f32) -> f32 {
    if !raw_speed.is_finite() || raw_speed <= 0.0 {
        0.0
    } else {
        raw_speed.min(MAX_EFFECT_SPEED)
    }
}

/// Resolved per-frame parameters consumed by one of the first seven room effects.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EarsOutput {
    /// Safe playback speed (`0.0..=MAX_EFFECT_SPEED`).
    pub speed: f32,
    /// Final RGB brightness multiplier (`0.0..=MAX_REACTIVE_GAIN`).
    pub gain: f32,
    /// Smoothed beat pulse scaled by `audio_react` (`0.0..=1.0`).
    pub beat_lift: f32,
    /// Smoothed lamp/trigger lift (`0.0..=1.0`).
    pub lamp_lift: f32,
    /// Live people-presence share scaled by `camera_react` (`0.0..=1.0`).
    pub person_push: f32,
    /// Whether keep-dark clutter masking should run after drawing.
    pub clutter_active: bool,
    /// True when the effect is immediately blacked out.
    pub blacked_out: bool,
}

impl EarsOutput {
    /// True when tuning and signals leave legacy rendering untouched.
    #[must_use]
    pub fn is_passthrough(self) -> bool {
        !self.blacked_out
            && !self.clutter_active
            && (self.gain - 1.0).abs() < 1e-6
            && self.beat_lift == 0.0
            && self.lamp_lift == 0.0
            && self.person_push == 0.0
    }
}

/// Stateful, rate-limited audio/people/lamp adapter for one room effect instance.
#[derive(Debug, Clone)]
pub struct RoomEars {
    effect: FirstSevenEffect,
    tuning: EarsTuning,
    time_s: f32,
    beat_env: f32,
    trigger_env: f32,
    smooth_gain: f32,
    last_beat_s: Option<f32>,
    last_trigger_s: Option<f32>,
    blacked_out: bool,
}

impl RoomEars {
    /// Creates an adapter for `effect` with `tuning`.
    #[must_use]
    pub fn new(effect: FirstSevenEffect, tuning: EarsTuning) -> Self {
        let tuning = tuning.sanitised();
        Self {
            effect,
            tuning,
            time_s: 0.0,
            beat_env: 0.0,
            trigger_env: 0.0,
            smooth_gain: tuning.intensity,
            last_beat_s: None,
            last_trigger_s: None,
            blacked_out: false,
        }
    }

    /// Which effect this adapter drives.
    #[must_use]
    pub const fn effect(&self) -> FirstSevenEffect {
        self.effect
    }

    /// Active sanitised tuning.
    #[must_use]
    pub const fn tuning(&self) -> EarsTuning {
        self.tuning
    }

    /// Updates tuning sliders safely.
    pub fn set_tuning(&mut self, tuning: EarsTuning) {
        self.tuning = tuning.sanitised();
    }

    /// Immediately cuts output and envelopes to zero (for blackout).
    pub fn cut_black(&mut self) {
        self.blacked_out = true;
        self.beat_env = 0.0;
        self.trigger_env = 0.0;
        self.smooth_gain = 0.0;
    }

    /// Releases blackout so rendering resumes smoothly.
    pub fn release_blackout(&mut self) {
        self.blacked_out = false;
    }

    fn accept_pulse(last: &mut Option<f32>, now_s: f32) -> bool {
        let allowed =
            last.is_none_or(|prev| now_s < prev || (now_s - prev) >= MIN_PULSE_GAP_S - 1e-6);
        if allowed {
            *last = Some(now_s);
        }
        allowed
    }

    /// Advances envelopes and resolves safe frame parameters from `drive` and `raw_speed`.
    pub fn resolve(&mut self, drive: &Drive<'_>, raw_speed: f32, dt: f32) -> EarsOutput {
        let step_dt = if dt.is_finite() && dt > 0.0 {
            dt.min(0.25)
        } else {
            0.0
        };
        self.time_s += step_dt;
        let speed = clamp_speed(raw_speed);

        if self.blacked_out {
            return EarsOutput {
                speed,
                gain: 0.0,
                beat_lift: 0.0,
                lamp_lift: 0.0,
                person_push: 0.0,
                clutter_active: self.tuning.respect_clutter,
                blacked_out: true,
            };
        }

        let audio_scale = self.tuning.audio_react;
        let camera_scale = self.tuning.camera_react;
        let drive_intensity = share(drive.intensity);
        let intensity = (self.tuning.intensity * drive_intensity).clamp(0.0, 1.0);

        self.beat_env = (self.beat_env - step_dt * 2.5).max(0.0);
        self.trigger_env = (self.trigger_env - step_dt * 1.8).max(0.0);

        let raw_beat = share(drive.beat).max(share(drive.raw_beat));
        if audio_scale > 0.0
            && raw_beat > 0.5
            && Self::accept_pulse(&mut self.last_beat_s, self.time_s)
        {
            self.beat_env = self.beat_env.max(raw_beat);
        }
        let trig = share(drive.trigger);
        if trig > 0.5 && Self::accept_pulse(&mut self.last_trigger_s, self.time_s) {
            self.trigger_env = self.trigger_env.max(trig);
        }

        let lamp_share = share(drive.lamps.len() as f32 / 4.0);
        let lamp_lift = (self
            .trigger_env
            .max(lamp_share * 0.25 * (audio_scale + camera_scale)))
        .clamp(0.0, 1.0);
        let audio_level = share(drive.audio) * audio_scale;
        let beat_lift = (self.beat_env * audio_scale).clamp(0.0, 1.0);

        let person_share = if camera_scale > 0.0 && !drive.people.data.is_empty() {
            let lit = drive.people.data.iter().filter(|&&v| v > 0).count();
            share(lit as f32 / drive.people.data.len() as f32) * camera_scale
        } else {
            0.0
        };

        let boost =
            (beat_lift * 0.18 + audio_level * 0.10 + lamp_lift * 0.16 + person_share * 0.12)
                .min(MAX_REACTIVE_GAIN - 1.0);
        let target_gain = (intensity * (1.0 + boost)).clamp(0.0, MAX_REACTIVE_GAIN);
        let max_rise = MAX_GAIN_RISE_PER_SEC * step_dt;
        if target_gain > self.smooth_gain && max_rise > 0.0 {
            self.smooth_gain = (self.smooth_gain + max_rise).min(target_gain);
        } else {
            self.smooth_gain = target_gain;
        }

        let speed_boost = if speed > 0.0 {
            speed * (1.0 + audio_level * 0.25)
        } else {
            0.0
        };

        EarsOutput {
            speed: speed_boost.min(MAX_EFFECT_SPEED),
            gain: self.smooth_gain,
            beat_lift,
            lamp_lift,
            person_push: person_share,
            clutter_active: self.tuning.respect_clutter,
            blacked_out: false,
        }
    }
}

/// Applies resolved [`EarsOutput`] gain and optional clutter masking to `frame` in place.
///
/// Zero heap allocations. Returns immediately without modifying pixels when `out.is_passthrough()`.
pub fn apply_ears_to_frame(out: EarsOutput, drive: &Drive<'_>, frame: &mut Rgba) {
    let (w, h) = (frame.width, frame.height);
    let expected = w as usize * h as usize * 4;
    if w == 0 || h == 0 || frame.data.len() < expected {
        return;
    }
    if out.blacked_out || out.gain <= 0.0 {
        frame.data[..expected].fill(0);
        return;
    }
    if out.is_passthrough() {
        return;
    }
    let gain = out.gain.clamp(0.0, MAX_REACTIVE_GAIN);
    if (gain - 1.0).abs() >= 1e-6 {
        for p in frame.data[..expected].chunks_exact_mut(4) {
            p[0] = (f32::from(p[0]) * gain).round().clamp(0.0, 255.0) as u8;
            p[1] = (f32::from(p[1]) * gain).round().clamp(0.0, 255.0) as u8;
            p[2] = (f32::from(p[2]) * gain).round().clamp(0.0, 255.0) as u8;
        }
    }
    if out.clutter_active {
        apply_clutter_mask(frame, drive.fields, true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::image::Gray;
    use crate::room_fields::{Field, RoomFields};

    fn test_fields(w: u32, h: u32) -> RoomFields {
        RoomFields {
            width: w,
            height: h,
            clutter_keep: Field::from_fn(w, h, |x, _| if x < w / 4 { 0.0 } else { 1.0 }),
            ..RoomFields::default()
        }
    }

    fn solid_frame(w: u32, h: u32, px: [u8; 4]) -> Rgba {
        Rgba {
            width: w,
            height: h,
            data: px.repeat((w * h) as usize),
        }
    }

    #[test]
    fn default_tuning_preserves_old_show_picture_unchanged() {
        let fields = test_fields(16, 12);
        let people = Gray::new(16, 12);
        let drive = Drive::quiet(&fields, &people, 1.0);
        let mut ears = RoomEars::new(FirstSevenEffect::Snow, EarsTuning::legacy_default());
        let out = ears.resolve(&drive, 1.0, 0.016);
        assert!(out.is_passthrough());
        let orig = solid_frame(16, 12, [120, 140, 160, 255]);
        let mut got = orig.clone();
        apply_ears_to_frame(out, &drive, &mut got);
        assert_eq!(got, orig);
    }

    #[test]
    #[allow(
        clippy::float_cmp,
        reason = "This fixture checks exact limits or preserved values."
    )]
    fn negative_zero_and_nan_speed_never_run_backwards() {
        assert_eq!(clamp_speed(-1.0), 0.0);
        assert_eq!(clamp_speed(0.0), 0.0);
        assert_eq!(clamp_speed(f32::NAN), 0.0);
        assert_eq!(clamp_speed(f32::NEG_INFINITY), 0.0);
        assert_eq!(clamp_speed(99.0), MAX_EFFECT_SPEED);
        assert!((clamp_speed(1.5) - 1.5).abs() < 1e-6);
    }

    #[test]
    fn moving_each_drive_value_changes_output_frame() {
        let fields = test_fields(16, 12);
        let empty = Gray::new(16, 12);
        let busy = Gray::from_fn(16, 12, |_, _| 255);
        let base_img = solid_frame(16, 12, [100, 120, 140, 255]);

        // Intensity 1.0 vs 0.4
        let mut e_hi = RoomEars::new(FirstSevenEffect::Bounce, EarsTuning::legacy_default());
        let d_hi = Drive::quiet(&fields, &empty, 1.0);
        let mut f_hi = base_img.clone();
        apply_ears_to_frame(e_hi.resolve(&d_hi, 1.0, 0.1), &d_hi, &mut f_hi);

        let mut e_lo = RoomEars::new(FirstSevenEffect::Bounce, EarsTuning::legacy_default());
        let d_lo = Drive::quiet(&fields, &empty, 0.4);
        let mut f_lo = base_img.clone();
        apply_ears_to_frame(e_lo.resolve(&d_lo, 1.0, 0.1), &d_lo, &mut f_lo);
        assert_ne!(f_hi, f_lo);

        // Beat + audio_react
        let mut d_beat = Drive::quiet(&fields, &empty, 0.8);
        d_beat.beat = 1.0;
        d_beat.audio = 0.9;
        let mut e_beat = RoomEars::new(
            FirstSevenEffect::Letters,
            EarsTuning {
                intensity: 0.8,
                audio_react: 1.0,
                camera_react: 0.0,
                respect_clutter: false,
            },
        );
        let out_beat = e_beat.resolve(&d_beat, 1.0, 0.2);
        assert!(out_beat.beat_lift > 0.5);
        assert!(out_beat.speed > 1.0);

        // Camera reaction
        let mut e_cam = RoomEars::new(
            FirstSevenEffect::MarbleRun,
            EarsTuning {
                intensity: 0.8,
                audio_react: 0.0,
                camera_react: 1.0,
                respect_clutter: false,
            },
        );
        let d_cam = Drive::quiet(&fields, &busy, 1.0);
        assert!(e_cam.resolve(&d_cam, 1.0, 0.1).person_push > 0.9);

        // Clutter mask
        let mut e_clut = RoomEars::new(
            FirstSevenEffect::Trace,
            EarsTuning {
                intensity: 1.0,
                audio_react: 0.0,
                camera_react: 0.0,
                respect_clutter: true,
            },
        );
        let mut f_clut = base_img;
        apply_ears_to_frame(e_clut.resolve(&d_hi, 1.0, 0.1), &d_hi, &mut f_clut);
        assert_eq!(&f_clut.data[0..4], [0, 0, 0, 0]);
    }

    #[test]
    fn beat_and_trigger_reactivity_are_capped_at_three_hz() {
        let mut last = None;
        let mut accepted = 0usize;
        for i in 0..20 {
            if RoomEars::accept_pulse(&mut last, i as f32 * 0.05) {
                accepted += 1;
            }
        }
        assert!(accepted <= 3, "accepted {accepted} pulses in 1 s");
    }

    #[test]
    #[allow(
        clippy::float_cmp,
        reason = "This fixture checks exact limits or preserved values."
    )]
    fn cut_black_clears_output_and_envelopes_immediately() {
        let fields = test_fields(8, 8);
        let people = Gray::new(8, 8);
        let mut drive = Drive::quiet(&fields, &people, 1.0);
        drive.beat = 1.0;
        let mut ears = RoomEars::new(
            FirstSevenEffect::ShadowFill,
            EarsTuning {
                intensity: 1.0,
                audio_react: 1.0,
                camera_react: 0.0,
                respect_clutter: false,
            },
        );
        let _ = ears.resolve(&drive, 1.0, 0.1);
        ears.cut_black();
        let out = ears.resolve(&drive, 1.0, 0.1);
        assert!(out.blacked_out);
        assert_eq!(out.gain, 0.0);
        let mut img = solid_frame(8, 8, [200, 200, 200, 255]);
        apply_ears_to_frame(out, &drive, &mut img);
        assert!(img.data.iter().all(|&b| b == 0));
    }

    #[test]
    fn capabilities_hide_unused_sliders_and_have_clean_hover_copy() {
        assert!(!FirstSevenEffect::Trace.has_particles());
        assert!(FirstSevenEffect::Snow.has_particles());
        for fx in FirstSevenEffect::ALL {
            assert!(fx.supports_clutter_toggle());
            for text in [
                fx.label(),
                fx.intensity_hover(),
                fx.audio_hover(),
                fx.camera_hover(),
            ] {
                assert!(!text.is_empty());
                assert!(!text.contains('\u{2014}'));
            }
        }
    }
}
