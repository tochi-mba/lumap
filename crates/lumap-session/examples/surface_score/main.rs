//! Scores the surfaces a scan offers against surfaces somebody mapped by hand, and the finder on
//! drawn rooms whose faces are known. It changes nothing and holds no photo.
//!
//! ```text
//! cargo run --release -p lumap-session --example surface_score -- \
//!     SCAN_FOLDER [--key show.toml] [--skip id,id] [--picture out.png] [--shapes]
//! cargo run --release -p lumap-session --example surface_score -- \
//!     --bench FROM TO [--clean] [--size 1280x720] [--shapes]
//! ```
//!
//! A scan folder is read by `ScanData::load`, as the app does it, so what is scored is what a
//! person is offered. The key is a show whose four-corner surfaces were put on the real edges.
//! `--bench` scans the drawn rooms of `lumap_vision::scan_bench` with those seeds. `--shapes`
//! lists every shape the finder weighed with all it knows of it, to try other limits on. Keep a
//! scan of a real home, and any picture of it, out of the repository.
#![allow(clippy::print_stdout)]

mod bench;
mod shape;

use anyhow::{bail, Context, Result};
use lumap_core::geom::Vec2;
use lumap_core::project::Project;
use lumap_core::warp::WarpKind;
use lumap_session::scan::ScanData;
use lumap_vision::features::polygon_area;
use lumap_vision::find::{self, FindSettings, Scene, Suggestion};
use lumap_vision::reach::Reach;
use lumap_vision::Rgba;
use shape::{corner_miss, share, side_miss};
use std::path::{Path, PathBuf};
use std::time::Instant;

/// A surface somebody mapped by hand, in projector pixels.
struct Key {
    name: String,
    corners: [Vec2; 4],
}

#[derive(Default)]
struct Asked {
    folder: PathBuf,
    key: Option<PathBuf>,
    skip: Vec<String>,
    picture: Option<PathBuf>,
    shapes: bool,
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|a| a == "--bench") {
        return bench::run(&args[1..]);
    }
    let asked = asked(&args)?;
    let scan = ScanData::load("projector", &asked.folder).map_err(anyhow::Error::msg)?;
    let keys = match &asked.key {
        Some(file) => keys(file, &asked.skip, &scan)?,
        None => Vec::new(),
    };
    println!("== {}", asked.folder.display());
    offered(&scan, &keys);
    if !keys.is_empty() {
        scored(&scan, &keys);
    }
    measure(&scan, &asked, &keys)?;
    if let Some(file) = &asked.picture {
        picture(&scan, &keys, file)?;
    }
    Ok(())
}

fn asked(args: &[String]) -> Result<Asked> {
    let mut out = Asked::default();
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        let mut next = || args.next().with_context(|| format!("{arg} needs a value"));
        match arg.as_str() {
            "--key" => out.key = Some(next()?.into()),
            "--skip" => out.skip = next()?.split(',').map(str::to_string).collect(),
            "--picture" => out.picture = Some(next()?.into()),
            "--shapes" => out.shapes = true,
            _ => out.folder = arg.into(),
        }
    }
    if out.folder.as_os_str().is_empty() {
        bail!("name a scan folder, or --bench FROM TO");
    }
    Ok(out)
}

/// The four-corner surfaces of a show, each place once, without those that fill the picture.
fn keys(file: &Path, skip: &[String], scan: &ScanData) -> Result<Vec<Key>> {
    let text = std::fs::read_to_string(file)?;
    // Only the surfaces are wanted, so a show from another version still counts.
    let table: toml::Table = text.parse()?;
    let project: Option<Project> = toml::from_str(&text).ok();
    let size = Vec2::new(f64::from(scan.corr.proj_w), f64::from(scan.corr.proj_h));
    let mut out: Vec<Key> = Vec::new();
    let mut add = |name: &str, c: [Vec2; 4]| {
        let corners = c.map(|p| Vec2::new(p.x * size.x, p.y * size.y));
        let known = out.iter().any(|k| {
            k.corners
                .iter()
                .zip(&corners)
                .all(|(a, b)| a.distance(*b) < 1.0)
        });
        let whole = polygon_area(&corners) > 0.95 * size.x * size.y;
        if !known && !whole && !skip.iter().any(|s| name.contains(s.as_str())) {
            out.push(Key {
                name: name.to_string(),
                corners,
            });
        }
    };
    if let Some(p) = project {
        for s in &p.surfaces {
            if let WarpKind::Quad(q) = &s.warp {
                add(&s.id, q.corners);
            }
        }
        return Ok(out);
    }
    let surfaces = table.get("surfaces").and_then(toml::Value::as_array);
    for s in surfaces.context("the key has no surfaces")? {
        let number = |v: &toml::Value| v.as_float().or(v.as_integer().map(|i| i as f64));
        let corners: Option<Vec<Vec2>> = s
            .get("warp")
            .and_then(|w| w.get("corners"))
            .and_then(toml::Value::as_array)
            .map(|c| {
                c.iter()
                    .filter_map(|p| Some(Vec2::new(number(p.get("x")?)?, number(p.get("y")?)?)))
                    .collect()
            });
        let id = s.get("id").and_then(toml::Value::as_str).unwrap_or("?");
        if let Some(Ok(c)) = corners.map(<[Vec2; 4]>::try_from) {
            add(id, c);
        }
    }
    Ok(out)
}

fn offered(scan: &ScanData, keys: &[Key]) {
    println!(
        "\noffered, in order; the first {} are shown at once:",
        scan.found_first
    );
    if let Some(why) = scan.found_nothing {
        println!("nothing: {}", why.words());
    }
    for (i, s) in scan.found.iter().enumerate() {
        let near = keys
            .iter()
            .map(|k| (share(&k.corners, &s.points), k.name.as_str()))
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .unwrap_or((0.0, "-"));
        let area = polygon_area(&s.points);
        println!(
            "{:>2} {:<28} {:?} score {:.2} corners {:>2} area {:4.1} % stretch {} nearest {} {:.2}",
            i + 1,
            s.label,
            s.kind,
            s.score,
            s.points.len(),
            100.0 * area / f64::from(scan.corr.proj_w) / f64::from(scan.corr.proj_h),
            scan.stretch
                .get(i)
                .copied()
                .flatten()
                .map_or("-".into(), |v| format!("{v:.1}")),
            near.1,
            near.0
        );
    }
}

/// The offered surface that shares most with `key`: its place in the list and how much.
fn best(found: &[Suggestion], key: &[Vec2]) -> Option<(usize, f64)> {
    found
        .iter()
        .enumerate()
        .map(|(i, s)| (i, share(key, &s.points)))
        .max_by(|a, b| a.1.total_cmp(&b.1))
}

fn scored(scan: &ScanData, keys: &[Key]) {
    println!("\nagainst the key (projector pixels; a side is its worst place, a corner its nearest corner):");
    let mut used = Vec::new();
    for k in keys {
        let Some((i, how)) = best(&scan.found, &k.corners) else {
            println!("{:<34} nothing offered", k.name);
            continue;
        };
        let points = &scan.found[i].points;
        let sides: Vec<String> = (0..4)
            .map(|s| side_miss(k.corners[s], k.corners[(s + 1) % 4], points))
            .map(|miss| format!("{miss:4.0}"))
            .collect();
        let corners: Vec<String> = k
            .corners
            .iter()
            .map(|c| format!("{:4.0}", corner_miss(*c, points)))
            .collect();
        let word = match how {
            h if h >= 0.7 => "found ",
            h if h >= 0.5 => "poor  ",
            _ => "MISSED",
        };
        if how >= 0.5 {
            used.push(i);
        }
        println!(
            "{:<34} {word} share {how:.2} by no. {:>2}  top,right,bottom,left {}  corners {}",
            k.name,
            i + 1,
            sides.join(" "),
            corners.join(" ")
        );
    }
    used.sort_unstable();
    used.dedup();
    println!(
        "{} of {} offered stand for a surface of the key; {} do not",
        used.len(),
        scan.found.len(),
        scan.found.len() - used.len()
    );
}

/// Times the finder on the scan's own photos, and lists what it weighed when asked.
fn measure(scan: &ScanData, asked: &Asked, keys: &[Key]) -> Result<()> {
    let color = image::open(asked.folder.join("camera.png"))?.into_rgba8();
    let photo = Rgba {
        width: color.width(),
        height: color.height(),
        data: color.into_raw(),
    };
    let reach = Reach::of_scan(&scan.corr, &scan.map);
    let scene = Scene {
        photo: &photo,
        black: Some(&scan.black),
        map: &scan.corr,
        reach: Some(&reach),
    };
    let settings = FindSettings::default();
    let start = Instant::now();
    let again = find::in_scan(&scene, &settings);
    println!(
        "\nthe finder took {:.2} s for {} offers from a {}x{} photo",
        start.elapsed().as_secs_f64(),
        again.offers.len(),
        photo.width,
        photo.height
    );
    if asked.shapes {
        shape::list(
            "scan",
            &find::weigh(&scene, &settings),
            (scan.corr.proj_w, scan.corr.proj_h),
        );
        for k in keys {
            println!("KEY\tscan\t{}\t1\t{}", k.name, shape::places(&k.corners));
        }
    }
    Ok(())
}

/// The projector's view of the room, the key in white and what is offered in colour, the first
/// the greenest and the last the reddest.
fn picture(scan: &ScanData, keys: &[Key], file: &Path) -> Result<()> {
    let mut img = scan.photo.clone();
    for k in keys {
        shape::draw(&mut img, &k.corners, [255, 255, 255, 255], 2);
    }
    let n = scan.found.len().max(2) - 1;
    for (i, s) in scan.found.iter().enumerate().rev() {
        let red = (255 * i / n) as u8;
        shape::draw(&mut img, &s.points, [red, 255 - red / 2, 40, 255], 1);
        shape::number(&mut img, s.points[0], i + 1);
    }
    image::RgbaImage::from_raw(img.width, img.height, img.data)
        .context("the picture has the wrong size")?
        .save(file)?;
    Ok(())
}
