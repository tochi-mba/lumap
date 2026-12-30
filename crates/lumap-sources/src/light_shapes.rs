//! The Library's lights drawn as light: a hot middle, a falloff worked out in linear light and
//! then encoded, redder far from the middle, and black before the surface's edge.
//!
//! What a light *is* lives in [`lumap_core::lamps`]. Here its falloff is worked out once for a
//! surface (`Field`) and only rescaled each frame through a small table, so a light that lives
//! costs little. Where a dim wall would show bands, an ordered dither spreads the steps.

#![allow(clippy::float_cmp)]
use crate::{Frame, SourceSet};
use lumap_core::geom::Vec2;
use lumap_core::lamps::{
    encode, evening_tint, ExtraTable, LightSettings, LightShape, LIGHTS_EXTRA_KEY,
};
use lumap_core::project::{Crop, Project};
use std::sync::Arc;

/// The side of a square light's picture; other shapes have as many pixels. A light has no fine
/// detail, so this is about cost.
const LIGHT_SIZE: u32 = 416;
/// Steps in the table from falloff to colour.
const STEPS: usize = 2048;
/// A place longer than this is lit as if it were this long, or a strip would be mostly dark.
const LONGEST: f64 = 3.0;

/// What the lights are told of the room each frame.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct LightRoom {
    /// How warm the evening wind-down makes the picture now (0 while it is off). `None`: nobody
    /// has said, as in a render, and the show's own switch decides.
    pub night_warmth: Option<f32>,
    /// Reduced motion: every light holds still.
    pub calm: bool,
}

impl LightRoom {
    /// The evening's warmth for a light of `project`: what was said, or the show's switch.
    fn warmth(self, project: Option<f32>) -> Option<f32> {
        self.night_warmth.or(project).filter(|w| *w > 0.0)
    }
}

impl SourceSet {
    /// Tells every light what the room is doing, before it is polled; a light put in later is
    /// told too.
    pub fn set_light_room(&mut self, room: LightRoom) {
        if self.core.light_room == room {
            return;
        }
        self.core.light_room = room;
        for src in self.core.sources.values_mut() {
            src.set_light_room(room);
        }
    }

    /// What the lights were last told of the room.
    #[must_use]
    pub fn light_room(&self) -> LightRoom {
        self.core.light_room
    }
}

/// The settings in `Project::extra` that solid sources draw from: a change in any of them is
/// news to a source although no source, surface or output changed.
pub(crate) fn drawn_from_extra(project: &Project) -> ExtraTable {
    [
        LIGHTS_EXTRA_KEY,
        lumap_core::last_light::LAST_LIGHT_EXTRA_KEY,
        crate::last_light_src::LAST_LIGHT_SOURCES_EXTRA_KEY,
        lumap_core::borrow_colour::BORROW_COLOUR_EXTRA_KEY,
        crate::borrow_colour_src::BORROW_COLOUR_SOURCES_EXTRA_KEY,
    ]
    .into_iter()
    .filter_map(|key| Some((key.to_string(), project.extra.get(key)?.clone())))
    .collect()
}

/// Whether the solid source `id` draws a picture of its own, not one flat colour.
pub(crate) fn draws_a_picture(project: &Project, id: &str) -> bool {
    LightSettings::read(project, id).is_some()
        || crate::last_light_src::is_last_light_source(project, id)
        || crate::borrow_colour_src::is_borrow_colour_source(project, id)
}

/// The warmth the show's own evening switch asks for.
pub(crate) fn project_night(project: &Project) -> Option<f32> {
    let night = project.night_mode.sanitised();
    night.enabled.then_some(night.warmth)
}

/// The outline a surface's window masks leave of it, in the light's picture: the light goes to
/// black before it too, so a round plate has no hard rim. Holes cut in the middle of a light are
/// not its edge.
pub(crate) fn outline_of(project: &Project, id: &str) -> Vec<Vec<Vec2>> {
    crate::shape::largest_showing(project, id)
        .filter(|(s, _)| s.crop == Crop::default())
        .map(|(s, _)| {
            s.masks
                .iter()
                .filter(|m| !m.subtract && m.is_valid())
                .map(|m| m.points.clone())
                .collect()
        })
        .unwrap_or_default()
}

/// The falloff of one light over its picture: the square root of its linear light, which spends
/// the table's steps about evenly over what an eye tells apart.
struct Field {
    width: u32,
    height: u32,
    fall: Vec<f32>,
    /// How `fall` changes as the middle drifts right and down; empty for a light that stays.
    drift: Vec<[f32; 2]>,
}

fn smooth(low: f64, high: f64, x: f64) -> f64 {
    let t = ((x - low) / (high - low).max(1e-9)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// One light's falloff at a place, before the surface's edge has its say.
struct Falloff {
    shape: LightShape,
    /// Half the picture, in shorter sides.
    half: [f64; 2],
    /// How far the softness dial stretches the light: 1 in the middle.
    soft: f64,
}

impl Falloff {
    /// The light at `(x, y)` from the middle, `0..=1` and linear, with what a drifting middle
    /// adds to its square root.
    fn at(&self, x: f64, y: f64) -> (f64, [f64; 2]) {
        let (u, v) = (x / self.half[0], y / self.half[1]);
        // Black at the edge of the largest oval the surface holds, so it suits any shape.
        let oval = (1.0 - u * u - v * v).max(0.0).powi(2);
        // Black at the edge of a rectangle, for light that fills one. The two sides are
        // multiplied: the nearer of them would leave a crease in every corner.
        let inside = |margin: f64| {
            smooth(0.0, margin, self.half[0] - x.abs())
                * smooth(0.0, margin, self.half[1] - y.abs())
        };
        let light = match self.shape {
            LightShape::Flat | LightShape::Lamplight => {
                let spread = 0.09 * self.soft * self.soft;
                (1.0 + (x * x + y * y) / spread).powf(-1.5) * oval
            }
            LightShape::TableLamp => {
                let off = 0.17;
                let far = (x * x + y * y + off * off).sqrt();
                let slope = if y < 0.0 { 1.05 } else { 1.35 };
                let edge = 0.13 * self.soft;
                let cone = smooth(-edge, edge, y.abs() * slope - x.hypot(off));
                let glow = 1.0 - (-(off / far).powi(3) * (0.22 + 4.5 * cone)).exp();
                glow * oval.sqrt() * inside(0.3)
            }
            LightShape::CandleGlow => {
                let spread = 0.045 * self.soft * self.soft;
                let low = (y - 0.14) / 1.2;
                let q = 1.0 + (x * x + low * low) / spread;
                let rim = oval.sqrt();
                let pull = 1.5 * q.powf(-1.75) * rim / spread;
                return (q.powf(-1.5) * oval, [pull * x, pull * low / 1.2]);
            }
            LightShape::PictureLight => {
                // A lamp on an arm above: brightest under it, and wider and dimmer on its way
                // down.
                let down = f64::midpoint(v, 1.0);
                let beam = u / (0.85 + 0.6 * down);
                let fall = (1.0 + 1.1 * down).powi(-2);
                fall * (-1.2 * beam * beam).exp() * inside((0.2 * self.soft).min(0.5))
            }
            LightShape::SoftWash => inside((0.4 * self.soft).min(0.5)),
        };
        (light, [0.0; 2])
    }
}

impl Field {
    fn new(light: LightSettings, aspect: Option<f64>, outline: &[Vec<Vec2>], side: u32) -> Self {
        let aspect = aspect.filter(|a| a.is_finite() && *a > 0.0).unwrap_or(1.0);
        let (width, height) = crate::size_at_aspect(aspect, side);
        let lit = aspect.clamp(1.0 / LONGEST, LONGEST);
        let half = [lit.max(1.0) / 2.0, (1.0 / lit).max(1.0) / 2.0];
        let falloff = Falloff {
            shape: light.shape,
            half,
            soft: 2.0_f64.powf(2.0 * (f64::from(light.softness()) - 0.5)),
        };
        let rim = Outline::new(outline, half, falloff.soft);
        let drifts = light.shape == LightShape::CandleGlow;
        let pixels = (width * height) as usize;
        let mut fall = Vec::with_capacity(pixels);
        let mut drift = Vec::with_capacity(if drifts { pixels } else { 0 });
        for py in 0..height {
            for px in 0..width {
                let (u, v) = (
                    (f64::from(px) + 0.5) / f64::from(width),
                    (f64::from(py) + 0.5) / f64::from(height),
                );
                // The outermost pixels are black whatever the rounding says.
                let border = px < 2 || py < 2 || px + 2 >= width || py + 2 >= height;
                let share = if border { 0.0 } else { rim.at(u, v) };
                let (light, pull) =
                    falloff.at((u * 2.0 - 1.0) * half[0], (v * 2.0 - 1.0) * half[1]);
                let root = share.sqrt();
                fall.push((light.max(0.0).sqrt() * root) as f32);
                if drifts {
                    drift.push([(pull[0] * root) as f32, (pull[1] * root) as f32]);
                }
            }
        }
        Self {
            width,
            height,
            fall,
            drift,
        }
    }
}

/// How much of the light each place keeps near the outline of a masked surface, on a coarse grid
/// (a light has no fine detail, and an outline can have many corners).
struct Outline {
    grid: Vec<f64>,
}

impl Outline {
    const ACROSS: usize = 65;

    fn new(windows: &[Vec<Vec2>], half: [f64; 2], soft: f64) -> Self {
        if windows.is_empty() {
            return Self { grid: Vec::new() };
        }
        // In shorter sides, so the rim is as wide across as it is down.
        let windows: Vec<lumap_core::mask::Mask> = windows
            .iter()
            .map(|points| {
                let scaled = points
                    .iter()
                    .map(|p| Vec2::new(p.x * half[0] * 2.0, p.y * half[1] * 2.0))
                    .collect();
                lumap_core::mask::Mask::window(scaled)
            })
            .collect();
        let step = |i: usize| i as f64 / (Self::ACROSS - 1) as f64;
        let mut grid = Vec::with_capacity(Self::ACROSS * Self::ACROSS);
        for y in 0..Self::ACROSS {
            for x in 0..Self::ACROSS {
                let p = Vec2::new(step(x) * half[0] * 2.0, step(y) * half[1] * 2.0);
                let inside = windows
                    .iter()
                    .map(|w| {
                        let far = w.edge_distance(p).abs();
                        if w.contains(p) {
                            far
                        } else {
                            -far
                        }
                    })
                    .fold(f64::INFINITY, f64::min);
                grid.push(inside);
            }
        }
        let deepest = grid.iter().copied().fold(0.0, f64::max);
        let margin = (0.25 * soft).min(deepest * 0.8);
        for d in &mut grid {
            // Black a little before the line, which lies between two places of the grid.
            *d = smooth(0.015, margin.max(0.03), *d);
        }
        Self { grid }
    }

    fn at(&self, u: f64, v: f64) -> f64 {
        if self.grid.is_empty() {
            return 1.0;
        }
        let last = Self::ACROSS - 1;
        let (x, y) = (u * last as f64, v * last as f64);
        let (i, j) = ((x as usize).min(last - 1), (y as usize).min(last - 1));
        let (fx, fy) = (x - i as f64, y - j as f64);
        let at = |i: usize, j: usize| self.grid[j * Self::ACROSS + i];
        let top = at(i, j) * (1.0 - fx) + at(i + 1, j) * fx;
        let low = at(i, j + 1) * (1.0 - fx) + at(i + 1, j + 1) * fx;
        top * (1.0 - fy) + low * fy
    }
}

/// The order an 8 by 8 block of pixels takes a step in, from 0 to 63.
const fn order(x: u32, y: u32) -> u32 {
    let (mut v, mut bit) = (0, 0);
    while bit < 3 {
        let (a, b) = ((x >> bit) & 1, (y >> bit) & 1);
        v |= (((a ^ b) << 1) | b) << (2 * (2 - bit));
        bit += 1;
    }
    v
}

/// What each place of an 8 by 8 block adds, for each channel: a value in 256ths of a step is
/// rounded up at as many places as it has 256ths. The channels take turns, so a step in one is
/// not a step in all.
const DITHER: [[[u32; 3]; 8]; 8] = {
    let mut out = [[[0; 3]; 8]; 8];
    let mut y = 0;
    while y < 8 {
        let mut x = 0;
        while x < 8 {
            let (a, b) = (x as u32, y as u32);
            out[y][x] = [
                order(a, b) * 4 + 2,
                order((a + 3) & 7, (b + 5) & 7) * 4 + 2,
                order((a + 5) & 7, (b + 2) & 7) * 4 + 2,
            ];
            x += 1;
        }
        y += 1;
    }
    out
};

/// The table from falloff to colour, in 256ths of a step of the picture.
type Table = Vec<[u32; 3]>;

/// What a drawn picture depends on besides its field.
#[derive(Clone, PartialEq)]
struct Drawn {
    table: Table,
    drift: [f32; 2],
}

/// One light with its falloff kept, drawing itself at any moment.
pub struct ShapedLight {
    light: LightSettings,
    color: [f32; 4],
    aspect: Option<f64>,
    outline: Vec<Vec<Vec2>>,
    room: LightRoom,
    project_night: Option<f32>,
    side: u32,
    field: Option<Field>,
    /// The light's colour at each step of the table, linear, at full: worked out when a setting
    /// changes.
    shades: Vec<[f32; 3]>,
    tick: Option<i64>,
    drawn: Option<(Drawn, Arc<Frame>)>,
}

impl ShapedLight {
    /// A light for a wall.
    #[must_use]
    pub fn new(light: LightSettings, color: [f32; 4]) -> Self {
        Self::with_side(light, color, LIGHT_SIZE)
    }

    /// A light drawn small, `side` across when square: a tile's picture.
    #[must_use]
    pub fn with_side(light: LightSettings, color: [f32; 4], side: u32) -> Self {
        Self {
            light: light.sanitised(),
            color,
            aspect: None,
            outline: Vec::new(),
            room: LightRoom::default(),
            project_night: None,
            side: side.max(8),
            field: None,
            shades: Vec::new(),
            tick: None,
            drawn: None,
        }
    }

    /// Takes new settings.
    pub fn set(&mut self, light: LightSettings, color: [f32; 4]) {
        let light = light.sanitised();
        if light.shape != self.light.shape
            || (light.soft_edge_pct - self.light.soft_edge_pct).abs() > f32::EPSILON
        {
            self.field = None;
        }
        if light != self.light || color != self.color {
            (self.light, self.color) = (light, color);
            self.stale();
        }
    }

    /// Takes the shape of the place it is shown in: `true` when that changes the picture.
    pub fn set_aspect(&mut self, aspect: Option<f64>) -> bool {
        if aspect == self.aspect {
            return false;
        }
        self.aspect = aspect;
        self.field = None;
        self.stale();
        true
    }

    /// Takes the outline its surface's masks leave.
    pub(crate) fn set_outline(&mut self, outline: Vec<Vec<Vec2>>) {
        if outline != self.outline {
            self.outline = outline;
            self.field = None;
            self.stale();
        }
    }

    /// Takes what the room is doing.
    pub fn set_room(&mut self, room: LightRoom) {
        if room != self.room {
            self.room = room;
            self.stale();
        }
    }

    pub(crate) fn set_project_night(&mut self, night: Option<f32>) {
        if night != self.project_night {
            self.project_night = night;
            self.stale();
        }
    }

    pub(crate) fn is_stale(&self) -> bool {
        self.tick.is_none()
    }

    fn stale(&mut self) {
        self.shades.clear();
        self.tick = None;
    }

    /// How often it is worth drawing again: a candle every frame of film, a lamp ten times a
    /// second, a light that never moves once.
    pub(crate) const fn a_second(&self) -> f64 {
        match self.light.shape {
            _ if self.room.calm => 0.0,
            LightShape::CandleGlow => 30.0,
            LightShape::Lamplight | LightShape::TableLamp | LightShape::SoftWash => 10.0,
            LightShape::Flat | LightShape::PictureLight => 0.0,
        }
    }

    /// The light at `t` seconds. The same second always gives the same picture, and a picture
    /// that would be the same as the last one is the last one.
    pub fn frame(&mut self, t: f64) -> Arc<Frame> {
        let rate = self.a_second();
        let tick = (if t.is_finite() { t } else { 0.0 } * rate).floor() as i64;
        if let Some((_, frame)) = self.drawn.as_ref().filter(|_| self.tick == Some(tick)) {
            return Arc::clone(frame);
        }
        let seconds = if rate > 0.0 { tick as f64 / rate } else { 0.0 };
        let life = self.light.shape.life(seconds, self.room.calm);
        let field_is_new = self.field.is_none();
        let next = Drawn {
            table: self.table(life.level),
            drift: [life.dx, life.dy],
        };
        self.tick = Some(tick);
        if let Some((was, frame)) = self.drawn.as_ref().filter(|_| !field_is_new) {
            if *was == next {
                return Arc::clone(frame);
            }
        }
        let field = self
            .field
            .get_or_insert_with(|| Field::new(self.light, self.aspect, &self.outline, self.side));
        let alpha = (self.color[3].clamp(0.0, 1.0) * 255.0).round() as u8;
        let frame = Arc::new(paint(field, &next, alpha));
        self.drawn = Some((next, Arc::clone(&frame)));
        frame
    }

    fn table(&mut self, life: f32) -> Table {
        let night = self.room.warmth(self.project_night);
        let burn = self.light.burn(night);
        if self.shades.is_empty() {
            self.shades = (0..STEPS)
                .map(|i| {
                    let light = (i as f32 / (STEPS - 1) as f32).powi(2);
                    let near = light.powf(0.35);
                    std::array::from_fn(|c| {
                        (burn.far[c] + (burn.hot[c] - burn.far[c]) * near) * light * burn.level
                    })
                })
                .collect();
        }
        // The evening's tint is laid over the finished picture. The light has warmed itself, so
        // what the tint will take is given back first.
        let tint = evening_tint(night.unwrap_or(0.0));
        let scale: [f32; 3] =
            std::array::from_fn(|c| self.color[c].clamp(0.0, 1.0) / tint[c] * 255.0 * 256.0);
        self.shades
            .iter()
            .map(|shade| {
                std::array::from_fn(|c| {
                    ((encode(shade[c] * life) * scale[c]) as u32).min(255 * 256)
                })
            })
            .collect()
    }
}

/// The picture of `field` through a table: each value is rounded up at as many pixels of a block
/// as it is past the step below, so nothing becomes a band and black stays black.
fn paint(field: &Field, drawn: &Drawn, alpha: u8) -> Frame {
    let (w, h) = (field.width as usize, field.height as usize);
    let top = (STEPS - 1) as f32;
    let mut rgba = vec![0_u8; w * h * 4];
    let still = field.drift.is_empty();
    for (y, row) in rgba.chunks_exact_mut(w * 4).enumerate() {
        let falls = &field.fall[y * w..(y + 1) * w];
        let order = &DITHER[y & 7];
        for (x, (px, fall)) in row.chunks_exact_mut(4).zip(falls).enumerate() {
            let fall = if still {
                *fall
            } else {
                let [dx, dy] = field.drift[y * w + x];
                fall + dx * drawn.drift[0] + dy * drawn.drift[1]
            };
            let value = drawn.table[((fall * top + 0.5).clamp(0.0, top)) as usize];
            let add = order[x & 7];
            for c in 0..3 {
                px[c] = ((value[c] + add[c]) >> 8) as u8;
            }
            px[3] = alpha;
        }
    }
    Frame {
        width: field.width,
        height: field.height,
        rgba,
    }
}

#[cfg(test)]
#[path = "light_shapes_tests.rs"]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests;

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp, clippy::print_stderr)]
mod proof_tests {
    use super::*;
    use std::time::Instant;

    fn make_light(shape: LightShape, aspect: f64, brightness: f32) -> ShapedLight {
        let settings = LightSettings {
            brightness,
            ..LightSettings::new(shape)
        };
        let mut light = ShapedLight::new(settings, [1.0; 4]);
        light.set_aspect(Some(aspect));
        light
    }

    fn peak_pixel(f: &Frame) -> [u8; 3] {
        let mut best = [0_u8; 3];
        let mut best_sum = 0_u32;
        for px in f.rgba.chunks_exact(4) {
            let sum = u32::from(px[0]) + u32::from(px[1]) + u32::from(px[2]);
            if sum > best_sum {
                best_sum = sum;
                best = [px[0], px[1], px[2]];
            }
        }
        best
    }

    fn max_neighbour_step(f: &Frame) -> u8 {
        let (w, h) = (f.width as usize, f.height as usize);
        let mut max_step = 0_u8;
        for y in 0..h {
            for x in 0..w {
                let i = (y * w + x) * 4;
                if x + 1 < w {
                    let r = i + 4;
                    for c in 0..3 {
                        max_step = max_step.max(f.rgba[i + c].abs_diff(f.rgba[r + c]));
                    }
                }
                if y + 1 < h {
                    let d = i + w * 4;
                    for c in 0..3 {
                        max_step = max_step.max(f.rgba[i + c].abs_diff(f.rgba[d + c]));
                    }
                }
            }
        }
        max_step
    }

    #[test]
    fn every_light_has_no_pure_white_blowout_in_default() {
        for shape in LightShape::OFFERED {
            let f = make_light(shape, 16.0 / 9.0, 1.0).frame(0.0);
            let white = f
                .rgba
                .chunks_exact(4)
                .any(|p| p[0] == 255 && p[1] == 255 && p[2] == 255);
            assert!(!white, "{shape:?} clipped to pure white [255, 255, 255]");
            let peak = peak_pixel(&f);
            assert!(
                peak[1] < 255 && peak[2] < 255,
                "{shape:?} default peak is too close to pure white: {peak:?}"
            );
        }
    }

    #[test]
    fn every_light_has_no_banding_steps_over_one_across_dim_falloff() {
        let top = (STEPS - 1) as f32;
        for shape in LightShape::OFFERED {
            let settings = LightSettings {
                brightness: 0.12,
                ..LightSettings::new(shape)
            };
            let mut light = ShapedLight::new(settings, [1.0; 4]);
            light.set_aspect(Some(16.0 / 9.0));
            let field = Field::new(settings, Some(16.0 / 9.0), &[], LIGHT_SIZE);
            let life = shape.life(0.0, false);
            let drawn = Drawn {
                table: light.table(life.level),
                drift: [life.dx, life.dy],
            };
            // Check the undithered table values: every adjacent pixel step across the falloff
            // must be at most 1/255 (256 in 256ths of an 8-bit step).
            let (w, h) = (field.width as usize, field.height as usize);
            let still = field.drift.is_empty();
            let sample = |x: usize, y: usize| -> [u32; 3] {
                let idx = y * w + x;
                let fall = if still {
                    field.fall[idx]
                } else {
                    let [dx, dy] = field.drift[idx];
                    field.fall[idx] + dx * drawn.drift[0] + dy * drawn.drift[1]
                };
                drawn.table[((fall * top + 0.5).clamp(0.0, top)) as usize]
            };
            let mut max_raw_step = 0_u32;
            for y in 0..h {
                for x in 0..w {
                    let cur = sample(x, y);
                    if x + 1 < w {
                        let right = sample(x + 1, y);
                        for c in 0..3 {
                            max_raw_step = max_raw_step.max(cur[c].abs_diff(right[c]));
                        }
                    }
                    if y + 1 < h {
                        let down = sample(x, y + 1);
                        for c in 0..3 {
                            max_raw_step = max_raw_step.max(cur[c].abs_diff(down[c]));
                        }
                    }
                }
            }
            assert!(
                max_raw_step <= 256,
                "{shape:?} dim undithered falloff step {max_raw_step}/256 > 1/255"
            );
            // With 8x8 Bayer dither, adjacent pixels can flip by one extra rounding bit (<= 2).
            let dim = paint(&field, &drawn, 255);
            let dim_step = max_neighbour_step(&dim);
            assert!(
                dim_step <= 2,
                "{shape:?} dim dithered falloff has neighbour step {dim_step} > 2/255"
            );
            let default = make_light(shape, 16.0 / 9.0, 1.0).frame(0.0);
            let default_step = max_neighbour_step(&default);
            eprintln!(
                "{shape:?}: dim raw_step={max_raw_step}/256 dither_step={dim_step}/255 default_step={default_step}/255"
            );
            // At full brightness, intentional shade cones and top edges (TableLamp ~7/255,
            // PictureLight ~15/255 on a 312-px-tall grid) slope faster than the dim falloff,
            // which is not 8-bit banding (strictly checked above via max_raw_step <= 256 and
            // dim_step <= 2).
            assert!(
                default_step <= 20,
                "{shape:?} default falloff jumped {default_step}/255 between neighbours"
            );
        }
    }

    #[test]
    fn every_light_dims_warmer_in_rendered_pixels() {
        for shape in LightShape::OFFERED {
            let full = peak_pixel(&make_light(shape, 16.0 / 9.0, 1.0).frame(0.0));
            let dim = peak_pixel(&make_light(shape, 16.0 / 9.0, 0.25).frame(0.0));
            assert!(
                dim[0] < full[0] && dim[0] > 20,
                "{shape:?} full={full:?} dim={dim:?}"
            );
            let ratio = |px: [u8; 3], ch: usize| f64::from(px[ch]) / f64::from(px[0]);
            assert!(
                ratio(dim, 1) < ratio(full, 1),
                "{shape:?} green/red did not warm when dimmed: full={full:?} dim={dim:?}"
            );
            assert!(
                ratio(dim, 2) < ratio(full, 2),
                "{shape:?} blue/red did not warm when dimmed: full={full:?} dim={dim:?}"
            );
        }
    }

    /// 1080p frame-time check for all 5 lamps (`side = 1440` at `16:9` yields exact `1920x1080`).
    /// Run with: `cargo test -p lumap-sources --release --lib -- frame_time_at_1080p --ignored --nocapture`
    #[test]
    #[ignore = "1080p timing check; run in release with --ignored --nocapture"]
    fn frame_time_at_1080p() {
        for shape in LightShape::OFFERED {
            let settings = LightSettings::new(shape);
            let cold_start = Instant::now();
            let field = Field::new(settings, Some(16.0 / 9.0), &[], 1440);
            let cold_field_ms = cold_start.elapsed().as_secs_f64() * 1000.0;
            assert_eq!((field.width, field.height), (1920, 1080));

            let mut light = ShapedLight::with_side(settings, [1.0; 4], 1440);
            light.set_aspect(Some(16.0 / 9.0));
            let life = shape.life(0.0, false);
            let drawn = Drawn {
                table: light.table(life.level),
                drift: [life.dx, life.dy],
            };
            let frames = 10_u32;
            let warm_start = Instant::now();
            for _ in 0..frames {
                let frame = paint(&field, &drawn, 255);
                assert_eq!((frame.width, frame.height), (1920, 1080));
            }
            let warm_ms = warm_start.elapsed().as_secs_f64() * 1000.0 / f64::from(frames);
            eprintln!("{shape:?} 1920x1080: field={cold_field_ms:.2} ms warm={warm_ms:.2} ms");
            #[cfg(not(debug_assertions))]
            assert!(
                warm_ms <= 8.0,
                "{shape:?} 1080p warm frame took {warm_ms:.2} ms (ceiling 8 ms)"
            );
        }
    }
}
