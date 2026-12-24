//! The unevenness of paint: soft patches a hand wide and smaller ones a finger wide, a little
//! lighter or darker than the rest. It belongs to the wall, so it is the same in every photo of
//! a scan, which is what tells it from the camera's noise.

use super::room::{Face, Rng};
use crate::testroom::dot;

/// The size of a patch in metres, and how much it counts.
const PATCHES: [(f64, f64); 2] = [(0.05, 0.6), (0.012, 0.4)];
/// What makes the spread of the two added up 1: one of them alone spreads by 0.429 (even
/// numbers from -1 to 1, softly joined both ways).
const EVEN_OUT: f64 = 1.0 / (0.429 * 0.721_1);
/// How much longer than wide the patches on a thing are: a door is brushed, a wall is rolled.
const BRUSHED: f64 = 4.0;

/// What the paint of `face`, number `number` in its room, is multiplied by at the place `on`
/// (shares of its width and height). `strength` is the spread, as a share of the paint.
pub(super) fn at(face: &Face, number: usize, on: [f32; 2], strength: f64, seed: u64) -> f32 {
    if strength <= 0.0 {
        return 1.0;
    }
    let long = if face.thing == 0 { 1.0 } else { BRUSHED };
    let x = f64::from(on[0]) * dot(face.across, face.across).sqrt();
    let y = f64::from(on[1]) * dot(face.up, face.up).sqrt() / long;
    let sum: f64 = PATCHES
        .iter()
        .zip(0u64..)
        .map(|(&(size, part), layer)| {
            let seed = seed ^ (number as u64 * 2 + layer).wrapping_mul(0x9fb2_1c65_1e98_df25);
            part * soft(x / size, y / size, seed)
        })
        .sum();
    (1.0 + strength * EVEN_OUT * sum).max(0.0) as f32
}

/// A number from -1 to 1 at every whole place, softly joined between them.
fn soft(x: f64, y: f64, seed: u64) -> f64 {
    let (left, low) = (x.floor(), y.floor());
    let ease = |t: f64| t * t * (3.0 - 2.0 * t);
    let (tx, ty) = (ease(x - left), ease(y - low));
    let corner = |i: i64, j: i64| {
        let (i, j) = ((left as i64 + i) as u64, (low as i64 + j) as u64);
        let place = i.wrapping_mul(0xd6e8_feb8_6659_fd93) ^ j.wrapping_mul(0xa076_1d64_78bd_642f);
        Rng::new(seed ^ place).between(-1.0, 1.0)
    };
    let row = |j: i64| corner(0, j) * (1.0 - tx) + corner(1, j) * tx;
    row(0) * (1.0 - ty) + row(1) * ty
}
