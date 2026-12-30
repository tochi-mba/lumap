//! ONVIF WS-Discovery (`239.255.255.250:3702`) and lightweight SOAP stream URI resolution.
//!
//! Uses pure `std::net::UdpSocket` and a zero-dependency namespace-aware XML extractor to find
//! IP cameras on the local LAN within a bounded ~1.8 s window and resolve their `rtsp://...`
//! stream URLs when unauthenticated ONVIF SOAP access is enabled.
//!
//! Only addresses on a local network are followed ([`is_followable_camera_url`]), a camera may
//! only point the search's requests on to its own host (a stream address it names may be any
//! local-network address, and is only listed, never sent a password), at most [`MAX_FOLLOWED_CAMERAS`] are asked within
//! [`RESOLVE_BUDGET`], and no password or `Authorization` header is ever sent while searching.

use super::actioncam_connect;
use super::netcam_wakeup::{
    extract_url_host, is_followable_camera_target, is_followable_camera_url, parse_camera_url,
    parse_http_url, read_http_body, read_http_head, resolve_socket_addr, CameraOrigin, CameraUrl,
};
use lumap_core::project::strip_url_credentials;
use std::io::{ErrorKind, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, SocketAddrV4, UdpSocket};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Standard WS-Discovery IPv4 multicast address (`239.255.255.250`).
pub const ONVIF_MULTICAST_ADDR: Ipv4Addr = Ipv4Addr::new(239, 255, 255, 250);
/// Standard WS-Discovery UDP port (`3702`).
pub const ONVIF_DISCOVERY_PORT: u16 = 3702;
/// Default bounded receive window for WS-Discovery replies (`1.8 s`).
pub const DEFAULT_DISCOVERY_WINDOW: Duration = Duration::from_millis(1800);

pub(super) const SOAP_TIMEOUT: Duration = Duration::from_millis(650);
/// Most cameras one search lists; later replies are ignored.
pub const MAX_LISTED_CAMERAS: usize = 32;
/// Most cameras one search asks for a stream address (three short requests each).
pub const MAX_FOLLOWED_CAMERAS: usize = 16;
/// Time one search may spend asking cameras for stream addresses, after the listening window.
pub const RESOLVE_BUDGET: Duration = Duration::from_secs(5);
const MAX_SOAP_BODY_BYTES: usize = 128 * 1024;
pub(super) const UDP_POLL_SLICE: Duration = Duration::from_millis(150);

/// A LAN / ONVIF camera discovered via WS-Discovery.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveredLanCamera {
    /// Friendly device name extracted from ONVIF `Scopes`, or the host address as fallback.
    pub name: String,
    /// Camera host / IPv4 address extracted from `XAddrs` or the UDP source address.
    pub host: String,
    /// ONVIF device service URL (`XAddrs`).
    pub xaddr: String,
    /// Resolved `rtsp://...` stream URL from ONVIF `GetStreamUri` when available.
    pub stream_url: Option<String>,
    /// True when the ONVIF service asked for authentication (`401`/`403` or SOAP fault).
    pub needs_auth: bool,
}

/// Discovers ONVIF cameras on the LAN using the default ~1.8 s WS-Discovery window and resolves
/// unauthenticated RTSP stream URIs via SOAP `GetCapabilities` / `GetProfiles` / `GetStreamUri`.
pub fn discover_lan_cameras(
    bind_addr: Option<Ipv4Addr>,
) -> Result<Vec<DiscoveredLanCamera>, String> {
    discover_lan_cameras_with_window(bind_addr, DEFAULT_DISCOVERY_WINDOW, true)
}

/// Discovers ONVIF cameras on the LAN with an explicit receive `window` and optional SOAP
/// `GetStreamUri` resolution.
pub fn discover_lan_cameras_with_window(
    bind_addr: Option<Ipv4Addr>,
    window: Duration,
    resolve_stream_uri: bool,
) -> Result<Vec<DiscoveredLanCamera>, String> {
    let bind_ip = bind_addr.unwrap_or(Ipv4Addr::UNSPECIFIED);
    let socket = UdpSocket::bind(SocketAddrV4::new(bind_ip, 0))
        .map_err(|e| format!("could not open UDP discovery socket on {bind_ip}: {e}"))?;
    let _ = socket.set_multicast_ttl_v4(4);
    let target = SocketAddr::V4(SocketAddrV4::new(
        ONVIF_MULTICAST_ADDR,
        ONVIF_DISCOVERY_PORT,
    ));
    discover_with_socket(&socket, target, bind_addr, window, resolve_stream_uri)
}

pub(crate) fn discover_with_socket(
    socket: &UdpSocket,
    target: SocketAddr,
    bind_addr: Option<Ipv4Addr>,
    window: Duration,
    resolve_stream_uri: bool,
) -> Result<Vec<DiscoveredLanCamera>, String> {
    let probe = build_ws_discovery_probe(&next_message_id());
    socket
        .send_to(probe.as_bytes(), target)
        .map_err(|e| format!("sending WS-Discovery probe failed: {e}"))?;

    let deadline = Instant::now() + window;
    let resend_at = Instant::now() + (window / 4).min(Duration::from_millis(250));
    let mut resent = false;
    let mut found: Vec<DiscoveredLanCamera> = Vec::new();
    let mut buf = vec![0u8; 64 * 1024];

    loop {
        let now = Instant::now();
        if now >= deadline {
            break;
        }
        if !resent && found.is_empty() && now >= resend_at {
            let _ = socket.send_to(probe.as_bytes(), target);
            resent = true;
        }
        let wait = deadline.saturating_duration_since(now).min(UDP_POLL_SLICE);
        let _ = socket.set_read_timeout(Some(wait));
        match socket.recv_from(&mut buf) {
            Ok((n, src)) => {
                let xml = String::from_utf8_lossy(&buf[..n]);
                for cam in parse_ws_discovery_probe_matches(&xml, Some(src.ip())) {
                    if found.len() >= MAX_LISTED_CAMERAS {
                        break;
                    }
                    if is_followable_camera_url(&cam.xaddr, Some(src.ip())) {
                        push_unique_camera(&mut found, cam);
                    } else {
                        log::debug!(
                            "camera search: ignored a reply naming an address off this network"
                        );
                    }
                }
            }
            Err(e)
                if matches!(
                    e.kind(),
                    ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted
                ) => {}
            Err(e) => {
                if found.is_empty() {
                    return Err(format!("reading WS-Discovery replies failed: {e}"));
                }
                break;
            }
        }
    }

    if resolve_stream_uri {
        let budget_end = Instant::now() + RESOLVE_BUDGET;
        for cam in found.iter_mut().take(MAX_FOLLOWED_CAMERAS) {
            let left = budget_end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            resolve_onvif_stream_uri(cam, bind_addr, SOAP_TIMEOUT.min(left));
        }
    }
    found.sort_by(|a, b| a.host.cmp(&b.host).then_with(|| a.name.cmp(&b.name)));
    Ok(found)
}

pub(super) fn next_message_id() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    format!(
        "urn:uuid:{:08x}-4000-8000-{:012x}",
        (nanos >> 48) as u32,
        nanos as u64 & 0xffff_ffff_ffff
    )
}

/// Builds a standard ONVIF `NetworkVideoTransmitter` WS-Discovery `Probe` SOAP envelope.
#[must_use]
pub fn build_ws_discovery_probe(message_id: &str) -> String {
    concat!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>",
        "<e:Envelope xmlns:e=\"http://www.w3.org/2003/05/soap-envelope\" ",
        "xmlns:w=\"http://schemas.xmlsoap.org/ws/2004/08/addressing\" ",
        "xmlns:d=\"http://schemas.xmlsoap.org/ws/2005/04/discovery\" ",
        "xmlns:dn=\"http://www.onvif.org/ver10/network/wsdl\">",
        "<e:Header>",
        "<w:MessageID>",
    )
    .to_string()
        + message_id
        + concat!(
            "</w:MessageID>",
            "<w:To>urn:schemas-xmlsoap-org:ws:2005:04:discovery</w:To>",
            "<w:Action>http://schemas.xmlsoap.org/ws/2005/04/discovery/Probe</w:Action>",
            "</e:Header>",
            "<e:Body>",
            "<d:Probe><d:Types>dn:NetworkVideoTransmitter</d:Types></d:Probe>",
            "</e:Body>",
            "</e:Envelope>"
        )
}

/// Parses ONVIF WS-Discovery `ProbeMatches` XML into [`DiscoveredLanCamera`] entries.
#[must_use]
pub fn parse_ws_discovery_probe_matches(
    xml: &str,
    sender_ip: Option<IpAddr>,
) -> Vec<DiscoveredLanCamera> {
    let mut out = Vec::new();
    for block in find_all_elements(xml, "ProbeMatch") {
        let xaddrs_raw = find_first_element_text(&block, "XAddrs").unwrap_or_default();
        let Some(xaddr) = pick_preferred_xaddr(&xaddrs_raw) else {
            continue;
        };
        let host = extract_url_host(&xaddr)
            .or_else(|| sender_ip.map(|ip| ip.to_string()))
            .unwrap_or_default();
        if host.is_empty() {
            continue;
        }
        let scopes_raw = find_first_element_text(&block, "Scopes").unwrap_or_default();
        let name = extract_name_from_scopes(&scopes_raw).unwrap_or_else(|| host.clone());
        push_unique_camera(
            &mut out,
            DiscoveredLanCamera {
                name,
                host,
                xaddr,
                stream_url: None,
                needs_auth: false,
            },
        );
    }
    out
}

pub(super) fn push_unique_camera(list: &mut Vec<DiscoveredLanCamera>, cam: DiscoveredLanCamera) {
    if let Some(existing) = list
        .iter_mut()
        .find(|c| c.xaddr == cam.xaddr && c.host == cam.host)
    {
        if existing.name == existing.host && cam.name != cam.host {
            existing.name = cam.name;
        }
        return;
    }
    list.push(cam);
}

fn pick_preferred_xaddr(raw: &str) -> Option<String> {
    let urls: Vec<&str> = raw
        .split_whitespace()
        .map(str::trim)
        .filter(|u| {
            let l = u.to_ascii_lowercase();
            l.starts_with("http://") || l.starts_with("https://")
        })
        .collect();
    if urls.is_empty() {
        return None;
    }
    if let Some(v4) = urls
        .iter()
        .find(|u| extract_url_host(u).is_some_and(|h| h.parse::<Ipv4Addr>().is_ok()))
    {
        return Some((*v4).to_string());
    }
    Some(urls[0].to_string())
}

fn extract_name_from_scopes(scopes: &str) -> Option<String> {
    let mut name: Option<String> = None;
    let mut hardware: Option<String> = None;
    for token in scopes.split_whitespace() {
        let lower = token.to_ascii_lowercase();
        if let Some(idx) = lower.find("/name/") {
            let raw = &token[idx + "/name/".len()..];
            let decoded = clean_scope_value(raw);
            if !decoded.is_empty() {
                name = Some(decoded);
            }
        } else if let Some(idx) = lower.find("/hardware/") {
            let raw = &token[idx + "/hardware/".len()..];
            let decoded = clean_scope_value(raw);
            if !decoded.is_empty() {
                hardware = Some(decoded);
            }
        }
    }
    match (name, hardware) {
        (Some(n), Some(h)) if !n.eq_ignore_ascii_case(&h) => Some(format!("{n} ({h})")),
        (Some(n), _) => Some(n),
        (None, Some(h)) => Some(h),
        (None, None) => None,
    }
}

fn clean_scope_value(raw: &str) -> String {
    let decoded = percent_decode(raw.trim_matches('/'));
    decoded.replace('_', " ").trim().to_string()
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_nibble(bytes[i + 1]), hex_nibble(bytes[i + 2])) {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Resolves an unauthenticated RTSP `stream_url` (or sets `needs_auth = true`) via ONVIF SOAP
/// `GetCapabilities` -> `GetProfiles` -> `GetStreamUri`.
pub fn resolve_onvif_stream_uri(
    cam: &mut DiscoveredLanCamera,
    bind_addr: Option<Ipv4Addr>,
    timeout: Duration,
) {
    let cap_body = concat!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>",
        "<s:Envelope xmlns:s=\"http://www.w3.org/2003/05/soap-envelope\">",
        "<s:Body><GetCapabilities xmlns=\"http://www.onvif.org/ver10/device/wsdl\">",
        "<Category>Media</Category></GetCapabilities></s:Body></s:Envelope>"
    );
    // The camera may only send us on to its own host: a media address elsewhere is ignored.
    // Each address is parsed once, and the parsed target that passed the check is the one
    // connected to.
    let Ok(device_target) = parse_http_url(&cam.xaddr) else {
        return;
    };
    let device = CameraOrigin::of_target(&device_target);
    let on_device = |t: &CameraUrl| device.as_ref().is_some_and(|d| d.same_host_target(t));
    let media_xaddr = match soap_post(&device_target, "", cap_body, bind_addr, timeout) {
        SoapOutcome::Ok(xml) => parse_onvif_media_xaddr(&xml)
            .and_then(|u| parse_http_url(&u).ok())
            .filter(|t| on_device(t))
            .unwrap_or_else(|| device_target.clone()),
        SoapOutcome::AuthRequired => {
            cam.needs_auth = true;
            return;
        }
        SoapOutcome::Failed => device_target.clone(),
    };

    let prof_body = concat!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>",
        "<s:Envelope xmlns:s=\"http://www.w3.org/2003/05/soap-envelope\">",
        "<s:Body><GetProfiles xmlns=\"http://www.onvif.org/ver10/media/wsdl\"/></s:Body></s:Envelope>"
    );
    let profile_token = match soap_post(&media_xaddr, "", prof_body, bind_addr, timeout) {
        SoapOutcome::Ok(xml) => match parse_onvif_profile_token(&xml) {
            Some(tok) => tok,
            None => return,
        },
        SoapOutcome::AuthRequired => {
            cam.needs_auth = true;
            return;
        }
        SoapOutcome::Failed => return,
    };

    let uri_body = format!(
        concat!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>",
            "<s:Envelope xmlns:s=\"http://www.w3.org/2003/05/soap-envelope\" ",
            "xmlns:trt=\"http://www.onvif.org/ver10/media/wsdl\" ",
            "xmlns:tt=\"http://www.onvif.org/ver10/schema\">",
            "<s:Body><trt:GetStreamUri><trt:StreamSetup>",
            "<tt:Stream>RTP-Unicast</tt:Stream>",
            "<tt:Transport><tt:Protocol>RTSP</tt:Protocol></tt:Transport>",
            "</trt:StreamSetup><trt:ProfileToken>{}</trt:ProfileToken>",
            "</trt:GetStreamUri></s:Body></s:Envelope>"
        ),
        escape_xml_text(&profile_token)
    );
    match soap_post(&media_xaddr, "", &uri_body, bind_addr, timeout) {
        SoapOutcome::Ok(xml) => {
            if let Some(uri) = parse_onvif_stream_uri(&xml).filter(|u| {
                parse_camera_url(u)
                    .is_ok_and(|t| on_device(&t) || is_followable_camera_target(&t, None))
            }) {
                cam.stream_url = Some(strip_url_credentials(&uri));
            }
        }
        SoapOutcome::AuthRequired => cam.needs_auth = true,
        SoapOutcome::Failed => {}
    }
}

enum SoapOutcome {
    Ok(String),
    AuthRequired,
    Failed,
}

fn soap_post(
    parsed: &CameraUrl,
    action: &str,
    body: &str,
    bind_addr: Option<Ipv4Addr>,
    timeout: Duration,
) -> SoapOutcome {
    if parsed.scheme != "http" {
        return SoapOutcome::Failed;
    }
    let Ok(addr) = resolve_socket_addr(&parsed.host, parsed.port, bind_addr.is_some()) else {
        return SoapOutcome::Failed;
    };
    let deadline = Instant::now() + timeout;
    let Ok(mut stream) = actioncam_connect::connect(addr, bind_addr, timeout) else {
        return SoapOutcome::Failed;
    };
    let _ = stream.set_nodelay(true);
    let _ = stream.set_write_timeout(Some(timeout));

    let content_type = if action.is_empty() {
        "application/soap+xml; charset=utf-8".to_string()
    } else {
        format!("application/soap+xml; charset=utf-8; action=\"{action}\"")
    };
    let req = format!(
        "POST {} HTTP/1.1\r\nHost: {}\r\nUser-Agent: lumap/1.0\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        parsed.path_and_query,
        parsed.host_header(),
        body.len()
    );
    if stream.write_all(req.as_bytes()).is_err() {
        return SoapOutcome::Failed;
    }
    let Ok((head, initial)) = read_http_head(&mut stream, deadline) else {
        return SoapOutcome::Failed;
    };
    if matches!(head.status, 401 | 403) {
        return SoapOutcome::AuthRequired;
    }
    let body_bytes = read_http_body(&mut stream, &head, initial, MAX_SOAP_BODY_BYTES, deadline)
        .unwrap_or_default();
    let text = String::from_utf8_lossy(&body_bytes).into_owned();
    if is_onvif_auth_fault(&text) {
        return SoapOutcome::AuthRequired;
    }
    if !(200..300).contains(&head.status) {
        return SoapOutcome::Failed;
    }
    SoapOutcome::Ok(text)
}

/// Parses the ONVIF Media service `XAddr` from a `GetCapabilities` SOAP response.
#[must_use]
pub fn parse_onvif_media_xaddr(xml: &str) -> Option<String> {
    if let Some(media_block) = find_all_elements(xml, "Media").into_iter().next() {
        if let Some(xaddr) = find_first_element_text(&media_block, "XAddr") {
            let trimmed = xaddr.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
    }
    find_first_element_text(xml, "XAddr")
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// Parses the first ONVIF media profile `token` attribute from a `GetProfiles` SOAP response.
#[must_use]
pub fn parse_onvif_profile_token(xml: &str) -> Option<String> {
    find_first_attribute(xml, "Profiles", "token")
        .or_else(|| find_first_attribute(xml, "Profile", "token"))
        .filter(|t| !t.trim().is_empty())
}

/// Parses the RTSP `Uri` from an ONVIF `GetStreamUri` SOAP response.
#[must_use]
pub fn parse_onvif_stream_uri(xml: &str) -> Option<String> {
    let uri = find_first_element_text(xml, "Uri")?;
    let trimmed = uri.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}

/// Returns true if a SOAP XML body contains an ONVIF authorization/authentication fault.
#[must_use]
pub fn is_onvif_auth_fault(xml: &str) -> bool {
    let lower = xml.to_ascii_lowercase();
    lower.contains("notauthorized")
        || lower.contains("unauthorized")
        || (lower.contains("fault") && lower.contains("authentication"))
}

fn find_all_elements(xml: &str, local_name: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut pos = 0usize;
    while pos < xml.len() {
        let Some(open_rel) = xml[pos..].find('<') else {
            break;
        };
        let tag_start = pos + open_rel;
        let Some(tag_end_rel) = xml[tag_start + 1..].find('>') else {
            break;
        };
        let tag_end = tag_start + 1 + tag_end_rel;
        let tag_inner = xml[tag_start + 1..tag_end].trim();
        if tag_inner.starts_with('/') || tag_inner.starts_with('?') || tag_inner.starts_with('!') {
            pos = tag_end + 1;
            continue;
        }
        let self_closing = tag_inner.ends_with('/');
        let raw_name = tag_inner
            .trim_end_matches('/')
            .split_whitespace()
            .next()
            .unwrap_or_default();
        if !tag_matches_local(raw_name, local_name) {
            pos = tag_end + 1;
            continue;
        }
        if self_closing {
            out.push(String::new());
            pos = tag_end + 1;
            continue;
        }
        let content_start = tag_end + 1;
        if let Some((content_end, after_close)) =
            find_matching_close(xml, content_start, local_name)
        {
            out.push(xml[content_start..content_end].to_string());
            pos = after_close;
        } else {
            pos = content_start;
        }
    }
    out
}

fn find_matching_close(xml: &str, start: usize, local_name: &str) -> Option<(usize, usize)> {
    let mut depth = 1usize;
    let mut pos = start;
    while pos < xml.len() {
        let rel = xml[pos..].find('<')?;
        let tag_start = pos + rel;
        let end_rel = xml[tag_start + 1..].find('>')?;
        let tag_end = tag_start + 1 + end_rel;
        let inner = xml[tag_start + 1..tag_end].trim();
        if let Some(closing) = inner.strip_prefix('/') {
            let name = closing.split_whitespace().next().unwrap_or_default();
            if tag_matches_local(name, local_name) {
                depth -= 1;
                if depth == 0 {
                    return Some((tag_start, tag_end + 1));
                }
            }
        } else if !inner.starts_with('?') && !inner.starts_with('!') && !inner.ends_with('/') {
            let name = inner.split_whitespace().next().unwrap_or_default();
            if tag_matches_local(name, local_name) {
                depth += 1;
            }
        }
        pos = tag_end + 1;
    }
    None
}

fn find_first_element_text(xml: &str, local_name: &str) -> Option<String> {
    let inner = find_all_elements(xml, local_name).into_iter().next()?;
    Some(decode_xml_entities(inner.trim()))
}

fn find_first_attribute(xml: &str, element_local_name: &str, attr_name: &str) -> Option<String> {
    let mut pos = 0usize;
    while pos < xml.len() {
        let rel = xml[pos..].find('<')?;
        let tag_start = pos + rel;
        let end_rel = xml[tag_start + 1..].find('>')?;
        let tag_end = tag_start + 1 + end_rel;
        let inner = xml[tag_start + 1..tag_end].trim();
        if !inner.starts_with('/') && !inner.starts_with('?') && !inner.starts_with('!') {
            let clean = inner.trim_end_matches('/');
            let mut parts = clean.splitn(2, char::is_whitespace);
            let name = parts.next().unwrap_or_default();
            let attrs = parts.next().unwrap_or_default();
            if tag_matches_local(name, element_local_name) {
                if let Some(val) = extract_attr_value(attrs, attr_name) {
                    return Some(decode_xml_entities(&val));
                }
            }
        }
        pos = tag_end + 1;
    }
    None
}

fn extract_attr_value(attrs: &str, attr_name: &str) -> Option<String> {
    let mut rest = attrs.trim_start();
    while !rest.is_empty() {
        let eq = rest.find('=')?;
        let key = rest[..eq].trim();
        let after_eq = rest[eq + 1..].trim_start();
        let quote = after_eq.chars().next()?;
        if quote != '"' && quote != '\'' {
            return None;
        }
        let val_start = 1;
        let val_end = after_eq[val_start..].find(quote)?;
        let val = &after_eq[val_start..val_start + val_end];
        if tag_matches_local(key, attr_name) {
            return Some(val.to_string());
        }
        rest = after_eq[val_start + val_end + 1..].trim_start();
    }
    None
}

fn tag_matches_local(raw: &str, expected_local: &str) -> bool {
    let local = raw.rsplit_once(':').map_or(raw, |(_, l)| l);
    local.eq_ignore_ascii_case(expected_local)
}

fn decode_xml_entities(input: &str) -> String {
    input
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
}

fn escape_xml_text(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for c in input.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(c),
        }
    }
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use std::io::Read;
    use std::net::TcpListener;

    #[test]
    fn parses_ws_discovery_probe_match_with_varied_namespaces_and_scopes() {
        let xml = concat!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>",
            "<s:Envelope xmlns:s=\"http://www.w3.org/2003/05/soap-envelope\" xmlns:d=\"http://schemas.xmlsoap.org/ws/2005/04/discovery\">",
            "<s:Body><d:ProbeMatches>",
            "<d:ProbeMatch>",
            "<d:Scopes>onvif://www.onvif.org/type/video_encoder onvif://www.onvif.org/hardware/Tapo_C200 onvif://www.onvif.org/name/Front%20Door</d:Scopes>",
            "<d:XAddrs>http://[fe80::1]/onvif/device_service http://192.168.1.44:2020/onvif/device_service</d:XAddrs>",
            "</d:ProbeMatch>",
            "<wsdd:ProbeMatch xmlns:wsdd=\"http://schemas.xmlsoap.org/ws/2005/04/discovery\">",
            "<wsdd:Scopes>onvif://www.onvif.org/hardware/IPC-HDW</wsdd:Scopes>",
            "<wsdd:XAddrs>http://192.168.1.45/onvif/device_service</wsdd:XAddrs>",
            "</wsdd:ProbeMatch>",
            "</d:ProbeMatches></s:Body></s:Envelope>"
        );
        let found = parse_ws_discovery_probe_matches(xml, None);
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].host, "192.168.1.44");
        assert_eq!(
            found[0].xaddr,
            "http://192.168.1.44:2020/onvif/device_service"
        );
        assert_eq!(found[0].name, "Front Door (Tapo C200)");

        assert_eq!(found[1].host, "192.168.1.45");
        assert_eq!(found[1].name, "IPC-HDW");
    }

    #[test]
    fn parses_onvif_capabilities_profiles_and_stream_uri_and_auth_faults() {
        let cap_xml = concat!(
            "<s:Envelope><s:Body><tds:GetCapabilitiesResponse><tds:Capabilities>",
            "<tt:Device><tt:XAddr>http://192.168.1.44/onvif/device_service</tt:XAddr></tt:Device>",
            "<tt:Media><tt:XAddr>http://192.168.1.44:2020/onvif/media_service</tt:XAddr></tt:Media>",
            "</tds:Capabilities></tds:GetCapabilitiesResponse></s:Body></s:Envelope>"
        );
        assert_eq!(
            parse_onvif_media_xaddr(cap_xml).as_deref(),
            Some("http://192.168.1.44:2020/onvif/media_service")
        );

        let prof_xml = concat!(
            "<s:Envelope><s:Body><trt:GetProfilesResponse>",
            "<trt:Profiles fixed=\"true\" token=\"main_profile_1\"><tt:Name>main</tt:Name></trt:Profiles>",
            "</trt:GetProfilesResponse></s:Body></s:Envelope>"
        );
        assert_eq!(
            parse_onvif_profile_token(prof_xml).as_deref(),
            Some("main_profile_1")
        );

        let uri_xml = concat!(
            "<s:Envelope><s:Body><trt:GetStreamUriResponse><trt:MediaUri>",
            "<tt:Uri>rtsp://192.168.1.44:554/stream1?channel=1&amp;subtype=0</tt:Uri>",
            "</trt:MediaUri></trt:GetStreamUriResponse></s:Body></s:Envelope>"
        );
        assert_eq!(
            parse_onvif_stream_uri(uri_xml).as_deref(),
            Some("rtsp://192.168.1.44:554/stream1?channel=1&subtype=0")
        );

        let fault_xml = "<s:Envelope><s:Body><s:Fault><s:Code><s:Subcode><s:Value>ter:NotAuthorized</s:Value></s:Subcode></s:Code></s:Fault></s:Body></s:Envelope>";
        assert!(is_onvif_auth_fault(fault_xml));
    }

    #[test]
    fn loopback_ws_discovery_and_soap_get_stream_uri_end_to_end() {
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
                        "<s:Envelope><s:Body><tds:GetCapabilitiesResponse><tds:Capabilities><tt:Media><tt:XAddr>http://127.0.0.1:{soap_port}/onvif/media</tt:XAddr></tt:Media></tds:Capabilities></tds:GetCapabilitiesResponse></s:Body></s:Envelope>"
                    )
                } else if req.contains("GetProfiles") {
                    "<s:Envelope><s:Body><trt:GetProfilesResponse><trt:Profiles token=\"prof0\"/></trt:GetProfilesResponse></s:Body></s:Envelope>".to_string()
                } else {
                    "<s:Envelope><s:Body><trt:GetStreamUriResponse><trt:MediaUri><tt:Uri>rtsp://127.0.0.1:554/onvif1</tt:Uri></trt:MediaUri></trt:GetStreamUriResponse></s:Body></s:Envelope>".to_string()
                };
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/soap+xml\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = sock.write_all(resp.as_bytes());
            }
        });

        let responder = UdpSocket::bind("127.0.0.1:0").unwrap();
        let responder_addr = responder.local_addr().unwrap();
        let udp_srv = std::thread::spawn(move || {
            let mut buf = [0u8; 2048];
            let (_, peer) = responder.recv_from(&mut buf).unwrap();
            let reply = format!(
                "<s:Envelope><s:Body><d:ProbeMatches><d:ProbeMatch><d:Scopes>onvif://www.onvif.org/name/LabCam</d:Scopes><d:XAddrs>http://127.0.0.1:{soap_port}/onvif/device_service</d:XAddrs></d:ProbeMatch></d:ProbeMatches></s:Body></s:Envelope>"
            );
            let _ = responder.send_to(reply.as_bytes(), peer);
        });

        let client = UdpSocket::bind("127.0.0.1:0").unwrap();
        let found = discover_with_socket(
            &client,
            responder_addr,
            Some(Ipv4Addr::LOCALHOST),
            Duration::from_millis(350),
            true,
        )
        .unwrap();
        let _ = udp_srv.join();
        let _ = soap_srv.join();

        assert_eq!(found.len(), 1);
        assert_eq!(found[0].name, "LabCam");
        assert_eq!(
            found[0].stream_url.as_deref(),
            Some("rtsp://127.0.0.1:554/onvif1")
        );
        assert!(!found[0].needs_auth);

        // Also verify HTTP 401 marks needs_auth = true.
        let auth_listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let auth_port = auth_listener.local_addr().unwrap().port();
        let auth_srv = std::thread::spawn(move || {
            let (mut sock, _) = auth_listener.accept().unwrap();
            let mut buf = [0u8; 1024];
            let _ = sock.read(&mut buf);
            let _ = sock.write_all(
                b"HTTP/1.1 401 Unauthorized\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            );
        });
        let mut cam = DiscoveredLanCamera {
            name: "SecuredCam".into(),
            host: "127.0.0.1".into(),
            xaddr: format!("http://127.0.0.1:{auth_port}/onvif/device_service"),
            stream_url: None,
            needs_auth: false,
        };
        resolve_onvif_stream_uri(
            &mut cam,
            Some(Ipv4Addr::LOCALHOST),
            Duration::from_millis(400),
        );
        let _ = auth_srv.join();
        assert!(cam.needs_auth);
        assert!(cam.stream_url.is_none());
    }

    #[test]
    fn find_cameras_ignores_replies_naming_addresses_off_this_network() {
        let responder = UdpSocket::bind("127.0.0.1:0").unwrap();
        let responder_addr = responder.local_addr().unwrap();
        let udp_srv = std::thread::spawn(move || {
            let mut buf = [0u8; 2048];
            let (_, peer) = responder.recv_from(&mut buf).unwrap();
            let reply = concat!(
                "<s:Envelope><s:Body><d:ProbeMatches>",
                "<d:ProbeMatch><d:Scopes>onvif://www.onvif.org/name/Public</d:Scopes>",
                "<d:XAddrs>http://203.0.113.9/onvif/device_service</d:XAddrs></d:ProbeMatch>",
                "<d:ProbeMatch><d:Scopes>onvif://www.onvif.org/name/Named</d:Scopes>",
                "<d:XAddrs>http://camera.example/onvif/device_service</d:XAddrs></d:ProbeMatch>",
                "<d:ProbeMatch><d:Scopes>onvif://www.onvif.org/name/Here</d:Scopes>",
                "<d:XAddrs>http://127.0.0.1:9/onvif/device_service</d:XAddrs></d:ProbeMatch>",
                "</d:ProbeMatches></s:Body></s:Envelope>"
            );
            let _ = responder.send_to(reply.as_bytes(), peer);
        });
        let client = UdpSocket::bind("127.0.0.1:0").unwrap();
        // No stream look-up: nothing is ever connected to, whatever the filter says.
        let found = discover_with_socket(
            &client,
            responder_addr,
            Some(Ipv4Addr::LOCALHOST),
            Duration::from_millis(300),
            false,
        )
        .unwrap();
        let _ = udp_srv.join();
        let names: Vec<&str> = found.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["Here"], "{found:?}");
    }

    #[test]
    fn find_cameras_stays_on_the_camera_and_never_sends_a_password() {
        super::super::netcam::set_stream_credentials(
            "127.0.0.1",
            super::super::netcam::CameraCredentials {
                username: "admin".into(),
                password: "hunter2-discovery".into(),
            },
        );
        let soap_listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let soap_port = soap_listener.local_addr().unwrap().port();
        let soap_srv = std::thread::spawn(move || {
            let mut seen = Vec::new();
            for _ in 0..3 {
                let (mut sock, _) = soap_listener.accept().unwrap();
                let _ = sock.set_read_timeout(Some(Duration::from_millis(300)));
                let mut buf = [0u8; 2048];
                let n = sock.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]).into_owned();
                let body = if req.contains("GetCapabilities") {
                    // Points the media service at another host: must not be followed.
                    "<s:Envelope><s:Body><tt:Media><tt:XAddr>http://192.0.2.1/onvif/media</tt:XAddr></tt:Media></s:Body></s:Envelope>".to_string()
                } else if req.contains("GetProfiles") {
                    "<s:Envelope><s:Body><trt:Profiles token=\"p\"/></s:Body></s:Envelope>"
                        .to_string()
                } else {
                    "<s:Envelope><s:Body><tt:Uri>rtsp://127.0.0.1:554/s</tt:Uri></s:Body></s:Envelope>".to_string()
                };
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = sock.write_all(resp.as_bytes());
                seen.push(req);
            }
            seen
        });
        let mut cam = DiscoveredLanCamera {
            name: "LabCam".into(),
            host: "127.0.0.1".into(),
            xaddr: format!("http://127.0.0.1:{soap_port}/onvif/device_service"),
            stream_url: None,
            needs_auth: false,
        };
        resolve_onvif_stream_uri(&mut cam, None, Duration::from_millis(600));
        let seen = soap_srv.join().unwrap();
        super::super::netcam::clear_stream_credentials("127.0.0.1");
        assert_eq!(cam.stream_url.as_deref(), Some("rtsp://127.0.0.1:554/s"));
        assert_eq!(seen.len(), 3);
        for req in &seen {
            assert!(!req.to_ascii_lowercase().contains("authorization"), "{req}");
            assert!(!req.contains("hunter2-discovery"), "{req}");
        }
    }
}
