//! Draws the reveal that plays after a scan in drawn rooms, to look at a change with your own
//! eyes: a sheet with a picture every 0.4 seconds, a film, when each lamp and surface fires,
//! and what a frame costs.
//!
//! ```text
//! cargo run --release -p lumap-session --features test-sandbox --example reveal_sheets -- \
//!     C:/some/folder [flat depth nothing-found lamps two] [--calm] [--no-film] [--quick]
//! ```
//!
//! `--quick` draws sixteen small pictures of each room and no film, and times fewer frames.
//!
//! The pictures are the wall as somebody in the room sees it: the light on what the room is
//! made of, over a dim show it hands over to. Lamps are dots of the light their bars give. The
//! films need `ffmpeg` on the path. The folder must be outside the repository.

use anyhow::{bail, Context, Result};
use lumap_core::game::ControllerLocation;
use lumap_session::room_stage::{Scene, Stage};
use lumap_session::scan::reveal::{cast, LampSeat, Plan, Projector};
use lumap_session::scan::ScanData;
use lumap_vision::reveal::{Brush, Score, LENGTH};
use lumap_vision::Rgba;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::Instant;

/// Frames a second in the films.
const FPS: u32 = 30;
/// The seconds between two pictures of a sheet, and how many go across.
const EVERY: f32 = 0.4;
const ACROSS: u32 = 4;
/// The size of one picture in a film and on a sheet.
const FILM: (u32, u32) = (1280, 720);
const SMALL: (u32, u32) = (640, 360);
const QUICK: (u32, u32) = (480, 270);
const ROOMS: [&str; 5] = ["flat", "depth", "nothing-found", "lamps", "two"];

/// How a room is drawn.
#[derive(Clone, Copy)]
struct How {
    calm: bool,
    filmed: bool,
    quick: bool,
}

/// The moments on a sheet: every [`EVERY`] seconds, or sixteen that show each part once.
fn moments(quick: bool) -> Vec<f32> {
    if quick {
        return vec![
            0.5, 1.0, 1.6, 2.2, 2.8, 3.4, 3.8, 4.2, 4.6, 5.0, 5.7, 6.1, 6.4, 6.9, 7.6, 8.3,
        ];
    }
    let n = (LENGTH / EVERY).ceil() as u32;
    (0..n).map(|i| i as f32 * EVERY).collect()
}

fn seat(number: usize, at: [f64; 2]) -> LampSeat {
    // One past the picture's edge is where only the camera sees it.
    let inside = at.iter().all(|v| (0.0..=1.0).contains(v));
    LampSeat {
        id: format!("lamp-{number}"),
        number,
        here: true,
        place: Some(ControllerLocation {
            // The drawn camera sees about a quarter more each way than the projector lights.
            camera_pos: at.map(|v| 0.5 + (v - 0.5) * 0.8),
            projector: inside.then(|| "left".to_string()),
            projector_pos: inside.then_some(at),
            stage_pos: at,
            surface_id: None,
            confidence: 1.0,
        }),
    }
}

/// What is in the room called `name`, and where its lamps are.
fn plan(stage: &Stage, name: &str, calm: bool) -> (Plan, Vec<[f64; 2]>) {
    let scan = match name {
        "flat" => Arc::clone(stage.scan(Scene::BlankWall)),
        "nothing-found" => Arc::new(Stage::nothing_found()),
        _ => Arc::clone(stage.scan(Scene::Silent)),
    };
    let places = match name {
        "lamps" => vec![[0.13, 0.72], [0.60, 0.44], [0.93, 0.16]],
        _ => Vec::new(),
    };
    let one = |id: &str| Projector {
        id: id.to_string(),
        scan: Arc::clone(&scan),
        names: if name == "flat" {
            Vec::new()
        } else {
            vec![Some("Cabinet".to_string())]
        },
    };
    let ids: &[&str] = if name == "two" {
        &["left", "right"]
    } else {
        &["left"]
    };
    let plan = Plan {
        projectors: ids.iter().map(|id| one(id)).collect(),
        lamps: places
            .iter()
            .enumerate()
            .map(|(i, p)| seat(i + 1, *p))
            .collect(),
        calm,
        ..Plan::default()
    };
    (plan, places)
}

fn linear(v: u8) -> f32 {
    (f32::from(v) / 255.0).powf(2.2)
}

/// The wall as somebody in the room sees it.
struct Room {
    size: (u32, u32),
    /// How much light each pixel of the wall gives back, linear.
    albedo: Vec<[f32; 3]>,
    /// The show the reveal hands over to, linear light.
    show: Vec<[f32; 3]>,
}

impl Room {
    fn new(scan: &ScanData, size: (u32, u32)) -> Self {
        let photo = &scan.photo;
        let place = |x: u32, y: u32| (x * photo.width / size.0, y * photo.height / size.1);
        let pixels = || (0..size.1).flat_map(|y| (0..size.0).map(move |x| (x, y)));
        let albedo = pixels()
            .map(|(x, y)| {
                let (px, py) = place(x, y);
                let [r, g, b, a] = photo.get(px, py);
                if a == 0 {
                    [0.2; 3]
                } else {
                    [r, g, b].map(|c| (linear(c) * 1.9).min(1.0))
                }
            })
            .collect();
        let show = pixels()
            .map(|(x, y)| {
                let (u, v) = (x as f32 / size.0 as f32, y as f32 / size.1 as f32);
                let k = 0.5 + 0.5 * (u * 5.0 + v * 3.0).sin();
                [0.32 * k + 0.03, 0.10 + 0.05 * k, 0.05 + 0.14 * (1.0 - k)]
            })
            .collect();
        Self { size, albedo, show }
    }

    /// What `frame` looks like on it, with the lamps at `lamps`.
    fn see(&self, frame: &Rgba, lamps: &[([f64; 2], [f32; 3])]) -> Vec<u8> {
        let (w, h) = self.size;
        let mut out = Vec::with_capacity(w as usize * h as usize * 3);
        let (kx, ky) = (
            frame.width as f32 / w as f32,
            frame.height as f32 / h as f32,
        );
        for y in 0..h {
            for x in 0..w {
                let lit = sample(frame, (x as f32 + 0.5) * kx, (y as f32 + 0.5) * ky);
                let i = (y * w + x) as usize;
                let mut seen: [f32; 3] = std::array::from_fn(|c| {
                    let light = lit[c].powf(2.2) + self.show[i][c] * (1.0 - lit[3]);
                    self.albedo[i][c] * (0.004 + light)
                });
                for (at, rgb) in lamps {
                    let (dx, dy) = (
                        x as f32 - at[0] as f32 * w as f32,
                        y as f32 - at[1] as f32 * h as f32,
                    );
                    let d = dx.hypot(dy) / h as f32;
                    // The bar itself, and the glow it throws on the wall round it.
                    let k = if d < 0.016 {
                        1.0
                    } else {
                        0.5 * (-d / 0.06).exp()
                    };
                    for (seen, own) in seen.iter_mut().zip(rgb) {
                        *seen += own.powf(2.2) * k;
                    }
                }
                out.extend(seen.map(|v| (v.clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0) as u8));
            }
        }
        out
    }
}

/// The frame's pixel at a place between pixels, 0 to 1.
fn sample(frame: &Rgba, x: f32, y: f32) -> [f32; 4] {
    let (x, y) = ((x - 0.5).max(0.0), (y - 0.5).max(0.0));
    let (x0, y0) = (x as u32, y as u32);
    let (kx, ky) = (x - x0 as f32, y - y0 as f32);
    let at = |x: u32, y: u32| {
        let px = frame.get(x.min(frame.width - 1), y.min(frame.height - 1));
        px.map(|v| f32::from(v) / 255.0)
    };
    let (a, b, c, d) = (
        at(x0, y0),
        at(x0 + 1, y0),
        at(x0, y0 + 1),
        at(x0 + 1, y0 + 1),
    );
    std::array::from_fn(|n| {
        let top = a[n] + (b[n] - a[n]) * kx;
        let bottom = c[n] + (d[n] - c[n]) * kx;
        top + (bottom - top) * ky
    })
}

/// Pictures laid out on a sheet, `ACROSS` in a row.
fn sheet(pictures: &[Vec<u8>], (w, h): (u32, u32), path: &Path) -> Result<()> {
    let rows = (pictures.len() as u32).div_ceil(ACROSS);
    let mut out = image::RgbImage::from_pixel(ACROSS * w, rows * h, image::Rgb([40; 3]));
    for (n, picture) in (0u32..).zip(pictures) {
        let (ox, oy) = (n % ACROSS * w, n / ACROSS * h);
        let one = image::RgbImage::from_raw(w, h, picture.clone()).context("a picture's size")?;
        image::imageops::overlay(&mut out, &one, i64::from(ox) + 1, i64::from(oy) + 1);
    }
    out.save(path)
        .with_context(|| format!("saving {}", path.display()))
}

fn film(path: &Path, frames: impl Iterator<Item = Vec<u8>>) -> Result<()> {
    let size = format!("{}x{}", FILM.0, FILM.1);
    let mut child = Command::new("ffmpeg")
        .args([
            "-y",
            "-loglevel",
            "error",
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgb24",
        ])
        .args(["-s", &size, "-r", &FPS.to_string(), "-i", "-"])
        .args(["-c:v", "libx264", "-crf", "20", "-pix_fmt", "yuv420p"])
        .args(["-movflags", "+faststart"])
        .arg(path)
        .stdin(Stdio::piped())
        .spawn()
        .context("starting ffmpeg")?;
    let mut to = child.stdin.take().context("ffmpeg's input")?;
    for frame in frames {
        to.write_all(&frame)?;
    }
    drop(to);
    if !child.wait()?.success() {
        bail!("ffmpeg failed on {}", path.display());
    }
    Ok(())
}

#[allow(clippy::print_stdout)]
fn play(stage: &Stage, name: &str, folder: &Path, how: How) -> Result<()> {
    let How {
        calm,
        filmed,
        quick,
    } = how;
    let (plan, places) = plan(stage, name, calm);
    let began = Instant::now();
    let score = Score::new(&cast(&plan));
    println!(
        "{name}: ready in {:.0} ms",
        began.elapsed().as_secs_f64() * 1e3
    );
    for (i, met) in score.lamps_met().iter().enumerate() {
        println!("  lamp {} is met at {met:.2?}", i + 1);
    }
    for (view, at, middle) in score.locks() {
        println!(
            "  view {view}: a surface at {:.0}, {:.0} locks at {at:.2} s",
            middle.x, middle.y
        );
    }
    let mut brush = Brush::default();
    let mut frame = Rgba::default();
    let mut costs = Vec::new();
    let rate = if quick { 10.0 } else { 60.0 };
    for i in 0..(LENGTH * rate) as u32 {
        let began = Instant::now();
        brush.paint(&score, 0, i as f32 / rate, &mut frame);
        costs.push(began.elapsed().as_secs_f64() * 1e3);
    }
    costs.sort_by(f64::total_cmp);
    println!(
        "  a frame of {}x{} takes {:.1} ms (the fastest tenth under {:.1} ms), 95 in 100 under {:.1} ms, the worst {:.1} ms",
        frame.width,
        frame.height,
        costs[costs.len() / 2],
        costs[costs.len() / 10],
        costs[costs.len() * 95 / 100],
        costs[costs.len() - 1]
    );
    let lamps = |t: f32| -> Vec<([f64; 2], [f32; 3])> {
        places
            .iter()
            .enumerate()
            .map(|(i, p)| (*p, score.lamp(i, t)))
            .collect()
    };
    let file = |view: usize, end: &str| {
        let calm = if calm { "-calm" } else { "" };
        folder.join(format!(
            "{name}{}{calm}{end}",
            if view == 0 { "" } else { "-right" }
        ))
    };
    for view in 0..plan.projectors.len() {
        let scan = &plan.projectors[view].scan;
        let small = if quick { QUICK } else { SMALL };
        let room = Room::new(scan, small);
        let pictures: Vec<Vec<u8>> = moments(quick)
            .into_iter()
            .map(|t| {
                brush.paint(&score, view, t, &mut frame);
                room.see(&frame, &lamps(t))
            })
            .collect();
        sheet(&pictures, small, &file(view, "-sheet.png"))?;
        if filmed {
            let room = Room::new(scan, FILM);
            let frames = (0..(LENGTH * FPS as f32) as u32 + FPS / 2).map(|i| {
                let t = i as f32 / FPS as f32;
                brush.paint(&score, view, t, &mut frame);
                room.see(&frame, &lamps(t))
            });
            film(&file(view, ".mp4"), frames)?;
        }
    }
    Ok(())
}

// TODAY-BEGIN
fn old_frame(scan: &ScanData, places: &[[f64; 2]], t: f32) -> Rgba {
    let ease = |x: f32| {
        let x = x.clamp(0.0, 1.0);
        x * x * (3.0 - 2.0 * x)
    };
    let out = 1.0 - ease((t - 2.8) / 0.8);
    let outlines = ease((t - 1.9) / 0.9);
    let cover = ease(t / 0.3) * out;
    let sweep = ease((t - 0.3) / 1.6);
    let edges = 1.0 - 0.55 * outlines;
    let (w, h) = (960u32, 540u32);
    let k = scan.edges.width as f32 / w as f32;
    let step = k.ceil() as u32;
    let mut lines: Vec<([f32; 2], [f32; 2])> = Vec::new();
    for s in &scan.found {
        let n = s.points.len();
        let total: f64 = (0..n)
            .map(|i| s.points[i].distance(s.points[(i + 1) % n]))
            .sum();
        let mut left = total * f64::from(outlines);
        for i in 0..n {
            let (a, b) = (s.points[i], s.points[(i + 1) % n]);
            let d = a.distance(b);
            if left <= 0.0 {
                break;
            }
            let e = a.lerp(b, (left / d).min(1.0));
            left -= d;
            lines.push((
                [a.x as f32 / k, a.y as f32 / k],
                [e.x as f32 / k, e.y as f32 / k],
            ));
        }
    }
    let _ = places;
    Rgba::from_fn(w, h, |x, y| {
        let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
        let mut a = 0.0f32;
        if fx < sweep * w as f32 {
            let mut m = 0;
            for dy in 0..step {
                for dx in 0..step {
                    m = m.max(scan.edges.at(
                        (fx * k) as i64 + i64::from(dx),
                        (fy * k) as i64 + i64::from(dy),
                    ));
                }
            }
            a = f32::from(m) / 255.0 * edges;
        }
        if sweep > 0.0 && sweep < 1.0 {
            let sx = sweep * w as f32;
            for (back, wide, al) in [(6.0, 9.0, 0.12), (2.5, 4.0, 0.35), (0.0, 1.0, 1.0)] {
                if (fx - (sx - back * 2.16)).abs() < wide * 1.08 {
                    a = a + al * (1.0 - a);
                }
            }
        }
        for (p, q) in &lines {
            let (dx, dy) = (q[0] - p[0], q[1] - p[1]);
            let l = (dx * dx + dy * dy).max(1e-6);
            let u = (((fx - p[0]) * dx + (fy - p[1]) * dy) / l).clamp(0.0, 1.0);
            if (fx - p[0] - u * dx).hypot(fy - p[1] - u * dy) < 1.62 {
                a = 1.0;
            }
        }
        let a = a * cover;
        [
            (215.0 * a) as u8,
            (255.0 * a) as u8,
            (63.0 * a) as u8,
            (cover * 255.0) as u8,
        ]
    })
}

fn old(stage: &Stage, name: &str, folder: &Path, filmed: bool) -> Result<()> {
    let (plan, places) = plan(stage, name, false);
    let scan = &plan.projectors[0].scan;
    let lamp = |x: f32, t: f32| -> [f32; 3] {
        let ease = |x: f32| {
            let x = x.clamp(0.0, 1.0);
            x * x * (3.0 - 2.0 * x)
        };
        let out = 1.0 - ease((t - 2.8) / 0.8);
        let outlines = ease((t - 1.9) / 0.9);
        let sweep = ease((t - 0.3) / 1.6);
        let d = sweep - x;
        if d <= -0.055 || sweep <= 0.0 {
            return [0.0; 3];
        }
        let arrival = ease((d + 0.055) / 0.055);
        let flare = if d <= 0.0 { 1.0 } else { 1.0 - ease(d / 0.14) } * (1.0 - outlines);
        let floor = 0.72 * (1.0 - 0.55 * outlines);
        let l = (arrival * (floor + (1.0 - floor) * flare) * out).powf(1.5);
        [0.84 * l, l, 0.25 * l]
    };
    let see = |room: &Room, t: f32| {
        let lamps: Vec<_> = places.iter().map(|p| (*p, lamp(p[0] as f32, t))).collect();
        room.see(&old_frame(scan, &places, t), &lamps)
    };
    let room = Room::new(scan, SMALL);
    let pictures: Vec<_> = (0..9).map(|i| see(&room, i as f32 * EVERY)).collect();
    let path = folder.join(format!("today-{name}-sheet.png"));
    sheet(&pictures, SMALL, &path)?;
    if !filmed {
        return Ok(());
    }
    let room = Room::new(scan, FILM);
    film(
        &folder.join(format!("today-{name}.mp4")),
        (0..108).map(|i| see(&room, i as f32 / 30.0)),
    )
}
// TODAY-END

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (flags, words): (Vec<&String>, Vec<&String>) =
        args.iter().partition(|a| a.starts_with("--"));
    let has = |f: &str| flags.iter().any(|a| *a == f);
    let Some((folder, asked)) = words.split_first() else {
        bail!("say which folder to draw into");
    };
    let folder = PathBuf::from(folder);
    std::fs::create_dir_all(&folder)?;
    let quick = has("--quick");
    let how = How {
        calm: has("--calm"),
        filmed: !quick && !has("--no-film"),
        quick,
    };
    let stage = Stage::new();
    for name in ROOMS {
        if asked.is_empty() || asked.iter().any(|a| *a == name) {
            if has("--today") {
                old(&stage, name, &folder, how.filmed)?;
                continue;
            } // TODAY
            play(&stage, name, &folder, how)?;
        }
    }
    Ok(())
}
