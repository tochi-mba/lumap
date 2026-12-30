//! Remote control: OSC in and out, MIDI in, and a phone web remote.
//!
//! An OSC message `/surface/wall/opacity 0.5` becomes a [`ParamPatch`] for the same address,
//! so anything that speaks OSC (`TouchOSC`, `QLab`, Max, a show controller) drives the same
//! parameters the editor and the tests use. Translation is a pure function; the UDP server is
//! a thin thread around it.

#![forbid(unsafe_code)]

pub mod feedback;
pub mod hand_over;
pub mod http_client;
pub mod lab;
pub mod mcp;
pub mod mcp_config;
pub mod mcp_make;
pub mod mcp_preview;
pub mod mcp_tools;
pub mod midi;
pub mod platform;
pub mod web;
pub mod webhook;

use lumap_core::params::{ParamAddress, ParamPatch, ParamValue};
use rosc::{OscPacket, OscType};
use std::collections::{HashMap, VecDeque};
use std::net::{IpAddr, SocketAddr, ToSocketAddrs, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// Errors from the control server.
#[derive(Debug, thiserror::Error)]
pub enum ControlError {
    /// The UDP socket could not be bound.
    #[error("cannot bind OSC socket on {0}: {1}")]
    Bind(String, std::io::Error),
}

/// Converts one OSC argument into a parameter value.
///
/// Numbers of every width map to [`ParamValue::Number`]; strings and bools map to their
/// kinds; blobs, colours, MIDI, times and nested arrays are not meaningful here and return
/// `None`.
pub fn value_from_osc(arg: &OscType) -> Option<ParamValue> {
    match arg {
        OscType::Int(i) => Some(ParamValue::Number(f64::from(*i))),
        OscType::Float(f) => f.is_finite().then(|| ParamValue::Number(f64::from(*f))),
        OscType::Long(l) => Some(ParamValue::Number(*l as f64)),
        OscType::Double(d) => d.is_finite().then_some(ParamValue::Number(*d)),
        OscType::Bool(b) => Some(ParamValue::Bool(*b)),
        OscType::String(s) => Some(ParamValue::Text(s.clone())),
        OscType::Char(c) => Some(ParamValue::Text(c.to_string())),
        OscType::Nil => Some(ParamValue::Bool(false)),
        OscType::Inf => Some(ParamValue::Bool(true)),
        _ => None,
    }
}

/// Flattens a packet (message or nested bundle) into parameter patches.
///
/// A message with no arguments is treated as a trigger and becomes `true`, so a bare
/// `/show/blackout` from a button works. Messages whose address is not a valid parameter path
/// or whose first argument is unusable are skipped.
pub fn translate(packet: &OscPacket) -> Vec<ParamPatch> {
    let mut out = Vec::new();
    collect(packet, 0, &mut out);
    out
}

const MAX_BUNDLE_DEPTH: usize = 8;

/// The deepest a datagram may nest bundles inside bundles before it is refused undecoded.
///
/// `rosc` decodes a bundle by recursing into each element with no limit of its own, so a
/// datagram of bundles inside bundles (20 bytes a level, about 3,000 levels in 64 KiB) would
/// overflow the OSC thread's stack and end the app before [`translate`] could cap anything.
/// No controller nests more than a few levels, and [`translate`] ignores anything deeper than
/// 8 anyway, so 32 refuses nothing a real controller sends.
pub const MAX_DATAGRAM_BUNDLE_DEPTH: usize = 32;

const BUNDLE_TAG: &[u8; 8] = b"#bundle\0";

/// Decodes one received datagram into parameter patches, the way the receive loop does.
///
/// A datagram whose bundles nest deeper than [`MAX_DATAGRAM_BUNDLE_DEPTH`] is refused before
/// `rosc` sees it.
///
/// # Errors
///
/// The datagram nests too deep, or is not OSC.
pub fn patches_from_datagram(bytes: &[u8]) -> Result<Vec<ParamPatch>, rosc::OscError> {
    if !bundles_nest_within(bytes, 1) {
        return Err(rosc::OscError::BadBundle(format!(
            "bundles nested deeper than {MAX_DATAGRAM_BUNDLE_DEPTH}"
        )));
    }
    let (_, packet) = rosc::decoder::decode_udp(bytes)?;
    Ok(translate(&packet))
}

/// Walks the bundle framing exactly as `rosc` reads it (tag, 8-byte time tag, then elements of a
/// big-endian `u32` size and that many bytes), without decoding a message. `level` is the
/// nesting `packet` would be at; the walk itself recurses at most
/// [`MAX_DATAGRAM_BUNDLE_DEPTH`] deep. An element `rosc` would refuse for its size ends the walk
/// there, because `rosc` stops at it without recursing into it.
fn bundles_nest_within(packet: &[u8], level: usize) -> bool {
    if !packet.starts_with(BUNDLE_TAG) {
        return true;
    }
    if level > MAX_DATAGRAM_BUNDLE_DEPTH {
        return false;
    }
    let mut rest = packet.get(16..).unwrap_or_default();
    while let Some((size, tail)) = rest.split_first_chunk::<4>() {
        let size = u32::from_be_bytes(*size) as usize;
        let Some(element) = tail.get(..size) else {
            return true;
        };
        if !bundles_nest_within(element, level + 1) {
            return false;
        }
        rest = &tail[size..];
    }
    true
}

fn collect(packet: &OscPacket, depth: usize, out: &mut Vec<ParamPatch>) {
    if depth > MAX_BUNDLE_DEPTH {
        return;
    }
    match packet {
        OscPacket::Bundle(b) => b.content.iter().for_each(|p| collect(p, depth + 1, out)),
        OscPacket::Message(m) => {
            let Ok(address) = ParamAddress::parse(&m.addr) else {
                log::debug!("ignoring OSC message with unusable address {:?}", m.addr);
                return;
            };
            let value = match m.args.first() {
                None => ParamValue::Bool(true),
                // Some senders bang a cue with a Nil argument: that is a press, as a bare
                // message is, never the 0 of a button let go. Elsewhere Nil keeps meaning off.
                Some(OscType::Nil) if is_cue_command(&address) => ParamValue::Bool(true),
                Some(arg) => {
                    let Some(v) = value_from_osc(arg) else {
                        log::debug!(
                            "ignoring OSC message {:?} with unsupported argument",
                            m.addr
                        );
                        return;
                    };
                    v
                }
            };
            out.push(ParamPatch { address, value });
        }
    }
}

/// True for the cue transport's addresses (`/cue/go`, `/cue/<id>/go`, `/cue/back`...), where a
/// message is a press.
fn is_cue_command(address: &ParamAddress) -> bool {
    address.segments().first().is_some_and(|s| s == "cue")
}

type Repaint = Box<dyn Fn() + Send + Sync>;

/// A listener wakes the editor after enqueueing input, even when the scene is still.
#[derive(Clone, Default)]
pub struct InputWake(Arc<std::sync::OnceLock<Repaint>>);

impl std::fmt::Debug for InputWake {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("InputWake")
    }
}

impl InputWake {
    /// Attach once per listener. Subsequent frames leave the original callback in place.
    pub fn attach(&self, make: impl FnOnce() -> Box<dyn Fn() + Send + Sync>) {
        self.0.get_or_init(make);
    }

    fn notify(&self) {
        if let Some(wake) = self.0.get() {
            wake();
        }
    }
}

/// A valid OSC parameter patch along with the UDP address it came from.
#[derive(Debug, Clone, PartialEq)]
pub struct OscIncoming {
    /// Decoded parameter patch.
    pub patch: ParamPatch,
    /// Sender's UDP address, used for `/lumap/error` replies.
    pub from: SocketAddr,
}

/// One item decoded from an incoming OSC UDP packet.
#[derive(Debug, Clone, PartialEq)]
pub enum OscRecv {
    /// A valid parameter patch.
    Patch(OscIncoming),
    /// A message whose address or first argument could not be accepted.
    Invalid {
        /// Sender's UDP address.
        from: SocketAddr,
        /// Plain-English reason suitable for the status bar and `/lumap/error`.
        reason: String,
    },
}

const MAX_OSC_QUEUE: usize = 8192;
const MAX_MSGS_PER_DATAGRAM: usize = 256;
const MAX_INVALID_ADDR_CHARS: usize = 128;

fn is_priority_osc(item: &OscRecv) -> bool {
    match item {
        OscRecv::Patch(inc) => inc
            .patch
            .address
            .segments()
            .first()
            .is_some_and(|s| s == "show" || s == "cue"),
        OscRecv::Invalid { .. } => false,
    }
}

#[derive(Debug, Default)]
struct OscInbox {
    queue: VecDeque<OscRecv>,
    closed: bool,
}

fn push_osc_item(inbox: &Mutex<OscInbox>, wake: &Condvar, item: OscRecv) -> bool {
    let mut guard = inbox.lock().unwrap_or_else(PoisonError::into_inner);
    if guard.closed {
        return false;
    }
    if guard.queue.len() >= MAX_OSC_QUEUE {
        if let Some(evict_at) = guard.queue.iter().position(|x| !is_priority_osc(x)) {
            guard.queue.remove(evict_at);
        } else if is_priority_osc(&item) {
            guard.queue.pop_front();
        } else {
            return true;
        }
    }
    guard.queue.push_back(item);
    wake.notify_all();
    true
}

fn collect_checked(
    packet: &OscPacket,
    depth: usize,
    from: SocketAddr,
    out: &mut Vec<OscRecv>,
    saw_invalid: &mut bool,
) {
    if depth > MAX_BUNDLE_DEPTH || out.len() >= MAX_MSGS_PER_DATAGRAM {
        return;
    }
    match packet {
        OscPacket::Bundle(b) => {
            for p in &b.content {
                if out.len() >= MAX_MSGS_PER_DATAGRAM {
                    break;
                }
                collect_checked(p, depth + 1, from, out, saw_invalid);
            }
        }
        OscPacket::Message(m) => {
            let Ok(address) = ParamAddress::parse(&m.addr) else {
                let short_addr: String = m.addr.chars().take(MAX_INVALID_ADDR_CHARS).collect();
                log::debug!("ignoring OSC message with unusable address {short_addr:?}");
                if !*saw_invalid {
                    *saw_invalid = true;
                    out.push(OscRecv::Invalid {
                        from,
                        reason: format!("{short_addr} is not an address lumap knows"),
                    });
                }
                return;
            };
            let value = match m.args.first() {
                None => ParamValue::Bool(true),
                // Some senders bang a cue with a Nil argument: that is a press, as a bare
                // message is, never the 0 of a button let go. Elsewhere Nil keeps meaning off.
                Some(OscType::Nil) if is_cue_command(&address) => ParamValue::Bool(true),
                Some(arg) => {
                    let Some(v) = value_from_osc(arg) else {
                        log::debug!(
                            "ignoring OSC message {:?} with unsupported argument",
                            m.addr
                        );
                        if !*saw_invalid {
                            *saw_invalid = true;
                            out.push(OscRecv::Invalid {
                                from,
                                reason: format!("{address} received an unsupported OSC value"),
                            });
                        }
                        return;
                    };
                    v
                }
            };
            out.push(OscRecv::Patch(OscIncoming {
                patch: ParamPatch { address, value },
                from,
            }));
        }
    }
}

/// Decodes one received datagram into [`OscRecv`] items, keeping sender addresses and reporting
/// at most one unusable address or argument per datagram.
///
/// # Errors
///
/// The datagram nests bundles deeper than [`MAX_DATAGRAM_BUNDLE_DEPTH`], or is not valid OSC.
pub fn recv_from_datagram(bytes: &[u8], from: SocketAddr) -> Result<Vec<OscRecv>, rosc::OscError> {
    if !bundles_nest_within(bytes, 1) {
        return Err(rosc::OscError::BadBundle(format!(
            "bundles nested deeper than {MAX_DATAGRAM_BUNDLE_DEPTH}"
        )));
    }
    let (_, packet) = rosc::decoder::decode_udp(bytes)?;
    let mut out = Vec::new();
    let mut saw_invalid = false;
    collect_checked(&packet, 0, from, &mut out, &mut saw_invalid);
    Ok(out)
}

const OSC_ERR_PER_IP_WINDOW: Duration = Duration::from_secs(1);
const OSC_ERR_GLOBAL_MAX_PER_SEC: usize = 4;
const OSC_ERR_MAX_TRACKED_IPS: usize = 256;

#[derive(Debug, Default)]
struct OscErrorLimiter {
    per_ip: HashMap<IpAddr, Instant>,
    global: VecDeque<Instant>,
}

impl OscErrorLimiter {
    fn allow(&mut self, ip: IpAddr, now: Instant) -> bool {
        if !is_osc_reply_safe_ip(ip) {
            return false;
        }
        while self
            .global
            .front()
            .is_some_and(|t| now.saturating_duration_since(*t) >= OSC_ERR_PER_IP_WINDOW)
        {
            self.global.pop_front();
        }
        if self.global.len() >= OSC_ERR_GLOBAL_MAX_PER_SEC {
            return false;
        }
        self.per_ip
            .retain(|_, t| now.saturating_duration_since(*t) < OSC_ERR_PER_IP_WINDOW);
        if self
            .per_ip
            .get(&ip)
            .is_some_and(|t| now.saturating_duration_since(*t) < OSC_ERR_PER_IP_WINDOW)
        {
            return false;
        }
        if self.per_ip.len() >= OSC_ERR_MAX_TRACKED_IPS {
            return false;
        }
        self.per_ip.insert(ip, now);
        self.global.push_back(now);
        true
    }
}

fn is_osc_reply_safe_ip(ip: IpAddr) -> bool {
    if lumap_core::crypto::is_metadata_ip(ip) {
        return false;
    }
    match ip {
        IpAddr::V4(v4) => {
            !v4.is_unspecified() && (v4.is_loopback() || v4.is_private() || v4.is_link_local())
        }
        IpAddr::V6(v6) => {
            if let Some(mapped) = v6.to_ipv4_mapped() {
                return is_osc_reply_safe_ip(IpAddr::V4(mapped));
            }
            if v6.is_unspecified() {
                return false;
            }
            let first = v6.segments()[0];
            v6.is_loopback() || (first & 0xfe00) == 0xfc00 || (first & 0xffc0) == 0xfe80
        }
    }
}

/// Receives OSC over UDP on a background thread and hands out patches.
#[derive(Debug)]
pub struct OscServer {
    /// Repaint signal for pending input.
    pub wake: InputWake,
    local_addr: SocketAddr,
    send_socket: UdpSocket,
    error_limiter: Mutex<OscErrorLimiter>,
    inbox: Arc<(Mutex<OscInbox>, Condvar)>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl OscServer {
    /// Binds `addr` (for example `0.0.0.0:9000`) and starts listening.
    pub fn bind(addr: impl ToSocketAddrs + std::fmt::Debug) -> Result<Self, ControlError> {
        let shown = format!("{addr:?}");
        let socket = UdpSocket::bind(addr).map_err(|e| ControlError::Bind(shown.clone(), e))?;
        socket
            .set_read_timeout(Some(Duration::from_millis(100)))
            .map_err(|e| ControlError::Bind(shown.clone(), e))?;
        let local_addr = socket
            .local_addr()
            .map_err(|e| ControlError::Bind(shown.clone(), e))?;
        let send_socket = socket
            .try_clone()
            .map_err(|e| ControlError::Bind(shown, e))?;
        let inbox = Arc::new((Mutex::new(OscInbox::default()), Condvar::new()));
        let rx_inbox = Arc::clone(&inbox);
        let stop = Arc::new(AtomicBool::new(false));
        let wake = InputWake::default();
        let signal = wake.clone();
        let stop_flag = Arc::clone(&stop);
        let thread = std::thread::Builder::new()
            .name("lumap-osc".into())
            .spawn(move || {
                let mut buf = vec![0u8; 65_536];
                while !stop_flag.load(Ordering::Relaxed) {
                    match socket.recv_from(&mut buf) {
                        Ok((len, from)) => match recv_from_datagram(&buf[..len], from) {
                            Ok(items) => {
                                for item in items.into_iter().take(MAX_MSGS_PER_DATAGRAM) {
                                    if !push_osc_item(&rx_inbox.0, &rx_inbox.1, item) {
                                        return;
                                    }
                                    signal.notify();
                                }
                            }
                            Err(e) => log::debug!("bad OSC packet from {from}: {e}"),
                        },
                        Err(e)
                            if matches!(
                                e.kind(),
                                std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                            ) => {}
                        Err(e) => {
                            log::warn!("OSC socket error: {e}");
                            std::thread::sleep(Duration::from_millis(50));
                        }
                    }
                }
            })
            .map_err(|e| ControlError::Bind("thread".into(), e))?;
        log::info!("OSC listening on {local_addr}");
        Ok(Self {
            wake,
            local_addr,
            send_socket,
            error_limiter: Mutex::new(OscErrorLimiter::default()),
            inbox,
            stop,
            thread: Some(thread),
        })
    }

    /// Address the server is bound to; useful when port `0` was requested.
    pub fn local_addr(&self) -> SocketAddr {
        self.local_addr
    }

    /// Sends `/lumap/error <message>` back to `to` over the listening UDP socket, rate-limited
    /// to 1 reply/s per IP and 4/s globally, and only to loopback, RFC1918, ULA, or link-local peers.
    pub fn send_error(&self, to: SocketAddr, message: &str) {
        let allowed = self
            .error_limiter
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .allow(to.ip(), Instant::now());
        if !allowed {
            return;
        }
        let packet = OscPacket::Message(rosc::OscMessage {
            addr: "/lumap/error".to_string(),
            args: vec![OscType::String(message.to_string())],
        });
        match rosc::encoder::encode(&packet) {
            Ok(bytes) => {
                if let Err(e) = self.send_socket.send_to(&bytes, to) {
                    log::debug!("OSC error reply to {to}: {e}");
                }
            }
            Err(e) => log::debug!("OSC error reply encode: {e}"),
        }
    }

    /// Takes every incoming item (patches and invalid messages) received since the last call.
    pub fn drain_incoming(&self) -> Vec<OscRecv> {
        self.inbox
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .queue
            .drain(..)
            .collect()
    }

    /// Takes every valid patch received since the last call.
    pub fn drain(&self) -> Vec<ParamPatch> {
        self.drain_incoming()
            .into_iter()
            .filter_map(|item| match item {
                OscRecv::Patch(p) => Some(p.patch),
                OscRecv::Invalid { .. } => None,
            })
            .collect()
    }

    /// Blocks up to `timeout` for the next valid patch.
    pub fn recv_timeout(&self, timeout: Duration) -> Option<ParamPatch> {
        let deadline = Instant::now() + timeout;
        let mut guard = self.inbox.0.lock().unwrap_or_else(PoisonError::into_inner);
        loop {
            while let Some(item) = guard.queue.pop_front() {
                if let OscRecv::Patch(p) = item {
                    return Some(p.patch);
                }
            }
            if guard.closed {
                return None;
            }
            let left = deadline.checked_duration_since(Instant::now())?;
            let (next, _) = self
                .inbox
                .1
                .wait_timeout(guard, left)
                .unwrap_or_else(PoisonError::into_inner);
            guard = next;
        }
    }
}

impl Drop for OscServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        {
            let mut guard = self.inbox.0.lock().unwrap_or_else(PoisonError::into_inner);
            guard.closed = true;
            self.inbox.1.notify_all();
        }
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;
    use rosc::{OscBundle, OscMessage, OscTime};

    fn msg(addr: &str, args: Vec<OscType>) -> OscPacket {
        OscPacket::Message(OscMessage {
            addr: addr.into(),
            args,
        })
    }

    #[test]
    fn values_convert() {
        assert_eq!(
            value_from_osc(&OscType::Int(3)),
            Some(ParamValue::Number(3.0))
        );
        assert_eq!(
            value_from_osc(&OscType::Float(0.5)),
            Some(ParamValue::Number(0.5))
        );
        assert_eq!(
            value_from_osc(&OscType::Long(7)),
            Some(ParamValue::Number(7.0))
        );
        assert_eq!(
            value_from_osc(&OscType::Double(1.25)),
            Some(ParamValue::Number(1.25))
        );
        assert_eq!(
            value_from_osc(&OscType::Bool(true)),
            Some(ParamValue::Bool(true))
        );
        assert_eq!(
            value_from_osc(&OscType::String("x".into())),
            Some(ParamValue::Text("x".into()))
        );
        assert_eq!(
            value_from_osc(&OscType::Char('c')),
            Some(ParamValue::Text("c".into()))
        );
        assert_eq!(value_from_osc(&OscType::Nil), Some(ParamValue::Bool(false)));
        assert_eq!(value_from_osc(&OscType::Inf), Some(ParamValue::Bool(true)));
        assert_eq!(value_from_osc(&OscType::Blob(vec![1])), None);
        assert_eq!(
            value_from_osc(&OscType::Time(OscTime {
                seconds: 0,
                fractional: 0
            })),
            None
        );
    }

    #[test]
    fn translate_messages_and_bundles() {
        let patches = translate(&msg("/surface/wall/opacity", vec![OscType::Float(0.5)]));
        assert_eq!(patches.len(), 1);
        assert_eq!(patches[0].address.to_string(), "/surface/wall/opacity");
        assert_eq!(patches[0].value, ParamValue::Number(0.5));

        let trigger = translate(&msg("/show/blackout", vec![]));
        assert_eq!(trigger[0].value, ParamValue::Bool(true));

        // A Nil bang on a cue command is a press, not the 0 of a release, by name too.
        for addr in ["/cue/go", "/cue/intro/go", "/cue/back"] {
            let bang = translate(&msg(addr, vec![OscType::Nil]));
            assert_eq!(bang[0].value, ParamValue::Bool(true), "{addr}");
        }
        // Elsewhere Nil keeps its meaning: off.
        let off = translate(&msg("/show/blackout", vec![OscType::Nil]));
        assert_eq!(off[0].value, ParamValue::Bool(false));

        assert!(translate(&msg("bad address", vec![OscType::Int(1)])).is_empty());
        assert!(translate(&msg("/x", vec![OscType::Blob(vec![])])).is_empty());

        let bundle = OscPacket::Bundle(OscBundle {
            timetag: OscTime {
                seconds: 0,
                fractional: 0,
            },
            content: vec![
                msg("/a", vec![OscType::Int(1)]),
                OscPacket::Bundle(OscBundle {
                    timetag: OscTime {
                        seconds: 0,
                        fractional: 0,
                    },
                    content: vec![msg(
                        "/b",
                        vec![OscType::String("s".into()), OscType::Int(9)],
                    )],
                }),
            ],
        });
        let patches = translate(&bundle);
        assert_eq!(
            patches
                .iter()
                .map(|p| p.address.to_string())
                .collect::<Vec<_>>(),
            ["/a", "/b"]
        );
        assert_eq!(
            patches[1].value,
            ParamValue::Text("s".into()),
            "only the first argument counts"
        );
    }

    /// `levels` bundles, each holding the next, the innermost holding `/show/master 0.5`.
    fn nested_bundle_bytes(levels: usize) -> Vec<u8> {
        let mut packet =
            rosc::encoder::encode(&msg("/show/master", vec![OscType::Float(0.5)])).unwrap();
        for _ in 0..levels {
            let mut outer = BUNDLE_TAG.to_vec();
            outer.extend_from_slice(&[0, 0, 0, 0, 0, 0, 0, 1]);
            outer.extend_from_slice(&u32::try_from(packet.len()).unwrap().to_be_bytes());
            outer.extend_from_slice(&packet);
            packet = outer;
        }
        packet
    }

    #[test]
    fn a_datagram_of_deeply_nested_bundles_is_refused_before_decoding() {
        // About what fits in one datagram: decoding it would overflow the stack and end the
        // test process, so reaching the assertion at all shows rosc never saw it.
        let deep = nested_bundle_bytes(3_000);
        assert!(deep.len() < 65_536);
        let err = patches_from_datagram(&deep).unwrap_err();
        assert!(err.to_string().contains("nested deeper than 32"), "{err}");

        // One past the limit is refused; at the limit it decodes. (Messages deeper than 8 are
        // ignored by `translate`, so the limit's own packet carries nothing.)
        assert!(
            patches_from_datagram(&nested_bundle_bytes(MAX_DATAGRAM_BUNDLE_DEPTH + 1)).is_err()
        );
        assert_eq!(
            patches_from_datagram(&nested_bundle_bytes(MAX_DATAGRAM_BUNDLE_DEPTH)).unwrap(),
            Vec::new()
        );

        // What a controller sends: a plain message, a bundle, a bundle in a bundle, and a flat
        // bundle of many bundles side by side (a flat count of the tag would refuse this one).
        for bytes in [
            nested_bundle_bytes(0),
            nested_bundle_bytes(1),
            nested_bundle_bytes(3),
        ] {
            let got = patches_from_datagram(&bytes).unwrap();
            assert_eq!(got.len(), 1);
            assert_eq!(got[0].address.to_string(), "/show/master");
        }
        let time = OscTime {
            seconds: 0,
            fractional: 1,
        };
        let one = OscPacket::Bundle(OscBundle {
            timetag: time,
            content: vec![msg("/show/master", vec![OscType::Float(0.5)])],
        });
        let wide = OscPacket::Bundle(OscBundle {
            timetag: time,
            content: vec![one; 100],
        });
        let got = patches_from_datagram(&rosc::encoder::encode(&wide).unwrap()).unwrap();
        assert_eq!(got.len(), 100);

        // A size that runs past the end is left to rosc, and does not loop or panic here.
        let mut short = nested_bundle_bytes(1);
        short[16..20].copy_from_slice(&u32::MAX.to_be_bytes());
        assert!(patches_from_datagram(&short).unwrap_or_default().is_empty());
    }

    #[test]
    fn server_survives_a_datagram_of_deeply_nested_bundles() {
        let server = OscServer::bind("127.0.0.1:0").unwrap();
        let client = UdpSocket::bind("127.0.0.1:0").unwrap();
        // Some systems (macOS) refuse to send a datagram this big; they get a smaller one that
        // is still far deeper than the limit.
        if client
            .send_to(&nested_bundle_bytes(3_000), server.local_addr())
            .is_err()
        {
            client
                .send_to(&nested_bundle_bytes(400), server.local_addr())
                .unwrap();
        }
        client
            .send_to(&nested_bundle_bytes(2), server.local_addr())
            .unwrap();
        let got = server.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(got.address.to_string(), "/show/master");
    }

    #[test]
    fn server_receives_real_packets() {
        let server = OscServer::bind("127.0.0.1:0").unwrap();
        let addr = server.local_addr();
        assert_ne!(addr.port(), 0);
        assert!(server.drain().is_empty());
        let client = UdpSocket::bind("127.0.0.1:0").unwrap();
        let packet =
            rosc::encoder::encode(&msg("/show/master", vec![OscType::Float(0.25)])).unwrap();
        client.send_to(&packet, addr).unwrap();
        let got = server.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(got.address.to_string(), "/show/master");
        assert_eq!(got.value, ParamValue::Number(0.25));
        // Garbage is ignored and does not kill the thread.
        client.send_to(b"\x00\x01garbage", addr).unwrap();
        client.send_to(&packet, addr).unwrap();
        assert!(server.recv_timeout(Duration::from_secs(5)).is_some());
        client.send_to(&packet, addr).unwrap();
        client.send_to(&packet, addr).unwrap();
        std::thread::sleep(Duration::from_millis(200));
        assert_eq!(server.drain().len(), 2);
        assert!(server.recv_timeout(Duration::from_millis(10)).is_none());
        drop(server);
    }

    #[test]
    fn bind_failure_is_reported() {
        let first = OscServer::bind("127.0.0.1:0").unwrap();
        let err = OscServer::bind("256.256.256.256:1").unwrap_err();
        assert!(err.to_string().contains("cannot bind OSC socket"));
        // Binding the same port twice fails on every platform we support.
        let dup = OscServer::bind(first.local_addr());
        assert!(dup.is_err() || cfg!(target_os = "windows"));
    }

    #[test]
    fn invalid_256_message_bundle_emits_at_most_one_error_and_send_error_is_rate_limited() {
        let bundle = OscPacket::Bundle(OscBundle {
            timetag: OscTime {
                seconds: 0,
                fractional: 1,
            },
            content: (0..256)
                .map(|i| msg(&format!("/bad addr {i}"), vec![OscType::Int(i)]))
                .collect(),
        });
        let bytes = rosc::encoder::encode(&bundle).unwrap();
        let from: SocketAddr = "127.0.0.1:9999".parse().unwrap();
        let items = recv_from_datagram(&bytes, from).unwrap();
        let invalid_count = items
            .iter()
            .filter(|i| matches!(i, OscRecv::Invalid { .. }))
            .count();
        assert_eq!(invalid_count, 1);

        let mut limiter = OscErrorLimiter::default();
        let now = Instant::now();
        let pub_ip: IpAddr = "8.8.8.8".parse().unwrap();
        assert!(!limiter.allow(pub_ip, now));
        let ip1: IpAddr = "192.168.1.1".parse().unwrap();
        assert!(limiter.allow(ip1, now));
        assert!(!limiter.allow(ip1, now + Duration::from_millis(500)));
        for last in 2..=4u8 {
            assert!(limiter.allow(IpAddr::V4(std::net::Ipv4Addr::new(192, 168, 1, last)), now));
        }
        assert!(!limiter.allow("192.168.1.5".parse().unwrap(), now));
        assert!(limiter.allow(ip1, now + Duration::from_secs(2)));
    }
}
