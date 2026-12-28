//! Draws Steer the river in the drawn room to sheets of eight moments, with hands that draw
//! banks, and prints how long a frame took.
//!
//! ```text
//! cargo run --release -p lumap-session --features test-sandbox --example river_sheet -- \
//!     C:/some/folder [alone hand two three gold people blank noscan]
//! ```

use anyhow::{Context, Result};
use lumap_core::project::RoomEffect;
use lumap_session::room_stage::{Run, Scene, Stage, FPS};
use lumap_sources::Frame;
use lumap_vision::room_fields::{Field, Layers, RoomFields};
use lumap_vision::room_fx::{Drive, Lamp, Lamps, River};
use lumap_vision::{Gray, Rgba};
use std::path::PathBuf;
use std::time::Instant;

/// One stroke of a hand: whose, from when to when, and where it goes.
type Stroke = (u8, f64, f64, &'static [[f32; 2]]);

const COLOURS: [[f32; 3]; 3] = [[1.0, 0.25, 0.1], [0.2, 1.0, 0.35], [0.7, 0.35, 1.0]];
const ONE: &[Stroke] = &[
    (0, 5.0, 7.5, &[[0.16, 0.52], [0.36, 0.62], [0.6, 0.7]]),
    (0, 10.0, 12.0, &[[0.92, 0.66], [0.78, 0.8], [0.66, 0.84]]),
    (0, 16.0, 17.5, &[[0.3, 0.59], [0.45, 0.65]]),
];
const TWO: &[Stroke] = &[
    (0, 4.0, 6.5, &[[0.18, 0.5], [0.34, 0.6], [0.5, 0.64]]),
    (1, 5.0, 7.5, &[[0.82, 0.55], [0.66, 0.68], [0.51, 0.66]]),
    (0, 10.0, 11.5, &[[0.3, 0.8], [0.3, 0.92], [0.5, 0.92]]),
    (1, 10.0, 11.5, &[[0.72, 0.8], [0.72, 0.92], [0.5, 0.92]]),
];
const THREE: &[Stroke] = &[
    (0, 4.0, 6.0, &[[0.2, 0.45], [0.42, 0.55]]),
    (1, 5.0, 7.0, &[[0.68, 0.5], [0.46, 0.7]]),
    (2, 6.0, 8.0, &[[0.2, 0.72], [0.5, 0.88], [0.66, 0.84]]),
];

/// The hands that draw at `t` seconds.
fn hands(strokes: &[Stroke], t: f64) -> Lamps {
    let drawing = strokes.iter().filter(|s| (s.1..s.2).contains(&t));
    let lamp = |(who, from, to, path): &Stroke| {
        let along = ((t - from) / (to - from)) as f32 * (path.len() - 1) as f32;
        let i = (along as usize).min(path.len() - 2);
        let part = along - i as f32;
        let pos = std::array::from_fn(|k| path[i][k] + (path[i + 1][k] - path[i][k]) * part);
        Lamp {
            number: *who,
            pos,
            rgb: COLOURS[usize::from(*who)],
            trigger: 1.0,
            held: 1.0,
            shake: 0.0,
        }
    };
    drawing.map(lamp).collect()
}

/// Lays `shots` out two across, over black as on a dark wall.
fn sheet(shots: &[Frame]) -> image::RgbImage {
    let (w, h) = shots.first().map_or((1, 1), |f| (f.width, f.height));
    let down = (shots.len() as u32).div_ceil(2);
    let size = (2 * w + 6, down * (h + 6) - 6);
    let mut out = image::RgbImage::from_pixel(size.0, size.1, image::Rgb([60; 3]));
    for (i, shot) in (0u32..).zip(shots) {
        for (k, p) in (0u32..).zip(shot.rgba.chunks_exact(4)) {
            let lit = |c: u8| (u16::from(c) * u16::from(p[3]) / 255) as u8;
            let at = (i % 2 * (w + 6) + k % w, i / 2 * (h + 6) + k / w);
            out.put_pixel(at.0, at.1, image::Rgb([lit(p[0]), lit(p[1]), lit(p[2])]));
        }
    }
    out
}

/// The middle and the worst of `took`.
fn times(took: &mut [f64]) -> String {
    took.sort_by(f64::total_cmp);
    let at = |share: usize| took.get(took.len() * share / 100).copied().unwrap_or(0.0);
    format!("{:.1} ms a frame, 19 in 20 under {:.1}", at(50), at(95))
}

/// How long a frame takes at 960 by 540, with four hands drawing.
fn big() -> String {
    let (w, h) = (960, 540);
    let (blank, flat) = (Gray::new(w, h), Field::new(w, h));
    let fields = RoomFields::compute(&Layers {
        size: (w, h),
        edges: &blank,
        off_wall: &flat,
        steps: &blank,
        unreached: &blank,
        features: &[],
        photo: &Rgba::new(0, 0),
        blur: None,
        projector_per_px: 1.0,
        reach: None,
    });
    let mut river = River::new(&fields, 1);
    let mut drive = Drive::quiet(&fields, &blank, 1.0);
    let mut out = Rgba::new(w, h);
    let mut took = Vec::new();
    for i in 0..600 {
        let t = i as f32 / 30.0;
        drive.lamps = (0..4u8)
            .map(|number| Lamp {
                number,
                pos: [
                    480.0 + 400.0 * (t * 0.7 + f32::from(number)).cos(),
                    300.0 + 180.0 * (t + f32::from(number) * 1.7).sin(),
                ],
                rgb: [1.0, 0.5, 0.2],
                trigger: 1.0,
                held: 1.0,
                shake: 0.0,
            })
            .collect();
        let started = Instant::now();
        river.step(&drive, 1.0 / 30.0);
        river.render(&mut out, [0.12, 0.8, 1.0, 1.0], &drive);
        took.push(started.elapsed().as_secs_f64() * 1000.0);
    }
    times(&mut took)
}

#[allow(clippy::print_stdout)]
fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let folder = PathBuf::from(args.next().context("name a folder for the sheets")?);
    let asked: Vec<String> = args.collect();
    std::fs::create_dir_all(&folder)?;
    let stage = Stage::new();
    let early: [f64; 8] = [2.0, 5.0, 7.0, 9.0, 12.0, 15.0, 18.0, 24.0];
    let long: [f64; 8] = [3.0, 6.0, 12.0, 20.0, 35.0, 55.0, 75.0, 100.0];
    let gold: [f64; 8] = [12.0, 14.0, 15.3, 16.0, 17.0, 18.5, 20.0, 23.0];
    let films: [(&str, Scene, &[Stroke], [f64; 8]); 8] = [
        ("alone", Scene::Silent, &[], long),
        ("hand", Scene::Silent, ONE, early),
        ("two", Scene::Silent, TWO, early),
        ("three", Scene::Beat, THREE, early),
        ("gold", Scene::Beat, ONE, gold),
        ("people", Scene::People, &[], early),
        ("blank", Scene::BlankWall, &[], long),
        ("noscan", Scene::Silent, ONE, early),
    ];
    for (name, scene, strokes, moments) in films {
        if !asked.is_empty() && !asked.iter().any(|a| a == name) {
            continue;
        }
        let mut run = Run::new(&stage, RoomEffect::River, scene, None);
        if name == "noscan" {
            run = run.without_scan();
        }
        let (mut shots, mut took) = (Vec::new(), Vec::new());
        let last = (moments[7] * f64::from(FPS)) as u32;
        for i in 0..=last {
            let started = Instant::now();
            let frame = run.next_with(|signals, t| {
                signals.lamps = hands(strokes, t);
                // The big moment is called once, at 15 seconds.
                signals.called = name == "gold" && (t - 15.0).abs() < 0.01;
            });
            if i > 0 {
                took.push(started.elapsed().as_secs_f64() * 1000.0);
            }
            if moments.iter().any(|m| (m * f64::from(FPS)) as u32 == i) {
                shots.push(frame);
            }
        }
        sheet(&shots).save(folder.join(format!("river-{name}.png")))?;
        println!("river-{name}.png: {}", times(&mut took));
    }
    println!("960 by 540, four hands drawing: {}", big());
    Ok(())
}
