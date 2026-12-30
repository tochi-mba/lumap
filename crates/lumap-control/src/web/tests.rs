#![allow(clippy::unwrap_used)]

use super::*;
use std::io::Write;
use std::net::TcpStream;

fn http_auth(addr: SocketAddr, token: &str, method: &str, path: &str, body: &str) -> (u16, String) {
    let hdrs = format!("Authorization: Bearer {token}\r\nContent-Type: application/json\r\n");
    http_with(addr, method, path, body, &hdrs)
}

fn http_with_raw(
    addr: SocketAddr,
    method: &str,
    path: &str,
    body: &str,
    headers: &str,
) -> (u16, String, String) {
    let mut s = TcpStream::connect(addr).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    write!(s, "{method} {path} HTTP/1.1\r\nHost: {addr}\r\n{headers}Content-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
    let mut text = String::new();
    s.read_to_string(&mut text).unwrap();
    let (head, resp_body) = text.split_once("\r\n\r\n").unwrap_or((&text, ""));
    let status: u16 = head.split_whitespace().nth(1).unwrap().parse().unwrap();
    (status, head.to_string(), resp_body.to_string())
}

fn http_with(
    addr: SocketAddr,
    method: &str,
    path: &str,
    body: &str,
    headers: &str,
) -> (u16, String) {
    let (status, _, body) = http_with_raw(addr, method, path, body, headers);
    (status, body)
}

#[test]
#[allow(
    clippy::too_many_lines,
    reason = "covers every core route in one table"
)]
fn routing_is_pure() {
    let mut state = RemoteState::default();
    state
        .params
        .insert("/show/master".into(), ParamValue::Number(1.0));
    assert_eq!(route("GET", "/", "", &state).0, 200);
    assert!(route("GET", "/?x=1", "", &state)
        .2
        .contains("<title>lumap remote"));
    let (status, mime, json) = route("GET", "/api/state", "", &state);
    assert_eq!((status, mime), (200, "application/json"));
    assert!(json.contains("/show/master"));
    assert_eq!(
        route(
            "POST",
            "/api/param",
            r#"{"address":"/show/master","value":0.5}"#,
            &state
        )
        .0,
        200
    );
    assert_eq!(
        route(
            "POST",
            "/api/param",
            r#"{"address":"bad","value":0.5}"#,
            &state
        )
        .0,
        400
    );
    assert_eq!(route("POST", "/api/param", "not json", &state).0, 400);
    assert_eq!(route("POST", "/api/cue/go", "", &state).0, 200);
    assert_eq!(route("POST", "/api/cue/go", r#"{"id":"x"}"#, &state).0, 200);
    assert_eq!(route("POST", "/api/cue/go", "[1", &state).0, 400);
    assert_eq!(route("POST", "/api/cue/stop", "", &state).0, 200);
    assert_eq!(route("GET", "/nope", "", &state).0, 404);
    assert_eq!(
        commands(
            "POST",
            "/api/param",
            r#"{"address":"/show/blackout","value":true}"#
        ),
        vec![RemoteCommand::Param(ParamPatch {
            address: ParamAddress::parse("/show/blackout").unwrap(),
            value: ParamValue::Bool(true)
        })]
    );
    assert_eq!(
        commands("POST", "/api/cue/go", ""),
        vec![RemoteCommand::CueGo(None)]
    );
    assert_eq!(
        commands("POST", "/api/cue/go", r#"{"id":"c1"}"#),
        vec![RemoteCommand::CueGo(Some("c1".into()))]
    );
    assert_eq!(
        commands("POST", "/api/cue/stop", "{}"),
        vec![RemoteCommand::CueStop]
    );
    assert!(commands("POST", "/api/param", "junk").is_empty());
    assert!(commands("GET", "/api/state", "").is_empty());

    let (code, _, body) = route(
        "POST",
        "/api/notify",
        r#"{"topic":"alert","title":"Front Door","color":[250,204,21]}"#,
        &RemoteState::default(),
    );
    assert_eq!((code, body), (200, "{\"ok\":true}".to_string()));
    assert_eq!(
        route("POST", "/api/notify", "{}", &RemoteState::default()).0,
        400
    );
    let cmds = commands(
        "POST",
        "/api/notify",
        r#"{"topic":"alert","title":"Front Door"}"#,
    );
    assert_eq!(
        cmds,
        vec![RemoteCommand::Asked {
            asker: lumap_core::companion::rights::CompanionAsker::OutsideAi,
            who: None,
            command: Box::new(RemoteCommand::Notify {
                topic: "alert".into(),
                title: "Front Door".into(),
                body: String::new(),
                color: None,
                written: false,
            }),
        }]
    );
    // The page's own form says that somebody typed it for the wall; without a paired phone
    // it is tagged as OutsideAi so the session refuses to bypass Friends are here (D12).
    let sent = commands(
        "POST",
        "/api/notify",
        r#"{"topic":"alert","title":"Dinner","written":true}"#,
    );
    assert!(matches!(
        sent.as_slice(),
        [RemoteCommand::Asked {
            asker: lumap_core::companion::rights::CompanionAsker::OutsideAi,
            who: None,
            command,
        }] if matches!(command.as_ref(), RemoteCommand::Notify { written: true, .. })
    ));
}

#[test]
fn server_round_trip() {
    let server = RemoteServer::bind(0).unwrap();
    let addr = SocketAddr::from(([127, 0, 0, 1], server.addr().port()));
    let mut state = RemoteState {
        name: "Test show".into(),
        ..Default::default()
    };
    state
        .params
        .insert("/show/master".into(), ParamValue::Number(0.75));
    state.cues.push(RemoteCue {
        id: "c1".into(),
        name: "One".into(),
        fade: 2.0,
    });
    server.publish(state);
    let tok = server.token().clone();
    let (status, page) = http_auth(addr, &tok, "GET", "/", "");
    assert_eq!(status, 200);
    assert!(page.contains("lumap remote"));
    // Unauthenticated API calls fail with 401.
    assert_eq!(http_with(addr, "GET", "/api/state", "", "").0, 401);
    let (status, json) = http_auth(addr, &tok, "GET", "/api/state", "");
    assert_eq!(status, 200);
    let parsed: RemoteState = serde_json::from_str(&json).unwrap();
    assert_eq!(parsed.name, "Test show");
    assert_eq!(parsed.cues[0].id, "c1");
    assert_eq!(
        http_auth(
            addr,
            &tok,
            "POST",
            "/api/param",
            r#"{"address":"/show/master","value":0.25}"#
        )
        .0,
        200
    );
    assert_eq!(
        http_auth(addr, &tok, "POST", "/api/cue/go", r#"{"id":"c1"}"#).0,
        200
    );
    assert_eq!(http_auth(addr, &tok, "POST", "/api/param", "nope").0, 400);
    assert_eq!(http_auth(addr, &tok, "GET", "/missing", "").0, 404);
    std::thread::sleep(Duration::from_millis(100));
    let cmds = server.drain();
    assert_eq!(cmds.len(), 2, "{cmds:?}");
    assert!(matches!(&cmds[0], RemoteCommand::Param(p) if p.value == ParamValue::Number(0.25)));
    assert_eq!(cmds[1], RemoteCommand::CueGo(Some("c1".into())));
    assert!(server.drain().is_empty());
    assert!(format!("{server:?}").contains("RemoteServer"));
    drop(server);
    let taken = RemoteServer::bind(0).unwrap();
    assert!(RemoteServer::bind(taken.addr().port()).is_err());
}

#[test]
fn only_json_from_this_page_may_post() {
    let json = Some("application/json");
    let host = Some("192.168.1.2:8080");
    assert!(post_allowed("GET", None, Some("http://evil.example"), host));
    assert!(
        post_allowed("POST", json, None, host),
        "phones send no Origin"
    );
    assert!(post_allowed(
        "POST",
        Some("Application/JSON; charset=utf-8"),
        Some("http://192.168.1.2:8080"),
        host
    ));
    assert!(!post_allowed("POST", Some("text/plain"), None, host));
    assert!(!post_allowed("POST", None, None, host));
    assert!(!post_allowed(
        "POST",
        json,
        Some("http://evil.example"),
        host
    ));
    assert!(!post_allowed(
        "POST",
        json,
        Some("http://192.168.1.2:8080"),
        None
    ));
    assert!(!post_allowed("POST", json, Some("null"), host));
}

#[test]
fn cross_site_posts_change_nothing() {
    let server = RemoteServer::bind(0).unwrap();
    let addr = SocketAddr::from(([127, 0, 0, 1], server.addr().port()));
    let tok = server.token().clone();
    let body = r#"{"address":"/show/master","value":0.3}"#;
    let plain = format!("Authorization: Bearer {tok}\r\nContent-Type: text/plain\r\n");
    assert_eq!(http_with(addr, "POST", "/api/param", body, &plain).0, 403);
    let foreign = format!(
        "Authorization: Bearer {tok}\r\nContent-Type: application/json\r\nOrigin: http://evil.example\r\n"
    );
    assert_eq!(http_with(addr, "POST", "/api/cue/go", "", &foreign).0, 403);
    let own = format!(
        "Authorization: Bearer {tok}\r\nContent-Type: application/json\r\nOrigin: http://{addr}\r\n"
    );
    assert_eq!(http_with(addr, "POST", "/api/param", body, &own).0, 200);
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(server.drain().len(), 1, "only the page's own POST counts");
}

#[test]
fn pin_pairing_cookie_and_rate_limit() {
    let server = RemoteServer::bind(0).unwrap();
    let addr = SocketAddr::from(([127, 0, 0, 1], server.addr().port()));
    assert_eq!(http_with(addr, "GET", "/api/state", "", "").0, 401);
    assert_eq!(
        http_with(addr, "GET", "/api/companion/view.png", "", "").0,
        401
    );

    // Pairing with token returns Set-Cookie: HttpOnly; SameSite=Lax and authenticates API calls.
    let pair_body = serde_json::json!({ "token": server.token() }).to_string();
    let (st, head, _) = http_with_raw(
        addr,
        "POST",
        "/api/pair",
        &pair_body,
        "Content-Type: application/json\r\n",
    );
    assert_eq!(st, 200);
    let cookie_line = head
        .lines()
        .find(|l| l.to_ascii_lowercase().starts_with("set-cookie:"))
        .unwrap();
    assert!(cookie_line.contains("HttpOnly") && cookie_line.contains("SameSite=Lax"));
    let cookie_kv = cookie_line
        .split_once(':')
        .unwrap()
        .1
        .split(';')
        .next()
        .unwrap()
        .trim();
    let (api_st, _) = http_with(
        addr,
        "GET",
        "/api/state",
        "",
        &format!("Cookie: {cookie_kv}\r\n"),
    );
    assert_eq!(api_st, 200);

    // 5 failed PIN attempts trigger 429 Too Many Requests on subsequent attempts.
    for _ in 0..5 {
        let (st, _) = http_with(
            addr,
            "POST",
            "/api/pair",
            r#"{"pin":"000000"}"#,
            "Content-Type: application/json\r\n",
        );
        assert!(st == 401 || st == 200);
    }
    if server.pin() != "000000" {
        let (st, _) = http_with(
            addr,
            "POST",
            "/api/pair",
            r#"{"pin":"000000"}"#,
            "Content-Type: application/json\r\n",
        );
        assert_eq!(st, 429);
    }
}

#[test]
fn page_never_builds_markup_from_names() {
    for (name, text) in [
        ("remote.html", PAGE),
        ("remote.js", PAGE_JS),
        ("remote-companion.js", PAGE_COMPANION_JS),
        ("remote-live.js", assets::PAGE_LIVE_JS),
        ("remote-link.js", assets::PAGE_LINK_JS),
        ("remote-invite.js", assets::PAGE_INVITE_JS),
        ("remote-show.js", assets::PAGE_SHOW_JS),
        ("remote-play.js", assets::PAGE_PLAY_JS),
        ("remote-window.js", assets::PAGE_WINDOW_JS),
        ("remote-photo.js", assets::PAGE_PHOTO_JS),
        ("remote-home.js", assets::PAGE_HOME_JS),
        ("remote-pointer.js", assets::PAGE_POINTER_JS),
        ("remote-wall.js", assets::PAGE_WALL_JS),
        ("remote-cast.js", assets::PAGE_CAST_JS),
        ("remote-dock.js", dock::PAGE_DOCK_JS),
        ("remote-palette.js", assets::PAGE_PALETTE_JS),
        ("remote-pocket.js", assets::PAGE_POCKET_JS),
        ("remote-sketchpad.js", assets::PAGE_SKETCHPAD_JS),
        ("remote-soundboard.js", assets::PAGE_SOUNDBOARD_JS),
        ("remote-shortcuts.js", assets::PAGE_SHORTCUTS_JS),
        ("remote-go.js", assets::PAGE_GO_JS),
        ("remote-trackpad.js", assets::PAGE_TRACKPAD_JS),
        ("remote-room-walk.js", assets::PAGE_ROOM_WALK_JS),
        ("remote-crowd.js", assets::PAGE_CROWD_JS),
        ("remote-terms.js", assets::PAGE_TERMS_JS),
        ("remote-ask.js", PAGE_ASK_JS),
    ] {
        for unsafe_sink in [
            "innerHTML",
            "outerHTML",
            "insertAdjacentHTML",
            "document.write",
            "eval(",
            "new Function",
            "srcdoc",
        ] {
            assert!(!text.contains(unsafe_sink), "{name} uses {unsafe_sink}");
        }
    }
    // Nothing runs inline, so the page's scripts are only its external files.
    assert_eq!(PAGE.matches("<script").count(), 23);
    assert!(!PAGE.contains("<style") && !PAGE.contains(" style=\""));
}

#[test]
fn helpers() {
    let (w, modules) = qr_modules("http://192.168.1.2:8080").unwrap();
    assert!(w >= 21);
    assert_eq!(modules.len(), w * w);
    assert!(modules.iter().any(|m| *m) && modules.iter().any(|m| !*m));
    assert!(
        qr_modules(&"x".repeat(10_000)).is_none(),
        "too long for any QR version"
    );
    let _ = lan_ip();
}

#[test]
fn companion_endpoints_parse_and_validate() {
    let state = RemoteState {
        companion: Some(serde_json::json!({
            "protocol": lumap_core::companion::PROTOCOL_VERSION,
            "enabled": true
        })),
        ..Default::default()
    };
    let (code, _, body) = route("GET", "/api/companion", "", &state);
    assert_eq!(code, 200);
    assert!(body.contains(lumap_core::companion::PROTOCOL_VERSION));

    let mv = route(
        "POST",
        "/api/companion/move",
        r#"{"x":0.4,"y":0.5,"instant":true}"#,
        &state,
    );
    assert_eq!(mv.0, 200);
    assert_eq!(
        commands(
            "POST",
            "/api/companion/move",
            r#"{"x":0.4,"y":0.5,"instant":true}"#
        )
        .len(),
        1
    );
    assert_eq!(route("POST", "/api/companion/move", "{}", &state).0, 400);

    let say = route(
        "POST",
        "/api/companion/say",
        r#"{"text":"Hello wall","mood":"happy","speak":true}"#,
        &state,
    );
    assert_eq!(say.0, 200);
    assert_eq!(
        route(
            "POST",
            "/api/companion/mood",
            r#"{"mood":"bad_mood"}"#,
            &state
        )
        .0,
        400
    );
    assert_eq!(
        route(
            "POST",
            "/api/companion/dead_zones",
            r#"{"label":"Window","rect":[0.1,0.1,0.2,0.2],"reason":"window"}"#,
            &state
        )
        .0,
        200
    );
    assert_eq!(route("GET", "/api/companion/zones", "", &state).0, 200);
    assert_eq!(
        route(
            "POST",
            "/api/companion/vision",
            r#"{"mode":"split_compare","mask_blurry_zones":true,"mask_fill":"transparent"}"#,
            &state
        )
        .0,
        200
    );
    assert_eq!(
        commands(
            "POST",
            "/api/companion/surfaces",
            r#"{"allow":["door"],"block":["lamp"]}"#
        )
        .len(),
        1
    );
    assert_eq!(
        route("POST", "/api/companion/vision", "not-json", &state).0,
        400
    );
}

#[test]
fn companion_events_filters_by_since() {
    let state = RemoteState {
        companion_events: Some(serde_json::json!({
            "protocol": lumap_core::companion::PROTOCOL_VERSION,
            "latest_seq": 2,
            "events": [
                { "seq": 1, "kind": "person_entered" },
                { "seq": 2, "kind": "speech_finished" }
            ]
        })),
        ..Default::default()
    };
    let all = route("GET", "/api/companion/events", "", &state);
    assert_eq!(all.0, 200);
    assert!(all.2.contains("person_entered") && all.2.contains("speech_finished"));
    let since = route("GET", "/api/companion/events?since=1", "", &state);
    assert_eq!(since.0, 200);
    assert!(!since.2.contains("person_entered") && since.2.contains("speech_finished"));
    assert_eq!(
        route("GET", "/api/companion/events?since=abc", "", &state).0,
        400
    );
}

#[test]
fn reading_the_companion_event_feed_is_how_an_outside_ai_is_seen() {
    assert!(reads_companion_events("GET", "/api/companion/events", ""));
    assert!(!reads_companion_events("GET", "/api/companion", ""));
    let call = r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"companion_events","arguments":{}}}"#;
    assert!(reads_companion_events("POST", "/api/companion/mcp", call));
    assert!(reads_companion_events(
        "POST",
        "/api/companion/mcp",
        &format!("[{call}]")
    ));
    let other = r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"companion_say","arguments":{}}}"#;
    assert!(!reads_companion_events("POST", "/api/companion/mcp", other));
    assert!(!reads_companion_events(
        "POST",
        "/api/companion/mcp",
        "not json"
    ));

    let server = RemoteServer::bind(0).unwrap();
    assert!(!server.recent_events_read(30));
    let token = server.token().clone();
    let addr = SocketAddr::from(([127, 0, 0, 1], server.addr().port()));
    let _ = http_auth(addr, &token, "GET", "/api/companion/zones", "");
    assert!(!server.recent_events_read(30), "other reads do not count");
    let (status, _) = http_auth(addr, &token, "GET", "/api/companion/events", "");
    assert_eq!(status, 200);
    assert!(server.recent_events_read(30));
}

#[test]
fn gamepad_endpoints_parse_and_validate() {
    let state = RemoteState {
        game: Some(RemoteGame {
            active: true,
            builtin: true,
            score: 120,
            lives: 3,
            wave: 2,
            waiting_launch: true,
            game_over: false,
            difficulty: lumap_core::arcade::Difficulty::Normal,
            title: "Echo the Room".into(),
            line: "Repeated 2 - Steps 3".into(),
            up_and_down: true,
            ..Default::default()
        }),
        ..Default::default()
    };
    let (code, _, json) = route("GET", "/api/state", "", &state);
    assert_eq!(code, 200);
    assert!(json.contains("\"score\":120"));

    assert_eq!(
        route(
            "POST",
            "/api/game/input",
            r#"{"pointer_x":0.6,"launch":true}"#,
            &state
        )
        .0,
        200
    );
    assert_eq!(route("POST", "/api/game/input", "not json", &state).0, 400);
    assert_eq!(
        commands(
            "POST",
            "/api/game/input",
            r#"{"steer":2.5,"pointer_x":0.4,"launch":true,"restart":false}"#
        ),
        vec![RemoteCommand::GameInput {
            steer: Some(1.0),
            pointer_x: Some(0.4),
            launch: true,
            restart: false,
            steer_y: None,
            pointer_y: None,
            seat_id: None,
            seq: None,
            heartbeat: false,
            is_full: true,
        }]
    );
    assert_eq!(
        commands(
            "POST",
            "/api/game/input",
            r#"{"steer_y":-7,"pointer_y":0.3}"#
        ),
        vec![RemoteCommand::GameInput {
            steer: None,
            pointer_x: None,
            launch: false,
            restart: false,
            steer_y: Some(-1.0),
            pointer_y: Some(0.3),
            seat_id: None,
            seq: None,
            heartbeat: false,
            is_full: true,
        }]
    );
}

#[test]
fn room_light_sensor_endpoint_validates_and_parses() {
    let state = RemoteState::default();
    assert_eq!(route("POST", "/api/light", r#"{"lux":600}"#, &state).0, 200);
    assert_eq!(route("POST", "/api/light", r#"{"lux":-5}"#, &state).0, 400);
    assert_eq!(
        route("POST", "/api/light", r#"{"lux":"bright"}"#, &state).0,
        400
    );
    assert_eq!(
        commands("POST", "/api/light", r#"{"lux":600}"#),
        vec![RemoteCommand::RoomLightLux(600.0)]
    );
}

#[test]
fn an_edge_of_the_room_is_switched_by_its_id() {
    assert_eq!(
        commands(
            "POST",
            "/api/room/edge",
            r#"{"projector":"left","id":"ledge-1","on":true}"#
        ),
        vec![RemoteCommand::RoomEdge {
            projector: "left".into(),
            id: "ledge-1".into(),
            on: true,
        }]
    );
    assert!(commands("POST", "/api/room/edge", r#"{"id":"ledge-1"}"#).is_empty());
}

#[test]
fn ambient_style_pack_endpoint_validates_and_parses() {
    use lumap_core::style_pack::StylePack;
    let state = RemoteState::default();
    assert_eq!(
        route(
            "POST",
            "/api/ambient/style_pack",
            r#"{"pack":"neon"}"#,
            &state
        )
        .0,
        200
    );
    assert_eq!(
        route(
            "POST",
            "/api/ambient/style_pack",
            r#"{"pack":null}"#,
            &state
        )
        .0,
        200
    );
    assert_eq!(
        route(
            "POST",
            "/api/ambient/style_pack",
            r#"{"pack":"unknown"}"#,
            &state
        )
        .0,
        400
    );
    assert_eq!(
        commands("POST", "/api/ambient/style_pack", r#"{"pack":"retro_lcd"}"#),
        vec![RemoteCommand::AmbientStylePack(Some(StylePack::RetroLcd))]
    );
    assert_eq!(
        commands("POST", "/api/ambient/style_pack", r#"{"pack":null}"#),
        vec![RemoteCommand::AmbientStylePack(None)]
    );
}

#[test]
fn phone_remote_page_exposes_lamp_color_effects_and_blackout_note() {
    let (_, mime, page) = route("GET", "/", "", &RemoteState::default());
    assert_eq!(mime, "text/html; charset=utf-8");
    for id in [
        "lamp-card",
        "lamp-modes",
        "lamp-effects",
        "lamp-brightness",
        "lamp-color",
        "lamp-color-hex",
        "lamp-blackout-note",
    ] {
        assert!(page.contains(id), "missing remote lamp element #{id}");
    }
    for effect in ["solid", "breathe", "candle", "pulse"] {
        assert!(
            page.contains(&format!("data-effect-wire=\"{effect}\"")),
            "missing effect chip {effect}"
        );
    }
    // The page's scripts set the effect, the colour as one value, and blackout by a hold.
    let scripts = format!("{PAGE_JS}\n{PAGE_COMPANION_JS}");
    for wired in [
        "/lightbar/effect",
        "/lightbar/rgb",
        "/show/blackout",
        "Hold to Blackout",
    ] {
        assert!(
            scripts.contains(wired),
            "remote scripts never mention {wired}"
        );
    }
    assert!(page.contains("Hold to Blackout"));
    for tab in ["show", "room", "companion", "game", "ask"] {
        assert!(
            page.contains(&format!("data-tab=\"{tab}\"")),
            "missing the {tab} tab"
        );
        assert!(
            page.contains(&format!("data-for=\"{tab}\"")),
            "the thumb bar has nothing for the {tab} tab"
        );
    }
}

/// A show with a Status tiles widget `home`, a Habit grid `move` and a Message board `note`, as
/// the app publishes it.
fn widget_show() -> RemoteState {
    let mut state = RemoteState {
        today: "2026-12-14".into(),
        ..RemoteState::default()
    };
    for (k, v) in [
        ("/source/home/tile/0", "Front door: Locked"),
        ("/source/home/tile/1", ""),
        ("/source/move/checkin", ""),
        ("/source/note/text", "Hello"),
    ] {
        state.params.insert(k.into(), ParamValue::Text(v.into()));
    }
    state
}

fn one_patch(parsed: &ParsedWebRequest) -> (String, ParamValue) {
    assert_eq!(parsed.status, 200, "{}", parsed.body);
    match parsed.commands.as_slice() {
        [RemoteCommand::Param(p)] => (p.address.to_string(), p.value.clone()),
        other => panic!("one parameter, not {other:?}"),
    }
}

#[test]
fn a_tile_post_sets_one_badge_of_the_first_or_named_widget() {
    let state = widget_show();
    let post = |body: &str| parse_request("POST", "/api/widget/tile", body, &state);
    let (address, value) = one_patch(&post(r#"{"tile":0,"text":"Front door: Open"}"#));
    assert_eq!(address, "/source/home/tile/0");
    assert_eq!(value, ParamValue::Text("Front door: Open".into()));
    let (address, value) = one_patch(&post(
        r#"{"source":"porch","tile":3,"label":"Mail","value":"In"}"#,
    ));
    assert_eq!(address, "/source/porch/tile/3");
    assert_eq!(value, ParamValue::Text("Mail: In".into()));
    let (_, value) = one_patch(&post(r#"{"tile":1,"value":"Online"}"#));
    assert_eq!(value, ParamValue::Text("Online".into()));
    for bad in [
        r#"{"tile":6,"text":"x"}"#,
        r#"{"tile":0}"#,
        r#"{"tile":0,"text":"a","value":"b"}"#,
        r#"{"tile":0,"text":"two\nlines"}"#,
        r#"{"tile":0,"text":"x","colour":"red"}"#,
        r#"{"source":"bad id","tile":0,"text":"x"}"#,
        "nonsense",
    ] {
        let parsed = post(bad);
        assert_eq!(parsed.status, 400, "{bad}");
        assert!(parsed.commands.is_empty());
    }
    // No Status tiles widget in the show: nothing to set.
    let empty = parse_request(
        "POST",
        "/api/widget/tile",
        r#"{"tile":0,"text":"x"}"#,
        &RemoteState::default(),
    );
    assert_eq!(empty.status, 400);
    assert!(empty.body.contains("no widget"));
}

#[test]
fn a_habit_post_checks_in_today_or_a_given_day_and_can_take_it_back() {
    let state = widget_show();
    let post = |body: &str| parse_request("POST", "/api/widget/habit", body, &state);
    let (address, value) = one_patch(&post(""));
    assert_eq!(address, "/source/move/checkin");
    assert_eq!(
        value,
        ParamValue::Text("2026-12-14".into()),
        "today, where the show is"
    );
    let (_, value) = one_patch(&post(r#"{"date":"2026-12-10","undo":true}"#));
    assert_eq!(value, ParamValue::Text("-2026-12-10".into()));
    let (address, _) = one_patch(&post(r#"{"source":"read"}"#));
    assert_eq!(address, "/source/read/checkin");
    assert_eq!(post(r#"{"date":"2026-02-30"}"#).status, 400);
    assert_eq!(post(r#"{"when":"now"}"#).status, 400);
    let mut unsure = widget_show();
    unsure.today.clear();
    let parsed = parse_request("POST", "/api/widget/habit", "{}", &unsure);
    assert_eq!(parsed.status, 400);
    assert!(parsed.body.contains("date"));
    // The room link may not change sources; the full link may.
    let room = parse_request_as(RemoteRole::Room, "POST", "/api/widget/habit", "{}", &state);
    assert_eq!(room.status, 403);
    let show = parse_request_as(RemoteRole::Show, "POST", "/api/widget/habit", "{}", &state);
    assert_eq!(show.status, 200);
}

#[test]
fn a_message_post_rewrites_the_first_or_named_board() {
    let state = widget_show();
    let post = |body: &str| parse_request("POST", "/api/widget/message", body, &state);
    let (address, value) = one_patch(&post(r#"{"text":"Back at six\nKeys on the hook "}"#));
    assert_eq!(address, "/source/note/text");
    assert_eq!(
        value,
        ParamValue::Text("Back at six\nKeys on the hook".into()),
        "line breaks kept, the ends trimmed"
    );
    let (address, value) = one_patch(&post(r#"{"source":"hall","text":""}"#));
    assert_eq!(address, "/source/hall/text");
    assert_eq!(value, ParamValue::Text(String::new()), "empty clears it");
    let long = format!(r#"{{"text":"{}"}}"#, "a".repeat(401));
    for bad in [
        "{}",
        r#"{"text":7}"#,
        r#"{"text":"x","colour":"red"}"#,
        r#"{"source":"bad id","text":"x"}"#,
        long.as_str(),
        "nonsense",
    ] {
        let parsed = post(bad);
        assert_eq!(parsed.status, 400, "{bad}");
        assert!(parsed.commands.is_empty());
    }
    let full = format!(r#"{{"text":"{}"}}"#, "a".repeat(400));
    assert_eq!(post(&full).status, 200, "400 characters fit");
    // No Message board in the show: nothing to set.
    let empty = parse_request(
        "POST",
        "/api/widget/message",
        r#"{"text":"x"}"#,
        &RemoteState::default(),
    );
    assert_eq!(empty.status, 400);
    assert!(empty.body.contains("no widget"));
    // Same rules as any source parameter: not the room link; the show and full links may.
    let body = r#"{"text":"x"}"#;
    let room = parse_request_as(
        RemoteRole::Room,
        "POST",
        "/api/widget/message",
        body,
        &state,
    );
    assert_eq!(room.status, 403);
    let show = parse_request_as(
        RemoteRole::Show,
        "POST",
        "/api/widget/message",
        body,
        &state,
    );
    assert_eq!(show.status, 200);
}

#[test]
fn second_screen_clear_and_seat_scoped_wire_enforce_role_and_seat() {
    use super::second_screen::{PrivateCard, PrivateHand};
    use super::wire::wire_state_for_seat;

    let mut state = RemoteState {
        game: Some(RemoteGame::default()),
        player_hands: vec![
            PrivateHand {
                seat: 1,
                game: "Spy".into(),
                prompt: "Secret 1".into(),
                cards: vec![PrivateCard {
                    id: "c1".into(),
                    label: "Card A".into(),
                    detail: String::new(),
                    selected: false,
                }],
                hidden_role: None,
                revision: 1,
            },
            PrivateHand {
                seat: 2,
                game: "Spy".into(),
                prompt: "Secret 2".into(),
                cards: vec![],
                hidden_role: None,
                revision: 1,
            },
        ],
        ..RemoteState::default()
    };

    let full_clear = parse_request_as(
        RemoteRole::Full,
        "POST",
        "/api/second-screen/clear",
        "{}",
        &state,
    );
    assert_eq!(full_clear.status, 200);
    assert_eq!(full_clear.commands, vec![RemoteCommand::ClearPrivateInbox]);

    let guest_clear = parse_request_as(
        RemoteRole::Guest,
        "POST",
        "/api/second-screen/clear",
        "{}",
        &state,
    );
    assert_eq!(guest_clear.status, 403);
    assert!(guest_clear.commands.is_empty());

    let wired_seat1 = wire_state_for_seat(&state, RemoteRole::Game, Some(1));
    assert_eq!(wired_seat1["game"]["self_seat"], 1);
    assert_eq!(wired_seat1["game"]["private_hand"]["prompt"], "Secret 1");

    let wired_seat2 = wire_state_for_seat(&state, RemoteRole::Guest, Some(2));
    assert_eq!(wired_seat2["game"]["self_seat"], 2);
    assert_eq!(wired_seat2["game"]["private_hand"]["prompt"], "Secret 2");

    state.player_hands.retain(|h| h.seat != 2);
    let missing_hand = wire_state_for_seat(&state, RemoteRole::Guest, Some(2));
    assert_eq!(missing_hand["game"]["self_seat"], 2);
    assert!(missing_hand["game"]["private_hand"].is_null());
}

#[test]
fn put_it_back_is_asked_by_a_show_link_and_never_by_a_guest() {
    let state = RemoteState::default();
    assert_eq!(route("POST", "/api/put-back", "{}", &state).0, 200);
    assert_eq!(
        commands("POST", "/api/put-back", "{}"),
        vec![RemoteCommand::PutBack]
    );
    for (role, may) in [
        (RemoteRole::Full, true),
        (RemoteRole::Show, true),
        (RemoteRole::Room, false),
        (RemoteRole::Guest, false),
        (RemoteRole::Game, false),
    ] {
        assert_eq!(role.permits(&RemoteCommand::PutBack), may, "{role:?}");
        let status = parse_request_as(role, "POST", "/api/put-back", "{}", &state).status;
        assert_eq!(status == 200, may, "{role:?}: {status}");
    }
}
