//! Remembered certificate identities (trust on first use) for encrypted cameras.
//!
//! Home and studio network cameras commonly use self-signed TLS certificates, so rejecting
//! every certificate without a public authority chain would break most setups. Instead, lumap
//! remembers the SHA-256 fingerprint of the certificate first seen for a camera place
//! (`scheme://host:port`) and warns when that camera later presents a different identity.
//!
//! Pin storage is per-scope in memory; callers can export and restore pins through
//! [`export_pins`] and [`import_pins`] (for example, in `this-computer.toml`).

use super::lock;
use super::remembered::place_of;
use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::sync::{Mutex, OnceLock};

/// Warning shown when a camera presents a different certificate than the one remembered for it.
pub const CERT_CHANGED_MSG: &str =
    "This camera now shows a different identity than before. If you did not change it, do not go on.";

/// Action label to accept the new certificate identity and update the remembered pin.
pub const CERT_USE_ANYWAY: &str = "Use it anyway";

/// Action label to refuse the changed certificate identity and stop connecting.
pub const CERT_STOP: &str = "Stop";

/// Outcome of checking a camera's presented certificate against its remembered identity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CertDecision {
    /// No identity had been seen for this camera before; this fingerprint is now remembered.
    TrustedFirstSeen {
        /// SHA-256 fingerprint of the remembered certificate.
        fingerprint: String,
    },
    /// The presented certificate matches the remembered fingerprint.
    Matched {
        /// SHA-256 fingerprint of the matching certificate.
        fingerprint: String,
    },
    /// The presented certificate differs from the remembered fingerprint. The remembered pin is
    /// NOT overwritten until a person explicitly accepts the new one.
    Changed {
        /// Canonical camera place (`scheme://host:port`).
        place: String,
        /// Previously remembered SHA-256 fingerprint.
        remembered: String,
        /// Newly presented SHA-256 fingerprint.
        presented: String,
        /// User-facing warning sentence ([`CERT_CHANGED_MSG`]).
        message: String,
    },
}

/// Per-scope in-memory TOFU certificate store.
#[derive(Debug, Default)]
pub struct CertTrustStore {
    pins: BTreeMap<String, String>,
    warnings: HashMap<String, CertDecision>,
}

impl CertTrustStore {
    /// Creates an empty certificate trust store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Checks `cert_der` against the remembered fingerprint for `url_or_place`.
    ///
    /// First-seen certificates are remembered immediately. Matching certificates pass silently.
    /// Changed certificates keep the old pin and record a warning until accepted or stopped.
    pub fn check_or_remember(&mut self, url_or_place: &str, cert_der: &[u8]) -> CertDecision {
        let place = normalize_place(url_or_place);
        let presented = fingerprint_der(cert_der);
        match self.pins.get(&place) {
            None => {
                self.pins.insert(place.clone(), presented.clone());
                self.warnings.remove(&place);
                CertDecision::TrustedFirstSeen {
                    fingerprint: presented,
                }
            }
            Some(remembered) if remembered == &presented => {
                self.warnings.remove(&place);
                CertDecision::Matched {
                    fingerprint: presented,
                }
            }
            Some(remembered) => {
                let decision = CertDecision::Changed {
                    place: place.clone(),
                    remembered: remembered.clone(),
                    presented,
                    message: CERT_CHANGED_MSG.to_string(),
                };
                self.warnings.insert(place, decision.clone());
                decision
            }
        }
    }

    /// Explicitly replaces the remembered fingerprint for `url_or_place` after a person chose
    /// *Use it anyway*, clearing any pending warning.
    pub fn trust_anyway(&mut self, url_or_place: &str, cert_der: &[u8]) -> String {
        let place = normalize_place(url_or_place);
        let fingerprint = fingerprint_der(cert_der);
        self.pins.insert(place.clone(), fingerprint.clone());
        self.warnings.remove(&place);
        fingerprint
    }

    /// Promotes the fingerprint from a pending [`CertDecision::Changed`] warning to the
    /// remembered pin when a person chooses *Use it anyway*.
    pub fn trust_pending_anyway(&mut self, url_or_place: &str) -> Option<String> {
        let place = normalize_place(url_or_place);
        let warning = self.warnings.remove(&place)?;
        if let CertDecision::Changed { presented, .. } = warning {
            self.pins.insert(place, presented.clone());
            Some(presented)
        } else {
            None
        }
    }

    /// Removes the remembered fingerprint and any warning for `url_or_place`.
    pub fn forget(&mut self, url_or_place: &str) {
        let place = normalize_place(url_or_place);
        self.pins.remove(&place);
        self.warnings.remove(&place);
    }

    /// Returns the remembered fingerprint for `url_or_place`, if any.
    #[must_use]
    pub fn remembered(&self, url_or_place: &str) -> Option<&str> {
        let place = normalize_place(url_or_place);
        self.pins.get(&place).map(String::as_str)
    }

    /// Returns any pending changed-identity warning for `url_or_place`.
    #[must_use]
    pub fn warning(&self, url_or_place: &str) -> Option<&CertDecision> {
        let place = normalize_place(url_or_place);
        self.warnings.get(&place)
    }

    /// Clears a pending warning without changing the remembered pin (used when a person stops).
    pub fn clear_warning(&mut self, url_or_place: &str) {
        let place = normalize_place(url_or_place);
        self.warnings.remove(&place);
    }

    /// Returns a snapshot of remembered pins for persistence.
    #[must_use]
    pub fn export_pins(&self) -> BTreeMap<String, String> {
        self.pins.clone()
    }

    /// Replaces remembered pins from persisted state.
    pub fn import_pins(&mut self, pins: BTreeMap<String, String>) {
        self.pins = pins;
        self.warnings.clear();
    }
}

fn stores() -> &'static Mutex<HashMap<u64, CertTrustStore>> {
    static STORES: OnceLock<Mutex<HashMap<u64, CertTrustStore>>> = OnceLock::new();
    STORES.get_or_init(Mutex::default)
}

fn with_store<T>(scope: u64, f: impl FnOnce(&mut CertTrustStore) -> T) -> T {
    f(lock(stores()).entry(scope).or_default())
}

fn normalize_place(url_or_place: &str) -> String {
    place_of(url_or_place).unwrap_or_else(|| url_or_place.trim().to_ascii_lowercase())
}

/// Checks a camera's presented certificate DER bytes in `scope`.
#[must_use]
pub fn check_camera_cert(scope: u64, url_or_place: &str, cert_der: &[u8]) -> CertDecision {
    with_store(scope, |s| s.check_or_remember(url_or_place, cert_der))
}

/// Accepts a changed certificate identity for a camera in `scope` (*Use it anyway*).
pub fn trust_camera_cert_anyway(scope: u64, url_or_place: &str, cert_der: &[u8]) -> String {
    with_store(scope, |s| s.trust_anyway(url_or_place, cert_der))
}

/// Promotes a pending certificate-change warning's fingerprint to the remembered pin (*Use it
/// anyway*).
pub fn trust_pending_camera_cert_anyway(scope: u64, url_or_place: &str) -> Option<String> {
    with_store(scope, |s| s.trust_pending_anyway(url_or_place))
}

/// Forgets the remembered certificate identity for a camera in `scope`.
pub fn forget_camera_cert(scope: u64, url_or_place: &str) {
    with_store(scope, |s| s.forget(url_or_place));
}

/// Clears a pending certificate-change warning without changing the remembered pin (*Stop*).
pub fn clear_camera_cert_warning(scope: u64, url_or_place: &str) {
    with_store(scope, |s| s.clear_warning(url_or_place));
}

/// Returns the pending certificate-change warning for a camera in `scope`, if any.
#[must_use]
pub fn pending_cert_warning(scope: u64, url_or_place: &str) -> Option<CertDecision> {
    with_store(scope, |s| s.warning(url_or_place).cloned())
}

/// Exports remembered certificate pins for `scope`.
#[must_use]
pub fn export_pins(scope: u64) -> BTreeMap<String, String> {
    with_store(scope, |s| s.export_pins())
}

/// Imports remembered certificate pins for `scope`.
pub fn import_pins(scope: u64, pins: BTreeMap<String, String>) {
    with_store(scope, |s| s.import_pins(pins));
}

/// Formats the SHA-256 fingerprint of raw DER certificate bytes as `"sha256:aa:bb:..."`.
#[must_use]
pub fn fingerprint_der(der: &[u8]) -> String {
    let digest = sha256(der);
    let mut out = String::with_capacity(7 + digest.len() * 3);
    out.push_str("sha256:");
    for (idx, byte) in digest.iter().enumerate() {
        if idx > 0 {
            out.push(':');
        }
        let _ = write!(out, "{byte:02x}");
    }
    out
}

pub(super) use lumap_core::crypto::sha256;

#[cfg(test)]
mod tests {
    use super::*;

    fn hex_digest(data: &[u8]) -> String {
        let d = sha256(data);
        let mut s = String::with_capacity(64);
        for b in d {
            let _ = write!(s, "{b:02x}");
        }
        s
    }

    #[test]
    fn sha256_matches_standard_test_vectors() {
        assert_eq!(
            hex_digest(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            hex_digest(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            hex_digest(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
    }

    #[test]
    fn first_seen_trust_matching_and_changed_cert_warning() {
        let mut store = CertTrustStore::new();
        let cam_url = "https://192.168.1.50/live";
        let cert_a = b"self-signed-camera-cert-A";
        let cert_b = b"different-camera-cert-B";

        let first = store.check_or_remember(cam_url, cert_a);
        let fp_a = fingerprint_der(cert_a);
        assert_eq!(
            first,
            CertDecision::TrustedFirstSeen {
                fingerprint: fp_a.clone()
            }
        );
        assert_eq!(
            store.remembered("https://192.168.1.50:443/other"),
            Some(fp_a.as_str())
        );
        assert!(store.warning(cam_url).is_none());

        let second = store.check_or_remember("https://192.168.1.50:443/video", cert_a);
        assert_eq!(
            second,
            CertDecision::Matched {
                fingerprint: fp_a.clone()
            }
        );
        assert!(store.warning(cam_url).is_none());

        let changed = store.check_or_remember(cam_url, cert_b);
        let fp_b = fingerprint_der(cert_b);
        assert_eq!(
            changed,
            CertDecision::Changed {
                place: "https://192.168.1.50:443".to_string(),
                remembered: fp_a.clone(),
                presented: fp_b.clone(),
                message: CERT_CHANGED_MSG.to_string(),
            }
        );
        assert_eq!(
            CERT_CHANGED_MSG,
            "This camera now shows a different identity than before. If you did not change it, do not go on."
        );
        assert_eq!(
            store.remembered(cam_url),
            Some(fp_a.as_str()),
            "pin must not change silently"
        );
        assert!(store.warning(cam_url).is_some());

        // Choosing Stop clears the pending warning while keeping the old pin intact.
        store.clear_warning(cam_url);
        assert!(store.warning(cam_url).is_none());
        assert_eq!(store.remembered(cam_url), Some(fp_a.as_str()));

        // Choosing Use it anyway updates the pin to the new certificate.
        assert_eq!(store.trust_anyway(cam_url, cert_b), fp_b);
        assert_eq!(
            store.check_or_remember(cam_url, cert_b),
            CertDecision::Matched { fingerprint: fp_b }
        );
    }

    #[test]
    fn ports_keep_separate_identities_and_forget_clears_pin() {
        let mut store = CertTrustStore::new();
        let cam_443 = "https://192.168.1.50:443/live";
        let cam_8443 = "https://192.168.1.50:8443/live";
        assert!(matches!(
            store.check_or_remember(cam_443, b"cert-1"),
            CertDecision::TrustedFirstSeen { .. }
        ));
        assert!(matches!(
            store.check_or_remember(cam_8443, b"cert-2"),
            CertDecision::TrustedFirstSeen { .. }
        ));
        assert!(matches!(
            store.check_or_remember(cam_443, b"cert-1"),
            CertDecision::Matched { .. }
        ));
        store.forget(cam_443);
        assert!(store.remembered(cam_443).is_none());
        assert!(store.remembered(cam_8443).is_some());
    }
}
