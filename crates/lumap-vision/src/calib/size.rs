//! Real-world room scale in centimetres from known-size objects voting in log scale, or from
//! one typed length (which always wins).
//!
//! Each recognised object (`Switch`, `Socket`, `DoorLeaf`, `Paper`, `Controller`) proposes a
//! small list of standard sizes after checking its aspect ratio within [`MAX_ASPECT_DIFF`].
//! Votes are summed as narrow Gaussians plus a flat outlier floor in `ln(cm / unit)`.
//! Ambiguous peaks, fewer than two agreeing votes, or low confidence refuse to invent a size.

/// Maximum allowed aspect ratio mismatch before an observation votes (`4 %`).
pub const MAX_ASPECT_DIFF: f64 = 0.04;
/// Flat probability floor reserved for "this object is something else" (`10 %`).
const OUTLIER_FLOOR: f64 = 0.10;
/// Relative error threshold above which displayed sizes say `"about"`.
pub const ABOUT_THRESHOLD: f64 = 0.02;
/// Minimum posterior share required in the winning peak before accepting a voted scale.
const MIN_CONFIDENCE: f64 = 0.70;
/// Log-scale spacing between kernel grid bins (~0.4 %).
const LOG_STEP: f64 = 0.004;
/// Plain-English recovery prompt when a typed size is not a valid positive number.
pub const BAD_TYPED_SIZE_MSG: &str = "Type a number, for example 82";
/// Plain-English question offered when two competing scale peaks disagree.
pub const AMBIGUOUS_QUESTION: &str = "How tall is this door?";

/// Display unit for real-world lengths (never mixed in one line).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Unit {
    /// Centimetres (default).
    #[default]
    Cm,
    /// Inches (where Windows region uses them, or chosen in Settings).
    Inches,
}

impl Unit {
    /// Short unit suffix.
    #[must_use]
    pub const fn suffix(self) -> &'static str {
        match self {
            Self::Cm => "cm",
            Self::Inches => "in",
        }
    }

    /// Converts centimetres into this unit.
    #[must_use]
    pub const fn from_cm(self, cm: f64) -> f64 {
        match self {
            Self::Cm => cm,
            Self::Inches => cm / 2.54,
        }
    }

    /// Converts a value in this unit into centimetres.
    #[must_use]
    pub const fn to_cm(self, value: f64) -> f64 {
        match self {
            Self::Cm => value,
            Self::Inches => value * 2.54,
        }
    }
}

/// Optional regional lean (may tip a tie, never overrides agreeing votes).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Region {
    /// No regional lean.
    #[default]
    Any,
    /// United Kingdom (`86 mm` switches, `1981 mm` doors).
    Uk,
    /// Continental Europe (`80 mm` switches, `2040 mm` doors).
    Eu,
    /// North America (`70x114 mm` plates, `2032 mm` doors, Letter paper).
    Us,
}

/// Recognised object categories with known standard sizes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KnownThing {
    /// Wall light switch plate.
    Switch,
    /// Wall power socket plate.
    Socket,
    /// Interior door leaf.
    DoorLeaf,
    /// Flat sheet of paper held on the wall (A4 or US Letter).
    Paper,
    /// Game controller held flat against the wall.
    Controller,
}

/// One standard physical size entry in the built-in table.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KnownSize {
    /// Width in centimetres.
    pub width_cm: f64,
    /// Height in centimetres.
    pub height_cm: f64,
    /// One-sigma relative uncertainty of this standard size.
    pub sigma: f64,
    /// Region typically using this size.
    pub region: Region,
}

/// Built-in table of standard sizes (in centimetres).
#[must_use]
pub const fn standard_sizes(kind: KnownThing) -> &'static [KnownSize] {
    match kind {
        KnownThing::Switch => &[
            KnownSize {
                width_cm: 8.6,
                height_cm: 8.6,
                sigma: 0.02,
                region: Region::Uk,
            },
            KnownSize {
                width_cm: 8.0,
                height_cm: 8.0,
                sigma: 0.02,
                region: Region::Eu,
            },
            KnownSize {
                width_cm: 7.0,
                height_cm: 11.4,
                sigma: 0.025,
                region: Region::Us,
            },
        ],
        KnownThing::Socket => &[
            KnownSize {
                width_cm: 8.6,
                height_cm: 8.6,
                sigma: 0.02,
                region: Region::Uk,
            },
            KnownSize {
                width_cm: 14.6,
                height_cm: 8.6,
                sigma: 0.02,
                region: Region::Uk,
            },
            KnownSize {
                width_cm: 8.0,
                height_cm: 8.0,
                sigma: 0.02,
                region: Region::Eu,
            },
            KnownSize {
                width_cm: 7.0,
                height_cm: 11.4,
                sigma: 0.025,
                region: Region::Us,
            },
        ],
        KnownThing::DoorLeaf => &[
            KnownSize {
                width_cm: 76.2,
                height_cm: 198.1,
                sigma: 0.025,
                region: Region::Uk,
            },
            KnownSize {
                width_cm: 81.3,
                height_cm: 203.2,
                sigma: 0.025,
                region: Region::Us,
            },
            KnownSize {
                width_cm: 83.0,
                height_cm: 204.0,
                sigma: 0.025,
                region: Region::Eu,
            },
        ],
        KnownThing::Paper => &[
            KnownSize {
                width_cm: 21.0,
                height_cm: 29.7,
                sigma: 0.015,
                region: Region::Any,
            },
            KnownSize {
                width_cm: 21.59,
                height_cm: 27.94,
                sigma: 0.015,
                region: Region::Us,
            },
        ],
        KnownThing::Controller => &[
            KnownSize {
                width_cm: 16.0,
                height_cm: 10.6,
                sigma: 0.03,
                region: Region::Any,
            },
            KnownSize {
                width_cm: 5.2,
                height_cm: 2.6,
                sigma: 0.03,
                region: Region::Any,
            },
        ],
    }
}

/// One candidate measurement in arbitrary 3D room units (from single- or two-scan geometry).
#[derive(Debug, Clone, PartialEq)]
pub struct SizeObservation {
    /// Human-readable label (e.g. `"light switch"`, `"door"`).
    pub name: String,
    /// Known object category.
    pub kind: KnownThing,
    /// Measured width on the face plane (room units).
    pub width_u: f64,
    /// Measured height on the face plane (room units).
    pub height_u: f64,
}

/// Weak room-level sanity bounds (measured in the same arbitrary room units).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct RoomChecks {
    /// Distance from camera to main wall (prefers `100..=600 cm`).
    pub wall_dist_u: Option<f64>,
    /// Floor-to-ceiling height (prefers `220..=320 cm`).
    pub ceiling_height_u: Option<f64>,
    /// Door leaf width (prefers `60..=95 cm`).
    pub door_width_u: Option<f64>,
}

/// Accepted scale factor turning room units into centimetres.
#[derive(Debug, Clone, PartialEq)]
pub struct ScaleEstimate {
    /// Centimetres per room unit.
    pub cm_per_unit: f64,
    /// Stated relative error bound (e.g. `0.03` for `+-3 %`).
    pub error_share: f64,
    /// Posterior probability share in the winning peak (`0.0..=1.0`).
    pub confidence: f64,
    /// True when error exceeds [`ABOUT_THRESHOLD`] (`2 %`) and UI must prefix `"about"`.
    pub about: bool,
    /// Labels of the objects that agreed on this scale.
    pub used_names: Vec<String>,
}

impl ScaleEstimate {
    /// Formats a `(width_u, height_u)` measurement as e.g. `"Door, about 76 x 198 cm"`.
    #[must_use]
    pub fn format_label(&self, label: &str, width_u: f64, height_u: f64, unit: Unit) -> String {
        let w = unit.from_cm(width_u * self.cm_per_unit).round();
        let h = unit.from_cm(height_u * self.cm_per_unit).round();
        let prefix = if self.about { "about " } else { "" };
        format!("{label}, {prefix}{w:.0} x {h:.0} {}", unit.suffix())
    }

    /// Plain-English hover detail (e.g. `"plus or minus 3 %, from the light switch and the door"`).
    #[must_use]
    pub fn detail_line(&self) -> String {
        let pct = (self.error_share * 100.0).round().max(1.0);
        let from = match self.used_names.as_slice() {
            [] => "the measured size".to_string(),
            [one] => format!("the {one}"),
            [a, b] => format!("the {a} and the {b}"),
            many => format!("{} agreed objects", many.len()),
        };
        format!("plus or minus {pct:.0} %, from {from}")
    }
}

/// Outcome of voting for room scale.
#[derive(Debug, Clone, PartialEq)]
pub enum ScaleVerdict {
    /// Scale accepted with uncertainty and contributing names.
    Estimated(ScaleEstimate),
    /// Two competing peaks remained; never pick silently.
    Ambiguous {
        /// Plain-English explanation naming the conflict.
        reason: String,
        /// Single question offered to resolve it.
        question: &'static str,
    },
    /// Fewer than two valid votes or confidence under 70 %: show shapes only, no centimetres.
    Unknown,
}

/// True when `measured_aspect` matches `true_aspect` within [`MAX_ASPECT_DIFF`] (`4 %`).
#[must_use]
pub fn shape_matches(measured_aspect: f64, true_aspect: f64) -> bool {
    if !(measured_aspect.is_finite()
        && true_aspect.is_finite()
        && measured_aspect > 0.0
        && true_aspect > 0.0)
    {
        return false;
    }
    let rel = (measured_aspect / true_aspect - 1.0).abs();
    let swapped = (measured_aspect * true_aspect - 1.0).abs();
    rel <= MAX_ASPECT_DIFF || swapped <= MAX_ASPECT_DIFF
}

/// Computes a scale directly from one user-typed length (always wins over object votes).
#[must_use]
pub fn from_typed_length(measured_u: f64, typed_cm: f64) -> Option<ScaleEstimate> {
    if !(measured_u.is_finite() && typed_cm.is_finite() && measured_u > 1e-6 && typed_cm > 0.0) {
        return None;
    }
    Some(ScaleEstimate {
        cm_per_unit: typed_cm / measured_u,
        error_share: 0.005,
        confidence: 1.0,
        about: false,
        used_names: vec!["typed size".to_string()],
    })
}

/// Parses a user-typed length string in `unit`, returning centimetres or [`BAD_TYPED_SIZE_MSG`].
///
/// # Errors
///
/// Returns [`BAD_TYPED_SIZE_MSG`] if the input is empty, non-numeric, or non-positive.
pub fn parse_length_input(text: &str, unit: Unit) -> Result<f64, &'static str> {
    let trimmed = text.trim().replace(',', ".");
    let value = trimmed.parse::<f64>().map_err(|_| BAD_TYPED_SIZE_MSG)?;
    if !value.is_finite() || value <= 0.0 {
        return Err(BAD_TYPED_SIZE_MSG);
    }
    Ok(unit.to_cm(value))
}

struct Vote {
    name: String,
    bumps: Vec<(f64, f64, f64)>, // (log_scale, sigma, weight)
}

fn collect_votes(observations: &[SizeObservation], region: Region) -> Vec<Vote> {
    let mut votes = Vec::new();
    for obs in observations {
        if !(obs.width_u.is_finite()
            && obs.height_u.is_finite()
            && obs.width_u > 1e-6
            && obs.height_u > 1e-6)
        {
            continue;
        }
        let aspect = obs.width_u / obs.height_u;
        let sizes = standard_sizes(obs.kind);
        let mut bumps = Vec::new();
        for s in sizes {
            let true_aspect = s.width_cm / s.height_cm;
            if !shape_matches(aspect, true_aspect) {
                continue;
            }
            let lean = if region != Region::Any && s.region == region {
                1.12
            } else {
                1.0
            };
            let sw = (s.width_cm / obs.width_u).ln();
            let sh = (s.height_cm / obs.height_u).ln();
            let mu = 0.5 * (sw + sh);
            bumps.push((mu, s.sigma, lean));
        }
        if !bumps.is_empty() {
            votes.push(Vote {
                name: obs.name.clone(),
                bumps,
            });
        }
    }
    votes
}

fn check_penalty(cm_per_unit: f64, checks: RoomChecks) -> f64 {
    let range_score = |measured: Option<f64>, lo: f64, hi: f64| -> f64 {
        let Some(u) = measured.filter(|v| v.is_finite() && *v > 1e-6) else {
            return 1.0;
        };
        let cm = u * cm_per_unit;
        if (lo..=hi).contains(&cm) {
            1.0
        } else {
            let edge = if cm < lo { lo } else { hi };
            let z = (cm / edge).ln() / 0.25;
            (-0.5 * z * z).exp()
        }
    };
    range_score(checks.wall_dist_u, 100.0, 600.0)
        * range_score(checks.ceiling_height_u, 220.0, 320.0)
        * range_score(checks.door_width_u, 60.0, 95.0)
}

fn score_log_grid(votes: &[Vote], checks: RoomChecks) -> (Vec<f64>, Vec<f64>) {
    let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
    for v in votes {
        for &(mu, sig, _) in &v.bumps {
            lo = lo.min(mu - 5.0 * sig);
            hi = hi.max(mu + 5.0 * sig);
        }
    }
    let steps = (((hi - lo) / LOG_STEP).ceil() as usize).clamp(32, 4_000);
    let step = (hi - lo) / steps as f64;
    let mut xs = Vec::with_capacity(steps + 1);
    let mut log_p = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        let x = lo + i as f64 * step;
        let mut lp = check_penalty(x.exp(), checks).max(1e-12).ln();
        for v in votes {
            let mut sum = OUTLIER_FLOOR;
            for &(mu, sig, w) in &v.bumps {
                let z = (x - mu) / sig;
                let g = w * (-0.5 * z * z).exp();
                sum += (1.0 - OUTLIER_FLOOR) * g;
            }
            lp += sum.max(1e-12).ln();
        }
        xs.push(x);
        log_p.push(lp);
    }
    let top = log_p.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let probs: Vec<f64> = log_p.iter().map(|v| (v - top).exp()).collect();
    (xs, probs)
}

/// Estimates room scale (`cm_per_unit`) from known-object observations via log-scale voting.
#[must_use]
pub fn estimate_scale(
    observations: &[SizeObservation],
    region: Region,
    checks: RoomChecks,
) -> ScaleVerdict {
    let votes = collect_votes(observations, region);
    if votes.len() < 2 {
        return ScaleVerdict::Unknown;
    }
    let (xs, probs) = score_log_grid(&votes, checks);
    let total: f64 = probs.iter().sum();
    if total <= 0.0 || !total.is_finite() {
        return ScaleVerdict::Unknown;
    }
    let (best_i, &best_p) = probs
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(b.1))
        .unwrap_or((0, &0.0));
    let best_x = xs[best_i];

    // Check for a distinct competing peak separated by at least 0.08 log-units (~8 %).
    let runner_up = xs
        .iter()
        .zip(&probs)
        .filter(|(&x, _)| (x - best_x).abs() >= 0.08)
        .map(|(_, &p)| p)
        .fold(0.0_f64, f64::max);
    if runner_up >= 0.78 * best_p {
        return ScaleVerdict::Ambiguous {
            reason: "lumap is not sure of the size: two objects suggest different scales."
                .to_string(),
            question: AMBIGUOUS_QUESTION,
        };
    }

    // Integrate posterior mass and variance inside the winning peak window (+/- 0.08 log-units).
    let mut win_mass = 0.0_f64;
    let mut win_mean = 0.0_f64;
    let mut win_var = 0.0_f64;
    for (&x, &p) in xs.iter().zip(&probs) {
        if (x - best_x).abs() <= 0.08 {
            win_mass += p;
            win_mean += x * p;
        }
    }
    let confidence = (win_mass / total).clamp(0.0, 1.0);
    if confidence < MIN_CONFIDENCE || win_mass <= 0.0 {
        return ScaleVerdict::Unknown;
    }
    let mean_x = win_mean / win_mass;
    for (&x, &p) in xs.iter().zip(&probs) {
        if (x - best_x).abs() <= 0.08 {
            let d = x - mean_x;
            win_var += d * d * p;
        }
    }
    let sigma = (win_var / win_mass).sqrt().max(0.01);
    let error_share = (2.0 * sigma).clamp(0.015, 0.25);

    let used_names: Vec<String> = votes
        .iter()
        .filter(|v| {
            v.bumps
                .iter()
                .any(|&(mu, sig, _)| (mu - mean_x).abs() <= 2.5 * sig)
        })
        .map(|v| v.name.clone())
        .collect();
    if used_names.len() < 2 {
        return ScaleVerdict::Unknown;
    }
    ScaleVerdict::Estimated(ScaleEstimate {
        cm_per_unit: mean_x.exp(),
        error_share,
        confidence,
        about: error_share > ABOUT_THRESHOLD,
        used_names,
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::scan_bench::room::Rng;

    #[test]
    fn typed_length_always_wins_and_bad_input_gives_plain_message() {
        assert_eq!(parse_length_input("", Unit::Cm), Err(BAD_TYPED_SIZE_MSG));
        assert_eq!(parse_length_input("abc", Unit::Cm), Err(BAD_TYPED_SIZE_MSG));
        assert_eq!(parse_length_input("-5", Unit::Cm), Err(BAD_TYPED_SIZE_MSG));
        let cm = parse_length_input("82,5", Unit::Cm).unwrap();
        assert!((cm - 82.5).abs() < 1e-9);
        let from_in = parse_length_input("10", Unit::Inches).unwrap();
        assert!((from_in - 25.4).abs() < 1e-9);

        let est = from_typed_length(0.5, cm).unwrap();
        assert!((est.cm_per_unit - 165.0).abs() < 1e-9);
        assert!(!est.about);
        assert!((est.confidence - 1.0).abs() < f64::EPSILON);
        assert_eq!(
            est.format_label("Door", 0.46, 1.2, Unit::Cm),
            "Door, 76 x 198 cm"
        );
    }

    #[test]
    fn under_two_votes_or_ambiguous_peaks_refuse_to_guess() {
        let single = [SizeObservation {
            name: "light switch".into(),
            kind: KnownThing::Switch,
            width_u: 0.086,
            height_u: 0.086,
        }];
        assert_eq!(
            estimate_scale(&single, Region::Any, RoomChecks::default()),
            ScaleVerdict::Unknown
        );

        // Two contradictory squares: one implies scale=100, the other scale=125 (25 % apart).
        let conflict = [
            SizeObservation {
                name: "light switch".into(),
                kind: KnownThing::Paper,
                width_u: 0.21,
                height_u: 0.297,
            },
            SizeObservation {
                name: "other sheet".into(),
                kind: KnownThing::Paper,
                width_u: 0.21 / 1.35,
                height_u: 0.297 / 1.35,
            },
        ];
        assert!(matches!(
            estimate_scale(&conflict, Region::Any, RoomChecks::default()),
            ScaleVerdict::Ambiguous {
                question: AMBIGUOUS_QUESTION,
                ..
            }
        ));
    }

    #[test]
    fn formatting_uses_about_above_two_percent_and_keeps_single_unit() {
        let est = ScaleEstimate {
            cm_per_unit: 100.0,
            error_share: 0.03,
            confidence: 0.92,
            about: true,
            used_names: vec!["light switch".into(), "door".into()],
        };
        assert_eq!(
            est.format_label("Door", 0.76, 1.98, Unit::Cm),
            "Door, about 76 x 198 cm"
        );
        assert_eq!(
            est.format_label("Door", 0.76, 1.98, Unit::Inches),
            "Door, about 30 x 78 in"
        );
        assert_eq!(
            est.detail_line(),
            "plus or minus 3 %, from the light switch and the door"
        );
    }

    #[test]
    fn two_hundred_rooms_with_one_in_five_misnamed_meet_accuracy_and_error_coverage() {
        let mut rng = Rng::new(2026_1229);
        let mut got_estimate = 0usize;
        let mut within_4pct = 0usize;
        let mut within_stated = 0usize;

        for idx in 0..200usize {
            let region = match idx % 3 {
                0 => Region::Uk,
                1 => Region::Eu,
                _ => Region::Us,
            };
            let true_scale = 120.0 + (idx % 10) as f64 * 18.0; // 120..282 cm per unit
            let (sw, door, sock) = match region {
                Region::Uk => ((8.6, 8.6), (76.2, 198.1), (14.6, 8.6)),
                Region::Eu => ((8.0, 8.0), (83.0, 204.0), (8.0, 8.0)),
                _ => ((7.0, 11.4), (81.3, 203.2), (7.0, 11.4)),
            };
            let mut noisy = |cm: f64| (cm / true_scale) * (1.0 + 0.01 * rng.bell());
            let mut obs = vec![
                SizeObservation {
                    name: "door".into(),
                    kind: KnownThing::DoorLeaf,
                    width_u: noisy(door.0),
                    height_u: noisy(door.1),
                },
                SizeObservation {
                    name: "light switch".into(),
                    kind: KnownThing::Switch,
                    width_u: noisy(sw.0),
                    height_u: noisy(sw.1),
                },
                SizeObservation {
                    name: "socket".into(),
                    kind: KnownThing::Socket,
                    width_u: noisy(sock.0),
                    height_u: noisy(sock.1),
                },
                SizeObservation {
                    name: "paper".into(),
                    kind: KnownThing::Paper,
                    width_u: noisy(21.0),
                    height_u: noisy(29.7),
                },
            ];
            // 1-in-5 rooms carry a misnamed object (e.g. a small cupboard scaled 0.65x).
            if idx % 5 == 0 {
                obs.push(SizeObservation {
                    name: "cupboard".into(),
                    kind: KnownThing::DoorLeaf,
                    width_u: noisy(door.0 * 0.65),
                    height_u: noisy(door.1 * 0.65),
                });
            }
            let checks = RoomChecks {
                wall_dist_u: Some(280.0 / true_scale),
                ceiling_height_u: Some(250.0 / true_scale),
                door_width_u: Some(door.0 / true_scale),
            };
            if let ScaleVerdict::Estimated(est) = estimate_scale(&obs, Region::Any, checks) {
                got_estimate += 1;
                let err = (est.cm_per_unit / true_scale - 1.0).abs();
                if err <= 0.04 {
                    within_4pct += 1;
                }
                if err <= est.error_share {
                    within_stated += 1;
                }
            }
        }
        assert!(got_estimate >= 180, "only {got_estimate}/200 estimated");
        assert!(
            within_4pct * 100 >= got_estimate * 90,
            "{within_4pct}/{got_estimate} within 4 %"
        );
        assert!(
            within_stated * 100 >= got_estimate * 90,
            "{within_stated}/{got_estimate} within stated error"
        );
    }
}
