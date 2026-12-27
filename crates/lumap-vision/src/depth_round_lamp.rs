//! Round the Lamp: moons orbiting a real object with depth occlusion, lamp-lit phases, and
//! pale-surface luminance caps (`depth-round-the-lamp`).
//!
//! Pure-Rust geometry and safety helpers:
//! - Classifies each moon as [`MoonDepth::Behind`], [`MoonDepth::Beside`], or
//!   [`MoonDepth::InFront`] relative to a mapped object's outline.
//! - Computes physically accurate phases with the lamp as the moons' sun: full when behind,
//!   quarter at the sides, and a dark disc with a bright rim (thin crescent) when crossing in
//!   front.
//! - Caps light inside the object's outline at [`PALE_LAMP_CAP`] (`1/3`) so pale lamps never
//!   blow out.
//! - Limits beat-swell pulses to `<= 3 Hz`.
//! - Gently pulls the orbit out of round toward located controller [`Lamps`].
//! - Computes the sideways parallax offset so a ring behind an object 15 cm off the wall shifts
//!   ~7 cm at a 25 degree viewing angle.

use crate::room_fx::Lamps;
use std::f32::consts::{PI, TAU};

/// Default number of orbiting moons (`3..=12`).
pub const DEFAULT_MOON_COUNT: usize = 7;
/// Default orbit radius multiple relative to the object's half-width (`1.2..=3.0`).
pub const DEFAULT_RING_MULT: f32 = 1.8;
/// Default orbit speed in revolutions per minute (`0.5..=8.0`).
pub const DEFAULT_TURNS_PER_MIN: f32 = 2.0;
/// Maximum light level allowed inside a pale object's outline (`1/3`).
pub const PALE_LAMP_CAP: f32 = 1.0 / 3.0;
/// Minimum interval (seconds) between beat-swell pulses to guarantee `<= 3 Hz`.
pub const MIN_BEAT_INTERVAL_SECS: f32 = 1.0 / 3.0;
/// Accessible label for the object selector.
pub const OBJECT_PICKER_LABEL: &str = "Object the moons circle";
/// Notice shown when no round surface has been picked yet.
pub const NO_OBJECT_MSG: &str = "Pick a surface for the moons to circle";
/// Quiet line shown when no room scan is available yet.
pub const NO_SCAN_MSG: &str = "Scan the room to let it use your shelf";

/// Target object silhouette (ellipse fallback plus optional polygon outline for cover).
#[derive(Debug, Clone, PartialEq)]
pub struct RoundObject {
    /// Centre `[x, y]` in pixels.
    pub center: [f32; 2],
    /// Horizontal semi-axis in pixels.
    pub radius_x: f32,
    /// Vertical semi-axis in pixels.
    pub radius_y: f32,
    /// Optional closed polygon outline (pixel space) used for exact occlusion.
    pub outline: Vec<[f32; 2]>,
}

impl RoundObject {
    /// Creates a circular target object centred at `center`.
    #[must_use]
    pub fn circle(center: [f32; 2], radius: f32) -> Self {
        let r = radius.max(1.0);
        Self {
            center,
            radius_x: r,
            radius_y: r,
            outline: Vec::new(),
        }
    }

    /// True when `p` lies inside the object's polygon outline (or ellipse when empty).
    #[must_use]
    pub fn contains_point(&self, p: [f32; 2]) -> bool {
        if !p[0].is_finite() || !p[1].is_finite() {
            return false;
        }
        if self.outline.len() >= 3 {
            return point_in_polygon(p, &self.outline);
        }
        let dx = (p[0] - self.center[0]) / self.radius_x.max(1.0);
        let dy = (p[1] - self.center[1]) / self.radius_y.max(1.0);
        dx * dx + dy * dy <= 1.0
    }
}

/// Depth position of a moon relative to the lamp/object it circles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoonDepth {
    /// Passing behind the object (occluded inside its outline).
    Behind,
    /// Out to the left or right side of the object.
    Beside,
    /// Crossing directly between the viewer and the object.
    InFront,
}

/// Illumination phase of a moon lit by the central lamp.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoonPhase {
    /// Behind the lamp: whole face toward the viewer is lit.
    Full,
    /// Mostly behind the lamp.
    Gibbous,
    /// Beside the lamp: half lit.
    Quarter,
    /// Crossing in front of the lamp: dark disc toward the viewer with a bright rim.
    Crescent,
}

/// Computed state for a single moon at one moment in its orbit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MoonState {
    /// Zero-based moon index.
    pub index: usize,
    /// Normalised orbit angle `[0, 2*PI)`.
    pub angle_rad: f32,
    /// Pixel position `[x, y]`.
    pub pos: [f32; 2],
    /// Relative depth (`-1.0` directly behind to `+1.0` directly in front).
    pub z: f32,
    /// Drawn moon radius in pixels.
    pub radius_px: f32,
    /// Depth category relative to the object.
    pub depth: MoonDepth,
    /// Visibility multiplier (`0.0` hidden behind the object outline, `1.0` visible).
    pub visible_fraction: f32,
    /// Lit phase with the lamp acting as the sun.
    pub phase: MoonPhase,
    /// Fraction of the viewer-facing disc illuminated (`0.0..=1.0`).
    pub lit_fraction: f32,
    /// Rim highlight strength (strongest when crossing in front as a dark disc).
    pub rim_strength: f32,
    /// Soft shadow cast onto the object surface when a moon crosses in front.
    pub shadow_pos: Option<[f32; 2]>,
    /// Light level multiplier strictly capped at [`PALE_LAMP_CAP`] over the object outline.
    pub intensity: f32,
}

/// Settings controlling **Round the Lamp**.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoundLampSettings {
    /// Number of moons (`3..=12`).
    pub moon_count: usize,
    /// Orbit radius multiplier relative to the object's half-width (`1.2..=3.0`).
    pub ring_mult: f32,
    /// Orbit speed in turns per minute (`0.5..=8.0`).
    pub turns_per_min: f32,
    /// Ring tilt angle in radians.
    pub tilt_rad: f32,
    /// Optional second counter-tilted ring.
    pub second_ring: bool,
    /// When true (for example, after midnight), moons tuck behind the lamp one by one.
    pub midnight_parked: bool,
}

impl Default for RoundLampSettings {
    fn default() -> Self {
        Self {
            moon_count: DEFAULT_MOON_COUNT,
            ring_mult: DEFAULT_RING_MULT,
            turns_per_min: DEFAULT_TURNS_PER_MIN,
            tilt_rad: 0.25,
            second_ring: false,
            midnight_parked: false,
        }
    }
}

/// Caps any requested glow level inside the object's outline so pale lamps never blow out.
#[must_use]
pub fn object_glow_level(requested: f32) -> f32 {
    if !requested.is_finite() {
        return 0.0;
    }
    requested.clamp(0.0, PALE_LAMP_CAP)
}

/// Computes the sideways parallax shift behind an object standing `off_wall_cm` off the wall
/// viewed from `view_angle_deg` degrees off-axis.
#[must_use]
pub fn parallax_offset_px(off_wall_cm: f32, view_angle_deg: f32, px_per_cm: f32) -> f32 {
    if !off_wall_cm.is_finite() || !view_angle_deg.is_finite() || !px_per_cm.is_finite() {
        return 0.0;
    }
    let rad = view_angle_deg.clamp(-75.0, 75.0).to_radians();
    off_wall_cm.max(0.0) * rad.tan() * px_per_cm.max(0.0)
}

/// Evaluates one moon at orbit angle `angle_rad` around `object`.
#[must_use]
pub fn sample_moon_at_angle(
    index: usize,
    object: &RoundObject,
    angle_rad: f32,
    tilt_rad: f32,
    ring_mult: f32,
    base_moon_r: f32,
) -> MoonState {
    let angle = angle_rad.rem_euclid(TAU);
    let rm = ring_mult.clamp(1.2, 3.0);
    let rx = object.radius_x.max(1.0) * rm;
    let ry = object.radius_y.max(1.0) * rm;
    let cos_a = angle.cos();
    let z = angle.sin();
    let x = object.center[0] + rx * cos_a;
    let y = object.center[1] + ry * tilt_rad.sin() * z;
    let pos = [x, y];
    let inside = object.contains_point(pos);

    let depth = if inside && z < -0.15 {
        MoonDepth::Behind
    } else if inside && z > 0.15 {
        MoonDepth::InFront
    } else {
        MoonDepth::Beside
    };
    let visible_fraction = if depth == MoonDepth::Behind { 0.0 } else { 1.0 };
    let lit_fraction = ((1.0 - z) * 0.5).clamp(0.0, 1.0);
    let phase = if lit_fraction >= 0.85 {
        MoonPhase::Full
    } else if lit_fraction >= 0.60 {
        MoonPhase::Gibbous
    } else if lit_fraction >= 0.35 {
        MoonPhase::Quarter
    } else {
        MoonPhase::Crescent
    };
    let perspective = 1.0 + z * 0.18;
    let rim_strength = if depth == MoonDepth::InFront {
        0.95
    } else {
        0.35 + (1.0 - lit_fraction) * 0.4
    };
    let shadow_pos = (depth == MoonDepth::InFront).then_some([x, y + base_moon_r * 0.6]);
    let intensity = if inside { PALE_LAMP_CAP } else { 0.65 };

    MoonState {
        index,
        angle_rad: angle,
        pos,
        z,
        radius_px: (base_moon_r.max(1.0) * perspective).max(1.0),
        depth,
        visible_fraction,
        phase,
        lit_fraction,
        rim_strength,
        shadow_pos,
        intensity,
    }
}

/// Stateful simulator enforcing `<= 3 Hz` beat swells, controller pull, and midnight parking.
#[derive(Debug, Clone, PartialEq)]
pub struct RoundLampSim {
    settings: RoundLampSettings,
    last_beat_t: Option<f32>,
    beat_swell: f32,
}

impl RoundLampSim {
    /// Creates a new simulator with clamped settings.
    #[must_use]
    pub fn new(settings: RoundLampSettings) -> Self {
        let clean = RoundLampSettings {
            moon_count: settings.moon_count.clamp(3, 12),
            ring_mult: settings.ring_mult.clamp(1.2, 3.0),
            turns_per_min: settings.turns_per_min.clamp(0.5, 8.0),
            ..settings
        };
        Self {
            settings: clean,
            last_beat_t: None,
            beat_swell: 0.0,
        }
    }

    /// Computes all moon states at `t_secs`, applying `<= 3 Hz` audio swell and controller pull.
    pub fn sample(
        &mut self,
        object: &RoundObject,
        t_secs: f32,
        band_energy: &[f32],
        align_on_phrase: bool,
        lamps: &Lamps,
    ) -> Vec<MoonState> {
        let t = if t_secs.is_finite() {
            t_secs.max(0.0)
        } else {
            0.0
        };
        let mean_band = if band_energy.is_empty() {
            0.0
        } else {
            let sum: f32 = band_energy
                .iter()
                .map(|&v| {
                    if v.is_finite() {
                        v.clamp(0.0, 1.0)
                    } else {
                        0.0
                    }
                })
                .sum();
            sum / u16::try_from(band_energy.len()).map_or(1.0, f32::from)
        };
        if mean_band > 0.65 {
            let allowed = self
                .last_beat_t
                .is_none_or(|prev| t - prev >= MIN_BEAT_INTERVAL_SECS);
            if allowed {
                self.last_beat_t = Some(t);
                self.beat_swell = 0.25;
            }
        } else {
            self.beat_swell = (self.beat_swell * 0.85).max(0.0);
        }

        let omega = self.settings.turns_per_min * TAU / 60.0;
        let base_r = (object.radius_x.min(object.radius_y) * 0.22).max(2.0);
        let n = self.settings.moon_count;
        let nf = u16::try_from(n).map_or(1.0, f32::from);
        let mut out = Vec::with_capacity(n);
        for i in 0..n {
            let idx_f = u16::try_from(i).map_or(0.0, f32::from);
            let angle = if self.settings.midnight_parked {
                1.5 * PI
            } else if align_on_phrase {
                t * omega
            } else {
                t * omega + idx_f * TAU / nf
            };
            let tilt = if self.settings.second_ring && !i.is_multiple_of(2) {
                -self.settings.tilt_rad
            } else {
                self.settings.tilt_rad
            };
            let band_val = band_energy
                .get(i % band_energy.len().max(1))
                .copied()
                .filter(|v| v.is_finite())
                .unwrap_or(0.0)
                .clamp(0.0, 1.0);
            let mut m = sample_moon_at_angle(
                i,
                object,
                angle,
                tilt,
                self.settings.ring_mult,
                base_r * (1.0 + band_val * 0.15 + self.beat_swell),
            );
            // Gentle pull toward the nearest located controller lamp.
            if let Some(lamp) = lamps.nearest(m.pos) {
                let dx = lamp.pos[0] - m.pos[0];
                let dy = lamp.pos[1] - m.pos[1];
                let pull = 0.08 * (1.0 - m.z.abs() * 0.3);
                m.pos[0] += dx * pull;
                m.pos[1] += dy * pull;
                if object.contains_point(m.pos) {
                    m.intensity = m.intensity.min(PALE_LAMP_CAP);
                }
            }
            out.push(m);
        }
        out
    }
}

fn point_in_polygon(p: [f32; 2], poly: &[[f32; 2]]) -> bool {
    let mut inside = false;
    let n = poly.len();
    for i in 0..n {
        let a = poly[i];
        let b = poly[(i + 1) % n];
        if (a[1] > p[1]) != (b[1] > p[1]) {
            let x_int = (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0];
            if p[0] < x_int {
                inside = !inside;
            }
        }
    }
    inside
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moon_orbits_beside_in_front_beside_behind_with_proper_phases() {
        let obj = RoundObject::circle([100.0, 100.0], 30.0);
        let right = sample_moon_at_angle(0, &obj, 0.0, 0.0, 1.8, 6.0);
        assert_eq!(right.depth, MoonDepth::Beside);
        assert_eq!(right.phase, MoonPhase::Quarter);
        assert!((right.visible_fraction - 1.0).abs() < 1e-6);

        let front = sample_moon_at_angle(0, &obj, 0.5 * PI, 0.0, 1.8, 6.0);
        assert_eq!(front.depth, MoonDepth::InFront);
        assert_eq!(front.phase, MoonPhase::Crescent);
        assert!(front.shadow_pos.is_some());
        assert!(front.intensity <= PALE_LAMP_CAP + 1e-6);

        let left = sample_moon_at_angle(0, &obj, PI, 0.0, 1.8, 6.0);
        assert_eq!(left.depth, MoonDepth::Beside);
        assert_eq!(left.phase, MoonPhase::Quarter);

        let back = sample_moon_at_angle(0, &obj, 1.5 * PI, 0.0, 1.8, 6.0);
        assert_eq!(back.depth, MoonDepth::Behind);
        assert_eq!(back.phase, MoonPhase::Full);
        assert!(back.visible_fraction.abs() < 1e-6);
    }

    #[test]
    fn object_light_never_exceeds_pale_lamp_cap() {
        assert!((object_glow_level(1.0) - PALE_LAMP_CAP).abs() < 1e-6);
        assert!((object_glow_level(0.2) - 0.2).abs() < 1e-6);
        assert!(object_glow_level(f32::NAN).abs() < 1e-6);
    }

    #[test]
    fn parallax_offset_matches_seven_cm_for_fifteen_cm_at_twenty_five_degrees() {
        let cm = parallax_offset_px(15.0, 25.0, 1.0);
        assert!((cm - 7.0).abs() < 0.05, "got {cm}");
    }

    #[test]
    fn midnight_parks_all_moons_behind_lamp_and_controller_pulls_ring() {
        let obj = RoundObject::circle([100.0, 100.0], 30.0);
        let mut parked = RoundLampSim::new(RoundLampSettings {
            midnight_parked: true,
            ..RoundLampSettings::default()
        });
        let moons = parked.sample(&obj, 10.0, &[], false, &Lamps::default());
        assert_eq!(moons.len(), DEFAULT_MOON_COUNT);
        assert!(moons.iter().all(|m| m.depth == MoonDepth::Behind));

        let mut free = RoundLampSim::new(RoundLampSettings::default());
        let plain = free.sample(&obj, 0.0, &[], false, &Lamps::default());
        let pulled = free.sample(&obj, 0.0, &[], false, &Lamps::one([220.0, 100.0], [1.0; 3]));
        assert!(pulled[0].pos[0] > plain[0].pos[0]);
    }

    #[test]
    fn beat_swell_respects_three_hz_and_copy_has_no_em_dashes() {
        let obj = RoundObject::circle([100.0, 100.0], 30.0);
        let mut sim = RoundLampSim::new(RoundLampSettings::default());
        let loud = [0.9; 7];
        let _ = sim.sample(&obj, 0.0, &loud, false, &Lamps::default());
        let first_t = sim.last_beat_t;
        let _ = sim.sample(&obj, 0.1, &loud, false, &Lamps::default());
        assert_eq!(sim.last_beat_t, first_t);
        let _ = sim.sample(&obj, 0.4, &loud, false, &Lamps::default());
        assert_eq!(sim.last_beat_t, Some(0.4));

        for s in [OBJECT_PICKER_LABEL, NO_OBJECT_MSG, NO_SCAN_MSG] {
            assert!(!s.contains('\u{2014}'));
        }
    }
}
