//! Pure-Rust beam-dimming decisions and gentle attenuation maps when somebody stands in the
//! projector's light (`somebody-is-in-the-light`).
//!
//! Follows owner decision D1:
//! - The feature is called **Beam dimming**, never "eye-safe": it is a comfort, not a safety
//!   device.
//! - Unsure counts as somebody there (never lit in full).
//! - A lost camera goes to 30 % light (never black at a party).
//! - Two cameras combine by taking the darker answer at every cell.
//! - *People walk here* zones stay capped at 40 % with no camera at all.
//! - *People welcome* leaves bodies lit except heads, which stay dimmed.

use crate::shadow::{self, ShadowSettings};
use crate::Gray;
use std::collections::VecDeque;

/// Official plain-English name shown in the UI (never "Eye-safe").
pub const FEATURE_NAME: &str = "Beam dimming";

/// First-time comfort notice that must be acknowledged before turning Beam dimming on.
pub const COMFORT_NOTICE: &str =
    "This is a comfort, not a safety device. Do not look into the lens, and keep small children away from it.";

/// Specified low floor (8 %) over a detected shadow patch.
pub const FLOOR_DIM_LEVEL: f32 = 0.08;
/// Higher floor (20 %) ensuring shadows remain detectable on typical walls (`120 -> 24 >= 18`).
pub const SHADOW_VISIBLE_FLOOR: f32 = 0.20;
/// Whole-picture dim level (30 %) when a camera is lost, slow, or cannot tell.
pub const WHOLE_DIM_LEVEL: f32 = 0.30;
/// Whole-picture dim level (10 %) when a connected shadow covers over 45 % (person at lens).
pub const VERY_CLOSE_DIM_LEVEL: f32 = 0.10;
/// Maximum light level (40 %) inside a *People walk here* path zone (works without a camera).
pub const PATH_CAP_LEVEL: f32 = 0.40;
/// Share of watched cells covered by one connected shadow that counts as very close to the lens.
pub const VERY_CLOSE_SHARE: f64 = 0.45;
/// Upper bound on delay (seconds) for full shape dimming.
pub const FAST_DELAY_MAX_SECS: f64 = 0.25;
/// Upper bound on delay (seconds) for standing-only shape dimming.
pub const MID_DELAY_MAX_SECS: f64 = 1.0;
/// Base silhouette margin in metres.
pub const BASE_MARGIN_M: f64 = 0.05;
/// Extra safety time (seconds) added to camera delay + one frame.
pub const EXTRA_TIME_SECS: f64 = 0.05;
/// Minimum assumed movement speed (m/s) when tracking speed is zero or unknown.
pub const MIN_SPEED_MPS: f64 = 0.3;
/// Default perspective depth factor `D / (D - z)` when distance is unknown.
pub const DEFAULT_DEPTH_FACTOR: f64 = 1.5;
/// Seconds a person remains "recently seen" for the no-sudden-white rise limiter.
pub const RECENT_PERSON_WINDOW_SECS: f64 = 10.0;
/// Maximum rise speed (fraction per second): dark to full takes at least 0.5 s.
pub const MAX_RISE_RATE_PER_SEC: f32 = 2.0;

/// Operating strategy picked automatically from measured camera delay (never chosen by hand).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DimmingMode {
    /// Under 0.25 s delay: dim the shape around everyone in the beam.
    ShapeAll,
    /// 0.25 s to 1.0 s delay: dim the shape for standing people; whole picture 30 % while moving.
    ShapeStandingDimMoving,
    /// Over 1.0 s delay: dim the whole picture to 30 % while anybody is in the beam.
    DimWhole,
}

/// Picks the [`DimmingMode`] from measured camera delay in seconds.
#[must_use]
pub fn choose_mode(delay_secs: f64) -> DimmingMode {
    let d = if delay_secs.is_finite() {
        delay_secs.max(0.0)
    } else {
        MID_DELAY_MAX_SECS + 1.0
    };
    if d < FAST_DELAY_MAX_SECS {
        DimmingMode::ShapeAll
    } else if d <= MID_DELAY_MAX_SECS {
        DimmingMode::ShapeStandingDimMoving
    } else {
        DimmingMode::DimWhole
    }
}

/// Plain-English status line describing what the chosen camera delay allows.
#[must_use]
pub fn mode_sentence(mode: DimmingMode, delay_secs: f64) -> String {
    let shown = if delay_secs.is_finite() {
        delay_secs.max(0.0)
    } else {
        0.0
    };
    match mode {
        DimmingMode::ShapeAll => {
            "Light stays off people. Quick turns may still catch some.".to_string()
        }
        DimmingMode::ShapeStandingDimMoving => {
            format!("This camera is {shown:.1} s behind: people walking are lit for a moment.")
        }
        DimmingMode::DimWhole => format!(
            "This camera is {shown:.1} s behind. It can dim the picture after you stepped in, not before. A webcam would be quicker."
        ),
    }
}

/// Computes patch safety margin in metres: `5 cm + speed * (delay + frame + 50 ms) * D/(D-z)`.
#[must_use]
pub fn patch_margin_m(
    speed_mps: f64,
    delay_secs: f64,
    frame_secs: f64,
    depth_factor: Option<f64>,
) -> f64 {
    let v = if speed_mps.is_finite() {
        speed_mps.max(MIN_SPEED_MPS)
    } else {
        MIN_SPEED_MPS
    };
    let d = if delay_secs.is_finite() {
        delay_secs.max(0.0)
    } else {
        0.0
    };
    let f = if frame_secs.is_finite() {
        frame_secs.max(0.0)
    } else {
        0.0
    };
    let k = depth_factor
        .filter(|x| x.is_finite() && *x >= 1.0)
        .unwrap_or(DEFAULT_DEPTH_FACTOR);
    BASE_MARGIN_M + v * (d + f + EXTRA_TIME_SECS) * k
}

/// Converts a metric safety margin into whole raster cells (minimum 1).
#[must_use]
pub fn patch_margin_cells(margin_m: f64, wall_width_m: f64, grid_width: usize) -> usize {
    if wall_width_m <= 0.0 || grid_width == 0 || !margin_m.is_finite() {
        return 1;
    }
    ((margin_m / wall_width_m) * grid_width as f64)
        .ceil()
        .max(1.0) as usize
}

/// What the camera can say about one raster cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Seen {
    /// Empty room clearly visible; full light is allowed.
    Clear,
    /// Somebody (or something unexplained) stands in the beam.
    Somebody,
    /// Camera cannot tell (out of view, too dark, or changing show); dim gently.
    CannotTell,
    /// Brightness change comes only from lumap's own dimming ramp while the show is steady.
    SelfRising,
}

/// Expected empty-room camera frames over the judgement window.
pub struct EmptyRoom<'a> {
    /// Dimmest expected frame (including dimming) in the window.
    pub dimmest: &'a Gray,
    /// Brightest expected frame (including dimming) in the window.
    pub brightest: &'a Gray,
    /// Empty-room frame with the projector dark.
    pub black: &'a Gray,
    /// Dimmest expected undimmed show frame in the window, when known.
    pub show_dimmest: Option<&'a Gray>,
    /// Brightest expected undimmed show frame in the window, when known.
    pub show_brightest: Option<&'a Gray>,
}

/// Judges every cell in `cells` against `observed` and `empty`.
#[must_use]
pub fn judge(
    observed: &Gray,
    empty: &EmptyRoom<'_>,
    cells: &[Option<(u32, u32)>],
    settings: &ShadowSettings,
) -> Vec<Seen> {
    let seen_mask = shadow::outside(observed, empty.dimmest, empty.brightest, settings);
    let two_margin = settings.margin.saturating_mul(2);
    cells
        .iter()
        .map(|cell| {
            let Some((x, y)) = *cell else {
                return Seen::CannotTell;
            };
            if seen_mask.get(x, y) > 0 {
                return Seen::Somebody;
            }
            let lo = empty.dimmest.get(x, y);
            let hi = empty.brightest.get(x, y);
            let blk = empty.black.get(x, y);
            if lo.saturating_sub(blk) < two_margin {
                return Seen::CannotTell;
            }
            if hi.saturating_sub(lo) >= two_margin {
                let show_steady = match (empty.show_dimmest, empty.show_brightest) {
                    (Some(slo), Some(shi)) => {
                        shi.get(x, y).saturating_sub(slo.get(x, y)) < two_margin
                    }
                    _ => false,
                };
                return if show_steady {
                    Seen::SelfRising
                } else {
                    Seen::CannotTell
                };
            }
            Seen::Clear
        })
        .collect()
}

/// True when any single 4-connected shadow covers more than [`VERY_CLOSE_SHARE`] (45 %) of the
/// watched cells (for example, a child stepping right up to the lens).
#[must_use]
pub fn has_very_close_shadow(
    somebody: &[bool],
    watched: &[bool],
    width: usize,
    height: usize,
) -> bool {
    let total = width.saturating_mul(height);
    if total == 0 || somebody.len() < total || watched.len() < total {
        return false;
    }
    let watched_count = watched[..total].iter().filter(|&&w| w).count();
    if watched_count == 0 {
        return false;
    }
    let mut visited = vec![false; total];
    let mut queue = VecDeque::new();
    for start in 0..total {
        if visited[start] || !watched[start] || !somebody[start] {
            continue;
        }
        visited[start] = true;
        queue.push_back(start);
        let mut count = 0usize;
        while let Some(idx) = queue.pop_front() {
            count += 1;
            let (x, y) = (idx % width, idx / width);
            let neighbours = [
                (x > 0).then(|| idx - 1),
                (x + 1 < width).then(|| idx + 1),
                (y > 0).then(|| idx - width),
                (y + 1 < height).then(|| idx + width),
            ];
            for n in neighbours.into_iter().flatten() {
                if !visited[n] && watched[n] && somebody[n] {
                    visited[n] = true;
                    queue.push_back(n);
                }
            }
        }
        if (count as f64) > (watched_count as f64) * VERY_CLOSE_SHARE {
            return true;
        }
    }
    false
}

/// Combines attenuation grids from multiple cameras so the darker value always wins.
#[must_use]
pub fn combine_darker(masks: &[&[f32]], len: usize) -> Vec<f32> {
    let mut out = vec![1.0_f32; len];
    for mask in masks {
        for (dst, &val) in out.iter_mut().zip(mask.iter()) {
            let clean = if val.is_finite() {
                val.clamp(0.0, 1.0)
            } else {
                WHOLE_DIM_LEVEL
            };
            *dst = dst.min(clean);
        }
    }
    out
}

/// Smooth no-sudden-white brightness limiter: drops light immediately, and rises no faster
/// than dark-to-full in 0.5 s whenever somebody was in the beam in the last 10 seconds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RiseLimiter {
    current: f32,
    last_person_s: Option<f64>,
}

impl Default for RiseLimiter {
    fn default() -> Self {
        Self {
            current: 1.0,
            last_person_s: None,
        }
    }
}

impl RiseLimiter {
    /// Creates a new limiter starting at full brightness.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Updates brightness toward `target` at time `now_s` with `dt_s` elapsed.
    pub fn step(&mut self, target: f32, person_present: bool, now_s: f64, dt_s: f64) -> f32 {
        let target = if target.is_finite() {
            target.clamp(0.0, 1.0)
        } else {
            WHOLE_DIM_LEVEL
        };
        if person_present {
            self.last_person_s = Some(now_s);
        }
        if target <= self.current {
            self.current = target;
            return self.current;
        }
        let recent = self
            .last_person_s
            .is_some_and(|t| now_s >= t && now_s - t <= RECENT_PERSON_WINDOW_SECS);
        if !recent {
            self.current = target;
            return self.current;
        }
        let dt = if dt_s.is_finite() {
            dt_s.max(0.0) as f32
        } else {
            0.0
        };
        self.current = (self.current + MAX_RISE_RATE_PER_SEC * dt).min(target);
        self.current
    }
}

/// Inputs describing one frame's attenuation policy.
pub struct DimGridInput<'a> {
    /// Per-cell camera judgement.
    pub seen: &'a [Seen],
    /// Mode chosen from measured camera delay.
    pub mode: DimmingMode,
    /// True when somebody is actively moving.
    pub is_moving: bool,
    /// True when the guard camera stream stopped or timed out.
    pub camera_lost: bool,
    /// True when a connected shadow exceeds [`VERY_CLOSE_SHARE`].
    pub very_close: bool,
    /// Optional *People walk here* mask (capped at 40 % even with no camera).
    pub path_mask: Option<&'a [bool]>,
    /// Optional *People welcome* mask (body stays lit except heads).
    pub welcome_mask: Option<&'a [bool]>,
    /// Optional head guard mask (top quarter + 10 cm), always dimmed even when welcome.
    pub head_mask: Option<&'a [bool]>,
    /// Floor attenuation applied to shadowed cells (for example [`FLOOR_DIM_LEVEL`]).
    pub floor: f32,
}

/// Builds a per-cell attenuation multiplier in `[0.0, 1.0]` enforcing all D1 rules.
#[must_use]
pub fn build_dim_grid(input: &DimGridInput<'_>) -> Vec<f32> {
    let floor = if input.floor.is_finite() {
        input.floor.clamp(0.0, WHOLE_DIM_LEVEL)
    } else {
        FLOOR_DIM_LEVEL
    };
    let any_somebody = input.seen.iter().any(|&s| s == Seen::Somebody);
    let mut out = Vec::with_capacity(input.seen.len());
    for (i, &cell) in input.seen.iter().enumerate() {
        let mut level = if input.very_close {
            VERY_CLOSE_DIM_LEVEL
        } else if input.camera_lost {
            WHOLE_DIM_LEVEL
        } else if (input.mode == DimmingMode::DimWhole && any_somebody)
            || (input.mode == DimmingMode::ShapeStandingDimMoving
                && any_somebody
                && input.is_moving)
        {
            WHOLE_DIM_LEVEL
        } else {
            match cell {
                Seen::Clear | Seen::SelfRising => 1.0,
                Seen::Somebody => floor,
                Seen::CannotTell => WHOLE_DIM_LEVEL,
            }
        };

        let welcome = input
            .welcome_mask
            .and_then(|m| m.get(i))
            .copied()
            .unwrap_or(false);
        let head = input
            .head_mask
            .and_then(|m| m.get(i))
            .copied()
            .unwrap_or(false);
        if welcome && !head && !input.very_close && !input.camera_lost {
            level = 1.0;
        }
        if head {
            level = level.min(floor);
        }
        if input
            .path_mask
            .and_then(|m| m.get(i))
            .copied()
            .unwrap_or(false)
        {
            level = level.min(PATH_CAP_LEVEL);
        }
        out.push(level.clamp(0.0, 1.0));
    }
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn chooses_three_modes_at_01_06_and_16_seconds() {
        assert_eq!(choose_mode(0.1), DimmingMode::ShapeAll);
        assert_eq!(choose_mode(0.6), DimmingMode::ShapeStandingDimMoving);
        assert_eq!(choose_mode(1.6), DimmingMode::DimWhole);
        assert!(mode_sentence(DimmingMode::ShapeAll, 0.1).contains("Light stays off people"));
        assert!(mode_sentence(DimmingMode::ShapeStandingDimMoving, 0.6).contains("0.6 s behind"));
        assert!(mode_sentence(DimmingMode::DimWhole, 1.6).contains("1.6 s behind"));
    }

    #[test]
    fn margin_formula_uses_min_speed_and_depth_factor() {
        let m = patch_margin_m(0.0, 0.1, 0.0, None);
        let expected = 0.05 + 0.3 * (0.1 + 0.05) * 1.5;
        assert!((m - expected).abs() < 1e-6);
        assert!(patch_margin_cells(m, 2.5, 40) >= 2);
    }

    #[test]
    fn judge_marks_clear_somebody_cannot_tell_and_self_rising() {
        let settings = ShadowSettings::default();
        let observed = Gray::from_fn(4, 1, |x, _| match x {
            0 => 200, // clear
            1 => 20,  // dark shadow
            2 => 200, // too dark expected
            _ => 200, // self-rising
        });
        let dimmest = Gray::from_fn(4, 1, |x, _| match x {
            2 => 30,
            3 => 100,
            _ => 200,
        });
        let brightest = Gray::from_fn(4, 1, |x, _| if x == 2 { 30 } else { 200 });
        let black = Gray::from_fn(4, 1, |_, _| 20);
        let show_steady = Gray::from_fn(4, 1, |_, _| 200);
        let empty = EmptyRoom {
            dimmest: &dimmest,
            brightest: &brightest,
            black: &black,
            show_dimmest: Some(&show_steady),
            show_brightest: Some(&show_steady),
        };
        let cells = [Some((0, 0)), Some((1, 0)), Some((2, 0)), Some((3, 0)), None];
        let out = judge(&observed, &empty, &cells, &settings);
        assert_eq!(out[0], Seen::Clear);
        assert_eq!(out[2], Seen::CannotTell);
        assert_eq!(out[3], Seen::SelfRising);
        assert_eq!(out[4], Seen::CannotTell);
    }

    #[test]
    fn very_close_component_triggers_ten_percent_dim() {
        let watched = vec![true; 16];
        let mut somebody = vec![false; 16];
        for slot in &mut somebody[..8] {
            *slot = true;
        }
        assert!(has_very_close_shadow(&somebody, &watched, 4, 4));
        let grid = build_dim_grid(&DimGridInput {
            seen: &[Seen::Clear, Seen::Somebody],
            mode: DimmingMode::ShapeAll,
            is_moving: false,
            camera_lost: false,
            very_close: true,
            path_mask: None,
            welcome_mask: None,
            head_mask: None,
            floor: FLOOR_DIM_LEVEL,
        });
        assert_eq!(grid, vec![VERY_CLOSE_DIM_LEVEL, VERY_CLOSE_DIM_LEVEL]);
    }

    #[test]
    fn rise_limiter_drops_fast_and_rises_over_half_second_after_person() {
        let mut lim = RiseLimiter::new();
        assert!((lim.step(FLOOR_DIM_LEVEL, true, 1.0, 0.1) - FLOOR_DIM_LEVEL).abs() < 1e-6);
        let after_100ms = lim.step(1.0, false, 1.1, 0.1);
        assert!((after_100ms - (FLOOR_DIM_LEVEL + 0.2)).abs() < 1e-5);
        let after_600ms = lim.step(1.0, false, 1.6, 0.5);
        assert!((after_600ms - 1.0).abs() < 1e-5);
    }

    #[test]
    fn path_cap_head_guard_camera_lost_and_darker_camera_wins() {
        let lost = build_dim_grid(&DimGridInput {
            seen: &[Seen::Clear, Seen::Clear],
            mode: DimmingMode::ShapeAll,
            is_moving: false,
            camera_lost: true,
            very_close: false,
            path_mask: Some(&[false, true]),
            welcome_mask: None,
            head_mask: None,
            floor: FLOOR_DIM_LEVEL,
        });
        assert_eq!(lost, vec![WHOLE_DIM_LEVEL, WHOLE_DIM_LEVEL]);

        let welcome = build_dim_grid(&DimGridInput {
            seen: &[Seen::Somebody, Seen::Somebody, Seen::Clear],
            mode: DimmingMode::ShapeAll,
            is_moving: false,
            camera_lost: false,
            very_close: false,
            path_mask: Some(&[false, false, true]),
            welcome_mask: Some(&[true, true, false]),
            head_mask: Some(&[false, true, false]),
            floor: FLOOR_DIM_LEVEL,
        });
        assert_eq!(welcome, vec![1.0, FLOOR_DIM_LEVEL, PATH_CAP_LEVEL]);

        let merged = combine_darker(&[&[1.0, 0.3, 0.8], &[0.4, 0.9, 0.2]], 3);
        assert_eq!(merged, vec![0.4, 0.3, 0.2]);
    }
}
