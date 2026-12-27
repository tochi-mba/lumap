//! Fixed-size deterministic pool of rising glass bubbles and water-surface pop rings.
//!
//! Bubbles spawn from real sure ledges (or the bottom edge when no scan is present), curve
//! smoothly around real scan edges, gather briefly beneath shelves before slipping out, and pop
//! into a thin expanding ring when crossing the meniscus. All glass shading is drawn natively
//! with zero reuse of shared bloom, afterglow, or other effects' textures.

use super::water::meniscus_y;
use crate::room_fields::RoomFields;

/// Fixed capacity for glass bubbles (zero runtime allocations).
pub(super) const MAX_BUBBLES: usize = 68;
/// Fixed capacity for expanding water-line pop rings.
const MAX_RINGS: usize = 16;

#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Bubble {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub radius: f32,
    pub phase: f32,
    pub hue_shift: f32,
    pub alive: bool,
}

#[derive(Debug, Clone, Copy, Default)]
struct PopRing {
    x: f32,
    y: f32,
    radius: f32,
    life: f32,
}

/// Deterministic splitmix64 generator private to Glass Lagoon.
#[derive(Debug, Clone)]
pub(super) struct Rng(u64);

impl Rng {
    pub(super) fn new(seed: u64) -> Self {
        Self(seed ^ 0x6a09_e667_f3bc_c908)
    }

    pub(super) fn next_u32(&mut self) -> u32 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        (z ^ (z >> 31)) as u32
    }

    pub(super) fn f32(&mut self) -> f32 {
        (self.next_u32() >> 8) as f32 / 16_777_216.0
    }
}

/// Fixed-size bubble and ring simulation.
#[derive(Debug, Clone)]
pub(super) struct BubbleField {
    bubbles: Vec<Bubble>,
    rings: Vec<PopRing>,
    spawn_accum: f32,
}

impl BubbleField {
    pub(super) fn new() -> Self {
        Self {
            bubbles: vec![Bubble::default(); MAX_BUBBLES],
            rings: vec![PopRing::default(); MAX_RINGS],
            spawn_accum: 0.0,
        }
    }

    pub(super) fn alive_count(&self) -> usize {
        self.bubbles.iter().filter(|b| b.alive).count()
    }

    /// Spawns a calm initial distribution so the wall feels alive right away.
    pub(super) fn seed_initial(&mut self, fields: &RoomFields, rng: &mut Rng, w: f32, h: f32) {
        for i in 0..18 {
            self.spawn_one(fields, rng, w, h, true, i);
        }
    }

    /// Releases a gentle shoal from every sure ledge (or along the floor) on a big moment.
    pub(super) fn release_shoal(&mut self, fields: &RoomFields, rng: &mut Rng, w: f32, h: f32) {
        for i in 0..12 {
            self.spawn_one(fields, rng, w, h, false, i);
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn step(
        &mut self,
        fields: &RoomFields,
        rng: &mut Rng,
        w: f32,
        h: f32,
        water_y: f32,
        time: f32,
        dt: f32,
        intensity: f32,
    ) {
        let rate = 2.8 + 4.5 * intensity.clamp(0.0, 1.0);
        self.spawn_accum += dt * rate;
        while self.spawn_accum >= 1.0 {
            self.spawn_accum -= 1.0;
            let pick = rng.next_u32() as usize;
            self.spawn_one(fields, rng, w, h, false, pick);
        }

        let mut popped = [(0.0f32, 0.0f32, 0.0f32); MAX_RINGS];
        let mut popped_n = 0usize;
        for b in &mut self.bubbles {
            if !b.alive {
                continue;
            }
            let prev_y = b.y;
            let wobble = (time * 1.4 + b.phase).sin() * 9.0;
            let mut ax = wobble;
            let mut ay = -(18.0 + 18.0 * (8.0 / b.radius.max(3.0)).clamp(0.3, 1.2));

            // Steer smoothly around real room edges so bubbles glide past shelves instead of cutting through.
            let dist = fields.edge_dt.sample(b.x, b.y);
            if dist < b.radius + 5.0 {
                let g = fields.edge_grad.sample(b.x, b.y);
                let push = (b.radius + 5.0 - dist) * 14.0;
                ax += g[0] * push + if g[1] > 0.3 { 16.0 } else { 0.0 };
                ay += g[1] * push * 0.45;
            }

            b.vx = (b.vx + ax * dt) * (1.0 - (dt * 2.4).min(0.6));
            b.vy = (b.vy + ay * dt) * (1.0 - (dt * 1.8).min(0.6));
            b.x += b.vx * dt;
            b.y += b.vy * dt;

            let surf = meniscus_y(water_y, h, (b.x / w.max(1.0)).clamp(0.0, 1.0), time);
            if prev_y >= surf && b.y < surf && rng.f32() < 0.72 {
                if popped_n < MAX_RINGS {
                    popped[popped_n] = (b.x, surf, b.radius);
                    popped_n += 1;
                }
                b.alive = false;
                continue;
            }
            if b.y + b.radius < 2.0 || b.x < -b.radius || b.x > w + b.radius {
                b.alive = false;
            }
        }
        for &(x, y, radius) in &popped[..popped_n] {
            self.push_ring(x, y, radius);
        }

        for r in &mut self.rings {
            if r.life <= 0.0 {
                continue;
            }
            r.radius += dt * 22.0;
            r.life = (r.life - dt * 1.25).max(0.0);
        }
    }

    pub(super) fn draw(&self, buf: &mut [[f32; 3]], w: u32, h: u32, strength: f32) {
        for b in &self.bubbles {
            if b.alive {
                draw_glass_bubble(buf, w, h, b, strength);
            }
        }
        for r in &self.rings {
            if r.life > 0.0 {
                draw_pop_ring(buf, w, h, r, strength);
            }
        }
    }

    fn spawn_one(
        &mut self,
        fields: &RoomFields,
        rng: &mut Rng,
        w: f32,
        h: f32,
        spread_height: bool,
        pick: usize,
    ) {
        let Some(slot) = self.bubbles.iter_mut().find(|b| !b.alive) else {
            return;
        };
        // Power-law skewed sizes: mostly small, a few large.
        let scale = (h / 360.0).clamp(0.45, 2.0);
        let u = rng.f32();
        let radius = (3.2 + 16.5 * u * u * u) * scale;
        let sure_ledges: Vec<usize> = fields
            .anchors
            .ledges
            .iter()
            .enumerate()
            .filter(|(_, l)| l.sure && l.is_level() && l.length() >= 8.0)
            .map(|(i, _)| i)
            .collect();
        let (x, y) = if !sure_ledges.is_empty() && rng.f32() < 0.65 {
            let l = &fields.anchors.ledges[sure_ledges[pick % sure_ledges.len()]];
            let p = l.at(rng.f32());
            (p[0], p[1] - radius * 0.5)
        } else {
            let x = w * (0.10 + 0.80 * rng.f32());
            let y = if spread_height {
                h * (0.25 + 0.68 * rng.f32())
            } else {
                h - radius - 2.0
            };
            (x, y)
        };
        *slot = Bubble {
            x,
            y,
            vx: (rng.f32() - 0.5) * 10.0,
            vy: -(12.0 + rng.f32() * 14.0),
            radius,
            phase: rng.f32() * std::f32::consts::TAU,
            hue_shift: rng.f32(),
            alive: true,
        };
    }

    fn push_ring(&mut self, x: f32, y: f32, radius: f32) {
        if let Some(slot) = self.rings.iter_mut().find(|r| r.life <= 0.0) {
            *slot = PopRing {
                x,
                y,
                radius: radius * 0.8,
                life: 1.0,
            };
        }
    }
}

/// Renders one glossy glass bubble: thin rim, sharp upper-left highlight, softer lower-right
/// bounce glow, and faint iridescent film with zero saturated red.
fn draw_glass_bubble(buf: &mut [[f32; 3]], w: u32, h: u32, b: &Bubble, strength: f32) {
    let pad = (b.radius + 2.5).ceil() as i32;
    let (cx, cy) = (b.x.floor() as i32, b.y.floor() as i32);
    let inv_r = 1.0 / b.radius.max(1.0);
    let (ir_r, ir_g, ir_b) = (
        0.18 + 0.14 * b.hue_shift,
        0.72 + 0.18 * (1.0 - b.hue_shift),
        0.88 - 0.10 * b.hue_shift,
    );

    for dy in -pad..=pad {
        let y = cy + dy;
        if y < 0 || y >= h as i32 {
            continue;
        }
        for dx in -pad..=pad {
            let x = cx + dx;
            if x < 0 || x >= w as i32 {
                continue;
            }
            let nx = (x as f32 + 0.5 - b.x) * inv_r;
            let ny = (y as f32 + 0.5 - b.y) * inv_r;
            let r = nx.hypot(ny);
            if r > 1.15 {
                continue;
            }
            // Thin bright rim right along r ~= 1.
            let rim = (-((r - 0.94) / 0.11).powi(2)).exp() * 0.38;
            // Subtle iridescent interior film near the outer shell.
            let film = (r * r * (1.0 - r).max(0.0)) * 0.42;
            // Crisp upper-left primary glint from the single sky light.
            let spec_d2 = (nx + 0.42).powi(2) + (ny + 0.44).powi(2);
            let spec = (-spec_d2 * 24.0).exp() * 0.62;
            // Softer lower-right internal bounce glow.
            let bounce_d2 = (nx - 0.36).powi(2) + (ny - 0.38).powi(2);
            let bounce = (-bounce_d2 * 7.5).exp() * 0.20;

            let idx = (y as usize) * (w as usize) + x as usize;
            buf[idx][0] += (rim * ir_r + film * 0.16 + spec * 0.85 + bounce * 0.22) * strength;
            buf[idx][1] += (rim * ir_g + film * 0.62 + spec * 0.96 + bounce * 0.78) * strength;
            buf[idx][2] += (rim * ir_b + film * 0.72 + spec * 1.00 + bounce * 0.86) * strength;
        }
    }
}

fn draw_pop_ring(buf: &mut [[f32; 3]], w: u32, h: u32, r: &PopRing, strength: f32) {
    let rx = (r.radius * 1.8).max(3.0);
    let ry = (r.radius * 0.42).max(1.5);
    let (cx, cy) = (r.x.floor() as i32, r.y.floor() as i32);
    let pad_x = (rx + 2.0).ceil() as i32;
    let pad_y = (ry + 2.0).ceil() as i32;
    let gain = r.life * 0.28 * strength;
    for dy in -pad_y..=pad_y {
        let y = cy + dy;
        if y < 0 || y >= h as i32 {
            continue;
        }
        for dx in -pad_x..=pad_x {
            let x = cx + dx;
            if x < 0 || x >= w as i32 {
                continue;
            }
            let e = ((x as f32 + 0.5 - r.x) / rx).hypot((y as f32 + 0.5 - r.y) / ry);
            let ring = (-((e - 1.0) / 0.22).powi(2)).exp() * gain;
            if ring > 0.002 {
                let idx = (y as usize) * (w as usize) + x as usize;
                buf[idx][0] += ring * 0.34;
                buf[idx][1] += ring * 0.92;
                buf[idx][2] += ring * 0.90;
            }
        }
    }
}
