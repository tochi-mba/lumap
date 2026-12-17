//! Keep slow phone uploads out of the editor and limit outstanding reads per peer.
use super::send_http_text;
use std::collections::HashMap;
use std::io::Read;
use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, LazyLock, Mutex, PoisonError};
use std::time::Duration;
use tiny_http::Request;

static RELAYS: LazyLock<Mutex<HashMap<SocketAddr, IpAddr>>> = LazyLock::new(Mutex::default);

pub(super) struct Relay(SocketAddr);

impl Relay {
    pub(super) fn register(local: SocketAddr, phone: IpAddr) -> Self {
        RELAYS
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(local, phone);
        Self(local)
    }
}

impl Drop for Relay {
    fn drop(&mut self) {
        RELAYS
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&self.0);
    }
}

// tiny_http owns its sockets and drains even a refused request when dropping it.
// Keep a shutdown handle outside the parser so an incomplete body cannot pin a worker.
use std::io::Write;
use std::net::{Shutdown, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

struct Connection {
    phone: TcpStream,
    upstream: TcpStream,
    since: Option<Instant>,
    ip: IpAddr,
}
type Connections = Arc<Mutex<HashMap<SocketAddr, Connection>>>;

#[derive(Clone, Default)]
pub(super) struct Gate(Connections);

impl Gate {
    pub(super) fn listen(
        &self,
        port: u16,
        upstream: u16,
        stop: Arc<AtomicBool>,
    ) -> Result<SocketAddr, String> {
        let listener = TcpListener::bind(("0.0.0.0", port)).map_err(|e| e.to_string())?;
        let addr = listener.local_addr().map_err(|e| e.to_string())?;
        listener.set_nonblocking(true).map_err(|e| e.to_string())?;
        let gate = self.clone();
        std::thread::Builder::new()
            .name("lumap-phone-gate".into())
            .spawn(move || {
                while !stop.load(Ordering::Relaxed) {
                    gate.expire(false);
                    match listener.accept() {
                        Ok((phone, peer)) => {
                            let _ = gate.connect(phone, peer, upstream);
                        }
                        Err(_) => std::thread::sleep(Duration::from_millis(5)),
                    }
                }
                gate.expire(true);
            })
            .map_err(|e| e.to_string())?;
        Ok(addr)
    }

    fn expire(&self, all: bool) {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .retain(|_, c| {
                if all
                    || c.since
                        .is_some_and(|t| t.elapsed() >= Duration::from_secs(5))
                {
                    let _ = c.phone.shutdown(Shutdown::Both);
                    let _ = c.upstream.shutdown(Shutdown::Both);
                    return false;
                }
                true
            });
    }

    fn connect(&self, mut phone: TcpStream, peer: SocketAddr, port: u16) -> std::io::Result<()> {
        let ip = RELAYS
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&peer)
            .copied()
            .unwrap_or(peer.ip());
        let mut active = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if active.len() >= 128 || active.values().filter(|c| c.ip == ip).count() >= 16 {
            return Ok(());
        }
        phone.set_nonblocking(false)?;
        phone.set_nodelay(true)?;
        phone.set_write_timeout(Some(Duration::from_secs(5)))?;
        let mut server = TcpStream::connect_timeout(
            &SocketAddr::from(([127, 0, 0, 1], port)),
            Duration::from_millis(100),
        )?;
        server.set_nodelay(true)?;
        let key = server.local_addr()?;
        let mut back = server.try_clone()?;
        let mut out = phone.try_clone()?;
        active.insert(
            key,
            Connection {
                phone: phone.try_clone()?,
                upstream: server.try_clone()?,
                since: Some(Instant::now()),
                ip,
            },
        );
        drop(active);
        let gate = self.clone();
        std::thread::Builder::new()
            .name("phone-reply".into())
            .spawn(move || {
                let _ = std::io::copy(&mut back, &mut out);
                let _ = out.shutdown(Shutdown::Both);
                let _ = back.shutdown(Shutdown::Both);
                gate.0
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .remove(&key);
            })?;
        let gate = self.clone();
        std::thread::Builder::new()
            .name("phone-request".into())
            .spawn(move || {
                let mut buf = [0; 8192];
                while let Ok(n) = phone.read(&mut buf) {
                    if n == 0 {
                        break;
                    }
                    if let Some(c) = gate
                        .0
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .get_mut(&key)
                    {
                        c.since.get_or_insert_with(Instant::now);
                    }
                    if server.write_all(&buf[..n]).is_err() {
                        break;
                    }
                }
                let _ = server.shutdown(Shutdown::Write);
            })?;
        Ok(())
    }

    pub(super) fn peer(&self, request: &Request) -> Option<IpAddr> {
        let addr = request.remote_addr()?;
        self.0.lock().ok()?.get(addr).map(|c| c.ip)
    }

    pub(super) fn complete(&self, request: &Request) -> bool {
        let mut active = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(c) = request.remote_addr().and_then(|a| active.get_mut(a)) else {
            return false;
        };
        c.since
            .take()
            .is_none_or(|t| t.elapsed() < Duration::from_secs(5))
    }
}

pub(super) fn read(mut request: Request, pairing: bool) -> Option<(Request, String)> {
    let limit = if pairing { 1024 } else { 64 * 1024 };
    let Some(size) = request.body_length().filter(|n| *n <= limit) else {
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
