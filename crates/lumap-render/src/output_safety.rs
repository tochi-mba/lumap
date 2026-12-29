//! Unified output safety stage applied right before frames reach the projector (Decision D7).
//!
//! Wraps [`lumap_core::made::safety::OutputSafetyState`] so built-in looks, layered films,
//! games, the strobe, and any made or shared thing share the exact same last step:
//!
//! 1. Immediate blackout obey (zeros RGB while preserving anti-strobe flash history).
//! 2. Large-area white cap (owner venue switch applies only to [`OutputOrigin::BuiltIn`]).
//! 3. 3 Hz sliding-window whole-frame flash limiter (owner fast-strobe switch applies only to
//!    [`OutputOrigin::BuiltIn`], never to [`OutputOrigin::MadeOrShared`]).
//! 4. Locked eye patches on followed faces (cannot be disabled by anyone).
//! 5. Frame-time guard integrated with `lumap_core::slow_looks`.

use crate::scene::Scene;
use crate::software;
use image::RgbaImage;
use lumap_core::made::safety::{
    rgb_luma, EyePatchZone, FrameRateGuard, OutputFrameReport, OutputOrigin, OutputSafetyState,
    SafetyPolicy, DEFAULT_BUDGET_MS,
};

/// Pixel count at or below which every pixel is sampled for white-cap and flash checks.
const EXACT_SAMPLE_PIXELS: usize = 4096;

/// Deterministic sampling grid width for large frames.
const GRID_W: u32 = 64;

/// Deterministic sampling grid height for large frames.
const GRID_H: u32 = 36;

/// Stateful output safety stage owned by the renderer before projector presentation.
#[derive(Debug, Clone)]
pub struct OutputSafetyStage {
    state: OutputSafetyState,
}

impl Default for OutputSafetyStage {
    fn default() -> Self {
        Self::new(SafetyPolicy::new_show(), DEFAULT_BUDGET_MS)
    }
}

impl OutputSafetyStage {
    /// Creates a new output safety stage targeting `budget_ms` per frame.
    #[must_use]
    pub fn new(policy: SafetyPolicy, budget_ms: f64) -> Self {
        Self {
            state: OutputSafetyState::new(policy, budget_ms),
        }
    }

    /// Returns the active owner policy (eye patches always locked on).
    #[must_use]
    pub const fn policy(&self) -> SafetyPolicy {
        self.state.policy()
    }

    /// Updates the owner policy while keeping eye patches permanently locked on.
    pub fn set_owner_policy(&mut self, policy: SafetyPolicy) {
        self.state.set_owner_policy(policy);
    }

    /// Returns the active frame-time guard.
    #[must_use]
    pub const fn frame_guard(&self) -> &FrameRateGuard {
        self.state.frame_guard()
    }

    /// Clears flash history and resets the frame-time guard.
    pub fn reset(&mut self) {
        self.state.reset();
    }

    /// Applies blackout obey, brightness limits, flash limiting, frame-time tracking, and locked
    /// eye patches in place to `img`.
    pub fn apply_rgba(
        &mut self,
        img: &mut RgbaImage,
        time_s: f64,
        frame_ms: f64,
        blackout: bool,
        origin: OutputOrigin,
        eye_patches: &[EyePatchZone],
    ) -> OutputFrameReport {
        if blackout {
            for px in img.as_mut().chunks_exact_mut(4) {
                px[0] = 0;
                px[1] = 0;
                px[2] = 0;
                px[3] = 255;
            }
            return self
                .state
                .evaluate_frame(time_s, &[], frame_ms, true, origin);
        }

        let luma = sample_luma_grid(img);
        let report = self
            .state
            .evaluate_frame(time_s, &luma, frame_ms, false, origin);

        if report.brightness_scale < 1.0 - 1e-9 {
            let scale = report.brightness_scale;
            for px in img.as_mut().chunks_exact_mut(4) {
                px[0] = scale_channel(px[0], scale);
                px[1] = scale_channel(px[1], scale);
                px[2] = scale_channel(px[2], scale);
            }
        }

        if !eye_patches.is_empty() {
            apply_eye_patches(img, eye_patches);
        }

        report
    }
}

/// Renders `scene` with the CPU oracle renderer and immediately passes it through `stage`.
pub fn render_safe(
    scene: &Scene,
    stage: &mut OutputSafetyStage,
    time_s: f64,
    frame_ms: f64,
    origin: OutputOrigin,
    eye_patches: &[EyePatchZone],
) -> (RgbaImage, OutputFrameReport) {
    let mut img = software::render(scene);
    let report = stage.apply_rgba(
        &mut img,
        time_s,
        frame_ms,
        scene.post.blackout,
        origin,
        eye_patches,
    );
    (img, report)
}

fn sample_luma_grid(img: &RgbaImage) -> Vec<f64> {
    let (w, h) = img.dimensions();
    if w == 0 || h == 0 {
        return Vec::new();
    }
    let total = (w as usize).saturating_mul(h as usize);
    if total <= EXACT_SAMPLE_PIXELS {
        return img
            .pixels()
            .map(|p| {
                rgb_luma(
                    f64::from(p.0[0]) / 255.0,
                    f64::from(p.0[1]) / 255.0,
                    f64::from(p.0[2]) / 255.0,
                )
            })
            .collect();
    }
    let sw = w.min(GRID_W);
    let sh = h.min(GRID_H);
    let mut samples = Vec::with_capacity((sw as usize).saturating_mul(sh as usize));
    for gy in 0..sh {
        let py = ((u64::from(gy) * 2 + 1) * u64::from(h)) / (u64::from(sh) * 2);
        let y = u32::try_from(py.min(u64::from(h - 1))).unwrap_or(h - 1);
        for gx in 0..sw {
            let px = ((u64::from(gx) * 2 + 1) * u64::from(w)) / (u64::from(sw) * 2);
            let x = u32::try_from(px.min(u64::from(w - 1))).unwrap_or(w - 1);
            let p = img.get_pixel(x, y).0;
            samples.push(rgb_luma(
                f64::from(p[0]) / 255.0,
                f64::from(p[1]) / 255.0,
                f64::from(p[2]) / 255.0,
            ));
        }
    }
    samples
}

fn apply_eye_patches(img: &mut RgbaImage, eye_patches: &[EyePatchZone]) {
    let (w, h) = img.dimensions();
    if w == 0 || h == 0 {
        return;
    }
    let fw = f64::from(w);
    let fh = f64::from(h);
    for y in 0..h {
        let ny = (f64::from(y) + 0.5) / fh;
        for x in 0..w {
            let nx = (f64::from(x) + 0.5) / fw;
            if eye_patches.iter().any(|zone| zone.contains(nx, ny)) {
                *img.get_pixel_mut(x, y) = image::Rgba([0, 0, 0, 255]);
            }
        }
    }
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn scale_channel(value: u8, scale: f64) -> u8 {
    let s = if scale.is_finite() {
        scale.clamp(0.0, 1.0)
    } else {
        0.0
    };
    (f64::from(value) * s).round().clamp(0.0, 255.0) as u8
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumap_core::made::safety::{
        StepLevel, MAX_FLASHES_PER_SECOND, MAX_WHITE_LUMA, SLOW_FRAME_TRIGGER,
        SOFTENED_FLASH_LABEL, SOFTENED_FLASH_WHY, SOFTENED_WHITE_LABEL,
    };
    use lumap_core::project::{demo_project, Source, SourceKind};
    use lumap_sources::SourceSet;
    use std::path::Path;

    fn solid_img(w: u32, h: u32, rgba: [u8; 4]) -> RgbaImage {
        RgbaImage::from_pixel(w, h, image::Rgba(rgba))
    }

    #[test]
    fn fifteen_hz_rgba_strobe_is_capped_at_three_flashes_per_second() {
        let mut stage = OutputSafetyStage::default();
        let fps = 120_u32;
        let mut rising_times = Vec::new();
        let mut prev_high = false;
        let mut saw_flash_mark = false;

        for i in 0..(fps * 3) {
            let t = f64::from(i) / f64::from(fps);
            let on = (t * 15.0).rem_euclid(1.0) < 0.5;
            let mut img = solid_img(
                16,
                16,
                if on {
                    [255, 255, 255, 255]
                } else {
                    [0, 0, 0, 255]
                },
            );
            let report = stage.apply_rgba(&mut img, t, 4.0, false, OutputOrigin::MadeOrShared, &[]);
            if report.flash.softened {
                saw_flash_mark = true;
                assert!(report
                    .marks
                    .iter()
                    .any(|m| m.label == SOFTENED_FLASH_LABEL && m.why == SOFTENED_FLASH_WHY));
            }
            let mean = f64::from(img.get_pixel(8, 8).0[0]) / 255.0;
            let high = mean > 0.4;
            if high && !prev_high {
                rising_times.push(t);
            }
            prev_high = high;
        }

        assert!(saw_flash_mark, "expected flash limiter mark");
        for (idx, &start) in rising_times.iter().enumerate() {
            let in_window = rising_times[idx..]
                .iter()
                .take_while(|&&end| end - start < 1.0 - 1e-9)
                .count();
            assert!(
                in_window <= MAX_FLASHES_PER_SECOND,
                "measured {in_window} flashes in 1 s starting at {start:.3} s"
            );
        }
    }

    #[test]
    fn white_cap_and_eye_patches_enforce_owner_vs_made_rules() {
        let policy = SafetyPolicy::new_show()
            .with_owner_white_cap(true)
            .with_owner_fast_strobe(true);
        let mut stage = OutputSafetyStage::new(policy, DEFAULT_BUDGET_MS);
        let patch = EyePatchZone {
            cx: 0.5,
            cy: 0.5,
            rx: 0.15,
            ry: 0.15,
        };

        let mut made = solid_img(32, 32, [255, 255, 255, 255]);
        let made_rep = stage.apply_rgba(
            &mut made,
            0.0,
            4.0,
            false,
            OutputOrigin::MadeOrShared,
            &[patch],
        );
        assert!(made_rep.white_cap.softened);
        assert!(made_rep
            .marks
            .iter()
            .any(|m| m.label == SOFTENED_WHITE_LABEL));
        assert!(made_rep.eye_patches_on);
        let corner = made.get_pixel(0, 0).0;
        let corner_luma = f64::from(corner[0]) / 255.0;
        assert!(
            corner_luma <= MAX_WHITE_LUMA + 1.0 / 255.0,
            "corner must be capped: {corner:?}"
        );
        assert_eq!(made.get_pixel(16, 16).0, [0, 0, 0, 255]);

        let mut builtin = solid_img(32, 32, [255, 255, 255, 255]);
        let builtin_rep = stage.apply_rgba(
            &mut builtin,
            0.5,
            4.0,
            false,
            OutputOrigin::BuiltIn,
            &[patch],
        );
        assert!(!builtin_rep.white_cap.softened);
        assert!(builtin_rep.eye_patches_on);
        assert_eq!(builtin.get_pixel(0, 0).0, [255, 255, 255, 255]);
        assert_eq!(builtin.get_pixel(16, 16).0, [0, 0, 0, 255]);
    }

    #[test]
    fn render_safe_obeys_scene_blackout_and_steps_down_slow_shaders() {
        let mut p = demo_project();
        for o in &mut p.outputs {
            o.width = 32;
            o.height = 18;
        }
        p.sources.push(Source {
            id: "bright".into(),
            kind: SourceKind::Solid {
                color: [1.0, 1.0, 1.0, 1.0],
            },
        });
        p.surfaces[0].source = "bright".into();
        p.surfaces[0].opacity = 1.0;
        p.surfaces[0].level = 1.0;
        p.blackout = true;
        let (mut sources, errs) = SourceSet::open(&p, Path::new("."));
        assert!(errs.is_empty());
        sources.poll();
        let scene = Scene::build(&p, "left", &sources, 4)
            .unwrap_or_else(|e| panic!("scene build failed: {e}"));

        let mut stage = OutputSafetyStage::default();
        let (img, rep) = render_safe(
            &scene,
            &mut stage,
            0.0,
            4.0,
            OutputOrigin::MadeOrShared,
            &[],
        );
        assert!(rep.blacked_out);
        assert!(rep.eye_patches_on);
        assert!(img.pixels().all(|px| px.0 == [0, 0, 0, 255]));

        let mut frame = solid_img(16, 16, [100, 100, 100, 255]);
        for i in 0..SLOW_FRAME_TRIGGER {
            let _ = stage.apply_rgba(
                &mut frame,
                f64::from(i) * 0.02,
                15.0,
                false,
                OutputOrigin::MadeOrShared,
                &[],
            );
        }
        assert_eq!(stage.frame_guard().level(), StepLevel::HalfRes);
        assert_eq!(stage.frame_guard().eased_dimensions(640, 360), (320, 180));
        assert!(stage.frame_guard().level().notice().is_some());
    }
}
