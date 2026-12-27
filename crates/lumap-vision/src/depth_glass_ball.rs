//! Glass Ball: a solid glass sphere that rolls along a ledge showing your room inverted inside.
//!
//! Pure-Rust spherical refraction, contrast lift, caustic shadow, rotating internal bubbles,
//! and ledge-bounded rolling physics designed around `todo/depth-glass-ball.md`:
//!
//! - **Inverted refraction:** [`refract_uv`] maps every point inside the disc to the opposite
//!   side of the scan photo (or fallback surface content when no scan photo is present), with
//!   stronger bending toward the rim so the whole room stays visible inside the sphere.
//! - **White-room readability:** lifts contrast and chroma before tinting (`Clear`, `Amber`,
//!   `Smoke`) so pale walls still read clearly inside the glass.
//! - **Caustic shadow & rim:** casts a soft dark shadow beneath the ball with a warm focused
//!   bright spot in its centre, plus a thin Fresnel rim and lamp-side highlight.
//! - **Safety:** caps RGB peak at [`MAX_CHANNEL`] (zero pure white `[255, 255, 255]`), rate-
//!   limits beat nudges to [`BEAT_COOLDOWN_SECS`] (<= 2.2/s < 3 Hz), dims over people masks,
//!   clears borders and keep-dark clutter to exact `[0, 0, 0, 0]`, uses a 2 s
//!   [`FadeEnvelope`], and clears immediately on [`GlassBall::cut_black`].
//! - **Zero runtime allocations** inside `step` and `render`.

use crate::image::{Gray, Rgba};
use crate::room_fx::fx_kit::FadeEnvelope;

/// Smallest allowed ball radius (projector/source pixels).
pub const MIN_RADIUS_PX: f32 = 40.0;
/// Largest allowed ball radius (projector/source pixels).
pub const MAX_RADIUS_PX: f32 = 140.0;
/// Default ball radius matching the Glass Ball Library tile.
pub const DEFAULT_RADIUS_PX: f32 = 85.0;
/// Default gentle room-lean share (`0.0..=1.0`).
pub const DEFAULT_LEAN: f32 = 0.4;
/// Maximum RGB channel emitted by any pixel so highlights never clip to pure white.
pub const MAX_CHANNEL: u8 = 235;
/// Minimum rest between beat nudges (seconds, <= 2.2 nudges/s < 3 Hz).
pub const BEAT_COOLDOWN_SECS: f32 = 0.45;
/// Fixed count of tiny bubbles turning inside the glass sphere.
const BUBBLE_COUNT: usize = 5;

/// Glass colour preset for the sphere.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GlassTint {
    /// Neutral crystal-clear glass.
    #[default]
    Clear,
    /// Warm honey-amber glass.
    Amber,
    /// Muted cool smoke glass.
    Smoke,
}

impl GlassTint {
    /// RGB multiplier applied to the refracted room image.
    #[must_use]
    pub const fn multiplier(self) -> [f32; 3] {
        match self {
            Self::Clear => [0.96, 0.99, 1.0],
            Self::Amber => [1.0, 0.80, 0.52],
            Self::Smoke => [0.68, 0.72, 0.76],
        }
    }

    /// Plain label for the settings card.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Clear => "Clear",
            Self::Amber => "Amber",
            Self::Smoke => "Smoke",
        }
    }
}

/// User-facing settings for Glass Ball.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GlassBallSettings {
    /// Sphere radius in pixels (`40.0..=140.0`, default `85.0`).
    pub radius_px: f32,
    /// How strongly the room leans side to side (`0.0..=1.0`, default `0.4`).
    pub lean: f32,
    /// Glass colour tint (`Clear`, `Amber`, or `Smoke`).
    pub glass: GlassTint,
    /// Whether controller accelerometer tilt drives the ball.
    pub tilt_with_controller: bool,
    /// Normalized rim refraction strength (higher bends more of the room inside).
    pub rim_bend: f32,
    /// Direction toward the room lamp in screen space (normalized internally).
    pub lamp_dir: [f32; 2],
}

impl Default for GlassBallSettings {
    fn default() -> Self {
        Self {
            radius_px: DEFAULT_RADIUS_PX,
            lean: DEFAULT_LEAN,
            glass: GlassTint::Clear,
            tilt_with_controller: true,
            rim_bend: 1.65,
            lamp_dir: [-0.55, -0.65],
        }
    }
}

/// Solid horizontal bounds the ball rests on and must never leave.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LedgeBounds {
    /// Left wall boundary (pixels).
    pub left_x: f32,
    /// Right wall boundary (pixels).
    pub right_x: f32,
    /// Top surface y-coordinate of the ledge (pixels; ball bottom rests here).
    pub surface_y: f32,
}

impl LedgeBounds {
    /// Returns a sensible default ledge across the lower portion of a frame of size `(w, h)`.
    #[must_use]
    pub fn default_for_frame(width: u32, height: u32) -> Self {
        let w = width.max(4) as f32;
        let h = height.max(4) as f32;
        Self {
            left_x: w * 0.08,
            right_x: w * 0.92,
            surface_y: h * 0.78,
        }
    }
}

/// Internal bubble offset in normalized unit-sphere coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Bubble {
    radius_orbit: f32,
    phase: f32,
    z_bias: f32,
    size_norm: f32,
}

const BUBBLES: [Bubble; BUBBLE_COUNT] = [
    Bubble {
        radius_orbit: 0.28,
        phase: 0.4,
        z_bias: 0.15,
        size_norm: 0.055,
    },
    Bubble {
        radius_orbit: 0.44,
        phase: 1.9,
        z_bias: -0.25,
        size_norm: 0.042,
    },
    Bubble {
        radius_orbit: 0.36,
        phase: 3.1,
        z_bias: 0.32,
        size_norm: 0.036,
    },
    Bubble {
        radius_orbit: 0.56,
        phase: 4.5,
        z_bias: 0.10,
        size_norm: 0.032,
    },
    Bubble {
        radius_orbit: 0.22,
        phase: 5.4,
        z_bias: -0.18,
        size_norm: 0.048,
    },
];

/// Per-frame external input driving the glass ball.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct BallDrive {
    /// Controller tilt acceleration along x (`-1.0..=1.0`).
    pub controller_tilt_x: f32,
    /// Audio beat impulse (`0.0..=1.0`, nudges the ball with cooldown).
    pub beat: f32,
    /// True when a person's hand blocks or rests on the ball.
    pub hand_blocking: bool,
    /// Overall intensity multiplier (`0.0..=1.0`).
    pub intensity: f32,
}

/// Fixed-size simulation and spherical-refraction renderer for Glass Ball.
#[derive(Debug, Clone)]
pub struct GlassBall {
    settings: GlassBallSettings,
    bounds: LedgeBounds,
    pos: [f32; 2],
    vel_x: f32,
    roll_angle: f32,
    elapsed_secs: f32,
    beat_cooldown: f32,
    active: bool,
    envelope: FadeEnvelope,
}

impl GlassBall {
    /// Creates a new glass ball resting at the centre of `bounds`.
    #[must_use]
    pub fn new(bounds: LedgeBounds, settings: GlassBallSettings) -> Self {
        let clamped = sanitize_settings(settings);
        let r = clamped
            .radius_px
            .min(((bounds.right_x - bounds.left_x) * 0.45).max(4.0));
        let mid_x = (bounds.left_x + bounds.right_x) * 0.5;
        Self {
            settings: clamped,
            bounds,
            pos: [mid_x, bounds.surface_y - r],
            vel_x: 0.0,
            roll_angle: 0.0,
            elapsed_secs: 0.0,
            beat_cooldown: 0.0,
            active: true,
            envelope: FadeEnvelope::new(),
        }
    }

    /// Current centre position `[x, y]` in pixels.
    #[must_use]
    pub const fn position(&self) -> [f32; 2] {
        self.pos
    }

    /// Effective ball radius clamped to fit inside `bounds`.
    #[must_use]
    pub fn effective_radius(&self) -> f32 {
        let span = (self.bounds.right_x - self.bounds.left_x).max(8.0);
        self.settings.radius_px.min(span * 0.45).max(4.0)
    }

    /// Current rolling angle in radians.
    #[must_use]
    pub const fn roll_angle(&self) -> f32 {
        self.roll_angle
    }

    /// Current horizontal velocity (pixels per second).
    #[must_use]
    pub const fn velocity_x(&self) -> f32 {
        self.vel_x
    }

    /// Active settings.
    #[must_use]
    pub const fn settings(&self) -> GlassBallSettings {
        self.settings
    }

    /// Updates settings and re-clamps position strictly inside `bounds`.
    pub fn set_settings(&mut self, settings: GlassBallSettings) {
        self.settings = sanitize_settings(settings);
        self.clamp_to_bounds();
    }

    /// Updates the solid ledge bounds and re-clamps position strictly inside them.
    pub fn set_bounds(&mut self, bounds: LedgeBounds) {
        self.bounds = bounds;
        self.clamp_to_bounds();
    }

    /// Read-only view of the active ledge bounds.
    #[must_use]
    pub const fn bounds(&self) -> LedgeBounds {
        self.bounds
    }

    /// Enables or disables the piece (drives the shared 2 s fade envelope).
    pub fn set_active(&mut self, active: bool) {
        self.active = active;
        self.envelope.set_active(active);
    }

    /// Whether the piece is targeted on.
    #[must_use]
    pub const fn is_active(&self) -> bool {
        self.active
    }

    /// Whether the piece is off and completely dark.
    #[must_use]
    pub fn is_dark(&self) -> bool {
        !self.active && self.envelope.is_dark()
    }

    /// Instant blackout bypass: sets `active = false` and zeroes the fade envelope.
    pub fn cut_black(&mut self) {
        self.active = false;
        self.envelope.cut_black();
    }

    /// Advances rolling physics, lean sway, beat nudges, hand braking, and 2 s fade envelope.
    pub fn step(&mut self, dt: f32, drive: BallDrive) {
        let dt = if dt.is_finite() { dt.max(0.0) } else { 0.0 };
        let _ = self.envelope.step(dt, self.active);
        if dt <= 0.0 || self.is_dark() {
            return;
        }
        self.elapsed_secs += dt;
        self.beat_cooldown = (self.beat_cooldown - dt).max(0.0);

        let lean_accel = (self.elapsed_secs * 0.45).sin() * self.settings.lean * 90.0;
        let tilt_accel = if self.settings.tilt_with_controller {
            clamp_finite(drive.controller_tilt_x, -1.0, 1.0) * 180.0
        } else {
            0.0
        };
        self.vel_x += (lean_accel + tilt_accel) * dt;

        let beat = clamp_finite(drive.beat, 0.0, 1.0);
        if beat > 0.65 && self.beat_cooldown <= 0.0 && !drive.hand_blocking {
            let dir = if self.vel_x >= 0.0 { 1.0 } else { -1.0 };
            self.vel_x += dir * (35.0 + 45.0 * beat);
            self.beat_cooldown = BEAT_COOLDOWN_SECS;
        }

        if drive.hand_blocking {
            self.vel_x *= (1.0 - dt * 10.0).clamp(0.0, 1.0);
        } else {
            self.vel_x *= (1.0 - dt * 0.85).clamp(0.0, 1.0);
        }

        let prev_x = self.pos[0];
        self.pos[0] += self.vel_x * dt;
        self.clamp_to_bounds();
        let dx = self.pos[0] - prev_x;
        let r = self.effective_radius().max(1.0);
        self.roll_angle += dx / r;
    }

    fn clamp_to_bounds(&mut self) {
        let r = self.effective_radius();
        let min_x = self.bounds.left_x + r;
        let max_x = (self.bounds.right_x - r).max(min_x);
        if self.pos[0] < min_x {
            self.pos[0] = min_x;
            self.vel_x = self.vel_x.abs() * 0.55;
        } else if self.pos[0] > max_x {
            self.pos[0] = max_x;
            self.vel_x = -self.vel_x.abs() * 0.55;
        }
        self.pos[1] = self.bounds.surface_y - r;
    }

    /// Renders the glass sphere and caustic shadow into `out` with zero heap allocations.
    ///
    /// Samples `room_photo` when non-empty (falling back to a subtle dark studio gradient when
    /// no scan photo is present), enforces exact `[0, 0, 0, 0]` on borders, optional
    /// `clutter_keep`, and optional `people` masks, and caps every RGB channel at
    /// [`MAX_CHANNEL`].
    pub fn render(
        &self,
        out: &mut Rgba,
        room_photo: &Rgba,
        clutter_keep: Option<&[f32]>,
        people: Option<&Gray>,
        intensity: f32,
    ) {
        let (w, h) = (out.width as usize, out.height as usize);
        if out.data.len() != w * h * 4 || w < 3 || h < 3 {
            return;
        }
        out.data.fill(0);
        let env = clamp_finite(self.envelope.level(), 0.0, 1.0);
        if env <= 0.0 || (!self.active && self.envelope.is_dark()) {
            return;
        }
        let strength = (0.35 + 0.65 * clamp_finite(intensity, 0.0, 1.0)) * env;
        let r = self.effective_radius();
        let (cx, cy) = (self.pos[0], self.pos[1]);
        let lamp = normalize_2d(self.settings.lamp_dir);
        let tint = self.settings.glass.multiplier();
        let has_photo = room_photo.width > 0 && room_photo.height > 0 && room_photo.is_consistent();

        self.draw_caustic_shadow(out, r, cx, cy, lamp, strength);
        self.draw_sphere(out, room_photo, has_photo, r, cx, cy, lamp, tint, strength);
        apply_safety_masks(out, clutter_keep, people);
    }

    fn draw_caustic_shadow(
        &self,
        out: &mut Rgba,
        r: f32,
        cx: f32,
        cy: f32,
        lamp: [f32; 2],
        strength: f32,
    ) {
        let (w, h) = (out.width as i32, out.height as i32);
        let sx = cx - lamp[0] * r * 0.25;
        let sy = self.bounds.surface_y + r * 0.06;
        let rx = r * 0.95;
        let ry = (r * 0.22).max(4.0);
        let x0 = ((sx - rx).floor() as i32).max(1);
        let x1 = ((sx + rx).ceil() as i32).min(w - 2);
        let y0 = ((sy - ry).floor() as i32).max(1);
        let y1 = ((sy + ry).ceil() as i32).min(h - 2);
        let tint = self.settings.glass.multiplier();

        for y in y0..=y1 {
            let ny = (y as f32 + 0.5 - sy) / ry;
            for x in x0..=x1 {
                let nx = (x as f32 + 0.5 - sx) / rx;
                let d2 = nx * nx + ny * ny;
                if d2 > 1.0 {
                    continue;
                }
                // Bright caustic focal spot inside the shadow ellipse.
                let spot = (-d2 * 10.0).exp() * 0.72 * strength;
                if spot <= 0.01 {
                    continue;
                }
                let off = (y as usize * out.width as usize + x as usize) * 4;
                let cr = clamp_channel(215.0 * tint[0] * spot);
                let cg = clamp_channel(210.0 * tint[1] * spot);
                let cb = clamp_channel(198.0 * tint[2] * spot);
                out.data[off..off + 4].copy_from_slice(&[cr, cg, cb, 255]);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_sphere(
        &self,
        out: &mut Rgba,
        room_photo: &Rgba,
        has_photo: bool,
        r: f32,
        cx: f32,
        cy: f32,
        lamp: [f32; 2],
        tint: [f32; 3],
        strength: f32,
    ) {
        let (w, h) = (out.width as i32, out.height as i32);
        let x0 = ((cx - r).floor() as i32).max(1);
        let x1 = ((cx + r).ceil() as i32).min(w - 2);
        let y0 = ((cy - r).floor() as i32).max(1);
        let y1 = ((cy + r).ceil() as i32).min(h - 2);

        for y in y0..=y1 {
            let dy_n = (y as f32 + 0.5 - cy) / r;
            for x in x0..=x1 {
                let dx_n = (x as f32 + 0.5 - cx) / r;
                let Some([u, v]) = refract_uv(dx_n, dy_n, self.settings.rim_bend) else {
                    continue;
                };
                let r_norm = dx_n.hypot(dy_n);
                let raw = if has_photo {
                    sample_photo_rgb(room_photo, u, v)
                } else {
                    fallback_room_rgb(u, v)
                };
                let mut rgb = lift_photo_rgb(raw);
                let bubble = bubble_glow(dx_n, dy_n, self.roll_angle);
                let fresnel = r_norm.powi(4) * 0.65;
                let spec_dx = dx_n - lamp[0] * 0.42;
                let spec_dy = dy_n - lamp[1] * 0.42;
                let spec = (-(spec_dx * spec_dx + spec_dy * spec_dy) * 28.0).exp() * 0.85;

                for c in 0..3 {
                    let val = (rgb[c] * tint[c] + fresnel * 0.85 + spec + bubble * 0.65) * strength;
                    rgb[c] = val;
                }
                let off = (y as usize * out.width as usize + x as usize) * 4;
                out.data[off..off + 4].copy_from_slice(&[
                    clamp_channel(rgb[0] * 255.0),
                    clamp_channel(rgb[1] * 255.0),
                    clamp_channel(rgb[2] * 255.0),
                    255,
                ]);
            }
        }
    }
}

/// Maps normalized disc coordinates `(dx_norm, dy_norm)` to inverted room-photo UVs `(u, v)`
/// with stronger refraction toward the rim. Returns `None` outside the unit disc.
#[must_use]
pub fn refract_uv(dx_norm: f32, dy_norm: f32, rim_bend: f32) -> Option<[f32; 2]> {
    if !dx_norm.is_finite() || !dy_norm.is_finite() {
        return None;
    }
    let r2 = dx_norm * dx_norm + dy_norm * dy_norm;
    if r2 > 1.0 {
        return None;
    }
    let bend_k = if rim_bend.is_finite() {
        rim_bend.clamp(0.0, 4.0)
    } else {
        1.65
    };
    let factor = 0.5 * (1.0 + bend_k * r2);
    // Negative sign produces the inverted image of a real solid glass sphere.
    let u = (0.5 - dx_norm * factor).clamp(0.0, 1.0);
    let v = (0.5 - dy_norm * factor).clamp(0.0, 1.0);
    Some([u, v])
}

/// Lifts contrast and colour saturation so a pale/white room still reads clearly inside glass.
#[must_use]
pub fn lift_photo_rgb(rgb: [u8; 3]) -> [f32; 3] {
    let r = f32::from(rgb[0]) / 255.0;
    let g = f32::from(rgb[1]) / 255.0;
    let b = f32::from(rgb[2]) / 255.0;
    let luma = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    let lift = |c: f32| {
        let sat = luma + (c - luma) * 1.45;
        let contrast = 0.5 + (sat - 0.5) * 1.35;
        // Cap pale wall tone softly below peak so highlights reserve headroom.
        contrast.clamp(0.0, 0.88)
    };
    [lift(r), lift(g), lift(b)]
}

fn bubble_glow(dx_n: f32, dy_n: f32, roll_angle: f32) -> f32 {
    let mut glow = 0.0_f32;
    for b in BUBBLES {
        let theta = b.phase + roll_angle;
        let bx = b.radius_orbit * theta.cos();
        let by = b.radius_orbit * theta.sin() * 0.7 + b.z_bias * 0.3;
        let dist = (dx_n - bx).hypot(dy_n - by);
        if dist < b.size_norm {
            let rim = 1.0 - dist / b.size_norm;
            glow = glow.max(rim * 0.7);
        }
    }
    glow
}

fn sample_photo_rgb(photo: &Rgba, u: f32, v: f32) -> [u8; 3] {
    let x = ((u * (photo.width.saturating_sub(1)) as f32).round() as u32).min(photo.width - 1);
    let y = ((v * (photo.height.saturating_sub(1)) as f32).round() as u32).min(photo.height - 1);
    let p = photo.get(x, y);
    [p[0], p[1], p[2]]
}

fn fallback_room_rgb(u: f32, v: f32) -> [u8; 3] {
    let r = (52.0 + 96.0 * (1.0 - v)).round() as u8;
    let g = (66.0 + 82.0 * u).round() as u8;
    let b = (92.0 + 78.0 * v).round() as u8;
    [r, g, b]
}

fn apply_safety_masks(out: &mut Rgba, clutter_keep: Option<&[f32]>, people: Option<&Gray>) {
    let (w, h) = (out.width as usize, out.height as usize);
    let clutter_ok = clutter_keep.filter(|c| c.len() == w * h);
    let people_ok =
        people.filter(|p| p.width == out.width && p.height == out.height && p.is_consistent());

    for y in 0..h {
        for x in 0..w {
            let off = (y * w + x) * 4;
            if x == 0 || y == 0 || x + 1 == w || y + 1 == h {
                out.data[off..off + 4].copy_from_slice(&[0, 0, 0, 0]);
                continue;
            }
            if let Some(mask) = people_ok {
                if mask.data[y * w + x] > 0 {
                    out.data[off..off + 4].copy_from_slice(&[0, 0, 0, 0]);
                    continue;
                }
            }
            if let Some(clutter) = clutter_ok {
                if clutter[y * w + x] <= 0.0 {
                    out.data[off..off + 4].copy_from_slice(&[0, 0, 0, 0]);
                }
            }
        }
    }
}

fn sanitize_settings(s: GlassBallSettings) -> GlassBallSettings {
    GlassBallSettings {
        radius_px: clamp_finite(s.radius_px, MIN_RADIUS_PX, MAX_RADIUS_PX),
        lean: clamp_finite(s.lean, 0.0, 1.0),
        glass: s.glass,
        tilt_with_controller: s.tilt_with_controller,
        rim_bend: clamp_finite(s.rim_bend, 0.0, 4.0),
        lamp_dir: normalize_2d(s.lamp_dir),
    }
}

fn normalize_2d(v: [f32; 2]) -> [f32; 2] {
    let len = v[0].hypot(v[1]);
    if len.is_finite() && len > 1e-6 {
        [v[0] / len, v[1] / len]
    } else {
        [-0.55, -0.65]
    }
}

fn clamp_finite(v: f32, lo: f32, hi: f32) -> f32 {
    if v.is_finite() {
        v.clamp(lo, hi)
    } else {
        lo
    }
}

fn clamp_channel(v: f32) -> u8 {
    if !v.is_finite() {
        return 0;
    }
    (v.round().max(0.0) as u32).min(u32::from(MAX_CHANNEL)) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quadrant_photo(w: u32, h: u32) -> Rgba {
        Rgba::from_fn(w, h, |x, y| {
            let right = x >= w / 2;
            let bottom = y >= h / 2;
            match (right, bottom) {
                (false, false) => [210, 40, 40, 255], // top-left: red
                (true, false) => [40, 200, 60, 255],  // top-right: green
                (false, true) => [40, 80, 210, 255],  // bottom-left: blue
                (true, true) => [210, 190, 40, 255],  // bottom-right: yellow
            }
        })
    }

    #[test]
    fn refraction_inverts_quadrants_and_bends_harder_at_rim() {
        assert_eq!(refract_uv(0.0, 0.0, 1.65), Some([0.5, 0.5]));
        assert!(refract_uv(0.9, 0.9, 1.65).is_none());

        let right_half = refract_uv(0.4, 0.0, 1.65);
        assert!(right_half.is_some_and(|uv| uv[0] < 0.5));
        let top_half = refract_uv(0.0, -0.4, 1.65);
        assert!(top_half.is_some_and(|uv| uv[1] > 0.5));

        let mid = refract_uv(0.3, 0.0, 1.65).map(|uv| (0.5 - uv[0]) / 0.3);
        let rim = refract_uv(0.8, 0.0, 1.65).map(|uv| (0.5 - uv[0]) / 0.8);
        assert!(mid.is_some() && rim.is_some());
        if let (Some(m), Some(r)) = (mid, rim) {
            assert!(r >= m);
        }
    }

    #[test]
    fn known_photo_renders_inverted_inside_the_ball() {
        let (w, h) = (160_u32, 120_u32);
        let photo = quadrant_photo(w, h);
        let bounds = LedgeBounds {
            left_x: 10.0,
            right_x: 150.0,
            surface_y: 100.0,
        };
        let mut ball = GlassBall::new(
            bounds,
            GlassBallSettings {
                radius_px: 45.0,
                lamp_dir: [0.0, -1.0],
                ..GlassBallSettings::default()
            },
        );
        let mut frame = Rgba::new(w, h);
        ball.step(2.0, BallDrive::default());
        ball.render(&mut frame, &photo, None, None, 1.0);

        let [cx, cy] = ball.position();
        // Top-left quadrant of the ball sees bottom-right (yellow: red + green > blue).
        let tl = frame.get((cx - 12.0) as u32, (cy - 12.0) as u32);
        assert!(
            tl[0] > tl[2] && tl[1] > tl[2],
            "expected yellow-ish, got {tl:?}"
        );
        // Bottom-right quadrant of the ball sees top-left (red: red > green && red > blue).
        let br = frame.get((cx + 12.0) as u32, (cy + 12.0) as u32);
        assert!(
            br[0] > br[1] && br[0] > br[2],
            "expected red-ish, got {br:?}"
        );
    }

    #[test]
    fn ball_never_leaves_ledge_bounds_and_turns_when_rolling() {
        let bounds = LedgeBounds {
            left_x: 20.0,
            right_x: 220.0,
            surface_y: 160.0,
        };
        let mut ball = GlassBall::new(bounds, GlassBallSettings::default());
        let r = ball.effective_radius();
        for i in 0..600 {
            let tilt = if (i / 100).is_multiple_of(2) {
                1.0
            } else {
                -1.0
            };
            ball.step(
                0.05,
                BallDrive {
                    controller_tilt_x: tilt,
                    beat: if i.is_multiple_of(3) { 0.9 } else { 0.0 },
                    hand_blocking: false,
                    intensity: 1.0,
                },
            );
            let [x, y] = ball.position();
            assert!(x >= bounds.left_x + r - 1e-4 && x <= bounds.right_x - r + 1e-4);
            assert!((y - (bounds.surface_y - r)).abs() < 1e-4);
        }
        assert!(ball.roll_angle().abs() > 0.1);
    }

    #[test]
    fn hand_blocking_brakes_and_tilt_toggle_ignores_controller() {
        let bounds = LedgeBounds::default_for_frame(320, 240);
        let mut no_tilt = GlassBall::new(
            bounds,
            GlassBallSettings {
                lean: 0.0,
                tilt_with_controller: false,
                ..GlassBallSettings::default()
            },
        );
        no_tilt.step(
            1.0,
            BallDrive {
                controller_tilt_x: 1.0,
                ..BallDrive::default()
            },
        );
        assert!(no_tilt.velocity_x().abs() < 1e-4);

        let mut ball = GlassBall::new(
            bounds,
            GlassBallSettings {
                lean: 0.0,
                ..GlassBallSettings::default()
            },
        );
        ball.step(
            0.5,
            BallDrive {
                controller_tilt_x: 1.0,
                ..BallDrive::default()
            },
        );
        let moving = ball.velocity_x().abs();
        assert!(moving > 10.0);
        ball.step(
            0.5,
            BallDrive {
                hand_blocking: true,
                ..BallDrive::default()
            },
        );
        assert!(ball.velocity_x().abs() < moving * 0.2);
    }

    #[test]
    fn masks_peak_cap_fade_and_cut_black_stay_safe() {
        let (w, h) = (120_u32, 100_u32);
        let white_photo = Rgba::from_fn(w, h, |_, _| [255, 255, 255, 255]);
        let bounds = LedgeBounds::default_for_frame(w, h);
        let mut ball = GlassBall::new(
            bounds,
            GlassBallSettings {
                radius_px: 40.0,
                ..GlassBallSettings::default()
            },
        );
        let [cx, cy] = ball.position();
        let (px, py) = (cx as u32, cy as u32);
        let mut clutter = vec![1.0_f32; (w * h) as usize];
        clutter[(py * w + px) as usize] = 0.0;
        let mut people = Gray::new(w, h);
        people.set(px + 2, py, 255);

        let mut frame = Rgba::new(w, h);
        ball.step(
            2.0,
            BallDrive {
                intensity: 1.0,
                ..BallDrive::default()
            },
        );
        ball.render(&mut frame, &white_photo, Some(&clutter), Some(&people), 1.0);

        assert_eq!(frame.get(px, py), [0, 0, 0, 0]);
        assert_eq!(frame.get(px + 2, py), [0, 0, 0, 0]);
        for p in frame.data.chunks_exact(4) {
            if p[3] > 0 {
                assert!(p[0] <= MAX_CHANNEL && p[1] <= MAX_CHANNEL && p[2] <= MAX_CHANNEL);
                assert!(!(p[0] == 255 && p[1] == 255 && p[2] == 255));
            }
        }

        ball.cut_black();
        assert!(!ball.is_active());
        assert!(ball.is_dark());
        ball.render(&mut frame, &white_photo, None, None, 1.0);
        assert!(frame.data.iter().all(|&b| b == 0));
    }

    #[test]
    fn no_scan_fallback_draws_non_empty_ball_and_tint_shifts_hue() {
        let (w, h) = (120_u32, 100_u32);
        let empty = Rgba::new(0, 0);
        let bounds = LedgeBounds::default_for_frame(w, h);
        let mut amber = GlassBall::new(
            bounds,
            GlassBallSettings {
                radius_px: 40.0,
                glass: GlassTint::Amber,
                ..GlassBallSettings::default()
            },
        );
        let mut frame = Rgba::new(w, h);
        let mut clear = GlassBall::new(
            bounds,
            GlassBallSettings {
                radius_px: 40.0,
                glass: GlassTint::Clear,
                ..GlassBallSettings::default()
            },
        );
        let mut clear_frame = Rgba::new(w, h);
        amber.step(2.0, BallDrive::default());
        clear.step(2.0, BallDrive::default());
        amber.render(&mut frame, &empty, None, None, 1.0);
        clear.render(&mut clear_frame, &empty, None, None, 1.0);
        let [cx, cy] = amber.position();
        let apx = frame.get(cx as u32, cy as u32);
        let cpx = clear_frame.get(cx as u32, cy as u32);
        assert_eq!(apx[3], 255);
        assert!(i32::from(apx[0]) - i32::from(apx[2]) > i32::from(cpx[0]) - i32::from(cpx[2]));
    }
}
