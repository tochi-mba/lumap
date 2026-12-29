//! Multi-interface ONVIF WS-Discovery across all local Wi-Fi and Ethernet adapters.
//!
//! Sends probes from every unique non-virtual LAN IPv4 address (not only the default route),
//! deduplicates replies across interfaces, remembers which adapter heard each camera, and
//! resolves SOAP `GetStreamUri` on that adapter within the shared [`RESOLVE_BUDGET`].

use super::netcam_discover::{
    build_ws_discovery_probe, discover_lan_cameras_with_window, next_message_id,
    parse_ws_discovery_probe_matches, push_unique_camera, resolve_onvif_stream_uri,
    DiscoveredLanCamera, MAX_FOLLOWED_CAMERAS, MAX_LISTED_CAMERAS, ONVIF_DISCOVERY_PORT,
    ONVIF_MULTICAST_ADDR, RESOLVE_BUDGET, SOAP_TIMEOUT, UDP_POLL_SLICE,
};
use super::netcam_wakeup::is_followable_camera_url;
use std::collections::HashMap;
use std::io::ErrorKind;
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, UdpSocket};
use std::time::{Duration, Instant};

/// Deduplicates candidate adapter bind addresses, dropping unspecified (`0.0.0.0`) and multicast
/// addresses.
#[must_use]
pub fn unique_lan_bind_addrs(bind_addrs: &[Ipv4Addr]) -> Vec<Ipv4Addr> {
    let mut out = Vec::new();
    for &ip in bind_addrs {
        if ip.is_unspecified() || ip.is_multicast() {
            continue;
        }
        if !out.contains(&ip) {
            out.push(ip);
        }
    }
    out
}

/// Discovers ONVIF cameras across every unique usable IPv4 address in `bind_addrs`.
///
/// Deduplicates `bind_addrs` (ignoring `0.0.0.0` and multicast addresses). If none remain,
/// delegates directly to [`discover_lan_cameras_with_window`] on the default route. Individual
/// adapter bind failures are skipped unless every adapter fails.
pub fn discover_lan_cameras_on_interfaces(
    bind_addrs: &[Ipv4Addr],
    window: Duration,
    resolve_stream_uri: bool,
) -> Result<Vec<DiscoveredLanCamera>, String> {
    let unique = unique_lan_bind_addrs(bind_addrs);
    if unique.is_empty() {
        return discover_lan_cameras_with_window(None, window, resolve_stream_uri);
    }

    let mut sockets: Vec<(Option<Ipv4Addr>, UdpSocket)> = Vec::new();
    let mut last_err = None;
    for ip in unique {
        match UdpSocket::bind(SocketAddrV4::new(ip, 0)) {
            Ok(socket) => {
                let _ = socket.set_multicast_ttl_v4(4);
                sockets.push((Some(ip), socket));
            }
            Err(e) => {
                log::debug!("camera search: could not bind UDP discovery socket on {ip}: {e}");
                last_err = Some(format!(
                    "could not open UDP discovery socket on {ip}: {e}"
                ));
            }
        }
    }
    if sockets.is_empty() {
        return Err(last_err
            .unwrap_or_else(|| "could not open UDP discovery socket on any adapter".into()));
    }

    let target = SocketAddr::V4(SocketAddrV4::new(
        ONVIF_MULTICAST_ADDR,
        ONVIF_DISCOVERY_PORT,
    ));
    discover_with_sockets(&sockets, target, window, resolve_stream_uri)
}

/// Fan-out WS-Discovery across already-bound `(adapter_ip, socket)` pairs, deduplicating replies
/// and resolving each camera's SOAP `GetStreamUri` on the adapter that heard it.
pub(crate) fn discover_with_sockets(
    sockets: &[(Option<Ipv4Addr>, UdpSocket)],
    target: SocketAddr,
    window: Duration,
    resolve_stream_uri: bool,
) -> Result<Vec<DiscoveredLanCamera>, String> {
    if sockets.is_empty() {
        return Ok(Vec::new());
    }
    let probe = build_ws_discovery_probe(&next_message_id());
    let mut sent_any = false;
    let mut last_send_err = None;
    for (_, socket) in sockets {
        match socket.send_to(probe.as_bytes(), target) {
            Ok(_) => sent_any = true,
            Err(e) => {
                last_send_err = Some(format!("sending WS-Discovery probe failed: {e}"));
            }
        }
    }
    if !sent_any {
        return Err(last_send_err
            .unwrap_or_else(|| "sending WS-Discovery probe failed on every adapter".into()));
    }

    let (mut found, heard_on) = poll_sockets(sockets, target, &probe, window)?;
    if resolve_stream_uri {
        let budget_end = Instant::now() + RESOLVE_BUDGET;
        for cam in found.iter_mut().take(MAX_FOLLOWED_CAMERAS) {
            let left = budget_end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            let bind_addr = heard_on
                .get(&(cam.host.clone(), cam.xaddr.clone()))
                .copied()
                .flatten();
            resolve_onvif_stream_uri(cam, bind_addr, SOAP_TIMEOUT.min(left));
        }
    }
    found.sort_by(|a, b| a.host.cmp(&b.host).then_with(|| a.name.cmp(&b.name)));
    Ok(found)
}

fn poll_sockets(
    sockets: &[(Option<Ipv4Addr>, UdpSocket)],
    target: SocketAddr,
    probe: &str,
    window: Duration,
) -> Result<(Vec<DiscoveredLanCamera>, HashMap<(String, String), Option<Ipv4Addr>>), String> {
    let deadline = Instant::now() + window;
    let resend_at = Instant::now() + (window / 4).min(Duration::from_millis(250));
    let mut resent = false;
    let mut found: Vec<DiscoveredLanCamera> = Vec::new();
    let mut heard_on: HashMap<(String, String), Option<Ipv4Addr>> = HashMap::new();
    let mut buf = vec![0u8; 64 * 1024];
    let mut last_read_err = None;
    let socket_count = u32::try_from(sockets.len().max(1)).unwrap_or(u32::MAX);

    loop {
        let now = Instant::now();
        if now >= deadline {
            break;
        }
        if !resent && found.is_empty() && now >= resend_at {
            for (_, socket) in sockets {
                let _ = socket.send_to(probe.as_bytes(), target);
            }
            resent = true;
        }
        let slice = (UDP_POLL_SLICE / socket_count).max(Duration::from_millis(1));
        for (bind_ip, socket) in sockets {
            let step_now = Instant::now();
            if step_now >= deadline {
                break;
            }
            let wait = deadline.saturating_duration_since(step_now).min(slice);
            let _ = socket.set_read_timeout(Some(wait));
            match socket.recv_from(&mut buf) {
                Ok((n, src)) => {
                    let xml = String::from_utf8_lossy(&buf[..n]);
                    for cam in parse_ws_discovery_probe_matches(&xml, Some(src.ip())) {
                        if found.len() >= MAX_LISTED_CAMERAS {
                            break;
                        }
                        if is_followable_camera_url(&cam.xaddr, Some(src.ip())) {
                            heard_on
                                .entry((cam.host.clone(), cam.xaddr.clone()))
                                .or_insert(*bind_ip);
                            push_unique_camera(&mut found, cam);
                        }
                    }
                }
                Err(e)
                    if matches!(
                        e.kind(),
                        ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted
                    ) => {}
                Err(e) => {
                    last_read_err = Some(format!("reading WS-Discovery replies failed: {e}"));
                }
            }
        }
    }

    if found.is_empty() {
        if let Some(err) = last_read_err {
            return Err(err);
        }
    }
    Ok((found, heard_on))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    #[test]
    fn unique_lan_bind_addrs_deduplicates_and_drops_unspecified_and_multicast() {
        let a = Ipv4Addr::new(192, 168, 1, 20);
        let b = Ipv4Addr::new(10, 0, 0, 5);
        let input = [
            Ipv4Addr::UNSPECIFIED,
            a,
            Ipv4Addr::new(239, 255, 255, 250),
            b,
            a,
            Ipv4Addr::new(224, 0, 0, 1),
            b,
        ];
        assert_eq!(unique_lan_bind_addrs(&input), vec![a, b]);
        assert!(unique_lan_bind_addrs(&[
            Ipv4Addr::UNSPECIFIED,
            Ipv4Addr::new(239, 255, 255, 250),
        ])
        .is_empty());
    }

    #[test]
    fn discover_with_sockets_fans_out_deduplicates_and_resolves_per_adapter() {
        let soap_listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let soap_port = soap_listener.local_addr().unwrap().port();
        let soap_srv = std::thread::spawn(move || {
            for _ in 0..3 {
                let (mut sock, _) = soap_listener.accept().unwrap();
                let _ = sock.set_read_timeout(Some(Duration::from_millis(300)));
                let mut buf = [0u8; 2048];
                let n = sock.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                let body = if req.contains("GetCapabilities") {
                    format!(
                        "<s:Envelope><s:Body><tt:Media><tt:XAddr>http://127.0.0.1:{soap_port}/onvif/media</tt:XAddr></tt:Media></s:Body></s:Envelope>"
                    )
                } else if req.contains("GetProfiles") {
                    "<s:Envelope><s:Body><trt:Profiles token=\"p0\"/></s:Body></s:Envelope>"
                        .to_string()
                } else {
                    "<s:Envelope><s:Body><tt:Uri>rtsp://127.0.0.1:554/shared</tt:Uri></s:Body></s:Envelope>"
                        .to_string()
                };
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/soap+xml\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = sock.write_all(resp.as_bytes());
            }
        });

        let client_a = UdpSocket::bind("127.0.0.1:0").unwrap();
        let client_b = UdpSocket::bind("127.0.0.1:0").unwrap();
        let port_a = client_a.local_addr().unwrap().port();
        let port_b = client_b.local_addr().unwrap().port();

        let responder = UdpSocket::bind("127.0.0.1:0").unwrap();
        let responder_addr = responder.local_addr().unwrap();
        let udp_srv = std::thread::spawn(move || {
            let mut buf = [0u8; 2048];
            for _ in 0..2 {
                let (_, peer) = responder.recv_from(&mut buf).unwrap();
                let reply = if peer.port() == port_a {
                    format!(
                        "<s:Envelope><s:Body><d:ProbeMatches>\
                         <d:ProbeMatch><d:Scopes>onvif://www.onvif.org/name/SharedCam</d:Scopes>\
                         <d:XAddrs>http://127.0.0.1:{soap_port}/onvif/device_service</d:XAddrs></d:ProbeMatch>\
                         <d:ProbeMatch><d:Scopes>onvif://www.onvif.org/name/CamOnA</d:Scopes>\
                         <d:XAddrs>http://127.0.0.1:9/onvif/a</d:XAddrs></d:ProbeMatch>\
                         </d:ProbeMatches></s:Body></s:Envelope>"
                    )
                } else {
                    assert_eq!(peer.port(), port_b);
                    "<s:Envelope><s:Body><d:ProbeMatches>\
                     <d:ProbeMatch><d:Scopes>onvif://www.onvif.org/name/SharedCam</d:Scopes>\
                     <d:XAddrs>http://127.0.0.1:{PORT}/onvif/device_service</d:XAddrs></d:ProbeMatch>\
                     <d:ProbeMatch><d:Scopes>onvif://www.onvif.org/name/CamOnB</d:Scopes>\
                     <d:XAddrs>http://127.0.0.1:9/onvif/b</d:XAddrs></d:ProbeMatch>\
                     </d:ProbeMatches></s:Body></s:Envelope>"
                        .replace("{PORT}", &soap_port.to_string())
                };
                let _ = responder.send_to(reply.as_bytes(), peer);
            }
        });

        let sockets = vec![
            (Some(Ipv4Addr::LOCALHOST), client_a),
            (Some(Ipv4Addr::LOCALHOST), client_b),
        ];
        let found = discover_with_sockets(
            &sockets,
            responder_addr,
            Duration::from_millis(350),
            true,
        )
        .unwrap();
        let _ = udp_srv.join();
        let _ = soap_srv.join();

        let names: Vec<&str> = found.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["CamOnA", "CamOnB", "SharedCam"]);
        let shared = found.iter().find(|c| c.name == "SharedCam").unwrap();
        assert_eq!(
            shared.stream_url.as_deref(),
            Some("rtsp://127.0.0.1:554/shared")
        );
    }

    #[test]
    fn empty_or_invalid_bind_list_returns_ok_or_delegates_without_panicking() {
        let sockets: Vec<(Option<Ipv4Addr>, UdpSocket)> = Vec::new();
        let target = SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::LOCALHOST, 3702));
        assert!(discover_with_sockets(&sockets, target, Duration::from_millis(10), false)
            .unwrap()
            .is_empty());
        // Filtering drops unspecified and multicast addresses cleanly.
        let filtered = unique_lan_bind_addrs(&[
            Ipv4Addr::UNSPECIFIED,
            Ipv4Addr::new(224, 0, 0, 251),
            Ipv4Addr::new(239, 255, 255, 250),
        ]);
        assert!(filtered.is_empty());
    }
}
