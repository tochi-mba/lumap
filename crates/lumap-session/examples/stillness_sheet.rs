//! Draws *Hold still* in a drawn room with drawn people, lamps and music to contact sheets, and
//! prints how long a frame took. Goes away once the effect is judged.
//!
//! ```text
//! cargo run --release -p lumap-session --features test-sandbox --example stillness_sheet -- \
//!     C:/some/folder [still family ...] [--size 960x540]
//! ```

use anyhow::{bail, Context, Result};
use lumap_core::project::RoomEffect;
use lumap_session::room::fields::fields_for;
use lumap_session::scan::{drawn_scan, ScanData};
use lumap_vision::room_fields::RoomFields;
use lumap_vision::room_fx::fx_kit::{sure_only, CALLED};
use lumap_vision::room_fx::stillness::{Sight, Stillness};
use lumap_vision::room_fx::{apply_clutter_mask, Drive, Lamp};
use lumap_vision::testroom::DrawnRoom;
use lumap_vision::{Gray, Rgba};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

const FPS: f64 = 30.0;

/// Every scene, and the moments on its sheet in seconds.
const SCENES: &[(&str, &[f64])] = &[
    ("still", &[1.0, 3.0, 6.0, 12.0, 20.0, 20.9, 21.6, 23.5]),
    ("family", &[3.0, 8.0, 9.5, 11.0, 16.0, 24.0]),
    ("empty", &[2.0, 10.0, 24.0, 50.0]),
    ("nocamera", &[1.0, 4.0, 15.0, 40.0]),
    ("beat", &[1.0, 3.0, 8.0, 20.0]),
    ("lamps", &[2.0, 6.0, 11.9, 12.4, 13.5, 17.0]),
    ("moment", &[11.9, 12.3, 12.7, 12.95, 13.4, 14.5, 17.0, 22.0]),
    ("blankwall", &[2.0, 8.0, 20.0, 21.5]),
    ("frozen", &[9.9, 14.0, 18.0, 24.0, 45.0, 60.0]),
    ("evening", &[60.0, 300.0, 900.0, 1200.0]),
];

/// A drawn person: capsules from `a` to `b`, in a figure 420 high standing on its feet.
type Limb = ([f64; 2], [f64; 2], f64);

/// Puts a person into `mask`: feet at `x` (a share of the width), `k` as tall as an adult,
/// breathing at `t`, one arm waving when `wave` says how far through it is.
fn person(mask: &mut Gray, x: f64, k: f64, t: f64, wave: Option<f64>) {
    let (w, h) = (f64::from(mask.width), f64::from(mask.height));
    let breath = 1.2 * (t * 1.6).sin();
    let arm = wave.map_or(([76.0, 206.0], [68.0, 286.0]), |v| {
        let a = -0.75 - 0.65 * (v * std::f64::consts::TAU).sin();
        let elbow = [
            58.0 + 84.0 * (a * 0.6).cos(),
            134.0 + 84.0 * (a * 0.6).sin(),
        ];
        let hand = (a - 0.5).sin_cos();
        (
            elbow,
            [elbow[0] + 100.0 * hand.1, elbow[1] + 100.0 * hand.0],
        )
    });
    let limbs: [Limb; 11] = [
        ([0.0, 34.0], [0.0, 46.0], 29.0),
        ([0.0, 60.0], [0.0, 100.0], 14.0),
        ([-48.0 - breath, 122.0], [48.0 + breath, 122.0], 22.0),
        ([0.0, 125.0], [0.0, 260.0], 50.0 + breath),
        ([-22.0, 250.0], [-26.0, 420.0], 29.0),
        ([22.0, 250.0], [26.0, 420.0], 29.0),
        ([-58.0 - breath, 124.0], [-76.0, 206.0], 14.0),
        ([-76.0, 206.0], [-68.0, 286.0], 11.0),
        ([58.0 + breath, 124.0], arm.0, 14.0),
        (arm.0, arm.1, 11.0),
        (arm.1, arm.1, 15.0),
    ];
    let size = k * h / 540.0;
    let place = |p: [f64; 2]| [x * w + p[0] * size, h * 1.03 + (p[1] - 420.0) * size];
    for (a, b, r) in limbs {
        let (a, b, r) = (place(a), place(b), r * size);
        let d = [b[0] - a[0], b[1] - a[1]];
        let long = d[0] * d[0] + d[1] * d[1] + 1e-9;
        let from = |p: f64, q: f64| (p.min(q) - r).floor().max(0.0) as u32;
        let to = |p: f64, q: f64, n: u32| ((p.max(q) + r).ceil().max(0.0) as u32).min(n);
        for py in from(a[1], b[1])..to(a[1], b[1], mask.height) {
            for px in from(a[0], b[0])..to(a[0], b[0], mask.width) {
                let p = [f64::from(px) + 0.5 - a[0], f64::from(py) + 0.5 - a[1]];
                let u = ((p[0] * d[0] + p[1] * d[1]) / long).clamp(0.0, 1.0);
                if (p[0] - d[0] * u).hypot(p[1] - d[1] * u) < r {
                    mask.set(px, py, 255);
                }
            }
        }
    }
}

/// The people in `scene` at `t`, and what its camera is worth.
fn people(scene: &str, t: f64, (w, h): (u32, u32)) -> (Gray, Sight) {
    let mut mask = Gray::new(w, h);
    let wave = (20.0..21.6).contains(&t).then(|| (t - 20.0) / 0.8);
    match scene {
        "still" | "blankwall" => person(&mut mask, 0.45, 1.0, t, wave),
        "family" => {
            person(&mut mask, 0.28, 1.0, t, None);
            person(&mut mask, 0.45, 0.55, t * 1.3, None);
            if (8.0..12.0).contains(&t) {
                person(&mut mask, 1.1 - (t - 8.0) * 0.3, 0.95, t, None);
            }
        }
        "moment" | "evening" => person(&mut mask, 0.45, 1.0, t, None),
        "frozen" if t < 45.0 => person(&mut mask, 0.45, 1.0, t.min(10.0), None),
        "frozen" => person(&mut mask, 0.7, 1.0, t, None),
        "empty" => {}
        _ => return (mask, Sight::Blind),
    }
    let frozen = scene == "frozen" && (10.0..45.0).contains(&t);
    (mask, if frozen { Sight::Frozen } else { Sight::Live })
}

/// The lamps of `scene` at `t`: one, then two, then three; the first is shaken at 12 seconds
/// and the second carried off at 14.
fn lamps(scene: &str, t: f64, (w, h): (u32, u32)) -> Vec<Lamp> {
    if scene != "lamps" {
        return Vec::new();
    }
    let away = ((t - 14.0) * 0.12).clamp(0.0, 0.2);
    let all = [
        ([0.22, 0.4], [1.0, 0.15, 0.1], 0.0),
        ([0.55 + away, 0.6], [0.1, 1.0, 0.25], 2.0),
        ([0.82, 0.3], [0.2, 0.35, 1.0], 4.0),
    ];
    (0u8..)
        .zip(all)
        .filter(|(_, (_, _, from))| t >= *from)
        .map(|(number, (at, rgb, _))| Lamp {
            number,
            pos: [(at[0] * f64::from(w)) as f32, (at[1] * f64::from(h)) as f32],
            rgb,
            shake: f32::from(u8::from(number == 0 && (12.0..12.3).contains(&t))),
            ..Lamp::default()
        })
        .collect()
}

struct Shot {
    out: Rgba,
    people: Gray,
}

/// `shots` on one sheet, two across, over a wall that is all but dark: its edges can just be
/// seen, and the people as a darker shape.
fn sheet(shots: &[Shot], fields: &RoomFields, across: u32) -> image::RgbImage {
    let (w, h) = (fields.width, fields.height);
    let down = (shots.len() as u32).div_ceil(across);
    let size = (across * (w + 6) - 6, down * (h + 6) - 6);
    let mut sheet = image::RgbImage::from_pixel(size.0, size.1, image::Rgb([60; 3]));
    for (i, shot) in (0u32..).zip(shots) {
        for (k, p) in (0u32..).zip(shot.out.data.chunks_exact(4)) {
            let (x, y) = (k % w, k / w);
            let edge = u16::from(fields.edge_dt.get(x, y) < 0.8);
            let wall = if shot.people.get(x, y) > 0 {
                0
            } else {
                7 + 8 * edge
            };
            let lit = |c: u8| (u16::from(c) * u16::from(p[3]) / 255 + wall).min(255) as u8;
            let at = (i % across * (w + 6) + x, i / across * (h + 6) + y);
            sheet.put_pixel(at.0, at.1, image::Rgb([lit(p[0]), lit(p[1]), lit(p[2])]));
        }
    }
    sheet
}

#[allow(clippy::print_stdout)]
fn film(
    folder: &Path,
    scan: &Arc<ScanData>,
    scene: &str,
    at: &[f64],
    size: (u32, u32),
) -> Result<()> {
    let fields = sure_only(&fields_for(scan, size), &scan.features);
    let mut fx = Stillness::new(&fields, 0x5eed_0005);
    let mut out = Rgba::default();
    let (mut shots, mut took) = (Vec::new(), Vec::new());
    // A long evening goes by at a tenth of its frames.
    let fps = if scene == "evening" { 5.0 } else { FPS };
    let last = (at.last().copied().unwrap_or(0.0) * fps) as u32;
    let mut mask = (Gray::new(size.0, size.1), Sight::Blind);
    for frame in 0..=last {
        let t = f64::from(frame) / fps;
        // The camera sees ten pictures a second.
        if frame % 3 == 0 {
            mask = people(scene, t, size);
        }
        let mut drive = Drive::quiet(&fields, &mask.0, 0.75);
        drive.lamps = lamps(scene, t, size).into_iter().collect();
        if scene == "beat" {
            let beat = (-(t % 0.5) / 0.15).exp() as f32;
            (drive.raw_beat, drive.beat, drive.audio) = (beat, beat * 0.5, beat * 0.4 + 0.1);
        }
        if scene == "moment" && frame == (12.0 * fps) as u32 {
            drive.raw_beat = CALLED;
        }
        let started = Instant::now();
        fx.step(&drive, mask.1, (1.0 / fps) as f32, (1.0 / fps) as f32);
        fx.render(&mut out, RoomEffect::Stillness.default_color(), &drive);
        apply_clutter_mask(&mut out, &fields, true);
        took.push(started.elapsed().as_secs_f64() * 1000.0);
        if at.get(shots.len()).is_some_and(|m| t + 1e-6 >= *m) {
            println!(
                "{scene} {t:.1} s: {} flowers, {} petals, {:.1} ms",
                fx.flowers(),
                fx.petals(),
                took.last().copied().unwrap_or(0.0)
            );
            shots.push(Shot {
                out: out.clone(),
                people: mask.0.clone(),
            });
        }
    }
    sheet(&shots, &fields, 2).save(folder.join(format!("{scene}.png")))?;
    if let Some(i) = at.iter().position(|m| *m >= 20.0) {
        sheet(&shots[i..=i], &fields, 1).save(folder.join(format!("{scene}-one.png")))?;
    }
    took.sort_by(f64::total_cmp);
    let share = |s: f64| took[((took.len() - 1) as f64 * s) as usize];
    println!(
        "{scene}: {:.1} ms a frame, 19 in 20 under {:.1}, {:.1} at worst",
        share(0.5),
        share(0.95),
        share(1.0)
    );
    Ok(())
}

fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let folder = PathBuf::from(args.next().context("name a folder for the sheets")?);
    let (mut wanted, mut size) = (Vec::new(), (640, 360));
    while let Some(arg) = args.next() {
        if arg == "--size" {
            let text = args.next().context("--size needs a size")?;
            let (w, h) = text.split_once('x').context("a size is 960x540")?;
            size = (w.parse()?, h.parse()?);
        } else {
            wanted.push(arg);
        }
    }
    std::fs::create_dir_all(&folder)?;
    let scanned = |room: &DrawnRoom| Arc::new(drawn_scan("left", room.scan()));
    let (room, bare) = (
        scanned(&DrawnRoom::shelves(1.5)),
        scanned(&DrawnRoom::bare(1.5)),
    );
    let all = |name: &str| wanted.is_empty() || wanted.iter().any(|w| w == name);
    let mut drawn = 0;
    for (scene, at) in SCENES.iter().filter(|(name, _)| all(name)) {
        let scan = if *scene == "blankwall" { &bare } else { &room };
        film(&folder, scan, scene, at, size)?;
        drawn += 1;
    }
    if drawn == 0 {
        bail!("no scene is called that");
    }
    Ok(())
}
