//! Pure redirect credential-stripping, scheme-downgrade refusal, and local-subnet checks for
//! network cameras (`ffmpeg-redirect-drops-the-camera-password`).
//!
//! Covers all camera schemes (`http`, `https`, `rtsp`, `rtsps`) without touching the network or
//! logging secrets:
//! - Cross-origin redirects (different host or port) **never** carry userinfo or `Authorization`.
//! - Scheme downgrades (`https -> http`, `rtsps -> rtsp`) **never** carry credentials.
//! - Relative `Location` paths resolve safely against the current camera origin.
//! - Redirect chains stop at [`MAX_REDIRECTS`].
//! - Supplies [`Ipv4Subnet`] matching so callers can pass real interface subnets instead of
//!   trusting every private address range.

/// Message shown when a camera redirects across origins or downgrades scheme.
pub const REDIRECT_REFUSED_MSG: &str =
    "This camera sent lumap to another address. For safety the password was not sent there.";

/// Next-step hint shown beside [`REDIRECT_REFUSED_MSG`].
pub const REDIRECT_NEXT_STEP: &str = "Type the camera's final address.";

/// Maximum redirects allowed before refusing a loop.
pub const MAX_REDIRECTS: usize = 5;

/// Parsed origin `(scheme, host, effective_port)` used for strict same-origin comparison.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct UrlOrigin {
    /// Lowercase scheme (`http`, `https`, `rtsp`, `rtsps`).
    pub scheme: String,
    /// Lowercase hostname or IP literal (brackets preserved for IPv6).
    pub host: String,
    /// Explicit or scheme-default port.
    pub port: u16,
}

impl UrlOrigin {
    /// True when this scheme encrypts traffic in transit.
    #[must_use]
    pub fn is_encrypted(&self) -> bool {
        matches!(self.scheme.as_str(), "https" | "rtsps")
    }
}

/// Parsed camera URL separated into origin, clean URL (without userinfo), and userinfo flag.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedCameraUrl {
    /// Normalised origin.
    pub origin: UrlOrigin,
    /// Path and query starting with `/` (never includes userinfo).
    pub path_and_query: String,
    /// True when the original URL carried `user[:pass]@`.
    pub had_userinfo: bool,
    /// Reconstructed URL strictly without userinfo (safe to show/log/forward anonymously).
    pub clean_url: String,
}

/// Outcome of evaluating a `3xx` `Location` header from a camera.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RedirectDecision {
    /// Same scheme, host, and port: safe to follow with credentials.
    AllowSameOrigin {
        /// Clean target URL without userinfo.
        clean_url: String,
        /// Whether credentials may be attached (`true`).
        send_credentials: bool,
    },
    /// Cross-origin or downgrade with `allow_cross_origin_anonymous = true`: userinfo stripped.
    FollowWithoutCredentials {
        /// Clean target URL guaranteed free of userinfo.
        clean_url: String,
        /// Always `false`.
        send_credentials: bool,
    },
    /// Refused to prevent leaking credentials across origins or downgrades.
    Refuse {
        /// Plain-English explanation safe for the camera card.
        message: &'static str,
        /// Concrete next step.
        next_step: &'static str,
        /// Optional clean target URL (userinfo stripped) when parsed.
        clean_target: Option<String>,
    },
}

/// Parses an `http`, `https`, `rtsp`, or `rtsps` camera URL without exposing credentials in errors.
pub fn parse_camera_url(raw: &str) -> Result<ParsedCameraUrl, &'static str> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.chars().any(char::is_control) {
        return Err("Camera address is empty or contains invalid characters.");
    }
    let Some((raw_scheme, rest)) = trimmed.split_once("://") else {
        return Err("Camera address must start with http://, https://, rtsp://, or rtsps://.");
    };
    let scheme = raw_scheme.to_ascii_lowercase();
    let default_port =
        default_port_for(&scheme).ok_or("Camera address must use http, https, rtsp, or rtsps.")?;

    let (authority, path_and_query) = match rest.find(['/', '?', '#']) {
        Some(idx) => {
            let tail = &rest[idx..];
            let without_frag = tail.split('#').next().unwrap_or(tail);
            let pq = if without_frag.starts_with('/') {
                without_frag.to_owned()
            } else {
                format!("/{without_frag}")
            };
            (&rest[..idx], pq)
        }
        None => (rest, "/".to_owned()),
    };

    let (had_userinfo, host_port) = match authority.rsplit_once('@') {
        Some((_, hp)) => (true, hp),
        None => (false, authority),
    };
    let (host, port) = parse_host_port(host_port, default_port)?;
    let origin = UrlOrigin { scheme, host, port };
    let clean_url = format_clean_url(&origin, &path_and_query, default_port);
    Ok(ParsedCameraUrl {
        origin,
        path_and_query,
        had_userinfo,
        clean_url,
    })
}

/// Evaluates whether a `Location` redirect from `current` is safe to follow and whether
/// credentials may accompany it.
#[must_use]
pub fn evaluate_redirect(
    current: &ParsedCameraUrl,
    location: &str,
    hop_index: usize,
    allow_cross_origin_anonymous: bool,
) -> RedirectDecision {
    if hop_index >= MAX_REDIRECTS {
        return RedirectDecision::Refuse {
            message: "This camera redirected too many times.",
            next_step: REDIRECT_NEXT_STEP,
            clean_target: None,
        };
    }
    let loc = location.trim();
    if loc.is_empty() || loc.chars().any(char::is_control) {
        return RedirectDecision::Refuse {
            message: REDIRECT_REFUSED_MSG,
            next_step: REDIRECT_NEXT_STEP,
            clean_target: None,
        };
    }
    // Relative paths stay strictly on the current origin.
    if loc.starts_with('/') && !loc.starts_with("//") {
        let default_port = default_port_for(&current.origin.scheme).unwrap_or(current.origin.port);
        let pq = loc.split('#').next().unwrap_or(loc);
        let clean_url = format_clean_url(&current.origin, pq, default_port);
        return RedirectDecision::AllowSameOrigin {
            clean_url,
            send_credentials: true,
        };
    }

    let resolved = if let Some(after_slashes) = loc.strip_prefix("//") {
        format!("{}://{after_slashes}", current.origin.scheme)
    } else {
        loc.to_owned()
    };
    let Ok(target) = parse_camera_url(&resolved) else {
        return RedirectDecision::Refuse {
            message: REDIRECT_REFUSED_MSG,
            next_step: REDIRECT_NEXT_STEP,
            clean_target: None,
        };
    };

    let downgraded = current.origin.is_encrypted() && !target.origin.is_encrypted();
    let same_origin = current.origin == target.origin && !downgraded;
    if same_origin && !target.had_userinfo {
        return RedirectDecision::AllowSameOrigin {
            clean_url: target.clean_url,
            send_credentials: true,
        };
    }
    if allow_cross_origin_anonymous && !downgraded {
        return RedirectDecision::FollowWithoutCredentials {
            clean_url: target.clean_url,
            send_credentials: false,
        };
    }
    RedirectDecision::Refuse {
        message: REDIRECT_REFUSED_MSG,
        next_step: REDIRECT_NEXT_STEP,
        clean_target: Some(target.clean_url),
    }
}

/// Filters request headers for a redirect, stripping credential-bearing headers when
/// `!same_origin`.
#[must_use]
pub fn filter_redirect_headers(
    headers: &[(String, String)],
    same_origin: bool,
) -> Vec<(String, String)> {
    if same_origin {
        return headers.to_vec();
    }
    headers
        .iter()
        .filter(|(name, _)| {
            let lower = name.trim().to_ascii_lowercase();
            lower != "authorization" && lower != "proxy-authorization" && lower != "cookie"
        })
        .cloned()
        .collect()
}

/// IPv4 network subnet passed from `lumap-control`'s interface list into camera discovery.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Ipv4Subnet {
    /// Interface IPv4 address bytes.
    pub addr: [u8; 4],
    /// Prefix length (`0..=32`).
    pub prefix_len: u8,
}

impl Ipv4Subnet {
    /// True when `ip` lies inside this interface subnet.
    #[must_use]
    pub const fn contains(self, ip: [u8; 4]) -> bool {
        let bits = if self.prefix_len > 32 {
            32
        } else {
            self.prefix_len
        };
        if bits == 0 {
            return true;
        }
        let mask = u32::MAX << (32 - bits);
        (u32::from_be_bytes(self.addr) & mask) == (u32::from_be_bytes(ip) & mask)
    }
}

/// Evaluates a `3xx` `Location` header so credentials never cross origins or downgrade
/// encrypted camera schemes, returning the clean same-origin URL or a redacted refusal message.
pub fn check_camera_redirect(
    current_url: &str,
    location: &str,
    hop_index: usize,
) -> Result<String, String> {
    let current = parse_camera_url(current_url).map_err(str::to_string)?;
    match evaluate_redirect(&current, location, hop_index, false) {
        RedirectDecision::AllowSameOrigin { clean_url, .. }
        | RedirectDecision::FollowWithoutCredentials { clean_url, .. } => Ok(clean_url),
        RedirectDecision::Refuse {
            message,
            next_step,
            clean_target,
        } => match clean_target {
            Some(t) => Err(format!("{message} ({t}) {next_step}")),
            None => Err(format!("{message} {next_step}")),
        },
    }
}

/// Filters HTTP headers for a camera redirect, stripping `Authorization`, `Proxy-Authorization`,
/// and `Cookie` whenever `location` leaves the current origin or downgrades the scheme.
#[must_use]
pub fn safe_redirect_headers(
    current_url: &str,
    location: &str,
    headers: &[(String, String)],
) -> Vec<(String, String)> {
    let same_origin = parse_camera_url(current_url).is_ok_and(|cur| {
        matches!(
            evaluate_redirect(&cur, location, 0, false),
            RedirectDecision::AllowSameOrigin { .. }
        )
    });
    filter_redirect_headers(headers, same_origin)
}

/// Returns `true` only when `ip` belongs to one of this computer's actual subnets.
#[must_use]
pub fn is_ip_on_local_networks(ip: [u8; 4], subnets: &[Ipv4Subnet]) -> bool {
    subnets.iter().any(|s| s.contains(ip))
}

fn default_port_for(scheme: &str) -> Option<u16> {
    match scheme {
        "http" => Some(80),
        "https" => Some(443),
        "rtsp" => Some(554),
        "rtsps" => Some(322),
        _ => None,
    }
}

fn parse_host_port(host_port: &str, default_port: u16) -> Result<(String, u16), &'static str> {
    if host_port.is_empty() {
        return Err("Camera address is missing a host.");
    }
    if host_port.starts_with('[') {
        let Some(end) = host_port.find(']') else {
            return Err("Invalid IPv6 host in camera address.");
        };
        let host = host_port[..=end].to_ascii_lowercase();
        let rest = &host_port[end + 1..];
        let port = if rest.is_empty() {
            default_port
        } else if let Some(p) = rest.strip_prefix(':') {
            p.parse::<u16>()
                .map_err(|_| "Invalid port in camera address.")?
        } else {
            return Err("Invalid port in camera address.");
        };
        return Ok((host, port));
    }
    match host_port.rsplit_once(':') {
        Some((h, p)) if !h.is_empty() => {
            let port = p
                .parse::<u16>()
                .map_err(|_| "Invalid port in camera address.")?;
            Ok((h.to_ascii_lowercase(), port))
        }
        Some(_) => Err("Camera address is missing a host."),
        None => Ok((host_port.to_ascii_lowercase(), default_port)),
    }
}

fn format_clean_url(origin: &UrlOrigin, path_and_query: &str, default_port: u16) -> String {
    if origin.port == default_port {
        format!("{}://{}{}", origin.scheme, origin.host, path_and_query)
    } else {
        format!(
            "{}://{}:{}{}",
            origin.scheme, origin.host, origin.port, path_and_query
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cross_origin_and_downgrade_redirects_never_carry_credentials() {
        let src = parse_camera_url("https://admin:secret@127.0.0.1:8443/live")
            .unwrap_or_else(|e| panic!("{e}"));
        assert!(src.had_userinfo);
        assert!(!src.clean_url.contains("secret"));

        // Different host -> refused by default, clean target stripped of userinfo.
        let other = evaluate_redirect(&src, "https://other:pw@127.0.0.2:8443/s", 0, false);
        assert_eq!(
            other,
            RedirectDecision::Refuse {
                message: REDIRECT_REFUSED_MSG,
                next_step: REDIRECT_NEXT_STEP,
                clean_target: Some("https://127.0.0.2:8443/s".to_owned()),
            }
        );

        // Anonymous cross-origin allowed strips credentials strictly.
        let anon = evaluate_redirect(&src, "https://127.0.0.2:8443/s", 0, true);
        assert_eq!(
            anon,
            RedirectDecision::FollowWithoutCredentials {
                clean_url: "https://127.0.0.2:8443/s".to_owned(),
                send_credentials: false,
            }
        );

        // Scheme downgrade https -> http is refused even with anonymous flag on.
        let down = evaluate_redirect(&src, "http://127.0.0.1:8443/live", 0, true);
        assert!(matches!(down, RedirectDecision::Refuse { .. }));
    }

    #[test]
    fn same_origin_relative_redirect_and_header_stripping_work() {
        let src =
            parse_camera_url("rtsp://cam:pw@192.168.1.5/main").unwrap_or_else(|e| panic!("{e}"));
        let rel = evaluate_redirect(&src, "/backup", 0, false);
        assert_eq!(
            rel,
            RedirectDecision::AllowSameOrigin {
                clean_url: "rtsp://192.168.1.5/backup".to_owned(),
                send_credentials: true,
            }
        );
        let headers = vec![
            ("Authorization".to_owned(), "Basic abc".to_owned()),
            ("Cookie".to_owned(), "sid=1".to_owned()),
            ("User-Agent".to_owned(), "lumap".to_owned()),
        ];
        let stripped = filter_redirect_headers(&headers, false);
        assert_eq!(
            stripped,
            vec![("User-Agent".to_owned(), "lumap".to_owned())]
        );
        assert_eq!(filter_redirect_headers(&headers, true).len(), 3);
    }

    #[test]
    fn local_subnet_matching_checks_actual_interfaces_not_all_private_ranges() {
        let nics = [Ipv4Subnet {
            addr: [192, 168, 50, 12],
            prefix_len: 24,
        }];
        assert!(is_ip_on_local_networks([192, 168, 50, 200], &nics));
        assert!(!is_ip_on_local_networks([192, 168, 1, 5], &nics));
        assert!(!is_ip_on_local_networks([10, 0, 0, 9], &nics));
    }
}
