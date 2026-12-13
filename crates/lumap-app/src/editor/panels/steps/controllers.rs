//! Step 4, Show: the controllers that can press GO, black out the show or move a fader, one
//! card each with a pill that says whether it is on. Keyboard, phone remote, OSC and MIDI.

use super::super::super::Editor;
use super::super::{Actions, PanelState};
use eframe::egui::{self, Color32, RichText, Stroke};
use lumap_core::midimap::{MidiKey, MidiMode};

/// Every OSC address lumap answers, for the Addresses list.
const OSC_ADDRESSES: &[(&str, &str)] = &[
    ("/cue/go", "GO the next cue"),
    ("/cue/<id>/go", "GO one cue"),
    ("/cue/stop", "Stop the fade"),
    ("/record/start", "Record the show through the camera"),
    ("/record/stop", "Stop recording"),
    ("/record/toggle", "Start or stop recording"),
    ("/record/active", "0 or 1; sent back when it changes"),
    ("/ambient/on", "Show the ambient scene, 0 or 1"),
    ("/ambient/toggle", "Show it or send it away"),
    ("/ambient/hold", "Hold it off, 0 or 1"),
    ("/ambient/enabled", "Between shows by itself, 0 or 1"),
    ("/ambient/level", "Its brightness, 0 to 1"),
    ("/ambient/sound", "Its sounds heard, 0 mutes"),
    ("/ambient/sound_level", "How loud its sounds are, 0 to 1"),
    ("/ambient/piece/<id>/opacity", "Also visible"),
    ("/ambient/active", "Sent back: 1 while it is on the wall"),
    ("/show/blackout", "0 or 1"),
    ("/show/master", "0 to 1"),
    (
        "/game/rumble",
        "Vibrate controller: 0..1, preset, or l,r,ms,hz",
    ),
    (
        "/game/lightbar",
        "DS4 lightbar: preset, #RRGGBB, or r,g,b,on,off",
    ),
    (
        "/lightbar/r",
        "Room lamp red, 0 to 1 (also /g, /b, stored in cues)",
    ),
    ("/lightbar/brightness", "Room lamp brightness, 0 to 1"),
    ("/lightbar/mode", "show, ambient, manual, or off"),
    ("/lightbar/effect", "solid, breathe, candle, or pulse"),
    ("/notify", "Send notification to IFTTT rules"),
    ("/notify/<topic>", "Topic notification (e.g. /notify/alert)"),
    ("/companion/enabled", "Turn AI Companion on or off, 0 or 1"),
    ("/companion/x", "AI Companion desired X (also /y, /surface)"),
    ("/companion/say", "Show speech bubble (and TTS) from text"),
    (
        "/companion/mood",
        "Set mood: happy, thinking, listening, ...",
    ),
    ("/surface/<id>/opacity", "0 to 1"),
    ("/surface/<id>/visible", "0 or 1"),
    ("/surface/<id>/z", "Order"),
    (
        "/surface/<id>/corner/<n>/x",
        "Corner position, px (also /y)",
    ),
    ("/output/<id>/enabled", "On in show, 0 or 1"),
    ("/output/<id>/brightness", "Also contrast, gamma"),
    ("/output/<id>/blend/<edge>/width", "Edge blend, px"),
    ("/source/<id>/play", "Also loop, speed, restart"),
];

/// The keys that work while the show runs.
const KEYS: &[(&str, &str)] = &[
    ("Space", "GO the next cue"),
    ("B", "Blackout on and off"),
    ("A", "Ambient scene now, or away"),
    ("M", "Ambient sound on and off"),
    ("R", "Record on and off (twice to stop)"),
    ("? / F1", "Keyboard shortcuts"),
    ("F10", "Go live without the check"),
    ("Esc Esc", "Leave show mode"),
];

/// The four sub-tabs organising Step 4, Show.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ShowTab {
    /// Soundtrack and Show Maker.
    #[default]
    Show,
    /// Between-shows Ambient scene and unified Room Lamp.
    Room,
    /// AI Companion, Automations, and Spout / Room Breaker Game Mode.
    Interactive,
    /// Live control inputs: Keyboard, Phone remote, OSC, Camera, MIDI.
    Control,
}

impl ShowTab {
    /// Every tab in left-to-right display order.
    pub const ALL: [Self; 4] = [Self::Show, Self::Room, Self::Interactive, Self::Control];

    /// Visible tab label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Show => "Show",
            Self::Room => "Room",
            Self::Interactive => "Interactive",
            Self::Control => "Control",
        }
    }
}

/// The right-hand panel on Show with nothing selected: 4 scannable sub-tabs (`Show`, `Room`,
/// `Interactive`, `Control`).
pub fn panel(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut PanelState,
    comp_ui: &mut crate::editor::canvas::CompanionUiState,
    actions: &mut Actions,
) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let show_on = editor.show_running() || !editor.project.soundtrack.is_empty();
        let room_on = editor.ambient.showing()
            || !editor.project.ambient.pieces.is_empty()
            || editor.project.game.lightbar.lamp_mode != lumap_core::game::LampMode::Off;
        let interactive_on = editor.builtin_game_active()
            || editor.project.game.enabled
            || editor.project.companion.enabled
            || !editor.project.rules.is_empty();
        let control_on = editor.osc.is_some() || editor.remote_url().is_some();
        for tab in ShowTab::ALL {
            let active = state.show_tab == tab;
            let lit = match tab {
                ShowTab::Show => show_on,
                ShowTab::Room => room_on,
                ShowTab::Interactive => interactive_on,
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
        ShowTab::Room => room_tab(ui, editor, actions),
        ShowTab::Interactive => interactive_tab(ui, editor, state, comp_ui, actions),
        ShowTab::Control => control_tab(ui, editor, state, actions),
    }
}

fn room_tab(ui: &mut egui::Ui, editor: &mut Editor, actions: &mut Actions) {
    ui.heading("Between shows");
    ui.add_space(6.0);
    let (ambient_pill, ambient_on) = super::ambient::pill(editor);
    card(ui, "Ambient", &ambient_pill, ambient_on, |ui| {
        super::ambient::card(ui, editor, actions);
    });
    let (lamp_pill, lamp_on) = super::lamp_ui::pill(editor);
    card(ui, "Room Lamp", &lamp_pill, lamp_on, |ui| {
        super::lamp_ui::card(ui, editor, actions);
    });
}

fn interactive_tab(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut PanelState,
    comp_ui: &mut crate::editor::canvas::CompanionUiState,
    actions: &mut Actions,
) {
    let (comp_pill, comp_on) = super::companion_ui::pill(editor);
    card(ui, "AI Companion", &comp_pill, comp_on, |ui| {
        super::companion_ui::card(ui, editor, state, comp_ui, actions);
    });
    let (rules_pill, rules_on) = super::rules_ui::pill(editor);
    card(ui, "Automations", &rules_pill, rules_on, |ui| {
        super::rules_ui::card(ui, editor, state, actions);
    });
    let (game_pill, game_on) = super::game::pill(editor);
    card(ui, "Game Mode", &game_pill, game_on, |ui| {
        super::game::card(ui, editor, state, actions);
    });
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
    let remote = editor.remote_url();
    card(
        ui,
        "Phone remote",
        if remote.is_some() { "On" } else { "Off" },
        remote.is_some(),
        |ui| phone(ui, remote.as_deref(), editor.remote_pin(), state, actions),
    );
    let osc = editor.osc.as_ref().map(|s| s.local_addr().port());
    let osc_pill = osc.map_or_else(|| "Off".to_string(), |p| format!("Port {p}"));
    card(ui, "OSC", &osc_pill, osc.is_some(), |ui| {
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
        |ui| midi_card(ui, editor, state, actions),
    );
}

/// A collapsible Step 4 card: toggle chevron, strong title, live status pill, and body.
pub(super) fn card(
    ui: &mut egui::Ui,
    name: &str,
    status: &str,
    on: bool,
    body: impl FnOnce(&mut egui::Ui),
) {
    let key = ui.make_persistent_id(("lumap-step4-card-open", name));
    let mut open = ui.data_mut(|d| d.get_temp::<bool>(key).unwrap_or(true));
    crate::theme::card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            let toggle = ui
                .small_button(if open { "v" } else { ">" })
                .on_hover_text(if open { "Collapse" } else { "Expand" });
            toggle.widget_info(|| {
                egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Toggle {name}"))
            });
            if toggle.clicked() {
                open = !open;
                ui.data_mut(|d| d.insert_temp(key, open));
            }
            ui.label(RichText::new(name).family(crate::theme::strong_family()));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                crate::theme::pill_tone(
                    ui,
                    status,
                    if on {
                        crate::theme::PillTone::Signal
                    } else {
                        crate::theme::PillTone::Neutral
                    },
                );
            });
        });
        if open {
            ui.add_space(4.0);
            body(ui);
        }
    });
    ui.add_space(8.0);
}

/// The phone remote: a port, start and stop, pairing PIN, and the address with a QR code.
fn phone(
    ui: &mut egui::Ui,
    url: Option<&str>,
    pin: Option<&str>,
    state: &mut PanelState,
    actions: &mut Actions,
) {
    ui.horizontal_wrapped(|ui| {
        let label = ui.label("Remote port");
        ui.add(egui::DragValue::new(&mut state.remote_port).range(0..=65535))
            .labelled_by(label.id);
        if url.is_some() {
            if ui.button("Stop remote").clicked() {
                actions.remote_port = Some(0);
            }
        } else if ui.button("Start remote").clicked() {
            actions.remote_port = Some(state.remote_port);
        }
    });
    let Some(url) = url else {
        ui.label(
            RichText::new("GO, blackout and the master fader from any phone on the same Wi-Fi.")
                .weak()
                .small(),
        );
        return;
    };
    ui.label(RichText::new(url).monospace().color(crate::theme::SIGNAL));
    if let Some(pin) = pin {
        ui.label(
            RichText::new(format!("Pairing PIN: {pin}"))
                .monospace()
                .strong(),
        );
    }
    ui.label(
        RichText::new("Scan with a phone on the same Wi-Fi:")
            .weak()
            .small(),
    );
    qr_code(ui, url);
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

/// OSC: the listening port, where changes are echoed to, and every address.
fn osc_card(
    ui: &mut egui::Ui,
    editor: &Editor,
    port: Option<u16>,
    state: &mut PanelState,
    actions: &mut Actions,
) {
    ui.horizontal(|ui| {
        let label = ui.label("OSC port");
        ui.add(egui::DragValue::new(&mut state.osc_port).range(1..=65535))
            .labelled_by(label.id);
        if port.is_some() {
            if ui.button("Stop OSC").clicked() {
                actions.osc_port = Some(0);
            }
        } else if ui.button("Listen").clicked() {
            actions.osc_port = Some(state.osc_port);
        }
    });
    let mut osc_lan = state.osc_lan;
    if ui
        .checkbox(&mut osc_lan, "Accept OSC from other devices on LAN")
        .on_hover_text(
            "Off binds 127.0.0.1 only (same computer); on binds 0.0.0.0 for TouchOSC / hardware controllers on Wi-Fi",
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
        let label = ui.label("Feedback host:port");
        let w = (ui.available_width() - 12.0).clamp(90.0, 150.0);
        ui.add(
            egui::TextEdit::singleline(&mut state.feedback_target)
                .desired_width(w)
                .hint_text("192.168.1.20:9001"),
        )
        .labelled_by(label.id)
        .on_hover_text("Every change is sent back here, so a control surface stays in step");
        if ui.button("Apply feedback").clicked() {
            actions.feedback = Some(state.feedback_target.trim().to_string());
        }
    });
    let feedback = editor.feedback.as_ref().map_or_else(
        || "Feedback off".to_string(),
        |f| format!("Sending changes to {}", f.target()),
    );
    ui.label(RichText::new(feedback).weak().small());
    egui::CollapsingHeader::new("OSC addresses")
        .default_open(false)
        .show(ui, |ui| {
            egui::Grid::new("lumap-osc-addresses")
                .num_columns(2)
                .spacing(egui::vec2(10.0, 3.0))
                .show(ui, |ui| {
                    for (address, what) in OSC_ADDRESSES {
                        ui.label(RichText::new(*address).monospace().small());
                        ui.label(RichText::new(*what).weak().small());
                        ui.end_row();
                    }
                });
        });
}

/// "CC 7 · channel 1", "Note 60 · channel 10": channels counted from one, as on the hardware.
fn key_label(key: MidiKey) -> String {
    match key {
        MidiKey::Cc {
            channel,
            controller,
        } => format!("CC {controller} · channel {}", channel + 1),
        MidiKey::Note { channel, note } => format!("Note {note} · channel {}", channel + 1),
    }
}

fn mode_label(mode: MidiMode) -> &'static str {
    match mode {
        MidiMode::Fader => "fader",
        MidiMode::Button => "button",
        MidiMode::Switch => "switch",
    }
}

/// MIDI: the input port, learning a control for an address, and what is learned.
fn midi_card(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut PanelState,
    actions: &mut Actions,
) {
    ui.horizontal(|ui| {
        egui::ComboBox::from_label("MIDI port")
            .selected_text(if state.midi_port.is_empty() {
                "None"
            } else {
                state.midi_port.as_str()
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut state.midi_port, String::new(), "None");
                let ports = state.midi_ports.clone();
                for port in ports {
                    ui.selectable_value(&mut state.midi_port, port.clone(), port);
                }
            });
    });
    ui.horizontal(|ui| {
        if ui.button("Refresh MIDI ports").clicked() {
            state.midi_ports = lumap_control::midi::ports().unwrap_or_default();
        }
        if ui.button("Open MIDI port").clicked() {
            actions.midi_port = Some(state.midi_port.clone());
        }
    });
    if let Some(e) = editor.last_midi {
        ui.label(
            RichText::new(format!("Last message: {} = {}", key_label(e.key), e.value))
                .monospace()
                .small(),
        );
    }
    crate::theme::section_header(ui, "Learn");
    ui.horizontal_wrapped(|ui| {
        let label = ui.label("Learn address");
        let w = (ui.available_width() - 12.0).clamp(90.0, 170.0);
        ui.add(egui::TextEdit::singleline(&mut state.midi_address).desired_width(w))
            .labelled_by(label.id)
            .on_hover_text("Any OSC address above, such as /show/master or /cue/go");
    });
    ui.horizontal_wrapped(|ui| {
        for (what, mode) in [
            ("Learn fader", MidiMode::Fader),
            ("Learn button", MidiMode::Button),
            ("Learn switch", MidiMode::Switch),
        ] {
            if ui.button(what).clicked() {
                editor.arm_midi_learn(state.midi_address.trim(), mode);
            }
        }
    });
    if let Some((address, _)) = editor.midi_learn.clone() {
        ui.horizontal(|ui| {
            crate::theme::pill(ui, "learning", true);
            ui.label(format!("move a control for {address}"));
            if ui.button("Cancel learn").clicked() {
                editor.midi_learn = None;
            }
        });
    }
    let mappings = editor.project.midi.mappings.clone();
    for m in mappings {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!(
                    "{} → {} ({})",
                    key_label(m.key),
                    m.address,
                    mode_label(m.mode)
                ))
                .small(),
            );
            ui.push_id((&m.key, &m.address), |ui| {
                let forget_btn = ui
                    .small_button("Forget")
                    .on_hover_text(format!("Remove mapping for {}", m.address));
                let forget_label = format!("Forget {}", m.address);
                forget_btn.widget_info(move || {
                    egui::WidgetInfo::labeled(egui::Role::Button, true, forget_label.clone())
                });
                if forget_btn.clicked() {
                    let address = m.address.clone();
                    editor.edit(move |p| p.midi.forget(&address));
                }
            });
        });
    }
}
