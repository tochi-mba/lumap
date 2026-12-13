//! A close-up scan of one object.
//!
//! The room scan reads the whole wall at once, and small or bright things come out thin: on a
//! test rig a white bowl sixty camera pixels wide got about thirty readings, most of them
//! clipped. Scanning just the box of projector pixels around it reads it properly, for three
//! reasons this module is built on:
//!
//! - **The rest of the picture stays a steady grey.** A phone exposes for the whole frame. A
//!   lit box in a dark room makes it turn its gain up until the object clips; with grey
//!   around the box the frame's brightness hardly moves between patterns, and neither does
//!   the exposure.
//! - **The stripes are as bright as the object needs, no brighter.** The object is measured
//!   under the plain grey first, and the stripe level chosen so it reads well below white.
//! - **A pixel keeps what it could read.** Light bounces around inside a hollow and blurs
//!   the finest stripes; a reading good to 8 pixels is still a reading, and it says so.

use crate::correspondence::Correspondence;
use crate::graycode::Axis;
use crate::Gray;

/// The grey the picture is held at outside the box, and the whole picture for the first photo.
pub const SURROUND: u8 = 40;
/// What the object should read under the bright stripes, of 255.
pub const AIM: f64 = 210.0;
/// The finest stripe pair shown by default: 4 projector pixels. Finer ones only gave noise
/// through a 1280 by 720 phone camera at about 3 projector pixels to a camera pixel.
pub const FINEST: u32 = 2;
/// A stripe and its inverse must differ by this many grey levels to be read.
pub const MIN_DIFF: u8 = 6;
/// The floor for a slow close-up, whose photos are medians of many frames: on pale paint in
/// daylight a stripe and its inverse differ by only a few levels, far above that median's
/// noise.
pub const SLOW_MIN_DIFF: u8 = 3;
/// Stripe pairs a pixel must read on each axis, coarsest first, to count at all.
pub const MIN_PAIRS: u32 = 3;

/// One picture of the sequence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shot {
    /// The plain grey, to measure the object and to settle the camera.
    Grey,
    /// Stripes across the box (`Axis::X`) or down it.
    Stripes {
        /// Which way the coordinate runs.
        axis: Axis,
        /// The bit of the box's own coordinate the stripes show.
        bit: u32,
        /// The same stripes with bright and dark swapped.
        inverted: bool,
    },
}

/// A close-up scan: where, how fine and how bright.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Closeup {
    /// The projector's size.
    pub size: (u32, u32),
    /// The box scanned, in projector pixels: left, top, width, height.
    pub area: [u32; 4],
    /// The finest bit shown (stripes `2^finest` pixels wide).
    pub finest: u32,
    /// Bright stripes.
    pub level: u8,
    /// Dark stripes.
    pub low: u8,
    /// Everything outside the box.
    pub surround: u8,
    /// A stripe and its inverse must differ by this many levels to be read.
    pub min_diff: u8,
}

fn bits(n: u32) -> u32 {
    if n <= 1 {
        0
    } else {
        32 - (n - 1).leading_zeros()
    }
}

/// The stripe levels for an object that reads `grey` (0 to 255) under a plain `surround`:
/// bright stripes that bring it to about [`AIM`], and dark ones a quarter of that. The
/// projector's gamma and the camera's roughly cancel, so brightness scales with level.
pub fn levels(grey: f64, surround: u8) -> (u8, u8) {
    let level = if grey > 1.0 {
        (AIM * f64::from(surround) / grey).clamp(20.0, 255.0)
    } else {
        255.0
    };
    (level.round() as u8, (level / 4.0).round() as u8)
}

impl Closeup {
    /// A scan of `area` on a projector of `size`, kept inside the picture, with the default
    /// levels until [`Closeup::lit_for`] sets them. `None` for a box with nothing in it.
    pub fn new(size: (u32, u32), area: [u32; 4]) -> Option<Self> {
        let [x, y, w, h] = area;
        let (x, y) = (x.min(size.0), y.min(size.1));
        let (w, h) = (w.min(size.0 - x), h.min(size.1 - y));
        if w < 8 || h < 8 {
            return None;
        }
        let (level, low) = (60, 15);
        Some(Self {
            size,
            area: [x, y, w, h],
            finest: FINEST,
            level,
            low,
            surround: SURROUND,
            min_diff: MIN_DIFF,
        })
    }

    /// The same scan with stripes lit for an object that reads `grey` under the plain grey.
    #[must_use]
    pub fn lit_for(mut self, grey: f64) -> Self {
        (self.level, self.low) = levels(grey, self.surround);
        self
    }

    /// The coarsest and finest bit shown along an axis.
    fn span(&self, axis: Axis) -> (u32, u32) {
        let n = match axis {
            Axis::X => self.area[2],
            Axis::Y => self.area[3],
        };
        let top = bits(n).saturating_sub(1);
        (top, self.finest.min(top))
    }

    /// The pictures to show, in order: the grey, then every stripe pair and its inverse,
    /// coarsest first, across and then down.
    pub fn shots(&self) -> Vec<Shot> {
        let mut shots = vec![Shot::Grey];
        for axis in [Axis::X, Axis::Y] {
            let (top, finest) = self.span(axis);
            for bit in (finest..=top).rev() {
                for inverted in [false, true] {
                    shots.push(Shot::Stripes {
                        axis,
                        bit,
                        inverted,
                    });
                }
            }
        }
        shots
    }

    /// The projector's picture for a shot.
    pub fn render(&self, shot: Shot) -> Gray {
        let [ax, ay, aw, ah] = self.area;
        Gray::from_fn(self.size.0, self.size.1, |x, y| {
            let inside = x >= ax && x < ax + aw && y >= ay && y < ay + ah;
            match shot {
                Shot::Stripes {
                    axis,
                    bit,
                    inverted,
                } if inside => {
                    let v = match axis {
                        Axis::X => x - ax,
                        Axis::Y => y - ay,
                    };
                    let on = (((v ^ (v >> 1)) >> bit) & 1) != 0;
                    if on ^ inverted {
                        self.level
                    } else {
                        self.low
                    }
                }
                _ => self.surround,
            }
        })
    }

    /// Reads the photos (one for each of [`Closeup::shots`], in order) inside `region` of the
    /// camera's picture: left, top, width, height. A pixel counts when it read at least
    /// [`MIN_PAIRS`] stripe pairs on both axes; it keeps the finest it read.
    pub fn decode(&self, photos: &[Gray], region: [u32; 4]) -> Vec<Reading> {
        let shots = self.shots();
        let Some(first) = photos.first() else {
            return Vec::new();
        };
        let (cw, ch) = (first.width, first.height);
        if photos.len() != shots.len() || photos.iter().any(|p| p.width != cw || p.height != ch) {
            return Vec::new();
        }
        let [rx, ry, rw, rh] = region;
        let mut out = Vec::new();
        for y in ry..(ry + rh).min(ch) {
            for x in rx..(rx + rw).min(cw) {
                let i = (y * cw + x) as usize;
                let mut at = 1;
                let mut read = [None; 2];
                for (slot, axis) in [Axis::X, Axis::Y].into_iter().enumerate() {
                    let (top, finest) = self.span(axis);
                    let n = top - finest + 1;
                    let base = at;
                    at += 2 * n as usize;
                    let reading = crate::graycode::decode_axis(finest, n, self.min_diff, |step| {
                        let k = base + 2 * step;
                        (photos[k].data[i], photos[k + 1].data[i])
                    });
                    let resolved = (top + 1).saturating_sub(reading.unknown);
                    if resolved < MIN_PAIRS.min(top + 1) {
                        continue;
                    }
                    read[slot] = Some((f64::from(reading.coord(false)), 1u32 << reading.unknown));
                }
                if let [Some((px, bx)), Some((py, by))] = read {
                    if px < f64::from(self.area[2]) && py < f64::from(self.area[3]) {
                        out.push(Reading {
                            cam: (x, y),
                            proj: [
                                (f64::from(self.area[0]) + px) as f32,
                                (f64::from(self.area[1]) + py) as f32,
                            ],
                            band: [bx, by],
                        });
                    }
                }
            }
        }
        out
    }
}

/// One camera pixel's reading from a close-up scan.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reading {
    /// The camera pixel.
    pub cam: (u32, u32),
    /// The projector pixel it sees: the middle of the band it read.
    pub proj: [f32; 2],
    /// How wide that band is across and down, in projector pixels.
    pub band: [u32; 2],
}

/// The part of the camera's picture that sees the projector box `area`, by the room scan,
/// with `margin` camera pixels round it: left, top, width, height. `None` when the room scan
/// has no reading in the box.
pub fn camera_region(corr: &Correspondence, area: [u32; 4], margin: u32) -> Option<[u32; 4]> {
    let [ax, ay, aw, ah] = area.map(|v| v as f32);
    let (mut x0, mut y0, mut x1, mut y1) = (u32::MAX, u32::MAX, 0, 0);
    for y in 0..corr.cam_h {
        for x in 0..corr.cam_w {
            let [px, py] = corr.proj[(y * corr.cam_w + x) as usize];
            if px >= ax && px < ax + aw && py >= ay && py < ay + ah {
                (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
            }
        }
    }
    if x0 > x1 {
        return None;
    }
    let (left, top) = (x0.saturating_sub(margin), y0.saturating_sub(margin));
    let right = (x1 + 1 + margin).min(corr.cam_w);
    let bottom = (y1 + 1 + margin).min(corr.cam_h);
    Some([left, top, right - left, bottom - top])
}

/// The middle brightness of `photo` inside `region`: what the object reads there.
pub fn middle(photo: &Gray, region: [u32; 4]) -> f64 {
    let [rx, ry, rw, rh] = region;
    let mut counts = [0u32; 256];
    let mut n = 0u32;
    for y in ry..(ry + rh).min(photo.height) {
        for x in rx..(rx + rw).min(photo.width) {
            counts[usize::from(photo.get(x, y))] += 1;
            n += 1;
        }
    }
    let mut seen = 0;
    for (level, count) in counts.iter().enumerate() {
        seen += count;
        if n > 0 && seen * 2 >= n {
            return level as f64;
        }
    }
    0.0
}

/// Puts close-up readings into a room scan's map, over whatever it had for those camera
/// pixels, at full confidence. Returns how many went in.
pub fn merge(corr: &mut Correspondence, readings: &[Reading]) -> usize {
    let mut put = 0;
    for r in readings {
        let (x, y) = r.cam;
        if x < corr.cam_w && y < corr.cam_h {
            let i = (y * corr.cam_w + x) as usize;
            corr.proj[i] = r.proj;
            corr.confidence[i] = 255;
            corr.set_band(i, 0);
            put += 1;
        }
    }
    put
}

/// How far, in projector pixels (scaled by how many projector pixels one camera pixel spans),
/// a close-up reading may sit from a reading of the room scan near it, beyond half their two
/// bands, and still agree with it.
pub const AGREE: f64 = 6.0;
/// How far round a camera pixel, in camera pixels, the room scan's readings are looked for.
pub const NEAR: i64 = 4;
/// When more than this share of a close-up's readings disagree with the room scan (and at
/// least [`MOVED_LEAST`] do), the projector or the camera moved: nothing is merged.
pub const MOVED_SHARE: f64 = 0.5;
/// The fewest disagreeing readings that can mean that.
pub const MOVED_LEAST: usize = 50;

/// A close-up reading's band as the room scan keeps it: how many finest stripe pairs short of
/// one pixel it is (its band is `2^n` pixels wide).
pub fn band_of(r: &Reading) -> u8 {
    r.band[0].max(r.band[1]).max(1).trailing_zeros().min(254) as u8
}

/// What merging a close-up into a room scan did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Merged {
    /// Readings that took the place of coarser ones.
    pub improved: usize,
    /// Readings where the room scan had none (a hole it filled in or guessed).
    pub filled: usize,
    /// Readings that agreed but were no finer than what was there.
    pub kept: usize,
    /// Readings that disagreed with the room scan round them, and were left out.
    pub flagged: usize,
    /// So many disagreed that the projector or the camera must have moved: none went in.
    pub moved: bool,
    /// The box of the flagged readings, camera pixels: left, top, width, height.
    pub flagged_area: Option<[u32; 4]>,
}

impl Merged {
    /// How many readings went into the map.
    pub fn merged(&self) -> usize {
        self.improved + self.filled
    }
}

/// Puts close-up readings into a room scan's map by the careful scan's rules
/// (`crate::careful::merge`), checked against the map round them:
///
/// - a reading where the map has none fills it: what was gap-filled or guessed becomes read;
/// - where the map has one, the finer band wins (the map's when they are as fine);
/// - but only where the close-up agrees with the room scan's readings within [`NEAR`] camera
///   pixels (any one of them within [`AGREE`], scaled, plus half the two bands: at the edge of
///   something either side's reading is right). A reading with no room-scan reading round it
///   at all (inside a hole) agrees with nothing and is taken.
///
/// Disagreeing readings are flagged and left out; when most of them disagree, none go in.
pub fn merge_checked(corr: &mut Correspondence, readings: &[Reading]) -> Merged {
    let scale = (f64::from(corr.proj_w) / f64::from(corr.cam_w.max(1)))
        .max(f64::from(corr.proj_h) / f64::from(corr.cam_h.max(1)))
        .max(1.0);
    let mut out = Merged::default();
    let mut puts: Vec<(usize, [f32; 2], u8, bool)> = Vec::new();
    let (mut fx0, mut fy0, mut fx1, mut fy1) = (u32::MAX, u32::MAX, 0, 0);
    for r in readings {
        let (x, y) = r.cam;
        if x >= corr.cam_w || y >= corr.cam_h {
            continue;
        }
        let i = (y * corr.cam_w + x) as usize;
        let band = band_of(r);
        let width = |b: u8| f64::from(1u32 << b.min(16));
        let mut near = 0;
        let mut agrees = false;
        for dy in -NEAR..=NEAR {
            for dx in -NEAR..=NEAR {
                let (nx, ny) = (i64::from(x) + dx, i64::from(y) + dy);
                if nx < 0 || ny < 0 || nx >= i64::from(corr.cam_w) || ny >= i64::from(corr.cam_h) {
                    continue;
                }
                let Some(q) = corr.get(nx as u32, ny as u32) else {
                    continue;
                };
                near += 1;
                let j = (ny as u32 * corr.cam_w + nx as u32) as usize;
                let tol = AGREE * scale + f64::midpoint(width(corr.band(j)), width(band));
                let d = (q.x - f64::from(r.proj[0]))
                    .abs()
                    .max((q.y - f64::from(r.proj[1])).abs());
                agrees |= d <= tol;
            }
        }
        if near > 0 && !agrees {
            out.flagged += 1;
            (fx0, fy0, fx1, fy1) = (fx0.min(x), fy0.min(y), fx1.max(x), fy1.max(y));
            continue;
        }
        match corr.get(x, y) {
            None => puts.push((i, r.proj, band, true)),
            Some(_) if band < corr.band(i) => puts.push((i, r.proj, band, false)),
            Some(_) => out.kept += 1,
        }
    }
    if fx0 <= fx1 {
        out.flagged_area = Some([fx0, fy0, fx1 - fx0 + 1, fy1 - fy0 + 1]);
    }
    let tried = out.flagged + out.kept + puts.len();
    if out.flagged >= MOVED_LEAST && out.flagged as f64 > MOVED_SHARE * tried as f64 {
        out.moved = true;
        out.kept = 0;
        return out;
    }
    for (i, p, band, hole) in puts {
        corr.proj[i] = p;
        corr.confidence[i] = 255;
        corr.set_band(i, band);
        if hole {
            out.filled += 1;
        } else {
            out.improved += 1;
        }
    }
    out
}

impl Closeup {
    /// The photo of a stripe bit on an axis, by its place in [`Closeup::shots`].
    fn slot(&self, axis: Axis, bit: u32) -> Option<usize> {
        let (top, finest) = self.span(axis);
        if bit < finest || bit > top {
            return None;
        }
        let before = match axis {
            Axis::X => 0,
            Axis::Y => {
                let (tx, fx) = self.span(Axis::X);
                2 * (tx - fx + 1) as usize
            }
        };
        Some(1 + before + 2 * (top - bit) as usize)
    }

    /// How sharp the projector's picture is at each camera pixel of `region`, from the
    /// close-up's stripes as the room scan measures it (`crate::focus`): the contrast each
    /// stripe width keeps against the coarse ones. Only pixels where something was measured.
    pub fn sharpness(&self, photos: &[Gray], region: [u32; 4]) -> Vec<((u32, u32), [u8; 4])> {
        if photos.len() != self.shots().len() {
            return Vec::new();
        }
        let Some(first) = photos.first() else {
            return Vec::new();
        };
        let (cw, ch) = (first.width, first.height);
        if photos.iter().any(|p| p.width != cw || p.height != ch) {
            return Vec::new();
        }
        let [rx, ry, rw, rh] = region;
        let mut out = Vec::new();
        for y in ry..(ry + rh).min(ch) {
            for x in rx..(rx + rw).min(cw) {
                let i = (y * cw + x) as usize;
                let stripes = |axis: Axis| {
                    crate::focus::pixel(
                        |width| {
                            let at = self.slot(axis, crate::focus::bit_of(width))?;
                            let (a, b) = (photos[at].data[i], photos[at + 1].data[i]);
                            Some(f64::from(a.abs_diff(b)))
                        },
                        f64::from(self.min_diff),
                    )
                };
                let px = crate::focus::encode(stripes(Axis::X), stripes(Axis::Y));
                if px != [crate::focus::UNKNOWN; 4] {
                    out.push(((x, y), px));
                }
            }
        }
        out
    }
}

/// The least the stripes may brighten a close-up's box by, in grey levels, for it to be read:
/// from far off in daylight the rig's projector added under 3 levels to pale paint, which no
/// number of frames reads.
pub const LEAST_CONTRAST: f64 = 3.0;

/// The camera pixels the room scan saw inside projector box `area`.
pub fn seen_in(corr: &Correspondence, area: [u32; 4]) -> Vec<usize> {
    let [ax, ay, aw, ah] = area.map(|v| v as f32);
    corr.proj
        .iter()
        .enumerate()
        .filter(|(_, p)| p[0] >= ax && p[0] < ax + aw && p[1] >= ay && p[1] < ay + ah)
        .map(|(i, _)| i)
        .collect()
}

/// How much brighter the camera saw the box lit than dark, in grey levels: the middle of
/// `lit` minus `dark` over camera pixels `at`. `None` with no pixels to tell.
pub fn contrast(lit: &Gray, dark: &Gray, at: &[usize]) -> Option<f64> {
    let mut d: Vec<i32> = at
        .iter()
        .filter_map(|&i| Some(i32::from(*lit.data.get(i)?) - i32::from(*dark.data.get(i)?)))
        .collect();
    if d.is_empty() {
        return None;
    }
    d.sort_unstable();
    Some(f64::from(d[d.len() / 2]))
}

impl Closeup {
    /// The box filled with `v` on the surround: the two pictures that tell, before any stripes,
    /// how much the projector can brighten the box at this scan's levels.
    pub fn fill(&self, v: u8) -> Gray {
        let [ax, ay, aw, ah] = self.area;
        Gray::from_fn(self.size.0, self.size.1, |x, y| {
            if x >= ax && x < ax + aw && y >= ay && y < ay + ah {
                v
            } else {
                self.surround
            }
        })
    }
}

/// How a close-up scan went, for the person who asked for it.
#[derive(Debug, Clone, PartialEq)]
pub struct Summary {
    /// Camera pixels that read.
    pub read: usize,
    /// Camera pixels looked at.
    pub of: usize,
    /// How many read to each band width (the wider of the two axes), finest first.
    pub bands: Vec<(u32, usize)>,
}

/// Counts what a close-up scan read inside `region`.
pub fn summary(readings: &[Reading], region: [u32; 4]) -> Summary {
    let mut bands: Vec<(u32, usize)> = Vec::new();
    for r in readings {
        let band = r.band[0].max(r.band[1]);
        match bands.iter_mut().find(|(b, _)| *b == band) {
            Some((_, n)) => *n += 1,
            None => bands.push((band, 1)),
        }
    }
    bands.sort_unstable();
    Summary {
        read: readings.len(),
        of: (region[2] * region[3]) as usize,
        bands,
    }
}

#[cfg(test)]
mod tests;
