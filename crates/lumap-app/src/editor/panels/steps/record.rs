//! The Show step's recording card: start and stop the film of the show, "record every show",
//! the other cameras that film it too and the projectors' sync flash, how the last recording
//! went, and pulling an action camera's own clip off its card.

use super::super::super::record::{Ask, Blocked, Phase, View};
use super::super::super::Editor;
use super::super::{Actions, PanelState};
use crate::settings::RecordPolicy;
use eframe::egui::{self, RichText};
use lumap_core::project::{CameraRole, CameraSlot};

/// What the card shows of the recording preferences and asks of the app.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Card {
    /// The other cameras chosen to film each take (camera slot ids), as the settings have them.
    pub chosen: Vec<String>,
    /// The projectors flash at the start of a take, as the settings have it.
    pub flash: bool,
    /// A camera just switched on or off for filming.
    pub choose: Option<(String, bool)>,
    /// The sync flash just switched on or off.
    pub flash_set: Option<bool>,
    /// The action camera (slot id) whose card is to be pulled.
    pub pull: Option<String>,
    /// The Test shot and what the film's camera is set to.
    pub film: super::test_shot::FilmCard,
}

/// The cameras of the show that may film a take beside the show's camera, each with the name
/// its film carries (`<show> - take NN - <name>.mp4`): every camera slot but the show's.
pub fn others(slots: &[CameraSlot]) -> Vec<(&CameraSlot, String)> {
    let others: Vec<&CameraSlot> = slots
        .iter()
        .filter(|s| s.role != CameraRole::Main)
        .collect();
    let names: Vec<String> = others
        .iter()
        .map(|s| {
            if s.name.trim().is_empty() {
                s.id.clone()
            } else {
                s.name.clone()
            }
        })
        .collect();
    let names = super::super::super::record::angles::unique(&names);
    others.into_iter().zip(names).collect()
}

/// Free disk space for a person: `1.4 GB`, `350 MB`.
pub fn megabytes(bytes: u64) -> String {
    let mb = bytes as f64 / (1024.0 * 1024.0);
    if mb >= 1024.0 {
        format!("{:.1} GB", mb / 1024.0)
    } else {
        format!("{mb:.0} MB")
    }
}

/// What the card says under its button while nothing is recording and nothing has been.
const WHAT: &str = "Films the wall through the camera into a video file beside the show. \
                    The show's music is added when it stops.";

/// Which shows are recorded without being asked to: the one choice, here and in Settings (where
/// it has a `name` of its own), and in words what it does.
pub fn policy(ui: &mut egui::Ui, state: &mut PanelState, name: &str) {
    let mut chosen = state.record_policy;
    egui::ComboBox::from_label(name)
        .selected_text(chosen.label())
        .show_ui(ui, |ui| {
            for p in RecordPolicy::ALL {
                ui.selectable_value(&mut chosen, p, p.label());
            }
        });
    if chosen != state.record_policy {
        state.record_policy = chosen;
        state.record_policy_set = Some(chosen);
    }
    ui.label(RichText::new(chosen.says()).weak().small());
}

/// The recording's pill, wherever one is shown: the time of the film, and what is wrong with it
/// in the warning tone, with what helps in its tip.
pub fn pill(ui: &mut egui::Ui, view: &View) {
    const PAD: egui::Vec2 = egui::Vec2::new(9.0, 3.0);
    const MIN_W: f32 = 86.0;
    let Some(text) = view.pill() else {
        return;
    };
    let tone = if view.warns() {
        crate::theme::PillTone::Warning
    } else {
        crate::theme::PillTone::Live
    };
    let (fg, bg, line) = match tone {
        crate::theme::PillTone::Warning => (
            crate::theme::WARNING,
            crate::theme::WARNING.linear_multiply(0.14),
            crate::theme::WARNING,
        ),
        _ => (
            crate::theme::LIVE,
            crate::theme::LIVE.linear_multiply(0.18),
            crate::theme::LIVE,
        ),
    };
    let words = egui::WidgetText::from(crate::theme::mono_small(&text).color(fg));
    let galley = words.into_galley(
        ui,
        Some(egui::TextWrapMode::Extend),
        f32::INFINITY,
        egui::TextStyle::Small,
    );
    let size = egui::vec2(
        (galley.size().x + 2.0 * PAD.x).max(MIN_W),
        galley.size().y + 2.0 * PAD.y,
    );
    let (rect, shown) = ui.allocate_exact_size(size, egui::Sense::hover());
    shown.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &text));
    if ui.is_rect_visible(rect) {
        ui.painter().rect(
            rect,
            egui::CornerRadius::same(crate::theme::TOKENS.radius_pill),
            bg,
            egui::Stroke::new(1.0, line),
            egui::StrokeKind::Inside,
        );
        let pos = egui::pos2(
            rect.center().x - galley.size().x * 0.5,
            rect.center().y - galley.size().y * 0.5,
        );
        ui.painter().galley(pos, galley, fg);
    }
    if let Some(why) = view.warning() {
        shown.on_hover_text(why);
    }
}

/// Lets go of a show's recording that waits for a camera.
pub fn stop_waiting(ui: &mut egui::Ui, editor: &mut Editor) {
    if ui
        .button("Stop waiting")
        .on_hover_text("The show is not recorded, also when a camera comes")
        .clicked()
    {
        editor.record_ask = Some(Ask::Stop);
    }
}

/// The card, in the Show step's left panel.
#[allow(clippy::too_many_lines)]
pub fn card(ui: &mut egui::Ui, editor: &mut Editor, state: &mut PanelState, actions: &mut Actions) {
    let view: View = state.record.clone();
    let view = &view;
    let key = ui.make_persistent_id("lumap-record-card-open");
    let mut details_open =
        view.active() || view.waits() || ui.data_mut(|d| d.get_temp::<bool>(key).unwrap_or(true));
    ui.horizontal(|ui| {
        if crate::theme::section_line(ui, "Recording", details_open).clicked() {
            details_open = !details_open;
            ui.data_mut(|d| d.insert_temp(key, details_open));
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            pill(ui, view);
        });
    });
    ui.horizontal_wrapped(|ui| match view.phase {
        Phase::Off if view.waits() => stop_waiting(ui, editor),
        Phase::Off => {
            let button = ui
                .add_enabled(view.blocked.is_none(), egui::Button::new("Record now"))
                .on_hover_text("Films the wall through the camera (R)")
                .on_disabled_hover_text(
                    view.blocked
                        .map_or("Recording cannot start right now.", Blocked::text),
                );
            if button.clicked() {
                editor.record_ask = Some(Ask::Start);
            }
        }
        Phase::Waiting | Phase::Recording => {
            if crate::theme::danger_button(ui, "Stop recording")
                .on_hover_text("Finishes the video file (R)")
                .clicked()
            {
                editor.record_ask = Some(Ask::Stop);
            }
        }
        Phase::Finishing => {
            ui.spinner();
            ui.add_enabled(false, egui::Button::new("Finishing the recording"))
                .on_disabled_hover_text(
                    "The video file is being finished. Recording can start again in a moment.",
                );
        }
    });
    // A disk that fills up has a line of its own below, with how much is left.
    let own_line = view.trouble.is_none() && view.low_space.is_some();
    if let Some(why) = view.warning().filter(|_| !own_line) {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(why).color(crate::theme::WARNING).small());
            crate::editor::panels::dialogs::help_topics::why_link_button(
                ui,
                why,
                editor.show_mode,
                !editor.open_outputs.is_empty(),
            );
        });
    }
    super::test_shot::fix(ui, state, view);
    if !details_open {
        return;
    }
    if view.phase == Phase::Off && !view.waits() {
        super::test_shot::section(ui, editor, state, view.blocked.is_some());
    }
    if let Some(free) = view.low_space {
        let msg = format!(
            "The disk is filling up: {} left. The recording stops before it is full.",
            megabytes(free)
        );
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(crate::theme::LIVE, &msg);
            crate::editor::panels::dialogs::help_topics::why_link_button(
                ui,
                &msg,
                editor.show_mode,
                !editor.open_outputs.is_empty(),
            );
        });
    }
    policy(ui, state, "Record every show by itself");
    cameras(ui, editor, state, view);
    if view.active() {
        if view.phase == Phase::Waiting {
            ui.label(
                RichText::new(format!(
                    "{}; recording starts automatically when a picture arrives.",
                    crate::editor::lab::warm::WAKE_PHONE
                ))
                .color(crate::theme::SIGNAL)
                .small(),
            );
        }
        if let Some(name) = view.file.as_ref().and_then(|f| f.file_name()) {
            ui.label(RichText::new(name.to_string_lossy()).weak().small());
        }
        match view.angles {
            0 => {}
            1 => {
                ui.label(
                    RichText::new("One more camera films it too.")
                        .weak()
                        .small(),
                );
            }
            n => {
                ui.label(
                    RichText::new(format!("{n} more cameras film it too."))
                        .weak()
                        .small(),
                );
            }
        }
        return;
    }
    if let Some(why) = view.blocked.filter(|_| !view.waits()) {
        ui.label(RichText::new(why.text()).weak().small());
    }
    let Some(last) = &view.last else {
        ui.label(RichText::new(WHAT).weak().small());
        return;
    };
    if last.files.iter().any(|f| state.cut.deleted.contains(f)) {
        ui.label(RichText::new("The last take was deleted.").weak().small());
        return;
    }
    ui.horizontal_wrapped(|ui| {
        let line = ui.add(
            egui::Label::new(RichText::new(last.summary()).weak().small())
                .sense(egui::Sense::click()),
        );
        if let Some(file) = last.files.last() {
            super::music_menus::take_menu(ui, &line, "the last take", actions, file, state);
        }
    });
    if let Some(folder) = last.files.last().and_then(|f| f.parent()) {
        let folder = folder.display().to_string();
        ui.horizontal_wrapped(|ui| {
            if ui
                .small_button("Open recordings folder")
                .on_hover_text(&folder)
                .clicked()
            {
                actions.open_folder = Some(std::path::PathBuf::from(&folder));
            }
            if ui
                .small_button("Copy recordings folder")
                .on_hover_text(&folder)
                .clicked()
            {
                ui.ctx().copy_text(folder.clone());
            }
        });
    }
    cards(ui, editor, state, view);
}

/// The other cameras that may film the show beside its camera, each with its tick, and the
/// projectors' sync flash that lines their films up.
fn cameras(ui: &mut egui::Ui, editor: &Editor, state: &mut PanelState, view: &View) {
    let others = others(&editor.project.camera.views);
    if others.is_empty() {
        return;
    }
    ui.label(
        RichText::new("Other cameras that film each take:")
            .weak()
            .small(),
    );
    for (slot, name) in others {
        let mut on = state.record_card.chosen.contains(&slot.id);
        let tick = ui
            .add_enabled(
                !view.active(),
                egui::Checkbox::new(&mut on, format!("Film with {name}")),
            )
            .on_hover_text(format!(
                "Films each take through {name} too, into a file of its own beside the show's"
            ))
            .on_disabled_hover_text("Cameras are chosen before a recording starts");
        if tick.changed() {
            state.record_card.choose = Some((slot.id.clone(), on));
        }
    }
    let mut flash = state.record_card.flash;
    if ui
        .checkbox(&mut flash, "Flash the projectors to line the cameras up")
        .on_hover_text(
            "Half a second of light at the start of each take, so every camera's film can be \
             lined up by it. Not while a show is running.",
        )
        .changed()
    {
        state.record_card.flash_set = Some(flash);
    }
}

/// The action cameras whose own 1080p clip can be pulled off their card, beside the last take.
fn cards(ui: &mut egui::Ui, editor: &Editor, state: &mut PanelState, view: &View) {
    let others = others(&editor.project.camera.views);
    let action: Vec<_> = others.iter().filter(|(s, _)| s.is_actioncam()).collect();
    if action.is_empty() {
        return;
    }
    let pulling = view.card.as_ref().is_some_and(|(_, stage)| !stage.over());
    ui.horizontal_wrapped(|ui| {
        for (slot, name) in action {
            if ui
                .add_enabled(
                    !pulling,
                    egui::Button::new(format!("Pull 1080p SD card clip from {name}")),
                )
                .on_hover_text(
                    "Copies the newest clip on the camera's card, beside the last take. Ends the \
                     camera's live picture.",
                )
                .on_disabled_hover_text("A clip is being pulled off a card; wait for it to end.")
                .clicked()
            {
                state.record_card.pull = Some(slot.id.clone());
            }
        }
    });
    ui.label(
        RichText::new(
            "Pulling a clip off the card ends that camera's live picture until its battery has \
             been taken out and put back. Pull it when you are done filming.",
        )
        .color(crate::theme::LIVE)
        .small(),
    );
    if let Some((_, stage)) = &view.card {
        ui.horizontal_wrapped(|ui| {
            if !stage.over() {
                ui.spinner();
            }
            ui.label(RichText::new(stage.text()).weak().small());
        });
    }
}

#[cfg(test)]
mod tests {
    use super::megabytes;

    #[test]
    fn disk_space_reads_in_megabytes_then_gigabytes() {
        assert_eq!(megabytes(350 * 1024 * 1024), "350 MB");
        assert_eq!(megabytes(1024 * 1024 * 1024 * 3 / 2), "1.5 GB");
        assert_eq!(megabytes(0), "0 MB");
    }
}
