//! The phone remote's secure door: the same page and API over `https`, because a phone's
//! browser gives *Hold to talk* (speech recognition), the Wake Lock and the light sensor only
//! to a secure page.
//!
//! `tiny_http` stays on plain HTTP. This listens on a second port, makes the TLS connection with
//! rustls (on the ring provider), and copies the bytes both ways to the plain server on
//! 127.0.0.1, a thread each way per connection, as the event stream already holds one per phone.
//! Nothing is decided here: the token, the roles, the PIN and the same-origin check stay where
//! they are, on the plain server, which sees exactly the request the phone sent. The plain
//! server trusts no address, so a request arriving through here from 127.0.0.1 gains nothing.

pub mod cert;
pub(super) mod keeper;

use cert::RemoteCertificate;
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use rustls::{ServerConfig, ServerConnection};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{IpAddr, Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// A connection must finish its handshake within this; one that dawdles is dropped.
pub const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(10);
/// Bounded write timeout during relay so zero-window peers cannot pin threads forever.
pub const RELAY_WRITE_TIMEOUT: Duration = Duration::from_secs(10);
/// At most this many secure connections at once (two threads each); more are turned away.
pub const MAX_CONNECTIONS: usize = 64;
/// At most this many concurrent secure connections from a single peer IP (matching `intake.rs`).
pub const MAX_PER_ADDRESS: usize = 16;

/// The ring crypto provider. rustls marks it deprecated because ring has no post-quantum key
/// exchange; the other provider, `aws-lc-rs`, needs `CMake` and `NASM` to build on Windows, and a phone
/// on the venue's Wi-Fi gains nothing from post-quantum keys here, so ring it is.
#[allow(deprecated)]
#[must_use]
pub fn provider() -> Arc<rustls::crypto::CryptoProvider> {
    Arc::new(rustls::crypto::ring::default_provider())
}

/// The TLS settings for `cert`: TLS 1.2 and 1.3, no client certificates.
pub fn server_config(cert: &RemoteCertificate) -> Result<Arc<ServerConfig>, String> {
    let chain = CertificateDer::pem_slice_iter(cert.cert_pem.as_bytes())
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("the remote certificate cannot be read: {e}"))?;
    if chain.is_empty() {
        return Err("the remote certificate file holds no certificate".into());
    }
    let key = PrivateKeyDer::from_pem_slice(cert.key_pem.as_bytes())
        .map_err(|e| format!("the remote key cannot be read: {e}"))?;
    let config = ServerConfig::builder_with_provider(provider())
        .with_safe_default_protocol_versions()
        .map_err(|e| e.to_string())?
        .with_no_client_auth()
        .with_single_cert(chain, key)
        .map_err(|e| format!("the remote certificate does not fit its key: {e}"))?;
    Ok(Arc::new(config))
}

/// The settings new connections are made with; a new certificate replaces them in place.
type LiveConfig = Arc<Mutex<Arc<ServerConfig>>>;

/// The running secure door. Dropping it stops taking connections.
pub struct SecureDoor {
    addr: SocketAddr,
    config: LiveConfig,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl std::fmt::Debug for SecureDoor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SecureDoor")
            .field("addr", &self.addr)
            .finish_non_exhaustive()
    }
}

impl SecureDoor {
    /// Listens on `0.0.0.0:port` (`0` picks a free port) with `cert`, and hands every
    /// connection's requests to the plain server's relay on `127.0.0.1:relay_port`.
    pub fn open(port: u16, cert: &RemoteCertificate, relay_port: u16) -> Result<Self, String> {
        Self::open_with(port, server_config(cert)?, relay_port)
    }

    /// [`Self::open`] with the TLS settings already made.
    pub(super) fn open_with(
        port: u16,
        config: Arc<ServerConfig>,
        relay_port: u16,
    ) -> Result<Self, String> {
        let relay_secret = super::intake::relay_secret_for(relay_port)
            .ok_or_else(|| "missing TLS relay secret for relay port".to_string())?;
        let config: LiveConfig = Arc::new(Mutex::new(config));
        let listener = TcpListener::bind(("0.0.0.0", port)).map_err(|e| e.to_string())?;
        listener.set_nonblocking(true).map_err(|e| e.to_string())?;
        let addr = listener.local_addr().map_err(|e| e.to_string())?;
        let plain = SocketAddr::from(([127, 0, 0, 1], relay_port));
        let stop = Arc::new(AtomicBool::new(false));
        let (stop_t, config_t) = (Arc::clone(&stop), Arc::clone(&config));
        let thread = std::thread::Builder::new()
            .name("lumap-remote-tls".into())
            .spawn(move || accept_loop(&listener, &config_t, plain, relay_secret, &stop_t))
            .map_err(|e| e.to_string())?;
        log::info!("phone remote also on https://{addr}");
        Ok(Self {
            addr,
            config,
            stop,
            thread: Some(thread),
        })
    }

    /// The address it listens on.
    #[must_use]
    pub fn addr(&self) -> SocketAddr {
        self.addr
    }

    /// True while it takes connections.
    #[must_use]
    pub fn is_open(&self) -> bool {
        self.thread.as_ref().is_some_and(|t| !t.is_finished())
    }

    /// Uses `config` from the next connection on; open connections go on as they are.
    pub(super) fn set_config(&self, config: Arc<ServerConfig>) {
        *self.config.lock().unwrap_or_else(PoisonError::into_inner) = config;
    }
}

impl Drop for SecureDoor {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

#[derive(Default)]
struct TlsSlots {
    total: usize,
    per_ip: HashMap<IpAddr, usize>,
}

struct TlsSlotGuard {
    slots: Arc<Mutex<TlsSlots>>,
    ip: IpAddr,
}

impl TlsSlotGuard {
    fn try_acquire(slots: &Arc<Mutex<TlsSlots>>, ip: IpAddr) -> Option<Self> {
        let mut guard = slots.lock().unwrap_or_else(PoisonError::into_inner);
        let from_ip = guard.per_ip.get(&ip).copied().unwrap_or(0);
        if guard.total >= MAX_CONNECTIONS || from_ip >= MAX_PER_ADDRESS {
            return None;
        }
        guard.total += 1;
        *guard.per_ip.entry(ip).or_insert(0) += 1;
        drop(guard);
        Some(Self {
            slots: Arc::clone(slots),
            ip,
        })
    }
}

impl Drop for TlsSlotGuard {
    fn drop(&mut self) {
        let mut guard = self.slots.lock().unwrap_or_else(PoisonError::into_inner);
        guard.total = guard.total.saturating_sub(1);
        if let Some(n) = guard.per_ip.get_mut(&self.ip) {
            *n = n.saturating_sub(1);
            if *n == 0 {
                guard.per_ip.remove(&self.ip);
            }
        }
    }
}

fn accept_loop(
    listener: &TcpListener,
    config: &LiveConfig,
    plain: SocketAddr,
    relay_secret: [u8; super::intake::RELAY_SECRET_LEN],
    stop: &AtomicBool,
) {
    let slots = Arc::new(Mutex::new(TlsSlots::default()));
    while !stop.load(Ordering::Relaxed) {
        let (phone, peer) = match listener.accept() {
            Ok(accepted) => accepted,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(50));
                continue;
            }
            Err(e) => {
                log::warn!("phone remote https: {e}");
                std::thread::sleep(Duration::from_millis(50));
                continue;
            }
        };
        let Some(slot) = TlsSlotGuard::try_acquire(&slots, peer.ip()) else {
            continue;
        };
        let config = Arc::clone(&config.lock().unwrap_or_else(PoisonError::into_inner));
        let spawned = std::thread::Builder::new()
            .name("lumap-remote-tls-in".into())
            .spawn(move || {
                let _slot = slot;
                if let Err(e) = relay(phone, config, plain, &relay_secret) {
                    log::debug!("phone remote https connection ended: {e}");
                }
            });
        if spawned.is_err() {
            log::warn!("phone remote https: could not spawn connection thread");
        }
    }
}

type Shared = Arc<Mutex<ServerConnection>>;

fn lock(conn: &Shared) -> std::sync::MutexGuard<'_, ServerConnection> {
    conn.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Sends whatever TLS records are waiting to the phone.
fn flush(conn: &mut ServerConnection, phone: &mut TcpStream) -> std::io::Result<()> {
    while conn.wants_write() {
        conn.write_tls(phone)?;
    }
    phone.flush()
}

/// The plain bytes the phone sent that are ready; `None` once it closed its side cleanly.
fn take_plaintext(conn: &mut ServerConnection) -> std::io::Result<Option<Vec<u8>>> {
    let mut out = Vec::new();
    let mut chunk = [0u8; 8192];
    loop {
        match conn.reader().read(&mut chunk) {
            Ok(0) => return Ok(if out.is_empty() { None } else { Some(out) }),
            Ok(n) => out.extend_from_slice(&chunk[..n]),
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => return Ok(Some(out)),
            Err(e) => return Err(e),
        }
    }
}

/// One phone's connection: the handshake, then the bytes both ways until either side closes.
fn relay(
    phone: TcpStream,
    config: Arc<ServerConfig>,
    plain: SocketAddr,
    relay_secret: &[u8; super::intake::RELAY_SECRET_LEN],
) -> std::io::Result<()> {
    let mut phone_in = phone;
    phone_in.set_nonblocking(false)?;
    phone_in.set_nodelay(true)?;
    let mut conn = ServerConnection::new(config).map_err(std::io::Error::other)?;
    let started = Instant::now();
    phone_in.set_read_timeout(Some(HANDSHAKE_TIMEOUT))?;
    phone_in.set_write_timeout(Some(HANDSHAKE_TIMEOUT))?;
    while conn.is_handshaking() {
        let (read, wrote) = conn.complete_io(&mut phone_in)?;
        if (read == 0 && wrote == 0) || started.elapsed() > HANDSHAKE_TIMEOUT {
            return Err(std::io::ErrorKind::TimedOut.into());
        }
    }
    phone_in.set_read_timeout(None)?;
    phone_in.set_write_timeout(Some(RELAY_WRITE_TIMEOUT))?;
    let mut server_in = TcpStream::connect(plain)?;
    server_in.set_nodelay(true)?;
    let mut server_out = server_in.try_clone()?;
    let mut phone_out = phone_in.try_clone()?;
    // Only the relay knows the real peer: send the prefix header and per-run secret before HTTP.
    let header =
        super::intake::encode_relay_header_with_secret(phone_in.peer_addr()?.ip(), relay_secret);
    server_out.write_all(&header)?;
    // What came with the handshake's last flight (often the first request) goes first.
    let early = take_plaintext(&mut conn)?;
    let conn: Shared = Arc::new(Mutex::new(conn));
    if let Some(bytes) = early {
        server_out.write_all(&bytes)?;
    }
    let back = {
        let conn = Arc::clone(&conn);
        let phone = phone_in.try_clone()?;
        std::thread::Builder::new()
            .name("lumap-remote-tls-out".into())
            .spawn(move || server_to_phone(&mut server_in, &conn, phone))?
    };
    let result = phone_to_server(&mut phone_in, &conn, &mut phone_out, &mut server_out);
    // The phone is gone (or broke the protocol): the plain side ends too, and with it `back`.
    let _ = server_out.shutdown(Shutdown::Both);
    let _ = back.join();
    result
}

fn phone_to_server(
    phone_in: &mut TcpStream,
    conn: &Shared,
    phone_out: &mut TcpStream,
    server_out: &mut TcpStream,
) -> std::io::Result<()> {
    let mut buf = vec![0u8; 16 * 1024];
    loop {
        let n = phone_in.read(&mut buf)?;
        if n == 0 {
            return Ok(());
        }
        let mut rest = &buf[..n];
        while !rest.is_empty() {
            let ready = {
                let mut conn = lock(conn);
                conn.read_tls(&mut rest)?;
                if let Err(e) = conn.process_new_packets() {
                    // Tell the phone why (the alert is queued), then stop.
                    let _ = flush(&mut conn, phone_out);
                    return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, e));
                }
                let ready = take_plaintext(&mut conn)?;
                flush(&mut conn, phone_out)?;
                ready
            };
            match ready {
                Some(bytes) => server_out.write_all(&bytes)?,
                None => return Ok(()),
            }
        }
    }
}

fn server_to_phone(
    server_in: &mut TcpStream,
    conn: &Shared,
    mut phone: TcpStream,
) -> std::io::Result<()> {
    let result = pump_to_phone(server_in, conn, &mut phone);
    // The plain server finished (or failed, or the phone did): close the TLS session and the
    // phone's socket, which also ends the other direction.
    let mut conn = lock(conn);
    conn.send_close_notify();
    let _ = flush(&mut conn, &mut phone);
    let _ = phone.shutdown(Shutdown::Both);
    result
}

fn pump_to_phone(
    server_in: &mut TcpStream,
    conn: &Shared,
    phone: &mut TcpStream,
) -> std::io::Result<()> {
    let mut buf = vec![0u8; 16 * 1024];
    loop {
        let n = server_in.read(&mut buf)?;
        if n == 0 {
            return Ok(());
        }
        let mut conn = lock(conn);
        let mut at = 0;
        while at < n {
            let took = conn.writer().write(&buf[at..n])?;
            flush(&mut conn, phone)?;
            if took == 0 {
                return Err(std::io::ErrorKind::WriteZero.into());
            }
            at += took;
        }
    }
}

#[cfg(test)]
mod tests;
