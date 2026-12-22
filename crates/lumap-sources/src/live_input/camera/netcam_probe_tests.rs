//! Unit tests for [`super`] covering Stage A-E probing, auth detection, Generalplus safety,
//! Viidure/Novatek wakeups, RTSP `OPTIONS`/`DESCRIBE`, and redaction-safe diagnostics.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::super::actioncam::ACTIONCAM_SIZE;
use super::super::actioncam_fake::FakeControl;
use super::super::actioncam_wire::GP_RESTART_STREAMING;
use super::report::{build_report, port_role_note, ReportInput};
use super::*;
use image::{ImageFormat, Rgba, RgbaImage};
use std::io::{Cursor, Read, Write};
use std::net::TcpListener;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

fn sample_jpeg(width: u32, height: u32, color: [u8; 4]) -> Vec<u8> {
    let img = RgbaImage::from_pixel(width, height, Rgba(color));
    let mut out = Vec::new();
    image::DynamicImage::ImageRgba8(img)
        .write_to(&mut Cursor::new(&mut out), ImageFormat::Jpeg)
        .unwrap();
    out
}

fn unused_port() -> u16 {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    l.local_addr().unwrap().port()
}

fn test_config_with_ports(scan_ports: Vec<u16>) -> ProbeConfig {
    ProbeConfig {
        total_budget: Duration::from_millis(3500),
        connect_timeout: Duration::from_millis(350),
        rtsp_read_timeout: Duration::from_millis(350),
        wakeup_timeout: Duration::from_millis(450),
        try_ffmpeg_rtsp_preview: false,
        scan_ports,
        rtsp_ports: Vec::new(),
        http_ports: Vec::new(),
        http_cgi_port: 0,
        generalplus_ports: (0, 0),
        scope: 0,
        only_this_address: false,
    }
}

#[test]
fn early_exit_on_unreachable_ports_returns_actionable_advice() {
    let closed_a = unused_port();
    let closed_b = unused_port();
    let cfg = test_config_with_ports(vec![closed_a, closed_b]);
    let start = Instant::now();
    let mut steps = Vec::new();
    let report =
        probe_camera_with_config("127.0.0.1", Some(Ipv4Addr::LOCALHOST), None, &cfg, |s| {
            steps.push(s.to_string());
        });
    assert!(start.elapsed() < Duration::from_secs(2));
    assert!(!report.is_working());
    assert!(report.open_ports.is_empty());
    assert!(!report.needs_auth);
    assert!(report
        .advice
        .contains("Connected to hotspot, but gateway 127.0.0.1"));
    assert!(report.advice.contains("check firewall or gateway IP"));
    assert!(report.diagnostic_text.contains("Open ports: none"));
    assert!(!steps.is_empty());
}

#[test]
fn explicit_http_mjpeg_and_snapshot_capture_one_frame_preview() {
    let jpeg = sample_jpeg(24, 18, [20, 180, 90, 255]);
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let jpeg_srv = jpeg.clone();
    let stop = Arc::new(AtomicBool::new(false));
    let stop_srv = Arc::clone(&stop);
    let srv = std::thread::spawn(move || {
        let _ = listener.set_nonblocking(true);
        while !stop_srv.load(Ordering::Acquire) {
            match listener.accept() {
                Ok((mut sock, _)) => {
                    let _ = sock.set_nonblocking(false);
                    let _ = sock.set_read_timeout(Some(Duration::from_millis(250)));
                    let mut buf = [0u8; 1024];
                    let n = sock.read(&mut buf).unwrap_or(0);
                    if n == 0 {
                        continue;
                    }
                    let req = String::from_utf8_lossy(&buf[..n]);
                    if req.starts_with("GET /video ") {
                        let header = format!(
                            "HTTP/1.1 200 OK\r\nContent-Type: multipart/x-mixed-replace; boundary=frame\r\nConnection: close\r\n\r\n--frame\r\nContent-Type: image/jpeg\r\nContent-Length: {}\r\n\r\n",
                            jpeg_srv.len()
                        );
                        let _ = sock.write_all(header.as_bytes());
                        let _ = sock.write_all(&jpeg_srv);
                        let _ = sock.write_all(b"\r\n--frame--\r\n");
                    } else {
                        let header = format!(
                            "HTTP/1.1 200 OK\r\nContent-Type: image/jpeg\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                            jpeg_srv.len()
                        );
                        let _ = sock.write_all(header.as_bytes());
                        let _ = sock.write_all(&jpeg_srv);
                    }
                }
                Err(_) => std::thread::sleep(Duration::from_millis(10)),
            }
        }
    });

    let cfg = test_config_with_ports(vec![unused_port()]);
    let mjpeg_url = format!("http://127.0.0.1:{port}/video");
    let mjpeg_rep =
        probe_camera_with_config(&mjpeg_url, Some(Ipv4Addr::LOCALHOST), None, &cfg, |_| {});
    let cand = mjpeg_rep.working_candidate.expect("MJPEG candidate");
    assert_eq!(cand.protocol, WifiCamProtocol::HttpMjpeg);
    assert_eq!(cand.size, Some((24, 18)));
    let preview = cand.preview.expect("1-frame preview");
    assert_eq!(preview.size, (24, 18));
    assert_eq!(preview.rgba.len(), 24 * 18 * 4);
    assert!(preview.jpeg.is_some());

    let snap_url = format!("http://127.0.0.1:{port}/shot.jpg");
    let snap_rep =
        probe_camera_with_config(&snap_url, Some(Ipv4Addr::LOCALHOST), None, &cfg, |_| {});
    let cand2 = snap_rep.working_candidate.expect("snapshot candidate");
    assert_eq!(cand2.protocol, WifiCamProtocol::HttpSnapshot);
    assert_eq!(cand2.size, Some((24, 18)));

    stop.store(true, Ordering::Release);
    let _ = srv.join();
}

#[test]
fn generalplus_probe_checks_8081_and_8080_without_wasting_oneshot_stream() {
    let ctrl = FakeControl::start(Vec::new()).unwrap();
    let rtsp_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let rtsp_port = rtsp_listener.local_addr().unwrap().port();
    let rtsp_srv = std::thread::spawn(move || {
        // Stage A port scan + Stage C RTSP OPTIONS check.
        for _ in 0..2 {
            let (mut sock, _) = rtsp_listener.accept().unwrap();
            let _ = sock.set_read_timeout(Some(Duration::from_millis(250)));
            let mut req = [0u8; 512];
            if let Ok(n) = sock.read(&mut req) {
                if n > 0 && String::from_utf8_lossy(&req[..n]).starts_with("OPTIONS ") {
                    let _ = sock.write_all(
                        b"RTSP/1.0 200 OK\r\nCSeq: 1\r\nPublic: OPTIONS, DESCRIBE, SETUP, PLAY\r\n\r\n",
                    );
                }
            }
        }
    });

    let mut cfg = test_config_with_ports(vec![ctrl.port, rtsp_port]);
    cfg.generalplus_ports = (rtsp_port, ctrl.port);
    let report =
        probe_camera_with_config("127.0.0.1", Some(Ipv4Addr::LOCALHOST), None, &cfg, |_| {});
    let cand = report.working_candidate.expect("Generalplus candidate");
    assert_eq!(cand.protocol, WifiCamProtocol::Generalplus);
    assert_eq!(
        cand.url,
        format!("rtsp://127.0.0.1:{rtsp_port}/?action=stream")
    );
    assert_eq!(cand.size, Some(ACTIONCAM_SIZE));
    assert!(cand.preview.is_none());
    // Must NEVER send GP_RESTART_STREAMING during probing.
    assert!(
        !ctrl
            .asked()
            .iter()
            .any(|(cmd, _)| *cmd == GP_RESTART_STREAMING),
        "probe must not start one-shot stream: {:?}",
        ctrl.asked()
    );

    let _ = rtsp_srv.join();
}

#[test]
fn viidure_getmediainfo_discovers_rtsp_port_and_wakeup_url() {
    let rtsp_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let rtsp_port = rtsp_listener.local_addr().unwrap().port();
    let http_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let http_port = http_listener.local_addr().unwrap().port();

    let stop = Arc::new(AtomicBool::new(false));
    let stop_rtsp = Arc::clone(&stop);
    let rtsp_srv = std::thread::spawn(move || {
        let _ = rtsp_listener.set_nonblocking(true);
        while !stop_rtsp.load(Ordering::Acquire) {
            match rtsp_listener.accept() {
                Ok((mut sock, _)) => {
                    let _ = sock.set_nonblocking(false);
                    let _ = sock.set_read_timeout(Some(Duration::from_millis(250)));
                    let mut buf = [0u8; 1024];
                    while let Ok(n) = sock.read(&mut buf) {
                        if n == 0 {
                            break;
                        }
                        let req = String::from_utf8_lossy(&buf[..n]);
                        let cseq = req
                            .lines()
                            .find_map(|l| l.strip_prefix("CSeq:").map(str::trim))
                            .unwrap_or("1");
                        if req.starts_with("OPTIONS ") {
                            let resp = format!("RTSP/1.0 200 OK\r\nCSeq: {cseq}\r\nPublic: OPTIONS, DESCRIBE\r\n\r\n");
                            let _ = sock.write_all(resp.as_bytes());
                        } else if req.starts_with("DESCRIBE ") {
                            let sdp = "v=0\r\nm=video 0 RTP/AVP 96\r\na=rtpmap:96 H264/90000\r\na=x-dimensions:1280,720\r\n";
                            let resp = format!(
                                "RTSP/1.0 200 OK\r\nCSeq: {cseq}\r\nContent-Type: application/sdp\r\nContent-Length: {}\r\n\r\n{sdp}",
                                sdp.len()
                            );
                            let _ = sock.write_all(resp.as_bytes());
                        }
                    }
                }
                Err(_) => std::thread::sleep(Duration::from_millis(10)),
            }
        }
    });

    let stop_http = Arc::clone(&stop);
    let http_srv = std::thread::spawn(move || {
        let _ = http_listener.set_nonblocking(true);
        while !stop_http.load(Ordering::Acquire) {
            match http_listener.accept() {
                Ok((mut sock, _)) => {
                    let _ = sock.set_nonblocking(false);
                    let _ = sock.set_read_timeout(Some(Duration::from_millis(250)));
                    let mut buf = [0u8; 1024];
                    if let Ok(n) = sock.read(&mut buf) {
                        let req = String::from_utf8_lossy(&buf[..n]);
                        if req.contains("/app/getmediainfo") {
                            let body = format!(
                                r#"{{"result":0,"rtsp":"rtsp://127.0.0.1:{rtsp_port}/live","fps":30}}"#
                            );
                            let resp = format!(
                                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                                body.len()
                            );
                            let _ = sock.write_all(resp.as_bytes());
                        } else {
                            let _ = sock.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                        }
                    }
                }
                Err(_) => std::thread::sleep(Duration::from_millis(10)),
            }
        }
    });

    let mut cfg = test_config_with_ports(vec![http_port, rtsp_port]);
    cfg.http_cgi_port = http_port;
    let report =
        probe_camera_with_config("127.0.0.1", Some(Ipv4Addr::LOCALHOST), None, &cfg, |_| {});
    stop.store(true, Ordering::Release);
    let _ = rtsp_srv.join();
    let _ = http_srv.join();

    let cand = report.working_candidate.expect("Viidure RTSP candidate");
    assert_eq!(cand.protocol, WifiCamProtocol::ViidureRtsp);
    assert_eq!(cand.url, format!("rtsp://127.0.0.1:{rtsp_port}/live"));
    assert_eq!(
        cand.wakeup_url.as_deref(),
        Some(format!("http://127.0.0.1:{http_port}/app/getmediainfo").as_str())
    );
    assert_eq!(cand.size, Some((1280, 720)));
}

#[test]
fn rtsp_options_describe_matches_candidate_path_and_detects_401_without_leaking_secrets() {
    let rtsp_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let rtsp_port = rtsp_listener.local_addr().unwrap().port();
    let stop = Arc::new(AtomicBool::new(false));
    let stop_t = Arc::clone(&stop);

    let srv = std::thread::spawn(move || {
        let _ = rtsp_listener.set_nonblocking(true);
        while !stop_t.load(Ordering::Acquire) {
            match rtsp_listener.accept() {
                Ok((mut sock, _)) => {
                    let _ = sock.set_nonblocking(false);
                    let _ = sock.set_read_timeout(Some(Duration::from_millis(250)));
                    let mut buf = [0u8; 1024];
                    while let Ok(n) = sock.read(&mut buf) {
                        if n == 0 {
                            break;
                        }
                        let req = String::from_utf8_lossy(&buf[..n]);
                        let cseq = req
                            .lines()
                            .find_map(|l| l.strip_prefix("CSeq:").map(str::trim))
                            .unwrap_or("1");
                        if !req.contains("Authorization: Basic YWRtaW46c2VjcmV0") {
                            let resp = format!("RTSP/1.0 401 Unauthorized\r\nCSeq: {cseq}\r\nWWW-Authenticate: Basic realm=\"cam\"\r\n\r\n");
                            let _ = sock.write_all(resp.as_bytes());
                            continue;
                        }
                        if req.starts_with("OPTIONS ") {
                            let resp = format!("RTSP/1.0 200 OK\r\nCSeq: {cseq}\r\n\r\n");
                            let _ = sock.write_all(resp.as_bytes());
                        } else if req.contains("/live ") {
                            let sdp = "v=0\r\nm=video 0 RTP/AVP 96\r\na=framesize:96 1920-1080\r\n";
                            let resp = format!(
                                "RTSP/1.0 200 OK\r\nCSeq: {cseq}\r\nContent-Length: {}\r\n\r\n{sdp}",
                                sdp.len()
                            );
                            let _ = sock.write_all(resp.as_bytes());
                        } else {
                            let resp = format!("RTSP/1.0 404 Not Found\r\nCSeq: {cseq}\r\n\r\n");
                            let _ = sock.write_all(resp.as_bytes());
                        }
                    }
                }
                Err(_) => std::thread::sleep(Duration::from_millis(10)),
            }
        }
    });

    let mut cfg = test_config_with_ports(vec![rtsp_port]);
    cfg.rtsp_ports = vec![rtsp_port];

    // 1. Without credentials -> 401 detected cleanly.
    let unauth =
        probe_camera_with_config("127.0.0.1", Some(Ipv4Addr::LOCALHOST), None, &cfg, |_| {});
    assert!(!unauth.is_working());
    assert!(unauth.needs_auth);
    assert!(!unauth.auth_urls.is_empty());
    assert!(unauth.advice.contains("username and password"));

    // 2. With credentials (and inline secret in explicit URL) -> works and scrubs password.
    let creds = CameraCredentials {
        username: "admin".into(),
        password: "secret".into(),
    };
    let authed = probe_camera_with_config(
        "127.0.0.1",
        Some(Ipv4Addr::LOCALHOST),
        Some(&creds),
        &cfg,
        |_| {},
    );
    assert!(authed.is_working());
    let cand = authed.working_candidate.unwrap();
    assert_eq!(cand.url, format!("rtsp://127.0.0.1:{rtsp_port}/live"));
    assert_eq!(cand.size, Some((1920, 1080)));
    assert!(!authed.diagnostic_text.contains("secret"));
    assert!(!authed.advice.contains("secret"));

    // 3. Explicit URL with inline secret failing auth must never expose password in report.
    let bad_creds = CameraCredentials {
        username: "admin".into(),
        password: "wrong_password_123".into(),
    };
    let explicit_unauth = probe_camera_with_config(
        &format!("rtsp://admin:wrong_password_123@127.0.0.1:{rtsp_port}/live"),
        Some(Ipv4Addr::LOCALHOST),
        Some(&bad_creds),
        &cfg,
        |_| {},
    );
    assert!(explicit_unauth.needs_auth);
    assert!(!explicit_unauth
        .diagnostic_text
        .contains("wrong_password_123"));
    assert!(!explicit_unauth.advice.contains("wrong_password_123"));

    stop.store(true, Ordering::Release);
    let _ = srv.join();
}

#[test]
fn proprietary_open_port_8899_produces_honest_diagnostic_report() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    // Test Stage A & diagnostic report with 8899 open in PortCheck directly and via non-video port.
    let port = listener.local_addr().unwrap().port();
    let stop = Arc::new(AtomicBool::new(false));
    let stop_t = Arc::clone(&stop);
    let srv = std::thread::spawn(move || {
        let _ = listener.set_nonblocking(true);
        while !stop_t.load(Ordering::Acquire) {
            match listener.accept() {
                Ok((mut sock, _)) => {
                    let _ = sock.set_nonblocking(false);
                    let mut req = [0u8; 512];
                    let _ = sock.set_read_timeout(Some(Duration::from_millis(100)));
                    let _ = sock.read(&mut req);
                    let _ = sock.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: 9\r\nConnection: close\r\n\r\n<html/>");
                }
                Err(_) => std::thread::sleep(Duration::from_millis(10)),
            }
        }
    });

    let mut cfg = test_config_with_ports(vec![port]);
    cfg.http_ports = vec![port];
    let report =
        probe_camera_with_config("127.0.0.1", Some(Ipv4Addr::LOCALHOST), None, &cfg, |_| {});
    stop.store(true, Ordering::Release);
    let _ = srv.join();

    assert!(!report.is_working());
    assert_eq!(report.open_ports, vec![port]);
    assert!(report.diagnostic_text.contains("no mjpeg"));
    assert!(report
        .advice
        .contains("no standard RTSP, MJPEG, or JPEG snapshot"));

    // Verify 8899 proprietary diagnostic wording.
    let p2p_report = build_report(ReportInput {
        host: "192.168.4.1".into(),
        bind_addr: Some(Ipv4Addr::new(192, 168, 4, 2)),
        creds: None,
        working: None,
        needs_auth: false,
        auth_urls: Vec::new(),
        port_checks: vec![PortCheck {
            port: 8899,
            state: PortState::Open,
            note: port_role_note(8899).into(),
        }],
        tried: vec!["8899/TCP: open (likely proprietary UDP/P2P app protocol)".into()],
        override_advice: None,
    });
    assert!(p2p_report
        .diagnostic_text
        .contains("8899/TCP: open (likely proprietary UDP/P2P app protocol)"));
    assert!(p2p_report.advice.contains("proprietary UDP/P2P"));
    assert!(p2p_report.advice.contains("USB webcam"));
}

/// An RTSP port that refuses every request with `404` and counts the connections made to it.
fn refusing_rtsp_port() -> (u16, Arc<std::sync::atomic::AtomicUsize>, Arc<AtomicBool>) {
    use std::sync::atomic::AtomicUsize;
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    listener.set_nonblocking(true).unwrap();
    let (count, stop) = (
        Arc::new(AtomicUsize::new(0)),
        Arc::new(AtomicBool::new(false)),
    );
    let (counted, stopped) = (Arc::clone(&count), Arc::clone(&stop));
    std::thread::spawn(move || {
        while !stopped.load(Ordering::Acquire) {
            let Ok((mut sock, _)) = listener.accept() else {
                std::thread::sleep(Duration::from_millis(5));
                continue;
            };
            counted.fetch_add(1, Ordering::AcqRel);
            let _ = sock.set_nonblocking(false);
            let _ = sock.set_read_timeout(Some(Duration::from_millis(200)));
            let mut buf = [0u8; 1024];
            if matches!(sock.read(&mut buf), Ok(n) if n > 0) {
                let _ = sock.write_all(b"RTSP/1.0 404 Not Found\r\nCSeq: 1\r\n\r\n");
            }
        }
    });
    (port, count, stop)
}

#[test]
fn an_action_camera_whose_control_channel_answers_is_asked_nothing_more_on_its_stream_port() {
    let ctrl = FakeControl::start(Vec::new()).unwrap();
    let (rtsp_port, connections, stop) = refusing_rtsp_port();
    let mut cfg = test_config_with_ports(vec![ctrl.port, rtsp_port]);
    cfg.generalplus_ports = (rtsp_port, ctrl.port);
    // Stages D and E would try paths on both ports if they were let.
    cfg.rtsp_ports = vec![rtsp_port];
    cfg.http_ports = vec![rtsp_port, ctrl.port];
    let report =
        probe_camera_with_config("127.0.0.1", Some(Ipv4Addr::LOCALHOST), None, &cfg, |_| {});
    assert!(!report.is_working(), "its stream did not answer OPTIONS");
    // One connection to find the port open and one OPTIONS: never a DESCRIBE, a capture or an
    // HTTP request, any of which could be the one connection the camera answers.
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!(
        connections.load(Ordering::Acquire),
        2,
        "{:?}",
        report.tried_endpoints
    );
    assert!(
        report.tried_endpoints.iter().all(|t| !t.contains("/HTTP")),
        "{:?}",
        report.tried_endpoints
    );
    assert!(
        report
            .tried_endpoints
            .iter()
            .any(|t| t == ACTION_CAMERA_LEFT),
        "{:?}",
        report.tried_endpoints
    );
    assert!(!ctrl
        .asked()
        .iter()
        .any(|(cmd, _)| *cmd == GP_RESTART_STREAMING));
    stop.store(true, Ordering::Release);
}

#[test]
fn an_address_given_as_an_action_camera_is_not_probed_on_its_other_ports() {
    let (rtsp_port, connections, stop) = refusing_rtsp_port();
    let mut cfg = test_config_with_ports(vec![rtsp_port]);
    cfg.rtsp_ports = vec![rtsp_port];
    cfg.http_ports = vec![rtsp_port];
    let url = format!("actioncam://127.0.0.1:{rtsp_port}");
    let report = probe_camera_with_config(&url, Some(Ipv4Addr::LOCALHOST), None, &cfg, |_| {});
    assert!(!report.is_working());
    std::thread::sleep(Duration::from_millis(50));
    // The port scan and the one OPTIONS of the action camera check, and nothing after.
    assert_eq!(
        connections.load(Ordering::Acquire),
        2,
        "{:?}",
        report.tried_endpoints
    );
    assert!(
        report
            .tried_endpoints
            .iter()
            .any(|t| t == ACTION_CAMERA_LEFT),
        "{:?}",
        report.tried_endpoints
    );
    stop.store(true, Ordering::Release);
}

#[test]
fn a_probe_turned_off_between_stages_asks_the_camera_nothing_more() {
    use super::super::{turn_off, CameraBackend, FakeCamera, TURNED_OFF};
    use std::sync::atomic::AtomicUsize;
    // Cameras of their own, so turning them off reaches no other test.
    let scope = FakeCamera::solid("Probe scope (probe test)", 4, 2, [0, 0, 0, 255]).scope();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let port = listener.local_addr().unwrap().port();
    let (connections, done) = (
        Arc::new(AtomicUsize::new(0)),
        Arc::new(AtomicBool::new(false)),
    );
    let (count, stop) = (Arc::clone(&connections), Arc::clone(&done));
    let camera = std::thread::spawn(move || {
        let mut held = Vec::new();
        while !stop.load(Ordering::Acquire) {
            match listener.accept() {
                Ok((stream, _)) => {
                    count.fetch_add(1, Ordering::AcqRel);
                    held.push(stream);
                }
                Err(_) => std::thread::sleep(Duration::from_millis(5)),
            }
        }
    });
    let config = ProbeConfig {
        rtsp_ports: vec![port],
        scope,
        ..test_config_with_ports(vec![port])
    };
    let settle = || std::thread::sleep(Duration::from_millis(200));
    let mut at_turn_off = None;
    let report = probe_camera_with_config(
        &format!("rtsp://127.0.0.1:{port}/live"),
        None,
        None,
        &config,
        |step| {
            // Ports scanned, the stream about to be asked: the cameras are turned off here.
            if step.starts_with("Checking") && at_turn_off.is_none() {
                settle();
                at_turn_off = Some(connections.load(Ordering::Acquire));
                turn_off(scope, true);
            }
        },
    );
    settle();
    let at_turn_off = at_turn_off.expect("the probe reached the stream's stage");
    assert!(
        at_turn_off >= 1,
        "the ports were scanned before the turn-off"
    );
    assert_eq!(
        connections.load(Ordering::Acquire),
        at_turn_off,
        "no connection after the turn-off"
    );
    assert!(report.working_candidate.is_none(), "{report:?}");
    assert!(report.tried_endpoints.iter().any(|t| t == TURNED_OFF));
    assert!(report.advice.contains("turned off"), "{}", report.advice);

    let again = probe_camera_with_config(&format!("127.0.0.1:{port}"), None, None, &config, |_| {});
    settle();
    assert_eq!(
        connections.load(Ordering::Acquire),
        at_turn_off,
        "off, nothing is tried"
    );
    assert!(again.advice.contains("turned off"));
    turn_off(scope, false);
    done.store(true, Ordering::Release);
    camera.join().unwrap();
}
