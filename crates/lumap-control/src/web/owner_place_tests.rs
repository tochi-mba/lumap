//! A full room cannot shut the owner's phone out: with guests holding every shared worker, the
//! owner's GO (and the show link's) is still answered at once, and a connection nobody uses
//! is closed, over the real socket.

use super::*;
use intake::Deadlines;

/// Deadlines long enough that nothing in a test is cut off by them unless it means to be.
fn patient() -> Deadlines {
    Deadlines {
        request: Duration::from_secs(30),
        ..Deadlines::default()
    }
}

/// The body length a slow guest announces. `tiny_http` reads a body of 1024 bytes or fewer
/// whole on its own connection thread before it hands the request over, so a short body sent
/// slowly never reaches a worker at all; a longer one is read by the worker, which is what
/// holds it. It must also be within what `/api/cue/go` accepts, or the guest is refused at once.
const HELD_BODY: usize = 2048;

/// A guest phone that sent the head of a POST and only the first byte of its body, which
/// holds the worker reading it until the request deadline.
fn slow_guest(addr: SocketAddr, token: &str) -> TcpStream {
    let mut s = TcpStream::connect(addr).unwrap();
    write!(
        s,
        "POST /api/cue/go HTTP/1.1\r\nHost: {addr}\r\nAuthorization: Bearer {token}\r\n\
         Content-Type: application/json\r\nContent-Length: {HELD_BODY}\r\n\
         Connection: close\r\n\r\n{{"
    )
    .unwrap();
    s
}

/// Fails, saying what it saw, unless nothing arrives on `waiting` before its read timeout.
fn assert_still_waiting(waiting: &mut TcpStream) {
    let mut buf = [0u8; 256];
    match waiting.read(&mut buf) {
        Err(e)
            if matches!(
                e.kind(),
                std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
            ) => {}
        Ok(0) => panic!("the waiting guest's connection was closed (Ok(0)) instead of waiting"),
        Ok(n) => panic!(
            "a guest was answered while every shared worker was held: Ok({n}) {:?}",
            String::from_utf8_lossy(&buf[..n])
        ),
        Err(e) => panic!(
            "the waiting guest's connection failed instead of waiting: {:?} {e}",
            e.kind()
        ),
    }
}

#[test]
fn the_owners_go_is_answered_while_guests_hold_every_worker() {
    assert!(
        HELD_BODY > 1024 && HELD_BODY <= routes::post_body_limit("/api/cue/go"),
        "a slow guest's body must reach a worker and not be refused"
    );
    let server = RemoteServer::bind(0).unwrap();
    server.set_deadlines(patient());
    let addr = local(&server);
    server.publish(show("Full room", 1.0));
    let guest = server.role_token(RemoteRole::Guest);
    // More slow guests than there are shared workers: every one of them is held.
    let guests: Vec<TcpStream> = (0..6).map(|_| slow_guest(addr, &guest)).collect();
    // Long enough on a slow machine for every one of them to be taken by a worker or queued.
    std::thread::sleep(Duration::from_millis(500));

    // Another guest's request waits its turn: the server really is full.
    let mut waiting = TcpStream::connect(addr).unwrap();
    write!(
        waiting,
        "GET /api/state HTTP/1.1\r\nHost: {addr}\r\nAuthorization: Bearer {guest}\r\n\
         Connection: close\r\n\r\n"
    )
    .unwrap();
    waiting
        .set_read_timeout(Some(Duration::from_millis(800)))
        .unwrap();
    assert_still_waiting(&mut waiting);

    // The owner's GO jumps the queue and is answered by the worker kept for the show.
    let asked = Instant::now();
    let (status, _, body) = http(addr, "POST", "/api/cue/go", &bearer(&server.token()), "{}");
    assert_eq!(status, 200, "{body}");
    assert!(
        asked.elapsed() < Duration::from_secs(2),
        "the owner waited {:?} behind the guests",
        asked.elapsed()
    );
    // So is the show operator's link.
    let show_link = server.role_token(RemoteRole::Show);
    let asked = Instant::now();
    let (status, _, body) = http(addr, "POST", "/api/cue/go", &bearer(&show_link), "{}");
    assert_eq!(status, 200, "{body}");
    assert!(
        asked.elapsed() < Duration::from_secs(2),
        "{:?}",
        asked.elapsed()
    );
    assert_eq!(
        server.drain(),
        vec![RemoteCommand::CueGo(None), RemoteCommand::CueGo(None)],
        "only the show's two GOs ran"
    );
    drop((guests, waiting));
}

#[test]
fn a_connection_left_quiet_is_closed() {
    let server = RemoteServer::bind(0).unwrap();
    server.set_deadlines(Deadlines {
        quiet: Duration::from_millis(400),
        ..Deadlines::default()
    });
    let addr = local(&server);
    server.publish(show("Quiet", 1.0));
    let token = server.token().to_string();
    let mut s = TcpStream::connect(addr).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(4))).unwrap();
    // One request on a connection kept alive, then nothing more.
    write!(
        s,
        "GET /api/state HTTP/1.1\r\nHost: {addr}\r\nAuthorization: Bearer {token}\r\n\r\n"
    )
    .unwrap();
    let began = Instant::now();
    let mut raw = Vec::new();
    let mut buf = [0u8; 4096];
    let closed = loop {
        match s.read(&mut buf) {
            Ok(0) => break true,
            Ok(n) => raw.extend_from_slice(&buf[..n]),
            Err(_) => break false,
        }
    };
    let reply = String::from_utf8_lossy(&raw);
    assert!(reply.starts_with("HTTP/1.1 200"), "{reply}");
    assert!(
        closed,
        "a quiet connection was held open for {:?}",
        began.elapsed()
    );
    assert!(
        began.elapsed() < Duration::from_secs(3),
        "{:?}",
        began.elapsed()
    );
}
