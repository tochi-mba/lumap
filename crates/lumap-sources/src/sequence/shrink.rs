//! Shrinking a frame by averaging, so fine lines turn an even grey instead of a jagged pattern.

use crate::Frame;

/// The pixels of a line of `from` that make up one pixel of a line of `to`, and how much each
/// counts: a tent as wide as two of the new pixels, the shape photos are shrunk with too.
struct Share {
    first: usize,
    weights: Vec<f32>,
}

fn shares(from: u32, to: u32) -> Vec<Share> {
    let step = f64::from(from) / f64::from(to);
    (0..to)
        .map(|i| {
            let centre = (f64::from(i) + 0.5) * step;
            let first = (centre - step).floor().max(0.0) as usize;
            let last = ((centre + step).ceil() as usize).min(from as usize);
            let mut weights: Vec<f32> = (first..last)
                .map(|x| (1.0 - (x as f64 + 0.5 - centre).abs() / step).max(0.0) as f32)
                .collect();
            let sum: f32 = weights.iter().sum();
            for w in &mut weights {
                *w /= sum;
            }
            Share { first, weights }
        })
        .collect()
}

/// `frame` shrunk to `w` by `h` (both at most its own size and not zero). A clear pixel's
/// hidden colour never bleeds into the edge beside it: each pixel's colour counts as much as
/// it is solid.
pub(crate) fn shrink(frame: &Frame, w: u32, h: u32) -> Frame {
    let (across, down) = (shares(frame.width, w), shares(frame.height, h));
    let row_len = w as usize * 4;
    let mut row = vec![0f32; row_len];
    let mut sums = vec![0f32; row_len];
    let mut rgba = Vec::with_capacity(row_len * h as usize);
    // Neighbouring new rows share old ones: keep the few already shrunk across.
    let mut kept: std::collections::VecDeque<(usize, Vec<f32>)> = std::collections::VecDeque::new();
    let bytes = frame.width as usize * 4;
    for share in &down {
        while kept.front().is_some_and(|(y, _)| *y < share.first) {
            kept.pop_front();
        }
        sums.fill(0.0);
        for (i, weight) in share.weights.iter().enumerate() {
            let y = share.first + i;
            let at = kept
                .iter()
                .position(|(have, _)| *have == y)
                .unwrap_or_else(|| {
                    shrink_row(&frame.rgba[y * bytes..][..bytes], &across, &mut row);
                    kept.push_back((y, row.clone()));
                    kept.len() - 1
                });
            for (sum, v) in sums.iter_mut().zip(&kept[at].1) {
                *sum += v * weight;
            }
        }
        for px in sums.chunks_exact(4) {
            let alpha = px[3];
            let colour = |v: f32| {
                if alpha > 0.0 {
                    (v / alpha * 255.0 + 0.5).clamp(0.0, 255.0) as u8
                } else {
                    0
                }
            };
            rgba.extend([colour(px[0]), colour(px[1]), colour(px[2])]);
            rgba.push((alpha + 0.5).clamp(0.0, 255.0) as u8);
        }
    }
    Frame {
        width: w,
        height: h,
        rgba,
    }
}

/// One row shrunk across; colours come out multiplied by how solid they are (0 to 1).
fn shrink_row(from: &[u8], across: &[Share], to: &mut [f32]) {
    for (share, out) in across.iter().zip(to.chunks_exact_mut(4)) {
        let mut sum = [0f32; 4];
        for (weight, px) in share
            .weights
            .iter()
            .zip(from[share.first * 4..].chunks_exact(4))
        {
            let alpha = f32::from(px[3]) * weight;
            for c in 0..3 {
                sum[c] += f32::from(px[c]) / 255.0 * alpha;
            }
            sum[3] += alpha;
        }
        out.copy_from_slice(&sum);
    }
}
