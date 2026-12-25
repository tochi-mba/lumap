//! What lumap would tell a person about saved scans: how the view looked, the surfaces it
//! would offer, the places it calls good for text, the edges it vouches for, and how much of a
//! wrong corner "Snap to edges" puts right. Reads scan folders and prints one JSON line each,
//! so that a script can draw them.
//!
//! ```text
//! cargo run --release -p lumap-session --example advice_bench -- C:/scans/one C:/scans/two
//! ```
//!
//! A folder holds what a scan keeps (`scan.toml`, `cam2proj.png`, ...). With a `show.toml`
//! beside them its four-cornered surfaces are the answers to compare with.

#![allow(clippy::print_stdout, clippy::print_stderr)]
use anyhow::{anyhow, Result};
use lumap_core::geom::Vec2;
use lumap_core::project::{Project, Surface};
use lumap_core::warp::WarpKind;
use lumap_session::scan::surface::{self, seen, text_readability_score};
use lumap_session::scan::text_bands;
use lumap_session::scan::ScanData;
use serde_json::json;
use std::path::Path;

/// How far off the corners are put before "Snap to edges" is tried, projector pixels.
const OFF: [f64; 4] = [0.0, 6.0, 12.0, 24.0];
/// Tries at each distance.
const TRIES: u32 = 8;
/// The reach the app's menu gives "Snap to edges", camera pixels.
const REACH: f64 = 10.0;

/// A small repeatable generator: -1 to 1.
fn next(seed: &mut u32) -> f64 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 17;
    *seed ^= *seed << 5;
    f64::from(*seed) / f64::from(u32::MAX) * 2.0 - 1.0
}

fn corners(s: &Surface) -> Option<[Vec2; 4]> {
    match &s.warp {
        WarpKind::Quad(q) => Some(q.corners),
        WarpKind::Bezier(_) => None,
    }
}

/// The mean distance between two outlines' corners, projector pixels.
fn apart(a: &[Vec2; 4], b: &[Vec2; 4], size: (f64, f64)) -> f64 {
    (0..4)
        .map(|i| ((a[i].x - b[i].x) * size.0).hypot((a[i].y - b[i].y) * size.1))
        .sum::<f64>()
        / 4.0
}

fn snap_trial(scan: &ScanData, s: &Surface, right: &[Vec2; 4], size: (f64, f64)) -> Vec<String> {
    let mut seed = 0x9e37_79b9;
    OFF.iter()
        .map(|off| {
            let (mut before, mut after, mut moved) = (0.0, 0.0, 0);
            for _ in 0..TRIES {
                let mut bad = *right;
                for c in &mut bad {
                    c.x += next(&mut seed) * off / size.0;
                    c.y += next(&mut seed) * off / size.1;
                }
                let mut tried = s.clone();
                if let WarpKind::Quad(q) = &mut tried.warp {
                    q.corners = bad;
                }
                let start = apart(&bad, right, size);
                let end =
                    surface::snap_surface_to_edges(scan, &tried, Some(REACH)).map_or(start, |p| {
                        moved += 1;
                        apart(&p.corners.map(|[x, y]| Vec2::new(x, y)), right, size)
                    });
                before += start;
                after += end;
            }
            let n = f64::from(TRIES);
            format!("{:.1}>{:.1} ({moved}/{TRIES})", before / n, after / n)
        })
        .collect()
}

fn one(folder: &Path) -> Result<serde_json::Value> {
    let show = std::fs::read_to_string(folder.join("show.toml"))
        .ok()
        .and_then(|t| Project::from_toml(&t).ok());
    let projector = show
        .as_ref()
        .and_then(|p| p.outputs.first())
        .map_or("wall".to_string(), |o| o.id.clone());
    let scan = ScanData::load(&projector, folder).map_err(|e| anyhow!(e))?;
    let size = (f64::from(scan.map.proj_w), f64::from(scan.map.proj_h));
    let framing = lumap_vision::framing::check(&scan.white, &scan.black);
    let burnt = scan
        .white
        .data
        .iter()
        .zip(&framing.footprint.data)
        .filter(|(w, f)| **f > 0 && **w >= 250)
        .count();
    let lit = framing.footprint.data.iter().filter(|f| **f > 0).count();
    let found: Vec<_> = scan
        .found
        .iter()
        .enumerate()
        .map(|(i, f)| {
            json!({"kind": format!("{:?}", f.kind), "score": f.score,
                   "stretch": scan.stretch.get(i).copied().flatten(),
                   "points": f.points.iter().map(|p| [p.x, p.y]).collect::<Vec<_>>()})
        })
        .collect();
    let bands: Vec<_> = text_bands::find(&scan, &[], None, &|_| None, 48)
        .places
        .iter()
        .map(|b| json!({"corners": b.corners.map(|p| [p.x, p.y]), "words": b.words}))
        .collect();
    let edges: Vec<_> = scan
        .features
        .iter()
        .map(|f| {
            json!({"name": f.name, "sure": f.sure, "dark": f.keep_dark, "score": f.score,
                   "why": f.why.say(), "points": f.outline.iter().map(|p| [p.x, p.y]).collect::<Vec<_>>()})
        })
        .collect();
    let surfaces: Vec<_> = show
        .iter()
        .flat_map(|p| &p.surfaces)
        .filter(|s| s.output == projector)
        .filter_map(|s| {
            let c = corners(s)?;
            let text = seen(&scan, s).map(|v| text_readability_score(&v));
            Some(
                json!({"id": s.id, "corners": c.map(|p| [p.x * size.0, p.y * size.1]),
                        "text": text, "snap": snap_trial(&scan, s, &c, size)}),
            )
        })
        .collect();
    Ok(json!({
        "folder": folder.file_name().map(|n| n.to_string_lossy().into_owned()),
        "problems": framing.problems.iter().map(|p| format!("{p:?}")).collect::<Vec<_>>(),
        "fills": framing.coverage, "room_light": framing.room_light,
        "burnt": burnt as f64 / lit.max(1) as f64,
        "found": found, "bands": bands, "edges": edges, "surfaces": surfaces,
    }))
}

fn main() -> Result<()> {
    for folder in std::env::args().skip(1) {
        println!("{}", one(Path::new(&folder))?);
    }
    Ok(())
}
