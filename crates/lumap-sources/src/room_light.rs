//! Room-light measurement and ambient visual adaptation.
//!
//! A room in daylight washes pale ambient widgets out, while the same graphics at full peak in
//! a pitch-dark room glare on the wall. [`RoomLightReading`] measures normalised room brightness
//! from either a dark-projector camera photo (`LightSource::CameraBlack`) or the phone
//! remote's ambient light sensor (`LightSource::PhoneRemote`). [`LightAdaptation`] turns that
//! luminance into bounded adjustments applied to ambient sources: thicker strokes, higher
//! luminance floor, boosted contrast and dropped fine detail in bright rooms; lower peak and
//! gentle warmth toward night.

use crate::Frame;

/// Where the latest [`RoomLightReading`] came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LightSource {
    /// Measured from a camera photo taken while projectors were black (or during scan black).
    CameraBlack,
    /// Sent by the phone remote's ambient light sensor (`POST /api/light`).
    PhoneRemote,
}

impl LightSource {
    /// Human-readable label shown in the UI.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::CameraBlack => "camera",
            Self::PhoneRemote => "phone sensor",
        }
    }
}

/// Normalised room luminance sample.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoomLightReading {
    /// Perceived room brightness in `[0.0, 1.0]`.
    pub luma: f32,
    /// Measurement source.
    pub source: LightSource,
}

impl RoomLightReading {
    /// Estimates room luminance from a camera frame photographed with the projector dark.
    /// Samples on a sparse grid and takes the trimmed mean (middle 10%–90%) so isolated glare
    /// hot spots do not skew the whole room.
    #[must_use]
    pub fn from_black_frame(frame: &Frame) -> Self {
        let w = frame.width.max(1) as usize;
        let h = frame.height.max(1) as usize;
        let step_x = (w / 32).max(1);
        let step_y = (h / 18).max(1);
        let mut samples = Vec::with_capacity(600);
        let mut y = 0;
        while y < h {
            let mut x = 0;
            while x < w {
                let idx = (y * w + x) * 4;
                let r = f32::from(frame.rgba[idx]) / 255.0;
                let g = f32::from(frame.rgba[idx + 1]) / 255.0;
                let b = f32::from(frame.rgba[idx + 2]) / 255.0;
                let lum = 0.2126 * r + 0.7152 * g + 0.0722 * b;
                samples.push(lum);
                x += step_x;
            }
            y += step_y;
        }
        if samples.is_empty() {
            return Self {
                luma: 0.3,
                source: LightSource::CameraBlack,
            };
        }
        samples.sort_by(f32::total_cmp);
        let lo = samples.len() / 10;
        let hi = (samples.len() * 9 / 10).max(lo + 1).min(samples.len());
        let sum: f32 = samples[lo..hi].iter().sum();
        #[allow(clippy::cast_precision_loss)]
        let mean = (sum / (hi - lo) as f32).clamp(0.0, 1.0);
        Self {
            luma: mean,
            source: LightSource::CameraBlack,
        }
    }

    /// Maps an illuminance sensor reading in `lux` onto normalised luminance `[0.0, 1.0]`.
    #[must_use]
    pub fn from_lux(lux: f32) -> Self {
        let clamped = if lux.is_finite() { lux.max(0.0) } else { 0.0 };
        let luma = ((1.0 + clamped).ln() / (1.0 + 1000.0_f32).ln()).clamp(0.0, 1.0);
        Self {
            luma,
            source: LightSource::PhoneRemote,
        }
    }
}

/// Bounded visual adjustments applied to ambient sources for the current room light.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LightAdaptation {
    /// Multiplier for drawn vector/clock stroke widths (`1.0` nominal, up to `1.55` in bright rooms).
    pub stroke_scale: f32,
    /// Minimum non-transparent colour floor (`0.0` nominal, up to `0.18` in bright rooms).
    pub floor: f32,
    /// Contrast boost around mid-tones (`1.0` nominal, up to `1.35` in bright rooms).
    pub contrast: f32,
    /// Peak brightness multiplier (`1.0` nominal, down to `0.38` in pitch-dark rooms).
    pub peak: f32,
    /// Night warmth factor (`0.0` nominal, up to `0.35` in dark rooms, attenuating blue/green).
    pub warmth: f32,
    /// When true (bright rooms), fine minor ticks/accents are omitted to reduce visual clutter.
    pub drop_fine_detail: bool,
}

impl Default for LightAdaptation {
    fn default() -> Self {
        Self::neutral()
    }
}

impl LightAdaptation {
    /// Identity adaptation leaving frames and strokes untouched.
    #[must_use]
    pub const fn neutral() -> Self {
        Self {
            stroke_scale: 1.0,
            floor: 0.0,
            contrast: 1.0,
            peak: 1.0,
            warmth: 0.0,
            drop_fine_detail: false,
        }
    }

    /// Computes bounded adaptations from normalised room luminance in `[0.0, 1.0]`.
    #[must_use]
    pub fn for_luma(luma: f32) -> Self {
        let l = if luma.is_finite() {
            luma.clamp(0.0, 1.0)
        } else {
            return Self::neutral();
        };
        // Bright branch: luma above 0.35 smoothly thickens strokes, raises floor & contrast.
        let bright = ((l - 0.35) / 0.55).clamp(0.0, 1.0);
        // Dark branch: luma below 0.25 smoothly lowers peak output & warms towards amber.
        let dark = ((0.25 - l) / 0.25).clamp(0.0, 1.0);

        Self {
            stroke_scale: 1.0 + 0.55 * bright,
            floor: 0.18 * bright,
            contrast: 1.0 + 0.35 * bright,
            peak: 1.0 - 0.28 * dark,
            warmth: 0.10 * dark,
            drop_fine_detail: l >= 0.55,
        }
    }

    /// True when this adaptation is indistinguishable from [`Self::neutral`].
    #[must_use]
    pub fn is_neutral(self) -> bool {
        (self.stroke_scale - 1.0).abs() < 1e-4
            && self.floor.abs() < 1e-4
            && (self.contrast - 1.0).abs() < 1e-4
            && (self.peak - 1.0).abs() < 1e-4
            && self.warmth.abs() < 1e-4
            && !self.drop_fine_detail
    }

    /// Applies contrast, luminance floor, dark-room peak attenuation, and warmth in place.
    ///
    /// Frames are straight alpha over a dark wall: the light a pixel throws is its colour times
    /// its alpha, so that is what is adjusted. A clear pixel stays clear and black stays black;
    /// the floor only lifts pixels that are solidly lit (a stroke's body, not its faint fringe
    /// or glow), so a bright room makes strokes bolder without growing halos into slabs.
    pub fn apply_to_frame(self, frame: &mut Frame) {
        if self.is_neutral() {
            return;
        }
        let g_warm = 1.0 - 0.12 * self.warmth.clamp(0.0, 1.0);
        let b_warm = 1.0 - 0.35 * self.warmth.clamp(0.0, 1.0);
        for px in frame.rgba.chunks_exact_mut(4) {
            if px[3] == 0 {
                continue;
            }
            let a = f32::from(px[3]) / 255.0;
            let mut light = [
                f32::from(px[0]) / 255.0 * a,
                f32::from(px[1]) / 255.0 * a,
                f32::from(px[2]) / 255.0 * a,
            ];
            let lit = light[0].max(light[1]).max(light[2]);
            if lit <= 0.0 {
                // Opaque black throws no light: lifting it would draw a grey plate.
                continue;
            }
            // How solid the pixel is: none of the floor below a quarter coverage, all of it
            // above three fifths; and near-black light is barely lifted at all.
            let solid = ((a - 0.25) / 0.35).clamp(0.0, 1.0);
            let glowing = (lit / 0.1).min(1.0);
            let floor = self.floor * solid * solid * (3.0 - 2.0 * solid) * glowing * glowing;
            for ch in &mut light {
                let c = ((*ch - 0.5) * self.contrast + 0.5).clamp(0.0, 1.0);
                let lifted = (floor + (1.0 - floor) * c).clamp(0.0, 1.0);
                *ch = (lifted * self.peak).clamp(0.0, 1.0);
            }
            light[1] = (light[1] * g_warm).clamp(0.0, 1.0);
            light[2] = (light[2] * b_warm).clamp(0.0, 1.0);
            // The alpha only grows when the light needs it to; dimmed light darkens the colour.
            let out_a = a.max(light[0]).max(light[1]).max(light[2]);
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            {
                px[0] = (light[0] / out_a * 255.0).round().clamp(0.0, 255.0) as u8;
                px[1] = (light[1] / out_a * 255.0).round().clamp(0.0, 255.0) as u8;
                px[2] = (light[2] / out_a * 255.0).round().clamp(0.0, 255.0) as u8;
                px[3] = (out_a * 255.0).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::float_cmp)]
mod tests {
    use super::*;

    #[test]
    fn bright_room_raises_stroke_scale_floor_and_contrast_and_dark_room_lowers_peak() {
        let bright_frame = Frame::solid(64, 36, [220, 220, 220, 255]);
        let bright = RoomLightReading::from_black_frame(&bright_frame);
        assert!(bright.luma > 0.8);
        let a_bright = LightAdaptation::for_luma(bright.luma);
        assert!(a_bright.stroke_scale > 1.3);
        assert!(a_bright.floor > 0.10);
        assert!(a_bright.contrast > 1.2);
        assert!(a_bright.drop_fine_detail);
        assert_eq!(a_bright.peak, 1.0);

        let dark_frame = Frame::solid(64, 36, [8, 8, 8, 255]);
        let dark = RoomLightReading::from_black_frame(&dark_frame);
        assert!(dark.luma < 0.05);
        let a_dark = LightAdaptation::for_luma(dark.luma);
        assert!(a_dark.peak >= 0.72 && a_dark.peak < 0.85);
        assert!(a_dark.warmth > 0.05 && a_dark.warmth <= 0.11);
        assert_eq!(a_dark.stroke_scale, 1.0);
        assert!(!a_dark.drop_fine_detail);
    }

    #[test]
    fn phone_lux_reading_maps_dark_and_daylight_monotonically() {
        let night = RoomLightReading::from_lux(1.0);
        let indoor = RoomLightReading::from_lux(120.0);
        let daylight = RoomLightReading::from_lux(800.0);
        assert!(night.luma < indoor.luma && indoor.luma < daylight.luma);
        assert_eq!(night.source, LightSource::PhoneRemote);
    }

    #[test]
    fn apply_to_frame_raises_floor_in_bright_room_and_dims_warms_in_dark_room() {
        // The light a pixel throws: its red times its alpha.
        let thrown = |f: &Frame| u32::from(f.rgba[0]) * u32::from(f.rgba[3]) / 255;
        let stroke = Frame::solid(4, 4, [140, 140, 140, 255]);
        let mut bright_out = stroke.clone();
        LightAdaptation::for_luma(0.9).apply_to_frame(&mut bright_out);
        assert!(thrown(&bright_out) > 150, "bright floor lifted the stroke");

        let white = Frame::solid(4, 4, [255, 255, 255, 255]);
        let mut dark_out = white;
        LightAdaptation::for_luma(0.02).apply_to_frame(&mut dark_out);
        assert!(
            thrown(&dark_out) >= 180 && thrown(&dark_out) < 220,
            "dark room peak gently fell"
        );
        assert!(
            dark_out.rgba[0] > dark_out.rgba[2],
            "dark room warmed output toward amber"
        );
    }

    #[test]
    fn bright_room_never_lifts_clear_black_or_faint_fringe_pixels() {
        let src = Frame::from_fn(4, 1, |x, _| match x {
            0 => [0, 0, 0, 0],
            1 => [0, 0, 0, 255],
            2 => [255, 255, 255, 10],
            _ => [180, 200, 255, 60],
        });
        let mut out = src.clone();
        LightAdaptation::for_luma(1.0).apply_to_frame(&mut out);
        assert_eq!(&out.rgba[0..8], &src.rgba[0..8], "clear and black stay put");
        assert!(
            out.rgba[11] <= 10,
            "a faint fringe was lifted: {:?}",
            &out.rgba[8..12]
        );
        assert!(
            out.rgba[15] <= 60,
            "a glow was lifted: {:?}",
            &out.rgba[12..16]
        );
    }
}
