//! A film from a phone arrives whole however long it takes, as long as its bytes keep coming:
//! a slow sender, a stalled one, and the other requests answered meanwhile, over the real
//! socket with the deadlines shortened so nothing waits seconds.

use super::*;
use crate::web::cast::CastRouteAction;
use intake::Deadlines;

const PNG: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

/// What the old fixed deadline was here (`request`), and an idle one a little longer: longer
/// than the slow sender's longest pause (a chunk's wait plus the state asked for meanwhile,
/// which may take up to 500 ms), so a slow machine never cuts the slow upload.
fn quick() -> Deadlines {
    Deadlines {
        request: Duration::from_millis(300),
        idle: Duration::from_millis(800),
        upload: Duration::from_secs(5),
        uploads: 1,
        ..Deadlines::default()
    }
}

/// An image of `len` bytes, PNG at its head.
fn picture(len: usize) -> Vec<u8> {
    let mut bytes = PNG.to_vec();
    bytes.resize(len, 7);
    bytes
}

/// Opens a cast upload of `body.len()` bytes and sends the head and the first `first` bytes.
fn start_upload(addr: SocketAddr, token: &str, body: &[u8], first: usize) -> TcpStream {
    let mut s = TcpStream::connect(addr).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    s.set_write_timeout(Some(Duration::from_secs(5))).unwrap();
    write!(
        s,
        "POST /api/cast/upload HTTP/1.1\r\nHost: {addr}\r\nAuthorization: Bearer {token}\r\n\
         X-Lumap-Cast-Kind: image\r\nX-Lumap-Cast-Filename: slow.png\r\n\
         X-Lumap-Cast-Surface: wall\r\nContent-Type: application/octet-stream\r\n\
         Content-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    )
    .unwrap();
    s.write_all(&body[..first]).unwrap();
    s
}

/// Everything the server sent back before it closed (or reset) the connection. Panics, saying
/// what had arrived, when it has not closed within [`READ_DEADLINE`] in all, so a server that
/// never lets go fails the test in seconds instead of holding CI.
fn answer(mut s: TcpStream) -> String {
    let end = Instant::now() + READ_DEADLINE;
    let mut raw = Vec::new();
    let mut buf = [0u8; 8192];
    loop {
        let left = end.saturating_duration_since(Instant::now());
        assert!(
            !left.is_zero(),
            "the server never closed the upload; got {:?}",
            String::from_utf8_lossy(&raw)
        );
        // macOS refuses the option (EINVAL) on a socket the server has already reset or
        // closed: that connection has ended, which is the answer's end like a close.
        if s.set_read_timeout(Some(left)).is_err() {
            break;
        }
        match s.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => raw.extend_from_slice(&buf[..n]),
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            // A timeout is looked at above; a reset ends the answer like a close.
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) => {}
            Err(_) => break,
        }
    }
    String::from_utf8_lossy(&raw).into_owned()
}

/// The uploaded file each cast the server queued names, removed from the temp folder.
fn casts(server: &RemoteServer) -> Vec<std::path::PathBuf> {
    server
        .drain()
        .into_iter()
        .filter_map(|c| match c {
            RemoteCommand::Cast(CastRouteAction::CastItem { payload, .. }) => {
                Some(std::path::PathBuf::from(payload))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn a_slow_upload_arrives_whole_and_others_are_answered_meanwhile() {
    let server = RemoteServer::bind(0).unwrap();
    server.set_deadlines(quick());
    let addr = local(&server);
    server.publish(show("Uploads", 1.0));
    let token = server.token().to_string();
    let body = picture(64 + 12 * 512);
    let mut s = start_upload(addr, &token, &body, 64);
    // Trickle the rest for about three times the old deadline, never idle for long.
    let began = Instant::now();
    let mut answered_meanwhile = false;
    for chunk in body[64..].chunks(512) {
        std::thread::sleep(Duration::from_millis(60));
        s.write_all(chunk).unwrap();
        if !answered_meanwhile {
            let asked = Instant::now();
            let (status, _, state) = http(addr, "GET", "/api/state", &bearer(&token), "");
            assert_eq!(status, 200, "{state}");
            assert!(
                asked.elapsed() < Duration::from_millis(500),
                "waited behind the upload"
            );
            answered_meanwhile = true;
        }
    }
    assert!(
        began.elapsed() > quick().request * 2,
        "{:?}",
        began.elapsed()
    );
    let reply = answer(s);
    assert!(reply.starts_with("HTTP/1.1 200"), "{reply}");
    assert!(reply.contains("cast_id"), "{reply}");
    let files = casts(&server);
    assert_eq!(files.len(), 1, "{files:?}");
    assert_eq!(
        std::fs::read(&files[0]).unwrap(),
        body,
        "the film arrived cut"
    );
    let _ = std::fs::remove_file(&files[0]);
}

#[test]
fn a_stalled_upload_is_cut_off_at_the_idle_deadline_and_frees_its_place() {
    let server = RemoteServer::bind(0).unwrap();
    // Long enough that the second upload asks while the stalled one still holds the place,
    // however slow the machine is to open it.
    server.set_deadlines(Deadlines {
        idle: Duration::from_millis(2500),
        ..quick()
    });
    let addr = local(&server);
    server.publish(show("Uploads", 1.0));
    let token = server.token().to_string();
    let body = picture(4096);
    let stalled = start_upload(addr, &token, &body, 100);

    // While it holds the one upload place, another upload is told to wait its turn.
    std::thread::sleep(Duration::from_millis(100));
    let second = start_upload(addr, &token, &body, body.len());
    let busy = answer(second);
    assert!(busy.starts_with("HTTP/1.1 503"), "{busy}");
    assert!(busy.contains("still arriving"), "{busy}");

    // Then it sends nothing more: the gate closes it soon after the idle deadline.
    let stalled_at = Instant::now();
    let reply = answer(stalled);
    assert!(!reply.contains(" 200 "), "{reply}");
    assert!(
        stalled_at.elapsed() < Duration::from_secs(4),
        "held for {:?}",
        stalled_at.elapsed()
    );
    assert!(casts(&server).is_empty(), "a cut film was cast");

    // Its place is free again: a whole upload goes through.
    let next = start_upload(addr, &token, &body, body.len());
    let reply = answer(next);
    assert!(reply.starts_with("HTTP/1.1 200"), "{reply}");
    for file in casts(&server) {
        let _ = std::fs::remove_file(file);
    }
}

#[test]
fn an_ordinary_request_still_has_the_short_deadline() {
    let server = RemoteServer::bind(0).unwrap();
    server.set_deadlines(quick());
    let addr = local(&server);
    server.publish(show("Uploads", 1.0));
    let token = server.token().to_string();
    let body = r#"{"address":"/show/master","value":0.5}"#;
    let mut s = TcpStream::connect(addr).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    write!(
        s,
        "POST /api/param HTTP/1.1\r\nHost: {addr}\r\nAuthorization: Bearer {token}\r\n\
         Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    )
    .unwrap();
    // A trickle that keeps going is no upload: it is cut off at the request deadline.
    for byte in body.as_bytes() {
        std::thread::sleep(Duration::from_millis(40));
        if s.write_all(&[*byte]).is_err() {
            break;
        }
    }
    let reply = answer(s);
    assert!(!reply.contains(" 200 "), "{reply}");
    assert!(server.drain().is_empty());
}
