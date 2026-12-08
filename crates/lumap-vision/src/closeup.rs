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
}
