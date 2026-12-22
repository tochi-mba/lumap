#![allow(clippy::unwrap_used)]
use super::super::companion_mic::{CompanionMicHub, FakeMicStt};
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
    let token = e.remote.as_ref().unwrap().token().to_string();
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
    assert!(gives || answer.contains("not rendered yet"), "{answer}");
    gives
}

#[test]
fn the_camera_picture_waits_for_a_persons_ask_and_goes_again_after_30_seconds() {
    use std::time::{Duration, Instant};
    let mut e = camera_view_on();
    let token = e.remote.as_ref().unwrap().token().to_string();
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
        e.tell_companion(NOT_LUMAPS, TellFrom::Lumap);
    }));
    // A voice that does not say whether it spoke to the companion: only the microphone knows.
    assert!(!opens(|e| {
        assert_eq!(
            e.tell_companion(NOT_LUMAPS, TellFrom::Speech),
            Some(Listener::OutsideAi)
        );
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

/// The microphone open, a program listening on the phone remote, and the room talking.
struct TalkingRoom {
    e: Editor,
    hub: CompanionMicHub,
    ears: FakeMicStt,
    token: String,
}

impl TalkingRoom {
    fn new(push_to_talk: bool) -> Self {
        let mut e = camera_view_on();
        assert!(e.companion_settings(|c| {
            c.name = "Nova".into();
            c.mic.enabled = true;
            c.mic.push_to_talk = push_to_talk;
        }));
        let ears = FakeMicStt::default();
        let mut hub = CompanionMicHub::default();
        hub.set_bridge(Box::new(ears.clone()));
        let token = e.remote.as_ref().unwrap().token().to_string();
        let mut room = Self {
            e,
            hub,
            ears,
            token,
        };
        room.at(1.0);
        // The program reads the events, so what lumap does not know goes to it.
        let (status, _) = request(
            &room.e,
            &room.token,
            "GET",
            "/api/companion/events?since=0",
            "",
        );
        assert_eq!(status, 200);
        room
    }

    /// One look at the microphone at `t`: how many utterances reached the companion.
    fn at(&mut self, t: f64) -> usize {
        self.hub.set_clock_for_test(t);
        self.e.poll_companion_mic(&mut self.hub)
    }

    /// `words` heard in the second before `t`.
    fn heard(&mut self, t: f64, words: &str) -> usize {
        self.ears.push_final(words, Some(t - 1.0), Some(t));
        self.at(t)
    }

    /// The program posts `body` to `path` over the remote, and the microphone is looked at.
    fn program_posts(&mut self, t: f64, path: &str, body: &str) {
        let (status, answer) = request(&self.e, &self.token, "POST", path, body);
        assert_eq!(status, 200, "{answer}");
        self.e.poll_remote(t);
        assert_eq!(self.at(t), 0);
    }

    /// The program makes the companion ask something in the room.
    fn program_alerts(&mut self, t: f64) {
        let body = r#"{"text":"Is anybody there?","mood":"alert"}"#;
        self.program_posts(t, "/api/companion/say", body);
        assert!(self.e.ears_snapshot().follow_up_remaining_secs > 0.0);
    }

    /// What the program polling for the picture is answered.
    fn picture(&mut self) -> u16 {
        polled_at(&mut self.e, std::time::Instant::now())
    }
}

#[test]
fn talk_overheard_after_a_programs_alert_opens_no_camera_view() {
    // Waiting for its name, and waiting for the button.
    for push_to_talk in [false, true] {
        let mut room = TalkingRoom::new(push_to_talk);
        room.program_alerts(10.0);
        assert_eq!(room.heard(12.0, NOT_LUMAPS), 1, "{push_to_talk}");
        // The words did go to the program: only the picture is kept back.
        assert_eq!(
            room.e.companion.tell.last_sent_to,
            Some(Listener::OutsideAi)
        );
        assert_eq!(room.picture(), 503, "{push_to_talk}");
        assert!(!mcp_gives_a_picture(&room.e), "{push_to_talk}");

        // Typed in lumap, it is a person's ask.
        room.e.companion.tell.draft = NOT_LUMAPS.into();
        assert_eq!(room.e.send_companion_draft(), Some(Listener::OutsideAi));
        assert_eq!(room.picture(), 200, "{push_to_talk}");
    }
}

#[test]
fn overheard_talk_does_not_make_a_persons_ask_last_longer() {
    let mut room = TalkingRoom::new(false);
    assert_eq!(room.heard(10.0, &format!("Nova, {NOT_LUMAPS}")), 1);
    let until = room.e.companion.camera_view_until;
    assert!(until.is_some());
    room.program_alerts(12.0);
    assert_eq!(room.heard(14.0, NOT_LUMAPS), 1);
    assert_eq!(room.e.companion.camera_view_until, until);
}

#[test]
fn speech_meant_for_the_companion_opens_the_camera_view_even_after_an_alert() {
    // Its name in the same breath.
    let mut room = TalkingRoom::new(false);
    room.program_alerts(10.0);
    assert_eq!(room.heard(12.0, &format!("Hey Nova, {NOT_LUMAPS}")), 1);
    assert_eq!(room.picture(), 200);

    // Its name alone, then the ask.
    let mut room = TalkingRoom::new(false);
    assert_eq!(room.heard(10.0, "Hey Nova"), 0);
    assert_eq!(room.heard(13.0, NOT_LUMAPS), 1);
    assert_eq!(room.picture(), 200);

    // The button held in lumap.
    let mut room = TalkingRoom::new(true);
    room.program_alerts(10.0);
    room.e.set_ears_ui_ptt(true);
    assert_eq!(room.at(11.0), 0);
    assert_eq!(room.heard(13.0, NOT_LUMAPS), 1);
    assert_eq!(room.picture(), 200);
}

#[test]
fn a_name_said_before_an_alert_does_not_cover_talk_after_its_own_six_seconds() {
    let mut room = TalkingRoom::new(false);
    assert_eq!(room.heard(10.0, "Hey Nova"), 0);
    // The program's question keeps the window open to 20 s; the name counted to 16 s.
    room.program_alerts(14.0);
    assert_eq!(room.heard(18.0, NOT_LUMAPS), 1);
    assert_eq!(room.picture(), 503);
}

#[test]
fn a_name_that_cannot_be_said_opens_no_camera_view() {
    let mut room = TalkingRoom::new(false);
    assert!(room.e.companion_settings(|c| c.name = "***".into()));
    assert_eq!(room.heard(10.0, NOT_LUMAPS), 1);
    assert_eq!(room.picture(), 503);
}

#[test]
fn a_name_heard_without_its_sound_time_opens_no_camera_view() {
    // A helper that sends bare text: these may be the companion's own words, which a program
    // chose, heard back from the loudspeaker after it stopped talking.
    let mut room = TalkingRoom::new(false);
    room.ears
        .push_final(&format!("Nova, {NOT_LUMAPS}"), None, None);
    assert_eq!(room.at(10.0), 1);
    assert_eq!(
        room.e.companion.tell.last_sent_to,
        Some(Listener::OutsideAi)
    );
    assert_eq!(room.picture(), 503);

    // Nor does its name alone cover the talk after it.
    room.ears.push_final("Nova", None, None);
    assert_eq!(room.at(20.0), 0);
    assert_eq!(room.heard(23.0, NOT_LUMAPS), 1);
    assert_eq!(room.picture(), 503);
}
