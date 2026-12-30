//! Perform, Control: the MIDI card. The ports the computer has (listed by themselves, a found
//! controller one click away), learning a control for a ready-made target or any address with
//! the range its fader runs over, and the controls that are mapped, each with its own range
//! and its own Forget.

use super::super::super::Editor;
use super::super::{Actions, PanelState};
use eframe::egui::{self, RichText};
use lumap_core::midimap::{learn_presets, LearnPreset, MidiKey, MidiMapping, MidiMode};
use lumap_session::plain_words::address;
use std::sync::mpsc::{channel, TryRecvError};
use std::time::{Duration, Instant};

/// How often the list of MIDI ports is fetched again while something looks at it.
const REFRESH: Duration = Duration::from_secs(3);

impl PanelState {
    /// Keeps the list of MIDI ports fresh without holding the frame up: takes a list that has
    /// arrived, and asks for a new one (on a thread of its own) when the last is `REFRESH` old.
    pub fn poll_midi_ports(&mut self, now: Instant) {
        if let Some(listing) = &self.midi_listing {
            match listing.try_recv() {
                Ok(ports) => {
                    self.midi_ports = ports;
                    self.midi_ports_at = Some(now);
                    self.midi_listing = None;
                }
                Err(TryRecvError::Empty) => {}
                // The list never came: keep the last one, and ask again in a while.
                Err(TryRecvError::Disconnected) => {
                    self.midi_ports_at = Some(now);
                    self.midi_listing = None;
                }
            }
            return;
        }
        let due = self
            .midi_ports_at
            .is_none_or(|at| now.saturating_duration_since(at) >= REFRESH);
        if due {
            let (tx, rx) = channel();
            let lister = self.midi_lister;
            std::thread::spawn(move || {
                let _ = tx.send(lister());
            });
            self.midi_listing = Some(rx);
        }
    }

    /// Lists the MIDI ports now, waiting for the answer (the Refresh button).
    pub fn refresh_midi_ports(&mut self, now: Instant) {
        self.midi_ports = (self.midi_lister)();
        self.midi_ports_at = Some(now);
        self.midi_listing = None;
    }

    /// The MIDI ports present now, once they have been listed (`None` before that).
    pub fn known_midi_ports(&self) -> Option<&[String]> {
        self.midi_ports_at
            .is_some()
            .then_some(self.midi_ports.as_slice())
    }

    /// The controller to open again, asked for once: `open` (the port lumap has open) was
    /// missing from a list of ports and the list now has it back. A port closed by hand is no
    /// longer `open`, so it is forgotten and stays closed.
    #[cfg(test)]
    pub fn midi_came_back(&mut self, open: Option<&str>) -> Option<String> {
        let Some(name) = open else {
            self.midi_gone = None;
            return None;
        };
        let present = self.known_midi_ports()?.iter().any(|p| p == name);
        let was_gone = self.midi_gone.as_deref() == Some(name);
        if present {
            self.midi_gone = None;
            was_gone.then(|| name.to_string())
        } else {
            self.midi_gone = Some(name.to_string());
            None
        }
    }
}

/// Opens the controller again when it was pulled out and is back among the ports, and says so.
/// Called globally every frame (not only while the MIDI card is open), so unplug/replug works in
/// every workspace and during a live show without restarting lumap.
pub fn reconnect(editor: &mut Editor, state: &mut PanelState) {
    reconnect_with(editor, state, |e, name| e.set_midi_port(Some(name)));
}

/// [`reconnect`] with an injectable port opener so tests can simulate unplug and replug without
/// physical MIDI hardware.
pub fn reconnect_with(
    editor: &mut Editor,
    state: &mut PanelState,
    open_port: impl FnOnce(&mut Editor, &str) -> Result<(), String>,
) {
    let wanted = editor
        .midi
        .as_ref()
        .map(|m| m.name().to_string())
        .or_else(|| editor.midi_wanted().map(str::to_string));
    let Some(name) = wanted.clone() else {
        state.midi_gone = None;
        return;
    };
    let Some(ports) = state.known_midi_ports() else {
        return;
    };
    let present = ports.iter().any(|p| p == &name);
    if !present {
        if state.midi_gone.as_deref() != Some(name.as_str()) {
            state.midi_gone = Some(name);
            editor.set_midi_notice(Some("Controller unplugged".into()));
        }
        return;
    }
    let was_gone = state.midi_gone.as_deref() == Some(name.as_str());
    if !was_gone {
        state.midi_gone = None;
        return;
    }
    if open_port(editor, &name).is_ok() {
        state.midi_gone = None;
        editor.set_midi_notice(Some("Controller back".into()));
        editor.status = format!("Controller back: {name}");
    }
}

/// "CC 7 · channel 1", "Note 60 · channel 10": channels counted from one, as on the hardware.
pub fn key_label(key: MidiKey) -> String {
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

/// A preset as the target list names it: a cue by its title, the rest as everywhere else.
fn preset_label(preset: &LearnPreset) -> String {
    if preset.address.starts_with("/cue/") {
        preset.label.clone()
    } else {
        address(&preset.address)
    }
}

/// What one mapped control's Forget button is called: what it drives, and the control too
/// when another control drives the same.
fn forget_label(mappings: &[MidiMapping], index: usize) -> String {
    let Some(m) = mappings.get(index) else {
        return String::new();
    };
    let shared = mappings.iter().filter(|o| o.address == m.address).count() > 1;
    if shared {
        format!("Forget {} ({})", address(&m.address), key_label(m.key))
    } else {
        format!("Forget {}", address(&m.address))
    }
}

/// The pill while an open port has sent nothing yet.
pub const MIDI_WAITING: &str = "Waiting for a control";
/// The pill once it has.
pub const MIDI_HEARD: &str = "Controller heard";
/// What to do to test an open port.
pub const MIDI_TEST: &str =
    "Move a knob or press a pad to test it: what it sends shows here, and the pill lights up.";

/// MIDI: the input port, learning a control for an address, and what is learned.
pub fn card(ui: &mut egui::Ui, editor: &mut Editor, state: &mut PanelState, actions: &mut Actions) {
    let now = Instant::now();
    state.poll_midi_ports(now);
    reconnect(editor, state);
    ports(ui, editor, state, actions, now);
    super::super::dialogs::help_topics::card_help_button(
        ui,
        "MIDI learn help",
        super::super::dialogs::help_topics::CardHelp::Midi,
        editor.show_mode,
        !editor.open_outputs.is_empty(),
    );
    if let Some(name) = editor.midi.as_ref().map(|m| m.name().to_string()) {
        ui.horizontal_wrapped(|ui| {
            let heard = editor.last_midi.is_some();
            crate::theme::pill_tone(
                ui,
                if heard { MIDI_HEARD } else { MIDI_WAITING },
                if heard {
                    crate::theme::PillTone::Signal
                } else {
                    crate::theme::PillTone::Neutral
                },
            );
            ui.label(RichText::new(format!("{name} is open.")).small());
        });
        if editor.last_midi.is_none() {
            ui.label(RichText::new(MIDI_TEST).weak().small());
        }
    }
    if let Some(e) = editor.last_midi {
        ui.label(
            RichText::new(format!("Last message: {} = {}", key_label(e.key), e.value))
                .monospace()
                .small(),
        );
    }
    learn(ui, editor, state);
    mapped(ui, editor);
}

/// The port: the list, Refresh and Open, a found controller one click away, and what is wrong.
fn ports(
    ui: &mut egui::Ui,
    editor: &Editor,
    state: &mut PanelState,
    actions: &mut Actions,
    now: Instant,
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
        if ui
            .button("Refresh MIDI ports")
            .on_hover_text("The list also refreshes by itself every few seconds")
            .clicked()
        {
            state.refresh_midi_ports(now);
        }
        if ui
            .add_enabled(
                !state.midi_port.is_empty() && state.midi_ports.contains(&state.midi_port),
                egui::Button::new("Open MIDI port"),
            )
            .on_disabled_hover_text(
                "Plug a controller in, refresh MIDI ports and choose it in the list.",
            )
            .clicked()
        {
            actions.midi_port = Some(state.midi_port.clone());
        }
    });
    let open = editor.midi.as_ref().map(|m| m.name().to_string());
    let found: Vec<String> = state
        .midi_ports
        .iter()
        .filter(|p| Some(p.as_str()) != open.as_deref())
        .cloned()
        .collect();
    ui.horizontal_wrapped(|ui| {
        for port in found {
            if ui
                .button(format!("Connect {port}"))
                .on_hover_text("Open this controller now")
                .clicked()
            {
                state.midi_port.clone_from(&port);
                actions.midi_port = Some(port);
            }
        }
        if open.is_some() && ui.button("Disconnect MIDI").clicked() {
            state.midi_port.clear();
            actions.midi_port = Some(String::new());
        }
    });
    if let Some(notice) = editor.midi_notice() {
        let color = if notice.contains("unplugged") {
            crate::theme::LIVE
        } else {
            crate::theme::SIGNAL
        };
        let label = ui.label(RichText::new(notice).small().color(color));
        label
            .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, notice.to_string()));
    }
    if let Some(error) = &editor.midi_error {
        ui.label(
            RichText::new(format!("The MIDI port did not open: {error}"))
                .small()
                .color(crate::theme::DANGER_FG),
        );
    } else if let Some(name) = &open {
        let gone = state
            .known_midi_ports()
            .is_some_and(|all| !all.iter().any(|p| p == name));
        if gone {
            ui.label(
                RichText::new(format!(
                    "{name} is no longer connected. Plug it in again: lumap connects it by itself."
                ))
                .small()
                .color(crate::theme::DANGER_FG),
            );
        }
    } else if state.midi_ports.is_empty() {
        ui.label(
            RichText::new("No MIDI controller found. Plug one in: it shows here by itself.")
                .weak()
                .small(),
        );
    }
}

/// Learn: a ready-made target or a typed address, the range a fader runs over, and the three
/// ways a control can be read.
fn learn(ui: &mut egui::Ui, editor: &mut Editor, state: &mut PanelState) {
    crate::theme::section_header(ui, "Learn");
    let presets = learn_presets(&editor.project);
    let chosen = presets
        .iter()
        .find(|p| p.address == state.midi_address.trim());
    egui::ComboBox::from_label("Learn target")
        .selected_text(chosen.map_or_else(
            || "Something else (its address is below)".to_string(),
            preset_label,
        ))
        .show_ui(ui, |ui| {
            for preset in &presets {
                let on = chosen.is_some_and(|c| c.address == preset.address);
                if ui.selectable_label(on, preset_label(preset)).clicked() {
                    state.midi_address.clone_from(&preset.address);
                    state.midi_range = (preset.min, preset.max);
                }
            }
        });
    egui::CollapsingHeader::new("Details: any address")
        .id_salt("lumap-midi-details")
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                let label = ui.label("Learn address");
                let w = (ui.available_width() - 12.0).clamp(90.0, 170.0);
                ui.add(egui::TextEdit::singleline(&mut state.midi_address).desired_width(w))
                    .labelled_by(label.id)
                    .on_hover_text("Any OSC address, such as /show/master or /cue/go");
            });
        });
    ui.horizontal_wrapped(|ui| {
        let lowest = ui.label("Fader from");
        ui.add(
            egui::DragValue::new(&mut state.midi_range.0)
                .speed(0.01)
                .max_decimals(2),
        )
        .labelled_by(lowest.id)
        .on_hover_text("The value with the fader all the way down");
        let highest = ui.label("Fader to");
        ui.add(
            egui::DragValue::new(&mut state.midi_range.1)
                .speed(0.01)
                .max_decimals(2),
        )
        .labelled_by(highest.id)
        .on_hover_text(
            "The value with the fader all the way up. Lower than the first turns it upside down.",
        );
    });
    let suggested = chosen.map(|p| p.mode);
    let target_addr = state.midi_address.trim();
    let blackout = lumap_core::camlearn::is_blackout(target_addr);
    let no_fader = "Blackout is on or off, not a fader. Use Learn button or Learn switch.";
    ui.horizontal_wrapped(|ui| {
        for (what, mode) in [
            ("Learn fader", MidiMode::Fader),
            ("Learn button", MidiMode::Button),
            ("Learn switch", MidiMode::Switch),
        ] {
            let blocked = blackout && mode == MidiMode::Fader;
            let button = if blocked {
                ui.add_enabled(false, egui::Button::new(what))
                    .on_disabled_hover_text(no_fader)
            } else if suggested == Some(mode) {
                crate::theme::primary_button(ui, what)
            } else {
                ui.button(what)
            };
            if button.clicked() {
                let (min, max) = state.midi_range;
                editor.arm_midi_learn_ranged(state.midi_address.trim(), mode, min, max);
            }
        }
    });
    if blackout {
        ui.label(RichText::new(no_fader).weak().small());
    }
    if let Some((target, _)) = editor.midi_learn.clone() {
        ui.horizontal(|ui| {
            crate::theme::pill(ui, "learning", true);
            ui.label(format!("move a control for {}", address(&target)));
            if ui.button("Cancel learn").clicked() {
                editor.cancel_midi_learn();
            }
        });
    }
}

/// One end of a mapped fader's range. The value is kept beside the widget while it is dragged
/// and handed back once, when the drag or the typing ends, so a drag is one undo step.
fn range_end(ui: &mut egui::Ui, salt: (usize, &str), current: f64, name: String) -> Option<f64> {
    let id = ui.make_persistent_id(("lumap-midi-range", salt));
    let mut value = ui.data(|d| d.get_temp::<f64>(id)).unwrap_or(current);
    let r = ui
        .add(egui::DragValue::new(&mut value).speed(0.01).max_decimals(2))
        .accessible_name(name);
    if r.drag_stopped() || r.lost_focus() || (r.changed() && !r.dragged()) {
        ui.data_mut(|d| d.remove::<f64>(id));
        return ((value - current).abs() > f64::EPSILON).then_some(value);
    }
    if r.changed() {
        ui.data_mut(|d| d.insert_temp(id, value));
    }
    None
}

/// The mapped controls, one row each: what drives what, a fader's range, and Forget.
fn mapped(ui: &mut egui::Ui, editor: &mut Editor) {
    let mappings = editor.project.midi.mappings.clone();
    if mappings.is_empty() {
        return;
    }
    crate::theme::section_header(ui, "Mapped controls");
    for (index, m) in mappings.iter().enumerate() {
        let key = key_label(m.key);
        ui.horizontal_wrapped(|ui| {
            let line = ui.add(
                egui::Label::new(
                    RichText::new(format!(
                        "{key} → {} ({})",
                        address(&m.address),
                        mode_label(m.mode)
                    ))
                    .small(),
                )
                .sense(egui::Sense::click()),
            );
            line.context_menu(|ui| super::control_menus::midi_row(ui, editor, index));
            if m.mode == MidiMode::Fader {
                let low = range_end(ui, (index, "low"), m.min, format!("Lowest of {key}"));
                ui.label(RichText::new("to").weak().small());
                let high = range_end(ui, (index, "high"), m.max, format!("Highest of {key}"));
                if low.is_some() || high.is_some() {
                    editor.set_midi_range(index, low.unwrap_or(m.min), high.unwrap_or(m.max));
                }
            }
            ui.push_id(("lumap-midi-forget", index), |ui| {
                let forget = ui
                    .small_button("Forget")
                    .on_hover_text(format!("Remove this control from {}", address(&m.address)));
                let name = forget_label(&mappings, index);
                forget.widget_info(move || {
                    egui::WidgetInfo::labeled(egui::Role::Button, true, name.clone())
                });
                if forget.clicked() {
                    editor.forget_midi(index);
                }
            });
        });
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn cc(controller: u8) -> MidiKey {
        MidiKey::Cc {
            channel: 0,
            controller,
        }
    }

    #[test]
    fn forget_names_the_control_only_when_two_share_an_address() {
        let mut map = lumap_core::midimap::MidiMap::default();
        map.learn(cc(7), "/show/master", MidiMode::Fader);
        map.learn(cc(9), "/cue/go", MidiMode::Button);
        assert_eq!(forget_label(&map.mappings, 0), "Forget Master");
        map.learn(cc(8), "/show/master", MidiMode::Fader);
        assert_eq!(
            forget_label(&map.mappings, 0),
            "Forget Master (CC 7 · channel 1)"
        );
        assert_eq!(forget_label(&map.mappings, 1), "Forget GO the next cue");
        assert_eq!(
            forget_label(&map.mappings, 2),
            "Forget Master (CC 8 · channel 1)"
        );
        assert_eq!(forget_label(&map.mappings, 9), "");
        assert_eq!(
            key_label(MidiKey::Note {
                channel: 9,
                note: 60
            }),
            "Note 60 · channel 10"
        );
    }

    #[test]
    fn the_ports_are_listed_on_a_thread_and_again_when_the_list_is_old() {
        let mut state = PanelState {
            midi_lister: || vec!["Pad".to_string()],
            ..PanelState::default()
        };
        assert_eq!(state.known_midi_ports(), None, "not listed yet");
        let start = Instant::now();
        state.poll_midi_ports(start);
        assert!(state.midi_listing.is_some(), "asked for");
        let deadline = Instant::now() + Duration::from_secs(10);
        while state.midi_ports_at.is_none() {
            assert!(Instant::now() < deadline, "the list never came");
            std::thread::sleep(Duration::from_millis(2));
            state.poll_midi_ports(start);
        }
        assert_eq!(state.known_midi_ports(), Some(&["Pad".to_string()][..]));
        assert!(state.midi_listing.is_none());
        // Fresh: nothing is asked for. Old: it is.
        state.poll_midi_ports(start + Duration::from_secs(1));
        assert!(state.midi_listing.is_none());
        state.poll_midi_ports(start + REFRESH);
        assert!(state.midi_listing.is_some());
        // The button lists at once, and drops the list that was on its way.
        state.midi_lister = Vec::new;
        state.refresh_midi_ports(start + REFRESH);
        assert_eq!(state.known_midi_ports(), Some(&[][..]));
        assert!(state.midi_listing.is_none());
    }

    #[test]
    fn reconnect_with_reports_unplugged_and_back_and_reopens_wanted_port() {
        let there: fn() -> Vec<String> = || vec!["Pad".to_string()];
        let pulled: fn() -> Vec<String> = Vec::new;
        let mut editor = Editor::new(lumap_core::project::demo_project(), None);
        editor.set_midi_wanted(Some("Pad".into()));
        let mut state = PanelState::default();
        let now = Instant::now();
        let mut reopened = Vec::new();

        // Initially present -> no notice, no reopen.
        state.midi_lister = there;
        state.refresh_midi_ports(now);
        reconnect_with(&mut editor, &mut state, |_, name| {
            reopened.push(name.to_string());
            Ok(())
        });
        assert!(reopened.is_empty());
        assert_eq!(editor.midi_notice(), None);

        // Unplugged -> "Controller unplugged".
        state.midi_lister = pulled;
        state.refresh_midi_ports(now);
        reconnect_with(&mut editor, &mut state, |_, name| {
            reopened.push(name.to_string());
            Ok(())
        });
        assert_eq!(editor.midi_notice(), Some("Controller unplugged"));
        assert!(reopened.is_empty());

        // Plugged back in -> reopened automatically, "Controller back".
        state.midi_lister = there;
        state.refresh_midi_ports(now);
        reconnect_with(&mut editor, &mut state, |_, name| {
            reopened.push(name.to_string());
            Ok(())
        });
        assert_eq!(reopened, vec!["Pad"]);
        assert_eq!(editor.midi_notice(), Some("Controller back"));

        // Explicit disconnect clears wanted port and notice.
        assert!(editor.set_midi_port(None).is_ok());
        assert_eq!(editor.midi_wanted(), None);
        assert_eq!(editor.midi_notice(), None);
    }

    #[test]
    fn a_controller_pulled_out_and_plugged_in_again_is_opened_once_by_itself() {
        let there: fn() -> Vec<String> = || vec!["Pad".to_string(), "Keys".to_string()];
        let pulled: fn() -> Vec<String> = || vec!["Keys".to_string()];
        let mut state = PanelState::default();
        let now = Instant::now();
        // Before any list there is nothing to go by.
        assert_eq!(state.midi_came_back(Some("Pad")), None);

        // Present, gone (twice: the list comes every few seconds), present again.
        let mut asked = Vec::new();
        for lister in [there, pulled, pulled, there, there] {
            state.midi_lister = lister;
            state.refresh_midi_ports(now);
            // Every frame asks; only the frame that sees it back gets an answer.
            for _frame in 0..3 {
                asked.extend(state.midi_came_back(Some("Pad")));
            }
        }
        assert_eq!(asked, ["Pad"], "one reopen, when it is back");
        assert_eq!(state.midi_gone, None);

        // Closed by hand while it is out: forgotten, so plugging it in opens nothing.
        state.midi_lister = pulled;
        state.refresh_midi_ports(now);
        assert_eq!(state.midi_came_back(Some("Pad")), None);
        assert_eq!(state.midi_gone.as_deref(), Some("Pad"));
        assert_eq!(state.midi_came_back(None), None);
        assert_eq!(state.midi_gone, None);
        state.midi_lister = there;
        state.refresh_midi_ports(now);
        assert_eq!(state.midi_came_back(None), None);
        // Another controller opened meanwhile is not mistaken for the one that went.
        state.midi_gone = Some("Pad".to_string());
        assert_eq!(state.midi_came_back(Some("Keys")), None);
        assert_eq!(state.midi_gone, None);
    }
}
