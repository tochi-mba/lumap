//! Reusable pure-Rust compliance audit harness for mounted room effects.
//!
//! Complements the `#[cfg(test)]` photosafety suite in `kit_safety_tests.rs` by exposing
//! callable checks that can audit any rendered straight-alpha [`Rgba`] frame and
//! [`FadeEnvelope`] sequence at runtime, in integration tests, or from tools:
//!
//! - Border-black: nothing lights inside the projector reach margin.
//! - Clutter-keep: pixels marked keep-dark in [`Field`] stay dark.
//! - People-mask: pixels covered by a person in [`Gray`] stay dimmed.
//! - Peak-cap: no pixel hits un-tinted pure white or exceeds the configured channel peak.
//! - 2 s fade envelope: [`FadeEnvelope`] enters and exits smoothly without jumps or cuts.
//! - `cut_black()`: blackout clears the frame immediately without waiting for fade-out.
//!
//! This module does not draw effects and performs no heap-heavy image resampling; it inspects
//! finished frames directly against explicit [`AuditThresholds`].

use super::fx_kit::{FadeEnvelope, FADE_IN_SECS, FADE_OUT_SECS};
use crate::image::{Gray, Rgba};
use crate::room_fields::Field;
use lumap_core::project::PHOTOSAFE_FLASHES_PER_SECOND;

/// Names of the mounted room effect types exported from `room_fx/mod.rs`.
///
/// Kept here as a plain list for coverage accounting without coupling the audit harness to
/// every effect's constructor signature.
pub const MOUNTED_EFFECT_NAMES: &[&str] = &[
    // At play
    "Bounce",
    "MarbleRun",
    // Light and relief
    "RoomApart",
    "RoomArcs",
    "ChristmasRoom",
    "Kintsugi",
    "ShadowPortals",
    "Topography",
    // Physics and nature
    "Fireflies",
    "AcousticRipples",
    "Snowfall",
    "ShadowVines",
    "Waterfall",
    // Room wonders
    "Tide",
    "Blueprint",
    "LaserSweep",
    "Frost",
    "WindowLight",
    "Lanterns",
    "Peekaboo",
    "Cobwebs",
    "BlackHole",
    "Thunderstorm",
    "GlassLagoon",
];

/// Which room-effect kit invariant a [`CheckResult`] covers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InvariantKind {
    /// Projector edge margin remains dark.
    BorderBlack,
    /// Pixels flagged keep-dark in the room clutter field remain dark.
    ClutterKeep,
    /// Pixels covered by a person mask remain dimmed.
    PeopleMask,
    /// Brightest RGB channel stays capped and pure un-tinted white is absent.
    PeakCap,
    /// Shared 2 s fade-in and fade-out envelope ramps smoothly with dark ends.
    FadeEnvelope2s,
    /// Blackout via [`FadeEnvelope::cut_black`] zeroes every byte immediately.
    CutBlack,
    /// Mean-brightness oscillation stays within the photosafe flash-rate cap.
    FlashRate,
}

impl InvariantKind {
    /// Short plain label for audit summaries.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::BorderBlack => "border-black",
            Self::ClutterKeep => "clutter-keep",
            Self::PeopleMask => "people-mask",
            Self::PeakCap => "peak-cap",
            Self::FadeEnvelope2s => "fade-2s",
            Self::CutBlack => "cut-black",
            Self::FlashRate => "flash-rate",
        }
    }
}

/// Configurable bounds used by the audit checks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AuditThresholds {
    /// Width in pixels of the dark border around all four edges.
    pub border_px: u32,
    /// Maximum allowed effective luminance (0.0..=1.0) inside the dark border.
    pub max_border_luma: f64,
    /// Maximum allowed effective luminance (0.0..=1.0) on keep-dark clutter pixels.
    pub max_clutter_luma: f64,
    /// Maximum allowed effective luminance (0.0..=1.0) inside the people mask.
    pub max_people_luma: f64,
    /// Maximum allowed value for any RGB channel on visible pixels (`alpha > 0`).
    pub max_peak_channel: u8,
    /// Maximum allowed share (0.0..=1.0) of visible pure-white `[255, 255, 255]` pixels.
    pub max_white_share: f64,
    /// Maximum allowed frame-to-frame delta in mean effective luminance during a fade.
    pub max_fade_step: f64,
    /// Sample rate in frames per second used when auditing [`FadeEnvelope`] transitions.
    pub fade_fps: u32,
    /// Expected fade-in duration in seconds (matches [`FADE_IN_SECS`]).
    pub fade_in_secs: f32,
    /// Expected fade-out duration in seconds (matches [`FADE_OUT_SECS`]).
    pub fade_out_secs: f32,
    /// Maximum allowed flashes per second across the frame.
    pub max_flashes_per_sec: usize,
}

impl Default for AuditThresholds {
    fn default() -> Self {
        Self {
            border_px: 2,
            max_border_luma: 0.0,
            max_clutter_luma: 0.0,
            max_people_luma: 0.02,
            max_peak_channel: 250,
            max_white_share: 0.0,
            max_fade_step: 0.06,
            fade_fps: 30,
            fade_in_secs: FADE_IN_SECS,
            fade_out_secs: FADE_OUT_SECS,
            max_flashes_per_sec: PHOTOSAFE_FLASHES_PER_SECOND as usize,
        }
    }
}

/// Outcome of a single invariant check.
#[derive(Debug, Clone, PartialEq)]
pub struct CheckResult {
    /// The invariant that was verified.
    pub invariant: InvariantKind,
    /// True when the measured value satisfies the limit (and no structural error occurred).
    pub passed: bool,
    /// Primary measured value for the invariant.
    pub measured: f64,
    /// Configured upper bound for the invariant.
    pub limit: f64,
    /// Short plain explanation of what passed or failed.
    pub detail: String,
}

/// Collected compliance results for one named room effect.
#[derive(Debug, Clone, PartialEq)]
pub struct AuditReport {
    /// Human-readable name of the audited room effect.
    pub effect_name: String,
    /// Every check executed for this effect.
    pub checks: Vec<CheckResult>,
}

impl AuditReport {
    /// Returns true when every executed check passed.
    #[must_use]
    pub fn all_passed(&self) -> bool {
        self.checks.iter().all(|c| c.passed)
    }

    /// Iterates over the checks that failed.
    pub fn failures(&self) -> impl Iterator<Item = &CheckResult> {
        self.checks.iter().filter(|c| !c.passed)
    }

    /// Formats a single-line plain summary suitable for test output or logs.
    #[must_use]
    pub fn summary(&self) -> String {
        let failed: Vec<&str> = self.failures().map(|c| c.invariant.label()).collect();
        if failed.is_empty() {
            format!("{}: PASS ({} checks)", self.effect_name, self.checks.len())
        } else {
            format!(
                "{}: FAIL ({}/{} failed: {})",
                self.effect_name,
                failed.len(),
                self.checks.len(),
                failed.join(", ")
            )
        }
    }
}

/// Effective WCAG relative luminance (0.0..=1.0) for a straight-alpha RGBA pixel.
#[must_use]
pub fn effective_luma(px: [u8; 4]) -> f64 {
    let alpha = f64::from(px[3]) / 255.0;
    if alpha <= 0.0 {
        return 0.0;
    }
    let linear = |c: u8| {
        let s = f64::from(c) / 255.0;
        if s <= 0.040_45 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    alpha * (0.2126 * linear(px[0]) + 0.7152 * linear(px[1]) + 0.0722 * linear(px[2]))
}

/// Mean effective luminance across all pixels of `frame`. Returns `0.0` for empty or malformed
/// buffers.
#[must_use]
pub fn mean_frame_luma(frame: &Rgba) -> f64 {
    if frame.data.is_empty() || !frame.is_consistent() {
        return 0.0;
    }
    let sum: f64 = frame
        .data
        .chunks_exact(4)
        .map(|px| effective_luma([px[0], px[1], px[2], px[3]]))
        .sum();
    sum / (frame.data.len() / 4) as f64
}

fn inconsistent_result(invariant: InvariantKind, limit: f64, reason: &str) -> CheckResult {
    CheckResult {
        invariant,
        passed: false,
        measured: f64::NAN,
        limit,
        detail: reason.to_owned(),
    }
}

/// Checks that every pixel within `border_px` of any frame edge stays at or below `max_luma`.
#[must_use]
pub fn check_border_black(frame: &Rgba, border_px: u32, max_luma: f64) -> CheckResult {
    if !frame.is_consistent() {
        return inconsistent_result(
            InvariantKind::BorderBlack,
            max_luma,
            "frame buffer length does not match dimensions",
        );
    }
    if border_px == 0 || frame.width == 0 || frame.height == 0 {
        return CheckResult {
            invariant: InvariantKind::BorderBlack,
            passed: true,
            measured: 0.0,
            limit: max_luma,
            detail: "no border pixels to inspect".to_owned(),
        };
    }

    let mut worst = 0.0_f64;
    let mut leaks = 0_usize;
    for y in 0..frame.height {
        let on_y = y < border_px || y + border_px >= frame.height;
        for x in 0..frame.width {
            let on_x = x < border_px || x + border_px >= frame.width;
            if !on_y && !on_x {
                continue;
            }
            let luma = effective_luma(frame.get(x, y));
            if luma > worst {
                worst = luma;
            }
            if luma > max_luma {
                leaks += 1;
            }
        }
    }
    let passed = leaks == 0 && worst <= max_luma;
    let detail = if passed {
        format!("all {border_px} px edge pixels <= {max_luma:.4}")
    } else {
        format!("Border pixels over the limit: {leaks} exceeded {max_luma:.4} (worst {worst:.4})")
    };
    CheckResult {
        invariant: InvariantKind::BorderBlack,
        passed,
        measured: worst,
        limit: max_luma,
        detail,
    }
}

/// Checks that pixels flagged keep-dark (`clutter_keep <= 0.0`) stay at or below `max_luma`.
///
/// Matches the convention of `RoomFields::clutter_keep` and `nature::apply_clutter_mask`.
#[must_use]
pub fn check_clutter_keep(frame: &Rgba, clutter_keep: &Field, max_luma: f64) -> CheckResult {
    if !frame.is_consistent()
        || clutter_keep.width != frame.width
        || clutter_keep.height != frame.height
        || clutter_keep.data.len() != frame.width as usize * frame.height as usize
    {
        return inconsistent_result(
            InvariantKind::ClutterKeep,
            max_luma,
            "clutter field dimensions do not match frame",
        );
    }

    let mut worst = 0.0_f64;
    let mut leaks = 0_usize;
    let mut checked = 0_usize;
    for (i, &keep) in clutter_keep.data.iter().enumerate() {
        if keep > 0.0 {
            continue;
        }
        checked += 1;
        let base = i * 4;
        let px = [
            frame.data[base],
            frame.data[base + 1],
            frame.data[base + 2],
            frame.data[base + 3],
        ];
        let luma = effective_luma(px);
        if luma > worst {
            worst = luma;
        }
        if luma > max_luma {
            leaks += 1;
        }
    }
    let passed = leaks == 0 && worst <= max_luma;
    let detail = if passed {
        format!("Keep-dark clutter pixels checked: {checked} at or below {max_luma:.4}")
    } else {
        format!("Keep-dark pixels leaking light: {leaks}/{checked} (worst {worst:.4})")
    };
    CheckResult {
        invariant: InvariantKind::ClutterKeep,
        passed,
        measured: worst,
        limit: max_luma,
        detail,
    }
}

/// Checks that pixels covered by a person (`people > 0`) stay at or below `max_luma`.
///
/// Matches the convention of `nature::Drive::people`.
#[must_use]
pub fn check_people_mask(frame: &Rgba, people: &Gray, max_luma: f64) -> CheckResult {
    if !frame.is_consistent()
        || !people.is_consistent()
        || people.width != frame.width
        || people.height != frame.height
    {
        return inconsistent_result(
            InvariantKind::PeopleMask,
            max_luma,
            "people mask dimensions do not match frame",
        );
    }

    let mut worst = 0.0_f64;
    let mut leaks = 0_usize;
    let mut covered = 0_usize;
    for (i, &mask) in people.data.iter().enumerate() {
        if mask == 0 {
            continue;
        }
        covered += 1;
        let base = i * 4;
        let px = [
            frame.data[base],
            frame.data[base + 1],
            frame.data[base + 2],
            frame.data[base + 3],
        ];
        let luma = effective_luma(px);
        if luma > worst {
            worst = luma;
        }
        if luma > max_luma {
            leaks += 1;
        }
    }
    let passed = leaks == 0 && worst <= max_luma;
    let detail = if passed {
        format!("Masked person pixels checked: {covered} at or below {max_luma:.4}")
    } else {
        format!("Masked person pixels over the limit: {leaks}/{covered} exceeded {max_luma:.4} (worst {worst:.4})")
    };
    CheckResult {
        invariant: InvariantKind::PeopleMask,
        passed,
        measured: worst,
        limit: max_luma,
        detail,
    }
}

/// Checks that visible pixels stay within `max_peak_channel` and do not exceed
/// `max_white_share` pure un-tinted white `[255, 255, 255]`.
#[must_use]
pub fn check_peak_cap(frame: &Rgba, max_peak_channel: u8, max_white_share: f64) -> CheckResult {
    if !frame.is_consistent() {
        return inconsistent_result(
            InvariantKind::PeakCap,
            f64::from(max_peak_channel),
            "frame buffer length does not match dimensions",
        );
    }

    let total_pixels = frame.data.len() / 4;
    let mut peak = 0_u8;
    let mut pure_white = 0_usize;
    for px in frame.data.chunks_exact(4) {
        if px[3] == 0 {
            continue;
        }
        let local_peak = px[0].max(px[1]).max(px[2]);
        if local_peak > peak {
            peak = local_peak;
        }
        if px[0] == 255 && px[1] == 255 && px[2] == 255 {
            pure_white += 1;
        }
    }
    let white_share = if total_pixels == 0 {
        0.0
    } else {
        pure_white as f64 / total_pixels as f64
    };
    let passed = peak <= max_peak_channel && white_share <= max_white_share;
    let detail = if passed {
        format!("peak {peak} <= {max_peak_channel}, pure-white share {white_share:.4}")
    } else {
        format!(
            "peak {peak} (limit {max_peak_channel}), pure-white pixels {pure_white} ({white_share:.4}, limit {max_white_share:.4})"
        )
    };
    CheckResult {
        invariant: InvariantKind::PeakCap,
        passed,
        measured: f64::from(peak),
        limit: f64::from(max_peak_channel),
        detail,
    }
}

/// Steps `envelope` through a full way-in and way-out cycle over `base_frame` and checks
/// dark endpoints, full brightness reached, and bounded frame-to-frame luminance steps.
#[must_use]
pub fn check_fade_envelope(
    envelope: &mut FadeEnvelope,
    base_frame: &Rgba,
    thresholds: &AuditThresholds,
) -> CheckResult {
    if !base_frame.is_consistent() || thresholds.fade_fps == 0 {
        return inconsistent_result(
            InvariantKind::FadeEnvelope2s,
            thresholds.max_fade_step,
            "invalid frame buffer or zero fade_fps",
        );
    }

    let dt = 1.0 / thresholds.fade_fps as f32;
    let in_steps = ((thresholds.fade_in_secs * thresholds.fade_fps as f32).ceil() as usize).max(1);
    let out_steps =
        ((thresholds.fade_out_secs * thresholds.fade_fps as f32).ceil() as usize).max(1);

    envelope.cut_black();
    let mut prev_luma = 0.0_f64;
    let mut max_step = 0.0_f64;
    let mut scratch = base_frame.clone();
    let mut reached_full = false;

    for _ in 0..=in_steps {
        let level = envelope.step(dt, true);
        if level >= 0.999 {
            reached_full = true;
        }
        scratch.data.copy_from_slice(&base_frame.data);
        envelope.apply(&mut scratch);
        let luma = mean_frame_luma(&scratch);
        let delta = (luma - prev_luma).abs();
        if delta > max_step {
            max_step = delta;
        }
        prev_luma = luma;
    }

    for _ in 0..=out_steps {
        let _ = envelope.step(dt, false);
        scratch.data.copy_from_slice(&base_frame.data);
        envelope.apply(&mut scratch);
        let luma = mean_frame_luma(&scratch);
        let delta = (luma - prev_luma).abs();
        if delta > max_step {
            max_step = delta;
        }
        prev_luma = luma;
    }

    let ended_dark = envelope.is_dark() && scratch.data.iter().all(|&b| b == 0);
    let passed = reached_full && ended_dark && max_step <= thresholds.max_fade_step;
    let detail = if passed {
        format!(
            "fade reached full, returned dark, max step {max_step:.4} <= {:.4}",
            thresholds.max_fade_step
        )
    } else {
        format!(
            "reached_full={reached_full}, ended_dark={ended_dark}, max step {max_step:.4} (limit {:.4})",
            thresholds.max_fade_step
        )
    };
    CheckResult {
        invariant: InvariantKind::FadeEnvelope2s,
        passed,
        measured: max_step,
        limit: thresholds.max_fade_step,
        detail,
    }
}

/// Checks that calling [`FadeEnvelope::cut_black`] on an active envelope drops it to dark and
/// zeroes every byte of the applied frame immediately.
#[must_use]
pub fn check_cut_black(envelope: &mut FadeEnvelope, base_frame: &Rgba) -> CheckResult {
    if !base_frame.is_consistent() {
        return inconsistent_result(
            InvariantKind::CutBlack,
            0.0,
            "frame buffer length does not match dimensions",
        );
    }

    let _ = envelope.step(FADE_IN_SECS, true);
    envelope.cut_black();
    let mut frame = base_frame.clone();
    envelope.apply(&mut frame);
    let non_zero = frame.data.iter().filter(|&&b| b != 0).count();
    let passed = envelope.is_dark() && non_zero == 0;
    let detail = if passed {
        "cut_black() dropped envelope to dark and zeroed all bytes".to_owned()
    } else {
        format!(
            "is_dark={}, remaining non-zero bytes={non_zero}",
            envelope.is_dark()
        )
    };
    CheckResult {
        invariant: InvariantKind::CutBlack,
        passed,
        measured: non_zero as f64,
        limit: 0.0,
        detail,
    }
}

/// Checks a sequence of mean frame luminances against `max_flashes_per_sec` at `fps`.
///
/// Counts luminance swings of at least `0.1` whose darker side is under `0.8`, matching the
/// transition rule in `kit_safety_tests.rs`.
#[must_use]
pub fn check_mean_flash_rate(
    mean_lumas: &[f64],
    fps: usize,
    max_flashes_per_sec: usize,
) -> CheckResult {
    if mean_lumas.is_empty() || fps == 0 {
        return CheckResult {
            invariant: InvariantKind::FlashRate,
            passed: fps > 0,
            measured: 0.0,
            limit: max_flashes_per_sec as f64,
            detail: if fps == 0 {
                "fps must be greater than zero".to_owned()
            } else {
                "no frames to inspect".to_owned()
            },
        };
    }

    let (mut low, mut high) = (mean_lumas[0], mean_lumas[0]);
    let mut rising = None;
    let mut turns = Vec::new();
    for (i, &v) in mean_lumas.iter().enumerate() {
        low = low.min(v);
        high = high.max(v);
        if rising != Some(true) && v - low >= 0.1 && low < 0.8 {
            rising = Some(true);
            high = v;
            turns.push(i);
        } else if rising != Some(false) && high - v >= 0.1 && v < 0.8 {
            rising = Some(false);
            low = v;
            turns.push(i);
        }
        match rising {
            Some(true) => low = v,
            Some(false) => high = v,
            None => {}
        }
    }

    let worst_transitions = turns
        .iter()
        .map(|i| turns.iter().filter(|t| (*i..i + fps).contains(t)).count())
        .max()
        .unwrap_or(0);
    let flashes = worst_transitions / 2;
    let passed = flashes <= max_flashes_per_sec;
    let detail = if passed {
        format!("{flashes} flashes/s <= {max_flashes_per_sec}")
    } else {
        format!("{flashes} flashes/s exceeded cap of {max_flashes_per_sec}")
    };
    CheckResult {
        invariant: InvariantKind::FlashRate,
        passed,
        measured: flashes as f64,
        limit: max_flashes_per_sec as f64,
        detail,
    }
}

/// Runs border-black, optional clutter-keep, optional people-mask, peak-cap, 2 s fade, and
/// `cut_black()` checks against a single rendered effect frame.
#[must_use]
pub fn audit_effect_frame(
    effect_name: &str,
    frame: &Rgba,
    clutter_keep: Option<&Field>,
    people: Option<&Gray>,
    thresholds: &AuditThresholds,
) -> AuditReport {
    let mut checks = Vec::with_capacity(6);
    checks.push(check_border_black(
        frame,
        thresholds.border_px,
        thresholds.max_border_luma,
    ));
    if let Some(clutter) = clutter_keep {
        checks.push(check_clutter_keep(
            frame,
            clutter,
            thresholds.max_clutter_luma,
        ));
    }
    if let Some(mask) = people {
        checks.push(check_people_mask(frame, mask, thresholds.max_people_luma));
    }
    checks.push(check_peak_cap(
        frame,
        thresholds.max_peak_channel,
        thresholds.max_white_share,
    ));
    let mut envelope =
        FadeEnvelope::with_durations(thresholds.fade_in_secs, thresholds.fade_out_secs);
    checks.push(check_fade_envelope(&mut envelope, frame, thresholds));
    checks.push(check_cut_black(&mut envelope, frame));

    AuditReport {
        effect_name: effect_name.to_owned(),
        checks,
    }
}

/// Audits a batch of named effect frames using shared optional masks and thresholds.
#[must_use]
pub fn audit_suite<'a>(
    entries: impl IntoIterator<Item = (&'a str, &'a Rgba)>,
    clutter_keep: Option<&Field>,
    people: Option<&Gray>,
    thresholds: &AuditThresholds,
) -> Vec<AuditReport> {
    entries
        .into_iter()
        .map(|(name, frame)| audit_effect_frame(name, frame, clutter_keep, people, thresholds))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn sample_compliant_scene() -> (Rgba, Field, Gray) {
        let (w, h) = (16_u32, 12_u32);
        let clutter = Field {
            width: w,
            height: h,
            data: (0..w * h)
                .map(|i| {
                    let x = i % w;
                    let y = i / w;
                    if (4..=6).contains(&x) && (4..=6).contains(&y) {
                        0.0
                    } else {
                        1.0
                    }
                })
                .collect(),
        };
        let people = Gray::from_fn(w, h, |x, y| {
            if (10..=12).contains(&x) && (4..=7).contains(&y) {
                255
            } else {
                0
            }
        });
        let frame = Rgba::from_fn(w, h, |x, y| {
            let in_border = x < 2 || x + 2 >= w || y < 2 || y + 2 >= h;
            let in_clutter = clutter.data[(y * w + x) as usize] <= 0.0;
            let in_people = people.get(x, y) > 0;
            if in_border || in_clutter || in_people {
                [0, 0, 0, 0]
            } else {
                [210, 175, 130, 220]
            }
        });
        (frame, clutter, people)
    }

    #[test]
    fn compliant_frame_passes_all_invariants() {
        let (frame, clutter, people) = sample_compliant_scene();
        let report = audit_effect_frame(
            "Fireflies",
            &frame,
            Some(&clutter),
            Some(&people),
            &AuditThresholds::default(),
        );
        assert!(report.all_passed(), "{}", report.summary());
        assert_eq!(report.checks.len(), 6);
        assert!(report.summary().starts_with("Fireflies: PASS"));
    }

    #[test]
    fn border_light_and_peak_white_violations_are_reported() {
        let (mut frame, clutter, people) = sample_compliant_scene();
        frame.set(0, 0, [180, 180, 180, 255]);
        frame.set(8, 6, [255, 255, 255, 255]);

        let report = audit_effect_frame(
            "RoomArcs",
            &frame,
            Some(&clutter),
            Some(&people),
            &AuditThresholds::default(),
        );
        assert!(!report.all_passed());
        let failed: HashSet<InvariantKind> = report.failures().map(|c| c.invariant).collect();
        assert!(failed.contains(&InvariantKind::BorderBlack));
        assert!(failed.contains(&InvariantKind::PeakCap));
    }

    #[test]
    fn clutter_and_people_mask_leaks_fail_with_details() {
        let (mut frame, clutter, people) = sample_compliant_scene();
        frame.set(5, 5, [120, 100, 80, 200]);
        frame.set(11, 5, [120, 100, 80, 200]);

        let clutter_res = check_clutter_keep(&frame, &clutter, 0.0);
        assert!(!clutter_res.passed);
        assert!(clutter_res.detail.contains("leaking"));

        let people_res = check_people_mask(&frame, &people, 0.02);
        assert!(!people_res.passed);
        assert!(people_res.detail.contains("exceeded"));
    }

    #[test]
    fn fade_envelope_two_second_ramp_and_cut_black_pass() {
        let (frame, _, _) = sample_compliant_scene();
        let thresholds = AuditThresholds::default();
        let mut envelope = FadeEnvelope::new();

        let fade_res = check_fade_envelope(&mut envelope, &frame, &thresholds);
        assert!(fade_res.passed, "{}", fade_res.detail);

        let cut_res = check_cut_black(&mut envelope, &frame);
        assert!(cut_res.passed, "{}", cut_res.detail);
    }

    #[test]
    fn mean_flash_rate_distinguishes_calm_from_strobe() {
        let calm: Vec<f64> = (0..90)
            .map(|i| 0.25 + 0.05 * (f64::from(i) * 0.1).sin())
            .collect();
        assert!(check_mean_flash_rate(&calm, 30, 3).passed);

        let strobe: Vec<f64> = (0..90)
            .map(|i: u32| if (i / 3).is_multiple_of(2) { 0.0 } else { 0.7 })
            .collect();
        let res = check_mean_flash_rate(&strobe, 30, 3);
        assert!(!res.passed);
        assert!(res.measured > 3.0);
    }

    #[test]
    fn audit_suite_flags_only_failing_effect() {
        let (good, clutter, people) = sample_compliant_scene();
        let mut bad = good.clone();
        bad.set(0, 1, [200, 180, 150, 255]);

        let reports = audit_suite(
            [("Lanterns", &good), ("Kintsugi", &bad)],
            Some(&clutter),
            Some(&people),
            &AuditThresholds::default(),
        );
        assert_eq!(reports.len(), 2);
        assert!(reports[0].all_passed());
        assert!(!reports[1].all_passed());
        assert_eq!(reports[1].effect_name, "Kintsugi");
    }

    #[test]
    fn mounted_effect_names_list_is_unique_and_non_empty() {
        let unique: HashSet<&str> = MOUNTED_EFFECT_NAMES.iter().copied().collect();
        assert!(!MOUNTED_EFFECT_NAMES.is_empty());
        assert_eq!(unique.len(), MOUNTED_EFFECT_NAMES.len());
    }
}
