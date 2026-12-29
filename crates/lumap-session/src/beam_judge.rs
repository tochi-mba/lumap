//! Pure beam-dimming judgement helpers: cannot-tell detection, latency-scaled patch width,
//! delay-based operating mode, very-close (lens) detection, and lost-camera hold snapshots.
//!
//! All rules follow owner decision D1:
//! - Unsure counts as somebody there (never lit in full).
//! - No change puts more light on a person than before (except a lost camera going to 30 %,
//!   explicitly decided in D1, while places where somebody stood stay dark for Hold's wait).

use super::ramp::{DARK, DIM_30};
use crate::scan::multicam::AuxScanView;
use lumap_render::scene::BeamRaster;
use lumap_vision::{shadow, Gray};
use std::time::Instant;

/// Minimum raster dilation radius (pixels) matching the original fixed edge.
pub const MIN_GROW: usize = 3;
/// Assumed walking speed (m/s) when tracking speed is unknown (unsure counts as worse case).
pub const WALK_SPEED_MPS: f64 = 1.4;
/// Assumed depth ratio `D / (D - z)` when the person's distance is not known.
pub const DEFAULT_D_OVER_DZ: f64 = 1.5;
/// Assumed projected picture width (m) on the wall when not known.
pub const DEFAULT_WALL_WIDTH_M: f64 = 2.5;
/// Default duration of one camera frame (30 fps) when not measured.
pub const DEFAULT_FRAME_SECS: f64 = 1.0 / 30.0;
/// Fixed safety margin (s) added to lag + one frame in the width formula.
pub const PATCH_EXTRA_SECS: f64 = 0.05;
/// Base margin (m) added around the detected silhouette.
pub const PATCH_BASE_M: f64 = 0.05;
/// Share of the watched picture covered by one connected shape that counts as right at the
/// lens (takes the whole picture down to 10 % at once).
pub const VERY_CLOSE_SHARE: f64 = 0.45;
/// Projector-minus-black luma contrast below which 30 % light cannot clear the `2 * margin`
/// threshold automatically (120 * 0.30 = 36 = 2 * 18).
pub const WEAK_CONTRAST_LEVELS: u8 = 120;
/// Threshold between fast shaped mode and standing-only shaped mode (ms).
pub const DELAY_FAST_MS: u64 = 250;
/// Threshold above which the whole picture dims while anybody is in the beam (ms).
pub const DELAY_SLOW_MS: u64 = 1000;
/// Minimum seconds the whole picture stays dimmed at 30 % after movement is seen in
/// [`DelayMode::ShapeStandingDimMoving`].
pub const MOVE_HOLD_SECS: f64 = 1.0;
/// Settling time (s) added to camera lag + slack while probing at 20 % so the 0.1 s ramp from
/// dark to `PROBE_20` sits cleanly inside the camera's judgement window.
pub(super) const PROBE_SETTLE_SECS: f64 = 0.25;

#[derive(Debug, Clone, Copy, PartialEq)]
enum HoldPhase {
    Idle,
    Holding,
    Probing { started_at: f64 },
}

/// Keeps light off for a while where somebody was seen, then probes at `PROBE_20` (never past
/// 20 %) until the camera's picture arrives, so nobody standing still is ever flashed in full.
pub(super) struct Hold {
    until: Vec<f64>,
    wait: Vec<f64>,
    phase: Vec<HoldPhase>,
    last_cleared: Vec<f64>,
    relapse: f64,
    probe_wait: f64,
    width: usize,
    height: usize,
    base_secs: f64,
    max_secs: f64,
}

impl Hold {
    pub(super) fn new(
        raster: (u32, u32),
        base_secs: f64,
        max_secs: f64,
        relapse: f64,
        probe_wait: f64,
    ) -> Self {
        let (width, height) = (raster.0 as usize, raster.1 as usize);
        let n = width * height;
        Self {
            until: vec![f64::NEG_INFINITY; n],
            wait: vec![base_secs; n],
            phase: vec![HoldPhase::Idle; n],
            last_cleared: vec![f64::NEG_INFINITY; n],
            relapse,
            probe_wait,
            width,
            height,
            base_secs,
            max_secs,
        }
    }

    #[cfg(test)]
    pub(super) fn update(&mut self, seen: &[bool], t: f64) -> Vec<bool> {
        let verdicts: Vec<Seen> = seen
            .iter()
            .map(|&s| if s { Seen::Somebody } else { Seen::Clear })
            .collect();
        self.update_with_probe(&verdicts, t).0
    }

    /// Advances Hold from per-cell verdicts, returning `(dark_mask, probe_mask)`.
    /// Pixels in `probe_mask` stay capped at 20 % until the camera confirms empty.
    pub(super) fn update_with_probe(
        &mut self,
        verdicts: &[Seen],
        t: f64,
    ) -> (Vec<bool>, Vec<bool>) {
        let n = self.until.len();
        let (mut dark_mask, mut probe_mask) = (vec![false; n], vec![false; n]);
        for (i, &verdict) in verdicts.iter().enumerate() {
            if verdict == Seen::Somebody {
                let fresh_hit = match self.phase[i] {
                    HoldPhase::Holding => t >= self.until[i],
                    HoldPhase::Probing { .. } | HoldPhase::Idle => true,
                };
                if fresh_hit {
                    let again = match self.phase[i] {
                        HoldPhase::Probing { started_at } => {
                            t - started_at < self.probe_wait + self.relapse
                        }
                        HoldPhase::Holding => t - self.until[i] < self.relapse,
                        HoldPhase::Idle => t - self.last_cleared[i] < self.relapse,
                    };
                    self.wait[i] = if again {
                        (self.wait[i] * 2.0).min(self.max_secs)
                    } else {
                        self.base_secs
                    };
                }
                self.until[i] = t + self.wait[i];
                self.phase[i] = HoldPhase::Holding;
                dark_mask[i] = true;
                continue;
            }
            match self.phase[i] {
                HoldPhase::Idle => {}
                HoldPhase::Holding if t >= self.until[i] => {
                    self.phase[i] = HoldPhase::Probing { started_at: t };
                    probe_mask[i] = true;
                }
                HoldPhase::Holding => dark_mask[i] = true,
                HoldPhase::Probing { started_at } if t < started_at + self.probe_wait => {
                    probe_mask[i] = true;
                }
                HoldPhase::Probing { .. } if verdict == Seen::Clear => {
                    self.phase[i] = HoldPhase::Idle;
                    self.until[i] = f64::NEG_INFINITY;
                    self.last_cleared[i] = t;
                }
                HoldPhase::Probing { .. } => {
                    self.wait[i] = (self.wait[i] * 2.0).min(self.max_secs);
                    self.until[i] = t + self.wait[i];
                    self.phase[i] = HoldPhase::Holding;
                    dark_mask[i] = true;
                }
            }
        }
        (dark_mask, probe_mask)
    }

    /// Remaining hold duration per pixel, dilated by `grow`, keeping held and probing places
    /// dark if the camera is lost. Uses a separable `O(W * H)` sliding-window maximum so large
    /// camera lags stay fast.
    pub(super) fn remaining_grown(&self, t: f64, grow: usize) -> Vec<f32> {
        let (w, h) = (self.width, self.height);
        let mut src = vec![0.0f32; w * h];
        let mut any = false;
        for (i, &phase) in self.phase.iter().enumerate() {
            let rem = match phase {
                HoldPhase::Idle => 0.0,
                HoldPhase::Holding => (self.until[i] - t).max(0.0) as f32,
                HoldPhase::Probing { started_at } => {
                    (started_at + self.probe_wait - t).max(0.0) as f32
                }
            };
            if rem > 0.0 {
                src[i] = rem;
                any = true;
            }
        }
        if !any || grow == 0 || w == 0 || h == 0 {
            return src;
        }
        let mut horiz = vec![0.0f32; w * h];
        let mut deque = std::collections::VecDeque::with_capacity(w.min(2 * grow + 1));
        for y in 0..h {
            let row = y * w;
            sliding_max_1d(
                &src[row..row + w],
                &mut horiz[row..row + w],
                grow,
                &mut deque,
            );
        }
        let mut out = vec![0.0f32; w * h];
        let mut col_in = vec![0.0f32; h];
        let mut col_out = vec![0.0f32; h];
        for x in 0..w {
            for (y, slot) in col_in.iter_mut().enumerate() {
                *slot = horiz[y * w + x];
            }
            sliding_max_1d(&col_in, &mut col_out, grow, &mut deque);
            for (y, &val) in col_out.iter().enumerate() {
                out[y * w + x] = val;
            }
        }
        out
    }
}

fn sliding_max_1d(
    src: &[f32],
    dst: &mut [f32],
    grow: usize,
    deque: &mut std::collections::VecDeque<(usize, f32)>,
) {
    let n = src.len();
    deque.clear();
    let push_val = |dq: &mut std::collections::VecDeque<(usize, f32)>, idx: usize, val: f32| {
        while dq.back().is_some_and(|&(_, back)| back <= val) {
            dq.pop_back();
        }
        dq.push_back((idx, val));
    };
    for (idx, &val) in src.iter().enumerate().take(grow.min(n)) {
        push_val(deque, idx, val);
    }
    for (i, slot) in dst.iter_mut().enumerate().take(n) {
        if let Some(hi) = i.checked_add(grow).filter(|&hi| hi < n) {
            push_val(deque, hi, src[hi]);
        }
        let lo = i.saturating_sub(grow);
        while deque.front().is_some_and(|&(idx, _)| idx < lo) {
            deque.pop_front();
        }
        *slot = deque.front().map_or(0.0, |&(_, val)| val);
    }
}

/// Raises `data` to at least `cap` (darkness ceiling) within `grow` pixels of a `true` entry.
/// Separable `O(W * H)` pass matching the Chebyshev square dilation exactly.
pub(super) fn grow_cap(
    data: &mut [u8],
    mask: &[bool],
    (w, h): (usize, usize),
    grow: usize,
    cap: u8,
) {
    if w == 0 || h == 0 || !mask.iter().any(|&b| b) {
        return;
    }
    if grow == 0 {
        for (dst, &hit) in data.iter_mut().zip(mask) {
            if hit {
                *dst = (*dst).max(cap);
            }
        }
        return;
    }
    let mut horiz = vec![false; w * h];
    for y in 0..h {
        let row = y * w;
        let mut last = usize::MAX;
        for x in 0..w {
            if mask[row + x] {
                last = x;
            }
            if last != usize::MAX && x - last <= grow {
                horiz[row + x] = true;
            }
        }
        last = usize::MAX;
        for x in (0..w).rev() {
            if mask[row + x] {
                last = x;
            }
            if last != usize::MAX && last - x <= grow {
                horiz[row + x] = true;
            }
        }
    }
    for x in 0..w {
        let mut last = usize::MAX;
        for y in 0..h {
            if horiz[y * w + x] {
                last = y;
            }
            if last != usize::MAX && y - last <= grow {
                let slot = &mut data[y * w + x];
                *slot = (*slot).max(cap);
            }
        }
        last = usize::MAX;
        for y in (0..h).rev() {
            if horiz[y * w + x] {
                last = y;
            }
            if last != usize::MAX && last - y <= grow {
                let slot = &mut data[y * w + x];
                *slot = (*slot).max(cap);
            }
        }
    }
}

/// What the camera can say about one raster cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Seen {
    /// Empty room clearly visible; full light is allowed.
    Clear,
    /// Somebody (or something unexplained) is there; Hold turns it dark.
    Somebody,
    /// Camera cannot tell (out of view, too dark for a shadow, or show changing fast);
    /// held at 30 % light, never lit in full.
    CannotTell,
    /// Changing only because of lumap's own dimming ramp while the show itself is steady;
    /// holds the current ramp level instead of falling back to 30 %.
    SelfRising,
}

/// What the camera expects to see of the empty room across the judgement window.
pub struct EmptyRoom<'a> {
    /// Dimmest expected camera picture (including dimming) in the window.
    pub dimmest: &'a Gray,
    /// Brightest expected camera picture (including dimming) in the window.
    pub brightest: &'a Gray,
    /// Empty room picture with the projector dark.
    pub black: &'a Gray,
    /// Dimmest expected camera picture of the undimmed show in the window, when known.
    pub show_dimmest: Option<&'a Gray>,
    /// Brightest expected camera picture of the undimmed show in the window, when known.
    pub show_brightest: Option<&'a Gray>,
}

/// Judges every raster cell in `cells` against `observed` and `empty`.
///
/// Mirrors the `in_the_light::judge` contract specified in `beam-says-when-it-cannot-tell`:
/// - `outside` marks `Seen::Somebody` (takes precedence over everything).
/// - Out of camera view (`cells[i]` is `None`) marks `Seen::CannotTell`.
/// - Too dark for a shadow to show (`dimmest - black < 2 * margin`) marks `Seen::CannotTell`.
/// - Picture changing over the window (`brightest - dimmest >= 2 * margin`) marks
///   `Seen::CannotTell`, unless the undimmed show is steady (`show_spread < 2 * margin`),
///   in which case the change is only lumap's own dimming ramp and returns `Seen::SelfRising`.
#[must_use]
pub fn judge(
    observed: &Gray,
    empty: &EmptyRoom<'_>,
    cells: &[Option<(u32, u32)>],
    settings: &shadow::ShadowSettings,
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

/// True when `view`'s projector is too weak (`white - black < 120` levels on most watched
/// pixels) for a 30 % dim level to clear the `2 * margin` shadow threshold on its own.
#[must_use]
pub fn is_weak_projector(view: &AuxScanView) -> bool {
    is_weak_projector_parts(&view.white, &view.black, &view.corr)
}

/// Same weakness check as [`is_weak_projector`], over raw scan images and correspondence so a
/// main camera's `ScanData` can be checked identically to an [`AuxScanView`].
#[must_use]
pub fn is_weak_projector_parts(
    white: &Gray,
    black: &Gray,
    corr: &lumap_vision::correspondence::Correspondence,
) -> bool {
    let (w, h) = (white.width, white.height);
    if w == 0 || h == 0 || (black.width, black.height) != (w, h) {
        return true;
    }
    let (mut strong, mut total) = (0usize, 0usize);
    let (cw, ch) = (corr.cam_w, corr.cam_h);
    let step_x = (w / 64).max(1);
    let step_y = (h / 36).max(1);
    let mut y = 0;
    while y < h {
        let mut x = 0;
        while x < w {
            let watched = cw == w && ch == h && corr.get(x, y).is_some();
            if watched {
                total += 1;
                if white.get(x, y).saturating_sub(black.get(x, y)) >= WEAK_CONTRAST_LEVELS {
                    strong += 1;
                }
            }
            x += step_x;
        }
        y += step_y;
    }
    total > 0 && strong * 2 < total
}

/// Returns `true` when any single 4-connected shape of `somebody` covers more than
/// [`VERY_CLOSE_SHARE`] (45 %) of the watched raster cells.
#[must_use]
pub fn very_close_component(
    somebody: &[bool],
    watched: &[bool],
    width: usize,
    height: usize,
) -> bool {
    let n = width * height;
    if somebody.len() != n || watched.len() != n {
        return false;
    }
    let watched_total = watched.iter().filter(|&&w| w).count();
    if watched_total == 0 {
        return false;
    }
    let mut visited = vec![false; n];
    let mut stack = Vec::new();
    for start in 0..n {
        if visited[start] || !watched[start] || !somebody[start] {
            continue;
        }
        visited[start] = true;
        stack.push(start);
        let mut size = 0usize;
        while let Some(i) = stack.pop() {
            size += 1;
            let (x, y) = (i % width, i / width);
            if x > 0 {
                let j = i - 1;
                if !visited[j] && watched[j] && somebody[j] {
                    visited[j] = true;
                    stack.push(j);
                }
            }
            if x + 1 < width {
                let j = i + 1;
                if !visited[j] && watched[j] && somebody[j] {
                    visited[j] = true;
                    stack.push(j);
                }
            }
            if y > 0 {
                let j = i - width;
                if !visited[j] && watched[j] && somebody[j] {
                    visited[j] = true;
                    stack.push(j);
                }
            }
            if y + 1 < height {
                let j = i + width;
                if !visited[j] && watched[j] && somebody[j] {
                    visited[j] = true;
                    stack.push(j);
                }
            }
        }
        if (size as f64) / (watched_total as f64) > VERY_CLOSE_SHARE {
            return true;
        }
    }
    false
}

/// Width (m) of the dark margin around a detected person:
/// `5 cm + speed * (lag + one_frame + 50 ms) * D/(D-z)`.
#[must_use]
pub fn patch_width_m(speed_mps: f64, lag_secs: f64, frame_secs: f64, d_over_dz: f64) -> f64 {
    let speed = speed_mps.max(0.0);
    let lag = lag_secs.max(0.0);
    let frame = frame_secs.max(0.0);
    let ratio = d_over_dz.max(1.0);
    PATCH_BASE_M + speed * (lag + frame + PATCH_EXTRA_SECS) * ratio
}

/// Converts a dark patch width in meters into raster pixels across `raster_width`, never
/// narrower than [`MIN_GROW`] (3 pixels).
#[must_use]
pub fn grow_cells(width_m: f64, wall_width_m: f64, raster_width: u32) -> usize {
    let wall = if wall_width_m.is_finite() && wall_width_m > 0.0 {
        wall_width_m
    } else {
        DEFAULT_WALL_WIDTH_M
    };
    let cell_m = wall / f64::from(raster_width.max(1));
    let raw = (width_m.max(0.0) / cell_m).ceil() as usize;
    raw.max(MIN_GROW).min(raster_width as usize)
}

/// Convenience: dark patch dilation radius (raster pixels) for `lag_secs` using default
/// walking pace, frame time, depth ratio, and wall width.
#[must_use]
pub fn grow_cells_for_lag(lag_secs: f64, raster_width: u32) -> usize {
    let width = patch_width_m(
        WALK_SPEED_MPS,
        lag_secs,
        DEFAULT_FRAME_SECS,
        DEFAULT_D_OVER_DZ,
    );
    grow_cells(width, DEFAULT_WALL_WIDTH_M, raster_width)
}

/// Which of the three dimming strategies applies for a camera's measured delay.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DelayMode {
    /// Under 0.25 s: shaped dark patch follows people.
    Shape,
    /// 0.25 s to 1.0 s: shaped dark patch while standing; whole picture to 30 % while moving.
    ShapeStandingDimMoving,
    /// Over 1.0 s (or unmeasured): whole picture to 30 % while anybody is in the beam.
    DimWhole,
}

/// Chooses the operating mode purely from `lag_ms` (`0` means unmeasured, treated as > 1 s).
#[must_use]
pub fn delay_mode(lag_ms: u64) -> DelayMode {
    if lag_ms == 0 || lag_ms > DELAY_SLOW_MS {
        DelayMode::DimWhole
    } else if lag_ms < DELAY_FAST_MS {
        DelayMode::Shape
    } else {
        DelayMode::ShapeStandingDimMoving
    }
}

/// The card line explaining how well beam dimming can work at `lag_ms` (`0` = unmeasured).
#[must_use]
pub fn delay_note(lag_ms: u64) -> String {
    match delay_mode(lag_ms) {
        DelayMode::Shape => {
            "Light stays off people. Quick turns may still catch some.".to_string()
        }
        DelayMode::ShapeStandingDimMoving => {
            let s = lag_ms as f64 / 1000.0;
            format!("This camera is {s:.1} s behind: people walking are lit for a moment.")
        }
        DelayMode::DimWhole if lag_ms == 0 => {
            "This camera's delay is not measured. It can dim the picture after you stepped in, not before. A webcam would be quicker.".to_string()
        }
        DelayMode::DimWhole => {
            let s = lag_ms as f64 / 1000.0;
            format!(
                "This camera is {s:.1} s behind. It can dim the picture after you stepped in, not before. A webcam would be quicker."
            )
        }
    }
}

/// Returns `true` when `cur` shows a person who moved compared to `prev`.
#[must_use]
pub fn masks_show_motion(prev: &[bool], cur: &[bool]) -> bool {
    if prev.len() != cur.len() {
        return cur.iter().any(|&v| v);
    }
    let (mut inter, mut union, mut cur_count) = (0usize, 0usize, 0usize);
    for (&a, &b) in prev.iter().zip(cur) {
        if b {
            cur_count += 1;
        }
        if a && b {
            inter += 1;
        }
        if a || b {
            union += 1;
        }
    }
    if cur_count == 0 {
        return false;
    }
    if union == 0 {
        return false;
    }
    // Any meaningful shift (IoU < 0.85) counts as movement (unsure counts as moving).
    (inter as f64) / (union as f64) < 0.85
}

/// Snapshot of where `Hold` is keeping somebody dark, anchored to wall-clock `at`, so those
/// places stay dark even if the camera is lost before `Hold` expires.
#[derive(Debug, Clone)]
pub struct PersonHold {
    /// Raster width.
    pub width: u32,
    /// Raster height.
    pub height: u32,
    /// Moment this snapshot was taken.
    pub at: Instant,
    /// Remaining dark-hold seconds per raster pixel (`0.0` = not held for a person).
    pub remaining_secs: Vec<f32>,
}

impl PersonHold {
    /// Returns the lost-camera raster at `now`: 30 % overall (by owner decision D1), with
    /// every pixel whose `Hold` wait has not yet expired kept completely dark (`255`).
    #[must_use]
    pub fn lost_raster_at(&self, now: Instant) -> BeamRaster {
        let elapsed = now.saturating_duration_since(self.at).as_secs_f32();
        let data = self
            .remaining_secs
            .iter()
            .map(|&rem| if rem > elapsed { DARK } else { DIM_30 })
            .collect();
        BeamRaster {
            width: self.width,
            height: self.height,
            data,
        }
    }

    /// True if any pixel still has an active person hold at `now`.
    #[must_use]
    pub fn any_active_at(&self, now: Instant) -> bool {
        let elapsed = now.saturating_duration_since(self.at).as_secs_f32();
        self.remaining_secs.iter().any(|&rem| rem > elapsed)
    }
}
