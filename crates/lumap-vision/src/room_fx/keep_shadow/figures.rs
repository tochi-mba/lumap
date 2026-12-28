//! The shapes [`super::KeepShadow`] has taken, as figures: who is who in a mask, each one's
//! outline small enough to keep thirty of them, and how one is drawn when it stands, scratches
//! its head, walks and stands in line.
//!
//! An outline is kept as how far each point is from its edge, so it stays sharp at any size.
//! It is all there is of a person: a dark shape, in memory only.

use super::paint::{brighten, screen, Glow};
use crate::image::Rgba;

/// The size of a kept outline.
pub(super) const SPRITE: (usize, usize) = (96, 144);
/// How many steps of an outline's bytes are one of its pixels.
const FINE: f32 = 8.0;
/// Further than anything in an outline.
const FAR: f32 = 1e4;
/// The most groups of joined cells, and people cut out of them, one pose may have.
pub(super) const MOST_SHAPES: usize = 48;
/// The most people one joined shape is cut into.
const MOST_CUTS: usize = 12;
/// How far the light round a figure reaches, in pixels of a frame 360 high.
const RIM: f32 = 9.0;

/// One part of a drawn body: a line `r` thick from `a` to `b`, in the frame's pixels.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Limb {
    a: [f32; 2],
    b: [f32; 2],
    r: f32,
}

/// The parts of a drawn body.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Body {
    limbs: [Limb; 20],
    len: usize,
}

impl Body {
    fn put(&mut self, a: [f32; 2], b: [f32; 2], r: f32) {
        if let Some(l) = self.limbs.get_mut(self.len) {
            *l = Limb { a, b, r };
            self.len += 1;
        }
    }
}

/// How somebody stands who faces us, scratching their head.
#[derive(Debug, Clone, Copy)]
pub(super) struct Stance {
    /// The middle of the body and the ground under it.
    pub at: [f32; 2],
    pub tall: f32,
    /// How far turned toward us, 0 to 1.
    pub wide: f32,
    /// How thick the body is, 0 (a line) to 1.
    pub flesh: f32,
    pub sway: f32,
    pub tilt: f32,
    /// How far the hand is up at the head, 0 to 1, on which side, and its scratching.
    pub hand: f32,
    pub side: f32,
    pub scratch: f32,
}

/// Somebody who faces us.
pub(super) fn facing(s: &Stance) -> Body {
    let mut out = Body::default();
    let h = s.tall;
    let r = h * s.flesh;
    let p = |x: f32, y: f32| {
        let x = (x + s.sway * y * y) * h * s.wide;
        [s.at[0] + x, s.at[1] - y * h]
    };
    let head = p(s.tilt, 0.925);
    out.put(head, [head[0], head[1] - 0.02 * h], 0.068 * r);
    out.put(p(s.tilt * 0.5, 0.86), p(0.0, 0.8), 0.033 * r);
    out.put(p(0.0, 0.745), p(0.0, 0.56), 0.070 * r);
    for side in [-1.0f32, 1.0] {
        out.put(p(side * 0.085, 0.78), p(side * 0.045, 0.52), 0.044 * r);
        out.put(p(side * 0.052, 0.5), p(side * 0.066, 0.27), 0.045 * r);
        out.put(p(side * 0.066, 0.27), p(side * 0.076, 0.03), 0.032 * r);
        out.put(p(side * 0.076, 0.02), p(side * 0.108, 0.02), 0.02 * r);
        let (mut elbow, mut hand) = ([side * 0.165, 0.61], [side * 0.17, 0.45]);
        if side * s.side > 0.0 {
            let up = |a: [f32; 2], b: [f32; 2]| {
                [a[0] + (b[0] - a[0]) * s.hand, a[1] + (b[1] - a[1]) * s.hand]
            };
            elbow = up(elbow, [side * 0.25, 0.84]);
            hand = up(hand, [side * 0.075 + s.tilt + s.scratch, 0.965]);
        }
        let (e, w) = (p(elbow[0], elbow[1]), p(hand[0], hand[1]));
        out.put(p(side * 0.095, 0.785), e, 0.031 * r);
        out.put(e, w, 0.026 * r);
        out.put(w, w, 0.032 * r);
    }
    out
}

/// Somebody seen from the side who walks `way` (1 right, -1 left), `steps` steps along.
pub(super) fn walking(at: [f32; 2], h: f32, steps: f32, way: f32, wide: f32) -> Body {
    let mut out = Body::default();
    let (s, c) = (steps * std::f32::consts::PI).sin_cos();
    let bob = 0.012 * c.abs() * h;
    let p = |x: f32, y: f32| {
        let up = if y > 0.1 { bob } else { 0.0 };
        [at[0] + way * x * h * wide, at[1] - y * h - up]
    };
    out.put(p(0.025, 0.925), p(0.03, 0.93), 0.066 * h);
    out.put(p(0.01, 0.86), p(0.0, 0.8), 0.034 * h);
    out.put(p(0.0, 0.76), p(-0.005, 0.54), 0.062 * h);
    for leg in [1.0f32, -1.0] {
        // The leg that comes forward bends.
        let swing = 0.42 * s * leg;
        let lift = (-c * leg).max(0.0) * 0.5;
        let thigh = swing + lift * 0.35;
        let knee = [0.25 * thigh.sin(), 0.5 - 0.25 * thigh.cos()];
        let shin = swing - lift;
        let foot = [
            knee[0] + 0.24 * shin.sin(),
            (knee[1] - 0.24 * shin.cos()).max(0.02),
        ];
        out.put(p(0.0, 0.5), p(knee[0], knee[1]), 0.047 * h);
        out.put(p(knee[0], knee[1]), p(foot[0], foot[1]), 0.034 * h);
        out.put(p(foot[0], foot[1]), p(foot[0] + 0.06, foot[1]), 0.02 * h);
        let arm = -0.5 * s * leg;
        let elbow = [0.16 * arm.sin(), 0.78 - 0.16 * arm.cos()];
        let fore = arm + 0.45;
        let hand = [elbow[0] + 0.15 * fore.sin(), elbow[1] - 0.15 * fore.cos()];
        out.put(p(0.0, 0.78), p(elbow[0], elbow[1]), 0.03 * h);
        out.put(p(elbow[0], elbow[1]), p(hand[0], hand[1]), 0.025 * h);
    }
    out
}

/// How dark and how rimmed a figure is drawn.
#[derive(Debug, Clone, Copy)]
pub(super) struct Ink {
    pub dark: f32,
    pub rim: f32,
    pub hot: [f32; 3],
}

/// Darkens the straight pixel `px` by a figure whose edge is `inside` pixels away (more than 0
/// within it), and lights the paint just round it. Never lights a dark place.
#[inline]
fn stain(px: &mut [u8], inside: f32, reach: f32, ink: &Ink) {
    if px[3] == 0 {
        return;
    }
    if inside > -1.2 {
        let t = ((inside + 1.2) / 2.4).min(1.0);
        let keep = 1.0 - t * t * (3.0 - 2.0 * t) * ink.dark;
        px[3] = (f32::from(px[3]) * keep) as u8;
        if px[3] == 0 {
            px.fill(0);
        }
    } else {
        lift(px, inside, reach, ink);
    }
}

/// The light round a figure, `-inside` pixels outside its edge.
#[inline]
fn lift(px: &mut [u8], inside: f32, reach: f32, ink: &Ink) {
    let near = 1.0 + inside / reach;
    if near <= 0.0 || inside > 0.0 || px[3] < 8 {
        return;
    }
    let lit = (f32::from(px[3]) / 102.0).min(1.0) * near * near * 0.95 * ink.rim * ink.dark;
    if lit > 0.004 {
        brighten(px, ink.hot.map(|c| c * lit));
    }
}

/// The pixels from `lo` to `hi` that are in a frame `n` wide.
fn span(lo: f32, hi: f32, n: u32) -> std::ops::Range<usize> {
    let from = lo.floor().clamp(0.0, n as f32) as usize;
    let to = hi.ceil().clamp(0.0, n as f32) as usize;
    from..to.max(from)
}

/// Goes over the pixels near one limb with how far inside it each is.
fn along(out: &mut Rgba, l: &Limb, more: f32, mut f: impl FnMut(&mut [u8], f32)) {
    if !l.a.iter().chain(&l.b).chain([&l.r]).all(|v| v.is_finite()) || l.r <= 0.0 {
        return;
    }
    let pad = l.r + more;
    let ab = [l.b[0] - l.a[0], l.b[1] - l.a[1]];
    let long = (ab[0] * ab[0] + ab[1] * ab[1]).max(1e-6);
    let xs = span(
        l.a[0].min(l.b[0]) - pad,
        l.a[0].max(l.b[0]) + pad,
        out.width,
    );
    let ys = span(
        l.a[1].min(l.b[1]) - pad,
        l.a[1].max(l.b[1]) + pad,
        out.height,
    );
    let stride = out.width as usize * 4;
    for y in ys {
        let dy = y as f32 + 0.5 - l.a[1];
        for x in xs.clone() {
            let dx = x as f32 + 0.5 - l.a[0];
            let t = ((dx * ab[0] + dy * ab[1]) / long).clamp(0.0, 1.0);
            let (ex, ey) = (dx - ab[0] * t, dy - ab[1] * t);
            let d2 = ex * ex + ey * ey;
            if d2 < pad * pad {
                let i = y * stride + x * 4;
                f(&mut out.data[i..i + 4], l.r - d2.sqrt());
            }
        }
    }
}

/// How far the light round a figure reaches in a frame `h` high.
fn rim_reach(h: u32) -> f32 {
    (RIM * h as f32 / 360.0).max(2.0)
}

/// Draws a body in the dark, on a finished (straight) picture.
pub(super) fn draw_body(out: &mut Rgba, body: &Body, ink: &Ink) {
    let limbs = &body.limbs[..body.len];
    let reach = rim_reach(out.height);
    if ink.rim > 0.0 {
        // The light first and all round, so that no part's light falls on another part.
        for l in limbs {
            along(out, l, reach, |px, d| lift(px, d, reach, ink));
        }
    }
    let dark = Ink { rim: 0.0, ..*ink };
    for l in limbs {
        along(out, l, 1.2, |px, d| stain(px, d, reach, &dark));
    }
}

/// A stroke of light from `a` to `b`, `r` thick: the marks beside a head that is scratched.
pub(super) fn draw_mark(out: &mut Rgba, a: [f32; 2], b: [f32; 2], r: f32, light: [f32; 3]) {
    let l = Limb { a, b, r };
    along(out, &l, 1.0, |px, d| {
        let k = (d + 0.8).clamp(0.0, 1.0);
        screen(px, light.map(|c| c * k));
    });
}

/// One outline as it was taken: where it stood, and how it is measured.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Outline {
    /// The middle of its box, and the ground under it.
    pub at: [f32; 2],
    pub tall: f32,
    /// How many of the frame's pixels one of its own is.
    scale: f32,
    /// The body's middle beside the box's, and the head's top under the box's, in its height.
    pub body: f32,
    pub head: f32,
}

/// A shape's box in the frame's pixels.
#[derive(Debug, Clone, Copy)]
pub(super) struct Bounds {
    pub lo: [usize; 2],
    pub hi: [usize; 2],
    pub count: usize,
}

impl Default for Bounds {
    fn default() -> Self {
        Self {
            lo: [usize::MAX; 2],
            hi: [0; 2],
            count: 0,
        }
    }
}

impl Bounds {
    pub fn add(&mut self, x: usize, y: usize) {
        self.lo = [self.lo[0].min(x), self.lo[1].min(y)];
        self.hi = [self.hi[0].max(x + 1), self.hi[1].max(y + 1)];
        self.count += 1;
    }
}

/// Takes the outline of what `dark` says is in `bounds` into `to`, with `far` to work in.
pub(super) fn outline(
    bounds: &Bounds,
    dark: impl Fn(usize, usize) -> bool,
    to: &mut [u8],
    far: &mut [[f32; 2]],
) -> Outline {
    let (sw, sh) = SPRITE;
    let wide = (bounds.hi[0] - bounds.lo[0]) as f32;
    let tall = (bounds.hi[1] - bounds.lo[1]) as f32;
    let scale = (tall * 1.24 / sh as f32).max(wide * 1.14 / sw as f32);
    let mid = [
        (bounds.lo[0] + bounds.hi[0]) as f32 * 0.5,
        (bounds.lo[1] + bounds.hi[1]) as f32 * 0.5,
    ];
    for (i, f) in far.iter_mut().enumerate() {
        let x = mid[0] + ((i % sw) as f32 + 0.5 - sw as f32 * 0.5) * scale;
        let y = mid[1] + ((i / sw) as f32 + 0.5 - sh as f32 * 0.5) * scale;
        let within = x >= bounds.lo[0] as f32
            && y >= bounds.lo[1] as f32
            && x < bounds.hi[0] as f32
            && y < bounds.hi[1] as f32;
        *f = if within && dark(x as usize, y as usize) {
            [FAR, 0.0]
        } else {
            [0.0, FAR]
        };
    }
    spread(far, sw);
    for (t, f) in to.iter_mut().zip(far.iter()) {
        *t = ((f[0] - f[1]) * FINE + 128.0).clamp(0.0, 255.0) as u8;
    }
    let mut out = Outline {
        at: [mid[0], bounds.hi[1] as f32],
        tall,
        scale,
        body: 0.0,
        head: 0.0,
    };
    // The body is where most of it is, a third to six tenths of the way down.
    let row = |share: f32| ((sh as f32 * 0.5) + (share - 0.5) * tall / scale).max(0.0) as usize;
    let (mut sum, mut count) = (0.0f32, 0.0f32);
    for y in row(0.3)..row(0.6).min(sh) {
        for x in 0..sw {
            if to[y * sw + x] > 128 {
                sum += x as f32 + 0.5;
                count += 1.0;
            }
        }
    }
    if count > 0.0 {
        let x = sum / count;
        out.body = (x - sw as f32 * 0.5) * scale / tall;
        let near = (0.02 * tall / scale).max(1.0);
        let cols = (x - near).max(0.0) as usize..((x + near) as usize + 1).min(sw);
        // Up from the chest to where it ends: a hand held over a head is not the head.
        let on = |y: usize| cols.clone().any(|x| to[y * sw + x] > 128);
        let chest = (row(0.3)..row(0.6).min(sh)).find(|y| on(*y));
        if let Some(chest) = chest {
            let top = (0..chest).rev().find(|y| !on(*y)).map_or(0, |y| y + 1);
            out.head = ((top as f32 - row(0.0) as f32) * scale / tall).clamp(0.0, 0.6);
        }
    }
    out
}

/// Turns 0s in both of `far`'s numbers into how far the nearest one is, in two passes.
fn spread(far: &mut [[f32; 2]], cols: usize) {
    const ACROSS: f32 = 1.414;
    let n = far.len();
    let near = |far: &mut [[f32; 2]], i: usize, j: usize, d: f32| {
        let other = far[j];
        for (a, b) in far[i].iter_mut().zip(other) {
            *a = a.min(b + d);
        }
    };
    for i in 0..n {
        let (x, y) = (i % cols, i / cols);
        if x > 0 {
            near(far, i, i - 1, 1.0);
        }
        if y > 0 {
            near(far, i, i - cols, 1.0);
            if x > 0 {
                near(far, i, i - cols - 1, ACROSS);
            }
            if x + 1 < cols {
                near(far, i, i - cols + 1, ACROSS);
            }
        }
    }
    for i in (0..n).rev() {
        let x = i % cols;
        if x + 1 < cols {
            near(far, i, i + 1, 1.0);
        }
        if i + cols < n {
            near(far, i, i + cols, 1.0);
            if x > 0 {
                near(far, i, i + cols - 1, ACROSS);
            }
            if x + 1 < cols {
                near(far, i, i + cols + 1, ACROSS);
            }
        }
    }
}

/// How a kept outline is drawn.
#[derive(Debug, Clone, Copy)]
pub(super) struct Pose {
    pub at: [f32; 2],
    pub tall: f32,
    pub wide: f32,
    pub sway: f32,
    pub tilt: f32,
    /// How much of its edge is worn away, in its height.
    pub worn: f32,
    /// Its light may fall under its feet.
    pub under: bool,
}

/// Draws a kept outline in the dark, on a finished (straight) picture.
pub(super) fn draw_outline(out: &mut Rgba, o: &Outline, kept: &[u8], p: &Pose, ink: &Ink) {
    let (sw, sh) = SPRITE;
    let sane = p.at.iter().chain([&p.tall, &p.wide]).all(|v| v.is_finite());
    if !sane || p.tall < 2.0 || p.wide < 0.03 || ink.dark <= 0.0 || kept.len() < sw * sh {
        return;
    }
    let reach = rim_reach(out.height);
    // The frame's pixels to one of the outline's at the size it is drawn.
    let px = o.scale * p.tall / o.tall.max(1.0);
    let half = sw as f32 * 0.5 * px * p.wide + reach;
    let under = if p.under { reach } else { 1.0 };
    let xs = span(p.at[0] - half, p.at[0] + half, out.width);
    let ys = span(p.at[1] - p.tall - reach, p.at[1] + under, out.height);
    let stride = out.width as usize * 4;
    let step = 1.0 / (px * p.wide);
    for y in ys {
        let up = (p.at[1] - (y as f32 + 0.5)) / p.tall;
        let high = up.clamp(0.0, 1.0);
        let nod = ((up - (1.0 - o.head - 0.17)) / 0.17).clamp(0.0, 1.5);
        let aside = (p.sway * high * high + p.tilt * nod) * p.tall;
        let v = (0.5 - up) * p.tall / px + sh as f32 * 0.5 - 0.5;
        let (v0, tv) = floor_in(v, sh);
        let (top, bottom) = (&kept[v0 * sw..][..sw], &kept[(v0 + 1) * sw..][..sw]);
        let row = &mut out.data[y * stride..(y + 1) * stride];
        for x in xs.clone() {
            let u = (x as f32 + 0.5 - p.at[0] - aside) * step + sw as f32 * 0.5 - 0.5;
            if u < -0.5 || u > sw as f32 - 0.5 {
                continue;
            }
            let (u0, tu) = floor_in(u, sw);
            let mix = |r: &[u8]| f32::from(r[u0]) + (f32::from(r[u0 + 1]) - f32::from(r[u0])) * tu;
            let (a, b) = (mix(top), mix(bottom));
            let d = ((a + (b - a) * tv - 128.0) / FINE) * px - p.worn * p.tall;
            if d > -reach {
                stain(&mut row[x * 4..x * 4 + 4], d, reach, ink);
            }
        }
    }
}

/// The whole and the rest of `v`, kept so that the whole and the next are both under `n`.
#[inline]
fn floor_in(v: f32, n: usize) -> (usize, f32) {
    let v = v.clamp(0.0, n as f32 - 1.001);
    let whole = v as usize;
    (whole, v - whole as f32)
}

/// Who is who in a mask, on the grid of light: every cell of a shape has a number from 1.
#[derive(Debug, Clone)]
pub(super) struct Who {
    pub of: Vec<u8>,
    stack: Vec<u32>,
    next: Vec<u32>,
    across: Vec<f32>,
    pub count: usize,
}

impl Who {
    pub fn new(cells: usize, cols: usize) -> Self {
        Self {
            of: vec![0; cells],
            stack: Vec::with_capacity(cells),
            next: Vec::with_capacity(cells),
            across: vec![0.0; cols],
            count: 0,
        }
    }

    pub fn clear(&mut self) {
        self.of.fill(0);
        self.count = 0;
    }

    /// Numbers the joined shapes among the cells for which `dark` is true (a cell apart still
    /// counts as joined), and cuts a group into its people: between two bodies where the group
    /// is thinnest, each limb with the body it grows from.
    pub fn tell(&mut self, glow: &Glow, dark: impl Fn(usize) -> bool) {
        let (cols, rows) = (glow.cols, glow.rows);
        self.clear();
        // Marked, not yet looked at: 255. The cells right beside a shape belong to it.
        for i in 0..cols * rows {
            if !dark(i) {
                continue;
            }
            let (x, y) = (i % cols, i / cols);
            for yy in y.saturating_sub(1)..=(y + 1).min(rows - 1) {
                for xx in x.saturating_sub(1)..=(x + 1).min(cols - 1) {
                    self.of[yy * cols + xx] = 255;
                }
            }
        }
        for start in 0..cols * rows {
            if self.of[start] != 255 {
                continue;
            }
            // Everything joined to it: 254, gathered in `stack`, which stays the list of it.
            self.stack.clear();
            self.stack.push(start as u32);
            self.of[start] = 254;
            let mut at = 0;
            while at < self.stack.len() {
                let i = self.stack[at] as usize;
                at += 1;
                for j in beside(i, cols, rows).into_iter().flatten() {
                    if self.of[j] == 255 {
                        self.of[j] = 254;
                        self.stack.push(j as u32);
                    }
                }
            }
            self.cut(cols, rows);
        }
    }

    /// Numbers the people of the shape in `stack`.
    fn cut(&mut self, cols: usize, rows: usize) {
        self.across.fill(0.0);
        for &i in &self.stack {
            self.across[i as usize % cols] += 1.0;
        }
        let soft = |x: usize| {
            let from = x.saturating_sub(2);
            let to = (x + 3).min(cols);
            self.across[from..to].iter().sum::<f32>() / 5.0
        };
        let most = (0..cols).map(soft).fold(0.0f32, f32::max);
        let apart = (rows as f32 * 0.12).max(3.0) as usize;
        let mut bodies = [0usize; MOST_CUTS];
        let mut found = 0usize;
        let mut least = f32::MAX;
        for x in 0..cols {
            let here = soft(x);
            least = least.min(here);
            let before = if x > 0 { soft(x - 1) } else { 0.0 };
            let after = if x + 1 < cols { soft(x + 1) } else { 0.0 };
            if here < before || here <= after || here < 0.35 * most {
                continue;
            }
            let Some(last) = found.checked_sub(1).map(|f| bodies[f]) else {
                bodies[0] = x;
                found = 1;
                least = here;
                continue;
            };
            if least < 0.6 * here.min(soft(last)) && x - last > apart && found < MOST_CUTS {
                bodies[found] = x;
                found += 1;
                least = here;
            } else if here > soft(last) {
                bodies[found - 1] = x;
                least = here;
            }
        }
        // Each body's own middle first: the longest run down its columns, so that somebody
        // else's arm over their head is not taken for theirs. Then outward from them all at
        // once, no limb longer than its body is.
        let (first, bodies) = (self.count, &bodies[..found.max(1)]);
        self.count = (first + bodies.len()).min(MOST_SHAPES - 1);
        let number = |k: usize| (first + k).min(MOST_SHAPES - 2) as u8 + 1;
        let Self {
            of, stack, next, ..
        } = self;
        let mut long = [0usize; MOST_CUTS];
        next.clear();
        for (k, body) in bodies.iter().enumerate() {
            for x in body.saturating_sub(2)..=(body + 2).min(cols - 1) {
                let run = longest_run(rows, |y| of[y * cols + x] == 254);
                long[k] = long[k].max(run.len());
                for y in run {
                    of[y * cols + x] = number(k);
                    next.push((y * cols + x) as u32);
                }
            }
        }
        for limited in [true, false] {
            let (mut at, mut away, mut ring) = (0, 0, next.len());
            while at < next.len() {
                if at == ring {
                    away += 1;
                    ring = next.len();
                }
                let i = next[at] as usize;
                at += 1;
                let own = usize::from(of[i]).saturating_sub(first + 1);
                if limited && away >= long[own.min(MOST_CUTS - 1)] {
                    continue;
                }
                for j in beside(i, cols, rows).into_iter().flatten() {
                    if of[j] == 254 {
                        of[j] = of[i];
                        next.push(j as u32);
                    }
                }
            }
        }
        // A shape with no body to grow from is one of its own.
        for &i in stack.iter() {
            if of[i as usize] == 254 {
                of[i as usize] = number(0);
            }
        }
    }

    pub fn capacity(&self) -> usize {
        self.of.capacity() + self.stack.capacity() + self.next.capacity() + self.across.capacity()
    }
}

/// The longest run of the first `n` numbers for which `on` is true.
fn longest_run(n: usize, on: impl Fn(usize) -> bool) -> std::ops::Range<usize> {
    let mut best = 0..0usize;
    let mut from = 0;
    for i in 0..=n {
        if i == n || !on(i) {
            if i - from > best.len() {
                best = from..i;
            }
            from = i + 1;
        }
    }
    best
}

/// The four cells beside `i`, those there are.
#[inline]
fn beside(i: usize, cols: usize, rows: usize) -> [Option<usize>; 4] {
    let (x, y) = (i % cols, i / cols);
    [
        (x > 0).then(|| i.wrapping_sub(1)),
        (x + 1 < cols).then_some(i + 1),
        (y > 0).then(|| i.wrapping_sub(cols)),
        (y + 1 < rows).then_some(i + cols),
    ]
}
