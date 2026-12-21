//! The projector's reach in a scan, and what lies at its border.
//!
//! The reach is the part of the projector's picture the camera decoded as lit. Past its border
//! the scan knows nothing: the light stops there on the wall (or the camera stopped reading
//! it), so the photo, the depth and the readings all end at once, and anything that looks for
//! a change finds one along the whole border. That line is the projector's own rectangle,
//! never an edge of the room.
//!
//! [`Reach::from_decoded`] makes it from a mask of the decoded pixels. Its outside is the
//! frame's own border and every undecoded pixel joined to it; a hole inside the picture (where
//! something hid the wall from the camera) is not outside, since the wall round it was seen.
//! [`Reach::border_distance`] is how far a place is from the border of the reach, the one
//! measure every rule here reads:
//!
//! - An edge counts as a room edge only where the scan saw wall on both sides of it. One that
//!   runs along the border, within [`Reach::band`] of it, has nothing decoded on its outer
//!   side, so it is dropped ([`Reach::keep_room_edges`]); one that runs across the border (the
//!   side of a door reaching the top of the picture) is kept, and so is any edge further in.
//!   A real edge of the room that lies along the border within the band (a corner of the wall
//!   that happens to meet the frame) cannot be told from the border, and is dropped as well.
//! - Room effects fade to nothing before the border ([`Reach::fade_rgba`]): no light within
//!   the band, full light from [`Reach::margin`] in, a smooth rise between.

use crate::image::Gray;
use crate::room_fields::{distance, Field, VecField};
use lumap_core::geom::Vec2;
use std::collections::VecDeque;

/// How far in from the border of the reach an edge along it is still taken for the border:
/// this share of the picture's shorter side, at least [`BAND_LEAST`] pixels. The camera's
/// blur at the beam's border and the edge finder's own smoothing both fit inside it.
pub const BAND_SHARE: f32 = 0.015;
/// The least band, in pixels.
pub const BAND_LEAST: f32 = 2.0;
/// The least band in the camera's own pixels: its blur at the beam's border spans a few of
/// them, however many of the projector's pixels each covers (see [`Reach::seen_by`]).
pub const BAND_CAMERA_PX: f32 = 4.0;
/// Room effects reach full light this share of the picture's shorter side in from the border
/// of the reach (and never less than half as far again as the band).
pub const FADE_SHARE: f32 = 0.04;
/// An edge runs across the border only when the cosine between its direction and the way
/// into the picture is at least this (within 30 degrees of it); anything else near the border,
/// the rounded corners of the border included, runs along it.
const ACROSS: f32 = 0.866;
/// The edge pixels round one are a blob, not a line, when their spread across is more than
/// this share of their spread along.
const BLOB: f32 = 0.5;
/// How far round an edge pixel its direction is read, pixels.
const LOOK: i64 = 2;
/// How many places along a line [`Reach::hugs_border`] looks at.
const ALONG_SAMPLES: u32 = 9;

/// The projector's reach in a scan's picture, at one size: see the module's notes.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Reach {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// How far each pixel is from the border of the reach: 0 outside it, 1 on a pixel at the
    /// frame's border, more further in.
    pub dt: Field,
    /// The unit direction from the nearest place outside the reach to each pixel: into the
    /// picture. Zero outside it.
    pub inward: VecField,
    /// Edges along the border this close to it are the border's ([`BAND_SHARE`]), pixels.
    pub band: f32,
    /// Room effects are at full light from this far in ([`FADE_SHARE`]), pixels.
    pub margin: f32,
    /// How much light a room effect keeps at each pixel, 0 to 1.
    pub fade: Field,
}

/// Where outside the reach is: every undecoded pixel joined (eight ways) to the frame's border.
fn outside(decoded: &Gray, fits: bool, (w, h): (u32, u32)) -> Vec<bool> {
    let n = w as usize * h as usize;
    let mut out = vec![false; n];
    if !fits || n == 0 {
        return out;
    }
    let open = |x: u32, y: u32| decoded.data[y as usize * w as usize + x as usize] == 0;
    let mut queue = VecDeque::new();
    for y in 0..h {
        for x in 0..w {
            let rim = x == 0 || y == 0 || x == w - 1 || y == h - 1;
            if rim && open(x, y) {
                out[y as usize * w as usize + x as usize] = true;
                queue.push_back((x, y));
            }
        }
    }
    while let Some((x, y)) = queue.pop_front() {
        for dy in -1..=1i64 {
            for dx in -1..=1i64 {
                let (xx, yy) = (i64::from(x) + dx, i64::from(y) + dy);
                if xx < 0 || yy < 0 || xx >= i64::from(w) || yy >= i64::from(h) {
                    continue;
                }
                let (xx, yy) = (xx as u32, yy as u32);
                let i = yy as usize * w as usize + xx as usize;
                if !out[i] && open(xx, yy) {
                    out[i] = true;
                    queue.push_back((xx, yy));
                }
            }
        }
    }
    out
}

/// A smooth rise from 0 at `t <= 0` to 1 at `t >= 1`.
fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The main direction of the edge pixels within [`LOOK`] of `(x, y)` (a unit vector), or `None`
/// when they make no line: too few, or a blob.
fn direction(edges: &Gray, x: u32, y: u32) -> Option<[f32; 2]> {
    let (w, h) = (i64::from(edges.width), i64::from(edges.height));
    let (mut sxx, mut syy, mut sxy, mut n) = (0.0f32, 0.0f32, 0.0f32, 0u32);
    for dy in -LOOK..=LOOK {
        for dx in -LOOK..=LOOK {
            let (xx, yy) = (i64::from(x) + dx, i64::from(y) + dy);
            if xx < 0 || yy < 0 || xx >= w || yy >= h || edges.at(xx, yy) == 0 {
                continue;
            }
            let (fx, fy) = (dx as f32, dy as f32);
            sxx += fx * fx;
            syy += fy * fy;
            sxy += fx * fy;
            n += 1;
        }
    }
    if n < 3 {
        return None;
    }
    // The spread's two axes: the larger is the line's direction.
    let half = 0.5 * (sxx + syy);
    let disc = (half * half - (sxx * syy - sxy * sxy)).max(0.0).sqrt();
    let (big, small) = (half + disc, half - disc);
    if big <= 1e-6 || small > BLOB * big {
        return None;
    }
    let v = if sxy.abs() > 1e-6 {
        [big - syy, sxy]
    } else if sxx >= syy {
        [1.0, 0.0]
    } else {
        [0.0, 1.0]
    };
    let len = v[0].hypot(v[1]);
    (len > 1e-6).then(|| [v[0] / len, v[1] / len])
}

impl Reach {
    /// A reach that is the whole frame: only the frame's own border is its border. What a
    /// source with no scan, or a scan without a map, is given.
    #[must_use]
    pub fn whole(width: u32, height: u32) -> Self {
        Self::from_decoded(&Gray::new(0, 0), (width, height))
    }

    /// The reach of a picture of `size` whose decoded pixels are those of `decoded` above 0. A
    /// mask of another size reads as decoded everywhere (the frame's border is still the
    /// border).
    #[must_use]
    pub fn from_decoded(decoded: &Gray, size: (u32, u32)) -> Self {
        Self::seen_by(decoded, size, 0.0)
    }

    /// [`Reach::from_decoded`] for a camera each of whose pixels covers `camera_px` pixels of
    /// this picture across: the band is at least [`BAND_CAMERA_PX`] of them, and at most
    /// [`FADE_SHARE`] of the picture's shorter side, so a coarse camera's wider blur still
    /// fits inside it.
    #[must_use]
    pub fn seen_by(decoded: &Gray, size: (u32, u32), camera_px: f32) -> Self {
        let (w, h) = size;
        let fits = decoded.width == w && decoded.height == h && decoded.is_consistent();
        let out = outside(decoded, fits, size);
        // The frame with a ring of outside round it, so its own border counts as outside.
        let (pw, ph) = (w + 2, h + 2);
        let marks = Gray::from_fn(pw, ph, |x, y| {
            let ring = x == 0 || y == 0 || x == pw - 1 || y == ph - 1;
            if ring || out[(y - 1) as usize * w as usize + (x - 1) as usize] {
                255
            } else {
                0
            }
        });
        let d = distance(&marks);
        let dt = Field::from_fn(w, h, |x, y| d.dt.get(x + 1, y + 1));
        let mut inward = VecField::new(w, h);
        for y in 0..h {
            for x in 0..w {
                let i = y as usize * w as usize + x as usize;
                inward.data[i] = d.grad.data[(y + 1) as usize * pw as usize + (x + 1) as usize];
            }
        }
        let short = w.min(h) as f32;
        let blur = if camera_px.is_finite() {
            (BAND_CAMERA_PX * camera_px).min(FADE_SHARE * short)
        } else {
            0.0
        };
        let band = (BAND_SHARE * short).max(blur).max(BAND_LEAST);
        let margin = (FADE_SHARE * short).max(1.5 * band);
        let mut fade = Field::new(w, h);
        for (f, d) in fade.data.iter_mut().zip(&dt.data) {
            *f = smooth((*d - band) / (margin - band));
        }
        Self {
            width: w,
            height: h,
            dt,
            inward,
            band,
            margin,
            fade,
        }
    }

    /// How far `p` (pixels, centres at `x + 0.5`) is from the border of the reach: 0 outside
    /// it. 0 for a reach of no size.
    #[must_use]
    pub fn border_distance(&self, p: [f32; 2]) -> f32 {
        if self.dt.data.is_empty() {
            return 0.0;
        }
        self.dt.sample(p[0], p[1]).max(0.0)
    }

    /// How much light a room effect keeps at `p`: 0 within [`Reach::band`] of the border, 1
    /// from [`Reach::margin`] in.
    #[must_use]
    pub fn fade_at(&self, p: [f32; 2]) -> f32 {
        if self.fade.data.is_empty() {
            return 0.0;
        }
        self.fade.sample(p[0], p[1]).clamp(0.0, 1.0)
    }

    /// Fades a frame of this reach's size (RGBA, four bytes a pixel) to nothing before the
    /// border: every channel times [`Reach::fade`], so it holds whether the frame is read with
    /// its colour premultiplied or not. A frame of another size is left as it is.
    pub fn fade_rgba(&self, rgba: &mut [u8]) {
        if rgba.len() != self.fade.data.len() * 4 {
            return;
        }
        for (px, f) in rgba.chunks_exact_mut(4).zip(&self.fade.data) {
            if *f >= 1.0 {
                continue;
            }
            for c in px.iter_mut() {
                *c = (f32::from(*c) * f).round().clamp(0.0, 255.0) as u8;
            }
            // What is left transparent is true black, as every effect leaves it.
            if px[3] == 0 {
                px.fill(0);
            }
        }
    }

    /// `edges` (anything above 0, at this reach's size) without the ones that are the border
    /// of the reach: an edge pixel outside it, or within [`Reach::band`] of its border and
    /// running along it, is dropped; one that runs across the border, or lies further in, is
    /// kept. Edges of another size are returned as they are.
    #[must_use]
    pub fn keep_room_edges(&self, edges: &Gray) -> Gray {
        let fits = (edges.width, edges.height) == (self.width, self.height)
            && edges.is_consistent()
            && self.dt.data.len() == edges.data.len();
        let mut out = edges.clone();
        if !fits {
            return out;
        }
        for y in 0..self.height {
            for x in 0..self.width {
                if edges.get(x, y) == 0 {
                    continue;
                }
                let d = self.dt.get(x, y);
                if d > self.band {
                    continue;
                }
                let n = self.inward.get(x, y);
                let crosses = d > 0.0
                    && direction(edges, x, y)
                        .is_some_and(|e| (e[0] * n[0] + e[1] * n[1]).abs() >= ACROSS);
                if !crosses {
                    out.set(x, y, 0);
                }
            }
        }
        out
    }

    /// The room's edges in the photo the projector "sees" (`grey`, its luma at this reach's
    /// size): the edge finder's lines, without the border of the reach. What a scan keeps as
    /// its edges, and so what Trace the room, the scan's preview and every room effect read.
    #[must_use]
    pub fn room_edges(&self, grey: &Gray) -> Gray {
        let found = crate::features::canny(&crate::features::blur(grey, 1.2), 25.0, 70.0);
        self.keep_room_edges(&found)
    }

    /// Whether the line from `a` to `b` (pixels of this reach) lies along the border of the
    /// reach: every place along it within one and a half times [`Reach::band`] of the border,
    /// or outside it. What a straight edge found some other way is judged by.
    #[must_use]
    pub fn hugs_border(&self, a: Vec2, b: Vec2) -> bool {
        if self.dt.data.is_empty() || !a.is_finite() || !b.is_finite() {
            return false;
        }
        (0..ALONG_SAMPLES).all(|k| {
            let p = a.lerp(b, f64::from(k) / f64::from(ALONG_SAMPLES - 1));
            self.border_distance([p.x as f32, p.y as f32]) <= 1.5 * self.band
        })
    }

    /// Whether the outline through `points` (pixels of this reach) is the reach's own: every
    /// one of its sides lies along the border.
    #[must_use]
    pub fn is_outline(&self, points: &[Vec2]) -> bool {
        points.len() >= 3
            && points
                .iter()
                .zip(points.iter().cycle().skip(1))
                .all(|(a, b)| self.hugs_border(*a, *b))
    }

    /// Whether pixel `(x, y)` is unknown ground: outside the reach or within [`Reach::band`] of
    /// its border, where the scan cannot tell an edge, a step or a shadow from the end of the
    /// light. False outside the frame or for a reach of no size.
    #[must_use]
    pub fn is_unknown(&self, x: u32, y: u32) -> bool {
        x < self.width && y < self.height && self.dt.get(x, y) <= self.band
    }
}

#[cfg(test)]
#[path = "reach_tests.rs"]
mod tests;
