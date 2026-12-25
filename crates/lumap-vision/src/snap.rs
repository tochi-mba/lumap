//! Fast snapping to photographed corners and edges.
use crate::{features, Gray, Rgba};
use lumap_core::geom::Vec2;
/// The feature snapped to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapKind {
    /// Snapped to a detected corner.
    Corner,
    /// Snapped onto an edge segment.
    Edge,
}
const CELL_SIZE: f64 = 16.0;

#[derive(Debug, Clone)]
struct SpatialGrid {
    cols: usize,
    rows: usize,
    buckets: Vec<Vec<Vec2>>,
}

impl SpatialGrid {
    fn from_points(pts: &[Vec2], width: u32, height: u32) -> Self {
        let cols = ((f64::from(width.max(1)) / CELL_SIZE).ceil() as usize).max(1);
        let rows = ((f64::from(height.max(1)) / CELL_SIZE).ceil() as usize).max(1);
        let mut buckets = vec![Vec::new(); cols * rows];
        for &p in pts {
            if !p.is_finite() {
                continue;
            }
            let cx = ((p.x / CELL_SIZE).floor().max(0.0) as usize).min(cols - 1);
            let cy = ((p.y / CELL_SIZE).floor().max(0.0) as usize).min(rows - 1);
            buckets[cy * cols + cx].push(p);
        }
        Self {
            cols,
            rows,
            buckets,
        }
    }

    fn nearest(&self, p: Vec2, limit: f64) -> Option<Vec2> {
        if limit < 0.0 || !p.is_finite() {
            return None;
        }
        let x0 = (((p.x - limit) / CELL_SIZE).floor().max(0.0) as usize).min(self.cols - 1);
        let x1 = (((p.x + limit) / CELL_SIZE).floor().max(0.0) as usize).min(self.cols - 1);
        let y0 = (((p.y - limit) / CELL_SIZE).floor().max(0.0) as usize).min(self.rows - 1);
        let y1 = (((p.y + limit) / CELL_SIZE).floor().max(0.0) as usize).min(self.rows - 1);
        let limit2 = limit * limit;
        let mut best: Option<(Vec2, f64)> = None;
        for cy in y0..=y1 {
            let row = cy * self.cols;
            for cx in x0..=x1 {
                for &q in &self.buckets[row + cx] {
                    let dx = q.x - p.x;
                    let dy = q.y - p.y;
                    let d2 = dx * dx + dy * dy;
                    if d2 <= limit2 && best.is_none_or(|(_, bd)| d2 < bd) {
                        best = Some((q, d2));
                    }
                }
            }
        }
        best.map(|(q, _)| q)
    }
}

/// Searchable feature set.
#[derive(Debug, Clone)]
pub struct SnapIndex {
    corners: SpatialGrid,
    edges: SpatialGrid,
}
impl SnapIndex {
    /// Builds a feature index of the projector's photo. With its `reach`, nothing on the border
    /// of the light is a corner or an edge to snap to.
    pub fn build(photo: &Rgba, reach: Option<&crate::reach::Reach>) -> Self {
        let g = Gray::from_rgba(photo);
        let mut corner_pts = features::corners(&g, 512, 0.02, 5.0);
        let mut e = features::canny(&g, 25.0, 70.0);
        if let Some(r) = reach {
            corner_pts.retain(|p| !r.is_unknown(p.x.max(0.0) as u32, p.y.max(0.0) as u32));
            e = r.keep_room_edges(&e);
        }
        let mut edge_pts = Vec::new();
        for y in 0..e.height {
            for x in 0..e.width {
                if e.get(x, y) > 0 {
                    edge_pts.push(Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5));
                }
            }
        }
        Self {
            corners: SpatialGrid::from_points(&corner_pts, photo.width, photo.height),
            edges: SpatialGrid::from_points(&edge_pts, photo.width, photo.height),
        }
    }
    /// Finds the nearest corner, then edge.
    pub fn nearest(&self, p: Vec2, r: f64) -> Option<(Vec2, SnapKind)> {
        self.corners
            .nearest(p, r)
            .map(|q| (q, SnapKind::Corner))
            .or_else(|| self.edges.nearest(p, r * 0.6).map(|q| (q, SnapKind::Edge)))
    }
}
