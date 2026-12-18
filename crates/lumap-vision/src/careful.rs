//! Scanning carefully, for a daylit room.
//!
//! In daylight a phone exposes for the dark things in the room, so pale paint sits near the top
//! of its range with the projector black, and the projector's white adds only a few levels on
//! top (see [`crate::trouble::washed`]). A normal scan wants twenty levels between white and
//! black and six between a stripe and its inverse, so it reads the dark and shaded surfaces and
//! leaves the pale ones empty: on the rig, 66 % of the projector placed by day against 95 % at
//! night. Read slowly, the same stripes do show: a hand-run scan that took the median of seven
//! frames per photo after a long settle, and told a stripe from its inverse by three levels,
//! read the pale door and walls.
//!
//! This is that scan's decoding: full-contrast stripes down to 8 projector pixels (the finest
//! three pairs are left out, as daylight blurs them away anyway), thresholds of a few levels,
//! and readings that got only the coarse stripes kept as lower-rank readings, each the middle
//! of its band (see [`Correspondence::band`]). [`judge`] says from a scan's own white and black
//! photos whether the room needs it, and [`merge`] lays a careful scan over an earlier one.

use crate::correspondence::Correspondence;
use crate::graycode::{DecodeSettings, GrayCode};
use crate::trouble::{washed_f32, WASHED_FROM};
use crate::Gray;

/// Stripe pairs a careful scan shows per axis, coarsest first: on a 1920 x 1080 projector the
/// finest is 8 pixels wide.
pub const BITS: u32 = 8;

/// A careful scan reads a camera pixel only when it got at least this many of its stripe pairs
/// on each axis, coarsest first: on a 1920 x 1080 projector, bands 32 pixels wide or finer.
pub const MIN_BITS: u32 = 6;

/// The share of the pixels the projector reaches that are washed out (see
/// [`crate::trouble::washed`]) from which a room is scanned carefully.
pub const WASHED_SHARE: f64 = 0.15;

/// The fewest washed-out camera pixels that make a room worth scanning carefully, as a share
/// of the camera's picture: a small pale thing in an otherwise dark room is not.
pub const WASHED_LEAST: f64 = 0.01;

/// The stripes of a careful scan of a `w` x `h` projector.
pub fn code(w: u32, h: u32) -> GrayCode {
    GrayCode::coarse(w, h, BITS)
}

/// The decoder's thresholds for a careful scan: three levels between white and black, and
/// three levels plus a small contrast share between a stripe and its inverse, are enough, as each
/// photo is the median of many frames.
pub fn settings() -> DecodeSettings {
    DecodeSettings {
        min_contrast: 3,
        min_bit_contrast: 3,
        min_bit_ratio: 0.12,
        min_bits: MIN_BITS,
    }
}

/// How the room's light stands against the projector's, from the camera's photos with the
/// projector white and black.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Light {
    /// Camera pixels the projector brightens at all.
    pub reached: usize,
    /// Of those, the ones washed out by the room's light.
    pub washed: usize,
    /// Camera pixels in the picture.
    pub pixels: usize,
    /// How bright the reached pixels are with the projector black, typically (0 to 255).
    pub ambient: u8,
    /// How much the projector's white adds there, typically.
    pub gain: u8,
}

impl Light {
    /// The share of the reached pixels that are washed out.
    pub fn washed_share(&self) -> f64 {
        self.washed as f64 / self.reached.max(1) as f64
    }

    /// True when a normal scan would leave much of what the projector lights unread: a fair
    /// share of it is lit by the room so brightly that the projector adds only a few levels.
    pub fn needs_care(&self) -> bool {
        self.washed_share() >= WASHED_SHARE
            && self.washed as f64 >= WASHED_LEAST * self.pixels as f64
    }
}

/// Measures the room's light against the projector's from the scan's own white and black
/// photos, normalizing `white` against `black` via the unlit anchor when present.
pub fn judge(white: &Gray, black: &Gray) -> Light {
    let g_white = crate::exposure::anchor_white_gain(white, black).unwrap_or(1.0);
    judge_with_gains(white, black, g_white, 1.0)
}

/// Same as [`judge`], using explicit relative exposure gains `(white_gain, black_gain)` divided
/// in `f32`, while testing highlight clipping on raw `white`.
pub fn judge_with_gains(white: &Gray, black: &Gray, white_gain: f64, black_gain: f64) -> Light {
    let mut light = Light {
        reached: 0,
        washed: 0,
        pixels: white.data.len(),
        ambient: 0,
        gain: 0,
    };
    if white.data.len() != black.data.len() {
        return light;
    }
    let white_f = crate::exposure::divide_f32(white, white_gain);
    let black_f = crate::exposure::divide_f32(black, black_gain);
    let (mut ambient, mut gain) = (Vec::new(), Vec::new());
    for i in 0..white.data.len() {
        let (wf, bf) = (white_f[i], black_f[i]);
        let g = (wf - bf).max(0.0);
        if g < f32::from(WASHED_FROM) {
            continue;
        }
        light.reached += 1;
        light.washed += usize::from(washed_f32(wf, bf, white.data[i]));
        ambient.push(bf.round().clamp(0.0, 255.0) as u8);
        gain.push(g.round().clamp(0.0, 255.0) as u8);
    }
    let middle = |mut v: Vec<u8>| {
        v.sort_unstable();
        v.get(v.len() / 2).copied().unwrap_or(0)
    };
    light.ambient = middle(ambient);
    light.gain = middle(gain);
    light
}

/// Lays a careful scan over an earlier scan of the same projector from the same camera: where
/// the earlier one has no reading, the careful one's fills it, and where both read a camera
/// pixel the finer reading wins (the earlier one when they are as fine). Readings stay
/// readings, so anything filled in later between them gives way to either. `None` when the
/// two do not match in size; otherwise the merged map and how many readings came from the
/// earlier scan alone.
pub fn merge(
    earlier: &Correspondence,
    careful: &Correspondence,
) -> Option<(Correspondence, usize)> {
    let same = earlier.cam_w == careful.cam_w
        && earlier.cam_h == careful.cam_h
        && earlier.proj_w == careful.proj_w
        && earlier.proj_h == careful.proj_h
        && earlier.proj.len() == careful.proj.len();
    if !same {
        return None;
    }
    let mut out = careful.clone();
    let mut kept = 0;
    for (i, p) in earlier.proj.iter().enumerate() {
        if !p[0].is_finite() || !p[1].is_finite() {
            continue;
        }
        let read = out.proj[i][0].is_finite() && out.proj[i][1].is_finite();
        if read && careful.band(i) < earlier.band(i) {
            continue;
        }
        kept += usize::from(!read);
        out.proj[i] = *p;
        out.confidence[i] = earlier.confidence.get(i).copied().unwrap_or(0);
        out.set_band(i, earlier.band(i));
    }
    Some((out, kept))
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::*;
    use crate::graycode::{Axis, Decoder, PatternFrame};

    /// A camera that sees a 256 x 64 projector one to one in a sunlit room: `ambient` with the
    /// projector black, and the projector's white adding `gain` on top, with a level of noise.
    fn photographed(code: &GrayCode, ambient: u8, gain: u8) -> Decoder {
        let (w, h) = code.size();
        let mut dec = Decoder::new(code, w, h);
        for (i, f) in code.frames().iter().enumerate() {
            let p = code.render(f);
            let photo = Gray::from_fn(w, h, |x, y| {
                let noise = f64::from((x * 7 + y * 13 + i as u32 * 5) % 3) - 1.0;
                let v = f64::from(ambient)
                    + f64::from(gain) * f64::from(p.get(x, y)) / 255.0
                    + noise * 0.5;
                v.round().clamp(0.0, 255.0) as u8
            });
            dec.add(i, &photo);
        }
        dec
    }

    #[test]
    fn a_washed_out_wall_reads_only_carefully() {
        // Pale paint at 180 with the projector black, which adds ten levels: what the rig's
        // white door measured in the morning.
        let normal =
            photographed(&GrayCode::new(256, 64), 180, 10).finish(&DecodeSettings::default());
        assert!(
            normal.stats.valid_fraction < 0.01,
            "{}",
            normal.stats.valid_fraction
        );
        let code = code(256, 64);
        let careful = photographed(&code, 180, 10).finish(&settings());
        assert!(
            careful.stats.valid_fraction > 0.9,
            "{}",
            careful.stats.valid_fraction
        );
        let c = &careful.correspondence;
        let mut worst: f64 = 0.0;
        for y in 0..64 {
            for x in 0..256 {
                if let Some(p) = c.get(x, y) {
                    let half = f64::from(1u32 << c.band((y * 256 + x) as usize)) / 2.0;
                    let off = (p.x - f64::from(x) - 0.5)
                        .abs()
                        .max((p.y - f64::from(y) - 0.5).abs());
                    worst = worst.max(off - half);
                }
            }
        }
        assert!(worst <= 0.5, "a reading outside its band by {worst}");
    }

    #[test]
    fn a_careful_scan_leaves_out_the_finest_stripes_and_ranks_its_readings_by_them() {
        let code = code(1920, 1080);
        assert_eq!(code.bits(), (8, 8));
        assert_eq!(code.full_bits(), (11, 11));
        assert_eq!(code.frames().len(), 2 + 2 * 16);
        // A camera that sees every eighth projector pixel, in a sunlit room: every reading is
        // the middle of an 8-pixel band, and says so.
        let lit = |f: &PatternFrame, x: u32, y: u32| match *f {
            PatternFrame::White => true,
            PatternFrame::Black => false,
            PatternFrame::Bit {
                axis,
                bit,
                inverted,
            } => {
                let v = if axis == Axis::X { x } else { y };
                (((v ^ (v >> 1)) >> bit) & 1 != 0) ^ inverted
            }
        };
        let mut dec = Decoder::new(&code, 240, 135);
        for (i, f) in code.frames().iter().enumerate() {
            let photo = Gray::from_fn(240, 135, |x, y| {
                if lit(f, 8 * x + 3, 8 * y + 3) {
                    162
                } else {
                    150
                }
            });
            dec.add(i, &photo);
        }
        assert!(dec.finish(&DecodeSettings::default()).stats.valid_fraction < 0.01);
        let scan = dec.finish(&settings());
        assert!(
            scan.stats.valid_fraction > 0.9,
            "{}",
            scan.stats.valid_fraction
        );
        let c = &scan.correspondence;
        // Camera pixel (12, 10) sees projector pixel (99, 83), in the band [96, 104) x [80, 88).
        let p = c.get(12, 10).expect("read");
        assert_eq!(c.band(10 * 240 + 12), 3);
        assert_eq!((p.x, p.y), (100.0, 84.0), "{p:?}");
    }

    /// The white and black photos of the rig's room as a scan takes them, from what was
    /// measured on it (see the show skill's "In daylight"): a dark doorway, a shaded table
    /// front, a mid-grey wall, the white door and the pale wall facing the light, side by side
    /// in that order, and the dark beyond the projection below them.
    fn room(day: bool) -> (Gray, Gray) {
        let surfaces: [(u8, u8); 5] = if day {
            [(62, 135), (34, 88), (159, 186), (191, 205), (170, 176)]
        } else {
            [(8, 120), (5, 70), (20, 150), (24, 190), (22, 170)]
        };
        let pick = |x: u32, y: u32, white: bool| {
            if y >= 60 {
                // Beyond the projection: the room's light alone, the same in both photos.
                return if day { 120 } else { 6 };
            }
            let (b, w) = surfaces[(x / 40) as usize];
            if white {
                w
            } else {
                b
            }
        };
        (
            Gray::from_fn(200, 80, |x, y| pick(x, y, true)),
            Gray::from_fn(200, 80, |x, y| pick(x, y, false)),
        )
    }

    #[test]
    fn a_bright_room_with_faint_stripes_is_scanned_carefully() {
        let (white, black) = room(true);
        let light = judge(&white, &black);
        assert_eq!(light.reached, 5 * 40 * 60);
        assert_eq!(
            light.washed,
            2 * 40 * 60,
            "the white door and the pale wall"
        );
        assert!(light.needs_care(), "{light:?}");
        assert_eq!(light.ambient, 159);
    }

    #[test]
    fn a_dark_room_or_a_bright_one_with_strong_stripes_is_scanned_normally() {
        let (white, black) = room(false);
        let light = judge(&white, &black);
        assert_eq!(light.washed, 0);
        assert!(!light.needs_care(), "{light:?}");
        // Sunlit, but everything the projector lights is dark enough to read.
        let white = Gray::from_fn(200, 80, |_, y| if y < 60 { 150 } else { 120 });
        let black = Gray::from_fn(200, 80, |_, y| if y < 60 { 70 } else { 120 });
        assert!(!judge(&white, &black).needs_care());
        // A small pale thing in a dark room is not worth the slow scan.
        let white = Gray::from_fn(200, 80, |x, y| if x < 4 && y < 4 { 210 } else { 120 });
        let black = Gray::from_fn(200, 80, |x, y| if x < 4 && y < 4 { 200 } else { 10 });
        let light = judge(&white, &black);
        assert!(light.washed > 0 && !light.needs_care(), "{light:?}");
        // Photos that do not match say nothing.
        assert_eq!(judge(&Gray::new(4, 4), &Gray::new(2, 2)).reached, 0);
    }

    fn map(proj: Vec<[f32; 2]>, band: Vec<u8>) -> Correspondence {
        Correspondence {
            cam_w: proj.len() as u32,
            cam_h: 1,
            proj_w: 64,
            proj_h: 64,
            confidence: vec![9; proj.len()],
            band,
            proj,
        }
    }

    #[test]
    fn a_careful_scan_fills_where_the_earlier_one_had_nothing_and_the_finer_reading_wins() {
        let none = [f32::NAN; 2];
        // Pixel 0: only the earlier scan read it. 1: only the careful one. 2: both, the earlier
        // finer. 3: both, the careful finer. 4: both, as fine. 5: neither.
        let earlier = map(
            vec![[1.0; 2], none, [3.0; 2], [4.0; 2], [5.0; 2], none],
            vec![0, 0, 0, 5, 3, 0],
        );
        let careful = map(
            vec![none, [11.0; 2], [13.0; 2], [14.0; 2], [15.0; 2], none],
            vec![0, 3, 3, 3, 3, 0],
        );
        let (merged, kept) = merge(&earlier, &careful).expect("the same size");
        let x = |i: u32| merged.get(i, 0).map(|p| p.x);
        assert_eq!(
            (0..6).map(x).collect::<Vec<_>>(),
            vec![
                Some(1.0),
                Some(11.0),
                Some(3.0),
                Some(14.0),
                Some(5.0),
                None
            ]
        );
        assert_eq!(
            (0..5).map(|i| merged.band(i)).collect::<Vec<_>>(),
            [0, 3, 0, 3, 3]
        );
        assert_eq!(kept, 1, "one reading the careful scan did not have");
        let mut other = careful.clone();
        other.proj_w = 32;
        assert!(merge(&earlier, &other).is_none());
    }
}
