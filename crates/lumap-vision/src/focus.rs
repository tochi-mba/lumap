//! How sharp the projector's picture is where it lands.
//!
//! A projector has a depth of field: a box near it, or a lamp well in front of the wall, gets a
//! soft picture where the wall's is sharp, and text or a clock put there cannot be read. A scan
//! already shows stripes from 2 px to the whole picture, so for every camera pixel the contrast
//! of the fine stripes over that of the coarse ones says how much detail survives there. Both
//! come from photos of the same mean brightness (a pattern and its inverse each light half the
//! projector), so a phone's exposure, which moves between photos, cancels out; white over black
//! would not (in daylight the exposure shifts between them).

use crate::correspondence::ProjectorMap;
use crate::{Gray, Rgba};

/// The stripe widths measured, projector pixels, finest first: one channel each.
pub const WIDTHS: [u32; 4] = [4, 8, 16, 32];
/// A channel that was not measured there (not lit, or not in the scan).
pub const UNKNOWN: u8 = 255;
/// Contrast is kept as a percentage of the coarse stripes', at most this.
const MOST: f64 = 250.0;
/// The share of the coarse stripes' contrast a width must keep to count as readable.
pub const HELD: f64 = 0.5;
/// The coarse stripes the fine ones are compared with: a pixel sits on an edge of at most one
/// of them, where its contrast dips, so the strongest is its full contrast.
pub const COARSE: [u32; 3] = [64, 128, 256];

/// The Gray-code bit whose stripes are `width` projector pixels wide.
pub fn bit_of(width: u32) -> u32 {
    width.max(2).ilog2() - 1
}

/// One camera pixel's reading: the contrast kept at each of [`WIDTHS`], from its stripes'
/// contrasts on one axis (`contrast(width)`, `None` where that width was not shown).
pub fn pixel(contrast: impl Fn(u32) -> Option<f64>, least: f64) -> [Option<f64>; 4] {
    let full = COARSE
        .iter()
        .filter_map(|w| contrast(*w))
        .fold(0.0f64, f64::max);
    if full < least {
        return [None; 4];
    }
    WIDTHS.map(|w| contrast(w).map(|c| c / full))
}

/// The two axes' readings as one pixel of the sharpness image: their mean, as a percentage.
pub fn encode(x: [Option<f64>; 4], y: [Option<f64>; 4]) -> [u8; 4] {
    let mut out = [UNKNOWN; 4];
    for (k, o) in out.iter_mut().enumerate() {
        let v = match (x[k], y[k]) {
            (Some(a), Some(b)) => (a + b) / 2.0,
            (Some(a), None) | (None, Some(a)) => a,
            (None, None) => continue,
        };
        *o = (v * 100.0).round().clamp(0.0, MOST) as u8;
    }
    out
}

/// How sharp a surface is, from the sharpness image's pixels on it.
#[derive(Debug, Clone, PartialEq)]
pub struct Focus {
    /// The share of the coarse stripes' contrast kept at each of [`WIDTHS`]; `None` where not
    /// measured.
    pub kept: [Option<f64>; 4],
    /// The finest of [`WIDTHS`] that keeps [`HELD`] of its contrast; twice the widest when none
    /// does; `None` when nothing was measured.
    pub sharpest_px: Option<u32>,
}

impl Focus {
    /// Sharp enough for text and thin lines: 8 px stripes or finer read.
    pub fn sharp(&self) -> bool {
        self.sharpest_px.is_some_and(|w| w <= 8)
    }
}

/// The focus over the pixels `at` of a sharpness image (camera pixels, out of range ignored).
pub fn of(sharp: &Rgba, at: impl IntoIterator<Item = (u32, u32)>) -> Focus {
    let mut sum = [0.0f64; 4];
    let mut n = [0usize; 4];
    for (x, y) in at {
        if x >= sharp.width || y >= sharp.height {
            continue;
        }
        for (k, v) in sharp.get(x, y).iter().enumerate() {
            if *v != UNKNOWN {
                sum[k] += f64::from(*v) / 100.0;
                n[k] += 1;
            }
        }
    }
    let kept: [Option<f64>; 4] = std::array::from_fn(|k| (n[k] > 0).then(|| sum[k] / n[k] as f64));
    let sharpest_px = if kept.iter().all(Option::is_none) {
        None
    } else {
        Some(
            WIDTHS
                .iter()
                .zip(&kept)
                .find(|(_, k)| k.is_some_and(|k| k >= HELD))
                .map_or(WIDTHS[3] * 2, |(w, _)| *w),
        )
    };
    Focus { kept, sharpest_px }
}

/// The stripe width the scan can still tell from sharp: a picture that keeps half its contrast
/// at it is as sharp as the scan can see, so blur is measured from it in quadrature.
const FLOOR_PX: f64 = WIDTHS[0] as f64;
/// The blur radius, projector pixels, of a picture whose stripes keep half their contrast at a
/// width of one pixel: a disc of radius `r` halves the contrast of stripes about `r / 0.75` wide.
const RADIUS_PER_WIDTH: f64 = 0.75;
/// The widest half-contrast width told: four times the widest stripes measured.
const WIDEST_PX: f64 = 4.0 * WIDTHS[3] as f64;

/// The stripe width, projector pixels, at which the picture keeps [`HELD`] of its contrast,
/// from a reading's kept contrasts (see [`Focus::kept`]); `None` when nothing was measured.
///
/// Between two measured widths it is interpolated on a log scale; past the finest or the
/// widest it is extrapolated as a Gaussian blur would fall off, and kept within 4 to 128 px.
/// It lies between the finest width that holds and the one before it, so it is at most 8
/// exactly when [`Focus::sharp`] says sharp.
pub fn half_width(kept: [Option<f64>; 4]) -> Option<f64> {
    // A Gaussian keeps exp(-c / w²) of stripes w wide, so the half width is w·√(ln(1/k)/ln 2).
    let gauss =
        |w: f64, k: f64| w * (1.0 / k.clamp(0.01, 1.0)).ln().max(0.0).sqrt() / 2f64.ln().sqrt();
    let measured: Vec<(f64, f64)> = WIDTHS
        .iter()
        .zip(kept)
        .filter_map(|(w, k)| k.map(|k| (f64::from(*w), k.max(0.0))))
        .collect();
    let mut before: Option<(f64, f64)> = None;
    for &(w, k) in &measured {
        if k >= HELD {
            return Some(match before {
                None => gauss(w, k).clamp(FLOOR_PX, w),
                Some((pw, pk)) => {
                    let t = ((HELD - pk) / (k - pk).max(1e-9)).clamp(0.0, 1.0);
                    pw * (w / pw).powf(t)
                }
            });
        }
        before = Some((w, k));
    }
    before.map(|(w, k)| gauss(w, k).clamp(w, WIDEST_PX))
}

/// How far, in projector pixels, the projector's picture is smeared: the radius of the blur a
/// reading's kept contrasts say (see [`half_width`]); 0 for a picture as sharp as the scan can
/// tell, `None` where nothing was measured.
pub fn blur_px(kept: [Option<f64>; 4]) -> Option<f64> {
    half_width(kept).map(|w| RADIUS_PER_WIDTH * (w * w - FLOOR_PX * FLOOR_PX).max(0.0).sqrt())
}

/// The blur at which fine text and thin lines stop reading: that of a picture whose 8 px
/// stripes just keep half their contrast (where [`Focus::sharp`] stops).
pub fn soft_px() -> f64 {
    RADIUS_PER_WIDTH * (64.0 - FLOOR_PX * FLOOR_PX).sqrt()
}

/// The blur past which only broad looks read: that of a picture whose 32 px stripes just keep
/// half their contrast.
pub fn blurred_px() -> f64 {
    RADIUS_PER_WIDTH * (1024.0 - FLOOR_PX * FLOOR_PX).sqrt()
}

/// What a blur means for content.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Band {
    /// Text and thin lines read.
    Sharp,
    /// No fine text or thin lines.
    Soft,
    /// Broad looks only: colour, light, big shapes.
    Blurred,
}

impl Band {
    /// The band a blur of `px` projector pixels falls in.
    pub fn of(px: f64) -> Self {
        if px <= soft_px() {
            Self::Sharp
        } else if px <= blurred_px() {
            Self::Soft
        } else {
            Self::Blurred
        }
    }

    /// Plain words for it.
    pub fn say(self) -> &'static str {
        match self {
            Self::Sharp => "sharp",
            Self::Soft => "soft: no fine text",
            Self::Blurred => "blurred: broad looks only",
        }
    }
}

/// The projector's blur over its whole picture, on a coarse grid of equal cells that cover the
/// picture exactly (so a cell's place, as a share of the grid, is the same share of the
/// picture).
#[derive(Debug, Clone, PartialEq)]
pub struct BlurField {
    /// Cells across.
    pub width: u32,
    /// Cells down.
    pub height: u32,
    /// Each cell's blur radius in projector pixels (see [`blur_px`]), row by row; `None` where
    /// the scan did not read it.
    pub px: Vec<Option<f32>>,
}

impl BlurField {
    /// The cell at normalised picture position `(u, v)` (0 to 1 across the projector's
    /// picture); `None` outside it or where unread.
    pub fn at(&self, u: f64, v: f64) -> Option<f32> {
        if !(0.0..=1.0).contains(&u) || !(0.0..=1.0).contains(&v) || self.width == 0 {
            return None;
        }
        let i = ((u * f64::from(self.width)) as u32).min(self.width - 1);
        let j = ((v * f64::from(self.height)) as u32).min(self.height.saturating_sub(1));
        self.px
            .get(j as usize * self.width as usize + i as usize)
            .copied()
            .flatten()
    }

    /// Whether the scan read any of it.
    pub fn any(&self) -> bool {
        self.px.iter().any(Option::is_some)
    }
}

/// The blur over a projector's picture, from its sharpness image (camera pixels) and the
/// projector-to-camera map, on cells of about `cells` across. Each cell pools the readings of
/// a few of its projector pixels, as [`of`] pools a surface's; pixels the map only guessed are
/// left out.
pub fn field(sharp: &Rgba, map: &ProjectorMap, cells: u32) -> BlurField {
    let (pw, ph) = (map.proj_w.max(1), map.proj_h.max(1));
    let width = cells.clamp(1, pw);
    let height = ((f64::from(ph) * f64::from(width) / f64::from(pw)).round() as u32).clamp(1, ph);
    let (cw, ch) = (
        f64::from(pw) / f64::from(width),
        f64::from(ph) / f64::from(height),
    );
    let mut px = Vec::with_capacity(width as usize * height as usize);
    for j in 0..height {
        for i in 0..width {
            let at = (0..3u32)
                .flat_map(|b| (0..3u32).map(move |a| (a, b)))
                .filter_map(|(a, b)| {
                    let x = (f64::from(i) + f64::from(2 * a + 1) / 6.0) * cw;
                    let y = (f64::from(j) + f64::from(2 * b + 1) / 6.0) * ch;
                    let (x, y) = ((x as u32).min(pw - 1), (y as u32).min(ph - 1));
                    // A guess (the camera never saw where it lands) says nothing of focus.
                    let c = map.get(x, y).filter(|_| !map.is_guessed(x, y))?;
                    Some((c.x.round().max(0.0) as u32, c.y.round().max(0.0) as u32))
                });
            px.push(blur_px(of(sharp, at).kept).map(|b| b as f32));
        }
    }
    BlurField { width, height, px }
}

/// Measured optics across a projector's picture: blur radius (`blur`), effective projector light
/// transmission / cast-shadow attenuation (`light`, `0..=1`), and ambient room light floor
/// (`ambient`, `0..=0.35`).
#[derive(Debug, Clone, PartialEq)]
pub struct RoomOptics {
    /// Blur radius in projector pixels, on the shared cell grid.
    pub blur: BlurField,
    /// How much of the projector's light survives here (`0.08` in deep shadows/occlusions, `1.0` cleanly lit).
    pub light: Vec<f32>,
    /// Ambient room-light washout lifted above pure black (`0.0` dark room .. `0.30` bright wash).
    pub ambient: Vec<f32>,
    /// Cached maximum finite blur radius across `blur.px`.
    max_blur: f32,
}

impl RoomOptics {
    /// Wraps a bare [`BlurField`] with full light transmission and zero ambient washout.
    #[must_use]
    pub fn from_blur(blur: BlurField) -> Self {
        let len = blur.px.len();
        let max_blur = blur.px.iter().flatten().copied().fold(0.0f32, f32::max);
        Self {
            blur,
            light: vec![1.0; len],
            ambient: vec![0.0; len],
            max_blur,
        }
    }

    /// Constructs [`RoomOptics`] with cached blur maximum.
    #[must_use]
    pub fn new(blur: BlurField, light: Vec<f32>, ambient: Vec<f32>) -> Self {
        let max_blur = blur.px.iter().flatten().copied().fold(0.0f32, f32::max);
        Self {
            blur,
            light,
            ambient,
            max_blur,
        }
    }

    /// Maximum finite blur radius across [`Self::blur`], in projector pixels.
    #[must_use]
    pub fn max_blur(&self) -> f32 {
        self.max_blur
    }

    /// Clears focus blur readings while preserving light transmission and ambient washout.
    pub fn clear_blur(&mut self) {
        self.blur.px.fill(None);
        self.max_blur = 0.0;
    }

    /// True if any blur, shadow attenuation, or ambient washout would visibly change the preview.
    #[must_use]
    pub fn has_effect(&self) -> bool {
        self.max_blur > 0.0
            || self.blur.any()
            || self.light.iter().any(|&l| l < 0.98)
            || self.ambient.iter().any(|&a| a > 0.01)
    }
}

/// Computes the 90th-percentile projector white-minus-black difference on directly read pixels.
#[must_use]
pub fn reference_contrast(map: &ProjectorMap, white: &Gray, black: &Gray) -> f32 {
    if white.width == 0 || white.height == 0 || black.width == 0 || black.height == 0 {
        return 32.0;
    }
    let (pw, ph) = (map.proj_w.max(1), map.proj_h.max(1));
    let step_x = (pw / 48).max(1);
    let step_y = (ph / 32).max(1);
    let mut diffs = Vec::new();
    for y in (0..ph).step_by(step_y as usize) {
        for x in (0..pw).step_by(step_x as usize) {
            if map.is_guessed(x, y) {
                continue;
            }
            let Some(c) = map.get(x, y) else {
                continue;
            };
            let cx = (c.x.round().max(0.0) as u32)
                .min(white.width - 1)
                .min(black.width - 1);
            let cy = (c.y.round().max(0.0) as u32)
                .min(white.height - 1)
                .min(black.height - 1);
            diffs.push(white.get(cx, cy).saturating_sub(black.get(cx, cy)));
        }
    }
    if diffs.is_empty() {
        return 32.0;
    }
    diffs.sort_unstable();
    let idx = (diffs.len() * 9) / 10;
    f32::from(diffs[idx.min(diffs.len() - 1)]).max(32.0)
}

/// Computes focus blur, cast-shadow attenuation, and ambient washout across a projector's picture
/// from a scan's sharpness map, projector-to-camera map, and white/black reference photos.
#[must_use]
pub fn room_optics(
    sharp: &Rgba,
    map: &ProjectorMap,
    white: &Gray,
    black: &Gray,
    cells: u32,
) -> RoomOptics {
    let (pw, ph) = (map.proj_w.max(1), map.proj_h.max(1));
    let width = cells.clamp(1, pw);
    let height = ((f64::from(ph) * f64::from(width) / f64::from(pw)).round() as u32).clamp(1, ph);
    let blur = if sharp.width > 0 && sharp.height > 0 {
        field(sharp, map, cells)
    } else {
        BlurField {
            width,
            height,
            px: vec![None; width as usize * height as usize],
        }
    };
    let has_photos = white.width > 0 && white.height > 0 && black.width > 0 && black.height > 0;
    let ref_diff = reference_contrast(map, white, black);
    let (cw, ch) = (
        f64::from(pw) / f64::from(width),
        f64::from(ph) / f64::from(height),
    );
    let len = blur.width as usize * blur.height as usize;
    let mut light = Vec::with_capacity(len);
    let mut ambient = Vec::with_capacity(len);
    for j in 0..blur.height {
        for i in 0..blur.width {
            let mut l_sum = 0.0f32;
            let mut a_sum = 0.0f32;
            for b in 0..3u32 {
                for a in 0..3u32 {
                    let x = (f64::from(i) + f64::from(2 * a + 1) / 6.0) * cw;
                    let y = (f64::from(j) + f64::from(2 * b + 1) / 6.0) * ch;
                    let (px, py) = ((x as u32).min(pw - 1), (y as u32).min(ph - 1));
                    let Some(c) = map.get(px, py).filter(|c| c.x >= 0.0 && c.y >= 0.0) else {
                        l_sum += 0.08;
                        continue;
                    };
                    if !has_photos {
                        l_sum += if map.is_guessed(px, py) { 0.45 } else { 1.0 };
                        continue;
                    }
                    let cx = (c.x.round().max(0.0) as u32)
                        .min(white.width - 1)
                        .min(black.width - 1);
                    let cy = (c.y.round().max(0.0) as u32)
                        .min(white.height - 1)
                        .min(black.height - 1);
                    let blk = black.get(cx, cy);
                    let diff = f32::from(white.get(cx, cy).saturating_sub(blk));
                    let norm = (diff / ref_diff).clamp(0.0, 1.0);
                    let mut l = (0.08 + 0.92 * norm.powf(0.55)).clamp(0.08, 1.0);
                    if map.is_guessed(px, py) {
                        l = (l * if norm < 0.25 { 0.45 } else { 0.72 }).max(0.08);
                    }
                    let amb = ((f32::from(blk) / 255.0 - 0.14).max(0.0) * 0.40).clamp(0.0, 0.30);
                    l_sum += l;
                    a_sum += amb;
                }
            }
            light.push(l_sum / 9.0);
            ambient.push(a_sum / 9.0);
        }
    }
    RoomOptics::new(blur, light, ambient)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn stripe_widths_name_their_bits() {
        assert_eq!(bit_of(2), 0);
        assert_eq!(bit_of(4), 1);
        assert_eq!(bit_of(64), 5);
    }

    #[test]
    fn a_soft_surface_is_told_from_a_sharp_one() {
        // A wall that keeps its fine stripes, and a box near the projector that loses them
        // (the rig's box: 0.08 at 8 px, 0.24 at 16, 0.56 at 32).
        let wall = |w: u32| Some(if w >= 64 { 100.0 } else { 95.0 });
        let boxed = |w: u32| {
            Some(match w {
                4 => 3.0,
                8 => 8.0,
                16 => 24.0,
                32 => 56.0,
                _ => 100.0,
            })
        };
        let px_wall = encode(pixel(wall, 10.0), pixel(wall, 10.0));
        let px_box = encode(pixel(boxed, 10.0), pixel(boxed, 10.0));
        let img = Rgba::from_fn(4, 1, |x, _| if x < 2 { px_wall } else { px_box });
        let wall = of(&img, [(0, 0), (1, 0)]);
        assert_eq!(wall.sharpest_px, Some(4));
        assert!(wall.sharp());
        let soft = of(&img, [(2, 0), (3, 0), (9, 9)]);
        assert_eq!(soft.sharpest_px, Some(32));
        assert!(!soft.sharp());
        assert!((soft.kept[1].unwrap_or(1.0) - 0.08).abs() < 0.01);
        // Exposure cancels: the same stripes twice as bright read the same.
        assert_eq!(
            encode(pixel(|w| boxed(w).map(|c| c * 2.0), 10.0), [None; 4]),
            px_box
        );
        // Unlit, or nothing measured.
        assert_eq!(pixel(|_| Some(2.0), 10.0), [None; 4]);
        assert_eq!(encode([None; 4], [None; 4]), [UNKNOWN; 4]);
        assert_eq!(of(&img, []).sharpest_px, None);
        // Softer than every width measured.
        let blur = encode(
            pixel(|w| Some(if w >= 64 { 100.0 } else { 10.0 }), 10.0),
            [None; 4],
        );
        let img = Rgba::from_fn(1, 1, |_, _| blur);
        assert_eq!(of(&img, [(0, 0)]).sharpest_px, Some(64));
    }
    #[test]
    fn blur_is_told_in_projector_pixels_and_unread_is_not_sharp() {
        // The rig's wall keeps its 4 px stripes: as sharp as the scan can tell.
        assert_eq!(
            blur_px([Some(0.95), Some(0.97), Some(1.0), Some(1.0)]),
            Some(0.0)
        );
        // The rig's box: soft, between the 16 and 32 px stripes.
        let boxed = blur_px([Some(0.03), Some(0.08), Some(0.24), Some(0.56)]).unwrap();
        assert!(boxed > soft_px() && boxed < blurred_px(), "{boxed}");
        assert_eq!(Band::of(boxed), Band::Soft);
        // Nothing holds: blurred, but within reason.
        let lost = blur_px([Some(0.02), Some(0.03), Some(0.05), Some(0.1)]).unwrap();
        assert_eq!(Band::of(lost), Band::Blurred);
        assert!(lost <= RADIUS_PER_WIDTH * WIDEST_PX);
        // Unread is unknown, never sharp.
        assert_eq!(blur_px([None; 4]), None);
        // Holding at 8 px is the edge of sharp, as Focus::sharp says.
        let edge = blur_px([Some(0.2), Some(0.5), Some(0.9), Some(1.0)]).unwrap();
        assert!((edge - soft_px()).abs() < 1e-9);
        assert_eq!(Band::of(edge), Band::Sharp);
        // Softer readings never blur less.
        let mut last = 0.0;
        for k in [0.9, 0.7, 0.5, 0.3, 0.1] {
            let b = blur_px([Some(k * 0.5), Some(k), Some(1.0), Some(1.0)]).unwrap();
            assert!(b >= last, "{k}: {b} < {last}");
            last = b;
        }
        // A finest width left unmeasured is extrapolated from the next.
        assert!(blur_px([None, Some(0.99), Some(1.0), Some(1.0)]).unwrap() < soft_px());
        assert_eq!(Band::Blurred.say(), "blurred: broad looks only");
        assert_eq!(Band::Sharp.say(), "sharp");
        assert_eq!(Band::Soft.say(), "soft: no fine text");
    }

    #[test]
    fn a_field_maps_the_cameras_readings_onto_the_projectors_picture() {
        // Camera and projector line up one to one; the left half sharp, the right soft, and
        // the bottom rows never read.
        let (w, h) = (40u32, 20u32);
        let sharp = Rgba::from_fn(w, h, |x, y| {
            if y >= 16 {
                [UNKNOWN; 4]
            } else if x < w / 2 {
                [95, 97, 100, 100]
            } else {
                [3, 8, 24, 56]
            }
        });
        let map = ProjectorMap {
            proj_w: w,
            proj_h: h,
            cam: (0..h)
                .flat_map(|y| (0..w).map(move |x| [x as f32, y as f32]))
                .collect(),
            filled: Vec::new(),
            guessed: Vec::new(),
        };
        let f = field(&sharp, &map, 10);
        assert_eq!((f.width, f.height), (10, 5));
        assert_eq!(f.at(0.1, 0.1), Some(0.0));
        assert_eq!(
            f.at(0.9, 0.1).map(|b| Band::of(f64::from(b))),
            Some(Band::Soft)
        );
        assert_eq!(f.at(0.5, 0.95), None, "unread rows are unknown");
        assert_eq!(f.at(1.5, 0.5), None);
        assert!(f.any());
        let empty = field(&Rgba::new(0, 0), &map, 10);
        assert!(!empty.any());
    }

    #[test]
    fn room_optics_attenuates_shadows_and_lifts_ambient_washout() {
        let (w, h) = (20u32, 10u32);
        let mut cam: Vec<[f32; 2]> = (0..h)
            .flat_map(|y| (0..w).map(move |x| [x as f32, y as f32]))
            .collect();
        // Right quarter is occluded / unmapped.
        for y in 0..h {
            for x in 15..w {
                cam[(y * w + x) as usize] = [f32::NAN, f32::NAN];
            }
        }
        let map = ProjectorMap {
            proj_w: w,
            proj_h: h,
            cam,
            filled: Vec::new(),
            guessed: Vec::new(),
        };
        // Daylit black frame on the left, shadowed middle column with low white-minus-black.
        let white = Gray::from_fn(w, h, |x, _| if x < 10 { 220 } else { 40 });
        let black = Gray::from_fn(w, h, |x, _| if x < 10 { 100 } else { 38 });
        let optics = room_optics(&Rgba::new(0, 0), &map, &white, &black, 20);
        assert!(optics.has_effect());
        // Cleanly lit left cell: high transmission, non-zero ambient lift.
        assert!(optics.light[2] > 0.9, "{}", optics.light[2]);
        assert!(optics.ambient[2] > 0.05, "{}", optics.ambient[2]);
        // Occluded right cell: dark shadow floor.
        assert!(optics.light[18] < 0.15, "{}", optics.light[18]);
    }
}
