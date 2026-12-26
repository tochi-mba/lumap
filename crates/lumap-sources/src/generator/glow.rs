//! Shared quarter-size bright-pass glow pass for procedural looks.
//!
//! Only pixels whose brightest channel exceeds `threshold` contribute to the glow buffer.
//! The extracted bright pass is downsampled to quarter size, softened with a separable
//! 5-tap Gaussian kernel, and blended additively back into the full frame. Alpha and
//! zeroed tint channels are preserved, and pure `[0, 0, 0]` pixels stay black away from
//! bright parts (and everywhere when the frame has nothing above `threshold`).

use crate::Frame;

/// Default peak-channel threshold (`0..=1`) above which pixels feed the glow pass.
pub const DEFAULT_THRESHOLD: f32 = 0.55;

/// Default additive strength applied when blending the quarter-size glow back in.
pub const DEFAULT_STRENGTH: f32 = 0.35;

/// Separable 5-tap Gaussian kernel (`sum = 16`).
const KERNEL: [f32; 5] = [1.0 / 16.0, 4.0 / 16.0, 6.0 / 16.0, 4.0 / 16.0, 1.0 / 16.0];

/// Applies a soft quarter-size bloom glow to `frame` in place.
///
/// Leaves alpha unchanged, keeps zeroed colour channels at zero, and leaves `[0, 0, 0]`
/// pixels untouched whenever there is no bright contribution above `threshold` nearby.
pub fn apply(frame: &mut Frame, threshold: f32, strength: f32) {
    apply_inner(frame, threshold, strength, false);
}

/// Same as [`apply`], but leaves the outermost 1-pixel ring untouched so vignetted
/// projection looks keep a true-black border.
pub(super) fn apply_inside_border(frame: &mut Frame, threshold: f32, strength: f32) {
    apply_inner(frame, threshold, strength, true);
}

fn apply_inner(frame: &mut Frame, threshold: f32, strength: f32, keep_border: bool) {
    if !threshold.is_finite()
        || !strength.is_finite()
        || strength <= 0.0
        || frame.width < 4
        || frame.height < 4
        || !frame.is_consistent()
    {
        return;
    }
    let threshold = threshold.clamp(0.0, 0.999);
    let inv_span = 1.0 / (1.0 - threshold);
    let w = frame.width as usize;
    let h = frame.height as usize;
    let gw = (w / 4).max(1);
    let gh = (h / 4).max(1);

    let Some(mut bright) = downsample_bright(frame, gw, gh, threshold, inv_span) else {
        return;
    };

    blur_grid(&mut bright, gw, gh);

    // Bilinear upsample and additive blend back into the full frame.
    let gain = strength * 255.0;
    let sample_at = |ix: isize, iy: isize| -> [f32; 3] {
        if ix < 0 || iy < 0 || (ix as usize) >= gw || (iy as usize) >= gh {
            [0.0; 3]
        } else {
            bright[iy as usize * gw + ix as usize]
        }
    };
    let y_start = usize::from(keep_border);
    let y_end = h.saturating_sub(usize::from(keep_border));
    let x_start = usize::from(keep_border);
    let x_end = w.saturating_sub(usize::from(keep_border));

    for y in y_start..y_end {
        let fy = (y as f32 + 0.5) * (gh as f32 / h as f32) - 0.5;
        let y0 = fy.floor() as isize;
        let ty = fy - y0 as f32;
        let row = y * w * 4;
        for x in x_start..x_end {
            let fx = (x as f32 + 0.5) * (gw as f32 / w as f32) - 0.5;
            let x0 = fx.floor() as isize;
            let tx = fx - x0 as f32;

            let c00 = sample_at(x0, y0);
            let c10 = sample_at(x0 + 1, y0);
            let c01 = sample_at(x0, y0 + 1);
            let c11 = sample_at(x0 + 1, y0 + 1);

            let i = row + x * 4;
            for ch in 0..3 {
                let top = c00[ch] * (1.0 - tx) + c10[ch] * tx;
                let bot = c01[ch] * (1.0 - tx) + c11[ch] * tx;
                let add = (top * (1.0 - ty) + bot * ty) * gain;
                if add >= 0.5 {
                    let base = f32::from(frame.rgba[i + ch]);
                    // Screen-style headroom keeps bright areas from clipping to pure white while
                    // still lifting dark halos around them.
                    let next = (base + add * (1.0 - base / 255.0)).round().min(255.0);
                    frame.rgba[i + ch] = next as u8;
                }
            }
        }
    }
}

fn blur_grid(bright: &mut [[f32; 3]], gw: usize, gh: usize) {
    // Horizontal pass, treating out-of-bounds taps as black so edges never lift upward.
    let mut temp = vec![[0.0_f32; 3]; gw * gh];
    for gy in 0..gh {
        let row = gy * gw;
        for gx in 0..gw {
            let mut acc = [0.0_f32; 3];
            for (k, &weight) in KERNEL.iter().enumerate() {
                let sx = gx as isize + k as isize - 2;
                if sx >= 0 && (sx as usize) < gw {
                    let c = bright[row + sx as usize];
                    acc[0] += c[0] * weight;
                    acc[1] += c[1] * weight;
                    acc[2] += c[2] * weight;
                }
            }
            temp[row + gx] = acc;
        }
    }

    // Vertical pass.
    for gy in 0..gh {
        for gx in 0..gw {
            let mut acc = [0.0_f32; 3];
            for (k, &weight) in KERNEL.iter().enumerate() {
                let sy = gy as isize + k as isize - 2;
                if sy >= 0 && (sy as usize) < gh {
                    let c = temp[sy as usize * gw + gx];
                    acc[0] += c[0] * weight;
                    acc[1] += c[1] * weight;
                    acc[2] += c[2] * weight;
                }
            }
            bright[gy * gw + gx] = acc;
        }
    }
}

fn downsample_bright(
    frame: &Frame,
    gw: usize,
    gh: usize,
    threshold: f32,
    inv_span: f32,
) -> Option<Vec<[f32; 3]>> {
    let w = frame.width as usize;
    let h = frame.height as usize;
    let mut bright = vec![[0.0_f32; 3]; gw * gh];
    let mut any_lit = false;

    for gy in 0..gh {
        let y0 = gy * h / gh;
        let y1 = ((gy + 1) * h / gh).max(y0 + 1).min(h);
        for gx in 0..gw {
            let x0 = gx * w / gw;
            let x1 = ((gx + 1) * w / gw).max(x0 + 1).min(w);
            let mut sum = [0.0_f32; 3];
            let mut count = 0u32;
            for y in y0..y1 {
                let row = y * w * 4;
                for x in x0..x1 {
                    let i = row + x * 4;
                    let r = f32::from(frame.rgba[i]) / 255.0;
                    let g = f32::from(frame.rgba[i + 1]) / 255.0;
                    let b = f32::from(frame.rgba[i + 2]) / 255.0;
                    let peak = r.max(g).max(b);
                    if peak > threshold {
                        // Scale each channel equally so hue, channel ordering (e.g. fire's
                        // R >= G >= B) and zeroed tint channels are all preserved.
                        let scale = ((peak - threshold) * inv_span) / peak;
                        sum[0] += r * scale;
                        sum[1] += g * scale;
                        sum[2] += b * scale;
                        any_lit = true;
                    }
                    count += 1;
                }
            }
            if count > 0 {
                let inv = 1.0 / count as f32;
                bright[gy * gw + gx] = [sum[0] * inv, sum[1] * inv, sum[2] * inv];
            }
        }
    }

    any_lit.then_some(bright)
}
