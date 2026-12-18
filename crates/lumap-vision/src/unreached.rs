//! Unreached camera pixels and occluding edges from a projector's white/black scan photos.
//!
//! When a nearer object (an open door, a furniture edge, a fixture) blocks the projector's beam,
//! the shadow cast beside it has `white - black` near zero inside the lit room footprint. Storing
//! that unreached mask and the boundary edges adjacent to lit pixels lets the editor and lab warn
//! when a surface sits right next to an external shadow edge rather than mistaking the shadow for
//! part of the object.

use crate::image::{Gray, Rgba};

/// Threshold below which `white - black` inside the scan footprint counts as unreached shadow.
pub const SHADOW_LIFT_MAX: u8 = 10;
/// Default minimum direct-light swing (from 8 to 64 px stripes) for a pixel to count as reached.
pub const DEFAULT_MIN_DIRECT: u8 = 4;

/// Per-scan unreached pixel mask and occluding edge mask in camera coordinates.
#[derive(Debug, Clone, PartialEq)]
pub struct UnreachedReport {
    /// Camera-resolution mask (`255` = inside lit bounding box yet unreached by projector light).
    pub mask: Gray,
    /// Camera-resolution boundary mask (`255` = unreached pixel directly bordering a lit pixel).
    pub occluder_edges: Gray,
    /// Fraction of pixels within the lit bounding box that received no projector light (`0..=1`).
    pub unreached_fraction: f64,
}

/// Computes which camera pixels inside `lit` received no projector light and marks occluding
/// shadow boundaries.
#[must_use]
pub fn compute(white: &Gray, black: &Gray, lit: Option<[u32; 4]>) -> UnreachedReport {
    let (w, h) = (white.width.min(black.width), white.height.min(black.height));
    let mut mask = Gray::new(w, h);
    if w == 0 || h == 0 {
        return empty_report(w, h);
    }
    let Some(bounds) = clamp_bounds(lit, w, h) else {
        return empty_report(w, h);
    };
    let [x0, y0, x1, y1] = bounds;
    let mut total = 0u64;
    let mut dark = 0u64;
    for y in y0..=y1 {
        for x in x0..=x1 {
            total += 1;
            let lift = white.get(x, y).saturating_sub(black.get(x, y));
            if lift < SHADOW_LIFT_MAX {
                mask.set(x, y, 255);
                dark += 1;
            }
        }
    }
    finish_report(mask, bounds, dark, total)
}

/// Computes unreached pixels from the direct-light image (`scan.direct`) so a shadow that merely
/// glows with bounced light still counts as unreached while dark wood with direct light counts as
/// reached.
#[must_use]
pub fn compute_from_direct(
    direct: &Gray,
    lit: Option<[u32; 4]>,
    min_direct: u8,
) -> UnreachedReport {
    let (w, h) = (direct.width, direct.height);
    let mut mask = Gray::new(w, h);
    if w == 0 || h == 0 {
        return empty_report(w, h);
    }
    let Some(bounds) = clamp_bounds(lit, w, h) else {
        return empty_report(w, h);
    };
    let [x0, y0, x1, y1] = bounds;
    let mut total = 0u64;
    let mut dark = 0u64;
    for y in y0..=y1 {
        for x in x0..=x1 {
            total += 1;
            if direct.get(x, y) < min_direct {
                mask.set(x, y, 255);
                dark += 1;
            }
        }
    }
    finish_report(mask, bounds, dark, total)
}

/// Computes unreached pixels using `direct` when present and matching `white`/`black` dimensions,
/// otherwise falling back to [`compute`] on `white - black`.
#[must_use]
pub fn compute_with_direct(
    white: &Gray,
    black: &Gray,
    direct: Option<&Gray>,
    lit: Option<[u32; 4]>,
    min_direct: u8,
) -> UnreachedReport {
    if let Some(d) = direct {
        if d.width == white.width
            && d.height == white.height
            && d.width == black.width
            && d.height == black.height
        {
            return compute_from_direct(d, lit, min_direct);
        }
    }
    compute(white, black, lit)
}

fn empty_report(w: u32, h: u32) -> UnreachedReport {
    UnreachedReport {
        mask: Gray::new(w, h),
        occluder_edges: Gray::new(w, h),
        unreached_fraction: 0.0,
    }
}

fn clamp_bounds(lit: Option<[u32; 4]>, w: u32, h: u32) -> Option<[u32; 4]> {
    let [x0, y0, x1, y1] = lit.unwrap_or([0, 0, w - 1, h - 1]);
    let (x0, x1) = (x0.min(w - 1), x1.min(w - 1));
    let (y0, y1) = (y0.min(h - 1), y1.min(h - 1));
    (x1 >= x0 && y1 >= y0).then_some([x0, y0, x1, y1])
}

fn finish_report(mask: Gray, [x0, y0, x1, y1]: [u32; 4], dark: u64, total: u64) -> UnreachedReport {
    let mut occluder_edges = Gray::new(mask.width, mask.height);
    for y in y0..=y1 {
        for x in x0..=x1 {
            if mask.get(x, y) == 0 {
                continue;
            }
            let touches_lit = (x > x0 && mask.get(x - 1, y) == 0)
                || (x < x1 && mask.get(x + 1, y) == 0)
                || (y > y0 && mask.get(x, y - 1) == 0)
                || (y < y1 && mask.get(x, y + 1) == 0);
            if touches_lit {
                occluder_edges.set(x, y, 255);
            }
        }
    }
    let unreached_fraction = if total > 0 {
        dark as f64 / total as f64
    } else {
        0.0
    };
    UnreachedReport {
        mask,
        occluder_edges,
        unreached_fraction,
    }
}

/// Checks a narrow collar outside each side of a surface's camera bounding box `[x, y, w, h]` and
/// returns a plain warning when a nearer object blocks projector light beside an edge.
#[must_use]
pub fn surface_occlusion_note(report: &UnreachedReport, cam_box: [u32; 4]) -> Option<String> {
    let [bx, by, bw, bh] = cam_box;
    let (cw, ch) = (report.mask.width, report.mask.height);
    if cw == 0 || ch == 0 || bw == 0 || bh == 0 {
        return None;
    }
    let band = 8u32;
    let bx1 = (bx + bw).min(cw);
    let by1 = (by + bh).min(ch);
    let ratio = |x0: u32, y0: u32, x1: u32, y1: u32| -> f64 {
        let (x0, x1) = (x0.min(cw), x1.min(cw));
        let (y0, y1) = (y0.min(ch), y1.min(ch));
        if x1 <= x0 || y1 <= y0 {
            return 0.0;
        }
        let mut count = 0u32;
        let mut hit = 0u32;
        for y in y0..y1 {
            for x in x0..x1 {
                count += 1;
                if report.mask.get(x, y) > 0 {
                    hit += 1;
                }
            }
        }
        if count == 0 {
            0.0
        } else {
            f64::from(hit) / f64::from(count)
        }
    };
    let sides = [
        ("left", ratio(bx.saturating_sub(band), by, bx, by1)),
        ("right", ratio(bx1, by, (bx1 + band).min(cw), by1)),
        ("top", ratio(bx, by.saturating_sub(band), bx1, by)),
        ("bottom", ratio(bx, by1, bx1, (by1 + band).min(ch))),
    ];
    let best = sides
        .into_iter()
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .filter(|(_, s)| *s >= 0.35)?;
    Some(format!(
        "light blocked beside its {} edge by a nearer object",
        best.0
    ))
}

/// Renders an inspection image for `GET /lab/scan/<id>/unreached.png`: dark red wash over
/// unreached shadow pixels and bright amber lines along occluding edges over `white`.
#[must_use]
pub fn preview_rgba(white: &Gray, report: &UnreachedReport) -> Rgba {
    let (w, h) = (report.mask.width, report.mask.height);
    Rgba::from_fn(w, h, |x, y| {
        let base = if x < white.width && y < white.height {
            white.get(x, y)
        } else {
            0
        };
        if report.occluder_edges.get(x, y) > 0 {
            [255, 196, 48, 255]
        } else if report.mask.get(x, y) > 0 {
            [base.saturating_add(110), base / 3, base / 3, 255]
        } else {
            [base / 2, base / 2, base / 2, 255]
        }
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn detects_shadow_mask_occluder_edge_and_side_note() {
        let black = Gray::from_fn(40, 30, |_, _| 20);
        // Right half (x >= 20) lit by projector; left half (x < 20) shadowed by a door edge.
        let white = Gray::from_fn(40, 30, |x, _| if x < 20 { 22 } else { 180 });
        let report = compute(&white, &black, Some([5, 2, 35, 27]));
        assert!(report.unreached_fraction > 0.3 && report.unreached_fraction < 0.7);
        assert_eq!(report.mask.get(15, 10), 255);
        assert_eq!(report.mask.get(25, 10), 0);
        assert_eq!(report.occluder_edges.get(19, 10), 255);

        let note = surface_occlusion_note(&report, [20, 6, 12, 16]).unwrap();
        assert_eq!(
            note,
            "light blocked beside its left edge by a nearer object"
        );
        assert!(surface_occlusion_note(&report, [26, 6, 10, 16]).is_none());
    }

    #[test]
    fn synthetic_room_obstacle_casts_bounded_shadow_island() {
        let black = Gray::from_fn(80, 60, |_, _| 18);
        // Illuminated room wall with an interior 20x20 cast shadow island from [30..50, 20..40].
        let white = Gray::from_fn(80, 60, |x, y| {
            if (30..50).contains(&x) && (20..40).contains(&y) {
                20
            } else {
                210
            }
        });
        let report = compute(&white, &black, Some([10, 10, 69, 49]));
        // 400 dark pixels inside 60*40 = 2400 lit footprint (~0.1667).
        assert!((report.unreached_fraction - (400.0 / 2400.0)).abs() < 0.01);
        assert_eq!(report.mask.get(40, 30), 255);
        assert_eq!(report.mask.get(15, 15), 0);
        assert_eq!(report.occluder_edges.get(30, 25), 255);
        assert_eq!(report.occluder_edges.get(49, 25), 255);

        let rgba = preview_rgba(&white, &report);
        assert_eq!(rgba.width, 80);
        assert_eq!(rgba.height, 60);
        let idx = (25 * 80 + 30) * 4;
        assert_eq!(&rgba.data[idx..idx + 4], &[255, 196, 48, 255]);
    }

    #[test]
    fn glowing_shadow_counts_as_unreached_under_direct_light_while_dark_wood_is_reached() {
        let black = Gray::from_fn(40, 30, |_, _| 15);
        // x < 15: shadow behind a chair that glows with bounced light (white-black = 40, direct = 1).
        // 15..25: dark wood directly lit (white-black = 9, direct = 9).
        // x >= 25: bright wall (white-black = 140, direct = 140).
        let white = Gray::from_fn(40, 30, |x, _| {
            if x < 15 {
                55
            } else if x < 25 {
                24
            } else {
                155
            }
        });
        let direct = Gray::from_fn(40, 30, |x, _| {
            if x < 15 {
                1
            } else if x < 25 {
                9
            } else {
                140
            }
        });
        let old = compute(&white, &black, None);
        assert_eq!(
            old.mask.get(5, 15),
            0,
            "brightness-only misses glowing shadow"
        );
        assert_eq!(old.mask.get(20, 15), 255, "brightness-only drops dark wood");

        let by_direct =
            compute_with_direct(&white, &black, Some(&direct), None, DEFAULT_MIN_DIRECT);
        assert_eq!(
            by_direct.mask.get(5, 15),
            255,
            "glowing shadow is unreached"
        );
        assert_eq!(by_direct.occluder_edges.get(14, 15), 255);
        assert_eq!(by_direct.mask.get(20, 15), 0, "dark wood is reached");
        assert_eq!(by_direct.mask.get(30, 15), 0);

        let fallback = compute_with_direct(&white, &black, None, None, DEFAULT_MIN_DIRECT);
        assert_eq!(fallback, old);
    }
}
