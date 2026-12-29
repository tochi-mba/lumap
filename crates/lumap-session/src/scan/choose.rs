//! Wires [`ScanData`] into `lumap_vision::room_model::{choose, worth_having}` to pick up to ten
//! worth-having surfaces and build the plain-English finish sheet for a scan.

use super::ScanData;
use lumap_core::geom::Vec2;
use lumap_vision::room_model::choose::{
    choose_surfaces, ChoiceResult, ChoiceTuning, FaceSignals,
};
use lumap_vision::room_model::model::{RoomFace, RoomModel};
use lumap_vision::room_model::worth_having::{build_finish_sheet, overlap_iou, FinishSheet};

/// Border band (fraction of width/height) treated as the projector's frame edge.
const FRAME_EDGE_BAND: f64 = 0.02;
/// Maximum sampling grid per axis inside a face when measuring brightness gain and focus.
const SAMPLE_GRID: usize = 8;
/// Minimum `IoU` required to reuse a `scan.stretch` entry for a `RoomFace`.
const STRETCH_MATCH_IOU: f64 = 0.50;

impl ScanData {
    /// Picks up to ten worth-having surfaces from this scan's [`RoomModel`] using measured
    /// brightness gain, focus, edge support, stretch, and frame-edge overlap.
    #[must_use]
    pub fn choose_surfaces(&self) -> ChoiceResult {
        choose_for_scan(self, &ChoiceTuning::default())
    }

    /// Builds the plain-English post-scan finish sheet (at most ten chosen rows plus
    /// `"More found (N)"`) from this scan's [`RoomModel`].
    #[must_use]
    pub fn finish_sheet(&self) -> FinishSheet {
        finish_sheet_for_scan(self)
    }
}

/// Computes [`ChoiceResult`] for `scan` under `tuning`.
#[must_use]
pub fn choose_for_scan(scan: &ScanData, tuning: &ChoiceTuning) -> ChoiceResult {
    let model = scan.room_model();
    if model.face.is_empty() {
        return ChoiceResult::default();
    }
    let signals = face_signals(scan, &model);
    let lit_area_px = scan.lit.map_or_else(
        || f64::from(scan.corr.proj_w) * f64::from(scan.corr.proj_h),
        |[l, t, r, b]| f64::from(r.saturating_sub(l)) * f64::from(b.saturating_sub(t)),
    );
    choose_surfaces(
        &model,
        &signals,
        scan.corr.proj_w,
        scan.corr.proj_h,
        lit_area_px,
        tuning,
    )
}

/// Builds a plain-English [`FinishSheet`] for `scan` using default tuning.
#[must_use]
pub fn finish_sheet_for_scan(scan: &ScanData) -> FinishSheet {
    build_finish_sheet(&choose_for_scan(scan, &ChoiceTuning::default()))
}

/// Measures per-face [`FaceSignals`] from `scan`'s photos, sharpness map, correspondence map,
/// stretch list, and `model`'s line provenance.
#[must_use]
pub fn face_signals(scan: &ScanData, model: &RoomModel) -> Vec<FaceSignals> {
    model
        .face
        .iter()
        .map(|face| {
            let poly = model
                .face_polygon(face)
                .unwrap_or_else(|| face.frame.map(|[x, y]| Vec2::new(x, y)).to_vec());
            let (light_gain, focus) = sample_light_and_focus(scan, &poly);
            FaceSignals {
                face_id: face.id.clone(),
                light_gain,
                focus,
                seen: mean_edge_seen(model, face),
                stretch: matching_stretch(scan, &poly),
                frame_edge_share: frame_edge_share(&poly, scan.corr.proj_w, scan.corr.proj_h),
                corner_shake_px: 0.0,
                keep_dark: face.kind == "keep_dark",
            }
        })
        .collect()
}

fn sample_light_and_focus(scan: &ScanData, poly: &[Vec2]) -> (f64, f64) {
    let has_wb = scan.white.width > 0
        && scan.white.height > 0
        && scan.white.width == scan.black.width
        && scan.white.height == scan.black.height;
    let has_sharp = scan.sharp.width == scan.white.width && scan.sharp.height == scan.white.height;
    if !has_wb || poly.len() < 3 {
        return (100.0, 1.0);
    }
    let Some((x0, y0, x1, y1)) = bbox(poly) else {
        return (100.0, 1.0);
    };
    let (w, h) = (scan.white.width, scan.white.height);
    let mut gain_sum = 0.0_f64;
    let mut focus_sum = 0.0_f64;
    let mut count = 0usize;
    for gy in 0..SAMPLE_GRID {
        let ty = (gy as f64 + 0.5) / SAMPLE_GRID as f64;
        let py = y0 + (y1 - y0) * ty;
        for gx in 0..SAMPLE_GRID {
            let tx = (gx as f64 + 0.5) / SAMPLE_GRID as f64;
            let px = x0 + (x1 - x0) * tx;
            let p = Vec2::new(px, py);
            if !point_in_poly(p, poly) {
                continue;
            }
            let cam = sample_cam_pixel(scan, p, w, h);
            let Some((cx, cy)) = cam else {
                continue;
            };
            let idx = cy as usize * w as usize + cx as usize;
            let w_val = f64::from(*scan.white.data.get(idx).unwrap_or(&0));
            let b_val = f64::from(*scan.black.data.get(idx).unwrap_or(&0));
            gain_sum += (w_val - b_val).max(0.0);
            if has_sharp {
                let s_idx = idx * 4;
                let s_val = f64::from(*scan.sharp.data.get(s_idx).unwrap_or(&255));
                focus_sum += s_val / 255.0;
            }
            count += 1;
        }
    }
    if count == 0 {
        return (100.0, 1.0);
    }
    let denom = count as f64;
    let focus = if has_sharp { focus_sum / denom } else { 1.0 };
    ((gain_sum / denom).max(1.0), focus.clamp(0.0, 1.0))
}

fn sample_cam_pixel(scan: &ScanData, proj: Vec2, w: u32, h: u32) -> Option<(u32, u32)> {
    let px = proj.x.floor();
    let py = proj.y.floor();
    if px >= 0.0 && py >= 0.0 && px < f64::from(scan.map.proj_w) && py < f64::from(scan.map.proj_h)
    {
        if let Some(c) = scan.map.reading(px as u32, py as u32) {
            if c.is_finite() && c.x >= 0.0 && c.y >= 0.0 && c.x < f64::from(w) && c.y < f64::from(h)
            {
                return Some((c.x as u32, c.y as u32));
            }
        }
    }
    if px >= 0.0 && py >= 0.0 && px < f64::from(w) && py < f64::from(h) {
        Some((px as u32, py as u32))
    } else {
        None
    }
}

fn mean_edge_seen(model: &RoomModel, face: &RoomFace) -> f64 {
    let mut sum = 0.0_f64;
    let mut count = 0usize;
    for lid in &face.line_loop {
        if let Some(line) = model.line.iter().find(|l| l.id == *lid) {
            sum += line.seen.clamp(0.0, 1.0);
            count += 1;
        }
    }
    if count == 0 {
        1.0
    } else {
        sum / count as f64
    }
}

fn matching_stretch(scan: &ScanData, poly: &[Vec2]) -> f64 {
    let mut best_iou = STRETCH_MATCH_IOU;
    let mut best_stretch = 1.0_f64;
    for (i, sug) in scan.found.iter().enumerate() {
        let iou = overlap_iou(poly, &sug.points);
        if iou >= best_iou {
            if let Some(Some(s)) = scan.stretch.get(i).copied() {
                if s.is_finite() && s >= 1.0 {
                    best_iou = iou;
                    best_stretch = s;
                }
            }
        }
    }
    best_stretch
}

fn frame_edge_share(poly: &[Vec2], proj_w: u32, proj_h: u32) -> f64 {
    if poly.len() < 3 || proj_w == 0 || proj_h == 0 {
        return 0.0;
    }
    let w = f64::from(proj_w);
    let h = f64::from(proj_h);
    let mx = w * FRAME_EDGE_BAND;
    let my = h * FRAME_EDGE_BAND;
    let on_edge = |p: Vec2| p.x <= mx || p.x >= w - mx || p.y <= my || p.y >= h - my;
    let mut border = 0.0_f64;
    let mut total = 0.0_f64;
    for i in 0..poly.len() {
        let a = poly[i];
        let b = poly[(i + 1) % poly.len()];
        let len = a.distance(b);
        if len.is_finite() {
            total += len;
            if on_edge(a) && on_edge(b) {
                border += len;
            }
        }
    }
    if total <= 1e-6 {
        0.0
    } else {
        (border / total).clamp(0.0, 1.0)
    }
}

fn bbox(poly: &[Vec2]) -> Option<(f64, f64, f64, f64)> {
    if poly.is_empty() {
        return None;
    }
    let (mut x0, mut y0) = (f64::INFINITY, f64::INFINITY);
    let (mut x1, mut y1) = (f64::NEG_INFINITY, f64::NEG_INFINITY);
    for p in poly {
        if !p.is_finite() {
            return None;
        }
        x0 = x0.min(p.x);
        y0 = y0.min(p.y);
        x1 = x1.max(p.x);
        y1 = y1.max(p.y);
    }
    Some((x0, y0, x1, y1))
}

fn point_in_poly(p: Vec2, poly: &[Vec2]) -> bool {
    if poly.len() < 3 || !p.is_finite() {
        return false;
    }
    let mut inside = false;
    let mut j = poly.len() - 1;
    for i in 0..poly.len() {
        let (pi, pj) = (poly[i], poly[j]);
        if (pi.y > p.y) != (pj.y > p.y) {
            let x_cross = (pj.x - pi.x) * (p.y - pi.y) / (pj.y - pi.y) + pi.x;
            if p.x < x_cross {
                inside = !inside;
            }
        }
        j = i;
    }
    inside
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_vision::room_model::choose::{LeftOutWhy, NOTHING_WORTH_LIGHTING};
    use lumap_vision::room_model::worth_having::{EMPTY_DRAW_ACTION, EMPTY_TRY_DARKER};
    use lumap_vision::room_model::{build_model, CandidateFace, EdgeHint, LineKind};
    use lumap_vision::Gray;

    fn rect_cand(id: &str, x0: f64, y0: f64, x1: f64, y1: f64, kind: &str) -> CandidateFace {
        CandidateFace {
            id: Some(id.into()),
            outline: vec![
                Vec2::new(x0, y0),
                Vec2::new(x1, y0),
                Vec2::new(x1, y1),
                Vec2::new(x0, y1),
            ],
            curve: None,
            kind: kind.into(),
            name: id.into(),
            name_from: "bench".into(),
            size: Some([x1 - x0, y1 - y0]),
            sure: 0.9,
            plane_fit: None,
            edge_hints: vec![
                EdgeHint {
                    kind: LineKind::Step,
                    seen: 0.9,
                    from: vec!["camera.png".into()],
                    behind: None,
                };
                4
            ],
        }
    }

    fn set_model(scan: &ScanData, model: RoomModel) {
        let _ = scan.room.set(std::sync::Mutex::new(
            super::store::room_model_io::RoomState {
                model,
                notice: None,
            },
        ));
    }

    #[test]
    fn choose_for_scan_measures_signals_caps_at_ten_and_builds_finish_sheet() {
        let mut scan = crate::scan::leaning_scan("main");
        let (w, h) = (640u32, 360u32);
        scan.corr.proj_w = w;
        scan.corr.proj_h = h;
        scan.white = Gray::from_fn(w, h, |x, _| if x < 420 { 220 } else { 80 });
        scan.black = Gray::from_fn(w, h, |_, _| 20);
        scan.lit = Some([0, 0, w, h]);

        let mut cands = Vec::new();
        for i in 0..11 {
            let x = 20.0 + f64::from(i % 4) * 140.0;
            let y = 20.0 + f64::from(i / 4) * 105.0;
            cands.push(rect_cand(&format!("b{i}"), x, y, x + 90.0, y + 80.0, "box"));
        }
        cands.push(rect_cand("tiny", 560.0, 260.0, 585.0, 285.0, "box"));
        cands.push(rect_cand("edge", 0.0, 0.0, 640.0, 358.0, "box"));
        cands.push(rect_cand("dark", 420.0, 220.0, 520.0, 310.0, "keep_dark"));
        let model = build_model("scan-1", None, cands);
        let sigs = face_signals(&scan, &model);
        let bright = sigs.iter().find(|s| s.face_id == "b0").unwrap();
        let dim = sigs.iter().find(|s| s.face_id == "b3").unwrap();
        assert!(bright.light_gain > dim.light_gain, "{bright:?} vs {dim:?}");

        set_model(&scan, model);
        let chosen = scan.choose_surfaces();
        assert!(chosen.chosen.len() <= 10);
        assert!(chosen
            .more
            .iter()
            .any(|m| m.face_id == "tiny" && m.why == LeftOutWhy::TooSmall));
        assert!(chosen
            .more
            .iter()
            .any(|m| m.face_id == "dark" && m.why == LeftOutWhy::KeepDarkCutout));
        assert!(chosen
            .more
            .iter()
            .any(|m| m.face_id == "edge" && m.why == LeftOutWhy::AlmostWholePicture));

        let sheet = scan.finish_sheet();
        assert!(sheet.chosen_rows.len() <= 10);
        assert!(sheet
            .more_label
            .as_deref()
            .is_some_and(|l| l.starts_with("More found (")));
        assert!(sheet
            .chosen_rows
            .iter()
            .all(|r| r.spoken_name.ends_with(", on")));
    }

    #[test]
    fn empty_scan_model_returns_nothing_worth_lighting_sheet() {
        let scan = crate::scan::leaning_scan("empty");
        set_model(&scan, RoomModel::new("empty"));
        let sheet = scan.finish_sheet();
        assert_eq!(sheet.headline, NOTHING_WORTH_LIGHTING);
        assert_eq!(sheet.empty_try, Some(EMPTY_TRY_DARKER));
        assert_eq!(sheet.empty_action, Some(EMPTY_DRAW_ACTION));
        assert!(sheet.more_label.is_none());
    }
}
