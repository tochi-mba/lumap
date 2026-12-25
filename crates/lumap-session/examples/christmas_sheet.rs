//! Draws *Christmas room* in the drawn room of the tests, to look at it: each mood, the big
//! moment, three controllers, visitors, a bare wall, and what a frame costs.
//!
//! ```text
//! cargo run --release -p lumap-session --features test-sandbox --example christmas_sheet -- C:/some/folder
//! ```

#![allow(clippy::print_stdout, clippy::print_stderr)]
use anyhow::{Context, Result};
use lumap_core::project::{ChristmasLook, ChristmasMood, RoomEffect};
use lumap_session::room_stage::{Run, Scene, Stage, FPS};
use lumap_sources::Frame;
use std::path::Path;
use std::time::Instant;

/// `frame` as it looks on a dark wall.
fn picture(frame: &Frame) -> image::RgbImage {
    let mut out = image::RgbImage::new(frame.width, frame.height);
    for (to, p) in out.pixels_mut().zip(frame.rgba.chunks_exact(4)) {
        let lit = |c: u8| (u16::from(c) * u16::from(p[3]) / 255) as u8;
        *to = image::Rgb([lit(p[0]), lit(p[1]), lit(p[2])]);
    }
    out
}

/// Two across, with a line between.
fn sheet(shots: &[Frame], to: &Path) -> Result<()> {
    let first = shots.first().context("no pictures")?;
    let (w, h) = (first.width + 4, first.height + 4);
    let down = (shots.len() as u32).div_ceil(2);
    let mut out = image::RgbImage::from_pixel(2 * w, down * h, image::Rgb([50; 3]));
    for (i, shot) in (0u32..).zip(shots) {
        let at = (i64::from(i % 2 * w), i64::from(i / 2 * h));
        image::imageops::replace(&mut out, &picture(shot), at.0, at.1);
    }
    out.save(to)?;
    Ok(())
}

/// Runs to each of `moments` (in seconds), pressing at `press`, and gives the pictures and what
/// the middle and the slowest frame took in milliseconds.
fn film(
    stage: &Stage,
    scene: Scene,
    look: ChristmasLook,
    moments: &[f64],
    press: Option<f64>,
) -> (Vec<Frame>, f64, f64) {
    let mut run = Run::new(stage, RoomEffect::ChristmasRoom, scene, None);
    run.tune(|t| t.christmas = look);
    let at = |s: f64| (s * f64::from(FPS)).round() as u32;
    let (mut shots, mut took, mut frame) = (Vec::new(), Vec::new(), 0);
    for m in moments {
        let mut last = None;
        while frame <= at(*m) {
            if press.is_some_and(|p| at(p) == frame) {
                run.press();
            }
            let started = Instant::now();
            last = Some(run.next_frame());
            if frame > 0 {
                took.push(started.elapsed().as_secs_f64() * 1000.0);
            }
            frame += 1;
        }
        shots.extend(last);
    }
    took.sort_by(f64::total_cmp);
    let middle = took.get(took.len() / 2).copied().unwrap_or(0.0);
    (shots, middle, took.last().copied().unwrap_or(0.0))
}

#[allow(clippy::print_stdout)]
fn main() -> Result<()> {
    let folder = std::env::args().nth(1).context("name a folder")?;
    let folder = Path::new(&folder);
    std::fs::create_dir_all(folder)?;
    let stage = Stage::new();
    let usual = ChristmasLook::default();
    let mood = |mood| ChristmasLook { mood, ..usual };
    for m in ChristmasMood::ALL {
        let (shots, middle, worst) = film(&stage, Scene::Silent, mood(m), &[12.0], None);
        if let Some(shot) = shots.first() {
            picture(shot).save(folder.join(format!("mood-{}.png", m.name())))?;
        }
        println!("{}: {middle:.1} ms a frame, {worst:.1} at worst", m.name());
    }
    let moment = [12.6, 13.8, 15.2, 16.6, 18.4, 24.0];
    // When the sleigh crosses, and the robin comes, sits and goes.
    let guests = [43.0, 48.0, 54.0, 200.0, 203.0, 210.0, 218.0, 224.0];
    let bare = ChristmasLook {
        tree: false,
        ..usual
    };
    for (name, scene, look, moments, press) in [
        (
            "start",
            Scene::Silent,
            usual,
            &[0.3, 1.2, 2.4, 3.4, 4.6, 7.0][..],
            None,
        ),
        ("moment", Scene::Silent, usual, &moment[..], Some(12.0)),
        (
            "music",
            Scene::Beat,
            usual,
            &[10.0, 10.5, 11.0, 11.5][..],
            None,
        ),
        (
            "controllers",
            Scene::ThreeLamps,
            usual,
            &[2.0, 5.0, 12.0, 14.0][..],
            None,
        ),
        ("people", Scene::People, usual, &[8.0, 12.0][..], None),
        ("visitors", Scene::Silent, usual, &guests[..], None),
        (
            "bare-wall",
            Scene::BlankWall,
            usual,
            &[12.0, 40.0][..],
            None,
        ),
        ("no-tree", Scene::Silent, bare, &[12.0, 20.0][..], None),
    ] {
        let (shots, middle, worst) = film(&stage, scene, look, moments, press);
        sheet(&shots, &folder.join(format!("{name}.png")))?;
        println!("{name}: {middle:.1} ms a frame, {worst:.1} at worst");
    }
    Ok(())
}
