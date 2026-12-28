//! Builds one clean linear-light RGB photo and one direct-light map from a scan's stripe pairs.
//!
//! Adds each stripe photo `P` to its inverse `Q` in true linear light after exposure correction,
//! aligns each pair to the first (or resamples through a [`SlideField`]), drops the brightest and
//! darkest sample per pixel across pairs (trimmed mean), and tracks clipped raw photos per pixel.
//! For stripes between [`DIRECT_MIN_STRIPE_PX`] and [`DIRECT_MAX_STRIPE_PX`], keeps the maximum
//! `|P - Q|` per pixel as direct projector light only.

use crate::exposure::response::CameraResponse;
use crate::image::{Gray, Rgba};
use crate::shift::steady::SlideField;
use crate::shift::{self, sample_f32_bilinear};

/// Shifts smaller than this (camera pixels) are left untouched.
pub const IGNORE_SHIFT_PX: f64 = 0.1;
/// Pairs shifted further than this (camera pixels) are excluded from the clean photo.
pub const MAX_SHIFT_PX: f64 = 4.0;
/// Raw 8-bit channel value at or above which a pixel counts as clipped.
pub const CLIP_RAW: u8 = 246;
/// Narrowest stripe width contributing to the direct-light map (projector pixels).
pub const DIRECT_MIN_STRIPE_PX: u32 = 16;
/// Widest stripe width contributing to the direct-light map (projector pixels).
pub const DIRECT_MAX_STRIPE_PX: u32 = 64;

/// Recorded alignment decision for one stripe pair during clean-photo accumulation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PairShift {
    /// Zero-based pair index in push order.
    pub pair_index: usize,
    /// Horizontal shift relative to the first pair (camera pixels).
    pub dx: f64,
    /// Vertical shift relative to the first pair (camera pixels).
    pub dy: f64,
    /// True when the pair contributed to the clean average.
    pub kept: bool,
    /// True when a [`SlideField`] was used instead of a single rigid shift.
    pub used_field: bool,
}

/// Finished 16-bit clean room photo, 16-bit direct-light map, and per-pixel clip counts.
#[derive(Debug, Clone, PartialEq)]
pub struct CleanResult {
    /// Image width in camera pixels.
    pub width: u32,
    /// Image height in camera pixels.
    pub height: u32,
    /// Linear-light 16-bit RGB clean photo (row-major, 3 `u16` per pixel).
    pub clean_rgb16: Vec<u16>,
    /// Linear-light 16-bit RGB direct-light photo (row-major, 3 `u16` per pixel).
    pub direct_rgb16: Vec<u16>,
    /// Number of raw photos that clipped at each pixel (`width * height`).
    pub clipped_counts: Vec<u16>,
    /// Alignment record for every pushed pair.
    pub shifts: Vec<PairShift>,
    /// Total number of pairs included in the trimmed mean.
    pub pairs_used: usize,
}

impl CleanResult {
    /// Converts `clean_rgb16` to 8-bit RGBA for preview or compatibility.
    #[must_use]
    pub fn clean_rgba8(&self) -> Rgba {
        rgb16_to_rgba8(self.width, self.height, &self.clean_rgb16)
    }

    /// Converts `direct_rgb16` to 8-bit RGBA for preview or compatibility.
    #[must_use]
    pub fn direct_rgba8(&self) -> Rgba {
        rgb16_to_rgba8(self.width, self.height, &self.direct_rgb16)
    }
}

/// Running `f32` linear-light accumulator producing a [`CleanResult`].
pub struct CleanPhotoBuilder {
    width: u32,
    height: u32,
    reference: Option<Gray>,
    sum: Vec<[f32; 3]>,
    min_v: Vec<[f32; 3]>,
    max_v: Vec<[f32; 3]>,
    direct_max: Vec<[f32; 3]>,
    clipped_counts: Vec<u16>,
    shifts: Vec<PairShift>,
    pairs_used: usize,
}

impl CleanPhotoBuilder {
    /// Creates an empty builder for `width x height` frames.
    #[must_use]
    pub fn new(width: u32, height: u32) -> Self {
        let n = (width as usize) * (height as usize);
        Self {
            width,
            height,
            reference: None,
            sum: vec![[0.0; 3]; n],
            min_v: vec![[f32::INFINITY; 3]; n],
            max_v: vec![[0.0; 3]; n],
            direct_max: vec![[0.0; 3]; n],
            clipped_counts: vec![0; n],
            shifts: Vec::new(),
            pairs_used: 0,
        }
    }

    /// Adds one stripe pair `(p, q)` with exposure gains `(gain_p, gain_q)`.
    pub fn push_pair(
        &mut self,
        p: &Rgba,
        q: &Rgba,
        gain_p: f64,
        gain_q: f64,
        stripe_px: u32,
        response: &CameraResponse,
        field: Option<&SlideField>,
    ) -> PairShift {
        let pair_index = self.shifts.len();
        let (w, h) = (self.width, self.height);
        let n = (w as usize) * (h as usize);
        if !valid_pair_inputs(p, q, w, h, gain_p, gain_q) {
            let entry = PairShift {
                pair_index,
                dx: 0.0,
                dy: 0.0,
                kept: false,
                used_field: false,
            };
            self.shifts.push(entry);
            return entry;
        }
        let inv_p = (1.0 / gain_p) as f32;
        let inv_q = (1.0 / gain_q) as f32;
        let (sum_rgb, diff_rgb, luma) = self.linearize_pair(p, q, inv_p, inv_q, response, w, h, n);
        let (dx, dy, kept, used_field) = self.align_decision(&luma, field);
        let entry = PairShift {
            pair_index,
            dx,
            dy,
            kept,
            used_field,
        };
        self.shifts.push(entry);
        if !kept {
            return entry;
        }
        if self.reference.is_none() {
            self.reference = Some(luma);
        }
        let update_direct = (DIRECT_MIN_STRIPE_PX..=DIRECT_MAX_STRIPE_PX).contains(&stripe_px);
        let aligned_sum = resample_rgb(&sum_rgb, w, h, dx, dy, field);
        let aligned_diff = update_direct.then(|| resample_rgb(&diff_rgb, w, h, dx, dy, field));
        for (i, sum) in aligned_sum.iter().enumerate() {
            for (c, &v) in sum.iter().enumerate() {
                self.sum[i][c] += v;
                self.min_v[i][c] = self.min_v[i][c].min(v);
                self.max_v[i][c] = self.max_v[i][c].max(v);
            }
            if let Some(d) = &aligned_diff {
                for (c, &value) in d[i].iter().enumerate() {
                    self.direct_max[i][c] = self.direct_max[i][c].max(value);
                }
            }
        }
        self.pairs_used += 1;
        entry
    }

    #[allow(clippy::too_many_arguments)]
    fn linearize_pair(
        &mut self,
        p: &Rgba,
        q: &Rgba,
        inv_p: f32,
        inv_q: f32,
        response: &CameraResponse,
        w: u32,
        h: u32,
        n: usize,
    ) -> (Vec<[f32; 3]>, Vec<[f32; 3]>, Gray) {
        let mut sum_rgb = vec![[0.0_f32; 3]; n];
        let mut diff_rgb = vec![[0.0_f32; 3]; n];
        let mut luma = Gray::new(w, h);
        for (i, (pp, qp)) in p
            .data
            .chunks_exact(4)
            .zip(q.data.chunks_exact(4))
            .enumerate()
        {
            if pp[0] >= CLIP_RAW || pp[1] >= CLIP_RAW || pp[2] >= CLIP_RAW {
                self.clipped_counts[i] = self.clipped_counts[i].saturating_add(1);
            }
            if qp[0] >= CLIP_RAW || qp[1] >= CLIP_RAW || qp[2] >= CLIP_RAW {
                self.clipped_counts[i] = self.clipped_counts[i].saturating_add(1);
            }
            let pr = [0, 1, 2].map(|c| response.linearize(pp[c]) * inv_p);
            let qr = [0, 1, 2].map(|c| response.linearize(qp[c]) * inv_q);
            sum_rgb[i] = [0, 1, 2].map(|c| 0.5 * (pr[c] + qr[c]));
            diff_rgb[i] = [0, 1, 2].map(|c| (pr[c] - qr[c]).abs());
            let y = 0.2126 * sum_rgb[i][0] + 0.7152 * sum_rgb[i][1] + 0.0722 * sum_rgb[i][2];
            luma.data[i] = (y * 255.0).round().clamp(0.0, 255.0) as u8;
        }
        (sum_rgb, diff_rgb, luma)
    }

    /// Finalizes trimmed-mean clean RGB16 and max-difference direct RGB16 buffers.
    #[must_use]
    pub fn finish(self) -> CleanResult {
        let n = (self.width as usize) * (self.height as usize);
        let mut clean_rgb16 = vec![0u16; n * 3];
        let mut direct_rgb16 = vec![0u16; n * 3];
        let used = self.pairs_used;
        for i in 0..n {
            for c in 0..3 {
                let val = if used >= 3 {
                    (self.sum[i][c] - self.min_v[i][c] - self.max_v[i][c]) / (used - 2) as f32
                } else if used > 0 {
                    self.sum[i][c] / used as f32
                } else {
                    0.0
                };
                clean_rgb16[i * 3 + c] = (val * 65_535.0).round().clamp(0.0, 65_535.0) as u16;
                direct_rgb16[i * 3 + c] = (self.direct_max[i][c] * 65_535.0)
                    .round()
                    .clamp(0.0, 65_535.0) as u16;
            }
        }
        CleanResult {
            width: self.width,
            height: self.height,
            clean_rgb16,
            direct_rgb16,
            clipped_counts: self.clipped_counts,
            shifts: self.shifts,
            pairs_used: used,
        }
    }

    fn align_decision(&self, luma: &Gray, field: Option<&SlideField>) -> (f64, f64, bool, bool) {
        if field.is_some() {
            return (0.0, 0.0, true, true);
        }
        let Some(ref_img) = &self.reference else {
            return (0.0, 0.0, true, false);
        };
        let reach = (MAX_SHIFT_PX.ceil() as u32) + 6;
        let Some(s) = shift::estimate(ref_img, luma, reach) else {
            return (0.0, 0.0, true, false);
        };
        let dist = s.distance();
        if s.sure() && dist > MAX_SHIFT_PX {
            (s.dx, s.dy, false, false)
        } else if s.sure() && dist >= IGNORE_SHIFT_PX {
            (s.dx, s.dy, true, false)
        } else {
            (0.0, 0.0, true, false)
        }
    }
}

fn valid_pair_inputs(p: &Rgba, q: &Rgba, w: u32, h: u32, gain_p: f64, gain_q: f64) -> bool {
    let n = (w as usize) * (h as usize);
    n > 0
        && p.width == w
        && p.height == h
        && q.width == w
        && q.height == h
        && p.data.len() == n * 4
        && q.data.len() == n * 4
        && gain_p.is_finite()
        && gain_p > 0.0
        && gain_q.is_finite()
        && gain_q > 0.0
}

fn resample_rgb(
    src: &[[f32; 3]],
    w: u32,
    h: u32,
    dx: f64,
    dy: f64,
    field: Option<&SlideField>,
) -> Vec<[f32; 3]> {
    if field.is_none() && dx.abs() < IGNORE_SHIFT_PX && dy.abs() < IGNORE_SHIFT_PX {
        return src.to_vec();
    }
    let (wu, hu) = (w as usize, h as usize);
    let ch = |c: usize| -> Vec<f32> { src.iter().map(|px| px[c]).collect() };
    let chans = [ch(0), ch(1), ch(2)];
    let mut out = vec![[0.0_f32; 3]; wu * hu];
    for y in 0..hu {
        for x in 0..wu {
            let (fx, fy) = (x as f64 + 0.5, y as f64 + 0.5);
            let off = field.map_or((dx, dy), |f| {
                let d = f.at(fx, fy);
                (d.x, d.y)
            });
            for c in 0..3 {
                let v = sample_f32_bilinear(&chans[c], w, h, fx + off.0, fy + off.1)
                    .unwrap_or(f64::from(src[y * wu + x][c]));
                out[y * wu + x][c] = v as f32;
            }
        }
    }
    out
}

fn rgb16_to_rgba8(w: u32, h: u32, rgb16: &[u16]) -> Rgba {
    let mut data = Vec::with_capacity((w as usize) * (h as usize) * 4);
    for px in rgb16.chunks_exact(3) {
        data.push((px[0] >> 8) as u8);
        data.push((px[1] >> 8) as u8);
        data.push((px[2] >> 8) as u8);
        data.push(255);
    }
    Rgba {
        width: w,
        height: h,
        data,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rgba_solid(w: u32, h: u32, f: impl Fn(u32, u32) -> [u8; 3]) -> Rgba {
        let mut data = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            for x in 0..w {
                let rgb = f(x, y);
                data.extend_from_slice(&[rgb[0], rgb[1], rgb[2], 255]);
            }
        }
        Rgba {
            width: w,
            height: h,
            data,
        }
    }

    #[test]
    fn trimmed_mean_drops_noise_and_rejects_bright_outlier() {
        let (w, h) = (32u32, 24u32);
        let resp = CameraResponse::linear();
        let mut builder = CleanPhotoBuilder::new(w, h);
        let base = 128i32;
        let mut single_err_sq = 0.0_f64;
        for k in 0..22u32 {
            let noise = |x: u32, y: u32, salt: u32| -> u8 {
                let hval = (x.wrapping_mul(37) ^ y.wrapping_mul(91) ^ salt.wrapping_mul(131)) % 17;
                (base + hval as i32 - 8).clamp(0, 255) as u8
            };
            let p = rgba_solid(w, h, |x, y| {
                [noise(x, y, k), noise(x, y, k + 7), noise(x, y, k + 19)]
            });
            let q = rgba_solid(w, h, |x, y| {
                [noise(x, y, k + 3), noise(x, y, k + 11), noise(x, y, k + 23)]
            });
            if k == 0 {
                let mut e = 0.0;
                for px in p.data.chunks_exact(4) {
                    e += (f64::from(px[0]) - f64::from(base)).powi(2);
                }
                single_err_sq = e / f64::from(w * h);
            }
            let shift = builder.push_pair(&p, &q, 1.0, 1.0, 32, &resp, None);
            assert!(shift.kept);
        }
        // One huge clipped bright outlier frame must be trimmed completely.
        let flash = rgba_solid(w, h, |_, _| [255, 255, 255]);
        builder.push_pair(&flash, &flash, 1.0, 1.0, 32, &resp, None);

        let res = builder.finish();
        assert_eq!(res.pairs_used, 23);
        let mut clean_err_sq = 0.0_f64;
        for px in res.clean_rgb16.chunks_exact(3) {
            let v = f64::from(px[0]) / 65_535.0 * 255.0;
            clean_err_sq += (v - f64::from(base)).powi(2);
        }
        let single_std = single_err_sq.sqrt();
        let clean_std = (clean_err_sq / f64::from(w * h)).sqrt();
        assert!(
            clean_std < single_std * 0.4,
            "expected noise drop: single={single_std:.2}, clean={clean_std:.2}"
        );
        assert!(res.clipped_counts.iter().all(|&c| c >= 2));
    }

    #[test]
    fn direct_map_isolates_projector_lit_region() {
        let (w, h) = (32u32, 24u32);
        let resp = CameraResponse::linear();
        let mut builder = CleanPhotoBuilder::new(w, h);
        let p = rgba_solid(w, h, |x, _| {
            if x < 16 {
                [200, 200, 200]
            } else {
                [40, 40, 40]
            }
        });
        let q = rgba_solid(
            w,
            h,
            |x, _| if x < 16 { [40, 40, 40] } else { [40, 40, 40] },
        );
        builder.push_pair(&p, &q, 1.0, 1.0, 32, &resp, None);
        let res = builder.finish();
        let lit = res.direct_rgb16[(10 * w as usize + 6) * 3];
        let dark = res.direct_rgb16[(10 * w as usize + 24) * 3];
        assert!(lit > 30_000, "lit direct={lit}");
        assert_eq!(dark, 0, "ambient-only pixel must have zero direct light");
    }

    #[test]
    fn excessive_shift_pair_is_dropped_and_recorded() {
        let (w, h) = (64u32, 48u32);
        let resp = CameraResponse::linear();
        let mut builder = CleanPhotoBuilder::new(w, h);
        let pattern = |shift_x: i32| {
            rgba_solid(w, h, |x, y| {
                let fx = f64::from(x as i32 - shift_x);
                let fy = f64::from(y);
                let sig = 120.0
                    + 50.0 * (fx * 0.13).sin() * (fy * 0.11).cos()
                    + 35.0 * ((fx * 0.07 + fy * 0.09).cos())
                    + if (18..=36).contains(&(x as i32 - shift_x)) && (12..=34).contains(&y) {
                        40.0
                    } else {
                        0.0
                    };
                let v = sig.round().clamp(0.0, 255.0) as u8;
                [v, v, v]
            })
        };
        let ref_img = pattern(0);
        assert!(
            builder
                .push_pair(&ref_img, &ref_img, 1.0, 1.0, 32, &resp, None)
                .kept
        );
        let far = pattern(8);
        let dropped = builder.push_pair(&far, &far, 1.0, 1.0, 32, &resp, None);
        assert!(!dropped.kept);
        assert_eq!(builder.finish().pairs_used, 1);
    }
}
