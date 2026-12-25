//! The light of one of the scan's patterns. A pattern changes along one axis only, so its light
//! is a line, and the light that lands on a camera pixel is the mean of a stretch of that line:
//! that is what makes a full-size photo quick to draw.

#![allow(clippy::trivially_copy_pass_by_ref)]
use super::photo::spot;
use crate::graycode::{Axis, GrayCode, PatternFrame};

/// The light along the axis a pattern changes on.
#[derive(Debug)]
pub(super) struct Beam {
    /// 0 when it changes across the picture, 1 when down it.
    axis: usize,
    /// The light added up from the start of the line, with the projector's least and most blur.
    sums: [Vec<f64>; 2],
}

impl Beam {
    /// The light of `frame` from a projector of `size` pixels whose black still gives `black` of
    /// its white.
    pub fn new(size: (u32, u32), frame: &PatternFrame, black: f64, blurs: [f64; 2]) -> Self {
        let down = matches!(frame, PatternFrame::Bit { axis: Axis::Y, .. });
        // One row or one column of the pattern is all of it.
        let line = if down {
            GrayCode::new(1, size.1).render(frame)
        } else {
            GrayCode::new(size.0, 1).render(frame)
        };
        let sent: Vec<f64> = line
            .data
            .iter()
            .map(|&v| {
                let v = f64::from(v) / 255.0;
                black + (1.0 - black) * v * v
            })
            .collect();
        Self {
            axis: usize::from(down),
            sums: blurs.map(|sigma| added_up(&sent, &spot(sigma))),
        }
    }

    /// The mean light over `wide` pixels about `at` of the projector's picture, for a blur that
    /// is `soft` of the way from its least to its most there.
    pub fn over(&self, at: [f32; 2], wide: [f32; 2], soft: f32) -> f32 {
        let (at, wide) = (f64::from(at[self.axis]), f64::from(wide[self.axis]));
        let end = (self.sums[0].len() - 1) as f64;
        let lo = (at - wide / 2.0).clamp(0.0, end - 0.1);
        let hi = (at + wide / 2.0).clamp(lo + 0.1, end);
        let [a, b] = [0, 1].map(|k| sum_to(&self.sums[k], hi) - sum_to(&self.sums[k], lo));
        ((a + (b - a) * f64::from(soft)) / (hi - lo)) as f32
    }
}

fn sum_to(sums: &[f64], p: f64) -> f64 {
    let i = (p as usize).min(sums.len() - 2);
    sums[i] + (sums[i + 1] - sums[i]) * (p - i as f64)
}

/// `line` blurred by `weights` (its ends go on beyond it), added up from its start.
fn added_up(line: &[f64], weights: &[f32]) -> Vec<f64> {
    let half = weights.len() / 2;
    let mut sum = 0.0;
    let mut out = vec![0.0];
    for x in 0..line.len() {
        sum += weights
            .iter()
            .enumerate()
            .map(|(k, g)| f64::from(*g) * line[(x + k).saturating_sub(half).min(line.len() - 1)])
            .sum::<f64>();
        out.push(sum);
    }
    out
}
