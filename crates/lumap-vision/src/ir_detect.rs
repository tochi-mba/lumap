//! Pure monochrome infrared (IR) Night Vision frame detection.
//!
//! Cameras with 850 nm / 940 nm IR LEDs turn pitch-black rooms into well-lit monochrome images.
//! Detecting that state lets lumap show a calm **Night vision** badge, steer colour-sampling and
//! visible-light scan jobs away from monochrome feeds, and prefer IR cameras for dark-room
//! sensing.
//!
//! To avoid false positives:
//! - A covered pitch-black lens is rejected by luminance mean/percentile and variance checks.
//! - Random colour or grayscale static is rejected by chroma and adjacent-pixel correlation.
//! - A black-and-white film playing on a television in a colour room is rejected because the
//!   surrounding scene still carries high-percentile chroma.
//! - A flat grey wall in daylight is rejected by dynamic-range/variance and tint checks.
//! - A colour camera in a very dim room is rejected by low luminance and colour-noise chroma.

/// Default interval between detector samples so detection never runs on every frame.
pub const DEFAULT_SAMPLE_INTERVAL_SECS: f64 = 1.5;

/// Default hold duration before a detected Night Vision mode change counts, preventing flicker.
pub const DEFAULT_HOLD_SECS: f64 = 10.0;

const GRID_COLS: usize = 16;
const GRID_ROWS: usize = 12;

/// Maximum median pixel chroma (`max(r,g,b) - min(r,g,b)`) for an IR monochrome feed.
const MAX_MEDIAN_CHROMA: u8 = 5;
/// Maximum 85th-percentile chroma so a B&W TV inside a colour room is rejected.
const MAX_P85_CHROMA: u8 = 10;
/// Minimum mean luminance or 95th-percentile luminance to reject pitch-black/dim feeds.
const MIN_MEAN_LUMA: f64 = 25.0;
const MIN_P95_LUMA: u8 = 65;
/// Minimum luminance standard deviation and 95th-to-5th percentile span to reject flat walls.
const MIN_LUMA_STD: f64 = 12.0;
const MIN_LUMA_SPAN: u8 = 35;
/// Minimum correlation between horizontally adjacent pixels to reject uncorrelated noise static.
const MIN_NEIGHBOR_CORR: f64 = 0.25;

#[inline]
fn chroma_u8(r: u8, g: u8, b: u8) -> u8 {
    r.max(g).max(b) - r.min(g).min(b)
}

#[inline]
fn luma_f64(r: u8, g: u8, b: u8) -> f64 {
    0.299 * f64::from(r) + 0.587 * f64::from(g) + 0.114 * f64::from(b)
}

#[inline]
fn sample_rgb(rgba: &[u8], width: usize, x: usize, y: usize) -> Option<(u8, u8, u8)> {
    let idx = y.checked_mul(width)?.checked_add(x)?.checked_mul(4)?;
    if idx + 3 > rgba.len() {
        return None;
    }
    Some((rgba[idx], rgba[idx + 1], rgba[idx + 2]))
}

fn percentile_u8(sorted: &[u8], num: usize, den: usize) -> u8 {
    if sorted.is_empty() {
        return 0;
    }
    let idx = ((sorted.len() - 1) * num) / den.max(1);
    sorted[idx]
}

fn pearson_corr(pairs: &[(f64, f64)]) -> f64 {
    if pairs.len() < 2 {
        return 0.0;
    }
    let n = pairs.len() as f64;
    let mean_a = pairs.iter().map(|(a, _)| a).sum::<f64>() / n;
    let mean_b = pairs.iter().map(|(_, b)| b).sum::<f64>() / n;
    let mut num = 0.0;
    let mut da2 = 0.0;
    let mut db2 = 0.0;
    for &(a, b) in pairs {
        let da = a - mean_a;
        let db = b - mean_b;
        num += da * db;
        da2 += da * da;
        db2 += db * db;
    }
    let denom = (da2 * db2).sqrt();
    if denom <= 1e-9 {
        0.0
    } else {
        num / denom
    }
}

/// Returns `true` when `rgba` looks like a genuine monochrome infrared (IR) Night Vision frame.
///
/// Samples an interior grid so black letterbox borders or HUD overlays do not dominate.
#[must_use]
pub fn is_monochrome_ir_frame(rgba: &[u8], width: u32, height: u32) -> bool {
    let w = width as usize;
    let h = height as usize;
    if w < 8 || h < 8 {
        return false;
    }
    let Some(expected_len) = w.checked_mul(h).and_then(|n| n.checked_mul(4)) else {
        return false;
    };
    if rgba.len() < expected_len {
        return false;
    }

    // Stay inside a 10% margin on each edge to avoid letterbox bars and corner timestamps.
    let x0 = w / 10;
    let x1 = (w - x0).saturating_sub(2).max(x0);
    let y0 = h / 10;
    let y1 = (h - y0).saturating_sub(1).max(y0);
    let span_x = x1.saturating_sub(x0);
    let span_y = y1.saturating_sub(y0);

    let mut chromas = Vec::with_capacity(GRID_COLS * GRID_ROWS);
    let mut lumas_u8 = Vec::with_capacity(GRID_COLS * GRID_ROWS);
    let mut lumas_f = Vec::with_capacity(GRID_COLS * GRID_ROWS);
    let mut neighbor_pairs = Vec::with_capacity(GRID_COLS * GRID_ROWS);

    for gy in 0..GRID_ROWS {
        let y = if GRID_ROWS > 1 {
            y0 + (span_y * gy) / (GRID_ROWS - 1)
        } else {
            y0
        };
        for gx in 0..GRID_COLS {
            let x = if GRID_COLS > 1 {
                x0 + (span_x * gx) / (GRID_COLS - 1)
            } else {
                x0
            };
            let Some((r, g, b)) = sample_rgb(rgba, w, x, y) else {
                return false;
            };
            let Some((nr, ng, nb)) = sample_rgb(rgba, w, x + 1, y) else {
                return false;
            };
            let lum = luma_f64(r, g, b);
            let nlum = luma_f64(nr, ng, nb);
            chromas.push(chroma_u8(r, g, b));
            lumas_u8.push(lum.round().clamp(0.0, 255.0) as u8);
            lumas_f.push(lum);
            neighbor_pairs.push((lum, nlum));
        }
    }

    chromas.sort_unstable();
    lumas_u8.sort_unstable();

    let median_chroma = percentile_u8(&chromas, 1, 2);
    let p85_chroma = percentile_u8(&chromas, 85, 100);
    if median_chroma > MAX_MEDIAN_CHROMA || p85_chroma > MAX_P85_CHROMA {
        return false;
    }

    let n = lumas_f.len() as f64;
    let mean_luma = lumas_f.iter().sum::<f64>() / n;
    let p5_luma = percentile_u8(&lumas_u8, 5, 100);
    let p95_luma = percentile_u8(&lumas_u8, 95, 100);
    if mean_luma < MIN_MEAN_LUMA || p95_luma < MIN_P95_LUMA {
        return false;
    }

    let var = lumas_f
        .iter()
        .map(|l| {
            let d = l - mean_luma;
            d * d
        })
        .sum::<f64>()
        / n;
    let luma_std = var.sqrt();
    if luma_std < MIN_LUMA_STD || p95_luma.saturating_sub(p5_luma) < MIN_LUMA_SPAN {
        return false;
    }

    pearson_corr(&neighbor_pairs) >= MIN_NEIGHBOR_CORR
}

/// Rate-limited and hysteresis-debounced IR Night Vision detector for camera workers.
///
/// Samples at most once every `sample_interval_secs` (default 1.5 s) and holds a detected state
/// change for `hold_secs` (default 10 s) before flipping [`Self::is_ir`].
#[derive(Debug, Clone)]
pub struct NightVisionDetector {
    sample_interval_secs: f64,
    hold_secs: f64,
    last_sample_at: Option<f64>,
    stable_ir: bool,
    pending: Option<(bool, f64)>,
}

impl Default for NightVisionDetector {
    fn default() -> Self {
        Self::new(DEFAULT_SAMPLE_INTERVAL_SECS, DEFAULT_HOLD_SECS)
    }
}

impl NightVisionDetector {
    /// Creates a detector with the given sampling interval and hold duration (seconds).
    #[must_use]
    pub fn new(sample_interval_secs: f64, hold_secs: f64) -> Self {
        Self {
            sample_interval_secs: if sample_interval_secs.is_finite() {
                sample_interval_secs.max(0.0)
            } else {
                DEFAULT_SAMPLE_INTERVAL_SECS
            },
            hold_secs: if hold_secs.is_finite() {
                hold_secs.max(0.0)
            } else {
                DEFAULT_HOLD_SECS
            },
            last_sample_at: None,
            stable_ir: false,
            pending: None,
        }
    }

    /// Current debounced Night Vision state.
    #[must_use]
    pub const fn is_ir(&self) -> bool {
        self.stable_ir
    }

    /// Feeds a candidate frame at monotonic timestamp `now_s`.
    ///
    /// Returns [`Self::is_ir`] without scanning pixels when called earlier than
    /// `sample_interval_secs` after the previous sample.
    pub fn observe(&mut self, now_s: f64, rgba: &[u8], width: u32, height: u32) -> bool {
        if !now_s.is_finite() {
            return self.stable_ir;
        }
        if let Some(prev) = self.last_sample_at {
            if now_s >= prev && (now_s - prev) < self.sample_interval_secs {
                return self.stable_ir;
            }
        }
        self.last_sample_at = Some(now_s);

        let raw = is_monochrome_ir_frame(rgba, width, height);
        if raw == self.stable_ir {
            self.pending = None;
            return self.stable_ir;
        }
        match self.pending {
            Some((state, since)) if state == raw => {
                if (now_s - since).max(0.0) >= self.hold_secs {
                    self.stable_ir = raw;
                    self.pending = None;
                }
            }
            _ => {
                if self.hold_secs <= 1e-9 {
                    self.stable_ir = raw;
                    self.pending = None;
                } else {
                    self.pending = Some((raw, now_s));
                }
            }
        }
        self.stable_ir
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_frame(w: u32, h: u32, mut f: impl FnMut(u32, u32) -> [u8; 3]) -> Vec<u8> {
        let mut buf = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            for x in 0..w {
                let [r, g, b] = f(x, y);
                buf.extend_from_slice(&[r, g, b, 255]);
            }
        }
        buf
    }

    fn ir_room_frame(w: u32, h: u32) -> Vec<u8> {
        make_frame(w, h, |x, y| {
            // Smooth bedroom gradient with bed/wall contrast and slight 850nm purple cast (chroma <= 2).
            let wall = ((x * 160) / w.max(1)) as u8;
            let bed = if y > h / 2 && x > w / 4 { 45 } else { 15 };
            let v = wall.saturating_add(bed).clamp(18, 220);
            [v.saturating_add(2), v, v.saturating_add(1)]
        })
    }

    fn lcg(state: &mut u32) -> u8 {
        *state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (*state >> 24) as u8
    }

    #[test]
    fn detects_real_monochrome_ir_room_frame() {
        let ir = ir_room_frame(160, 120);
        assert!(is_monochrome_ir_frame(&ir, 160, 120));
    }

    #[test]
    fn rejects_saturated_colour_frame() {
        let colour = make_frame(160, 120, |x, y| {
            let r = ((x * 220) / 160) as u8;
            let g = ((y * 180) / 120) as u8;
            let b = 90;
            [r, g, b]
        });
        assert!(!is_monochrome_ir_frame(&colour, 160, 120));
    }

    #[test]
    fn rejects_all_black_covered_lens() {
        let black = make_frame(160, 120, |x, y| {
            let v = ((x + y) % 4) as u8;
            [v, v, v]
        });
        assert!(!is_monochrome_ir_frame(&black, 160, 120));
    }

    #[test]
    fn rejects_grayscale_and_colour_noisy_static() {
        let mut seed = 0x1234_5678_u32;
        let gray_snow = make_frame(160, 120, |_, _| {
            let v = lcg(&mut seed);
            [v, v, v]
        });
        assert!(!is_monochrome_ir_frame(&gray_snow, 160, 120));

        let colour_snow = make_frame(160, 120, |_, _| {
            [lcg(&mut seed), lcg(&mut seed), lcg(&mut seed)]
        });
        assert!(!is_monochrome_ir_frame(&colour_snow, 160, 120));
    }

    #[test]
    fn rejects_black_and_white_tv_in_colour_room() {
        let frame = make_frame(160, 120, |x, y| {
            // Large B&W movie rectangle covering 50% of the view inside a warm living room wall.
            if (20..120).contains(&x) && (20..100).contains(&y) {
                let v = ((x * 2 + y) % 200) as u8;
                [v, v, v]
            } else {
                [140, 105, 78]
            }
        });
        assert!(!is_monochrome_ir_frame(&frame, 160, 120));
    }

    #[test]
    fn rejects_grey_wall_in_daylight() {
        // Low-contrast neutral grey wall with gentle daylight falloff.
        let flat_grey = make_frame(160, 120, |x, y| {
            let v = (128 + ((x as i32 - 80) / 10) + ((y as i32 - 60) / 12)).clamp(0, 255) as u8;
            [v, v, v]
        });
        assert!(!is_monochrome_ir_frame(&flat_grey, 160, 120));

        // Stronger shadow on a grey wall with subtle daylight colour temperature cast.
        let tinted_grey = make_frame(160, 120, |x, _| {
            let v = (60 + (x * 130) / 160) as u8;
            [v.saturating_add(7), v.saturating_add(3), v]
        });
        assert!(!is_monochrome_ir_frame(&tinted_grey, 160, 120));
    }

    #[test]
    fn rejects_colour_camera_in_very_dim_room() {
        let mut seed = 0xDEAD_BEEF_u32;
        let dim = make_frame(160, 120, |x, _| {
            let base = (4 + (x * 18) / 160) as u8;
            let nr = lcg(&mut seed) % 12;
            let ng = lcg(&mut seed) % 12;
            let nb = lcg(&mut seed) % 12;
            [
                base.saturating_add(nr),
                base.saturating_add(ng),
                base.saturating_add(nb),
            ]
        });
        assert!(!is_monochrome_ir_frame(&dim, 160, 120));
    }

    #[test]
    fn handles_degenerate_and_truncated_buffers_safely() {
        assert!(!is_monochrome_ir_frame(&[], 0, 0));
        assert!(!is_monochrome_ir_frame(&[128; 16], 4, 4));
        assert!(!is_monochrome_ir_frame(&[128; 100], 160, 120));
    }

    #[test]
    fn detector_rate_limits_and_holds_changes_for_ten_seconds() {
        let ir = ir_room_frame(160, 120);
        let colour = make_frame(160, 120, |_, _| [180, 90, 40]);
        let mut det = NightVisionDetector::default();

        assert!(!det.observe(0.0, &ir, 160, 120));
        // Inside hold window: still false.
        assert!(!det.observe(5.0, &ir, 160, 120));
        // Flicker back to colour resets pending transition.
        assert!(!det.observe(8.0, &colour, 160, 120));
        assert!(!det.observe(10.0, &ir, 160, 120));
        assert!(!det.observe(19.0, &ir, 160, 120));
        // Held for >= 10 s since t=10.0 and >= 1.5 s since t=19.0: flips on at t=20.5.
        assert!(det.observe(20.5, &ir, 160, 120));
        // Too soon after t=20.5 (< 1.5 s): rate-limited, does not resample or clear pending.
        assert!(det.observe(21.0, &colour, 160, 120));
        // Real drop back to colour also waits 10 s.
        assert!(det.observe(22.0, &colour, 160, 120));
        assert!(det.observe(31.0, &colour, 160, 120));
        assert!(!det.observe(32.5, &colour, 160, 120));
    }
}
