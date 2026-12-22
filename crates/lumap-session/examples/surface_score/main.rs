//! Scores the surfaces a scan offers against surfaces somebody mapped by hand, and says at which
//! step of the finder each missing one was lost. It changes nothing and holds no photo.
//!
//! ```text
//! cargo run --release -p lumap-session --example surface_score -- \
//!     SCAN_FOLDER [--key show.toml] [--skip id,id] [--picture out.png] [--lines] [--closed] [--most N]
//! cargo run --release -p lumap-session --example surface_score -- --bench 40 [--clean] [--each]
//! ```
//!
//! A scan folder is read by `ScanData::load`, as the app does it, so what is scored is what a
//! person is offered. The key is a show whose four-corner surfaces were put on the real edges.
//! `--bench` follows every wanted face of the drawn rooms (`lumap_vision::scan_bench`) through
//! the same steps. `--lines` and `--closed` score an experiment instead of the finder (see the
//! modules of those names), both together what either gives. Keep a scan of a real home, and any picture of it, out of the repository.
#![allow(clippy::print_stdout)]

mod bench;
mod closed;
mod lines;
mod shape;
mod steps;

use anyhow::{bail, Context, Result};
use lumap_core::geom::{Homography, Vec2};
use lumap_core::project::Project;
use lumap_core::warp::WarpKind;
use lumap_session::scan::ScanData;
use lumap_vision::correspondence::Correspondence;
use lumap_vision::homography::{self, RansacSettings};
use lumap_vision::{facets, find, Gray, Rgba};
use shape::{corner_miss, inside, share, side_miss};
use std::path::{Path, PathBuf};

/// A surface somebody mapped by hand, in projector pixels.
struct Key {
    name: String,
    corners: [Vec2; 4],
}

struct Asked {
    folder: PathBuf,
    key: Option<PathBuf>,
    skip: Vec<String>,
    picture: Option<PathBuf>,
    lines: bool,
    closed: bool,
    most: usize,
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|a| a == "--bench") {
        let rooms = args.get(1).and_then(|n| n.parse().ok()).unwrap_or(40);
        let has = |flag: &str| args.iter().any(|a| a == flag);
        bench::run(rooms, has("--clean"), has("--each"));
        return Ok(());
    }
    let asked = asked(&args)?;
    let mut scan = ScanData::load("projector", &asked.folder).map_err(anyhow::Error::msg)?;
    let color = image::open(asked.folder.join("camera.png"))?.into_rgba8();
    let color = Rgba {
        width: color.width(),
        height: color.height(),
        data: color.into_raw(),
    };
    let keys = match &asked.key {
        Some(file) => keys(file, &asked.skip, &scan)?,
        None => Vec::new(),
    };
    println!("== {}", asked.folder.display());
    if asked.lines || asked.closed {
        println!("(an experiment: not what the app offers)");
        let grey = Gray::from_rgba(&color);
        let photos = [&grey, &scan.black];
        // Where nothing was read, the nearest bridged reading: the projector pixel whose place
        // in the camera's picture is closest.
        let map = &scan.map;
        let bridged = |c: Vec2| {
            let mut best = (4.0, None);
            for y in (0..map.proj_h).step_by(2) {
                for x in (0..map.proj_w).step_by(2) {
                    if let Some(p) = map.get(x, y) {
                        let d = p.distance(c);
                        if d < best.0 {
                            best = (d, Some(Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5)));
                        }
                    }
                }
            }
            best.1
        };
        let mut found = Vec::new();
        if asked.lines {
            found.extend(lines::offered(&photos, &scan.corr, asked.most, &bridged));
        }
        if asked.closed {
            for s in closed::offered(&photos, &scan.corr, asked.most, &bridged) {
                if !found
                    .iter()
                    .any(|f: &find::Suggestion| share(&f.points, &s.points) > 0.75)
                {
                    found.push(s);
                }
            }
        }
        scan.stretch = vec![None; found.len()];
        scan.found = found;
    }
    readings(&scan.corr);
    offered(&scan, &keys);
    if !keys.is_empty() {
        scored(&scan, &keys);
    }
    lost(&scan, &color, &keys);
    planes(&scan, &keys);
    model(&scan);
    if let Some(file) = &asked.picture {
        picture(&scan, &keys, file)?;
    }
    Ok(())
}

fn asked(args: &[String]) -> Result<Asked> {
    let mut out = Asked {
        folder: PathBuf::new(),
        key: None,
        skip: Vec::new(),
        picture: None,
        lines: false,
        closed: false,
        most: 12,
    };
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        let mut next = || args.next().with_context(|| format!("{arg} needs a value"));
        match arg.as_str() {
            "--key" => out.key = Some(next()?.into()),
            "--skip" => out.skip = next()?.split(',').map(str::to_string).collect(),
            "--picture" => out.picture = Some(next()?.into()),
            "--lines" => out.lines = true,
            "--closed" => out.closed = true,
            "--most" => out.most = next()?.parse()?,
            _ => out.folder = arg.into(),
        }
    }
    if out.folder.as_os_str().is_empty() {
        bail!("name a scan folder, or --bench ROOMS");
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
        let whole = lumap_vision::features::polygon_area(&corners) > 0.95 * size.x * size.y;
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

/// How much of the camera's picture was read, and how finely.
fn readings(corr: &Correspondence) {
    let read: Vec<usize> = (0..corr.proj.len())
        .filter(|&i| corr.proj[i][0].is_finite())
        .collect();
    let mut bands = [0usize; 12];
    for &i in &read {
        bands[usize::from(corr.band(i)).min(11)] += 1;
    }
    let all = read.len().max(1) as f64;
    println!(
        "camera {}x{}, {:.1} % of its pixels read; by unread fine stripes:",
        corr.cam_w,
        corr.cam_h,
        100.0 * all / corr.proj.len().max(1) as f64
    );
    for (band, n) in bands.iter().enumerate().filter(|b| *b.1 > 0) {
        println!("  {band:>2}: {:5.1} %", 100.0 * *n as f64 / all);
    }
}

fn offered(scan: &ScanData, keys: &[Key]) {
    println!("\noffered, in order:");
    for (i, s) in scan.found.iter().enumerate() {
        let near = keys
            .iter()
            .map(|k| (share(&k.corners, &s.points), k.name.as_str()))
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .unwrap_or((0.0, "-"));
        let area = lumap_vision::features::polygon_area(&s.points);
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
fn best(found: &[find::Suggestion], key: &[Vec2]) -> Option<(usize, f64)> {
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
            .map(|s| {
                format!(
                    "{:4.0}",
                    side_miss(k.corners[s], k.corners[(s + 1) % 4], points)
                )
            })
            .collect();
        let corners: Vec<String> = k
            .corners
            .iter()
            .map(|c| format!("{:4.0}", corner_miss(*c, points)))
            .collect();
        if how >= 0.5 {
            used.push(i);
        }
        println!(
            "{:<34} {} share {how:.2} by no. {:>2}  top,right,bottom,left {}  corners {}",
            k.name,
            if how >= 0.7 {
                "found "
            } else if how >= 0.5 {
                "poor  "
            } else {
                "MISSED"
            },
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

/// The camera's pixels whose readings land in `area`, with their bands.
fn pairs_in(corr: &Correspondence, area: &[Vec2]) -> Vec<(Vec2, Vec2, u8)> {
    let mut out = Vec::new();
    for y in 0..corr.cam_h {
        for x in 0..corr.cam_w {
            if let Some(p) = corr.get(x, y).filter(|p| inside(*p, area)) {
                let band = corr.band((y * corr.cam_w + x) as usize);
                out.push((Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5), p, band));
            }
        }
    }
    out
}

/// One plane through readings, each trusted by how finely it was read.
fn plane(pairs: &[(Vec2, Vec2, u8)], limit: f64) -> Option<(Homography, Vec<bool>)> {
    let every = pairs.len().div_ceil(1500).max(1);
    let some: Vec<_> = pairs.iter().step_by(every).copied().collect();
    let points: Vec<(Vec2, Vec2)> = some.iter().map(|p| (p.0, p.1)).collect();
    let weights: Vec<f64> = some
        .iter()
        .map(|p| Correspondence::band_weight(p.2))
        .collect();
    let limits: Vec<f64> = some.iter().map(|p| allowed(p.2, limit)).collect();
    let settings = RansacSettings {
        threshold: limit,
        iterations: 600,
        seed: 7,
    };
    let (map, _) = homography::ransac_weighted(&points, &weights, &limits, &settings)?;
    let fits = pairs
        .iter()
        .map(|p| {
            map.map(p.0)
                .is_some_and(|q| q.distance(p.1) <= allowed(p.2, limit))
        })
        .collect();
    Some((map, fits))
}

fn allowed(band: u8, limit: f64) -> f64 {
    if band == 0 {
        limit
    } else {
        limit.max(Correspondence::band_width(band) * 0.75)
    }
}

/// The key's surface in the camera's picture, and what carried it there: its own readings, or
/// where it has too few, those just around it, or the bridged map.
fn on_camera(scan: &ScanData, key: &Key) -> Option<([Vec2; 4], &'static str)> {
    let centre = key.corners.iter().fold(Vec2::ZERO, |a, &c| a + c) * 0.25;
    for (grow, how) in [
        (1.0, ""),
        (1.3, " (placed by readings around it)"),
        (1.7, " (placed by readings around it)"),
        (2.2, " (placed by readings well around it)"),
    ] {
        let area = key.corners.map(|c| centre + (c - centre) * grow);
        let pairs = pairs_in(&scan.corr, &area);
        let carried = plane(&pairs, 6.0)
            .filter(|_| pairs.len() >= 200)
            .and_then(|(map, _)| {
                let c: Vec<Vec2> = key.corners.iter().filter_map(|p| map.unmap(*p)).collect();
                <[Vec2; 4]>::try_from(c).ok()
            });
        if let Some(c) = carried {
            return Some((c, how));
        }
    }
    let c: Vec<Vec2> = key
        .corners
        .iter()
        .filter_map(|p| scan.map.sample(*p))
        .collect();
    <[Vec2; 4]>::try_from(c)
        .ok()
        .map(|c| (c, " (placed by bridged readings)"))
}

fn lost(scan: &ScanData, color: &Rgba, keys: &[Key]) {
    let made = steps::Made::new(color, &scan.corr);
    made.say();
    if keys.is_empty() {
        return;
    }
    println!("\nhow much of each a step of the finder still has (1 is all of it):");
    println!("{}", steps::HEAD);
    for k in keys {
        let Some((camera, how)) = on_camera(scan, k) else {
            println!("{:<34} not in the camera's sight", k.name);
            continue;
        };
        let row = made.follow(&camera, &k.corners, &scan.found);
        println!("{:<34} {row}{how}", k.name);
    }
}

/// Planes taken one after another, the one with most readings first.
fn planes(scan: &ScanData, keys: &[Key]) {
    println!("\nplanes: share of all readings each holds, taken one after another");
    let corr = scan.corr.clean();
    let whole = [
        Vec2::ZERO,
        Vec2::new(f64::from(corr.proj_w), 0.0),
        Vec2::new(f64::from(corr.proj_w), f64::from(corr.proj_h)),
        Vec2::new(0.0, f64::from(corr.proj_h)),
    ];
    let all = pairs_in(&corr, &whole);
    for limit in [2.0, 11.5] {
        let mut left = all.clone();
        let mut shares = Vec::new();
        while shares.len() < 14 && left.len() * 50 > all.len() {
            let Some((_, fits)) = plane(&left, limit) else {
                break;
            };
            let on = fits.iter().filter(|f| **f).count();
            if on * 100 < all.len() {
                break;
            }
            shares.push(100.0 * on as f64 / all.len() as f64);
            let mut fit = fits.iter();
            left.retain(|_| !fit.next().copied().unwrap_or(false));
        }
        let said: Vec<String> = shares.iter().map(|s| format!("{s:.0}")).collect();
        println!(
            "  within {limit} px: {} % in {} planes",
            said.join(" + "),
            shares.len()
        );
    }
    for k in keys {
        let pairs = pairs_in(&scan.corr, &k.corners);
        let shipped: Vec<(Vec2, Vec2)> = pairs.iter().map(|p| (p.0, p.1)).collect();
        let now = facets::fit_plane_pairs(&shipped);
        let mut fair = plane(&pairs, 2.0).map_or((0.0, f64::NAN), |(map, fits)| {
            let on = fits.iter().filter(|f| **f).count() as f64;
            let mut miss: Vec<f64> = pairs
                .iter()
                .filter_map(|p| map.map(p.0).map(|q| q.distance(p.1)))
                .collect();
            miss.sort_by(f64::total_cmp);
            (on / pairs.len().max(1) as f64, miss[miss.len() / 2])
        });
        if pairs.is_empty() {
            fair = (0.0, f64::NAN);
        }
        println!(
            "  {:<34} readings {:>6}  today's fit holds {:3.0} % at {:4.1} px; weighed by stripe {:3.0} %, middle miss {:4.1} px",
            k.name,
            pairs.len(),
            100.0 * now.map_or(0.0, |p| p.share_fitting),
            now.map_or(f64::NAN, |p| p.error_px),
            100.0 * fair.0,
            fair.1
        );
    }
}

fn model(scan: &ScanData) {
    // Made now when the folder holds no `room.toml`; otherwise the one kept there.
    let model = scan.room_model();
    println!(
        "\nroom model: {} planes, {} faces from {} offered",
        model.plane.len(),
        model.face.len(),
        scan.found.len()
    );
    for p in &model.plane {
        println!(
            "  {} fits {:.0} % of {} readings, {:.1} px",
            p.id,
            100.0 * p.share_fitting,
            p.readings,
            p.error_px
        );
    }
    for f in &model.face {
        println!(
            "  {} on {}: {} ({}), sure {:.2}, {} sides, in {}",
            f.id,
            f.plane,
            f.name,
            f.kind,
            f.sure,
            f.line_loop.len(),
            f.parent.as_deref().unwrap_or("-")
        );
    }
}

/// The projector's view of the room, the key in white and what is offered in colour, the first
/// the greenest and the last the reddest.
fn picture(scan: &ScanData, keys: &[Key], file: &Path) -> Result<()> {
    let mut img = scan.photo.clone();
    for k in keys {
        shape::draw(&mut img, &k.corners, [255, 255, 255, 255], 2);
    }
    let n = scan.found.len().max(2) - 1;
    for (i, s) in scan.found.iter().enumerate() {
        let red = (255 * i / n) as u8;
        shape::draw(&mut img, &s.points, [red, 255 - red / 2, 40, 255], 1);
        shape::number(&mut img, s.points[0], i + 1);
    }
    image::RgbaImage::from_raw(img.width, img.height, img.data)
        .context("the picture has the wrong size")?
        .save(file)?;
    Ok(())
}
