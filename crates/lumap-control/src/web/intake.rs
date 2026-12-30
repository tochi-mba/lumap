//! Keep slow phone uploads out of the editor and limit outstanding reads per peer.
//!
//! A request must arrive whole within [`Deadlines::request`], so a phone that trickles its
//! bytes cannot hold one of the server's few workers. An upload the server has accepted
//! ([`Gate::begin_upload`]) is held to a deadline that moves while its bytes keep coming
//! instead: it is cut off after [`Deadlines::idle`] with nothing, or after
//! [`Deadlines::upload`] in all, and at most [`Deadlines::uploads`] arrive at once, so the
//! other workers keep answering everybody else. A connection with no request arriving is
//! closed after [`Deadlines::quiet`] with nothing sent either way.
//!
//! A place is kept for the people running the show, the full and show links
//! ([`keeps_a_place`]): their requests jump the queue and one worker answers nobody else
//! ([`serve_in_lanes`]), the gate keeps [`KEPT_CONNECTIONS`] for the addresses they use, and
//! the event streams keep theirs ([`super::stream::KEPT_STREAMS`]). However many guests are
//! connected, sending slowly or uploading, the owner's GO is answered at once.
use super::roles::RemoteRole;
use super::{send_http_text, Served};
use std::collections::{HashMap, HashSet, VecDeque};
use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime};
use tiny_http::Request;

const RELAY_MAGIC: [u8; 4] = *b"LMP1";
const RELAY_TLS_MAGIC: [u8; 4] = *b"LMP2";
const RELAY_HEADER_LEN: usize = 21;
pub(super) const RELAY_SECRET_LEN: usize = 16;
pub(super) const RELAY_FRAME_LEN: usize = RELAY_HEADER_LEN + RELAY_SECRET_LEN;
const NIC_CACHE_TTL: Duration = Duration::from_secs(5);
const MAX_TRACKED_PHONES: usize = 64;

/// Workers that answer anybody's request, the owner's first.
const WORKERS: usize = 4;
/// Workers that answer only the show's own links ([`keeps_a_place`]).
const KEPT_WORKERS: usize = 1;
/// Connections the gate holds at once, from every address together.
const MAX_CONNECTIONS: usize = 128;
/// Connections the gate holds at once from one address.
const MAX_PER_ADDRESS: usize = 16;
/// Of [`MAX_CONNECTIONS`], the ones only an address the show is run from may take.
pub(super) const KEPT_CONNECTIONS: usize = 16;
/// The addresses remembered as the show's own, the latest kept.
const MAX_KEPT_ADDRESSES: usize = 16;

/// True for the links that run the room or show: full, show operator, and room remote.
/// A place is kept for them everywhere a crowd could fill the server.
#[must_use]
pub(super) fn keeps_a_place(role: RemoteRole) -> bool {
    matches!(role, RemoteRole::Full | RemoteRole::Show | RemoteRole::Room)
}

/// True when the gate may open one more connection: `open` are open, `from_address` of them
/// from this address, and `kept` says whether the address is one the show is run from.
fn room_for(open: usize, from_address: usize, kept: bool) -> bool {
    let places = if kept {
        MAX_CONNECTIONS
    } else {
        MAX_CONNECTIONS - KEPT_CONNECTIONS
    };
    open < places && from_address < MAX_PER_ADDRESS
}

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
    /// A connection with no request arriving is closed when nothing has gone either way for
    /// this long. An event stream says it is there every few seconds, so it stays.
    pub(super) quiet: Duration,
}

impl Default for Deadlines {
    fn default() -> Self {
        Self {
            request: Duration::from_secs(5),
            idle: Duration::from_secs(20),
            // A 250 MB film at 1.5 Mbit/s, the worst Wi-Fi worth waiting for.
            upload: Duration::from_mins(25),
            uploads: 2,
            quiet: Duration::from_mins(1),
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

fn decode_relay_header_inner(buf: &[u8; RELAY_HEADER_LEN]) -> Option<(IpAddr, bool)> {
    let is_tls = if buf[..4] == RELAY_MAGIC {
        false
    } else if buf[..4] == RELAY_TLS_MAGIC {
        true
    } else {
        return None;
    };
    let ip = match buf[4] {
        4 => {
            let v4: [u8; 4] = buf[5..9].try_into().ok()?;
            IpAddr::V4(Ipv4Addr::from(v4))
        }
        6 => {
            let v6: [u8; 16] = buf[5..21].try_into().ok()?;
            IpAddr::V6(Ipv6Addr::from(v6))
        }
        _ => return None,
    };
    Some((ip, is_tls))
}

/// Decodes a 21-byte loopback TLS relay prefix header into the real peer IP address.
#[cfg(test)]
pub(super) fn decode_relay_header(buf: &[u8; RELAY_HEADER_LEN]) -> Option<IpAddr> {
    decode_relay_header_inner(buf).map(|(ip, _)| ip)
}

/// Generates a fresh 16-byte random secret authenticating the loopback TLS relay.
pub(super) fn new_relay_secret() -> Result<[u8; RELAY_SECRET_LEN], String> {
    let mut secret = [0u8; RELAY_SECRET_LEN];
    getrandom::fill(&mut secret)
        .map_err(|e| format!("cannot generate TLS relay secret from OS RNG: {e}"))?;
    Ok(secret)
}

fn relay_secrets() -> &'static Mutex<HashMap<u16, [u8; RELAY_SECRET_LEN]>> {
    static SECRETS: OnceLock<Mutex<HashMap<u16, [u8; RELAY_SECRET_LEN]>>> = OnceLock::new();
    SECRETS.get_or_init(Mutex::default)
}

pub(super) fn relay_secret_for(relay_port: u16) -> Option<[u8; RELAY_SECRET_LEN]> {
    relay_secrets()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get(&relay_port)
        .copied()
}

/// Encodes the real peer IP, TLS flag (`LMP2`), and per-run relay secret for the loopback TLS relay.
pub(super) fn encode_relay_header_with_secret(
    ip: IpAddr,
    secret: &[u8; RELAY_SECRET_LEN],
) -> [u8; RELAY_FRAME_LEN] {
    let mut buf = [0u8; RELAY_FRAME_LEN];
    buf[..RELAY_HEADER_LEN].copy_from_slice(&encode_relay_header(ip));
    buf[..4].copy_from_slice(&RELAY_TLS_MAGIC);
    buf[RELAY_HEADER_LEN..].copy_from_slice(secret);
    buf
}

/// Verifies the per-run relay secret in constant time and decodes `(peer_ip, is_tls)`.
pub(super) fn decode_relay_header_with_secret_tls(
    buf: &[u8; RELAY_FRAME_LEN],
    expected: &[u8; RELAY_SECRET_LEN],
) -> Option<(IpAddr, bool)> {
    if !super::auth::ct_eq(&buf[RELAY_HEADER_LEN..], expected) {
        return None;
    }
    let head: &[u8; RELAY_HEADER_LEN] = buf[..RELAY_HEADER_LEN].try_into().ok()?;
    decode_relay_header_inner(head)
}

/// Verifies the per-run relay secret in constant time and decodes the peer IP.
#[cfg(test)]
pub(super) fn decode_relay_header_with_secret(
    buf: &[u8; RELAY_FRAME_LEN],
    expected: &[u8; RELAY_SECRET_LEN],
) -> Option<IpAddr> {
    decode_relay_header_with_secret_tls(buf, expected).map(|(ip, _)| ip)
}

struct TlsSlotGuard(Arc<AtomicUsize>);

impl Drop for TlsSlotGuard {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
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
    /// When the latest byte went back to the phone.
    last_out: Instant,
    /// The request is an accepted upload ([`Gate::begin_upload`]).
    upload: bool,
    /// True when the connection arrived through [`super::tls::SecureDoor`].
    is_tls: bool,
    ip: IpAddr,
}

impl Connection {
    /// True when the request now arriving has had longer than `d` allows, or, with none
    /// arriving, the connection has been quiet longer than [`Deadlines::quiet`].
    fn overdue(&self, d: &Deadlines) -> bool {
        match self.since {
            Some(t) if self.upload => t.elapsed() >= d.upload || self.last_byte.elapsed() >= d.idle,
            Some(t) => t.elapsed() >= d.request,
            None => self.last_byte.max(self.last_out).elapsed() >= d.quiet,
        }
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
    /// Addresses a full or show link was used from lately ([`Gate::mark_kept`]).
    kept: Mutex<VecDeque<IpAddr>>,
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
        let relay_secret = new_relay_secret()?;
        relay_secrets()
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(relay_port, relay_secret);
        let tls_in_open = Arc::new(AtomicUsize::new(0));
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
                        if tls_in_open.fetch_add(1, Ordering::SeqCst) >= MAX_CONNECTIONS {
                            tls_in_open.fetch_sub(1, Ordering::SeqCst);
                            let _ = stream.shutdown(Shutdown::Both);
                            continue;
                        }
                        let guard = TlsSlotGuard(Arc::clone(&tls_in_open));
                        let g = gate.clone();
                        let fallback_close = stream.try_clone().ok();
                        if std::thread::Builder::new()
                            .name("phone-tls-in".into())
                            .spawn(move || {
                                let _guard = guard;
                                let _ = g.accept_tls_relay(stream, upstream, &relay_secret);
                            })
                            .is_err()
                        {
                            if let Some(s) = fallback_close {
                                let _ = s.shutdown(Shutdown::Both);
                            }
                        }
                    }
                    if !accepted && !stop.load(Ordering::Acquire) {
                        std::thread::park_timeout(Duration::from_millis(50));
                    }
                }
                gate.expire(true);
                relay_secrets()
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .remove(&relay_port);
            })
            .map_err(|e| {
                relay_secrets()
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .remove(&relay_port);
                e.to_string()
            })?;
        Ok((addr, relay_port, thread))
    }

    fn accept_tls_relay(
        &self,
        mut stream: TcpStream,
        upstream: u16,
        relay_secret: &[u8; RELAY_SECRET_LEN],
    ) -> std::io::Result<()> {
        stream.set_nonblocking(false)?;
        stream.set_read_timeout(Some(Duration::from_secs(2)))?;
        let mut hdr = [0u8; RELAY_FRAME_LEN];
        stream.read_exact(&mut hdr)?;
        stream.set_read_timeout(None)?;
        let Some((ip, is_tls)) = decode_relay_header_with_secret_tls(&hdr, relay_secret) else {
            let _ = stream.shutdown(Shutdown::Both);
            return Ok(());
        };
        let Some((key, mut server, back)) =
            self.open_upstream(&mut stream, ip, upstream, is_tls)?
        else {
            return Ok(());
        };
        self.spawn_reply(key, back, stream.try_clone()?)?;
        self.pump_request(key, &mut stream, &mut server);
        Ok(())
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
        is_tls: bool,
    ) -> std::io::Result<Option<(SocketAddr, TcpStream, TcpStream)>> {
        if !self.has_room(
            &self
                .0
                .connections
                .lock()
                .unwrap_or_else(PoisonError::into_inner),
            ip,
        ) {
            return Ok(None);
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
        if !self.has_room(&active, ip) {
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
                last_out: Instant::now(),
                upload: false,
                is_tls,
                ip,
            },
        );
        Ok(Some((key, server, back)))
    }

    /// True when one more connection from `ip` fits beside `active` ([`room_for`]).
    fn has_room(&self, active: &HashMap<SocketAddr, Connection>, ip: IpAddr) -> bool {
        let kept = self
            .0
            .kept
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .contains(&ip);
        room_for(
            active.len(),
            active.values().filter(|c| c.ip == ip).count(),
            kept,
        )
    }

    /// Remembers the address `request` came from as one the show is run from, so the gate
    /// keeps its places for it ([`KEPT_CONNECTIONS`]).
    fn mark_kept(&self, request: &Request) {
        let Some(ip) = request.remote_addr().and_then(|addr| {
            self.0
                .connections
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .get(addr)
                .map(|c| c.ip)
        }) else {
            return;
        };
        let mut kept = self.0.kept.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(at) = kept.iter().position(|k| *k == ip) {
            kept.remove(at);
        } else if kept.len() >= MAX_KEPT_ADDRESSES {
            kept.pop_front();
        }
        kept.push_back(ip);
    }

    /// Copies the server's answers back to the phone until either side closes, noting when
    /// each piece went ([`Deadlines::quiet`]), then forgets the connection.
    fn spawn_reply(
        &self,
        key: SocketAddr,
        mut back: TcpStream,
        mut out: TcpStream,
    ) -> std::io::Result<()> {
        let gate = self.clone();
        std::thread::Builder::new()
            .name("phone-reply".into())
            .spawn(move || {
                let mut buf = [0; 8192];
                while let Ok(n) = back.read(&mut buf) {
                    if n == 0 || out.write_all(&buf[..n]).is_err() {
                        break;
                    }
                    if let Some(c) = gate
                        .0
                        .connections
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .get_mut(&key)
                    {
                        c.last_out = Instant::now();
                    }
                }
                let _ = out.shutdown(Shutdown::Both);
                let _ = back.shutdown(Shutdown::Both);
                gate.0
                    .connections
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .remove(&key);
            })?;
        Ok(())
    }

    fn connect_with_ip(&self, mut phone: TcpStream, ip: IpAddr, port: u16) -> std::io::Result<()> {
        let Some((key, mut server, back)) = self.open_upstream(&mut phone, ip, port, false)? else {
            return Ok(());
        };
        self.spawn_reply(key, back, phone.try_clone()?)?;
        let gate = self.clone();
        std::thread::Builder::new()
            .name("phone-request".into())
            .spawn(move || {
                gate.pump_request(key, &mut phone, &mut server);
            })?;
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

    pub(super) fn is_tls(&self, request: &Request) -> bool {
        let Some(addr) = request.remote_addr() else {
            return false;
        };
        self.0
            .connections
            .lock()
            .ok()
            .and_then(|map| map.get(addr).map(|c| c.is_tls))
            .unwrap_or(false)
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

/// Requests waiting for a worker, the show's own first.
#[derive(Default)]
struct Waiting {
    kept: VecDeque<Request>,
    everyone: VecDeque<Request>,
}

/// The two queues the workers take requests from ([`serve_in_lanes`]).
#[derive(Default)]
struct Lanes {
    waiting: Mutex<Waiting>,
    ready: Condvar,
}

impl Lanes {
    fn push(&self, request: Request, kept: bool) {
        let mut waiting = self.waiting.lock().unwrap_or_else(PoisonError::into_inner);
        if kept {
            waiting.kept.push_back(request);
        } else {
            waiting.everyone.push_back(request);
        }
        drop(waiting);
        self.ready.notify_all();
    }

    /// The next request for a worker: the show's own first, then, unless `kept_only`,
    /// anybody's. `None` once `stop` is set and nothing this worker takes is waiting.
    fn take(&self, kept_only: bool, stop: &AtomicBool) -> Option<Request> {
        let mut waiting = self.waiting.lock().unwrap_or_else(PoisonError::into_inner);
        loop {
            if let Some(request) = waiting.kept.pop_front() {
                return Some(request);
            }
            if !kept_only {
                if let Some(request) = waiting.everyone.pop_front() {
                    return Some(request);
                }
            }
            if stop.load(Ordering::Relaxed) {
                return None;
            }
            waiting = self
                .ready
                .wait_timeout(waiting, Duration::from_millis(50))
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
    }
}

/// True when `request` comes from a link that runs the show ([`keeps_a_place`]), judged the
/// way the worker will judge it: the first token it presents that proves anything decides.
/// An upload never is: it may take minutes, and the kept worker must stay free for GO.
fn comes_from_the_show(request: &Request, served: &Served<'_>) -> bool {
    let url = request.url();
    let path = url.split('?').next().unwrap_or("");
    if path == "/api/cast/upload" || path == super::photo_upload::UPLOAD_PATH {
        return false;
    }
    let headers: Vec<(String, String)> = request
        .headers()
        .iter()
        .map(|h| {
            (
                h.field.as_str().as_str().to_string(),
                h.value.as_str().to_string(),
            )
        })
        .collect();
    let now = super::unix_secs();
    let method = request.method().as_str();
    let role = super::caller::presented_tokens(&headers, method, url).find_map(|token| {
        served
            .phones
            .verify_token(token, now)
            .map(|phone| phone.role)
            .or_else(|| served.auth.role_of_token(token))
    });
    role.is_some_and(keeps_a_place)
}

/// Answers `server`'s requests with `handle` until `served.stop` is set.
///
/// One thread takes each request as it arrives and sorts it: the show's own links
/// ([`comes_from_the_show`]) into the kept lane, everyone else's into the other. [`WORKERS`]
/// take from the kept lane first and then from the other; [`KEPT_WORKERS`] take only from the
/// kept lane. A worker can be held for seconds by a phone sending a body of more than 1024
/// bytes slowly (up to [`Deadlines::request`]; `tiny_http` reads a shorter one whole on its own
/// connection thread before handing the request over) and for minutes by an upload, so a
/// crowd could hold every shared worker; the kept one is still free, and an owner's GO never
/// waits behind a guest. Sorting
/// reads only the head, which `tiny_http` has already read whole, so it never waits on a phone.
pub(super) fn serve_in_lanes(
    server: &tiny_http::Server,
    served: &Served<'_>,
    handle: fn(Request, &Served<'_>),
) {
    let lanes = Lanes::default();
    std::thread::scope(|scope| {
        let all = WORKERS + KEPT_WORKERS;
        for worker in 0..all {
            let (lanes, kept_only) = (&lanes, worker >= WORKERS);
            scope.spawn(move || {
                while let Some(request) = lanes.take(kept_only, served.stop) {
                    handle(request, served);
                }
            });
        }
        while !served.stop.load(Ordering::Relaxed) {
            if let Ok(Some(request)) = server.recv_timeout(Duration::from_millis(50)) {
                let kept = comes_from_the_show(&request, served);
                if kept {
                    served.gate.mark_kept(&request);
                }
                lanes.push(request, kept);
            }
        }
        lanes.ready.notify_all();
    });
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_crowd_leaves_connections_for_the_show() {
        let guests = MAX_CONNECTIONS - KEPT_CONNECTIONS;
        assert!(room_for(guests - 1, 0, false));
        assert!(!room_for(guests, 0, false), "a guest took a kept place");
        assert!(room_for(guests, 0, true), "the show's address was shut out");
        assert!(room_for(MAX_CONNECTIONS - 1, 0, true));
        assert!(!room_for(MAX_CONNECTIONS, 0, true));
        assert!(
            !room_for(0, MAX_PER_ADDRESS, true),
            "one address took too many"
        );
        assert!(room_for(0, MAX_PER_ADDRESS - 1, false));
    }

    #[test]
    fn the_full_show_and_room_links_keep_a_place_and_the_rest_do_not() {
        let kept: Vec<_> = RemoteRole::ALL
            .into_iter()
            .filter(|r| keeps_a_place(*r))
            .collect();
        assert_eq!(kept, [RemoteRole::Full, RemoteRole::Show, RemoteRole::Room]);
    }

    #[test]
    #[allow(clippy::unwrap_used, reason = "test fixture")]
    fn relay_header_with_secret_rejects_wrong_secret_and_bad_magic() {
        let secret = new_relay_secret().unwrap();
        let wrong = [secret[0].wrapping_add(1); RELAY_SECRET_LEN];
        let v4 = IpAddr::V4(Ipv4Addr::new(192, 168, 1, 42));
        let v6 = IpAddr::V6(Ipv6Addr::new(0xfe80, 0, 0, 0, 1, 2, 3, 4));
        let f4 = encode_relay_header_with_secret(v4, &secret);
        let f6 = encode_relay_header_with_secret(v6, &secret);
        assert_eq!(decode_relay_header_with_secret(&f4, &secret), Some(v4));
        assert_eq!(decode_relay_header_with_secret(&f6, &secret), Some(v6));
        assert_eq!(
            decode_relay_header_with_secret_tls(&f4, &secret),
            Some((v4, true))
        );
        let mut legacy = f4;
        legacy[..4].copy_from_slice(&RELAY_MAGIC);
        assert_eq!(
            decode_relay_header_with_secret_tls(&legacy, &secret),
            Some((v4, false))
        );
        assert_eq!(decode_relay_header_with_secret(&f4, &wrong), None);
        let mut bad_magic = f4;
        bad_magic[0] = b'X';
        assert_eq!(decode_relay_header_with_secret(&bad_magic, &secret), None);
    }
}
