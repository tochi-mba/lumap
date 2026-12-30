use super::*;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::time::Instant;

#[test]
fn lan_url_validation_allows_lan_and_blocks_public_and_metadata() {
    // Permitted local & LAN addresses
    for ok_url in [
        "http://127.0.0.1:8123",
        "http://[::1]:8123",
        "http://localhost:8123",
        "http://homeassistant.local:8123",
        "http://homeassistant:8123",
        "http://10.0.0.42:8123",
        "http://172.16.4.10:8123",
        "http://172.31.255.254:80",
        "http://192.168.1.50:8123",
        "http://[fd12:3456::1]:8123",
        "http://[fe80::1]:8123",
        "http://169.254.10.20:8080",
        "https://homeassistant.local:8123/api",
    ] {
        assert!(
            is_lan_url(ok_url, false),
            "expected LAN URL allowed: {ok_url}"
        );
    }

    // Rejected public & non-LAN addresses when allow_non_lan == false
    for non_lan in [
        "http://8.8.8.8/hook",
        "https://example.com/webhook",
        "http://172.32.0.1:8123",
        "http://11.0.0.1:8123",
        "http://0.0.0.0:8123",
        "http://2130706433:8123",
        "http://0x7f000001:8123",
        "ftp://127.0.0.1/file",
        "http://user:pass@127.0.0.1:8123",
        "",
    ] {
        assert!(
            !is_lan_url(non_lan, false),
            "expected rejected when !allow_non_lan: {non_lan}"
        );
    }

    // Public hosts allowed when explicitly opted in
    assert!(is_lan_url("https://example.com/webhook", true));
    assert!(is_lan_url("http://8.8.8.8:8080/hook", true));

    // Cloud metadata ALWAYS rejected even when allow_non_lan == true
    for meta in [
        "http://169.254.169.254/latest/meta-data/",
        "https://169.254.169.254/metadata/v1",
        "http://[::ffff:169.254.169.254]/latest/meta-data/",
        "http://[fd00:ec2::254]/latest/meta-data/",
        "http://metadata.google.internal/computeMetadata/v1/",
        "http://sub.metadata.google.internal./",
    ] {
        assert!(
            !is_lan_url(meta, false),
            "metadata must fail (lan-only): {meta}"
        );
        assert!(
            !is_lan_url(meta, true),
            "metadata must fail (allow_non_lan): {meta}"
        );
    }
}

#[test]
fn builds_home_assistant_rest_call_and_redacts_token_in_debug() {
    let target = SmartHomeTarget {
        id: "ha".into(),
        name: "Living Room HA".into(),
        url: "http://127.0.0.1:8123/".into(),
        bearer_token: "ha-secret-jwt-token".into(),
        is_home_assistant: true,
    };
    let req = build_request(
        &target,
        "light.turn_off",
        r#"{"entity_id":"light.ceiling"}"#,
        false,
    )
    .unwrap();
    assert_eq!(req.host_port, "127.0.0.1:8123");
    assert_eq!(req.path, "/api/services/light/turn_off");
    assert_eq!(req.body, r#"{"entity_id":"light.ceiling"}"#);
    let headers = req.headers();
    assert!(headers
        .iter()
        .any(|(k, v)| k == "Authorization" && v == "Bearer ha-secret-jwt-token"));
    let dbg = format!("{req:?}");
    assert!(!dbg.contains("ha-secret-jwt-token"));
    assert!(dbg.contains(REDACTED));
}

#[test]
fn sends_real_home_assistant_request_and_tests_connection() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = std::thread::spawn(move || {
        let mut captured = Vec::new();
        for _ in 0..2 {
            let (mut sock, _) = listener.accept().unwrap();
            let mut raw = Vec::new();
            let mut chunk = [0u8; 512];
            let header_end = loop {
                let n = sock.read(&mut chunk).unwrap();
                assert!(n > 0, "unexpected EOF before headers");
                raw.extend_from_slice(&chunk[..n]);
                if let Some(pos) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
                    break pos + 4;
                }
            };
            let head_str = String::from_utf8_lossy(&raw[..header_end]).into_owned();
            let content_len: usize = head_str
                .lines()
                .find_map(|line| {
                    let (k, v) = line.split_once(':')?;
                    k.trim()
                        .eq_ignore_ascii_case("content-length")
                        .then(|| v.trim().parse().ok())
                        .flatten()
                })
                .unwrap_or(0);
            while raw.len() < header_end + content_len {
                let n = sock.read(&mut chunk).unwrap();
                assert!(n > 0, "unexpected EOF reading body");
                raw.extend_from_slice(&chunk[..n]);
            }
            captured.push(String::from_utf8_lossy(&raw).into_owned());
            let resp = "HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n{}";
            sock.write_all(resp.as_bytes()).unwrap();
        }
        captured
    });

    let target = SmartHomeTarget {
        id: "ha".into(),
        name: "Home Assistant".into(),
        url: format!("http://127.0.0.1:{port}"),
        bearer_token: "tok-123".into(),
        is_home_assistant: true,
    };
    let conn_msg = test_connection(&target, false).unwrap();
    assert_eq!(conn_msg, "Connected to Home Assistant");
    send_target(&target, "scene.turn_on", r#"{"entity_id":"scene.movie"}"#).unwrap();

    let captured = server.join().unwrap();
    assert!(captured[0].starts_with("GET /api/ HTTP/1.1\r\n"));
    assert!(captured[0].contains("Authorization: Bearer tok-123\r\n"));
    assert!(captured[1].starts_with("POST /api/services/scene/turn_on HTTP/1.1\r\n"));
    assert!(captured[1].contains("Authorization: Bearer tok-123\r\n"));
    assert!(captured[1].ends_with(r#"{"entity_id":"scene.movie"}"#));
}

#[test]
fn a_redirect_is_never_followed() {
    let elsewhere = TcpListener::bind("127.0.0.1:0").unwrap();
    elsewhere.set_nonblocking(true).unwrap();
    let to = elsewhere.local_addr().unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = std::thread::spawn(move || {
        let (mut sock, _) = listener.accept().unwrap();
        let mut raw = Vec::new();
        let mut chunk = [0u8; 512];
        while !raw.ends_with(b"\r\n\r\n{}") {
            let n = sock.read(&mut chunk).unwrap();
            assert!(n > 0, "unexpected EOF");
            raw.extend_from_slice(&chunk[..n]);
        }
        let resp = format!(
            "HTTP/1.1 307 Temporary Redirect\r\nLocation: http://{to}/\r\nContent-Length: 0\r\n\r\n"
        );
        sock.write_all(resp.as_bytes()).unwrap();
    });
    let target = SmartHomeTarget {
        id: "moved".into(),
        url: format!("http://127.0.0.1:{port}/hook"),
        bearer_token: "tok-123".into(),
        ..SmartHomeTarget::default()
    };
    let err = send_target(&target, "", "{}").unwrap_err();
    server.join().unwrap();
    assert!(err.contains("does not follow"), "{err}");
    assert_eq!(
        elsewhere.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock,
        "nobody called where it pointed"
    );
}

#[test]
fn stalled_server_times_out_within_bounded_duration_and_worker_never_blocks() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let _accept_and_stall = std::thread::spawn(move || {
        if let Ok((sock, _)) = listener.accept() {
            std::thread::sleep(Duration::from_secs(3));
            drop(sock);
        }
    });

    let target = SmartHomeTarget {
        id: "stalled".into(),
        name: "Stalled Hub".into(),
        url: format!("http://127.0.0.1:{port}"),
        bearer_token: "secret-abc".into(),
        is_home_assistant: false,
    };

    let start = Instant::now();
    let err =
        send_target_with_policy(&target, "", "{}", false, Duration::from_millis(180)).unwrap_err();
    let elapsed = start.elapsed();
    assert!(
        elapsed < Duration::from_secs(1),
        "stalled too long: {elapsed:?}"
    );
    assert!(!err.contains("secret-abc"), "error leaked token: {err}");

    // Dispatcher enqueue is immediate (non-blocking) even when the server stalls.
    let dispatcher = WebhookDispatcher::with_timeout(Duration::from_millis(150));
    let enqueue_start = Instant::now();
    dispatcher
        .enqueue(target, String::new(), "{}".into(), false)
        .unwrap();
    assert!(
        enqueue_start.elapsed() < Duration::from_millis(20),
        "enqueue must not block frame loop"
    );
}

#[test]
fn refuses_bearer_token_over_cleartext_http_to_non_lan_ip() {
    let target = SmartHomeTarget {
        id: "ext".into(),
        url: "http://8.8.8.8:8080/hook".into(),
        bearer_token: "super-secret".into(),
        ..SmartHomeTarget::default()
    };
    let err = build_request(&target, "", "{}", true).unwrap_err();
    assert!(err.contains("plain http://"), "{err}");
    assert!(!err.contains("super-secret"));
}
