//! Loopback HTTP proxy that keeps an HTTP camera's password off `ffmpeg`'s command line.
//!
//! When an `http://` camera needs credentials and is decoded by `ffmpeg`, handing the stream URL
//! with `user:pass@` (or `-headers "Authorization: ..."`) puts the password on `ffmpeg`'s argv,
//! where other programs of the same user can read it. This proxy binds `127.0.0.1:0` with a
//! random per-stream path token and gives `ffmpeg` only `http://127.0.0.1:<port>/<token>`. It
//! adds the real `Authorization` header (or fills a `=***` query slot) when forwarding to the
//! camera, and refuses `3xx` redirects so the password is never sent elsewhere.
//!
//! This covers plain `http://` streams only. `https://` streams with credentials use
//! `HttpsAuthProxy` (`netcam_https_proxy.rs`), and `rtsp://`/`rtsps://` limitations are
//! documented honestly in `docs/rig/action-camera.md`.

use super::super::actioncam_connect;
use super::super::cert_trust::sha256;
use super::super::lock;
use super::super::netcam_moves::redirect_refused_message;
use super::super::netcam_wakeup::{
    basic_auth_header, find_header_end, parse_http_head, parse_http_url, resolve_socket_addr,
    ParsedHttpUrl,
};
use super::CameraCredentials;
use std::collections::hash_map::RandomState;
use std::fmt::Write as _;
use std::hash::{BuildHasher as _, Hasher as _};
use std::io::{ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime};

pub(super) const ACCEPT_POLL: Duration = Duration::from_millis(25);
pub(super) const IO_POLL: Duration = Duration::from_millis(150);
pub(super) const MAX_HEAD_BYTES: usize = 16 * 1024;
pub(super) const HEAD_TIMEOUT: Duration = Duration::from_secs(5);

/// Running loopback proxy for one HTTP camera stream. Dropping it stops the listener.
pub(super) struct HttpAuthProxy {
    local_url: String,
    stop: Arc<AtomicBool>,
    last_error: Arc<Mutex<Option<String>>>,
    worker: Option<JoinHandle<()>>,
}

impl HttpAuthProxy {
    /// Starts a loopback-only authenticating proxy for `upstream_url` (`http://` only).
    ///
    /// # Errors
    /// If `upstream_url` is not a valid `http://` camera URL, or binding loopback fails.
    pub(super) fn start(
        upstream_url: &str,
        creds: CameraCredentials,
        connect_timeout: Duration,
    ) -> Result<Self, String> {
        let upstream = parse_http_url(upstream_url)?;
        if upstream.scheme != "http" {
            return Err("loopback auth proxy supports http:// cameras only".into());
        }
        let listener = TcpListener::bind(("127.0.0.1", 0))
            .map_err(|e| format!("could not start local camera proxy: {e}"))?;
        let port = listener
            .local_addr()
            .map_err(|e| format!("could not read local camera proxy port: {e}"))?
            .port();
        listener
            .set_nonblocking(true)
            .map_err(|e| format!("could not configure local camera proxy: {e}"))?;

        let token = fresh_token();
        let expected_path = format!("/{token}");
        let local_url = format!("http://127.0.0.1:{port}{expected_path}");
        let stop = Arc::new(AtomicBool::new(false));
        let last_error = Arc::new(Mutex::new(None));

        let w_stop = Arc::clone(&stop);
        let w_err = Arc::clone(&last_error);
        let worker = std::thread::Builder::new()
            .name("lumap-netcam-proxy".into())
            .spawn(move || {
                serve_loop(
                    &listener,
                    &upstream,
                    &creds,
                    &expected_path,
                    connect_timeout,
                    &w_stop,
                    &w_err,
                );
            })
            .map_err(|e| format!("could not spawn local camera proxy thread: {e}"))?;

        Ok(Self {
            local_url,
            stop,
            last_error,
            worker: Some(worker),
        })
    }

    /// Loopback URL to hand to `ffmpeg` (contains no username, password, or upstream host).
    pub(super) fn local_url(&self) -> &str {
        &self.local_url
    }

    /// Returns the redirect/proxy refusal reason recorded while forwarding, if any.
    pub(super) fn last_error(&self) -> Option<String> {
        lock(&self.last_error).clone()
    }

    /// Shared handle to the redirect/proxy refusal reason for post-startup stream errors.
    pub(super) fn error_handle(&self) -> Arc<Mutex<Option<String>>> {
        Arc::clone(&self.last_error)
    }
}

impl Drop for HttpAuthProxy {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

pub(super) fn fresh_token() -> String {
    let mut raw = [0u8; 16];
    #[allow(deprecated)]
    let filled = rustls::crypto::ring::default_provider()
        .secure_random
        .fill(&mut raw);
    let bytes = match filled {
        Ok(()) => raw,
        Err(e) => {
            log::warn!("OS random source unavailable for camera proxy token: {e:?}");
            static SEQ: AtomicU64 = AtomicU64::new(0);
            let mut seed = Vec::with_capacity(64);
            seed.extend_from_slice(&SEQ.fetch_add(1, Ordering::Relaxed).to_le_bytes());
            seed.extend_from_slice(&std::process::id().to_le_bytes());
            let now = SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .unwrap_or_default();
            seed.extend_from_slice(&now.as_nanos().to_le_bytes());
            for _ in 0..2 {
                let mut hasher = RandomState::new().build_hasher();
                hasher.write(&seed);
                seed.extend_from_slice(&hasher.finish().to_le_bytes());
            }
            let digest = sha256(&seed);
            let mut fallback = [0u8; 16];
            fallback.copy_from_slice(&digest[..16]);
            fallback
        }
    };
    let mut out = String::with_capacity(32);
    for b in &bytes {
        let _ = write!(out, "{b:02x}");
    }
    out
}

fn serve_loop(
    listener: &TcpListener,
    upstream: &ParsedHttpUrl,
    creds: &CameraCredentials,
    expected_path: &str,
    connect_timeout: Duration,
    stop: &AtomicBool,
    last_error: &Mutex<Option<String>>,
) {
    while !stop.load(Ordering::Acquire) {
        match listener.accept() {
            Ok((client, _)) => {
                let _ = client.set_nonblocking(false);
                handle_client(
                    client,
                    upstream,
                    creds,
                    expected_path,
                    connect_timeout,
                    stop,
                    last_error,
                );
            }
            Err(e) if e.kind() == ErrorKind::WouldBlock => {
                std::thread::sleep(ACCEPT_POLL);
            }
            Err(e) if e.kind() == ErrorKind::Interrupted => {}
            Err(_) => break,
        }
    }
}

fn handle_client(
    mut client: TcpStream,
    upstream: &ParsedHttpUrl,
    creds: &CameraCredentials,
    expected_path: &str,
    connect_timeout: Duration,
    stop: &AtomicBool,
    last_error: &Mutex<Option<String>>,
) {
    let _ = client.set_nodelay(true);
    let _ = client.set_write_timeout(Some(IO_POLL));
    let Ok((req_head, _)) =
        read_raw_head_with_timeout(&mut client, Instant::now() + HEAD_TIMEOUT, stop, |s, d| {
            let _ = s.set_read_timeout(Some(d));
        })
    else {
        return;
    };
    let req_text = String::from_utf8_lossy(&req_head);
    let Some((method, target)) = parse_request_line(&req_text) else {
        let _ = write_all_checking_stop(
            &mut client,
            b"HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            stop,
        );
        return;
    };
    let target_path = target.split('?').next().unwrap_or(target);
    if !constant_time_eq(target_path.as_bytes(), expected_path.as_bytes())
        || !matches!(method, "GET" | "HEAD")
    {
        let _ = write_all_checking_stop(
            &mut client,
            b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            stop,
        );
        return;
    }

    let Ok(addr) = resolve_socket_addr(&upstream.host, upstream.port, false) else {
        let _ = write_all_checking_stop(
            &mut client,
            b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            stop,
        );
        return;
    };
    let Ok(mut remote) = actioncam_connect::connect(addr, None, connect_timeout) else {
        let _ = write_all_checking_stop(
            &mut client,
            b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            stop,
        );
        return;
    };
    let _ = remote.set_nodelay(true);
    let _ = remote.set_write_timeout(Some(connect_timeout));

    let forward = build_upstream_request(method, upstream, creds, &req_text);
    if remote.write_all(forward.as_bytes()).is_err() {
        let _ = write_all_checking_stop(
            &mut client,
            b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            stop,
        );
        return;
    }

    let Ok((resp_head_bytes, initial_body)) =
        read_raw_head_with_timeout(&mut remote, Instant::now() + HEAD_TIMEOUT, stop, |s, d| {
            let _ = s.set_read_timeout(Some(d));
        })
    else {
        return;
    };
    let Ok(head) = parse_http_head(&resp_head_bytes) else {
        return;
    };
    if (300..400).contains(&head.status) {
        let msg = redirect_refused_message(head.status, head.location.as_deref());
        *lock(last_error) = Some(msg);
        let _ = write_all_checking_stop(
            &mut client,
            b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            stop,
        );
        return;
    }

    if !write_all_checking_stop(&mut client, &resp_head_bytes, stop)
        || !write_all_checking_stop(&mut client, b"\r\n\r\n", stop)
        || (!initial_body.is_empty() && !write_all_checking_stop(&mut client, &initial_body, stop))
    {
        return;
    }

    let _ = remote.set_read_timeout(Some(IO_POLL));
    let mut buf = [0_u8; 16 * 1024];
    while !stop.load(Ordering::Acquire) {
        match remote.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                if !write_all_checking_stop(&mut client, &buf[..n], stop) {
                    break;
                }
            }
            Err(e)
                if matches!(
                    e.kind(),
                    ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted
                ) => {}
            Err(_) => break,
        }
    }
}

pub(super) fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0_u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

pub(super) fn write_all_checking_stop<W: Write>(
    stream: &mut W,
    mut data: &[u8],
    stop: &AtomicBool,
) -> bool {
    while !data.is_empty() {
        if stop.load(Ordering::Acquire) {
            return false;
        }
        match stream.write(data) {
            Ok(0) => return false,
            Ok(n) => data = &data[n..],
            Err(e)
                if matches!(
                    e.kind(),
                    ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted
                ) => {}
            Err(_) => return false,
        }
    }
    true
}

pub(super) fn parse_request_line(head_text: &str) -> Option<(&str, &str)> {
    let first = head_text.lines().next()?.trim_end_matches('\r');
    let mut parts = first.split_whitespace();
    let method = parts.next()?;
    let target = parts.next()?;
    Some((method, target))
}

pub(super) fn build_upstream_request(
    method: &str,
    upstream: &ParsedHttpUrl,
    creds: &CameraCredentials,
    incoming_head: &str,
) -> String {
    let target_pq = if upstream.path_and_query.contains("=***") {
        let full = format!(
            "{}://{}{}",
            upstream.scheme,
            upstream.host_header(),
            upstream.path_and_query
        );
        let filled =
            lumap_core::project::inject_url_credentials(&full, &creds.username, &creds.password);
        filled
            .split_once("://")
            .and_then(|(_, rest)| rest.find('/').map(|i| rest[i..].to_string()))
            .unwrap_or_else(|| upstream.path_and_query.clone())
    } else {
        upstream.path_and_query.clone()
    };

    let mut req = format!(
        "{method} {target_pq} HTTP/1.1\r\nHost: {}\r\nConnection: close\r\n",
        upstream.host_header()
    );
    if !upstream.path_and_query.contains("=***")
        && (!creds.username.is_empty() || !creds.password.is_empty())
    {
        let _ = write!(
            req,
            "Authorization: {}\r\n",
            basic_auth_header(&creds.username, &creds.password)
        );
    }
    for line in incoming_head.lines().skip(1) {
        let line = line.trim_end_matches('\r');
        let Some((name, val)) = line.split_once(':') else {
            continue;
        };
        let lower = name.trim().to_ascii_lowercase();
        if matches!(
            lower.as_str(),
            "host" | "authorization" | "proxy-authorization" | "connection" | "proxy-connection"
        ) {
            continue;
        }
        let _ = write!(req, "{}: {}\r\n", name.trim(), val.trim());
    }
    req.push_str("\r\n");
    req
}

#[cfg(test)]
pub(super) fn read_raw_head<R: Read>(
    stream: &mut R,
    deadline: Instant,
    stop: &AtomicBool,
) -> Result<(Vec<u8>, Vec<u8>), String> {
    read_raw_head_with_timeout(stream, deadline, stop, |_, _| {})
}

pub(super) fn read_raw_head_with_timeout<R: Read>(
    stream: &mut R,
    deadline: Instant,
    stop: &AtomicBool,
    mut set_timeout: impl FnMut(&mut R, Duration),
) -> Result<(Vec<u8>, Vec<u8>), String> {
    let mut buf = Vec::with_capacity(1024);
    let mut chunk = [0_u8; 1024];
    while !stop.load(Ordering::Acquire) {
        if let Some((head_end, body_start)) = find_header_end(&buf) {
            let head = buf[..head_end].to_vec();
            let tail = buf[body_start..].to_vec();
            return Ok((head, tail));
        }
        if buf.len() >= MAX_HEAD_BYTES {
            return Err("HTTP headers exceeded 16 KB".into());
        }
        let now = Instant::now();
        if now >= deadline {
            return Err("timed out waiting for HTTP headers".into());
        }
        let wait = deadline.saturating_duration_since(now).min(IO_POLL);
        set_timeout(stream, wait);
        match stream.read(&mut chunk) {
            Ok(0) => return Err("connection closed before HTTP headers".into()),
            Ok(n) => buf.extend_from_slice(&chunk[..n]),
            Err(e)
                if matches!(
                    e.kind(),
                    ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted
                ) => {}
            Err(e) => return Err(format!("HTTP read error: {e}")),
        }
    }
    Err("proxy stopped".into())
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::super::super::netcam_moves::REDIRECT_REFUSED_MSG;
    use super::*;

    fn test_creds() -> CameraCredentials {
        CameraCredentials {
            username: "admin".into(),
            password: "proxy-secret-password".into(),
        }
    }

    #[test]
    fn proxy_injects_auth_header_and_blocks_wrong_token() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let cam_port = listener.local_addr().unwrap().port();
        let cam = std::thread::spawn(move || {
            let (mut sock, _) = listener.accept().unwrap();
            let mut buf = [0_u8; 2048];
            let n = sock.read(&mut buf).unwrap_or(0);
            let _ = sock.write_all(
                b"HTTP/1.1 200 OK\r\nContent-Type: video/x-raw\r\nContent-Length: 5\r\nConnection: close\r\n\r\nhello",
            );
            String::from_utf8_lossy(&buf[..n]).into_owned()
        });

        let upstream = format!("http://127.0.0.1:{cam_port}/stream");
        let creds = test_creds();
        let proxy = HttpAuthProxy::start(&upstream, creds.clone(), Duration::from_secs(2)).unwrap();
        assert!(!proxy.local_url().contains("proxy-secret-password"));
        assert!(!proxy.local_url().contains("admin"));
        assert!(proxy.local_url().starts_with("http://127.0.0.1:"));

        // Wrong token is rejected with 403 before touching upstream.
        let parsed = parse_http_url(proxy.local_url()).unwrap();
        let mut wrong = TcpStream::connect(("127.0.0.1", parsed.port)).unwrap();
        wrong
            .write_all(b"GET /wrong-token HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n")
            .unwrap();
        let mut reply = String::new();
        wrong.read_to_string(&mut reply).unwrap();
        assert!(reply.starts_with("HTTP/1.1 403"), "{reply}");

        // Valid token forwards to camera with Authorization header injected.
        let mut ok = TcpStream::connect(("127.0.0.1", parsed.port)).unwrap();
        let req = format!(
            "GET {} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\n\r\n",
            parsed.path_and_query, parsed.port
        );
        ok.write_all(req.as_bytes()).unwrap();
        let mut body = String::new();
        ok.read_to_string(&mut body).unwrap();
        assert!(body.starts_with("HTTP/1.1 200 OK"), "{body}");
        assert!(body.ends_with("hello"), "{body}");

        let heard = cam.join().unwrap();
        let expected = basic_auth_header(&creds.username, &creds.password);
        assert!(
            heard.contains(&format!("Authorization: {expected}")),
            "{heard}"
        );
        assert!(proxy.last_error().is_none());
    }

    #[test]
    fn proxy_refuses_redirects_and_records_message() {
        let other = TcpListener::bind("127.0.0.1:0").unwrap();
        let other_port = other.local_addr().unwrap().port();
        other.set_nonblocking(true).unwrap();

        let cam_listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let cam_port = cam_listener.local_addr().unwrap().port();
        let cam = std::thread::spawn(move || {
            let (mut sock, _) = cam_listener.accept().unwrap();
            let mut buf = [0_u8; 1024];
            let _ = sock.read(&mut buf);
            let resp = format!(
                "HTTP/1.1 302 Found\r\nLocation: http://127.0.0.1:{other_port}/steal\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            );
            let _ = sock.write_all(resp.as_bytes());
        });

        let upstream = format!("http://127.0.0.1:{cam_port}/stream");
        let proxy = HttpAuthProxy::start(&upstream, test_creds(), Duration::from_secs(2)).unwrap();
        let parsed = parse_http_url(proxy.local_url()).unwrap();
        let mut client = TcpStream::connect(("127.0.0.1", parsed.port)).unwrap();
        let req = format!(
            "GET {} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\n\r\n",
            parsed.path_and_query, parsed.port
        );
        client.write_all(req.as_bytes()).unwrap();
        let mut resp = String::new();
        client.read_to_string(&mut resp).unwrap();
        let _ = cam.join();

        assert!(resp.starts_with("HTTP/1.1 502"), "{resp}");
        assert!(!resp.contains("Location:"), "{resp}");
        let err = proxy.last_error().expect("redirect refusal recorded");
        assert!(err.contains(REDIRECT_REFUSED_MSG), "{err}");
        assert!(!err.contains("proxy-secret-password"), "{err}");
        assert!(other.accept().is_err(), "second host must not be contacted");
    }

    #[test]
    fn generic_head_reader_and_writer_work_over_in_memory_streams() {
        let stop = AtomicBool::new(false);
        let raw = b"GET /abc HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\nbody";
        let mut cursor = std::io::Cursor::new(&raw[..]);
        let (head, tail) =
            read_raw_head(&mut cursor, Instant::now() + Duration::from_secs(1), &stop).unwrap();
        let head_text = String::from_utf8(head).unwrap();
        assert_eq!(parse_request_line(&head_text), Some(("GET", "/abc")));
        assert_eq!(tail, b"body");

        let mut sink = Vec::new();
        assert!(write_all_checking_stop(&mut sink, b"ok", &stop));
        assert_eq!(sink, b"ok");
        stop.store(true, Ordering::Release);
        assert!(!write_all_checking_stop(&mut sink, b"nope", &stop));
    }

    #[test]
    fn fake_spawner_argv_and_error_logs_never_contain_camera_password() {
        use super::super::{build_ffmpeg_args, classify_ffmpeg_failure, redact_url, scrub_secrets};

        let creds = test_creds();
        let upstream = "http://127.0.0.1:18080/live";
        let proxy = HttpAuthProxy::start(upstream, creds.clone(), Duration::from_secs(2)).unwrap();
        let mut spawned_argv = Vec::new();
        let mut fake_spawner = |args: Vec<String>| spawned_argv = args;
        fake_spawner(build_ffmpeg_args(proxy.local_url(), None, Some(30)));

        let argv_joined = spawned_argv.join(" ");
        assert!(!argv_joined.contains(&creds.password), "{argv_joined}");
        assert!(!argv_joined.contains(&creds.username), "{argv_joined}");
        assert!(
            !argv_joined.to_ascii_lowercase().contains("authorization"),
            "{argv_joined}"
        );

        let raw_url = format!(
            "http://{}:{}@127.0.0.1:18080/live",
            creds.username, creds.password
        );
        let leaked_log = format!("401 Unauthorized opening {raw_url} with {}", creds.password);
        let classified = classify_ffmpeg_failure(&leaked_log, Some(&creds));
        let scrubbed = scrub_secrets(&leaked_log, Some(&creds));
        let redacted = redact_url(&raw_url);
        for out in [classified, scrubbed, redacted] {
            assert!(!out.contains(&creds.password), "{out}");
        }
    }

    #[test]
    fn upstream_request_preserves_https_scheme_for_query_slots() {
        let upstream = parse_http_url("https://cam.local:8443/snap?pw=***").unwrap();
        let req = build_upstream_request("GET", &upstream, &test_creds(), "GET /tok HTTP/1.1\r\n");
        assert!(req.starts_with("GET /snap?pw=proxy-secret-password HTTP/1.1\r\n"));
        assert!(!req.contains("Authorization:"), "{req}");
    }
}
