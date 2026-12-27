//! Sub-pixel directional gradient peak extraction along undistorted camera-space normals.
//!
//! Samples are taken directly from the camera's own white photo (falling back to the black photo
//! where pixels are burnt out), never from sawtoothed projector-space photos. Each sample point
//! along the ideal undistorted side is mapped back through the camera lens model to read the
//! smoothed Sobel gradient.

use crate::features::prepared::{sample, SIGMA};
use crate::features::{blur, sobel};
use crate::image::Gray;
use crate::side_snap::lines::Side;
use lumap_core::geom::Vec2;

/// Spacing between normal samples across a side, in camera pixels.
pub(crate) const NORMAL_STEP: f64 = 0.5;
/// Start fraction along the side (skips the corner blend region).
const ALONG_START: f64 = 0.04;
/// End fraction along the side (skips the corner blend region).
const ALONG_END: f64 = 0.96;
/// Minimum number of sampling stations along a side.
const MIN_PLACES: usize = 12;
/// Maximum number of sampling stations along a side.
const MAX_PLACES: usize = 240;
/// Maximum peaks kept at any single sampling station.
const MAX_PEAKS_PER_SAMPLE: usize = 4;
/// Minimum alignment `|g . out| / |g|` (about 41 degrees from the side normal).
const MIN_ALIGN: f64 = 0.75;
/// Peaks must exceed this multiple of the local noise floor.
const NOISE_MULTIPLE: f64 = 4.0;
/// Floor on local Sobel gradient noise so noiseless synthetic images still reject weak ripples.
const MIN_NOISE: f64 = 2.0;
/// Pixels at or above this brightness in the white photo fall back to the black photo.
const BURNT_LEVEL: u8 = 250;
/// Padding around the ROI box so Gaussian smoothing avoids boundary artifacts.
const ROI_MARGIN: f64 = 6.0;
/// Minimum side length in camera pixels for peak extraction.
const MIN_SIDE_LEN: f64 = 8.0;
/// Default search radius across a side in camera pixels.
pub(crate) const DEFAULT_REACH: f64 = 14.0;
/// Maximum allowed search radius across a side in camera pixels.
const MAX_REACH: f64 = 40.0;

/// Cropped smoothed camera-space gradient field ready for repeated normal sampling.
pub struct GradientField {
    left: usize,
    top: usize,
    w: usize,
    h: usize,
    photo_w: f64,
    photo_h: f64,
    white_gx: Vec<f32>,
    white_gy: Vec<f32>,
    black: Option<(Vec<f32>, Vec<f32>)>,
    burnt: Vec<f32>,
}

/// One sub-pixel gradient peak measured across a side at one sampling station.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Peak {
    /// Index of the sampling station along the side (`0..places`).
    pub sample_index: usize,
    /// Normalised position `t` along the side (`0.04..=0.96`).
    pub along: f64,
    /// Signed sub-pixel offset from the input side along `side.out`.
    pub offset: f64,
    /// Unsigned gradient strength at the peak (Sobel units).
    pub strength: f64,
    /// `true` when brightness rises going outward along `side.out`.
    pub lighter: bool,
    /// Approximate full-width at half-maximum of the peak, in camera pixels.
    pub width: f64,
}

/// All sub-pixel gradient peaks extracted along one side.
#[derive(Debug, Clone, PartialEq)]
pub struct SampledSide {
    /// The input side in undistorted camera coordinates.
    pub side: Side,
    /// Side length in undistorted camera pixels.
    pub len: f64,
    /// Number of sampling stations placed along `4%..=96%` of the side.
    pub places: usize,
    /// Normalised `t` position of each sampling station.
    pub along: Vec<f64>,
    /// Extracted peaks across all stations.
    pub peaks: Vec<Peak>,
    /// Robust local gradient noise estimate (Sobel units).
    pub noise: f64,
    /// Share of stations whose centre lies inside the camera frame.
    pub inside: f64,
    /// Share of stations whose centre is burnt out in the white photo.
    pub burnt: f64,
}

impl GradientField {
    /// Builds a cropped camera-space gradient field covering `points` plus `reach` pixels.
    ///
    /// Uses `black` wherever `white` is burnt out (`>= 250`) when both photos share the same
    /// dimensions. Returns `None` if `white` is empty, inconsistent, or `points` miss the frame.
    pub fn new(white: &Gray, black: &Gray, points: &[Vec2], reach: f64) -> Option<Self> {
        if !white.is_consistent() || white.width < 8 || white.height < 8 || points.is_empty() {
            return None;
        }
        let reach = reach.clamp(2.0, MAX_REACH);
        let photo_w = f64::from(white.width);
        let photo_h = f64::from(white.height);
        let pad = reach + ROI_MARGIN;
        let (mut x0, mut y0) = (photo_w, photo_h);
        let (mut x1, mut y1) = (0.0f64, 0.0f64);
        for p in points {
            if !p.is_finite() {
                continue;
            }
            x0 = x0.min(p.x - pad);
            y0 = y0.min(p.y - pad);
            x1 = x1.max(p.x + pad);
            y1 = y1.max(p.y + pad);
        }
        let (x0, y0) = (x0.max(0.0).floor(), y0.max(0.0).floor());
        let (x1, y1) = (x1.min(photo_w).ceil(), y1.min(photo_h).ceil());
        if !(x1 - x0 >= 8.0 && y1 - y0 >= 8.0) {
            return None;
        }
        let (left, top) = (x0 as usize, y0 as usize);
        let (w, h) = ((x1 - x0) as usize, (y1 - y0) as usize);
        let white_crop = crop_gray(white, left, top, w, h);
        let (white_gx, white_gy) = sobel(&blur(&white_crop, SIGMA));
        let same_size =
            black.is_consistent() && (black.width, black.height) == (white.width, white.height);
        let black_grad = same_size.then(|| {
            let black_crop = crop_gray(black, left, top, w, h);
            sobel(&blur(&black_crop, SIGMA))
        });
        let burnt_gray = Gray {
            width: w as u32,
            height: h as u32,
            data: white_crop
                .data
                .iter()
                .map(|&v| if v >= BURNT_LEVEL { 255 } else { 0 })
                .collect(),
        };
        let burnt = blur(&burnt_gray, SIGMA)
            .data
            .into_iter()
            .map(|v| f32::from(v) / 255.0)
            .collect();
        Some(Self {
            left,
            top,
            w,
            h,
            photo_w,
            photo_h,
            white_gx,
            white_gy,
            black: black_grad,
            burnt,
        })
    }

    fn holds(&self, p: Vec2) -> bool {
        p.is_finite()
            && p.x > 2.5
            && p.y > 2.5
            && p.x < self.photo_w - 2.5
            && p.y < self.photo_h - 2.5
    }

    fn is_burnt(&self, local: Vec2) -> bool {
        sample(&self.burnt, self.w, self.h, local) > 0.3
    }

    /// Directional gradient along `out` at photo coordinate `p` (zero if misaligned or outside).
    fn rise(&self, p: Vec2, out: Vec2) -> f64 {
        if !self.holds(p) {
            return 0.0;
        }
        let local = p - Vec2::new(self.left as f64, self.top as f64);
        let (gx_buf, gy_buf) = match &self.black {
            Some((bgx, bgy)) if self.is_burnt(local) => (bgx.as_slice(), bgy.as_slice()),
            _ => (self.white_gx.as_slice(), self.white_gy.as_slice()),
        };
        let g = Vec2::new(
            sample(gx_buf, self.w, self.h, local),
            sample(gy_buf, self.w, self.h, local),
        );
        let mag = g.length();
        let along_out = g.dot(out);
        if mag > 1e-6 && along_out.abs() >= MIN_ALIGN * mag {
            along_out
        } else {
            0.0
        }
    }
}

fn crop_gray(src: &Gray, left: usize, top: usize, w: usize, h: usize) -> Gray {
    let stride = src.width as usize;
    let mut data = Vec::with_capacity(w * h);
    for y in top..top + h {
        data.extend_from_slice(&src.data[y * stride + left..y * stride + left + w]);
    }
    Gray {
        width: w as u32,
        height: h as u32,
        data,
    }
}

/// Estimates the robust gradient noise floor from the profile buffer using `1.4826 * MAD`.
fn estimate_noise(profile: &[f64]) -> f64 {
    let mut abs_vals: Vec<f64> = profile
        .iter()
        .copied()
        .map(f64::abs)
        .filter(|v| v.is_finite())
        .collect();
    if abs_vals.len() < 16 {
        return MIN_NOISE;
    }
    abs_vals.sort_by(f64::total_cmp);
    let median = abs_vals[abs_vals.len() / 2];
    (1.4826 * median).max(MIN_NOISE)
}

/// Measures the half-maximum width of a peak centered at `idx` in `row`.
fn peak_width(row: &[f64], idx: usize, peak_abs: f64) -> f64 {
    let half_max = 0.5 * peak_abs;
    let mut left = idx as f64;
    for i in (0..idx).rev() {
        let cur = row[i].abs();
        if cur <= half_max {
            let next = row[i + 1].abs();
            let frac = if (next - cur).abs() > 1e-9 {
                ((next - half_max) / (next - cur)).clamp(0.0, 1.0)
            } else {
                0.0
            };
            left = (i + 1) as f64 - frac;
            break;
        }
        left = i as f64;
    }
    let mut right = idx as f64;
    for (i, val) in row.iter().enumerate().skip(idx + 1) {
        let cur = val.abs();
        if cur <= half_max {
            let prev = row[i - 1].abs();
            let frac = if (prev - cur).abs() > 1e-9 {
                ((prev - half_max) / (prev - cur)).clamp(0.0, 1.0)
            } else {
                0.0
            };
            right = (i - 1) as f64 + frac;
            break;
        }
        right = i as f64;
    }
    ((right - left) * NORMAL_STEP).max(NORMAL_STEP)
}

/// Extracts up to `MAX_PEAKS_PER_SAMPLE` sub-pixel peaks along one averaged profile row.
fn extract_row_peaks(
    row: &[f64],
    station: usize,
    along_t: f64,
    half: usize,
    threshold: f64,
    out: &mut Vec<Peak>,
) {
    let mut local: Vec<Peak> = Vec::new();
    for (j, win) in row.windows(3).enumerate() {
        let (a, b, c) = (win[0].abs(), win[1].abs(), win[2].abs());
        if b < threshold || b < a || b <= c {
            continue;
        }
        let den = a - 2.0 * b + c;
        let shift = if den < -1e-9 {
            (0.5 * (a - c) / den).clamp(-0.5, 0.5)
        } else {
            0.0
        };
        let idx = j + 1;
        local.push(Peak {
            sample_index: station,
            along: along_t,
            offset: (idx as f64 - half as f64 + shift) * NORMAL_STEP,
            strength: b,
            lighter: win[1] > 0.0,
            width: peak_width(row, idx, b),
        });
    }
    local.sort_by(|x, y| y.strength.total_cmp(&x.strength));
    local.truncate(MAX_PEAKS_PER_SAMPLE);
    out.extend(local);
}

/// Samples sub-pixel gradient peaks along `side` (undistorted camera coordinates) across
/// `[-reach, +reach]` pixels, averaging over 3 px along the side.
///
/// `bend` maps an ideal undistorted camera point back to where the lens shows it in the photo.
pub fn sample_side_peaks(
    field: &GradientField,
    side: Side,
    reach: f64,
    bend: &dyn Fn(Vec2) -> Vec2,
) -> SampledSide {
    let len = side.a.distance(side.b);
    if !len.is_finite() || len < MIN_SIDE_LEN || !reach.is_finite() {
        return SampledSide {
            side,
            len: if len.is_finite() { len } else { 0.0 },
            places: 0,
            along: Vec::new(),
            peaks: Vec::new(),
            noise: MIN_NOISE,
            inside: 0.0,
            burnt: 0.0,
        };
    }
    let reach = reach.clamp(2.0, MAX_REACH);
    let span = ALONG_END - ALONG_START;
    let places = ((len * span).round() as usize).clamp(MIN_PLACES, MAX_PLACES);
    let half = (reach / NORMAL_STEP).round() as usize + 2;
    let width = 2 * half + 1;
    let along: Vec<f64> = (0..places)
        .map(|k| ALONG_START + span * (k as f64 + 0.5) / places as f64)
        .collect();
    let mut raw = vec![0.0f64; places * width];
    let (mut inside_count, mut burnt_count) = (0usize, 0usize);
    for (t, row) in along.iter().zip(raw.chunks_exact_mut(width)) {
        let ideal = side.a.lerp(side.b, *t);
        let photo_p = bend(ideal);
        if field.holds(photo_p) {
            inside_count += 1;
            let local = photo_p - Vec2::new(field.left as f64, field.top as f64);
            burnt_count += usize::from(field.is_burnt(local));
        }
        for (j, cell) in row.iter_mut().enumerate() {
            let off = (j as f64 - half as f64) * NORMAL_STEP;
            let sample_p = bend(ideal + side.out.scale(off));
            *cell = field.rise(sample_p, side.out);
        }
    }
    let noise = estimate_noise(&raw);
    let threshold = (NOISE_MULTIPLE * noise).max(MIN_NOISE * NOISE_MULTIPLE);
    let mut peaks = Vec::new();
    let mut avg_row = vec![0.0f64; width];
    for (k, &t) in along.iter().enumerate() {
        let k_prev = k.saturating_sub(1);
        let k_next = (k + 1).min(places - 1);
        for (j, val) in avg_row.iter_mut().enumerate() {
            *val = (raw[k_prev * width + j] + raw[k * width + j] + raw[k_next * width + j]) / 3.0;
        }
        extract_row_peaks(&avg_row, k, t, half, threshold, &mut peaks);
    }
    SampledSide {
        side,
        len,
        places,
        along,
        peaks,
        noise,
        inside: inside_count as f64 / places as f64,
        burnt: burnt_count as f64 / places as f64,
    }
}
