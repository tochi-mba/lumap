//! A small, strict HTTP/1.1 client for talking to lumap's own local servers (the MCP bridge):
//! connect and I/O time limits, a parsed status line and headers, `Content-Length` and
//! `chunked` bodies. lumap carries no HTTP client crate; this covers loopback JSON calls only.
//! An answer is read whole within one deadline and never past [`MAX_BODY_BYTES`], so whatever
//! answers at the address cannot make lumap wait for ever or reserve memory it names.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::{Duration, Instant};

/// The largest body lumap reads from an answer (1 MiB). Every caller wants a small JSON reply;
/// anything larger is refused rather than read.
pub const MAX_BODY_BYTES: usize = 1024 * 1024;

/// The most lumap reads for the status line and headers together.
const MAX_HEAD_BYTES: u64 = 64 * 1024;

/// A socket whose every read shares one deadline: each read waits only for the time that is
/// left, and a read after the deadline fails, so an answer that trickles in still ends.
pub struct Deadline {
    stream: TcpStream,
    until: Instant,
}

impl Deadline {
    /// Wraps `stream` so reads end at `until`.
    #[must_use]
    pub fn new(stream: TcpStream, until: Instant) -> Self {
        Self { stream, until }
    }

    fn left(&self) -> std::io::Result<Duration> {
        let left = self.until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            Err(std::io::Error::new(
                std::io::ErrorKind::TimedOut,
                "the answer took too long",
            ))
        } else {
            Ok(left)
        }
    }

    /// Writes all of `bytes` before the deadline.
    pub fn send(&mut self, bytes: &[u8]) -> std::io::Result<()> {
        self.stream.set_write_timeout(Some(self.left()?))?;
        self.stream.write_all(bytes)?;
        self.stream.flush()
    }

    /// Reads one response before the deadline.
    pub fn receive(self) -> std::io::Result<HttpResponse> {
        read_response(BufReader::new(self))
    }
}

impl Read for Deadline {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let left = self.left()?;
        self.stream.set_read_timeout(Some(left))?;
        self.stream.read(buf)
    }
}

/// A response from [`post_json`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpResponse {
    /// HTTP status code.
    pub status: u16,
    /// Headers as received (names lower-cased).
    pub headers: Vec<(String, String)>,
    /// Body decoded as UTF-8 (lossily).
    pub body: String,
}

impl HttpResponse {
    /// The first header named `name` (case-insensitive).
    #[must_use]
    pub fn header(&self, name: &str) -> Option<&str> {
        let name = name.to_ascii_lowercase();
        self.headers
            .iter()
            .find(|(k, _)| *k == name)
            .map(|(_, v)| v.as_str())
    }
}

fn bad(msg: impl Into<String>) -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::InvalidData, msg.into())
}

fn has_control_or_ws(s: &str) -> bool {
    s.chars()
        .any(|c| c.is_ascii_control() || c.is_ascii_whitespace())
}

fn has_control(s: &str) -> bool {
    s.chars().any(|c| c.is_ascii_control())
}

/// POSTs `body` as JSON to `http://<host_port><path>` with an optional bearer token. `timeout`
/// bounds the connection and then the whole exchange (sending and the full answer) once.
pub fn post_json(
    host_port: &str,
    path: &str,
    body: &str,
    token: Option<&str>,
    timeout: Duration,
) -> std::io::Result<HttpResponse> {
    if has_control_or_ws(host_port) || has_control_or_ws(path) || token.is_some_and(has_control) {
        return Err(bad("HTTP request contains invalid characters"));
    }
    if !path.starts_with('/') {
        return Err(bad("HTTP request path must start with '/'"));
    }
    let addr = host_port
        .to_socket_addrs()?
        .next()
        .ok_or_else(|| bad(format!("cannot resolve {host_port}")))?;
    let stream = TcpStream::connect_timeout(&addr, timeout)?;
    let mut stream = Deadline::new(stream, Instant::now() + timeout);
    let auth = token
        .filter(|t| !t.is_empty())
        .map_or_else(String::new, |t| format!("Authorization: Bearer {t}\r\n"));
    let head = format!(
        "POST {path} HTTP/1.1\r\nHost: {host_port}\r\n{auth}Content-Type: application/json\r\n\
         Accept: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let mut wire = head.into_bytes();
    wire.extend_from_slice(body.as_bytes());
    stream.send(&wire)?;
    stream.receive()
}

/// Parses one HTTP/1.1 response from `reader`, refusing a body over [`MAX_BODY_BYTES`] (by its
/// `Content-Length`, its chunk sizes or what arrives) before reserving memory for it.
pub fn read_response<R: BufRead>(reader: R) -> std::io::Result<HttpResponse> {
    // One byte past the limit is read so that a body over it is seen and refused.
    let mut reader = reader.take(MAX_HEAD_BYTES + MAX_BODY_BYTES as u64 + 1);
    let mut line = String::new();
    reader.read_line(&mut line)?;
    let mut parts = line.split_whitespace();
    let version = parts.next().unwrap_or("");
    if !version.starts_with("HTTP/1.") {
        return Err(bad(format!("not an HTTP response: {:?}", line.trim())));
    }
    let status = parts
        .next()
        .and_then(|s| s.parse::<u16>().ok())
        .ok_or_else(|| bad("missing status code"))?;
    let mut headers = Vec::new();
    loop {
        line.clear();
        if reader.read_line(&mut line)? == 0 {
            break;
        }
        let trimmed = line.trim_end();
        if trimmed.is_empty() {
            break;
        }
        if let Some((k, v)) = trimmed.split_once(':') {
            headers.push((k.trim().to_ascii_lowercase(), v.trim().to_string()));
        }
    }
    let mut resp = HttpResponse {
        status,
        headers,
        body: String::new(),
    };
    let chunked = resp
        .header("transfer-encoding")
        .is_some_and(|v| v.to_ascii_lowercase().contains("chunked"));
    let bytes = if chunked {
        read_chunked(&mut reader)?
    } else if let Some(len) = resp.header("content-length") {
        let n: usize = len.parse().map_err(|_| bad("bad Content-Length"))?;
        if n > MAX_BODY_BYTES {
            return Err(too_big());
        }
        let mut buf = vec![0; n];
        reader.read_exact(&mut buf)?;
        buf
    } else {
        let mut buf = Vec::new();
        (&mut reader)
            .take(MAX_BODY_BYTES as u64 + 1)
            .read_to_end(&mut buf)?;
        if buf.len() > MAX_BODY_BYTES {
            return Err(too_big());
        }
        buf
    };
    resp.body = String::from_utf8_lossy(&bytes).into_owned();
    Ok(resp)
}

fn too_big() -> std::io::Error {
    bad(format!("the answer is larger than {MAX_BODY_BYTES} bytes"))
}

fn read_chunked<R: BufRead>(reader: &mut R) -> std::io::Result<Vec<u8>> {
    let mut out = Vec::new();
    let mut line = String::new();
    loop {
        line.clear();
        reader.read_line(&mut line)?;
        let size_text = line.trim().split(';').next().unwrap_or("");
        let size = usize::from_str_radix(size_text, 16).map_err(|_| bad("bad chunk size"))?;
        if size == 0 {
            // Trailers until the blank line.
            loop {
                line.clear();
                if reader.read_line(&mut line)? == 0 || line.trim().is_empty() {
                    return Ok(out);
                }
            }
        }
        let start = out.len();
        if size > MAX_BODY_BYTES - start {
            return Err(too_big());
        }
        out.resize(start + size, 0);
        reader.read_exact(&mut out[start..])?;
        line.clear();
        reader.read_line(&mut line)?;
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn parses_length_chunked_and_close_delimited_bodies() {
        let r = read_response(Cursor::new(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 7\r\n\r\n{\"a\":1}trailing",
        ))
        .unwrap();
        assert_eq!((r.status, r.body.as_str()), (200, "{\"a\":1}"));
        assert_eq!(r.header("CONTENT-TYPE"), Some("application/json"));

        let r = read_response(Cursor::new(
            "HTTP/1.1 202 Accepted\r\nTransfer-Encoding: chunked\r\n\r\n4\r\nWiki\r\n5;x=y\r\npedia\r\n0\r\nX-T: 1\r\n\r\n",
        ))
        .unwrap();
        assert_eq!((r.status, r.body.as_str()), (202, "Wikipedia"));

        let r = read_response(Cursor::new("HTTP/1.0 403 Forbidden\r\n\r\nno")).unwrap();
        assert_eq!((r.status, r.body.as_str()), (403, "no"));

        assert!(read_response(Cursor::new("SSH-2.0\r\n")).is_err());
        assert!(
            read_response(Cursor::new("HTTP/1.1 200 OK\r\nContent-Length: x\r\n\r\n")).is_err()
        );
    }

    #[test]
    fn a_huge_or_endless_answer_is_refused_not_read() {
        let huge = read_response(Cursor::new(
            "HTTP/1.1 200 OK\r\nContent-Length: 18446744073709551615\r\n\r\n",
        ));
        assert!(huge.is_err());
        let chunk = read_response(Cursor::new(
            "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\nffffffffffff\r\n",
        ));
        assert!(chunk.is_err());
        let mut open = b"HTTP/1.1 200 OK\r\n\r\n".to_vec();
        open.resize(open.len() + MAX_BODY_BYTES + 10, b'x');
        assert!(read_response(Cursor::new(open)).is_err());
    }

    #[test]
    fn a_trickling_answer_ends_at_the_deadline() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            let (mut conn, _) = listener.accept().unwrap();
            let _ = conn.write_all(b"HTTP/1.1 200 OK\r\n\r\n");
            // One byte every 100 ms: never silent long enough for a per-read timeout.
            for _ in 0..40 {
                std::thread::sleep(Duration::from_millis(100));
                if conn.write_all(b"x").is_err() {
                    break;
                }
            }
        });
        let started = Instant::now();
        let answer = post_json(
            &format!("127.0.0.1:{port}"),
            "/x",
            "{}",
            None,
            Duration::from_millis(500),
        );
        assert!(answer.is_err(), "{answer:?}");
        assert!(started.elapsed() < Duration::from_secs(3));
        server.join().unwrap();
    }

    #[test]
    fn unreachable_servers_fail_quickly() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        drop(listener);
        let err = post_json(
            &format!("127.0.0.1:{port}"),
            "/x",
            "{}",
            None,
            Duration::from_secs(2),
        );
        assert!(err.is_err());
    }

    #[test]
    fn rejects_control_characters_in_header_or_path() {
        let t = Duration::from_secs(1);
        assert!(post_json("127.0.0.1:1\r\nX: y", "/x", "{}", None, t).is_err());
        assert!(post_json("127.0.0.1:1", "/x HTTP/1.1\r\n", "{}", None, t).is_err());
        assert!(post_json("127.0.0.1:1", "/x", "{}", Some("tok\nen"), t).is_err());
        assert!(post_json("127.0.0.1:1", "/x\0", "{}", None, t).is_err());
        assert!(post_json("127.0.0.1:1 foo", "/x", "{}", None, t).is_err());
        assert!(post_json("127.0.0.1:1", "/x y", "{}", None, t).is_err());
        assert!(post_json("127.0.0.1:1", "relative/path", "{}", None, t).is_err());
    }
}
