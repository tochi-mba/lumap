//! Following people's shadows on the grid: which patches of the mask belong to one person,
//! how that person moves, where on them a face fits, and the silhouette settled over time.

#![allow(clippy::needless_range_loop)]
use super::{ShadowPlay, ARRIVE, EDGE, LEAVE};
use crate::room_fx::play_kit::toward;
use crate::Gray;

/// The smallest shadow that counts as somebody, as a share of the frame.
const SMALLEST: f32 = 0.004;
/// The smallest patch that may be a part of somebody, as a share of the frame.
const PART: f32 = 0.0006;
/// How far apart the patches of one person may be, as a share of the frame's shorter side: a
/// head over its shoulders, a hand held out.
const APART: f32 = 0.09;
/// How far ahead of somebody who walks their silhouette and face are put, in seconds: about
/// what the camera is late by.
const AHEAD: f32 = 0.12;
/// Slower than this, as a share of the shorter side a second, is standing still; and the
/// farthest ahead anything is put, as a share of it.
const STILL: f32 = 0.08;
const FARTHEST: f32 = 0.09;
/// Seconds a face takes to follow its shadow, and a shadow's speed to settle.
const FOLLOW: f32 = 0.13;
const SPEED: f32 = 0.2;
/// Seconds a face takes to appear on somebody new, and to fade once they are gone.
const APPEAR: f32 = 0.25;
const VANISH: f32 = 0.35;

/// One connected patch of shadow this frame.
#[derive(Debug, Clone, Copy)]
pub(super) struct Patch {
    pub(super) lo: [f32; 2],
    pub(super) hi: [f32; 2],
    /// Its area and the sum of its cells' middles, in cells and pixels.
    pub(super) area: f32,
    pub(super) sum: [f32; 2],
    /// The patch it is a part of the same person as: itself, or an earlier one.
    pub(super) of: usize,
    /// How far that person is walking ahead of the camera, in cells.
    pub(super) lead: [i32; 2],
}

/// Somebody's shadow, followed from frame to frame. Places are in pixels.
#[derive(Debug, Clone, Copy)]
pub(super) struct Body {
    pub(super) id: u64,
    pub(super) centre: [f32; 2],
    pub(super) size: [f32; 2],
    pub(super) speed: [f32; 2],
    /// Where the face goes, how big a circle fits there, and the top of the shadow over it.
    pub(super) face: [f32; 2],
    pub(super) room: f32,
    pub(super) top: [f32; 2],
    /// How far the face has appeared, 0 to 1, and whether this frame's mask had the shadow.
    pub(super) shown: f32,
    pub(super) seen: bool,
    /// Where the eyes look, each way from -1 to 1, and how far the mouth is open, 0 to 1.
    pub(super) gaze: [f32; 2],
    pub(super) mouth: f32,
    pub(super) roared: f32,
}

/// What this frame's mask says of one person.
struct Sight {
    centre: [f32; 2],
    size: [f32; 2],
    face: [f32; 2],
    room: f32,
    top: [f32; 2],
}

/// The root of the group patch `i` is in.
fn root(patches: &[Patch], mut i: usize) -> usize {
    while patches[i].of != i {
        i = patches[i].of;
    }
    i
}

/// Fills `out` with how far each cell for which `solid` holds is from one for which it does
/// not, in pixels (0 for the others), by two passes over the grid. The frame's border is no
/// edge: a shadow cut off by it goes on beyond.
pub(super) fn depth(out: &mut [f32], (cols, side): (usize, f32), solid: impl Fn(usize) -> bool) {
    let far = 1e6;
    let slant = side * std::f32::consts::SQRT_2;
    let n = out.len();
    for (i, d) in out.iter_mut().enumerate() {
        *d = if solid(i) { far } else { 0.0 };
    }
    let rows = n / cols.max(1);
    for y in 0..rows {
        for x in 0..cols {
            let i = y * cols + x;
            if out[i] <= 0.0 {
                continue;
            }
            let mut d = out[i];
            if x > 0 {
                d = d.min(out[i - 1] + side);
            }
            if y > 0 {
                d = d.min(out[i - cols] + side);
                if x > 0 {
                    d = d.min(out[i - cols - 1] + slant);
                }
                if x + 1 < cols {
                    d = d.min(out[i - cols + 1] + slant);
                }
            }
            out[i] = d;
        }
    }
    for y in (0..rows).rev() {
        for x in (0..cols).rev() {
            let i = y * cols + x;
            if out[i] <= 0.0 {
                continue;
            }
            let mut d = out[i];
            if x + 1 < cols {
                d = d.min(out[i + 1] + side);
            }
            if y + 1 < rows {
                d = d.min(out[i + cols] + side);
                if x > 0 {
                    d = d.min(out[i + cols - 1] + slant);
                }
                if x + 1 < cols {
                    d = d.min(out[i + cols + 1] + slant);
                }
            }
            out[i] = d;
        }
    }
}

impl ShadowPlay {
    /// Reads this frame's `mask` (255 = shadow, the frame's size) onto the grid and follows
    /// the people in it, `dt` seconds on. What moves is put a little ahead of itself.
    pub(super) fn sense(&mut self, mask: &Gray, dt: f32) {
        self.before.copy_from_slice(&self.target);
        self.target.fill(0.0);
        for b in &mut self.bodies {
            b.seen = false;
        }
        let fits = mask.width == self.w && mask.height == self.h && mask.is_consistent();
        if fits && mask.data.iter().any(|v| *v > 0) {
            self.gather(mask);
            self.patch();
            self.join();
            self.follow(dt);
            self.lead();
        }
        for b in &mut self.bodies {
            b.shown = if b.seen {
                (b.shown + dt / APPEAR).min(1.0)
            } else {
                (b.shown - dt / VANISH).max(0.0)
            };
            b.roared += dt;
        }
        self.bodies.retain(|b| b.seen || b.shown > 0.0);
    }

    /// The share of each cell that `mask` marks, into `target`.
    fn gather(&mut self, mask: &Gray) {
        let c = self.cells;
        let full = 1.0 / (c.side * c.side * 255) as f32;
        for (y, line) in mask.data.chunks_exact(self.w as usize).enumerate() {
            let row = &mut self.target[y / c.side * c.cols..][..c.cols];
            for (cell, pixels) in row.iter_mut().zip(line.chunks(c.side)) {
                let sum: u32 = pixels.iter().map(|v| u32::from(*v)).sum();
                *cell += sum as f32 * full;
            }
        }
    }

    /// Numbers the connected patches of `target`.
    fn patch(&mut self) {
        let (cols, rows) = (self.cells.cols, self.cells.rows);
        self.label.fill(0);
        self.patches.clear();
        let on = |target: &[f32], i: usize| target[i] > 0.5;
        for start in 0..self.target.len() {
            if self.label[start] != 0 || !on(&self.target, start) || self.patches.len() >= 60_000 {
                continue;
            }
            let me = self.patches.len();
            let mut p = Patch {
                lo: [f32::MAX; 2],
                hi: [f32::MIN; 2],
                area: 0.0,
                sum: [0.0; 2],
                of: me,
                lead: [0; 2],
            };
            self.label[start] = me as u16 + 1;
            self.stack.push(start as u32);
            while let Some(i) = self.stack.pop() {
                let i = i as usize;
                let m = self.cells.middle(i);
                for a in 0..2 {
                    p.lo[a] = p.lo[a].min(m[a]);
                    p.hi[a] = p.hi[a].max(m[a]);
                    p.sum[a] += m[a];
                }
                p.area += 1.0;
                let (x, y) = (i % cols, i / cols);
                for yy in y.saturating_sub(1)..=(y + 1).min(rows - 1) {
                    for xx in x.saturating_sub(1)..=(x + 1).min(cols - 1) {
                        let j = yy * cols + xx;
                        if self.label[j] == 0 && on(&self.target, j) {
                            self.label[j] = me as u16 + 1;
                            self.stack.push(j as u32);
                        }
                    }
                }
            }
            self.patches.push(p);
        }
    }

    /// Puts the patches that lie close together down as one person: the camera sees somebody
    /// in pieces as often as not.
    fn join(&mut self) {
        let gap = APART * self.w.min(self.h) as f32;
        let part = PART * self.cells.len() as f32;
        for i in 0..self.patches.len() {
            for j in 0..i {
                let (a, b) = (self.patches[i], self.patches[j]);
                let near = (0..2).all(|k| a.lo[k] - b.hi[k] < gap && b.lo[k] - a.hi[k] < gap);
                if near && a.area >= part && b.area >= part {
                    let (ra, rb) = (root(&self.patches, i), root(&self.patches, j));
                    self.patches[ra.max(rb)].of = ra.min(rb);
                }
            }
        }
        for i in 0..self.patches.len() {
            self.patches[i].of = root(&self.patches, i);
        }
        let cells = self.cells;
        let target = &self.target;
        depth(&mut self.inside, (cells.cols, cells.side as f32), |i| {
            target[i] > 0.5
        });
    }

    /// What the group of patch `g` amounts to; `None` when it is too small for a person.
    fn sight(&self, g: usize) -> Option<Sight> {
        let (mut lo, mut hi, mut sum, mut area) = ([f32::MAX; 2], [f32::MIN; 2], [0.0; 2], 0.0);
        for p in self.patches.iter().filter(|p| p.of == g) {
            for a in 0..2 {
                lo[a] = f32::min(lo[a], p.lo[a]);
                hi[a] = f32::max(hi[a], p.hi[a]);
                sum[a] += p.sum[a];
            }
            area += p.area;
        }
        if area < SMALLEST * self.cells.len() as f32 {
            return None;
        }
        let half = self.cells.side as f32 * 0.5;
        // A face goes where the most room is, rather high up than low down.
        let tall = (hi[1] - lo[1]).max(1.0);
        let short = self.w.min(self.h) as f32;
        let mut best = (f32::MIN, 0usize, 0.0f32);
        let mut top = (f32::MAX, 0.0f32);
        for (i, l) in self.label.iter().enumerate() {
            if *l == 0 || self.patches[usize::from(*l) - 1].of != g {
                continue;
            }
            let [x, y] = self.cells.middle(i);
            let room = self.inside[i].min(0.2 * short);
            let score = room
                - 0.12 * room.min(tall) * (y - lo[1]) / tall
                - 0.02 * (x - (lo[0] + hi[0]) * 0.5).abs();
            if score > best.0 {
                best = (score, i, room);
            }
            if y < top.0 {
                top = (y, x);
            }
        }
        Some(Sight {
            centre: sum.map(|s| s / area),
            size: [hi[0] - lo[0] + 2.0 * half, hi[1] - lo[1] + 2.0 * half],
            face: self.cells.middle(best.1),
            room: best.2,
            top: [top.1, top.0 - half],
        })
    }

    /// Matches this frame's people to the ones already here, and eases each toward what is
    /// seen of them.
    fn follow(&mut self, dt: f32) {
        let short = self.w.min(self.h) as f32;
        let (near, quick) = (toward(dt, FOLLOW), toward(dt, SPEED));
        for g in 0..self.patches.len() {
            if self.patches[g].of != g {
                continue;
            }
            let Some(s) = self.sight(g) else {
                continue;
            };
            let reach = s.size[0].max(s.size[1]) * 0.6;
            let off = |b: &Body| (b.centre[0] - s.centre[0]).hypot(b.centre[1] - s.centre[1]);
            let known = self
                .bodies
                .iter_mut()
                .filter(|b| !b.seen && off(b) <= reach)
                .min_by(|a, b| off(a).total_cmp(&off(b)));
            let lead = if let Some(b) = known {
                for a in 0..2 {
                    if dt > 0.0 {
                        let now = (s.centre[a] - b.centre[a]) / dt;
                        b.speed[a] += (now - b.speed[a]) * quick;
                    }
                    b.centre[a] = s.centre[a];
                    b.size[a] += (s.size[a] - b.size[a]) * near;
                }
                let lead = b.ahead(short);
                for a in 0..2 {
                    b.face[a] += (s.face[a] + lead[a] - b.face[a]) * near;
                    b.top[a] += (s.top[a] + lead[a] - b.top[a]) * near;
                }
                b.room += (s.room - b.room) * near;
                b.seen = true;
                lead
            } else {
                self.born += 1;
                self.bodies.push(Body {
                    id: self.born,
                    centre: s.centre,
                    size: s.size,
                    speed: [0.0; 2],
                    face: s.face,
                    room: s.room,
                    top: s.top,
                    shown: 0.0,
                    seen: true,
                    gaze: [0.0; 2],
                    mouth: 0.0,
                    roared: f32::INFINITY,
                });
                [0.0; 2]
            };
            let side = self.cells.side as f32;
            for p in self.patches.iter_mut().filter(|p| p.of == g) {
                p.lead = lead.map(|v| (v / side).round() as i32);
            }
        }
    }

    /// Marks where the people who walk will be by the time the light is on the wall.
    fn lead(&mut self) {
        if self.patches.iter().all(|p| p.lead == [0; 2]) {
            return;
        }
        let (cols, rows) = (self.cells.cols as i32, self.cells.rows as i32);
        for (i, l) in self.label.iter().enumerate() {
            if *l == 0 {
                continue;
            }
            let [dx, dy] = self.patches[usize::from(*l) - 1].lead;
            let (x, y) = (i as i32 % cols, i as i32 / cols);
            // Half way too, so that a thin arm leaves no gap.
            for (ax, ay) in [(dx, dy), (dx / 2, dy / 2)] {
                let (x, y) = (x + ax, y + ay);
                if (0..cols).contains(&x) && (0..rows).contains(&y) {
                    self.target[(y * cols + x) as usize] = 1.0;
                }
            }
        }
    }

    /// Gives the cells round each silhouette its owner, so that its light on the wall is in its
    /// colour: each takes the owner of a neighbour nearer to it.
    fn spread_owners(&mut self) {
        let (cols, n) = (self.cells.cols, self.outside.len());
        let mut take = |i: usize, j: usize| {
            if self.outside[i] > 0.0 && self.outside[j] < self.outside[i] {
                self.owner[i] = self.owner[j];
            }
        };
        for i in 1..n {
            if i >= cols {
                take(i, i - cols);
            }
            take(i, i - 1);
        }
        for i in (0..n.saturating_sub(1)).rev() {
            if i + cols < n {
                take(i, i + cols);
            }
            take(i, i + 1);
        }
    }

    /// Eases the silhouette toward `target`, and works out how far each cell is inside and
    /// outside it.
    pub(super) fn settle(&mut self, dt: f32) {
        let (come, go) = (toward(dt, ARRIVE), toward(dt, LEAVE));
        self.any = false;
        for (c, t) in self.cover.iter_mut().zip(&self.target) {
            *c += (t - *c) * if t > c { come } else { go };
            if *c < 2e-3 {
                *c = 0.0;
            } else {
                self.any = true;
            }
        }
        let grid = (self.cells.cols, self.cells.side as f32);
        let middle = (EDGE.0 + EDGE.1) * 0.5;
        if self.any {
            let cover = &self.cover;
            depth(&mut self.inside, grid, |i| cover[i] > middle);
            depth(&mut self.outside, grid, |i| cover[i] <= middle);
            self.spread_owners();
        } else {
            self.inside.fill(0.0);
            self.outside.fill(f32::MAX);
        }
    }
}

impl Body {
    /// How far ahead of what the camera sees they will be, in pixels.
    fn ahead(&self, short: f32) -> [f32; 2] {
        let fast = self.speed[0].hypot(self.speed[1]);
        if fast < STILL * short {
            return [0.0; 2];
        }
        // From nothing at a stroll's start, so that it never jumps.
        let far = ((fast - STILL * short) * AHEAD).min(FARTHEST * short);
        self.speed.map(|v| v / fast * far)
    }
}
