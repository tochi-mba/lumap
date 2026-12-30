//! Anti-loopback guard for OSC feedback destinations (`todo/osc-feedback-not-to-itself.md`).

use std::net::{IpAddr, SocketAddr, ToSocketAddrs};

pub(super) const SELF_OSC_FEEDBACK_ERR: &str =
    "That is lumap's own port, so it would talk to itself. Choose the port your other app listens on.";

pub(super) fn is_self_osc_target(target: &str, own: SocketAddr) -> bool {
    let parsed_addr = target
        .parse::<SocketAddr>()
        .ok()
        .or_else(|| target.to_socket_addrs().ok()?.next());
    let (host, port) = match parsed_addr {
        Some(sa) => (Some(sa.ip()), sa.port()),
        None => {
            let Some((h, p)) = target.rsplit_once(':') else {
                return false;
            };
            let Ok(port) = p.parse::<u16>() else {
                return false;
            };
            let host_clean = h.trim_matches(|c| c == '[' || c == ']');
            if host_clean.eq_ignore_ascii_case("localhost") {
                return port == own.port();
            }
            (host_clean.parse::<IpAddr>().ok(), port)
        }
    };
    if port != own.port() {
        return false;
    }
    let Some(ip) = host else {
        return false;
    };
    if ip.is_loopback() || ip.is_unspecified() {
        return true;
    }
    if own.ip().is_unspecified() {
        if let Some(lan) = lumap_control::web::lan_ip() {
            if ip == lan {
                return true;
            }
        }
        return lumap_control::web::lan_interfaces()
            .into_iter()
            .any(|nic| nic.ip == ip);
    }
    ip == own.ip()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::state::Editor;
    use lumap_core::project::demo_project;

    #[test]
    fn osc_feedback_refuses_lumaps_own_port_and_keeps_old_target() {
        let mut ed = Editor::new(demo_project(), None);
        let own_port = ed.start_ephemeral_osc();
        let other_port = if own_port == 65_000 { 65_001 } else { 65_000 };
        ed.set_feedback(&format!("127.0.0.1:{other_port}")).unwrap();
        assert!(ed.feedback.is_some());

        for target in [
            format!("127.0.0.1:{own_port}"),
            format!("localhost:{own_port}"),
            format!("[::1]:{own_port}"),
        ] {
            let err = ed.set_feedback(&target).unwrap_err();
            assert_eq!(err, SELF_OSC_FEEDBACK_ERR, "target={target}");
            assert!(ed.feedback.is_some(), "previous feedback target must stay");
        }
    }
}
