//! Plain-language diagnostics and one-click fixes for when a phone cannot open the remote page.

use super::super::super::Editor;
use super::super::Actions;
use eframe::egui::{self, RichText};

/// Inputs used to diagnose why a phone cannot open the phone remote URL.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReachabilityInput {
    /// Local `HH:MM` timestamp of the latest non-self device request, if any arrived.
    pub contact_time_hhmm: Option<String>,
    /// Explicitly chosen host address (`None` = Automatic).
    pub selected_host: Option<std::net::IpAddr>,
    /// Currently discovered local IPv4 interfaces.
    pub networks: Vec<lumap_control::web::LanInterface>,
    /// Seconds elapsed since the remote server started.
    pub elapsed_since_start_secs: u64,
    /// Whether the host runs Windows (provided by `live_input::os::host_platform`).
    pub on_windows: bool,
    /// Latest Windows Firewall inspection report, when running on Windows.
    pub firewall: Option<lumap_control::platform::FirewallReport>,
}

/// High-level cause reported by [`diagnose_remote_reachability`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReachabilityKind {
    /// A non-self device already reached the server, so the path works.
    PhoneAlreadyReached,
    /// Windows Firewall is missing an inbound Private allow rule for lumap.
    FirewallBlocked,
    /// Active Windows network is marked Public, which blocks phone connections.
    FirewallPublicNetwork,
    /// Windows Firewall could not be inspected cleanly.
    FirewallUnreadable,
    /// The previously picked IP address is no longer present on this machine.
    AddressMissing,
    /// The active network is a virtual/VPN interface instead of Wi-Fi/Ethernet.
    VirtualNetworkSelected,
    /// No phone arrived yet on the current LAN interface: check mobile data or guest isolation.
    NetworkOrHotspot,
}

/// Plain-language diagnosis and actionable fixes shown under `"My phone can't open it"`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReachabilityDiagnosis {
    /// Classification of the most likely issue.
    pub kind: ReachabilityKind,
    /// Primary one-line explanation shown to the user.
    pub headline: String,
    /// Optional follow-up guidance (guest Wi-Fi isolation, hotspot, firewall scope).
    pub detail: Option<String>,
    /// Optional `(ip_string, label)` pair for an alternate LAN interface to try next.
    pub switch_to: Option<(String, String)>,
    /// Whether to offer the UAC `"Fix it"` button (adds Private-network firewall rule).
    pub show_fix_firewall: bool,
    /// Whether to offer `"Remove the rule"` beside or after firewall setup.
    pub show_remove_firewall: bool,
    /// Whether to offer `"Open Mobile Hotspot"` on Windows.
    pub show_hotspot_button: bool,
}

/// Evaluates contact history, Windows Firewall status, and selected network interface to explain
/// in one clear statement why a phone cannot open the remote page.
#[must_use]
pub fn diagnose_remote_reachability(input: &ReachabilityInput) -> ReachabilityDiagnosis {
    use lumap_control::web::NicKind;

    let selected = input.selected_host.and_then(|host| {
        input
            .networks
            .iter()
            .find(|n| std::net::IpAddr::V4(n.ip) == host)
    });
    let pointed_at = selected
        .or_else(|| input.networks.iter().find(|n| n.kind == NicKind::Lan))
        .or_else(|| input.networks.first());
    let next_lan = input
        .networks
        .iter()
        .find(|n| n.kind == NicKind::Lan && pointed_at.is_none_or(|cur| cur.ip != n.ip))
        .map(|n| (n.ip.to_string(), n.label()));
    let fw_allowed = input
        .firewall
        .as_ref()
        .is_some_and(|fw| fw.rule_allows_lumap == Some(true));

    if let Some(hhmm) = &input.contact_time_hhmm {
        return ReachabilityDiagnosis {
            kind: ReachabilityKind::PhoneAlreadyReached,
            headline: format!(
                "A phone reached lumap at {hhmm}, so the network is fine: scan the new code."
            ),
            detail: None,
            switch_to: next_lan,
            show_fix_firewall: false,
            show_remove_firewall: input.on_windows && fw_allowed,
            show_hotspot_button: false,
        };
    }

    if input.selected_host.is_some() && selected.is_none() {
        return ReachabilityDiagnosis {
            kind: ReachabilityKind::AddressMissing,
            headline: "That address is no longer listed. Rescan networks and choose the Wi-Fi or Ethernet address.".into(),
            detail: None,
            switch_to: next_lan,
            show_fix_firewall: false,
            show_remove_firewall: input.on_windows && fw_allowed,
            show_hotspot_button: false,
        };
    }

    if selected.is_some_and(|n| n.kind == NicKind::Virtual) {
        return ReachabilityDiagnosis {
            kind: ReachabilityKind::VirtualNetworkSelected,
            headline:
                "The code points to a virtual network. Choose the network shared with the phone."
                    .into(),
            detail: None,
            switch_to: next_lan,
            show_fix_firewall: false,
            show_remove_firewall: input.on_windows && fw_allowed,
            show_hotspot_button: false,
        };
    }

    if let Some(diag) = diagnose_windows_firewall(input, next_lan.as_ref()) {
        return diag;
    }

    let net_name = pointed_at.map_or_else(
        || "this computer's Wi-Fi".to_string(),
        |n| format!("{} ({})", n.name, n.ip),
    );
    let (headline, detail) = if input.elapsed_since_start_secs >= 60 {
        (
            format!("Turn off mobile data on the phone and join {net_name}."),
            Some("Some guest Wi-Fis keep devices apart: use the laptop's own hotspot.".into()),
        )
    } else {
        (
            format!("The code points to {net_name}. Turn off mobile data and join {net_name}."),
            Some("If it still fails after a minute, a guest Wi-Fi may keep devices apart.".into()),
        )
    };
    ReachabilityDiagnosis {
        kind: ReachabilityKind::NetworkOrHotspot,
        headline,
        detail,
        switch_to: next_lan,
        show_fix_firewall: input.on_windows && !fw_allowed,
        show_remove_firewall: input.on_windows && fw_allowed,
        show_hotspot_button: input.on_windows && input.elapsed_since_start_secs >= 60,
    }
}

fn diagnose_windows_firewall(
    input: &ReachabilityInput,
    next_lan: Option<&(String, String)>,
) -> Option<ReachabilityDiagnosis> {
    use lumap_control::platform::NetworkProfile;

    if !input.on_windows {
        return None;
    }
    let fw = input.firewall.as_ref()?;
    if let Some(err) = &fw.error {
        return Some(ReachabilityDiagnosis {
            kind: ReachabilityKind::FirewallUnreadable,
            headline: format!("Could not check Windows Firewall ({err})."),
            detail: Some("If phones are blocked, Fix it asks Windows for an inbound rule on Private networks only.".into()),
            switch_to: next_lan.cloned(),
            show_fix_firewall: true,
            show_remove_firewall: true,
            show_hotspot_button: input.elapsed_since_start_secs >= 60,
        });
    }
    if fw.profile == NetworkProfile::Public {
        return Some(ReachabilityDiagnosis {
            kind: ReachabilityKind::FirewallPublicNetwork,
            headline: "Windows marks this network as Public, which blocks phones.".into(),
            detail: Some(
                "Change this Wi-Fi to Private in Windows settings, or use the laptop's hotspot."
                    .into(),
            ),
            switch_to: next_lan.cloned(),
            show_fix_firewall: fw.rule_allows_lumap == Some(false),
            show_remove_firewall: fw.rule_allows_lumap == Some(true),
            show_hotspot_button: true,
        });
    }
    if fw.rule_allows_lumap == Some(false) {
        return Some(ReachabilityDiagnosis {
            kind: ReachabilityKind::FirewallBlocked,
            headline: "Windows is blocking phones on this network. Press Fix it".into(),
            detail: Some("Asks Windows for permission and lets lumap accept phones on Private networks only.".into()),
            switch_to: next_lan.cloned(),
            show_fix_firewall: true,
            show_remove_firewall: true,
            show_hotspot_button: false,
        });
    }
    None
}

fn format_hhmm(at: std::time::SystemTime) -> String {
    let Ok(since_epoch) = at.duration_since(std::time::UNIX_EPOCH) else {
        return "just now".to_string();
    };
    let offset = i64::from(lumap_sources::live_input::localtime::utc_offset());
    let local_secs = since_epoch.as_secs().cast_signed().saturating_add(offset);
    let day = local_secs.rem_euclid(86_400);
    format!("{:02}:{:02}", day / 3600, (day % 3600) / 60)
}

#[derive(Clone, Default)]
struct FirewallUiCache {
    report: Option<lumap_control::platform::FirewallReport>,
    checked_at: Option<std::time::Instant>,
    inspect_rx:
        Option<std::sync::Arc<std::sync::Mutex<Option<lumap_control::platform::FirewallReport>>>>,
    action_rx: Option<std::sync::Arc<std::sync::Mutex<Option<Result<String, String>>>>>,
    action_status: Option<String>,
    action_error: Option<String>,
}

pub(super) fn reachability_help(ui: &mut egui::Ui, editor: &Editor, actions: Option<&mut Actions>) {
    use lumap_sources::live_input::os::{host_platform, HostPlatform};

    let on_windows = host_platform() == HostPlatform::Windows;
    let started_at = remote_started_at(ui, editor);
    let open_id = ui.make_persistent_id("lumap-remote-cant-open-open");
    let mut open = ui
        .ctx()
        .data(|d| d.get_temp::<bool>(open_id).unwrap_or(false));
    if crate::theme::toggle(ui, &mut open, "My phone can't open it").changed() {
        ui.ctx().data_mut(|d| d.insert_temp(open_id, open));
    }
    if !open {
        return;
    }

    let fw_id = ui.make_persistent_id("lumap-remote-fw-cache");
    let mut cache: FirewallUiCache = ui.ctx().data(|d| d.get_temp(fw_id).unwrap_or_default());
    poll_firewall_cache(ui, on_windows, &mut cache);

    let diagnosis = diagnose_remote_reachability(&ReachabilityInput {
        contact_time_hhmm: editor
            .remote
            .as_ref()
            .and_then(lumap_control::web::RemoteServer::contact_summary)
            .map(|c| format_hhmm(c.last_at)),
        selected_host: editor.remote_host,
        networks: lumap_control::web::lan_interfaces(),
        elapsed_since_start_secs: started_at.elapsed().as_secs(),
        on_windows,
        firewall: cache.report.clone(),
    });

    ui.indent("lumap-remote-cant-open-body", |ui| {
        if on_windows && cache.inspect_rx.is_some() && cache.report.is_none() {
            ui.label(RichText::new("Checking Windows Firewall…").weak().small());
        }
        ui.label(RichText::new(&diagnosis.headline).small());
        if let Some(detail) = &diagnosis.detail {
            ui.label(RichText::new(detail).weak().small());
        }
        if let Some(msg) = &cache.action_status {
            ui.label(RichText::new(msg).small().color(crate::theme::SIGNAL));
        }
        if let Some(err) = &cache.action_error {
            ui.label(RichText::new(err).small().color(crate::theme::DANGER_FG));
        }
        firewall_action_buttons(ui, &diagnosis, &mut cache, actions);
    });

    ui.ctx().data_mut(|d| d.insert_temp(fw_id, cache));
}

fn remote_started_at(ui: &egui::Ui, editor: &Editor) -> std::time::Instant {
    let started_id = ui.make_persistent_id("lumap-remote-started-at");
    let token_key = editor
        .remote
        .as_ref()
        .map(|r| r.token().to_string())
        .unwrap_or_default();
    ui.ctx().data_mut(|d| {
        let entry: Option<(String, std::time::Instant)> = d.get_temp(started_id);
        match entry {
            Some((prev, at)) if prev == token_key => at,
            _ => {
                let now = std::time::Instant::now();
                d.insert_temp(started_id, (token_key, now));
                now
            }
        }
    })
}

fn poll_firewall_cache(ui: &egui::Ui, on_windows: bool, cache: &mut FirewallUiCache) {
    let inspect_report = cache
        .inspect_rx
        .as_ref()
        .and_then(|rx| rx.lock().ok().and_then(|mut guard| guard.take()));
    if let Some(report) = inspect_report {
        cache.report = Some(report);
        cache.checked_at = Some(std::time::Instant::now());
        cache.inspect_rx = None;
    }
    let action_res = cache
        .action_rx
        .as_ref()
        .and_then(|rx| rx.lock().ok().and_then(|mut guard| guard.take()));
    if let Some(res) = action_res {
        match res {
            Ok(msg) => {
                cache.action_status = Some(msg);
                cache.action_error = None;
                cache.checked_at = None;
            }
            Err(err) => {
                cache.action_error = Some(err);
            }
        }
        cache.action_rx = None;
    }

    if on_windows
        && cache.inspect_rx.is_none()
        && cache
            .checked_at
            .is_none_or(|t| t.elapsed() >= std::time::Duration::from_secs(10))
    {
        let slot = std::sync::Arc::new(std::sync::Mutex::new(None));
        cache.inspect_rx = Some(std::sync::Arc::clone(&slot));
        let ctx = ui.ctx().clone();
        let exe = std::env::current_exe().unwrap_or_default();
        std::thread::Builder::new()
            .name("lumap-fw-check".into())
            .spawn(move || {
                let report = lumap_control::platform::inspect_firewall(&exe);
                if let Ok(mut guard) = slot.lock() {
                    *guard = Some(report);
                }
                ctx.request_repaint();
            })
            .ok();
    }
}

fn firewall_action_buttons(
    ui: &mut egui::Ui,
    diagnosis: &ReachabilityDiagnosis,
    cache: &mut FirewallUiCache,
    actions: Option<&mut Actions>,
) {
    use lumap_sources::live_input::os::open_mobile_hotspot_settings;

    ui.horizontal_wrapped(|ui| {
        let busy = cache.action_rx.is_some();
        if diagnosis.show_fix_firewall
            && ui
                .add_enabled(!busy, egui::Button::new("Fix it"))
                .on_hover_text(
                    "Asks Windows for permission and lets lumap accept phone remote connections on Private networks only.",
                )
                .on_disabled_hover_text("Applying the Windows Firewall rule…")
                .clicked()
        {
            let slot = std::sync::Arc::new(std::sync::Mutex::new(None));
            cache.action_rx = Some(std::sync::Arc::clone(&slot));
            cache.action_error = None;
            let ctx = ui.ctx().clone();
            let exe = std::env::current_exe().unwrap_or_default();
            std::thread::Builder::new()
                .name("lumap-fw-allow".into())
                .spawn(move || {
                    let res = lumap_control::platform::allow_in_firewall(&exe).map(|()| {
                        "Allowed lumap on Private networks. Scan the code again.".to_string()
                    });
                    if let Ok(mut guard) = slot.lock() {
                        *guard = Some(res);
                    }
                    ctx.request_repaint();
                })
                .ok();
        }
        if diagnosis.show_remove_firewall
            && ui
                .add_enabled(!busy, egui::Button::new("Remove the rule"))
                .on_hover_text("Removes the Windows Firewall rule added for the phone remote.")
                .on_disabled_hover_text("Removing the Windows Firewall rule…")
                .clicked()
        {
            let slot = std::sync::Arc::new(std::sync::Mutex::new(None));
            cache.action_rx = Some(std::sync::Arc::clone(&slot));
            cache.action_error = None;
            let ctx = ui.ctx().clone();
            std::thread::Builder::new()
                .name("lumap-fw-remove".into())
                .spawn(move || {
                    let res = lumap_control::platform::remove_firewall_rule()
                        .map(|()| "Removed the Windows Firewall rule.".to_string());
                    if let Ok(mut guard) = slot.lock() {
                        *guard = Some(res);
                    }
                    ctx.request_repaint();
                })
                .ok();
        }
        if let (Some((ip, label)), Some(acts)) = (&diagnosis.switch_to, actions) {
            if ui.button(format!("Use {label}")).clicked() {
                acts.remote_host = Some(ip.clone());
            }
        }
        if diagnosis.show_hotspot_button && ui.button("Open Mobile Hotspot settings").clicked() {
            open_mobile_hotspot_settings();
        }
    });
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod reachability_tests {
    use super::*;
    use lumap_control::platform::{FirewallReport, NetworkProfile};
    use lumap_control::web::{LanInterface, NicKind};

    fn sample_nics() -> Vec<LanInterface> {
        vec![
            LanInterface {
                name: "Wi-Fi".into(),
                ip: [192, 168, 1, 20].into(),
                kind: NicKind::Lan,
            },
            LanInterface {
                name: "Ethernet".into(),
                ip: [192, 168, 1, 50].into(),
                kind: NicKind::Lan,
            },
            LanInterface {
                name: "vEthernet (WSL)".into(),
                ip: [172, 24, 0, 1].into(),
                kind: NicKind::Virtual,
            },
        ]
    }

    #[test]
    fn diagnoses_recent_contact_blocked_firewall_and_virtual_or_hotspot_fallbacks() {
        // 1. A phone already reached the server.
        let hit = diagnose_remote_reachability(&ReachabilityInput {
            contact_time_hhmm: Some("20:14".into()),
            selected_host: Some([192, 168, 1, 20].into()),
            networks: sample_nics(),
            elapsed_since_start_secs: 15,
            on_windows: true,
            firewall: Some(FirewallReport {
                profile: NetworkProfile::Private,
                rule_allows_lumap: Some(true),
                error: None,
            }),
        });
        assert_eq!(hit.kind, ReachabilityKind::PhoneAlreadyReached);
        assert!(hit.headline.contains("20:14"));

        // 2. Windows Firewall blocks phones on a Private network.
        let fw = diagnose_remote_reachability(&ReachabilityInput {
            contact_time_hhmm: None,
            selected_host: None,
            networks: sample_nics(),
            elapsed_since_start_secs: 10,
            on_windows: true,
            firewall: Some(FirewallReport {
                profile: NetworkProfile::Private,
                rule_allows_lumap: Some(false),
                error: None,
            }),
        });
        assert_eq!(fw.kind, ReachabilityKind::FirewallBlocked);
        assert!(fw.show_fix_firewall);
        assert!(fw.show_remove_firewall);

        // 3a. Virtual adapter picked -> offers switching to next real LAN.
        let virt = diagnose_remote_reachability(&ReachabilityInput {
            contact_time_hhmm: None,
            selected_host: Some([172, 24, 0, 1].into()),
            networks: sample_nics(),
            elapsed_since_start_secs: 10,
            on_windows: true,
            firewall: None,
        });
        assert_eq!(virt.kind, ReachabilityKind::VirtualNetworkSelected);
        assert_eq!(virt.switch_to.as_ref().unwrap().0, "192.168.1.20");

        // 3b. Nothing heard after 60 s -> advises mobile data off, named network, and hotspot.
        let wait = diagnose_remote_reachability(&ReachabilityInput {
            contact_time_hhmm: None,
            selected_host: Some([192, 168, 1, 20].into()),
            networks: sample_nics(),
            elapsed_since_start_secs: 75,
            on_windows: true,
            firewall: Some(FirewallReport {
                profile: NetworkProfile::Private,
                rule_allows_lumap: Some(true),
                error: None,
            }),
        });
        assert_eq!(wait.kind, ReachabilityKind::NetworkOrHotspot);
        assert!(wait.headline.contains("mobile data") && wait.headline.contains("Wi-Fi"));
        assert!(wait.show_hotspot_button);
        assert_eq!(wait.switch_to.as_ref().unwrap().0, "192.168.1.50");
    }
}
