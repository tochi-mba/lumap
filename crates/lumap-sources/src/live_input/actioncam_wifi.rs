//! Action camera Wi-Fi adapter advisor and `netsh wlan` join helper (`multicam-actioncam-wifi`).
//!
//! All OS network interface listing and joining stays behind `live_input` using pure safe Rust
//! (`std::process::Command` via `super::background("netsh")`, zero `unsafe`). Pure parsers and
//! adapter selection logic run and test everywhere.

use std::net::Ipv4Addr;

/// Manual fallback instruction shown when automatic Wi-Fi switching is declined or unavailable.
pub const MANUAL_JOIN_FALLBACK: &str =
    "join it in Windows yourself (connect a free Wi-Fi adapter to the ActionCam_* network)";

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

/// Advice explaining which Wi-Fi adapter to use and what joining the action camera costs.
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
    /// Explicit Sightline-style warning explaining what joining disconnects.
    pub cost_warning: String,
    /// Clear manual fallback wording.
    pub manual_fallback: String,
}

/// True when an SSID belongs to a Generalplus / Sightline action camera.
#[must_use]
pub fn is_actioncam_ssid(ssid: &str) -> bool {
    let lower = ssid.trim().to_ascii_lowercase();
    lower.starts_with("actioncam_") || lower.starts_with("sightline_")
}

/// Parses `netsh wlan show interfaces` output into [`WifiAdapter`] entries.
#[must_use]
pub fn parse_netsh_interfaces(output: &str) -> Vec<WifiAdapter> {
    let mut adapters = Vec::new();
    let mut current: Option<WifiAdapter> = None;

    for raw_line in output.lines() {
        let line = raw_line.trim();
        let Some((key, val)) = line.split_once(':') else {
            continue;
        };
        let key = key.trim().to_ascii_lowercase();
        let val = val.trim();
        if key == "name" {
            if let Some(prev) = current.take() {
                adapters.push(prev);
            }
            current = Some(WifiAdapter {
                name: val.to_string(),
                description: String::new(),
                state: String::new(),
                ssid: None,
                ipv4: None,
            });
            continue;
        }
        let Some(ref mut cur) = current else {
            continue;
        };
        match key.as_str() {
            "description" => cur.description = val.to_string(),
            "state" => cur.state = val.to_ascii_lowercase(),
            "ssid" if !val.is_empty() => cur.ssid = Some(val.to_string()),
            _ => {}
        }
    }
    if let Some(last) = current {
        adapters.push(last);
    }
    adapters
}

/// Parses `netsh wlan show networks mode=bssid` output and returns action-camera SSIDs.
#[must_use]
pub fn parse_netsh_networks(output: &str) -> Vec<ActionCamNetwork> {
    let mut found = Vec::new();
    let mut current: Option<ActionCamNetwork> = None;

    let flush = |entry: Option<ActionCamNetwork>, out: &mut Vec<ActionCamNetwork>| {
        if let Some(net) = entry {
            if is_actioncam_ssid(&net.ssid) {
                out.push(net);
            }
        }
    };

    for raw_line in output.lines() {
        let line = raw_line.trim();
        let Some((key, val)) = line.split_once(':') else {
            continue;
        };
        let key = key.trim().to_ascii_lowercase();
        let val = val.trim();
        if key.starts_with("ssid ") {
            flush(current.take(), &mut found);
            current = Some(ActionCamNetwork {
                ssid: val.to_string(),
                signal_percent: 0,
                bssid: None,
            });
            continue;
        }
        let Some(ref mut cur) = current else {
            continue;
        };
        if key.starts_with("bssid ") && cur.bssid.is_none() {
            cur.bssid = Some(val.to_string());
        } else if key == "signal" {
            if let Ok(pct) = val.trim_end_matches('%').trim().parse::<u8>() {
                cur.signal_percent = cur.signal_percent.max(pct);
            }
        }
    }
    flush(current, &mut found);
    found
}

/// Picks the safest free Wi-Fi adapter for joining an action camera (`192.168.100.1`), warning
/// before taking an internet adapter and refusing if the only adapter carries the Main camera.
///
/// Two action cameras always need two distinct adapters because both hardcode `192.168.100.1`.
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
            "No spare Wi-Fi adapter is available (all adapters already hold another action camera on 192.168.100.1); {MANUAL_JOIN_FALLBACK}."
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

    // Prefer an idle/dedicated adapter that carries neither the main camera nor internet.
    if let Some(best) = free.iter().find(|a| !is_main(a) && !is_net(a)) {
        return Ok(AdapterAdvice {
            adapter_name: best.name.clone(),
            carries_main_camera: false,
            carries_internet: false,
            allowed: true,
            cost_warning: format!(
                "Adapter {:?} is dedicated and will join the action camera without interrupting the main camera or internet.",
                best.name
            ),
            manual_fallback: MANUAL_JOIN_FALLBACK.to_string(),
        });
    }

    // Second best: a non-main adapter that currently carries internet (warn clearly first).
    if let Some(net_only) = free.iter().find(|a| !is_main(a)) {
        return Ok(AdapterAdvice {
            adapter_name: net_only.name.clone(),
            carries_main_camera: false,
            carries_internet: true,
            allowed: true,
            cost_warning: format!(
                "Joining the action camera on adapter {:?} will disconnect its current Wi-Fi internet until you switch back (the main camera stays untouched).",
                net_only.name
            ),
            manual_fallback: MANUAL_JOIN_FALLBACK.to_string(),
        });
    }

    // Refuse taking the only adapter carrying the main camera.
    let main_adapter = free[0];
    Err(format!(
        "Refused: Wi-Fi adapter {:?} carries the Main camera ({:?}); switching it would drop your live room feed. Plug in a second USB Wi-Fi adapter or {MANUAL_JOIN_FALLBACK}.",
        main_adapter.name,
        main_adapter.ssid.as_deref().unwrap_or("unknown SSID"),
    ))
}

/// What joining an action camera's network would do, worked out before anything is joined:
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
    /// A second (USB) Wi-Fi adapter would let the action camera join without cutting anything.
    pub second_adapter: bool,
    /// The action camera's network an adapter is on already, when one is: there is nothing to
    /// join, and no join is offered.
    pub joined: Option<String>,
}

/// Plans joining an action camera's network over `adapters` (those already given to another
/// action camera in `claimed`). lumap cannot tell which network a phone webcam or the phone
/// remote uses, so it takes the network the computer is on to carry them: with one adapter,
/// joining would cut them off, and no join is offered; a second adapter on another network is
/// offered with what it cuts off said first; a free adapter cuts off nothing. An adapter that
/// is on an action camera's network already (joined in Windows, or by lumap earlier) has
/// nothing left to join, and the plan says so instead of offering to join it again.
#[must_use]
pub fn plan_join(adapters: &[WifiAdapter], claimed: &[String]) -> JoinPlan {
    let on_network = |a: &&WifiAdapter| {
        a.state.starts_with("connected") && a.ssid.as_deref().is_some_and(|s| !is_actioncam_ssid(s))
    };
    let on_camera = adapters.iter().find_map(|a| {
        let ssid = a.ssid.as_deref().filter(|s| is_actioncam_ssid(s))?;
        a.state.starts_with("connected").then_some((a, ssid))
    });
    if let Some((adapter, ssid)) = on_camera {
        let elsewhere = adapters.iter().any(|a| on_network(&a));
        let cost = if elsewhere {
            "Your other Wi-Fi adapter keeps the internet, the phone remote and a phone or Wi-Fi \
             webcam."
        } else {
            "No adapter is on your own network meanwhile: the internet, the phone remote and a \
             phone or Wi-Fi webcam are out of reach until this one goes back to it."
        };
        return JoinPlan {
            adapter: None,
            advice: format!(
                "Adapter {:?} is on {ssid} already: there is nothing to join. {cost}",
                adapter.name
            ),
            cuts_off: None,
            second_adapter: !elsewhere,
            joined: Some(ssid.to_string()),
        };
    }
    let main = adapters.iter().find(on_network);
    let internet = adapters
        .iter()
        .filter(on_network)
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
                    "This computer's only Wi-Fi adapter, {:?}, is on {:?}. Joining the action \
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

/// Parses `netsh interface ipv4 show addresses` output into each adapter's name and its first
/// address. The words are in the computer's own language, so only the shape is read: a heading
/// with the name in quotes, and an address with its subnet (`.../24`) on the next line, which
/// is what tells it from a gateway or a name server.
#[must_use]
pub fn parse_netsh_addresses(output: &str) -> Vec<(String, Ipv4Addr)> {
    let mut found: Vec<(String, Ipv4Addr)> = Vec::new();
    let mut name: Option<String> = None;
    let mut candidate = None;
    for line in output.lines().map(str::trim) {
        if let Some((_, rest)) = line.split_once('"') {
            name = rest.rsplit_once('"').map(|(inner, _)| inner.to_string());
            candidate = None;
            continue;
        }
        let Some((_, value)) = line.split_once(':') else {
            candidate = None;
            continue;
        };
        if let Some(address) = candidate.take().filter(|_| value.contains('/')) {
            if let Some(name) = name.take() {
                found.push((name, address));
            }
        }
        candidate = value.trim().parse().ok();
    }
    found
}

/// The address connections to a camera on the adapter called `name` leave from, out of every
/// adapter's. Action cameras all hand out addresses on the same network, so two adapters can be
/// given the same one; nothing then says which camera a connection reaches, and that is said
/// instead of showing the wrong camera.
pub fn pick_address(name: &str, all: &[(String, Ipv4Addr)]) -> Result<Option<Ipv4Addr>, String> {
    let Some(address) = all.iter().find(|(n, _)| n == name).map(|(_, a)| *a) else {
        return Ok(None);
    };
    match all.iter().find(|(n, a)| n != name && *a == address) {
        Some((other, _)) => Err(same_address(name, other, address)),
        None => Ok(Some(address)),
    }
}

/// What to say of two adapters that have one address between them.
fn same_address(one: &str, other: &str, address: Ipv4Addr) -> String {
    format!(
        "The Wi-Fi adapters {one:?} and {other:?} both have the address {address}, so lumap \
         cannot tell their cameras apart. Disconnect one of them in Windows and connect it \
         again, or give it an address of its own there."
    )
}

/// Every network adapter's name and address. Runs a system tool, so it is for a thread.
fn list_addresses() -> Result<Vec<(String, Ipv4Addr)>, String> {
    #[cfg(target_os = "windows")]
    {
        let out = super::background("netsh")
            .args(["interface", "ipv4", "show", "addresses"])
            .output()
            .map_err(|e| format!("running netsh interface ipv4 show addresses: {e}"))?;
        Ok(parse_netsh_addresses(&String::from_utf8_lossy(&out.stdout)))
    }
    #[cfg(not(target_os = "windows"))]
    {
        Err("Looking up a Wi-Fi adapter's address is Windows-only".into())
    }
}

/// The address of the adapter called `name` now ([`pick_address`]). `None` when this computer
/// has no such adapter, the adapter is on no network or the system does not say: the route to
/// the camera then picks the adapter. Runs a system tool, so it is for a thread.
pub fn address_of(name: &str) -> Result<Option<Ipv4Addr>, String> {
    match list_addresses() {
        Ok(all) => pick_address(name, &all),
        Err(why) => {
            log::debug!("a Wi-Fi adapter's address is not known: {why}");
            Ok(None)
        }
    }
}

/// An action camera's network this computer is on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JoinedCamera {
    /// Its network, which is the camera's name.
    pub ssid: String,
    /// The adapter that is on it.
    pub adapter: String,
    /// Why it cannot be added as a camera, when it cannot: its adapter shares its address with
    /// another action camera's.
    pub refused: Option<String>,
}

/// Every action camera's network an adapter is on.
#[must_use]
pub fn joined_cameras(adapters: &[WifiAdapter]) -> Vec<JoinedCamera> {
    let on: Vec<(&WifiAdapter, &str)> = adapters
        .iter()
        .filter(|a| a.state.starts_with("connected"))
        .filter_map(|a| Some((a, a.ssid.as_deref().filter(|s| is_actioncam_ssid(s))?)))
        .collect();
    on.iter()
        .map(|(a, ssid)| JoinedCamera {
            ssid: (*ssid).to_string(),
            adapter: a.name.clone(),
            refused: a.ipv4.and_then(|address| {
                on.iter()
                    .find(|(b, _)| b.name != a.name && b.ipv4 == Some(address))
                    .map(|(b, _)| same_address(&a.name, &b.name, address))
            }),
        })
        .collect()
}

/// Lists local Wi-Fi adapters via `netsh wlan show interfaces` on Windows, each with its address.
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
        let addresses = list_addresses().unwrap_or_default();
        for adapter in &mut adapters {
            let own = addresses.iter().find(|(name, _)| *name == adapter.name);
            adapter.ipv4 = own.map(|(_, address)| *address);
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

/// Lists visible `ActionCam_*` / `Sightline_*` networks via `netsh wlan show networks mode=bssid`.
pub fn list_actioncam_networks() -> Result<Vec<ActionCamNetwork>, String> {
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
        Ok(parse_netsh_networks(&String::from_utf8_lossy(&out.stdout)))
    }
    #[cfg(not(target_os = "windows"))]
    {
        Err(format!(
            "Automatic netsh Wi-Fi scanning is Windows-only; {MANUAL_JOIN_FALLBACK}"
        ))
    }
}

/// Joins `ssid` on `adapter_name` using `netsh wlan connect` (never touching other adapters).
pub fn join_network(adapter_name: &str, ssid: &str) -> Result<String, String> {
    if !is_actioncam_ssid(ssid) {
        return Err(format!(
            "Refusing to join {ssid:?}: expected an ActionCam_* or Sightline_* network; {MANUAL_JOIN_FALLBACK}"
        ));
    }
    #[cfg(target_os = "windows")]
    {
        let interface_arg = format!("interface={adapter_name}");
        let name_arg = format!("name={ssid}");
        let out = super::background("netsh")
            .args(["wlan", "connect", &name_arg, &interface_arg])
            .output()
            .map_err(|e| format!("netsh wlan connect failed: {e}; {MANUAL_JOIN_FALLBACK}"))?;
        if !out.status.success() {
            let stderr = String::from_utf8_lossy(&out.stderr);
            return Err(format!(
                "Could not join {ssid:?} on {adapter_name:?} ({}); {MANUAL_JOIN_FALLBACK}",
                stderr.trim()
            ));
        }
        Ok(format!("Connected {adapter_name:?} to {ssid:?}"))
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = adapter_name;
        Err(format!(
            "Automatic netsh Wi-Fi joining is Windows-only; {MANUAL_JOIN_FALLBACK}"
        ))
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    const SAMPLE_INTERFACES: &str = "\
There are 2 interfaces on the system:

    Name                   : Wi-Fi
    Description            : Intel(R) Wi-Fi 6 AX200
    State                  : connected
    SSID                   : StudioPhoneAP

    Name                   : Wi-Fi 2
    Description            : TP-Link USB Wi-Fi Adapter
    State                  : disconnected
";

    const SAMPLE_NETWORKS: &str = "\
Interface name : Wi-Fi 2
There are 3 networks currently visible.

SSID 1 : HomeWifi
    Signal             : 90%

SSID 2 : ActionCam_7B12
    BSSID 1            : aa:bb:cc:dd:ee:01
         Signal        : 88%

SSID 3 : Sightline_02
    BSSID 1            : aa:bb:cc:dd:ee:02
         Signal        : 64%
";

    #[test]
    fn parses_netsh_interfaces_and_actioncam_networks() {
        let ifaces = parse_netsh_interfaces(SAMPLE_INTERFACES);
        assert_eq!(ifaces.len(), 2);
        assert_eq!(ifaces[0].name, "Wi-Fi");
        assert_eq!(ifaces[0].ssid.as_deref(), Some("StudioPhoneAP"));
        assert_eq!(ifaces[1].name, "Wi-Fi 2");
        assert_eq!(ifaces[1].state, "disconnected");

        let nets = parse_netsh_networks(SAMPLE_NETWORKS);
        assert_eq!(nets.len(), 2);
        assert_eq!(nets[0].ssid, "ActionCam_7B12");
        assert_eq!(nets[0].signal_percent, 88);
        assert_eq!(nets[1].ssid, "Sightline_02");
        assert_eq!(nets[1].signal_percent, 64);
    }

    #[test]
    fn advisor_picks_spare_adapter_and_refuses_main_camera_adapter() {
        let ifaces = parse_netsh_interfaces(SAMPLE_INTERFACES);
        let advice = advise_adapter(&ifaces, Some("StudioPhoneAP"), Some("Wi-Fi"), &[]).unwrap();
        assert_eq!(advice.adapter_name, "Wi-Fi 2");
        assert!(!advice.carries_main_camera);
        assert!(!advice.carries_internet);
        assert!(advice.allowed);

        // When only Wi-Fi (carrying Main) exists, refuse clearly with manual fallback.
        let main_only = vec![ifaces[0].clone()];
        let err =
            advise_adapter(&main_only, Some("StudioPhoneAP"), Some("Wi-Fi"), &[]).unwrap_err();
        assert!(err.contains("Main camera"));
        assert!(err.contains("join it in Windows yourself"));
    }

    #[test]
    fn a_join_says_what_it_cuts_off_and_never_takes_the_only_adapter() {
        // The user's rig: one adapter, on the network the phone webcam and the remote use.
        let one = parse_netsh_interfaces(
            "    Name                   : Wi-Fi\n    State                  : connected\n    SSID                   : HomeNet\n",
        );
        let plan = plan_join(&one, &[]);
        assert_eq!(plan.adapter, None, "no join is offered on the only adapter");
        assert!(plan.second_adapter);
        assert!(plan.advice.contains("phone remote"), "{}", plan.advice);
        assert!(plan.advice.contains("\"HomeNet\""), "{}", plan.advice);
        assert!(plan.advice.contains("second USB Wi-Fi adapter"));
        // A spare adapter cuts off nothing.
        let two = parse_netsh_interfaces(SAMPLE_INTERFACES);
        let plan = plan_join(&two, &[]);
        assert_eq!(plan.adapter.as_deref(), Some("Wi-Fi 2"));
        assert_eq!(plan.cuts_off, None);
        assert!(!plan.second_adapter);
        // Two adapters on two networks: the second is offered, with what it cuts off first.
        let mut busy = two.clone();
        busy[1].state = "connected".into();
        busy[1].ssid = Some("Office".into());
        let plan = plan_join(&busy, &[]);
        assert_eq!(plan.adapter.as_deref(), Some("Wi-Fi 2"));
        let cut = plan.cuts_off.unwrap();
        assert!(
            cut.contains("\"Office\"") && cut.contains("internet"),
            "{cut}"
        );
        // The spare already holds another action camera: none left to give.
        let plan = plan_join(&two, &["Wi-Fi 2".into()]);
        assert_eq!(plan.adapter, None);
        assert!(plan.second_adapter);
        // No adapter at all says so.
        let plan = plan_join(&[], &[]);
        assert_eq!(plan.adapter, None);
        assert!(
            plan.advice.contains("No spare Wi-Fi adapter"),
            "{}",
            plan.advice
        );
        for p in [plan_join(&one, &[]), plan_join(&busy, &[])] {
            assert!(p.advice.is_ascii());
            assert_eq!(p.joined, None);
        }
    }

    #[test]
    fn an_adapter_already_on_the_camera_s_network_is_not_offered_a_join() {
        // The user's rig after joining the camera in Windows: its one adapter is on the
        // camera, which lumap used to call "dedicated" and offer to join again.
        let on_camera = parse_netsh_interfaces(
            "    Name                   : WiFi\n    State                  : connected\n    SSID                   : ActionCam_f8160c220c72\n",
        );
        let plan = plan_join(&on_camera, &[]);
        assert_eq!(plan.joined.as_deref(), Some("ActionCam_f8160c220c72"));
        assert_eq!(plan.adapter, None, "nothing to join");
        assert_eq!(plan.cuts_off, None);
        assert!(plan.advice.contains("already"), "{}", plan.advice);
        assert!(plan.advice.contains("out of reach"), "{}", plan.advice);
        assert!(!plan.advice.contains("dedicated"), "{}", plan.advice);
        assert!(plan.second_adapter);
        assert!(plan.advice.is_ascii());

        // With a second adapter on the room's own network nothing is out of reach.
        let mut two = parse_netsh_interfaces(SAMPLE_INTERFACES);
        two[1].state = "connected".into();
        two[1].ssid = Some("Sightline_0A1B".into());
        let plan = plan_join(&two, &[]);
        assert_eq!(plan.joined.as_deref(), Some("Sightline_0A1B"));
        assert_eq!(plan.adapter, None);
        assert!(!plan.second_adapter);
        assert!(
            plan.advice.contains("keeps the internet"),
            "{}",
            plan.advice
        );
    }

    const ADDRESSES: &str = "
Configuration for interface \"Ethernet\"
    DHCP enabled:                         Yes
    Default Gateway:                      10.0.0.1
    InterfaceMetric:                      25

Konfiguration der Schnittstelle \"Wi-Fi\"
    DHCP aktiviert:                       Ja
    IP-Adresse:                           192.168.100.20
    Subnetzpraefix:                       192.168.100.0/24 (Maske 255.255.255.0)
    Standardgateway:                      192.168.100.1

Configuration for interface \"Wi-Fi 2\"
    DHCP enabled:                         Yes
    IP Address:                           192.168.100.21
    Subnet Prefix:                        192.168.100.0/24 (mask 255.255.255.0)
    InterfaceMetric:                      35
";

    #[test]
    fn two_joined_adapters_give_two_cameras_and_one_address_between_them_is_refused() {
        let addresses = parse_netsh_addresses(ADDRESSES);
        let (first, second) = (
            Ipv4Addr::new(192, 168, 100, 20),
            Ipv4Addr::new(192, 168, 100, 21),
        );
        assert_eq!(
            addresses,
            [("Wi-Fi".to_string(), first), ("Wi-Fi 2".into(), second)],
            "an adapter with only a gateway has no address"
        );
        assert_eq!(pick_address("Wi-Fi 2", &addresses), Ok(Some(second)));
        assert_eq!(pick_address("Wi-Fi 9", &addresses), Ok(None));

        let mut adapters = parse_netsh_interfaces(
            "    Name                   : Wi-Fi\n    State                  : connected\n    SSID                   : ActionCam_7B12\n\n    Name                   : Wi-Fi 2\n    State                  : connected\n    SSID                   : Sightline_02\n",
        );
        (adapters[0].ipv4, adapters[1].ipv4) = (Some(first), Some(second));
        let joined = joined_cameras(&adapters);
        assert_eq!(joined.len(), 2);
        assert_eq!(
            (joined[1].ssid.as_str(), joined[1].adapter.as_str()),
            ("Sightline_02", "Wi-Fi 2")
        );
        assert!(joined.iter().all(|j| j.refused.is_none()));
        let key = |adapter: &str| {
            lumap_core::project::CameraKind::ActionCam {
                address: lumap_core::project::ACTIONCAM_ADDRESS.into(),
                adapter: Some(adapter.into()),
                exposure: None,
            }
            .stream_key()
        };
        assert_ne!(key(&joined[0].adapter), key(&joined[1].adapter));

        // Both cameras handed out the same address.
        adapters[1].ipv4 = Some(first);
        let why = joined_cameras(&adapters)[0].refused.clone().unwrap();
        assert!(why.contains("\"Wi-Fi 2\"") && why.contains("192.168.100.20"));
        let same = [("Wi-Fi".to_string(), first), ("Wi-Fi 2".into(), first)];
        assert!(pick_address("Wi-Fi", &same).is_err());
    }

    #[test]
    fn two_action_cameras_require_two_distinct_adapters() {
        let three = vec![
            WifiAdapter {
                name: "Wi-Fi".into(),
                description: "Built-in".into(),
                state: "connected".into(),
                ssid: Some("StudioPhoneAP".into()),
                ipv4: None,
            },
            WifiAdapter {
                name: "Wi-Fi 2".into(),
                description: "USB A".into(),
                state: "disconnected".into(),
                ssid: None,
                ipv4: None,
            },
            WifiAdapter {
                name: "Wi-Fi 3".into(),
                description: "USB B".into(),
                state: "disconnected".into(),
                ssid: None,
                ipv4: None,
            },
        ];
        let first = advise_adapter(&three, Some("StudioPhoneAP"), None, &[]).unwrap();
        assert_eq!(first.adapter_name, "Wi-Fi 2");
        let second =
            advise_adapter(&three, Some("StudioPhoneAP"), None, &[first.adapter_name]).unwrap();
        assert_eq!(second.adapter_name, "Wi-Fi 3");
        // Attempting a third while only the Main adapter remains must refuse.
        let err = advise_adapter(
            &three,
            Some("StudioPhoneAP"),
            None,
            &["Wi-Fi 2".into(), "Wi-Fi 3".into()],
        )
        .unwrap_err();
        assert!(err.contains("Main camera"));
    }
}
