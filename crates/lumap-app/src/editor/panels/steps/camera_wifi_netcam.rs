//! Tab 2 of `Wi-Fi cameras`: "Network camera / URL" - ONVIF LAN discovery,
//! manual RTSP/HTTP/MJPEG URL entry, a username and password, optional Wi-Fi adapter bind,
//! IP auto-probe, 1-frame stream test preview, and Add camera.

use super::super::smart_home_calls::is_a_person;
use super::{render_probe_preview, ProbeOrigin, WifiUi};
use crate::editor::panels::steps::camera_password::{self, REMEMBER};
use crate::editor::panels::steps::camera_slots;
use crate::editor::panels::steps::camera_slots::parse_inline_creds;
use crate::editor::Editor;
use crate::theme::{self, PillTone};
use eframe::egui::{self, Color32, RichText, Stroke};
use lumap_core::project::{
    redact_url, strip_url_credentials, CameraKind, CameraRole, WifiCamProtocol, ACTIONCAM_ADDRESS,
};
use lumap_sources::live_input::camera::{
    place_of, set_stream_credentials, CameraCredentials, DiscoveredLanCamera, PortState,
    ProbeReport,
};

fn net_protocol_label(protocol: WifiCamProtocol) -> &'static str {
    match protocol {
        WifiCamProtocol::Generalplus => "Generalplus ActionCam",
        other => other.label(),
    }
}

fn current_creds(w: &WifiUi) -> Option<CameraCredentials> {
    let user = w.net_username.trim();
    let pass = w.net_password.as_str();
    if user.is_empty() && pass.is_empty() {
        None
    } else {
        Some(CameraCredentials {
            username: user.to_string(),
            password: pass.to_string(),
        })
    }
}

pub(super) fn render(ui: &mut egui::Ui, editor: &mut Editor, w: &mut WifiUi) {
    render_lan_discovery(ui, w);
    ui.add_space(6.0);
    render_url_form(ui, editor, w);
    render_network_probe_result(ui, w);
}

fn render_lan_discovery(ui: &mut egui::Ui, w: &mut WifiUi) {
    let find_label = if w.discovering.is_some() {
        "Searching network..."
    } else {
        "Find cameras on this network"
    };
    if ui
        .add_enabled(
            !w.busy(),
            egui::Button::new(find_label).min_size(egui::vec2(0.0, theme::TARGET)),
        )
        .on_hover_text("Discover ONVIF IP cameras on your local network")
        .on_disabled_hover_text("Busy with network operation")
        .clicked()
    {
        w.discover_lan();
    }

    if w.discovering.is_some() {
        ui.label(
            RichText::new("Looking for ONVIF cameras on this network...")
                .weak()
                .small(),
        );
        return;
    }

    match w.lan_cameras.clone() {
        None => {}
        Some(Err(why)) => {
            ui.add(egui::Label::new(RichText::new(why).color(theme::LIVE).small()).wrap());
        }
        Some(Ok(cams)) if cams.is_empty() => {
            ui.label(
                RichText::new(
                    "No ONVIF cameras answered. Enter the camera's IP or stream URL below.",
                )
                .weak()
                .small(),
            );
        }
        Some(Ok(cams)) => {
            for cam in &cams {
                discovered_row(ui, w, cam);
            }
        }
    }
}

fn discovered_row(ui: &mut egui::Ui, w: &mut WifiUi, cam: &DiscoveredLanCamera) {
    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.strong(&cam.name);
            ui.label(RichText::new(&cam.host).weak().small());
            if cam.needs_auth {
                theme::pill_tone(ui, "Needs login", PillTone::Warning);
            }
        });
        if let Some(url) = &cam.stream_url {
            ui.label(RichText::new(redact_url(url)).weak().small());
        }
        ui.horizontal_wrapped(|ui| {
            if ui
                .add(egui::Button::new("Use this").min_size(egui::vec2(0.0, theme::TARGET)))
                .clicked()
            {
                apply_discovered_camera(w, cam);
            }
            if ui
                .add_enabled(
                    !w.busy(),
                    egui::Button::new("Test").min_size(egui::vec2(0.0, theme::TARGET)),
                )
                .on_disabled_hover_text("Wait for the current camera operation to finish.")
                .clicked()
            {
                apply_discovered_camera(w, cam);
                let creds = current_creds(w);
                w.start_probe(ProbeOrigin::Network, creds);
            }
        });
    });
}

fn apply_discovered_camera(w: &mut WifiUi, cam: &DiscoveredLanCamera) {
    let url = cam.stream_url.clone().unwrap_or_else(|| cam.host.clone());
    let before = w.net_url.trim();
    let place = place_of(&url);
    let same =
        before == url || before == cam.host || (place.is_some() && place_of(before) == place);
    if !before.is_empty() && !same {
        // What was typed for another camera is not for one that made itself known just now.
        w.net_password.clear();
        w.show_net_password = false;
        w.net_remember = false;
    }
    w.net_url = url;
    w.net_name.clone_from(&cam.name);
    w.net_protocol = if cam.stream_url.is_some() {
        WifiCamProtocol::Rtsp
    } else {
        WifiCamProtocol::Auto
    };
    w.net_error = cam.needs_auth.then(|| {
        "ONVIF camera asked for a username and password. Enter them below, then click Test stream."
            .to_string()
    });
}

#[allow(clippy::too_many_lines)]
fn render_url_form(ui: &mut egui::Ui, editor: &mut Editor, w: &mut WifiUi) {
    ui.horizontal_wrapped(|ui| {
        let lbl = ui.label("Stream URL");
        ui.add(
            egui::TextEdit::singleline(&mut w.net_url)
                .desired_width(240.0)
                .hint_text("rtsp://192.168.1.50:554/stream1 or http://192.168.1.25:8080/video"),
        )
        .labelled_by(lbl.id);
    });

    egui::ComboBox::from_label("Protocol")
        .selected_text(net_protocol_label(w.net_protocol))
        .show_ui(ui, |ui| {
            for proto in WifiCamProtocol::ALL {
                ui.selectable_value(&mut w.net_protocol, proto, net_protocol_label(proto));
            }
        });

    ui.horizontal_wrapped(|ui| {
        let ulbl = ui.label("Username");
        ui.add(
            egui::TextEdit::singleline(&mut w.net_username)
                .desired_width(110.0)
                .hint_text("Optional"),
        )
        .labelled_by(ulbl.id);
        camera_password::password_box(
            ui,
            &mut w.net_password,
            &mut w.show_net_password,
            ("Password", "Optional", "camera password"),
        );
    });
    let known = editor.camera_password(w.net_url.trim()).remembered;
    if known {
        ui.label(
            RichText::new(
                "This computer remembers the password for this address. Type another only if it \
                 has changed.",
            )
            .weak()
            .small(),
        );
    } else {
        let typed = !w.net_password.is_empty()
            || parse_inline_creds(&w.net_url).is_some_and(|c| !c.password.is_empty());
        // A tick is for the password it was set beside, not for the next one.
        w.net_remember &= typed;
        camera_password::remember_tick(ui, &mut w.net_remember, typed, REMEMBER);
        ui.label(
            RichText::new(
                "A password is never in the show. Unticked, lumap forgets it when it closes.",
            )
            .weak()
            .small(),
        );
        if lumap_core::project::looks_like_login_in_url(&w.net_url) {
            ui.label(
                RichText::new(
                    "Warning: this address still looks as if it holds a login. That part is saved \
                     in the show file; type the password in its own box instead.",
                )
                .small()
                .color(theme::LIVE),
            );
        }
    }

    if let Some(adapters) = w.adapters_snapshot.as_ref().filter(|a| !a.is_empty()) {
        let selected_label = w
            .net_adapter
            .clone()
            .unwrap_or_else(|| "Automatic (default route)".to_string());
        egui::ComboBox::from_label("Wi-Fi adapter")
            .selected_text(selected_label)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut w.net_adapter, None, "Automatic (default route)");
                for a in adapters {
                    ui.selectable_value(&mut w.net_adapter, Some(a.name.clone()), &a.name);
                }
            });
    }

    ui.horizontal_wrapped(|ui| {
        let nlbl = ui.label("Camera name");
        ui.add(
            egui::TextEdit::singleline(&mut w.net_name)
                .desired_width(150.0)
                .hint_text("Wi-Fi camera"),
        )
        .labelled_by(nlbl.id);
    });

    egui::ComboBox::from_label("Role")
        .selected_text(w.net_role.label())
        .show_ui(ui, |ui| {
            for r in CameraRole::ALL {
                ui.selectable_value(&mut w.net_role, r, r.purpose());
            }
        });

    if let Some(err) = &w.net_error {
        ui.add(egui::Label::new(RichText::new(err).color(theme::LIVE).small()).wrap());
    }

    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        let has_target = !w.net_url.trim().is_empty();
        if ui
            .add_enabled(
                !w.busy() && has_target,
                egui::Button::new("Auto-probe IP").min_size(egui::vec2(0.0, theme::TARGET)),
            )
            .on_hover_text("Scan common camera ports and stream paths on this IP or host")
            .on_disabled_hover_text("Enter an IP address or stream URL first")
            .clicked()
        {
            w.net_error = None;
            let creds = current_creds(w);
            w.start_probe(ProbeOrigin::Network, creds);
        }
        if ui
            .add_enabled(
                !w.busy() && has_target,
                egui::Button::new("Test stream").min_size(egui::vec2(0.0, theme::TARGET)),
            )
            .on_hover_text("Test the stream URL and capture a 1-frame preview")
            .on_disabled_hover_text("Enter a stream URL first")
            .clicked()
        {
            w.net_error = None;
            let creds = current_creds(w);
            w.start_probe(ProbeOrigin::Network, creds);
        }
        let can_add = has_target || w.net_protocol == WifiCamProtocol::Generalplus;
        if ui
            .add_enabled(
                can_add,
                egui::Button::new("Add camera")
                    .fill(theme::SIGNAL)
                    .min_size(egui::vec2(0.0, theme::TARGET)),
            )
            .on_disabled_hover_text("Enter a stream URL first")
            .clicked()
        {
            add_network_camera(ui.ctx(), editor, w);
        }
    });
}

fn add_network_camera(ctx: &egui::Context, editor: &mut Editor, w: &mut WifiUi) {
    let raw = w.net_url.trim();
    if raw.is_empty() && w.net_protocol != WifiCamProtocol::Generalplus {
        w.net_error = Some("Enter a stream URL or IP address first.".into());
        return;
    }

    // What was typed in the address itself counts where the two boxes were left empty.
    let creds = current_creds(w).or_else(|| parse_inline_creds(raw));
    let (kind, fallback_name) =
        if w.net_protocol == WifiCamProtocol::Generalplus && !raw.contains("://") {
            let addr = if raw.is_empty() {
                ACTIONCAM_ADDRESS.to_string()
            } else {
                raw.to_string()
            };
            (
                CameraKind::ActionCam {
                    address: addr.clone(),
                    adapter: w.net_adapter.clone(),
                    exposure: None,
                },
                addr,
            )
        } else {
            let clean_url = strip_url_credentials(raw);
            let wakeup_url = w
                .probe_report
                .as_ref()
                .and_then(|(_, r)| r.working_candidate.as_ref())
                .filter(|c| c.url == clean_url)
                .and_then(|c| c.wakeup_url.clone());
            let username = creds
                .as_ref()
                .map(|c| c.username.clone())
                .filter(|u| !u.is_empty());
            (
                CameraKind::WifiCam {
                    url: clean_url.clone(),
                    protocol: w.net_protocol,
                    adapter: w.net_adapter.clone(),
                    wakeup_url,
                    username,
                },
                clean_url,
            )
        };

    let name = if w.net_name.trim().is_empty() {
        fallback_name
    } else {
        w.net_name.trim().to_string()
    };
    crate::editor::panels::steps::smart_home_calls::camera_typed(ctx, editor, &kind);
    if let Some(creds) = creds {
        let key = kind.stream_key();
        let takes_one = matches!(&kind, CameraKind::WifiCam { protocol, .. }
            if *protocol != WifiCamProtocol::Generalplus);
        // A second camera at an address goes on with what is remembered for it.
        let remember = w.net_remember || editor.camera_password(&key).remembered;
        if is_a_person(ctx) && takes_one && !creds.password.is_empty() {
            editor.type_camera_password(&key, &name, creds, remember);
        } else {
            set_stream_credentials(&key, creds.clone());
            set_stream_credentials(kind.device_name(), creds);
        }
    }
    camera_slots::add_slot_for_role(editor, &name, kind, w.net_role);
    w.net_password.clear();
    w.show_net_password = false;
    w.net_remember = false;
    w.net_error = None;
    w.probe_report = None;
    w.probe_preview_tex = None;
}

fn render_network_probe_result(ui: &mut egui::Ui, w: &mut WifiUi) {
    if w.probing.is_some() {
        ui.add_space(4.0);
        ui.label(
            RichText::new("Testing stream...")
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

    let Some((ProbeOrigin::Network, report)) = w.probe_report.clone() else {
        return;
    };
    ui.add_space(4.0);
    if let Some(cand) = &report.working_candidate {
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
                    ui.label(RichText::new(&cand.summary).small());
                });
                ui.label(RichText::new(redact_url(&cand.url)).weak().small());
                render_probe_preview(ui, w, "Tested stream preview");
            });
    } else {
        render_network_failure(ui, w, &report);
    }
}

fn render_network_failure(ui: &mut egui::Ui, w: &mut WifiUi, report: &ProbeReport) {
    egui::Frame::new()
        .fill(theme::RAISED)
        .stroke(Stroke::new(1.0, theme::WARNING))
        .corner_radius(egui::CornerRadius::same(8))
        .inner_margin(egui::Margin::same(8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new("Stream check did not succeed")
                    .family(theme::strong_family())
                    .color(theme::WARNING),
            );
            for chk in report
                .port_checks
                .iter()
                .filter(|c| c.state == PortState::Open)
            {
                ui.label(RichText::new(format!("Port {}: {}", chk.port, chk.note)).small());
            }
            ui.add(egui::Label::new(RichText::new(&report.advice).small()).wrap());
            let now = ui.input(|i| i.time);
            let copied = w.copied_report_until.is_some_and(|until| now < until);
            if ui
                .add(
                    egui::Button::new(if copied {
                        "Copied!"
                    } else {
                        "Copy probe report"
                    })
                    .min_size(egui::vec2(0.0, theme::TARGET)),
                )
                .clicked()
            {
                ui.ctx().copy_text(report.diagnostic_text.clone());
                w.copied_report_until = Some(now + 2.0);
            }
        });
}
