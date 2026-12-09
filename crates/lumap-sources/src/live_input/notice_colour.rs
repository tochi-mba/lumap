//! The colour maths behind a notification picture's frame, all in `OKLab` (Björn Ottosson's
//! perceptual space: `L` lightness 0 to 1, `a` green to red, `b` blue to yellow; as `OKLCh`,
//! chroma `C` and hue `h` in degrees). Pure and unit-tested; the banner draws with it.
//!
//! - [`palette`]: a small k-means (k = [`K`], a fixed seed) over a downsampled copy of the
//!   picture, each sample weighted by its chroma so a small vivid area still pulls a centre;
//!   shares are by area. [`Character`] adds the picture's edge colour and how many hues it has.
//! - [`Character::accent`]: the most chromatic swatch that covers a meaningful share.
//! - [`frame_colours`]: the frame's hue from the accent by a harmony rule, its lightness the one
//!   nearest a target that both stands [`MIN_DELTA_E`] apart from the picture's edge and clears
//!   [`CONTRAST`] against a dark wall, its chroma brought into the sRGB gamut at fixed lightness
//!   and hue ([`gamut_clamp`]), a dark mat tinted toward the accent, and the words in the frame's
//!   hue lifted for legibility.
//! - [`cap_table`] and [`lift`]: the picture's own colours, held under the brightness cap by
//!   scaling `OKLab` uniformly (hue and saturation kept, never out of gamut), and a gentle contrast
//!   lift for a grey wall.

use lumap_core::project::FrameHarmony;

/// An `OKLab` colour: `[L, a, b]`.
pub type Lab = [f32; 3];

/// How many colours the palette has.
pub const K: usize = 5;
/// The longest side of the copy the palette is taken from, in samples.
const SAMPLES: u32 = 48;
/// How much a sample's chroma adds to its weight in the k-means.
const CHROMA_WEIGHT: f32 = 4.0;
/// The least share of the picture a swatch needs to be its accent.
pub const MIN_SHARE: f32 = 0.05;
/// Chroma under this is grey: its hue means nothing.
pub const ACHROMATIC: f32 = 0.02;
/// Chroma from this is a colour that counts as a hue of its own.
const CHROMATIC: f32 = 0.05;
/// Hues closer than this, in degrees, are one hue.
const SAME_HUE: f32 = 40.0;
/// An accent with chroma under this makes a low-chroma picture.
const LOW_CHROMA: f32 = 0.06;
/// A picture whose mean chroma reaches this is saturated.
const SATURATED: f32 = 0.10;
/// The least distance in `OKLab` between the frame and the picture's edge.
pub const MIN_DELTA_E: f32 = 0.12;
/// The least contrast ratio (WCAG's) between the frame and a dark wall.
pub const CONTRAST: f32 = 4.5;
/// The frame's lightness when nothing pushes it elsewhere.
const FRAME_L: f32 = 0.68;
/// The frame's lightest and darkest.
const FRAME_L_RANGE: (f32, f32) = (0.40, 0.92);
/// The mat's lightness and chroma: a dark neutral, tinted toward the accent.
const MAT_L: f32 = 0.2;
const MAT_C: f32 = 0.02;
/// How much a picture's contrast is lifted, about its mean lightness.
pub const LIFT: f32 = 1.12;
/// The analogous and split rules' turns, in degrees.
const ANALOGOUS: f32 = 30.0;
const SPLIT: f32 = 150.0;

/// sRGB's transfer curve, from encoded to linear light.
#[must_use]
pub fn to_linear(c: f32) -> f32 {
    if c <= 0.040_45 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// sRGB's transfer curve, from linear light to encoded.
#[must_use]
pub fn from_linear(c: f32) -> f32 {
    if c <= 0.003_130_8 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

/// Linear sRGB to `OKLab`.
#[must_use]
pub fn linear_to_lab(c: [f32; 3]) -> Lab {
    let [r, g, b] = c;
    let l = (0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    [
        0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
        1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
        0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
    ]
}

/// `OKLab` to linear sRGB (out of `[0,1]` when out of gamut).
#[must_use]
pub fn lab_to_linear(lab: Lab) -> [f32; 3] {
    let [ll, a, b] = lab;
    let l = (ll + 0.396_337_78 * a + 0.215_803_76 * b).powi(3);
    let m = (ll - 0.105_561_346 * a - 0.063_854_17 * b).powi(3);
    let s = (ll - 0.089_484_18 * a - 1.291_485_5 * b).powi(3);
    [
        4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s,
        -1.268_438 * l + 2.609_757_4 * m - 0.341_319_38 * s,
        -0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s,
    ]
}

/// Encoded sRGB (0 to 1) to `OKLab`.
#[must_use]
pub fn from_srgb(c: [f32; 3]) -> Lab {
    linear_to_lab(c.map(to_linear))
}

/// `OKLab` to encoded sRGB (0 to 1), brought into gamut first.
#[must_use]
pub fn to_srgb(lab: Lab) -> [f32; 3] {
    lab_to_linear(gamut_clamp(lab)).map(|c| from_linear(c.clamp(0.0, 1.0)))
}

/// An 8-bit sRGB pixel to `OKLab` (the transfer curve from a table: a long GIF has millions).
#[must_use]
pub fn from_rgb8(p: [u8; 3]) -> Lab {
    static LINEAR: std::sync::OnceLock<[f32; 256]> = std::sync::OnceLock::new();
    let table = LINEAR.get_or_init(|| {
        std::array::from_fn(|v| {
            #[allow(clippy::cast_precision_loss)]
            let c = v as f32 / 255.0;
            to_linear(c)
        })
    });
    linear_to_lab(p.map(|v| table[usize::from(v)]))
}

/// `OKLab` to `OKLCh`: `(L, C, h)` with `h` in degrees, 0 to 360.
#[must_use]
pub fn lch(lab: Lab) -> (f32, f32, f32) {
    let c = lab[1].hypot(lab[2]);
    let h = lab[2].atan2(lab[1]).to_degrees().rem_euclid(360.0);
    (lab[0], c, h)
}

/// `OKLCh` to `OKLab`.
#[must_use]
pub fn from_lch(l: f32, c: f32, h: f32) -> Lab {
    let r = h.to_radians();
    [l, c * r.cos(), c * r.sin()]
}

/// The distance between two hues, in degrees (0 to 180).
#[must_use]
pub fn hue_distance(a: f32, b: f32) -> f32 {
    let d = (a - b).rem_euclid(360.0);
    d.min(360.0 - d)
}

/// Whether a colour is inside the sRGB gamut.
#[must_use]
pub fn in_gamut(lab: Lab) -> bool {
    const EPS: f32 = 1e-4;
    lab_to_linear(lab)
        .iter()
        .all(|c| (-EPS..=1.0 + EPS).contains(c))
}

/// The colour brought into the sRGB gamut the way the eye minds least: lightness clamped to
/// 0..1, then chroma reduced at that lightness and hue (bisection) until it fits. Never clipped
/// per channel, which would turn its hue.
#[must_use]
pub fn gamut_clamp(lab: Lab) -> Lab {
    let l = lab[0].clamp(0.0, 1.0);
    let fitted = [l, lab[1], lab[2]];
    if in_gamut(fitted) {
        return fitted;
    }
    let (mut lo, mut hi) = (0.0_f32, 1.0_f32);
    for _ in 0..24 {
        let mid = f32::midpoint(lo, hi);
        if in_gamut([l, lab[1] * mid, lab[2] * mid]) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    [l, lab[1] * lo, lab[2] * lo]
}

/// The distance between two colours in `OKLab` (its `ΔE`).
#[must_use]
pub fn delta_e(a: Lab, b: Lab) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// A colour's relative luminance (`Y`), 0 to 1.
#[must_use]
pub fn luminance(lab: Lab) -> f32 {
    let [r, g, b] = lab_to_linear(gamut_clamp(lab)).map(|c| c.clamp(0.0, 1.0));
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

/// WCAG's contrast ratio between two luminances.
#[must_use]
pub fn contrast(y1: f32, y2: f32) -> f32 {
    (y1.max(y2) + 0.05) / (y1.min(y2) + 0.05)
}

/// One colour of a picture's palette and the share of the picture it covers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Swatch {
    /// Its colour.
    pub lab: Lab,
    /// Its share of the picture's area, 0 to 1.
    pub share: f32,
}

/// What a picture's colours are like, found once when it is read.
#[derive(Debug, Clone, PartialEq)]
pub struct Character {
    /// Its palette, the largest share first.
    pub palette: Vec<Swatch>,
    /// The mean colour of its outermost pixels, which the mat and frame sit against.
    pub edge: Lab,
    /// Its mean chroma, by area.
    pub mean_chroma: f32,
    /// How many distinct hues it has.
    pub hues: usize,
}

impl Character {
    /// The picture's accent: of the swatches that cover at least [`MIN_SHARE`], the one with
    /// the most chroma (weighted a little by share); the largest swatch when every one is grey.
    #[must_use]
    pub fn accent(&self) -> Swatch {
        let fallback = self.palette.first().copied().unwrap_or(Swatch {
            lab: [0.5, 0.0, 0.0],
            share: 1.0,
        });
        self.palette
            .iter()
            .filter(|s| s.share >= MIN_SHARE && lch(s.lab).1 >= ACHROMATIC)
            .max_by(|a, b| score(a).total_cmp(&score(b)))
            .copied()
            .unwrap_or(fallback)
    }

    /// The rule `auto` stands for here: complementary for a low-chroma or one-hue picture (a
    /// colour that answers it), analogous for a busy, saturated one (a frame that calms it),
    /// split complementary between the two.
    #[must_use]
    pub fn auto_rule(&self) -> FrameHarmony {
        if lch(self.accent().lab).1 < LOW_CHROMA || self.hues <= 1 {
            FrameHarmony::Complementary
        } else if self.hues >= 3 || self.mean_chroma >= SATURATED {
            FrameHarmony::Analogous
        } else {
            FrameHarmony::Split
        }
    }
}

fn score(s: &Swatch) -> f32 {
    lch(s.lab).1 * s.share.sqrt()
}

/// A tiny deterministic generator (xorshift64*), so the same picture always gives the same
/// palette.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        #[allow(clippy::cast_precision_loss)]
        let v = (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 40) as f32 / (1u64 << 24) as f32;
        v
    }
}

fn distance2(a: Lab, b: Lab) -> f32 {
    (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)
}

/// A weighted k-means of `points` into at most `k` swatches (k-means++ seeding from a fixed
/// seed, at most 20 rounds), the largest share first. Empty clusters are dropped.
#[must_use]
pub fn kmeans(points: &[(Lab, f32)], k: usize) -> Vec<Swatch> {
    if points.is_empty() || k == 0 {
        return Vec::new();
    }
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    let mut centres: Vec<Lab> = Vec::with_capacity(k);
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss
    )]
    let first = ((rng.next() * points.len() as f32) as usize).min(points.len() - 1);
    centres.push(points[first].0);
    while centres.len() < k {
        let d: Vec<f32> = points
            .iter()
            .map(|(p, w)| {
                w * centres
                    .iter()
                    .map(|c| distance2(*p, *c))
                    .fold(f32::MAX, f32::min)
            })
            .collect();
        let total: f32 = d.iter().sum();
        if total <= 1e-12 {
            break;
        }
        let mut pick = rng.next() * total;
        let mut chosen = points.len() - 1;
        for (i, v) in d.iter().enumerate() {
            if pick < *v {
                chosen = i;
                break;
            }
            pick -= v;
        }
        centres.push(points[chosen].0);
    }
    let mut owner = vec![usize::MAX; points.len()];
    for _ in 0..20 {
        let mut changed = false;
        for (i, (p, _)) in points.iter().enumerate() {
            let best = (0..centres.len())
                .min_by(|a, b| distance2(*p, centres[*a]).total_cmp(&distance2(*p, centres[*b])))
                .unwrap_or(0);
            if owner[i] != best {
                owner[i] = best;
                changed = true;
            }
        }
        let mut sums = vec![([0.0_f32; 3], 0.0_f32); centres.len()];
        for (i, (p, w)) in points.iter().enumerate() {
            let s = &mut sums[owner[i]];
            for (sum, v) in s.0.iter_mut().zip(p) {
                *sum += v * w;
            }
            s.1 += w;
        }
        for (c, (sum, w)) in centres.iter_mut().zip(&sums) {
            if *w > 0.0 {
                *c = sum.map(|v| v / w);
            }
        }
        if !changed {
            break;
        }
    }
    let mut counts = vec![0usize; centres.len()];
    for o in &owner {
        counts[*o] += 1;
    }
    #[allow(clippy::cast_precision_loss)]
    let n = points.len() as f32;
    let mut out: Vec<Swatch> = centres
        .iter()
        .zip(&counts)
        .filter(|(_, n)| **n > 0)
        .map(|(c, count)| {
            #[allow(clippy::cast_precision_loss)]
            let share = *count as f32 / n;
            Swatch { lab: *c, share }
        })
        .collect();
    out.sort_by(|a, b| b.share.total_cmp(&a.share));
    out
}

/// A picture's [`Character`] from its RGBA pixels, `w` by `h`: the palette from a copy no
/// longer than [`SAMPLES`] a side (pixels mostly transparent are left out), the edge from its
/// outermost ring of samples.
#[must_use]
pub fn palette(rgba: &[u8], w: u32, h: u32) -> Character {
    let (w, h) = (w.max(1), h.max(1));
    let step = (w.max(h).div_ceil(SAMPLES)).max(1);
    let (sw, sh) = (w.div_ceil(step), h.div_ceil(step));
    let mut points = Vec::new();
    let mut edge = ([0.0_f32; 3], 0.0_f32);
    for sy in 0..sh {
        for sx in 0..sw {
            let (x, y) = ((sx * step).min(w - 1), (sy * step).min(h - 1));
            let i = ((y * w + x) * 4) as usize;
            let Some(p) = rgba.get(i..i + 4) else {
                continue;
            };
            if p[3] < 128 {
                continue;
            }
            let lab = from_rgb8([p[0], p[1], p[2]]);
            points.push((lab, 1.0 + CHROMA_WEIGHT * lch(lab).1));
            if sx == 0 || sy == 0 || sx + 1 == sw || sy + 1 == sh {
                for (sum, v) in edge.0.iter_mut().zip(lab) {
                    *sum += v;
                }
                edge.1 += 1.0;
            }
        }
    }
    let palette = kmeans(&points, K);
    #[allow(clippy::cast_precision_loss)]
    let mean_chroma = if points.is_empty() {
        0.0
    } else {
        points.iter().map(|(p, _)| lch(*p).1).sum::<f32>() / points.len() as f32
    };
    let edge = if edge.1 > 0.0 {
        edge.0.map(|v| v / edge.1)
    } else {
        [0.5, 0.0, 0.0]
    };
    let hues = count_hues(&palette);
    Character {
        palette,
        edge,
        mean_chroma,
        hues,
    }
}

/// How many distinct hues the palette's colourful swatches have.
fn count_hues(palette: &[Swatch]) -> usize {
    let mut seen: Vec<f32> = Vec::new();
    for s in palette {
        let (_, c, h) = lch(s.lab);
        if c >= CHROMATIC
            && s.share >= MIN_SHARE
            && seen.iter().all(|o| hue_distance(*o, h) > SAME_HUE)
        {
            seen.push(h);
        }
    }
    seen.len()
}

/// The two hues a rule offers for an accent's hue `h`: the one either side (the same twice for
/// complementary).
#[must_use]
pub fn harmony_hues(rule: FrameHarmony, h: f32) -> [f32; 2] {
    let turn = |d: f32| (h + d).rem_euclid(360.0);
    match rule {
        FrameHarmony::Analogous => [turn(ANALOGOUS), turn(-ANALOGOUS)],
        FrameHarmony::Split => [turn(SPLIT), turn(-SPLIT)],
        FrameHarmony::Complementary | FrameHarmony::Auto => [turn(180.0), turn(180.0)],
    }
}

/// The colours a framed picture is drawn in.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrameColours {
    /// The rule that was used (never `auto`).
    pub rule: FrameHarmony,
    /// The frame, and its glow.
    pub frame: Lab,
    /// The mat between the picture and the frame.
    pub mat: Lab,
    /// The words, in the frame's hue, lifted.
    pub words: Lab,
}

/// The frame's colours for a picture of this character, by `harmony`, with `edge_cap` the
/// brightness cap's `OKLab` scale (the edge is judged as it is shown). A grey picture's hue is
/// `fallback_hue` (the letters' own, or the app name's amber).
#[must_use]
pub fn frame_colours(
    c: &Character,
    harmony: FrameHarmony,
    edge_cap: f32,
    fallback_hue: f32,
) -> FrameColours {
    let (_, accent_c, accent_h) = lch(c.accent().lab);
    let hue = if accent_c < ACHROMATIC {
        fallback_hue
    } else {
        accent_h
    };
    let rule = match harmony {
        FrameHarmony::Auto => c.auto_rule(),
        r => r,
    };
    let edge = c.edge.map(|v| v * edge_cap.clamp(0.0, 1.0));
    let chroma = (accent_c.max(LOW_CHROMA) * 0.9).clamp(0.07, 0.15);
    let frame = harmony_hues(rule, hue)
        .into_iter()
        .map(|h| frame_at(h, chroma, edge))
        .max_by(|a, b| delta_e(*a, edge).total_cmp(&delta_e(*b, edge)))
        .unwrap_or([FRAME_L, 0.0, 0.0]);
    let (frame_l, frame_c, frame_h) = lch(frame);
    let mat_c = if accent_c < ACHROMATIC {
        MAT_C * 0.5
    } else {
        MAT_C
    };
    let mat = gamut_clamp(from_lch(MAT_L, mat_c, hue));
    let words = gamut_clamp(from_lch(
        (frame_l + 0.2).clamp(0.86, 0.95),
        (frame_c * 0.6).min(0.08),
        frame_h,
    ));
    FrameColours {
        rule,
        frame,
        mat,
        words,
    }
}

/// The frame at hue `h` and (at most) chroma `c`: of the lightnesses that clear [`CONTRAST`]
/// against a black wall and stand [`MIN_DELTA_E`] from `edge`, the nearest to [`FRAME_L`];
/// failing that (it cannot, the range is wide enough), the one furthest from `edge`.
fn frame_at(h: f32, c: f32, edge: Lab) -> Lab {
    let (lo, hi) = FRAME_L_RANGE;
    let mut best: Option<(f32, Lab)> = None;
    let mut furthest: Option<(f32, Lab)> = None;
    let mut l = lo;
    while l <= hi + 1e-6 {
        let lab = gamut_clamp(from_lch(l, c, h));
        if contrast(luminance(lab), 0.0) >= CONTRAST {
            let de = delta_e(lab, edge);
            if furthest.is_none_or(|(d, _)| de > d) {
                furthest = Some((de, lab));
            }
            let off = (l - FRAME_L).abs();
            if de >= MIN_DELTA_E && best.is_none_or(|(o, _)| off < o) {
                best = Some((off, lab));
            }
        }
        l += 0.005;
    }
    best.or(furthest)
        .map_or_else(|| gamut_clamp(from_lch(hi, c, h)), |(_, lab)| lab)
}

/// The brightness cap as a table over 8-bit sRGB values: each channel's linear light times the
/// linear light of `peak` (white goes to `peak`). That is `OKLab` scaled uniformly, `L`, `a` and
/// `b` alike by `cbrt` of it, so hue and saturation are kept and nothing leaves the gamut.
#[must_use]
pub fn cap_table(peak: f32) -> [u8; 256] {
    let k = to_linear(peak.clamp(0.0, 1.0));
    let mut t = [0u8; 256];
    for (v, out) in t.iter_mut().enumerate() {
        #[allow(clippy::cast_precision_loss)]
        let lin = to_linear(v as f32 / 255.0) * k;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        {
            *out = (from_linear(lin) * 255.0).round().clamp(0.0, 255.0) as u8;
        }
    }
    t
}

/// The `OKLab` scale [`cap_table`] applies for `peak`.
#[must_use]
pub fn cap_scale(peak: f32) -> f32 {
    to_linear(peak.clamp(0.0, 1.0)).cbrt()
}

/// The mean `OKLab` lightness of the opaque pixels of `rgba`, from a sample of them.
#[must_use]
pub fn mean_lightness(rgba: &[u8]) -> f32 {
    let n = rgba.len() / 4;
    let step = (n / 4096).max(1);
    let (mut sum, mut count) = (0.0_f32, 0.0_f32);
    for p in rgba.chunks_exact(4).step_by(step) {
        if p[3] >= 128 {
            sum += from_rgb8([p[0], p[1], p[2]])[0];
            count += 1.0;
        }
    }
    if count > 0.0 {
        sum / count
    } else {
        0.5
    }
}

/// A gentle contrast lift for a grey wall, in place: each pixel's `OKLab` lightness pushed
/// [`LIFT`] times as far from `mean` (the picture's mean lightness), its `a` and `b` kept, then
/// brought back into gamut at that lightness and hue. Alpha is untouched.
pub fn lift(rgba: &mut [u8], mean: f32) {
    for p in rgba.chunks_exact_mut(4) {
        if p[3] == 0 {
            continue;
        }
        let lab = from_rgb8([p[0], p[1], p[2]]);
        let l = (mean + (lab[0] - mean) * LIFT).clamp(0.0, 1.0);
        let rgb = to_srgb([l, lab[1], lab[2]]);
        for (k, c) in rgb.iter().enumerate() {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            {
                p[k] = (c * 255.0).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
}

#[cfg(test)]
#[path = "notice_colour_tests.rs"]
mod tests;
