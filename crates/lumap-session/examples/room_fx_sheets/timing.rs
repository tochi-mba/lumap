//! How long each shared part of the room effects takes on its own, at the size of a projector
//! twice as fine as the sheets': `--time`.
//!
//! Each part runs a fixed number of frames several times over. The best run is what the part
//! costs; the median beside it says how much a busy computer added.

use anyhow::{Context, Result};
use lumap_session::room::fields;
use lumap_session::room_stage::Stage;
use lumap_vision::room_fields::RoomFields;
use lumap_vision::room_fx::fx_kit::{light_edges_near, Afterglow, Bloom, Canvas, RoomEdges};
use lumap_vision::room_fx::nature::Drive;
use lumap_vision::room_fx::Fireflies;
use lumap_vision::{Gray, Rgba};
use std::time::Instant;

const SIZE: (u32, u32) = (960, 540);
/// Frames in a run, and runs of each part.
const FRAMES: u32 = 40;
const RUNS: usize = 12;
const DT: f32 = 1.0 / 30.0;
const GOLD: [f32; 4] = [1.0, 0.78, 0.25, 0.8];

/// Prints what a frame of `part` takes. `ready` is called before each frame, off the clock.
#[allow(clippy::print_stdout)]
fn time<S>(name: &str, state: &mut S, ready: impl Fn(&mut S), part: impl Fn(&mut S)) {
    let mut runs: Vec<f64> = (0..RUNS)
        .map(|_| {
            let mut spent = 0.0;
            for _ in 0..FRAMES {
                ready(state);
                let started = Instant::now();
                part(state);
                spent += started.elapsed().as_secs_f64();
            }
            spent * 1000.0 / f64::from(FRAMES)
        })
        .collect();
    runs.sort_by(f64::total_cmp);
    println!(
        "{name:<34} {:>6.2} ms best {:>6.2} ms median",
        runs[0],
        runs[RUNS / 2]
    );
}

fn dark() -> Rgba {
    Rgba::from_fn(SIZE.0, SIZE.1, |_, _| [0; 4])
}

/// `count` soft discs spread over a dark frame, premultiplied.
fn discs(count: u32) -> Rgba {
    let mut out = dark();
    for i in 0..count {
        let (cx, cy) = (i * 397 % SIZE.0, i * 211 % SIZE.1);
        for y in 0..11u32 {
            for x in 0..11u32 {
                let d = (x as f32 - 5.0).hypot(y as f32 - 5.0);
                let a = (1.0 - d / 5.5).max(0.0);
                let at = (i64::from(cx + x), i64::from(cy + y));
                out.shine(at.0, at.1, [a, 0.78 * a, 0.25 * a, a]);
            }
        }
    }
    out
}

/// Times every part.
pub fn run(stage: &Stage) {
    let room: RoomFields = fields::compute(stage.room(), SIZE);
    let nobody = Gray::new(SIZE.0, SIZE.1);
    let drive = Drive::quiet(&room, &nobody, 0.75);
    let full = Rgba::from_fn(SIZE.0, SIZE.1, |_, _| [90, 70, 22, 90]);
    for (name, lit) in [
        ("bloom, nearly empty", discs(3)),
        ("bloom, normal", discs(260)),
        ("bloom, whole frame lit", full),
    ] {
        let ready = |s: &mut (Bloom, Rgba)| s.1.data.copy_from_slice(&lit.data);
        let state = &mut (Bloom::default(), dark());
        time(name, state, ready, |s| s.0.finish(&mut s.1, 1.0));
    }

    let mut swarm = Fireflies::new(&room, 0x5eed_0004);
    for _ in 0..300 {
        swarm.step(&drive, DT);
    }
    let perched: Vec<[f32; 2]> = swarm
        .positions()
        .filter_map(|(p, sits)| sits.then_some(p))
        .collect();
    let edges = RoomEdges::new(&room);
    let mut warm = Afterglow::new(SIZE.0, SIZE.1);
    let light = |glow: &mut Afterglow, radius: f32, decay: f32| {
        for p in &perched {
            light_edges_near(glow, &edges, *p, GOLD, radius, decay);
        }
    };
    let nothing = |_: &mut Afterglow| {};
    let count = perched.len();
    time(
        &format!("edges, {count} perched, resting"),
        &mut warm,
        nothing,
        |g| {
            light(g, 14.0, 6.0);
        },
    );
    time(
        &format!("edges, {count} perched, blazing"),
        &mut warm,
        nothing,
        |g| {
            light(g, 34.0, 14.0);
        },
    );
    // So little fades that every frame is as warm as the first.
    time("afterglow fade", &mut warm, nothing, |g| g.fade(1e-6, 1.0));
    let ready = |s: &mut (Afterglow, Rgba)| s.1.data.fill(0);
    time("afterglow draw", &mut (warm, dark()), ready, |s| {
        s.0.draw(&mut s.1);
    });

    let gold = [GOLD[0], GOLD[1], GOLD[2], 1.0];
    time(
        "fireflies, step",
        &mut swarm,
        |_| {},
        |s| s.step(&drive, DT),
    );
    let state = &mut (swarm, Rgba::default());
    let step = |s: &mut (Fireflies, Rgba)| s.0.step(&drive, DT);
    time("fireflies, picture", state, step, |s| {
        s.0.render(&mut s.1, gold, &drive);
    });
    time(
        "fireflies, whole frame",
        state,
        |_| {},
        |s| {
            s.0.step(&drive, DT);
            s.0.render(&mut s.1, gold, &drive);
        },
    );
}

/// The largest difference of any colour between two pictures of the same size, 0 to 255, and
/// how many pixels differ by more than one.
pub fn difference(new: &image::RgbImage, old: &std::path::Path) -> Result<(u8, usize)> {
    let old = image::open(old)
        .with_context(|| format!("{} to compare with", old.display()))?
        .to_rgb8();
    anyhow::ensure!(old.dimensions() == new.dimensions(), "another size");
    let apart = |(a, b): (&image::Rgb<u8>, &image::Rgb<u8>)| {
        a.0.iter().zip(b.0).map(|(a, b)| a.abs_diff(b)).max()
    };
    let all: Vec<u8> = new.pixels().zip(old.pixels()).filter_map(apart).collect();
    let most = all.iter().copied().max().unwrap_or(0);
    Ok((most, all.iter().filter(|d| **d > 1).count()))
}
