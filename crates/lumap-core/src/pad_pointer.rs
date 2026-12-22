//! Pure gyroscope controller pointer integration (trigger-gated aim, 2 s still calibration).
//!
//! Translates raw controller angular velocity (`gyro`, deg/s) and gravity vector (`accel`, g)
//! into normalised `[0, 1]` wall pointer coordinates:
//!
//! - Turning around world gravity moves horizontally (even when the controller is held tilted).
//! - Tilting up and down around the horizontal axis orthogonal to gravity moves vertically.
//! - While the aiming trigger is released, the spot holds still so the user can reposition.
//! - Clicking a stick (`L3`/`R3`) re-centres the spot to `[0.5, 0.5]`.
//! - Lying genuinely still on a table for `>= 2.0` seconds calibrates stationary gyro bias;
//!   hand motion never corrupts a calibrated bias.

use crate::arcade::player_rgb;
use crate::geom::{Homography, Vec2};
use std::collections::BTreeMap;

/// Default turn angle (degrees) that crosses the full width or height of the wall.
pub const DEFAULT_DEGREES_ACROSS_WALL: f64 = 30.0;
/// Minimum sensitivity slider setting (degrees).
pub const MIN_DEGREES_ACROSS_WALL: f64 = 10.0;
/// Maximum sensitivity slider setting (degrees).
pub const MAX_DEGREES_ACROSS_WALL: f64 = 90.0;
/// Continuous stillness required on a table before gyro bias calibrates (seconds).
pub const CALIBRATION_SECS: f64 = 2.0;

/// Maximum raw gyro rate (deg/s) accepted as lying on a table (allows typical MEMS bias).
const STILL_GYRO_MAX_DPS: f64 = 8.0;
/// Maximum gyro jitter (deg/s) around the running stationary mean while lying still.
const STILL_GYRO_JITTER_DPS: f64 = 1.5;
/// Minimum accelerometer magnitude (g) accepted as resting on a table.
const STILL_ACCEL_MIN_G: f64 = 0.85;
/// Maximum accelerometer magnitude (g) accepted as resting on a table.
const STILL_ACCEL_MAX_G: f64 = 1.15;
/// Maximum sample-to-sample accelerometer change (g) while resting on a table.
const STILL_ACCEL_DELTA_G: f64 = 0.03;
/// Sub-LSB angular noise deadband after bias subtraction (deg/s).
const DRIFT_DEADBAND_DPS: f64 = 0.005;

/// Calm status of the controller's stationary gyro bias calibration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CalibrationStatus {
    /// Not yet calibrated and currently moving or noisy.
    NeedsStillness,
    /// Lying still on a table, accumulating toward the 2 s calibration threshold.
    Calibrating,
    /// At least one 2 s still-on-table calibration has completed.
    Calibrated,
}

impl CalibrationStatus {
    /// Plain-English status text for the Paint inspector pill.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::NeedsStillness => "Set it down to steady it",
            Self::Calibrating => "Waiting for 2 s still on a table...",
            Self::Calibrated => "Calibrated",
        }
    }
}

/// Input sample for one step of [`PadPointer`] integration.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PadSample {
    /// Elapsed time since the previous sample, in seconds.
    pub dt: f64,
    /// Raw gyroscope `[pitch, yaw, roll]` in degrees per second.
    pub gyro: [f32; 3],
    /// Raw accelerometer `[x, y, z]` in g (gravity included, ~1 g at rest).
    pub accel: [f32; 3],
    /// True while the aiming trigger (`L2` or `R2`) is held down.
    pub trigger_down: bool,
    /// True while a stick click (`L3` or `R3`) is pressed to re-centre `[0.5, 0.5]`.
    pub center_pressed: bool,
}

/// A controller's aimed spot on the wall, coloured to match its player lightbar.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PadSpot {
    /// Zero-based controller / player index (`0`, `1`, ...).
    pub pad_index: usize,
    /// Normalised `[x, y]` coordinates on the wall (`0..=1`).
    pub pos: [f64; 2],
    /// True while the aiming trigger is held down (actively drawing/grabbing).
    pub trigger_down: bool,
    /// Canonical player RGB colour from `crate::arcade::players`.
    pub rgb: [u8; 3],
    /// [`PadPointer::recentred`] of its pointer: a change means the spot was put there, not
    /// moved there, so nothing is drawn on the way.
    pub recentred: u32,
}

impl PadSpot {
    /// Builds a spot for controller `pad_index` using its canonical player lightbar colour.
    #[must_use]
    pub fn for_pad(pad_index: usize, pos: [f64; 2], trigger_down: bool) -> Self {
        let seat = u8::try_from(pad_index.saturating_add(1)).unwrap_or(u8::MAX);
        Self {
            pad_index,
            pos,
            trigger_down,
            rgb: player_rgb(seat),
            recentred: 0,
        }
    }
}

/// State machine translating controller angular velocity into normalised wall pointer coordinates.
#[derive(Debug, Clone, PartialEq)]
pub struct PadPointer {
    /// Normalised `[x, y]` pointer coordinates on the wall (`0..1`).
    pub pos: [f64; 2],
    /// Sensitivity: degrees of turn required to cross the wall (default `30.0`).
    pub degrees_across_wall: f64,
    /// Estimated stationary gyro bias `[pitch, yaw, roll]` in deg/s.
    pub bias: [f64; 3],
    /// Accumulated seconds stationary on a table for bias calibration.
    pub still_secs: f64,
    /// True once at least one 2 s still calibration completed.
    pub calibrated: bool,
    /// How many times the spot was put back in the middle.
    pub recentred: u32,
    bias_sum: [f64; 3],
    bias_secs: f64,
    last_accel: Option<[f64; 3]>,
    prev_center: bool,
}

impl Default for PadPointer {
    fn default() -> Self {
        Self {
            pos: [0.5, 0.5],
            degrees_across_wall: DEFAULT_DEGREES_ACROSS_WALL,
            bias: [0.0; 3],
            still_secs: 0.0,
            calibrated: false,
            recentred: 0,
            bias_sum: [0.0; 3],
            bias_secs: 0.0,
            last_accel: None,
            prev_center: false,
        }
    }
}

impl PadPointer {
    /// Creates a pointer centred at `[0.5, 0.5]` with the default `30°` wall span.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a pointer with a custom `degrees_across_wall` clamped to `10..=90`.
    #[must_use]
    pub fn with_degrees(degrees: f64) -> Self {
        let mut p = Self::new();
        p.set_degrees_across_wall(degrees);
        p
    }

    /// Sets `degrees_across_wall`, clamped to `10.0..=90.0` (falling back to `30.0` if non-finite).
    pub fn set_degrees_across_wall(&mut self, degrees: f64) {
        self.degrees_across_wall = clamp_degrees(degrees);
    }

    /// Re-centres the spot to `[0.5, 0.5]`.
    pub fn recenter(&mut self) {
        self.pos = [0.5, 0.5];
        self.recentred = self.recentred.wrapping_add(1);
    }

    /// Current calm calibration status.
    #[must_use]
    pub fn status(&self) -> CalibrationStatus {
        if self.calibrated {
            CalibrationStatus::Calibrated
        } else if self.still_secs > 0.0 {
            CalibrationStatus::Calibrating
        } else {
            CalibrationStatus::NeedsStillness
        }
    }

    /// Plain-English calibration status text (`"Calibrated"`, `"Waiting for 2 s still on a table..."`,
    /// or `"Set it down to steady it"`).
    #[must_use]
    pub fn status_text(&self) -> &'static str {
        self.status().label()
    }

    /// Progress toward the 2 s still-on-table calibration (`0.0..=1.0`).
    #[must_use]
    pub fn calibration_progress(&self) -> f64 {
        if self.calibrated {
            1.0
        } else {
            (self.still_secs / CALIBRATION_SECS).clamp(0.0, 1.0)
        }
    }

    /// Advances the pointer directly over the normalised `[0, 1]` wall picture.
    pub fn step(&mut self, sample: PadSample) -> [f64; 2] {
        self.step_mapped(sample, |_, delta| delta)
    }

    /// Advances the pointer using `map_delta(pos, wall_delta) -> proj_delta` so an angled or
    /// scanned wall moves evenly in physical metres.
    pub fn step_mapped(
        &mut self,
        sample: PadSample,
        map_delta: impl Fn([f64; 2], [f64; 2]) -> [f64; 2],
    ) -> [f64; 2] {
        if sample.center_pressed && !self.prev_center {
            self.recenter();
        }
        self.prev_center = sample.center_pressed;

        let dt = if sample.dt.is_finite() && sample.dt > 0.0 {
            sample.dt
        } else {
            0.0
        };
        if dt > 0.0 {
            self.update_calibration(dt, sample.gyro, sample.accel);
        }

        if !sample.trigger_down || dt == 0.0 {
            return self.pos;
        }

        let span = clamp_degrees(self.degrees_across_wall);
        let wall_delta = motion_delta(sample.gyro, sample.accel, self.bias, dt, span);
        if wall_delta == [0.0, 0.0] {
            return self.pos;
        }

        let d = map_delta(self.pos, wall_delta);
        let dx = if d[0].is_finite() { d[0] } else { 0.0 };
        let dy = if d[1].is_finite() { d[1] } else { 0.0 };
        self.pos = [
            (self.pos[0] + dx).clamp(0.0, 1.0),
            (self.pos[1] + dy).clamp(0.0, 1.0),
        ];
        self.pos
    }

    fn update_calibration(&mut self, dt: f64, gyro: [f32; 3], accel: [f32; 3]) {
        let Some(g) = finite3(gyro) else {
            self.reset_still();
            return;
        };
        let Some(a) = finite3(accel) else {
            self.reset_still();
            return;
        };
        let a_len = vec_len(a);
        if !(STILL_ACCEL_MIN_G..=STILL_ACCEL_MAX_G).contains(&a_len) {
            self.reset_still();
            return;
        }
        if let Some(prev) = self.last_accel {
            let da = [a[0] - prev[0], a[1] - prev[1], a[2] - prev[2]];
            if vec_len(da) > STILL_ACCEL_DELTA_G {
                self.last_accel = Some(a);
                self.reset_still_keeping_accel();
                return;
            }
        }
        let g_len = vec_len(g);
        if g_len > STILL_GYRO_MAX_DPS {
            self.last_accel = Some(a);
            self.reset_still_keeping_accel();
            return;
        }
        if self.bias_secs > 0.0 {
            let mean = [
                self.bias_sum[0] / self.bias_secs,
                self.bias_sum[1] / self.bias_secs,
                self.bias_sum[2] / self.bias_secs,
            ];
            let dg = [g[0] - mean[0], g[1] - mean[1], g[2] - mean[2]];
            if vec_len(dg) > STILL_GYRO_JITTER_DPS {
                self.last_accel = Some(a);
                self.reset_still_keeping_accel();
                return;
            }
        }

        let had_prev = self.last_accel.is_some();
        self.last_accel = Some(a);
        if !had_prev && dt > 0.5 {
            // A single huge initial sample has no prior reading to prove stillness across `dt`.
            self.bias_sum = [g[0] * 0.01, g[1] * 0.01, g[2] * 0.01];
            self.bias_secs = 0.01;
            return;
        }
        self.still_secs += dt;
        // Cap averaging window at 30 s so thermal drift updates smoothly without overflow.
        if self.bias_secs >= 30.0 {
            let scale = 29.0 / self.bias_secs;
            self.bias_sum = [
                self.bias_sum[0] * scale + g[0] * dt,
                self.bias_sum[1] * scale + g[1] * dt,
                self.bias_sum[2] * scale + g[2] * dt,
            ];
            self.bias_secs = 29.0 + dt;
        } else {
            self.bias_sum = [
                self.bias_sum[0] + g[0] * dt,
                self.bias_sum[1] + g[1] * dt,
                self.bias_sum[2] + g[2] * dt,
            ];
            self.bias_secs += dt;
        }
        if self.still_secs >= CALIBRATION_SECS && self.bias_secs > 0.0 {
            self.bias = [
                self.bias_sum[0] / self.bias_secs,
                self.bias_sum[1] / self.bias_secs,
                self.bias_sum[2] / self.bias_secs,
            ];
            self.calibrated = true;
        }
    }

    fn reset_still(&mut self) {
        self.last_accel = None;
        self.reset_still_keeping_accel();
    }

    fn reset_still_keeping_accel(&mut self) {
        self.still_secs = 0.0;
        self.bias_sum = [0.0; 3];
        self.bias_secs = 0.0;
    }
}

/// Manages independent [`PadPointer`] states for multiple controllers (`0`, `1`, ...).
#[derive(Debug, Clone, PartialEq)]
pub struct PadPointerBank {
    /// Per-pad pointer states keyed by zero-based controller index.
    pub pads: BTreeMap<usize, PadPointer>,
    /// Shared sensitivity (degrees across wall, `10..=90`, default `30.0`).
    pub degrees_across_wall: f64,
}

impl Default for PadPointerBank {
    fn default() -> Self {
        Self {
            pads: BTreeMap::new(),
            degrees_across_wall: DEFAULT_DEGREES_ACROSS_WALL,
        }
    }
}

impl PadPointerBank {
    /// Sets `degrees_across_wall` across all existing and future pointers in the bank.
    pub fn set_degrees_across_wall(&mut self, degrees: f64) {
        let clamped = clamp_degrees(degrees);
        self.degrees_across_wall = clamped;
        for ptr in self.pads.values_mut() {
            ptr.set_degrees_across_wall(clamped);
        }
    }

    /// Steps controller `pad_index` and returns its coloured [`PadSpot`].
    pub fn step(&mut self, pad_index: usize, sample: PadSample) -> PadSpot {
        let degrees = self.degrees_across_wall;
        let ptr = self
            .pads
            .entry(pad_index)
            .or_insert_with(|| PadPointer::with_degrees(degrees));
        ptr.set_degrees_across_wall(degrees);
        let pos = ptr.step(sample);
        PadSpot {
            recentred: ptr.recentred,
            ..PadSpot::for_pad(pad_index, pos, sample.trigger_down)
        }
    }

    /// Pointer state for `pad_index`, if seen.
    #[must_use]
    pub fn get(&self, pad_index: usize) -> Option<&PadPointer> {
        self.pads.get(&pad_index)
    }
}

/// Maps a uniform wall-space step `wall_delta` into normalised projector coordinates `[0, 1]`
/// using `proj_to_wall` (projector UV `[0, 1]^2` -> uniform flat-wall units) and the wall's
/// characteristic span `[span_x, span_y]` across the projector frame.
#[must_use]
pub fn metric_homography_delta(
    proj_to_wall: &Homography,
    span: [f64; 2],
    pos: [f64; 2],
    wall_delta: [f64; 2],
) -> [f64; 2] {
    let p0 = Vec2::new(pos[0], pos[1]);
    let Some(w0) = proj_to_wall.map(p0) else {
        return wall_delta;
    };
    let w1 = Vec2::new(
        w0.x + wall_delta[0] * span[0],
        w0.y + wall_delta[1] * span[1],
    );
    let Some(p1) = proj_to_wall.unmap(w1) else {
        return wall_delta;
    };
    let out = [p1.x - p0.x, p1.y - p0.y];
    if out[0].is_finite() && out[1].is_finite() {
        out
    } else {
        wall_delta
    }
}

/// Projects bias-corrected angular velocity onto gravity-aligned horizontal yaw and orthogonal
/// vertical pitch, returning normalised `[dx, dy]` wall deltas.
#[must_use]
pub fn motion_delta(
    gyro: [f32; 3],
    accel: [f32; 3],
    bias: [f64; 3],
    dt: f64,
    degrees_across_wall: f64,
) -> [f64; 2] {
    let Some(g) = finite3(gyro) else {
        return [0.0, 0.0];
    };
    let omega = [
        deadband(g[0] - bias[0]),
        deadband(g[1] - bias[1]),
        deadband(g[2] - bias[2]),
    ];
    let up = gravity_up(accel);
    let right = horizontal_right(up);
    // Right-hand rule on DualSense/DS4/DSU (+X right, +Y up, +Z toward player):
    // turning right rotates negatively around +Y (up); tilting nose up rotates positively around +X (right).
    let yaw_right_dps = -(omega[0] * up[0] + omega[1] * up[1] + omega[2] * up[2]);
    let pitch_up_dps = omega[0] * right[0] + omega[1] * right[1] + omega[2] * right[2];
    let span = clamp_degrees(degrees_across_wall);
    [yaw_right_dps * dt / span, -pitch_up_dps * dt / span]
}

fn clamp_degrees(degrees: f64) -> f64 {
    if degrees.is_finite() {
        degrees.clamp(MIN_DEGREES_ACROSS_WALL, MAX_DEGREES_ACROSS_WALL)
    } else {
        DEFAULT_DEGREES_ACROSS_WALL
    }
}

fn finite3(v: [f32; 3]) -> Option<[f64; 3]> {
    let out = [f64::from(v[0]), f64::from(v[1]), f64::from(v[2])];
    out.iter().all(|x| x.is_finite()).then_some(out)
}

fn vec_len(v: [f64; 3]) -> f64 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

fn deadband(v: f64) -> f64 {
    if v.abs() < DRIFT_DEADBAND_DPS {
        0.0
    } else {
        v
    }
}

fn gravity_up(accel: [f32; 3]) -> [f64; 3] {
    let Some(a) = finite3(accel) else {
        return [0.0, 1.0, 0.0];
    };
    let len = vec_len(a);
    if len > 0.1 {
        [a[0] / len, a[1] / len, a[2] / len]
    } else {
        [0.0, 1.0, 0.0]
    }
}

fn horizontal_right(up: [f64; 3]) -> [f64; 3] {
    // Forward pointing vector is -Z = [0, 0, -1]; forward x up = [up.y, -up.x, 0].
    let raw = [up[1], -up[0], 0.0];
    let len = vec_len(raw);
    if len > 1e-4 {
        return [raw[0] / len, raw[1] / len, 0.0];
    }
    // Fallback when controller points nearly straight up or down: orthogonalise [1, 0, 0] vs up.
    let proj = [1.0 - up[0] * up[0], -up[0] * up[1], -up[0] * up[2]];
    let plen = vec_len(proj);
    if plen > 1e-4 {
        [proj[0] / plen, proj[1] / plen, proj[2] / plen]
    } else {
        [1.0, 0.0, 0.0]
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;
    use crate::arcade::PLAYER_COLOURS;

    #[test]
    fn turning_30_degrees_and_back_returns_within_1_percent() {
        let mut ptr = PadPointer::new();
        ptr.pos = [0.0, 0.5];
        // Turn right 30 deg across 60 frames (0.5 s at 60 deg/s), trigger held.
        for _ in 0..60 {
            ptr.step(PadSample {
                dt: 1.0 / 120.0,
                gyro: [0.0, -60.0, 0.0],
                accel: [0.0, 1.0, 0.0],
                trigger_down: true,
                center_pressed: false,
            });
        }
        assert!(
            (ptr.pos[0] - 1.0).abs() < 0.01,
            "across wall: {:?}",
            ptr.pos
        );
        // Turn back left 30 deg across 60 frames.
        for _ in 0..60 {
            ptr.step(PadSample {
                dt: 1.0 / 120.0,
                gyro: [0.0, 60.0, 0.0],
                accel: [0.0, 1.0, 0.0],
                trigger_down: true,
                center_pressed: false,
            });
        }
        assert!(ptr.pos[0].abs() < 0.01, "back to start: {:?}", ptr.pos);
        assert!((ptr.pos[1] - 0.5).abs() < 1e-9);
    }

    #[test]
    fn tilted_45_degrees_yaw_around_gravity_stays_horizontal() {
        let mut ptr = PadPointer::new();
        let s45 = std::f64::consts::FRAC_1_SQRT_2;
        // Rolled 45 deg right: gravity up reaction leans into (-x, +y).
        let accel = [-s45 as f32, s45 as f32, 0.0];
        // Pure rotation around world gravity at -30 deg/s (turning right).
        let gyro = [(30.0 * s45) as f32, (-30.0 * s45) as f32, 0.0];
        for _ in 0..50 {
            ptr.step(PadSample {
                dt: 0.01,
                gyro,
                accel,
                trigger_down: true,
                center_pressed: false,
            });
        }
        assert!(
            (ptr.pos[0] - 1.0).abs() < 1e-4,
            "30 deg * 0.5 s = 15 deg -> +0.5 from 0.5: {:?}",
            ptr.pos
        );
        assert!(
            (ptr.pos[1] - 0.5).abs() < 1e-6,
            "zero vertical cross-coupling when tilted 45 deg: {:?}",
            ptr.pos
        );
    }

    #[test]
    fn stationary_on_table_for_5_minutes_moves_zero() {
        let mut ptr = PadPointer::new();
        let start = ptr.pos;
        let bias = [0.45_f32, -0.82_f32, 0.19_f32];
        // 5 simulated minutes (300 s) at 50 Hz sitting motionless on a table.
        for _ in 0..(300 * 50) {
            ptr.step(PadSample {
                dt: 0.02,
                gyro: bias,
                accel: [0.0, 1.0, 0.0],
                trigger_down: false,
                center_pressed: false,
            });
        }
        assert!(ptr.calibrated, "calibrated after >= 2 s still");
        assert_eq!(ptr.pos, start, "zero drift while resting");
        // Even with trigger pulled while still on the table, bias is cancelled -> 0.0 drift.
        for _ in 0..1000 {
            ptr.step(PadSample {
                dt: 0.02,
                gyro: bias,
                accel: [0.0, 1.0, 0.0],
                trigger_down: true,
                center_pressed: false,
            });
        }
        assert_eq!(ptr.pos, start, "zero drift after calibration");
    }

    #[test]
    fn trigger_gates_aim_stick_recenters_and_hand_motion_does_not_calibrate() {
        let mut ptr = PadPointer::new();
        assert_eq!(ptr.status(), CalibrationStatus::NeedsStillness);
        // Active hand motion for 3 s must never calibrate.
        for i in 0..150 {
            let wobble = ((i as f32) * 0.4).sin() * 12.0;
            ptr.step(PadSample {
                dt: 0.02,
                gyro: [wobble, -15.0, 0.0],
                accel: [0.2, 0.95, 0.1],
                trigger_down: false,
                center_pressed: false,
            });
        }
        assert!(!ptr.calibrated);
        assert_eq!(ptr.status(), CalibrationStatus::NeedsStillness);
        assert_eq!(ptr.pos, [0.5, 0.5], "trigger up keeps spot still");

        // Move with trigger down, then click stick to re-centre.
        ptr.step(PadSample {
            dt: 0.5,
            gyro: [0.0, -15.0, 0.0],
            accel: [0.0, 1.0, 0.0],
            trigger_down: true,
            center_pressed: false,
        });
        assert!((ptr.pos[0] - 0.75).abs() < 1e-6);
        ptr.step(PadSample {
            dt: 0.02,
            gyro: [0.0, 0.0, 0.0],
            accel: [0.0, 1.0, 0.0],
            trigger_down: false,
            center_pressed: true,
        });
        assert_eq!(ptr.pos, [0.5, 0.5]);

        // Only 1.5 s still: calibrating, not yet calibrated.
        for _ in 0..75 {
            ptr.step(PadSample {
                dt: 0.02,
                gyro: [0.1, 0.2, 0.0],
                accel: [0.0, 1.0, 0.0],
                trigger_down: false,
                center_pressed: false,
            });
        }
        assert!(!ptr.calibrated);
        assert_eq!(ptr.status(), CalibrationStatus::Calibrating);
    }

    #[test]
    fn angled_wall_metric_homography_keeps_speed_even_and_reversible() {
        // Projector UV [0, 1]^2 sees an angled wall: left side spans taller wall height than right.
        let proj = [
            Vec2::new(0.0, 0.0),
            Vec2::new(1.0, 0.0),
            Vec2::new(1.0, 1.0),
            Vec2::new(0.0, 1.0),
        ];
        let wall = [
            Vec2::new(0.0, 0.0),
            Vec2::new(1.0, 0.2),
            Vec2::new(1.0, 0.8),
            Vec2::new(0.0, 1.0),
        ];
        let h = Homography::from_points(proj, wall).unwrap();
        let span = [1.0, 1.0];
        let mut ptr = PadPointer::new();
        ptr.pos = [0.05, 0.5];
        // Turn right 20 deg (stays inside [0, 1]), then 20 deg back left.
        for _ in 0..40 {
            ptr.step_mapped(
                PadSample {
                    dt: 1.0 / 60.0,
                    gyro: [0.0, -30.0, 0.0],
                    accel: [0.0, 1.0, 0.0],
                    trigger_down: true,
                    center_pressed: false,
                },
                |p, d| metric_homography_delta(&h, span, p, d),
            );
        }
        assert!(
            ptr.pos[0] > 0.5 && ptr.pos[0] < 0.99,
            "mid-wall: {:?}",
            ptr.pos
        );
        for _ in 0..40 {
            ptr.step_mapped(
                PadSample {
                    dt: 1.0 / 60.0,
                    gyro: [0.0, 30.0, 0.0],
                    accel: [0.0, 1.0, 0.0],
                    trigger_down: true,
                    center_pressed: false,
                },
                |p, d| metric_homography_delta(&h, span, p, d),
            );
        }
        assert!(
            (ptr.pos[0] - 0.05).abs() < 0.005 && (ptr.pos[1] - 0.5).abs() < 0.005,
            "reversible across angled wall: {:?}",
            ptr.pos
        );
    }

    #[test]
    fn multi_pad_bank_assigns_distinct_player_colours() {
        let mut bank = PadPointerBank::default();
        let s0 = bank.step(
            0,
            PadSample {
                dt: 0.5,
                gyro: [0.0, -15.0, 0.0],
                accel: [0.0, 1.0, 0.0],
                trigger_down: true,
                center_pressed: false,
            },
        );
        let s1 = bank.step(
            1,
            PadSample {
                dt: 0.5,
                gyro: [0.0, 15.0, 0.0],
                accel: [0.0, 1.0, 0.0],
                trigger_down: true,
                center_pressed: false,
            },
        );
        assert_eq!(s0.rgb, PLAYER_COLOURS[0]);
        assert_eq!(s1.rgb, PLAYER_COLOURS[1]);
        assert_ne!(s0.rgb, s1.rgb);
        assert!(s0.pos[0] > 0.7 && s1.pos[0] < 0.3);
    }
}
