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
pub mod mcp_preview;
pub mod mcp_tools;
pub mod midi;
pub mod platform;
pub mod web;
pub mod webhook;

use lumap_core::params::{ParamAddress, ParamPatch, ParamValue};
use rosc::{OscPacket, OscType};
use std::net::{SocketAddr, ToSocketAddrs, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;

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
    translate_noting(packet).0
}

/// An OSC message lumap could not use, said in a sentence for whoever sent it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OscRefusal {
    /// The address the message named; empty when the packet could not be read at all.
    pub address: String,
    /// Why, as a whole sentence that starts with the address.
    pub why: String,
}

/// [`translate`], and with it every message that was skipped and why.
pub fn translate_noting(packet: &OscPacket) -> (Vec<ParamPatch>, Vec<OscRefusal>) {
    let mut out = Vec::new();
    let mut refused = Vec::new();
    collect(packet, 0, &mut out, &mut refused);
    (out, refused)
}

/// The most refusals kept for the app between two frames; past this they are only logged.
pub const REFUSALS_KEPT: usize = 256;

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
    read_datagram(bytes).map(|(patches, _)| patches)
}

/// [`patches_from_datagram`], and with the patches every message in it that was skipped.
///
/// # Errors
///
/// The datagram nests too deep, or is not OSC.
pub fn read_datagram(bytes: &[u8]) -> Result<(Vec<ParamPatch>, Vec<OscRefusal>), rosc::OscError> {
    if !bundles_nest_within(bytes, 1) {
        return Err(rosc::OscError::BadBundle(format!(
            "bundles nested deeper than {MAX_DATAGRAM_BUNDLE_DEPTH}"
        )));
    }
    let (_, packet) = rosc::decoder::decode_udp(bytes)?;
    Ok(translate_noting(&packet))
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

fn collect(
    packet: &OscPacket,
    depth: usize,
    out: &mut Vec<ParamPatch>,
    refused: &mut Vec<OscRefusal>,
) {
    if depth > MAX_BUNDLE_DEPTH {
        return;
    }
    match packet {
        OscPacket::Bundle(b) => b
            .content
            .iter()
            .for_each(|p| collect(p, depth + 1, out, refused)),
        OscPacket::Message(m) => {
            let Ok(address) = ParamAddress::parse(&m.addr) else {
                log::debug!("ignoring OSC message with unusable address {:?}", m.addr);
                refused.push(OscRefusal {
                    address: m.addr.clone(),
                    why: format!("{:?} is not an address lumap can read", m.addr),
                });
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
                        refused.push(OscRefusal {
                            address: m.addr.clone(),
                            why: format!(
                                "{} was sent a value lumap cannot use: send a number, text, or \
                                 on or off",
                                m.addr
                            ),
                        });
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

/// Receives OSC over UDP on a background thread and hands out patches.
#[derive(Debug)]
pub struct OscServer {
    /// Repaint signal for pending input.
    pub wake: InputWake,
    local_addr: SocketAddr,
    rx: Receiver<ParamPatch>,
    refused: Receiver<OscRefusal>,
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
            .map_err(|e| ControlError::Bind(shown, e))?;
        let (tx, rx) = mpsc::channel();
        let (said_no, refused) = mpsc::sync_channel(REFUSALS_KEPT);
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
                        Ok((len, from)) => match read_datagram(&buf[..len]) {
                            Ok((patches, skipped)) => {
                                // Full means nobody is taking them: the log has them already.
                                for refusal in skipped {
                                    let _ = said_no.try_send(refusal);
                                    signal.notify();
                                }
                                for patch in patches {
                                    if tx.send(patch).is_err() {
                                        return;
                                    }
                                    signal.notify();
                                }
                            }
                            Err(e) => {
                                log::debug!("bad OSC packet from {from}: {e}");
                                let _ = said_no.try_send(OscRefusal {
                                    address: String::new(),
                                    why: "A packet that is not OSC was thrown away".into(),
                                });
                                signal.notify();
                            }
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
            rx,
            refused,
            stop,
            thread: Some(thread),
        })
    }

    /// Address the server is bound to; useful when port `0` was requested.
    pub fn local_addr(&self) -> SocketAddr {
        self.local_addr
    }

    /// Takes every patch received since the last call.
    pub fn drain(&self) -> Vec<ParamPatch> {
        let mut out = Vec::new();
        loop {
            match self.rx.try_recv() {
                Ok(p) => out.push(p),
                Err(TryRecvError::Empty | TryRecvError::Disconnected) => return out,
            }
        }
    }

    /// Takes every message refused since the last call: an address that cannot be read, a
    /// value that is not a number, text or on/off, a packet that is not OSC.
    pub fn drain_refused(&self) -> Vec<OscRefusal> {
        self.refused.try_iter().take(REFUSALS_KEPT).collect()
    }

    /// Blocks up to `timeout` for the next patch.
    pub fn recv_timeout(&self, timeout: Duration) -> Option<ParamPatch> {
        self.rx.recv_timeout(timeout).ok()
    }
}

impl Drop for OscServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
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
    fn what_the_server_cannot_use_is_handed_over_with_a_sentence() {
        let server = OscServer::bind("127.0.0.1:0").unwrap();
        let client = UdpSocket::bind("127.0.0.1:0").unwrap();
        let send = |packet: &OscPacket| {
            client
                .send_to(&rosc::encoder::encode(packet).unwrap(), server.local_addr())
                .unwrap();
        };
        send(&msg("/show/master", vec![OscType::Blob(vec![1, 2])]));
        send(&msg("/show//master", vec![OscType::Float(0.5)]));
        send(&msg("/show/master", vec![OscType::Float(f32::NAN)]));
        client
            .send_to(b"\x00\x01garbage", server.local_addr())
            .unwrap();
        // The good one sent last says the four before it were read.
        send(&msg("/show/master", vec![OscType::Float(0.5)]));
        assert!(server.recv_timeout(Duration::from_secs(5)).is_some());
        let refused = server.drain_refused();
        assert_eq!(refused.len(), 4, "{refused:?}");
        assert_eq!(refused[0].address, "/show/master");
        assert!(refused[0].why.starts_with("/show/master was sent a value"));
        assert!(refused[1].why.contains("is not an address lumap can read"));
        assert!(refused[2].why.starts_with("/show/master was sent a value"));
        assert_eq!(refused[3].address, "");
        assert!(refused[3].why.contains("not OSC"));
        assert!(
            server.drain_refused().is_empty(),
            "each is handed over once"
        );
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
}
