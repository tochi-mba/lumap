//! Writes the looks for the big days as pictures to look at: for each a still on a door, a
//! wide wall, a shelf and a mug, and a strip of moments. Temporary; goes with the last commit.
//! `cargo run --release -p lumap-sources --example big_days_sheet -- FOLDER`

#![allow(clippy::print_stdout, clippy::unwrap_used)]

use lumap_core::project::{GeneratorKind, LookTuning, SourceKind};
use lumap_sources::generator::GeneratorSource;
use lumap_sources::{AudioPulse, Frame, FrameSource};
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

const LOOKS: [(GeneratorKind, &str); 3] = [
    (GeneratorKind::WinterWindow, "winter-window"),
    (GeneratorKind::ChristmasTree, "christmas-tree"),
    (GeneratorKind::ChristmasFireside, "fireside"),
];
const SHAPES: [(&str, f64); 4] = [
    ("door", 0.444),
    ("wide", 16.0 / 9.0),
    ("shelf", 4.0),
    ("mug", 1.0),
];

fn save(f: &Frame, at: &Path) {
    image::save_buffer(at, &f.rgba, f.width, f.height, image::ColorType::Rgba8).unwrap();
}

/// Pictures side by side, each `k` times smaller.
fn strip(frames: &[Arc<Frame>], k: u32) -> Frame {
    let (w, h) = (frames[0].width / k, frames[0].height / k);
    let wide = (w + 6) * frames.len() as u32;
    Frame::from_fn(wide, h, |x, y| {
        let (i, x) = ((x / (w + 6)) as usize, x % (w + 6));
        if x >= w {
            return [70, 70, 70, 255];
        }
        let mut sum = [0_u32; 3];
        for dy in 0..k {
            for dx in 0..k {
                let p = frames[i].pixel(i64::from(x * k + dx), i64::from(y * k + dy));
                for (s, c) in sum.iter_mut().zip(p) {
                    *s += u32::from(c);
                }
            }
        }
        let [r, g, b] = sum.map(|s| (s / (k * k)) as u8);
        [r, g, b, 255]
    })
}

/// `big_days_sheet time LOOK FRAMES`: only draws, 960 by 540, so that the processor time of the
/// whole program at two numbers of frames gives that of one, however busy the computer is.
/// `fire` is the plain look they are compared with.
fn only_draw(look: &str, frames: u32) {
    let kind = LOOKS
        .iter()
        .find(|(_, name)| *name == look)
        .map_or(GeneratorKind::Fire, |(kind, _)| *kind);
    let mut g = GeneratorSource::new(kind, 1.0, [1.0; 4]);
    g.set_shown_aspect(Some(16.0 / 9.0));
    let start = Instant::now();
    for i in 0..frames {
        g.frame(20.0 + f64::from(i) / 60.0).unwrap();
    }
    println!("{look} {:?} {frames} in {:?}", g.size(), start.elapsed());
}

fn main() {
    let words: Vec<String> = std::env::args().collect();
    if words[1] == "time" {
        only_draw(&words[2], words[3].parse().unwrap());
        return;
    }
    let to = words[1].clone();
    let to = Path::new(&to);
    std::fs::create_dir_all(to).unwrap();
    for (kind, name) in LOOKS {
        for (shape, aspect) in SHAPES {
            let mut g = GeneratorSource::new(kind, 1.0, [1.0; 4]).with_audio_reactive(true);
            g.set_shown_aspect(Some(aspect));
            let start = Instant::now();
            let still = g.frame(20.0).unwrap();
            let first = start.elapsed();
            save(&still, &to.join(format!("{name}-{shape}.png")));
            let mut each: Vec<_> = (0..60_u8)
                .map(|i| {
                    let start = Instant::now();
                    g.frame(20.5 + f64::from(i) / 60.0).unwrap();
                    start.elapsed()
                })
                .collect();
            each.sort();
            println!(
                "{name} {shape} {:?}: first {first:?}, a frame {:?}, slowest {:?}",
                g.size(),
                each[30],
                each[59]
            );
            // A beat, a quiet minute later, and the big moment from its first second.
            let mut moments = Vec::new();
            g.set_audio_pulse(AudioPulse {
                env: 0.8,
                bass: 0.7,
                beat_phase: 0.0,
                beat_hit: 1.0,
            });
            moments.push(g.frame(30.0).unwrap());
            g.set_audio_pulse(AudioPulse::QUIET);
            moments.push(g.frame(100.0).unwrap());
            let mut look = lumap_core::looks::defaults_for(kind);
            if let SourceKind::Generator { own, .. } = &mut look {
                *own = LookTuning { moment_token: 1 };
            }
            FrameSource::configure(&mut g, &look);
            g.frame(101.0).unwrap();
            for into in [1.0, 2.2, 3.2, 4.4, 6.0] {
                moments.push(g.frame(101.0 + into).unwrap());
            }
            save(
                &strip(&moments, 2),
                &to.join(format!("{name}-{shape}-moments.png")),
            );
        }
    }
}
