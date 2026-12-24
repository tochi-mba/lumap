//! Says which flat faces lumap finds in a scan, how good each plane is, and which plane carries
//! the surfaces of a show; or scores them on drawn rooms whose planes are known. It changes
//! nothing and holds no photo.
//!
//! ```text
//! cargo run --release -p lumap-session --example planes -- \
//!     SCAN_FOLDER [--key show.toml] [--picture out.png]
//! cargo run --release -p lumap-session --example planes -- \
//!     --bench 12 [--first 1] [--small] [--clean]
//! ```
//!
//! A scan folder is read as the app reads it. The key is a show whose four-corner surfaces were
//! put on the real edges. The picture is the camera's photo with every plane in a colour of its
//! own, the faces' outlines in white and the lines they cross in in yellow. `--bench` draws
//! rooms (`lumap_vision::scan_bench`), full size unless `--small`, scans them and compares
//! today's patches of colour ("before") with the planes ("after"). Keep a scan of a real home,
//! and any picture of it, out of the repository.
#![allow(clippy::print_stdout, clippy::print_stderr)]
#![allow(clippy::print_stdout)]

mod bench;

use anyhow::{bail, Context, Result};
use lumap_core::geom::Vec2;
use lumap_session::scan::ScanData;
use lumap_vision::facets::{segment_with_planes, FacetSettings, Planes};
use lumap_vision::Rgba;
use std::path::{Path, PathBuf};
use std::time::Instant;

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let after = |flag: &str| {
        let at = args.iter().position(|a| a == flag)?;
        args.get(at + 1).cloned()
    };
    let has = |flag: &str| args.iter().any(|a| a == flag);
    if has("--bench") {
        let number = |flag: &str, or: u64| after(flag).and_then(|n| n.parse().ok()).unwrap_or(or);
        bench::run(&bench::Asked {
            rooms: number("--bench", 12),
            first: number("--first", 1),
            small: has("--small"),
            clean: has("--clean"),
        });
        return Ok(());
    }
    let Some(folder) = args.first().filter(|a| !a.starts_with("--")) else {
        bail!("name a scan folder, or --bench ROOMS");
    };
    scan(
        Path::new(folder),
        after("--key").map(PathBuf::from).as_deref(),
        after("--picture").map(PathBuf::from).as_deref(),
    )
}

fn scan(folder: &Path, key: Option<&Path>, out: Option<&Path>) -> Result<()> {
    let scan = ScanData::load("projector", folder).map_err(anyhow::Error::msg)?;
    let photo = image::open(folder.join("camera.png"))?.into_rgba8();
    let photo = Rgba {
        width: photo.width(),
        height: photo.height(),
        data: photo.into_raw(),
    };
    let read = scan.corr.proj.iter().filter(|p| p[0].is_finite()).count();
    println!(
        "camera {}x{}, {read} readings; the scan's own rule: {}",
        scan.corr.cam_w,
        scan.corr.cam_h,
        if scan.rule().is_some() { "yes" } else { "no" }
    );
    before(&photo, &scan);
    let started = Instant::now();
    let found = Planes::find(&scan.corr, scan.lens().as_ref(), scan.rule());
    let took = started.elapsed();
    let Some(planes) = found else {
        println!("no flat face found ({took:.2?})");
        return Ok(());
    };
    say(&planes);
    println!("found in {took:.2?}");
    if let Some(key) = key {
        surfaces(&planes, key, &scan)?;
    }
    if let Some(out) = out {
        picture(&planes, &photo, out)?;
    }
    Ok(())
}

/// What the colour patches give, as the room model asks for them.
fn before(photo: &Rgba, scan: &ScanData) {
    if photo.width != scan.corr.cam_w || photo.height != scan.corr.cam_h {
        return;
    }
    let settings = FacetSettings {
        min_area: f64::from(photo.width) * f64::from(photo.height) * 0.002,
        ..FacetSettings::default()
    };
    let patches = segment_with_planes(photo, Some(&scan.corr.proj), &settings);
    let flat = patches
        .iter()
        .filter(|p| p.plane.is_some_and(|q| q.share_fitting >= 0.9))
        .count();
    println!(
        "before: {} patches of colour, {flat} of them with a plane that holds 90 % of their readings",
        patches.len()
    );
    for p in &scan.room_model().plane {
        println!(
            "before: the room model's {} holds {:.0} % of {} readings, {:.1} px off",
            p.id,
            100.0 * p.share_fitting,
            p.readings,
            p.error_px
        );
    }
}

fn say(planes: &Planes) {
    println!(
        "after: {} planes hold {:.0} % of the readings; {} faces, {} bent things, {} crossings",
        planes.flat.len(),
        100.0 * planes.share,
        planes.faces.len(),
        planes.bent.len(),
        planes.crossings.len()
    );
    for (n, p) in planes.flat.iter().enumerate() {
        let faces: Vec<String> = planes
            .faces
            .iter()
            .filter(|f| f.plane == n)
            .map(|f| {
                format!(
                    "{:.0} px in {} sides, {:.0} % read",
                    f.area,
                    f.outline.len(),
                    100.0 * f.read
                )
            })
            .collect();
        println!(
            "  plane {n}: {:.0} % of its own area's readings, {} of them, {:.2} px off, corners to {:.1} px, sure {:.2}; faces: {}",
            100.0 * p.share,
            p.readings,
            p.error_px,
            p.corner_px,
            p.sure,
            faces.join("; ")
        );
    }
    for c in &planes.crossings {
        println!(
            "  planes {} and {} cross from ({:.1}, {:.1}) to ({:.1}, {:.1}), to {:.2} camera px",
            c.planes[0], c.planes[1], c.ends[0].x, c.ends[0].y, c.ends[1].x, c.ends[1].y, c.off_px
        );
    }
}

/// The plane under each four-corner surface of a show.
fn surfaces(planes: &Planes, key: &Path, scan: &ScanData) -> Result<()> {
    // Only the corners are wanted, so a show from another version still counts.
    let show: toml::Table = std::fs::read_to_string(key)?.parse()?;
    let list = show.get("surfaces").and_then(toml::Value::as_array);
    let number = |v: Option<&toml::Value>| {
        let v = v?;
        v.as_float().or(v.as_integer().map(|i| i as f64))
    };
    let (w, h) = (f64::from(scan.corr.proj_w), f64::from(scan.corr.proj_h));
    for s in list.context("the key has no surfaces")? {
        let corners = s
            .get("warp")
            .and_then(|w| w.get("corners"))
            .and_then(toml::Value::as_array);
        let corners: Option<Vec<Vec2>> = corners.and_then(|c| {
            c.iter()
                .map(|p| Some(Vec2::new(number(p.get("x"))? * w, number(p.get("y"))? * h)))
                .collect()
        });
        let name = s.get("id").and_then(toml::Value::as_str).unwrap_or("?");
        let Some(corners) = corners.filter(|c| c.len() == 4) else {
            continue;
        };
        match planes.carries_lit(&corners) {
            Some(c) => println!(
                "  {name:<34} plane {} ({:?}), {} readings of its own, {:.0} % on it, around {:.0} %, corners to {:.1} px, sure {:.2}",
                c.plane,
                c.from,
                c.readings,
                100.0 * c.share,
                100.0 * c.around,
                c.corner_px,
                c.sure
            ),
            None => println!("  {name:<34} no plane"),
        }
    }
    Ok(())
}

const COLOURS: [[u8; 3]; 10] = [
    [230, 60, 60],
    [60, 160, 240],
    [70, 200, 90],
    [240, 150, 40],
    [170, 90, 230],
    [40, 210, 200],
    [240, 90, 170],
    [160, 180, 40],
    [110, 110, 250],
    [200, 130, 90],
];

fn draw(img: &mut Rgba, a: Vec2, b: Vec2, colour: [u8; 4]) {
    let n = a.distance(b).ceil().max(1.0) as u32;
    for k in 0..=n {
        let p = a.lerp(b, f64::from(k) / f64::from(n));
        if p.x >= 0.0 && p.y >= 0.0 && p.x < f64::from(img.width) && p.y < f64::from(img.height) {
            img.set(p.x as u32, p.y as u32, colour);
        }
    }
}

fn picture(planes: &Planes, photo: &Rgba, out: &Path) -> Result<()> {
    let mut img = photo.clone();
    for y in 0..img.height {
        for x in 0..img.width {
            if let Some(n) = planes.at(x, y) {
                let i = (y * img.width + x) as usize * 4;
                for (v, c) in img.data[i..i + 3]
                    .iter_mut()
                    .zip(COLOURS[n % COLOURS.len()])
                {
                    *v = v.midpoint(c);
                }
            }
        }
    }
    let white = [255, 255, 255, 255];
    let outlines = planes.faces.iter().map(|f| &f.outline);
    for o in outlines.chain(planes.bent.iter().map(|b| &b.outline)) {
        for (i, a) in o.iter().enumerate() {
            draw(&mut img, *a, o[(i + 1) % o.len()], white);
        }
    }
    for c in &planes.crossings {
        draw(&mut img, c.ends[0], c.ends[1], [255, 230, 0, 255]);
    }
    image::RgbaImage::from_raw(img.width, img.height, img.data)
        .context("the picture has the wrong size")?
        .save(out)?;
    Ok(())
}
