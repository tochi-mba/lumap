//! Every straight edge that runs along one side of an outline, near it: what
//! [`super::snap`] chooses from.
//!
//! The photo's gradient is read across the side at places all along it, its ridges are kept,
//! and each pair of offsets at the side's two ends is asked how many of those places have a
//! ridge on it. A line is therefore judged over the whole side, not at the one place where the
//! photo is loudest.

use crate::image::Gray;
use lumap_core::geom::Vec2;

/// How far apart, in pixels, the photo is read across a side.
const STEP: f64 = 0.5;
/// The weakest ridge that counts: a step of about 3 grey levels once smoothed.
const FAINT: f64 = 8.0;
/// The gradient must point within about 37 degrees of straight across the side.
const ALONG: f64 = 0.8;
/// The most places read along a side.
const PLACES: usize = 140;
/// About how many of them are asked in the search; the fit then takes them all.
const ASKED: usize = 45;
/// The share of a side's length left out at each end, where the corners are.
const ENDS: f64 = 0.06;
/// A line is looked at when an edge runs on this share of the side.
const LEAST: f64 = 0.24;
/// The most lines kept for each way the brightness steps.
const KEPT: usize = 6;
/// The steepest a line may lean against the side, as the tangent of the angle (14 degrees).
const LEAN: f64 = 0.25;
/// A camera pixel this bright has nothing left to show an edge with.
const BURNT: u8 = 250;
/// Room round the outline that is smoothed with it, in pixels.
const MARGIN: f64 = 6.0;

/// One photo's gradient inside a box of it.
struct Slopes {
    x: Vec<f32>,
    y: Vec<f32>,
}

/// The part of the photos round an outline, ready to be read.
pub(crate) struct Patch {
    left: usize,
    top: usize,
    w: usize,
    h: usize,
    photo: (f64, f64),
    white: Slopes,
    black: Option<Slopes>,
    burnt: Vec<f32>,
}

/// One straight edge near a side.
#[derive(Debug, Clone, Copy)]
pub struct Line {
    /// How far out of the outline it runs at the side's first end, in pixels.
    pub a: f64,
    /// And at its other end.
    pub b: f64,
    /// The share of the side it shows on, 0 to 1.
    pub shown: f64,
    /// How strong it is there.
    pub strength: f64,
}

impl Line {
    /// How far off the side it is at the end where it is further.
    pub fn furthest(&self) -> f64 {
        self.a.abs().max(self.b.abs())
    }

    /// Whether the two run apart by more than `px` somewhere on the side.
    pub fn apart(&self, other: &Self, px: f64) -> bool {
        (self.a - other.a).abs().max((self.b - other.b).abs()) > px
    }
}

/// What the photo shows along one side.
#[derive(Debug, Default)]
pub(crate) struct Beside {
    pub lines: Vec<Line>,
    /// The share of the side inside the camera's picture.
    pub inside: f64,
    /// The share of it that is burnt out.
    pub burnt: f64,
}

/// A side of the outline: its two ends and the way out of the outline, at unit length.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Side {
    /// First end of the side in undistorted camera pixels.
    pub a: Vec2,
    /// Second end of the side in undistorted camera pixels.
    pub b: Vec2,
    /// Unit vector pointing outward from the outline.
    pub out: Vec2,
}

/// A ridge of the gradient at one place along the side.
#[derive(Clone, Copy)]
struct Ridge {
    place: usize,
    along: f64,
    off: f64,
    strength: f64,
    lighter: bool,
}

/// Bilinear value of a box's buffer at a point of the box (a pixel's middle is at 0.5).
fn read(buf: &[f32], w: usize, h: usize, p: Vec2) -> f64 {
    crate::features::prepared::sample(buf, w, h, p)
}

/// Smooths a box of floats with a one-pixel Gaussian, edges clamped.
fn smooth(src: &[f32], w: usize, h: usize) -> Vec<f32> {
    let taps: Vec<f32> = (-3i32..=3)
        .map(|k| (-0.5 * f64::from(k * k)).exp() as f32)
        .collect();
    let sum: f32 = taps.iter().sum();
    let near = |i: usize, k: usize, n: usize| (i + k).saturating_sub(3).min(n - 1);
    let mut across = vec![0.0f32; w * h];
    let mut out = vec![0.0f32; w * h];
    for y in 0..h {
        for x in 0..w {
            let v: f32 = taps
                .iter()
                .enumerate()
                .map(|(k, t)| t * src[y * w + near(x, k, w)])
                .sum();
            across[y * w + x] = v / sum;
        }
    }
    for y in 0..h {
        for x in 0..w {
            let v: f32 = taps
                .iter()
                .enumerate()
                .map(|(k, t)| t * across[near(y, k, h) * w + x])
                .sum();
            out[y * w + x] = v / sum;
        }
    }
    out
}

/// The Sobel gradient of a smoothed box.
fn slopes(src: &[f32], w: usize, h: usize) -> Slopes {
    let g = smooth(src, w, h);
    let (mut gx, mut gy) = (vec![0.0f32; w * h], vec![0.0f32; w * h]);
    for y in 0..h {
        let (up, down) = (y.saturating_sub(1), (y + 1).min(h - 1));
        for x in 0..w {
            let (l, r) = (x.saturating_sub(1), (x + 1).min(w - 1));
            let v = |x: usize, y: usize| g[y * w + x];
            gx[y * w + x] =
                v(r, up) - v(l, up) + 2.0 * (v(r, y) - v(l, y)) + v(r, down) - v(l, down);
            gy[y * w + x] =
                v(l, down) - v(l, up) + 2.0 * (v(x, down) - v(x, up)) + v(r, down) - v(r, up);
        }
    }
    Slopes { x: gx, y: gy }
}

impl Patch {
    /// The photos round `outline` (camera pixels), as far as `reach` pixels off it. `None`
    /// when none of it is in the picture. `black` helps where the white photo is burnt out; it
    /// is left out when it is not the same size.
    pub(crate) fn new(white: &Gray, black: &Gray, outline: &[Vec2], reach: f64) -> Option<Self> {
        if !white.is_consistent() || white.width < 8 || white.height < 8 {
            return None;
        }
        let photo = (f64::from(white.width), f64::from(white.height));
        let room = reach + MARGIN;
        let (mut x0, mut y0) = photo;
        let (mut x1, mut y1) = (0.0f64, 0.0f64);
        for p in outline {
            x0 = x0.min(p.x - room);
            y0 = y0.min(p.y - room);
            x1 = x1.max(p.x + room);
            y1 = y1.max(p.y + room);
        }
        let (x0, y0) = (x0.max(0.0).floor(), y0.max(0.0).floor());
        let (x1, y1) = (x1.min(photo.0).ceil(), y1.min(photo.1).ceil());
        if !(x1 - x0 >= 8.0 && y1 - y0 >= 8.0) {
            return None;
        }
        let (left, top) = (x0 as usize, y0 as usize);
        let (w, h) = ((x1 - x0) as usize, (y1 - y0) as usize);
        let cut = |g: &Gray, f: &dyn Fn(u8) -> f32| -> Vec<f32> {
            let across = g.width as usize;
            (top..top + h)
                .flat_map(|y| g.data[y * across + left..y * across + left + w].iter())
                .map(|v| f(*v))
                .collect()
        };
        let same =
            black.is_consistent() && (black.width, black.height) == (white.width, white.height);
        Some(Self {
            left,
            top,
            w,
            h,
            photo,
            white: slopes(&cut(white, &<f32 as From<u8>>::from), w, h),
            black: same.then(|| slopes(&cut(black, &<f32 as From<u8>>::from), w, h)),
            burnt: smooth(&cut(white, &|v| if v >= BURNT { 1.0 } else { 0.0 }), w, h),
        })
    }

    fn holds(&self, p: Vec2) -> bool {
        p.x > 2.5 && p.y > 2.5 && p.x < self.photo.0 - 2.5 && p.y < self.photo.1 - 2.5
    }

    fn is_burnt(&self, at: Vec2) -> bool {
        read(&self.burnt, self.w, self.h, at) > 0.3
    }

    /// How the brightness changes along `out` at photo point `p`; zero where it does not
    /// change mostly that way, or outside the picture.
    fn rise(&self, p: Vec2, out: Vec2) -> f64 {
        if !self.holds(p) {
            return 0.0;
        }
        let at = p - Vec2::new(self.left as f64, self.top as f64);
        let from = match &self.black {
            Some(black) if self.is_burnt(at) => black,
            _ => &self.white,
        };
        let g = Vec2::new(
            read(&from.x, self.w, self.h, at),
            read(&from.y, self.w, self.h, at),
        );
        let rise = g.dot(out);
        if rise.abs() >= ALONG * g.length() {
            rise
        } else {
            0.0
        }
    }

    /// The straight edges within `reach` pixels of `side`. `bend` takes a straightened camera
    /// point to where the lens shows it in the photo.
    pub(crate) fn beside(&self, side: Side, reach: f64, bend: &dyn Fn(Vec2) -> Vec2) -> Beside {
        let len = side.a.distance(side.b);
        if !len.is_finite() || len < 8.0 || !reach.is_finite() {
            return Beside::default();
        }
        let places = ((len * (1.0 - 2.0 * ENDS)).round() as usize).clamp(12, PLACES);
        let half = (reach / STEP).round() as usize + 2;
        let width = 2 * half + 1;
        let along: Vec<f64> = (0..places)
            .map(|k| ENDS + (1.0 - 2.0 * ENDS) * (k as f64 + 0.5) / places as f64)
            .collect();
        let mut raw = vec![0.0f64; places * width];
        let (mut inside, mut burnt) = (0usize, 0usize);
        for (t, row) in along.iter().zip(raw.chunks_exact_mut(width)) {
            let p = bend(side.a.lerp(side.b, *t));
            if self.holds(p) {
                inside += 1;
                let at = p - Vec2::new(self.left as f64, self.top as f64);
                burnt += usize::from(self.is_burnt(at));
            }
            for (j, v) in row.iter_mut().enumerate() {
                *v = self.rise(
                    p + side.out.scale((j as f64 - half as f64) * STEP),
                    side.out,
                );
            }
        }
        let ridges = ridges(&raw, &along, width, half);
        let mut lines = Vec::new();
        for lighter in [false, true] {
            let mine: Vec<Ridge> = ridges
                .iter()
                .filter(|r| r.lighter == lighter)
                .copied()
                .collect();
            if mine.len() * 4 >= places {
                lines.extend(vote(&mine, &along, reach, len));
            }
        }
        Beside {
            lines,
            inside: inside as f64 / places as f64,
            burnt: burnt as f64 / places as f64,
        }
    }
}

/// The ridges across the side at every place, after averaging a few places along it.
fn ridges(raw: &[f64], along: &[f64], width: usize, half: usize) -> Vec<Ridge> {
    let places = along.len();
    let near = (places / 20).min(2);
    let mut out = Vec::new();
    let mut row = vec![0.0f64; width];
    for (k, t) in along.iter().enumerate() {
        for (j, v) in row.iter_mut().enumerate() {
            let sum: f64 = (0..=2 * near)
                .map(|d| raw[(k + d).saturating_sub(near).min(places - 1) * width + j])
                .sum();
            *v = sum / (2 * near + 1) as f64;
        }
        for (j, v) in row.windows(3).enumerate() {
            let (a, b, c) = (v[0].abs(), v[1].abs(), v[2].abs());
            if b < FAINT || b < a || b <= c {
                continue;
            }
            let den = a - 2.0 * b + c;
            let shift = if den < -1e-9 {
                (0.5 * (a - c) / den).clamp(-0.5, 0.5)
            } else {
                0.0
            };
            out.push(Ridge {
                place: k,
                along: *t,
                off: ((j + 1) as f64 - half as f64 + shift) * STEP,
                strength: b,
                lighter: v[1] > 0.0,
            });
        }
    }
    out
}

/// The lines most places agree on, each fitted to its ridges. Offsets at the two ends are
/// tried in half-pixel steps.
fn vote(ridges: &[Ridge], along: &[f64], reach: f64, len: f64) -> Vec<Line> {
    let places = along.len();
    let m = (reach / STEP).round() as i64;
    let half = m + 2;
    let width = (2 * half + 1) as usize;
    // How well an edge at each offset agrees with each place's ridges.
    let mut near = vec![0.0f32; places * width];
    for r in ridges {
        let mid = r.off / STEP;
        for j in (mid - 2.5).ceil() as i64..=(mid + 2.5).floor() as i64 {
            let Some(at) = usize::try_from(j + half).ok().filter(|at| *at < width) else {
                continue;
            };
            let agrees = (1.25 - (j as f64 * STEP - r.off).abs()).clamp(0.0, 1.0) as f32;
            let slot = &mut near[r.place * width + at];
            *slot = slot.max(agrees);
        }
    }
    let every = (places / ASKED).max(1);
    let asked: Vec<(usize, f64)> = along.iter().copied().enumerate().step_by(every).collect();
    let steepest = LEAN * len + 1.5;
    let mut tried: Vec<(f32, f64, f64)> = Vec::new();
    for a in -m..=m {
        for b in -m..=m {
            if (a - b).abs() as f64 * STEP > steepest {
                continue;
            }
            let (a, b) = (a as f64, b as f64);
            let sum: f32 = asked
                .iter()
                .map(|(k, t)| near[k * width + ((a + (b - a) * t).round() as i64 + half) as usize])
                .sum();
            let share = sum / asked.len() as f32;
            if f64::from(share) >= LEAST {
                tried.push((share, a * STEP, b * STEP));
            }
        }
    }
    tried.sort_by(|x, y| y.0.total_cmp(&x.0));
    let mut taken: Vec<(f64, f64)> = Vec::new();
    let mut lines: Vec<Line> = Vec::new();
    for (_, a, b) in tried {
        if taken.len() >= KEPT {
            break;
        }
        let same = |(p, q): &(f64, f64)| {
            (p - a).abs().max((q - b).abs()) < 1.6
                || (p + q - a - b).abs() < 2.4 && (q - p - b + a).abs() < 5.0
        };
        if taken.iter().any(same) {
            continue;
        }
        taken.push((a, b));
        if let Some(line) = fitted(ridges, places, a, b) {
            if lines.iter().all(|l| l.apart(&line, 1.0)) {
                lines.push(line);
            }
        }
    }
    lines
}

/// The line near offsets `a` and `b`, fitted to the ridges on it; stronger ones count more.
fn fitted(ridges: &[Ridge], places: usize, mut a: f64, mut b: f64) -> Option<Line> {
    let mut on: Vec<&Ridge> = Vec::new();
    for round in 0..3 {
        let limit = if round == 0 { 1.25 } else { 1.0 };
        on = ridges
            .iter()
            .filter(|r| (r.off - a - (b - a) * r.along).abs() <= limit)
            .collect();
        if on.len() < 6 {
            return None;
        }
        let (mut aa, mut ab, mut bb, mut ao, mut bo) = (0.0, 0.0, 0.0, 0.0, 0.0);
        for r in &on {
            let (w, p, q) = (r.strength.min(60.0), 1.0 - r.along, r.along);
            aa += w * p * p;
            ab += w * p * q;
            bb += w * q * q;
            ao += w * p * r.off;
            bo += w * q * r.off;
        }
        let det = aa * bb - ab * ab;
        if det.abs() < 1e-9 {
            return None;
        }
        a = (ao * bb - bo * ab) / det;
        b = (aa * bo - ab * ao) / det;
    }
    // Ridges come place by place, so equal places stand together.
    let mut at: Vec<usize> = on.iter().map(|r| r.place).collect();
    at.dedup();
    let mut strengths: Vec<f64> = on.iter().map(|r| r.strength).collect();
    strengths.sort_by(f64::total_cmp);
    Some(Line {
        a,
        b,
        shown: at.len() as f64 / places as f64,
        strength: strengths[strengths.len() / 2],
    })
}
