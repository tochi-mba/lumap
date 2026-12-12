//! Per-session cryptographic authentication, 6-digit PIN pairing, and HTTP cookie sessions
//! for the Phone Remote and MCP HTTP endpoints.

use std::sync::Mutex;
use std::time::{Duration, Instant};

const TOKEN_BYTES: usize = 16;
const PAIR_WINDOW: Duration = Duration::from_secs(30);
const MAX_PAIR_FAILURES: usize = 5;
const SESSION_COOKIE: &str = "lumap_session";

/// Session credentials held by a running [`super::RemoteServer`].
pub struct RemoteAuth {
    token: String,
    pin: String,
    failures: Mutex<Vec<Instant>>,
}

impl Default for RemoteAuth {
    fn default() -> Self {
        Self::new()
    }
}

impl RemoteAuth {
    /// Generates a fresh 128-bit cryptographic bearer token and 6-digit PIN.
    #[must_use]
    pub fn new() -> Self {
        let mut bytes = [0u8; TOKEN_BYTES];
        if getrandom::fill(&mut bytes).is_err() {
            // Fall back only if the OS RNG fails unexpectedly.
            let nanos = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(1, |d| d.as_nanos());
            for (i, slot) in bytes.iter_mut().enumerate() {
                *slot = ((nanos >> ((i % 16) * 8)) ^ (i as u128).wrapping_mul(37)) as u8;
            }
        }
        let mut pin_bytes = [0u8; 4];
        if getrandom::fill(&mut pin_bytes).is_err() {
            pin_bytes = [bytes[0], bytes[1], bytes[2], bytes[3]];
        }
        let token = hex_lower(&bytes);
        let pin = format!("{:06}", u32::from_le_bytes(pin_bytes) % 1_000_000);
        Self {
            token,
            pin,
            failures: Mutex::new(Vec::new()),
        }
    }

    /// The 32-character hex bearer/QR token for this session.
    #[must_use]
    pub fn token(&self) -> &str {
        &self.token
    }

    /// The 6-digit numeric pairing PIN displayed in the desktop UI.
    #[must_use]
    pub fn pin(&self) -> &str {
        &self.pin
    }

    /// `Set-Cookie` header value pinning an `HttpOnly; SameSite=Strict` session cookie.
    #[must_use]
    pub fn set_session_cookie_header(&self) -> String {
        format!(
            "{SESSION_COOKIE}={}; Path=/; HttpOnly; SameSite=Strict",
            self.token
        )
    }

    /// True if `candidate` matches the session token using constant-time comparison.
    #[must_use]
    pub fn verify_token(&self, candidate: &str) -> bool {
        ct_eq(candidate.trim().as_bytes(), self.token.as_bytes())
    }

    /// True if `candidate` matches the 6-digit PIN using constant-time comparison.
    #[must_use]
    pub fn verify_pin(&self, candidate: &str) -> bool {
        ct_eq(candidate.trim().as_bytes(), self.pin.as_bytes())
    }

    /// True if too many failed `/api/pair` attempts occurred recently.
    pub fn is_rate_limited(&self, now: Instant) -> bool {
        let Ok(mut guard) = self.failures.lock() else {
            return false;
        };
        guard.retain(|at| now.saturating_duration_since(*at) < PAIR_WINDOW);
        guard.len() >= MAX_PAIR_FAILURES
    }

    /// Records a failed pairing attempt and resets if a valid attempt succeeded.
    pub fn record_failure(&self, now: Instant) {
        if let Ok(mut guard) = self.failures.lock() {
            guard.retain(|at| now.saturating_duration_since(*at) < PAIR_WINDOW);
            guard.push(now);
        }
    }

    /// Clears recorded pairing failures after successful pairing.
    pub fn reset_failures(&self) {
        if let Ok(mut guard) = self.failures.lock() {
            guard.clear();
        }
    }

    /// True when the request includes a matching session cookie, `Authorization: Bearer`,
    /// `X-Lumap-Token`, or `?token=` query parameter.
    #[must_use]
    pub fn is_authorized(&self, headers: &[(String, String)], url: &str) -> bool {
        if let Some(tok) = query_token(url) {
            if self.verify_token(tok) {
                return true;
            }
        }
        for (k, v) in headers {
            if k.eq_ignore_ascii_case("Authorization") {
                if v.len() >= 7
                    && v[..7].eq_ignore_ascii_case("bearer ")
                    && self.verify_token(&v[7..])
                {
                    return true;
                }
            } else if k.eq_ignore_ascii_case("X-Lumap-Token") {
                if self.verify_token(v) {
                    return true;
                }
            } else if k.eq_ignore_ascii_case("Cookie") {
                for part in v.split(';') {
                    if let Some((ck, cv)) = part.trim().split_once('=') {
                        if ck.trim() == SESSION_COOKIE && self.verify_token(cv) {
                            return true;
                        }
                    }
                }
            }
        }
        false
    }

    /// True when the URL includes a valid `?token=` (used on `GET /` to set a cookie).
    #[must_use]
    pub fn matches_query_token(&self, url: &str) -> bool {
        query_token(url).is_some_and(|t| self.verify_token(t))
    }
}

/// Extracts `?token=<value>` from a request URL path+query string.
#[must_use]
pub fn query_token(url: &str) -> Option<&str> {
    let (_, q) = url.split_once('?')?;
    for pair in q.split('&') {
        if let Some((k, v)) = pair.split_once('=') {
            if k == "token" && !v.is_empty() {
                return Some(v);
            }
        }
    }
    None
}

/// Constant-time equality check on byte slices.
#[must_use]
pub fn ct_eq(a: &[u8], b: &[u8]) -> bool {
    let mut diff = a.len() ^ b.len();
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= usize::from(x ^ y);
    }
    diff == 0
}

fn hex_lower(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[usize::from(b >> 4)] as char);
        out.push(HEX[usize::from(b & 0x0f)] as char);
    }
    out
}
