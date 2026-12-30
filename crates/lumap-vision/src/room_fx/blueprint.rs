//! Blueprint: the room redraws itself as a draughtsman's drawing. A glowing pen races along
//! every real edge the scan found, line after line, the way a hand would draw them (along each
//! line, then over to the nearest next one). Once a shelf is drawn its construction lines
//! shoot out past both its ends across the whole wall, a dimension line with arrows stands
//! over it with its length in the picture's own pixels, the corners get a ring and a cross,
//! small handwritten notes say what is what, and what stands off the wall is shaded.
//!
//! When the last line is drawn the drawing lights up and unfolds: everything the scan saw
//! stand off the wall comes out of it toward you, further the more it stands out, and turns
//! slowly in the air on lines from its own outline. Then it folds away, and the pen lifts the
//! drawing off again. It takes about half a minute, over and over; a trigger starts it again.
//!
//! Every located controller is measured too: a target mark in its light bar's colour with its
//! number, and a dimension line from it to the nearest real edge.
//!
//! The order the pen draws in is worked out once per scan (the shortest way along the lines
//! from where the drawing starts, a leap through the air costing more than a run along a
//! line), so a frame only compares each drawn pixel's time with the pen's.

#![allow(clippy::needless_range_loop)]
mod letters;

use super::fx_kit::FadeEnvelope;
use super::light_kit::{fits, tinted, unit, Drive};
use super::wonder_kit::{
    bar_colour, between, ease, finish, finish_glowing_faded, hot_line, occluders, v2, Hot, Moments,
    Wonder,
};
use crate::image::Rgba;
use crate::paint::light::{self, Bloom};
use crate::room_fields::RoomFields;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// How much a pixel of air costs the pen to cross, against 1 for a pixel of line.
const AIR: f32 = 2.5;
/// Seconds the whole drawing takes, however much there is to draw.
const DRAW: f32 = 10.0;
/// The slowest the pen runs: this share of the frame's shorter side a second.
const PEN_SPEED: f32 = 0.35;
/// Seconds the finished drawing takes to unfold, stays out, and takes to fold away again.
const UNFOLD: f32 = 1.4;
const OUT: f32 = 8.0;
const FOLD: f32 = 1.6;
/// Seconds the pen takes to lift the drawing off, and the wall stays bare before the next.
const LIFT: f32 = 4.0;
const BARE: f32 = 1.5;
/// How far something standing fully off the wall comes out, as a share of its distance from
/// where you look from.
const DEPTH: f32 = 0.3;
/// The ink of a blueprint.
const INK: [f32; 3] = [0.3, 0.68, 1.0];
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
    /// An arrow at each end.
    arrows: bool,
}

/// A handwritten note.
#[derive(Debug, Clone)]
struct Note {
    text: String,
    /// Its top left.
    at: [f32; 2],
    /// When the pen reaches it.
    when: f32,
}

/// A pixel of a line: its place in the frame, when the pen reaches it and how much of the
/// line's width covers it.
#[derive(Debug, Clone, Copy)]
struct Inked {
    i: u32,
    at: f32,
    ink: f32,
}

/// A room being drawn as a blueprint. Made once per scan; a frame allocates nothing.
#[derive(Debug, Clone)]
pub struct Blueprint {
    width: u32,
    height: u32,
    lines: Vec<Inked>,
    /// How many pixels lie on the lines themselves.
    on_lines: usize,
    /// Shaded pixels over what stands off the wall.
    hatch: Vec<Inked>,
    marks: Vec<Mark>,
    notes: Vec<Note>,
    /// The corners, ringed, and when the pen reaches each.
    corners: Vec<([f32; 2], f32)>,
    /// The outline of what stands off the wall, and how far each pixel of it stands out.
    raised: Vec<([f32; 2], f32)>,
    /// The ones of `raised` a line is drawn from as they come out.
    struts: Vec<([f32; 2], f32)>,
    /// When the pen finishes the drawing.
    last: f32,
    /// The drawing's own clock, in seconds since it started.
    clock: f32,
    /// A beat's flash on the marks, dying away.
    flash: f32,
    moments: Moments,
    bloom: Bloom,
    fade: FadeEnvelope,
}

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

/// Keeps only 8-connected edge spans with at least `min_pixels`, dropping isolated decode specks.
fn filter_edge_specks(raw: &[bool], w: usize, h: usize, min_pixels: usize) -> (Vec<u32>, Vec<u32>) {
    let n = w * h;
    let mut visited = vec![false; n];
    let mut index = vec![NONE; n];
    let mut on = Vec::new();
    let mut stack = Vec::new();
    let mut comp = Vec::new();
    for start in 0..n {
        if !raw[start] || visited[start] {
            continue;
        }
        visited[start] = true;
        stack.push(start);
        comp.clear();
        while let Some(i) = stack.pop() {
            comp.push(i);
            let (x, y) = (i % w, i / w);
            for dy in -1isize..=1 {
                for dx in -1isize..=1 {
                    if dx == 0 && dy == 0 {
                        continue;
                    }
                    let (nx, ny) = (x as isize + dx, y as isize + dy);
                    if nx < 0 || ny < 0 || nx >= w as isize || ny >= h as isize {
                        continue;
                    }
                    let ni = ny as usize * w + nx as usize;
                    if raw[ni] && !visited[ni] {
                        visited[ni] = true;
                        stack.push(ni);
                    }
                }
            }
        }
        if comp.len() >= min_pixels {
            for &i in &comp {
                index[i] = on.len() as u32;
                on.push(i as u32);
            }
        }
    }
    (index, on)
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
            on_lines: 0,
            hatch: Vec::new(),
            marks: Vec::new(),
            notes: Vec::new(),
            corners: Vec::new(),
            raised: Vec::new(),
            struts: Vec::new(),
            last: 0.0,
            clock: 0.0,
            flash: 0.0,
            moments: Moments::default(),
            bloom: Bloom::default(),
            fade: FadeEnvelope::started(),
        };
        if !fits(fields, w, h) || w == 0 || h == 0 {
            return out;
        }
        let n = w as usize * h as usize;
        let has_unreached = fields.unreached_mask.data.len() == n;
        let has_creases = fields.crease_dt.data.len() == n;
        let raw: Vec<bool> = (0..n)
            .map(|i| {
                let is_edge = fields.edge_dt.data[i] < 0.75
                    || fields.steps_proj.data[i] > 0.5
                    || (has_creases && fields.crease_dt.data[i] < 0.75);
                is_edge && !(has_unreached && fields.unreached_mask.data[i] > 0.5)
            })
            .collect();
        let min_span = (w.min(h) as usize / 16).clamp(4, 16);
        let (index, on) = filter_edge_specks(&raw, w as usize, h as usize, min_span);
        // The drawing starts at the first corner, else at the top left.
        let origin = fields.anchors.corners.first().map_or([0.0, 0.0], |c| c.at);
        let arrival = pen_order(&on, &index, (w, h), origin);
        out.last = arrival.iter().copied().fold(0.0, f32::max);
        out.on_lines = on.len();
        let last = out.last;
        // When the pen reaches the line nearest `p`, or `None` if it was a dropped speck.
        let reach_kept = |p: [f32; 2]| -> Option<f32> {
            fields.nearest_edge(p).and_then(|(q, _)| {
                let (x, y) = (
                    q[0].clamp(0.0, w as f32 - 1.0),
                    q[1].clamp(0.0, h as f32 - 1.0),
                );
                let s = index[y as usize * w as usize + x as usize];
                (s != NONE).then(|| arrival[s as usize])
            })
        };
        let reach = |p: [f32; 2]| reach_kept(p).unwrap_or(last);
        // A line is as thick as a marker's, whatever the picture's size.
        let half = (out.px() * 1.1).max(0.6);
        for i in 0..n {
            if has_unreached && fields.unreached_mask.data[i] > 0.5 {
                continue;
            }
            let s = index[i];
            let off = fields.edge_dt.data[i];
            let (ink, at) = if s != NONE {
                (1.0, arrival[s as usize])
            } else if off < half + 1.0 {
                let p = [(i % w as usize) as f32 + 0.5, (i / w as usize) as f32 + 0.5];
                let Some(at) = reach_kept(p) else {
                    continue;
                };
                (unit(half + 1.0 - off), at)
            } else {
                continue;
            };
            out.lines.push(Inked {
                i: i as u32,
                at,
                ink,
            });
        }
        out.add_marks(fields, &reach);
        out.shade(fields, &reach);
        out.raise(fields, &on);
        out
    }

    /// One pixel of a frame 360 high, in this one's.
    fn px(&self) -> f32 {
        self.width.min(self.height) as f32 / 360.0
    }

    /// Shades what stands off the wall with clean slanted lines, fading in from its outline.
    fn shade(&mut self, fields: &RoomFields, reach: &impl Fn([f32; 2]) -> f32) {
        let spacing = (10.0 * self.px()).max(4.0);
        let wide = (1.1 * self.px()).max(0.8);
        let deep = 34.0 * self.px().max(0.3);
        let has_unreached = fields.unreached_mask.data.len() == fields.relief.data.len();
        for i in 0..fields.relief.data.len() {
            let r = fields.relief.data[i];
            let from_edge = fields.edge_dt.data[i];
            if r < 0.12
                || from_edge > deep
                || (has_unreached && fields.unreached_mask.data[i] > 0.5)
            {
                continue;
            }
            let (x, y) = (i as u32 % self.width, i as u32 / self.width);
            let along = (x as f32 + y as f32) / std::f32::consts::SQRT_2;
            let off = (along.rem_euclid(spacing) - spacing * 0.5).abs();
            let ink = unit(wide - off + 0.5) * (1.0 - from_edge / deep);
            if ink > 0.04 {
                let at = reach([x as f32 + 0.5, y as f32 + 0.5]) + 6.0;
                self.hatch.push(Inked {
                    i: i as u32,
                    at,
                    ink: ink * (0.35 + 0.25 * unit(r)),
                });
            }
        }
    }

    /// Finds the outline of what stands off the wall, for the drawing to unfold by.
    fn raise(&mut self, fields: &RoomFields, on: &[u32]) {
        let occ = occluders(fields);
        let top = occ.max().max(0.2);
        let (w, h) = (i64::from(self.width), i64::from(self.height));
        let look = (3.0 * self.px()).max(2.0) as i64;
        for &i in on {
            let (x, y) = (i64::from(i) % w, i64::from(i) / w);
            let mut most = 0.0f32;
            for (dx, dy) in [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, -1)] {
                let (nx, ny) = (x + dx * look, y + dy * look);
                if (0..w).contains(&nx) && (0..h).contains(&ny) {
                    most = most.max(occ.data[(ny * w + nx) as usize]);
                }
            }
            if most > 0.1 {
                let p = [x as f32 + 0.5, y as f32 + 0.5];
                self.raised.push((p, 0.35 + 0.65 * unit(most / top)));
            }
        }
        let apart = (26.0 * self.px()).max(7.0);
        for &(p, r) in &self.raised {
            let clear = |(q, _): &([f32; 2], f32)| (q[0] - p[0]).hypot(q[1] - p[1]) > apart;
            if self.struts.iter().all(clear) {
                self.struts.push((p, r));
            }
        }
    }

    /// The construction lines, dimension lines, ticks and notes of every rail, and the
    /// corners' rings.
    fn add_marks(&mut self, fields: &RoomFields, reach: &impl Fn([f32; 2]) -> f32) {
        let (w, h) = (self.width as f32, self.height as f32);
        let far = w + h;
        let short = w.min(h);
        let letter = self.letter();
        let min_len = (short * 0.04).max(4.0);
        for rail in fields.anchors.rails() {
            let len = rail.length();
            if len < min_len {
                continue;
            }
            let along = [(rail.b[0] - rail.a[0]) / len, (rail.b[1] - rail.a[1]) / len];
            let done = reach(rail.a).max(reach(rail.b));
            let mark = |from, to, at, ink| Mark {
                from,
                to,
                at,
                ink,
                dashed: false,
                arrows: false,
            };
            for (end, sign) in [(rail.a, -1.0), (rail.b, 1.0)] {
                let to = [
                    end[0] + along[0] * sign * far,
                    end[1] + along[1] * sign * far,
                ];
                self.marks.push(Mark {
                    dashed: true,
                    ..mark(end, to, done, 0.4)
                });
            }
            // A dimension line over the rail, off its surface on the open wall, with a tick at
            // each end.
            let candidate = if rail.normal == [0.0, 0.0] {
                [along[1], -along[0]]
            } else {
                rail.normal
            };
            let normal = fields
                .orient_outward(rail.at(0.5), candidate, short * 0.08)
                .0;
            let off = short * 0.075;
            let lift =
                |p: [f32; 2], k: f32| [p[0] + normal[0] * off * k, p[1] + normal[1] * off * k];
            self.marks.push(Mark {
                arrows: true,
                ..mark(lift(rail.a, 1.0), lift(rail.b, 1.0), done + 4.0, 0.85)
            });
            for end in [rail.a, rail.b] {
                self.marks
                    .push(mark(lift(end, 0.25), lift(end, 1.4), done + 2.0, 0.7));
            }
            let kind = if rail.is_level() { "SHELF" } else { "EDGE" };
            let text = format!("{kind} {} PX", len.round() as u32);
            let wide = letters::width(&text, letter);
            let over = lift(rail.at(0.5), 1.0);
            let at = [over[0] - wide * 0.5, over[1] - letter * 1.5];
            self.note(text, at, done + 6.0);
        }
        for (n, c) in fields.anchors.corners.iter().enumerate() {
            let when = reach(c.at);
            self.corners.push((c.at, when));
            let ring = self.ring();
            let at = [c.at[0] + ring * 1.3, c.at[1] + ring * 0.9];
            self.note(format!("CORNER {}", n + 1), at, when + 4.0);
        }
        self.add_crease_and_occluder_marks(fields, reach, min_len, far, short);
    }

    fn add_crease_and_occluder_marks(
        &mut self,
        fields: &RoomFields,
        reach: &impl Fn([f32; 2]) -> f32,
        min_len: f32,
        far: f32,
        short: f32,
    ) {
        for c in &fields.anchors.creases {
            let len = (c.b[0] - c.a[0]).hypot(c.b[1] - c.a[1]);
            if len < min_len {
                continue;
            }
            let along = [(c.b[0] - c.a[0]) / len, (c.b[1] - c.a[1]) / len];
            let done = reach(c.a).max(reach(c.b));
            let mark = |from, to, at, ink| Mark {
                from,
                to,
                at,
                ink,
                dashed: false,
                arrows: false,
            };
            for (end, sign) in [(c.a, -1.0), (c.b, 1.0)] {
                let to = [
                    end[0] + along[0] * sign * far,
                    end[1] + along[1] * sign * far,
                ];
                self.marks.push(Mark {
                    dashed: true,
                    ..mark(end, to, done, 0.35)
                });
            }
            let cand = if c.normal == [0.0, 0.0] {
                [along[1], -along[0]]
            } else {
                c.normal
            };
            let mid = between(c.a, c.b, 0.5);
            let normal = fields.orient_outward(mid, cand, short * 0.08).0;
            let off = short * 0.06;
            let lift = |p: [f32; 2]| [p[0] + normal[0] * off, p[1] + normal[1] * off];
            self.marks.push(Mark {
                arrows: true,
                ..mark(lift(c.a), lift(c.b), done + 4.0, 0.72)
            });
            let kind = if c.is_step { "STEP" } else { "CREASE" };
            let text = format!("{kind} {} PX", len.round() as u32);
            let wide = letters::width(&text, self.letter());
            let over = lift(mid);
            self.note(
                text,
                [over[0] - wide * 0.5, over[1] - self.letter() * 1.4],
                done + 6.0,
            );
        }
        let apart = (short * 0.04).max(4.0);
        for occ in fields.occluder_anchors(short * 0.06, 8) {
            if self
                .corners
                .iter()
                .all(|&(q, _)| (q[0] - occ.at[0]).hypot(q[1] - occ.at[1]) >= apart)
            {
                self.corners.push((occ.at, reach(occ.at)));
            }
        }
    }

    /// Adds a note, inside the picture, unless it would lie over another.
    fn note(&mut self, text: String, at: [f32; 2], when: f32) {
        let letter = self.letter();
        let wide = letters::width(&text, letter);
        let (w, h) = (self.width as f32, self.height as f32);
        if wide + 8.0 > w {
            return;
        }
        let at = [
            at[0].clamp(4.0, w - wide - 4.0),
            at[1].clamp(4.0, (h - letter - 4.0).max(4.0)),
        ];
        let over = |other: &Note| {
            let theirs = letters::width(&other.text, letter);
            at[0] < other.at[0] + theirs + letter
                && other.at[0] < at[0] + wide + letter
                && (at[1] - other.at[1]).abs() < letter * 1.6
        };
        if !self.notes.iter().any(over) {
            self.notes.push(Note { text, at, when });
        }
    }

    /// How high a letter is, and how wide a corner's ring.
    fn letter(&self) -> f32 {
        (13.0 * self.px()).max(5.0)
    }

    fn ring(&self) -> f32 {
        (12.0 * self.px()).max(2.5)
    }

    /// How fast the pen runs, in pixels a second.
    fn speed(&self) -> f32 {
        let least = self.width.min(self.height) as f32 * PEN_SPEED;
        ((self.last + 12.0) / DRAW).max(least).max(1.0)
    }

    /// The seconds the pen takes to draw it all.
    fn drawing(&self) -> f32 {
        (self.last + 12.0) / self.speed()
    }

    /// How far the pen has drawn, and how far it has lifted the drawing off again, in pixels
    /// of drawing, at the drawing's clock.
    fn pens(&self) -> (f32, f32) {
        let whole = self.drawing() + UNFOLD + OUT + FOLD;
        if self.clock < whole {
            (self.clock * self.speed(), 0.0)
        } else {
            let gone = (self.clock - whole) / LIFT;
            (f32::MAX, gone * (self.last + 13.0))
        }
    }

    /// The seconds one drawing takes from a bare wall to a bare wall.
    fn cycle(&self) -> f32 {
        self.drawing() + UNFOLD + OUT + FOLD + LIFT + BARE
    }

    /// How far the drawing has unfolded, 0 flat to 1 and a little over as it springs out.
    #[must_use]
    pub fn unfolded(&self) -> f32 {
        let t = self.clock - self.drawing();
        if t <= 0.0 {
            0.0
        } else if t < UNFOLD + OUT {
            let k = t / UNFOLD;
            // Out past where it stays, and back.
            1.0 - (-3.5 * k).exp() * (k * 5.0).cos()
        } else {
            1.0 - ease(UNFOLD + OUT, UNFOLD + OUT + FOLD, t)
        }
    }

    /// The flash as the last line is drawn, 1 dying away.
    fn lit_up(&self) -> f32 {
        let t = self.clock - self.drawing();
        if t < 0.0 {
            ease(-0.25, 0.0, t)
        } else {
            (-t * 1.6).exp()
        }
    }

    /// How many pixels of line the drawing has.
    #[must_use]
    pub fn line_count(&self) -> usize {
        self.on_lines
    }

    /// How many construction lines, dimension lines and ticks it adds.
    #[must_use]
    pub fn mark_count(&self) -> usize {
        self.marks.len()
    }

    /// What its notes say.
    pub fn notes(&self) -> impl Iterator<Item = &str> + '_ {
        self.notes.iter().map(|n| n.text.as_str())
    }

    /// The pen's hot line in the drawing's hand: how thick and how bright a mark is.
    fn hand(&self, light: f32) -> Hot {
        let px = self.px();
        Hot {
            core: (0.75 * px).max(0.45),
            halo: (2.2 * px).max(0.7),
            light,
        }
    }

    /// Draws one straight mark, as far as the pen has reached along it.
    fn draw_mark(&self, out: &mut Rgba, m: &Mark, pen: f32, rgb: [f32; 3], strength: f32) {
        let full = (m.to[0] - m.from[0]).hypot(m.to[1] - m.from[1]);
        // Construction lines shoot out fast once their line is drawn.
        let grown = ((pen - m.at) * 4.0).min(full);
        if grown <= 0.5 {
            return;
        }
        let hot = self.hand(m.ink * strength);
        let along = |k: f32| between(m.from, m.to, k / full.max(1e-3));
        if m.dashed {
            let (dash, gap) = (9.0 * self.px().max(0.5), 6.0 * self.px().max(0.5));
            // No further than the picture reaches.
            let inside = |p: [f32; 2]| {
                (0.0..=self.width as f32).contains(&p[0])
                    && (0.0..=self.height as f32).contains(&p[1])
            };
            let mut k = 0.0;
            while k < grown && inside(along(k)) {
                hot_line(out, along(k), along((k + dash).min(grown)), rgb, hot);
                k += dash + gap;
            }
            return;
        }
        hot_line(out, along(0.0), along(grown), rgb, hot);
        if m.arrows && grown >= full {
            arrow(
                out,
                along(full),
                along(0.0),
                9.0 * self.px().max(0.4),
                (rgb, hot),
            );
            arrow(
                out,
                along(0.0),
                along(full),
                9.0 * self.px().max(0.4),
                (rgb, hot),
            );
        }
    }

    /// Draws the lines and the shading, bright where the pen has just been.
    fn draw_ink(&self, out: &mut Rgba, (pen, gone): (f32, f32), rgb: [f32; 3], strength: f32) {
        let w = self.width;
        let place = |i: u32| (i64::from(i % w), i64::from(i / w));
        let tail = 0.35 * self.speed();
        let lit = self.lit_up();
        for l in &self.hatch {
            if l.at <= pen && l.at >= gone {
                let (x, y) = place(l.i);
                let a = strength * l.ink * (1.0 + lit);
                light::blend(out, x, y, light::tint(rgb, a, 0.0));
            }
        }
        for l in &self.lines {
            if l.at > pen || l.at < gone {
                continue;
            }
            let (x, y) = place(l.i);
            // White-hot where the pen is now, cooling along the line behind it.
            let hot = unit(1.0 - (pen - l.at) / tail).max(lit);
            let a = unit(strength * l.ink * (0.85 + 0.5 * hot));
            light::blend(out, x, y, light::tint(rgb, a, 0.9 * hot * hot));
        }
    }

    /// The glowing points of the pen where it is drawing now, or lifting the drawing off.
    fn draw_pen(&self, out: &mut Rgba, (pen, gone): (f32, f32), rgb: [f32; 3], strength: f32) {
        let now = if gone > 0.0 { gone } else { pen };
        let step = (self.speed() / 30.0).max(1.5);
        let size = f64::from((4.0 * self.px()).max(1.2));
        let mut tips = [[f32::MIN; 2]; 8];
        let mut count = 0;
        for l in &self.lines {
            if l.ink < 1.0 || l.at > now || l.at < now - step {
                continue;
            }
            let p = [
                (l.i % self.width) as f32 + 0.5,
                (l.i / self.width) as f32 + 0.5,
            ];
            let near = |q: &[f32; 2]| (q[0] - p[0]).hypot(q[1] - p[1]) < step * 3.0 + 4.0;
            if count == tips.len() || tips[..count].iter().any(near) {
                continue;
            }
            tips[count] = p;
            count += 1;
            light::radial_add(out, v2(p), size * 5.0, |d, _| {
                let middle = light::disc(d, size * 0.8);
                let a = middle.max(0.7 * light::glow(d, size * 1.9));
                light::tint(rgb, unit(1.3 * strength * a), 0.4 + 0.6 * middle)
            });
        }
    }

    /// The drawing unfolded: the outline of what stands off the wall come out toward whoever
    /// looks, turning slowly, on lines from where it stands.
    fn draw_unfolded(&self, out: &mut Rgba, rgb: [f32; 3], strength: f32) {
        let k = self.unfolded();
        if k <= 0.01 {
            return;
        }
        let (w, h) = (self.width as f32, self.height as f32);
        // Where you look from goes round, so what stands further out moves more.
        let turn = (self.clock - self.drawing()) * 0.75;
        let eye = [
            w * (0.5 + 0.34 * turn.sin()),
            h * (0.62 + 0.3 * (turn * 0.8).cos()),
        ];
        let come = |p: [f32; 2], r: f32, deep: f32| {
            let s = 1.0 + DEPTH * r * k * deep;
            [eye[0] + (p[0] - eye[0]) * s, eye[1] + (p[1] - eye[1]) * s]
        };
        let hot = self.hand(0.6 * strength * unit(k));
        for &(p, r) in &self.struts {
            hot_line(out, p, come(p, r, 1.0), rgb, hot);
        }
        // Three sheets of it, the nearest the brightest.
        for (deep, ink) in [(0.33, 0.3), (0.66, 0.4), (1.0, 1.0)] {
            let a = unit(strength * 1.2 * ink) * unit(k * 2.0);
            let white = 0.45 * ink * ink;
            for &(p, r) in &self.raised {
                let q = come(p, r, deep);
                let (x, y) = (q[0].floor() as i64, q[1].floor() as i64);
                let lit = light::tint(rgb, a, white);
                light::blend(out, x, y, lit);
                if ink >= 1.0 {
                    light::blend(out, x + 1, y, lit);
                    light::blend(out, x, y + 1, lit);
                    light::blend(out, x + 1, y + 1, lit);
                }
            }
        }
    }

    /// Measures every controller in the picture: a ringed cross on it with its number, and a
    /// line to the nearest real edge, with an arrow where it meets it, in the colour of its
    /// light bar.
    fn measure_lamps(&self, out: &mut Rgba, fields: &RoomFields, drive: &Drive<'_>, strength: f32) {
        let ring = self.ring() * 1.3;
        let letter = self.letter();
        for l in drive.lamps.within(fields.width, fields.height).iter() {
            let rgb = bar_colour(l).unwrap_or(tinted(INK, drive.rgb(), 0.6));
            target(out, l.pos, ring, rgb, unit(strength));
            let hot = self.hand(strength);
            let digit = ["LAMP 1", "LAMP 2", "LAMP 3", "LAMP 4"];
            let name = digit.get(usize::from(l.number)).copied().unwrap_or("LAMP");
            let at = [l.pos[0] + ring * 1.4, l.pos[1] - ring * 0.6 - letter];
            letters::write(out, name, at, letter, 1.0, (rgb, hot));
            let Some((edge, _)) = fields.nearest_edge(l.pos) else {
                continue;
            };
            let len = (edge[0] - l.pos[0]).hypot(edge[1] - l.pos[1]);
            if len < ring + 2.0 {
                continue;
            }
            let from = between(l.pos, edge, ring / len);
            hot_line(out, from, edge, rgb, hot);
            arrow(out, edge, from, 9.0 * self.px().max(0.4), (rgb, hot));
        }
    }
}

/// An arrow's two strokes at `tip`, coming from `from`, `size` long.
fn arrow(out: &mut Rgba, tip: [f32; 2], from: [f32; 2], size: f32, (rgb, hot): ([f32; 3], Hot)) {
    let (dx, dy) = (from[0] - tip[0], from[1] - tip[1]);
    let len = dx.hypot(dy).max(1e-3);
    let (ux, uy) = (dx / len * size, dy / len * size);
    for side in [-0.38, 0.38] {
        let end = [tip[0] + ux - uy * side, tip[1] + uy + ux * side];
        hot_line(out, tip, end, rgb, hot);
    }
}

/// A ring with a cross through it at `at`.
fn target(out: &mut Rgba, at: [f32; 2], ring: f32, rgb: [f32; 3], a: f32) {
    light::radial(out, v2(at), f64::from(ring) * 1.6 + 1.0, |d, o| {
        let on_ring = unit(1.5 - (d as f32 - ring).abs());
        let on_cross = 0.8 * unit(1.3 - (o.x.abs().min(o.y.abs())) as f32);
        light::tint(rgb, a * on_ring.max(on_cross), 0.3 * on_ring)
    });
}

impl Wonder for Blueprint {
    fn render(&mut self, out: &mut Rgba, fields: &RoomFields, drive: &Drive<'_>) {
        let (w, h) = (self.width, self.height);
        light::begin(out, w, h);
        if self.lines.is_empty() || !fits(fields, w, h) {
            finish(out, fields, drive);
            return;
        }
        let dt = drive.step();
        self.fade.step(dt, true);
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
        if self.clock > self.cycle() {
            self.clock = 0.0;
        }
        let (pen, gone) = self.pens();
        let strength = drive.strength();
        let rgb = tinted(INK, drive.rgb(), 0.6);
        self.draw_ink(out, (pen, gone), rgb, strength);
        let marked = strength * (1.0 + 0.5 * self.flash + 0.6 * self.lit_up());
        for m in &self.marks {
            if pen >= m.at && gone <= m.at {
                self.draw_mark(out, m, pen, rgb, marked);
            }
        }
        for &(c, at) in &self.corners {
            if at <= pen && at >= gone {
                target(out, c, self.ring(), rgb, unit(marked));
            }
        }
        let letter = self.letter();
        for n in &self.notes {
            if n.when <= pen && n.when >= gone {
                // Written in a second and a half.
                let done = unit((pen - n.when) / self.speed() / 1.5);
                let hand = (rgb, self.hand(marked));
                letters::write(out, &n.text, n.at, letter, done, hand);
            }
        }
        self.draw_unfolded(out, rgb, strength);
        if pen < self.last + 12.0 || gone > 0.0 {
            self.draw_pen(out, (pen, gone), rgb, strength);
        }
        self.measure_lamps(out, fields, drive, marked);
        let lit_up = self.lit_up();
        finish_glowing_faded(
            out,
            fields,
            drive,
            &mut self.bloom,
            0.8 + 0.8 * lit_up,
            &self.fade,
        );
        mask_unreached(out, fields);
    }
}

#[cfg(test)]
#[path = "blueprint_tests.rs"]
mod tests;
