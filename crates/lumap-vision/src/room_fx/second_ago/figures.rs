//! The people, as light: the one who is there in rings on the wall round them, and to both
//! sides their figure again and again, each a little further away and a little longer ago, cut
//! by the edges of the room. What moves leaves threads of light behind it.

use super::panes::{Pane, Panes};
use super::past::{Past, CELL, MOST_PEOPLE};
use crate::image::Rgba;
use crate::paint::light;
use crate::room_fields::RoomFields;

/// Seconds from one figure to the next.
pub(super) const STEP: f32 = 0.42;
/// The most figures to each side of a person.
const MOST: i32 = 6;
/// Seconds between the threads what moves leaves behind, and how many there are.
const THREAD: f32 = 0.055;
const THREADS: usize = 5;
/// Each figure is this much smaller, and this much dimmer, than the one before it.
const SMALLER: f32 = 0.955;
const DIMMER: f32 = 0.87;
/// How far apart the rings round somebody are, and how far the first is from them, in pixels
/// of a frame 540 high.
const RING: f32 = 9.0;
const RING_FIRST: f32 = 5.0;
/// Half the width of a line, in the same pixels: nothing is lit beyond it.
const LINE: f32 = 2.4;
/// How far a figure's light reaches onto the room's edges beside it, and its own glow inward.
const TOUCH: f32 = 34.0;
/// How far a glow may be from where a cell's middle says, for what moves fast.
const LOOSE: f32 = 5.0;
/// The tones kept, from now to [`OLDEST`] seconds ago.
const TONES: usize = 32;
const OLDEST: f32 = 2.0;

/// The colours of now and of the past, for each person: from the show's tint round the wheel
/// to the cold side as it gets older.
#[derive(Debug, Clone)]
pub(super) struct Tones([[[f32; 3]; TONES]; MOST_PEOPLE]);

impl Tones {
    pub fn new(rgb: [f32; 3]) -> Self {
        let (hue, sat, value) = hue_of(rgb);
        // Two people are never the same colour.
        let own = [0.0, 0.46, 0.2, 0.68];
        Self(own.map(|turn| {
            std::array::from_fn(|i| {
                let old = i as f64 / (TONES - 1) as f64;
                light::hsv(hue + turn - 0.42 * old, sat, value)
            })
        }))
    }

    /// The colour of what `who` did `ago` seconds back.
    #[inline]
    pub fn at(&self, who: usize, ago: f32) -> [f32; 3] {
        let i = (ago.max(0.0) / OLDEST * (TONES - 1) as f32) as usize;
        self.0[who.min(MOST_PEOPLE - 1)][i.min(TONES - 1)]
    }
}

/// The hue in turns, the saturation and the value of a colour.
fn hue_of([r, g, b]: [f32; 3]) -> (f64, f32, f32) {
    let most = r.max(g).max(b);
    let span = most - r.min(g).min(b);
    if span < 1e-4 {
        return (0.0, 0.0, most);
    }
    let sixth = if most <= r {
        ((g - b) / span).rem_euclid(6.0)
    } else if most <= g {
        (b - r) / span + 2.0
    } else {
        (r - g) / span + 4.0
    };
    (f64::from(sixth) / 6.0, span / most, most)
}

/// What everything drawn in one frame reads.
pub(super) struct Wall<'a> {
    pub fields: &'a RoomFields,
    pub panes: &'a Panes,
    pub past: &'a Past,
    pub tones: &'a Tones,
    /// How far apart in time the slices are: 1 as they should be, 0 all of them now.
    pub apart: f32,
    /// A line's width, against one in a frame 540 high.
    pub fine: f32,
    /// How bright all of it is.
    pub strength: f32,
    /// How long ago the slice is that the last beat has reached, and how much it brightens.
    pub beat: (f32, f32),
    /// Slow breath of the rings, about 1.
    pub breath: f32,
}

impl Wall<'_> {
    /// How much brighter the last beat makes a slice `ago` seconds old: it runs out through
    /// them, so the wall never flashes as one.
    #[inline]
    pub fn lift(&self, ago: f32) -> f32 {
        let d = (ago - self.beat.0) / 0.2;
        1.0 + self.beat.1 * (1.0 - d * d).max(0.0)
    }
}

/// One person and the row of figures they lead.
#[derive(Debug, Clone, Copy)]
pub(super) struct Canon {
    pub who: usize,
    /// Where they are now.
    pub x: f32,
    /// From one figure to the next, in pixels.
    pub space: f32,
    foot: f32,
    top: f32,
    /// The part of the wall their figures have, from the left to the right.
    part: [f32; 2],
}

impl Canon {
    /// The row led by `who`; `None` once the last figure of somebody who left has gone too.
    pub fn of(past: &Past, who: usize, width: u32) -> Option<Self> {
        let (top, _) = past.span(who)?;
        let now = past.stand(past.when(past.lag()), who);
        let w = width as f32;
        now.known.then(|| Self {
            who,
            x: now.x,
            space: (now.wide * 1.12).clamp(w * 0.15, w * 0.34),
            foot: now.foot,
            top,
            part: [-w, 2.0 * w],
        })
    }

    /// Shares the wall out between everybody there: a row ends halfway to the next person.
    /// `there` is how much each has arrived, 0 to 1. The ends glide as somebody comes or goes,
    /// and give way altogether while two people pass each other.
    pub fn share(row: &mut [Option<Self>; MOST_PEOPLE], there: &[f32; MOST_PEOPLE], width: u32) {
        let w = width as f32;
        let all = *row;
        for (who, canon) in row.iter_mut().enumerate() {
            let Some(canon) = canon else {
                continue;
            };
            for other in all.iter().flatten().filter(|c| c.who != who) {
                let d = other.x - canon.x;
                let firm = (d.abs() / (w * 0.15)).min(1.0).min(there[other.who]);
                let push = w * (there[who] - firm);
                let half = (canon.x + other.x) * 0.5;
                if d > 0.0 {
                    canon.part[1] = canon.part[1].min(half + push);
                } else {
                    canon.part[0] = canon.part[0].max(half - push);
                }
            }
        }
    }

    /// How much of its light a figure keeps at `x`: none in another person's part.
    #[inline]
    fn keeps(&self, x: f32, fine: f32) -> f32 {
        let inside = (x - self.part[0]).min(self.part[1] - x);
        (inside / (24.0 * fine) + 0.5).clamp(0.0, 1.0)
    }

    /// How long ago the slice at `x` of `pane` is, `q` figures along from the person.
    #[inline]
    fn ago(&self, pane: &Pane, middle: f32, q: f32) -> f32 {
        let own = middle.clamp(q - 1.0, q + 1.0).abs();
        STEP * (pane.flat * own + (1.0 - pane.flat) * q.abs()) + pane.own
    }

    /// The same for a place that is in no figure in particular.
    pub fn ago_at(&self, pane: &Pane, x: f32) -> f32 {
        let along = |x: f32| (x - self.x) / self.space;
        self.ago(pane, along(pane.at[0]), along(x))
    }

    /// Draws the whole row.
    pub fn draw(&self, out: &mut Rgba, wall: &Wall<'_>) {
        for n in -MOST..=MOST {
            if let Some(figure) = Figure::new(self, wall, n, out.width) {
                figure.draw(out, wall);
            }
        }
    }
}

/// One figure of a row: the person themselves for 0.
struct Figure<'a> {
    canon: &'a Canon,
    n: i32,
    /// The figure's middle, how far to each side it is drawn, and its size against life.
    x: f32,
    half: f32,
    size: f32,
    dim: f32,
}

/// A cell of the frame, one thread and the piece of wall it is drawn for.
#[derive(Clone, Copy)]
struct Cell {
    col: usize,
    row: usize,
    thread: usize,
    pane: u8,
}

impl<'a> Figure<'a> {
    fn new(canon: &'a Canon, wall: &Wall<'_>, n: i32, width: u32) -> Option<Self> {
        let away = n.unsigned_abs() as f32;
        let then = wall.past.when(wall.past.lag() + wall.apart * STEP * away);
        let x = wall.past.middle(then, canon.who) + n as f32 * canon.space;
        let half = canon.space * 0.86;
        (x + half > 2.0 && x - half < width as f32 - 2.0).then(|| Self {
            canon,
            n,
            x,
            half,
            size: SMALLER.powf(away),
            dim: wall.strength * DIMMER.powf(away),
        })
    }

    /// How long ago what shows at `x` is, without the camera's own lag.
    #[inline]
    fn ago(&self, wall: &Wall<'_>, pane: &Pane, x: f32) -> f32 {
        let along = |x: f32| self.n as f32 + (x - self.x) / self.canon.space;
        wall.apart * self.canon.ago(pane, along(pane.at[0]), along(x))
    }

    /// How far the edge of the person was then, at `(x, y)` of the frame; far off where it is
    /// somebody else's, when `own`.
    #[inline]
    fn edge(&self, wall: &Wall<'_>, cell: Cell, (x, y): (f32, f32), own: bool) -> f32 {
        let pane = &wall.panes.list[usize::from(cell.pane)];
        let ago = self.ago(wall, pane, x) + cell.thread as f32 * THREAD;
        let then = wall.past.when(wall.past.lag() + ago);
        let middle = wall.past.middle(then, self.canon.who);
        let there = (x - self.n as f32 * self.canon.space - middle) / self.size + middle;
        let up = (y - self.canon.foot) / self.size + self.canon.foot;
        if own && usize::from(wall.past.name(then, there, up)) != self.canon.who {
            return 60.0;
        }
        wall.past.edge(then, there, up) * self.size
    }

    /// Where a thread's line is, as a distance from the person's edge.
    fn line_at(&self, wall: &Wall<'_>, thread: usize) -> f32 {
        if self.n == 0 {
            (RING_FIRST + RING * thread as f32 * wall.breath) * wall.fine
        } else {
            0.0
        }
    }

    fn draw(&self, out: &mut Rgba, wall: &Wall<'_>) {
        let (w, h) = (out.width as f32, out.height as f32);
        let margin = if self.n == 0 { 46.0 } else { 14.0 } * wall.fine;
        let (foot, tall) = (self.canon.foot, self.canon.foot - self.canon.top);
        let cells = |from: f32, to: f32, most: f32| {
            let to = to.clamp(0.0, most);
            from.clamp(0.0, to) as usize / CELL..(to as usize).div_ceil(CELL)
        };
        let (mut from, mut to) = (self.x - self.half, self.x + self.half);
        if self.n != 0 {
            let soft = 12.0 * wall.fine;
            from = from.max(self.canon.part[0] - soft);
            to = to.min(self.canon.part[1] + soft);
        }
        if from >= to {
            return;
        }
        let cols = cells(from, to, w);
        let rows = cells(foot - tall * self.size - margin, foot + margin, h);
        for thread in 0..THREADS {
            for row in rows.clone() {
                self.draw_row(out, wall, thread, row, cols.clone());
            }
        }
    }

    /// Draws one thread along one row of cells, passing over what is far from its line.
    fn draw_row(
        &self,
        out: &mut Rgba,
        wall: &Wall<'_>,
        thread: usize,
        row: usize,
        cols: std::ops::Range<usize>,
    ) {
        let (w, h) = (out.width as usize, out.height as usize);
        let line = self.line_at(wall, thread);
        let y = (row * CELL + CELL / 2).min(h - 1);
        let mut col = cols.start;
        while col < cols.end {
            let x = (col * CELL + CELL / 2).min(w - 1);
            let pane = wall.panes.at(x, y);
            let cell = Cell {
                col,
                row,
                thread,
                pane,
            };
            let d = self.edge(wall, cell, (x as f32, y as f32), true);
            let filled = thread == 0 && self.n != 0 && d < 0.0;
            let by_an_edge = || wall.fields.edge_dt.data[y * w + x] < CELL as f32;
            let reach = if thread == 0 && (self.n == 0 || by_an_edge()) {
                TOUCH * wall.fine
            } else {
                LINE * wall.fine
            };
            let clear = (d - line).abs() - reach - LOOSE;
            if clear <= 0.0 || filled {
                self.draw_cell(out, wall, cell);
                col += 1;
                continue;
            }
            // The edge is at least that far: go there, but look again in the next piece.
            let far = 1 + (clear / (CELL as f32 * 2.5)) as usize;
            col += 1;
            for _ in 1..far {
                let x = col * CELL + CELL / 2;
                if x >= w || wall.panes.is_split(col, row) || wall.panes.at(x, y) != pane {
                    break;
                }
                col += 1;
            }
        }
    }

    /// Draws a cell, once for each piece of wall it lies in.
    fn draw_cell(&self, out: &mut Rgba, wall: &Wall<'_>, cell: Cell) {
        if !wall.panes.is_split(cell.col, cell.row) {
            self.draw_part(out, wall, cell, false);
            return;
        }
        let mut done = [None; 4];
        for i in 0..CELL * CELL {
            let (x, y) = (cell.col * CELL + i % CELL, cell.row * CELL + i / CELL);
            if x >= out.width as usize || y >= out.height as usize {
                continue;
            }
            let pane = wall.panes.at(x, y);
            if done.contains(&Some(pane)) {
                continue;
            }
            let Some(free) = done.iter_mut().find(|d| d.is_none()) else {
                return;
            };
            *free = Some(pane);
            self.draw_part(out, wall, Cell { pane, ..cell }, true);
        }
    }

    /// Draws the pixels of a cell, all of them or only those in its piece of wall.
    fn draw_part(&self, out: &mut Rgba, wall: &Wall<'_>, cell: Cell, only: bool) {
        let (left, top) = (cell.col * CELL, cell.row * CELL);
        let size = CELL as f32;
        let (x, y) = (left as f32, top as f32);
        let corner = |dx: f32, dy: f32| self.edge(wall, cell, (x + dx, y + dy), false);
        let (a, b) = (corner(0.0, 0.0), corner(size, 0.0));
        let (c, d) = (corner(0.0, size), corner(size, size));
        let pane = &wall.panes.list[usize::from(cell.pane)];
        let ago = self.ago(wall, pane, x + size * 0.5) + cell.thread as f32 * THREAD;
        let tone = wall
            .tones
            .at(self.canon.who, ago + cell.thread as f32 * 0.09);
        let fades = if self.n == 0 { 0.55_f32 } else { 0.62 };
        let k = self.dim * fades.powi(cell.thread as i32) * wall.lift(ago);
        let line = self.line_at(wall, cell.thread);
        for dy in 0..CELL.min((out.height as usize).saturating_sub(top)) {
            let fy = (dy as f32 + 0.5) / size;
            let (from, to) = (a + (c - a) * fy, b + (d - b) * fy);
            for dx in 0..CELL.min((out.width as usize).saturating_sub(left)) {
                let (px, py) = (left + dx, top + dy);
                if only && wall.panes.at(px, py) != cell.pane {
                    continue;
                }
                let v = from + (to - from) * (dx as f32 + 0.5) / size;
                let (mut amount, white) = self.shade(v - line, wall.fine, cell.thread);
                if cell.thread == 0 {
                    amount += self.touch(wall, v, py * out.width as usize + px);
                }
                let x = px as f32 + 0.5;
                let side = (self.half - (x - self.x).abs()) / (self.half * 0.19);
                let keeps = if self.n == 0 {
                    1.0
                } else {
                    self.canon.keeps(x, wall.fine)
                };
                let amount = amount * k * keeps * side.clamp(0.0, 1.0);
                if amount > 0.002 {
                    let lit = light::tint(tone, amount, white);
                    light::add(out, px as i64, py as i64, lit);
                }
            }
        }
    }

    /// The light `d` pixels outside a thread's line, and how white it is.
    #[inline]
    fn shade(&self, d: f32, fine: f32, thread: usize) -> (f32, f32) {
        let d = d / fine;
        let line = line(d);
        if thread > 0 {
            return (line, 0.0);
        }
        let white = 0.42 * line * line;
        // The person's own light goes out onto the wall, a figure's into itself.
        let deep = if self.n == 0 { d } else { -d };
        if deep <= 0.0 {
            return (line, white);
        }
        let glow = 0.3 * fall(deep / 28.0);
        let body = if self.n == 0 {
            0.0
        } else {
            (deep / 8.0).min(1.0) * (0.05 + 0.1 * fall(deep / 60.0))
        };
        (line + glow + body, white)
    }

    /// The light on one of the room's own edges where a figure is on it or beside it.
    #[inline]
    fn touch(&self, wall: &Wall<'_>, d: f32, i: usize) -> f32 {
        let edge = 1.5 - wall.fields.edge_dt.data[i];
        if edge <= 0.0 {
            return 0.0;
        }
        let near = fall(d.max(0.0) / (TOUCH * wall.fine));
        0.8 * edge.min(1.0) * near
    }
}

/// A line's light `d` pixels from its middle, in a frame 540 high: a soft round top, and
/// nothing at all past [`LINE`].
#[inline]
pub(super) fn line(d: f32) -> f32 {
    let k = 1.0 - (d / LINE) * (d / LINE);
    if k > 0.0 {
        k * k * k
    } else {
        0.0
    }
}

/// Falls from 1 to nothing at 1, steeply at first.
#[inline]
fn fall(t: f32) -> f32 {
    let k = (1.0 - t).max(0.0);
    k * k * k * k
}

/// Takes the light off the people who stand there now, `out` still premultiplied: it is made
/// for the wall, not for their eyes.
pub(super) fn keep_off_people(out: &mut Rgba, past: &Past, fine: f32) {
    let (w, h) = (out.width as usize, out.height as usize);
    let now = past.when(0.0);
    for row in 0..past.rows {
        for col in 0..past.cols {
            let (left, top) = (col * CELL, row * CELL);
            let middle = CELL as f32 * 0.5;
            let d = past.edge(now, left as f32 + middle, top as f32 + middle);
            if d > 8.0 * fine {
                continue;
            }
            for y in top..(top + CELL).min(h) {
                for x in left..(left + CELL).min(w) {
                    let d = past.edge(now, x as f32 + 0.5, y as f32 + 0.5) / fine;
                    let keep = ((d + 3.0) / 6.0).clamp(0.04, 1.0);
                    let i = (y * w + x) * 4;
                    if let Some(px) = out.data.get_mut(i..i + 4) {
                        for v in px {
                            *v = (f32::from(*v) * keep) as u8;
                        }
                    }
                }
            }
        }
    }
}
