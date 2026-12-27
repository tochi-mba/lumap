//! The straight line in which two flat faces meet. The planes give it far more exactly than any
//! reading near it does: the readings beside a crease fit both planes about as well.
use super::border::ON;
use super::moments::doubt_at;
use super::readings::{Readings, NONE};
use lumap_core::geom::{Mat3, Vec2};
use std::collections::BTreeMap;

/// The border of two faces lies on their planes' line when it is this near, in camera pixels.
const NEAR: f64 = 3.0;
/// The least border pixels on the line, for it to be more than two edges that cut each other.
const LEAST: usize = 12;
/// How far from the line it is asked which face is on which side, in camera pixels.
const REACH: f64 = 6.0;

/// A plane as it was fitted, and how unsure it is.
pub(super) type Fitted = ([f64; 3], Option<Mat3>);

/// Where two planes meet, as far as both faces reach it.
#[derive(Debug, Clone, Copy)]
pub(super) struct Line {
    pub pieces: [u32; 2],
    /// Places on it, in [`super::readings::Eyes::spot`] numbers.
    pub ends: [Vec2; 2],
    /// How far off it may be, in camera pixels: one spread.
    pub off: f64,
}

/// The lines along which the faces of `filled` meet.
pub(super) fn lines(readings: &Readings, planes: &[Fitted], filled: &[u32]) -> Vec<Line> {
    let w = readings.width;
    let mut borders: BTreeMap<[u32; 2], Vec<Vec2>> = BTreeMap::new();
    for (i, &a) in filled.iter().enumerate().filter(|(_, l)| **l != NONE) {
        let (x, y) = ((i % w) as f64, (i / w) as f64);
        for (j, at) in [
            (
                (i % w + 1 < w).then_some(i + 1),
                Vec2::new(x + 1.0, y + 0.5),
            ),
            (Some(i + w), Vec2::new(x + 0.5, y + 1.0)),
        ] {
            let b = j.and_then(|j| filled.get(j)).copied().unwrap_or(NONE);
            if b != NONE && a != b {
                borders
                    .entry([a.min(b), a.max(b)])
                    .or_default()
                    .push(readings.eyes.spot(at));
            }
        }
    }
    borders
        .into_iter()
        .filter_map(|(pieces, border)| line(readings, planes, pieces, &border))
        .collect()
}

fn line(readings: &Readings, planes: &[Fitted], pieces: [u32; 2], border: &[Vec2]) -> Option<Line> {
    let [a, b] = pieces.map(|l| &planes[l as usize]);
    let apart: [f64; 3] = std::array::from_fn(|i| a.0[i] - b.0[i]);
    let steep = apart[0].hypot(apart[1]);
    if steep < 1e-12 {
        return None;
    }
    let across = Vec2::new(apart[0], apart[1]) * (1.0 / steep);
    let away = apart[2] / steep;
    let unit = readings.eyes.unit();
    let near: Vec<Vec2> = border
        .iter()
        .copied()
        .filter(|p| (p.dot(across) + away).abs() * unit <= NEAR)
        .collect();
    if near.len() < LEAST.max(2 * readings.cell) || near.len() * 4 < border.len() {
        return None;
    }
    let along = Vec2::new(-across.y, across.x);
    let mut reach: Vec<f64> = near.iter().map(|p| p.dot(along)).collect();
    reach.sort_by(f64::total_cmp);
    // A pixel or two of some other border may lie on it too.
    let cut = reach.len() / 50;
    let ends = [reach[cut], reach[reach.len() - 1 - cut]].map(|t| along * t - across * away);
    let middle = ends[0].lerp(ends[1], 0.5);
    let doubt = |p: &Fitted| p.1.as_ref().map_or(f64::INFINITY, |d| doubt_at(d, middle));
    let off = doubt(a).hypot(doubt(b)) / steep * unit;
    (off <= NEAR && ends[0].distance(ends[1]) * unit >= LEAST as f64).then_some(Line {
        pieces,
        ends,
        off,
    })
}

/// Gives every pixel beside `line` to the face on its side: those that were read when they fit
/// it, and those that were not in any case.
pub(super) fn straighten(
    readings: &Readings,
    planes: &[Fitted],
    line: &Line,
    read: &mut [u32],
    filled: &mut [u32],
) {
    let (w, h) = (readings.width, readings.height);
    let unit = readings.eyes.unit();
    let run = line.ends[1] - line.ends[0];
    let length = run.length();
    if length < 1e-12 {
        return;
    }
    let across = Vec2::new(run.y, -run.x) * (1.0 / length);
    let steps = (length * unit * 1.5).ceil() as usize;
    let sideways = (REACH * 1.5) as i32;
    let mut beside: Vec<(usize, f64)> = Vec::new();
    for s in 0..=steps {
        let on = line.ends[0] + run * (s as f64 / steps.max(1) as f64);
        for o in -sideways..=sideways {
            let p = readings
                .eyes
                .photo(on + across * (f64::from(o) / 1.5 / unit));
            if p.x >= 0.0 && p.y >= 0.0 && p.x < w as f64 && p.y < h as f64 {
                let i = p.y as usize * w + p.x as usize;
                let middle = Vec2::new((i % w) as f64 + 0.5, (i / w) as f64 + 0.5);
                let off = (readings.eyes.spot(middle) - line.ends[0]).dot(across) * unit;
                beside.push((i, off));
            }
        }
    }
    beside.sort_by_key(|b| b.0);
    beside.dedup_by_key(|b| b.0);
    let [a, b] = line.pieces;
    // Which face is on which side: what most of the pixels say, those further out louder.
    let mut votes = 0.0;
    for &(i, off) in &beside {
        if filled[i] == a {
            votes += off;
        } else if filled[i] == b {
            votes -= off;
        }
    }
    if votes.abs() < 1e-6 {
        return;
    }
    for (i, off) in beside {
        if off.abs() > NEAR + 1.0 || (filled[i] != a && filled[i] != b) {
            continue;
        }
        let side = if (off > 0.0) == (votes > 0.0) { a } else { b };
        if read[i] == NONE {
            filled[i] = side;
        } else if readings
            .get(i)
            .is_some_and(|r| readings.off(r, planes[side as usize].0) <= ON)
        {
            read[i] = side;
            filled[i] = side;
        }
    }
}
