//! Persistent user settings for the optional Kinect depth sensor bridge.

use serde::{Deserialize, Serialize};

/// Default wall distance in meters when unset or non-finite.
pub const DEFAULT_WALL_DISTANCE_M: f32 = 2.2;
/// Minimum allowed wall distance in meters.
pub const MIN_WALL_DISTANCE_M: f32 = 0.5;
/// Maximum allowed wall distance in meters.
pub const MAX_WALL_DISTANCE_M: f32 = 8.0;
/// Minimum allowed Kinect v1 motor tilt angle in degrees.
pub const MIN_TILT_DEGREES: i8 = -27;
/// Maximum allowed Kinect v1 motor tilt angle in degrees.
pub const MAX_TILT_DEGREES: i8 = 27;

/// Whether lumap manages the optional Kinect bridge sidecar automatically.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KinectMode {
    /// Start the bridge automatically when a ready Kinect sensor is detected.
    #[default]
    Auto,
    /// Always keep the bridge enabled.
    On,
    /// Keep the bridge disabled (standard webcam tracking only).
    Off,
}

/// Which Kinect hardware generation the bridge should prefer.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KinectSensorChoice {
    /// Let the bridge detect the connected Kinect model automatically.
    #[default]
    Auto,
    /// Prefer Kinect v1 (Xbox 360).
    V1,
    /// Prefer Kinect v2 (Xbox One).
    V2,
}

/// Per-user persistent preferences for Kinect depth tracking.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct KinectSettings {
    /// Bridge activation policy (`auto`, `on`, or `off`).
    pub mode: KinectMode,
    /// Preferred sensor generation (`auto`, `v1`, or `v2`).
    pub sensor: KinectSensorChoice,
    /// Distance from the Kinect sensor to the wall in meters (`0.5..=8.0`).
    pub wall_distance_m: f32,
    /// Desired Kinect v1 motor tilt angle in degrees (`-27..=27`).
    pub tilt_degrees: i8,
}

impl Default for KinectSettings {
    fn default() -> Self {
        Self {
            mode: KinectMode::Auto,
            sensor: KinectSensorChoice::Auto,
            wall_distance_m: DEFAULT_WALL_DISTANCE_M,
            tilt_degrees: 0,
        }
    }
}

impl KinectSettings {
    /// Returns a copy with `wall_distance_m` clamped to `0.5..=8.0` (falling back to `2.2` when
    /// non-finite) and `tilt_degrees` clamped to `-27..=27`.
    #[must_use]
    pub fn clamped(&self) -> Self {
        let wall_distance_m = if self.wall_distance_m.is_finite() {
            self.wall_distance_m
                .clamp(MIN_WALL_DISTANCE_M, MAX_WALL_DISTANCE_M)
        } else {
            DEFAULT_WALL_DISTANCE_M
        };
        Self {
            mode: self.mode,
            sensor: self.sensor,
            wall_distance_m,
            tilt_degrees: self.tilt_degrees.clamp(MIN_TILT_DEGREES, MAX_TILT_DEGREES),
        }
    }
}

#[cfg(test)]
#[allow(clippy::float_cmp, clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_spec() {
        let cfg = KinectSettings::default();
        assert_eq!(cfg.mode, KinectMode::Auto);
        assert_eq!(cfg.sensor, KinectSensorChoice::Auto);
        assert_eq!(cfg.wall_distance_m, 2.2);
        assert_eq!(cfg.tilt_degrees, 0);
    }

    #[test]
    fn serde_roundtrip_and_partial_defaults() {
        let cfg = KinectSettings {
            mode: KinectMode::On,
            sensor: KinectSensorChoice::V1,
            wall_distance_m: 3.5,
            tilt_degrees: -12,
        };
        let encoded = toml::to_string(&cfg).unwrap();
        assert!(encoded.contains("mode = \"on\""));
        assert!(encoded.contains("sensor = \"v1\""));
        let decoded: KinectSettings = toml::from_str(&encoded).unwrap();
        assert_eq!(decoded, cfg);

        let partial: KinectSettings = toml::from_str("mode = \"off\"\n").unwrap();
        assert_eq!(partial.mode, KinectMode::Off);
        assert_eq!(partial.sensor, KinectSensorChoice::Auto);
        assert_eq!(partial.wall_distance_m, 2.2);
        assert_eq!(partial.tilt_degrees, 0);
    }

    #[test]
    fn clamped_bounds_wall_distance_and_tilt() {
        let low = KinectSettings {
            mode: KinectMode::On,
            sensor: KinectSensorChoice::V2,
            wall_distance_m: 0.1,
            tilt_degrees: -50,
        }
        .clamped();
        assert_eq!(low.wall_distance_m, 0.5);
        assert_eq!(low.tilt_degrees, -27);

        let high = KinectSettings {
            mode: KinectMode::Auto,
            sensor: KinectSensorChoice::Auto,
            wall_distance_m: 15.0,
            tilt_degrees: 45,
        }
        .clamped();
        assert_eq!(high.wall_distance_m, 8.0);
        assert_eq!(high.tilt_degrees, 27);

        for non_finite in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let safe = KinectSettings {
                wall_distance_m: non_finite,
                ..KinectSettings::default()
            }
            .clamped();
            assert_eq!(safe.wall_distance_m, 2.2);
        }
    }
}
