//! Pure directional room sound model: where a sound sits around the listener (`Place`),
//! which speakers are in the room (`Layout`), how much each speaker carries (`shares`), and
//! how a position on the mapped wall translates to a room place (`place_on_wall`).
//!
//! Everything here is pure math with no platform or audio backend dependencies.

use serde::{Deserialize, Serialize};
use std::f64::consts::{FRAC_PI_2, PI};

/// Brightness of a sound on the near wall, in Hz.
pub const NEAREST_HZ: f64 = 18_000.0;
/// Brightness of a sound at the far end of the scene, in Hz.
pub const FARTHEST_HZ: f64 = 1_500.0;
/// Loudness of a sound at the far end of the scene, relative to the near wall.
pub const FARTHEST_GAIN: f64 = 0.3;
/// How wide the mapped wall spans between stereo speakers (`1.0` reaches hard left/right).
pub const WALL_WIDTH: f64 = 0.8;
/// Loudness multiplier when a sounding object is hidden behind cover.
pub const HIDDEN_GAIN: f64 = 0.45;
/// Maximum brightness in Hz when a sounding object is hidden behind cover.
pub const HIDDEN_HZ: f64 = 900.0;
/// Standard stereo half-angle in degrees (`±30°`).
pub const STEREO_ANGLE_DEG: f64 = 30.0;
/// Angular gap in degrees above which neighbouring speakers do not pan at full power.
pub const GAP_THRESHOLD_DEG: f64 = 150.0;
/// Maximum amplitude dip at the midpoint of a `360°` angular gap.
const GAP_ATTEN_DEPTH: f64 = 0.35;

/// Where a sound is heard from relative to the listener in the middle of the room.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Place {
    /// Horizontal angle around the listener in degrees (`0` front centre, `+90` right,
    /// `±180` behind, `-90` left).
    #[serde(default)]
    pub round: f64,
    /// Distance away from the near wall (`0.0` near, `1.0` far down the hallway).
    #[serde(default)]
    pub far: f64,
    /// How wide the sound sits in the room (`0.0` a single point, `1.0` equal across all
    /// speakers).
    #[serde(default)]
    pub spread: f64,
}

impl Default for Place {
    fn default() -> Self {
        Self::center()
    }
}

impl Place {
    /// Creates a [`Place`] with explicit angle (`round` degrees), `far` (`0..=1`), and
    /// `spread` (`0..=1`).
    #[must_use]
    pub fn new(round: f64, far: f64, spread: f64) -> Self {
        Self { round, far, spread }.clamped()
    }

    /// Creates a point-source [`Place`] (`spread = 0.0`) at `round` degrees and `far` depth.
    #[must_use]
    pub fn at(round: f64, far: f64) -> Self {
        Self::new(round, far, 0.0)
    }

    /// Front centre on the near wall (`round = 0`, `far = 0`, `spread = 0`).
    #[must_use]
    pub const fn center() -> Self {
        Self {
            round: 0.0,
            far: 0.0,
            spread: 0.0,
        }
    }

    /// Normalises `round` into `[-180, 180)` and clamps `far` and `spread` into `0..=1`,
    /// replacing non-finite values safely.
    #[must_use]
    pub fn clamped(self) -> Self {
        let round = if self.round.is_finite() {
            wrap_signed_deg(self.round)
        } else {
            0.0
        };
        let far = if self.far.is_finite() {
            self.far.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let spread = if self.spread.is_finite() {
            self.spread.clamp(0.0, 1.0)
        } else {
            0.0
        };
        Self { round, far, spread }
    }
}

/// One physical speaker in a room [`Layout`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Speaker {
    /// Short speaker label (`"L"`, `"R"`, `"C"`, `"LS"`, `"RS"`, etc.).
    pub id: String,
    /// Angle around the listener in degrees (`0` front, `+90` right, `±180` behind, `-90` left).
    pub round_deg: f64,
}

impl Speaker {
    /// Creates a speaker with label `id` at `round_deg`.
    #[must_use]
    pub fn new(id: impl Into<String>, round_deg: f64) -> Self {
        Self {
            id: id.into(),
            round_deg: if round_deg.is_finite() {
                wrap_signed_deg(round_deg)
            } else {
                0.0
            },
        }
    }
}

/// Directional speaker layout of the room.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Layout {
    /// Ordered list of directional speakers corresponding to output channels `0..N`.
    pub speakers: Vec<Speaker>,
}

impl Default for Layout {
    fn default() -> Self {
        Self::stereo()
    }
}

impl Layout {
    /// Standard two-speaker stereo (`L` at `-30°`, `R` at `+30°`).
    #[must_use]
    pub fn stereo() -> Self {
        Self {
            speakers: vec![
                Speaker::new("L", -STEREO_ANGLE_DEG),
                Speaker::new("R", STEREO_ANGLE_DEG),
            ],
        }
    }

    /// Four-corner quadraphonic layout (`±45°`, `±135°`).
    #[must_use]
    pub fn quad() -> Self {
        Self {
            speakers: vec![
                Speaker::new("FL", -45.0),
                Speaker::new("FR", 45.0),
                Speaker::new("RR", 135.0),
                Speaker::new("RL", -135.0),
            ],
        }
    }

    /// Five directional surround channels (`L`, `R`, `C`, `LS`, `RS`) following ITU-R BS.775.
    #[must_use]
    pub fn surround_5_1() -> Self {
        Self {
            speakers: vec![
                Speaker::new("L", -30.0),
                Speaker::new("R", 30.0),
                Speaker::new("C", 0.0),
                Speaker::new("LS", -110.0),
                Speaker::new("RS", 110.0),
            ],
        }
    }

    /// Seven directional surround channels (`L`, `R`, `C`, `LS`, `RS`, `LB`, `RB`).
    #[must_use]
    pub fn surround_7_1() -> Self {
        Self {
            speakers: vec![
                Speaker::new("L", -30.0),
                Speaker::new("R", 30.0),
                Speaker::new("C", 0.0),
                Speaker::new("LS", -90.0),
                Speaker::new("RS", 90.0),
                Speaker::new("LB", -150.0),
                Speaker::new("RB", 150.0),
            ],
        }
    }

    /// Custom speaker layout from an arbitrary speaker list.
    #[must_use]
    pub fn custom(speakers: Vec<Speaker>) -> Self {
        Self { speakers }
    }

    /// Number of speaker channels in this layout.
    #[must_use]
    pub fn channels(&self) -> usize {
        self.speakers.len()
    }
}

/// Wraps an angle in degrees into `[-180.0, 180.0)`.
fn wrap_signed_deg(deg: f64) -> f64 {
    (deg + 180.0).rem_euclid(360.0) - 180.0
}

/// Wraps an angle in degrees into `[0.0, 360.0)`.
fn wrap_360(deg: f64) -> f64 {
    deg.rem_euclid(360.0)
}

/// Equal-power panning gains for `place` across `layout.speakers`.
///
/// Adjacent speakers around `place.round` share power with `cos`/`sin` equal-power weights so
/// `sum(g^2) == 1.0` away from large speaker gaps (`<= 150°`). When an angular gap exceeds
/// `150°` (such as behind the listener in stereo), attenuation dips smoothly across the gap
/// without stepping or jumping. `place.spread` blends smoothly in power toward equal energy
/// (`1 / sqrt(N)`) across all speakers.
#[must_use]
pub fn shares(place: Place, layout: &Layout) -> Vec<f64> {
    let n = layout.speakers.len();
    if n == 0 {
        return Vec::new();
    }
    if n == 1 {
        return vec![1.0];
    }

    let place = place.clamped();
    let mut ring: Vec<(usize, f64)> = layout
        .speakers
        .iter()
        .enumerate()
        .map(|(idx, s)| {
            let deg = if s.round_deg.is_finite() {
                wrap_360(s.round_deg)
            } else {
                0.0
            };
            (idx, deg)
        })
        .collect();
    ring.sort_by(|a, b| a.1.total_cmp(&b.1).then_with(|| a.0.cmp(&b.0)));

    let target = wrap_360(place.round);
    let mut point = vec![0.0_f64; n];
    let mut chosen = (0usize, 1usize, 0.0_f64, 360.0_f64);

    for i in 0..n {
        let next = (i + 1) % n;
        let a = ring[i].1;
        let b = ring[next].1;
        let span = if next == 0 { (b + 360.0) - a } else { b - a };
        let delta = wrap_360(target - a);
        if span > 1e-9 && delta <= span + 1e-9 {
            chosen = (ring[i].0, ring[next].0, delta.clamp(0.0, span), span);
            break;
        }
    }

    let (idx_a, idx_b, delta, span) = chosen;
    if span <= 1e-9 {
        point[idx_a] = 1.0;
    } else {
        let t = (delta / span).clamp(0.0, 1.0);
        let atten = gap_attenuation(span, t);
        point[idx_a] = (t * FRAC_PI_2).cos() * atten;
        point[idx_b] += (t * FRAC_PI_2).sin() * atten;
    }

    if place.spread <= 0.0 {
        return point;
    }

    let equal_p = 1.0 / n as f64;
    let s = place.spread;
    point
        .into_iter()
        .map(|g| ((1.0 - s) * (g * g) + s * equal_p).sqrt())
        .collect()
}

/// Smooth attenuation inside speaker gaps larger than [`GAP_THRESHOLD_DEG`], returning `1.0`
/// at both gap endpoints (`t = 0` and `t = 1`) with zero slope at the boundaries.
fn gap_attenuation(span: f64, t: f64) -> f64 {
    if span <= GAP_THRESHOLD_DEG {
        return 1.0;
    }
    let excess = ((span - GAP_THRESHOLD_DEG) / (360.0 - GAP_THRESHOLD_DEG)).clamp(0.0, 1.0);
    let dip = (t * PI).sin();
    1.0 - GAP_ATTEN_DEPTH * excess * dip * dip
}

/// Distance attenuation (`gain`) and brightness (`lowpass_hz`) for normalised depth `far`
/// (`0..=1`) and cover state `hidden`, matching [`crate::project::ambient_sound::hearing`].
#[must_use]
pub fn distance_hearing(far: f64, hidden: bool) -> (f64, f64) {
    let d = if far.is_finite() {
        far.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let mut gain = 1.0 - (1.0 - FARTHEST_GAIN) * d;
    let mut lowpass_hz = NEAREST_HZ * (FARTHEST_HZ / NEAREST_HZ).powf(d);
    if hidden {
        gain *= HIDDEN_GAIN;
        lowpass_hz = lowpass_hz.min(HIDDEN_HZ);
    }
    (gain, lowpass_hz)
}

/// Distance low-pass cutoff in Hz for normalised `far` (`0..=1`).
#[must_use]
pub fn lowpass_for_far(far: f64) -> f64 {
    distance_hearing(far, false).1
}

/// Maps normalised wall coordinates (`x` in `0..=1` left-to-right, `depth` in `0..=1`
/// near-to-far, `hidden` when occluded) into `(Place, gain, lowpass_hz)`.
///
/// The loudness (`gain`) and brightness (`lowpass_hz`) curves match
/// [`crate::project::ambient_sound::hearing`] so stereo shows maintain parity within `1 dB`.
#[must_use]
pub fn place_on_wall(x: f64, depth: f64, hidden: bool) -> (Place, f64, f64) {
    let x = if x.is_finite() {
        x.clamp(0.0, 1.0)
    } else {
        0.5
    };
    let d = if depth.is_finite() {
        depth.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let round = (x * 2.0 - 1.0) * WALL_WIDTH * STEREO_ANGLE_DEG;
    let (gain, lowpass_hz) = distance_hearing(d, hidden);
    (Place::at(round, d), gain, lowpass_hz)
}

#[cfg(test)]
#[allow(clippy::float_cmp)]
mod tests {
    use super::*;
    use crate::project::ambient_sound::hearing;

    fn six_ring() -> Layout {
        Layout::custom(
            (0..6)
                .map(|i| Speaker::new(format!("S{i}"), f64::from(i) * 60.0 - 150.0))
                .collect(),
        )
    }

    #[test]
    fn carrying_sound_360_degrees_is_smooth_and_constant_power_away_from_gaps() {
        let layouts = [Layout::stereo(), Layout::quad(), six_ring()];
        let steps = 360;
        for layout in &layouts {
            let mut prev: Option<Vec<f64>> = None;
            for step in 0..=steps {
                let deg = -180.0 + 360.0 * (f64::from(step) / f64::from(steps));
                let g = shares(Place::at(deg, 0.0), layout);
                assert_eq!(g.len(), layout.channels());
                let power: f64 = g.iter().map(|v| v * v).sum();
                if let Some(p) = &prev {
                    let max_jump = p
                        .iter()
                        .zip(&g)
                        .map(|(a, b)| (a - b).abs())
                        .fold(0.0_f64, f64::max);
                    assert!(
                        max_jump <= 0.05,
                        "layout {} ch jumped by {max_jump} at {deg} deg",
                        layout.channels()
                    );
                }
                // Away from wide back gaps (stereo rear arc > 150 deg), power stays within 1 dB.
                let in_stereo_back = layout.channels() == 2 && deg.abs() > STEREO_ANGLE_DEG;
                if in_stereo_back {
                    assert!(power > 0.4 && power <= 1.0001);
                } else {
                    let db = 10.0 * power.log10();
                    assert!(
                        db.abs() <= 1.0,
                        "layout {} ch power {db:.3} dB at {deg} deg",
                        layout.channels()
                    );
                }
                prev = Some(g);
            }
        }
    }

    #[test]
    fn spread_blends_smoothly_to_equal_energy_across_all_speakers() {
        for layout in [
            Layout::stereo(),
            Layout::quad(),
            Layout::surround_5_1(),
            Layout::surround_7_1(),
        ] {
            let n = layout.channels();
            let point = shares(Place::new(-24.0, 0.0, 0.0), &layout);
            let half = shares(Place::new(-24.0, 0.0, 0.5), &layout);
            let full = shares(Place::new(-24.0, 0.0, 1.0), &layout);
            let expected_equal = 1.0 / (n as f64).sqrt();
            for g in &full {
                assert!((g - expected_equal).abs() < 1e-9);
            }
            let p_half: f64 = half.iter().map(|v| v * v).sum();
            assert!((p_half - 1.0).abs() < 1e-9);
            assert!(half.iter().all(|&v| v > 0.0));
            assert!(point.iter().filter(|&&v| v > 1e-9).count() <= 2);
        }
    }

    #[test]
    fn place_on_wall_matches_hearing_within_one_db_on_stereo() {
        let stereo = Layout::stereo();
        for &x in &[0.0, 0.25, 0.5, 0.75, 1.0] {
            for &depth in &[0.0, 0.35, 0.7, 1.0] {
                for hidden in [false, true] {
                    let h = hearing(x, depth, hidden);
                    let (place, gain, lowpass_hz) = place_on_wall(x, depth, hidden);
                    let diff_db = 20.0 * (gain / h.gain).log10().abs();
                    assert!(diff_db <= 1.0, "gain diff {diff_db} dB");
                    assert!((lowpass_hz - h.lowpass_hz).abs() < 1e-6);

                    let g = shares(place, &stereo);
                    if x < 0.49 {
                        assert!(g[0] > g[1], "x={x} should favour left speaker: {g:?}");
                    } else if x > 0.51 {
                        assert!(g[1] > g[0], "x={x} should favour right speaker: {g:?}");
                    } else {
                        assert!((g[0] - g[1]).abs() < 1e-9);
                    }
                }
            }
        }
    }
}
