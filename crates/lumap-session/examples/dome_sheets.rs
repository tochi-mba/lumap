//! Draws Dome over Your Mug on a drawn wall round drawn objects to contact sheets, to look at
//! a change with your own eyes, and says how long a frame took.
//!
//! ```text
//! cargo run --release -p lumap-session --example dome_sheets -- C:/some/folder
//! ```
//!
//! A sheet for each kind of snow (as it opens, settled, and after a shake), one of sizes and
//! shapes, one of the flakes turning at sunset, and one of the whole wall. The folder must be
//! outside the repository.

#![allow(
    clippy::print_stdout,
    clippy::print_stderr,
    clippy::redundant_closure_for_method_calls
)]
use anyhow::{bail, Context, Result};
use image::{Rgb, RgbImage};
use lumap_core::snow_dome::DomeParticleKind;
use lumap_vision::physics::snow_dome::{DomeGeometry, SnowDomeSim};
use lumap_vision::Rgba;
use std::path::{Path, PathBuf};
use std::time::Instant;

const WALL: (u32, u32) = (960, 540);
const MUG: [[f32; 2]; 4] = [[0.44, 0.545], [0.56, 0.545], [0.553, 0.80], [0.447, 0.80]];
const BOTTLE: [[f32; 2]; 8] = [
    [0.485, 0.30],
    [0.515, 0.30],
    [0.517, 0.45],
    [0.54, 0.52],
    [0.54, 0.80],
    [0.46, 0.80],
    [0.46, 0.52],
    [0.483, 0.45],
];
const FRAME: [[f32; 2]; 4] = [[0.33, 0.60], [0.67, 0.60], [0.67, 0.80], [0.33, 0.80]];
const WHOLE: [[f32; 2]; 4] = [[0.02, 0.03], [0.98, 0.03], [0.98, 0.97], [0.02, 0.97]];

/// The light of an 8-bit channel, and back.
fn to_light(v: f64) -> f64 {
    v.powf(2.2)
}

fn to_byte(v: f64) -> u8 {
    (v.clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0).round() as u8
}

fn inside(outline: &[[f32; 2]], x: f64, y: f64) -> bool {
    let mut odd = false;
    for (i, a) in outline.iter().enumerate() {
        let b = outline[(i + 1) % outline.len()];
        let (ax, ay) = (f64::from(a[0]) * 960.0, f64::from(a[1]) * 540.0);
        let (bx, by) = (f64::from(b[0]) * 960.0, f64::from(b[1]) * 540.0);
        if (ay > y) != (by > y) && x < ax + (y - ay) * (bx - ax) / (by - ay) {
            odd = !odd;
        }
    }
    odd
}

/// What the wall, the shelf and the object send back of the light that falls on them.
fn paint(outline: &[[f32; 2]], x: f64, y: f64) -> [f64; 3] {
    if inside(outline, x, y) {
        let left = outline.iter().map(|p| p[0]).fold(1.0, f32::min);
        let right = outline.iter().map(|p| p[0]).fold(0.0, f32::max);
        let k = (x / 960.0 - f64::from(left)) / f64::from(right - left);
        let round = 0.45 + 0.55 * (1.0 - (2.0 * k - 0.8).powi(2)).max(0.0);
        return [0.30 * round, 0.42 * round, 0.46 * round];
    }
    if y > 0.80 * 540.0 {
        return [0.16, 0.10, 0.06];
    }
    let grain = 1.0 + 0.02 * ((x * 0.9).sin() * (y * 1.3).cos());
    [0.62 * grain, 0.58 * grain, 0.52 * grain]
}

/// The wall in a dim room with the dome's light on it.
fn on_wall(outline: &[[f32; 2]], picture: &Rgba) -> RgbImage {
    RgbImage::from_fn(WALL.0, WALL.1, |x, y| {
        let i = (y as usize * WALL.0 as usize + x as usize) * 4;
        let px = &picture.data[i..i + 4];
        let alpha = f64::from(px[3]) / 255.0;
        let paint = paint(outline, f64::from(x) + 0.5, f64::from(y) + 0.5);
        Rgb(std::array::from_fn(|c| {
            let sent = to_light(f64::from(px[c]) / 255.0 * alpha);
            // The room's own light, and what a projector leaks when it shows black.
            to_byte(paint[c] * (0.016 + 0.004 + 1.3 * sent))
        }))
    })
}

/// Lays `shots` out in rows of `across`.
fn sheet(shots: &[RgbImage], across: u32) -> RgbImage {
    let (w, h) = shots.first().map_or((1, 1), |s| s.dimensions());
    let down = (shots.len() as u32).div_ceil(across);
    let mut out = RgbImage::from_pixel(across * (w + 6), down * (h + 6), Rgb([70; 3]));
    for (i, shot) in (0u32..).zip(shots) {
        let at = (i % across * (w + 6), i / across * (h + 6));
        image::imageops::replace(&mut out, shot, i64::from(at.0), i64::from(at.1));
    }
    out
}

/// The part of the wall round the object, `side` pixels each way.
fn near(wall: &RgbImage, side: u32) -> RgbImage {
    let (w, h) = (side.min(WALL.0), side.min(WALL.1 - 40));
    image::imageops::crop_imm(wall, (WALL.0 - w) / 2, WALL.1 - 40 - h, w, h).to_image()
}

struct Film {
    outline: Vec<[f32; 2]>,
    sim: SnowDomeSim,
    picture: Rgba,
    took: Vec<f64>,
}

impl Film {
    fn new(outline: &[[f32; 2]], scale: f32, kind: DomeParticleKind, matte: bool) -> Result<Self> {
        let geom = DomeGeometry::build(WALL.0, WALL.1, outline, scale, &[], matte)
            .context("no dome for this object")?;
        Ok(Self {
            outline: outline.to_vec(),
            sim: SnowDomeSim::new(geom, kind, 2026),
            picture: Rgba::default(),
            took: Vec::new(),
        })
    }

    /// Runs on for `seconds` and draws the wall then.
    fn after(&mut self, seconds: f64) -> RgbImage {
        for _ in 0..((seconds * 30.0).round() as usize).max(1) {
            let started = Instant::now();
            self.sim.step(1.0 / 30.0);
            self.sim.render(&mut self.picture);
            self.took.push(started.elapsed().as_secs_f64() * 1000.0);
        }
        on_wall(&self.outline, &self.picture)
    }

    fn said(&mut self, what: &str) -> String {
        self.took.sort_by(f64::total_cmp);
        let at = |k: usize| self.took[(self.took.len() - 1) * k / 100];
        format!(
            "{what}: {:.2} ms a frame, 19 in 20 under {:.2}, {:.2} at worst",
            at(50),
            at(95),
            at(100)
        )
    }
}

#[allow(clippy::print_stdout)]
fn main() -> Result<()> {
    let folder = PathBuf::from(std::env::args().nth(1).context("name a folder")?);
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    if std::path::absolute(&folder)?.starts_with(std::path::absolute(repo)?) {
        bail!("{} is inside the repository", folder.display());
    }
    std::fs::create_dir_all(&folder)?;

    for kind in [
        DomeParticleKind::Snow,
        DomeParticleKind::Gold,
        DomeParticleKind::Petals,
        DomeParticleKind::Ash,
    ] {
        let mut film = Film::new(&MUG, 1.6, kind, false)?;
        let mut shots = vec![film.after(0.0), film.after(25.0)];
        film.sim.shake();
        shots.extend([0.1, 0.9, 2.0, 4.0, 6.0, 9.0].map(|s| film.after(s)));
        let shots: Vec<RgbImage> = shots.iter().map(|s| near(s, 330)).collect();
        let name = format!("mug-{}.png", kind.name());
        sheet(&shots, 4).save(folder.join(&name))?;
        println!("{}", film.said(&name));
    }

    let mut shots = Vec::new();
    for (outline, scale, matte) in [
        (&MUG[..], 1.2, false),
        (&MUG[..], 2.5, false),
        (&BOTTLE[..], 1.6, false),
        (&FRAME[..], 1.6, true),
        (&FRAME[..], 1.2, false),
        (&WHOLE[..], 1.6, false),
    ] {
        let mut film = Film::new(outline, scale, DomeParticleKind::Snow, matte)?;
        film.sim.stir(0.5);
        shots.push(film.after(8.0));
        println!("{}", film.said(&format!("shape {}", shots.len())));
    }
    sheet(&shots, 2).save(folder.join("shapes.png"))?;

    let mut film = Film::new(&MUG, 1.6, DomeParticleKind::Petals, false)?;
    film.sim.stir(0.5);
    let mut shots = vec![near(&film.after(3.0), 330)];
    film.sim.set_kind(DomeParticleKind::Gold, 45.0);
    shots.extend([12.0, 14.0, 22.0].map(|s| near(&film.after(s), 330)));
    let mut calm = Film::new(&MUG, 1.6, DomeParticleKind::Snow, false)?;
    calm.sim.set_calm(true);
    calm.sim.shake();
    shots.extend([0.1, 0.9, 3.0, 8.0].map(|s| near(&calm.after(s), 330)));
    sheet(&shots, 4).save(folder.join("sunset-and-calm.png"))?;

    let mut film = Film::new(&MUG, 1.6, DomeParticleKind::Snow, false)?;
    film.after(6.0).save(folder.join("whole-wall.png"))?;
    let big = near(&film.after(1.0), 260);
    image::imageops::resize(&big, 1040, 1040, image::imageops::FilterType::CatmullRom)
        .save(folder.join("close.png"))?;
    Ok(())
}
