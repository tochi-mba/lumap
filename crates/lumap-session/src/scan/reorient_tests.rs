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
