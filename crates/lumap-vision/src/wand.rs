//! Click-to-outline selection on the projector-eye photograph.
use crate::{
    features::{self, shapes},
    Gray, Rgba,
};
use lumap_core::geom::Vec2;
/// A selected object outline.
#[derive(Debug, Clone)]
pub struct Outline {
    /// Boundary vertices in projector pixels.
    pub points: Vec<Vec2>,
    /// Fitted quadrilateral corners when rectangular.
    pub quad: Option<[Vec2; 4]>,
    /// Region area in projector square pixels.
    pub area: f64,
}
/// Grows a colour-similar region and returns its bounding outline.
pub fn pick(photo: &Rgba, seed: Vec2, tolerance: f64) -> Option<Outline> {
    let sx = seed.x.floor() as i64;
    let sy = seed.y.floor() as i64;
    if sx < 0 || sy < 0 || sx >= i64::from(photo.width) || sy >= i64::from(photo.height) {
        return None;
    }
    let base = photo.get(sx as u32, sy as u32);
    let mut seen = vec![false; photo.width as usize * photo.height as usize];
    let mut stack = vec![(sx as u32, sy as u32)];
    let mut mask = Gray::new(photo.width, photo.height);
    let mut n = 0usize;
    while let Some((x, y)) = stack.pop() {
        let i = y as usize * photo.width as usize + x as usize;
        if seen[i] {
            continue;
        }
        seen[i] = true;
        let c = photo.get(x, y);
        let d = ((f64::from(c[0]) - f64::from(base[0])).powi(2)
            + (f64::from(c[1]) - f64::from(base[1])).powi(2)
            + (f64::from(c[2]) - f64::from(base[2])).powi(2))
        .sqrt();
        if d > tolerance {
            continue;
        }
        n += 1;
        mask.set(x, y, 255);
        for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
            let (xx, yy) = (i64::from(x) + dx, i64::from(y) + dy);
            if xx >= 0 && yy >= 0 && xx < i64::from(photo.width) && yy < i64::from(photo.height) {
                stack.push((xx as u32, yy as u32));
            }
        }
    }
    if n < 16 || n > photo.width as usize * photo.height as usize * 9 / 10 {
        return None;
    }
    let raw = features::contours(&mask).into_iter().max_by_key(Vec::len)?;
    let points = features::simplify(&raw, 2.0, true);
    if points.len() < 3 {
        return None;
    }
    let quad = shapes::quad_from_outline(&raw)
        .filter(shapes::is_quad_like)
        .map(|f| f.quad);
    Some(Outline {
        points,
        quad,
        area: n as f64,
    })
}

/// Expands (`trim_px > 0`) or contracts (`trim_px < 0`) a wand `outline` radially from its
/// centroid and clamps vertices to `[0..=width, 0..=height]`.
#[must_use]
pub fn trim_outline(outline: &Outline, trim_px: f64, width: f64, height: f64) -> Outline {
    if trim_px.abs() < 1e-6 || outline.points.len() < 3 {
        return outline.clone();
    }
    let n = outline.points.len() as f64;
    let centroid = outline
        .points
        .iter()
        .fold(Vec2::ZERO, |acc, p| acc + *p)
        .scale(1.0 / n);
    let max_x = width.max(1.0);
    let max_y = height.max(1.0);
    let shift_pt = |p: Vec2| {
        let dir = p - centroid;
        let len = dir.length();
        let moved = if len > 1e-6 {
            p + dir.scale(trim_px / len)
        } else {
            p
        };
        Vec2::new(moved.x.clamp(0.0, max_x), moved.y.clamp(0.0, max_y))
    };
    let points = outline.points.iter().copied().map(shift_pt).collect();
    let quad = outline.quad.map(|q| q.map(shift_pt));
    Outline {
        points,
        quad,
        area: outline.area,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trim_outline_contracts_and_expands_radially() {
        let outline = Outline {
            points: vec![
                Vec2::new(20.0, 20.0),
                Vec2::new(60.0, 20.0),
                Vec2::new(60.0, 60.0),
                Vec2::new(20.0, 60.0),
            ],
            quad: Some([
                Vec2::new(20.0, 20.0),
                Vec2::new(60.0, 20.0),
                Vec2::new(60.0, 60.0),
                Vec2::new(20.0, 60.0),
            ]),
            area: 1600.0,
        };
        let shrunk = trim_outline(&outline, -4.0, 100.0, 100.0);
        assert!(shrunk.points[0].x > outline.points[0].x);
        assert!(shrunk.quad.is_some_and(|q| q[2].x < 60.0));
        let grown = trim_outline(&outline, 5.0, 100.0, 100.0);
        assert!(grown.points[0].x < outline.points[0].x);
        assert!(grown.quad.is_some_and(|q| q[2].x > 60.0));
    }
}
