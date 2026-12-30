//! Where a scan could not read the wall, and why.
//!
//! A scan's totals hide its holes. On a test rig a white bowl took up a sixtieth of the
//! camera's picture: the phone, exposing for a dark room, clipped it to white, so a stripe and
//! its inverse looked the same there and almost nothing on it decoded, while the scan as a
//! whole reported itself fine. A hollow or glossy thing fails another way: light bounces
//! around inside it and the fine stripes blur into grey. This looks at the camera's picture
//! in squares and names the areas where either happened, so the person scanning knows which
//! object to dim, light differently or scan again close-up.
//!
//! Daylight fails a third way. A phone exposes for the dark things in a sunny room, so pale
//! paint sits at 170 or more with the projector black, and white adds only a few levels on
//! top: nothing is clipped and nothing blurs, the stripes are just too faint to read. Those
//! areas are named as washed out, with the room's light to blame.

use crate::Gray;

/// The side of the squares the picture is looked at in, in camera pixels.
pub const CELL: u32 = 32;
/// A camera pixel at or above this under the white pattern is clipped.
pub const CLIPPED: u8 = 250;
/// A square is clipped when this share of its lit pixels are.
pub const CLIPPED_SHARE: f64 = 0.3;
/// A square is blurred when this many more of its finest stripe pairs went unread than is
/// usual for the scan.
pub const BLURRED_MORE: u32 = 2;
/// A square counts when this share of it is lit by the projector.
const LIT_SHARE: f64 = 0.06;
/// The most areas named.
pub const MOST: usize = 6;
/// A pixel the projector does not light, in the `unread` picture.
pub const UNLIT: u8 = 255;
/// A pixel this bright or more with the projector black is lit by the room.
pub const WASHED_BLACK: u8 = 96;
/// Where the room lights a pixel, white adding at least this much means the projector
/// reaches it...
pub const WASHED_FROM: u8 = 4;
/// ...and less than this, that its stripes are too faint to read against the room's light.
pub const WASHED_UNDER: u8 = 24;
/// A square is washed out when this share of it is.
const WASHED_SHARE: f64 = 0.5;
/// A square is lit by bounced-light glow when this share of it has switched-sign wide stripes.
pub const GLOW_SHARE: f64 = 0.25;
/// Overall `max_gain / min_gain` ratio above which exposure is flagged as swinging severely.
pub const MAX_EXPOSURE_SWING: f64 = 2.2;
/// Adjacent Gray-code stripe-pair gain ratio above which exposure is flagged as swinging.
pub const MAX_ADJ_PAIR_SWING: f64 = 1.8;
/// Mean brightness of `black.png` (0..=255) above which ambient room light is flagged.
pub const MAX_AMBIENT_MEAN: f64 = 20.0;
/// Minimum valid decoded pixel fraction before flagging a collapsed decode.
pub const MIN_VALID_COVERAGE: f64 = 0.08;

/// True when a camera pixel that reads `white` with the projector white and `black` with it
/// black is washed out: the room lights it brightly, and the projector adds a little light
/// there, too little for stripes to read against the room's.
pub fn washed(white: u8, black: u8) -> bool {
    washed_f32(f32::from(white), f32::from(black), white)
}

/// Exposure-normalized washed-out test using `f32` brightnesses while checking highlight
/// clipping on the raw `white` pixel.
pub fn washed_f32(white: f32, black: f32, raw_white: u8) -> bool {
    let gain = (white - black).max(0.0);
    black >= f32::from(WASHED_BLACK)
        && raw_white < CLIPPED
        && gain >= f32::from(WASHED_FROM)
        && gain < f32::from(WASHED_UNDER)
}

/// What went wrong in an area.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// The camera's picture is clipped white there.
    Clipped,
    /// The fine stripes did not read there.
    Blurred,
    /// The room's own light swamps the projector's there.
    Washed,
    /// Bounced light beat direct light there (a wide stripe switched sign).
    Glow,
    /// Camera auto-exposure swung sharply between scan frames or adjacent stripe pairs.
    ExposureSwing,
    /// Ambient room light kept the black reference frame unusually bright.
    AmbientFloor,
    /// Too few camera pixels decoded (or lens/wall fit failed).
    CollapsedDecode,
}

/// An area of the camera's picture the scan could not read well.
#[derive(Debug, Clone, PartialEq)]
pub struct Trouble {
    /// What went wrong.
    pub kind: Kind,
    /// The area's box in camera pixels: left, top, width, height.
    pub area: [u32; 4],
    /// The share of its lit pixels that are clipped, 0 to 1.
    pub clipped: f64,
    /// How many of the finest stripe pairs went unread there (the worse axis), typically.
    pub unread: u32,
    /// How many are unread over the scan as a whole, typically.
    pub usual: u32,
    /// How bright the area is with the projector black, typically (0 to 255).
    pub ambient: u8,
    /// How much the projector's white adds there, typically.
    pub gain: u8,
    /// The share of its pixels flagged as bounced-light glow, 0 to 1.
    pub glow: f64,
}

impl Trouble {
    /// The area and what to do about it, in a sentence or two.
    pub fn say(&self) -> String {
        let [x, y, w, h] = self.area;
        let at = format!(
            "An area {w} by {h} around camera pixel ({}, {})",
            x + w / 2,
            y + h / 2
        );
        match self.kind {
            Kind::Clipped => format!(
                "{at} is clipped to white over {:.0} % of it, so stripes could not be told \
                 apart there. Something bright is over-exposed: give the room a little light \
                 so the camera exposes lower, or scan that object again close-up with dimmer \
                 stripes.",
                self.clipped * 100.0
            ),
            Kind::Blurred => format!(
                "{at} did not read its finest {} stripe pairs (the scan as a whole misses \
                 {}). Light spreads there: a hollow, a gloss or soft focus. Expect shapes on \
                 it to be {} projector pixels out, or scan it again close-up.",
                self.unread,
                self.usual,
                1u32 << self.unread.min(12)
            ),
            Kind::Washed => format!(
                "{at} is washed out by the room's light: it reads {} with the projector black and the projector adds only {} to that, too little for stripes to show. Close the curtains or scan after dark; darker and shaded surfaces were read.",
                self.ambient, self.gain
            ),
            Kind::Glow => format!(
                "{at} is lit by bounced light over {:.0} % of it, strong enough to flip wide stripes. \
                 Something bright beside or opposite is glowing onto it: aim the projector more straight \
                 on, cover the reflecting wall, or scan that area again on its own.",
                self.glow * 100.0
            ),
            Kind::ExposureSwing => format!(
                "Camera exposure swung {:.1}x across the scan (worst stripe pair {:.1}x). Lock \
                 exposure and disable auto-brightness on your phone or webcam, then scan again.",
                self.glow, self.clipped
            ),
            Kind::AmbientFloor => format!(
                "The room stayed bright during the black frame (average level {} of 255). Dim the \
                 room lights, close curtains, and shield glare or bounce before scanning again.",
                self.ambient
            ),
            Kind::CollapsedDecode => format!(
                "Only {:.1}% of the camera picture decoded clearly (or the lens fit did not lock). \
                 Dim the room, lock exposure, shield bright bounce, and aim squarely at the lit wall.",
                self.clipped * 100.0
            ),
        }
    }
}

/// Returns `(overall_ratio, worst_pair_ratio)` when fitted per-frame exposure gains swing beyond
/// [`MAX_EXPOSURE_SWING`] overall or [`MAX_ADJ_PAIR_SWING`] within any adjacent stripe pair.
#[must_use]
pub fn exposure_swing(gains: &[f64]) -> Option<(f64, f64)> {
    let mut lo = f64::INFINITY;
    let mut hi = 0.0_f64;
    for &g in gains {
        if g.is_finite() && g > 0.0 {
            lo = lo.min(g);
            hi = hi.max(g);
        }
    }
    if !(lo.is_finite() && lo > 0.0 && hi > 0.0) || gains.len() < 2 {
        return None;
    }
    let overall = hi / lo;
    let mut worst_pair = 1.0_f64;
    for pair in gains.get(2..).unwrap_or(&[]).chunks_exact(2) {
        let (a, b) = (pair[0], pair[1]);
        if a.is_finite() && b.is_finite() && a > 0.0 && b > 0.0 {
            worst_pair = worst_pair.max(a.max(b) / a.min(b));
        }
    }
    (overall > MAX_EXPOSURE_SWING || worst_pair > MAX_ADJ_PAIR_SWING)
        .then_some((overall, worst_pair))
}

/// Mean brightness (`0..=255`) of a grayscale photo, or `0.0` when empty.
#[must_use]
pub fn mean_brightness(gray: &Gray) -> f64 {
    if gray.data.is_empty() {
        return 0.0;
    }
    gray.data.iter().map(|&v| f64::from(v)).sum::<f64>() / gray.data.len() as f64
}

/// Checks whole-scan quality issues common on phone virtual cameras: severe exposure swings,
/// high ambient room floor on the black reference frame, and collapsed decode coverage.
#[must_use]
pub fn scan_quality_troubles(
    gains: &[f64],
    black: &Gray,
    valid_fraction: f64,
    has_lens_fit: bool,
) -> Vec<Trouble> {
    let area = [0, 0, black.width, black.height];
    let mut out = Vec::new();
    if let Some((overall, worst_pair)) = exposure_swing(gains) {
        out.push(Trouble {
            kind: Kind::ExposureSwing,
            area,
            clipped: worst_pair,
            unread: 0,
            usual: 0,
            ambient: 0,
            gain: 0,
            glow: overall,
        });
    }
    let black_mean = mean_brightness(black);
    if black_mean > MAX_AMBIENT_MEAN {
        out.push(Trouble {
            kind: Kind::AmbientFloor,
            area,
            clipped: 0.0,
            unread: 0,
            usual: 0,
            ambient: black_mean.round().clamp(0.0, 255.0) as u8,
            gain: 0,
            glow: 0.0,
        });
    }
    if valid_fraction < MIN_VALID_COVERAGE || !has_lens_fit {
        out.push(Trouble {
            kind: Kind::CollapsedDecode,
            area,
            clipped: valid_fraction.clamp(0.0, 1.0),
            unread: 0,
            usual: 0,
            ambient: black_mean.round().clamp(0.0, 255.0) as u8,
            gain: 0,
            glow: 0.0,
        });
    }
    out
}

#[derive(Clone, Copy, Default)]
struct Cell {
    lit: u32,
    clipped: u32,
    unread: u32,
    washed: u32,
    glow: u32,
    kind: Option<Kind>,
}

fn middle(mut values: Vec<u32>) -> u32 {
    if values.is_empty() {
        return 0;
    }
    values.sort_unstable();
    values[values.len() / 2]
}

/// The areas of a scan that read badly, biggest first. `white` and `black` are the camera's
/// pictures with the projector white and black; `unread` has, for every camera pixel, how
/// many of its finest stripe pairs went unread on the worse axis, or [`UNLIT`] where the
/// projector does not light it (or too faintly to read at all).
pub fn troubles(white: &Gray, black: &Gray, unread: &[u8]) -> Vec<Trouble> {
    troubles_with_gains(white, black, unread, 1.0, 1.0)
}

/// Same as [`troubles`], dividing raw `white` and `black` by their fitted exposure gains in `f32`
/// before checking contrast and washout, while checking highlight clipping on raw `white`.
pub fn troubles_with_gains(
    white: &Gray,
    black: &Gray,
    unread: &[u8],
    white_gain: f64,
    black_gain: f64,
) -> Vec<Trouble> {
    troubles_with_glow(white, black, unread, white_gain, black_gain, &[])
}

/// Same as [`troubles_with_gains`], also flagging areas where bounced light switched the sign of
/// wide stripes (`glow` has non-zero entries where [`crate::graycode::Scan::glow`] marked a
/// switched pixel).
#[allow(clippy::too_many_lines)]
pub fn troubles_with_glow(
    white: &Gray,
    black: &Gray,
    unread: &[u8],
    white_gain: f64,
    black_gain: f64,
    glow: &[u8],
) -> Vec<Trouble> {
    let (w, h) = (white.width, white.height);
    if w == 0 || h == 0 || unread.len() != white.data.len() || black.data.len() != unread.len() {
        return Vec::new();
    }
    let has_glow = glow.len() == unread.len();
    let white_f = crate::exposure::divide_f32(white, white_gain);
    let black_f = crate::exposure::divide_f32(black, black_gain);
    let is_washed = |i: usize| washed_f32(white_f[i], black_f[i], white.data[i]);
    let mut ambient: Vec<Vec<u32>> = Vec::new();
    let mut gains: Vec<Vec<u32>> = Vec::new();
    let (cols, rows) = (w.div_ceil(CELL) as usize, h.div_ceil(CELL) as usize);
    let mut cells = vec![Cell::default(); cols * rows];
    let mut per_cell: Vec<Vec<u32>> = vec![Vec::new(); cells.len()];
    ambient.resize(cells.len(), Vec::new());
    gains.resize(cells.len(), Vec::new());
    for y in 0..h {
        for x in 0..w {
            let i = (y * w + x) as usize;
            let c = (y / CELL) as usize * cols + (x / CELL) as usize;
            // Bounced-light sign reversals count whether or not the pixel decoded.
            if has_glow && glow[i] > 0 {
                cells[c].glow += 1;
            }
            // Faint light counts whether or not anything read under it.
            if is_washed(i) {
                cells[c].washed += 1;
                ambient[c].push(black_f[i].round().clamp(0.0, 255.0) as u32);
                gains[c].push((white_f[i] - black_f[i]).max(0.0).round() as u32);
            }
            if unread[i] == UNLIT {
                continue;
            }
            cells[c].lit += 1;
            if white.data[i] >= CLIPPED {
                cells[c].clipped += 1;
            }
            per_cell[c].push(u32::from(unread[i]));
        }
    }
    let enough = (f64::from(CELL * CELL) * LIT_SHARE) as u32;
    for (cell, values) in cells.iter_mut().zip(per_cell) {
        cell.unread = middle(values);
    }
    let usual = middle(
        cells
            .iter()
            .filter(|c| c.lit >= enough)
            .map(|c| c.unread)
            .collect(),
    );
    for cell in &mut cells {
        let size = f64::from(CELL * CELL);
        if f64::from(cell.glow) >= size * GLOW_SHARE {
            cell.kind = Some(Kind::Glow);
            continue;
        }
        // A square washed out over half of it, most of which did not read.
        if f64::from(cell.washed) >= size * WASHED_SHARE
            && (cell.lit < enough || cell.unread >= usual + BLURRED_MORE)
        {
            cell.kind = Some(Kind::Washed);
            continue;
        }
        if cell.lit < enough {
            continue;
        }
        cell.kind = if f64::from(cell.clipped) >= f64::from(cell.lit) * CLIPPED_SHARE {
            Some(Kind::Clipped)
        } else if cell.unread >= usual + BLURRED_MORE {
            Some(Kind::Blurred)
        } else {
            None
        };
    }
    // Squares of one kind that touch are one area.
    let mut seen = vec![false; cells.len()];
    let mut found = Vec::new();
    for start in 0..cells.len() {
        let Some(kind) = cells[start].kind else {
            continue;
        };
        if seen[start] {
            continue;
        }
        seen[start] = true;
        let mut stack = vec![start];
        let (mut x0, mut y0, mut x1, mut y1) = (usize::MAX, usize::MAX, 0, 0);
        let (mut lit, mut clipped, mut glow_px, mut unread) = (0u32, 0u32, 0u32, Vec::new());
        let (mut dark, mut gain) = (Vec::new(), Vec::new());
        while let Some(c) = stack.pop() {
            let (cx, cy) = (c % cols, c / cols);
            (x0, y0, x1, y1) = (x0.min(cx), y0.min(cy), x1.max(cx), y1.max(cy));
            dark.extend_from_slice(&ambient[c]);
            gain.extend_from_slice(&gains[c]);
            // A washed-out or glowing area is as big as that light made it, read or not.
            lit += match kind {
                Kind::Washed => cells[c].washed,
                Kind::Glow => cells[c].glow,
                Kind::Clipped | Kind::Blurred => cells[c].lit,
                Kind::ExposureSwing | Kind::AmbientFloor | Kind::CollapsedDecode => 0,
            };
            clipped += cells[c].clipped;
            glow_px += cells[c].glow;
            unread.push(cells[c].unread);
            let mut visit = |n: usize| {
                if !seen[n] && cells[n].kind == Some(kind) {
                    seen[n] = true;
                    stack.push(n);
                }
            };
            if cx > 0 {
                visit(c - 1);
            }
            if cx + 1 < cols {
                visit(c + 1);
            }
            if cy > 0 {
                visit(c - cols);
            }
            if cy + 1 < rows {
                visit(c + cols);
            }
        }
        let (left, top) = (x0 as u32 * CELL, y0 as u32 * CELL);
        let right = ((x1 as u32 + 1) * CELL).min(w);
        let bottom = ((y1 as u32 + 1) * CELL).min(h);
        let area_px = f64::from((right - left) * (bottom - top)).max(1.0);
        found.push((
            lit,
            Trouble {
                kind,
                area: [left, top, right - left, bottom - top],
                clipped: f64::from(clipped) / f64::from(lit.max(1)),
                unread: middle(unread),
                usual,
                ambient: u8::try_from(middle(dark)).unwrap_or(u8::MAX),
                gain: u8::try_from(middle(gain)).unwrap_or(u8::MAX),
                glow: f64::from(glow_px) / area_px,
            },
        ));
    }
    found.sort_by_key(|f| std::cmp::Reverse(f.0));
    found.into_iter().take(MOST).map(|(_, t)| t).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 320 by 192 camera picture: lit everywhere from x = 32 on, at grey 120 with the
    /// finest pair unread, except where `spoil` says otherwise.
    fn scan(spoil: impl Fn(u32, u32) -> Option<(u8, u8)>) -> (Gray, Vec<u8>) {
        let (w, h) = (320, 192);
        let mut white = Gray::new(w, h);
        let mut unread = vec![UNLIT; (w * h) as usize];
        for y in 0..h {
            for x in 32..w {
                let (level, missed) = spoil(x, y).unwrap_or((120, 1));
                white.set(x, y, level);
                unread[(y * w + x) as usize] = missed;
            }
        }
        (white, unread)
    }

    /// The camera's picture with the projector black, in a dark room.
    fn dark(white: &Gray) -> Gray {
        Gray::new(white.width, white.height)
    }

    #[test]
    fn a_scan_that_read_evenly_has_no_trouble() {
        let (white, unread) = scan(|_, _| None);
        assert_eq!(troubles(&white, &dark(&white), &unread), []);
        assert_eq!(
            troubles(&white, &dark(&white), &unread[1..]),
            [],
            "unlike sizes"
        );
        assert_eq!(troubles(&Gray::default(), &Gray::default(), &[]), []);
    }

    #[test]
    fn a_clipped_object_and_a_blurred_one_are_each_named_with_their_place() {
        let (white, unread) = scan(|x, y| {
            if (96..160).contains(&x) && (64..128).contains(&y) {
                // A white bowl: clipped, and nothing fine read.
                Some((253, 5))
            } else if (224..256).contains(&x) && (32..64).contains(&y) {
                // A hollow: not clipped, the three finest pairs lost.
                Some((140, 4))
            } else {
                None
            }
        });
        let found = troubles(&white, &dark(&white), &unread);
        assert_eq!(found.len(), 2, "{found:?}");
        assert_eq!(found[0].kind, Kind::Clipped);
        assert_eq!(found[0].area, [96, 64, 64, 64]);
        assert!(found[0].clipped > 0.99);
        assert_eq!(found[1].kind, Kind::Blurred);
        assert_eq!(found[1].area, [224, 32, 32, 32]);
        assert_eq!((found[1].unread, found[1].usual), (4, 1));
        let said = found[0].say();
        assert!(
            said.contains("(128, 96)") && said.contains("100 %"),
            "{said}"
        );
        let said = found[1].say();
        assert!(
            said.contains("finest 4") && said.contains("16 projector"),
            "{said}"
        );
    }

    #[test]
    fn a_few_clipped_pixels_and_unlit_squares_are_not_trouble() {
        // A glint: a tenth of one square.
        let (white, unread) = scan(|x, y| (x % 32 < 10 && y < 10 && x < 64).then_some((255, 1)));
        assert_eq!(troubles(&white, &dark(&white), &unread), []);
        // Nothing lit at all.
        let dark = Gray::new(64, 64);
        assert_eq!(troubles(&dark, &dark, &vec![UNLIT; 64 * 64]), []);
    }

    #[test]
    fn only_the_biggest_few_are_named() {
        // Clipped squares on a checkerboard never touch: each is an area of its own.
        let (white, unread) = scan(|x, y| ((x / 32 + y / 32) % 2 == 0).then_some((255, 1)));
        assert_eq!(troubles(&white, &dark(&white), &unread).len(), MOST);
    }

    #[test]
    fn pale_paint_in_daylight_is_washed_out_and_said_so() {
        // A daylit room: everything reads 170 with the projector black. The projector lights
        // x >= 32: dark things there gain 70 and read; pale paint at x 128..192 gains 6 and,
        // too faint to read at all, counts as unlit.
        let (w, h) = (320, 192);
        let (mut white, mut black) = (Gray::new(w, h), Gray::new(w, h));
        let mut unread = vec![UNLIT; (w * h) as usize];
        for y in 0..h {
            for x in 0..w {
                let pale = (128..192).contains(&x) && y >= 64;
                let (b, gain) = match (x >= 32, pale) {
                    (false, _) => (170, 0),
                    (true, true) => (176, 6),
                    (true, false) => (60, 70),
                };
                black.set(x, y, b);
                white.set(x, y, b + gain);
                if x >= 32 && !pale {
                    unread[(y * w + x) as usize] = 1;
                }
            }
        }
        let found = troubles(&white, &black, &unread);
        assert_eq!(found.len(), 1, "{found:?}");
        let t = &found[0];
        assert_eq!(t.kind, Kind::Washed);
        assert_eq!(t.area, [128, 64, 64, 128]);
        assert_eq!((t.ambient, t.gain), (176, 6));
        let said = t.say();
        assert!(
            said.contains("washed out") && said.contains("curtains"),
            "{said}"
        );
        // The room outside the projector's light gained nothing: it is not named.
        assert!(found.iter().all(|t| t.area[0] >= 32));
        // A white the phone exposed lower than black (a dimmer picture with the projector
        // on) is not light from the projector.
        let dimmer = Gray::from_fn(w, h, |x, y| black.get(x, y).saturating_sub(10));
        assert_eq!(
            troubles(&dimmer, &black, &vec![UNLIT; (w * h) as usize]),
            []
        );
    }

    #[test]
    fn bounced_light_glow_is_named_and_scattered_pixels_are_ignored() {
        let (white, unread) = scan(|_, _| None);
        let black = dark(&white);
        let (w, h) = (white.width, white.height);
        let mut glow = vec![0u8; (w * h) as usize];
        // A glowing 64 x 32 patch at x 64..128, y 32..64.
        for y in 32..64 {
            for x in 64..128 {
                glow[(y * w + x) as usize] = 255;
            }
        }
        // Scattered few pixels in another cell (< GLOW_SHARE).
        for y in 0..8 {
            for x in 0..8 {
                glow[(y * w + x) as usize] = 255;
            }
        }
        let found = troubles_with_glow(&white, &black, &unread, 1.0, 1.0, &glow);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].kind, Kind::Glow);
        assert_eq!(found[0].area, [64, 32, 64, 32]);
        assert!(found[0].glow > 0.99);
        let said = found[0].say();
        assert!(
            said.contains("bounced light") && said.contains("100 %"),
            "{said}"
        );
    }

    #[test]
    fn quality_troubles_flag_exposure_swing_ambient_floor_and_collapsed_decode() {
        let dark = Gray::from_fn(32, 24, |_, _| 5);
        let bright_black = Gray::from_fn(32, 24, |_, _| 33);

        // Clean scan stays completely quiet.
        assert!(scan_quality_troubles(&[1.0, 1.0, 1.04, 0.98], &dark, 0.72, true).is_empty());

        // Severe adjacent stripe-pair exposure swing (0.33 -> 1.35).
        let swing = scan_quality_troubles(&[1.0, 1.0, 0.33, 1.35], &dark, 0.72, true);
        assert_eq!(swing.len(), 1);
        assert_eq!(swing[0].kind, Kind::ExposureSwing);
        assert!(swing[0].say().contains("Lock exposure"));

        // Pair jump 0.26 -> 0.81 also flags exposure swing.
        assert!(exposure_swing(&[1.0, 1.0, 0.26, 0.81]).is_some());

        // High ambient black floor (mean 33 > 20).
        let amb = scan_quality_troubles(&[1.0, 1.0], &bright_black, 0.72, true);
        assert_eq!(amb.len(), 1);
        assert_eq!(amb[0].kind, Kind::AmbientFloor);
        assert_eq!(amb[0].ambient, 33);
        assert!(amb[0].say().contains("Dim the room lights"));

        // Collapsed decode (3.6% valid) and missing lens fit each trigger CollapsedDecode.
        let low = scan_quality_troubles(&[1.0, 1.0], &dark, 0.036, true);
        assert_eq!(low.len(), 1);
        assert_eq!(low[0].kind, Kind::CollapsedDecode);
        assert!(low[0].say().contains("3.6%"));

        let no_lens = scan_quality_troubles(&[1.0, 1.0], &dark, 0.55, false);
        assert_eq!(no_lens.len(), 1);
        assert_eq!(no_lens[0].kind, Kind::CollapsedDecode);
    }
}
