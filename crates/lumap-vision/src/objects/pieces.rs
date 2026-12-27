//! Watershed-style over-segmentation of a camera photo into compact region pieces.
//!
//! Uses smoothed Sobel edge strength (reusing [`crate::features::blur`] and
//! [`crate::features::sobel`]) and deterministic bucket flooding from local gradient minima so
//! piece boundaries naturally sit on photo edges. Tiny sliver basins are merged into the
//! neighbour sharing the weakest boundary edge.

use crate::features::{blur, sobel};
use crate::{Gray, Rgba};
use lumap_core::geom::Vec2;
use std::collections::HashMap;

/// Number of quantized gradient buckets used for deterministic watershed flooding.
const BUCKETS: usize = 64;
/// Minimum gradient noise floor (Sobel units) for flat synthetic photos.
const MIN_NOISE: f64 = 2.0;
/// Blur sigma applied before computing Sobel edge strength.
const BLUR_SIGMA: f64 = 1.0;

/// One compact region piece produced by watershed over-segmentation.
#[derive(Debug, Clone, PartialEq)]
pub struct ObjectPiece {
    /// Zero-based piece identifier.
    pub id: usize,
    /// Number of pixels belonging to this piece.
    pub pixel_count: usize,
    /// Pixel bounding box `[x0, y0, x1, y1]` (exclusive `x1, y1`).
    pub bbox: [u32; 4],
    /// Mean RGB colour (`0.0..=255.0`).
    pub mean_rgb: [f64; 3],
    /// Mean depth inside the piece when a depth map was provided and valid.
    pub mean_depth: Option<f64>,
    /// Majority plane label inside the piece when plane labels were provided.
    pub plane_label: Option<u16>,
    /// Count of 4-connected boundary pixel edges around this piece.
    pub perimeter_px: usize,
    /// Mean Sobel edge magnitude along the piece's boundary (in noise units).
    pub mean_boundary_edge: f64,
    /// Mean pixel centre position inside the piece.
    pub centroid: Vec2,
}

/// Shared-boundary statistics between two adjacent pieces (`a < b`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BorderStats {
    /// Smaller piece identifier.
    pub a: usize,
    /// Larger piece identifier.
    pub b: usize,
    /// Shared boundary length in pixel edges.
    pub length_px: usize,
    /// Mean gradient magnitude along the shared border (in noise units).
    pub mean_edge_strength: f64,
    /// Maximum gradient magnitude along the shared border (in noise units).
    pub max_edge_strength: f64,
    /// Mean absolute depth gap across the shared border (`0.0` when depth is absent).
    pub mean_depth_gap: f64,
    /// Fraction of shared border samples whose plane labels disagree (`0.0..=1.0`).
    pub plane_disagree: f64,
}

/// Complete piece map returned by [`build_pieces`].
#[derive(Debug, Clone, PartialEq)]
pub struct PieceMap {
    /// Image width in pixels.
    pub width: u32,
    /// Image height in pixels.
    pub height: u32,
    /// Row-major piece index per pixel (`width * height`).
    pub labels: Vec<usize>,
    /// Piece descriptors indexed by [`ObjectPiece::id`].
    pub pieces: Vec<ObjectPiece>,
    /// Shared borders between all adjacent piece pairs.
    pub borders: Vec<BorderStats>,
    /// Robust gradient noise floor estimated from the photo (Sobel units).
    pub noise_floor: f64,
}

fn edge_field(photo: &Rgba) -> (Vec<f32>, f64) {
    let gray = blur(&Gray::from_rgba(photo), BLUR_SIGMA);
    let (gx, gy) = sobel(&gray);
    let mag: Vec<f32> = gx.iter().zip(&gy).map(|(x, y)| x.hypot(*y)).collect();
    let mut nonzero: Vec<f32> = mag.iter().copied().filter(|&v| v > 0.0).collect();
    let noise = if nonzero.len() >= 16 {
        nonzero.sort_by(f32::total_cmp);
        let med = f64::from(nonzero[nonzero.len() / 2]);
        (1.4826 * med).max(MIN_NOISE)
    } else {
        MIN_NOISE
    };
    (mag, noise)
}

/// Watershed flooding over quantized gradient magnitude buckets.
fn watershed_labels(mag: &[f32], w: usize, h: usize) -> (Vec<usize>, usize) {
    let n = w * h;
    let mut max_m = 1.0_f32;
    for &v in mag {
        if v.is_finite() && v > max_m {
            max_m = v;
        }
    }
    let q_of = |v: f32| -> usize {
        if !v.is_finite() || v <= 0.0 {
            0
        } else {
            ((v / max_m) * (BUCKETS - 1) as f32)
                .round()
                .clamp(0.0, (BUCKETS - 1) as f32) as usize
        }
    };
    let mut buckets: Vec<Vec<usize>> = vec![Vec::new(); BUCKETS];
    for (i, &v) in mag.iter().enumerate() {
        buckets[q_of(v)].push(i);
    }
    let mut labels = vec![usize::MAX; n];
    let mut next_id = 0usize;
    let mut queue = Vec::new();
    for bucket in &buckets {
        for &idx in bucket {
            if labels[idx] != usize::MAX {
                continue;
            }
            let x = idx % w;
            let y = idx / w;
            let mut best_nb: Option<(f32, usize)> = None;
            for (nx, ny) in neighbours4(x, y, w, h) {
                let ni = ny * w + nx;
                if labels[ni] != usize::MAX {
                    let score = mag[ni];
                    if best_nb.is_none_or(|(prev, _)| score < prev) {
                        best_nb = Some((score, labels[ni]));
                    }
                }
            }
            if let Some((_, nb_label)) = best_nb {
                labels[idx] = nb_label;
            } else {
                // Start a new basin and flood connected flat pixels sharing this bucket.
                let id = next_id;
                next_id += 1;
                labels[idx] = id;
                let b_val = q_of(mag[idx]);
                queue.clear();
                queue.push(idx);
                while let Some(cur) = queue.pop() {
                    let (cx, cy) = (cur % w, cur / w);
                    for (nx, ny) in neighbours4(cx, cy, w, h) {
                        let ni = ny * w + nx;
                        if labels[ni] == usize::MAX && q_of(mag[ni]) <= b_val {
                            labels[ni] = id;
                            queue.push(ni);
                        }
                    }
                }
            }
        }
    }
    (labels, next_id)
}

fn neighbours4(x: usize, y: usize, w: usize, h: usize) -> impl Iterator<Item = (usize, usize)> {
    let left = (x > 0).then(|| (x - 1, y));
    let right = (x + 1 < w).then(|| (x + 1, y));
    let up = (y > 0).then(|| (x, y - 1));
    let down = (y + 1 < h).then(|| (x, y + 1));
    [left, right, up, down].into_iter().flatten()
}

/// Absorbs tiny basins below `min_piece_px` into their weakest-border neighbour.
fn absorb_tiny_basins(
    labels: &mut [usize],
    mag: &[f32],
    w: usize,
    h: usize,
    min_piece_px: usize,
) -> usize {
    if min_piece_px <= 1 {
        return compact_labels(labels);
    }
    loop {
        let max_label = labels.iter().copied().max().unwrap_or(0);
        let mut counts = vec![0usize; max_label + 1];
        for &l in labels.iter() {
            counts[l] += 1;
        }
        let mut weak_nb: Vec<Option<(f32, usize)>> = vec![None; max_label + 1];
        for y in 0..h {
            for x in 0..w {
                let i = y * w + x;
                let la = labels[i];
                for (nx, ny) in [(x + 1, y), (x, y + 1)] {
                    if nx >= w || ny >= h {
                        continue;
                    }
                    let j = ny * w + nx;
                    let lb = labels[j];
                    if la == lb {
                        continue;
                    }
                    let e = 0.5 * (mag[i] + mag[j]);
                    if counts[la] < min_piece_px && weak_nb[la].is_none_or(|(p, _)| e < p) {
                        weak_nb[la] = Some((e, lb));
                    }
                    if counts[lb] < min_piece_px && weak_nb[lb].is_none_or(|(p, _)| e < p) {
                        weak_nb[lb] = Some((e, la));
                    }
                }
            }
        }
        let mut remap: Vec<usize> = (0..=max_label).collect();
        let mut merged_any = false;
        for (id, nb) in weak_nb.into_iter().enumerate() {
            if counts[id] > 0 && counts[id] < min_piece_px {
                if let Some((_, target)) = nb {
                    remap[id] = target;
                    merged_any = true;
                }
            }
        }
        if !merged_any {
            break;
        }
        for r in 0..remap.len() {
            let mut cur = remap[r];
            let mut hops = 0usize;
            while cur != remap[cur] && hops < remap.len() {
                cur = remap[cur];
                hops += 1;
            }
            remap[r] = cur;
        }
        for l in labels.iter_mut() {
            *l = remap[*l];
        }
    }
    compact_labels(labels)
}

fn compact_labels(labels: &mut [usize]) -> usize {
    let mut map: HashMap<usize, usize> = HashMap::new();
    let mut next = 0usize;
    for l in labels.iter_mut() {
        let id = *map.entry(*l).or_insert_with(|| {
            let cur = next;
            next += 1;
            cur
        });
        *l = id;
    }
    next
}

#[derive(Default)]
struct PieceAccum {
    count: usize,
    rgb_sum: [f64; 3],
    depth_sum: f64,
    depth_count: usize,
    planes: HashMap<u16, usize>,
    cx: f64,
    cy: f64,
    x0: u32,
    y0: u32,
    x1: u32,
    y1: u32,
    perim: usize,
    edge_sum: f64,
}

#[derive(Default)]
struct BorderAccum {
    len: usize,
    edge_sum: f64,
    edge_max: f64,
    depth_sum: f64,
    depth_n: usize,
    plane_disagree: usize,
    plane_n: usize,
}

fn accumulate_pixels(
    photo: &Rgba,
    labels: &[usize],
    depth: Option<&[f32]>,
    plane_labels: Option<&[Option<u16>]>,
    num_pieces: usize,
) -> Vec<PieceAccum> {
    let (w, h) = (photo.width as usize, photo.height as usize);
    let has_depth = depth.is_some_and(|d| d.len() == w * h);
    let has_planes = plane_labels.is_some_and(|p| p.len() == w * h);
    let mut acc: Vec<PieceAccum> = (0..num_pieces)
        .map(|_| PieceAccum {
            x0: u32::MAX,
            y0: u32::MAX,
            ..Default::default()
        })
        .collect();
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            let p = &mut acc[labels[i]];
            let px = &photo.data[i * 4..i * 4 + 4];
            p.count += 1;
            p.rgb_sum[0] += f64::from(px[0]);
            p.rgb_sum[1] += f64::from(px[1]);
            p.rgb_sum[2] += f64::from(px[2]);
            p.cx += x as f64 + 0.5;
            p.cy += y as f64 + 0.5;
            p.x0 = p.x0.min(x as u32);
            p.y0 = p.y0.min(y as u32);
            p.x1 = p.x1.max(x as u32 + 1);
            p.y1 = p.y1.max(y as u32 + 1);
            if has_depth {
                if let Some(d) = depth.and_then(|arr| arr.get(i)).copied() {
                    if d.is_finite() {
                        p.depth_sum += f64::from(d);
                        p.depth_count += 1;
                    }
                }
            }
            if has_planes {
                if let Some(Some(pl)) = plane_labels.and_then(|arr| arr.get(i)).copied() {
                    *p.planes.entry(pl).or_default() += 1;
                }
            }
        }
    }
    acc
}

fn accumulate_borders(
    labels: &[usize],
    mag: &[f32],
    acc: &mut [PieceAccum],
    depth: Option<&[f32]>,
    plane_labels: Option<&[Option<u16>]>,
    (w, h, noise_floor): (usize, usize, f64),
) -> HashMap<(usize, usize), BorderAccum> {
    let has_depth = depth.is_some_and(|d| d.len() == w * h);
    let has_planes = plane_labels.is_some_and(|p| p.len() == w * h);
    let mut border_map: HashMap<(usize, usize), BorderAccum> = HashMap::new();
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            let la = labels[i];
            for (nx, ny) in [(x + 1, y), (x, y + 1)] {
                if nx >= w || ny >= h {
                    continue;
                }
                let j = ny * w + nx;
                let lb = labels[j];
                if la == lb {
                    continue;
                }
                let e = f64::from(0.5 * (mag[i] + mag[j])) / noise_floor;
                acc[la].perim += 1;
                acc[la].edge_sum += e;
                acc[lb].perim += 1;
                acc[lb].edge_sum += e;
                let b = border_map.entry((la.min(lb), la.max(lb))).or_default();
                b.len += 1;
                b.edge_sum += e;
                b.edge_max = b.edge_max.max(e);
                if has_depth {
                    if let (Some(da), Some(db)) = (
                        depth.and_then(|d| d.get(i)).copied(),
                        depth.and_then(|d| d.get(j)).copied(),
                    ) {
                        if da.is_finite() && db.is_finite() {
                            b.depth_sum += f64::from((da - db).abs());
                            b.depth_n += 1;
                        }
                    }
                }
                if has_planes {
                    if let (Some(Some(pa)), Some(Some(pb))) = (
                        plane_labels.and_then(|p| p.get(i)).copied(),
                        plane_labels.and_then(|p| p.get(j)).copied(),
                    ) {
                        b.plane_n += 1;
                        if pa != pb {
                            b.plane_disagree += 1;
                        }
                    }
                }
            }
        }
    }
    border_map
}

/// Builds watershed region pieces and shared-border statistics from `photo` plus optional
/// `depth` and `plane_labels` arrays (both row-major `width * height`).
#[must_use]
pub fn build_pieces(
    photo: &Rgba,
    depth: Option<&[f32]>,
    plane_labels: Option<&[Option<u16>]>,
    min_piece_px: usize,
) -> PieceMap {
    let (w, h) = (photo.width as usize, photo.height as usize);
    if !photo.is_consistent() || w == 0 || h == 0 {
        return PieceMap {
            width: 0,
            height: 0,
            labels: Vec::new(),
            pieces: Vec::new(),
            borders: Vec::new(),
            noise_floor: MIN_NOISE,
        };
    }
    let (mag, noise_floor) = edge_field(photo);
    let (mut labels, _) = watershed_labels(&mag, w, h);
    let num_pieces = absorb_tiny_basins(&mut labels, &mag, w, h, min_piece_px);
    let mut acc = accumulate_pixels(photo, &labels, depth, plane_labels, num_pieces);
    let border_map = accumulate_borders(
        &labels,
        &mag,
        &mut acc,
        depth,
        plane_labels,
        (w, h, noise_floor),
    );
    let pieces = acc
        .into_iter()
        .enumerate()
        .map(|(id, p)| {
            let n = p.count.max(1) as f64;
            let plane_label = p
                .planes
                .into_iter()
                .max_by_key(|&(_, cnt)| cnt)
                .map(|(pl, _)| pl);
            ObjectPiece {
                id,
                pixel_count: p.count,
                bbox: [p.x0, p.y0, p.x1, p.y1],
                mean_rgb: p.rgb_sum.map(|v| v / n),
                mean_depth: (p.depth_count > 0).then(|| p.depth_sum / p.depth_count as f64),
                plane_label,
                perimeter_px: p.perim,
                mean_boundary_edge: if p.perim > 0 {
                    p.edge_sum / p.perim as f64
                } else {
                    0.0
                },
                centroid: Vec2::new(p.cx / n, p.cy / n),
            }
        })
        .collect();
    let mut borders: Vec<BorderStats> = border_map
        .into_iter()
        .map(|((a, b), bs)| BorderStats {
            a,
            b,
            length_px: bs.len,
            mean_edge_strength: bs.edge_sum / bs.len.max(1) as f64,
            max_edge_strength: bs.edge_max,
            mean_depth_gap: if bs.depth_n > 0 {
                bs.depth_sum / bs.depth_n as f64
            } else {
                0.0
            },
            plane_disagree: if bs.plane_n > 0 {
                bs.plane_disagree as f64 / bs.plane_n as f64
            } else {
                0.0
            },
        })
        .collect();
    borders.sort_by_key(|b| (b.a, b.b));
    PieceMap {
        width: photo.width,
        height: photo.height,
        labels,
        pieces,
        borders,
        noise_floor,
    }
}
