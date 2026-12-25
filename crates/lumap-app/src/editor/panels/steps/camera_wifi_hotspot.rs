//! Tab 1 of `Wi-Fi cameras`: "Camera hotspot (Wi-Fi)" - already-connected fast path,
//! nearby Wi-Fi scan grouped into Likely cameras + filterable Other nearby Wi-Fi,
//! adapter selector with safety guards, inline WPA2 password drawer (`Use 12345678`),
//! and automatic gateway probing with 1-frame preview or plain-English failure diagnostics.

use super::{
    claimed_adapters, default_gateway_for_ssid, join_blocked, render_probe_preview, ProbeOrigin,
    WifiSetupTab, WifiUi,
};
use crate::editor::panels::steps::camera_slots;
use crate::editor::Editor;
use crate::theme::{self, PillTone};
use eframe::egui::{self, Color32, RichText, Stroke};
use lumap_core::project::{redact_url, CameraKind, CameraRole, WifiCamProtocol, ACTIONCAM_ADDRESS};
use lumap_sources::live_input::actioncam_wifi::{
    self as wifi, JoinPlan, WifiAdapter, WifiAuth, WifiNetwork,
};
use lumap_sources::live_input::camera::actioncam::ACTIONCAM_KEEP;
use lumap_sources::live_input::camera::{PortState, ProbeReport};
use std::net::Ipv4Addr;

#[derive(Debug, Clone)]
struct ConnectedHotspot {
    ssid: String,
    adapter: String,
    gateway: Option<Ipv4Addr>,
    ipv4: Option<Ipv4Addr>,
}

fn is_known_camera_gateway(ip: Ipv4Addr) -> bool {
    matches!(
        ip.octets(),
        [192, 168, 100 | 169 | 42, 1] | [192, 168, 1, 254] | [10, 5, 5, 1]
    )
}

fn detect_connected_hotspots(adapters: &[WifiAdapter]) -> Vec<ConnectedHotspot> {
    let mut out = Vec::new();
    for a in adapters {
        if !wifi::is_connected_state(&a.state) {
            continue;
        }
        let Some(ssid) = a.ssid.as_deref().map(str::trim).filter(|s| !s.is_empty()) else {
            continue;
        };
        let gw = wifi::camera_gateway_for(adapters, &a.name);
        let non_internet_hotspot = a.gateway.is_none() && gw.is_some();
        let known_cam_gw = a.gateway.is_some_and(is_known_camera_gateway);
        if wifi::is_camera_like_ssid(ssid) || non_internet_hotspot || known_cam_gw {
            out.push(ConnectedHotspot {
                ssid: ssid.to_string(),
                adapter: a.name.clone(),
                gateway: gw,
                ipv4: a.ipv4,
            });
        }
    }
    out
}

pub(super) fn render(ui: &mut egui::Ui, editor: &mut Editor, w: &mut WifiUi, place: &str) {
    if let Some(adapters) = w.adapters_snapshot.clone() {
        render_connected_fast_path(ui, editor, w, &adapters);
    }

    let scan_label = if w.looking.is_some() {
        "Scanning Wi-Fi..."
    } else {
        "Scan nearby Wi-Fi"
    };
    if ui
        .add_enabled(
            !w.busy(),
            egui::Button::new(scan_label).min_size(egui::vec2(0.0, theme::TARGET)),
        )
        .on_hover_text(format!(
            "Scan Wi-Fi adapters and nearby camera networks ({place})"
        ))
        .on_disabled_hover_text("Busy with Wi-Fi operation")
        .clicked()
    {
        w.look();
    }

    match w.found.clone() {
        None => {
            if w.looking.is_some() {
                ui.label(
                    RichText::new("Looking for nearby Wi-Fi networks...")
                        .weak()
                        .small(),
                );
            }
        }
        Some(Err(why)) => {
            ui.add(egui::Label::new(RichText::new(why).color(theme::LIVE).small()).wrap());
        }
        Some(Ok((adapters, networks))) => {
            render_scan_results(ui, editor, w, &adapters, &networks);
        }
    }

    render_last_join_error(ui, w);
    render_probe_section(ui, editor, w);
}

fn render_connected_fast_path(
    ui: &mut egui::Ui,
    editor: &Editor,
    w: &mut WifiUi,
    adapters: &[WifiAdapter],
) {
    let connected = detect_connected_hotspots(adapters);
    for hs in connected {
        let already_added = editor
            .project
            .camera
            .views
            .iter()
            .any(|v| v.name == hs.ssid && v.is_wifi_cam());
        if already_added {
            continue;
        }
        egui::Frame::new()
            .fill(Color32::from_rgb(18, 36, 24))
            .stroke(Stroke::new(1.0, theme::SIGNAL))
            .corner_radius(egui::CornerRadius::same(8))
            .inner_margin(egui::Margin::same(8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                let gw_part = hs
                    .gateway
                    .map_or_else(String::new, |gw| format!(" (gateway {gw})"));
                ui.label(
                    RichText::new(format!(
                        "Connected to {} on {}{gw_part}",
                        hs.ssid, hs.adapter
                    ))
                    .color(theme::SIGNAL)
                    .small(),
                );
                if hs.gateway.is_none() {
                    ui.label(
                        RichText::new(
                            "No gateway IP reported yet -- you can still probe the default address.",
                        )
                        .weak()
                        .small(),
                    );
                }
                if ui
                    .add_enabled(
                        !w.busy(),
                        egui::Button::new("Detect & connect stream")
                            .fill(theme::SIGNAL)
                            .min_size(egui::vec2(0.0, theme::TARGET)),
                    )
                    .on_disabled_hover_text("Probing camera...")
                    .clicked()
                {
                    w.probe_target = hs
                        .gateway
                        .map_or_else(|| default_gateway_for_ssid(&hs.ssid), |ip| ip.to_string());
                    w.probe_adapter = Some(hs.adapter.clone());
                    w.probe_bind_addr = hs.ipv4;
                    w.probe_name.clone_from(&hs.ssid);
                    w.probe_role = CameraRole::SecondView;
                    w.start_probe(ProbeOrigin::Hotspot, None);
                }
            });
        ui.add_space(4.0);
    }
}

#[allow(clippy::too_many_lines)]
fn render_scan_results(
    ui: &mut egui::Ui,
    editor: &Editor,
    w: &mut WifiUi,
    adapters: &[WifiAdapter],
    networks: &[WifiNetwork],
) {
    for a in adapters {
        let state_word = a
            .ssid
            .as_deref()
            .map_or_else(|| a.state.clone(), |s| format!("on {s}"));
        let ip_note = a.ipv4.map_or_else(String::new, |ip| format!(" ({ip})"));
        ui.label(RichText::new(format!("Adapter {}: {state_word}{ip_note}", a.name)).small());
    }

    let claimed = claimed_adapters(editor);
    let plan = wifi::plan_wifi_join(
        adapters,
        &claimed,
        w.confirm.as_ref().map(|(s, _)| s.as_str()),
        wifi::is_camera_like_ssid,
    );

    let active_adapter = choose_adapter_ui(ui, editor, w, adapters, &plan);
    let active_cuts_off = active_adapter
        .as_deref()
        .and_then(|name| cuts_off_for_adapter(adapters, name, &plan));

    ui.add(egui::Label::new(RichText::new(&plan.advice).small()).wrap());
    if plan.second_adapter {
        ui.label(
            RichText::new("Recommended: a second (USB) Wi-Fi adapter for the Wi-Fi camera.")
                .color(theme::WARNING)
                .small(),
        );
    }
    if plan.joined.as_deref().is_some_and(wifi::is_actioncam_ssid) {
        ui.add(
            egui::Label::new(RichText::new(ACTIONCAM_KEEP).color(theme::WARNING).small()).wrap(),
        );
    }

    let mut likely: Vec<&WifiNetwork> = networks
        .iter()
        .filter(|n| n.hint.is_likely_camera())
        .collect();
    let mut others: Vec<&WifiNetwork> = networks
        .iter()
        .filter(|n| !n.hint.is_likely_camera())
        .collect();
    likely.sort_by(|a, b| {
        b.signal_percent
            .cmp(&a.signal_percent)
            .then_with(|| a.ssid.cmp(&b.ssid))
    });
    others.sort_by(|a, b| {
        b.signal_percent
            .cmp(&a.signal_percent)
            .then_with(|| a.ssid.cmp(&b.ssid))
    });

    ui.add_space(4.0);
    ui.strong("Likely cameras");
    if likely.is_empty() {
        ui.label(
            RichText::new(
                "No known camera network name in range. Check the camera's Wi-Fi is on, or open \
                 Other nearby Wi-Fi below.",
            )
            .weak()
            .small(),
        );
    } else {
        for net in likely {
            network_row(
                ui,
                editor,
                w,
                net,
                active_adapter.as_deref(),
                active_cuts_off.as_deref(),
                &plan,
                true,
            );
        }
    }

    ui.add_space(4.0);
    egui::CollapsingHeader::new(format!("Other nearby Wi-Fi ({})", others.len()))
        .id_salt("lumap-other-nearby-wifi")
        .default_open(false)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let lbl = ui.label("Filter Wi-Fi");
                ui.add(
                    egui::TextEdit::singleline(&mut w.other_filter)
                        .desired_width(180.0)
                        .hint_text("Filter by network name..."),
                )
                .labelled_by(lbl.id);
            });
            let needle = w.other_filter.trim().to_ascii_lowercase();
            let mut matched = 0usize;
            for net in &others {
                if !needle.is_empty() && !net.ssid.to_ascii_lowercase().contains(&needle) {
                    continue;
                }
                matched += 1;
                network_row(
                    ui,
                    editor,
                    w,
                    net,
                    active_adapter.as_deref(),
                    active_cuts_off.as_deref(),
                    &plan,
                    false,
                );
            }
            if matched == 0 {
                ui.label(RichText::new("No matching Wi-Fi networks.").weak().small());
            }
        });
}

fn choose_adapter_ui(
    ui: &mut egui::Ui,
    editor: &Editor,
    w: &mut WifiUi,
    adapters: &[WifiAdapter],
    plan: &JoinPlan,
) -> Option<String> {
    if adapters.len() < 2 {
        return plan.adapter.clone();
    }
    let blocked = join_blocked(editor);
    let mut chosen = w
        .selected_adapter
        .clone()
        .filter(|name| adapters.iter().any(|a| &a.name == name))
        .or_else(|| plan.adapter.clone())
        .unwrap_or_else(|| adapters[0].name.clone());
    if plan.adapter.is_none() && w.selected_adapter.is_none() {
        return None;
    }
    ui.add_enabled_ui(blocked.is_none() && !w.busy(), |ui| {
        egui::ComboBox::from_label("Wi-Fi adapter")
            .selected_text(&chosen)
            .show_ui(ui, |ui| {
                for a in adapters {
                    let detail = a
                        .ssid
                        .as_deref()
                        .map_or_else(|| a.state.clone(), |s| format!("on {s}"));
                    ui.selectable_value(
                        &mut chosen,
                        a.name.clone(),
                        format!("{} ({detail})", a.name),
                    );
                }
            })
            .response
            .on_disabled_hover_text(blocked.unwrap_or("Busy"));
    });
    w.selected_adapter = Some(chosen.clone());
    Some(chosen)
}

fn cuts_off_for_adapter(
    adapters: &[WifiAdapter],
    adapter_name: &str,
    plan: &JoinPlan,
) -> Option<String> {
    if plan.adapter.as_deref() == Some(adapter_name) {
        return plan.cuts_off.clone();
    }
    let adapter = adapters.iter().find(|a| a.name == adapter_name)?;
    if !wifi::is_connected_state(&adapter.state) {
        return None;
    }
    let ssid = adapter.ssid.as_deref().filter(|s| !s.is_empty())?;
    Some(format!(
        "Joining on {:?} disconnects it from {ssid:?}: the internet and anything else reaching \
         this computer over that network stop until you switch back.",
        adapter.name
    ))
}

#[allow(clippy::too_many_arguments)]
fn network_row(
    ui: &mut egui::Ui,
    editor: &Editor,
    w: &mut WifiUi,
    net: &WifiNetwork,
    active_adapter: Option<&str>,
    cuts_off: Option<&str>,
    plan: &JoinPlan,
    show_hint: bool,
) {
    ui.horizontal_wrapped(|ui| {
        ui.label(format!("{} ({}% signal)", net.ssid, net.signal_percent));
        if show_hint {
            theme::pill_tone(ui, net.hint.label(), PillTone::Info);
        }
        if net.auth != WifiAuth::Unknown {
            theme::pill_tone(ui, net.auth.label(), PillTone::Neutral);
        }
        if plan.joined.as_deref() == Some(net.ssid.as_str()) {
            ui.label(RichText::new("joined").weak().small());
        }
        let Some(adapter) = active_adapter else {
            return;
        };
        let blocked = join_blocked(editor);
        let waiting = w.confirm.as_ref().is_some_and(|(s, _)| *s == net.ssid);
        if !waiting {
            let btn = ui
                .add_enabled(
                    blocked.is_none() && !w.busy(),
                    egui::Button::new(format!("Join {}", net.ssid))
                        .min_size(egui::vec2(0.0, theme::TARGET)),
                )
                .on_hover_text(format!("Connects {adapter} to {}", net.ssid))
                .on_disabled_hover_text(blocked.unwrap_or("Busy"));
            if btn.clicked() {
                if net.auth == WifiAuth::Open && cuts_off.is_none() {
                    w.join(&net.ssid, adapter, None);
                } else {
                    w.confirm = Some((net.ssid.clone(), adapter.to_string()));
                    w.join_password.clear();
                    w.show_join_password = false;
                    w.join_drawer_note = None;
                }
            }
        }
    });

    if w.confirm.as_ref().is_some_and(|(s, _)| *s == net.ssid) {
        if let Some(adapter) = active_adapter {
            render_join_drawer(ui, editor, w, net, adapter, cuts_off);
        }
    }
}

fn render_join_drawer(
    ui: &mut egui::Ui,
    editor: &Editor,
    w: &mut WifiUi,
    net: &WifiNetwork,
    adapter: &str,
    cuts_off: Option<&str>,
) {
    let blocked = join_blocked(editor);
    egui::Frame::group(ui.style()).show(ui, |ui| {
        if w.joining.is_some() {
            ui.label(
                RichText::new(format!("Connecting {adapter} to {}...", net.ssid))
                    .weak()
                    .small(),
            );
            return;
        }
        if let Some(cut) = cuts_off {
            ui.add(egui::Label::new(RichText::new(cut).color(theme::LIVE).small()).wrap());
        }
        if let Some(note) = &w.join_drawer_note {
            ui.add(egui::Label::new(RichText::new(note).color(theme::WARNING).small()).wrap());
        }
        if net.auth == WifiAuth::Open {
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(
                        blocked.is_none(),
                        egui::Button::new(format!("Yes, join {}", net.ssid))
                            .min_size(egui::vec2(0.0, theme::TARGET)),
                    )
                    .on_disabled_hover_text(blocked.unwrap_or("Busy"))
                    .clicked()
                {
                    w.join(&net.ssid, adapter, None);
                }
                if ui
                    .add(
                        egui::Button::new("Keep my connection")
                            .min_size(egui::vec2(0.0, theme::TARGET)),
                    )
                    .clicked()
                {
                    w.confirm = None;
                    w.join_drawer_note = None;
                }
            });
            return;
        }

        ui.horizontal_wrapped(|ui| {
            let lbl = ui.label("Wi-Fi password");
            let field = ui
                .add(
                    egui::TextEdit::singleline(&mut w.join_password)
                        .password(!w.show_join_password)
                        .desired_width(150.0)
                        .hint_text("Password (or blank if saved)"),
                )
                .labelled_by(lbl.id);
            theme::secret(field);
            let eye_label = if w.show_join_password { "Hide" } else { "Show" };
            let eye_name = if w.show_join_password {
                "Hide Wi-Fi password"
            } else {
                "Show Wi-Fi password"
            };
            let eye = ui.add(egui::Button::new(eye_label).min_size(egui::vec2(0.0, theme::TARGET)));
            eye.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, eye_name));
            if eye.clicked() {
                w.show_join_password = !w.show_join_password;
            }
            if ui
                .add(egui::Button::new("Use 12345678").min_size(egui::vec2(0.0, theme::TARGET)))
                .on_hover_text("Fill common camera default password 12345678")
                .clicked()
            {
                w.join_password = "12345678".into();
            }
        });

        ui.horizontal_wrapped(|ui| {
            let connect = ui
                .add_enabled(
                    blocked.is_none() && !w.busy(),
                    egui::Button::new("Connect")
                        .fill(theme::SIGNAL)
                        .min_size(egui::vec2(0.0, theme::TARGET)),
                )
                .on_disabled_hover_text(blocked.unwrap_or("Busy"));
            if connect.clicked() {
                let pass = w.join_password.clone();
                let opt = (!pass.is_empty()).then_some(pass.as_str());
                w.join(&net.ssid, adapter, opt);
            }
            if ui
                .add(egui::Button::new("Cancel").min_size(egui::vec2(0.0, theme::TARGET)))
                .clicked()
            {
                w.confirm = None;
                w.join_password.clear();
                w.show_join_password = false;
                w.join_drawer_note = None;
            }
        });
    });
}

fn render_last_join_error(ui: &mut egui::Ui, w: &WifiUi) {
    let Some((_, _, result)) = &w.joined else {
        return;
    };
    match result {
        Ok(msg) => {
            ui.label(RichText::new(msg).color(theme::SIGNAL).small());
        }
        Err(why) if w.confirm.is_none() => {
            ui.add(egui::Label::new(RichText::new(why).color(theme::LIVE).small()).wrap());
        }
        Err(_) => {}
    }
}

fn render_probe_section(ui: &mut egui::Ui, editor: &mut Editor, w: &mut WifiUi) {
    let has_hotspot_report = matches!(w.probe_report, Some((ProbeOrigin::Hotspot, _)));
    let show_probe = w.probing.is_some()
        || has_hotspot_report
        || !w.probe_target.is_empty()
        || matches!(w.joined, Some((_, _, Ok(_))));
    if !show_probe {
        return;
    }

    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        let lbl = ui.label("Camera gateway IP");
        ui.add(
            egui::TextEdit::singleline(&mut w.probe_target)
                .desired_width(140.0)
                .hint_text("192.168.169.1"),
        )
        .labelled_by(lbl.id);
        if ui
            .add_enabled(
                !w.busy() && !w.probe_target.trim().is_empty(),
                egui::Button::new("Probe camera").min_size(egui::vec2(0.0, theme::TARGET)),
            )
            .on_disabled_hover_text(
                "Enter the camera address and wait for the current operation to finish.",
            )
            .clicked()
        {
            w.start_probe(ProbeOrigin::Hotspot, None);
        }
    });

    if w.probing.is_some() {
        ui.label(
            RichText::new("Detecting camera stream...")
                .color(theme::WARNING)
                .small(),
        );
        if let Some(steps) = &w.probe_steps {
            if let Ok(list) = steps.lock() {
                for step in list.iter().rev().take(3).rev() {
                    ui.label(RichText::new(format!("- {step}")).weak().small());
                }
            }
        }
        return;
    }

    let Some((ProbeOrigin::Hotspot, report)) = w.probe_report.clone() else {
        return;
    };
    if let Some(cand) = &report.working_candidate {
        render_probe_success(ui, editor, w, &report, cand);
    } else {
        render_probe_failure(ui, w, &report);
    }
}

fn render_probe_success(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    w: &mut WifiUi,
    report: &ProbeReport,
    cand: &lumap_sources::live_input::camera::ProbeCandidate,
) {
    egui::Frame::new()
        .fill(Color32::from_rgb(18, 36, 24))
        .stroke(Stroke::new(1.0, theme::SIGNAL))
        .corner_radius(egui::CornerRadius::same(8))
        .inner_margin(egui::Margin::same(8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                let dims = cand
                    .size
                    .map_or_else(String::new, |(width, height)| format!(" {width}x{height}"));
                theme::pill_tone(
                    ui,
                    &format!("{}{dims}", cand.protocol.label()),
                    PillTone::Signal,
                );
                ui.label(RichText::new(redact_url(&cand.url)).small());
            });
            render_probe_preview(ui, w, "Detected camera preview");
            ui.horizontal_wrapped(|ui| {
                let lbl = ui.label("Camera name");
                ui.add(
                    egui::TextEdit::singleline(&mut w.probe_name)
                        .desired_width(150.0)
                        .hint_text("Wi-Fi camera"),
                )
                .labelled_by(lbl.id);
            });
            egui::ComboBox::from_label("Role")
                .selected_text(w.probe_role.label())
                .show_ui(ui, |ui| {
                    for r in CameraRole::ALL {
                        ui.selectable_value(&mut w.probe_role, r, r.purpose());
                    }
                });
            if theme::primary_button(ui, "Add Wi-Fi camera").clicked() {
                let name = if w.probe_name.trim().is_empty() {
                    report.host.clone()
                } else {
                    w.probe_name.trim().to_string()
                };
                let kind = if cand.protocol == WifiCamProtocol::Generalplus {
                    CameraKind::ActionCam {
                        address: if report.host.is_empty() {
                            ACTIONCAM_ADDRESS.into()
                        } else {
                            report.host.clone()
                        },
                        adapter: w.probe_adapter.clone(),
                        exposure: None,
                    }
                } else {
                    CameraKind::WifiCam {
                        url: cand.url.clone(),
                        protocol: cand.protocol,
                        adapter: w.probe_adapter.clone(),
                        wakeup_url: cand.wakeup_url.clone(),
                        username: None,
                    }
                };
                crate::editor::panels::steps::smart_home_calls::camera_typed(
                    ui.ctx(),
                    editor,
                    &kind,
                );
                camera_slots::add_slot_for_role(editor, &name, kind, w.probe_role);
                w.probe_report = None;
                w.probe_preview_tex = None;
                w.joined = None;
            }
        });
}

fn render_probe_failure(ui: &mut egui::Ui, w: &mut WifiUi, report: &ProbeReport) {
    egui::Frame::new()
        .fill(theme::RAISED)
        .stroke(Stroke::new(1.0, theme::WARNING))
        .corner_radius(egui::CornerRadius::same(8))
        .inner_margin(egui::Margin::same(8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new("Camera didn't expose a standard stream")
                    .family(theme::strong_family())
                    .color(theme::WARNING),
            );
            let open: Vec<_> = report
                .port_checks
                .iter()
                .filter(|c| c.state == PortState::Open)
                .collect();
            if !open.is_empty() {
                for chk in open {
                    ui.label(RichText::new(format!("Port {}: {}", chk.port, chk.note)).small());
                }
            }
            ui.add(egui::Label::new(RichText::new(&report.advice).small()).wrap());
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                let now = ui.input(|i| i.time);
                let copied = w.copied_report_until.is_some_and(|until| now < until);
                let copy_label = if copied {
                    "Copied!"
                } else {
                    "Copy probe report"
                };
                if ui
                    .add(egui::Button::new(copy_label).min_size(egui::vec2(0.0, theme::TARGET)))
                    .clicked()
                {
                    ui.ctx().copy_text(report.diagnostic_text.clone());
                    w.copied_report_until = Some(now + 2.0);
                }
                if ui
                    .add(
                        egui::Button::new("Enter custom RTSP/HTTP URL manually")
                            .min_size(egui::vec2(0.0, theme::TARGET)),
                    )
                    .clicked()
                {
                    w.tab = WifiSetupTab::Network;
                    if report.needs_auth {
                        w.net_url = format!("http://{}/", report.host);
                    } else {
                        w.net_url = format!("rtsp://{}/", report.host);
                    }
                    w.net_adapter.clone_from(&w.probe_adapter);
                }
            });
            ui.add(
                egui::Label::new(
                    RichText::new(
                        "Tip: Plug the camera in via USB PC-Cam/Webcam mode (if supported) or \
                         use your phone via Use my phone above.",
                    )
                    .weak()
                    .small(),
                )
                .wrap(),
            );
        });
}
