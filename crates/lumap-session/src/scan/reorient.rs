//! Exact pixel-permutation reorientation when the camera's picture is turned, mirrored or
//! cropped differently (a letterbox trimmed off, say), so existing scans stay calibrated and
//! usable in the new [`CameraView`]. Pixels a new crop brings in that the old one cut off were
//! never scanned and stay unread.

use super::data::{RawScan, ScanData, ScanInfo};
use super::multicam::AuxScanView;
use lumap_core::camview::CameraView;
use lumap_vision::correspondence::{Correspondence, ProjectorMap};
use lumap_vision::{Gray, Rgba};

/// The camera's own picture size both views can be worked out in, for a scan taken through
/// `old` whose picture is `size` (as `old` made it), and the old view as it really applied
/// (a crop that did not fit the picture was not applied). `None` when it cannot be told: the
/// old view cropped and the new one keeps the whole picture, whose size the scan never knew.
fn raw_size(
    old: CameraView,
    new: CameraView,
    size: (u32, u32),
) -> Option<((u32, u32), CameraView)> {
    let unturned = if old.quarter_turns() % 2 == 1 {
        (size.1, size.0)
    } else {
        size
    };
    let fits = |[l, t, r, b]: [u32; 4]| l < r && t < b && (r - l, b - t) == unturned;
    match old.crop.filter(|c| fits(*c)) {
        None => Some((unturned, CameraView { crop: None, ..old })),
        Some([_, _, r, b]) => {
            let [_, _, nr, nb] = new.crop?;
            Some(((r.max(nr), b.max(nb)), old))
        }
    }
}

/// True when [`reorient_scan`] can carry a scan taken through `old` (a picture `size` big) to
/// `new`.
#[must_use]
pub fn can_reorient(old: CameraView, new: CameraView, size: (u32, u32)) -> bool {
    old != new && size.0 > 0 && size.1 > 0 && raw_size(old, new, size).is_some()
}

struct ReorientedBase {
    corr: Correspondence,
    map: ProjectorMap,
    white: Gray,
    black: Gray,
    stats: ScanInfo,
    raw: (u32, u32),
    old_view: CameraView,
    nw: u32,
    nh: u32,
}

fn reorient_base(
    old_corr: &Correspondence,
    old_white: &Gray,
    old_black: &Gray,
    old_stats: &ScanInfo,
    new_view: CameraView,
) -> Result<ReorientedBase, String> {
    let (ow, oh) = (old_corr.cam_w, old_corr.cam_h);
    if ow == 0 || oh == 0 {
        return Err("empty scan cannot be reoriented".to_string());
    }
    let Some((raw, old_view)) = raw_size(old_stats.view, new_view, (ow, oh)) else {
        return Err("cannot reorient a cropped scan to the whole picture".to_string());
    };
    let (nw, nh) = new_view.size(raw);
    let src = |nx: u32, ny: u32| -> Option<usize> {
        let (rx, ry) = new_view.to_raw(raw, nx, ny);
        let (ox, oy) = old_view.from_raw(raw, rx, ry)?;
        (ox < ow && oy < oh).then(|| oy as usize * ow as usize + ox as usize)
    };
    let src_index = |nx: u32, ny: u32| src(nx, ny).unwrap_or(usize::MAX);

    let mut corr = Correspondence {
        cam_w: nw,
        cam_h: nh,
        proj_w: old_corr.proj_w,
        proj_h: old_corr.proj_h,
        proj: vec![[f32::NAN, f32::NAN]; (nw * nh) as usize],
        confidence: vec![0; (nw * nh) as usize],
        band: if old_corr.band.is_empty() {
            Vec::new()
        } else {
            vec![0; (nw * nh) as usize]
        },
    };
    for ny in 0..nh {
        for nx in 0..nw {
            let dst = ny as usize * nw as usize + nx as usize;
            let from = src_index(nx, ny);
            if from < old_corr.proj.len() {
                corr.proj[dst] = old_corr.proj[from];
                corr.confidence[dst] = old_corr.confidence[from];
                if !corr.band.is_empty() && from < old_corr.band.len() {
                    corr.set_band(dst, old_corr.band(from));
                }
            }
        }
    }

    let white = Gray::from_fn(nw, nh, |nx, ny| {
        old_white.data.get(src_index(nx, ny)).copied().unwrap_or(0)
    });
    let black = Gray::from_fn(nw, nh, |nx, ny| {
        old_black.data.get(src_index(nx, ny)).copied().unwrap_or(0)
    });
    let map = corr.invert();
    let mut stats = old_stats.clone();
    stats.view = new_view;
    stats.camera_size = (nw, nh);
    stats.coverage = map.coverage();
    Ok(ReorientedBase {
        corr,
        map,
        white,
        black,
        stats,
        raw,
        old_view,
        nw,
        nh,
    })
}

/// Reorients an auxiliary camera view (`AuxScanView`) into `new_view` by permuting its
/// correspondence, map, white and black photos in place of rescanning.
pub fn reorient_aux_view(view: &AuxScanView, new_view: CameraView) -> Result<AuxScanView, String> {
    let base = reorient_base(&view.corr, &view.white, &view.black, &view.stats, new_view)?;
    Ok(AuxScanView {
        camera_id: view.camera_id.clone(),
        camera_name: view.camera_name.clone(),
        role: view.role,
        corr: base.corr,
        map: base.map,
        white: base.white,
        black: base.black,
        stats: base.stats,
        lag_ms: view.lag_ms,
    })
}

/// Reorients one auxiliary camera (`slot_id`) inside `scan` into `new_view`, keeping the main
/// camera's own map and every other camera's map intact.
pub fn reorient_scan_aux(
    scan: &ScanData,
    slot_id: &str,
    new_view: CameraView,
) -> Result<ScanData, String> {
    let aux = scan
        .views
        .get(slot_id)
        .ok_or_else(|| format!("scan has no view for {slot_id}"))?;
    let updated_aux = reorient_aux_view(aux, new_view)?;
    let (ow, oh) = (scan.corr.cam_w, scan.corr.cam_h);
    let color = scan.load_or_blank_camera_rgba(ow, oh);
    let mut data = ScanData::rederive_after_transform(
        RawScan {
            projector: &scan.projector,
            folder: scan.folder.clone(),
            corr: scan.corr.clone(),
            map: scan.map.clone(),
            white: scan.white.clone(),
            black: scan.black.clone(),
            color: &color,
            stats: scan.stats.clone(),
        },
        scan.sharp.clone(),
        scan.light.clone(),
        &color,
    )?;
    data.views.clone_from(&scan.views);
    data.views.insert(slot_id.to_string(), updated_aux);
    Ok(data)
}

/// Reorients `scan` from `scan.stats.view` into `new_view` by permuting `corr`, `white`, `black`,
/// `sharp`, `camera.png`, and `troubles` areas in place of rescanning. A change of crop moves
/// everything by the crop's offset. The other cameras' views (`scan.views`) did not move and
/// are kept as they are.
#[allow(clippy::too_many_lines)]
pub fn reorient_scan(scan: &ScanData, new_view: CameraView) -> Result<ScanData, String> {
    let (ow, oh) = (scan.corr.cam_w, scan.corr.cam_h);
    let mut base = reorient_base(&scan.corr, &scan.white, &scan.black, &scan.stats, new_view)?;
    let (raw, old_view, nw, nh) = (base.raw, base.old_view, base.nw, base.nh);
    let src = |nx: u32, ny: u32| -> Option<usize> {
        let (rx, ry) = new_view.to_raw(raw, nx, ny);
        let (ox, oy) = old_view.from_raw(raw, rx, ry)?;
        (ox < ow && oy < oh).then(|| oy as usize * ow as usize + ox as usize)
    };
    let remap_point = |ox: u32, oy: u32| -> Option<(u32, u32)> {
        let (rx, ry) = old_view.to_raw(raw, ox, oy);
        new_view.from_raw(raw, rx, ry)
    };

    let color = scan.load_or_blank_camera_rgba(ow, oh);
    let color = Rgba::from_fn(nw, nh, |nx, ny| match src(nx, ny) {
        Some(j) if j * 4 + 3 < color.data.len() => {
            let k = j * 4;
            [
                color.data[k],
                color.data[k + 1],
                color.data[k + 2],
                color.data[k + 3],
            ]
        }
        _ => [0, 0, 0, 255],
    });

    base.stats.troubles.retain_mut(|t| {
        let [ax, ay, aw, ah] = t.area;
        if aw == 0 || ah == 0 {
            return true;
        }
        let x0 = ax.min(ow - 1);
        let y0 = ay.min(oh - 1);
        let x1 = ax.saturating_add(aw - 1).min(ow - 1);
        let y1 = ay.saturating_add(ah - 1).min(oh - 1);
        // Every pixel of the area that is still in the picture, by its corners and edges.
        let mut corners = Vec::new();
        let (sx, sy) = (((x1 - x0) / 8).max(1), ((y1 - y0) / 8).max(1));
        for y in (y0..=y1).step_by(sy as usize).chain([y1]) {
            for x in (x0..=x1).step_by(sx as usize).chain([x1]) {
                corners.extend(remap_point(x, y));
            }
        }
        if corners.is_empty() {
            // Cropped off: nothing of it is in the picture any more.
            return false;
        }
        let min_x = corners.iter().map(|c| c.0).min().unwrap_or(0);
        let min_y = corners.iter().map(|c| c.1).min().unwrap_or(0);
        let max_x = corners.iter().map(|c| c.0).max().unwrap_or(0);
        let max_y = corners.iter().map(|c| c.1).max().unwrap_or(0);
        t.area = [min_x, min_y, max_x - min_x + 1, max_y - min_y + 1];
        true
    });

    let sharp = if scan.sharp.width == ow && scan.sharp.height == oh {
        Rgba::from_fn(nw, nh, |nx, ny| match src(nx, ny) {
            Some(j) if j * 4 + 3 < scan.sharp.data.len() => {
                let k = j * 4;
                [
                    scan.sharp.data[k],
                    scan.sharp.data[k + 1],
                    scan.sharp.data[k + 2],
                    scan.sharp.data[k + 3],
                ]
            }
            _ => [lumap_vision::focus::UNKNOWN; 4],
        })
    } else {
        Rgba::new(0, 0)
    };
    let light = scan.light.remap((ow, oh), (nw, nh), src);

    let mut data = ScanData::rederive_after_transform(
        RawScan {
            projector: &scan.projector,
            folder: scan.folder.clone(),
            corr: base.corr,
            map: base.map,
            white: base.white,
            black: base.black,
            color: &color,
            stats: base.stats,
        },
        sharp,
        light,
        &color,
    )?;
    data.views.clone_from(&scan.views);
    Ok(data)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn reorient_scan_rotates_pixels_troubles_and_round_trips_back() {
        let mut scan = crate::scan::leaning_scan("wall");
        let (ow, oh) = (scan.corr.cam_w, scan.corr.cam_h);
        scan.white = Gray::from_fn(ow, oh, |x, y| if x < 10 && y < 6 { 240 } else { 30 });
        scan.black = Gray::from_fn(ow, oh, |_, _| 15);
        scan.sharp = Rgba::from_fn(ow, oh, |x, _| {
            if x < ow / 2 {
                [90, 90, 90, 100]
            } else {
                [10, 10, 10, 100]
            }
        });
        scan.stats.troubles.push(crate::scan::Trouble {
            kind: "glare".into(),
            area: [0, 0, 10, 6],
            clipped: 0.1,
            unread: 0,
            text: "glare".into(),
        });

        let cw90 = CameraView {
            turn: 90,
            ..CameraView::default()
        };
        let turned = reorient_scan(&scan, cw90).unwrap();
        assert_eq!((turned.corr.cam_w, turned.corr.cam_h), (oh, ow));
        assert_eq!(turned.stats.view, cw90);
        // Original top-left white region `[0..10, 0..6]` moves to top-right under 90 deg CW.
        assert_eq!(turned.white.get(oh - 1, 0), 240);
        assert_eq!(turned.stats.troubles[0].area[2], 6);
        assert_eq!(turned.stats.troubles[0].area[3], 10);

        let back = reorient_scan(&turned, CameraView::default()).unwrap();
        assert_eq!((back.corr.cam_w, back.corr.cam_h), (ow, oh));
        assert_eq!(back.white.data, scan.white.data);
        assert_eq!(back.stats.troubles[0].area, [0, 0, 10, 6]);
    }

    #[test]
    fn a_trimmed_letterbox_moves_the_scan_by_the_crop_and_keeps_the_other_cameras() {
        let mut scan = crate::scan::leaning_scan("wall");
        let (ow, oh) = (scan.corr.cam_w, scan.corr.cam_h);
        scan.white = Gray::from_fn(ow, oh, |x, _| if x == 30 { 250 } else { 40 });
        // One trouble in what stays, one in the bar that is trimmed off.
        let trouble = |area: [u32; 4]| crate::scan::Trouble {
            kind: "clipped".into(),
            area,
            clipped: 0.5,
            unread: 0,
            text: "glare".into(),
        };
        scan.stats.troubles = vec![trouble([40, 20, 10, 10]), trouble([0, 0, 5, 5])];
        let side = AuxScanView {
            camera_id: "side".into(),
            camera_name: "Side".into(),
            role: lumap_core::project::CameraRole::SecondView,
            corr: scan.corr.clone(),
            map: scan.map.clone(),
            white: scan.white.clone(),
            black: scan.black.clone(),
            stats: scan.stats.clone(),
            lag_ms: 0,
        };
        scan.views.insert("side".into(), side);
        // The black bars of a phone's picture found and trimmed: 10 pixels off each side.
        let trimmed = CameraView {
            crop: Some([10, 0, ow - 10, oh]),
            ..CameraView::default()
        };
        assert!(can_reorient(scan.stats.view, trimmed, (ow, oh)));
        let cut = reorient_scan(&scan, trimmed).unwrap();
        assert_eq!((cut.corr.cam_w, cut.corr.cam_h), (ow - 20, oh));
        assert_eq!(cut.white.get(20, 5), 250);
        assert_eq!(cut.corr.get(20, 40), scan.corr.get(30, 40));
        assert_eq!(cut.stats.troubles.len(), 1, "{:?}", cut.stats.troubles);
        assert_eq!(cut.stats.troubles[0].area, [30, 20, 10, 10]);
        assert_eq!(cut.views.len(), 1, "the side camera did not move");
        // Trimmed further: moved by the difference; what the old crop cut off stays unread.
        let narrower = CameraView {
            crop: Some([20, 0, ow - 10, oh]),
            ..CameraView::default()
        };
        let cut2 = reorient_scan(&cut, narrower).unwrap();
        assert_eq!(cut2.white.get(10, 5), 250);
        let wider = CameraView {
            crop: Some([5, 0, ow - 10, oh]),
            ..CameraView::default()
        };
        let cut3 = reorient_scan(&cut, wider).unwrap();
        assert_eq!(cut3.corr.get(2, 40), None, "never scanned");
        assert_eq!(cut3.white.get(25, 5), 250);
        // Back to the whole picture: its size was never known, so it cannot be done.
        assert!(!can_reorient(trimmed, CameraView::default(), (ow - 20, oh)));
        assert!(reorient_scan(&cut, CameraView::default()).is_err());
        assert!(!can_reorient(trimmed, trimmed, (ow - 20, oh)));
    }

    #[test]
    fn turning_or_mirroring_an_aux_view_reorients_its_map_and_keeps_main_intact() {
        let mut scan = crate::scan::leaning_scan("wall");
        let (ow, oh) = (scan.corr.cam_w, scan.corr.cam_h);
        let mut aux_white = Gray::from_fn(ow, oh, |x, y| if x < 8 && y < 4 { 245 } else { 20 });
        aux_white.set(1, 1, 250);
        let mut stats = scan.stats.clone();
        stats.camera = "side-cam".into();
        let side = AuxScanView {
            camera_id: "side".into(),
            camera_name: "Side".into(),
            role: lumap_core::project::CameraRole::SecondView,
            corr: scan.corr.clone(),
            map: scan.map.clone(),
            white: aux_white,
            black: scan.black.clone(),
            stats,
            lag_ms: 40,
        };
        scan.views.insert("side".into(), side);

        let turned_view = CameraView {
            turn: 90,
            mirror: true,
            ..CameraView::default()
        };
        let updated = reorient_scan_aux(&scan, "side", turned_view).unwrap();
        assert_eq!(updated.stats.view, scan.stats.view);
        assert_eq!((updated.corr.cam_w, updated.corr.cam_h), (ow, oh));
        let updated_side = updated.views.get("side").unwrap();
        assert_eq!(updated_side.stats.view, turned_view);
        assert_eq!((updated_side.corr.cam_w, updated_side.corr.cam_h), (oh, ow));
        assert_eq!(updated_side.lag_ms, 40);
    }
}
