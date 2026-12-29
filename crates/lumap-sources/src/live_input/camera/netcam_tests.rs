//! Unit tests for `netcam`, `netcam_http`, and `netcam_ffmpeg`.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::super::{is_actioncam_key, is_netcam_key, shared, CompositeCameraBackend, FakeCamera};
use super::ffmpeg_transport::{build_ffmpeg_args, FFMPEG_TIMEOUT_US};
use super::http_transport::extract_next_jpeg;
use super::*;
use image::{ImageFormat, Rgba, RgbaImage};
use std::io::{Cursor, Read, Write};
use std::net::TcpListener;

fn sample_jpeg(color: [u8; 4]) -> Vec<u8> {
    let img = RgbaImage::from_pixel(16, 12, Rgba(color));
    let mut out = Vec::new();
    image::DynamicImage::ImageRgba8(img)
        .write_to(&mut Cursor::new(&mut out), ImageFormat::Jpeg)
        .unwrap();
    out
}

#[test]
fn credential_store_and_redaction_never_expose_secrets() {
    let key = "wificam://open?url=rtsp%3A%2F%2F192.168.1.90%3A554%2Flive&user=admin";
    set_stream_credentials(
        key,
        CameraCredentials {
            username: "admin".into(),
            password: "super_secret_pw".into(),
        },
    );
    let got = get_stream_credentials(key).unwrap();
    assert_eq!(got.username, "admin");
    let dbg = format!("{got:?}");
    assert!(!dbg.contains("super_secret_pw"), "{dbg}");
    assert!(dbg.contains("***"), "{dbg}");

    let target = parse_target(key).unwrap();
    let injected = inject_url_credentials(&target.url, Some(&got));
    assert_eq!(
        injected,
        "rtsp://admin:super_secret_pw@192.168.1.90:554/live"
    );

    let scrubbed = scrub_secrets(&format!("error opening {injected}"), Some(&got));
    assert!(!scrubbed.contains("super_secret_pw"), "{scrubbed}");
    assert!(
        scrubbed.contains("rtsp://admin:***@192.168.1.90:554/live"),
        "{scrubbed}"
    );

    clear_stream_credentials(key);
    assert!(get_stream_credentials(key).is_none());
}

#[test]
fn parse_target_decodes_wificam_and_strips_inline_url_credentials() {
    let key = "wificam://open?url=rtsp%3A%2F%2F192.168.169.1%3A5000%2F&protocol=viidure_rtsp&adapter=Wi-Fi%202&wakeup=http%3A%2F%2F192.168.169.1%2Fapp%2Fgetmediainfo&user=camuser";
    let target = parse_target(key).unwrap();
    assert_eq!(target.url, "rtsp://192.168.169.1:5000/");
    assert_eq!(target.protocol, WifiCamProtocol::ViidureRtsp);
    assert_eq!(target.adapter.as_deref(), Some("Wi-Fi 2"));
    assert_eq!(
        target.wakeup_url.as_deref(),
        Some("http://192.168.169.1/app/getmediainfo")
    );
    assert_eq!(target.username.as_deref(), Some("camuser"));

    let direct = parse_target("rtsp://admin:pw@10.0.0.8:554/stream1").unwrap();
    assert_eq!(direct.url, "rtsp://10.0.0.8:554/stream1");
}

#[test]
fn build_ffmpeg_args_includes_low_latency_flags_and_transport() {
    let tcp = build_ffmpeg_args("rtsp://127.0.0.1:554/live", Some("tcp"), None);
    assert!(tcp.windows(2).any(|w| w == ["-rtsp_transport", "tcp"]));
    assert!(tcp.windows(2).any(|w| w == ["-timeout", FFMPEG_TIMEOUT_US]));
    assert!(tcp.windows(2).any(|w| w == ["-fflags", "nobuffer"]));
    assert!(tcp.windows(2).any(|w| w == ["-pix_fmt", "rgba"]));

    let udp = build_ffmpeg_args("rtsp://127.0.0.1:554/live", Some("udp"), Some(30));
    assert!(udp.windows(2).any(|w| w == ["-rtsp_transport", "udp"]));
    assert!(udp.windows(2).any(|w| w == ["-r", "30"]));
}

#[test]
fn mjpeg_scanner_handles_exif_thumbnails_boundaries_and_16mb_limit() {
    let mut jpeg = sample_jpeg([20, 40, 60, 255]);
    let mut exif_thumb = vec![0xFF, 0xE1, 0x00, 0x08, 0xFF, 0xD8, 0x00, 0x00, 0xFF, 0xD9];
    let mut combined = Vec::new();
    combined.extend_from_slice(b"--myboundary\r\nContent-Type: image/jpeg\r\n\r\n");
    combined.extend_from_slice(&jpeg[..2]);
    combined.append(&mut exif_thumb);
    combined.extend_from_slice(&jpeg[2..]);
    combined.extend_from_slice(b"\r\n--myboundary\r\n");

    let extracted = extract_next_jpeg(&mut combined).unwrap().unwrap();
    assert_eq!(extracted[..2], [0xFF, 0xD8]);
    assert_eq!(extracted[extracted.len() - 2..], [0xFF, 0xD9]);
    assert!(extracted.len() > jpeg.len());

    let mut oversized = vec![0u8; MAX_FRAME_BYTES + 1];
    assert!(extract_next_jpeg(&mut oversized).is_err());
    jpeg.clear();
}

#[test]
fn loopback_http_mjpeg_server_streams_frames_and_routes_via_composite_backend() {
    let jpeg = sample_jpeg([10, 200, 30, 255]);
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let stop_srv = Arc::new(AtomicBool::new(false));
    let stop_srv_t = Arc::clone(&stop_srv);
    let server = std::thread::spawn(move || {
        let (mut sock, _) = listener.accept().unwrap();
        let mut req = [0u8; 512];
        let _ = sock.read(&mut req);
        sock.write_all(
            b"HTTP/1.1 200 OK\r\nContent-Type: multipart/x-mixed-replace; boundary=frame\r\nConnection: close\r\n\r\n",
        )
        .unwrap();
        while !stop_srv_t.load(Ordering::Acquire) {
            let part_head = format!(
                "--frame\r\nContent-Type: image/jpeg\r\nContent-Length: {}\r\n\r\n",
                jpeg.len()
            );
            if sock.write_all(part_head.as_bytes()).is_err()
                || sock.write_all(&jpeg).is_err()
                || sock.write_all(b"\r\n").is_err()
            {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    });

    let composite = CompositeCameraBackend::new(
        Box::new(FakeCamera::solid("USB Cam", 8, 8, [1, 2, 3, 255])),
        ActionCamBackend::default(),
    );
    let url = format!("http://127.0.0.1:{port}/video");
    assert!(is_netcam_key(&url));
    assert!(!is_actioncam_key(&url));
    assert!(is_actioncam_key("actioncam://192.168.100.1:8080"));
    assert!(!is_netcam_key("actioncam://192.168.100.1:8080"));

    let stream = shared(&composite, &url, &CaptureSettings::default()).unwrap();
    let deadline = Instant::now() + Duration::from_secs(3);
    while stream.latest().is_none() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
    }
    let frame = stream.latest().expect("MJPEG frame should arrive");
    assert_eq!((frame.width, frame.height), (16, 12));
    let meta = stream_metadata(&url).unwrap();
    assert_eq!(meta.transport, StreamTransport::HttpMjpeg);
    assert_eq!(meta.badge(), "HTTP MJPEG 16x12");

    stop_srv.store(true, Ordering::Release);
    stream.stop("done");
    assert!(!stream.error().unwrap().contains("battery"));
    drop(stream);
    let _ = server.join();
}

#[test]
fn loopback_http_snapshot_server_polls_and_reports_401_auth_error() {
    let jpeg = sample_jpeg([40, 80, 220, 255]);
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let stop_srv = Arc::new(AtomicBool::new(false));
    let stop_srv_t = Arc::clone(&stop_srv);
    let server = std::thread::spawn(move || {
        let (mut sock, _) = listener.accept().unwrap();
        let _ = sock.set_read_timeout(Some(Duration::from_millis(500)));
        let mut buf = [0u8; 1024];
        while !stop_srv_t.load(Ordering::Acquire) {
            match sock.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    let req = String::from_utf8_lossy(&buf[..n]);
                    if !req.contains("Authorization: Basic YWRtaW46c2VjcmV0") {
                        let _ = sock.write_all(
                            b"HTTP/1.1 401 Unauthorized\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                        );
                        break;
                    }
                    let resp = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: image/jpeg\r\nContent-Length: {}\r\nConnection: keep-alive\r\n\r\n",
                        jpeg.len()
                    );
                    if sock.write_all(resp.as_bytes()).is_err() || sock.write_all(&jpeg).is_err() {
                        break;
                    }
                }
            }
        }
    });

    let backend = NetCamBackend::default();
    let url = format!("http://127.0.0.1:{port}/shot.jpg");
    let unauth = backend
        .open(&url, &CaptureSettings::default())
        .err()
        .unwrap()
        .to_string();
    assert!(unauth.contains(AUTH_REQUIRED_MSG), "{unauth}");
    let _ = server.join();

    let jpeg2 = sample_jpeg([90, 180, 30, 255]);
    let listener2 = TcpListener::bind("127.0.0.1:0").unwrap();
    let port2 = listener2.local_addr().unwrap().port();
    let stop2 = Arc::new(AtomicBool::new(false));
    let stop2_t = Arc::clone(&stop2);
    let server2 = std::thread::spawn(move || {
        let (mut sock, _) = listener2.accept().unwrap();
        let _ = sock.set_read_timeout(Some(Duration::from_millis(500)));
        let mut buf = [0u8; 1024];
        while !stop2_t.load(Ordering::Acquire) {
            match sock.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    let req = String::from_utf8_lossy(&buf[..n]);
                    if !req.contains("Authorization: Basic YWRtaW46c2VjcmV0") {
                        let _ = sock
                            .write_all(b"HTTP/1.1 401 Unauthorized\r\nContent-Length: 0\r\n\r\n");
                        break;
                    }
                    let resp = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: image/jpeg\r\nContent-Length: {}\r\nConnection: keep-alive\r\n\r\n",
                        jpeg2.len()
                    );
                    if sock.write_all(resp.as_bytes()).is_err() || sock.write_all(&jpeg2).is_err() {
                        break;
                    }
                }
            }
        }
    });

    let url2 = format!("http://127.0.0.1:{port2}/shot.jpg");
    set_stream_credentials(
        &url2,
        CameraCredentials {
            username: "admin".into(),
            password: "secret".into(),
        },
    );
    let stream = backend.open(&url2, &CaptureSettings::default()).unwrap();
    let deadline = Instant::now() + Duration::from_secs(2);
    while stream.frames_seen() < 3 && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(stream.frames_seen() >= 3, "frames={}", stream.frames_seen());
    assert!(!stream.name().contains("secret"));
    let meta = stream_metadata(&url2).unwrap();
    assert_eq!(meta.transport, StreamTransport::HttpSnapshot);
    assert_eq!(meta.badge(), "JPEG Snapshot 16x12");

    clear_stream_credentials(&url2);
    stop2.store(true, Ordering::Release);
    stream.stop("done");
    drop(stream);
    let _ = server2.join();
}

/// A one-request HTTP listener standing in for some host: answers `response` and hands back
/// exactly what it was sent. Gives up after 6 seconds if nothing connects so a test cannot hang.
fn one_shot_listener(response: &'static str) -> (u16, std::thread::JoinHandle<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let port = listener.local_addr().unwrap().port();
    let handle = std::thread::spawn(move || {
        let deadline = Instant::now() + Duration::from_secs(6);
        let mut sock = loop {
            match listener.accept() {
                Ok((sock, _)) => break sock,
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    if Instant::now() >= deadline {
                        return String::new();
                    }
                    std::thread::sleep(Duration::from_millis(20));
                }
                Err(_) => return String::new(),
            }
        };
        let _ = sock.set_nonblocking(false);
        let _ = sock.set_read_timeout(Some(Duration::from_millis(500)));
        let mut buf = [0u8; 2048];
        let n = sock.read(&mut buf).unwrap_or(0);
        let _ = sock.write_all(response.as_bytes());
        String::from_utf8_lossy(&buf[..n]).into_owned()
    });
    (port, handle)
}

/// A JPEG snapshot camera that answers only requests carrying `admin:secret-cam`.
fn snapshot_camera_needing_password() -> (u16, Arc<AtomicBool>, std::thread::JoinHandle<()>) {
    let jpeg = sample_jpeg([30, 60, 90, 255]);
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let stop = Arc::new(AtomicBool::new(false));
    let stop_t = Arc::clone(&stop);
    let expected = format!(
        "Authorization: {}",
        super::super::netcam_wakeup::basic_auth_header("admin", "secret-cam")
    );
    let handle = std::thread::spawn(move || {
        let (mut sock, _) = listener.accept().unwrap();
        let _ = sock.set_read_timeout(Some(Duration::from_millis(500)));
        let mut buf = [0u8; 1024];
        while !stop_t.load(Ordering::Acquire) {
            match sock.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    if !String::from_utf8_lossy(&buf[..n]).contains(&expected) {
                        let _ = sock
                            .write_all(b"HTTP/1.1 401 Unauthorized\r\nContent-Length: 0\r\n\r\n");
                        break;
                    }
                    let head = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: image/jpeg\r\nContent-Length: {}\r\nConnection: keep-alive\r\n\r\n",
                        jpeg.len()
                    );
                    if sock.write_all(head.as_bytes()).is_err() || sock.write_all(&jpeg).is_err() {
                        break;
                    }
                }
            }
        }
    });
    (port, stop, handle)
}

fn camera_password() -> CameraCredentials {
    CameraCredentials {
        username: "admin".into(),
        password: "secret-cam".into(),
    }
}

fn assert_no_password(req: &str) {
    assert!(!req.is_empty(), "the other host was not asked at all");
    assert!(!req.to_ascii_lowercase().contains("authorization"), "{req}");
    assert!(!req.contains("secret-cam"), "{req}");
    let basic = super::super::netcam_wakeup::basic_auth_header("admin", "secret-cam");
    assert!(!req.contains(basic.trim_start_matches("Basic ")), "{req}");
}

#[test]
fn a_wakeup_on_another_host_is_sent_without_the_camera_password() {
    let (cam_port, stop, cam) = snapshot_camera_needing_password();
    let (other_port, other) =
        one_shot_listener("HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nOK");
    let key = format!(
        "wificam://open?url=http%3A%2F%2F127.0.0.1%3A{cam_port}%2Fshot.jpg&protocol=http_snapshot&wakeup=http%3A%2F%2F127.0.0.1%3A{other_port}%2Fwake&user=admin"
    );
    set_stream_credentials(&key, camera_password());

    let stream = NetCamBackend::default()
        .open(&key, &CaptureSettings::default())
        .unwrap();
    let woken = other.join().unwrap();
    clear_stream_credentials(&key);
    assert!(woken.starts_with("GET /wake "), "{woken}");
    assert_no_password(&woken);
    assert!(
        stream.frames_seen() >= 1,
        "the camera itself still got its password"
    );
    assert!(!stream.name().contains("secret-cam"));

    stop.store(true, Ordering::Release);
    stream.stop("done");
    drop(stream);
    let _ = cam.join();
}

#[test]
fn a_wakeup_on_the_camera_carries_the_password_and_a_stream_elsewhere_is_ignored() {
    use super::super::netcam_wakeup::maybe_wakeup;
    let (port, wake) = one_shot_listener(
        "HTTP/1.1 200 OK\r\nContent-Length: 42\r\nConnection: close\r\n\r\n{\"rtsp\":\"rtsp://192.0.2.7:554/live\",\"x\":0}",
    );
    let wakeup = format!("http://127.0.0.1:{port}/app/getmediainfo");
    // An RTSP camera's HTTP wake-up on the same host is the same camera.
    let outcome = maybe_wakeup(
        Some(&wakeup),
        "rtsp://127.0.0.1:5000/",
        WifiCamProtocol::ViidureRtsp,
        None,
        Some(("admin", "secret-cam")),
    )
    .unwrap();
    let req = wake.join().unwrap();
    let basic = super::super::netcam_wakeup::basic_auth_header("admin", "secret-cam");
    assert!(req.contains(&format!("Authorization: {basic}")), "{req}");
    assert_eq!(outcome.status, Some(200));
    assert_eq!(
        outcome.discovered_rtsp_url, None,
        "192.0.2.7 is not the camera"
    );

    let (port2, wake2) = one_shot_listener(
        "HTTP/1.1 200 OK\r\nContent-Length: 39\r\nConnection: close\r\n\r\n{\"rtsp\":\"rtsp://127.0.0.1:5000/live\"}  ",
    );
    let outcome2 = maybe_wakeup(
        Some(&format!("http://127.0.0.1:{port2}/app/getmediainfo")),
        "rtsp://127.0.0.1:5000/",
        WifiCamProtocol::ViidureRtsp,
        None,
        None,
    )
    .unwrap();
    let _ = wake2.join();
    assert_eq!(
        outcome2.discovered_rtsp_url.as_deref(),
        Some("rtsp://127.0.0.1:5000/live")
    );
}

#[test]
fn a_redirect_from_the_camera_to_another_host_is_not_followed_with_the_password() {
    let other = TcpListener::bind("127.0.0.1:0").unwrap();
    let other_port = other.local_addr().unwrap().port();
    let redirect: &'static str = Box::leak(
        format!(
            "HTTP/1.1 302 Found\r\nLocation: http://127.0.0.1:{other_port}/shot.jpg\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        )
        .into_boxed_str(),
    );
    let (cam_port, cam) = one_shot_listener(redirect);
    let url = format!("http://127.0.0.1:{cam_port}/shot.jpg");
    set_stream_credentials(&url, camera_password());
    let err = NetCamBackend::default()
        .open(&url, &CaptureSettings::default())
        .err()
        .expect("a redirect is not a picture")
        .to_string();
    clear_stream_credentials(&url);
    let asked = cam.join().unwrap();
    assert!(asked.contains("Authorization: Basic"), "{asked}");
    assert!(err.contains("302"), "{err}");
    assert!(
        err.contains(super::super::netcam_moves::REDIRECT_REFUSED_MSG),
        "{err}"
    );
    assert!(err.contains("Show the address"), "{err}");
    assert!(!err.contains("secret-cam"), "{err}");
    other.set_nonblocking(true).unwrap();
    match other.accept() {
        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
        Ok((mut sock, _)) => {
            let mut buf = [0u8; 1024];
            let n = sock.read(&mut buf).unwrap_or(0);
            assert_no_password(&String::from_utf8_lossy(&buf[..n]));
        }
        Err(e) => panic!("{e}"),
    }
}

#[test]
fn a_redirect_after_login_on_snapshot_stops_without_sending_password() {
    let other = TcpListener::bind("127.0.0.1:0").unwrap();
    let other_port = other.local_addr().unwrap().port();
    other.set_nonblocking(true).unwrap();

    let jpeg = sample_jpeg([12, 34, 56, 255]);
    let cam_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let cam_port = cam_listener.local_addr().unwrap().port();
    let server = std::thread::spawn(move || {
        for idx in 0..2 {
            let Ok((mut sock, _)) = cam_listener.accept() else {
                break;
            };
            let mut buf = [0u8; 1024];
            let _ = sock.read(&mut buf);
            if idx == 0 {
                let head = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: image/jpeg\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    jpeg.len()
                );
                let _ = sock.write_all(head.as_bytes());
                let _ = sock.write_all(&jpeg);
            } else {
                let resp = format!(
                    "HTTP/1.1 302 Found\r\nLocation: http://127.0.0.1:{other_port}/steal.jpg\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                );
                let _ = sock.write_all(resp.as_bytes());
            }
        }
    });

    let url = format!("http://127.0.0.1:{cam_port}/shot.jpg");
    set_stream_credentials(&url, camera_password());
    let backend = NetCamBackend::new(NetCamConfig {
        snapshot_interval: Duration::from_millis(20),
        ..NetCamConfig::default()
    });
    let stream = backend
        .open(&url, &CaptureSettings::default())
        .expect("first snapshot succeeds");
    clear_stream_credentials(&url);

    let deadline = Instant::now() + Duration::from_secs(2);
    let err = loop {
        if let Some(e) = stream.error() {
            break e;
        }
        assert!(Instant::now() < deadline, "snapshot loop must stop on 302");
        std::thread::sleep(Duration::from_millis(15));
    };
    let _ = server.join();
    assert!(
        err.contains(super::super::netcam_moves::REDIRECT_REFUSED_MSG),
        "{err}"
    );
    assert!(err.contains("Show the address"), "{err}");
    assert!(!err.contains("secret-cam"), "{err}");
    assert!(other.accept().is_err(), "second host must not be contacted");
}

/// `jpeg` with the size in its frame header changed to `width` by `height`: a picture that
/// claims to be far bigger than its data.
fn claiming_size(mut jpeg: Vec<u8>, width: u16, height: u16) -> Vec<u8> {
    let sof = jpeg
        .windows(2)
        .position(|w| w == [0xFF, 0xC0])
        .expect("a baseline frame header");
    jpeg[sof + 5..sof + 7].copy_from_slice(&height.to_be_bytes());
    jpeg[sof + 7..sof + 9].copy_from_slice(&width.to_be_bytes());
    jpeg
}

#[test]
fn a_camera_picture_too_big_is_refused_from_its_header_before_it_is_decoded() {
    let huge = claiming_size(sample_jpeg([10, 20, 30, 255]), 12_000, 12_000);
    let started = Instant::now();
    let why = decode_jpeg_to_frame(&huge).unwrap_err();
    assert!(
        why.contains("12000 by 12000 pixels, more than lumap takes from a camera"),
        "{why}"
    );
    // Refused from its header: nothing near the 576 MB the picture would take was decoded. The
    // bound is loose enough for a loaded Windows runner, and decoding that much takes longer.
    assert!(started.elapsed() < Duration::from_secs(2));
    // A picture within the limit still decodes.
    let frame = decode_jpeg_to_frame(&sample_jpeg([10, 20, 30, 255])).unwrap();
    assert_eq!((frame.width, frame.height), (16, 12));
}

/// A backend whose ffmpeg is not there: a camera handed to it fails with words that name it.
fn without_ffmpeg() -> NetCamBackend {
    let missing = std::path::PathBuf::from("lumap-test-no-such-ffmpeg");
    NetCamBackend::with_tools(
        NetCamConfig {
            connect_timeout: Duration::from_millis(500),
            start_timeout: Duration::from_millis(500),
            ..NetCamConfig::default()
        },
        Tools {
            ffmpeg: missing.clone(),
            ffprobe: missing,
        },
    )
}

fn why_not(url: &str, protocol: WifiCamProtocol, wakeup: Option<String>) -> String {
    let device = lumap_core::project::CameraKind::WifiCam {
        url: url.into(),
        protocol,
        adapter: None,
        wakeup_url: wakeup,
        username: None,
    }
    .stream_key();
    without_ffmpeg()
        .open(&device, &CaptureSettings::default())
        .err()
        .expect("nothing here gives a picture")
        .to_string()
}

#[test]
fn a_camera_of_an_rtsp_kind_hands_ffmpeg_no_web_address() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let port = listener.local_addr().unwrap().port();
    // The wake-up names no other place for the picture.
    let wakes = TcpListener::bind("127.0.0.1:0").unwrap();
    let wakeup = format!("http://{}/wake", wakes.local_addr().unwrap());
    std::thread::spawn(move || {
        for mut sock in wakes.incoming().flatten() {
            let _ = sock.read(&mut [0; 1024]);
            let _ = sock
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        }
    });
    for protocol in [
        WifiCamProtocol::Rtsp,
        WifiCamProtocol::NovatekRtsp,
        WifiCamProtocol::ViidureRtsp,
    ] {
        for scheme in ["http", "https", "HTTP"] {
            let url = format!("{scheme}://127.0.0.1:{port}/live");
            let why = why_not(&url, protocol, Some(wakeup.clone()));
            assert!(why.contains(NOT_RTSP_MSG), "{protocol:?} {url}: {why}");
            assert!(listener.accept().is_err(), "{protocol:?} {url} was called");
        }
        // The kind's own address is ffmpeg's to open.
        for scheme in ["rtsp", "rtsps"] {
            let url = format!("{scheme}://127.0.0.1:{port}/live");
            let why = why_not(&url, protocol, Some(wakeup.clone()));
            assert!(why.contains("no-such-ffmpeg"), "{protocol:?} {url}: {why}");
        }
    }
}

#[test]
fn a_camera_that_gives_a_playlist_says_so_and_what_to_do() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let port = listener.local_addr().unwrap().port();
    for (protocol, file) in [
        (WifiCamProtocol::Auto, "live.m3u8"),
        (WifiCamProtocol::Auto, "LIVE.M3U8?token=1"),
        (WifiCamProtocol::HttpMjpeg, "live.mpd"),
    ] {
        let url = format!("http://127.0.0.1:{port}/{file}");
        let why = why_not(&url, protocol, None);
        assert!(why.contains(PLAYLIST_MSG), "{url}: {why}");
        assert!(listener.accept().is_err(), "{url} was called for nothing");
    }
    // One whose address does not say so is known by its answer.
    let (port, asked) = one_shot_listener(
        "HTTP/1.1 200 OK\r\nContent-Type: application/vnd.apple.mpegurl\r\nContent-Length: 8\r\nConnection: close\r\n\r\n#EXTM3U\n",
    );
    let why = why_not(
        &format!("http://127.0.0.1:{port}/live"),
        WifiCamProtocol::Auto,
        None,
    );
    let _ = asked.join();
    assert!(why.contains(PLAYLIST_MSG), "{why}");
    // And one that says nothing true of itself, by what ffmpeg says.
    let said = classify_ffmpeg_failure("[in#0] Format not on whitelist 'mov,mp3'", None);
    assert_eq!(said, PLAYLIST_MSG);
    assert!(said.contains("rtsp://") && said.contains("MJPEG"), "{said}");
}

#[test]
fn redirect_guard_blocks_cross_host_and_downgrade_and_strips_auth_on_loopback() {
    let second = TcpListener::bind("127.0.0.1:0").unwrap();
    let second_port = second.local_addr().unwrap().port();
    second.set_nonblocking(true).unwrap();

    let first_url = "http://admin:secret-cam@127.0.0.1:18080/live";
    let cross_loc = format!("http://admin:leaked@127.0.0.1:{second_port}/other");
    let err = check_camera_redirect(first_url, &cross_loc, 0).unwrap_err();
    assert!(err.contains(CROSS_ORIGIN_REDIRECT_MSG), "{err}");
    assert!(err.contains(REDIRECT_NEXT_STEP), "{err}");
    assert!(!err.contains("secret-cam"), "{err}");
    assert!(!err.contains("leaked"), "{err}");

    let headers = vec![
        (
            "Authorization".to_owned(),
            super::super::netcam_wakeup::basic_auth_header("admin", "secret-cam"),
        ),
        ("Proxy-Authorization".to_owned(), "Basic xxx".to_owned()),
        ("Cookie".to_owned(), "session=abc".to_owned()),
        ("User-Agent".to_owned(), "lumap".to_owned()),
    ];
    let stripped = safe_redirect_headers(first_url, &cross_loc, &headers);
    assert_eq!(
        stripped,
        vec![("User-Agent".to_owned(), "lumap".to_owned())]
    );

    let same = check_camera_redirect(first_url, "/backup", 0).unwrap();
    assert_eq!(same, "http://127.0.0.1:18080/backup");
    assert_eq!(
        safe_redirect_headers(first_url, "/backup", &headers).len(),
        4
    );

    // Scheme downgrade never carries credentials.
    let down = check_camera_redirect(
        "https://admin:secret-cam@127.0.0.1:8443/live",
        "http://127.0.0.1:8443/live",
        0,
    );
    assert!(down.is_err());

    // Actual interface subnets are checked instead of trusting every private range.
    let subnets = [Ipv4Subnet {
        addr: [192, 168, 50, 10],
        prefix_len: 24,
    }];
    assert!(is_ip_on_local_networks([192, 168, 50, 99], &subnets));
    assert!(!is_ip_on_local_networks([10, 0, 0, 5], &subnets));

    assert!(
        second.accept().is_err(),
        "blocked redirect must not dial host 2"
    );
}

#[test]
fn ffmpeg_loopback_http_redirect_drops_credentials() {
    let tools = Tools::from_env();
    let probe = std::process::Command::new(&tools.ffmpeg)
        .arg("-version")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status();
    if !probe.is_ok_and(|s| s.success()) {
        assert!(
            std::env::var_os("LUMAP_REQUIRE_FFMPEG").is_none_or(|v| v.is_empty()),
            "LUMAP_REQUIRE_FFMPEG set but ffmpeg is missing"
        );
        log::debug!("Skipping the redirect test because ffmpeg is unavailable");
        return;
    }

    let listener2 = TcpListener::bind("127.0.0.1:0").unwrap();
    let port2 = listener2.local_addr().unwrap().port();
    listener2.set_nonblocking(true).unwrap();

    let redirect: &'static str = Box::leak(
        format!(
            "HTTP/1.1 302 Found\r\nLocation: http://127.0.0.1:{port2}/live\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        )
        .into_boxed_str(),
    );
    let (port1, cam1) = one_shot_listener(redirect);

    let url = format!("http://admin:secret-cam@127.0.0.1:{port1}/live");
    let mut args = build_ffmpeg_args(&url, None, None);
    if let Some(at) = args.iter().position(|a| a == "-i") {
        args.splice(at..at, ["-max_redirects".into(), "0".into()]);
    }
    let mut child = crate::live_input::background(&tools.ffmpeg)
        .args(&args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    while child.try_wait().unwrap().is_none() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(25));
    }
    let _ = child.kill();
    let _ = child.wait();
    let _ = cam1.join();

    match listener2.accept() {
        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
        Ok((mut sock, _)) => {
            let _ = sock.set_read_timeout(Some(Duration::from_millis(500)));
            let mut buf = [0u8; 2048];
            let n = sock.read(&mut buf).unwrap_or(0);
            assert_no_password(&String::from_utf8_lossy(&buf[..n]));
        }
        Err(e) => panic!("{e}"),
    }
}
