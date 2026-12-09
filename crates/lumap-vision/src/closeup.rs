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
                    let (mut gray, mut reached) = (0u32, None);
                    for bit in (finest..=top).rev() {
                        let (a, b) = (photos[at].data[i], photos[at + 1].data[i]);
                        at += 2;
                        if a.abs_diff(b) < self.min_diff {
                            at += 2 * (bit - finest) as usize;
                            break;
                        }
                        if a > b {
                            gray |= 1 << bit;
                        }
                        reached = Some(bit);
                    }
                    let Some(reached) = reached.filter(|r| top - r + 1 >= MIN_PAIRS.min(top + 1))
                    else {
                        continue;
                    };
                    let mut bin = gray;
                    let mut shift = gray >> 1;
                    while shift != 0 {
                        bin ^= shift;
                        shift >>= 1;
                    }
                    // What was not read is the middle of the band that was.
                    let centre = if reached > 0 {
                        f64::from((bin & !((1 << reached) - 1)) + (1 << (reached - 1)))
                    } else {
                        f64::from(bin) + 0.5
                    };
                    read[slot] = Some((centre, 1u32 << reached));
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
    let before = corr.clone();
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
                let Some(q) = before.get(nx as u32, ny as u32) else {
                    continue;
                };
                near += 1;
                let j = (ny as u32 * corr.cam_w + nx as u32) as usize;
                let tol = AGREE * scale + (width(before.band(j)) + width(band)) / 2.0;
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
        match before.get(x, y) {
            None => puts.push((i, r.proj, band, true)),
            Some(_) if band < before.band(i) => puts.push((i, r.proj, band, false)),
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
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    /// A camera of 160 by 120 that sees projector pixel `(300 + 2.5 x, 200 + 2.5 y)` at its
    /// pixel `(x, y)`, on a wall that reflects `shine(x, y)` of the light and blurs stripes
    /// finer than `blur(x, y)` pixels into their average.
    fn photos(
        scan: &Closeup,
        shine: impl Fn(u32, u32) -> f64,
        blur: impl Fn(u32, u32) -> u32,
    ) -> Vec<Gray> {
        scan.shots()
            .into_iter()
            .map(|shot| {
                let picture = scan.render(shot);
                Gray::from_fn(160, 120, |x, y| {
                    let (px, py) = (300 + x * 5 / 2, 200 + y * 5 / 2);
                    let lit = match shot {
                        Shot::Stripes { bit, .. } if (1 << bit) < blur(x, y) => {
                            (f64::from(scan.level) + f64::from(scan.low)) / 2.0
                        }
                        _ => f64::from(picture.get(px, py)),
                    };
                    (lit * shine(x, y) + 3.0).clamp(0.0, 255.0) as u8
                })
            })
            .collect()
    }

    #[test]
    fn the_box_is_kept_inside_the_picture_and_shown_coarsest_first() {
        let scan = Closeup::new((1920, 1080), [400, 300, 256, 256]).unwrap();
        // The grey, then bits 7 to 2 with their inverses, across and down: 24 stripe photos.
        let shots = scan.shots();
        assert_eq!(shots.len(), 25);
        assert_eq!(shots[0], Shot::Grey);
        assert_eq!(
            shots[1],
            Shot::Stripes {
                axis: Axis::X,
                bit: 7,
                inverted: false
            }
        );
        assert_eq!(
            shots[24],
            Shot::Stripes {
                axis: Axis::Y,
                bit: 2,
                inverted: true
            }
        );
        let grey = scan.render(Shot::Grey);
        assert!(grey.data.iter().all(|v| *v == SURROUND));
        let stripes = scan.render(shots[1]);
        assert_eq!(stripes.get(399, 400), SURROUND, "outside the box");
        // Gray code: the top bit is off over the first half of the box and on over the rest.
        assert_eq!(stripes.get(400, 400), scan.low);
        assert_eq!(stripes.get(400 + 128, 400), scan.level);
        assert_eq!(scan.render(shots[2]).get(400, 400), scan.level, "inverted");
        // Off the edge it is cut down; with nothing left there is no scan.
        let cut = Closeup::new((1920, 1080), [1800, 1000, 256, 256]).unwrap();
        assert_eq!(cut.area, [1800, 1000, 120, 80]);
        assert_eq!(Closeup::new((1920, 1080), [1916, 0, 256, 256]), None);
    }

    #[test]
    fn stripes_are_lit_for_what_the_object_reads_under_grey() {
        // The white bowl of the rig: 173 under grey 40.
        assert_eq!(levels(173.0, 40), (49, 12));
        // A dark thing gets all the light there is; a blinding one keeps a floor.
        assert_eq!(levels(12.0, 40), (255, 64));
        assert_eq!(levels(250.0, 20), (20, 5));
        assert_eq!(levels(0.0, 40), (255, 64));
        let scan = Closeup::new((800, 600), [0, 0, 64, 64])
            .unwrap()
            .lit_for(173.0);
        assert_eq!((scan.level, scan.low), (49, 12));
        let mut photo = Gray::new(8, 8);
        for x in 2..6 {
            for y in 2..6 {
                photo.set(x, y, 173);
            }
        }
        assert_eq!(middle(&photo, [2, 2, 4, 4]), 173.0);
        assert_eq!(middle(&photo, [0, 0, 8, 8]), 0.0);
        assert_eq!(middle(&photo, [9, 9, 4, 4]), 0.0);
    }

    #[test]
    fn every_camera_pixel_on_the_box_reads_to_within_its_band() {
        let scan = Closeup::new((1920, 1080), [350, 250, 256, 256])
            .unwrap()
            .lit_for(120.0);
        let shots = photos(&scan, |_, _| 3.0, |_, _| 0);
        let region = [0, 0, 160, 120];
        let readings = scan.decode(&shots, region);
        // The box covers camera pixels 20..122 across and 20..122 down (to the picture's edge).
        let on_box = |x: u32, y: u32| {
            let (px, py) = (300 + x * 5 / 2, 200 + y * 5 / 2);
            (350..606).contains(&px) && (250..506).contains(&py)
        };
        let expected = (0..120)
            .flat_map(|y| (0..160).map(move |x| (x, y)))
            .filter(|(x, y)| on_box(*x, *y))
            .count();
        assert_eq!(readings.len(), expected);
        for r in &readings {
            let (px, py) = (300 + r.cam.0 * 5 / 2, 200 + r.cam.1 * 5 / 2);
            assert_eq!(r.band, [4, 4]);
            assert!((r.proj[0] - px as f32).abs() <= 2.5, "{r:?} sees {px}");
            assert!((r.proj[1] - py as f32).abs() <= 2.5, "{r:?} sees {py}");
        }
        let s = summary(&readings, region);
        assert_eq!((s.read, s.of), (expected, 160 * 120));
        assert_eq!(s.bands, [(4, expected)]);
        // Photos that are not this scan's read nothing.
        assert_eq!(scan.decode(&shots[1..], region), []);
        assert_eq!(scan.decode(&[], region), []);
    }

    #[test]
    fn pale_paint_in_daylight_reads_only_slowly() {
        // Full-brightness stripes on a wall the room already lights to 170: a stripe and its
        // inverse differ by five levels.
        let mut scan = Closeup::new((1920, 1080), [350, 250, 256, 256]).unwrap();
        (scan.level, scan.low) = (255, 0);
        let shots: Vec<Gray> = photos(&scan, |_, _| 0.02, |_, _| 0)
            .into_iter()
            .map(|g| Gray::from_fn(g.width, g.height, |x, y| g.get(x, y).saturating_add(165)))
            .collect();
        let region = [0, 0, 160, 120];
        assert_eq!(
            scan.decode(&shots, region),
            [],
            "too faint for the usual floor"
        );
        scan.min_diff = SLOW_MIN_DIFF;
        let readings = scan.decode(&shots, region);
        assert!(readings.len() > 8000, "{}", readings.len());
        for r in &readings {
            let px = 300 + r.cam.0 * 5 / 2;
            assert!((r.proj[0] - px as f32).abs() <= 2.5, "{r:?} sees {px}");
        }
    }

    #[test]
    fn a_hollow_keeps_the_bands_it_could_read_and_a_dark_patch_reads_nothing() {
        let scan = Closeup::new((1920, 1080), [350, 250, 256, 256])
            .unwrap()
            .lit_for(120.0);
        // Left of x = 60 the two finest pairs blur; a patch near the middle reflects nothing.
        let dark = |x: u32, y: u32| (80..90).contains(&x) && (60..70).contains(&y);
        let shots = photos(
            &scan,
            |x, y| if dark(x, y) { 0.0 } else { 3.0 },
            |x, _| if x < 60 { 16 } else { 0 },
        );
        let readings = scan.decode(&shots, [0, 0, 160, 120]);
        assert!(readings.iter().all(|r| !dark(r.cam.0, r.cam.1)));
        let hollow: Vec<&Reading> = readings.iter().filter(|r| r.cam.0 < 60).collect();
        assert!(!hollow.is_empty());
        for r in hollow {
            assert_eq!(r.band, [16, 16]);
            let px = 300 + r.cam.0 * 5 / 2;
            assert!((r.proj[0] - px as f32).abs() <= 8.5, "{r:?} sees {px}");
        }
        let s = summary(&readings, [0, 0, 160, 120]);
        assert_eq!(s.bands.iter().map(|(b, _)| *b).collect::<Vec<_>>(), [4, 16]);
    }

    #[test]
    fn readings_go_into_the_room_scan_and_the_room_scan_says_where_to_look() {
        let mut corr = Correspondence {
            cam_w: 160,
            cam_h: 120,
            proj_w: 1920,
            proj_h: 1080,
            proj: vec![[f32::NAN; 2]; 160 * 120],
            confidence: vec![0; 160 * 120],
            band: Vec::new(),
        };
        // The room scan saw the box only at two camera pixels.
        corr.proj[(40 * 160 + 50) as usize] = [400.0, 300.0];
        corr.proj[(70 * 160 + 90) as usize] = [520.0, 380.0];
        assert_eq!(
            camera_region(&corr, [350, 250, 256, 256], 8),
            Some([42, 32, 57, 47])
        );
        assert_eq!(
            camera_region(&corr, [350, 250, 256, 256], 500),
            Some([0, 0, 160, 120])
        );
        assert_eq!(camera_region(&corr, [0, 0, 100, 100], 8), None);
        let readings = [
            Reading {
                cam: (50, 40),
                proj: [402.0, 298.0],
                band: [4, 4],
            },
            Reading {
                cam: (51, 40),
                proj: [406.0, 298.0],
                band: [4, 8],
            },
            Reading {
                cam: (500, 40),
                proj: [0.0, 0.0],
                band: [4, 4],
            },
        ];
        assert_eq!(merge(&mut corr, &readings), 2);
        assert_eq!(corr.proj[(40 * 160 + 50) as usize], [402.0, 298.0]);
        assert_eq!(corr.proj[(40 * 160 + 51) as usize], [406.0, 298.0]);
        assert_eq!(corr.confidence[(40 * 160 + 51) as usize], 255);
    }

    /// A room scan of a camera 64 by 48 that sees projector pixel `(4 x + 2, 4 y + 2)` at its
    /// pixel `(x, y)`, every reading 8 pixels coarse (band 3), with a hole where `hole` says.
    fn room(hole: impl Fn(u32, u32) -> bool) -> Correspondence {
        let (w, h) = (64u32, 48u32);
        let mut corr = Correspondence {
            cam_w: w,
            cam_h: h,
            proj_w: 256,
            proj_h: 192,
            proj: vec![[f32::NAN; 2]; (w * h) as usize],
            confidence: vec![0; (w * h) as usize],
            band: Vec::new(),
        };
        for y in 0..h {
            for x in 0..w {
                if !hole(x, y) {
                    let i = (y * w + x) as usize;
                    corr.proj[i] = [(4 * x + 2) as f32, (4 * y + 2) as f32];
                    corr.confidence[i] = 100;
                    corr.set_band(i, 3);
                }
            }
        }
        corr
    }

    fn reading(x: u32, y: u32, dx: f32, band: u32) -> Reading {
        Reading {
            cam: (x, y),
            proj: [(4 * x + 2) as f32 + dx, (4 * y + 2) as f32],
            band: [band, band],
        }
    }

    #[test]
    fn an_agreeing_close_up_improves_the_map_and_fills_its_holes() {
        let hole = |x: u32, y: u32| (20..40).contains(&x) && (10..30).contains(&y);
        let mut corr = room(hole);
        let readings: Vec<Reading> = (12..32)
            .flat_map(|y| (16..44).map(move |x| reading(x, y, 0.5, 4)))
            .collect();
        let merged = merge_checked(&mut corr, &readings);
        // Inside the hole, deep in it, nothing of the room scan is near: taken all the same.
        let holes = readings.iter().filter(|r| hole(r.cam.0, r.cam.1)).count();
        assert_eq!(merged.filled, holes);
        assert_eq!(
            merged.improved,
            readings.len() - holes,
            "band 2 beats band 3"
        );
        assert_eq!((merged.flagged, merged.moved, merged.kept), (0, false, 0));
        assert_eq!(merged.merged(), readings.len());
        let i = (15 * 64 + 25) as usize;
        assert_eq!(corr.proj[i], [102.5, 62.0]);
        assert_eq!((corr.band(i), corr.confidence[i]), (2, 255));
        // What was guessed in the projector's map is read now.
        let before = room(hole).invert();
        let after = corr.invert();
        assert!(before.is_filled(110, 80));
        assert!(!after.is_filled(110, 80));
        // A reading no finer than the map's is kept out.
        let mut fine = room(|_, _| false);
        let same = merge_checked(&mut fine, &[reading(5, 5, 1.0, 8)]);
        assert_eq!((same.kept, same.merged()), (1, 0));
        assert_eq!(fine.proj[(5 * 64 + 5) as usize], [22.0, 22.0]);
    }

    #[test]
    fn a_disagreeing_close_up_is_flagged_and_a_moved_one_goes_in_nowhere() {
        let mut corr = room(|_, _| false);
        let mut readings: Vec<Reading> = (0..20).map(|x| reading(x, 5, 0.0, 4)).collect();
        // Three readings 60 projector pixels off where the room scan reads round them.
        readings.extend((30..33).map(|x| reading(x, 20, 60.0, 4)));
        let merged = merge_checked(&mut corr, &readings);
        assert_eq!((merged.improved, merged.flagged), (20, 3));
        assert_eq!(merged.flagged_area, Some([30, 20, 3, 1]));
        assert_eq!(
            corr.proj[(20 * 64 + 31) as usize],
            [126.0, 82.0],
            "left alone"
        );
        // Most of a close-up disagreeing: the projector moved. Nothing goes in.
        let mut corr = room(|_, _| false);
        let readings: Vec<Reading> = (0..48)
            .flat_map(|y| (0..10).map(move |x| reading(x, y, 80.0, 4)))
            .chain((0..20).map(|x| reading(x + 20, 2, 0.0, 4)))
            .collect();
        let merged = merge_checked(&mut corr, &readings);
        assert!(merged.moved, "{merged:?}");
        assert_eq!(merged.merged(), 0);
        assert_eq!(corr.band((2 * 64 + 25) as usize), 3, "untouched");
        assert_eq!(band_of(&reading(0, 0, 0.0, 16)), 4);
        assert_eq!(band_of(&reading(0, 0, 0.0, 0)), 0);
    }

    #[test]
    fn a_close_up_measures_how_sharp_the_picture_is_where_it_read() {
        let scan = Closeup::new((1920, 1080), [350, 250, 256, 256])
            .unwrap()
            .lit_for(120.0);
        // Left of x = 60 the stripes finer than 16 pixels blur away.
        let shots = photos(&scan, |_, _| 3.0, |x, _| if x < 60 { 16 } else { 0 });
        let sharp = scan.sharpness(&shots, [0, 0, 160, 120]);
        let at = |x: u32, y: u32| sharp.iter().find(|(p, _)| *p == (x, y)).map(|(_, v)| *v);
        let crisp = at(100, 60).unwrap();
        let soft = at(40, 60).unwrap();
        // The 8 px stripes keep their contrast on the right and lose it on the left.
        assert!(crisp[1] >= 50, "{crisp:?}");
        assert!(soft[1] < 50, "{soft:?}");
        assert!(at(5, 5).is_none(), "off the box nothing is measured");
        assert!(scan.sharpness(&shots[1..], [0, 0, 160, 120]).is_empty());
    }

    #[test]
    fn the_box_is_lit_and_dark_first_to_tell_whether_it_can_be_read() {
        let corr = room(|_, _| false);
        let mut scan = Closeup::new((256, 192), [40, 40, 64, 64]).unwrap();
        (scan.level, scan.low, scan.surround) = (200, 20, 0);
        let lit = scan.fill(scan.level);
        assert_eq!(
            (lit.get(50, 50), lit.get(39, 50), lit.get(104, 50)),
            (200, 0, 0)
        );
        assert_eq!(scan.fill(scan.low).get(50, 50), 20);
        // Camera pixels 10..26 see the box (projector 42..102).
        let at = seen_in(&corr, scan.area);
        assert_eq!(at.len(), 16 * 16);
        assert!(at.contains(&(10 * 64 + 10)) && !at.contains(&(9 * 64 + 10)));
        // A camera that sees the box brighten by a quarter of the projector's light reads it;
        // pale paint in daylight, brightened by two levels, does not.
        let seen = |g: &Gray, k: f64, room: f64| {
            Gray::from_fn(64, 48, |x, y| {
                (room + k * f64::from(g.get(4 * x + 2, 4 * y + 2))) as u8
            })
        };
        let dark = scan.fill(scan.low);
        let good = contrast(&seen(&lit, 0.25, 20.0), &seen(&dark, 0.25, 20.0), &at).unwrap();
        assert_eq!(good, 45.0);
        let day = contrast(&seen(&lit, 0.012, 200.0), &seen(&dark, 0.012, 200.0), &at).unwrap();
        assert!(day < LEAST_CONTRAST, "{day}");
        assert_eq!(contrast(&lit, &dark, &[]), None);
    }
}
