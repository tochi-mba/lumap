//! For the example `sing_sheet`: pictures of the look to judge by eye, and what they cost.

use super::{Now, Sing};
use crate::room_note::{Ear, Note, Told};
use crate::{AudioPulse, Frame};
use std::time::Instant;

fn sing(look: &mut Sing, t: f64, key: i32) -> Frame {
    let told = Told {
        ear: Ear::Open,
        note: Some(Note {
            key,
            hz: 0.0,
            loud: 0.5,
        }),
        ..Told::default()
    };
    let now = Now {
        t,
        speed: 1.0,
        told: &told,
        pulse: AudioPulse::QUIET,
        bands: None,
    };
    look.frame(&now, [1.0; 4])
}

/// Frames side by side.
fn row(frames: &[Frame]) -> (u32, u32, Vec<u8>) {
    let h = frames[0].height;
    let mut out = Vec::new();
    for y in 0..h as usize {
        for f in frames {
            let w = f.width as usize * 4;
            out.extend_from_slice(&f.rgba[y * w..(y + 1) * w]);
            out.extend_from_slice(&[24, 24, 24, 255].repeat(6));
        }
    }
    let w = frames.iter().map(|f| f.width + 6).sum();
    (w, h, out)
}

/// Named pictures: name, width, height, RGBA.
#[must_use]
pub fn sheets() -> Vec<(String, u32, u32, Vec<u8>)> {
    let mut out = Vec::new();
    for (name, size, round) in [
        ("door", (486, 1068), false),
        ("table", (720, 720), true),
        ("poster", (606, 856), false),
    ] {
        let frames: Vec<Frame> = [40, 49, 57, 65, 74, 87]
            .into_iter()
            .map(|key| {
                let mut look = Sing::new(size, round);
                for i in 0..200 {
                    sing(&mut look, f64::from(i) / 60.0, key);
                }
                sing(&mut look, 3.5, key)
            })
            .collect();
        for (part, three) in frames.chunks(3).enumerate() {
            let (w, h, rgba) = row(three);
            out.push((format!("{name}-{}", part + 1), w, h, rgba));
        }
    }
    let mut look = Sing::new((486, 1068), false);
    for i in 0..240 {
        sing(&mut look, f64::from(i) / 60.0, 53);
    }
    let mut way = Vec::new();
    for i in 0..=90 {
        let f = sing(&mut look, 4.0 + f64::from(i) / 60.0, 65);
        if [3, 10, 18, 28, 45, 90].contains(&i) {
            way.push(f);
        }
    }
    let (w, h, rgba) = row(&way);
    out.push(("change".into(), w, h, rgba));
    out
}

/// What a frame costs at 960 by 540, resting, in the first frame of a new note and in flight.
#[must_use]
pub fn costs() -> Vec<String> {
    let mut look = Sing::new((960, 540), false);
    let (mut took, mut lit) = (Vec::new(), Vec::new());
    for i in 0..360 {
        let key = 50 + i / 60 * 5;
        let start = Instant::now();
        let f = sing(&mut look, f64::from(i) / 60.0, key);
        took.push((i % 60, start.elapsed().as_secs_f64() * 1000.0));
        let sum: f64 = f.rgba.chunks_exact(4).map(|p| f64::from(p[1])).sum();
        lit.push(sum / f64::from(f.width * f.height));
    }
    let of = |name: &str, range: std::ops::Range<i32>| {
        let ms: Vec<f64> = took
            .iter()
            .skip(60)
            .filter(|(i, _)| range.contains(i))
            .map(|(_, ms)| *ms)
            .collect();
        let mean = ms.iter().sum::<f64>() / ms.len() as f64;
        let most = ms.iter().copied().fold(0.0, f64::max);
        format!("{name}: {mean:.2} ms a frame, at most {most:.2}")
    };
    let light: Vec<String> = lit[60..]
        .iter()
        .step_by(6)
        .map(|l| format!("{l:.1}"))
        .collect();
    vec![
        format!("light, ten times a second: {}", light.join(" ")),
        of("new note", 0..3),
        of("in flight", 3..40),
        of("resting", 55..60),
    ]
}
