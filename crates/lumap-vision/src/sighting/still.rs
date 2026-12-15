//! The room as the camera stood in it when it was checked, kept small, to tell later whether it
//! still stands there.

use super::{averages, Judge, SPOTS};

/// A spot that changed by more than this many levels during the check is lit by the projector,
/// a television or somebody walking by: it says nothing about where the camera stands.
const STILL: f32 = 6.0;
/// Fewer still spots than this cannot tell.
const LEAST: usize = 48;
/// The still spots must differ by this many levels among themselves, then and now.
const SHAPE: f64 = 2.0;
/// How alike the still spots must be.
const ALIKE: f64 = 0.6;

/// A small picture of what stood still in the camera's view during a check.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Still {
    /// The averages of the picture, row by row; `None` where something changed.
    pub spots: Vec<Option<u8>>,
}

impl Judge {
    /// What stood still in the pictures judged so far.
    pub fn still(&self) -> Still {
        let n = self.looks.len().max(1) as f32;
        let spots = (0..SPOTS)
            .map(|s| {
                let values = self.looks.iter().map(|l| l.spots[s]);
                let (mut low, mut high, mut sum) = (f32::INFINITY, f32::NEG_INFINITY, 0.0);
                for v in values {
                    low = low.min(v);
                    high = high.max(v);
                    sum += v;
                }
                (high - low < STILL).then(|| (sum / n).round().clamp(0.0, 255.0) as u8)
            })
            .collect();
        Still { spots }
    }
}

impl Still {
    /// Whether a picture (`width * height * 4` bytes of RGBA) is of the same view, or `None`
    /// when too little stood still or the room is too dark to tell.
    pub fn matches(&self, (width, height): (u32, u32), rgba: &[u8]) -> Option<bool> {
        let (w, h) = (width as usize, height as usize);
        if self.spots.len() != SPOTS || w < 32 || h < 18 || rgba.len() < w * h * 4 {
            return None;
        }
        let now = averages(w, h, rgba);
        let pairs: Vec<(f64, f64)> = self
            .spots
            .iter()
            .zip(&now)
            .filter_map(|(then, now)| then.map(|t| (f64::from(t), f64::from(*now))))
            .collect();
        if pairs.len() < LEAST {
            return None;
        }
        let n = pairs.len() as f64;
        let mean = pairs
            .iter()
            .fold((0.0, 0.0), |m, p| (m.0 + p.0 / n, m.1 + p.1 / n));
        let (mut then, mut today, mut both) = (0.0, 0.0, 0.0);
        for (a, b) in pairs {
            let (a, b) = (a - mean.0, b - mean.1);
            then += a * a;
            today += b * b;
            both += a * b;
        }
        if (then / n).sqrt() < SHAPE || (today / n).sqrt() < SHAPE {
            return None;
        }
        Some(both / (then * today).sqrt() >= ALIKE)
    }
}
