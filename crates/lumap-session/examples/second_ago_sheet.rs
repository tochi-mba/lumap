//! Draws the room effect *A second ago* in a drawn room with drawn people, to look at with your
//! own eyes, and says how long a frame took.
//!
//! ```text
//! cargo run --release -p lumap-session --features test-sandbox --example second_ago_sheet -- \
//!     C:/some/folder [idle one two still child none lamp three moment beat pool scanned]
//! ```

use anyhow::{Context, Result};
use lumap_core::project::RoomEffect;
use lumap_session::room_stage::{Run, Scene, Stage};
use lumap_vision::room_fields::{Field, Layers, RoomFields};
use lumap_vision::room_fx::{Lamp, LightDrive, SecondAgo};
use lumap_vision::{Gray, Rgba};
use std::path::Path;
use std::time::Instant;

const W: u32 = 960;
const H: u32 = 540;
const FPS: f64 = 30.0;
/// The camera's pace, and how late it is.
const CAMERA: f64 = 15.0;
const LATE: f64 = 0.12;

/// A door with two panels, a picture, a shelf, a wardrobe with two doors, and drawers.
fn room() -> RoomFields {
    let mut edges = Gray::new(W, H);
    let mut line = |x0: u32, y0: u32, x1: u32, y1: u32| {
        for y in y0..=y1 {
            for x in x0..=x1 {
                edges.set(x, y, 255);
            }
        }
    };
    for (x0, y0, x1, y1) in [
        (80, 100, 232, 539),
        (102, 124, 210, 300),
        (102, 322, 210, 500),
        (300, 96, 432, 190),
        (312, 108, 420, 178),
        (292, 262, 508, 274),
        (560, 84, 824, 512),
        (560, 470, 824, 512),
        (330, 410, 500, 539),
        (674, 280, 682, 310),
        (702, 280, 710, 310),
    ] {
        line(x0, y0, x1, y0);
        line(x0, y1, x1, y1);
        line(x0, y0, x0, y1);
        line(x1, y0, x1, y1);
    }
    line(692, 84, 692, 470);
    line(330, 452, 500, 452);
    line(330, 495, 500, 495);
    for (x0, x1) in [(0, 80), (232, 330), (500, 560), (824, 959)] {
        line(x0, 528, x1, 528);
    }
    RoomFields::compute(&Layers {
        size: (W, H),
        edges: &edges,
        off_wall: &Field::new(W, H),
        steps: &Gray::new(W, H),
        unreached: &Gray::new(W, H),
        features: &[],
        photo: &Rgba::default(),
        blur: None,
        projector_per_px: 3.0,
        reach: None,
    })
}

/// One drawn person: where they stand, how tall they are, whether they wave.
#[derive(Clone, Copy)]
struct Person {
    x: f32,
    foot: f32,
    tall: f32,
    waves: bool,
    /// How far they walk to each side.
    walks: f32,
}

const ONE: Person = Person {
    x: 415.0,
    foot: 560.0,
    tall: 330.0,
    waves: true,
    walks: 0.0,
};

/// Fills a thick line with round ends.
fn limb(mask: &mut Gray, a: (f32, f32), b: (f32, f32), wide: f32) {
    let r = wide * 0.5;
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let long = (dx * dx + dy * dy).max(1e-3);
    let range = |p: f32, q: f32, most: u32| {
        let to = (p.max(q) + r + 1.0).clamp(0.0, most as f32) as u32;
        ((p.min(q) - r).max(0.0) as u32).min(to)..to
    };
    for y in range(a.1, b.1, H) {
        for x in range(a.0, b.0, W) {
            let (px, py) = (x as f32 + 0.5 - a.0, y as f32 + 0.5 - a.1);
            let k = ((px * dx + py * dy) / long).clamp(0.0, 1.0);
            if (px - dx * k).hypot(py - dy * k) <= r {
                mask.set(x, y, 255);
            }
        }
    }
}

impl Person {
    fn draw(&self, mask: &mut Gray, t: f32) {
        let s = self.tall / 330.0;
        let head = self.foot - self.tall;
        let foot = self.x + self.walks * (t * 0.7).sin();
        let x = foot + 6.0 * s * (t * 1.5).sin();
        let at = |dx: f32, dy: f32| (x + dx * s, head + dy * s);
        let from =
            |p: (f32, f32), long: f32, a: f32| (p.0 + long * s * a.cos(), p.1 + long * s * a.sin());
        limb(mask, at(0.0, 22.0), at(0.0, 32.0), 44.0 * s);
        limb(mask, at(0.0, 45.0), at(0.0, 70.0), 20.0 * s);
        limb(mask, at(-32.0, 82.0), at(32.0, 82.0), 24.0 * s);
        for dx in [-20.0, -8.0, 8.0, 20.0] {
            limb(mask, at(dx * 1.2, 90.0), at(dx * 0.8, 185.0), 30.0 * s);
        }
        for side in [-1.0, 1.0] {
            limb(
                mask,
                at(side * 16.0, 185.0),
                at(side * 18.0, 258.0),
                27.0 * s,
            );
            let low = (foot + side * 22.0 * s, self.foot);
            limb(mask, at(side * 18.0, 258.0), low, 27.0 * s);
        }
        let swing = (t * std::f32::consts::TAU * 0.75).sin();
        let (upper, lower) = if self.waves {
            let a = -1.15 + 0.75 * swing;
            (a * 0.6, a - 0.5)
        } else {
            (1.35, 1.45)
        };
        let elbow = from(at(40.0, 82.0), 62.0, upper);
        limb(mask, at(38.0, 82.0), elbow, 17.0 * s);
        limb(mask, elbow, from(elbow, 66.0, lower), 17.0 * s);
        let b = 2.0
            + if self.waves {
                0.35 * (t * 2.1).sin()
            } else {
                0.0
            };
        let elbow = from(at(-38.0, 82.0), 60.0, b);
        limb(mask, at(-38.0, 82.0), elbow, 17.0 * s);
        limb(mask, elbow, from(elbow, 58.0, b - 0.35), 17.0 * s);
    }
}

/// What a sheet shows.
struct Shot {
    people: Vec<Person>,
    /// How many of the lamps stand there.
    lamps: usize,
    beat: bool,
    /// When the big moment is asked for.
    call: Option<f64>,
    pool: bool,
    /// When somebody leaves, and when the camera stops.
    gone: f64,
    at: Vec<f64>,
}

impl Default for Shot {
    fn default() -> Self {
        Self {
            people: Vec::new(),
            lamps: 0,
            beat: false,
            call: None,
            pool: false,
            gone: f64::INFINITY,
            at: vec![6.0, 6.15, 6.3, 6.45, 6.6, 6.75, 6.9, 7.05],
        }
    }
}

fn shot(name: &str) -> Option<Shot> {
    let base = Shot::default();
    let slow = vec![4.0, 7.0, 10.0, 13.0, 16.0, 19.0];
    let one = vec![ONE];
    Some(match name {
        "idle" => Shot { at: slow, ..base },
        "none" => Shot {
            people: one,
            gone: 6.0,
            at: vec![5.8, 6.4, 6.9, 7.5, 8.2, 9.2, 10.5, 12.0],
            ..base
        },
        "one" => Shot {
            people: one,
            ..base
        },
        "two" => Shot {
            people: vec![
                Person { x: 250.0, ..ONE },
                Person {
                    x: 720.0,
                    tall: 300.0,
                    walks: 60.0,
                    ..ONE
                },
            ],
            ..base
        },
        "still" => Shot {
            people: vec![Person {
                waves: false,
                ..ONE
            }],
            at: vec![6.0, 9.0],
            ..base
        },
        "child" => Shot {
            people: vec![Person {
                tall: 190.0,
                x: 500.0,
                ..ONE
            }],
            at: vec![6.0, 6.3, 6.6, 6.9],
            ..base
        },
        "lamp" => Shot {
            lamps: 1,
            at: slow,
            ..base
        },
        "three" => Shot {
            lamps: 3,
            at: vec![6.1, 6.4, 6.8, 7.3, 8.1, 10.0],
            ..base
        },
        "wavelamps" => Shot {
            people: one,
            lamps: 3,
            at: vec![6.1, 6.4, 6.8, 7.3],
            ..base
        },
        "moment" => Shot {
            people: one,
            call: Some(6.0),
            at: vec![5.9, 6.2, 6.45, 7.0, 7.5, 8.2, 9.2, 11.0],
            ..base
        },
        "beat" => Shot {
            people: one,
            beat: true,
            at: vec![6.0, 6.1, 6.2, 6.3, 6.4, 6.5],
            ..base
        },
        "pool" => Shot {
            people: one,
            pool: true,
            at: vec![6.0, 6.5],
            ..base
        },
        _ => return None,
    })
}

fn lamps(count: usize, t: f64) -> impl Iterator<Item = Lamp> {
    let places = [
        ([190.0, 190.0], [1.0, 0.2, 0.12]),
        ([530.0, 330.0], [0.12, 1.0, 0.3]),
        ([790.0, 150.0], [0.2, 0.4, 1.0]),
    ];
    (0u8..)
        .zip(places)
        .take(count)
        .map(move |(number, (pos, rgb))| Lamp {
            number,
            pos,
            rgb,
            // Each is pulled every six seconds, two seconds after the last.
            trigger: (-(t - 2.0 * f64::from(number)).rem_euclid(6.0) / 0.25).exp() as f32,
            held: 0.0,
            shake: 0.0,
        })
}

/// Runs one sheet's film and saves it.
fn film(folder: &Path, fields: &RoomFields, name: &str, shot: &Shot) -> Result<String> {
    let mut effect = SecondAgo::new(fields, 31);
    let holds = effect.capacity();
    let backdrop = Gray::new(160, 90);
    let color = RoomEffect::SecondAgo.default_color();
    let (mut out, mut shots, mut took) = (Rgba::default(), Vec::new(), Vec::new());
    let mut mask = Gray::new(W, H);
    let mut seen = -1.0;
    for frame in 0..(shot.at.last().context("no moments")? * FPS) as u32 + 2 {
        let t = f64::from(frame) / FPS;
        // The camera is slower than the picture, and late.
        let tick = ((t - LATE) * CAMERA).floor();
        if tick > seen {
            seen = tick;
            mask.data.fill(0);
            let then = tick / CAMERA;
            for person in shot.people.iter().filter(|_| then < shot.gone) {
                person.draw(&mut mask, then as f32);
            }
        }
        let mut drive = LightDrive {
            color,
            people: Some(&mask),
            lamps: lamps(shot.lamps, t).collect(),
            t,
            dt: 1.0 / FPS,
            ..LightDrive::default()
        };
        if shot.beat {
            drive.raw_beat = (-(t % 0.5) / 0.15).exp() as f32;
            drive.audio = 0.6 * drive.raw_beat;
        }
        if shot
            .call
            .is_some_and(|at| (at..at + 1.0 / FPS).contains(&t))
        {
            drive.raw_beat = 1.001;
        }
        let started = Instant::now();
        effect.render(&mut out, fields, &drive, shot.pool.then_some(&backdrop));
        took.push(started.elapsed().as_secs_f64() * 1000.0);
        if shot.at.get(shots.len()).is_some_and(|at| t >= *at) {
            shots.push(out.clone());
        }
    }
    sheet(&shots).save(folder.join(format!("{name}.png")))?;
    took.sort_by(f64::total_cmp);
    Ok(format!(
        "{name}: {:.1} ms a frame, {:.1} ms at worst (19 in 20 under {:.1}); {} pieces, {} kB, {} kB at first",
        took[took.len() / 2],
        took[took.len() - 1],
        took[took.len() * 19 / 20],
        effect.pieces(),
        effect.capacity() / 1024,
        holds / 1024,
    ))
}

/// Lays the pictures out two across, over black as on a dark wall.
fn sheet(shots: &[Rgba]) -> image::RgbImage {
    let (w, h) = shots.first().map_or((1, 1), |s| (s.width, s.height));
    let down = (shots.len() as u32).div_ceil(2);
    let mut out = image::RgbImage::from_pixel(2 * w + 6, down * (h + 6) - 6, image::Rgb([60; 3]));
    for (i, shot) in (0u32..).zip(shots) {
        for (k, p) in (0u32..).zip(shot.data.chunks_exact(4)) {
            let lit = |c: u8| (u16::from(c) * u16::from(p[3]) / 255) as u8;
            let at = (i % 2 * (w + 6) + k % w, i / 2 * (h + 6) + k / w);
            out.put_pixel(at.0, at.1, image::Rgb([lit(p[0]), lit(p[1]), lit(p[2])]));
        }
    }
    out
}

#[allow(clippy::print_stdout)]
fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let folder = args.next().context("name a folder for the sheets")?;
    let folder = Path::new(&folder);
    std::fs::create_dir_all(folder)?;
    let mut names: Vec<String> = args.collect();
    if names.is_empty() {
        names = [
            "idle",
            "one",
            "two",
            "still",
            "child",
            "none",
            "lamp",
            "three",
            "wavelamps",
            "moment",
            "beat",
            "pool",
            "scanned",
        ]
        .map(String::from)
        .to_vec();
    }
    let fields = room();
    for name in &names {
        if name == "scanned" {
            // The same through a real scan's fields and the app's own way in.
            let stage = Stage::new();
            for scene in Scene::ALL {
                let mut run = Run::new(&stage, RoomEffect::SecondAgo, scene, None);
                let mut shots = Vec::new();
                for frame in 0..360 {
                    let drawn = run.next_frame();
                    if [90, 180, 270, 350].contains(&frame) {
                        shots.push(Rgba {
                            width: drawn.width,
                            height: drawn.height,
                            data: drawn.rgba,
                        });
                    }
                }
                sheet(&shots).save(folder.join(format!("scanned-{}.png", scene.name())))?;
            }
            println!("scanned: done");
            continue;
        }
        let shot = shot(name).with_context(|| format!("no sheet is called {name}"))?;
        println!("{}", film(folder, &fields, name, &shot)?);
    }
    Ok(())
}
