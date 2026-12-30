//! The action camera's two wire formats, as measured on a real one (Wi-Fi name `ActionCam_*`,
//! firmware `20240708 V1.3`; the measurements are Sightline's `docs/PROTOCOL.md`):
//!
//! ```text
//! request : "GPSOCKET" | u16 LE type (1 = command) | mode | cmd | payload        (no length)
//! ack     : "GPSOCKET" | u16 LE type (2 = ack)     | mode | cmd | u16 LE size | payload
//! refusal : "GPSOCKET" | u16 LE type (3 = nak)     | mode | cmd | i16 LE reason
//! ```
//!
//! on TCP 8081, and RTSP on TCP 8080, whose `DESCRIBE` reply has a body that must be read in
//! full or every later read on the connection is out of step.

use std::io::{ErrorKind, Read, Write};
use std::net::TcpStream;
use std::time::{Duration, Instant};

pub(super) const GPSOCKET_MAGIC: &[u8; 8] = b"GPSOCKET";

/// `GetDeviceStatus`: answered with the camera's 16 status bytes. Also the cheapest request
/// there is, so it is what keeps the control channel in use.
pub const GP_GET_DEVICE_STATUS: u16 = 0x0001;
/// `RestartStreaming`: starts the media flow. RTSP negotiates happily without it and then
/// delivers nothing.
pub const GP_RESTART_STREAMING: u16 = 0x0004;

const GP_TYPE_COMMAND: u16 = 1;
const GP_TYPE_NAK: u16 = 3;
/// Bytes before the payload of an answer: the tag, the type, the command and the size.
const GP_ANSWER_HEADER: usize = 14;

/// Builds a `GPSOCKET` request. `command` is the 16-bit command number (its high byte is the
/// mode, its low byte the command). A request carries no length: the camera knows how long
/// each command's payload is, and two bytes too many are read as the start of the next frame.
pub fn build_gpsocket_request(command: u16, payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(12 + payload.len());
    out.extend_from_slice(GPSOCKET_MAGIC);
    out.extend_from_slice(&GP_TYPE_COMMAND.to_le_bytes());
    out.extend_from_slice(&command.to_be_bytes());
    out.extend_from_slice(payload);
    out
}

/// What the camera said to one request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GpAnswer {
    /// It did it; the payload is its answer (empty for most commands).
    Ack(Vec<u8>),
    /// It refused, with its reason code (`-1` busy, `-4` wrong mode, ...).
    Nak(i16),
}

/// One answer from the camera, naming the command it answers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GpReply {
    /// The command number the camera echoes back.
    pub command: u16,
    /// Whether it did it.
    pub answer: GpAnswer,
}

/// Reads one answer from the front of `buf`: the answer and how many bytes it used, or
/// `Ok(None)` while `buf` does not hold a whole one yet. A refusal carries its reason where
/// an ack carries its size and nothing after it; read as a size, "busy" (-1) would be 65,535
/// bytes that never arrive.
pub fn parse_gpsocket_reply(buf: &[u8]) -> Result<Option<(GpReply, usize)>, String> {
    if buf.len() < GP_ANSWER_HEADER {
        return Ok(None);
    }
    if &buf[..8] != GPSOCKET_MAGIC {
        return Err(format!(
            "expected a GPSOCKET frame, got bytes {:02x?}",
            &buf[..8]
        ));
    }
    let kind = u16::from_le_bytes([buf[8], buf[9]]);
    let command = u16::from_be_bytes([buf[10], buf[11]]);
    if kind == GP_TYPE_NAK {
        let reason = i16::from_le_bytes([buf[12], buf[13]]);
        let reply = GpReply {
            command,
            answer: GpAnswer::Nak(reason),
        };
        return Ok(Some((reply, GP_ANSWER_HEADER)));
    }
    let size = usize::from(u16::from_le_bytes([buf[12], buf[13]]));
    let Some(payload) = buf.get(GP_ANSWER_HEADER..GP_ANSWER_HEADER + size) else {
        return Ok(None);
    };
    let reply = GpReply {
        command,
        answer: GpAnswer::Ack(payload.to_vec()),
    };
    Ok(Some((reply, GP_ANSWER_HEADER + size)))
}

/// A refusal's reason code in words a person can act on.
pub fn gp_refusal(reason: i16) -> String {
    match reason {
        -1 => "it is busy, which usually means it is in the wrong mode or still streaming".into(),
        -2 => "it does not know that command".into(),
        -3 => "it gave up waiting".into(),
        -4 => "that cannot be done in the mode it is in".into(),
        -5 => "there is no memory card in it, or the card is empty".into(),
        -6 => "it could not write to its card".into(),
        -7 => "it could not read its card's list of files".into(),
        -9 => "its card is full".into(),
        -10 => "its battery is too low".into(),
        -11 => "it ran out of memory".into(),
        other => format!("reason {other}"),
    }
}

/// Encodes a `GPSOCKET` frame the way an answer is laid out, with a size before the payload
/// (`GPSOCKET` + type + mode + cmd + size + payload). The camera's acks look like this; a
/// request does not (see [`build_gpsocket_request`]).
pub fn build_gpsocket_frame(msg_type: u16, mode: u8, cmd: u8, payload: &[u8]) -> Vec<u8> {
    let payload_len = u16::try_from(payload.len()).unwrap_or(u16::MAX);
    let payload = &payload[..usize::from(payload_len)];
    let mut out = Vec::with_capacity(GP_ANSWER_HEADER + payload.len());
    out.extend_from_slice(GPSOCKET_MAGIC);
    out.extend_from_slice(&msg_type.to_le_bytes());
    out.push(mode);
    out.push(cmd);
    out.extend_from_slice(&payload_len.to_le_bytes());
    out.extend_from_slice(payload);
    out
}

/// Decodes a sized `GPSOCKET` frame into `(msg_type, mode, cmd, payload)`.
pub fn parse_gpsocket_frame(buf: &[u8]) -> Option<(u16, u8, u8, &[u8])> {
    if buf.len() < GP_ANSWER_HEADER || &buf[..8] != GPSOCKET_MAGIC {
        return None;
    }
    let msg_type = u16::from_le_bytes([buf[8], buf[9]]);
    let mode = buf[10];
    let cmd = buf[11];
    let len = u16::from_le_bytes([buf[12], buf[13]]) as usize;
    let payload = buf.get(GP_ANSWER_HEADER..GP_ANSWER_HEADER + len)?;
    Some((msg_type, mode, cmd, payload))
}

/// Reads more of `stream` into `pending`, waiting no longer than `deadline`. `who` names the
/// other end in the error ("the camera's control channel").
fn read_more(
    stream: &mut TcpStream,
    pending: &mut Vec<u8>,
    deadline: Instant,
    who: &str,
) -> Result<(), String> {
    let mut chunk = [0u8; 4096];
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(format!("{who} did not answer in time"));
        }
        let _ = stream.set_read_timeout(Some(left.min(Duration::from_millis(500))));
        match stream.read(&mut chunk) {
            Ok(0) => return Err(format!("{who} closed the connection")),
            Ok(n) => {
                pending.extend_from_slice(&chunk[..n]);
                return Ok(());
            }
            Err(e)
                if matches!(
                    e.kind(),
                    ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted
                ) => {}
            Err(e) => return Err(format!("{who}: {e}")),
        }
    }
}

/// Why the control channel gave no ack.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum AskError {
    /// The camera said no, with its reason code.
    Refused(i16),
    /// No usable answer came: nothing in time, a closed connection, or bytes that are not a
    /// `GPSOCKET` frame. The camera answers one app at a time, so this is also what a camera
    /// held by another app looks like.
    Silent(String),
}

/// The camera's control channel: one connection, held open for as long as the camera is in
/// use. Closing it makes the camera tear its stream down, and holding it is what keeps the
/// camera's access point from going to sleep.
pub(super) struct Control {
    stream: TcpStream,
    pending: Vec<u8>,
}

impl Control {
    pub(super) fn new(stream: TcpStream) -> Self {
        Self {
            stream,
            pending: Vec::new(),
        }
    }

    /// Sends `command` and waits for the camera's answer to it.
    pub(super) fn ask(
        &mut self,
        command: u16,
        payload: &[u8],
        deadline: Instant,
    ) -> Result<Vec<u8>, AskError> {
        self.send(command, payload)?;
        self.answer(command, deadline)
    }

    /// Sends `command`, whose answer is a run of chunks ended by an empty one, and gives each to
    /// `take` as it comes. The camera may say nothing for `patience` between two of them. An
    /// error from `take` ends it there, with the camera still sending.
    pub(super) fn ask_in_chunks(
        &mut self,
        command: u16,
        payload: &[u8],
        patience: Duration,
        take: &mut dyn FnMut(&[u8]) -> Result<(), String>,
    ) -> Result<(), AskError> {
        self.send(command, payload)?;
        loop {
            let chunk = self.answer(command, Instant::now() + patience)?;
            if chunk.is_empty() {
                return Ok(());
            }
            take(&chunk).map_err(AskError::Silent)?;
        }
    }

    fn send(&mut self, command: u16, payload: &[u8]) -> Result<(), AskError> {
        self.stream
            .write_all(&build_gpsocket_request(command, payload))
            .map_err(|e| AskError::Silent(format!("sending to it: {e}")))
    }

    /// Waits for the next answer to `command`. An answer to some other command is a leftover
    /// and is skipped.
    fn answer(&mut self, command: u16, deadline: Instant) -> Result<Vec<u8>, AskError> {
        loop {
            while let Some((reply, used)) =
                parse_gpsocket_reply(&self.pending).map_err(AskError::Silent)?
            {
                self.pending.drain(..used);
                if reply.command != command {
                    continue;
                }
                return match reply.answer {
                    GpAnswer::Ack(payload) => Ok(payload),
                    GpAnswer::Nak(reason) => Err(AskError::Refused(reason)),
                };
            }
            read_more(
                &mut self.stream,
                &mut self.pending,
                deadline,
                "the camera's control channel",
            )
            .map_err(AskError::Silent)?;
        }
    }

    /// From here on nothing waits on the control channel: [`Control::poke`] sends and
    /// [`Control::heard`] reads what has come, both at once.
    pub(super) fn stop_waiting(&mut self) {
        let _ = self.stream.set_nonblocking(true);
    }

    /// The other way round: [`Control::ask`] waits for its answers again.
    pub(super) fn wait_again(&mut self) {
        let _ = self.stream.set_nonblocking(false);
    }

    /// Asks for the camera's status without waiting for it. False once the channel is gone.
    pub(super) fn poke(&mut self) -> bool {
        self.tell(GP_GET_DEVICE_STATUS, &[])
    }

    /// Sends `command` without waiting for its answer, which [`Control::heard`] then has. False
    /// once the channel is gone.
    pub(super) fn tell(&mut self, command: u16, payload: &[u8]) -> bool {
        match self
            .stream
            .write_all(&build_gpsocket_request(command, payload))
        {
            Ok(()) => true,
            Err(e) => e.kind() == ErrorKind::WouldBlock,
        }
    }

    /// What the camera has answered since this was last asked. `Err` once the camera has closed the channel, sent malformed framing, exceeded the buffer cap, or it has failed.
    pub(super) fn heard(&mut self) -> Result<Vec<GpReply>, ()> {
        const MAX_PENDING_BYTES: usize = 128 * 1024;
        let mut chunk = [0u8; 1024];
        let mut replies = Vec::new();
        loop {
            loop {
                match parse_gpsocket_reply(&self.pending) {
                    Ok(Some((reply, used))) => {
                        self.pending.drain(..used);
                        replies.push(reply);
                    }
                    Ok(None) => break,
                    Err(_) => return Err(()),
                }
            }
            if self.pending.len() >= MAX_PENDING_BYTES {
                return Err(());
            }
            match self.stream.read(&mut chunk) {
                Ok(0) => return Err(()),
                Ok(n) => {
                    if self.pending.len().saturating_add(n) > MAX_PENDING_BYTES {
                        return Err(());
                    }
                    self.pending.extend_from_slice(&chunk[..n]);
                }
                Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {
                    return Ok(replies)
                }
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(_) => return Err(()),
            }
        }
    }
}

/// Parsed RTSP response status line and the headers the stream needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RtspResponse {
    /// Numeric RTSP status code (e.g. `200`, `453`).
    pub status: u16,
    /// Status reason phrase.
    pub reason: String,
    /// Parsed `Session` id (before any `;timeout=...` suffix).
    pub session: Option<String>,
    /// Server RTP UDP port parsed from `Transport: ...;server_port=A-B`.
    pub server_rtp_port: Option<u16>,
    /// The size of the body that follows the headers (`Content-Length`), 0 when there is none.
    pub content_length: usize,
    /// Optional `Location` header value (for `3xx` redirects).
    pub location: Option<String>,
}

/// Builds a CRLF-terminated RTSP request.
pub fn build_rtsp_request(
    method: &str,
    url: &str,
    cseq: u32,
    session: Option<&str>,
    transport: Option<&str>,
) -> String {
    let headers: Vec<(&str, &str)> = transport.map(|t| ("Transport", t)).into_iter().collect();
    build_rtsp_request_with(method, url, cseq, session, &headers)
}

/// [`build_rtsp_request`] with any further headers (`Accept`, `Range`, `Transport`).
/// Rejects embedded `\r`/`\n` in request components by stripping them so callers cannot inject
/// additional RTSP headers.
pub fn build_rtsp_request_with(
    method: &str,
    url: &str,
    cseq: u32,
    session: Option<&str>,
    headers: &[(&str, &str)],
) -> String {
    use std::fmt::Write as _;
    let clean = |s: &str| s.replace(['\r', '\n'], "");
    let mut out = format!(
        "{} {} RTSP/1.0\r\nCSeq: {cseq}\r\nUser-Agent: lumap-actioncam/1.0\r\n",
        clean(method),
        clean(url)
    );
    if let Some(sess) = session {
        let _ = write!(out, "Session: {}\r\n", clean(sess));
    }
    for (name, value) in headers {
        let _ = write!(out, "{}: {}\r\n", clean(name), clean(value));
    }
    out.push_str("\r\n");
    out
}

/// Parses the head of an RTSP response (`RTSP/1.0 200 OK ...` and its headers).
pub fn parse_rtsp_response(raw: &str) -> Result<RtspResponse, String> {
    let mut lines = raw.lines();
    let status_line = lines
        .next()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .ok_or_else(|| "empty RTSP response".to_string())?;
    let mut parts = status_line.splitn(3, ' ');
    let proto = parts.next().unwrap_or("");
    if !proto.starts_with("RTSP/") {
        return Err(format!("unexpected RTSP status line: {status_line:?}"));
    }
    let status: u16 = parts
        .next()
        .ok_or_else(|| format!("missing RTSP status code: {status_line:?}"))?
        .parse()
        .map_err(|_| format!("invalid RTSP status code in {status_line:?}"))?;
    let reason = parts.next().unwrap_or("").trim().to_string();

    let mut session = None;
    let mut server_rtp_port = None;
    let mut content_length = 0;
    let mut location = None;
    for line in lines {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            break;
        }
        let Some((name, value)) = trimmed.split_once(':') else {
            continue;
        };
        let value = value.trim();
        if name.eq_ignore_ascii_case("session") {
            let id = value.split(';').next().unwrap_or(value).trim();
            if !id.is_empty() {
                session = Some(id.to_string());
            }
        } else if name.eq_ignore_ascii_case("location") {
            if !value.is_empty() {
                location = Some(value.to_string());
            }
        } else if name.eq_ignore_ascii_case("content-length") {
            content_length = value.parse().unwrap_or(0);
        } else if name.eq_ignore_ascii_case("transport") {
            for item in value.split(';') {
                let item = item.trim();
                if let Some(ports) = item
                    .strip_prefix("server_port=")
                    .or_else(|| item.strip_prefix("SERVER_PORT="))
                {
                    let first = ports.split('-').next().unwrap_or(ports).trim();
                    if let Ok(port) = first.parse::<u16>() {
                        server_rtp_port = Some(port);
                    }
                }
            }
        }
    }

    Ok(RtspResponse {
        status,
        reason,
        session,
        server_rtp_port,
        content_length,
        location,
    })
}

/// The most a reply's body may claim to be: the camera's SDP is a few hundred bytes.
const MAX_RTSP_BODY: usize = 64 * 1024;

/// The camera's RTSP connection while the stream is being agreed.
pub(super) struct RtspConn {
    stream: TcpStream,
    pending: Vec<u8>,
    cseq: u32,
    session: Option<String>,
}

impl RtspConn {
    pub(super) fn new(stream: TcpStream) -> Self {
        Self {
            stream,
            pending: Vec::new(),
            cseq: 0,
            session: None,
        }
    }

    /// Sends one request and reads the whole reply, body and all. Returns the reply's head and
    /// its body (the SDP for a `DESCRIBE`). A `Session` the camera gives is kept and sent with
    /// every later request.
    pub(super) fn ask(
        &mut self,
        method: &str,
        url: &str,
        headers: &[(&str, &str)],
        deadline: Instant,
    ) -> Result<(RtspResponse, String), String> {
        self.cseq += 1;
        let request =
            build_rtsp_request_with(method, url, self.cseq, self.session.as_deref(), headers);
        self.stream
            .write_all(request.as_bytes())
            .map_err(|e| format!("sending {method}: {e}"))?;
        let who = "the camera";
        let head_end = loop {
            if let Some(at) = self.pending.windows(4).position(|w| w == b"\r\n\r\n") {
                break at;
            }
            if self.pending.len() > MAX_RTSP_BODY {
                return Err("what the camera sent is not an RTSP reply".to_string());
            }
            read_more(&mut self.stream, &mut self.pending, deadline, who)?;
        };
        let head = parse_rtsp_response(&String::from_utf8_lossy(&self.pending[..head_end]))?;
        let body_len = head.content_length.min(MAX_RTSP_BODY);
        let body_end = head_end + 4 + body_len;
        while self.pending.len() < body_end {
            read_more(&mut self.stream, &mut self.pending, deadline, who)?;
        }
        let body = String::from_utf8_lossy(&self.pending[head_end + 4..body_end]).into_owned();
        self.pending.drain(..body_end);
        if let Some(session) = &head.session {
            self.session = Some(session.clone());
        }
        Ok((head, body))
    }

    /// The connection, and the bytes already read past the last reply: after `PLAY` those are
    /// the start of the picture.
    pub(super) fn into_stream(self) -> (TcpStream, Vec<u8>) {
        (self.stream, self.pending)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    #[test]
    fn control_heard_rejects_malformed_magic_and_rtsp_strips_crlf() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            let (mut sock, _) = listener.accept().unwrap();
            let _ = sock.write_all(b"NOTGPXXX\x02\x00\x00\x01\x00\x00");
            let _ = sock.flush();
            std::thread::sleep(Duration::from_millis(200));
        });
        let stream = TcpStream::connect(addr).unwrap();
        let mut ctrl = Control::new(stream);
        let mut got_err = false;
        for _ in 0..20 {
            if ctrl.heard().is_err() {
                got_err = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        let _ = server.join();
        assert!(got_err, "malformed GPSOCKET magic must return Err");

        let req = build_rtsp_request_with(
            "DESCRIBE\r\nEvil: 1",
            "rtsp://cam/s\r\nInjected: 2",
            1,
            Some("abc\r\nX-S: 3"),
            &[("Accept\r\nK", "application/sdp\r\nV: 4")],
        );
        assert!(!req.contains("Evil: 1\r\n"));
        assert!(!req.contains("\r\nInjected: 2"));
        assert!(!req.contains("\r\nX-S: 3"));
        assert!(!req.contains("\r\nV: 4"));

        let oversized = vec![0u8; usize::from(u16::MAX) + 10];
        let frame = build_gpsocket_frame(2, 0, 1, &oversized);
        assert_eq!(frame.len(), 14 + usize::from(u16::MAX));
        assert_eq!(u16::from_le_bytes([frame[12], frame[13]]), u16::MAX);
    }
}
