//! Draws the pets for a person to judge: sheets of every kind, a film and how long a picture
//! takes. `pet_sheet <folder>` writes the sheets, `pet_sheet <folder> film <seconds>` raw rgb24
//! pictures of 1280 x 720 at 24 a second, `pet_sheet <folder> time` prints milliseconds.
#![allow(clippy::print_stdout)]

use lumap_core::pet::{
    PetAct, PetConfig, PetEyes, PetHat, PetKind, PetMade, PetMoment, PetNeck, PetPattern, PetPose,
};
use lumap_sources::pet_draw::{draw, portrait};
use lumap_sources::Frame;
use std::error::Error;
use std::io::Write as _;
use std::path::Path;
use std::time::Instant;

type Done = Result<(), Box<dyn Error>>;

/// A large black picture that others are put on.
struct Sheet(image::RgbImage);

impl Sheet {
    fn new(wide: usize, high: usize) -> Self {
        Self(image::RgbImage::new(wide as u32, high as u32))
    }

    /// Puts a picture on it as a projector would show it, under a faint line.
    fn put(&mut self, frame: &Frame, left: usize, top: usize) {
        for (i, px) in frame.rgba.chunks_exact(4).enumerate() {
            let (x, y) = (i as u32 % frame.width, i as u32 / frame.width);
            let line = if x == 0 || y == 0 { 24 } else { 0 };
            let share = u32::from(px[3]);
            let seen = [px[0], px[1], px[2]].map(|c| (u32::from(c) * share / 255).max(line) as u8);
            let at = (left as u32 + x, top as u32 + y);
            if at.0 < self.0.width() && at.1 < self.0.height() {
                self.0.put_pixel(at.0, at.1, image::Rgb(seen));
            }
        }
    }
}

/// A pet in the middle of a flat path.
fn staged(kind: PetKind, pose: PetPose) -> PetConfig {
    PetConfig {
        pose,
        scale: 0.5,
        position: 0.5,
        path: vec![[0.1, 0.85], [0.9, 0.85]],
        ..PetConfig::of_kind(kind)
    }
}

fn picture(cfg: &PetConfig, change: impl Fn(&mut PetMoment), t: f64, size: (u32, u32)) -> Frame {
    let mut moment = cfg.moment(t, f64::from(size.0) / f64::from(size.1));
    change(&mut moment);
    let build = cfg.look.clone().unwrap_or_default().build(cfg.color);
    draw(cfg, &build, &moment, t, size)
}

fn poses(folder: &Path) -> Done {
    const SIDE: usize = 230;
    let mut sheet = Sheet::new(SIDE * 8, SIDE * PetKind::ALL.len());
    let size = (SIDE as u32, SIDE as u32);
    for (row, kind) in PetKind::ALL.iter().copied().enumerate() {
        let all = [
            (PetPose::Idle, 4.0),
            (PetPose::Walk, 4.6),
            (PetPose::Sit, 6.0),
            (PetPose::Sleep, 6.2),
            (PetPose::Greet, 7.0),
            (PetPose::Leap, 4.85),
        ];
        for (column, (pose, t)) in all.into_iter().enumerate() {
            let frame = picture(&staged(kind, pose), |_| {}, t, size);
            sheet.put(&frame, column * SIDE, row * SIDE);
        }
        for (column, through) in [(6, 0.3), (7, 0.55)] {
            let trick = |m: &mut PetMoment| {
                (m.act, m.before) = (PetAct::Trick, PetAct::Trick);
                (m.since, m.left) = (3.6 * through, 3.6 * (1.0 - through));
            };
            let frame = picture(&staged(kind, PetPose::Idle), trick, 9.0, size);
            sheet.put(&frame, column * SIDE, row * SIDE);
        }
    }
    Ok(sheet.0.save(folder.join("pets-every-pose.png"))?)
}

/// Eight moments of one walk, an eighth of a stride or so apart.
fn walks(folder: &Path) -> Done {
    const SIZE: (usize, usize) = (300, 170);
    let mut sheet = Sheet::new(SIZE.0 * 8, SIZE.1 * PetKind::ALL.len());
    for (row, kind) in PetKind::ALL.iter().copied().enumerate() {
        let cfg = PetConfig {
            patrol: 0.16,
            position: 0.0,
            ..staged(kind, PetPose::Walk)
        };
        for column in 0..8 {
            let t = 1.0 + column as f64 * 0.21;
            let frame = picture(&cfg, |_| {}, t, (SIZE.0 as u32, SIZE.1 as u32));
            sheet.put(&frame, column * SIZE.0, row * SIZE.1);
        }
    }
    Ok(sheet.0.save(folder.join("pets-walk-strips.png"))?)
}

/// A wide wall, a door, a small panel and a picture a few steps away.
fn places(folder: &Path) -> Done {
    let mut sheet = Sheet::new(1900, 330 * PetKind::ALL.len());
    for (row, kind) in PetKind::ALL.iter().copied().enumerate() {
        let cfg = PetConfig::of_kind(kind);
        let sizes = [
            (1280, 320, 0),
            (144, 320, 1300),
            (200, 150, 1470),
            (96, 64, 1700),
        ];
        for (wide, high, left) in sizes {
            sheet.put(&picture(&cfg, |_| {}, 1.0, (wide, high)), left, row * 330);
        }
    }
    Ok(sheet.0.save(folder.join("pets-wall-door-panel.png"))?)
}

fn dressed(folder: &Path) -> Done {
    const SIDE: usize = 230;
    let mut sheet = Sheet::new(SIDE * 8, SIDE * PetKind::ALL.len());
    for (row, kind) in PetKind::ALL.iter().copied().enumerate() {
        for column in 0..8 {
            let mut cfg = PetConfig::of_kind(kind);
            if let Some(look) = &mut cfg.look {
                look.hat = *PetHat::ALL.get(column + 1).unwrap_or(&PetHat::None);
                look.neck = *PetNeck::ALL.get(column + 1).unwrap_or(&PetNeck::None);
                look.glasses = column == 0 || column == 3;
                match column {
                    5 => look.made_of = PetMade::Light,
                    6 => look.made_of = PetMade::Neon,
                    7 => {
                        look.eyes = Some(PetEyes::Sparkle);
                        look.pattern = Some(PetPattern::Stripes);
                    }
                    _ => {}
                }
            }
            let frame = portrait(&cfg, 4.0, SIDE as u32, SIDE as u32);
            sheet.put(&frame, column * SIDE, row * SIDE);
        }
    }
    Ok(sheet.0.save(folder.join("pets-dressed.png"))?)
}

fn surprises(folder: &Path) -> Done {
    const SIDE: usize = 230;
    let mut sheet = Sheet::new(SIDE * 8, SIDE * 4);
    for seed in 0..32_usize {
        let mut cfg = PetConfig::of_kind(PetKind::Mote);
        cfg.surprise(seed as u64);
        let frame = portrait(&cfg, 4.0, SIDE as u32, SIDE as u32);
        sheet.put(&frame, seed % 8 * SIDE, seed / 8 * SIDE);
    }
    Ok(sheet.0.save(folder.join("pets-surprise-me.png"))?)
}

/// Every kind living by itself, each in its own part of the picture.
fn film(folder: &Path, seconds: usize) -> Done {
    let mut out = std::io::BufWriter::new(std::fs::File::create(folder.join("pets.rgb"))?);
    for i in 0..seconds * 24 {
        let mut sheet = Sheet::new(1280, 720);
        for (n, kind) in PetKind::ALL.iter().copied().enumerate() {
            let cfg = PetConfig {
                patrol: 0.14,
                position: 0.3 + 0.2 * (n % 3) as f64,
                path: vec![[0.15, 0.88], [0.85, 0.88]],
                ..staged(kind, PetPose::Roam)
            };
            // Each is somewhere else in its day.
            let t = i as f64 / 24.0 + n as f64 * 13.0;
            sheet.put(
                &picture(&cfg, |_| {}, t, (320, 240)),
                n % 4 * 320,
                n / 4 * 240,
            );
        }
        out.write_all(sheet.0.as_raw())?;
    }
    Ok(out.flush()?)
}

/// The quickest and the middle of nine pictures, in milliseconds.
fn time() {
    for &kind in PetKind::ALL {
        for size in [(768, 432), (1280, 720), (1920, 1080)] {
            let cfg = PetConfig::of_kind(kind);
            let mut took: Vec<f64> = (0..9)
                .map(|i| {
                    let from = Instant::now();
                    std::hint::black_box(picture(&cfg, |_| {}, 2.0 + f64::from(i) * 3.1, size));
                    from.elapsed().as_secs_f64() * 1e3
                })
                .collect();
            took.sort_by(f64::total_cmp);
            println!(
                "{:9} {size:?} {:6.1} {:6.1}",
                kind.label(),
                took[0],
                took[4]
            );
        }
    }
}

fn main() -> Done {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let folder = Path::new(words.first().map_or(".", String::as_str));
    match words.get(1).map(String::as_str) {
        Some("film") => film(folder, words.get(2).map_or(Ok(30), |s| s.parse())?),
        Some("time") => {
            time();
            Ok(())
        }
        _ => {
            poses(folder)?;
            walks(folder)?;
            places(folder)?;
            dressed(folder)?;
            surprises(folder)
        }
    }
}
