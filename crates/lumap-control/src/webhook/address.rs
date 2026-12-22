//! The name a call goes by when this computer is asked whether a show may make it: scheme,
//! host, port and path, written one way however the show wrote them, and never the query.
//! What is asked about is what is sent: both come from the same request.

use super::{build_request, parse_http_url, HttpScheme, ParsedUrl};
use lumap_core::smart_home::SmartHomeTarget;

/// Where one call goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallAddress {
    /// The target's own address: `scheme://host:port/base/path`.
    pub address: String,
    /// The address this call posts to: for Home Assistant the service's own path, for a plain
    /// webhook the same as `address`.
    pub call: String,
    /// What is sent there, word for word: a yes is for this and nothing else.
    pub body: String,
}

/// `path` with everything but plain printable characters written as `%XX`, so a show cannot
/// dress up the address a person is asked about (text that runs right to left, look-alikes).
fn plain(path: &str) -> String {
    use std::fmt::Write as _;
    path.bytes().fold(String::new(), |mut out, b| {
        if b.is_ascii_graphic() {
            out.push(char::from(b));
        } else {
            let _ = write!(out, "%{b:02X}");
        }
        out
    })
}

fn written(url: &ParsedUrl, path: &str) -> String {
    let scheme = match url.scheme {
        HttpScheme::Http => "http",
        HttpScheme::Https => "https",
    };
    let path = path.trim_end_matches('/');
    format!("{scheme}://{}{}", plain(&url.host_port()), plain(path))
}

/// `url` written the one way: what an access token is kept under. `None` when it is not an
/// `http` or `https` address.
#[must_use]
pub fn address_of(url: &str) -> Option<String> {
    parse_http_url(url).map(|u| written(&u, &u.base_path))
}

/// Where calling `service` on `target` goes.
///
/// # Errors
/// What is wrong with the address, the service or the payload, as [`build_request`] says it.
pub fn call_address(
    target: &SmartHomeTarget,
    service: &str,
    payload_json: &str,
    allow_non_lan: bool,
) -> Result<CallAddress, String> {
    let request = build_request(target, service, payload_json, allow_non_lan)?;
    let url = parse_http_url(&target.url)
        .ok_or_else(|| "Enter a valid http:// or https:// address.".to_string())?;
    Ok(CallAddress {
        address: written(&url, &url.base_path),
        call: written(&url, &request.path),
        body: request.body,
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn target(url: &str, ha: bool) -> SmartHomeTarget {
        SmartHomeTarget {
            id: "t".into(),
            url: url.into(),
            is_home_assistant: ha,
            ..SmartHomeTarget::default()
        }
    }

    #[test]
    fn one_address_however_it_is_written_and_never_its_query() {
        for same in [
            "http://Lamp.local/Hook",
            " http://lamp.local:80/Hook/ ",
            "http://lamp.local./Hook?token=SECRET#x",
        ] {
            assert_eq!(address_of(same).unwrap(), "http://lamp.local:80/Hook");
        }
        // Another scheme, port, path or host is another address.
        for other in [
            "https://lamp.local:80/Hook",
            "http://lamp.local:81/Hook",
            "http://lamp.local/hook",
            "http://lamp2.local/Hook",
        ] {
            assert_ne!(address_of(other).unwrap(), "http://lamp.local:80/Hook");
        }
        assert_eq!(address_of("ftp://lamp.local"), None);
    }

    #[test]
    fn each_home_assistant_service_is_a_call_of_its_own() {
        let ha = target("http://homeassistant.local:8123", true);
        let light = call_address(&ha, "light.turn_off", "{}", false).unwrap();
        let door = call_address(&ha, "lock.unlock", "{}", false).unwrap();
        assert_eq!(light.address, "http://homeassistant.local:8123");
        assert_eq!(
            light.call,
            "http://homeassistant.local:8123/api/services/light/turn_off"
        );
        assert_ne!(light.call, door.call);
        let hook = call_address(&target("http://10.0.0.2/a", false), "", "{}", false).unwrap();
        assert_eq!(hook.call, hook.address);
        assert!(call_address(&target("http://example.com", false), "", "{}", false).is_err());
    }

    #[test]
    fn a_path_dressed_up_to_mislead_is_shown_plainly() {
        let odd = address_of("http://10.0.0.2/a\u{202e}b").unwrap();
        assert!(odd.is_ascii(), "{odd}");
        assert_eq!(odd, "http://10.0.0.2:80/a%E2%80%AEb");
    }
}
