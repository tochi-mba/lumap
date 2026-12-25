#![allow(clippy::unwrap_used)]

use super::*;

fn state() -> RemoteState {
    let mut phones = BTreeMap::new();
    phones.insert(
        Some("phone-a".to_string()),
        WindowPhone {
            may_open: true,
            may_work: vec!["screen".into()],
            said: Some((4, Err("That window was closed.".into()))),
        },
    );
    RemoteState {
        window: WindowState {
            asking: Some(Some("phone-b".into())),
            screens: vec![WindowScreen {
                id: "screen".into(),
                name: "youtube.com".into(),
                surfaces: vec!["wall".into()],
                page: true,
                buttons: vec![WindowButton::Play, WindowButton::Mute],
                ..WindowScreen::default()
            }],
            phones,
            paired: ["phone-a".to_string(), "phone-b".to_string()].into(),
            ..WindowState::default()
        },
        ..RemoteState::default()
    }
}

fn post(path: &str, body: &str) -> ParsedWebRequest {
    RemoteRole::Full.parse_request_from(Some("phone-a"), "POST", path, body, &state())
}

fn sent(path: &str, body: &str) -> WindowRequest {
    let got = post(path, body);
    assert_eq!(got.status, 200, "{path} {body}: {}", got.body);
    match got.commands.as_slice() {
        [RemoteCommand::Window(req)] => req.clone(),
        other => panic!("{path} sent {other:?}"),
    }
}

#[test]
fn each_route_sends_its_command_with_the_phone_that_asked() {
    let open = sent(
        "/api/page/open",
        r#"{"url":"https://youtu.be/dQw4w9WgXcQ","surface":"wall"}"#,
    );
    assert_eq!(open.who.as_deref(), Some("phone-a"));
    let WindowCommand::Open { page, surface } = open.command else {
        panic!("not an open");
    };
    assert_eq!(page.href(), "https://www.youtube.com/watch?v=dQw4w9WgXcQ");
    assert_eq!(surface, "wall");

    let act = |path, body| match sent(path, body).command {
        WindowCommand::Act { screen, act } if screen == "screen" => act,
        other => panic!("{other:?}"),
    };
    assert_eq!(
        act("/api/window/tap", r#"{"screen":"screen","x":0.25,"y":1}"#),
        WindowAct::Tap {
            x: 0.25,
            y: 1.0,
            right: false,
            double: false
        }
    );
    assert_eq!(
        act(
            "/api/window/scroll",
            r#"{"screen":"screen","x":0.5,"y":0.5,"dy":-900}"#
        ),
        WindowAct::Scroll {
            x: 0.5,
            y: 0.5,
            dx: 0,
            dy: -20
        }
    );
    let typed = act(
        "/api/window/type",
        r#"{"screen":"screen","text":"cat\u0007s"}"#,
    );
    assert_eq!(typed, WindowAct::Type(Typed("cats".into())));
    assert!(!format!("{typed:?}").contains("cats"), "typed text shows");
    assert_eq!(
        act("/api/window/type", r#"{"screen":"screen","key":"enter"}"#),
        WindowAct::Key(CouchKeyName::Enter)
    );
    assert_eq!(
        act(
            "/api/window/button",
            r#"{"screen":"screen","button":"play"}"#
        ),
        WindowAct::Button(WindowButton::Play)
    );
    let named = r#"{"screen":"screen"}"#;
    assert!(matches!(
        sent("/api/window/ask", named).command,
        WindowCommand::Ask { .. }
    ));
    assert!(matches!(
        sent("/api/page/close", named).command,
        WindowCommand::Close { .. }
    ));
}

#[test]
fn what_cannot_be_used_is_refused_in_a_sentence_and_sends_nothing() {
    let long = format!(r#"{{"screen":"screen","text":"{}"}}"#, "a".repeat(600));
    for (path, body) in [
        (
            "/api/page/open",
            r#"{"url":"file:///C:/x","surface":"wall"}"#,
        ),
        (
            "/api/page/open",
            r#"{"url":"http://192.168.1.1/","surface":"wall"}"#,
        ),
        ("/api/page/open", "secret words"),
        ("/api/window/tap", r#"{"screen":"screen","x":1.5,"y":0}"#),
        (
            "/api/window/tap",
            r#"{"screen":"screen","x":0,"y":0,"button":"x"}"#,
        ),
        ("/api/window/type", r#"{"screen":"screen"}"#),
        ("/api/window/type", r#"{"screen":"screen","text":""}"#),
        ("/api/window/type", r#"{"screen":"screen","key":"f4"}"#),
        ("/api/window/type", long.as_str()),
        (
            "/api/window/button",
            r#"{"screen":"screen","button":"record"}"#,
        ),
    ] {
        let got = post(path, body);
        assert_eq!(got.status, 400, "{path} {body}");
        assert!(got.commands.is_empty());
        let v: serde_json::Value = serde_json::from_str(&got.body).unwrap();
        assert!(v["error"].as_str().unwrap().ends_with('.'), "{}", got.body);
        assert!(!got.body.contains("secret"));
    }
    assert_eq!(post("/api/window/nothing", "{}").status, 404);
}

#[test]
fn only_a_full_link_reaches_any_of_it() {
    let open = r#"{"url":"https://example.com/","surface":"wall"}"#;
    for role in [
        RemoteRole::Show,
        RemoteRole::Room,
        RemoteRole::Guest,
        RemoteRole::Game,
    ] {
        for (method, path, body) in [
            ("GET", "/api/window", ""),
            ("GET", "/api/window/picture?screen=screen", ""),
            ("POST", "/api/page/open", open),
            (
                "POST",
                "/api/window/tap",
                r#"{"screen":"screen","x":0,"y":0}"#,
            ),
        ] {
            let got = role.parse_request_from(Some("phone-a"), method, path, body, &state());
            assert_eq!(got.status, 403, "{role:?} {path}");
            assert!(got.commands.is_empty());
        }
        let command = RemoteCommand::Window(WindowRequest {
            who: None,
            command: WindowCommand::Look {
                screen: "screen".into(),
            },
        });
        assert!(!role.permits(&command));
        assert!(state().window.wire(role).is_null());
    }
}

#[test]
fn each_phone_is_told_only_what_it_may_do_itself() {
    let get = |who, path: &str| {
        let got = RemoteRole::Full.parse_request_from(who, "GET", path, "", &state());
        let v: serde_json::Value = serde_json::from_str(&got.body).unwrap();
        (v, got.commands)
    };
    let (a, _) = get(Some("phone-a"), "/api/window");
    assert_eq!(a["may_open"], true);
    assert_eq!(a["asking"], "another");
    assert_eq!(a["screens"][0]["may_work"], true);
    assert_eq!(a["screens"][0]["buttons"][0], "play");
    assert_eq!(a["said"]["text"], "That window was closed.");
    let (b, _) = get(Some("phone-b"), "/api/window");
    assert_eq!(b["asking"], "you");
    assert_eq!(b["screens"][0]["may_work"], false);
    assert!(b.get("said").is_none());
    let (nobody, _) = get(None, "/api/window");
    assert_eq!(nobody["may_open"], false);
    assert_eq!(nobody["pair_first"], ERR_PAIR_FIRST);
    assert!(a["pair_first"].is_null() && b["pair_first"].is_null());

    // A window is seen only with the yes for it, and nobody else has a picture made.
    for (who, why) in [(None, ERR_PAIR_FIRST), (Some("phone-b"), HIDDEN_NO_YES)] {
        let (hidden, commands) = get(who, "/api/window/picture?screen=screen");
        assert_eq!(hidden["hidden"], why);
        assert!(commands.is_empty());
    }
    // Looking says so to the computer, which only then makes pictures.
    let (picture, commands) = get(Some("phone-a"), "/api/window/picture?screen=screen");
    assert_eq!(picture["wait"], true);
    assert!(matches!(
        commands.as_slice(),
        [RemoteCommand::Window(WindowRequest {
            command: WindowCommand::Look { .. },
            ..
        })]
    ));
    let (gone, commands) = get(None, "/api/window/picture?screen=other");
    assert!(gone["error"].is_string() && commands.is_empty());
}
