//! Which addresses a camera password may be sent to, and which addresses "Find cameras" may
//! follow.
//!
//! A password is typed for one camera: the host of its stream URL. A show file names that URL and
//! may also name a wake-up URL, and a camera's own replies (a wake-up answer, an HTTP redirect)
//! may name further addresses. The password goes only to the camera's own host: a request to any
//! other host is sent without it.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

/// Scheme, host and port of the camera URL a password was typed for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CameraOrigin {
    scheme: String,
    host: String,
    port: u16,
}

impl CameraOrigin {
    /// Reads the origin of an `http`, `https`, `rtsp` or `rtsps` URL. Ports left out take the
    /// scheme's default; the host is compared without case, IPv6 brackets or a trailing dot.
    #[must_use]
    pub fn of(url: &str) -> Option<Self> {
        let (scheme, rest) = url.trim().split_once("://")?;
        let scheme = scheme.to_ascii_lowercase();
        let authority = rest.split(['/', '?', '#']).next()?;
        let host_port = authority.rsplit_once('@').map_or(authority, |(_, hp)| hp);
        let (host, port) = if let Some(bracketed) = host_port.strip_prefix('[') {
            let (host, tail) = bracketed.split_once(']')?;
            (host, tail.strip_prefix(':'))
        } else {
            match host_port.rsplit_once(':') {
                Some((h, p)) => (h, Some(p)),
                None => (host_port, None),
            }
        };
        let port = match port {
            Some(p) if !p.is_empty() => p.parse::<u16>().ok()?,
            _ => default_port(&scheme)?,
        };
        let host = normalise_host(host)?;
        Some(Self { scheme, host, port })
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
        let Some(other) = Self::of(url) else {
            return false;
        };
        other.host == self.host && (other.scheme != self.scheme || other.port == self.port)
    }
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

/// True when "Find cameras" may follow `ip`: an address on a local network (RFC 1918 private
/// IPv4, IPv4 link-local, IPv6 link-local or unique-local). Loopback is followed only when the
/// reply itself came from this computer (`sender` is loopback), which is how tests stand in for a
/// camera; public addresses, multicast and unspecified addresses are never followed.
#[must_use]
pub fn is_followable_camera_addr(ip: IpAddr, sender: Option<IpAddr>) -> bool {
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
}
