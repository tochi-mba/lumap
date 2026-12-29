#![allow(clippy::unwrap_used)]

use super::*;
use lumap_vision::graycode::{DecodeSettings, Decoder, GrayCode, PatternFrame, ScanStats};
use lumap_vision::Rgba;

/// Dark wood the projector lights: little light, but all of it straight from the projector.
fn wood(x: u32, y: u32) -> bool {
    (30..60).contains(&x) && (25..65).contains(&y)
}

/// The shadow behind a chair, glowing with light bounced off the bright wall round it.
fn shadow(x: u32, y: u32) -> bool {
    (100..130).contains(&x) && (25..65).contains(&y)
}

/// A bright wall with dark wood and a glowing shadow in it, as the decoder would measure it,
/// scanned into a folder of `dir`, its light kept.
fn glowing_room(dir: &Path) -> (ScanData, Rgba) {
    let b = crate::scan::leaning_scan("wall");
    let (w, h) = (b.corr.cam_w, b.corr.cam_h);
    // White minus black: 150 on the wall, 8 on the wood, 40 in the shadow.
    let white = Gray::from_fn(w, h, |x, y| {
        if wood(x, y) {
            23
        } else if shadow(x, y) {
            55
        } else {
            165
        }
    });
    let black = Gray::from_fn(w, h, |_, _| 15);
    // Direct light: all of the wood's 8, nearly none of the shadow's 40.
    let direct = Gray::from_fn(w, h, |x, y| {
        if wood(x, y) {
            8
        } else if shadow(x, y) {
            1
        } else {
            150
        }
    });
    let glow = Gray::from_fn(w, h, |x, y| if shadow(x, y) { 255 } else { 0 });
    let color = Rgba::from_gray(&white);
    let mut scan = ScanData::build(
        "wall",
        dir.join("wall"),
        "cam",
        b.corr,
        white,
        black,
        &color,
        &ScanStats::default(),
    );
    scan.set_light(ScanLight {
        direct,
        glow,
        ..ScanLight::default()
    });
    (scan, color)
}

#[test]
fn a_glowing_shadow_stays_unreached_after_a_reload_while_dark_wood_stays_reached() {
    let dir = tempfile::tempdir().unwrap();
    let (scan, color) = glowing_room(dir.path());
    let mask = |s: &ScanData, x: u32, y: u32| s.unreached.mask.get(x, y);
    // Direct light decides: the shadow is not reached, the wood and the wall are.
    assert_eq!(
        (
            mask(&scan, 115, 45),
            mask(&scan, 45, 45),
            mask(&scan, 10, 10)
        ),
        (255, 0, 0)
    );
    scan.save(&color).unwrap();
    assert!(scan.folder.join(DIRECT_FILE).is_file() && scan.folder.join(GLOW_FILE).is_file());

    let loaded = ScanData::load("wall", &scan.folder).unwrap();
    assert_eq!(loaded.light, scan.light);
    assert_eq!(
        (
            mask(&loaded, 115, 45),
            mask(&loaded, 45, 45),
            mask(&loaded, 10, 10)
        ),
        (255, 0, 0)
    );
    assert_eq!(loaded.unreached, scan.unreached);
    let size = (loaded.corr.cam_w, loaded.corr.cam_h);
    assert_eq!(
        loaded.light.glow_for(size).map(|g| g.get(115, 45)),
        Some(255)
    );
    assert!(loaded.light.glow_for((size.0 + 1, size.1)).is_none());
}

#[test]
fn a_scan_saved_without_its_light_is_judged_by_brightness_as_before() {
    let dir = tempfile::tempdir().unwrap();
    let (scan, color) = glowing_room(dir.path());
    scan.save(&color).unwrap();
    // A scan from before the light was kept: no direct.png, no glow.png.
    std::fs::remove_file(scan.folder.join(DIRECT_FILE)).unwrap();
    std::fs::remove_file(scan.folder.join(GLOW_FILE)).unwrap();
    let old = ScanData::load("wall", &scan.folder).unwrap();
    assert!(!old.light.is_known() && old.light.glow_for((160, 90)).is_none());
    // Today's brightness rule, exactly: the shadow's glow (40) counts as reached, the wood's 8
    // does not.
    let by_brightness = unreached::compute(&old.white, &old.black, old.lit);
    assert_eq!(old.unreached, by_brightness);
    assert_eq!(
        (
            old.unreached.mask.get(115, 45),
            old.unreached.mask.get(45, 45)
        ),
        (0, 255)
    );
    // Saving it again writes no light and leaves no stale file behind.
    old.save(&color).unwrap();
    assert!(!old.folder.join(DIRECT_FILE).exists() && !old.folder.join(GLOW_FILE).exists());
}

#[test]
fn moving_a_scan_with_its_camera_moves_its_light() {
    let dir = tempfile::tempdir().unwrap();
    let (scan, color) = glowing_room(dir.path());
    scan.save(&color).unwrap();
    let moved = scan.shifted(5.0, 0.0).unwrap();
    // The shadow was at x 100..130; it is at 105..135 now.
    assert_eq!(
        (
            moved.light.direct.get(132, 45),
            moved.light.glow.get(132, 45)
        ),
        (1, 255)
    );
    assert_eq!(
        (
            moved.unreached.mask.get(132, 45),
            moved.unreached.mask.get(102, 45)
        ),
        (255, 0)
    );
    let loaded = ScanData::load("wall", &moved.folder).unwrap();
    assert_eq!(loaded.light, moved.light);
}

/// The decoder's own measurements, through the worker's steps: a 128 x 64 projector seen
/// 1:1 lights a bright wall (white minus black 150), dark wood (8, all of it direct) and a
/// shadow lit only by light bounced off the wall (40, the same in every stripe photo).
#[test]
fn the_decoder_s_direct_light_is_saved_and_decides_after_a_reload() {
    let (w, h) = (128, 64);
    let wood = |x: u32, y: u32| (24..48).contains(&x) && (16..48).contains(&y);
    let shadow = |x: u32, y: u32| (80..104).contains(&x) && (16..48).contains(&y);
    let code = GrayCode::new(w, h);
    let mut dec = Decoder::new(&code, w, h);
    for (k, frame) in code.frames().iter().enumerate() {
        let pat = code.render(frame);
        let photo = Gray::from_fn(w, h, |x, y| {
            let on = f32::from(pat.get(x, y)) / 255.0;
            if shadow(x, y) {
                match *frame {
                    PatternFrame::White => 55,
                    PatternFrame::Black => 15,
                    PatternFrame::Bit { .. } => 35,
                }
            } else if wood(x, y) {
                (10.0 + 8.0 * on).round() as u8
            } else {
                (15.0 + 150.0 * on).round() as u8
            }
        });
        dec.add(k, &photo);
    }
    let decoded = dec.finish(&DecodeSettings::default());
    let dir = tempfile::tempdir().unwrap();
    let color = Rgba::from_gray(&decoded.white);
    let mut scan = ScanData::build(
        "wall",
        dir.path().join("wall"),
        "cam",
        decoded.correspondence,
        decoded.white,
        decoded.black,
        &color,
        &decoded.stats,
    );
    scan.set_light(ScanLight {
        direct: decoded.direct,
        glow: decoded.glow,
        ..ScanLight::default()
    });
    scan.save(&color).unwrap();
    let loaded = ScanData::load("wall", &scan.folder).unwrap();
    assert_eq!(loaded.light, scan.light);
    assert_eq!(
        (
            loaded.unreached.mask.get(92, 32),
            loaded.unreached.mask.get(36, 32),
            loaded.unreached.mask.get(8, 8)
        ),
        (255, 0, 0),
        "the glowing shadow is not reached; the dark wood and the wall are"
    );
}

/// The decoder's error of every reading is saved as `cam2proj-error.png`, read back, moved with
/// the camera, and forgotten where a reading changed; a scan saved without it falls back to
/// each reading's band, as before.
#[test]
fn every_reading_s_error_is_kept_with_the_scan_and_old_scans_use_their_bands() {
    let (w, h) = (128, 64);
    let code = GrayCode::new(w, h);
    let mut dec = Decoder::new(&code, w, h);
    for (k, frame) in code.frames().iter().enumerate() {
        let pat = code.render(frame);
        let photo = Gray::from_fn(w, h, |x, y| {
            (15.0 + 150.0 * f32::from(pat.get(x, y)) / 255.0).round() as u8
        });
        dec.add(k, &photo);
    }
    let decoded = dec.finish(&DecodeSettings::default());
    assert_eq!(
        (decoded.error.width, decoded.error.height),
        (w, h),
        "the decoder measures an error for its picture"
    );
    let before = decoded.correspondence.proj.clone();
    let dir = tempfile::tempdir().unwrap();
    let color = Rgba::from_gray(&decoded.white);
    let mut scan = ScanData::build(
        "wall",
        dir.path().join("wall"),
        "cam",
        decoded.correspondence,
        decoded.white,
        decoded.black,
        &color,
        &decoded.stats,
    );
    let light = ScanLight {
        direct: decoded.direct,
        glow: decoded.glow,
        error: decoded.error,
        ..ScanLight::default()
    };
    scan.set_light(light.forget_moved(&before, &scan.corr.proj));
    let (x, y) = (60u32, 30u32);
    let i = (y * w + x) as usize;
    let kept = scan.light.error_at(&scan.corr, i).unwrap();
    assert_ne!(
        kept.kind(),
        reading_error::KIND_OLD,
        "measured, not from the band"
    );
    assert!(kept.sigma[0] < 2.0 && kept.sigma[1] < 2.0, "{kept:?}");
    scan.save(&color).unwrap();
    assert!(scan.folder.join(ERROR_FILE).is_file());
    let loaded = ScanData::load("wall", &scan.folder).unwrap();
    assert_eq!(loaded.light, scan.light);
    assert_eq!(loaded.light.error_at(&loaded.corr, i), Some(kept));

    // Moved with its camera: what was at x is at x + 5.
    let moved = loaded.shifted(5.0, 0.0).unwrap();
    let j = (y * w + x + 5) as usize;
    assert_eq!(
        moved.light.error.get(x + 5, y),
        loaded.light.error.get(x, y)
    );
    assert_eq!(moved.light.error_at(&moved.corr, j), Some(kept));

    // A reading changed after the decode is not the one its error was measured for.
    let mut changed = loaded.corr.proj.clone();
    changed[i][0] += 3.0;
    let forgot = loaded.light.forget_moved(&loaded.corr.proj, &changed);
    assert_eq!(forgot.error.get(x, y), [0; 4]);
    assert_eq!(forgot.error.get(x + 1, y), loaded.light.error.get(x + 1, y));

    // A scan from before errors were kept: each reading's error is its band's, as today.
    // `shifted` saved the moved scan over its folder, so the scan read back is `moved`: its
    // direct light is 0 in the five columns the shift left with nothing seen. (This once
    // compared it with `loaded`, from before the shift, which still had those columns.)
    std::fs::remove_file(scan.folder.join(ERROR_FILE)).unwrap();
    let old = ScanData::load("wall", &scan.folder).unwrap();
    assert_eq!(
        old.light.direct.get(4, y),
        0,
        "nothing was seen left of the shift"
    );
    assert_eq!(old.light.error, Rgba::default());
    assert_eq!(
        old.light.error_at(&old.corr, i),
        Some(ReadingError::from_band(old.corr.band(i)))
    );
    assert_eq!(
        (old.light.direct.clone(), old.unreached.clone()),
        (moved.light.direct.clone(), moved.unreached.clone())
    );
    old.save(&color).unwrap();
    assert!(
        !old.folder.join(ERROR_FILE).exists(),
        "no stale errors left behind"
    );
}

#[test]
#[allow(clippy::too_many_lines)]
fn wall_fit_uses_error_picture_and_matches_without_it() {
    use lumap_core::geom::{Homography, Vec2};
    use lumap_vision::correspondence::Correspondence;
    let (cw, ch, pw, ph) = (80u32, 60u32, 800u32, 600u32);
    let h = Homography::unit_square_to([
        Vec2::new(100.0, 80.0),
        Vec2::new(700.0, 80.0),
        Vec2::new(700.0, 520.0),
        Vec2::new(100.0, 520.0),
    ])
    .unwrap();
    let n = (cw * ch) as usize;
    let mut proj = Vec::with_capacity(n);
    let mut error = Rgba::new(cw, ch);
    for y in 0..ch {
        for x in 0..cw {
            let p = h
                .map(Vec2::new(
                    (f64::from(x) + 0.5) / f64::from(cw - 1),
                    (f64::from(y) + 0.5) / f64::from(ch - 1),
                ))
                .unwrap();
            let bad_quarter = x >= cw * 3 / 4;
            let shift = if bad_quarter { 4.0 } else { 0.0 };
            proj.push([p.x as f32 + shift, p.y as f32]);
            let e = if bad_quarter {
                ReadingError {
                    sigma: [Correspondence::band_sigma(6); 2],
                    wrong: 0.0,
                    reason: reading_error::KIND_FIT,
                }
            } else {
                ReadingError {
                    sigma: [Correspondence::band_sigma(0); 2],
                    wrong: 0.0,
                    reason: reading_error::KIND_FIT,
                }
            };
            error.set(x, y, e.encode());
        }
    }
    let corr = Correspondence {
        cam_w: cw,
        cam_h: ch,
        proj_w: pw,
        proj_h: ph,
        proj: proj.clone(),
        confidence: vec![200; n],
        band: vec![1; n],
    };
    let white = Gray::from_fn(cw, ch, |_, _| 200);
    let black = Gray::from_fn(cw, ch, |_, _| 20);
    let color = Rgba::from_gray(&white);
    let dir = tempfile::tempdir().unwrap();
    let plain = ScanData::build(
        "wall",
        dir.path().join("plain"),
        "cam",
        corr.clone(),
        white.clone(),
        black.clone(),
        &color,
        &ScanStats::default(),
    );
    let light = ScanLight {
        error,
        ..ScanLight::default()
    };
    let weighted = ScanData::build_with_light(
        "wall",
        dir.path().join("weighted"),
        "cam",
        corr,
        white,
        black,
        &color,
        &ScanStats::default(),
        &light,
        &proj,
    );
    let truth = h.map(Vec2::new(0.25, 0.5)).unwrap();
    let miss = |scan: &ScanData| {
        let p = scan
            .wall
            .as_ref()
            .unwrap()
            .map
            .map(Vec2::new(f64::from(cw - 1) * 0.25, f64::from(ch - 1) * 0.5))
            .unwrap();
        p.distance(truth)
    };
    assert!(
        miss(&weighted) < miss(&plain),
        "weighted {} should beat plain {}",
        miss(&weighted),
        miss(&plain)
    );
    weighted.save(&color).unwrap();
    let loaded = ScanData::load("wall", &weighted.folder).unwrap();
    let mapped = |scan: &ScanData| {
        let w = scan.wall.as_ref().unwrap();
        [(0.1, 0.1), (0.9, 0.1), (0.9, 0.9), (0.1, 0.9)].map(|(u, v)| {
            w.map
                .map(Vec2::new(f64::from(cw - 1) * u, f64::from(ch - 1) * v))
                .unwrap()
        })
    };
    for (a, b) in mapped(&loaded).iter().zip(mapped(&weighted)) {
        assert!(a.distance(b) < 0.05, "reload shifted wall: {a:?} vs {b:?}");
    }

    std::fs::remove_file(weighted.folder.join(ERROR_FILE)).unwrap();
    let no_err = ScanData::load("wall", &weighted.folder).unwrap();
    plain.save(&color).unwrap();
    let plain_loaded = ScanData::load("wall", &plain.folder).unwrap();
    assert_eq!(mapped(&no_err), mapped(&plain_loaded));
}

struct WallFixture {
    corr: lumap_vision::correspondence::Correspondence,
    white: Gray,
    black: Gray,
    color: Rgba,
    light: ScanLight,
    decoded: Vec<[f32; 2]>,
    measured: [u8; 4],
}

/// Builds a clean quad wall with an isolated outlier at `outlier` (shifted by `shift` px) and
/// every pixel carrying a measured `KIND_FIT` error.
fn wall_with_outlier(outlier: (u32, u32), shift: f32) -> WallFixture {
    use lumap_core::geom::{Homography, Vec2};
    use lumap_vision::correspondence::Correspondence;
    let (cw, ch, pw, ph) = (48u32, 36u32, 480u32, 360u32);
    let h = Homography::unit_square_to([
        Vec2::new(60.0, 40.0),
        Vec2::new(420.0, 40.0),
        Vec2::new(420.0, 320.0),
        Vec2::new(60.0, 320.0),
    ])
    .unwrap();
    let n = (cw * ch) as usize;
    let mut proj = Vec::with_capacity(n);
    let mut error = Rgba::new(cw, ch);
    let measured = ReadingError {
        sigma: [Correspondence::band_sigma(0); 2],
        wrong: 0.0,
        reason: reading_error::KIND_FIT,
    }
    .encode();
    for y in 0..ch {
        for x in 0..cw {
            let p = h
                .map(Vec2::new(
                    f64::from(x) / f64::from(cw - 1),
                    f64::from(y) / f64::from(ch - 1),
                ))
                .unwrap();
            let dx = if (x, y) == outlier { shift } else { 0.0 };
            proj.push([p.x as f32 + dx, p.y as f32]);
            error.set(x, y, measured);
        }
    }
    let corr = Correspondence {
        cam_w: cw,
        cam_h: ch,
        proj_w: pw,
        proj_h: ph,
        proj: proj.clone(),
        confidence: vec![200; n],
        band: vec![1; n],
    };
    let white = Gray::from_fn(cw, ch, |_, _| 200);
    let black = Gray::from_fn(cw, ch, |_, _| 20);
    let color = Rgba::from_gray(&white);
    let light = ScanLight {
        error,
        ..ScanLight::default()
    };
    WallFixture {
        corr,
        white,
        black,
        color,
        light,
        decoded: proj,
        measured,
    }
}

#[test]
fn build_with_light_forgets_median_filtered_error_before_wall_fit() {
    let (ox, oy) = (24u32, 18u32);
    let f = wall_with_outlier((ox, oy), 40.0);
    let oi = (oy * f.corr.cam_w + ox) as usize;
    let dir = tempfile::tempdir().unwrap();
    let built = ScanData::build_with_light(
        "wall",
        dir.path().join("wall"),
        "cam",
        f.corr,
        f.white,
        f.black,
        &f.color,
        &ScanStats::default(),
        &f.light,
        &f.decoded,
    );
    // Median filter replaced the outlier; its kept error must be forgotten before wall fitting.
    assert!(
        (built.corr.proj[oi][0] - f.decoded[oi][0]).abs() > 20.0,
        "median filter should replace the isolated outlier"
    );
    assert_eq!(built.light.error.get(ox, oy), [0; 4]);
    assert_eq!(
        built.light.error_at(&built.corr, oi).unwrap().kind(),
        reading_error::KIND_OLD
    );
    assert_eq!(built.light.error.get(ox + 1, oy), f.measured);
    assert!(built.wall.is_some());
}

#[test]
fn rebuild_with_readings_forgets_moved_error_before_wall_fit() {
    use lumap_core::geom::Vec2;
    use lumap_vision::closeup::Reading;
    let f = wall_with_outlier((0, 0), 0.0);
    let cw = f.corr.cam_w;
    let dir = tempfile::tempdir().unwrap();
    let built = ScanData::build_with_light(
        "wall",
        dir.path().join("wall"),
        "cam",
        f.corr,
        f.white,
        f.black,
        &f.color,
        &ScanStats::default(),
        &f.light,
        &f.decoded,
    );
    built.save(&f.color).unwrap();
    let (mx, my) = (10u32, 10u32);
    let mi = (my * cw + mx) as usize;
    let moved = [built.corr.proj[mi][0] + 5.0, built.corr.proj[mi][1]];
    let (rebuilt, put) = built
        .with_readings(&[Reading {
            cam: (mx, my),
            proj: moved,
            band: [1, 1],
        }])
        .unwrap();
    assert_eq!(put, 1);
    assert_eq!(rebuilt.light.error.get(mx, my), [0; 4]);
    assert_eq!(
        rebuilt.light.error_at(&rebuilt.corr, mi).unwrap().kind(),
        reading_error::KIND_OLD
    );
    assert_eq!(rebuilt.light.error.get(mx + 1, my), f.measured);
    assert!(rebuilt.wall.is_some());
    let loaded = ScanData::load("wall", &rebuilt.folder).unwrap();
    assert_eq!(loaded.light.error.get(mx, my), [0; 4]);
    let w_a = rebuilt
        .wall
        .as_ref()
        .unwrap()
        .map
        .map(Vec2::new(24.0, 18.0))
        .unwrap();
    let w_b = loaded
        .wall
        .as_ref()
        .unwrap()
        .map
        .map(Vec2::new(24.0, 18.0))
        .unwrap();
    assert!(w_a.distance(w_b) < 0.05, "{w_a:?} vs {w_b:?}");
}
