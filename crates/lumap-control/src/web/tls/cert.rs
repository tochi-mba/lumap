//! The phone remote's certificate: self-signed, made on this machine at first start for the
//! addresses a phone can reach it on, kept beside the settings, and made again when an address
//! is missing from it or it is about to run out. Nothing secret ships with lumap: the key is
//! made here, never leaves this machine, and its file is the owner's alone.
//!
//! Phones warn once about a certificate nobody vouches for (the manual says what to tap). It
//! does not stand in for the token: the page still needs its link's token or the PIN.

use serde::{Deserialize, Serialize};
use std::path::Path;

/// The certificate, in PEM, beside the settings file.
pub const CERT_FILE: &str = "remote-cert.pem";
/// Its private key, in PEM, readable by the owner only.
pub const KEY_FILE: &str = "remote-key.pem";
/// What it was made for and until when, so it is not parsed to find out.
pub const INFO_FILE: &str = "remote-cert.json";

const DAY: u64 = 24 * 60 * 60;
/// How long a certificate lasts. Phones refuse a server certificate that lasts longer than
/// 398 days (Safari will not even let it be tapped through), so a little less.
pub const LIFETIME_DAYS: u64 = 397;
/// A certificate this close to running out is made again at start.
pub const RENEW_DAYS: u64 = 30;

/// A certificate and its key, and what it was made for.
#[derive(Clone, PartialEq, Eq)]
pub struct RemoteCertificate {
    /// The certificate, PEM.
    pub cert_pem: String,
    /// Its private key, PEM.
    pub key_pem: String,
    /// What it was made for: what [`INFO_FILE`] says.
    pub info: CertInfo,
}

impl std::fmt::Debug for RemoteCertificate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RemoteCertificate")
            .field("cert_pem", &self.cert_pem)
            .field("key_pem", &"[REDACTED]")
            .field("info", &self.info)
            .finish()
    }
}

/// The names a certificate covers and when it runs out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CertInfo {
    /// The addresses (and `localhost`) it is good for.
    pub names: Vec<String>,
    /// When it runs out, in seconds since 1970.
    pub expires: u64,
}

impl CertInfo {
    /// True when it covers every one of `wanted` and lasts more than [`RENEW_DAYS`] past `now`.
    #[must_use]
    pub fn serves(&self, wanted: &[String], now: u64) -> bool {
        wanted.iter().all(|w| self.names.contains(w))
            && self.expires > now.saturating_add(RENEW_DAYS * DAY)
    }
}

/// The names a certificate is made for: `wanted`, this machine's own loopback and `localhost`,
/// trimmed, without repeats, in order.
#[must_use]
pub fn names_for(wanted: &[String]) -> Vec<String> {
    let mut names: Vec<String> = wanted
        .iter()
        .map(|n| n.trim().to_string())
        .filter(|n| !n.is_empty())
        .chain(["127.0.0.1".to_string(), "localhost".to_string()])
        .collect();
    names.sort();
    names.dedup();
    names
}

/// Makes a certificate for `names` (see [`names_for`]) that lasts [`LIFETIME_DAYS`] from `now`.
pub fn make(names: &[String], now: u64) -> Result<RemoteCertificate, String> {
    let names = names_for(names);
    let mut params = rcgen::CertificateParams::new(names.clone()).map_err(|e| e.to_string())?;
    let mut subject = rcgen::DistinguishedName::new();
    subject.push(rcgen::DnType::CommonName, "lumap phone remote");
    params.distinguished_name = subject;
    let start = i64::try_from(now.saturating_sub(DAY)).map_err(|e| e.to_string())?;
    params.not_before =
        time::OffsetDateTime::from_unix_timestamp(start).map_err(|e| e.to_string())?;
    let expires = now.saturating_add(LIFETIME_DAYS * DAY);
    let end = i64::try_from(expires).map_err(|e| e.to_string())?;
    params.not_after = time::OffsetDateTime::from_unix_timestamp(end).map_err(|e| e.to_string())?;
    params.key_usages = vec![rcgen::KeyUsagePurpose::DigitalSignature];
    params.extended_key_usages = vec![rcgen::ExtendedKeyUsagePurpose::ServerAuth];
    let key = rcgen::KeyPair::generate().map_err(|e| e.to_string())?;
    let cert = params.self_signed(&key).map_err(|e| e.to_string())?;
    Ok(RemoteCertificate {
        cert_pem: cert.pem(),
        key_pem: key.serialize_pem(),
        info: CertInfo { names, expires },
    })
}

/// Reads the certificate kept in `dir`, if all of it is there and readable.
#[must_use]
pub fn load(dir: &Path) -> Option<RemoteCertificate> {
    let cert_pem = std::fs::read_to_string(dir.join(CERT_FILE)).ok()?;
    let key_pem = std::fs::read_to_string(dir.join(KEY_FILE)).ok()?;
    let info = std::fs::read_to_string(dir.join(INFO_FILE)).ok()?;
    let info: CertInfo = serde_json::from_str(&info).ok()?;
    let found = RemoteCertificate {
        cert_pem,
        key_pem,
        info,
    };
    super::server_config(&found).is_ok().then_some(found)
}

/// Keeps `cert` in `dir`: the key's file is made new and owner-only before the key is in it.
pub fn save(dir: &Path, cert: &RemoteCertificate) -> Result<(), String> {
    let fail = |what: &str, e: std::io::Error| format!("{what} in {}: {e}", dir.display());
    std::fs::create_dir_all(dir).map_err(|e| fail("cannot make the folder", e))?;
    let key = dir.join(KEY_FILE);
    // A new file, owner-only from the moment it exists, so nobody can have it open from before.
    crate::platform::create_owner_only(&key)
        .and_then(|mut f| {
            use std::io::Write;
            f.write_all(cert.key_pem.as_bytes())
        })
        .map_err(|e| fail("cannot write the key", e))?;
    std::fs::write(dir.join(CERT_FILE), cert.cert_pem.as_bytes())
        .map_err(|e| fail("cannot write the certificate", e))?;
    let info = serde_json::to_string_pretty(&cert.info).map_err(|e| e.to_string())?;
    std::fs::write(dir.join(INFO_FILE), info).map_err(|e| fail("cannot write the certificate", e))
}

/// The certificate kept in `dir` when it serves `wanted` at `now`; else a new one, kept there
/// in its place. The flag says whether it was made just now (phones will warn about it once).
pub fn load_or_make(
    dir: &Path,
    wanted: &[String],
    now: u64,
) -> Result<(RemoteCertificate, bool), String> {
    // A remote stopped and started at once must not mix one certificate with another's key.
    static ONE_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one = ONE_AT_A_TIME
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let wanted = names_for(wanted);
    if let Some(kept) = load(dir).filter(|c| c.info.serves(&wanted, now)) {
        return Ok((kept, false));
    }
    let made = make(&wanted, now)?;
    save(dir, &made)?;
    Ok((made, true))
}
