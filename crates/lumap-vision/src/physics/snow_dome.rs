//! Dome over Your Mug: 3D-in-2D glass dome geometry, seasonal particle physics (snow, gold dust,
//! petals, ash), occlusion behind the object, front-crossing highlight, top-edge drift, wall-side
//! wooden foot (keeping shiny tables free of glare), and shake/stir dynamics.

use super::rng::Rng;
use super::STEP;
use crate::image::{Gray, Rgba};
use crate::paint::light;
use lumap_core::geom::Vec2;
use lumap_core::snow_dome::DomeParticleKind;
use std::f64::consts::TAU;

/// Maximum particles simulated inside one dome.
pub const MAX_DOME_FLAKES: usize = 320;
/// Automatic gentle stir interval in seconds (every 3 minutes).
pub const AUTO_STIR_INTERVAL_S: f64 = 180.0;
/// Duration over which a settled flake fades before recycling.
const MELT_FADE: f64 = 3.0;
/// Settled lifetime range in seconds so flakes continuously recycle into gentle snowfall.
const MELT_LIFE: (f64, f64) = (8.0, 28.0);
/// Maximum sub-steps per `step` call.
const MAX_STEPS: u32 = 60;

/// Geometric layout of a glass dome around a mapped object in source-frame pixels.
#[derive(Debug, Clone)]
pub struct DomeGeometry {
    /// Frame width in pixels.
    pub width: u32,
    /// Frame height in pixels.
    pub height: u32,
    /// Object outline polygon in pixels.
    pub outline: Vec<Vec2>,
    /// Dome centre X in pixels.
    pub cx: f64,
    /// Ledge / base Y in pixels (bottom of the dome).
    pub base_y: f64,
    /// Dome horizontal semi-axis in pixels.
    pub rx: f64,
    /// Dome vertical semi-axis in pixels (above `base_y`).
    pub ry: f64,
    /// Object bounding box `[min_x, max_x, min_y, max_y]` in pixels.
    pub obj_bounds: [f64; 4],
    /// Top surface Y of the object (or optional scan ledges) per integer X column.
    top_y: Vec<Option<f64>>,
    /// `1` where pixel `(x, y)` lies inside the object polygon.
    object_mask: Vec<u8>,
}

impl DomeGeometry {
    /// Builds dome geometry in `width x height` pixels around `outline_norm` (normalised `[0, 1]^2`),
    /// scaled by `dome_scale` (`1.2..=2.5`), with optional named `pins` (`"rim"`, `"top"`, `"foot"`,
    /// `"ledge"`, `"center"`) in normalised `[0, 1]^2` and optional scan edges (`scan_edges`).
    #[must_use]
    pub fn build(
        width: u32,
        height: u32,
        outline_norm: &[[f32; 2]],
        dome_scale: f32,
        pins: &[(&str, [f32; 2])],
        scan_edges: Option<&Gray>,
    ) -> Self {
        let w = width.max(16);
        let h = height.max(16);
        let scale = f64::from(if dome_scale.is_finite() {
            dome_scale.clamp(1.2, 2.5)
        } else {
            1.6
        });
        let fw = f64::from(w);
        let fh = f64::from(h);
        let outline: Vec<Vec2> = if outline_norm.len() >= 3 {
            outline_norm
                .iter()
                .map(|p| Vec2::new(f64::from(p[0]) * fw, f64::from(p[1]) * fh))
                .collect()
        } else {
            // Fallback centred mug-sized rectangle when no outline points are given.
            vec![
                Vec2::new(fw * 0.42, fh * 0.55),
                Vec2::new(fw * 0.58, fh * 0.55),
                Vec2::new(fw * 0.58, fh * 0.80),
                Vec2::new(fw * 0.42, fh * 0.80),
            ]
        };

        let (mut min_x, mut max_x, mut min_y, mut max_y) = (
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
        );
        for p in &outline {
            min_x = min_x.min(p.x);
            max_x = max_x.max(p.x);
            min_y = min_y.min(p.y);
            max_y = max_y.max(p.y);
        }
        for &(name, pt) in pins {
            let px = f64::from(pt[0]) * fw;
            let py = f64::from(pt[1]) * fh;
            match name.trim().to_ascii_lowercase().as_str() {
                "rim" | "top" => min_y = min_y.min(py),
                "foot" | "ledge" | "base" => max_y = max_y.max(py),
                _ => {}
            }
            let _ = px;
        }
        let obj_w = (max_x - min_x).max(12.0);
        let obj_h = (max_y - min_y).max(12.0);
        let mut cx = 0.5 * (min_x + max_x);
        if let Some((_, pt)) = pins
            .iter()
            .find(|(n, _)| n.trim().eq_ignore_ascii_case("center"))
        {
            cx = f64::from(pt[0]) * fw;
        }
        let base_y = max_y.clamp(24.0, fh - 2.0);
        let rx = (0.5 * obj_w * scale).max(14.0);
        // Ensure the elliptical arch clears the object's upper corners even at scale 1.2.
        let inv_s = 1.0 / scale;
        let corner_clearance = 1.0 / (1.0 - inv_s * inv_s).max(0.12).sqrt();
        let ry = (obj_h * (corner_clearance * 1.22).max(1.25 + 0.35 * scale)).max(obj_h + 14.0);

        let object_mask = build_object_mask(w, h, &outline, [min_x, max_x, min_y, max_y]);
        let top_y = build_top_y(w, h, &outline, cx, base_y, rx, ry, scan_edges);

        Self {
            width: w,
            height: h,
            outline,
            cx,
            base_y,
            rx,
            ry,
            obj_bounds: [min_x, max_x, min_y, max_y],
            top_y,
            object_mask,
        }
    }

    /// True if pixel `(x, y)` lies strictly inside the mapped object polygon.
    #[must_use]
    pub fn is_object(&self, x: f64, y: f64) -> bool {
        let ix = x.floor() as i64;
        let iy = y.floor() as i64;
        if ix < 0 || iy < 0 || ix >= i64::from(self.width) || iy >= i64::from(self.height) {
            return false;
        }
        self.object_mask[iy as usize * self.width as usize + ix as usize] != 0
    }

    /// Normalized squared elliptical distance inside the dome (`<= 1.0` means inside), for `y <= base_y`.
    #[must_use]
    pub fn dome_r2(&self, x: f64, y: f64) -> f64 {
        let dx = (x - self.cx) / self.rx;
        let dy = (self.base_y - y) / self.ry;
        dx * dx + dy * dy
    }

    /// True if `(x, y)` is inside the dome boundary (`y <= base_y` and `dome_r2 <= 1.0`).
    #[must_use]
    pub fn contains(&self, x: f64, y: f64) -> bool {
        y <= self.base_y + 1e-6
            && y >= self.base_y - self.ry - 1e-6
            && self.dome_r2(x, y) <= 1.0 + 1e-6
    }

    /// Object's real top edge Y at pixel coordinate `x`, if any.
    #[must_use]
    pub fn top_y_at(&self, x: f64) -> Option<f64> {
        let idx = (x.floor() as i64).clamp(0, self.top_y.len() as i64 - 1) as usize;
        self.top_y[idx]
    }
}

/// One particle inside the snow dome.
#[derive(Debug, Clone, Copy)]
pub struct DomeFlake {
    /// Pixel X coordinate.
    pub x: f64,
    /// Pixel Y coordinate.
    pub y: f64,
    /// Normalised depth in `[-1.0, 1.0]` (`< 0` behind object, `>= 0` in front).
    pub z: f64,
    /// Horizontal velocity in pixels/s.
    pub vx: f64,
    /// Vertical velocity in pixels/s.
    pub vy: f64,
    /// Depth velocity in normalised units/s.
    pub vz: f64,
    /// Radius multiplier (`0.6..=1.5`).
    pub size: f64,
    /// Random phase offset.
    pub phase: f64,
    /// Spin rate for petals.
    pub spin: f64,
    /// True while resting on the object's top edge or on the base ledge.
    pub settled: bool,
    /// True when resting specifically on the object's top edge.
    pub settled_on_object: bool,
    /// Remaining seconds before melting/recycling while settled.
    pub life: f64,
    /// Occasional warm ember tint in Ash mode.
    pub ember: bool,
}

/// Complete simulation state for one Dome over Your Mug.
#[derive(Debug, Clone)]
pub struct SnowDomeSim {
    geom: DomeGeometry,
    flakes: Vec<DomeFlake>,
    rng: Rng,
    time: f64,
    pending: f64,
    swirl_energy: f64,
    auto_stir_timer: f64,
    kind: DomeParticleKind,
    matte_surface: bool,
}

impl SnowDomeSim {
    /// Creates a new dome simulation around `geom`.
    #[must_use]
    pub fn new(geom: DomeGeometry, kind: DomeParticleKind, matte_surface: bool, seed: u64) -> Self {
        let mut sim = Self {
            geom,
            flakes: Vec::with_capacity(MAX_DOME_FLAKES),
            rng: Rng::new(seed),
            time: 0.0,
            pending: 0.0,
            swirl_energy: 0.25,
            auto_stir_timer: 0.0,
            kind,
            matte_surface,
        };
        sim.populate_initial();
        sim
    }

    fn populate_initial(&mut self) {
        for i in 0..MAX_DOME_FLAKES {
            let mut f = self.spawn_flake(true);
            // Distribute initial particles gently across height so the dome looks alive at t=0.
            let frac = (i as f64 + 0.5) / MAX_DOME_FLAKES as f64;
            let dx = self.rng.range(-0.85, 0.85);
            let max_dy = (0.94 - dx * dx).max(0.04).sqrt();
            let dy = 0.06 + frac * (max_dy - 0.06);
            f.x = self.geom.cx + dx * self.geom.rx;
            f.y = self.geom.base_y - dy * self.geom.ry;
            let max_z = (0.94 - dx * dx - dy * dy).max(0.0).sqrt();
            f.z = self.rng.range(-max_z, max_z);
            self.clamp_inside(&mut f);
            self.flakes.push(f);
        }
    }

    fn spawn_flake(&mut self, random_vy: bool) -> DomeFlake {
        let dx = self.rng.range(-0.78, 0.78);
        let max_dy = (0.94 - dx * dx).max(0.1).sqrt();
        let dy = self.rng.range((max_dy * 0.62).min(max_dy), max_dy * 0.95);
        let max_z = (0.95 - dx * dx - dy * dy).max(0.0).sqrt();
        let u = self.rng.unit();
        let size = 0.6 + 0.9 * u * u;
        let base_fall = match self.kind {
            DomeParticleKind::Snow => 0.22,
            DomeParticleKind::Gold => 0.16,
            DomeParticleKind::Petals => 0.14,
            DomeParticleKind::Ash => 0.12,
        };
        let mut f = DomeFlake {
            x: self.geom.cx + dx * self.geom.rx,
            y: self.geom.base_y - dy * self.geom.ry,
            z: self.rng.range(-max_z, max_z),
            vx: 0.0,
            vy: if random_vy {
                self.geom.ry * base_fall * self.rng.range(0.4, 1.0)
            } else {
                self.geom.ry * base_fall * 0.5
            },
            vz: 0.0,
            size,
            phase: self.rng.range(0.0, TAU),
            spin: self.rng.range(-2.6, 2.6),
            settled: false,
            settled_on_object: false,
            life: self.rng.range(MELT_LIFE.0, MELT_LIFE.1),
            ember: self.rng.unit() < 0.15,
        };
        self.clamp_inside(&mut f);
        f
    }

    /// Updates geometry when the surface outline, dome scale, or scan changes, clamping existing
    /// particles cleanly inside the new bounds.
    pub fn set_geometry(&mut self, geom: DomeGeometry) {
        self.geom = geom;
        let mut flakes = std::mem::take(&mut self.flakes);
        for f in &mut flakes {
            self.clamp_inside(f);
            if f.settled_on_object {
                if let Some(ty) = self.geom.top_y_at(f.x) {
                    f.y = ty - 0.5;
                } else {
                    f.settled = false;
                    f.settled_on_object = false;
                }
            } else if f.settled {
                f.y = self.geom.base_y - 1.0;
            }
        }
        self.flakes = flakes;
    }

    /// Updates the resolved seasonal particle kind and matte-surface flag.
    pub fn set_appearance(&mut self, kind: DomeParticleKind, matte_surface: bool) {
        self.kind = kind;
        self.matte_surface = matte_surface;
    }

    /// Violently throws all settled and falling particles back into 3D swirl (from a controller
    /// shake, UI button, rule action, or strong hand pass).
    pub fn shake(&mut self) {
        self.swirl_energy = 1.0;
        self.auto_stir_timer = 0.0;
        let ry = self.geom.ry;
        let rx = self.geom.rx;
        for f in &mut self.flakes {
            let was_settled = f.settled;
            f.settled = false;
            f.settled_on_object = false;
            if was_settled {
                f.y -= self.rng.range(1.5, (ry * 0.14).max(3.0));
            }
            let dx = ((f.x - self.geom.cx) / rx).clamp(-1.0, 1.0);
            let swirl_angle = self.rng.range(0.0, TAU);
            let swirl_speed = self.rng.range(0.9, 1.9);
            // Wide upward burst + 3D vortex swirl so settled bands break into a cloud immediately.
            f.vy = -ry * self.rng.range(0.85, 3.6);
            f.vx = (-f.z * rx * 1.6 - dx * rx * 0.55) * swirl_speed + swirl_angle.cos() * rx * 0.55;
            f.vz = dx * 1.5 * swirl_speed + swirl_angle.sin() * 0.6;
            f.life = self.rng.range(MELT_LIFE.0, MELT_LIFE.1);
        }
        let mut flakes = std::mem::take(&mut self.flakes);
        for f in &mut flakes {
            self.clamp_inside(f);
        }
        self.flakes = flakes;
    }

    /// Gently stirs particles (triggered on musical bars or periodic 3-minute auto-stir).
    pub fn soft_stir(&mut self, strength: f64) {
        let s = if strength.is_finite() {
            strength.clamp(0.1, 1.0)
        } else {
            0.5
        };
        self.swirl_energy = self.swirl_energy.max(0.42 * s);
        let ry = self.geom.ry;
        let rx = self.geom.rx;
        for f in &mut self.flakes {
            if f.settled && self.rng.unit() > 0.55 * s {
                continue;
            }
            if f.settled {
                f.settled = false;
                f.settled_on_object = false;
                f.y -= 1.5;
            }
            f.vy = f.vy.min(0.0) - ry * self.rng.range(0.45, 0.95) * s;
            f.vx += -f.z * rx * 0.7 * s + self.rng.range(-0.25, 0.25) * rx * s;
            f.vz += ((f.x - self.geom.cx) / rx) * 0.65 * s;
        }
    }

    /// Reacts to a hand or shadow crossing pixel `(px, py)` inside the dome. Returns `true` if
    /// the point was inside the dome and imparted a stir/shake.
    pub fn disturb_at(&mut self, px: f64, py: f64, impulse: f64) -> bool {
        if py > self.geom.base_y + 4.0 {
            return false;
        }
        let dx = (px - self.geom.cx) / self.geom.rx;
        let dy = ((self.geom.base_y - py) / self.geom.ry).max(0.0);
        if dx * dx + dy * dy > 1.15 {
            return false;
        }
        if impulse >= 0.6 {
            self.shake();
        } else {
            self.soft_stir(impulse.max(0.45));
        }
        true
    }

    /// Advances the simulation by `dt` seconds in fixed sub-steps.
    pub fn step(&mut self, dt: f64) {
        if !dt.is_finite() || dt <= 0.0 {
            return;
        }
        self.pending += dt;
        let mut steps = 0;
        while self.pending >= STEP - 1e-9 && steps < MAX_STEPS {
            self.pending -= STEP;
            self.step_one();
            self.time += STEP;
            steps += 1;
        }
        self.pending = self.pending.clamp(0.0, STEP);
    }

    fn step_one(&mut self) {
        self.auto_stir_timer += STEP;
        if self.auto_stir_timer >= AUTO_STIR_INTERVAL_S {
            self.auto_stir_timer = 0.0;
            self.soft_stir(0.65);
        }
        self.swirl_energy = (self.swirl_energy - STEP * 0.34).max(0.0);

        let n = self.flakes.len();
        for idx in 0..n {
            let mut f = self.flakes[idx];
            if f.settled {
                if !self.step_settled_flake(&mut f) {
                    self.flakes[idx] = self.spawn_flake(false);
                    continue;
                }
            } else {
                self.step_falling_flake(&mut f);
            }
            self.clamp_inside(&mut f);
            self.flakes[idx] = f;
        }
    }

    fn step_settled_flake(&mut self, f: &mut DomeFlake) -> bool {
        f.life -= STEP;
        if f.life <= 0.0 {
            return false;
        }
        if f.settled_on_object {
            let y_left = self.geom.top_y_at(f.x - 2.0);
            let y_right = self.geom.top_y_at(f.x + 2.0);
            if let (Some(yl), Some(yr)) = (y_left, y_right) {
                let slope = (yr - yl) / 4.0;
                if slope.abs() > 0.06 {
                    f.x += slope.clamp(-1.5, 1.5) * 6.0 * STEP;
                }
            }
            if let Some(ty) = self.geom.top_y_at(f.x) {
                f.y = ty - 0.5;
            } else {
                f.settled = false;
                f.settled_on_object = false;
                f.vy = self.geom.ry * 0.08;
            }
        } else {
            f.y = self.geom.base_y - 1.0;
        }
        true
    }

    fn step_falling_flake(&mut self, f: &mut DomeFlake) {
        let (gravity, max_fall, sway_amp) = match self.kind {
            DomeParticleKind::Snow => (
                self.geom.ry * 0.42,
                self.geom.ry * 0.26,
                self.geom.rx * 0.12,
            ),
            DomeParticleKind::Gold => (
                self.geom.ry * 0.34,
                self.geom.ry * 0.20,
                self.geom.rx * 0.10,
            ),
            DomeParticleKind::Petals => (
                self.geom.ry * 0.28,
                self.geom.ry * 0.17,
                self.geom.rx * 0.26,
            ),
            DomeParticleKind::Ash => (
                self.geom.ry * 0.24,
                self.geom.ry * 0.15,
                self.geom.rx * 0.18,
            ),
        };
        let prev_y = f.y;
        let dx = (f.x - self.geom.cx) / self.geom.rx;
        let sway = sway_amp * (f.phase + self.time * 1.6).sin();
        let swirl_vx = -f.z * self.geom.rx * 1.8 * self.swirl_energy;
        let swirl_vz = dx * 1.8 * self.swirl_energy;
        let updraft = if self.swirl_energy > 0.05 {
            -self.geom.ry * 0.55 * self.swirl_energy * (1.0 - dx.abs()).max(0.0)
        } else {
            0.0
        };
        let drag = (-1.8 * STEP).exp();
        f.vx = f.vx * drag + (sway + swirl_vx) * (1.0 - drag);
        f.vz = f.vz * drag + swirl_vz * (1.0 - drag);
        f.vy = (f.vy + (gravity + updraft) * STEP).min(max_fall);
        if self.swirl_energy > 0.2 {
            f.vy *= (-1.1 * STEP).exp();
        }
        f.x += f.vx * STEP;
        f.y += f.vy * STEP;
        f.z += f.vz * STEP;

        if f.vy > 0.0 && f.z.abs() <= 0.72 {
            if let Some(ty) = self.geom.top_y_at(f.x) {
                if prev_y <= ty + 2.5 && f.y >= ty - 0.5 && f.y < self.geom.base_y - 2.0 {
                    f.y = ty - 0.5;
                    f.vx = 0.0;
                    f.vy = 0.0;
                    f.vz = 0.0;
                    f.settled = true;
                    f.settled_on_object = true;
                    f.life = self.rng.range(MELT_LIFE.0, MELT_LIFE.1);
                    return;
                }
            }
        }
        if f.y >= self.geom.base_y - 1.2 && f.vy >= 0.0 {
            f.y = self.geom.base_y - 1.0;
            f.vx = 0.0;
            f.vy = 0.0;
            f.vz = 0.0;
            f.settled = true;
            f.settled_on_object = false;
            f.life = self.rng.range(MELT_LIFE.0, MELT_LIFE.1);
        }
    }

    /// Ensures particle `f` stays strictly inside the dome ellipse (`r2 <= 1.0`, `y <= base_y`).
    fn clamp_inside(&self, f: &mut DomeFlake) {
        if f.y > self.geom.base_y {
            f.y = self.geom.base_y;
            if f.vy > 0.0 {
                f.vy = 0.0;
            }
        }
        let mut dx = (f.x - self.geom.cx) / self.geom.rx;
        let mut dy = ((self.geom.base_y - f.y) / self.geom.ry).max(0.0);
        let r2 = dx * dx + dy * dy;
        if r2 > 0.985 {
            let s = (0.982 / r2).sqrt();
            dx *= s;
            dy *= s;
            f.x = self.geom.cx + dx * self.geom.rx;
            f.y = self.geom.base_y - dy * self.geom.ry;
            // Project velocity tangent to inner glass wall so particles glide smoothly inside.
            let nx = dx / self.geom.rx;
            let ny = -dy / self.geom.ry;
            let nlen2 = nx * nx + ny * ny;
            if nlen2 > 1e-12 {
                let vn = (f.vx * nx + f.vy * ny) / nlen2;
                if vn > 0.0 {
                    f.vx -= 1.2 * vn * nx;
                    f.vy -= 1.2 * vn * ny;
                }
            }
        }
        let max_z = (0.99 - (dx * dx + dy * dy)).max(0.0).sqrt();
        if f.z.abs() > max_z {
            f.z = f.z.clamp(-max_z, max_z);
            f.vz = -f.vz * 0.5;
        }
    }

    /// Every particle currently in the dome.
    #[must_use]
    pub fn flakes(&self) -> &[DomeFlake] {
        &self.flakes
    }

    /// The dome's geometry.
    #[must_use]
    pub fn geometry(&self) -> &DomeGeometry {
        &self.geom
    }

    /// Current resolved particle kind.
    #[must_use]
    pub fn kind(&self) -> DomeParticleKind {
        self.kind
    }

    /// Current swirl energy (`0.0..=1.0`).
    #[must_use]
    pub fn swirl_energy(&self) -> f64 {
        self.swirl_energy
    }

    /// Renders the glass dome (thin bright rim, two long soft drifting reflections, warm wooden
    /// foot on the wall side only unless matte) and all visible particles (back flakes occluded by
    /// the object, front flakes lighting up as they cross it).
    pub fn render(&self, out: &mut Rgba, tint: [f32; 4]) {
        light::begin(out, self.geom.width, self.geom.height);
        let (tint_rgb, tint_alpha) = light::split(tint);
        if tint_alpha > 0.0 {
            self.render_glass_and_foot(out, tint_alpha);
            self.render_particles(out, tint_rgb, tint_alpha);
        }
        light::finish(out);
    }

    fn render_glass_and_foot(&self, out: &mut Rgba, alpha: f32) {
        let g = &self.geom;
        let scale = (f64::from(g.width.min(g.height)) / 360.0).max(0.6);
        let foot_h = (6.5 * scale).clamp(4.0, 12.0);
        let rim_px = (1.6 * scale).clamp(1.2, 2.4);
        let drift_a = 0.09 * (self.time * 0.34).sin();
        let drift_b = 0.07 * (self.time * 0.27 + 1.4).cos();

        let x0 = ((g.cx - g.rx * 1.08).floor() as i64).max(0);
        let x1 = ((g.cx + g.rx * 1.08).ceil() as i64).min(i64::from(g.width) - 1);
        let y0 = ((g.base_y - g.ry - 6.0).floor() as i64).max(0);
        let max_y_foot = if self.matte_surface {
            g.base_y + foot_h * 0.6
        } else {
            g.base_y
        };
        let y1 = (max_y_foot.ceil() as i64).min(i64::from(g.height) - 1);

        let wood_base = [0.76, 0.44, 0.20];
        let wood_hi = [0.94, 0.66, 0.36];
        let glass_rim = [0.84, 0.94, 1.0];
        let refl_col = [0.92, 0.97, 1.0];

        for py in y0..=y1 {
            let fy = py as f64 + 0.5;
            for px in x0..=x1 {
                let fx = px as f64 + 0.5;
                // Glass dome and foot are on the wall behind the object: occluded by it.
                if g.is_object(fx, fy) {
                    continue;
                }
                // Wall-side-only foot when surface is not known to be matte.
                if !self.matte_surface && fy > g.base_y {
                    continue;
                }

                // Warm wooden foot where dome meets the ledge.
                let foot_top = g.base_y - foot_h * if self.matte_surface { 0.65 } else { 1.0 };
                if fy >= foot_top && fy <= max_y_foot {
                    let half_w = g.rx * 1.04;
                    let nx = ((fx - g.cx) / half_w).abs();
                    if nx <= 1.0 {
                        let edge_x = light::smoothstep(1.0, 0.88, nx);
                        let ny = (fy - foot_top) / (max_y_foot - foot_top).max(1.0);
                        let edge_y = (1.0 - (2.0 * ny - 1.0).powi(2)).max(0.0).sqrt();
                        let grain = 0.5 + 0.5 * ((fx * 0.14 + (ny * 3.0).sin()).sin());
                        let col = [
                            wood_base[0] * (1.0 - 0.35 * grain as f32)
                                + wood_hi[0] * 0.35 * grain as f32,
                            wood_base[1] * (1.0 - 0.35 * grain as f32)
                                + wood_hi[1] * 0.35 * grain as f32,
                            wood_base[2] * (1.0 - 0.35 * grain as f32)
                                + wood_hi[2] * 0.35 * grain as f32,
                        ];
                        let a = (0.72 * edge_x * edge_y) as f32 * alpha;
                        if a > 0.01 {
                            light::blend(out, px, py, light::tint(col, a, 0.08));
                        }
                    }
                }

                if fy > g.base_y {
                    continue;
                }

                let dx = (fx - g.cx) / g.rx;
                let dy = (g.base_y - fy) / g.ry;
                let r = (dx * dx + dy * dy).sqrt();
                if r > 1.06 {
                    continue;
                }

                // Approximate pixel distance to the dome ellipse boundary for a thin crisp rim.
                let grad_x = dx / g.rx;
                let grad_y = dy / g.ry;
                let grad_len = (grad_x * grad_x + grad_y * grad_y).sqrt().max(1e-6);
                let dist_px = (r - 1.0).abs() * 0.5 / grad_len;

                if dist_px <= rim_px * 1.8 {
                    let core = (-((dist_px / (rim_px * 0.55)).powi(2))).exp() as f32;
                    let rim_a = core * 0.72 * alpha;
                    if rim_a > 0.01 {
                        light::blend(out, px, py, light::tint(glass_rim, rim_a, 0.35));
                    }
                }

                // Two long soft drifting highlights/reflections inside the glass.
                if r <= 0.99 {
                    let ang = dy.atan2(dx); // 0..PI along upper arch
                    let r_band = (-((r - 0.86) / 0.048).powi(2)).exp();
                    let arc1 = (-((ang - (2.15 + drift_a)) / 0.36).powi(2)).exp();
                    let arc2 = (-((ang - (0.78 + drift_b)) / 0.28).powi(2)).exp();
                    let refl = r_band * (0.34 * arc1 + 0.22 * arc2);
                    // Very subtle Fresnel tint only near the outer rim, keeping interior dark.
                    let fresnel = r.powi(6) * 0.06;
                    let a = (refl + fresnel) as f32 * alpha;
                    if a > 0.008 {
                        light::blend(out, px, py, light::tint(refl_col, a, 0.22));
                    }
                }
            }
        }
    }

    fn render_particles(&self, out: &mut Rgba, tint_rgb: [f32; 3], tint_alpha: f32) {
        let base_r = (f64::from(self.geom.width.min(self.geom.height)) / 240.0).clamp(1.0, 2.8);
        let mul = |a: [f32; 3], b: [f32; 3]| [a[0] * b[0], a[1] * b[1], a[2] * b[2]];

        for f in &self.flakes {
            let over_obj = self.geom.is_object(f.x, f.y);
            // Flakes behind the object (`z < 0`) are hidden by it, unless settled on its rim.
            if over_obj && f.z < 0.0 && !f.settled_on_object {
                continue;
            }
            let r = base_r * f.size * (0.85 + 0.22 * (f.z + 1.0) * 0.5);
            let melt = if f.settled {
                (f.life / MELT_FADE).min(1.0)
            } else {
                1.0
            };
            let twinkle = match self.kind {
                DomeParticleKind::Gold => {
                    0.65 + 0.35 * (self.time * 5.2 + f.phase * 4.0).sin().abs()
                }
                _ => 0.82 + 0.18 * (self.time * 2.3 + f.phase * 3.0).sin(),
            };
            // Flakes in front (`z >= 0`) light up brightly as they cross the object!
            let crossing_boost = if over_obj && f.z >= 0.0 && !f.settled_on_object {
                1.65
            } else if f.settled_on_object {
                1.25
            } else {
                1.0
            };
            let alpha = (tint_alpha * (melt * twinkle) as f32 * crossing_boost).min(1.0);
            let base_rgb = match self.kind {
                DomeParticleKind::Snow => [0.92, 0.97, 1.0],
                DomeParticleKind::Gold => [1.0, 0.80, 0.28],
                DomeParticleKind::Petals => [1.0, 0.70, 0.80],
                DomeParticleKind::Ash => {
                    if f.ember {
                        [1.0, 0.46, 0.18]
                    } else {
                        [0.74, 0.72, 0.70]
                    }
                }
            };
            let rgb = mul(base_rgb, tint_rgb);
            let white_core = if crossing_boost > 1.3 { 0.65 } else { 0.30 };
            let at = Vec2::new(f.x, f.y);

            if self.kind == DomeParticleKind::Petals {
                let ang = f.phase + self.time * f.spin;
                let (ca, sa) = (ang.cos(), ang.sin());
                light::radial(out, at, r * 2.4, |_, p| {
                    let dx = p.x - at.x;
                    let dy = p.y - at.y;
                    let u = (dx * ca + dy * sa) / (r * 1.35);
                    let v = (-dx * sa + dy * ca) / (r * 0.62);
                    let ed = (u * u + v * v).sqrt();
                    let core = light::disc(ed * r, r);
                    let halo = light::glow(ed * r, r * 1.3) * 0.35;
                    light::tint(rgb, core.max(halo) * alpha, core * white_core)
                });
            } else {
                light::radial(out, at, r * 2.2, |d, _| {
                    let core = light::disc(d, r);
                    let halo = light::glow(d, r * 1.4) * 0.45;
                    light::tint(rgb, core.max(halo) * alpha, core * white_core)
                });
            }
        }
    }
}

fn build_object_mask(w: u32, h: u32, outline: &[Vec2], bounds: [f64; 4]) -> Vec<u8> {
    let mut object_mask = vec![0u8; w as usize * h as usize];
    let x0 = (bounds[0].floor() as i64).clamp(0, i64::from(w) - 1) as u32;
    let x1 = (bounds[1].ceil() as i64).clamp(0, i64::from(w) - 1) as u32;
    let y0 = (bounds[2].floor() as i64).clamp(0, i64::from(h) - 1) as u32;
    let y1 = (bounds[3].ceil() as i64).clamp(0, i64::from(h) - 1) as u32;
    for y in y0..=y1 {
        for x in x0..=x1 {
            let pt = Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5);
            if point_in_poly(pt, outline) {
                object_mask[y as usize * w as usize + x as usize] = 1;
            }
        }
    }
    object_mask
}

#[allow(clippy::too_many_arguments)]
fn build_top_y(
    w: u32,
    h: u32,
    outline: &[Vec2],
    cx: f64,
    base_y: f64,
    rx: f64,
    ry: f64,
    scan_edges: Option<&Gray>,
) -> Vec<Option<f64>> {
    let (fw, fh) = (f64::from(w), f64::from(h));
    let mut top_y = vec![None; w as usize];
    for (col, slot) in top_y.iter_mut().enumerate() {
        let x = col as f64 + 0.5;
        if let Some(ty) = poly_top_y(outline, x) {
            *slot = Some(ty);
        } else if let Some(edges) = scan_edges {
            let dx = (x - cx) / rx;
            if dx.abs() < 0.92 {
                let arch_y = base_y - ry * (1.0 - dx * dx).max(0.0).sqrt();
                let sy0 = (arch_y.ceil() as i64).clamp(0, i64::from(h) - 1) as u32;
                let sy1 = (base_y.floor() as i64).clamp(0, i64::from(h) - 1) as u32;
                let sx = ((x / fw) * f64::from(edges.width))
                    .floor()
                    .clamp(0.0, f64::from(edges.width.saturating_sub(1)))
                    as u32;
                for py in sy0..sy1 {
                    let ey = ((f64::from(py) / fh) * f64::from(edges.height))
                        .floor()
                        .clamp(0.0, f64::from(edges.height.saturating_sub(1)))
                        as u32;
                    if edges.get(sx, ey) >= 160 {
                        *slot = Some(f64::from(py));
                        break;
                    }
                }
            }
        }
    }
    top_y
}

fn point_in_poly(p: Vec2, poly: &[Vec2]) -> bool {
    if poly.len() < 3 {
        return false;
    }
    let mut inside = false;
    let mut j = poly.len() - 1;
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[j]);
        if ((a.y > p.y) != (b.y > p.y))
            && (p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y + 1e-12) + a.x)
        {
            inside = !inside;
        }
        j = i;
    }
    inside
}

fn poly_top_y(poly: &[Vec2], x: f64) -> Option<f64> {
    if poly.len() < 3 {
        return None;
    }
    let mut best: Option<f64> = None;
    for i in 0..poly.len() {
        let a = poly[i];
        let b = poly[(i + 1) % poly.len()];
        let (x0, x1) = if a.x <= b.x { (a.x, b.x) } else { (b.x, a.x) };
        if x < x0 - 1e-6 || x > x1 + 1e-6 || (b.x - a.x).abs() < 1e-9 {
            continue;
        }
        let t = ((x - a.x) / (b.x - a.x)).clamp(0.0, 1.0);
        let y = a.y + t * (b.y - a.y);
        best = Some(best.map_or(y, |cur| cur.min(y)));
    }
    best
}

#[cfg(test)]
#[path = "snow_dome_tests.rs"]
mod tests;
