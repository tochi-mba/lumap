//! *Christmas room*: the room dresses itself in light. Strings of small lights run along its
//! real shelves, round its door and its picture frames and in soft curves between them;
//! garlands and icicles hang from the ledges and snow settles on them; and on the barest part
//! of the wall stands a tree, a star at its top.
//!
//! Every light also falls on the wall and on what stands beside it, so the snow, the needles
//! and the baubles are lit by the bulbs round them and by nothing else. The layout
//! (`plan`) is made once for a scan; a frame only says how bright each light is.
//!
//! The big moment (`moment`): dark for a breath, the star, the light down the tree and out
//! along every string, and gold snow.

#![allow(clippy::trivially_copy_pass_by_ref)]
mod canvas;
mod decor;
mod guests;
mod hands;
mod moment;
mod mood;
mod plan;
mod snow;
#[cfg(test)]
mod tests;
mod thicket;
mod tree;

pub use moment::Clock;

use super::fx_kit::{light_edges_near, Afterglow, FadeEnvelope};
use super::light_kit::{Drive, Rng};
use super::nature::apply_clutter_mask;
use super::wonder_kit::cap_out_rgb;
use super::Lamps;
use crate::image::{Gray, Rgba};
use crate::paint::light::{self, Bloom};
use crate::room_fields::RoomFields;
use canvas::{hash, scaled, times, Canvas, Rgb};
use decor::{Present, Shine, SHINES};
use guests::Guests;
use hands::Hands;
use lumap_core::project::{ChristmasLook, CHRISTMAS_SNOW};
use moment::{Timeline, Where};
use mood::Palette;
use plan::{Bulb, Plan};
use snow::{Snow, Snowlight};
use thicket::{Lighting, CHANNELS};
use tree::{Dressed, Nested};

/// How bright the room is held in the quiet hours, beside its usual light.
const QUIET: f32 = 0.35;
/// How strong the effect is at the intensity a new source has: there it is as it was painted.
const USUAL: f32 = 0.825;
/// Every how many lights one lights the room far round it, for all of them.
const EVERY: usize = 5;

/// What the evening is like, beside what drives any light effect.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Evening {
    /// How the room is dressed.
    pub look: ChristmasLook,
    /// The computer's clock; `None` when nobody says what time it is.
    pub clock: Option<Clock>,
    /// It is a quiet hour, or the room rests: only a glow, and nobody comes by.
    pub quiet: bool,
}

/// How bright a light is this frame: itself, its rare sparkle, and whether it has power.
#[derive(Debug, Clone, Copy, Default)]
struct Lit {
    steady: f32,
    spark: f32,
    power: f32,
}

impl Lit {
    fn shines(&self) -> f32 {
        self.steady * self.power
    }
}

/// A pixel of wire and how bright its string is.
#[derive(Debug, Clone, Copy)]
struct WirePixel {
    x: i32,
    y: i32,
    share: f32,
}

/// The room as it is dressed for one scan.
#[derive(Debug, Clone)]
struct Dressing {
    plan: Plan,
    wire: Vec<WirePixel>,
    tree: Option<Dressed>,
    greens: Vec<Dressed>,
    /// The light of every bulb: of the strings, of the tree, of each garland.
    strings_lit: Vec<Lit>,
    tree_lit: Vec<Lit>,
    greens_lit: Vec<Vec<Lit>>,
    /// The power on the tree, by the row of the frame.
    rows: Vec<f32>,
}

/// The effect and everything it keeps between frames, all made with the room.
#[derive(Debug, Clone)]
pub struct ChristmasRoom {
    seed: u32,
    canvas: Canvas,
    dressing: Dressing,
    /// What it was dressed for: with a tree, keeping off the clutter.
    asked: (bool, bool),
    snow: Snow,
    guests: Guests,
    hands: Hands,
    timeline: Timeline,
    afterglow: Afterglow,
    bloom: Bloom,
    fade: FadeEnvelope,
    nobody: Gray,
    /// How much the music chases along the strings, and how far it has run.
    chase: f32,
    chased: f64,
    /// How much snow lies on the needles.
    lies: f32,
    /// 1 awake, falling to [`QUIET`] in the quiet hours.
    awake: f32,
}

/// What the light of the lamps depends on in one frame.
struct Twinkle<'a> {
    t: f64,
    chase: f32,
    chased: f64,
    u: f32,
    /// How much snow lies, 1 as much as a show has that does not say.
    snow: f32,
    timeline: &'a Timeline,
}

impl Twinkle<'_> {
    /// The light number `i` of string `k`, at `at`.
    fn lit(&self, i: usize, k: usize, at: Where) -> Lit {
        let n = i as u32 * 7 + k as u32 * 1000;
        let phase = f64::from(hash(n, 1)) * std::f64::consts::TAU;
        let pace = f64::from(0.5 + 0.5 * hash(n, 2));
        let wave = |a: f64| a.sin() as f32;
        let breath = 0.80
            + 0.14 * wave(self.t * pace + phase)
            + 0.06 * wave(self.t * pace * 2.7 + 2.0 * phase);
        // The whole string swells and rests again, over most of a minute.
        let string = 1.0 + 0.10 * wave(self.t / (7.0 + (k % 5) as f64) + k as f64 * 1.7);
        let far = match at {
            Where::Tree(down) => down * 300.0,
            Where::String(far) => far / self.u,
        };
        let runs = 0.5 + 0.5 * wave(f64::from(far) / 22.0 - self.chased);
        let steady = breath * string * (1.0 - 0.66 * self.chase * (1.0 - runs));
        // Now and then one catches the eye, for a second or so.
        let turn = self.t / 2.8 + f64::from(hash(n, 3)) * 9.0;
        let into = turn.rem_euclid(1.0) as f32;
        let spark = if into < 0.45 && decor::chance(n, turn.floor()) < 0.07 {
            (std::f32::consts::PI * into / 0.45).sin().powi(2)
        } else {
            0.0
        };
        let at = match at {
            Where::Tree(_) => at,
            Where::String(far) => Where::String((far / self.u).min(1_250.0)),
        };
        Lit {
            steady,
            spark,
            power: self.timeline.power(hash(n, 11), at),
        }
    }
}

/// The mean light of each group of `lights`, without the power on them.
fn mean(lights: &[Nested], lit: &[Lit]) -> [f32; CHANNELS] {
    let (mut sum, mut n) = ([0.0f32; CHANNELS], [0.0f32; CHANNELS]);
    for (l, v) in lights.iter().zip(lit) {
        sum[l.bulb.channel] += v.steady;
        n[l.bulb.channel] += 1.0;
    }
    std::array::from_fn(|i| sum[i] / n[i].max(1.0))
}

impl Dressing {
    fn new(canvas: &Canvas, fields: &RoomFields, asked: (bool, bool), seed: u32) -> Self {
        let plan = Plan::new(fields, asked.0, asked.1);
        let mut rng = Rng::new(seed);
        let greens: Vec<Dressed> = plan
            .greens
            .iter()
            .map(|g| Dressed::garland(canvas, &mut rng, g, plan.heart))
            .collect();
        let tree = plan.spot.map(|s| Dressed::tree(canvas, &mut rng, &s));
        let mut wire = Vec::new();
        for w in &plan.wires {
            let long = plan::length(&w.line);
            for k in 0..long.ceil().max(0.0) as usize {
                let (p, _) = plan::along(&w.line, k as f32);
                let (x, y) = (p[0].floor() as i32, p[1].floor() as i32);
                if x >= 0 && y >= 0 && x < canvas.w && y < canvas.h {
                    let share = w.share;
                    wire.push(WirePixel { x, y, share });
                }
            }
        }
        Self {
            strings_lit: vec![Lit::default(); plan.bulbs.len()],
            tree_lit: vec![Lit::default(); tree.as_ref().map_or(0, |t| t.lights.len())],
            greens_lit: greens
                .iter()
                .map(|g| vec![Lit::default(); g.lights.len()])
                .collect(),
            rows: vec![1.0; canvas.h.max(0) as usize],
            plan,
            wire,
            tree,
            greens,
        }
    }

    /// Says how bright every light is, and lights the wall round it.
    fn light_up(&mut self, on: &mut Canvas, twinkle: &Twinkle<'_>, c: &Palette) {
        let u = on.u;
        // Near a light by itself, and far round it one for several.
        let glow = |on: &mut Canvas, i: usize, b: &Bulb, v: f32, [near, wide]: [[f32; 2]; 2]| {
            let light = c.lights[b.channel];
            on.glow(b.at, light, near[0] * v, near[1] * u);
            if i % EVERY == EVERY / 2 {
                on.glow(b.at, light, wide[0] * EVERY as f32 * v, wide[1] * u);
            }
        };
        for (i, (b, lit)) in self
            .plan
            .bulbs
            .iter()
            .zip(&mut self.strings_lit)
            .enumerate()
        {
            *lit = twinkle.lit(i, 1, Where::String(b.far));
            lit.steady *= b.share;
            glow(on, i, b, lit.shines(), [[0.075, 13.0], [0.0085, 34.0]]);
        }
        for (k, (g, lit)) in self.greens.iter().zip(&mut self.greens_lit).enumerate() {
            for (i, (n, lit)) in g.lights.iter().zip(lit).enumerate() {
                *lit = twinkle.lit(i, 2 + k, Where::String(n.bulb.far));
                glow(on, i, &n.bulb, lit.shines(), [[0.055, 14.0], [0.008, 34.0]]);
            }
        }
        if let Some(tree) = &self.tree {
            for (i, (n, lit)) in tree.lights.iter().zip(&mut self.tree_lit).enumerate() {
                *lit = twinkle.lit(i, 0, Where::Tree(n.bulb.far));
                glow(
                    on,
                    i,
                    &n.bulb,
                    lit.shines(),
                    [[0.026, 24.0], [0.0055, 52.0]],
                );
            }
            let star = twinkle.timeline.star();
            on.glow(self.plan.heart, c.star, 0.26 * star, 28.0 * u);
            on.glow(self.plan.heart, c.star, 0.06 * star, 70.0 * u);
        }
    }

    /// Draws the wire of every string, by what light falls on it.
    fn wires(&self, on: &mut Canvas, own: f32) {
        for w in &self.wire {
            let light = on.light_at(w.x as f32, w.y as f32);
            let c = [0.012, 0.045, 0.020];
            let c: Rgb = std::array::from_fn(|i| (c[i] * own + 0.22 * light[i]) * w.share);
            on.at_least(w.x, w.y, c);
        }
    }

    /// Draws the lights of the strings: those on real edges, or those in the air.
    fn strings(&self, on: &mut Canvas, c: &Palette, edge: bool) {
        for (b, lit) in self.plan.bulbs.iter().zip(&self.strings_lit) {
            if b.edge == edge {
                shine(on, b, lit, c, 1.0);
            }
        }
    }

    /// Draws the garlands and the wreath.
    fn greens(&self, on: &mut Canvas, c: &Palette, own: f32, snow: f32) {
        for (g, lit) in self.greens.iter().zip(&self.greens_lit) {
            let bright = mean(&g.lights, lit);
            let on_now = lit.iter().map(|l| l.power).sum::<f32>() / lit.len().max(1) as f32;
            let light = Lighting {
                groups: std::array::from_fn(|i| scaled(c.lights[i], 2.3 * bright[i] * on_now)),
                star: [0.0; 3],
                needle: c.needle,
                own: scaled(c.own, own),
                frost: scaled(c.snow, 0.07 * c.frost * own * snow),
                frosted: 0.34 * c.frost * snow,
                rows: None,
            };
            g.needles.draw(on, &light);
            for at in &g.berries {
                decor::berries(on, *at, c.berry, own);
            }
            for (n, lit) in g.lights.iter().zip(lit) {
                shine(on, &n.bulb, lit, c, n.shows);
            }
        }
        for (at, size) in &self.plan.bows {
            decor::bow(on, *at, *size, c.bow, own);
        }
    }

    /// Draws the tree, its baubles, the star and the presents, one of them `hop` off the floor.
    fn tree(&mut self, on: &mut Canvas, c: &Palette, now: &Twinkle<'_>, hop: f32) {
        let (own, snow) = (now.timeline.dusk(), now.snow);
        let (Some(tree), Some(spot)) = (&self.tree, self.plan.spot) else {
            return;
        };
        let u = on.u;
        for (y, row) in self.rows.iter_mut().enumerate() {
            let down = ((y as f32 - spot.top) / spot.tall / 0.85).clamp(0.0, 1.05);
            *row = now.timeline.power(0.45, Where::Tree(down));
        }
        let row = |y: f32| {
            let last = self.rows.len().saturating_sub(1);
            let row = self.rows.get((y.max(0.0) as usize).min(last));
            row.copied().unwrap_or(1.0)
        };
        let base = spot.top + spot.tall;
        let foot = row(base - 6.0 * u);
        floor(
            on,
            [spot.x, base],
            spot.half,
            scaled(c.lights[0], 0.24 * foot),
        );
        let bright = mean(&tree.lights, &self.tree_lit);
        let star = now.timeline.star();
        // Each group of lights swells a little on its own, so the light wanders over the tree.
        let sway =
            |i: usize| 1.0 + 0.13 * (now.t / (11.0 + 3.0 * i as f64) + i as f64).sin() as f32;
        let light = Lighting {
            groups: std::array::from_fn(|i| scaled(c.lights[i], 2.5 * bright[i] * sway(i))),
            star: scaled(c.star, 2.3 * star),
            needle: c.needle,
            own: scaled(c.own, own),
            frost: scaled(c.snow, 0.07 * c.frost * own * snow),
            frosted: 0.34 * c.frost * snow,
            rows: Some(&self.rows),
        };
        tree.needles.draw(on, &light);
        for (n, lit) in tree.lights.iter().zip(&self.tree_lit) {
            shine(on, &n.bulb, lit, c, n.shows);
        }
        for b in &tree.baubles {
            let shines: [Shine; SHINES] = std::array::from_fn(|k| {
                let Some((n, lit)) = tree.lights.get(b.sees[k]).zip(self.tree_lit.get(b.sees[k]))
                else {
                    return Shine::default();
                };
                Shine {
                    at: [n.bulb.at[0], n.bulb.at[1], n.z],
                    light: scaled(c.lights[n.bulb.channel], lit.shines()),
                }
            });
            let lit = 0.04 + 0.96 * row(b.at[1]).min(1.0);
            decor::bauble(on, b.at, b.r, c.baubles[b.kind], &shines, lit);
        }
        decor::star(on, self.plan.heart, c.star, star, now.t);
        let size = spot.half / 93.0;
        let places = [(-0.60, 31.0, 21.0), (0.58, 25.0, 27.0), (-0.12, 20.0, 14.0)];
        for (i, ((across, wide, high), (paper, ribbon))) in
            places.into_iter().zip(c.presents).enumerate()
        {
            let present = Present {
                at: [spot.x + across * spot.half, base + 3.0 * u],
                wide: wide * size,
                high: high * size,
                paper,
                ribbon,
            };
            let hop = if i == 1 { hop } else { 0.0 };
            decor::present(on, &present, 0.12 + 0.88 * foot.min(1.0), hop);
        }
    }
}

/// Draws bulb `b`; `shows` is how much of it stands clear of the needles.
fn shine(on: &mut Canvas, b: &Bulb, lit: &Lit, c: &Palette, shows: f32) {
    let light = c.lights[b.channel];
    let clear = 0.10 + 0.90 * shows;
    let spark = lit.spark * lit.power.min(1.0) * b.share;
    let much = (0.86 * lit.shines() + 0.8 * spark) * clear;
    decor::bulb(on, b.at, light, much, b.size);
    if spark > 0.3 && shows > 0.5 {
        decor::glint(on, b.at, light, 0.55 * spark, 7.0 * on.u);
    }
}

/// The light the tree throws on the floor at `at`, and its trunk.
fn floor(on: &mut Canvas, at: plan::P2, half: f32, c: Rgb) {
    let u = on.u;
    let (rx, ry) = (half * 1.25, 9.0 * u);
    on.each([at[0], at[1] + 2.0 * u], rx, ry, |on, dx, dy, i| {
        let q = 1.0 - (dx / rx).hypot(dy / ry);
        if q > 0.0 {
            on.add(i, scaled(c, q * q.sqrt()));
        }
    });
    let wide = 3.2 * u;
    on.each([at[0], at[1] - 5.0 * u], wide, 8.0 * u, |on, dx, _, i| {
        let bark = scaled([0.9, 0.65, 0.5], 0.8 - 0.5 * dx / wide);
        on.over(i, 1.0, times(c, bark));
    });
}

impl ChristmasRoom {
    /// The room of `fields`, dressed. The same seed dresses it the same way.
    #[must_use]
    pub fn new(fields: &RoomFields, look: &ChristmasLook, clutter: bool, seed: u32) -> Self {
        let canvas = Canvas::new(fields);
        let asked = (look.tree, clutter);
        let dressing = Dressing::new(&canvas, fields, asked, seed);
        let size = (canvas.w as f32, canvas.h as f32);
        Self {
            seed,
            snow: Snow::new(&dressing.plan.ledges, size, canvas.u, seed ^ 0x5A0),
            guests: Guests::new(seed ^ 0x6E57),
            hands: Hands::new(),
            timeline: Timeline::new(u64::from(seed)),
            afterglow: Afterglow::new(fields.width, fields.height),
            bloom: Bloom::default(),
            fade: FadeEnvelope::started(),
            nobody: Gray::new(fields.width, fields.height),
            chase: 0.0,
            chased: 0.0,
            lies: 1.0,
            awake: 1.0,
            canvas,
            dressing,
            asked,
        }
    }

    /// Draws one frame into `out`, straight alpha on true black.
    pub fn render(
        &mut self,
        out: &mut Rgba,
        fields: &RoomFields,
        drive: &Drive<'_>,
        evening: &Evening,
    ) {
        let (w, h) = (fields.width, fields.height);
        light::begin(out, w, h);
        if w == 0 || h == 0 {
            return;
        }
        let look = evening.look.sane();
        if (self.canvas.w, self.canvas.h) != (w as i32, h as i32) {
            *self = Self::new(fields, &look, drive.respect_clutter, self.seed);
        }
        let asked = (look.tree, drive.respect_clutter);
        if asked != self.asked {
            // Only what hangs in the room changes: the lights stay on.
            self.dressing = Dressing::new(&self.canvas, fields, asked, self.seed);
            self.asked = asked;
        }
        let lamps = drive.lamps.within(w, h);
        self.step(drive, evening, &look, &lamps);
        let colours = Palette::of(look.mood, drive.rgb());
        self.paint(&colours, drive, &lamps);
        let much = (drive.strength() / USUAL).min(1.2) * self.awake;
        self.canvas.write(out, much);
        for l in lamps.iter() {
            let c = [l.rgb[0], l.rgb[1], l.rgb[2], 0.7 * much.min(1.0)];
            let u = self.canvas.u;
            light_edges_near(out, fields, l.pos, c, 34.0 * u, 1.5 * u);
            if l.trigger > 0.6 {
                // The edges round a bauble just hung cool down after.
                light_edges_near(&mut self.afterglow, fields, l.pos, c, 62.0 * u, 2.0 * u);
            }
        }
        self.afterglow.draw(out);
        self.bloom.finish(out, 1.0);
        cap_out_rgb(out);
        apply_clutter_mask(out, fields, drive.respect_clutter);
        self.fade.apply(out);
    }

    /// Moves everything on to this frame.
    fn step(&mut self, drive: &Drive<'_>, evening: &Evening, look: &ChristmasLook, lamps: &Lamps) {
        let (dt, u, quiet) = (drive.step(), self.canvas.u, evening.quiet);
        self.fade.step(dt, true);
        let size = (self.canvas.w as f32, self.canvas.h as f32);
        self.afterglow.fade(dt, 0.7);
        self.timeline.step(dt, drive.hit(), evening.clock, quiet);
        let toward = if quiet { QUIET } else { 1.0 };
        self.awake += (toward - self.awake) * (1.0 - (-dt / 2.0).exp());
        let heard = if quiet {
            0.0
        } else {
            (drive.audio * 2.5).clamp(0.0, 1.0)
        };
        let slow = if heard > self.chase { 0.4 } else { 3.0 };
        self.chase += (heard - self.chase) * (1.0 - (-dt / slow).exp());
        // On a beat the chase takes a quicker step.
        let beat = if quiet {
            0.0
        } else {
            drive.raw_beat.clamp(0.0, 1.0)
        };
        self.chased += f64::from(dt * (1.8 + 4.5 * beat * self.chase));
        self.lies = (look.snow / CHRISTMAS_SNOW).min(1.4);
        self.snow.step(dt, look.snow, size, u, self.timeline.gold());
        let plan = &self.dressing.plan;
        let may = look.visitors && !quiet && self.timeline.calm();
        self.guests
            .step(dt, may, &plan.ledges, plan.spot.is_some(), u);
        let (snow, guests) = (&mut self.snow, &mut self.guests);
        self.hands.step(dt, lamps, &plan.bulbs, u, |at| {
            snow.shake(at, 40.0 * u, u);
            guests.startle(at, 90.0 * u);
        });
    }

    /// Draws everything, the far first.
    fn paint(&mut self, c: &Palette, drive: &Drive<'_>, lamps: &Lamps) {
        let on = &mut self.canvas;
        let dressing = &mut self.dressing;
        let now = Twinkle {
            t: drive.clock(),
            chase: self.chase,
            chased: self.chased,
            u: on.u,
            snow: self.lies,
            timeline: &self.timeline,
        };
        let own = self.timeline.dusk();
        let snowlight = Snowlight {
            c: c.snow,
            own,
            gold: self.timeline.gold(),
        };
        let people = drive
            .people_at(on.w as u32, on.h as u32)
            .unwrap_or(&self.nobody);
        on.clear();
        dressing.light_up(on, &now, c);
        self.hands.glow(on, lamps, own);
        on.wall();
        self.snow.flakes(on, &snowlight, false, people);
        let plan = &dressing.plan;
        self.guests.far(on, &plan.frames, &plan.ledges, now.t);
        dressing.wires(on, own);
        dressing.strings(on, c, false);
        let hop = self.guests.hop(on.u);
        dressing.tree(on, c, &now, hop);
        for ice in &dressing.plan.ice {
            decor::icicle(on, ice, c.ice, own, now.t);
        }
        dressing.greens(on, c, own, now.snow);
        self.snow.drifts(on, &snowlight, now.t);
        dressing.strings(on, c, true);
        let (bulbs, lit) = (&dressing.plan.bulbs, &dressing.strings_lit);
        let light = |i: usize| scaled(c.lights[bulbs[i].channel], lit[i].shines());
        self.hands.baubles(on, bulbs, light, 0.25 + 0.75 * own);
        self.guests.near(on, own);
        Hands::lamps(on, lamps, now.t);
        self.snow.flakes(on, &snowlight, true, people);
    }

    /// What it holds, in all its pools and buffers: the same however long it runs.
    #[must_use]
    pub fn capacity(&self) -> usize {
        self.canvas.capacity()
            + self.snow.capacity()
            + self.hands.capacity()
            + self.afterglow.capacity()
            + self.dressing.wire.capacity()
    }
}
