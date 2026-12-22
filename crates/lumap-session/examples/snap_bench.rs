//! "Snap to edges" before and after on saved scans with a mapped show: how far the corners are
//! from the show's own when they start 0, 4, 9, 19 and 40 projector pixels off. Numbers only.
//!
//! ```text
//! snap_bench C:/scans/one C:/scans/two
//! ```
#![allow(clippy::print_stdout)]

use anyhow::{anyhow, Context, Result};
use lumap_core::geom::Vec2;
use lumap_core::project::{Project, Surface};
use lumap_core::warp::WarpKind;
use lumap_session::scan::{surface::snap_surface_to_edges, ScanData};
use lumap_vision::outline::{snap_outline, Step};
use std::path::Path;

const OFF: [f64; 5] = [0.0, 4.0, 9.0, 19.0, 40.0];
const TRIES: u32 = 4;

/// A small repeatable generator: 0 to 1.
fn next(seed: &mut u32) -> f64 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 17;
    *seed ^= *seed << 5;
    f64::from(*seed) / f64::from(u32::MAX)
}

fn apart(a: &[Vec2; 4], b: &[Vec2; 4]) -> f64 {
    a.iter().zip(b).map(|(a, b)| a.distance(*b)).sum::<f64>() / 4.0
}

/// The rule before this change, reach 10 camera pixels: the strongest edge, one shift a side.
fn old(scan: &ScanData, at: [Vec2; 4]) -> Option<[Vec2; 4]> {
    let (plane, seen, _) = lumap_vision::square::seen(&scan.map, at)?;
    let white = lumap_vision::Rgba::from_gray(&scan.white);
    let found = snap_outline(&white, &seen, 10.0, Step::Either);
    if found.found == 0 {
        return None;
    }
    let area: f64 = (0..4).map(|i| seen[i].cross(seen[(i + 1) % 4])).sum();
    let sides: Vec<(Vec2, Vec2)> = (0..4)
        .map(|i| {
            let d = seen[(i + 1) % 4] - seen[i];
            let len = d.length();
            let out = Vec2::new(d.y, -d.x).scale(area.signum() / len);
            let mut offs: Vec<f64> = Vec::new();
            for q in &found.points {
                let near = |k: usize| {
                    let e = seen[(k + 1) % 4] - seen[k];
                    let t = (*q - seen[k]).dot(e) / e.dot(e);
                    let off = (*q - seen[k]).cross(e).abs() / e.length();
                    ((0.12..=0.88).contains(&t) && off <= 11.0).then_some(off)
                };
                let Some(mine) = near(i) else { continue };
                if (0..4).filter_map(near).all(|o| o >= mine) {
                    offs.push((*q - seen[i]).dot(out));
                }
            }
            offs.sort_by(f64::total_cmp);
            let shift = offs.get(offs.len() / 2).copied().unwrap_or(0.0);
            (seen[i] + out.scale(shift), d)
        })
        .collect();
    let mut new = at;
    for (i, corner) in new.iter_mut().enumerate() {
        let ((p, d), (q, e)) = (sides[(i + 3) % 4], sides[i]);
        let t = (q - p).cross(e) / d.cross(e);
        *corner = plane.map(p + d.scale(t)).filter(|c| c.is_finite())?;
    }
    Some(new)
}

fn corners(s: &Surface) -> Option<[Vec2; 4]> {
    match &s.warp {
        WarpKind::Quad(q) => Some(q.corners),
        WarpKind::Bezier(_) => None,
    }
}

fn middle(v: &mut [f64]) -> f64 {
    v.sort_by(f64::total_cmp);
    v.get(v.len() / 2).copied().unwrap_or(f64::NAN)
}

fn one(folder: &Path) -> Result<()> {
    let text = std::fs::read_to_string(folder.join("show.toml")).context("no show.toml")?;
    let show = Project::from_toml(&text).context("show.toml does not load")?;
    let projector = show.outputs.first().context("no projector")?.id.clone();
    let scan = ScanData::load(&projector, folder).map_err(|e| anyhow!(e))?;
    let (w, h) = (f64::from(scan.map.proj_w), f64::from(scan.map.proj_h));
    let px = |c: [Vec2; 4]| c.map(|p| Vec2::new(p.x * w, p.y * h));
    println!("  off  start    old    new   (medians; worst new; worse by 1 px; closer by a fifth)");
    for off in OFF {
        let mut seed = 0x9e37_79b9;
        let (mut start, mut was, mut now) = (Vec::new(), Vec::new(), Vec::new());
        let (mut worse, mut closer) = (0, 0);
        for s in show.surfaces.iter().filter(|s| s.output == projector) {
            let Some(right) = corners(s) else { continue };
            for _ in 0..if off > 0.0 { TRIES } else { 1 } {
                let rough = right.map(|c| {
                    let turn = next(&mut seed) * std::f64::consts::TAU;
                    c + Vec2::new(turn.cos() * off / w, turn.sin() * off / h)
                });
                let mut tried = s.clone();
                if let WarpKind::Quad(q) = &mut tried.warp {
                    q.corners = rough;
                }
                let truth = px(right);
                let from = apart(&px(rough), &truth);
                let new = snap_surface_to_edges(&scan, &tried, None).map_or(from, |n| {
                    apart(&px(n.corners.map(|[x, y]| Vec2::new(x, y))), &truth)
                });
                start.push(from);
                was.push(old(&scan, px(rough)).map_or(from, |o| apart(&o, &truth)));
                now.push(new);
                worse += u32::from(new > from + 1.0);
                closer += u32::from(off > 0.0 && new < from * 0.8);
                if off <= 0.0 {
                    let said = snap_surface_to_edges(&scan, &tried, None).map(|n| n.words());
                    println!("  {}: {new:.1} px, {}", s.id, said.unwrap_or_default());
                }
            }
        }
        let (n, far) = (now.len(), now.iter().copied().fold(0.0, f64::max));
        println!(
            "{off:5.0} {:6.1} {:6.1} {:6.1}   {far:.1}; {worse}/{n}; {closer}/{n}",
            middle(&mut start),
            middle(&mut was),
            middle(&mut now)
        );
    }
    Ok(())
}

fn main() {
    for folder in std::env::args().skip(1) {
        println!("{folder}");
        if let Err(why) = one(Path::new(&folder)) {
            println!("  skipped: {why:#}");
        }
    }
}
