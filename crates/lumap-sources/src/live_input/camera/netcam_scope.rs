//! Which addresses a camera password may be sent to, and which addresses "Find cameras" may
//! follow.
//!
//! A password is typed for one camera: the host of its stream URL. A show file names that URL and
//! may also name a wake-up URL, and a camera's own replies (a wake-up answer, an HTTP redirect)
//! may name further addresses. lumap's own readers send the password only to the camera's own
//! host: a request they make to any other host is sent without it. (A stream handed to ffmpeg
//! carries the password in its URL, and what ffmpeg does with a redirect is ffmpeg's: see
//! `netcam_ffmpeg.rs`.)
//!
//! There is one URL parser, [`split_url`]. The password check ([`CameraOrigin`]) and every
//! connection (`parse_http_url`, the probe, discovery) read the host and port from it, and the
//! connecting code hands the very [`CameraUrl`] it connects to to the check. A URL two readers
//! could disagree about is refused outright: userinfo with more than one `@`, a `#` before the
//! path, a backslash, whitespace or a control character in the authority (or a control character
//! anywhere), and an IPv4 host written any way but four plain decimal numbers.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

/// The pieces of a camera URL, as read by the one parser every camera connection uses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CameraUrl {
    /// Lowercase URL scheme (`"http"`, `"https"`, `"rtsp"`, ...).
    pub scheme: String,
    /// Host as connected to: a name, an IPv4 literal, or an IPv6 literal without brackets.
    pub host: String,
    /// Target TCP port (the scheme's default when the URL leaves it out).
    pub port: u16,
    /// Request path and optional query string (starts with `'/'`; a fragment is dropped).
    pub path_and_query: String,
    /// Optional embedded username.
    pub username: Option<String>,
    /// Optional embedded password (never logged).
    pub password: Option<String>,
}

impl CameraUrl {
    /// `Host` header value (`host` for the default port, else `host:port`).
    #[must_use]
    pub fn host_header(&self) -> String {
        let host = if self.host.contains(':') {
            format!("[{}]", self.host)
        } else {
            self.host.clone()
        };
        if default_port(&self.scheme) == Some(self.port) {
            host
        } else {
            format!("{host}:{}", self.port)
        }
    }
}

/// A URL split into its parts by [`split_url`]; the port is `None` when the URL leaves it out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UrlParts {
    /// Lowercase scheme.
    pub scheme: String,
    /// Userinfo before the `@`, if any.
    pub userinfo: Option<String>,
    /// Host without IPv6 brackets.
    pub host: String,
    /// Port when written.
    pub port: Option<u16>,
    /// Path and query, starting with `/`, without the fragment.
    pub path_and_query: String,
}

/// The one URL splitter behind every camera connection and every password decision.
///
/// # Errors
/// A sentence naming why the URL is refused: no `scheme://`, an empty host, a bad port, or any of
/// the ambiguous spellings this module's doc lists.
pub fn split_url(url: &str) -> Result<UrlParts, String> {
    let trimmed = url.trim();
    if trimmed.chars().any(char::is_control) {
        return Err("the camera address has a control character in it".into());
    }
    let (scheme, rest) = trimmed
        .split_once("://")
        .ok_or_else(|| "the camera address has no scheme such as http://".to_string())?;
    if scheme.is_empty()
        || !scheme
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
    {
        return Err("the camera address has no scheme such as http://".into());
    }
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (authority, tail) = rest.split_at(end);
    if tail.starts_with('#') {
        return Err("the camera address has a # before its path".into());
    }
    if authority.contains('\\') {
        return Err("the camera address has a backslash in its host part".into());
    }
    if authority.chars().any(char::is_whitespace) {
        return Err("the camera address has a space in its host part".into());
    }
    if authority.matches('@').count() > 1 {
        return Err("the camera address has more than one @ in its host part".into());
    }
    let (userinfo, host_port) = match authority.split_once('@') {
        Some((info, hp)) => (Some(info.to_string()), hp),
        None => (None, authority),
    };
    let (host, port) = split_host_port(host_port)?;
    let tail = tail.split('#').next().unwrap_or_default();
    let path_and_query = if tail.is_empty() {
        "/".to_string()
    } else if tail.starts_with('?') {
        format!("/{tail}")
    } else {
        tail.to_string()
    };
    if path_and_query.chars().any(char::is_whitespace) {
        return Err("the camera address has a space in its path".into());
    }
    Ok(UrlParts {
        scheme: scheme.to_ascii_lowercase(),
        userinfo,
        host,
        port,
        path_and_query,
    })
}

fn split_host_port(host_port: &str) -> Result<(String, Option<u16>), String> {
    let (host, port) = if let Some(bracketed) = host_port.strip_prefix('[') {
        let (host, tail) = bracketed
            .split_once(']')
            .ok_or_else(|| "the camera address has an unclosed [ in its host".to_string())?;
        let port = match tail {
            "" => None,
            t => Some(
                t.strip_prefix(':')
                    .ok_or_else(|| "the camera address has text after its ] host".to_string())?,
            ),
        };
        let addr = host.split('%').next().unwrap_or_default();
        if addr.parse::<Ipv6Addr>().is_err() {
            return Err("the camera address has a bad IPv6 host".into());
        }
        (host, port)
    } else {
        match host_port.rsplit_once(':') {
            Some((h, p)) => (h, Some(p)),
            None => (host_port, None),
        }
    };
    let port = match port {
        Some(p) if !p.is_empty() => {
            if !p.bytes().all(|b| b.is_ascii_digit()) {
                return Err(format!("the camera address has a bad port {p:?}"));
            }
            Some(
                p.parse::<u16>()
                    .map_err(|_| format!("the camera address has a bad port {p:?}"))?,
            )
        }
        _ => None,
    };
    if host.is_empty() {
        return Err("the camera address has no host".into());
    }
    if !host_port.starts_with('[') {
        check_name_or_ipv4(host)?;
    }
    Ok((host.to_string(), port))
}

/// A host that is not bracketed: letters, digits, `-`, `_` and `.` only, and when its last label
/// is a number (which URL readers treat as IPv4) exactly four plain decimal numbers 0 to 255.
fn check_name_or_ipv4(host: &str) -> Result<(), String> {
    if !host
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
    {
        return Err("the camera address has a character a host name cannot have".into());
    }
    let bare = host.strip_suffix('.').unwrap_or(host);
    let last = bare.rsplit('.').next().unwrap_or_default();
    let numeric = !last.is_empty()
        && (last.bytes().all(|b| b.is_ascii_digit())
            || last
                .strip_prefix("0x")
                .or_else(|| last.strip_prefix("0X"))
                .is_some_and(|h| h.bytes().all(|b| b.is_ascii_hexdigit())));
    if !numeric {
        return Ok(());
    }
    let labels: Vec<&str> = bare.split('.').collect();
    let canonical = labels.len() == 4
        && labels.iter().all(|l| {
            !l.is_empty()
                && l.len() <= 3
                && l.bytes().all(|b| b.is_ascii_digit())
                && (l.len() == 1 || !l.starts_with('0'))
                && l.parse::<u16>().is_ok_and(|n| n <= 255)
        });
    if canonical {
        Ok(())
    } else {
        Err("the camera address writes its IP address in an unusual way; use four numbers such as 192.168.1.23".into())
    }
}

/// Parses a camera URL whose scheme lumap connects to (`http`, `https`, `rtsp`, `rtsps`) into
/// the target a connection uses.
///
/// # Errors
/// Any refusal of [`split_url`], or a scheme lumap does not know.
pub fn parse_camera_url(url: &str) -> Result<CameraUrl, String> {
    let parts = split_url(url)?;
    let port = match parts.port {
        Some(p) => p,
        None => default_port(&parts.scheme).ok_or_else(|| {
            format!(
                "the camera address uses {}://, which lumap does not open",
                parts.scheme
            )
        })?,
    };
    if default_port(&parts.scheme).is_none() {
        return Err(format!(
            "the camera address uses {}://, which lumap does not open",
            parts.scheme
        ));
    }
    let (username, password) = match parts.userinfo {
        Some(info) => match info.split_once(':') {
            Some((u, p)) => (Some(u.to_string()), Some(p.to_string())),
            None => (Some(info), None),
        },
        None => (None, None),
    };
    Ok(CameraUrl {
        scheme: parts.scheme,
        host: parts.host,
        port,
        path_and_query: parts.path_and_query,
        username,
        password,
    })
}

/// Scheme, host and port of the camera URL a password was typed for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CameraOrigin {
    scheme: String,
    host: String,
    port: u16,
}

impl CameraOrigin {
    /// Reads the origin of an `http`, `https`, `rtsp` or `rtsps` URL through [`parse_camera_url`].
    /// Ports left out take the scheme's default; the host is compared without case, IPv6
    /// brackets or a trailing dot. A URL the parser refuses has no origin.
    #[must_use]
    pub fn of(url: &str) -> Option<Self> {
        parse_camera_url(url).ok().and_then(|u| Self::of_target(&u))
    }

    /// The origin of a target already parsed for connecting.
    #[must_use]
    pub fn of_target(target: &CameraUrl) -> Option<Self> {
        Some(Self {
            scheme: target.scheme.clone(),
            host: normalise_host(&target.host)?,
            port: target.port,
        })
    }

    /// True when the camera's password may be sent to `target`, the very host and port about to
    /// be connected to. The same rule as [`Self::allows`].
    #[must_use]
    pub fn allows_target(&self, target: &CameraUrl) -> bool {
        Self::of_target(target).is_some_and(|other| self.allows_origin(&other))
    }

    /// True when `target` is on the camera's host, whatever its scheme or port.
    #[must_use]
    pub fn same_host_target(&self, target: &CameraUrl) -> bool {
        Self::of_target(target).is_some_and(|o| o.host == self.host)
    }

    fn allows_origin(&self, other: &Self) -> bool {
        other.host == self.host && (other.scheme != self.scheme || other.port == self.port)
    }

    /// The normalised host (an IP address in its canonical spelling, or a lowercase name).
    #[must_use]
    pub fn host(&self) -> &str {
        &self.host
    }

    /// True when `url` names the same host as this camera, whatever its scheme or port.
    #[must_use]
    pub fn same_host(&self, url: &str) -> bool {
        Self::of(url).is_some_and(|o| o.host == self.host)
    }

    /// True when the camera's password may be sent with a request to `url`.
    ///
    /// The host must be the camera's. For the same scheme the port must match too, so a second
    /// web server on another port is another service. A different scheme on the same host (the
    /// HTTP wake-up of an RTSP camera, or the RTSP stream a camera's own web page announces) is
    /// the same camera by design, so only the host is compared.
    #[must_use]
    pub fn allows(&self, url: &str) -> bool {
        Self::of(url).is_some_and(|other| self.allows_origin(&other))
    }
}

/// True when `target`'s host is an IP literal that [`is_followable_camera_addr`] accepts: the
/// same rule as [`is_followable_camera_url`], on a target already parsed for connecting.
#[must_use]
pub fn is_followable_camera_target(target: &CameraUrl, sender: Option<IpAddr>) -> bool {
    CameraOrigin::of_target(target)
        .and_then(|o| o.host.parse::<IpAddr>().ok())
        .is_some_and(|ip| is_followable_camera_addr(ip, sender))
}

fn default_port(scheme: &str) -> Option<u16> {
    match scheme {
        "http" => Some(80),
        "https" => Some(443),
        "rtsp" => Some(554),
        "rtsps" => Some(322),
        _ => None,
    }
}

fn normalise_host(raw: &str) -> Option<String> {
    let trimmed = raw.trim().trim_end_matches('.');
    if trimmed.is_empty() {
        return None;
    }
    if let Ok(ip) = trimmed.parse::<IpAddr>() {
        return Some(ip.to_string());
    }
    Some(trimmed.to_ascii_lowercase())
}

fn is_metadata_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => matches!(
            v4.octets(),
            [169, 254, 169, 254] | [169, 254, 170, 2] | [169, 254, 169, 253]
        ),
        IpAddr::V6(v6) => {
            if let Some(mapped) = v6.to_ipv4_mapped() {
                return is_metadata_ip(IpAddr::V4(mapped));
            }
            // AWS EC2 IPv6 metadata endpoint (`fd00:ec2::254`).
            v6.segments() == [0xfd00, 0x0ec2, 0, 0, 0, 0, 0, 0x0254]
        }
    }
}

/// True when "Find cameras" may follow `ip`: an address on a local network (RFC 1918 private
/// IPv4, IPv4 link-local, IPv6 link-local or unique-local). Loopback is followed only when the
/// reply itself came from this computer (`sender` is loopback), which is how tests stand in for a
/// camera; public addresses, multicast, cloud metadata and unspecified addresses are never followed.
#[must_use]
pub fn is_followable_camera_addr(ip: IpAddr, sender: Option<IpAddr>) -> bool {
    if is_metadata_ip(ip) {
        return false;
    }
    match ip {
        IpAddr::V4(v4) => {
            is_local_v4(v4) || (v4.is_loopback() && sender.is_some_and(|s| s.is_loopback()))
        }
        IpAddr::V6(v6) => {
            if let Some(v4) = v6.to_ipv4_mapped() {
                return is_followable_camera_addr(IpAddr::V4(v4), sender);
            }
            is_local_v6(v6) || (v6.is_loopback() && sender.is_some_and(|s| s.is_loopback()))
        }
    }
}

fn is_local_v4(ip: Ipv4Addr) -> bool {
    ip.is_private() || ip.is_link_local()
}

fn is_local_v6(ip: Ipv6Addr) -> bool {
    let first = ip.segments()[0];
    (first & 0xffc0) == 0xfe80 || (first & 0xfe00) == 0xfc00
}

/// True when the host of `url` is an IP literal that [`is_followable_camera_addr`] accepts.
/// Names are never followed: a name could point anywhere.
#[must_use]
pub fn is_followable_camera_url(url: &str, sender: Option<IpAddr>) -> bool {
    CameraOrigin::of(url)
        .and_then(|o| o.host.parse::<IpAddr>().ok())
        .is_some_and(|ip| is_followable_camera_addr(ip, sender))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_camera_by_private_ip_keeps_its_password_with_and_without_a_port() {
        let phone = CameraOrigin::of("http://192.168.1.23:8080/video").unwrap();
        assert!(phone.allows("http://192.168.1.23:8080/shot.jpg"));
        assert!(phone.allows("HTTP://192.168.1.23:8080/"));
        assert!(!phone.allows("http://192.168.1.23/cgi"), "other web server");
        assert!(phone.allows("rtsp://192.168.1.23:554/h264"), "same camera");
        assert!(!phone.allows("http://192.168.1.24:8080/video"));
        assert!(!phone.allows("http://evil.example:8080/video"));

        let no_port = CameraOrigin::of("http://192.168.0.10/mjpeg").unwrap();
        assert!(no_port.allows("http://192.168.0.10:80/snap"));
        assert!(no_port.allows("http://admin:x@192.168.0.10/snap"));
        assert!(!no_port.allows("http://192.168.0.10:8080/snap"));

        let rtsp = CameraOrigin::of("rtsp://192.168.169.1:5000/").unwrap();
        assert!(rtsp.allows("http://192.168.169.1/app/getmediainfo"));
        assert!(rtsp.allows("rtsp://192.168.169.1:5000/live"));
        assert!(!rtsp.allows("rtsp://192.168.169.1/live"), "554 is not 5000");
        assert!(rtsp.same_host("rtsp://192.168.169.1/live"));
        assert!(!rtsp.same_host("rtsp://10.0.0.5:5000/live"));
    }

    #[test]
    fn hosts_compare_without_case_brackets_or_a_trailing_dot() {
        let cam = CameraOrigin::of("http://Cam.Local./video").unwrap();
        assert!(cam.allows("http://cam.local/video"));
        let v6 = CameraOrigin::of("http://[FE80::0001]:8080/").unwrap();
        assert!(v6.allows("http://[fe80::1]:8080/x"));
        assert!(!v6.allows("http://[fe80::2]:8080/x"));
        assert_eq!(v6.host(), "fe80::1");
        assert!(CameraOrigin::of("ftp://192.168.1.2/").is_none());
        assert!(CameraOrigin::of("http://:80/").is_none());
        assert!(!cam.allows("not a url"));
    }

    #[test]
    fn find_cameras_follows_only_local_network_addresses() {
        let lan: IpAddr = "192.168.1.44".parse().unwrap();
        let here: IpAddr = "127.0.0.1".parse().unwrap();
        for ok in [
            "192.168.1.44",
            "10.1.2.3",
            "172.16.0.9",
            "169.254.3.4",
            "fe80::1",
            "fd00::5",
        ] {
            assert!(
                is_followable_camera_addr(ok.parse().unwrap(), Some(lan)),
                "{ok}"
            );
        }
        for bad in [
            "8.8.8.8",
            "172.32.0.1",
            "127.0.0.1",
            "0.0.0.0",
            "239.255.255.250",
            "2001:db8::1",
        ] {
            assert!(
                !is_followable_camera_addr(bad.parse().unwrap(), Some(lan)),
                "{bad}"
            );
        }
        assert!(is_followable_camera_addr(here, Some(here)));
        assert!(!is_followable_camera_addr(here, None));
        assert!(is_followable_camera_url(
            "http://192.168.1.44:2020/onvif/device_service",
            Some(lan)
        ));
        assert!(!is_followable_camera_url(
            "http://camera.example/onvif",
            Some(lan)
        ));
        assert!(!is_followable_camera_url(
            "http://203.0.113.9/onvif",
            Some(lan)
        ));
    }

    #[test]
    fn ambiguous_camera_addresses_are_refused_by_the_one_parser() {
        for bad in [
            "http://192.168.1.23:8080#@203.0.113.9/x",
            "http://192.168.1.23#@203.0.113.9/",
            "http://192.168.1.23:8080\\@203.0.113.9/x",
            "http://a@b@203.0.113.9/x",
            "http://user:pa@ss@192.168.1.23/",
            "http://192.168.1.23\t@203.0.113.9/",
            "http://192.168.1.23\n@203.0.113.9/",
            "http://192.168.1.23 @203.0.113.9/",
            "http://192.168.1.23/x\r\nX-Evil: 1",
            "http://3232235799/",
            "http://0300.0250.1.23/",
            "http://0xc0.0xa8.1.23/",
            "http://0xc0a80117/",
            "http://192.168.279/",
            "http://192.168.1/",
            "http://192.168.01.23/",
            "http://192.168.1.256/",
            "http://192.168.1.23:8o/",
            "http://[fe80::1/",
            "http://[nothex]/",
            "http://fe80::1/",
        ] {
            assert!(split_url(bad).is_err(), "{bad:?} should be refused");
            assert!(CameraOrigin::of(bad).is_none(), "{bad:?} has no origin");
            assert!(!is_followable_camera_url(bad, None), "{bad:?}");
        }
    }

    #[test]
    fn ordinary_camera_addresses_still_parse_to_the_host_they_connect_to() {
        let u = parse_camera_url("http://admin:pw@192.168.1.23:8080/video?x=1#frag").unwrap();
        assert_eq!(u.host, "192.168.1.23");
        assert_eq!(u.port, 8080);
        assert_eq!(u.path_and_query, "/video?x=1");
        assert_eq!(u.username.as_deref(), Some("admin"));
        assert_eq!(u.password.as_deref(), Some("pw"));
        assert_eq!(u.host_header(), "192.168.1.23:8080");

        let q = parse_camera_url("http://192.168.0.10?a=b").unwrap();
        assert_eq!((q.port, q.path_and_query.as_str()), (80, "/?a=b"));
        assert_eq!(q.host_header(), "192.168.0.10");

        let v6 = parse_camera_url("rtsp://[fe80::1]:5000/live").unwrap();
        assert_eq!((v6.host.as_str(), v6.port), ("fe80::1", 5000));
        assert_eq!(v6.host_header(), "[fe80::1]:5000");

        let name = parse_camera_url("http://cam-1.local./mjpeg").unwrap();
        assert_eq!(name.host, "cam-1.local.");
        assert!(parse_camera_url("http://1.2.3.4./").is_ok());
        assert!(parse_camera_url("http://0.0.0.0/").is_ok());
        assert!(parse_camera_url("ftp://192.168.1.2/").is_err());
        assert!(split_url("actioncam://192.168.25.1:8080").is_ok());
    }

    #[test]
    fn the_check_and_the_connection_read_the_same_host() {
        let phone = CameraOrigin::of("http://192.168.1.23:8080/video").unwrap();
        let target = parse_camera_url("http://192.168.1.23:8080/shot.jpg").unwrap();
        assert!(phone.allows_target(&target));
        let elsewhere = parse_camera_url("http://203.0.113.9:8080/x").unwrap();
        assert!(!phone.allows_target(&elsewhere));
        assert!(!phone.same_host_target(&elsewhere));
        assert!(!is_followable_camera_target(&elsewhere, None));
    }
}
