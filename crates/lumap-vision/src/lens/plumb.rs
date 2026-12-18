//! Plumb-line lens distortion estimator using long straight edges in the camera photo.

use super::{curv_se, search_1d, LensDistortion};
use crate::Gray;
use lumap_core::geom::Vec2;

pub(super) struct PlumbFit {
    pub(super) k1: f64,
    pub(super) error: f64,
    pub(super) spread_parts: usize,
}

fn extract_ridge_chains(g: &Gray) -> Vec<Vec<Vec2>> {
    let (w, h) = (g.width as usize, g.height as usize);
    if w < 32 || h < 32 || !g.is_consistent() {
        return Vec::new();
    }
    let sm = crate::features::blur(g, 1.0);
    let (gx, gy) = crate::features::sobel(&sm);
    let edge = crate::features::canny(&sm, 15.0, 45.0);
    let mag: Vec<f32> = gx.iter().zip(&gy).map(|(x, y)| x.hypot(*y)).collect();
    let way_at = |i: usize| {
        let m = mag[i].max(1e-6);
        [gx[i] / m, gy[i] / m]
    };
    let (mut used, mut chains, mut q) = (vec![false; w * h], Vec::new(), Vec::new());
    for seed in 0..w * h {
        if used[seed] || edge.data[seed] == 0 {
            continue;
        }
        q.clear();
        q.push(seed);
        used[seed] = true;
        let (mut idx, mut x0, mut x1, mut y0, mut y1, mut pts) =
            (0, f64::MAX, f64::MIN, f64::MAX, f64::MIN, Vec::new());
        while idx < q.len() {
            let cur = q[idx];
            idx += 1;
            let (cx, cy, cw, m) = (cur % w, cur / w, way_at(cur), mag[cur]);
            let (sx, sy) = (cw[0].round() as isize, cw[1].round() as isize);
            let bi = ((cy as isize - sy).clamp(0, h as isize - 1) as usize) * w
                + (cx as isize - sx).clamp(0, w as isize - 1) as usize;
            let ai = ((cy as isize + sy).clamp(0, h as isize - 1) as usize) * w
                + (cx as isize + sx).clamp(0, w as isize - 1) as usize;
            let (b, a) = (mag[bi], mag[ai]);
            let s = if b - 2.0 * m + a < -1e-6 {
                (0.5 * (b - a) / (b - 2.0 * m + a)).clamp(-0.5, 0.5)
            } else {
                0.0
            };
            let p = Vec2::new(
                cx as f64 + 0.5 + f64::from(cw[0] * s),
                cy as f64 + 0.5 + f64::from(cw[1] * s),
            );
            (x0, x1, y0, y1) = (x0.min(p.x), x1.max(p.x), y0.min(p.y), y1.max(p.y));
            pts.push(p);
            for yy in cy.saturating_sub(2)..=(cy + 2).min(h - 1) {
                for xx in cx.saturating_sub(2)..=(cx + 2).min(w - 1) {
                    let j = yy * w + xx;
                    let nw = way_at(j);
                    if !used[j] && edge.data[j] > 0 && nw[0] * cw[0] + nw[1] * cw[1] >= 0.92 {
                        used[j] = true;
                        q.push(j);
                    }
                }
            }
        }
        if pts.len() >= 100 && (x1 - x0).hypot(y1 - y0) >= 150.0 {
            chains.push(pts);
        }
    }
    chains
}

fn chain_line_rss_observed(pts: &[Vec2], lens: LensDistortion) -> f64 {
    let undist: Vec<Vec2> = pts.iter().map(|&p| lens.undistort(p)).collect();
    let m = undist
        .iter()
        .fold(Vec2::ZERO, |a, &p| a + p)
        .scale(1.0 / undist.len().max(1) as f64);
    let (mut xx, mut xy, mut yy) = (0.0, 0.0, 0.0);
    for &p in &undist {
        let d = p - m;
        (xx, xy, yy) = (xx + d.x * d.x, xy + d.x * d.y, yy + d.y * d.y);
    }
    let turn = 0.5 * (2.0 * xy).atan2(xx - yy);
    let nrm = Vec2::new(-turn.sin(), turn.cos());
    pts.iter()
        .zip(&undist)
        .map(|(&obs, &u)| {
            lens.distort(u - nrm.scale((u - m).dot(nrm)))
                .distance(obs)
                .powi(2)
        })
        .sum()
}

pub(super) fn fit_plumb_line(photo: &Gray, base: LensDistortion) -> Option<PlumbFit> {
    let ks = [-0.36, -0.24, -0.12, -0.04, 0.0, 0.04, 0.12, 0.24, 0.36];
    let ok = |ch: &Vec<Vec2>| {
        ks.iter()
            .map(|&k| (chain_line_rss_observed(ch, base.with_k1(k)) / ch.len() as f64).sqrt())
            .fold(f64::INFINITY, f64::min)
            < 1.0
    };
    let chains: Vec<_> = extract_ridge_chains(photo).into_iter().filter(ok).collect();
    if chains.is_empty() {
        return None;
    }
    let tot = |k1: f64| {
        chains
            .iter()
            .map(|c| chain_line_rss_observed(c, base.with_k1(k1)))
            .sum::<f64>()
    };
    let grid = [-0.42, -0.30, -0.18, -0.06, 0.0, 0.06, 0.18, 0.30, 0.42];
    let steps = [0.06, 0.03, 0.015, 0.0075, 0.003, 0.0015];
    let best_k1 = search_1d(0.0, -0.65, 0.65, &grid, &steps, |k| Some(tot(k)));
    let n_pts: usize = chains.iter().map(Vec::len).sum();
    let error = curv_se(
        best_k1,
        tot(best_k1),
        n_pts.saturating_sub(2 * chains.len() + 1),
        0.04,
        tot,
    );
    let mut regions = [false; 9];
    for ch in &chains {
        let m = ch
            .iter()
            .fold(Vec2::ZERO, |a, &p| a + p)
            .scale(1.0 / ch.len() as f64);
        let cy = ((m.y / f64::from(photo.height.max(1))) * 3.0)
            .floor()
            .clamp(0.0, 2.0) as usize;
        let cx = ((m.x / f64::from(photo.width.max(1))) * 3.0)
            .floor()
            .clamp(0.0, 2.0) as usize;
        regions[cy * 3 + cx] = true;
    }
    let spread_parts = if chains.len() >= 3 && regions.iter().filter(|&&b| b).count() >= 3 {
        chains.len()
    } else {
        0
    };
    Some(PlumbFit {
        k1: best_k1,
        error,
        spread_parts,
    })
}
