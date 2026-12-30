//! Tests of the soundboard and shortcut routes.

use super::*;
use crate::web::auth::RemoteAuth;

#[test]
fn speaker_capability_payload_matches_hardware_honestly() {
    let mono =
        speaker_capability_from_setup(Some(&SpeakerSetup::from_topology(SpeakerTopology::Mono)));
    assert_eq!(mono.speaker_layout, "mono");
    assert_eq!(mono.banner, BANNER_MONO);

    let stereo =
        speaker_capability_from_setup(Some(&SpeakerSetup::from_topology(SpeakerTopology::Stereo)));
    assert_eq!(stereo.speaker_layout, "stereo");
    assert_eq!(stereo.banner, BANNER_STEREO);

    let surround = speaker_capability_from_setup(Some(&SpeakerSetup::from_topology(
        SpeakerTopology::Surround71,
    )));
    assert_eq!(surround.speaker_layout, "surround");
    assert_eq!(surround.channel_count, 8);
    assert_eq!(surround.banner, BANNER_SURROUND);
}

#[test]
fn soundboard_routes_enforce_roles_and_finite_coords() {
    let st = RemoteSoundboardState {
        sfx_palette: vec![RemoteSoundPaletteItem {
            id: "bell".into(),
            label: "Bell".into(),
            custom: false,
        }],
        ..RemoteSoundboardState::default()
    };
    let (guest, act) = handle_soundboard_route(
        RemoteRole::Guest,
        "POST",
        "/api/soundboard/sfx",
        r#"{"surface_id":"wall","clip_id":"bell","uv":[0.2,0.8]}"#,
        &st,
    );
    assert_eq!(guest.status, 403);
    assert!(act.is_none());

    let (ok, act) = handle_soundboard_route(
        RemoteRole::Room,
        "POST",
        "/api/soundboard/sfx",
        r#"{"surface_id":"wall","clip_id":"bell","uv":[0.2,0.8]}"#,
        &st,
    );
    assert_eq!(ok.status, 200);
    assert_eq!(
        act,
        Some(SoundboardCommand::PlaySfx {
            surface_id: "wall".into(),
            uv: [0.2, 0.8],
            clip_id: "bell".into(),
        })
    );
}

#[test]
fn a_room_phone_cannot_send_a_file_path_as_a_soundboard_clip() {
    let mut state = super::super::RemoteState::default();
    state.soundboard.loop_palette = vec![RemoteSoundPaletteItem {
        id: "rain".into(),
        label: "Rain".into(),
        custom: false,
    }];
    state.soundboard.sfx_palette = vec![RemoteSoundPaletteItem {
        id: "bell".into(),
        label: "Bell".into(),
        custom: false,
    }];
    let path = r#""custom:\\\\192.168.1.77\\x\\a.wav""#;
    for (url, body) in [
        (
            "/api/soundboard/loop",
            format!(r#"{{"clip_id":{path},"surface_id":"wall","uv":[0.5,0.5]}}"#),
        ),
        (
            "/api/soundboard/sfx",
            format!(r#"{{"clip_id":{path},"surface_id":"wall","uv":[0.5,0.5]}}"#),
        ),
    ] {
        let res = RemoteRole::Room.parse_request_from(None, "POST", url, &body, &state);
        assert_eq!(res.status, 400, "{url}: {}", res.body);
        assert!(res.commands.is_empty(), "{url} sent a command");
    }
    let ok = RemoteRole::Room.parse_request_from(
        None,
        "POST",
        "/api/soundboard/loop",
        r#"{"clip_id":"rain","surface_id":"wall","uv":[0.5,0.5]}"#,
        &state,
    );
    assert_eq!(ok.status, 200, "{}", ok.body);
    assert_eq!(ok.commands.len(), 1);
}

#[test]
fn shortcut_token_is_scoped_rejects_bad_or_revoked_and_cannot_escalate_to_api_cue_go() {
    let auth = RemoteAuth::new();
    let sc = RoomShortcut {
        id: "bedtime".into(),
        label: "Bedtime".into(),
        secret_token: "nfc-secret-xyz".into(),
        target: ShortcutTarget::SetWindDown(true),
        enabled: true,
        rate_limit_ms: 1500,
    };
    // Escalation attempt: the NFC secret presented to the live resolver for /api/cue/go proves
    // no role and no phone (HTTP 401).
    let hdrs = vec![
        (
            "Authorization".to_string(),
            format!("Bearer {}", sc.secret_token),
        ),
        ("X-Lumap-Token".to_string(), sc.secret_token.clone()),
    ];
    let phones = super::super::phones::PhoneStore::new_in_memory();
    assert_eq!(
        super::super::caller::resolve_caller(&auth, &phones, &hdrs, "/api/cue/go", 0),
        (None, None),
        "NFC sticker secret must never grant /api/cue/go or master access"
    );
    assert_eq!(
        super::super::caller::resolve_caller(
            &auth,
            &phones,
            &[],
            &format!("/api/cue/go?token={}", sc.secret_token),
            0
        ),
        (None, None)
    );

    let shortcuts = vec![sc.clone()];
    // Wrong secret and unknown ID both return uniform 403 to prevent ID enumeration.
    let (bad, act) =
        handle_shortcut_public_route("GET", "/go/bedtime?k=wrong", &[], "", &shortcuts);
    assert_eq!(bad.status, 403);
    assert!(act.is_none());
    let (missing, missing_act) =
        handle_shortcut_public_route("GET", "/go/no-such-id?k=wrong", &[], "", &shortcuts);
    assert_eq!(missing.status, 403);
    assert_eq!(missing.body, bad.body);
    assert!(missing_act.is_none());
    let (bad_post, _) = handle_shortcut_public_route(
        "POST",
        "/api/shortcut/bedtime",
        &[],
        r#"{"k":"wrong"}"#,
        &shortcuts,
    );
    let (missing_post, _) = handle_shortcut_public_route(
        "POST",
        "/api/shortcut/no-such-id",
        &[],
        r#"{"k":"wrong"}"#,
        &shortcuts,
    );
    assert_eq!((bad_post.status, missing_post.status), (403, 403));
    assert_eq!(bad_post.body, missing_post.body);

    // Valid GET /go/<id>?k=<secret> changes nothing and renders a POST "Do it" form.
    let (good, act) =
        handle_shortcut_public_route("GET", "/go/bedtime?k=nfc-secret-xyz", &[], "", &shortcuts);
    assert_eq!(good.status, 200);
    assert!(!good.body.contains("<script"));
    assert!(!good.body.contains("<style"));
    assert!(good.body.contains("method=\"POST\"") && good.body.contains("Do it"));
    assert!(
        act.is_none(),
        "GET /go/<id> must never trigger the shortcut"
    );

    // POST /go/<id> triggers the shortcut.
    let (post, post_act) =
        handle_shortcut_public_route("POST", "/go/bedtime", &[], "k=nfc-secret-xyz", &shortcuts);
    assert_eq!(post.status, 200);
    assert!(post.body.contains("Done:"));
    assert_eq!(
        post_act,
        Some(ShortcutRouteAction::Trigger {
            id: "bedtime".into(),
            secret: "nfc-secret-xyz".into(),
        })
    );

    // Revoked shortcut is rejected.
    let mut revoked = sc;
    revoked.enabled = false;
    let (rev_resp, rev_act) = handle_shortcut_public_route(
        "POST",
        "/api/shortcut/bedtime",
        &[("X-Shortcut-Secret".into(), "nfc-secret-xyz".into())],
        "",
        &[revoked],
    );
    assert_eq!(rev_resp.status, 403);
    assert!(rev_act.is_none());
}
