use super::*;

#[test]
fn redact_url_masks_passwords_without_breaking_paths_or_cgi_queries() {
    assert_eq!(
        redact_url("rtsp://admin:hunter2@192.168.1.50:554/stream1"),
        "rtsp://admin:***@192.168.1.50:554/stream1"
    );
    assert_eq!(
        redact_url("rtsp://:secret@192.168.1.50:554/"),
        "rtsp://:***@192.168.1.50:554/"
    );
    assert_eq!(
        redact_url("http://192.168.1.50/user@room/shot.jpg"),
        "http://192.168.1.50/user@room/shot.jpg"
    );
    assert_eq!(
        redact_url("http://192.168.1.254/?custom=1&cmd=3001&par=1"),
        "http://192.168.1.254/?custom=1&cmd=3001&par=1"
    );
    assert_eq!(
        redact_url("http://192.168.1.50/live?user=admin&password=secret"),
        "http://192.168.1.50/live?user=admin&password=***"
    );
    // Xiongmai path-embedded credentials and other maker query names.
    assert_eq!(
        redact_url("rtsp://192.168.1.50:554/user=admin&password=secret&channel=1&stream=0.sdp"),
        "rtsp://192.168.1.50:554/user=admin&password=***&channel=1&stream=0.sdp"
    );
    assert_eq!(
        strip_url_credentials("http://192.168.1.50/cgi?loginuse=admin&loginpas=topsecret"),
        "http://192.168.1.50/cgi?loginuse=admin&loginpas=***"
    );
    assert_eq!(
        strip_url_credentials("http://192.168.1.50/stream;passcode=9876"),
        "http://192.168.1.50/stream;passcode=***"
    );
    let extracted =
        extract_url_credentials("rtsp://192.168.1.50:554/user=admin&password=p%201&channel=1")
            .unwrap();
    assert_eq!(extracted.username, "admin");
    assert_eq!(extracted.password, "p 1");
    assert_eq!(
        inject_url_credentials(
            "rtsp://192.168.1.50:554/user=admin&password=***&channel=1",
            "admin",
            "p 1"
        ),
        "rtsp://192.168.1.50:554/user=admin&password=p%201&channel=1"
    );
    assert!(looks_like_login_in_url(
        "http://192.168.1.50/feed?custom_auth_val=mysecret"
    ));
    assert!(!looks_like_login_in_url(
        "http://192.168.1.50/live?password=secret"
    ));
}

#[test]
fn night_vision_mode_defaults_to_auto_and_roundtrips_toml() {
    #[derive(Serialize, Deserialize, PartialEq, Debug)]
    struct Wrap {
        #[serde(default, skip_serializing_if = "NightVisionMode::is_auto")]
        night_vision: NightVisionMode,
    }
    assert_eq!(
        toml::from_str::<Wrap>("").unwrap().night_vision,
        NightVisionMode::Auto
    );
    assert!(toml::to_string(&Wrap {
        night_vision: NightVisionMode::Auto
    })
    .unwrap()
    .is_empty());
    for mode in NightVisionMode::ALL {
        if !mode.is_auto() {
            let s = toml::to_string(&Wrap { night_vision: mode }).unwrap();
            assert_eq!(toml::from_str::<Wrap>(&s).unwrap().night_vision, mode);
        }
        assert!(!mode.label().is_empty());
    }
}
