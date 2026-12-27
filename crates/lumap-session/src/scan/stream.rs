//! Steady-beat scan scheduling and monotonic Viterbi frame-to-pattern sorting.
//!
//! Showing Gray-code patterns at a steady beat avoids waiting out camera lag 46 times in a row.
//! The first few patterns measure the camera's frame rate and lag spread; if the computed beat
//! fits within [`MAX_BEAT`], frames are stamped as they arrive and assigned afterwards via a
//! monotonic Viterbi path (stay or advance by one) so transition frames are never mixed across
//! patterns. Patterns with fewer than [`MIN_CLEAN_FRAMES`] clean interior frames are retaken
//! the careful way; if more than 10 % need retakes, the scan falls back to the careful way.

use super::sync;
use std::time::Duration;

/// Smallest steady beat allowed between consecutive patterns.
pub const MIN_BEAT: Duration = Duration::from_millis(500);
/// Largest steady beat before falling back to waiting for each pattern individually.
pub const MAX_BEAT: Duration = Duration::from_millis(1500);
/// Minimum frames expected per pattern when computing the steady beat.
pub const MIN_FRAMES_PER_BEAT: f64 = 6.0;
/// Minimum clean interior frames required for a pattern before it is queued for retake.
pub const MIN_CLEAN_FRAMES: usize = 3;
/// Maximum clean interior frames kept per pattern (taken from the settled last third).
pub const MAX_CLEAN_FRAMES: usize = 7;

/// Plain-English progress line when a scan falls back from steady-beat to the careful way.
pub const FALLBACK_NOTE: &str =
    "This camera's video is too uneven for the quick way. Going on the careful way: about 1 minute more.";

/// Plain-English progress line when missed patterns are photographed again at the end.
#[must_use]
pub fn retake_note(count: usize) -> String {
    if count == 1 {
        "Taking 1 photo again.".to_string()
    } else {
        format!("Taking {count} photos again.")
    }
}

/// One camera frame thumbnail paired with its arrival timestamp relative to scan start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StampedThumb {
    /// Arrival time since the projector began showing patterns.
    pub time: Duration,
    /// Small grey thumbnail sized like [`sync::THUMB`].
    pub thumb: Vec<u8>,
}

/// Result of selecting clean settled frames from a sorted steady-beat stream.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CleanRuns {
    /// For each pattern index `p`, the selected frame indices (up to [`MAX_CLEAN_FRAMES`]).
    pub frames: Vec<Vec<usize>>,
    /// Pattern indices with fewer than [`MIN_CLEAN_FRAMES`] clean interior frames to retake.
    pub needs_retake: Vec<usize>,
}

/// Computes the steady beat `max(0.5 s, 6 frames, 2 * lag_spread)`.
/// Returns `None` when the camera is too slow or uneven (`> 1.5 s`) or the frame rate is invalid.
#[must_use]
pub fn choose_beat(frame_rate_hz: f64, lag_spread: Duration) -> Option<Duration> {
    if !frame_rate_hz.is_finite() || frame_rate_hz <= 0.0 {
        return None;
    }
    let six_frames = Duration::from_secs_f64(MIN_FRAMES_PER_BEAT / frame_rate_hz);
    let twice_spread = lag_spread.saturating_mul(2);
    let beat = MIN_BEAT.max(six_frames).max(twice_spread);
    (beat <= MAX_BEAT).then_some(beat)
}

/// Assigns each frame in `frames` to a pattern index in `0..predicted.len()` using a monotonic
/// Viterbi path (each step either stays on the same pattern or advances by one).
#[must_use]
pub fn sort_frames(frames: &[StampedThumb], predicted: &[Vec<u8>]) -> Vec<usize> {
    let t_len = frames.len();
    let p_len = predicted.len();
    if t_len == 0 || p_len == 0 {
        return Vec::new();
    }
    let mut prev_dp = vec![f64::INFINITY; p_len];
    let mut cur_dp = vec![f64::INFINITY; p_len];
    // `back[t][p]` is `true` when the best path stepped from `p - 1` into `p` at frame `t`.
    let mut back = vec![vec![false; p_len]; t_len];
    prev_dp[0] = sync::reshaped(&frames[0].thumb, &predicted[0]);

    for t in 1..t_len {
        for p in 0..p_len {
            let emit = sync::reshaped(&frames[t].thumb, &predicted[p]);
            let stay = prev_dp[p];
            let step = if p > 0 { prev_dp[p - 1] } else { f64::INFINITY };
            if step < stay {
                cur_dp[p] = step + emit;
                back[t][p] = true;
            } else {
                cur_dp[p] = stay + emit;
                back[t][p] = false;
            }
        }
        std::mem::swap(&mut prev_dp, &mut cur_dp);
    }

    let mut best_p = 0usize;
    let mut best_cost = prev_dp[0];
    for (p, &cost) in prev_dp.iter().enumerate().skip(1) {
        if cost < best_cost {
            best_cost = cost;
            best_p = p;
        }
    }

    let mut labels = vec![0usize; t_len];
    let mut p = best_p;
    for t in (0..t_len).rev() {
        labels[t] = p;
        if t > 0 && back[t][p] {
            p = p.saturating_sub(1);
        }
    }
    labels
}

/// From a monotonic label sequence, keeps only strictly interior frames whose neighbours agree,
/// choosing [`MIN_CLEAN_FRAMES`]..=[`MAX_CLEAN_FRAMES`] settled frames from the last third of
/// each pattern's run. Patterns with too few clean frames go into `needs_retake`.
#[must_use]
pub fn pick_clean_runs(labels: &[usize], num_patterns: usize) -> CleanRuns {
    let mut frames = Vec::with_capacity(num_patterns);
    let mut needs_retake = Vec::new();
    let t_len = labels.len();

    for p in 0..num_patterns {
        let interior: Vec<usize> = (0..t_len)
            .filter(|&t| {
                labels[t] == p && t > 0 && t + 1 < t_len && labels[t - 1] == p && labels[t + 1] == p
            })
            .collect();
        if interior.len() < MIN_CLEAN_FRAMES {
            frames.push(Vec::new());
            needs_retake.push(p);
            continue;
        }
        let third_start = interior.len() * 2 / 3;
        let mut chosen = interior[third_start..].to_vec();
        if chosen.len() < MIN_CLEAN_FRAMES {
            chosen = interior[interior.len() - MIN_CLEAN_FRAMES..].to_vec();
        }
        if chosen.len() > MAX_CLEAN_FRAMES {
            chosen = chosen[chosen.len() - MAX_CLEAN_FRAMES..].to_vec();
        }
        frames.push(chosen);
    }

    CleanRuns {
        frames,
        needs_retake,
    }
}

/// Returns `true` when more than 10 % of patterns failed to gather clean frames, signalling a
/// fallback to waiting for each pattern individually.
#[must_use]
pub fn should_fall_back(retakes: usize, num_patterns: usize) -> bool {
    num_patterns > 0 && retakes * 10 > num_patterns
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn stripe_thumb(pattern_idx: usize) -> Vec<u8> {
        let (w, h) = (sync::THUMB.0 as usize, sync::THUMB.1 as usize);
        let mut out = Vec::with_capacity(w * h);
        for y in 0..h {
            for x in 0..w {
                let on = match pattern_idx % 4 {
                    0 => x < w / 2,
                    1 => x >= w / 2,
                    2 => y < h / 2,
                    _ => ((x / 10) + (y / 9)) % 2 == 0,
                };
                let lit = if pattern_idx < 4 { on } else { !on };
                out.push(if lit { 210 } else { 25 });
            }
        }
        out
    }

    struct Rng(u64);

    impl Rng {
        fn next_u32(&mut self) -> u32 {
            self.0 = self
                .0
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (self.0 >> 32) as u32
        }

        fn range(&mut self, lo: u32, hi_inclusive: u32) -> u32 {
            lo + self.next_u32() % (hi_inclusive - lo + 1)
        }
    }

    #[test]
    fn choose_beat_respects_floor_frame_count_spread_and_cap() {
        let ms = Duration::from_millis;
        assert_eq!(choose_beat(30.0, ms(20)), Some(ms(500)));
        assert_eq!(choose_beat(10.0, ms(100)), Some(ms(600)));
        assert_eq!(choose_beat(30.0, ms(450)), Some(ms(900)));
        assert_eq!(choose_beat(30.0, ms(900)), None);
        assert_eq!(choose_beat(0.0, ms(20)), None);
        assert_eq!(choose_beat(f64::NAN, ms(20)), None);
    }

    #[test]
    fn viterbi_sorts_50_lagged_dropped_noisy_streams_with_zero_mislabeled_clean_frames() {
        let num_patterns = 8usize;
        let predicted: Vec<Vec<u8>> = (0..num_patterns).map(stripe_thumb).collect();
        for seed in 0..50_u64 {
            let mut rng = Rng(seed.wrapping_add(1));
            let lag_ms = rng.range(300, 3000);
            let mut frames = Vec::new();
            let mut truth = Vec::new();
            let mut t_ms = 0_u64;
            for (p, thumb) in predicted.iter().enumerate() {
                let count = rng.range(8, 13) as usize;
                let drops = rng.range(0, 1) as usize;
                let gain = 0.75 + f64::from(rng.range(0, 50)) / 100.0;
                for _ in 0..(count - drops) {
                    let noisy: Vec<u8> = thumb
                        .iter()
                        .map(|&v| {
                            let j = i32::try_from(rng.range(0, 12)).unwrap_or(6) - 6;
                            (f64::from(v) * gain + f64::from(j)).clamp(0.0, 255.0) as u8
                        })
                        .collect();
                    frames.push(StampedThumb {
                        time: Duration::from_millis(t_ms + u64::from(lag_ms)),
                        thumb: noisy,
                    });
                    truth.push(p);
                    t_ms += 50;
                }
            }
            let labels = sort_frames(&frames, &predicted);
            let clean = pick_clean_runs(&labels, num_patterns);
            assert!(
                clean.needs_retake.is_empty(),
                "seed {seed} missed patterns: {:?}",
                clean.needs_retake
            );
            for (p, idxs) in clean.frames.iter().enumerate() {
                assert!(
                    (MIN_CLEAN_FRAMES..=MAX_CLEAN_FRAMES).contains(&idxs.len()),
                    "seed {seed} pattern {p} got {} frames",
                    idxs.len()
                );
                for &i in idxs {
                    assert_eq!(truth[i], p, "seed {seed} frame {i} mislabeled");
                }
            }
        }
    }

    #[test]
    fn frozen_stream_queues_retakes_and_triggers_fallback_above_ten_percent() {
        let predicted: Vec<Vec<u8>> = (0..10).map(stripe_thumb).collect();
        // Patterns 5..=8 repeat pattern 4 (frozen camera).
        let mut labels = Vec::new();
        for p in 0..10usize {
            let shown = if (5..=8).contains(&p) { 4 } else { p };
            for _ in 0..6 {
                labels.push(shown);
            }
        }
        let clean = pick_clean_runs(&labels, predicted.len());
        assert_eq!(clean.needs_retake, vec![5, 6, 7, 8]);
        assert!(should_fall_back(clean.needs_retake.len(), predicted.len()));
        assert!(!should_fall_back(1, 10));
        assert_eq!(retake_note(1), "Taking 1 photo again.");
        assert_eq!(retake_note(4), "Taking 4 photos again.");
        assert!(FALLBACK_NOTE.contains("careful way"));
    }
}
