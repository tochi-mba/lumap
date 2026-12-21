//! Wi-Fi camera adapter advisor, network scanner, and `netsh wlan` join helper.
//!
//! All OS network interface listing and joining stays behind `live_input` using pure safe Rust
//! (`std::process::Command` via `super::background("netsh")`, zero `unsafe`). Pure parsers and
//! adapter selection logic run and test everywhere.

#[path = "actioncam_wifi_profile.rs"]
mod profile;

use std::net::Ipv4Addr;

pub use profile::{
    build_wlan_profile_xml, classify_camera_ssid, escape_xml, friendly_netsh_join_error,
    is_actioncam_ssid, is_camera_like_ssid, validate_adapter_name, validate_ssid, CameraSsidHint,
    WifiAuth, MANUAL_JOIN_FALLBACK,
};

/// Summary of one local Wi-Fi adapter parsed from `netsh wlan show interfaces`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WifiAdapter {
    /// Interface name as Windows reports it (e.g. `"Wi-Fi"` or `"Wi-Fi 2"`).
    pub name: String,
    /// Adapter driver/hardware description.
    pub description: String,
    /// Connection state (`"connected"`, `"disconnected"`, etc.).
    pub state: String,
    /// Currently associated Wi-Fi SSID, if connected.
    pub ssid: Option<String>,
    /// Assigned IPv4 address when known.
    pub ipv4: Option<Ipv4Addr>,
    /// Default gateway IPv4 address reported for this adapter when known.
    pub gateway: Option<Ipv4Addr>,
}

/// Discovered `ActionCam_*` / `Sightline_*` Wi-Fi access point from `netsh wlan show networks`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActionCamNetwork {
    /// Broadcast SSID (for example `"ActionCam_4F1A"`).
    pub ssid: String,
    /// Reported signal percentage (`0..=100`).
    pub signal_percent: u8,
    /// Optional AP BSSID.
    pub bssid: Option<String>,
}

/// Any visible Wi-Fi access point parsed from `netsh wlan show networks mode=bssid`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WifiNetwork {
    /// Broadcast SSID (for example `"ZC_M11_0123456789ab"` or `"ActionCam_4F1A"`).
    pub ssid: String,
    /// Strongest reported signal percentage across visible BSSIDs (`0..=100`).
    pub signal_percent: u8,
    /// BSSID of the strongest visible AP for this SSID, when reported.
    pub bssid: Option<String>,
    /// Detected Wi-Fi authentication mode.
    pub auth: WifiAuth,
    /// Coarse camera category hint inferred from the SSID.
    pub hint: CameraSsidHint,
}

/// Parsed IPv4 address and default gateway for one Windows network interface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AdapterAddress {
    /// Assigned IPv4 address, if the interface has one.
    pub ipv4: Option<Ipv4Addr>,
    /// Default gateway IPv4 address, if reported.
    pub gateway: Option<Ipv4Addr>,
}

/// Advice explaining which Wi-Fi adapter to use and what joining the Wi-Fi camera costs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdapterAdvice {
    /// Selected Wi-Fi adapter name.
    pub adapter_name: String,
    /// True if that adapter currently carries the main camera's network.
    pub carries_main_camera: bool,
    /// True if that adapter currently carries internet access.
    pub carries_internet: bool,
    /// True when joining on this adapter is safe/permitted.
    pub allowed: bool,
    /// Plain-English explanation of what joining does or disconnects.
    pub cost_warning: String,
    /// Clear manual fallback wording.
    pub manual_fallback: String,
}

/// What joining a Wi-Fi camera's network would do, worked out before anything is joined:
/// the adapter to use (none when lumap should not switch any), what joining it cuts off in
/// plain words, and whether a second Wi-Fi adapter is the answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JoinPlan {
    /// The adapter lumap would join on; `None` when it must not switch any.
    pub adapter: Option<String>,
    /// The advice, in plain words.
    pub advice: String,
    /// What joining cuts off, said before the join is offered; `None` when nothing is.
    pub cuts_off: Option<String>,
    /// A second (USB) Wi-Fi adapter would let the camera join without cutting anything.
    pub second_adapter: bool,
    /// The camera's network an adapter is on already, when one is: there is nothing to join.
    pub joined: Option<String>,
}

/// An action camera's network this computer is on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JoinedCamera {
    /// Its network, which is the camera's name.
    pub ssid: String,
    /// The adapter that is on it.
    pub adapter: String,
    /// Why it cannot be added as a camera, when it shares its address with another camera.
    pub refused: Option<String>,
}

/// Any connected Wi-Fi camera hotspot detected on a local adapter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JoinedWifiCamera {
    /// Connected Wi-Fi SSID.
    pub ssid: String,
    /// Adapter name hosting this connection.
    pub adapter: String,
    /// Detected or inferred camera gateway IPv4 address.
    pub gateway: Option<Ipv4Addr>,
    /// Assigned local IPv4 address on that adapter.
    pub ipv4: Option<Ipv4Addr>,
    /// Coarse category hint inferred from the SSID.
    pub hint: CameraSsidHint,
    /// Conflict reason if another connected camera shares the exact same `(gateway, ipv4)`.
    pub refused: Option<String>,
}

/// True when a `netsh wlan show interfaces` state value indicates an active connection.
#[must_use]
pub fn is_connected_state(state: &str) -> bool {
    matches!(
        state.trim().to_ascii_lowercase().as_str(),
        "connected" | "verbunden" | "connecté" | "connecte" | "conectado"
    )
}

/// Parses `netsh wlan show interfaces` output into [`WifiAdapter`] entries.
#[must_use]
pub fn parse_netsh_interfaces(output: &str) -> Vec<WifiAdapter> {
    let mut adapters = Vec::new();
    let mut current: Option<WifiAdapter> = None;

    for raw_line in output.lines() {
        let Some((key, val)) = raw_line.trim().split_once(':') else {
            continue;
        };
        let key = key.trim().to_ascii_lowercase();
        let val = val.trim();
        if matches!(key.as_str(), "name" | "nombre") {
            if let Some(prev) = current.take() {
                adapters.push(prev);
            }
            current = Some(WifiAdapter {
                name: val.to_string(),
                description: String::new(),
                state: String::new(),
                ssid: None,
                ipv4: None,
                gateway: None,
            });
            continue;
        }
        let Some(ref mut cur) = current else {
            continue;
        };
        match key.as_str() {
            "description" | "beschreibung" | "descripción" | "descripcion" => {
                cur.description = val.to_string();
            }
            "state" | "status" | "état" | "etat" | "estado" => {
                cur.state = val.to_ascii_lowercase();
            }
            "ssid" if !val.is_empty() => cur.ssid = Some(val.to_string()),
            _ => {}
        }
    }
    if let Some(last) = current {
        adapters.push(last);
    }
    adapters
}

fn parse_auth_line(val: &str) -> WifiAuth {
    let lower = val.trim().to_ascii_lowercase();
    if lower.contains("enterprise") || lower.contains("802.1x") || lower.contains("eap") {
        WifiAuth::Enterprise
    } else if lower.contains("wpa3") || lower.contains("sae") {
        WifiAuth::Wpa3
    } else if lower.contains("wpa2") || lower.contains("wpa") || lower.contains("psk") {
        WifiAuth::Wpa2
    } else if matches!(lower.as_str(), "open" | "offen" | "ouvert" | "abierta") {
        WifiAuth::Open
    } else {
        WifiAuth::Unknown
    }
}

fn apply_encryption_hint(auth: &mut WifiAuth, val: &str) {
    if *auth != WifiAuth::Unknown {
        return;
    }
    let lower = val.trim().to_ascii_lowercase();
    if matches!(lower.as_str(), "none" | "keine" | "aucune" | "ninguna") {
        *auth = WifiAuth::Open;
    } else if lower.contains("ccmp") || lower.contains("aes") || lower.contains("tkip") {
        *auth = WifiAuth::Wpa2;
    }
}

fn flush_wifi_network(entry: Option<(WifiNetwork, Option<String>)>, out: &mut Vec<WifiNetwork>) {
    let Some((net, _)) = entry else {
        return;
    };
    if net.ssid.trim().is_empty() {
        return;
    }
    if let Some(existing) = out.iter_mut().find(|e| e.ssid == net.ssid) {
        if net.signal_percent > existing.signal_percent {
            existing.signal_percent = net.signal_percent;
            if net.bssid.is_some() {
                existing.bssid = net.bssid;
            }
        } else if existing.bssid.is_none() && net.bssid.is_some() {
            existing.bssid = net.bssid;
        }
        if existing.auth == WifiAuth::Unknown && net.auth != WifiAuth::Unknown {
            existing.auth = net.auth;
        }
        return;
    }
    out.push(net);
}

/// Parses `netsh wlan show networks mode=bssid` output and returns every visible Wi-Fi network,
/// classified by [`CameraSsidHint`] and deduplicated across BSSIDs by strongest signal.
#[must_use]
pub fn parse_all_netsh_networks(output: &str) -> Vec<WifiNetwork> {
    let mut found = Vec::new();
    let mut current: Option<(WifiNetwork, Option<String>)> = None;

    for raw_line in output.lines() {
        let Some((raw_key, raw_val)) = raw_line.trim().split_once(':') else {
            continue;
        };
        let key = raw_key.trim().to_ascii_lowercase();
        let val = raw_val.trim();
        if key.starts_with("ssid ") {
            flush_wifi_network(current.take(), &mut found);
            current = Some((
                WifiNetwork {
                    ssid: val.to_string(),
                    signal_percent: 0,
                    bssid: None,
                    auth: WifiAuth::Unknown,
                    hint: classify_camera_ssid(val),
                },
                None,
            ));
            continue;
        }
        let Some((ref mut cur, ref mut pending_bssid)) = current else {
            continue;
        };
        if key.starts_with("bssid ") {
            *pending_bssid = (!val.is_empty()).then(|| val.to_string());
            if cur.bssid.is_none() {
                cur.bssid.clone_from(pending_bssid);
            }
        } else if matches!(key.as_str(), "signal" | "señal" | "senal") {
            if let Ok(pct) = val.trim_end_matches('%').trim().parse::<u8>() {
                let pct = pct.min(100);
                if pct > cur.signal_percent || (cur.signal_percent == 0 && cur.bssid.is_none()) {
                    cur.signal_percent = pct;
                    if pending_bssid.is_some() {
                        cur.bssid.clone_from(pending_bssid);
                    }
                }
            }
        } else if matches!(
            key.as_str(),
            "authentication"
                | "authentifizierung"
                | "authentification"
                | "autenticación"
                | "autenticacion"
        ) {
            cur.auth = parse_auth_line(val);
        } else if matches!(
            key.as_str(),
            "encryption" | "verschlüsselung" | "verschluesselung" | "chiffrement" | "cifrado"
        ) {
            apply_encryption_hint(&mut cur.auth, val);
        }
    }
    flush_wifi_network(current, &mut found);
    found
}

/// Parses `netsh wlan show networks mode=bssid` output and returns Generalplus / Sightline
/// action-camera SSIDs.
#[must_use]
pub fn parse_netsh_networks(output: &str) -> Vec<ActionCamNetwork> {
    parse_all_netsh_networks(output)
        .into_iter()
        .filter(|n| is_actioncam_ssid(&n.ssid))
        .map(|n| ActionCamNetwork {
            ssid: n.ssid,
            signal_percent: n.signal_percent,
            bssid: n.bssid,
        })
        .collect()
}

/// Picks the safest free Wi-Fi adapter for joining a Wi-Fi camera, warning before taking an
/// internet adapter and refusing if the only adapter carries the Main camera.
pub fn advise_adapter(
    adapters: &[WifiAdapter],
    main_camera_ssid: Option<&str>,
    internet_adapter: Option<&str>,
    claimed_adapters: &[String],
) -> Result<AdapterAdvice, String> {
    let free: Vec<&WifiAdapter> = adapters
        .iter()
        .filter(|a| !claimed_adapters.iter().any(|c| c == &a.name))
        .collect();
    if free.is_empty() {
        return Err(format!(
            "No spare Wi-Fi adapter is available (all adapters are already claimed by other cameras); {MANUAL_JOIN_FALLBACK}."
        ));
    }

    let is_main = |a: &WifiAdapter| {
        main_camera_ssid
            .filter(|s| !s.is_empty())
            .is_some_and(|m| a.ssid.as_deref() == Some(m))
    };
    let is_net = |a: &WifiAdapter| {
        internet_adapter
            .filter(|s| !s.is_empty())
            .is_some_and(|net| a.name == net)
    };

    if let Some(best) = free.iter().find(|a| !is_main(a) && !is_net(a)) {
        return Ok(AdapterAdvice {
            adapter_name: best.name.clone(),
            carries_main_camera: false,
            carries_internet: false,
            allowed: true,
            cost_warning: format!(
                "Adapter {:?} is dedicated and will join the Wi-Fi camera without interrupting the main camera or internet.",
                best.name
            ),
            manual_fallback: MANUAL_JOIN_FALLBACK.to_string(),
        });
    }

    if let Some(net_only) = free.iter().find(|a| !is_main(a)) {
        return Ok(AdapterAdvice {
            adapter_name: net_only.name.clone(),
            carries_main_camera: false,
            carries_internet: true,
            allowed: true,
            cost_warning: format!(
                "Joining the Wi-Fi camera on adapter {:?} will disconnect its current Wi-Fi internet until you switch back (the main camera stays untouched).",
                net_only.name
            ),
            manual_fallback: MANUAL_JOIN_FALLBACK.to_string(),
        });
    }

    let main_adapter = free[0];
    Err(format!(
        "Refused: Wi-Fi adapter {:?} carries the Main camera ({:?}); switching it would drop your live room feed. Plug in a second USB Wi-Fi adapter or {MANUAL_JOIN_FALLBACK}.",
        main_adapter.name,
        main_adapter.ssid.as_deref().unwrap_or("unknown SSID"),
    ))
}

fn already_joined_plan(
    adapters: &[WifiAdapter],
    adapter: &WifiAdapter,
    ssid: &str,
    elsewhere: bool,
) -> JoinPlan {
    let gw_note = camera_gateway_for(adapters, &adapter.name)
        .map_or_else(String::new, |gw| format!(", gateway {gw}"));
    let cost = if elsewhere {
        "Your other Wi-Fi adapter keeps the internet, the phone remote and a phone or Wi-Fi \
         webcam."
    } else {
        "No adapter is on your own network meanwhile: the internet, the phone remote and a \
         phone or Wi-Fi webcam are out of reach until this one goes back to it."
    };
    JoinPlan {
        adapter: None,
        advice: format!(
            "Adapter {:?} is already connected to {ssid}{gw_note}: there is nothing to join. {cost}",
            adapter.name
        ),
        cuts_off: None,
        second_adapter: !elsewhere,
        joined: Some(ssid.to_string()),
    }
}

/// Plans joining a Wi-Fi camera network over `adapters`, respecting `claimed` adapters,
/// an optional `selected_ssid`, and a `camera_like_ssid` classifier.
#[must_use]
pub fn plan_wifi_join<F>(
    adapters: &[WifiAdapter],
    claimed: &[String],
    selected_ssid: Option<&str>,
    camera_like_ssid: F,
) -> JoinPlan
where
    F: Fn(&str) -> bool,
{
    let target = selected_ssid.filter(|s| !s.is_empty());
    let is_target_ssid = |ssid: &str| target.map_or_else(|| camera_like_ssid(ssid), |t| t == ssid);
    let is_non_camera_net = |a: &&WifiAdapter| {
        is_connected_state(&a.state)
            && a.ssid
                .as_deref()
                .is_some_and(|s| !is_target_ssid(s) && !camera_like_ssid(s))
    };

    let on_camera = adapters.iter().find_map(|a| {
        if !is_connected_state(&a.state) {
            return None;
        }
        let ssid = a.ssid.as_deref().filter(|s| is_target_ssid(s))?;
        Some((a, ssid))
    });
    if let Some((adapter, ssid)) = on_camera {
        let elsewhere = adapters
            .iter()
            .any(|a| a.name != adapter.name && is_non_camera_net(&a));
        return already_joined_plan(adapters, adapter, ssid, elsewhere);
    }

    let main = adapters.iter().find(is_non_camera_net);
    let internet = adapters
        .iter()
        .filter(is_non_camera_net)
        .find(|a| main.is_none_or(|m| m.name != a.name));
    let main_ssid = main.and_then(|m| m.ssid.as_deref());
    match advise_adapter(
        adapters,
        main_ssid,
        internet.map(|a| a.name.as_str()),
        claimed,
    ) {
        Ok(advice) => {
            let cuts_off = advice.carries_internet.then(|| {
                let ssid = adapters
                    .iter()
                    .find(|a| a.name == advice.adapter_name)
                    .and_then(|a| a.ssid.clone())
                    .unwrap_or_else(|| "its network".into());
                format!(
                    "Joining on {:?} disconnects it from {ssid:?}: the internet and anything else \
                     reaching this computer over that network stop until you switch back.",
                    advice.adapter_name
                )
            });
            JoinPlan {
                adapter: Some(advice.adapter_name),
                advice: advice.cost_warning,
                cuts_off,
                second_adapter: false,
                joined: None,
            }
        }
        Err(why) => {
            let advice = match main {
                Some(m) if adapters.len() == 1 => format!(
                    "This computer's only Wi-Fi adapter, {:?}, is on {:?}. Joining the Wi-Fi \
                     camera on it would cut off everything on that network: the phone remote, a \
                     phone or Wi-Fi webcam (your main camera, if it is one) and the internet. \
                     Plug in a second USB Wi-Fi adapter, or {MANUAL_JOIN_FALLBACK}.",
                    m.name,
                    m.ssid.as_deref().unwrap_or("its network")
                ),
                _ => why,
            };
            JoinPlan {
                adapter: None,
                advice,
                cuts_off: None,
                second_adapter: true,
                joined: None,
            }
        }
    }
}

/// Plans joining a camera's network over `adapters` (those already given to another camera in
/// `claimed`). Recognizes any known camera-like SSID already connected.
#[must_use]
pub fn plan_join(adapters: &[WifiAdapter], claimed: &[String]) -> JoinPlan {
    plan_wifi_join(adapters, claimed, None, is_camera_like_ssid)
}

fn is_gateway_key(key: &str) -> bool {
    (key.contains("gateway") || key.contains("passerelle") || key.contains("puerta de enlace"))
        && !key.contains("metric")
        && !key.contains("metrik")
        && !key.contains("métrique")
        && !key.contains("métrica")
}

fn first_ipv4_token(val: &str) -> Result<Ipv4Addr, std::net::AddrParseError> {
    val.split_whitespace().next().unwrap_or(val).parse()
}

/// Parses `netsh interface ipv4 show addresses` output into each interface's name, first IPv4
/// address, and default gateway (supporting English, German, French, and Spanish `netsh`).
#[must_use]
pub fn parse_netsh_interface_addresses(output: &str) -> Vec<(String, AdapterAddress)> {
    let mut found = Vec::new();
    let mut name: Option<String> = None;
    let mut current = AdapterAddress::default();
    let mut candidate: Option<Ipv4Addr> = None;

    let flush =
        |n: Option<String>, addr: AdapterAddress, out: &mut Vec<(String, AdapterAddress)>| {
            if let Some(name) = n {
                if addr.ipv4.is_some() || addr.gateway.is_some() {
                    out.push((name, addr));
                }
            }
        };

    for line in output.lines().map(str::trim) {
        if let Some((prefix, rest)) = line.split_once('"') {
            if !prefix.contains(':') {
                flush(name.take(), current, &mut found);
                name = rest.rsplit_once('"').map(|(inner, _)| inner.to_string());
                current = AdapterAddress::default();
                candidate = None;
                continue;
            }
        }
        let Some((raw_key, raw_val)) = line.split_once(':') else {
            candidate = None;
            continue;
        };
        let key = raw_key.trim().to_ascii_lowercase();
        let val = raw_val.trim();
        if let Some(ip) = candidate.take().filter(|_| val.contains('/')) {
            if current.ipv4.is_none() {
                current.ipv4 = Some(ip);
            }
        }
        if is_gateway_key(&key) {
            if let Ok(gw) = first_ipv4_token(val) {
                if !gw.is_unspecified() && current.gateway.is_none() {
                    current.gateway = Some(gw);
                }
            }
            continue;
        }
        if let Ok(addr) = first_ipv4_token(val) {
            if !addr.is_unspecified() {
                candidate = Some(addr);
            }
        }
    }
    flush(name, current, &mut found);
    found
}

/// Parses `netsh interface ipv4 show addresses` output into each adapter's name and its first
/// IPv4 address.
#[must_use]
pub fn parse_netsh_addresses(output: &str) -> Vec<(String, Ipv4Addr)> {
    parse_netsh_interface_addresses(output)
        .into_iter()
        .filter_map(|(name, addr)| addr.ipv4.map(|ip| (name, ip)))
        .collect()
}

/// Infers the camera AP gateway (`.1` in the adapter's `/24` subnet) from a local IPv4 address
/// when Windows omits the default gateway line on an isolated camera hotspot.
#[must_use]
pub fn infer_gateway_from_ipv4(ip: Ipv4Addr) -> Option<Ipv4Addr> {
    let [a, b, c, d] = ip.octets();
    if ip.is_unspecified() || ip.is_loopback() || (a == 169 && b == 254) || d == 1 {
        return None;
    }
    Some(Ipv4Addr::new(a, b, c, 1))
}

/// Returns the camera gateway IPv4 for `adapter_name`: its reported default gateway, or the
/// `.1` subnet gateway derived from `adapter.ipv4` when Windows omits the gateway line.
#[must_use]
pub fn camera_gateway_for(adapters: &[WifiAdapter], adapter_name: &str) -> Option<Ipv4Addr> {
    let adapter = adapters.iter().find(|a| a.name == adapter_name)?;
    adapter
        .gateway
        .filter(|gw| !gw.is_unspecified())
        .or_else(|| adapter.ipv4.and_then(infer_gateway_from_ipv4))
}

/// Picks the local IPv4 address for `name`, refusing only when another adapter has the exact same
/// `(effective_gateway, ipv4)` pair.
pub fn pick_interface_address(
    name: &str,
    all: &[(String, AdapterAddress)],
) -> Result<Option<Ipv4Addr>, String> {
    let Some((_, entry)) = all.iter().find(|(n, _)| n == name) else {
        return Ok(None);
    };
    let Some(address) = entry.ipv4 else {
        return Ok(None);
    };
    let own_gw = entry
        .gateway
        .filter(|gw| !gw.is_unspecified())
        .or_else(|| infer_gateway_from_ipv4(address));

    let conflict = all.iter().find(|(other, other_addr)| {
        if other == name || other_addr.ipv4 != Some(address) {
            return false;
        }
        let other_gw = other_addr
            .gateway
            .filter(|gw| !gw.is_unspecified())
            .or_else(|| infer_gateway_from_ipv4(address));
        other_gw == own_gw
    });
    match conflict {
        Some((other, _)) => Err(same_address(name, other, address)),
        None => Ok(Some(address)),
    }
}

/// The address connections to a camera on the adapter called `name` leave from, out of every
/// adapter's.
pub fn pick_address(name: &str, all: &[(String, Ipv4Addr)]) -> Result<Option<Ipv4Addr>, String> {
    let entries: Vec<(String, AdapterAddress)> = all
        .iter()
        .map(|(n, ip)| {
            (
                n.clone(),
                AdapterAddress {
                    ipv4: Some(*ip),
                    gateway: None,
                },
            )
        })
        .collect();
    pick_interface_address(name, &entries)
}

/// What to say of two adapters that share the exact same `(gateway, ipv4)` route.
fn same_address(one: &str, other: &str, address: Ipv4Addr) -> String {
    format!(
        "The Wi-Fi adapters {one:?} and {other:?} both have the address {address} on the same \
         camera subnet, so lumap cannot tell their cameras apart. Disconnect one of them in \
         Windows and connect it again, or give it an address of its own there."
    )
}

fn list_interface_addresses() -> Result<Vec<(String, AdapterAddress)>, String> {
    #[cfg(target_os = "windows")]
    {
        // Stopped after a few seconds: a netsh that hangs never holds up a camera's re-test.
        let mut command = super::background("netsh");
        command
            .args(["interface", "ipv4", "show", "addresses"])
            .stdin(std::process::Stdio::null());
        let out = crate::audio::run_limited(
            &mut command,
            crate::video::PROBE_TIMEOUT,
            std::path::Path::new(""),
            std::path::Path::new("netsh"),
        )
        .map_err(|e| format!("running netsh interface ipv4 show addresses: {e}"))?;
        Ok(parse_netsh_interface_addresses(&String::from_utf8_lossy(
            &out.stdout,
        )))
    }
    #[cfg(not(target_os = "windows"))]
    {
        Err("Looking up a Wi-Fi adapter's address is Windows-only".into())
    }
}

/// The address of the adapter called `name` now ([`pick_interface_address`]). `None` when this
/// computer has no such adapter, the adapter is on no network, or the system does not say.
pub fn address_of(name: &str) -> Result<Option<Ipv4Addr>, String> {
    match list_interface_addresses() {
        Ok(all) => pick_interface_address(name, &all),
        Err(why) => {
            log::debug!("a Wi-Fi adapter's address is not known: {why}");
            Ok(None)
        }
    }
}

/// Every connected Wi-Fi camera matching `camera_like_ssid` across `adapters`, with detected
/// gateway and `(gateway, ipv4)` conflict checking.
#[must_use]
pub fn joined_wifi_cameras<F>(
    adapters: &[WifiAdapter],
    camera_like_ssid: F,
) -> Vec<JoinedWifiCamera>
where
    F: Fn(&str) -> bool,
{
    let on: Vec<(&WifiAdapter, &str, Option<Ipv4Addr>)> = adapters
        .iter()
        .filter(|a| is_connected_state(&a.state))
        .filter_map(|a| {
            let ssid = a.ssid.as_deref().filter(|s| camera_like_ssid(s))?;
            Some((a, ssid, camera_gateway_for(adapters, &a.name)))
        })
        .collect();

    on.iter()
        .map(|(a, ssid, gw)| JoinedWifiCamera {
            ssid: (*ssid).to_string(),
            adapter: a.name.clone(),
            gateway: *gw,
            ipv4: a.ipv4,
            hint: classify_camera_ssid(ssid),
            refused: a.ipv4.and_then(|address| {
                on.iter()
                    .find(|(b, _, b_gw)| b.name != a.name && b.ipv4 == Some(address) && b_gw == gw)
                    .map(|(b, _, _)| same_address(&a.name, &b.name, address))
            }),
        })
        .collect()
}

/// Every Generalplus / Sightline action camera's network an adapter is on.
#[must_use]
pub fn joined_cameras(adapters: &[WifiAdapter]) -> Vec<JoinedCamera> {
    joined_wifi_cameras(adapters, is_actioncam_ssid)
        .into_iter()
        .map(|cam| JoinedCamera {
            ssid: cam.ssid,
            adapter: cam.adapter,
            refused: cam.refused,
        })
        .collect()
}

/// Lists local Wi-Fi adapters via `netsh wlan show interfaces` on Windows, populating each
/// adapter's IPv4 address and default gateway.
pub fn list_adapters() -> Result<Vec<WifiAdapter>, String> {
    #[cfg(target_os = "windows")]
    {
        let out = super::background("netsh")
            .args(["wlan", "show", "interfaces"])
            .output()
            .map_err(|e| {
                format!("running netsh wlan show interfaces: {e}; {MANUAL_JOIN_FALLBACK}")
            })?;
        if !out.status.success() {
            return Err(format!("netsh failed; {MANUAL_JOIN_FALLBACK}"));
        }
        let mut adapters = parse_netsh_interfaces(&String::from_utf8_lossy(&out.stdout));
        let addresses = list_interface_addresses().unwrap_or_default();
        for adapter in &mut adapters {
            if let Some((_, addr)) = addresses.iter().find(|(name, _)| *name == adapter.name) {
                adapter.ipv4 = addr.ipv4;
                adapter.gateway = addr.gateway;
            }
        }
        Ok(adapters)
    }
    #[cfg(not(target_os = "windows"))]
    {
        Err(format!(
            "Automatic netsh Wi-Fi listing is Windows-only; {MANUAL_JOIN_FALLBACK}"
        ))
    }
}

/// Lists all visible Wi-Fi networks via `netsh wlan show networks mode=bssid`.
pub fn list_all_networks() -> Result<Vec<WifiNetwork>, String> {
    #[cfg(target_os = "windows")]
    {
        let out = super::background("netsh")
            .args(["wlan", "show", "networks", "mode=bssid"])
            .output()
            .map_err(|e| {
                format!("running netsh wlan show networks: {e}; {MANUAL_JOIN_FALLBACK}")
            })?;
        if !out.status.success() {
            return Err(format!("netsh failed; {MANUAL_JOIN_FALLBACK}"));
        }
        Ok(parse_all_netsh_networks(&String::from_utf8_lossy(
            &out.stdout,
        )))
    }
    #[cfg(not(target_os = "windows"))]
    {
        Err(format!(
            "Automatic netsh Wi-Fi scanning is Windows-only; {MANUAL_JOIN_FALLBACK}"
        ))
    }
}

/// Lists visible `ActionCam_*` / `Sightline_*` networks via `netsh wlan show networks mode=bssid`.
pub fn list_actioncam_networks() -> Result<Vec<ActionCamNetwork>, String> {
    Ok(list_all_networks()?
        .into_iter()
        .filter(|n| is_actioncam_ssid(&n.ssid))
        .map(|n| ActionCamNetwork {
            ssid: n.ssid,
            signal_percent: n.signal_percent,
            bssid: n.bssid,
        })
        .collect())
}

#[cfg(target_os = "windows")]
fn combined_output(out: &std::process::Output) -> String {
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    if stderr.trim().is_empty() {
        stdout.into_owned()
    } else if stdout.trim().is_empty() {
        stderr.into_owned()
    } else {
        format!("{stdout}\n{stderr}")
    }
}

#[cfg(target_os = "windows")]
fn add_temp_profile_and_connect(
    adapter_name: &str,
    ssid: &str,
    password: Option<&str>,
) -> Result<String, String> {
    let xml = build_wlan_profile_xml(ssid, password)?;
    let temp = profile::TempProfileFile::create(&xml)?;
    let filename_arg = format!("filename={}", temp.path().to_string_lossy());
    let interface_arg = format!("interface={adapter_name}");

    let add_out = super::background("netsh")
        .args([
            "wlan",
            "add",
            "profile",
            &filename_arg,
            &interface_arg,
            "user=current",
        ])
        .output()
        .map_err(|e| format!("netsh wlan add profile failed: {e}; {MANUAL_JOIN_FALLBACK}"))?;
    if !add_out.status.success() {
        return Err(friendly_netsh_join_error(
            adapter_name,
            ssid,
            &combined_output(&add_out),
        ));
    }

    let name_arg = format!("name={ssid}");
    let conn_out = super::background("netsh")
        .args(["wlan", "connect", &name_arg, &interface_arg])
        .output()
        .map_err(|e| format!("netsh wlan connect failed: {e}; {MANUAL_JOIN_FALLBACK}"))?;
    if !conn_out.status.success() {
        return Err(friendly_netsh_join_error(
            adapter_name,
            ssid,
            &combined_output(&conn_out),
        ));
    }
    Ok(format!("Connected {adapter_name:?} to {ssid:?}"))
}

/// Joins any user-chosen `ssid` on `adapter_name`, optionally installing a temporary Windows WLAN
/// profile for `password` (WPA2-PSK/AES) and deleting that temp file immediately via a `Drop`
/// guard. Never logs or embeds `password` in errors.
pub fn join_network_with_password(
    adapter_name: &str,
    ssid: &str,
    password: Option<&str>,
) -> Result<String, String> {
    validate_adapter_name(adapter_name)?;
    validate_ssid(ssid)?;
    let pass = password.filter(|p| !p.is_empty());
    if let Some(p) = pass {
        if p.chars().any(char::is_control) {
            return Err("Wi-Fi password contains invalid control characters.".into());
        }
    }

    #[cfg(target_os = "windows")]
    {
        if let Some(p) = pass {
            return add_temp_profile_and_connect(adapter_name, ssid, Some(p));
        }
        let interface_arg = format!("interface={adapter_name}");
        let name_arg = format!("name={ssid}");
        let out = super::background("netsh")
            .args(["wlan", "connect", &name_arg, &interface_arg])
            .output()
            .map_err(|e| format!("netsh wlan connect failed: {e}; {MANUAL_JOIN_FALLBACK}"))?;
        if out.status.success() {
            return Ok(format!("Connected {adapter_name:?} to {ssid:?}"));
        }
        let raw = combined_output(&out);
        if profile::is_missing_profile_error(&raw) {
            let is_open = list_all_networks()
                .ok()
                .and_then(|nets| nets.into_iter().find(|n| n.ssid == ssid))
                .is_some_and(|n| n.auth == WifiAuth::Open);
            if is_open {
                return add_temp_profile_and_connect(adapter_name, ssid, None);
            }
        }
        Err(friendly_netsh_join_error(adapter_name, ssid, &raw))
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (adapter_name, ssid, pass);
        Err(format!(
            "Automatic netsh Wi-Fi joining is Windows-only; {MANUAL_JOIN_FALLBACK}"
        ))
    }
}

/// Joins `ssid` on `adapter_name` using `netsh wlan connect` (without adding a new password).
pub fn join_network(adapter_name: &str, ssid: &str) -> Result<String, String> {
    join_network_with_password(adapter_name, ssid, None)
}

#[cfg(test)]
#[path = "actioncam_wifi_tests.rs"]
mod tests;
