//! Needles in depth: a heap of them is drawn once, the near ones in front of the far ones,
//! into pixels that remember how much of each light falls on them. A frame then only has to
//! say how bright the lights are, so a tree of fifty thousand needles costs next to nothing.

use super::super::light_kit::Rng;
use super::canvas::{plus, scaled, smooth, Canvas, Rgb};
use std::f32::consts::TAU;

/// The groups of lights a needle can be lit by: a colour each where the bulbs are coloured.
pub(super) const CHANNELS: usize = 6;
/// How much a branch that comes toward the room hangs lower in the picture.
pub(super) const TILT: f32 = 0.20;

type P3 = [f32; 3];

/// A light among the needles.
#[derive(Debug, Clone, Copy)]
pub(super) struct Among {
    pub(super) at: P3,
    pub(super) channel: usize,
}

#[derive(Debug, Clone, Copy)]
struct Needle {
    a: P3,
    b: P3,
    /// How light it is, and how much light gets in to it.
    tone: f32,
    open: f32,
}

/// One pixel of a finished heap.
#[derive(Debug, Clone, Copy)]
struct Pixel {
    at: u32,
    cover: f32,
    lit: [f32; CHANNELS],
    star: f32,
    own: f32,
    /// How much snow lies there.
    frost: f32,
}

/// How the needles are lit this frame.
#[derive(Debug, Clone, Copy)]
pub(super) struct Lighting<'a> {
    /// The colour of each group of lights and how bright it is.
    pub(super) groups: [Rgb; CHANNELS],
    /// The star's light.
    pub(super) star: Rgb,
    /// The colour of the needles, and the little they give off by themselves.
    pub(super) needle: Rgb,
    pub(super) own: Rgb,
    /// The snow on them: what it gives off by itself, and how much of the light it takes.
    pub(super) frost: Rgb,
    pub(super) frosted: f32,
    /// How far the light has come down, by the row; all the way when there is none.
    pub(super) rows: Option<&'a [f32]>,
}

/// The finished heap: what is drawn every frame.
#[derive(Debug, Clone, Default)]
pub(super) struct Needles(Vec<Pixel>);

impl Needles {
    /// Draws it lit by `light`.
    pub(super) fn draw(&self, on: &mut Canvas, light: &Lighting<'_>) {
        let across = on.w as u32;
        for p in &self.0 {
            let down = light.rows.map_or(1.0, |r| r[(p.at / across) as usize]);
            let mut sum = [0.0f32; 3];
            for (w, c) in p.lit.iter().zip(&light.groups) {
                for (s, c) in sum.iter_mut().zip(c) {
                    *s += w * c * down;
                }
            }
            let c = std::array::from_fn(|i| {
                sum[i] * (light.needle[i] + 0.02 * sum[i])
                    + p.star * light.star[i] * light.needle[i]
                    + p.own * light.own[i]
                    + p.frost * (light.frost[i] + light.frosted * sum[i])
            });
            // What it covers is counted already in the light that falls on it.
            on.in_front(p.at as usize, p.cover, c);
        }
    }

    /// How many pixels it is.
    #[cfg(test)]
    pub(super) fn len(&self) -> usize {
        self.0.len()
    }
}

/// A heap being made, over a box of the frame, a few times as fine as its pixels.
pub(super) struct Thicket {
    left: i32,
    top: i32,
    w: i32,
    h: i32,
    across: i32,
    fine: i32,
    which: Vec<u32>,
    near: Vec<f32>,
    needles: Vec<Needle>,
}

const NONE: u32 = u32::MAX;

impl Thicket {
    /// An empty one over the box from `lo` to `hi`, kept in the frame of `on`.
    pub(super) fn new(on: &Canvas, lo: [f32; 2], hi: [f32; 2]) -> Self {
        let left = (lo[0].floor() as i32).clamp(0, on.w - 1);
        let top = (lo[1].floor() as i32).clamp(0, on.h - 1);
        let w = (hi[0].ceil() as i32).min(on.w) - left;
        let h = (hi[1].ceil() as i32).min(on.h) - top;
        let (w, h) = (w.max(1), h.max(1));
        let fine = if on.u > 1.4 { 2 } else { 3 };
        let n = (w * h * fine * fine) as usize;
        Self {
            left,
            top,
            w,
            h,
            across: on.w,
            fine,
            which: vec![NONE; n],
            near: vec![f32::MIN; n],
            needles: Vec::new(),
        }
    }

    /// `n` needles from round `p` on a stem that runs along `d`, `spread` how far they stand off
    /// it, `open` how much light gets in there.
    pub(super) fn brush(
        &mut self,
        rng: &mut Rng,
        p: P3,
        d: P3,
        (n, len, spread): (usize, f32, f32),
        open: f32,
    ) {
        for _ in 0..n {
            let r = [rng.unit() - 0.5, rng.unit() - 0.5, rng.unit() - 0.5];
            let on = r[0] * d[0] + r[1] * d[1] + r[2] * d[2];
            let off = unit(std::array::from_fn(|i| r[i] - on * d[i]));
            let way = unit(std::array::from_fn(|i| {
                d[i] * (1.0 - spread) + off[i] * spread
            }));
            let long = len * (0.65 + 0.5 * rng.unit());
            let from = (rng.unit() - 0.5) * len * 0.6;
            let a: P3 = std::array::from_fn(|i| p[i] + d[i] * from);
            self.needles.push(Needle {
                a,
                b: std::array::from_fn(|i| a[i] + way[i] * long),
                tone: 0.75 + 0.5 * rng.unit(),
                open,
            });
        }
    }

    /// Draws the needles, the near in front of the far, works out what falls on each from
    /// `lights` (each reaching about `reach`) and the star, and gives the pixels.
    pub(super) fn finish(
        mut self,
        lights: &[Among],
        reach: f32,
        star: Option<[f32; 2]>,
    ) -> (Needles, Vec<f32>) {
        self.raster();
        let lit = self.lit(lights, reach, star);
        let shows = |l: &Among| self.shows(l.at, reach);
        let seen = lights.iter().map(shows).collect();
        (self.pixels(&lit), seen)
    }

    fn raster(&mut self) {
        let fine = self.fine as f32;
        let (w, h) = (self.w * self.fine, self.h * self.fine);
        for (i, n) in self.needles.iter().enumerate() {
            let long = (n.b[0] - n.a[0]).hypot(n.b[1] - n.a[1]) * fine;
            let steps = (long * 1.2).ceil().max(1.0) as i32 + 1;
            for k in 0..=steps {
                let t = k as f32 / steps as f32;
                let at: P3 = std::array::from_fn(|c| n.a[c] + (n.b[c] - n.a[c]) * t);
                let x = ((at[0] - self.left as f32) * fine).floor() as i32;
                let y = ((at[1] - self.top as f32) * fine).floor() as i32;
                for (ox, oy) in [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)] {
                    let (x, y) = (x + ox, y + oy);
                    if x < 0 || y < 0 || x >= w || y >= h {
                        continue;
                    }
                    let j = (y * w + x) as usize;
                    if at[2] > self.near[j] {
                        self.near[j] = at[2];
                        self.which[j] = i as u32;
                    }
                }
            }
        }
    }

    /// What falls on each needle: the light of each group, the star's, and its own.
    fn lit(
        &self,
        lights: &[Among],
        reach: f32,
        star: Option<[f32; 2]>,
    ) -> Vec<[f32; CHANNELS + 3]> {
        let far = reach * reach * 9.0;
        let one = |n: &Needle| {
            let m: P3 = std::array::from_fn(|i| n.a[i] * 0.4 + n.b[i] * 0.6);
            let mut out = [0.0; CHANNELS + 3];
            for l in lights {
                let flat = (m[0] - l.at[0]).powi(2) + (m[1] - l.at[1]).powi(2);
                if flat > far {
                    continue;
                }
                let dz = m[2] - l.at[2];
                let q = 1.0 + (flat + dz * dz) / (reach * reach);
                // One that stands in front of the light shows its dark side.
                let side = if dz > 0.35 * reach { 0.45 } else { 1.0 };
                out[l.channel] += n.open * n.tone / (q * q) * side;
            }
            if let Some(s) = star {
                let d = ((m[0] - s[0]).powi(2) + (m[1] - s[1]).powi(2) + m[2] * m[2]).sqrt();
                out[CHANNELS] = n.open / (1.0 + (d / (reach * 3.7)).powi(2));
            }
            out[CHANNELS + 1] = n.tone * (0.35 + 0.65 * n.open);
            // Snow lies on what is out in the open and does not hang.
            let hangs = (n.b[1] - n.a[1]) / reach;
            out[CHANNELS + 2] = smooth(0.55, 1.0, n.open) * (1.0 - smooth(0.02, 0.10, hangs));
            out
        };
        self.needles.iter().map(one).collect()
    }

    fn pixels(&self, lit: &[[f32; CHANNELS + 3]]) -> Needles {
        let part = 1.0 / (self.fine * self.fine) as f32;
        let mut out = Vec::new();
        for y in 0..self.h {
            for x in 0..self.w {
                let (mut cover, mut sum) = (0.0f32, [0.0f32; CHANNELS + 3]);
                for b in 0..self.fine {
                    for a in 0..self.fine {
                        let i = (y * self.fine + b) * self.w * self.fine + x * self.fine + a;
                        let n = self.which[i as usize];
                        if n == NONE {
                            continue;
                        }
                        cover += part;
                        for (s, v) in sum.iter_mut().zip(lit[n as usize]) {
                            *s += v * part;
                        }
                    }
                }
                if cover > 0.0 {
                    out.push(Pixel {
                        at: ((self.top + y) * self.across + self.left + x) as u32,
                        cover: cover.min(1.0),
                        lit: std::array::from_fn(|i| sum[i]),
                        star: sum[CHANNELS],
                        own: sum[CHANNELS + 1],
                        frost: sum[CHANNELS + 2],
                    });
                }
            }
        }
        Needles(out)
    }

    /// How much of a bulb at `at` shows between the needles, 0 to 1.
    fn shows(&self, at: P3, reach: f32) -> f32 {
        let fine = self.fine as f32;
        let (w, h) = (self.w * self.fine, self.h * self.fine);
        let cx = ((at[0] - self.left as f32) * fine).floor() as i32;
        let cy = ((at[1] - self.top as f32) * fine).floor() as i32;
        let (mut clear, mut all) = (0.0, 0.0);
        for y in (cy - 2)..=(cy + 2) {
            for x in (cx - 2)..=(cx + 2) {
                if x < 0 || y < 0 || x >= w || y >= h {
                    continue;
                }
                all += 1.0;
                if self.near[(y * w + x) as usize] < at[2] + reach * 0.13 {
                    clear += 1.0;
                }
            }
        }
        if all > 0.0 {
            clear / all
        } else {
            1.0
        }
    }
}

/// `v` at unit length.
fn unit(v: P3) -> P3 {
    let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt() + 1e-6;
    v.map(|c| c / len)
}

/// How far a spruce `half` wide each way reaches a share `t` of its height down from the tip.
pub(super) fn width_at(half: f32, t: f32) -> f32 {
    half * (0.05 + 0.95 * t.max(0.0).powf(0.92))
}

/// The end of a branch: something can hang there.
#[derive(Debug, Clone, Copy)]
pub(super) struct Tip {
    pub(super) at: P3,
    /// How far down the tree, and how far it comes toward the room (-1 to 1).
    pub(super) down: f32,
    pub(super) front: f32,
}

/// Grows a spruce into `heap`, its tip at `(x, top)`, `tall` high and `half` wide each way.
pub(super) fn spruce(
    heap: &mut Thicket,
    rng: &mut Rng,
    (x, top): (f32, f32),
    (tall, half): (f32, f32),
    u: f32,
) -> Vec<Tip> {
    let tiers = (tall / (21.0 * u)).round().clamp(8.0, 14.0);
    let mut tips = Vec::new();
    for k in 0..tiers as usize {
        let t = ((k as f32 + 0.35) / tiers).powf(0.95);
        let n = (6.0 + 10.0 * t) as usize;
        let turn = rng.unit() * TAU;
        for b in 0..n {
            let way = turn + TAU * (b as f32 + 0.5 * rng.unit()) / n as f32;
            let long = width_at(half, t) * (0.84 + 0.30 * rng.unit());
            let branch = Branch {
                from: [x, top + tall * (0.045 + 0.80 * t)],
                long,
                way: [way.cos(), way.sin()],
                t,
            };
            branch.grow(heap, rng, u);
            tips.push(Tip {
                at: branch.at(1.0),
                down: t,
                front: branch.way[1],
            });
        }
    }
    tips
}

/// One branch of a spruce.
struct Branch {
    from: [f32; 2],
    long: f32,
    way: [f32; 2],
    t: f32,
}

impl Branch {
    /// The place a share `s` of the way out: it hangs, and lifts again at the end.
    fn at(&self, s: f32) -> P3 {
        let out = self.long * s;
        let hang = (0.10 + 0.34 * self.t) * s.powf(1.25) - 0.17 * s.powi(4);
        [
            self.from[0] + self.way[0] * out,
            self.from[1] + self.long * hang + self.way[1] * out * TILT,
            self.way[1] * out,
        ]
    }

    fn grow(&self, heap: &mut Thicket, rng: &mut Rng, u: f32) {
        let m = (self.long / (3.4 * u)).max(5.0) as usize;
        let needle = (3.0 + 1.7 * self.t) * u;
        for j in 0..=m {
            let s = 0.08 + 0.92 * j as f32 / m as f32;
            let (p, next) = (self.at(s), self.at((s + 0.04).min(1.03)));
            let d = unit(std::array::from_fn(|i| next[i] - p[i]));
            // Dark by the trunk, open at the tips.
            let open = 0.06 + 0.94 * s * s;
            heap.brush(rng, p, d, (8, needle, 0.5), open);
            if j == 0 {
                continue;
            }
            for side in [-1.0, 1.0] {
                let long = self.long * 0.36 * (1.0 - 0.72 * s) * (0.7 + 0.5 * rng.unit());
                if long < 1.5 * u {
                    continue;
                }
                let e = unit([
                    d[0] * 0.62 - self.way[1] * side * 0.78,
                    d[1] * 0.62 + 0.08,
                    d[2] * 0.62 + self.way[0] * side * 0.78,
                ]);
                let q = (long / (2.6 * u)).ceil().max(2.0) as usize;
                for i in 0..=q {
                    let r = i as f32 / q as f32;
                    let sag = long * 0.16 * r * r + e[2] * long * r * TILT * 0.5;
                    let at = [
                        p[0] + e[0] * long * r,
                        p[1] + e[1] * long * r + sag,
                        p[2] + e[2] * long * r,
                    ];
                    let open = (open * (0.72 + 0.5 * r)).min(1.15);
                    heap.brush(rng, at, e, (4, needle * 0.95, 0.46), open);
                }
            }
        }
    }
}

/// Winds a garland `thick` each way along `line` into `heap`.
pub(super) fn garland(heap: &mut Thicket, rng: &mut Rng, line: &[[f32; 2]], thick: f32, u: f32) {
    let long = super::plan::length(line);
    let m = (long / (1.6 * u)).max(2.0) as usize;
    for i in 0..=m {
        let ([x, y], [dx, dy]) = super::plan::along(line, long * i as f32 / m as f32);
        heap.brush(rng, [x, y, 0.0], [dx, dy, 0.0], (7, thick * 0.8, 0.8), 0.38);
        for _ in 0..2 {
            let turn = rng.unit() * TAU;
            let on = if rng.unit() > 0.25 { 0.75 } else { -0.75 };
            let e = unit([
                dx * on - dy * turn.cos() * 0.8,
                dy * on + dx * turn.cos() * 0.8,
                turn.sin() * 0.8,
            ]);
            let sprig = thick * (0.85 + 0.7 * rng.unit());
            for q in 0..5 {
                let r = 0.15 + 0.85 * q as f32 / 4.0;
                let at = plus([x, y + sprig * 0.12 * r * r, 0.0], scaled(e, sprig * r));
                let open = 0.26 + 0.78 * r.powf(1.3);
                heap.brush(rng, at, e, (4, thick * 0.42, 0.45), open);
            }
        }
    }
}
