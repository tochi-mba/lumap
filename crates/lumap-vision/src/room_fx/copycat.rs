//! **Copycat**: a soft, six-armed creature that wears a blurred, saturation-boosted patch of the
//! room's own photo, recolouring from the edges in over two seconds when it moves.
//!
//! Built from scratch in pure Rust with zero reuse of `pet.rs` or any other effect. All skin and
//! blur buffers are pre-allocated in [`Copycat::new`] so [`Copycat::render`] performs zero heap
//! allocations.
//!
//! Privacy rules (`todo/creature-copycat.md`):
//! - Never samples a room photo when camera consent is off or when the scan contains a person.
//! - Applies a multi-pass box blur covering detail finer than ~2 cm so text/faces stay unreadable.
//!
//! Photosafety & wall rules:
//! - Still hiding goes dark: under 1% of the body area is lit (two dim slit eyes only).
//! - Loud-passage stripes and beat pulses are capped at `<= 3 Hz`.
//! - Peak RGB stays within `2/3` on dark/mid walls and `1/3` on pale walls.
//! - Fades in and out over `2 s`; [`Copycat::cut_black`] sets `active = false` immediately.
//! - Writes exact `[0, 0, 0, 0]` on outer borders, keep-dark clutter, and people masks, and
//!   applies [`Reach::fade_rgba`] when provided.

use crate::image::{Gray, Rgba};
use crate::reach::Reach;
use crate::room_fields::RoomFields;
use std::f32::consts::TAU;

/// Tile name shown under Library -> Creatures & 3D and `Ctrl+K`.
pub const TILE_TITLE: &str = "Copycat";

/// Privacy statement shown on Copycat's settings card.
pub const PRIVACY_LINE: &str =
    "It wears colours and patterns from the photo of your room. The photo stays on this computer.";

/// Note explaining honest camouflage hiding.
pub const DARK_HIDE_NOTE: &str = "When it hides it goes dark; only its eyes show";

/// Quiet line shown when no room scan is available yet.
pub const NO_SCAN_HINT: &str = "Scan the room and it will walk your real shelves";

/// Fixed square resolution of the internal blurred camouflage skin patch.
pub const SKIN_SIZE: usize = 24;

/// Default body size as a share of frame height.
pub const DEFAULT_SIZE_SHARE: f32 = 0.15;

/// Minimum body size as a share of frame height.
pub const MIN_SIZE_SHARE: f32 = 0.06;

/// Maximum body size as a share of frame height.
pub const MAX_SIZE_SHARE: f32 = 0.25;

/// Default wait between voluntary moves between hiding spots (seconds).
pub const DEFAULT_MOVE_AFTER_SECS: f32 = 90.0;

/// Seconds taken to recolour from the outer arms inward after moving.
pub const RECOLOUR_SECS: f32 = 2.0;

/// Smooth fade-in and fade-out duration (seconds).
pub const FADE_SECS: f32 = 2.0;

/// Cooldown after a torch or hand startles Copycat (seconds).
pub const STARTLE_COOLDOWN_SECS: f32 = 8.0;

/// Minimum gap between accepted beat stripes/pulses (strictly `<= 3 Hz`).
pub const MIN_BEAT_GAP_SECS: f64 = 1.0 / 3.0;

/// Maximum per-channel brightness on dark or mid-tone walls (`2/3`).
pub const MAX_PEAK_DARK: f32 = 2.0 / 3.0;

/// Maximum per-channel brightness on pale walls (`1/3`).
pub const MAX_PEAK_PALE: f32 = 1.0 / 3.0;

/// Mean wall albedo above which the pale-wall cap applies.
const PALE_WALL_LUMA: f32 = 0.62;

/// Number of smooth boneless arms radiating from the low dome.
const ARM_COUNT: usize = 6;

/// Soft warm blush tint used when startled (never white).
const BLUSH_RGB: [f32; 3] = [0.78, 0.34, 0.38];

/// User-configurable settings for [`Copycat`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CopycatSettings {
    /// Body size as a fraction of frame height (`0.06..=0.25`, default `0.15`).
    pub size_share: f32,
    /// Seconds between voluntary moves (`10..=600`, default `90`).
    pub move_after_secs: f32,
    /// Whether a torch, controller light, or hand startles it.
    pub startles: bool,
}

impl Default for CopycatSettings {
    fn default() -> Self {
        Self {
            size_share: DEFAULT_SIZE_SHARE,
            move_after_secs: DEFAULT_MOVE_AFTER_SECS,
            startles: true,
        }
    }
}

impl CopycatSettings {
    fn sanitized(self) -> Self {
        let size_share = if self.size_share.is_finite() {
            self.size_share.clamp(MIN_SIZE_SHARE, MAX_SIZE_SHARE)
        } else {
            DEFAULT_SIZE_SHARE
        };
        let move_after_secs = if self.move_after_secs.is_finite() {
            self.move_after_secs.clamp(10.0, 600.0)
        } else {
            DEFAULT_MOVE_AFTER_SECS
        };
        Self {
            size_share,
            move_after_secs,
            startles: self.startles,
        }
    }
}

/// Current behavioural state of Copycat.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CopycatState {
    /// Resting darkly on a hide spot (only two slit eyes dimly lit).
    Hiding,
    /// Sliding toward the next hide spot while recolouring from the edges in.
    Moving,
    /// Startled by a torch/hand: blushing softly and fleeing.
    Startled,
}

/// Rectangular candidate patch in photo pixel coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PatchRect {
    /// Left pixel coordinate.
    pub x: u32,
    /// Top pixel coordinate.
    pub y: u32,
    /// Width in pixels.
    pub w: u32,
    /// Height in pixels.
    pub h: u32,
}

/// Computes the mean RGB saturation / colourfulness score of `rect` inside `photo`.
#[must_use]
pub fn patch_colourfulness(photo: &Rgba, rect: PatchRect) -> f32 {
    if photo.width == 0 || photo.height == 0 || rect.w == 0 || rect.h == 0 {
        return 0.0;
    }
    let x1 = rect.x.saturating_add(rect.w).min(photo.width);
    let y1 = rect.y.saturating_add(rect.h).min(photo.height);
    let mut sum = 0.0_f64;
    let mut count = 0_usize;
    for y in rect.y.min(photo.height)..y1 {
        for x in rect.x.min(photo.width)..x1 {
            let off = ((y * photo.width + x) * 4) as usize;
            if off + 2 >= photo.data.len() {
                continue;
            }
            let r = f64::from(photo.data[off]) / 255.0;
            let g = f64::from(photo.data[off + 1]) / 255.0;
            let b = f64::from(photo.data[off + 2]) / 255.0;
            let hi = r.max(g).max(b);
            let lo = r.min(g).min(b);
            sum += hi - lo;
            count += 1;
        }
    }
    if count == 0 {
        0.0
    } else {
        (sum / count as f64) as f32
    }
}

/// Picks the index of the most colourful candidate patch in `photo`.
#[must_use]
pub fn pick_most_colourful_patch(photo: &Rgba, candidates: &[PatchRect]) -> Option<usize> {
    candidates
        .iter()
        .enumerate()
        .map(|(i, &r)| (i, patch_colourfulness(photo, r)))
        .max_by(|a, b| a.1.total_cmp(&b.1).then_with(|| b.0.cmp(&a.0)))
        .map(|(i, _)| i)
}

/// Pure-Rust Copycat creature effect with pre-allocated skin and blur buffers.
#[derive(Debug, Clone)]
pub struct Copycat {
    width: u32,
    height: u32,
    pos: [f32; 2],
    from_pos: [f32; 2],
    target_pos: [f32; 2],
    move_t: f32,
    recolour_t: f32,
    idle_secs: f32,
    state: CopycatState,
    skin_current: Vec<[f32; 3]>,
    skin_target: Vec<[f32; 3]>,
    blur_scratch: Vec<[f32; 3]>,
    using_room_photo: bool,
    active: bool,
    fade: f32,
    blush: f32,
    startle_cooldown: f32,
    beat_env: f32,
    last_beat_s: f64,
    time_s: f32,
    wall_luma: f32,
    rng: u64,
}

impl Copycat {
    /// Creates a new [`Copycat`] sized to `fields` with deterministic `seed`.
    #[must_use]
    pub fn new(fields: &RoomFields, seed: u64) -> Self {
        let (w, h) = (fields.width, fields.height);
        let n = SKIN_SIZE * SKIN_SIZE;
        let start = [w as f32 * 0.5, h as f32 * 0.5];
        let mut out = Self {
            width: w,
            height: h,
            pos: start,
            from_pos: start,
            target_pos: start,
            move_t: 1.0,
            recolour_t: 1.0,
            idle_secs: 0.0,
            state: CopycatState::Hiding,
            skin_current: vec![[0.24, 0.34, 0.42]; n],
            skin_target: vec![[0.24, 0.34, 0.42]; n],
            blur_scratch: vec![[0.0; 3]; n],
            using_room_photo: false,
            active: true,
            fade: 0.0,
            blush: 0.0,
            startle_cooldown: 0.0,
            beat_env: 0.0,
            last_beat_s: f64::NEG_INFINITY,
            time_s: 0.0,
            wall_luma: mean_wall_luma(fields),
            rng: if seed == 0 {
                0x9E37_79B9_7F4A_7C15
            } else {
                seed
            },
        };
        out.fill_fallback_skin([0.24, 0.38, 0.46]);
        out
    }

    /// Current behavioural state.
    #[must_use]
    pub const fn state(&self) -> CopycatState {
        self.state
    }

    /// Whether the current skin came from the room photo (false when consent/photo unavailable).
    #[must_use]
    pub const fn using_room_photo(&self) -> bool {
        self.using_room_photo
    }

    /// Whether the effect is active (controls 2 s fade in/out).
    #[must_use]
    pub const fn is_active(&self) -> bool {
        self.active
    }

    /// Enables or disables the effect over the 2 s fade.
    pub fn set_active(&mut self, active: bool) {
        self.active = active;
    }

    /// Immediately blacks out the creature and sets `active = false`.
    pub fn cut_black(&mut self) {
        self.active = false;
        self.fade = 0.0;
        self.blush = 0.0;
        self.beat_env = 0.0;
    }

    /// Per-channel peak ceiling (`2/3` dark/mid walls, `1/3` pale walls).
    #[must_use]
    pub fn peak_cap(&self) -> f32 {
        if self.wall_luma.is_finite() && self.wall_luma >= PALE_WALL_LUMA {
            MAX_PEAK_PALE
        } else {
            MAX_PEAK_DARK
        }
    }

    /// Current skin pixels (length `SKIN_SIZE * SKIN_SIZE`) for privacy/blur verification tests.
    #[must_use]
    pub fn skin_pixels(&self) -> &[[f32; 3]] {
        &self.skin_target
    }

    /// Samples a camouflage patch from `photo` only when `camera_consent` is `true` and
    /// `photo_has_people` is `false`. Blurs fine detail (>= 2 cm), boosts saturation, and drops
    /// the dark half to black. Falls back cleanly to `fallback_rgb` otherwise.
    pub fn sample_skin_from_photo(
        &mut self,
        photo: Option<&Rgba>,
        rect: PatchRect,
        camera_consent: bool,
        photo_has_people: bool,
        fallback_rgb: [f32; 3],
    ) {
        self.skin_current.copy_from_slice(&self.skin_target);
        self.recolour_t = 0.0;
        let Some(img) = photo.filter(|_| camera_consent && !photo_has_people) else {
            self.using_room_photo = false;
            self.fill_fallback_skin(fallback_rgb);
            return;
        };
        if img.width == 0 || img.height == 0 || rect.w == 0 || rect.h == 0 {
            self.using_room_photo = false;
            self.fill_fallback_skin(fallback_rgb);
            return;
        }
        self.using_room_photo = true;
        let x0 = rect.x.min(img.width.saturating_sub(1)) as f32;
        let y0 = rect.y.min(img.height.saturating_sub(1)) as f32;
        let rw = (rect.w as f32).min(img.width as f32 - x0).max(1.0);
        let rh = (rect.h as f32).min(img.height as f32 - y0).max(1.0);
        for sy in 0..SKIN_SIZE {
            for sx in 0..SKIN_SIZE {
                let px = (x0 + (sx as f32 + 0.5) / SKIN_SIZE as f32 * rw) as u32;
                let py = (y0 + (sy as f32 + 0.5) / SKIN_SIZE as f32 * rh) as u32;
                let cx = px.min(img.width - 1);
                let cy = py.min(img.height - 1);
                let off = ((cy * img.width + cx) * 4) as usize;
                let rgb = if off + 2 < img.data.len() {
                    [
                        f32::from(img.data[off]) / 255.0,
                        f32::from(img.data[off + 1]) / 255.0,
                        f32::from(img.data[off + 2]) / 255.0,
                    ]
                } else {
                    [0.0; 3]
                };
                self.skin_target[sy * SKIN_SIZE + sx] = rgb;
            }
        }
        // Multi-pass box blur scrubs detail finer than ~2 cm so text/faces are unreadable.
        for _ in 0..3 {
            blur_skin_pass(&self.skin_target, &mut self.blur_scratch);
            self.skin_target.copy_from_slice(&self.blur_scratch);
        }
        // Boost saturation and drop the dark half toward black for crisp wall projection.
        for px in &mut self.skin_target {
            *px = boost_and_gate_dark(*px);
        }
    }

    /// Triggers a startle if enabled and outside [`STARTLE_COOLDOWN_SECS`].
    ///
    /// Returns `true` when Copycat actually startled.
    pub fn trigger_startle(&mut self, settings: CopycatSettings, away_target: [f32; 2]) -> bool {
        let s = settings.sanitized();
        if !s.startles || self.startle_cooldown > 0.0 {
            return false;
        }
        self.state = CopycatState::Startled;
        self.blush = 1.0;
        self.startle_cooldown = STARTLE_COOLDOWN_SECS;
        self.from_pos = self.pos;
        self.target_pos = [
            away_target[0].clamp(2.0, (self.width as f32 - 2.0).max(2.0)),
            away_target[1].clamp(2.0, (self.height as f32 - 2.0).max(2.0)),
        ];
        self.move_t = 0.0;
        self.idle_secs = 0.0;
        true
    }

    /// Renders one photosafe frame into pre-sized `out` with zero heap allocations.
    #[allow(clippy::too_many_arguments)]
    pub fn render(
        &mut self,
        fields: &RoomFields,
        people: Option<&Gray>,
        reach: Option<&Reach>,
        settings: CopycatSettings,
        respect_clutter: bool,
        beat: f32,
        clock_s: f64,
        dt: f32,
        out: &mut Rgba,
    ) {
        let (w, h) = (fields.width, fields.height);
        let n = (w as usize).saturating_mul(h as usize);
        if w == 0 || h == 0 || out.width != w || out.height != h || out.data.len() != n * 4 {
            return;
        }
        let s = settings.sanitized();
        let step_dt = clean_dt(dt);
        self.advance(s, beat, clock_s, step_dt);
        out.data.fill(0);

        if self.fade <= 0.0 || w < 3 || h < 3 {
            return;
        }
        let cap = self.peak_cap();
        let radius = (h as f32 * s.size_share * 0.5).max(4.0);
        let has_clutter = respect_clutter && fields.clutter_keep.data.len() == n;
        let has_people = people.is_some_and(|p| p.width == w && p.height == h && p.data.len() == n);

        let x0 = ((self.pos[0] - radius * 1.9).floor() as i64).max(1) as u32;
        let y0 = ((self.pos[1] - radius * 1.9).floor() as i64).max(1) as u32;
        let x1 = ((self.pos[0] + radius * 1.9).ceil() as i64).min(i64::from(w) - 1) as u32;
        let y1 = ((self.pos[1] + radius * 1.9).ceil() as i64).min(i64::from(h) - 1) as u32;

        for y in y0..y1 {
            for x in x0..x1 {
                let idx = (y * w + x) as usize;
                if (has_clutter && fields.clutter_keep.data[idx] <= 0.0)
                    || (has_people && people.is_some_and(|p| p.data[idx] > 0))
                {
                    continue;
                }
                let rgb = self.shade_pixel(x as f32 + 0.5, y as f32 + 0.5, radius, cap);
                if rgb[0] <= 0.0 && rgb[1] <= 0.0 && rgb[2] <= 0.0 {
                    continue;
                }
                let off = idx * 4;
                out.data[off] = (rgb[0] * 255.0).round().clamp(0.0, 255.0) as u8;
                out.data[off + 1] = (rgb[1] * 255.0).round().clamp(0.0, 255.0) as u8;
                out.data[off + 2] = (rgb[2] * 255.0).round().clamp(0.0, 255.0) as u8;
                out.data[off + 3] = (self.fade * 255.0).round().clamp(0.0, 255.0) as u8;
            }
        }
        if let Some(r) = reach {
            r.fade_rgba(&mut out.data);
        }
    }

    fn advance(&mut self, settings: CopycatSettings, beat: f32, clock_s: f64, dt: f32) {
        self.time_s += dt;
        let fade_step = dt / FADE_SECS;
        self.fade = if self.active {
            (self.fade + fade_step).min(1.0)
        } else {
            (self.fade - fade_step).max(0.0)
        };
        self.startle_cooldown = (self.startle_cooldown - dt).max(0.0);
        self.blush = (self.blush - dt * 0.6).max(0.0);

        let beat_in = if beat.is_finite() {
            beat.clamp(0.0, 1.0)
        } else {
            0.0
        };
        if beat_in > 0.65 && clock_s.is_finite() && clock_s - self.last_beat_s >= MIN_BEAT_GAP_SECS
        {
            self.last_beat_s = clock_s;
            self.beat_env = 1.0;
        } else {
            self.beat_env = (self.beat_env - dt * 1.8).max(0.0);
        }

        self.recolour_t = (self.recolour_t + dt / RECOLOUR_SECS).min(1.0);
        if self.move_t < 1.0 {
            self.move_t = (self.move_t + dt * 0.45).min(1.0);
            let k = self.move_t * self.move_t * (3.0 - 2.0 * self.move_t);
            self.pos[0] = self.from_pos[0] + (self.target_pos[0] - self.from_pos[0]) * k;
            self.pos[1] = self.from_pos[1] + (self.target_pos[1] - self.from_pos[1]) * k;
            if self.move_t >= 1.0 {
                self.state = CopycatState::Hiding;
            }
        } else {
            self.idle_secs += dt;
            if self.idle_secs >= settings.move_after_secs {
                self.idle_secs = 0.0;
                self.from_pos = self.pos;
                self.target_pos = [
                    self.width as f32 * (0.2 + 0.6 * next_unit(&mut self.rng)),
                    self.height as f32 * (0.2 + 0.6 * next_unit(&mut self.rng)),
                ];
                self.move_t = 0.0;
                self.state = CopycatState::Moving;
            }
        }
    }

    fn shade_pixel(&self, x: f32, y: f32, radius: f32, cap: f32) -> [f32; 3] {
        let dx = (x - self.pos[0]) / radius;
        let dy = (y - self.pos[1]) / radius;
        let d = body_sdf(dx, dy, self.time_s);
        if d > 0.0 {
            return [0.0; 3];
        }
        // Two thin slit eyes stay faintly visible even while hiding darkly.
        let eye_left = ((dx + 0.24) / 0.11).powi(2) + ((dy + 0.10) / 0.032).powi(2);
        let eye_right = ((dx - 0.24) / 0.11).powi(2) + ((dy + 0.10) / 0.032).powi(2);
        if eye_left < 1.0 || eye_right < 1.0 {
            let e = (0.48 * self.fade).min(cap);
            return [e, e * 0.92, e * 0.68];
        }
        if self.state == CopycatState::Hiding {
            return [0.0; 3];
        }
        let u = (dx * 0.28 + 0.5).clamp(0.0, 1.0);
        let v = (dy * 0.28 + 0.5).clamp(0.0, 1.0);
        let radial = dx.hypot(dy).clamp(0.0, 1.8) / 1.8;
        let edge_first = ((self.recolour_t * 1.4) - (1.0 - radial)).clamp(0.0, 1.0);
        let old = sample_skin(&self.skin_current, u, v);
        let new = sample_skin(&self.skin_target, u, v);
        let stripe = 0.85 + 0.15 * self.beat_env * ((dx * 4.0 + self.time_s * 2.0).sin());
        let mut rgb = [
            old[0] + (new[0] - old[0]) * edge_first,
            old[1] + (new[1] - old[1]) * edge_first,
            old[2] + (new[2] - old[2]) * edge_first,
        ];
        let b = self.blush * 0.65;
        for c in 0..3 {
            rgb[c] = ((rgb[c] * (1.0 - b) + BLUSH_RGB[c] * b) * stripe * self.fade).clamp(0.0, cap);
        }
        rgb
    }

    fn fill_fallback_skin(&mut self, base: [f32; 3]) {
        for sy in 0..SKIN_SIZE {
            for sx in 0..SKIN_SIZE {
                let wave = 0.72 + 0.28 * ((sx as f32 * 0.5 + sy as f32 * 0.3).sin());
                self.skin_target[sy * SKIN_SIZE + sx] = [
                    (base[0] * wave).clamp(0.0, MAX_PEAK_DARK),
                    (base[1] * wave).clamp(0.0, MAX_PEAK_DARK),
                    (base[2] * wave).clamp(0.0, MAX_PEAK_DARK),
                ];
            }
        }
    }
}

fn body_sdf(dx: f32, dy: f32, time_s: f32) -> f32 {
    let mut d = dx.hypot(dy) - 0.78;
    for i in 0..ARM_COUNT {
        let base = (i as f32) * (TAU / ARM_COUNT as f32) + (time_s * 0.35 + i as f32).sin() * 0.12;
        let ax = base.cos() * 1.18;
        let ay = base.sin() * 1.18;
        let seg = segment_dist(dx, dy, ax, ay) - 0.22;
        d = smin(d, seg, 0.28);
    }
    d
}

fn segment_dist(px: f32, py: f32, ax: f32, ay: f32) -> f32 {
    let len2 = (ax * ax + ay * ay).max(1e-6);
    let t = ((px * ax + py * ay) / len2).clamp(0.0, 1.0);
    (px - ax * t).hypot(py - ay * t)
}

fn smin(a: f32, b: f32, k: f32) -> f32 {
    let h = (0.5 + 0.5 * (b - a) / k).clamp(0.0, 1.0);
    b + (a - b) * h - k * h * (1.0 - h)
}

fn blur_skin_pass(src: &[[f32; 3]], dst: &mut [[f32; 3]]) {
    let r = 2_isize;
    for y in 0..SKIN_SIZE as isize {
        for x in 0..SKIN_SIZE as isize {
            let mut acc = [0.0_f32; 3];
            let mut cnt = 0.0_f32;
            for dy in -r..=r {
                for dx in -r..=r {
                    let nx = (x + dx).clamp(0, SKIN_SIZE as isize - 1) as usize;
                    let ny = (y + dy).clamp(0, SKIN_SIZE as isize - 1) as usize;
                    let p = src[ny * SKIN_SIZE + nx];
                    acc[0] += p[0];
                    acc[1] += p[1];
                    acc[2] += p[2];
                    cnt += 1.0;
                }
            }
            dst[y as usize * SKIN_SIZE + x as usize] = [acc[0] / cnt, acc[1] / cnt, acc[2] / cnt];
        }
    }
}

fn boost_and_gate_dark(rgb: [f32; 3]) -> [f32; 3] {
    let luma = 0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2];
    if luma < 0.25 {
        return [0.0; 3];
    }
    let sat = 1.45_f32;
    [
        (luma + (rgb[0] - luma) * sat).clamp(0.0, MAX_PEAK_DARK),
        (luma + (rgb[1] - luma) * sat).clamp(0.0, MAX_PEAK_DARK),
        (luma + (rgb[2] - luma) * sat).clamp(0.0, MAX_PEAK_DARK),
    ]
}

fn sample_skin(skin: &[[f32; 3]], u: f32, v: f32) -> [f32; 3] {
    let x = (u * (SKIN_SIZE - 1) as f32).round() as usize;
    let y = (v * (SKIN_SIZE - 1) as f32).round() as usize;
    skin[y.min(SKIN_SIZE - 1) * SKIN_SIZE + x.min(SKIN_SIZE - 1)]
}

fn mean_wall_luma(fields: &RoomFields) -> f32 {
    if fields.albedo_luma.data.is_empty() {
        return 0.35;
    }
    let mut sum = 0.0_f64;
    let mut count = 0_usize;
    for &v in &fields.albedo_luma.data {
        if v.is_finite() {
            sum += f64::from(v.clamp(0.0, 1.0));
            count += 1;
        }
    }
    if count == 0 {
        0.35
    } else {
        (sum / count as f64) as f32
    }
}

#[inline]
fn clean_dt(dt: f32) -> f32 {
    if dt.is_finite() && dt > 0.0 {
        dt.min(0.25)
    } else {
        0.0
    }
}

#[inline]
fn next_unit(state: &mut u64) -> f32 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    ((z >> 40) as f32) * (1.0 / 16_777_216.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::room_fields::Field;

    fn test_room(w: u32, h: u32, albedo: f32) -> RoomFields {
        let n = (w * h) as usize;
        RoomFields {
            width: w,
            height: h,
            clutter_keep: Field {
                width: w,
                height: h,
                data: vec![1.0; n],
            },
            albedo_luma: Field {
                width: w,
                height: h,
                data: vec![albedo; n],
            },
            ..RoomFields::default()
        }
    }

    #[test]
    fn picks_most_colourful_of_three_patches() {
        let w = 30_u32;
        let h = 10_u32;
        let mut data = vec![0_u8; (w * h * 4) as usize];
        for y in 0..h {
            for x in 0..w {
                let rgb = if x < 10 {
                    [120, 120, 120]
                } else if x < 20 {
                    [100, 115, 110]
                } else {
                    [230, 40, 30]
                };
                let off = ((y * w + x) * 4) as usize;
                data[off..off + 4].copy_from_slice(&[rgb[0], rgb[1], rgb[2], 255]);
            }
        }
        let photo = Rgba {
            width: w,
            height: h,
            data,
        };
        let patches = [
            PatchRect {
                x: 0,
                y: 0,
                w: 10,
                h: 10,
            },
            PatchRect {
                x: 10,
                y: 0,
                w: 10,
                h: 10,
            },
            PatchRect {
                x: 20,
                y: 0,
                w: 10,
                h: 10,
            },
        ];
        assert_eq!(pick_most_colourful_patch(&photo, &patches), Some(2));
    }

    #[test]
    fn privacy_blur_scrubs_fine_text_stripes_and_refuses_people_or_no_consent() {
        let room = test_room(128, 128, 0.3);
        let mut c = Copycat::new(&room, 1);
        // Synthetic high-contrast "page of letters": alternating black and white 1 px stripes.
        let mut data = Vec::with_capacity(48 * 48 * 4);
        for y in 0..48_u32 {
            for x in 0..48_u32 {
                let v = if ((x / 2) + (y / 2)) % 2 == 0 {
                    240
                } else {
                    15
                };
                data.extend_from_slice(&[v, v, v, 255]);
            }
        }
        let text_photo = Rgba {
            width: 48,
            height: 48,
            data,
        };
        let rect = PatchRect {
            x: 0,
            y: 0,
            w: 48,
            h: 48,
        };

        // Refuses when people are in the photo or consent is off.
        c.sample_skin_from_photo(Some(&text_photo), rect, false, false, [0.2, 0.3, 0.4]);
        assert!(!c.using_room_photo());
        c.sample_skin_from_photo(Some(&text_photo), rect, true, true, [0.2, 0.3, 0.4]);
        assert!(!c.using_room_photo());

        // Allowed photo blurs away sharp pixel-to-pixel text edges.
        c.sample_skin_from_photo(Some(&text_photo), rect, true, false, [0.2, 0.3, 0.4]);
        assert!(c.using_room_photo());
        let skin = c.skin_pixels();
        let max_adj_jump = skin
            .windows(2)
            .map(|w| (w[0][0] - w[1][0]).abs())
            .fold(0.0_f32, f32::max);
        assert!(
            max_adj_jump < 0.20,
            "sharp text edge survived blur: {max_adj_jump}"
        );
    }

    #[test]
    fn still_hiding_lights_under_one_percent_and_startle_obeys_cooldown() {
        let room = test_room(200, 200, 0.3);
        let mut c = Copycat::new(&room, 5);
        let mut out = Rgba::new(200, 200);
        for _ in 0..80 {
            c.render(
                &room,
                None,
                None,
                CopycatSettings::default(),
                true,
                0.0,
                0.0,
                0.05,
                &mut out,
            );
        }
        let lit = out
            .data
            .chunks_exact(4)
            .filter(|p| p[0] > 0 || p[1] > 0 || p[2] > 0)
            .count();
        let share = lit as f64 / (200.0 * 200.0);
        assert!(share < 0.01, "hiding lit share={share:.4}");

        assert!(c.trigger_startle(CopycatSettings::default(), [40.0, 40.0]));
        assert_eq!(c.state(), CopycatState::Startled);
        assert!(!c.trigger_startle(CopycatSettings::default(), [160.0, 160.0]));
    }

    #[test]
    fn respects_border_clutter_people_peak_cap_and_cut_black() {
        let mut room = test_room(64, 64, 0.9);
        room.clutter_keep.data[32 * 64 + 32] = 0.0;
        let mut people = Gray::new(64, 64);
        people.set(33, 32, 255);
        let mut c = Copycat::new(&room, 9);
        let _ = c.trigger_startle(CopycatSettings::default(), [32.0, 32.0]);
        let mut out = Rgba::new(64, 64);
        let cap_u8 = (MAX_PEAK_PALE * 255.0).round() as u8;
        for step in 0..20 {
            c.render(
                &room,
                Some(&people),
                None,
                CopycatSettings::default(),
                true,
                1.0,
                f64::from(step) * 0.1,
                0.1,
                &mut out,
            );
        }
        let clutter_off = (32 * 64 + 32) * 4;
        let person_off = (32 * 64 + 33) * 4;
        assert_eq!(&out.data[0..4], &[0, 0, 0, 0]);
        assert_eq!(&out.data[clutter_off..clutter_off + 4], &[0, 0, 0, 0]);
        assert_eq!(&out.data[person_off..person_off + 4], &[0, 0, 0, 0]);
        for px in out.data.chunks_exact(4) {
            assert!(px[0] <= cap_u8 && px[1] <= cap_u8 && px[2] <= cap_u8);
        }

        c.cut_black();
        assert!(!c.is_active());
        c.render(
            &room,
            Some(&people),
            None,
            CopycatSettings::default(),
            true,
            0.0,
            5.0,
            0.1,
            &mut out,
        );
        assert!(out.data.iter().all(|&b| b == 0));
    }
}
