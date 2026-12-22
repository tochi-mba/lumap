//! Window light: late sun through a window that is not there. A patch of warm light in the
//! shape of a window, its panes and glazing bars, lies across the wall and creeps over it as
//! the afternoon passes. Inside it everything that stands off the wall throws a long shadow
//! away from the sun, cut by the real shape of the thing (the relief the scan measured, and
//! every shelf it named), sides that face the sun catch it brighter, and dust drifts and
//! glints in the beam, brighter on a beat. Clouds pass now and then.
//!
//! The sun swings from one side to the other and back over ten minutes at speed 1, lowest
//! (and its shadows longest) at either end. The shadows are worked out on a coarse grid only
//! when the sun has moved, so a frame mostly reads them.

use super::light_kit::{fits, tinted, unit, Drive};
use super::wonder_kit::{
    ease, finish, hash01, lit_at, lit_map, noise, occluders, Moments, Sun, Wonder,
};
use crate::image::Rgba;
use crate::paint::light;
use crate::room_fields::{Field, RoomFields};
use std::f32::consts::{PI, TAU};

/// Seconds the sun takes from one side and back at speed 1.
const DAY: f32 = 600.0;
/// Pixels of height that relief 1 stands for, as a share of the frame's shorter side.
const HEIGHT: f32 = 0.12;
/// The shadow grid's cells, in pixels.
const CELL: u32 = 3;
/// How many motes of dust drift in the room.
const MOTES: u32 = 70;
/// The colour of late sun.
const SUN: [f32; 3] = [1.0, 0.8, 0.52];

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
    /// The sun the shadows were last worked out for.
    shadows_for: Option<([f32; 2], f32)>,
    /// The time of day, in seconds of [`DAY`].
    clock: f32,
    /// How a beat makes the dust glitter, dying away.
    flare: f32,
    moments: Moments,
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
            shadows_for: None,
            clock: 0.0,
            flare: 0.0,
            moments: Moments::default(),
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

    /// How much of the window's light falls at `(x, y)`: 1 in a pane, 0 on a glazing bar or
    /// outside, soft at the rims.
    fn pane(&self, x: f32, y: f32, dir: [f32; 2], elevation: f32) -> f32 {
        let (w, h) = (self.width as f32, self.height as f32);
        // The patch lies away from the sun, the further the lower it is.
        let lean = 0.32 * (1.0 - elevation / 1.2);
        let centre = [
            w * 0.5 - dir[0] * w * lean,
            h * 0.55 - dir[1] * h * lean * 0.3,
        ];
        let (ww, wh) = (w * 0.5, h * 0.7);
        let shear = -dir[0] / dir[1].abs().max(0.2) * 0.45;
        let qy = y - centre[1];
        let u = (x - centre[0] - shear * qy) / ww;
        let v = qy / wh;
        let soft = 3.0 / ww;
        if u.abs() > 0.5 + soft || v.abs() > 0.5 + soft * 1.4 {
            return 0.0;
        }
        let inside = (1.0 - ease(0.5 - soft, 0.5 + soft, u.abs()))
            * (1.0 - ease(0.5 - soft * 1.4, 0.5 + soft * 1.4, v.abs()));
        if inside <= 0.0 {
            return 0.0;
        }
        // The glazing bars: one down the middle, one across.
        let bar = |d: f32, half: f32| ease(half, half + 1.5, d);
        inside * bar((u * ww).abs(), 1.5) * bar((v * wh).abs(), 1.5)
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
        self.shadows_for = Some((dir, elevation));
    }

    /// The dust motes, glinting where they cross the beam.
    fn draw_dust(&self, out: &mut Rgba, drive: &Drive<'_>, sunny: (f32, [f32; 3])) {
        let (w, h) = (self.width as f32, self.height as f32);
        let (dir, elevation) = self.sun();
        let (a0, rgb) = sunny;
        let t = drive.clock() as f32;
        for m in 0..MOTES {
            let (bx, by) = (hash01(m, 1, self.seed) * w, hash01(m, 2, self.seed) * h);
            let phase = hash01(m, 3, self.seed) * TAU;
            let x = (bx + w * 0.03 * (t * 0.13 + phase).sin() + t * 0.6).rem_euclid(w);
            let y = (by + t * (0.8 + 1.5 * hash01(m, 4, self.seed))).rem_euclid(h);
            let beam = self.pane(x, y, dir, elevation);
            if beam <= 0.05 {
                continue;
            }
            let shade = lit_at(&self.lit, CELL, x as u32, y as u32);
            let twinkle = 0.5 + 0.5 * (t * 2.3 + phase * 3.0).sin();
            let a = unit(a0 * beam * shade * twinkle);
            if a > 0.01 {
                light::blend(out, x as i64, y as i64, light::tint(rgb, a, 0.5));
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
        let now = self.moments.read(drive);
        if now.beat {
            self.flare = 1.0;
        }
        if now.pulled {
            self.clock += DAY * 0.1;
        }
        self.flare = (self.flare - dt).max(0.0);
        self.clock = (self.clock + dt).rem_euclid(DAY);
        let (dir, elevation) = self.sun();
        self.update_shadows(dir, elevation);
        let short = w.min(h) as f32;
        let k = short * HEIGHT;
        let light_v = [
            dir[0] * elevation.cos(),
            dir[1] * elevation.cos(),
            elevation.sin(),
        ];
        let cloud = 0.65 + 0.35 * noise(self.clock / 25.0, 0.5, self.seed);
        let strength = drive.strength() * cloud;
        let rgb = tinted(SUN, drive.rgb(), 0.6);
        for y in 0..h {
            for x in 0..w {
                let beam = self.pane(x as f32 + 0.5, y as f32 + 0.5, dir, elevation);
                if beam <= 0.0 {
                    continue;
                }
                let shade = lit_at(&self.lit, CELL, x, y);
                // A side that faces the sun catches more of it than the flat wall does.
                let g = fields.relief_grad.get(x, y);
                let n = [-g[0] * k, -g[1] * k, 1.0];
                let len = (n[0] * n[0] + n[1] * n[1] + 1.0).sqrt();
                let facing = (n[0] * light_v[0] + n[1] * light_v[1] + n[2] * light_v[2]) / len;
                let facing = (facing / light_v[2].max(0.2)).clamp(0.0, 1.6);
                let a = strength * beam * (0.12 + 0.6 * shade * facing);
                let a = unit(a);
                light::blend(out, i64::from(x), i64::from(y), light::tint(rgb, a, 0.0));
            }
        }
        self.draw_dust(out, drive, (unit(strength * (1.2 + self.flare)), rgb));
        finish(out, fields, drive);
    }
}

#[cfg(test)]
#[path = "window_light_tests.rs"]
mod tests;
