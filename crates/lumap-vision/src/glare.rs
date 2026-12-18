//! Camera glare and stray-light inspection: measures `80x80` glare hotspots (> 30% lift),
//! pale overdrive (> 25%), and stray light landing outside mapped surfaces, resolving each
//! back into projector coordinates for one-click dimming or masking.

use crate::correspondence::Correspondence;
use crate::image::Gray;
use lumap_core::geom::Vec2;

/// Tuning thresholds for camera glare and stray-light checks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GlareSettings {
    /// Sliding window size in camera pixels (default 80x80).
    pub window_px: u32,
    /// Mean lift (`0..=1`) above which an `80x80` window counts as glare (default `0.30`).
    pub glare_threshold: f32,
    /// Lift threshold (`0..=1`) where pale paint reflections risk blowing out (default `0.25`).
    pub pale_threshold: f32,
    /// Lift above which a camera pixel outside any mapped surface counts as stray light (default `0.12`).
    pub stray_threshold: f32,
}

impl Default for GlareSettings {
    fn default() -> Self {
        Self {
            window_px: 80,
            glare_threshold: 0.30,
            pale_threshold: 0.25,
            stray_threshold: 0.12,
        }
    }
}

/// Classification of a detected glare or stray-light issue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlareKind {
    /// Projected light landing outside every mapped surface on this projector.
    StrayLight,
    /// Concentrated `80x80` region exceeding the glare threshold (30%).
    GlareHotspot,
    /// Pale object / paint overdrive above 25%.
    PaleOverdrive,
}

impl GlareKind {
    /// Stable lowercase identifier for JSON output.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::StrayLight => "stray_light",
            Self::GlareHotspot => "glare_hotspot",
            Self::PaleOverdrive => "pale_overdrive",
        }
    }
}

/// One detected glare or stray spot with both camera and projector pixel bounds.
#[derive(Debug, Clone, PartialEq)]
pub struct GlareSpot {
    /// Spot classification.
    pub kind: GlareKind,
    /// Camera bounds `[x0, y0, x1, y1]`.
    pub camera_rect: [u32; 4],
    /// Mapped projector bounds `[x0, y0, x1, y1]`, if resolvable through `Correspondence`.
    pub projector_rect: Option<[u32; 4]>,
    /// Normalised `[x0, y0, x1, y1]` projector bounds in `[0, 1]^2`.
    pub projector_norm_rect: Option<[f64; 4]>,
    /// Mean normalised lift in `0..=1`.
    pub mean_luma: f32,
    /// Peak normalised lift in `0..=1`.
    pub peak_luma: f32,
    /// Surface id responsible when inside a surface, or `None` for unmapped stray light.
    pub surface_id: Option<String>,
}

/// Summary of a projector's glare and stray-light check.
#[derive(Debug, Clone, PartialEq)]
pub struct GlareReport {
    /// Projector id.
    pub projector: String,
    /// Detected hotspots and stray-light spots.
    pub spots: Vec<GlareSpot>,
    /// Maximum `80x80` camera-window mean lift in `0..=1`.
    pub max_window_luma: f32,
    /// Fraction (`0..=1`) of decoded camera pixels outside surfaces receiving stray lift.
    pub stray_fraction: f32,
}

fn point_in_quad(p: Vec2, q: &[Vec2; 4]) -> bool {
    let mut inside = false;
    let mut j = 3;
    for i in 0..4 {
        let yi = q[i].y;
        let yj = q[j].y;
        if (yi > p.y) != (yj > p.y) {
            let x_cross = (q[j].x - q[i].x) * (p.y - yi) / (yj - yi) + q[i].x;
            if p.x < x_cross {
                inside = !inside;
            }
        }
        j = i;
    }
    inside
}

fn projector_bounds_in_rect(
    corr: &Correspondence,
    rect: [u32; 4],
) -> (Option<[u32; 4]>, Option<[f64; 4]>) {
    let (mut px0, mut py0, mut px1, mut py1) = (u32::MAX, u32::MAX, 0u32, 0u32);
    let mut any = false;
    for cy in rect[1]..rect[3].min(corr.cam_h) {
        for cx in rect[0]..rect[2].min(corr.cam_w) {
            if let Some(p) = corr.get(cx, cy) {
                any = true;
                let x = p.x.round().max(0.0) as u32;
                let y = p.y.round().max(0.0) as u32;
                px0 = px0.min(x);
                py0 = py0.min(y);
                px1 = px1.max(x + 1).min(corr.proj_w);
                py1 = py1.max(y + 1).min(corr.proj_h);
            }
        }
    }
    if !any || corr.proj_w == 0 || corr.proj_h == 0 {
        return (None, None);
    }
    let norm = [
        f64::from(px0) / f64::from(corr.proj_w),
        f64::from(py0) / f64::from(corr.proj_h),
        f64::from(px1) / f64::from(corr.proj_w),
        f64::from(py1) / f64::from(corr.proj_h),
    ];
    (Some([px0, py0, px1, py1]), Some(norm))
}

/// Analyzes `lit_photo - dark_photo` against `corr` and `surfaces` (`(surface_id, proj_norm_quad)`).
/// When an unlit anchor is present, `lit_photo` is normalized against `dark_photo` in `f32` first.
#[must_use]
pub fn analyze(
    projector: &str,
    lit_photo: &Gray,
    dark_photo: &Gray,
    corr: &Correspondence,
    surfaces: &[(String, [Vec2; 4])],
    settings: GlareSettings,
) -> GlareReport {
    let g_lit = crate::exposure::anchor_white_gain(lit_photo, dark_photo).unwrap_or(1.0);
    analyze_with_gains(
        projector, lit_photo, dark_photo, corr, surfaces, settings, g_lit, 1.0,
    )
}

/// Same as [`analyze`], dividing `lit_photo` and `dark_photo` by explicit exposure gains in `f32`.
#[must_use]
#[allow(clippy::too_many_lines, clippy::too_many_arguments)]
pub fn analyze_with_gains(
    projector: &str,
    lit_photo: &Gray,
    dark_photo: &Gray,
    corr: &Correspondence,
    surfaces: &[(String, [Vec2; 4])],
    settings: GlareSettings,
    lit_gain: f64,
    dark_gain: f64,
) -> GlareReport {
    let w = lit_photo.width.min(corr.cam_w);
    let h = lit_photo.height.min(corr.cam_h);
    if w == 0 || h == 0 {
        return GlareReport {
            projector: projector.to_string(),
            spots: Vec::new(),
            max_window_luma: 0.0,
            stray_fraction: 0.0,
        };
    }

    let lit_f = crate::exposure::divide_f32(lit_photo, lit_gain);
    let dark_f = crate::exposure::divide_f32(dark_photo, dark_gain);
    let lift: Vec<f32> = (0..(w * h) as usize)
        .map(|i| {
            let l = lit_f.get(i).copied().unwrap_or(0.0);
            let d = dark_f.get(i).copied().unwrap_or(0.0);
            ((l - d) / 255.0).clamp(0.0, 1.0)
        })
        .collect();

    let mut spots = Vec::new();
    let mut outside_total = 0usize;
    let mut outside_stray = 0usize;
    let (mut sx0, mut sy0, mut sx1, mut sy1) = (w, h, 0u32, 0u32);
    let (mut stray_sum, mut stray_peak) = (0.0_f32, 0.0_f32);

    for cy in 0..h {
        for cx in 0..w {
            let Some(p) = corr.get(cx, cy) else {
                continue;
            };
            let pn = Vec2::new(
                p.x / f64::from(corr.proj_w.max(1)),
                p.y / f64::from(corr.proj_h.max(1)),
            );
            let inside_surface = surfaces.iter().any(|(_, q)| point_in_quad(pn, q));
            if !inside_surface {
                outside_total += 1;
                let v = lift[(cy * w + cx) as usize];
                if v > settings.stray_threshold {
                    outside_stray += 1;
                    stray_sum += v;
                    stray_peak = stray_peak.max(v);
                    sx0 = sx0.min(cx);
                    sy0 = sy0.min(cy);
                    sx1 = sx1.max(cx + 1);
                    sy1 = sy1.max(cy + 1);
                }
            }
        }
    }

    let stray_fraction = if outside_total > 0 {
        outside_stray as f32 / outside_total as f32
    } else {
        0.0
    };
    if outside_stray >= 4 && sx1 > sx0 && sy1 > sy0 {
        let cam_rect = [sx0, sy0, sx1, sy1];
        let (projector_rect, projector_norm_rect) = projector_bounds_in_rect(corr, cam_rect);
        spots.push(GlareSpot {
            kind: GlareKind::StrayLight,
            camera_rect: cam_rect,
            projector_rect,
            projector_norm_rect,
            mean_luma: stray_sum / outside_stray as f32,
            peak_luma: stray_peak,
            surface_id: None,
        });
    }

    // Sliding block inspection capped cleanly to frame dimensions.
    let win = settings.window_px.max(4).min(w.min(h));
    let step = (win / 2).max(2);
    let mut max_window_luma = 0.0_f32;
    let mut best_hot: Option<([u32; 4], f32, f32)> = None;
    let mut best_pale: Option<([u32; 4], f32, f32)> = None;

    let mut y = 0;
    while y + win <= h {
        let mut x = 0;
        while x + win <= w {
            let mut sum = 0.0_f32;
            let mut peak = 0.0_f32;
            let mut cnt = 0usize;
            for yy in y..(y + win) {
                for xx in x..(x + win) {
                    let v = lift[(yy * w + xx) as usize];
                    sum += v;
                    peak = peak.max(v);
                    cnt += 1;
                }
            }
            let mean = sum / cnt.max(1) as f32;
            max_window_luma = max_window_luma.max(mean);
            let rect = [x, y, x + win, y + win];
            if mean > settings.glare_threshold && best_hot.is_none_or(|b| mean > b.1) {
                best_hot = Some((rect, mean, peak));
            } else if mean > settings.pale_threshold && best_pale.is_none_or(|b| mean > b.1) {
                best_pale = Some((rect, mean, peak));
            }
            if x + win == w {
                break;
            }
            x = (x + step).min(w - win);
        }
        if y + win == h {
            break;
        }
        y = (y + step).min(h - win);
    }

    for (kind, entry) in [
        (GlareKind::GlareHotspot, best_hot),
        (GlareKind::PaleOverdrive, best_pale),
    ] {
        if let Some((rect, mean_luma, peak_luma)) = entry {
            let cx = u32::midpoint(rect[0], rect[2]);
            let cy = u32::midpoint(rect[1], rect[3]);
            let owner = corr.get(cx, cy).and_then(|p| {
                let pn = Vec2::new(
                    p.x / f64::from(corr.proj_w.max(1)),
                    p.y / f64::from(corr.proj_h.max(1)),
                );
                surfaces
                    .iter()
                    .find(|(_, q)| point_in_quad(pn, q))
                    .map(|(id, _)| id.clone())
            });
            let (projector_rect, projector_norm_rect) = projector_bounds_in_rect(corr, rect);
            spots.push(GlareSpot {
                kind,
                camera_rect: rect,
                projector_rect,
                projector_norm_rect,
                mean_luma,
                peak_luma,
                surface_id: owner,
            });
        }
    }

    GlareReport {
        projector: projector.to_string(),
        spots,
        max_window_luma,
        stray_fraction,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn linear_corr(cw: u32, ch: u32, pw: u32, ph: u32) -> Correspondence {
        let mut proj = Vec::with_capacity((cw * ch) as usize);
        for y in 0..ch {
            for x in 0..cw {
                proj.push([
                    (f32::from(x as u16) + 0.5) * (pw as f32 / cw as f32),
                    (f32::from(y as u16) + 0.5) * (ph as f32 / ch as f32),
                ]);
            }
        }
        Correspondence {
            cam_w: cw,
            cam_h: ch,
            proj_w: pw,
            proj_h: ph,
            proj,
            confidence: vec![200; (cw * ch) as usize],
            band: Vec::new(),
        }
    }

    #[test]
    fn clean_scene_passes_with_no_spots() {
        let corr = linear_corr(160, 120, 1600, 1200);
        let dark = Gray::new(160, 120);
        let lit = Gray {
            width: 160,
            height: 120,
            data: vec![15; 160 * 120],
        };
        let surf = [(
            "wall".into(),
            [
                Vec2::new(0.0, 0.0),
                Vec2::new(1.0, 0.0),
                Vec2::new(1.0, 1.0),
                Vec2::new(0.0, 1.0),
            ],
        )];
        let report = analyze("left", &lit, &dark, &corr, &surf, GlareSettings::default());
        assert!(report.spots.is_empty(), "{report:?}");
    }

    #[test]
    fn detects_stray_light_and_hotspot_mapped_back_to_projector() {
        let corr = linear_corr(160, 120, 1600, 1200);
        let dark = Gray::new(160, 120);
        let mut lit = Gray::new(160, 120);
        // Glare hotspot inside surface [0.1..0.6] -> camera [16..96, 12..72]
        for y in 12..100 {
            for x in 16..104 {
                lit.data[(y * 160 + x) as usize] = 140; // ~0.55 lift
            }
        }
        // Stray spot outside surface (right side x=120..140, y=20..40)
        for y in 20..40 {
            for x in 120..140 {
                lit.data[(y * 160 + x) as usize] = 90;
            }
        }
        let surf = [(
            "main".into(),
            [
                Vec2::new(0.05, 0.05),
                Vec2::new(0.65, 0.05),
                Vec2::new(0.65, 0.85),
                Vec2::new(0.05, 0.85),
            ],
        )];
        let report = analyze("left", &lit, &dark, &corr, &surf, GlareSettings::default());
        assert!(report
            .spots
            .iter()
            .any(|s| s.kind == GlareKind::GlareHotspot && s.surface_id.as_deref() == Some("main")));
        let stray = report
            .spots
            .iter()
            .find(|s| s.kind == GlareKind::StrayLight)
            .unwrap();
        assert!(stray.surface_id.is_none());
        let prect = stray.projector_rect.unwrap();
        assert!(prect[0] >= 1190 && prect[2] <= 1410, "{prect:?}");
    }
}
