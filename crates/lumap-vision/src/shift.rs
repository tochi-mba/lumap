//! How far the camera has moved since a scan.
//!
//! A scan's map is from camera pixels to projector pixels, so it holds only while the camera
//! stays where it was. A phone on a stand gets nudged; on a test rig a scan taken before a
//! nudge put every outline a few pixels off and nothing said why. This compares a photo now
//! with the scan's own photo of the room and finds the shift between them.
//!
//! The light differs between the two (the scan's photo is under the projector's white, a photo
//! now under whatever is playing), so the pictures are compared by where they change, not by
//! how bright they are: gradient magnitude, normalised cross-correlation, a coarse search over
//! the whole reach and a fine one around its best.

use crate::Gray;

/// The longer side of the picture the coarse search works on.
const COARSE: u32 = 240;
/// The least normalised correlation that counts as a match.
pub const SURE: f64 = 0.35;

/// The camera's shift since the scan: what was at `(x, y)` in the scan's photo is at
/// `(x + dx, y + dy)` in the photo now, in camera pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shift {
    /// Across.
    pub dx: f64,
    /// Down.
    pub dy: f64,
    /// How well the pictures match at that shift, -1 to 1: under [`SURE`] the answer is a
    /// guess (the view changed too much, or shows too little).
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

/// The shift of `now` from `scan`, searched up to `reach` camera pixels either way. `None` when
/// the pictures differ in size or have nothing to match on (a blank picture).
pub fn estimate(scan: &Gray, now: &Gray, reach: u32) -> Option<Shift> {
    if scan.width != now.width || scan.height != now.height || scan.width < 8 || scan.height < 8 {
        return None;
    }
    let factor = (scan.width.max(scan.height) / COARSE).max(1);
    let (a, w, h) = edges(&shrink(scan, factor));
    let (b, _, _) = edges(&shrink(now, factor));
    let r = i64::from(reach.div_ceil(factor)).min(i64::from(w.min(h)) / 3);
    let mut best: Option<(f64, i64, i64)> = None;
    for dy in -r..=r {
        for dx in -r..=r {
            if let Some(s) = ncc(&a, &b, w, h, dx, dy, 1) {
                if best.is_none_or(|(bs, ..)| s > bs) {
                    best = Some((s, dx, dy));
                }
            }
        }
    }
    let (_, cx, cy) = best?;
    if factor == 1 {
        return refine(&a, &b, w, h, cx, cy, 0, 1);
    }
    let (a, w, h) = edges(&shrink(scan, 1));
    let (b, _, _) = edges(&shrink(now, 1));
    let f = i64::from(factor);
    refine(&a, &b, w, h, cx * f, cy * f, f + 1, 2)
}

/// The best shift within `span` of `(cx, cy)`, to a fraction of a pixel.
#[allow(clippy::too_many_arguments)]
fn refine(
    a: &[f32],
    b: &[f32],
    w: u32,
    h: u32,
    cx: i64,
    cy: i64,
    span: i64,
    stride: usize,
) -> Option<Shift> {
    let at = |dx: i64, dy: i64| ncc(a, b, w, h, dx, dy, stride);
    let mut best: Option<(f64, i64, i64)> = None;
    for dy in cy - span..=cy + span {
        for dx in cx - span..=cx + span {
            if let Some(s) = at(dx, dy) {
                if best.is_none_or(|(bs, ..)| s > bs) {
                    best = Some((s, dx, dy));
                }
            }
        }
    }
    let (score, x, y) = best?;
    // A parabola through the peak and its neighbours places it between pixels.
    let part = |minus: Option<f64>, plus: Option<f64>| match (minus, plus) {
        (Some(m), Some(p)) => {
            let curve = m - 2.0 * score + p;
            if curve < -1e-9 {
                (0.5 * (m - p) / curve).clamp(-0.5, 0.5)
            } else {
                0.0
            }
        }
        _ => 0.0,
    };
    Some(Shift {
        dx: x as f64 + part(at(x - 1, y), at(x + 1, y)),
        dy: y as f64 + part(at(x, y - 1), at(x, y + 1)),
        score,
    })
}

/// The picture shrunk by a whole `factor`, averaging each block.
fn shrink(g: &Gray, factor: u32) -> (Vec<f32>, u32, u32) {
    let f = factor.max(1);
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

/// Gradient magnitude: where the picture changes, whatever its light.
fn edges((v, w, h): &(Vec<f32>, u32, u32)) -> (Vec<f32>, u32, u32) {
    let (w, h) = (*w as usize, *h as usize);
    let mut out = vec![0.0f32; w * h];
    for y in 1..h.saturating_sub(1) {
        for x in 1..w.saturating_sub(1) {
            let gx = v[y * w + x + 1] - v[y * w + x - 1];
            let gy = v[(y + 1) * w + x] - v[(y - 1) * w + x];
            out[y * w + x] = gx.hypot(gy);
        }
    }
    (out, w as u32, h as u32)
}

/// Normalised cross-correlation of `a` at `(x, y)` with `b` at `(x + dx, y + dy)` over where
/// they overlap, sampling every `stride`th pixel. `None` when they overlap by under half, or
/// either is flat there.
fn ncc(a: &[f32], b: &[f32], w: u32, h: u32, dx: i64, dy: i64, stride: usize) -> Option<f64> {
    let (w, h) = (i64::from(w), i64::from(h));
    let (x0, x1) = ((-dx).max(0), (w - dx).min(w));
    let (y0, y1) = ((-dy).max(0), (h - dy).min(h));
    if (x1 - x0) * (y1 - y0) * 2 < w * h {
        return None;
    }
    let (mut n, mut sa, mut sb, mut saa, mut sbb, mut sab) = (0.0f64, 0.0, 0.0, 0.0, 0.0, 0.0);
    for y in (y0..y1).step_by(stride) {
        let (ra, rb) = ((y * w) as usize, ((y + dy) * w) as usize);
        for x in (x0..x1).step_by(stride) {
            let va = f64::from(a[ra + x as usize]);
            let vb = f64::from(b[rb + (x + dx) as usize]);
            n += 1.0;
            sa += va;
            sb += vb;
            saa += va * va;
            sbb += vb * vb;
            sab += va * vb;
        }
    }
    let cov = sab - sa * sb / n;
    let (va, vb) = (saa - sa * sa / n, sbb - sb * sb / n);
    if va <= 1e-6 * n || vb <= 1e-6 * n {
        return None;
    }
    Some(cov / (va * vb).sqrt())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    /// A room-like picture: blocks of furniture and some texture, from a hash.
    fn room(w: u32, h: u32, shift: (i64, i64), gain: f64, lift: f64) -> Gray {
        Gray::from_fn(w, h, |x, y| {
            let (x, y) = (i64::from(x) - shift.0, i64::from(y) - shift.1);
            let block = ((x.div_euclid(37) * 7 + y.div_euclid(29) * 13) % 5) as f64 * 30.0;
            let mut s = (x.wrapping_mul(73_856_093) ^ y.wrapping_mul(19_349_663)) as u64;
            s ^= s >> 13;
            let grain = (s % 23) as f64;
            (lift + gain * (40.0 + block + grain)).clamp(0.0, 255.0) as u8
        })
    }

    #[test]
    fn a_nudged_camera_is_found_under_different_light() {
        let scan = room(640, 360, (0, 0), 1.0, 0.0);
        // Moved 7 right and 4 up, darker and lifted: another light on the room.
        let now = room(640, 360, (7, -4), 0.6, 20.0);
        let s = estimate(&scan, &now, 40).unwrap();
        assert!(
            (s.dx - 7.0).abs() < 0.6 && (s.dy + 4.0).abs() < 0.6,
            "{s:?}"
        );
        assert!(s.sure(), "{s:?}");
        assert!((s.distance() - 65f64.sqrt()).abs() < 0.8);
        // Not moved.
        let still = estimate(&scan, &scan, 40).unwrap();
        assert!(still.distance() < 0.5 && still.score > 0.99, "{still:?}");
        // A small picture is searched at its own size.
        let small = estimate(
            &room(120, 80, (0, 0), 1.0, 0.0),
            &room(120, 80, (3, 2), 1.0, 0.0),
            10,
        )
        .unwrap();
        assert!(
            (small.dx - 3.0).abs() < 0.6 && (small.dy - 2.0).abs() < 0.6,
            "{small:?}"
        );
    }

    #[test]
    fn nothing_to_match_gives_no_answer() {
        let blank = Gray::from_fn(320, 180, |_, _| 90);
        let scan = room(320, 180, (0, 0), 1.0, 0.0);
        assert_eq!(estimate(&scan, &blank, 20), None);
        assert_eq!(estimate(&scan, &Gray::new(160, 90), 20), None);
        assert_eq!(estimate(&Gray::new(4, 4), &Gray::new(4, 4), 2), None);
        // A different room: an answer, but not a sure one.
        let other = Gray::from_fn(320, 180, |x, y| ((x * 7 + y * 3) % 251) as u8);
        if let Some(s) = estimate(&scan, &other, 20) {
            assert!(!s.sure(), "{s:?}");
        }
    }
}
