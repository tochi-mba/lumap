//! Multi-camera fusion in projector space (`multicam-merge`):
//!
//! Combines multiple calibrated views of the same projector scan pixel by pixel:
//! - Reached by any camera (`reached`, `view_count`).
//! - Picks the cleanest, sharpest view per projector pixel and per mapped surface.
//! - Resolves glare/clipping troubles whenever another camera sees the same projector pixel cleanly.
//! - Flags `unsure` pixels where cameras disagree by more than [`DISAGREE_PX`] (e.g. bounced light
//!   inside corners decoding differently from two angles).

use crate::correspondence::Correspondence;
use crate::{trouble, Gray};
use std::collections::HashMap;

/// Cross-camera disagreement threshold in projector pixels before marking `unsure`.
pub const DISAGREE_PX: f64 = 2.0;

/// One camera's decoded scan data aligned onto a projector's coordinate grid.
#[derive(Debug, Clone, Copy)]
pub struct CameraViewInput<'a> {
    /// Logical camera identifier (`"main"`, `"side"`, etc.).
    pub camera_id: &'a str,
    /// Decoded camera-to-projector correspondence map.
    pub corr: &'a Correspondence,
    /// Full-white camera frame.
    pub white: &'a Gray,
    /// Full-black camera frame.
    pub black: &'a Gray,
    /// Optional per-pixel finest-unread stripe map (`255` = unlit).
    pub unread: Option<&'a Gray>,
}

/// Summary of what one camera added to the merged projector map.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CameraContribution {
    /// Camera identifier matching [`CameraViewInput::camera_id`].
    pub camera_id: String,
    /// Projector pixels reached by this camera.
    pub pixels_reached: usize,
    /// Projector pixels where this camera won best quality/sharpness.
    pub pixels_best: usize,
    /// Blind spots (not reached by camera 0) filled by this camera.
    pub blind_spots_filled: usize,
    /// Projector pixels where camera 0 suffered glare/washing/clipping but this camera was clean.
    pub glare_rescued: usize,
    /// Projector pixels where this camera disagreed with another view by `> DISAGREE_PX`.
    pub unsure_pixels: usize,
}

/// Per-projector-pixel fusion result across all participating cameras.
#[derive(Debug, Clone)]
pub struct MergedProjectorMap {
    /// Projector width in pixels.
    pub proj_w: u32,
    /// Projector height in pixels.
    pub proj_h: u32,
    /// Participating camera ids in order (index 0 = Main when present).
    pub camera_ids: Vec<String>,
    /// `255` when at least one camera decoded this projector pixel, `0` otherwise.
    pub reached: Vec<u8>,
    /// Number of cameras reaching each projector pixel.
    pub view_count: Vec<u8>,
    /// Winning camera index per projector pixel (`None` when unreached).
    pub best_camera: Vec<Option<u16>>,
    /// Confidence of the winning camera (`0..=255`).
    pub best_confidence: Vec<u8>,
    /// Sharpness/contrast score of the winning camera at each projector pixel.
    pub best_sharpness: Vec<f32>,
    /// True where views disagree by more than [`DISAGREE_PX`] (for example bounced light).
    pub unsure: Vec<bool>,
    /// True only when *every* camera reaching this projector pixel had trouble (clipped/washed/blur).
    pub trouble_everywhere: Vec<bool>,
    /// Per-camera statistics and additions beyond the primary view.
    pub contributions: Vec<CameraContribution>,
}

#[derive(Debug, Clone, Copy)]
struct Sample {
    cam_idx: u16,
    cam_xy: (u32, u32),
    proj_xy: [f32; 2],
    conf: u8,
    sharpness: f32,
    has_trouble: bool,
}

impl MergedProjectorMap {
    /// Human-readable one-line summary per auxiliary camera describing blind spots and glare fixed.
    #[must_use]
    pub fn summary_lines(&self) -> Vec<String> {
        self.contributions
            .iter()
            .enumerate()
            .map(|(idx, c)| {
                if idx == 0 {
                    format!(
                        "{}: reached {} px (best {} px, {} unsure)",
                        c.camera_id, c.pixels_reached, c.pixels_best, c.unsure_pixels
                    )
                } else {
                    format!(
                        "{}: +{} blind spot px filled, {} glare px rescued, best for {} px ({} unsure)",
                        c.camera_id, c.blind_spots_filled, c.glare_rescued, c.pixels_best, c.unsure_pixels
                    )
                }
            })
            .collect()
    }

    /// Returns `(mean_best_sharpness, sharpest_camera_id)` over `proj_box` (`[x, y, w, h]`).
    #[must_use]
    pub fn surface_focus_score(&self, proj_box: [u32; 4]) -> (f32, Option<&str>) {
        let [bx, by, bw, bh] = proj_box;
        let x0 = bx.min(self.proj_w);
        let y0 = by.min(self.proj_h);
        let x1 = bx.saturating_add(bw).min(self.proj_w);
        let y1 = by.saturating_add(bh).min(self.proj_h);
        let mut cam_sums = vec![(0.0_f64, 0usize); self.camera_ids.len()];
        let mut total = 0.0_f64;
        let mut count = 0usize;

        for py in y0..y1 {
            for px in x0..x1 {
                let idx = (py * self.proj_w + px) as usize;
                if let Some(cam) = self.best_camera[idx] {
                    let s = f64::from(self.best_sharpness[idx]);
                    total += s;
                    count += 1;
                    if let Some(entry) = cam_sums.get_mut(usize::from(cam)) {
                        entry.0 += s;
                        entry.1 += 1;
                    }
                }
            }
        }
        let best_cam = cam_sums
            .iter()
            .enumerate()
            .filter(|(_, (_, c))| *c > 0)
            .max_by(|(_, a), (_, b)| (a.0 / a.1 as f64).total_cmp(&(b.0 / b.1 as f64)))
            .and_then(|(i, _)| self.camera_ids.get(i).map(String::as_str));
        let mean = if count > 0 {
            (total / count as f64) as f32
        } else {
            0.0
        };
        (mean, best_cam)
    }

    /// Fraction of reached pixels inside `proj_box` where *every* camera seeing them had trouble.
    #[must_use]
    pub fn unresolved_trouble_fraction(&self, proj_box: [u32; 4]) -> f64 {
        let [bx, by, bw, bh] = proj_box;
        let x0 = bx.min(self.proj_w);
        let y0 = by.min(self.proj_h);
        let x1 = bx.saturating_add(bw).min(self.proj_w);
        let y1 = by.saturating_add(bh).min(self.proj_h);
        let (mut reached, mut troubled) = (0usize, 0usize);
        for py in y0..y1 {
            for px in x0..x1 {
                let idx = (py * self.proj_w + px) as usize;
                if self.reached[idx] > 0 {
                    reached += 1;
                    if self.trouble_everywhere[idx] {
                        troubled += 1;
                    }
                }
            }
        }
        if reached == 0 {
            0.0
        } else {
            troubled as f64 / reached as f64
        }
    }
}

fn build_local_translation(
    cam0: &CameraViewInput<'_>,
    camk: &CameraViewInput<'_>,
) -> Option<[f64; 2]> {
    // Match shared unambiguous projector pixels via integer lookup from cam0 -> (dx, dy) in cam space.
    let mut cam0_pos: HashMap<(u32, u32), (u32, u32)> = HashMap::new();
    for y in 0..cam0.corr.cam_h {
        for x in 0..cam0.corr.cam_w {
            if let Some(p) = cam0.corr.get(x, y) {
                let px = p.x.round().clamp(0.0, f64::from(cam0.corr.proj_w - 1)) as u32;
                let py = p.y.round().clamp(0.0, f64::from(cam0.corr.proj_h - 1)) as u32;
                cam0_pos.entry((px, py)).or_insert((x, y));
            }
        }
    }
    let mut dxs = Vec::new();
    let mut dys = Vec::new();
    for y in 0..camk.corr.cam_h {
        for x in 0..camk.corr.cam_w {
            if let Some(p) = camk.corr.get(x, y) {
                let px = p.x.round().clamp(0.0, f64::from(camk.corr.proj_w - 1)) as u32;
                let py = p.y.round().clamp(0.0, f64::from(camk.corr.proj_h - 1)) as u32;
                if let Some(&(x0, y0)) = cam0_pos.get(&(px, py)) {
                    dxs.push(f64::from(x0) - f64::from(x));
                    dys.push(f64::from(y0) - f64::from(y));
                }
            }
        }
    }
    if dxs.len() < 4 {
        return None;
    }
    dxs.sort_by(f64::total_cmp);
    dys.sort_by(f64::total_cmp);
    let mid = dxs.len() / 2;
    Some([dxs[mid], dys[mid]])
}

/// Merges every camera view onto a common `(proj_w, proj_h)` grid.
#[must_use]
#[allow(clippy::too_many_lines)]
pub fn merge_projector_views(views: &[CameraViewInput<'_>]) -> MergedProjectorMap {
    let (pw, ph) = views
        .first()
        .map_or((0, 0), |v| (v.corr.proj_w.max(1), v.corr.proj_h.max(1)));
    let n_proj = (pw * ph) as usize;
    let mut buckets: Vec<Vec<Sample>> = vec![Vec::new(); n_proj];
    let camera_ids: Vec<String> = views.iter().map(|v| v.camera_id.to_string()).collect();

    for (cam_idx, v) in views.iter().enumerate() {
        for cy in 0..v.corr.cam_h {
            for cx in 0..v.corr.cam_w {
                let Some(p) = v.corr.get(cx, cy) else {
                    continue;
                };
                if p.x < 0.0 || p.y < 0.0 || p.x >= f64::from(pw) || p.y >= f64::from(ph) {
                    continue;
                }
                let px = (p.x.round() as u32).min(pw - 1);
                let py = (p.y.round() as u32).min(ph - 1);
                let c_idx = (cy * v.corr.cam_w + cx) as usize;
                let w = v.white.get(cx, cy);
                let b = v.black.at(i64::from(cx), i64::from(cy));
                let contrast = f32::from(w.saturating_sub(b));
                let band = v.corr.band(c_idx);
                let conf = v.corr.confidence.get(c_idx).copied().unwrap_or(128);
                let unread_val = v.unread.map_or(0, |u| u.get(cx, cy));
                let has_trouble = w >= trouble::CLIPPED
                    || trouble::washed(w, b)
                    || (unread_val >= 4 && unread_val != trouble::UNLIT);
                let sharpness = (contrast + 1.0) / f32::from(1 + band);
                let idx = (py * pw + px) as usize;
                buckets[idx].push(Sample {
                    cam_idx: cam_idx as u16,
                    cam_xy: (cx, cy),
                    proj_xy: [p.x as f32, p.y as f32],
                    conf,
                    sharpness,
                    has_trouble,
                });
            }
        }
    }

    let mut reached = vec![0u8; n_proj];
    let mut view_count = vec![0u8; n_proj];
    let mut best_camera = vec![None; n_proj];
    let mut best_confidence = vec![0u8; n_proj];
    let mut best_sharpness = vec![0.0_f32; n_proj];
    let mut unsure = vec![false; n_proj];
    let mut trouble_everywhere = vec![false; n_proj];

    let mut contributions: Vec<CameraContribution> = camera_ids
        .iter()
        .map(|id| CameraContribution {
            camera_id: id.clone(),
            pixels_reached: 0,
            pixels_best: 0,
            blind_spots_filled: 0,
            glare_rescued: 0,
            unsure_pixels: 0,
        })
        .collect();

    // Detect cross-camera disagreement (e.g. bounced light) both via bucket spread AND via
    // aligned corresponding pixels against camera 0.
    if views.len() > 1 {
        let cam0 = &views[0];
        for (k, camk) in views.iter().enumerate().skip(1) {
            if let Some([dx, dy]) = build_local_translation(cam0, camk) {
                for cy in 0..camk.corr.cam_h {
                    for cx in 0..camk.corr.cam_w {
                        let Some(pk) = camk.corr.get(cx, cy) else {
                            continue;
                        };
                        let x0 = (f64::from(cx) + dx).round() as i64;
                        let y0 = (f64::from(cy) + dy).round() as i64;
                        if x0 < 0
                            || y0 < 0
                            || x0 >= i64::from(cam0.corr.cam_w)
                            || y0 >= i64::from(cam0.corr.cam_h)
                        {
                            continue;
                        }
                        if let Some(p0) = cam0.corr.get(x0 as u32, y0 as u32) {
                            let dist = (pk.x - p0.x).hypot(pk.y - p0.y);
                            if dist > DISAGREE_PX {
                                let px = (p0.x.round() as u32).min(pw - 1);
                                let py = (p0.y.round() as u32).min(ph - 1);
                                let pidx = (py * pw + px) as usize;
                                if !unsure[pidx] {
                                    unsure[pidx] = true;
                                    contributions[k].unsure_pixels += 1;
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    for (idx, samples) in buckets.iter().enumerate() {
        if samples.is_empty() {
            continue;
        }
        reached[idx] = 255;

        let mut seen_mask = 0u64;
        let mut cam0_present = false;
        let mut cam0_had_trouble = false;
        let mut any_clean = false;

        for s in samples {
            if s.cam_idx < 64 {
                let bit = 1u64 << s.cam_idx;
                if (seen_mask & bit) == 0 {
                    seen_mask |= bit;
                    contributions[usize::from(s.cam_idx)].pixels_reached += 1;
                }
            }
            if s.cam_idx == 0 {
                cam0_present = true;
                if s.has_trouble {
                    cam0_had_trouble = true;
                }
            }
            if !s.has_trouble {
                any_clean = true;
            }
        }
        view_count[idx] = seen_mask.count_ones().min(255) as u8;
        trouble_everywhere[idx] = !any_clean;

        // Also check within-bucket multi-camera projector spread > DISAGREE_PX.
        if samples.len() >= 2 && !unsure[idx] {
            let ref_p = samples[0].proj_xy;
            let _ = samples[0].cam_xy;
            for other in samples.iter().skip(1) {
                let d = (f64::from(other.proj_xy[0]) - f64::from(ref_p[0]))
                    .hypot(f64::from(other.proj_xy[1]) - f64::from(ref_p[1]));
                if d > DISAGREE_PX {
                    unsure[idx] = true;
                    if let Some(c) = contributions.get_mut(usize::from(other.cam_idx)) {
                        c.unsure_pixels += 1;
                    }
                    break;
                }
            }
        }

        // Best camera: prefer clean views over troubled views, then highest (sharpness * conf).
        let winner = samples
            .iter()
            .max_by(|a, b| {
                let a_clean = !a.has_trouble;
                let b_clean = !b.has_trouble;
                a_clean
                    .cmp(&b_clean)
                    .then_with(|| a.sharpness.total_cmp(&b.sharpness))
                    .then_with(|| a.conf.cmp(&b.conf))
            })
            .copied();

        if let Some(best) = winner {
            let cidx = usize::from(best.cam_idx);
            best_camera[idx] = Some(best.cam_idx);
            best_confidence[idx] = best.conf;
            best_sharpness[idx] = best.sharpness;
            contributions[cidx].pixels_best += 1;
            if best.cam_idx != 0 && !cam0_present {
                contributions[cidx].blind_spots_filled += 1;
            }
            if best.cam_idx != 0 && cam0_had_trouble && !best.has_trouble {
                contributions[cidx].glare_rescued += 1;
            }
        }
    }

    MergedProjectorMap {
        proj_w: pw,
        proj_h: ph,
        camera_ids,
        reached,
        view_count,
        best_camera,
        best_confidence,
        best_sharpness,
        unsure,
        trouble_everywhere,
        contributions,
    }
}

/// Result of placing and coarse-scanning a second camera (`multicam-place-by-light`).
#[derive(Debug, Clone, PartialEq)]
pub struct PlacementReport {
    /// Share of projector pixels reached by the new camera that Main missed (`0..=1`).
    pub added_coverage_fraction: f64,
    /// Median projector-pixel disagreement in shared overlap (`0.0` when exact).
    pub median_agreement_px: f64,
    /// Plain summary such as `"Sees 18% the wall camera cannot; agrees within 0.4 px"`.
    pub summary: String,
}

/// Projects REX signal colour `[215, 255, 63, 255]` on every projector pixel no Main camera
/// pixel reaches, leaving already-seen pixels black (`[0, 0, 0, 255]`).
#[must_use]
pub fn unreached_signal_pattern(main_corr: &Correspondence) -> crate::Rgba {
    let pw = main_corr.proj_w.max(1);
    let ph = main_corr.proj_h.max(1);
    let mut reached = vec![false; (pw * ph) as usize];
    for cy in 0..main_corr.cam_h {
        for cx in 0..main_corr.cam_w {
            if let Some(p) = main_corr.get(cx, cy) {
                let px = p.x.round().clamp(0.0, f64::from(pw - 1)) as u32;
                let py = p.y.round().clamp(0.0, f64::from(ph - 1)) as u32;
                reached[(py * pw + px) as usize] = true;
            }
        }
    }
    let mut data = Vec::with_capacity((pw * ph * 4) as usize);
    for r in reached {
        if r {
            data.extend_from_slice(&[0, 0, 0, 255]);
        } else {
            data.extend_from_slice(&[215, 255, 63, 255]);
        }
    }
    crate::Rgba {
        width: pw,
        height: ph,
        data,
    }
}

/// Evaluates how much unseen projector area `aux_corr` adds beyond `main_corr` and how tightly
/// their shared overlap agrees in projector pixels.
#[must_use]
pub fn evaluate_second_camera_addition(
    main_corr: &Correspondence,
    aux_corr: &Correspondence,
) -> PlacementReport {
    let pw = main_corr.proj_w.max(aux_corr.proj_w).max(1);
    let ph = main_corr.proj_h.max(aux_corr.proj_h).max(1);
    let total = (pw * ph) as usize;
    let mut main_reached = vec![false; total];
    let mut main_px_pos: HashMap<(u32, u32), [f64; 2]> = HashMap::new();

    for cy in 0..main_corr.cam_h {
        for cx in 0..main_corr.cam_w {
            if let Some(p) = main_corr.get(cx, cy) {
                let px = p.x.round().clamp(0.0, f64::from(pw - 1)) as u32;
                let py = p.y.round().clamp(0.0, f64::from(ph - 1)) as u32;
                main_reached[(py * pw + px) as usize] = true;
                main_px_pos.entry((px, py)).or_insert([p.x, p.y]);
            }
        }
    }

    let mut aux_seen = vec![false; total];
    let mut added = 0usize;
    let mut errors = Vec::new();
    for cy in 0..aux_corr.cam_h {
        for cx in 0..aux_corr.cam_w {
            if let Some(p) = aux_corr.get(cx, cy) {
                let px = p.x.round().clamp(0.0, f64::from(pw - 1)) as u32;
                let py = p.y.round().clamp(0.0, f64::from(ph - 1)) as u32;
                let idx = (py * pw + px) as usize;
                if !aux_seen[idx] {
                    aux_seen[idx] = true;
                    if !main_reached[idx] {
                        added += 1;
                    }
                    if let Some(&mp) = main_px_pos.get(&(px, py)) {
                        errors.push((p.x - mp[0]).hypot(p.y - mp[1]));
                    }
                }
            }
        }
    }

    let added_coverage_fraction = added as f64 / total.max(1) as f64;
    let median_agreement_px = if errors.is_empty() {
        0.0
    } else {
        errors.sort_by(f64::total_cmp);
        errors[errors.len() / 2]
    };
    let summary = format!(
        "Sees {:.0}% the wall camera cannot; agrees within {:.1} px",
        added_coverage_fraction * 100.0,
        median_agreement_px
    );
    PlacementReport {
        added_coverage_fraction,
        median_agreement_px,
        summary,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;

    fn identity_corr(w: u32, h: u32, min_x: u32, max_x: u32) -> Correspondence {
        let mut proj = vec![[f32::NAN, f32::NAN]; (w * h) as usize];
        let mut confidence = vec![0u8; (w * h) as usize];
        for y in 0..h {
            for x in min_x..max_x.min(w) {
                let i = (y * w + x) as usize;
                proj[i] = [x as f32, y as f32];
                confidence[i] = 220;
            }
        }
        Correspondence {
            cam_w: w,
            cam_h: h,
            proj_w: w,
            proj_h: h,
            proj,
            confidence,
            band: Vec::new(),
        }
    }

    #[test]
    fn aux_camera_fills_main_blind_spots_and_reports_contribution() {
        let main_corr = identity_corr(24, 24, 0, 12);
        let side_corr = identity_corr(24, 24, 8, 24);
        let white = Gray::from_fn(24, 24, |_, _| 200);
        let black = Gray::from_fn(24, 24, |_, _| 20);

        let merged = merge_projector_views(&[
            CameraViewInput {
                camera_id: "main",
                corr: &main_corr,
                white: &white,
                black: &black,
                unread: None,
            },
            CameraViewInput {
                camera_id: "side",
                corr: &side_corr,
                white: &white,
                black: &black,
                unread: None,
            },
        ]);

        assert!(merged.reached.iter().all(|&r| r == 255));
        assert_eq!(merged.contributions[1].blind_spots_filled, 12 * 24);
        assert!(merged
            .summary_lines()
            .iter()
            .any(|l| l.contains("blind spot px filled")));
    }

    #[test]
    fn clean_aux_view_clears_main_glare_trouble() {
        let main_corr = identity_corr(24, 24, 0, 24);
        let side_corr = identity_corr(24, 24, 0, 24);
        // Main clips on x in 6..12.
        let main_white = Gray::from_fn(24, 24, |x, _| if (6..12).contains(&x) { 255 } else { 200 });
        let side_white = Gray::from_fn(24, 24, |_, _| 190);
        let black = Gray::from_fn(24, 24, |_, _| 20);

        let merged = merge_projector_views(&[
            CameraViewInput {
                camera_id: "main",
                corr: &main_corr,
                white: &main_white,
                black: &black,
                unread: None,
            },
            CameraViewInput {
                camera_id: "side",
                corr: &side_corr,
                white: &side_white,
                black: &black,
                unread: None,
            },
        ]);

        assert_eq!(merged.unresolved_trouble_fraction([0, 0, 24, 24]), 0.0);
        assert_eq!(merged.contributions[1].glare_rescued, 6 * 24);
    }

    #[test]
    fn bounced_light_disagreement_flags_unsure_pixels() {
        let main_corr = identity_corr(24, 24, 0, 24);
        let mut side_corr = identity_corr(24, 24, 0, 24);
        // Side camera suffers +4 px bounced-light error inside (8..12, 8..12).
        for y in 8..12 {
            for x in 8..12 {
                side_corr.proj[(y * 24 + x) as usize] = [(x + 4) as f32, y as f32];
            }
        }
        let white = Gray::from_fn(24, 24, |_, _| 200);
        let black = Gray::from_fn(24, 24, |_, _| 20);

        let merged = merge_projector_views(&[
            CameraViewInput {
                camera_id: "main",
                corr: &main_corr,
                white: &white,
                black: &black,
                unread: None,
            },
            CameraViewInput {
                camera_id: "side",
                corr: &side_corr,
                white: &white,
                black: &black,
                unread: None,
            },
        ]);

        assert!(merged.contributions[1].unsure_pixels >= 16);
        assert!(merged.unsure[9 * 24 + 9]);
    }

    #[test]
    fn surface_focus_picks_sharpest_camera_view() {
        let mut main_corr = identity_corr(24, 24, 0, 24);
        main_corr.band = vec![3; 24 * 24]; // blurred / missed finest 3 bands
        let side_corr = identity_corr(24, 24, 0, 24); // exact band 0
        let main_white = Gray::from_fn(24, 24, |_, _| 140);
        let side_white = Gray::from_fn(24, 24, |_, _| 210);
        let black = Gray::from_fn(24, 24, |_, _| 20);

        let merged = merge_projector_views(&[
            CameraViewInput {
                camera_id: "main",
                corr: &main_corr,
                white: &main_white,
                black: &black,
                unread: None,
            },
            CameraViewInput {
                camera_id: "side",
                corr: &side_corr,
                white: &side_white,
                black: &black,
                unread: None,
            },
        ]);

        let (score, best_cam) = merged.surface_focus_score([2, 2, 16, 16]);
        assert_eq!(best_cam, Some("side"));
        assert!(score > 100.0);
    }

    #[test]
    fn unreached_signal_and_placement_report_measure_added_coverage_and_agreement() {
        let main_corr = identity_corr(20, 20, 0, 12);
        let pattern = unreached_signal_pattern(&main_corr);
        // Column x=2 is reached -> black; column x=16 is unreached -> signal [215, 255, 63, 255].
        let reached_i = (5 * 20 + 2) * 4;
        assert_eq!(&pattern.data[reached_i..reached_i + 4], &[0, 0, 0, 255]);
        let unreached_i = (5 * 20 + 16) * 4;
        assert_eq!(
            &pattern.data[unreached_i..unreached_i + 4],
            &[215, 255, 63, 255]
        );

        let mut side_corr = identity_corr(20, 20, 8, 20);
        for y in 0..20 {
            for x in 8..12 {
                side_corr.proj[(y * 20 + x) as usize] = [x as f32 + 0.3, y as f32];
            }
        }
        let report = evaluate_second_camera_addition(&main_corr, &side_corr);
        assert!(
            (report.added_coverage_fraction - 0.40).abs() < 0.02,
            "{report:?}"
        );
        assert!((report.median_agreement_px - 0.3).abs() < 0.1, "{report:?}");
        assert!(report.summary.contains("40%"));
        assert!(report.summary.contains("0.3 px"));
    }
}
