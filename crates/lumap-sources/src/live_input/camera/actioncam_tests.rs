use super::*;
use image::codecs::jpeg::JpegEncoder;
use image::{ImageBuffer, Rgb};
use std::net::TcpListener;

#[test]
fn rtsp_request_and_response_parse_session_and_server_port() {
    let req = build_rtsp_request(
        "SETUP",
        "rtsp://192.168.100.1:8080/MJPG",
        3,
        None,
        Some("RTP/AVP;unicast;client_port=50000-50001"),
    );
    assert!(req.starts_with("SETUP rtsp://192.168.100.1:8080/MJPG RTSP/1.0\r\n"));
    assert!(req.contains("CSeq: 3\r\n"));
    assert!(req.contains("Transport: RTP/AVP;unicast;client_port=50000-50001\r\n"));

    let raw = "RTSP/1.0 200 OK\r\nCSeq: 3\r\nSession: ABC12345;timeout=60\r\nTransport: RTP/AVP;unicast;client_port=50000-50001;server_port=52000-52001\r\n\r\n";
    let parsed = parse_rtsp_response(raw).unwrap();
    assert_eq!(parsed.status, 200);
    assert_eq!(parsed.reason, "OK");
    assert_eq!(parsed.session.as_deref(), Some("ABC12345"));
    assert_eq!(parsed.server_rtp_port, Some(52000));
}

#[test]
fn gpsocket_frame_round_trip() {
    let frame = build_gpsocket_frame(0x0201, 3, 7, &[0xAA, 0xBB, 0xCC]);
    assert!(frame.starts_with(b"GPSOCKET"));
    let (ty, mode, cmd, payload) = parse_gpsocket_frame(&frame).unwrap();
    assert_eq!(ty, 0x0201);
    assert_eq!(mode, 3);
    assert_eq!(cmd, 7);
    assert_eq!(payload, &[0xAA, 0xBB, 0xCC]);
}

fn encode_test_jpeg_640x360() -> Vec<u8> {
    let img: ImageBuffer<Rgb<u8>, Vec<u8>> = ImageBuffer::from_fn(640, 360, |x, y| {
        let r = ((x * 255) / 640) as u8;
        let g = ((y * 255) / 360) as u8;
        let b = if (x / 40 + y / 40) % 2 == 0 { 220 } else { 40 };
        Rgb([r, g, b])
    });
    let mut out = Vec::new();
    JpegEncoder::new_with_quality(&mut out, 85)
        .encode_image(&img)
        .unwrap();
    out
}

#[test]
fn rfc2435_reassembler_reconstructs_multi_packet_jpeg_to_rgba_frame() {
    let jpeg = encode_test_jpeg_640x360();
    let packets = split_jpeg_to_rfc2435_packets(&jpeg, 0x1122_3344, 90_000, 1, 1100).unwrap();
    assert!(packets.len() > 2, "expected multiple RTP fragments");

    let mut reassembler = RtpJpegReassembler::new();
    let mut decoded = None;
    for pkt in &packets {
        if let Some(frame) = reassembler.push_packet(pkt).unwrap() {
            decoded = Some(frame);
        }
    }
    let frame = decoded.unwrap();
    assert_eq!((frame.width, frame.height), ACTIONCAM_SIZE);
    assert_eq!(frame.rgba.len(), (640 * 360 * 4) as usize);
}

/// A Sightline camera on loopback ports: GPSOCKET, then RTSP, then one JPEG frame over RTP to
/// whoever punched the firewall. Nothing leaves 127.0.0.1. Returns the GPSOCKET port, the RTSP
/// port and the server threads.
fn mock_actioncam() -> (u16, u16, Vec<JoinHandle<()>>) {
    let gp_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let gp_port = gp_listener.local_addr().unwrap().port();

    let rtsp_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let rtsp_port = rtsp_listener.local_addr().unwrap().port();

    let server_udp = UdpSocket::bind("127.0.0.1:0").unwrap();
    let server_rtp_port = server_udp.local_addr().unwrap().port();
    server_udp
        .set_read_timeout(Some(Duration::from_secs(3)))
        .unwrap();

    let jpeg = encode_test_jpeg_640x360();
    let packets = split_jpeg_to_rfc2435_packets(&jpeg, 0xDEAD_BEEF, 3000, 10, 1200).unwrap();

    let gp_thread = std::thread::spawn(move || {
        if let Ok((mut stream, _)) = gp_listener.accept() {
            let mut buf = [0u8; 64];
            let _ = stream.read(&mut buf);
            std::thread::sleep(Duration::from_millis(250));
        }
    });

    let rtsp_thread = std::thread::spawn(move || {
        let (mut stream, _) = rtsp_listener.accept().unwrap();
        let mut client_rtp_port = 0u16;
        for step in 0..4 {
            let mut buf = [0u8; 1024];
            let n = stream.read(&mut buf).unwrap();
            let req = String::from_utf8_lossy(&buf[..n]);
            if req.starts_with("SETUP ") {
                if let Some(idx) = req.find("client_port=") {
                    let rest = &req[idx + "client_port=".len()..];
                    let first = rest.split(['-', '\r', '\n', ';']).next().unwrap();
                    client_rtp_port = first.parse().unwrap();
                }
                let reply = format!(
                    "RTSP/1.0 200 OK\r\nCSeq: {}\r\nSession: SESS42\r\nTransport: RTP/AVP;unicast;client_port={}-{};server_port={}-{}\r\n\r\n",
                    step + 1,
                    client_rtp_port,
                    client_rtp_port + 1,
                    server_rtp_port,
                    server_rtp_port + 1
                );
                stream.write_all(reply.as_bytes()).unwrap();
            } else {
                let reply = format!(
                    "RTSP/1.0 200 OK\r\nCSeq: {}\r\nSession: SESS42\r\n\r\n",
                    step + 1
                );
                stream.write_all(reply.as_bytes()).unwrap();
            }
        }
        let mut punch = [0u8; 64];
        let (_, src_addr) = server_udp.recv_from(&mut punch).unwrap();
        assert_eq!(src_addr.port(), client_rtp_port);
        for pkt in packets {
            server_udp.send_to(&pkt, src_addr).unwrap();
        }
        let mut td = [0u8; 256];
        let _ = stream.read(&mut td);
    });
    (gp_port, rtsp_port, vec![gp_thread, rtsp_thread])
}

/// Waits (up to three seconds of real time) for `stream` to deliver a frame.
fn first_frame(stream: &Arc<dyn CameraStream>) -> Option<Arc<Frame>> {
    let deadline = Instant::now() + Duration::from_secs(3);
    while stream.frames_seen() == 0 && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(15));
    }
    stream.latest()
}

#[test]
fn actioncam_backend_streams_frames_from_local_mock_server() {
    let (gp_port, rtsp_port, threads) = mock_actioncam();
    let backend = ActionCamBackend::new(ActionCamConfig {
        host: "127.0.0.1".into(),
        rtsp_port,
        gpsocket_port: gp_port,
        bind_addr: Some(Ipv4Addr::LOCALHOST),
        name: "Test ActionCam".into(),
        ..Default::default()
    });
    let listed = backend.list();
    assert_eq!(listed[0].id, format!("actioncam://127.0.0.1:{rtsp_port}"));

    let stream = backend
        .open(&listed[0].id, &CaptureSettings::default())
        .unwrap();
    let frame = first_frame(&stream).unwrap();
    assert!(stream.frames_seen() >= 1);
    assert_eq!((frame.width, frame.height), ACTIONCAM_SIZE);
    stream.stop("test complete");
    drop(stream);
    for t in threads {
        t.join().unwrap();
    }
}

#[test]
fn the_composite_backend_opens_an_action_camera_and_a_device_each_its_own_way() {
    use super::super::{is_actioncam_key, shared, CompositeCameraBackend, FakeCamera};
    let (gp_port, rtsp_port, threads) = mock_actioncam();
    // The system's cameras are a fake webcam; the action camera answers on loopback.
    let composite = CompositeCameraBackend::new(
        Box::new(FakeCamera::solid("Desk Cam", 32, 18, [10, 200, 30, 255])),
        ActionCamBackend::default(),
    );
    assert_eq!(
        composite.list().len(),
        1,
        "the system cameras alone are listed"
    );
    let key = format!("actioncam://127.0.0.1:{rtsp_port}?bind=127.0.0.1&gpsocket={gp_port}");
    assert!(is_actioncam_key(&key));
    assert!(is_actioncam_key("192.168.100.1"));
    assert!(is_actioncam_key("192.168.100.1:8080"));
    for system in ["Desk Cam", "0", "/dev/video0", "Integrated Camera", ""] {
        assert!(!is_actioncam_key(system), "{system}");
    }
    let action = shared(&composite, &key, &CaptureSettings::default()).unwrap();
    let frame = first_frame(&action).unwrap();
    assert_eq!((frame.width, frame.height), ACTIONCAM_SIZE);
    // One stream a camera: asking again gives the same capture, never a second connection
    // (the mock camera answers exactly one RTSP client).
    let again = shared(&composite, &key, &CaptureSettings::default()).unwrap();
    assert!(Arc::ptr_eq(&action, &again));
    // The webcam goes to the system backend.
    let desk = shared(&composite, "Desk Cam", &CaptureSettings::default()).unwrap();
    assert_eq!(desk.size(), (32, 18));
    action.stop("test complete");
    drop((action, again, desk));
    for t in threads {
        t.join().unwrap();
    }
}

#[test]
fn actioncam_backend_reports_clear_busy_error_when_another_client_holds_camera() {
    let gp_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let gp_port = gp_listener.local_addr().unwrap().port();
    let rtsp_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let rtsp_port = rtsp_listener.local_addr().unwrap().port();

    let _gp = std::thread::spawn(move || {
        let _ = gp_listener.accept();
    });
    let _rtsp = std::thread::spawn(move || {
        let (mut stream, _) = rtsp_listener.accept().unwrap();
        let mut buf = [0u8; 512];
        let _ = stream.read(&mut buf);
        let _ = stream.write_all(b"RTSP/1.0 453 Not Enough Bandwidth\r\nCSeq: 1\r\n\r\n");
    });

    let backend = ActionCamBackend::new(ActionCamConfig {
        host: "127.0.0.1".into(),
        rtsp_port,
        gpsocket_port: gp_port,
        ..Default::default()
    });
    let Err(err) = backend.open("actioncam://127.0.0.1", &CaptureSettings::default()) else {
        panic!("expected busy error")
    };
    assert!(
        err.to_string().contains(ACTIONCAM_BUSY_MSG),
        "unexpected error: {err}"
    );
}
