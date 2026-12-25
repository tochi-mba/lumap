//! A camera password never reaches a second host through a URL two readers could read
//! differently: the wake-up and the stream readers both refuse such a URL before connecting.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::super::netcam_wakeup::maybe_wakeup;
use super::*;
use std::io::{ErrorKind, Read};
use std::net::TcpListener;

/// A loopback listener that never answers, standing in for a host that must get nothing.
fn quiet_listener() -> (TcpListener, u16) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let port = listener.local_addr().unwrap().port();
    (listener, port)
}

/// Every request the listener has been sent so far (connections wait in its backlog).
fn requests_to(listener: &TcpListener) -> Vec<String> {
    let mut out = Vec::new();
    loop {
        match listener.accept() {
            Ok((mut sock, _)) => {
                sock.set_nonblocking(false).unwrap();
                sock.set_read_timeout(Some(Duration::from_millis(300)))
                    .unwrap();
                let mut buf = Vec::new();
                let mut chunk = [0u8; 2048];
                while let Ok(n) = sock.read(&mut chunk) {
                    if n == 0 {
                        break;
                    }
                    buf.extend_from_slice(&chunk[..n]);
                }
                out.push(String::from_utf8_lossy(&buf).into_owned());
            }
            Err(e) if e.kind() == ErrorKind::WouldBlock => return out,
            Err(e) => panic!("accept failed: {e}"),
        }
    }
}

fn evil_forms(cam: u16, evil: u16) -> Vec<String> {
    vec![
        format!("http://127.0.0.1:{cam}#@127.0.0.1:{evil}/x"),
        format!("http://127.0.0.1:{cam}\\@127.0.0.1:{evil}/x"),
        format!("http://a@b@127.0.0.1:{evil}/x"),
        format!("http://127.0.0.1:{cam}\t@127.0.0.1:{evil}/x"),
        format!("http://127.0.0.1:{cam}\n@127.0.0.1:{evil}/x"),
    ]
}

fn assert_nothing_reached(listener: &TcpListener, form: &str) {
    let got = requests_to(listener);
    for req in &got {
        assert!(
            !req.to_ascii_lowercase().contains("authorization"),
            "{form:?} sent an Authorization header to the second host: {req:?}"
        );
        assert!(
            !req.contains(&basic_auth_b64()),
            "{form:?} sent the password"
        );
    }
    assert!(
        got.is_empty(),
        "{form:?} reached the second host at all: {got:?}"
    );
}

fn basic_auth_b64() -> String {
    super::super::netcam_wakeup::base64_encode(b"admin:hunter2-camera")
}

#[test]
fn a_wakeup_url_two_readers_could_disagree_about_never_reaches_the_second_host() {
    let (cam, cam_port) = quiet_listener();
    let (evil, evil_port) = quiet_listener();
    let stream = format!("http://127.0.0.1:{cam_port}/video");
    for form in evil_forms(cam_port, evil_port) {
        let outcome = maybe_wakeup(
            Some(&form),
            &stream,
            WifiCamProtocol::HttpMjpeg,
            None,
            Some(("admin", "hunter2-camera")),
        );
        assert!(outcome.is_none(), "{form:?} was sent");
        assert_nothing_reached(&evil, &form);
        assert_nothing_reached(&cam, &form);
    }
}

#[test]
fn a_stream_url_two_readers_could_disagree_about_is_refused_before_connecting() {
    let (evil, evil_port) = quiet_listener();
    let (cam, cam_port) = quiet_listener();
    let backend = NetCamBackend::new(NetCamConfig {
        connect_timeout: Duration::from_millis(300),
        start_timeout: Duration::from_millis(300),
        ..NetCamConfig::default()
    });
    for form in evil_forms(cam_port, evil_port) {
        set_stream_credentials(
            &form,
            CameraCredentials {
                username: "admin".into(),
                password: "hunter2-camera".into(),
            },
        );
        let opened = backend.open(&form, &CaptureSettings::default());
        clear_stream_credentials(&form);
        assert!(opened.is_err(), "{form:?} opened");
        assert_nothing_reached(&evil, &form);
        assert_nothing_reached(&cam, &form);
    }
}

#[test]
fn a_wakeup_on_the_camera_itself_still_carries_the_password() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = std::thread::spawn(move || {
        let (mut sock, _) = listener.accept().unwrap();
        sock.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        let mut req = [0u8; 2048];
        let n = sock.read(&mut req).unwrap_or(0);
        let _ = std::io::Write::write_all(
            &mut sock,
            b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
        );
        String::from_utf8_lossy(&req[..n]).into_owned()
    });
    let url = format!("http://127.0.0.1:{port}/app/getmediainfo");
    let stream = format!("http://127.0.0.1:{port}/video");
    let outcome = maybe_wakeup(
        Some(&url),
        &stream,
        WifiCamProtocol::HttpMjpeg,
        None,
        Some(("admin", "hunter2-camera")),
    );
    assert_eq!(outcome.and_then(|o| o.status), Some(200));
    let req = server.join().unwrap();
    assert!(req.contains(&basic_auth_b64()), "{req:?}");
    assert!(
        req.starts_with("GET /app/getmediainfo HTTP/1.1\r\n"),
        "{req:?}"
    );
}

#[test]
fn query_and_path_password_slots_are_restored_when_opening_the_camera() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = std::thread::spawn(move || {
        let (mut sock, _) = listener.accept().unwrap();
        sock.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        let mut req = [0u8; 2048];
        let n = sock.read(&mut req).unwrap_or(0);
        let _ = std::io::Write::write_all(
            &mut sock,
            b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
        );
        String::from_utf8_lossy(&req[..n]).into_owned()
    });
    let raw = format!("http://127.0.0.1:{port}/video?user=admin&password=secret-query");
    let scrubbed = strip_url_credentials(&raw);
    assert!(!scrubbed.contains("secret-query"));
    let parsed = parse_http_url(&scrubbed).unwrap();
    let creds = CameraCredentials {
        username: "admin".into(),
        password: "secret-query".into(),
    };
    let mut sock = TcpStream::connect(format!("127.0.0.1:{port}")).unwrap();
    http_transport::send_http_get(&mut sock, &parsed, Some(&creds), "*/*", false).unwrap();
    let req = server.join().unwrap();
    assert!(req.contains("password=secret-query"), "{req:?}");
    assert!(
        !req.contains("Authorization: Basic"),
        "do not double-send Basic auth when filling a query password slot: {req:?}"
    );
}
