//! OS-agnostic localhost TCP/UDP receiver for external depth masks and bridge OSC packets.
//!
//! Accepts:
//! - TCP stream on `127.0.0.1:<tcp_port>`: `[u32 LE payload_len][LMDP binary frame bytes]`
//!   (supports full `640x480` Kinect v1 and `512x424` Kinect v2 depth + silhouette frames).
//! - UDP datagrams on `127.0.0.1:<udp_port>`: small `LMDP` frames or `/lumap/bridge/...` OSC packets.

use std::collections::VecDeque;
use std::io::{ErrorKind, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// Default localhost TCP port for binary depth/silhouette frames.
pub const DEFAULT_DEPTH_TCP_PORT: u16 = 9470;
/// Default localhost UDP port for `/lumap/bridge/...` OSC and compact frames.
pub const DEFAULT_BRIDGE_UDP_PORT: u16 = 9471;
/// Hard ceiling on a single framed TCP depth message (8 MiB + header slack).
pub const MAX_TCP_FRAME_BYTES: usize = 8 * 1024 * 1024 + 64;
/// Maximum queued OSC datagrams before oldest messages are dropped.
pub const MAX_QUEUED_PACKETS: usize = 256;

const IO_POLL: Duration = Duration::from_millis(15);

/// Drained bridge payloads returned by [`DepthBridgeReceiver::poll`].
#[derive(Debug, Clone, Default)]
pub struct BridgePoll {
    /// Newest raw `LMDP` binary frame bytes since the previous poll, if any.
    pub latest_frame: Option<Vec<u8>>,
    /// Raw OSC datagrams received since the previous poll, oldest first.
    pub osc_packets: Vec<Vec<u8>>,
    /// Monotonic timestamp of the most recent packet received on either socket.
    pub last_arrival: Option<Instant>,
}

#[derive(Default)]
struct Inbox {
    latest_frame: Option<Vec<u8>>,
    osc_packets: VecDeque<Vec<u8>>,
    last_arrival: Option<Instant>,
}

impl Inbox {
    fn push_frame(&mut self, bytes: Vec<u8>) {
        self.latest_frame = Some(bytes);
        self.last_arrival = Some(Instant::now());
    }

    fn push_osc(&mut self, bytes: Vec<u8>) {
        if self.osc_packets.len() >= MAX_QUEUED_PACKETS {
            self.osc_packets.pop_front();
        }
        self.osc_packets.push_back(bytes);
        self.last_arrival = Some(Instant::now());
    }

    fn drain(&mut self) -> BridgePoll {
        BridgePoll {
            latest_frame: self.latest_frame.take(),
            osc_packets: self.osc_packets.drain(..).collect(),
            last_arrival: self.last_arrival,
        }
    }
}

/// Non-blocking localhost receiver for an external depth/body sensor sidecar.
pub struct DepthBridgeReceiver {
    tcp_addr: SocketAddr,
    udp_addr: SocketAddr,
    inbox: Arc<Mutex<Inbox>>,
    stop: Arc<AtomicBool>,
}

impl DepthBridgeReceiver {
    /// Binds localhost TCP (`127.0.0.1:tcp_port`) and UDP (`127.0.0.1:udp_port`) listeners.
    /// Pass `0` for either port to let the OS assign an ephemeral free port.
    pub fn start(tcp_port: u16, udp_port: u16) -> std::io::Result<Self> {
        let tcp = TcpListener::bind(("127.0.0.1", tcp_port))?;
        tcp.set_nonblocking(true)?;
        let tcp_addr = tcp.local_addr()?;

        let udp = UdpSocket::bind(("127.0.0.1", udp_port))?;
        udp.set_read_timeout(Some(IO_POLL))?;
        let udp_addr = udp.local_addr()?;

        let inbox = Arc::new(Mutex::new(Inbox::default()));
        let stop = Arc::new(AtomicBool::new(false));

        let tcp_inbox = Arc::clone(&inbox);
        let tcp_stop = Arc::clone(&stop);
        let _ = std::thread::Builder::new()
            .name("lumap-depth-tcp".into())
            .spawn(move || run_tcp(&tcp, &tcp_inbox, &tcp_stop));

        let udp_inbox = Arc::clone(&inbox);
        let udp_stop = Arc::clone(&stop);
        let _ = std::thread::Builder::new()
            .name("lumap-depth-udp".into())
            .spawn(move || run_udp(&udp, &udp_inbox, &udp_stop));

        Ok(Self {
            tcp_addr,
            udp_addr,
            inbox,
            stop,
        })
    }

    /// Bound localhost TCP endpoint (`[u32 LE len][LMDP frame]`).
    #[must_use]
    pub const fn tcp_addr(&self) -> SocketAddr {
        self.tcp_addr
    }

    /// Bound localhost UDP endpoint (OSC or compact `LMDP` packets).
    #[must_use]
    pub const fn udp_addr(&self) -> SocketAddr {
        self.udp_addr
    }

    /// Drains any newly arrived depth frame and OSC packets without blocking.
    #[must_use]
    pub fn poll(&self) -> BridgePoll {
        self.inbox
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .drain()
    }

    /// Signals background listener threads to stop.
    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

impl Drop for DepthBridgeReceiver {
    fn drop(&mut self) {
        self.stop();
    }
}

fn run_tcp(listener: &TcpListener, inbox: &Mutex<Inbox>, stop: &AtomicBool) {
    while !stop.load(Ordering::Relaxed) {
        match listener.accept() {
            Ok((stream, _)) => read_tcp_client(stream, inbox, stop),
            Err(e) if e.kind() == ErrorKind::WouldBlock => std::thread::sleep(IO_POLL),
            Err(e) => {
                log::debug!("depth TCP accept stopped: {e}");
                std::thread::sleep(IO_POLL);
            }
        }
    }
}

fn read_tcp_client(mut stream: TcpStream, inbox: &Mutex<Inbox>, stop: &AtomicBool) {
    let _ = stream.set_read_timeout(Some(Duration::from_millis(50)));
    let mut len_buf = [0u8; 4];
    while !stop.load(Ordering::Relaxed) {
        match stream.read_exact(&mut len_buf) {
            Ok(()) => {}
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => continue,
            Err(_) => return,
        }
        let len = u32::from_le_bytes(len_buf) as usize;
        if len == 0 || len > MAX_TCP_FRAME_BYTES {
            log::debug!("rejecting oversized or empty TCP depth frame ({len} bytes)");
            return;
        }
        let mut payload = vec![0u8; len];
        if !read_exact_until_stop(&mut stream, &mut payload, stop) {
            return;
        }
        inbox
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push_frame(payload);
    }
}

fn read_exact_until_stop(stream: &mut TcpStream, mut dst: &mut [u8], stop: &AtomicBool) -> bool {
    while !dst.is_empty() {
        if stop.load(Ordering::Relaxed) {
            return false;
        }
        match stream.read(dst) {
            Ok(0) => return false,
            Ok(n) => dst = &mut dst[n..],
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
            Err(_) => return false,
        }
    }
    true
}

fn run_udp(socket: &UdpSocket, inbox: &Mutex<Inbox>, stop: &AtomicBool) {
    let mut buf = vec![0u8; 65_536];
    while !stop.load(Ordering::Relaxed) {
        match socket.recv_from(&mut buf) {
            Ok((n, _)) if n > 0 => {
                let pkt = buf[..n].to_vec();
                let mut guard = inbox.lock().unwrap_or_else(PoisonError::into_inner);
                if pkt.starts_with(b"LMDP") {
                    guard.push_frame(pkt);
                } else {
                    guard.push_osc(pkt);
                }
            }
            Ok(_) => {}
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
            Err(e) => {
                log::debug!("depth UDP receive error: {e}");
                std::thread::sleep(IO_POLL);
            }
        }
    }
}

/// Sends a single length-prefixed `LMDP` binary frame over localhost TCP.
pub fn send_tcp_frame(addr: SocketAddr, frame_bytes: &[u8]) -> std::io::Result<()> {
    let len = u32::try_from(frame_bytes.len())
        .map_err(|_| std::io::Error::new(ErrorKind::InvalidInput, "frame too large"))?;
    let mut stream = TcpStream::connect(addr)?;
    stream.write_all(&len.to_le_bytes())?;
    stream.write_all(frame_bytes)?;
    stream.flush()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn receives_large_tcp_frame_and_udp_osc_over_localhost() {
        let rx = DepthBridgeReceiver::start(0, 0).unwrap();

        // Simulate Kinect v1 640x480 payload (~307 KiB) over TCP.
        let mut big = b"LMDP".to_vec();
        big.resize(32 + 640 * 480, 128);
        send_tcp_frame(rx.tcp_addr(), &big).unwrap();

        // Send a UDP OSC packet.
        let udp = UdpSocket::bind("127.0.0.1:0").unwrap();
        udp.send_to(b"/lumap/bridge/ping\0\0,\0\0\0", rx.udp_addr())
            .unwrap();

        let deadline = Instant::now() + Duration::from_secs(3);
        let mut got_frame = None;
        let mut got_osc = Vec::new();
        while Instant::now() < deadline && (got_frame.is_none() || got_osc.is_empty()) {
            let poll = rx.poll();
            if poll.latest_frame.is_some() {
                got_frame = poll.latest_frame;
            }
            got_osc.extend(poll.osc_packets);
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(got_frame.unwrap().len(), big.len());
        assert_eq!(got_osc.len(), 1);
    }

    #[test]
    fn rejects_oversized_tcp_frame_header_without_panicking() {
        let rx = DepthBridgeReceiver::start(0, 0).unwrap();
        let mut stream = TcpStream::connect(rx.tcp_addr()).unwrap();
        let bogus_len = (MAX_TCP_FRAME_BYTES as u32) + 100;
        stream.write_all(&bogus_len.to_le_bytes()).unwrap();
        stream.flush().unwrap();
        std::thread::sleep(Duration::from_millis(40));
        let poll = rx.poll();
        assert!(poll.latest_frame.is_none());
    }
}
