//! Loopback HTTPS proxy that keeps an `https://` camera's password off `ffmpeg`'s command line
//! and enforces trust-on-first-use certificate pinning via [`cert_trust::check_camera_cert`].
//!
//! ## Activation note (coordinator)
//!
//! `rustls` is already declared in the workspace `Cargo.toml` and locked in `Cargo.lock`
//! (`rustls = { version = "0.23", default-features = false, features = ["ring", "std", "tls12"] }`),
//! but is not yet listed under `[dependencies]` in `crates/lumap-sources/Cargo.toml`.
//! To activate this module:
//! 1. Add `rustls.workspace = true` to `crates/lumap-sources/Cargo.toml` under `[dependencies]`.
//! 2. In `crates/lumap-sources/src/live_input/camera/netcam.rs`, declare
//!    `#[path = "netcam_https_proxy.rs"] mod https_proxy;` and route `https://` streams with
//!    credentials through `HttpsAuthProxy::start(scope, url, creds, connect_timeout)`.

use super::super::actioncam_connect;
use super::super::cert_trust::{check_camera_cert, CertDecision};
use super::super::lock;
use super::super::netcam_moves::redirect_refused_message;
use super::super::netcam_wakeup::{
    parse_http_head, parse_http_url, resolve_socket_addr, ParsedHttpUrl,
};
use super::http_proxy::{
    build_upstream_request, constant_time_eq, fresh_token, parse_request_line,
    read_raw_head_with_timeout, write_all_checking_stop, ACCEPT_POLL, HEAD_TIMEOUT, IO_POLL,
};
use super::CameraCredentials;
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::{verify_tls12_signature, verify_tls13_signature, CryptoProvider};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{
    ClientConfig, ClientConnection, DigitallySignedStruct, Error as TlsError, SignatureScheme,
    StreamOwned,
};
use std::io::{ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// Running loopback TLS-terminating proxy for one `https://` camera stream. Dropping it stops
/// the listener thread.
pub(super) struct HttpsAuthProxy {
    local_url: String,
    stop: Arc<AtomicBool>,
    last_error: Arc<Mutex<Option<String>>>,
    worker: Option<JoinHandle<()>>,
}

impl HttpsAuthProxy {
    /// Starts a loopback-only authenticating proxy for `upstream_url` (`https://` only).
    ///
    /// Presents a local `http://127.0.0.1:<port>/<token>` URL to `ffmpeg` while connecting to the
    /// camera over TLS with TOFU certificate verification against `scope`.
    ///
    /// # Errors
    /// If `upstream_url` is not a valid `https://` URL, TLS configuration fails, or binding
    /// loopback fails.
    pub(super) fn start(
        scope: u64,
        upstream_url: &str,
        creds: CameraCredentials,
        connect_timeout: Duration,
    ) -> Result<Self, String> {
        let upstream = parse_http_url(upstream_url)?;
        if upstream.scheme != "https" {
            return Err("loopback TLS auth proxy supports https:// cameras only".into());
        }
        let listener = TcpListener::bind(("127.0.0.1", 0))
            .map_err(|e| format!("could not start local TLS camera proxy: {e}"))?;
        let port = listener
            .local_addr()
            .map_err(|e| format!("could not read local TLS camera proxy port: {e}"))?
            .port();
        listener
            .set_nonblocking(true)
            .map_err(|e| format!("could not configure local TLS camera proxy: {e}"))?;

        let token = fresh_token();
        let expected_path = format!("/{token}");
        let local_url = format!("http://127.0.0.1:{port}{expected_path}");
        let stop = Arc::new(AtomicBool::new(false));
        let last_error = Arc::new(Mutex::new(None));
        let tls_config = build_tofu_client_config(scope, upstream_url, Arc::clone(&last_error))?;

        let w_stop = Arc::clone(&stop);
        let w_err = Arc::clone(&last_error);
        let worker = std::thread::Builder::new()
            .name("lumap-netcam-tls-proxy".into())
            .spawn(move || {
                serve_loop(
                    &listener,
                    &upstream,
                    &creds,
                    &expected_path,
                    &tls_config,
                    connect_timeout,
                    &w_stop,
                    &w_err,
                );
            })
            .map_err(|e| format!("could not spawn local TLS camera proxy thread: {e}"))?;

        Ok(Self {
            local_url,
            stop,
            last_error,
            worker: Some(worker),
        })
    }

    /// Loopback URL to hand to `ffmpeg` (contains no username, password, or upstream host).
    pub(super) fn local_url(&self) -> &str {
        &self.local_url
    }

    /// Returns the certificate-change, redirect, or proxy error recorded while forwarding.
    pub(super) fn last_error(&self) -> Option<String> {
        lock(&self.last_error).clone()
    }

    /// Shared handle to the refusal reason for post-startup stream errors.
    pub(super) fn error_handle(&self) -> Arc<Mutex<Option<String>>> {
        Arc::clone(&self.last_error)
    }
}

impl Drop for HttpsAuthProxy {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

fn build_tofu_client_config(
    scope: u64,
    upstream_url: &str,
    last_error: Arc<Mutex<Option<String>>>,
) -> Result<Arc<ClientConfig>, String> {
    #[allow(deprecated)]
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let verifier = Arc::new(TofuCertVerifier {
        scope,
        url: upstream_url.to_string(),
        last_error,
        provider: Arc::clone(&provider),
    });
    let config = ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|e| format!("could not configure TLS protocol versions: {e}"))?
        .dangerous()
        .with_custom_certificate_verifier(verifier)
        .with_no_client_auth();
    Ok(Arc::new(config))
}

#[derive(Debug)]
struct TofuCertVerifier {
    scope: u64,
    url: String,
    last_error: Arc<Mutex<Option<String>>>,
    provider: Arc<CryptoProvider>,
}

impl ServerCertVerifier for TofuCertVerifier {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, TlsError> {
        match check_camera_cert(self.scope, &self.url, end_entity.as_ref()) {
            CertDecision::TrustedFirstSeen { .. } | CertDecision::Matched { .. } => {
                Ok(ServerCertVerified::assertion())
            }
            CertDecision::Changed { message, .. } => {
                *lock(&self.last_error) = Some(message.clone());
                Err(TlsError::General(message))
            }
        }
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, TlsError> {
        verify_tls12_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, TlsError> {
        verify_tls13_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.provider
            .signature_verification_algorithms
            .supported_schemes()
    }
}

#[allow(clippy::too_many_arguments)]
fn serve_loop(
    listener: &TcpListener,
    upstream: &ParsedHttpUrl,
    creds: &CameraCredentials,
    expected_path: &str,
    tls_config: &Arc<ClientConfig>,
    connect_timeout: Duration,
    stop: &AtomicBool,
    last_error: &Mutex<Option<String>>,
) {
    while !stop.load(Ordering::Acquire) {
        match listener.accept() {
            Ok((client, _)) => {
                let _ = client.set_nonblocking(false);
                handle_client(
                    client,
                    upstream,
                    creds,
                    expected_path,
                    tls_config,
                    connect_timeout,
                    stop,
                    last_error,
                );
            }
            Err(e) if e.kind() == ErrorKind::WouldBlock => {
                std::thread::sleep(ACCEPT_POLL);
            }
            Err(e) if e.kind() == ErrorKind::Interrupted => {}
            Err(_) => break,
        }
    }
}

fn reply_status(client: &mut TcpStream, status: &[u8], stop: &AtomicBool) {
    let _ = write_all_checking_stop(client, status, stop);
}

#[allow(clippy::too_many_arguments)]
fn handle_client(
    mut client: TcpStream,
    upstream: &ParsedHttpUrl,
    creds: &CameraCredentials,
    expected_path: &str,
    tls_config: &Arc<ClientConfig>,
    connect_timeout: Duration,
    stop: &AtomicBool,
    last_error: &Mutex<Option<String>>,
) {
    let _ = client.set_nodelay(true);
    let _ = client.set_write_timeout(Some(IO_POLL));
    let Ok((req_head, _)) =
        read_raw_head_with_timeout(&mut client, Instant::now() + HEAD_TIMEOUT, stop, |s, d| {
            let _ = s.set_read_timeout(Some(d));
        })
    else {
        return;
    };
    let req_text = String::from_utf8_lossy(&req_head);
    let Some((method, target)) = parse_request_line(&req_text) else {
        return reply_status(
            &mut client,
            b"HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            stop,
        );
    };
    let target_path = target.split('?').next().unwrap_or(target);
    if !constant_time_eq(target_path.as_bytes(), expected_path.as_bytes())
        || !matches!(method, "GET" | "HEAD")
    {
        return reply_status(
            &mut client,
            b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            stop,
        );
    }

    let Ok(mut remote) = open_tls_stream(upstream, tls_config, connect_timeout, last_error) else {
        return reply_status(
            &mut client,
            b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            stop,
        );
    };

    let forward = build_upstream_request(method, upstream, creds, &req_text);
    if remote.write_all(forward.as_bytes()).is_err() || remote.flush().is_err() {
        return reply_status(
            &mut client,
            b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            stop,
        );
    }
    forward_response(&mut client, &mut remote, stop, last_error);
}

fn open_tls_stream(
    upstream: &ParsedHttpUrl,
    tls_config: &Arc<ClientConfig>,
    connect_timeout: Duration,
    last_error: &Mutex<Option<String>>,
) -> Result<StreamOwned<ClientConnection, TcpStream>, String> {
    let addr = resolve_socket_addr(&upstream.host, upstream.port, false)?;
    let tcp = actioncam_connect::connect(addr, None, connect_timeout)
        .map_err(|e| format!("could not connect to camera: {e}"))?;
    let _ = tcp.set_nodelay(true);
    let _ = tcp.set_write_timeout(Some(connect_timeout));
    let _ = tcp.set_read_timeout(Some(connect_timeout));
    let server_name = ServerName::try_from(upstream.host.clone())
        .map_err(|_| format!("invalid TLS camera host {}", upstream.host))?;
    let conn = ClientConnection::new(Arc::clone(tls_config), server_name)
        .map_err(|e| format!("could not start TLS handshake: {e}"))?;
    let mut tls = StreamOwned::new(conn, tcp);
    if let Err(e) = tls.flush() {
        let mut slot = lock(last_error);
        if slot.is_none() {
            *slot = Some(format!("TLS connection failed: {e}"));
        }
        return Err(format!("TLS connection failed: {e}"));
    }
    Ok(tls)
}

fn forward_response(
    client: &mut TcpStream,
    remote: &mut StreamOwned<ClientConnection, TcpStream>,
    stop: &AtomicBool,
    last_error: &Mutex<Option<String>>,
) {
    let Ok((resp_head_bytes, initial_body)) =
        read_raw_head_with_timeout(remote, Instant::now() + HEAD_TIMEOUT, stop, |s, d| {
            let _ = s.sock.set_read_timeout(Some(d));
        })
    else {
        return;
    };
    let Ok(head) = parse_http_head(&resp_head_bytes) else {
        return;
    };
    if (300..400).contains(&head.status) {
        let msg = redirect_refused_message(head.status, head.location.as_deref());
        *lock(last_error) = Some(msg);
        return reply_status(
            client,
            b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            stop,
        );
    }
    if !write_all_checking_stop(client, &resp_head_bytes, stop)
        || !write_all_checking_stop(client, b"\r\n\r\n", stop)
        || (!initial_body.is_empty() && !write_all_checking_stop(client, &initial_body, stop))
    {
        return;
    }

    let _ = remote.sock.set_read_timeout(Some(IO_POLL));
    let mut buf = [0_u8; 16 * 1024];
    while !stop.load(Ordering::Acquire) {
        match remote.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                if !write_all_checking_stop(client, &buf[..n], stop) {
                    break;
                }
            }
            Err(e)
                if matches!(
                    e.kind(),
                    ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted
                ) => {}
            Err(_) => break,
        }
    }
}
