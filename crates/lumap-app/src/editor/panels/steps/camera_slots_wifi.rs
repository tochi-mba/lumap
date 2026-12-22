//! Inline Wi-Fi camera badge, redacted URL/adapter metadata, and `Edit / Re-test` sheet
//! for `CameraKind::WifiCam` slots in `camera_slots.rs` and `camera.rs`.

use crate::editor::camera::CameraHub;
use crate::editor::panels::steps::camera_password::{self, REMEMBER};
use crate::editor::panels::steps::camera_wifi::WifiTools;
use crate::editor::panels::steps::smart_home_calls::is_a_person;
use crate::editor::panels::PanelState;
use crate::editor::web_page_ui::refuse_all_but_a_person;
use crate::editor::Editor;
use crate::theme::{self, PillTone};
use eframe::egui::{self, Color32, RichText};
use lumap_core::project::{
    redact_url, strip_url_credentials, CameraKind, CameraRole, CameraSlot, WifiCamProtocol,
};
use lumap_session::state::private_here::Say;
use lumap_sources::live_input::camera::{
    get_stream_credentials, place_of, set_stream_credentials, stream_metadata, CameraCredentials,
    ProbeReport,
};
use std::net::Ipv4Addr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// Inline edit & re-test state for a `CameraKind::WifiCam` slot row.
#[derive(Clone)]
pub struct WifiSlotEdit {
    /// Slot id being edited.
    pub slot_id: String,
    /// Editable stream URL (without embedded password).
    pub url: String,
    /// Protocol hint.
    pub protocol: WifiCamProtocol,
    /// Optional Wi-Fi adapter name or local IPv4 bind.
    pub adapter: String,
    /// Optional username.
    pub username: String,
    /// Another password for it. The one lumap has is never put here.
    pub password: String,
    /// What is typed here is to be remembered in this computer's own password store.
    pub remember: bool,
    /// Where the camera is now, for the password lumap has: it is for no other place.
    place: Option<String>,
    /// This computer remembers its password.
    remembered: bool,
    /// The password typed for it in this session.
    held: Option<CameraCredentials>,
    /// Whether the password field is unmasked.
    pub show_password: bool,
    testing: Option<Arc<Mutex<Option<ProbeReport>>>>,
    test_report: Option<ProbeReport>,
    test_tex: Option<(u64, egui::TextureHandle)>,
    test_seq: u64,
}

impl std::fmt::Debug for WifiSlotEdit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WifiSlotEdit")
            .field("slot_id", &self.slot_id)
            .field("url", &redact_url(&self.url))
            .field("protocol", &self.protocol)
            .finish_non_exhaustive()
    }
}

impl WifiSlotEdit {
    fn from_slot(slot: &CameraSlot, editor: &Editor) -> Option<Self> {
        let CameraKind::WifiCam {
            url,
            protocol,
            adapter,
            username,
            ..
        } = &slot.kind
        else {
            return None;
        };
        let creds = get_stream_credentials(&slot.hub_key()).or_else(|| get_stream_credentials(url));
        let remembered = editor.camera_password(&slot.hub_key()).remembered;
        Some(Self {
            slot_id: slot.id.clone(),
            url: redact_url(url),
            protocol: *protocol,
            adapter: adapter.clone().unwrap_or_default(),
            username: username
                .clone()
                .or_else(|| creds.as_ref().map(|c| c.username.clone()))
                .unwrap_or_default(),
            password: String::new(),
            remember: remembered,
            place: place_of(url),
            remembered,
            held: creds.filter(|c| !c.password.is_empty()),
            show_password: false,
            testing: None,
            test_report: None,
            test_tex: None,
            test_seq: 0,
        })
    }

    /// True while the address is still where the password lumap has belongs.
    fn same_place(&self) -> bool {
        self.place.is_some() && place_of(self.url.trim()) == self.place
    }

    /// What goes with the camera from this session: what is typed here, or what was typed
    /// before when the camera is still at the same place.
    fn for_now(&self) -> Option<CameraCredentials> {
        // One written in the address counts where the box was left empty.
        let inline = parse_inline_creds(&self.url).filter(|c| !c.password.is_empty());
        if self.password.is_empty() && inline.is_some() {
            return inline;
        }
        let username = self.username.trim().to_string();
        let before = self.held.as_ref().filter(|_| self.same_place());
        let password = match before {
            Some(held) if self.password.is_empty() => held.password.clone(),
            _ => self.password.clone(),
        };
        (!username.is_empty() || !password.is_empty())
            .then_some(CameraCredentials { username, password })
    }

    /// The camera has only what this computer remembers for it.
    fn as_remembered(&self) -> bool {
        let inline = parse_inline_creds(&self.url).is_some_and(|c| !c.password.is_empty());
        let typed = inline || !self.password.is_empty() || self.held.is_some();
        self.remembered && !typed && self.same_place()
    }

    /// What the empty password box says.
    fn hint(&self) -> &'static str {
        match (self.same_place(), self.remembered, self.held.is_some()) {
            (true, true, _) => "Remembered",
            (true, false, true) => "In use",
            _ => "Optional",
        }
    }

    /// Drops the re-test's picture, on screen and in memory: for cameras turned off in lumap.
    pub fn forget_pictures(&mut self) {
        self.test_tex = None;
        if let Some(c) = self
            .test_report
            .as_mut()
            .and_then(|r| r.working_candidate.as_mut())
        {
            c.preview = None;
        }
    }

    fn poll(&mut self, ctx: &egui::Context) {
        let Some(pending) = &self.testing else {
            return;
        };
        ctx.request_repaint_after(std::time::Duration::from_millis(80));
        let done = pending.lock().ok().and_then(|mut g| g.take());
        let Some(report) = done else {
            return;
        };
        self.testing = None;
        self.test_tex = None;
        if let Some(prev) = report
            .working_candidate
            .as_ref()
            .and_then(|c| c.preview.as_ref())
        {
            let (w, h) = (prev.size.0 as usize, prev.size.1 as usize);
            if w > 0 && h > 0 && prev.rgba.len() == w * h * 4 {
                let img = egui::ColorImage::from_rgba_unmultiplied([w, h], &prev.rgba);
                self.test_seq += 1;
                let tex = ctx.load_texture(
                    format!("lumap-slot-retest-{}-{}", self.slot_id, self.test_seq),
                    img,
                    egui::TextureOptions::LINEAR,
                );
                self.test_tex = Some((self.test_seq, tex));
            }
        }
        self.test_report = Some(report);
    }

    /// Starts the re-test on a thread of its own: the adapter's address (`netsh` on Windows,
    /// stopped after a few seconds) and the probe (its own few seconds) never hold up a frame.
    /// Nothing starts while another re-test still runs (`running`).
    fn start_test(&mut self, tools: WifiTools, scope: u64, running: &Arc<AtomicBool>) {
        let url = self.url.trim().to_string();
        if url.is_empty() || self.testing.is_some() || running.swap(true, Ordering::SeqCst) {
            return;
        }
        let adapter = self.adapter.trim().to_string();
        let creds = self.for_now();
        let as_remembered = self.as_remembered();
        let slot: Arc<Mutex<Option<ProbeReport>>> = Arc::default();
        let out = Arc::clone(&slot);
        let done = Arc::clone(running);
        self.test_report = None;
        self.test_tex = None;
        self.testing = Some(slot);
        let spawned = std::thread::Builder::new()
            .name("lumap-wifi-slot-retest".into())
            .spawn(move || {
                let bind_addr = resolve_adapter_ip(&adapter, tools.adapter_ip);
                let report = if as_remembered {
                    (tools.probe_remembered)(scope, &url, bind_addr)
                } else {
                    (tools.probe)(&url, bind_addr, creds.as_ref(), &mut |_| {})
                };
                if let Ok(mut g) = out.lock() {
                    *g = Some(report);
                }
                done.store(false, Ordering::SeqCst);
            });
        if spawned.is_err() {
            self.testing = None;
            running.store(false, Ordering::SeqCst);
        }
    }
}

/// The address to bind the probe to: an address typed as it is, an adapter's name looked up
/// with `lookup`, nothing when none was given.
fn resolve_adapter_ip(adapter: &str, lookup: fn(&str) -> Option<Ipv4Addr>) -> Option<Ipv4Addr> {
    if adapter.is_empty() {
        return None;
    }
    if let Ok(ip) = adapter.parse::<Ipv4Addr>() {
        return Some(ip);
    }
    lookup(adapter)
}

/// Renders the protocol/resolution pill and adapter/IP line for a Main-role `WifiCam` on the
/// Rig Camera card.
pub fn main_wifi_status_row(ui: &mut egui::Ui, editor: &Editor, device: &str) {
    let Some(slot) = editor
        .project
        .camera
        .views
        .iter()
        .find(|v| v.role == CameraRole::Main)
    else {
        return;
    };
    let CameraKind::WifiCam {
        url,
        protocol,
        adapter,
        ..
    } = &slot.kind
    else {
        return;
    };
    ui.horizontal_wrapped(|ui| {
        let badge =
            stream_metadata(device).map_or_else(|| protocol.label().to_string(), |m| m.badge());
        theme::pill_tone(ui, &format!("Wi-Fi camera - {badge}"), PillTone::Info);
        ui.label(RichText::new(redact_url(url)).weak().small());
        if let Some(ad) = adapter.as_deref().filter(|s| !s.is_empty()) {
            ui.label(RichText::new(format!("via {ad}")).weak().small());
        }
    });
}

/// Renders the crisp `Wi-Fi camera - <protocol/resolution>` badge on an extra camera row.
pub(super) fn wifi_cam_badge(ui: &mut egui::Ui, slot: &CameraSlot) {
    let CameraKind::WifiCam { protocol, .. } = &slot.kind else {
        return;
    };
    let badge = stream_metadata(&slot.hub_key())
        .map_or_else(|| protocol.label().to_string(), |m| m.badge());
    theme::pill_tone(ui, &format!("Wi-Fi camera - {badge}"), PillTone::Info);
}

/// Renders the redacted URL and adapter/IP status line on a `WifiCam` slot row.
pub(super) fn wifi_cam_meta_row(ui: &mut egui::Ui, slot: &CameraSlot) {
    let CameraKind::WifiCam { url, adapter, .. } = &slot.kind else {
        return;
    };
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(redact_url(url)).weak().small());
        if let Some(ad) = adapter.as_deref().filter(|s| !s.is_empty()) {
            ui.label(RichText::new(format!("(via {ad})")).weak().small());
        }
    });
}

/// Renders the `"Edit / Re-test"` toggle button and inline edit drawer for a `WifiCam` slot.
#[allow(clippy::too_many_lines)]
pub(super) fn edit_retest_row(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    hub: &mut CameraHub,
    state: &mut PanelState,
    slot: &CameraSlot,
) {
    if !matches!(slot.kind, CameraKind::WifiCam { .. }) {
        return;
    }
    let is_editing = state
        .cameras_ui
        .editing_wifi
        .as_ref()
        .is_some_and(|e| e.slot_id == slot.id);

    let btn = ui
        .add(
            egui::Button::new(if is_editing {
                "Close edit"
            } else {
                "Edit / Re-test"
            })
            .min_size(egui::vec2(0.0, theme::TARGET)),
        )
        .on_hover_text("Edit stream URL, protocol, adapter, or credentials and re-test");
    btn.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::Role::Button,
            true,
            format!("Edit or re-test {}", slot.name),
        )
    });
    if btn.clicked() {
        if is_editing {
            state.cameras_ui.editing_wifi = None;
        } else {
            state.cameras_ui.editing_wifi = WifiSlotEdit::from_slot(slot, editor);
        }
        return;
    }

    if !is_editing {
        return;
    }

    // A re-test calls the show's address: a person's press is a yes to that, the lab's or a
    // phone's is not.
    let key = slot.hub_key();
    let allowed = editor.camera_say(&key) == Some(Say::Yes);
    // Nor do those send a password again that the camera refused.
    let allowed = allowed && !editor.camera_password(&key).refused;
    let tools = state.cameras_ui.wifi.tools;
    let scope = editor.cameras.scope();
    let running = Arc::clone(&state.cameras_ui.retest_running);
    let Some(edit) = &mut state.cameras_ui.editing_wifi else {
        return;
    };
    edit.poll(ui.ctx());
    let testing = edit.testing.is_some() || running.load(Ordering::SeqCst);

    let mut close_after = false;
    let mut save_clicked = false;
    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            let lbl = ui.label("Stream URL");
            ui.add(egui::TextEdit::singleline(&mut edit.url).desired_width(210.0))
                .labelled_by(lbl.id);
        });
        egui::ComboBox::from_id_salt(("lumap-edit-wifi-proto", &slot.id))
            .selected_text(edit.protocol.label())
            .show_ui(ui, |ui| {
                for p in WifiCamProtocol::ALL {
                    ui.selectable_value(&mut edit.protocol, p, p.label());
                }
            });
        ui.horizontal_wrapped(|ui| {
            let lbl = ui.label("Adapter / IP");
            ui.add(
                egui::TextEdit::singleline(&mut edit.adapter)
                    .desired_width(130.0)
                    .hint_text("Optional"),
            )
            .labelled_by(lbl.id);
        });
        ui.horizontal_wrapped(|ui| {
            let ulbl = ui.label("Username");
            ui.add(
                egui::TextEdit::singleline(&mut edit.username)
                    .desired_width(100.0)
                    .hint_text("Optional"),
            )
            .labelled_by(ulbl.id);
            let hint = edit.hint();
            camera_password::password_box(
                ui,
                &mut edit.password,
                &mut edit.show_password,
                ("Password", hint, "this camera's password"),
            );
        });
        let typed = !edit.password.is_empty();
        camera_password::remember_tick(ui, &mut edit.remember, typed, REMEMBER);
        let why = if !edit.same_place() && (edit.remembered || edit.held.is_some()) {
            "The password lumap has is for the address before. Type it again for this one."
        } else if edit.remembered {
            "Leave the password empty to go on with the one this computer remembers. A new \
             username needs its password typed too."
        } else if edit.held.is_some() {
            "Leave the password empty to go on with the one typed before."
        } else {
            "A password is never in the show. Unticked, lumap forgets it when it closes."
        };
        ui.add(egui::Label::new(RichText::new(why).weak().small()).wrap());

        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(
                    !testing && !edit.url.trim().is_empty(),
                    egui::Button::new(if testing {
                        "Testing..."
                    } else {
                        "Re-test stream"
                    })
                    .min_size(egui::vec2(0.0, theme::TARGET)),
                )
                .on_disabled_hover_text(
                    "Enter a stream URL and wait for any current test to finish.",
                )
                .clicked()
                && (allowed || !refuse_all_but_a_person(ui.ctx()))
            {
                edit.start_test(tools, scope, &running);
            }
            if theme::primary_button(ui, "Save changes").clicked() {
                save_clicked = true;
            }
            if ui
                .add(egui::Button::new("Cancel").min_size(egui::vec2(0.0, theme::TARGET)))
                .clicked()
            {
                close_after = true;
            }
        });

        if testing {
            ui.label(
                RichText::new("Testing the stream. This takes a few seconds.")
                    .weak()
                    .small(),
            );
        }
        if let Some(report) = &edit.test_report {
            if let Some(cand) = &report.working_candidate {
                ui.label(RichText::new(&cand.summary).color(theme::SIGNAL).small());
                if let Some((_, tex)) = &edit.test_tex {
                    let sz = tex.size_vec2();
                    let w = ui.available_width().min(180.0);
                    let h = (w * sz.y / sz.x.max(1.0)).max(1.0);
                    let (rect, _) = ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::hover());
                    let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
                    ui.painter().image(tex.id(), rect, uv, Color32::WHITE);
                }
            } else {
                ui.add(
                    egui::Label::new(RichText::new(&report.advice).color(theme::WARNING).small())
                        .wrap(),
                );
            }
        }
    });

    if save_clicked {
        if let Some(edit) = state.cameras_ui.editing_wifi.take() {
            apply_wifi_edit(ui.ctx(), editor, hub, slot, edit);
        }
    } else if close_after {
        state.cameras_ui.editing_wifi = None;
    }
}

#[allow(clippy::needless_pass_by_value)]
fn apply_wifi_edit(
    ctx: &egui::Context,
    editor: &mut Editor,
    hub: &mut CameraHub,
    slot: &CameraSlot,
    edit: WifiSlotEdit,
) {
    let old_key = slot.hub_key();
    let clean_url = strip_url_credentials(&edit.url);
    if clean_url.is_empty() {
        return;
    }
    let adapter = (!edit.adapter.trim().is_empty()).then(|| edit.adapter.trim().to_string());
    let username = (!edit.username.trim().is_empty()).then(|| edit.username.trim().to_string());
    let wakeup_url = match &slot.kind {
        CameraKind::WifiCam { wakeup_url, .. } => wakeup_url.clone(),
        _ => None,
    };
    let next_kind = CameraKind::WifiCam {
        url: clean_url.clone(),
        protocol: edit.protocol,
        adapter,
        wakeup_url,
        username,
    };
    // Only what the person typed is a yes: not an address they left as the show had it, nor the
    // one that wakes the camera, which this sheet does not show.
    if edit.url.trim() != redact_url(slot.kind.device_name()) {
        let typed = CameraKind::WifiCam {
            url: clean_url.clone(),
            protocol: edit.protocol,
            adapter: None,
            wakeup_url: None,
            username: None,
        };
        crate::editor::panels::steps::smart_home_calls::camera_typed(ctx, editor, &typed);
    }
    let next_key = next_kind.stream_key();
    // Only a person's word changes what this computer remembers.
    let person = is_a_person(ctx);
    match edit.for_now() {
        Some(creds) if person && !edit.password.is_empty() => {
            editor.type_camera_password(&next_key, &slot.name, creds, edit.remember);
        }
        _ if edit.as_remembered() => {}
        creds => {
            let creds = creds.unwrap_or_default();
            set_stream_credentials(&next_key, creds.clone());
            set_stream_credentials(&clean_url, creds);
        }
    }

    let sid = slot.id.clone();
    editor.edit(move |p| {
        if let Some(v) = p.camera.views.iter_mut().find(|v| v.id == sid) {
            v.kind = next_kind;
        }
    });
    hub.restart(&old_key);
    hub.close_device(&old_key);
}

/// The username and password written in an address itself.
pub(in crate::editor) fn parse_inline_creds(raw_url: &str) -> Option<CameraCredentials> {
    let trimmed = raw_url.trim();
    let scheme_end = trimmed.find("://")?;
    let after = &trimmed[scheme_end + 3..];
    let auth_end = after.find(['/', '?', '#']).unwrap_or(after.len());
    let authority = &after[..auth_end];
    let at_pos = authority.rfind('@')?;
    let userinfo = &authority[..at_pos];
    let (user, pass) = match userinfo.split_once(':') {
        Some((u, p)) => (u.to_string(), p.to_string()),
        None => (userinfo.to_string(), String::new()),
    };
    Some(CameraCredentials {
        username: user,
        password: pass,
    })
}

pub(super) fn extract_inline_username(raw_url: &str) -> Option<String> {
    parse_inline_creds(raw_url)
        .map(|c| c.username)
        .filter(|u| !u.is_empty())
}

pub(super) fn store_inline_credentials(kind: &CameraKind, raw_url: &str) {
    if let Some(creds) = parse_inline_creds(raw_url) {
        if !creds.username.is_empty() || !creds.password.is_empty() {
            set_stream_credentials(&kind.stream_key(), creds.clone());
            set_stream_credentials(kind.device_name(), creds);
        }
    }
}
