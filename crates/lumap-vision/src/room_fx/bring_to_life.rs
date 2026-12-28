//! Bring it to life: user picture treatments driven by the real room scan.
//!
//! Currently implements `BehindTheWardrobe` ("Something is behind the wardrobe"), the smallest
//! end-to-end treatment: finds upright furniture depth steps in [`RoomFields`], draws a cut-out
//! picture strictly on the **wall side** (zero lit pixels on the furniture side), slides out a
//! third of the way to peek, ducks within half a second when room motion is reported, and
//! tiptoes to the next hiding edge after three minutes of stillness.
//!
//! Safety: fades over [`FADE_S`] (2 s), cuts black immediately via [`BringToLife::cut_black`],
//! caps beat bobbing at 3 Hz, caps peak brightness at [`MAX_PEAK_BRIGHTNESS`], keeps outer borders
//! and keep-dark clutter strictly `[0, 0, 0, 0]`, and runs an `8x6` block rise limiter using a
//! pre-allocated buffer (zero per-frame heap allocations during [`BringToLife::render`]).

use crate::image::Rgba;
use crate::room_fields::RoomFields;

/// Default shyness (`0.0..=1.0`, 60%).
pub const DEFAULT_SHYNESS: f32 = 0.60;
/// Default height share of the wall (`0.05..=0.60`, 25%).
pub const DEFAULT_SIZE_FRACTION: f32 = 0.25;
/// Default seconds between peeks (`5.0..=120.0`, 20 s).
pub const DEFAULT_EVERY_S: f32 = 20.0;
/// Fraction of the cut-out width that slides past the furniture edge when peeking.
pub const PEEK_SHARE: f32 = 1.0 / 3.0;
/// Seconds allowed for ducking out of sight after motion (strictly under 0.5 s).
pub const DUCK_DURATION_S: f32 = 0.40;
/// Seconds of stillness before coming out to cross to the next hiding edge (3 minutes).
pub const STILL_CROSSING_S: f32 = 180.0;
/// Fade-in and fade-out duration (seconds).
pub const FADE_S: f32 = 2.0;
/// Gentle peak brightness ceiling so surprises never glare in a dark bedroom.
pub const MAX_PEAK_BRIGHTNESS: f32 = 0.72;
/// Minimum seconds between accepted beat pulses (at most 3 Hz).
pub const MIN_BEAT_GAP_S: f32 = 1.0 / 3.0;
/// Horizontal block count for the per-block rise limiter.
pub const BLOCK_COLS: usize = 8;
/// Vertical block count for the per-block rise limiter.
pub const BLOCK_ROWS: usize = 6;
/// Maximum brightness rise per second inside any `8x6` limiter block.
pub const MAX_RISE_PER_SEC: f32 = 0.25;
/// Depth-step threshold in `RoomFields::steps_proj`.
const STEP_THRESHOLD: f32 = 0.5;
/// Minimum upright edge height (pixels) to qualify as a furniture hiding edge.
const MIN_EDGE_SPAN_PX: u32 = 12;

/// Library privacy line shown beneath the tile.
pub const KEEPS_LINE: &str = "Keeps: only where your picture is on the disk.";
/// Fallback note when no room scan is loaded.
pub const NO_SCAN_MESSAGE: &str =
    "It will peek over the edges of the surface you choose. Scan the room to let it hide behind furniture.";
/// Fallback note when a scan has no usable upright hiding edges.
pub const NO_EDGE_MESSAGE: &str = "lumap found nothing to hide behind. Choose a surface instead.";
/// Fallback note when no camera is connected.
pub const NO_CAMERA_MESSAGE: &str =
    "It will keep its own time. With a camera it ducks when you move.";

/// Supported Project Media room treatments.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum TreatmentKind {
    /// Any picture peeks round an upright furniture edge and ducks on movement.
    #[default]
    BehindTheWardrobe,
}

/// Which side of an upright edge holds the foreground furniture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HideSide {
    /// Furniture stands to the left (`x < edge.x`); the wall is to the right.
    Left,
    /// Furniture stands to the right (`x > edge.x`); the wall is to the left.
    Right,
}

/// Upright furniture edge where a picture can hide and peek out onto the wall.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HidingEdge {
    /// Horizontal edge column in projector/frame pixels.
    pub x: u32,
    /// Top pixel row of the upright edge.
    pub y_top: u32,
    /// Bottom pixel row (exclusive) of the upright edge.
    pub y_bottom: u32,
    /// Side occupied by the foreground furniture (kept strictly unlit).
    pub furniture_side: HideSide,
    /// Whether the user kept this hiding place ticked.
    pub enabled: bool,
}

impl HidingEdge {
    /// Unit direction pointing from the edge out onto the bare wall (`+1.0` or `-1.0`).
    #[must_use]
    pub const fn wall_dir(self) -> f32 {
        match self.furniture_side {
            HideSide::Left => 1.0,
            HideSide::Right => -1.0,
        }
    }

    /// Vertical midpoint of the edge.
    #[must_use]
    pub const fn mid_y(self) -> u32 {
        self.y_top + (self.y_bottom.saturating_sub(self.y_top)) / 2
    }
}

/// Current animation phase of [`BringToLife`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PeekPhase {
    /// Out of sight behind the furniture edge.
    Hiding,
    /// Sliding out up to [`PEEK_SHARE`] onto the wall side.
    Peeking,
    /// Tiptoeing between two hiding edges after long stillness.
    Crossing,
}

/// Settings for [`BringToLife`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BringToLifeConfig {
    /// Which treatment to render.
    pub treatment: TreatmentKind,
    /// How eagerly movement makes it duck (`0.0..=1.0`, default 0.60).
    pub shyness: f32,
    /// Cut-out height as a share of the wall height (`0.05..=0.60`, default 0.25).
    pub size_fraction: f32,
    /// Seconds between peek cycles (`5.0..=120.0`, default 20.0).
    pub every_s: f32,
    /// Whether the effect is enabled (drives the 2 s fade in/out).
    pub active: bool,
    /// Deterministic seed for initial edge selection.
    pub seed: u64,
}

impl Default for BringToLifeConfig {
    fn default() -> Self {
        Self {
            treatment: TreatmentKind::BehindTheWardrobe,
            shyness: DEFAULT_SHYNESS,
            size_fraction: DEFAULT_SIZE_FRACTION,
            every_s: DEFAULT_EVERY_S,
            active: true,
            seed: 1,
        }
    }
}

impl BringToLifeConfig {
    fn sanitised(self) -> Self {
        let clamp_or = |v: f32, lo: f32, hi: f32, fallback: f32| {
            if v.is_finite() {
                v.clamp(lo, hi)
            } else {
                fallback
            }
        };
        Self {
            treatment: self.treatment,
            shyness: clamp_or(self.shyness, 0.0, 1.0, DEFAULT_SHYNESS),
            size_fraction: clamp_or(self.size_fraction, 0.05, 0.60, DEFAULT_SIZE_FRACTION),
            every_s: clamp_or(self.every_s, 5.0, 120.0, DEFAULT_EVERY_S),
            active: self.active,
            seed: self.seed,
        }
    }
}

/// Scans [`RoomFields::steps_proj`] and [`RoomFields::relief`] for upright furniture edges.
#[must_use]
pub fn find_hiding_edges(fields: &RoomFields) -> Vec<HidingEdge> {
    let (w, h) = (fields.width, fields.height);
    let expected = w as usize * h as usize;
    if expected == 0
        || w < 8
        || h < MIN_EDGE_SPAN_PX
        || fields.steps_proj.data.len() != expected
        || fields.relief.data.len() != expected
    {
        return Vec::new();
    }
    let mut edges = Vec::new();
    for x in 2..(w - 2) {
        let mut y = 1u32;
        while y + 1 < h {
            if fields.steps_proj.get(x, y) < STEP_THRESHOLD {
                y += 1;
                continue;
            }
            let start = y;
            while y + 1 < h && fields.steps_proj.get(x, y) >= STEP_THRESHOLD {
                y += 1;
            }
            let end = y;
            if end - start < MIN_EDGE_SPAN_PX {
                continue;
            }
            let (mut left_sum, mut right_sum, mut count) = (0.0_f32, 0.0_f32, 0u32);
            for sy in start..end {
                left_sum += fields.relief.get(x - 2, sy);
                right_sum += fields.relief.get(x + 2, sy);
                count += 1;
            }
            let diff = (left_sum - right_sum) / count.max(1) as f32;
            if diff.abs() < 0.05 {
                continue;
            }
            let furniture_side = if diff > 0.0 {
                HideSide::Left
            } else {
                HideSide::Right
            };
            edges.push(HidingEdge {
                x,
                y_top: start,
                y_bottom: end,
                furniture_side,
                enabled: true,
            });
        }
    }
    edges
}

/// Pure-Rust room-effect runner for `BringToLife` (`BehindTheWardrobe`).
#[derive(Debug, Clone)]
pub struct BringToLife {
    width: u32,
    height: u32,
    edges: Vec<HidingEdge>,
    keep_mask: Vec<f32>,
    subject: Rgba,
    /// Pre-allocated `8x6` block rise-limiter state (zero per-frame allocations).
    pub limited: Vec<f32>,
    block_sum: Vec<f32>,
    block_count: Vec<u32>,
    block_scale: Vec<f32>,
    phase: PeekPhase,
    active_edge: usize,
    target_edge: usize,
    peek_amount: f32,
    duck_remaining_s: f32,
    phase_t: f32,
    still_s: f32,
    fade: f32,
    beat_env: f32,
    last_beat_s: Option<f32>,
    config: BringToLifeConfig,
}

impl BringToLife {
    /// Creates a new treatment runner from the room's scan fields and cut-out subject picture.
    #[must_use]
    pub fn new(fields: &RoomFields, subject: Rgba, config: BringToLifeConfig) -> Self {
        let config = config.sanitised();
        let (w, h) = (fields.width, fields.height);
        let expected = w as usize * h as usize;
        let edges = find_hiding_edges(fields);
        let has_clutter = fields.clutter_keep.data.len() == expected;
        let mut keep_mask = vec![1.0_f32; expected];
        for y in 0..h {
            let on_y = y == 0 || y + 1 == h;
            for x in 0..w {
                let idx = y as usize * w as usize + x as usize;
                if on_y || x == 0 || x + 1 == w {
                    keep_mask[idx] = 0.0;
                } else if has_clutter {
                    let k = fields.clutter_keep.get(x, y);
                    keep_mask[idx] = if k.is_finite() {
                        k.clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                }
            }
        }
        let start = if edges.is_empty() {
            0
        } else {
            (config.seed as usize) % edges.len()
        };
        let blocks = BLOCK_COLS * BLOCK_ROWS;
        Self {
            width: w,
            height: h,
            edges,
            keep_mask,
            subject,
            limited: vec![0.0; blocks],
            block_sum: vec![0.0; blocks],
            block_count: vec![0; blocks],
            block_scale: vec![1.0; blocks],
            phase: PeekPhase::Hiding,
            active_edge: start,
            target_edge: start,
            peek_amount: 0.0,
            duck_remaining_s: 0.0,
            phase_t: 0.0,
            still_s: 0.0,
            fade: 0.0,
            beat_env: 0.0,
            last_beat_s: None,
            config,
        }
    }

    /// Detected upright furniture edges.
    #[must_use]
    pub fn edges(&self) -> &[HidingEdge] {
        &self.edges
    }

    /// Enables or disables one hiding place (for "all, or the ones I tick").
    pub fn set_edge_enabled(&mut self, index: usize, enabled: bool) {
        if let Some(edge) = self.edges.get_mut(index) {
            edge.enabled = enabled;
        }
    }

    /// Current animation phase.
    #[must_use]
    pub const fn phase(&self) -> PeekPhase {
        self.phase
    }

    /// Normalized peek offset (`0.0` hidden, `1.0` slid out [`PEEK_SHARE`]).
    #[must_use]
    pub const fn peek_amount(&self) -> f32 {
        self.peek_amount
    }

    /// True when the picture is currently peeking or crossing in view.
    #[must_use]
    pub fn is_visible(&self) -> bool {
        self.fade > 0.0 && self.peek_amount > 0.0
    }

    /// Forces the picture to peek immediately (useful for previews and deterministic tests).
    pub fn trigger_peek(&mut self) {
        if !self.edges.is_empty() {
            self.phase = PeekPhase::Peeking;
            self.phase_t = 0.0;
            self.peek_amount = 1.0;
            self.duck_remaining_s = 0.0;
        }
    }

    /// Immediately clears all light and state (used on blackout).
    pub fn cut_black(&mut self) {
        self.fade = 0.0;
        self.peek_amount = 0.0;
        self.beat_env = 0.0;
        self.phase = PeekPhase::Hiding;
        self.limited.fill(0.0);
    }

    /// Reports camera motion (`0.0..=1.0`). High enough motion makes the picture duck within
    /// [`DUCK_DURATION_S`] (under 0.5 s).
    pub fn report_motion(&mut self, motion: f32) {
        let m = if motion.is_finite() {
            motion.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let threshold = (1.0 - self.config.shyness) * 0.65 + 0.05;
        if m >= threshold {
            self.still_s = 0.0;
            self.duck_remaining_s = DUCK_DURATION_S;
            self.phase = PeekPhase::Hiding;
            self.phase_t = 0.0;
        }
    }

    /// Registers a beat pulse for gentle bobbing, capped at 3 Hz.
    pub fn notify_beat(&mut self, time_s: f32) -> bool {
        if !time_s.is_finite() {
            return false;
        }
        let allowed = self
            .last_beat_s
            .is_none_or(|prev| time_s < prev || (time_s - prev) >= MIN_BEAT_GAP_S - 1e-6);
        if allowed {
            self.last_beat_s = Some(time_s);
            self.beat_env = 1.0;
        }
        allowed
    }

    fn next_enabled_edge(&self, from: usize) -> Option<usize> {
        let len = self.edges.len();
        for offset in 1..=len {
            let idx = (from + offset) % len;
            if self.edges[idx].enabled {
                return Some(idx);
            }
        }
        None
    }

    /// Advances fade, ducking, peek cycle, stillness crossing, and beat decay.
    pub fn step(&mut self, dt: f32) {
        let dt = if dt.is_finite() && dt > 0.0 {
            dt.min(0.25)
        } else {
            0.0
        };
        self.beat_env = (self.beat_env - dt * 2.0).max(0.0);
        let has_edge = self.edges.iter().any(|e| e.enabled);
        let target_fade = if self.config.active && has_edge {
            1.0
        } else {
            0.0
        };
        let fade_step = dt / FADE_S;
        if self.fade < target_fade {
            self.fade = (self.fade + fade_step).min(target_fade);
        } else if self.fade > target_fade {
            self.fade = (self.fade - fade_step).max(target_fade);
        }
        if !has_edge {
            self.peek_amount = 0.0;
            self.phase = PeekPhase::Hiding;
            return;
        }
        if self.duck_remaining_s > 0.0 {
            let drop_step = dt / DUCK_DURATION_S;
            self.duck_remaining_s = (self.duck_remaining_s - dt).max(0.0);
            self.peek_amount = (self.peek_amount - drop_step).max(0.0);
            if self.duck_remaining_s <= 0.0 {
                self.peek_amount = 0.0;
                if let Some(next) = self.next_enabled_edge(self.active_edge) {
                    self.active_edge = next;
                }
            }
            return;
        }
        self.still_s += dt;
        self.phase_t += dt;
        if self.phase != PeekPhase::Crossing
            && self.still_s >= STILL_CROSSING_S
            && self.edges.iter().filter(|e| e.enabled).count() > 1
        {
            if let Some(next) = self.next_enabled_edge(self.active_edge) {
                self.phase = PeekPhase::Crossing;
                self.target_edge = next;
                self.phase_t = 0.0;
                self.peek_amount = 1.0;
                return;
            }
        }
        match self.phase {
            PeekPhase::Hiding => {
                self.peek_amount = (self.peek_amount - dt * 1.5).max(0.0);
                if self.phase_t >= self.config.every_s {
                    self.phase = PeekPhase::Peeking;
                    self.phase_t = 0.0;
                }
            }
            PeekPhase::Peeking => {
                self.peek_amount = (self.peek_amount + dt * 1.8).min(1.0);
                if self.phase_t >= 4.0 {
                    self.phase = PeekPhase::Hiding;
                    self.phase_t = 0.0;
                }
            }
            PeekPhase::Crossing => {
                self.peek_amount = 1.0;
                if self.phase_t >= 6.0 {
                    self.active_edge = self.target_edge;
                    self.phase = PeekPhase::Hiding;
                    self.phase_t = 0.0;
                    self.still_s = 0.0;
                }
            }
        }
    }

    /// Renders one frame into `frame` with zero heap allocations.
    ///
    /// Strictly clips all drawing to the wall side of the active hiding edge so zero lit pixels
    /// ever land on the furniture side.
    #[allow(
        clippy::too_many_lines,
        reason = "This pass shares intermediate image data."
    )]
    pub fn render(&mut self, dt: f32, frame: &mut Rgba) {
        let (w, h) = (frame.width, frame.height);
        let expected = w as usize * h as usize * 4;
        if w == 0 || h == 0 || frame.data.len() < expected {
            return;
        }
        self.step(dt);
        frame.data[..expected].fill(0);
        if self.fade <= 0.0
            || self.peek_amount <= 0.0
            || w != self.width
            || h != self.height
            || self.subject.width == 0
            || self.subject.height == 0
            || self.subject.data.len()
                < self.subject.width as usize * self.subject.height as usize * 4
        {
            return;
        }
        let Some(&edge) = self.edges.get(self.active_edge) else {
            return;
        };
        let draw_h = (h as f32 * self.config.size_fraction).max(4.0);
        let aspect = self.subject.width as f32 / self.subject.height as f32;
        let draw_w = (draw_h * aspect).max(4.0);
        let bob_y = self.beat_env * (draw_h * 0.04);
        let base_cy = edge.mid_y() as f32 - bob_y;
        let slide = draw_w * PEEK_SHARE * self.peek_amount;
        let (x_min, x_max) = match edge.furniture_side {
            HideSide::Left => (edge.x as f32, edge.x as f32 + slide),
            HideSide::Right => (edge.x as f32 - slide, edge.x as f32),
        };
        let y_min = base_cy - draw_h * 0.5;
        let y_max = base_cy + draw_h * 0.5;
        let max_rise = MAX_RISE_PER_SEC
            * if dt.is_finite() {
                dt.clamp(0.0, 0.25)
            } else {
                0.0
            };

        self.block_sum.fill(0.0);
        self.block_count.fill(0);
        let ix0 = (x_min.floor() as i64).clamp(0, i64::from(w)) as u32;
        let ix1 = (x_max.ceil() as i64).clamp(0, i64::from(w)) as u32;
        let iy0 = (y_min.floor() as i64).clamp(0, i64::from(h)) as u32;
        let iy1 = (y_max.ceil() as i64).clamp(0, i64::from(h)) as u32;
        let gain = self.fade * MAX_PEAK_BRIGHTNESS;

        for y in iy0..iy1 {
            let fy = y as f32 + 0.5;
            let sy =
                (((fy - y_min) / draw_h).clamp(0.0, 0.9999) * self.subject.height as f32) as usize;
            let by = ((y as f32 / h as f32) * BLOCK_ROWS as f32) as usize;
            let by = by.min(BLOCK_ROWS - 1);
            for x in ix0..ix1 {
                let wall_ok = match edge.furniture_side {
                    HideSide::Left => x >= edge.x,
                    HideSide::Right => x <= edge.x,
                };
                if !wall_ok {
                    continue;
                }
                let idx = y as usize * w as usize + x as usize;
                let keep = self.keep_mask[idx];
                if keep <= 0.0 {
                    continue;
                }
                let fx = x as f32 + 0.5;
                let u = match edge.furniture_side {
                    HideSide::Left => (fx - (edge.x as f32 + slide - draw_w)) / draw_w,
                    HideSide::Right => (fx - (edge.x as f32 - slide)) / draw_w,
                };
                if !(0.0..1.0).contains(&u) {
                    continue;
                }
                let sx = (u * self.subject.width as f32) as usize;
                let si = (sy * self.subject.width as usize + sx) * 4;
                let sa = f32::from(self.subject.data[si + 3]) / 255.0;
                if sa <= 0.0 {
                    continue;
                }
                let o = idx * 4;
                let scale = sa * keep * gain;
                let r = (f32::from(self.subject.data[si]) / 255.0 * scale)
                    .clamp(0.0, MAX_PEAK_BRIGHTNESS);
                let g = (f32::from(self.subject.data[si + 1]) / 255.0 * scale)
                    .clamp(0.0, MAX_PEAK_BRIGHTNESS);
                let b = (f32::from(self.subject.data[si + 2]) / 255.0 * scale)
                    .clamp(0.0, MAX_PEAK_BRIGHTNESS);
                let a = (sa * keep * self.fade).clamp(0.0, 1.0);
                frame.data[o] = (r * 255.0).round() as u8;
                frame.data[o + 1] = (g * 255.0).round() as u8;
                frame.data[o + 2] = (b * 255.0).round() as u8;
                frame.data[o + 3] = (a * 255.0).round() as u8;
                let bx = ((x as f32 / w as f32) * BLOCK_COLS as f32) as usize;
                let bidx = by * BLOCK_COLS + bx.min(BLOCK_COLS - 1);
                self.block_sum[bidx] += r.max(g).max(b);
                self.block_count[bidx] += 1;
            }
        }
        for b in 0..(BLOCK_COLS * BLOCK_ROWS) {
            let raw = if self.block_count[b] > 0 {
                self.block_sum[b] / self.block_count[b] as f32
            } else {
                0.0
            };
            let prev = self.limited[b];
            let allowed = if raw > prev {
                (prev + max_rise).min(raw)
            } else {
                raw
            };
            self.limited[b] = allowed;
            self.block_scale[b] = if raw > 1e-6 {
                (allowed / raw).clamp(0.0, 1.0)
            } else {
                0.0
            };
        }
        self.apply_block_scales(frame, ix0, ix1, iy0, iy1);
    }

    fn apply_block_scales(&self, frame: &mut Rgba, ix0: u32, ix1: u32, iy0: u32, iy1: u32) {
        let (w, h) = (frame.width, frame.height);
        for y in iy0..iy1 {
            let by = ((y as f32 / h as f32) * BLOCK_ROWS as f32) as usize;
            let by = by.min(BLOCK_ROWS - 1);
            for x in ix0..ix1 {
                let bx = ((x as f32 / w as f32) * BLOCK_COLS as f32) as usize;
                let scale = self.block_scale[by * BLOCK_COLS + bx.min(BLOCK_COLS - 1)];
                if scale >= 0.9999 {
                    continue;
                }
                let o = (y as usize * w as usize + x as usize) * 4;
                if frame.data[o + 3] == 0 {
                    continue;
                }
                frame.data[o] = (f32::from(frame.data[o]) * scale).round() as u8;
                frame.data[o + 1] = (f32::from(frame.data[o + 1]) * scale).round() as u8;
                frame.data[o + 2] = (f32::from(frame.data[o + 2]) * scale).round() as u8;
                frame.data[o + 3] = (f32::from(frame.data[o + 3]) * scale).round() as u8;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::room_fields::Field;

    fn wardrobe_fields(w: u32, h: u32) -> RoomFields {
        RoomFields {
            width: w,
            height: h,
            steps_proj: Field::from_fn(w, h, |x, y| {
                if x == 60 && (15..85).contains(&y) {
                    1.0
                } else {
                    0.0
                }
            }),
            relief: Field::from_fn(w, h, |x, _| if x < 60 { 0.9 } else { 0.1 }),
            clutter_keep: Field::filled(w, h, 1.0),
            ..RoomFields::default()
        }
    }

    fn subject_square(size: u32) -> Rgba {
        Rgba {
            width: size,
            height: size,
            data: [255u8, 220, 180, 255].repeat((size * size) as usize),
        }
    }

    fn blank(w: u32, h: u32) -> Rgba {
        Rgba {
            width: w,
            height: h,
            data: vec![0; (w * h * 4) as usize],
        }
    }

    #[test]
    fn zero_lit_pixels_on_furniture_side_during_peek() {
        let rf = wardrobe_fields(160, 100);
        let mut fx = BringToLife::new(&rf, subject_square(32), BringToLifeConfig::default());
        assert_eq!(fx.edges().len(), 1);
        assert_eq!(fx.edges()[0].furniture_side, HideSide::Left);
        fx.trigger_peek();
        let mut out = blank(160, 100);
        for _ in 0..25 {
            fx.render(0.1, &mut out);
        }
        let mut wall_lit = 0usize;
        for y in 0..100u32 {
            for x in 0..160u32 {
                let i = (y as usize * 160 + x as usize) * 4;
                let lit = out.data[i] > 0 || out.data[i + 1] > 0 || out.data[i + 2] > 0;
                if x < 60 {
                    assert!(!lit, "lit pixel leaked onto furniture side at ({x},{y})");
                } else if lit {
                    wall_lit += 1;
                }
            }
        }
        assert!(wall_lit > 20, "expected peeking pixels on wall side");
    }

    #[test]
    #[allow(
        clippy::float_cmp,
        reason = "This fixture checks exact limits or preserved values."
    )]
    fn movement_makes_picture_duck_within_half_a_second() {
        let rf = wardrobe_fields(160, 100);
        let mut fx = BringToLife::new(&rf, subject_square(32), BringToLifeConfig::default());
        let mut out = blank(160, 100);
        fx.trigger_peek();
        for _ in 0..20 {
            fx.render(0.1, &mut out);
        }
        assert!(fx.is_visible());
        fx.report_motion(0.8);
        for _ in 0..5 {
            fx.render(0.09, &mut out);
        }
        assert_eq!(fx.peek_amount(), 0.0);
        assert!(out.data.iter().all(|&b| b == 0));
    }

    #[test]
    fn three_minutes_of_stillness_triggers_crossing_between_edges() {
        let rf = RoomFields {
            width: 180,
            height: 100,
            steps_proj: Field::from_fn(180, 100, |x, y| {
                if (x == 50 || x == 130) && (15..85).contains(&y) {
                    1.0
                } else {
                    0.0
                }
            }),
            relief: Field::from_fn(
                180,
                100,
                |x, _| if !(50..=130).contains(&x) { 0.9 } else { 0.1 },
            ),
            clutter_keep: Field::filled(180, 100, 1.0),
            ..RoomFields::default()
        };
        let mut fx = BringToLife::new(&rf, subject_square(32), BringToLifeConfig::default());
        assert_eq!(fx.edges().len(), 2);
        for _ in 0..910 {
            fx.step(0.2);
        }
        assert_eq!(fx.phase(), PeekPhase::Crossing);
    }

    #[test]
    fn respects_border_clutter_peak_cap_and_cut_black() {
        let mut rf = wardrobe_fields(160, 100);
        rf.clutter_keep = Field::from_fn(160, 100, |x, y| {
            if (62..68).contains(&x) && (45..55).contains(&y) {
                0.0
            } else {
                1.0
            }
        });
        let mut fx = BringToLife::new(&rf, subject_square(32), BringToLifeConfig::default());
        fx.trigger_peek();
        let mut out = blank(160, 100);
        for _ in 0..25 {
            fx.render(0.1, &mut out);
        }
        let max_rgb = out
            .data
            .chunks_exact(4)
            .map(|p| p[0].max(p[1]).max(p[2]))
            .max()
            .unwrap_or(0);
        assert!(max_rgb <= (MAX_PEAK_BRIGHTNESS * 255.0).ceil() as u8);
        let ci = (50 * 160 + 64) * 4;
        assert_eq!(&out.data[ci..ci + 4], [0, 0, 0, 0]);
        fx.cut_black();
        fx.render(0.1, &mut out);
        assert!(out.data.iter().all(|&b| b == 0));
    }

    #[test]
    fn beat_bob_is_capped_and_empty_scan_reports_no_edges() {
        assert!(find_hiding_edges(&RoomFields::default()).is_empty());
        let rf = wardrobe_fields(160, 100);
        let mut fx = BringToLife::new(&rf, subject_square(32), BringToLifeConfig::default());
        let mut accepted = 0usize;
        for i in 0..20 {
            if fx.notify_beat(i as f32 * 0.05) {
                accepted += 1;
            }
        }
        assert!(accepted <= 3, "accepted {accepted} beats in 1 s");
    }
}
