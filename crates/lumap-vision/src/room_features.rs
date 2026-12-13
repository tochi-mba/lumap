//! Named physical room features in projector pixels: ledges, thin horizontal lips, structural
//! corners, and high-clutter keep-dark regions extracted from a scan's edge map.

use crate::correspondence::ProjectorMap;
use crate::image::Gray;
use lumap_core::geom::Vec2;

/// Category of architectural or room feature found in projector pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeatureKind {
    /// Horizontal or vertical shelf/wall/frame ledge.
    Ledge,
    /// Thin raised horizontal strip/bevel (two parallel horizontal edges close together).
    Lip,
    /// Junction where a horizontal ledge meets a vertical edge.
    Corner,
    /// Dense multi-directional edge cluster (cables, counter clutter) best kept dark.
    Clutter,
}

impl FeatureKind {
    /// Stable lowercase snake-case name for JSON output (`/lab/scan/<id>/features.json`).
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Ledge => "ledge",
            Self::Lip => "lip",
            Self::Corner => "corner",
            Self::Clutter => "clutter",
        }
    }

    /// Human-readable label for UI lists and tooltips.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Ledge => "Ledge",
            Self::Lip => "Lip",
            Self::Corner => "Corner",
            Self::Clutter => "Clutter (keep dark)",
        }
    }
}

/// One detected physical room feature in normalized projector coordinates `[0, 1]^2`.
#[derive(Debug, Clone, PartialEq)]
pub struct RoomFeature {
    /// Stable feature identifier (`"lip-1"`, `"ledge-2"`, `"corner-1"`, `"clutter-1"`).
    pub id: String,
    /// Feature kind.
    pub kind: FeatureKind,
    /// Quad polygon `[top_left, top_right, bottom_right, bottom_left]` in normalised projector `[0, 1]^2`.
    pub outline: Vec<Vec2>,
    /// Outward surface/edge normal hint `[nx, ny]`.
    pub normal: [f64; 2],
    /// True when projection should avoid lighting this region directly (dense clutter).
    pub keep_dark: bool,
    /// Detection confidence / prominence score in `0..=1`.
    pub score: f64,
}

/// Horizontal edge segment in projector pixel coordinates `(y, x0, x1)`.
#[derive(Clone, Copy)]
struct HorizRun {
    y: u32,
    x0: u32,
    x1: u32,
}

/// Vertical edge segment in projector pixel coordinates `(x, y0, y1)`.
#[derive(Clone, Copy)]
struct VertRun {
    x: u32,
    y0: u32,
    y1: u32,
}

/// Extracts horizontal ledges, paired thin lips, orthogonal corners, and cluttered zones from the
/// projector-space `edges` bitmap (and optional `map` context).
#[must_use]
#[allow(clippy::too_many_lines)]
pub fn extract(white: &Gray, black: &Gray, edges: &Gray, map: &ProjectorMap) -> Vec<RoomFeature> {
    let _ = (white, black, map);
    let (w, h) = (edges.width, edges.height);
    if w < 16 || h < 16 {
        return Vec::new();
    }
    let min_h = ((f64::from(w) * 0.06).round() as u32).max(12);
    let min_v = ((f64::from(h) * 0.08).round() as u32).max(12);

    let mut horiz = scan_horizontal(edges, min_h);
    let vert = scan_vertical(edges, min_v);
    horiz.sort_by_key(|b| std::cmp::Reverse(b.x1 - b.x0));

    let mut out = Vec::new();
    let mut used_h = vec![false; horiz.len()];
    let mut counts = [0u32; 4];

    // 1. Pair parallel horizontal edge runs within 3..=20 px vertically as thin structural Lips.
    for i in 0..horiz.len() {
        if used_h[i] {
            continue;
        }
        let a = horiz[i];
        let mut match_idx = None;
        for j in (i + 1)..horiz.len() {
            if used_h[j] {
                continue;
            }
            let b = horiz[j];
            let dy = a.y.abs_diff(b.y);
            let ox0 = a.x0.max(b.x0);
            let ox1 = a.x1.min(b.x1);
            let overlap = ox1.saturating_sub(ox0);
            let min_span = (a.x1 - a.x0).min(b.x1 - b.x0).max(1);
            if (3..=20).contains(&dy) && overlap * 2 >= min_span {
                match_idx = Some((j, a.y.min(b.y), a.y.max(b.y), ox0, ox1));
                break;
            }
        }
        if let Some((j, y0, y1, x0, x1)) = match_idx {
            used_h[i] = true;
            used_h[j] = true;
            counts[1] += 1;
            let len = f64::from(x1 - x0);
            out.push(RoomFeature {
                id: format!("lip-{}", counts[1]),
                kind: FeatureKind::Lip,
                outline: quad_norm(x0, y0, x1, y1.max(y0 + 2), w, h),
                normal: [0.0, -1.0],
                keep_dark: false,
                score: (len / f64::from(w)).clamp(0.1, 1.0),
            });
            if out.len() >= 24 {
                break;
            }
        }
    }

    // 2. Remaining horizontal segments become Ledges; nearby vertical overlaps emit Corners.
    for (i, hrun) in horiz.iter().enumerate() {
        if out.len() >= 28 {
            break;
        }
        if !used_h[i] {
            counts[0] += 1;
            let pad = 4u32;
            let y0 = hrun.y.saturating_sub(pad);
            let y1 = (hrun.y + pad).min(h - 1);
            let len = f64::from(hrun.x1 - hrun.x0);
            out.push(RoomFeature {
                id: format!("ledge-{}", counts[0]),
                kind: FeatureKind::Ledge,
                outline: quad_norm(hrun.x0, y0, hrun.x1, y1, w, h),
                normal: [0.0, -1.0],
                keep_dark: false,
                score: (len / f64::from(w)).clamp(0.08, 1.0),
            });
        }
        for vrun in &vert {
            let near_x = vrun.x + 8 >= hrun.x0 && vrun.x <= hrun.x1 + 8;
            let near_y = hrun.y + 8 >= vrun.y0 && hrun.y <= vrun.y1 + 8;
            if near_x && near_y && counts[2] < 8 {
                counts[2] += 1;
                let r = 12u32;
                let cx0 = vrun.x.saturating_sub(r);
                let cy0 = hrun.y.saturating_sub(r);
                let cx1 = (vrun.x + r).min(w - 1);
                let cy1 = (hrun.y + r).min(h - 1);
                out.push(RoomFeature {
                    id: format!("corner-{}", counts[2]),
                    kind: FeatureKind::Corner,
                    outline: quad_norm(cx0, cy0, cx1, cy1, w, h),
                    normal: [-0.707, -0.707],
                    keep_dark: false,
                    score: 0.75,
                });
                break;
            }
        }
    }

    // 3. Remaining prominent vertical runs become vertical Ledges (door jambs / edges).
    for vrun in vert.iter().take(6) {
        if out.len() >= 30 {
            break;
        }
        counts[0] += 1;
        let x0 = vrun.x.saturating_sub(4);
        let x1 = (vrun.x + 4).min(w - 1);
        let len = f64::from(vrun.y1 - vrun.y0);
        out.push(RoomFeature {
            id: format!("ledge-{}", counts[0]),
            kind: FeatureKind::Ledge,
            outline: quad_norm(x0, vrun.y0, x1, vrun.y1, w, h),
            normal: [1.0, 0.0],
            keep_dark: false,
            score: (len / f64::from(h)).clamp(0.08, 1.0),
        });
    }

    // 4. Dense edge-clutter tiles outside straight runs (cables, bottles, counter texture).
    let cell = (w.min(h) / 10).max(12);
    for gy in (0..h.saturating_sub(cell)).step_by(cell as usize) {
        for gx in (0..w.saturating_sub(cell)).step_by(cell as usize) {
            if out.len() >= 32 || counts[3] >= 4 {
                break;
            }
            let mut active = 0u32;
            for y in gy..(gy + cell) {
                for x in gx..(gx + cell) {
                    if edges.get(x, y) > 128 {
                        active += 1;
                    }
                }
            }
            let density = f64::from(active) / f64::from(cell * cell);
            if density >= 0.28 {
                counts[3] += 1;
                out.push(RoomFeature {
                    id: format!("clutter-{}", counts[3]),
                    kind: FeatureKind::Clutter,
                    outline: quad_norm(gx, gy, gx + cell, gy + cell, w, h),
                    normal: [0.0, 0.0],
                    keep_dark: true,
                    score: density.clamp(0.2, 1.0),
                });
            }
        }
    }

    out.truncate(32);
    out
}

fn scan_horizontal(edges: &Gray, min_len: u32) -> Vec<HorizRun> {
    let (w, h) = (edges.width, edges.height);
    let mut runs = Vec::new();
    for y in 0..h {
        let mut x = 0u32;
        while x < w {
            if edges.get(x, y) > 128 {
                let x0 = x;
                while x < w && edges.get(x, y) > 128 {
                    x += 1;
                }
                if x - x0 >= min_len {
                    runs.push(HorizRun { y, x0, x1: x - 1 });
                }
            }
            x += 1;
        }
    }
    runs
}

fn scan_vertical(edges: &Gray, min_len: u32) -> Vec<VertRun> {
    let (w, h) = (edges.width, edges.height);
    let mut runs = Vec::new();
    for x in 0..w {
        let mut y = 0u32;
        while y < h {
            if edges.get(x, y) > 128 {
                let y0 = y;
                while y < h && edges.get(x, y) > 128 {
                    y += 1;
                }
                if y - y0 >= min_len {
                    runs.push(VertRun { x, y0, y1: y - 1 });
                }
            }
            y += 1;
        }
    }
    runs
}

fn quad_norm(x0: u32, y0: u32, x1: u32, y1: u32, w: u32, h: u32) -> Vec<Vec2> {
    let fw = f64::from(w.max(1));
    let fh = f64::from(h.max(1));
    let (l, r) = (f64::from(x0) / fw, f64::from(x1.max(x0 + 1)) / fw);
    let (t, b) = (f64::from(y0) / fh, f64::from(y1.max(y0 + 1)) / fh);
    vec![
        Vec2::new(l, t),
        Vec2::new(r, t),
        Vec2::new(r, b),
        Vec2::new(l, b),
    ]
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::correspondence::Correspondence;

    #[test]
    fn extracts_lip_corner_and_clutter_without_hand_measuring() {
        let mut edges = Gray::new(160, 120);
        // Synthetic kitchen worktop lip: two parallel horizontal edges 8 px apart.
        for x in 20..120 {
            edges.set(x, 40, 255);
            edges.set(x, 48, 255);
        }
        // Vertical doorframe edge intersecting the lip at (20, 40..95) -> Corner.
        for y in 40..95 {
            edges.set(20, y, 255);
        }
        // High-density unaligned clutter patch in bottom-right corner.
        for y in 90..114 {
            for x in 120..150 {
                if (x + y) % 2 == 0 {
                    edges.set(x, y, 255);
                }
            }
        }
        let corr = Correspondence {
            cam_w: 160,
            cam_h: 120,
            proj_w: 160,
            proj_h: 120,
            proj: vec![[f32::NAN, f32::NAN]; 160 * 120],
            confidence: vec![0; 160 * 120],
            band: Vec::new(),
        };
        let white = Gray::new(160, 120);
        let black = Gray::new(160, 120);
        let feats = extract(&white, &black, &edges, &corr.invert());
        assert!(feats.iter().any(|f| f.kind == FeatureKind::Lip));
        assert!(feats.iter().any(|f| f.kind == FeatureKind::Corner));
        assert!(feats
            .iter()
            .any(|f| f.kind == FeatureKind::Clutter && f.keep_dark));
    }

    #[test]
    fn synthetic_room_detects_shelf_ledge_and_normalized_outlines() {
        let mut edges = Gray::new(160, 120);
        // Prominent standalone horizontal shelf ledge (single clean horizontal edge).
        for x in 24..136 {
            edges.set(x, 30, 255);
        }
        // Raised horizontal lip lower down.
        for x in 30..130 {
            edges.set(x, 70, 255);
            edges.set(x, 76, 255);
        }
        let white = Gray::from_fn(160, 120, |_, y| if y < 30 { 220 } else { 150 });
        let black = Gray::from_fn(160, 120, |_, _| 20);
        let corr = Correspondence {
            cam_w: 160,
            cam_h: 120,
            proj_w: 160,
            proj_h: 120,
            proj: (0..120)
                .flat_map(|y| (0..160).map(move |x| [x as f32, y as f32]))
                .collect(),
            confidence: vec![255; 160 * 120],
            band: Vec::new(),
        };
        let feats = extract(&white, &black, &edges, &corr.invert());
        assert!(feats.iter().any(|f| f.kind == FeatureKind::Ledge));
        assert!(feats.iter().any(|f| f.kind == FeatureKind::Lip));
        for f in &feats {
            assert_eq!(f.outline.len(), 4);
            assert!((0.0..=1.0).contains(&f.score));
        }
    }
}
