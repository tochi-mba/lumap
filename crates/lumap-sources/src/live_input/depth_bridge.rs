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
/// Maximum accepted non-`LMDP` UDP OSC datagram size in bytes.
pub const MAX_OSC_PACKET_BYTES: usize = 4096;

const IO_POLL: Duration = Duration::from_millis(15);
const TCP_READ_TIMEOUT: Duration = Duration::from_millis(50);
const TCP_FRAME_DEADLINE: Duration = Duration::from_secs(2);
const TCP_IDLE_DEADLINE: Duration = Duration::from_secs(10);
const FRAME_MAGIC: [u8; 4] = *b"LMDP";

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
    workers: Vec<std::thread::JoinHandle<()>>,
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
        let mut workers = Vec::with_capacity(2);

        let tcp_inbox = Arc::clone(&inbox);
        let tcp_stop = Arc::clone(&stop);
        match std::thread::Builder::new()
            .name("lumap-depth-tcp".into())
            .spawn(move || run_tcp(&tcp, &tcp_inbox, &tcp_stop))
        {
            Ok(h) => workers.push(h),
            Err(e) => {
                stop.store(true, Ordering::Relaxed);
                return Err(e);
            }
        }

        let udp_inbox = Arc::clone(&inbox);
        let udp_stop = Arc::clone(&stop);
        match std::thread::Builder::new()
            .name("lumap-depth-udp".into())
            .spawn(move || run_udp(&udp, &udp_inbox, &udp_stop))
        {
            Ok(h) => workers.push(h),
            Err(e) => {
                stop.store(true, Ordering::Relaxed);
                for h in workers {
                    let _ = h.join();
                }
                return Err(e);
            }
        }

        Ok(Self {
            tcp_addr,
            udp_addr,
            inbox,
            stop,
            workers,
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
        super::kinect_camera::clear_color_frames();
    }
}

impl Drop for DepthBridgeReceiver {
    fn drop(&mut self) {
        self.stop();
        for worker in self.workers.drain(..) {
            let _ = worker.join();
        }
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

/// Puts an accepted TCP client stream back into blocking mode with a short read timeout.
/// Windows and macOS inherit non-blocking mode from the listener.
fn configure_accepted_stream(stream: &TcpStream) -> std::io::Result<()> {
    stream.set_nonblocking(false)?;
    stream.set_read_timeout(Some(TCP_READ_TIMEOUT))
}

fn read_tcp_client(mut stream: TcpStream, inbox: &Mutex<Inbox>, stop: &AtomicBool) {
    if let Err(e) = configure_accepted_stream(&stream) {
        log::debug!("depth TCP client setup failed: {e}");
        return;
    }
    let mut len_buf = [0u8; 4];
    while !stop.load(Ordering::Relaxed) {
        let Some(deadline) = read_exact_until_stop(&mut stream, &mut len_buf, stop, None, true)
        else {
            return;
        };
        let len = u32::from_le_bytes(len_buf) as usize;
        if len == 0 || len > MAX_TCP_FRAME_BYTES {
            log::debug!("rejecting oversized or empty TCP depth frame ({len} bytes)");
            return;
        }
        let payload = if len > MAX_OSC_PACKET_BYTES {
            let mut magic = [0u8; 4];
            if read_exact_until_stop(&mut stream, &mut magic, stop, Some(deadline), false).is_none()
            {
                return;
            }
            if magic != FRAME_MAGIC && magic != super::kinect_camera::COLOR_MAGIC {
                log::debug!("rejecting non-LMDP/LMCF large TCP frame ({len} bytes)");
                return;
            }
            let mut buf = vec![0u8; len];
            buf[..4].copy_from_slice(&magic);
            if read_exact_until_stop(&mut stream, &mut buf[4..], stop, Some(deadline), false)
                .is_none()
            {
                return;
            }
            buf
        } else {
            let mut buf = vec![0u8; len];
            if read_exact_until_stop(&mut stream, &mut buf, stop, Some(deadline), false).is_none() {
                return;
            }
            buf
        };
        if payload.starts_with(&super::kinect_camera::COLOR_MAGIC) {
            if let Some((model, frame)) = super::kinect_camera::decode_color_frame(&payload) {
                super::kinect_camera::publish_color_frame(model, frame);
            }
            continue;
        }
        inbox
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push_frame(payload);
    }
}

fn read_exact_until_stop(
    stream: &mut TcpStream,
    dst: &mut [u8],
    stop: &AtomicBool,
    deadline: Option<Instant>,
    wait_for_first_byte: bool,
) -> Option<Instant> {
    read_exact_until_stop_with_idle(
        stream,
        dst,
        stop,
        deadline,
        wait_for_first_byte,
        TCP_IDLE_DEADLINE,
    )
}

fn read_exact_until_stop_with_idle(
    stream: &mut TcpStream,
    mut dst: &mut [u8],
    stop: &AtomicBool,
    mut deadline: Option<Instant>,
    wait_for_first_byte: bool,
    idle_timeout: Duration,
) -> Option<Instant> {
    let mut read_any = !wait_for_first_byte;
    let idle_limit =
        (wait_for_first_byte && deadline.is_none()).then(|| Instant::now() + idle_timeout);
    while !dst.is_empty() {
        if stop.load(Ordering::Relaxed) {
            return None;
        }
        if let Some(limit) = deadline {
            if Instant::now() >= limit {
                log::debug!("depth TCP frame read exceeded {TCP_FRAME_DEADLINE:?} deadline");
                return None;
            }
        } else if let Some(limit) = idle_limit {
            if !read_any && Instant::now() >= limit {
                log::debug!("depth TCP client idle for {idle_timeout:?}; disconnecting");
                return None;
            }
        }
        match stream.read(dst) {
            Ok(0) => return None,
            Ok(n) => {
                if !read_any {
                    read_any = true;
                    if deadline.is_none() {
                        deadline = Some(Instant::now() + TCP_FRAME_DEADLINE);
                    }
                }
                dst = &mut dst[n..];
            }
            Err(e) if matches!(e.kind(), ErrorKind::Interrupted | ErrorKind::TimedOut) => {}
            Err(e) if e.kind() == ErrorKind::WouldBlock => std::thread::sleep(IO_POLL),
            Err(_) => return None,
        }
    }
    Some(deadline.unwrap_or_else(|| Instant::now() + TCP_FRAME_DEADLINE))
}

fn run_udp(socket: &UdpSocket, inbox: &Mutex<Inbox>, stop: &AtomicBool) {
    let mut buf = vec![0u8; 65_536];
    while !stop.load(Ordering::Relaxed) {
        match socket.recv_from(&mut buf) {
            Ok((n, _)) if n > 0 => {
                let slice = &buf[..n];
                let is_lmdp = slice.starts_with(&FRAME_MAGIC);
                if !is_lmdp && n > MAX_OSC_PACKET_BYTES {
                    log::debug!("dropping oversized non-LMDP UDP datagram ({n} bytes)");
                    continue;
                }
                let pkt = slice.to_vec();
                let mut guard = inbox.lock().unwrap_or_else(PoisonError::into_inner);
                if is_lmdp {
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

    #[test]
    fn accepted_tcp_stream_is_blocking_with_read_timeout() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let addr = listener.local_addr().unwrap();
        let _client = TcpStream::connect(addr).unwrap();
        let deadline = Instant::now() + Duration::from_secs(2);
        let mut server = loop {
            match listener.accept() {
                Ok((s, _)) => break s,
                Err(e) if e.kind() == ErrorKind::WouldBlock && Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(5));
                }
                Err(e) => panic!("accept failed: {e}"),
            }
        };
        configure_accepted_stream(&server).unwrap();
        assert!(server.read_timeout().unwrap().is_some());
        let started = Instant::now();
        let mut byte = [0u8; 1];
        let err = server.read(&mut byte).unwrap_err();
        let elapsed = started.elapsed();
        assert!(
            matches!(err.kind(), ErrorKind::TimedOut | ErrorKind::WouldBlock),
            "unexpected error kind: {err:?}"
        );
        assert!(
            elapsed >= Duration::from_millis(30),
            "accepted stream did not block for read timeout (returned in {elapsed:?})"
        );
    }

    #[test]
    fn partial_tcp_header_and_frame_across_pause_stay_aligned() {
        let rx = DepthBridgeReceiver::start(0, 0).unwrap();
        let mut stream = TcpStream::connect(rx.tcp_addr()).unwrap();
        let mut frame = b"LMDP".to_vec();
        frame.extend((0u8..=200).cycle().take(1024));
        let len_bytes = (frame.len() as u32).to_le_bytes();
        let mid = frame.len() / 2;

        // Split header across a 50 ms pause, then split payload across another 50 ms pause.
        stream.write_all(&len_bytes[..2]).unwrap();
        stream.flush().unwrap();
        std::thread::sleep(Duration::from_millis(50));
        stream.write_all(&len_bytes[2..]).unwrap();
        stream.write_all(&frame[..mid]).unwrap();
        stream.flush().unwrap();
        std::thread::sleep(Duration::from_millis(50));
        stream.write_all(&frame[mid..]).unwrap();
        stream.flush().unwrap();

        let deadline = Instant::now() + Duration::from_secs(3);
        let mut frames = Vec::new();
        while Instant::now() < deadline && frames.is_empty() {
            if let Some(got) = rx.poll().latest_frame {
                frames.push(got);
            } else {
                std::thread::sleep(Duration::from_millis(10));
            }
        }
        assert_eq!(frames.len(), 1);
        assert_eq!(frames[0], frame);
    }

    #[test]
    fn rejects_large_non_lmdp_tcp_frame_and_oversized_non_lmdp_udp() {
        let rx = DepthBridgeReceiver::start(0, 0).unwrap();
        let mut stream = TcpStream::connect(rx.tcp_addr()).unwrap();
        let big_len = (MAX_OSC_PACKET_BYTES + 128) as u32;
        stream.write_all(&big_len.to_le_bytes()).unwrap();
        stream.write_all(b"NOPE").unwrap();
        stream.flush().unwrap();

        let udp = UdpSocket::bind("127.0.0.1:0").unwrap();
        let junk = vec![b'x'; MAX_OSC_PACKET_BYTES + 1];
        udp.send_to(&junk, rx.udp_addr()).unwrap();
        std::thread::sleep(Duration::from_millis(60));
        let poll = rx.poll();
        assert!(poll.latest_frame.is_none());
        assert!(poll.osc_packets.is_empty());
    }

    #[test]
    fn idle_zero_byte_tcp_peer_disconnects_after_timeout() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let _client = TcpStream::connect(addr).unwrap();
        let (mut server, _) = listener.accept().unwrap();
        configure_accepted_stream(&server).unwrap();

        let stop = AtomicBool::new(false);
        let mut len_buf = [0u8; 4];
        let started = Instant::now();
        let result = read_exact_until_stop_with_idle(
            &mut server,
            &mut len_buf,
            &stop,
            None,
            true,
            Duration::from_millis(80),
        );
        let elapsed = started.elapsed();
        assert!(result.is_none());
        assert!(elapsed >= Duration::from_millis(60), "{elapsed:?}");
        assert!(elapsed < Duration::from_secs(2), "{elapsed:?}");
    }
}
