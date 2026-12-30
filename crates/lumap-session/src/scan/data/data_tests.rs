#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::*;
use crate::scan::light::downscale_rgba;

#[test]
fn a_second_camera_sees_clean_light_through_the_wall_camera_s_glare() {
    let mut scan = crate::scan::leaning_scan("wall");
    let (w, h) = (scan.corr.cam_w, scan.corr.cam_h);
    // A glare spot: the wall camera's picture is white there.
    let glare = |x: u32, y: u32| (60..80).contains(&x) && (30..50).contains(&y);
    scan.white = Gray::from_fn(w, h, |x, y| if glare(x, y) { 255 } else { 120 });
    scan.stats.troubles = vec![Trouble {
        kind: "clipped".into(),
        area: [60, 30, 20, 20],
        clipped: 1.0,
        unread: 0,
        text: "glare".into(),
    }];
    // One camera: nothing merged, the trouble stands.
    assert!(scan.merged().is_none() && scan.open_troubles().len() == 1);
    assert!(scan.unsure_areas().is_empty() && scan.coverage() == scan.stats.coverage);
    // A second camera that sees the same wall, with no glare.
    let side = crate::scan::multicam::AuxScanView {
        camera_id: "side".into(),
        camera_name: "Side".into(),
        role: lumap_core::project::CameraRole::SecondView,
        corr: scan.corr.clone(),
        map: scan.map.clone(),
        white: Gray::from_fn(w, h, |_, _| 120),
        black: Gray::new(w, h),
        stats: scan.stats.clone(),
        lag_ms: 0,
    };
    scan.views.insert("side".into(), side);
    let merged = scan.merged().unwrap();
    assert_eq!(merged.camera_ids, vec!["main".to_string(), "side".into()]);
    assert!(merged.contributions[1].glare_rescued > 0);
    assert!(Arc::ptr_eq(&merged, &scan.merged().unwrap()));
    // The glare is seen past; the cameras agree everywhere; nothing new reached.
    assert!(scan.open_troubles().is_empty() && scan.unsure_areas().is_empty());
    assert_eq!(scan.coverage(), scan.stats.coverage);
    // Another camera joins: merged again.
    let mut third = scan.views["side"].clone();
    third.camera_id = "sofa".into();
    scan.views.insert("sofa".into(), third);
    assert!(!Arc::ptr_eq(&merged, &scan.merged().unwrap()));
}

#[test]
fn downscale_rgba_clamps_width_and_preserves_aspect() {
    let src = Rgba::from_fn(1920, 1080, |x, _| [u8::from(x > 960) * 200, 120, 80, 255]);
    let s = downscale_rgba(&src, 960);
    assert_eq!(
        (s.width, s.height, s.get(10, 10)),
        (960, 540, [0, 120, 80, 255])
    );
    assert_eq!(
        (s.get(900, 10), downscale_rgba(&s, 960).width),
        ([200, 120, 80, 255], 960)
    );
}

#[test]
fn load_runs_surface_finder_on_camera_png_not_photo_png() {
    let b = crate::scan::leaning_scan("wall");
    let (cw, ch) = (b.corr.cam_w, b.corr.cam_h);
    let color = Rgba::from_fn(cw, ch, |x, y| {
        if (45..115).contains(&x) && (25..65).contains(&y) {
            [230; 4]
        } else {
            [40, 40, 40, 255]
        }
    });
    let (dir, def) = (tempfile::tempdir().unwrap(), ScanStats::default());
    let p = dir.path().to_path_buf();
    let scan = ScanData::build("wall", p, "cam", b.corr, b.white, b.black, &color, &def);
    assert!(!scan.found.is_empty());
    scan.save(&color).unwrap();
    // Overwrite photo.png with blank pixels so load must use camera.png for find::from_camera.
    let blank = Rgba::new(scan.photo.width, scan.photo.height);
    save_rgba(&dir.path().join("photo.png"), &blank).unwrap();
    let loaded = ScanData::load("wall", dir.path()).unwrap();
    assert_eq!(loaded.found.len(), scan.found.len());
    for (x, y) in loaded.found.iter().zip(&scan.found) {
        assert_eq!(
            (x.kind, &x.label, x.points.len()),
            (y.kind, &y.label, y.points.len())
        );
        assert!(x
            .points
            .iter()
            .zip(&y.points)
            .all(|(p, q)| p.distance(*q) < 1.0));
    }
}

#[test]
fn lens_and_two_view_rule_persist_and_flat_room_has_no_rule() {
    let flat = crate::scan::leaning_scan("wall");
    assert!(flat.rule().is_none() && flat.relief_at(10, 10).is_none());
    assert!(flat.relief_picture().is_none());
    let (cw, ch) = (320u32, 180u32);
    let mut id = lumap_vision::lens::LensDistortion::identity(cw, ch);
    id.k1 = 0.03;
    let mut proj = vec![[f32::NAN, f32::NAN]; (cw * ch) as usize];
    for (i, slot) in proj.iter_mut().enumerate() {
        let v = lumap_core::geom::Vec2::new((i % 320) as f64 + 0.5, (i / 320) as f64 + 0.5);
        let c = id.undistort(v);
        let (nx, ny) = ((c.x - 160.0) / 320.0, (90.0 - c.y) / 320.0);
        let z = if nx < -0.2 {
            2.2
        } else if (0.05..0.32).contains(&nx) && (-0.18..0.18).contains(&ny) {
            1.85
        } else {
            3.0
        };
        let (px, py) = (
            320.0 + 520.0 * (0.45 + nx * z) / z,
            180.0 - 520.0 * (0.05 + ny * z) / z,
        );
        if (0.0..640.0).contains(&px) && (0.0..360.0).contains(&py) {
            *slot = [px as f32, py as f32];
        }
    }
    let corr = Correspondence {
        cam_w: cw,
        cam_h: ch,
        proj_w: 640,
        proj_h: 360,
        confidence: vec![255; proj.len()],
        band: Vec::new(),
        proj,
    };
    let (color, dir, g, def) = (
        Rgba::from_fn(cw, ch, |_, _| [100; 4]),
        tempfile::tempdir().unwrap(),
        Gray::new(cw, ch),
        ScanStats::default(),
    );
    let scan = ScanData::build(
        "proj",
        dir.path().into(),
        "cam",
        corr,
        g.clone(),
        g,
        &color,
        &def,
    );
    assert!(scan.rule().is_some() && scan.relief_at(200, 90).is_some());
    assert!(
        scan.relief_picture().is_some()
            && scan.lens().is_some_and(|l| (l.k1 - 0.03).abs() <= 0.005)
    );
    scan.save(&color).unwrap();
    let loaded = ScanData::load("proj", dir.path()).unwrap();
    assert_eq!(
        (loaded.rule(), loaded.stats.lens),
        (scan.rule(), scan.stats.lens)
    );
    assert!(loaded.relief_at(200, 90).is_some());
}

#[test]
fn a_scan_folder_whose_pictures_are_of_another_size_is_refused_with_a_reason() {
    let b = crate::scan::leaning_scan("wall");
    let (cw, ch) = (b.corr.cam_w, b.corr.cam_h);
    let color = Rgba::from_fn(cw, ch, |x, _| [(x % 200) as u8 + 40, 90, 90, 255]);
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().to_path_buf();
    let def = ScanStats::default();
    let scan = ScanData::build("wall", p, "cam", b.corr, b.white, b.black, &color, &def);
    scan.save(&color).unwrap();
    assert!(ScanData::load("wall", dir.path()).is_ok());
    // A re-scan at another camera size that stopped part-way: white or black bigger than the
    // map, and the folder is refused, naming it, instead of read past its end.
    let (bw, bh) = (cw * 2, ch * 2);
    for name in ["white.png", "black.png"] {
        scan.save(&color).unwrap();
        save_gray(&dir.path().join(name), &Gray::new(bw, bh)).unwrap();
        let err = ScanData::load("wall", dir.path()).err().unwrap();
        assert!(
            err.contains(name) && err.contains("scan this projector again"),
            "{err}"
        );
    }
    // The colour photo is only looked at: one of another size (bigger, or as wide and less
    // tall) leaves the scan loading, shown by its white photo, and moving it with its camera
    // reads no pixel past the photo's end.
    for (pw, ph) in [(bw, bh), (cw, ch / 2)] {
        scan.save(&color).unwrap();
        save_rgba(&dir.path().join("camera.png"), &Rgba::new(pw, ph)).unwrap();
        let loaded = ScanData::load("wall", dir.path()).unwrap();
        assert_eq!(loaded.corr.cam_w, cw);
        assert!(loaded.camera_preview.is_none());
        let photo = loaded.camera_photo();
        assert_eq!(
            (photo.width, photo.height),
            (loaded.white.width, loaded.white.height)
        );
        let moved = loaded.shifted(3.0, -4.0).unwrap();
        assert_eq!((moved.corr.cam_w, moved.corr.cam_h), (cw, ch));
    }
    // A projector size no projector has is refused too.
    scan.save(&color).unwrap();
    let toml = dir.path().join("scan.toml");
    let text = std::fs::read_to_string(&toml).unwrap();
    let (pw, ph) = scan.stats.projector_size;
    let huge = text.replace(&format!("{pw}, {ph}"), "4000000, 4000000");
    assert_ne!(huge, text);
    std::fs::write(&toml, huge).unwrap();
    assert!(ScanData::load("wall", dir.path()).is_err());
}

#[test]
fn a_shadow_is_read_in_the_camera_pixel_a_map_point_lies_in() {
    use lumap_core::geom::Vec2;
    // Projector pixel (x, y) is seen three quarters into camera pixel (x, y), where rounding
    // would read the next one.
    let mut scan = crate::scan::leaning_scan("wall");
    let (w, h) = (160u32, 90u32);
    scan.map = ProjectorMap {
        proj_w: w,
        proj_h: h,
        cam: (0..h)
            .flat_map(|y| (0..w).map(move |x| [x as f32 + 0.75, y as f32 + 0.75]))
            .collect(),
        filled: Vec::new(),
        guessed: Vec::new(),
    };
    scan.unreached.mask = Gray::from_fn(w, h, |x, _| if x == 41 { 255 } else { 0 });
    scan.unreached.occluder_edges = Gray::new(w, h);
    scan.unreached.unreached_fraction = 0.01;
    let reached = |x: f64| crate::scan::surface::reaches(&scan, Vec2::new((x + 0.5) / 160.0, 0.5));
    assert!(reached(40.0) && reached(42.0));
    assert!(!reached(41.0));
    // Drawn a pixel wide all round, the shadow's column is the middle of three.
    let heat = scan.unreached_heat(w, [255, 0, 0]).unwrap();
    let shaded: Vec<u32> = (0..w).filter(|x| heat.get(*x, 45)[3] > 0).collect();
    assert_eq!(shaded, [40, 41, 42]);
}

#[test]
fn response_curve_and_fallback_notice_persist_across_save_and_load() {
    use lumap_vision::exposure::response::{CameraResponse, ResponseSource, FALLBACK_NOTICE};

    let b = crate::scan::leaning_scan("wall");
    let (cw, ch) = (b.corr.cam_w, b.corr.cam_h);
    let color = Rgba::from_fn(cw, ch, |_, _| [110; 4]);
    let dir = tempfile::tempdir().unwrap();
    let mut scan = ScanData::build(
        "wall",
        dir.path().to_path_buf(),
        "cam",
        b.corr,
        b.white,
        b.black,
        &color,
        &ScanStats::default(),
    );

    let fallback = ResponseInfo::from(&CameraResponse::fallback(42, 0.35));
    assert_eq!(fallback.notice(), Some(FALLBACK_NOTICE));
    assert!(fallback.used_fallback);
    scan.stats.response = Some(fallback.clone());
    scan.save(&color).unwrap();

    let loaded = ScanData::load("wall", dir.path()).unwrap();
    let got = loaded.stats.response.as_ref().unwrap();
    assert_eq!(got, &fallback);
    assert_eq!(got.notice(), Some(FALLBACK_NOTICE));
    assert!(loaded.light.clean.is_none());

    let measured = ResponseInfo::from(&CameraResponse::from_gamma(
        2.0,
        ResponseSource::Measured,
        350,
        0.08,
    ));
    assert_eq!(measured.notice(), None);
    assert!(!measured.used_fallback);
    scan.stats.response = Some(measured.clone());
    scan.save(&color).unwrap();
    let reloaded = ScanData::load("wall", dir.path()).unwrap();
    let resp_info = reloaded.stats.response.as_ref().unwrap();
    let curve = resp_info.to_camera_response();
    assert_eq!(curve.source, ResponseSource::Measured);
    assert!((curve.edge_pull_px - 0.08).abs() < 1e-9);
    assert!((resp_info.error_with_pull(0.12) - 0.20).abs() < 1e-9);
    let mid_got = f64::from(curve.linearize(128));
    let mid_want = (128.0_f64 / 255.0).powf(2.0);
    assert!(
        (mid_got - mid_want).abs() < 0.02,
        "reconstructed curve mid {mid_got:.3} vs {mid_want:.3}"
    );
}

#[test]
fn legacy_scan_toml_without_proven_loads_and_proven_round_trips() {
    let legacy_toml = r#"
camera = "cam"
projector_size = [160, 90]
camera_size = [160, 90]
valid_fraction = 0.9
coverage = 0.85
mean_contrast = 120.0
taken = 1700000000
"#;
    let parsed: ScanInfo = toml::from_str(legacy_toml).unwrap();
    assert!(parsed.proven.is_none());

    let b = crate::scan::leaning_scan("wall");
    let color = Rgba::from_fn(b.corr.cam_w, b.corr.cam_h, |_, _| [100, 100, 100, 255]);
    let dir = tempfile::tempdir().unwrap();
    let mut scan = ScanData::build(
        "wall",
        dir.path().to_path_buf(),
        "cam",
        b.corr,
        b.white,
        b.black,
        &color,
        &ScanStats::default(),
    );
    let rec = lumap_vision::proven_score::ProvenRecord {
        score: 0.96,
        goal_px: 2.0,
        sigma_scale: 1.15,
        scale_mm_per_px: Some(1.5),
        stale_after_bump: false,
        proven_count: 3,
        close_count: 0,
        unsure_count: 1,
        hidden_count: 0,
        headline: "96 % proven within 3 mm.".into(),
        top_unsure: Some("Unsure: right side of tall panel".into()),
    };
    scan.stats.proven = Some(rec.clone());
    scan.save(&color).unwrap();

    let loaded = ScanData::load("wall", dir.path()).unwrap();
    assert_eq!(loaded.stats.proven.as_ref(), Some(&rec));
}
