//! Keep slow phone uploads out of the editor and limit outstanding reads per peer.
//!
//! A request must arrive whole within [`Deadlines::request`], so a phone that trickles its
//! bytes cannot hold one of the server's few workers. An upload the server has accepted
//! ([`Gate::begin_upload`]) is held to a deadline that moves while its bytes keep coming
//! instead: it is cut off after [`Deadlines::idle`] with nothing, or after
//! [`Deadlines::upload`] in all, and at most [`Deadlines::uploads`] arrive at once, so the
//! other workers keep answering everybody else.
use super::send_http_text;
use std::collections::{HashMap, HashSet};
use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime};
use tiny_http::Request;

const RELAY_MAGIC: [u8; 4] = *b"LMP1";
const RELAY_HEADER_LEN: usize = 21;
const NIC_CACHE_TTL: Duration = Duration::from_secs(5);
const MAX_TRACKED_PHONES: usize = 64;

/// How long the phone gate lets a request take.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Deadlines {
    /// A request, head and body, must have arrived within this.
    pub(super) request: Duration,
    /// An accepted upload is cut off when no byte has come for this long.
    pub(super) idle: Duration,
    /// No upload may take longer than this in all.
    pub(super) upload: Duration,
    /// At most this many uploads arrive at once. The server answers on four workers; this
    /// leaves the rest to everybody else.
    pub(super) uploads: usize,
}

impl Default for Deadlines {
    fn default() -> Self {
        Self {
            request: Duration::from_secs(5),
            idle: Duration::from_secs(20),
            // A 250 MB film at 1.5 Mbit/s, the worst Wi-Fi worth waiting for.
            upload: Duration::from_mins(25),
            uploads: 2,
        }
    }
}

/// How many external devices reached the remote server and when the latest request arrived.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RemoteContact {
    /// Distinct non-self phone IP addresses seen since the server started.
    pub phones: usize,
    /// When the latest non-self request arrived.
    pub last_at: SystemTime,
}

/// Encodes the real peer IP into a fixed 21-byte prefix header for the loopback TLS relay.
pub(super) fn encode_relay_header(ip: IpAddr) -> [u8; RELAY_HEADER_LEN] {
    let mut buf = [0u8; RELAY_HEADER_LEN];
    buf[..4].copy_from_slice(&RELAY_MAGIC);
    match ip {
        IpAddr::V4(v4) => {
            buf[4] = 4;
            buf[5..9].copy_from_slice(&v4.octets());
        }
        IpAddr::V6(v6) => {
            buf[4] = 6;
            buf[5..21].copy_from_slice(&v6.octets());
        }
    }
    buf
}

/// Decodes a 21-byte loopback TLS relay prefix header into the real peer IP address.
pub(super) fn decode_relay_header(buf: &[u8; RELAY_HEADER_LEN]) -> Option<IpAddr> {
    if buf[..4] != RELAY_MAGIC {
        return None;
    }
    match buf[4] {
        4 => {
            let v4: [u8; 4] = buf[5..9].try_into().ok()?;
            Some(IpAddr::V4(Ipv4Addr::from(v4)))
        }
        6 => {
            let v6: [u8; 16] = buf[5..21].try_into().ok()?;
            Some(IpAddr::V6(Ipv6Addr::from(v6)))
        }
        _ => None,
    }
}

// tiny_http owns its sockets and drains even a refused request when dropping it.
// Keep a shutdown handle outside the parser so an incomplete body cannot pin a worker.
struct Connection {
    phone: TcpStream,
    upstream: TcpStream,
    /// When the request now arriving began, if one is.
    since: Option<Instant>,
    /// When its latest byte came.
    last_byte: Instant,
    /// The request is an accepted upload ([`Gate::begin_upload`]).
    upload: bool,
    ip: IpAddr,
}

impl Connection {
    /// True when the request now arriving has had longer than `d` allows.
    fn overdue(&self, d: &Deadlines) -> bool {
        self.since.is_some_and(|t| {
            if self.upload {
                t.elapsed() >= d.upload || self.last_byte.elapsed() >= d.idle
            } else {
                t.elapsed() >= d.request
            }
        })
    }
}

#[derive(Default)]
struct ContactState {
    phones: HashSet<IpAddr>,
    last_at: Option<SystemTime>,
    cached_self_ips: Vec<IpAddr>,
    nics_refreshed: Option<Instant>,
}

#[derive(Default)]
pub(super) struct GateInner {
    connections: Mutex<HashMap<SocketAddr, Connection>>,
    contact: Mutex<ContactState>,
    deadlines: Mutex<Deadlines>,
}

#[derive(Clone, Default)]
pub(super) struct Gate(Arc<GateInner>);

impl Gate {
    pub(super) fn listen(
        &self,
        port: u16,
        upstream: u16,
        stop: Arc<AtomicBool>,
    ) -> Result<(SocketAddr, u16, JoinHandle<()>), String> {
        let public = TcpListener::bind(("0.0.0.0", port)).map_err(|e| e.to_string())?;
        let addr = public.local_addr().map_err(|e| e.to_string())?;
        public.set_nonblocking(true).map_err(|e| e.to_string())?;
        let tls_relay = TcpListener::bind(("127.0.0.1", 0)).map_err(|e| e.to_string())?;
        let relay_port = tls_relay.local_addr().map_err(|e| e.to_string())?.port();
        tls_relay.set_nonblocking(true).map_err(|e| e.to_string())?;
        let gate = self.clone();
        let thread = std::thread::Builder::new()
            .name("lumap-phone-gate".into())
            .spawn(move || {
                while !stop.load(Ordering::Acquire) {
                    gate.expire(false);
                    let mut accepted = false;
                    while let Ok((phone, peer)) = public.accept() {
                        accepted = true;
                        let _ = gate.connect_with_ip(phone, peer.ip(), upstream);
                    }
                    while let Ok((stream, _)) = tls_relay.accept() {
                        accepted = true;
                        if stop.load(Ordering::Acquire) {
                            break;
                        }
                        let g = gate.clone();
                        let _ = std::thread::Builder::new()
                            .name("phone-tls-in".into())
                            .spawn(move || {
                                let _ = g.accept_tls_relay(stream, upstream);
                            });
                    }
                    if !accepted && !stop.load(Ordering::Acquire) {
                        std::thread::park_timeout(Duration::from_millis(50));
                    }
                }
                gate.expire(true);
            })
            .map_err(|e| e.to_string())?;
        Ok((addr, relay_port, thread))
    }

    fn accept_tls_relay(&self, mut stream: TcpStream, upstream: u16) -> std::io::Result<()> {
        stream.set_nonblocking(false)?;
        stream.set_read_timeout(Some(Duration::from_secs(2)))?;
        let mut hdr = [0u8; RELAY_HEADER_LEN];
        stream.read_exact(&mut hdr)?;
        stream.set_read_timeout(None)?;
        let Some(ip) = decode_relay_header(&hdr) else {
            let _ = stream.shutdown(Shutdown::Both);
            return Ok(());
        };
        let Some((key, mut server, mut back)) = self.open_upstream(&mut stream, ip, upstream)?
        else {
            return Ok(());
        };
        self.pump_inline(key, stream, &mut server, &mut back)
    }

    fn deadlines(&self) -> Deadlines {
        *self
            .0
            .deadlines
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// Holds requests to `deadlines` from now on.
    #[cfg(test)]
    pub(super) fn set_deadlines(&self, deadlines: Deadlines) {
        *self
            .0
            .deadlines
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = deadlines;
    }

    fn expire(&self, all: bool) {
        let deadlines = self.deadlines();
        self.0
            .connections
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .retain(|_, c| {
                if all || c.overdue(&deadlines) {
                    let _ = c.phone.shutdown(Shutdown::Both);
                    let _ = c.upstream.shutdown(Shutdown::Both);
                    return false;
                }
                true
            });
    }

    fn open_upstream(
        &self,
        phone: &mut TcpStream,
        ip: IpAddr,
        port: u16,
    ) -> std::io::Result<Option<(SocketAddr, TcpStream, TcpStream)>> {
        {
            let active = self
                .0
                .connections
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            if active.len() >= 128 || active.values().filter(|c| c.ip == ip).count() >= 16 {
                return Ok(None);
            }
        }
        phone.set_nonblocking(false)?;
        phone.set_nodelay(true)?;
        phone.set_write_timeout(Some(Duration::from_secs(5)))?;
        let server = TcpStream::connect_timeout(
            &SocketAddr::from(([127, 0, 0, 1], port)),
            Duration::from_millis(100),
        )?;
        server.set_nodelay(true)?;
        let key = server.local_addr()?;
        let back = server.try_clone()?;
        let mut active = self
            .0
            .connections
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if active.len() >= 128 || active.values().filter(|c| c.ip == ip).count() >= 16 {
            drop(active);
            let _ = phone.shutdown(Shutdown::Both);
            let _ = server.shutdown(Shutdown::Both);
            return Ok(None);
        }
        active.insert(
            key,
            Connection {
                phone: phone.try_clone()?,
                upstream: server.try_clone()?,
                since: Some(Instant::now()),
                last_byte: Instant::now(),
                upload: false,
                ip,
            },
        );
        Ok(Some((key, server, back)))
    }

    fn connect_with_ip(&self, mut phone: TcpStream, ip: IpAddr, port: u16) -> std::io::Result<()> {
        let Some((key, mut server, mut back)) = self.open_upstream(&mut phone, ip, port)? else {
            return Ok(());
        };
        let mut out = phone.try_clone()?;
        let gate = self.clone();
        std::thread::Builder::new()
            .name("phone-reply".into())
            .spawn(move || {
                let _ = std::io::copy(&mut back, &mut out);
                let _ = out.shutdown(Shutdown::Both);
                let _ = back.shutdown(Shutdown::Both);
                gate.0
                    .connections
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .remove(&key);
            })?;
        let gate = self.clone();
        std::thread::Builder::new()
            .name("phone-request".into())
            .spawn(move || {
                gate.pump_request(key, &mut phone, &mut server);
            })?;
        Ok(())
    }

    fn pump_inline(
        &self,
        key: SocketAddr,
        mut phone: TcpStream,
        server: &mut TcpStream,
        back: &mut TcpStream,
    ) -> std::io::Result<()> {
        let mut out = phone.try_clone()?;
        let mut back_owned = back.try_clone()?;
        let gate = self.clone();
        std::thread::Builder::new()
            .name("phone-reply".into())
            .spawn(move || {
                let _ = std::io::copy(&mut back_owned, &mut out);
                let _ = out.shutdown(Shutdown::Both);
                let _ = back_owned.shutdown(Shutdown::Both);
                gate.0
                    .connections
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .remove(&key);
            })?;
        self.pump_request(key, &mut phone, server);
        Ok(())
    }

    fn pump_request(&self, key: SocketAddr, phone: &mut TcpStream, server: &mut TcpStream) {
        let mut buf = [0; 8192];
        while let Ok(n) = phone.read(&mut buf) {
            if n == 0 {
                break;
            }
            if let Some(c) = self
                .0
                .connections
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .get_mut(&key)
            {
                let now = Instant::now();
                c.since.get_or_insert(now);
                c.last_byte = now;
            }
            if server.write_all(&buf[..n]).is_err() {
                break;
            }
        }
        let _ = server.shutdown(Shutdown::Write);
    }

    pub(super) fn peer(&self, request: &Request) -> Option<IpAddr> {
        let addr = request.remote_addr()?;
        let ip = self.0.connections.lock().ok()?.get(addr)?.ip;
        self.record_contact(ip);
        Some(ip)
    }

    fn record_contact(&self, ip: IpAddr) {
        if ip.is_loopback() || ip.is_unspecified() {
            return;
        }
        let mut contact = self
            .0
            .contact
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let stale = contact
            .nics_refreshed
            .is_none_or(|t| t.elapsed() >= NIC_CACHE_TTL);
        if stale {
            contact.cached_self_ips = super::lan_interfaces()
                .into_iter()
                .map(|nic| IpAddr::V4(nic.ip))
                .collect();
            contact.nics_refreshed = Some(Instant::now());
        }
        if !contact.cached_self_ips.contains(&ip) {
            if contact.phones.len() < MAX_TRACKED_PHONES {
                contact.phones.insert(ip);
            }
            contact.last_at = Some(SystemTime::now());
        }
    }

    pub(super) fn contact_summary(&self) -> Option<RemoteContact> {
        let contact = self.0.contact.lock().ok()?;
        let last_at = contact.last_at?;
        Some(RemoteContact {
            phones: contact.phones.len(),
            last_at,
        })
    }

    pub(super) fn complete(&self, request: &Request) -> bool {
        let deadlines = self.deadlines();
        let mut active = self
            .0
            .connections
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let Some(c) = request.remote_addr().and_then(|a| active.get_mut(a)) else {
            return false;
        };
        let in_time = !c.overdue(&deadlines);
        c.since = None;
        c.upload = false;
        in_time
    }

    /// Holds the request now arriving from `addr` to the upload deadlines: it may take as long
    /// as its bytes keep coming. False when [`Deadlines::uploads`] are already arriving (or the
    /// connection is gone); the caller refuses it then.
    pub(super) fn begin_upload(&self, addr: Option<SocketAddr>) -> bool {
        let deadlines = self.deadlines();
        let mut active = self
            .0
            .connections
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if active.values().filter(|c| c.upload).count() >= deadlines.uploads {
            return false;
        }
        let Some(c) = addr.and_then(|a| active.get_mut(&a)) else {
            return false;
        };
        c.upload = true;
        c.last_byte = Instant::now();
        true
    }

    pub(super) fn close_upload(&self, addr: Option<SocketAddr>) {
        let Some(addr) = addr else {
            return;
        };
        let active = self
            .0
            .connections
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if let Some(c) = active.get(&addr) {
            let _ = c.phone.shutdown(Shutdown::Read);
            let _ = c.upstream.shutdown(Shutdown::Write);
        }
    }

    pub(super) fn drop_addr(&self, addr: Option<SocketAddr>) {
        let Some(addr) = addr else {
            return;
        };
        let removed = self
            .0
            .connections
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&addr);
        if let Some(c) = removed {
            let _ = c.phone.shutdown(Shutdown::Both);
            let _ = c.upstream.shutdown(Shutdown::Both);
        }
    }
}

#[cfg(test)]
impl super::RemoteServer {
    /// Holds this server's requests to `deadlines`, so a test need not wait seconds.
    pub(super) fn set_deadlines(&self, deadlines: Deadlines) {
        self.reachability.set_deadlines(deadlines);
    }
}

/// The answer to an upload refused because [`Deadlines::uploads`] are already arriving.
pub(super) const UPLOADS_BUSY: &str =
    r#"{"error":"Another upload is still arriving. Send this one when it has finished."}"#;

pub(super) fn read(mut request: Request, pairing: bool, gate: &Gate) -> Option<(Request, String)> {
    let limit = if pairing { 1024 } else { 64 * 1024 };
    let peer_addr = request.remote_addr().copied();
    let Some(size) = request.body_length().filter(|n| *n <= limit) else {
        gate.drop_addr(peer_addr);
        send_http_text(
            request,
            413,
            "application/json",
            r#"{"error":"missing or excessive body length"}"#.into(),
            None,
        );
        return None;
    };
    let mut body = String::new();
    if request
        .as_reader()
        .take(size as u64)
        .read_to_string(&mut body)
        .ok()
        != Some(size)
    {
        gate.drop_addr(peer_addr);
        send_http_text(
            request,
            400,
            "application/json",
            r#"{"error":"incomplete request"}"#.into(),
            None,
        );
        return None;
    }
    Some((request, body))
}
