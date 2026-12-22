//! Shared expected camera picture under what the projectors are showing.
//!
//! Keeps the last 6 seconds of each projector's picture (`160x90` grey, ~20 a second) and 26 s of
//! coarse cell brightnesses, fits camera delay (`0..=6 s` in `50 ms` steps) without test
//! patterns, maps the delayed range (`+-100 ms`, `3x3` neighbours) through each scan's map, and
//! fits one per-frame exposure `(gain, offset)` from the middle half of cells so auto-exposure and
//! moving looks never read as people in the room.

use crate::correspondence::Correspondence;
use crate::{Gray, Rgba};
use lumap_core::geom::Vec2;
use std::collections::{HashMap, VecDeque};
use std::sync::Arc;

/// Width of stored projector expectations.
pub const SHOWN_W: u32 = 160;
/// Height of stored projector expectations.
pub const SHOWN_H: u32 = 90;
/// Seconds of full `160x90` projector history kept per projector.
pub const HISTORY_SECS: f64 = 6.2;
/// Seconds of coarse cell brightnesses kept per projector (`20 s` window + `6 s` max delay).
pub const COARSE_SECS: f64 = 26.2;
/// Seconds of coarse camera brightnesses kept per projector for delay correlation.
const CAM_COARSE_SECS: f64 = 20.2;
/// Maximum camera-behind-projector delay searched, in seconds.
pub const DELAY_MAX_SECS: f64 = 6.0;
/// Delay search step in seconds (`50 ms`).
pub const DELAY_STEP_SECS: f64 = 0.05;
/// Temporal forgiveness either side of `t - delay`, in seconds (`100 ms`).
pub const WINDOW_SECS: f64 = 0.10;
/// Minimum interval between stored projector snapshots (~20 Hz).
const MIN_SAMPLE_DT: f64 = 0.045;
/// Coarse grid columns and rows for delay tracking.
const COARSE_COLS: usize = 6;
const COARSE_ROWS: usize = 4;
const COARSE_CELLS: usize = COARSE_COLS * COARSE_ROWS;
/// Minimum overlap (seconds) before updating delay from correlation.
const MIN_OVERLAP_SECS: f64 = 2.0;
/// Minimum shown variation (grey levels) for a cell to vote on delay.
const MIN_CELL_STD: f64 = 4.0;
/// Minimum time between delay re-estimations when delay is already known.
const DELAY_REFRESH_SECS: f64 = 0.4;
/// Minimum luminance level (1/5 of white) to lift around a hand on a dark wall.
pub const MIN_HAND_LIGHT: u8 = 51;

/// Scan correspondence and calibration photos for one projector as this camera sees it.
#[derive(Clone)]
pub struct ScanView {
    /// Camera pixel -> projector pixel correspondence.
    pub corr: Arc<Correspondence>,
    /// Camera view with projector full white.
    pub white: Arc<Gray>,
    /// Camera view with projector black.
    pub black: Arc<Gray>,
}

/// Expected camera brightness range for the current frame, already exposure-fitted.
#[derive(Debug, Clone)]
pub struct ExpectedRange {
    /// Camera picture width.
    pub width: u32,
    /// Camera picture height.
    pub height: u32,
    /// Lowest expected camera luma at each pixel (after exposure fit).
    pub lo: Vec<u8>,
    /// Highest expected camera luma at each pixel (after exposure fit).
    pub hi: Vec<u8>,
    /// True where this pixel lies within at least one projector's scanned reach.
    pub reach: Vec<bool>,
    /// Fitted global exposure gain (`observed ≈ gain * expected + offset`).
    pub gain: f32,
    /// Fitted global exposure offset.
    pub offset: f32,
}

impl ExpectedRange {
    /// Distance in grey levels by which `observed` lies outside `[lo, hi]`, or `0` outside reach.
    #[must_use]
    pub fn outside(&self, x: u32, y: u32, observed: u8) -> u8 {
        if x >= self.width || y >= self.height {
            return 0;
        }
        let i = y as usize * self.width as usize + x as usize;
        if !self.reach.get(i).copied().unwrap_or(false) {
            return 0;
        }
        self.lo[i]
            .saturating_sub(observed)
            .max(observed.saturating_sub(self.hi[i]))
    }

    /// Upper-bound expected camera luma image (zero outside projector reach).
    #[must_use]
    pub fn as_hi_gray(&self) -> Gray {
        let data = self
            .hi
            .iter()
            .zip(&self.reach)
            .map(|(&h, &r)| if r { h } else { 0 })
            .collect();
        gray(self.width, self.height, data)
    }

    /// Lower-bound expected camera luma image (zero outside projector reach).
    #[must_use]
    pub fn as_lo_gray(&self) -> Gray {
        let data = self
            .lo
            .iter()
            .zip(&self.reach)
            .map(|(&l, &r)| if r { l } else { 0 })
            .collect();
        gray(self.width, self.height, data)
    }
}

fn gray(width: u32, height: u32, data: Vec<u8>) -> Gray {
    Gray {
        width,
        height,
        data,
    }
}

#[derive(Clone)]
struct ShownFrame {
    t: f64,
    luma: Gray,
}

struct CachedScan {
    view: ScanView,
    /// Downsampled camera pixel indices belonging to each coarse projector cell.
    cell_pixels: [Vec<usize>; COARSE_CELLS],
}

impl CachedScan {
    fn new(view: ScanView) -> Self {
        let mut cell_pixels: [Vec<usize>; COARSE_CELLS] = std::array::from_fn(|_| Vec::new());
        let (cw, ch) = (view.corr.cam_w, view.corr.cam_h);
        if cw > 0
            && ch > 0
            && view.white.width == cw
            && view.white.height == ch
            && view.black.width == cw
            && view.black.height == ch
        {
            let step_x = (cw / 48).max(1);
            let step_y = (ch / 27).max(1);
            let pw = f64::from(view.corr.proj_w.max(1));
            let ph = f64::from(view.corr.proj_h.max(1));
            for y in (0..ch).step_by(step_y as usize) {
                for x in (0..cw).step_by(step_x as usize) {
                    let i = y as usize * cw as usize + x as usize;
                    if view.white.data[i].saturating_sub(view.black.data[i]) < 12 {
                        continue;
                    }
                    let Some(p) = view.corr.get(x, y) else {
                        continue;
                    };
                    let col = ((p.x / pw) * COARSE_COLS as f64)
                        .floor()
                        .clamp(0.0, (COARSE_COLS - 1) as f64)
                        as usize;
                    let row = ((p.y / ph) * COARSE_ROWS as f64)
                        .floor()
                        .clamp(0.0, (COARSE_ROWS - 1) as f64)
                        as usize;
                    cell_pixels[row * COARSE_COLS + col].push(i);
                }
            }
        }
        Self { view, cell_pixels }
    }
}

struct ProjectorMem {
    frames: VecDeque<ShownFrame>,
    coarse_shown: VecDeque<(f64, [f32; COARSE_CELLS])>,
    coarse_cam: VecDeque<(f64, [f32; COARSE_CELLS])>,
    scan: Option<CachedScan>,
    delay: f64,
    has_delay: bool,
    too_late: bool,
    last_delay_fit: Option<f64>,
}

impl Default for ProjectorMem {
    fn default() -> Self {
        Self {
            frames: VecDeque::new(),
            coarse_shown: VecDeque::new(),
            coarse_cam: VecDeque::new(),
            scan: None,
            delay: 0.0,
            has_delay: false,
            too_late: false,
            last_delay_fit: None,
        }
    }
}

/// Per-camera expectation engine shared across motion, presence, zones, spots, shadows and hands.
#[derive(Default)]
pub struct Expect {
    projectors: HashMap<String, ProjectorMem>,
    /// Keep to the delay that was measured, and never work one out from the pictures.
    pub only_told: bool,
}

impl Expect {
    /// Creates an empty expectation store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets or updates the scan view for `projector`, seeding `initial_delay` (seconds) if no
    /// delay has been fitted yet.
    pub fn set_scan(&mut self, projector: &str, view: ScanView, initial_delay: Option<f64>) {
        let mem = self.projectors.entry(projector.to_string()).or_default();
        if let Some(d) = initial_delay.filter(|d| !mem.has_delay && d.is_finite() && *d >= 0.0) {
            mem.delay = d.min(DELAY_MAX_SECS);
        }
        let unchanged = mem.scan.as_ref().is_some_and(|s| {
            Arc::ptr_eq(&s.view.corr, &view.corr)
                && Arc::ptr_eq(&s.view.white, &view.white)
                && Arc::ptr_eq(&s.view.black, &view.black)
        });
        if !unchanged {
            mem.scan = Some(CachedScan::new(view));
            mem.coarse_cam.clear();
        }
    }

    /// Drops projectors not in `active`.
    pub fn retain_projectors(&mut self, active: &[&str]) {
        self.projectors
            .retain(|id, _| active.contains(&id.as_str()));
    }

    /// True when `projector` currently has both a scan view and recorded shown frames.
    #[must_use]
    pub fn has_projector(&self, projector: &str) -> bool {
        self.projectors
            .get(projector)
            .is_some_and(|m| m.scan.is_some() && !m.frames.is_empty())
    }

    /// Records a frame shown by `projector` at time `t` (seconds). Automatically scales to
    /// `160x90` and thins to ~20 Hz while pruning frames older than 6 s and coarse history older
    /// than 26 s.
    pub fn push_shown(&mut self, projector: &str, shown: &Gray, t: f64) {
        if !t.is_finite() || shown.width == 0 || shown.height == 0 {
            return;
        }
        let mem = self.projectors.entry(projector.to_string()).or_default();
        if mem.frames.back().is_some_and(|last| t < last.t - 1e-6) {
            mem.frames.clear();
            mem.coarse_shown.clear();
            mem.coarse_cam.clear();
            mem.last_delay_fit = None;
        }
        if mem
            .frames
            .back()
            .is_some_and(|last| t - last.t < MIN_SAMPLE_DT)
        {
            return;
        }
        let small = resize_gray(shown, SHOWN_W, SHOWN_H);
        let cells = coarse_grid(&small);
        mem.frames.push_back(ShownFrame { t, luma: small });
        while mem
            .frames
            .front()
            .is_some_and(|f| t - f.t > HISTORY_SECS && mem.frames.len() > 2)
        {
            mem.frames.pop_front();
        }
        mem.coarse_shown.push_back((t, cells));
        while mem
            .coarse_shown
            .front()
            .is_some_and(|(ft, _)| t - *ft > COARSE_SECS)
        {
            mem.coarse_shown.pop_front();
        }
    }

    /// Current estimated delay in seconds for `projector`, if fitted or seeded.
    #[must_use]
    pub fn delay(&self, projector: &str) -> Option<f64> {
        let mem = self.projectors.get(projector)?;
        (mem.has_delay || mem.delay > 0.0).then_some(mem.delay)
    }

    /// True if any projector's delay appears to have exceeded 6 seconds.
    #[must_use]
    pub fn any_too_late(&self) -> bool {
        self.projectors.values().any(|m| m.too_late)
    }

    /// Computes the exposure-fitted [`ExpectedRange`] for camera picture `observed` at `t`
    /// seconds, updating delay estimates from coarse histories without test patterns.
    /// Returns `None` when no matching scanned projector has shown frames yet.
    #[allow(clippy::too_many_lines)]
    pub fn observe(&mut self, observed: &Gray, t: f64) -> Option<ExpectedRange> {
        let (w, h) = (observed.width, observed.height);
        if w == 0 || h == 0 || !t.is_finite() {
            return None;
        }
        let n = w as usize * h as usize;
        if observed.data.len() < n {
            return None;
        }

        // Update coarse camera samples and delay estimates for matching projectors.
        for mem in self.projectors.values_mut() {
            let Some(scan) = &mem.scan else { continue };
            if scan.view.corr.cam_w != w || scan.view.corr.cam_h != h {
                continue;
            }
            if mem.coarse_cam.back().is_some_and(|(ct, _)| t < *ct - 1e-6) {
                mem.coarse_cam.clear();
            }
            if mem
                .coarse_cam
                .back()
                .is_none_or(|(ct, _)| t - *ct >= MIN_SAMPLE_DT)
            {
                let mut cells = [0.0f32; COARSE_CELLS];
                for (c, idxs) in scan.cell_pixels.iter().enumerate() {
                    if idxs.is_empty() {
                        continue;
                    }
                    let sum: u64 = idxs.iter().map(|&i| u64::from(observed.data[i])).sum();
                    cells[c] = sum as f32 / idxs.len() as f32;
                }
                mem.coarse_cam.push_back((t, cells));
                while mem
                    .coarse_cam
                    .front()
                    .is_some_and(|(ct, _)| t - *ct > CAM_COARSE_SECS)
                {
                    mem.coarse_cam.pop_front();
                }
            }
            let due = mem
                .last_delay_fit
                .is_none_or(|last| t - last >= DELAY_REFRESH_SECS);
            if due && !self.only_told {
                mem.last_delay_fit = Some(t);
                update_delay(mem);
            }
        }

        // Combine expected camera brightness range across all matching scanned projectors.
        let mut reach = vec![false; n];
        let mut base_black = vec![255u8; n];
        let mut sum_lift_lo = vec![0u16; n];
        let mut sum_lift_hi = vec![0u16; n];
        let mut any_projector = false;

        for mem in self.projectors.values() {
            let Some(scan) = &mem.scan else { continue };
            if scan.view.corr.cam_w != w
                || scan.view.corr.cam_h != h
                || mem.frames.is_empty()
                || scan.view.white.data.len() < n
                || scan.view.black.data.len() < n
            {
                continue;
            }
            let Some((proj_lo, proj_hi)) = window_bounds(&mem.frames, t - mem.delay) else {
                continue;
            };
            let (proj_lo, proj_hi) = expand_3x3(&proj_lo, &proj_hi);
            any_projector = true;
            let sx = f64::from(SHOWN_W) / f64::from(scan.view.corr.proj_w.max(1));
            let sy = f64::from(SHOWN_H) / f64::from(scan.view.corr.proj_h.max(1));
            for i in 0..n {
                let (cx, cy) = ((i % w as usize) as u32, (i / w as usize) as u32);
                let Some(p) = scan.view.corr.get(cx, cy) else {
                    continue;
                };
                reach[i] = true;
                let px = (p.x * sx).floor().clamp(0.0, f64::from(SHOWN_W - 1)) as u32;
                let py = (p.y * sy).floor().clamp(0.0, f64::from(SHOWN_H - 1)) as u32;
                let b = scan.view.black.data[i];
                base_black[i] = base_black[i].min(b);
                let w_minus_b = u16::from(scan.view.white.data[i].saturating_sub(b));
                let s_lo = u16::from(proj_lo.get(px, py));
                let s_hi = u16::from(proj_hi.get(px, py));
                sum_lift_lo[i] = sum_lift_lo[i].saturating_add((w_minus_b * s_lo) / 255);
                sum_lift_hi[i] = sum_lift_hi[i].saturating_add((w_minus_b * s_hi) / 255);
            }
        }

        if !any_projector {
            return None;
        }

        let mut raw_lo = vec![0u8; n];
        let mut raw_hi = vec![0u8; n];
        for i in 0..n {
            if reach[i] {
                let b = u16::from(base_black[i]);
                raw_lo[i] = b.saturating_add(sum_lift_lo[i]).min(255) as u8;
                raw_hi[i] = b.saturating_add(sum_lift_hi[i]).min(255) as u8;
            }
        }

        let (gain, offset) = fit_exposure(&raw_lo, &raw_hi, &reach, &observed.data);
        let mut lo = vec![0u8; n];
        let mut hi = vec![0u8; n];
        for i in 0..n {
            if reach[i] {
                let a = (gain * f32::from(raw_lo[i]) + offset)
                    .floor()
                    .clamp(0.0, 255.0) as u8;
                let b = (gain * f32::from(raw_hi[i]) + offset)
                    .ceil()
                    .clamp(0.0, 255.0) as u8;
                lo[i] = a.min(b);
                hi[i] = a.max(b);
            }
        }

        Some(ExpectedRange {
            width: w,
            height: h,
            lo,
            hi,
            reach,
            gain,
            offset,
        })
    }
}

/// True when `frame` is too dark to judge whether anyone is in the room (98th percentile <= 12).
#[must_use]
pub fn too_dark_to_judge(frame: &Gray) -> bool {
    if frame.data.is_empty() {
        return true;
    }
    let mut hist = [0usize; 256];
    let step = (frame.data.len() / 2048).max(1);
    let mut total = 0usize;
    for &v in frame.data.iter().step_by(step) {
        hist[usize::from(v)] += 1;
        total += 1;
    }
    if total == 0 {
        return true;
    }
    let target = (total * 98) / 100;
    let mut acc = 0usize;
    let mut p98 = 0u8;
    for (val, &count) in hist.iter().enumerate() {
        acc += count;
        if acc >= target {
            p98 = val as u8;
            break;
        }
    }
    p98 <= 12
}

/// Lifts a dark wall around `center_px` to at least `floor` (e.g. [`MIN_HAND_LIGHT`]) so a hand
/// can be seen by the camera.
pub fn lift_hand_light(frame: &mut Rgba, center_px: Vec2, radius_px: f32, floor: u8) {
    if frame.width == 0 || frame.height == 0 || !center_px.is_finite() || radius_px <= 0.0 {
        return;
    }
    let (w, h) = (i64::from(frame.width), i64::from(frame.height));
    let r = radius_px.ceil() as i64;
    let (cx, cy) = (center_px.x.round() as i64, center_px.y.round() as i64);
    let r2 = f64::from(radius_px) * f64::from(radius_px);
    for y in (cy - r).max(0)..=(cy + r).min(h - 1) {
        for x in (cx - r).max(0)..=(cx + r).min(w - 1) {
            let d2 = (x - cx) as f64 * (x - cx) as f64 + (y - cy) as f64 * (y - cy) as f64;
            if d2 <= r2 {
                let falloff = (1.0 - (d2 / r2).sqrt()).clamp(0.0, 1.0);
                let target = (f64::from(floor) * (0.4 + 0.6 * falloff)).round() as u8;
                let idx = (y as usize * frame.width as usize + x as usize) * 4;
                if idx + 3 < frame.data.len() {
                    let peak = frame.data[idx]
                        .max(frame.data[idx + 1])
                        .max(frame.data[idx + 2]);
                    if peak < target {
                        frame.data[idx] = frame.data[idx].max(target);
                        frame.data[idx + 1] = frame.data[idx + 1].max(target);
                        frame.data[idx + 2] = frame.data[idx + 2].max(target);
                        frame.data[idx + 3] = 255;
                    }
                }
            }
        }
    }
}

fn resize_gray(src: &Gray, w: u32, h: u32) -> Gray {
    if src.width == w && src.height == h {
        return src.clone();
    }
    Gray::from_fn(w, h, |x, y| {
        let sx = (u64::from(x) * u64::from(src.width) / u64::from(w.max(1)))
            .min(u64::from(src.width.saturating_sub(1))) as u32;
        let sy = (u64::from(y) * u64::from(src.height) / u64::from(h.max(1)))
            .min(u64::from(src.height.saturating_sub(1))) as u32;
        src.get(sx, sy)
    })
}

fn coarse_grid(g: &Gray) -> [f32; COARSE_CELLS] {
    let mut out = [0.0f32; COARSE_CELLS];
    let (w, h) = (g.width as usize, g.height as usize);
    if w == 0 || h == 0 {
        return out;
    }
    let mut counts = [0u32; COARSE_CELLS];
    for y in 0..h {
        let row = (y * COARSE_ROWS / h).min(COARSE_ROWS - 1);
        for x in 0..w {
            let col = (x * COARSE_COLS / w).min(COARSE_COLS - 1);
            let idx = row * COARSE_COLS + col;
            out[idx] += f32::from(g.data[y * w + x]);
            counts[idx] += 1;
        }
    }
    for (sum, &n) in out.iter_mut().zip(&counts) {
        if n > 0 {
            *sum /= n as f32;
        }
    }
    out
}

fn window_bounds(frames: &VecDeque<ShownFrame>, target_t: f64) -> Option<(Gray, Gray)> {
    let first = frames.front()?;
    let (w, h) = (first.luma.width, first.luma.height);
    let n = w as usize * h as usize;
    let mut lo = vec![255u8; n];
    let mut hi = vec![0u8; n];
    let mut hits = 0usize;
    for f in frames {
        if (f.t - target_t).abs() <= WINDOW_SECS && f.luma.data.len() == n {
            hits += 1;
            for i in 0..n {
                lo[i] = lo[i].min(f.luma.data[i]);
                hi[i] = hi[i].max(f.luma.data[i]);
            }
        }
    }
    if hits == 0 {
        let closest = frames
            .iter()
            .min_by(|a, b| (a.t - target_t).abs().total_cmp(&(b.t - target_t).abs()))?;
        return Some((closest.luma.clone(), closest.luma.clone()));
    }
    Some((gray(w, h, lo), gray(w, h, hi)))
}

fn expand_3x3(lo: &Gray, hi: &Gray) -> (Gray, Gray) {
    let (w, h) = (lo.width as usize, lo.height as usize);
    let mut out_lo = vec![0u8; w * h];
    let mut out_hi = vec![0u8; w * h];
    for y in 0..h {
        let y0 = y.saturating_sub(1);
        let y1 = (y + 1).min(h - 1);
        for x in 0..w {
            let x0 = x.saturating_sub(1);
            let x1 = (x + 1).min(w - 1);
            let (mut min_v, mut max_v) = (255u8, 0u8);
            for yy in y0..=y1 {
                let row = yy * w;
                for xx in x0..=x1 {
                    min_v = min_v.min(lo.data[row + xx]);
                    max_v = max_v.max(hi.data[row + xx]);
                }
            }
            out_lo[y * w + x] = min_v;
            out_hi[y * w + x] = max_v;
        }
    }
    (
        gray(lo.width, lo.height, out_lo),
        gray(hi.width, hi.height, out_hi),
    )
}

/// Fits `(gain, offset)` so `observed ≈ gain * expected + offset` from the tightest middle half
/// of cells inside projector reach, so a person in part of the frame does not spoil the fit.
fn fit_exposure(raw_lo: &[u8], raw_hi: &[u8], reach: &[bool], observed: &[u8]) -> (f32, f32) {
    let total_reach = reach.iter().filter(|&&r| r).count();
    if total_reach < 16 {
        return (1.0, 0.0);
    }
    let step = (total_reach / 1600).max(1);
    let mut samples: Vec<(f32, f32)> = Vec::with_capacity(1600);
    let mut all_samples: Vec<(f32, f32)> = Vec::with_capacity(1600);
    let mut seen = 0usize;
    for i in 0..reach.len() {
        if !reach[i] {
            continue;
        }
        seen += 1;
        if !seen.is_multiple_of(step) {
            continue;
        }
        let e = 0.5 * (f32::from(raw_lo[i]) + f32::from(raw_hi[i]));
        let o = f32::from(observed[i]);
        all_samples.push((e, o));
        if (1..=253).contains(&observed[i]) {
            samples.push((e, o));
        }
    }
    if samples.len() < 32 {
        samples = all_samples;
    }
    let n = samples.len();
    if n < 16 {
        return (1.0, 0.0);
    }

    // Initial robust estimate from up to 8 equal-width brightness intervals of expected values.
    let (mut e_min, mut e_max) = (f32::INFINITY, f32::NEG_INFINITY);
    for &(e, _) in &samples {
        e_min = e_min.min(e);
        e_max = e_max.max(e);
    }
    let mut bin_pts: Vec<(f32, f32)> = Vec::with_capacity(8);
    if e_max - e_min >= 8.0 {
        let span = e_max - e_min;
        let mut buckets: [Vec<(f32, f32)>; 8] = Default::default();
        for &(e, o) in &samples {
            let b = (((e - e_min) / span) * 8.0).floor().clamp(0.0, 7.0) as usize;
            buckets[b].push((e, o));
        }
        for b in &mut buckets {
            if b.len() >= 3 {
                b.sort_by(|x, y| x.1.total_cmp(&y.1));
                let mid = b.len() / 2;
                let mean_e = b.iter().map(|x| x.0).sum::<f32>() / b.len() as f32;
                bin_pts.push((mean_e, b[mid].1));
            }
        }
    }
    let (mut gain, mut offset) = if bin_pts.len() >= 2 {
        ols(&bin_pts, 1.0)
    } else {
        ols(&samples, 1.0)
    };

    // Refine twice using the tightest 50% of signed residuals ("middle half").
    let half = (n / 2).max(8);
    let mut res: Vec<(f32, f32, f32)> = Vec::with_capacity(n);
    for _ in 0..2 {
        res.clear();
        for &(e, o) in &samples {
            res.push((o - (gain * e + offset), e, o));
        }
        res.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut best_k = 0usize;
        let mut best_span = f32::INFINITY;
        for k in 0..=n - half {
            let span = res[k + half - 1].0 - res[k].0;
            if span < best_span {
                best_span = span;
                best_k = k;
            }
        }
        let middle: Vec<(f32, f32)> = res[best_k..best_k + half]
            .iter()
            .map(|&(_, e, o)| (e, o))
            .collect();
        (gain, offset) = ols(&middle, gain);
    }

    (gain.clamp(0.35, 3.0), offset.clamp(-100.0, 100.0))
}

fn ols(pts: &[(f32, f32)], fallback_gain: f32) -> (f32, f32) {
    let n = pts.len() as f64;
    if n < 2.0 {
        return (fallback_gain, 0.0);
    }
    let (mut sx, mut sy) = (0.0, 0.0);
    for &(x, y) in pts {
        sx += f64::from(x);
        sy += f64::from(y);
    }
    let (mx, my) = (sx / n, sy / n);
    let (mut sxx, mut sxy) = (0.0, 0.0);
    for &(x, y) in pts {
        let dx = f64::from(x) - mx;
        let dy = f64::from(y) - my;
        sxx += dx * dx;
        sxy += dx * dy;
    }
    if sxx / n < 16.0 {
        let g = f64::from(fallback_gain.clamp(0.35, 3.0));
        return (g as f32, (my - g * mx).clamp(-100.0, 100.0) as f32);
    }
    let gain = (sxy / sxx).clamp(0.35, 3.0);
    let offset = (my - gain * mx).clamp(-100.0, 100.0);
    (gain as f32, offset as f32)
}

fn sample_coarse(
    history: &VecDeque<(f64, [f32; COARSE_CELLS])>,
    t: f64,
) -> Option<[f32; COARSE_CELLS]> {
    let first = history.front()?;
    let last = history.back()?;
    if t < first.0 - DELAY_STEP_SECS || t > last.0 + DELAY_STEP_SECS {
        return None;
    }
    let idx = history.partition_point(|(ht, _)| *ht < t);
    if idx == 0 {
        return Some(first.1);
    }
    if idx >= history.len() {
        return Some(last.1);
    }
    let (t0, c0) = history[idx - 1];
    let (t1, c1) = history[idx];
    let span = (t1 - t0).max(1e-6);
    let u = ((t - t0) / span).clamp(0.0, 1.0) as f32;
    let mut out = [0.0f32; COARSE_CELLS];
    for i in 0..COARSE_CELLS {
        out[i] = c0[i] + (c1[i] - c0[i]) * u;
    }
    Some(out)
}

fn score_delay(mem: &ProjectorMem, delay: f64) -> Option<f64> {
    let mut sum_s = [0.0f64; COARSE_CELLS];
    let mut sum_c = [0.0f64; COARSE_CELLS];
    let mut sum_ss = [0.0f64; COARSE_CELLS];
    let mut sum_cc = [0.0f64; COARSE_CELLS];
    let mut sum_sc = [0.0f64; COARSE_CELLS];
    let mut count = 0usize;
    let mut t_min = f64::INFINITY;
    let mut t_max = f64::NEG_INFINITY;

    for &(t_cam, cam_cells) in &mem.coarse_cam {
        let Some(shown_cells) = sample_coarse(&mem.coarse_shown, t_cam - delay) else {
            continue;
        };
        count += 1;
        t_min = t_min.min(t_cam);
        t_max = t_max.max(t_cam);
        for i in 0..COARSE_CELLS {
            let s = f64::from(shown_cells[i]);
            let c = f64::from(cam_cells[i]);
            sum_s[i] += s;
            sum_c[i] += c;
            sum_ss[i] += s * s;
            sum_cc[i] += c * c;
            sum_sc[i] += s * c;
        }
    }
    if count < 10 || t_max - t_min < MIN_OVERLAP_SECS {
        return None;
    }
    let n = count as f64;
    let mut corrs = Vec::new();
    for i in 0..COARSE_CELLS {
        let var_s = sum_ss[i] / n - (sum_s[i] / n).powi(2);
        let var_c = sum_cc[i] / n - (sum_c[i] / n).powi(2);
        if var_s < MIN_CELL_STD * MIN_CELL_STD || var_c < 1.0 {
            continue;
        }
        let cov = sum_sc[i] / n - (sum_s[i] / n) * (sum_c[i] / n);
        corrs.push(cov / (var_s * var_c).sqrt());
    }
    if corrs.is_empty() {
        return None;
    }
    // Use median cell correlation so a person standing in a few cells cannot spoil the score.
    corrs.sort_by(f64::total_cmp);
    Some(corrs[corrs.len() / 2])
}

fn series_varies(history: &VecDeque<(f64, [f32; COARSE_CELLS])>) -> bool {
    let n = history.len() as f64;
    if n < 10.0 {
        return false;
    }
    for c in 0..COARSE_CELLS {
        let mean = history.iter().map(|(_, v)| f64::from(v[c])).sum::<f64>() / n;
        let var = history
            .iter()
            .map(|(_, v)| (f64::from(v[c]) - mean).powi(2))
            .sum::<f64>()
            / n;
        if var >= MIN_CELL_STD * MIN_CELL_STD {
            return true;
        }
    }
    false
}

fn update_delay(mem: &mut ProjectorMem) {
    if !series_varies(&mem.coarse_shown) {
        mem.too_late = false;
        return;
    }
    let shown_span = mem
        .coarse_shown
        .back()
        .zip(mem.coarse_shown.front())
        .map_or(0.0, |(b, f)| b.0 - f.0);
    if !mem.has_delay && mem.delay > 0.0 && shown_span < mem.delay + MIN_OVERLAP_SECS {
        return;
    }
    let steps = (DELAY_MAX_SECS / DELAY_STEP_SECS).round() as usize;
    let scores: Vec<(f64, f64)> = (0..=steps)
        .filter_map(|k| {
            let d = k as f64 * DELAY_STEP_SECS;
            score_delay(mem, d).map(|s| (d, s))
        })
        .collect();
    let Some(&(best_d, best_s)) = scores.iter().max_by(|a, b| a.1.total_cmp(&b.1)) else {
        return;
    };
    let far_runner_up = scores
        .iter()
        .filter(|&&(d, _)| (d - best_d).abs() > 0.6)
        .map(|&(_, s)| s)
        .fold(f64::NEG_INFINITY, f64::max);
    let near_lower = scores
        .iter()
        .filter(|&&(d, _)| (d - best_d).abs() >= 0.14 && (d - best_d).abs() <= 0.35)
        .all(|&(_, s)| best_s > s + 0.002);
    let clear_best = best_s >= 0.50
        && near_lower
        && (far_runner_up.is_infinite()
            || best_s - far_runner_up >= 0.05
            || (best_s >= 0.90 && best_s > far_runner_up + 0.015));
    if clear_best {
        mem.delay = best_d;
        mem.has_delay = true;
        mem.too_late = false;
    } else {
        let cam_span = mem
            .coarse_cam
            .back()
            .zip(mem.coarse_cam.front())
            .map_or(0.0, |(b, f)| b.0 - f.0);
        mem.too_late = shown_span >= DELAY_MAX_SECS + 0.5
            && cam_span >= MIN_OVERLAP_SECS
            && series_varies(&mem.coarse_cam)
            && best_s < 0.35;
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    fn identity_scan(w: u32, h: u32) -> ScanView {
        let mut proj = Vec::with_capacity((w * h) as usize);
        for y in 0..h {
            for x in 0..w {
                proj.push([x as f32 + 0.5, y as f32 + 0.5]);
            }
        }
        ScanView {
            corr: Arc::new(Correspondence {
                cam_w: w,
                cam_h: h,
                proj_w: w,
                proj_h: h,
                proj,
                confidence: vec![255; (w * h) as usize],
                band: Vec::new(),
            }),
            white: Arc::new(Gray::from_fn(w, h, |_, _| 210)),
            black: Arc::new(Gray::from_fn(w, h, |_, _| 20)),
        }
    }

    /// A moving look (bright bar sweeping across the wall with varying brightness).
    fn moving_look(t: f64) -> Gray {
        Gray::from_fn(SHOWN_W, SHOWN_H, |x, _| {
            let phase = (t * 0.45).sin() * 0.5 + 0.5;
            let cx = phase * f64::from(SHOWN_W);
            let dist = (f64::from(x) - cx).abs();
            let bar = (1.0 - (dist / 28.0).min(1.0)) * 220.0;
            (30.0 + bar).clamp(0.0, 255.0) as u8
        })
    }

    fn draw_camera(
        scan: &ScanView,
        shown: &Gray,
        gain: f64,
        walker: Option<(u32, u32, u32, u32)>,
    ) -> Gray {
        Gray::from_fn(scan.white.width, scan.white.height, |x, y| {
            if let Some((x0, y0, x1, y1)) = walker {
                if (x0..x1).contains(&x) && (y0..y1).contains(&y) {
                    return 220;
                }
            }
            let (b, w, s) = (
                f64::from(scan.black.get(x, y)),
                f64::from(scan.white.get(x, y)),
                f64::from(shown.get(x, y)) / 255.0,
            );
            ((b + (w - b) * s) * gain).clamp(0.0, 255.0) as u8
        })
    }

    #[test]
    fn finds_delay_within_50ms_ignores_moving_look_and_exposure_step_and_sees_walker() {
        let scan = identity_scan(SHOWN_W, SHOWN_H);
        let mut exp = Expect::new();
        exp.set_scan("left", scan.clone(), None);
        let true_delay = 1.5;
        let dt = 0.05;
        for k in 0..=130 {
            let t = f64::from(k) * dt;
            exp.push_shown("left", &moving_look(t), t);
            let s_cam = moving_look((t - true_delay).max(0.0));
            let gain = if t >= 5.0 { 1.3 } else { 1.0 };
            let cam = draw_camera(&scan, &s_cam, gain, None);
            let range = exp.observe(&cam, t);
            if t >= 5.5 {
                let r = range.as_ref().expect("expected range once delay fitted");
                let cam_ref = &cam;
                let max_out = (0..SHOWN_H)
                    .flat_map(|y| (0..SHOWN_W).map(move |x| r.outside(x, y, cam_ref.get(x, y))))
                    .max()
                    .unwrap_or(0);
                assert!(max_out <= 4, "t={t:.2} gain={gain} max_out={max_out}");
            }
        }
        let fitted = exp.delay("left").expect("delay should be fitted");
        assert!((fitted - true_delay).abs() <= 0.05 + 1e-6, "delay={fitted}");
        let t = 6.55;
        exp.push_shown("left", &moving_look(t), t);
        let walker = draw_camera(
            &scan,
            &moving_look(t - true_delay),
            1.3,
            Some((60, 30, 74, 70)),
        );
        let r = exp.observe(&walker, t).unwrap();
        assert!(r.outside(66, 50, walker.get(66, 50)) > 20);
        assert!(r.outside(10, 10, walker.get(10, 10)) <= 4);
    }

    #[test]
    fn still_wall_keeps_last_delay_and_over_6s_flags_too_late() {
        let scan = identity_scan(SHOWN_W, SHOWN_H);
        let mut exp = Expect::new();
        exp.set_scan("left", scan.clone(), Some(1.2));

        let still = Gray::from_fn(SHOWN_W, SHOWN_H, |_, _| 100);
        for k in 0..80 {
            let t = f64::from(k) * 0.05;
            exp.push_shown("left", &still, t);
            let cam = draw_camera(&scan, &still, 1.0, None);
            let _ = exp.observe(&cam, t);
        }
        assert!((exp.delay("left").unwrap() - 1.2).abs() < 1e-6);
        assert!(!exp.any_too_late());

        // Delay > 6 s (e.g. 8 s late) on a changing look flags too_late.
        let mut late = Expect::new();
        late.set_scan("left", scan.clone(), None);
        for k in 0..200 {
            let t = f64::from(k) * 0.05;
            late.push_shown("left", &moving_look(t), t);
            let cam = draw_camera(&scan, &moving_look((t - 8.5).max(0.0)), 1.0, None);
            let _ = late.observe(&cam, t);
        }
        assert!(late.any_too_late());
    }

    #[test]
    fn pitch_black_picture_is_too_dark_to_judge() {
        assert!(too_dark_to_judge(&Gray::from_fn(32, 18, |_, _| 4)));
        assert!(!too_dark_to_judge(&Gray::from_fn(32, 18, |_, _| 35)));
    }
}
