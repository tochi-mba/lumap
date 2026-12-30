//! Session-only credential store and URL/error redaction helpers for network cameras.
//!
//! Passwords are stored exclusively in process memory and are never written to `.lumap.toml`,
//! stream keys, logs, or error strings.

use super::super::lock;
use super::super::netcam_wakeup::{base64_encode, extract_url_host};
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
    let c = lumap_core::project::extract_url_credentials(url)?;
    Some(CameraCredentials {
        username: c.username,
        password: c.password,
    })
}

pub(super) fn inject_url_credentials(url: &str, creds: Option<&CameraCredentials>) -> String {
    match creds {
        Some(c) => lumap_core::project::inject_url_credentials(url, &c.username, &c.password),
        None => strip_url_credentials(url),
    }
}

pub(in crate::live_input::camera) fn encode_userinfo(raw: &str) -> String {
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
    if let Some(c) = creds.filter(|c| !c.password.is_empty()) {
        let pass = c.password.as_str();
        out = out.replace(pass, "***");
        let encoded = encode_userinfo(pass);
        if encoded != pass {
            out = out.replace(&encoded, "***");
            let lower = encoded.to_ascii_lowercase();
            if lower != encoded {
                out = out.replace(&lower, "***");
            }
        }
        let basic = base64_encode(format!("{}:{pass}", c.username).as_bytes());
        if !basic.is_empty() {
            out = out.replace(&basic, "***");
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scrub_secrets_masks_raw_encoded_and_basic_auth_forms() {
        let creds = CameraCredentials {
            username: "admin".into(),
            password: "s3cr3t/pw:1@home".into(),
        };
        let upper = encode_userinfo(&creds.password);
        let lower = upper.to_ascii_lowercase();
        let basic = base64_encode(format!("{}:{}", creds.username, creds.password).as_bytes());

        let log = format!(
            "failed opening 'http://admin:{upper}@192.0.2.9/live' raw={} low={lower} \
             Authorization: Basic {basic}",
            creds.password
        );
        let scrubbed = scrub_secrets(&log, Some(&creds));
        for secret in [
            creds.password.as_str(),
            upper.as_str(),
            lower.as_str(),
            basic.as_str(),
        ] {
            assert!(!scrubbed.contains(secret), "leaked {secret} in {scrubbed}");
        }
        assert!(scrubbed.contains("Basic ***"), "{scrubbed}");
        let dbg = format!("{creds:?}");
        assert!(!dbg.contains(&creds.password), "{dbg}");
        assert!(dbg.contains("***"), "{dbg}");
    }
}
