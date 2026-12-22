//! Draws room effects in a drawn room to contact sheets, to look at a change with your own
//! eyes: six moments of each effect in each scene, and how long a frame took.
//!
//! ```text
//! cargo run --release -p lumap-session --features test-sandbox --example room_fx_sheets -- \
//!     C:/some/folder [fireflies snow ...] [--scene beat] [--at 1,3,6,10,15,20]
//!     [--brightest] [--color 1,1,1] [--jobs 1] [--film 20] [--against C:/older/folder]
//! ... -- --time
//! ```
//!
//! `--film 20` writes twenty seconds of each as an `.mp4` instead of a sheet, through the
//! `ffmpeg` on the path.
//! With no effect named it draws them all, and with no `--scene` every scene. `--brightest`
//! takes the brightest frame between each moment and the one before it, so a flash is not
//! missed. `--against` says how far each sheet is from the one of the same name in an older
//! folder. `--time` draws nothing and times the shared parts one by one. Timings are only fair
//! with `--jobs 1` on a quiet computer. The folder must be
//! outside the repository. A new `RoomEffect` is picked up from `RoomEffect::ALL`.

use anyhow::{bail, Context, Result};
use lumap_core::project::RoomEffect;
use lumap_session::room_stage::{Run, Scene, Stage, FPS};
use lumap_sources::Frame;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::Instant;

mod timing;

/// The moments on a sheet, in seconds, unless asked otherwise.
const MOMENTS: [f64; 6] = [1.0, 3.0, 6.0, 10.0, 15.0, 20.0];
/// The pictures across a sheet, and the grey line between them in pixels.
const ACROSS: u32 = 2;
const GAP: u32 = 6;

struct Asked {
    folder: PathBuf,
    effects: Vec<RoomEffect>,
    scenes: Vec<Scene>,
    moments: Vec<f64>,
    brightest: bool,
    film: Option<f64>,
    color: Option<[f32; 4]>,
    against: Option<PathBuf>,
    jobs: usize,
}

/// The name a show file gives `effect`.
fn name(effect: RoomEffect) -> String {
    serde_json::to_string(&effect)
        .unwrap_or_default()
        .trim_matches('"')
        .to_string()
}

fn numbers(text: &str) -> Result<Vec<f64>> {
    text.split(',')
        .map(|n| {
            n.trim()
                .parse()
                .with_context(|| format!("{n} is no number"))
        })
        .collect()
}

fn asked() -> Result<Asked> {
    let mut args = std::env::args().skip(1);
    let folder = args.next().context("name a folder for the sheets")?;
    let mut out = Asked {
        folder: PathBuf::from(folder),
        effects: Vec::new(),
        scenes: Vec::new(),
        moments: MOMENTS.to_vec(),
        brightest: false,
        film: None,
        color: None,
        against: None,
        jobs: std::thread::available_parallelism().map_or(1, usize::from),
    };
    while let Some(arg) = args.next() {
        let mut value = || args.next().with_context(|| format!("{arg} needs a value"));
        match arg.as_str() {
            "--scene" => {
                let wanted = value()?;
                let found = Scene::ALL.into_iter().find(|s| s.name() == wanted);
                out.scenes
                    .push(found.with_context(|| format!("no scene is called {wanted}"))?);
            }
            "--at" => out.moments = numbers(&value()?)?,
            "--color" => {
                let c = numbers(&value()?)?;
                let [r, g, b] = c[..] else {
                    bail!("--color takes three numbers from 0 to 1");
                };
                out.color = Some([r as f32, g as f32, b as f32, 1.0]);
            }
            "--film" => out.film = Some(value()?.parse::<f64>()?.clamp(1.0, 600.0)),
            "--jobs" => out.jobs = value()?.parse::<usize>()?.max(1),
            "--against" => out.against = Some(PathBuf::from(value()?)),
            "--brightest" => out.brightest = true,
            wanted => {
                let found = RoomEffect::ALL.into_iter().find(|e| name(*e) == wanted);
                out.effects
                    .push(found.with_context(|| format!("no effect is called {wanted}"))?);
            }
        }
    }
    if out.effects.is_empty() {
        out.effects = RoomEffect::ALL.to_vec();
    }
    if out.scenes.is_empty() {
        out.scenes = Scene::ALL.to_vec();
    }
    if out.moments.is_empty() || !out.moments.iter().all(|m| (0.0..=600.0).contains(m)) {
        bail!("the moments must be from 0 to 600 seconds");
    }
    out.moments.sort_by(f64::total_cmp);
    Ok(out)
}

/// Makes the folder, and refuses one inside the repository.
fn ready(folder: &Path) -> Result<()> {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()?;
    let full = std::path::absolute(folder)?;
    let standing = full.ancestors().find(|p| p.exists());
    if standing.is_some_and(|p| p.canonicalize().is_ok_and(|p| p.starts_with(&repo))) {
        bail!("{} is inside the repository", folder.display());
    }
    std::fs::create_dir_all(folder)?;
    Ok(())
}

/// How much light is in `frame`.
fn light(frame: &Frame) -> u64 {
    frame
        .rgba
        .chunks_exact(4)
        .map(|p| (u64::from(p[0]) + u64::from(p[1]) + u64::from(p[2])) * u64::from(p[3]))
        .sum()
}

/// Lays `shots` out on one sheet, over black as on a dark wall.
fn sheet(shots: &[Frame]) -> image::RgbImage {
    let (w, h) = shots.first().map_or((1, 1), |f| (f.width, f.height));
    let down = (shots.len() as u32).div_ceil(ACROSS);
    let size = (
        ACROSS * w + (ACROSS - 1) * GAP,
        down * h + down.saturating_sub(1) * GAP,
    );
    let mut out = image::RgbImage::from_pixel(size.0, size.1, image::Rgb([60; 3]));
    for (i, shot) in (0u32..).zip(shots) {
        let (left, top) = (i % ACROSS * (w + GAP), i / ACROSS * (h + GAP));
        for (k, p) in (0u32..).zip(shot.rgba.chunks_exact(4)) {
            let lit = |c: u8| (u16::from(c) * u16::from(p[3]) / 255) as u8;
            let at = (left + k % w, top + k / w);
            out.put_pixel(at.0, at.1, image::Rgb([lit(p[0]), lit(p[1]), lit(p[2])]));
        }
    }
    out
}

/// Runs one effect in one scene for `seconds` and writes it as a film, over black as on a dark
/// wall. What it wrote.
fn moving(
    asked: &Asked,
    stage: &Stage,
    effect: RoomEffect,
    scene: Scene,
    seconds: f64,
) -> Result<String> {
    use std::io::Write as _;
    use std::process::{Command, Stdio};
    let mut run = Run::new(stage, effect, scene, asked.color);
    let file = format!("{}-{}.mp4", name(effect), scene.name());
    let mut child: Option<std::process::Child> = None;
    let mut rgb = Vec::new();
    for _ in 0..(seconds * f64::from(FPS)).round() as u32 {
        let drawn = run.next_frame();
        if child.is_none() {
            let size = format!("{}x{}", drawn.width, drawn.height);
            let rate = FPS.to_string();
            let made = Command::new("ffmpeg")
                .args([
                    "-loglevel",
                    "error",
                    "-y",
                    "-f",
                    "rawvideo",
                    "-pix_fmt",
                    "rgb24",
                ])
                .args(["-s", size.as_str(), "-r", rate.as_str(), "-i", "-"])
                .args(["-c:v", "libx264", "-pix_fmt", "yuv420p", "-crf", "18"])
                .arg(asked.folder.join(&file))
                .stdin(Stdio::piped())
                .spawn()
                .context("ffmpeg did not start")?;
            child = Some(made);
        }
        rgb.clear();
        for p in drawn.rgba.chunks_exact(4) {
            let lit = |c: u8| (u16::from(c) * u16::from(p[3]) / 255) as u8;
            rgb.extend([lit(p[0]), lit(p[1]), lit(p[2])]);
        }
        let pipe = child.as_mut().and_then(|c| c.stdin.as_mut());
        pipe.context("ffmpeg takes no picture")?.write_all(&rgb)?;
    }
    let mut child = child.context("no frame was drawn")?;
    drop(child.stdin.take());
    if !child.wait()?.success() {
        bail!("ffmpeg could not write {file}");
    }
    Ok(file)
}

/// Runs one effect in one scene and writes its sheet. What it took, in words.
fn film(asked: &Asked, stage: &Stage, effect: RoomEffect, scene: Scene) -> Result<String> {
    if let Some(seconds) = asked.film {
        return moving(asked, stage, effect, scene, seconds);
    }
    let mut run = Run::new(stage, effect, scene, asked.color);
    let mut shots: Vec<Frame> = Vec::new();
    let mut best: Option<(u64, Frame)> = None;
    let mut took: Vec<f64> = Vec::new();
    let mut frame = 0;
    for moment in &asked.moments {
        let last = (moment * f64::from(FPS)).round() as u32;
        while frame <= last {
            let started = Instant::now();
            let drawn = run.next_frame();
            // The first works the scan out, once for the whole show.
            if frame > 0 {
                took.push(started.elapsed().as_secs_f64() * 1000.0);
            }
            frame += 1;
            let score = if asked.brightest { light(&drawn) } else { 0 };
            if best.as_ref().is_none_or(|(b, _)| score >= *b) {
                best = Some((score, drawn));
            }
        }
        shots.extend(best.take().map(|(_, f)| f));
    }
    let file = format!("{}-{}.png", name(effect), scene.name());
    let made = sheet(&shots);
    made.save(asked.folder.join(&file))?;
    let apart = match &asked.against {
        Some(old) => {
            let (most, count) = timing::difference(&made, &old.join(&file))?;
            format!("; at most {most} of 255 from the older one, {count} pixels by over 1")
        }
        None => String::new(),
    };
    took.sort_by(f64::total_cmp);
    let at = |share: f64| {
        let i = (took.len().saturating_sub(1)) as f64 * share;
        took.get(i as usize).copied().unwrap_or(0.0)
    };
    Ok(format!(
        "{file}: {:.1} ms a frame, {:.1} ms at worst (19 in 20 under {:.1}){apart}",
        at(0.5),
        at(1.0),
        at(0.95)
    ))
}

#[allow(clippy::print_stdout)]
fn main() -> Result<()> {
    if std::env::args().nth(1).as_deref() == Some("--time") {
        timing::run(&Stage::new());
        return Ok(());
    }
    let asked = asked()?;
    ready(&asked.folder)?;
    let stage = Stage::new();
    let work: Vec<(RoomEffect, Scene)> = asked
        .effects
        .iter()
        .flat_map(|e| asked.scenes.iter().map(move |s| (*e, *s)))
        .collect();
    let (next, failed) = (AtomicUsize::new(0), Mutex::new(Vec::new()));
    std::thread::scope(|scope| {
        for _ in 0..asked.jobs.min(work.len()) {
            scope.spawn(|| {
                while let Some((effect, scene)) = work.get(next.fetch_add(1, Ordering::Relaxed)) {
                    match film(&asked, &stage, *effect, *scene) {
                        Ok(line) => println!("{line}"),
                        Err(e) => failed
                            .lock()
                            .unwrap_or_else(PoisonError::into_inner)
                            .push(format!("{}: {e}", name(*effect))),
                    }
                }
            });
        }
    });
    let failed = failed.into_inner().unwrap_or_else(PoisonError::into_inner);
    if !failed.is_empty() {
        bail!("{}", failed.join("\n"));
    }
    Ok(())
}
