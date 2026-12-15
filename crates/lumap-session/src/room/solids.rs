//! What in a scan a particle treats as solid.
//!
//! A scan's edge map holds every line the camera saw: the top of a shelf, but also the print
//! on a poster and the pattern of the wallpaper. Snow that settles on a picture of a mountain
//! and marbles that snag on wallpaper give the trick away, so the room's solids are the edges
//! the scan can vouch for: the ones along a depth step (something stands in front of the wall
//! there) and the ones on a ledge, lip or corner it named. Only a scan that found neither
//! falls back on its long lines, and what it marked as clutter is always left out.

use crate::scan::ScanData;
use lumap_core::geom::Vec2;
use lumap_vision::room_features::{FeatureKind, RoomFeature};
use lumap_vision::Gray;

/// A scan with fewer vouched-for edge pixels than this share of the frame's shorter side has
/// named nothing worth the name, and its long lines are used instead.
const NAMED: f64 = 0.1;
/// How long a line has to be to stand in for structure, as a share of the frame's shorter side.
const LONG: f64 = 0.06;

/// Projector-resolution edges shrunk to the source size, keeping thin lines.
pub(super) fn shrink_edges(edges: &Gray, size: (u32, u32)) -> Gray {
    let (w, h) = size;
    let mut out = Gray::new(w, h);
    if edges.width == 0 || edges.height == 0 || w == 0 || h == 0 {
        return out;
    }
    for y in 0..edges.height {
        for x in 0..edges.width {
            if edges.get(x, y) > 0 {
                let tx = (u64::from(x) * u64::from(w) / u64::from(edges.width)) as u32;
                let ty = (u64::from(y) * u64::from(h) / u64::from(edges.height)) as u32;
                out.set(tx.min(w - 1), ty.min(h - 1), 255);
            }
        }
    }
    out
}

/// Closes the diagonal gaps of one-pixel lines: where two pixels touch only by their corners,
/// the one under the upper pixel is filled, so nothing slips through and the line stays one
/// pixel wide (thickening every edge by a pixel all round turns stairs into snags).
pub(super) fn seal(g: &Gray) -> Gray {
    let mut out = g.clone();
    for y in 0..g.height.saturating_sub(1) {
        for x in 0..g.width {
            if g.get(x, y) == 0 || g.get(x, y + 1) > 0 {
                continue;
            }
            let right = x + 1 < g.width && g.get(x + 1, y + 1) > 0 && g.get(x + 1, y) == 0;
            let left = x > 0 && g.get(x - 1, y + 1) > 0 && g.get(x - 1, y) == 0;
            if right || left {
                out.set(x, y + 1, 255);
            }
        }
    }
    out
}

/// Marks where the scan found `f`, a pixel wider all round: the strip along an edge, however
/// it leans, and the box round anything else.
fn mark(mask: &mut Gray, f: &RoomFeature) {
    let outline = &f.outline;
    if outline.is_empty() || mask.width == 0 || mask.height == 0 {
        return;
    }
    let (w, h) = (f64::from(mask.width), f64::from(mask.height));
    let (mut lo, mut hi) = (Vec2::new(f64::MAX, f64::MAX), Vec2::new(f64::MIN, f64::MIN));
    for p in outline.iter().filter(|p| p.is_finite()) {
        lo = Vec2::new(lo.x.min(p.x), lo.y.min(p.y));
        hi = Vec2::new(hi.x.max(p.x), hi.y.max(p.y));
    }
    if lo.x > hi.x || lo.y > hi.y {
        return;
    }
    let x0 = ((lo.x * w).floor() - 1.0).clamp(0.0, w - 1.0) as u32;
    let x1 = ((hi.x * w).ceil() + 1.0).clamp(0.0, w - 1.0) as u32;
    let y0 = ((lo.y * h).floor() - 1.0).clamp(0.0, h - 1.0) as u32;
    let y1 = ((hi.y * h).ceil() + 1.0).clamp(0.0, h - 1.0) as u32;
    let [a, b] = f.middle_line().map(|p| Vec2::new(p.x * w, p.y * h));
    let along = (b - a).scale(1.0 / a.distance(b).max(1e-9));
    let reach = f.thickness((w, h)) / 2.0 + 1.5;
    for y in y0..=y1 {
        for x in x0..=x1 {
            let p = Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5);
            if !f.kind.is_edge() || along.cross(p - a).abs() <= reach {
                mask.set(x, y, 255);
            }
        }
    }
}

/// The lines of `g` at least `min` pixels long (8-connected), the rest dropped.
fn long_lines(g: &Gray, min: usize) -> Gray {
    let (w, h) = (g.width as usize, g.height as usize);
    let mut out = Gray::new(g.width, g.height);
    let mut seen = vec![false; g.data.len()];
    let mut stack = Vec::new();
    let mut line = Vec::new();
    for start in 0..g.data.len() {
        if seen[start] || g.data[start] == 0 {
            continue;
        }
        line.clear();
        stack.push(start);
        seen[start] = true;
        while let Some(i) = stack.pop() {
            line.push(i);
            let (x, y) = ((i % w) as i64, (i / w) as i64);
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let (xx, yy) = (x + dx, y + dy);
                    if xx < 0 || yy < 0 || xx >= w as i64 || yy >= h as i64 {
                        continue;
                    }
                    let j = yy as usize * w + xx as usize;
                    if !seen[j] && g.data[j] > 0 {
                        seen[j] = true;
                        stack.push(j);
                    }
                }
            }
        }
        if line.len() >= min {
            for &i in &line {
                out.data[i] = 255;
            }
        }
    }
    out
}

/// The scan's edges a particle lands on, bounces off and rolls along, at the source size
/// (255 = solid): edge pixels along a depth step or on a named ledge, lip or corner, never in
/// clutter. A scan that vouches for next to nothing gives its long lines instead.
pub(super) fn structure(scan: &ScanData, size: (u32, u32)) -> Gray {
    let (w, h) = size;
    let thin = shrink_edges(&scan.edges, size);
    if w == 0 || h == 0 {
        return thin;
    }
    let mut named = Gray::new(w, h);
    let mut clutter = Gray::new(w, h);
    for f in &scan.features {
        if f.kind == FeatureKind::Clutter || f.keep_dark {
            mark(&mut clutter, f);
        } else if f.sure || f.kind == FeatureKind::Corner {
            // What may be paint is no thing to land on.
            mark(&mut named, f);
        }
    }
    let (sx, sy) = (
        f64::from(scan.map.proj_w) / f64::from(w),
        f64::from(scan.map.proj_h) / f64::from(h),
    );
    let on_step = |x: u32, y: u32| {
        let p = Vec2::new((f64::from(x) + 0.5) * sx, (f64::from(y) + 0.5) * sy);
        scan.map.sample(p).is_some_and(|c| scan.steps.is_step(c))
    };
    let open = Gray::from_fn(w, h, |x, y| {
        if thin.get(x, y) > 0 && clutter.get(x, y) == 0 {
            255
        } else {
            0
        }
    });
    let vouched = Gray::from_fn(w, h, |x, y| {
        if open.get(x, y) > 0 && (named.get(x, y) > 0 || on_step(x, y)) {
            255
        } else {
            0
        }
    });
    let shorter = f64::from(w.min(h));
    let count = vouched.data.iter().filter(|&&v| v > 0).count();
    if count as f64 >= (NAMED * shorter).max(8.0) {
        return vouched;
    }
    long_lines(&open, ((LONG * shorter) as usize).max(12))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn lit(g: &Gray) -> usize {
        g.data.iter().filter(|&&v| v > 0).count()
    }

    fn hline(g: &mut Gray, y: u32, x0: u32, x1: u32) {
        for x in x0..x1 {
            g.set(x, y, 255);
        }
    }

    /// A feature the scan named, as a box in projector pixels of the 320 by 180 test scan.
    fn named(kind: FeatureKind, lo: (f64, f64), hi: (f64, f64)) -> RoomFeature {
        let at = |x: f64, y: f64| Vec2::new(x / 320.0, y / 180.0);
        RoomFeature {
            normal: [0.0, -1.0],
            score: 0.5,
            ..RoomFeature::from_outline(
                "test",
                kind,
                vec![
                    at(lo.0, lo.1),
                    at(hi.0, lo.1),
                    at(hi.0, hi.1),
                    at(lo.0, hi.1),
                ],
            )
        }
    }

    fn no_steps() -> lumap_vision::depth::Steps {
        lumap_vision::depth::Steps {
            spacing: 6,
            size: (0, 0),
            jump: Vec::new(),
        }
    }

    /// The leaning test scan with a shelf and a poster (a frame of two long lines, and short
    /// dashes of print between them), and no depth steps.
    fn shelf_and_poster() -> ScanData {
        let mut scan = crate::scan::leaning_scan("left");
        let mut edges = Gray::new(scan.map.proj_w, scan.map.proj_h);
        hline(&mut edges, 100, 40, 200);
        hline(&mut edges, 20, 220, 300);
        hline(&mut edges, 84, 220, 300);
        for y in (30..75).step_by(8) {
            hline(&mut edges, y, 230, 236);
        }
        scan.edges = edges;
        scan.features.clear();
        scan.steps = no_steps();
        scan
    }

    #[test]
    fn solids_are_the_ledges_the_scan_named_not_the_print_on_a_poster() {
        let mut scan = shelf_and_poster();
        scan.features = vec![named(FeatureKind::Ledge, (40.0, 96.0), (200.0, 104.0))];
        let solid = structure(&scan, (320, 180));
        assert_eq!(solid.get(120, 100), 255, "the shelf");
        assert_eq!(
            solid.get(260, 20),
            0,
            "the poster's frame is flat on the wall"
        );
        assert_eq!(solid.get(232, 38), 0, "and so is its print");
        assert_eq!(lit(&solid), 160);
        // At a third of the size, as room content renders: still the shelf alone.
        let small = structure(&scan, (106, 60));
        assert_eq!(small.get(40, 33), 255);
        assert!(lit(&small) > 40 && (0..106).all(|x| small.get(x, 6) == 0));
    }

    #[test]
    fn a_scan_that_named_nothing_gives_its_long_lines_and_never_its_clutter() {
        let mut scan = shelf_and_poster();
        let solid = structure(&scan, (320, 180));
        assert_eq!(solid.get(120, 100), 255, "the shelf is a long line");
        assert_eq!(solid.get(260, 20), 255, "and so is the poster's frame");
        assert_eq!(solid.get(232, 38), 0, "short dashes of print are not");
        assert_eq!(lit(&solid), 160 + 80 + 80);
        // What the scan marked as clutter is left out whatever it looks like.
        scan.features = vec![named(FeatureKind::Clutter, (215.0, 10.0), (305.0, 90.0))];
        let tidy = structure(&scan, (320, 180));
        assert_eq!(tidy.get(120, 100), 255);
        assert_eq!(lit(&tidy), 160);
        // No scan edges at all: nothing solid, and nothing breaks.
        scan.edges = Gray::new(0, 0);
        assert_eq!(lit(&structure(&scan, (320, 180))), 0);
        assert_eq!(lit(&structure(&scan, (0, 0))), 0);
    }

    #[test]
    fn edges_along_a_depth_step_are_solid_and_lines_on_the_flat_wall_are_not() {
        let mut scan = shelf_and_poster();
        let mut edges = Gray::new(320, 180);
        // Projector row 80 lands on camera rows 38 to 40, row 150 on rows 60 to 70.
        hline(&mut edges, 80, 20, 300);
        hline(&mut edges, 150, 20, 300);
        scan.edges = edges;
        // The room steps back all along camera rows 36 to 41 (the seventh row of spots).
        let (across, down) = (27usize, 15usize);
        let mut jump = vec![None; across * down];
        for spot in jump.iter_mut().skip(6 * across).take(across) {
            *spot = Some(20.0);
        }
        scan.steps = lumap_vision::depth::Steps {
            spacing: 6,
            size: (across, down),
            jump,
        };
        let solid = structure(&scan, (320, 180));
        let on = |y: u32| (0..320).filter(|&x| solid.get(x, y) > 0).count();
        assert!(on(80) > 100, "the step's edge: {}", on(80));
        assert_eq!(on(150), 0, "a line on the flat wall");
    }

    #[test]
    fn sealing_closes_diagonal_gaps_without_thickening_straight_lines() {
        let mut g = Gray::new(5, 5);
        g.set(1, 1, 255);
        g.set(2, 2, 255);
        g.set(3, 1, 255);
        let sealed = seal(&g);
        assert!(sealed.get(1, 2) > 0 && sealed.get(3, 2) > 0);
        assert_eq!(lit(&sealed), 5);
        let mut line = Gray::new(5, 5);
        hline(&mut line, 2, 0, 5);
        assert_eq!(seal(&line), line);
        let small = shrink_edges(&line, (0, 0));
        assert!(small.data.is_empty());
    }
}
