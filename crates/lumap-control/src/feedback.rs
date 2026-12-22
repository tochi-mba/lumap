//! OSC feedback: every parameter change is echoed to a controller so its faders follow.

use lumap_core::params::{ParamPatch, ParamValue};
use rosc::{OscMessage, OscPacket, OscType};
use std::cell::Cell;
use std::io::ErrorKind;
use std::net::{IpAddr, SocketAddr, ToSocketAddrs, UdpSocket};
use std::time::{Duration, Instant};

/// How long an answer to "is that address this computer's?" is kept while values are sent or the
/// OSC card is drawn: both happen many times a second, and a network that changes is noticed this
/// soon.
pub const ANSWER_KEPT: Duration = Duration::from_millis(250);

/// Whether what is sent to an address comes back to lumap.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComesBack {
    /// It is another computer's, or another port than lumap's own.
    No,
    /// It arrives on lumap's own port.
    Yes,
    /// It is lumap's own port number, and the system could not say whose address it is.
    Unknown,
}

/// Whether a packet sent to `target` can arrive on this computer: a loopback address in any
/// spelling, the unspecified one, a multicast group (a sender hears its own), everybody on the
/// network, or an address one of this computer's networks has at this moment, a VPN's and an
/// IPv6 one included.
///
/// The operating system is asked by opening a socket on the address, which it allows only for
/// its own. Nothing is sent, no name is looked up and nothing waits, unlike the list of
/// networks in `platform.rs`, which runs a system tool and knows IPv4 only.
fn reaches_this_computer(target: SocketAddr) -> ComesBack {
    let ip = target.ip().to_canonical();
    let everybody = matches!(ip, IpAddr::V4(v4) if v4.is_broadcast());
    if ip.is_loopback() || ip.is_unspecified() || ip.is_multicast() || everybody {
        return ComesBack::Yes;
    }
    // An IPv6 address keeps its scope: a link-local one means nothing without it.
    let mut here = match ip {
        IpAddr::V4(_) => SocketAddr::new(ip, 0),
        IpAddr::V6(_) => target,
    };
    here.set_port(0);
    whose(UdpSocket::bind(here).map(drop))
}

/// What opening a socket on an address says about it. Only "that address is not available" means
/// another computer's; any other failure (no sockets left, a rule against it) says nothing.
fn whose(opened: std::io::Result<()>) -> ComesBack {
    match opened {
        Ok(()) => ComesBack::Yes,
        Err(e) if e.kind() == ErrorKind::AddrNotAvailable => ComesBack::No,
        Err(_) => ComesBack::Unknown,
    }
}

/// Whether what is sent to `target` comes back to lumap, which listens on `own_port` (`None`:
/// it does not listen). Another port of this computer is another app's, and is fine.
#[must_use]
pub fn comes_back(target: SocketAddr, own_port: Option<u16>) -> ComesBack {
    if own_port == Some(target.port()) {
        reaches_this_computer(target)
    } else {
        ComesBack::No
    }
}

/// Sends parameter values to one OSC destination.
#[derive(Debug)]
pub struct OscFeedback {
    socket: UdpSocket,
    target: SocketAddr,
    /// The port lumap itself listens on: nothing is sent there on this computer.
    own_port: Option<u16>,
    /// When [`Self::comes_back`] last asked, and the answer.
    answer: Cell<Option<(Instant, ComesBack)>>,
}

impl OscFeedback {
    /// Creates a sender to `target` (for example `192.168.1.20:9001`).
    pub fn new(target: impl ToSocketAddrs) -> std::io::Result<Self> {
        let target = target
            .to_socket_addrs()?
            .next()
            .ok_or_else(|| std::io::Error::other("no address"))?;
        let socket = UdpSocket::bind(if target.is_ipv4() {
            "0.0.0.0:0"
        } else {
            "[::]:0"
        })?;
        Ok(Self {
            socket,
            target,
            own_port: None,
            answer: Cell::new(None),
        })
    }

    /// Says which port lumap listens on now (`None`: it does not listen), so this never sends
    /// to it.
    pub fn keep_off(&mut self, own_port: Option<u16>) {
        if self.own_port != own_port {
            self.own_port = own_port;
            self.answer.set(None);
        }
    }

    /// Whether nothing is sent now, because it would come straight back to lumap or may.
    #[must_use]
    pub fn held_back(&self) -> bool {
        self.comes_back() != ComesBack::No
    }

    /// Whether what is sent now comes straight back to lumap: OSC was started on the target's
    /// port, or the target's address has become this computer's.
    #[must_use]
    pub fn comes_back(&self) -> ComesBack {
        if self.own_port != Some(self.target.port()) {
            return ComesBack::No;
        }
        let now = Instant::now();
        if let Some((at, back)) = self.answer.get() {
            if now.saturating_duration_since(at) < ANSWER_KEPT {
                return back;
            }
        }
        let back = comes_back(self.target, self.own_port);
        self.answer.set(Some((now, back)));
        back
    }

    /// Destination.
    pub fn target(&self) -> SocketAddr {
        self.target
    }

    /// Encodes and sends one patch. Errors are logged, never fatal: feedback must not stop a show.
    pub fn send(&self, patch: &ParamPatch) {
        self.send_message(&patch.address.to_string(), vec![to_osc(&patch.value)]);
    }

    /// Encodes and sends an arbitrary OSC message with float arguments. Errors are logged, never fatal.
    pub fn send_floats(&self, addr: &str, values: &[f32]) {
        self.send_message(addr, values.iter().copied().map(OscType::Float).collect());
    }

    /// Encodes and sends a sentence and a count, as a string and an int: what lumap answers a
    /// message it refused with. Errors are logged, never fatal.
    pub fn send_text_and_count(&self, addr: &str, text: &str, count: i32) {
        self.send_message(
            addr,
            vec![OscType::String(text.to_string()), OscType::Int(count)],
        );
    }

    /// Encodes and sends an arbitrary OSC message with multiple arguments. Errors are logged,
    /// never fatal. Every other way to send ends here, so this is where lumap's own port is
    /// refused.
    pub fn send_message(&self, addr: &str, args: Vec<OscType>) {
        if self.held_back() {
            return;
        }
        let packet = OscPacket::Message(OscMessage {
            addr: addr.to_string(),
            args,
        });
        match rosc::encoder::encode(&packet) {
            Ok(bytes) => {
                if let Err(e) = self.socket.send_to(&bytes, self.target) {
                    log::debug!("OSC feedback to {}: {e}", self.target);
                }
            }
            Err(e) => log::debug!("OSC feedback encode: {e}"),
        }
    }
}

/// Parameter value as an OSC argument.
pub fn to_osc(v: &ParamValue) -> OscType {
    match v {
        ParamValue::Bool(b) => OscType::Bool(*b),
        ParamValue::Number(n) => OscType::Float(*n as f32),
        ParamValue::Text(t) => OscType::String(t.clone()),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::params::ParamAddress;

    #[test]
    fn echoes_patches_over_loopback() {
        let receiver = UdpSocket::bind("127.0.0.1:0").unwrap();
        receiver
            .set_read_timeout(Some(std::time::Duration::from_secs(5)))
            .unwrap();
        let fb = OscFeedback::new(receiver.local_addr().unwrap()).unwrap();
        assert_eq!(fb.target(), receiver.local_addr().unwrap());
        fb.send(&ParamPatch {
            address: ParamAddress::parse("/show/master").unwrap(),
            value: ParamValue::Number(0.5),
        });
        let mut buf = [0u8; 512];
        let (n, _) = receiver.recv_from(&mut buf).unwrap();
        let (_, packet) = rosc::decoder::decode_udp(&buf[..n]).unwrap();
        let OscPacket::Message(m) = packet else {
            panic!()
        };
        assert_eq!(m.addr, "/show/master");
        assert_eq!(m.args, vec![OscType::Float(0.5)]);
        assert_eq!(to_osc(&ParamValue::Bool(true)), OscType::Bool(true));
        assert_eq!(
            to_osc(&ParamValue::Text("x".into())),
            OscType::String("x".into())
        );
        assert!(OscFeedback::new("not an address").is_err());
    }

    #[test]
    fn every_spelling_of_this_computer_comes_back_on_lumaps_own_port_only() {
        for own in [
            "127.0.0.1:9000",
            "127.0.0.2:9000",
            "0.0.0.0:9000",
            "[::1]:9000",
            "[::]:9000",
            "[::ffff:127.0.0.1]:9000",
            "224.0.0.1:9000",
            "[ff02::1]:9000",
            "255.255.255.255:9000",
        ] {
            let target: SocketAddr = own.parse().unwrap();
            assert_eq!(comes_back(target, Some(9000)), ComesBack::Yes, "{own}");
            assert_eq!(comes_back(target, Some(9001)), ComesBack::No, "{own}");
            assert_eq!(comes_back(target, None), ComesBack::No, "{own}, deaf");
        }
        // An address set aside for examples: no computer has it.
        let far = "192.0.2.7:9000".parse().unwrap();
        assert_eq!(comes_back(far, Some(9000)), ComesBack::No);
        // This machine's own address on its network, when it has one.
        if let Some(ip) = crate::web::lan_ip() {
            let at = |port| comes_back(SocketAddr::new(ip, port), Some(9000));
            assert_eq!(at(9000), ComesBack::Yes, "{ip}");
            assert_eq!(at(9001), ComesBack::No, "{ip}");
        }
    }

    #[test]
    fn only_an_address_that_is_not_available_is_another_computers() {
        assert_eq!(whose(Ok(())), ComesBack::Yes);
        let failed = |kind: ErrorKind| whose(Err(kind.into()));
        assert_eq!(failed(ErrorKind::AddrNotAvailable), ComesBack::No);
        for kind in [
            ErrorKind::PermissionDenied,
            ErrorKind::AddrInUse,
            ErrorKind::InvalidInput,
            ErrorKind::Other,
        ] {
            assert_eq!(failed(kind), ComesBack::Unknown, "{kind:?}");
        }
    }

    #[test]
    fn nothing_is_sent_to_lumaps_own_port_and_sending_goes_on_when_it_is_no_longer() {
        let receiver = UdpSocket::bind("127.0.0.1:0").unwrap();
        receiver
            .set_read_timeout(Some(Duration::from_millis(300)))
            .unwrap();
        let port = receiver.local_addr().unwrap().port();
        let mut fb = OscFeedback::new(("127.0.0.1", port)).unwrap();
        let mut buf = [0u8; 512];
        fb.keep_off(Some(port));
        assert!(fb.held_back());
        fb.send_floats("/show/master", &[0.5]);
        fb.send_text_and_count("/lumap/error", "no", 1);
        assert!(receiver.recv_from(&mut buf).is_err(), "nothing came");
        // lumap moves to another port: the target is somebody else's again.
        fb.keep_off(Some(port.wrapping_add(1)));
        assert!(!fb.held_back());
        receiver
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        fb.send_floats("/show/master", &[0.5]);
        assert!(receiver.recv_from(&mut buf).is_ok());
    }
}
