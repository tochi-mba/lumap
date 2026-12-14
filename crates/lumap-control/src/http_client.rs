//! A small, strict HTTP/1.1 client for talking to lumap's own local servers (the MCP bridge):
//! connect and I/O time limits, a parsed status line and headers, `Content-Length` and
//! `chunked` bodies. lumap carries no HTTP client crate; this covers loopback JSON calls only.

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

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

/// POSTs `body` as JSON to `http://<host_port><path>` with an optional bearer token.
pub fn post_json(
    host_port: &str,
    path: &str,
    body: &str,
    token: Option<&str>,
    timeout: Duration,
) -> std::io::Result<HttpResponse> {
    let addr = host_port
        .to_socket_addrs()?
        .next()
        .ok_or_else(|| bad(format!("cannot resolve {host_port}")))?;
    let mut stream = TcpStream::connect_timeout(&addr, timeout)?;
    stream.set_read_timeout(Some(timeout))?;
    stream.set_write_timeout(Some(timeout))?;
    let auth = token
        .filter(|t| !t.is_empty())
        .map_or_else(String::new, |t| format!("Authorization: Bearer {t}\r\n"));
    let head = format!(
        "POST {path} HTTP/1.1\r\nHost: {host_port}\r\n{auth}Content-Type: application/json\r\n\
         Accept: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(head.as_bytes())?;
    stream.write_all(body.as_bytes())?;
    stream.flush()?;
    read_response(BufReader::new(stream))
}

/// Parses one HTTP/1.1 response from `reader`.
pub fn read_response<R: BufRead>(mut reader: R) -> std::io::Result<HttpResponse> {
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
        let mut buf = vec![0; n];
        reader.read_exact(&mut buf)?;
        buf
    } else {
        let mut buf = Vec::new();
        reader.read_to_end(&mut buf)?;
        buf
    };
    resp.body = String::from_utf8_lossy(&bytes).into_owned();
    Ok(resp)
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
}
