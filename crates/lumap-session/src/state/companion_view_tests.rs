#![allow(clippy::unwrap_used)]
use super::*;
use lumap_core::project::demo_project;
use lumap_vision::{Gray, Rgba as VisionRgba};

#[test]
fn simulated_wall_toggles_blur_and_shadows_independently() {
    let mut editor = Editor::new(demo_project(), None);
    editor.companion_settings(|c| c.enabled = true);
    let mut scan = crate::scan::leaning_scan("wall");
    let (w, h) = (scan.white.width, scan.white.height);
    scan.sharp = VisionRgba::from_fn(w, h, |_, _| [10, 20, 40, 80]);
    scan.black = Gray::from_fn(w, h, |_, _| 5);
    scan.white = Gray::from_fn(w, h, |_, _| 25);
    let out_id = editor.companion_projector().unwrap();
    scan.projector = out_id;
    editor.scans.put(scan);

    let clean = render_companion_view(
        &mut editor,
        None,
        &CompanionVisionConfig {
            mode: CompanionViewMode::CleanProjector,
            ..Default::default()
        },
    )
    .unwrap();
    let shadowed = render_companion_view(
        &mut editor,
        None,
        &CompanionVisionConfig {
            mode: CompanionViewMode::SimulatedWall,
            simulate_blur: false,
            simulate_shadows: true,
            simulate_washout: false,
            ..Default::default()
        },
    )
    .unwrap();
    let clear = render_companion_view(
        &mut editor,
        None,
        &CompanionVisionConfig {
            mode: CompanionViewMode::SimulatedWall,
            simulate_blur: false,
            simulate_shadows: false,
            simulate_washout: false,
            ..Default::default()
        },
    )
    .unwrap();
    assert_ne!(clean, shadowed);
    assert_eq!(clean, clear);
}

#[test]
fn mask_blurry_zones_removes_blurry_cells_in_black_and_transparent_modes() {
    let mut editor = Editor::new(demo_project(), None);
    editor.companion_settings(|c| c.enabled = true);
    let map = SafeMap::build(
        &editor.project.companion,
        &[("wall".into(), [0.0, 0.0, 1.0, 1.0])],
        Some((2, 1, &[Some(30.0), Some(1.0)])),
        Some((2, 1, &[1.0, 1.0])),
    );
    editor.companion.safe_map = Some(map);

    let black = render_companion_view(
        &mut editor,
        None,
        &CompanionVisionConfig {
            mode: CompanionViewMode::CleanProjector,
            mask_blurry_zones: true,
            mask_fill: ZoneMaskStyle::Black,
            width: 160,
            height: 90,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(black.get_pixel(10, 45).0, [0, 0, 0, 255]);

    let alpha = render_companion_view(
        &mut editor,
        None,
        &CompanionVisionConfig {
            mode: CompanionViewMode::CleanProjector,
            mask_blurry_zones: true,
            mask_fill: ZoneMaskStyle::Transparent,
            width: 160,
            height: 90,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(alpha.get_pixel(10, 45).0, [0, 0, 0, 0]);
    assert_eq!(alpha.get_pixel(140, 45).0[3], 255);

    let hatched = render_companion_view(
        &mut editor,
        None,
        &CompanionVisionConfig {
            mode: CompanionViewMode::CleanProjector,
            mask_blurry_zones: true,
            mask_fill: ZoneMaskStyle::DimHatched,
            width: 160,
            height: 90,
            ..Default::default()
        },
    )
    .unwrap();
    assert_ne!(hatched.get_pixel(10, 45).0, [0, 0, 0, 0]);
    assert_ne!(hatched.as_raw(), black.as_raw());
}

#[test]
fn an_outlined_dead_zone_is_drawn_by_its_outline_not_its_box() {
    let mut editor = Editor::new(demo_project(), None);
    editor
        .project
        .companion
        .dead_zones
        .push(lumap_core::companion::DeadZone {
            id: "diamond".into(),
            label: "Diamond".into(),
            rect: [0.2, 0.2, 0.6, 0.6],
            outline: vec![[0.5, 0.2], [0.8, 0.5], [0.5, 0.8], [0.2, 0.5]],
            ..Default::default()
        });
    let img = render_companion_view(
        &mut editor,
        None,
        &CompanionVisionConfig {
            mode: CompanionViewMode::CleanProjector,
            annotate_dead_zones: true,
            annotate_surfaces: false,
            annotate_safe_spots: false,
            include_self: false,
            mask_blurry_zones: false,
            mask_shadow_zones: false,
            mask_user_dead_zones: false,
            mask_unmapped_areas: false,
            width: 160,
            height: 90,
            ..Default::default()
        },
    )
    .unwrap();
    let red = [239, 68, 68, 255];
    // The box's top-left corner (0.2, 0.2) is bare wall outside the diamond.
    assert_ne!(img.get_pixel(32, 18).0, red);
    assert_ne!(img.get_pixel(127, 71).0, red);
    // The diamond's top and left corners, and the middle of its top-left edge.
    assert_eq!(img.get_pixel(80, 18).0, red);
    assert_eq!(img.get_pixel(32, 45).0, red);
    let (mx, my) = (56_u32, 31_i32);
    let near_edge = (-1..=1).any(|d| img.get_pixel(mx, (my + d) as u32).0 == red);
    assert!(near_edge, "no red on the diamond's edge near ({mx}, {my})");

    // Without an outline the zone is its rectangle again.
    editor.project.companion.dead_zones[0].outline.clear();
    let boxed = render_companion_view(
        &mut editor,
        None,
        &CompanionVisionConfig {
            mode: CompanionViewMode::CleanProjector,
            annotate_dead_zones: true,
            annotate_surfaces: false,
            annotate_safe_spots: false,
            include_self: false,
            mask_blurry_zones: false,
            mask_shadow_zones: false,
            mask_user_dead_zones: false,
            mask_unmapped_areas: false,
            width: 160,
            height: 90,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(boxed.get_pixel(32, 18).0, red);
}

#[test]
fn media_is_hidden_only_in_inspection_copies() {
    let mut editor = Editor::new(demo_project(), None);
    let output = editor.project.outputs[0].id.clone();
    let mut scene = crate::helpers::scene_for_companion(&mut editor, &output, true).unwrap();
    let source = scene.draws[0].source_id.clone();
    let mut s = editor.project.sources.iter_mut();
    s.find(|x| x.id == source).unwrap().kind = lumap_core::project::SourceKind::Image {
        path: "private.png".into(),
    };
    let original = std::sync::Arc::clone(&scene.draws[0].frame);
    let mut public = scene.clone();
    hide_personal_media(&editor, &mut public);
    assert!(!std::sync::Arc::ptr_eq(&original, &public.draws[0].frame));

    // Synthetic companion overlays stay visible even when personal pictures are hidden.
    editor.project.companion.enabled = true;
    editor.sync_companion_source();
    editor.tick_companion(std::time::Instant::now(), 0.0, None);
    editor
        .sources
        .poll_one(lumap_core::companion::COMPANION_SOURCE_ID);
    let with_comp = crate::helpers::scene_for_companion(&mut editor, &output, true).unwrap();
    let comp_idx = with_comp
        .draws
        .iter()
        .position(|d| d.source_id == lumap_core::companion::COMPANION_SOURCE_ID)
        .unwrap();
    let comp_orig = std::sync::Arc::clone(&with_comp.draws[comp_idx].frame);
    let mut redacted = with_comp.clone();
    hide_personal_media(&editor, &mut redacted);
    assert!(std::sync::Arc::ptr_eq(
        &comp_orig,
        &redacted.draws[comp_idx].frame
    ));

    editor.share_assistant_media = true;
    hide_personal_media(&editor, &mut scene);
    assert!(std::sync::Arc::ptr_eq(&original, &scene.draws[0].frame));
}

#[test]
fn camera_view_is_refused_unless_privacy_flag_enabled() {
    let mut editor = Editor::new(demo_project(), None);
    let err = render_companion_view(
        &mut editor,
        None,
        &CompanionVisionConfig {
            mode: CompanionViewMode::LiveCamera,
            ..Default::default()
        },
    )
    .unwrap_err();
    assert!(err.contains("privacy"));

    editor.companion_settings(|c| c.allow_camera_view = true);
    let cam = VisionRgba::from_fn(32, 18, |_, _| [10, 200, 30, 255]);
    let img = render_companion_view(
        &mut editor,
        Some(&cam),
        &CompanionVisionConfig {
            mode: CompanionViewMode::LiveCamera,
            width: 160,
            height: 90,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(img.get_pixel(80, 45).0, [10, 200, 30, 255]);
}

#[test]
fn render_companion_view_png_redacts_image_photo_frame_and_camera_until_shared() {
    let mut cfg = CompanionVisionConfig {
        mode: CompanionViewMode::CleanProjector,
        width: 160,
        height: 90,
        ..Default::default()
    };
    (cfg.mask_user_dead_zones, cfg.include_self) = (false, false);
    let f = std::sync::Arc::new(lumap_sources::Frame::from_fn(16, 16, |x, _| {
        if x % 2 == 0 {
            [250, 20, 20, 255]
        } else {
            [20, 40, 255, 255]
        }
    }));
    let mut proj = demo_project();
    (proj.outputs[0].blend, proj.surfaces[0].crop) = Default::default();
    proj.surfaces[0].source = "priv".into();
    let src = |id: &str, raw: &str| lumap_core::project::Source {
        id: id.into(),
        kind: serde_json::from_str(raw).unwrap(),
    };
    proj.sources
        .push(src("priv", r#"{"kind":"image","path":"p.png"}"#));
    let mut ed = Editor::new(proj, None);
    ed.companion_settings(|c| c.enabled = true);
    ed.sources
        .insert("priv".into(), Box::new(lumap_sources::StaticSource(f)));
    ed.sources.poll_one("priv");
    let dec = |e: &mut Editor| {
        let bytes = encode_png(&render_companion_view(e, None, &cfg).unwrap()).unwrap();
        image::load_from_memory(&bytes).unwrap().to_rgba8()
    };
    for raw in [
        r#"{"kind":"image","path":"p.png"}"#,
        r#"{"kind":"widget","widget":"photo_frame"}"#,
        r#"{"kind":"camera"}"#,
    ] {
        ed.project.sources.last_mut().unwrap().kind = serde_json::from_str(raw).unwrap();
        ed.share_assistant_media = false;
        let off = dec(&mut ed);
        assert!(off
            .pixels()
            .all(|p| p[0].abs_diff(p[1]) <= 2 && p[1].abs_diff(p[2]) <= 2));
        assert!(off.pixels().any(|p| (60..=110).contains(&p[0])));
        ed.share_assistant_media = true;
        let on = dec(&mut ed);
        assert!(on.pixels().any(|p| p[0] > 180 && p[1] < 60 && p[2] < 60));
        assert!(on.pixels().any(|p| p[2] > 180 && p[0] < 60 && p[1] < 60));
    }
    for (raw, public) in [
        (
            r#"{"kind":"room","projector":"left","effect":"shadow_fill"}"#,
            false,
        ),
        (
            r#"{"kind":"room","projector":"left","effect":"trace"}"#,
            true,
        ),
        (
            r#"{"kind":"paint","projector":"left","input":"hand"}"#,
            false,
        ),
    ] {
        ed.project.sources.last_mut().unwrap().kind = serde_json::from_str(raw).unwrap();
        assert_eq!(source_is_public(&ed.project, "priv", 0), public);
    }
}

/// `GET /api/companion/view.png` through the phone remote, as a program would ask it.
fn view_png_status(e: &Editor) -> u16 {
    use std::io::{Read, Write};
    let remote = e.remote.as_ref().unwrap();
    let mut s = std::net::TcpStream::connect(("127.0.0.1", remote.addr().port())).unwrap();
    write!(
        s,
        "GET /api/companion/view.png HTTP/1.1\r\nHost: x\r\nAuthorization: Bearer {}\r\nConnection: close\r\n\r\n",
        remote.token()
    )
    .unwrap();
    let mut resp = Vec::new();
    s.read_to_end(&mut resp).unwrap();
    String::from_utf8_lossy(&resp)
        .split_whitespace()
        .nth(1)
        .unwrap()
        .parse()
        .unwrap()
}

fn publish_camera_picture(e: &Editor) {
    e.remote
        .as_ref()
        .unwrap()
        .publish_companion_view(Some(b"\x89PNG\r\n\x1a\ncamera".to_vec()));
}

#[test]
fn withdrawn_camera_permission_or_another_show_takes_the_companion_picture_down_at_once() {
    let mut e = Editor::new(demo_project(), None);
    e.start_ephemeral_remote();
    assert!(e.companion_settings(|c| {
        c.enabled = true;
        c.vision.enabled = true;
        c.vision.mode = CompanionViewMode::LiveCamera;
        c.allow_camera_view = true;
    }));
    publish_camera_picture(&e);
    assert_eq!(view_png_status(&e), 200);

    // Unticking the camera permission takes the picture down at once.
    assert!(e.companion_settings(|c| c.allow_camera_view = false));
    assert_eq!(view_png_status(&e), 503);

    // So does any other way the permission goes off (an undo, the lab, a consent), on the
    // next frame.
    assert!(e.companion_settings(|c| c.allow_camera_view = true));
    publish_camera_picture(&e);
    assert_eq!(view_png_status(&e), 200);
    e.project.companion.allow_camera_view = false;
    e.tick_companion(std::time::Instant::now(), 1.0, None);
    assert_eq!(view_png_status(&e), 503);

    // Turning the companion off.
    e.project.companion.allow_camera_view = true;
    publish_camera_picture(&e);
    assert!(e.companion_settings(|c| c.enabled = false));
    assert_eq!(view_png_status(&e), 503);

    // Another show opens and keeps the remote: the last show's picture is not served.
    assert!(e.companion_settings(|c| c.enabled = true));
    publish_camera_picture(&e);
    assert_eq!(view_png_status(&e), 200);
    let before = e
        .companion
        .view_epoch
        .load(std::sync::atomic::Ordering::Acquire);
    let mut next = Editor::new(demo_project(), None);
    next.adopt_services(&mut e);
    assert!(next.remote.is_some());
    assert_eq!(view_png_status(&next), 503);
    // A picture of the old show still being drawn is dropped when it is done.
    assert!(
        e.companion
            .view_epoch
            .load(std::sync::atomic::Ordering::Acquire)
            > before
    );
}
