//! Window light: late sun through a window that is not there. A patch of golden light in the
//! shape of a window, its panes and glazing bars, lies across the wall and creeps over it as
//! the afternoon passes. Inside it everything that stands off the wall throws a long soft
//! shadow away from the sun, cut by the real shape of the thing (the relief the scan
//! measured, and every shelf it named), the room's edges and the sides that face the sun
//! catch it brighter, and dust drifts and glitters in the beam, more on a beat.
//!
//! There is a world outside it: a branch stirs in the wind across one corner, and every so
//! often, and on a trigger, somebody or something goes by. A cat along the sill, somebody in
//! a hat, birds, a balloon, a bicycle: only ever a shadow in the light.
//!
//! Every located controller stirs the dust: it glitters round each of them. The sun swings
//! from one side to the other and back over ten minutes at speed 1, lowest (and its shadows
//! longest) at either end. The room's shadows are worked out on a coarse grid only when the
//! sun has moved, so a frame mostly reads them.

mod outside;

use super::fx_kit::FadeEnvelope;
use super::light_kit::{fits, tinted, unit, Drive};
use super::wonder_kit::{
    ease, finish, finish_glowing_faded, hash01, lit_map, mix, noise, occluders, soften, v2, Due,
    Moments, Sun, Wonder,
};
use crate::image::Rgba;
use crate::paint::light::{self, Bloom};
use crate::room_fields::{Field, RoomFields};
use outside::{Patch, Shade, PASSERS};
use std::f32::consts::{PI, TAU};

/// Seconds the sun takes from one side and back at speed 1.
const DAY: f32 = 600.0;
/// Pixels of height that relief 1 stands for, as a share of the frame's shorter side.
const HEIGHT: f32 = 0.12;
/// The shadow grid's cells, in pixels (fine grid + bilinear sampling eliminates stair-stepping).
const CELL: u32 = 2;
/// How many motes of dust drift in the room.
const MOTES: u32 = 200;
/// The colour of late sun.
const SUN: [f32; 3] = [1.0, 0.64, 0.24];
/// How much light a shadow still has, from the sky.
const SKY: f32 = 0.06;

/// Masks rendered light out of solid unreached occluder pixels (`1.0 - unreached_mask`).
fn mask_unreached(out: &mut Rgba, fields: &RoomFields) {
    let n = out.width as usize * out.height as usize;
    if n == 0 || (out.width, out.height) != (fields.width, fields.height) {
        return;
    }
    if fields.unreached_mask.data.len() != n || out.data.len() != n * 4 {
        return;
    }
    for (px, &u) in out
        .data
        .chunks_exact_mut(4)
        .zip(&fields.unreached_mask.data)
    {
        if px[3] == 0 || !u.is_finite() || u <= 0.0 {
            continue;
        }
        let a = (f32::from(px[3]) * (1.0 - u).clamp(0.0, 1.0)).round() as u8;
        if a == 0 {
            px.fill(0);
        } else {
            px[3] = a;
        }
    }
}

/// Smooth bilinear lookup into a coarse shadow grid so diagonal shadow edges never stair-step.
#[inline]
fn sample_grid(field: &Field, cell: u32, x: f32, y: f32) -> f32 {
    let (gw, gh) = (field.width as usize, field.height as usize);
    if gw == 0 || gh == 0 || field.data.len() != gw * gh {
        return 1.0;
    }
    let s = cell as f32;
    let fx = (x / s - 0.5).clamp(0.0, (gw - 1) as f32);
    let fy = (y / s - 0.5).clamp(0.0, (gh - 1) as f32);
    let x0 = fx.floor() as usize;
    let y0 = fy.floor() as usize;
    let x1 = (x0 + 1).min(gw - 1);
    let y1 = (y0 + 1).min(gh - 1);
    let tx = fx - x0 as f32;
    let ty = fy - y0 as f32;
    let c00 = field.data[y0 * gw + x0];
    let c10 = field.data[y0 * gw + x1];
    let c01 = field.data[y1 * gw + x0];
    let c11 = field.data[y1 * gw + x1];
    let top = c00 + (c10 - c00) * tx;
    let bot = c01 + (c11 - c01) * tx;
    top + (bot - top) * ty
}

/// Late sun through an unseen window. Made once per scan; the shadows are redrawn only when
/// the sun has moved.
#[derive(Debug, Clone)]
pub struct WindowLight {
    width: u32,
    height: u32,
    /// How far each pixel stands off the wall for the shadows: relief and shelves.
    occ: Field,
    /// How much sun reaches each cell of the shadow grid.
    lit: Field,
    /// How much of it what is outside lets through, on the same grid (redrawn each frame).
    through: Field,
    /// Scratch for softening the shadows.
    spare: Vec<f32>,
    /// Seconds since somebody began to pass, and how many have.
    passing: Option<f32>,
    passed: usize,
    due: Due,
    /// The sun the shadows were last worked out for.
    shadows_for: Option<([f32; 2], f32)>,
    /// The time of day, in seconds of [`DAY`].
    clock: f32,
    /// How a beat makes the dust glitter, dying away.
    flare: f32,
    moments: Moments,
    bloom: Bloom,
    fade: FadeEnvelope,
    seed: u32,
}

impl WindowLight {
    /// The window light over `fields`, its dust and clouds seeded with `seed`.
    #[must_use]
    pub fn new(fields: &RoomFields, seed: u32) -> Self {
        let (w, h) = (fields.width, fields.height);
        let occ = if fits(fields, w, h) {
            occluders(fields)
        } else {
            Field::new(w, h)
        };
        Self {
            width: w,
            height: h,
            occ,
            lit: Field::default(),
            through: Field::default(),
            spare: Vec::new(),
            passing: None,
            passed: 0,
            due: Due::new(seed, 5.0, 14.0, 30.0),
            shadows_for: None,
            clock: 0.0,
            flare: 0.0,
            moments: Moments::default(),
            bloom: Bloom::default(),
            fade: FadeEnvelope::started(),
            seed,
        }
    }

    /// Where the sun is at the time of day: the way to it across the wall (a unit vector, y
    /// down) and how high it stands, in radians.
    #[must_use]
    pub fn sun(&self) -> ([f32; 2], f32) {
        let k = 0.5 - 0.5 * (self.clock / DAY * TAU).cos();
        // From up and to the left, over the top, to up and to the right.
        let angle = -PI * (0.82 - 0.64 * k);
        let elevation = (15.0 + 30.0 * (k * PI).sin()).to_radians();
        ([angle.cos(), angle.sin()], elevation)
    }

    /// The window's patch of light on the wall for a sun at `dir`, `elevation` high, in
    /// pixels.
    fn patch(&self, dir: [f32; 2], elevation: f32) -> Patch {
        let (w, h) = (self.width as f32, self.height as f32);
        // The patch lies away from the sun, the further the lower it is.
        let lean = 0.24 * (1.0 - elevation / 1.2);
        Patch {
            centre: [
                w * 0.5 - dir[0] * w * lean,
                h * 0.52 - dir[1] * h * lean * 0.3,
            ],
            size: [w * 0.62, h * 0.84],
            shear: -dir[0] / dir[1].abs().max(0.2) * 0.4,
        }
    }

    /// How much of the window's light falls at `(x, y)`: 1 in a pane, 0 on a glazing bar or
    /// outside, with smooth sub-pixel feathering that softens further across the wall.
    fn pane(&self, patch: &Patch, x: f32, y: f32) -> f32 {
        let short = self.width.min(self.height) as f32;
        let [ww, wh] = patch.size;
        let qy = y - patch.centre[1];
        let qx = x - patch.centre[0] - patch.shear * qy;
        let soft = short * (0.024 + 0.028 * unit(qy / wh + 0.5));
        let rim = |q: f32, size: f32| ease(-soft, soft, size * 0.5 - q.abs());
        let inside = rim(qx, ww) * rim(qy, wh);
        if inside <= 0.0 {
            return 0.0;
        }
        // Glazing bars with soft diffraction penumbra so diagonal bars never alias.
        let half = short * 0.009;
        let bar = |d: f32| ease(half - soft * 0.85, half + soft * 0.85, d.abs());
        let across = bar(qx - ww / 6.0) * bar(qx + ww / 6.0);
        inside * across * bar(qy + wh * 0.12)
    }

    /// Draws what is outside the window into the grid it is seen through.
    fn look_outside(&mut self, patch: &Patch, t: f32) {
        self.through.width = self.width.div_ceil(CELL);
        self.through.height = self.height.div_ceil(CELL);
        let n = self.through.width as usize * self.through.height as usize;
        self.through.data.clear();
        self.through.data.resize(n, 1.0);
        let cell = CELL as f32;
        let mut shade = Shade {
            through: &mut self.through,
            patch: Patch {
                centre: patch.centre.map(|c| c / cell),
                size: patch.size.map(|c| c / cell),
                shear: patch.shear,
            },
        };
        let gust = ease(0.55, 0.85, noise(t * 0.17, 8.0, self.seed));
        shade.branch(t, gust, self.seed);
        if let Some(age) = self.passing {
            let who = PASSERS[self.passed % PASSERS.len()];
            let right = hash01(self.passed as u32, 4, self.seed) < 0.5;
            shade.pass(who, age / who.takes(), right);
        }
        soften(&mut self.through, &mut self.spare);
        soften(&mut self.through, &mut self.spare);
    }

    /// Whether somebody or something is going past the window.
    #[must_use]
    pub fn passing(&self) -> bool {
        self.passing.is_some()
    }

    /// Moves on who is passing by `dt`; `called`, somebody sets off if nobody is there.
    fn pass_by(&mut self, dt: f32, called: bool) {
        match self.passing {
            Some(age) => {
                let who = PASSERS[self.passed % PASSERS.len()];
                self.passing = (age + dt < who.takes()).then_some(age + dt);
                if self.passing.is_none() {
                    self.passed = self.passed.wrapping_add(1);
                }
            }
            None if called => self.passing = Some(0.0),
            None => {}
        }
    }

    /// Works the shadows out again when the sun has moved enough to show.
    fn update_shadows(&mut self, dir: [f32; 2], elevation: f32) {
        let moved = self.shadows_for.is_none_or(|(d, e)| {
            (d[0] - dir[0]).hypot(d[1] - dir[1]) > 0.01 || (e - elevation).abs() > 0.005
        });
        if !moved {
            return;
        }
        let short = self.width.min(self.height) as f32;
        let rise = elevation.tan() / (short * HEIGHT);
        let sun = Sun::Toward { dir, rise };
        lit_map(&self.occ, sun, CELL, short * 0.8, &mut self.lit);
        soften(&mut self.lit, &mut self.spare);
        soften(&mut self.lit, &mut self.spare);
        soften(&mut self.lit, &mut self.spare);
        self.shadows_for = Some((dir, elevation));
    }

    /// The dust, glittering where it crosses the beam and round the controllers.
    fn draw_dust(&self, out: &mut Rgba, drive: &Drive<'_>, patch: &Patch, sunny: (f32, [f32; 3])) {
        let (w, h) = (self.width as f32, self.height as f32);
        let short = w.min(h);
        let (a0, rgb) = sunny;
        let lamps = drive.lamps.within(self.width, self.height);
        let t = drive.clock() as f32;
        for m in 0..MOTES {
            let own = |n: u32| hash01(m, n, self.seed);
            let phase = own(3) * TAU;
            // It drifts, rises and sinks on air that turns.
            let x = own(1) * w + short * 0.05 * (t * 0.21 + phase).sin() + t * short * 0.006;
            let y = own(2) * h + short * 0.06 * (t * 0.17 + phase * 2.0).cos()
                - t * short * (0.004 + 0.012 * own(4));
            let (x, y) = (x.rem_euclid(w), y.rem_euclid(h));
            let beam = self.pane(patch, x, y);
            let stirred = lamps.nearest([x, y]).map_or(0.0, |l| {
                let d = (l.pos[0] - x).hypot(l.pos[1] - y) / (short * 0.17);
                (-d * d).exp()
            });
            if beam.max(stirred) <= 0.05 {
                continue;
            }
            let shade = sample_grid(&self.lit, CELL, x, y) * sample_grid(&self.through, CELL, x, y);
            // Gentle atmospheric glint so motes sparkle peacefully in the sun shafts.
            let turn = (t * (0.85 + 1.3 * own(5)) + phase * 3.0).sin().max(0.0);
            let glint = 0.28 + 0.85 * turn.powi(6);
            let a = unit(a0 * (beam * shade).max(stirred) * glint * 0.78);
            if a > 0.025 {
                let bokeh = if own(7) > 0.86 { 1.8 } else { 1.0 };
                let size = f64::from(short * (0.0020 + 0.0024 * own(6)) * bokeh);
                light::radial_add(out, v2([x, y]), size * 4.5 + 1.0, |d, _| {
                    let middle = light::disc(d, size.max(0.55));
                    let lit = middle.max(0.32 * light::glow(d, size * 2.1));
                    let softness = if bokeh > 1.0 { 0.45 } else { 1.0 };
                    light::tint(rgb, a * lit * softness, 0.35 * middle)
                });
            }
        }
    }
}

impl Wonder for WindowLight {
    fn render(&mut self, out: &mut Rgba, fields: &RoomFields, drive: &Drive<'_>) {
        let (w, h) = (self.width, self.height);
        light::begin(out, w, h);
        if w == 0 || h == 0 || !fits(fields, w, h) {
            finish(out, fields, drive);
            return;
        }
        let dt = drive.step();
        self.fade.step(dt, true);
        let now = self.moments.read(drive);
        if now.beat {
            self.flare = 1.0;
        }
        let due = self.due.step(dt, drive);
        self.pass_by(dt, now.pulled || due);
        self.flare = (self.flare - dt).max(0.0);
        self.clock = (self.clock + dt).rem_euclid(DAY);
        let (dir, elevation) = self.sun();
        self.update_shadows(dir, elevation);
        let patch = self.patch(dir, elevation);
        self.look_outside(&patch, drive.clock() as f32);
        let k = w.min(h) as f32 * HEIGHT;
        let light_v = [
            dir[0] * elevation.cos(),
            dir[1] * elevation.cos(),
            elevation.sin(),
        ];
        let cloud = 0.85 + 0.15 * noise(self.clock / 25.0, 0.5, self.seed);
        let strength = drive.strength() * cloud;
        let rgb = tinted(SUN, drive.rgb(), 0.6);
        // Only the rows and columns the patch can reach.
        let half = [
            patch.size[0] * 0.55 + patch.shear.abs() * patch.size[1] * 0.55 + 8.0,
            patch.size[1] * 0.55 + 8.0,
        ];
        let from = |c: f32, half: f32| (c - half).max(0.0) as u32;
        let to = |c: f32, half: f32, most: u32| ((c + half).max(0.0) as u32).min(most);
        for y in from(patch.centre[1], half[1])..to(patch.centre[1], half[1], h) {
            let py = y as f32 + 0.5;
            let vert_falloff =
                0.72 + 0.28 * (1.0 - unit((py - patch.centre[1]) / patch.size[1] + 0.5));
            for x in from(patch.centre[0], half[0])..to(patch.centre[0], half[0], w) {
                let px = x as f32 + 0.5;
                let beam = self.pane(&patch, px, py);
                if beam <= 0.004 {
                    continue;
                }
                let i = (y * w + x) as usize;
                let shade =
                    sample_grid(&self.lit, CELL, px, py) * sample_grid(&self.through, CELL, px, py);
                // Soft volumetric shaft streaks fanning along the sun direction.
                let shaft_u = (px * -dir[1] + py * dir[0]) / w.min(h).max(1) as f32;
                let shafts = 0.88 + 0.12 * noise(shaft_u * 6.5, self.clock * 0.04, self.seed ^ 31);
                // A side that faces the sun catches more of it than the flat wall does.
                let g = fields.relief_grad.get(x, y);
                let n = [-g[0] * k, -g[1] * k, 1.0];
                let len = (n[0] * n[0] + n[1] * n[1] + 1.0).sqrt();
                let facing = (n[0] * light_v[0] + n[1] * light_v[1] + n[2] * light_v[2]) / len;
                let facing = (facing / light_v[2].max(0.2)).clamp(0.25, 1.45);
                let edge = 0.42 * unit(1.5 - fields.edge_dt.data[i]);
                let sun = shade * vert_falloff * shafts * (0.78 * facing + edge);
                let a = unit(1.12 * strength * beam * (SKY + (1.0 - SKY) * sun));
                // Warm golden core fading into rich amber rims and soft cool-slate shade.
                let gold = unit(beam * shade * vert_falloff * 1.15);
                let lit_warm = [
                    rgb[0],
                    rgb[1] * (0.74 + 0.34 * gold),
                    rgb[2] * (0.42 + 0.95 * gold),
                ];
                let cool_shadow = [0.46, 0.56, 0.78];
                let col = mix(cool_shadow, lit_warm.map(unit), 0.25 + 0.75 * shade);
                let lit = light::tint(col, a, 0.08 * gold + 0.22 * edge * shade);
                light::blend(out, i64::from(x), i64::from(y), lit);
            }
        }
        let dust = (unit(strength * (1.3 + self.flare)), rgb);
        self.draw_dust(out, drive, &patch, dust);
        finish_glowing_faded(out, fields, drive, &mut self.bloom, 0.6, &self.fade);
        mask_unreached(out, fields);
    }
}

#[cfg(test)]
#[path = "window_light_tests.rs"]
mod tests;
