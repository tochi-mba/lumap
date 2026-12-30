//! Strictly LAN-local outbound Home Assistant / webhook dispatch and host validation.

use crate::http_client::{Deadline, HttpResponse};
use lumap_core::crypto::is_metadata_ip;
use lumap_core::smart_home::{SmartHomeTarget, REDACTED};
use std::fmt;
use std::net::{IpAddr, Ipv6Addr, SocketAddr, TcpStream, ToSocketAddrs};
use std::sync::mpsc::{self, Receiver, SyncSender, TryRecvError, TrySendError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

mod address;
pub use address::{address_of, call_address, CallAddress};

/// Strict connect, write, and read timeout for outbound webhook calls.
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(2);

/// Maximum queued outbound webhook calls before dropping new ones so the frame loop never stalls.
pub const WORKER_QUEUE_CAP: usize = 32;

/// Parsed HTTP scheme.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HttpScheme {
    /// Plain HTTP (`http://`).
    Http,
    /// HTTPS (`https://`).
    Https,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ParsedUrl {
    scheme: HttpScheme,
    host: String,
    port: u16,
    base_path: String,
}

impl ParsedUrl {
    fn host_port(&self) -> String {
        if self.host.contains(':') {
            format!("[{}]:{}", self.host, self.port)
        } else {
            format!("{}:{}", self.host, self.port)
        }
    }
}

fn parse_http_url(raw: &str) -> Option<ParsedUrl> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.bytes().any(|b| b.is_ascii_control() || b == b' ') {
        return None;
    }
    let (scheme, rest, default_port) = if trimmed
        .get(..7)
        .is_some_and(|p| p.eq_ignore_ascii_case("http://"))
    {
        (HttpScheme::Http, &trimmed[7..], 80)
    } else if trimmed
        .get(..8)
        .is_some_and(|p| p.eq_ignore_ascii_case("https://"))
    {
        (HttpScheme::Https, &trimmed[8..], 443)
    } else {
        return None;
    };

    let (authority, path_and_more) = match rest.find(['/', '?', '#']) {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, ""),
    };
    if authority.is_empty() || authority.contains('@') {
        return None;
    }
    // Strip query/fragment if someone put them in the base URL; keep path only.
    let raw_path = path_and_more.split(['?', '#']).next().unwrap_or("");
    let base_path = raw_path.trim_end_matches('/').to_string();

    let (host, port) = parse_authority(authority, default_port)?;
    Some(ParsedUrl {
        scheme,
        host,
        port,
        base_path,
    })
}

fn parse_authority(authority: &str, default_port: u16) -> Option<(String, u16)> {
    if let Some(after_open) = authority.strip_prefix('[') {
        let close = after_open.find(']')?;
        let host = &after_open[..close];
        if host.is_empty() || host.parse::<Ipv6Addr>().is_err() {
            return None;
        }
        let tail = &after_open[close + 1..];
        let port = if tail.is_empty() {
            default_port
        } else {
            let port_str = tail.strip_prefix(':')?;
            let p: u16 = port_str.parse().ok()?;
            if p == 0 {
                return None;
            }
            p
        };
        return Some((host.to_ascii_lowercase(), port));
    }

    let (host_raw, port) = match authority.split_once(':') {
        Some((h, p_str)) => {
            if p_str.contains(':') {
                return None;
            }
            let p: u16 = p_str.parse().ok()?;
            if p == 0 {
                return None;
            }
            (h, p)
        }
        None => (authority, default_port),
    };

    let host = host_raw.trim_end_matches('.').to_ascii_lowercase();
    if host.is_empty() {
        return None;
    }
    Some((host, port))
}

fn is_metadata_host(host: &str) -> bool {
    let h = host.trim_end_matches('.').to_ascii_lowercase();
    h == "metadata.google.internal"
        || h.ends_with(".metadata.google.internal")
        || h == "metadata.goog"
        || matches!(
            h.as_str(),
            "169.254.169.254" | "169.254.170.2" | "169.254.169.253"
        )
}

/// True when `ip` is a LAN-safe address (loopback, RFC1918, RFC4193 ULA, or non-metadata link-local).
#[must_use]
pub fn is_lan_ip(ip: IpAddr) -> bool {
    if is_metadata_ip(ip) {
        return false;
    }
    match ip {
        IpAddr::V4(v4) => {
            !v4.is_unspecified() && (v4.is_loopback() || v4.is_private() || v4.is_link_local())
        }
        IpAddr::V6(v6) => {
            if let Some(mapped) = v6.to_ipv4_mapped() {
                return is_lan_ip(IpAddr::V4(mapped));
            }
            if v6.is_unspecified() {
                return false;
            }
            let first = v6.segments()[0];
            let is_ula = (first & 0xfe00) == 0xfc00;
            let is_link_local = (first & 0xffc0) == 0xfe80;
            v6.is_loopback() || is_ula || is_link_local
        }
    }
}

fn is_valid_dns_hostname(host: &str) -> bool {
    if host.is_empty() || host.len() > 253 {
        return false;
    }
    host.split('.').all(|label| {
        !label.is_empty()
            && label.len() <= 63
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-')
    })
}

fn is_lan_hostname(host: &str) -> bool {
    if !is_valid_dns_hostname(host) {
        return false;
    }
    if host == "localhost"
        || host
            .rsplit_once('.')
            .is_some_and(|(base, tld)| !base.is_empty() && (tld == "localhost" || tld == "local"))
    {
        return true;
    }
    // Single-label local hostname (e.g. `homeassistant`), excluding numeric/hex IP obfuscations.
    !host.contains('.') && !host.starts_with("0x") && host.bytes().any(|b| b.is_ascii_alphabetic())
}

fn is_allowed_ip(ip: IpAddr, allow_non_lan: bool) -> bool {
    if is_metadata_ip(ip) {
        return false;
    }
    allow_non_lan || is_lan_ip(ip)
}

/// True when `url` explicitly points at a blocked cloud metadata host or IP.
#[must_use]
pub fn is_metadata_url(url: &str) -> bool {
    let Some(parsed) = parse_http_url(url) else {
        return false;
    };
    if is_metadata_host(&parsed.host) {
        return true;
    }
    parsed.host.parse::<IpAddr>().is_ok_and(is_metadata_ip)
}

/// Validates that `url` targets `http://` or `https://` on loopback, RFC1918, `.local` /
/// single-label LAN hostnames, RFC4193 ULA, or non-metadata link-local unless `allow_non_lan`
/// is true. Cloud metadata addresses (`169.254.169.254` / `metadata.google.internal`) are
/// ALWAYS rejected regardless of `allow_non_lan`.
#[must_use]
pub fn is_lan_url(url: &str, allow_non_lan: bool) -> bool {
    let Some(parsed) = parse_http_url(url) else {
        return false;
    };
    if is_metadata_host(&parsed.host) {
        return false;
    }
    if let Ok(ip) = parsed.host.parse::<IpAddr>() {
        return is_allowed_ip(ip, allow_non_lan);
    }
    if !is_valid_dns_hostname(&parsed.host) {
        return false;
    }
    allow_non_lan || is_lan_hostname(&parsed.host)
}

/// Prepared outbound HTTP request with redacted `Debug` output for bearer tokens.
#[derive(Clone, PartialEq, Eq)]
pub struct BuiltWebhookRequest {
    /// Target URL scheme.
    pub scheme: HttpScheme,
    /// `host:port` (or `[ipv6]:port`) authority for TCP connection and `Host` header.
    pub host_port: String,
    /// Request path starting with `/`.
    pub path: String,
    /// Normalized JSON request body.
    pub body: String,
    bearer_token: Option<String>,
}

impl fmt::Debug for BuiltWebhookRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let tok = if self.bearer_token.is_some() {
            REDACTED
        } else {
            ""
        };
        f.debug_struct("BuiltWebhookRequest")
            .field("scheme", &self.scheme)
            .field("host_port", &self.host_port)
            .field("path", &self.path)
            .field("body", &self.body)
            .field("bearer_token", &tok)
            .finish()
    }
}

impl BuiltWebhookRequest {
    /// Returns the outbound HTTP headers, including `Authorization: Bearer ...` when configured.
    #[must_use]
    pub fn headers(&self) -> Vec<(String, String)> {
        let mut out = vec![
            ("Content-Type".into(), "application/json".into()),
            ("Accept".into(), "application/json".into()),
        ];
        if let Some(token) = &self.bearer_token {
            out.push(("Authorization".into(), format!("Bearer {token}")));
        }
        out
    }
}

fn clean_token(raw: &str) -> Result<Option<String>, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    if trimmed.bytes().any(|b| b == b'\r' || b == b'\n') {
        return Err("Access token contains invalid newline characters.".into());
    }
    Ok(Some(trimmed.to_string()))
}

fn parse_ha_service(service: &str) -> Result<(&str, &str), String> {
    let trimmed = service.trim();
    if trimmed.is_empty() {
        return Err("Enter a Home Assistant service such as light.turn_off.".into());
    }
    let (domain, svc) = trimmed
        .split_once('.')
        .or_else(|| trimmed.split_once('/'))
        .ok_or_else(|| {
            format!("Home Assistant service {trimmed:?} must look like domain.service (e.g. light.turn_off).")
        })?;
    let valid_part = |s: &str| {
        !s.is_empty()
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    };
    if !valid_part(domain) || !valid_part(svc) {
        return Err(format!(
            "Home Assistant service {trimmed:?} contains unsupported characters."
        ));
    }
    Ok((domain, svc))
}

fn normalize_json_body(payload_json: &str) -> Result<String, String> {
    let trimmed = payload_json.trim();
    if trimmed.is_empty() {
        return Ok("{}".to_string());
    }
    serde_json::from_str::<serde_json::Value>(trimmed)
        .map_err(|e| format!("Invalid JSON payload: {e}"))?;
    Ok(trimmed.to_string())
}

/// Validates policy + inputs and builds a [`BuiltWebhookRequest`] without performing network I/O.
pub fn build_request(
    target: &SmartHomeTarget,
    service: &str,
    payload_json: &str,
    allow_non_lan: bool,
) -> Result<BuiltWebhookRequest, String> {
    if !is_lan_url(&target.url, allow_non_lan) {
        if is_metadata_url(&target.url) {
            return Err("Blocked cloud metadata address for safety.".into());
        }
        return Err(
            "Address is invalid or outside your local network. Enable \"Allow internet addresses outside my home network\" to use remote hosts."
                .into(),
        );
    }
    let parsed = parse_http_url(&target.url)
        .ok_or_else(|| "Enter a valid http:// or https:// address.".to_string())?;
    let body = normalize_json_body(payload_json)?;
    let bearer_token = clean_token(&target.bearer_token)?;
    if parsed.scheme == HttpScheme::Http && allow_non_lan && bearer_token.is_some() {
        if let Ok(ip) = parsed.host.parse::<IpAddr>() {
            if !is_lan_ip(ip) {
                return Err("Refusing to send an access token over plain http:// to a non-LAN address.".into());
            }
        }
    }
    let path = if target.is_home_assistant {
        let (domain, svc) = parse_ha_service(service)?;
        format!("{}/api/services/{domain}/{svc}", parsed.base_path)
    } else if parsed.base_path.is_empty() {
        "/".to_string()
    } else {
        parsed.base_path.clone()
    };

    Ok(BuiltWebhookRequest {
        scheme: parsed.scheme,
        host_port: parsed.host_port(),
        path,
        body,
        bearer_token,
    })
}

fn resolve_checked(host_port: &str, allow_non_lan: bool) -> Result<Vec<SocketAddr>, String> {
    let addrs: Vec<SocketAddr> = host_port
        .to_socket_addrs()
        .map_err(|e| format!("Could not resolve {host_port}: {e}"))?
        .collect();
    if addrs.is_empty() {
        return Err(format!("Could not resolve {host_port}."));
    }
    for addr in &addrs {
        if !is_allowed_ip(addr.ip(), allow_non_lan) {
            if is_metadata_ip(addr.ip()) {
                return Err("Blocked resolved cloud metadata IP address for safety.".into());
            }
            return Err(format!(
                "Resolved address {} is outside your local network.",
                addr.ip()
            ));
        }
    }
    Ok(addrs)
}

fn connect_bounded(addrs: &[SocketAddr], timeout: Duration) -> Result<TcpStream, String> {
    let mut last_err = None;
    for addr in addrs {
        match TcpStream::connect_timeout(addr, timeout) {
            Ok(stream) => {
                stream
                    .set_read_timeout(Some(timeout))
                    .map_err(|e| format!("Could not set read timeout: {e}"))?;
                stream
                    .set_write_timeout(Some(timeout))
                    .map_err(|e| format!("Could not set write timeout: {e}"))?;
                return Ok(stream);
            }
            Err(e) => last_err = Some(e),
        }
    }
    Err(last_err.map_or_else(
        || "Could not connect to target.".into(),
        |e| format!("Connection failed: {e}"),
    ))
}

fn execute_http(
    method: &str,
    scheme: HttpScheme,
    host_port: &str,
    path: &str,
    body: Option<&str>,
    bearer_token: Option<&str>,
    allow_non_lan: bool,
    timeout: Duration,
) -> Result<HttpResponse, String> {
    if scheme == HttpScheme::Https {
        return Err(
            "HTTPS targets are not supported yet for outbound webhooks; use http:// on your local network."
                .into(),
        );
    }
    // One deadline for the whole exchange: connecting, sending and the full answer.
    let until = Instant::now() + timeout;
    let addrs = resolve_checked(host_port, allow_non_lan)?;
    if allow_non_lan
        && bearer_token.is_some_and(|t| !t.is_empty())
        && addrs.iter().any(|a| !is_lan_ip(a.ip()))
    {
        return Err("Refusing to send an access token over plain http:// to a non-LAN address.".into());
    }
    let mut stream = Deadline::new(connect_bounded(&addrs, timeout)?, until);
    let auth = bearer_token
        .filter(|t| !t.is_empty())
        .map_or_else(String::new, |t| format!("Authorization: Bearer {t}\r\n"));
    let body_bytes = body.map_or(&[][..], str::as_bytes);
    let content_headers = if body.is_some() {
        format!(
            "Content-Type: application/json\r\nContent-Length: {}\r\n",
            body_bytes.len()
        )
    } else {
        String::new()
    };
    let head = format!(
        "{method} {path} HTTP/1.1\r\nHost: {host_port}\r\n{auth}Accept: application/json\r\n\
         {content_headers}Connection: close\r\n\r\n"
    );
    let mut wire = head.into_bytes();
    if !body_bytes.is_empty() {
        wire.extend_from_slice(body_bytes);
    }
    stream
        .send(&wire)
        .map_err(|e| format!("Request failed: {e}"))?;
    stream
        .receive()
        .map_err(|e| format!("Hub did not respond in time: {e}"))
}

/// Dispatches an outbound webhook or Home Assistant service call with the default LAN-only policy.
pub fn send_target(
    target: &SmartHomeTarget,
    service: &str,
    payload_json: &str,
) -> Result<(), String> {
    send_target_with_policy(target, service, payload_json, false, DEFAULT_TIMEOUT).map(|_| ())
}

/// Dispatches an outbound webhook or Home Assistant service call with explicit policy and timeout.
pub fn send_target_with_policy(
    target: &SmartHomeTarget,
    service: &str,
    payload_json: &str,
    allow_non_lan: bool,
    timeout: Duration,
) -> Result<u16, String> {
    let req = build_request(target, service, payload_json, allow_non_lan)?;
    let resp = execute_http(
        "POST",
        req.scheme,
        &req.host_port,
        &req.path,
        Some(&req.body),
        req.bearer_token.as_deref(),
        allow_non_lan,
        timeout,
    )?;
    if (200..300).contains(&resp.status) {
        Ok(resp.status)
    } else if resp.status == 401 || resp.status == 403 {
        Err(format!(
            "Target rejected the access token (HTTP {}).",
            resp.status
        ))
    } else {
        Err(refused(resp.status))
    }
}

/// What an answer that is neither a yes nor a refused token means. A redirect is an answer like
/// any other: it is never followed, so a yes to one address is never a yes to where it points.
fn refused(status: u16) -> String {
    if (300..400).contains(&status) {
        format!(
            "Target pointed to another address (HTTP {status}); lumap does not follow it. Enter \
             the address it moved to."
        )
    } else {
        format!("Target returned HTTP {status}.")
    }
}

/// Synchronously checks connectivity to a smart home target (`GET /api/` for Home Assistant,
/// `POST` `{}` for generic webhooks) with [`DEFAULT_TIMEOUT`]. Suitable for a background UI thread.
pub fn test_connection(target: &SmartHomeTarget, allow_non_lan: bool) -> Result<String, String> {
    test_connection_with_timeout(target, allow_non_lan, DEFAULT_TIMEOUT)
}

/// [`test_connection`] with a caller-supplied timeout.
pub fn test_connection_with_timeout(
    target: &SmartHomeTarget,
    allow_non_lan: bool,
    timeout: Duration,
) -> Result<String, String> {
    if !is_lan_url(&target.url, allow_non_lan) {
        if is_metadata_url(&target.url) {
            return Err("Blocked cloud metadata address for safety.".into());
        }
        return Err(
            "Address is outside your local network. Enable \"Allow internet addresses outside my home network\" to test it."
                .into(),
        );
    }
    let parsed = parse_http_url(&target.url)
        .ok_or_else(|| "Enter a valid http:// or https:// address.".to_string())?;
    let bearer_token = clean_token(&target.bearer_token)?;
    if parsed.scheme == HttpScheme::Http && allow_non_lan && bearer_token.is_some() {
        if let Ok(ip) = parsed.host.parse::<IpAddr>() {
            if !is_lan_ip(ip) {
                return Err("Refusing to send an access token over plain http:// to a non-LAN address.".into());
            }
        }
    }
    let (method, path, body) = if target.is_home_assistant {
        ("GET", format!("{}/api/", parsed.base_path), None)
    } else {
        let p = if parsed.base_path.is_empty() {
            "/".to_string()
        } else {
            parsed.base_path.clone()
        };
        ("POST", p, Some("{}"))
    };
    let resp = execute_http(
        method,
        parsed.scheme,
        &parsed.host_port(),
        &path,
        body,
        bearer_token.as_deref(),
        allow_non_lan,
        timeout,
    )?;
    if (200..300).contains(&resp.status) {
        Ok(if target.is_home_assistant {
            "Connected to Home Assistant".into()
        } else {
            "Connected to webhook endpoint".into()
        })
    } else if resp.status == 401 || resp.status == 403 {
        Err(format!("Access token was rejected (HTTP {}).", resp.status))
    } else {
        Err(refused(resp.status))
    }
}

/// Queued outbound webhook job executed on the background worker thread.
#[derive(Debug, Clone)]
pub struct WebhookJob {
    /// Target configuration (token is redacted in `Debug`).
    pub target: SmartHomeTarget,
    /// Home Assistant service (`"domain.service"`).
    pub service: String,
    /// JSON body string.
    pub payload_json: String,
    /// Explicit non-LAN host override flag.
    pub allow_non_lan: bool,
}

/// Result of a completed background webhook call (never carries secrets).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebhookResult {
    /// Target id that was called.
    pub target_id: String,
    /// Target display name.
    pub target_name: String,
    /// True when the HTTP call succeeded (2xx).
    pub ok: bool,
    /// Plain-English status summary.
    pub message: String,
}

/// Non-blocking bounded background worker for outbound smart home / webhook calls.
pub struct WebhookDispatcher {
    tx: Option<SyncSender<WebhookJob>>,
    results_rx: Receiver<WebhookResult>,
    thread: Option<JoinHandle<()>>,
    timeout: Duration,
}

impl fmt::Debug for WebhookDispatcher {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WebhookDispatcher")
            .field("timeout", &self.timeout)
            .finish_non_exhaustive()
    }
}

impl Default for WebhookDispatcher {
    fn default() -> Self {
        Self::new()
    }
}

impl WebhookDispatcher {
    /// Spawns a bounded background webhook worker with [`DEFAULT_TIMEOUT`].
    #[must_use]
    pub fn new() -> Self {
        Self::with_timeout(DEFAULT_TIMEOUT)
    }

    /// Spawns a bounded background webhook worker with a custom connect/read/write `timeout`.
    #[must_use]
    pub fn with_timeout(timeout: Duration) -> Self {
        let (tx, rx) = mpsc::sync_channel::<WebhookJob>(WORKER_QUEUE_CAP);
        let (res_tx, results_rx) = mpsc::channel::<WebhookResult>();
        let thread = std::thread::Builder::new()
            .name("lumap-webhook".into())
            .spawn(move || {
                while let Ok(job) = rx.recv() {
                    let target_name = job.target.display_name().to_string();
                    let target_id = job.target.id.clone();
                    let outcome = send_target_with_policy(
                        &job.target,
                        &job.service,
                        &job.payload_json,
                        job.allow_non_lan,
                        timeout,
                    );
                    let result = match outcome {
                        Ok(status) => WebhookResult {
                            target_id,
                            target_name,
                            ok: true,
                            message: format!("Sent (HTTP {status})"),
                        },
                        Err(err) => {
                            // The reason may name the home's address, which the log never does:
                            // it is on the target's card.
                            log::warn!("smart home webhook {target_id:?} failed");
                            WebhookResult {
                                target_id,
                                target_name,
                                ok: false,
                                message: err,
                            }
                        }
                    };
                    if res_tx.send(result).is_err() {
                        break;
                    }
                }
            })
            .ok();
        Self {
            tx: Some(tx),
            results_rx,
            thread,
            timeout,
        }
    }

    /// Validates and enqueues a job without blocking the caller or projector frame loop.
    pub fn enqueue(
        &self,
        target: SmartHomeTarget,
        service: String,
        payload_json: String,
        allow_non_lan: bool,
    ) -> Result<(), String> {
        // Validate URL, service, token, and JSON syntax before queuing.
        let _ = build_request(&target, &service, &payload_json, allow_non_lan)?;
        let Some(tx) = &self.tx else {
            return Err("Smart home worker is shut down.".into());
        };
        tx.try_send(WebhookJob {
            target,
            service,
            payload_json,
            allow_non_lan,
        })
        .map_err(|e| match e {
            TrySendError::Full(_) => {
                "Smart home queue is full; skipped call to keep the show smooth.".into()
            }
            TrySendError::Disconnected(_) => "Smart home worker stopped.".into(),
        })
    }

    /// Drains any completed webhook results without blocking.
    #[must_use]
    pub fn drain_results(&self) -> Vec<WebhookResult> {
        let mut out = Vec::new();
        loop {
            match self.results_rx.try_recv() {
                Ok(res) => out.push(res),
                Err(TryRecvError::Empty | TryRecvError::Disconnected) => return out,
            }
        }
    }
}

impl Drop for WebhookDispatcher {
    fn drop(&mut self) {
        self.tx.take();
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::time::Instant;

    #[test]
    fn lan_url_validation_allows_lan_and_blocks_public_and_metadata() {
        // Permitted local & LAN addresses
        for ok_url in [
            "http://127.0.0.1:8123",
            "http://[::1]:8123",
            "http://localhost:8123",
            "http://homeassistant.local:8123",
            "http://homeassistant:8123",
            "http://10.0.0.42:8123",
            "http://172.16.4.10:8123",
            "http://172.31.255.254:80",
            "http://192.168.1.50:8123",
            "http://[fd12:3456::1]:8123",
            "http://[fe80::1]:8123",
            "http://169.254.10.20:8080",
            "https://homeassistant.local:8123/api",
        ] {
            assert!(
                is_lan_url(ok_url, false),
                "expected LAN URL allowed: {ok_url}"
            );
        }

        // Rejected public & non-LAN addresses when allow_non_lan == false
        for non_lan in [
            "http://8.8.8.8/hook",
            "https://example.com/webhook",
            "http://172.32.0.1:8123",
            "http://11.0.0.1:8123",
            "http://0.0.0.0:8123",
            "http://2130706433:8123",
            "http://0x7f000001:8123",
            "ftp://127.0.0.1/file",
            "http://user:pass@127.0.0.1:8123",
            "",
        ] {
            assert!(
                !is_lan_url(non_lan, false),
                "expected rejected when !allow_non_lan: {non_lan}"
            );
        }

        // Public hosts allowed when explicitly opted in
        assert!(is_lan_url("https://example.com/webhook", true));
        assert!(is_lan_url("http://8.8.8.8:8080/hook", true));

        // Cloud metadata ALWAYS rejected even when allow_non_lan == true
        for meta in [
            "http://169.254.169.254/latest/meta-data/",
            "https://169.254.169.254/metadata/v1",
            "http://[::ffff:169.254.169.254]/latest/meta-data/",
            "http://[fd00:ec2::254]/latest/meta-data/",
            "http://metadata.google.internal/computeMetadata/v1/",
            "http://sub.metadata.google.internal./",
        ] {
            assert!(
                !is_lan_url(meta, false),
                "metadata must fail (lan-only): {meta}"
            );
            assert!(
                !is_lan_url(meta, true),
                "metadata must fail (allow_non_lan): {meta}"
            );
        }
    }

    #[test]
    fn builds_home_assistant_rest_call_and_redacts_token_in_debug() {
        let target = SmartHomeTarget {
            id: "ha".into(),
            name: "Living Room HA".into(),
            url: "http://127.0.0.1:8123/".into(),
            bearer_token: "ha-secret-jwt-token".into(),
            is_home_assistant: true,
        };
        let req = build_request(
            &target,
            "light.turn_off",
            r#"{"entity_id":"light.ceiling"}"#,
            false,
        )
        .unwrap();
        assert_eq!(req.host_port, "127.0.0.1:8123");
        assert_eq!(req.path, "/api/services/light/turn_off");
        assert_eq!(req.body, r#"{"entity_id":"light.ceiling"}"#);
        let headers = req.headers();
        assert!(headers
            .iter()
            .any(|(k, v)| k == "Authorization" && v == "Bearer ha-secret-jwt-token"));
        let dbg = format!("{req:?}");
        assert!(!dbg.contains("ha-secret-jwt-token"));
        assert!(dbg.contains(REDACTED));
    }

    #[test]
    fn sends_real_home_assistant_request_and_tests_connection() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            let mut captured = Vec::new();
            for _ in 0..2 {
                let (mut sock, _) = listener.accept().unwrap();
                let mut raw = Vec::new();
                let mut chunk = [0u8; 512];
                let header_end = loop {
                    let n = sock.read(&mut chunk).unwrap();
                    assert!(n > 0, "unexpected EOF before headers");
                    raw.extend_from_slice(&chunk[..n]);
                    if let Some(pos) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
                        break pos + 4;
                    }
                };
                let head_str = String::from_utf8_lossy(&raw[..header_end]).into_owned();
                let content_len: usize = head_str
                    .lines()
                    .find_map(|line| {
                        let (k, v) = line.split_once(':')?;
                        k.trim()
                            .eq_ignore_ascii_case("content-length")
                            .then(|| v.trim().parse().ok())
                            .flatten()
                    })
                    .unwrap_or(0);
                while raw.len() < header_end + content_len {
                    let n = sock.read(&mut chunk).unwrap();
                    assert!(n > 0, "unexpected EOF reading body");
                    raw.extend_from_slice(&chunk[..n]);
                }
                captured.push(String::from_utf8_lossy(&raw).into_owned());
                let resp = "HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n{}";
                sock.write_all(resp.as_bytes()).unwrap();
            }
            captured
        });

        let target = SmartHomeTarget {
            id: "ha".into(),
            name: "Home Assistant".into(),
            url: format!("http://127.0.0.1:{port}"),
            bearer_token: "tok-123".into(),
            is_home_assistant: true,
        };
        let conn_msg = test_connection(&target, false).unwrap();
        assert_eq!(conn_msg, "Connected to Home Assistant");
        send_target(&target, "scene.turn_on", r#"{"entity_id":"scene.movie"}"#).unwrap();

        let captured = server.join().unwrap();
        assert!(captured[0].starts_with("GET /api/ HTTP/1.1\r\n"));
        assert!(captured[0].contains("Authorization: Bearer tok-123\r\n"));
        assert!(captured[1].starts_with("POST /api/services/scene/turn_on HTTP/1.1\r\n"));
        assert!(captured[1].contains("Authorization: Bearer tok-123\r\n"));
        assert!(captured[1].ends_with(r#"{"entity_id":"scene.movie"}"#));
    }

    #[test]
    fn a_redirect_is_never_followed() {
        let elsewhere = TcpListener::bind("127.0.0.1:0").unwrap();
        elsewhere.set_nonblocking(true).unwrap();
        let to = elsewhere.local_addr().unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            let (mut sock, _) = listener.accept().unwrap();
            let mut raw = Vec::new();
            let mut chunk = [0u8; 512];
            while !raw.ends_with(b"\r\n\r\n{}") {
                let n = sock.read(&mut chunk).unwrap();
                assert!(n > 0, "unexpected EOF");
                raw.extend_from_slice(&chunk[..n]);
            }
            let resp = format!(
                "HTTP/1.1 307 Temporary Redirect\r\nLocation: http://{to}/\r\nContent-Length: 0\r\n\r\n"
            );
            sock.write_all(resp.as_bytes()).unwrap();
        });
        let target = SmartHomeTarget {
            id: "moved".into(),
            url: format!("http://127.0.0.1:{port}/hook"),
            bearer_token: "tok-123".into(),
            ..SmartHomeTarget::default()
        };
        let err = send_target(&target, "", "{}").unwrap_err();
        server.join().unwrap();
        assert!(err.contains("does not follow"), "{err}");
        assert_eq!(
            elsewhere.accept().unwrap_err().kind(),
            std::io::ErrorKind::WouldBlock,
            "nobody called where it pointed"
        );
    }

    #[test]
    fn stalled_server_times_out_within_bounded_duration_and_worker_never_blocks() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let _accept_and_stall = std::thread::spawn(move || {
            if let Ok((sock, _)) = listener.accept() {
                std::thread::sleep(Duration::from_secs(3));
                drop(sock);
            }
        });

        let target = SmartHomeTarget {
            id: "stalled".into(),
            name: "Stalled Hub".into(),
            url: format!("http://127.0.0.1:{port}"),
            bearer_token: "secret-abc".into(),
            is_home_assistant: false,
        };

        let start = Instant::now();
        let err = send_target_with_policy(&target, "", "{}", false, Duration::from_millis(180))
            .unwrap_err();
        let elapsed = start.elapsed();
        assert!(
            elapsed < Duration::from_secs(1),
            "stalled too long: {elapsed:?}"
        );
        assert!(!err.contains("secret-abc"), "error leaked token: {err}");

        // Dispatcher enqueue is immediate (non-blocking) even when the server stalls.
        let dispatcher = WebhookDispatcher::with_timeout(Duration::from_millis(150));
        let enqueue_start = Instant::now();
        dispatcher
            .enqueue(target, String::new(), "{}".into(), false)
            .unwrap();
        assert!(
            enqueue_start.elapsed() < Duration::from_millis(20),
            "enqueue must not block frame loop"
        );
    }

    #[test]
    fn refuses_bearer_token_over_cleartext_http_to_non_lan_ip() {
        let target = SmartHomeTarget {
            id: "ext".into(),
            url: "http://8.8.8.8:8080/hook".into(),
            bearer_token: "super-secret".into(),
            ..SmartHomeTarget::default()
        };
        let err = build_request(&target, "", "{}", true).unwrap_err();
        assert!(err.contains("plain http://"), "{err}");
        assert!(!err.contains("super-secret"));
    }
}
