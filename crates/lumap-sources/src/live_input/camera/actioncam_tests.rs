use super::*;
use image::codecs::jpeg::JpegEncoder;
use image::{ImageBuffer, Rgb};
use std::io::Write;
use std::net::TcpListener;
use std::sync::atomic::AtomicBool;
use std::thread::JoinHandle;

#[test]
fn rtsp_requests_and_replies_carry_what_the_camera_needs() {
    let req = build_rtsp_request(
        "SETUP",
        "rtsp://192.168.100.1:8080/?action=stream/track0",
        3,
        None,
        Some("RTP/AVP/TCP;unicast;interleaved=0-1"),
    );
    assert!(req.starts_with("SETUP rtsp://192.168.100.1:8080/?action=stream/track0 RTSP/1.0\r\n"));
    assert!(req.contains("CSeq: 3\r\n"));
    assert!(req.contains("Transport: RTP/AVP/TCP;unicast;interleaved=0-1\r\n"));
    assert!(req.ends_with("\r\n\r\n"));

    let play = build_rtsp_request_with(
        "PLAY",
        "rtsp://192.168.100.1:8080/?action=stream",
        4,
        Some("222222222222222"),
        &[("Range", "npt=0.000-")],
    );
    assert!(play.contains("Session: 222222222222222\r\n"));
    assert!(play.contains("Range: npt=0.000-\r\n"));

    let raw = "RTSP/1.0 200 OK\r\nCSeq: 3\r\nSession: ABC12345;timeout=60\r\nTransport: RTP/AVP;unicast;client_port=50000-50001;server_port=52000-52001\r\n\r\n";
    let parsed = parse_rtsp_response(raw).unwrap();
    assert_eq!(parsed.status, 200);
    assert_eq!(parsed.reason, "OK");
    assert_eq!(parsed.session.as_deref(), Some("ABC12345"));
    assert_eq!(parsed.server_rtp_port, Some(52000));
    assert_eq!(parsed.content_length, 0);

    // A DESCRIBE reply says how long its body is: that much must be read before the next reply.
    let described = "RTSP/1.0 200 OK\r\nCSeq: 1\r\ncontent-length: 187\r\n\r\n";
    assert_eq!(parse_rtsp_response(described).unwrap().content_length, 187);
    assert!(parse_rtsp_response("HTTP/1.1 200 OK\r\n\r\n").is_err());
}

#[test]
fn a_control_request_carries_no_length_and_its_answers_are_told_apart() {
    // Measured on the camera: the tag, type 1, the command's two bytes, and nothing after.
    assert_eq!(
        build_gpsocket_request(GP_RESTART_STREAMING, &[]),
        b"GPSOCKET\x01\x00\x00\x04"
    );
    assert_eq!(
        build_gpsocket_request(0x0000, &[2]),
        b"GPSOCKET\x01\x00\x00\x00\x02"
    );

    // An ack carries its size and that many bytes.
    let ack = build_gpsocket_frame(2, 0, 1, &[7; 16]);
    let (reply, used) = parse_gpsocket_reply(&ack).unwrap().unwrap();
    assert_eq!(used, ack.len());
    assert_eq!(reply.command, GP_GET_DEVICE_STATUS);
    assert_eq!(reply.answer, GpAnswer::Ack(vec![7; 16]));
    // Half an ack is not one yet.
    assert_eq!(parse_gpsocket_reply(&ack[..20]).unwrap(), None);
    assert_eq!(parse_gpsocket_reply(&ack[..9]).unwrap(), None);

    // A refusal carries its reason where the size would be, and nothing after: "busy" (-1) is
    // not 65,535 bytes still to come.
    let nak = b"GPSOCKET\x03\x00\x03\x02\xff\xff";
    let (reply, used) = parse_gpsocket_reply(nak).unwrap().unwrap();
    assert_eq!(used, nak.len());
    assert_eq!(reply.command, 0x0302);
    assert_eq!(reply.answer, GpAnswer::Nak(-1));
    assert!(gp_refusal(-1).contains("busy"));
    assert!(gp_refusal(-9).contains("full"));
    assert!(gp_refusal(-42).contains("-42"));

    assert!(parse_gpsocket_reply(b"HTTP/1.1 200 OK\r\n").is_err());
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

#[test]
fn a_picture_sent_as_a_whole_jpeg_is_joined_as_it_is() {
    // The action camera leaves the JPEG's own header in the payload. Building another in
    // front of it, as RFC 2435 asks, makes a file no decoder opens.
    let jpeg = encode_test_jpeg_640x360();
    let packets = split_jfif_to_rtp_packets(&jpeg, 0x2222_2222, 7500, 40, 1400, ACTIONCAM_SIZE);
    assert!(packets.len() > 2, "expected several fragments");
    let mut joiner = RtpJpegReassembler::new();
    let mut whole = Vec::new();
    for packet in &packets {
        whole.extend(joiner.push_packet_jpeg(packet).unwrap());
    }
    assert_eq!(whole, vec![jpeg.clone()], "one picture, byte for byte");

    let mut joiner = RtpJpegReassembler::new();
    let frame = packets
        .iter()
        .find_map(|p| joiner.push_packet(p).unwrap())
        .unwrap();
    assert_eq!((frame.width, frame.height), ACTIONCAM_SIZE);

    // Joined in the middle of a picture: those fragments are dropped, the next picture is whole.
    let mut joiner = RtpJpegReassembler::new();
    let mut whole = Vec::new();
    for packet in packets[2..].iter().chain(&packets) {
        whole.extend(joiner.push_packet_jpeg(packet).unwrap());
    }
    assert_eq!(whole, vec![jpeg.clone()]);

    // A sender that never sets the marker bit: the next picture's start ends the one before.
    let mut unmarked = packets.clone();
    for packet in &mut unmarked {
        packet[1] &= 0x7F;
    }
    let mut joiner = RtpJpegReassembler::new();
    let mut whole = Vec::new();
    for packet in unmarked.iter().chain(&unmarked) {
        whole.extend(joiner.push_packet_jpeg(packet).unwrap());
    }
    assert_eq!(whole, vec![jpeg]);
}

#[test]
fn a_bare_rtp_stream_is_cut_into_its_packets_wherever_the_reads_fall() {
    let jpeg = encode_test_jpeg_640x360();
    let mut sent = split_jfif_to_rtp_packets(&jpeg, 0x2222_2222, 7500, 0, 1400, ACTIONCAM_SIZE);
    let first = sent.len() as u16;
    sent.extend(split_jfif_to_rtp_packets(
        &jpeg,
        0x2222_2222,
        15_000,
        first,
        1400,
        ACTIONCAM_SIZE,
    ));
    let stream: Vec<u8> = sent.concat();
    for read in [1, 7, 1000, 1412, stream.len()] {
        let mut splitter = BareRtpSplitter::default();
        let got: Vec<Vec<u8>> = stream
            .chunks(read)
            .flat_map(|bytes| splitter.push(bytes))
            .collect();
        // The last packet too: it ends its picture, so it does not wait for another to begin.
        assert_eq!(got, sent, "reads of {read} bytes");
    }

    // The bytes of an RTSP reply in front of the stream are not a packet.
    let mut splitter = BareRtpSplitter::default();
    let mut noisy = b"RTSP/1.0 200 OK\r\nCSeq: 9\r\n\r\n".to_vec();
    noisy.extend_from_slice(&stream);
    assert_eq!(splitter.push(&noisy), sent);
}

/// What a mock camera's stream server does with each connection it accepts, in turn.
#[derive(Clone, Copy)]
enum Rtsp {
    /// Describes its stream, sets up `track0`, plays, and sends pictures: the camera.
    Plays,
    /// Answers the first request with this status.
    Refuses(u16, &'static str),
    /// Takes the connection and never says a word: a camera that has given its picture away.
    Silent,
}

type Asked = Arc<Mutex<Vec<String>>>;

/// The stream description the camera sends: the picture first, its sound after.
const SDP: &str = "v=0\r\no=- 0 0 IN IP4 192.168.100.1\r\ns=stream\r\nm=video 0 RTP/AVP 26\r\n\
                   a=control:track0\r\nm=audio 0 RTP/AVP 97\r\na=rtpmap:97 L16/16000/1\r\n\
                   a=control:track1\r\n";

/// One server of a mock camera on a loopback port, until it is stopped.
struct Server {
    port: u16,
    off: Arc<AtomicBool>,
    thread: JoinHandle<()>,
}

impl Server {
    fn stop(self) {
        self.off.store(true, Ordering::Release);
        self.thread.join().unwrap();
    }
}

/// Binds a loopback port: any when `port` is 0, else that one, waiting for it to come free.
fn listen(port: u16) -> TcpListener {
    let until = Instant::now() + Duration::from_secs(5);
    loop {
        match TcpListener::bind(("127.0.0.1", port)) {
            Ok(listener) => {
                listener.set_nonblocking(true).unwrap();
                return listener;
            }
            Err(e) => assert!(Instant::now() < until, "port {port} stayed taken: {e}"),
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// The camera's control channel: acks `RestartStreaming` with nothing and a status request
/// with sixteen bytes, to any number of clients; `mute` takes requests and never answers. Like
/// the camera it drops, without a word, anything that does not begin with its tag, which is
/// what a request with a length after it turns into.
fn control_server(port: u16, mute: bool, asked: &Asked) -> Server {
    let listener = listen(port);
    let port = listener.local_addr().unwrap().port();
    let off = Arc::new(AtomicBool::new(false));
    let (asked, stop) = (Arc::clone(asked), Arc::clone(&off));
    let thread = std::thread::spawn(move || {
        let mut clients: Vec<(TcpStream, Vec<u8>)> = Vec::new();
        while !stop.load(Ordering::Acquire) {
            if let Ok((stream, _)) = listener.accept() {
                stream.set_nonblocking(true).unwrap();
                clients.push((stream, Vec::new()));
            }
            for (stream, pending) in &mut clients {
                let mut chunk = [0u8; 256];
                if let Ok(n) = stream.read(&mut chunk) {
                    pending.extend_from_slice(&chunk[..n]);
                }
                while pending.len() >= 12 {
                    if !pending.starts_with(b"GPSOCKET") {
                        lock(&asked).push("junk on the control channel".into());
                        pending.clear();
                        break;
                    }
                    let command = u16::from_be_bytes([pending[10], pending[11]]);
                    pending.drain(..12);
                    let (name, payload): (&str, &[u8]) = match command {
                        GP_RESTART_STREAMING => ("RestartStreaming", &[]),
                        GP_GET_DEVICE_STATUS => ("GetDeviceStatus", &[0; 16]),
                        _ => ("an unknown command", &[]),
                    };
                    lock(&asked).push(name.into());
                    if !mute {
                        let ack =
                            build_gpsocket_frame(2, (command >> 8) as u8, command as u8, payload);
                        let _ = stream.write_all(&ack);
                    }
                }
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    });
    Server { port, off, thread }
}

/// Reads one RTSP request, to its blank line. `None` once the client has gone.
fn read_request(stream: &mut TcpStream) -> Option<String> {
    let mut request = Vec::new();
    let mut byte = [0u8; 1];
    while !request.ends_with(b"\r\n\r\n") {
        match stream.read(&mut byte) {
            Ok(1) => request.push(byte[0]),
            _ => return None,
        }
    }
    Some(String::from_utf8_lossy(&request).into_owned())
}

/// The method, the address and the `CSeq` of a request.
fn request_line(request: &str) -> (String, String, String) {
    let mut words = request.lines().next().unwrap_or_default().split(' ');
    let method = words.next().unwrap_or_default().to_string();
    let url = words.next().unwrap_or_default().to_string();
    let cseq = request
        .lines()
        .find_map(|l| l.strip_prefix("CSeq: "))
        .unwrap_or("0")
        .to_string();
    (method, url, cseq)
}

/// Serves one connection the way the camera does: a description with a body, the video track
/// at the stream's address with `/track0` after the query, and after `PLAY` bare RTP down the
/// same connection, each picture a whole JPEG, until `off`.
fn play(stream: &mut TcpStream, jpeg: &[u8], asked: &Asked, off: &AtomicBool) {
    let cseq = loop {
        let Some(request) = read_request(stream) else {
            return;
        };
        let (method, url, cseq) = request_line(&request);
        lock(asked).push(format!("{method} {url}"));
        let reply = match method.as_str() {
            "DESCRIBE" => format!(
                "RTSP/1.0 200 OK\r\nCSeq: {cseq}\r\nContent-Type: application/sdp\r\n\
                 Content-Length: {}\r\n\r\n{SDP}",
                SDP.len()
            ),
            "SETUP"
                if url.ends_with("/?action=stream/track0") && request.contains("RTP/AVP/TCP") =>
            {
                format!(
                    "RTSP/1.0 200 OK\r\nCSeq: {cseq}\r\nSession: 222222222222222\r\n\
                     Transport: RTP/AVP/TCP;unicast;interleaved=0-1\r\n\r\n"
                )
            }
            "SETUP" => format!("RTSP/1.0 461 Unsupported Transport\r\nCSeq: {cseq}\r\n\r\n"),
            "PLAY" => break cseq,
            _ => format!("RTSP/1.0 501 Not Implemented\r\nCSeq: {cseq}\r\n\r\n"),
        };
        if stream.write_all(reply.as_bytes()).is_err() {
            return;
        }
    };
    // The answer to PLAY and the start of the picture leave in one write, as they can arrive.
    let mut bytes =
        format!("RTSP/1.0 200 OK\r\nCSeq: {cseq}\r\nSession: 222222222222222\r\n\r\n").into_bytes();
    let (mut sequence, mut timestamp) = (0u16, 0u32);
    while !off.load(Ordering::Acquire) {
        for packet in
            split_jfif_to_rtp_packets(jpeg, 0x2222_2222, timestamp, sequence, 1400, ACTIONCAM_SIZE)
        {
            sequence = sequence.wrapping_add(1);
            bytes.extend(packet);
        }
        timestamp = timestamp.wrapping_add(7500);
        for part in bytes.chunks(1000) {
            if stream.write_all(part).is_err() {
                return;
            }
        }
        bytes.clear();
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// The camera's stream server: each connection it accepts gets the next entry of `plan`
/// (silence once the plan runs out), one connection at a time.
fn stream_server(plan: Vec<Rtsp>, asked: &Asked) -> Server {
    let listener = listen(0);
    let port = listener.local_addr().unwrap().port();
    let off = Arc::new(AtomicBool::new(false));
    let (asked, stop) = (Arc::clone(asked), Arc::clone(&off));
    let jpeg = encode_test_jpeg_640x360();
    let thread = std::thread::spawn(move || {
        let mut plan = plan.into_iter();
        let mut held = Vec::new();
        while !stop.load(Ordering::Acquire) {
            let Ok((mut stream, _)) = listener.accept() else {
                std::thread::sleep(Duration::from_millis(5));
                continue;
            };
            stream.set_nonblocking(false).unwrap();
            lock(&asked).push("a picture connection".into());
            match plan.next().unwrap_or(Rtsp::Silent) {
                Rtsp::Plays => play(&mut stream, &jpeg, &asked, &stop),
                Rtsp::Refuses(status, reason) => {
                    if let Some(request) = read_request(&mut stream) {
                        let (method, url, cseq) = request_line(&request);
                        lock(&asked).push(format!("{method} {url}"));
                        let reply = format!("RTSP/1.0 {status} {reason}\r\nCSeq: {cseq}\r\n\r\n");
                        let _ = stream.write_all(reply.as_bytes());
                    }
                }
                Rtsp::Silent => {}
            }
            held.push(stream);
        }
    });
    Server { port, off, thread }
}

/// A camera like the measured one, on loopback ports. Nothing leaves 127.0.0.1.
struct MockCam {
    control: Server,
    stream: Server,
    /// Everything it was asked, in order.
    asked: Asked,
}

impl MockCam {
    fn new(plan: Vec<Rtsp>) -> Self {
        let asked = Asked::default();
        Self {
            control: control_server(0, false, &asked),
            stream: stream_server(plan, &asked),
            asked,
        }
    }

    /// The backend's settings for this camera, impatient enough for a test.
    fn config(&self) -> ActionCamConfig {
        ActionCamConfig {
            host: "127.0.0.1".into(),
            rtsp_port: self.stream.port,
            gpsocket_port: self.control.port,
            name: "Test ActionCam".into(),
            start_timeout: Duration::from_secs(2),
            ..Default::default()
        }
    }

    fn url(&self) -> String {
        format!("rtsp://127.0.0.1:{}/?action=stream", self.stream.port)
    }

    /// What it was asked, without the status requests that come every few seconds.
    fn asked(&self) -> Vec<String> {
        let mut asked = lock(&self.asked).clone();
        asked.retain(|a| a != "GetDeviceStatus");
        asked
    }

    fn connections(&self) -> usize {
        self.asked()
            .iter()
            .filter(|a| *a == "a picture connection")
            .count()
    }

    fn switch_off(self) {
        self.stream.stop();
        self.control.stop();
    }
}

/// Waits (up to ten seconds of real time) for `done`.
fn wait_for(what: &str, done: impl Fn() -> bool) {
    let until = Instant::now() + Duration::from_secs(10);
    while !done() {
        assert!(Instant::now() < until, "waited too long for {what}");
        std::thread::sleep(Duration::from_millis(15));
    }
}

/// Waits for `stream` to deliver a picture.
fn first_frame(stream: &Arc<dyn CameraStream>) -> Arc<Frame> {
    wait_for("a picture", || stream.latest().is_some());
    stream.latest().unwrap()
}

/// The error of an `open` that must fail.
fn refusal(backend: &ActionCamBackend, device: &str) -> String {
    let Err(e) = backend.open(device, &CaptureSettings::default()) else {
        panic!("{device:?} opened")
    };
    e.to_string()
}

#[test]
fn the_backend_shows_the_picture_of_a_camera_like_the_measured_one() {
    let cam = MockCam::new(vec![Rtsp::Plays]);
    let backend = ActionCamBackend::new(cam.config());
    let listed = backend.list();
    assert_eq!(
        listed[0].id,
        format!("actioncam://127.0.0.1:{}", cam.stream.port)
    );

    let stream = backend
        .open(&listed[0].id, &CaptureSettings::default())
        .unwrap();
    let frame = first_frame(&stream);
    assert_eq!((frame.width, frame.height), ACTIONCAM_SIZE);
    assert_eq!(stream.size(), ACTIONCAM_SIZE);
    // Streaming is asked for on the control channel first, with a request the camera
    // understands; then the stream is described, its video track set up, and played.
    let url = cam.url();
    assert_eq!(
        cam.asked(),
        [
            "RestartStreaming".to_string(),
            "a picture connection".to_string(),
            format!("DESCRIBE {url}"),
            format!("SETUP {url}/track0"),
            format!("PLAY {url}"),
        ]
    );

    // Stopping a watcher closes nothing: the camera would not give another stream. Whoever
    // asks next watches the same one, at once.
    stream.stop("the hub wants it afresh");
    assert_eq!(stream.error().as_deref(), Some("the hub wants it afresh"));
    let again = backend
        .open(&listed[0].id, &CaptureSettings::default())
        .unwrap();
    assert!(again.error().is_none());
    let seen = again.frames_seen();
    wait_for("more pictures", || again.frames_seen() > seen);
    drop(stream);
    // Nor does everybody leaving: the stream is still there for whoever comes back.
    drop(again);
    let back = backend
        .open(&listed[0].id, &CaptureSettings::default())
        .unwrap();
    first_frame(&back);
    assert_eq!(cam.connections(), 1, "one stream connection, ever");
    assert!(!cam
        .asked()
        .contains(&"junk on the control channel".to_string()));

    // The camera hangs up: the picture is over until it has been restarted, and lumap says
    // what that takes instead of asking a camera that would only hang.
    cam.switch_off();
    wait_for("the stream to end", || back.error().is_some());
    assert!(back.error().unwrap().contains(ACTIONCAM_SPENT_ADVICE));
    let told = refusal(&backend, &listed[0].id);
    assert!(told.contains(ACTIONCAM_SPENT_ADVICE), "{told}");
}

#[test]
fn the_composite_backend_opens_an_action_camera_and_a_device_each_its_own_way() {
    use super::super::{is_actioncam_key, shared, CompositeCameraBackend, FakeCamera};
    let cam = MockCam::new(vec![Rtsp::Plays]);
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
    let key = format!(
        "actioncam://127.0.0.1:{}?bind=127.0.0.1&gpsocket={}",
        cam.stream.port, cam.control.port
    );
    assert!(is_actioncam_key(&key));
    assert!(is_actioncam_key("192.168.100.1"));
    assert!(is_actioncam_key("192.168.100.1:8080"));
    for system in ["Desk Cam", "0", "/dev/video0", "Integrated Camera", ""] {
        assert!(!is_actioncam_key(system), "{system}");
    }
    let action = shared(&composite, &key, &CaptureSettings::default()).unwrap();
    let frame = first_frame(&action);
    assert_eq!((frame.width, frame.height), ACTIONCAM_SIZE);
    // One stream a camera: asking again gives the same capture, never a second connection.
    let again = shared(&composite, &key, &CaptureSettings::default()).unwrap();
    assert!(Arc::ptr_eq(&action, &again));
    assert_eq!(cam.connections(), 1);
    // The webcam goes to the system backend.
    let desk = shared(&composite, "Desk Cam", &CaptureSettings::default()).unwrap();
    assert_eq!(desk.size(), (32, 18));
    drop((action, again, desk));
    cam.switch_off();
}

#[test]
fn a_camera_that_says_no_is_reported_with_the_step_and_the_address() {
    // Another app has the stream.
    let cam = MockCam::new(vec![Rtsp::Refuses(453, "Not Enough Bandwidth")]);
    let backend = ActionCamBackend::new(cam.config());
    let told = refusal(&backend, "actioncam://127.0.0.1");
    assert!(told.contains(ACTIONCAM_BUSY_MSG), "{told}");
    cam.switch_off();

    // A stream address the camera does not have: the step, the address and its answer, and no
    // advice to restart a camera that only needs asking properly.
    let cam = MockCam::new(vec![Rtsp::Refuses(404, "Not Found")]);
    let backend = ActionCamBackend::new(ActionCamConfig {
        stream_path: "/MJPG".into(),
        ..cam.config()
    });
    let told = refusal(&backend, "");
    let asked = format!("DESCRIBE rtsp://127.0.0.1:{}/MJPG", cam.stream.port);
    assert!(told.contains(&asked), "{told}");
    assert!(told.contains("404 Not Found"), "{told}");
    assert!(!told.contains(ACTIONCAM_SPENT_ADVICE), "{told}");
    cam.switch_off();
}

#[test]
fn a_camera_that_cannot_be_reached_or_is_held_says_which() {
    // Nothing answers at its address: this computer is not on its Wi-Fi.
    let free = listen(0).local_addr().unwrap().port();
    let backend = ActionCamBackend::new(ActionCamConfig {
        host: "127.0.0.1".into(),
        rtsp_port: free,
        gpsocket_port: free,
        ..Default::default()
    });
    let told = refusal(&backend, "");
    assert!(told.contains(ACTIONCAM_AWAY_MSG), "{told}");

    // Its control channel opens and stays silent: it answers one app at a time, and another
    // has it.
    let asked = Asked::default();
    let control = control_server(0, true, &asked);
    let backend = ActionCamBackend::new(ActionCamConfig {
        host: "127.0.0.1".into(),
        rtsp_port: free,
        gpsocket_port: control.port,
        start_timeout: Duration::from_millis(400),
        ..Default::default()
    });
    let told = refusal(&backend, "");
    assert!(told.contains(ACTIONCAM_BUSY_MSG), "{told}");
    assert!(told.contains("one app at a time"), "{told}");
    assert_eq!(*lock(&asked), ["RestartStreaming"]);
    control.stop();
}

#[test]
fn a_camera_that_gave_its_picture_away_is_left_alone_until_it_has_been_away() {
    // The first stream connection is never answered, as on a camera whose one stream has gone.
    // The second, after the camera has been off and on, plays.
    let cam = MockCam::new(vec![Rtsp::Silent, Rtsp::Plays]);
    let backend = ActionCamBackend::new(ActionCamConfig {
        start_timeout: Duration::from_millis(1500),
        ..cam.config()
    });
    let told = refusal(&backend, "");
    assert!(told.contains("DESCRIBE"), "{told}");
    assert!(told.contains(ACTIONCAM_SPENT_ADVICE), "{told}");
    assert_eq!(cam.connections(), 1);

    // Asked again while the camera is still there: the same answer, and the camera is not
    // troubled with a connection it would leave hanging.
    assert_eq!(refusal(&backend, ""), told);
    assert_eq!(cam.connections(), 1);

    // The camera goes away (its battery is out)...
    let MockCam {
        control,
        stream,
        asked,
    } = cam;
    let control_port = control.port;
    control.stop();
    assert_eq!(refusal(&backend, ""), told);
    // ...and comes back: now it is asked, and shows its picture.
    let cam = MockCam {
        control: control_server(control_port, false, &asked),
        stream,
        asked,
    };
    let stream = backend.open("", &CaptureSettings::default()).unwrap();
    let frame = first_frame(&stream);
    assert_eq!((frame.width, frame.height), ACTIONCAM_SIZE);
    assert_eq!(cam.connections(), 2);
    drop(stream);
    cam.switch_off();
}

/// How many times the camera was asked how it is.
fn status_questions(cam: &MockCam) -> usize {
    let asked = lock(&cam.asked);
    asked.iter().filter(|a| *a == "GetDeviceStatus").count()
}

#[test]
fn a_yes_taken_back_ends_all_that_is_sent_to_the_camera_watched_or_not() {
    use super::super::{allow_only, shared, CompositeCameraBackend, FakeCamera};
    use std::collections::BTreeSet;
    for watched in [true, false] {
        let cam = MockCam::new(vec![Rtsp::Plays]);
        let key = format!(
            "actioncam://127.0.0.1:{}?gpsocket={}",
            cam.stream.port, cam.control.port
        );
        let desk = FakeCamera::solid("Desk Cam (taken back)", 8, 8, [1, 2, 3, 255]);
        let all = CompositeCameraBackend::new(Box::new(desk), ActionCamBackend::default());
        let yes = BTreeSet::from([called_at(&key).unwrap()]);
        allow_only(all.scope(), &yes);
        let stream = shared(&all, &key, &CaptureSettings::default()).unwrap();
        first_frame(&stream);
        wait_for("its first status question", || status_questions(&cam) > 0);
        // With nobody watching it goes on: the camera would not give another picture.
        let stream = watched.then_some(stream);
        assert_eq!(life(&key), Life::Running);

        allow_only(all.scope(), &BTreeSet::new());
        wait_for("the end of its stream", || life(&key) != Life::Running);
        let Life::Ended(why) = life(&key) else {
            panic!("it never ran")
        };
        assert!(why.starts_with(TAKEN_BACK) && needs_restart(&why), "{why}");
        if let Some(stream) = stream {
            assert!(stream.latest().is_none());
            assert_eq!(
                stream.error().as_deref(),
                Some(super::super::WAITING_FOR_YOU)
            );
        }
        let (asked, before) = (status_questions(&cam), cam.asked());
        std::thread::sleep(STATUS_EVERY + Duration::from_millis(500));
        assert_eq!(status_questions(&cam), asked, "it is still asked how it is");
        assert_eq!(cam.asked(), before, "it was asked for something else");
        cam.switch_off();
    }
}

#[test]
fn the_card_is_read_down_the_stream_s_own_channel_and_ends_its_picture() {
    use super::super::actioncam_fake::{FakeControl, FakeFile};
    let asked = Asked::default();
    let pictures = stream_server(vec![Rtsp::Plays], &asked);
    let control = FakeControl::start(vec![FakeFile::film(9, b"a film")]).unwrap();
    let backend = ActionCamBackend::default();
    let key = format!(
        "actioncam://127.0.0.1:{}?gpsocket={}",
        pictures.port, control.port
    );
    let stream = backend.open(&key, &CaptureSettings::default()).unwrap();
    first_frame(&stream);
    assert_eq!(life(&key), Life::Running);

    // The camera answers one client: a second connection would wait in silence for ever.
    let patience = Duration::from_secs(5);
    let mut card = open_card(&key, control.port, patience).unwrap();
    let why = stream.error().unwrap();
    assert!(why.contains("Reading the camera's card"), "{why}");
    assert!(needs_restart(&why), "{why}");
    let files = card.files().unwrap();
    assert_eq!(files.len(), 1);
    assert_eq!((files[0].index, files[0].name()), (9, "MOVI0009".into()));
    let mut film = Vec::new();
    card.copy(9, &mut |bytes| {
        film.extend_from_slice(bytes);
        Ok(())
    })
    .unwrap();
    assert_eq!(film, b"a film");
    // A number the card does not have is refused in words.
    let told = card.copy(77, &mut |_| Ok(())).unwrap_err();
    assert_eq!(told, gp_refusal(-2));

    // Meanwhile nobody else asks the camera anything, for its card or its picture.
    let again = open_card(&key, control.port, patience).err().unwrap();
    assert!(again.contains("being read already"), "{again}");
    let told = refusal(&backend, &key);
    assert!(told.contains("Reading the camera's card"), "{told}");
    drop(card);
    let commands: Vec<u16> = control
        .asked()
        .iter()
        .map(|(command, _)| *command)
        .collect();
    assert_eq!(
        commands,
        [
            GP_RESTART_STREAMING,
            GP_SET_MODE,
            GP_FILE_COUNT,
            GP_FILE_LIST,
            GP_FILE_DATA,
            GP_FILE_DATA,
            GP_SET_MODE,
        ]
    );
    drop(control);
    pictures.stop();
}

#[test]
fn a_page_of_the_card_s_list_is_read_by_its_count() {
    let entry = |code: u8, index: u16| {
        let mut e = vec![code];
        e.extend_from_slice(&index.to_le_bytes());
        e.extend_from_slice(&[26, 10, 6, 12, 30, 0]);
        e.extend_from_slice(&1300u32.to_le_bytes());
        e
    };
    let page = [vec![2], entry(b'A', 1), entry(b'J', 258)].concat();
    let files = parse_file_page(&page).unwrap();
    assert_eq!((files[0].index, files[0].kilobytes), (1, 1300));
    assert!(files[0].is_film() && !files[1].is_film());
    assert_eq!(files[1].name(), "PICT0258");
    // Longer entries than the known ones are read by their start.
    let longer = [vec![1], entry(b'L', 3), vec![0; 4]].concat();
    assert_eq!(parse_file_page(&longer).unwrap()[0].name(), "LOCK0003");
    assert!(parse_file_page(&[]).unwrap().is_empty());
    assert!(parse_file_page(&[0]).unwrap().is_empty());
    assert!(parse_file_page(&page[..20]).is_err());
}

#[test]
fn two_cameras_at_one_address_are_told_apart_by_their_adapters() {
    // Both at the same address and ports, as two real ones are; only the adapter differs.
    let cam = MockCam::new(vec![Rtsp::Plays]);
    let key = |adapter: &str| {
        format!(
            "actioncam://127.0.0.1:{}?gpsocket={}{adapter}",
            cam.stream.port, cam.control.port
        )
    };
    let backend = ActionCamBackend::default();
    let first = key("&bind=127.0.0.1");
    let stream = backend.open(&first, &CaptureSettings::default()).unwrap();
    first_frame(&stream);
    assert_eq!(life(&first), Life::Running);
    // The other adapter's camera has not been asked for its picture.
    assert_eq!(life(&key("&bind=127.0.0.2")), Life::NotAsked);
    assert_eq!(life(&key("")), Life::NotAsked);
    assert_eq!(life(&key("&adapter=Wi-Fi 2")), Life::NotAsked);
    let named = ActionCamBackend::default().resolve_target(&key("&adapter=Attic %26 50%25"));
    assert_eq!(named.adapter.as_deref(), Some("Attic & 50%"));
    drop(stream);
    cam.switch_off();
}

#[test]
fn a_picture_cut_short_is_plain_below_the_cut_and_not_a_made_up_pattern() {
    // The camera ends a picture early: its last packet has the marker bit and no end marker.
    let jpeg = encode_test_jpeg_640x360();
    let cut = &jpeg[..jpeg.len() * 3 / 4];
    let mut joiner = RtpJpegReassembler::new();
    let mut whole = Vec::new();
    for packet in split_jfif_to_rtp_packets(cut, 0x2222_2222, 0, 0, 1400, ACTIONCAM_SIZE) {
        whole.extend(joiner.push_packet_jpeg(&packet).unwrap());
    }
    assert_eq!(whole, [cut.to_vec()], "nothing is added to what it sent");
    let mut joiner = RtpJpegReassembler::new();
    let frame = split_jfif_to_rtp_packets(cut, 0x2222_2222, 0, 0, 1400, ACTIONCAM_SIZE)
        .iter()
        .find_map(|p| joiner.push_packet(p).unwrap())
        .unwrap();
    let last_rows = &frame.rgba[(640 * 344 * 4) as usize..];
    let first = &last_rows[..4];
    assert!(
        last_rows.chunks_exact(4).all(|px| px == first),
        "the foot of the picture is one plain colour"
    );
}

#[test]
fn an_exposure_is_asked_for_down_the_stream_s_channel_and_read_back() {
    use super::super::actioncam_fake::FakeControl;
    let asked = Asked::default();
    let pictures = stream_server(vec![Rtsp::Plays], &asked);
    let control = FakeControl::start(Vec::new()).unwrap();
    let key = format!(
        "actioncam://127.0.0.1:{}?gpsocket={}",
        pictures.port, control.port
    );
    // Wanted before there is a picture: nothing is asked of the camera for it.
    want_exposure(&key, Some(-4));
    assert_eq!(exposure_state(&key), ExposureState::Idle);
    let backend = ActionCamBackend::default();
    let stream = backend.open(&key, &CaptureSettings::default()).unwrap();
    wait_for("the exposure to be read back", || {
        exposure_state(&key) == ExposureState::Reads(-4)
    });
    let settings = || {
        let mut asked = control.asked();
        asked.retain(|(command, _)| [GP_MENU_SET, GP_MENU_GET].contains(command));
        asked
    };
    let set = |value: u8| (GP_MENU_SET, vec![1, 0, 0, 0, 1, value]);
    let get = (GP_MENU_GET, vec![1, 0, 0, 0]);
    assert_eq!(settings(), [set(10), get.clone()]);
    // Said again every frame, it is asked for once; and left alone, the camera is.
    want_exposure(&key, Some(-4));
    want_exposure(&key, None);
    assert_eq!(exposure_state(&key), ExposureState::Idle);
    want_exposure(&key, Some(2));
    wait_for("the next one", || {
        exposure_state(&key) == ExposureState::Reads(2)
    });
    assert_eq!(settings(), [set(10), get.clone(), set(4), get]);
    assert!(stream.error().is_none());
    drop(stream);
    drop(control);
    pictures.stop();
}

#[test]
fn probing_a_camera_whose_picture_lumap_shows_asks_it_nothing() {
    use super::super::actioncam_fake::FakeControl;
    use super::super::netcam_probe::{
        probe_camera_with_config, ProbeConfig, ACTION_CAMERA_RUNNING,
    };
    let asked = Asked::default();
    let pictures = stream_server(vec![Rtsp::Plays], &asked);
    let control = FakeControl::start(Vec::new()).unwrap();
    let key = format!(
        "actioncam://127.0.0.1:{}?gpsocket={}",
        pictures.port, control.port
    );
    let stream = ActionCamBackend::default()
        .open(&key, &CaptureSettings::default())
        .unwrap();
    first_frame(&stream);
    let config = ProbeConfig {
        scan_ports: vec![pictures.port, control.port],
        rtsp_ports: vec![pictures.port],
        http_ports: vec![pictures.port, control.port],
        generalplus_ports: (pictures.port, control.port),
        try_ffmpeg_rtsp_preview: false,
        ..ProbeConfig::default()
    };
    let started = Instant::now();
    let report = probe_camera_with_config("127.0.0.1", None, None, &config, |_| {});
    // Answered from what lumap knows, without a connection: no port scan, no OPTIONS.
    // The empty port checks below are the proof; the bound only catches a scan that waited on
    // its timeouts, and is loose enough for a loaded Windows runner.
    assert!(started.elapsed() < Duration::from_secs(2));
    assert!(report.port_checks.is_empty(), "{:?}", report.port_checks);
    let found = report.working_candidate.unwrap();
    assert_eq!(found.summary, ACTION_CAMERA_RUNNING);
    assert_eq!(life(&key), Life::Running);
    assert!(stream.error().is_none(), "its picture still runs");
    drop(stream);
    drop(control);
    pictures.stop();
}

#[test]
fn a_packet_or_picture_whose_end_never_comes_is_dropped_at_a_size_limit() {
    let jpeg = encode_test_jpeg_640x360();
    let sent = split_jfif_to_rtp_packets(&jpeg, 0x2222_2222, 7500, 0, 1400, ACTIONCAM_SIZE);
    // A packet header from the camera, then far more than a picture's worth of bytes with no
    // other header after it, then a whole picture.
    let mut runaway = sent[0][..12].to_vec();
    runaway.extend(std::iter::repeat_n(0u8, MOST_PICTURE_BYTES + (1 << 20)));
    runaway.extend(sent.concat());
    let mut splitter = BareRtpSplitter::default();
    let got: Vec<Vec<u8>> = runaway
        .chunks(64 * 1024)
        .flat_map(|bytes| splitter.push(bytes))
        .collect();
    assert_eq!(
        got, sent,
        "the runaway packet is dropped, the picture after it is whole"
    );

    // A picture whose fragments keep coming without its last: refused once it is too big,
    // and the next picture is joined as usual.
    let mut middle = sent[1].clone();
    middle[1] &= 0x7F;
    let mut joiner = RtpJpegReassembler::new();
    let mut first = sent[0].clone();
    first[1] &= 0x7F;
    assert_eq!(joiner.push_packet_jpeg(&first).unwrap(), None);
    let refused = (0..MOST_PICTURE_BYTES / 1000 + 10)
        .find_map(|_| joiner.push_packet_jpeg(&middle).err())
        .unwrap();
    assert!(refused.contains("without ending"), "{refused}");
    let mut whole = Vec::new();
    for packet in &sent {
        whole.extend(joiner.push_packet_jpeg(packet).unwrap());
    }
    assert_eq!(whole, vec![jpeg]);
}
