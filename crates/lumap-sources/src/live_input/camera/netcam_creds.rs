//! Session-only credential store and URL/error redaction helpers for network cameras.
//!
//! Passwords are stored exclusively in process memory and are never written to `.lumap.toml`,
//! stream keys, logs, or error strings.

use super::super::lock;
use super::super::netcam_wakeup::extract_url_host;
use super::NetCamTarget;
use lumap_core::project::strip_url_credentials;
use std::collections::HashMap;
use std::fmt::{self, Write as _};
use std::sync::{Mutex, OnceLock};

/// Masks embedded passwords in URLs so secrets never leak to logs, UI, or error messages.
#[must_use]
pub fn redact_url(url: &str) -> String {
    lumap_core::project::redact_url(url)
}

/// Session-only camera credentials kept in memory (never written to `.lumap.toml`).
#[derive(Clone, PartialEq, Eq, Default)]
pub struct CameraCredentials {
    /// Camera username.
    pub username: String,
    /// Camera password (masked in `Debug` output).
    pub password: String,
}

impl fmt::Debug for CameraCredentials {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CameraCredentials")
            .field("username", &self.username)
            .field(
                "password",
                &if self.password.is_empty() { "" } else { "***" },
            )
            .finish()
    }
}

fn credential_store() -> &'static Mutex<HashMap<String, CameraCredentials>> {
    static STORE: OnceLock<Mutex<HashMap<String, CameraCredentials>>> = OnceLock::new();
    STORE.get_or_init(Mutex::default)
}

/// Stores session-only credentials for `key` (stream key, redacted URL, or host).
pub fn set_stream_credentials(key: &str, creds: CameraCredentials) {
    let clean = strip_url_credentials(key);
    if clean.is_empty() {
        return;
    }
    let mut store = lock(credential_store());
    if creds.username.is_empty() && creds.password.is_empty() {
        store.remove(&clean);
    } else {
        store.insert(clean, creds);
    }
}

/// Removes any stored session credentials for `key`.
pub fn clear_stream_credentials(key: &str) {
    let clean = strip_url_credentials(key);
    lock(credential_store()).remove(&clean);
}

/// Looks up stored session credentials for `key` (exact stream key, URL, or host).
#[must_use]
pub fn get_stream_credentials(key: &str) -> Option<CameraCredentials> {
    let clean = strip_url_credentials(key);
    let store = lock(credential_store());
    if let Some(c) = store.get(&clean) {
        return Some(c.clone());
    }
    if let Some(host) = extract_url_host(&clean) {
        if let Some(c) = store.get(&host) {
            return Some(c.clone());
        }
    }
    None
}

pub(super) fn resolve_credentials(
    device: &str,
    target: &NetCamTarget,
    inline: Option<&CameraCredentials>,
) -> Option<CameraCredentials> {
    let mut creds = get_stream_credentials(device)
        .or_else(|| get_stream_credentials(&target.url))
        .unwrap_or_default();
    if creds.username.is_empty() {
        if let Some(u) = target.username.as_deref().filter(|s| !s.is_empty()) {
            creds.username = u.to_string();
        } else if let Some(u) = inline
            .as_ref()
            .map(|i| &i.username)
            .filter(|s| !s.is_empty())
        {
            creds.username.clone_from(u);
        }
    }
    if creds.password.is_empty() {
        if let Some(p) = inline
            .as_ref()
            .map(|i| &i.password)
            .filter(|s| !s.is_empty())
        {
            creds.password.clone_from(p);
        }
    }
    (!creds.username.is_empty() || !creds.password.is_empty()).then_some(creds)
}

pub(super) fn extract_inline_credentials(url: &str) -> Option<CameraCredentials> {
    let trimmed = url.trim();
    let scheme_end = trimmed.find("://")?;
    let after = &trimmed[scheme_end + 3..];
    let auth_end = after.find(['/', '?', '#']).unwrap_or(after.len());
    let authority = &after[..auth_end];
    let at_pos = authority.rfind('@')?;
    let userinfo = &authority[..at_pos];
    let (user, pass) = match userinfo.split_once(':') {
        Some((u, p)) => (u.to_string(), p.to_string()),
        None => (userinfo.to_string(), String::new()),
    };
    Some(CameraCredentials {
        username: user,
        password: pass,
    })
}

pub(super) fn inject_url_credentials(url: &str, creds: Option<&CameraCredentials>) -> String {
    let clean = strip_url_credentials(url);
    let Some(creds) = creds else {
        return clean;
    };
    if creds.username.is_empty() && creds.password.is_empty() {
        return clean;
    }
    let Some(scheme_end) = clean.find("://") else {
        return clean;
    };
    let scheme = &clean[..scheme_end];
    let rest = &clean[scheme_end + 3..];
    let user = encode_userinfo(&creds.username);
    let pass = encode_userinfo(&creds.password);
    if pass.is_empty() {
        format!("{scheme}://{user}@{rest}")
    } else {
        format!("{scheme}://{user}:{pass}@{rest}")
    }
}

fn encode_userinfo(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for byte in raw.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(char::from(byte));
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
    }
    out
}

pub(super) fn scrub_secrets(text: &str, creds: Option<&CameraCredentials>) -> String {
    let mut out = String::with_capacity(text.len());
    for (idx, part) in text.split(' ').enumerate() {
        if idx > 0 {
            out.push(' ');
        }
        if part.contains("://") {
            out.push_str(&redact_url(part));
        } else {
            out.push_str(part);
        }
    }
    if let Some(pass) = creds.map(|c| c.password.as_str()).filter(|p| !p.is_empty()) {
        out = out.replace(pass, "***");
        let encoded = encode_userinfo(pass);
        if encoded != pass {
            out = out.replace(&encoded, "***");
        }
    }
    out
}
