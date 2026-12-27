//! Consent gate for sending followed hand data from a show to a game port.
//!
//! Previously, loopback hosts (`127.0.0.1`, `localhost`, `::1`) skipped confirmation even when
//! opening a show made by someone else, letting an imported show silently enable hand tracking
//! and stream positions to a local port. This module requires explicit approval at this
//! computer whenever:
//! - a show not made here wants to follow and send hands to a port (even on loopback), or
//! - any show wants to send hands to another host.
//!
//! Intentionally does not derive `Serialize` or `Deserialize` so consent grants can never be
//! smuggled inside a show file.

use std::collections::BTreeSet;
use std::net::IpAddr;

/// Plain button label accepting a game-port send request.
pub const ALLOW_SEND_LABEL: &str = "Allow for this show";
/// Plain button label declining a game-port send request.
pub const DENY_SEND_LABEL: &str = "Keep off";

/// Where the opened show came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShowOrigin {
    /// Created on this computer and already trusted for local loopback output.
    MadeHere,
    /// Received, imported, shared, or of unknown origin; must ask before local or remote sends.
    External,
}

/// Normalised network destination for game-mode hand messages.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct GamePortTarget {
    host: String,
    port: u16,
}

impl GamePortTarget {
    /// Parses and normalises a `(host, port)` target.
    ///
    /// Returns `None` if `host` is empty, contains whitespace/control characters, or `port == 0`.
    #[must_use]
    pub fn new(host: &str, port: u16) -> Option<Self> {
        let trimmed = host.trim();
        if trimmed.is_empty()
            || port == 0
            || trimmed.chars().any(|c| c.is_whitespace() || c.is_control())
        {
            return None;
        }
        Some(Self {
            host: trimmed.to_ascii_lowercase(),
            port,
        })
    }

    /// Normalised host string (lowercased, trimmed).
    #[must_use]
    pub fn host(&self) -> &str {
        &self.host
    }

    /// UDP/TCP port number (guaranteed non-zero).
    #[must_use]
    pub const fn port(&self) -> u16 {
        self.port
    }

    /// True if the target points at this same computer (loopback or unspecified address).
    #[must_use]
    pub fn is_loopback(&self) -> bool {
        if self.host == "localhost" || self.host.ends_with(".localhost") {
            return true;
        }
        let unbracketed = self
            .host
            .strip_prefix('[')
            .and_then(|s| s.strip_suffix(']'))
            .unwrap_or(&self.host);
        if let Ok(ip) = unbracketed.parse::<IpAddr>() {
            return ip.is_loopback() || ip.is_unspecified();
        }
        false
    }

    /// Human-readable `host:port` text.
    #[must_use]
    pub fn display(&self) -> String {
        if self.host.contains(':') && !self.host.starts_with('[') {
            format!("[{}]:{}", self.host, self.port)
        } else {
            format!("{}:{}", self.host, self.port)
        }
    }
}

/// Request evaluated before enabling hand following or sending packets to a game port.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SendRequest<'a> {
    /// Identifier of the open show.
    pub show_id: &'a str,
    /// Display name of the open show.
    pub show_name: &'a str,
    /// Whether this show was made locally or received from elsewhere.
    pub origin: ShowOrigin,
    /// True when Game Mode is enabled.
    pub game_mode_on: bool,
    /// True when the show asks to follow and send hands.
    pub send_hands_enabled: bool,
    /// Raw host string saved in the show.
    pub host: &'a str,
    /// Raw port number saved in the show.
    pub port: u16,
}

/// Plain-language confirmation prompt shown to a person at this computer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConsentPrompt {
    /// Short heading naming the action.
    pub title: String,
    /// Plain explanation of what will be followed and where it will be sent.
    pub body: String,
    /// Target `host:port` awaiting approval.
    pub target: GamePortTarget,
    /// True if the destination is on this computer.
    pub is_local: bool,
    /// Accept button text.
    pub allow_label: &'static str,
    /// Decline button text.
    pub deny_label: &'static str,
}

/// Gate decision returned by [`GamePortConsent::check_send`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SendDecision {
    /// Game Mode or hand sending is switched off; do nothing.
    Off,
    /// Approved; hands may be followed and sent to the target.
    Allow,
    /// Must ask a person at this computer before following or sending anything.
    AskFirst {
        /// Confirmation prompt to display.
        prompt: ConsentPrompt,
    },
    /// Target host or port is invalid; refuse cleanly.
    Refuse {
        /// Plain explanation.
        reason: &'static str,
    },
}

/// Safe default for the "follow and send hands" checkbox based on show origin.
#[must_use]
pub const fn default_send_hands_ticked(origin: ShowOrigin) -> bool {
    matches!(origin, ShowOrigin::MadeHere)
}

/// In-memory ledger of explicit per-show game-port approvals given at this computer.
///
/// Intentionally does not implement `Serialize` or `Deserialize`.
#[derive(Debug, Clone, Default)]
pub struct GamePortConsent {
    approved: BTreeSet<(String, GamePortTarget)>,
}

impl GamePortConsent {
    /// Creates an empty consent ledger with no approvals.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Evaluates whether `request` may follow and send hands now.
    #[must_use]
    pub fn check_send(&self, request: &SendRequest<'_>) -> SendDecision {
        if !request.game_mode_on || !request.send_hands_enabled {
            return SendDecision::Off;
        }
        let Some(target) = GamePortTarget::new(request.host, request.port) else {
            return SendDecision::Refuse {
                reason: "Invalid game port.",
            };
        };
        let is_local = target.is_loopback();
        if request.origin == ShowOrigin::MadeHere && is_local {
            return SendDecision::Allow;
        }
        let key = (request.show_id.to_string(), target.clone());
        if self.approved.contains(&key) {
            return SendDecision::Allow;
        }
        let where_text = if is_local {
            format!("port {} on this computer", target.port())
        } else {
            format!("another computer ({})", target.display())
        };
        let show = if request.show_name.trim().is_empty() {
            "This show"
        } else {
            request.show_name.trim()
        };
        let title = if is_local {
            "Allow this show to send hands to a local port?".to_string()
        } else {
            "Allow this show to send hands to another computer?".to_string()
        };
        let body = format!(
            "{show} wants to follow hands and send them to {where_text}. Nothing is followed or sent until you allow it."
        );
        SendDecision::AskFirst {
            prompt: ConsentPrompt {
                title,
                body,
                target,
                is_local,
                allow_label: ALLOW_SEND_LABEL,
                deny_label: DENY_SEND_LABEL,
            },
        }
    }

    /// Convenience guard: returns `true` only when hands may be followed and sent right now.
    #[must_use]
    pub fn may_follow_and_send(&self, request: &SendRequest<'_>) -> bool {
        matches!(self.check_send(request), SendDecision::Allow)
    }

    /// Records explicit approval for one show and exact `(host, port)` target.
    pub fn approve(&mut self, show_id: &str, target: &GamePortTarget) {
        self.approved.insert((show_id.to_string(), target.clone()));
    }

    /// Revokes all approvals granted to `show_id`.
    pub fn revoke_show(&mut self, show_id: &str) {
        self.approved.retain(|(id, _)| id != show_id);
    }

    /// Clears every recorded approval immediately.
    pub fn revoke_all(&mut self) {
        self.approved.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn req<'a>(origin: ShowOrigin, host: &'a str, port: u16) -> SendRequest<'a> {
        SendRequest {
            show_id: "show_1",
            show_name: "Guest Show",
            origin,
            game_mode_on: true,
            send_hands_enabled: true,
            host,
            port,
        }
    }

    #[test]
    fn external_show_targeting_localhost_asks_first_and_follows_nothing() {
        let consent = GamePortConsent::new();
        let request = req(ShowOrigin::External, "127.0.0.1", 9000);
        assert!(!default_send_hands_ticked(ShowOrigin::External));
        assert!(!consent.may_follow_and_send(&request));
        let SendDecision::AskFirst { prompt } = consent.check_send(&request) else {
            panic!("expected AskFirst for external show targeting loopback");
        };
        assert!(prompt.is_local);
        assert!(prompt.body.contains("port 9000 on this computer"));
        assert!(prompt.body.contains("Nothing is followed or sent"));
    }

    #[test]
    fn approving_allows_exact_show_and_port_only() {
        let mut consent = GamePortConsent::new();
        let target = GamePortTarget::new("127.0.0.1", 9000)
            .unwrap_or_else(|| panic!("expected valid target"));
        consent.approve("show_1", &target);

        assert!(consent.may_follow_and_send(&req(ShowOrigin::External, "127.0.0.1", 9000)));
        // Different port still asks.
        assert!(!consent.may_follow_and_send(&req(ShowOrigin::External, "127.0.0.1", 9001)));
        // Different show still asks.
        let other = SendRequest {
            show_id: "show_2",
            ..req(ShowOrigin::External, "127.0.0.1", 9000)
        };
        assert!(!consent.may_follow_and_send(&other));
    }

    #[test]
    fn made_here_show_to_loopback_allowed_but_remote_host_asks_first() {
        let consent = GamePortConsent::new();
        assert!(default_send_hands_ticked(ShowOrigin::MadeHere));
        assert!(consent.may_follow_and_send(&req(ShowOrigin::MadeHere, "localhost", 9000)));
        let SendDecision::AskFirst { prompt } =
            consent.check_send(&req(ShowOrigin::MadeHere, "192.168.1.44", 9000))
        else {
            panic!("expected AskFirst for remote host");
        };
        assert!(!prompt.is_local);
        assert!(prompt.body.contains("192.168.1.44:9000"));
    }

    #[test]
    fn detects_ipv4_ipv6_and_localhost_loopback_variants() {
        for host in [
            "127.0.0.1",
            "127.5.6.7",
            "localhost",
            "LOCALHOST",
            "::1",
            "[::1]",
            "0.0.0.0",
            "::",
        ] {
            let t = GamePortTarget::new(host, 8080)
                .unwrap_or_else(|| panic!("expected valid host {host}"));
            assert!(t.is_loopback(), "{host} should count as loopback");
        }
        let remote = GamePortTarget::new("10.0.0.5", 8080)
            .unwrap_or_else(|| panic!("expected valid remote host"));
        assert!(!remote.is_loopback());
    }

    #[test]
    fn invalid_port_or_empty_host_is_refused() {
        let consent = GamePortConsent::new();
        assert_eq!(
            consent.check_send(&req(ShowOrigin::MadeHere, "127.0.0.1", 0)),
            SendDecision::Refuse {
                reason: "Invalid game port."
            }
        );
        assert_eq!(
            consent.check_send(&req(ShowOrigin::MadeHere, "   ", 9000)),
            SendDecision::Refuse {
                reason: "Invalid game port."
            }
        );
        let off = SendRequest {
            send_hands_enabled: false,
            ..req(ShowOrigin::External, "127.0.0.1", 9000)
        };
        assert_eq!(consent.check_send(&off), SendDecision::Off);
    }

    #[test]
    fn revoking_show_or_all_stops_following_immediately() {
        let mut consent = GamePortConsent::new();
        let target = GamePortTarget::new("localhost", 9000)
            .unwrap_or_else(|| panic!("expected valid target"));
        consent.approve("show_1", &target);
        consent.approve("show_2", &target);
        consent.revoke_show("show_1");
        assert!(!consent.may_follow_and_send(&req(ShowOrigin::External, "localhost", 9000)));
        let show2 = SendRequest {
            show_id: "show_2",
            ..req(ShowOrigin::External, "localhost", 9000)
        };
        assert!(consent.may_follow_and_send(&show2));
        consent.revoke_all();
        assert!(!consent.may_follow_and_send(&show2));
    }
}
