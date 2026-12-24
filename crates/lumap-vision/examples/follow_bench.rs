//! What following hands costs beside finding them anew in every picture, and how far away a hand
//! is still found. The drawn hand on a plain wall, one thread as in the app.
//!
//! `follow_bench MODELS_FOLDER HAND.raw`, where `HAND.raw` is `drawn-hand.png` as two
//! little-endian `u32` (width, height) and then RGB bytes.
#![allow(clippy::pedantic, clippy::print_stdout, clippy::unwrap_used)]

use lumap_vision::hand_track::Follower;
use lumap_vision::hands::HandTracker;
use lumap_vision::Rgba;
use std::path::Path;
use std::time::Instant;

/// Wrist to middle fingertip in the drawing, and its middle, in pixels.
const TALL: f64 = 205.0;
const MIDDLE: (f64, f64) = (305.0, 190.0);

/// The drawn hand, as wide and tall as the picture it came in.
struct Drawing {
    w: usize,
    px: Vec<u8>,
}

/// A 1280 by 720 picture with a hand `tall` pixels high at each of `places`.
fn room(hand: &Drawing, tall: f64, places: &[(f64, f64)]) -> Rgba {
    let size = TALL / tall;
    let fine = size.ceil().max(1.0) as i32;
    Rgba::from_fn(1280, 720, |x, y| {
        let mut sum = [0.0; 3];
        for j in 0..fine {
            for i in 0..fine {
                let part = |k: i32| (f64::from(k) + 0.5) / f64::from(fine);
                let mut colour = [120.0, 120.0, 114.0];
                for at in places {
                    let hx = MIDDLE.0 + (f64::from(x) + part(i) - at.0) * size;
                    let hy = MIDDLE.1 + (f64::from(y) + part(j) - at.1) * size;
                    if hx < 195.0 || hy < 65.0 || hx >= 405.0 || hy >= 320.0 {
                        continue;
                    }
                    let k = (hy as usize * hand.w + hx as usize) * 3;
                    let p = &hand.px[k..k + 3];
                    if i32::from(p[0]) - i32::from(p[2]) > 20 {
                        colour = [0, 1, 2].map(|c| f64::from(p[c]));
                    }
                }
                (0..3).for_each(|c| sum[c] += colour[c]);
            }
        }
        let [r, g, b] = sum.map(|v| (v / f64::from(fine * fine)) as u8);
        [r, g, b, 255]
    })
}

fn time(name: &str, mut one: impl FnMut() -> usize) {
    one();
    let mut hands = 0;
    let mut took: Vec<f64> = (0..15)
        .map(|_| {
            let start = Instant::now();
            hands = one();
            start.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    took.sort_by(f64::total_cmp);
    println!(
        "{name:36} {hands} hands  least {:6.1} ms  middle {:6.1} ms  most {:6.1} ms",
        took[0], took[7], took[14]
    );
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let raw = std::fs::read(&args[2]).unwrap();
    let hand = Drawing {
        w: u32::from_le_bytes(raw[..4].try_into().unwrap()) as usize,
        px: raw[8..].to_vec(),
    };
    let mut tracker = HandTracker::load(Path::new(&args[1])).unwrap();
    let two = [(400.0, 360.0), (880.0, 340.0)];
    for count in 0..=2 {
        let picture = room(&hand, 180.0, &two[..count]);
        time(&format!("{count} in view, found anew"), || {
            tracker.track(&picture).len()
        });
        let (mut follower, mut t) = (Follower::new(), 0.0);
        time(&format!("{count} in view, followed"), || {
            t += 0.05;
            tracker
                .follow(&mut follower, &picture, &picture, &[], t)
                .len()
        });
    }
    println!("pictures until a hand is found, of 12 (- never)");
    for tall in [180.0, 120.0, 90.0, 75.0, 60.0, 50.0, 40.0, 30.0] {
        let found: Vec<String> = [(640.0, 360.0), (211.0, 303.0), (1073.0, 502.0)]
            .iter()
            .map(|at| {
                let picture = room(&hand, tall, &[*at]);
                let anew = if tracker.track(&picture).is_empty() {
                    "-"
                } else {
                    "1"
                };
                let mut follower = Follower::new();
                let followed = (1..=12i32).find(|k| {
                    let t = f64::from(*k) * 0.05;
                    !tracker
                        .follow(&mut follower, &picture, &picture, &[], t)
                        .is_empty()
                });
                let followed = followed.map_or("-".to_string(), |k| k.to_string());
                format!("anew {anew} followed {followed}")
            })
            .collect();
        println!("{tall:5} px: {}", found.join("   "));
    }
}
