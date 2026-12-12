//! Suggests flat, in-focus, high-contrast bands on a projector where text of a given height
//! (`Clock`, `Notifications`) will read cleanly without crossing depth steps or soft zones.

use super::ScanData;
use lumap_core::geom::Vec2;

/// Ranked rectangular band (`[x, y, w, h]` normalised on a projector) suitable for readable text.
#[derive(Debug, Clone, PartialEq)]
pub struct TextBand {
    /// Projector output id owning this band.
    pub projector: String,
    /// Normalised `[x, y, width, height]` inside that projector (`0..=1`).
    pub rect: [f64; 4],
    /// Readability suitability score in `0.0..=1.0`.
    pub score: f64,
    /// Finest sharp line width in projector pixels (`Some(4 | 8 | 16 | 32 | 64)`).
    pub sharpest_px: Option<u32>,
    /// Mean projector lift (`white - black`) across this band.
    pub lift: u8,
    /// Minimum pixel height this band was checked against.
    pub min_text_px: u32,
    /// Concise UI label summarizing sharpness & contrast.
    pub label: String,
}

impl TextBand {
    /// Converts `rect` into 4 `[x, y]` corner coordinates (`[tl, tr, br, bl]`).
    #[must_use]
    pub fn quad_corners(&self) -> [Vec2; 4] {
        let [x, y, w, h] = self.rect;
        [
            Vec2::new(x, y),
            Vec2::new(x + w, y),
            Vec2::new(x + w, y + h),
            Vec2::new(x, y + h),
        ]
    }
}

/// Evaluates candidate horizontal strips across `scan` and returns up to `limit` flat, sharp,
/// high-contrast bands tall enough for `min_height_px` text.
#[must_use]
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub fn suggest_text_bands(scan: &ScanData, min_height_px: u32, limit: usize) -> Vec<TextBand> {
    if limit == 0 || scan.map.proj_w == 0 || scan.map.proj_h == 0 {
        return Vec::new();
    }
    let pw = scan.map.proj_w;
    let ph = scan.map.proj_h;
    let min_h = (f64::from(min_height_px.max(12)) / f64::from(ph)).clamp(0.08, 0.45);
    let band_h = min_h.max(0.14);
    let rows = 5usize;
    let spans: [(f64, f64); 3] = [(0.06, 0.88), (0.06, 0.44), (0.50, 0.44)];
    let max_sharp = (min_height_px.max(12) / 3).max(8);

    let mut ranked = Vec::new();
    for r in 0..rows {
        let y0 = 0.06 + (0.82 - band_h).max(0.0) * (r as f64 / (rows - 1) as f64);
        for &(x0, w) in &spans {
            if let Some(band) =
                evaluate_band(scan, [x0, y0, w, band_h], pw, ph, max_sharp, min_height_px)
            {
                ranked.push(band);
            }
        }
    }
    ranked.sort_by(|a, b| b.score.total_cmp(&a.score));

    // Keep spatially distinct bands so callers get real placement options rather than sub-crops.
    let mut picked: Vec<TextBand> = Vec::with_capacity(limit);
    for cand in ranked {
        let overlaps = picked.iter().any(|p| {
            let cy_diff = (cand.rect[1] + cand.rect[3] * 0.5) - (p.rect[1] + p.rect[3] * 0.5);
            let cx_diff = (cand.rect[0] + cand.rect[2] * 0.5) - (p.rect[0] + p.rect[2] * 0.5);
            cy_diff.abs() < cand.rect[3] * 0.55 && cx_diff.abs() < 0.28
        });
        if !overlaps {
            picked.push(cand);
            if picked.len() >= limit {
                break;
            }
        }
    }
    picked
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn evaluate_band(
    scan: &ScanData,
    rect: [f64; 4],
    pw: u32,
    ph: u32,
    max_sharp: u32,
    min_text_px: u32,
) -> Option<TextBand> {
    let [rx, ry, rw, rh] = rect;
    let mut total = 0u32;
    let mut seen = 0u32;
    let mut stepped = 0u32;
    let mut cam_pts = Vec::new();
    let mut lift_sum = 0u64;
    let mut black_sum = 0u64;

    let gx = 10u32;
    let gy = 5u32;
    for iy in 0..gy {
        let v = ry + (f64::from(iy) + 0.5) / f64::from(gy) * rh;
        let py = ((v * f64::from(ph)).floor() as u32).min(ph - 1);
        for ix in 0..gx {
            total += 1;
            let u = rx + (f64::from(ix) + 0.5) / f64::from(gx) * rw;
            let px = ((u * f64::from(pw)).floor() as u32).min(pw - 1);
            let Some(cam) = scan.map.get(px, py) else {
                continue;
            };
            seen += 1;
            if scan.steps.is_step(cam) {
                stepped += 1;
            }
            let cx = (cam.x.round() as i64).clamp(0, i64::from(scan.white.width.max(1)) - 1) as u32;
            let cy =
                (cam.y.round() as i64).clamp(0, i64::from(scan.white.height.max(1)) - 1) as u32;
            cam_pts.push((cx, cy));
            let w_val = u64::from(scan.white.get(cx, cy));
            let b_val = u64::from(scan.black.get(cx, cy));
            lift_sum += w_val.saturating_sub(b_val);
            black_sum += b_val;
        }
    }

    if total == 0 || seen * 2 < total {
        return None;
    }
    if stepped * 10 > seen {
        return None;
    }
    let focus = lumap_vision::focus::of(&scan.sharp, cam_pts);
    if focus.sharpest_px.is_some_and(|px| px > max_sharp) {
        return None;
    }
    let lift = (lift_sum / u64::from(seen)).min(255) as u8;
    let black = (black_sum / u64::from(seen)).min(255) as u8;
    let coverage = f64::from(seen) / f64::from(total);
    let sharp_score = focus
        .sharpest_px
        .map_or(0.65, |px| (4.0 / f64::from(px.max(4))).clamp(0.1, 1.0));
    let lift_score = f64::from(lift) / 255.0;
    let dark_bonus = if black <= 40 { 0.12 } else { 0.0 };
    let flatness = 1.0 - (f64::from(stepped) / f64::from(seen)).min(1.0);
    let score =
        (0.40 * sharp_score + 0.35 * lift_score + 0.15 * coverage + 0.10 * flatness + dark_bonus
            - 0.12)
            .clamp(0.0, 1.0);
    let sharp_tag = focus
        .sharpest_px
        .map_or_else(|| "scanned".into(), |px| format!("{px} px"));
    let label = format!("{} · {} lift ({:.0}%)", sharp_tag, lift, score * 100.0);
    Some(TextBand {
        projector: scan.projector.clone(),
        rect,
        score,
        sharpest_px: focus.sharpest_px,
        lift,
        min_text_px,
        label,
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_vision::{Gray, Rgba};

    #[test]
    fn suggests_sharp_flat_band_above_soft_band_for_text() {
        let mut scan = crate::editor::wall::tests::leaning_scan("wall");
        let (cw, ch) = (scan.white.width, scan.white.height);
        // Top half of camera frame: sharp & high lift; bottom half: blurred 32px & dim lift.
        scan.sharp = Rgba::from_fn(cw, ch, |_, y| {
            if y < ch / 2 {
                [95, 95, 98, 100]
            } else {
                [5, 8, 20, 60]
            }
        });
        scan.black = Gray::from_fn(cw, ch, |_, y| if y < ch / 2 { 16 } else { 95 });
        scan.white = Gray::from_fn(cw, ch, |_, y| if y < ch / 2 { 220 } else { 130 });

        let bands = suggest_text_bands(&scan, 48, 3);
        assert!(!bands.is_empty());
        assert!(
            bands[0].rect[1] < 0.45,
            "top sharp half preferred: {:?}",
            bands[0]
        );
        assert!(
            bands[0].sharpest_px.is_some_and(|p| p <= 8),
            "{:?}",
            bands[0]
        );
        assert!(bands[0].lift > 120, "{:?}", bands[0]);
    }
}
