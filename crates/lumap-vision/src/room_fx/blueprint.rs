//! Blueprint: the room redraws itself as a draughtsman's drawing. A pen runs along every real
//! edge the scan found, line after line, the way a hand would draw them (along each line,
//! then over to the nearest next one); once a shelf is drawn its construction lines shoot out
//! past both its ends across the whole wall, a dimension line with ticks stands over it, the
//! corners get a ring and a cross, and what stands off the wall is hatched, closer for what
//! stands further out. Every located controller is measured too: a target mark in its light
//! bar's colour, and a dimension line from it to the nearest real edge. Then the pen goes back over it all and lifts the drawing off again.
//!
//! The order the pen draws in is worked out once per scan (the shortest way along the lines
//! from where the drawing starts, a leap through the air costing more than a run along a
//! line), so a frame only compares each drawn pixel's time with the pen's.

use super::light_kit::{fits, tinted, unit, Drive};
use super::wonder_kit::{bar_colour, finish, Moments, Wonder};
use crate::image::Rgba;
use crate::paint::light;
use crate::room_fields::RoomFields;
use lumap_core::geom::Vec2;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// How much a pixel of air costs the pen to cross, against 1 for a pixel of line.
const AIR: f32 = 2.5;
/// The pen runs this share of the frame's shorter side a second.
const PEN_SPEED: f32 = 0.5;
/// Seconds the finished drawing stays before the pen lifts it off.
const HOLD: f32 = 25.0;
/// Seconds the wall stays bare before the next drawing.
const BARE: f32 = 3.0;
/// The ink of a blueprint.
const INK: [f32; 3] = [0.55, 0.82, 1.0];
/// Not on a line, in the frame's index.
const NONE: u32 = u32::MAX;

/// A straight mark the drawing adds once the line it belongs to is drawn: a construction
/// line, a dimension line, a tick.
#[derive(Debug, Clone, Copy)]
struct Mark {
    from: [f32; 2],
    to: [f32; 2],
    /// When the pen reaches it, in pixels of drawing.
    at: f32,
    /// How bright, 0 to 1.
    ink: f32,
    /// Drawn dashed.
    dashed: bool,
}

/// A room being drawn as a blueprint. Made once per scan; a frame allocates nothing.
#[derive(Debug, Clone)]
pub struct Blueprint {
    width: u32,
    height: u32,
    /// Every pixel on a line, and when the pen reaches it (pixels of drawing).
    lines: Vec<(u32, f32)>,
    /// Hatched pixels over what stands off the wall, when the pen reaches each and how dark.
    hatch: Vec<(u32, f32, f32)>,
    marks: Vec<Mark>,
    /// The corners, ringed, and when the pen reaches each.
    corners: Vec<([f32; 2], f32)>,
    /// When the pen finishes the drawing.
    last: f32,
    /// The drawing's own clock, in seconds since it started.
    clock: f32,
    /// A beat's flash on the marks, dying away.
    flash: f32,
    moments: Moments,
}

/// When the pen reaches every pixel of `on` (the pixels on a line, by their places in the
/// frame), starting from `origin`: the shortest way along the lines, a leap costing [`AIR`]
/// times as much a pixel. `index` gives each frame pixel's place in `on`, or [`NONE`].
fn pen_order(on: &[u32], index: &[u32], size: (u32, u32), origin: [f32; 2]) -> Vec<f32> {
    let (w, h) = (size.0 as usize, i64::from(size.1));
    let mut arrival = vec![f32::MAX; on.len()];
    let mut queue = BinaryHeap::new();
    for (s, &i) in on.iter().enumerate() {
        let (x, y) = ((i as usize % w) as f32 + 0.5, (i as usize / w) as f32 + 0.5);
        let leap = AIR * (x - origin[0]).hypot(y - origin[1]);
        arrival[s] = leap;
        queue.push(Reverse((leap.to_bits(), s as u32)));
    }
    let wi = w as i64;
    while let Some(Reverse((bits, s))) = queue.pop() {
        let d = f32::from_bits(bits);
        if d > arrival[s as usize] {
            continue;
        }
        let i = on[s as usize] as usize;
        let (x, y) = ((i % w) as i64, (i / w) as i64);
        for (dx, dy) in [
            (1, 0),
            (-1, 0),
            (0, 1),
            (0, -1),
            (1, 1),
            (1, -1),
            (-1, 1),
            (-1, -1),
        ] {
            let (nx, ny) = (x + dx, y + dy);
            if nx < 0 || ny < 0 || nx >= wi || ny >= h {
                continue;
            }
            let t = index[(ny * wi + nx) as usize];
            if t == NONE {
                continue;
            }
            let step = if dx != 0 && dy != 0 {
                std::f32::consts::SQRT_2
            } else {
                1.0
            };
            let nd = d + step;
            if nd < arrival[t as usize] {
                arrival[t as usize] = nd;
                queue.push(Reverse((nd.to_bits(), t)));
            }
        }
    }
    arrival
}

impl Blueprint {
    /// The blueprint of `fields`. It is the same every time, whatever the seed.
    #[must_use]
    pub fn new(fields: &RoomFields, _seed: u32) -> Self {
        let (w, h) = (fields.width, fields.height);
        let mut out = Self {
            width: w,
            height: h,
            lines: Vec::new(),
            hatch: Vec::new(),
            marks: Vec::new(),
            corners: Vec::new(),
            last: 0.0,
            clock: 0.0,
            flash: 0.0,
            moments: Moments::default(),
        };
        if !fits(fields, w, h) || w == 0 || h == 0 {
            return out;
        }
        let n = w as usize * h as usize;
        let mut index = vec![NONE; n];
        let mut on = Vec::new();
        for (i, slot) in index.iter_mut().enumerate() {
            if fields.edge_dt.data[i] < 0.75 || fields.steps_proj.data[i] > 0.5 {
                *slot = on.len() as u32;
                on.push(i as u32);
            }
        }
        // The drawing starts at the first corner, else at the top left.
        let origin = fields.anchors.corners.first().map_or([0.0, 0.0], |c| c.at);
        let arrival = pen_order(&on, &index, (w, h), origin);
        out.last = arrival.iter().copied().fold(0.0, f32::max);
        out.lines = on.iter().copied().zip(arrival.iter().copied()).collect();
        let last = out.last;
        // When the pen reaches the line nearest `p`.
        let reach = |p: [f32; 2]| -> f32 {
            fields
                .nearest_edge(p)
                .and_then(|(q, _)| {
                    let (x, y) = (
                        q[0].clamp(0.0, w as f32 - 1.0),
                        q[1].clamp(0.0, h as f32 - 1.0),
                    );
                    let s = index[y as usize * w as usize + x as usize];
                    (s != NONE).then(|| arrival[s as usize])
                })
                .unwrap_or(last)
        };
        out.add_marks(fields, &reach);
        let short = w.min(h) as f32;
        for i in 0..n {
            let r = fields.relief.data[i];
            if r < 0.12 {
                continue;
            }
            let (x, y) = ((i % w as usize) as f32, (i / w as usize) as f32);
            let spacing = (6.0 - 3.5 * unit(r)).max(2.5);
            let on_hatch = ((x + y) / spacing).fract() < 0.22;
            let cross = r > 0.45 && ((x - y + short * 4.0) / spacing).fract() < 0.22;
            if on_hatch || cross {
                let at = reach([x + 0.5, y + 0.5]) + 6.0;
                out.hatch.push((i as u32, at, 0.25 + 0.3 * unit(r)));
            }
        }
        out
    }

    /// The construction lines, dimension lines and ticks of every rail, and the corners' rings.
    fn add_marks(&mut self, fields: &RoomFields, reach: &impl Fn([f32; 2]) -> f32) {
        let (w, h) = (self.width as f32, self.height as f32);
        let far = w + h;
        let short = w.min(h);
        for rail in fields.anchors.rails() {
            let len = rail.length();
            if len < 3.0 {
                continue;
            }
            let along = [(rail.b[0] - rail.a[0]) / len, (rail.b[1] - rail.a[1]) / len];
            let done = reach(rail.a).max(reach(rail.b));
            for (end, sign) in [(rail.a, -1.0), (rail.b, 1.0)] {
                let to = [
                    end[0] + along[0] * sign * far,
                    end[1] + along[1] * sign * far,
                ];
                self.marks.push(Mark {
                    from: end,
                    to,
                    at: done,
                    ink: 0.35,
                    dashed: true,
                });
            }
            // A dimension line over the rail, off its surface, with a tick at each end.
            let normal = if rail.normal == [0.0, 0.0] {
                [along[1], -along[0]]
            } else {
                rail.normal
            };
            let off = short * 0.06;
            let lift =
                |p: [f32; 2], k: f32| [p[0] + normal[0] * off * k, p[1] + normal[1] * off * k];
            self.marks.push(Mark {
                from: lift(rail.a, 1.0),
                to: lift(rail.b, 1.0),
                at: done + 4.0,
                ink: 0.6,
                dashed: false,
            });
            for end in [rail.a, rail.b] {
                self.marks.push(Mark {
                    from: lift(end, 0.3),
                    to: lift(end, 1.35),
                    at: done + 2.0,
                    ink: 0.6,
                    dashed: false,
                });
            }
        }
        for c in &fields.anchors.corners {
            self.corners.push((c.at, reach(c.at)));
        }
    }

    /// How far the pen has drawn, and how far it has lifted the drawing off again, in pixels
    /// of drawing, at the drawing's clock.
    fn pens(&self, speed: f32) -> (f32, f32) {
        let draw = (self.last + 12.0) / speed.max(1e-3);
        let t = self.clock;
        if t < draw + HOLD {
            (t * speed, 0.0)
        } else {
            (f32::MAX, (t - draw - HOLD) * speed * 1.5)
        }
    }

    /// The seconds one drawing takes from a bare wall to a bare wall.
    fn cycle(&self, speed: f32) -> f32 {
        let draw = (self.last + 12.0) / speed.max(1e-3);
        draw + HOLD + draw / 1.5 + BARE
    }

    /// How many pixels of line the drawing has.
    #[must_use]
    pub fn line_count(&self) -> usize {
        self.lines.len()
    }

    /// How many construction lines, dimension lines and ticks it adds.
    #[must_use]
    pub fn mark_count(&self) -> usize {
        self.marks.len()
    }

    /// Draws one straight mark, as far as the pen has reached along it.
    fn draw_mark(
        out: &mut Rgba,
        m: &Mark,
        (pen, gone): (f32, f32),
        (rgb, strength): ([f32; 3], f32),
    ) {
        if pen < m.at || gone > m.at {
            return;
        }
        let full = (m.to[0] - m.from[0]).hypot(m.to[1] - m.from[1]);
        // Construction lines shoot out fast once their line is drawn.
        let grown = ((pen - m.at) * 4.0).min(full);
        if grown <= 0.5 {
            return;
        }
        let k = grown / full.max(1e-3);
        let to = [
            m.from[0] + (m.to[0] - m.from[0]) * k,
            m.from[1] + (m.to[1] - m.from[1]) * k,
        ];
        let a = unit(m.ink * strength);
        let dashed = m.dashed;
        light::segment(
            out,
            Vec2::new(f64::from(m.from[0]), f64::from(m.from[1])),
            Vec2::new(f64::from(to[0]), f64::from(to[1])),
            1.0,
            true,
            |d, u| {
                let along = u * f64::from(grown);
                if dashed && (along / 6.0).fract() > 0.6 {
                    return [0.0; 4];
                }
                light::tint(rgb, a * light::glow(d, 0.6), 0.0)
            },
        );
    }
}

/// Measures every controller in the picture: a ringed cross on it and a line to the nearest
/// real edge, with a tick where it meets it, in the colour of its light bar.
fn measure_lamps(out: &mut Rgba, fields: &RoomFields, drive: &Drive<'_>, strength: f32) {
    let short = fields.width.min(fields.height) as f32;
    let ring = (short * 0.035).max(3.0);
    for l in drive.lamps.within(fields.width, fields.height).iter() {
        let rgb = bar_colour(l).unwrap_or(tinted(INK, drive.rgb(), 0.6));
        let at = Vec2::new(f64::from(l.pos[0]), f64::from(l.pos[1]));
        let a = unit(0.8 * strength);
        light::radial(out, at, f64::from(ring) + 3.0, |d, o| {
            let on_ring = (1.0 - (d as f32 - ring).abs()).max(0.0);
            let on_cross = if o.x.abs() < 0.6 || o.y.abs() < 0.6 {
                0.8
            } else {
                0.0
            };
            light::tint(rgb, a * on_ring.max(on_cross), 0.0)
        });
        let Some((edge, _)) = fields.nearest_edge(l.pos) else {
            continue;
        };
        let (dx, dy) = (edge[0] - l.pos[0], edge[1] - l.pos[1]);
        let len = dx.hypot(dy);
        if len < ring + 2.0 {
            continue;
        }
        let (ux, uy) = (dx / len, dy / len);
        let mut line = |a: [f32; 2], b: [f32; 2], ink: f32| {
            light::segment(
                out,
                Vec2::new(f64::from(a[0]), f64::from(a[1])),
                Vec2::new(f64::from(b[0]), f64::from(b[1])),
                1.0,
                true,
                |d, _| light::tint(rgb, unit(ink * strength) * light::glow(d, 0.6), 0.0),
            );
        };
        line([l.pos[0] + ux * ring, l.pos[1] + uy * ring], edge, 0.7);
        let tick = ring * 0.6;
        line(
            [edge[0] - uy * tick, edge[1] + ux * tick],
            [edge[0] + uy * tick, edge[1] - ux * tick],
            0.9,
        );
    }
}

impl Wonder for Blueprint {
    fn render(&mut self, out: &mut Rgba, fields: &RoomFields, drive: &Drive<'_>) {
        let (w, h) = (self.width, self.height);
        light::begin(out, w, h);
        if self.lines.is_empty() || !fits(fields, w, h) {
            finish(out, fields, drive);
            return;
        }
        let short = w.min(h) as f32;
        let speed = short * PEN_SPEED;
        let dt = drive.step();
        let now = self.moments.read(drive);
        // A beat hurries the pen on and makes the marks flash; a trigger starts a new drawing.
        if now.beat {
            self.clock += 0.15;
            self.flash = 1.0;
        }
        if now.pulled {
            self.clock = 0.0;
        }
        self.clock += dt;
        self.flash = (self.flash - dt * 2.0).max(0.0);
        if self.clock > self.cycle(speed) {
            self.clock = 0.0;
        }
        let (pen, gone) = self.pens(speed);
        let strength = drive.strength();
        let rgb = tinted(INK, drive.rgb(), 0.6);
        for &(i, at) in &self.lines {
            if at > pen || at < gone {
                continue;
            }
            let (x, y) = (i % w, i / w);
            // The pen's tip is white-hot where it is drawing now.
            let tip = unit(1.0 - (pen - at) / 8.0);
            let a = strength * (0.5 + 0.5 * tip);
            light::blend(
                out,
                i64::from(x),
                i64::from(y),
                light::tint(rgb, a, tip * 0.8),
            );
        }
        for &(i, at, ink) in &self.hatch {
            if at > pen || at < gone {
                continue;
            }
            let (x, y) = (i % w, i / w);
            let a = strength * ink;
            light::blend(out, i64::from(x), i64::from(y), light::tint(rgb, a, 0.0));
        }
        let marks_strength = strength * (1.0 + 0.6 * self.flash);
        for m in &self.marks {
            Self::draw_mark(out, m, (pen, gone), (rgb, marks_strength));
        }
        measure_lamps(out, fields, drive, marks_strength);
        for &(c, at) in &self.corners {
            if at > pen || at < gone {
                continue;
            }
            let ring = (short * 0.03).max(2.5);
            let a = unit(0.7 * marks_strength);
            light::radial(
                out,
                Vec2::new(f64::from(c[0]), f64::from(c[1])),
                f64::from(ring) + 3.0,
                |d, o| {
                    let on_ring = (1.0 - (d as f32 - ring).abs()).max(0.0);
                    let on_cross = if o.x.abs() < 0.6 || o.y.abs() < 0.6 {
                        0.8
                    } else {
                        0.0
                    };
                    light::tint(rgb, a * on_ring.max(on_cross), 0.0)
                },
            );
        }
        finish(out, fields, drive);
    }
}

#[cfg(test)]
#[path = "blueprint_tests.rs"]
mod tests;
