#![allow(clippy::unwrap_used)]
use super::super::companion_tell::{Listener, TellFrom};
use super::*;
use lumap_control::mcp::McpProfile;
use lumap_control::web::{RemoteRole, RemoteState};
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

/// One request to the phone remote as a program would send it, with `token`: the status and
/// the answer, headers and all.
fn request(e: &Editor, token: &str, method: &str, path: &str, body: &str) -> (u16, String) {
    use std::io::{Read, Write};
    let remote = e.remote.as_ref().unwrap();
    let mut s = std::net::TcpStream::connect(("127.0.0.1", remote.addr().port())).unwrap();
    write!(
        s,
        "{method} {path} HTTP/1.1\r\nHost: x\r\nAuthorization: Bearer {token}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .unwrap();
    let mut resp = Vec::new();
    s.read_to_end(&mut resp).unwrap();
    let resp = String::from_utf8_lossy(&resp).into_owned();
    let status = resp.split_whitespace().nth(1).unwrap().parse().unwrap();
    (status, resp)
}

/// `GET /api/companion/view.png` with the full link's token.
fn view_png_status(e: &Editor) -> u16 {
    let token = e.remote.as_ref().unwrap().token().clone();
    request(e, &token, "GET", "/api/companion/view.png", "").0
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
    // A person asked an outside AI something, so only the permission is in the way below.
    e.mark_companion_feed_read();
    assert_eq!(
        e.tell_companion(NOT_LUMAPS, TellFrom::Lumap),
        Some(Listener::OutsideAi)
    );
    publish_camera_picture(&e);
    e.tick_companion(std::time::Instant::now(), 0.5, None);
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

/// Something lumap does not do itself, so it goes to the outside AI that is listening.
const NOT_LUMAPS: &str = "design a cosy cinema scene for Friday";

/// An editor whose companion may show the live camera, with the phone remote on.
fn camera_view_on() -> Editor {
    let mut e = Editor::new(demo_project(), None);
    e.start_ephemeral_remote();
    assert!(e.companion_settings(|c| {
        c.enabled = true;
        c.speak_audio = false;
        c.vision.enabled = true;
        c.vision.mode = CompanionViewMode::LiveCamera;
        c.allow_camera_view = true;
    }));
    e.poll_remote(0.0);
    e
}

/// A program asks for the picture, lumap draws one frame at `now` with the camera running, and
/// the program asks again: what the second ask is answered.
fn polled_at(e: &mut Editor, now: std::time::Instant) -> u16 {
    view_png_status(e);
    let camera = VisionRgba::from_fn(32, 18, |_, _| [10, 200, 30, 255]);
    e.tick_companion(now, 1.0, None);
    maybe_publish_companion_view(e, Some(&camera), now);
    while e
        .companion
        .view_worker_busy
        .load(std::sync::atomic::Ordering::Acquire)
    {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    view_png_status(e)
}

/// Whether the MCP `companion_view` tool hands a picture on.
fn mcp_gives_a_picture(e: &Editor) -> bool {
    let key = e.remote.as_ref().unwrap().mcp_token(McpProfile::Companion);
    let call = r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"companion_view","arguments":{}}}"#;
    let (status, answer) = request(e, &key, "POST", "/api/companion/mcp", call);
    assert_eq!(status, 200, "{answer}");
    let gives = answer.contains("image/png");
    assert!(gives || answer.contains(NO_RECENT_ASK_REASON), "{answer}");
    gives
}

#[test]
fn the_camera_picture_waits_for_a_persons_ask_and_goes_again_after_30_seconds() {
    use std::time::{Duration, Instant};
    let mut e = camera_view_on();
    let token = e.remote.as_ref().unwrap().token().clone();
    let start = Instant::now();

    // A program that polls the picture and reads the events, with nobody asking anything.
    let (status, _) = request(&e, &token, "GET", "/api/companion/events?since=0", "");
    assert_eq!(status, 200);
    assert_eq!(polled_at(&mut e, start), 503);
    assert!(!mcp_gives_a_picture(&e));

    // It cannot ask on a person's behalf either.
    let body = format!(r#"{{"text":"{NOT_LUMAPS}"}}"#);
    let (status, _) = request(&e, &token, "POST", "/api/companion/tell", &body);
    assert_eq!(status, 200);
    e.poll_remote(1.0);
    assert_eq!(e.companion.tell.last_sent_to, Some(Listener::OutsideAi));
    assert_eq!(polled_at(&mut e, start + Duration::from_secs(1)), 503);

    // The owner asks: the program it went to may look, for a while and no longer.
    assert_eq!(
        e.tell_companion(NOT_LUMAPS, TellFrom::Lumap),
        Some(Listener::OutsideAi)
    );
    let asked = Instant::now();
    assert_eq!(polled_at(&mut e, asked + Duration::from_secs(20)), 200);
    assert!(mcp_gives_a_picture(&e));
    assert_eq!(polled_at(&mut e, asked + Duration::from_secs(31)), 503);
    assert!(!mcp_gives_a_picture(&e));
    assert_eq!(polled_at(&mut e, asked + Duration::from_secs(33)), 503);
}

#[test]
fn a_camera_picture_does_not_outlive_the_ask_when_the_view_mode_changes() {
    let mut e = camera_view_on();
    e.mark_companion_feed_read();
    e.tell_companion(NOT_LUMAPS, TellFrom::Lumap);
    publish_camera_picture(&e);
    assert!(e.companion_settings(|c| c.vision.mode = CompanionViewMode::CleanProjector));
    let over = std::time::Instant::now() + CAMERA_VIEW_AFTER_ASK;
    e.tick_companion(over, 1.0, None);
    assert_eq!(view_png_status(&e), 503);
}

#[test]
fn a_view_that_is_not_the_camera_needs_nobody_to_ask() {
    let mut e = camera_view_on();
    assert!(e.companion_settings(|c| c.vision.mode = CompanionViewMode::CleanProjector));
    assert_eq!(polled_at(&mut e, std::time::Instant::now()), 200);
}

/// Whether the camera's picture may leave after `tell`, with an outside AI reading the feed.
fn opens(tell: impl FnOnce(&mut Editor)) -> bool {
    let mut e = camera_view_on();
    e.mark_companion_feed_read();
    tell(&mut e);
    e.companion_view_may_leave(std::time::Instant::now())
}

#[test]
fn only_words_a_known_person_sent_to_an_outside_ai_open_the_camera_view() {
    assert!(opens(|e| {
        e.tell_companion(NOT_LUMAPS, TellFrom::Speech);
    }));
    // What lumap does by itself (the quick buttons send these words too) goes to no AI.
    assert!(!opens(|e| {
        assert_eq!(
            e.tell_companion("quiet for an hour", TellFrom::Lumap),
            Some(Listener::Local)
        );
    }));
    // With no outside AI reading the feed, the words did not go to the one polling.
    assert!(!opens(|e| {
        e.companion.tell.feed_read_at = None;
        e.tell_companion(NOT_LUMAPS, TellFrom::Lumap);
    }));

    // Over the phone remote's real routes, from a remembered phone or a bare token.
    let tell = format!(r#"{{"text":"{NOT_LUMAPS}"}}"#);
    let keys = format!(r#"{{"target_kind":"companion","text":"{NOT_LUMAPS}"}}"#);
    for (role, phone, path, body, want) in [
        (
            RemoteRole::Room,
            Some("phone-r"),
            "/api/companion/tell",
            &tell,
            true,
        ),
        (RemoteRole::Room, None, "/api/companion/tell", &tell, false),
        (
            RemoteRole::Guest,
            Some("phone-g"),
            "/api/companion/tell",
            &tell,
            false,
        ),
        (RemoteRole::Room, None, "/api/keyboard", &keys, false),
        (
            RemoteRole::Room,
            Some("phone-r"),
            "/api/keyboard",
            &keys,
            true,
        ),
    ] {
        let got = opens(|e| {
            let sent = role.parse_request_from(phone, "POST", path, body, &RemoteState::default());
            assert_eq!((sent.status, sent.commands.len()), (200, 1), "{path}");
            for command in sent.commands {
                assert_eq!(e.run_remote_command(command, 1.0), Ok(true), "{path}");
            }
        });
        assert_eq!(got, want, "{role:?} {phone:?} {path}");
    }
}

#[test]
#[allow(clippy::too_many_lines)]
fn helper_timestamps_without_open_clock_or_valid_start_never_open_camera_view() {
    use crate::state::companion_mic::{CompanionMicHub, FakeMicStt};
    use lumap_control::web::RemoteCommand;
    use lumap_core::companion::{CompanionCommand, CompanionMood, PrivacyTier};

    let run_case = |setup: &dyn Fn(&mut CompanionMicHub, &FakeMicStt, &mut Editor),
                    text: &str,
                    s0: Option<f64>,
                    s1: Option<f64>,
                    now_s: f64|
     -> bool {
        let mut e = camera_view_on();
        e.project.companion.name = "Nova".into();
        PrivacyTier::Open.apply(&mut e.project.companion);
        e.mark_companion_feed_read();
        let fake = FakeMicStt::default();
        let mut hub = CompanionMicHub::default();
        hub.set_bridge(Box::new(fake.clone()));
        hub.set_clock_for_test(10.0);
        e.poll_companion_mic(&mut hub);
        setup(&mut hub, &fake, &mut e);
        e.poll_companion_mic(&mut hub);
        hub.set_clock_for_test(now_s);
        fake.push_final(text, s0, s1);
        e.poll_companion_mic(&mut hub);
        e.companion_view_may_leave(std::time::Instant::now())
    };

    // Valid open with finite at_s and in-range start_s/end_s opens the view.
    assert!(run_case(
        &|hub, fake, _| {
            hub.set_clock_for_test(10.0);
            fake.push_open(Some(100.0), Some("Mic"));
        },
        &format!("Nova, {NOT_LUMAPS}"),
        Some(100.5),
        Some(101.0),
        12.0,
    ));

    // No open line at all.
    assert!(!run_case(
        &|_, _, _| {},
        &format!("Nova, {NOT_LUMAPS}"),
        Some(10.5),
        Some(11.0),
        12.0,
    ));
    // Open without at_s.
    assert!(!run_case(
        &|hub, fake, _| {
            hub.set_clock_for_test(10.0);
            fake.push_open(None, Some("Mic"));
        },
        &format!("Nova, {NOT_LUMAPS}"),
        Some(10.5),
        Some(11.0),
        12.0,
    ));
    // Second helper opens without at_s after a prior helper sent at_s.
    assert!(!run_case(
        &|hub, fake, e| {
            hub.set_clock_for_test(10.0);
            fake.push_open(Some(100.0), Some("OldMic"));
            e.poll_companion_mic(hub);
            fake.push_close();
            e.poll_companion_mic(hub);
            hub.set_clock_for_test(11.0);
            fake.push_open(None, Some("NewMic"));
            e.poll_companion_mic(hub);
        },
        &format!("Nova, {NOT_LUMAPS}"),
        Some(101.2),
        Some(101.5),
        12.0,
    ));
    // Only end_s present (no start_s).
    assert!(!run_case(
        &|hub, fake, _| {
            hub.set_clock_for_test(10.0);
            fake.push_open(Some(100.0), Some("Mic"));
        },
        &format!("Nova, {NOT_LUMAPS}"),
        None,
        Some(101.0),
        12.0,
    ));
    // Zero / negative / pre-open / future times.
    for (s0, s1) in [
        (Some(0.0), Some(0.5)),
        (Some(-1.0), Some(100.5)),
        (Some(99.0), Some(100.5)),
        (Some(100.5), Some(105.0)),
    ] {
        assert!(
            !run_case(
                &|hub, fake, _| {
                    hub.set_clock_for_test(10.0);
                    fake.push_open(Some(100.0), Some("Mic"));
                },
                &format!("Nova, {NOT_LUMAPS}"),
                s0,
                s1,
                12.0,
            ),
            "span {s0:?}..{s1:?} must not open camera view"
        );
    }
    // Program alert followed by overheard speech never opens camera view.
    assert!(!run_case(
        &|hub, fake, e| {
            hub.set_clock_for_test(10.0);
            fake.push_open(Some(100.0), Some("Mic"));
            e.poll_companion_mic(hub);
            let _ = e.run_remote_command(
                RemoteCommand::Companion(CompanionCommand::Say {
                    text: "Should I check?".into(),
                    mood: Some(CompanionMood::Alert),
                    duration: Some(30.0),
                    speak: Some(false),
                }),
                10.5,
            );
            e.poll_companion_mic(hub);
        },
        NOT_LUMAPS,
        Some(101.0),
        Some(101.5),
        12.0,
    ));
}

#[test]
fn camera_turned_off_withdraws_published_picture_even_during_active_ask() {
    let mut e = camera_view_on();
    e.mark_companion_feed_read();
    assert_eq!(
        e.tell_companion(NOT_LUMAPS, TellFrom::Lumap),
        Some(Listener::OutsideAi)
    );
    let now = std::time::Instant::now();
    assert_eq!(polled_at(&mut e, now), 200);
    // Camera stops delivering a frame while the 30 s window is still open: withdraw at once.
    maybe_publish_companion_view(&mut e, None, now + std::time::Duration::from_secs(1));
    assert_eq!(view_png_status(&e), 503);
}

#[test]
fn companion_view_refusal_reason_reports_exact_no_recent_ask_line() {
    let mut e = Editor::new(demo_project(), None);
    assert!(e
        .companion_view_refusal_reason(std::time::Instant::now())
        .is_some());
    assert!(e.companion_settings(|c| {
        c.enabled = true;
        c.vision.enabled = true;
        c.vision.mode = CompanionViewMode::LiveCamera;
        c.allow_camera_view = false;
    }));
    assert_eq!(
        e.companion_view_refusal_reason(std::time::Instant::now()),
        Some("live camera view is turned off")
    );
    assert!(e.companion_settings(|c| c.allow_camera_view = true));
    let before = std::time::Instant::now();
    assert_eq!(
        e.companion_view_refusal_reason(before),
        Some(NO_RECENT_ASK_REASON)
    );
    e.mark_companion_feed_read();
    assert_eq!(
        e.tell_companion(NOT_LUMAPS, TellFrom::Lumap),
        Some(Listener::OutsideAi)
    );
    let asked = std::time::Instant::now();
    assert_eq!(e.companion_view_refusal_reason(asked), None);
    assert_eq!(
        e.companion_view_refusal_reason(asked + CAMERA_VIEW_AFTER_ASK),
        Some(NO_RECENT_ASK_REASON)
    );
}
