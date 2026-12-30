//! Guided Wi-Fi camera setup in Rig and the Calibration Studio:
//! - Tab 1 ("Camera hotspot (Wi-Fi)"): detects already-connected camera hotspots, scans all
//!   nearby Wi-Fi networks (grouped into Likely cameras + filterable Other nearby Wi-Fi),
//!   guides adapter choice & safety confirmations, accepts WPA2 passwords (with 1-click
//!   `12345678`), and auto-probes the camera gateway with a 1-frame live preview.
//! - Tab 2 ("Network camera / URL"): ONVIF LAN discovery, manual RTSP/HTTP/MJPEG URL entry,
//!   a username and password, IP probing, and 1-frame stream testing.

#[path = "camera_wifi_hotspot.rs"]
mod hotspot;
#[path = "camera_wifi_netcam.rs"]
mod netcam;

use super::super::super::Editor;
use super::camera::CamerasUiState;
use eframe::egui::{self, Color32, RichText};
use lumap_core::project::{redact_url, CameraKind, CameraRole, WifiCamProtocol};
use lumap_sources::live_input::actioncam_wifi::{self as wifi, WifiAdapter, WifiNetwork};
use lumap_sources::live_input::camera::netcam_discover::DEFAULT_DISCOVERY_WINDOW;
use lumap_sources::live_input::camera::{
    discover_lan_cameras, discover_lan_cameras_on_interfaces, probe_camera, probe_remembered,
    CameraCredentials, DiscoveredLanCamera, ProbePreview, ProbeReport,
};
use std::net::Ipv4Addr;
use std::sync::{Arc, Mutex};

/// Result of scanning local Wi-Fi adapters and nearby networks.
pub type Found = Result<(Vec<WifiAdapter>, Vec<WifiNetwork>), String>;

/// Active tab inside the `Wi-Fi cameras` collapsible section.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WifiSetupTab {
    /// Camera creates its own Wi-Fi hotspot (`ZC_M11_*`, `ActionCam_*`, etc.).
    #[default]
    Hotspot,
    /// IP / ONVIF camera on the router/LAN, phone IP camera app, or direct stream URL.
    Network,
}

type CameraProbe =
    fn(&str, Option<Ipv4Addr>, Option<&CameraCredentials>, &mut dyn FnMut(&str)) -> ProbeReport;

/// Which tab started the current background probe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProbeOrigin {
    /// Triggered by Tab 1 after joining or clicking "Detect & connect stream".
    Hotspot,
    /// Triggered by Tab 2 "Auto-probe IP" or "Test stream".
    Network,
}

/// System or test-injected Wi-Fi, probe, and LAN discovery operations.
#[derive(Clone, Copy)]
pub struct WifiTools {
    /// Lists local Wi-Fi adapters and all visible nearby networks.
    pub find: fn() -> Found,
    /// Lists local Wi-Fi adapters for the already-connected fast path.
    pub list_adapters: fn() -> Result<Vec<WifiAdapter>, String>,
    /// Joins `ssid` on `adapter` with an optional WPA2 password.
    pub join: fn(&str, &str, Option<&str>) -> Result<String, String>,
    /// Probes an IP/hostname or stream URL and returns a redaction-safe report.
    pub probe: CameraProbe,
    /// Probes the address of a camera of this scope with the password this computer remembers
    /// for it, and no other port.
    pub probe_remembered: fn(u64, &str, Option<Ipv4Addr>) -> ProbeReport,
    /// Discovers ONVIF cameras on the local network.
    pub discover_lan: fn(Option<Ipv4Addr>) -> Result<Vec<DiscoveredLanCamera>, String>,
    /// The address of the Wi-Fi adapter with this name now (`netsh` on Windows), asked off
    /// the frame by `Re-test stream`.
    pub adapter_ip: fn(&str) -> Option<Ipv4Addr>,
}

impl std::fmt::Debug for WifiTools {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("WifiTools")
    }
}

impl Default for WifiTools {
    fn default() -> Self {
        Self {
            find: || Ok((wifi::list_adapters()?, wifi::list_all_networks()?)),
            list_adapters: wifi::list_adapters,
            join: wifi::join_network_with_password,
            probe: |target, bind_addr, creds, on_step| {
                probe_camera(target, bind_addr, creds, on_step)
            },
            probe_remembered: |scope, url, bind_addr| {
                probe_remembered(scope, url, bind_addr, |_| {})
            },
            discover_lan: |bind| {
                if let Some(ip) = bind {
                    discover_lan_cameras(Some(ip))
                } else {
                    let lan_ips: Vec<Ipv4Addr> = lumap_control::web::nics::lan_interfaces()
                        .into_iter()
                        .filter(|nic| nic.kind == lumap_control::web::nics::NicKind::Lan)
                        .map(|nic| nic.ip)
                        .collect();
                    if lan_ips.is_empty() {
                        discover_lan_cameras(None)
                    } else {
                        discover_lan_cameras_on_interfaces(&lan_ips, DEFAULT_DISCOVERY_WINDOW, true)
                    }
                }
            },
            adapter_ip: |name| wifi::address_of(name).ok().flatten(),
        }
    }
}

type Pending<T> = Arc<Mutex<Option<T>>>;

#[derive(Debug, Clone)]
pub(super) struct JoinOutcome {
    pub ssid: String,
    pub adapter: String,
    pub had_password: bool,
    pub result: Result<(String, Vec<WifiAdapter>), String>,
}

#[derive(Debug, Clone)]
pub(super) struct ProbeOutcome {
    pub origin: ProbeOrigin,
    pub report: ProbeReport,
}

/// UI state for the `Wi-Fi cameras` setup section.
#[derive(Clone)]
#[allow(clippy::struct_excessive_bools)]
pub struct WifiUi {
    /// System or fake Wi-Fi/probe tools.
    pub tools: WifiTools,
    /// Selected tab (`Hotspot` or `Network`).
    pub tab: WifiSetupTab,
    /// Request to open the collapsible section on the next frame (e.g. from `+ Add camera`).
    pub open_requested: bool,
    /// Cached adapter list for already-connected fast-path detection.
    pub adapters_snapshot: Option<Vec<WifiAdapter>>,
    adapters_checked: bool,
    adapters_checking: Option<Pending<Result<Vec<WifiAdapter>, String>>>,
    /// Last full Wi-Fi scan result.
    pub found: Option<Found>,
    looking: Option<Pending<Found>>,
    /// Explicit adapter name chosen by the user when >= 2 adapters exist.
    pub selected_adapter: Option<String>,
    /// Live filter text inside "Other nearby Wi-Fi".
    pub other_filter: String,
    /// Pending join drawer `(ssid, adapter)` awaiting password or confirmation.
    pub confirm: Option<(String, String)>,
    /// Session-only WPA2 password typed into the join drawer (never persisted or logged).
    pub join_password: String,
    /// Whether the join drawer password is shown in plain text.
    pub show_join_password: bool,
    /// Friendly error or password prompt kept inside the open join drawer.
    pub join_drawer_note: Option<String>,
    joining: Option<Pending<JoinOutcome>>,
    /// Last completed join `(ssid, adapter, result)`.
    pub joined: Option<(String, String, Result<String, String>)>,
    /// Editable gateway/camera IP probed in Tab 1.
    pub probe_target: String,
    /// Adapter name bound to the Tab 1 probe.
    pub probe_adapter: Option<String>,
    /// Local IPv4 bind address for the Tab 1 probe.
    pub probe_bind_addr: Option<Ipv4Addr>,
    /// Editable camera name pre-filled from SSID after probing.
    pub probe_name: String,
    /// Chosen role when adding a probed camera.
    pub probe_role: CameraRole,
    probing: Option<Pending<ProbeOutcome>>,
    probe_steps: Option<Arc<Mutex<Vec<String>>>>,
    /// Last completed probe `(origin, ProbeReport)`.
    pub probe_report: Option<(ProbeOrigin, ProbeReport)>,
    probe_preview_tex: Option<(u64, egui::TextureHandle)>,
    probe_preview_seq: u64,
    copied_report_until: Option<f64>,
    /// Tab 2: ONVIF LAN discovery task & results.
    discovering: Option<Pending<Result<Vec<DiscoveredLanCamera>, String>>>,
    pub lan_cameras: Option<Result<Vec<DiscoveredLanCamera>, String>>,
    /// Tab 2: Manual / discovered camera fields.
    pub net_url: String,
    pub net_protocol: WifiCamProtocol,
    pub net_username: String,
    /// Password for Tab 2 stream auth (never in the show, a settings file or a log).
    pub net_password: String,
    pub show_net_password: bool,
    /// The camera's password is to be remembered in this computer's own password store.
    pub net_remember: bool,
    pub net_adapter: Option<String>,
    pub net_name: String,
    pub net_role: CameraRole,
    pub net_error: Option<String>,
}

impl std::fmt::Debug for WifiUi {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WifiUi")
            .field("tab", &self.tab)
            .field("confirm", &self.confirm)
            .field("probe_target", &self.probe_target)
            .field("net_url", &redact_url(&self.net_url))
            .finish_non_exhaustive()
    }
}

impl Default for WifiUi {
    fn default() -> Self {
        Self {
            tools: WifiTools::default(),
            tab: WifiSetupTab::Hotspot,
            open_requested: false,
            adapters_snapshot: None,
            adapters_checked: false,
            adapters_checking: None,
            found: None,
            looking: None,
            selected_adapter: None,
            other_filter: String::new(),
            confirm: None,
            join_password: String::new(),
            show_join_password: false,
            join_drawer_note: None,
            joining: None,
            joined: None,
            probe_target: String::new(),
            probe_adapter: None,
            probe_bind_addr: None,
            probe_name: String::new(),
            probe_role: CameraRole::SecondView,
            probing: None,
            probe_steps: None,
            probe_report: None,
            probe_preview_tex: None,
            probe_preview_seq: 0,
            copied_report_until: None,
            discovering: None,
            lan_cameras: None,
            net_url: String::new(),
            net_protocol: WifiCamProtocol::Auto,
            net_username: String::new(),
            net_password: String::new(),
            show_net_password: false,
            net_remember: false,
            net_adapter: None,
            net_name: String::new(),
            net_role: CameraRole::SecondView,
            net_error: None,
        }
    }
}

impl WifiUi {
    fn take(&mut self, ctx: &egui::Context) {
        if let Some(res) = self
            .adapters_checking
            .as_ref()
            .and_then(|p| take_pending(p))
        {
            self.adapters_checking = None;
            self.adapters_checked = true;
            if let Ok(adapters) = res {
                self.adapters_snapshot = Some(adapters);
            }
        }
        if let Some(found) = self.looking.as_ref().and_then(|p| take_pending(p)) {
            if let Ok((ref adapters, _)) = found {
                self.adapters_snapshot = Some(adapters.clone());
                self.adapters_checked = true;
            }
            self.found = Some(found);
            self.looking = None;
        }
        if let Some(outcome) = self.joining.as_ref().and_then(|p| take_pending(p)) {
            self.joining = None;
            self.handle_join_outcome(outcome);
        }
        if let Some(outcome) = self.probing.as_ref().and_then(|p| take_pending(p)) {
            self.probing = None;
            self.probe_steps = None;
            self.handle_probe_outcome(ctx, outcome);
        }
        if let Some(lan) = self.discovering.as_ref().and_then(|p| take_pending(p)) {
            self.discovering = None;
            self.lan_cameras = Some(lan);
        }
    }

    fn handle_join_outcome(&mut self, outcome: JoinOutcome) {
        match outcome.result {
            Ok((msg, refreshed)) => {
                self.confirm = None;
                self.join_password.clear();
                self.show_join_password = false;
                self.join_drawer_note = None;
                if !refreshed.is_empty() {
                    self.adapters_snapshot = Some(refreshed.clone());
                    self.adapters_checked = true;
                }
                let adapters = self.adapters_snapshot.as_deref().unwrap_or(&[]);
                let gw = wifi::camera_gateway_for(adapters, &outcome.adapter).map_or_else(
                    || default_gateway_for_ssid(&outcome.ssid),
                    |ip| ip.to_string(),
                );
                let bind = adapters
                    .iter()
                    .find(|a| a.name == outcome.adapter)
                    .and_then(|a| a.ipv4);
                self.probe_target = gw;
                self.probe_adapter = Some(outcome.adapter.clone());
                self.probe_bind_addr = bind;
                self.probe_name.clone_from(&outcome.ssid);
                self.joined = Some((outcome.ssid, outcome.adapter, Ok(msg)));
                self.start_probe(ProbeOrigin::Hotspot, None);
            }
            Err(why) => {
                if self.confirm.is_some() {
                    let note = if outcome.had_password || why.starts_with("Windows did not join ") {
                        why.clone()
                    } else {
                        format!("Needs the Wi-Fi password printed on the camera ({why})")
                    };
                    self.join_drawer_note = Some(note);
                }
                self.joined = Some((outcome.ssid, outcome.adapter, Err(why)));
            }
        }
    }

    fn handle_probe_outcome(&mut self, ctx: &egui::Context, outcome: ProbeOutcome) {
        if let Some(prev) = outcome
            .report
            .working_candidate
            .as_ref()
            .and_then(|c| c.preview.as_ref())
        {
            self.upload_preview(ctx, prev);
        } else {
            self.probe_preview_tex = None;
        }
        if outcome.origin == ProbeOrigin::Network {
            if let Some(cand) = &outcome.report.working_candidate {
                if self.net_name.trim().is_empty() {
                    self.net_name.clone_from(&outcome.report.host);
                }
                if self.net_url.trim().is_empty() || !self.net_url.contains("://") {
                    self.net_url.clone_from(&cand.url);
                }
                if self.net_protocol == WifiCamProtocol::Auto {
                    self.net_protocol = cand.protocol;
                }
            }
        }
        self.probe_report = Some((outcome.origin, outcome.report));
    }

    /// Drops the probe's picture, on screen and in memory: for cameras turned off in lumap.
    pub fn forget_pictures(&mut self) {
        self.probe_preview_tex = None;
        if let Some(c) = self
            .probe_report
            .as_mut()
            .and_then(|(_, r)| r.working_candidate.as_mut())
        {
            c.preview = None;
        }
    }

    fn upload_preview(&mut self, ctx: &egui::Context, prev: &ProbePreview) {
        let (w, h) = (prev.size.0 as usize, prev.size.1 as usize);
        if w == 0 || h == 0 || prev.rgba.len() != w * h * 4 {
            return;
        }
        let img = egui::ColorImage::from_rgba_unmultiplied([w, h], &prev.rgba);
        self.probe_preview_seq += 1;
        let tex = ctx.load_texture(
            format!("lumap-wifi-probe-{}", self.probe_preview_seq),
            img,
            egui::TextureOptions::LINEAR,
        );
        self.probe_preview_tex = Some((self.probe_preview_seq, tex));
    }

    /// Scans adapters and all nearby Wi-Fi networks on a background thread.
    pub fn look(&mut self) {
        let find = self.tools.find;
        self.looking = spawn_work("lumap-wifi-scan", find);
        if self.looking.is_none() {
            self.found = Some(Err("Could not start Wi-Fi scan thread.".into()));
        }
    }

    pub(super) fn refresh_adapters(&mut self) {
        let list = self.tools.list_adapters;
        self.adapters_checking = spawn_work("lumap-wifi-adapters", list);
        if self.adapters_checking.is_none() {
            self.adapters_checked = true;
        }
    }

    pub(super) fn join(&mut self, ssid: &str, adapter: &str, password: Option<&str>) {
        let join = self.tools.join;
        let list = self.tools.list_adapters;
        let s = ssid.to_string();
        let a = adapter.to_string();
        let pass = password.filter(|p| !p.is_empty()).map(str::to_string);
        let had_password = pass.is_some();
        self.confirm = Some((s.clone(), a.clone()));
        self.join_drawer_note = None;
        self.joining = spawn_work("lumap-wifi-join", move || {
            let res = join(&a, &s, pass.as_deref());
            let result = match res {
                Ok(msg) => {
                    let refreshed = list().unwrap_or_default();
                    Ok((msg, refreshed))
                }
                Err(why) => Err(why),
            };
            JoinOutcome {
                ssid: s,
                adapter: a,
                had_password,
                result,
            }
        });
        if self.joining.is_none() {
            self.join_drawer_note = Some("Could not start Wi-Fi join thread.".into());
        }
    }

    pub(super) fn start_probe(&mut self, origin: ProbeOrigin, creds: Option<CameraCredentials>) {
        let target = match origin {
            ProbeOrigin::Hotspot => self.probe_target.trim().to_string(),
            ProbeOrigin::Network => self.net_url.trim().to_string(),
        };
        if target.is_empty() {
            return;
        }
        let bind_addr = match origin {
            ProbeOrigin::Hotspot => self.probe_bind_addr,
            ProbeOrigin::Network => self.adapter_ipv4(self.net_adapter.as_deref()),
        };
        let probe = self.tools.probe;
        let steps: Arc<Mutex<Vec<String>>> = Arc::default();
        let steps_bg = Arc::clone(&steps);
        self.probe_steps = Some(steps);
        self.probe_report = None;
        self.probe_preview_tex = None;
        self.probing = spawn_work("lumap-wifi-probe", move || {
            let mut on_step = |step: &str| {
                if let Ok(mut g) = steps_bg.lock() {
                    if g.last().map(String::as_str) != Some(step) {
                        g.push(step.to_string());
                    }
                }
            };
            let report = probe(&target, bind_addr, creds.as_ref(), &mut on_step);
            ProbeOutcome { origin, report }
        });
        if self.probing.is_none() {
            self.probe_steps = None;
        }
    }

    pub(super) fn discover_lan(&mut self) {
        let discover = self.tools.discover_lan;
        let bind_addr = self.adapter_ipv4(self.net_adapter.as_deref());
        self.discovering = spawn_work("lumap-onvif-discover", move || discover(bind_addr));
        if self.discovering.is_none() {
            self.lan_cameras = Some(Err("Could not start LAN camera discovery thread.".into()));
        }
    }

    pub(super) fn adapter_ipv4(&self, adapter_name: Option<&str>) -> Option<Ipv4Addr> {
        let name = adapter_name?;
        let adapters = self.adapters_snapshot.as_deref()?;
        adapters
            .iter()
            .find(|a| a.name == name)
            .and_then(|a| a.ipv4)
    }

    /// True while any Wi-Fi scan, join, probe, or LAN discovery thread is active.
    pub fn busy(&self) -> bool {
        self.looking.is_some()
            || self.joining.is_some()
            || self.probing.is_some()
            || self.discovering.is_some()
            || self.adapters_checking.is_some()
    }
}

fn take_pending<T>(p: &Mutex<Option<T>>) -> Option<T> {
    p.lock().ok().and_then(|mut g| g.take())
}

fn spawn_work<T: Send + 'static>(
    thread_name: &str,
    work: impl FnOnce() -> T + Send + 'static,
) -> Option<Pending<T>> {
    let slot: Pending<T> = Arc::default();
    let out = Arc::clone(&slot);
    std::thread::Builder::new()
        .name(thread_name.into())
        .spawn(move || {
            let answer = work();
            if let Ok(mut g) = out.lock() {
                *g = Some(answer);
            }
        })
        .ok()?;
    Some(slot)
}

pub(super) fn default_gateway_for_ssid(ssid: &str) -> String {
    if wifi::is_actioncam_ssid(ssid) {
        lumap_core::project::ACTIONCAM_ADDRESS.into()
    } else {
        "192.168.169.1".into()
    }
}

/// Why joining a Wi-Fi network cannot be offered right now, if blocked.
pub fn join_blocked(editor: &Editor) -> Option<&'static str> {
    if editor.show_mode {
        Some("Not while the show is live: joining changes this computer's network.")
    } else if !editor.open_outputs.is_empty() {
        Some("Close the projector windows first: joining changes this computer's network.")
    } else {
        None
    }
}

/// Adapters already claimed by an `ActionCam` or `WifiCam` slot in this show.
pub(super) fn claimed_adapters(editor: &Editor) -> Vec<String> {
    editor
        .project
        .camera
        .views
        .iter()
        .filter_map(|s| match &s.kind {
            CameraKind::ActionCam { adapter, .. } | CameraKind::WifiCam { adapter, .. } => {
                adapter.clone()
            }
            CameraKind::Device { .. } => None,
        })
        .collect()
}

/// Renders the `Wi-Fi cameras (<place>)` collapsing section in Rig or the Calibration Studio.
pub fn section(ui: &mut egui::Ui, editor: &mut Editor, cams: &mut CamerasUiState, place: &str) {
    let w = &mut cams.wifi;
    w.take(ui.ctx());
    if w.busy() {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(80));
    }

    let header_id = ui.make_persistent_id(("lumap-wifi-cameras-section", place));
    let mut state = egui::collapsing_header::CollapsingState::load_with_default_open(
        ui.ctx(),
        header_id,
        false,
    );
    if std::mem::take(&mut w.open_requested) {
        state.set_open(true);
    }

    let title = format!("Wi-Fi cameras ({place})");
    let header_resp = crate::theme::section_line(ui, &title, state.is_open());
    if header_resp.clicked() {
        state.toggle(ui);
    }
    state.show_body_indented(&header_resp, ui, |ui| {
        if !w.adapters_checked && w.adapters_checking.is_none() {
            w.refresh_adapters();
        }
        ui.add(
            egui::Label::new(
                RichText::new(
                    "Connect Wi-Fi body cameras, action cameras, RTSP/ONVIF IP cameras, and \
                     phone IP camera apps. Nothing joins a Wi-Fi network until you click.",
                )
                .weak()
                .small(),
            )
            .wrap(),
        );
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            for (tab, label) in [
                (WifiSetupTab::Hotspot, "Camera hotspot (Wi-Fi)"),
                (WifiSetupTab::Network, "Network camera / URL"),
            ] {
                if crate::theme::choice(ui, w.tab == tab, label).clicked() {
                    w.tab = tab;
                }
            }
        });
        ui.add_space(6.0);
        match w.tab {
            WifiSetupTab::Hotspot => hotspot::render(ui, editor, w, place),
            WifiSetupTab::Network => netcam::render(ui, editor, w),
        }
    });
}

/// Renders the shared 1-frame `ProbePreview` thumbnail when available.
pub(super) fn render_probe_preview(ui: &mut egui::Ui, w: &WifiUi, name: &str) {
    let Some((_, tex)) = &w.probe_preview_tex else {
        return;
    };
    let size = tex.size_vec2();
    let max_w = ui.available_width().min(220.0);
    let h = (max_w * size.y / size.x.max(1.0)).max(1.0);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(max_w, h), egui::Sense::hover());
    let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
    ui.painter().image(tex.id(), rect, uv, Color32::WHITE);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, name));
}
