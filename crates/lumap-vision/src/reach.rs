//! The projector's reach in a scan, and what lies at its border.
//!
//! The reach is the part of the projector's picture the camera decoded as lit. Past its border
//! the scan knows nothing: the light stops there on the wall (or the camera stopped reading
//! it), so the photo, the depth and the readings all end at once, and anything that looks for
//! a change finds one along the whole border. That line is the projector's own rectangle,
//! never an edge of the room.
//!
//! [`Reach::from_decoded`] makes it from a mask of the decoded pixels: it is the smallest convex
//! shape round them, and what lies past that is outside. An undecoded bay in the shape is taken
//! for a thing in the room, not the end of the light: the strip of wall a box hides from the
//! camera, a dark television, doorway or curtain that touches the picture's side. Its outline
//! stays an edge. Only its first few pixels, up to [`FADE_SHARE`] in from the border, count as
//! outside too, so the ragged teeth of a reading that gives out along a line are the border's.
//! A hole that touches no border never is. Pieces read far from the rest and small beside it
//! ([`PIECE_SHARE`]: a reflection in a mirror) do not stretch the shape.
//!
//! The end of the light is not always convex: a wide lens bows the camera's frame inwards on
//! the wall, and light bends over the corner of a room. So where the scan itself shows that
//! one picture's frame cuts the other ([`Sight::cut`]), that is border wherever it runs, and so
//! is every undecoded place nearer to it than to anything else decoded. What this cannot tell
//! is light that ends along a line bent inwards for some other reason, such as glare or too
//! little light to read by: it leaves a bay like any other, whose outline stays. A few scattered
//! readings say nothing about where the light ends: under [`READ_SHARE`] of the picture, the
//! whole frame is the reach.
//!
//! [`Reach::border_distance`] is how far a place is from the border of the reach, the one
//! measure every rule here reads:
//!
//! - An edge counts as a room edge only where the light goes on past it on both sides. One that
//!   runs along the border, within [`Reach::band`] of it, has the end of the light on its outer
//!   side, so it is dropped ([`Reach::keep_room_edges`]); one that runs across the border (the
//!   side of a door reaching the top of the picture) and leads into the picture is kept, and so
//!   is any edge further in.
//!   A real edge of the room that lies along the border within the band (a corner of the wall
//!   that happens to meet the frame) cannot be told from the border, and is dropped as well.
//! - Room effects fade to nothing before the border ([`Reach::fade_rgba`]): no light within
//!   the band, full light from [`Reach::margin`] in, a smooth rise between.

use crate::correspondence::{Correspondence, ProjectorMap};
use crate::features::{convex_hull, label_regions};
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
/// The least share of the picture that must read solidly for the readings to say where the light
/// ends; with less, the reach is the whole frame.
pub const READ_SHARE: f32 = 0.05;
/// The same in the camera's picture, which the light may cover only a small part of.
const PHOTO_READ_SHARE: f32 = 0.002;
/// A piece of the decoded picture apart from the rest counts from this share of all that was
/// decoded; a smaller one is light that bounced off something.
pub const PIECE_SHARE: f32 = 0.02;
/// A reading this close to the frame of the other picture, in that picture's pixels, is where
/// the frame cuts it off (less for a small picture, see [`near_frame`]).
const CUT_PX: f32 = 4.0;
/// A decoded pixel is solid when at least one in this many round it is decoded: a corner of the
/// reach has a quarter of them, a stray reading fewer.
const SOLID: u32 = 4;
/// How far round a pixel [`SOLID`] looks: this share of the picture's shorter side.
const SOLID_SHARE: f32 = 0.01;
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
    /// Too little was read ([`READ_SHARE`]) to say where the light ends, so this is the whole
    /// frame: effects may show the picture's own edge.
    pub whole: bool,
}

/// Which of `map`'s projector pixels the camera read (255) and which it did not (0): a pixel
/// some reading lands on, or close by, is read; one the map only filled in is not. An empty
/// mask when it read none at all (a scan with nothing in it loses no light to its reach).
#[must_use]
pub fn decoded(map: &ProjectorMap) -> Gray {
    let mask = Gray::from_fn(map.proj_w, map.proj_h, |x, y| {
        if map.get(x, y).is_some() && !map.is_filled(x, y) {
            255
        } else {
            0
        }
    });
    if mask.data.iter().any(|v| *v > 0) {
        mask
    } else {
        Gray::new(0, 0)
    }
}

/// Whether `p` lies on the frame of a picture of `w` by `h`, whose readings are `apart` pixels
/// from each other: within [`CUT_PX`] of it or one and a half readings, but never further than
/// one pixel in a hundred of its shorter side (and one and a half).
fn near_frame(p: Vec2, (w, h): (u32, u32), apart: f32) -> bool {
    let near = CUT_PX.max(1.5 * apart).min(0.01 * w.min(h) as f32).max(1.5);
    let rim = p.x.min(p.y).min(f64::from(w) - p.x).min(f64::from(h) - p.y);
    rim < f64::from(near)
}

/// What a scan read of a picture, and where another picture's frame cut that off.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sight {
    /// The decoded pixels (255); 0 elsewhere. No size when nothing was decoded.
    pub read: Gray,
    /// The decoded pixels that lie on the frame of the other picture: in the projector's
    /// picture, the last ones inside the camera's.
    pub cut: Gray,
}

impl Sight {
    /// What the camera of `map` (its picture is `camera` pixels) read of the projector's.
    #[must_use]
    pub fn of_map(map: &ProjectorMap, camera: (u32, u32)) -> Self {
        let read = decoded(map);
        let cut = Gray::from_fn(read.width, read.height, |x, y| {
            let on =
                read.get(x, y) > 0 && map.get(x, y).is_some_and(|p| near_frame(p, camera, 1.0));
            if on {
                255
            } else {
                0
            }
        });
        Self { read, cut }
    }

    /// Adds what another camera read of the same picture. What one camera's frame cut off and
    /// the other read well inside its own is not cut off. A picture of another size adds
    /// nothing.
    pub fn join(&mut self, other: &Self) {
        if self.read.data.is_empty() {
            self.clone_from(other);
            return;
        }
        if (self.read.width, self.read.height) != (other.read.width, other.read.height) {
            return;
        }
        for i in 0..self.read.data.len() {
            if other.read.data[i] == 0 {
                continue;
            }
            self.cut.data[i] = if self.read.data[i] == 0 {
                other.cut.data[i]
            } else {
                self.cut.data[i].min(other.cut.data[i])
            };
            self.read.data[i] = 255;
        }
    }

    /// The same at `size`: a pixel is cut off when any under it was (and so read), and otherwise
    /// read when the one under its centre was.
    #[must_use]
    pub fn resized(&self, size: (u32, u32)) -> Self {
        let (w, h) = (self.read.width, self.read.height);
        if w == 0 || h == 0 || size.0 == 0 || size.1 == 0 {
            return Self {
                read: Gray::new(0, 0),
                cut: Gray::new(0, 0),
            };
        }
        let to = |v: u32, from: u32, to: u32, off: f64| {
            (((f64::from(v) + off) * f64::from(from) / f64::from(to)) as u32).min(from - 1)
        };
        let mut read = Gray::from_fn(size.0, size.1, |x, y| {
            self.read.get(to(x, w, size.0, 0.5), to(y, h, size.1, 0.5))
        });
        let cut = Gray::from_fn(size.0, size.1, |x, y| {
            let (x0, y0) = (to(x, w, size.0, 0.0), to(y, h, size.1, 0.0));
            let (x1, y1) = (to(x + 1, w, size.0, 0.0), to(y + 1, h, size.1, 0.0));
            (y0..y1.max(y0 + 1))
                .flat_map(|yy| (x0..x1.max(x0 + 1)).map(move |xx| (xx, yy)))
                .map(|(xx, yy)| self.cut.get(xx, yy))
                .max()
                .unwrap_or(0)
        });
        for (r, c) in read.data.iter_mut().zip(&cut.data) {
            *r = (*r).max(*c);
        }
        Self { read, cut }
    }
}

/// How many projector pixels across one of the camera's pixels covers: what the camera's blur
/// at the border of the light is measured in.
#[must_use]
pub fn camera_px(corr: &Correspondence, decoded: &Gray) -> f32 {
    let read = corr.proj.iter().filter(|p| p[0].is_finite()).count();
    let covered = decoded.data.iter().filter(|v| **v > 0).count();
    (covered as f32 / read.max(1) as f32).sqrt()
}

/// Which decoded pixels are solid: the others are strays (see [`SOLID`]), or belong to a piece
/// too small beside the rest to count ([`PIECE_SHARE`]).
fn solid(decoded: &Gray) -> Vec<bool> {
    let (w, h) = (decoded.width as usize, decoded.height as usize);
    let r = ((SOLID_SHARE * w.min(h) as f32).round() as usize).max(2);
    // Sums over everything above and left of each pixel, so a count is four reads.
    let mut sum = vec![0u32; (w + 1) * (h + 1)];
    for y in 0..h {
        let mut row = 0;
        for x in 0..w {
            row += u32::from(decoded.data[y * w + x] > 0);
            sum[(y + 1) * (w + 1) + x + 1] = sum[y * (w + 1) + x + 1] + row;
        }
    }
    // Ground with enough read round it, whether or not it was read itself, so a reading full
    // of small gaps is still one piece.
    let mut ground = vec![false; w * h];
    for y in 0..h {
        let (t, b) = (y.saturating_sub(r), (y + r + 1).min(h));
        for x in 0..w {
            let (l, e) = (x.saturating_sub(r), (x + r + 1).min(w));
            let at = |y: usize, x: usize| sum[y * (w + 1) + x];
            let read = at(b, e) + at(t, l) - at(t, e) - at(b, l);
            ground[y * w + x] = read * SOLID >= ((b - t) * (e - l)) as u32;
        }
    }
    let (piece, pieces) = label_regions(w, h, true, |i| u32::from(ground[i]));
    let mut size = vec![0usize; pieces as usize + 1];
    for (p, v) in piece.iter().zip(&decoded.data) {
        size[*p as usize] += usize::from(*p > 0 && *v > 0);
    }
    let least = PIECE_SHARE * size.iter().sum::<usize>() as f32;
    piece
        .iter()
        .zip(&decoded.data)
        .map(|(p, v)| *p > 0 && *v > 0 && size[*p as usize] as f32 >= least)
        .collect()
}

/// The smallest convex shape round the solid pixels of a decoded picture.
struct Shape {
    /// From and to where (pixels, both included) it reaches in each row; `None` for a row it
    /// does not touch.
    rows: Vec<Option<(f64, f64)>>,
    /// The shorter side of the box round it, pixels.
    short: f32,
    /// The solid pixels themselves.
    solid: Vec<bool>,
}

impl Shape {
    /// `None` when less than `share` of the picture is read, too little to make a shape of.
    fn of(decoded: &Gray, share: f32) -> Option<Self> {
        let (w, h) = (decoded.width as usize, decoded.height as usize);
        let solid = solid(decoded);
        let read = solid.iter().filter(|s| **s).count();
        if (read as f32) < share * (w * h) as f32 {
            return None;
        }
        // The shape's corners are among the first and last solid pixels of the rows.
        let mut ends = Vec::new();
        for (y, row) in solid.chunks_exact(w).enumerate() {
            for x in [row.iter().position(|s| *s), row.iter().rposition(|s| *s)] {
                ends.extend(x.map(|x| Vec2::new(x as f64, y as f64)));
            }
        }
        let hull = convex_hull(&ends);
        if hull.len() < 3 {
            return None;
        }
        let across = |of: fn(&Vec2) -> f64| {
            let (lo, hi) = hull
                .iter()
                .map(of)
                .fold((f64::MAX, f64::MIN), |(l, h), v| (l.min(v), h.max(v)));
            hi - lo + 1.0
        };
        let short = across(|p| p.x).min(across(|p| p.y)) as f32;
        let rows = (0..h).map(|y| row_of(&hull, y as f64)).collect();
        Some(Self { rows, short, solid })
    }

    /// Whether pixel `(x, y)` lies past it.
    fn is_past(&self, x: u32, y: u32) -> bool {
        self.rows[y as usize].is_none_or(|(l, r)| f64::from(x) < l || f64::from(x) > r)
    }
}

/// From and to where the convex outline `hull` reaches at height `y`; a pixel the line runs
/// through is inside.
fn row_of(hull: &[Vec2], y: f64) -> Option<(f64, f64)> {
    let mut span: Option<(f64, f64)> = None;
    for (a, b) in hull.iter().zip(hull.iter().cycle().skip(1)) {
        if y < a.y.min(b.y) || y > a.y.max(b.y) {
            continue;
        }
        let cuts = if (b.y - a.y).abs() < 1e-9 {
            [a.x, b.x]
        } else {
            [a.x + (b.x - a.x) * (y - a.y) / (b.y - a.y); 2]
        };
        for x in cuts {
            let (l, r) = span.unwrap_or((x, x));
            span = Some((l.min(x), r.max(x)));
        }
    }
    span.map(|(l, r)| (l - 0.5, r + 0.5))
}

/// Marks as outside, in `out` (the frame with a ring round it), where the other picture's frame
/// cuts the reading off, and every undecoded pixel whose nearest solid one is there.
fn mark_cut(out: &mut Gray, sight: &Sight, shape: &Shape) {
    let (w, h) = (sight.read.width, sight.read.height);
    let at = |x: u32, y: u32| y as usize * w as usize + x as usize;
    let cut = Gray::from_fn(w, h, |x, y| {
        if shape.solid[at(x, y)] {
            sight.cut.get(x, y)
        } else {
            0
        }
    });
    if cut.data.iter().all(|v| *v == 0) {
        return;
    }
    let solid = Gray::from_fn(w, h, |x, y| if shape.solid[at(x, y)] { 255 } else { 0 });
    let nearest = distance(&solid);
    for y in 0..h {
        for x in 0..w {
            let beyond = sight.read.get(x, y) == 0 && {
                let (d, g) = (nearest.dt.get(x, y), nearest.grad.get(x, y));
                let to = |v: u32, g: f32, n: u32| {
                    (v as f32 - g * d).round().clamp(0.0, (n - 1) as f32) as u32
                };
                let (nx, ny) = (to(x, g[0], w), to(y, g[1], h));
                around(nx, ny, (w, h)).any(|(x, y)| cut.get(x, y) > 0)
            };
            if beyond || cut.get(x, y) > 0 {
                out.set(x + 1, y + 1, 255);
            }
        }
    }
}

/// Where outside the reach is, on the frame with a ring of one pixel round it: the ring, what
/// lies past the shape of the decoded pixels or past where the other picture's frame cuts them
/// off, and the first `deep` pixels of every undecoded bay (see the module's notes).
fn outside(sight: &Sight, shape: Option<&Shape>, (w, h): (u32, u32), deep: f32) -> Gray {
    let (pw, ph) = (w + 2, h + 2);
    let mut out = Gray::from_fn(pw, ph, |x, y| {
        let ring = x == 0 || y == 0 || x == pw - 1 || y == ph - 1;
        if ring || shape.is_some_and(|s| s.is_past(x - 1, y - 1)) {
            255
        } else {
            0
        }
    });
    let Some(shape) = shape else {
        return out;
    };
    mark_cut(&mut out, sight, shape);
    let depth = distance(&out).dt;
    let mut queue: VecDeque<(u32, u32)> = (0..ph)
        .flat_map(|y| (0..pw).map(move |x| (x, y)))
        .filter(|(x, y)| out.get(*x, *y) > 0)
        .collect();
    while let Some((x, y)) = queue.pop_front() {
        for (xx, yy) in around(x, y, (pw, ph)) {
            // The ring is outside already, so what is left has a place in the mask.
            if out.get(xx, yy) == 0
                && sight.read.get(xx - 1, yy - 1) == 0
                && depth.get(xx, yy) <= deep
            {
                out.set(xx, yy, 255);
                queue.push_back((xx, yy));
            }
        }
    }
    out
}

/// The pixels touching `(x, y)`, corners included, that lie in a picture of `w` by `h`.
fn around(x: u32, y: u32, (w, h): (u32, u32)) -> impl Iterator<Item = (u32, u32)> {
    (y.saturating_sub(1)..(y + 2).min(h))
        .flat_map(move |yy| (x.saturating_sub(1)..(x + 2).min(w)).map(move |xx| (xx, yy)))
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

    /// The projector's reach in a scan, in its own pixels: a pixel some reading lands on, or
    /// close by, is decoded; one `map` (made from `corr`) only filled in is not.
    #[must_use]
    pub fn of_scan(corr: &Correspondence, map: &ProjectorMap) -> Self {
        let sight = Sight::of_map(map, (corr.cam_w, corr.cam_h));
        let across = camera_px(corr, &sight.read);
        Self::of_sight(&sight, (map.proj_w, map.proj_h), across)
    }

    /// The same reach where the camera sees it, in the camera's own pixels. The light may cover
    /// a small part of that picture, so the band and the margin are shares of the light's own
    /// shorter side there.
    #[must_use]
    pub fn in_photo(corr: &Correspondence) -> Self {
        let size = (corr.cam_w, corr.cam_h);
        let projector = (corr.proj_w, corr.proj_h);
        let readings = corr.proj.iter().filter(|p| p[0].is_finite()).count();
        let pixels = projector.0 as f32 * projector.1 as f32;
        let apart = (pixels / readings.max(1) as f32).sqrt();
        let mask = |on: &dyn Fn(Vec2) -> bool| {
            Gray::from_fn(size.0, size.1, |x, y| {
                if corr.get(x, y).is_some_and(on) {
                    255
                } else {
                    0
                }
            })
        };
        let sight = Sight {
            read: mask(&|_| true),
            cut: mask(&|p| near_frame(p, projector, apart)),
        };
        let shape = Shape::of(&sight.read, PHOTO_READ_SHARE);
        let short = shape
            .as_ref()
            .map_or(size.0.min(size.1) as f32, |s| s.short);
        Self::shaped(&sight, shape.as_ref(), size, (short, 1.0))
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
        let sight = Sight {
            read: decoded.clone(),
            cut: Gray::new(decoded.width, decoded.height),
        };
        Self::of_sight(&sight, size, camera_px)
    }

    /// [`Reach::seen_by`] with where the camera's own frame cut the reading off.
    #[must_use]
    pub fn of_sight(sight: &Sight, size: (u32, u32), camera_px: f32) -> Self {
        let (w, h) = size;
        let fits = w > 0
            && h > 0
            && [&sight.read, &sight.cut]
                .iter()
                .all(|g| (g.width, g.height) == size && g.is_consistent());
        let shape = if fits {
            Shape::of(&sight.read, READ_SHARE)
        } else {
            None
        };
        let short = w.min(h) as f32;
        Self::shaped(sight, shape.as_ref(), size, (short, camera_px))
    }

    /// Works the reach out: `short` is the side its band and margin are shares of.
    fn shaped(
        sight: &Sight,
        shape: Option<&Shape>,
        size: (u32, u32),
        (short, camera_px): (f32, f32),
    ) -> Self {
        let (w, h) = size;
        // With a ring of outside round the frame, so its own border counts as outside.
        let marks = outside(sight, shape, size, FADE_SHARE * short);
        let pw = w + 2;
        let d = distance(&marks);
        let dt = Field::from_fn(w, h, |x, y| d.dt.get(x + 1, y + 1));
        let mut inward = VecField::new(w, h);
        for y in 0..h {
            for x in 0..w {
                let i = y as usize * w as usize + x as usize;
                inward.data[i] = d.grad.data[(y + 1) as usize * pw as usize + (x + 1) as usize];
            }
        }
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
            whole: shape.is_none(),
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
    /// border: its alpha times [`Reach::fade`]. Its colour is straight (the renderer multiplies
    /// it by the alpha), so the light it gives and how much it hides of what is below both
    /// fall by just that. A frame of another size is left as it is.
    pub fn fade_rgba(&self, rgba: &mut [u8]) {
        if rgba.len() != self.fade.data.len() * 4 {
            return;
        }
        for (px, f) in rgba.chunks_exact_mut(4).zip(&self.fade.data) {
            if *f >= 1.0 {
                continue;
            }
            px[3] = (f32::from(px[3]) * f).round().clamp(0.0, 255.0) as u8;
            // What is left transparent is true black, as every effect leaves it.
            if px[3] == 0 {
                px.fill(0);
            }
        }
    }

    /// `edges` (anything above 0, at this reach's size) without the ones that are the border
    /// of the reach: an edge pixel outside it, or within [`Reach::band`] of its border and
    /// running along it, is dropped; one that lies further in is kept, and so is one that
    /// runs across the border as far as it leads there without a break. Edges of
    /// another size are returned as they are.
    #[must_use]
    pub fn keep_room_edges(&self, edges: &Gray) -> Gray {
        let fits = (edges.width, edges.height) == (self.width, self.height)
            && edges.is_consistent()
            && self.dt.data.len() == edges.data.len();
        if !fits {
            return edges.clone();
        }
        let mut out = Gray::new(self.width, self.height);
        let mut queue = VecDeque::new();
        for y in 0..self.height {
            for x in 0..self.width {
                if edges.get(x, y) > 0 && self.dt.get(x, y) > self.band {
                    out.set(x, y, edges.get(x, y));
                    queue.push_back((x, y));
                }
            }
        }
        let crosses = |x: u32, y: u32| {
            let n = self.inward.get(x, y);
            self.dt.get(x, y) > 0.0
                && direction(edges, x, y)
                    .is_some_and(|e| (e[0] * n[0] + e[1] * n[1]).abs() >= ACROSS)
        };
        // From there out to the border. Where two sides of the border meet, the end of one runs
        // across the other: it leads nowhere, so it is not kept.
        while let Some((x, y)) = queue.pop_front() {
            for (xx, yy) in around(x, y, (self.width, self.height)) {
                if out.get(xx, yy) == 0 && edges.get(xx, yy) > 0 && crosses(xx, yy) {
                    out.set(xx, yy, edges.get(xx, yy));
                    queue.push_back((xx, yy));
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
