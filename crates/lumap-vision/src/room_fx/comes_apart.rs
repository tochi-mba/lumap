//! Complementary settings, safety guards, status copy, depth-release verification, and
//! measured point-budget helpers for *The room comes apart* ([`super::apart::RoomApart`]).
//!
//! Deliberately does **not** duplicate `RoomApart`'s point simulation, story, or drawing code.
//! Adds the pure-Rust contracts called out by `todo/room-comes-apart.md`:
//! - The three user-facing settings (`"How many points"`, `"How far they fly"`, `"How often"`)
//!   and their conversion to [`super::apart::ApartLook`].
//! - Pale-wall white cap, outer black-border check, and sliding 3 Hz flash limiting across
//!   landing transitions ([`LandingGuard`], [`enforce_frame_safety`]).
//! - Depth-ordered release schedule and pixel-exact home-landing verification
//!   ([`release_delay_secs`], [`verify_pixel_exact_home`]).
//! - Scan/moved status text and one-shot reveal trigger for `the-reveal-after-a-scan-is-amazing`
//!   ([`comes_apart_status`], [`RevealTrigger`]).
//! - Measured 8 ms point-budget helper at 640x360 (a third of 1920x1080) ([`point_budget_for_8ms`]).

use super::apart::{ApartLook, MOST_POINTS};
use crate::image::Rgba;
use std::collections::VecDeque;

/// Lowest value allowed on the `"How many points"` setting.
pub const MIN_POINTS: usize = 10_000;

/// Highest value allowed on the `"How many points"` setting before hardware measurement caps it.
pub const MAX_POINTS: usize = 100_000;

/// Minimum seconds over which points must settle back home (prevents landing flashes).
pub const MIN_LANDING_SECS: f32 = 0.5;

/// Maximum home-landing error (projector pixels) allowed for the pixel-exact landing invariant.
pub const MAX_HOME_ERROR_PX: f32 = 0.5;

/// Longest interval offered by `"How often"` (5 minutes in seconds).
pub const MAX_INTERVAL_SECS: f32 = 300.0;

/// Target frame budget at 640x360 (a third of 1920x1080), in milliseconds.
pub const TARGET_FRAME_MS: f64 = 8.0;

/// Maximum WCAG relative luminance allowed across a large bright area on pale walls.
pub const PALE_WALL_LUMA_CAP: f64 = 0.85;

/// Fraction of pixels above [`PALE_WALL_LUMA_CAP`] considered a large bright area.
pub const LARGE_AREA_SHARE: f64 = 0.25;

/// Minimum rising luminance step counted as a flash transition.
pub const MIN_FLASH_STEP: f64 = 0.15;

/// Maximum rising flash transitions allowed in any sliding 1-second window.
pub const MAX_FLASHES_PER_SECOND: usize = 3;

/// Plain label for the effect tile and command palette.
pub const EFFECT_TITLE: &str = "The room comes apart";

/// Plain label for the big moment triggered by the `E` key or `"Big moment now"`.
pub const BIG_MOMENT_LABEL: &str = "Come apart now";

/// Plain label for the `"How many points"` setting.
pub const POINTS_SETTING_LABEL: &str = "How many points";

/// Plain label for the `"How far they fly"` setting.
pub const DISTANCE_SETTING_LABEL: &str = "How far they fly";

/// Plain label for the `"How often"` setting.
pub const INTERVAL_SETTING_LABEL: &str = "How often";

/// Warning shown when the projector or camera moved after the room scan.
pub const MOVED_SCAN_WARNING: &str = "A projector or the camera has moved since the scan";

/// Missing-scan tile message.
pub const NEEDS_SCAN_LABEL: &str = "Needs a scan of the room";

/// Missing-scan button label.
pub const SCAN_BUTTON_LABEL: &str = "Scan the room";

/// Matching `LEAST_POINTS` inside `apart::mod` for mapping `ApartSettings` to `ApartLook`.
const APART_LEAST_POINTS: f32 = 3_000.0;

/// User-facing settings for *The room comes apart*.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ApartSettings {
    /// Point count requested (`MIN_POINTS..=MAX_POINTS`), clamped further by a measured cap.
    pub points: usize,
    /// Flight distance / wildness (`0.0..=1.0`).
    pub fly_distance: f32,
    /// Seconds between rounds (`0.0` = always running, up to [`MAX_INTERVAL_SECS`]).
    pub interval_secs: f32,
}

impl Default for ApartSettings {
    fn default() -> Self {
        Self {
            points: MOST_POINTS,
            fly_distance: 0.6,
            interval_secs: 30.0,
        }
    }
}

impl ApartSettings {
    /// Sanitises bounds, optionally capping `points` to a measured 8 ms limit.
    #[must_use]
    pub fn clamped(self, measured_cap: Option<usize>) -> Self {
        let cap = measured_cap.map_or(MAX_POINTS, |c| c.clamp(MIN_POINTS, MAX_POINTS));
        let fly = if self.fly_distance.is_finite() {
            self.fly_distance.clamp(0.0, 1.0)
        } else {
            0.5
        };
        let interval = if self.interval_secs.is_finite() {
            self.interval_secs.clamp(0.0, MAX_INTERVAL_SECS)
        } else {
            30.0
        };
        Self {
            points: self.points.clamp(MIN_POINTS, cap),
            fly_distance: fly,
            interval_secs: interval,
        }
    }

    /// Converts these settings into [`ApartLook`] for [`super::apart::RoomApart::render`].
    #[must_use]
    pub fn to_apart_look(
        self,
        measured_cap: Option<usize>,
        own_colours: bool,
        second: [f32; 3],
    ) -> ApartLook {
        let s = self.clamped(measured_cap);
        let span = (MOST_POINTS as f32 - APART_LEAST_POINTS).max(1.0);
        let amount = ((s.points as f32 - APART_LEAST_POINTS) / span).clamp(0.0, 1.0);
        let apart = if s.interval_secs <= 0.0 {
            16.0
        } else {
            s.interval_secs.clamp(8.0, 60.0)
        };
        ApartLook {
            wild: s.fly_distance,
            amount,
            own_colours,
            second,
            apart,
        }
    }
}

/// Computes the largest safe point count expected to stay within [`TARGET_FRAME_MS`] (8 ms)
/// at 640x360 from a real measured `(points, elapsed_ms)` run.
///
/// Returns `None` when the measurement is empty or non-finite so callers never mistake a guess
/// for a measurement.
#[must_use]
pub fn point_budget_for_8ms(measured_points: usize, elapsed_ms: f64) -> Option<usize> {
    if measured_points == 0 || !elapsed_ms.is_finite() || elapsed_ms <= 0.0 {
        return None;
    }
    let scale = TARGET_FRAME_MS / elapsed_ms;
    let raw = (measured_points as f64 * scale).floor();
    if !raw.is_finite() || raw <= 0.0 {
        return Some(MIN_POINTS);
    }
    let clamped = raw.clamp(MIN_POINTS as f64, MAX_POINTS as f64) as usize;
    // Round down to nearest 1,000 for a clean dial step.
    Some(((clamped / 1_000) * 1_000).max(MIN_POINTS))
}

/// Scan state used to decide whether the tile runs, asks for a scan, or shows a warning.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScanAlignment {
    /// No scan exists yet.
    Missing,
    /// Scan exists and projector/camera match it.
    Aligned,
    /// Scan exists, but the projector or camera moved since the scan.
    Moved,
}

/// Status outcome returned by [`comes_apart_status`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ApartStatus {
    /// Whether the effect can run right now.
    pub can_run: bool,
    /// Main status or warning message (never shown on the projector).
    pub message: Option<&'static str>,
    /// Optional button label beside `message`.
    pub action_label: Option<&'static str>,
}

/// Returns the plain-English tile/panel state for `alignment`.
///
/// Even when the projector or camera moved, the effect still runs with a warning.
#[must_use]
pub const fn comes_apart_status(alignment: ScanAlignment) -> ApartStatus {
    match alignment {
        ScanAlignment::Missing => ApartStatus {
            can_run: false,
            message: Some(NEEDS_SCAN_LABEL),
            action_label: Some(SCAN_BUTTON_LABEL),
        },
        ScanAlignment::Aligned => ApartStatus {
            can_run: true,
            message: None,
            action_label: None,
        },
        ScanAlignment::Moved => ApartStatus {
            can_run: true,
            message: Some(MOVED_SCAN_WARNING),
            action_label: None,
        },
    }
}

/// One-shot trigger allowing post-scan reveal code (`the-reveal-after-a-scan-is-amazing`) to
/// start *The room comes apart* for one projector without clicking its tile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RevealTrigger {
    pending_projector: Option<u32>,
}

impl RevealTrigger {
    /// Creates an idle trigger.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            pending_projector: None,
        }
    }

    /// Requests a reveal run on `projector_id`.
    pub fn request_for(&mut self, projector_id: u32) {
        self.pending_projector = Some(projector_id);
    }

    /// Consumes the pending reveal request, returning the target projector id once.
    pub fn take(&mut self) -> Option<u32> {
        self.pending_projector.take()
    }
}

/// Computes when a point at normalised depth `near_01` (`1.0` nearest, `0.0` far wall) leaves
/// during a release lasting `leave_span_secs`.
///
/// Guarantees nearer objects always leave before the far wall behind them.
#[must_use]
pub fn release_delay_secs(near_01: f32, leave_span_secs: f32, jitter_01: f32) -> f32 {
    let near = if near_01.is_finite() {
        near_01.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let span = if leave_span_secs.is_finite() {
        leave_span_secs.max(0.0)
    } else {
        0.0
    };
    let jitter = if jitter_01.is_finite() {
        jitter_01.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let ordered = 0.85 * (1.0 - near) + 0.15 * jitter;
    ordered * span
}

/// Result of checking whether resting points landed to the pixel on their home coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LandingCheck {
    /// True when every point sits within [`MAX_HOME_ERROR_PX`] of home.
    pub pixel_exact: bool,
    /// Number of points exceeding [`MAX_HOME_ERROR_PX`].
    pub stray_count: usize,
    /// Worst Euclidean error observed (pixels).
    pub max_error_px: f32,
}

/// Verifies every resting `(current, home)` point pair sits within half a projector pixel.
#[must_use]
pub fn verify_pixel_exact_home(points: &[([f32; 2], [f32; 2])]) -> LandingCheck {
    let mut stray_count = 0_usize;
    let mut max_error_px = 0.0_f32;
    for &(cur, home) in points {
        let ok =
            cur[0].is_finite() && cur[1].is_finite() && home[0].is_finite() && home[1].is_finite();
        let err = if ok {
            (cur[0] - home[0]).hypot(cur[1] - home[1])
        } else {
            f32::INFINITY
        };
        if err > MAX_HOME_ERROR_PX {
            stray_count += 1;
        }
        max_error_px = max_error_px.max(err);
    }
    LandingCheck {
        pixel_exact: stray_count == 0,
        stray_count,
        max_error_px,
    }
}

/// Report returned by [`enforce_frame_safety`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrameSafetyReport {
    /// Uniform brightness scale applied (`1.0` when untouched).
    pub scale_applied: f64,
    /// True when large pale-wall white capping softened the frame.
    pub white_capped: bool,
    /// True when the 3 Hz sliding-window flash guard softened the frame.
    pub flash_limited: bool,
    /// True when any non-black border pixel had to be cleared.
    pub border_cleared: bool,
    /// Resulting mean WCAG relative luminance (`0.0..=1.0`).
    pub mean_luma: f64,
}

/// Sliding-window safety guard preventing pale-wall whiteout and `> 3 Hz` landing flashes.
#[derive(Debug, Clone, Default)]
pub struct LandingGuard {
    rising_times: VecDeque<f64>,
    prev_luma: Option<f64>,
    last_time: Option<f64>,
    high: bool,
}

impl LandingGuard {
    /// Creates a new guard with empty flash history.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Clears stored transition times.
    pub fn reset(&mut self) {
        self.rising_times.clear();
        self.prev_luma = None;
        self.last_time = None;
        self.high = false;
    }

    /// Checks a requested landing duration against [`MIN_LANDING_SECS`].
    #[must_use]
    pub fn safe_landing_secs(requested: f32) -> f32 {
        if requested.is_finite() {
            requested.max(MIN_LANDING_SECS)
        } else {
            MIN_LANDING_SECS
        }
    }

    /// Applies black-border clearing, large-area pale-wall capping, and 3 Hz flash limiting to
    /// `frame` at explicit time `time_s`.
    pub fn apply(&mut self, time_s: f64, frame: &mut Rgba) -> FrameSafetyReport {
        let t = if time_s.is_finite() {
            time_s.max(0.0)
        } else {
            0.0
        };
        if self.last_time.is_some_and(|prev| t < prev) {
            self.reset();
        }
        self.last_time = Some(t);
        while self
            .rising_times
            .front()
            .is_some_and(|&old| t - old >= 1.0 - 1e-9)
        {
            self.rising_times.pop_front();
        }

        let border_cleared = clear_outer_border(frame);
        let (white_scale, mean_raw) = pale_wall_cap_scale(frame);
        let white_capped = white_scale < 1.0;
        let capped_mean = mean_raw * white_scale;

        let (flash_scale, flash_limited) = self.flash_factor(t, capped_mean);
        let scale_applied = (white_scale * flash_scale).clamp(0.0, 1.0);
        if scale_applied < 1.0 - 1e-6 {
            scale_rgb_inplace(frame, scale_applied);
        }
        FrameSafetyReport {
            scale_applied,
            white_capped,
            flash_limited,
            border_cleared,
            mean_luma: mean_raw * scale_applied,
        }
    }

    fn flash_factor(&mut self, t: f64, req: f64) -> (f64, bool) {
        let Some(prev) = self.prev_luma else {
            if req >= MIN_FLASH_STEP {
                self.rising_times.push_back(t);
                self.high = true;
            }
            self.prev_luma = Some(req);
            return (1.0, false);
        };
        let rising = !self.high && req - prev >= MIN_FLASH_STEP;
        if rising && self.rising_times.len() >= MAX_FLASHES_PER_SECOND {
            let factor = if req > 1e-9 {
                (prev / req).clamp(0.0, 1.0)
            } else {
                1.0
            };
            return (factor, true);
        }
        if rising {
            self.rising_times.push_back(t);
            self.high = true;
        } else if self.high && prev - req >= MIN_FLASH_STEP {
            self.high = false;
        }
        self.prev_luma = Some(req);
        (1.0, false)
    }
}

/// Applies a fresh one-frame check using `guard`.
pub fn enforce_frame_safety(
    guard: &mut LandingGuard,
    time_s: f64,
    frame: &mut Rgba,
) -> FrameSafetyReport {
    guard.apply(time_s, frame)
}

fn clear_outer_border(frame: &mut Rgba) -> bool {
    let (w, h) = (frame.width as usize, frame.height as usize);
    if w == 0 || h == 0 || frame.data.len() < w.saturating_mul(h).saturating_mul(4) {
        return false;
    }
    let mut cleared = false;
    for y in 0..h {
        for x in 0..w {
            if x == 0 || y == 0 || x + 1 == w || y + 1 == h {
                let off = (y * w + x) * 4;
                if frame.data[off] != 0
                    || frame.data[off + 1] != 0
                    || frame.data[off + 2] != 0
                    || frame.data[off + 3] != 0
                {
                    frame.data[off] = 0;
                    frame.data[off + 1] = 0;
                    frame.data[off + 2] = 0;
                    frame.data[off + 3] = 0;
                    cleared = true;
                }
            }
        }
    }
    cleared
}

fn pale_wall_cap_scale(frame: &Rgba) -> (f64, f64) {
    let pixels = frame.data.chunks_exact(4);
    let count = pixels.len();
    if count == 0 {
        return (1.0, 0.0);
    }
    let mut bright = 0_usize;
    let mut peak = 0.0_f64;
    let mut sum = 0.0_f64;
    for px in pixels {
        let luma = wcag_luma(px[0], px[1], px[2]);
        sum += luma;
        if luma > PALE_WALL_LUMA_CAP {
            bright += 1;
            peak = peak.max(luma);
        }
    }
    let mean = sum / count as f64;
    let share = bright as f64 / count as f64;
    let scale = if share > LARGE_AREA_SHARE && peak > PALE_WALL_LUMA_CAP {
        (PALE_WALL_LUMA_CAP / peak).clamp(0.0, 1.0)
    } else {
        1.0
    };
    (scale, mean)
}

fn scale_rgb_inplace(frame: &mut Rgba, scale: f64) {
    for px in frame.data.chunks_exact_mut(4) {
        px[0] = (f64::from(px[0]) * scale).round().clamp(0.0, 255.0) as u8;
        px[1] = (f64::from(px[1]) * scale).round().clamp(0.0, 255.0) as u8;
        px[2] = (f64::from(px[2]) * scale).round().clamp(0.0, 255.0) as u8;
    }
}

fn wcag_luma(r: u8, g: u8, b: u8) -> f64 {
    let lin = |c: u8| {
        let v = f64::from(c) / 255.0;
        if v <= 0.040_45 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid_rgba(w: u32, h: u32, rgb: [u8; 3]) -> Rgba {
        let mut data = Vec::with_capacity(w as usize * h as usize * 4);
        for _ in 0..(w * h) {
            data.extend_from_slice(&[rgb[0], rgb[1], rgb[2], 255]);
        }
        Rgba {
            width: w,
            height: h,
            data,
        }
    }

    #[test]
    #[allow(
        clippy::float_cmp,
        reason = "This fixture checks exact limits or preserved values."
    )]
    fn settings_clamp_to_measured_cap_and_map_to_apart_look() {
        let s = ApartSettings {
            points: 90_000,
            fly_distance: 1.8,
            interval_secs: -5.0,
        };
        let look = s.to_apart_look(Some(32_000), true, [0.2, 0.5, 1.0]);
        assert_eq!(look.wild, 1.0);
        assert!(look.amount < 0.8 && look.amount > 0.7);
        assert_eq!(point_budget_for_8ms(40_000, 16.0), Some(20_000));
        assert_eq!(point_budget_for_8ms(40_000, f64::NAN), None);
    }

    #[test]
    fn near_points_release_earlier_and_resting_points_land_to_the_pixel() {
        let near_t = release_delay_secs(0.95, 2.0, 0.5);
        let far_t = release_delay_secs(0.10, 2.0, 0.5);
        assert!(near_t < far_t);

        let good =
            verify_pixel_exact_home(&[([10.0, 20.0], [10.2, 20.1]), ([50.0, 60.0], [50.0, 60.0])]);
        assert!(good.pixel_exact);
        assert_eq!(good.stray_count, 0);

        let bad = verify_pixel_exact_home(&[([10.0, 20.0], [11.0, 20.0])]);
        assert!(!bad.pixel_exact);
        assert_eq!(bad.stray_count, 1);
    }

    #[test]
    fn status_and_reveal_trigger_match_todo_contract() {
        let missing = comes_apart_status(ScanAlignment::Missing);
        assert!(!missing.can_run);
        assert_eq!(missing.message, Some("Needs a scan of the room"));
        assert_eq!(missing.action_label, Some("Scan the room"));

        let moved = comes_apart_status(ScanAlignment::Moved);
        assert!(moved.can_run);
        assert_eq!(
            moved.message,
            Some("A projector or the camera has moved since the scan")
        );

        let mut reveal = RevealTrigger::new();
        reveal.request_for(2);
        assert_eq!(reveal.take(), Some(2));
        assert_eq!(reveal.take(), None);
    }

    #[test]
    #[allow(
        clippy::float_cmp,
        reason = "This fixture checks exact limits or preserved values."
    )]
    fn landing_guard_caps_pale_walls_clears_border_and_limits_flashes() {
        let mut guard = LandingGuard::new();
        assert_eq!(LandingGuard::safe_landing_secs(0.1), MIN_LANDING_SECS);

        let mut white = solid_rgba(16, 16, [255, 255, 255]);
        let r = enforce_frame_safety(&mut guard, 0.0, &mut white);
        assert!(r.white_capped);
        assert!(r.border_cleared);
        assert_eq!(&white.data[0..3], &[0, 0, 0]);
        assert!(r.mean_luma <= PALE_WALL_LUMA_CAP + 0.01);

        // Trigger 4 rapid bright pulses inside 1 second: 4th must be flash-limited.
        let mut limited = false;
        for i in 0..4 {
            let mut dark = solid_rgba(8, 8, [0, 0, 0]);
            let _ = guard.apply(0.10 + f64::from(i) * 0.20, &mut dark);
            let mut bright = solid_rgba(8, 8, [220, 220, 220]);
            let rep = guard.apply(0.18 + f64::from(i) * 0.20, &mut bright);
            limited |= rep.flash_limited;
        }
        assert!(limited);
    }
}
