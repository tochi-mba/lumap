//! Strictly LAN-local smart home bridge configuration (Home Assistant & webhooks).

use serde::{Deserialize, Serialize};
use std::fmt;

/// Placeholder shown in `Debug`, logs, UI indicators, and diagnostic exports for saved secrets.
pub const REDACTED: &str = "[REDACTED]";

/// Constant-time byte-slice equality check for webhook secrets/tokens.
#[must_use]
pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    let mut diff = a.len() ^ b.len();
    let max_len = a.len().max(b.len());
    for i in 0..max_len {
        let x = a.get(i).copied().unwrap_or(0);
        let y = b.get(i).copied().unwrap_or(0);
        diff |= usize::from(x ^ y);
    }
    diff == 0
}

/// Named outbound Home Assistant / local webhook configuration stored on a project.
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SmartHomeConfig {
    /// Outbound REST/webhook targets (Home Assistant instances or local smart hubs).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub targets: Vec<SmartHomeTarget>,
    /// Named inbound webhook routes accepted on `/api/hook/<id>`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub inbound_hooks: Vec<InboundHookConfig>,
    /// Explicit opt-in allowing non-LAN hosts (off by default for SSRF/cloud safety).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub allow_non_lan: bool,
}

impl fmt::Debug for SmartHomeConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SmartHomeConfig")
            .field("targets", &self.targets)
            .field("inbound_hooks", &self.inbound_hooks)
            .field("allow_non_lan", &self.allow_non_lan)
            .finish()
    }
}

/// Outbound Home Assistant or generic local JSON webhook destination.
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SmartHomeTarget {
    /// Unique target identifier.
    pub id: String,
    /// Plain-English label (e.g. `"Living Room Home Assistant"`).
    #[serde(default)]
    pub name: String,
    /// Base URL (e.g. `"http://homeassistant.local:8123"`).
    #[serde(default)]
    pub url: String,
    /// Bearer token. Read from an older show's file, never written by any serialiser: it is kept
    /// on this computer (see [`crate::private_parts`]) and put on only for the call itself.
    /// Masked in `Debug` and diagnostics.
    #[serde(default, skip_serializing)]
    pub bearer_token: String,
    /// True when talking to Home Assistant REST `/api/services/...`.
    #[serde(default)]
    pub is_home_assistant: bool,
}

impl fmt::Debug for SmartHomeTarget {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let token_redacted = if self.bearer_token.is_empty() {
            ""
        } else {
            REDACTED
        };
        f.debug_struct("SmartHomeTarget")
            .field("id", &self.id)
            .field("name", &self.name)
            .field("url", &self.url)
            .field("bearer_token", &token_redacted)
            .field("is_home_assistant", &self.is_home_assistant)
            .finish()
    }
}

impl SmartHomeTarget {
    /// True when a non-empty bearer token is configured.
    #[must_use]
    pub fn has_token(&self) -> bool {
        !self.bearer_token.trim().is_empty()
    }

    /// Plain-English name, falling back to `id`.
    #[must_use]
    pub fn display_name(&self) -> &str {
        let name = self.name.trim();
        if name.is_empty() {
            self.id.as_str()
        } else {
            name
        }
    }

    /// Returns a diagnostic-safe clone with `bearer_token` replaced by `[REDACTED]` when set.
    #[must_use]
    pub fn redacted(&self) -> Self {
        Self {
            id: self.id.clone(),
            name: self.name.clone(),
            url: self.url.clone(),
            bearer_token: if self.bearer_token.is_empty() {
                String::new()
            } else {
                REDACTED.to_string()
            },
            is_home_assistant: self.is_home_assistant,
        }
    }
}

/// Inbound local webhook endpoint mapped into lumap rules or notifications.
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct InboundHookConfig {
    /// Hook identifier used at `/api/hook/<id>`.
    pub id: String,
    /// Plain description (e.g. `"Front doorbell"`).
    #[serde(default)]
    pub name: String,
    /// Shared secret or token required in header (redacted in `Debug`, never written to the show file).
    #[serde(default, skip_serializing)]
    pub secret: String,
}

impl fmt::Debug for InboundHookConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let secret_redacted = if self.secret.is_empty() { "" } else { REDACTED };
        f.debug_struct("InboundHookConfig")
            .field("id", &self.id)
            .field("name", &self.name)
            .field("secret", &secret_redacted)
            .finish()
    }
}

impl InboundHookConfig {
    /// True when a non-empty shared secret is configured.
    #[must_use]
    pub fn has_secret(&self) -> bool {
        !self.secret.trim().is_empty()
    }

    /// Plain-English name, falling back to `id`.
    #[must_use]
    pub fn display_name(&self) -> &str {
        let name = self.name.trim();
        if name.is_empty() {
            self.id.as_str()
        } else {
            name
        }
    }

    /// Returns a diagnostic-safe clone with `secret` replaced by `[REDACTED]` when set.
    #[must_use]
    pub fn redacted(&self) -> Self {
        Self {
            id: self.id.clone(),
            name: self.name.clone(),
            secret: if self.secret.is_empty() {
                String::new()
            } else {
                REDACTED.to_string()
            },
        }
    }

    /// Constant-time check for an incoming secret or `Authorization: Bearer <secret>` header.
    ///
    /// A hook with no secret matches nothing: it is off until one is set, so a device on the
    /// network or a web page cannot fire it.
    #[must_use]
    pub fn matches_secret(&self, provided_or_header: Option<&str>) -> bool {
        if !self.has_secret() {
            return false;
        }
        let Some(raw) = provided_or_header else {
            return false;
        };
        let expected = self.secret.as_bytes();
        let exact = constant_time_eq(expected, raw.as_bytes());
        let bearer = raw
            .get(..7)
            .is_some_and(|prefix| prefix.eq_ignore_ascii_case("bearer "))
            && constant_time_eq(expected, raw[7..].trim().as_bytes());
        exact || bearer
    }
}

impl SmartHomeConfig {
    /// True when no targets or inbound hooks are configured.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.targets.is_empty() && self.inbound_hooks.is_empty() && !self.allow_non_lan
    }

    /// Finds an outbound target by exact `id` (trimmed).
    #[must_use]
    pub fn target(&self, id: &str) -> Option<&SmartHomeTarget> {
        let needle = id.trim();
        self.targets.iter().find(|t| t.id.trim() == needle)
    }

    /// Finds a mutable outbound target by exact `id` (trimmed).
    pub fn target_mut(&mut self, id: &str) -> Option<&mut SmartHomeTarget> {
        let needle = id.trim();
        self.targets.iter_mut().find(|t| t.id.trim() == needle)
    }

    /// Finds an inbound webhook config by exact `id` (trimmed).
    #[must_use]
    pub fn inbound_hook(&self, id: &str) -> Option<&InboundHookConfig> {
        let needle = id.trim();
        self.inbound_hooks.iter().find(|h| h.id.trim() == needle)
    }

    /// Finds a mutable inbound webhook config by exact `id` (trimmed).
    pub fn inbound_hook_mut(&mut self, id: &str) -> Option<&mut InboundHookConfig> {
        let needle = id.trim();
        self.inbound_hooks
            .iter_mut()
            .find(|h| h.id.trim() == needle)
    }

    /// Returns a diagnostic-safe clone with every bearer token and shared secret redacted.
    #[must_use]
    pub fn redacted(&self) -> Self {
        Self {
            targets: self.targets.iter().map(SmartHomeTarget::redacted).collect(),
            inbound_hooks: self
                .inbound_hooks
                .iter()
                .map(InboundHookConfig::redacted)
                .collect(),
            allow_non_lan: self.allow_non_lan,
        }
    }

    /// Serializes a redacted JSON representation safe for logs, support bundles, and diagnostics.
    pub fn to_diagnostic_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(&self.redacted())
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn debug_and_diagnostic_serialization_redact_secrets() {
        let cfg = SmartHomeConfig {
            targets: vec![SmartHomeTarget {
                id: "ha_main".into(),
                name: "Living Room HA".into(),
                url: "http://homeassistant.local:8123".into(),
                bearer_token: "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.supersecret".into(),
                is_home_assistant: true,
            }],
            inbound_hooks: vec![InboundHookConfig {
                id: "doorbell".into(),
                name: "Front doorbell".into(),
                secret: "doorbell-secret-999".into(),
            }],
            allow_non_lan: false,
        };

        let dbg = format!("{cfg:?}");
        assert!(!dbg.contains("supersecret"), "Debug leaked token: {dbg}");
        assert!(
            !dbg.contains("doorbell-secret-999"),
            "Debug leaked secret: {dbg}"
        );
        assert!(dbg.contains(REDACTED));

        let diag = cfg.to_diagnostic_json().unwrap();
        assert!(
            !diag.contains("supersecret"),
            "Diagnostics leaked token: {diag}"
        );
        assert!(
            !diag.contains("doorbell-secret-999"),
            "Diagnostics leaked secret: {diag}"
        );
        assert!(!diag.contains("bearer_token"));
        assert!(diag.contains("http://homeassistant.local:8123"));
    }

    #[test]
    fn inbound_hook_secret_matching_handles_raw_and_bearer() {
        let open = InboundHookConfig {
            id: "open".into(),
            name: "Open".into(),
            secret: String::new(),
        };
        assert!(!open.matches_secret(None));
        assert!(!open.matches_secret(Some("anything")));
        assert!(!open.matches_secret(Some("")));
        assert!(!open.matches_secret(Some("Bearer ")));

        let guarded = InboundHookConfig {
            id: "door".into(),
            name: "Door".into(),
            secret: "my-secret-token".into(),
        };
        assert!(!guarded.matches_secret(None));
        assert!(!guarded.matches_secret(Some("wrong")));
        assert!(guarded.matches_secret(Some("my-secret-token")));
        assert!(guarded.matches_secret(Some("Bearer my-secret-token")));
        assert!(guarded.matches_secret(Some("bearer   my-secret-token")));
        assert!(!guarded.matches_secret(Some("Bearer my-secret-toke")));
    }

    #[test]
    fn config_serde_roundtrip_and_lookups() {
        let cfg = SmartHomeConfig {
            targets: vec![SmartHomeTarget {
                id: "ha".into(),
                name: "Home Assistant".into(),
                url: "http://192.168.1.10:8123".into(),
                bearer_token: "tok".into(),
                is_home_assistant: true,
            }],
            inbound_hooks: vec![InboundHookConfig {
                id: "bell".into(),
                name: "Doorbell".into(),
                secret: "sec".into(),
            }],
            allow_non_lan: true,
        };
        let toml_text = toml::to_string(&cfg).unwrap();
        let back: SmartHomeConfig = toml::from_str(&toml_text).unwrap();
        assert!(!toml_text.contains("tok"), "{toml_text}");
        assert!(!toml_text.contains("sec"), "{toml_text}");
        let mut without = cfg.clone();
        without.targets[0].bearer_token.clear();
        without.inbound_hooks[0].secret.clear();
        assert_eq!(back, without);
        assert_eq!(back.target("ha").unwrap().display_name(), "Home Assistant");
        assert_eq!(
            back.inbound_hook("bell").unwrap().display_name(),
            "Doorbell"
        );
        assert!(!back.is_empty());
        assert!(SmartHomeConfig::default().is_empty());
    }
}
