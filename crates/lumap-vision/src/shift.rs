//! How far the camera has moved since a scan: fast translation search and robust ECC
//! homography alignment.

use crate::Gray;
use lumap_core::geom::{Homography, Vec2};

#[path = "shift_ecc.rs"]
mod ecc;
#[path = "steady.rs"]
pub mod steady;
pub use ecc::{ecc_homography, ecc_homography_masked, EccResult, EccSettings, ECC_SURE};
pub(crate) use ecc::{
    high_pass, image_corners, is_sane_homography, measure_shifts, sample_f32_bilinear, signal_rms,
};

const COARSE: u32 = 240;
/// The least normalised correlation that counts as a translation match.
pub const SURE: f64 = 0.35;

/// The camera's shift since the scan: what was at `(x, y)` in the scan's photo is at
/// `(x + dx, y + dy)` in the photo now, in camera pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shift {
    /// Across.
    pub dx: f64,
    /// Down.
    pub dy: f64,
    /// How well the pictures match at that shift, -1 to 1.
    pub score: f64,
}

impl Shift {
    /// How far, in camera pixels.
    pub fn distance(&self) -> f64 {
        self.dx.hypot(self.dy)
    }

    /// True when the pictures matched well enough to believe it.
    pub fn sure(&self) -> bool {
        self.score >= SURE
    }
}

/// The shift of `now` from `scan`, searched up to `reach` camera pixels either way.
pub fn estimate(scan: &Gray, now: &Gray, reach: u32) -> Option<Shift> {
    if scan.width != now.width
        || scan.height != now.height
        || scan.width < 8
        || scan.height < 8
        || !scan.is_consistent()
        || !now.is_consistent()
    {
        return None;
    }
    let factor = (scan.width.max(scan.height) / COARSE).max(1);
    let (a, w, h) = edges(&shrink(scan, factor));
    let (b, _, _) = edges(&shrink(now, factor));
    let r = i64::from(reach.div_ceil(factor)).min(i64::from(w.min(h)) / 3);
    let coarse_stride = if w.max(h) > 160 { 2 } else { 1 };
    let mut best: Option<(f64, i64, i64)> = None;
    for dy in -r..=r {
        for dx in -r..=r {
            if let Some(s) = ncc(&a, &b, w, h, dx, dy, coarse_stride) {
                if best.is_none_or(|(bs, ..)| s > bs) {
                    best = Some((s, dx, dy));
                }
            }
        }
    }
    let (_, cx, cy) = best?;
    if factor == 1 {
        return refine(&a, &b, (w, h), (cx, cy), 0, 1);
    }
    let (a, w, h) = edges(&shrink(scan, 1));
    let (b, _, _) = edges(&shrink(now, 1));
    let f = i64::from(factor);
    refine(&a, &b, (w, h), (cx * f, cy * f), f + 1, 2)
}

/// Warps `src` by `h` (`what was at p in src lands at h.map(p) in the output`).
pub fn warp_gray(src: &Gray, h: &Homography) -> Gray {
    if src.width == 0 || src.height == 0 || !src.is_consistent() {
        return src.clone();
    }
    Gray::from_fn(src.width, src.height, |x, y| {
        let dst_p = Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5);
        match h.unmap(dst_p) {
            Some(p)
                if p.is_finite()
                    && p.x >= 0.0
                    && p.y >= 0.0
                    && p.x < f64::from(src.width)
                    && p.y < f64::from(src.height) =>
            {
                src.sample(p.x, p.y).round().clamp(0.0, 255.0) as u8
            }
            _ => 0,
        }
    })
}

fn refine(
    a: &[f32],
    b: &[f32],
    (w, h): (u32, u32),
    (cx, cy): (i64, i64),
    span: i64,
    stride: usize,
) -> Option<Shift> {
    let at = |dx: i64, dy: i64| ncc(a, b, w, h, dx, dy, stride);
    let mut best: Option<(f64, i64, i64)> = None;
    for dy in cy - span..=cy + span {
        for dx in cx - span..=cx + span {
            if let Some(s) = at(dx, dy).filter(|&s| best.is_none_or(|(bs, ..)| s > bs)) {
                best = Some((s, dx, dy));
            }
        }
    }
    let (score, x, y) = best?;
    let part = |minus: Option<f64>, plus: Option<f64>| match (minus, plus) {
        (Some(m), Some(p)) if m - 2.0 * score + p < -1e-9 => {
            (0.5 * (m - p) / (m - 2.0 * score + p)).clamp(-0.5, 0.5)
        }
        _ => 0.0,
    };
    Some(Shift {
        dx: x as f64 + part(at(x - 1, y), at(x + 1, y)),
        dy: y as f64 + part(at(x, y - 1), at(x, y + 1)),
        score,
    })
}

fn shrink(g: &Gray, factor: u32) -> (Vec<f32>, u32, u32) {
    let f = factor.max(1);
    if f == 1 {
        return (
            g.data.iter().map(|&v| f32::from(v)).collect(),
            g.width,
            g.height,
        );
    }
    let (w, h) = (g.width / f, g.height / f);
    let mut out = Vec::with_capacity(w as usize * h as usize);
    for y in 0..h {
        for x in 0..w {
            let mut sum = 0u32;
            for j in 0..f {
                for i in 0..f {
                    sum += u32::from(g.get(x * f + i, y * f + j));
                }
            }
            out.push(sum as f32 / (f * f) as f32);
        }
    }
    (out, w, h)
}

fn edges((v, w, h): &(Vec<f32>, u32, u32)) -> (Vec<f32>, u32, u32) {
    let (w, h) = (*w as usize, *h as usize);
    let mut out = vec![0.0f32; w * h];
    for y in 1..h.saturating_sub(1) {
        for x in 1..w.saturating_sub(1) {
            out[y * w + x] = (v[y * w + x + 1] - v[y * w + x - 1])
                .hypot(v[(y + 1) * w + x] - v[(y - 1) * w + x]);
        }
    }
    (out, w as u32, h as u32)
}

fn ncc(a: &[f32], b: &[f32], w: u32, h: u32, dx: i64, dy: i64, stride: usize) -> Option<f64> {
    let (w, h) = (i64::from(w), i64::from(h));
    let (x0, x1, y0, y1) = ((-dx).max(0), (w - dx).min(w), (-dy).max(0), (h - dy).min(h));
    if (x1 - x0) * (y1 - y0) * 2 < w * h {
        return None;
    }
    let (mut n, mut sa, mut sb, mut saa, mut sbb, mut sab) = (0.0f64, 0.0, 0.0, 0.0, 0.0, 0.0);
    for y in (y0..y1).step_by(stride) {
        let (ra, rb) = ((y * w) as usize, ((y + dy) * w) as usize);
        for x in (x0..x1).step_by(stride) {
            let (va, vb) = (
                f64::from(a[ra + x as usize]),
                f64::from(b[rb + (x + dx) as usize]),
            );
            n += 1.0;
            sa += va;
            sb += vb;
            saa += va * va;
            sbb += vb * vb;
            sab += va * vb;
        }
    }
    let (va, vb) = (saa - sa * sa / n, sbb - sb * sb / n);
    (va > 1e-6 * n && vb > 1e-6 * n).then(|| (sab - sa * sb / n) / (va * vb).sqrt())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn room(w: u32, h: u32, shift: (i64, i64), gain: f64, lift: f64) -> Gray {
        Gray::from_fn(w, h, |x, y| {
            let (x, y) = (i64::from(x) - shift.0, i64::from(y) - shift.1);
            let block = ((x.div_euclid(37) * 7 + y.div_euclid(29) * 13) % 5) as f64 * 30.0;
            let mut s = (x.wrapping_mul(73_856_093) ^ y.wrapping_mul(19_349_663)) as u64;
            s ^= s >> 13;
            (lift + gain * (40.0 + block + (s % 23) as f64)).clamp(0.0, 255.0) as u8
        })
    }

    fn wall_sig(x: f64, y: f64) -> f64 {
        let mut v = 95.0 + 35.0 * (x * 0.045).sin() * (y * 0.055).cos();
        if (80.0..180.0).contains(&x) && (40.0..200.0).contains(&y) {
            v += 55.0;
        }
        if (210.0..300.0).contains(&x) && (70.0..105.0).contains(&y) {
            v -= 30.0;
        }
        v
    }

    #[test]
    fn a_nudged_camera_is_found_under_different_light() {
        let scan = room(640, 360, (0, 0), 1.0, 0.0);
        let s = estimate(&scan, &room(640, 360, (7, -4), 0.6, 20.0), 40).unwrap();
        assert!((s.dx - 7.0).abs() < 0.6 && (s.dy + 4.0).abs() < 0.6 && s.sure());
        assert!((s.distance() - 65f64.sqrt()).abs() < 0.8);
        let still = estimate(&scan, &scan, 40).unwrap();
        assert!(still.distance() < 0.5 && still.score > 0.99);
        let small = estimate(
            &room(120, 80, (0, 0), 1.0, 0.0),
            &room(120, 80, (3, 2), 1.0, 0.0),
            10,
        )
        .unwrap();
        assert!((small.dx - 3.0).abs() < 0.6 && (small.dy - 2.0).abs() < 0.6);
    }

    #[test]
    fn nothing_to_match_gives_no_answer() {
        let (blank, scan) = (
            Gray::from_fn(320, 180, |_, _| 90),
            room(320, 180, (0, 0), 1.0, 0.0),
        );
        assert_eq!(estimate(&scan, &blank, 20), None);
        assert_eq!(estimate(&scan, &Gray::new(160, 90), 20), None);
        assert_eq!(estimate(&Gray::new(4, 4), &Gray::new(4, 4), 2), None);
        let other = Gray::from_fn(320, 180, |x, y| ((x * 7 + y * 3) % 251) as u8);
        if let Some(s) = estimate(&scan, &other, 20) {
            assert!(!s.sure(), "{s:?}");
        }
    }

    #[test]
    fn ecc_recovers_homography_under_daylight_and_person_occlusion() {
        let (w, h) = (320u32, 220u32);
        let scan = Gray::from_fn(w, h, |x, y| {
            wall_sig(f64::from(x) + 0.5, f64::from(y) + 0.5).clamp(0.0, 255.0) as u8
        });
        let dst = [
            Vec2::new(10.0, -5.0),
            Vec2::new(333.8, -1.0),
            Vec2::new(332.0, 215.3),
            Vec2::new(7.0, 214.0),
        ];
        let truth = Homography::from_points(image_corners(w, h), dst).unwrap();
        let now = Gray::from_fn(w, h, |x, y| {
            let (fx, fy) = (f64::from(x) + 0.5, f64::from(y) + 0.5);
            if fx > 220.0 && fy > 135.0 {
                return (35 + (x * 3 + y * 5) % 11) as u8;
            }
            let p = truth.unmap(Vec2::new(fx, fy)).unwrap();
            (0.75 * wall_sig(p.x, p.y) + 20.0 + 25.0 * (fx / 320.0) - 10.0 * (fy / 220.0))
                .clamp(0.0, 255.0) as u8
        });
        let res = ecc_homography(&scan, &now, &EccSettings::default()).unwrap();
        assert!(res.sure(), "{res:?}");
        for (x, y) in [(40.0, 40.0), (160.0, 110.0), (260.0, 60.0), (80.0, 180.0)] {
            let pt = Vec2::new(x, y);
            assert!(
                res.homography
                    .map(pt)
                    .unwrap()
                    .distance(truth.map(pt).unwrap())
                    < 0.75
            );
        }
    }

    #[test]
    fn ecc_leaves_unmoved_daylight_room_at_identity_and_rejects_blank() {
        let (w, h) = (320u32, 220u32);
        let scan = Gray::from_fn(w, h, |x, y| {
            wall_sig(f64::from(x) + 0.5, f64::from(y) + 0.5).clamp(0.0, 255.0) as u8
        });
        let daylight = Gray::from_fn(w, h, |x, y| {
            (0.65 * wall_sig(f64::from(x) + 0.5, f64::from(y) + 0.5)
                + 30.0
                + 35.0 * f64::from(x) / 320.0)
                .clamp(0.0, 255.0) as u8
        });
        let res = ecc_homography(&scan, &daylight, &EccSettings::default()).unwrap();
        assert!(!res.moved(1.0), "{res:?}");
        let blank = Gray::from_fn(w, h, |_, _| 120);
        assert_eq!(
            ecc_homography(&blank, &daylight, &EccSettings::default()),
            None
        );
        assert_eq!(ecc_homography(&scan, &blank, &EccSettings::default()), None);
        let unrelated = Gray::from_fn(w, h, |x, y| (((x * 13 + y * 29) % 200) + 20) as u8);
        assert_eq!(
            ecc_homography(&scan, &unrelated, &EccSettings::default()),
            None
        );
    }
}
