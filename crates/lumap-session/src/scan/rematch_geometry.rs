use super::{Gray, Homography, Rgba, ScanData, Vec2, WarpKind};

pub(super) fn outer_corners(warp: &WarpKind) -> [Vec2; 4] {
    match warp {
        WarpKind::Quad(q) => q.corners,
        WarpKind::Bezier(b) => b.outer_quad().corners,
    }
}

pub(super) fn warp_centroid(warp: &WarpKind) -> Vec2 {
    quad_centroid(&outer_corners(warp))
}

pub(super) fn transport_warp_to_quad(
    warp: &WarpKind,
    from_frame: [Vec2; 4],
    to_frame: [Vec2; 4],
) -> WarpKind {
    if let Ok(h) = Homography::from_points(from_frame, to_frame) {
        let ok = std::cell::Cell::new(true);
        let moved = warp.map_points(|p| match h.map(p) {
            Some(q) if q.is_finite() => q,
            _ => {
                ok.set(false);
                p
            }
        });
        if ok.get() {
            return moved;
        }
    }
    let delta = quad_centroid(&to_frame) - quad_centroid(&from_frame);
    warp.map_points(|p| p + delta)
}

pub(super) fn resize_gray(src: &Gray, dst_w: u32, dst_h: u32) -> Gray {
    let sx = f64::from(src.width) / f64::from(dst_w.max(1));
    let sy = f64::from(src.height) / f64::from(dst_h.max(1));
    Gray::from_fn(dst_w, dst_h, |x, y| {
        src.sample((f64::from(x) + 0.5) * sx, (f64::from(y) + 0.5) * sy)
            .round()
            .clamp(0.0, 255.0) as u8
    })
}

pub(super) fn proj_to_cam_quad(scan: &ScanData, proj_quad: &[Vec2; 4]) -> Option<[Vec2; 4]> {
    let mut out = [Vec2::ZERO; 4];
    for (dst, &p) in out.iter_mut().zip(proj_quad) {
        *dst = scan.map.sample(p)?;
    }
    Some(out)
}

pub(super) fn map_quad(q: &[Vec2; 4], h: &Homography) -> Option<[Vec2; 4]> {
    let mut out = [Vec2::ZERO; 4];
    for (dst, &p) in out.iter_mut().zip(q) {
        let mapped = h.map(p)?;
        if !mapped.is_finite() {
            return None;
        }
        *dst = mapped;
    }
    Some(out)
}

pub(super) fn quad_from_points(points: &[Vec2]) -> Option<[Vec2; 4]> {
    if points.len() < 3 {
        return None;
    }
    if points.len() == 4 {
        return Some([points[0], points[1], points[2], points[3]]);
    }
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    );
    for p in points {
        min_x = min_x.min(p.x);
        min_y = min_y.min(p.y);
        max_x = max_x.max(p.x);
        max_y = max_y.max(p.y);
    }
    Some([
        Vec2::new(min_x, min_y),
        Vec2::new(max_x, min_y),
        Vec2::new(max_x, max_y),
        Vec2::new(min_x, max_y),
    ])
}

pub(super) fn quad_centroid(q: &[Vec2; 4]) -> Vec2 {
    q.iter().fold(Vec2::ZERO, |acc, p| acc + *p).scale(0.25)
}

pub(super) fn signed_area(poly: &[Vec2]) -> f64 {
    if poly.len() < 3 {
        return 0.0;
    }
    let mut sum = 0.0;
    for i in 0..poly.len() {
        sum += poly[i].cross(poly[(i + 1) % poly.len()]);
    }
    sum * 0.5
}

pub(super) fn quad_area(q: &[Vec2; 4]) -> f64 {
    signed_area(q).abs()
}

pub(super) fn normalize_ccw(q: &[Vec2; 4]) -> Vec<Vec2> {
    let mut v = q.to_vec();
    if signed_area(&v) < 0.0 {
        v.reverse();
    }
    v
}

pub(super) fn point_in_quad(p: Vec2, q: &[Vec2; 4]) -> bool {
    let poly = normalize_ccw(q);
    (0..poly.len()).all(|i| {
        let a = poly[i];
        let b = poly[(i + 1) % poly.len()];
        (b - a).cross(p - a) >= -1e-9
    })
}

pub(super) fn convex_quad_iou(a: &[Vec2; 4], b: &[Vec2; 4]) -> f64 {
    let aa = quad_area(a);
    let ab = quad_area(b);
    if aa <= 1e-9 || ab <= 1e-9 {
        return 0.0;
    }
    let mut poly = normalize_ccw(a);
    let clip = normalize_ccw(b);
    for i in 0..clip.len() {
        if poly.is_empty() {
            return 0.0;
        }
        let c0 = clip[i];
        let c1 = clip[(i + 1) % clip.len()];
        let edge = c1 - c0;
        let input = std::mem::take(&mut poly);
        for j in 0..input.len() {
            let s = input[j];
            let e = input[(j + 1) % input.len()];
            let s_in = edge.cross(s - c0) >= -1e-9;
            let e_in = edge.cross(e - c0) >= -1e-9;
            if e_in {
                if !s_in {
                    if let Some(hit) = intersect_edge(s, e, c0, c1) {
                        poly.push(hit);
                    }
                }
                poly.push(e);
            } else if s_in {
                if let Some(hit) = intersect_edge(s, e, c0, c1) {
                    poly.push(hit);
                }
            }
        }
    }
    let inter = signed_area(&poly).abs();
    let union = (aa + ab - inter).max(1e-9);
    (inter / union).clamp(0.0, 1.0)
}

pub(super) fn intersect_edge(s: Vec2, e: Vec2, c0: Vec2, c1: Vec2) -> Option<Vec2> {
    let d1 = e - s;
    let d2 = c1 - c0;
    let den = d1.cross(d2);
    if den.abs() < 1e-12 {
        return None;
    }
    let t = (c0 - s).cross(d2) / den;
    let hit = s + d1.scale(t);
    hit.is_finite().then_some(hit)
}

pub(super) fn sample_mean_rgb(img: &Rgba, quad: &[Vec2; 4]) -> [f64; 3] {
    if img.width == 0
        || img.height == 0
        || img.data.len() != (img.width as usize * img.height as usize * 4)
    {
        return [128.0, 128.0, 128.0];
    }
    let (mut sum, mut count) = ([0.0_f64; 3], 0_usize);
    for iy in 0..5 {
        let v = (f64::from(iy) + 0.5) / 5.0;
        let left = quad[0].lerp(quad[3], v);
        let right = quad[1].lerp(quad[2], v);
        for ix in 0..5 {
            let u = (f64::from(ix) + 0.5) / 5.0;
            let p = left.lerp(right, u);
            if !p.is_finite() {
                continue;
            }
            let x = p.x.floor().clamp(0.0, f64::from(img.width - 1)) as u32;
            let y = p.y.floor().clamp(0.0, f64::from(img.height - 1)) as u32;
            let px = img.get(x, y);
            sum[0] += f64::from(px[0]);
            sum[1] += f64::from(px[1]);
            sum[2] += f64::from(px[2]);
            count += 1;
        }
    }
    if count == 0 {
        [128.0, 128.0, 128.0]
    } else {
        let n = count as f64;
        [sum[0] / n, sum[1] / n, sum[2] / n]
    }
}
