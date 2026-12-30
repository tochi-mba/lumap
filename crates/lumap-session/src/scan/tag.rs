//! Three-state colour-tag reading for scan frames (`patterns-that-say-their-number`).
//!
//! Each projected stripe pattern is tinted across a repeating cycle of three states (white,
//! 25 % less blue, 25 % less red). Averaging `B/G` and `R/G` over thousands of lit pixels
//! normalised against the white photo survives video compression and auto-exposure gain swings,
//! while green stays untouched so decoding on green alone never sees the tint.

use lumap_sources::Frame;
use lumap_vision::graycode::tint::{tint_for_step, TINT_STATES};
use lumap_vision::Gray;

/// Minimum green channel level for a pixel to count as lit when averaging colour ratios.
const MIN_GREEN: u8 = 24;
/// Minimum centroid separation relative to the worst state scatter before falling back to clock.
pub const MIN_SEPARATION_RATIO: f64 = 4.0;
/// Consecutive distinct frames showing the expected colour state required to accept a pattern.
pub const ACCEPT_STREAK: usize = 2;

/// Plain-English status line when a camera cannot separate the three colour marks reliably.
#[must_use]
pub fn fallback_line(camera_name: &str) -> String {
    format!(
        "{camera_name} could not read the colour marks, so lumap waited a little longer for each photo"
    )
}

/// Normalised `B/G` and `R/G` average over the projector's lit pixels in one camera frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChromaRatio {
    /// Mean blue-to-green ratio (divided by white baseline when normalised).
    pub bg: f64,
    /// Mean red-to-green ratio (divided by white baseline when normalised).
    pub rg: f64,
}

impl ChromaRatio {
    /// Euclidean distance between two ratio samples.
    #[must_use]
    pub fn distance(self, other: Self) -> f64 {
        (self.bg - other.bg).hypot(self.rg - other.rg)
    }

    /// Computes raw average `(B/G, R/G)` over lit pixels inside `footprint`.
    #[must_use]
    pub fn measure(frame: &Frame, footprint: &Gray) -> Option<Self> {
        let (w, h) = (frame.width, frame.height);
        if w == 0 || h == 0 || footprint.width == 0 || footprint.height == 0 {
            return None;
        }
        let mut sum_bg = 0.0_f64;
        let mut sum_rg = 0.0_f64;
        let mut count = 0_u64;
        for y in 0..h {
            let fy = (u64::from(y) * u64::from(footprint.height) / u64::from(h)) as u32;
            for x in 0..w {
                let fx = (u64::from(x) * u64::from(footprint.width) / u64::from(w)) as u32;
                if footprint.get(fx, fy) == 0 {
                    continue;
                }
                let i = (y as usize * w as usize + x as usize) * 4;
                let Some(px) = frame.rgba.get(i..i + 3) else {
                    continue;
                };
                if px[1] < MIN_GREEN {
                    continue;
                }
                let g = f64::from(px[1]);
                sum_bg += f64::from(px[2]) / g;
                sum_rg += f64::from(px[0]) / g;
                count += 1;
            }
        }
        (count > 0).then(|| Self {
            bg: sum_bg / count as f64,
            rg: sum_rg / count as f64,
        })
    }

    /// Normalises `self` against the white reference photo's ratio.
    #[must_use]
    pub fn normalized_by(self, white: Self) -> Option<Self> {
        if white.bg <= 1e-6 || white.rg <= 1e-6 || !self.bg.is_finite() || !self.rg.is_finite() {
            return None;
        }
        Some(Self {
            bg: self.bg / white.bg,
            rg: self.rg / white.rg,
        })
    }
}

/// Applies the tint for cycle state `state` (`0..3`) onto `g`, leaving green untouched.
#[must_use]
pub fn tint_frame(g: &Gray, state: usize) -> Frame {
    let [tr, _tg, tb] = tint_for_step(state);
    let mut rgba = Vec::with_capacity(g.data.len() * 4);
    for &v in &g.data {
        let vf = f32::from(v);
        let r = (vf * tr).round().clamp(0.0, 255.0) as u8;
        let b = (vf * tb).round().clamp(0.0, 255.0) as u8;
        rgba.extend_from_slice(&[r, v, b, 255]);
    }
    Frame {
        width: g.width,
        height: g.height,
        rgba,
    }
}

/// Extracts the green channel so stripe decoding never sees the colour tag tint.
#[must_use]
pub fn green_channel(frame: &Frame) -> Gray {
    let mut data = Vec::with_capacity((frame.width as usize) * (frame.height as usize));
    for px in frame.rgba.chunks_exact(4) {
        data.push(px[1]);
    }
    Gray {
        width: frame.width,
        height: frame.height,
        data,
    }
}

/// What one observed camera frame's colour tag says relative to `expected_state`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TagVerdict {
    /// Expected state seen on a single frame; waiting for a second distinct frame to confirm.
    Pending,
    /// Expected state seen on [`ACCEPT_STREAK`] distinct frames running: accepted.
    Accepted,
    /// Nearest state is the previous pattern's (`(expected + 2) % 3`): camera still lags.
    StillPrevious,
    /// Nearest state is the third state (`(expected + 1) % 3`): a pattern was missed.
    MissedPattern,
    /// Tracker fell back to `Detail` and the clock for this camera.
    Fallback,
}

/// Per-camera colour-tag learner and classifier.
#[derive(Debug, Clone)]
pub struct TagTracker {
    camera: String,
    samples: [Vec<ChromaRatio>; TINT_STATES],
    centroids: Option<[ChromaRatio; TINT_STATES]>,
    fallback: bool,
    streak_for: Option<usize>,
    streak_len: usize,
    on_clock_count: u32,
}

impl TagTracker {
    /// Creates a new tracker seeded with the nominal tint centroids.
    #[must_use]
    pub fn new(camera: impl Into<String>) -> Self {
        Self {
            camera: camera.into(),
            samples: [Vec::new(), Vec::new(), Vec::new()],
            centroids: None,
            fallback: false,
            streak_for: None,
            streak_len: 0,
            on_clock_count: 0,
        }
    }

    /// True once separation dropped below [`MIN_SEPARATION_RATIO`] times scatter.
    #[must_use]
    pub const fn is_fallback(&self) -> bool {
        self.fallback
    }

    /// How many patterns fell back to the clock for this camera (0 when tags worked cleanly).
    #[must_use]
    pub const fn on_clock_count(&self) -> u32 {
        self.on_clock_count
    }

    /// Records a pattern taken by the clock after fallback.
    pub fn note_on_clock(&mut self) {
        self.on_clock_count = self.on_clock_count.saturating_add(1);
    }

    /// Plain-English fallback notice for this camera.
    #[must_use]
    pub fn fallback_message(&self) -> String {
        fallback_line(&self.camera)
    }

    /// Learns state centroids from calibration observations (e.g. the first three patterns).
    /// Triggers fallback and logs once when states are closer than `4x` their own scatter.
    pub fn calibrate(&mut self, state: usize, ratio: ChromaRatio) {
        let s = state % TINT_STATES;
        self.samples[s].push(ratio);
        if self.samples.iter().any(Vec::is_empty) {
            return;
        }
        let mut centroids = [ChromaRatio { bg: 1.0, rg: 1.0 }; TINT_STATES];
        let mut max_scatter = 0.0_f64;
        for (idx, bucket) in self.samples.iter().enumerate() {
            let n = bucket.len() as f64;
            let mean = ChromaRatio {
                bg: bucket.iter().map(|r| r.bg).sum::<f64>() / n,
                rg: bucket.iter().map(|r| r.rg).sum::<f64>() / n,
            };
            centroids[idx] = mean;
            let scatter = bucket
                .iter()
                .map(|r| r.distance(mean))
                .fold(0.0_f64, f64::max);
            max_scatter = max_scatter.max(scatter);
        }
        let mut min_sep = f64::INFINITY;
        for a in 0..TINT_STATES {
            for b in (a + 1)..TINT_STATES {
                min_sep = min_sep.min(centroids[a].distance(centroids[b]));
            }
        }
        // Require non-degenerate separation (floor scatter slightly so identical samples on a
        // strongly coloured wall yielding identical centroids still fall back cleanly).
        let effective_scatter = max_scatter.max(1e-4);
        if min_sep < MIN_SEPARATION_RATIO * effective_scatter {
            self.fallback = true;
            self.centroids = None;
            log::warn!(
                target: "lumap::scan",
                "{}: colour marks too close ({min_sep:.4} vs scatter {effective_scatter:.4}); falling back to Detail and the clock",
                self.camera
            );
        } else {
            self.centroids = Some(centroids);
        }
    }

    /// Classifies one distinct frame's normalised `ratio` against `expected_state` (`0..3`).
    pub fn observe(&mut self, expected_state: usize, ratio: ChromaRatio) -> TagVerdict {
        if self.fallback {
            return TagVerdict::Fallback;
        }
        let expected = expected_state % TINT_STATES;
        let centroids = self.centroids.unwrap_or_else(|| {
            [
                ChromaRatio {
                    bg: f64::from(tint_for_step(0)[2]),
                    rg: f64::from(tint_for_step(0)[0]),
                },
                ChromaRatio {
                    bg: f64::from(tint_for_step(1)[2]),
                    rg: f64::from(tint_for_step(1)[0]),
                },
                ChromaRatio {
                    bg: f64::from(tint_for_step(2)[2]),
                    rg: f64::from(tint_for_step(2)[0]),
                },
            ]
        });
        let (nearest, _) = centroids
            .iter()
            .enumerate()
            .map(|(i, c)| (i, ratio.distance(*c)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap_or((expected, 0.0));

        if nearest == expected {
            if self.streak_for == Some(expected) {
                self.streak_len += 1;
            } else {
                self.streak_for = Some(expected);
                self.streak_len = 1;
            }
            if self.streak_len >= ACCEPT_STREAK {
                self.streak_len = 0;
                self.streak_for = None;
                TagVerdict::Accepted
            } else {
                TagVerdict::Pending
            }
        } else {
            self.streak_len = 0;
            self.streak_for = None;
            if nearest == (expected + 2) % TINT_STATES {
                TagVerdict::StillPrevious
            } else {
                TagVerdict::MissedPattern
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    struct Rng(u64);

    impl Rng {
        fn next_u32(&mut self) -> u32 {
            self.0 = self
                .0
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (self.0 >> 32) as u32
        }

        fn f64(&mut self, lo: f64, hi: f64) -> f64 {
            let t = f64::from(self.next_u32()) / f64::from(u32::MAX);
            lo + (hi - lo) * t
        }
    }

    #[test]
    fn green_channel_is_invariant_across_all_three_tint_states() {
        let g = Gray::from_fn(24, 16, |x, y| ((x * 9 + y * 5) % 256) as u8);
        for s in 0..TINT_STATES {
            let tinted = tint_frame(&g, s);
            assert_eq!(green_channel(&tinted), g, "state {s}");
        }
    }

    #[test]
    fn fifty_seed_lagged_dropped_stream_tags_every_pattern_with_zero_on_clock() {
        let fp = Gray::from_fn(32, 20, |_, _| 255);
        let white_gray = Gray::from_fn(32, 20, |_, _| 180);
        let white_ratio = ChromaRatio::measure(&tint_frame(&white_gray, 0), &fp).unwrap();

        for seed in 0..50_u64 {
            let mut rng = Rng(seed + 100);
            let mut tracker = TagTracker::new("Phone cam");
            // Calibrate on the first three states with mild noise.
            for s in 0..TINT_STATES {
                for _ in 0..3 {
                    let raw = ChromaRatio::measure(&tint_frame(&white_gray, s), &fp).unwrap();
                    let norm = raw.normalized_by(white_ratio).unwrap();
                    tracker.calibrate(
                        s,
                        ChromaRatio {
                            bg: norm.bg + rng.f64(-0.015, 0.015),
                            rg: norm.rg + rng.f64(-0.015, 0.015),
                        },
                    );
                }
            }
            assert!(!tracker.is_fallback(), "seed {seed}");
            for p in 0..46_usize {
                let expected = p % TINT_STATES;
                let prev = (expected + 2) % TINT_STATES;
                // Simulate lagged frames showing the previous pattern (0.3..3.0 s lag).
                let lagged_frames = 1 + (rng.f64(0.3, 3.0) * 2.0) as usize;
                for _ in 0..lagged_frames {
                    let r = ChromaRatio::measure(&tint_frame(&white_gray, prev), &fp)
                        .unwrap()
                        .normalized_by(white_ratio)
                        .unwrap();
                    assert_eq!(
                        tracker.observe(
                            expected,
                            ChromaRatio {
                                bg: r.bg + rng.f64(-0.01, 0.01),
                                rg: r.rg + rng.f64(-0.01, 0.01),
                            }
                        ),
                        TagVerdict::StillPrevious
                    );
                }
                let r = ChromaRatio::measure(&tint_frame(&white_gray, expected), &fp)
                    .unwrap()
                    .normalized_by(white_ratio)
                    .unwrap();
                assert_eq!(tracker.observe(expected, r), TagVerdict::Pending);
                assert_eq!(tracker.observe(expected, r), TagVerdict::Accepted);
            }
            assert_eq!(tracker.on_clock_count(), 0);
        }
    }

    #[test]
    fn strongly_coloured_wall_falls_back_to_detail_and_clock_with_plain_words() {
        let mut tracker = TagTracker::new("Desk cam");
        // All three states collapse near (0.20, 1.00) with scatter 0.05 (sep < 4 * scatter).
        for (s, bg, rg) in [
            (0, 0.20, 1.00),
            (0, 0.25, 1.00),
            (1, 0.18, 1.00),
            (1, 0.23, 1.00),
            (2, 0.21, 1.02),
            (2, 0.26, 0.98),
        ] {
            tracker.calibrate(s, ChromaRatio { bg, rg });
        }
        assert!(tracker.is_fallback());
        assert_eq!(
            tracker.observe(0, ChromaRatio { bg: 0.20, rg: 1.00 }),
            TagVerdict::Fallback
        );
        tracker.note_on_clock();
        assert_eq!(tracker.on_clock_count(), 1);
        assert_eq!(
            tracker.fallback_message(),
            "Desk cam could not read the colour marks, so lumap waited a little longer for each photo"
        );
    }

    #[test]
    fn classifies_missed_pattern_when_third_state_arrives() {
        let mut tracker = TagTracker::new("Second cam");
        assert_eq!(
            tracker.observe(1, ChromaRatio { bg: 1.0, rg: 0.75 }),
            TagVerdict::MissedPattern
        );
        assert_eq!(
            tracker.observe(1, ChromaRatio { bg: 1.0, rg: 1.0 }),
            TagVerdict::StillPrevious
        );
    }
}
