//! Step 4, Show: the controllers that can press GO, black out the show or move a fader, one
//! card each with a pill that says whether it is on. Keyboard, phone remote, OSC and MIDI.

use super::super::super::Editor;
use super::super::{Actions, PanelState};
use eframe::egui::{self, Color32, RichText};

use super::remote_help::reachability_help;

/// The OSC card's title: what it is for first, the protocol's name after.
pub const OSC_CARD: &str = "Control from other apps (OSC)";
/// Starts the OSC listener.
pub const OSC_START: &str = "Start listening";
/// Stops it.
pub const OSC_STOP: &str = "Stop listening";
/// Lets other devices on the network reach it.
pub const OSC_LAN: &str = "Accept messages from other devices on this network";
/// Sends every change back to a control surface.
pub const FEEDBACK_APPLY: &str = "Send changes back";
/// The example address the card offers to copy.
pub const OSC_EXAMPLE: &str = "/cue/go";
/// Copies [`OSC_EXAMPLE`].
pub const OSC_COPY: &str = "Copy /cue/go";

/// Where the count of OSC messages that changed something is kept, frame to frame.
fn osc_seen_id() -> egui::Id {
    egui::Id::unique("lumap-osc-messages-applied")
}

/// Counts `n` more OSC messages that changed something, for the card's status line.
pub fn count_osc(ctx: &egui::Context, n: usize) {
    if n > 0 {
        ctx.data_mut(|d| *d.get_temp_mut_or_default::<usize>(osc_seen_id()) += n);
    }
}

/// How many OSC messages have changed something since lumap started.
fn osc_seen(ctx: &egui::Context) -> usize {
    ctx.data(|d| d.get_temp::<usize>(osc_seen_id()))
        .unwrap_or(0)
}

/// The OSC card's status line: off, or the port and what has come in.
#[must_use]
pub fn osc_status(port: Option<u16>, applied: usize) -> String {
    match port {
        None => "Not listening. Start listening to take messages from TouchOSC, QLab, \
                 Companion and the like."
            .to_string(),
        Some(p) if applied == 1 => format!("Listening on port {p}: 1 message received"),
        Some(p) => format!("Listening on port {p}: {applied} messages received"),
    }
}

/// The keys that work while the show runs.
const KEYS: &[(&str, &str)] = &[
    ("Space", "GO the next cue"),
    ("B", "Blackout on and off"),
    ("A", "Ambient scene now, or away"),
    ("M", "Ambient sound on and off"),
    ("R", "Record on and off (twice to stop)"),
    ("? / F1", "Keyboard shortcuts"),
    ("F10", "Check the show and go live (again: go live)"),
    ("Esc Esc", "Leave show mode"),
];

/// The two sub-tabs organising Perform's right-hand deck (`Show` and `Control`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ShowTab {
    /// Soundtrack, Show Maker, and show playlist.
    #[default]
    Show,
    /// Live control inputs: Keyboard, Phone remote, OSC, Camera, MIDI.
    Control,
}

impl ShowTab {
    /// Every tab in left-to-right display order.
    pub const ALL: [Self; 2] = [Self::Show, Self::Control];

    /// Visible tab label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Show => "Show",
            Self::Control => "Control",
        }
    }
}

/// The right-hand panel in Perform: `Show` (Soundtrack & Playlist) and `Control` (Keyboard,
/// Phone remote, OSC, Camera, MIDI).
pub fn panel(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut PanelState,
    _comp_ui: &mut crate::editor::canvas::CompanionUiState,
    actions: &mut Actions,
) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let show_on = editor.show_running() || !editor.project.soundtrack.is_empty();
        let control_on = editor.osc.is_some()
            || editor.remote_url().is_some()
            || !editor.project.smart_home.is_empty();
        for tab in ShowTab::ALL {
            let active = state.show_tab == tab;
            let lit = match tab {
                ShowTab::Show => show_on,
                ShowTab::Control => control_on,
            };
            let text = RichText::new(tab.label()).strong();
            let btn = if active {
                egui::Button::new(text.color(crate::theme::INK)).fill(crate::theme::SIGNAL)
            } else {
                egui::Button::new(text)
            };
            let resp = ui.add(btn);
            if lit {
                let dot_pos = egui::pos2(resp.rect.max.x - 4.0, resp.rect.min.y + 4.0);
                let dot_col = if active {
                    crate::theme::INK
                } else {
                    crate::theme::SIGNAL
                };
                ui.painter().circle_filled(dot_pos, 2.5, dot_col);
            }
            if resp.clicked() {
                state.show_tab = tab;
            }
        }
    });
    ui.separator();
    ui.add_space(4.0);
    match state.show_tab {
        ShowTab::Show => {
            super::soundtrack::cards(ui, editor, state, actions);
            super::playlist::playlist_card(ui, state, actions);
        }
        ShowTab::Control => control_tab(ui, editor, state, actions),
    }
}

fn control_tab(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut PanelState,
    actions: &mut Actions,
) {
    ui.heading("Control");
    ui.label(
        RichText::new("Everything that can press GO, black out the show or move a fader.")
            .weak()
            .small(),
    );
    ui.add_space(6.0);
    card(ui, "Keyboard", "Always on", true, |ui| {
        egui::Grid::new("lumap-keys")
            .num_columns(2)
            .spacing(egui::vec2(12.0, 4.0))
            .show(ui, |ui| {
                for (key, what) in KEYS {
                    ui.label(RichText::new(*key).monospace().color(crate::theme::TEXT));
                    ui.label(RichText::new(*what).weak().small());
                    ui.end_row();
                }
            });
    });
    let remote_on = editor.remote.is_some();
    card(
        ui,
        "Phone remote",
        if remote_on { "On" } else { "Off" },
        remote_on,
        |ui| phone(ui, editor, state, actions),
    );
    let osc = editor.osc.as_ref().map(|s| s.local_addr().port());
    let osc_pill = osc.map_or_else(|| "Off".to_string(), |p| format!("Port {p}"));
    card(ui, OSC_CARD, &osc_pill, osc.is_some(), |ui| {
        osc_card(ui, editor, osc, state, actions);
    });
    let watching = state.seen.is_some();
    card(
        ui,
        "Camera",
        if watching { "Watching" } else { "Off" },
        watching,
        |ui| super::watch::card(ui, editor, state),
    );
    let midi = editor.midi.as_ref().map(|m| m.name().to_string());
    card(
        ui,
        "MIDI",
        midi.as_deref().unwrap_or("Off"),
        midi.is_some(),
        |ui| super::midi::card(ui, editor, state, actions),
    );
    let sh_count =
        editor.project.smart_home.targets.len() + editor.project.smart_home.inbound_hooks.len();
    let sh_pill = if sh_count == 0 {
        "Off".to_string()
    } else {
        format!("{sh_count} configured")
    };
    card(ui, "Smart Home & Webhooks", &sh_pill, sh_count > 0, |ui| {
        super::controllers_smart_home::smart_home_card(ui, editor);
    });
}

/// A collapsible workspace card: vector toggle chevron, strong title, live status pill, and body.
pub(in crate::editor) fn card(
    ui: &mut egui::Ui,
    name: &str,
    status: &str,
    on: bool,
    body: impl FnOnce(&mut egui::Ui),
) {
    crate::theme::SectionCollapsingHeader::new(("lumap-step4-card-open", name), name)
        .default_open(true)
        .status_pill(
            status,
            if on {
                crate::theme::PillTone::Signal
            } else {
                crate::theme::PillTone::Neutral
            },
        )
        .show(ui, body);
}

/// The phone remote: a port, start and stop, then who the link is for, the network it points
/// at, the address with a QR code, and the pairing PIN.
fn phone(ui: &mut egui::Ui, editor: &Editor, state: &mut PanelState, actions: &mut Actions) {
    let running = editor.remote.is_some();
    ui.horizontal_wrapped(|ui| {
        let label = ui.label("Remote port");
        ui.add(egui::DragValue::new(&mut state.remote_port).range(0..=65535))
            .labelled_by(label.id);
        if running {
            if ui.button("Stop remote").clicked() {
                actions.remote_port = Some(0);
            }
        } else if ui.button("Start remote").clicked() {
            actions.remote_port = Some(state.remote_port);
        }
    });
    if !running {
        ui.label(
            RichText::new("GO, blackout and the master fader from any phone on the same Wi-Fi.")
                .weak()
                .small(),
        );
        return;
    }
    let role = remote_role_picker(ui, editor);
    remote_network_picker(ui, editor.remote_host, actions);
    pairing_code(ui, editor, role, Some(actions));
    phone_pointers_status(ui, editor);
}

/// Live status of connected phone gyro / touchpad pointers (up to 4 slots).
fn phone_pointers_status(ui: &mut egui::Ui, editor: &Editor) {
    use lumap_control::web::wire::PhonePointerMode;
    let pointers = editor.remote_phone_pointers();
    ui.separator();
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new("Phone pointers").strong().small());
        let pill_text = if pointers.is_empty() {
            "None active".to_string()
        } else {
            format!("{} connected", pointers.len())
        };
        let tone = if pointers.iter().any(|p| p.active) {
            crate::theme::PillTone::Signal
        } else {
            crate::theme::PillTone::Neutral
        };
        crate::theme::pill_tone(ui, &pill_text, tone);
    });
    if pointers.is_empty() {
        ui.label(
            RichText::new("Open the Room tab on a phone to steer with Gyro Aim or Touchpad.")
                .weak()
                .small(),
        );
        return;
    }
    for ptr in pointers {
        ui.horizontal_wrapped(|ui| {
            let (swatch_rect, _) =
                ui.allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::hover());
            let col = Color32::from_rgb(ptr.rgb[0], ptr.rgb[1], ptr.rgb[2]);
            ui.painter().rect_filled(swatch_rect, 4.0, col);
            ui.label(RichText::new(&ptr.label).strong().small());
            let mode_label = match ptr.mode {
                PhonePointerMode::Gyro => "Gyro",
                PhonePointerMode::Touchpad => "Touchpad",
            };
            crate::theme::pill_tone(ui, mode_label, crate::theme::PillTone::Neutral);
            let state_label = if ptr.grabbing_id.is_some() {
                "Moving item"
            } else if ptr.locked_beam {
                "Locked beam"
            } else if ptr.active {
                "Aiming"
            } else {
                "Parked"
            };
            let state_tone = if ptr.active {
                crate::theme::PillTone::Signal
            } else {
                crate::theme::PillTone::Neutral
            };
            crate::theme::pill_tone(ui, state_label, state_tone);
            if let Some(target) = ptr
                .aim_piece_id
                .as_deref()
                .or(ptr.aim_surface_id.as_deref())
            {
                ui.label(RichText::new(target).weak().small());
            }
        });
    }
}

pub(in crate::editor::panels) fn pairing_code(
    ui: &mut egui::Ui,
    editor: &Editor,
    role: lumap_control::web::RemoteRole,
    actions: Option<&mut Actions>,
) {
    let Some(url) = editor.remote_role_url(role) else {
        return;
    };
    ui.label("Open on a phone");
    remote_link(ui, &url, role);
    if role == lumap_control::web::RemoteRole::Full {
        let reveal = ui
            .button("Hold to show PIN")
            .on_hover_text("Full access. Keep this PIN private.");
        if reveal.is_pointer_button_down_on()
            || (reveal.has_focus() && ui.input(|i| i.key_down(egui::Key::Space)))
        {
            if let Some(pin) = editor.remote_pin() {
                ui.monospace(format!("Pairing PIN: {pin}"));
            }
        }
    }
    qr_code(ui, &url);
    reachability_help(ui, editor, actions);
    plain_link(ui, editor, role);
}

/// Under an https link: what its one warning is, and the plain link for a phone that will not
/// go past it. Nothing while the main link is the plain one.
pub(in crate::editor::panels) fn plain_link(
    ui: &mut egui::Ui,
    editor: &Editor,
    role: lumap_control::web::RemoteRole,
) {
    let Some(plain) = editor.remote_plain_role_url(role) else {
        return;
    };
    ui.label(
        RichText::new(
            "The phone warns once, because lumap made the certificate itself: go on to the \
             page. If the phone will not, use the plain link (no Hold to talk there):",
        )
        .weak()
        .small(),
    );

    if ui.button("Copy plain link").clicked() {
        ui.ctx().copy_text(plain);
    }
}

/// Who the link on screen is for: everything, or only the show, the room, a guest's lamp and
/// game, or the game. Each has a token of its own and lumap holds whoever opens the link to
/// it, so a guest's QR code cannot run the show. The choice lasts as long as the window.
pub(in crate::editor::panels) fn remote_role_picker(
    ui: &mut egui::Ui,
    editor: &Editor,
) -> lumap_control::web::RemoteRole {
    use lumap_control::web::RemoteRole;
    let key = ui.make_persistent_id((
        "lumap-remote-role",
        editor
            .remote
            .as_ref()
            .map(lumap_control::web::RemoteServer::token),
    ));
    let mut role: RemoteRole = ui
        .ctx()
        .data(|d| d.get_temp(key))
        .unwrap_or(RemoteRole::Guest);
    ui.label(RichText::new("Who is this link for?").weak().small());
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        for choice in RemoteRole::ALL {
            if crate::theme::choice(ui, role == choice, choice.label()).clicked() {
                role = choice;
            }
        }
    });
    ui.ctx().data_mut(|d| d.insert_temp(key, role));
    ui.label(RichText::new(role.summary()).weak().small());
    role
}

/// Which of this machine's networks the link points at. Automatic takes the one a phone is
/// most likely on and never a VPN or a virtual switch (WSL, Hyper-V, Docker); the list is
/// for the day the phone is somewhere else.
fn remote_network_picker(ui: &mut egui::Ui, host: Option<std::net::IpAddr>, actions: &mut Actions) {
    let networks = lumap_control::web::lan_interfaces();
    let address = |nic: &lumap_control::web::LanInterface| std::net::IpAddr::V4(nic.ip);
    let chosen = host.map_or_else(
        || "Automatic".to_string(),
        |ip| {
            networks
                .iter()
                .find(|nic| address(nic) == ip)
                .map_or_else(|| ip.to_string(), lumap_control::web::LanInterface::label)
        },
    );
    ui.horizontal_wrapped(|ui| {
        egui::ComboBox::from_label("Remote network")
            .selected_text(chosen)
            .show_ui(ui, |ui| {
                if ui.selectable_label(host.is_none(), "Automatic").clicked() {
                    actions.remote_host = Some(String::new());
                }
                for nic in &networks {
                    let ip = address(nic);
                    if ui.selectable_label(host == Some(ip), nic.label()).clicked() {
                        actions.remote_host = Some(ip.to_string());
                    }
                }
            });
        if ui
            .button("Rescan networks")
            .on_hover_text("Look again after plugging in a cable or joining another Wi-Fi.")
            .clicked()
        {
            lumap_control::web::rescan_lan_interfaces();
        }
    });
}

/// The link itself, and a button that copies it for a message or an email.
fn remote_link(ui: &mut egui::Ui, url: &str, role: lumap_control::web::RemoteRole) {
    ui.monospace(url.split_once('?').map_or(url, |(base, _)| base));
    if ui
        .button("Copy remote URL")
        .on_hover_text(format!("Copies the {} link.", role.label()))
        .clicked()
    {
        ui.ctx().copy_text(url.to_string());
    }
}

/// Paints a scannable QR code for `url` in black-on-white (cached as a texture per URL).
pub(in crate::editor::panels) fn qr_code(ui: &mut egui::Ui, url: &str) {
    let key = ui.make_persistent_id("remote-qr-tex");
    let cached: Option<(String, egui::TextureHandle, usize)> = ui.ctx().data(|d| d.get_temp(key));
    let (tex, n) = match cached {
        Some((prev, tex, n)) if prev == url => (tex, n),
        _ => {
            let Some((n, modules)) = lumap_control::web::qr_modules(url) else {
                return;
            };
            let mut rgba = Vec::with_capacity(modules.len() * 4);
            for dark in modules {
                let c = if dark { 0u8 } else { 255u8 };
                rgba.extend_from_slice(&[c, c, c, 255]);
            }
            let image = egui::ColorImage::from_rgba_unmultiplied([n, n], &rgba);
            let tex = ui
                .ctx()
                .load_texture("remote-qr", image, egui::TextureOptions::NEAREST);
            ui.ctx()
                .data_mut(|d| d.insert_temp(key, (url.to_string(), tex.clone(), n)));
            (tex, n)
        }
    };
    let cell = 3.0;
    let quiet = 4.0 * cell;
    let size = cell * n as f32 + 2.0 * quiet;
    let (rect, _) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
    ui.painter().rect_filled(rect, 4.0, Color32::WHITE);
    let inner = rect.shrink(quiet);
    ui.painter().image(
        tex.id(),
        inner,
        egui::Rect::from_min_max(egui::Pos2::ZERO, egui::Pos2::new(1.0, 1.0)),
        Color32::WHITE,
    );
}

/// OSC: what it is for, the listening port and its status, an address to copy, where
/// changes are echoed to, and every address.
fn osc_card(
    ui: &mut egui::Ui,
    editor: &Editor,
    port: Option<u16>,
    state: &mut PanelState,
    actions: &mut Actions,
) {
    ui.label(
        RichText::new(
            "Lets lighting desks, show controllers and phone apps press GO, black out or move \
             a fader by sending OSC messages over the network.",
        )
        .weak()
        .small(),
    );
    ui.horizontal(|ui| {
        let label = ui.label("OSC port");
        ui.add(egui::DragValue::new(&mut state.osc_port).range(1..=65535))
            .labelled_by(label.id);
        if port.is_some() {
            if ui.button(OSC_STOP).clicked() {
                actions.osc_port = Some(0);
            }
        } else if ui
            .button(OSC_START)
            .on_hover_text("Open the OSC port so other apps can reach lumap")
            .clicked()
        {
            actions.osc_port = Some(state.osc_port);
        }
    });
    ui.label(RichText::new(osc_status(port, osc_seen(ui.ctx()))).small());
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new("Try it: send").weak().small());
        ui.label(RichText::new(OSC_EXAMPLE).monospace().small());
        ui.label(
            RichText::new("with no arguments to press GO.")
                .weak()
                .small(),
        );
        if ui
            .small_button(OSC_COPY)
            .on_hover_text("Copy the address to paste into your OSC app")
            .clicked()
        {
            ui.ctx().copy_text(OSC_EXAMPLE.to_string());
        }
    });
    let mut osc_lan = state.osc_lan;
    if ui
        .checkbox(&mut osc_lan, OSC_LAN)
        .on_hover_text(
            "Off: only apps on this computer can send (127.0.0.1). On: other devices on the \
             Wi-Fi can too, such as TouchOSC on a tablet or a hardware controller (0.0.0.0)",
        )
        .changed()
    {
        state.osc_lan = osc_lan;
        actions.osc_lan = Some(osc_lan);
        if port.is_some() {
            actions.osc_port = Some(state.osc_port);
        }
    }
    ui.horizontal_wrapped(|ui| {
        let label = ui.label("Send changes to (address:port)");
        let w = (ui.available_width() - 12.0).clamp(90.0, 150.0);
        ui.add(
            egui::TextEdit::singleline(&mut state.feedback_target)
                .desired_width(w)
                .hint_text("192.168.1.20:9001"),
        )
        .labelled_by(label.id)
        .on_hover_text("Every change is sent back here, so a control surface stays in step");
        if ui
            .button(FEEDBACK_APPLY)
            .on_hover_text(
                "Send every change (from the screen, cues, MIDI or the phone) back to this \
                 address, so a TouchOSC or Lemur layout follows lumap. Empty turns it off",
            )
            .clicked()
        {
            actions.feedback = Some(state.feedback_target.trim().to_string());
        }
    });
    let feedback = editor.feedback.as_ref().map_or_else(
        || "Feedback off".to_string(),
        |f| format!("Sending changes to {}", f.target()),
    );
    ui.label(RichText::new(feedback).weak().small());
    super::super::studio_section(ui, "osc-addresses", "OSC addresses", state.ui_mode, |ui| {
        egui::Grid::new("lumap-osc-addresses")
            .num_columns(2)
            .spacing(egui::vec2(10.0, 3.0))
            .show(ui, |ui| {
                for osc in super::osc_addresses::OSC_ADDRESSES {
                    ui.label(RichText::new(osc.address).monospace().small());
                    ui.label(RichText::new(osc.what).weak().small());
                    ui.end_row();
                }
            });
    });
}
