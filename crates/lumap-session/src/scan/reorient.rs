//! Exact pixel-permutation reorientation when turning or mirroring the camera without changing
//! its crop, so existing scans stay calibrated and usable in the new [`CameraView`].

use super::data::{RawScan, ScanData};
use lumap_core::camview::CameraView;
use lumap_vision::correspondence::Correspondence;
use lumap_vision::{Gray, Rgba};

/// Reorients `scan` from `scan.stats.view` into `new_view` by permuting `corr`, `white`, `black`,
/// `sharp`, `camera.png`, and `troubles` areas in place of rescanning.
#[allow(clippy::too_many_lines)]
pub fn reorient_scan(scan: &ScanData, new_view: CameraView) -> Result<ScanData, String> {
    let old_view = scan.stats.view;
    if old_view.crop != new_view.crop {
        return Err("cannot reorient scan when camera crop changed".to_string());
    }
    let (ow, oh) = (scan.corr.cam_w, scan.corr.cam_h);
    if ow == 0 || oh == 0 {
        return Err("empty scan cannot be reoriented".to_string());
    }
    // Strip crop: `scan`'s images already have size `(ow, oh)` in `old_view`'s upright coords, so
    // the pre-turn cropped rectangle has `(cw, ch)` below.
    let (cw, ch) = if old_view.quarter_turns() % 2 == 1 {
        (oh, ow)
    } else {
        (ow, oh)
    };
    let old_plain = CameraView {
        crop: None,
        ..old_view
    };
    let new_plain = CameraView {
        crop: None,
        ..new_view
    };
    let (nw, nh) = new_plain.size((cw, ch));
    let src_index = |nx: u32, ny: u32| -> usize {
        let (rx, ry) = new_plain.to_raw((cw, ch), nx, ny);
        let (ox, oy) = old_plain.from_raw((cw, ch), rx, ry).unwrap_or((0, 0));
        oy as usize * ow as usize + ox as usize
    };
    let remap_point = |ox: u32, oy: u32| -> (u32, u32) {
        let (rx, ry) = old_plain.to_raw((cw, ch), ox, oy);
        new_plain.from_raw((cw, ch), rx, ry).unwrap_or((0, 0))
    };

    let mut corr = Correspondence {
        cam_w: nw,
        cam_h: nh,
        proj_w: scan.corr.proj_w,
        proj_h: scan.corr.proj_h,
        proj: vec![[f32::NAN, f32::NAN]; (nw * nh) as usize],
        confidence: vec![0; (nw * nh) as usize],
        band: if scan.corr.band.is_empty() {
            Vec::new()
        } else {
            vec![0; (nw * nh) as usize]
        },
    };
    for ny in 0..nh {
        for nx in 0..nw {
            let dst = ny as usize * nw as usize + nx as usize;
            let src = src_index(nx, ny);
            if src < scan.corr.proj.len() {
                corr.proj[dst] = scan.corr.proj[src];
                corr.confidence[dst] = scan.corr.confidence[src];
                if !corr.band.is_empty() && src < scan.corr.band.len() {
                    corr.set_band(dst, scan.corr.band(src));
                }
            }
        }
    }

    let white = Gray::from_fn(nw, nh, |nx, ny| {
        scan.white.data.get(src_index(nx, ny)).copied().unwrap_or(0)
    });
    let black = Gray::from_fn(nw, nh, |nx, ny| {
        scan.black.data.get(src_index(nx, ny)).copied().unwrap_or(0)
    });
    let color = scan.load_or_blank_camera_rgba(ow, oh);
    let color = Rgba::from_fn(nw, nh, |nx, ny| {
        let k = src_index(nx, ny) * 4;
        if k + 3 < color.data.len() {
            [
                color.data[k],
                color.data[k + 1],
                color.data[k + 2],
                color.data[k + 3],
            ]
        } else {
            [0, 0, 0, 255]
        }
    });

    let map = corr.invert();
    let mut stats = scan.stats.clone();
    stats.view = new_view;
    stats.camera_size = (nw, nh);
    stats.coverage = map.coverage();
    for t in &mut stats.troubles {
        let [ax, ay, aw, ah] = t.area;
        if aw == 0 || ah == 0 {
            continue;
        }
        let x1 = ax.saturating_add(aw - 1).min(ow - 1);
        let y1 = ay.saturating_add(ah - 1).min(oh - 1);
        let corners = [
            remap_point(ax.min(ow - 1), ay.min(oh - 1)),
            remap_point(x1, ay.min(oh - 1)),
            remap_point(ax.min(ow - 1), y1),
            remap_point(x1, y1),
        ];
        let min_x = corners.iter().map(|c| c.0).min().unwrap_or(0);
        let min_y = corners.iter().map(|c| c.1).min().unwrap_or(0);
        let max_x = corners.iter().map(|c| c.0).max().unwrap_or(0);
        let max_y = corners.iter().map(|c| c.1).max().unwrap_or(0);
        t.area = [min_x, min_y, max_x - min_x + 1, max_y - min_y + 1];
    }

    let sharp = if scan.sharp.width == ow && scan.sharp.height == oh {
        Rgba::from_fn(nw, nh, |nx, ny| {
            let k = src_index(nx, ny) * 4;
            if k + 3 < scan.sharp.data.len() {
                [
                    scan.sharp.data[k],
                    scan.sharp.data[k + 1],
                    scan.sharp.data[k + 2],
                    scan.sharp.data[k + 3],
                ]
            } else {
                [lumap_vision::focus::UNKNOWN; 4]
            }
        })
    } else {
        Rgba::new(0, 0)
    };

    ScanData::rederive_after_transform(
        RawScan {
            projector: &scan.projector,
            folder: scan.folder.clone(),
            corr,
            map,
            white,
            black,
            color: &color,
            stats,
        },
        sharp,
        &color,
    )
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
}
